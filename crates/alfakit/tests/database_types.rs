//! A table source on real column types (dates, times, decimals, JSON, booleans), written and read
//! back the way the forms and tables use them, on SQLite or on the server in
//! `ALFAKIT_TEST_DATABASE_URL` (see `common/database.rs`).

use alfakit::prelude::*;
use alfakit::source::{Constraint, ListQuery};
use laravel::Application;
use serde_json::{Map, Value, json};

#[path = "common/database.rs"]
mod database;

fn create() -> Application {
    database::create("types")
}

async fn seed() {
    database::prepare().await;

    laravel::db::default_connection()
        .unwrap()
        .schema()
        .create("kinds", |table| {
            table.id();
            table.string("title");
            table.boolean("is_featured").default(false);
            table.integer("views").default(0);
            table.decimal("price", 8, 2).nullable();
            table.double("ratio").nullable();
            table.date("published_on").nullable();
            table.date_time("published_at").nullable();
            table.timestamp("seen_at").nullable();
            table.time("reminder").nullable();
            table.json("metadata").nullable();
            table.text("body").nullable();
            table.timestamps();
        })
        .await
        .unwrap();
}

fn source() -> TableSource {
    TableSource::new("kinds").cast("is_featured", Cast::Boolean).cast("metadata", Cast::Json).cast("published_on", Cast::Date)
}

fn attributes(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

fn list() -> ListQuery {
    ListQuery { per_page: 0, ..ListQuery::default() }
}

#[laravel::test(app = create)]
async fn typed_columns_save_and_read_back() {
    seed().await;
    let kinds = source();

    // What the form fields submit: a toggle's bool, numbers as text, picker strings, a key-value object.
    let key = kinds
        .create(attributes(json!({
            "title": "Typed",
            "is_featured": true,
            "views": "12",
            "price": "12.50",
            "ratio": 0.25,
            "published_on": "2026-01-05",
            "published_at": "2026-01-05 10:30:00",
            "seen_at": "2026-01-06 08:00:00",
            "reminder": "09:15:00",
            "metadata": { "color": "red", "size": "L" },
            "body": "<p>Hello</p>",
        })))
        .await
        .unwrap();

    let record = kinds.find(key.clone(), Vec::new()).await.unwrap().unwrap();
    let get = |name: &str| record.get(name).cloned().unwrap_or(Value::Null);

    assert_eq!(get("title"), json!("Typed"));
    assert_eq!(get("is_featured"), json!(true));
    assert_eq!(get("views"), json!(12));
    let number = |value: Value| value.as_f64().or_else(|| value.as_str().and_then(|text| text.parse().ok()));
    assert_eq!(number(get("price")), Some(12.5), "price {:?}", get("price"));
    assert_eq!(get("ratio"), json!(0.25));
    assert_eq!(get("published_on"), json!("2026-01-05"));
    assert_eq!(get("published_at"), json!("2026-01-05 10:30:00"));
    assert_eq!(get("seen_at"), json!("2026-01-06 08:00:00"));
    assert_eq!(get("reminder"), json!("09:15:00"));
    assert_eq!(get("metadata"), json!({ "color": "red", "size": "L" }));
    assert_eq!(get("body"), json!("<p>Hello</p>"));
    assert!(get("created_at").as_str().is_some_and(|created| created.len() >= 19), "created_at {:?}", get("created_at"));

    // An edit that clears the nullable columns and turns the toggle off.
    kinds
        .update(
            key.clone(),
            attributes(json!({
                "is_featured": false,
                "price": null,
                "ratio": null,
                "published_on": null,
                "published_at": null,
                "seen_at": null,
                "reminder": null,
                "metadata": null,
            })),
        )
        .await
        .unwrap();

    let record = kinds.find(key.clone(), Vec::new()).await.unwrap().unwrap();

    for column in ["price", "ratio", "published_on", "published_at", "seen_at", "reminder", "metadata"] {
        assert_eq!(record.get(column), Some(&Value::Null), "{column}");
    }

    assert_eq!(record.get("is_featured"), Some(&json!(false)));

    // A second row, then filters, search and sorting on the typed columns.
    kinds.create(attributes(json!({ "title": "Other", "is_featured": true, "views": 3, "price": "7.25", "published_on": "2026-02-01", "metadata": { "color": "blue" } }))).await.unwrap();

    let titles = |page: &alfakit::source::Paginated| page.records.iter().map(|record| record.text("title").unwrap_or_default()).collect::<Vec<_>>();

    let featured = kinds.list(ListQuery { constraints: vec![Constraint::Equals("is_featured".into(), json!(true))], ..list() }).await.unwrap();
    assert_eq!(titles(&featured), ["Other"]);

    let unfeatured = kinds.list(ListQuery { constraints: vec![Constraint::Equals("is_featured".into(), json!(false))], ..list() }).await.unwrap();
    assert_eq!(titles(&unfeatured), ["Typed"]);

    let searched = kinds.list(ListQuery { constraints: vec![Constraint::Search(vec!["title".into()], "typ".into())], ..list() }).await.unwrap();
    assert_eq!(titles(&searched), ["Typed"], "search ignores case");

    let by_price = kinds.list(ListQuery { sort: Some(("price".into(), true)), constraints: vec![Constraint::NotNull("price".into())], ..list() }).await.unwrap();
    assert_eq!(titles(&by_price), ["Other"]);

    let by_views = kinds.list(ListQuery { sort: Some(("views".into(), true)), ..list() }).await.unwrap();
    assert_eq!(titles(&by_views), ["Typed", "Other"]);

    let since = kinds.list(ListQuery { constraints: vec![Constraint::Compare("published_on".into(), alfakit::source::Operator::GreaterThanOrEquals, json!("2026-01-15"))], ..list() }).await.unwrap();
    assert_eq!(titles(&since), ["Other"]);

    // The summaries' aggregate on a decimal column.
    let sum = kinds.aggregate(list(), alfakit::source::Aggregate::Sum, "views".into(), None).await.unwrap();
    assert_eq!(sum.first().map(|(_, value)| value.as_f64().or_else(|| value.as_str().and_then(|text| text.parse().ok()))), Some(Some(15.0)), "sum {sum:?}");
}
