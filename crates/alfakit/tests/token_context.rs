//! The context token's checks against the PHP package's `ResolvesContext` statuses
//! (`fixtures/endpoints/context.json`): missing or garbage 400, another panel's 403, another
//! user's 403, expired 419.

use alfakit::token::{Context, Rejection};
use laravel::Application;
use serde_json::{Value, json};

fn create() -> Application {
    Application::configure().for_testing(env!("CARGO_MANIFEST_DIR")).create()
}

/// The status the PHP package answers a case with.
fn php_status(case: &str) -> u16 {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/endpoints/context.json")).unwrap();
    let found = fixture["cases"].as_array().unwrap().iter().find(|candidate| candidate["name"] == case).unwrap_or_else(|| panic!("no case {case}"));

    u16::try_from(found["response"]["status"].as_u64().unwrap()).unwrap()
}

fn status(result: Result<Context, Rejection>) -> u16 {
    match result {
        Ok(_) => 200,
        Err(rejection) => rejection.status(),
    }
}

#[laravel::test(app = create)]
async fn token_checks_answer_with_the_php_statuses() {
    let user = json!(1);
    let valid = Context::new("admin", Some("posts"), "list", None, user.clone()).seal().unwrap();

    assert_eq!(status(Context::open(Some(&valid), "admin", &user)), php_status("valid token (baseline): 200 {result}"));
    assert_eq!(status(Context::open(None, "admin", &user)), php_status("missing token: 400"));
    assert_eq!(status(Context::open(Some("not-a-token"), "admin", &user)), php_status("garbage token: 400"));

    let other_value = laravel::crypt::encrypt(&json!({ "something": "else" })).unwrap();
    assert_eq!(status(Context::open(Some(&other_value), "admin", &user)), php_status("another encrypted value of the app (no panel/page): 400"));

    let other_panel = Context::new("staff", Some("posts"), "list", None, user.clone()).seal().unwrap();
    assert_eq!(status(Context::open(Some(&other_panel), "admin", &user)), php_status("token of another panel: 403"));
    assert_eq!(status(Context::open(Some(&valid), "admin", &json!(2))), php_status("token issued to another user: 403"));

    let mut expired = Context::new("admin", Some("posts"), "list", None, user.clone());
    expired.issued_at -= 2 * 24 * 60 * 60;
    let expired = expired.seal().unwrap();
    assert_eq!(status(Context::open(Some(&expired), "admin", &user)), php_status("expired (issued_at + token_lifetime minutes < now): 419"));
}
