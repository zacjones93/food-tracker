use crate::offline::Fields;
use serde_json::{Value, json};
use std::time::Duration;
use ureq::Body;
use ureq::http::Response;

pub fn origin() -> Result<&'static str, String> {
    let origin = option_env!("LADLE_ORIGIN")
        .unwrap_or("http://localhost:8788")
        .trim_end_matches('/');
    let uri = origin
        .parse::<ureq::http::Uri>()
        .map_err(|_| "Invalid Worker address")?;
    if !(uri.scheme_str() == Some("https")
        || (uri.scheme_str() == Some("http")
            && matches!(uri.host(), Some("localhost" | "127.0.0.1"))))
        || uri.authority().is_none_or(|a| a.as_str().contains('@'))
        || uri.path() != "/"
        || uri.query().is_some()
    {
        return Err("Set LADLE_ORIGIN to the HTTPS Worker origin.".into());
    }
    Ok(origin)
}
pub fn request(
    cookie: &str,
    method: &str,
    path: &str,
    body: &Value,
) -> Result<Response<Body>, String> {
    let origin = origin()?;
    let url = format!("{origin}/api{path}");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(
            if path.starts_with("/mobile/assistant") {
                180
            } else {
                30
            },
        )))
        .user_agent(format!("ListToLadle/{}", std::env::consts::OS))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = if method == "GET" {
        agent.get(&url).header("cookie", cookie).call()
    } else {
        let req = match method {
            "DELETE" => agent.delete(&url).force_send_body(),
            "PATCH" => agent.patch(&url),
            "PUT" => agent.put(&url),
            "POST" => agent.post(&url),
            _ => return Err("Unsupported operation".into()),
        };
        #[cfg(test)]
        let req = if origin.starts_with("http://localhost:") {
            req.header("cf-connecting-ip", "192.0.2.71")
        } else {
            req
        };
        req.header("origin", origin)
            .header("cookie", cookie)
            .send_json(body)
    }
    .map_err(|_| "Cannot connect. Your saved edits will retry automatically.")?;
    if !response.status().is_success() {
        if response.status() == 401 {
            return Err("Sign in again to sync.".into());
        }
        let error = response.body_mut().read_json::<Value>().unwrap_or_default();
        return Err(error["error"]
            .as_str()
            .unwrap_or("Request failed. Please retry.")
            .to_owned());
    }
    Ok(response)
}
pub fn call(cookie: &str, method: &str, path: &str, body: Value) -> Result<Value, String> {
    let mut response = request(cookie, method, path, &body)?;
    if response.status() == 204 {
        return Ok(Value::Null);
    }
    response
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_json()
        .map_err(|_| "Unexpected server response".into())
}
pub fn sign_in(body: &Value) -> Result<String, String> {
    let response = request("", "POST", "", body)?;
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|s| s.split(';').next())
        .find(|s| s.starts_with("session=") && s.len() > 8)
        .map(str::to_owned)
        .ok_or("No session returned".into())
}
pub fn snapshot(cookie: &str) -> Result<Value, String> {
    let data = call(cookie, "GET", "", Value::Null)?;
    if !data["versions"].is_array()
        || data["activeTeam"].str("id").is_empty()
        || data["user"].str("id").is_empty()
    {
        return Err("Missing workspace identity. Sync paused.".into());
    }
    Ok(data)
}
pub fn sync(cookie: &str, team: &str, mutation: Value) -> Result<Value, String> {
    call(
        cookie,
        "POST",
        "/mobile/sync",
        json!({"client":"rune","expectedTeamId":team,"mutations":[mutation]}),
    )
}

#[cfg(test)]
#[test]
#[ignore = "creates a test household on the local development stack"]
fn local_d1_round_trip() {
    use crate::offline::{Kind, Ledger, Mutation};
    assert!(origin().unwrap().starts_with("http://localhost:"));
    let cookie=sign_in(&json!({"action":"register","firstName":"Rune","lastName":"Tester","email":format!("{}@example.test",uuid::Uuid::new_v4()),"password":uuid::Uuid::new_v4().to_string()})).unwrap();
    let mut l = Ledger {
        server: snapshot(&cookie).unwrap(),
        ..Default::default()
    };
    let report = call(
        &cookie,
        "GET",
        "/ai-usage/analytics?period=week",
        Value::Null,
    )
    .unwrap();
    assert_eq!(report["summary"]["totalRequests"], 0);
    let w = Mutation::create(Kind::Week, json!({"name":"Market day","status":"upcoming"}));
    let g = Mutation::create(Kind::GroceryItem, json!({"weekId":w.id,"name":"Fennel"}));
    assert!(
        sync(&cookie, "wrong-team", w.wire())
            .unwrap_err()
            .contains("household changed")
    );
    assert!(snapshot(&cookie).unwrap().rows("weeks").is_empty());
    l.enqueue(w);
    l.enqueue(g);
    let sections = json!([
        {"title":"Sauce","items":["Olive oil","Garlic"]},
        {"items":["Salt"]}
    ]);
    l.enqueue(Mutation::create(
        Kind::Recipe,
        json!({"name":"Lemon pasta","ingredients":sections}),
    ));
    while let Some(edit) = l.queue.first() {
        let result = sync(&cookie, l.server["activeTeam"].str("id"), edit.wire()).unwrap();
        assert!(l.accept(result).unwrap().is_some());
    }
    assert_eq!(l.server["groceryItems"][0]["name"], "Fennel");
    let saved = snapshot(&cookie).unwrap();
    assert_eq!(saved["recipes"][0]["ingredients"], sections);
    call(&cookie, "POST", "", json!({"action":"logout"})).unwrap();
}
