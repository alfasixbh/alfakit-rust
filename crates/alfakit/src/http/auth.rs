//! The authentication pages' routes and form actions: login, registration, password reset,
//! profile and logout.

use std::sync::Arc;

use laravel::auth::{Auth, Passwords};
use laravel::axum::Extension;
use laravel::axum::extract::Query as RawQuery;
use laravel::hash::Password;
use laravel::http::{IntoResponse, Redirect, Response};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::{DatabaseRules, Rule};
use serde_json::{Map, Value, json};

use super::middleware::{INTENDED, PanelAuthenticate};
use super::{back_with_errors, finish, render, user_key};
use crate::actions::ActionOutcome;
use crate::auth::{LOGIN, PROFILE, ProfileUpdate, REGISTER, REQUEST_PASSWORD_RESET, RESET_PASSWORD, Registration};
use crate::i18n::Translator;
use crate::panel::{HasPanelUser, Panel, Visit};
use crate::token::Context;
use crate::validation::FieldRules;

pub(super) fn routes<U: HasPanelUser>(route: &mut Router, panel: &Arc<Panel<U>>) {
    let p = panel.clone();
    route.post("/logout", move |auth: Auth<U>| {
        let p = p.clone();
        async move { super::logout(&p, auth).await }
    });

    if panel.auth.login {
        let p = panel.clone();
        route.get(&format!("/{}", panel.auth.login_slug), move |Extension(visit): Extension<Visit>, session: Session| {
            let p = p.clone();
            async move { guest_page(&p, &visit, &session, LOGIN, |panel, t| panel.login_page(t)).await }
        });
    }

    if panel.auth.registration.is_some() {
        let p = panel.clone();
        route.get("/register", move |Extension(visit): Extension<Visit>, session: Session| {
            let p = p.clone();
            async move { guest_page(&p, &visit, &session, REGISTER, |panel, t| panel.register_page(t)).await }
        });
    }

    if panel.auth.password_reset.is_some() {
        let p = panel.clone();
        route.get("/password-reset/request", move |Extension(visit): Extension<Visit>, session: Session| {
            let p = p.clone();
            async move { guest_page(&p, &visit, &session, REQUEST_PASSWORD_RESET, |panel, t| panel.request_password_reset_page(t)).await }
        });

        let p = panel.clone();
        route.get("/password-reset/reset", move |Extension(visit): Extension<Visit>, session: Session, RawQuery(query): RawQuery<std::collections::HashMap<String, String>>| {
            let p = p.clone();
            async move {
                let token = query.get("token").cloned();
                let email = query.get("email").cloned();

                guest_page(&p, &visit, &session, RESET_PASSWORD, move |panel, t| panel.reset_password_page(t, token.as_deref(), email.as_deref())).await
            }
        });
    }

    if panel.auth.profile.is_some() {
        let p = panel.clone();
        route.middleware(PanelAuthenticate { login: panel.login_page_url() }).group(|route| {
            route.get("/profile", move |Extension(visit): Extension<Visit>, session: Session| {
                let p = p.clone();
                async move {
                    let user = visit.user.clone().or_abort(401)?;
                    let mut page = p.profile_page(&visit.translator(), &user);
                    page["token"] = json!(Context::new(&p.id, None, PROFILE, Some(user.key.clone()), user.key.clone()).seal()?);

                    render(&p, &session, &visit, page).await
                }
            });
        });
    }
}

/// A guest page: signed-in users go to the panel instead.
async fn guest_page<U: HasPanelUser>(panel: &Panel<U>, visit: &Visit, session: &Session, class: &str, build: impl FnOnce(&Panel<U>, &crate::i18n::Translator) -> Value) -> laravel::Result<Response> {
    if visit.user.is_some() {
        return Ok(Redirect::to(panel.url("")).into_response());
    }

    let mut page = build(panel, &visit.translator());
    page["token"] = json!(Context::new(&panel.id, None, class, None, user_key(visit)).seal()?);

    render(panel, session, visit, page).await
}

fn text(data: &Map<String, Value>, key: &str) -> String {
    data.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

/// Validates `data` with Laravel's rules; errors keyed by field, in the request's language.
/// Each field is `(name, label key, rules)`: messages name it by its label, as PHP's pages
/// label their fields (`auth.register.email`, "email address").
async fn check(t: &Translator, data: &Map<String, Value>, fields: Vec<(&str, &str, Vec<Rule>)>) -> laravel::Result<Result<(), Map<String, Value>>> {
    let fields = fields
        .into_iter()
        .map(|(name, label, rules)| {
            let mut field = FieldRules::new();
            field.rules = rules;
            field.label = Some(t.t(label, &[]));
            (name.to_owned(), field)
        })
        .collect();

    crate::validation::validate_in(t, data, fields).await
}

fn one_error(field: &str, message: String) -> Map<String, Value> {
    let mut errors = Map::new();
    errors.insert(field.to_owned(), Value::String(message));
    errors
}

/// Laravel's message for a wrong reset link (PHP takes it from Laravel's `passwords.token`,
/// which AlfaKit's language files don't have).
const INVALID_RESET_TOKEN: &str = "This password reset token is invalid.";

/// Runs an authentication page's form action.
#[allow(clippy::too_many_arguments)]
pub(super) async fn action<U: HasPanelUser>(
    panel: &Arc<Panel<U>>,
    auth: Auth<U>,
    visit: &Visit,
    ip: Option<std::net::IpAddr>,
    session: &Session,
    inertia: &Inertia,
    passwords: Result<Passwords<U>, laravel::Error>,
    page: &str,
    name: &str,
    data: Map<String, Value>,
) -> laravel::Result<Response> {
    let t = visit.translator();

    match (page, name) {
        (LOGIN, "authenticate") if panel.auth.login => {
            if let Err(errors) = check(&t, &data, vec![("email", "auth.login.email", vec![Rule::required(), Rule::email()]), ("password", "auth.login.password", vec![Rule::required()])]).await? {
                return Ok(back_with_errors(session, inertia, errors));
            }

            let email = text(&data, "email");
            // Five failed attempts per panel, email and client address lock the form until a
            // minute after the first, as PHP's RateLimiter does (`email|ip`): wrong passwords
            // typed elsewhere don't lock the account's owner out.
            let ip = ip.map(|ip| ip.to_string()).unwrap_or_default();
            let throttle = format!("alfakit:{}:login:{}|{ip}", panel.id, email.to_lowercase());

            if let Some(seconds) = crate::throttle::too_many(&throttle, 5).await? {
                return Ok(back_with_errors(session, inertia, one_error("email", t.t("auth.login.throttled", &[("seconds", &seconds.to_string())]))));
            }

            let password = Password::from(data.get("password").and_then(Value::as_str).unwrap_or_default().to_owned());
            let Some(user) = auth.validate(&email, &password).await? else {
                crate::throttle::hit(&throttle, 60).await?;

                return Ok(back_with_errors(session, inertia, one_error("email", t.t("auth.login.failed", &[]))));
            };

            crate::throttle::clear(&throttle).await?;
            let remember = data.get("remember").and_then(Value::as_bool).unwrap_or(false);

            auth.login(&user).remember(remember).await?;

            let target = session.pull::<String>(INTENDED).unwrap_or_else(|| panel.url(""));

            Ok(finish(inertia, name, ActionOutcome::default().redirect(target)))
        }
        (REGISTER, "register") => {
            let create = panel.auth.registration.clone().or_abort(404)?;
            let rules = vec![
                ("name", "auth.register.name", vec![Rule::required(), Rule::string(), Rule::max_length(255)]),
                ("email", "auth.register.email", vec![Rule::required(), Rule::email(), Rule::max_length(255), Rule::unique_in::<String>(panel.auth.users_table.clone(), "email").into()]),
                ("password", "auth.register.password", vec![Rule::required(), Rule::min_length(8), Rule::confirmed()]),
            ];

            if let Err(errors) = check(&t, &data, rules).await? {
                return Ok(back_with_errors(session, inertia, errors));
            }

            let user =
                create(Registration { name: text(&data, "name"), email: text(&data, "email"), password: Password::from(data.get("password").and_then(Value::as_str).unwrap_or_default().to_owned()) })
                    .await?;

            auth.login(&user).await?;

            Ok(finish(inertia, name, ActionOutcome::default().redirect(panel.url(""))))
        }
        (REQUEST_PASSWORD_RESET, "request") => {
            let send = panel.auth.password_reset.clone().or_abort(404)?;

            if let Err(errors) = check(&t, &data, vec![("email", "auth.password_reset.request.email", vec![Rule::required(), Rule::email()])]).await? {
                return Ok(back_with_errors(session, inertia, errors));
            }

            // The email needs an absolute link: the application's URL (`APP_URL`) and the page.
            let reset_url = format!("{}{}", laravel::config().app.url.trim_end_matches('/'), panel.url("password-reset/reset"));

            send(passwords?, text(&data, "email"), reset_url).await?;

            Ok(finish(inertia, name, ActionOutcome::notify(t.t("auth.password_reset.request.sent", &[]))))
        }
        (RESET_PASSWORD, "reset") => {
            panel.auth.password_reset.as_ref().or_abort(404)?;

            let rules = vec![
                ("token", "token", vec![Rule::required()]),
                ("email", "auth.password_reset.reset.email", vec![Rule::required(), Rule::email()]),
                ("password", "auth.password_reset.reset.password", vec![Rule::required(), Rule::min_length(8), Rule::confirmed()]),
            ];

            if let Err(errors) = check(&t, &data, rules).await? {
                return Ok(back_with_errors(session, inertia, errors));
            }

            let password = Password::from(data.get("password").and_then(Value::as_str).unwrap_or_default().to_owned());

            let passwords = passwords?;
            let (email, token) = (text(&data, "email"), text(&data, "token"));

            // An invalid token goes back with the error on the form, not Laravel's error bag.
            if passwords.validate(&email, &token).await?.is_none() {
                return Ok(back_with_errors(session, inertia, one_error("email", INVALID_RESET_TOKEN.to_owned())));
            }

            passwords.reset(&email, &token, &password).await?;

            let login = panel.login_page_url().unwrap_or_else(|| panel.url(""));

            Ok(finish(inertia, name, ActionOutcome::notify(t.t("auth.password_reset.reset.done", &[])).redirect(login)))
        }
        (PROFILE, "save") => {
            let update = panel.auth.profile.clone().or_abort(404)?;
            let user = auth.user().await?.or_abort(401)?;
            let current = user.panel_user();
            let email = text(&data, "email");
            let new_password = data.get("password").and_then(Value::as_str).filter(|password| !password.is_empty()).map(str::to_owned);
            let mut rules = vec![
                ("name", "auth.profile.name", vec![Rule::required(), Rule::string(), Rule::max_length(255)]),
                (
                    "email",
                    "auth.profile.email",
                    vec![Rule::required(), Rule::email(), Rule::max_length(255), Rule::unique_in::<String>(panel.auth.users_table.clone(), "email").ignore(crate::source::to_db(&current.key)).into()],
                ),
            ];
            if new_password.is_some() {
                rules.push(("password", "auth.profile.password", vec![Rule::min_length(8), Rule::confirmed()]));
            }

            if let Err(errors) = check(&t, &data, rules).await? {
                return Ok(back_with_errors(session, inertia, errors));
            }

            // Changing the email or password needs the current password.
            if new_password.is_some() || email != current.email {
                let given = Password::from(data.get("current_password").and_then(Value::as_str).unwrap_or_default().to_owned());

                if !auth.check_password(&given).await? {
                    return Ok(back_with_errors(session, inertia, one_error("current_password", t.t("actions.password_confirmation.incorrect", &[]))));
                }
            }

            update(user, ProfileUpdate { name: text(&data, "name"), email }).await?;

            if let Some(password) = new_password {
                auth.update_password(&Password::from(password)).await?;
            }

            Ok(finish(inertia, name, ActionOutcome::notify(t.t("auth.profile.saved", &[])).redirect(panel.url("profile"))))
        }
        _ => Err(laravel::abort(404)),
    }
}
