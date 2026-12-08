//! Running an action: authorisation, password confirmation, rate limiting, the modal form's
//! validation, the lifecycle hooks and the handler, as PHP's `Action::execute()` and the
//! action endpoint do. The result is a plain [`RunOutcome`] the endpoint turns into a
//! response, so the pipeline is tested without HTTP.

use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use super::action::{Action, Prebuilt};
use super::context::{ActionContext, ActionOwner};
use crate::notifications::{Notification, Notifications};
use crate::record::Record;
use crate::resource::Ability;
use crate::scope::Scope;
use crate::source::{BoxFuture, DataSource, ListQuery, Paginated};

/// A lifecycle hook (`before`, `after`, `mount_using`…).
pub type Hook = Arc<dyn Fn(ActionCall) -> BoxFuture<'static, Result<(), Interrupt>> + Send + Sync>;

/// Why an action stopped early.
#[derive(Debug)]
pub enum Interrupt {
    /// `halt()`: stop quietly; the modal stays open.
    Halt,
    /// `cancel()`: stop and close the modal.
    Cancel,
    /// Validation errors to show in the modal, keyed by field.
    Invalid(Map<String, Value>),
    /// Anything else: the request fails.
    Error(laravel::Error),
}

impl From<laravel::Error> for Interrupt {
    fn from(error: laravel::Error) -> Self {
        Self::Error(error)
    }
}

/// What a handler returns: an optional success toast title, a redirect, and the value JSON
/// requests get as `{result}`.
#[derive(Default, Debug)]
pub struct ActionOutcome {
    pub notification: Option<String>,
    pub redirect: Option<String>,
    pub result: Option<Value>,
}

impl ActionOutcome {
    /// Shows a success toast with the title.
    pub fn notify(title: impl Into<String>) -> Self {
        Self { notification: Some(title.into()), ..Self::default() }
    }

    #[must_use]
    pub fn redirect(mut self, url: impl Into<String>) -> Self {
        self.redirect = Some(url.into());
        self
    }

    /// The value a JSON request receives as `{result}`.
    pub fn result(value: impl Into<Value>) -> Self {
        Self { result: Some(value.into()), ..Self::default() }
    }
}

/// A file a handler sends: the browser downloads it.
#[derive(Clone, Debug)]
pub struct Download {
    pub name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
struct CallState {
    redirect: Option<String>,
    download: Option<Download>,
    replace: Option<(String, Map<String, Value>)>,
    fill: Option<Map<String, Value>>,
    failures: Vec<String>,
}

/// What a handler (and a hook) receives.
#[derive(Clone)]
pub struct ActionCall {
    /// The request's scope (user, operation, the page's record, the form state).
    pub scope: Scope,
    /// The record of a row action, or of the page.
    pub record: Option<Record>,
    /// The modal form's validated (and mutated) data; raw state in `before_form_validated`.
    pub data: Map<String, Value>,
    /// The owner's data source.
    pub source: Arc<dyn DataSource>,
    /// The action's arguments and the request's.
    pub arguments: Map<String, Value>,
    /// The selected rows of a bulk action.
    pub records: Vec<Record>,
    /// The parents' modal form state of a nested action, outermost first.
    pub mounted_data: Vec<Map<String, Value>>,
    /// The resource, table or relation manager the action belongs to.
    pub owner: Option<Arc<ActionOwner>>,
    /// Toasts for the next page.
    pub notifications: Notifications,
    action: Arc<Action>,
    state: Arc<Mutex<CallState>>,
}

impl ActionCall {
    /// A call for an action in a context (the endpoint and tests build these).
    pub(crate) fn new(action: Arc<Action>, context: &ActionContext, notifications: Notifications) -> Self {
        Self {
            scope: context.scope.clone(),
            record: context.record.clone(),
            data: Map::new(),
            source: context.owner.as_ref().map_or_else(|| Arc::new(NoSource) as Arc<dyn DataSource>, |owner| owner.source.clone()),
            arguments: context.arguments.clone(),
            records: Vec::new(),
            mounted_data: Vec::new(),
            owner: context.owner.clone(),
            notifications,
            action,
            state: Arc::new(Mutex::new(CallState::default())),
        }
    }

    fn with_state<T>(&self, change: impl FnOnce(&mut CallState) -> T) -> Option<T> {
        self.state.lock().ok().map(|mut state| change(&mut state))
    }

    /// Sends a toast.
    pub fn notify(&self, notification: Notification) {
        self.notifications.send(notification);
    }

    /// Goes to a URL after the action ran.
    pub fn redirect(&self, url: impl Into<String>) {
        let url = url.into();
        self.with_state(|state| state.redirect = Some(url));
    }

    /// Sends a file: the browser downloads it.
    pub fn download(&self, name: impl Into<String>, content_type: impl Into<String>, bytes: impl Into<Vec<u8>>) {
        let download = Download { name: name.into(), content_type: content_type.into(), bytes: bytes.into() };
        self.with_state(|state| state.download = Some(download));
    }

    /// Opens another action (a sibling) with arguments when this one finishes.
    pub fn replace_mounted_action(&self, name: impl Into<String>, arguments: Value) {
        let replacement = (name.into(), arguments.as_object().cloned().unwrap_or_default());
        self.with_state(|state| state.replace = Some(replacement));
    }

    /// Fills the modal form (in `mount_using`).
    pub fn fill(&self, data: Value) {
        let data = data.as_object().cloned().unwrap_or_default();
        self.with_state(|state| state.fill = Some(data));
    }

    /// `Err(call.halt())`: stops; the modal stays open.
    pub fn halt(&self) -> Interrupt {
        Interrupt::Halt
    }

    /// `Err(call.cancel())`: stops and closes the modal.
    pub fn cancel(&self) -> Interrupt {
        Interrupt::Cancel
    }

    /// Sends the action's success notification.
    pub fn send_success_notification(&self) {
        if let Some(notification) = success_notification(&self.action) {
            self.notify(notification);
        }
    }

    /// Sends the action's failure notification.
    pub fn send_failure_notification(&self) {
        let notification = self
            .action
            .failure_notification
            .clone()
            .or_else(|| self.action.failure_notification_title.clone().map(|title| Notification::make().danger().title(title)));

        if let Some(notification) = notification {
            self.notify(notification);
        }
    }

    /// A bulk action could not process a record: the toast says how many failed.
    pub fn report_bulk_processing_failure(&self, message: impl Into<String>) {
        let message = message.into();
        self.with_state(|state| state.failures.push(message));
    }

    /// The context the action runs in.
    pub fn context(&self) -> ActionContext {
        ActionContext { scope: self.scope.clone(), record: self.record.clone(), arguments: self.arguments.clone(), owner: self.owner.clone() }
    }
}

/// The data source of an action without an owner: every operation fails.
struct NoSource;

impl DataSource for NoSource {
    fn list(&self, _query: ListQuery) -> BoxFuture<'_, laravel::Result<Paginated>> {
        Box::pin(async { Err(laravel::abort(404)) })
    }

    fn find(&self, _key: Value, _with: Vec<String>) -> BoxFuture<'_, laravel::Result<Option<Record>>> {
        Box::pin(async { Ok(None) })
    }

    fn create(&self, _attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<Value>> {
        Box::pin(async { Err(laravel::abort(404)) })
    }

    fn update(&self, _key: Value, _attributes: Map<String, Value>) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async { Err(laravel::abort(404)) })
    }

    fn delete(&self, _key: Value) -> BoxFuture<'_, laravel::Result<()>> {
        Box::pin(async { Err(laravel::abort(404)) })
    }
}

/// The action's success toast: its notification, or one with its title.
pub(crate) fn success_notification(action: &Action) -> Option<Notification> {
    action
        .success_notification
        .clone()
        .or_else(|| action.success_notification_title.clone().map(|title| Notification::make().success().title(title)))
}

/// What the request asks: the modal form's data, the arguments, the password, the parents'
/// form state and the selected records.
#[derive(Default)]
pub struct RunRequest {
    pub data: Map<String, Value>,
    pub arguments: Map<String, Value>,
    pub password: Option<String>,
    pub mounted_data: Vec<Map<String, Value>>,
    pub records: Vec<Record>,
}

/// What the pipeline needs from the request: the session (password confirmation), the
/// user's password hash, a key for rate limits, and the toasts.
#[derive(Clone, Default)]
pub struct RunEnv {
    pub session: Option<laravel::session::Session>,
    pub password_hash: Option<String>,
    /// Identifies the user and the action's place (`panel|page|path|user`).
    pub rate_limit_key: String,
    pub notifications: Notifications,
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Success,
    Halted,
    Cancelled,
    /// The form (or the password) was invalid: `errors` says why.
    Invalid,
}

/// The result of running an action.
#[derive(Debug)]
pub struct RunOutcome {
    pub name: String,
    pub status: RunStatus,
    pub errors: Map<String, Value>,
    /// Where to go (the handler's own redirect or the success URL); `None`: back.
    pub redirect: Option<String>,
    /// The handler redirected itself (the page it lands on still gets the result).
    pub redirects_itself: bool,
    pub close_modal: bool,
    pub deselect_records: Option<bool>,
    pub cancel_parent_actions: Option<Value>,
    pub replace: Option<(String, Map<String, Value>)>,
    pub download: Option<Download>,
    pub result: Option<Value>,
}

impl RunOutcome {
    fn stopped(name: &str, status: RunStatus) -> Self {
        Self {
            name: name.to_owned(),
            status,
            errors: Map::new(),
            redirect: None,
            redirects_itself: false,
            close_modal: false,
            deselect_records: None,
            cancel_parent_actions: None,
            replace: None,
            download: None,
            result: None,
        }
    }

    fn invalid(name: &str, errors: Map<String, Value>) -> Self {
        Self { errors, ..Self::stopped(name, RunStatus::Invalid) }
    }

    /// The `alfakitAction` flash of the page the browser lands on (`None` when invalid).
    /// `replace` and `download` are the endpoint's resolved values.
    pub fn action_flash(&self, replace: Option<Value>, download: Option<String>) -> Option<Value> {
        let status = match self.status {
            RunStatus::Success => "success",
            RunStatus::Halted => "halted",
            RunStatus::Cancelled => "cancelled",
            RunStatus::Invalid => return None,
        };
        let mut flash = Map::new();

        flash.insert("name".into(), json!(self.name));
        flash.insert("status".into(), json!(status));

        if self.status == RunStatus::Success {
            flash.insert("closeModal".into(), json!(replace.is_some() || self.close_modal));

            if let Some(deselect) = self.deselect_records {
                flash.insert("deselectRecords".into(), json!(deselect));
            }

            if let Some(cancel) = &self.cancel_parent_actions {
                flash.insert("cancelParentActions".into(), cancel.clone());
            }

            if let Some(replace) = replace {
                flash.insert("replaceMountedAction".into(), replace);
            }

            if let Some(download) = download {
                flash.insert("download".into(), json!(download));
            }
        }

        Some(Value::Object(flash))
    }
}

/// The session key of the last password confirmation (Laravel's).
pub const PASSWORD_CONFIRMED_AT: &str = "auth.password_confirmed_at";

/// Laravel's default `auth.password_timeout`: three hours.
const DEFAULT_PASSWORD_TIMEOUT: u64 = 10_800;

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or_default()
}

/// Whether the action needs the password now (not confirmed recently enough).
pub fn is_password_confirmation_required(action: &Action, session: Option<&laravel::session::Session>) -> bool {
    let Some(minutes) = action.password_confirmation else { return false };
    let timeout = minutes.map_or(DEFAULT_PASSWORD_TIMEOUT, |minutes| minutes * 60);

    let Some(session) = session.filter(|_| timeout > 0) else { return true };
    let confirmed_at = session.get::<u64>(PASSWORD_CONFIRMED_AT).unwrap_or_default();

    unix_now().saturating_sub(confirmed_at) > timeout
}

fn password_error(message: &str) -> Map<String, Value> {
    let mut errors = Map::new();
    errors.insert(super::action::PASSWORD_CONFIRMATION_INPUT.into(), json!(message));
    errors
}

/// Checks the password of `requires_password_confirmation()`: errors, or `None` when fine.
async fn confirm_password(action: &Action, request: &RunRequest, env: &RunEnv) -> laravel::Result<Option<Map<String, Value>>> {
    if !is_password_confirmation_required(action, env.session.as_ref()) {
        return Ok(None);
    }

    let key = format!("alfakit-password-confirmation:{}", env.rate_limit_key);
    let limit = laravel::rate_limit::Limit::per_minute(5);

    if let Err(too_many) = laravel::rate_limit::check(&key, limit).await? {
        let seconds = too_many.retry_after().as_secs_f64().ceil() as u64;

        return Ok(Some(password_error(&format!("Too many attempts. Try again in {seconds} seconds."))));
    }

    let matches = match (request.password.as_deref().filter(|password| !password.is_empty()), env.password_hash.as_deref()) {
        (Some(password), Some(hash)) => laravel::hash::check(password, hash).await,
        _ => false,
    };

    if !matches {
        laravel::rate_limit::hit(&key, limit).await?;

        return Ok(Some(password_error("The password is incorrect.")));
    }

    laravel::rate_limit::clear(&key).await?;

    if let Some(session) = &env.session {
        session.put(PASSWORD_CONFIRMED_AT, unix_now());
    }

    Ok(None)
}

fn rate_limit_of(action: &Action) -> Option<laravel::rate_limit::Limit> {
    use laravel::time::ToSpan;

    action.rate_limit.map(|(max, seconds)| laravel::rate_limit::Limit::per(max, (seconds as i64).seconds()))
}

/// The modal form's state when it opens: `mount_using`, `fill_form`, the record (mutated by
/// `mutate_record_data_using`) or the fields' defaults. `Err` when `mount_using` stopped.
pub(crate) async fn mounted_state(action: &Arc<Action>, form: &crate::forms::Form, context: &ActionContext, notifications: &Notifications) -> Result<Map<String, Value>, Interrupt> {
    let defaults = form.default_state(&context.scope);

    if let Some(mount) = &action.mount_using {
        let call = ActionCall::new(action.clone(), context, notifications.clone());
        mount(call.clone()).await?;

        let filled = call.with_state(|state| state.fill.take()).flatten().unwrap_or_default();

        return Ok(merge(defaults, filled));
    }

    if let Some(fill) = &action.fill_form {
        return Ok(merge(defaults, fill(context)));
    }

    if let Some(record) = &context.record {
        let mut record = record.clone();

        if let Some(mutate) = &action.mutate_record_data {
            record.attributes = mutate(record.attributes);
        }

        return Ok(form.state_of(&record, &context.scope));
    }

    Ok(defaults)
}

fn merge(mut base: Map<String, Value>, over: Map<String, Value>) -> Map<String, Value> {
    for (key, value) in over {
        base.insert(key, value);
    }

    base
}

async fn run_hooks(hooks: &[Hook], call: &ActionCall) -> Result<(), Interrupt> {
    for hook in hooks {
        hook(call.clone()).await?;
    }

    Ok(())
}

/// Runs the last action of `chain` (the mounted actions, root first) in a context.
pub async fn execute(chain: &[Action], context: ActionContext, request: RunRequest, env: &RunEnv) -> laravel::Result<RunOutcome> {
    let Some(action) = chain.last() else { return Err(laravel::abort(404)) };
    let action = Arc::new(action.clone());
    let name = action.name.clone();
    let mut context = action.context_for(&context);

    let mut arguments = action.arguments.clone();
    arguments.extend(request.arguments.clone());
    context.arguments = arguments;

    if !action.is_authorized(&context) {
        if action.sends_authorization_notification(&context) {
            let message = action.authorization_message_for(&context).unwrap_or_default();
            env.notifications.send(Notification::make().danger().title(message));

            return Ok(RunOutcome::stopped(&name, RunStatus::Halted));
        }

        return Err(laravel::abort(403));
    }

    if action.is_hidden(&context) || action.is_disabled(&context) {
        return Err(laravel::abort(403));
    }

    if let (Some(ability), Some(can)) = (prebuilt_ability(&action), context.owner.as_ref().and_then(|owner| owner.can.clone())) {
        let mut scope = context.scope.clone();
        if let Some(record) = &context.record {
            scope = scope.with_record(record.clone());
        }

        if !can(ability, scope).await {
            return Err(laravel::abort(403));
        }
    }

    if let Some(errors) = confirm_password(&action, &request, env).await? {
        return Ok(RunOutcome::invalid(&name, errors));
    }

    let limit = rate_limit_of(&action);
    let limit_key = format!("alfakit-action:{}|{}", env.rate_limit_key, chain.iter().map(|action| action.name.as_str()).collect::<Vec<_>>().join(">"));

    if let Some(limit) = limit
        && let Err(too_many) = laravel::rate_limit::check(&limit_key, limit).await?
    {
        let seconds = (too_many.retry_after().as_secs_f64().ceil() as u64).max(1);
        let title = action.rate_limited_notification_title.clone().unwrap_or_else(|| "Too many attempts".into());
        let body = if seconds == 1 { "Please wait 1 second before trying again.".to_owned() } else { format!("Please wait {seconds} seconds before trying again.") };
        env.notifications.send(Notification::make().danger().title(title).body(body));

        return Ok(RunOutcome::stopped(&name, RunStatus::Halted));
    }

    let mut call = ActionCall::new(action.clone(), &context, env.notifications.clone());
    call.records = request.records;
    call.mounted_data = request.mounted_data;

    let has_modal = action.has_modal(&context);
    let form = action.resolve_form(&context);

    if let Some(form) = &form {
        let state = if has_modal {
            request.data.clone()
        } else {
            match mounted_state(&action, form, &context, &env.notifications).await {
                Ok(state) => state,
                Err(interrupt) => return interrupted(&name, interrupt),
            }
        };

        call.data = state.clone();
        call.scope = call.scope.clone().with_state(state.clone());

        if let Err(interrupt) = run_hooks(&action.before_form_validated, &call).await {
            return interrupted(&name, interrupt);
        }

        let validated = match form.validated(&state, &call.scope).await? {
            Ok(values) => values,
            Err(errors) => return Ok(RunOutcome::invalid(&name, errors)),
        };

        call.data = validated;

        if let Err(interrupt) = run_hooks(&action.after_form_validated, &call).await {
            return interrupted(&name, interrupt);
        }

        if let Some(mutate) = &action.mutate_form_data {
            call.data = mutate(std::mem::take(&mut call.data));
        }
    }

    if let Some(limit) = limit {
        laravel::rate_limit::hit(&limit_key, limit).await?;
    }

    let sent_before = env.notifications.count();
    let mut outcome = ActionOutcome::default();

    let ran: Result<(), Interrupt> = async {
        run_hooks(&action.before, &call).await?;

        if let Some(handler) = &action.handler {
            outcome = handler(call.clone()).await?;
        }

        run_hooks(&action.after, &call).await
    }
    .await;

    if let Err(interrupt) = ran {
        return interrupted(&name, interrupt);
    }

    let failures = call.with_state(|state| std::mem::take(&mut state.failures)).unwrap_or_default();

    if !failures.is_empty() {
        let total = call.records.len().max(failures.len());
        let failed = failures.len();
        let title = if failed == total {
            if total == 1 { "The record could not be processed.".to_owned() } else { format!("None of the {total} records could be processed.") }
        } else {
            format!("{failed} of {total} records could not be processed.")
        };
        let mut notification = Notification::make().warning().title(title);

        if let Some(message) = failures.first() {
            notification = notification.body(message.clone());
        }

        env.notifications.send(notification);
    }

    if env.notifications.count() == sent_before {
        if let Some(title) = outcome.notification.take() {
            env.notifications.send(Notification::make().success().title(title));
        } else if let Some(notification) = success_notification(&action) {
            env.notifications.send(notification);
        }
    }

    let (own_redirect, download, replace) = call
        .with_state(|state| (state.redirect.take(), state.download.take(), state.replace.take()))
        .unwrap_or_default();
    let redirects_itself = own_redirect.is_some() && download.is_none();
    let creating_another = action.prebuilt == Some(Prebuilt::Create)
        && context.arguments.get("another").is_some_and(|another| another.as_bool().unwrap_or(false) || another == &json!(1))
        && form.is_some()
        && action.create_another.as_ref().is_some_and(|create_another| create_another.enabled);

    let redirect = if creating_another {
        None
    } else {
        own_redirect.or_else(|| action.success_redirect_url.as_ref().and_then(|url| url.get(&context))).or(outcome.redirect)
    };

    Ok(RunOutcome {
        name,
        status: RunStatus::Success,
        errors: Map::new(),
        redirect,
        redirects_itself,
        close_modal: !creating_another && action.close_modal,
        deselect_records: action.bulk.then_some(action.deselect_records_after_completion),
        cancel_parent_actions: if action.has_parent { action.cancel_parent_actions.clone() } else { None },
        replace,
        download,
        result: outcome.result,
    })
}

fn interrupted(name: &str, interrupt: Interrupt) -> laravel::Result<RunOutcome> {
    match interrupt {
        Interrupt::Halt => Ok(RunOutcome::stopped(name, RunStatus::Halted)),
        Interrupt::Cancel => Ok(RunOutcome::stopped(name, RunStatus::Cancelled)),
        Interrupt::Invalid(errors) => Ok(RunOutcome::invalid(name, errors)),
        Interrupt::Error(error) => Err(error),
    }
}

/// The resource ability a prebuilt action checks before running.
fn prebuilt_ability(action: &Action) -> Option<Ability> {
    action.ability
}
