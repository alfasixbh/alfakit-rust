//! A Chart.js chart (`ChartWidget`): `line`, `bar`, `pie`, `doughnut`, `radar`, `polarArea`,
//! `bubble` or `scatter`, with an optional filter select or filters form.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{Loader, Widget, WidgetBase, WidgetContext, escape_html, widget_methods};
use crate::actions::Action;
use crate::forms::Form;
use crate::scope::{Operation, Scope};
use crate::source::BoxFuture;

/// The query-string key of a chart's filters form values: `chartFilters[{id}][field]`.
pub const FILTERS_QUERY_KEY: &str = "chartFilters";

/// The query-string key of a chart's filter select: `widgetFilters[{id}]`.
pub const FILTER_QUERY_KEY: &str = "widgetFilters";

const APPLY_LABEL: &str = "tables.filters.apply";
const RESET_LABEL: &str = "tables.filters.reset";

type FormBuilder = Arc<dyn Fn(&Scope) -> Form + Send + Sync>;
type Restyle = Arc<dyn Fn(Action) -> Action + Send + Sync>;

#[derive(Clone)]
enum Assistive {
    Text(String),
    Html(String),
}

/// A chart. Its `data` loader returns Chart.js data:
///
/// ```
/// # use alfakit::prelude::*;
/// # use serde_json::json;
/// ChartWidget::make("orders", "line").heading("Orders per month").data(|ctx| Box::pin(async move {
///     Ok(json!({ "datasets": [{ "label": "Orders", "data": [12, 19, 3] }], "labels": ["Jan", "Feb", "Mar"] }))
/// }));
/// ```
#[derive(Clone)]
pub struct ChartWidget {
    base: WidgetBase,
    chart_type: String,
    heading: Option<String>,
    description: Option<String>,
    data: Option<Loader<Value>>,
    options: Option<Value>,
    filters: Option<Vec<(String, String)>>,
    polling_interval: Option<String>,
    max_height: Option<String>,
    color: Option<String>,
    collapsible: bool,
    assistive: Option<Assistive>,
    is_empty: Option<Arc<dyn Fn(&Value) -> bool + Send + Sync>>,
    empty_heading: Option<String>,
    empty_description: Option<String>,
    empty_icon: Option<String>,
    empty_actions: Vec<Action>,
    empty_view: Option<(String, Map<String, Value>)>,
    filters_form: Option<FormBuilder>,
    deferred_filters: bool,
    apply_action: Option<Restyle>,
    reset_action: Option<Restyle>,
}

widget_methods!(ChartWidget);

impl ChartWidget {
    /// A chart of a type: `line`, `bar`, `pie`, `doughnut`, `radar`, `polarArea`, `bubble` or
    /// `scatter`.
    pub fn make(id: impl Into<String>, chart_type: impl Into<String>) -> Self {
        Self {
            base: WidgetBase::new(id, 1),
            chart_type: chart_type.into(),
            heading: None,
            description: None,
            data: None,
            options: None,
            filters: None,
            polling_interval: None,
            max_height: None,
            color: None,
            collapsible: false,
            assistive: None,
            is_empty: None,
            empty_heading: None,
            empty_description: None,
            empty_icon: None,
            empty_actions: Vec::new(),
            empty_view: None,
            filters_form: None,
            deferred_filters: false,
            apply_action: None,
            reset_action: None,
        }
    }

    /// The card's heading.
    #[must_use]
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// Text under the heading.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The Chart.js `data` (`datasets`, `labels`), per request; the loader reads
    /// `ctx.filter` and `ctx.filters`. An empty object or array shows the empty state.
    #[must_use]
    pub fn data(mut self, data: impl Fn(WidgetContext) -> BoxFuture<'static, laravel::Result<Value>> + Send + Sync + 'static) -> Self {
        self.data = Some(Arc::new(data));
        self
    }

    /// Chart.js `options`.
    #[must_use]
    pub fn options(mut self, options: Value) -> Self {
        self.options = Some(options);
        self
    }

    /// A filter select (`value`, `label`); the first is the default. The active value is
    /// `ctx.filter`, kept in the query string (`widgetFilters[{id}]`).
    #[must_use]
    pub fn filters(mut self, filters: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>) -> Self {
        self.filters = Some(filters.into_iter().map(|(value, label)| (value.into(), label.into())).collect());
        self
    }

    /// Re-renders the chart every interval (`"10s"`).
    #[must_use]
    pub fn polling_interval(mut self, interval: impl Into<String>) -> Self {
        self.polling_interval = Some(interval.into());
        self
    }

    /// The canvas's maximum height (`"300px"`).
    #[must_use]
    pub fn max_height(mut self, height: impl Into<String>) -> Self {
        self.max_height = Some(height.into());
        self
    }

    /// Theme colour of datasets that set no colours of their own.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// The user can collapse the chart to its header.
    #[must_use]
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    /// Text for screen readers in place of the canvas (escaped).
    #[must_use]
    pub fn assistive_content(mut self, text: impl Into<String>) -> Self {
        self.assistive = Some(Assistive::Text(text.into()));
        self
    }

    /// HTML for screen readers in place of the canvas (a table of the values), sent as is.
    #[must_use]
    pub fn assistive_html(mut self, html: impl Into<String>) -> Self {
        self.assistive = Some(Assistive::Html(html.into()));
        self
    }

    /// When to show the empty state, given the data (default: empty object or array).
    #[must_use]
    pub fn empty_when(mut self, condition: impl Fn(&Value) -> bool + Send + Sync + 'static) -> Self {
        self.is_empty = Some(Arc::new(condition));
        self
    }

    /// The empty state's heading.
    #[must_use]
    pub fn empty_state_heading(mut self, heading: impl Into<String>) -> Self {
        self.empty_heading = Some(heading.into());
        self
    }

    /// The empty state's text.
    #[must_use]
    pub fn empty_state_description(mut self, description: impl Into<String>) -> Self {
        self.empty_description = Some(description.into());
        self
    }

    /// The empty state's Lucide icon.
    #[must_use]
    pub fn empty_state_icon(mut self, icon: impl Into<String>) -> Self {
        self.empty_icon = Some(icon.into());
        self
    }

    /// Buttons under the empty state's text (links: they open their URL).
    #[must_use]
    pub fn empty_state_actions(mut self, actions: Vec<Action>) -> Self {
        self.empty_actions = actions;
        self
    }

    /// A registered frontend component shown in place of the default empty state.
    #[must_use]
    pub fn empty_state_view(mut self, component: impl Into<String>, data: Map<String, Value>) -> Self {
        self.empty_view = Some((component.into(), data));
        self
    }

    /// A form of filters (`HasFiltersSchema`), built per request. Its values are
    /// `ctx.filters`, kept in the query string (`chartFilters[{id}][field]`); values that
    /// fail the fields' validation fall back to the defaults.
    #[must_use]
    pub fn filters_form(mut self, form: impl Fn(&Scope) -> Form + Send + Sync + 'static) -> Self {
        self.filters_form = Some(Arc::new(form));
        self
    }

    /// The filters form applies when the user clicks "Apply", not on every change.
    #[must_use]
    pub fn deferred_filters(mut self) -> Self {
        self.deferred_filters = true;
        self
    }

    /// Restyles the filters form's "Apply" button (label, icon, colour; `visible_when` to hide).
    #[must_use]
    pub fn filters_apply_action(mut self, restyle: impl Fn(Action) -> Action + Send + Sync + 'static) -> Self {
        self.apply_action = Some(Arc::new(restyle));
        self
    }

    /// Restyles the filters form's reset button.
    #[must_use]
    pub fn filters_reset_action(mut self, restyle: impl Fn(Action) -> Action + Send + Sync + 'static) -> Self {
        self.reset_action = Some(Arc::new(restyle));
        self
    }

    /// The active select filter: the query's if it is one of the options, else the first.
    pub fn active_filter(&self, ctx: &WidgetContext) -> Option<String> {
        let filters = self.filters.as_ref()?;
        let requested = ctx.query(&format!("{FILTER_QUERY_KEY}[{}]", self.base.id));

        requested
            .filter(|requested| filters.iter().any(|(value, _)| value == requested))
            .map(str::to_owned)
            .or_else(|| filters.first().map(|(value, _)| value.clone()))
    }

    /// The filters form's values for a request: the defaults, overridden by the query's values
    /// for the form's own fields when they pass validation.
    pub async fn filter_values(&self, form: &Form, ctx: &WidgetContext) -> laravel::Result<Map<String, Value>> {
        let scope = ctx.scope.clone().with_operation(Operation::Create);
        let defaults = form.default_state(&scope);
        let prefix = format!("{FILTERS_QUERY_KEY}[{}][", self.base.id);
        let mut requested = defaults.clone();
        let mut any = false;

        for (key, value) in ctx.query.iter() {
            let Some(field) = key.strip_prefix(&prefix).and_then(|rest| rest.strip_suffix(']')) else { continue };

            if requested.contains_key(field) {
                requested.insert(field.to_owned(), Value::String(value.clone()));
                any = true;
            }
        }

        if !any {
            return Ok(defaults);
        }

        let scope = scope.with_state(requested.clone());

        Ok(match form.validated(&requested, &scope).await? {
            Ok(_) => requested,
            // The query string is user input: invalid values fall back to the defaults.
            Err(_) => defaults,
        })
    }

    fn trigger_actions(&self, scope: &Scope) -> Option<Value> {
        let mut triggers = Map::new();
        let buttons = [
            ("filtersApply", &self.apply_action, Action::make("applyFilters").label(scope.t(APPLY_LABEL)).color("primary").button()),
            ("filtersReset", &self.reset_action, Action::make("resetFilters").label(scope.t(RESET_LABEL)).color("gray")),
        ];

        for (key, restyle, action) in buttons {
            // Only restyled buttons are sent; the others keep the renderer's look.
            let Some(restyle) = restyle else { continue };
            let action = restyle(action);

            if !action.is_visible_for(None, scope) {
                triggers.insert(key.into(), json!({ "hidden": true }));

                continue;
            }

            let schema = action.schema_for(None, scope);
            let mut look = Map::new();

            for name in ["label", "icon", "iconPosition", "color", "variant", "outlined", "size", "badge", "badgeColor", "tooltip", "disabled", "extraAttributes"] {
                if let Some(value) = schema.get(name).filter(|value| !value.is_null()) {
                    look.insert(name.into(), value.clone());
                }
            }

            triggers.insert(key.into(), Value::Object(look));
        }

        (!triggers.is_empty()).then_some(Value::Object(triggers))
    }

    fn empty_state(&self, scope: &Scope) -> Value {
        let mut state = Map::new();
        let actions: Vec<Value> = self.empty_actions.iter().filter(|action| action.is_visible_for(None, scope)).map(|action| action.schema_for(None, scope)).collect();

        if let Some(heading) = &self.empty_heading {
            state.insert("heading".into(), json!(heading));
        }

        if let Some(description) = &self.empty_description {
            state.insert("description".into(), json!(description));
        }

        if let Some(icon) = &self.empty_icon {
            state.insert("icon".into(), json!(icon));
        }

        if !actions.is_empty() {
            state.insert("actions".into(), Value::Array(actions));
        }

        if let Some((view, data)) = &self.empty_view {
            state.insert("view".into(), json!(view));

            if !data.is_empty() {
                state.insert("viewData".into(), Value::Object(data.clone()));
            }
        }

        if state.is_empty() { Value::Null } else { Value::Object(state) }
    }
}

impl Widget for ChartWidget {
    fn base(&self) -> &WidgetBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "Chart"
    }

    fn props(&self, mut ctx: WidgetContext) -> BoxFuture<'_, laravel::Result<Map<String, Value>>> {
        Box::pin(async move {
            ctx.filter = self.active_filter(&ctx);

            let filters_form = match &self.filters_form {
                Some(build) => {
                    let scope = ctx.scope.clone().with_operation(Operation::Create);
                    let form = build(&scope);
                    let values = self.filter_values(&form, &ctx).await?;

                    ctx.filters = values.clone();

                    let block = form.block(&scope, "create", values, Vec::new());

                    Some(json!({
                        "components": block["components"],
                        "state": block["state"],
                        "columns": block["columns"],
                        "deferred": if self.deferred_filters { json!(true) } else { Value::Null },
                        "queryKey": FILTERS_QUERY_KEY,
                        "triggerActions": self.trigger_actions(&ctx.scope),
                    }))
                }
                None => None,
            };

            let scope = ctx.scope.clone();
            let filter = ctx.filter.clone();
            let data = match &self.data {
                Some(load) => load(ctx).await?,
                None => json!([]),
            };
            let empty = match &self.is_empty {
                Some(condition) => condition(&data),
                None => match &data {
                    Value::Array(items) => items.is_empty(),
                    Value::Object(map) => map.is_empty(),
                    Value::Null => true,
                    _ => false,
                },
            };
            let mut props = Map::new();

            props.insert("chartType".into(), json!(self.chart_type));
            props.insert("heading".into(), json!(self.heading));
            props.insert("description".into(), json!(self.description));
            props.insert(
                "assistiveContent".into(),
                match (&self.assistive, empty) {
                    (Some(Assistive::Text(text)), false) => json!(escape_html(text)),
                    (Some(Assistive::Html(html)), false) => json!(html),
                    _ => Value::Null,
                },
            );
            props.insert("data".into(), if empty { json!([]) } else { data });
            props.insert("options".into(), self.options.clone().unwrap_or(Value::Null));
            props.insert(
                "filters".into(),
                match &self.filters {
                    Some(filters) => filters.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect(),
                    None => Value::Null,
                },
            );
            props.insert("filter".into(), json!(filter));
            props.insert("pollingInterval".into(), json!(self.polling_interval));
            props.insert("maxHeight".into(), json!(self.max_height));
            props.insert("color".into(), json!(self.color));
            props.insert("collapsible".into(), if self.collapsible { json!(true) } else { Value::Null });
            props.insert("filtersForm".into(), filters_form.unwrap_or(Value::Null));
            props.insert("empty".into(), if empty { json!(true) } else { Value::Null });
            props.insert("emptyState".into(), if empty { self.empty_state(&scope) } else { Value::Null });

            Ok(props)
        })
    }
}
