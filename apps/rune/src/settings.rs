use crate::{Change, Fields, Kind, Mutation, Screen, State, api, ui::*};
use rune::Tx;
use serde_json::{Value, json};
use std::sync::mpsc::{self, Receiver};

#[derive(Default)]
pub struct Settings {
    pub installation: String,
    permission: Option<Receiver<rune_notify::Permission>>,
    sessions: Value,
    preview: Value,
    push_token: Option<String>,
    pub push: bool,
    pub renew_push: bool,
    pub check_permission: bool,
    denied: bool,
    requesting: bool,
}
impl Settings {
    pub fn registration(&self, token: Option<&str>) -> Value {
        let mut data = json!({"bundleId":"com.wodsmith.listtoladle","installationId":self.installation,
            "environment":option_env!("LADLE_APNS_ENV").unwrap_or("sandbox")});
        if let Some(token) = token {
            data["token"] = json!(token)
        }
        data
    }
}
impl State {
    pub fn request_settings(
        &mut self,
        tag: &'static str,
        method: &'static str,
        path: &'static str,
        body: Value,
    ) {
        let cookie = self.cookie.clone();
        self.job(move || {
            let result = api::call(&cookie, method, path, body)?;
            Ok(if tag == "deleted" && result.flag("deleted") {
                Change::Deleted
            } else {
                Change::Settings(tag.into(), result)
            })
        })
    }
    fn secret(&self, key: &str) -> String {
        self.inputs
            .get(key)
            .map(|v| v.text.clone())
            .unwrap_or_default()
    }
    pub fn settings_result(&mut self, key: &str, data: Value) -> Result<(), String> {
        match key {
            "chat" | "chats" | "renamed" | "chat-deleted" => self.history_result(key, data),
            "usage" if self.screen == Screen::Usage && self.assistant_block().is_none() => {
                if let Some(index) = data["period"].as_u64().filter(|v| *v < 4) {
                    self.usage = Some((index as usize, data["report"].clone()));
                }
            }
            "household" | "household-saved" | "dial-review" | "dial-approved" => {
                self.household_result(key, data)?
            }
            "sessions" => self.settings.sessions = data,
            "revoke" => {
                self.request_settings("sessions", "GET", "/mobile/account/sessions", Value::Null)
            }
            "profile" => {
                self.back();
                self.sync(true)
            }
            "password" => {
                self.inputs.remove("Current password");
                self.inputs.remove("New password");
                self.message = "Password updated.".into()
            }
            "preview" => self.settings.preview = data,
            "push" => {
                let before = self.settings.push;
                self.settings.push = data.flag("registered");
                if let Some(vault) = &self.vault {
                    vault.set_notification_user(if self.settings.push {
                        self.user()
                    } else {
                        ""
                    })?
                }
                if before == self.settings.push {
                    return Ok(());
                }
                self.message = if self.settings.push {
                    "Notifications enabled."
                } else {
                    "Notifications disabled."
                }
                .into();
            }
            "forgot" => self.message = "Check your email for a password reset link.".into(),
            _ => {}
        }
        Ok(())
    }
    pub fn forgot(&mut self) {
        self.request_settings(
            "forgot",
            "POST",
            "/mobile/auth/forgot-password",
            json!({"email":self.field("Email")}),
        )
    }
    fn enable_push(&mut self) {
        self.check_notifications(true)
    }
    fn check_notifications(&mut self, request: bool) {
        self.settings.requesting = request;
        let (sender, receiver) = mpsc::channel();
        self.settings.permission = Some(receiver);
        let wake = self.wake.clone();
        let callback = move |result| {
            let _ = sender.send(result);
            if let Some(w) = wake {
                w()
            }
        };
        if request {
            rune_notify::request_permission(callback)
        } else {
            rune_notify::permission(callback)
        }
    }
    pub fn poll_notifications(&mut self, tx: &mut Tx) -> bool {
        if self.settings.check_permission
            && self.authenticated()
            && self.settings.permission.is_none()
            && option_env!("LADLE_APNS_ENV").is_some()
        {
            self.settings.check_permission = false;
            self.check_notifications(false);
        }
        if self.pending.is_none()
            && self.authenticated()
            && let Some(token) = self.settings.push_token.take()
        {
            self.request_settings(
                "push",
                "PUT",
                "/mobile/push-device",
                self.settings.registration(Some(&token)),
            );
            return true;
        }
        let Some(r) = self
            .settings
            .permission
            .as_ref()
            .and_then(|r| r.try_recv().ok())
        else {
            return false;
        };
        self.settings.permission = None;
        self.settings.denied = r == rune_notify::Permission::Denied;
        let requested = std::mem::take(&mut self.settings.requesting);
        if r.is_allowed()
            && self.feature("pushNotifications")
            && (requested || self.settings.renew_push)
        {
            self.settings.renew_push = false;
            tx.register_remote_notifications()
        } else if requested && !r.is_allowed() {
            self.message = "Allow notifications in iOS Settings to receive reminders.".into()
        }
        true
    }
    pub fn push_token(&mut self, result: Result<Vec<u8>, String>) {
        if !self.authenticated() {
            return;
        }
        match result {
            Ok(token) => {
                self.settings.push_token = Some(token.iter().map(|b| format!("{b:02x}")).collect())
            }
            Err(_) => self.message = "Could not register this device for notifications.".into(),
        }
    }
    fn library_form(&mut self, template: bool, id: &str) {
        let record = self
            .data
            .find(
                if template {
                    "groceryTemplates"
                } else {
                    "recipeBooks"
                },
                id,
            )
            .cloned()
            .unwrap_or_default();
        self.set("Name", record.str("name"));
        let mut items = vec![];
        for group in record.rows("template") {
            items.push(format!("# {}", group.str("category")));
            for item in group.rows("items") {
                items.push(item.str("name").to_owned())
            }
        }
        self.set("Items", &items.join("\n"));
        self.draft = record;
        self.open(if template {
            Screen::TemplateEditor
        } else {
            Screen::BookEditor
        })
    }
    fn save_library(&mut self) {
        let template = self.screen == Screen::TemplateEditor;
        let kind = if template {
            Kind::GroceryTemplate
        } else {
            Kind::RecipeBook
        };
        let name = self.field("Name");
        if name.is_empty() {
            self.message = "Enter a name.".into();
            return;
        }
        let mut payload = json!({"name":name});
        if template {
            let groups=crate::library::parse_sections(self.field("Items")).into_iter().enumerate().map(|(order,g)|{
                let items=g.rows("items").iter().enumerate().map(|(i,name)|json!({"order":i,"name":name})).collect::<Vec<_>>();
                json!({"category":if g.str("title").is_empty(){"Other"}else{g.str("title")},"order":order,"items":items})
            }).collect::<Vec<_>>();
            if groups.is_empty() {
                self.message = "Add at least one grocery item.".into();
                return;
            }
            payload["template"] = json!(groups);
        }
        let id = self.draft.str("id");
        let edit = if id.is_empty() {
            Mutation::create(kind, payload)
        } else {
            Mutation::change(kind, id, payload)
        };
        if self.edit(vec![edit]) {
            self.back()
        }
    }
}

fn session_device(agent: &str) -> String {
    if let Some(platform) = agent.strip_prefix("ListToLadle/") {
        return format!("List To Ladle · {platform}");
    }
    let device = ["iPhone", "iPad", "Android", "Macintosh", "Windows", "Linux"]
        .into_iter()
        .find(|name| agent.contains(name));
    let browser = [
        ("Edg/", "Edge"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ]
    .into_iter()
    .find_map(|(id, name)| agent.contains(id).then_some(name));
    match (browser, device) {
        (Some(browser), Some(device)) => format!("{browser} · {device}"),
        (Some(name), _) | (_, Some(name)) => name.into(),
        _ => "Unknown device".into(),
    }
}

pub fn more(s: &State, t: Theme) -> Page {
    let mut p = Page::new("More");
    match s.screen {
        Screen::Home => {
            p.add(t.heading("Library"));
            p.add(t.route(
                format!("Recipe books · {}", s.data.rows("recipeBooks").len()),
                |s| s.open(Screen::Books),
            ));
            p.add(t.route(
                format!(
                    "Grocery templates · {}",
                    s.data.rows("groceryTemplates").len()
                ),
                |s| s.open(Screen::TemplateList),
            ));
            p.add(t.heading("Household"));
            #[cfg(target_os = "ios")]
            p.add(t.route("Subscription", State::open_plans));
            for team in s.data.rows("teams") {
                let id = team.str("id").to_owned();
                p.add(t.choice(team.str("name"), id == s.team(), move |s| {
                    if id != s.team() {
                        s.switch(id.clone())
                    }
                }))
            }
            p.add(t.small(format!("{} changes waiting to sync", s.ledger.queue.len())));
            p.add(t.route("Account and sessions", |s| {
                let user = s.data["user"].clone();
                s.set("First name", user.str("firstName"));
                s.set("Last name", user.str("lastName"));
                s.open(Screen::Account)
            }));
            if cfg!(target_os = "ios") && s.feature("pushNotifications") {
                p.add(t.heading("Notifications"));
                if option_env!("LADLE_APNS_ENV").is_none() {
                    p.add(t.small("Push notifications require a signed device build."))
                } else if s.settings.denied {
                    p.add(t.small("Notifications are turned off in iOS Settings."));
                    p.add(t.link("Open iOS Settings", |_| {}).on_press(
                        |s: &mut State, tx: &mut Tx| {
                            if tx.open_url("app-settings:").is_err() {
                                s.message =
                                    "Open Settings, then Notifications and List To Ladle.".into()
                            }
                        },
                    ))
                } else if s.settings.push {
                    p.add(t.link("Disable for this account", |s| {
                        s.request_settings(
                            "push",
                            "DELETE",
                            "/mobile/push-device",
                            s.settings.registration(None),
                        )
                    }))
                } else {
                    p.add(t.link("Enable push notifications", State::enable_push))
                }
                p.add(t.small("Receive household schedule reminders on this device. You can turn them off at any time."))
            }
            if s.assistant_block().is_none() {
                p.add(t.route("Assistant usage", |s| {
                    s.open(Screen::Usage);
                    load_usage(s, 1);
                }))
            }
            p.add(
                t.route("Manage household", |s| s.open_household(Screen::Household))
                    .key("manage-household"),
            );
            p.add(
                t.route("Integrations", |s| s.open_household(Screen::Integrations))
                    .key("integrations"),
            );
            p.add(t.heading("About"));
            for (label, path) in [
                ("Support", "support"),
                ("Privacy", "privacy"),
                ("Terms", "terms"),
            ] {
                p.add(
                    t.route(label, |_| {})
                        .on_press(move |s: &mut State, tx: &mut Tx| {
                            if tx
                                .open_url(&format!("https://listtoladle.com/{path}"))
                                .is_err()
                            {
                                s.message = "Cannot open this link.".into()
                            }
                        }),
                )
            }
            p.add(t.link("Sign out", State::sign_out))
        }
        Screen::Books | Screen::TemplateList => {
            let template = s.screen == Screen::TemplateList;
            p.title = if template {
                "Grocery templates"
            } else {
                "Recipe books"
            }
            .into();
            p.action(t.tool("Add", &PLUS, move |s| s.library_form(template, "")));
            let records = s.data.rows(if template {
                "groceryTemplates"
            } else {
                "recipeBooks"
            });
            if records.is_empty() {
                p.add(t.heading(if template {
                    "No grocery templates"
                } else {
                    "No recipe books"
                }))
            }
            for v in records {
                let id = v.str("id").to_owned();
                p.add(t.route(v.str("name"), move |s| s.library_form(template, &id)))
            }
        }
        Screen::BookEditor | Screen::TemplateEditor => {
            let template = s.screen == Screen::TemplateEditor;
            p.title = if template {
                "Grocery template"
            } else {
                "Recipe book"
            }
            .into();
            p.action(t.link("Save", State::save_library));
            p.add(t.form(s, "Name", false));
            if template {
                p.add(t.form(s, "Items", true));
                p.add(t.small(
                    "Put each item on a separate line. Start a category with # and a space.",
                ))
            } else if !s.draft.str("id").is_empty() {
                for r in s
                    .data
                    .rows("recipes")
                    .iter()
                    .filter(|r| r["recipeBookId"] == s.draft["id"])
                {
                    let id = r.str("id").to_owned();
                    p.add(crate::library::recipe_row(r, t, false, move |s| {
                        s.recipe = id.clone();
                        s.open(Screen::Recipe)
                    }))
                }
            }
            if !s.draft.str("id").is_empty() {
                p.add(t.link("Delete", move |s| {
                    s.confirm = Some((
                        if template {
                            Kind::GroceryTemplate
                        } else {
                            Kind::RecipeBook
                        },
                        s.draft.str("id").into(),
                    ));
                    s.open(Screen::Confirm)
                }))
            }
        }
        Screen::Account => {
            p.title = "Account and sessions".into();
            p.add(t.heading(s.data["user"].str("email")));
            p.add(t.form(s, "First name", false));
            p.add(t.form(s, "Last name", false));
            p.add(t.primary("Save profile", |s| {
                s.request_settings(
                    "profile",
                    "PATCH",
                    "/mobile/account",
                    json!({"firstName":s.field("First name"),"lastName":s.field("Last name")}),
                )
            }));
            p.add(t.route("Sessions", |s| {
                s.open(Screen::Sessions);
                s.request_settings("sessions", "GET", "/mobile/account/sessions", Value::Null)
            }));
            p.add(t.heading("Change password"));
            p.add(t.form(s, "Current password", false));
            p.add(t.form(s, "New password", false));
            p.add(t.link("Update password",|s|s.request_settings("password","POST","/mobile/account/password",json!({"currentPassword":s.secret("Current password"),"password":s.secret("New password")}))));
            p.add(t.link("Sign out", State::sign_out));
            p.add(t.route("Delete account", |s| {
                s.inputs.remove("Password");
                s.inputs.remove("Type DELETE");
                s.settings.preview = Value::Null;
                s.open(Screen::Deletion);
                s.request_settings("preview", "GET", "/mobile/account", Value::Null)
            }));
        }
        Screen::Deletion => {
            p.title = "Delete account".into();
            p.add(t.label(
                "This permanently removes your account, local household data and memberships.",
            ));
            let impact = &s.settings.preview;
            for (key, label) in [
                ("deletedTeams", "Delete"),
                ("leftTeams", "Leave"),
                ("ownershipTransferRequired", "Transfer ownership first"),
            ] {
                for team in impact.rows(key) {
                    p.add(t.label(format!("{label} · {}", team.str("name"))))
                }
            }
            if impact.flag("canDelete") {
                p.add(t.form(s, "Password", false));
                p.add(t.form(s, "Type DELETE", false));
                if s.field("Type DELETE") == "DELETE" && !s.field("Password").is_empty() {
                    p.add(
                        t.primary("Permanently delete account", |s| {
                            s.request_settings(
                                "deleted",
                                "DELETE",
                                "/mobile/account",
                                json!({"confirmation":"DELETE","password":s.secret("Password")}),
                            )
                        })
                        .fill(t.danger),
                    )
                }
            }
        }
        Screen::Sessions => {
            p.title = "Sessions".into();
            for session in s.settings.sessions.rows("sessions") {
                let id = session.str("id").to_string();
                let device = session_device(session.str("userAgent"));
                p.add(t.heading(if session.flag("current") {
                    format!("{device} · This device")
                } else {
                    device
                }));
                if let Some(created) = session["createdAt"]
                    .as_i64()
                    .and_then(|ms| time::OffsetDateTime::from_unix_timestamp(ms / 1000).ok())
                {
                    let local = created.to_offset(
                        time::UtcOffset::local_offset_at(created).unwrap_or(time::UtcOffset::UTC),
                    );
                    p.add(t.small(format!(
                        "Signed in {} at {:02}:{:02} {}",
                        local.date(),
                        local.hour(),
                        local.minute(),
                        local.offset()
                    )));
                }
                if !session.str("ip").is_empty() {
                    p.add(t.small(session.str("ip")));
                }
                if !session.flag("current") {
                    p.add(t.link("Sign out this device", move |s| {
                        s.request_settings(
                            "revoke",
                            "DELETE",
                            "/mobile/account/sessions",
                            json!({"id":id}),
                        )
                    }))
                }
            }
            p.add(t.link("Sign out other devices", |s| {
                s.request_settings(
                    "revoke",
                    "DELETE",
                    "/mobile/account/sessions",
                    json!({"id":"others"}),
                )
            }));
        }
        _ => {}
    }
    p
}

fn load_usage(s: &mut State, index: usize) {
    if s.assistant_block().is_some() {
        return;
    }
    let period = ["day", "week", "month", "all"][index];
    let cookie = s.cookie.clone();
    s.job(move || {
        let report = api::call(
            &cookie,
            "GET",
            &format!("/ai-usage/analytics?period={period}"),
            Value::Null,
        )?;
        Ok(Change::Settings(
            "usage".into(),
            json!({"period":index,"report":report}),
        ))
    })
}

pub fn usage(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Assistant usage");
    if s.assistant_block().is_some() {
        p.add(t.label("Assistant unavailable"));
        return p;
    }
    let index = s.usage.as_ref().map_or(1, |(i, _)| *i);
    p.add(t.segmented(&["Day", "Week", "Month", "All"], index, load_usage));
    if s.pending.is_some() {
        p.add(t.small("Loading usage…"));
        return p;
    }
    let Some((_, report)) = &s.usage else {
        p.add(t.link("Retry", |s| load_usage(s, 1)));
        return p;
    };
    let summary = &report["summary"];
    p.add(t.title(format!("{} requests", summary["totalRequests"])));
    p.add(t.label(format!(
        "{} tokens · ${} estimated",
        summary["totalTokens"],
        summary.str("totalCost")
    )));
    p.add(t.small(format!(
        "{} input · {} output",
        summary["totalInputTokens"], summary["totalOutputTokens"]
    )));
    for (heading, rows, key) in [
        ("Daily use", "dailyStats", "date"),
        ("By model", "modelStats", "model"),
        ("By member", "userStats", "userName"),
    ] {
        if report.rows(rows).is_empty() {
            continue;
        }
        p.add(t.heading(heading));
        for item in report.rows(rows) {
            p.add(t.label(item.str(key)));
            p.add(t.small(format!(
                "{} requests · {} tokens · ${:.4}",
                item["requests"],
                item["tokens"],
                item["cost"].as_f64().unwrap_or_default()
            )))
        }
    }
    if !report.rows("recentRequests").is_empty() {
        p.add(t.heading("Recent requests"));
        for item in report.rows("recentRequests") {
            p.add(t.label(format!("{} · {}", item.str("model"), item.str("endpoint"))));
            p.add(t.small(format!(
                "{} · {} tokens · ${}",
                item.str("createdAt").get(..10).unwrap_or_default(),
                item["tokens"],
                item.str("cost")
            )))
        }
    }
    p
}
