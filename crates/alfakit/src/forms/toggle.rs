//! `Checkbox` and `Toggle`: a boolean, saved as `true` / `false`.

use std::sync::Arc;

use laravel::validation::Rule;
use serde_json::{Value, json};

use super::base::FieldBase;
use super::rules::Boolean;
use super::state::{StateUpdate, get_path, set_path_in_lists};
use crate::component::Field;
use crate::record::Record;
use crate::scope::Scope;
use crate::validation::FieldRules;
use crate::{field_common, field_component, field_methods};

/// A stored boolean (`1`, `"1"`, `true`, `"true"`) as `true` / `false`.
pub fn to_bool(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().unwrap_or_default() != 0.0,
        Some(Value::String(text)) => !matches!(text.as_str(), "" | "0" | "false"),
        _ => false,
    }
}

/// `fixIndistinctState()`: when the field is turned on in one repeater item, turns it off in
/// the item's siblings (`items.2.is_main` → `items.*.is_main = false`).
pub(crate) fn fix_indistinct_state(update: &mut StateUpdate<'_>) {
    if !to_bool(Some(&update.value())) {
        return;
    }

    let parts: Vec<&str> = update.path.split('.').collect();
    let Some(index_position) = parts.iter().rposition(|part| part.parse::<usize>().is_ok()) else { return };
    let list_path = parts[..index_position].join(".");
    let relative = parts[index_position + 1..].join(".");
    let own: usize = parts[index_position].parse().unwrap_or_default();
    let count = match get_path(update.state, &list_path) {
        Some(Value::Array(items)) => items.len(),
        _ => return,
    };

    for index in (0..count).filter(|index| *index != own) {
        set_path_in_lists(update.state, &format!("{list_path}.{index}.{relative}"), json!(false));
    }
}

fn boolean_rules(base: &FieldBase, scope: &Scope, accepted: bool, declined: bool) -> FieldRules {
    base.rules_with(scope, |rules| {
        rules.add("boolean", Rule::custom(Boolean));

        if accepted {
            rules.add("accepted", Rule::accepted());
        }

        if declined {
            rules.add("declined", Rule::declined());
        }
    })
}

// ---------------------------------------------------------------- Checkbox

/// A checkbox.
#[derive(Clone)]
pub struct Checkbox {
    pub(crate) base: FieldBase,
    inline: bool,
    accepted: bool,
    declined: bool,
}

field_methods!(Checkbox);
field_component!(Checkbox);

impl Checkbox {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::choice(name), inline: true, accepted: false, declined: false }
    }

    /// The label beside the box (default) or above it.
    #[must_use]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Must be checked (`accepted`).
    #[must_use]
    pub fn accepted(mut self) -> Self {
        self.accepted = true;
        self
    }

    /// Must be unchecked (`declined`).
    #[must_use]
    pub fn declined(mut self) -> Self {
        self.declined = true;
        self
    }

    /// In a repeater: checking it in one item unchecks it in the others.
    #[must_use]
    pub fn fix_indistinct_state(mut self) -> Self {
        self.base.live = true;
        self.base.after_state_updated.push(Arc::new(fix_indistinct_state));
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        self.base.to_schema("Checkbox", scope, crate::props![("inline", self.inline)])
    }
}

impl Field for Checkbox {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(json!(false))
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(json!(to_bool(record.get(self.base.path()))))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(json!(to_bool(Some(&value))))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        boolean_rules(&self.base, scope, self.accepted, self.declined)
    }
}

// ---------------------------------------------------------------- Toggle

/// An on/off switch.
#[derive(Clone)]
pub struct Toggle {
    pub(crate) base: FieldBase,
    inline: bool,
    on_icon: Option<String>,
    off_icon: Option<String>,
    on_color: Option<String>,
    off_color: Option<String>,
    accepted: bool,
    declined: bool,
}

field_methods!(Toggle);
field_component!(Toggle);

impl Toggle {
    /// A new field for the state path `name` (its label is made from the name).
    pub fn make(name: impl Into<String>) -> Self {
        Self { base: FieldBase::choice(name), inline: true, on_icon: None, off_icon: None, on_color: None, off_color: None, accepted: false, declined: false }
    }

    /// The label beside the switch (default) or above it.
    #[must_use]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Sets `on_icon` (on icon).
    #[must_use]
    pub fn on_icon(mut self, icon: impl Into<String>) -> Self {
        self.on_icon = Some(icon.into());
        self
    }

    /// Sets `off_icon` (off icon).
    #[must_use]
    pub fn off_icon(mut self, icon: impl Into<String>) -> Self {
        self.off_icon = Some(icon.into());
        self
    }

    /// Sets `on_color` (on color).
    #[must_use]
    pub fn on_color(mut self, color: impl Into<String>) -> Self {
        self.on_color = Some(color.into());
        self
    }

    /// Sets `off_color` (off color).
    #[must_use]
    pub fn off_color(mut self, color: impl Into<String>) -> Self {
        self.off_color = Some(color.into());
        self
    }

    /// Must be on (`accepted`).
    #[must_use]
    pub fn accepted(mut self) -> Self {
        self.accepted = true;
        self
    }

    /// Must be off (`declined`).
    #[must_use]
    pub fn declined(mut self) -> Self {
        self.declined = true;
        self
    }

    /// In a repeater: turning it on in one item turns it off in the others.
    #[must_use]
    pub fn fix_indistinct_state(mut self) -> Self {
        self.base.live = true;
        self.base.after_state_updated.push(Arc::new(fix_indistinct_state));
        self
    }

    fn to_schema(&self, scope: &Scope) -> Value {
        let props = crate::props![
            ("inline", self.inline),
            ("onIcon", self.on_icon.as_deref().map(crate::icons::resolve)),
            ("offIcon", self.off_icon.as_deref().map(crate::icons::resolve)),
            ("onColor", &self.on_color),
            ("offColor", &self.off_color),
        ];

        self.base.to_schema("Toggle", scope, props)
    }
}

impl Field for Toggle {
    field_common!();

    fn default_state(&self, _scope: &Scope) -> Value {
        self.base.default_or(json!(false))
    }

    fn hydrate(&self, record: &Record) -> Value {
        self.base.format(json!(to_bool(record.get(self.base.path()))))
    }

    fn dehydrate(&self, value: Value, _scope: &Scope) -> Option<Value> {
        self.base.finish(json!(to_bool(Some(&value))))
    }

    fn rules(&self, scope: &Scope) -> FieldRules {
        boolean_rules(&self.base, scope, self.accepted, self.declined)
    }
}
