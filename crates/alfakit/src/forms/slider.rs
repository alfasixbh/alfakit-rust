//! `Slider`: a number (or a range of numbers) picked on a track, with pips computed on the
//! server as PHP computes them (`Slider::getPips()`).

use std::sync::Arc;

use laravel::validation::{Field as RuleField, InputValue, Rule, RuleError, ValidationRule};
use serde_json::{Map, Value, json};

use super::base::{FieldBase, number, truthy};
use super::rules::{Bound, Count, IsArray, Numeric, format_number};
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods};

const MAX_PIPS: usize = 101;

/// How pips are placed (`PipsMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipsMode {
    /// A pip on every step.
    Steps,
    /// Pips at percentages of the track (`pips_values`).
    Positions,
    /// A number of evenly spread pips (`pips_count`).
    Count,
    /// Pips at given values (`pips_values`).
    Values,
}

/// A flag for one thumb or each (`tooltips([true, false])`).
#[derive(Clone, Debug)]
pub enum Flags {
    All(bool),
    Each(Vec<bool>),
}

impl From<bool> for Flags {
    fn from(flag: bool) -> Self {
        Self::All(flag)
    }
}

impl From<Vec<bool>> for Flags {
    fn from(flags: Vec<bool>) -> Self {
        Self::Each(flags)
    }
}

impl<const N: usize> From<[bool; N]> for Flags {
    fn from(flags: [bool; N]) -> Self {
        Self::Each(flags.to_vec())
    }
}

impl Flags {
    fn schema(&self) -> Value {
        match self {
            Self::All(true) => json!(true),
            Self::All(false) => Value::Null,
            Self::Each(flags) if flags.is_empty() => Value::Null,
            Self::Each(flags) => json!(flags),
        }
    }
}

/// A pip-type override (`pipsFilter`): `(value, type) → type` (-1 hides it).
pub type PipsFilter = Arc<dyn Fn(f64, i64) -> i64 + Send + Sync>;

/// A slider.
#[derive(Clone)]
pub struct Slider {
    pub(crate) base: FieldBase,
    min: f64,
    max: f64,
    step: Option<f64>,
    decimal_places: Option<i32>,
    multiple: Option<bool>,
    tooltips: Flags,
    pips: bool,
    pips_mode: Option<PipsMode>,
    pips_density: Option<f64>,
    pips_values: Vec<f64>,
    pips_count: Option<usize>,
    stepped_pips: bool,
    pips_filter: Option<PipsFilter>,
    range_padding: Option<(f64, f64)>,
    rtl: Option<bool>,
    behavior: Vec<String>,
    non_linear_points: Vec<(f64, f64, Option<f64>)>,
    fill_track: Flags,
    vertical: bool,
    top_to_bottom: bool,
    min_difference: Option<f64>,
    max_difference: Option<f64>,
}

field_methods!(Slider);
field_component!(Slider);

impl Slider {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            base: FieldBase::new(name),
            min: 0.0,
            max: 100.0,
            step: None,
            decimal_places: None,
            multiple: None,
            tooltips: Flags::All(false),
            pips: false,
            pips_mode: None,
            pips_density: None,
            pips_values: Vec::new(),
            pips_count: None,
            stepped_pips: false,
            pips_filter: None,
            range_padding: None,
            rtl: None,
            behavior: Vec::new(),
            non_linear_points: Vec::new(),
            fill_track: Flags::All(false),
            vertical: false,
            top_to_bottom: false,
            min_difference: None,
            max_difference: None,
        }
    }

    /// Sets `min_value` (min value).
    #[must_use]
    pub fn min_value(mut self, value: impl Into<f64>) -> Self {
        self.min = value.into();
        self
    }

    /// Sets `max_value` (max value).
    #[must_use]
    pub fn max_value(mut self, value: impl Into<f64>) -> Self {
        self.max = value.into();
        self
    }

    /// Sets `range` (range).
    #[must_use]
    pub fn range(self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        self.min_value(min).max_value(max)
    }

    /// Sets `step` (step).
    #[must_use]
    pub fn step(mut self, step: impl Into<f64>) -> Self {
        self.step = Some(step.into());
        self
    }

    /// Rounds values (and the default step) to this many decimals.
    #[must_use]
    pub fn decimal_places(mut self, places: i32) -> Self {
        self.decimal_places = Some(places);
        self
    }

    /// Two or more thumbs; the state is a sorted list.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = Some(true);
        self
    }

    /// Value tooltips on the thumbs (`true`, or one flag per thumb).
    #[must_use]
    pub fn tooltips(mut self, tooltips: impl Into<Flags>) -> Self {
        self.tooltips = tooltips.into();
        self
    }

    /// Pips under the track (`pips_mode` places them; `pips_density` adds plain ticks).
    #[must_use]
    pub fn pips(mut self) -> Self {
        self.pips = true;
        self
    }

    /// Sets `pips_mode` (pips mode).
    #[must_use]
    pub fn pips_mode(mut self, mode: PipsMode) -> Self {
        self.pips = true;
        self.pips_mode = Some(mode);
        self
    }

    /// Plain ticks every `percent` of the track.
    #[must_use]
    pub fn pips_density(mut self, percent: impl Into<f64>) -> Self {
        self.pips_density = Some(percent.into());
        self
    }

    /// The values (`PipsMode::Values`) or percentages (`PipsMode::Positions`) of the pips.
    #[must_use]
    pub fn pips_values(mut self, values: impl IntoIterator<Item = impl Into<f64>>) -> Self {
        self.pips_values = values.into_iter().map(Into::into).collect();
        self
    }

    /// The number of pips of `PipsMode::Count`.
    #[must_use]
    pub fn pips_count(mut self, count: usize) -> Self {
        self.pips_count = Some(count);
        self
    }

    /// Moves pips onto the nearest step.
    #[must_use]
    pub fn stepped_pips(mut self) -> Self {
        self.stepped_pips = true;
        self
    }

    /// Changes a pip's type: 1 labelled, 2 large, 0 small, -1 hidden.
    #[must_use]
    pub fn pips_filter(mut self, filter: impl Fn(f64, i64) -> i64 + Send + Sync + 'static) -> Self {
        self.pips_filter = Some(Arc::new(filter));
        self
    }

    /// Keeps the thumbs this far from the ends (`[start, end]`).
    #[must_use]
    pub fn range_padding(mut self, start: impl Into<f64>, end: impl Into<f64>) -> Self {
        self.range_padding = Some((start.into().max(0.0), end.into().max(0.0)));
        self
    }

    /// Sets `rtl` (rtl).
    #[must_use]
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = Some(rtl);
        self
    }

    /// noUiSlider behaviours: `tap`, `drag`, `fixed`, `snap`, `unconstrained`, `smooth-steps`.
    #[must_use]
    pub fn behavior(mut self, behavior: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let known = ["tap", "drag", "fixed", "snap", "unconstrained", "smooth-steps"];
        let mut values: Vec<String> = Vec::new();

        for item in behavior.into_iter().map(Into::into) {
            if known.contains(&item.as_str()) && !values.contains(&item) {
                values.push(item);
            }
        }

        self.behavior = values;
        self
    }

    /// A value at a percentage of the track (`["50%" => 100]`), optionally with its own step.
    #[must_use]
    pub fn non_linear_point(mut self, percent: f64, value: f64, step: Option<f64>) -> Self {
        if percent > 0.0 && percent < 100.0 {
            self.non_linear_points.push((percent, value, step.filter(|step| *step > 0.0)));
            self.non_linear_points.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        self
    }

    /// Colours the track between thumbs (`true`, or a flag per segment).
    #[must_use]
    pub fn fill_track(mut self, fill: impl Into<Flags>) -> Self {
        self.fill_track = fill.into();
        self
    }

    /// Sets `vertical` (vertical).
    #[must_use]
    pub fn vertical(mut self, top_to_bottom: bool) -> Self {
        self.vertical = true;
        self.top_to_bottom = top_to_bottom;
        self
    }

    /// The smallest gap between thumbs.
    #[must_use]
    pub fn min_difference(mut self, difference: impl Into<f64>) -> Self {
        self.min_difference = Some(difference.into());
        self
    }

    /// The largest gap between thumbs.
    #[must_use]
    pub fn max_difference(mut self, difference: impl Into<f64>) -> Self {
        self.max_difference = Some(difference.into());
        self
    }

    fn resolved_step(&self) -> f64 {
        match (self.step, self.decimal_places) {
            (Some(step), _) if step > 0.0 => step,
            (_, Some(places)) if places > 0 => 10f64.powi(-places),
            _ => 1.0,
        }
    }

    fn is_multiple(&self, scope: &Scope) -> bool {
        if let Some(multiple) = self.multiple {
            return multiple;
        }

        if matches!(self.base.default, Some(Value::Array(_))) {
            return true;
        }

        match scope.record.as_ref().and_then(|record| record.get(self.base.path())) {
            Some(value) if !value.is_null() => stored_list(value).is_some(),
            _ => matches!(scope.get(self.base.path()), Some(Value::Array(_))),
        }
    }

    fn padding(&self) -> (f64, f64) {
        self.range_padding.unwrap_or((0.0, 0.0))
    }

    fn selectable(&self) -> (f64, f64) {
        let (start, end) = self.padding();
        (self.min + start, self.max - end)
    }

    fn round(&self, value: f64) -> f64 {
        match self.decimal_places {
            Some(places) if places <= 0 => value.round(),
            Some(places) => {
                let factor = 10f64.powi(places);
                (value * factor).round() / factor
            }
            None => (value * 1e10).round() / 1e10,
        }
    }

    /// `(fromPercent, toPercent, fromValue, toValue, step)` of each part of the track.
    fn sections(&self) -> Vec<(f64, f64, f64, f64, f64)> {
        let mut points = vec![(0.0, self.min, Some(self.resolved_step()))];
        points.extend(self.non_linear_points.iter().map(|(percent, value, step)| (*percent, *value, *step)));
        points.push((100.0, self.max, None));

        let mut step = self.resolved_step();

        points
            .windows(2)
            .map(|pair| {
                step = pair[0].2.unwrap_or(step);
                (pair[0].0, pair[1].0, pair[0].1, pair[1].1, step)
            })
            .collect()
    }

    fn value_to_percent(&self, value: f64) -> f64 {
        for (from_percent, to_percent, from_value, to_value, _) in self.sections() {
            if value <= to_value || to_percent >= 100.0 {
                if to_value == from_value {
                    return from_percent;
                }
                let ratio = ((value - from_value) / (to_value - from_value)).clamp(0.0, 1.0);
                return from_percent + ratio * (to_percent - from_percent);
            }
        }

        100.0
    }

    fn percent_to_value(&self, percent: f64, snap: bool) -> f64 {
        for (from_percent, to_percent, from_value, to_value, step) in self.sections() {
            if percent <= to_percent || to_percent >= 100.0 {
                let ratio = if to_percent == from_percent { 0.0 } else { ((percent - from_percent) / (to_percent - from_percent)).clamp(0.0, 1.0) };
                let mut value = from_value + ratio * (to_value - from_value);

                if snap && step > 0.0 {
                    value = to_value.min(from_value + ((value - from_value) / step).round() * step);
                }

                return self.round(value);
            }
        }

        self.max
    }

    fn default_pips(&self, density: Option<f64>) -> Vec<(f64, i64)> {
        let mut interval = density.filter(|density| *density > 0.0).unwrap_or_else(|| self.resolved_step());

        if interval <= 0.0 {
            interval = 1.0;
        }

        while (self.max - self.min) / interval > (MAX_PIPS - 1) as f64 {
            interval *= 2.0;
        }

        let mut values = Vec::new();
        let mut index = 0.0;

        while self.min + index * interval < self.max + interval / 1e6 {
            values.push(self.round((self.min + index * interval).min(self.max)));
            index += 1.0;
        }

        if values.last() != Some(&self.max) {
            values.push(self.max);
        }

        let label_every = (((values.len() - 1) as f64 / 10.0).ceil() as usize).max(1);
        let last = values.len() - 1;

        values.into_iter().enumerate().map(|(index, value)| (value, if index % label_every == 0 || index == last { 1 } else { 0 })).collect()
    }

    fn mode_pips(&self, mode: PipsMode, density: Option<f64>) -> Vec<(f64, i64)> {
        let mut pips = Vec::new();

        match mode {
            PipsMode::Steps => {
                let mut points = vec![self.min, self.max];
                points.extend(self.non_linear_points.iter().map(|(_, value, _)| *value));

                for (_, _, from_value, to_value, step) in self.sections() {
                    let count = if step > 0.0 { ((to_value - from_value) / step + 1e-9).floor() as usize } else { 0 };
                    let every = ((count as f64 / (MAX_PIPS - 1) as f64).ceil() as usize).max(1);
                    let mut index = 0;

                    while index <= count {
                        let value = from_value + index as f64 * step;
                        pips.push((value, if points.contains(&value) { 1 } else { 2 }));
                        index += every;
                    }

                    pips.push((to_value, 1));
                }
            }
            PipsMode::Positions => {
                for percent in &self.pips_values {
                    pips.push((self.percent_to_value(percent.clamp(0.0, 100.0), false), 1));
                }
            }
            PipsMode::Count => {
                let count = self.pips_count.or(self.pips_values.first().map(|value| *value as usize)).unwrap_or(2).clamp(2, MAX_PIPS);

                for index in 0..count {
                    pips.push((self.percent_to_value(index as f64 * 100.0 / (count - 1) as f64, false), 1));
                }
            }
            PipsMode::Values => {
                pips.extend(self.pips_values.iter().map(|value| (*value, 1)));
            }
        }

        if let Some(density) = density {
            let density = density.max(100.0 / (MAX_PIPS - 1) as f64);
            let mut percent: f64 = 0.0;

            while percent <= 100.0 + 1e-9 {
                pips.push((self.percent_to_value(percent.min(100.0), false), 0));
                percent += density;
            }
        }

        pips
    }

    /// The pips the renderer draws: `{value, percent, type}`, one per value.
    pub fn pip_list(&self) -> Option<Value> {
        if !self.pips {
            return None;
        }

        if self.max <= self.min {
            return Some(json!([]));
        }

        let density = self.pips_density.filter(|density| *density > 0.0);
        let mut candidates = match self.pips_mode {
            Some(mode) => self.mode_pips(mode, density),
            None => self.default_pips(density),
        };

        if self.stepped_pips {
            for candidate in &mut candidates {
                if candidate.1 != 0 {
                    candidate.0 = self.percent_to_value(self.value_to_percent(candidate.0), true);
                }
            }
        }

        let mut pips: Vec<(f64, f64, i64)> = Vec::new();

        for (value, kind) in candidates {
            let value = self.round(value);
            let kind = match &self.pips_filter {
                Some(filter) => filter(value, kind),
                None => kind,
            };

            if kind < 0 || value < self.min || value > self.max {
                continue;
            }

            if let Some(existing) = pips.iter_mut().find(|(known, _, _)| *known == value) {
                if existing.2 == 1 || kind == 0 {
                    continue;
                }
                *existing = (value, ((self.value_to_percent(value) * 1e4).round() / 1e4), kind.min(2));
                continue;
            }

            pips.push((value, (self.value_to_percent(value) * 1e4).round() / 1e4, kind.min(2)));
        }

        pips.sort_by(|a, b| a.1.total_cmp(&b.1));

        Some(Value::Array(pips.into_iter().map(|(value, percent, kind)| json!({ "value": number(value), "percent": number(percent), "type": kind })).collect()))
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let padding = self.padding();
        let mut props = Map::new();

        props.insert("min".into(), number(self.min));
        props.insert("max".into(), number(self.max));
        props.insert("step".into(), number(self.resolved_step()));
        props.insert("decimalPlaces".into(), json!(self.decimal_places));
        props.insert("multiple".into(), truthy(self.is_multiple(scope)));
        props.insert("tooltips".into(), self.tooltips.schema());
        props.insert("pips".into(), truthy(self.pips));
        props.insert("pipsDensity".into(), if self.pips { self.pips_density.map_or(Value::Null, number) } else { Value::Null });
        props.insert("pipList".into(), self.pip_list().unwrap_or(Value::Null));
        props.insert("rangePadding".into(), if padding == (0.0, 0.0) { Value::Null } else { json!([number(padding.0), number(padding.1)]) });
        props.insert("rtl".into(), json!(self.rtl));
        props.insert("behavior".into(), if self.behavior.is_empty() || self.behavior == ["tap"] { Value::Null } else { json!(self.behavior) });
        props.insert(
            "nonLinearPoints".into(),
            if self.non_linear_points.is_empty() {
                Value::Null
            } else {
                Value::Array(
                    self.non_linear_points
                        .iter()
                        .map(|(percent, value, step)| {
                            let mut point = json!({ "percent": number(*percent), "value": number(*value) });
                            if let Some(step) = step {
                                point["step"] = number(*step);
                            }
                            point
                        })
                        .collect(),
                )
            },
        );
        props.insert("fillTrack".into(), self.fill_track.schema());
        props.insert("vertical".into(), truthy(self.vertical));
        props.insert("topToBottom".into(), truthy(self.vertical && (self.top_to_bottom || self.rtl == Some(false))));
        props.insert("minDifference".into(), self.min_difference.map_or(Value::Null, number));
        props.insert("maxDifference".into(), self.max_difference.map_or(Value::Null, number));

        self.base.to_schema("Slider", scope, props)
    }

    fn cast(&self, value: &Value) -> f64 {
        let number = match value {
            Value::Number(number) => number.as_f64().unwrap_or_default(),
            Value::String(text) => super::rules::numeric_text(text).unwrap_or_default(),
            _ => 0.0,
        };

        match self.decimal_places {
            Some(places) if places <= 0 => number.round(),
            Some(places) => {
                let factor = 10f64.powi(places);
                (number * factor).round() / factor
            }
            None => number,
        }
    }

    fn value_rules(&self) -> FieldRules {
        let (min, max) = self.selectable();
        let mut rules = FieldRules { label: Some(self.base.label()), nullable: true, ..FieldRules::default() };

        rules.add("numeric", Rule::custom(Numeric));
        rules.add(format!("min:{}", format_number(min)), Rule::custom(Bound { value: min, min: true }));
        rules.add(format!("max:{}", format_number(max)), Rule::custom(Bound { value: max, min: false }));

        rules
    }
}

fn stored_list(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::Array(items) => Some(items.clone()),
        Value::String(text) if text.trim_start().starts_with('[') => serde_json::from_str(text).ok(),
        _ => None,
    }
}

/// The gap between neighbouring thumbs stays within `min_difference` / `max_difference`.
struct Differences {
    min: Option<f64>,
    max: Option<f64>,
    span: f64,
    /// `forms.slider.difference` in the request's language (`:min` and `:max` still in it).
    message: String,
}

impl ValidationRule for Differences {
    async fn validate(&self, field: &RuleField<'_>) -> Result<(), RuleError> {
        let Some(InputValue::Array(items)) = field.value else { return Ok(()) };
        let mut values: Vec<f64> = Vec::new();

        for item in items {
            match item {
                InputValue::Number(number) => values.push(number.as_str().parse().unwrap_or_default()),
                InputValue::String(text) => match super::rules::numeric_text(text) {
                    Some(value) => values.push(value),
                    None => return Ok(()),
                },
                _ => return Ok(()),
            }
        }

        values.sort_by(f64::total_cmp);

        for pair in values.windows(2) {
            let difference = pair[1] - pair[0];

            if self.min.is_some_and(|min| difference < min) || self.max.is_some_and(|max| difference > max) {
                let min = format_number(self.min.unwrap_or(0.0));
                let max = format_number(self.max.unwrap_or(self.span));

                return Err(field.reject(self.message.replace(":min", &min).replace(":max", &max)));
            }
        }

        Ok(())
    }
}

impl Field for Slider {
    field_common!();

    fn default_state(&self, scope: &Scope) -> Value {
        match &self.base.default {
            Some(value) => value.clone(),
            None if self.is_multiple(scope) => json!([number(self.min), number(self.max)]),
            None => Value::Null,
        }
    }

    fn hydrate(&self, record: &Record) -> Value {
        let value = record.get(self.base.path()).cloned().unwrap_or(Value::Null);
        let value = match stored_list(&value) {
            Some(items) => Value::Array(items),
            None => value,
        };

        self.base.format(value)
    }

    fn dehydrate(&self, value: Value, scope: &Scope) -> Option<Value> {
        let value = if self.is_multiple(scope) {
            let mut values: Vec<f64> = stored_list(&value).unwrap_or_default().iter().map(|item| self.cast(item)).collect();
            values.sort_by(f64::total_cmp);
            Value::Array(values.into_iter().map(number).collect())
        } else {
            match value {
                Value::Null => Value::Null,
                Value::String(text) if text.is_empty() => Value::Null,
                other => number(self.cast(&other)),
            }
        };

        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        if !self.is_multiple(scope) {
            let types = self.value_rules();
            return self.base.rules_with(scope, |rules| {
                rules.names.extend(types.names);
                rules.rules.extend(types.rules);
            });
        }

        let count = match scope.get(self.base.path()) {
            Some(Value::Array(items)) => items.len(),
            _ => 0,
        };

        self.base.rules_with(scope, |rules| {
            rules.add("array", Rule::custom(IsArray));
            rules.add("min:1", Rule::custom(Count { count: 1, min: true }));
            rules.push(Rule::custom(Differences { min: self.min_difference, max: self.max_difference, span: self.max - self.min, message: scope.t("forms.slider.difference") }));

            for index in 0..count {
                let mut item = self.value_rules();
                item.required = true;
                rules.nest(index.to_string(), item);
            }
        })
    }
}
