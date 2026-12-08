//! Shared helpers of the fixture tests: the PHP fixtures' `Post` record (as the database
//! returns it: booleans as 0/1, JSON columns as text), building a case's form for its context,
//! and comparing the result with the fixture.

#![allow(dead_code)]

use alfakit::forms::{Form, state};
use alfakit::prelude::*;
use serde_json::{Map, Value, json};

/// The fixtures' post (`id` 1), as a `TableSource` reads it from SQLite.
pub fn post() -> Record {
    let attributes = json!({
        "id": 1,
        "author_id": 1,
        "category_id": 1,
        "title": "Hello world",
        "slug": "hello-world",
        "content": "# Title\n\nSome **bold** text.",
        "is_published": 1,
        "published_at": "2026-01-10 09:30:00",
        "rating": 4,
        "meta": "{\"seo\":\"yes\",\"lang\":\"en\"}",
        "images": "[\"posts/a.png\",\"posts/b.png\"]",
        "tags_list": "[\"php\",\"rust\"]",
        "status": "published",
        "created_at": "2026-01-15 10:00:00",
        "updated_at": "2026-01-15 10:00:00",
    });

    Record::new(1, attributes.as_object().cloned().unwrap_or_default())
}

/// A case's components and adjustments.
pub struct Case {
    pub components: Vec<Box<dyn Component>>,
    /// State laid over the hydrated or default state (what PHP's `setup` would have changed).
    pub state: Option<Value>,
    /// Skip the validation rule comparison (rules PHP checks with closures).
    pub ignore_rules: bool,
    /// Skip the dehydrated state comparison.
    pub ignore_dehydrated: bool,
    /// Skip the payload state comparison.
    pub ignore_payload: bool,
}

impl Case {
    pub fn new(components: Vec<Box<dyn Component>>) -> Self {
        Self { components, state: None, ignore_rules: false, ignore_dehydrated: false, ignore_payload: false }
    }

    pub fn state(mut self, state: Value) -> Self {
        self.state = Some(state);
        self
    }

    pub fn ignore_rules(mut self) -> Self {
        self.ignore_rules = true;
        self
    }

    pub fn ignore_dehydrated(mut self) -> Self {
        self.ignore_dehydrated = true;
        self
    }

    pub fn ignore_payload(mut self) -> Self {
        self.ignore_payload = true;
        self
    }
}

/// The scope and state of a fixture case's context.
pub fn context(case: &Value, form: &Form, extra: Option<&Value>) -> Scope {
    let context = &case["context"];
    let operation = match context["operation"].as_str() {
        Some("edit") => Operation::Edit,
        Some("view") => Operation::View,
        _ => Operation::Create,
    };
    let mut scope = Scope::new("admin", PanelUser::default()).with_operation(operation);

    if context.get("record").is_some() {
        scope = scope.with_record(post());
    }

    let mut current = form.server_state(&scope);

    // PHP fills the context state through the fields' hydration (`fill($state)`).
    if let Some(Value::Object(filled)) = context.get("state") {
        let mut attributes = scope.record.as_ref().map(|record| record.attributes.clone()).unwrap_or_default();
        attributes.extend(filled.clone());
        current = form.state_of(&Record::new(1, attributes), &scope);
    }

    for overlay in [extra].into_iter().flatten() {
        if let Value::Object(values) = overlay {
            for (path, value) in values {
                state::set_path(&mut current, path, value.clone());
            }
        }
    }

    scope.with_state(current)
}

fn is_class_name(rule: &Value) -> bool {
    // `ClosureValidationRule`, or an anonymous class (`InvokableValidationRule.php:71$2c3`).
    rule.as_str().is_some_and(|rule| rule.chars().next().is_some_and(char::is_uppercase) && (rule.chars().all(char::is_alphanumeric) || rule.contains(".php:")))
}

/// The fixture's rules without rule objects PHP shows by class name (closures).
fn fixture_rules(rules: &Value) -> Map<String, Value> {
    rules
        .as_object()
        .map(|rules| {
            rules
                .iter()
                .filter_map(|(path, list)| {
                    let kept: Vec<Value> = list.as_array().into_iter().flatten().filter(|rule| !is_class_name(rule)).cloned().collect();
                    (!kept.is_empty()).then(|| (path.clone(), Value::Array(kept)))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Compares a built case with the fixture case; returns the differences.
pub fn compare(id: &str, case: &Value, built: Case) -> Vec<String> {
    let mut failures = Vec::new();
    let form = Form::new().schema(built.components);
    let scope = context(case, &form, built.state.as_ref());

    let mut json = match form.components.first() {
        Some(component) if component.is_visible(&scope) => component.schema(&scope),
        _ => Value::Null,
    };

    // Sealed values differ per run (random IV): the fixtures store `<encrypted>`.
    // Outside a request there is no key to seal with: the field leaves the policy out.
    if case["json"].get("uploadPolicy").is_some() {
        json["uploadPolicy"] = json!("<encrypted>");
    }
    if case["json"].pointer("/fileAttachments/uploadPolicy").is_some() {
        json["fileAttachments"]["uploadPolicy"] = json!("<encrypted>");
    }

    if json != case["json"] {
        failures.push(format!("{id}: json\n  expected {}\n  actual   {}", case["json"], json));
    }

    if let Some(expected) = case.get("payloadState").filter(|_| !built.ignore_payload) {
        let actual = Value::Object(form.visible_state(&scope.state, &scope));

        if &actual != expected {
            failures.push(format!("{id}: payloadState\n  expected {expected}\n  actual   {actual}"));
        }
    }

    if let Some(expected) = case.get("validationRules").filter(|_| !built.ignore_rules) {
        let actual: Map<String, Value> = form
            .rules(&scope)
            .into_iter()
            .flat_map(|(path, rules)| rules.laravel(&path))
            .map(|(path, rules)| (path, json!(rules)))
            .collect();
        let expected = fixture_rules(expected);

        if Value::Object(actual.clone()) != Value::Object(expected.clone()) {
            failures.push(format!("{id}: validationRules\n  expected {}\n  actual   {}", Value::Object(expected), Value::Object(actual)));
        }
    }

    if let Some(expected) = case.get("dehydratedState").filter(|_| !built.ignore_dehydrated) {
        let actual = Value::Object(form.dehydrated(&scope.state, &scope));

        if &actual != expected {
            failures.push(format!("{id}: dehydratedState\n  expected {expected}\n  actual   {actual}"));
        }
    }

    failures
}
