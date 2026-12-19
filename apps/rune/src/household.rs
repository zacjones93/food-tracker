//! Administration is online-only. Never put invitations or Dial intents in the offline ledger.
use crate::{
    Fields, Screen, State, Tab, api,
    ui::{Page, Theme},
};
use rune::Tx;
use serde_json::{Value, json};

const PATH: &str = "/mobile/household";

#[derive(Default)]
pub struct Household {
    data: Value,
    confirmation: Option<(String, Value)>,
    review: Value,
    return_url: String,
    role: usize,
}

impl State {
    pub fn open_household(&mut self, screen: Screen) {
        self.household = Household::default();
        self.set("Invitation email", "");
        self.set("Dial connection link", "");
        self.open(screen);
        self.request_settings("household", "GET", PATH, Value::Null)
    }
    fn allowed(&self, permission: &str) -> bool {
        self.household
            .data
            .rows("permissions")
            .iter()
            .any(|p| p == permission)
    }
    fn send_household(&mut self, mut command: Value) {
        if self.household.data["teamId"] != self.team() {
            self.message = "Refresh your household first.".into();
            return;
        }
        let result = match command.str("action") {
            "review" => "dial-review",
            "approve" => "dial-approved",
            _ => "household-saved",
        };
        command["expectedTeamId"] = json!(self.team());
        self.request_settings(result, "POST", PATH, command);
    }
    fn confirm_household(&mut self, title: String, command: Value) {
        self.household.confirmation = Some((title, command));
        self.open(Screen::HouseholdConfirm)
    }
    pub fn household_result(&mut self, key: &str, data: Value) -> Result<(), String> {
        match key {
            "household" => {
                if !matches!(self.screen, Screen::Household | Screen::Integrations) {
                    return Ok(());
                }
                if data["teamId"] != self.team() {
                    return Err("Active household changed. Refresh and reopen settings.".into());
                }
                self.set("Household name", data.str("name"));
                self.set("Description", data.str("description"));
                let prefs = &data["preferences"];
                self.set(
                    "Monthly budget (USD)",
                    prefs["aiMonthlyBudgetUsd"].as_str().unwrap_or("10.0"),
                );
                self.set(
                    "Tokens per request",
                    &prefs["aiMaxTokensPerRequest"]
                        .as_u64()
                        .unwrap_or(4000)
                        .to_string(),
                );
                self.set(
                    "Requests per day",
                    &prefs["aiMaxRequestsPerDay"]
                        .as_u64()
                        .unwrap_or(100)
                        .to_string(),
                );
                self.household.data = data;
            }
            "dial-review" if self.screen == Screen::Integrations => {
                let mut review = data;
                review["intent"] = json!(self.household.review["intent"]);
                self.household.review = review;
            }
            "dial-approved" => {
                self.household.review = Value::Null;
                self.set("Dial connection link", "");
                self.household.return_url = data.str("returnUrl").into();
                self.message = "Approved. Return to Dial to finish connecting.".into();
            }
            "household-saved" => {
                self.household = Household::default();
                self.home(Tab::More);
                self.sync(true);
                self.message = "Household updated.".into();
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn page(s: &State, t: Theme) -> Page {
    let d = &s.household.data;
    let mut p = Page::new("Household");
    if s.pending.is_some() {
        p.add(t.label("Updating household…"));
        return p;
    }
    if d["teamId"] != s.team() {
        p.add(t.link("Retry", |s| {
            s.request_settings("household", "GET", PATH, Value::Null)
        }));
        let path = if s.screen == Screen::Integrations {
            "settings/integrations"
        } else {
            "settings/teams"
        };
        p.add(
            t.route("Open on the web", |_| {})
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    if let Ok(origin) = api::origin()
                        && tx.open_url(&format!("{origin}/{path}")).is_err()
                    {
                        s.message = "Could not open settings.".into()
                    }
                }),
        );
        return p;
    }
    match s.screen {
        Screen::HouseholdConfirm => {
            p.title = "Confirm change".into();
            if let Some((title, command)) = &s.household.confirmation {
                let command = command.clone();
                p.add(t.heading(title));
                p.add(t.label(d.str("name")));
                p.add(
                    t.primary("Confirm", move |s| s.send_household(command.clone()))
                        .key("confirm-household"),
                );
            }
            p.add(t.link("Cancel", State::back));
        }
        Screen::Integrations => integrations(s, t, &mut p),
        Screen::Members => members(s, t, &mut p),
        Screen::Preferences => preferences(s, t, &mut p),
        Screen::NewHousehold => {
            p.title = "New household".into();
            p.add(t.form(s, "New household name", false));
            p.add(t.form(s, "URL slug", false));
            p.add(t.small("Use lowercase letters, numbers and single hyphens."));
            p.add(t.form(s, "New description", true));
            p.add(t.primary("Create and switch",|s|s.send_household(json!({"action":"create","name":s.field("New household name"),"slug":s.field("URL slug"),"description":s.field("New description")}))));
        }
        _ => {
            p.add(t.title(d.str("name")));
            p.add(
                t.route(
                    format!("Members and invitations · {}", d.rows("members").len()),
                    |s| s.open(Screen::Members),
                )
                .key("members"),
            );
            if s.allowed("edit_team_settings") {
                p.add(
                    t.route("Household preferences", |s| s.open(Screen::Preferences))
                        .key("preferences"),
                );
                p.add(t.form(s, "Household name", false));
                p.add(t.form(s, "Description", true));
                p.add(t.link("Save details",|s|s.send_household(json!({"action":"edit","name":s.field("Household name"),"description":s.field("Description")}))));
            }
            if d.flag("isDefault") {
                p.add(t.small("Default household"))
            } else {
                p.add(t.link("Use as default", |s| {
                    s.send_household(json!({"action":"default"}))
                }))
            }
            p.add(t.route("Create household", |s| {
                for key in ["New household name", "New description", "URL slug"] {
                    s.set(key, "")
                }
                s.open(Screen::NewHousehold)
            }));
            for inv in d.rows("received") {
                let name = inv["team"].str("name");
                p.add(t.heading(format!("Invitation to {name}")));
                p.add(t.small(inv.str("roleId")));
                for (label, action) in [("Accept", "accept"), ("Decline", "decline")] {
                    let title = format!("{label} invitation to {name}?");
                    let cmd = json!({"action":action,"inviteId":inv["id"]});
                    p.add(t.link(label, move |s| {
                        s.confirm_household(title.clone(), cmd.clone())
                    }))
                }
            }
        }
    }
    p
}

fn members(s: &State, t: Theme, p: &mut Page) {
    p.title = "Members".into();
    let d = &s.household.data;
    if s.allowed("invite_members") {
        p.add(t.form(s, "Invitation email", false));
        p.add(
            t.segmented(&["Member", "Guest", "Admin"], s.household.role, |s, i| {
                s.household.role = i
            }),
        );
        p.add(t.primary("Invite", |s| {
            let role = ["member", "guest", "admin"][s.household.role];
            let email = s.field("Invitation email");
            s.confirm_household(
                format!("Invite {email} as {role}?"),
                json!({"action":"invite","email":email,"roleId":role}),
            )
        }));
        p.add(t.small("Invitations appear in the recipient’s household settings."));
        for inv in d.rows("sent") {
            let cmd = json!({"action":"cancel","inviteId":inv["id"]});
            let title = format!("Cancel invitation for {}?", inv.str("email"));
            p.add(
                t.link(format!("Cancel invite · {}", inv.str("email")), move |s| {
                    s.confirm_household(title.clone(), cmd.clone())
                }),
            )
        }
    }
    for member in d.rows("members") {
        let email = member["user"].str("email");
        p.add(t.heading(email));
        p.add(t.small(member.str("roleId")));
        if member["userId"] == s.user() || member["roleId"] == "owner" {
            continue;
        }
        if s.allowed("change_member_roles") {
            for role in ["guest", "member", "admin", "owner"] {
                if member["roleId"] == role
                    || (role == "owner" && s.data["activeTeam"]["roleId"] != "owner")
                {
                    continue;
                }
                let title = format!("Change {email} to {role}?");
                let cmd = json!({"action":"role","membershipId":member["id"],"roleId":role});
                p.add(t.link(format!("Make {role}"), move |s| {
                    s.confirm_household(title.clone(), cmd.clone())
                }))
            }
        }
        if s.allowed("remove_members") {
            let title = format!("Remove {email} from this household?");
            let cmd = json!({"action":"remove","membershipId":member["id"]});
            p.add(t.link("Remove member", move |s| {
                s.confirm_household(title.clone(), cmd.clone())
            }))
        }
    }
}

fn preferences(s: &State, t: Theme, p: &mut Page) {
    p.title = "Preferences".into();
    let prefs = &s.household.data["preferences"];
    p.add(t.heading("Cookbook"));
    for (label, mode) in [
        ("Household and public recipes", "all"),
        ("Household only", "team_only"),
    ] {
        p.add(t.choice(
            label,
            prefs["recipeVisibilityMode"].as_str().unwrap_or("all") == mode,
            move |s| s.send_household(json!({"action":"catalog","recipeVisibilityMode":mode})),
        ))
    }
    p.add(t.heading("New recipe visibility"));
    for (label, level) in [
        ("Private", "private"),
        ("Anyone with the link", "unlisted"),
        ("Public", "public"),
    ] {
        p.add(
            t.choice(
                label,
                prefs["defaultRecipeVisibility"]
                    .as_str()
                    .unwrap_or("public")
                    == level,
                move |s| {
                    s.confirm_household(
                        format!("Set new recipes to {level}?"),
                        json!({"action":"sharing","defaultRecipeVisibility":level}),
                    )
                },
            ),
        )
    }
    p.add(t.heading("Meal planning"));
    let auto = prefs["autoAddIngredientsToGrocery"]
        .as_bool()
        .unwrap_or(true);
    p.add(t.choice("Add ingredients to groceries", auto, move |s| {
        s.send_household(json!({"action":"ingredients","autoAddIngredientsToGrocery":!auto}))
    }));
    p.add(t.heading("Assistant"));
    let enabled = prefs.flag("aiEnabled");
    p.add(t.choice("Allow assistant", enabled, move |s| {
        s.household.data["preferences"]["aiEnabled"] = json!(!enabled)
    }));
    for key in [
        "Monthly budget (USD)",
        "Tokens per request",
        "Requests per day",
    ] {
        p.add(t.form(s, key, false))
    }
    p.add(t.primary("Save assistant settings",|s|{
        let positive=|key|s.field(key).parse::<i32>().ok().filter(|n|*n>0);
        let (Some(tokens),Some(requests))=(positive("Tokens per request"),positive("Requests per day")) else{
            s.message="Enter positive whole numbers for tokens and requests.".into();return
        };
        s.send_household(json!({"action":"assistant","aiEnabled":s.household.data["preferences"]["aiEnabled"].as_bool().unwrap_or(false),
          "aiMonthlyBudgetUsd":s.field("Monthly budget (USD)"),"aiMaxTokensPerRequest":tokens,"aiMaxRequestsPerDay":requests}))
    }))
}

fn dial_token(link: &str) -> Option<&str> {
    link.strip_prefix("https://listtoladle.com/integrations/dial/connect?")?
        .split('&')
        .find_map(|field| field.strip_prefix("intent="))
        .filter(|v| {
            (32..=500).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}

fn integrations(s: &State, t: Theme, p: &mut Page) {
    p.title = "Integrations".into();
    p.add(t.title("Dial Your Espresso"));
    for (layer, title) in [
        ("account", "Personal account"),
        ("team", "Household pairing"),
    ] {
        p.add(t.heading(title));
        let status = &s.household.data["dial"][layer];
        if status.flag("connected") {
            p.add(t.label(status.str("label")));
            if layer == "account" || s.allowed("edit_team_settings") {
                p.add(t.link("Disconnect", move |s| {
                    s.confirm_household(
                        format!("Disconnect {title}?"),
                        json!({"action":"disconnect","layer":layer}),
                    )
                }))
            }
        } else {
            p.add(t.small("Not connected"))
        }
    }
    if s.household
        .return_url
        .starts_with("https://dialyourespresso.online/")
    {
        p.add(
            t.primary("Return to Dial", |_| {})
                .on_press(|s: &mut State, tx: &mut Tx| {
                    if tx.open_url(&s.household.return_url).is_err() {
                        s.message = "Could not open Dial.".into()
                    }
                }),
        );
        return;
    }
    let review = &s.household.review;
    if review.rows("scopes").is_empty() {
        p.add(t.small(
            "Start in Dial Your Espresso and paste the List to Ladle connection link here.",
        ));
        p.add(t.field(s, "Dial connection link", false));
        p.add(t.primary("Review connection", |s| {
            let Some(intent) = dial_token(s.field("Dial connection link")).map(str::to_owned)
            else {
                s.message = "Paste a valid List to Ladle connection link.".into();
                return;
            };
            s.household.review = json!({"intent":intent});
            s.send_household(json!({"action":"review","intent":intent}))
        }));
    } else {
        p.add(t.heading("Requested connections"));
        for scope in review.rows("scopes") {
            if scope == "team" {
                p.add(t.label(format!(
                    "Share private coffee recipes from {} with {}",
                    s.household.data.str("name"),
                    review["team"].as_str().unwrap_or("Dial team")
                )));
            } else if scope == "account" {
                p.add(t.label(format!(
                    "Link {} to {}",
                    s.data["user"].str("email"),
                    review["account"].as_str().unwrap_or("Dial account")
                )));
            }
        }
        p.add(t.primary("Approve connection", |s| {
            s.send_household(json!({"action":"approve","intent":s.household.review["intent"]}))
        }));
        p.add(t.link("Cancel", |s| s.household.review = Value::Null))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tear_pbt::test(runs = 256)]
    fn dial_review_requires_a_list_to_ladle_link(count: u8, other_host: bool) {
        let token = "a".repeat(count.into());
        let domain = if other_host {
            "listtoladle.com.example.org"
        } else {
            "listtoladle.com"
        };
        let url = format!("https://{domain}/integrations/dial/connect?intent={token}");
        assert_eq!(dial_token(&url).is_some(), !other_host && count >= 32);
    }
    #[test]
    fn household_responses_cannot_cross_teams() {
        let mut s = State {
            screen: Screen::Household,
            data: json!({"activeTeam":{"id":"a"}}),
            ..Default::default()
        };
        assert!(
            s.household_result("household", json!({"teamId":"b","name":"Other"}))
                .is_err()
        );
        assert!(s.household.data.is_null());
        assert_eq!(s.field("Household name"), "");
    }
}

#[cfg(test)]
#[test]
#[ignore = "creates two synthetic households on the local development stack"]
fn local_household_round_trip() {
    use crate::api::{call, origin, sign_in};
    use uuid::Uuid;
    assert!(origin().unwrap().starts_with("http://localhost:"));
    let register = || {
        let email = format!("{}@example.test", Uuid::new_v4());
        let cookie=sign_in(&json!({"action":"register","firstName":"Rune","lastName":"Tester","email":email,"password":Uuid::new_v4().to_string()})).unwrap();
        (cookie, email)
    };
    let (a, _) = register();
    let (b, email) = register();
    let read = |cookie: &str| call(cookie, "GET", PATH, Value::Null).unwrap();
    let team = read(&a)["teamId"].clone();
    let send = |mut body: Value| {
        body["expectedTeamId"] = team.clone();
        call(&a, "POST", PATH, body).unwrap()
    };
    send(json!({"action":"edit","name":"Kitchen","description":"A test kitchen"}));
    send(json!({"action":"catalog","recipeVisibilityMode":"team_only"}));
    send(json!({"action":"ingredients","autoAddIngredientsToGrocery":false}));
    send(json!({"action":"sharing","defaultRecipeVisibility":"private"}));
    send(
        json!({"action":"assistant","aiEnabled":false,"aiMonthlyBudgetUsd":"10.5","aiMaxTokensPerRequest":1500,"aiMaxRequestsPerDay":20}),
    );
    send(json!({"action":"default"}));
    let data = read(&a);
    assert_eq!(data["name"], "Kitchen");
    assert_eq!(data["preferences"]["autoAddIngredientsToGrocery"], false);
    assert_eq!(data["preferences"]["recipeVisibilityMode"], "team_only");
    assert_eq!(data["preferences"]["defaultRecipeVisibility"], "private");
    assert_eq!(data["preferences"]["aiMaxRequestsPerDay"], 20);
    send(json!({"action":"invite","email":email,"roleId":"member"}));
    let other = read(&b);
    let invite = &other["received"][0];
    assert!(invite.get("token").is_none());
    call(
        &b,
        "POST",
        PATH,
        json!({"expectedTeamId":other["teamId"],"action":"accept","inviteId":invite["id"]}),
    )
    .unwrap();
    let data = read(&a);
    let member = data
        .rows("members")
        .iter()
        .find(|m| m["user"]["email"] == email)
        .unwrap();
    assert!(member["user"].get("passwordHash").is_none());
    send(json!({"action":"role","membershipId":member["id"],"roleId":"guest"}));
    assert_eq!(
        read(&a).find("members", member.str("id")).unwrap()["roleId"],
        "guest"
    );
    send(json!({"action":"remove","membershipId":member["id"]}));
    assert_eq!(read(&a).rows("members").len(), 1);
    assert!(
        call(
            &a,
            "POST",
            PATH,
            json!({"expectedTeamId":other["teamId"],"action":"default"})
        )
        .is_err()
    );
    send(
        json!({"action":"create","name":"New household","slug":format!("test-{}",Uuid::new_v4()),"description":""}),
    );
    assert_ne!(read(&a)["teamId"], team);
    for cookie in [a, b] {
        call(&cookie, "POST", "", json!({"action":"logout"})).unwrap();
    }
}
