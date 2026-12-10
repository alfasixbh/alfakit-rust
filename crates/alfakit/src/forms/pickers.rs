//! `DatePicker`, `DateTimePicker` and `TimePicker`: one type (`DatePicker`) with three
//! constructors, as in PHP where the two others extend `DatePicker`.
//!
//! Values are stored as text (`Y-m-d`, `Y-m-d H:i[:s]`, `H:i[:s]`). A picker with a date and a
//! time shows its value in its `timezone()` (default the panel's) and stores it in the
//! application's (`Formatting::app_timezone`, UTC by default), as PHP's does; dates and times
//! of day are not shifted.

use jiff::civil;
use jiff::tz::TimeZone;
use laravel::validation::{Field as RuleField, InputValue, Message, Rule, RuleError, ValidationRule};
use serde_json::{Map, Value, json};

use super::affixes::Affixes;
use super::base::FieldBase;
use super::dates;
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

    /// The time zone the picker shows and reads a date and time in (default the panel's,
    /// `Panel::timezone`); the value is stored in the application's.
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

    /// A date in the field's own format (`05/12/2026` for `d/m/Y` is 5 December), else in a
    /// format databases store (`2026-12-05`, `2026-12-05 10:00:00`, `10:00`). Never guessed
    /// first: day and month are not swapped.
    pub(crate) fn parse(&self, text: &str) -> Option<dates::Moment> {
        dates::parse_in(text, &self.resolved_format()).or_else(|| dates::parse(text))
    }

    /// A date in the stored format, or `None` when it doesn't parse.
    fn normalize(&self, text: &str) -> Option<String> {
        self.parse(text).map(|moment| dates::format(moment, &self.resolved_format()))
    }

    /// Whether values move between the stored time zone and the picker's: only with a date and
    /// a time (PHP `shiftsTimezone()`).
    fn shifts_timezone(&self) -> bool {
        self.has_date() && self.has_time()
    }

    /// The time zone the picker shows: its own, else the panel's.
    fn display_timezone(&self, scope: &Scope) -> String {
        self.timezone.clone().unwrap_or_else(|| scope.formatting.timezone.clone())
    }

    /// `text` read in the time zone `from` and written, in the stored format, in `to`: the
    /// field's format first, then a stored one (`2026-12-10 07:00:00`, `2026-12-10 07:00`, or
    /// RFC 3339 with an offset, which wins over `from`). `None` when a zone is unknown or the
    /// text is no date.
    fn shift(&self, text: &str, from: &str, to: &str, scope: &Scope) -> Option<String> {
        let (from, to) = (TimeZone::get(from).ok()?, TimeZone::get(to).ok()?);
        let format = self.resolved_format();
        let zoned = match dates::parse_in(text, &format) {
            Some((year, month, day, hour, minute, second)) => {
                let date = civil::Date::new(i16::try_from(year).ok()?, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()?;
                let time = civil::Time::new(i8::try_from(hour).ok()?, i8::try_from(minute).ok()?, i8::try_from(second).ok()?, 0).ok()?;

                date.to_datetime(time).to_zoned_datetime(from).ok()?
            }
            None => crate::format::date::parse(text, &from, scope.formatting.now())?,
        };
        let local = zoned.with_time_zone(to).datetime();
        let moment = (
            i32::from(local.year()),
            local.month().unsigned_abs().into(),
            local.day().unsigned_abs().into(),
            local.hour().unsigned_abs().into(),
            local.minute().unsigned_abs().into(),
            local.second().unsigned_abs().into(),
        );

        Some(dates::format(moment, &format))
    }

    /// A stored value as the picker shows it: in the stored format and, with a date and a time,
    /// in the picker's time zone (PHP `normalizeDate()`).
    fn for_display(&self, text: &str, scope: &Scope) -> Option<String> {
        if self.shifts_timezone()
            && let Some(shifted) = self.shift(text, &scope.formatting.app_timezone, &self.display_timezone(scope), scope)
        {
            return Some(shifted);
        }

        self.normalize(text)
    }

    /// A submitted value as it is stored: in the stored format and, with a date and a time, in
    /// the application's time zone (PHP `denormalizeDate()`).
    fn for_storage(&self, text: &str, scope: &Scope) -> Option<String> {
        if self.shifts_timezone()
            && let Some(shifted) = self.shift(text, &self.display_timezone(scope), &scope.formatting.app_timezone, scope)
        {
            return Some(shifted);
        }

        self.normalize(text)
    }

    /// What a value is compared with `min_date()` / `max_date()` by: the day of a date, the
    /// time of a time of day, the whole moment of a date-time.
    fn comparable(&self, text: &str) -> Option<dates::Moment> {
        let (year, month, day, hour, minute, second) = self.parse(text)?;

        Some(match (self.has_date(), self.has_time()) {
            (true, false) => (year, month, day, 0, 0, 0),
            (false, _) => (0, 0, 0, hour, minute, second),
            (true, true) => (year, month, day, hour, minute, second),
        })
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
        // Sent in the field's format, the one the renderers read them with (PHP: a string bound
        // in another format, `2026-12-01` for a `d/m/Y` field, is reformatted).
        props.insert("minDate".into(), json!(self.min_date.as_deref().map(|date| self.normalize(date).unwrap_or_else(|| date.to_owned()))));
        props.insert("maxDate".into(), json!(self.max_date.as_deref().map(|date| self.normalize(date).unwrap_or_else(|| date.to_owned()))));
        props.insert("disabledDates".into(), if disabled.is_empty() { Value::Null } else { json!(disabled) });
        props.insert("native".into(), json!(self.native));
        props.insert("timezone".into(), json!(self.timezone.clone().unwrap_or_else(|| scope.formatting.timezone.clone())));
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

/// Refuses the days of `disabledDates()`, reading the value in the picker's format.
struct NotOnDays {
    picker: DatePicker,
    days: Vec<String>,
}

impl ValidationRule for NotOnDays {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let day = field.value.and_then(InputValue::as_str).and_then(|text| self.picker.parse(text)).map(|moment| dates::format(moment, "Y-m-d"));

        match day {
            Some(day) if self.days.contains(&day) => Err(field.reject("The selected :attribute is invalid.")),
            _ => Ok(()),
        }
    }
}

/// Laravel's `date`, for a value in the picker's own format (or a stored one).
struct IsDate(DatePicker);

impl ValidationRule for IsDate {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        match field.value.and_then(InputValue::as_str) {
            Some(text) if self.0.parse(text).is_some() => Ok(()),
            _ => Err(field.reject("The :attribute field must be a valid date.")),
        }
    }
}

/// `after_or_equal:` / `before_or_equal:` a bound, both read in the picker's format (Laravel's
/// own rules read `05/12/2026` as 12 May). The message shows the bound in the field's format.
struct Bound {
    picker: DatePicker,
    bound: dates::Moment,
    display: String,
    after: bool,
}

impl ValidationRule for Bound {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(InputValue::as_str).and_then(|text| self.picker.comparable(text)) else {
            return Ok(());
        };
        let date = &self.display;

        if self.after && value < self.bound {
            return Err(field.reject(Message::new("The :attribute field must be a date after or equal to :date.").with("date", date.clone())));
        }

        if !self.after && value > self.bound {
            return Err(field.reject(Message::new("The :attribute field must be a date before or equal to :date.").with("date", date.clone())));
        }

        Ok(())
    }
}

impl Field for DatePicker {
    field_common!();

    fn default_state(&self, scope: &Scope) -> Value {
        match self.base.default.clone() {
            Some(Value::String(text)) => json!(self.for_display(&text, scope).unwrap_or(text)),
            Some(other) => other,
            None => Value::Null,
        }
    }

    /// Without a scope: shown in the picker's own time zone, else UTC.
    fn hydrate(&self, record: &Record) -> Value {
        self.hydrate_in(record, &Scope::new("", Default::default()))
    }

    fn hydrate_in(&self, record: &Record, scope: &Scope) -> Value {
        let value = match record.get(self.base.path()) {
            Some(Value::String(text)) if !text.is_empty() => json!(self.for_display(text, scope).unwrap_or_else(|| text.clone())),
            Some(other) => other.clone(),
            None => Value::Null,
        };

        self.base.format(value)
    }

    fn dehydrate(&self, value: Value, scope: &Scope) -> Option<Value> {
        let value = match value {
            Value::String(text) if text.trim().is_empty() => Value::Null,
            Value::String(text) => json!(self.for_storage(&text, scope).unwrap_or(text)),
            other => other,
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules_with(scope, |rules| {
            for (bound, after, name) in [(&self.min_date, true, "after_or_equal"), (&self.max_date, false, "before_or_equal")] {
                let Some(bound) = bound else { continue };

                if let Some(moment) = self.comparable(bound) {
                    let display = self.normalize(bound).unwrap_or_else(|| bound.clone());
                    rules.add(format!("{name}:{bound}"), Rule::custom(Bound { picker: self.clone(), bound: moment, display, after }));
                }
            }

            let days: Vec<String> = self.disabled_dates.iter().filter_map(|date| self.parse(date)).map(|moment| dates::format(moment, "Y-m-d")).collect();

            if !days.is_empty() {
                rules.push_as("not_in", Rule::custom(NotOnDays { picker: self.clone(), days }));
            }

            // A time of day has no year, month or day, which Laravel's `date` rule requires.
            if self.has_date() {
                rules.add("date", Rule::custom(IsDate(self.clone())));
            }
        })
    }
}
