//! Has-many and belongs-to-many relationships of a [`TableSource`], and the source of one
//! parent's related records ([`RelatedSource`]). Every read and write is scoped to the parent:
//! a key of another parent's record is not found.

use std::sync::Arc;

use laravel::db::{self, Values, col};
use serde_json::{Map, Value};

use crate::record::Record;
use crate::source::{Aggregate, BoxFuture, Constraint, DataSource, ListQuery, Paginated, TableSource, row_to_map, to_db, values_of};

/// A relationship declared on a [`TableSource`].
#[derive(Clone, Debug)]
pub enum Relation {
    /// `comments` of a post: rows of `related` whose `foreign_key` is the post's key.
    #[allow(missing_docs)]
    HasMany { name: String, related: TableSource, foreign_key: String },
    /// `tags` of a post: rows of `related` linked through `pivot_table`.
    #[allow(missing_docs)]
    BelongsToMany { name: String, related: TableSource, pivot_table: String, foreign_pivot_key: String, related_pivot_key: String, title_column: String, pivot_columns: Vec<String> },
}

impl Relation {
    /// A has-many relationship.
    pub fn has_many(name: &str, related: TableSource, foreign_key: &str) -> Self {
        Self::HasMany { name: name.into(), related, foreign_key: foreign_key.into() }
    }

    /// A belongs-to-many relationship through a pivot table.
    pub fn belongs_to_many(name: &str, related: TableSource, pivot_table: &str, foreign_pivot_key: &str, related_pivot_key: &str, title_column: &str, pivot_columns: &[&str]) -> Self {
        Self::BelongsToMany {
            name: name.into(),
            related,
            pivot_table: pivot_table.into(),
            foreign_pivot_key: foreign_pivot_key.into(),
            related_pivot_key: related_pivot_key.into(),
            title_column: title_column.into(),
            pivot_columns: pivot_columns.iter().map(|column| (*column).to_owned()).collect(),
        }
    }

    /// The relationship's name.
    pub fn name(&self) -> &str {
        match self {
            Self::HasMany { name, .. } | Self::BelongsToMany { name, .. } => name,
        }
    }

    /// The related table.
    pub fn related(&self) -> &TableSource {
        match self {
            Self::HasMany { related, .. } | Self::BelongsToMany { related, .. } => related,
        }
    }
}

/// The related records of one parent record.
pub struct RelatedSource {
    relation: Relation,
    parent: Value,
}

impl RelatedSource {
    /// The related records of the parent record `parent`.
    pub fn new(relation: Relation, parent: Value) -> Self {
        Self { relation, parent }
    }

    /// The condition that keeps a list to the parent's records.
    fn scope(&self) -> Constraint {
        match &self.relation {
            Relation::HasMany { foreign_key, .. } => Constraint::Equals(foreign_key.clone(), self.parent.clone()),
            Relation::BelongsToMany { related, pivot_table, foreign_pivot_key, related_pivot_key, .. } => {
                let key = format!("{}.{}", related.table, related.key);
                let pivot = (pivot_table.clone(), foreign_pivot_key.clone(), related_pivot_key.clone());
                let parent = self.parent.clone();

                Constraint::Custom(Arc::new(move |builder| {
                    let linked = db::table(pivot.0.as_str()).select([pivot.2.as_str()]).filter(col(pivot.1.as_str()).eq(to_db(&parent)));

                    builder.filter(col(key.clone()).is_in(linked))
                }))
            }
        }
    }

    /// Whether a related record belongs to the parent.
    async fn owns(&self, record: &Record) -> laravel::Result<bool> {
        Ok(match &self.relation {
            Relation::HasMany { foreign_key, .. } => record.get(foreign_key).is_some_and(|key| same_key(key, &self.parent)),
            Relation::BelongsToMany { pivot_table, foreign_pivot_key, related_pivot_key, .. } => {
                db::table(pivot_table.as_str()).filter(col(foreign_pivot_key.as_str()).eq(to_db(&self.parent))).filter(col(related_pivot_key.as_str()).eq(to_db(&record.key))).count().await? > 0
            }
        })
    }

    /// Belongs-to-many: the pivot columns of the listed records, merged into their attributes.
    async fn load_pivot(&self, records: &mut [Record]) -> laravel::Result<()> {
        let Relation::BelongsToMany { pivot_table, foreign_pivot_key, related_pivot_key, pivot_columns, .. } = &self.relation else {
            return Ok(());
        };

        if pivot_columns.is_empty() || records.is_empty() {
            return Ok(());
        }

        let keys: Vec<_> = records.iter().map(|record| to_db(&record.key)).collect();
        let rows = db::table(pivot_table.as_str()).filter(col(foreign_pivot_key.as_str()).eq(to_db(&self.parent))).filter(col(related_pivot_key.as_str()).is_in(keys)).into_query().select().await?;
        let rows: Vec<Map<String, Value>> = rows.iter().map(row_to_map).collect::<laravel::Result<_>>()?;

        for record in records.iter_mut() {
            let Some(row) = rows.iter().find(|row| row.get(related_pivot_key).is_some_and(|key| same_key(key, &record.key))) else { continue };
            let mut pivot = Map::new();

            for column in pivot_columns {
                let value = row.get(column).cloned().unwrap_or(Value::Null);

                pivot.insert(column.clone(), value.clone());
                record.attributes.entry(column.clone()).or_insert(value);
            }

            record.attributes.insert("pivot".into(), Value::Object(pivot));
        }

        Ok(())
    }

    /// The attributes of the related table (pivot columns and the foreign key left out).
    fn own_attributes(&self, mut attributes: Map<String, Value>) -> (Map<String, Value>, Map<String, Value>) {
        let mut pivot = Map::new();

        match &self.relation {
            Relation::HasMany { foreign_key, .. } => {
                attributes.remove(foreign_key);
            }
            Relation::BelongsToMany { pivot_columns, .. } => {
                for column in pivot_columns {
                    if let Some(value) = attributes.remove(column) {
                        pivot.insert(column.clone(), value);
                    }
                }
            }
        }

        (attributes, pivot)
    }

    async fn find_owned(&self, key: &Value) -> laravel::Result<Option<Record>> {
        let Some(record) = self.relation.related().find(key.clone(), Vec::new()).await? else { return Ok(None) };

        Ok(if self.owns(&record).await? { Some(record) } else { None })
    }
}

/// `1` and `"1"` are the same key.
fn same_key(left: &Value, right: &Value) -> bool {
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };

    text(left) == text(right)
}

impl DataSource for RelatedSource {
    fn list(&self, mut query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>> {
        Box::pin(async move {
            query.constraints.push(self.scope());

            let mut page = self.relation.related().list(query).await?;

            self.load_pivot(&mut page.records).await?;

            Ok(page)
        })
    }

    fn find(&self, key: Value, with: Vec<String>) -> BoxFuture<'_, laravel::Result<Option<Record>>> {
        Box::pin(async move {
            let Some(mut record) = self.relation.related().find(key, with).await? else { return Ok(None) };

            if !self.owns(&record).await? {
                return Ok(None);
            }

            self.load_pivot(std::slice::from_mut(&mut record)).await?;

            Ok(Some(record))
        })
    }

    fn create(&self, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<Value>> {
        Box::pin(async move {
            let (mut attributes, pivot) = self.own_attributes(attributes);

            match &self.relation {
                Relation::HasMany { related, foreign_key, .. } => {
                    attributes.insert(foreign_key.clone(), self.parent.clone());

                    related.create(attributes).await
                }
                Relation::BelongsToMany { related, .. } => {
                    let key = related.create(attributes).await?;

                    self.attach(key.clone(), pivot).await?;

                    Ok(key)
                }
            }
        })
    }

    fn update(&self, key: Value, attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            self.find_owned(&key).await?.ok_or_else(|| laravel::abort(404))?;

            let (attributes, pivot) = self.own_attributes(attributes);

            if !attributes.is_empty() {
                self.relation.related().update(key.clone(), attributes).await?;
            }

            if let Relation::BelongsToMany { pivot_table, foreign_pivot_key, related_pivot_key, .. } = &self.relation
                && !pivot.is_empty()
            {
                db::table(pivot_table.as_str())
                    .filter(col(foreign_pivot_key.as_str()).eq(to_db(&self.parent)))
                    .filter(col(related_pivot_key.as_str()).eq(to_db(&key)))
                    .update(values_of(&pivot))
                    .await?;
            }

            Ok(())
        })
    }

    fn delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            self.find_owned(&key).await?.ok_or_else(|| laravel::abort(404))?;

            if matches!(self.relation, Relation::BelongsToMany { .. }) {
                self.detach(key.clone()).await?;
            }

            self.relation.related().delete(key).await
        })
    }

    fn soft_deletes(&self) -> bool {
        self.relation.related().soft_deletes
    }

    fn attach(&self, key: Value, pivot: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            let Relation::BelongsToMany { related, pivot_table, foreign_pivot_key, related_pivot_key, pivot_columns, .. } = &self.relation else {
                return Err(laravel::abort(405));
            };

            // Only an existing record that is not attached yet.
            let record = related.find(key.clone(), Vec::new()).await?.ok_or_else(|| laravel::abort(404))?;

            if self.owns(&record).await? {
                return Ok(());
            }

            let mut values = Values::new().set(foreign_pivot_key, to_db(&self.parent)).set(related_pivot_key, to_db(&record.key));

            for column in pivot_columns {
                if let Some(value) = pivot.get(column) {
                    values = values.set(column, to_db(value));
                }
            }

            db::table(pivot_table.as_str()).insert(values).await?;

            Ok(())
        })
    }

    fn detach(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            let Relation::BelongsToMany { pivot_table, foreign_pivot_key, related_pivot_key, .. } = &self.relation else {
                return Err(laravel::abort(405));
            };

            db::table(pivot_table.as_str()).filter(col(foreign_pivot_key.as_str()).eq(to_db(&self.parent))).filter(col(related_pivot_key.as_str()).eq(to_db(&key))).delete().await?;

            Ok(())
        })
    }

    fn associate(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            let Relation::HasMany { related, foreign_key, .. } = &self.relation else {
                return Err(laravel::abort(405));
            };

            // Only an existing record of the related table.
            related.find(key.clone(), Vec::new()).await?.ok_or_else(|| laravel::abort(404))?;

            db::table(related.table.as_str()).filter(col(format!("{}.{}", related.table, related.key)).eq(to_db(&key))).update(Values::new().set(foreign_key.as_str(), to_db(&self.parent))).await?;

            Ok(())
        })
    }

    fn dissociate(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            let Relation::HasMany { related, foreign_key, .. } = &self.relation else {
                return Err(laravel::abort(405));
            };

            // Only the parent's own records.
            db::table(related.table.as_str())
                .filter(col(format!("{}.{}", related.table, related.key)).eq(to_db(&key)))
                .filter(col(foreign_key.as_str()).eq(to_db(&self.parent)))
                .update(Values::new().set(foreign_key.as_str(), db::Value::Text(None)))
                .await?;

            Ok(())
        })
    }

    fn options(&self, relation: &str, search: Option<String>, limit: u64) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        self.relation.related().options(relation, search, limit)
    }

    fn option_labels(&self, relation: &str, keys: Vec<Value>) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        self.relation.related().option_labels(relation, keys)
    }

    fn aggregate(&self, mut query: ListQuery, function: crate::source::Aggregate, column: String, group_by: Option<String>) -> BoxFuture<'_, laravel::Result<Vec<(Value, Value)>>> {
        query.constraints.push(self.scope());

        self.relation.related().aggregate(query, function, column, group_by)
    }

    fn attachable(&self, search: Option<String>, limit: u64) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        Box::pin(async move {
            let Relation::BelongsToMany { related, pivot_table, foreign_pivot_key, related_pivot_key, title_column, .. } = &self.relation else {
                return Ok(Vec::new());
            };
            let linked = db::table(pivot_table.as_str()).select([related_pivot_key.as_str()]).filter(col(foreign_pivot_key.as_str()).eq(to_db(&self.parent)));
            let mut builder = db::table(related.table.as_str()).filter(col(format!("{}.{}", related.table, related.key)).is_not_in(linked));

            if related.soft_deletes {
                builder = builder.filter(col(format!("{}.deleted_at", related.table)).is_null());
            }

            if let Some(term) = search.filter(|term| !term.trim().is_empty()) {
                builder = builder.filter(crate::source::contains(col(title_column.as_str()), term.trim()));
            }

            let rows = builder.order_by(col(title_column.as_str()).asc()).limit(limit).into_query().select().await?;

            rows.iter()
                .map(|row| {
                    let map = row_to_map(row)?;
                    let label = match map.get(title_column) {
                        Some(Value::String(text)) => text.clone(),
                        Some(other) => other.to_string(),
                        None => String::new(),
                    };

                    Ok((map.get(&related.key).cloned().unwrap_or(Value::Null), label))
                })
                .collect()
        })
    }

    fn associable(&self, title_column: Option<String>, search: Option<String>, limit: u64) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        Box::pin(async move {
            let Relation::HasMany { related, foreign_key, .. } = &self.relation else {
                return Ok(Vec::new());
            };
            let title = title_column.filter(|column| !column.is_empty()).unwrap_or_else(|| related.key.clone());
            let mut builder = db::table(related.table.as_str()).filter(col(format!("{}.{foreign_key}", related.table)).is_null());

            if related.soft_deletes {
                builder = builder.filter(col(format!("{}.deleted_at", related.table)).is_null());
            }

            if let Some(term) = search.filter(|term| !term.trim().is_empty()) {
                builder = builder.filter(crate::source::contains(col(format!("{}.{title}", related.table)), term.trim()));
            }

            let rows = builder.order_by(col(format!("{}.{title}", related.table)).asc()).limit(limit).into_query().select().await?;

            rows.iter()
                .map(|row| {
                    let map = row_to_map(row)?;
                    let label = match map.get(&title) {
                        Some(Value::String(text)) => text.clone(),
                        Some(Value::Null) | None => String::new(),
                        Some(other) => other.to_string(),
                    };

                    Ok((map.get(&related.key).cloned().unwrap_or(Value::Null), label))
                })
                .collect()
        })
    }
}

/// A nested resource's records: the child resource's own source (its relationships, casts and
/// soft deletes) kept to one parent record by the has-many foreign key, as PHP reads a nested
/// resource through the parent's relationship with the child's model. Linking and unlinking go
/// through the parent's relationship.
pub(crate) struct NestedSource {
    own: Arc<dyn DataSource>,
    relationship: Arc<dyn DataSource>,
    foreign_key: String,
    parent: Value,
}

impl NestedSource {
    pub(crate) fn new(own: Arc<dyn DataSource>, relationship: Arc<dyn DataSource>, foreign_key: String, parent: Value) -> Self {
        Self { own, relationship, foreign_key, parent }
    }

    fn scoped(&self, mut query: ListQuery) -> ListQuery {
        query.constraints.push(Constraint::Equals(self.foreign_key.clone(), self.parent.clone()));
        query
    }

    fn owns(&self, record: &Record) -> bool {
        record.get(&self.foreign_key).is_some_and(|key| same_key(key, &self.parent))
    }

    async fn owned(&self, key: &Value) -> laravel::Result<()> {
        match self.own.find(key.clone(), Vec::new()).await? {
            Some(record) if self.owns(&record) => Ok(()),
            _ => Err(laravel::abort(404)),
        }
    }
}

impl DataSource for NestedSource {
    fn list(&self, query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>> {
        self.own.list(self.scoped(query))
    }

    fn find(&self, key: Value, with: Vec<String>) -> BoxFuture<'_, laravel::Result<Option<Record>>> {
        Box::pin(async move { Ok(self.own.find(key, with).await?.filter(|record| self.owns(record))) })
    }

    fn create(&self, mut attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<Value>> {
        attributes.insert(self.foreign_key.clone(), self.parent.clone());
        self.own.create(attributes)
    }

    fn update(&self, key: Value, mut attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            self.owned(&key).await?;
            // A record stays under its parent.
            attributes.remove(&self.foreign_key);

            if attributes.is_empty() { Ok(()) } else { self.own.update(key, attributes).await }
        })
    }

    fn delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            self.owned(&key).await?;
            self.own.delete(key).await
        })
    }

    fn soft_deletes(&self) -> bool {
        self.own.soft_deletes()
    }

    fn restore(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            self.owned(&key).await?;
            self.own.restore(key).await
        })
    }

    fn force_delete(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async move {
            self.owned(&key).await?;
            self.own.force_delete(key).await
        })
    }

    fn options(&self, relation: &str, search: Option<String>, limit: u64) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        self.own.options(relation, search, limit)
    }

    fn related(&self, relation: &str, parent: &Value) -> Option<Arc<dyn DataSource>> {
        self.own.related(relation, parent)
    }

    fn relationship_kind(&self, relation: &str) -> Option<crate::actions::RelationshipKind> {
        self.own.relationship_kind(relation)
    }

    fn has_many_foreign_key(&self, relation: &str) -> Option<String> {
        self.own.has_many_foreign_key(relation)
    }

    fn option_labels(&self, relation: &str, keys: Vec<Value>) -> BoxFuture<'_, laravel::Result<Vec<(Value, String)>>> {
        self.own.option_labels(relation, keys)
    }

    fn aggregate(&self, query: ListQuery, function: Aggregate, column: String, group_by: Option<String>) -> BoxFuture<'_, laravel::Result<Vec<(Value, Value)>>> {
        self.own.aggregate(self.scoped(query), function, column, group_by)
    }

    fn associate(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        self.relationship.associate(key)
    }

    fn dissociate(&self, key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        self.relationship.dissociate(key)
    }
}
