//! Has-many and belongs-to-many sources against SQLite: every read and write stays inside the
//! parent's records.

use std::sync::Arc;

use alfakit::prelude::*;
use alfakit::source::ListQuery;
use laravel::Application;
use laravel::config::database::{ConnectionConfig, Database};
use laravel::db::{self, Values, col};
use serde_json::{Map, Value, json};

/// A fresh SQLite file per test.
fn create() -> Application {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("alfakit-relations-{}-{number}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);

    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DB_CONNECTION", "sqlite")])
        .with_config(move |config, _| {
            let mut database = config.get_mut::<Database>().cloned().unwrap_or_default();

            database.add_connection("sqlite", ConnectionConfig::new(format!("sqlite://{}?mode=rwc", path.display())));
            config.set(database);
        })
        .create()
}

async fn seed() {
    let mut tx = db::begin().await.unwrap();

    tx.schema()
        .create("posts", |table| {
            table.id();
            table.string("title");
            table.timestamps();
        })
        .await
        .unwrap();
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.foreign_id("post_id");
            table.text("body");
            table.timestamps();
        })
        .await
        .unwrap();
    tx.schema()
        .create("tags", |table| {
            table.id();
            table.string("name");
            table.timestamps();
        })
        .await
        .unwrap();
    tx.schema()
        .create("post_tag", |table| {
            table.foreign_id("post_id");
            table.foreign_id("tag_id");
            table.string("note").nullable();
        })
        .await
        .unwrap();
    tx.commit().await.unwrap();

    for title in ["Hello", "Other"] {
        db::table("posts").insert(Values::new().set("title", title)).await.unwrap();
    }

    for (post, body) in [(1_i64, "Nice post"), (1, "Thanks"), (2, "Elsewhere")] {
        db::table("comments").insert(Values::new().set("post_id", post).set("body", body)).await.unwrap();
    }

    for name in ["php", "rust", "go"] {
        db::table("tags").insert(Values::new().set("name", name)).await.unwrap();
    }

    db::table("post_tag").insert(Values::new().set("post_id", 1_i64).set("tag_id", 1_i64).set("note", "main")).await.unwrap();
    db::table("post_tag").insert(Values::new().set("post_id", 2_i64).set("tag_id", 2_i64)).await.unwrap();
}

fn posts() -> TableSource {
    TableSource::new("posts").has_many("comments", TableSource::new("comments"), "post_id").belongs_to_many("tags", TableSource::new("tags"), "post_tag", "post_id", "tag_id", "name", &["note"])
}

fn related(relation: &str, parent: i64) -> Arc<dyn DataSource> {
    posts().related(relation, &json!(parent)).unwrap()
}

fn list() -> ListQuery {
    ListQuery { page: 1, per_page: 10, ..ListQuery::default() }
}

fn texts(page: &alfakit::source::Paginated, column: &str) -> Vec<String> {
    page.records.iter().filter_map(|record| record.text(column)).collect()
}

fn attributes(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

#[laravel::test(app = create)]
async fn has_many_lists_finds_and_writes_only_the_parents_records() {
    seed().await;
    let comments = related("comments", 1);

    let page = comments.list(list()).await.unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(texts(&page, "body"), ["Thanks", "Nice post"]);

    // Comment 3 belongs to post 2.
    assert!(comments.find(json!(3), Vec::new()).await.unwrap().is_none());
    assert!(comments.update(json!(3), attributes(json!({ "body": "hijacked" }))).await.is_err());
    assert!(comments.delete(json!(3)).await.is_err());
    assert_eq!(db::table("comments").filter(col("body").eq("Elsewhere")).count().await.unwrap(), 1);

    // Created under the parent, whatever the data says.
    let key = comments.create(attributes(json!({ "body": "New", "post_id": 2 }))).await.unwrap();
    let created = comments.find(key.clone(), Vec::new()).await.unwrap().unwrap();
    assert_eq!(created.get("post_id"), Some(&json!(1)));

    // The foreign key is not moved by an update.
    comments.update(key.clone(), attributes(json!({ "body": "Edited", "post_id": 2 }))).await.unwrap();
    let edited = comments.find(key.clone(), Vec::new()).await.unwrap().unwrap();
    assert_eq!((edited.text("body").unwrap(), edited.get("post_id").cloned()), ("Edited".to_owned(), Some(json!(1))));

    comments.delete(key.clone()).await.unwrap();
    assert!(comments.find(key, Vec::new()).await.unwrap().is_none());
}

#[laravel::test(app = create)]
async fn has_many_search_and_sort_stay_scoped() {
    seed().await;
    let comments = related("comments", 1);
    let mut query = list();

    query.constraints.push(alfakit::source::Constraint::Search(vec!["body".into()], "e".into()));
    query.sort = Some(("body".into(), false));

    let page = comments.list(query).await.unwrap();
    assert_eq!(texts(&page, "body"), ["Nice post"]);
}

#[laravel::test(app = create)]
async fn belongs_to_many_lists_with_pivot_and_attaches_and_detaches() {
    seed().await;
    let tags = related("tags", 1);

    let page = tags.list(list()).await.unwrap();
    assert_eq!(texts(&page, "name"), ["php"]);
    assert_eq!(page.records[0].get("note"), Some(&json!("main")));

    // Only records not attached yet are offered.
    let offered: Vec<String> = tags.attachable(None, 10).await.unwrap().into_iter().map(|(_, label)| label).collect();
    assert_eq!(offered, ["go", "rust"]);

    tags.attach(json!(3), attributes(json!({ "note": "new" }))).await.unwrap();
    let page = tags.list(list()).await.unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(tags.find(json!(3), Vec::new()).await.unwrap().unwrap().get("note"), Some(&json!("new")));

    // Attaching twice keeps one link; an unknown record is not found.
    tags.attach(json!(3), Map::new()).await.unwrap();
    assert_eq!(db::table("post_tag").filter(col("tag_id").eq(3_i64)).count().await.unwrap(), 1);
    assert!(tags.attach(json!(99), Map::new()).await.is_err());

    // Tag 2 is attached to post 2 only.
    assert!(tags.find(json!(2), Vec::new()).await.unwrap().is_none());

    tags.detach(json!(3)).await.unwrap();
    assert_eq!(tags.list(list()).await.unwrap().total, 1);
    // Detaching leaves the tag; post 2's link is untouched.
    assert_eq!(db::table("tags").count().await.unwrap(), 3);
    assert_eq!(db::table("post_tag").filter(col("post_id").eq(2_i64)).count().await.unwrap(), 1);
}

#[laravel::test(app = create)]
async fn belongs_to_many_creates_and_links() {
    seed().await;
    let tags = related("tags", 2);

    let key = tags.create(attributes(json!({ "name": "laravel", "note": "fresh" }))).await.unwrap();
    let created = tags.find(key, Vec::new()).await.unwrap().unwrap();

    assert_eq!(created.text("name").as_deref(), Some("laravel"));
    assert_eq!(created.get("note"), Some(&json!("fresh")));
    assert_eq!(tags.list(list()).await.unwrap().total, 2);
}

#[test]
fn undeclared_relations_are_none() {
    assert!(posts().related("authors", &json!(1)).is_none());
}

fn fixture_manager(component: &str) -> Value {
    let path = format!("{}/tests/fixtures/pages/RelationManager.json", env!("CARGO_MANIFEST_DIR"));
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

    fixture["cases"][1]["response"]["body"]["props"]["alfakitLazy"][component].clone()
}

fn comments_manager() -> RelationManager {
    // The PHP fixture's manager has this form, so Create opens a modal.
    RelationManager::make("comments").model_labels("comment", "comments").form(|_| Form::new().schema(schema![TextInput::make("author_name").required(), Textarea::make("body").required()])).table(
        |_| {
            Table::new()
                .columns(columns![TextColumn::make("body").searchable()])
                .header_actions(vec![alfakit::relations::create_action("comment")])
                .record_actions(vec![alfakit::relations::edit_action(), alfakit::relations::delete_action()])
        },
    )
}

#[laravel::test(app = create)]
async fn relation_manager_schema_follows_php() {
    seed().await;
    let manager = comments_manager();
    let scope = Scope::new("admin", PanelUser::default());
    let schema = manager.schema(&scope, related("comments", 1), &std::collections::HashMap::new()).await.unwrap();
    // PHP names managers by class: `relationManager:FxPages\CommentsRelationManager`.
    let expected = fixture_manager("relationManager:FxPages\\CommentsRelationManager");

    assert_eq!(schema["type"], expected["type"]);
    assert_eq!(schema["component"], "relationManager:comments");
    assert_eq!(schema["title"], expected["title"]);
    assert_eq!(schema["table"]["identifier"], expected["table"]["identifier"]);
    assert_eq!(schema["table"]["heading"], expected["table"]["heading"]);
    assert_eq!(schema["table"]["headerActions"], expected["table"]["headerActions"]);
    assert_eq!(schema["table"]["columns"], expected["table"]["columns"]);
    assert!(schema["table"].get("key").is_none());

    let rows = schema["table"]["records"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for (row, expected) in rows.iter().zip(expected["table"]["records"].as_array().unwrap()) {
        assert_eq!(row["cells"], expected["cells"]);
        assert_eq!(row["actions"], expected["actions"]);
    }

    assert_eq!(manager.lazy_schema(), json!({ "type": "RelationManager", "key": "relationManager:comments", "component": "relationManager:comments", "title": "Comments", "lazy": true }));
}

#[laravel::test(app = create)]
async fn relation_manager_table_reads_its_prefixed_query() {
    seed().await;
    let scope = Scope::new("admin", PanelUser::default());
    let query = [("comments-relation-manager_search".to_owned(), "Nice".to_owned()), ("search".to_owned(), "Thanks".to_owned())].into_iter().collect();
    let schema = comments_manager().schema(&scope, related("comments", 1), &query).await.unwrap();
    let rows: Vec<&Value> = schema["table"]["records"].as_array().unwrap().iter().map(|row| &row["cells"]["body"]["state"]).collect();

    assert_eq!(rows, [&json!("Nice post")]);
}

#[laravel::test(app = create)]
async fn many_relationship_columns_load_search_and_filter() {
    seed().await;
    let source = posts();

    // `tags.name` and `comments.body` columns load the lists of related rows.
    let page = source.list(ListQuery { with: vec!["tags".into(), "comments".into()], sort: Some(("tags.name".into(), false)), ..list() }).await.unwrap();
    let hello = page.records.iter().find(|record| record.text("title").as_deref() == Some("Hello")).unwrap();
    assert_eq!(alfakit::tables::record_state(hello, "tags.name"), json!(["php"]));
    assert_eq!(alfakit::tables::record_state(hello, "comments.body"), json!(["Nice post", "Thanks"]));

    // Searching a has-many or belongs-to-many column is `whereHas`.
    let found = source.list(ListQuery { constraints: vec![Constraint::Search(vec!["tags.name".into()], "rus".into())], ..list() }).await.unwrap();
    assert_eq!(texts(&found, "title"), ["Other"]);

    let found = source.list(ListQuery { constraints: vec![Constraint::Search(vec!["comments.body".into()], "thank".into())], ..list() }).await.unwrap();
    assert_eq!(texts(&found, "title"), ["Hello"]);

    let found = source.list(ListQuery { constraints: vec![Constraint::Has("tags".into(), vec![Constraint::Equals("name".into(), json!("php"))])], ..list() }).await.unwrap();
    assert_eq!(texts(&found, "title"), ["Hello"]);

    let found = source.list(ListQuery { constraints: vec![Constraint::Equals("comments.body".into(), json!("Elsewhere"))], ..list() }).await.unwrap();
    assert_eq!(texts(&found, "title"), ["Other"]);
}

/// `%`, `_` and `\` typed into a search are text, not wildcards, in every search the panel
/// runs: the table search (columns and relationship paths), a related list's search, the
/// relationship options of a select and the attach select.
#[laravel::test(app = create)]
async fn like_wildcards_in_searches_match_only_themselves() {
    seed().await;

    for title in ["100% done", "100 done", "a_b", "axb", "back\\slash", "backslash"] {
        db::table("posts").insert(Values::new().set("title", title)).await.unwrap();
    }

    for name in ["c_d", "cxd", "50%", "50"] {
        db::table("tags").insert(Values::new().set("name", name)).await.unwrap();
    }

    for (post, body) in [(1_i64, "x_y"), (1, "xzy")] {
        db::table("comments").insert(Values::new().set("post_id", post).set("body", body)).await.unwrap();
    }

    let source = posts();
    let search = |columns: &[&str], term: &str| ListQuery { constraints: vec![Constraint::Search(columns.iter().map(|column| (*column).to_owned()).collect(), term.to_owned())], ..list() };

    for (term, expected) in [("%", vec!["100% done"]), ("0% d", vec!["100% done"]), ("_", vec!["a_b"]), ("a_b", vec!["a_b"]), ("\\", vec!["back\\slash"]), ("k\\s", vec!["back\\slash"])] {
        let found = source.list(search(&["title"], term)).await.unwrap();
        assert_eq!(texts(&found, "title"), expected, "title search {term:?}");
    }

    // Through a relationship path (`whereHas`).
    let found = source.list(search(&["tags.name"], "_")).await.unwrap();
    assert_eq!(texts(&found, "title"), Vec::<String>::new());
    let found = source.list(search(&["comments.body"], "x_")).await.unwrap();
    assert_eq!(texts(&found, "title"), ["Hello"]);

    // A related list.
    let page = related("comments", 1).list(search(&["body"], "_")).await.unwrap();
    assert_eq!(texts(&page, "body"), ["x_y"]);

    // The attach select of a belongs-to-many relationship.
    let offered: Vec<String> = related("tags", 1).attachable(Some("_".into()), 10).await.unwrap().into_iter().map(|(_, label)| label).collect();
    assert_eq!(offered, ["c_d"]);
    let offered: Vec<String> = related("tags", 1).attachable(Some("%".into()), 10).await.unwrap().into_iter().map(|(_, label)| label).collect();
    assert_eq!(offered, ["50%"]);

    // A belongs-to select's searchable options.
    let comments = TableSource::new("comments").belongs_to("post", "posts", "post_id", "title");
    let options: Vec<String> = comments.options("post", Some("_".into()), 10).await.unwrap().into_iter().map(|(_, label)| label).collect();
    assert_eq!(options, ["a_b"]);
    let options: Vec<String> = comments.options("post", Some("\\".into()), 10).await.unwrap().into_iter().map(|(_, label)| label).collect();
    assert_eq!(options, ["back\\slash"]);
    let found = comments.list(search(&["post.title"], "%")).await.unwrap();
    assert_eq!(found.total, 0);
}
