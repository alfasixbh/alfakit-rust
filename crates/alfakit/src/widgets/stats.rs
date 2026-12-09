//! A row of KPI cards (`StatsOverviewWidget`), each a [`Stat`].

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{Loader, Widget, WidgetBase, WidgetContext, safe_url, widget_methods};
use crate::source::BoxFuture;

/// One KPI card: a label and a value, with an optional description, icon, colour and
/// sparkline.
#[derive(Clone, Debug)]
pub struct Stat {
    label: String,
    value: Value,
    placeholder: Option<String>,
    description: Option<String>,
    description_icon: Option<String>,
    description_icon_after: bool,
    description_color: Option<String>,
    color: Option<String>,
    icon: Option<String>,
    chart: Option<Vec<Value>>,
    chart_color: Option<String>,
    url: Option<String>,
    new_tab: bool,
    extra_attributes: Map<String, Value>,
}

impl Stat {
    /// `Stat::make("Orders", 120)`; the value may be a number, text, a boolean or null.
    pub fn make(label: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            placeholder: None,
            description: None,
            description_icon: None,
            description_icon_after: false,
            description_color: None,
            color: None,
            icon: None,
            chart: None,
            chart_color: None,
            url: None,
            new_tab: false,
            extra_attributes: Map::new(),
        }
    }

    /// Shown instead of the value when it is null or empty text.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Text under the value.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A Lucide icon before the description.
    #[must_use]
    pub fn description_icon(mut self, icon: impl Into<String>) -> Self {
        self.description_icon = Some(icon.into());
        self
    }

    /// `description_icon_position("after")` puts the icon after the description.
    #[must_use]
    pub fn description_icon_position(mut self, position: &str) -> Self {
        self.description_icon_after = position == "after";
        self
    }

    /// The description's colour.
    #[must_use]
    pub fn description_color(mut self, color: impl Into<String>) -> Self {
        self.description_color = Some(color.into());
        self
    }

    /// The card's colour (`primary`, `success`, `danger`…); also the sparkline's by default.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// A Lucide icon in the card's corner.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The sparkline's points.
    #[must_use]
    pub fn chart(mut self, points: impl IntoIterator<Item = impl Into<Value>>) -> Self {
        self.chart = Some(points.into_iter().map(Into::into).collect());
        self
    }

    /// The sparkline's colour (default: the card's).
    #[must_use]
    pub fn chart_color(mut self, color: impl Into<String>) -> Self {
        self.chart_color = Some(color.into());
        self
    }

    /// Makes the card a link; unsafe URLs (`javascript:`) are dropped.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>, new_tab: bool) -> Self {
        self.url = Some(url.into());
        self.new_tab = new_tab;
        self
    }

    /// HTML attributes of the card (`class` is merged with the card's own).
    #[must_use]
    pub fn extra_attributes(mut self, attributes: Map<String, Value>) -> Self {
        self.extra_attributes = attributes;
        self
    }

    /// The stat in the schema contract (`StatSchema`).
    pub fn to_schema(&self) -> Value {
        let mut object = Map::new();
        let empty = matches!(&self.value, Value::Null) || matches!(&self.value, Value::String(text) if text.is_empty());

        object.insert("label".into(), json!(self.label));
        // Always sent, also when null: the renderers show the placeholder for null and "".
        object.insert("value".into(), self.value.clone());

        let mut put = |key: &str, value: Option<Value>| {
            if let Some(value) = value {
                object.insert(key.into(), value);
            }
        };

        put("placeholder", if empty { self.placeholder.clone().map(Value::from) } else { None });
        put("description", self.description.clone().map(Value::from));
        put("descriptionIcon", self.description_icon.clone().map(Value::from));
        put("descriptionIconPosition", self.description_icon_after.then(|| json!("after")));
        put("descriptionColor", self.description_color.clone().map(Value::from));
        put("color", self.color.clone().map(Value::from));
        put("icon", self.icon.clone().map(Value::from));
        put("chart", self.chart.clone().map(Value::Array));
        put("chartColor", self.chart_color.clone().or_else(|| self.color.clone()).map(Value::from));
        put("url", self.url.as_deref().and_then(safe_url).map(Value::from));
        put("openUrlInNewTab", self.new_tab.then_some(json!(true)));
        put("extraAttributes", (!self.extra_attributes.is_empty()).then(|| Value::Object(self.extra_attributes.clone())));

        Value::Object(object)
    }
}

/// A row of [`Stat`] cards.
///
/// ```
/// # use alfakit::prelude::*;
/// StatsOverviewWidget::make("post-stats").heading("Posts").stats(|ctx| Box::pin(async move {
///     let total = laravel::db::table("posts").count().await?;
///     Ok(vec![Stat::make("Posts", total).color("primary")])
/// }));
/// ```
#[derive(Clone)]
pub struct StatsOverviewWidget {
    base: WidgetBase,
    heading: Option<String>,
    description: Option<String>,
    polling_interval: Option<String>,
    columns: Option<Value>,
    stats: Option<Loader<Vec<Stat>>>,
}

widget_methods!(StatsOverviewWidget);

impl StatsOverviewWidget {
    /// A row of cards with an id (its key and poll target).
    pub fn make(id: impl Into<String>) -> Self {
        Self { base: WidgetBase::new(id, "full"), heading: None, description: None, polling_interval: None, columns: None, stats: None }
    }

    /// The row's heading.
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

    /// Re-renders the widget every interval (`"10s"`).
    #[must_use]
    pub fn polling_interval(mut self, interval: impl Into<String>) -> Self {
        self.polling_interval = Some(interval.into());
        self
    }

    /// Cards per row: `3` (from `md` up), or per breakpoint.
    #[must_use]
    pub fn columns(mut self, columns: impl Into<Value>) -> Self {
        self.columns = Some(match columns.into() {
            Value::Object(map) => Value::Object(map),
            other => json!({ "default": 1, "md": other }),
        });
        self
    }

    /// The cards, per request.
    #[must_use]
    pub fn stats(mut self, stats: impl Fn(WidgetContext) -> BoxFuture<'static, laravel::Result<Vec<Stat>>> + Send + Sync + 'static) -> Self {
        self.stats = Some(Arc::new(stats));
        self
    }
}

impl Widget for StatsOverviewWidget {
    fn base(&self) -> &WidgetBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "StatsOverviewWidget"
    }

    fn props(&self, ctx: WidgetContext) -> BoxFuture<'_, laravel::Result<Map<String, Value>>> {
        Box::pin(async move {
            let stats = match &self.stats {
                Some(load) => load(ctx).await?,
                None => Vec::new(),
            };
            let mut props = Map::new();

            props.insert("heading".into(), json!(self.heading));
            props.insert("description".into(), json!(self.description));
            props.insert("pollingInterval".into(), json!(self.polling_interval));
            props.insert("columns".into(), self.columns.clone().unwrap_or(Value::Null));
            props.insert("stats".into(), Value::Array(stats.iter().map(Stat::to_schema).collect()));

            Ok(props)
        })
    }
}
