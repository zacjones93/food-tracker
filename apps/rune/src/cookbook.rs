//! Match the web recipe list against the projected workspace, including offline edits.
use crate::{
    Fields, State,
    ui::{Page, Theme},
};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Default, PartialEq)]
pub struct Filters {
    meal: String,
    difficulty: String,
    pub book: String,
    tags: BTreeSet<String>,
    seasons: BTreeSet<String>,
}

pub fn matches_query(recipe: &Value, lowercase_query: &str) -> bool {
    if lowercase_query.is_empty() {
        return true;
    }
    let name = recipe.str("name").to_lowercase();
    lowercase_query.split_whitespace().all(|term| {
        name.contains(term)
            || recipe
                .rows("tags")
                .iter()
                .filter_map(Value::as_str)
                .any(|tag| tag.to_lowercase().contains(term))
    })
}

fn bounds(s: &State) -> Option<(usize, usize)> {
    let parse = |key, default| match s.field(key) {
        "" => Some(default),
        n => n.parse::<usize>().ok(),
    };
    let min = parse("Minimum weeks", 0)?;
    let max = parse("Maximum weeks", usize::MAX)?;
    (min <= max).then_some((min, max))
}

pub fn active(s: &State) -> bool {
    s.filter != Filters::default()
        || !s.field("Minimum weeks").is_empty()
        || !s.field("Maximum weeks").is_empty()
}
pub fn clear(s: &mut State) {
    s.filter = Filters::default();
    for key in ["Minimum weeks", "Maximum weeks", "Name or tag"] {
        s.set(key, "")
    }
    s.limit = 0;
}

pub fn results<'a>(s: &'a State, q: &str) -> Vec<(&'a Value, usize)> {
    let Some((min, max)) = bounds(s) else {
        return vec![];
    };
    let weeks: HashSet<_> = s.data.rows("weeks").iter().map(|w| w.str("id")).collect();
    let mut scheduled = HashMap::<_, HashSet<_>>::new();
    for meal in s.data.rows("weekRecipes") {
        if weeks.contains(meal.str("weekId")) {
            scheduled
                .entry(meal.str("recipeId"))
                .or_default()
                .insert(meal.str("weekId"));
        }
    }
    let f = &s.filter;
    let mut matches: Vec<_> = s
        .data
        .rows("recipes")
        .iter()
        .filter_map(|r| {
            let count = scheduled.get(r.str("id")).map_or(0, HashSet::len);
            let tags_match = |set: &BTreeSet<String>| {
                set.is_empty()
                    || r.rows("tags")
                        .iter()
                        .filter_map(Value::as_str)
                        .any(|tag| set.contains(tag))
            };
            ((min..=max).contains(&count)
                && (f.meal.is_empty() || r["mealType"] == f.meal)
                && (f.difficulty.is_empty() || r["difficulty"] == f.difficulty)
                && (f.book.is_empty() || r["recipeBookId"] == f.book)
                && tags_match(&f.tags)
                && tags_match(&f.seasons)
                && matches_query(r, q))
            .then_some((r, count))
        })
        .collect();
    matches.sort_by(|(a, ac), (b, bc)| {
        let by_name = || {
            a.str("name")
                .to_lowercase()
                .cmp(&b.str("name").to_lowercase())
        };
        match s.sort {
            1 => bc.cmp(ac),
            2 => by_name(),
            3 => by_name().reverse(),
            4 => b.str("updatedAt").cmp(a.str("updatedAt")),
            _ => b.str("createdAt").cmp(a.str("createdAt")),
        }
        .then_with(by_name)
        .then_with(|| a.str("id").cmp(b.str("id")))
    });
    matches
}

pub fn filters(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Recipe filters");
    p.action(t.link("Clear", clear));
    let valid = bounds(s).is_some();
    if valid {
        p.action(t.link("Done", State::back).key("filters-done"))
    }
    p.add(t.heading(format!(
        "{} matches",
        results(s, &s.field("Name or tag").to_lowercase()).len()
    )));
    p.add(t.small("Choose any combination. Tap a selection again to remove it."));
    p.add(t.heading("Weeks scheduled"));
    p.add(t.form(s, "Minimum weeks", false));
    p.add(t.form(s, "Maximum weeks", false));
    if !valid {
        p.add(t.label("Use whole numbers with the minimum no greater than the maximum."))
    }
    let recipes = s.data.rows("recipes");
    for (label, key) in [
        ("Meal type", "mealType"),
        ("Difficulty", "difficulty"),
        ("Recipe book", "recipeBookId"),
    ] {
        let values: BTreeSet<_> = if key == "recipeBookId" {
            s.data
                .rows("recipeBooks")
                .iter()
                .map(|b| (b.str("name"), b.str("id")))
                .collect()
        } else {
            recipes
                .iter()
                .map(|r| r.str(key))
                .filter(|v| !v.is_empty())
                .map(|v| (v, v))
                .collect()
        };
        if values.is_empty() {
            continue;
        }
        p.add(t.heading(label));
        for (name, id) in values {
            let selected = match key {
                "mealType" => &s.filter.meal,
                "difficulty" => &s.filter.difficulty,
                _ => &s.filter.book,
            } == id;
            let id = id.to_owned();
            p.add(
                t.choice(name, selected, move |s| {
                    let field = match key {
                        "mealType" => &mut s.filter.meal,
                        "difficulty" => &mut s.filter.difficulty,
                        _ => &mut s.filter.book,
                    };
                    *field = if selected { String::new() } else { id.clone() };
                    s.limit = 0;
                })
                .key(format!("filter-{key}-{name}")),
            );
        }
    }
    let tags: BTreeSet<_> = recipes
        .iter()
        .flat_map(|r| r.rows("tags"))
        .filter_map(Value::as_str)
        .filter(|v| !v.is_empty())
        .collect();
    for (season, values) in [
        (true, vec!["Spring", "Summer", "Fall", "Winter"]),
        (false, tags.into_iter().collect()),
    ] {
        if values.is_empty() {
            continue;
        }
        p.add(t.heading(if season { "Seasons" } else { "Tags" }));
        for value in values {
            let selected = if season {
                &s.filter.seasons
            } else {
                &s.filter.tags
            }
            .contains(value);
            let value = value.to_string();
            p.add(t.choice(value.clone(), selected, move |s| {
                let set = if season {
                    &mut s.filter.seasons
                } else {
                    &mut s.filter.tags
                };
                if !set.remove(&value) {
                    set.insert(value.clone());
                }
                s.limit = 0;
            }))
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tear_pbt::test(runs = 300)]
    fn schedule_counts_are_distinct_and_ignore_missing_weeks(entries: Vec<u8>, min: u8, max: u8) {
        let mut s = State::default();
        let weeks: Vec<_> = (0..6).map(|n| json!({"id":n.to_string()})).collect();
        let meals: Vec<_> = entries
            .iter()
            .map(|n| json!({"weekId":(n%8).to_string(),"recipeId":"r","made":n%2==0}))
            .collect();
        s.data = json!({"weeks":weeks,"weekRecipes":meals,"recipes":[{"id":"r","name":"Pie"}]});
        let count = (0..6)
            .filter(|i| entries.iter().any(|n| n % 8 == *i))
            .count();
        assert_eq!(results(&s, "")[0].1, count);
        s.set("Minimum weeks", &(min % 8).to_string());
        s.set("Maximum weeks", &(max % 8).to_string());
        assert_eq!(
            results(&s, "").len() == 1,
            (min % 8..=max % 8).contains(&(count as u8))
        );
    }

    #[tear_pbt::test(runs = 256)]
    fn search_combines_words_tags_and_seasons(bits: u8) {
        let mut s = State::default();
        let choices = ["Fast", "Quick", "Winter", "Fall", "Fastest"];
        let tags: Vec<_> = choices
            .iter()
            .enumerate()
            .filter(|(i, _)| bits & (1 << i) != 0)
            .map(|(_, v)| *v)
            .collect();
        s.data = json!({"recipes":[{"id":"r","name":"Lemon soup","tags":tags,"mealType":"Lunch","difficulty":"Easy","recipeBookId":"b"}]});
        s.filter.tags = ["Fast".into(), "Quick".into()].into();
        s.filter.seasons = ["Fall".into(), "Winter".into()].into();
        s.filter.book = "b".into();
        s.filter.meal = "Lunch".into();
        s.filter.difficulty = "Easy".into();
        assert_eq!(
            results(&s, "soup  lem").len() == 1,
            bits & 3 != 0 && bits & 12 != 0
        );
        assert_eq!(
            results(&s, "soup win").len() == 1,
            bits & 3 != 0 && bits & 4 != 0
        );
        s.filter.book = "other".into();
        assert!(results(&s, "").is_empty());
        clear(&mut s);
        assert_eq!(results(&s, "soup").len(), 1);
    }

    #[test]
    fn newest_and_frequency_sort_before_pagination() {
        let mut s = State::default();
        s.data = json!({"recipes":[{"id":"b","name":"Ziti","createdAt":"2026-01-01"},{"id":"a","name":"Apple","createdAt":"2026-02-01"}],"weeks":[{"id":"w"}],"weekRecipes":[{"weekId":"w","recipeId":"b"}]});
        assert_eq!(results(&s, "")[0].0["id"], "a");
        s.sort = 1;
        assert_eq!(results(&s, "")[0].0["id"], "b");
    }
}
