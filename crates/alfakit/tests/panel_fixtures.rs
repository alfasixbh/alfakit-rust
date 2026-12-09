//! The `alfakit` prop and the authentication pages against the PHP package's golden JSON
//! (`tests/fixtures/panel` and `tests/fixtures/pages`). The fixtures are read from this crate,
//! or from `ALFAKIT_FIXTURES` (a checkout where they were generated); a test without its
//! fixture is skipped with a note.
//!
//! PHP sends absolute URLs (`http://localhost/admin`); this crate sends paths (`/admin`), which
//! the renderers treat the same, so the comparison strips the origin.

use std::path::PathBuf;

use alfakit::i18n::Translator;
use alfakit::prelude::*;
use alfakit::{Locale, Visit};
use laravel::auth::Authenticatable;
use laravel::hash::PasswordHash;
use serde_json::{Value, json};

#[derive(Clone)]
struct User {
    id: u64,
}

impl Authenticatable for User {
    type Id = u64;

    fn auth_id(&self) -> u64 {
        self.id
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
        ada()
    }
}

fn ada() -> PanelUser {
    PanelUser { key: json!(1), name: "Ada Admin".into(), email: "ada@example.com".into(), avatar: None }
}

fn fixture(area: &str, file: &str) -> Option<Value> {
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("ALFAKIT_FIXTURES") {
        candidates.push(PathBuf::from(dir));
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"));
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../alfakit-rust/crates/alfakit/tests/fixtures"));

    for dir in candidates {
        if let Ok(text) = std::fs::read_to_string(dir.join(area).join(file)) {
            return serde_json::from_str(&text).ok();
        }
    }

    eprintln!("skipped: fixture {area}/{file} not found");
    None
}

/// The fixture case's Inertia props.
fn case_props(fixture: &Value, name: &str) -> Value {
    let case = fixture["cases"].as_array().and_then(|cases| cases.iter().find(|case| case["name"] == name)).unwrap_or_else(|| panic!("no case {name}"));

    strip_origin(case["response"]["body"]["props"].clone())
}

fn strip_origin(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace("http://localhost", "")),
        Value::Array(items) => Value::Array(items.into_iter().map(strip_origin).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(key, value)| (key, strip_origin(value))).collect()),
        other => other,
    }
}

fn visit(user: Option<PanelUser>, path: &str) -> Visit {
    Visit { user, locale: Locale::new("en"), path: path.into(), csrf: "<csrf>".into() }
}

/// `shared()` with the translations bundle replaced as in the fixtures.
fn shared(panel: &Panel<User>, visit: &Visit) -> Value {
    let mut shared = panel.shared(visit, None);

    assert_eq!(shared["translations"], Translator::new(visit.locale.code()).group("ui"), "translations are the ui bundle");
    assert!(shared["translations"]["search"].is_string());
    shared["translations"] = json!("<translations>");

    shared
}

/// The endpoints PHP announces for features the crate doesn't port (see `Panel::endpoints`).
const UNPORTED_ENDPOINTS: [&str; 10] = ["schemaDeferred", "tableTotals", "tableViews", "tableCells", "pageCall", "undo", "dashboardLayout", "conflicts", "uploadChunks", "shortcuts"];

/// The PHP fixture as the crate sends it: without the endpoints of unported features, and with
/// keyboard shortcuts that can't be changed (the `shortcuts` endpoint isn't served).
fn without_unported(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| {
                    let mut value = without_unported(value);

                    if let (Some(fields), true) = (value.as_object_mut(), key == "endpoints" || key == "keyboardShortcuts") {
                        for unported in UNPORTED_ENDPOINTS.iter().chain(&["customizable", "overrides"]) {
                            fields.remove(*unported);
                        }
                    }

                    (key.clone(), value)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_unported).collect()),
        other => other.clone(),
    }
}

fn assert_same(actual: &Value, expected: &Value, what: &str) {
    let expected = &without_unported(expected);

    if actual != expected {
        let actual_keys: Vec<_> = actual.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let expected_keys: Vec<_> = expected.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();

        for key in expected_keys.iter().chain(actual_keys.iter()) {
            if actual.get(key) != expected.get(key) {
                eprintln!("{what}.{key}:\n  rust: {}\n  php:  {}", json!(actual.get(key)), json!(expected.get(key)));
            }
        }

        panic!("{what} differs from the PHP fixture");
    }
}

#[test]
fn default_panel_matches_php() {
    let Some(fixture) = fixture("panel", "Panel.json") else { return };
    let expected = case_props(&fixture, "default");
    let panel = Panel::<User>::new("admin").login();

    assert_same(&shared(&panel, &visit(Some(ada()), "/admin")), &expected["alfakit"], "alfakit");
}

#[test]
fn brand_options_match_php() {
    let Some(fixture) = fixture("panel", "Panel.json") else { return };
    let expected = case_props(&fixture, "brand");
    let panel = Panel::<User>::new("admin").login().brand_name("Acme").brand_logo("/logo.svg").dark_mode_brand_logo("/logo-dark.svg").brand_logo_height("2rem").favicon("/favicon.ico");

    assert_same(&shared(&panel, &visit(Some(ada()), "/admin")), &expected["alfakit"], "alfakit");
}

/// The FxPages panel's authentication options, as far as the guest pages show them.
fn auth_panel() -> Panel<User> {
    Panel::<User>::new("admin")
        .brand_name("Fixture")
        .login()
        .registration(|_| Box::pin(async { Err(laravel::abort(500)) }))
        .password_reset_with(|_, _, _| Box::pin(async { Ok(()) }))
        .profile(|_, _| Box::pin(async { Ok(()) }))
}

fn without_token(mut page: Value) -> Value {
    if let Some(object) = page.as_object_mut() {
        object.remove("token");
    }
    page
}

#[test]
fn login_page_matches_php() {
    let Some(fixture) = fixture("pages", "Login.json") else { return };
    let expected = case_props(&fixture, "guest login page");
    let panel = auth_panel();
    let t = Translator::default();

    assert_same(&panel.login_page(&t), &without_token(expected["page"].clone()), "page");

    // Guests: no navigation, user, menu, search or shortcuts.
    let shared = shared(&panel, &visit(None, "/admin/login"));
    let php = expected["alfakit"].clone();
    assert_same(&shared, &php, "alfakit");
}

#[test]
fn login_page_without_revealable_passwords_matches_php() {
    let Some(fixture) = fixture("pages", "Login.json") else { return };
    let expected = case_props(&fixture, "login with revealable passwords off and custom slug");
    let panel = auth_panel().revealable_passwords(false).login_route_slug("sign-in");

    assert_same(&panel.login_page(&Translator::default()), &without_token(expected["page"].clone()), "page");
}

#[test]
fn registration_and_password_pages_match_php() {
    let t = Translator::default();
    let panel = auth_panel();

    if let Some(fixture) = fixture("pages", "Register.json") {
        let expected = case_props(&fixture, "guest registration page");
        assert_same(&panel.register_page(&t), &without_token(expected["page"].clone()), "register");
    }

    if let Some(fixture) = fixture("pages", "RequestPasswordReset.json") {
        let expected = case_props(&fixture, "guest request password reset page");
        assert_same(&panel.request_password_reset_page(&t), &without_token(expected["page"].clone()), "request");
    }

    if let Some(fixture) = fixture("pages", "ResetPassword.json") {
        let expected = case_props(&fixture, "guest reset password page with token and email");
        assert_same(&panel.reset_password_page(&t, Some("abc123"), Some("ada@example.com")), &without_token(expected["page"].clone()), "reset");

        let expected = case_props(&fixture, "guest reset password page without query");
        assert_same(&panel.reset_password_page(&t, None, None), &without_token(expected["page"].clone()), "reset without query");
    }
}

#[test]
fn profile_page_matches_php() {
    let Some(fixture) = fixture("pages", "EditProfile.json") else { return };
    let expected = case_props(&fixture, "profile page");

    assert_same(&auth_panel().profile_page(&Translator::default(), &ada()), &without_token(expected["page"].clone()), "page");
}

#[test]
fn arabic_visit_is_translated_and_right_to_left() {
    let panel = Panel::<User>::new("admin").login().locales(["en", "ar"]);
    let mut arabic = visit(Some(ada()), "/admin");
    arabic.locale = panel.localization().resolve(Some("ar"), None);
    let shared = panel.shared(&arabic, None);

    assert_eq!(shared["localization"]["direction"], "rtl");
    assert_eq!(shared["localization"]["switcher"], true);
    assert_eq!(
        shared["localization"]["locales"],
        json!([
            { "code": "en", "tag": "en", "label": "English", "direction": "ltr" },
            { "code": "ar", "tag": "ar", "label": "العربية", "direction": "rtl" },
        ])
    );
    assert_ne!(shared["translations"]["search"], "Search");
    assert_ne!(shared["navigation"][0]["items"][0]["label"], "Dashboard");
    assert_ne!(panel.login_page(&arabic.translator())["title"], "Sign in");
}

#[test]
fn panels_keep_their_own_urls() {
    let team = Panel::<User>::new("team").login().navigation_groups(["Content"]);
    let shared = team.shared(&visit(Some(ada()), "/team"), None);

    assert_eq!(shared["url"], "/team");
    assert_eq!(shared["endpoints"]["action"], "/team/_alfakit/actions");
    assert_eq!(shared["auth"]["login"], "/team/login");
    assert_eq!(shared["navigationState"], json!({ "active": ["0.0"] }));
}

/// A resource of the FxPages panel, as far as the navigation and global search see it.
struct Stub {
    slug: &'static str,
    plural: &'static str,
    label: Option<&'static str>,
    icon: &'static str,
    group: Option<&'static str>,
    title: Option<&'static str>,
}

impl Resource for Stub {
    fn slug(&self) -> &str {
        self.slug
    }

    fn model_label(&self) -> &str {
        self.plural
    }

    fn plural_model_label(&self) -> &str {
        self.plural
    }

    fn navigation_label(&self) -> String {
        self.label.map_or_else(|| alfakit::support::headline(self.plural), str::to_owned)
    }

    fn navigation_icon(&self) -> &str {
        self.icon
    }

    fn navigation_group(&self) -> Option<&str> {
        self.group
    }

    fn record_title_attribute(&self) -> Option<&str> {
        self.title
    }

    fn source(&self) -> std::sync::Arc<dyn DataSource> {
        std::sync::Arc::new(TableSource::new(self.slug))
    }

    fn form(&self, _scope: &Scope) -> Form {
        Form::new()
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new()
    }
}

struct Reports;

impl Page for Reports {
    fn slug(&self) -> &str {
        "reports"
    }

    fn title(&self, _scope: &Scope) -> String {
        "Reports".into()
    }

    fn navigation_icon(&self) -> Option<&str> {
        Some("chart-bar")
    }

    fn navigation_group(&self) -> Option<&str> {
        Some("Content")
    }

    fn navigation_sort(&self) -> i32 {
        3
    }

    fn navigation_badge(&self, _scope: &Scope) -> Option<Value> {
        Some(json!(4))
    }
}

/// The signed-in `alfakit` prop of the FxPages panel (groups, sort, a page badge, the user menu
/// with the profile link, global search and the command palette) on its profile page.
#[test]
fn signed_in_navigation_matches_php() {
    let Some(fixture) = fixture("pages", "EditProfile.json") else { return };
    let expected = case_props(&fixture, "profile page");
    let panel = auth_panel()
        .navigation_groups(["Content", "Settings"])
        .navigation_items([NavigationItem::make("Settings").icon("settings").url("/admin/settings").sort(9)])
        .page(Reports)
        .resource(Stub { slug: "posts", plural: "posts", label: None, icon: "file-text", group: Some("Content"), title: Some("title") })
        .resource(Stub { slug: "categories", plural: "categories", label: None, icon: "folder", group: Some("Content"), title: Some("name") })
        .resource(Stub { slug: "tag-settings", plural: "tags", label: Some("Tag settings"), icon: "", group: Some("Settings"), title: None });

    assert_same(&shared(&panel, &visit(Some(ada()), "/admin/profile")), &expected["alfakit"], "alfakit");
}

/// `panel-options/`: look, layout, languages, menus and the guest prop (generated for this port).
#[test]
fn panel_options_match_php() {
    let Some(fixture) = fixture("panel-options", "PanelOptions.json") else { return };
    let base = || Panel::<User>::new("admin").login();
    let signed_in = visit(Some(ada()), "/admin");

    let look = base()
        .theme("alfakit")
        .colors([("primary", "#4f46e5"), ("brand", "#0f766e")])
        .font("Inter", FontProvider::Bunny, None)
        .radius("0.5rem")
        .density("compact")
        .sidebar_variant("floating")
        .dark_mode(true, false)
        .default_theme_mode("dark")
        .theme_switcher(false);
    assert_same(&shared(&look, &signed_in), &case_props(&fixture, "look")["alfakit"], "look");

    let layout = base()
        .top_navigation(true)
        .topbar(false)
        .sidebar_fully_collapsible_on_desktop(true)
        .max_content_width("7xl")
        .simple_page_max_content_width("md")
        .breadcrumbs(false)
        .unsaved_changes_alerts(true)
        .request_timeout(30)
        .collapsible_navigation_groups(false)
        .sidebar_width("18rem")
        .collapsed_sidebar_width("4rem")
        .spa(false)
        .toast_position(ToastPosition::BottomEnd)
        .credit(false);
    assert_same(&shared(&layout, &signed_in), &case_props(&fixture, "layout")["alfakit"], "layout");

    let locales = base().locales(["en", "ar"]).currency("EUR").timezone("Asia/Bahrain");
    assert_same(&shared(&locales, &signed_in), &case_props(&fixture, "locales")["alfakit"], "locales");

    let menu = base()
        .user_menu_items([MenuItem::make("Docs").icon("book").url("https://alfakit.dev").open_url_in_new_tab(true)])
        .navigation_items([NavigationItem::make("Site").icon("globe").url("https://example.com").group("Links").sort(2)])
        .navigation_groups([NavigationGroup::make("Links").icon("link").collapsed(true)])
        .keyboard_shortcuts(false, true);
    let mut php = case_props(&fixture, "menu")["alfakit"].clone();
    // PHP's `MenuItem::make()` takes a name, not a label: its schema has none.
    php["userMenu"]["items"][0]["label"] = json!("Docs");
    assert_same(&shared(&menu, &signed_in), &php, "menu");

    assert_same(&shared(&base(), &visit(None, "/admin/login")), &case_props(&fixture, "guest")["alfakit"], "guest");
}
