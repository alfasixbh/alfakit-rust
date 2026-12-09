//! [`Action`]: a button that opens a URL, or opens a modal (a confirmation, content, a form)
//! and runs a handler on the server.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::context::ActionContext;
use super::group::ActionItem;
use super::prop::Prop;
use super::run::{ActionCall, ActionOutcome, Hook, Interrupt};
use super::text::{label_from_name, resolve_icon, sanitize_url};
use crate::component::{Component, put};
use crate::forms::Form;
use crate::notifications::Notification;
use crate::record::Record;
use crate::resource::Ability;
use crate::scope::Scope;
use crate::source::BoxFuture;

/// Which success URLs an action follows (`Url::safeRedirect()`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RedirectRule {
    /// Paths and URLs on the request's host.
    #[default]
    SameHost,
    /// `external: true`: http(s) URLs on any host too.
    External,
    /// Built by the crate (a resource's own pages): not checked.
    Framework,
}

/// What an action's handler returns: what happened, or why it stopped.
pub type ActionResult = Result<ActionOutcome, Interrupt>;

/// The server-side work of an action: `action(|call| Box::pin(async move { … }))`.
pub type Handler = Arc<dyn Fn(ActionCall) -> BoxFuture<'static, ActionResult> + Send + Sync>;

/// The separator of nested modal actions' paths: `parent>child`.
pub const PATH_SEPARATOR: char = '>';

/// The request input that carries the password of `requires_password_confirmation()`.
pub const PASSWORD_CONFIRMATION_INPUT: &str = "confirmPassword";

/// Where an action's modal form comes from.
#[derive(Clone)]
pub(crate) enum FormSource {
    Fixed(Arc<Form>),
    Using(Arc<dyn Fn(&ActionContext) -> Form + Send + Sync>),
}

/// Content shown in a modal above or below its form.
#[derive(Clone)]
pub enum ModalContent {
    /// Read-only schema components (`Text`, entries…).
    Components(Arc<Vec<Box<dyn Component>>>),
    /// A frontend component registered with `createAlfakit({ components })`, with props.
    View(String, Map<String, Value>),
    /// Trusted HTML, shown as is.
    Html(String),
}

/// A modal footer button: shown, removed, or changed.
#[derive(Clone)]
pub(crate) enum FooterButton {
    Shown,
    Hidden,
    Modified(Arc<dyn Fn(Action) -> Action + Send + Sync>),
}

/// The prebuilt actions' own behaviour (labels and URLs from the owner, record checks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prebuilt {
    Create,
    Edit,
    View,
    Delete,
    ForceDelete,
    Restore,
}

/// `badgeColor()`: a colour, or one chosen from the badge.
#[derive(Clone)]
pub(crate) enum BadgeColor {
    Fixed(String),
    Using(Arc<dyn Fn(&Value) -> String + Send + Sync>),
}

/// The "Create & create another" button of a create modal.
#[derive(Clone)]
pub(crate) struct CreateAnother {
    pub(crate) enabled: bool,
    pub(crate) modify: Option<Arc<dyn Fn(Action) -> Action + Send + Sync>>,
    pub(crate) preserve: Option<Value>,
}

/// An action: a button on a page, in a table row or toolbar, or in a modal.
#[derive(Clone)]
pub struct Action {
    pub(crate) name: String,
    pub(crate) label: Option<Prop<String>>,
    pub(crate) hidden_label: bool,
    pub(crate) labeled_from: Option<String>,
    pub(crate) icon: Option<String>,
    pub(crate) icon_after: bool,
    pub(crate) color: Option<String>,
    pub(crate) variant: Option<String>,
    pub(crate) badge_trigger: bool,
    pub(crate) outlined: bool,
    pub(crate) size: Option<String>,
    pub(crate) badge: Option<Prop<Option<String>>>,
    pub(crate) badge_value: Option<Value>,
    pub(crate) badge_color: Option<BadgeColor>,
    pub(crate) tooltip: Option<Prop<Option<String>>>,
    pub(crate) key_bindings: Vec<String>,
    pub(crate) sort: i64,
    pub(crate) extra_attributes: Map<String, Value>,
    pub(crate) submits_modal: bool,
    pub(crate) opens_database_notifications: bool,
    pub(crate) form_id: Option<String>,
    pub(crate) access_selected_records: bool,

    pub(crate) hidden: Prop<bool>,
    pub(crate) visible: Prop<bool>,
    pub(crate) disabled: Prop<bool>,
    pub(crate) authorize: Option<Prop<bool>>,
    pub(crate) ability: Option<Ability>,
    pub(crate) authorization_tooltip: bool,
    pub(crate) authorization_notification: bool,
    pub(crate) authorization_message: Option<String>,

    pub(crate) url: Option<Prop<Option<String>>>,
    pub(crate) open_url_in_new_tab: bool,
    pub(crate) post_to_url: bool,
    pub(crate) download: bool,

    pub(crate) requires_confirmation: Prop<bool>,
    pub(crate) modal_heading: Option<Prop<Option<String>>>,
    pub(crate) modal_description: Option<Prop<Option<String>>>,
    pub(crate) modal_submit_label: Option<String>,
    pub(crate) modal_cancel_label: Option<String>,
    pub(crate) modal_icon: Option<String>,
    pub(crate) modal_icon_color: Option<String>,
    pub(crate) modal_width: Option<String>,
    pub(crate) slide_over: bool,
    pub(crate) slide_over_start: bool,
    pub(crate) modal_alignment: Option<String>,
    pub(crate) footer_actions_alignment: Option<String>,
    pub(crate) sticky_header: bool,
    pub(crate) sticky_footer: bool,
    pub(crate) click_through: bool,
    pub(crate) window_attributes: Map<String, Value>,
    pub(crate) overlay_attributes: Map<String, Value>,
    pub(crate) modal_autofocus: bool,
    pub(crate) close_by_clicking_away: bool,
    pub(crate) close_by_escaping: bool,
    pub(crate) close_button: bool,
    pub(crate) submit_action: FooterButton,
    pub(crate) cancel_action: FooterButton,
    pub(crate) modal_hidden: bool,
    pub(crate) unsaved_changes_alert: Option<bool>,
    pub(crate) modal_content: Vec<ModalContent>,
    pub(crate) modal_content_footer: Vec<ModalContent>,
    pub(crate) extra_footer_actions: Vec<ActionItem>,
    pub(crate) modal_actions: Vec<Action>,
    pub(crate) cancel_parent_actions: Option<Value>,
    pub(crate) cancel_parent_actions_on_close: Option<Value>,
    pub(crate) overlay_parent_actions: bool,
    /// Set when the action is resolved inside another action's modal.
    pub(crate) has_parent: bool,

    pub(crate) form: Option<FormSource>,
    pub(crate) fill_form: Option<Arc<dyn Fn(&ActionContext) -> Map<String, Value> + Send + Sync>>,
    pub(crate) mutate_record_data: Option<Arc<dyn Fn(Map<String, Value>) -> Map<String, Value> + Send + Sync>>,
    pub(crate) mutate_form_data: Option<Arc<dyn Fn(Map<String, Value>) -> Map<String, Value> + Send + Sync>>,
    pub(crate) disabled_form: bool,
    pub(crate) mount_using: Option<Hook>,

    pub(crate) handler: Option<Handler>,
    pub(crate) before: Vec<Hook>,
    pub(crate) after: Vec<Hook>,
    pub(crate) before_form_validated: Vec<Hook>,
    pub(crate) after_form_validated: Vec<Hook>,
    pub(crate) arguments: Map<String, Value>,
    pub(crate) success_redirect_url: Option<Prop<Option<String>>>,
    /// Which URLs [`success_redirect_url`](Self::success_redirect_url) may send the browser to.
    pub(crate) success_redirect_rule: RedirectRule,
    pub(crate) close_modal: bool,
    pub(crate) success_notification: Option<Notification>,
    pub(crate) success_notification_title: Option<String>,
    pub(crate) failure_notification: Option<Notification>,
    pub(crate) failure_notification_title: Option<String>,
    pub(crate) rate_limit: Option<(u32, u64)>,
    pub(crate) rate_limited_notification_title: Option<String>,
    pub(crate) password_confirmation: Option<Option<u64>>,

    pub(crate) bulk: bool,
    pub(crate) deselect_records_after_completion: bool,
    pub(crate) prebuilt: Option<Prebuilt>,
    pub(crate) create_another: Option<CreateAnother>,
    /// `record()`: the record the action is for, whatever the page's.
    pub(crate) record: Option<Record>,
}

impl Action {
    /// An action named `name` (its label is made from the name: `forceDelete` → `Force delete`).
    pub fn make(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: None,
            hidden_label: false,
            labeled_from: None,
            icon: None,
            icon_after: false,
            color: None,
            variant: None,
            badge_trigger: false,
            outlined: false,
            size: None,
            badge: None,
            badge_value: None,
            badge_color: None,
            tooltip: None,
            key_bindings: Vec::new(),
            sort: 0,
            extra_attributes: Map::new(),
            submits_modal: false,
            opens_database_notifications: false,
            form_id: None,
            access_selected_records: false,
            hidden: Prop::Value(false),
            visible: Prop::Value(true),
            disabled: Prop::Value(false),
            authorize: None,
            ability: None,
            authorization_tooltip: false,
            authorization_notification: false,
            authorization_message: None,
            url: None,
            open_url_in_new_tab: false,
            post_to_url: false,
            download: false,
            requires_confirmation: Prop::Value(false),
            modal_heading: None,
            modal_description: None,
            modal_submit_label: None,
            modal_cancel_label: None,
            modal_icon: None,
            modal_icon_color: None,
            modal_width: None,
            slide_over: false,
            slide_over_start: false,
            modal_alignment: None,
            footer_actions_alignment: None,
            sticky_header: false,
            sticky_footer: false,
            click_through: false,
            window_attributes: Map::new(),
            overlay_attributes: Map::new(),
            modal_autofocus: true,
            close_by_clicking_away: true,
            close_by_escaping: true,
            close_button: true,
            submit_action: FooterButton::Shown,
            cancel_action: FooterButton::Shown,
            modal_hidden: false,
            unsaved_changes_alert: None,
            modal_content: Vec::new(),
            modal_content_footer: Vec::new(),
            extra_footer_actions: Vec::new(),
            modal_actions: Vec::new(),
            cancel_parent_actions: None,
            cancel_parent_actions_on_close: None,
            overlay_parent_actions: false,
            has_parent: false,
            form: None,
            fill_form: None,
            mutate_record_data: None,
            mutate_form_data: None,
            disabled_form: false,
            mount_using: None,
            handler: None,
            before: Vec::new(),
            after: Vec::new(),
            before_form_validated: Vec::new(),
            after_form_validated: Vec::new(),
            arguments: Map::new(),
            success_redirect_url: None,
            success_redirect_rule: RedirectRule::SameHost,
            close_modal: true,
            success_notification: None,
            success_notification_title: None,
            failure_notification: None,
            failure_notification_title: None,
            rate_limit: None,
            rate_limited_notification_title: None,
            password_confirmation: None,
            bulk: false,
            deselect_records_after_completion: true,
            prebuilt: None,
            create_another: None,
            record: None,
        }
    }

    /// The name the endpoint finds the action by.
    pub fn name(&self) -> &str {
        &self.name
    }

    // ------------------------------------------------------------ appearance

    /// The label: text, or `|context: &ActionContext| …` per record.
    #[must_use]
    pub fn label(mut self, label: impl Into<Prop<String>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shows only the icon; the label stays the tooltip and accessible name.
    #[must_use]
    pub fn hidden_label(mut self) -> Self {
        self.hidden_label = true;
        self
    }

    /// Only the icon below a breakpoint (`sm`, `md`, `lg`, `xl`, `2xl`), the label from it up.
    #[must_use]
    pub fn labeled_from(mut self, breakpoint: impl Into<String>) -> Self {
        let breakpoint = breakpoint.into();
        self.labeled_from = ["sm", "md", "lg", "xl", "2xl"].contains(&breakpoint.as_str()).then_some(breakpoint);
        self
    }

    /// A Lucide icon name (or an alias: `heroicon-o-pencil`, `alfakit::actions.edit`).
    #[must_use]
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The icon after the label.
    #[must_use]
    pub fn icon_after(mut self) -> Self {
        self.icon_after = true;
        self
    }

    /// `primary`, `danger`, `success`, `warning`, `info`, `gray` or a CSS colour.
    #[must_use]
    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// `button`, `link`, `ghost`, `outline`, `icon-button`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self.badge_trigger = false;
        self
    }

    /// Shown as a button rather than a link.
    #[must_use]
    pub fn button(self) -> Self {
        self.variant("button")
    }

    #[must_use]
    /// Shown as a link.
    pub fn link(self) -> Self {
        self.variant("link")
    }

    #[must_use]
    /// Shown as a button without a background.
    pub fn ghost(self) -> Self {
        self.variant("ghost")
    }

    #[must_use]
    /// Shown as its icon only.
    pub fn icon_button(self) -> Self {
        self.variant("icon-button")
    }

    /// An outlined button.
    #[must_use]
    pub fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }

    /// `xs`, `sm`, `md`, `lg`, `xl`.
    #[must_use]
    pub fn size(mut self, size: impl Into<String>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// The trigger is a badge (a tinted pill), as `badge()` without a value in PHP.
    #[must_use]
    pub fn badge_trigger(mut self) -> Self {
        self.badge_trigger = true;
        self
    }

    /// A count or text badge on the button: `badge(5)`.
    #[must_use]
    pub fn badge(mut self, badge: impl Into<Value>) -> Self {
        self.badge_value = Some(badge.into());
        self
    }

    /// A badge per record.
    #[must_use]
    pub fn badge_using(mut self, badge: impl Fn(&ActionContext) -> Option<String> + Send + Sync + 'static) -> Self {
        self.badge = Some(Prop::Using(Arc::new(badge)));
        self
    }

    #[must_use]
    /// The badge's colour.
    pub fn badge_color(mut self, color: impl Into<String>) -> Self {
        self.badge_color = Some(BadgeColor::Fixed(color.into()));
        self
    }

    /// The badge colour chosen from the badge: `badge_color_using(|badge| …)`.
    #[must_use]
    pub fn badge_color_using(mut self, color: impl Fn(&Value) -> String + Send + Sync + 'static) -> Self {
        self.badge_color = Some(BadgeColor::Using(Arc::new(color)));
        self
    }

    #[must_use]
    /// The tooltip, a text or per record.
    pub fn tooltip(mut self, tooltip: impl Into<Prop<Option<String>>>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Keyboard shortcuts: `["mod+s"]`.
    #[must_use]
    pub fn key_bindings(mut self, bindings: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.key_bindings = bindings.into_iter().map(Into::into).collect();
        self
    }

    /// Order within a user or tenant menu (lower first).
    #[must_use]
    pub fn sort(mut self, sort: i64) -> Self {
        self.sort = sort;
        self
    }

    /// HTML attributes for the button (`class` is merged with the button's classes).
    #[must_use]
    pub fn extra_attributes(mut self, attributes: Value) -> Self {
        if let Value::Object(attributes) = attributes {
            crate::html::merge_attributes(&mut self.extra_attributes, attributes);
        }
        self
    }

    /// The button submits the modal it sits in: the parent action runs with this button's
    /// arguments (see [`Action::make_modal_submit_action`]).
    #[must_use]
    pub fn submits_modal(mut self) -> Self {
        self.submits_modal = true;
        self
    }

    /// Clicking opens the database notifications panel.
    #[must_use]
    pub fn open_database_notifications(mut self) -> Self {
        self.opens_database_notifications = true;
        self
    }

    /// The button submits the page form with this id with its current state.
    #[must_use]
    pub fn form_id(mut self, id: impl Into<String>) -> Self {
        self.form_id = Some(id.into());
        self
    }

    /// The button is enabled only while table rows are selected (table header actions).
    #[must_use]
    pub fn access_selected_records(mut self) -> Self {
        self.access_selected_records = true;
        self
    }

    // ------------------------------------------------------------ visibility

    /// Hidden, always or per record.
    #[must_use]
    pub fn hidden(mut self, condition: impl Into<Prop<bool>>) -> Self {
        self.hidden = condition.into();
        self
    }

    /// Shown, always or per record.
    #[must_use]
    pub fn visible(mut self, condition: impl Into<Prop<bool>>) -> Self {
        self.visible = condition.into();
        self
    }

    /// Shown only for records (and users) the condition accepts.
    #[must_use]
    pub fn visible_when(self, condition: impl Fn(Option<&Record>, &Scope) -> bool + Send + Sync + 'static) -> Self {
        self.visible(move |context: &ActionContext| condition(context.record.as_ref(), &context.scope))
    }

    #[must_use]
    /// Shown but not clickable, always or per record.
    pub fn disabled(mut self, condition: impl Into<Prop<bool>>) -> Self {
        self.disabled = condition.into();
        self
    }

    /// Whether the user may use the action: `false` hides it and refuses to run it.
    #[must_use]
    pub fn authorize(mut self, condition: impl Into<Prop<bool>>) -> Self {
        self.authorize = Some(condition.into());
        self
    }

    /// The resource ability the action needs (checked with [`Resource::can`](crate::Resource::can)).
    #[must_use]
    pub fn authorize_ability(mut self, ability: Ability) -> Self {
        self.ability = Some(ability);
        self
    }

    /// Unauthorised: shown disabled with the authorisation message as its tooltip.
    #[must_use]
    pub fn authorization_tooltip(mut self) -> Self {
        self.authorization_tooltip = true;
        self
    }

    /// Unauthorised: shown, and clicking it shows the message as a notification.
    #[must_use]
    pub fn authorization_notification(mut self) -> Self {
        self.authorization_notification = true;
        self
    }

    #[must_use]
    /// Why the user may not use the action (the tooltip or notification).
    pub fn authorization_message(mut self, message: impl Into<String>) -> Self {
        self.authorization_message = Some(message.into());
        self
    }

    // ------------------------------------------------------------ URLs

    /// Opens a URL instead of running.
    #[must_use]
    pub fn url(mut self, url: impl Into<Prop<Option<String>>>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// A URL per record: `record_url(|record| …)`.
    #[must_use]
    pub fn record_url(self, url: impl Fn(Option<&Record>) -> Option<String> + Send + Sync + 'static) -> Self {
        self.url(move |context: &ActionContext| url(context.record.as_ref()))
    }

    #[must_use]
    /// Opens the URL in a new tab.
    pub fn open_url_in_new_tab(mut self) -> Self {
        self.open_url_in_new_tab = true;
        self
    }

    /// The URL is requested with a POST (logout links).
    #[must_use]
    pub fn post_to_url(mut self) -> Self {
        self.post_to_url = true;
        self
    }

    /// The URL is a file: a plain link that saves it.
    #[must_use]
    pub fn download(mut self) -> Self {
        self.download = true;
        self
    }

    // ------------------------------------------------------------ modal

    /// Asks before running.
    #[must_use]
    pub fn requires_confirmation(mut self) -> Self {
        self.requires_confirmation = Prop::Value(true);
        self
    }

    /// Asks before running when the condition holds.
    #[must_use]
    pub fn requires_confirmation_when(mut self, condition: impl Into<Prop<bool>>) -> Self {
        self.requires_confirmation = condition.into();
        self
    }

    /// The modal options at once (kept from the first port; prefer the `modal_*` methods).
    #[must_use]
    pub fn modal(mut self, modal: Modal) -> Self {
        self.requires_confirmation = Prop::Value(true);
        if let Some(heading) = modal.heading {
            self = self.modal_heading(heading);
        }
        if let Some(description) = modal.description {
            self = self.modal_description(description);
        }
        if let Some(label) = modal.submit_label {
            self = self.modal_submit_action_label(label);
        }
        if let Some(icon) = modal.icon {
            self = self.modal_icon(icon);
        }
        self
    }

    #[must_use]
    /// The modal's heading (default: the label), a text or per record.
    pub fn modal_heading(mut self, heading: impl Into<Prop<Option<String>>>) -> Self {
        self.modal_heading = Some(heading.into());
        self
    }

    /// Plain text, escaped.
    #[must_use]
    pub fn modal_description(mut self, description: impl Into<Prop<Option<String>>>) -> Self {
        self.modal_description = Some(description.into());
        self
    }

    #[must_use]
    /// The submit button's label.
    pub fn modal_submit_action_label(mut self, label: impl Into<String>) -> Self {
        self.modal_submit_label = Some(label.into());
        self
    }

    #[must_use]
    /// The cancel button's label.
    pub fn modal_cancel_action_label(mut self, label: impl Into<String>) -> Self {
        self.modal_cancel_label = Some(label.into());
        self
    }

    #[must_use]
    /// An icon above the modal's heading.
    pub fn modal_icon(mut self, icon: impl Into<String>) -> Self {
        self.modal_icon = Some(icon.into());
        self
    }

    #[must_use]
    /// The modal icon's colour (default: the action's).
    pub fn modal_icon_color(mut self, color: impl Into<String>) -> Self {
        self.modal_icon_color = Some(color.into());
        self
    }

    /// `xs` … `7xl`, `screen`, or a CSS width.
    #[must_use]
    pub fn modal_width(mut self, width: impl Into<String>) -> Self {
        self.modal_width = Some(width.into());
        self
    }

    /// A panel sliding in from the side.
    #[must_use]
    pub fn slide_over(mut self) -> Self {
        self.slide_over = true;
        self
    }

    /// The slide-over enters from the start side.
    #[must_use]
    pub fn slide_over_from_start(mut self) -> Self {
        self.slide_over_start = true;
        self
    }

    /// `start`, `center`, `end`: heading and footer.
    #[must_use]
    pub fn modal_alignment(mut self, alignment: impl Into<String>) -> Self {
        self.modal_alignment = Some(alignment.into());
        self
    }

    /// `start`, `center`, `end`, `between`: the footer buttons only.
    #[must_use]
    pub fn modal_footer_actions_alignment(mut self, alignment: impl Into<String>) -> Self {
        self.footer_actions_alignment = Some(alignment.into());
        self
    }

    #[must_use]
    /// The heading stays visible while the modal scrolls.
    pub fn sticky_modal_header(mut self) -> Self {
        self.sticky_header = true;
        self
    }

    #[must_use]
    /// The footer stays visible while the modal scrolls.
    pub fn sticky_modal_footer(mut self) -> Self {
        self.sticky_footer = true;
        self
    }

    /// No backdrop: the page stays usable; closes only with its buttons or Escape.
    #[must_use]
    pub fn modal_click_through(mut self) -> Self {
        self.click_through = true;
        self
    }

    #[must_use]
    /// HTML attributes of the modal window (`class` is merged).
    pub fn extra_modal_window_attributes(mut self, attributes: Value) -> Self {
        if let Value::Object(attributes) = attributes {
            crate::html::merge_attributes(&mut self.window_attributes, attributes);
        }
        self
    }

    #[must_use]
    /// HTML attributes of the backdrop.
    pub fn extra_modal_overlay_attributes(mut self, attributes: Value) -> Self {
        if let Value::Object(attributes) = attributes {
            crate::html::merge_attributes(&mut self.overlay_attributes, attributes);
        }
        self
    }

    #[must_use]
    /// Whether the modal's first field gets the focus.
    pub fn modal_autofocus(mut self, autofocus: bool) -> Self {
        self.modal_autofocus = autofocus;
        self
    }

    #[must_use]
    /// Whether clicking the backdrop closes the modal.
    pub fn close_modal_by_clicking_away(mut self, condition: bool) -> Self {
        self.close_by_clicking_away = condition;
        self
    }

    #[must_use]
    /// Whether Escape closes the modal.
    pub fn close_modal_by_escaping(mut self, condition: bool) -> Self {
        self.close_by_escaping = condition;
        self
    }

    #[must_use]
    /// Whether the modal has a close button.
    pub fn modal_close_button(mut self, condition: bool) -> Self {
        self.close_button = condition;
        self
    }

    /// `false` removes the submit button.
    #[must_use]
    pub fn modal_submit_action(mut self, shown: bool) -> Self {
        self.submit_action = if shown { FooterButton::Shown } else { FooterButton::Hidden };
        self
    }

    /// Changes the submit button: `modal_submit_action_using(|button| button.label("Send"))`.
    #[must_use]
    pub fn modal_submit_action_using(mut self, modify: impl Fn(Action) -> Action + Send + Sync + 'static) -> Self {
        self.submit_action = FooterButton::Modified(Arc::new(modify));
        self
    }

    /// `false` removes the cancel button.
    #[must_use]
    pub fn modal_cancel_action(mut self, shown: bool) -> Self {
        self.cancel_action = if shown { FooterButton::Shown } else { FooterButton::Hidden };
        self
    }

    #[must_use]
    /// Changes the cancel button: `modal_cancel_action_using(|button| button.label("Close"))`.
    pub fn modal_cancel_action_using(mut self, modify: impl Fn(Action) -> Action + Send + Sync + 'static) -> Self {
        self.cancel_action = FooterButton::Modified(Arc::new(modify));
        self
    }

    /// Runs straight away, without the modal; a form runs with its filled state.
    #[must_use]
    pub fn modal_hidden(mut self) -> Self {
        self.modal_hidden = true;
        self
    }

    /// Asks before closing the modal while its form has unsaved changes.
    #[must_use]
    pub fn unsaved_changes_alert(mut self, condition: bool) -> Self {
        self.unsaved_changes_alert = Some(condition);
        self
    }

    /// Read-only components above the form.
    #[must_use]
    pub fn modal_content(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.modal_content.push(ModalContent::Components(Arc::new(components)));
        self
    }

    /// A frontend component above the form, with props.
    #[must_use]
    pub fn modal_content_view(mut self, component: impl Into<String>, props: Map<String, Value>) -> Self {
        self.modal_content.push(ModalContent::View(component.into(), props));
        self
    }

    /// Trusted HTML above the form.
    #[must_use]
    pub fn modal_content_html(mut self, html: impl Into<String>) -> Self {
        self.modal_content.push(ModalContent::Html(html.into()));
        self
    }

    /// Read-only components below the form.
    #[must_use]
    pub fn modal_content_footer(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.modal_content_footer.push(ModalContent::Components(Arc::new(components)));
        self
    }

    /// A frontend component below the form.
    #[must_use]
    pub fn modal_content_footer_view(mut self, component: impl Into<String>, props: Map<String, Value>) -> Self {
        self.modal_content_footer.push(ModalContent::View(component.into(), props));
        self
    }

    /// Trusted HTML below the form.
    #[must_use]
    pub fn modal_content_footer_html(mut self, html: impl Into<String>) -> Self {
        self.modal_content_footer.push(ModalContent::Html(html.into()));
        self
    }

    /// More buttons in the modal's footer (links, nested actions, modal submit buttons).
    #[must_use]
    pub fn extra_modal_footer_actions(mut self, actions: impl IntoIterator<Item = impl Into<ActionItem>>) -> Self {
        self.extra_footer_actions = actions.into_iter().map(Into::into).collect();
        self
    }

    /// Actions that run inside this action's modal (`parent>child`), without a button of
    /// their own in the footer.
    #[must_use]
    pub fn register_modal_actions(mut self, actions: impl IntoIterator<Item = Action>) -> Self {
        self.modal_actions = actions.into_iter().collect();
        self
    }

    /// A footer button that submits this modal's form, running this action with `arguments`.
    pub fn make_modal_submit_action(&self, name: impl Into<String>, arguments: Value) -> Action {
        let mut action = Action::make(name).arguments(arguments).submits_modal();
        action.color = self.color.clone();
        action
    }

    /// Running this nested action closes its parents' modals: `true`, or the name of the
    /// outermost one to close.
    #[must_use]
    pub fn cancel_parent_actions(mut self) -> Self {
        self.cancel_parent_actions = Some(json!(true));
        self
    }

    /// Closes the parents up to the one named.
    #[must_use]
    pub fn cancel_parent_actions_up_to(mut self, name: impl Into<String>) -> Self {
        self.cancel_parent_actions = Some(json!(name.into()));
        self
    }

    /// Closing this nested action's modal closes its parents too.
    #[must_use]
    pub fn cancel_parent_actions_on_close(mut self) -> Self {
        self.cancel_parent_actions_on_close = Some(json!(true));
        self
    }

    /// The modal opens over its parents instead of hiding them.
    #[must_use]
    pub fn overlay_parent_actions(mut self) -> Self {
        self.overlay_parent_actions = true;
        self
    }

    // ------------------------------------------------------------ form

    /// A form in the modal: its validated data reaches the handler as `call.data`.
    #[must_use]
    pub fn form(mut self, components: Vec<Box<dyn Component>>) -> Self {
        self.form = Some(FormSource::Fixed(Arc::new(Form::new().schema(components))));
        self
    }

    /// The modal form, built for the context (per record).
    #[must_use]
    pub fn form_using(mut self, form: impl Fn(&ActionContext) -> Form + Send + Sync + 'static) -> Self {
        self.form = Some(FormSource::Using(Arc::new(form)));
        self
    }

    /// `schema()`: the same as [`Action::form`].
    #[must_use]
    pub fn schema(self, components: Vec<Box<dyn Component>>) -> Self {
        self.form(components)
    }

    /// The form's state when the modal opens.
    #[must_use]
    pub fn fill_form(mut self, data: Value) -> Self {
        let data = data.as_object().cloned().unwrap_or_default();
        self.fill_form = Some(Arc::new(move |_| data.clone()));
        self
    }

    /// The form's state per record: `fill_form_using(|context| …)`.
    #[must_use]
    pub fn fill_form_using(mut self, fill: impl Fn(&ActionContext) -> Map<String, Value> + Send + Sync + 'static) -> Self {
        self.fill_form = Some(Arc::new(fill));
        self
    }

    /// Changes the record's attributes before they fill the form.
    #[must_use]
    pub fn mutate_record_data_using(mut self, mutate: impl Fn(Map<String, Value>) -> Map<String, Value> + Send + Sync + 'static) -> Self {
        self.mutate_record_data = Some(Arc::new(mutate));
        self
    }

    /// Changes the validated data before the handler gets it.
    #[must_use]
    pub fn mutate_form_data_using(mut self, mutate: impl Fn(Map<String, Value>) -> Map<String, Value> + Send + Sync + 'static) -> Self {
        self.mutate_form_data = Some(Arc::new(mutate));
        self
    }

    /// A read-only form.
    #[must_use]
    pub fn disabled_form(mut self) -> Self {
        self.disabled_form = true;
        self
    }

    /// Runs when the modal opens: fill the form with `call.fill(…)`, or stop it opening with
    /// `Err(call.cancel())`.
    #[must_use]
    pub fn mount_using(mut self, hook: impl Fn(ActionCall) -> BoxFuture<'static, Result<(), Interrupt>> + Send + Sync + 'static) -> Self {
        self.mount_using = Some(Arc::new(hook));
        self
    }

    // ------------------------------------------------------------ behaviour

    /// Runs on the server: `action(|call| Box::pin(async move { … Ok(ActionOutcome::default()) }))`.
    #[must_use]
    pub fn action(mut self, handler: impl Fn(ActionCall) -> BoxFuture<'static, ActionResult> + Send + Sync + 'static) -> Self {
        self.handler = Some(Arc::new(handler));
        self
    }

    /// The handler, if the action runs on the server.
    pub fn handler(&self) -> Option<&Handler> {
        self.handler.as_ref()
    }

    /// Runs before the handler.
    #[must_use]
    pub fn before(mut self, hook: impl Fn(ActionCall) -> BoxFuture<'static, Result<(), Interrupt>> + Send + Sync + 'static) -> Self {
        self.before.push(Arc::new(hook));
        self
    }

    /// Runs after the handler.
    #[must_use]
    pub fn after(mut self, hook: impl Fn(ActionCall) -> BoxFuture<'static, Result<(), Interrupt>> + Send + Sync + 'static) -> Self {
        self.after.push(Arc::new(hook));
        self
    }

    /// Runs before the modal form is validated.
    #[must_use]
    pub fn before_form_validated(mut self, hook: impl Fn(ActionCall) -> BoxFuture<'static, Result<(), Interrupt>> + Send + Sync + 'static) -> Self {
        self.before_form_validated.push(Arc::new(hook));
        self
    }

    /// Runs after the modal form is validated.
    #[must_use]
    pub fn after_form_validated(mut self, hook: impl Fn(ActionCall) -> BoxFuture<'static, Result<(), Interrupt>> + Send + Sync + 'static) -> Self {
        self.after_form_validated.push(Arc::new(hook));
        self
    }

    /// Arguments the handler reads as `call.arguments` (a footer button's, `replaceMountedAction`'s).
    #[must_use]
    pub fn arguments(mut self, arguments: Value) -> Self {
        self.arguments = arguments.as_object().cloned().unwrap_or_default();
        self
    }

    /// Where the browser goes after the action ran: a path on this site (`/admin/posts`) or a
    /// URL on the request's host. Any other URL (another host, `//host`, `javascript:`, a
    /// path without a leading `/`) is ignored, as if none had been set: the browser goes
    /// back. For another site use [`Action::success_redirect_url_external`].
    #[must_use]
    pub fn success_redirect_url(mut self, url: impl Into<Prop<Option<String>>>) -> Self {
        self.success_redirect_url = Some(url.into());
        self.success_redirect_rule = RedirectRule::SameHost;
        self
    }

    /// PHP's `successRedirectUrl($url, external: true)`: like
    /// [`success_redirect_url`](Action::success_redirect_url), but the URL may be an `http(s)`
    /// URL on any host (a payment page). The browser loads it in full. Other schemes, user
    /// info and `//host` URLs are still ignored.
    #[must_use]
    pub fn success_redirect_url_external(mut self, url: impl Into<Prop<Option<String>>>) -> Self {
        self.success_redirect_url = Some(url.into());
        self.success_redirect_rule = RedirectRule::External;
        self
    }

    /// A success URL the crate builds itself (a prebuilt action's resource page), which PHP
    /// doesn't check either.
    #[must_use]
    pub(crate) fn framework_redirect_url(mut self, url: impl Into<Prop<Option<String>>>) -> Self {
        self.success_redirect_url = Some(url.into());
        self.success_redirect_rule = RedirectRule::Framework;
        self
    }

    /// `false` keeps the modal open after the action ran.
    #[must_use]
    pub fn close_modal(mut self, condition: bool) -> Self {
        self.close_modal = condition;
        self
    }

    /// Sent after the action ran, unless the handler sent a notification itself.
    #[must_use]
    pub fn success_notification(mut self, notification: Notification) -> Self {
        self.success_notification = Some(notification);
        self
    }

    #[must_use]
    /// The title of the success toast.
    pub fn success_notification_title(mut self, title: impl Into<String>) -> Self {
        self.success_notification_title = Some(title.into());
        self
    }

    /// Sent by [`ActionCall::send_failure_notification`].
    #[must_use]
    pub fn failure_notification(mut self, notification: Notification) -> Self {
        self.failure_notification = Some(notification);
        self
    }

    #[must_use]
    /// The title of the failure toast.
    pub fn failure_notification_title(mut self, title: impl Into<String>) -> Self {
        self.failure_notification_title = Some(title.into());
        self
    }

    /// At most `max_attempts` runs per user every `decay_seconds` (default 60).
    #[must_use]
    pub fn rate_limit(mut self, max_attempts: u32, decay_seconds: u64) -> Self {
        self.rate_limit = (max_attempts > 0).then_some((max_attempts, decay_seconds.max(1)));
        self
    }

    #[must_use]
    /// The title of the toast shown when the rate limit refuses a run.
    pub fn rate_limited_notification_title(mut self, title: impl Into<String>) -> Self {
        self.rate_limited_notification_title = Some(title.into());
        self
    }

    /// The user types their password in the modal; a correct one is remembered for
    /// `remember_for_minutes` (default: 3 hours, Laravel's `auth.password_timeout`).
    #[must_use]
    pub fn requires_password_confirmation(mut self, remember_for_minutes: Option<u64>) -> Self {
        self.password_confirmation = Some(remember_for_minutes);
        self
    }

    // ------------------------------------------------------------ bulk actions

    /// A bulk action: runs on the selected table rows (`call.records`).
    #[must_use]
    pub fn bulk(mut self) -> Self {
        self.bulk = true;
        self
    }

    /// Whether the action runs on selected table rows.
    pub fn is_bulk(&self) -> bool {
        self.bulk
    }

    /// `false` keeps the rows selected after the action ran.
    #[must_use]
    pub fn deselect_records_after_completion(mut self, condition: bool) -> Self {
        self.deselect_records_after_completion = condition;
        self
    }

    // ------------------------------------------------------------ CreateAction

    /// `false` removes "Create & create another".
    #[must_use]
    pub fn create_another(mut self, condition: bool) -> Self {
        if let Some(create_another) = &mut self.create_another {
            create_another.enabled = condition;
        }
        self
    }

    /// Changes the "Create & create another" button.
    #[must_use]
    pub fn create_another_action(mut self, modify: impl Fn(Action) -> Action + Send + Sync + 'static) -> Self {
        if let Some(create_another) = &mut self.create_another {
            create_another.modify = Some(Arc::new(modify));
        }
        self
    }

    /// Fields that keep their values when creating another (`true`: all).
    #[must_use]
    pub fn preserve_form_data_when_creating_another(mut self, fields: Value) -> Self {
        if let Some(create_another) = &mut self.create_another {
            create_another.preserve = Some(fields);
        }
        self
    }

    // ------------------------------------------------------------ resolution

    /// The label for a context.
    pub fn label_for(&self, context: &ActionContext) -> String {
        self.label.as_ref().map_or_else(|| label_from_name(&self.name), |label| label.get(context))
    }

    /// The label, when it does not depend on the record.
    pub fn label_text(&self) -> String {
        match &self.label {
            Some(Prop::Value(label)) => label.clone(),
            _ => label_from_name(&self.name),
        }
    }

    /// The colour.
    pub fn get_color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// The icon, with aliases resolved.
    pub fn get_icon(&self) -> Option<String> {
        self.icon.as_deref().map(resolve_icon)
    }

    /// The URL, when it does not depend on the record.
    pub fn static_url(&self) -> Option<String> {
        match &self.url {
            Some(Prop::Value(url)) => url.as_deref().and_then(sanitize_url),
            _ => None,
        }
    }

    /// Whether the URL opens in a new tab.
    pub fn opens_url_in_new_tab(&self) -> bool {
        self.open_url_in_new_tab
    }

    /// Whether the action has a form (its own, or the owner's for prebuilt modals).
    pub fn has_form(&self, context: &ActionContext) -> bool {
        self.resolve_form(context).is_some()
    }

    /// The form of the modal for a context.
    pub(crate) fn resolve_form(&self, context: &ActionContext) -> Option<Arc<Form>> {
        let form = match &self.form {
            Some(FormSource::Fixed(form)) => Some(form.clone()),
            Some(FormSource::Using(build)) => Some(Arc::new(build(context))),
            None => self.owner_form(context),
        };

        form.filter(|form| !form.components.is_empty())
    }

    /// Loads the options of the modal form's relationship fields from the owner's data source.
    pub(crate) async fn load_form_options(form: &Form, context: &ActionContext) -> laravel::Result<()> {
        match &context.owner {
            Some(owner) => form.load_options(owner.source.as_ref(), &context.scope).await,
            None => Ok(()),
        }
    }

    /// Prebuilt Create/Edit/View actions use the owner's form when the owner has no page.
    fn owner_form(&self, context: &ActionContext) -> Option<Arc<Form>> {
        let page = match self.prebuilt? {
            Prebuilt::Create => "create",
            Prebuilt::Edit => "edit",
            Prebuilt::View => "view",
            _ => return None,
        };
        let owner = context.owner.as_ref()?;

        if page != "create" && context.record.is_none() {
            return None;
        }

        if owner.page_url(page, context.record.as_ref()).is_some() {
            return None;
        }

        owner.form.as_ref().map(|form| Arc::new(form(&context.scope)))
    }

    fn has_own_form(&self) -> bool {
        self.form.is_some()
    }

    /// The URL for a context (unsafe URLs are dropped).
    pub fn url_for(&self, context: &ActionContext) -> Option<String> {
        let url = match self.prebuilt {
            _ if self.url.is_some() => self.url.as_ref().and_then(|url| url.get(context)),
            Some(Prebuilt::Create) if !self.has_own_form() => context.owner.as_ref().and_then(|owner| owner.page_url("create", None)),
            Some(Prebuilt::Edit) if !self.has_own_form() => context.record.as_ref().and_then(|record| context.owner.as_ref()?.page_url("edit", Some(record))),
            Some(Prebuilt::View) if !self.has_own_form() && self.modal_content.is_empty() => context.record.as_ref().and_then(|record| context.owner.as_ref()?.page_url("view", Some(record))),
            _ => None,
        };

        url.as_deref().and_then(sanitize_url)
    }

    /// Whether running needs a confirmation.
    pub fn requires_confirmation_for(&self, context: &ActionContext) -> bool {
        self.requires_confirmation.get(context)
    }

    /// Whether a password must be typed (not remembered from an earlier confirmation).
    pub(crate) fn has_password_confirmation(&self) -> bool {
        self.password_confirmation.is_some()
    }

    /// Whether clicking opens a modal.
    pub fn has_modal(&self, context: &ActionContext) -> bool {
        if self.modal_hidden {
            return self.has_password_confirmation();
        }

        self.requires_confirmation_for(context) || self.has_form(context) || !self.modal_content.is_empty() || !self.modal_content_footer.is_empty() || self.has_password_confirmation()
    }

    /// Whether the user may use the action, as known when the page is built.
    pub fn is_authorized(&self, context: &ActionContext) -> bool {
        if self.authorize.as_ref().is_some_and(|authorize| !authorize.get(context)) {
            return false;
        }

        match (self.ability, &context.owner) {
            (Some(ability), Some(owner)) => owner.allows(ability),
            _ => true,
        }
    }

    /// The message an unauthorised action shows.
    pub fn authorization_message_for(&self, context: &ActionContext) -> Option<String> {
        if self.is_authorized(context) {
            return None;
        }

        self.authorization_message.clone().filter(|message| !message.is_empty())
    }

    /// Unauthorised, but shown with a tooltip or a notification.
    pub fn is_unauthorized_but_visible(&self, context: &ActionContext) -> bool {
        !self.is_authorized(context) && (self.authorization_tooltip || self.authorization_notification) && self.authorization_message_for(context).is_some()
    }

    /// Unauthorised, and clicking shows the message as a notification.
    pub fn sends_authorization_notification(&self, context: &ActionContext) -> bool {
        self.is_unauthorized_but_visible(context) && !self.authorization_tooltip && self.authorization_notification
    }

    fn is_trashed(context: &ActionContext) -> bool {
        context.record.as_ref().and_then(|record| record.get("deleted_at")).is_some_and(|deleted_at| !deleted_at.is_null())
    }

    /// Whether the action is hidden for a context.
    pub fn is_hidden(&self, context: &ActionContext) -> bool {
        if self.hidden.get(context) || !self.visible.get(context) {
            return true;
        }

        let prebuilt_hidden = match self.prebuilt {
            Some(Prebuilt::Delete) => Self::is_trashed(context),
            Some(Prebuilt::Restore | Prebuilt::ForceDelete) => context.record.is_none() || !Self::is_trashed(context),
            Some(Prebuilt::Edit) => self.handler_is_default() && !self.has_modal(context) && self.extra_footer_actions.is_empty() && self.url_for(context).is_none(),
            _ => false,
        };

        if prebuilt_hidden && !self.bulk {
            return true;
        }

        !self.is_authorized(context) && !self.is_unauthorized_but_visible(context)
    }

    fn handler_is_default(&self) -> bool {
        true
    }

    /// The action is for this record (a custom page's action about one record).
    #[must_use]
    pub fn record(mut self, record: Record) -> Self {
        self.record = Some(record);
        self
    }

    /// The context with the action's own `record()`, if it has one.
    pub fn context_for(&self, context: &ActionContext) -> ActionContext {
        match &self.record {
            Some(record) => context.clone().with_record(Some(record.clone())),
            None => context.clone(),
        }
    }

    /// Whether it is shown for a context.
    pub fn is_visible(&self, context: &ActionContext) -> bool {
        !self.is_hidden(context)
    }

    /// Shown only for records (and users) the condition accepts.
    pub fn is_visible_for(&self, record: Option<&Record>, scope: &Scope) -> bool {
        self.is_visible(&ActionContext::new(scope.clone()).with_record(record.cloned()))
    }

    /// Disabled by `disabled()`, or unauthorised.
    pub fn is_disabled(&self, context: &ActionContext) -> bool {
        self.disabled.get(context) || !self.is_authorized(context)
    }

    /// Whether the action navigates instead of running.
    pub fn is_link(&self, context: &ActionContext) -> bool {
        self.url_for(context).is_some()
    }

    // ------------------------------------------------------------ serialisation

    /// The button in the schema contract (`Action::toSchema()`).
    pub fn to_schema(&self, context: &ActionContext) -> Value {
        if self.record.is_some() {
            return self.schema_in(&self.context_for(context));
        }

        self.schema_in(context)
    }

    fn schema_in(&self, context: &ActionContext) -> Value {
        let unauthorized = self.is_unauthorized_but_visible(context);
        let sends_notification = unauthorized && self.sends_authorization_notification(context);
        let url = if unauthorized { None } else { self.url_for(context) };
        let is_link = url.is_some();
        let posts_to_url = is_link && self.post_to_url;
        let client_side = !unauthorized && (self.submits_modal || self.opens_database_notifications);
        let label = self.label_for(context);
        let icon = self.get_icon();
        let mut object = Map::new();

        object.insert("type".into(), json!("Action"));
        object.insert("name".into(), json!(self.name));

        if !self.hidden_label {
            object.insert("label".into(), json!(label));
        }

        put(&mut object, "icon", icon.clone());

        if icon.is_some() {
            object.insert("iconPosition".into(), json!(if self.icon_after { "after" } else { "before" }));
        }

        put(&mut object, "color", self.color.clone());
        put(&mut object, "variant", if self.badge_trigger { Some("badge".to_owned()) } else { self.variant.clone() });
        put(&mut object, "outlined", self.outlined);
        put(&mut object, "size", self.size.clone());

        let badge = self.badge_value.clone().or_else(|| self.badge.as_ref().and_then(|badge| badge.get(context)).map(Value::String));

        if let Some(badge) = &badge {
            object.insert("badge".into(), badge.clone());
        }

        let badge_color = match &self.badge_color {
            Some(BadgeColor::Fixed(color)) => Some(color.clone()),
            Some(BadgeColor::Using(color)) => Some(color(badge.as_ref().unwrap_or(&Value::Null))),
            None => None,
        };
        put(&mut object, "badgeColor", badge_color);

        let tooltip = if unauthorized && !sends_notification {
            self.authorization_message_for(context)
        } else {
            self.tooltip.as_ref().and_then(|tooltip| tooltip.get(context)).or_else(|| self.hidden_label.then(|| label.clone()))
        };
        put(&mut object, "tooltip", tooltip);

        let disabled = if sends_notification { self.disabled.get(context) } else { self.is_disabled(context) };
        put(&mut object, "disabled", disabled);
        put(&mut object, "url", url.clone());

        if !unauthorized {
            put(&mut object, "openUrlInNewTab", self.open_url_in_new_tab);
        }

        put(&mut object, "postToUrl", posts_to_url);
        put(&mut object, "download", is_link && !posts_to_url && self.download);

        if !(is_link || sends_notification || client_side) {
            put(&mut object, "hasModal", self.has_modal(context));
        }

        if sends_notification || posts_to_url {
            object.insert("hasAction".into(), json!(true));
        } else if !(is_link || client_side) {
            put(&mut object, "hasAction", self.handler.is_some() || self.has_form(context));
        }

        if !self.hidden_label {
            put(&mut object, "labeledFrom", self.labeled_from.clone());
        }

        put(&mut object, "submitsModal", self.submits_modal && !unauthorized);

        if self.submits_modal {
            put(&mut object, "arguments", Value::Object(self.arguments.clone()));
        }

        put(&mut object, "opensDatabaseNotifications", client_side && !self.submits_modal);
        put(&mut object, "keyBindings", self.key_bindings.clone());

        if let Some(record) = &context.record {
            object.insert("record".into(), record.key.clone());
        }

        put(&mut object, "formId", self.form_id.clone());
        put(&mut object, "extraAttributes", Value::Object(self.extra_attributes.clone()));
        put(&mut object, "accessSelectedRecords", self.access_selected_records);

        Value::Object(object)
    }

    /// The button for a record (row actions) or none.
    pub fn schema_for(&self, record: Option<&Record>, scope: &Scope) -> Value {
        self.to_schema(&ActionContext::new(scope.clone()).with_record(record.cloned()))
    }

    // ------------------------------------------------------------ nested actions

    /// The actions that run inside this action's modal: its footer actions (groups
    /// flattened) and the registered ones.
    pub fn modal_actions(&self) -> Vec<Action> {
        let mut actions: Vec<Action> = Vec::new();

        for item in &self.extra_footer_actions {
            actions.extend(item.flat_actions().into_iter().cloned());
        }

        actions.extend(self.modal_actions.iter().cloned());

        actions
            .into_iter()
            .map(|mut action| {
                action.has_parent = true;
                action
            })
            .collect()
    }

    /// A modal action by name.
    pub fn modal_action(&self, name: &str) -> Option<Action> {
        self.modal_actions().into_iter().rev().find(|action| action.name == name)
    }
}

/// The confirmation modal of an action (the first port's options; the `modal_*` methods
/// cover these and more).
#[derive(Clone, Default)]
pub struct Modal {
    /// The heading.
    pub heading: Option<String>,
    /// The text under the heading.
    pub description: Option<String>,
    /// The submit button's label.
    pub submit_label: Option<String>,
    /// The modal's icon.
    pub icon: Option<String>,
}
