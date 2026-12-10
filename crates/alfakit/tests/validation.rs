use alfakit::prelude::*;
use serde_json::json;

fn scope() -> Scope {
    Scope::new("admin", PanelUser::default())
}

#[tokio::test]
async fn required_fields_report_laravel_messages() {
    let form = Form::new().schema(schema![TextInput::make("title").required().max_length(5), Select::make("status").options([("draft", "Draft")]).required(), Textarea::make("body"),]);
    let data = json!({ "title": null, "status": null, "body": null }).as_object().cloned().unwrap();

    let result = form.validated(&data, &scope()).await.unwrap();

    assert_eq!(result.unwrap_err(), json!({ "title": "The title field is required.", "status": "The status field is required." }).as_object().cloned().unwrap());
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
    let form = Form::new().schema(schema![TextInput::make("title").max_length(3), Select::make("status").options([("draft", "Draft")]),]);
    let data = json!({ "title": "Too long", "status": "nope" }).as_object().cloned().unwrap();

    let errors = form.validated(&data, &scope()).await.unwrap().unwrap_err();

    assert_eq!(errors["title"], "The title field must not be greater than 3 characters.");
    assert!(errors.contains_key("status"));
}

// ------------------------------------------------------------ translated messages

use alfakit::forms::{CheckboxList, TagsInput};
use alfakit::i18n::Translator;
use alfakit::validation::messages::ValueKind;
use alfakit::validation::{FieldRules, validate_in};
use laravel::validation::Rule;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Laravel Lang's lines of a language, as the crate embeds them: the expected messages.
fn laravel_lang(locale: &str) -> HashMap<String, String> {
    let path = format!("{}/lang/validation/{locale}.json", env!("CARGO_MANIFEST_DIR"));

    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A line with its placeholders filled in.
fn fill(line: &str, pairs: &[(&str, &str)]) -> String {
    pairs.iter().fold(line.to_owned(), |line, (name, value)| line.replace(&format!(":{name}"), value))
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

fn arabic_scope() -> Scope {
    Scope::new("admin", PanelUser::default()).with_translator(Translator::new("ar"))
}

#[tokio::test]
async fn messages_follow_the_request_language() {
    let ar = laravel_lang("ar");
    let form = Form::new().schema(schema![
        TextInput::make("title").label("العنوان").required(),
        TextInput::make("summary").label("الملخص").max_length(5),
        TextInput::make("email").label("البريد").email(),
        TextInput::make("code").label("الرمز").min_length(3),
        TextInput::make("qty").label("الكمية").integer().max_value(10),
        Select::make("status").label("الحالة").options([("draft", "Draft")]),
        CheckboxList::make("colors").label("الألوان").options([("red", "Red")]),
        TagsInput::make("tags").label("الوسوم").nested_rule("max:3", Rule::max_length(3)),
    ]);
    let data = object(json!({
        "title": "", "summary": "abcdefgh", "email": "not-an-email", "code": "ab", "qty": "20",
        "status": "nope", "colors": ["blue"], "tags": ["ok", "too long"],
    }));

    let errors = form.validated(&data, &arabic_scope()).await.unwrap().unwrap_err();

    assert_eq!(
        errors,
        object(json!({
            "title": fill(&ar["required"], &[("attribute", "العنوان")]),
            "summary": fill(&ar["max.string"], &[("attribute", "الملخص"), ("max", "5")]),
            "email": fill(&ar["email"], &[("attribute", "البريد")]),
            "code": fill(&ar["min.string"], &[("attribute", "الرمز"), ("min", "3")]),
            "qty": fill(&ar["max.numeric"], &[("attribute", "الكمية"), ("max", "10")]),
            "status": fill(&ar["in"], &[("attribute", "الحالة")]),
            "colors": fill(&ar["in"], &[("attribute", "الألوان")]),
            "tags": fill(&ar["max.string"], &[("attribute", "الوسوم"), ("max", "3")]),
        }))
    );

    for (path, message) in &errors {
        let message = message.as_str().unwrap();
        assert!(!message.contains(':'), "{path}: placeholder left in {message:?}");
        assert!(!message.contains("The "), "{path}: English message {message:?}");
    }
}

#[tokio::test]
async fn counts_and_numbers_pick_their_lines() {
    let de = laravel_lang("de");
    let form = Form::new().schema(schema![
        Select::make("tags").label("Schlagwörter").multiple().options([("a", "A"), ("b", "B"), ("c", "C")]).max_items(2),
        TextInput::make("price").label("Preis").numeric().min_value(5),
    ]);
    let data = object(json!({ "tags": ["a", "b", "c"], "price": "1" }));
    let scope = Scope::new("admin", PanelUser::default()).with_translator(Translator::new("de"));

    let errors = form.validated(&data, &scope).await.unwrap().unwrap_err();

    // Laravel lowercases nothing in German either: the label as the form gives it, lowercased.
    assert_eq!(errors["tags"], fill(&de["max.array"], &[("attribute", "schlagwörter"), ("Attribute", "Schlagwörter"), ("max", "2")]));
    assert_eq!(errors["price"], fill(&de["min.numeric"], &[("attribute", "preis"), ("Attribute", "Preis"), ("min", "5")]));
}

#[tokio::test]
async fn english_other_languages_and_own_messages_fall_back() {
    let fields = || {
        let mut name = FieldRules::new();
        name.label = Some("Name".into());
        name.required = true;

        let mut slug = FieldRules::new();
        slug.push(Rule::allowed_keys(["a"]));

        let mut title = FieldRules::new();
        title.push(Rule::min_length(5).message("Pick a longer :attribute."));

        vec![("name".to_owned(), name), ("slug".to_owned(), slug), ("title".to_owned(), title)]
    };
    let data = object(json!({ "slug": { "b": 1 }, "title": "x" }));
    let english = object(json!({
        "name": "The name field is required.",
        "slug": "The slug field must only contain the following keys: a.",
        "title": "Pick a longer title.",
    }));

    for locale in ["en", "sw", "en_GB"] {
        let errors = validate_in(&Translator::new(locale), &data, fields()).await.unwrap().unwrap_err();
        assert_eq!(errors, english, "{locale}");
    }

    let errors = validate_in(&Translator::new("ar"), &data, fields()).await.unwrap().unwrap_err();
    let ar = laravel_lang("ar");

    assert_eq!(errors["name"], fill(&ar["required"], &[("attribute", "name")]));
    assert_eq!(errors["slug"], "The slug field must only contain the following keys: a.", "Laravel Lang has no `allowed_keys`");
    assert_eq!(errors["title"], "Pick a longer title.");
}

#[test]
fn lines_are_looked_up_as_laravel_does() {
    let (ar, pt_br) = (laravel_lang("ar"), laravel_lang("pt_BR"));
    let cases = [
        ("ar", "max", ValueKind::String, &ar["max.string"]),
        ("ar", "max", ValueKind::Numeric, &ar["max.numeric"]),
        ("ar", "max", ValueKind::Array, &ar["max.array"]),
        ("ar", "max", ValueKind::File, &ar["max.file"]),
        ("ar", "required", ValueKind::Numeric, &ar["required"]),
        ("ar_SA", "email", ValueKind::String, &ar["email"]),
        ("pt_BR", "required", ValueKind::String, &pt_br["required"]),
    ];

    for (locale, rule, kind, expected) in cases {
        assert_eq!(Translator::new(locale).validation_message(rule, kind), Some(expected.as_str()), "{locale} {rule}");
    }

    assert_eq!(Translator::new("en").validation_message("required", ValueKind::String), None, "English is Laravel Rust's");
    assert_eq!(Translator::new("ar").validation_message("no_such_rule", ValueKind::String), None);

    for locale in alfakit::i18n::shipped().filter(|locale| *locale != "en") {
        assert!(Translator::new(locale).validation_message("required", ValueKind::String).is_some(), "{locale} has no validation messages");
    }
}
