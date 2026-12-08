//! Widget schemas against the PHP package's golden fixtures (`tests/fixtures/widgets`).
//! PHP derives widget ids from class names (`fx-widgets-kpi-stats`); here they are given.

use std::collections::HashMap;
use std::sync::Arc;

use alfakit::actions::Action;
use alfakit::prelude::*;
use alfakit::widgets::{self, Render, grid_columns};
use serde_json::{Value, json};

fn fixture(file: &str, case: &str) -> Value {
    let path = format!("{}/tests/fixtures/widgets/{file}.json", env!("CARGO_MANIFEST_DIR"));
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

    fixture["cases"].as_array().unwrap().iter().find(|candidate| candidate["name"] == case).unwrap_or_else(|| panic!("no case {case} in {file}"))["json"].clone()
}

fn ctx() -> WidgetContext {
    WidgetContext::new(Scope::new("admin", PanelUser::default()))
}

fn ctx_with(query: &[(&str, &str)]) -> WidgetContext {
    ctx().with_query(query.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect::<HashMap<_, _>>())
}

async fn schema(widget: &dyn Widget, ctx: WidgetContext) -> Value {
    widgets::schema(widget, ctx).await.unwrap()
}

// ---------------------------------------------------------------- Stat

#[test]
fn stats_match_php() {
    let cases: Vec<(&str, Stat)> = vec![
        ("minimal_int", Stat::make("Orders", 120)),
        ("float_value", Stat::make("Ratio", 0.25)),
        ("bool_value", Stat::make("Paid", true)),
        ("null_value_kept", Stat::make("Refunds", Value::Null)),
        ("null_value_placeholder", Stat::make("Refunds", Value::Null).placeholder("—")),
        ("empty_string_placeholder", Stat::make("Refunds", "").placeholder("n/a")),
        ("placeholder_ignored_when_value", Stat::make("Refunds", 0).placeholder("n/a")),
        ("description_icon_color", Stat::make("Revenue", "$12,340").description("+12%").description_icon("trending-up").description_color("success")),
        ("description_icon_after_string", Stat::make("A", 1).description("x").description_icon("arrow-down").description_icon_position("after")),
        ("description_icon_before_not_sent", Stat::make("A", 1).description_icon("arrow-up").description_icon_position("before")),
        ("description_icon_bad_position", Stat::make("A", 1).description_icon("arrow-up").description_icon_position("sideways")),
        ("color_also_chart_color", Stat::make("A", 1).color("success").chart([1, 2, 3])),
        ("chart_color_override", Stat::make("A", 1).color("success").chart([1, 2]).chart_color("danger")),
        ("chart_keyed_becomes_list", Stat::make("A", 1).chart([json!(3), json!(5), json!(1.5)])),
        ("chart_empty_array", Stat::make("A", 1).chart(Vec::<i32>::new())),
        ("url_new_tab", Stat::make("A", 1).url("https://example.com", true)),
        ("url_unsafe_dropped", Stat::make("A", 1).url("javascript:alert(1)", true)),
        ("extra_attributes", Stat::make("A", 1).extra_attributes(json!({ "class": "ring-1", "data-x": "y" }).as_object().cloned().unwrap())),
        (
            "everything",
            Stat::make("Revenue", 1234)
                .placeholder("—")
                .description("Up")
                .description_icon("trending-up")
                .description_icon_position("after")
                .description_color("success")
                .color("primary")
                .icon("dollar-sign")
                .chart([1, 2])
                .chart_color("info")
                .url("/r", false)
                .extra_attributes(json!({ "id": "rev" }).as_object().cloned().unwrap()),
        ),
    ];

    for (case, stat) in cases {
        assert_eq!(stat.to_schema(), fixture("stat", case), "{case}");
    }
}

#[test]
fn unsafe_urls_are_dropped() {
    for url in ["javascript:alert(1)", "JaVa\tScript:alert(1)", "javascript&colon;alert(1)", "data:text/html,x", "vbscript:x"] {
        assert!(Stat::make("A", 1).url(url, false).to_schema().get("url").is_none(), "{url}");
    }

    for url in ["/r", "https://example.com", "mailto:a@b.c", "tel:+1", "?page=2", "#top"] {
        assert_eq!(Stat::make("A", 1).url(url, false).to_schema()["url"], url);
    }
}

// ---------------------------------------------------------------- StatsOverviewWidget

fn kpi_stats() -> StatsOverviewWidget {
    StatsOverviewWidget::make("fx-widgets-kpi-stats")
        .sort(2)
        .heading("Key figures")
        .description("Last 30 days")
        .polling_interval("10s")
        .columns(3)
        .stats(|_| {
            Box::pin(async {
                Ok(vec![
                    Stat::make("Revenue", "$12,340").description("+12%").description_icon("trending-up").color("success").chart([3, 5, 2, 8]),
                    Stat::make("Orders", 120).description("3% down").description_icon("trending-down").description_icon_position("after").description_color("danger").icon("shopping-cart"),
                    Stat::make("Refunds", Value::Null).placeholder("—"),
                ])
            })
        })
}

#[tokio::test]
async fn stats_overview_widgets_match_php() {
    assert_eq!(schema(&kpi_stats(), ctx()).await, fixture("stats-overview-widget", "full"));
    assert_eq!(widgets::lazy_schema(&kpi_stats()), fixture("stats-overview-widget", "lazy_placeholder"));

    let responsive = StatsOverviewWidget::make("fx-widgets-responsive-stats")
        .columns(json!({ "md": 2, "xl": 4 }))
        .column_span(json!({ "default": "full", "lg": 1 }))
        .stats(|_| Box::pin(async { Ok(vec![Stat::make("A", 1), Stat::make("B", 2.5)]) }));
    assert_eq!(schema(&responsive, ctx()).await, fixture("stats-overview-widget", "responsive_columns_and_span"));

    let empty = StatsOverviewWidget::make("fx-widgets-empty-stats");
    assert_eq!(schema(&empty, ctx()).await, fixture("stats-overview-widget", "no_stats"));
}

// ---------------------------------------------------------------- Widget envelope and custom widgets

fn sales_map() -> CustomWidget {
    CustomWidget::make("fx-widgets-sales-map", "SalesMap").sort(3).column_span(2).view_data(|ctx| {
        Box::pin(async move { Ok(json!({ "regions": { "north": 3, "south": 1 }, "record": ctx.scope.record.map(|record| record.key) })) })
    })
}

#[tokio::test]
async fn custom_widgets_match_php() {
    assert_eq!(schema(&sales_map(), ctx()).await, fixture("widget", "custom_component_view"));
    assert_eq!(widgets::lazy_schema(&sales_map()), fixture("widget", "lazy_placeholder"));

    let scope = Scope::new("admin", PanelUser::default()).with_record(alfakit::Record::new(1, serde_json::Map::new()));
    assert_eq!(schema(&sales_map(), WidgetContext::new(scope)).await, fixture("widget", "custom_component_with_record"));

    let eager = CustomWidget::make("fx-widgets-eager-map", "EagerMap").lazy(false).sort(1);
    assert!(!eager.is_lazy());
    assert_eq!(schema(&eager, ctx()).await["props"], json!([]));
}

#[test]
fn column_spans_match_php() {
    let span = |value: Value| widgets::lazy_schema(&CustomWidget::make("x", "X").column_span(value))["columnSpan"].clone();

    assert_eq!(span(json!(2)), fixture("widget", "column_span_int")["columnSpan"]);
    assert_eq!(span(json!("full")), fixture("widget", "column_span_full")["columnSpan"]);
    assert_eq!(span(json!({ "default": "full", "md": 1, "xl": null })), fixture("widget", "column_span_array")["columnSpan"]);
    assert_eq!(grid_columns(&json!(4)), json!({ "default": 1, "lg": 4 }));
}

// ---------------------------------------------------------------- ChartWidget

fn sales_data() -> Value {
    json!({ "datasets": [{ "label": "Sales", "data": [10, 20, 30] }], "labels": ["A", "B", "C"] })
}

#[tokio::test]
async fn chart_types_match_php() {
    for (kind, id) in [("line", "line"), ("bar", "bar"), ("pie", "pie"), ("doughnut", "doughnut"), ("radar", "radar"), ("polarArea", "polar-area")] {
        let chart = ChartWidget::make(format!("fx-widgets-{id}-type-chart"), kind).data(|_| Box::pin(async { Ok(sales_data()) }));

        assert_eq!(schema(&chart, ctx()).await, fixture("chart-widget", &format!("type_{kind}")), "{kind}");
    }

    for kind in ["bubble", "scatter"] {
        let chart = ChartWidget::make(format!("fx-widgets-{kind}-type-chart"), kind)
            .data(|_| Box::pin(async { Ok(json!({ "datasets": [{ "label": "Points", "data": [{ "x": 1, "y": 2, "r": 5 }, { "x": 2.5, "y": -1, "r": 10 }] }] })) }));

        assert_eq!(schema(&chart, ctx()).await, fixture("chart-widget", &format!("type_{kind}")), "{kind}");
    }
}

#[tokio::test]
async fn chart_options_and_display_match_php() {
    let chart = ChartWidget::make("fx-widgets-options-chart", "bar")
        .heading("Revenue")
        .description("Gross, in USD")
        .polling_interval("5s")
        .max_height("300px")
        .color("success")
        .collapsible()
        .options(json!({ "plugins": { "legend": { "display": false } }, "scales": { "y": { "beginAtZero": true } } }))
        .column_span("full")
        .data(|_| {
            Box::pin(async {
                Ok(json!({
                    "datasets": [{ "label": "Gross", "data": [1.5, 2, 0], "backgroundColor": "#36A2EB" }, { "label": "Net", "data": { "Jan": 1, "Feb": 1.2 }, "stack": "a" }],
                    "labels": ["Jan", "Feb", "Mar"],
                }))
            })
        });

    assert_eq!(schema(&chart, ctx()).await, fixture("chart-widget", "options_and_display"));
    assert_eq!(widgets::lazy_schema(&chart), fixture("chart-widget", "lazy_placeholder"));
}

fn filtered_chart() -> ChartWidget {
    ChartWidget::make("fx-widgets-filtered-chart", "bar")
        .filters([("week", "Last week"), ("month", "Last month"), ("year", "This year")])
        .data(|ctx| Box::pin(async move { Ok(json!({ "datasets": [{ "label": format!("Filter: {}", ctx.filter.unwrap_or_default()), "data": [1] }], "labels": ["x"] })) }))
}

#[tokio::test]
async fn chart_select_filter_matches_php() {
    assert_eq!(schema(&filtered_chart(), ctx()).await, fixture("chart-widget", "select_filters_default_first"));
    assert_eq!(schema(&filtered_chart(), ctx_with(&[("widgetFilters[fx-widgets-filtered-chart]", "year")])).await, fixture("chart-widget", "select_filter_from_query"));
    assert_eq!(schema(&filtered_chart(), ctx_with(&[("widgetFilters[fx-widgets-filtered-chart]", "decade")])).await, fixture("chart-widget", "select_filter_unknown_value_falls_back"));
    // Another widget's filter is not this one's.
    assert_eq!(schema(&filtered_chart(), ctx_with(&[("widgetFilters[other]", "year")])).await["filter"], "week");
}

#[tokio::test]
async fn chart_empty_states_match_php() {
    let empty = ChartWidget::make("fx-widgets-empty-chart", "line")
        .heading("Nothing yet")
        .empty_state_heading("No orders")
        .empty_state_description("Orders will show here.")
        .empty_state_icon("chart-line")
        .assistive_content("never sent when empty")
        .empty_state_actions(vec![Action::make("import").label("Import orders").url("/admin/import"), Action::make("hiddenOne").visible_when(|_, _| false)])
        .data(|_| Box::pin(async { Ok(json!([])) }));
    assert_eq!(schema(&empty, ctx()).await, fixture("chart-widget", "empty_state_full"));

    let bare = ChartWidget::make("fx-widgets-bare-empty-chart", "pie").data(|_| Box::pin(async { Ok(json!([])) }));
    assert_eq!(schema(&bare, ctx()).await, fixture("chart-widget", "empty_state_bare"));

    let view = ChartWidget::make("fx-widgets-empty-view-chart", "doughnut")
        .empty_state_view("NoChartData", json!({ "hint": "Try another range" }).as_object().cloned().unwrap())
        .data(|_| Box::pin(async { Ok(json!([])) }));
    assert_eq!(schema(&view, ctx()).await, fixture("chart-widget", "empty_state_view"));

    let custom = ChartWidget::make("fx-widgets-custom-empty-chart", "line")
        .empty_when(|data| data["datasets"][0]["data"] == json!([]))
        .data(|_| Box::pin(async { Ok(json!({ "datasets": [{ "label": "A", "data": [] }], "labels": [] })) }));
    assert_eq!(schema(&custom, ctx()).await, fixture("chart-widget", "custom_is_empty"));
}

#[tokio::test]
async fn chart_assistive_content_matches_php() {
    let data = || json!({ "datasets": [{ "data": [60, 40], "backgroundColor": ["#f00", "#0f0"] }], "labels": ["Red", "Green"] });
    let text = ChartWidget::make("fx-widgets-assistive-chart", "pie").assistive_content("Red 60% & <Green> 40%").data(move |_| Box::pin(async move { Ok(data()) }));
    assert_eq!(schema(&text, ctx()).await, fixture("chart-widget", "assistive_content_text_escaped"));

    let html = ChartWidget::make("fx-widgets-assistive-html-chart", "pie")
        .assistive_html("<table><tr><td>Red</td><td>60</td></tr></table>")
        .data(move |_| Box::pin(async move { Ok(data()) }));
    assert_eq!(schema(&html, ctx()).await, fixture("chart-widget", "assistive_content_htmlable"));
}

/// The PHP fixture's form has a DatePicker (another agent's field): the same form with a
/// Select only, compared key by key.
fn form_filters_chart(deferred: bool) -> ChartWidget {
    let chart = ChartWidget::make("fx-widgets-form-filters-chart", "line")
        .heading("Filtered")
        .filters_form(|_| Form::new().schema(schema![Select::make("range").options([("d", "Daily"), ("w", "Weekly")]).default("d").required()]))
        .data(|ctx| Box::pin(async move { Ok(json!({ "datasets": [{ "label": serde_json::to_string(&ctx.filters).unwrap(), "data": [1] }], "labels": ["x"] })) }));

    if deferred { chart.deferred_filters().filters_apply_action(|action| action.label("Update chart").icon("refresh-cw")).filters_reset_action(|action| action.visible_when(|_, _| false)) } else { chart }
}

#[tokio::test]
async fn chart_filters_form_follows_php() {
    let expected = fixture("chart-widget", "filters_schema_defaults");
    let actual = schema(&form_filters_chart(false), ctx()).await;

    assert_eq!(actual["filtersForm"]["state"], json!({ "range": "d" }));
    assert_eq!(actual["filtersForm"]["components"][0], expected["filtersForm"]["components"][1]);
    for key in ["columns", "deferred", "queryKey", "triggerActions"] {
        assert_eq!(actual["filtersForm"][key], expected["filtersForm"][key], "{key}");
    }

    // From the query string, for this widget's own fields; invalid values fall back.
    let from_query = schema(&form_filters_chart(false), ctx_with(&[("chartFilters[fx-widgets-form-filters-chart][range]", "w"), ("chartFilters[fx-widgets-form-filters-chart][unknown]", "x")])).await;
    assert_eq!(from_query["filtersForm"]["state"], json!({ "range": "w" }));
    assert_eq!(from_query["data"]["datasets"][0]["label"], r#"{"range":"w"}"#);

    let invalid = schema(&form_filters_chart(false), ctx_with(&[("chartFilters[fx-widgets-form-filters-chart][range]", "zzz")])).await;
    assert_eq!(invalid["filtersForm"]["state"], json!({ "range": "d" }));

    let other = schema(&form_filters_chart(false), ctx_with(&[("chartFilters[someone-else][range]", "w")])).await;
    assert_eq!(other["filtersForm"]["state"], json!({ "range": "d" }));

    let deferred = schema(&form_filters_chart(true), ctx()).await;
    let expected = fixture("chart-widget", "filters_schema_deferred_trigger_actions");
    assert_eq!(deferred["filtersForm"]["deferred"], true);
    assert_eq!(deferred["filtersForm"]["triggerActions"]["filtersReset"], expected["filtersForm"]["triggerActions"]["filtersReset"]);
    assert_eq!(deferred["filtersForm"]["triggerActions"]["filtersApply"]["label"], "Update chart");
    assert_eq!(deferred["filtersForm"]["triggerActions"]["filtersApply"]["icon"], "refresh-cw");
}

// ---------------------------------------------------------------- grids, lazy loads and polls

fn orders_chart() -> ChartWidget {
    ChartWidget::make("fx-widgets-orders-chart", "line")
        .sort(1)
        .heading("Orders per month")
        .data(|_| Box::pin(async { Ok(json!({ "datasets": [{ "label": "Orders", "data": [12, 19, 3] }], "labels": ["Jan", "Feb", "Mar"] })) }))
}

fn dashboard_widgets() -> Vec<Arc<dyn Widget>> {
    vec![
        Arc::new(kpi_stats()),
        Arc::new(orders_chart()),
        Arc::new(sales_map()),
        Arc::new(CustomWidget::make("fx-widgets-eager-map", "EagerMap").lazy(false).sort(1)),
        Arc::new(StatsOverviewWidget::make("fx-widgets-hidden-stats").visible_when(|_| false)),
    ]
}

fn dashboard_case(case: &str) -> Value {
    fixture("dashboard", case)
}

#[tokio::test]
async fn dashboard_grid_matches_php() {
    let grid = widgets::grid("widgets", &json!(2), &dashboard_widgets(), &ctx(), Render::Placeholders).await.unwrap().unwrap();

    assert_eq!(json!([grid]), dashboard_case("panel_widgets_lazy_placeholders")["page.content"]);
}

#[tokio::test]
async fn lazy_load_matches_php() {
    let widgets = dashboard_widgets();
    let lazy = widgets::lazy_components(&[&widgets], &ctx()).await.unwrap();

    assert_eq!(serde_json::Value::Object(lazy), dashboard_case("panel_widgets_deferred_lazy_load")["alfakitLazy"]);
}

#[tokio::test]
async fn partial_reload_renders_lazy_widgets_in_place() {
    let widgets: Vec<Arc<dyn Widget>> = vec![Arc::new(kpi_stats()), Arc::new(sales_map())];
    let grid = widgets::grid("widgets", &json!(2), &widgets, &ctx(), Render::InPlace).await.unwrap().unwrap();

    assert_eq!(json!([grid]), dashboard_case("partial_reload_renders_lazy_in_place")["page.content"]);
}

#[tokio::test]
async fn poll_renders_only_named_widgets() {
    let widgets: Vec<Arc<dyn Widget>> = vec![Arc::new(kpi_stats()), Arc::new(sales_map())];
    let targets = vec!["widget:fx-widgets-kpi-stats".to_owned(), "widget:unknown".to_owned()];
    let polled = widgets::poll_components(&[&widgets], &targets, &ctx()).await.unwrap();

    assert_eq!(serde_json::Value::Object(polled), dashboard_case("poll_widget")["alfakitPoll"]);
}

#[tokio::test]
async fn hidden_widgets_and_empty_grids_are_left_out() {
    let hidden: Vec<Arc<dyn Widget>> = vec![Arc::new(StatsOverviewWidget::make("secret").visible_when(|_| false))];

    assert!(widgets::grid("widgets", &json!(2), &hidden, &ctx(), Render::Placeholders).await.unwrap().is_none());
    assert!(!widgets::has_lazy(&[&hidden], &ctx().scope));
    assert!(widgets::lazy_components(&[&hidden], &ctx()).await.unwrap().is_empty());
}
