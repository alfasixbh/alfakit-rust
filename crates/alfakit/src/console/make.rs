//! `make:alfakit-resource`, `make:alfakit-page`, `make:alfakit-widget` and
//! `make:alfakit-relation-manager`.

use laravel::console::{Console, command};
use laravel::str::Str;

use super::columns::{self, ColumnInfo, Kind, TableInfo};
use super::files::{Outcome, add_line_after_last, edit, insert_before, read, write};
use super::stubs::{self, render};

/// Names derived from a class-like name: `BlogPost` → `blog_post`, `blog-posts`, `blog posts`.
struct Names {
    /// `BlogPost`
    studly: String,
    /// `blog_post`: the module and file.
    module: String,
    /// `blog post`
    label: String,
    /// `blog posts`
    plural: String,
}

impl Names {
    fn new(name: &str, suffix: &str) -> Option<Self> {
        let name = name.trim();
        let name = name.strip_suffix(suffix).filter(|stem| !stem.is_empty()).unwrap_or(name);
        let studly = name.studly();

        if studly.is_empty() || !studly.starts_with(|c: char| c.is_ascii_alphabetic()) || !studly.chars().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }

        let module = studly.snake();
        let label = module.replace('_', " ");
        let plural = label.plural();

        Some(Self { studly, module, label, plural })
    }
}

/// The panel module a generator writes to; `None` (after an error) when it doesn't exist.
fn panel_module(console: &mut Console, panel: &str) -> Option<String> {
    let module = format!("src/{panel}/mod.rs");

    if read(&module).is_some_and(|source| source.contains("Panel::<")) {
        Some(module)
    } else {
        console.error(format!("No panel at {module}: run `laravel alfakit:install` (or make:alfakit-panel {panel}) first."));
        None
    }
}

fn headline(text: &str) -> String {
    text.headline()
}

/// Create a resource: `src/<panel>/<name>.rs`, registered on the panel.
#[command("make:alfakit-resource")]
#[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
pub async fn make_resource(
    /// The record's name, such as `Post` or `BlogPost`.
    name: String,
    /// The panel id.
    #[arg(long, default_value = "admin")]
    panel: String,
    /// The database table (default: the name in snake case, plural).
    #[arg(long)]
    table: Option<String>,
    /// Generate the form fields and table columns from the table's columns.
    #[arg(long)]
    generate: bool,
    /// Show trashed records' filter and restore actions (default: when the table has `deleted_at`).
    #[arg(long)]
    soft_deletes: bool,
    /// Also give it a view page (`/{slug}/{record}`) with an infolist of the record.
    #[arg(long)]
    view: bool,
    /// Nest the resource under a parent resource (`--nested=Post`): its pages live under the
    /// parent record (`/posts/1/comments`).
    #[arg(long, value_name = "PARENT")]
    nested: Option<String>,
    /// Overwrite the file if it exists.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(names) = Names::new(&name, "Resource") else {
        console.error(format!("`{name}` can't be a resource name: use letters and digits, such as Post or BlogPost."));
        return Ok(1);
    };
    let Some(module_file) = panel_module(console, &panel) else { return Ok(1) };

    if names.module == "auth" || names.module == "mod" {
        console.error(format!("`{name}` would clash with the panel's own `{}` module: pick another name.", names.module));
        return Ok(1);
    }

    let parent = match nested.as_deref().map(|parent| Names::new(parent, "Resource")) {
        Some(None) => {
            console.error("--nested: name the parent resource with letters and digits, such as --nested=Post.");
            return Ok(1);
        }
        Some(Some(parent)) => Some(parent),
        None => None,
    };

    let table = table.unwrap_or_else(|| names.module.plural());
    let struct_name = format!("{}Resource", names.studly);
    let slug = names.plural.replace(' ', "-");
    let path = read(&module_file).and_then(|source| quoted_after(&source, ".path(\"")).unwrap_or_else(|| panel.clone());

    let (fields, table_columns, source, title_attribute, filters, bulk_actions, entries) = if generate {
        let Some(mut info) = columns::inspect(&table).await? else {
            console.error(format!("The table `{table}` doesn't exist: run `laravel migrate` first, or pass --table."));
            return Ok(1);
        };

        // A nested resource's records belong to the parent record in the URL, which sets the
        // key on create: no field, column or filter for it.
        if let Some(parent) = &parent {
            columns::without_parent_key(&mut info, &format!("{}_id", parent.module), &parent.module.plural());
        }

        if soft_deletes && !info.soft_deletes() {
            console.warn(format!("--soft-deletes: `{table}` has no deleted_at column, so the resource is generated without it. Add `table.soft_deletes();` to its migration and generate again."));
        }

        show_columns(console, &info);

        let fields = columns::lines(columns::default_form_columns(&info).into_iter().map(|column| columns::form_field_in(column, Some(&info.table))), 12);
        let table_columns = columns::lines(columns::default_table_columns(&info).into_iter().map(columns::table_column), 16);

        let filters = columns::lines(columns::filters(&info, info.soft_deletes()), 16);
        let entries = columns::lines(columns::default_infolist_columns(&info).into_iter().filter_map(columns::entry), 12);

        (fields, table_columns, columns::source_chain(&info, info.soft_deletes()), info.title_attribute().map(str::to_owned), filters, columns::bulk_actions(info.soft_deletes()), entries)
    } else {
        let source = if soft_deletes { ".soft_deletes()".to_owned() } else { String::new() };
        let filters =
            if soft_deletes { columns::lines(["TrashedFilter::make()".to_owned()], 16) } else { "                // SelectFilter::make(\"status\").options([(\"draft\", \"Draft\")]),".to_owned() };

        (
            "            // TextInput::make(\"name\").required(),".to_owned(),
            "                // TextColumn::make(\"name\").searchable().sortable(),".to_owned(),
            source,
            None,
            filters,
            columns::bulk_actions(soft_deletes),
            "            // TextEntry::make(\"name\"),".to_owned(),
        )
    };
    let infolist =
        if view { format!("\n    fn infolist(&self, _scope: &Scope) -> Option<Infolist> {{\n        Some(Infolist::new().schema(schema![\n{entries}\n        ]))\n    }}\n") } else { String::new() };

    let title_attribute = title_attribute.map(|attribute| format!("\n    fn record_title_attribute(&self) -> Option<&str> {{\n        Some({attribute:?})\n    }}\n")).unwrap_or_default();
    // A nested resource's records are the parent's has-many relationship named like its table.
    let parent_fn = parent
        .as_ref()
        .map(|parent| format!("\n    fn parent(&self) -> Option<ParentResource> {{\n        Some(ParentResource::new({:?}, {table:?}))\n    }}\n", parent.plural.replace(' ', "-")))
        .unwrap_or_default();
    let parent_slug = parent.as_ref().map(|parent| parent.plural.replace(' ', "-"));
    let url = resource_url(parent_slug.as_deref(), &table, &slug);
    let contents = render(
        stubs::RESOURCE,
        &[
            ("table", &table),
            ("path", &path),
            ("url", &url),
            ("slug", &slug),
            ("struct", &struct_name),
            ("label", &names.label),
            ("plural", &names.plural),
            ("plural_headline", &headline(&names.plural)),
            ("title_attribute", &title_attribute),
            ("source", &source),
            ("fields", &fields),
            ("columns", &table_columns),
            ("parent", &parent_fn),
            ("infolist", &infolist),
            ("filters", &columns::filters_call(&filters)),
            ("bulk_actions", &bulk_actions),
            ("imports", &columns::imports(&fields)),
        ],
    );

    let file = format!("src/{panel}/{}.rs", names.module);
    let outcome = write(console, &file, &contents, force)?;
    if !registrable(console, outcome, &file, &struct_name) {
        return Ok(1);
    }
    register(console, &module_file, &names.module, &format!(".resource({}::{struct_name})", names.module))?;

    match &parent {
        Some(parent) => {
            let foreign_key = format!("{}_id", parent.module);
            console.line(format!(
                "  Declare the relationship on {}Resource's source: `.has_many({table:?}, TableSource::new({table:?}), {foreign_key:?})`, then open /{path}/{}/{{record}}/{table} (after `npm run build` and `laravel serve`).",
                parent.studly,
                parent.plural.replace(' ', "-"),
            ));
        }
        None => console.line(format!("  Open /{path}/{slug} (after `npm run build` and `laravel serve`).")),
    }

    Ok(0)
}

/// Whether the struct of a written (or skipped) file can be registered on the panel: a file
/// that was kept must define it, else registering it would break the build.
fn registrable(console: &mut Console, outcome: Outcome, file: &str, struct_name: &str) -> bool {
    if outcome != Outcome::Skipped || defines(read(file).as_deref().unwrap_or_default(), struct_name) {
        return true;
    }

    console.warn(format!("{file} doesn't define `{struct_name}`, so it was not registered on the panel. Pick another name, or pass --force to overwrite the file."));
    false
}

/// Whether Rust source defines `pub struct <name>`.
fn defines(source: &str, struct_name: &str) -> bool {
    source.lines().any(|line| {
        let line = line.trim_start();
        let line = line.strip_prefix("pub ").or_else(|| line.strip_prefix("pub(crate) ")).unwrap_or(line);

        line.strip_prefix("struct ").is_some_and(|rest| rest.strip_prefix(struct_name).is_some_and(|rest| rest.starts_with([';', ' ', '{', '(', '<'])))
    })
}

/// Adds `mod <module>;` and the builder call before `.routes(route)` in the panel module.
fn register(console: &mut Console, module_file: &str, module: &str, call: &str) -> laravel::Result<()> {
    let call = call.to_owned();

    edit(console, module_file, |source| {
        let with_module = add_line_after_last(source, "mod ", &format!("mod {module};"));
        let current = with_module.as_deref().unwrap_or(source);

        match insert_before(current, ".routes(route)", &call) {
            Ok(Some(updated)) => Ok(Some(updated)),
            Ok(None) => Ok(with_module),
            Err(()) => Err(format!("Add `mod {module};` and `{call}` to the panel's builder.")),
        }
    })?;

    Ok(())
}

fn quoted_after(source: &str, prefix: &str) -> Option<String> {
    let start = source.find(prefix)? + prefix.len();
    let end = source[start..].find('"')? + start;

    Some(source[start..end].to_owned())
}

fn show_columns(console: &mut Console, info: &TableInfo) {
    console.info(format!("Table {}", info.table));

    let rows: Vec<[String; 4]> = info
        .columns
        .iter()
        .map(|column: &ColumnInfo| {
            let becomes = match (&column.kind, &column.relation) {
                (Kind::Relation, Some(relation)) => format!("relation {} ({}.{})", relation.name, relation.table, relation.title),
                (kind, _) => kind.as_str().to_owned(),
            };

            [column.name.clone(), column.type_name.clone(), becomes, if column.nullable { "yes".into() } else { "no".into() }]
        })
        .collect();

    console.table(["Column", "Type", "Becomes", "Nullable"], rows);
}

/// Create a custom page: `src/<panel>/<name>.rs`, registered on the panel.
#[command("make:alfakit-page")]
pub async fn make_page(
    /// The page's name, such as `Reports`.
    name: String,
    /// The panel id.
    #[arg(long, default_value = "admin")]
    panel: String,
    /// Overwrite the file if it exists.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(names) = Names::new(&name, "Page") else {
        console.error(format!("`{name}` can't be a page name: use letters and digits, such as Reports."));
        return Ok(1);
    };
    let Some(module_file) = panel_module(console, &panel) else { return Ok(1) };
    let path = read(&module_file).and_then(|source| quoted_after(&source, ".path(\"")).unwrap_or_else(|| panel.clone());
    let struct_name = format!("{}Page", names.studly);
    let contents = render(stubs::PAGE, &[("title", &headline(&names.label)), ("path", &path), ("slug", &names.module.replace('_', "-")), ("module", &names.module), ("struct", &struct_name)]);

    let file = format!("src/{panel}/{}.rs", names.module);
    let outcome = write(console, &file, &contents, force)?;
    if !registrable(console, outcome, &file, &struct_name) {
        return Ok(1);
    }
    register(console, &module_file, &names.module, &format!(".page({}::{struct_name})", names.module))?;

    Ok(0)
}

/// Create a stats widget (written next to the panel; add it to a dashboard or a resource).
#[command("make:alfakit-widget")]
pub async fn make_widget(
    /// The widget's name, such as `StatsOverview`.
    name: String,
    /// The panel id.
    #[arg(long, default_value = "admin")]
    panel: String,
    /// Overwrite the file if it exists.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(names) = Names::new(&name, "Widget") else {
        console.error(format!("`{name}` can't be a widget name: use letters and digits, such as StatsOverview."));
        return Ok(1);
    };
    let Some(_) = panel_module(console, &panel) else { return Ok(1) };
    let contents = render(stubs::WIDGET, &[("id", &names.module.replace('_', "-")), ("module", &names.module), ("headline", &headline(&names.label))]);

    write(console, &format!("src/{panel}/{}.rs", names.module), &contents, force)?;
    console.line(format!(
        "  Add `mod {module};` to the panel module and show it on the dashboard (`Dashboard::new().widgets(vec![Arc::new({module}::widget())])`) or above a resource's table (`fn header_widgets`).",
        module = names.module
    ));

    Ok(0)
}

/// Create a relation manager for a resource (written next to the panel; register it on the
/// resource).
#[command("make:alfakit-relation-manager")]
pub async fn make_relation_manager(
    /// The resource, such as `Post` or `PostResource`.
    resource: String,
    /// The relationship, such as `comments`.
    relationship: String,
    /// The related table (default: the relationship in snake case).
    #[arg(long)]
    table: Option<String>,
    /// The related table's column that points at the resource's record (default: `post_id`).
    #[arg(long)]
    foreign_key: Option<String>,
    /// The panel id.
    #[arg(long, default_value = "admin")]
    panel: String,
    /// Overwrite the file if it exists.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let (Some(owner), Some(related)) = (Names::new(&resource, "Resource"), Names::new(&relationship, "")) else {
        console.error("Use letters and digits for the resource and the relationship, such as `Post comments`.");
        return Ok(1);
    };
    let Some(_) = panel_module(console, &panel) else { return Ok(1) };
    let relationship = related.module.clone();
    let table = table.unwrap_or_else(|| relationship.clone());
    let foreign_key = foreign_key.unwrap_or_else(|| format!("{}_id", owner.module));
    let singular = relationship.singular().replace('_', " ");
    let plural = relationship.replace('_', " ");

    // Fields and columns from the related table when it exists, without the key to the owner.
    let (fields, table_columns, title_attribute, related_source) = match columns::inspect(&table).await? {
        Some(mut info) => {
            info.columns.retain(|column| column.name != foreign_key);
            let related_source = columns::source_chain(&info, info.soft_deletes());
            let fields = columns::lines(columns::default_form_columns(&info).into_iter().map(columns::form_field), 16);
            let table_columns = columns::lines(columns::default_table_columns(&info).into_iter().map(columns::table_column), 20);
            let title = info.title_attribute().map(|attribute| format!("\n        .record_title_attribute({attribute:?})")).unwrap_or_default();

            (fields, table_columns, title, related_source)
        }
        None => {
            console.warn(format!("The table `{table}` doesn't exist yet: the manager gets an example field. Pass --table if it has another name."));

            ("                TextInput::make(\"name\").required(),".to_owned(), "                    TextColumn::make(\"name\"),".to_owned(), String::new(), String::new())
        }
    };

    let module = format!("{}_{relationship}", owner.module);
    let contents = render(
        stubs::RELATION_MANAGER,
        &[
            ("relationship", &relationship),
            ("resource_label", &owner.label),
            ("table", &table),
            ("foreign_key", &foreign_key),
            ("module", &module),
            ("label", &singular),
            ("plural", &plural),
            ("title_attribute", &title_attribute),
            ("fields", &fields),
            ("columns", &table_columns),
            ("related_source", &related_source),
            ("imports", &columns::imports(&fields)),
        ],
    );

    write(console, &format!("src/{panel}/{module}.rs"), &contents, force)?;
    console.line(format!(
        "  Add `mod {module};` to the panel module, declare `.has_many({relationship:?}, TableSource::new({table:?}){related_source}, {foreign_key:?})` on {}Resource's source and return `vec![super::{module}::manager()]` from its `fn relations`.",
        owner.studly
    ));

    Ok(0)
}

/// Where a generated resource's pages are, under the panel's path: its slug, or for a nested
/// resource under its parent record (`posts/{record}/comments`).
fn resource_url(parent_slug: Option<&str>, table: &str, slug: &str) -> String {
    match parent_slug {
        Some(parent) => format!("{parent}/{{record}}/{table}"),
        None => slug.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nested_resources_header_shows_its_url_under_the_parent() {
        assert_eq!(resource_url(Some("posts"), "comments", "comments"), "posts/{record}/comments");
        assert_eq!(resource_url(None, "blog_posts", "blog-posts"), "blog-posts");

        let header = render(stubs::RESOURCE, &[("table", "comments"), ("path", "admin"), ("url", &resource_url(Some("posts"), "comments", "comments"))]);
        assert!(header.starts_with("//! The `comments` table, managed at `/admin/posts/{record}/comments`."), "{}", header.lines().next().unwrap_or_default());
    }

    #[test]
    fn it_derives_names() {
        let names = Names::new("BlogPostResource", "Resource").unwrap();

        assert_eq!((names.studly.as_str(), names.module.as_str(), names.label.as_str(), names.plural.as_str()), ("BlogPost", "blog_post", "blog post", "blog posts"));
        assert_eq!(Names::new("post", "Resource").unwrap().studly, "Post");
        assert!(Names::new("1Post", "Resource").is_none());
        assert!(Names::new("Po st!", "Resource").is_none());
        assert_eq!(headline("blog posts"), "Blog Posts");
    }

    #[test]
    fn a_kept_file_is_registered_only_when_it_defines_the_struct() {
        assert!(defines("use x;\n\npub struct ReportsPage;\n", "ReportsPage"));
        assert!(defines("struct ReportsPage {\n}", "ReportsPage"));
        assert!(!defines("pub struct ReportsPageOld;\npub fn reports() {}", "ReportsPage"));
        assert!(!defines("// pub struct ReportsPage;", "ReportsPage"));
    }
}
