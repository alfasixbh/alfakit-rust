//! Field rules, checked with Laravel's runtime rules (`laravel::validation::Rules`), so messages
//! match Laravel's.

use laravel::validation::{Rule, Rules};
use serde_json::{Map, Value};

/// The rules of one field and the label messages name it by.
#[derive(Default)]
pub struct FieldRules {
    pub rules: Vec<Rule>,
    pub label: Option<String>,
    pub nullable: bool,
}

impl FieldRules {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, rule: Rule) -> &mut Self {
        self.rules.push(rule);
        self
    }
}

/// Validates the state paths of `data` against each field's rules. The errors are keyed by
/// state path, as the form shows them, with the first message of each field.
pub async fn validate(data: &Map<String, Value>, fields: Vec<(String, FieldRules)>) -> laravel::Result<Result<(), Map<String, Value>>> {
    let mut rules = Rules::new();

    for (path, field) in fields {
        if field.rules.is_empty() {
            continue;
        }

        rules = rules.field(path.clone(), field.rules);

        if let Some(label) = field.label {
            rules = rules.label(path.clone(), label.to_lowercase());
        }

        if field.nullable {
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
