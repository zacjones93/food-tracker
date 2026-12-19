//! A single action list supplies UIKit sheets and the Rune desktop fallback.
use crate::{
    Fields, Kind, Screen, State,
    library::{SORT, attribute, options},
    ui::{Page, Theme},
};
use serde_json::{Value, json};

pub struct Item {
    pub title: String,
    pub selected: Option<bool>,
    pub destructive: bool,
    pub pick: Box<dyn Fn(&mut State) + Send + Sync>,
}
pub struct Menu {
    pub title: String,
    pub items: Vec<Item>,
}
impl Menu {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            items: vec![],
        }
    }
    pub fn add(
        &mut self,
        title: &str,
        selected: Option<bool>,
        pick: impl Fn(&mut State) + Send + Sync + 'static,
    ) {
        self.items.push(Item {
            title: title.to_string(),
            selected,
            destructive: title.starts_with("Delete") || title.starts_with("Remove"),
            pick: Box::new(pick),
        })
    }
    pub fn page(self, t: Theme) -> Page {
        let mut p = Page::new(&self.title);
        for item in self.items {
            let pick = move |s: &mut State| {
                s.back();
                (item.pick)(s)
            };
            p.add(if let Some(selected) = item.selected {
                t.choice(item.title, selected, pick)
            } else if item.destructive {
                t.link(item.title, pick)
            } else {
                t.route(item.title, pick)
            })
        }
        p
    }
}
pub fn writable(s: &State, r: &Value) -> bool {
    !r.flag("readOnly") && (r.str("teamId").is_empty() || r.str("teamId") == s.team())
}
pub fn menu(s: &State, screen: Screen) -> Option<Menu> {
    let mut menu = match screen {
        Screen::WeekMenu => Menu::new(s.data.find("weeks", &s.week)?.str("name")),
        Screen::RecipeMenu => Menu::new(s.data.find("recipes", &s.recipe)?.str("name")),
        Screen::MealMenu => return crate::planner::actions(s, s.data.find("weeks", &s.week)?),

        Screen::Sort => Menu::new("Sort recipes"),
        Screen::Select => Menu::new(&s.selector),
        _ => return None,
    };
    match screen {
        Screen::WeekMenu => {
            menu.add("Edit week", None, |s| s.week_form(true));
            if s.groceries {
                menu.add("Copy grocery items", None, |s| {
                    s.transfer = s
                        .data
                        .rows("groceryItems")
                        .iter()
                        .filter(|i| i["weekId"] == s.week && !i.flag("checked"))
                        .map(|i| i.str("id").to_owned())
                        .collect();
                    s.open(Screen::Transfer)
                })
            }
            menu.add("Delete week", None, |s| {
                s.confirm = Some((Kind::Week, s.week.clone()));
                s.open(Screen::Confirm)
            })
        }
        Screen::RecipeMenu => {
            menu.add("Remix", None, |s| s.recipe_form(false, true));
            if writable(s, s.data.find("recipes", &s.recipe)?) {
                menu.add("Edit", None, |s| s.recipe_form(true, false));
                menu.add("Preparation recipes", None, |s| {
                    s.set("Lead days", "1");
                    s.set("Relation type", "base");
                    s.set("Find related recipe", "");
                    s.open(Screen::Relations)
                });
                menu.add("Delete recipe", None, |s| {
                    s.confirm = Some((Kind::Recipe, s.recipe.clone()));
                    s.open(Screen::Confirm)
                })
            }
        }
        Screen::Sort => {
            for (i, label) in SORT.iter().enumerate() {
                menu.add(label, Some(s.sort == i), move |s| {
                    s.sort = i;
                    s.limit = 0
                })
            }
        }
        Screen::Select => {
            let attr = attribute(&s.selector);
            for (id, label) in options(s, &s.selector) {
                menu.add(&label, Some(s.draft.str(attr) == id), move |s| {
                    s.draft[attr] = if id.is_empty() {
                        Value::Null
                    } else {
                        json!(id)
                    }
                })
            }
        }
        _ => return None,
    }
    Some(menu)
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    #[test]
    fn public_recipes_remain_read_only_and_can_be_remixed() {
        let mut s = State::default();
        crate::ui::sample(&mut s);
        s.recipe = "r".into();
        s.data["recipes"][0]["teamId"] = json!("other");
        s.data["recipes"][0]["recipeBookId"] = json!("other-book");
        let options = menu(&s, Screen::RecipeMenu).unwrap();
        assert_eq!(options.items.len(), 1);
        (options.items[0].pick)(&mut s);
        assert_eq!(s.draft["sourceRecipeId"], "r");
        assert!(s.draft["recipeBookId"].is_null());
        assert_eq!(s.screen, Screen::RecipeEditor);
    }
}
