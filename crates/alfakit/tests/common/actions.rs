//! Shared helpers of the action tests: golden fixtures generated from the PHP package
//! (`tests/fixtures/actions`, or `ALFAKIT_FIXTURES` pointing at another `fixtures` folder),
//! the fixture app's records and owners, and a table-driven check of every case.


use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use alfakit::actions::{self, ActionContext, ActionItem, ActionOwner, Relationship, RelationshipKind, RunEnv, RunRequest, RunStatus};
use alfakit::notifications::Notifications;
use alfakit::source::{BoxFuture, Constraint, ListQuery, Paginated};
use alfakit::prelude::*;
use serde_json::{Map, Value, json};

/// The folder of the golden fixtures.
pub fn fixtures_dir() -> PathBuf {
    std::env::var_os("ALFAKIT_FIXTURES").map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"), PathBuf::from)
}

/// A fixture file's cases.
pub fn cases(path: &str) -> Vec<Value> {
    let file = fixtures_dir().join(path);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let json: Value = serde_json::from_str(&text).expect("fixture JSON");

    json["cases"].as_array().cloned().unwrap_or_default()
}

/// Records held in memory, as the fixture app seeds them.
#[derive(Clone, Default)]
pub struct MemorySource {
    pub rows: Arc<Mutex<Vec<Record>>>,
    pub soft_deletes: bool,
    /// The parent record a relationship's view of the records links to ([`DataSource::related`]).
    pub parent: Option<Value>,
}

impl MemorySource {
    pub fn new(rows: Vec<Value>) -> Self {
        let rows = rows.into_iter().map(|row| Record::new(row["id"].clone(), row.as_object().cloned().unwrap_or_default())).collect();

        Self { rows: Arc::new(Mutex::new(rows)), soft_deletes: true, parent: None }
    }

    pub fn snapshot(&self) -> Vec<Record> {
        self.rows.lock().unwrap().clone()
    }
}

impl DataSource for MemorySource {
    fn list(&self, query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>> {
        let rows = self.snapshot();

        Box::pin(async move {
            let records: Vec<Record> = rows
                .into_iter()
                .filter(|record| {
                    query.constraints.iter().all(|constraint| match constraint {
                        Constraint::In(_, keys) => keys.iter().any(|key| key.to_string().trim_matches('"') == record.key_string()),
                        _ => true,
                    })
                })
                .collect();

            Ok(Paginated { total: records.len() as u64, records })
        })
    }

    fn find(&self, key: Value, _with: Vec<String>) -> BoxFuture<'_, laravel::Result<Option<Record>>> {
        let found = self.snapshot().into_iter().find(|record| record.key_string() == key.to_string().trim_matches('"'));

        Box::pin(async move { Ok(found) })
    }

    fn create(&self, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<Value>> {
        let mut rows = self.rows.lock().unwrap();
        let id = rows.len() as i64 + 1;
        let mut attributes = attributes;
        attributes.insert("id".into(), json!(id));
        rows.push(Record::new(id, attributes));

        Box::pin(async move { Ok(json!(id)) })
    }

    fn update(&self, key: Value, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        for record in self.rows.lock().unwrap().iter_mut() {
            if record.key == key {
                record.attributes.extend(attributes.clone());
            }
        }

        Box::pin(async { Ok(()) })
    }

    fn delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        for record in self.rows.lock().unwrap().iter_mut() {
            if record.key == key {
                record.attributes.insert("deleted_at".into(), json!("2026-01-01T12:00:00+00:00"));
            }
        }

        Box::pin(async { Ok(()) })
    }

    fn restore(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        for record in self.rows.lock().unwrap().iter_mut() {
            if record.key == key {
                record.attributes.insert("deleted_at".into(), Value::Null);
            }
        }

        Box::pin(async { Ok(()) })
    }

    fn force_delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        self.rows.lock().unwrap().retain(|record| record.key != key);

        Box::pin(async { Ok(()) })
    }

    fn related(&self, _relation: &str, parent: &Value) -> Option<Arc<dyn DataSource>> {
        Some(Arc::new(Self { parent: Some(parent.clone()), ..self.clone() }))
    }

    fn associate(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        let parent = self.parent.clone().unwrap_or(Value::Null);

        for record in self.rows.lock().unwrap().iter_mut() {
            if key.to_string().trim_matches('"') == record.key_string() {
                record.attributes.insert("post_id".into(), parent.clone());
            }
        }

        Box::pin(async { Ok(()) })
    }

    fn dissociate(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        for record in self.rows.lock().unwrap().iter_mut() {
            if key.to_string().trim_matches('"') == record.key_string() {
                record.attributes.insert("post_id".into(), Value::Null);
            }
        }

        Box::pin(async { Ok(()) })
    }

    fn attach(&self, key: Value, pivot: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        let mut attributes = pivot;
        attributes.insert("post_id".into(), self.parent.clone().unwrap_or(Value::Null));
        attributes.insert("tag_id".into(), key.clone());
        self.rows.lock().unwrap().push(Record::new(key, attributes));

        Box::pin(async { Ok(()) })
    }

    fn detach(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        self.rows.lock().unwrap().retain(|record| key.to_string().trim_matches('"') != record.key_string());

        Box::pin(async { Ok(()) })
    }
}

/// The fixture app: posts 1 "Hello" and 2 "World", comment 1 on post 1, tags 1 "news"
/// (attached to post 1) and 2 "tips".
pub struct App {
    pub posts: MemorySource,
    pub comments: MemorySource,
    pub tags: MemorySource,
    pub pivot: MemorySource,
}

impl App {
    pub fn new(trash_first_post: bool) -> Self {
        let deleted = if trash_first_post { json!("2026-01-01T12:00:00+00:00") } else { Value::Null };

        Self {
            posts: MemorySource::new(vec![
                json!({ "id": 1, "title": "Hello", "slug": "hello", "author_id": 1, "deleted_at": deleted }),
                json!({ "id": 2, "title": "World", "slug": "world", "author_id": 1, "deleted_at": null }),
            ]),
            comments: MemorySource::new(vec![json!({ "id": 1, "body": "First comment", "post_id": 1 })]),
            tags: MemorySource::new(vec![json!({ "id": 1, "name": "news" }), json!({ "id": 2, "name": "tips" })]),
            pivot: MemorySource::new(vec![json!({ "id": 1, "post_id": 1, "tag_id": 1, "note": "pinned" })]),
        }
    }

    pub fn post(&self, key: i64) -> Record {
        self.posts.snapshot().into_iter().find(|record| record.key == json!(key)).expect("post")
    }

    /// The posts resource as an owner, with the fixture app's absolute URLs.
    pub fn posts_owner(&self, page_record: Option<Value>) -> Arc<ActionOwner> {
        let mut owner = ActionOwner::new("post", "posts", Arc::new(self.posts.clone()));
        owner.record_title_attribute = Some("title".into());
        owner.form = Some(Arc::new(|_scope: &Scope| Form::new().schema(schema![TextInput::make("title").required().max_length(100), TextInput::make("slug")])));
        owner.url = Some(Arc::new(|page: &str, record: Option<&Record>| {
            let base = "http://localhost/fx/posts";
            match (page, record) {
                ("index", _) => Some(base.to_owned()),
                ("create", _) => Some(format!("{base}/create")),
                ("edit", Some(record)) => Some(format!("{base}/{}/edit", record.key_string())),
                ("view", Some(record)) => Some(format!("{base}/{}", record.key_string())),
                _ => None,
            }
        }));
        owner.page_record = page_record;

        Arc::new(owner)
    }

    /// A relation manager of post 1: `comments` (has many) or `tags` (belongs to many).
    pub fn relation_owner(&self, name: &str) -> Arc<ActionOwner> {
        let (label, title, source, kind, options, field): (&str, &str, MemorySource, RelationshipKind, Vec<(Value, String)>, &str) = if name == "comments" {
            ("comment", "body", self.comments.clone(), RelationshipKind::HasMany, vec![(json!(2), "Orphan".into())], "body")
        } else {
            ("tag", "name", self.tags.clone(), RelationshipKind::BelongsToMany, vec![(json!("2"), "tips".into())], "name")
        };
        let field = field.to_owned();
        let mut owner = ActionOwner::new(label, format!("{label}s"), Arc::new(source.clone()));
        owner.record_title_attribute = Some(title.into());
        owner.form = Some(Arc::new(move |_scope: &Scope| Form::new().schema(schema![TextInput::make(field.clone()).required()])));
        owner.relationship = Some(Relationship {
            name: name.into(),
            parent: json!(1),
            parent_source: Arc::new(if name == "comments" { self.comments.clone() } else { self.pivot.clone() }),
            kind,
            options,
        });

        Arc::new(owner)
    }
}

/// The signed-in user of the fixture app.
pub fn scope() -> Scope {
    Scope::new("fx", PanelUser { key: json!(1), name: "Test User".into(), email: "test@example.com".into(), avatar: None })
}

/// The slot and target of a case: `fxa($app, 'record', 'go', …)`.
fn slot_of(php: &str) -> (String, String) {
    let start = php.find("fxa($app, '").map(|index| index + "fxa($app, '".len()).unwrap_or(0);
    let rest = &php[start..];
    let slot = rest.split('\'').next().unwrap_or("page").to_owned();
    let target = rest.split('\'').nth(2).unwrap_or("*").to_owned();

    (slot, target)
}

/// The `'action' => 'go>child'` option of a case.
fn action_option(php: &str) -> Option<String> {
    let start = php.find("'action' => '")? + "'action' => '".len();

    php[start..].split('\'').next().map(str::to_owned)
}

/// The context of a slot.
pub fn context_for(app: &App, slot: &str) -> ActionContext {
    let base = ActionContext::new(scope());

    match slot {
        "page" => base,
        "edit" | "view" => base.with_owner(Some(app.posts_owner(Some(json!(1))))).with_record(Some(app.post(1))),
        "record" => base.with_owner(Some(app.posts_owner(None))).with_record(Some(app.post(2))),
        "list" | "toolbar" | "bulk" => base.with_owner(Some(app.posts_owner(None))),
        "comments-record" => base.with_owner(Some(app.relation_owner("comments"))).with_record(app.comments.snapshot().first().cloned()),
        "tags-record" => base.with_owner(Some(app.relation_owner("tags"))).with_record(app.tags.snapshot().first().cloned()),
        slot if slot.starts_with("comments-") => base.with_owner(Some(app.relation_owner("comments"))),
        slot if slot.starts_with("tags-") => base.with_owner(Some(app.relation_owner("tags"))),
        _ => base,
    }
}

/// Fixture ids and tokens are normalised (`00000000-…-000000000001`, `<token#n>`): notification
/// ids and undo tokens are left out of comparisons.
pub fn normalise(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(key, _)| key.as_str() != "id" || !object.contains_key("format"))
                .map(|(key, value)| (key.clone(), normalise(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(normalise).collect()),
        other => other.clone(),
    }
}

/// Builds a case's actions (the slot's list) for an app.
pub type Builder = fn(&App) -> Vec<ActionItem>;

/// Checks every case of a fixture file: each is built in Rust or skipped with a reason.
pub async fn check(file: &str, builders: &[(&str, Builder)], skipped: &[(&str, &str)]) {
    let mut failures = Vec::new();
    let mut checked = 0;
    let builders: BTreeMap<&str, Builder> = builders.iter().copied().collect();

    for case in cases(file) {
        let name = case["name"].as_str().unwrap_or_default().to_owned();

        // `"modal: …"` skips only the modal's comparison (its components are another area's).
        let skip_modal = skipped.iter().any(|(skip, reason)| *skip == name && reason.starts_with("modal:"));

        if !skip_modal && skipped.iter().any(|(skip, _)| *skip == name) {
            continue;
        }

        let Some(build) = builders.get(name.as_str()) else {
            failures.push(format!("{name}: no Rust counterpart and not skipped"));
            continue;
        };

        let php = case["php"].as_str().unwrap_or_default();
        let (slot, target) = slot_of(php);
        let app = App::new(php.contains("->find(1)->delete()"));
        let items = build(&app);
        let context = context_for(&app, &slot);

        // Several requests in one case (`['parent' => fxa(…), 'child' => fxa(…)]`).
        let parts: Vec<(Value, Option<String>)> = if case.get("schema").is_some() {
            vec![(case.clone(), action_option(php))]
        } else {
            case.as_object()
                .map(|object| object.iter().filter(|(_, part)| part.get("schema").is_some()).map(|(key, part)| (part.clone(), if key == "child" { action_option(php) } else { None })).collect())
                .unwrap_or_default()
        };

        for (part, path) in parts {
            checked += 1;

            let mut part = part;
            if skip_modal {
                part.as_object_mut().map(|part| part.remove("modal"));
            }

            if let Err(message) = check_part(&app, &items, &context, &slot, &target, &part, path, php.contains("fxa_posts()")).await {
                failures.push(format!("{name}: {message}"));
            }
        }
    }

    assert!(failures.is_empty(), "{} of {checked} checks failed in {file}:\n{}", failures.len(), failures.join("\n"));
}

#[allow(clippy::too_many_arguments)]
async fn check_part(app: &App, items: &[ActionItem], context: &ActionContext, slot: &str, target: &str, part: &Value, path: Option<String>, posts_after: bool) -> Result<(), String> {
    let list = actions::schemas(items, context);

    // The button.
    let expected = &part["schema"];
    let actual = if target == "*" {
        Value::Array(list.clone())
    } else {
        find_schema(&list, target).unwrap_or_else(|| json!({ "<not rendered>": list }))
    };

    if expected != &actual {
        return Err(format!("schema\n  expected {expected}\n  actual   {actual}"));
    }

    let path = path.unwrap_or_else(|| target.to_owned());
    let Some(chain) = actions::find(items, &path) else { return Ok(()) };
    let bulk = slot.ends_with("bulk");
    let run_records: Vec<Value> = part["runRequest"]["body"]["records"].as_array().cloned().unwrap_or_else(|| vec![json!(1)]);

    // The modal.
    if part["modal"]["status"] == json!(200) {
        let notifications = Notifications::new();
        let modal = actions::modal_schema(&chain, context, None, &notifications).await.map_err(|error| format!("modal: {error:?}"))?.into_json();
        let expected = normalise(&part["modal"]["body"]);
        let actual = normalise(&modal);

        if expected != actual {
            return Err(format!("modal\n  expected {expected}\n  actual   {actual}"));
        }
    }

    // The run.
    let run = &part["run"];
    if run.is_null() || run.is_array() || run["status"] != json!(302) {
        return Ok(());
    }

    let body = &part["runRequest"]["body"];
    let records = if bulk {
        let source: &MemorySource = if slot.starts_with("comments") { &app.comments } else if slot.starts_with("tags") { &app.tags } else { &app.posts };
        source.snapshot().into_iter().filter(|record| run_records.iter().any(|key| key.to_string().trim_matches('"') == record.key_string()) || body["allRecords"] == json!(1)).collect()
    } else {
        Vec::new()
    };
    let notifications = Notifications::new();
    let env = RunEnv { notifications: notifications.clone(), ..RunEnv::default() };
    let request = RunRequest {
        data: body["data"].as_object().cloned().unwrap_or_default(),
        arguments: body["arguments"].as_object().cloned().unwrap_or_default(),
        password: None,
        mounted_data: Vec::new(),
        records,
    };
    let outcome = actions::execute(&chain, context.clone(), request, &env).await.map_err(|error| format!("run: {error:?}"))?;

    if let Some(errors) = run["flash"]["errors"]["default"].as_object() {
        let expected: Map<String, Value> = errors.iter().map(|(key, messages)| (key.clone(), messages[0].clone())).collect();

        return if outcome.status == RunStatus::Invalid && outcome.errors == expected {
            Ok(())
        } else {
            Err(format!("errors\n  expected {expected:?}\n  actual   {:?} {:?}", outcome.status, outcome.errors))
        };
    }

    let mut flash = Map::new();
    let sent = notifications.all();
    if !sent.is_empty() {
        flash.insert("alfakitNotifications".into(), Value::Array(sent));
    }
    let replace = outcome.replace.clone().map(|(name, arguments)| {
        let next = actions::find(items, &name);
        json!({ "name": name, "arguments": arguments, "hasModal": next.and_then(|chain| chain.last().map(|action| action.has_modal(context))).unwrap_or(false) })
    });
    if let Some(action) = outcome.action_flash(replace, None) {
        flash.insert("alfakitAction".into(), action);
    }

    let mut expected = normalise(&part["nextPageFlash"]);
    if let Some(action) = expected.get_mut("alfakitAction").and_then(Value::as_object_mut) {
        action.remove("download");
    }
    let actual = normalise(&Value::Object(flash));

    if expected != actual {
        return Err(format!("flash\n  expected {expected}\n  actual   {actual}"));
    }

    // Where the browser goes.
    let next = part["nextPage"].as_str().unwrap_or_default();
    // An external redirect isn't followed by the fixture: it stays on the page.
    let went = outcome.redirect.as_deref().map(|url| url.trim_start_matches("http://localhost").to_owned()).filter(|url| url.starts_with('/'));
    let page = match slot {
        "page" => "/fx/actions",
        "edit" => "/fx/posts/1/edit",
        "view" => "/fx/posts/1",
        slot if slot.starts_with("comments") || slot.starts_with("tags") => "/fx/posts/1/edit",
        _ => "/fx/posts",
    };

    if went.as_deref().unwrap_or(page) != next {
        return Err(format!("next page: expected {next}, went to {went:?}"));
    }

    // The posts afterwards (`fxa_posts()`: id, title, slug, deleted_at).
    if posts_after && part["after"].is_array() {
        let actual: Vec<Value> = app
            .posts
            .snapshot()
            .iter()
            .map(|record| json!([record.key, record.get("title"), record.get("slug").cloned().unwrap_or(Value::Null), record.get("deleted_at").cloned().unwrap_or(Value::Null)]))
            .collect();

        if part["after"] != Value::Array(actual.clone()) {
            return Err(format!("posts after\n  expected {}\n  actual   {}", part["after"], Value::Array(actual)));
        }
    }

    Ok(())
}

fn find_schema(list: &[Value], name: &str) -> Option<Value> {
    for item in list {
        if item["name"] == json!(name) {
            return Some(item.clone());
        }

        if let Some(found) = item["actions"].as_array().and_then(|nested| find_schema(nested, name)) {
            return Some(found);
        }
    }

    None
}
