use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=ios/Store.swift");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("ios") {
        return;
    }
    let simulator = env::var("TARGET").unwrap().ends_with("-sim");
    let (sdk, target) = if simulator {
        ("iphonesimulator", "arm64-apple-ios15.0-simulator")
    } else {
        ("iphoneos", "arm64-apple-ios15.0")
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let swiftc = Command::new("xcrun")
        .args(["--sdk", sdk, "--find", "swiftc"])
        .output()
        .unwrap();
    let toolchain = PathBuf::from(String::from_utf8(swiftc.stdout).unwrap().trim());
    let swift = toolchain
        .ancestors()
        .nth(2)
        .unwrap()
        .join("lib/swift")
        .join(sdk);
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            sdk,
            "swiftc",
            "-target",
            target,
            "-O",
            "-emit-library",
            "-static",
            "-parse-as-library",
            "ios/Store.swift",
            "-o",
        ])
        .arg(out.join("libLadleStore.a"))
        .status()
        .unwrap();
    assert!(status.success(), "Could not compile the StoreKit bridge");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", swift.display());
    println!("cargo:rustc-link-lib=static=LadleStore");
    println!("cargo:rustc-link-lib=framework=StoreKit");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
