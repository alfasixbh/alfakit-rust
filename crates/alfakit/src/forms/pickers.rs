//! `DatePicker`, `DateTimePicker` and `TimePicker`: one type (`DatePicker`) with three
//! constructors, as in PHP where the two others extend `DatePicker`.
//!
//! Values are stored as text (`Y-m-d`, `Y-m-d H:i[:s]`, `H:i[:s]`). The `timezone()` is sent to
//! the picker; stored values are not shifted between time zones (no timezone database here),
//! so keep the panel and storage on the same zone (UTC by default).

use laravel::validation::{Field as RuleField, InputValue, Rule, RuleError, ValidationRule};
use serde_json::{Map, Value, json};

use super::affixes::Affixes;
use super::base::FieldBase;
use super::dates;
use super::rules::{Date, DateBound};
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{affix_methods, field_common, field_component, field_methods};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Date,
    DateTime,
    Time,
}

/// A date, date-time or time picker.
#[derive(Clone)]
pub struct DatePicker {
    pub(crate) base: FieldBase,
    pub(crate) affixes: Affixes,
    kind: Kind,
    format: Option<String>,
    display_format: Option<String>,
    min_date: Option<String>,
    max_date: Option<String>,
    disabled_dates: Vec<String>,
    native: bool,
    timezone: Option<String>,
    first_day_of_week: Option<u32>,
    hours_step: Option<u32>,
    minutes_step: Option<u32>,
    seconds_step: Option<u32>,
    seconds: bool,
    default_focused_date: Option<String>,
    close_on_date_selection: bool,
    locale: Option<String>,
    datalist: Vec<String>,
}

/// A date and time picker (`DatePicker` with a time).
pub struct DateTimePicker;

impl DateTimePicker {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> DatePicker {
        DatePicker::with_kind(name, Kind::DateTime)
    }
}

/// A time picker (`DatePicker` without a date).
pub struct TimePicker;

impl TimePicker {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> DatePicker {
        DatePicker::with_kind(name, Kind::Time)
    }
}

field_methods!(DatePicker);
field_component!(DatePicker);
affix_methods!(DatePicker);

/// The first day of the week in a locale: 6 (Saturday) for Arabic and Persian, 0 (Sunday) for
/// English, Hebrew and East Asian languages, 1 (Monday) elsewhere.
fn first_day_for(locale: &str) -> u32 {
    let language = locale.split(['-', '_']).next().unwrap_or(locale);

    match language {
        "ar" | "fa" => 6,
        "en" | "he" | "ja" | "ko" | "zh" | "hi" => 0,
        "pt" if locale.ends_with("BR") => 0,
        _ => 1,
    }
}

impl DatePicker {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self::with_kind(name, Kind::Date)
    }

    fn with_kind(name: impl Into<String>, kind: Kind) -> Self {
        Self {
            base: FieldBase::choice(name),
            affixes: Affixes::default(),
            kind,
            format: None,
            display_format: None,
            min_date: None,
            max_date: None,
            disabled_dates: Vec::new(),
            native: true,
            timezone: None,
            first_day_of_week: None,
            hours_step: None,
            minutes_step: None,
            seconds_step: None,
            seconds: false,
            default_focused_date: None,
            close_on_date_selection: true,
            locale: None,
            datalist: Vec::new(),
        }
    }

    /// The stored format, in PHP date letters (`Y-m-d`).
    #[must_use]
    pub fn format(mut self, format: impl Into<String>) -> Self {
        self.format = Some(format.into());
        self
    }

    /// How the picker shows the value (`d/m/Y`).
    #[must_use]
    pub fn display_format(mut self, format: impl Into<String>) -> Self {
        self.display_format = Some(format.into());
        self
    }

    /// The earliest date (`after_or_equal`).
    #[must_use]
    pub fn min_date(mut self, date: impl Into<String>) -> Self {
        self.min_date = Some(date.into());
        self
    }

    /// The latest date (`before_or_equal`).
    #[must_use]
    pub fn max_date(mut self, date: impl Into<String>) -> Self {
        self.max_date = Some(date.into());
        self
    }

    /// Days that can't be picked (and are refused when submitted).
    #[must_use]
    pub fn disabled_dates(mut self, dates: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.disabled_dates = dates.into_iter().map(Into::into).collect();
        self
    }

    /// The browser's own input (default) or AlfaKit's calendar.
    #[must_use]
    pub fn native(mut self, native: bool) -> Self {
        self.native = native;
        self
    }

    /// The time zone the picker shows (default `UTC`).
    #[must_use]
    pub fn timezone(mut self, timezone: impl Into<String>) -> Self {
        self.timezone = Some(timezone.into());
        self
    }

    /// 0 (Sunday) to 6 (Saturday).
    #[must_use]
    pub fn first_day_of_week(mut self, day: u32) -> Self {
        self.first_day_of_week = Some(day % 7);
        self
    }

    /// Sets `week_starts_on_monday` (week starts on monday).
    #[must_use]
    pub fn week_starts_on_monday(self) -> Self {
        self.first_day_of_week(1)
    }

    /// Sets `week_starts_on_sunday` (week starts on sunday).
    #[must_use]
    pub fn week_starts_on_sunday(self) -> Self {
        self.first_day_of_week(0)
    }

    /// Sets `hours_step` (hours step).
    #[must_use]
    pub fn hours_step(mut self, step: u32) -> Self {
        self.hours_step = Some(step);
        self
    }

    /// Sets `minutes_step` (minutes step).
    #[must_use]
    pub fn minutes_step(mut self, step: u32) -> Self {
        self.minutes_step = Some(step);
        self
    }

    /// Sets `seconds_step` (seconds step).
    #[must_use]
    pub fn seconds_step(mut self, step: u32) -> Self {
        self.seconds_step = Some(step);
        self
    }

    /// Whether the time has seconds.
    #[must_use]
    pub fn seconds(mut self, seconds: bool) -> Self {
        self.seconds = seconds;
        self
    }

    /// The month the calendar opens on when empty.
    #[must_use]
    pub fn default_focused_date(mut self, date: impl Into<String>) -> Self {
        self.default_focused_date = Some(date.into());
        self
    }

    /// Sets `close_on_date_selection` (close on date selection).
    #[must_use]
    pub fn close_on_date_selection(mut self, close: bool) -> Self {
        self.close_on_date_selection = close;
        self
    }

    /// The calendar's language (`ar`, `fr`); also picks the first day of the week.
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into().replace('_', "-"));
        self
    }

    /// Suggested values.
    #[must_use]
    pub fn datalist(mut self, options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.datalist = options.into_iter().map(Into::into).collect();
        self
    }

    fn has_date(&self) -> bool {
        self.kind != Kind::Time
    }

    fn has_time(&self) -> bool {
        self.kind != Kind::Date
    }

    /// The stored format.
    pub fn resolved_format(&self) -> String {
        if let Some(format) = &self.format {
            return format.clone();
        }

        match (self.has_date(), self.has_time(), self.seconds) {
            (false, _, true) => "H:i:s".into(),
            (false, _, false) => "H:i".into(),
            (true, false, _) => "Y-m-d".into(),
            (true, true, true) => "Y-m-d H:i:s".into(),
            (true, true, false) => "Y-m-d H:i".into(),
        }
    }

    /// A date in the stored format, or `None` when it doesn't parse.
    fn normalize(&self, text: &str) -> Option<String> {
        dates::parse(text).map(|moment| dates::format(moment, &self.resolved_format()))
    }

    fn step(step: Option<u32>) -> Option<u32> {
        step.filter(|step| *step > 1)
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let disabled: Vec<String> = self.disabled_dates.iter().filter_map(|date| self.normalize(date)).collect();
        let first_day = self.first_day_of_week.unwrap_or_else(|| self.locale.as_deref().map_or(0, first_day_for));
        let focused = if self.has_date() { self.default_focused_date.as_deref().and_then(|date| self.normalize(date)) } else { None };

        let mut props = Map::new();
        props.insert("format".into(), json!(self.resolved_format()));
        props.insert("displayFormat".into(), json!(self.display_format));
        props.insert("hasDate".into(), json!(self.has_date()));
        props.insert("hasTime".into(), json!(self.has_time()));
        props.insert("hasSeconds".into(), if self.seconds { json!(true) } else { Value::Null });
        props.insert("minDate".into(), json!(self.min_date));
        props.insert("maxDate".into(), json!(self.max_date));
        props.insert("disabledDates".into(), if disabled.is_empty() { Value::Null } else { json!(disabled) });
        props.insert("native".into(), json!(self.native));
        props.insert("timezone".into(), json!(self.timezone.clone().unwrap_or_else(|| "UTC".into())));
        props.insert("firstDayOfWeek".into(), json!(first_day));
        props.insert("hoursStep".into(), json!(if self.has_time() { Self::step(self.hours_step) } else { None }));
        props.insert("minutesStep".into(), json!(if self.has_time() { Self::step(self.minutes_step) } else { None }));
        props.insert("secondsStep".into(), json!(if self.has_time() && self.seconds { Self::step(self.seconds_step) } else { None }));
        props.insert("defaultFocusedDate".into(), json!(focused));
        props.insert("closeOnDateSelection".into(), json!(self.close_on_date_selection));
        props.insert("locale".into(), json!(self.locale));
        props.insert("datalist".into(), if self.datalist.is_empty() { Value::Null } else { json!(self.datalist) });
        self.affixes.extend(&mut props);

        let kind = match self.kind {
            Kind::Date => "DatePicker",
            Kind::DateTime => "DateTimePicker",
            Kind::Time => "TimePicker",
        };

        self.base.to_schema(kind, scope, props)
    }
}

/// Refuses the days of `disabledDates()`.
struct NotOnDays(Vec<String>);

impl ValidationRule for NotOnDays {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let day = field.value.and_then(InputValue::as_str).and_then(dates::parse).map(|moment| dates::format(moment, "Y-m-d"));

        match day {
            Some(day) if self.0.contains(&day) => Err(field.reject("The selected :attribute is invalid.")),
            _ => Ok(()),
        }
    }
}

impl Field for DatePicker {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        match self.base.default.clone() {
            Some(Value::String(text)) => json!(self.normalize(&text).unwrap_or(text)),
            Some(other) => other,
            None => Value::Null,
        }
    }

    fn hydrate(&self, record: &Record) -> Value {
        let value = match record.get(self.base.path()) {
            Some(Value::String(text)) if !text.is_empty() => json!(self.normalize(text).unwrap_or_else(|| text.clone())),
            Some(other) => other.clone(),
            None => Value::Null,
        };

        self.base.format(value)
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        let value = match value {
            Value::String(text) if text.trim().is_empty() => Value::Null,
            Value::String(text) => json!(self.normalize(&text).unwrap_or(text)),
            other => other,
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            if let Some(min) = &self.min_date {
                rules.add(format!("after_or_equal:{min}"), Rule::custom(DateBound { date: min.clone(), after: true }));
            }

            if let Some(max) = &self.max_date {
                rules.add(format!("before_or_equal:{max}"), Rule::custom(DateBound { date: max.clone(), after: false }));
            }

            let days: Vec<String> = self.disabled_dates.iter().filter_map(|date| dates::parse(date)).map(|moment| dates::format(moment, "Y-m-d")).collect();

            if !days.is_empty() {
                rules.push(Rule::custom(NotOnDays(days)));
            }

            // A time of day has no year, month or day, which Laravel's `date` rule requires.
            if self.has_date() {
                rules.add("date", Rule::custom(Date));
            }
        })
    }
}
