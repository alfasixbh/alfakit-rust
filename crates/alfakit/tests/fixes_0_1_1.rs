//! The fixes of 0.1.1, after the PHP package's 0.2.15: what the browser gets of related
//! records, day-first dates, RepeatableEntry callbacks, merged `class` attributes, colliding
//! routes and where an action's success URL may send the browser.

mod support;

use std::sync::Arc;

use alfakit::actions::{ActionContext, RunEnv};
use alfakit::forms::*;
use alfakit::html::{is_external_redirect, safe_redirect};
use alfakit::infolists::{ImageEntry, RepeatableEntry, TableColumn, TextEntry};
use alfakit::prelude::*;
use alfakit::tables::Column;
use serde_json::{Map, Value, json};

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn create() -> Scope {
    Scope::new("admin", PanelUser::default()).with_operation(Operation::Create)
}

fn edit(record: Record) -> Scope {
    Scope::new("admin", PanelUser::default()).with_operation(Operation::Edit).with_record(record)
}

// ---------------------------------------------------------------- 1. related records' columns

/// A related record as the data source loads it: every column, secrets included.
fn author() -> Value {
    json!({ "id": 7, "name": "Ada", "email": "ada@example.com", "password": "$2y$12$hash", "remember_token": "secret-token" })
}

#[test]
fn relationship_layouts_send_only_their_fields() {
    let form = Form::new().schema(schema![Group::make(schema![TextInput::make("name")]).relationship("author")]);
    let record = Record::new(1, object(json!({ "id": 1, "title": "Hello", "author": author() })));
    let state = form.state_of(&record, &edit(record.clone()));

    assert_eq!(state, object(json!({ "author": { "name": "Ada" } })));
}

#[test]
fn repeater_and_builder_items_send_only_their_fields() {
    let form = Form::new().schema(schema![
        Repeater::make("authors").schema(schema![TextInput::make("name"), TextInput::make("email")]),
        Builder::make("content").blocks(vec![Block::make("person").schema(schema![TextInput::make("name")])]),
    ]);
    let record = Record::new(1, object(json!({ "id": 1, "authors": [author()], "content": [{ "type": "person", "data": author() }] })));
    let state = form.state_of(&record, &edit(record.clone()));
    let text = serde_json::to_string(&state).unwrap();

    assert_eq!(state, object(json!({ "authors": [{ "name": "Ada", "email": "ada@example.com" }], "content": [{ "type": "person", "data": { "name": "Ada" } }] })));
    assert!(!text.contains("secret-token") && !text.contains("$2y$"), "{text}");
}

// ---------------------------------------------------------------- 2. day-first DatePicker

fn due_on() -> DatePicker {
    DatePicker::make("due_on").format("d/m/Y")
}

#[test]
fn a_day_first_date_keeps_day_and_month_when_filled() {
    let form = Form::new().schema(schema![due_on()]);

    for value in ["05/12/2026", "25/12/2026"] {
        let record = Record::new(1, object(json!({ "due_on": value })));
        assert_eq!(form.state_of(&record, &edit(record.clone())), object(json!({ "due_on": value })), "{value}");
    }

    // A stored ISO date is shown in the field's format.
    let record = Record::new(1, object(json!({ "due_on": "2026-12-05" })));
    assert_eq!(form.state_of(&record, &edit(record.clone())), object(json!({ "due_on": "05/12/2026" })));
}

#[tokio::test]
async fn a_day_first_date_is_saved_as_sent() {
    let form = Form::new().schema(schema![due_on()]);

    for value in ["05/12/2026", "25/12/2026"] {
        let saved = form.validated(&object(json!({ "due_on": value })), &create()).await.unwrap();
        assert_eq!(saved, Ok(object(json!({ "due_on": value }))), "{value}");
    }

    // Not a day of that month: not a date in this format.
    let errors = form.validated(&object(json!({ "due_on": "31/02/2026" })), &create()).await.unwrap().unwrap_err();
    assert!(errors.contains_key("due_on"), "{errors:?}");
}

#[tokio::test]
async fn day_first_bounds_and_disabled_dates_are_read_in_the_field_format() {
    let form = Form::new().schema(schema![due_on().min_date("2026-12-01").max_date("2026-12-31").disabled_dates(["2026-12-05"])]);
    let errors = |value: &'static str| {
        let form = &form;
        async move { form.validated(&object(json!({ "due_on": value })), &create()).await.unwrap().err().unwrap_or_default() }
    };

    assert!(errors("06/12/2026").await.is_empty());
    assert!(errors("12/12/2026").await.is_empty());
    assert!(!errors("05/12/2026").await.is_empty());
    assert_eq!(errors("25/11/2026").await, object(json!({ "due_on": "The due on field must be a date after or equal to 01/12/2026." })));
    assert!(!errors("02/01/2027").await.is_empty());
}

#[test]
fn day_first_bounds_disabled_and_focused_dates_are_sent_in_the_field_format() {
    let picker = due_on().min_date("2026-12-01").disabled_dates(["2026-12-05"]).default_focused_date("2026-12-10").datalist(["2026-12-24"]);
    let schema = picker.schema(&create());

    assert_eq!(schema["minDate"], json!("01/12/2026"));
    assert_eq!(schema["disabledDates"], json!(["05/12/2026"]));
    assert_eq!(schema["defaultFocusedDate"], json!("10/12/2026"));
    // PHP leaves the datalist as given.
    assert_eq!(schema["datalist"], json!(["2026-12-24"]));
}

// ---------------------------------------------------------------- 3. RepeatableEntry callbacks

#[test]
fn repeatable_entry_callbacks_get_the_item_record() {
    let post = Record::new(1, object(json!({ "id": 1, "title": "Post", "comments": [{ "id": 10, "author_name": "Bob", "body": "Nice" }, { "id": 11, "author_name": "Cy", "body": "" }] })));
    let scope = Scope::new("admin", PanelUser::default()).with_operation(Operation::View).with_record(post);
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let saw = seen.clone();
    let components = schema![RepeatableEntry::make("comments").table(vec![TableColumn::make("Who"), TableColumn::make("Said")]).schema(schema![
        TextEntry::make("who").state_using(move |scope| {
            saw.lock().unwrap().push(scope.record.as_ref().and_then(|record| record.text("id")).unwrap_or_default());
            json!(format!("{} says", scope.record.as_ref().and_then(|record| record.text("author_name")).unwrap_or_default()))
        }),
        TextEntry::make("body")
            .format_state_using(|item| format!("{}: {}", item.record.and_then(|record| record.text("author_name")).unwrap_or_default(), item.state.as_str().unwrap_or_default()))
            .color(alfakit::infolists::Dynamic::using(|item| item.record.and_then(|record| record.text("id"))))
            .visible_when(|scope| scope.record.as_ref().and_then(|record| record.text("body")).is_some_and(|body| !body.is_empty())),
    ])];
    let schema = alfakit::component::schemas(&components, &scope);
    let items = &schema[0]["items"];

    assert_eq!(items[0][0]["state"], json!("Bob says"));
    assert_eq!(items[1][0]["state"], json!("Cy says"));
    assert_eq!(items[0][1]["state"], json!("Bob: Nice"), "{}", items[0][1]);
    assert_eq!(items[0][1]["color"], json!("10"), "{}", items[0][1]);
    // Hidden for the item whose body is empty, not for the page's record.
    assert_eq!(items[1].as_array().map(Vec::len), Some(1), "{}", items[1]);
    // The table's column names don't run the children with the page's record (PHP's typed
    // closures crashed on it).
    assert_eq!(*seen.lock().unwrap(), ["10", "11"]);
    assert_eq!(schema[0]["table"], json!([{ "label": "Who", "name": "who" }, { "label": "Said", "name": "body" }]));
}

// ---------------------------------------------------------------- 4. merged `class`

#[tokio::test]
async fn merged_extra_attributes_join_classes() {
    let scope = create();
    let class = |value: &Value, key: &str| value[key]["class"].clone();

    let field = TextInput::make("title")
        .extra_attributes(json!({ "class": "a", "id": "x" }))
        .extra_attributes(json!({ "class": "b" }))
        .extra_input_attributes(json!({ "class": "a" }))
        .extra_input_attributes(json!({ "class": "b" }))
        .extra_field_wrapper_attributes(json!({ "class": "a" }))
        .extra_field_wrapper_attributes(json!({ "class": "b" }))
        .schema(&scope);
    assert_eq!(class(&field, "extraAttributes"), json!("a b"), "{field}");
    assert_eq!(field["extraAttributes"]["id"], json!("x"));
    assert_eq!(class(&field, "extraInputAttributes"), json!("a b"));
    assert_eq!(class(&field, "extraFieldWrapperAttributes"), json!("a b"));

    let components = schema![
        TextEntry::make("title").extra_entry_wrapper_attributes(json!({ "class": "a" }), false).extra_entry_wrapper_attributes(json!({ "class": "b", "id": "y" }), true),
        TextEntry::make("slug").extra_entry_wrapper_attributes(json!({ "class": "a" }), false).extra_entry_wrapper_attributes(json!({ "class": "b" }), false),
        ImageEntry::make("images").extra_img_attributes(json!({ "class": "a" }), false).extra_img_attributes(json!({ "class": "b" }), true),
    ];
    let entries = alfakit::component::schemas(&components, &scope.clone().with_record(support::post()));
    assert_eq!(class(&entries[0], "extraEntryWrapperAttributes"), json!("a b"), "{}", entries[0]);
    assert_eq!(entries[0]["extraEntryWrapperAttributes"]["id"], json!("y"));
    // Without merge the last call wins.
    assert_eq!(class(&entries[1], "extraEntryWrapperAttributes"), json!("b"));
    assert_eq!(class(&entries[2], "extraImgAttributes"), json!("a b"), "{}", entries[2]);

    let action = Action::make("go")
        .extra_attributes(json!({ "class": "a" }))
        .extra_attributes(json!({ "class": "b" }))
        .extra_modal_window_attributes(json!({ "class": "a" }))
        .extra_modal_window_attributes(json!({ "class": "b" }))
        .extra_modal_overlay_attributes(json!({ "class": "a" }))
        .extra_modal_overlay_attributes(json!({ "class": "b" }));
    let context = ActionContext::new(scope.clone());
    let schema = action.to_schema(&context);
    assert_eq!(class(&schema, "extraAttributes"), json!("a b"), "{schema}");
    let modal = alfakit::actions::modal_schema(&[action.requires_confirmation()], &context, None, &Default::default()).await.unwrap();
    let alfakit::actions::ModalResponse::Schema(modal) = modal else { panic!("no modal") };
    assert_eq!(class(&modal, "windowAttributes"), json!("a b"), "{modal}");
    assert_eq!(class(&modal, "overlayAttributes"), json!("a b"));

    let column = alfakit::tables::TextColumn::make("title").extra_header_attributes(json!({ "class": "a" })).extra_header_attributes(json!({ "class": "b" }));
    assert_eq!(column.base().extra_header_attributes.get("class"), Some(&json!("a b")));
}

#[test]
fn class_lists_are_joined_without_repeats() {
    let mut attributes = object(json!({ "class": "a b", "id": "x" }));
    alfakit::html::merge_attributes(&mut attributes, object(json!({ "class": "b c", "id": "y", "data-x": 1 })));

    assert_eq!(attributes, object(json!({ "class": "a b c", "id": "y", "data-x": 1 })));

    // `@class`-style lists, and styles joined with `; `.
    let mut attributes = object(json!({ "class": ["a", { "b": true, "c": false }], "style": "color: red;" }));
    alfakit::html::merge_attributes(&mut attributes, object(json!({ "class": { "d": true }, "style": "margin: 0" })));
    assert_eq!(attributes, object(json!({ "class": "a b d", "style": "color: red; margin: 0" })));
}

// ---------------------------------------------------------------- 6. redirects

#[test]
fn redirects_follow_the_php_rule() {
    let host = Some("app.test");
    // (url, default, external: true)
    let cases: &[(&str, bool, bool)] = &[
        ("/admin/posts?x=1#y", true, true),
        ("/", true, true),
        ("/files/my doc", true, true),
        ("https://app.test/admin", true, true),
        ("http://APP.test:8080/admin", true, true),
        ("https://evil.test/", false, true),
        ("https://checkout.stripe.com/c/pay/x", false, true),
        ("//evil.test", false, false),
        ("///evil.test", false, false),
        ("/\\evil.test", false, false),
        ("/\t/evil.test", false, false),
        ("https://app.test\\@evil.test", false, false),
        ("https://user@app.test/", false, false),
        ("https://user:pass@app.test/", false, false),
        ("https://app.test@evil.test/", false, false),
        ("https:evil.test", false, false),
        ("https:///evil.test", false, false),
        ("javascript:alert(1)", false, false),
        ("JAVASCRIPT:alert(1)", false, false),
        ("mailto:a@b.c", false, false),
        ("ftp://app.test/x", false, false),
        ("data:text/html,x", false, false),
        ("posts/1", false, false),
        ("?page=2", false, false),
        ("#top", false, false),
        ("../x", false, false),
        ("/x\u{7f}", false, false),
        ("/x\u{0c}", false, false),
        ("", false, false),
        ("   ", false, false),
    ];

    for (url, default, external) in cases {
        assert_eq!(safe_redirect(url, false, host).is_some(), *default, "default: {url:?}");
        assert_eq!(safe_redirect(url, true, host).is_some(), *external, "external: {url:?}");
    }

    // PHP's trim: surrounding whitespace is dropped; the URL is otherwise returned as given.
    assert_eq!(safe_redirect(" /admin \n", false, host).as_deref(), Some("/admin"));
    assert_eq!(safe_redirect("\u{0c}/admin", false, host), None);
    // Without the request's host, only paths (or opted-in URLs) are allowed.
    assert_eq!(safe_redirect("https://app.test/admin", false, None), None);
    assert_eq!(safe_redirect("https://app.test/admin", true, None).as_deref(), Some("https://app.test/admin"));
}

#[test]
fn a_redirect_leaves_the_origin_when_scheme_host_or_port_differ() {
    let origin = "https://app.test";

    assert!(!is_external_redirect("/admin", origin));
    assert!(!is_external_redirect("https://app.test/admin", origin));
    assert!(!is_external_redirect("https://APP.test:443/admin", origin));
    assert!(is_external_redirect("http://app.test/admin", origin));
    assert!(is_external_redirect("https://app.test:8443/admin", origin));
    assert!(is_external_redirect("https://evil.test/", origin));
    assert!(!is_external_redirect("http://localhost:8091/admin", "http://localhost:8091"));
    assert!(is_external_redirect("http://localhost/admin", "http://localhost:8091"));
}

async fn redirect_of(action: Action, host: Option<&str>) -> Option<String> {
    let env = RunEnv { host: host.map(str::to_owned), ..RunEnv::default() };
    let context = ActionContext::new(create());

    alfakit::actions::execute(&[action], context, Default::default(), &env).await.unwrap().redirect
}

fn go() -> Action {
    Action::make("go").action(|_| Box::pin(async { Ok(ActionOutcome::default()) }))
}

#[tokio::test]
async fn a_success_url_off_the_site_is_ignored_unless_external() {
    let host = Some("app.test");

    assert_eq!(redirect_of(go().success_redirect_url("https://evil.example/x"), host).await, None);
    assert_eq!(redirect_of(go().success_redirect_url("//evil.example/x"), host).await, None);
    assert_eq!(redirect_of(go().success_redirect_url("javascript:alert(1)"), host).await, None);
    assert_eq!(redirect_of(go().success_redirect_url("/admin/posts"), host).await.as_deref(), Some("/admin/posts"));
    assert_eq!(redirect_of(go().success_redirect_url("https://app.test/admin"), host).await.as_deref(), Some("https://app.test/admin"));

    assert_eq!(redirect_of(go().success_redirect_url_external("https://checkout.example/pay"), host).await.as_deref(), Some("https://checkout.example/pay"));
    assert_eq!(redirect_of(go().success_redirect_url_external("javascript:alert(1)"), host).await, None);
    assert_eq!(redirect_of(go().success_redirect_url_external("//evil.example/x"), host).await, None);
}

#[tokio::test]
async fn a_rejected_success_url_falls_back_to_the_handlers_redirect() {
    let handler = Action::make("go").action(|_| Box::pin(async { Ok(ActionOutcome::default().redirect("/admin/elsewhere")) })).success_redirect_url("https://evil.example/x");

    assert_eq!(redirect_of(handler, Some("app.test")).await.as_deref(), Some("/admin/elsewhere"));
}

// ---------------------------------------------------------------- 7. colliding routes

#[derive(Clone)]
struct User;

impl laravel::auth::Authenticatable for User {
    type Id = u64;

    fn auth_id(&self) -> u64 {
        1
    }

    fn auth_password(&self) -> Option<&laravel::hash::PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

impl HasPanelUser for User {
    fn panel_user(&self) -> PanelUser {
        PanelUser::default()
    }
}

struct Posts(&'static str, Option<ParentResource>);

impl Resource for Posts {
    fn slug(&self) -> &str {
        self.0
    }

    fn model_label(&self) -> &str {
        "record"
    }

    fn plural_model_label(&self) -> &str {
        "records"
    }

    fn source(&self) -> Arc<dyn DataSource> {
        Arc::new(TableSource::new(self.0))
    }

    fn form(&self, _scope: &Scope) -> Form {
        Form::new()
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new()
    }

    fn parent(&self) -> Option<ParentResource> {
        self.1.clone()
    }
}

struct Reports(&'static str);

impl Page for Reports {
    fn slug(&self) -> &str {
        self.0
    }

    fn title(&self, _scope: &Scope) -> String {
        "Reports".into()
    }
}

fn nested(slug: &'static str, parent: &str) -> Posts {
    Posts(slug, Some(ParentResource::new(parent, slug)))
}

#[test]
fn a_panel_whose_routes_collide_is_refused() {
    let panel = || Panel::<User>::new("admin");

    assert_eq!(panel().resource(Posts("posts", None)).resource(nested("comments", "posts")).page(Reports("reports")).validate(), Ok(()));

    // A nested resource and a top-level one (or two top-level ones) with one slug: one of them
    // was silently unreachable.
    let error = panel().resource(Posts("posts", None)).resource(Posts("comments", None)).resource(nested("comments", "posts")).validate().unwrap_err();
    assert!(error.contains("[comments]") && error.contains("slug"), "{error}");
    assert!(panel().resource(Posts("posts", None)).resource(Posts("posts", None)).validate().is_err());

    // A custom page on a resource's URL.
    let error = panel().resource(Posts("posts", None)).page(Reports("posts")).validate().unwrap_err();
    assert!(error.contains("[posts]"), "{error}");
    assert!(panel().page(Reports("reports")).page(Reports("reports")).validate().is_err());

    // A nested resource on its parent's edit URL, or without its parent (or under a nested one).
    assert!(panel().resource(Posts("posts", None)).resource(nested("edit", "posts")).validate().is_err());
    assert!(panel().resource(nested("comments", "posts")).validate().is_err());
    assert!(panel().resource(Posts("posts", None)).resource(nested("comments", "posts")).resource(Posts("replies", Some(ParentResource::new("comments", "replies")))).validate().is_err());
}
