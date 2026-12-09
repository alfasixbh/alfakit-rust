//! Column summaries below a table: `Sum`, `Average`, `Count` and `Range`, over the page and
//! the whole (filtered) table, and per group. The data source computes them
//! ([`DataSource::aggregate`](crate::DataSource::aggregate)).

use serde_json::{Value, json};

use super::format;
use crate::source::Aggregate;

/// Translation keys of the summaries' UI strings.
pub mod strings {
    pub const SUM: &str = "tables.summaries.sum";
    pub const AVERAGE: &str = "tables.summaries.average";
    pub const COUNT: &str = "tables.summaries.count";
    pub const RANGE: &str = "tables.summaries.range";
    pub const PAGE: &str = "tables.summaries.page";
    /// `All :label`.
    pub const ALL: &str = "tables.summaries.all";
}

/// What a summarizer computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryKind {
    Sum,
    Average,
    Count,
    Range,
}

/// A summary of a column.
#[derive(Clone, Debug)]
pub struct Summarizer {
    pub kind: SummaryKind,
    pub label: Option<String>,
    /// Another column than the column's own.
    pub attribute: Option<String>,
}

impl Summarizer {
    fn new(kind: SummaryKind) -> Self {
        Self { kind, label: None, attribute: None }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Summarises another column than the column's own.
    #[must_use]
    pub fn attribute(mut self, attribute: impl Into<String>) -> Self {
        self.attribute = Some(attribute.into());
        self
    }

    pub fn label_text(&self, scope: &crate::Scope) -> String {
        self.label.clone().unwrap_or_else(|| {
            let key = match self.kind {
                SummaryKind::Sum => strings::SUM,
                SummaryKind::Average => strings::AVERAGE,
                SummaryKind::Count => strings::COUNT,
                SummaryKind::Range => strings::RANGE,
            };

            scope.t(key)
        })
    }

    /// The aggregates the data source computes for it.
    pub fn aggregates(&self) -> Vec<Aggregate> {
        match self.kind {
            SummaryKind::Sum => vec![Aggregate::Sum],
            SummaryKind::Average => vec![Aggregate::Average],
            SummaryKind::Count => vec![Aggregate::Count],
            SummaryKind::Range => vec![Aggregate::Min, Aggregate::Max],
        }
    }

    /// The summary entry (`{label, value}`) from the computed aggregates (in the order of
    /// [`aggregates`](Self::aggregates)).
    pub fn entry(&self, values: &[Value], scope: &crate::Scope) -> Value {
        let value = match self.kind {
            SummaryKind::Range => {
                let from = values.first().and_then(format_summary);
                let to = values.get(1).and_then(format_summary);

                match (from, to) {
                    (Some(from), Some(to)) if from != to => Some(format!("{from} – {to}")),
                    (from, to) => from.or(to),
                }
            }
            // An empty table sums to 0, as SQL's `sum` over no rows is read by PHP.
            SummaryKind::Sum => Some(values.first().and_then(format_summary).unwrap_or_else(|| "0".into())),
            _ => values.first().and_then(format_summary),
        };

        json!({ "label": self.label_text(scope), "value": value })
    }
}

/// A summary value: numbers with at most 2 decimals, in the locale.
fn format_summary(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) if text.is_empty() => None,
        Value::Number(number) => number.as_f64().map(|number| format::format_number(number, None, Some(2), "en")),
        Value::String(text) => match text.trim().parse::<f64>() {
            Ok(number) => Some(format::format_number(number, None, Some(2), "en")),
            Err(_) => Some(text.clone()),
        },
        other => Some(super::support::value_text(other)),
    }
}

macro_rules! summarizer_types {
    ($($(#[$doc:meta])* $name:ident => $kind:ident),* $(,)?) => {
        $(
            $(#[$doc])*
            pub struct $name;

            impl $name {
                pub fn make() -> Summarizer {
                    Summarizer::new(SummaryKind::$kind)
                }
            }
        )*
    };
}

summarizer_types! {
    /// `Sum::make()`: the total of the column.
    Sum => Sum,
    /// `Average::make()`.
    Average => Average,
    /// `Count::make()`: the number of records.
    Count => Count,
    /// `Range::make()`: the smallest and largest value (`1 – 5`).
    Range => Range,
}
