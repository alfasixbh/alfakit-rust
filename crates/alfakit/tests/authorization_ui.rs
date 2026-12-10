//! What the user may not open or do is not offered, as in PHP: the navigation leaves out
//! nested resources, resources whose `can(ViewAny)` refuses and pages whose `can_access`
//! refuses; a table's prebuilt record actions are authorised against each row's record.

mod common;

use std::sync::Arc;

use alfakit::actions::{ActionOwner, DeleteAction, EditAction};
use alfakit::prelude::*;
use alfakit::source::BoxFuture;
use alfakit::tables::TableState;
use alfakit::{Locale, Visit};
use laravel::auth::Authenticatable;
use laravel::hash::PasswordHash;
use serde_json::{Value, json};

#[derive(Clone)]
struct User;

impl Authenticatable for User {
    type Id = u64;

    fn auth_id(&self) -> u64 {
        1
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

impl HasPanelUser for User {
    fn panel_user(&self) -> PanelUser {
        PanelUser::default()
    }
}

/// A resource that lets the user list its records or not, optionally nested under posts.
struct Listed {
    slug: &'static str,
    can_list: bool,
    nested: bool,
}

impl Resource for Listed {
    fn slug(&self) -> &str {
        self.slug
    }

    fn model_label(&self) -> &str {
        self.slug
    }

    fn plural_model_label(&self) -> &str {
        self.slug
    }

    fn parent(&self) -> Option<ParentResource> {
        self.nested.then(|| ParentResource::new("posts", self.slug))
    }

    fn source(&self) -> Arc<dyn DataSource> {
        Arc::new(common::actions::MemorySource::default())
    }

    fn form(&self, _scope: &Scope) -> Form {
        Form::new()
    }

    fn table(&self, _scope: &Scope) -> Table {
        Table::new()
    }

    fn can(&self, ability: Ability, _scope: &Scope) -> BoxFuture<'_, bool> {
        let allowed = ability != Ability::ViewAny || self.can_list;
        Box::pin(async move { allowed })
    }
}

/// A custom page the user may open or not.
struct Report {
    slug: &'static str,
    open: bool,
}

impl Page for Report {
    fn slug(&self) -> &str {
        self.slug
    }

    fn title(&self, _scope: &Scope) -> String {
        self.slug.to_owned()
    }

    fn can_access(&self, _scope: &Scope) -> BoxFuture<'_, bool> {
        let open = self.open;
        Box::pin(async move { open })
    }
}

/// Every navigation URL of the `alfakit` prop.
fn urls(shared: &Value) -> Vec<String> {
    fn collect(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(object) => {
                if let Some(Value::String(url)) = object.get("url") {
                    out.push(url.clone());
                }
                object.values().for_each(|value| collect(value, out));
            }
            Value::Array(items) => items.iter().for_each(|value| collect(value, out)),
            _ => {}
        }
    }

    let mut out = Vec::new();
    collect(&shared["navigation"], &mut out);
    out
}

fn panel() -> Panel<User> {
    Panel::<User>::new("admin")
        .resource(Listed { slug: "posts", can_list: true, nested: false })
        .resource(Listed { slug: "secrets", can_list: false, nested: false })
        .resource(Listed { slug: "comments", can_list: true, nested: true })
        .page(Report { slug: "reports", open: true })
        .page(Report { slug: "audit", open: false })
}

fn visit() -> Visit {
    Visit { user: Some(PanelUser::default()), locale: Locale::new("en"), path: "/admin".into(), csrf: String::new() }
}

#[tokio::test]
async fn the_navigation_leaves_out_what_the_user_may_not_open() {
    let shown = urls(&panel().shared_for(&visit(), None).await);

    assert!(shown.contains(&"/admin/posts".to_owned()) && shown.contains(&"/admin/reports".to_owned()), "{shown:?}");
    assert!(!shown.contains(&"/admin/secrets".to_owned()), "a resource whose can(ViewAny) refuses: {shown:?}");
    assert!(!shown.contains(&"/admin/audit".to_owned()), "a page whose can_access refuses: {shown:?}");
    assert!(!shown.contains(&"/admin/comments".to_owned()), "a nested resource: {shown:?}");
}

#[test]
fn a_nested_resource_has_no_navigation_item() {
    let shown = urls(&panel().shared(&visit(), None));

    assert!(shown.contains(&"/admin/posts".to_owned()) && !shown.contains(&"/admin/comments".to_owned()), "{shown:?}");
}

#[tokio::test]
async fn prebuilt_record_actions_are_authorised_per_record() {
    let source = common::actions::MemorySource::new(vec![json!({ "id": 1, "title": "Mine" }), json!({ "id": 2, "title": "Theirs" })]);
    let mut owner = ActionOwner::new("post", "posts", Arc::new(source.clone()));
    owner.url = Some(Arc::new(|page: &str, record: Option<&Record>| record.map(|record| format!("/admin/posts/{}/{page}", record.key_string()))));
    // Only record 1 may be edited; deleting is refused for record 2 only.
    owner.can = Some(Arc::new(|ability: Ability, scope: Scope| {
        let mine = scope.record.as_ref().is_some_and(|record| record.key_string() == "1");
        Box::pin(async move { !matches!(ability, Ability::Update | Ability::Delete) || mine })
    }));
    // As the page knows it without a record: allowed.
    owner.abilities = vec![(Ability::Update, true), (Ability::Delete, true)];

    let table = Table::new().columns(columns![TextColumn::make("title")]).record_actions([EditAction::make(), DeleteAction::make()]).with_action_owner(Some(Arc::new(owner)));
    let rendered = table.render(&common::tables::scope(), &TableState::default(), &source).await.unwrap();
    let names = |index: usize| -> Vec<String> {
        rendered["records"][index]["actions"].as_array().map(|actions| actions.iter().filter_map(|action| action["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
    };

    assert_eq!(names(0), ["edit", "delete"]);
    assert!(names(1).is_empty(), "{:?}", rendered["records"][1]);
}
