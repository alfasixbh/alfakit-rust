//! Columns against the PHP fixtures (`fixtures/tables/*Column.json`): each case's column is
//! built in Rust, rendered over the same seeded SQLite data, and compared as JSON.

mod common;

use alfakit::prelude::*;
use alfakit::tables::{Cell, Column, ColumnOption};
use common::tables::*;
use laravel::Application;
use laravel::time::Timestamp;
use serde_json::{Value, json};

/// Renders a column wrapped like the fixture generator (`Table::make()->query(Post::query())
/// ->columns([$column])->defaultSort('id')`) and compares the column and its cells.
async fn check(file: &str, name: &str, column: impl Column) {
    Box::pin(check_column(file, name, Box::new(column))).await
}

async fn check_column(file: &str, name: &str, column: Box<dyn Column>) {
    let case = case(file, name);
    let column_name = column.name().to_owned();
    let table = wrap(Table::new().columns(vec![column]).default_sort("id", "asc"));
    let schema = render(table, &state_of(&case)).await;
    let mut view = column_view(&schema, &column_name);
    let expected = &case["json"];

    // Extra keys a case picked from the table.
    for key in expected.as_object().unwrap().keys().filter(|key| *key != "column" && *key != "cells") {
        view[key] = schema.get(key).cloned().unwrap_or(Value::Null);
    }

    assert_json(&view, expected, &format!("{file} / {name}"));
}

/// Compares the keys a table case's JSON lists.
async fn check_table(file: &str, name: &str, table: Table) {
    Box::pin(check_table_boxed(file, name, table)).await
}

async fn check_table_boxed(file: &str, name: &str, table: Table) {
    let case = case(file, name);
    let schema = render(table, &state_of(&case)).await;
    let keys = expected_keys(&case);

    assert_json(&pick(&schema, &keys.iter().map(String::as_str).collect::<Vec<_>>()), &case["json"], &format!("{file} / {name}"));
}

fn posts_table() -> Table {
    wrap(Table::new().default_sort("id", "asc"))
}

#[laravel::test(app = common::tables::create)]
async fn columns_match_the_php_fixtures(app: Application) {
    seed().await;
    app.travel_to("2026-01-15T12:00:00Z".parse::<Timestamp>().unwrap());

    // ------------------------------------------------------------ TextColumn
    check("TextColumn", "plain", TextColumn::make("title")).await;
    check("TextColumn", "null state with placeholder", TextColumn::make("rating").placeholder("n/a")).await;
    check(
        "TextColumn",
        "badge, color closure, icon, iconPosition, iconColor",
        TextColumn::make("status")
            .badge()
            .color_using(|cell: &Cell| match cell.text().as_str() {
                "draft" => Some("gray".into()),
                "published" => Some("success".into()),
                _ => None,
            })
            .icon("circle")
            .icon_after()
            .icon_color("primary"),
    )
    .await;
    check("TextColumn", "size, weight, fontFamily, lineClamp, wrap", TextColumn::make("content").size("lg").weight("bold").font_family("mono").line_clamp(2).wrap()).await;
    check("TextColumn", "copyable with message and duration", TextColumn::make("slug").copyable().copy_message("Copied!").copy_message_duration(1500)).await;
    check("TextColumn", "copyable(message:, duration:)", TextColumn::make("slug").copyable().copy_message("Done").copy_message_duration(800)).await;
    check_table(
        "TextColumn",
        "description below / above",
        posts_table()
            .paginated([2])
            .columns(columns![TextColumn::make("title").description_using(|cell: &Cell| cell.record.text("slug")), TextColumn::make("status").description("Status").description_above(),]),
    )
    .await;
    check("TextColumn", "date()", TextColumn::make("published_at").date()).await;
    check("TextColumn", "date(format, timezone)", TextColumn::make("published_at").date_format("d/m/Y H:i").timezone("Asia/Karachi")).await;
    check("TextColumn", "dateTime()", TextColumn::make("published_at").date_time()).await;
    check("TextColumn", "time()", TextColumn::make("published_at").time()).await;
    check("TextColumn", "timezone()", TextColumn::make("published_at").date_time().timezone("America/New_York")).await;
    check("TextColumn", "since()", TextColumn::make("published_at").since()).await;
    let published = |cell: &Cell| cell.record.get("published_at").cloned().unwrap_or(Value::Null);
    check_table(
        "TextColumn",
        "isoDate / isoDateTime / isoTime",
        posts_table().paginated([2]).columns(columns![
            TextColumn::make("a").get_state_using(published).iso_date(None),
            TextColumn::make("b").get_state_using(published).iso_date_time(Some("LLLL")),
            TextColumn::make("c").get_state_using(published).iso_time(None),
        ]),
    )
    .await;
    check_table(
        "TextColumn",
        "date tooltips",
        posts_table().paginated([1]).columns(columns![
            TextColumn::make("a").get_state_using(published).since().date_tooltip(None),
            TextColumn::make("b").get_state_using(published).date().date_time_tooltip(None),
            TextColumn::make("c").get_state_using(published).date().time_tooltip(None),
            TextColumn::make("d").get_state_using(published).date().iso_date_tooltip(None),
            TextColumn::make("e").get_state_using(published).date().iso_date_time_tooltip(None),
            TextColumn::make("f").get_state_using(published).date().iso_time_tooltip(None),
            TextColumn::make("g").get_state_using(published).date_time().since_tooltip(),
            TextColumn::make("h").get_state_using(published).date().date_tooltip(None).tooltip("explicit wins"),
        ]),
    )
    .await;
    check("TextColumn", "money()", TextColumn::make("rating").money("USD")).await;
    check("TextColumn", "money(divideBy, locale, decimals)", TextColumn::make("rating").money("EUR").divide_by(100.0).locale("de").decimal_places(3)).await;
    check("TextColumn", "money(inMinorUnits)", TextColumn::make("rating").money("JPY").in_minor_units()).await;
    let scaled = |cell: &Cell| cell.record.get("rating").and_then(Value::as_f64).map_or(Value::Null, |rating| json!(rating * 1234.5678));
    check("TextColumn", "numeric()", TextColumn::make("rating").get_state_using(scaled).numeric()).await;
    check(
        "TextColumn",
        "numeric(decimals, separators, max, locale)",
        TextColumn::make("rating").get_state_using(scaled).numeric().decimal_places(2).separators(",", ".").max_decimal_places(3).locale("de"),
    )
    .await;
    check_table(
        "TextColumn",
        "limit / words",
        posts_table().paginated([1]).columns(columns![
            TextColumn::make("content").limit(5),
            TextColumn::make("slug").limit(3).limit_end("..."),
            TextColumn::make("w").state("one two three four").words(2),
            TextColumn::make("v").state("one two three").words(1).limit_end(" [more]"),
        ]),
    )
    .await;
    check("TextColumn", "prefix / suffix", TextColumn::make("rating").prefix("#").suffix(" pts")).await;
    check("TextColumn", "markdown", TextColumn::make("content").markdown()).await;
    check_table(
        "TextColumn",
        "html (sanitised) and html(sanitize: false)",
        posts_table()
            .paginated([1])
            .columns(columns![TextColumn::make("a").state("<b>bold</b><script>x()</script>").html(), TextColumn::make("b").state("<b>raw</b><script>x()</script>").html_unsanitized(),]),
    )
    .await;
    check("TextColumn", "list state with separator", TextColumn::make("tags_list").separator(" | ")).await;
    check_table(
        "TextColumn",
        "list state: bulleted, listWithLineBreaks, limitList, expandableLimitedList",
        posts_table().paginated([1]).columns(columns![
            TextColumn::make("tags_list").bulleted(),
            TextColumn::make("t2").get_state_using(|cell: &Cell| cell.record.get("tags_list").cloned().unwrap_or(Value::Null)).list_with_line_breaks().limit_list(1).expandable_limited_list(),
            TextColumn::make("t3").get_state_using(|cell: &Cell| cell.record.get("tags_list").cloned().unwrap_or(Value::Null)).limit_list(1).badge(),
        ]),
    )
    .await;
    check("TextColumn", "comma-separated string with separator()", TextColumn::make("csv").state("a,b,c").separator(",").badge()).await;
    check("TextColumn", "boolean()", TextColumn::make("is_published").boolean()).await;
    check("TextColumn", "formatStateUsing", TextColumn::make("title").format_state_using(|cell: &Cell| json!(format!("{} ({})", cell.text(), cell.record.text("status").unwrap_or_default())))).await;
    check("TextColumn", "nested json path", TextColumn::make("meta.color")).await;

    // ------------------------------------------------------------ Column (shared)
    check_table(
        "Column",
        "label from the name (relationship and snake case)",
        posts_table().columns(columns![TextColumn::make("author.name"), TextColumn::make("published_at"), TextColumn::make("title").label("Headline")]),
    )
    .await;
    check_table(
        "Column",
        "hidden / visible / hidden closure",
        posts_table().columns(columns![
            TextColumn::make("title"),
            TextColumn::make("slug").hidden(),
            TextColumn::make("status").visible_when(|_| false),
            TextColumn::make("rating").hidden_when(|_| false)
        ]),
    )
    .await;
    check_table("Column", "toggleable(false) and toggled hidden by default", posts_table().columns(columns![TextColumn::make("title"), TextColumn::make("status").toggled_hidden_by_default()])).await;
    check_table(
        "Column",
        "visibleFrom / hiddenFrom (unknown breakpoints dropped)",
        posts_table().columns(columns![TextColumn::make("title").visible_from("md"), TextColumn::make("status").hidden_from("2xl"), TextColumn::make("rating").visible_from("huge")]),
    )
    .await;
    check("Column", "sortable([columns]) orders by each", TextColumn::make("title").sortable_by(["status", "title"])).await;
    check("Column", "searchable([columns]) searches each (or)", TextColumn::make("title").searchable_in(["slug", "author.email"])).await;
    check("Column", "forceSearchCaseInsensitive: lower(column) like lower(term)", TextColumn::make("title").searchable()).await;
    check("Column", "forceSearchCaseInsensitive on a relationship column", TextColumn::make("author.name").searchable()).await;
    check("Column", "splitIndividualSearchTerms on the column", TextColumn::make("title").searchable_individually(true).split_individual_search_terms(true)).await;
    check_table(
        "Column",
        "splitIndividualSearchTerms(false) beats the table setting",
        posts_table().split_individual_search_terms(true).columns(columns![TextColumn::make("title").searchable_individually(true).split_individual_search_terms(false)]),
    )
    .await;
    check("Column", "width, grow(false), wrapHeader, headerTooltip", TextColumn::make("title").width("12rem").grow(false).wrap_header().header_tooltip("The title")).await;
    check(
        "Column",
        "extraHeaderAttributes and extraCellAttributes (merge)",
        TextColumn::make("title")
            .extra_header_attributes(json!({"class": "w-1"}))
            .extra_header_attributes(json!({"data-x": "y"}))
            .extra_cell_attributes_using(|cell: &Cell| json!({"data-id": cell.record.key}))
            .extra_cell_attributes(json!({"class": "font-mono"})),
    )
    .await;
    check(
        "Column",
        "url + openUrlInNewTab, unsafe urls dropped",
        TextColumn::make("title")
            .url_using(|cell: &Cell| Some(if cell.record.key == json!(2) { "javascript:alert(1)".into() } else { format!("/posts/{}", cell.record.key_string()) }))
            .open_url_in_new_tab(),
    )
    .await;
    check("Column", "url(string, newTab: true)", TextColumn::make("title").url("https://example.com/x").open_url_in_new_tab()).await;
    check_table("Column", "action name / Action instance", posts_table().paginated([2]).columns(columns![TextColumn::make("title").action("edit"), TextColumn::make("status").action("preview")]))
        .await;
    check("Column", "tooltip closure", TextColumn::make("title").tooltip_using(|cell: &Cell| cell.record.text("status"))).await;
    check("Column", "disabledClick drops url and action", TextColumn::make("title").url("/x").action("edit").disabled_click_when(|cell: &Cell| cell.record.key == json!(1))).await;
    check(
        "Column",
        "rowLoop and index in closures",
        TextColumn::make("title")
            .format_state_using(|cell: &Cell| json!(format!("{}/{} {} #{}{}", cell.row.iteration(), cell.row.count, cell.text(), cell.row.index, if cell.row.last() { " (last)" } else { "" }))),
    )
    .await;
    check("Column", "summarize() (see Summarizer fixtures)", TextColumn::make("rating").summarize([Sum::make()])).await;

    // ------------------------------------------------------------ IconColumn
    check("IconColumn", "boolean defaults", IconColumn::make("is_published").boolean()).await;
    check("IconColumn", "boolean with custom icons/colors", IconColumn::make("is_published").boolean().true_icon("thumbs-up").false_icon("thumbs-down").true_color("info").false_color("gray")).await;
    check(
        "IconColumn",
        "state is the icon name",
        IconColumn::make("icon").get_state_using(|cell: &Cell| json!(if cell.record.get("is_published") == Some(&json!(true)) { "heroicon-o-check" } else { "x" })),
    )
    .await;
    check(
        "IconColumn",
        "icon and color closures, size, wrap",
        IconColumn::make("status")
            .icon_using(|cell: &Cell| Some(if cell.text() == "draft" { "pencil" } else { "circle-check" }.into()))
            .color_using(|cell: &Cell| Some(if cell.text() == "draft" { "gray" } else { "success" }.into()))
            .size("lg")
            .wrap(),
    )
    .await;
    check("IconColumn", "size enum", IconColumn::make("is_published").boolean().size("xl")).await;
    check("IconColumn", "list state: one icon per item", IconColumn::make("tags_list").icon_using(|cell: &Cell| Some(if cell.text() == "php" { "code" } else { "tag" }.into())).color("primary")).await;
    check("IconColumn", "boolean(false) / iconPosition ignored", IconColumn::make("status")).await;

    // ------------------------------------------------------------ ImageColumn
    check("ImageColumn", "list of paths and urls on the public disk", ImageColumn::make("images").disk_url("http://localhost/storage")).await;
    check(
        "ImageColumn",
        "appearance: circular, size, height, width, imageWidth/Height, alt",
        ImageColumn::make("images")
            .disk_url("http://localhost/storage")
            .circular()
            .size(40)
            .width("8rem")
            .image_width(32)
            .image_height(32)
            .alt_using(|cell: &Cell| Some(format!("Images of {}", cell.record.text("title").unwrap_or_default())))
            .extra_img_attributes(json!({"loading": "lazy"})),
    )
    .await;
    check("ImageColumn", "square", ImageColumn::make("images").disk_url("http://localhost/storage").square().size("2rem")).await;
    check(
        "ImageColumn",
        "stacked, limit, remaining text, ring, overlap, wrap",
        ImageColumn::make("images").disk_url("http://localhost/storage").stacked().limit(1).limited_remaining_text(Some("sm")).ring(2).overlap(3).wrap(),
    )
    .await;
    check("ImageColumn", "defaultImageUrl", ImageColumn::make("images").disk_url("http://localhost/storage").default_image_url("/img/placeholder.png")).await;
    check(
        "ImageColumn",
        "single path state",
        ImageColumn::make("avatar").disk_url("http://localhost/storage").get_state_using(|cell: &Cell| if cell.record.key == json!(1) { json!("avatars/1.png") } else { Value::Null }),
    )
    .await;

    // ------------------------------------------------------------ ColorColumn
    check("ColorColumn", "colour from a json path", ColorColumn::make("meta.color")).await;
    check("ColorColumn", "copyable, size, wrap", ColorColumn::make("meta.color").copyable().copy_message("Copied colour").copy_message_duration(500).size("sm").wrap()).await;
    check("ColorColumn", "text styles (weight, fontFamily, lineClamp, badge)", ColorColumn::make("meta.color").weight("bold").font_family("mono").line_clamp(1).badge()).await;

    // ------------------------------------------------------------ editable columns
    check("ToggleColumn", "plain", ToggleColumn::make("is_published")).await;
    check("ToggleColumn", "on/off colors and icons", ToggleColumn::make("is_published").on_color("success").off_color("danger").on_icon("check").off_icon("x")).await;
    check("ToggleColumn", "disabled closure + editable()", ToggleColumn::make("is_published").disabled_when(|cell: &Cell| cell.record.key == json!(1))).await;
    check("CheckboxColumn", "plain", CheckboxColumn::make("is_published")).await;
    check("CheckboxColumn", "disabled closure", CheckboxColumn::make("is_published").disabled_when(|cell: &Cell| cell.record.text("status").as_deref() == Some("archived"))).await;
    check("CheckboxColumn", "disabled for everyone", CheckboxColumn::make("is_published").disabled()).await;
    check("TextInputColumn", "plain", TextInputColumn::make("title")).await;
    check("TextInputColumn", "type number, placeholder, inputMode, step", TextInputColumn::make("rating").input_type("number").placeholder("0").input_mode("decimal").step(0.5)).await;
    check(
        "TextInputColumn",
        "prefix/suffix (per record) and icons",
        TextInputColumn::make("rating")
            .prefix_using(|cell: &Cell| Some(if cell.record.key == json!(1) { "$" } else { "" }.into()))
            .suffix("pts")
            .prefix_icon("currency-dollar")
            .prefix_icon_color("success")
            .suffix_icon("star")
            .suffix_icon_color("warning"),
    )
    .await;
    check("TextInputColumn", "prefixIconColor alone", TextInputColumn::make("rating").prefix_icon("hash").prefix_icon_color("gray")).await;
    check("TextInputColumn", "disabled and editable", TextInputColumn::make("title").disabled_when(|cell: &Cell| cell.record.get("is_published") == Some(&json!(true)))).await;

    let statuses = [("draft", "Draft"), ("published", "Published"), ("archived", "Archived")];
    check("SelectColumn", "static options (native by default)", SelectColumn::make("status").options(statuses)).await;
    check("SelectColumn", "placeholder, selectablePlaceholder(false)", SelectColumn::make("status").options(statuses).placeholder("Pick one").selectable_placeholder(false)).await;
    check(
        "SelectColumn",
        "searchableOptions, optionsLimit, allowOptionsHtml (local options)",
        SelectColumn::make("status").options(statuses).native(false).searchable_options().options_limit(2).allow_options_html(),
    )
    .await;
    check(
        "SelectColumn",
        "enum options + disableOptionWhen + descriptions/icons/colors",
        SelectColumn::make("status").rich_options([
            ColumnOption { value: "draft".into(), label: "Draft copy".into(), description: Some("Not live".into()), icon: Some("pencil".into()), ..ColumnOption::default() },
            ColumnOption { value: "published".into(), label: "Live".into(), color: Some("success".into()), ..ColumnOption::default() },
            ColumnOption { value: "archived".into(), label: "Archived".into(), disabled: true, ..ColumnOption::default() },
        ]),
    )
    .await;
    check("SelectColumn", "optionsRelationship preloaded", SelectColumn::make("category_id").options_relationship("category")).await;
    check("SelectColumn", "disabled + editable", SelectColumn::make("status").options(statuses).disabled_when(|cell: &Cell| cell.record.key == json!(1))).await;
}
