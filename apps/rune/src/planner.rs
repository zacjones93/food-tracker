use crate::{Fields, Kind, Mutation, Screen, State, Tab, ui::*};
use rune::{El, col, icon, row};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::{Date, Duration, OffsetDateTime, macros::format_description};

pub fn date(s: &str) -> Option<Date> {
    Date::parse(s.get(..10)?, format_description!("[year]-[month]-[day]")).ok()
}
pub(crate) fn today() -> Date {
    OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .date()
}
fn short(d: Date) -> String {
    d.format(format_description!(
        "[month repr:short] [day padding:none], [year]"
    ))
    .unwrap_or_default()
}
pub fn day_name(s: &str) -> String {
    date(s)
        .and_then(|d| {
            d.format(format_description!(
                "[weekday repr:long], [month repr:short] [day padding:none]"
            ))
            .ok()
        })
        .unwrap_or("Unscheduled".into())
}
fn week_name(start: Date, end: Date) -> String {
    fn ordinal(n: u8) -> String {
        format!(
            "{n}{}",
            match (n % 100, n % 10) {
                (11..=13, _) => "th",
                (_, 1) => "st",
                (_, 2) => "nd",
                (_, 3) => "rd",
                _ => "th",
            }
        )
    }
    let month = |d: Date| {
        d.format(format_description!("[month repr:short]"))
            .unwrap_or_default()
    };
    if start.month() == end.month() {
        format!(
            "{} {} - {}, {}",
            month(start),
            ordinal(start.day()),
            ordinal(end.day()),
            start.year()
        )
    } else {
        format!(
            "{} {} - {} {}, {}",
            month(start),
            start.day(),
            month(end),
            end.day(),
            start.year()
        )
    }
}
fn range(w: &Value) -> String {
    match (date(w.str("startDate")), date(w.str("endDate"))) {
        (Some(a), Some(b)) => format!("{} – {}", short(a), short(b)),
        _ => String::new(),
    }
}
fn group(entry: &Value, shopping: bool) -> String {
    if shopping {
        entry["category"]
            .as_str()
            .filter(|c| !c.is_empty())
            .unwrap_or("Other")
            .into()
    } else {
        entry
            .str("scheduledDate")
            .get(..10)
            .unwrap_or_default()
            .to_string()
    }
}
pub fn days(data: &Value, w: &Value) -> Vec<String> {
    let mut days = BTreeSet::new();
    days.insert(String::new());
    let start = date(w.str("startDate"));
    let end = date(w.str("endDate"));
    if let (Some(a), Some(b)) = (start.or(end), end.or(start)) {
        for i in 0..366 {
            let Some(d) = a.min(b).checked_add(Duration::days(i)) else {
                break;
            };
            if d > a.max(b) {
                break;
            }
            days.insert(d.to_string());
        }
    }
    for entry in data
        .rows("weekRecipes")
        .iter()
        .filter(|m| m["weekId"] == w["id"])
    {
        days.insert(group(entry, false));
    }
    days.into_iter().collect()
}
fn categories(s: &State) -> BTreeSet<String> {
    s.data
        .rows("groceryItems")
        .iter()
        .filter(|m| m["weekId"] == s.week)
        .map(|m| group(m, true))
        .chain(s.empty_categories.iter().cloned())
        .collect()
}
fn in_group(s: &State, name: &str, shopping: bool) -> Vec<Value> {
    let mut items = s
        .data
        .rows(if shopping {
            "groceryItems"
        } else {
            "weekRecipes"
        })
        .iter()
        .filter(|e| e["weekId"] == s.week && group(e, shopping) == name)
        .cloned()
        .collect::<Vec<_>>();
    items.sort_by_key(|v| v["order"].as_u64().unwrap_or(0));
    items
}
fn nullable(value: &str) -> Value {
    if value.is_empty() {
        Value::Null
    } else {
        json!(value)
    }
}
pub fn next_order(data: &Value, week: &str) -> u64 {
    data.rows("groceryItems")
        .iter()
        .filter(|i| i["weekId"] == week)
        .filter_map(|i| i["order"].as_u64())
        .max()
        .map_or(0, |v| v + 1)
}
fn template_items(data: &Value, id: &str, week: &str) -> Vec<Mutation> {
    let Some(t) = data.find("groceryTemplates", id) else {
        return vec![];
    };
    let mut next = std::collections::HashMap::<String, u64>::new();
    for item in data
        .rows("groceryItems")
        .iter()
        .filter(|i| i["weekId"] == week)
    {
        let order = next.entry(group(item, true)).or_default();
        *order = (*order).max(item["order"].as_u64().unwrap_or(0) + 1);
    }
    let mut edits = Vec::new();
    for section in t.rows("template") {
        let category = group(section, true);
        let order = next.entry(category.clone()).or_default();
        for item in section.rows("items") {
            let name = item.str("name").trim();
            if name.is_empty() {
                continue;
            }
            edits.push(Mutation::create(
                Kind::GroceryItem,
                json!({
                    "weekId":week,"name":name,"category":category,"order":*order
                }),
            ));
            *order += 1;
        }
    }
    edits
}
impl State {
    pub fn select_week(&mut self, id: String) {
        self.week = id;
        self.groceries = false;
        self.collapsed.clear();
        self.empty_categories.clear();
        self.home(Tab::Plan);
        self.open(Screen::Week)
    }
    pub fn week_form(&mut self, edit: bool) {
        let now = today();
        let sunday = now + Duration::days(7 - i64::from(now.weekday().number_days_from_sunday()));
        self.draft = if edit {
            self.data
                .find("weeks", &self.week)
                .cloned()
                .unwrap_or_default()
        } else {
            json!({"status":"upcoming"})
        };
        let start = date(self.draft.str("startDate")).unwrap_or(sunday);
        let end = date(self.draft.str("endDate")).unwrap_or(start + Duration::days(6));
        let name = self.draft["name"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| week_name(start, end));
        let emoji = self.draft["emoji"].as_str().unwrap_or("📅").to_owned();
        self.set("Name", &name);
        self.set("Emoji", &emoji);
        if !edit {
            self.draft["startDate"] = json!(start.to_string());
            self.draft["endDate"] = json!(end.to_string());
        }
        self.set(
            "Week number",
            &self.draft["weekNumber"]
                .as_u64()
                .unwrap_or(start.iso_week() as u64)
                .to_string(),
        );
        self.template.clear();
        self.open(Screen::WeekEditor)
    }
    fn shift(&mut self, key: &str, delta: i64) {
        let Some(value) =
            date(self.draft.str(key)).and_then(|d| d.checked_add(Duration::days(delta)))
        else {
            return;
        };
        if key == "startDate" {
            // Move both boundaries together, retaining custom and legacy durations.
            if let Some(end) = date(self.draft.str("endDate")) {
                let Some(next) = end.checked_add(Duration::days(delta)) else {
                    return;
                };
                self.draft["endDate"] = json!(next.to_string());
            }
            self.set("Week number", &value.iso_week().to_string())
        } else if date(self.draft.str("startDate")).is_some_and(|a| a > value) {
            return;
        }
        self.draft[key] = json!(value.to_string());
        if let (Some(a), Some(b)) = (
            date(self.draft.str("startDate")),
            date(self.draft.str("endDate")),
        ) {
            self.set("Name", &week_name(a, b))
        }
    }
    fn save_week(&mut self) {
        let name = self.field("Name");
        let Ok(num) = self.field("Week number").parse::<u8>() else {
            self.message = "Enter a week number.".into();
            return;
        };
        if name.is_empty() || !(1..=53).contains(&num) {
            self.message = "Enter a name and a week number from 1 to 53.".into();
            return;
        }
        let mut payload = json!({"name":name,"emoji":self.field("Emoji"),"weekNumber":num,"status":self.draft["status"]});
        let id = self.draft.str("id");
        let original = self.data.find("weeks", id);
        for key in ["startDate", "endDate"] {
            if original.is_none_or(|week| week[key] != self.draft[key]) {
                payload[key] = self.draft[key].clone();
            }
        }
        let change = if id.is_empty() {
            Mutation::create(Kind::Week, payload)
        } else {
            Mutation::change(Kind::Week, id, payload)
        };
        let week = change.id.clone();
        let mut edits = vec![change];
        edits.extend(template_items(&self.data, &self.template, &week));
        if self.edit(edits) {
            self.select_week(week)
        }
    }
    fn add_here(&mut self, name: String) {
        if self.groceries {
            self.grocery_form("", &name)
        } else {
            self.day = name;
            self.set("Find recipes", "");
            self.open(Screen::RecipePicker)
        }
    }
    fn grocery_form(&mut self, id: &str, category: &str) {
        let item = self
            .data
            .find("groceryItems", id)
            .cloned()
            .unwrap_or_default();
        self.entry = id.into();
        self.set("Item", item.str("name"));
        self.set("Category", category);
        self.open(Screen::Grocery);
    }
    fn save_item(&mut self) {
        let name = self.field("Item");
        if name.is_empty() {
            self.message = "Enter an item name.".into();
            return;
        }
        let category = self.field("Category");
        let payload = json!({"weekId":self.week,"name":name,"category":if category.is_empty(){"Other"}else{category}});
        let mut m = if self.entry.is_empty() {
            Mutation::create(Kind::GroceryItem, payload)
        } else {
            Mutation::change(Kind::GroceryItem, &self.entry, payload)
        };
        if self.entry.is_empty() {
            m.payload["order"] = json!(in_group(self, category, true).len())
        }
        if self.edit(vec![m]) {
            self.back()
        }
    }
    fn move_entry(&mut self, id: &str, destination: &str, before: Option<&str>, shopping: bool) {
        if before == Some(id) {
            return;
        }
        let kind = if shopping {
            Kind::GroceryItem
        } else {
            Kind::WeekRecipe
        };
        let Some(entry) = self
            .data
            .find(kind.collection(), id)
            .cloned()
            .filter(|v| v["weekId"] == self.week)
        else {
            return;
        };
        let mut items = in_group(self, destination, shopping);
        items.retain(|e| e["id"] != id);
        let position = items
            .iter()
            .position(|e| Some(e.str("id")) == before)
            .unwrap_or(items.len());
        items.insert(position, entry);
        let mut edits = Vec::new();
        for (i, v) in items.iter().enumerate() {
            let mut patch = json!({"order":i});
            if v["id"] == id {
                patch[if shopping {
                    "category"
                } else {
                    "scheduledDate"
                }] = nullable(destination)
            } else if v["order"] == i {
                continue;
            }
            edits.push(Mutation::change(kind, v.str("id"), patch))
        }
        self.edit(edits);
    }
    pub fn pick_recipe(&mut self, recipe: String) {
        self.recipe = recipe;
        self.prep=self.data.rows("recipeRelations").iter().filter(|r|r["mainRecipeId"]==self.recipe).filter_map(|r|{
            let lead=r["scheduleLeadDays"].as_i64()?;
            let when=date(&self.day)?.checked_sub(Duration::days(lead))?;
            let side=self.data.find("recipes",r.str("sideRecipeId"))?;
            Some(json!({"include":true,"id":r["id"],"name":side["name"],"recipe":side["id"],"days":lead,"date":when.to_string()}))
        }).collect();
        if self.prep.is_empty() {
            self.schedule_recipe()
        } else {
            self.open(Screen::Preparation)
        }
    }
    pub fn schedule_recipe(&mut self) {
        if self
            .data
            .rows("weekRecipes")
            .iter()
            .any(|m| m["recipeId"] == self.recipe && m["weekId"] == self.week)
        {
            self.message = "Already on this plan.".into();
            return;
        }
        let main = Mutation::create(
            Kind::WeekRecipe,
            json!({"weekId":self.week,"recipeId":self.recipe,"scheduledDate":nullable(&self.day),"order":in_group(self,&self.day,false).len()}),
        );
        let parent = main.id.clone();
        let mut edits = vec![main];
        for p in self.prep.iter().filter(|p| p.flag("include")) {
            edits.push(Mutation::create(Kind::WeekRecipe,json!({"weekId":self.week,"recipeId":p["recipe"],"scheduledDate":p["date"],"scheduledForWeekRecipeId":parent,"sourceRecipeRelationId":p["id"],"order":edits.len()})))
        }
        if self.data.flag("autoAddIngredientsToGrocery") {
            let ingredients = edits
                .iter()
                .filter_map(|m| self.data.find("recipes", m.payload.str("recipeId")))
                .flat_map(crate::library::items)
                .collect::<Vec<_>>();
            let groceries = self.ingredient_edits(ingredients.iter().map(String::as_str));
            edits.extend(groceries);
        }
        if self.edit(edits) {
            if self.screen == Screen::Preparation {
                self.back()
            }
            if self.screen == Screen::DayPicker {
                self.select_week(self.week.clone())
            }
            self.prep.clear();
        }
    }
}
pub fn schedule(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Plan");
    let available = s.data["entitlements"]["usage"]["weeksRemaining"].as_u64() != Some(0);
    if available {
        p.action(
            t.tool("New week", &PLUS, |s| s.week_form(false))
                .key("new-week"),
        )
    }
    p.add(t.header(
        "Your kitchen",
        "Meal plan",
        "Decide once, then cook from a clear plan.",
        s,
    ));
    crate::kitchen::agenda(s, t, &mut p, available);
    if !available {
        p.add(t.small("Your household has used all its free weeks."));
        #[cfg(target_os = "ios")]
        p.add(t.link("View subscription", State::open_plans))
    }
    for (status, title) in [
        ("current", "Current"),
        ("upcoming", "Upcoming"),
        ("archived", "Archived"),
    ] {
        let mut weeks = s
            .data
            .rows("weeks")
            .iter()
            .filter(|w| w["status"] == status)
            .collect::<Vec<_>>();
        weeks.sort_by_key(|w| date(w.str("startDate")).unwrap_or(Date::MAX));
        if weeks.is_empty() {
            continue;
        }
        if status == "archived" {
            p.add(t.route(format!("Archived · {}", weeks.len()), |s| {
                s.archive = !s.archive
            }));
            if !s.archive {
                continue;
            }
        } else {
            p.add(t.heading(title))
        }
        for w in weeks {
            let id = w.str("id").to_owned();
            let meals = s
                .data
                .rows("weekRecipes")
                .iter()
                .filter(|m| m["weekId"] == id)
                .collect::<Vec<_>>();
            let current = status == "current";
            let count = meals.len();
            let mut info = col().grow(1.).min_w(0.).gap(4.).child(
                t.label(w.str("name"))
                    .font(t.font(if current { 20. } else { 17. }, 610.)),
            );
            if current {
                if !range(w).is_empty() {
                    info = info.child(t.small(range(w)))
                }
            } else {
                info = info.child(t.small(format!("{count} recipes")))
            }
            let mut content = t.surface().padding(16.).gap(16.).child(
                row()
                    .w_full()
                    .gap(14.)
                    .center_y()
                    .child(
                        t.label(w["emoji"].as_str().unwrap_or("📅"))
                            .font(t.font(28., 400.)),
                    )
                    .child(info)
                    .child(icon(&NEXT, 16.).color(t.secondary)),
            );
            if current {
                let mut previews = row().center_y();
                if count == 0 {
                    previews = previews.child(t.small("No recipes yet"))
                }
                for m in meals.iter().take(7) {
                    let emoji = s
                        .data
                        .find("recipes", m.str("recipeId"))
                        .and_then(|r| r["emoji"].as_str())
                        .unwrap_or("🍽️");
                    previews = previews.child(
                        col()
                            .size(36., 36.)
                            .radius(18.)
                            .fill(t.paper)
                            .center()
                            .child(t.label(emoji).font(t.font(20., 400.))),
                    )
                }
                if count > 7 {
                    previews = previews.child(t.small(format!(" +{}", count - 7)))
                }
                content = content.child(previews)
            }
            p.add(
                t.press(w.str("name"), move |s| s.select_week(id.clone()))
                    .key(format!("week-{}", w.str("id")))
                    .w_full()
                    .child(content),
            )
        }
    }
    if s.data.rows("weeks").is_empty() {
        p.add(t.heading("Plan your first week"));
        p.add(t.label("Add a week, choose recipes, and build a grocery list that works offline."));
        if available {
            p.add(t.primary("Create week", |s| s.week_form(false)))
        }
    }
    p
}
fn date_step(t: Theme, key: &'static str, title: &str, value: Date) -> El {
    row()
        .w_full()
        .center_y()
        .child(t.label(title).grow(1.))
        .child(t.tool("Previous day", &BACK, move |s| s.shift(key, -1)))
        .child(
            t.link(short(value), move |s| {
                s.selector = key.into();
                s.month = value.replace_day(1).ok();
                s.open(Screen::Calendar)
            })
            .key(key)
            .fill(t.surface),
        )
        .child(t.tool("Next day", &NEXT, move |s| s.shift(key, 1)))
}
fn calendar(s: &State, t: Theme) -> Page {
    let mut page = Page::new(if s.selector == "startDate" {
        "Start date"
    } else {
        "End date"
    });
    let selected = date(s.draft.str(&s.selector)).unwrap_or_else(today);
    let first = s.month.unwrap_or_else(|| selected.replace_day(1).unwrap());
    let previous = first.previous_day().and_then(|d| d.replace_day(1).ok());
    let next = first
        .checked_add(Duration::days(31))
        .and_then(|d| d.replace_day(1).ok());
    let heading = first
        .format(format_description!("[month repr:long] [year]"))
        .unwrap_or_default();
    page.add(
        row()
            .w_full()
            .center_y()
            .justify_between()
            .child(t.tool("Previous month", &BACK, move |s| s.month = previous))
            .child(t.heading(heading))
            .child(t.tool("Next month", &NEXT, move |s| s.month = next)),
    );
    let cell = || rune::el().grow(1.).w(0.).min_w(0.).center();
    let mut titles = row().w_full();
    for name in ["S", "M", "T", "W", "T", "F", "S"] {
        titles = titles.child(cell().child(t.small(name)))
    }
    page.add(titles);
    let offset = i64::from(first.weekday().number_days_from_sunday());
    let start = date(s.draft.str("startDate"));
    for week in 0..6 {
        let mut line = row().w_full();
        let mut populated = false;
        for weekday in 0..7 {
            let Some(day) = first
                .checked_add(Duration::days(week * 7 + weekday - offset))
                .filter(|d| d.month() == first.month())
            else {
                line = line.child(cell());
                continue;
            };
            populated = true;
            let number = day.day().to_string();
            let day_cell = if s.selector == "endDate" && start.is_some_and(|d| day < d) {
                cell()
                    .min_h(44.)
                    .child(t.label(number).color(t.secondary.alpha(0.5)))
            } else {
                let chosen = day == selected;
                let mut button = t
                    .press(day_name(&day.to_string()), move |s| {
                        s.shift(&s.selector.clone(), (day - selected).whole_days());
                        s.back()
                    })
                    .key(day.to_string())
                    .w(0.)
                    .min_w(0.)
                    .grow(1.)
                    .center()
                    .checked(chosen);
                if chosen {
                    button = button.fill(t.accent)
                } else if day == today() {
                    button = button.border(1., t.accent)
                }
                button.child(t.label(number).color(if chosen { t.paper } else { t.ink }))
            };
            line = line.child(day_cell)
        }
        if populated {
            page.add(line)
        }
    }
    page
}
fn editor(s: &State, t: Theme) -> Page {
    let new = s.draft.str("id").is_empty();
    let mut p = Page::new(if new { "New week" } else { "Edit week" });
    p.action(t.link("Save", State::save_week).key("save-week"));
    p.add(t.heading("Week"));
    p.add(t.form(s, "Name", false));
    p.add(t.form(s, "Emoji", false));
    p.add(t.segmented(
        &["Current", "Upcoming", "Archived"],
        match s.draft.str("status") {
            "current" => 0,
            "archived" => 2,
            _ => 1,
        },
        |s, i| s.draft["status"] = json!(["current", "upcoming", "archived"][i]),
    ));
    p.add(t.heading("Dates"));
    for (key, title) in [("startDate", "Starts"), ("endDate", "Ends")] {
        if let Some(d) = date(s.draft.str(key)) {
            p.add(date_step(t, key, title, d))
        } else {
            p.add(t.link(format!("{title} · Set date"), move |s| {
                let fallback = if key == "startDate" {
                    date(s.draft.str("endDate")).map(|d| d - Duration::days(6))
                } else {
                    date(s.draft.str("startDate")).map(|d| d + Duration::days(6))
                };
                s.draft[key] = json!(fallback.unwrap_or_else(today).to_string());
            }))
        }
    }
    p.add(t.small("New weeks include seven days. Changing the start moves both dates. Change the end to adjust the length."));
    p.add(t.form(s, "Week number", false));
    if new && !s.data.rows("groceryTemplates").is_empty() {
        p.add(t.heading("Grocery template"));
        p.add(t.choice("None", s.template.is_empty(), |s| s.template.clear()));
        for v in s.data.rows("groceryTemplates") {
            let id = v.str("id").to_string();
            p.add(t.choice(v.str("name"), s.template == id, move |s| {
                s.template = id.clone()
            }));
            if v["id"] == s.template {
                for g in v.rows("template") {
                    p.add(t.label(g.str("category")));
                    for i in g.rows("items") {
                        p.add(t.small(format!("• {}", i.str("name"))))
                    }
                }
            }
        }
    }
    p
}
#[derive(Clone)]
struct Drag {
    week: String,
    id: String,
    shopping: bool,
}
fn drop_area(mut e: El, s: &State, t: Theme, name: String, before: Option<String>) -> El {
    let target = (name.clone(), before.clone());
    if s.drop_target.as_ref() == Some(&target) {
        e = e
            .fill(t.accent.alpha(0.14))
            .border(1.5, t.accent)
            .radius(10.);
    }
    e = e.on_payload_hover(move |s: &mut State, hover, _| {
        if hover.over() {
            s.drop_target = Some(target.clone())
        } else if s.drop_target.as_ref() == Some(&target) {
            s.drop_target = None
        }
    });
    let shopping = s.groceries;
    e.on_payload_drop_as(move |s: &mut State, m: &Drag, _, _| {
        if s.week == m.week && shopping == m.shopping {
            s.move_entry(&m.id, &name, before.as_deref(), shopping)
        }
    })
}
fn entries(s: &State, t: Theme, p: &mut Page, w: &Value) {
    let shop = s.groceries;
    let groups = if shop {
        categories(s).into_iter().collect()
    } else {
        days(&s.data, w)
    };
    if groups.is_empty() {
        p.add(t.heading("Grocery list is clear"));
        p.add(t.label("Add ingredients as you plan, or create a category first."));
        p.add(t.primary("Add item", |s| s.add_here("Other".into())))
    }
    for name in &groups {
        let items = in_group(s, name, shop);
        if !shop && name.is_empty() && items.is_empty() && groups.len() > 1 {
            continue;
        }
        let title = if shop { name.clone() } else { day_name(name) };
        let mut head = row().w_full().gap(6.).center_y();
        let n = name.clone();
        if shop {
            head = head.child(t.tool(
                "Collapse or expand",
                if s.collapsed.contains(name) {
                    &NEXT
                } else {
                    &DOWN
                },
                move |s| {
                    if !s.collapsed.remove(&n) {
                        s.collapsed.insert(n.clone());
                    }
                },
            ))
        }
        head = head.child(
            t.small(title.to_uppercase())
                .font(t.font(13., 600.))
                .grow(1.)
                .min_w(0.),
        );
        if !items.is_empty() {
            head = head.child(t.small(items.len().to_string()))
        }
        if !shop
            && let Some(d) = date(name)
            && (date(w.str("startDate")).is_some_and(|v| d < v)
                || date(w.str("endDate")).is_some_and(|v| d > v))
        {
            head = head.child(t.small("OUTSIDE RANGE"))
        }
        let n = name.clone();
        head = head.child(
            t.tool(&format!("Add to {title}"), &PLUS, move |s| {
                s.add_here(n.clone())
            })
            .key(format!("add-{name}")),
        );
        p.add(drop_area(head, s, t, name.clone(), None));
        if shop && s.collapsed.contains(name) {
            continue;
        }
        if items.is_empty() {
            let n = name.clone();
            let target = if shop {
                t.link("Remove empty category", move |s| {
                    s.empty_categories.remove(&n);
                })
            } else {
                t.link("Drop a meal here", move |s| s.add_here(n.clone()))
            };
            p.add(drop_area(
                target
                    .key(format!("drop-{name}"))
                    .w_full()
                    .min_h(52.)
                    .border(1., t.border),
                s,
                t,
                name.clone(),
                None,
            ));
            continue;
        }
        let mut list = t.surface().py(5.);
        for item in items {
            let id = item.str("id").to_string();
            let f = if shop { "checked" } else { "made" };
            let done = item.flag(f);
            let kind = if shop {
                Kind::GroceryItem
            } else {
                Kind::WeekRecipe
            };
            let id1 = id.clone();
            let rid = item.str("recipeId").to_string();
            let recipe = s.data.find("recipes", &rid);
            let title = recipe
                .map(|r| r.str("name"))
                .unwrap_or_else(|| item.str("name"));
            let checkbox = t
                .tool(
                    &format!("{} {title}", if done { "Undo" } else { "Complete" }),
                    if done { &CHECK } else { &CIRCLE },
                    move |s| {
                        s.edit(vec![Mutation::change(kind, &id1, json!({(f):!done}))]);
                    },
                )
                .role("checkbox")
                .checked(done);
            let mut info = col().gap(4.).w_full().child(
                t.label(title)
                    .font(t.font(16., if done { 400. } else { 590. }))
                    .color(if done { t.secondary } else { t.ink }),
            );
            if let Some(parent) = s
                .data
                .find("weekRecipes", item.str("scheduledForWeekRecipeId"))
                .and_then(|v| s.data.find("recipes", v.str("recipeId")))
            {
                info = info.child(t.small(format!("Prep for {}", parent.str("name"))))
            }
            let mut content = row().center_y().w_full().gap(8.);
            if let Some(r) = recipe {
                content = content.child(
                    t.label(r["emoji"].as_str().unwrap_or("🍽️"))
                        .font(t.font(23., 400.)),
                )
            }
            let id2 = id.clone();
            let n = name.clone();
            let body = t
                .press(title, move |s| {
                    if shop {
                        s.grocery_form(&id2, &n)
                    } else {
                        s.recipe = rid.clone();
                        s.open(Screen::Recipe)
                    }
                })
                .grow(1.)
                .min_w(0.)
                .child(content.child(info.min_w(0.).shrink()))
                .drag_payload(Drag {
                    week: s.week.clone(),
                    id: id.clone(),
                    shopping: shop,
                });
            let key = id.clone();
            let actions = t.tool(&format!("Actions for {title}"), &MORE, move |s| {
                s.entry = key.clone();
                s.open(Screen::MealMenu)
            });
            let line = row()
                .key(id.clone())
                .center_y()
                .min_h(60.)
                .w_full()
                .child(checkbox)
                .child(body)
                .child(actions);
            list = list.child(drop_area(line, s, t, name.clone(), Some(id)))
        }
        p.add(list);
    }
    if shop {
        p.add(t.link("New category", |s| {
            s.set("Category", "");
            s.open(Screen::Category)
        }));
        if !s.data.rows("groceryTemplates").is_empty() {
            p.add(t.route("Apply grocery template", |s| s.open(Screen::Templates)))
        }
    }
}

pub fn actions(s: &State, w: &Value) -> Option<crate::menu::Menu> {
    let shop = s.groceries;
    let kind = if shop {
        Kind::GroceryItem
    } else {
        Kind::WeekRecipe
    };
    let Some(entry) = s.data.find(kind.collection(), &s.entry) else {
        return None;
    };
    let name = group(entry, shop);
    let title = if shop {
        entry.str("name")
    } else {
        s.data
            .find("recipes", entry.str("recipeId"))
            .map(|r| r.str("name"))
            .unwrap_or("Meal")
    };
    let mut p = crate::menu::Menu::new(title);
    if shop {
        let n = name.clone();
        p.add("Edit item", None, move |s| {
            s.grocery_form(&s.entry.clone(), &n)
        })
    } else if let Some(r) = s.data.find("recipes", entry.str("recipeId")) {
        let ingredients = crate::library::items(r);
        if !ingredients.is_empty() {
            p.add("Add ingredients to groceries", None, move |s| {
                s.shop(&ingredients)
            })
        }
    }
    let peers = in_group(s, &name, shop);
    if let Some(i) = peers.iter().position(|v| v["id"] == s.entry) {
        for (show, label, before) in [
            (i > 0, "Move up", peers.get(i.saturating_sub(1))),
            (i + 1 < peers.len(), "Move down", peers.get(i + 2)),
        ] {
            if !show {
                continue;
            }
            let before = before.map(|v| v.str("id").to_owned());
            let dest = name.clone();
            p.add(label, None, move |s| {
                s.move_entry(&s.entry.clone(), &dest, before.as_deref(), shop);
            })
        }
    }

    let groups = if shop {
        categories(s).into_iter().collect()
    } else {
        days(&s.data, w)
    };
    for dest in groups {
        let title = if shop { dest.clone() } else { day_name(&dest) };
        p.add(&format!("Move to {title}"), Some(dest == name), move |s| {
            s.move_entry(&s.entry.clone(), &dest, None, shop);
        })
    }
    p.add(
        if shop { "Remove item" } else { "Remove meal" },
        None,
        move |s| {
            let mut changes = Vec::new();
            if !shop {
                for m in s
                    .data
                    .rows("weekRecipes")
                    .iter()
                    .filter(|m| m["scheduledForWeekRecipeId"] == s.entry)
                {
                    changes.push(Mutation::change(
                        Kind::WeekRecipe,
                        m.str("id"),
                        json!({"scheduledForWeekRecipeId":null,"sourceRecipeRelationId":null}),
                    ));
                }
            }
            changes.push(Mutation::change(kind, &s.entry, Value::Null));
            s.edit(changes);
        },
    );
    Some(p)
}

pub fn week(s: &State, t: Theme) -> Page {
    if s.screen == Screen::Calendar {
        return calendar(s, t);
    }
    if s.screen == Screen::WeekEditor {
        return editor(s, t);
    }
    let Some(w) = s.data.find("weeks", &s.week) else {
        return Page::new("Week unavailable");
    };
    let mut p = Page::new(w.str("name"));
    match s.screen {
        Screen::Week => {
            if s.assistant_block().is_none() && !s.week.starts_with("local-") {
                p.action(t.tool("Ask Ladle", &STARS, |s| s.ask(true)))
            }
            if s.groceries {
                p.action(t.tool("New category", &FOLDER, |s| {
                    s.set("Category", "");
                    s.open(Screen::Category)
                }))
            }
            p.action(t.tool(
                if s.groceries {
                    "Add item"
                } else {
                    "Add recipe"
                },
                &PLUS,
                |s| {
                    s.add_here(if s.groceries {
                        "Other".into()
                    } else {
                        String::new()
                    })
                },
            ));
            p.action(t.tool("More", &MORE, |s| s.open(Screen::WeekMenu)));
            p.add(
                t.label(w["emoji"].as_str().unwrap_or("📅"))
                    .font(t.font(42., 400.)),
            );
            p.add(t.title(w.str("name")));
            if !range(w).is_empty() {
                p.add(t.small(range(w)))
            }
            p.add(
                t.segmented(&["Meals", "Groceries"], usize::from(s.groceries), |s, i| {
                    s.groceries = i == 1
                }),
            );
            entries(s, t, &mut p, w)
        }
        Screen::Grocery => {
            p.title = if s.entry.is_empty() {
                "New item"
            } else {
                "Edit item"
            }
            .into();
            p.action(t.link("Save", State::save_item));
            p.add(t.form(s, "Item", false));
            p.add(t.form(s, "Category", false));
            for cat in categories(s) {
                p.add(
                    t.choice(&cat.clone(), cat == s.field("Category"), move |s| {
                        s.set("Category", &cat)
                    }),
                )
            }
        }
        Screen::Category => {
            p.title = "New category".into();
            p.add(t.form(s, "Category", false));
            p.action(t.link("Save", |s| {
                let cat = s.field("Category").to_string();
                if cat.is_empty() || categories(s).iter().any(|v| v.eq_ignore_ascii_case(&cat)) {
                    s.message = "Enter a new category name.".into();
                    return;
                }
                s.empty_categories.insert(cat);
                s.back()
            }))
        }
        Screen::Transfer => {
            p.title = "Copy grocery items".into();
            p.add(t.heading(format!("{} selected", s.transfer.len())));
            p.add(t.small("Copies start unchecked. The original list stays intact."));
            p.add(t.link("Clear selection", |s| s.transfer.clear()));
            for cat in categories(s) {
                let items = in_group(s, &cat, true);
                if items.is_empty() {
                    continue;
                }
                p.add(t.heading(cat));
                for (label, unchecked) in [("Select all", false), ("Select unchecked", true)] {
                    let ids: Vec<_> = items
                        .iter()
                        .map(|i| (i.str("id").to_owned(), i.flag("checked")))
                        .collect();
                    p.add(t.link(label, move |s| {
                        for (id, checked) in &ids {
                            if unchecked && *checked {
                                s.transfer.remove(id);
                            } else {
                                s.transfer.insert(id.clone());
                            }
                        }
                    }))
                }
                for item in items {
                    let id = item.str("id").to_owned();
                    p.add(
                        t.choice(item.str("name"), s.transfer.contains(&id), move |s| {
                            if !s.transfer.remove(&id) {
                                s.transfer.insert(id.clone());
                            }
                        })
                        .key(format!("copy-item-{}", item.str("id"))),
                    )
                }
            }
            if !s.transfer.is_empty() {
                p.add(t.heading("Copy to"));
                let targets = s.data.rows("weeks").iter().filter(|v| v["id"] != s.week);
                if targets.clone().next().is_none() {
                    p.add(t.small("Create another week to copy these items."))
                }
                for v in targets {
                    let dest = v.str("id").to_owned();
                    let key = format!("copy-to-{dest}");
                    p.add(
                        t.route(v.str("name"), move |s| {
                            let offset = next_order(&s.data, &dest);
                            let edits = s
                                .data
                                .rows("groceryItems")
                                .iter()
                                .filter(|i| {
                                    i["weekId"] == s.week && s.transfer.contains(i.str("id"))
                                })
                                .enumerate()
                                .map(|(n, i)| {
                                    Mutation::create(
                                        Kind::GroceryItem,
                                        json!({
                                            "weekId":dest,"category":i["category"],"name":i["name"],
                                            "checked":false,"order":offset+n as u64
                                        }),
                                    )
                                })
                                .collect();
                            if s.edit(edits) {
                                s.transfer.clear();
                                s.back()
                            }
                        })
                        .key(key),
                    )
                }
            }
        }
        Screen::Templates => {
            p.title = "Grocery template".into();
            for v in s.data.rows("groceryTemplates") {
                let id = v.str("id").to_owned();
                p.add(t.route(v.str("name"), move |s| {
                    if s.edit(template_items(&s.data, &id, &s.week)) {
                        s.back()
                    }
                }))
            }
        }
        Screen::RecipePicker => {
            p.title = format!("Add to {}", day_name(&s.day));
            p.action(t.link("Done", State::back));
            p.add(t.field(s, "Find recipes", false));
            let query = s.field("Find recipes").to_lowercase();
            let mut found = 0;
            for r in s.data.rows("recipes").iter().filter(|r| {
                crate::cookbook::matches_query(r, &query)
                    && !s
                        .data
                        .rows("weekRecipes")
                        .iter()
                        .any(|m| m["weekId"] == s.week && m["recipeId"] == r["id"])
            }) {
                let id = r.str("id").to_owned();
                p.add(crate::library::recipe_row(r, t, true, move |s| {
                    s.pick_recipe(id.clone())
                }));
                found += 1;
            }
            if found == 0 {
                p.add(t.heading(if query.is_empty() {
                    "All recipes added"
                } else {
                    "No recipes found"
                }))
            }
            p.add(t.link("Create recipe", |s| s.recipe_form(false, false)));
        }
        Screen::Preparation => {
            p.title = "Schedule preparation".into();
            p.add(t.label("Choose which preparation recipes to add before this meal."));
            for (i, prep) in s.prep.iter().enumerate() {
                p.add(t.choice(prep.str("name"), prep.flag("include"), move |s| {
                    s.prep[i]["include"] = json!(!s.prep[i].flag("include"))
                }));
                if prep.flag("include") {
                    let d = date(prep.str("date")).unwrap_or_else(today);
                    p.add(
                        row()
                            .center_y()
                            .justify_between()
                            .child(t.tool("Previous day", &BACK, move |s| {
                                s.prep[i]["date"] = json!((d - Duration::days(1)).to_string())
                            }))
                            .child(t.label(short(d)))
                            .child(t.tool("Next day", &NEXT, move |s| {
                                s.prep[i]["date"] = json!((d + Duration::days(1)).to_string())
                            })),
                    )
                }
            }
            p.add(t.primary("Add to schedule", State::schedule_recipe))
        }
        _ => {}
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weeks_keep_their_length_across_daylight_saving() {
        let mut s = State::default();
        s.week_form(false);
        let delta = date("2026-03-08").unwrap() - date(s.draft.str("startDate")).unwrap();
        s.shift("startDate", delta.whole_days());
        assert_eq!(s.draft["endDate"], "2026-03-14");
        s.shift("startDate", 7);
        assert_eq!(s.draft["startDate"], "2026-03-15");
        assert_eq!(s.draft["endDate"], "2026-03-21");
        s.shift("endDate", 3);
        s.shift("startDate", 1);
        assert_eq!(s.draft["endDate"], "2026-03-25");
        s.week = "w".into();
        s.data = json!({"weeks":[{"id":"w","startDate":"2026-03-08","endDate":"2026-03-15"}]});
        s.week_form(true);
        assert_eq!(s.draft["endDate"], "2026-03-15");
        s.data["weeks"][0]["endDate"] = Value::Null;
        s.week_form(true);
        assert!(s.draft["endDate"].is_null());
    }
    #[test]
    fn day_ranges_include_unplanned_and_outside_meals() {
        let w = json!({"id":"w","startDate":"2026-12-13","endDate":"2026-12-14"});
        let data = json!({"weekRecipes":[{"weekId":"w","scheduledDate":"2026-12-11"}]});
        assert_eq!(
            days(&data, &w),
            vec!["", "2026-12-11", "2026-12-13", "2026-12-14"]
        );
        assert_eq!(
            week_name(date("2026-12-13").unwrap(), date("2026-12-20").unwrap()),
            "Dec 13th - 20th, 2026"
        )
    }
}

#[cfg(test)]
mod template_properties {
    use super::*;

    #[tear_pbt::test(runs = 256)]
    fn copying_skips_blank_rows_and_appends_in_order(rows: Vec<bool>) {
        let items: Vec<_> = rows.iter().enumerate().map(|(i, filled)| {
            json!({"name": if *filled { format!(" Item {i} ") } else { "  ".into() }, "order":i})
        }).collect();
        let data = json!({
            "groceryTemplates":[{"id":"t","template":[{"category":"Fruit","items":items}]}],
            "groceryItems":[{"weekId":"w","category":"Fruit","order":3},{"weekId":"other","order":99}]
        });
        let edits = template_items(&data, "t", "w");
        let expected: Vec<_> = rows
            .iter()
            .enumerate()
            .filter(|(_, v)| **v)
            .map(|(i, _)| format!("Item {i}"))
            .collect();
        assert_eq!(edits.len(), expected.len());
        for (i, edit) in edits.iter().enumerate() {
            assert_eq!(
                edit.payload,
                json!({"weekId":"w","category":"Fruit","name":expected[i],"order":4+i})
            );
        }
    }
}
