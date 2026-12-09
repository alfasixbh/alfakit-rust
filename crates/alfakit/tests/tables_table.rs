//! Tables and filters against the PHP fixtures (`fixtures/tables/Table.json`, `*Filter.json`,
//! `Summarizer` files): the schema, and which records each state's query keeps, on SQLite.

mod common;

use alfakit::actions::{ActionContext, ActionItem};
use alfakit::prelude::*;
use alfakit::source::{ListQuery, Operator};
use alfakit::tables::Group;
use alfakit::tables::{Cell, FilterState, TableFilter, TableState};
use common::tables::*;
use laravel::Application;
use serde_json::{Map, Value, json};

/// Compares a table case: the whole table, or the keys the case picked.
async fn check(file: &str, name: &str, table: Table) {
    Box::pin(check_on(file, name, table, posts())).await
}

async fn check_on(file: &str, name: &str, table: Table, source: TableSource) {
    let case = case(file, name);
    let schema = render_on(table, &state_of(&case), &source).await;
    let expected = &nulls_on_postgres(&format!("{file} / {name}"), &case["json"]);

    if expected.get("type") == Some(&json!("Table")) {
        assert_json(&schema, expected, &format!("{file} / {name}"));
    } else {
        let keys = expected_keys(&case);
        assert_json(&pick(&schema, &keys.iter().map(String::as_str).collect::<Vec<_>>()), expected, &format!("{file} / {name}"));
    }
}

/// Compares a filter case: the filter wrapped like the generator does.
async fn check_filter(file: &str, name: &str, filter: impl TableFilter) {
    Box::pin(check_filter_boxed(file, name, Box::new(filter))).await
}

async fn check_filter_boxed(file: &str, name: &str, filter: Box<dyn TableFilter>) {
    let case = case(file, name);
    let table = wrap(Table::new().columns(columns![TextColumn::make("title")]).filters(vec![filter]).default_sort("id", "asc"));
    let schema = render(table, &state_of(&case)).await;

    assert_json(&filter_view(&schema), &case["json"], &format!("{file} / {name}"));
}

fn posts_table() -> Table {
    wrap(Table::new())
}

fn title() -> Vec<Box<dyn Column>> {
    columns![TextColumn::make("title")]
}

fn statuses() -> [(&'static str, &'static str); 2] {
    [("draft", "Draft"), ("published", "Published")]
}

fn noop_bulk(name: &str) -> Action {
    BulkAction::make(name).action(|_| Box::pin(async { Ok(ActionOutcome::default()) }))
}

use alfakit::tables::Column;

#[laravel::test(app = common::tables::create)]
async fn tables_match_the_php_fixtures(_app: Application) {
    seed().await;

    // ------------------------------------------------------------ defaults, labels, columns
    check("Table", "minimal (no sort: primary key desc)", posts_table().columns(title())).await;
    check("Table", "pushColumns after columns", posts_table().columns(title()).push_columns(columns![TextColumn::make("status")]).default_sort("id", "asc")).await;
    check(
        "Table",
        "toggleable columns, default visibility",
        posts_table().default_sort("id", "asc").columns(columns![
            TextColumn::make("title"),
            TextColumn::make("status").toggleable(),
            TextColumn::make("rating").toggled_hidden_by_default(),
            TextColumn::make("slug").hidden()
        ]),
    )
    .await;
    check(
        "Table",
        "toggled columns from the query string",
        posts_table().default_sort("id", "asc").columns(columns![TextColumn::make("title"), TextColumn::make("status").toggleable(), TextColumn::make("rating").toggled_hidden_by_default()]),
    )
    .await;
    check("Table", "empty columns key hides every toggleable column", posts_table().default_sort("id", "asc").columns(columns![TextColumn::make("title"), TextColumn::make("status").toggleable()]))
        .await;
    check("Table", "modelLabel and pluralModelLabel", Table::new().columns(title()).model_label("article").plural_model_label("articles").default_sort("id", "asc")).await;
    check("Table", "modelLabel only (plural derived)", Table::new().columns(title()).model_label("person").default_sort("id", "asc")).await;
    check("Table", "heading and description", posts_table().columns(title()).heading("Latest posts").description("Everything published").default_sort("id", "asc")).await;
    check("Table", "queryStringIdentifier prefixes state keys", posts_table().query_string_identifier("posts").columns(columns![TextColumn::make("title").searchable().sortable()]).paginated([2, 5]))
        .await;

    // ------------------------------------------------------------ search
    let searched = || columns![TextColumn::make("title").searchable(), TextColumn::make("content").searchable(), TextColumn::make("author.name").searchable()];
    check("Table", "search: split terms (default), every term must match some column", posts_table().columns(searched()).default_sort("id", "asc")).await;
    check("Table", "search: splitSearchTerms(false) searches the phrase", posts_table().columns(searched()).split_search_terms(false).default_sort("id", "asc")).await;
    check("Table", "search: surrounding whitespace is trimmed, blank is no search", posts_table().columns(searched()).default_sort("id", "asc")).await;
    check("Table", "search: like wildcards are escaped", posts_table().columns(columns![TextColumn::make("title").searchable()]).default_sort("id", "asc")).await;
    check("Table", "search: case (sqlite like is case-insensitive for ASCII)", posts_table().columns(columns![TextColumn::make("title").searchable()]).default_sort("id", "asc")).await;
    check(
        "Table",
        "search: hidden searchable column is not searched",
        posts_table().columns(columns![TextColumn::make("title").searchable(), TextColumn::make("slug").searchable().hidden()]).default_sort("id", "asc"),
    )
    .await;
    check("Table", "search: table searchable([attributes]) adds unshown attributes", posts_table().columns(title()).search_attributes(["slug", "author.email"]).default_sort("id", "asc")).await;
    check("Table", "search: searchable(false) disables it", posts_table().columns(columns![TextColumn::make("title").searchable()]).searchable(false).default_sort("id", "asc")).await;
    check("Table", "search: searchable(true) without searchable columns shows input, searches nothing", posts_table().columns(title()).searchable(true).default_sort("id", "asc")).await;
    check(
        "Table",
        "search: placeholder, debounce, on blur",
        posts_table().columns(columns![TextColumn::make("title").searchable()]).search_placeholder("Find posts").search_debounce(250).search_on_blur().default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "column search: whole phrase by default",
        posts_table().columns(columns![TextColumn::make("title").searchable_individually(true), TextColumn::make("author.name").searchable_individually(false)]).default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "column search: splitIndividualSearchTerms on the table",
        posts_table().columns(columns![TextColumn::make("title").searchable_individually(true)]).split_individual_search_terms(true).default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "column search: unknown, hidden or non-individual columns are ignored",
        posts_table().columns(columns![TextColumn::make("title").searchable(), TextColumn::make("slug").searchable_individually(true).hidden()]).default_sort("id", "asc"),
    )
    .await;

    // ------------------------------------------------------------ sort
    let sortable = || columns![TextColumn::make("title").sortable(), TextColumn::make("author.name").sortable(), TextColumn::make("rating").sortable(), TextColumn::make("status")];
    check("Table", "sort: requested column", posts_table().columns(sortable())).await;
    check("Table", "sort: relationship column (correlated sub-select)", posts_table().columns(sortable())).await;
    check("Table", "sort: unsortable column falls back to defaultSort", posts_table().columns(sortable()).default_sort("title", "desc")).await;
    check("Table", "sort: invalid direction becomes asc", posts_table().columns(sortable())).await;
    check("Table", "sort: defaultSort on a column that is not shown", posts_table().columns(title()).default_sort("published_at", "desc")).await;
    check("Table", "sort: defaultSortOptionLabel", posts_table().columns(columns![TextColumn::make("title").sortable()]).default_sort_option_label("Newest first")).await;
    check("Table", "sort: defaultKeySort(false)", posts_table().columns(columns![TextColumn::make("title").sortable()]).default_sort("status", "asc").default_key_sort(false)).await;

    // ------------------------------------------------------------ pagination
    check("Table", "pagination: page 2 of 2-per-page", posts_table().columns(title()).pagination_page_options(vec![json!(2), json!(5), json!("all")]).default_sort("id", "asc")).await;
    check("Table", "pagination: perPage not in options falls back", posts_table().columns(title()).paginated([2, 5]).default_sort("id", "asc")).await;
    check("Table", "pagination: perPage=all", posts_table().columns(title()).pagination_page_options(vec![json!(2), json!("all")]).default_sort("id", "asc")).await;
    check("Table", "pagination: page past the end shows the last page", posts_table().columns(title()).paginated([2]).default_sort("id", "asc")).await;
    check("Table", "pagination: paginated(false)", posts_table().columns(title()).unpaginated().default_sort("id", "asc")).await;
    check("Table", "pagination: paginated([3, 6]) sets options", posts_table().columns(title()).paginated([3, 6]).default_sort("id", "asc")).await;
    check("Table", "pagination: defaultPaginationPageOption", posts_table().columns(title()).paginated([2, 4]).default_per_page(4).default_sort("id", "asc")).await;
    check("Table", "pagination: extremePaginationLinks", posts_table().columns(title()).extreme_pagination_links().default_sort("id", "asc")).await;

    // ------------------------------------------------------------ filters on the table
    let two_filters = || filters![SelectFilter::make("status").options(statuses()), TernaryFilter::make("is_published")];
    check("Table", "filters: default layout and state", posts_table().columns(title()).filters(two_filters()).default_sort("id", "asc")).await;
    for (name, layout) in [
        ("filters: layout AboveContent", "above-content"),
        ("filters: layout AboveContentCollapsible", "above-content-collapsible"),
        ("filters: layout BelowContent", "below-content"),
        ("filters: layout Modal", "modal"),
        ("filters: layout BeforeContent", "before-content"),
        ("filters: layout BeforeContentCollapsible", "before-content-collapsible"),
        ("filters: layout AfterContent", "after-content"),
        ("filters: layout AfterContentCollapsible", "after-content-collapsible"),
        ("filters: filtersLayout(string)", "modal"),
    ] {
        let table = posts_table().columns(title()).filters(two_filters()).filters_layout(layout).default_sort("id", "asc");
        check("Table", name, if name.starts_with("filters: layout") { table.paginated([2]) } else { table }).await;
    }
    check(
        "Table",
        "filters: form columns, width, max height",
        posts_table().columns(title()).filters(two_filters()).filters_form_columns(2).filters_form_width("4xl").filters_form_max_height("400px").default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "filters: form columns array, width string, invalid max height dropped",
        posts_table()
            .columns(title())
            .filters(two_filters())
            .filters_form_columns(json!({"sm": 2, "xl": 3}))
            .filters_form_width("2xl")
            .filters_form_max_height("400px; color: red")
            .default_sort("id", "asc"),
    )
    .await;
    check("Table", "filters: hiddenFilterIndicators + deferFilters", posts_table().columns(title()).filters(two_filters()).hidden_filter_indicators().defer_filters().default_sort("id", "asc")).await;
    check(
        "Table",
        "filters: pushFilters",
        posts_table().columns(title()).filters(filters![TernaryFilter::make("is_published")]).push_filters(filters![TrashedFilter::make()]).default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "filters: default applies until filters are given",
        posts_table().columns(title()).filters(filters![SelectFilter::make("status").options(statuses()).default(json!({"value": "published"}))]).default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "filters: any filters key drops defaults",
        posts_table()
            .columns(title())
            .filters(filters![SelectFilter::make("status").options(statuses()).default(json!({"value": "published"})), TernaryFilter::make("is_published")])
            .default_sort("id", "asc"),
    )
    .await;
    check("Table", "filters: filtersResetActionPosition header", posts_table().columns(title()).filters(two_filters()).filters_reset_action_position("header").default_sort("id", "asc")).await;
    check("Table", "filters: malformed filters state is ignored", posts_table().columns(title()).filters(two_filters()).default_sort("id", "asc")).await;

    // ------------------------------------------------------------ actions, records, selection
    check(
        "Table",
        "actions: actions() alias + recordActionsPosition(string)",
        posts_table().columns(title()).record_actions(vec![Action::make("view").url("/x")]).record_actions_position("after-cells").paginated([2]).default_sort("id", "asc"),
    )
    .await;
    check("Table", "actions: groupedBulkActions", posts_table().columns(title()).grouped_bulk_actions(vec![noop_bulk("delete"), noop_bulk("export")]).paginated([2]).default_sort("id", "asc")).await;
    check("Table", "actions: hidden bulk actions → not selectable", posts_table().columns(title()).bulk_actions(vec![noop_bulk("delete").hidden(true)]).paginated([2]).default_sort("id", "asc")).await;
    check(
        "Table",
        "records: recordUrl, new tab, recordAction, recordClasses",
        posts_table()
            .columns(title())
            .default_sort("id", "asc")
            .paginated([2])
            .record_url(|record| Some(format!("/posts/{}", record.text("slug").unwrap_or_default())))
            .open_record_url_in_new_tab()
            .record_action("edit")
            .record_actions(vec![Action::make("edit").action(|_| Box::pin(async { Ok(ActionOutcome::default()) }))])
            .record_classes(|record| (record.get("is_published") == Some(&json!(true))).then(|| "bg-green-50".into())),
    )
    .await;
    check(
        "Table",
        "records: recordUrl(string, newTab) with unsafe URL",
        posts_table()
            .columns(title())
            .record_url(|record| Some(if record.key == json!(1) { "javascript:alert(1)".into() } else { "/ok".into() }))
            .open_record_url_in_new_tab()
            .paginated([2])
            .default_sort("id", "asc"),
    )
    .await;
    check("Table", "selection: selectable() without bulk actions", posts_table().columns(title()).selectable(true).paginated([2]).default_sort("id", "asc")).await;
    check("Table", "selection: selectable(false) with bulk actions", posts_table().columns(title()).bulk_actions(vec![noop_bulk("delete")]).selectable(false).paginated([2]).default_sort("id", "asc"))
        .await;
    check(
        "Table",
        "selection: max, current page only, per-record check",
        posts_table()
            .columns(title())
            .default_sort("id", "asc")
            .paginated([5])
            .bulk_actions(vec![noop_bulk("delete")])
            .max_selectable_records(2)
            .select_current_page_only()
            .check_if_record_is_selectable_using(|record| record.text("status").as_deref() != Some("archived")),
    )
    .await;
    check(
        "Table",
        "selection: deselectAllRecordsWhenFiltered(false) → no scope",
        posts_table().columns(title()).bulk_actions(vec![noop_bulk("delete")]).deselect_all_records_when_filtered(false).paginated([2]).default_sort("id", "asc"),
    )
    .await;
    check("Table", "selection: scope fingerprint includes activeTab", posts_table().columns(title()).bulk_actions(vec![noop_bulk("delete")]).paginated([2]).default_sort("id", "asc")).await;

    // ------------------------------------------------------------ appearance, empty state, deferred
    check(
        "Table",
        "appearance: striped, stackedOnMobile, poll, loadingSkeleton",
        posts_table().columns(title()).striped().stacked_on_mobile().poll("5s").loading_skeleton().paginated([2]).default_sort("id", "asc"),
    )
    .await;
    check("Table", "appearance: poll() default interval", posts_table().columns(title()).poll("10s").paginated([2]).default_sort("id", "asc")).await;
    let nothing = || vec![Constraint::Custom(std::sync::Arc::new(|builder| builder.filter(laravel::db::col("posts.id").lt(0))))];
    check(
        "Table",
        "empty state: custom heading, description, icon, actions",
        posts_table()
            .modify_query_using(nothing())
            .columns(title())
            .empty_state_heading("Nothing yet")
            .empty_state_description("Write your first post.")
            .empty_state_icon("file-text")
            .empty_state_actions(vec![Action::make("create").url("/posts/create")]),
    )
    .await;
    check("Table", "empty state: defaults with no rows", posts_table().modify_query_using(nothing()).columns(title())).await;
    check("Table", "deferLoading: first load has no records", posts_table().columns(title()).defer_loading().paginated([2]).default_sort("id", "asc")).await;
    let deferred = case("Table", "deferLoading: Inertia partial reload loads them");
    let table = posts_table().columns(title()).defer_loading().paginated([2]).default_sort("id", "asc");
    let state = TableState::from_query_string("", None).partial_reload(true);
    let schema = Box::pin(async { table.render(&scope(), &state, &posts()).await.unwrap() }).await;
    assert_json(&schema, &deferred["json"], "Table / deferLoading: Inertia partial reload loads them");

    check(
        "Table",
        "column manager: options ignored without toggleable/reorderable columns",
        posts_table().columns(title()).column_manager_layout("modal").column_manager_columns(json!({"md": 2})).paginated([2]).default_sort("id", "asc"),
    )
    .await;

    // ------------------------------------------------------------ reordering (comments)
    let comments_table = || Table::new().model_label("comment");
    check_on("Table", "reorderable: ordered by the reorder column", comments_table().columns(columns![TextColumn::make("author_name")]).reorderable("sort", "asc"), comments()).await;
    check_on("Table", "reorderable: requested sort wins", comments_table().columns(columns![TextColumn::make("author_name").sortable()]).reorderable("sort", "asc"), comments()).await;
    check_on("Table", "reorderable: reordering mode is unpaginated", comments_table().columns(columns![TextColumn::make("author_name")]).reorderable("sort", "desc").paginated([2]), comments()).await;
    check_on(
        "Table",
        "reorderable: paginatedWhileReordering",
        comments_table().columns(columns![TextColumn::make("author_name")]).reorderable("sort", "asc").paginated_while_reordering().paginated([2]),
        comments(),
    )
    .await;
    check(
        "Table",
        "reorderableColumns: no stored order",
        posts_table().columns(columns![TextColumn::make("title"), TextColumn::make("status"), TextColumn::make("rating")]).reorderable_columns().paginated([2]).default_sort("id", "asc"),
    )
    .await;

    // ------------------------------------------------------------ groups and summaries
    check("Table", "groups: available, none active", posts_table().columns(title()).groups(vec!["status".into(), Group::make("author.name").label("Author")]).default_sort("id", "asc")).await;
    check("Table", "groups: grouped by status desc", posts_table().columns(title()).groups(vec!["status".into()]).default_sort("id", "asc")).await;
    check(
        "Table",
        "groups: defaultGroup with direction, collapsed by default",
        posts_table().columns(title()).groups(vec![Group::make("status").collapsible()]).default_group("status", Some("desc")).collapsed_groups_by_default().default_sort("id", "asc"),
    )
    .await;
    check("Table", "groups: defaultGroup(Group) adds it to the groups", posts_table().columns(title()).default_group(Group::make("rating"), None).default_sort("id", "asc")).await;
    check("Table", "groups: explicit empty group overrides the default", posts_table().columns(title()).default_group("status", None).default_sort("id", "asc")).await;
    check(
        "Table",
        "groups: settings hidden ignore the request",
        posts_table()
            .columns(title())
            .groups(vec!["status".into(), "rating".into()])
            .default_group("status", None)
            .grouping_settings_hidden()
            .grouping_direction_setting_hidden()
            .default_sort("id", "asc"),
    )
    .await;
    check("Table", "groups: by relationship", posts_table().columns(title()).groups(vec![Group::make("author.name").label("Author")]).default_sort("id", "asc")).await;
    check(
        "Table",
        "summaries: page and all-table",
        posts_table().columns(columns![TextColumn::make("title"), TextColumn::make("rating").summarize([Sum::make(), Average::make()])]).paginated([2]).default_sort("id", "asc"),
    )
    .await;
    check("Table", "summaries: page only when the page holds fewer rows", posts_table().columns(columns![TextColumn::make("rating").summarize([Sum::make()])]).default_sort("id", "asc")).await;
    check(
        "Table",
        "summaries(pageCondition: false)",
        posts_table().columns(columns![TextColumn::make("rating").summarize([Sum::make()])]).summaries(false, true).paginated([2]).default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "summaries(allTableCondition: false)",
        posts_table().columns(columns![TextColumn::make("rating").summarize([Sum::make()])]).summaries(true, false).paginated([2]).default_sort("id", "asc"),
    )
    .await;
    check(
        "Table",
        "summaries: grouped rows carry group summaries",
        posts_table().columns(columns![TextColumn::make("rating").summarize([Sum::make()])]).groups(vec!["status".into()]).default_sort("id", "asc"),
    )
    .await;

    // ------------------------------------------------------------ session persistence
    let persisted = case("Table", "persistInSession: request state is stored");
    let table = posts_table().columns(columns![TextColumn::make("title").searchable().sortable()]).filters(filters![TernaryFilter::make("is_published")]).persist_in_session().paginated([2, 5]);
    let (_, stored) = table.apply_persisted_state(TableState::from_query_string(&state_of(&persisted), None), None);
    assert_json(&Value::Object(stored.unwrap()), &persisted["json"]["stored"], "persisted state");
    assert_eq!(table.persisted_state_keys(), persisted["json"]["keys"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect::<Vec<_>>());

    let restored = case("Table", "persist*InSession: stored state restores absent keys");
    let table = posts_table()
        .columns(columns![TextColumn::make("title").searchable().sortable(), TextColumn::make("status").toggleable()])
        .filters(filters![TernaryFilter::make("is_published")])
        .groups(vec!["status".into()])
        .paginated([2, 5])
        .persist_filters_in_session()
        .persist_search_in_session()
        .persist_column_searches_in_session()
        .persist_sort_in_session()
        .persist_records_per_page_in_session()
        .persist_columns_in_session()
        .persist_group_in_session();
    let stored: Map<String, Value> =
        json!({"filters": {"is_published": {"value": "1"}}, "search": "a", "sort": ["title", "desc"], "perPage": 5, "columns": [], "group": ["status", "desc"], "columnSearch": []})
            .as_object()
            .cloned()
            .unwrap();
    let (state, _) = table.apply_persisted_state(TableState::from_query_string(&state_of(&restored), None), Some(stored));
    let schema = Box::pin(async { table.render(&scope(), &state, &posts()).await.unwrap() }).await;
    assert_json(&schema, &restored["json"], "Table / persist*InSession: stored state restores absent keys");

    // ------------------------------------------------------------ SelectFilter
    let three = [("draft", "Draft"), ("published", "Published"), ("archived", "Archived")];
    check_filter("SelectFilter", "options, single value", SelectFilter::make("status").options(three)).await;
    check_filter("SelectFilter", "no value: inactive", SelectFilter::make("status").options(three)).await;
    check_filter("SelectFilter", "multiple", SelectFilter::make("status").options(three).multiple()).await;
    check_filter("SelectFilter", "non-scalar values are ignored", SelectFilter::make("status").options(three).multiple()).await;
    check_filter("SelectFilter", "attribute() other column", SelectFilter::make("state").label("State").attribute("status").options(three)).await;
    check_filter(
        "SelectFilter",
        "searchable, native(false), preload, optionsLimit, placeholder, selectablePlaceholder(false)",
        SelectFilter::make("status").options(three).searchable().preload().placeholder("Any status").selectable_placeholder(false),
    )
    .await;
    check_filter("SelectFilter", "relationship", SelectFilter::make("category").relationship("category")).await;
    check_filter("SelectFilter", "relationship multiple with modifyQueryUsing", SelectFilter::make("author").relationship("author").multiple().preload()).await;
    check_filter("SelectFilter", "relationship hasEmptyOption: none selected", SelectFilter::make("author").relationship("author").has_empty_option().empty_relationship_option_label("No author"))
        .await;
    check_filter("SelectFilter", "relationship hasEmptyOption(): none or a value", SelectFilter::make("author").relationship("author").has_empty_option().multiple()).await;

    // ------------------------------------------------------------ TernaryFilter, TrashedFilter, Filter
    check_filter("TernaryFilter", "true", TernaryFilter::make("is_published")).await;
    check_filter("TernaryFilter", "false", TernaryFilter::make("is_published")).await;
    check_filter("TernaryFilter", "blank: inactive", TernaryFilter::make("is_published")).await;
    check_filter(
        "TernaryFilter",
        "labels, placeholder, native(false), attribute",
        TernaryFilter::make("live").attribute("is_published").true_label("Live").false_label("Hidden").placeholder("Everything"),
    )
    .await;
    check_filter("TernaryFilter", "nullable: whereNotNull / whereNull", TernaryFilter::make("published_at").nullable()).await;
    check_filter("TernaryFilter", "boolean() after nullable()", TernaryFilter::make("rating")).await;
    let rated = || {
        TernaryFilter::make("rated").queries(
            |query: &mut ListQuery| query.constraints.push(Constraint::Compare("rating".into(), Operator::GreaterThanOrEquals, json!(3))),
            |query: &mut ListQuery| query.constraints.push(Constraint::Compare("rating".into(), Operator::LessThan, json!(3))),
            Some(std::sync::Arc::new(|query: &mut ListQuery| query.constraints.push(Constraint::Compare("status".into(), Operator::NotEquals, json!("archived"))))),
        )
    };
    check_filter("TernaryFilter", "queries(true, false, blank)", rated()).await;
    check_filter(
        "TernaryFilter",
        "queries blank applies without a value",
        TernaryFilter::make("rated").queries(
            |_| {},
            |_| {},
            Some(std::sync::Arc::new(|query: &mut ListQuery| query.constraints.push(Constraint::Compare("status".into(), Operator::NotEquals, json!("archived"))))),
        ),
    )
    .await;
    check_filter("TrashedFilter", "blank: without trashed", TrashedFilter::make()).await;
    check_filter("TrashedFilter", "with trashed", TrashedFilter::make()).await;
    check_filter("TrashedFilter", "only trashed", TrashedFilter::make()).await;
    check_filter("TrashedFilter", "custom name", TrashedFilter::named("deleted")).await;
    check_on(
        "TrashedFilter",
        "on a model without soft deletes",
        Table::new().model_label("comment").columns(columns![TextColumn::make("author_name")]).filters(filters![TrashedFilter::make()]).default_sort("id", "asc"),
        comments(),
    )
    .await;
    let featured = |state: &FilterState| {
        let _ = state;
        vec![Constraint::Compare("rating".into(), Operator::GreaterThanOrEquals, json!(4))]
    };
    check_filter("Filter", "checkbox (default)", Filter::make("featured").query(featured)).await;
    check_filter("Filter", "inactive checkbox", Filter::make("featured").query(featured)).await;
    check_filter("Filter", "toggle()", Filter::make("featured").toggle().query(featured)).await;
    check_filter("Filter", "checkbox() after toggle()", Filter::make("featured").toggle().checkbox()).await;
    check_filter("BaseFilter", "columnSpan array", TernaryFilter::make("is_published").column_span(json!({"md": 2, "xl": "full"}))).await;
    check_filter(
        "BaseFilter",
        "label, columnSpan, default, indicateUsing (strings)",
        TernaryFilter::make("is_published")
            .label("Published?")
            .column_span(2)
            .default(json!({"value": "1"}))
            .indicate_using(|state: &FilterState| vec![Indicator::make(format!("Pub: {}", state.get("value").and_then(Value::as_str).unwrap_or_default()))]),
    )
    .await;
    check("BaseFilter", "hidden filter is left out", posts_table().columns(title()).filters(filters![TernaryFilter::make("is_published").hidden(), TrashedFilter::make()]).default_sort("id", "asc"))
        .await;
    check_filter(
        "BaseFilter",
        "query() closure with $data",
        Filter::make("rated")
            .form(schema![TextInput::make("min").numeric()])
            .query(|state: &FilterState| vec![Constraint::Compare("rating".into(), Operator::GreaterThanOrEquals, state.get("min").cloned().unwrap_or(Value::Null))]),
    )
    .await;
    check_filter("BaseFilter", "baseQuery() applies even when inactive", Filter::make("published_only").base_query(|_| vec![Constraint::Equals("is_published".into(), json!(true))])).await;
    check_filter(
        "Indicator",
        "label() override, removeField, removable(false)",
        TernaryFilter::make("is_published")
            .indicate_using(|_| vec![Indicator::make("x").label("Published only").remove_field("value"), Indicator::make("Locked").removable(false), Indicator::make("plain string")]),
    )
    .await;

    // A bulk entry's schema stays an action.
    let entry: ActionItem = noop_bulk("archive").into();
    assert_eq!(alfakit::actions::schemas(&[entry], &ActionContext::new(scope()))[0]["name"], "archive");
    let _ = |cell: &Cell| cell.text();
}
