//! Shared helpers for the fixture tests: loading golden JSON from the PHP package and the
//! records the fixtures were made with.
#![allow(dead_code)]

pub mod actions;
pub mod database;
pub mod tables;

use std::path::PathBuf;

use alfakit::{Operation, PanelUser, Record, Scope};
use serde_json::{Map, Value, json};

/// The fixtures folder: `ALFAKIT_FIXTURES`, or this crate's `tests/fixtures`.
pub fn fixtures_dir() -> PathBuf {
    std::env::var_os("ALFAKIT_FIXTURES").map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"), PathBuf::from)
}

/// A fixture file, parsed.
pub fn fixture(path: &str) -> Value {
    let file = fixtures_dir().join(path);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));

    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

/// The cases of a fixture file by name.
pub fn cases(path: &str) -> Vec<(String, Value)> {
    fixture(path)["cases"].as_array().cloned().unwrap_or_default().into_iter().map(|case| (case["name"].as_str().unwrap_or_default().to_owned(), case)).collect()
}

pub fn scope(operation: Operation) -> Scope {
    Scope::new("admin", PanelUser { key: json!(1), name: "Ada Lovelace".into(), email: "ada@example.com".into(), avatar: None }).with_operation(operation)
}

/// The post the forms fixtures create for record cases (`cases.php` `RECORD`).
pub fn post() -> Record {
    let Value::Object(attributes) = json!({
        "id": 1,
        "author_id": 1,
        "category_id": 1,
        "title": "Hello world",
        "slug": "hello-world",
        "content": "# Title\n\nSome **bold** text.",
        "is_published": true,
        "published_at": "2026-01-10 09:30:00",
        "rating": 4,
        "meta": { "seo": "yes", "lang": "en" },
        "images": ["posts/a.png", "posts/b.png"],
        "tags_list": ["php", "rust"],
        "status": "published",
        "author": { "id": 1, "name": "Ada Lovelace", "email": "ada@example.com" },
        "category": { "id": 1, "name": "News", "slug": "news" },
    }) else {
        unreachable!()
    };

    Record::new(json!(1), attributes)
}

/// Compares a rendered schema with the PHP one. Fields (nodes with a `statePath`) belong to
/// the forms port: for them only what a container decides is compared (type, key, name,
/// state path, disabled, inline label, column span).
pub fn assert_schema(case: &str, expected: &Value, actual: &Value) {
    let mut path = Vec::new();

    if let Err(message) = compare(expected, actual, &mut path) {
        panic!("{case}: {message}\n expected: {expected}\n   actual: {actual}");
    }
}

fn compare(expected: &Value, actual: &Value, path: &mut Vec<String>) -> Result<(), String> {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            if expected.contains_key("statePath") && expected.contains_key("name") {
                return compare_field(expected, actual, path);
            }

            for key in expected.keys().chain(actual.keys()) {
                path.push(key.clone());
                compare(expected.get(key).unwrap_or(&Value::Null), actual.get(key).unwrap_or(&Value::Null), path)?;
                path.pop();
            }

            Ok(())
        }
        (Value::Array(expected), Value::Array(actual)) => {
            if expected.len() != actual.len() {
                return Err(format!("{}: {} items, expected {}", path.join("."), actual.len(), expected.len()));
            }

            for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
                path.push(index.to_string());
                compare(expected, actual, path)?;
                path.pop();
            }

            Ok(())
        }
        _ if expected == actual => Ok(()),
        _ => Err(format!("{}: {actual} (expected {expected})", path.join("."))),
    }
}

fn compare_field(expected: &Map<String, Value>, actual: &Map<String, Value>, path: &mut [String]) -> Result<(), String> {
    for key in ["type", "key", "name", "statePath", "disabled", "inlineLabel", "columnSpan"] {
        if expected.get(key) != actual.get(key) {
            return Err(format!("{}.{key}: {:?} (expected {:?})", path.join("."), actual.get(key), expected.get(key)));
        }
    }

    Ok(())
}
