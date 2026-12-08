//! The context token: every page carries an encrypted description of itself (panel, resource,
//! page, record, user, issue time). The browser only echoes it back to the internal endpoints,
//! which act on what the token says, never on what the request claims.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Older tokens are refused with a 419, which the client answers with a reload.
const LIFETIME_SECONDS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Context {
    pub panel: String,
    pub resource: Option<String>,
    /// `list`, `create`, `edit` or a custom page's slug.
    pub page: String,
    pub record: Option<Value>,
    pub user: Value,
    pub issued_at: i64,
    /// A nested resource's parent record (`/posts/{post}/comments`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Value>,
}

pub enum Rejection {
    /// Missing, or not a token of ours: 400.
    Invalid,
    /// Another panel's: 403.
    WrongPanel,
    /// Issued to someone else: 403.
    WrongUser,
    /// Too old: 419.
    Expired,
}

impl Rejection {
    pub fn status(&self) -> u16 {
        match self {
            Self::Invalid => 400,
            Self::WrongPanel | Self::WrongUser => 403,
            Self::Expired => 419,
        }
    }
}

impl Context {
    pub fn new(panel: &str, resource: Option<&str>, page: &str, record: Option<Value>, user: Value) -> Self {
        Self { panel: panel.to_owned(), resource: resource.map(str::to_owned), page: page.to_owned(), record, user, issued_at: unix_now(), parent: None }
    }

    /// For a nested resource's page: the parent record's key.
    #[must_use]
    pub fn with_parent(mut self, parent: Value) -> Self {
        self.parent = Some(parent);
        self
    }

    pub fn seal(&self) -> laravel::Result<String> {
        laravel::crypt::encrypt(self)
    }

    pub fn open(token: Option<&str>, panel: &str, user: &Value) -> Result<Self, Rejection> {
        let context: Self = token.and_then(|token| laravel::crypt::decrypt(token).ok()).ok_or(Rejection::Invalid)?;

        if context.panel != panel {
            return Err(Rejection::WrongPanel);
        }

        if &context.user != user {
            return Err(Rejection::WrongUser);
        }

        if unix_now() - context.issued_at > LIFETIME_SECONDS {
            return Err(Rejection::Expired);
        }

        Ok(context)
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_secs() as i64).unwrap_or_default()
}
