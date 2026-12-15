//! Reading a table's columns and turning them into a resource's form fields, table columns and
//! data source: the port of the PHP generator's `ModelInspector` and `ResourceCodeBuilder`.
//!
//! Each column gets a [`Kind`] from its database type and name; the kind decides the code.
//! Laravel Rust has no model casts or enums to read, so `enum` columns are plain strings here.
//!
//! The fields, columns, filters and entries follow the PHP generator's, except the date range
//! filter; image uploads go to the public disk, which the image column and entry read.

use laravel::db;
use laravel::str::Str;

/// Columns no generated form edits.
pub const SKIPPED: [&str; 5] = ["created_at", "updated_at", "deleted_at", "remember_token", "email_verified_at"];

/// Title attributes tried, in order, for relationship selects and record titles.
pub const TITLE_ATTRIBUTES: [&str; 8] = ["name", "title", "label", "full_name", "email", "subject", "slug", "code"];

/// What a column is, for the code it gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The primary key: never a field.
    Key,
    /// A foreign key with a related table: a relationship select.
    Relation,
    /// `boolean`, `tinyint(1)`, or `tinyint` named `is_…`/`has_…`.
    Boolean,
    /// `json`, `jsonb`.
    Json,
    /// A text column named `body`, `content`, `…_html`.
    RichText,
    /// Any other text column.
    Text,
    /// `date`.
    Date,
    /// `datetime`, `timestamp`.
    DateTime,
    /// `time`.
    Time,
    /// Integer types.
    Integer,
    /// Decimal and floating point types.
    Decimal,
    /// A string named `password`.
    Password,
    /// A string whose name contains `email`.
    Email,
    /// A string named like an image (`avatar`, `photo`, `logo`…).
    Image,
    /// A string whose name contains `color`/`colour`.
    Color,
    /// A string named `…_url`, `website`, `…_link`.
    Url,
    /// Any other string.
    String,
}

impl Kind {
    /// The name the PHP generator uses (shown in the command's output).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Relation => "relation",
            Self::Boolean => "boolean",
            Self::Json => "json",
            Self::RichText => "richtext",
            Self::Text => "text",
            Self::Date => "date",
            Self::DateTime => "datetime",
            Self::Time => "time",
            Self::Integer => "integer",
            Self::Decimal => "decimal",
            Self::Password => "password",
            Self::Email => "email",
            Self::Image => "image",
            Self::Color => "color",
            Self::Url => "url",
            Self::String => "string",
        }
    }
}

/// A column's literal default, as a generated field's `.default(…)` takes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// `true`, `false`.
    Bool(bool),
    /// `0`, `42`.
    Int(i64),
    /// `1.5`.
    Float(f64),
    /// `'draft'`.
    Str(String),
}

/// A `belongs to` relationship guessed from a foreign key: `user_id` → `user` on `users`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relation {
    /// The relationship: `user`.
    pub name: String,
    /// The related table: `users`.
    pub table: String,
    /// The related table's key: `id`.
    pub owner_key: String,
    /// The related column that names a record: `name`, else the key.
    pub title: String,
}

/// A column and what the generator makes of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnInfo {
    /// The column's name.
    pub name: String,
    /// The database type, lower case (`varchar(255)`, `tinyint(1)`).
    pub type_name: String,
    /// What the generator makes of it.
    pub kind: Kind,
    /// Whether it allows NULL (a required field when it doesn't).
    pub nullable: bool,
    /// The length in the type (`varchar(120)`), for `max_length`.
    pub length: Option<u32>,
    /// Whether a single-column unique index covers it.
    pub unique: bool,
    /// The relationship of a foreign key.
    pub relation: Option<Relation>,
    /// Its literal default, for the field's `default`.
    pub default: Option<Literal>,
}

/// A table as the generator sees it.
#[derive(Clone, Debug)]
pub struct TableInfo {
    /// The table's name.
    pub table: String,
    /// Its primary key column.
    pub key: String,
    /// Its columns, in order.
    pub columns: Vec<ColumnInfo>,
}

impl TableInfo {
    /// Whether the table has the column.
    pub fn has(&self, name: &str) -> bool {
        self.columns.iter().any(|column| column.name == name)
    }

    /// The column named `name`.
    pub fn column(&self, name: &str) -> Option<&ColumnInfo> {
        self.columns.iter().find(|column| column.name == name)
    }

    /// The column that names a record: `name`, `title`, `email`… if the table has one.
    pub fn title_attribute(&self) -> Option<&str> {
        TITLE_ATTRIBUTES.into_iter().find(|attribute| self.has(attribute))
    }

    /// Whether it has `deleted_at`.
    pub fn soft_deletes(&self) -> bool {
        self.has("deleted_at")
    }

    /// Whether it has `created_at` and `updated_at`.
    pub fn timestamps(&self) -> bool {
        self.has("created_at") && self.has("updated_at")
    }
}

/// Reads a table from the default connection. `Ok(None)` when it doesn't exist.
pub async fn inspect(table: &str) -> laravel::Result<Option<TableInfo>> {
    let connection = db::default_connection()?;

    if !connection.schema().has_table(table).await? {
        return Ok(None);
    }

    let columns = connection.schema().columns(table).await?;
    let indexes = connection.schema().indexes(table).await?;
    let foreign_keys = connection.schema().foreign_keys(table).await?;

    let key = indexes.iter().find(|index| index.primary && index.columns.len() == 1).map(|index| index.columns[0].clone()).unwrap_or_else(|| "id".to_owned());
    let unique: Vec<&str> = indexes.iter().filter(|index| index.unique && !index.primary && index.columns.len() == 1).map(|index| index.columns[0].as_str()).collect();

    let json_checked = mariadb_json_columns(&connection, table).await;
    let mut infos = Vec::new();

    for column in columns {
        let name = column.name.clone();
        let mut type_name = column.type_name.to_lowercase();

        // MariaDB's `json` is `longtext` with a `json_valid()` check.
        if type_name == "longtext" && json_checked.contains(&name) {
            type_name = "json".to_owned();
        }
        let foreign = foreign_keys.iter().find(|foreign| foreign.columns.len() == 1 && foreign.columns[0] == name);
        let relation = if name == key {
            None
        } else if let Some(foreign) = foreign {
            let owner_key = foreign.foreign_columns.first().cloned().unwrap_or_else(|| "id".to_owned());
            Some(relation_for(&name, &foreign.foreign_table, owner_key).await?)
        } else if let Some(stem) = name.strip_suffix("_id")
            && !stem.is_empty()
            && connection.schema().has_table(stem.plural()).await?
        {
            // A foreign key without a constraint: guess the table from the name.
            Some(relation_for(&name, &stem.plural(), "id".to_owned()).await?)
        } else {
            None
        };

        let kind = if name == key { Kind::Key } else { kind(&name, &type_name, relation.is_some()) };

        infos.push(ColumnInfo {
            default: column.default.as_deref().and_then(|raw| default_value(raw, kind)),
            length: length(&type_name),
            unique: unique.contains(&name.as_str()),
            nullable: column.nullable,
            relation,
            kind,
            type_name,
            name,
        });
    }

    Ok(Some(TableInfo { table: table.to_owned(), key, columns: infos }))
}

/// The columns of a MariaDB table that a `json_valid(…)` check constraint guards: MariaDB
/// creates `json` columns as `longtext` with that check. Empty on other databases.
async fn mariadb_json_columns(connection: &db::Connection, table: &str) -> Vec<String> {
    if !matches!(connection.driver(), db::Driver::MySql | db::Driver::MariaDb) {
        return Vec::new();
    }

    let checks: Vec<(String,)> = connection
        .query("select check_clause from information_schema.check_constraints where constraint_schema = database() and table_name = ?")
        .bind(table.to_owned())
        .select_as()
        .await
        .unwrap_or_default();

    checks
        .into_iter()
        .filter_map(|(clause,)| {
            let clause = clause.to_lowercase();
            let inner = clause.trim().strip_prefix("json_valid(")?.strip_suffix(')')?;

            Some(inner.trim().trim_matches('`').to_owned())
        })
        .collect()
}

async fn relation_for(column: &str, table: &str, owner_key: String) -> laravel::Result<Relation> {
    let related = db::default_connection()?.schema().columns(table).await?;
    let title = TITLE_ATTRIBUTES.into_iter().find(|attribute| related.iter().any(|candidate| candidate.name == *attribute)).map_or_else(|| owner_key.clone(), str::to_owned);
    let name = column.strip_suffix("_id").unwrap_or(column).to_owned();

    Ok(Relation { name, table: table.to_owned(), owner_key, title })
}

/// The base type of a database type: `varchar(255)` → `varchar`, `timestamp(0) without time
/// zone` → `timestamp without time zone`, `int unsigned` → `int`.
fn base_type(type_name: &str) -> String {
    let mut base = String::new();
    let mut depth = 0;

    for c in type_name.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => base.push(c),
            _ => {}
        }
    }

    let base = base.split_whitespace().filter(|word| !matches!(*word, "unsigned" | "signed" | "zerofill")).collect::<Vec<_>>().join(" ");

    match base.as_str() {
        "timestamp without time zone" => "timestamp".to_owned(),
        "timestamp with time zone" => "timestamptz".to_owned(),
        "time without time zone" => "time".to_owned(),
        "time with time zone" => "timetz".to_owned(),
        "character varying" => "varchar".to_owned(),
        "double precision" => "double".to_owned(),
        _ => base,
    }
}

/// The length in a type such as `varchar(120)`.
fn length(type_name: &str) -> Option<u32> {
    let start = type_name.find('(')?;
    let end = type_name[start..].find(')')? + start;

    type_name[start + 1..end].trim().parse().ok()
}

fn ends_with_word(name: &str, words: &[&str]) -> bool {
    words.iter().any(|word| name == *word || name.ends_with(&format!("_{word}")))
}

/// The kind of a column (`ModelInspector::kind` in PHP, without casts and enums).
pub fn kind(name: &str, type_name: &str, relation: bool) -> Kind {
    let raw = type_name.to_lowercase();
    let base = base_type(&raw);
    let boolean_name = name.starts_with("is_") || name.starts_with("has_");

    if relation {
        return Kind::Relation;
    }

    match base.as_str() {
        "boolean" | "bool" => return Kind::Boolean,
        // MySQL's and SQLite's boolean.
        "tinyint" if raw.contains("(1)") || boolean_name => return Kind::Boolean,
        "json" | "jsonb" => return Kind::Json,
        "text" | "longtext" | "mediumtext" | "tinytext" => {
            return if ends_with_word(name, &["body", "content", "description_html", "html"]) { Kind::RichText } else { Kind::Text };
        }
        "date" => return Kind::Date,
        "datetime" | "timestamp" | "timestamptz" | "datetimetz" => return Kind::DateTime,
        "time" | "timetz" => return Kind::Time,
        "integer" | "int" | "bigint" | "smallint" | "int4" | "int8" | "int2" | "mediumint" | "tinyint" => return Kind::Integer,
        "decimal" | "numeric" | "float" | "double" | "real" | "float8" | "float4" | "money" => return Kind::Decimal,
        _ => {}
    }

    if name == "password" {
        Kind::Password
    } else if name.contains("email") {
        Kind::Email
    } else if ["image", "avatar", "photo", "logo", "thumbnail"].iter().any(|word| name.contains(word)) {
        Kind::Image
    } else if name.contains("color") || name.contains("colour") {
        Kind::Color
    } else if ends_with_word(name, &["url", "website", "link"]) {
        Kind::Url
    } else {
        Kind::String
    }
}

/// A column's literal default as the database reports it, for kinds whose fields take one
/// (`ModelInspector::defaultValue` in PHP). `None` for expressions such as `CURRENT_TIMESTAMP`.
pub fn default_value(raw: &str, kind: Kind) -> Option<Literal> {
    if matches!(kind, Kind::Key | Kind::Relation | Kind::Json | Kind::Date | Kind::DateTime | Kind::Time | Kind::Password | Kind::Image) {
        return None;
    }

    let mut value = raw.trim().to_owned();

    // PostgreSQL casts (`'draft'::character varying`).
    if let Some(index) = value.rfind("::")
        && value[index + 2..].chars().all(|c| c.is_alphanumeric() || c.is_whitespace() || matches!(c, '_' | '[' | ']' | '"'))
    {
        value.truncate(index);
    }

    // Wrapping parentheses (SQLite, SQL Server).
    while value.starts_with('(') && value.ends_with(')') {
        value = value[1..value.len() - 1].trim().to_owned();
    }

    let quoted = value.strip_prefix('N').unwrap_or(&value);
    let literal = if quoted.len() >= 2 && quoted.starts_with('\'') && quoted.ends_with('\'') {
        quoted[1..quoted.len() - 1].replace("''", "'")
    } else if value.is_empty() || value.eq_ignore_ascii_case("null") {
        return None;
    } else if value.parse::<f64>().is_ok() || value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("false") {
        value.clone()
    } else if value.contains('(') || value.contains(')') || is_expression(&value) {
        return None;
    } else {
        // MySQL reports string defaults without quotes.
        value.clone()
    };

    match kind {
        Kind::Boolean => match literal.to_lowercase().as_str() {
            "1" | "true" | "t" | "yes" | "on" | "b'1'" => Some(Literal::Bool(true)),
            "0" | "false" | "f" | "no" | "off" | "b'0'" => Some(Literal::Bool(false)),
            _ => None,
        },
        Kind::Integer => literal.parse::<i64>().ok().map(Literal::Int),
        Kind::Decimal => {
            if literal.contains('.') || literal.to_lowercase().contains('e') {
                literal.parse::<f64>().ok().map(Literal::Float)
            } else {
                literal.parse::<i64>().ok().map(Literal::Int)
            }
        }
        _ if literal.is_empty() => None,
        _ => Some(Literal::Str(literal)),
    }
}

fn is_expression(value: &str) -> bool {
    matches!(value.to_lowercase().as_str(), "current_timestamp" | "current_date" | "current_time" | "current_user" | "localtime" | "localtimestamp" | "now" | "sysdate" | "uuid")
}

// ---------------------------------------------------------------- code

/// The columns a generated form edits by default.
pub fn default_form_columns(info: &TableInfo) -> Vec<&ColumnInfo> {
    info.columns.iter().filter(|column| !matches!(column.kind, Kind::Key | Kind::Password) && !SKIPPED.contains(&column.name.as_str())).collect()
}

/// The columns a generated table lists by default: everything short, and when it was created
/// and last updated (hidden until toggled).
pub fn default_table_columns(info: &TableInfo) -> Vec<&ColumnInfo> {
    let mut columns: Vec<&ColumnInfo> = info
        .columns
        .iter()
        .filter(|column| !matches!(column.kind, Kind::Key | Kind::Password | Kind::Text | Kind::RichText | Kind::Json))
        .filter(|column| !["remember_token", "deleted_at", "email_verified_at"].contains(&column.name.as_str()))
        .collect();

    // A table whose only short columns are foreign keys and timestamps, like a comment's
    // `post_id` and `body`, would list empty rows: show its text first.
    let visible = columns.iter().any(|column| !["created_at", "updated_at"].contains(&column.name.as_str()) && column.kind != Kind::Relation && !column.name.ends_with("_id"));

    if !visible && let Some(text) = info.columns.iter().find(|column| matches!(column.kind, Kind::Text | Kind::RichText)) {
        columns.insert(0, text);
    }

    columns
}

fn literal(value: &Literal) -> String {
    match value {
        Literal::Bool(value) => value.to_string(),
        Literal::Int(value) => value.to_string(),
        Literal::Float(value) => format!("{value:?}"),
        Literal::Str(value) => format!("{value:?}"),
    }
}

/// The form field of a column, as the PHP generator writes it:
/// `TextInput::make("title").max_length(120).required()`.
pub fn form_field(column: &ColumnInfo) -> String {
    form_field_in(column, None)
}

/// [`form_field`] for a column of `table` on a resource's create and edit pages: a text,
/// email or URL column with a single-column unique index also gets
/// `.unique("<table>", "<column>")` (the edited record is ignored), as PHP's
/// `unique(ignoreRecord: true)`.
pub fn form_field_in(column: &ColumnInfo, table: Option<&str>) -> String {
    let unique = match table {
        Some(table) if column.unique && matches!(column.kind, Kind::String | Kind::Email | Kind::Url) => format!(".unique({table:?}, {:?})", column.name),
        _ => String::new(),
    };
    let name = format!("{:?}", column.name);
    let required = if column.nullable { "" } else { ".required()" };
    let max = format!(".max_length({})", column.length.unwrap_or(255));
    let default = column.default.as_ref().filter(|value| **value != Literal::Bool(false)).map(|value| format!(".default({})", literal(value))).unwrap_or_default();

    let field = match column.kind {
        Kind::Relation => {
            let relation = column.relation.as_ref().map_or_else(|| column.name.trim_end_matches("_id").to_owned(), |relation| relation.name.clone());
            format!("Select::make({name}).relationship({relation:?}).searchable().preload(){required}")
        }
        Kind::Boolean => format!("Toggle::make({name})"),
        Kind::RichText => format!("RichEditor::make({name}).column_span_full(){required}"),
        Kind::Text => format!("Textarea::make({name}).column_span_full(){required}"),
        Kind::Json => format!("KeyValue::make({name}).column_span_full()"),
        Kind::Date => format!("DatePicker::make({name}){required}"),
        Kind::DateTime => format!("DateTimePicker::make({name}){required}"),
        Kind::Time => format!("TimePicker::make({name}){required}"),
        Kind::Integer => format!("TextInput::make({name}).integer(){required}"),
        Kind::Decimal => format!("TextInput::make({name}).numeric(){required}"),
        Kind::Email => format!("TextInput::make({name}).email(){max}{required}{unique}"),
        Kind::Password => format!("TextInput::make({name}).password().revealable(){required}"),
        // On the public disk, served under /storage, where ImageColumn and ImageEntry read it.
        Kind::Image => format!("FileUpload::make({name}).image().disk(\"public\"){required}"),
        Kind::Color => format!("ColorPicker::make({name}){required}"),
        Kind::Url => format!("TextInput::make({name}).url(){max}{required}{unique}"),
        Kind::Key | Kind::String => format!("TextInput::make({name}){max}{required}{unique}"),
    };

    format!("{field}{default}")
}

/// The fields of [`crate::forms`] that the prelude leaves out, as the `use` line generated
/// code needs for them (empty when it uses none).
pub fn imports(code: &str) -> String {
    // A whole name: `DateTimePicker::make(` doesn't use `TimePicker`.
    let uses = |field: &str| code.match_indices(&format!("{field}::make(")).any(|(at, _)| !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
    let used: Vec<&str> = ["ColorPicker", "DatePicker", "DateTimePicker", "FileUpload", "KeyValue", "RichEditor", "TimePicker"].into_iter().filter(|field| uses(field)).collect();

    match used.as_slice() {
        [] => String::new(),
        [field] => format!("use alfakit::forms::{field};\n"),
        fields => format!("use alfakit::forms::{{{}}};\n", fields.join(", ")),
    }
}

/// The table column of a column: `TextColumn::make("title").searchable().sortable()`.
pub fn table_column(column: &ColumnInfo) -> String {
    let name = format!("{:?}", column.name);

    match column.kind {
        Kind::Relation => match &column.relation {
            Some(relation) => format!("TextColumn::make({:?}).searchable().sortable()", format!("{}.{}", relation.name, relation.title)),
            None => format!("TextColumn::make({name})"),
        },
        Kind::Boolean => format!("IconColumn::make({name}).boolean()"),
        Kind::Text => format!("TextColumn::make({name}).limit(50)"),
        // Listed as plain text: the stored HTML's tags would show otherwise.
        Kind::RichText => format!("TextColumn::make({name}).format_state_using(|cell| alfakit::html::strip_tags(&cell.text()).into()).limit(50)"),
        Kind::Json | Kind::Password => format!("TextColumn::make({name}).toggled_hidden_by_default()"),
        Kind::Date => format!("TextColumn::make({name}).date().sortable()"),
        Kind::DateTime if ["created_at", "updated_at"].contains(&column.name.as_str()) => format!("TextColumn::make({name}).date_time().sortable().toggled_hidden_by_default()"),
        Kind::DateTime => format!("TextColumn::make({name}).date_time().sortable()"),
        Kind::Integer | Kind::Decimal => format!("TextColumn::make({name}).numeric().sortable()"),
        Kind::Image => format!("ImageColumn::make({name})"),
        Kind::Color => format!("ColorColumn::make({name})"),
        Kind::Key => format!("TextColumn::make({name}).sortable()"),
        Kind::Time | Kind::Email | Kind::Url | Kind::String => {
            let sortable = if ["name", "title", "email", "slug"].contains(&column.name.as_str()) { ".sortable()" } else { "" };
            format!("TextColumn::make({name}).searchable(){sortable}")
        }
    }
}

/// The infolist entry of a column on the view page, like the PHP generator's; `None` for
/// passwords.
pub fn entry(column: &ColumnInfo) -> Option<String> {
    let name = format!("{:?}", column.name);

    Some(match column.kind {
        Kind::Password => return None,
        Kind::Relation => match &column.relation {
            Some(relation) => format!("TextEntry::make({:?})", format!("{}.{}", relation.name, relation.title)),
            None => format!("TextEntry::make({name})"),
        },
        Kind::Boolean => format!("IconEntry::make({name}).boolean()"),
        Kind::RichText => format!("TextEntry::make({name}).html(true).column_span_full()"),
        Kind::Text => format!("TextEntry::make({name}).column_span_full()"),
        Kind::Json => format!("KeyValueEntry::make({name}).column_span_full()"),
        Kind::Date => format!("TextEntry::make({name}).date(None)"),
        Kind::DateTime => format!("TextEntry::make({name}).date_time(None)"),
        Kind::Integer | Kind::Decimal => format!("TextEntry::make({name}).numeric(None)"),
        Kind::Image => format!("ImageEntry::make({name})"),
        Kind::Color => format!("ColorEntry::make({name})"),
        Kind::Key | Kind::Time | Kind::Email | Kind::Url | Kind::String => format!("TextEntry::make({name})"),
    })
}

/// The columns a generated view page shows: all but the key, secrets and `deleted_at`.
pub fn default_infolist_columns(info: &TableInfo) -> Vec<&ColumnInfo> {
    info.columns.iter().filter(|column| !matches!(column.kind, Kind::Key | Kind::Password) && !["remember_token", "deleted_at"].contains(&column.name.as_str())).collect()
}

/// The table filter of a column, if it gets one: a relationship's records, or yes / no / all.
pub fn filter(column: &ColumnInfo) -> Option<String> {
    let name = format!("{:?}", column.name);

    match (column.kind, &column.relation) {
        (Kind::Relation, Some(relation)) => Some(format!("SelectFilter::make({:?}).relationship({:?}).searchable().preload()", relation.name, relation.name)),
        (Kind::Boolean, _) => Some(format!("TernaryFilter::make({name})")),
        _ => None,
    }
}

/// The filters of a generated table: one per boolean and relationship column, and the trashed
/// filter with soft deletes.
pub fn filters(info: &TableInfo, soft_deletes: bool) -> Vec<String> {
    let mut filters: Vec<String> = info.columns.iter().filter_map(filter).collect();

    if soft_deletes {
        filters.push("TrashedFilter::make()".into());
    }

    filters
}

/// Leaves out a nested resource's key to its parent (`post_id`, or another column related to
/// the parent's table), which the parent record sets, as PHP's generator does.
pub fn without_parent_key(info: &mut TableInfo, foreign_key: &str, parent_table: &str) {
    info.columns.retain(|column| column.name != foreign_key && column.relation.as_ref().is_none_or(|relation| relation.table != parent_table));
}

/// The table's `.filters(…)` call around the filter lines (from [`lines`]), or nothing when
/// there are none.
pub fn filters_call(lines: &str) -> String {
    if lines.is_empty() { String::new() } else { format!("\n            .filters(filters![\n{lines}\n            ])") }
}

/// The bulk actions of a generated table: delete, and restore and force delete with soft deletes.
pub fn bulk_actions(soft_deletes: bool) -> String {
    if soft_deletes { "vec![DeleteBulkAction::make(), RestoreBulkAction::make(), ForceDeleteBulkAction::make()]".into() } else { "vec![DeleteBulkAction::make()]".into() }
}

/// The `TableSource` builder calls after `TableSource::new("…")`: key, relationships, soft
/// deletes and timestamps.
pub fn source_chain(info: &TableInfo, soft_deletes: bool) -> String {
    let mut chain = String::new();

    if info.key != "id" {
        chain.push_str(&format!(".key({:?})", info.key));
    }

    for relation in info.columns.iter().filter_map(|column| column.relation.as_ref().map(|relation| (column, relation))) {
        let (column, relation) = relation;
        chain.push_str(&format!(".belongs_to({:?}, {:?}, {:?}, {:?})", relation.name, relation.table, column.name, relation.title));
    }

    // SQLite and MySQL store booleans as 0 / 1: read them as true / false. JSON is text on
    // SQLite and MySQL: read it as the object the key-value field edits. MySQL returns dates
    // like date-times: read them as dates.
    for column in &info.columns {
        let cast = match column.kind {
            Kind::Boolean => "Boolean",
            Kind::Json => "Json",
            Kind::Date => "Date",
            _ => continue,
        };

        chain.push_str(&format!(".cast({:?}, Cast::{cast})", column.name));
    }

    if soft_deletes {
        chain.push_str(".soft_deletes()");
    }

    if !info.timestamps() {
        chain.push_str(".without_timestamps()");
    }

    chain
}

/// Lines of a `schema![…]` or `columns![…]` list, at the given indentation.
pub fn lines(items: impl IntoIterator<Item = String>, indent: usize) -> String {
    let pad = " ".repeat(indent);

    items.into_iter().map(|item| format!("{pad}{item},")).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(name: &str, type_name: &str, nullable: bool) -> ColumnInfo {
        let kind = kind(name, type_name, false);

        ColumnInfo { name: name.into(), type_name: type_name.into(), kind, nullable, length: length(type_name), unique: false, relation: None, default: None }
    }

    #[test]
    fn it_reads_kinds_from_types_and_names() {
        let cases = [
            ("is_featured", "tinyint(1)", Kind::Boolean),
            ("active", "boolean", Kind::Boolean),
            ("has_stock", "tinyint", Kind::Boolean),
            ("level", "tinyint", Kind::Integer),
            ("views", "INTEGER", Kind::Integer),
            ("price", "numeric", Kind::Decimal),
            ("price", "decimal(8,2)", Kind::Decimal),
            ("ratio", "double precision", Kind::Decimal),
            ("body", "TEXT", Kind::RichText),
            ("description_html", "text", Kind::RichText),
            ("summary", "TEXT", Kind::Text),
            ("meta", "jsonb", Kind::Json),
            ("published_on", "date", Kind::Date),
            ("published_at", "datetime", Kind::DateTime),
            ("published_at", "timestamp(0) without time zone", Kind::DateTime),
            ("opens_at", "time", Kind::Time),
            ("password", "varchar", Kind::Password),
            ("contact_email", "varchar", Kind::Email),
            ("avatar_path", "varchar(255)", Kind::Image),
            ("brand_colour", "varchar", Kind::Color),
            ("website_url", "character varying(255)", Kind::Url),
            ("website", "varchar", Kind::Url),
            ("title", "varchar", Kind::String),
        ];

        for (name, type_name, expected) in cases {
            assert_eq!(kind(name, type_name, false), expected, "{name} {type_name}");
        }

        assert_eq!(kind("user_id", "INTEGER", true), Kind::Relation);
    }

    #[test]
    fn it_reads_literal_defaults() {
        assert_eq!(default_value("'draft'", Kind::String), Some(Literal::Str("draft".into())));
        assert_eq!(default_value("'it''s'::character varying", Kind::String), Some(Literal::Str("it's".into())));
        assert_eq!(default_value("draft", Kind::String), Some(Literal::Str("draft".into())));
        assert_eq!(default_value("0", Kind::Boolean), Some(Literal::Bool(false)));
        assert_eq!(default_value("'1'", Kind::Boolean), Some(Literal::Bool(true)));
        assert_eq!(default_value("true", Kind::Boolean), Some(Literal::Bool(true)));
        assert_eq!(default_value("(0)", Kind::Integer), Some(Literal::Int(0)));
        assert_eq!(default_value("1.50", Kind::Decimal), Some(Literal::Float(1.5)));
        assert_eq!(default_value("CURRENT_TIMESTAMP", Kind::String), None);
        assert_eq!(default_value("now()", Kind::String), None);
        assert_eq!(default_value("NULL", Kind::String), None);
        assert_eq!(default_value("''", Kind::String), None);
        assert_eq!(default_value("'2020-01-01'", Kind::Date), None);
    }

    #[test]
    fn it_writes_form_fields() {
        let mut title = column("title", "varchar(120)", false);
        assert_eq!(form_field(&title), r#"TextInput::make("title").max_length(120).required()"#);

        title.default = Some(Literal::Str("Untitled \"one\"".into()));
        assert_eq!(form_field(&title), r#"TextInput::make("title").max_length(120).required().default("Untitled \"one\"")"#);

        let mut featured = column("is_featured", "tinyint(1)", false);
        featured.default = Some(Literal::Bool(false));
        assert_eq!(form_field(&featured), r#"Toggle::make("is_featured")"#);
        featured.default = Some(Literal::Bool(true));
        assert_eq!(form_field(&featured), r#"Toggle::make("is_featured").default(true)"#);

        assert_eq!(form_field(&column("body", "text", true)), r#"RichEditor::make("body").column_span_full()"#);
        assert_eq!(form_field(&column("summary", "text", false)), r#"Textarea::make("summary").column_span_full().required()"#);
        assert_eq!(form_field(&column("meta", "json", true)), r#"KeyValue::make("meta").column_span_full()"#);
        assert_eq!(form_field(&column("published_at", "datetime", false)), r#"DateTimePicker::make("published_at").required()"#);
        assert_eq!(form_field(&column("opens_at", "time", true)), r#"TimePicker::make("opens_at")"#);
        assert_eq!(form_field(&column("price", "decimal(8,2)", true)), r#"TextInput::make("price").numeric()"#);
        assert_eq!(form_field(&column("cover_image", "varchar(255)", true)), r#"FileUpload::make("cover_image").image().disk("public")"#);
        assert_eq!(form_field(&column("accent_color", "varchar(255)", false)), r#"ColorPicker::make("accent_color").required()"#);
        assert_eq!(form_field(&column("password", "varchar(255)", false)), r#"TextInput::make("password").password().revealable().required()"#);
        assert_eq!(form_field(&column("contact_email", "varchar", true)), r#"TextInput::make("contact_email").email().max_length(255)"#);
        assert_eq!(form_field(&column("views", "integer", false)), r#"TextInput::make("views").integer().required()"#);
        assert_eq!(form_field(&column("published_on", "date", true)), r#"DatePicker::make("published_on")"#);

        // A unique text column checks the table, on a resource's pages only.
        let mut slug = column("slug", "varchar(255)", false);
        slug.unique = true;
        assert_eq!(form_field_in(&slug, Some("categories")), r#"TextInput::make("slug").max_length(255).required().unique("categories", "slug")"#);
        assert_eq!(form_field(&slug), r#"TextInput::make("slug").max_length(255).required()"#);
        let mut email = column("contact_email", "varchar", true);
        email.unique = true;
        assert_eq!(form_field_in(&email, Some("teams")), r#"TextInput::make("contact_email").email().max_length(255).unique("teams", "contact_email")"#);
        let mut code = column("code", "integer", false);
        code.unique = true;
        assert_eq!(form_field_in(&code, Some("teams")), r#"TextInput::make("code").integer().required()"#);

        let mut author = column("user_id", "integer", false);
        author.kind = Kind::Relation;
        author.relation = Some(Relation { name: "user".into(), table: "users".into(), owner_key: "id".into(), title: "name".into() });
        assert_eq!(form_field(&author), r#"Select::make("user_id").relationship("user").searchable().preload().required()"#);
        assert_eq!(table_column(&author), r#"TextColumn::make("user.name").searchable().sortable()"#);
        assert_eq!(filter(&author).as_deref(), Some(r#"SelectFilter::make("user").relationship("user").searchable().preload()"#));
    }

    #[test]
    fn a_nested_resource_leaves_out_its_parent_key() {
        let mut post = column("post_id", "integer", false);
        post.kind = Kind::Relation;
        post.relation = Some(Relation { name: "post".into(), table: "posts".into(), owner_key: "id".into(), title: "title".into() });
        let mut article = column("article_id", "integer", true);
        article.kind = Kind::Relation;
        article.relation = Some(Relation { name: "article".into(), table: "posts".into(), owner_key: "id".into(), title: "title".into() });
        let mut info = TableInfo { table: "comments".into(), key: "id".into(), columns: vec![post, article, column("body", "text", false), column("is_approved", "boolean", false)] };

        without_parent_key(&mut info, "post_id", "posts");

        let generated = [
            default_form_columns(&info).into_iter().map(form_field).collect::<Vec<_>>(),
            default_table_columns(&info).into_iter().map(table_column).collect(),
            filters(&info, false),
            vec![source_chain(&info, false)],
        ]
        .concat()
        .join("\n");
        assert!(!generated.contains("post") && !generated.contains("article"), "{generated}");
        assert!(generated.contains("TernaryFilter::make(\"is_approved\")"), "{generated}");
    }

    #[test]
    fn it_writes_table_columns() {
        assert_eq!(table_column(&column("title", "varchar", false)), r#"TextColumn::make("title").searchable().sortable()"#);
        assert_eq!(table_column(&column("status", "varchar", false)), r#"TextColumn::make("status").searchable()"#);
        assert_eq!(table_column(&column("views", "integer", false)), r#"TextColumn::make("views").numeric().sortable()"#);
        assert_eq!(table_column(&column("is_featured", "boolean", false)), r#"IconColumn::make("is_featured").boolean()"#);
        assert_eq!(table_column(&column("summary", "text", true)), r#"TextColumn::make("summary").limit(50)"#);
        assert_eq!(table_column(&column("body", "text", true)), r#"TextColumn::make("body").format_state_using(|cell| alfakit::html::strip_tags(&cell.text()).into()).limit(50)"#);
        assert_eq!(table_column(&column("meta", "json", true)), r#"TextColumn::make("meta").toggled_hidden_by_default()"#);
        assert_eq!(table_column(&column("opens_at", "time", true)), r#"TextColumn::make("opens_at").searchable()"#);
        assert_eq!(table_column(&column("created_at", "datetime", true)), r#"TextColumn::make("created_at").date_time().sortable().toggled_hidden_by_default()"#);
        assert_eq!(filter(&column("is_featured", "boolean", false)).as_deref(), Some(r#"TernaryFilter::make("is_featured")"#));
        assert_eq!(filter(&column("title", "varchar", false)), None);
        assert_eq!(bulk_actions(false), "vec![DeleteBulkAction::make()]");
        assert_eq!(entry(&column("is_featured", "boolean", false)).as_deref(), Some(r#"IconEntry::make("is_featured").boolean()"#));
        assert_eq!(entry(&column("password", "varchar", false)), None);
    }

    #[test]
    fn it_picks_default_columns() {
        let info = TableInfo {
            table: "posts".into(),
            key: "id".into(),
            columns: vec![
                ColumnInfo { kind: Kind::Key, ..column("id", "integer", false) },
                column("title", "varchar", false),
                column("body", "text", true),
                column("password", "varchar", false),
                column("created_at", "datetime", true),
                column("updated_at", "datetime", true),
                column("deleted_at", "datetime", true),
            ],
        };
        let names = |columns: Vec<&ColumnInfo>| columns.iter().map(|column| column.name.clone()).collect::<Vec<_>>();

        assert_eq!(names(default_form_columns(&info)), ["title", "body"]);
        assert_eq!(names(default_table_columns(&info)), ["title", "created_at", "updated_at"]);
        assert_eq!(filters(&info, true), ["TrashedFilter::make()"]);
        assert_eq!(info.title_attribute(), Some("title"));
        assert_eq!(source_chain(&info, true), ".soft_deletes()");

        let typed = TableInfo {
            table: "events".into(),
            key: "id".into(),
            columns: vec![
                column("is_public", "boolean", false),
                column("meta", "jsonb", true),
                column("held_on", "date", true),
                column("created_at", "timestamp", true),
                column("updated_at", "timestamp", true),
            ],
        };
        assert_eq!(source_chain(&typed, false), r#".cast("is_public", Cast::Boolean).cast("meta", Cast::Json).cast("held_on", Cast::Date)"#);
        assert_eq!(imports("KeyValue::make(\"meta\"), DatePicker::make(\"held_on\"), TextInput::make(\"a\")"), "use alfakit::forms::{DatePicker, KeyValue};\n");
        assert_eq!(imports("TimePicker::make(\"at\")"), "use alfakit::forms::TimePicker;\n");
        assert_eq!(imports("TextInput::make(\"a\")"), "");
        // `DateTimePicker` alone doesn't import `TimePicker` (an unused import warning).
        assert_eq!(imports("DateTimePicker::make(\"published_at\")"), "use alfakit::forms::DateTimePicker;\n");
        assert_eq!(imports("DateTimePicker::make(\"a\"), TimePicker::make(\"b\")"), "use alfakit::forms::{DateTimePicker, TimePicker};\n");
        assert_eq!(filters_call(""), "");
        assert_eq!(filters_call(&lines(["TrashedFilter::make()".to_owned()], 16)), "\n            .filters(filters![\n                TrashedFilter::make(),\n            ])");

        let comments = TableInfo {
            table: "comments".into(),
            key: "id".into(),
            columns: vec![ColumnInfo { kind: Kind::Key, ..column("id", "integer", false) }, column("post_id", "integer", false), column("body", "text", false)],
        };
        assert_eq!(names(default_table_columns(&comments)), ["body", "post_id"]);
        assert_eq!(source_chain(&comments, false), ".without_timestamps()");
    }
}
