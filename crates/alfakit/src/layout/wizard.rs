//! A wizard and its steps. The renderer validates each step before the next with
//! `POST _alfakit/schema/validate` (the step's key and the form's state).

use std::sync::Arc;

use serde_json::{Value, json};

use super::base::{LayoutBase, Spec, flag};
use crate::actions::Action;
use crate::component::{Component, Container};
use crate::html::HtmlString;
use crate::scope::Scope;
use crate::{layout_methods, state_path_methods};

type ActionModifier = Arc<dyn Fn(Action) -> Action + Send + Sync>;

/// What a wizard submits with on its last step.
pub enum SubmitAction {
    Action(Action),
    Html(HtmlString),
}

/// Steps of a form filled one after another.
pub struct Wizard {
    pub(crate) base: LayoutBase,
    steps: Vec<Step>,
    start_step: u32,
    skippable: bool,
    submit_action_label: Option<String>,
    next_action_label: Option<String>,
    previous_action_label: Option<String>,
    persist_step_in_query_string: Option<String>,
    submit_action: Option<SubmitAction>,
    modify_next_action: Option<ActionModifier>,
    modify_previous_action: Option<ActionModifier>,
    completed_icon: Option<String>,
}

layout_methods!(Wizard);

/// The English labels of the navigation buttons (`alfakit::forms.wizard.*`).
const NEXT: &str = "forms.wizard.next";
const PREVIOUS: &str = "forms.wizard.previous";

impl Wizard {
    /// A new component (PHP's `make()`).
    pub fn make(steps: Vec<Step>) -> Self {
        Self {
            base: LayoutBase { column_span: Some(json!("full")), ..LayoutBase::hidden_label() },
            steps,
            start_step: 1,
            skippable: false,
            submit_action_label: None,
            next_action_label: None,
            previous_action_label: None,
            persist_step_in_query_string: None,
            submit_action: None,
            modify_next_action: None,
            modify_previous_action: None,
            completed_icon: None,
        }
    }

    /// PHP's `steps()`.
    #[must_use]
    pub fn steps(mut self, steps: Vec<Step>) -> Self {
        self.steps = steps;
        self
    }

    /// The step open at first (1-based).
    #[must_use]
    pub fn start_on_step(mut self, step: u32) -> Self {
        self.start_step = step;
        self
    }

    /// Steps can be opened in any order.
    #[must_use]
    pub fn skippable(mut self) -> Self {
        self.skippable = true;
        self
    }

    /// PHP's `submitActionLabel()`.
    #[must_use]
    pub fn submit_action_label(mut self, label: impl Into<String>) -> Self {
        self.submit_action_label = Some(label.into());
        self
    }

    /// PHP's `nextActionLabel()`.
    #[must_use]
    pub fn next_action_label(mut self, label: impl Into<String>) -> Self {
        self.next_action_label = Some(label.into());
        self
    }

    /// PHP's `previousActionLabel()`.
    #[must_use]
    pub fn previous_action_label(mut self, label: impl Into<String>) -> Self {
        self.previous_action_label = Some(label.into());
        self
    }

    /// The open step is kept in the URL's query string under `key`.
    #[must_use]
    pub fn persist_step_in_query_string(mut self, key: impl Into<String>) -> Self {
        self.persist_step_in_query_string = Some(key.into()).filter(|key| !key.is_empty());
        self
    }

    /// The button of the last step: an action of the page's form.
    #[must_use]
    pub fn submit_action(mut self, action: Action) -> Self {
        self.submit_action = Some(SubmitAction::Action(action));
        self
    }

    /// The button of the last step as markup (`<button type="submit">…`).
    #[must_use]
    pub fn submit_action_html(mut self, html: HtmlString) -> Self {
        self.submit_action = Some(SubmitAction::Html(html));
        self
    }

    /// Changes the "Next" action: `next_action(|action| action.label("Onward"))`.
    #[must_use]
    pub fn next_action(mut self, modify: impl Fn(Action) -> Action + Send + Sync + 'static) -> Self {
        self.modify_next_action = Some(Arc::new(modify));
        self
    }

    /// Changes the "Back" action.
    #[must_use]
    pub fn previous_action(mut self, modify: impl Fn(Action) -> Action + Send + Sync + 'static) -> Self {
        self.modify_previous_action = Some(Arc::new(modify));
        self
    }

    /// PHP's `completedIcon()`.
    #[must_use]
    pub fn completed_icon(mut self, icon: impl Into<String>) -> Self {
        self.completed_icon = Some(icon.into());
        self
    }

    /// The steps.
    pub fn step_list(&self) -> &[Step] {
        &self.steps
    }

    fn navigation_action(name: &str, label: &str, modify: Option<&ActionModifier>) -> Action {
        let action = Action::make(name).label(label);

        match modify {
            Some(modify) => modify(action),
            None => action,
        }
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let spec = Spec { kind: "Wizard", kebab: "wizard", default_columns: json!({ "default": 1 }) };
        let key = self.base.key(spec.kebab, container);
        let inner = self.base.child_container(&key, scope, container);
        let steps: Vec<Value> = self
            .steps
            .iter()
            .enumerate()
            .filter(|(_, step)| step.base.is_visible(scope))
            .map(|(index, step)| step.render(scope, &Container { index, ..inner.clone() }))
            .collect();

        let next = Self::navigation_action("next", &scope.t(self.next_action_label.as_deref().unwrap_or(NEXT)), self.modify_next_action.as_ref());
        let previous = Self::navigation_action("previous", &scope.t(self.previous_action_label.as_deref().unwrap_or(PREVIOUS)), self.modify_previous_action.as_ref());
        let navigation = |action: &Action, customised: bool, outlined: bool| -> Value {
            if !customised {
                return Value::Null;
            }

            if !action.is_visible_for(scope.record.as_ref(), scope) {
                return json!(false);
            }

            let mut schema = action.schema_for(None, scope);

            if outlined && schema.get("outlined").is_none() {
                schema["outlined"] = json!(true);
            }

            schema
        };

        let props = vec![
            ("schema", if self.steps.is_empty() { Value::Null } else { Value::Array(steps) }),
            ("startStep", json!(self.start_step)),
            ("skippable", flag(self.skippable)),
            ("submitActionLabel", json!(self.submit_action_label)),
            (
                "submitAction",
                match &self.submit_action {
                    Some(SubmitAction::Action(action)) if action.is_visible_for(scope.record.as_ref(), scope) => action.schema_for(None, scope),
                    _ => Value::Null,
                },
            ),
            ("submitActionHtml", match &self.submit_action {
                Some(SubmitAction::Html(html)) => json!(html.0),
                _ => Value::Null,
            }),
            ("nextActionLabel", json!(next.label_text())),
            ("previousActionLabel", json!(previous.label_text())),
            ("nextAction", navigation(&next, self.modify_next_action.is_some(), false)),
            ("previousAction", navigation(&previous, self.modify_previous_action.is_some(), true)),
            ("completedIcon", json!(self.completed_icon.as_deref().map(crate::icons::resolve))),
            ("persistStepInQueryString", json!(self.persist_step_in_query_string)),
        ];

        let mut schema = self.base.render_with_key(&spec, &key, scope, container, props);

        if let Value::Object(object) = &mut schema
            && !self.steps.is_empty()
        {
            let position = object.keys().position(|existing| existing == "columnSpan").unwrap_or(object.len());
            object.shift_insert(position, "columns".into(), self.base.columns(&spec.default_columns));
        }

        schema
    }
}

impl Component for Wizard {
    fn schema(&self, scope: &Scope) -> Value {
        self.render(scope, &Container::root())
    }

    fn schema_in(&self, scope: &Scope, container: &Container) -> Value {
        self.render(scope, container)
    }

    fn children(&self) -> Vec<&dyn Component> {
        self.steps.iter().map(|step| step as &dyn Component).collect()
    }

    fn child_state_path(&self) -> Option<&str> {
        self.base.state_path.as_deref()
    }

    fn is_visible(&self, scope: &Scope) -> bool {
        self.base.is_visible(scope)
    }
}

/// One step of a [`Wizard`].
pub struct Step {
    pub(crate) base: LayoutBase,
    description: Option<String>,
    icon: Option<String>,
    completed_icon: Option<String>,
}

layout_methods!(Step);
state_path_methods!(Step);

impl Step {
    /// A new component (PHP's `make()`).
    pub fn make(label: impl Into<String>) -> Self {
        Self {
            base: LayoutBase { label: Some(label.into()), columns: Some(json!({ "default": 1, "lg": 2 })), ..LayoutBase::default() },
            description: None,
            icon: None,
            completed_icon: None,
        }
    }

    /// The step's components.
    #[must_use]
    pub fn schema(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.base.components = components;
        self
    }

    /// PHP's `description()`.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// PHP's `icon()`.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// PHP's `completedIcon()`.
    #[must_use]
    pub fn completed_icon(mut self, icon: impl Into<String>) -> Self {
        self.completed_icon = Some(icon.into());
        self
    }

    fn render(&self, scope: &Scope, container: &Container) -> Value {
        let props = vec![
            ("description", json!(self.description)),
            ("icon", json!(self.icon.as_deref().map(crate::icons::resolve))),
            ("completedIcon", json!(self.completed_icon.as_deref().map(crate::icons::resolve))),
        ];

        self.base.render(&Spec { kind: "Step", kebab: "step", default_columns: json!({ "default": 1 }) }, scope, container, props)
    }
}

impl Component for Step {
    fn schema(&self, scope: &Scope) -> Value {
        self.render(scope, &Container::root())
    }

    fn schema_in(&self, scope: &Scope, container: &Container) -> Value {
        self.render(scope, container)
    }

    fn children(&self) -> Vec<&dyn Component> {
        self.base.components.iter().map(AsRef::as_ref).collect()
    }

    fn child_state_path(&self) -> Option<&str> {
        self.base.state_path.as_deref()
    }

    fn is_visible(&self, scope: &Scope) -> bool {
        self.base.is_visible(scope)
    }
}
