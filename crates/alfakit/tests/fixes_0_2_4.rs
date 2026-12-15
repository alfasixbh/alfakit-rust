//! The fixes of 0.2.4, from the beta test: a form's `columns(2)`, a refused user's editable
//! cells and Reorder button, write errors the database refuses (a replica missing a `NOT NULL`
//! column, a duplicate unique value) as a toast instead of a 500, and `unique()` on fields.

mod common;

use std::sync::Arc;

use alfakit::actions::{self, ActionContext, ActionItem, ActionOwner, RunEnv, RunOutcome, RunRequest, RunStatus};
use alfakit::notifications::Notifications;
use alfakit::prelude::*;
use alfakit::tables::TableState;
use common::tables::{create, posts, seed};
use laravel::db::{self, Values};
use serde_json::{Map, Value, json};

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn scope() -> Scope {
    common::tables::scope()
}

// ---------------------------------------------------------------- 1. Form::columns(2)

#[test]
fn a_forms_column_count_applies_from_lg() {
    let form = Form::new().columns(2).schema(schema![TextInput::make("title")]);
    let scope = scope().with_operation(Operation::Create);

    assert_eq!(form.block(&scope, "create", Map::new(), Vec::new())["columns"], json!({ "default": 1, "lg": 2 }));
    assert_eq!(form.payload(&scope)["columns"], json!({ "default": 1, "lg": 2 }));

    // A map is kept, and no columns is one column, two from lg.
    let mapped = Form::new().columns(json!({ "default": 1, "md": 3 }));
    assert_eq!(mapped.block(&scope, "create", Map::new(), Vec::new())["columns"], json!({ "default": 1, "md": 3 }));
    assert_eq!(Form::new().payload(&scope)["columns"], json!({ "default": 1, "lg": 2 }));
}

#[laravel::test(app = create)]
async fn a_modal_forms_column_count_applies_from_lg() {
    let action = Action::make("edit_title").form_using(|_context| Form::new().columns(2).schema(schema![TextInput::make("title")]));
    let context = ActionContext::new(scope());
    let modal = actions::modal_schema(&[action], &context, None, &Default::default()).await.unwrap().into_json();

    assert_eq!(modal["form"]["columns"], json!({ "default": 1, "lg": 2 }), "{modal}");
}

// ---------------------------------------------------------------- 6. editable cells, reorder

/// The owner of a table whose user may do anything but update.
fn read_only_owner() -> Arc<ActionOwner> {
    let mut owner = ActionOwner::new("post", "posts", Arc::new(posts()));
    owner.can = Some(Arc::new(|ability: Ability, _scope: Scope| -> alfakit::source::BoxFuture<'static, bool> { Box::pin(async move { ability != Ability::Update }) }));

    Arc::new(owner)
}

fn editable_table() -> Table {
    Table::new().model_label("post").columns(columns![TextColumn::make("title"), ToggleColumn::make("is_published")]).reorderable("rating", "asc")
}

async fn render(table: Table) -> Value {
    let state = TableState::from_query_string("", table.identifier());

    Box::pin(async move { table.render(&scope(), &state, &posts()).await.unwrap() }).await
}

fn toggle_cells(table: &Value) -> Vec<Value> {
    table["records"].as_array().unwrap().iter().map(|row| row["cells"]["is_published"].clone()).collect()
}

#[laravel::test(app = create)]
async fn a_user_refused_update_gets_disabled_cells_and_no_reorder_button() {
    seed().await;

    let open = render(editable_table()).await;
    assert_eq!(open["reorderable"], json!(true));
    assert!(toggle_cells(&open).iter().all(|cell| cell.get("disabled").is_none()), "{:?}", toggle_cells(&open));

    let refused = render(editable_table().with_action_owner(Some(read_only_owner()))).await;
    let cells = toggle_cells(&refused);
    assert!(!cells.is_empty() && cells.iter().all(|cell| cell["disabled"] == json!(true)), "{cells:?}");
    // The column itself stays an editable column; its cells are disabled, as PHP's
    // `isDisabledForRecord()`.
    assert!(refused["records"][0]["cells"]["title"].get("disabled").is_none());
    assert!(refused.get("reorderable").is_none_or(Value::is_null), "{:?}", refused.get("reorderable"));
    assert!(refused.get("reordering").is_none_or(Value::is_null));
}

#[laravel::test(app = create)]
async fn cells_follow_each_records_update_policy() {
    seed().await;

    // Update is refused for published posts only.
    let mut owner = ActionOwner::new("post", "posts", Arc::new(posts()));
    owner.can = Some(Arc::new(|ability: Ability, scope: Scope| -> alfakit::source::BoxFuture<'static, bool> {
        let published = scope.record.as_ref().and_then(|record| record.get("status")).is_some_and(|status| status == "published");
        Box::pin(async move { !(ability == Ability::Update && published) })
    }));
    let table = render(editable_table().columns(columns![TextColumn::make("status"), ToggleColumn::make("is_published")]).with_action_owner(Some(Arc::new(owner)))).await;

    for row in table["records"].as_array().unwrap() {
        let published = row["cells"]["status"]["state"] == json!("published");
        assert_eq!(row["cells"]["is_published"].get("disabled") == Some(&json!(true)), published, "{row}");
    }

    // The table-level Update (no record) is allowed: the Reorder button stays.
    assert_eq!(table["reorderable"], json!(true));
}

// ---------------------------------------------------------------- 7. refused writes

async fn run(action: Action, record: Option<Record>, data: Value) -> (laravel::Result<RunOutcome>, Vec<Value>) {
    let name = action.name().to_owned();
    let items = vec![ActionItem::from(action)];
    let chain = actions::find(&items, &name).unwrap();
    let owner = Arc::new(ActionOwner::new("post", "posts", Arc::new(posts())));
    let context = ActionContext::new(scope()).with_owner(Some(owner)).with_record(record);
    let notifications = Notifications::new();
    let env = RunEnv { notifications: notifications.clone(), ..RunEnv::default() };
    let request = RunRequest { data: data.as_object().cloned().unwrap_or_default(), arguments: Map::new(), password: None, mounted_data: Vec::new(), records: Vec::new() };
    let outcome = actions::execute(&chain, context, request, &env).await;

    (outcome, notifications.all())
}

async fn count(table: &str) -> i64 {
    db::table(table).count().await.unwrap() as i64
}

#[laravel::test(app = create)]
async fn a_replica_without_a_not_null_column_is_a_failure_toast() {
    seed().await;
    let post = posts().find(json!(1), Vec::new()).await.unwrap().unwrap();
    let before = count("posts").await;

    // `title` is NOT NULL: a copy without it is refused by the database.
    let (outcome, notifications) = run(ReplicateAction::excluding(["title"]), Some(post.clone()), json!({})).await;
    let toast = json!(notifications).to_string();

    assert_eq!(outcome.unwrap().status, RunStatus::Halted);
    assert!(toast.contains("danger") && toast.contains("The record could not be processed.") && !toast.contains("success"), "{toast}");
    assert_eq!(count("posts").await, before);

    // A copy the database accepts still works.
    let (outcome, notifications) = run(ReplicateAction::excluding(["slug"]), Some(post), json!({})).await;
    assert_eq!(outcome.unwrap().status, RunStatus::Success);
    assert!(json!(notifications).to_string().contains("success"));
    assert_eq!(count("posts").await, before + 1);
}

#[laravel::test(app = create)]
async fn a_duplicate_unique_value_from_a_handler_is_a_failure_toast() {
    seed().await;
    let mut tx = db::begin().await.unwrap();
    tx.schema()
        .create("labels", |table| {
            table.id();
            table.string("code").unique();
        })
        .await
        .unwrap();
    tx.commit().await.unwrap();
    db::table("labels").insert(Values::new().set("code", "news")).await.unwrap();

    let action = Action::make("copy_label").action(|_call| {
        Box::pin(async move {
            db::table("labels").insert(Values::new().set("code", "news")).await?;

            Ok(ActionOutcome::notify("Copied"))
        })
    });
    let (outcome, notifications) = run(action, None, json!({})).await;
    let toast = json!(notifications).to_string();

    assert_eq!(outcome.unwrap().status, RunStatus::Halted);
    assert!(toast.contains("danger") && !toast.contains("Copied"), "{toast}");

    // Other errors still fail the request.
    let failing = Action::make("broken").action(|_call| Box::pin(async move { Err(laravel::abort(418).into()) }));
    assert!(run(failing, None, json!({})).await.0.is_err());
}

// ---------------------------------------------------------------- 8. unique()

fn categories_form() -> Form {
    Form::new().schema(schema![TextInput::make("name").required(), TextInput::make("slug").required().unique("categories", "slug")])
}

async fn errors(data: Value, scope: &Scope) -> Option<Map<String, Value>> {
    let form = categories_form();

    form.validated(&object(data), scope).await.unwrap().err()
}

async fn category(key: i64) -> Record {
    TableSource::new("categories").find(json!(key), Vec::new()).await.unwrap().unwrap()
}

#[laravel::test(app = create)]
async fn unique_refuses_another_rows_value() {
    seed().await;
    let create = scope().with_operation(Operation::Create);

    let refused = errors(json!({ "name": "Again", "slug": "news" }), &create).await.expect("a duplicate slug is refused");
    assert_eq!(refused["slug"], json!("The slug has already been taken."), "{refused:?}");
    assert!(errors(json!({ "name": "Fresh", "slug": "fresh" }), &create).await.is_none());
    assert!(categories_form().fields(&create)[1].rules(&create).names.contains(&"unique:categories,slug".to_owned()));
}

#[laravel::test(app = create)]
async fn unique_ignores_the_record_of_an_edit_page() {
    seed().await;
    let news = category(1).await;
    let edit = scope().with_operation(Operation::Edit).with_record(news);

    // Saving the record with its own slug passes; another row's slug is refused.
    assert!(errors(json!({ "name": "News", "slug": "news" }), &edit).await.is_none());
    assert!(errors(json!({ "name": "News", "slug": "art" }), &edit).await.is_some());
}

#[laravel::test(app = create)]
async fn unique_ignores_no_record_outside_an_edit_page() {
    seed().await;

    // A relation manager's modal is built in the parent's scope (here category 1, no
    // operation): the parent is not the row being saved, so nothing is ignored.
    let parent = scope().with_record(category(1).await);
    assert!(errors(json!({ "name": "Again", "slug": "news" }), &parent).await.is_some());

    // Neither on a create page whose scope carries a record.
    let create = scope().with_operation(Operation::Create).with_record(category(1).await);
    assert!(errors(json!({ "name": "Again", "slug": "news" }), &create).await.is_some());
}

// ---------------------------------------------------------------- 9. fixed-window rate limits

#[laravel::test(app = create)]
async fn a_rate_limit_locks_until_its_window_ends() {
    seed().await;
    let limited = || Action::make("ping").rate_limit(2, 60).action(|_call| Box::pin(async move { Ok(ActionOutcome::notify("Pong")) }));

    for _ in 0..2 {
        assert_eq!(run(limited(), None, json!({})).await.0.unwrap().status, RunStatus::Success);
    }

    // The third run in the minute is refused for what is left of it, not for 30 seconds
    // (Laravel Rust's `rate_limit` gives one run back every `60 / 2` seconds).
    let (outcome, notifications) = run(limited(), None, json!({})).await;
    assert_eq!(outcome.unwrap().status, RunStatus::Halted);
    let body = notifications.iter().find_map(|notification| notification["body"].as_str()).unwrap_or_default().to_owned();
    let seconds: u64 = body.split(|c: char| !c.is_ascii_digit()).find(|part| !part.is_empty()).and_then(|part| part.parse().ok()).unwrap_or(0);
    assert!(seconds > 50, "{body}");
}

#[laravel::test(app = create)]
async fn a_users_own_unique_named_rule_is_left_alone() {
    seed().await;
    let news = category(1).await;
    let edit = scope().with_operation(Operation::Edit).with_record(news);

    // Not `unique()`: a rule of the user's that happens to share its Laravel name is kept as
    // written (here it ignores nothing), not rewritten to ignore the edited record.
    let form = Form::new().schema(schema![TextInput::make("slug").named_rule("unique:categories,slug", || {
        use laravel::prelude::DatabaseRules;
        laravel::validation::Rule::unique_in::<String>("categories", "slug").into()
    })]);
    let refused = form.validated(&object(json!({ "slug": "news" })), &edit).await.unwrap().err();
    assert!(refused.is_some_and(|errors| errors.contains_key("slug")));

    // `unique()` reports the plain Laravel name.
    assert_eq!(categories_form().fields(&edit)[1].rules(&edit).names.iter().filter(|name| name.starts_with("unique")).cloned().collect::<Vec<_>>(), ["unique:categories,slug"]);
}

/// `Operator` comes with the prelude, for `TableSource::where_col` and custom filter queries.
#[test]
fn the_prelude_has_operator() {
    let _ = Operator::NotEquals;
}

// ---------------------------------------------------------------- wizard pages (HasWizard)

#[test]
fn a_wizard_pages_form_block_says_wizard() {
    let form = Form::new().schema(schema![Wizard::make(vec![Step::make("One").schema(schema![TextInput::make("title")])])]);
    let scope = scope().with_operation(Operation::Create);

    // As PHP's `serializeForm()`: `wizard: true` only for a `HasWizard` page, absent otherwise.
    assert_eq!(form.wizard_block(&scope, "create", Map::new(), Vec::new(), true)["wizard"], json!(true));
    assert!(form.wizard_block(&scope, "create", Map::new(), Vec::new(), false).get("wizard").is_none());
    assert!(form.block(&scope, "create", Map::new(), Vec::new()).get("wizard").is_none());
}
