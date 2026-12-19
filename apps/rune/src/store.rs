//! StoreKit owns Apple verification and completion. Rust owns authenticated
//! requests so receipts never go through another cookie jar or redirect.
use crate::{
    Fields, Screen, State, api,
    ui::{Page, Theme},
};
use rune::{Tx, Waker, task};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{Mutex, mpsc},
};

static EVENTS: Mutex<Option<(mpsc::Sender<Value>, Option<Waker>)>> = Mutex::new(None);

#[allow(unsafe_code)]
mod bridge {
    use super::*;
    unsafe extern "C" {
        fn ladle_store_command(bytes: *const u8, len: usize);
    }
    pub(super) fn send(command: Value) {
        let payload = command.to_string();
        // SAFETY: Store.swift synchronously copies the UTF-8 bytes into Data.
        unsafe { ladle_store_command(payload.as_ptr(), payload.len()) }
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn ladle_store_event(bytes: *const u8, len: usize) {
        if bytes.is_null() || len > 4_194_304 {
            return;
        }
        // SAFETY: Swift supplies a valid Data buffer for this call only.
        let bytes = unsafe { std::slice::from_raw_parts(bytes, len) };
        if let Ok(event) = serde_json::from_slice(bytes)
            && let Ok(sender) = EVENTS.lock()
            && let Some((tx, wake)) = &*sender
        {
            let _ = tx.send(event);
            let signal = wake.clone();
            drop(sender);
            if let Some(signal) = signal {
                signal()
            }
        }
    }
}

#[derive(Default)]
pub struct Store {
    generation: String,
    menu: Option<crate::menu::Menu>,
    incoming: Option<mpsc::Receiver<Value>>,
    job: Option<task::Reply<Result<Value, String>>>,
    receipts: VecDeque<Value>,
    plans: Value,
    busy: bool,
    note: String,
    refresh: bool,
}
impl Drop for Store {
    fn drop(&mut self) {
        if !self.generation.is_empty() {
            self.command("stop", "")
        }
    }
}
impl Store {
    pub fn show_menu(&mut self, menu: crate::menu::Menu) -> bool {
        if self.generation.is_empty() || menu.items.len() > 18 {
            return false;
        }
        let items=menu.items.iter().map(|item|json!({"title":item.title,"selected":item.selected,"destructive":item.destructive})).collect::<Vec<_>>();
        bridge::send(
            json!({"action":"menu","generation":self.generation,"title":menu.title,"items":items}),
        );
        self.menu = Some(menu);
        true
    }
    fn command(&self, action: &str, id: &str) {
        bridge::send(json!({"action":action,"id":id,"generation":self.generation}))
    }
    fn submit(&mut self, action: &str, id: &str) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.note.clear();
        self.command(action, id)
    }
}

impl State {
    pub fn store_needs_start(&self) -> bool {
        self.store.generation.is_empty()
    }
    pub fn start_events(&mut self) {
        self.store = Store::default();
        let store = &mut self.store;
        let (tx, rx) = mpsc::channel();
        if let Ok(mut hook) = EVENTS.lock() {
            *hook = Some((tx, self.wake.clone()));
        }
        store.generation = uuid::Uuid::new_v4().to_string();
        store.incoming = Some(rx);
    }
    pub fn start_store(&mut self) {
        self.start_events();
        let store = &mut self.store;
        store.busy = true;
        let cookie = self.cookie.clone();
        match task::spawn_reply("Subscription plans", self.wake.clone(), move || {
            api::call(
                &cookie,
                "GET",
                "/mobile/apple/subscriptions/configuration",
                Value::Null,
            )
        }) {
            Ok(job) => store.job = Some(job),
            Err(_) => {
                store.busy = false;
                store.note = "Could not load subscriptions.".into()
            }
        }
    }
    pub fn poll_store(&mut self) -> bool {
        if !self.authenticated() || self.store.generation.is_empty() {
            return false;
        }
        let store = &mut self.store;
        let mut changed = false;
        let mut action = None;
        if let Some(result) = store.job.as_mut().and_then(task::Reply::take) {
            changed = true;
            store.job = None;
            let result = result.unwrap_or_else(|_| Err("Subscription request interrupted.".into()));
            if let Some(receipt) = store.receipts.pop_front() {
                store.busy = false;
                if let Err(message) = result {
                    store.command("retry", receipt.str("id"));
                    store.note = message;
                } else {
                    store.command("finish", receipt.str("id"));
                    store.refresh = true;
                    store.note = "Subscription updated.".into()
                }
            } else {
                match result {
                    Ok(mut config)
                        if uuid::Uuid::parse_str(config.str("appAccountToken")).is_ok()
                            && !config.rows("productIds").is_empty() =>
                    {
                        config["action"] = json!("start");
                        config["generation"] = json!(store.generation);
                        bridge::send(config);
                    }
                    other => {
                        store.busy = false;
                        store.note = other
                            .err()
                            .unwrap_or_else(|| "No subscriptions are configured.".into())
                    }
                }
            }
        }
        while let Some(event) = store.incoming.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if event["generation"] != store.generation {
                continue;
            }
            changed = true;
            if let Some(index) = event["menu"].as_i64() {
                if let Some(menu) = store.menu.take()
                    && let Ok(index) = usize::try_from(index)
                {
                    action = menu.items.into_iter().nth(index)
                }
            } else if !event.str("signedTransaction").is_empty() {
                store.receipts.push_back(event);
            } else {
                store.busy = false;
                if event["plans"].is_array() {
                    store.plans = event
                } else {
                    store.note = event.str("error").into()
                }
            }
        }
        if let Some(receipt) = store.receipts.front()
            && store.job.is_none()
        {
            let cookie = self.cookie.clone();
            let body = json!({"signedTransaction":receipt["signedTransaction"]});
            store.busy = true;
            match task::spawn_reply("Verify subscription", self.wake.clone(), move || {
                api::call(&cookie, "POST", "/mobile/apple/subscriptions/sync", body)
            }) {
                Ok(job) => store.job = Some(job),
                Err(_) => {
                    store.command("retry", receipt.str("id"));
                    store.receipts.pop_front();
                    store.note = "Please restore your purchase to retry verification.".into();
                    store.busy = false
                }
            }
        }
        if store.refresh
            && self.pending.is_none()
            && self.ledger.conflict.is_none()
            && self.ledger.queue.is_empty()
        {
            store.refresh = false;
            self.sync(true)
        }
        if let Some(item) = action {
            (item.pick)(self)
        }
        changed
    }
    pub fn open_plans(&mut self) {
        if self.store.generation.is_empty() || (!self.store.busy && self.store.plans.is_null()) {
            self.start_store()
        }
        self.open(Screen::Plans)
    }
}

pub fn plans(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Subscription");
    p.add(t.title("List To Ladle Pro"));
    p.add(t.label("Unlimited weeks, the AI assistant and push notifications for your household."));
    p.add(t.heading("Plans"));
    let store = &s.store;
    let busy = store.busy || !store.receipts.is_empty();
    if !store.note.is_empty() {
        p.add(t.label(&store.note))
    }
    if busy {
        p.add(t.small("Waiting for the App Store…"))
    } else if store.plans.rows("plans").is_empty() {
        p.add(t.small("No plans are available for this storefront."));
        p.add(t.link("Reload plans", State::start_store))
    }
    for plan in store.plans.rows("plans") {
        p.add(t.heading(plan.str("name")));
        p.add(t.label(plan.str("price")));
        p.add(t.small(plan.str("description")));
        let id = plan.str("id").to_string();
        if !busy {
            p.add(t.primary("Subscribe", move |s| s.store.submit("buy", &id)))
        }
    }
    if !busy && !store.plans.is_null() {
        p.add(t.link("Restore purchases", |s| s.store.submit("restore", "")))
    }
    if s.data["entitlements"]
        .rows("providers")
        .iter()
        .any(|p| p == "apple")
    {
        p.add(url(
            t,
            "Manage subscription",
            "https://apps.apple.com/account/subscriptions",
        ))
    }
    p.add(t.heading("Subscription terms"));
    p.add(t.small("Your Apple Account is charged when you confirm. Subscriptions renew automatically unless cancelled at least 24 hours before the current period ends. Manage or cancel in Apple subscription settings."));
    p.add(url(t, "Terms of Use", "https://listtoladle.com/terms"));
    p.add(url(t, "Privacy Policy", "https://listtoladle.com/privacy"));
    p
}
fn url(t: Theme, title: &str, link: &'static str) -> rune::El {
    t.route(title, |_| {})
        .on_press(move |s: &mut State, tx: &mut Tx| {
            if tx.open_url(link).is_err() {
                s.message = "Cannot open this link.".into()
            }
        })
}
