//! `Panel::slot`: HTML in the renderers' named slots, built for each visit, next to the footer
//! credit (`alfakit.slots`, PHP's `Panel::slot()`).

use alfakit::prelude::*;
use alfakit::{Locale, Visit};
use laravel::auth::Authenticatable;
use laravel::hash::PasswordHash;
use serde_json::json;

#[derive(Clone)]
struct User;

impl Authenticatable for User {
    type Id = u64;

    fn auth_id(&self) -> u64 {
        1
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

impl HasPanelUser for User {
    fn panel_user(&self) -> PanelUser {
        PanelUser { key: json!(1), name: "Ada Admin".into(), email: "ada@example.com".into(), avatar: None }
    }
}

fn visit(user: Option<PanelUser>, locale: &str) -> Visit {
    Visit { user, locale: Locale::new(locale), path: "/admin".into(), csrf: String::new() }
}

fn panel() -> Panel<User> {
    Panel::<User>::new("admin")
        .slot("auth.login.form.before", |visit| Some(format!("<p>{}</p>", visit.locale.language())))
        .slot("sidebar.footer", |visit| visit.user.as_ref().map(|user| format!("<p>{}</p>", user.name)))
        .slot("sidebar.footer", |_| Some("<p>second</p>".into()))
}

#[test]
fn slots_are_built_for_each_visit_next_to_the_credit() {
    let guest = panel().shared(&visit(None, "ar"), None);

    assert_eq!(guest["slots"]["auth.login.form.before"], json!([{ "type": "html", "html": "<p>ar</p>" }]));
    assert_eq!(guest["slots"]["sidebar.footer"], json!([{ "type": "html", "html": "<p>second</p>" }]), "`None` leaves the item out");
    assert!(guest["slots"]["footer"][0]["html"].as_str().is_some_and(|html| html.contains(r#"data-slot="credit""#)));

    let user = visit(Some(User.panel_user()), "en");
    let signed_in = panel().shared(&user, None);
    assert_eq!(signed_in["slots"]["sidebar.footer"], json!([{ "type": "html", "html": "<p>Ada Admin</p>" }, { "type": "html", "html": "<p>second</p>" }]));
}

#[test]
fn without_slots_or_credit_there_is_no_slots_key() {
    let shared = Panel::<User>::new("admin").credit(false).shared(&visit(None, "en"), None);

    assert!(shared.get("slots").is_none());
}
