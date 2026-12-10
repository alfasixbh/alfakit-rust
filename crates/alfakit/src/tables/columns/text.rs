//! `TextColumn`: text with formatting (dates, "3 days ago", money, numbers, limits, Markdown,
//! HTML, lists), badges, colours, icons and descriptions.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::{Column, ColumnBase, ColumnContext, put};
use crate::column_methods;
use crate::scope::Scope;
use crate::tables::format;
use crate::tables::support::{Cell, PerRow, RowFn, is_blank, list_items, truthy, value_text};

/// How dates are shown: a PHP `date()` pattern or a Carbon `isoFormat()` one.
#[derive(Clone, Debug)]
enum DateFormat {
    Php(String),
    Iso(String),
}

#[derive(Clone, Debug)]
enum Tooltip {
    Php(String),
    Iso(String),
    Since,
}

#[derive(Clone, Debug, Default)]
struct Money {
    currency: Option<String>,
    divide_by: Option<f64>,
    locale: Option<String>,
    in_minor_units: bool,
    decimal_places: Option<usize>,
}

#[derive(Clone, Debug, Default)]
struct Numeric {
    decimal_places: Option<usize>,
    decimal_separator: Option<String>,
    thousands_separator: Option<String>,
    max_decimal_places: Option<usize>,
    locale: Option<String>,
}

/// A column of text: the record's value, `author.name` for a loaded relationship, or
/// `meta.color` inside a JSON column.
#[derive(Clone)]
pub struct TextColumn {
    pub(crate) base: ColumnBase,
    format_state_using: Option<RowFn<Value>>,
    date: Option<DateFormat>,
    since: bool,
    timezone: Option<String>,
    date_tooltip: Option<(Tooltip, Option<String>)>,
    money: Option<Money>,
    numeric: Option<Numeric>,
    character_limit: Option<usize>,
    word_limit: Option<usize>,
    limit_end: String,
    prefix: Option<PerRow<Option<String>>>,
    suffix: Option<PerRow<Option<String>>>,
    markdown: bool,
    html: bool,
    sanitize_html: bool,
    list_with_line_breaks: bool,
    bulleted: bool,
    separator: Option<String>,
    list_limit: Option<usize>,
    expandable_limited_list: bool,
    placeholder: Option<String>,
    boolean: bool,
    badge: bool,
    color: Option<PerRow<Option<String>>>,
    icon: Option<PerRow<Option<String>>>,
    icon_after: bool,
    icon_color: Option<String>,
    description: Option<PerRow<Option<String>>>,
    description_above: bool,
    size: Option<String>,
    weight: Option<String>,
    font_family: Option<String>,
    line_clamp: Option<u32>,
    copyable: bool,
    copy_message: Option<String>,
    copy_message_duration: Option<u64>,
    wrap: bool,
    /// The column's own number locale; else the request's (`Scope::formatting`).
    locale: Option<String>,
}

column_methods!(TextColumn);

impl TextColumn {
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: ColumnBase::new(name),
            format_state_using: None,
            date: None,
            since: false,
            timezone: None,
            date_tooltip: None,
            money: None,
            numeric: None,
            character_limit: None,
            word_limit: None,
            limit_end: "…".into(),
            prefix: None,
            suffix: None,
            markdown: false,
            html: false,
            sanitize_html: true,
            list_with_line_breaks: false,
            bulleted: false,
            separator: None,
            list_limit: None,
            expandable_limited_list: false,
            placeholder: None,
            boolean: false,
            badge: false,
            color: None,
            icon: None,
            icon_after: false,
            icon_color: None,
            description: None,
            description_above: false,
            size: None,
            weight: None,
            font_family: None,
            line_clamp: None,
            copyable: false,
            copy_message: None,
            copy_message_duration: None,
            wrap: false,
            locale: None,
        }
    }

    /// Changes what a cell shows: `format_state_using(|cell| …)` (`cell.state` is the value, or
    /// one item of a list).
    #[must_use]
    pub fn format_state_using(mut self, format: impl Fn(&Cell) -> Value + Send + Sync + 'static) -> Self {
        self.format_state_using = Some(Arc::new(format));
        self
    }

    /// A date with a PHP `date()` pattern (default `M j, Y`).
    #[must_use]
    pub fn date(mut self) -> Self {
        self.date = Some(DateFormat::Php("M j, Y".into()));
        self
    }

    #[must_use]
    pub fn date_format(mut self, format: impl Into<String>) -> Self {
        self.date = Some(DateFormat::Php(format.into()));
        self
    }

    /// `M j, Y H:i`.
    #[must_use]
    pub fn date_time(mut self) -> Self {
        self.date = Some(DateFormat::Php("M j, Y H:i".into()));
        self
    }

    /// `H:i`.
    #[must_use]
    pub fn time(mut self) -> Self {
        self.date = Some(DateFormat::Php("H:i".into()));
        self
    }

    /// A Carbon `isoFormat()` pattern (default `L`).
    #[must_use]
    pub fn iso_date(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Iso(format.unwrap_or("L").into()));
        self
    }

    /// `LLL`.
    #[must_use]
    pub fn iso_date_time(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Iso(format.unwrap_or("LLL").into()));
        self
    }

    /// `LT`.
    #[must_use]
    pub fn iso_time(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Iso(format.unwrap_or("LT").into()));
        self
    }

    /// "3 days ago".
    #[must_use]
    pub fn since(mut self) -> Self {
        self.since = true;
        self
    }

    /// The timezone dates are shown in (default the panel's, `Panel::timezone`).
    #[must_use]
    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        self.timezone = Some(timezone.into());
        self
    }

    /// A tooltip with the date (`M j, Y` by default).
    #[must_use]
    pub fn date_tooltip(mut self, format: Option<&str>) -> Self {
        self.date_tooltip = Some((Tooltip::Php(format.unwrap_or("M j, Y").into()), None));
        self
    }

    #[must_use]
    pub fn date_time_tooltip(mut self, format: Option<&str>) -> Self {
        self.date_tooltip = Some((Tooltip::Php(format.unwrap_or("M j, Y H:i").into()), None));
        self
    }

    #[must_use]
    pub fn time_tooltip(mut self, format: Option<&str>) -> Self {
        self.date_tooltip = Some((Tooltip::Php(format.unwrap_or("H:i").into()), None));
        self
    }

    #[must_use]
    pub fn iso_date_tooltip(mut self, format: Option<&str>) -> Self {
        self.date_tooltip = Some((Tooltip::Iso(format.unwrap_or("L").into()), None));
        self
    }

    #[must_use]
    pub fn iso_date_time_tooltip(mut self, format: Option<&str>) -> Self {
        self.date_tooltip = Some((Tooltip::Iso(format.unwrap_or("LLL").into()), None));
        self
    }

    #[must_use]
    pub fn iso_time_tooltip(mut self, format: Option<&str>) -> Self {
        self.date_tooltip = Some((Tooltip::Iso(format.unwrap_or("LT").into()), None));
        self
    }

    /// A "3 days ago" tooltip.
    #[must_use]
    pub fn since_tooltip(mut self) -> Self {
        self.date_tooltip = Some((Tooltip::Since, None));
        self
    }

    /// Money in `currency` (`"EUR"`); an empty code is the panel's currency
    /// (`Panel::currency`, USD by default), as PHP's `money()` without one.
    #[must_use]
    pub fn money(mut self, currency: impl Into<String>) -> Self {
        let currency = currency.into();
        self.money = Some(Money { currency: (!currency.trim().is_empty()).then_some(currency), ..Money::default() });
        self
    }

    /// Divides amounts first (`money("EUR").divide_by(100)`).
    #[must_use]
    pub fn divide_by(mut self, divisor: f64) -> Self {
        if let Some(money) = &mut self.money {
            money.divide_by = Some(divisor);
        }
        self
    }

    /// Amounts are integers of the smallest unit (cents, yen, fils).
    #[must_use]
    pub fn in_minor_units(mut self) -> Self {
        if let Some(money) = &mut self.money {
            money.in_minor_units = true;
        }
        self
    }

    /// The locale numbers and money are written in (`de`: `1.234,50 €`).
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        let locale = locale.into();

        if let Some(money) = &mut self.money {
            money.locale = Some(locale.clone());
        }

        if let Some(numeric) = &mut self.numeric {
            numeric.locale = Some(locale.clone());
        }

        self.locale = Some(locale);
        self
    }

    /// Fixed decimals for `money()` or `numeric()`.
    #[must_use]
    pub fn decimal_places(mut self, places: usize) -> Self {
        if let Some(money) = &mut self.money {
            money.decimal_places = Some(places);
        }

        if let Some(numeric) = &mut self.numeric {
            numeric.decimal_places = Some(places);
        }

        self
    }

    /// A number in the locale (at most 3 decimals unless set).
    #[must_use]
    pub fn numeric(mut self) -> Self {
        self.numeric = Some(Numeric::default());
        self
    }

    /// At most this many decimals, trailing zeros dropped.
    #[must_use]
    pub fn max_decimal_places(mut self, places: usize) -> Self {
        if let Some(numeric) = &mut self.numeric {
            numeric.max_decimal_places = Some(places);
        }
        self
    }

    /// Fixed separators instead of the locale's: `separators(",", ".")`.
    #[must_use]
    pub fn separators(mut self, decimal: impl Into<String>, thousands: impl Into<String>) -> Self {
        if let Some(numeric) = &mut self.numeric {
            numeric.decimal_separator = Some(decimal.into());
            numeric.thousands_separator = Some(thousands.into());
        }
        self
    }

    /// At most `length` characters, then `…`.
    #[must_use]
    pub fn limit(mut self, length: usize) -> Self {
        self.character_limit = Some(length);
        self
    }

    /// At most `words` words, then `…`.
    #[must_use]
    pub fn words(mut self, words: usize) -> Self {
        self.word_limit = Some(words);
        self
    }

    /// What follows cut text (`…` by default).
    #[must_use]
    pub fn limit_end(mut self, end: impl Into<String>) -> Self {
        self.limit_end = end.into();
        self
    }

    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(PerRow::Fixed(Some(prefix.into())));
        self
    }

    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(PerRow::Fixed(Some(suffix.into())));
        self
    }

    /// Markdown, escaped and sanitised.
    #[must_use]
    pub fn markdown(mut self) -> Self {
        self.markdown = true;
        self
    }

    /// HTML, sanitised (scripts, event handlers and unsafe URLs removed).
    #[must_use]
    pub fn html(mut self) -> Self {
        self.html = true;
        self
    }

    /// HTML sent as it is: only for trusted content.
    #[must_use]
    pub fn html_unsanitized(mut self) -> Self {
        self.html = true;
        self.sanitize_html = false;
        self
    }

    #[must_use]
    pub fn list_with_line_breaks(mut self) -> Self {
        self.list_with_line_breaks = true;
        self
    }

    #[must_use]
    pub fn bulleted(mut self) -> Self {
        self.bulleted = true;
        self.list_with_line_breaks = true;
        self
    }

    /// Splits a text state into a list (`"a,b,c"`).
    #[must_use]
    pub fn separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    /// Shows at most `limit` items of a list, then "and N more".
    #[must_use]
    pub fn limit_list(mut self, limit: usize) -> Self {
        self.list_limit = Some(limit);
        self
    }

    /// With `limit_list`, the other items behind a "+N more" button.
    #[must_use]
    pub fn expandable_limited_list(mut self) -> Self {
        self.expandable_limited_list = true;
        self
    }

    /// Shown when the state is blank.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The state as `true`/`false`.
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.boolean = true;
        self
    }

    #[must_use]
    pub fn badge(mut self) -> Self {
        self.badge = true;
        self
    }

    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(PerRow::Fixed(Some(color.into())));
        self
    }

    /// A colour per record: `color_using(|cell| (cell.text() == "draft").then(|| "gray".into()))`.
    #[must_use]
    pub fn color_using(mut self, color: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.color = Some(PerRow::Each(Arc::new(color)));
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(PerRow::Fixed(Some(icon.into())));
        self
    }

    #[must_use]
    pub fn icon_using(mut self, icon: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.icon = Some(PerRow::Each(Arc::new(icon)));
        self
    }

    /// The icon after the text.
    #[must_use]
    pub fn icon_after(mut self) -> Self {
        self.icon_after = true;
        self
    }

    #[must_use]
    pub fn icon_color(mut self, color: impl Into<String>) -> Self {
        self.icon_color = Some(color.into());
        self
    }

    /// A line of text below the state.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(PerRow::Fixed(Some(description.into())));
        self
    }

    #[must_use]
    pub fn description_using(mut self, description: impl Fn(&Cell) -> Option<String> + Send + Sync + 'static) -> Self {
        self.description = Some(PerRow::Each(Arc::new(description)));
        self
    }

    /// The description above the state.
    #[must_use]
    pub fn description_above(mut self) -> Self {
        self.description_above = true;
        self
    }

    /// `xs`, `sm`, `md`, `lg`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// `thin` … `black`.
    #[must_use]
    pub fn weight(mut self, weight: impl Into<String>) -> Self {
        self.weight = Some(weight.into());
        self
    }

    /// `sans`, `serif`, `mono`.
    #[must_use]
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    #[must_use]
    pub fn line_clamp(mut self, lines: u32) -> Self {
        self.line_clamp = Some(lines);
        self
    }

    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }

    #[must_use]
    pub fn copy_message(mut self, message: impl Into<String>) -> Self {
        self.copy_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn copy_message_duration(mut self, milliseconds: u64) -> Self {
        self.copy_message_duration = Some(milliseconds);
        self
    }

    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    // ------------------------------------------------------------ formatting

    /// The column's timezone, else the panel's (the scope's).
    fn timezone_name<'a>(&'a self, scope: &'a Scope) -> &'a str {
        self.timezone.as_deref().unwrap_or(&scope.formatting.timezone)
    }

    /// The display of the state: a list of formatted items or one formatted value.
    fn display(&self, cell: &Cell) -> Value {
        let mut state = cell.state.clone();

        if let (Some(separator), Value::String(text)) = (&self.separator, &state) {
            state = Value::Array(text.split(separator.as_str()).map(|part| Value::String(part.trim().to_owned())).collect());
        }

        if let Value::Array(_) = state {
            let items: Vec<Value> = list_items(&state).into_iter().filter(|item| !is_blank(item)).collect();
            let mut formatted: Vec<Value> = items.iter().map(|item| self.format_one(&Cell { record: cell.record, state: item, scope: cell.scope, row: cell.row })).collect();
            let limit = if self.expandable_limited_list { None } else { self.list_limit };

            if let Some(limit) = limit
                && formatted.len() > limit
            {
                let remaining = formatted.len() - limit;
                formatted.truncate(limit);
                formatted.push(Value::String(cell.scope.t_with("tables.list.more", &[("count", &remaining.to_string())])));
            }

            return Value::Array(formatted);
        }

        self.format_one(&Cell { record: cell.record, state: &state, scope: cell.scope, row: cell.row })
    }

    /// One value through `format_state_using`, booleans, dates, money, numbers, limits,
    /// Markdown, prefix and suffix.
    fn format_one(&self, cell: &Cell) -> Value {
        let mut state = match &self.format_state_using {
            Some(format) => format(cell),
            None => cell.state.clone(),
        };

        if matches!(&state, Value::Null) || matches!(&state, Value::String(text) if text.is_empty()) {
            return Value::Null;
        }

        if self.boolean {
            return Value::Bool(truthy(&state));
        }

        if self.since || self.date.is_some() {
            state = self.format_date(state, cell.scope);
        }

        if let Some(money) = &self.money
            && let Some(amount) = numeric_value(&state)
        {
            let currency = money.currency.clone().unwrap_or_else(|| cell.scope.formatting.currency.clone()).to_uppercase();
            let locale = money.locale.clone().or_else(|| self.locale.clone()).unwrap_or_else(|| cell.scope.formatting.locale.clone());
            let amount = if money.in_minor_units { amount / format::minor_unit_divisor(&currency) } else { money.divide_by.map_or(amount, |divisor| amount / divisor) };

            state = Value::String(format::format_money(amount, &currency, &locale, money.decimal_places));
        } else if let Some(numeric) = &self.numeric
            && let Some(number) = numeric_value(&state)
        {
            state = Value::String(self.format_number(numeric, number, &cell.scope.formatting.locale));
        }

        if matches!(state, Value::Array(_) | Value::Object(_)) {
            return state;
        }

        let mut text = value_text(&state);

        if let Some(limit) = self.character_limit {
            text = format::limit(&text, limit, &self.limit_end);
        }

        if let Some(words) = self.word_limit {
            text = format::words(&text, words, &self.limit_end);
        }

        if self.markdown {
            text = format::markdown(&text);
        }

        let prefix = self.prefix.as_ref().and_then(|prefix| prefix.get(cell));
        let suffix = self.suffix.as_ref().and_then(|suffix| suffix.get(cell));

        if prefix.is_some() || suffix.is_some() {
            let escape = |text: String| if self.markdown { format::escape(&text) } else { text };
            text = format!("{}{text}{}", prefix.map(escape).unwrap_or_default(), suffix.map(escape).unwrap_or_default());
        }

        if self.html && !self.markdown && self.sanitize_html {
            text = format::sanitize_html(&text);
        }

        Value::String(text)
    }

    /// A date in the request's language (Carbon's `translatedFormat()` / `isoFormat()`).
    fn format_date(&self, state: Value, scope: &Scope) -> Value {
        let locale = scope.formatting.locale.as_str();
        let Some(moment) = format::parse_date(&value_text(&state)) else { return state };
        let date = format::in_timezone(moment, self.timezone_name(scope));

        if self.since {
            return Value::String(format::since_in(moment, laravel::now().timestamp(), locale));
        }

        match &self.date {
            Some(DateFormat::Php(pattern)) => Value::String(format::php_date_in(&date, pattern, locale)),
            Some(DateFormat::Iso(pattern)) => Value::String(format::iso_date_in(&date, pattern, locale)),
            None => state,
        }
    }

    /// A number in the column's locale, else `request_locale` (the app locale, as in PHP).
    fn format_number(&self, numeric: &Numeric, number: f64, request_locale: &str) -> String {
        if numeric.decimal_separator.is_some() || numeric.thousands_separator.is_some() {
            let places = numeric.decimal_places.or(numeric.max_decimal_places).unwrap_or(0);
            let decimal = numeric.decimal_separator.clone().unwrap_or_else(|| ".".into());
            let mut formatted = format::number_format(number, places, &decimal, numeric.thousands_separator.as_deref().unwrap_or(","));

            if numeric.decimal_places.is_none() && numeric.max_decimal_places.is_some() && places > 0 {
                formatted = formatted.trim_end_matches('0').trim_end_matches(decimal.as_str()).to_owned();
            }

            return formatted;
        }

        let locale = numeric.locale.clone().or_else(|| self.locale.clone()).unwrap_or_else(|| request_locale.to_owned());

        format::format_number(number, numeric.decimal_places, numeric.max_decimal_places, &locale)
    }

    fn tooltip_for(&self, cell: &Cell) -> Option<String> {
        let (kind, timezone) = self.date_tooltip.as_ref()?;
        let moment = format::parse_date(&value_text(cell.state))?;
        let date = format::in_timezone(moment, timezone.as_deref().unwrap_or(self.timezone_name(cell.scope)));

        let locale = cell.scope.formatting.locale.as_str();

        Some(match kind {
            Tooltip::Php(pattern) => format::php_date_in(&date, pattern, locale),
            Tooltip::Iso(pattern) => format::iso_date_in(&date, pattern, locale),
            Tooltip::Since => format::since_in(moment, laravel::now().timestamp(), locale),
        })
    }
}

/// A numeric state as a number (`"3.5"` included).
fn numeric_value(state: &Value) -> Option<f64> {
    match state {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        _ => None,
    }
}

impl Column for TextColumn {
    fn base(&self) -> &ColumnBase {
        &self.base
    }

    fn kind(&self) -> &str {
        "TextColumn"
    }

    fn schema_props(&self, _scope: &Scope, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        put(&mut object, "html", (self.html || self.markdown).then_some(true));
        put(&mut object, "listWithLineBreaks", self.list_with_line_breaks.then_some(true));
        put(&mut object, "bulleted", self.bulleted.then_some(true));
        put(&mut object, "placeholder", self.placeholder.clone());
        put(&mut object, "boolean", self.boolean.then_some(true));
        put(&mut object, "size", self.size.clone());
        put(&mut object, "weight", self.weight.clone());
        put(&mut object, "fontFamily", self.font_family.clone());
        put(&mut object, "lineClamp", self.line_clamp);
        put(&mut object, "badge", self.badge.then_some(true));
        put(&mut object, "copyable", self.copyable.then_some(true));
        put(&mut object, "copyMessage", self.copy_message.clone());
        put(&mut object, "copyMessageDuration", self.copy_message_duration);
        put(&mut object, "wrap", self.wrap.then_some(true));

        if self.expandable_limited_list
            && let Some(limit) = self.list_limit
        {
            object.insert("expandableLimitedList".into(), json!(true));
            object.insert("listLimit".into(), json!(limit));
        }

        put(&mut object, "descriptionPosition", self.description.as_ref().map(|_| if self.description_above { "above" } else { "below" }));

        object
    }

    fn format(&self, cell: &Cell) -> Value {
        self.display(cell)
    }

    fn cell_props(&self, cell: &Cell, _context: &ColumnContext) -> Map<String, Value> {
        let mut object = Map::new();

        if self.base.tooltip.is_none() {
            put(&mut object, "tooltip", self.tooltip_for(cell));
        }

        let icon = self.icon.as_ref().and_then(|icon| icon.get(cell)).map(|icon| resolve_icon(&icon));

        put(&mut object, "color", self.color.as_ref().and_then(|color| color.get(cell)));
        put(&mut object, "iconPosition", icon.as_ref().map(|_| if self.icon_after { "after" } else { "before" }));
        put(&mut object, "icon", icon);
        put(&mut object, "iconColor", self.icon_color.clone());
        put(&mut object, "description", self.description.as_ref().and_then(|description| description.get(cell)));

        object
    }
}

/// An icon name as the renderers know it: Heroicon names lose their prefix
/// (`heroicon-o-check` → `check`).
pub fn resolve_icon(icon: &str) -> String {
    for prefix in ["heroicon-o-", "heroicon-s-", "heroicon-m-", "heroicon-c-", "lucide-"] {
        if let Some(stripped) = icon.strip_prefix(prefix) {
            return stripped.to_owned();
        }
    }

    icon.to_owned()
}
