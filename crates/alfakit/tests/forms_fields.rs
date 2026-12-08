//! Behaviour of form fields beyond their JSON: validation messages, hydration of raw database
//! values, dehydration, disabled and read-only fields, and `afterStateUpdated`.

mod support;

use alfakit::forms::*;
use alfakit::prelude::*;
use serde_json::{Map, Value, json};

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn create() -> Scope {
    Scope::new("admin", PanelUser::default()).with_operation(Operation::Create)
}

fn edit() -> Scope {
    Scope::new("admin", PanelUser::default()).with_operation(Operation::Edit).with_record(support::post())
}

#[tokio::test]
async fn nested_paths_are_validated_and_saved_nested() {
    let form = Form::new().schema(schema![TextInput::make("author.name").required().max_length(3)]);

    let errors = form.validated(&object(json!({ "author": { "name": "Too long" } })), &create()).await.unwrap().unwrap_err();
    assert_eq!(errors, object(json!({ "author.name": "The name field must not be greater than 3 characters." })));

    let saved = form.validated(&object(json!({ "author": { "name": "Ada" } })), &create()).await.unwrap().unwrap();
    assert_eq!(saved, object(json!({ "author": { "name": "Ada" } })));
}

#[tokio::test]
async fn numbers_are_checked_and_saved_as_numbers() {
    let form = Form::new().schema(schema![TextInput::make("price").numeric().min_value(1), TextInput::make("qty").integer()]);

    let errors = form.validated(&object(json!({ "price": "abc", "qty": "1.5" })), &create()).await.unwrap().unwrap_err();
    assert_eq!(errors, object(json!({ "price": "The price field must be a number.", "qty": "The qty field must be an integer." })));

    let errors = form.validated(&object(json!({ "price": "0.5", "qty": "2" })), &create()).await.unwrap().unwrap_err();
    assert_eq!(errors, object(json!({ "price": "The price field must be at least 1." })));

    let saved = form.validated(&object(json!({ "price": "12.50", "qty": "2" })), &create()).await.unwrap().unwrap();
    assert_eq!(saved, object(json!({ "price": 12.5, "qty": 2 })));
}

#[tokio::test]
async fn options_refuse_unknown_and_disabled_values() {
    let form = Form::new().schema(schema![
        Select::make("status").options([("draft", "Draft"), ("archived", "Archived")]).disable_options(["archived"]),
        CheckboxList::make("tags").options([("php", "PHP"), ("rust", "Rust")]),
        Radio::make("kind").options([("a", "A")]),
    ]);

    let errors = form.validated(&object(json!({ "status": "archived", "tags": ["php", "go"], "kind": "b" })), &create()).await.unwrap().unwrap_err();
    assert_eq!(
        errors,
        object(json!({ "status": "The selected status is invalid.", "tags": "The selected tags is invalid.", "kind": "The selected kind is invalid." }))
    );

    let saved = form.validated(&object(json!({ "status": "draft", "tags": ["rust"], "kind": null })), &create()).await.unwrap().unwrap();
    assert_eq!(saved, object(json!({ "status": "draft", "tags": ["rust"], "kind": null })));
}

#[test]
fn raw_database_values_are_hydrated() {
    let form = Form::new().schema(schema![
        Toggle::make("is_published"),
        Checkbox::make("missing"),
        CheckboxList::make("tags_list").options([("php", "PHP"), ("rust", "Rust")]),
        Select::make("images").multiple(),
        TextInput::make("title").translatable(["en", "fr"]),
    ]);
    let scope = edit();

    assert_eq!(
        form.state_of(&support::post(), &scope),
        object(json!({
            "is_published": true,
            "missing": false,
            "tags_list": ["php", "rust"],
            "images": ["posts/a.png", "posts/b.png"],
            "title": { "en": "Hello world", "fr": null },
        }))
    );
}

#[tokio::test]
async fn translatable_fields_validate_each_language() {
    let form = Form::new().schema(schema![TextInput::make("title").translatable(["en", "fr"]).required().max_length(5)]);

    let errors = form.validated(&object(json!({ "title": { "en": null, "fr": "Bonjour!" } })), &create()).await.unwrap().unwrap_err();
    assert_eq!(errors.get("title.en"), Some(&json!("The title field is required.")));
    assert!(errors.contains_key("title.fr"));

    let saved = form.validated(&object(json!({ "title": { "en": "Hi", "fr": "" } })), &create()).await.unwrap().unwrap();
    assert_eq!(saved, object(json!({ "title": { "en": "Hi" } })));
}

#[tokio::test]
async fn disabled_fields_are_not_saved_and_read_only_fields_keep_the_record_value() {
    let form = Form::new().schema(schema![TextInput::make("title").read_only(), TextInput::make("slug").disabled().required(), TextInput::make("status")]);

    let saved = form.validated(&object(json!({ "title": "Forged", "slug": null, "status": "draft" })), &edit()).await.unwrap().unwrap();

    assert_eq!(saved, object(json!({ "title": "Hello world", "status": "draft" })));
}

#[test]
fn hidden_fields_are_left_out_of_the_state_the_browser_gets() {
    let form = Form::new().schema(schema![TextInput::make("title"), TextInput::make("secret").hidden()]);
    let scope = create().with_state(object(json!({ "title": "A", "secret": "B" })));

    assert_eq!(form.visible_state(&scope.state, &scope), object(json!({ "title": "A" })));
}

#[test]
fn after_state_updated_sets_other_fields() {
    let form = Form::new().schema(schema![
        TextInput::make("title").after_state_updated(|update| {
            let slug = update.value().as_str().unwrap_or_default().to_lowercase().replace(' ', "-");
            update.set("slug", slug);
        }),
        TextInput::make("slug"),
    ]);
    let scope = create();
    let mut state = object(json!({ "title": "Hello World", "slug": null }));
    let field = form.field_at("title", &scope).unwrap();

    field.after_state_updated(&mut StateUpdate::new(&mut state, &scope, "title", Value::Null));

    assert_eq!(state, object(json!({ "title": "Hello World", "slug": "hello-world" })));
}

#[test]
fn fix_indistinct_state_turns_the_others_off() {
    let mut state = object(json!({ "items": [{ "main": true }, { "main": true }, { "main": false }] }));
    let scope = create();
    let checkbox = Checkbox::make("main").fix_indistinct_state();

    alfakit::Field::after_state_updated(&checkbox, &mut StateUpdate::new(&mut state, &scope, "items.1.main", json!(false)));

    assert_eq!(state, object(json!({ "items": [{ "main": false }, { "main": true }, { "main": false }] })));
}

#[test]
fn labels_follow_php() {
    assert_eq!(label_from_name("url"), "URL");
    assert_eq!(label_from_name("author_id"), "Author");
    assert_eq!(label_from_name("seo_title"), "SEO title");
    assert_eq!(label_from_name("author.name"), "Name");
    assert_eq!(label_from_name("isFeatured"), "Is featured");
}
