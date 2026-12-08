//! `Hidden`: a value kept in the form state without an input.

use serde_json::{Map, Value};

use super::base::FieldBase;
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods};

/// A value the form carries without showing it.
#[derive(Clone)]
pub struct Hidden {
    pub(crate) base: FieldBase,
}

field_methods!(Hidden);
field_component!(Hidden);

impl Hidden {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        let mut base = FieldBase::choice(name);
        base.hidden_label = true;

        Self { base }
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        self.base.to_schema("Hidden", scope, Map::new())
    }
}

impl Field for Hidden {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(Value::Null)
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(record.get(self.base.path()).cloned().unwrap_or(Value::Null))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(value)
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        self.base.rules(scope)
    }
}
