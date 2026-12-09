//! An action's modal (`ActionModalSchema`, PHP's `Action::toModalSchema()`).

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::action::{Action, FooterButton, ModalContent, Prebuilt};
use super::context::ActionContext;
use super::lang;
use super::group::schemas;
use super::run::{Interrupt, is_password_confirmation_required, mounted_state};
use super::text::{escape_html, resolve_icon};
use crate::component::{self, put};
use crate::notifications::Notifications;

/// The modal endpoint's answer: the modal, or `{cancelled: true, notifications}` when
/// `mount_using` stopped it opening.
pub enum ModalResponse {
    /// The modal's JSON.
    Schema(Value),
    /// `mount_using` stopped it; the toasts it sent.
    Cancelled(Vec<Value>),
}

impl ModalResponse {
    /// The JSON body.
    pub fn into_json(self) -> Value {
        match self {
            Self::Schema(schema) => schema,
            Self::Cancelled(notifications) => json!({ "cancelled": true, "notifications": notifications }),
        }
    }
}

fn footer_button(action: Action, configuration: &FooterButton) -> Option<Action> {
    match configuration {
        FooterButton::Shown => Some(action),
        FooterButton::Hidden => None,
        FooterButton::Modified(modify) => Some(modify(action)),
    }
}

/// The submit button (label, colour, icon), or `None` when removed.
pub(crate) fn submit_button(action: &Action, context: &ActionContext, has_form: bool) -> Option<Action> {
    // Labels may be translation keys (the prebuilt actions' are); other text comes back as is.
    let label = context.scope.t(action.modal_submit_label.as_deref().unwrap_or_else(|| {
        if action.requires_confirmation_for(context) && !has_form { lang::CONFIRM } else { lang::SUBMIT }
    }));
    let mut button = Action::make("submit").label(label);
    button.color = action.color.clone();

    footer_button(button, &action.submit_action)
}

fn cancel_button(action: &Action, context: &ActionContext) -> Option<Action> {
    let button = Action::make("cancel").label(context.scope.t(action.modal_cancel_label.as_deref().unwrap_or(lang::CANCEL)));

    footer_button(button, &action.cancel_action)
}

fn content_schemas(content: &[ModalContent], context: &ActionContext) -> Option<Value> {
    if content.is_empty() {
        return None;
    }

    let mut items = Vec::new();

    for (index, part) in content.iter().enumerate() {
        match part {
            ModalContent::Components(components) => items.extend(component::schemas(components, &context.scope)),
            ModalContent::View(name, props) => {
                let mut view = json!({ "type": "View", "key": format!("view-{index}"), "meta": { "component": name }, "component": name });
                if !props.is_empty() {
                    view["props"] = Value::Object(props.clone());
                }
                items.push(view);
            }
            ModalContent::Html(html) => items.push(json!({ "type": "Html", "key": format!("html-{index}"), "columnSpan": { "default": "full" }, "content": html })),
        }
    }

    Some(Value::Array(items))
}

/// Marks every field of a component tree disabled (a read-only form).
fn disable(components: &mut [Value]) {
    for component in components {
        if let Value::Object(object) = component {
            object.insert("disabled".into(), json!(true));

            for key in ["schema", "components"] {
                if let Some(Value::Array(children)) = object.get_mut(key) {
                    disable(children);
                }
            }
        }
    }
}

/// The modal of the last action of `chain` in a context.
pub async fn modal_schema(chain: &[Action], context: &ActionContext, session: Option<&laravel::session::Session>, notifications: &Notifications) -> laravel::Result<ModalResponse> {
    let Some(action) = chain.last() else { return Err(laravel::abort(404)) };
    let action = Arc::new(action.clone());
    let context = &action.context_for(context);
    let form = action.resolve_form(context);
    let has_form = form.is_some();

    if let Some(form) = &form {
        Action::load_form_options(form, context).await?;
    }

    let form_payload = match &form {
        Some(form) => {
            let state = match mounted_state(&action, form, context, notifications).await {
                Ok(state) => state,
                Err(Interrupt::Halt | Interrupt::Cancel) => return Ok(ModalResponse::Cancelled(notifications.take())),
                Err(Interrupt::Invalid(_)) => Map::new(),
                Err(Interrupt::Error(error)) => return Err(error),
            };
            let scope = context.scope.clone().with_state(state.clone());
            let mut components = component::schemas(&form.components, &scope);

            if action.disabled_form {
                disable(&mut components);
            }

            Some(json!({
                "components": components,
                "state": state,
                "columns": form.columns.clone().unwrap_or(json!({ "default": 1, "lg": 2 })),
            }))
        }
        None => {
            if let Some(mount) = &action.mount_using {
                let call = super::run::ActionCall::new(action.clone(), context, notifications.clone());

                match mount(call).await {
                    Ok(()) => {}
                    Err(Interrupt::Halt | Interrupt::Cancel) => return Ok(ModalResponse::Cancelled(notifications.take())),
                    Err(Interrupt::Invalid(_)) => {}
                    Err(Interrupt::Error(error)) => return Err(error),
                }
            }

            None
        }
    };

    let confirms = action.requires_confirmation_for(context);
    let submit = submit_button(&action, context, has_form);
    let cancel = cancel_button(&action, context);
    let label = action.label_for(context);
    let heading = action.modal_heading.as_ref().and_then(|heading| heading.get(context)).unwrap_or(label);
    let description = action
        .modal_description
        .as_ref()
        .and_then(|description| description.get(context))
        .map(|description| escape_html(&description))
        .or_else(|| (confirms && !has_form).then(|| context.scope.t(lang::CONFIRMATION)));
    let icon = action.modal_icon.as_deref().map(resolve_icon).or_else(|| if confirms && !has_form { action.get_icon() } else { None });
    let width = action.modal_width.clone().unwrap_or_else(|| {
        if action.slide_over {
            "md".into()
        } else if has_form {
            "2xl".into()
        } else {
            "sm".into()
        }
    });

    let mut object = Map::new();

    object.insert("name".into(), json!(action.name));
    object.insert("heading".into(), json!(heading));
    put(&mut object, "description", description);
    put(&mut object, "icon", icon);
    put(&mut object, "iconColor", action.modal_icon_color.clone().or_else(|| action.color.clone()));
    object.insert("width".into(), json!(width));
    put(&mut object, "slideOver", action.slide_over);

    if action.slide_over && action.slide_over_start {
        object.insert("slideOverPosition".into(), json!("start"));
    }

    put(&mut object, "alignment", action.modal_alignment.clone());
    put(&mut object, "footerActionsAlignment", action.footer_actions_alignment.clone());
    put(&mut object, "stickyHeader", action.sticky_header);
    put(&mut object, "stickyFooter", action.sticky_footer);
    put(&mut object, "clickThrough", action.click_through);
    put(&mut object, "windowAttributes", Value::Object(action.window_attributes.clone()));
    put(&mut object, "overlayAttributes", Value::Object(action.overlay_attributes.clone()));
    object.insert("autofocus".into(), json!(action.modal_autofocus));
    object.insert("closeByClickingAway".into(), json!(!action.click_through && action.close_by_clicking_away));
    object.insert("closeByEscaping".into(), json!(action.close_by_escaping));
    object.insert("closeButton".into(), json!(action.close_button));
    put(&mut object, "submitLabel", submit.as_ref().map(|button| button.label_text()));
    put(&mut object, "cancelLabel", cancel.as_ref().map(|button| button.label_text()));
    put(&mut object, "submitColor", submit.as_ref().and_then(|button| button.color.clone()).or_else(|| action.color.clone()));
    put(&mut object, "submitIcon", submit.as_ref().and_then(Action::get_icon));
    put(&mut object, "cancelColor", cancel.as_ref().and_then(|button| button.color.clone()));
    put(&mut object, "unsavedChangesAlert", has_form && !action.disabled_form && action.unsaved_changes_alert.unwrap_or(false));
    put(&mut object, "requiresConfirmation", confirms);
    put(&mut object, "passwordConfirmation", is_password_confirmation_required(&action, session));
    put(&mut object, "content", content_schemas(&action.modal_content, context));
    put(&mut object, "contentFooter", content_schemas(&action.modal_content_footer, context));
    put(&mut object, "form", form_payload);

    let footer_context = ActionContext { record: None, ..context.clone() };
    put(&mut object, "extraFooterActions", schemas(&action.extra_footer_actions, &footer_context));

    if action.has_parent {
        put(&mut object, "cancelParentActionsOnClose", action.cancel_parent_actions_on_close.clone());
        put(&mut object, "overlayParent", action.overlay_parent_actions);
    }

    if let Some(record) = &context.record {
        object.insert("record".into(), record.key.clone());
    }

    if action.prebuilt == Some(Prebuilt::Create)
        && submit.is_some()
        && has_form
        && let Some(create_another) = action.create_another.as_ref().filter(|create_another| create_another.enabled)
    {
        let mut button = Action::make("createAnother").label(context.scope.t(lang::CREATE_ANOTHER)).arguments(json!({ "another": true }));

        if let Some(modify) = &create_another.modify {
            button = modify(button);
        }

        object.insert("createAnotherLabel".into(), json!(button.label_text()));
        put(&mut object, "createAnotherColor", button.color.clone());
        put(&mut object, "createAnotherIcon", button.get_icon());

        match &create_another.preserve {
            Some(Value::Bool(true)) => {
                object.insert("preserveFormData".into(), json!(true));
            }
            Some(Value::Array(fields)) if !fields.is_empty() => {
                object.insert("preserveFormData".into(), Value::Array(fields.clone()));
            }
            Some(Value::Object(fields)) if !fields.is_empty() => {
                object.insert("preserveFormData".into(), json!(fields.keys().collect::<Vec<_>>()));
            }
            _ => {}
        }
    }

    Ok(ModalResponse::Schema(Value::Object(object)))
}
