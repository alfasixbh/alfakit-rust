//! What the table tests share: an application on a fresh SQLite file, the PHP fixtures' seed
//! data, the posts source, and comparisons against the golden JSON in `fixtures/tables`.

use alfakit::prelude::*;
use alfakit::tables::{
    TableState,
    support::{is_list, parse_query},
};
use laravel::Application;
use laravel::db::{self, Values};
use serde_json::{Map, Value, json};

/// A fresh database per application (SQLite, or a scratch database on
/// `ALFAKIT_TEST_DATABASE_URL`).
pub fn create() -> Application {
    super::database::create("tables")
}

const NOW: &str = "2026-01-15 12:00:00";

/// The seed every PHP fixture case sees (README of `fixtures/tables`).
pub async fn seed() {
    super::database::prepare().await;
    let mut tx = db::begin().await.unwrap();
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email");
            table.string("password");
            table.timestamps();
        })
        .await
        .unwrap();
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.string("name");
            table.string("slug");
            table.timestamps();
        })
        .await
        .unwrap();
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.string("title");
            table.string("slug").nullable();
            table.integer("author_id").nullable();
            table.integer("category_id").nullable();
            table.boolean("is_published").default(false);
            table.integer("rating").nullable();
            table.string("status").nullable();
            table.string("published_at").nullable();
            table.text("content").nullable();
            table.text("meta").nullable();
            table.text("tags_list").nullable();
            table.text("images").nullable();
            table.timestamps();
            table.string("deleted_at").nullable();
        })
        .await
        .unwrap();
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.integer("post_id");
            table.string("author_name");
            table.text("body");
            table.integer("sort").nullable();
            table.timestamps();
        })
        .await
        .unwrap();
    tx.commit().await.unwrap();

    for (name, email) in [("Ada", "ada@example.com"), ("Bob", "bob@example.com")] {
        db::table("users").insert(Values::new().set("name", name).set("email", email).set("password", "x").set("created_at", NOW).set("updated_at", NOW)).await.unwrap();
    }

    for (name, slug) in [("News", "news"), ("Art", "art")] {
        db::table("categories").insert(Values::new().set("name", name).set("slug", slug).set("created_at", NOW).set("updated_at", NOW)).await.unwrap();
    }

    let rows: [(&str, Option<i64>, Option<i64>, bool, Option<i64>, &str, Option<&str>, Option<&str>, Option<&str>, Option<&str>, Option<&str>); 6] = [
        (
            "Alpha",
            Some(1),
            Some(1),
            true,
            Some(5),
            "published",
            Some("2026-01-05 10:00:00"),
            Some("First **post**"),
            Some(r#"{"color":"red","priority":2}"#),
            Some(r#"["php","laravel"]"#),
            Some(r#"["posts/a.jpg","https://cdn.example.com/b.png"]"#),
        ),
        ("Beta", Some(2), Some(2), false, Some(3), "draft", None, None, None, Some(r#"["rust"]"#), None),
        ("Gamma", Some(1), Some(2), true, Some(1), "draft", Some("2026-02-01 09:00:00"), Some("Third"), Some(r#"{"color":"blue"}"#), Some("[]"), Some("[]")),
        ("Delta", None, None, false, None, "archived", None, None, None, None, None),
        ("Epsilon 50%_off", Some(2), Some(1), true, Some(4), "published", Some("2026-01-10 08:30:00"), None, None, None, None),
        ("Zeta (trashed)", Some(1), Some(2), false, Some(2), "draft", None, None, None, None, None),
    ];

    for (title, author, category, published, rating, status, published_at, content, meta, tags, images) in rows {
        let slug = title.split(' ').next().unwrap().to_lowercase();
        let deleted_at = (title == "Zeta (trashed)").then_some(NOW);

        db::table("posts")
            .insert(
                Values::new()
                    .set("title", title)
                    .set("slug", slug)
                    .set("author_id", author)
                    .set("category_id", category)
                    .set("is_published", published)
                    .set("rating", rating)
                    .set("status", status)
                    .set("published_at", published_at)
                    .set("content", content)
                    .set("meta", meta)
                    .set("tags_list", tags)
                    .set("images", images)
                    .set("created_at", NOW)
                    .set("updated_at", NOW)
                    .set("deleted_at", deleted_at),
            )
            .await
            .unwrap();
    }

    for (post, author, body, sort) in [(1_i64, "Carol", "Nice", 1_i64), (1, "Dan", "Great", 2), (1, "Eve", "Meh", 3), (2, "Finn", "Ok", 1)] {
        db::table("comments").insert(Values::new().set("post_id", post).set("author_name", author).set("body", body).set("sort", sort).set("created_at", NOW).set("updated_at", NOW)).await.unwrap();
    }
}

/// The `posts` table as the PHP `Post` model reads it (soft deletes, casts, relationships).
pub fn posts() -> TableSource {
    TableSource::new("posts")
        .soft_deletes()
        .belongs_to("author", "users", "author_id", "name")
        .belongs_to("category", "categories", "category_id", "name")
        .cast("is_published", Cast::Boolean)
        .cast("meta", Cast::Json)
        .cast("tags_list", Cast::Json)
        .cast("images", Cast::Json)
}

pub fn comments() -> TableSource {
    TableSource::new("comments").belongs_to("post", "posts", "post_id", "title")
}

pub fn scope() -> Scope {
    Scope::new("admin", PanelUser { key: json!(1), name: "Ada".into(), email: "ada@example.com".into(), avatar: None })
}

/// A table of posts as a fixture's wrapper builds it.
pub fn wrap(table: Table) -> Table {
    table.model_label("post")
}

/// Renders a table for a query string, over posts.
pub async fn render(table: Table, query: &str) -> Value {
    render_on(table, query, &posts()).await
}

pub async fn render_on(table: Table, query: &str, source: &TableSource) -> Value {
    let state = TableState::from_query_string(query, table.identifier());

    // Boxed: a test renders many tables, and their futures would fill its stack.
    Box::pin(async move { table.render(&scope(), &state, source).await.unwrap() }).await
}

/// The cases that order by a column some seeded posts leave empty, and those posts' keys.
/// PostgreSQL sorts NULL last going up and first going down; SQLite and MySQL, where the PHP
/// fixtures come from, do the opposite, and the PHP package (like Laravel) leaves each
/// database's order alone.
const POSTGRES_NULL_KEYS: &[(&str, &[i64])] = &[
    ("Table / sort: requested column", &[4]),                             // rating
    ("Table / sort: relationship column (correlated sub-select)", &[4]),  // author.name
    ("Table / sort: defaultSort on a column that is not shown", &[2, 4]), // published_at
    ("Table / groups: defaultGroup(Group) adds it to the groups", &[4]),  // rating
    ("Table / groups: by relationship", &[4]),                            // author.name
];

/// The case's expected JSON, with its NULL rows and "No value" group moved to the other end
/// of their lists when the tests run on PostgreSQL. SQLite keeps the strict PHP order.
pub fn nulls_on_postgres(context: &str, expected: &Value) -> Value {
    let on_postgres = super::database::server_url().is_some_and(|url| url.starts_with("postgres"));
    let Some((_, keys)) = POSTGRES_NULL_KEYS.iter().find(|(name, _)| *name == context).filter(|_| on_postgres) else {
        return expected.clone();
    };
    let mut moved = expected.clone();
    let flip = |list: &mut Vec<Value>, empty: &dyn Fn(&Value) -> bool| {
        let starts_empty = list.first().is_some_and(empty);
        let (nulls, rows): (Vec<Value>, Vec<Value>) = list.drain(..).partition(|item| empty(item));
        *list = if nulls.is_empty() || rows.is_empty() {
            nulls.into_iter().chain(rows).collect()
        } else if starts_empty {
            rows.into_iter().chain(nulls).collect()
        } else {
            nulls.into_iter().chain(rows).collect()
        };
    };
    if let Some(records) = moved.get_mut("records").and_then(Value::as_array_mut) {
        flip(records, &|record| record["key"].as_i64().or_else(|| record["key"].as_str().and_then(|key| key.parse().ok())).is_some_and(|key| keys.contains(&key)));
    }
    if let Some(groups) = moved.get_mut("recordGroups").and_then(Value::as_array_mut) {
        flip(groups, &|group| matches!(&group["key"], Value::Null) || group["key"] == json!(""));
    }
    moved
}

/// A fixture case by file and name.
pub fn case(file: &str, name: &str) -> Value {
    let path = format!("{}/tests/fixtures/tables/{file}.json", env!("CARGO_MANIFEST_DIR"));
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

    fixture["cases"].as_array().unwrap().iter().find(|case| case["name"] == name).cloned().unwrap_or_else(|| panic!("no case [{name}] in {file}.json"))
}

/// The case's query string.
pub fn state_of(case: &Value) -> String {
    case.get("state").and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// PHP writes an empty array (`[]`) for an empty object and lists for `0..n` keys: compare
/// both sides in that form.
pub fn normalise(value: Value) -> Value {
    match value {
        Value::Object(map) if map.is_empty() => Value::Array(Vec::new()),
        Value::Object(map) if is_list(&map) => Value::Array(map.into_iter().map(|(_, item)| normalise(item)).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(key, item)| (key, normalise(item))).collect()),
        Value::Array(items) => Value::Array(items.into_iter().map(normalise).collect()),
        Value::Number(number) if number.as_f64().is_some_and(|float| float.fract() == 0.0 && !number.is_i64() && !number.is_u64()) => json!(number.as_f64().unwrap() as i64),
        other => other,
    }
}

/// Asserts the JSON equals the fixture's (after [`normalise`]), naming the first difference.
pub fn assert_json(actual: &Value, expected: &Value, context: &str) {
    let (actual, expected) = (normalise(actual.clone()), normalise(expected.clone()));

    if actual != expected {
        panic!("{context}: {}\n  actual:   {}\n  expected: {}", first_difference(&actual, &expected, ""), actual, expected);
    }
}

fn first_difference(actual: &Value, expected: &Value, path: &str) -> String {
    match (actual, expected) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys()) {
                match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) if x != y => return first_difference(x, y, &format!("{path}.{key}")),
                    (Some(x), None) => return format!("{path}.{key} is extra: {x}"),
                    (None, Some(y)) => return format!("{path}.{key} is missing (expected {y})"),
                    _ => {}
                }
            }
            format!("{path}: objects differ")
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (x, y)) in a.iter().zip(b).enumerate() {
                if x != y {
                    return first_difference(x, y, &format!("{path}[{index}]"));
                }
            }
            format!("{path}: arrays differ")
        }
        _ => format!("{path}: {actual} != {expected}"),
    }
}

/// Only some top-level keys of a table (a case's `pick`).
pub fn pick(table: &Value, keys: &[&str]) -> Value {
    Value::Object(keys.iter().map(|key| ((*key).to_owned(), table.get(*key).cloned().unwrap_or(Value::Null))).collect::<Map<String, Value>>())
}

/// A column case's view: the column's schema and each record's cell.
pub fn column_view(table: &Value, name: &str) -> Value {
    let cells: Vec<Value> =
        table["records"].as_array().cloned().unwrap_or_default().iter().map(|record| json!({ "key": record["key"], "cell": record["cells"].get(name).cloned().unwrap_or(Value::Null) })).collect();

    json!({ "column": table["columns"][0], "cells": cells })
}

/// A filter case's view: the filter, its state and indicators, and the records it keeps.
pub fn filter_view(table: &Value) -> Value {
    json!({
        "filter": table["filters"][0],
        "filterState": table.get("filterState").cloned().unwrap_or(Value::Null),
        "filterIndicators": table.get("filterIndicators").cloned().unwrap_or(Value::Null),
        "recordKeys": table["records"].as_array().cloned().unwrap_or_default().iter().map(|record| record["key"].clone()).collect::<Vec<_>>(),
    })
}

/// The JSON a fixture picked, with the keys the fixture lists.
pub fn expected_keys(case: &Value) -> Vec<String> {
    case["json"].as_object().map(|object| object.keys().cloned().collect()).unwrap_or_default()
}

/// Parses a query string as the renderer writes it.
pub fn query(query: &str) -> Map<String, Value> {
    parse_query(query)
}
