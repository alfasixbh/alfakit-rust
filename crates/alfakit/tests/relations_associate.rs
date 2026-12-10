//! Associate and Dissociate of a has-many relation manager against SQLite (or a server):
//! Associate offers the records of no parent yet (a `NULL` foreign key, as PHP's
//! `AssociateAction`), labelled by the manager's record title attribute, and sets the foreign
//! key; Dissociate clears it, and a `NOT NULL` foreign key gives a failure toast, not a 500.

use std::sync::Arc;

use alfakit::actions::{self, ActionContext, ActionItem, ActionOwner, RunEnv, RunOutcome, RunRequest, RunStatus};
use alfakit::notifications::Notifications;
use alfakit::prelude::*;
use laravel::Application;
use laravel::db::{self, Values};
use serde_json::{Map, Value, json};

#[path = "common/database.rs"]
mod database;

fn create() -> Application {
    database::create("associate")
}

/// The keys of the seeded rows (not 1, 2… on a server, whose sequences survive rollbacks).
struct Seeded {
    post: i64,
    mine: i64,
    theirs: i64,
    orphan: i64,
    note: i64,
}

async fn insert(table: &str, values: Values) -> i64 {
    db::table(table).insert_get_id(values, "id").await.unwrap()
}

async fn seed() -> Seeded {
    database::prepare().await;
    let mut tx = db::begin().await.unwrap();

    tx.schema()
        .create("posts", |table| {
            table.id();
            table.string("title");
            table.timestamps();
        })
        .await
        .unwrap();
    // Comments may have no post; notes always have one.
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.foreign_id("post_id").nullable();
            table.text("body");
            table.timestamps();
        })
        .await
        .unwrap();
    tx.schema()
        .create("notes", |table| {
            table.id();
            table.foreign_id("post_id");
            table.text("body");
            table.timestamps();
        })
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let post = insert("posts", Values::new().set("title", "Hello")).await;
    let other = insert("posts", Values::new().set("title", "Other")).await;
    let mine = insert("comments", Values::new().set("post_id", post).set("body", "Mine")).await;
    let theirs = insert("comments", Values::new().set("post_id", other).set("body", "Theirs")).await;
    let orphan = insert("comments", Values::new().set("body", "Orphan")).await;
    insert("comments", Values::new().set("body", "Another orphan")).await;
    let note = insert("notes", Values::new().set("post_id", post).set("body", "Pinned")).await;

    Seeded { post, mine, theirs, orphan, note }
}

fn posts() -> Arc<dyn DataSource> {
    Arc::new(TableSource::new("posts").has_many("comments", TableSource::new("comments"), "post_id").has_many("notes", TableSource::new("notes"), "post_id"))
}

fn scope() -> Scope {
    Scope::new("admin", PanelUser::default())
}

/// The owner of a manager's actions on a post's edit page.
async fn owner(manager: &RelationManager, post: i64) -> Arc<ActionOwner> {
    let source = posts();
    let parent = source.find(json!(post), Vec::new()).await.unwrap().unwrap();
    let related = source.related(manager.relationship(), &parent.key).unwrap();

    manager.owner(&source, &parent, related).await.unwrap()
}

async fn run(action: Action, owner: Arc<ActionOwner>, record: Option<Record>, data: Value, records: Vec<Record>) -> (laravel::Result<RunOutcome>, Vec<Value>) {
    let name = action.name().to_owned();
    let items = vec![ActionItem::from(action)];
    let chain = actions::find(&items, &name).unwrap();
    let context = ActionContext::new(scope()).with_owner(Some(owner)).with_record(record);
    let notifications = Notifications::new();
    let env = RunEnv { notifications: notifications.clone(), ..RunEnv::default() };
    let request = RunRequest { data: data.as_object().cloned().unwrap_or_default(), arguments: Map::new(), password: None, mounted_data: Vec::new(), records };
    let outcome = actions::execute(&chain, context, request, &env).await;

    (outcome, notifications.all())
}

async fn post_of(table: &str, key: i64) -> Option<i64> {
    record(table, key).await.get("post_id").and_then(Value::as_i64)
}

async fn record(table: &str, key: i64) -> Record {
    TableSource::new(table).find(json!(key), Vec::new()).await.unwrap().unwrap()
}

#[laravel::test(app = create)]
async fn associate_offers_the_records_of_no_parent_labelled_by_title() {
    let seeded = seed().await;
    let titled = owner(&RelationManager::make("comments").record_title_attribute("body"), seeded.post).await;
    let options = titled.relationship.as_ref().unwrap().options.clone();

    // Neither the post's own comment nor another post's: only those of no post, by title.
    assert_eq!(options.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(), ["Another orphan", "Orphan"]);
    assert!(options.iter().any(|(key, _)| key == &json!(seeded.orphan)));
    assert!(!options.iter().any(|(key, _)| key == &json!(seeded.mine) || key == &json!(seeded.theirs)));

    // Without a title attribute the key is the label; one that is not a column falls back to it.
    for manager in [RelationManager::make("comments"), RelationManager::make("comments").record_title_attribute("missing_column")] {
        let options = owner(&manager, seeded.post).await.relationship.as_ref().unwrap().options.clone();
        assert!(options.contains(&(json!(seeded.orphan), seeded.orphan.to_string())), "{options:?}");
    }
}

#[laravel::test(app = create)]
async fn associate_sets_the_foreign_key_of_an_offered_record_only() {
    let seeded = seed().await;
    let manager = RelationManager::make("comments").record_title_attribute("body");

    let (outcome, notifications) = run(AssociateAction::make(), owner(&manager, seeded.post).await, None, json!({ "recordId": seeded.orphan }), Vec::new()).await;
    assert_eq!(outcome.unwrap().status, RunStatus::Success);
    assert_eq!(post_of("comments", seeded.orphan).await, Some(seeded.post));
    assert!(json!(notifications).to_string().contains("success"), "{notifications:?}");

    // Another post's comment is not offered: refused, left where it is.
    let (outcome, _) = run(AssociateAction::make(), owner(&manager, seeded.post).await, None, json!({ "recordId": seeded.theirs }), Vec::new()).await;
    assert!(outcome.as_ref().is_err() || outcome.as_ref().is_ok_and(|outcome| outcome.status == RunStatus::Invalid), "{:?}", outcome.map(|outcome| (outcome.status, outcome.errors)));
    assert_ne!(post_of("comments", seeded.theirs).await, Some(seeded.post));
}

#[laravel::test(app = create)]
async fn dissociate_clears_a_nullable_foreign_key() {
    let seeded = seed().await;
    let manager = RelationManager::make("comments");
    let mine = record("comments", seeded.mine).await;

    let (outcome, notifications) = run(DissociateAction::make(), owner(&manager, seeded.post).await, Some(mine), json!({}), Vec::new()).await;

    assert_eq!(outcome.unwrap().status, RunStatus::Success);
    assert_eq!(post_of("comments", seeded.mine).await, None);
    assert!(json!(notifications).to_string().contains("success"), "{notifications:?}");
}

#[laravel::test(app = create)]
async fn dissociate_with_a_not_null_foreign_key_is_a_failure_toast() {
    let seeded = seed().await;
    let manager = RelationManager::make("notes");
    let note = record("notes", seeded.note).await;

    let (outcome, notifications) = run(DissociateAction::make(), owner(&manager, seeded.post).await, Some(note.clone()), json!({}), Vec::new()).await;
    let toast = json!(notifications).to_string();

    assert_eq!(outcome.unwrap().status, RunStatus::Success);
    assert!(toast.contains("danger") && toast.contains("The record could not be processed.") && !toast.contains("success"), "{toast}");
    assert_eq!(post_of("notes", seeded.note).await, Some(seeded.post));

    let (outcome, notifications) = run(DissociateBulkAction::make(), owner(&manager, seeded.post).await, None, json!({}), vec![note]).await;
    let toast = json!(notifications).to_string();

    assert_eq!(outcome.unwrap().status, RunStatus::Success);
    assert!(toast.contains("danger") && toast.contains("could not be processed") && !toast.contains("success"), "{toast}");
    assert_eq!(post_of("notes", seeded.note).await, Some(seeded.post));
}
