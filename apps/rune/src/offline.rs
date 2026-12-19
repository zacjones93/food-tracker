//! Keep the server snapshot separate from local intent. Applying the queue
//! again after every pull protects edits made while a request was in flight.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

pub trait Fields {
    fn str(&self, field: &str) -> &str;
    fn rows(&self, field: &str) -> &[Value];
    fn flag(&self, field: &str) -> bool;
    fn find(&self, field: &str, id: &str) -> Option<&Value>;
}
impl Fields for Value {
    fn str(&self, field: &str) -> &str {
        self[field].as_str().unwrap_or_default()
    }
    fn rows(&self, field: &str) -> &[Value] {
        self[field]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    fn flag(&self, field: &str) -> bool {
        self[field].as_bool().unwrap_or(false)
    }
    fn find(&self, field: &str, id: &str) -> Option<&Value> {
        self.rows(field).iter().find(|v| v.str("id") == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Week,
    Recipe,
    WeekRecipe,
    GroceryItem,
    GroceryTemplate,
    RecipeBook,
    RecipeRelation,
}
impl Kind {
    pub fn collection(self) -> &'static str {
        match self {
            Self::Week => "weeks",
            Self::Recipe => "recipes",
            Self::WeekRecipe => "weekRecipes",
            Self::GroceryItem => "groceryItems",
            Self::GroceryTemplate => "groceryTemplates",
            Self::RecipeBook => "recipeBooks",
            Self::RecipeRelation => "recipeRelations",
        }
    }
}

pub fn new_id() -> String {
    format!("local-{}", Uuid::new_v4())
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Mutation {
    pub kind: Kind,
    pub id: String,
    pub payload: Value,
    pub key: String,
    operation: String,
    version: u64,
    updated: Value,
    pub sent: bool,
}
const REFERENCES: [&str; 8] = [
    "weekId",
    "recipeId",
    "recipeBookId",
    "mainRecipeId",
    "sideRecipeId",
    "sourceRecipeId",
    "scheduledForWeekRecipeId",
    "sourceRecipeRelationId",
];
impl Mutation {
    pub fn create(kind: Kind, payload: Value) -> Self {
        Self {
            kind,
            id: new_id(),
            payload,
            key: Uuid::new_v4().to_string(),
            operation: "create".into(),
            version: 0,
            updated: Value::Null,
            sent: false,
        }
    }
    pub fn change(kind: Kind, id: &str, payload: Value) -> Self {
        Self {
            id: id.into(),
            operation: if payload.is_null() {
                "delete"
            } else {
                "update"
            }
            .into(),
            ..Self::create(kind, payload)
        }
    }
    pub fn wire(&self) -> Value {
        json!({"mutationId":self.key,"entityType":self.kind,"operation":self.operation,"entityId":self.id,
        "baseVersion":self.version,"baseUpdatedAt":self.updated,
        "payload":if self.payload.is_null(){json!({})}else{self.payload.clone()}})
    }
    fn observe(&mut self, data: &Value) {
        self.version = data
            .rows("versions")
            .iter()
            .find(|v| v["entityId"] == self.id && v["entityType"] == json!(self.kind))
            .and_then(|v| v["version"].as_u64())
            .unwrap_or(0);
        self.updated = data
            .find(self.kind.collection(), &self.id)
            .map(|r| r["updatedAt"].clone())
            .unwrap_or_default();
    }
    fn project(&self, data: &mut Value) {
        let collection = self.kind.collection();
        let Some(rows) = data[collection].as_array_mut() else {
            return;
        };
        if self.operation == "delete" {
            rows.retain(|r| r["id"] != self.id);
            for (name, prop) in [
                ("weekRecipes", "weekId"),
                ("groceryItems", "weekId"),
                ("weekRecipes", "recipeId"),
                ("recipeRelations", "mainRecipeId"),
                ("recipeRelations", "sideRecipeId"),
            ] {
                if let Some(items) = data[name].as_array_mut() {
                    items.retain(|r| r[prop] != self.id)
                }
            }
            return;
        }
        let idx = rows
            .iter()
            .position(|r| r["id"] == self.id)
            .unwrap_or_else(|| {
                rows.push(json!({"id":self.id}));
                rows.len() - 1
            });
        if let (Some(row), Some(payload)) = (rows[idx].as_object_mut(), self.payload.as_object()) {
            row.extend(payload.clone())
        }
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Ledger {
    pub server: Value,
    pub queue: Vec<Mutation>,
    pub conflict: Option<Value>,
}
impl Ledger {
    pub fn view(&self) -> Value {
        let mut data = self.server.clone();
        for m in &self.queue {
            m.project(&mut data)
        }
        // Count the projected meals so a pending check or undo is reflected offline.
        let mut counts = std::collections::HashMap::<String, usize>::new();
        for meal in data.rows("weekRecipes").iter().filter(|m| m.flag("made")) {
            *counts.entry(meal.str("recipeId").to_owned()).or_default() += 1;
        }
        if let Some(recipes) = data["recipes"].as_array_mut() {
            for recipe in recipes {
                recipe["mealsEatenCount"] =
                    json!(counts.get(recipe.str("id")).copied().unwrap_or_default());
            }
        }
        data
    }
    pub fn enqueue(&mut self, mut m: Mutation) {
        m.observe(&self.server);
        // Never modify a key that might already have reached the server.
        if let Some(index) = self
            .queue
            .iter()
            .rposition(|p| !p.sent && p.id == m.id && p.kind == m.kind)
        {
            let pending = &mut self.queue[index];
            if m.operation == "delete" {
                if pending.operation == "create" {
                    self.discard(index)
                } else {
                    pending.operation = m.operation;
                    pending.payload = Value::Null
                }
                return;
            }
            if let (Some(old), Some(new)) = (pending.payload.as_object_mut(), m.payload.as_object())
            {
                old.extend(new.clone());
                return;
            }
        }
        self.queue.push(m)
    }
    pub fn discard(&mut self, index: usize) {
        let m = self.queue.remove(index);
        if m.operation == "create" {
            while let Some(i) = self
                .queue
                .iter()
                .position(|p| p.id == m.id || REFERENCES.iter().any(|k| p.payload[*k] == m.id))
            {
                self.discard(i)
            }
        }
        if index == 0 {
            self.conflict = None
        }
    }
    pub fn accept(&mut self, result: Value) -> Result<Option<(String, String)>, String> {
        let Some(first) = self.queue.first() else {
            return Err("Missing pending edit".into());
        };
        if !result["workspace"]["versions"].is_array() {
            return Err("No workspace in sync response".into());
        }
        let conflict = result
            .rows("conflicts")
            .iter()
            .find(|v| v["mutationId"] == first.key);
        let ack = result
            .rows("acknowledged")
            .iter()
            .find(|v| v["mutationId"] == first.key);
        if conflict.is_none() && ack.is_none() {
            return Err("The server has not acknowledged this edit.".into());
        }
        self.server.as_object_mut().ok_or("No workspace")?.extend(
            result["workspace"]
                .as_object()
                .ok_or("Invalid workspace")?
                .clone(),
        );
        if let Some(conflict) = conflict {
            self.conflict = Some(conflict.clone());
            return Ok(None);
        }
        let ack = ack.unwrap();
        let target = ack.str("serverEntityId");
        if target.is_empty() {
            return Err("Invalid receipt".into());
        }
        let old = self.queue.remove(0);
        for m in &mut self.queue {
            if m.id == old.id {
                m.id = target.into();
                // Use the acknowledged version, never a newer concurrent edit.
                m.version = ack["version"].as_u64().unwrap_or(0);
                m.updated = ack["record"]["updatedAt"].clone();
            }
            for field in REFERENCES {
                if m.payload[field] == old.id {
                    m.payload[field] = json!(target)
                }
            }
        }
        Ok(Some((old.id, target.into())))
    }
    pub fn keep_local(&mut self) {
        if let Some(m) = self.queue.first_mut() {
            m.observe(&self.server);
            m.key = Uuid::new_v4().to_string();
            m.sent = false;
            self.conflict = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Ledger {
        Ledger {
            server: serde_json::from_str(include_str!("../test/workspace.json")).unwrap(),
            ..Default::default()
        }
    }
    #[test]
    fn cooking_counts_follow_offline_checks_and_undo() {
        let mut ledger = sample();
        ledger.server["recipes"][0]["mealsEatenCount"] = json!(9);
        assert_eq!(ledger.view()["recipes"][0]["mealsEatenCount"], 0);
        for made in [true, false] {
            ledger.enqueue(Mutation::change(
                Kind::WeekRecipe,
                "m",
                json!({"made":made}),
            ));
            assert_eq!(
                ledger.view()["recipes"][0]["mealsEatenCount"],
                u8::from(made)
            );
        }
        assert_eq!(ledger.server["recipes"][0]["mealsEatenCount"], 9);
    }
    #[test]
    fn remaps_creates_and_preserves_concurrent_edits() {
        let mut l = sample();
        let m = Mutation::create(Kind::Week, json!({"name":"New"}));
        let (id, key) = (m.id.clone(), m.key.clone());
        l.enqueue(m);
        l.queue[0].sent = true;
        l.enqueue(Mutation::create(
            Kind::GroceryItem,
            json!({"weekId":id,"name":"Apple"}),
        ));
        l.enqueue(Mutation::change(Kind::Week, &id, json!({"name":"Edited"})));
        l.accept(json!({"workspace":{"versions":[],"weeks":[{"id":"1","name":"New"}]},"acknowledged":[{"mutationId":key,"serverEntityId":"1","version":3,"record":{"updatedAt":"2026-01-01"}}]})).unwrap();
        assert_eq!(l.queue[0].payload["weekId"], "1");
        assert_eq!(l.queue[1].wire()["baseVersion"], 3);
        assert_eq!(l.view()["weeks"][0]["name"], "Edited");
    }
    #[test]
    fn conflict_survives_restart_and_requires_an_explicit_decision() {
        let mut l = sample();
        l.enqueue(Mutation::change(
            Kind::GroceryItem,
            "g",
            json!({"checked":false}),
        ));
        let key = l.queue[0].key.clone();
        l.enqueue(Mutation::change(
            Kind::GroceryItem,
            "g",
            json!({"name":"Pasta"}),
        ));
        assert_eq!(l.queue.len(), 1);
        assert_eq!(l.queue[0].version, 4);
        l.accept(json!({"workspace":l.server,"conflicts":[{"mutationId":key,"reason":"overlapping_changes"}]})).unwrap();
        let mut l: Ledger = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(l.conflict.is_some());
        assert_eq!(l.view()["groceryItems"][0]["checked"], false);
        l.keep_local();
        assert_ne!(l.queue[0].key, key);
        l.discard(0);
        assert_eq!(l.view()["groceryItems"][0]["checked"], true)
    }
}
