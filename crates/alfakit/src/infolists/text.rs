//! `TextEntry`: a value as text, formatted (dates, money, numbers, limits, lists, HTML),
//! styled (badge, colour, icon, size, weight) and copyable.

use std::sync::Arc;

use serde_json::{Value, json};

use super::entry::{Dynamic, EntryBase, Item, is_blank, related_items};
use crate::component::Container;
use crate::entry_methods;
use crate::format::{self, LocaleData, date, number};
use crate::html::{self, HtmlString};
use crate::layout::{Spec, flag};
use crate::scope::Scope;

/// What `format_state_using` returns: a value, or trusted markup.
pub enum Formatted {
    /// A value, formatted further (limits, prefix, sanitising).
    Value(Value),
    /// Markup sent as is.
    Html(HtmlString),
}

impl From<Value> for Formatted {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

impl From<String> for Formatted {
    fn from(value: String) -> Self {
        Self::Value(Value::String(value))
    }
}

impl From<&str> for Formatted {
    fn from(value: &str) -> Self {
        Self::Value(Value::String(value.to_owned()))
    }
}

impl From<HtmlString> for Formatted {
    fn from(html: HtmlString) -> Self {
        Self::Html(html)
    }
}

impl From<Option<String>> for Formatted {
    fn from(value: Option<String>) -> Self {
        Self::Value(value.map_or(Value::Null, Value::String))
    }
}

type FormatFn = Arc<dyn Fn(&Item<'_>) -> Formatted + Send + Sync>;

/// A case of an enum the state is one of (PHP's `->enum(Status::class)` with `HasLabel`,
/// `HasColor`, `HasIcon`): the stored value and how it is shown.
#[derive(Clone, Debug)]
pub struct EnumCase {
    /// `value`.
    pub value: Value,
    /// `label`.
    pub label: String,
    /// `color`.
    pub color: Option<String>,
    /// `icon`.
    pub icon: Option<String>,
}

impl EnumCase {
    /// An empty one.
    pub fn new(value: impl Into<Value>, label: impl Into<String>) -> Self {
        Self { value: value.into(), label: label.into(), color: None, icon: None }
    }

    /// PHP's `color()`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    fn matches(&self, value: &Value) -> bool {
        scalar_text(&self.value).is_some() && scalar_text(&self.value) == scalar_text(value)
    }
}

#[derive(Clone)]
enum DateFormat {
    Php(String),
    Iso(String),
}

#[derive(Clone)]
struct DateTooltip {
    kind: &'static str,
    format: Option<String>,
    timezone: Option<String>,
}

#[derive(Clone, Default)]
struct Money {
    currency: Option<String>,
    divide_by: Option<f64>,
    in_minor_units: bool,
    decimal_places: Option<usize>,
}

#[derive(Clone, Default)]
struct Numeric {
    decimal_places: Option<usize>,
    decimal_separator: Option<String>,
    thousands_separator: Option<String>,
    max_decimal_places: Option<usize>,
}

/// A value shown as text.
pub struct TextEntry {
    pub(crate) entry: EntryBase,
    format_using: Option<FormatFn>,
    date: Option<DateFormat>,
    since: bool,
    timezone: Option<String>,
    money: Option<Money>,
    numeric: Option<Numeric>,
    locale: Option<String>,
    character_limit: Option<usize>,
    limit_end: String,
    word_limit: Option<usize>,
    prefix: Option<Dynamic>,
    suffix: Option<Dynamic>,
    markdown: bool,
    html: bool,
    sanitize_html: bool,
    list_with_line_breaks: bool,
    bulleted: bool,
    separator: Option<String>,
    list_limit: Option<usize>,
    expandable_limited_list: bool,
    boolean: bool,
    color: Option<Dynamic>,
    icon: Option<Dynamic>,
    icon_after: bool,
    icon_color: Option<String>,
    size: Option<String>,
    weight: Option<String>,
    font_family: Option<String>,
    line_clamp: Option<u32>,
    badge: bool,
    copyable: bool,
    copy_message: Option<String>,
    copy_message_duration: Option<u64>,
    wrap: bool,
    prose: bool,
    date_tooltip: Option<DateTooltip>,
    enum_cases: Option<Vec<EnumCase>>,
}

entry_methods!(TextEntry);

impl TextEntry {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            entry: EntryBase::new(name),
            format_using: None,
            date: None,
            since: false,
            timezone: None,
            money: None,
            numeric: None,
            locale: None,
            character_limit: None,
            limit_end: "…".into(),
            word_limit: None,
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
            boolean: false,
            color: None,
            icon: None,
            icon_after: false,
            icon_color: None,
            size: None,
            weight: None,
            font_family: None,
            line_clamp: None,
            badge: false,
            copyable: false,
            copy_message: None,
            copy_message_duration: None,
            wrap: false,
            prose: false,
            date_tooltip: None,
            enum_cases: None,
        }
    }

    /// Formats each value (each item of a list): `format_state_using(|item| …)`; return a
    /// `String`, a `Value`, or an [`HtmlString`] to send markup.
    #[must_use]
    pub fn format_state_using<R: Into<Formatted>>(mut self, format: impl Fn(&Item<'_>) -> R + Send + Sync + 'static) -> Self {
        self.format_using = Some(Arc::new(move |item| format(item).into()));
        self
    }

    /// A date with PHP's format characters (`M j, Y` by default).
    #[must_use]
    pub fn date(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Php(format.unwrap_or("M j, Y").to_owned()));
        self
    }

    /// A date and time (`M j, Y H:i` by default).
    #[must_use]
    pub fn date_time(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Php(format.unwrap_or("M j, Y H:i").to_owned()));
        self
    }

    /// A time (`H:i` by default).
    #[must_use]
    pub fn time(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Php(format.unwrap_or("H:i").to_owned()));
        self
    }

    /// A date with moment-style tokens (`L` by default).
    #[must_use]
    pub fn iso_date(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Iso(format.unwrap_or("L").to_owned()));
        self
    }

    /// `LLL` by default.
    #[must_use]
    pub fn iso_date_time(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Iso(format.unwrap_or("LLL").to_owned()));
        self
    }

    /// `LT` by default.
    #[must_use]
    pub fn iso_time(mut self, format: Option<&str>) -> Self {
        self.date = Some(DateFormat::Iso(format.unwrap_or("LT").to_owned()));
        self
    }

    /// Relative to now: `9 months ago`.
    #[must_use]
    pub fn since(mut self) -> Self {
        self.since = true;
        self
    }

    /// The timezone dates are shown in (the panel's by default).
    #[must_use]
    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        self.timezone = Some(timezone.into());
        self
    }

    fn set_tooltip(mut self, kind: &'static str, format: Option<&str>) -> Self {
        self.date_tooltip = Some(DateTooltip { kind, format: format.map(str::to_owned), timezone: None });
        self
    }

    /// A tooltip with the date (`M j, Y`).
    #[must_use]
    pub fn date_tooltip(self, format: Option<&str>) -> Self {
        self.set_tooltip("date", Some(format.unwrap_or("M j, Y")))
    }

    /// PHP's `dateTimeTooltip()`.
    #[must_use]
    pub fn date_time_tooltip(self, format: Option<&str>) -> Self {
        self.set_tooltip("date", Some(format.unwrap_or("M j, Y H:i")))
    }

    /// PHP's `timeTooltip()`.
    #[must_use]
    pub fn time_tooltip(self, format: Option<&str>) -> Self {
        self.set_tooltip("date", Some(format.unwrap_or("H:i")))
    }

    /// PHP's `isoDateTooltip()`.
    #[must_use]
    pub fn iso_date_tooltip(self, format: Option<&str>) -> Self {
        self.set_tooltip("iso", Some(format.unwrap_or("L")))
    }

    /// PHP's `isoDateTimeTooltip()`.
    #[must_use]
    pub fn iso_date_time_tooltip(self, format: Option<&str>) -> Self {
        self.set_tooltip("iso", Some(format.unwrap_or("LLL")))
    }

    /// PHP's `isoTimeTooltip()`.
    #[must_use]
    pub fn iso_time_tooltip(self, format: Option<&str>) -> Self {
        self.set_tooltip("iso", Some(format.unwrap_or("LT")))
    }

    /// PHP's `sinceTooltip()`.
    #[must_use]
    pub fn since_tooltip(self) -> Self {
        self.set_tooltip("since", None)
    }

    /// Money in a currency (the panel's when `None`).
    #[must_use]
    pub fn money(mut self, currency: Option<&str>) -> Self {
        self.money = Some(Money { currency: currency.map(str::to_owned), ..Money::default() });
        self
    }

    /// For [`money`](Self::money): divides the amount first (`100` for cents).
    #[must_use]
    pub fn divide_by(mut self, divisor: f64) -> Self {
        self.money.get_or_insert_with(Money::default).divide_by = Some(divisor);
        self
    }

    /// For [`money`](Self::money): the state is in the currency's minor units (cents).
    #[must_use]
    pub fn in_minor_units(mut self) -> Self {
        self.money.get_or_insert_with(Money::default).in_minor_units = true;
        self
    }

    /// For [`money`](Self::money): fraction digits other than the currency's.
    #[must_use]
    pub fn money_decimal_places(mut self, places: usize) -> Self {
        self.money.get_or_insert_with(Money::default).decimal_places = Some(places);
        self
    }

    /// A number in the locale's format; `decimal_places` fixes the fraction digits.
    #[must_use]
    pub fn numeric(mut self, decimal_places: Option<usize>) -> Self {
        self.numeric = Some(Numeric { decimal_places, ..self.numeric.take().unwrap_or_default() });
        self
    }

    /// For [`numeric`](Self::numeric): at most this many fraction digits.
    #[must_use]
    pub fn max_decimal_places(mut self, places: usize) -> Self {
        self.numeric.get_or_insert_with(Numeric::default).max_decimal_places = Some(places);
        self
    }

    /// For [`numeric`](Self::numeric): explicit separators instead of the locale's.
    #[must_use]
    pub fn separators(mut self, decimal: Option<&str>, thousands: Option<&str>) -> Self {
        let numeric = self.numeric.get_or_insert_with(Numeric::default);
        numeric.decimal_separator = decimal.map(str::to_owned);
        numeric.thousands_separator = thousands.map(str::to_owned);
        self
    }

    /// The locale numbers and money are formatted in (the application's by default).
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into()).filter(|locale| !locale.is_empty());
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

    /// What follows a cut text (`…`).
    #[must_use]
    pub fn limit_end(mut self, end: impl Into<String>) -> Self {
        self.limit_end = end.into();
        self
    }

    /// PHP's `prefix()`.
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<Dynamic>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// PHP's `suffix()`.
    #[must_use]
    pub fn suffix(mut self, suffix: impl Into<Dynamic>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    /// Markdown, rendered to HTML. Not ported yet: the renderer gets `html: true` and the
    /// text escaped in a paragraph.
    #[must_use]
    pub fn markdown(mut self) -> Self {
        self.markdown = true;
        self
    }

    /// The state is HTML, sanitised unless `sanitize` is false.
    #[must_use]
    pub fn html(mut self, sanitize: bool) -> Self {
        self.html = true;
        self.sanitize_html = sanitize;
        self
    }

    /// Each item of a list on its own line.
    #[must_use]
    pub fn list_with_line_breaks(mut self) -> Self {
        self.list_with_line_breaks = true;
        self
    }

    /// Each item of a list as a bullet (and on its own line).
    #[must_use]
    pub fn bulleted(mut self) -> Self {
        self.bulleted = true;
        self.list_with_line_breaks = true;
        self
    }

    /// Splits a string state into a list.
    #[must_use]
    pub fn separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    /// At most `limit` items, then "and N more".
    #[must_use]
    pub fn limit_list(mut self, limit: usize) -> Self {
        self.list_limit = Some(limit);
        self
    }

    /// The renderer shows the limited items and a button for the rest.
    #[must_use]
    pub fn expandable_limited_list(mut self) -> Self {
        self.expandable_limited_list = true;
        self
    }

    /// `true`/`false` (the renderer shows an icon).
    #[must_use]
    pub fn boolean(mut self) -> Self {
        self.boolean = true;
        self
    }

    /// A colour, or one per item: `color(Dynamic::using(|item| …))`.
    #[must_use]
    pub fn color(mut self, color: impl Into<Dynamic>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<Dynamic>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The icon after the text.
    #[must_use]
    pub fn icon_after(mut self) -> Self {
        self.icon_after = true;
        self
    }

    /// PHP's `iconColor()`.
    #[must_use]
    pub fn icon_color(mut self, color: impl Into<String>) -> Self {
        self.icon_color = Some(color.into());
        self
    }

    /// PHP's `size()`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// PHP's `weight()`.
    #[must_use]
    pub fn weight(mut self, weight: impl Into<String>) -> Self {
        self.weight = Some(weight.into());
        self
    }

    /// PHP's `fontFamily()`.
    #[must_use]
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// PHP's `lineClamp()`.
    #[must_use]
    pub fn line_clamp(mut self, lines: u32) -> Self {
        self.line_clamp = Some(lines);
        self
    }

    /// PHP's `badge()`.
    #[must_use]
    pub fn badge(mut self) -> Self {
        self.badge = true;
        self
    }

    /// A button copies the value.
    #[must_use]
    pub fn copyable(mut self) -> Self {
        self.copyable = true;
        self
    }

    /// PHP's `copyMessage()`.
    #[must_use]
    pub fn copy_message(mut self, message: impl Into<String>) -> Self {
        self.copy_message = Some(message.into());
        self
    }

    /// PHP's `copyMessageDuration()`.
    #[must_use]
    pub fn copy_message_duration(mut self, milliseconds: u64) -> Self {
        self.copy_message_duration = Some(milliseconds);
        self
    }

    /// PHP's `wrap()`.
    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Typography styles for HTML and Markdown.
    #[must_use]
    pub fn prose(mut self) -> Self {
        self.prose = true;
        self
    }

    /// The state is one of these cases: shown by label, with the case's colour and icon.
    #[must_use]
    pub fn enum_cases(mut self, cases: Vec<EnumCase>) -> Self {
        self.enum_cases = Some(cases);
        self
    }

    fn enum_case(&self, value: &Value) -> Option<&EnumCase> {
        self.enum_cases.as_ref()?.iter().find(|case| case.matches(value))
    }

    fn number_locale(&self, scope: &Scope) -> &'static LocaleData {
        LocaleData::get(self.locale.as_deref().unwrap_or(&scope.formatting.locale))
    }

    /// `formatState()`: one value (or one item of a list) as it is shown.
    fn format_state(&self, value: &Value, related: Option<&Value>, scope: &Scope) -> Value {
        let item = Item { state: value, record: scope.record.as_ref(), related, scope };

        let state = match (&self.format_using, self.enum_case(value)) {
            (Some(format), _) => format(&item),
            (None, Some(case)) => Formatted::Value(json!(case.label)),
            (None, None) => Formatted::Value(value.clone()),
        };

        let state = match state {
            Formatted::Html(html) => return Value::String(html.0),
            Formatted::Value(state) => state,
        };

        if state.is_null() || state.as_str() == Some("") {
            return Value::Null;
        }

        if self.boolean {
            return Value::Bool(truthy(&state));
        }

        let mut state = state;

        if self.since || self.date.is_some() {
            state = self.format_date(&state, scope);
        }

        if let Some(money) = &self.money {
            if let Some(amount) = numeric_value(&state) {
                state = Value::String(self.format_money(money, amount, &state, scope).unwrap_or_else(|| php_string(&state)));
            }
        } else if let Some(numeric) = &self.numeric
            && let Some(number) = numeric_value(&state)
        {
            state = Value::String(self.format_number(numeric, number, scope));
        }

        let Some(mut text) = scalar_text(&state) else {
            return state;
        };

        if let Some(limit) = self.character_limit {
            text = format::limit(&text, limit, &self.limit_end);
        }

        if let Some(words) = self.word_limit {
            text = format::words(&text, words, &self.limit_end);
        }

        if self.markdown {
            text = html::markdown(&text);
        }

        let text_item = Item { state: &Value::String(text.clone()), record: scope.record.as_ref(), related, scope };
        let mut prefix = self.prefix.as_ref().and_then(|prefix| dynamic(prefix, &text_item));
        let mut suffix = self.suffix.as_ref().and_then(|suffix| dynamic(suffix, &text_item));

        if self.markdown {
            prefix = prefix.map(|prefix| html::escape(&prefix));
            suffix = suffix.map(|suffix| html::escape(&suffix));
        }

        if prefix.is_some() || suffix.is_some() {
            text = format!("{}{text}{}", prefix.unwrap_or_default(), suffix.unwrap_or_default());
        }

        if self.html && !self.markdown && self.sanitize_html {
            text = html::sanitize(&text);
        }

        Value::String(text)
    }

    fn format_date(&self, state: &Value, scope: &Scope) -> Value {
        let Some(text) = state.as_str() else {
            return state.clone();
        };
        let formatting = &scope.formatting;
        let now = formatting.now();
        let Some(parsed) = date::parse(text, &formatting.storage_timezone(), now) else {
            return state.clone();
        };
        let timezone = self.timezone.as_deref().map_or_else(|| formatting.display_timezone(), format::timezone);
        let shown = parsed.with_time_zone(timezone);

        Value::String(match (&self.date, self.since) {
            (_, true) => date::diff_for_humans_in(&shown, now, &formatting.locale),
            (Some(DateFormat::Iso(format)), false) => date::iso_format_in(&shown, format, &formatting.locale),
            (Some(DateFormat::Php(format)), false) => date::translated_format(&shown, format, &formatting.locale),
            (None, false) => text.to_owned(),
        })
    }

    fn format_money(&self, money: &Money, amount: f64, state: &Value, scope: &Scope) -> Option<String> {
        let currency = number::normalize_currency(money.currency.as_deref().unwrap_or(&scope.formatting.currency))?;
        let locale = self.number_locale(scope);

        if let Some(places) = money.decimal_places {
            let amount = if money.in_minor_units { number::from_minor_units(integer(state), &currency).parse().unwrap_or(0.0) } else { amount };
            let amount = match money.divide_by.filter(|_| !money.in_minor_units) {
                Some(divisor) if divisor != 0.0 => amount / divisor,
                _ => amount,
            };

            return Some(number::format_currency(amount, &currency, Some(places), locale));
        }

        if money.in_minor_units {
            let amount: f64 = number::from_minor_units(integer(state), &currency).parse().unwrap_or(0.0);
            return Some(number::format_currency(amount, &currency, None, locale));
        }

        let amount = match money.divide_by {
            Some(divisor) if divisor != 0.0 => amount / divisor,
            _ => amount,
        };

        Some(number::format_currency(amount, &currency, None, locale))
    }

    fn format_number(&self, numeric: &Numeric, number: f64, scope: &Scope) -> String {
        if numeric.decimal_separator.is_some() || numeric.thousands_separator.is_some() {
            let places = numeric.decimal_places.or(numeric.max_decimal_places).unwrap_or(0);
            let decimal = numeric.decimal_separator.as_deref().unwrap_or(".");
            let mut formatted = number::number_format(number, places, decimal, numeric.thousands_separator.as_deref().unwrap_or(","));

            if numeric.decimal_places.is_none() && numeric.max_decimal_places.is_some() && places > 0 {
                formatted = formatted.trim_end_matches('0').trim_end_matches(decimal).to_owned();
            }

            return formatted;
        }

        number::format_number(number, numeric.decimal_places, numeric.max_decimal_places, self.number_locale(scope))
    }

    /// `formatStateForDisplay()`: lists item by item (with their related records), limited.
    fn format_for_display(&self, state: &Value, scope: &Scope, related: Option<&[(Value, Option<Value>)]>) -> Value {
        let state = match (&self.separator, state) {
            (Some(separator), Value::String(text)) => Value::Array(text.split(separator.as_str()).map(|part| Value::String(part.trim().to_owned())).collect()),
            // A map (a JSON column, a collection) is listed by its values.
            (_, Value::Object(map)) => Value::Array(map.values().cloned().collect()),
            _ => state.clone(),
        };

        let Value::Array(items) = state else {
            return self.format_state(&state, None, scope);
        };

        let items: Vec<Value> = items.into_iter().filter(|item| !item.is_null() && item.as_str() != Some("")).collect();
        let related = related.filter(|related| related.len() == items.len());
        let mut formatted: Vec<Value> = items.iter().enumerate().map(|(index, item)| self.format_state(item, related.and_then(|related| related[index].1.as_ref()), scope)).collect();

        if let Some(limit) = self.list_limit.filter(|_| !self.expandable_limited_list)
            && formatted.len() > limit
        {
            let remaining = formatted.len() - limit;
            formatted.truncate(limit);
            formatted.push(Value::String(scope.t_with("tables.list.more", &[("count", &remaining.to_string())])));
        }

        Value::Array(formatted)
    }

    /// A colour or icon option: one value, or one per related record (`itemColors`).
    fn per_item(&self, option: Option<&Dynamic>, state: &Value, related: Option<&[(Value, Option<Value>)]>, scope: &Scope) -> (Option<String>, Option<Vec<Option<String>>>) {
        match option {
            None => (None, None),
            Some(Dynamic::Fixed(value)) => (Some(value.clone()), None),
            Some(Dynamic::Using(callback)) => match related {
                Some(items) => {
                    let values: Vec<Option<String>> = items.iter().map(|(value, owner)| callback(&Item { state: value, record: scope.record.as_ref(), related: owner.as_ref(), scope })).collect();

                    distinct(values)
                }
                None => (callback(&Item { state, record: scope.record.as_ref(), related: None, scope }), None),
            },
        }
    }

    /// The enum case's colour or icon of the state (or of each item).
    fn enum_property(&self, state: &Value, read: impl Fn(&EnumCase) -> Option<String>) -> (Option<String>, Option<Vec<Option<String>>>) {
        if self.enum_cases.is_none() {
            return (None, None);
        }

        match state {
            Value::Array(items) => {
                let values: Vec<Option<String>> = items.iter().filter(|item| !is_blank(item)).map(|item| self.enum_case(item).and_then(&read)).collect();

                if values.iter().all(Option::is_none) {
                    return (None, None);
                }

                distinct(values)
            }
            other => (self.enum_case(other).and_then(read), None),
        }
    }

    fn date_tooltip_text(&self, state: &Value, scope: &Scope) -> Option<String> {
        let tooltip = self.date_tooltip.as_ref()?;
        let text = state.as_str()?;
        let formatting = &scope.formatting;
        let parsed = date::parse(text, &formatting.storage_timezone(), formatting.now())?;
        let timezone = tooltip.timezone.as_deref().map_or_else(|| formatting.display_timezone(), format::timezone);
        let shown = parsed.with_time_zone(timezone);
        let format = tooltip.format.clone().unwrap_or_default();

        Some(match tooltip.kind {
            "since" => date::diff_for_humans_in(&shown, formatting.now(), &formatting.locale),
            "iso" => date::iso_format_in(&shown, &format, &formatting.locale),
            _ => date::translated_format(&shown, &format, &formatting.locale),
        })
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let state = self.entry.raw_state(scope, container);
        let related = if self.entry.has_state_using() { None } else { scope.record.as_ref().and_then(|record| related_items(record, &self.entry.name)) };
        let related = related.as_deref();
        let formatted = self.format_for_display(&state, scope, related);

        let (mut color, mut item_colors) = self.per_item(self.color.as_ref(), &state, related, scope);
        let (mut icon, mut item_icons) = self.per_item(self.icon.as_ref(), &state, related, scope);
        icon = icon.map(|icon| crate::icons::resolve(&icon));
        item_icons = item_icons.map(|icons| icons.into_iter().map(|icon| icon.map(|icon| crate::icons::resolve(&icon))).collect());

        let mut url = Value::Null;
        let mut item_urls = Value::Null;

        match (&self.entry.url, related) {
            (Some(Dynamic::Using(callback)), Some(items)) => {
                let urls: Vec<Value> = items
                    .iter()
                    .map(|(value, owner)| json!(callback(&Item { state: value, record: scope.record.as_ref(), related: owner.as_ref(), scope }).and_then(|url| html::sanitize_url(&url))))
                    .collect();
                item_urls = Value::Array(urls);
            }
            _ => url = json!(self.entry.url(&Item { state: &state, record: scope.record.as_ref(), related: None, scope })),
        }

        if color.is_none() && item_colors.is_none() {
            (color, item_colors) = self.enum_property(&state, |case| case.color.clone());
        }

        if icon.is_none() && item_icons.is_none() {
            (icon, item_icons) = self.enum_property(&state, |case| case.icon.as_deref().map(crate::icons::resolve));
        }

        let has_icon = icon.is_some() || item_icons.is_some();
        let list_limit = self.expandable_limited_list && self.list_limit.is_some();

        let props = vec![
            ("html", flag(self.html || self.markdown)),
            ("listWithLineBreaks", flag(self.list_with_line_breaks)),
            ("bulleted", flag(self.bulleted)),
            ("placeholder", json!(self.entry.placeholder)),
            ("boolean", flag(self.boolean)),
            ("size", json!(self.size)),
            ("weight", json!(self.weight)),
            ("fontFamily", json!(self.font_family)),
            ("lineClamp", json!(self.line_clamp)),
            ("badge", flag(self.badge)),
            ("copyable", flag(self.copyable)),
            ("copyMessage", json!(self.copy_message)),
            ("copyMessageDuration", json!(self.copy_message_duration)),
            ("wrap", flag(self.wrap)),
            ("expandableLimitedList", flag(list_limit)),
            ("listLimit", if list_limit { json!(self.list_limit) } else { Value::Null }),
            ("color", json!(color)),
            ("icon", json!(icon)),
            ("iconPosition", if has_icon { json!(if self.icon_after { "after" } else { "before" }) } else { Value::Null }),
            ("iconColor", json!(self.icon_color)),
            ("prose", flag(self.prose)),
            ("itemColors", json!(item_colors)),
            ("itemIcons", json!(item_icons)),
            ("itemUrls", item_urls),
        ];

        let mut schema = self.entry.render(&Spec { kind: "TextEntry", kebab: "text-entry", default_columns: json!({ "default": 1 }) }, scope, container, props, formatted, url);

        if schema.get("tooltip").is_none()
            && let Some(tooltip) = self.date_tooltip_text(&state, scope)
        {
            schema["tooltip"] = json!(tooltip);
        }

        schema
    }
}

/// `[value, null]` when every item gives the same, else `[null, values]`.
fn distinct(values: Vec<Option<String>>) -> (Option<String>, Option<Vec<Option<String>>>) {
    match values.first() {
        None => (None, None),
        Some(first) if values.iter().all(|value| value == first) => (first.clone(), None),
        Some(_) => (None, Some(values)),
    }
}

fn dynamic(option: &Dynamic, item: &Item<'_>) -> Option<String> {
    match option {
        Dynamic::Fixed(value) => Some(value.clone()),
        Dynamic::Using(callback) => callback(item),
    }
}

/// PHP's `(bool)`.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(_) => true,
    }
}

/// PHP's `is_numeric()` as a number.
pub(crate) fn numeric_value(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => {
            let trimmed = text.trim();
            let valid = !trimmed.is_empty() && trimmed.chars().all(|character| character.is_ascii_digit() || matches!(character, '.' | '-' | '+' | 'e' | 'E'));

            valid.then(|| trimmed.parse::<f64>().ok()).flatten().filter(|number| number.is_finite())
        }
        _ => None,
    }
}

fn integer(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or_else(|| number.as_f64().unwrap_or(0.0) as i64),
        Value::String(text) => text.trim().parse::<f64>().map_or(0, |number| number as i64),
        Value::Bool(flag) => i64::from(*flag),
        _ => 0,
    }
}

/// PHP's `(string)` of a scalar: `true` → `"1"`, `false` → `""`, `1.0` → `"1"`.
pub(crate) fn php_string(value: &Value) -> String {
    scalar_text(value).unwrap_or_default()
}

/// A scalar as PHP prints it, or `None` for arrays, objects and `null`.
pub(crate) fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::Bool(true) => Some("1".into()),
        Value::Bool(false) => Some(String::new()),
        Value::Number(number) => Some(match (number.as_i64(), number.as_f64()) {
            (Some(integer), _) => integer.to_string(),
            (None, Some(float)) if float.fract() == 0.0 && float.abs() < 1e15 => format!("{float:.0}"),
            (None, Some(float)) => format!("{float}"),
            _ => number.to_string(),
        }),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}
