//! [`ActionGroup`]: actions behind one dropdown button (or inline, or as a button group), and
//! [`ActionItem`], an action or a group in a list of actions.

use serde_json::{Map, Value, json};

use super::action::{Action, PATH_SEPARATOR};
use super::context::ActionContext;
use super::text::resolve_icon;
use crate::component::put;

/// Actions behind one button: a dropdown by default.
#[derive(Clone)]
pub struct ActionGroup {
    pub(crate) actions: Vec<ActionItem>,
    label: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    variant: Option<String>,
    size: Option<String>,
    tooltip: Option<String>,
    hidden: bool,
    dropdown_placement: Option<String>,
    dropdown: bool,
    button_group: bool,
    dropdown_width: Option<String>,
    dropdown_offset: Option<i64>,
    max_height: Option<String>,
}

impl ActionGroup {
    /// A dropdown with the actions (an icon button with a vertical ellipsis).
    pub fn make(actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> Self {
        Self {
            actions: actions.into_iter().map(Into::into).collect(),
            label: None,
            icon: Some("alfakit::actions.group".into()),
            color: None,
            variant: Some("icon-button".into()),
            size: None,
            tooltip: None,
            hidden: false,
            dropdown_placement: None,
            dropdown: true,
            button_group: false,
            dropdown_width: None,
            dropdown_offset: None,
            max_height: None,
        }
    }

    #[must_use]
    /// The label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    /// An icon (a Lucide name or an alias).
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    #[must_use]
    /// The colour.
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// `button`, `link`, `outline`, `icon-button`…
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    #[must_use]
    /// Shown as a button.
    pub fn button(self) -> Self {
        self.variant("button")
    }

    #[must_use]
    /// Shown as its icon only.
    pub fn icon_button(self) -> Self {
        self.variant("icon-button")
    }

    #[must_use]
    /// `xs`, `sm`, `md`, `lg`, `xl`.
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    #[must_use]
    /// The tooltip, a text or per record.
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    #[must_use]
    /// Hides the group and its actions.
    pub fn hidden(mut self, condition: bool) -> Self {
        self.hidden = condition;
        self
    }

    /// `bottom-end`, `top-start`…
    #[must_use]
    pub fn dropdown_placement(mut self, placement: impl Into<String>) -> Self {
        self.dropdown_placement = Some(placement.into());
        self
    }

    /// `false` shows the actions inline instead of in a dropdown.
    #[must_use]
    pub fn dropdown(mut self, condition: bool) -> Self {
        self.dropdown = condition;
        self
    }

    /// The actions as a row of joined buttons.
    #[must_use]
    pub fn button_group(mut self) -> Self {
        self.button_group = true;
        self
    }

    /// `xs` … `7xl`, or a CSS width.
    #[must_use]
    pub fn dropdown_width(mut self, width: impl Into<String>) -> Self {
        self.dropdown_width = Some(width.into());
        self
    }

    #[must_use]
    /// The dropdown's distance from its button, in pixels.
    pub fn dropdown_offset(mut self, offset: i64) -> Self {
        self.dropdown_offset = Some(offset);
        self
    }

    /// A CSS length (`200px`, `20rem`); anything else is ignored.
    #[must_use]
    pub fn max_height(mut self, height: impl Into<String>) -> Self {
        let height = height.into();
        let number = height.trim_end_matches(|character: char| character.is_ascii_alphabetic() || character == '%');
        let unit = &height[number.len()..];
        let valid = !number.is_empty() && number.parse::<f64>().is_ok() && ["px", "rem", "em", "vh", "%"].contains(&unit);

        self.max_height = valid.then_some(height);
        self
    }

    /// Every action in the group is for this record.
    #[must_use]
    pub fn record(mut self, record: crate::record::Record) -> Self {
        self.actions = self
            .actions
            .into_iter()
            .map(|item| match item {
                ActionItem::Action(action) => ActionItem::Action(Box::new(action.record(record.clone()))),
                ActionItem::Group(group) => ActionItem::Group(group.record(record.clone())),
            })
            .collect();
        self
    }

    /// The actions in the group and its nested groups.
    pub fn flat_actions(&self) -> Vec<&Action> {
        self.actions.iter().flat_map(ActionItem::flat_actions).collect()
    }

    /// Hidden itself, or every action in it is.
    pub fn is_hidden(&self, context: &ActionContext) -> bool {
        self.hidden || !self.actions.iter().any(|item| item.is_visible(context))
    }

    /// The group in the schema contract.
    pub fn schema(&self, context: &ActionContext) -> Value {
        let mut object = Map::new();

        object.insert("type".into(), json!("ActionGroup"));
        put(&mut object, "label", self.label.as_deref().map(|label| context.scope.t(label)));
        put(&mut object, "icon", self.icon.as_deref().map(resolve_icon));
        put(&mut object, "color", self.color.clone());
        put(&mut object, "variant", self.variant.clone());
        put(&mut object, "size", self.size.clone());
        put(&mut object, "tooltip", self.tooltip.clone());
        put(&mut object, "dropdownPlacement", self.dropdown_placement.clone());

        if !self.dropdown {
            object.insert("dropdown".into(), json!(false));
        }

        put(&mut object, "buttonGroup", self.button_group);
        put(&mut object, "dropdownWidth", self.dropdown_width.clone());

        if let Some(offset) = self.dropdown_offset {
            object.insert("dropdownOffset".into(), json!(offset));
        }

        put(&mut object, "maxHeight", self.max_height.clone());
        object.insert("actions".into(), Value::Array(schemas(&self.actions, context)));

        Value::Object(object)
    }
}

/// Bulk actions behind one button (an outlined "Bulk actions" dropdown).
pub struct BulkActionGroup;

impl BulkActionGroup {
    #[allow(clippy::new_ret_no_self)]
    /// A bulk action group with the actions.
    pub fn make(actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> ActionGroup {
        ActionGroup::make(actions).label(super::lang::BULK_ACTIONS).variant("outline")
    }
}

/// An action or a group, in a list of actions.
#[derive(Clone)]
pub enum ActionItem {
    /// An action.
    Action(Box<Action>),
    /// A group of actions.
    Group(ActionGroup),
}

impl From<Action> for ActionItem {
    fn from(action: Action) -> Self {
        Self::Action(Box::new(action))
    }
}

impl From<ActionGroup> for ActionItem {
    fn from(group: ActionGroup) -> Self {
        Self::Group(group)
    }
}

impl ActionItem {
    /// The item with every action in it (nested groups included) marked as a bulk action.
    pub(crate) fn into_bulk(self) -> Self {
        match self {
            Self::Action(action) => Self::Action(Box::new(action.bulk())),
            Self::Group(mut group) => {
                group.actions = group.actions.into_iter().map(Self::into_bulk).collect();
                Self::Group(group)
            }
        }
    }

    /// The actions of the item: itself, or its group's (nested groups included).
    pub fn flat_actions(&self) -> Vec<&Action> {
        match self {
            Self::Action(action) => vec![action],
            Self::Group(group) => group.flat_actions(),
        }
    }

    /// The actions a request may name: those of hidden groups are left out.
    pub fn resolvable_actions(&self) -> Vec<&Action> {
        match self {
            Self::Action(action) => vec![action],
            Self::Group(group) if group.hidden => Vec::new(),
            Self::Group(group) => group.actions.iter().flat_map(ActionItem::resolvable_actions).collect(),
        }
    }

    /// Whether it is shown for a context.
    pub fn is_visible(&self, context: &ActionContext) -> bool {
        match self {
            Self::Action(action) => action.is_visible(&action.context_for(context)),
            Self::Group(group) => !group.is_hidden(context),
        }
    }

    /// The item in the schema contract, or `None` when hidden.
    pub fn schema(&self, context: &ActionContext) -> Option<Value> {
        if !self.is_visible(context) {
            return None;
        }

        Some(match self {
            Self::Action(action) => action.to_schema(context),
            Self::Group(group) => group.schema(context),
        })
    }

    /// The action, if the item is one.
    pub fn as_action(&self) -> Option<&Action> {
        match self {
            Self::Action(action) => Some(action),
            Self::Group(_) => None,
        }
    }
}

/// The visible items of a list in the schema contract.
pub fn schemas(items: &[ActionItem], context: &ActionContext) -> Vec<Value> {
    items.iter().filter_map(|item| item.schema(context)).collect()
}

/// Finds an action in a list by path: `name` (through groups), or `parent>child` for an
/// action inside another action's modal. Returns every action from the root to it (the
/// mounted actions), or `None`.
pub fn find(items: &[ActionItem], path: &str) -> Option<Vec<Action>> {
    let mut names = path.split(PATH_SEPARATOR);
    let root = names.next().filter(|name| !name.is_empty())?;
    let mut chain = vec![items.iter().flat_map(ActionItem::resolvable_actions).find(|action| action.name == root)?.clone()];

    for name in names {
        let next = chain.last()?.modal_action(name)?;
        chain.push(next);
    }

    Some(chain)
}
