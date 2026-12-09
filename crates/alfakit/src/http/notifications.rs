//! The bell's endpoints (PHP's `NotificationsController`): list, mark read or unread, mark
//! all read, delete all. Each acts on the signed-in user's notifications only.

use laravel::http::{IntoResponse, Json, Response};
use serde_json::{Value, json};

use crate::notifications::database::{self, Notifiable};
use crate::panel::HasPanelUser;
use crate::scope::PanelUser;

/// The signed-in user's notifications.
pub(super) fn notifiable<U: HasPanelUser>(user: &PanelUser) -> Notifiable {
    Notifiable::new(U::notifiable_type(), user.key.clone())
}

/// `GET _alfakit/notifications?page=N`
pub(super) async fn index<U: HasPanelUser>(user: PanelUser, page: Option<String>) -> laravel::Result<Response> {
    let page = page.and_then(|page| page.parse::<u64>().ok()).unwrap_or(1);

    Ok(Json(database::list(&notifiable::<U>(&user), page).await?).into_response())
}

/// `POST _alfakit/notifications/{id}/read` (`{unread: true}` marks it unread).
pub(super) async fn mark<U: HasPanelUser>(user: PanelUser, id: String, body: Value) -> laravel::Result<Response> {
    let unread = body.get("unread").is_some_and(|unread| unread.as_bool().unwrap_or(false) || unread == &json!(1) || unread == &json!("1"));
    let count = database::mark(&notifiable::<U>(&user), &id, unread).await?.ok_or_else(|| laravel::abort(404))?;

    Ok(Json(json!({ "ok": true, "unreadCount": count })).into_response())
}

/// `POST _alfakit/notifications/read-all`
pub(super) async fn read_all<U: HasPanelUser>(user: PanelUser) -> laravel::Result<Response> {
    database::mark_all_read(&notifiable::<U>(&user)).await?;

    Ok(Json(json!({ "ok": true, "unreadCount": 0 })).into_response())
}

/// `DELETE _alfakit/notifications`
pub(super) async fn destroy_all<U: HasPanelUser>(user: PanelUser) -> laravel::Result<Response> {
    database::destroy_all(&notifiable::<U>(&user)).await?;

    Ok(Json(json!({ "ok": true, "unreadCount": 0 })).into_response())
}
