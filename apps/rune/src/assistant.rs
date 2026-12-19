use crate::{Fields, Screen, State, Tab, api, ui::*};
use rune::{row, task};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    sync::mpsc::{self, Receiver},
};
use uuid::Uuid;

enum Event {
    Chunk(Value),
    End(Result<(), String>),
}
#[derive(Default)]
pub struct Chat {
    id: String,
    run: String,
    history: Value,
    confirm_delete: bool,
    messages: Vec<Value>,
    answer: String,
    tool: String,
    context: Value,
    approval: Value,
    expanded: std::collections::HashSet<String>,
    decisions: std::collections::HashMap<String, bool>,
    mentions: Vec<Value>,
    submitting: Option<String>,
    receiver: Option<Receiver<Event>>,
}
fn part(id: &str, role: &str, body: &str) -> Value {
    json!({"id":id,"role":role,"parts":[{"type":"text","text":body}]})
}
impl Chat {
    fn consume(&mut self, event: Value) -> Result<(), String> {
        match event.str("type") {
            "start" | "RUN_STARTED" if !event.str("runId").is_empty() => {
                self.run = event.str("runId").into()
            }
            "text-delta" | "TEXT_MESSAGE_CONTENT" => self.answer.push_str(event.str("delta")),
            "tool-input-start" | "TOOL_CALL_START" => self.tool = "Checking your kitchen…".into(),
            "tool-output-available" | "TOOL_CALL_END" | "TOOL_CALL_RESULT" => self.tool.clear(),
            "approval-required" => {
                if event.str("parentRunId").is_empty()
                    || event.rows("approvals").is_empty()
                    || event
                        .rows("approvals")
                        .iter()
                        .any(|item| item.str("id").is_empty() || item.str("toolCallId").is_empty())
                {
                    return Err("The assistant sent an incomplete approval request.".into());
                }
                self.decisions.clear();
                self.expanded.clear();
                self.approval = event;
            }
            "error" | "RUN_ERROR" => {
                return Err(event["errorText"]
                    .as_str()
                    .or_else(|| event["message"].as_str())
                    .unwrap_or("The assistant encountered a problem.")
                    .into());
            }
            _ => {}
        }
        Ok(())
    }
    fn responses(&self) -> Option<Vec<Value>> {
        self.approval
            .rows("approvals")
            .iter()
            .map(|v| {
                let approved = self.decisions.get(v.str("id"))?;
                Some(json!({"approvalId":v["id"],"toolCallId":v["toolCallId"],"approved":approved}))
            })
            .collect()
    }
    fn finish(&mut self) {
        if !self.answer.is_empty() {
            let id = if self.run.is_empty() {
                Uuid::new_v4().to_string()
            } else {
                format!("{}-assistant", self.run)
            };
            self.messages.retain(|m| m["id"] != id);
            self.messages.push(part(&id, "assistant", &self.answer));
        }
        self.answer.clear();
        self.tool.clear();
        self.run.clear();
        self.receiver = None
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum AssistantBlock {
    Plan,
    Policy,
    Refresh,
}

impl State {
    pub fn assistant_block(&self) -> Option<AssistantBlock> {
        if !self.feature("aiAssistant") {
            Some(AssistantBlock::Plan)
        } else if !self.data["aiEnabled"].is_boolean() {
            Some(AssistantBlock::Refresh)
        } else if !self.data.flag("aiEnabled") {
            Some(AssistantBlock::Policy)
        } else {
            None
        }
    }

    pub fn ask(&mut self, week: bool) {
        let (kind, id, record, question) = if week {
            (
                "week",
                &self.week,
                self.data.find("weeks", &self.week),
                if self.groceries {
                    "Review this grocery list for anything missing."
                } else {
                    "Help me improve this meal plan."
                },
            )
        } else {
            (
                "recipe",
                &self.recipe,
                self.data.find("recipes", &self.recipe),
                "What would be helpful to know about this recipe?",
            )
        };
        let Some(record) = record else { return };
        let mut context = json!({"kind":kind,"entityId":id,"label":record.str("name"),"href":format!("/{}/{}",if week{"schedule"}else{"recipes"},id)});
        if week {
            context["view"] = json!({"section":if self.groceries{"groceries"}else{"meals"}})
        }
        self.chat = Chat {
            context,
            ..Default::default()
        };
        self.set("Ask Ladle", question);
        self.home(Tab::Assistant)
    }
    fn stream(&mut self, action: &str) {
        if self.assistant_block().is_some() || self.chat.receiver.is_some() {
            return;
        }
        if self.chat.id.is_empty() {
            self.chat.id = Uuid::new_v4().to_string()
        }
        if action == "send" {
            let q = self.field("Ask Ladle").to_string();
            if q.is_empty() {
                return;
            }
            self.chat
                .messages
                .push(part(&Uuid::new_v4().to_string(), "user", &q));
            self.set("Ask Ladle", "");
        }
        let mut body = json!({"chatId":self.chat.id,"messages":self.chat.messages});
        if !self.chat.context.is_null() {
            body["pageContext"] = self.chat.context.clone()
        }
        if action == "send" && !self.chat.mentions.is_empty() {
            body["mentionedContexts"] = json!(std::mem::take(&mut self.chat.mentions))
        }
        let path = match action {
            "resume" => "/mobile/assistant/resume",
            "approval" => {
                body["parentRunId"] = self.chat.approval["parentRunId"].clone();
                let Some(decisions) = self.chat.responses() else {
                    self.message = "Choose Approve or Deny for every change.".into();
                    return;
                };
                body["decisions"] = Value::Array(decisions);
                self.chat.submitting = Some(self.chat.approval.str("parentRunId").into());
                "/mobile/assistant/approval"
            }
            _ => "/mobile/assistant",
        };
        let cookie = self.cookie.clone();
        let wake = self.wake.clone();
        let (tx, rx) = mpsc::channel();
        self.chat.receiver = Some(rx);
        self.message.clear();
        if task::spawn("Ladle conversation", move || {
            let emit = |event| {
                let alive = tx.send(event).is_ok();
                if let Some(w) = &wake {
                    w()
                }
                alive
            };
            let result = (|| {
                let response = api::request(&cookie, "POST", path, &body)?;
                if response.status() == 204 {
                    return Ok(());
                }
                if let Some(id) = response
                    .headers()
                    .get("x-run-id")
                    .and_then(|v| v.to_str().ok())
                {
                    emit(Event::Chunk(json!({"type":"start","runId":id})));
                }
                for line in BufReader::new(response.into_body().into_reader()).lines() {
                    let line =
                        line.map_err(|_| "Conversation interrupted. Resume to reconnect.")?;
                    let Some(payload) = line.strip_prefix("data:") else {
                        continue;
                    };
                    if payload.trim() == "[DONE]" {
                        return Ok(());
                    }
                    let event = serde_json::from_str(payload)
                        .map_err(|_| "Unreadable assistant message.")?;
                    if !emit(Event::Chunk(event)) {
                        return Ok(());
                    }
                }
                Err("Conversation interrupted. Resume to reconnect.".into())
            })();
            emit(Event::End(result));
        })
        .is_err()
        {
            self.message = "Could not start the assistant.".into();
            self.chat.receiver = None
        }
    }
    pub fn poll_chat(&mut self) -> bool {
        let mut changed = false;
        while let Some(event) = self.chat.receiver.as_ref().and_then(|r| r.try_recv().ok()) {
            changed = true;
            match event {
                Event::Chunk(chunk) => {
                    if let Err(message) = self.chat.consume(chunk) {
                        self.message = message;
                        self.chat.finish()
                    }
                }
                Event::End(result) => {
                    self.chat.finish();
                    if let Err(message) = result {
                        self.message = message
                    } else {
                        if self.chat.submitting.take().as_deref()
                            == Some(self.chat.approval.str("parentRunId"))
                        {
                            self.chat.approval = Value::Null;
                            self.chat.decisions.clear();
                        }
                        self.sync(true)
                    }
                }
            }
        }
        changed
    }
    fn conversations(&mut self) {
        self.request_settings("chats", "GET", "/mobile/assistant/chats", Value::Null);
    }
    fn open_chat(&mut self, id: &str) {
        if !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return;
        }
        let cookie = self.cookie.clone();
        let url = format!("/mobile/assistant/chats/{id}");
        self.job(move || {
            Ok(crate::Change::Settings(
                "chat".into(),
                api::call(&cookie, "GET", &url, Value::Null)?,
            ))
        })
    }
    pub fn history_result(&mut self, key: &str, value: Value) {
        match key {
            "chats" => {
                self.chat.confirm_delete = false;
                self.chat.history = value;
                self.open(Screen::Chats)
            }
            "chat" => {
                self.chat = Chat {
                    id: value["chat"].str("id").into(),
                    messages: value
                        .rows("messages")
                        .iter()
                        .map(|v| part(v.str("id"), v.str("role"), v.str("text")))
                        .collect(),
                    ..Default::default()
                };
                self.set("Conversation title", value["chat"].str("title"));
                self.home(Tab::Assistant)
            }
            "chat-deleted" if value.flag("deleted") => {
                if self.chat.id == value.str("chatId") {
                    self.chat = Chat::default();
                    self.set("Conversation title", "");
                    self.home(Tab::Assistant);
                }
                self.message = "Conversation deleted.".into()
            }
            "renamed" => {
                self.message = "Conversation renamed.".into();
                self.home(Tab::Assistant)
            }
            _ => {}
        }
    }
    fn rename(&mut self) {
        let cookie = self.cookie.clone();
        let url = format!("/mobile/assistant/chats/{}", self.chat.id);
        let title = self.field("Conversation title").to_owned();
        self.job(move || {
            Ok(crate::Change::Settings(
                "renamed".into(),
                api::call(&cookie, "PATCH", &url, json!({"title":title}))?,
            ))
        })
    }
    fn cancel(&mut self) {
        let body = json!({"chatId":self.chat.id,"runId":self.chat.run});
        self.chat.finish();
        self.request_settings("cancel", "POST", "/mobile/assistant/cancel", body)
    }
}

fn mentions(s: &State, query: &str) -> Vec<Value> {
    let query = query.trim().to_lowercase();
    let mut options = vec![];
    for (kind, collection, path) in [
        ("recipe", "recipes", "recipes"),
        ("week", "weeks", "schedule"),
    ] {
        for record in s.data.rows(collection) {
            let id = record.str("id");
            if id.starts_with("local-")
                || s.chat.mentions.iter().any(|item| item["entityId"] == id)
                || !record.str("name").to_lowercase().contains(&query)
            {
                continue;
            }
            options.push(json!({"kind":kind,"entityId":id,"label":record.str("name"),"href":format!("/{path}/{id}")}))
        }
    }
    options.sort_by_cached_key(|item| {
        let name = item.str("label").to_lowercase();
        (!name.starts_with(&query), name)
    });
    options.truncate(8);
    options
}

fn approval_summaries(data: &Value, approval: &Value) -> Vec<String> {
    let args: Value = serde_json::from_str(approval.str("arguments")).unwrap_or_default();
    if approval["toolName"] == "create_recipe_from_url" && !args.str("url").is_empty() {
        return vec![format!(
            "Import {} from {}",
            args["name"].as_str().unwrap_or("recipe"),
            args.str("url")
        )];
    }
    if approval["toolName"] != "apply_team_changes" || args.rows("changes").is_empty() {
        return vec!["Review the details of this request before approving.".into()];
    }
    args.rows("changes")
        .iter()
        .map(|change| {
            let (entity, collection) = match change.str("entity") {
                "weekRecipe" => ("meal", "weekRecipes"),
                "groceryItem" => ("grocery item", "groceryItems"),
                "recipe" => ("recipe", "recipes"),
                "recipeBook" => ("recipe book", "recipeBooks"),
                "recipeRelation" => ("recipe pairing", "recipeRelations"),
                "week" => ("week", "weeks"),
                "groceryTemplate" => ("grocery template", "groceryTemplates"),
                "teamSettings" => ("household settings", ""),
                _ => ("item", ""),
            };
            let verb = match change.str("operation") {
                "delete" => "Remove",
                "create" => "Add",
                _ => "Update",
            };
            let old = data
                .find(collection, change.str("id"))
                .unwrap_or(&Value::Null);
            let fields = &change["data"];
            let mut parts = vec![format!("{verb} {entity}")];
            let mut name = |value: &Value| {
                let label = if collection == "weekRecipes" {
                    data.find("recipes", value.str("recipeId"))
                        .map(|r| r.str("name"))
                } else {
                    value["name"].as_str()
                };
                if let Some(label) =
                    label.filter(|v| !v.is_empty() && parts.last().is_none_or(|p| p != v))
                {
                    parts.push(label.to_owned());
                }
            };
            name(old);
            name(fields);
            if let Some(week) = data.find(
                "weeks",
                fields["weekId"].as_str().unwrap_or(old.str("weekId")),
            ) {
                parts.push(week.str("name").into());
            }
            for key in ["startDate", "endDate", "scheduledDate"] {
                if let Some(date) = fields.get(key).or_else(|| old.get(key)) {
                    let label = crate::planner::day_name(date.as_str().unwrap_or_default());
                    parts.push(match key {
                        "startDate" => format!("Starts {label}"),
                        "endDate" => format!("Ends {label}"),
                        _ => label,
                    });
                }
            }
            if let Some(category) = fields.get("category").or_else(|| old.get("category")) {
                parts.push(category.as_str().unwrap_or("Uncategorized").into());
            }
            if let Some(made) = fields["made"].as_bool() {
                parts.push(if made { "Mark cooked" } else { "Mark uncooked" }.into());
            }
            if let Some(checked) = fields["checked"].as_bool() {
                parts.push(if checked { "Check off" } else { "Uncheck" }.into());
            }
            for (key, label) in [
                ("status", "Status"),
                ("visibility", "Sharing"),
                ("mealType", "Meal type"),
                ("difficulty", "Difficulty"),
                ("defaultRecipeVisibility", "Default sharing"),
                ("recipeVisibilityMode", "Recipe access"),
            ] {
                if let Some(value) = fields[key].as_str() {
                    parts.push(format!(
                        "{label} {}",
                        value.replace("team_only", "household only")
                    ));
                }
            }
            if let Some(add) = fields["autoAddIngredientsToGrocery"].as_bool() {
                parts.push(
                    if add {
                        "Add ingredients to groceries automatically"
                    } else {
                        "Stop adding ingredients automatically"
                    }
                    .into(),
                );
            }
            for (key, label) in [
                ("ingredients", "ingredients"),
                ("recipeBody", "instructions"),
                ("tags", "tags"),
                ("template", "template items"),
                ("order", "list position"),
            ] {
                if fields.get(key).is_some() {
                    parts.push(format!("Change {label}"));
                }
            }
            parts.join(" · ")
        })
        .collect()
}

pub fn conversation(s: &State, t: Theme) -> Page {
    let mut p = Page::new("Ladle");
    if let Some(block) = s.assistant_block() {
        p.add(t.title("Assistant unavailable"));
        p.add(t.label(match block {
            AssistantBlock::Plan => "Ladle requires List To Ladle Pro. Ask your household owner about upgrading.",
            AssistantBlock::Policy if s.data.rows("permissions").iter().any(|p| p == "edit_team_settings") =>
                "Ladle is turned off. Enable the assistant in household settings on the web, then refresh here.",
            AssistantBlock::Policy => "Ladle is turned off for this household. Ask an administrator to enable the assistant in household settings.",
            AssistantBlock::Refresh => "Connect and refresh to check your household’s assistant settings.",
        }));
        #[cfg(target_os = "ios")]
        if block == AssistantBlock::Plan {
            p.add(t.route("View subscription", State::open_plans));
        }
        if s.data.rows("teams").len() > 1 {
            p.add(t.route("Switch household", |s| s.home(Tab::More)));
        }
        p.add(t.link("Refresh access", |s| s.sync(true)));
        return p;
    }
    if s.screen == Screen::Chats {
        p.title = "Conversations".into();
        if !s.chat.id.is_empty() {
            p.add(t.form(s, "Conversation title", false));
            p.add(t.link("Rename current chat", State::rename));
            if s.chat.confirm_delete {
                p.add(t.label("Permanently delete this conversation and its messages?"));
                p.add(t.link("Cancel", |s| s.chat.confirm_delete = false));
                p.add(
                    t.link("Delete permanently", |s| {
                        let cookie = s.cookie.clone();
                        let url = format!("/mobile/assistant/chats/{}", s.chat.id);
                        s.job(move || {
                            Ok(crate::Change::Settings(
                                "chat-deleted".into(),
                                api::call(&cookie, "DELETE", &url, Value::Null)?,
                            ))
                        })
                    })
                    .color(t.danger),
                );
            } else {
                p.add(t.link("Delete current chat", |s| s.chat.confirm_delete = true))
            }
        }
        for chat in s.chat.history.rows("chats") {
            let id = chat.str("id").to_string();
            p.add(
                t.route(chat["title"].as_str().unwrap_or("Conversation"), move |s| {
                    s.open_chat(&id)
                }),
            )
        }
        return p;
    }
    if s.chat.receiver.is_none() {
        p.action(t.link("History", State::conversations));
        p.action(t.tool("New conversation", &PLUS, |s| {
            s.chat = Chat::default();
            s.set("Ask Ladle", "");
            s.set("Conversation title", "")
        }))
    }
    if s.chat.messages.is_empty() {
        p.add(t.title("How can I help?"))
    }
    if let Some(label) = s.chat.context["label"].as_str() {
        p.add(t.link(format!("About {label}  ×"), |s| {
            s.chat.context = Value::Null
        }))
    }
    for m in &s.chat.messages {
        p.add(t.small(if m["role"] == "user" { "You" } else { "Ladle" }));
        p.add(t.label(m["parts"][0].str("text")).selectable(true))
    }
    if !s.chat.answer.is_empty() {
        p.add(t.label(&s.chat.answer))
    }
    if !s.chat.tool.is_empty() {
        p.add(t.small(&s.chat.tool))
    }
    if s.chat.receiver.is_some() {
        if !s.chat.run.is_empty() {
            p.add(t.link("Stop", State::cancel))
        } else {
            p.add(t.small("Connecting…"))
        }
    } else if !s.chat.approval.is_null() {
        p.add(t.heading("Review changes"));
        for a in s.chat.approval.rows("approvals") {
            for summary in approval_summaries(&s.data, a) {
                p.add(t.label(summary));
            }
            let id = a.str("id").to_owned();
            let expanded = s.chat.expanded.contains(&id);
            p.add(t.link(
                if expanded {
                    "Hide details"
                } else {
                    "Show details"
                },
                move |s| {
                    if !s.chat.expanded.remove(&id) {
                        s.chat.expanded.insert(id.clone());
                    }
                },
            ));
            if expanded {
                p.add(t.small(a.str("toolName")));
                p.add(t.small(a.str("arguments")).selectable(true));
            }
            let mut choices = row().w_full().gap(8.);
            for (label, value) in [("Deny", false), ("Approve", true)] {
                let id = a.str("id").to_owned();
                let selected = s.chat.decisions.get(&id) == Some(&value);
                choices = choices.child(
                    t.choice(label, selected, move |s| {
                        s.chat.decisions.insert(id.clone(), value);
                    })
                    .w(0.)
                    .grow(1.),
                )
            }
            p.add(choices)
        }
        if s.chat.responses().is_some() {
            p.add(t.primary("Submit decisions", |s| s.stream("approval")))
        }
    } else {
        for context in &s.chat.mentions {
            let id = context.str("entityId").to_string();
            p.add(t.link(format!("{}  ×", context.str("label")), move |s| {
                s.chat.mentions.retain(|c| c["entityId"] != id)
            }))
        }
        p.add(
            t.field(s, "Ask Ladle", true)
                .placeholder("Ask anything, or type @ to add context", t.secondary),
        );
        if let Some((prefix, query)) = s.field("Ask Ladle").rsplit_once('@')
            && (prefix.is_empty() || prefix.ends_with(char::is_whitespace))
        {
            if s.chat.mentions.len() >= 4 {
                p.add(t.small("You can attach up to four recipes or weeks."))
            } else {
                for context in mentions(s, query) {
                    let prefix = prefix.to_owned();
                    let label = context.str("label").to_string();
                    p.add(t.route(label.clone(), move |s| {
                        s.set("Ask Ladle", &format!("{prefix}{label} "));
                        s.chat.mentions.push(context.clone())
                    }))
                }
            }
        }
        p.add(t.primary("Send", |s| s.stream("send")));
        if !s.chat.id.is_empty() {
            p.add(t.link("Resume conversation", |s| s.stream("resume")))
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn access_requires_plan_policy_and_permission() {
        let mut s = State::default();
        assert_eq!(s.assistant_block(), Some(AssistantBlock::Plan));
        s.data = json!({"entitlements":{"features":{"aiAssistant":true}}});
        assert_eq!(s.assistant_block(), Some(AssistantBlock::Refresh));
        s.data["aiEnabled"] = json!(false);
        assert_eq!(s.assistant_block(), Some(AssistantBlock::Policy));
        s.data["aiEnabled"] = json!(true);
        // Household members do not need permission to edit the assistant settings.
        s.data["permissions"] = json!([]);
        assert_eq!(s.assistant_block(), None);
    }

    #[test]
    fn reviews_every_meal_and_grocery_change() {
        let data: Value = serde_json::from_str(include_str!("../test/workspace.json")).unwrap();
        let args = json!({"changes":[
            {"entity":"weekRecipe","operation":"update","id":"m","data":{"scheduledDate":"2026-12-15"}},
            {"entity":"groceryItem","operation":"update","id":"g","data":{"checked":true}},
            {"entity":"groceryItem","operation":"create","data":{"name":"Lemons","category":"Produce"}}
        ]});
        let summaries = approval_summaries(
            &data,
            &json!({"toolName":"apply_team_changes","arguments":args.to_string()}),
        );
        assert_eq!(summaries.len(), 3);
        assert!(summaries[0].contains("Lemon pasta") && summaries[0].contains("Dec 15"));
        assert!(summaries[1].contains("Spaghetti") && summaries[1].contains("Check off"));
        assert!(summaries[2].contains("Lemons · Produce"));
    }

    #[test]
    fn stream_preserves_run_and_waits_for_approval() {
        let mut chat = Chat::default();
        for event in [
            json!({"type":"start","runId":"r"}),
            json!({"type":"text-delta","delta":"A"}),
            json!({"type":"text-delta","delta":"B"}),
            json!({"type":"approval-required","parentRunId":"r","approvals":[{"id":"a","toolCallId":"first"},{"id":"b","toolCallId":"second"}]}),
        ] {
            chat.consume(event).unwrap()
        }
        chat.finish();
        assert_eq!(chat.messages[0]["id"], "r-assistant");
        assert_eq!(chat.messages[0]["parts"][0]["text"], "AB");
        assert_eq!(chat.approval["parentRunId"], "r");
        chat.decisions.insert("a".into(), true);
        assert!(chat.responses().is_none());
        chat.decisions.insert("b".into(), false);
        assert_eq!(chat.responses().unwrap()[1]["approved"], false);
    }
}
