use alfakit::prelude::*;
use serde_json::json;

fn scope() -> Scope {
    Scope::new("admin", PanelUser::default())
}

#[tokio::test]
async fn required_fields_report_laravel_messages() {
    let form = Form::new().schema(schema![
        TextInput::make("title").required().max_length(5),
        Select::make("status").options([("draft", "Draft")]).required(),
        Textarea::make("body"),
    ]);
    let data = json!({ "title": null, "status": null, "body": null }).as_object().cloned().unwrap();

    let result = form.validated(&data, &scope()).await.unwrap();

    assert_eq!(
        result.unwrap_err(),
        json!({ "title": "The title field is required.", "status": "The status field is required." }).as_object().cloned().unwrap()
    );
}

#[tokio::test]
async fn valid_data_is_dehydrated() {
    let form = Form::new().schema(schema![TextInput::make("title").max_length(5), Toggle::make("is_featured")]);
    let data = json!({ "title": "Hi", "is_featured": true }).as_object().cloned().unwrap();

    let values = form.validated(&data, &scope()).await.unwrap().unwrap();

    assert_eq!(values, json!({ "title": "Hi", "is_featured": true }).as_object().cloned().unwrap());
}

#[tokio::test]
async fn too_long_and_unknown_option_are_refused() {
    let form = Form::new().schema(schema![
        TextInput::make("title").max_length(3),
        Select::make("status").options([("draft", "Draft")]),
    ]);
    let data = json!({ "title": "Too long", "status": "nope" }).as_object().cloned().unwrap();

    let errors = form.validated(&data, &scope()).await.unwrap().unwrap_err();

    assert_eq!(errors["title"], "The title field must not be greater than 3 characters.");
    assert!(errors.contains_key("status"));
}
