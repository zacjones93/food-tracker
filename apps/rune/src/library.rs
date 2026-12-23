use crate::{
    Fields, Kind, Mutation, Screen, State,
    planner::{day_name, days},
    ui::*,
};
use rune::{El, Share, Tx, col, icon, row};
use serde_json::{Value, json};

pub const SORT: [&str; 5] = [
    "Newest",
    "Most scheduled",
    "Name, A–Z",
    "Name, Z–A",
    "Recently updated",
];
pub fn recipe_row(r: &Value, t: Theme, picker: bool, f: impl Fn(&mut State) + 'static) -> El {
    let meta = [r.str("mealType"), r.str("difficulty")]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let mut info = col()
        .grow(1.)
        .gap(4.)
        .min_w(0.)
        .child(t.label(r.str("name")).font(t.font(17., 600.)));
    if !meta.is_empty() {
        info = info.child(t.small(meta))
    }
    let mut line = row()
        .center_y()
        .w_full()
        .gap(12.)
        .child(
            t.label(r["emoji"].as_str().unwrap_or("🍽️"))
                .font(t.font(26., 400.)),
        )
        .child(info);
    if !picker && let Some(n) = r["mealsEatenCount"].as_u64().filter(|n| *n > 0) {
        line = line.child(t.small(format!("Made {n}×")))
    }
    t.press(r.str("name"), f)
        .key(format!("recipe-{}", r.str("id")))
        .w_full()
        .px(14.)
        .py(10.)
        .min_h(62.)
        .child(
            line.child(
                icon(
                    if picker { &PLUS } else { &NEXT },
                    if picker { 22. } else { 14. },
                )
                .color(t.accent),
            ),
        )
}
pub fn recipes(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Recipes");
    p.action(t.tool("Add recipe", &PLUS, |s| s.recipe_form(false, false)));
    p.add(t.field(s, "Name or tag", false));
    p.add(t.header(
        "Cook from what you know",
        "Recipes",
        "Your shared cookbook, available even without a signal.",
        s,
    ));
    p.add(
        row()
            .w_full()
            .gap(10.)
            .justify_between()
            .child(
                t.route(
                    if crate::cookbook::active(s) {
                        "Filtered"
                    } else {
                        "Filters"
                    },
                    |s| s.open(Screen::Filter),
                )
                .key("filters")
                .w(125.),
            )
            .child(
                t.route(SORT[s.sort], |s| s.open(Screen::Sort))
                    .min_w(0.)
                    .shrink(),
            ),
    );
    let q = s.field("Name or tag").to_lowercase();
    let matches = crate::cookbook::results(s, &q);
    let unfiltered = q.is_empty() && !crate::cookbook::active(s);
    if !unfiltered {
        p.add(t.link(
            format!("{} matches · Clear search and filters", matches.len()),
            crate::cookbook::clear,
        ))
    }
    if matches.is_empty() {
        p.add(t.heading(if unfiltered {
            "Your cookbook is waiting"
        } else {
            "No matching recipes"
        }));
        p.add(t.label(if unfiltered {
            "Save the meals you want to make again."
        } else {
            "Try another name, tag, or meal type."
        }));
        p.add(t.primary("Add recipe", |s| s.recipe_form(false, false)));
    } else {
        let mut list = t.surface();
        for (r, count) in matches.iter().take(50 + s.limit) {
            let id = r.str("id").to_owned();
            list = list.child(recipe_row(r, t, false, move |s| {
                s.recipe = id.clone();
                s.open(Screen::Recipe)
            }));
            if *count > 0 {
                list = list.child(
                    t.small(format!(
                        "Scheduled in {count} {}",
                        if *count == 1 { "week" } else { "weeks" }
                    ))
                    .px(14.)
                    .pb(8.),
                )
            }
        }
        p.add(list);
        if matches.len() > s.limit + 50 {
            p.add(t.link(
                format!(
                    "Load more recipes · {} remaining",
                    matches.len() - s.limit - 50
                ),
                |s| s.limit += 50,
            ))
        }
    }
    p
}
pub fn items(recipe: &Value) -> Vec<String> {
    recipe
        .rows("ingredients")
        .iter()
        .flat_map(|section| section.rows("items"))
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}
pub fn parse_sections(text: &str) -> Vec<Value> {
    let mut groups = vec![];
    let mut title = "";
    let mut items = Vec::new();
    for line in text.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(name) = line.strip_prefix("# ") {
            if !items.is_empty() {
                groups.push(json!({"title":title,"items":items}));
                items.clear()
            }
            title = name
        } else {
            items.push(line)
        }
    }
    if !items.is_empty() {
        groups.push(json!({"title":title,"items":items}))
    }
    groups
}
impl State {
    pub fn recipe_form(&mut self, edit: bool, remix: bool) {
        let r = if edit || remix {
            self.data
                .find("recipes", &self.recipe)
                .cloned()
                .unwrap_or_default()
        } else {
            Value::Null
        };
        let name = if remix {
            format!("{} (Remix)", r.str("name"))
        } else if self.screen == Screen::RecipePicker {
            self.field("Find recipes").to_string()
        } else {
            r.str("name").to_owned()
        };
        self.set("Name", &name);
        self.set("Emoji", r["emoji"].as_str().unwrap_or("🍽️"));
        self.set(
            "Tags",
            &r.rows("tags")
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
        );
        self.set("Recipe link", r.str("recipeLink"));
        self.set("Page", r.str("page"));
        self.set("Instructions", r.str("recipeBody"));
        self.load_sections(r.rows("ingredients"));
        self.draft = json!({"id":if edit{r.str("id")}else{""},"sourceRecipeId":if remix{r["id"].clone()}else{r["sourceRecipeId"].clone()},
            "visibility":if edit{r["visibility"].as_str().unwrap_or("private")}else if remix {"private"}else{self.data["defaultRecipeVisibility"].as_str().unwrap_or("private")},
            "recipeType":r["recipeType"].as_str().unwrap_or("standard"),"mealType":r["mealType"].as_str().unwrap_or("Dinner"),
            "difficulty":r["difficulty"].as_str().unwrap_or("Easy"),"recipeBookId": if crate::menu::writable(self,&r){r["recipeBookId"].clone()}else{Value::Null}});
        self.open(Screen::RecipeEditor)
    }
    fn load_sections(&mut self, groups: &[Value]) {
        self.sections = groups.len();
        for (i, group) in groups.iter().enumerate() {
            let items: Vec<_> = group
                .rows("items")
                .iter()
                .filter_map(Value::as_str)
                .collect();
            self.set(&section_name(i), group.str("title"));
            self.set(&section_items(i), &items.join("\n"));
        }
        if groups.is_empty() {
            self.add_section()
        }
    }
    fn add_section(&mut self) {
        let i = self.sections;
        self.set(&section_name(i), "");
        self.set(&section_items(i), "");
        self.sections += 1
    }
    fn swap_sections(&mut self, a: usize, b: usize) {
        for key in [section_name, section_items] {
            let first = self.inputs.remove(&key(a)).unwrap_or_default();
            let second = self.inputs.insert(key(b), first).unwrap_or_default();
            self.inputs.insert(key(a), second);
        }
    }
    pub fn remove_section(&mut self, index: usize) {
        for i in index + 1..self.sections {
            self.swap_sections(i - 1, i)
        }
        self.sections -= 1;
        if self.sections == 0 {
            self.add_section()
        }
    }
    /// Sections without ingredients are dropped, matching the web editor.
    fn ingredient_sections(&self) -> Vec<Value> {
        (0..self.sections)
            .filter_map(|i| {
                let items: Vec<_> = self
                    .field(&section_items(i))
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .collect();
                if items.is_empty() {
                    return None;
                }
                let title = self.field(&section_name(i));
                Some(if title.is_empty() {
                    json!({"items":items})
                } else {
                    json!({"title":title,"items":items})
                })
            })
            .collect()
    }
    pub fn ingredient_edits<'a>(&self, items: impl Iterator<Item = &'a str>) -> Vec<Mutation> {
        let offset = crate::planner::next_order(&self.data, &self.week);
        items.map(str::trim).filter(|name|!name.is_empty()).enumerate().map(|(i,name)|Mutation::create(
            Kind::GroceryItem,json!({"name":name,"order":offset+i as u64,"weekId":self.week,"category":"Other","checked":false})
        )).collect()
    }
    pub fn shop(&mut self, items: &[String]) {
        let edits = self.ingredient_edits(items.iter().map(String::as_str));
        if self.edit(edits) {
            self.groceries = true
        }
    }
    fn save_recipe(&mut self) {
        if self.field("Name").chars().count() < 2 {
            self.message = "Enter a recipe name of at least two characters.".into();
            return;
        }
        let mut payload = self.draft.clone();
        let id = self.draft.str("id").to_string();
        payload.as_object_mut().unwrap().remove("id");
        for (field, key) in [
            ("Name", "name"),
            ("Emoji", "emoji"),
            ("Instructions", "recipeBody"),
            ("Page", "page"),
            ("Recipe link", "recipeLink"),
        ] {
            payload[key] = json!(self.field(field))
        }
        payload["tags"] = json!(
            self.field("Tags")
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
        );
        payload["ingredients"] = json!(self.ingredient_sections());
        let change = if id.is_empty() {
            Mutation::create(Kind::Recipe, payload)
        } else {
            Mutation::change(Kind::Recipe, &id, payload)
        };
        let rid = change.id.clone();
        if self.edit(vec![change]) {
            self.back();
            if self.screen == Screen::RecipePicker {
                self.recipe = rid;
                self.prep.clear();
                self.schedule_recipe();
                self.back()
            }
        }
    }
}
pub fn options(s: &State, key: &str) -> Vec<(String, String)> {
    let entries = match key {
        "Meal" => vec![
            ("Breakfast", "Breakfast"),
            ("Lunch", "Lunch"),
            ("Dinner", "Dinner"),
            ("Snack", "Snack"),
            ("Dessert", "Dessert"),
        ],
        "Recipe type" => vec![("standard", "Standard"), ("coffee_drink", "Coffee drink")],
        "Difficulty" => vec![("Easy", "Easy"), ("Medium", "Medium"), ("Hard", "Hard")],
        "Visibility" => vec![
            ("private", "Household only"),
            ("public", "Public"),
            ("unlisted", "Unlisted"),
        ],
        _ => std::iter::once(("", "None"))
            .chain(
                s.data
                    .rows("recipeBooks")
                    .iter()
                    .map(|v| (v.str("id"), v.str("name"))),
            )
            .collect(),
    };
    entries
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect()
}
pub fn attribute(key: &str) -> &'static str {
    match key {
        "Meal" => "mealType",
        "Recipe type" => "recipeType",
        "Difficulty" => "difficulty",
        "Visibility" => "visibility",
        _ => "recipeBookId",
    }
}
fn selector(s: &State, t: Theme, key: &'static str) -> El {
    let value = options(s, key)
        .into_iter()
        .find(|(id, _)| s.draft.str(attribute(key)) == id)
        .map(|(_, v)| v)
        .unwrap_or_default();
    t.route(format!("{key}   ·   {value}"), move |s| {
        s.selector = key.into();
        s.open(Screen::Select)
    })
}
fn section_name(i: usize) -> String {
    format!("Section {} name", i + 1)
}
fn section_items(i: usize) -> String {
    format!("Section {} ingredients", i + 1)
}
fn sections(s: &State, t: Theme, p: &mut Page) {
    let mut list = col().key("ingredient-sections").w_full().gap(12.);
    p.add(t.heading("Ingredients"));
    p.add(t.small("Put one ingredient on each line. Name a section to group them, such as Sauce."));
    for i in 0..s.sections {
        let n = i + 1;
        let mut bar = row()
            .center_y()
            .w_full()
            .min_h(44.)
            .child(t.label(format!("Section {n}")).grow(1.).min_w(0.));
        if i > 0 {
            bar = bar.child(
                t.tool(&format!("Move section {n} up"), &UP, move |s| {
                    s.swap_sections(i - 1, i)
                })
                .key(format!("section-up-{n}")),
            )
        }
        if n < s.sections {
            bar = bar.child(
                t.tool(&format!("Move section {n} down"), &DOWN, move |s| {
                    s.swap_sections(i, i + 1)
                })
                .key(format!("section-down-{n}")),
            )
        }
        bar = bar.child(
            t.tool(&format!("Remove section {n}"), &TRASH, move |s| {
                s.remove_section(i)
            })
            .key(format!("section-remove-{n}")),
        );
        list = list.child(
            col()
                .key(format!("section-{n}"))
                .w_full()
                .gap(8.)
                .child(bar)
                .child(t.form(s, &section_name(i), false))
                .child(t.form(s, &section_items(i), true)),
        );
    }
    p.add(list);
    p.add(t.link("Add section", State::add_section).key("section-add"));
}
fn editor(s: &State, t: Theme) -> Page {
    let mut p = Page::new(if !s.draft.str("id").is_empty() {
        "Edit recipe"
    } else if !s.draft.str("sourceRecipeId").is_empty() {
        "Remix recipe"
    } else {
        "New recipe"
    });
    p.action(t.link("Save", State::save_recipe).key("save-recipe"));
    p.add(t.heading("Recipe"));
    p.add(t.form(s, "Name", false));
    p.add(t.form(s, "Emoji", false));
    for name in ["Recipe type", "Meal", "Difficulty"] {
        p.add(selector(s, t, name))
    }
    p.add(t.form(s, "Tags", false));
    sections(s, t, &mut p);
    p.add(t.form(s, "Instructions", true));
    p.add(t.heading("Source"));
    p.add(t.form(s, "Recipe link", false));
    p.add(selector(s, t, "Recipe book"));
    if !s.draft.str("recipeBookId").is_empty() {
        p.add(t.form(s, "Page", false))
    }
    p.add(t.heading("Sharing"));
    p.add(selector(s, t, "Visibility"));
    p
}
pub fn detail(s: &State, t: Theme) -> Page {
    if s.screen == Screen::Filter {
        return crate::cookbook::filters(s, t);
    }
    if s.screen == Screen::RecipeEditor {
        return editor(s, t);
    }
    let Some(r) = s.data.find("recipes", &s.recipe) else {
        return Page::new("Recipe unavailable");
    };
    let mut p = Page::new(r.str("name"));
    match s.screen {
        Screen::Recipe => {
            if !s.recipe.starts_with("local-") {
                let url = format!("https://listtoladle.com/recipes/{}", s.recipe);
                p.action(
                    t.tool("Share recipe", &SHARE, |_| {})
                        .key("share")
                        .on_press(move |_: &mut State, tx: &mut Tx| {
                            tx.share(Share::new().url(&url), "share", |_: &mut State, _, _| {})
                        }),
                );
                if s.assistant_block().is_none() {
                    p.action(t.tool("Ask Ladle", &STARS, |s| s.ask(false)))
                }
            }
            p.action(t.tool("Recipe actions", &MORE, |s| s.open(Screen::RecipeMenu)));
            p.add(
                t.label(r["emoji"].as_str().unwrap_or("🍽️"))
                    .font(t.font(50., 400.)),
            );
            p.add(t.title(r.str("name")));
            let tags = [r.str("mealType"), r.str("difficulty")]
                .into_iter()
                .chain(r.rows("tags").iter().filter_map(Value::as_str).take(3))
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>();
            if !tags.is_empty() {
                p.add(t.small(tags.join(" · ")))
            }
            if let Some(book) = s.data.find("recipeBooks", r.str("recipeBookId")) {
                p.add(t.label(format!("{}   {}", book.str("name"), r.str("page"))))
            }
            let link = r.str("recipeLink").to_string();
            if link.starts_with("https://") || link.starts_with("http://") {
                p.add(t.link("Open recipe source", |_| {}).on_press(
                    move |s: &mut State, tx: &mut Tx| {
                        if tx.open_url(&link).is_err() {
                            s.message = "Cannot open this link.".into()
                        }
                    },
                ))
            }
            if let Some(source) = s.data.find("recipes", r.str("sourceRecipeId")) {
                let id = source.str("id").to_string();
                p.add(
                    t.link(format!("Remixed from {}", source.str("name")), move |s| {
                        s.recipe = id.clone()
                    }),
                )
            }
            if r["recipeType"] == "coffee_drink" {
                p.add(t.small(if s.data.flag("dialTeamPaired") {
                    "Dial Your Espresso connected"
                } else {
                    "Dial Your Espresso is not connected"
                }))
            }
            p.add(
                t.primary("Add to meal plan", |s| s.open(Screen::WeekPicker))
                    .key("add-to-plan"),
            );
            let mut history: Vec<_> = s
                .data
                .rows("weeks")
                .iter()
                .filter(|w| {
                    s.data
                        .rows("weekRecipes")
                        .iter()
                        .any(|m| m["weekId"] == w["id"] && m["recipeId"] == s.recipe)
                })
                .collect();
            history.sort_by_key(|w| std::cmp::Reverse(w.str("startDate")));
            if !history.is_empty() {
                p.add(t.heading("Meal plan history"));
                for w in history {
                    let id = w.str("id").to_owned();
                    p.add(t.route(w.str("name"), move |s| s.select_week(id.clone())))
                }
            }
            if !items(r).is_empty() {
                p.add(t.heading("Ingredients"));
                for group in r.rows("ingredients") {
                    if !group.str("title").is_empty() {
                        p.add(t.label(group.str("title")).font(t.font(17., 600.)))
                    }
                    for item in group.rows("items").iter().filter_map(Value::as_str) {
                        p.add(t.label(format!("•  {item}")))
                    }
                }
            }
            for rel in related(s) {
                if let Some(side) = s.data.find("recipes", rel.str("sideRecipeId")) {
                    let id = side.str("id").to_owned();
                    p.add(t.route(
                        format!("{} · {}", side.str("name"), rel.str("relationType")),
                        move |s| {
                            s.recipe = id.clone();
                        },
                    ))
                }
            }
            if !r.str("recipeBody").is_empty() {
                p.add(t.heading("Method"));
                for line in r.str("recipeBody").lines().filter(|x| !x.is_empty()) {
                    if line.starts_with('#') {
                        p.add(t.heading(line.trim_start_matches('#').trim()))
                    } else {
                        p.add(t.label(line.replace("**", "")).selectable(true))
                    }
                }
            }
        }
        Screen::Relations => {
            return relations(s, t);
        }
        Screen::WeekPicker => {
            p.title = "Add to meal plan".into();
            for w in s
                .data
                .rows("weeks")
                .iter()
                .filter(|v| v["status"] != "archived")
            {
                let id = w.str("id").to_string();
                let planned = s
                    .data
                    .rows("weekRecipes")
                    .iter()
                    .any(|v| v["recipeId"] == s.recipe && v["weekId"] == id);
                if planned {
                    p.add(t.small(format!("{} · Already added", w.str("name"))))
                } else {
                    p.add(t.route(w.str("name"), move |s| {
                        s.week = id.clone();
                        s.open(Screen::DayPicker)
                    }))
                }
            }
            p.add(t.link("Create week", |s| s.week_form(false)));
        }
        Screen::DayPicker => {
            p.title = "Choose a day".into();
            if let Some(w) = s.data.find("weeks", &s.week) {
                for d in days(&s.data, w) {
                    p.add(t.route(day_name(&d), move |s| {
                        s.day = d.clone();
                        s.pick_recipe(s.recipe.clone())
                    }))
                }
            }
        }
        _ => {}
    }
    p
}

fn related(s: &State) -> Vec<&Value> {
    let mut rows: Vec<_> = s
        .data
        .rows("recipeRelations")
        .iter()
        .filter(|r| r["mainRecipeId"] == s.recipe)
        .collect();
    rows.sort_by_key(|r| r["order"].as_u64().unwrap_or_default());
    rows
}

fn relations(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Preparation recipes");
    let rows = related(s);
    for (index, rel) in rows.iter().enumerate() {
        let Some(side) = s.data.find("recipes", rel.str("sideRecipeId")) else {
            continue;
        };
        let lead = rel["scheduleLeadDays"]
            .as_u64()
            .map_or("Not scheduled".into(), |n| format!("{n} days ahead"));
        p.add(t.heading(side.str("name")));
        p.add(t.small(format!("{} · {lead}", rel.str("relationType"))));
        let id = rel.str("id").to_owned();
        if index > 0 {
            p.add(t.link("Move up", move |s| s.reorder_relation(index)))
        }
        p.add(t.link("Remove", move |s| {
            s.edit(vec![Mutation::change(
                Kind::RecipeRelation,
                &id,
                Value::Null,
            )]);
        }));
    }
    p.add(t.heading("Add a related recipe"));
    p.add(t.form(s, "Lead days", false));
    p.add(t.small("Leave blank to link without scheduling."));
    for kind in ["side", "base", "sauce", "topping", "dessert", "custom"] {
        p.add(t.choice(kind, s.field("Relation type") == kind, move |s| {
            s.set("Relation type", kind)
        }))
    }
    p.add(t.field(s, "Find related recipe", false));
    let query = s.field("Find related recipe").to_lowercase();
    for other in s.data.rows("recipes").iter().filter(|r| {
        r["id"] != s.recipe
            && crate::menu::writable(s, r)
            && !rows.iter().any(|rel| rel["sideRecipeId"] == r["id"])
            && crate::cookbook::matches_query(r, &query)
    }) {
        let id = other.str("id").to_owned();
        p.add(t.route(other.str("name"), move |s| {
            let days = match s.field("Lead days") {
                "" => None,
                v => match v.parse::<u16>() {
                    Ok(n @ 0..=365) => Some(n),
                    _ => {
                        s.message = "Use 0 to 365 days.".into();
                        return;
                    }
                },
            };
            let order = related(s)
                .last()
                .and_then(|r| r["order"].as_u64())
                .map_or(0, |n| n + 1);
            s.edit(vec![Mutation::create(Kind::RecipeRelation,json!({
                "mainRecipeId":s.recipe,"sideRecipeId":id,"relationType":s.field("Relation type"),
                "scheduleLeadDays":days,"order":order
            }))]);
        }))
    }
    p
}

impl State {
    fn reorder_relation(&mut self, index: usize) {
        let mut rows = related(self);
        if index == 0 || index >= rows.len() {
            return;
        }
        rows.swap(index, index - 1);
        let edits = rows
            .iter()
            .enumerate()
            .filter(|(i, v)| v["order"] != *i)
            .map(|(i, v)| Mutation::change(Kind::RecipeRelation, v.str("id"), json!({"order":i})))
            .collect();
        self.edit(edits);
    }
}

#[cfg(test)]
mod properties {
    use super::*;
    #[tear_pbt::test(runs = 256)]
    fn scheduling_respects_grocery_preference(auto: bool, include: bool, position: u16) {
        let mut s = State {
            week: "w".into(),
            recipe: "r".into(),
            offline: true,
            ..Default::default()
        };
        std::sync::Arc::make_mut(&mut s.ledger).server = json!({
            "autoAddIngredientsToGrocery":auto,
            "recipes":[{"id":"r","ingredients":[{"items":["Oil","  ","Salt"]}]},{"id":"p","ingredients":[{"items":["Flour"]}]}],
            "weeks":[{"id":"w"}],"weekRecipes":[],"groceryItems":[{"weekId":"w","order":position,"name":"Tea"}]
        });
        s.data = s.ledger.view();
        s.prep = vec![json!({"include":include,"id":"rel","recipe":"p","date":"2026-12-10"})];
        s.schedule_recipe();
        let items = s.data.rows("groceryItems");
        assert_eq!(
            items.len(),
            1 + if auto { 2 + usize::from(include) } else { 0 }
        );
        for (i, item) in items.iter().skip(1).enumerate() {
            assert_eq!(item["order"], usize::from(position) + 1 + i);
            assert_eq!(item["name"], ["Oil", "Salt", "Flour"][i]);
            assert_eq!(item["weekId"], "w");
        }
        let count = s.ledger.queue.len();
        s.schedule_recipe();
        assert_eq!(s.ledger.queue.len(), count);
    }
}
