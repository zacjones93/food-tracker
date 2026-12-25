use crate::{Fields, Kind, Screen, State, Tab};
use rune::{
    Color, Cx, El, Family, Icon, ScrollSpec, TextEdit, TextStyle, col, el, hex, icon, row, text,
    text_input,
};
#[cfg(debug_assertions)]
use serde_json::json;

macro_rules! symbol{
    ($name:ident,$path:literal)=>{pub static $name:Icon=Icon{name:stringify!($name),view:24.,body:concat!("<path fill='none' stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round' d='",$path,"'/>")};}
}
symbol!(
    CART,
    "M2 3H5L8 16H19L22 7H6M10 20A1 1 0 1 1 8 20A1 1 0 1 1 10 20M19 20A1 1 0 1 1 17 20A1 1 0 1 1 19 20"
);
symbol!(PLUS, "M12 4V20M4 12H20");
symbol!(BACK, "M15 4L7 12L15 20");
symbol!(DOWN, "M5 9L12 16L19 9");
symbol!(UP, "M5 15L12 8L19 15");
symbol!(
    TRASH,
    "M4 6H20M9 6V3H15V6M6 6L7 21H17L18 6M10 10V17M14 10V17"
);
symbol!(NEXT, "M9 5L16 12L9 19");
symbol!(
    PLAN,
    "M4 5H20Q21 5 21 6V20Q21 21 20 21H4Q3 21 3 20V6Q3 5 4 5ZM3 10H21M8 3V7M16 3V7M8 14H9M13 14H14M8 17H9"
);
symbol!(
    BOOK,
    "M12 6Q8 3 2 5V20Q8 18 12 21Q16 18 22 20V5Q16 3 12 6V21"
);
symbol!(
    STARS,
    "M10 3Q10 12 2 13Q10 14 10 22Q11 14 19 13Q11 12 10 3ZM19 2V8M16 5H22"
);
symbol!(MORE, "M5 12H5.8M11.6 12H12.4M18.2 12H19");
symbol!(
    SYNC,
    "M20 10A8 8 0 0 0 5 8M4 4V9H9M4 14A8 8 0 0 0 19 16M20 20V15H15"
);
symbol!(CIRCLE, "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12Z");
symbol!(
    CHECK,
    "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM8 12L11 15L16 9"
);
symbol!(SHARE, "M12 3V15M7 7L12 2L17 7M7 10H4V22H20V10H17");
symbol!(
    CLOCK,
    "M21 13A8 8 0 1 1 5 13A8 8 0 1 1 21 13ZM13 9V13L15.5 15M10 2H16M13 2V5"
);
symbol!(FOLDER, "M2 6H10L12 8H22V20H2ZM12 11V17M9 14H15");

#[derive(Clone, Copy)]
pub struct Theme {
    pub paper: Color,
    pub ink: Color,
    pub secondary: Color,
    pub accent: Color,
    pub surface: Color,
    pub border: Color,
    pub danger: Color,
    pub scale: f32,
}
pub struct Page {
    pub title: String,
    pub actions: El,
    pub list: El,
}
impl Page {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            actions: row().center_y(),
            list: col().gap(12.).w_full().px(16.).py(18.),
        }
    }
    pub fn add(&mut self, e: El) {
        self.list = std::mem::replace(&mut self.list, col()).child(e)
    }
    pub fn action(&mut self, e: El) {
        self.actions = std::mem::replace(&mut self.actions, row()).child(e)
    }
}
impl Theme {
    pub fn new(dark: bool, scale: f32) -> Self {
        let pair = |light: &str, night: &str| hex(if dark { night } else { light }).unwrap();
        Self {
            scale,
            ink: pair("#2D1F3D", "#FEFBF6"),
            paper: pair("#FEFBF6", "#201928"),
            accent: pair("#6B4E71", "#B8A9C9"),
            secondary: pair("#504435", "#C9BEB0"),
            surface: pair("#F5EFE6", "#2D2435"),
            border: pair("#E4D9C0", "#4C3E57"),
            danger: pair("#A72C36", "#FF8B86"),
        }
    }
    pub fn font(self, sz: f32, weight: f32) -> TextStyle {
        TextStyle::new(sz * self.scale, weight)
    }
    pub fn label(self, title: impl Into<String>) -> El {
        text(title.into())
            .font(self.font(16., 400.))
            .color(self.ink)
            .wrap()
    }
    pub fn title(self, title: impl Into<String>) -> El {
        self.label(title)
            .font(self.font(33., 400.).family(Family::Named("Georgia")))
    }
    pub fn heading(self, title: impl Into<String>) -> El {
        self.label(title).font(self.font(20., 650.)).pt(10.)
    }
    pub fn small(self, title: impl Into<String>) -> El {
        self.label(title)
            .font(self.font(13., 450.))
            .color(self.secondary)
    }
    pub fn surface(self) -> El {
        col()
            .radius(12.)
            .w_full()
            .border(0.5, self.border)
            .fill(self.surface)
    }
    pub fn press(self, label: impl Into<String>, f: impl Fn(&mut State) + 'static) -> El {
        let label = label.into();
        el().min_h(44.)
            .min_w(44.)
            .focusable(true)
            .role("button")
            .label(label)
            .press(self.accent.alpha(0.12))
            .radius(9.)
            .on_press(f)
    }
    pub fn tool(self, name: &str, glyph: &'static Icon, f: impl Fn(&mut State) + 'static) -> El {
        self.press(name, f)
            .center()
            .child(icon(glyph, 22.).color(self.accent))
    }
    pub fn link(self, label: impl Into<String>, f: impl Fn(&mut State) + 'static) -> El {
        let label = label.into();
        self.press(label.clone(), f).center().px(6.).child(
            self.label(label)
                .color(self.accent)
                .font(self.font(16., 550.)),
        )
    }
    pub fn primary(self, label: &str, f: impl Fn(&mut State) + 'static) -> El {
        self.press(label, f)
            .w_full()
            .center()
            .min_h(50.)
            .fill(self.accent)
            .child(
                self.label(label)
                    .font(self.font(17., 600.))
                    .color(self.paper),
            )
    }
    pub fn choice(
        self,
        label: impl Into<String>,
        selected: bool,
        f: impl Fn(&mut State) + 'static,
    ) -> El {
        let label = label.into();
        self.press(label.clone(), f)
            .checked(selected)
            .min_h(49.)
            .px(12.)
            .w_full()
            .child(
                row()
                    .center_y()
                    .w_full()
                    .gap(8.)
                    .child(self.label(label).grow(1.).min_w(0.))
                    .child(icon(if selected { &CHECK } else { &CIRCLE }, 20.).color(self.accent)),
            )
    }
    pub fn route(self, label: impl Into<String>, f: impl Fn(&mut State) + 'static) -> El {
        let label = label.into();
        self.press(label.clone(), f)
            .w_full()
            .px(14.)
            .min_h(50.)
            .fill(self.surface)
            .child(
                row()
                    .center_y()
                    .w_full()
                    .gap(8.)
                    .child(self.label(label).grow(1.).min_w(0.))
                    .child(icon(&NEXT, 14.).color(self.secondary)),
            )
    }
    pub fn field(self, s: &State, key: &str, multi: bool) -> El {
        let name = key;
        let key = key.to_owned();
        let secure = matches!(
            key.as_str(),
            "Password" | "Current password" | "New password"
        );
        let empty = move || {
            if secure {
                TextEdit::default().secure()
            } else {
                TextEdit::default()
            }
        };
        let mut input = text_input(s.inputs.get(&key).unwrap_or(&empty()), self.font(16., 400.))
            .key(key.clone())
            .label(key.clone())
            .placeholder(key.clone(), self.secondary)
            .color(self.ink)
            .caret(self.accent, self.accent.alpha(0.2))
            .on_edit(move |s: &mut State| s.inputs.entry(key.clone()).or_insert_with(empty))
            .w_full()
            .min_h(if multi { 96. } else { 46. })
            .px(12.)
            .py(10.)
            .radius(10.)
            .fill(self.surface)
            .border(0.5, self.border);
        if !multi {
            input = input.single_line()
        }
        match name {
            "Email" => input
                .input_mode(rune::InputMode::Email)
                .autofill(rune::Autofill::Username),
            "Password" if s.register => input.autofill(rune::Autofill::NewPassword),
            "Current password" | "Password" => input.autofill(rune::Autofill::CurrentPassword),
            "New password" => input.autofill(rune::Autofill::NewPassword),
            "Week number" | "Lead days" | "Timer minutes" => {
                input.input_mode(rune::InputMode::Numeric)
            }
            "Recipe link" => input.input_mode(rune::InputMode::Url),
            "Name or tag" | "Find recipes" => input.input_mode(rune::InputMode::Search),
            _ => input,
        }
    }
    pub fn form(self, s: &State, key: &str, multi: bool) -> El {
        col()
            .w_full()
            .gap(4.)
            .child(self.small(key))
            .child(self.field(s, key, multi).placeholder("", self.secondary))
    }
    pub fn segmented(
        self,
        items: &[&'static str],
        selected: usize,
        f: fn(&mut State, usize),
    ) -> El {
        let mut group = row()
            .padding(3.)
            .w_full()
            .gap(3.)
            .radius(12.)
            .fill(self.border.alpha(0.7));
        for (i, name) in items.iter().enumerate() {
            group = group.child(
                self.press(*name, move |s| f(s, i))
                    .grow(1.)
                    .min_w(0.)
                    .checked(i == selected)
                    .center()
                    .fill(if i == selected {
                        self.paper
                    } else {
                        self.paper.alpha(0.)
                    })
                    .child(self.label(*name).font(self.font(14., 550.))),
            );
        }
        group
    }
    pub fn header(self, eyebrow: &str, title: &str, detail: &str, s: &State) -> El {
        let status = if s.offline {
            "Offline".into()
        } else if !s.ledger.queue.is_empty() {
            format!("{} pending", s.ledger.queue.len())
        } else if s.background.is_some() {
            "Syncing".into()
        } else {
            "Synced".into()
        };
        col()
            .gap(7.)
            .w_full()
            .child(
                row()
                    .center_y()
                    .justify_between()
                    .child(self.small(eyebrow.to_uppercase()).color(self.accent))
                    .child(self.small(status)),
            )
            .child(self.title(title))
            .child(self.label(detail).color(self.secondary))
            .pb(12.)
    }
}
fn destination(s: &State, t: Theme) -> Page {
    if !s.authenticated() {
        let mut p = Page::new("List to Ladle");
        if s.vault.is_none() && s.pending.is_some() {
            p.add(t.label("Opening your household…"));
            return p;
        }
        if let Some(logo) = &s.logo {
            p.add(
                el().size(76., 76.)
                    .radius(18.)
                    .fill(hex("#2D1F3D").unwrap())
                    .pixels(logo.pixels()),
            )
        }
        p.add(t.title(if s.register {
            "Make room at the table"
        } else {
            "Welcome back"
        }));
        p.add(
            t.label(if s.register {
                "Keep recipes, meal plans, and grocery lists in one shared kitchen."
            } else {
                "Your kitchen stays useful offline and catches up when you reconnect."
            })
            .color(t.secondary),
        );
        if s.register {
            p.add(t.form(s, "First name", false));
            p.add(t.form(s, "Last name", false))
        }
        p.add(t.form(s, "Email", false));
        p.add(t.form(s, "Password", false));
        let label = if s.register {
            "Create account"
        } else {
            "Sign in"
        };
        p.add(t.primary(label, State::login));
        if !s.register {
            p.add(t.link("Forgot password?", State::forgot))
        }
        p.add(t.link(
            if s.register {
                "Already have an account? Sign in"
            } else {
                "New to List To Ladle? Create an account"
            },
            |s| s.register = !s.register,
        ));
        return p;
    }
    if let Some(menu) = crate::menu::menu(s, s.screen) {
        return menu.page(t);
    }
    if s.screen == Screen::Confirm {
        let mut p = Page::new("Confirm deletion");
        p.add(t.heading("Delete this permanently?"));
        p.add(t.label("This change will sync to your household."));
        p.add(
            t.primary("Delete", |s| {
                if let Some((kind, id)) = s.confirm.clone() {
                    if s.edit(vec![crate::Mutation::change(
                        kind,
                        &id,
                        serde_json::Value::Null,
                    )]) {
                        s.confirm = None;
                        s.home(if kind == Kind::Week {
                            Tab::Plan
                        } else {
                            Tab::Recipes
                        })
                    }
                }
            })
            .fill(t.danger),
        );
        p.add(t.link("Cancel", State::back));
        return p;
    }
    match s.screen {
        Screen::Home => match s.tab {
            Tab::Groceries => crate::kitchen::shopping(s, t),
            Tab::Plan => crate::planner::schedule(s, t),
            Tab::Recipes => crate::library::recipes(s, t),
            Tab::Assistant => crate::assistant::conversation(s, t),
            Tab::More => crate::settings::more(s, t),
        },
        Screen::Select
        | Screen::Recipe
        | Screen::RecipeEditor
        | Screen::RecipeMenu
        | Screen::Relations
        | Screen::Filter
        | Screen::Sort
        | Screen::WeekPicker
        | Screen::DayPicker => crate::library::detail(s, t),
        Screen::TemplateList
        | Screen::Account
        | Screen::Sessions
        | Screen::Deletion
        | Screen::Books
        | Screen::BookEditor
        | Screen::TemplateEditor => crate::settings::more(s, t),
        #[cfg(target_os = "ios")]
        Screen::Plans => crate::store::plans(s, t),
        Screen::Household
        | Screen::Members
        | Screen::Preferences
        | Screen::NewHousehold
        | Screen::Integrations
        | Screen::HouseholdConfirm => crate::household::page(s, t),
        Screen::Usage => crate::settings::usage(s, t),
        Screen::Chats => crate::assistant::conversation(s, t),
        _ => crate::planner::week(s, t),
    }
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::new(cx.system_dark(), cx.system_text_scale().max(0.9));
    let [top, right, bottom, left] = cx.safe_area();
    let keyboard = cx.keyboard_inset();
    let p = destination(s, t);
    let mut root = col()
        .w_full()
        .h_full()
        .pt(top + 4.)
        .pb(bottom.max(keyboard) + 4.)
        .pl(left)
        .pr(right)
        .fill(t.paper);
    let mut bar = row().center_y().px(8.).w_full().min_h(48.);
    if s.authenticated() && !s.history.is_empty() {
        bar = bar.child(t.tool("Back", &BACK, State::back).key("back"))
    } else if s.authenticated() {
        bar = bar.child(t.tool("Refresh", &SYNC, |s| s.sync(true)))
    }
    root = root.child(
        bar.child(
            el().grow(1.)
                .min_w(0.)
                .center()
                .child(t.label(p.title).font(t.font(16., 640.)).truncate()),
        )
        .child(p.actions),
    );
    if let Some(conflict) = &s.ledger.conflict
        && s.authenticated()
    {
        let mut prompt = t.surface().padding(12.).gap(6.).child(t.label(format!(
            "{} changed on another device.",
            conflict.str("entityType")
        )));
        if conflict["reason"] != "deleted" {
            prompt = prompt.child(t.link("Keep my edit", |s| s.resolve(true)))
        }
        root = root.child(prompt.child(t.link("Use server version", |s| s.resolve(false))))
    }
    if !s.message.is_empty() {
        let mut note = col().w_full().px(14.).child(t.small(&s.message));
        if s.authenticated() && !s.ledger.queue.is_empty() && !s.offline && s.background.is_none() {
            note = note.child(t.link("Discard failed change", |s| s.resolve(false)))
        }
        root = root.child(note)
    }
    let key = format!("{:?}-{:?}-{}", s.tab, s.screen, s.week);
    let mut content = col()
        .key(key)
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default())
        .child(p.list);
    if !cx.system_reduced_motion() && !rune::is_headless() && !cfg!(test) {
        let fade = rune::Curve::tween(0.14, rune::Easing::EASE_OUT);
        content = content
            .transition(rune::Transition::opacity())
            .transition_motion(fade, fade);
    }
    root = root.child(content);
    if s.authenticated()
        && s.tab == Tab::Groceries
        && s.screen == Screen::Home
        && let Some(bar) = crate::kitchen::undo_bar(s, t)
    {
        root = root.child(bar)
    }
    if s.authenticated()
        && keyboard == 0.
        && matches!(s.screen, Screen::Home | Screen::Recipe | Screen::Week)
    {
        let mut nav = row().w_full().gap(3.).px(8.).py(5.);
        for (tab, title, image) in [
            (Tab::Plan, "Plan", &PLAN),
            (Tab::Groceries, "Groceries", &CART),
            (Tab::Recipes, "Recipes", &BOOK),
            (Tab::Assistant, "Assistant", &STARS),
            (Tab::More, "More", &MORE),
        ] {
            // App Review: households without the assistant see no locked feature.
            if tab == Tab::Assistant && s.assistant_hidden() {
                continue;
            }
            let active = s.tab == tab;
            let color = if active { t.accent } else { t.secondary };
            nav = nav.child(
                t.press(title, move |s| s.home(tab))
                    .key(title)
                    .checked(active)
                    .grow(1.)
                    .min_w(0.)
                    .center()
                    .child(
                        col()
                            .center()
                            .gap(4.)
                            .child(icon(image, 22.).color(color))
                            .child(
                                t.small(title)
                                    .font(t.font(12., if active { 650. } else { 450. }))
                                    .color(color),
                            ),
                    ),
            )
        }
        root = root.child(el().w_full().h(0.5).fill(t.border)).child(nav)
    }
    root
}

#[cfg(debug_assertions)]
pub fn sample(s: &mut State) {
    s.cookie = "preview".into();
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("../test/workspace.json")).unwrap();
    data["weeks"][0] = json!({"id":"w","name":"Dec 13th - 20th, 2026","emoji":"🥘","startDate":"2026-12-13","endDate":"2026-12-20","status":"current"});
    data["weeks"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"b","status":"upcoming","name":"Holiday week","emoji":"🎄"}));
    data["recipes"][0]["emoji"] = json!("🍝");
    data["recipes"][0]["recipeBody"] = json!(
        "Boil the spaghetti in salted water.\n— set 9 minute timer —\nToss with lemon and oil."
    );
    data["recipes"][0]["ingredients"]
        .as_array_mut()
        .unwrap()
        .push(json!({"title":"Sauce","items":["Olive oil","Garlic"]}));
    data["recipes"].as_array_mut().unwrap().push(json!({"id":"p","name":"Pumpkin soup","emoji":"🍲","mealType":"Dinner","difficulty":"Easy"}));
    data["groceryItems"][0]["category"] = json!("Pantry");
    data["permissions"] = json!(["edit_schedules"]);
    data["aiEnabled"] = json!(true);
    data["entitlements"] = json!({"features":{"aiAssistant":true}});
    s.data = data.clone();
    std::sync::Arc::make_mut(&mut s.ledger).server = data;
    s.week = "w".into();
}
#[cfg(debug_assertions)]
pub const SCENES: &[(&str, fn(&mut State))] = &[
    ("plan", sample),
    ("shopping", |s| {
        sample(s);
        s.home(Tab::Groceries)
    }),
    ("week", |s| {
        sample(s);
        s.open(Screen::Week)
    }),
    ("week-menu", |s| {
        sample(s);
        s.open(Screen::Week);
        s.open(Screen::WeekMenu)
    }),
    ("groceries", |s| {
        sample(s);
        s.open(Screen::Week);
        s.groceries = true
    }),
    ("recipes", |s| {
        sample(s);
        s.home(Tab::Recipes)
    }),
    ("sections", |s| {
        sample(s);
        s.home(Tab::Recipes);
        s.recipe = "r".into();
        s.open(Screen::Recipe);
        s.recipe_form(true, false)
    }),
    ("recipe", |s| {
        sample(s);
        s.home(Tab::Recipes);
        s.recipe = "r".into();
        s.open(Screen::Recipe)
    }),
    ("picker", |s| {
        sample(s);
        s.day = "2026-12-14".into();
        s.open(Screen::RecipePicker)
    }),
    ("calendar", |s| {
        sample(s);
        s.week_form(false);
        s.selector = "startDate".into();
        s.open(Screen::Calendar)
    }),
    ("new-week", |s| {
        sample(s);
        s.week_form(false)
    }),
];
#[cfg(not(debug_assertions))]
pub const SCENES: &[(&str, fn(&mut State))] = &[];
