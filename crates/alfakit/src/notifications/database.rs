//! Database notifications: rows of Laravel's `notifications` table that the panel's bell lists.
//! The table and its JSON `data` are Laravel's, so a PHP application sharing the database sees
//! the same notifications.
//!
//! Create the table in a migration with [`create_table`], turn the bell on with
//! [`Panel::database_notifications`](crate::Panel::database_notifications), and send with
//! [`Notification::send_to_database`].

use laravel::db::{self, Transaction, Values, col};
use serde_json::{Value, json};

use super::Notification;
use crate::source::{row_to_map, to_db};

/// The table, as Laravel names it.
pub const TABLE: &str = "notifications";

/// The `type` column of rows AlfaKit stores (the PHP package's class, for applications that
/// share the table).
pub const TYPE: &str = "AlfaSix\\Alfakit\\Notifications\\DatabaseNotification";

/// The `notifiable_type` of users, unless the panel's user type says otherwise
/// ([`HasPanelUser::notifiable_type`](crate::HasPanelUser::notifiable_type)).
pub const DEFAULT_NOTIFIABLE_TYPE: &str = "App\\Models\\User";

/// How many notifications one page of the bell lists.
const PER_PAGE: u64 = 20;

/// Creates Laravel's `notifications` table (as `php artisan make:notifications-table` does,
/// with a numeric `notifiable_id`): call it from a migration.
pub async fn create_table(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create(TABLE, |table| {
            table.uuid("id").primary();
            table.string("type");
            table.morphs("notifiable");
            table.text("data");
            table.timestamp("read_at").nullable();
            table.timestamps();
        })
        .await
}

/// Who a notification belongs to: the morph type and the user's key.
#[derive(Clone, Debug)]
pub struct Notifiable {
    /// The morph type (`App\Models\User`).
    pub notifiable_type: String,
    /// The notifiable's key.
    pub key: Value,
}

impl Notifiable {
    /// A user of the default type (`App\Models\User`).
    pub fn user(key: impl Into<Value>) -> Self {
        Self { notifiable_type: DEFAULT_NOTIFIABLE_TYPE.into(), key: key.into() }
    }

    /// A notifiable of a type.
    pub fn new(notifiable_type: impl Into<String>, key: impl Into<Value>) -> Self {
        Self { notifiable_type: notifiable_type.into(), key: key.into() }
    }

    fn query(&self) -> db::Builder {
        db::table(TABLE).filter(col("notifiable_type").eq(self.notifiable_type.clone())).filter(col("notifiable_id").eq(to_db(&self.key)))
    }
}

/// `2026-01-01 12:00:00`, UTC: how timestamps are stored.
fn now_text() -> String {
    laravel::time::Timestamp::now().strftime("%Y-%m-%d %H:%M:%S").to_string()
}

/// A stored timestamp as ISO 8601 (`2026-01-01T12:00:00+00:00`).
fn iso(stored: &Value) -> Value {
    match stored {
        Value::String(text) if text.len() >= 19 => {
            let (date, time) = (&text[..10], &text[11..19]);

            json!(format!("{date}T{time}+00:00"))
        }
        _ => Value::Null,
    }
}

impl Notification {
    /// Stores the notification for a user of the default type, for the bell.
    pub async fn send_to_database(&self, user_key: impl Into<Value>) -> laravel::Result<&Self> {
        self.send_to_database_for(&Notifiable::user(user_key)).await
    }

    /// Stores the notification for a notifiable of any type.
    pub async fn send_to_database_for(&self, notifiable: &Notifiable) -> laravel::Result<&Self> {
        let now = now_text();
        let values = Values::new()
            .set("id", laravel::str::uuid().to_string())
            .set("type", TYPE)
            .set("notifiable_type", notifiable.notifiable_type.clone())
            .set("notifiable_id", to_db(&notifiable.key))
            .set("data", self.to_array().to_string())
            .set("read_at", to_db(&Value::Null))
            .set("created_at", now.clone())
            .set("updated_at", now);

        db::table(TABLE).insert(values).await?;

        Ok(self)
    }
}

/// One page of the bell: `{notifications, unreadCount, hasMore, page}`, latest first.
pub async fn list(notifiable: &Notifiable, page: u64) -> laravel::Result<Value> {
    let page = page.max(1);
    let rows = notifiable.query().order_by(col("created_at").desc()).limit(PER_PAGE + 1).offset((page - 1) * PER_PAGE).into_query().select().await?;
    let has_more = rows.len() as u64 > PER_PAGE;
    let mut notifications = Vec::new();

    for row in rows.iter().take(PER_PAGE as usize) {
        let row = row_to_map(row)?;
        let data = row.get("data").and_then(Value::as_str).and_then(|text| serde_json::from_str::<Value>(text).ok()).unwrap_or_else(|| json!({}));
        let id = row.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut notification = Notification::from_array(&data).id(id);

        if let Value::String(date) = iso(row.get("created_at").unwrap_or(&Value::Null)) {
            notification = notification.date(date);
        }

        let mut item = notification.to_array();
        item["readAt"] = iso(row.get("read_at").unwrap_or(&Value::Null));
        notifications.push(item);
    }

    Ok(json!({
        "notifications": notifications,
        "unreadCount": unread_count(notifiable).await?,
        "hasMore": has_more,
        "page": page,
    }))
}

/// How many of the notifiable's notifications are unread.
pub async fn unread_count(notifiable: &Notifiable) -> laravel::Result<u64> {
    notifiable.query().filter(col("read_at").is_null()).count().await
}

/// Whether the text is a UUID in its usual spelling (8-4-4-4-12 hexadecimal digits).
fn is_uuid(text: &str) -> bool {
    text.len() == 36 && text.char_indices().all(|(index, c)| if matches!(index, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// Marks one notification read (or unread); `None` when it isn't the notifiable's.
pub async fn mark(notifiable: &Notifiable, id: &str, unread: bool) -> laravel::Result<Option<u64>> {
    // Notification ids are UUIDs: anything else is not found. PostgreSQL's uuid column would
    // refuse to compare it (a 500), where SQLite and MySQL find nothing.
    if !is_uuid(id) {
        return Ok(None);
    }
    let found = notifiable.query().filter(col("id").eq(id.to_owned())).count().await?;

    if found == 0 {
        return Ok(None);
    }

    let read_at = if unread { to_db(&Value::Null) } else { to_db(&json!(now_text())) };

    notifiable.query().filter(col("id").eq(id.to_owned())).update(Values::new().set("read_at", read_at)).await?;

    Ok(Some(unread_count(notifiable).await?))
}

/// Marks every unread notification read.
pub async fn mark_all_read(notifiable: &Notifiable) -> laravel::Result<()> {
    notifiable.query().filter(col("read_at").is_null()).update(Values::new().set("read_at", now_text())).await?;

    Ok(())
}

/// Deletes every notification of the notifiable.
pub async fn destroy_all(notifiable: &Notifiable) -> laravel::Result<()> {
    notifiable.query().delete().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_uuid;

    #[test]
    fn only_uuids_are_notification_ids() {
        assert!(is_uuid("0f8fad5b-d9cb-469f-a165-70867728950e"));
        assert!(is_uuid("0F8FAD5B-D9CB-469F-A165-70867728950E"));
        for id in ["nope", "0f8fad5b-d9cb-469f-a165-70867728950", "0f8fad5bxd9cb-469f-a165-70867728950e", "0f8fad5b-d9cb-469f-a165-70867728950g"] {
            assert!(!is_uuid(id), "{id}");
        }
    }
}
