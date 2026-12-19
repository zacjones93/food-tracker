//! Subscription status comes from the active household's server entitlements.
use crate::{
    Fields, Screen, State,
    ui::{Page, Theme},
};
use rune::Tx;
impl State {
    pub fn open_plans(&mut self) {
        self.open(Screen::Plans)
    }
}
pub fn plans(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Subscription");
    let access = &s.data["entitlements"];
    let apple = access.rows("providers").iter().any(|v| v == "apple");
    p.add(t.title(if apple || access.str("source") == "stripe" {
        "List To Ladle Pro"
    } else {
        "List To Ladle Free"
    }));
    p.add(t.label(s.data["activeTeam"].str("name")));
    if let Some(count) = access["usage"]["weeksRemaining"].as_u64() {
        p.add(t.small(format!("{count} free weeks remaining")));
    }
    if apple {
        p.add(url(
            t,
            "Manage Apple subscription",
            "https://apps.apple.com/account/subscriptions",
        ));
    }
    if !apple || access.rows("providers").iter().any(|v| v == "stripe") {
        p.add(url(
            t,
            "Household billing on the web",
            "https://listtoladle.com/settings/billing",
        ));
    }
    p.add(t.link("Refresh access", |s| s.sync(true)));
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
