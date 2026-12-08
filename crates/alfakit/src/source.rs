//! Where a resource's records come from. [`TableSource`] reads and writes a database table with
//! Laravel's query builder; an application can implement [`DataSource`] itself (for models
//! with their own events, casts or storage).
//!
//! Lists are described by a [`ListQuery`]: [`Constraint`]s (filters, search, selected keys),
//! the order, the page and the relationships to load. Column names in a query come from a
//! table's declared columns, filters and relationships, never from request text.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{self, AnyRow, Values, col, expr};
use serde_json::{Map, Number, Value};

use crate::record::Record;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A comparison of [`Constraint::Compare`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    NotEquals,
    LessThan,
    LessThanOrEquals,
    GreaterThan,
    GreaterThanOrEquals,
}

/// A condition on the records of a list, from a filter or a search.
///
/// A column may be a relationship path, `author.name`: a [`TableSource`] reads it through its
/// `belongs_to` relationship (`exists (select * from users where users.id = posts.author_id and
/// users.name …)`).
#[derive(Clone)]
pub enum Constraint {
    Equals(String, Value),
    In(String, Vec<Value>),
    /// Case-insensitive "contains" (`%` and `_` match only themselves), on any of the columns.
    Search(Vec<String>, String),
    Null(String),
    NotNull(String),
    /// `column <op> value`.
    Compare(String, Operator, Value),
    /// Every constraint holds (`where (… and …)`).
    All(Vec<Constraint>),
    /// One of the constraints holds (`where (… or …)`); no constraint matches nothing.
    Any(Vec<Constraint>),
    /// The constraint does not hold.
    Not(Box<Constraint>),
    /// The record has the related record (`whereHas`), matching the constraints on the related
    /// table's columns. `Not(Has(..))` is `whereDoesntHave`.
    Has(String, Vec<Constraint>),
    /// The record's key is one of these (selected records of a bulk action).
    Keys(Vec<Value>),
    /// Anything else: changes the query builder of a [`TableSource`].
    Custom(Arc<dyn Fn(db::Builder) -> db::Builder + Send + Sync>),
}

/// What a list page asks for.
#[derive(Clone, Default)]
pub struct ListQuery {
    pub constraints: Vec<Constraint>,
    /// Column and `true` for descending.
    pub sort: Option<(String, bool)>,
    /// Orders after [`sort`](Self::sort) (a column sorted by several columns).
    pub then_by: Vec<(String, bool)>,
    /// An order before every other, so the rows of a group are together (`groups()`).
    pub group_order: Option<(String, bool)>,
    /// Leaves out the primary-key order that breaks ties (`defaultKeySort(false)`).
    pub no_key_tiebreak: bool,
    pub page: u64,
    /// Records per page; `0` lists every record.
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

/// An aggregate of a column (table summaries).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aggregate {
    Sum,
    Average,
    Count,
    Min,
    Max,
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
    /// The labels of related records by key, for a relationship select's chosen values.
    fn option_labels(&self, relation: &str, keys: Vec<Value>) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        let _ = (relation, keys);
        Box::pin(async { Ok(Vec::new()) })
    }
    /// An aggregate of a column over the records the query's constraints match (its page and
    /// order are ignored), per value of `group_by` when given: `(group value, aggregate)`
    /// pairs, one pair with a `null` group without grouping. Unsupported (no pairs) by default.
    fn aggregate(&self, query: ListQuery, function: Aggregate, column: String, group_by: Option<String>) -> BoxFuture<'_, laravel::Result<Vec<(Value, Value)>>> {
        let _ = (query, function, column, group_by);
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

/// How a column's stored value is read (Eloquent's `$casts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cast {
    /// `0`/`1` (SQLite) as `false`/`true`.
    Boolean,
    /// JSON text as an object or array (`meta`, `tags`).
    Json,
}

/// A database table as a [`DataSource`].
#[derive(Clone, Debug)]
pub struct TableSource {
    pub table: String,
    pub key: String,
    pub soft_deletes: bool,
    pub timestamps: bool,
    pub belongs_to: Vec<BelongsTo>,
    pub casts: Vec<(String, Cast)>,
}

impl TableSource {
    pub fn new(table: impl Into<String>) -> Self {
        Self { table: table.into(), key: "id".into(), soft_deletes: false, timestamps: true, belongs_to: Vec::new(), casts: Vec::new() }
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

    /// Reads a column as another type: `cast("is_published", Cast::Boolean)`.
    #[must_use]
    pub fn cast(mut self, column: &str, cast: Cast) -> Self {
        self.casts.push((column.to_owned(), cast));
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
                Constraint::Custom(change) => change(builder),
                other => builder.filter(self.condition(other)),
            };
        }

        builder
    }

    fn relation(&self, name: &str) -> Option<&BelongsTo> {
        self.belongs_to.iter().find(|candidate| candidate.name == name)
    }

    /// The SQL condition of a constraint on this table.
    fn condition(&self, constraint: &Constraint) -> db::Condition {
        // A relationship path: `author.name = ?` is `exists (… users.name = ?)`.
        if let Some((relation, inner)) = self.through_relation(constraint) {
            return self.has(relation, &[inner]);
        }

        match constraint {
            Constraint::Equals(column, value) => col(self.column(column)).eq(to_db(value)),
            Constraint::In(column, values) => col(self.column(column)).is_in(values.iter().map(to_db).collect::<Vec<_>>()),
            Constraint::Null(column) => col(self.column(column)).is_null(),
            Constraint::NotNull(column) => col(self.column(column)).is_not_null(),
            Constraint::Compare(column, operator, value) => compare(col(self.column(column)), *operator, value),
            Constraint::Search(columns, term) => db::any(columns.iter().map(|column| self.search_condition(column, term))),
            Constraint::All(constraints) => db::all(constraints.iter().map(|constraint| self.condition(constraint))),
            Constraint::Any(constraints) => db::any(constraints.iter().map(|constraint| self.condition(constraint))),
            Constraint::Not(constraint) => !self.condition(constraint),
            Constraint::Has(relation, constraints) => match self.relation(relation) {
                Some(relation) => self.has(relation, constraints),
                // An unknown relationship matches nothing rather than everything.
                None => db::any(Vec::<db::Condition>::new()),
            },
            Constraint::Keys(keys) => col(format!("{}.{}", self.table, self.key)).is_in(keys.iter().map(to_db).collect::<Vec<_>>()),
            Constraint::Custom(_) => db::all(Vec::<db::Condition>::new()),
        }
    }

    /// A constraint on one column of a `belongs_to` relationship, as that relationship and the
    /// constraint on the related table's column.
    fn through_relation(&self, constraint: &Constraint) -> Option<(&BelongsTo, Constraint)> {
        let column = match constraint {
            Constraint::Equals(column, _) | Constraint::In(column, _) | Constraint::Null(column) | Constraint::NotNull(column) | Constraint::Compare(column, _, _) => column,
            _ => return None,
        };
        let (relation, attribute) = column.split_once('.')?;
        let relation = self.relation(relation)?;
        let attribute = attribute.to_owned();
        let inner = match constraint {
            Constraint::Equals(_, value) => Constraint::Equals(attribute, value.clone()),
            Constraint::In(_, values) => Constraint::In(attribute, values.clone()),
            Constraint::Null(_) => Constraint::Null(attribute),
            Constraint::NotNull(_) => Constraint::NotNull(attribute),
            Constraint::Compare(_, operator, value) => Constraint::Compare(attribute, *operator, value.clone()),
            _ => return None,
        };

        Some((relation, inner))
    }

    /// `exists (select * from users where users.id = posts.author_id and …)`.
    fn has(&self, relation: &BelongsTo, constraints: &[Constraint]) -> db::Condition {
        let mut related = db::table(relation.table.as_str())
            .filter(col(format!("{}.{}", relation.table, relation.owner_key)).eq(col(format!("{}.{}", self.table, relation.foreign_key))));

        for constraint in constraints {
            related = related.filter(related_condition(&relation.table, constraint));
        }

        db::exists(related)
    }

    /// `title` → `posts.title`.
    fn column(&self, column: &str) -> String {
        if column.contains('.') { column.to_owned() } else { format!("{}.{column}", self.table) }
    }

    fn search_condition(&self, column: &str, term: &str) -> db::Condition {
        if let Some((relation, related_column)) = column.split_once('.')
            && let Some(relation) = self.relation(relation)
        {
            let related = db::table(relation.table.as_str())
                .filter(col(format!("{}.{}", relation.table, relation.owner_key)).eq(col(format!("{}.{}", self.table, relation.foreign_key))))
                .filter(col(format!("{}.{related_column}", relation.table)).contains(term));

            return db::exists(related);
        }

        col(self.column(column)).contains(term)
    }

    /// An order by a column, or by a `belongs_to` relationship's column through a correlated
    /// sub-select (`(select users.name from users where users.id = posts.author_id limit 1)`).
    fn order(&self, column: &str, descending: bool) -> db::Order {
        let related = column.split_once('.').and_then(|(relation, attribute)| Some((self.relation(relation)?, attribute)));
        let expression = match related {
            Some((relation, attribute)) => {
                let related = db::table(relation.table.as_str())
                    .select([format!("{}.{attribute}", relation.table)])
                    .filter(col(format!("{}.{}", relation.table, relation.owner_key)).eq(col(format!("{}.{}", self.table, relation.foreign_key))))
                    .limit(1);

                expr(related)
            }
            None => col(self.column(column)),
        };

        if descending { expression.desc() } else { expression.asc() }
    }

    fn ordered(&self, mut builder: db::Builder, query: &ListQuery) -> db::Builder {
        let key = format!("{}.{}", self.table, self.key);
        let mut ordered: Vec<String> = Vec::new();
        let mut last_descending = true;

        for (column, descending) in query.group_order.iter().chain(query.sort.iter()).chain(query.then_by.iter()) {
            builder = builder.order_by(self.order(column, *descending));
            ordered.push(self.column(column));
            last_descending = *descending;
        }

        if query.no_key_tiebreak || ordered.contains(&key) {
            return builder;
        }

        // The primary key breaks ties so pages never repeat or skip rows; alone it lists the
        // newest records first.
        let descending = ordered.is_empty() || last_descending;

        builder.order_by(if descending { col(key).desc() } else { col(key).asc() })
    }

    async fn load_relations(&self, records: &mut [Record], with: &[String]) -> laravel::Result<()> {
        for name in with {
            let Some(relation) = self.relation(name) else {
                continue;
            };

            let keys: Vec<Value> = records
                .iter()
                .filter_map(|record| record.attributes.get(&relation.foreign_key).cloned())
                .filter(|key| !key.is_null())
                .collect();

            let related: Vec<Map<String, Value>> = if keys.is_empty() {
                Vec::new()
            } else {
                let rows = db::table(relation.table.as_str())
                    .filter(col(relation.owner_key.as_str()).is_in(keys.iter().map(to_db).collect::<Vec<_>>()))
                    .into_query()
                    .select()
                    .await?;

                rows.iter().map(row_to_map).collect::<laravel::Result<_>>()?
            };

            for record in records.iter_mut() {
                let foreign = record.attributes.get(&relation.foreign_key).cloned().unwrap_or(Value::Null);
                let found = related.iter().find(|row| same(row.get(&relation.owner_key), &foreign)).cloned();

                record.attributes.insert(relation.name.clone(), found.map_or(Value::Null, Value::Object));
            }
        }

        Ok(())
    }

    fn record(&self, mut attributes: Map<String, Value>) -> Record {
        for (column, cast) in &self.casts {
            if let Some(value) = attributes.get_mut(column) {
                *value = apply_cast(value.take(), *cast);
            }
        }

        let key = attributes.get(&self.key).cloned().unwrap_or(Value::Null);

        Record::new(key, attributes)
    }
}

/// A constraint on a related table's own column (`users.name`).
fn related_condition(table: &str, constraint: &Constraint) -> db::Condition {
    let column = |name: &str| if name.contains('.') { name.to_owned() } else { format!("{table}.{name}") };

    match constraint {
        Constraint::Equals(name, value) => col(column(name)).eq(to_db(value)),
        Constraint::In(name, values) => col(column(name)).is_in(values.iter().map(to_db).collect::<Vec<_>>()),
        Constraint::Null(name) => col(column(name)).is_null(),
        Constraint::NotNull(name) => col(column(name)).is_not_null(),
        Constraint::Compare(name, operator, value) => compare(col(column(name)), *operator, value),
        Constraint::Search(names, term) => db::any(names.iter().map(|name| col(column(name)).contains(term))),
        Constraint::All(constraints) => db::all(constraints.iter().map(|constraint| related_condition(table, constraint))),
        Constraint::Any(constraints) => db::any(constraints.iter().map(|constraint| related_condition(table, constraint))),
        Constraint::Not(constraint) => !related_condition(table, constraint),
        // Nested relationships and keys are not followed from a related table.
        Constraint::Has(..) | Constraint::Keys(_) | Constraint::Custom(_) => db::all(Vec::<db::Condition>::new()),
    }
}

fn compare(column: db::Expr, operator: Operator, value: &Value) -> db::Condition {
    let value = to_db(value);

    match operator {
        Operator::NotEquals => column.ne(value),
        Operator::LessThan => column.lt(value),
        Operator::LessThanOrEquals => column.le(value),
        Operator::GreaterThan => column.gt(value),
        Operator::GreaterThanOrEquals => column.ge(value),
    }
}

fn apply_cast(value: Value, cast: Cast) -> Value {
    match (cast, value) {
        (_, Value::Null) => Value::Null,
        (Cast::Boolean, Value::Number(number)) => Value::Bool(number.as_f64().is_some_and(|number| number != 0.0)),
        (Cast::Boolean, Value::String(text)) => Value::Bool(!matches!(text.as_str(), "" | "0" | "false")),
        (Cast::Json, Value::String(text)) => serde_json::from_str(&text).unwrap_or(Value::String(text)),
        (_, other) => other,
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
    fn list(&self, query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>> {
        Box::pin(async move {
            let builder = self.apply(self.base(query.with_trashed), &query.constraints);
            let total = builder.count().await?;
            let mut builder = self.ordered(builder.select([format!("{}.*", self.table)]), &query);

            if query.per_page > 0 {
                let page = query.page.max(1);
                builder = builder.limit(query.per_page).offset((page - 1) * query.per_page);
            }

            let rows = builder.into_query().select().await?;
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
        let relation = self.relation(relation).cloned();

        Box::pin(async move {
            let Some(relation) = relation else { return Ok(Vec::new()) };
            let mut builder = db::table(relation.table.as_str());

            if let Some(term) = search.filter(|term| !term.trim().is_empty()) {
                builder = builder.filter(col(relation.title_column.as_str()).contains(term.trim()));
            }

            let mut builder = builder.order_by(col(relation.title_column.as_str()).asc());

            if limit > 0 {
                builder = builder.limit(limit);
            }

            let rows = builder.into_query().select().await?;

            rows.iter().map(|row| option_of(&relation, row)).collect()
        })
    }

    fn option_labels(&self, relation: &str, keys: Vec<Value>) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        let relation = self.relation(relation).cloned();

        Box::pin(async move {
            let Some(relation) = relation.filter(|_| !keys.is_empty()) else { return Ok(Vec::new()) };
            let rows = db::table(relation.table.as_str())
                .filter(col(relation.owner_key.as_str()).is_in(keys.iter().map(to_db).collect::<Vec<_>>()))
                .into_query()
                .select()
                .await?;

            rows.iter().map(|row| option_of(&relation, row)).collect()
        })
    }

    fn aggregate(&self, query: ListQuery, function: Aggregate, column: String, group_by: Option<String>) -> BoxFuture<'_, laravel::Result<Vec<(Value, Value)>>> {
        Box::pin(async move {
            let builder = self.apply(self.base(query.with_trashed), &query.constraints);
            let target = match function {
                Aggregate::Count => col("*").count(),
                Aggregate::Sum => col(self.column(&column)).sum(),
                Aggregate::Average => col(self.column(&column)).avg(),
                Aggregate::Min => col(self.column(&column)).min(),
                Aggregate::Max => col(self.column(&column)).max(),
            };

            let rows = match &group_by {
                Some(group) => {
                    builder
                        .select([col(self.column(group)).alias("alfakit_group"), target.alias("aggregate")])
                        .group_by([self.column(group)])
                        .into_query()
                        .select()
                        .await?
                }
                None => builder.select([target.alias("aggregate")]).into_query().select().await?,
            };

            rows.iter()
                .map(|row| {
                    let map = row_to_map(row)?;

                    Ok((map.get("alfakit_group").cloned().unwrap_or(Value::Null), map.get("aggregate").cloned().unwrap_or(Value::Null)))
                })
                .collect()
        })
    }
}

fn option_of(relation: &BelongsTo, row: &AnyRow) -> laravel::Result<(Value, String)> {
    let map = row_to_map(row)?;
    let label = match map.get(&relation.title_column) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };

    Ok((map.get(&relation.owner_key).cloned().unwrap_or(Value::Null), label))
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

fn values_of(attributes: &Map<String, Value>) -> Values {
    attributes.iter().fold(Values::new(), |values, (column, value)| values.set(column, to_db(value)))
}
