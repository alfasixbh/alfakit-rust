//! The panel's own middleware: who and in which language ([`PanelVisit`]), the sign-in check
//! of pages for users ([`PanelAuthenticate`]), which sends guests to this panel's login, and the
//! CSRF check with the status the renderers expect for an expired page ([`PanelForgery`]), and
//! the flash data a redirect leaves for the next page ([`PreserveFlashData`]).

use std::sync::Arc;

use laravel::http::Next;
use laravel::http::middleware::{PreventRequestForgery, TokenMismatch};
use laravel::http::{IntoResponse, Json, Redirect, Request, Response, StatusCode};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::localization::SESSION_KEY;
use crate::panel::{HasPanelUser, Panel, Visit};

/// The session key Laravel Rust's `Redirect::intended` reads.
pub(crate) const INTENDED: &str = "url.intended";

/// The client's address (behind trusted proxies, the one they report), for the sign-in throttle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClientIp(pub std::net::IpAddr);

/// Finds the signed-in user and the request's language, and adds a [`Visit`] to the request.
pub struct PanelVisit<U: HasPanelUser> {
    pub panel: Arc<Panel<U>>,
}

impl<U: HasPanelUser> laravel::http::Middleware for PanelVisit<U> {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let user = request.user::<U>().await?.map(|user| user.panel_user());
        let session = request.session().ok().cloned();
        let picked = session.as_ref().and_then(|session| session.get::<String>(SESSION_KEY));
        let locale = self.panel.localization.resolve(picked.as_deref(), request.header("accept-language"));
        let visit = Visit { user, locale, path: request.path().to_owned(), csrf: session.map(|session| session.token()).unwrap_or_default() };

        let ip = ClientIp(request.ip());
        request.extensions_mut().insert(visit);
        request.extensions_mut().insert(ip);

        Ok(next.run(request).await)
    }
}

/// Lets signed-in users through. A guest is sent to the panel's sign-in page (a `GET` is
/// remembered for after signing in); a JSON request gets a `401`, and a panel without a
/// sign-in page a `403`.
pub struct PanelAuthenticate {
    pub login: Option<String>,
}

impl laravel::http::Middleware for PanelAuthenticate {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if request.extension::<Visit>().is_some_and(|visit| visit.user.is_some()) {
            return Ok(next.run(request).await);
        }

        if request.header("x-inertia").is_none() && request.wants_json() {
            return Ok((StatusCode::UNAUTHORIZED, Json(json!({ "message": "Unauthenticated." }))).into_response());
        }

        let Some(login) = &self.login else {
            return Err(laravel::abort(403));
        };

        if request.method() == laravel::http::Method::GET
            && let Ok(session) = request.session()
        {
            session.put(INTENDED, request.full_url());
        }

        Ok(Redirect::to(login.as_str()).into_response())
    }
}

/// The status the renderers reload an expired page on (`PAGE_EXPIRED_STATUS` in
/// `@alfakit/core`), as Laravel answers a CSRF token mismatch.
const PAGE_EXPIRED: u16 = 419;

/// Laravel Rust's CSRF check ([`PreventRequestForgery`]) for the panel's routes, answering a
/// token mismatch with `419` like Laravel instead of Laravel Rust's `403`: the renderers reload
/// the page on a `419` (a fresh token), while a `403` would show "not allowed". The panel's
/// routes opt out of the `web` group's own check and run this one in its place.
pub struct PanelForgery;

impl laravel::http::Middleware for PanelForgery {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        match PreventRequestForgery::new().handle(request, next).await {
            Err(error) if error.is::<TokenMismatch>() => {
                let status = StatusCode::from_u16(PAGE_EXPIRED).unwrap_or(StatusCode::FORBIDDEN);

                Ok((status, [("x-csrf-error", "token-mismatch")], Json(json!({ "message": "CSRF token mismatch." }))).into_response())
            }
            other => other,
        }
    }
}

/// Where Laravel Rust's Inertia adapter keeps flash data for the next page.
const INERTIA_FLASH: &str = "inertia.flash_data";

/// The flash data key of AlfaKit's toasts (the panel's `flashKey`).
const NOTIFICATIONS: &str = "alfakitNotifications";

/// How long the flash data of a redirect waits for its page.
const FLASH_SECONDS: i64 = 60;

/// Keeps the flash data of a redirect (the "Created" toast an action flashes) for the page it
/// leads to, when another request of the same session gets in between: PHP's
/// `PreserveFlashData`, for Laravel Rust's session.
///
/// The session is one stored blob and the last request to finish writes it. Two things can
/// lose a toast between an action's redirect and the page it leads to: a background request
/// (a lazy widget, a notification poll, select options) that started before the action and
/// finishes after it writes its older copy of the session over the action's, and a request
/// that is not a page (any internal endpoint) drops the flash data it didn't render. Laravel
/// Rust keeps its session store private, so the stored session can't be re-read before the
/// save, as PHP does. Instead, the flash data a redirect leaves is also kept in the cache
/// under the session's id for a minute, and the next full page visit puts back what the
/// session lost (toasts already in the session are not added twice).
pub struct PreserveFlashData;

impl PreserveFlashData {
    fn cache_key(session: &laravel::session::Session) -> String {
        format!("alfakit-flash:{}", session.id())
    }

    /// A full page visit: a `GET` that renders a page, not a partial reload, a JSON request or
    /// an internal endpoint.
    fn is_page_visit(request: &Request) -> bool {
        request.method() == laravel::http::Method::GET
            && request.header("x-inertia-partial-data").is_none()
            && (request.header("x-inertia").is_some() || !request.wants_json())
            && !request.path().split('/').any(|segment| segment == "_alfakit")
    }

    /// Puts the cached flash data of a redirect back into the session, for this page.
    async fn restore(session: &laravel::session::Session) {
        let key = Self::cache_key(session);
        let Ok(Some(Value::Object(kept))) = laravel::cache::get::<Value>(&key).await else { return };
        let _ = laravel::cache::forget(&key).await;

        let mut flash = session.get::<Map<String, Value>>(INERTIA_FLASH).unwrap_or_default();
        let shown: Vec<Value> = flash.get(NOTIFICATIONS).and_then(Value::as_array).map(|items| items.iter().filter_map(|item| item.get("id").cloned()).collect()).unwrap_or_default();

        for (name, value) in kept {
            if name == NOTIFICATIONS {
                let lost: Vec<Value> = value.as_array().into_iter().flatten().filter(|item| item.get("id").is_none_or(|id| !shown.contains(id))).cloned().collect();

                if !lost.is_empty() {
                    let mut notifications = flash.get(NOTIFICATIONS).and_then(Value::as_array).cloned().unwrap_or_default();
                    notifications.splice(0..0, lost);
                    flash.insert(name, Value::Array(notifications));
                }
            } else {
                flash.entry(name).or_insert(value);
            }
        }

        if !flash.is_empty() {
            session.put(INERTIA_FLASH, Value::Object(flash));
        }
    }

    /// Keeps what a redirect flashed for the next page beside the session.
    async fn keep(session: &laravel::session::Session) {
        let Some(flash) = session.get::<Map<String, Value>>(INERTIA_FLASH).filter(|flash| !flash.is_empty()) else { return };

        // Without a working cache the session's own copy is all there is, as before.
        let _ = laravel::cache::put(&Self::cache_key(session), Value::Object(flash), FLASH_SECONDS.seconds()).await;
    }
}

impl laravel::http::Middleware for PreserveFlashData {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let Some(session) = request.session().ok().cloned() else {
            return Ok(next.run(request).await);
        };

        if Self::is_page_visit(&request) {
            Self::restore(&session).await;
        }

        let response = next.run(request).await;
        let status = response.status();

        // A redirect, or Inertia's `409` location visit: the flash data is for the next page.
        if status.is_redirection() || status == StatusCode::CONFLICT {
            Self::keep(&session).await;
        }

        Ok(response)
    }
}
