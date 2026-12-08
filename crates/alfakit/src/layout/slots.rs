//! Mixed content: text, markup, components and actions in a component's slots (a section's
//! `afterHeader` and `footer`, a callout's `controls`, an entry's `aboveLabel` …). Strings
//! become [`Text`](super::Text) components, [`HtmlString`]s [`Html`](super::Html) ones.

use serde_json::{Value, json};

use crate::actions::Action;
use crate::component::{Component, Container};
use crate::html::HtmlString;
use crate::scope::Scope;

/// One item of a slot.
pub enum SlotItem {
    /// A component, keyed `{owner}::{slot}.{index}`.
    Component(Box<dyn Component>),
    /// An action.
    Action(Action),
}

/// The content of a slot: `"text"`, an [`HtmlString`], an [`Action`], or a list of items
/// (`Slot::from(vec![SlotItem::component(Text::make("Draft")), action.into()])`).
#[derive(Default)]
pub struct Slot(pub Vec<SlotItem>);

impl SlotItem {
    /// A component in a slot.
    pub fn component(component: impl Component) -> Self {
        Self::Component(Box::new(component))
    }
}

impl Slot {
    /// Components in a slot: `Slot::components(schema![Text::make("Draft").badge()])`.
    pub fn components(components: Vec<Box<dyn Component>>) -> Self {
        Self(components.into_iter().map(SlotItem::Component).collect())
    }

    /// Actions in a slot.
    pub fn actions(actions: Vec<Action>) -> Self {
        Self(actions.into_iter().map(SlotItem::Action).collect())
    }

    /// PHP's `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The actions in the slot.
    pub fn action_list(&self) -> impl Iterator<Item = &Action> {
        self.0.iter().filter_map(|item| match item {
            SlotItem::Action(action) => Some(action),
            SlotItem::Component(_) => None,
        })
    }

    /// `serializeMixedContent()`: visible components keyed `{owner}::{name}.{index}`, visible
    /// actions; `disabled` marks the actions of a disabled owner.
    pub fn serialize(&self, name: &str, owner_key: &str, scope: &Scope, container: &Container, disabled: bool) -> Vec<Value> {
        let mut items = Vec::new();

        for (index, item) in self.0.iter().enumerate() {
            match item {
                SlotItem::Component(component) => {
                    if component.is_visible(scope) {
                        let at = Container { generated: Some(format!("{owner_key}::{name}.{index}")), index: 0, ..container.clone() };
                        items.push(json!({ "component": component.schema_in(scope, &at) }));
                    }
                }
                SlotItem::Action(action) => {
                    if action.is_visible_for(scope.record.as_ref(), scope) {
                        let mut schema = action.schema_for(scope.record.as_ref(), scope);

                        if disabled {
                            schema["disabled"] = json!(true);
                        }

                        items.push(json!({ "action": schema }));
                    }
                }
            }
        }

        items
    }
}

impl From<&str> for Slot {
    fn from(text: &str) -> Self {
        Self(vec![SlotItem::component(super::Text::make(text))])
    }
}

impl From<String> for Slot {
    fn from(text: String) -> Self {
        Self(vec![SlotItem::component(super::Text::make(text))])
    }
}

impl From<HtmlString> for Slot {
    fn from(html: HtmlString) -> Self {
        Self(vec![SlotItem::component(super::Html::make(html))])
    }
}

impl From<Action> for Slot {
    fn from(action: Action) -> Self {
        Self(vec![SlotItem::Action(action)])
    }
}

impl From<Vec<SlotItem>> for Slot {
    fn from(items: Vec<SlotItem>) -> Self {
        Self(items)
    }
}

impl From<Vec<Box<dyn Component>>> for Slot {
    fn from(components: Vec<Box<dyn Component>>) -> Self {
        Self::components(components)
    }
}

impl From<&str> for SlotItem {
    fn from(text: &str) -> Self {
        Self::component(super::Text::make(text))
    }
}

impl From<HtmlString> for SlotItem {
    fn from(html: HtmlString) -> Self {
        Self::component(super::Html::make(html))
    }
}

impl From<Action> for SlotItem {
    fn from(action: Action) -> Self {
        Self::Action(action)
    }
}

/// Serialises a list of actions (`serializePreparedActions()`): the visible ones.
pub(crate) fn actions_schema(actions: &[Action], scope: &Scope) -> Value {
    let schemas: Vec<Value> =
        actions.iter().filter(|action| action.is_visible_for(scope.record.as_ref(), scope)).map(|action| action.schema_for(scope.record.as_ref(), scope)).collect();

    if schemas.is_empty() { Value::Null } else { Value::Array(schemas) }
}

/// A slot's items, or `null` when none are visible.
pub(crate) fn slot_value(slot: &Slot, name: &str, owner_key: &str, scope: &Scope, container: &Container) -> Value {
    let items = slot.serialize(name, owner_key, scope, container, false);

    if items.is_empty() { Value::Null } else { Value::Array(items) }
}
