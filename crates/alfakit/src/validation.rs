//! Field rules, checked with Laravel's runtime rules (`laravel::validation::Rules`), so messages
//! match Laravel's.
//!
//! Each rule a field adds may carry its Laravel name (`"string"`, `"max:120"`, `"in:a,b"`): the
//! PHP package's validation rules, which tests compare against the golden fixtures.

use laravel::validation::{Rule, Rules};
use serde_json::{Map, Value};

/// The rules of one field and the label messages name it by.
#[derive(Default)]
pub struct FieldRules {
    pub rules: Vec<Rule>,
    pub label: Option<String>,
    pub nullable: bool,
    /// `required`: the field must be filled (shown first in [`FieldRules::laravel`]).
    pub required: bool,
    /// The Laravel names of the rules added with [`FieldRules::add`], in order.
    pub names: Vec<String>,
    /// Rules of paths under the field (`title.en`, `items.0.name`), by path relative to it.
    pub nested: Vec<(String, FieldRules)>,
    /// Neither `required` nor `nullable` (a builder item's own `array` rule).
    pub omit_presence: bool,
}

impl FieldRules {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a rule without a Laravel name.
    pub fn push(&mut self, rule: Rule) -> &mut Self {
        self.rules.push(rule);
        self
    }

    /// Adds a rule with its Laravel name (`"max:120"`). Names are not repeated.
    pub fn add(&mut self, name: impl Into<String>, rule: Rule) -> &mut Self {
        let name = name.into();

        if !self.names.contains(&name) {
            self.names.push(name);
            self.rules.push(rule);
        }

        self
    }

    /// Adds a Laravel name only (the rule is checked elsewhere, e.g. by a parent's rules).
    pub fn note(&mut self, name: impl Into<String>) -> &mut Self {
        let name = name.into();

        if !self.names.contains(&name) {
            self.names.push(name);
        }

        self
    }

    /// Adds the rules of a path under the field.
    pub fn nest(&mut self, path: impl Into<String>, rules: FieldRules) -> &mut Self {
        self.nested.push((path.into(), rules));
        self
    }

    /// The rules in Laravel's notation, keyed by path: `{"title": ["required", "string"]}`, the
    /// PHP package's `getValidationRules()`.
    pub fn laravel(&self, path: &str) -> Vec<(String, Vec<String>)> {
        let mut first = if self.omit_presence && !self.required {
            Vec::new()
        } else {
            vec![if self.required { "required".to_owned() } else { "nullable".to_owned() }]
        };
        first.extend(self.names.iter().cloned());

        let mut all = vec![(path.to_owned(), first)];

        for (suffix, nested) in &self.nested {
            all.extend(nested.laravel(&format!("{path}.{suffix}")));
        }

        all
    }

    fn flatten(self, path: String, into: &mut Vec<(String, FieldRules)>) {
        let FieldRules { rules, label, nullable, required, names, nested, omit_presence } = self;

        into.push((path.clone(), FieldRules { rules, label, nullable, required, names, nested: Vec::new(), omit_presence }));

        for (suffix, rules) in nested {
            rules.flatten(format!("{path}.{suffix}"), into);
        }
    }
}

/// Validates the state paths of `data` against each field's rules. The errors are keyed by
/// state path, as the form shows them, with the first message of each field.
pub async fn validate(data: &Map<String, Value>, fields: Vec<(String, FieldRules)>) -> laravel::Result<Result<(), Map<String, Value>>> {
    let mut flat = Vec::new();

    for (path, field) in fields {
        field.flatten(path, &mut flat);
    }

    let mut rules = Rules::new();

    for (path, field) in flat {
        let mut list = field.rules;

        if field.required {
            list.insert(0, Rule::required());
        }

        if list.is_empty() {
            continue;
        }

        rules = rules.field(path.clone(), list);

        if let Some(label) = field.label {
            rules = rules.label(path.clone(), label.to_lowercase());
        }

        if field.nullable && !field.required {
            rules = rules.nullable(path);
        }
    }

    match rules.validate(data).await {
        Ok(()) => Ok(Ok(())),
        Err(laravel::validation::ValidationError::Invalid(invalid)) => {
            let mut errors = Map::new();

            for (path, messages) in invalid.errors() {
                if let Some(first) = messages.first() {
                    errors.insert(path.clone(), Value::String(first.clone()));
                }
            }

            Ok(Err(errors))
        }
        Err(other) => Err(other.into()),
    }
}
