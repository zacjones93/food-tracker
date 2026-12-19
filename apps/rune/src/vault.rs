//! Authenticated, per-origin files. The only long-lived secret outside the
//! encrypted files is the random key held in the platform credential store.
use crate::offline::Ledger;
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, AeadCore, OsRng, Payload},
};
use rune::credentials::Credentials;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::PathBuf,
};
use uuid::Uuid;

#[derive(Clone)]
pub struct Vault {
    cipher: XChaCha20Poly1305,
    root: PathBuf,
}

#[derive(Serialize, serde::Deserialize)]
pub struct Active {
    pub cookie: String,
    pub user: String,
    pub team: String,
}

fn hash(id: &str) -> String {
    blake3::hash(id.as_bytes()).to_hex().to_string()
}
fn storage_error(_: impl std::fmt::Display) -> String {
    "Cannot access protected storage. Unlock your device and retry.".into()
}

impl Vault {
    pub fn open() -> Result<Self, String> {
        let home = std::env::var_os("HOME").ok_or("Application storage unavailable")?;
        let root = PathBuf::from(home)
            .join("Library/Application Support/ListToLadleRune")
            .join(hash(crate::api::origin()?));
        Self::with(root, Credentials::system())
    }
    fn with(root: PathBuf, store: Credentials) -> Result<Self, String> {
        let service = format!("com.listtoladle.rune.{}", hash(crate::api::origin()?));
        let cipher = if let Some(key) = store.read(&service).map_err(storage_error)? {
            XChaCha20Poly1305::new_from_slice(key.secret()).map_err(storage_error)?
        } else {
            if root.join("active").exists() {
                return Err("Unlock your account key before restoring saved data.".into());
            }
            let key = XChaCha20Poly1305::generate_key(&mut OsRng);
            store
                .write(&service, "encryption-key", &key)
                .map_err(storage_error)?;
            XChaCha20Poly1305::new(&key)
        };
        Ok(Self { cipher, root })
    }
    fn read<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, String> {
        let bytes = match fs::read(self.root.join(name)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(storage_error(e)),
        };
        let (nonce, ciphertext) = bytes.split_at_checked(24).ok_or("Truncated workspace")?;
        let plaintext = self
            .cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad: name.as_bytes(),
                },
            )
            .map_err(
                |_| "Workspace authentication failed. Your pending edits were not overwritten.",
            )?;
        serde_json::from_slice(&plaintext)
            .map(Some)
            .map_err(|_| "Incompatible workspace. Your pending edits were not overwritten.".into())
    }
    fn write(&self, name: &str, data: &impl Serialize) -> Result<(), String> {
        let path = self.root.join(name);
        let parent = path.parent().ok_or("Invalid workspace location")?;
        fs::create_dir_all(parent).map_err(storage_error)?;
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let bytes = serde_json::to_vec(data).map_err(storage_error)?;
        let ciphertext = self
            .cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: &bytes,
                    aad: name.as_bytes(),
                },
            )
            .map_err(storage_error)?;
        let temp = parent.join(Uuid::new_v4().to_string());
        let result = (|| {
            let mut file = fs::File::create_new(&temp)?;
            file.write_all(&nonce)?;
            file.write_all(&ciphertext)?;
            file.sync_all()?;
            fs::rename(&temp, &path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result.map_err(storage_error)
    }
    pub fn active(&self) -> Result<Option<Active>, String> {
        self.read("active")
    }
    pub fn activate(&self, active: &Active) -> Result<(), String> {
        self.write("active", active)
    }
    pub fn notification_user(&self) -> Result<Option<String>, String> {
        self.read("notifications")
    }
    pub fn set_notification_user(&self, user: &str) -> Result<(), String> {
        self.write("notifications", &user)
    }
    pub fn logout(&self) -> Result<(), String> {
        self.set_notification_user("")?;
        match fs::remove_file(self.root.join("active")) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(storage_error(e)),
            _ => Ok(()),
        }
    }
    pub fn purge(&self, user: &str) -> Result<(), String> {
        self.logout()?;
        match fs::remove_dir_all(self.root.join(hash(user))) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(storage_error(e)),
            _ => Ok(()),
        }
    }
    pub fn load(&self, user: &str, team: &str) -> Result<Option<Ledger>, String> {
        self.read(&format!("{}/{}", hash(user), hash(team)))
    }
    pub fn save(&self, user: &str, team: &str, ledger: &Ledger) -> Result<(), String> {
        self.write(&format!("{}/{}", hash(user), hash(team)), ledger)
    }
    pub fn installation(&self) -> Result<String, String> {
        if let Some(id) = self.read("installation")? {
            return Ok(id);
        }
        let id = Uuid::new_v4().to_string();
        self.write("installation", &id)?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_files_are_bound_to_account_and_team() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let store = Credentials::memory();
        let v = Vault::with(root.clone(), store.clone()).unwrap();
        let data = Ledger {
            server: serde_json::json!({"name":"Sensitive"}),
            ..Default::default()
        };
        v.save("me", "a", &data).unwrap();
        v.activate(&Active {
            cookie: "session=secret".into(),
            user: "me".into(),
            team: "a".into(),
        })
        .unwrap();
        let reopened = Vault::with(root.clone(), store).unwrap();
        assert_eq!(reopened.active().unwrap().unwrap().cookie, "session=secret");
        assert_eq!(
            reopened.load("me", "a").unwrap().unwrap().server,
            data.server
        );
        assert!(reopened.load("you", "a").unwrap().is_none());
        let blob = fs::read(root.join(hash("me")).join(hash("a"))).unwrap();
        assert!(!String::from_utf8_lossy(&blob).contains("Sensitive"));
        fs::write(root.join(hash("me")).join(hash("b")), blob).unwrap();
        assert!(reopened.load("me", "b").is_err());
        reopened.purge("me").unwrap();
        assert!(reopened.active().unwrap().is_none());
        assert!(reopened.load("me", "a").unwrap().is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
