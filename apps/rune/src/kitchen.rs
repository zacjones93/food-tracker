use crate::{
    Fields, Kind, Mutation, Screen, State, Tab, Tx,
    planner::{date, day_name, today},
    ui::*,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use time::Date;

fn weeks(data: &Value) -> Vec<&Value> {
    let mut weeks = data
        .rows("weeks")
        .iter()
        .filter(|w| w["status"] != "archived")
        .collect::<Vec<_>>();
    weeks.sort_by_key(|w| {
        (
            w["status"] != "current",
            date(w.str("startDate")).unwrap_or(Date::MAX),
        )
    });
    weeks
}

fn choose<'a>(weeks: &[&'a Value], selected: &str, day: Date) -> Option<&'a Value> {
    weeks
        .iter()
        .copied()
        .find(|w| w["id"] == selected)
        .or_else(|| {
            weeks.iter().copied().find(|w| {
                let start = date(w.str("startDate"));
                let end = date(w.str("endDate"));
                match (start.or(end), end.or(start)) {
                    (Some(a), Some(b)) => (a.min(b)..=a.max(b)).contains(&day),
                    _ => false,
                }
            })
        })
        .or_else(|| weeks.first().copied())
}

struct Meal<'a> {
    day: Date,
    entry: &'a Value,
    recipe: &'a Value,
    prep: bool,
}

fn meals(data: &Value, now: Date) -> Vec<Meal<'_>> {
    let active: HashSet<_> = weeks(data).into_iter().map(|w| w.str("id")).collect();
    let recipes: HashMap<_, _> = data
        .rows("recipes")
        .iter()
        .map(|r| (r.str("id"), r))
        .collect();
    let mut meals = data
        .rows("weekRecipes")
        .iter()
        .filter_map(|entry| {
            let day = date(entry.str("scheduledDate"))?;
            if !(0..8).contains(&(day - now).whole_days()) || !active.contains(entry.str("weekId"))
            {
                return None;
            }
            Some(Meal {
                day,
                entry,
                recipe: *recipes.get(entry.str("recipeId"))?,
                prep: !entry.str("scheduledForWeekRecipeId").is_empty()
                    || !entry.str("sourceRecipeRelationId").is_empty(),
            })
        })
        .collect::<Vec<_>>();
    meals.sort_by_key(|m| (m.day, m.entry["order"].as_i64().unwrap_or_default()));
    meals
}

pub fn agenda(s: &State, t: Theme, p: &mut Page, available: bool) {
    let now = today();
    let entries = meals(&s.data, now);
    p.add(t.heading(format!("Today · {}", day_name(&now.to_string()))));
    let dinner = featured_dinner(&entries, now);
    if let Some(dinner) = dinner {
        let id = dinner.recipe.str("id").to_string();
        let title = if dinner.day == now {
            "Tonight’s dinner".to_string()
        } else {
            format!("Next dinner · {}", day_name(&dinner.day.to_string()))
        };
        let name = dinner.recipe.str("name");
        let status = if dinner.entry.flag("made") {
            " · Made"
        } else {
            ""
        };
        p.add(
            t.press(format!("{title} · {name}"), move |s| {
                s.recipe = id.clone();
                s.open(Screen::Recipe)
            })
            .key(format!("agenda-{}", dinner.entry.str("id")))
            .w_full()
            .fill(t.accent)
            .padding(14.)
            .child(
                rune::col()
                    .gap(5.)
                    .child(t.small(title).color(t.paper))
                    .child(
                        t.heading(format!("{} {name}{status}", dinner.recipe.str("emoji")))
                            .color(t.paper),
                    ),
            ),
        );
    }
    let featured = dinner.map(|m| m.entry.str("id"));
    for prep in [false, true] {
        let mut found = false;
        for m in entries.iter().filter(|m| {
            m.prep == prep
                && if prep {
                    !m.entry.flag("made") && (m.day - now).whole_days() < 7
                } else {
                    m.day == now
                }
        }) {
            if prep && !found {
                p.add(t.heading("Prep ahead"))
            }
            found = true;
            if featured == Some(m.entry.str("id")) {
                continue;
            }
            let id = m.recipe.str("id").to_owned();
            let detail = if prep {
                let day = match (m.day - now).whole_days() {
                    0 => "Today".into(),
                    1 => "Tomorrow".into(),
                    _ => m.day.weekday().to_string(),
                };
                s.data
                    .find("weekRecipes", m.entry.str("scheduledForWeekRecipeId"))
                    .and_then(|v| s.data.find("recipes", v.str("recipeId")))
                    .map(|r| format!("{day} · for {}", r.str("name")))
                    .unwrap_or(day)
            } else if m.entry.flag("made") {
                "✓ Made".into()
            } else {
                m.recipe.str("mealType").into()
            };
            let name = m.recipe.str("name");
            let label = format!("{} {name}", m.recipe.str("emoji"));
            let mut card = rune::col().gap(3.).child(t.label(label.trim()));
            if !detail.is_empty() {
                card = card.child(t.small(detail))
            }
            p.add(
                t.press(name, move |s| {
                    s.recipe = id.clone();
                    s.open(Screen::Recipe)
                })
                .key(format!("agenda-{}", m.entry.str("id")))
                .w_full()
                .fill(t.surface)
                .padding(12.)
                .child(card),
            );
        }
        if !found && !prep {
            if let Some(w) = choose(&weeks(&s.data), "", now) {
                let id = w.str("id").to_owned();
                p.add(t.route("Nothing planned · Plan today's meal", move |s| {
                    s.select_week(id.clone())
                }))
            } else if available {
                p.add(t.primary("Create a week", |s| s.week_form(false)))
            }
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Shopping {
    pub selected: String,
    completed: bool,
    #[serde(skip)]
    picker: bool,
    #[serde(skip)]
    undo: Option<(String, bool, Option<f64>)>,
    #[serde(skip)]
    loaded: bool,
}

impl State {
    pub fn poll_shopping(&mut self, now: f64, tx: &mut Tx) -> bool {
        if self.authenticated() && !self.shopping.loaded {
            if let Some(v) = &self.vault {
                self.shopping = v.shopping(self.user(), self.team()).unwrap_or_default();
            }
            self.shopping.loaded = true;
        }
        if let Some((_, _, deadline)) = &mut self.shopping.undo {
            let until = *deadline.get_or_insert(now + 5.);
            if now >= until {
                self.shopping.undo = None;
                return true;
            }
            tx.wake_at(until)
        }
        false
    }
    fn remember_shopping(&mut self) {
        if let Some(v) = &self.vault
            && let Err(e) = v.save_shopping(self.user(), self.team(), &self.shopping)
        {
            self.message = e;
        }
    }
    fn can_shop(&self) -> bool {
        self.data
            .rows("permissions")
            .iter()
            .any(|v| v == "edit_schedules")
    }
    fn toggle_cart(&mut self, id: &str, checked: bool, undo: bool) {
        if !self.can_shop()
            || !self
                .data
                .find("groceryItems", id)
                .is_some_and(|i| i.flag("checked") != checked)
        {
            return;
        }
        if self.edit(vec![Mutation::change(
            Kind::GroceryItem,
            id,
            json!({"checked":checked}),
        )]) {
            self.shopping.undo = (!undo).then(|| (id.into(), checked, None))
        }
    }
}
fn category(item: &Value) -> &str {
    match item.str("category").trim() {
        "" => "Other",
        name => name,
    }
}
pub fn shopping(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Groceries");
    let options = weeks(&s.data);
    let Some(week) = choose(&options, &s.shopping.selected, today()) else {
        p.add(t.heading("No week to shop for"));
        p.add(t.link("Go to Plan", |s| s.home(Tab::Plan)));
        return p;
    };
    let editable = s.can_shop();
    let id = week.str("id").to_owned();
    let mut items = s
        .data
        .rows("groceryItems")
        .iter()
        .filter(|i| i["weekId"] == id)
        .collect::<Vec<_>>();
    if editable {
        let week_id = id.clone();
        p.action(
            t.link("Edit list", move |s| {
                s.week = week_id.clone();
                s.groceries = true;
                s.collapsed.clear();
                s.empty_categories.clear();
                s.open(Screen::Week)
            })
            .key("edit-list"),
        )
    }
    p.add(
        t.route(
            format!(
                "{} {} · {}",
                week.str("emoji"),
                week.str("name"),
                week.str("status")
            ),
            |s| s.shopping.picker = !s.shopping.picker,
        )
        .key("shopping-weeks"),
    );
    if s.shopping.picker {
        for w in options {
            let key = w.str("id").to_owned();
            let control = format!("shop-week-{key}");
            p.add(
                t.choice(w.str("name"), key == id, move |s| {
                    s.shopping.selected = key.clone();
                    s.shopping.picker = false;
                    s.shopping.undo = None;
                    s.remember_shopping()
                })
                .key(control),
            )
        }
        return p;
    }
    if !editable {
        p.add(t.small("View only. Ask a household admin for permission to check off items."))
    }
    if items.is_empty() {
        p.add(t.heading("Nothing on this list"));
        if editable {
            p.add(t.small("Use Edit list to add groceries."))
        }
        return p;
    }
    items.sort_by_cached_key(|i| {
        (
            i.flag("checked"),
            category(i).to_lowercase(),
            i["order"].as_i64().unwrap_or_default(),
        )
    });
    let remaining = items.partition_point(|i| !i.flag("checked"));
    let total = items.len();
    let count = total - remaining;
    let title = if remaining == 0 {
        "Everything’s in the cart".into()
    } else {
        format!("{remaining} left")
    };
    let mut progress = rune::row().w_full().h(6.).radius(3.).fill(t.border);
    if count > 0 {
        progress = progress.child(
            rune::el()
                .grow(count as f32)
                .h(6.)
                .fill(t.accent)
                .radius(3.),
        )
    }
    if remaining > 0 {
        progress = progress.child(rune::el().grow(remaining as f32))
    }
    p.add(
        t.surface()
            .padding(14.)
            .gap(7.)
            .child(t.heading(title))
            .child(t.small(format!("{count} of {total} in cart")))
            .child(progress),
    );
    if count > 0 && remaining > 0 {
        p.add(
            t.link(
                if s.shopping.completed {
                    "Hide cart"
                } else {
                    "Show cart"
                },
                |s| {
                    s.shopping.completed = !s.shopping.completed;
                    s.remember_shopping()
                },
            )
            .key("show-cart"),
        )
    }
    let mut last = "";
    for (n, item) in items.iter().enumerate() {
        let done = item.flag("checked");
        if done && remaining > 0 && !s.shopping.completed {
            break;
        }
        if n == remaining {
            p.add(t.heading(format!("In cart · {count}")))
        }
        if !done && category(item) != last {
            last = category(item);
            p.add(t.heading(last))
        }
        let key = item.str("id").to_owned();
        let name = item.str("name");
        if editable {
            let control = format!("cart-{key}");
            p.add(
                t.choice(name, done, move |s| s.toggle_cart(&key, !done, false))
                    .key(control)
                    .fill(t.surface),
            )
        } else {
            p.add(t.label(name))
        }
    }
    p
}
pub fn undo_bar(s: &State, t: Theme) -> Option<rune::El> {
    let (id, checked, _) = s.shopping.undo.clone()?;
    let item = s.data.find("groceryItems", &id)?;
    let week = choose(&weeks(&s.data), &s.shopping.selected, today())?;
    if !s.can_shop() || item["weekId"] != week["id"] || item.flag("checked") != checked {
        return None;
    }
    let text = format!(
        "{} {}",
        item.str("name"),
        if checked { "in cart" } else { "back on list" }
    );
    Some(
        rune::row()
            .w_full()
            .px(14.)
            .center_y()
            .fill(t.surface)
            .child(t.label(text).truncate().grow(1.).min_w(0.))
            .child(
                t.link("Undo", move |s| s.toggle_cart(&id, !checked, true))
                    .key("cart-undo"),
            ),
    )
}

fn featured_dinner<'a>(entries: &'a [Meal<'a>], day: Date) -> Option<&'a Meal<'a>> {
    entries
        .iter()
        .filter(|m| is_dinner(m))
        .min_by_key(|m| (m.day, m.day == day && m.entry.flag("made")))
}

fn is_dinner(m: &Meal<'_>) -> bool {
    let kind = m.recipe.str("mealType").trim();
    !m.prep
        && m.recipe["recipeType"] != "coffee_drink"
        && (kind.is_empty() || kind.eq_ignore_ascii_case("dinner"))
}

#[cfg(any(test, all(target_os = "ios", not(target_abi = "sim"))))]
fn dinner_snapshot(data: &Value, day: Date) -> Value {
    let mut days = std::collections::BTreeMap::<String, Vec<Value>>::new();
    for m in meals(data, day).into_iter().filter(is_dinner) {
        let id = m.recipe.str("id");
        days.entry(m.day.to_string()).or_default().push(json!({
            "name":m.recipe.str("name"),"emoji":m.recipe.str("emoji"),
            "recipeServerID":(!id.starts_with("local-") && !id.is_empty()).then_some(id),
            "isMade":m.entry.flag("made")
        }));
    }
    json!({"version":1,"days":days.into_iter().map(|(date,entries)|json!({"dateKey":date,"dinners":entries})).collect::<Vec<_>>()})
}

#[cfg(all(target_os = "ios", not(target_abi = "sim")))]
#[derive(Default)]
pub struct Publisher {
    ledger: std::sync::Weak<crate::Ledger>,
    day: Option<Date>,
    signed_in: bool,
}

#[cfg(all(target_os = "ios", not(target_abi = "sim")))]
impl State {
    #[allow(unsafe_code)]
    pub fn publish_dinners(&mut self) {
        if self.vault.is_none() {
            return;
        }
        let day = today();
        let signed_in = self.authenticated();
        let ledger = std::sync::Arc::downgrade(&self.ledger);
        if self.dinner_widget.ledger.ptr_eq(&ledger)
            && self.dinner_widget.day == Some(day)
            && self.dinner_widget.signed_in == signed_in
        {
            return;
        }
        self.dinner_widget = Publisher {
            ledger,
            day: Some(day),
            signed_in,
        };
        let data = signed_in.then(|| dinner_snapshot(&self.data, day).to_string());
        unsafe extern "C" {
            fn ladle_publish_dinners(bytes: *const u8, len: usize);
        }
        let (ptr, len) = data
            .as_ref()
            .map_or((std::ptr::null(), 0), |s| (s.as_ptr(), s.len()));
        // SAFETY: Refresh.swift copies the bytes synchronously. Null clears the snapshot.
        unsafe { ladle_publish_dinners(ptr, len) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widget_exports_only_dinner_fields_and_no_local_links() {
        let day = date("2026-12-14").unwrap();
        let data = json!({"user":{"email":"private@example.test"},"weeks":[{"id":"w","status":"current"},{"id":"a","status":"archived"}],
        "recipes":[{"id":"r","name":"Soup","emoji":"🍲","mealType":"Dinner","recipeBody":"private"},{"id":"local-t","name":"Tacos"},{"id":"c","recipeType":"coffee_drink"}],
        "weekRecipes":[
          {"weekId":"a","recipeId":"r","scheduledDate":"2026-12-14"},
          {"weekId":"w","recipeId":"r","scheduledDate":"2026-12-14","scheduledForWeekRecipeId":"main"},
          {"weekId":"w","recipeId":"c","scheduledDate":"2026-12-14"},
          {"weekId":"w","recipeId":"r","made":true,"scheduledDate":"2026-12-14"},
          {"weekId":"w","recipeId":"local-t","scheduledDate":"2026-12-21"},
          {"weekId":"w","recipeId":"r","scheduledDate":"2026-12-22"}
        ]});
        let snapshot = dinner_snapshot(&data, day);
        assert_eq!(
            snapshot,
            json!({"version":1,"days":[
                {"dateKey":"2026-12-14","dinners":[{"name":"Soup","emoji":"🍲","recipeServerID":"r","isMade":true}]},
                {"dateKey":"2026-12-21","dinners":[{"name":"Tacos","emoji":"","recipeServerID":null,"isMade":false}]}
            ]})
        );
    }
    #[test]
    fn selects_active_week_covering_today_then_remembers_valid_choices() {
        let data = json!({"weeks":[
            {"id":"past","status":"archived","startDate":"2026-12-14"},
            {"id":"current","status":"current","endDate":"2026-12-13"},
            {"id":"next","status":"upcoming","startDate":"2026-12-20","endDate":"2026-12-14"}
        ]});
        let w = weeks(&data);
        let day = date("2026-12-14").unwrap();
        assert_eq!(choose(&w, "past", day).unwrap()["id"], "next");
        assert_eq!(choose(&w, "current", day).unwrap()["id"], "current");
        assert_eq!(
            choose(
                &w,
                "",
                day.next_day().unwrap().next_day().unwrap() + time::Duration::days(14)
            )
            .unwrap()["id"],
            "current"
        );
    }
    #[test]
    fn dinner_skips_prep_drinks_and_archives_and_prefers_unmade() {
        let data = json!({"weeks":[{"id":"w","status":"current"},{"id":"a","status":"archived"}],
        "recipes":[{"id":"r","mealType":"Dinner"},{"id":"c","recipeType":"coffee_drink"},{"id":"l","mealType":"Lunch"}],
        "weekRecipes":[
          {"id":"old","weekId":"a","recipeId":"r","scheduledDate":"2026-12-14"},
          {"id":"prep","weekId":"w","recipeId":"r","scheduledDate":"2026-12-14","scheduledForWeekRecipeId":"main"},
          {"id":"coffee","weekId":"w","recipeId":"c","scheduledDate":"2026-12-14"},
          {"id":"lunch","weekId":"w","recipeId":"l","scheduledDate":"2026-12-14"},
          {"id":"done","weekId":"w","recipeId":"r","made":true,"scheduledDate":"2026-12-14"},
          {"id":"main","weekId":"w","recipeId":"r","scheduledDate":"2026-12-14T00:00:00Z"},
          {"id":"later","weekId":"w","recipeId":"r","scheduledDate":"2026-12-22"}
        ]});
        let day = date("2026-12-14").unwrap();
        let entries = meals(&data, day);
        assert_eq!(entries.len(), 5);
        assert_eq!(featured_dinner(&entries, day).unwrap().entry["id"], "main");
    }
}
