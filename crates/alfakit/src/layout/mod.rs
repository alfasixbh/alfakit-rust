//! Layout and prime components: they arrange other components or show content, and hold no
//! state. Ported from the PHP package's `Schemas\Components`; every component sends the same
//! JSON (`tests/fixtures/forms`).
//!
//! Keys are generated from the component's place in the tree like PHP's (`section-0`,
//! `tabs-0.tab-1`, `section-0::footer.0`), so a component's key stays the same across
//! requests and the renderer keeps collapsed sections and active tabs.

mod base;
mod prime;
mod slots;
mod tabs;
mod wizard;

pub use base::{LayoutBase, Spec};
pub use prime::{Actions, Callout, EmbeddedRelationManagers, EmbeddedSchema, EmbeddedTable, EmptyState, Flex, Html, Icon, Image, Placeholder, Split, Text, UnorderedList, View};
pub use slots::{Slot, SlotItem};
pub use tabs::{Tab, Tabs};
pub use wizard::{Step, Wizard};

pub(crate) use base::{flag, is_empty};

use serde_json::{Value, json};

use crate::actions::Action;
use crate::component::{Component, Container};
use crate::html::Content;
use crate::scope::Scope;
use crate::{container_methods, layout_methods, state_path_methods};

/// Implements [`Component`] for a layout type with a `base: LayoutBase` and a
/// `render(&self, &Scope, &Container) -> Value` method.
macro_rules! layout_component {
    ($type:ty) => {
        impl $crate::Component for $type {
            fn schema(&self, scope: &$crate::Scope) -> serde_json::Value {
                self.render(scope, &$crate::component::Container::root())
            }

            fn schema_in(&self, scope: &$crate::Scope, container: &$crate::component::Container) -> serde_json::Value {
                self.render(scope, container)
            }

            fn children(&self) -> Vec<&dyn $crate::Component> {
                self.base.components.iter().map(AsRef::as_ref).collect()
            }

            fn child_state_path(&self) -> Option<&str> {
                self.base.state_path.as_deref()
            }

            fn is_visible(&self, scope: &$crate::Scope) -> bool {
                self.base.is_visible(scope)
            }
        }
    };
}

pub(crate) use layout_component;

/// `Alignment`: `start`, `center`, `end`, `between`, `justify` (`left`/`right` map to
/// `start`/`end`).
pub(crate) fn alignment(value: &str) -> String {
    match value {
        "left" => "start".into(),
        "right" => "end".into(),
        other => other.into(),
    }
}

// ---------------------------------------------------------------- Group

/// Components grouped without chrome; with `state_path()` or `relationship()` their state
/// nests under a path.
pub struct Group {
    pub(crate) base: LayoutBase,
}

layout_methods!(Group);
container_methods!(Group);
state_path_methods!(Group);
layout_component!(Group);

impl Group {
    /// A new component (PHP's `make()`).
    pub fn make(components: Vec<Box<dyn Component>>) -> Self {
        Self { base: LayoutBase { components, ..LayoutBase::hidden_label() } }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&Spec { kind: "Group", kebab: "group", default_columns: json!({ "default": 1 }) }, scope, container, Vec::new())
    }
}

// ---------------------------------------------------------------- Grid

/// Components in a grid: `Grid::make(3)`, `Grid::make(json!({"default": 1, "xl": 4}))`.
pub struct Grid {
    pub(crate) base: LayoutBase,
}

layout_methods!(Grid);
container_methods!(Grid);
layout_component!(Grid);

impl Grid {
    /// Columns from `lg` up (a number) or per breakpoint; `Value::Null` for the default
    /// (`{"default": 1, "lg": 2}`).
    pub fn make(columns: impl Into<Value>) -> Self {
        let columns = columns.into();

        Self { base: LayoutBase { columns: (!columns.is_null()).then_some(columns), ..LayoutBase::hidden_label() } }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&Spec { kind: "Grid", kebab: "grid", default_columns: json!({ "default": 1, "lg": 2 }) }, scope, container, Vec::new())
    }
}

// ---------------------------------------------------------------- Fieldset

/// A labelled border around components.
pub struct Fieldset {
    pub(crate) base: LayoutBase,
    contained: bool,
}

layout_methods!(Fieldset);
container_methods!(Fieldset);
state_path_methods!(Fieldset);
layout_component!(Fieldset);

impl Fieldset {
    /// A new component (PHP's `make()`).
    pub fn make(label: impl Into<String>) -> Self {
        Self {
            base: LayoutBase { label: Some(label.into()), columns: Some(json!({ "default": 1, "lg": 2 })), column_span: Some(json!("full")), ..LayoutBase::default() },
            contained: true,
        }
    }

    /// `contained(false)`: no border.
    #[must_use]
    pub fn contained(mut self, contained: bool) -> Self {
        self.contained = contained;
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let props = vec![("contained", if self.contained { Value::Null } else { json!(false) })];

        self.base.render(&Spec { kind: "Fieldset", kebab: "fieldset", default_columns: json!({ "default": 1 }) }, scope, container, props)
    }
}

// ---------------------------------------------------------------- FusedGroup

/// Fields drawn as one control (a country code and a number).
pub struct FusedGroup {
    pub(crate) base: LayoutBase,
}

layout_methods!(FusedGroup);
container_methods!(FusedGroup);
layout_component!(FusedGroup);

impl FusedGroup {
    /// A new component (PHP's `make()`).
    pub fn make(components: Vec<Box<dyn Component>>) -> Self {
        Self { base: LayoutBase { components, ..LayoutBase::default() } }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&Spec { kind: "FusedGroup", kebab: "fused-group", default_columns: json!({ "default": 1 }) }, scope, container, Vec::new())
    }
}

// ---------------------------------------------------------------- Section

/// A titled card around components, optionally collapsible, aside, with an icon, header and
/// footer actions and content after the header or in the footer.
pub struct Section {
    pub(crate) base: LayoutBase,
    description: Option<Content>,
    icon: Option<String>,
    collapsible: bool,
    collapsed: bool,
    persist_collapsed: bool,
    compact: bool,
    aside: bool,
    secondary: bool,
    heading_level: Option<u8>,
    header_actions: Vec<Action>,
    footer_actions: Vec<Action>,
    footer_actions_alignment: Option<String>,
    after_header: Slot,
    footer: Slot,
}

layout_methods!(Section);
container_methods!(Section);
state_path_methods!(Section);
layout_component!(Section);

impl Section {
    /// A section with a heading (`Section::make("Details")`; an
    /// [`HtmlString`](crate::html::HtmlString) is sent as markup).
    pub fn make(heading: impl Into<Content>) -> Self {
        let mut section = Self::untitled();
        section.base.label = Some(heading.into().raw());
        section
    }

    /// A section without a heading.
    pub fn untitled() -> Self {
        Self {
            base: LayoutBase { columns: Some(json!({ "default": 1, "lg": 2 })), column_span: Some(json!("full")), ..LayoutBase::default() },
            description: None,
            icon: None,
            collapsible: false,
            collapsed: false,
            persist_collapsed: false,
            compact: false,
            aside: false,
            secondary: false,
            heading_level: None,
            header_actions: Vec::new(),
            footer_actions: Vec::new(),
            footer_actions_alignment: None,
            after_header: Slot::default(),
            footer: Slot::default(),
        }
    }

    /// PHP's `heading()`.
    #[must_use]
    pub fn heading(mut self, heading: impl Into<Content>) -> Self {
        self.base.label = Some(heading.into().raw());
        self.base.label_hidden = false;
        self
    }

    /// PHP's `description()`.
    #[must_use]
    pub fn description(mut self, description: impl Into<Content>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A Lucide icon name (Heroicon names and aliases are resolved).
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// PHP's `collapsible()`.
    #[must_use]
    pub fn collapsible(mut self) -> Self {
        self.collapsible = true;
        self
    }

    /// Collapsed at first (and collapsible).
    #[must_use]
    pub fn collapsed(mut self) -> Self {
        self.collapsed = true;
        self.collapsible = true;
        self
    }

    /// The renderer remembers whether the section is collapsed (and it is collapsible).
    #[must_use]
    pub fn persist_collapsed(mut self) -> Self {
        self.persist_collapsed = true;
        self.collapsible = true;
        self
    }

    /// PHP's `compact()`.
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// The heading and description beside the content rather than above it.
    #[must_use]
    pub fn aside(mut self) -> Self {
        self.aside = true;
        self
    }

    /// PHP's `secondary()`.
    #[must_use]
    pub fn secondary(mut self) -> Self {
        self.secondary = true;
        self
    }

    /// The heading's level (1–6); by default 2, one deeper per enclosing section.
    #[must_use]
    pub fn heading_level(mut self, level: u8) -> Self {
        self.heading_level = Some(level.clamp(1, 6));
        self
    }

    /// PHP's `headerActions()`.
    #[must_use]
    pub fn header_actions(mut self, actions: Vec<Action>) -> Self {
        self.header_actions = actions;
        self
    }

    /// PHP's `footerActions()`.
    #[must_use]
    pub fn footer_actions(mut self, actions: Vec<Action>) -> Self {
        self.footer_actions = actions;
        self
    }

    /// `start`, `center`, `end`, `between`.
    #[must_use]
    pub fn footer_actions_alignment(mut self, alignment: impl Into<String>) -> Self {
        self.footer_actions_alignment = Some(alignment.into());
        self
    }

    /// Content right of the heading: text, markup, components, actions.
    #[must_use]
    pub fn after_header(mut self, content: impl Into<Slot>) -> Self {
        self.after_header = content.into();
        self
    }

    /// PHP's `footer()`.
    #[must_use]
    pub fn footer(mut self, content: impl Into<Slot>) -> Self {
        self.footer = content.into();
        self
    }

    /// Every action of the section (header, footer, slots), to run them.
    pub fn actions(&self) -> Vec<&Action> {
        self.header_actions.iter().chain(&self.footer_actions).chain(self.after_header.action_list()).chain(self.footer.action_list()).collect()
    }

    fn level(&self, container: &Container) -> u8 {
        self.heading_level.unwrap_or(if container.section_level == 0 { 2 } else { container.section_level }).min(6)
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let spec = Spec { kind: "Section", kebab: "section", default_columns: json!({ "default": 1 }) };
        let key = self.base.key(spec.kebab, container);
        let heading = self.base.label.clone().filter(|_| !self.base.label_hidden);
        let level = self.level(container);
        let inner = Container { section_level: (level + 1).min(6), ..container.clone() };
        let slot_container = self.base.child_container(&key, scope, container);
        let persist = (self.collapsible && self.persist_collapsed).then(|| {
            let suffix = match (&self.base.id, &heading) {
                (Some(id), _) => id.clone(),
                (None, Some(heading)) if !heading.is_empty() => crate::support::slug(heading),
                _ => key.clone(),
            };

            format!("alfakit.section.{suffix}")
        });

        let props = vec![
            ("heading", json!(heading)),
            ("headingLevel", if heading.is_some() { json!(level) } else { Value::Null }),
            ("description", json!(self.description.as_ref().map(Content::raw))),
            ("icon", json!(self.icon.as_deref().map(crate::icons::resolve))),
            ("collapsible", flag(self.collapsible)),
            ("collapsed", flag(self.collapsed)),
            ("persistCollapsed", json!(persist)),
            ("afterHeader", slots::slot_value(&self.after_header, "afterHeader", &key, scope, &slot_container)),
            ("compact", flag(self.compact)),
            ("aside", flag(self.aside)),
            ("secondary", flag(self.secondary)),
            ("headerActions", slots::actions_schema(&self.header_actions, scope)),
            ("footerActions", slots::actions_schema(&self.footer_actions, scope)),
            ("footerActionsAlignment", json!(self.footer_actions_alignment.as_deref().map(alignment))),
            ("footer", slots::slot_value(&self.footer, "footer", &key, scope, &slot_container)),
        ];

        self.base.render_with_key(&spec, &key, scope, &inner, props)
    }
}
