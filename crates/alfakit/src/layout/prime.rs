//! Prime components (they show content: text, markup, icons, images, callouts, empty states,
//! lists, actions) and the flex row, the custom-view component and the page markers.

use serde_json::{Map, Value, json};

use super::base::{LayoutBase, Spec, flag};
use super::slots::{Slot, actions_schema, slot_value};
use super::{alignment, layout_component};
use crate::actions::Action;
use crate::component::{Component, Container};
use crate::html::{self, Content};
use crate::scope::Scope;
use crate::{container_methods, layout_methods};

fn spec(kind: &'static str, kebab: &'static str) -> Spec {
    Spec { kind, kebab, default_columns: json!({ "default": 1 }) }
}

/// A CSS length: a number is pixels.
fn css_length(value: &Value) -> Value {
    match value {
        Value::Number(number) => json!(format!("{number}px")),
        other => other.clone(),
    }
}

// ---------------------------------------------------------------- Text

/// A line of text, optionally a badge, coloured, with an icon, copyable.
pub struct Text {
    pub(crate) base: LayoutBase,
    content: String,
    color: Option<String>,
    icon: Option<String>,
    size: Option<String>,
    weight: Option<String>,
    badge: bool,
    font_family: Option<String>,
    tooltip: Option<String>,
    copyable: bool,
    copy_message: Option<String>,
    copy_message_duration: Option<u64>,
}

layout_methods!(Text);
layout_component!(Text);

impl Text {
    /// A new component (PHP's `make()`).
    pub fn make(content: impl Into<String>) -> Self {
        Self {
            base: LayoutBase::hidden_label(),
            content: content.into(),
            color: None,
            icon: None,
            size: None,
            weight: None,
            badge: false,
            font_family: None,
            tooltip: None,
            copyable: false,
            copy_message: None,
            copy_message_duration: None,
        }
    }

    /// PHP's `color()`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// `xs`, `sm`, `md`, `lg`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// `thin` … `black`.
    #[must_use]
    pub fn weight(mut self, weight: impl Into<String>) -> Self {
        self.weight = Some(weight.into());
        self
    }

    /// PHP's `badge()`.
    #[must_use]
    pub fn badge(mut self) -> Self {
        self.badge = true;
        self
    }

    /// `sans`, `serif`, `mono`.
    #[must_use]
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into().to_lowercase());
        self
    }

    /// PHP's `tooltip()`.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// A button copies the text; `message` and `duration` (ms) change the confirmation.
    #[must_use]
    pub fn copyable(mut self, message: Option<&str>, duration: Option<u64>) -> Self {
        self.copyable = true;
        self.copy_message = message.map(str::to_owned).or(self.copy_message);
        self.copy_message_duration = duration.or(self.copy_message_duration);
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let props = vec![
            ("fontFamily", json!(self.font_family)),
            ("tooltip", json!(self.tooltip)),
            ("copyable", flag(self.copyable)),
            ("copyMessage", if self.copyable { json!(self.copy_message) } else { Value::Null }),
            ("copyMessageDuration", if self.copyable { json!(self.copy_message_duration) } else { Value::Null }),
            ("content", json!(self.content)),
            ("color", json!(self.color)),
            ("icon", json!(self.icon.as_deref().map(crate::icons::resolve))),
            ("size", json!(self.size)),
            ("weight", json!(self.weight)),
            ("badge", flag(self.badge)),
        ];

        self.base.render(&spec("Text", "text"), scope, container, props)
    }
}

// ---------------------------------------------------------------- Html

/// Markup. Text given as a string is sanitised; an [`HtmlString`](crate::html::HtmlString) is
/// trusted unless [`sanitize`](Html::sanitize) says otherwise.
pub struct Html {
    pub(crate) base: LayoutBase,
    content: Content,
    sanitize: Option<bool>,
}

layout_methods!(Html);
layout_component!(Html);

impl Html {
    /// A new component (PHP's `make()`).
    pub fn make(content: impl Into<Content>) -> Self {
        Self { base: LayoutBase { column_span: Some(json!("full")), ..LayoutBase::hidden_label() }, content: content.into(), sanitize: None }
    }

    /// `sanitize(true)` cleans trusted markup too; `sanitize(false)` sends a string as is.
    #[must_use]
    pub fn sanitize(mut self, sanitize: bool) -> Self {
        self.sanitize = Some(sanitize);
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let markup = self.content.raw();
        let content = if self.sanitize.unwrap_or(!self.content.is_html()) { html::sanitize(&markup) } else { markup };

        self.base.render(&spec("Html", "html"), scope, container, vec![("content", json!(content))])
    }
}

// ---------------------------------------------------------------- Icon

/// An icon on its own.
pub struct Icon {
    pub(crate) base: LayoutBase,
    icon: String,
    color: Option<String>,
    size: Option<String>,
    tooltip: Option<String>,
}

layout_methods!(Icon);
layout_component!(Icon);

impl Icon {
    /// A new component (PHP's `make()`).
    pub fn make(icon: impl Into<String>) -> Self {
        Self { base: LayoutBase::hidden_label(), icon: icon.into(), color: None, size: None, tooltip: None }
    }

    /// PHP's `color()`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// `xs`, `sm`, `md`, `lg`, `xl`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// PHP's `tooltip()`.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let props = vec![
            ("icon", json!(crate::icons::resolve(&self.icon))),
            ("color", json!(self.color)),
            ("size", json!(self.size)),
            ("tooltip", json!(self.tooltip)),
        ];

        self.base.render(&spec("Icon", "icon"), scope, container, props)
    }
}

// ---------------------------------------------------------------- Image

/// An image by URL.
pub struct Image {
    pub(crate) base: LayoutBase,
    url: String,
    alt: String,
    width: Option<Value>,
    height: Option<Value>,
    alignment: Option<String>,
    circular: bool,
    tooltip: Option<String>,
}

layout_methods!(Image);
layout_component!(Image);

impl Image {
    /// A new component (PHP's `make()`).
    pub fn make(url: impl Into<String>, alt: impl Into<String>) -> Self {
        Self { base: LayoutBase::hidden_label(), url: url.into(), alt: alt.into(), width: None, height: None, alignment: None, circular: false, tooltip: None }
    }

    /// Pixels (a number) or a CSS length (`"10rem"`).
    #[must_use]
    pub fn image_width(mut self, width: impl Into<Value>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// PHP's `imageHeight()`.
    #[must_use]
    pub fn image_height(mut self, height: impl Into<Value>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// Width and height.
    #[must_use]
    pub fn image_size(self, size: impl Into<Value>) -> Self {
        let size = size.into();
        self.image_width(size.clone()).image_height(size)
    }

    /// `start`, `center`, `end`.
    #[must_use]
    pub fn alignment(mut self, alignment: impl Into<String>) -> Self {
        self.alignment = Some(alignment.into());
        self
    }

    /// PHP's `alignStart()`.
    #[must_use]
    pub fn align_start(self) -> Self {
        self.alignment("start")
    }

    /// PHP's `alignCenter()`.
    #[must_use]
    pub fn align_center(self) -> Self {
        self.alignment("center")
    }

    /// PHP's `alignEnd()`.
    #[must_use]
    pub fn align_end(self) -> Self {
        self.alignment("end")
    }

    /// PHP's `circular()`.
    #[must_use]
    pub fn circular(mut self) -> Self {
        self.circular = true;
        self
    }

    /// PHP's `tooltip()`.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let props = vec![
            ("url", json!(self.url)),
            ("alt", json!(self.alt)),
            ("imageWidth", self.width.as_ref().map_or(Value::Null, css_length)),
            ("imageHeight", self.height.as_ref().map_or(Value::Null, css_length)),
            ("alignment", json!(self.alignment)),
            ("circular", flag(self.circular)),
            ("tooltip", json!(self.tooltip)),
        ];

        self.base.render(&spec("Image", "image"), scope, container, props)
    }
}

// ---------------------------------------------------------------- Callout

/// A highlighted message: a status (`info`, `success`, `warning`, `danger`) sets the colour and
/// icon; actions, controls and a footer can follow.
pub struct Callout {
    pub(crate) base: LayoutBase,
    heading: Option<String>,
    description: Option<Content>,
    icon: Option<String>,
    color: Option<String>,
    status: Option<String>,
    icon_color: Option<String>,
    icon_size: Option<String>,
    actions: Vec<Action>,
    footer_actions_alignment: Option<String>,
    controls: Slot,
    control_actions: Vec<Action>,
    footer: Slot,
}

layout_methods!(Callout);
layout_component!(Callout);

impl Callout {
    /// A new component (PHP's `make()`).
    pub fn make(heading: impl Into<String>) -> Self {
        Self {
            base: LayoutBase { column_span: Some(json!("full")), ..LayoutBase::hidden_label() },
            heading: Some(heading.into()),
            description: None,
            icon: None,
            color: None,
            status: None,
            icon_color: None,
            icon_size: None,
            actions: Vec::new(),
            footer_actions_alignment: None,
            controls: Slot::default(),
            control_actions: Vec::new(),
            footer: Slot::default(),
        }
    }

    /// Text is escaped; an [`HtmlString`](crate::html::HtmlString) is sent as markup.
    #[must_use]
    pub fn description(mut self, description: impl Into<Content>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// PHP's `color()`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// The colour and (unless one is set) the icon of a status.
    #[must_use]
    pub fn status(mut self, status: impl Into<String>) -> Self {
        let status = status.into();

        self.color = Some(status.clone());

        if self.icon.is_none() {
            self.icon = Some(format!("alfakit::schemas.callout.{status}"));
        }

        self.status = Some(status);
        self
    }

    /// PHP's `info()`.
    #[must_use]
    pub fn info(self) -> Self {
        self.status("info")
    }

    /// PHP's `success()`.
    #[must_use]
    pub fn success(self) -> Self {
        self.status("success")
    }

    /// PHP's `warning()`.
    #[must_use]
    pub fn warning(self) -> Self {
        self.status("warning")
    }

    /// PHP's `danger()`.
    #[must_use]
    pub fn danger(self) -> Self {
        self.status("danger")
    }

    /// PHP's `iconColor()`.
    #[must_use]
    pub fn icon_color(mut self, color: impl Into<String>) -> Self {
        self.icon_color = Some(color.into());
        self
    }

    /// PHP's `iconSize()`.
    #[must_use]
    pub fn icon_size(mut self, size: impl Into<String>) -> Self {
        self.icon_size = Some(size.into());
        self
    }

    /// The actions under the text.
    #[must_use]
    pub fn actions(mut self, actions: Vec<Action>) -> Self {
        self.actions = actions;
        self
    }

    /// PHP's `footerActionsAlignment()`.
    #[must_use]
    pub fn footer_actions_alignment(mut self, alignment: impl Into<String>) -> Self {
        self.footer_actions_alignment = Some(alignment.into());
        self
    }

    /// Content at the top end (beside the heading).
    #[must_use]
    pub fn controls(mut self, controls: impl Into<Slot>) -> Self {
        self.controls = controls.into();
        self
    }

    /// Actions at the top end, after the controls (a dismiss button).
    #[must_use]
    pub fn control_actions(mut self, actions: Vec<Action>) -> Self {
        self.control_actions = actions;
        self
    }

    /// PHP's `footer()`.
    #[must_use]
    pub fn footer(mut self, content: impl Into<Slot>) -> Self {
        self.footer = content.into();
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let spec = spec("Callout", "callout");
        let key = self.base.key(spec.kebab, container);
        let inner = self.base.child_container(&key, scope, container);
        // Controls keep their order (components, then the control actions), indexed together.
        let mut serialized = Vec::new();
        let mut index = 0;

        for item in &self.controls.0 {
            let single = match item {
                super::SlotItem::Action(action) => Slot::from(action.clone()),
                super::SlotItem::Component(component) => {
                    if component.is_visible(scope) {
                        let at = Container { generated: Some(format!("{key}::controls.{index}")), ..inner.clone() };
                        serialized.push(json!({ "component": component.schema_in(scope, &at) }));
                    }

                    index += 1;
                    continue;
                }
            };

            serialized.extend(single.serialize("controls", &key, scope, &inner, false));
            index += 1;
        }

        for action in &self.control_actions {
            serialized.extend(Slot::from(action.clone()).serialize("controls", &key, scope, &inner, false));
        }

        let props = vec![
            ("heading", json!(self.heading)),
            ("description", json!(self.description.as_ref().map(Content::escaped))),
            ("icon", json!(self.icon.as_deref().map(crate::icons::resolve))),
            ("color", json!(self.color)),
            ("status", json!(self.status)),
            ("iconColor", json!(self.icon_color)),
            ("iconSize", json!(self.icon_size)),
            ("actions", actions_schema(&self.actions, scope)),
            ("footerActionsAlignment", json!(self.footer_actions_alignment.as_deref().map(alignment))),
            ("controls", if serialized.is_empty() { Value::Null } else { Value::Array(serialized) }),
            ("footer", slot_value(&self.footer, "footer", &key, scope, &inner)),
        ];

        self.base.render_with_key(&spec, &key, scope, container, props)
    }
}

// ---------------------------------------------------------------- EmptyState

/// A placeholder for something empty: icon, heading, description, actions.
pub struct EmptyState {
    pub(crate) base: LayoutBase,
    heading: Option<String>,
    description: Option<Content>,
    icon: String,
    color: Option<String>,
    contained: bool,
    actions: Vec<Action>,
    footer: Slot,
}

layout_methods!(EmptyState);
layout_component!(EmptyState);

impl EmptyState {
    /// A new component (PHP's `make()`).
    pub fn make(heading: impl Into<String>) -> Self {
        Self {
            base: LayoutBase { column_span: Some(json!("full")), ..LayoutBase::hidden_label() },
            heading: Some(heading.into()),
            description: None,
            icon: "alfakit::schemas.empty-state".into(),
            color: None,
            contained: true,
            actions: Vec::new(),
            footer: Slot::default(),
        }
    }

    /// Text is escaped; an [`HtmlString`](crate::html::HtmlString) is sent as markup.
    #[must_use]
    pub fn description(mut self, description: impl Into<Content>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }

    /// PHP's `color()`.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// `contained(false)`: no card around it.
    #[must_use]
    pub fn contained(mut self, contained: bool) -> Self {
        self.contained = contained;
        self
    }

    /// PHP's `actions()`.
    #[must_use]
    pub fn actions(mut self, actions: Vec<Action>) -> Self {
        self.actions = actions;
        self
    }

    /// PHP's `footer()`.
    #[must_use]
    pub fn footer(mut self, content: impl Into<Slot>) -> Self {
        self.footer = content.into();
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let spec = spec("EmptyState", "empty-state");
        let key = self.base.key(spec.kebab, container);
        let inner = self.base.child_container(&key, scope, container);
        let props = vec![
            ("heading", json!(self.heading)),
            ("description", json!(self.description.as_ref().map(Content::escaped))),
            ("icon", json!(crate::icons::resolve(&self.icon))),
            ("color", json!(self.color)),
            ("contained", json!(self.contained)),
            ("actions", actions_schema(&self.actions, scope)),
            ("footer", slot_value(&self.footer, "footer", &key, scope, &inner)),
        ];

        self.base.render_with_key(&spec, &key, scope, container, props)
    }
}

// ---------------------------------------------------------------- UnorderedList

/// A bulleted list of components (strings become [`Text`]).
pub struct UnorderedList {
    pub(crate) base: LayoutBase,
    size: Option<String>,
}

layout_methods!(UnorderedList);
layout_component!(UnorderedList);

impl UnorderedList {
    /// A new component (PHP's `make()`).
    pub fn make(items: Vec<Box<dyn Component>>) -> Self {
        Self { base: LayoutBase { components: items, ..LayoutBase::hidden_label() }, size: None }
    }

    /// A list of texts.
    pub fn of_texts(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::make(items.into_iter().map(|item| Box::new(Text::make(item)) as Box<dyn Component>).collect())
    }

    /// `xs`, `sm`, `md`, `lg`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&spec("UnorderedList", "unordered-list"), scope, container, vec![("columns", Value::Null), ("size", json!(self.size))])
    }
}

// ---------------------------------------------------------------- Placeholder

/// A label and a read-only value in a form.
pub struct Placeholder {
    pub(crate) base: LayoutBase,
    content: Option<Content>,
    helper_text: Option<String>,
}

layout_methods!(Placeholder);
layout_component!(Placeholder);

impl Placeholder {
    /// A new component (PHP's `make()`).
    pub fn make(name: impl Into<String>) -> Self {
        let name = name.into();
        let label = crate::support::label_from_name(&name, false);

        Self { base: LayoutBase { key: Some(name), label: Some(label), ..LayoutBase::default() }, content: None, helper_text: None }
    }

    /// Text is escaped; an [`HtmlString`](crate::html::HtmlString) is sent as markup.
    #[must_use]
    pub fn content(mut self, content: impl Into<Content>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// PHP's `helperText()`.
    #[must_use]
    pub fn helper_text(mut self, text: impl Into<String>) -> Self {
        self.helper_text = Some(text.into());
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let props = vec![("content", json!(self.content.as_ref().map(Content::escaped))), ("helperText", json!(self.helper_text))];

        self.base.render(&spec("Placeholder", "placeholder"), scope, container, props)
    }
}

// ---------------------------------------------------------------- View

/// A component of the frontend's registry, with props (and optionally children).
pub struct View {
    pub(crate) base: LayoutBase,
    component: String,
    props: Option<Value>,
}

layout_methods!(View);
container_methods!(View);
layout_component!(View);

impl View {
    /// `component` is the registry key the renderer looks up.
    pub fn make(component: impl Into<String>) -> Self {
        let component = component.into();
        let mut meta = Map::new();
        meta.insert("component".into(), json!(component));

        Self { base: LayoutBase { meta, ..LayoutBase::hidden_label() }, component, props: None }
    }

    /// PHP's `props()`.
    #[must_use]
    pub fn props(mut self, props: Value) -> Self {
        self.props = Some(props);
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let props = vec![("component", json!(self.component)), ("props", self.props.clone().filter(|props| !super::is_empty(props)).unwrap_or(Value::Null))];

        self.base.render(&spec("View", "view"), scope, container, props)
    }
}

// ---------------------------------------------------------------- Actions

/// A row of actions inside a schema.
pub struct Actions {
    pub(crate) base: LayoutBase,
    actions: Vec<Action>,
    alignment: Option<String>,
    vertical_alignment: Option<String>,
    full_width: bool,
}

layout_methods!(Actions);
layout_component!(Actions);

impl Actions {
    /// A new component (PHP's `make()`).
    pub fn make(actions: Vec<Action>) -> Self {
        Self { base: LayoutBase::hidden_label(), actions, alignment: None, vertical_alignment: None, full_width: false }
    }

    /// `start`, `center`, `end`, `between`, `justify`.
    #[must_use]
    pub fn alignment(mut self, alignment: impl Into<String>) -> Self {
        self.alignment = Some(alignment.into());
        self
    }

    /// PHP's `alignStart()`.
    #[must_use]
    pub fn align_start(self) -> Self {
        self.alignment("start")
    }

    /// PHP's `alignCenter()`.
    #[must_use]
    pub fn align_center(self) -> Self {
        self.alignment("center")
    }

    /// PHP's `alignEnd()`.
    #[must_use]
    pub fn align_end(self) -> Self {
        self.alignment("end")
    }

    /// PHP's `alignBetween()`.
    #[must_use]
    pub fn align_between(self) -> Self {
        self.alignment("between")
    }

    /// PHP's `alignJustify()`.
    #[must_use]
    pub fn align_justify(self) -> Self {
        self.alignment("justify")
    }

    /// `start`, `center`, `end`.
    #[must_use]
    pub fn vertical_alignment(mut self, alignment: impl Into<String>) -> Self {
        self.vertical_alignment = Some(alignment.into());
        self
    }

    /// PHP's `fullWidth()`.
    #[must_use]
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// The actions, to run them.
    pub fn action_list(&self) -> &[Action] {
        &self.actions
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let disabled = self.base.is_disabled(scope, container);
        let actions: Vec<Value> = self
            .actions
            .iter()
            .filter(|action| action.is_visible_for(scope.record.as_ref(), scope))
            .map(|action| {
                let mut schema = action.schema_for(scope.record.as_ref(), scope);

                if disabled {
                    schema["disabled"] = json!(true);
                }

                schema
            })
            .collect();

        let props = vec![
            ("actions", Value::Array(actions)),
            ("alignment", json!(self.alignment)),
            ("verticalAlignment", json!(self.vertical_alignment)),
            ("fullWidth", flag(self.full_width)),
        ];

        self.base.render(&spec("Actions", "actions"), scope, container, props)
    }
}

// ---------------------------------------------------------------- Flex / Split

const BREAKPOINTS: &[&str] = &["default", "sm", "md", "lg", "xl", "2xl"];

/// Components in a row (from a breakpoint up); children with `grow(false)` keep their width.
pub struct Flex {
    pub(crate) base: LayoutBase,
    from: String,
    vertical_alignment: Option<String>,
    alignment: Option<String>,
}

layout_methods!(Flex);
container_methods!(Flex);
layout_component!(Flex);

macro_rules! flex_methods {
    ($type:ty) => {
        impl $type {
            /// The breakpoint the row starts at (`default`, `sm`, `md`, `lg`, `xl`, `2xl`).
            #[must_use]
            pub fn from(mut self, breakpoint: &str) -> Self {
                self.from = if BREAKPOINTS.contains(&breakpoint) { breakpoint.to_owned() } else { "default".to_owned() };
                self
            }

            /// `start`, `center`, `end`.
            #[must_use]
            pub fn vertical_alignment(mut self, alignment: impl Into<String>) -> Self {
                self.vertical_alignment = Some(alignment.into());
                self
            }

            /// PHP's `verticallyAlignStart()`.
            #[must_use]
            pub fn vertically_align_start(self) -> Self {
                self.vertical_alignment("start")
            }

            /// PHP's `verticallyAlignCenter()`.
            #[must_use]
            pub fn vertically_align_center(self) -> Self {
                self.vertical_alignment("center")
            }

            /// PHP's `verticallyAlignEnd()`.
            #[must_use]
            pub fn vertically_align_end(self) -> Self {
                self.vertical_alignment("end")
            }

            /// `start`, `center`, `end`, `between`, `justify` (`left`/`right` too).
            #[must_use]
            pub fn alignment(mut self, value: impl Into<String>) -> Self {
                self.alignment = Some(alignment(&value.into()));
                self
            }

            /// PHP's `alignStart()`.
            #[must_use]
            pub fn align_start(self) -> Self {
                self.alignment("start")
            }

            /// PHP's `alignCenter()`.
            #[must_use]
            pub fn align_center(self) -> Self {
                self.alignment("center")
            }

            /// PHP's `alignEnd()`.
            #[must_use]
            pub fn align_end(self) -> Self {
                self.alignment("end")
            }

            /// PHP's `alignBetween()`.
            #[must_use]
            pub fn align_between(self) -> Self {
                self.alignment("between")
            }

            /// PHP's `alignJustify()`.
            #[must_use]
            pub fn align_justify(self) -> Self {
                self.alignment("justify")
            }

            /// PHP's `alignLeft()`.
            #[must_use]
            pub fn align_left(self) -> Self {
                self.alignment("start")
            }

            /// PHP's `alignRight()`.
            #[must_use]
            pub fn align_right(self) -> Self {
                self.alignment("end")
            }

            fn flex_props(&self) -> Vec<(&'static str, Value)> {
                vec![("columns", Value::Null), ("from", json!(self.from)), ("verticalAlignment", json!(self.vertical_alignment)), ("alignment", json!(self.alignment))]
            }
        }
    };
}

flex_methods!(Flex);

impl Flex {
    /// A new component (PHP's `make()`).
    pub fn make(components: Vec<Box<dyn Component>>) -> Self {
        Self { base: LayoutBase { components, column_span: Some(json!("full")), ..LayoutBase::hidden_label() }, from: "default".into(), vertical_alignment: None, alignment: None }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&spec("Flex", "flex"), scope, container, self.flex_props())
    }
}

/// The PHP package's older name for [`Flex`] (keys `split-0`, type `Flex`).
pub struct Split {
    pub(crate) base: LayoutBase,
    from: String,
    vertical_alignment: Option<String>,
    alignment: Option<String>,
}

layout_methods!(Split);
container_methods!(Split);
layout_component!(Split);
flex_methods!(Split);

impl Split {
    /// A new component (PHP's `make()`).
    pub fn make(components: Vec<Box<dyn Component>>) -> Self {
        Self { base: LayoutBase { components, column_span: Some(json!("full")), ..LayoutBase::hidden_label() }, from: "default".into(), vertical_alignment: None, alignment: None }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&spec("Flex", "split"), scope, container, self.flex_props())
    }
}

// ---------------------------------------------------------------- markers

/// Where a page's form (or infolist) goes among its custom content.
pub struct EmbeddedSchema {
    pub(crate) base: LayoutBase,
    name: String,
}

layout_methods!(EmbeddedSchema);
layout_component!(EmbeddedSchema);

impl EmbeddedSchema {
    /// `form` (the default) or `infolist`.
    pub fn make(name: impl Into<String>) -> Self {
        let name = name.into();

        Self { base: LayoutBase { label: Some(crate::support::label_from_name(&name, false)), ..LayoutBase::default() }, name }
    }

    /// PHP's `name()`.
    pub fn name(&self) -> &str {
        &self.name
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&spec("EmbeddedSchema", "embedded-schema"), scope, container, Vec::new())
    }
}

/// Where a list page's table goes among its custom content.
pub struct EmbeddedTable {
    pub(crate) base: LayoutBase,
}

layout_methods!(EmbeddedTable);
layout_component!(EmbeddedTable);

impl EmbeddedTable {
    /// A new component (PHP's `make()`).
    pub fn make() -> Self {
        Self { base: LayoutBase::default() }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&spec("EmbeddedTable", "embedded-table"), scope, container, Vec::new())
    }
}

/// Where a record page's relation managers go among its custom content.
pub struct EmbeddedRelationManagers {
    pub(crate) base: LayoutBase,
}

layout_methods!(EmbeddedRelationManagers);
layout_component!(EmbeddedRelationManagers);

impl EmbeddedRelationManagers {
    /// A new component (PHP's `make()`).
    pub fn make() -> Self {
        Self { base: LayoutBase::default() }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        self.base.render(&spec("EmbeddedRelationManagers", "embedded-relation-managers"), scope, container, Vec::new())
    }
}
