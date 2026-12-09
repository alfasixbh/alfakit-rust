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

#[tokio::test]
async fn repeater_items_are_validated_by_path_and_saved_as_a_list() {
    let form = Form::new().schema(schema![Repeater::make("items").schema(schema![TextInput::make("name").required(), TextInput::make("qty").integer()])]);
    let scope = create();

    let data = object(json!({ "items": [{ "name": "Pen", "qty": "2" }, { "name": null, "qty": "x" }] }));
    let errors = form.validated(&data, &scope.clone().with_state(data.clone())).await.unwrap().unwrap_err();
    assert_eq!(errors, object(json!({ "items.1.name": "The name field is required.", "items.1.qty": "The qty field must be an integer." })));

    let data = object(json!({ "items": [{ "name": "Pen", "qty": "2" }] }));
    let saved = form.validated(&data, &scope.with_state(data.clone())).await.unwrap().unwrap();
    assert_eq!(saved, object(json!({ "items": [{ "name": "Pen", "qty": 2 }] })));
}

#[tokio::test]
async fn builder_blocks_are_typed_and_checked() {
    let form = Form::new().schema(schema![Builder::make("content").blocks(vec![
        Block::make("heading").schema(schema![TextInput::make("text").required()]).max_items(1),
        Block::make("paragraph").schema(schema![Textarea::make("body")]),
    ])]);
    let scope = create();

    let data = object(json!({ "content": [{ "type": "heading", "data": { "text": "" } }, { "type": "video", "data": {} }] }));
    let errors = form.validated(&data, &scope.clone().with_state(data.clone())).await.unwrap().unwrap_err();
    assert_eq!(errors.get("content.0.data.text"), Some(&json!("The text field is required.")));
    assert_eq!(errors.get("content.1.type"), Some(&json!("The selected type is invalid.")));

    let data = object(json!({ "content": [{ "type": "heading", "data": { "text": "Hi" } }, { "type": "heading", "data": { "text": "Again" } }] }));
    let errors = form.validated(&data, &scope.clone().with_state(data.clone())).await.unwrap().unwrap_err();
    assert!(errors.contains_key("content"));

    let data = object(json!({ "content": [{ "type": "paragraph", "data": { "body": "Text" } }] }));
    let saved = form.validated(&data, &scope.with_state(data.clone())).await.unwrap().unwrap();
    assert_eq!(saved, object(json!({ "content": [{ "type": "paragraph", "data": { "body": "Text" } }] })));
}

#[test]
fn repeater_items_hydrate_from_json_text_and_run_their_callbacks() {
    let form = Form::new().schema(schema![Repeater::make("lines").schema(schema![
        TextInput::make("label").after_state_updated(|update| {
            let upper = update.value().as_str().unwrap_or_default().to_uppercase();
            update.set("code", upper);
        }),
        TextInput::make("code"),
    ])]);
    let record = Record::new(1, object(json!({ "lines": "[{\"label\":\"a\",\"code\":\"A\"},{\"label\":\"b\",\"code\":null}]" })));
    let scope = edit();
    let mut state = form.state_of(&record, &scope);

    assert_eq!(state, object(json!({ "lines": [{ "label": "a", "code": "A" }, { "label": "b", "code": null }] })));

    let field = form.field_at("lines.1.label", &scope).unwrap();
    field.after_state_updated(&mut StateUpdate::new(&mut state, &scope, "lines.1.label", Value::Null));

    assert_eq!(state, object(json!({ "lines": [{ "label": "a", "code": "A" }, { "label": "b", "code": "B" }] })));
}

#[test]
fn simple_repeaters_save_plain_values() {
    let form = Form::new().schema(schema![Repeater::make("emails").simple(TextInput::make("email").email())]);
    let scope = create();

    assert_eq!(form.dehydrated(&object(json!({ "emails": [{ "email": "a@example.com" }, "b@example.com"] })), &scope), object(json!({ "emails": ["a@example.com", "b@example.com"] })));
}

#[test]
fn rich_text_is_sanitised_and_markdown_rendered() {
    let form = Form::new().schema(schema![RichEditor::make("body")]);
    let saved = form.dehydrated(
        &object(json!({ "body": "<p onclick=\"x()\">Hi <a href=\"javascript:alert(1)\">x</a><span style=\"color: #ff0000; position: fixed\">red</span></p><script>bad()</script>" })),
        &create(),
    );
    let html = saved["body"].as_str().unwrap();

    assert!(!html.contains("onclick") && !html.contains("javascript") && !html.contains("script") && !html.contains("position"), "{html}");
    assert!(html.contains("color: #ff0000"), "{html}");

    assert_eq!(alfakit::forms::editors::markdown_to_html("Hi <b>x</b> **y**"), "<p>Hi &lt;b&gt;x&lt;/b&gt; <strong>y</strong></p>\n");
}

/// A data source with one relationship's options, for relationship selects.
struct Categories;

impl alfakit::DataSource for Categories {
    fn list(&self, _query: alfakit::source::ListQuery) -> alfakit::source::BoxFuture<'_, laravel::Result<alfakit::source::Paginated>> {
        unimplemented!()
    }
    fn find(&self, _key: Value, _with: Vec<String>) -> alfakit::source::BoxFuture<'_, laravel::Result<Option<Record>>> {
        Box::pin(async { Ok(None) })
    }
    fn create(&self, _attributes: Map<String, Value>) -> alfakit::source::BoxFuture<'_, laravel::Result<Value>> {
        Box::pin(async { Ok(json!(1)) })
    }
    fn update(&self, _key: Value, _attributes: Map<String, Value>) -> alfakit::source::BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async { Ok(()) })
    }
    fn delete(&self, _key: Value) -> alfakit::source::BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async { Ok(()) })
    }
    fn options(&self, relation: &str, _search: Option<String>, _limit: u64) -> alfakit::source::BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        let found = relation == "category";
        Box::pin(async move { Ok(if found { vec![(json!(1), "News".to_owned()), (json!(2), "Guides".to_owned())] } else { Vec::new() }) })
    }
}

#[tokio::test]
async fn relationship_selects_load_their_options_at_the_top_and_in_repeater_items() {
    let form = Form::new().schema(schema![
        Select::make("category_id").relationship("category"),
        Repeater::make("links").schema(schema![Select::make("category_id").relationship("category")]),
    ]);
    let data = object(json!({ "category_id": 2, "links": [{ "category_id": "1" }, { "category_id": 9 }] }));
    let scope = create().with_state(data.clone());

    form.load_options(&Categories, &scope).await.unwrap();
    let errors = form.validated(&data, &scope).await.unwrap().unwrap_err();

    assert_eq!(errors, object(json!({ "links.1.category_id": "The selected category is invalid." })));
}

#[tokio::test]
async fn fields_under_a_layout_state_path_nest_their_state() {
    let form = Form::new().schema(schema![Group::make(schema![TextInput::make("seo").required()]).state_path("meta")]);
    let scope = create();

    // The renderer is told `meta.seo`; the state, rules and saved values use the same path.
    let schema = serde_json::to_string(&form.block(&scope, "create", Map::new(), Vec::new())).unwrap();
    assert!(schema.contains("\"statePath\":\"meta.seo\""), "{schema}");
    assert_eq!(form.default_state(&scope), object(json!({ "meta": { "seo": null } })));

    let errors = form.validated(&object(json!({ "meta": { "seo": "" } })), &scope).await.unwrap().unwrap_err();
    assert!(errors.contains_key("meta.seo"), "{errors:?}");

    let saved = form.validated(&object(json!({ "meta": { "seo": "yes" }, "seo": "ignored" })), &scope).await.unwrap().unwrap();
    assert_eq!(saved, object(json!({ "meta": { "seo": "yes" } })));

    // A JSON column holding the object as text is read like the object.
    let record = Record::new(1, object(json!({ "meta": "{\"seo\":\"stored\"}" })));
    assert_eq!(form.state_of(&record, &scope), object(json!({ "meta": { "seo": "stored" } })));
}
