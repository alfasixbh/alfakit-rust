//! Where a resource's records come from. [`TableSource`] reads and writes a database table with
//! Laravel's query builder; an application can implement [`DataSource`] itself (for models
//! with their own events, casts or storage).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{self, AnyRow, Values, col};
use serde_json::{Map, Number, Value};

use crate::record::Record;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A condition on the records of a list, from a filter or a search.
#[derive(Clone)]
pub enum Constraint {
    Equals(String, Value),
    In(String, Vec<Value>),
    /// Case-insensitive "contains", on any of the columns.
    Search(Vec<String>, String),
    Null(String),
    NotNull(String),
    /// Anything else: changes the query builder of a [`TableSource`].
    Custom(Arc<dyn Fn(db::Builder) -> db::Builder + Send + Sync>),
}

/// What a list page asks for.
#[derive(Clone, Default)]
pub struct ListQuery {
    pub constraints: Vec<Constraint>,
    /// Column and `true` for descending.
    pub sort: Option<(String, bool)>,
    pub page: u64,
    pub per_page: u64,
    /// Relationships to load (`author` for an `author.name` column).
    pub with: Vec<String>,
    pub with_trashed: Trashed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trashed {
    #[default]
    Without,
    With,
    Only,
}

pub struct Paginated {
    pub records: Vec<Record>,
    pub total: u64,
}

/// Reads and writes a resource's records.
pub trait DataSource: Send + Sync + 'static {
    fn list(&self, query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>>;
    fn find(&self, key: Value, with: Vec<String>) -> BoxFuture<'_, laravel::Result<Option<Record>>>;
    fn create(&self, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<Value>>;
    fn update(&self, key: Value, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>>;
    fn delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>>;
    /// Whether deleting moves records to the trash (`restore`, `force_delete`).
    fn soft_deletes(&self) -> bool {
        false
    }
    fn restore(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        let _ = key;
        Box::pin(async { Err(laravel::abort(405)) })
    }
    fn force_delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        self.delete(key)
    }
    /// `value => label` options of a related table, for relationship selects.
    fn options(&self, relation: &str, search: Option<String>, limit: u64) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        let _ = (relation, search, limit);
        Box::pin(async { Ok(Vec::new()) })
    }
    /// The records of a has-many or belongs-to-many relationship of a parent record, as a
    /// source scoped to that parent (relation managers, nested resources). `None` when the
    /// relationship is not declared.
    fn related(&self, relation: &str, parent: &Value) -> Option<Arc<dyn DataSource>> {
        let _ = (relation, parent);
        None
    }
    /// Belongs-to-many: links an existing record to the parent, with pivot values.
    fn attach(&self, key: Value, pivot: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        let _ = (key, pivot);
        Box::pin(async { Err(laravel::abort(405)) })
    }
    /// Belongs-to-many: unlinks a record from the parent.
    fn detach(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        let _ = key;
        Box::pin(async { Err(laravel::abort(405)) })
    }
    /// Belongs-to-many: `key => title` of the records that may be attached (not attached yet).
    fn attachable(&self, search: Option<String>, limit: u64) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        let _ = (search, limit);
        Box::pin(async { Ok(Vec::new()) })
    }
}

/// A `belongs to` relationship of a table: `author` → `users` by `author_id`.
#[derive(Clone, Debug)]
pub struct BelongsTo {
    pub name: String,
    pub table: String,
    pub foreign_key: String,
    pub owner_key: String,
    /// The related column that names a record, for select options.
    pub title_column: String,
}

/// A database table as a [`DataSource`].
#[derive(Clone, Debug)]
pub struct TableSource {
    pub table: String,
    pub key: String,
    pub soft_deletes: bool,
    pub timestamps: bool,
    pub belongs_to: Vec<BelongsTo>,
    /// Has-many and belongs-to-many relationships ([`DataSource::related`]).
    pub relations: Vec<crate::relations::Relation>,
}

impl TableSource {
    pub fn new(table: impl Into<String>) -> Self {
        Self { table: table.into(), key: "id".into(), soft_deletes: false, timestamps: true, belongs_to: Vec::new(), relations: Vec::new() }
    }

    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    #[must_use]
    pub fn soft_deletes(mut self) -> Self {
        self.soft_deletes = true;
        self
    }

    #[must_use]
    pub fn without_timestamps(mut self) -> Self {
        self.timestamps = false;
        self
    }

    /// `author` → `users` by `author_id`, named by `name`.
    #[must_use]
    pub fn belongs_to(mut self, name: &str, table: &str, foreign_key: &str, title_column: &str) -> Self {
        self.belongs_to.push(BelongsTo {
            name: name.into(),
            table: table.into(),
            foreign_key: foreign_key.into(),
            owner_key: "id".into(),
            title_column: title_column.into(),
        });
        self
    }

    /// `comments` → the `comments` table by `post_id`: `has_many("comments", TableSource::new("comments"), "post_id")`.
    #[must_use]
    pub fn has_many(mut self, name: &str, related: TableSource, foreign_key: &str) -> Self {
        self.relations.push(crate::relations::Relation::has_many(name, related, foreign_key));
        self
    }

    /// `tags` → the `tags` table through `post_tag` (`post_id`, `tag_id`), named by `title_column`,
    /// with the pivot columns to read and write:
    /// `belongs_to_many("tags", TableSource::new("tags"), "post_tag", "post_id", "tag_id", "name", &["note"])`.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn belongs_to_many(mut self, name: &str, related: TableSource, pivot_table: &str, foreign_pivot_key: &str, related_pivot_key: &str, title_column: &str, pivot_columns: &[&str]) -> Self {
        self.relations.push(crate::relations::Relation::belongs_to_many(name, related, pivot_table, foreign_pivot_key, related_pivot_key, title_column, pivot_columns));
        self
    }

    fn base(&self, trashed: Trashed) -> db::Builder {
        let builder = db::table(self.table.as_str());

        if !self.soft_deletes {
            return builder;
        }

        let deleted_at = format!("{}.deleted_at", self.table);

        match trashed {
            Trashed::Without => builder.filter(col(deleted_at).is_null()),
            Trashed::Only => builder.filter(col(deleted_at).is_not_null()),
            Trashed::With => builder,
        }
    }

    fn apply(&self, mut builder: db::Builder, constraints: &[Constraint]) -> db::Builder {
        for constraint in constraints {
            builder = match constraint {
                Constraint::Equals(column, value) => builder.filter(col(self.column(column)).eq(to_db(value))),
                Constraint::In(column, values) => builder.filter(col(self.column(column)).is_in(values.iter().map(to_db).collect::<Vec<_>>())),
                Constraint::Null(column) => builder.filter(col(self.column(column)).is_null()),
                Constraint::NotNull(column) => builder.filter(col(self.column(column)).is_not_null()),
                Constraint::Search(columns, term) => {
                    let condition = columns
                        .iter()
                        .map(|column| self.search_condition(column, term))
                        .reduce(|any, condition| any | condition);

                    match condition {
                        Some(condition) => builder.filter(condition),
                        None => builder,
                    }
                }
                Constraint::Custom(change) => change(builder),
            };
        }

        builder
    }

    /// `title` → `posts.title`; `author.name` (a belongs-to) → a sub-query on `users`.
    fn column(&self, column: &str) -> String {
        if column.contains('.') { column.to_owned() } else { format!("{}.{column}", self.table) }
    }

    fn search_condition(&self, column: &str, term: &str) -> db::Condition {
        if let Some((relation, related_column)) = column.split_once('.')
            && let Some(relation) = self.belongs_to.iter().find(|candidate| candidate.name == relation)
        {
            let matching = db::table(relation.table.as_str())
                .select([relation.owner_key.as_str()])
                .filter(col(related_column).contains(term));

            return col(format!("{}.{}", self.table, relation.foreign_key)).is_in(matching);
        }

        col(self.column(column)).contains(term)
    }

    async fn load_relations(&self, records: &mut [Record], with: &[String]) -> laravel::Result<()> {
        for name in with {
            let Some(relation) = self.belongs_to.iter().find(|candidate| &candidate.name == name) else {
                continue;
            };

            let keys: Vec<Value> = records
                .iter()
                .filter_map(|record| record.attributes.get(&relation.foreign_key).cloned())
                .filter(|key| !key.is_null())
                .collect();

            if keys.is_empty() {
                continue;
            }

            let rows = db::table(relation.table.as_str())
                .filter(col(relation.owner_key.as_str()).is_in(keys.iter().map(to_db).collect::<Vec<_>>()))
                .into_query()
                .select()
                .await?;
            let related: Vec<Map<String, Value>> = rows.iter().map(row_to_map).collect::<laravel::Result<_>>()?;

            for record in records.iter_mut() {
                let foreign = record.attributes.get(&relation.foreign_key).cloned().unwrap_or(Value::Null);
                let found = related.iter().find(|row| same(row.get(&relation.owner_key), &foreign)).cloned();

                record.attributes.insert(relation.name.clone(), found.map_or(Value::Null, Value::Object));
            }
        }

        Ok(())
    }
}

fn same(left: Option<&Value>, right: &Value) -> bool {
    match (left, right) {
        (Some(Value::Number(a)), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Some(a), b) => a.to_string().trim_matches('"') == b.to_string().trim_matches('"'),
        (None, _) => false,
    }
}

impl DataSource for TableSource {
    fn related(&self, relation: &str, parent: &Value) -> Option<Arc<dyn DataSource>> {
        let relation = self.relations.iter().find(|candidate| candidate.name() == relation)?.clone();

        Some(Arc::new(crate::relations::RelatedSource::new(relation, parent.clone())))
    }

    fn list(&self, query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>> {
        Box::pin(async move {
            let builder = self.apply(self.base(query.with_trashed), &query.constraints);
            let total = builder.count().await?;
            let per_page = query.per_page.max(1);
            let page = query.page.max(1);
            let order = match &query.sort {
                Some((column, descending)) => {
                    let column = col(self.column(column));
                    if *descending { column.desc() } else { column.asc() }
                }
                None => col(format!("{}.{}", self.table, self.key)).desc(),
            };

            let rows = builder
                .select([format!("{}.*", self.table)])
                .order_by(order)
                .limit(per_page)
                .offset((page - 1) * per_page)
                .into_query()
                .select()
                .await?;

            let mut records = Vec::with_capacity(rows.len());
            for row in &rows {
                records.push(self.record(row_to_map(row)?));
            }

            self.load_relations(&mut records, &query.with).await?;

            Ok(Paginated { records, total })
        })
    }

    fn find(&self, key: Value, with: Vec<String>) -> BoxFuture<'_, laravel::Result<Option<Record>>> {
        Box::pin(async move {
            let row = self
                .base(Trashed::With)
                .filter(col(format!("{}.{}", self.table, self.key)).eq(to_db(&key)))
                .into_query()
                .select_one()
                .await?;

            let Some(row) = row else { return Ok(None) };
            let mut records = vec![self.record(row_to_map(&row)?)];

            self.load_relations(&mut records, &with).await?;

            Ok(records.pop())
        })
    }

    fn create(&self, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<Value>> {
        Box::pin(async move {
            let mut values = values_of(&attributes);

            if self.timestamps {
                let now = laravel::now();
                values = values.set("created_at", now.clone()).set("updated_at", now);
            }

            let id = db::table(self.table.as_str()).insert_get_id(values, &self.key).await?;

            Ok(Value::from(id))
        })
    }

    fn update(&self, key: Value, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            let mut values = values_of(&attributes);

            if self.timestamps {
                values = values.set("updated_at", laravel::now());
            }

            db::table(self.table.as_str()).filter(col(self.key.as_str()).eq(to_db(&key))).update(values).await?;

            Ok(())
        })
    }

    fn delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            let query = db::table(self.table.as_str()).filter(col(self.key.as_str()).eq(to_db(&key)));

            if self.soft_deletes {
                query.update(Values::new().set("deleted_at", laravel::now())).await?;
            } else {
                query.delete().await?;
            }

            Ok(())
        })
    }

    fn soft_deletes(&self) -> bool {
        self.soft_deletes
    }

    fn restore(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            db::table(self.table.as_str())
                .filter(col(self.key.as_str()).eq(to_db(&key)))
                .update(Values::new().set("deleted_at", db::Value::Text(None)))
                .await?;

            Ok(())
        })
    }

    fn force_delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            db::table(self.table.as_str()).filter(col(self.key.as_str()).eq(to_db(&key))).delete().await?;

            Ok(())
        })
    }

    fn options(&self, relation: &str, search: Option<String>, limit: u64) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        let relation = self.belongs_to.iter().find(|candidate| candidate.name == relation).cloned();

        Box::pin(async move {
            let Some(relation) = relation else { return Ok(Vec::new()) };
            let mut builder = db::table(relation.table.as_str());

            if let Some(term) = search.filter(|term| !term.trim().is_empty()) {
                builder = builder.filter(col(relation.title_column.as_str()).contains(term.trim()));
            }

            let rows = builder
                .order_by(col(relation.title_column.as_str()).asc())
                .limit(limit)
                .into_query()
                .select()
                .await?;

            rows.iter()
                .map(|row| {
                    let map = row_to_map(row)?;
                    let label = match map.get(&relation.title_column) {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => String::new(),
                    };

                    Ok((map.get(&relation.owner_key).cloned().unwrap_or(Value::Null), label))
                })
                .collect()
        })
    }
}

impl TableSource {
    fn record(&self, attributes: Map<String, Value>) -> Record {
        let key = attributes.get(&self.key).cloned().unwrap_or(Value::Null);

        Record::new(key, attributes)
    }
}

/// A row as JSON: each column decoded by trying the types a database returns.
pub fn row_to_map(row: &AnyRow) -> laravel::Result<Map<String, Value>> {
    let mut map = Map::new();

    for name in row.column_names() {
        let name = name.to_owned();
        let value = if let Ok(Some(number)) = row.try_get::<Option<i64>>(name.as_str()) {
            Value::from(number)
        } else if let Ok(Some(number)) = row.try_get::<Option<f64>>(name.as_str()) {
            Number::from_f64(number).map_or(Value::Null, Value::Number)
        } else if let Ok(Some(text)) = row.try_get::<Option<String>>(name.as_str()) {
            Value::String(text)
        } else if let Ok(Some(flag)) = row.try_get::<Option<bool>>(name.as_str()) {
            Value::Bool(flag)
        } else if let Ok(Some(json)) = row.try_get::<Option<Value>>(name.as_str()) {
            json
        } else {
            Value::Null
        };

        map.insert(name, value);
    }

    Ok(map)
}

/// A JSON value as a query-builder value.
pub(crate) fn to_db(value: &Value) -> db::Value<'static> {
    match value {
        Value::Null => db::Value::Text(None),
        Value::Bool(flag) => db::Value::Boolean(Some(*flag)),
        Value::Number(number) => match number.as_i64() {
            Some(integer) => db::Value::BigInteger(Some(integer)),
            None => db::Value::Double(number.as_f64()),
        },
        Value::String(text) => db::Value::Text(Some(text.clone().into())),
        other => db::Value::Text(Some(other.to_string().into())),
    }
}

pub(crate) fn values_of(attributes: &Map<String, Value>) -> Values {
    attributes.iter().fold(Values::new(), |values, (column, value)| values.set(column, to_db(value)))
}
