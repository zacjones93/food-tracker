#![deny(unsafe_code)]
mod api;
mod assistant;
mod cookbook;
mod household;
mod kitchen;
mod library;
mod menu;
mod offline;
mod planner;
mod settings;
#[cfg(target_os = "ios")]
mod store;
mod timers;
mod ui;
mod vault;

use offline::{Fields, Kind, Ledger, Mutation};
use rune::{App, AppSpec, TextEdit, Tx, Waker, task};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use vault::{Active, Vault};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    #[default]
    Plan,
    Groceries,
    Recipes,
    Assistant,
    More,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    #[default]
    Home,
    Week,
    WeekEditor,
    Calendar,
    WeekMenu,
    RecipePicker,
    Preparation,
    MealMenu,
    Grocery,
    Category,
    Transfer,
    Templates,
    Recipe,
    RecipeEditor,
    WeekPicker,
    DayPicker,
    RecipeMenu,
    Select,
    BookEditor,
    TemplateEditor,
    Relations,
    Confirm,
    Filter,
    Sort,
    Books,
    Account,
    Sessions,
    Deletion,
    TemplateList,
    Chats,
    Usage,
    Household,
    Members,
    Preferences,
    NewHousehold,
    Integrations,
    HouseholdConfirm,
    #[cfg(target_os = "ios")]
    Plans,
}
#[derive(Default)]
struct State {
    wake: Option<Waker>,
    logo: Option<rune::Image>,
    pending: Option<task::Reply<Result<Change, String>>>,
    vault: Option<Vault>,
    cookie: String,
    ledger: Arc<Ledger>,
    data: Value,
    message: String,
    next_retry: f64,
    offline: bool,
    expired: bool,
    background: Option<Background>,
    refresh_requested: bool,
    tab: Tab,
    screen: Screen,
    history: Vec<Screen>,
    week: String,
    recipe: String,
    entry: String,
    day: String,
    month: Option<time::Date>,
    groceries: bool,
    shopping: kitchen::Shopping,
    #[cfg(all(target_os = "ios", not(target_abi = "sim")))]
    dinner_widget: kitchen::Publisher,
    archive: bool,
    drop_target: Option<(String, Option<String>)>,
    transfer: HashSet<String>,
    collapsed: HashSet<String>,
    empty_categories: HashSet<String>,
    inputs: HashMap<String, TextEdit>,
    register: bool,
    draft: Value,
    template: String,
    prep: Vec<Value>,
    sections: usize,
    selector: String,
    filter: cookbook::Filters,
    sort: usize,
    limit: usize,
    confirm: Option<(Kind, String)>,
    chat: assistant::Chat,
    household: household::Household,
    usage: Option<(usize, Value)>,
    settings: settings::Settings,
    timers: timers::Timers,
    link: Option<String>,
}
struct Background {
    base: Arc<Ledger>,
    reply: task::Reply<Result<Change, String>>,
}

enum Change {
    Open(Vault, Option<(Active, Ledger)>),
    Session(String, Value),
    MarkedSent(vault::StagedWrite),
    Synced {
        ledger: Ledger,
        data: Value,
        staged: vault::StagedWrite,
        mapping: Option<(String, String)>,
    },
    SignOut,
    Deleted,
    Settings(String, Value),
}

impl State {
    fn authenticated(&self) -> bool {
        !self.cookie.is_empty() && !self.expired
    }
    fn user(&self) -> &str {
        self.data["user"].str("id")
    }
    fn team(&self) -> &str {
        self.data["activeTeam"].str("id")
    }
    fn feature(&self, feature: &str) -> bool {
        self.data["entitlements"]["features"].flag(feature)
    }
    fn field(&self, key: &str) -> &str {
        self.inputs
            .get(key)
            .map(|v| v.text.trim())
            .unwrap_or_default()
    }
    fn set(&mut self, key: &str, value: &str) {
        self.inputs.insert(key.into(), TextEdit::new(value));
    }
    fn open(&mut self, screen: Screen) {
        self.history.push(self.screen);
        self.screen = screen
    }
    fn back(&mut self) {
        self.screen = self.history.pop().unwrap_or_default()
    }
    fn home(&mut self, tab: Tab) {
        self.tab = tab;
        self.history.clear();
        self.screen = Screen::Home
    }
    fn job(&mut self, f: impl FnOnce() -> Result<Change, String> + Send + 'static) {
        if self.pending.is_some() {
            self.message = "Please wait for the current request.".into();
            return;
        }
        self.message.clear();
        match task::spawn_reply("kitchen", self.wake.clone(), f) {
            Ok(reply) => self.pending = Some(reply),
            Err(_) => self.message = "Could not start the request.".into(),
        }
    }
    fn restore(&mut self) {
        self.job(|| {
            let vault = Vault::open()?;
            let active = if let Some(a) = vault.active()? {
                let ledger = vault
                    .load(&a.user, &a.team)?
                    .ok_or("Saved household unavailable")?;
                if ledger.server["user"]["id"] != a.user
                    || ledger.server["activeTeam"]["id"] != a.team
                {
                    return Err("Saved account does not match this household".into());
                }
                Some((a, ledger))
            } else {
                None
            };
            Ok(Change::Open(vault, active))
        })
    }
    fn login(&mut self) {
        if self.vault.is_none() {
            self.restore();
            return;
        }
        let mut body = json!({"action":"login","email":self.field("Email"),"password":self.inputs.get("Password").map(|v|v.text.as_str()).unwrap_or_default()});
        if self.register {
            body["action"] = json!("register");
            body["firstName"] = json!(self.field("First name"));
            body["lastName"] = json!(self.field("Last name"));
        }
        self.job(move || {
            let cookie = api::sign_in(&body)?;
            let data = api::snapshot(&cookie)?;
            Ok(Change::Session(cookie, data))
        })
    }
    fn switch(&mut self, id: String) {
        let cookie = self.cookie.clone();
        self.job(move || {
            api::call(&cookie, "POST", "", json!({"action":"switch","teamId":id}))?;
            let data = api::snapshot(&cookie)?;
            Ok(Change::Session(cookie, data))
        })
    }
    fn sign_out(&mut self) {
        let cookie = self.cookie.clone();
        let push = self.settings.push.then(|| self.settings.registration(None));
        self.job(move || {
            if let Some(body) = push {
                api::call(&cookie, "DELETE", "/mobile/push-device", body)?;
            }
            api::call(&cookie, "POST", "", json!({"action":"logout"}))?;
            Ok(Change::SignOut)
        })
    }
    fn save(&mut self, ledger: Ledger) -> Result<(), String> {
        let user = ledger.server["user"].str("id");
        let team = ledger.server["activeTeam"].str("id");
        if let Some(v) = &self.vault {
            v.save(user, team, &ledger)?
        } else if !cfg!(test)
            && !rune::is_headless()
            && !(cfg!(debug_assertions) && self.cookie == "preview")
        {
            return Err("Protected storage is unavailable".into());
        }
        self.data = ledger.view();
        self.ledger = Arc::new(ledger);
        Ok(())
    }
    fn edit(&mut self, edits: Vec<Mutation>) -> bool {
        let mut ledger = (*self.ledger).clone();
        for edit in edits {
            ledger.enqueue(edit)
        }
        match self.save(ledger) {
            Ok(()) => {
                if !self.offline {
                    self.sync(false)
                }
                true
            }
            Err(e) => {
                self.message = e;
                false
            }
        }
    }
    fn sync(&mut self, refresh: bool) {
        if cfg!(debug_assertions) && self.cookie == "preview" {
            return;
        }
        if !self.authenticated() || self.ledger.conflict.is_some() {
            return;
        }
        self.refresh_requested |= refresh;
        if self.background.is_some() || self.pending.is_some() {
            return;
        }
        let Some(vault) = self.vault.clone() else {
            return;
        };
        let base = self.ledger.clone();
        if base.queue.is_empty() {
            if !self.refresh_requested {
                return;
            }
            self.refresh_requested = false;
        }
        let cookie = self.cookie.clone();
        let user = self.user().to_owned();
        let team = self.team().to_owned();
        let reply = task::spawn_reply("workspace sync", self.wake.clone(), move || {
            let (ledger, mapping) = if let Some(first) = base.queue.first() {
                // Persist the immutable mutation key before sending anything.
                if !first.sent {
                    let mut marked = (*base).clone();
                    marked.queue[0].sent = true;
                    return Ok(Change::MarkedSent(
                        vault.stage_ledger(&user, &team, &marked)?,
                    ));
                }
                let result = api::sync(&cookie, &team, first.wire())?;
                let mut ledger = (*base).clone();
                let mapping = ledger.accept(result)?;
                (ledger, mapping)
            } else {
                let server = api::snapshot(&cookie)?;
                if server["user"]["id"] != user || server["activeTeam"]["id"] != team {
                    return Ok(Change::Session(cookie, server));
                }
                (
                    Ledger {
                        server,
                        ..Default::default()
                    },
                    None,
                )
            };
            let data = ledger.view();
            let staged = vault.stage_ledger(&user, &team, &ledger)?;
            Ok(Change::Synced {
                ledger,
                data,
                staged,
                mapping,
            })
        });
        match reply {
            Ok(reply) => {
                self.background = Some(Background {
                    base: self.ledger.clone(),
                    reply,
                })
            }
            Err(_) => self.message = "Could not start workspace sync.".into(),
        }
    }
    fn take_background(&mut self) -> Option<Result<Change, String>> {
        let response = self.background.as_mut()?.reply.take()?;
        let previous = self.background.take()?;
        // Local edits replace the Arc. Retry the durable mutation key against
        // the latest queue so a late receipt cannot erase those edits.
        if !Arc::ptr_eq(&previous.base, &self.ledger) {
            let _ = task::spawn("discard outdated sync", move || drop((previous, response)));
            self.sync(true);
            return None;
        }
        Some(response.unwrap_or_else(|_| Err("Request interrupted.".into())))
    }
    fn resolve(&mut self, keep: bool) {
        let mut l = (*self.ledger).clone();
        if keep {
            l.keep_local()
        } else {
            l.discard(0)
        }
        match self.save(l) {
            Ok(()) => self.sync(true),
            Err(e) => self.message = e,
        }
    }
    fn reset(&mut self) {
        *self = Self {
            wake: self.wake.clone(),
            logo: self.logo.clone(),
            vault: self.vault.clone(),
            ..Self::default()
        }
    }
    fn apply(&mut self, change: Change) -> Result<(), String> {
        match change {
            Change::Open(v, active) => {
                self.settings.installation = v.installation()?;
                self.vault = Some(v.clone());
                if let Some((a, l)) = active {
                    self.settings.push = v.notification_user()?.as_deref() == Some(&a.user);
                    self.settings.renew_push = self.settings.push;
                    self.settings.check_permission = true;
                    self.cookie = a.cookie;
                    self.data = l.view();
                    self.ledger = Arc::new(l);
                    self.sync(true)
                }
            }
            Change::Session(cookie, server) => {
                let (user, team) = (
                    server["user"].str("id").to_owned(),
                    server["activeTeam"].str("id").to_owned(),
                );
                let vault = self.vault.clone().ok_or("Missing protected storage")?;
                let changed = user != self.user() || team != self.team() || self.expired;
                let mut ledger = if changed {
                    vault.load(&user, &team)?.unwrap_or_default()
                } else {
                    (*self.ledger).clone()
                };
                ledger.server = server;
                if changed {
                    vault.save(&user, &team, &ledger)?;
                    vault.activate(&Active {
                        cookie: cookie.clone(),
                        user,
                        team,
                    })?;
                    let link = self.link.take();
                    self.reset();
                    self.link = link;
                    self.settings.installation = vault.installation()?;
                    self.settings.push = vault.notification_user()?.as_deref()
                        == Some(ledger.server["user"].str("id"));
                    self.settings.renew_push = self.settings.push;
                    self.settings.check_permission = true;
                }
                self.cookie = cookie;
                self.save(ledger)?;
                if self.assistant_block().is_some() {
                    self.usage = None;
                    self.chat = Default::default()
                }
                self.sync(false)
            }
            Change::MarkedSent(staged) => {
                staged.commit()?;
                Arc::make_mut(&mut self.ledger).queue[0].sent = true;
                self.sync(false)
            }
            Change::Synced {
                ledger,
                data,
                staged,
                mapping,
            } => {
                staged.commit()?;
                let old_data = std::mem::replace(&mut self.data, data);
                let old_ledger = std::mem::replace(&mut self.ledger, Arc::new(ledger));
                let _ = task::spawn("release old workspace", move || {
                    drop((old_data, old_ledger))
                });
                if mapping.is_none() {
                    if self.assistant_block().is_some() {
                        self.usage = None;
                        self.chat = Default::default()
                    }
                }
                if let Some((old, new)) = mapping {
                    for key in [
                        &mut self.week,
                        &mut self.shopping.selected,
                        &mut self.recipe,
                        &mut self.entry,
                        &mut self.template,
                        &mut self.filter.book,
                    ] {
                        if *key == old {
                            *key = new.clone()
                        }
                    }
                    for field in ["id", "recipeBookId", "sourceRecipeId"] {
                        if self.draft[field] == old {
                            self.draft[field] = json!(new)
                        }
                    }
                    if self.transfer.remove(&old) {
                        self.transfer.insert(new.clone());
                    }
                    for prep in &mut self.prep {
                        for key in ["id", "recipe"] {
                            if prep[key] == old {
                                prep[key] = json!(new)
                            }
                        }
                    }
                    if let Some((_, id)) = &mut self.confirm
                        && *id == old
                    {
                        *id = new
                    }
                }
                self.sync(false)
            }
            Change::SignOut | Change::Deleted => {
                if let Some(vault) = &self.vault {
                    if matches!(change, Change::Deleted) {
                        vault.purge(self.user())?
                    } else {
                        vault.logout()?
                    }
                }
                self.reset()
            }
            Change::Settings(key, data) => {
                self.settings_result(&key, data)?;
                if !self.offline {
                    self.sync(false)
                }
            }
        }
        Ok(())
    }
    fn receive(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = self.poll_chat() | self.poll_notifications(tx);
        if let Some(response) = self.pending.as_mut().and_then(task::Reply::take) {
            self.pending = None;
            changed = true;
            match response.unwrap_or_else(|_| Err("Request interrupted.".into())) {
                Ok(change) => {
                    self.offline = false;
                    if let Err(e) = self.apply(change) {
                        self.message = e;
                    }
                }
                Err(e) => self.message = e,
            }
            if !self.offline {
                self.sync(false);
            }
        }
        // Finish any foreground session change first. A reset drops the
        // old household's reply without ever publishing its staged file.
        if self.pending.is_none()
            && let Some(response) = self.take_background()
        {
            changed = true;
            self.next_retry = 0.;
            match response {
                Ok(change) => {
                    self.offline = false;
                    if self.message.starts_with("Cannot connect") {
                        self.message.clear();
                    }
                    if let Err(e) = self.apply(change) {
                        self.message = e
                    }
                }
                Err(e) => {
                    if e.starts_with("Sign in again") || e.starts_with("Active household changed") {
                        self.expired = true;
                        self.usage = None;
                        self.chat = Default::default();
                        self.inputs.clear();
                    } else if e.starts_with("Cannot connect") {
                        self.offline = true;
                        self.next_retry = now + 15.;
                    }
                    self.message = e;
                }
            }
        }
        if self.next_retry > 0. {
            if now >= self.next_retry && self.pending.is_none() {
                self.next_retry = 0.;
                self.sync(true);
                changed = true
            } else {
                tx.wake_at(self.next_retry)
            }
        }
        if let Some(link) = &self.link
            && let Some(r) = self
                .data
                .rows("recipes")
                .iter()
                .find(|r| r["id"] == *link || r["dialExternalId"] == *link)
        {
            self.recipe = r.str("id").to_owned();
            self.link = None;
            self.home(Tab::Recipes);
            self.open(Screen::Recipe);
            changed = true;
        }
        if self.tab == Tab::Assistant && self.authenticated() && self.assistant_hidden() {
            self.home(Tab::Plan);
            changed = true;
        }
        changed |= self.poll_shopping(now, tx);
        changed |= self.poll_timers(now, tx);
        #[cfg(all(target_os = "ios", not(target_abi = "sim")))]
        self.publish_dinners();
        changed
    }
}
fn init() -> State {
    State::default()
}
fn main() {
    App::new(AppSpec::<State> {
        setup: Some(|s, w| {
            let cache = rune::ImageCache::new(w.clone());
            s.logo = Some(cache.load(
                &include_bytes!(
                    "../ios/Resources/Assets.xcassets/BrandLogo.imageset/brand-logo@3x.png"
                )[..],
            ));
            s.wake = Some(w);
            #[cfg(all(debug_assertions, target_os = "ios", target_abi = "sim"))]
            if let Ok(name) = std::env::var("LADLE_PREVIEW")
                && let Some((_, scene)) = ui::SCENES.iter().find(|(id, _)| *id == name)
            {
                scene(s);
                return;
            }
            if !rune::is_headless() {
                s.restore()
            }
        }),
        poll: Some(|s, t, tx| s.receive(t, tx)),
        scenes: ui::SCENES,
        ..AppSpec::new("List to Ladle", (393., 852.), init, ui::view)
    })
    .on_visibility(|s, visible, _| {
        if visible {
            s.settings.check_permission = true;
            s.sync(true)
        }
    })
    .on_network_change(|s, status, _| {
        if status.is_online() {
            s.offline = false;
            s.sync(true)
        }
    })
    .on_remote_notification_token(|s, result, _| s.push_token(result))
    .on_remote_notification(|s, _, _, _| s.sync(true))
    .on_open_url(|s, url, _| {
        for prefix in [
            "https://listtoladle.com/recipes/",
            "https://listtoladle.com/integrations/dial/recipes/",
        ] {
            if let Some(id) = url
                .strip_prefix(prefix)
                .and_then(|v| v.split(['/', '?', '#']).next())
                .filter(|id| !id.is_empty())
            {
                s.link = Some(id.into())
            }
        }
    })
    .run()
}

#[cfg(all(test, debug_assertions))]
mod interaction {
    use super::*;
    use rune::{Env, Runtime};
    fn start() -> Runtime<State> {
        let mut state = State {
            offline: true,
            ..Default::default()
        };
        ui::sample(&mut state);
        let mut rt = Runtime::new(state, ui::view, (393., 852.), Env::new(false, 2.));
        rt.frame(0.);
        rt
    }
    fn tap(rt: &mut Runtime<State>, key: &str, frame: f64) {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("Missing control {key}"));
        assert!(
            x > 0. && x < 393. && y > 0. && y < 852.,
            "Clipped {key} at {x} {y}"
        );
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(frame);
    }
    #[test]
    fn shop_offline_undo_switch_weeks_and_edit() {
        let mut rt = start();
        tap(&mut rt, "Groceries", 0.1);
        tap(&mut rt, "cart-g", 0.2);
        assert!(!rt.state.data["groceryItems"][0].flag("checked"));
        tap(&mut rt, "cart-undo", 0.3);
        assert!(rt.state.data["groceryItems"][0].flag("checked"));
        tap(&mut rt, "shopping-weeks", 0.4);
        tap(&mut rt, "shop-week-b", 0.5);
        assert!(rt.find("cart-g").is_none());
        tap(&mut rt, "edit-list", 0.6);
        assert!(rt.state.groceries);
        assert_eq!(rt.state.week, "b");
        tap(&mut rt, "back", 0.7);
        assert_eq!(rt.state.tab, Tab::Groceries);
    }
    #[test]
    fn view_only_groceries_have_no_edit_controls() {
        let mut rt = start();
        rt.state.data["permissions"] = json!([]);
        tap(&mut rt, "Groceries", 0.1);
        assert!(rt.find("cart-g").is_none());
        assert!(rt.find("edit-list").is_none());
    }
    #[test]
    fn todays_dinner_opens_cached_recipe() {
        let mut rt = start();
        rt.state.data["weekRecipes"][0]["scheduledDate"] = json!(planner::today().to_string());
        tap(&mut rt, "Plan", 0.1);
        tap(&mut rt, "agenda-m", 0.2);
        assert_eq!(rt.state.screen, Screen::Recipe);
        assert_eq!(rt.state.recipe, "r");
    }
    #[test]
    fn cached_navigation_and_foreground_requests_continue_during_refresh() {
        let mut rt = start();
        rt.state.offline = false;
        let (release, wait) = std::sync::mpsc::channel();
        rt.state.background = Some(Background {
            base: rt.state.ledger.clone(),
            reply: task::spawn_reply("delayed refresh", None, move || {
                wait.recv().unwrap();
                Err("outdated response".into())
            })
            .unwrap(),
        });
        tap(&mut rt, "week-w", 0.1);
        tap(&mut rt, "add-2026-12-14", 0.2);
        assert_eq!(rt.state.screen, Screen::RecipePicker);
        tap(&mut rt, "recipe-p", 0.3);
        rt.state.job(|| Err("foreground".into()));
        assert!(rt.state.pending.is_some());
        assert!(rt.state.background.is_some());
        release.send(()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while rt.state.background.is_some() {
            assert!(std::time::Instant::now() < deadline);
            assert!(rt.state.take_background().is_none());
            std::thread::yield_now();
        }
        assert_eq!(rt.state.ledger.queue.len(), 1);
        assert_eq!(
            rt.state.data["weekRecipes"][1]["scheduledDate"],
            "2026-12-14"
        );
    }
    #[test]
    fn add_recipe_to_a_specific_day_offline() {
        let mut rt = start();
        tap(&mut rt, "week-w", 0.1);
        assert_eq!(rt.state.screen, Screen::Week);
        tap(&mut rt, "add-2026-12-14", 0.2);
        assert_eq!(rt.state.screen, Screen::RecipePicker);
        assert!(rt.find("recipe-r").is_none());
        tap(&mut rt, "recipe-p", 0.3);
        assert_eq!(rt.state.ledger.queue.len(), 1);
        assert_eq!(
            rt.state.data["weekRecipes"][1]["scheduledDate"],
            "2026-12-14"
        );
        tap(&mut rt, "back", 0.4);
        tap(&mut rt, "Recipes", 0.5);
        tap(&mut rt, "recipe-r", 0.6);
        assert_eq!(rt.state.screen, Screen::Recipe);
    }
    #[test]
    fn drag_meal_to_an_empty_day() {
        let mut rt = start();
        tap(&mut rt, "week-w", 0.1);
        let (x, y) = rt.find("m").unwrap();
        let (dx, dy) = rt.find("drop-2026-12-13").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.7);
        rt.pointer_move(x + 15., y);
        rt.frame(0.8);
        rt.pointer_move(dx, dy);
        rt.frame(0.9);
        rt.pointer_up(dx, dy);
        rt.frame(1.);
        assert_eq!(
            rt.state.data["weekRecipes"][0]["scheduledDate"],
            "2026-12-13"
        );
        assert_eq!(rt.state.ledger.queue.len(), 1);
    }
    #[test]
    fn calendar_selection_updates_week() {
        let mut rt = start();
        tap(&mut rt, "new-week", 0.1);
        tap(&mut rt, "startDate", 0.2);
        assert_eq!(rt.state.screen, Screen::Calendar);
        let date = rt.state.month.unwrap().replace_day(15).unwrap();
        tap(&mut rt, &date.to_string(), 0.3);
        assert_eq!(rt.state.screen, Screen::WeekEditor);
        assert_eq!(rt.state.draft["startDate"], date.to_string());
        assert_eq!(
            rt.state.draft["endDate"],
            (date + time::Duration::days(6)).to_string()
        );
    }

    #[test]
    fn households_without_the_assistant_see_no_tab() {
        let mut rt = start();
        assert!(rt.find("Assistant").is_some());
        rt.state.data["aiEnabled"] = json!(false);
        tap(&mut rt, "Recipes", 0.1);
        assert!(rt.find("Assistant").is_none());
        rt.state.data["entitlements"] = json!({});
        tap(&mut rt, "Groceries", 0.2);
        assert!(rt.find("Assistant").is_none());
    }

    #[test]
    fn edit_ingredient_sections_offline() {
        let mut state = State {
            offline: true,
            ..Default::default()
        };
        ui::sample(&mut state);
        state.recipe = "r".into();
        state.open(Screen::Recipe);
        // Removing the only section leaves a blank one to type in.
        state.recipe_form(false, false);
        state.set("Section 1 name", "Dough");
        state.remove_section(0);
        assert_eq!((state.sections, state.field("Section 1 name")), (1, ""));
        state.back();
        state.recipe_form(true, false);
        // Tall enough to reach every section without scrolling.
        let mut rt = Runtime::new(state, ui::view, (393., 2400.), Env::new(false, 2.));
        rt.frame(0.1);
        let press = |rt: &mut Runtime<State>, key: &str, frame: f64| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(frame)
        };
        press(&mut rt, "section-up-2", 0.2);
        press(&mut rt, "section-add", 0.3);
        rt.state.set("Section 3 name", " Topping ");
        rt.state.set("Section 3 ingredients", "Basil\n\n Parmesan ");
        press(&mut rt, "section-add", 0.4);
        rt.state.set("Section 4 name", "Empty");
        rt.frame(0.5);
        press(&mut rt, "section-remove-2", 0.6);
        press(&mut rt, "section-add", 0.7);
        rt.state.set("Section 4 ingredients", "Salt");
        rt.frame(0.8);
        press(&mut rt, "save-recipe", 0.9);
        assert_eq!(rt.state.screen, Screen::Recipe);
        assert_eq!(
            rt.state.data["recipes"][0]["ingredients"],
            json!([
                {"title":"Sauce","items":["Olive oil","Garlic"]},
                {"title":"Topping","items":["Basil","Parmesan"]},
                {"items":["Salt"]}
            ])
        );
        assert_eq!(rt.state.ledger.queue.len(), 1);
    }

    #[test]
    fn instruction_timers_are_buttons() {
        let open = |edit: bool| {
            let mut state = State {
                offline: true,
                ..Default::default()
            };
            ui::sample(&mut state);
            state.recipe = "r".into();
            state.open(Screen::Recipe);
            if edit {
                state.recipe_form(true, false);
                state.set("Timer minutes", "2");
            }
            let mut rt = Runtime::new(state, ui::view, (393., 2400.), Env::new(false, 2.));
            rt.frame(0.1);
            rt
        };
        let press = |rt: &mut Runtime<State>, key: &str| {
            let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.2)
        };
        let mut rt = open(false);
        assert!(rt.find("timer-1").is_none());
        press(&mut rt, "timer-0");
        assert!(rt.state.timers.is_pending());
        let mut rt = open(true);
        press(&mut rt, "insert-timer");
        press(&mut rt, "save-recipe");
        assert!(
            rt.state.data["recipes"][0]
                .str("recipeBody")
                .contains("\n— set 2 minute timer —")
        );
    }

    #[test]
    fn filtering_the_cookbook_by_meal() {
        let mut rt = start();
        tap(&mut rt, "Recipes", 0.1);
        tap(&mut rt, "filters", 0.2);
        tap(&mut rt, "filter-mealType-Dinner", 0.3);
        tap(&mut rt, "filters-done", 0.4);
        assert!(rt.find("recipe-r").is_none());
        assert!(rt.find("recipe-p").is_some());
    }

    #[test]
    fn copy_checked_item_to_a_different_week() {
        let mut state = State {
            offline: true,
            ..Default::default()
        };
        ui::sample(&mut state);
        state.groceries = true;
        state.open(Screen::Transfer);
        let mut rt = Runtime::new(state, ui::view, (393., 852.), Env::new(false, 2.));
        rt.frame(0.1);
        tap(&mut rt, "copy-item-g", 0.2);
        tap(&mut rt, "copy-to-b", 0.3);
        let items = rt.state.data.rows("groceryItems");
        assert_eq!(items.len(), 2);
        assert!(items[0].flag("checked"));
        assert_eq!(items[1]["checked"], false);
        assert_eq!(items[1]["weekId"], "b");
        assert_eq!(items[1]["name"], items[0]["name"]);
    }
}
