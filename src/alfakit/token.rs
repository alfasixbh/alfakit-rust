//! The context token: every page carries an encrypted description of itself (which resource,
//! page and record, for whom, since when). The browser only echoes it back to the internal
//! endpoints, which act on what the token says, never on what the request claims.

use serde::{Deserialize, Serialize};

/// Tokens older than this are refused with a 419, which the client answers with a reload.
const LIFETIME_SECONDS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Context {
    pub resource: String,
    /// `list`, `create` or `edit`.
    pub page: String,
    pub record: Option<i64>,
    pub user: u64,
    pub issued_at: i64,
}

pub enum Rejection {
    /// Missing, or not ours: 400.
    Invalid,
    /// Issued for someone else: 403.
    WrongUser,
    /// Too old: 419.
    Expired,
}

impl Context {
    pub fn new(resource: &str, page: &str, record: Option<i64>, user: u64) -> Self {
        Self {
            resource: resource.to_owned(),
            page: page.to_owned(),
            record,
            user,
            issued_at: unix_now(),
        }
    }

    pub fn seal(&self) -> laravel::Result<String> {
        laravel::crypt::encrypt(self)
    }

    pub fn open(token: Option<&str>, user: u64) -> Result<Self, Rejection> {
        let context: Self = token
            .and_then(|token| laravel::crypt::decrypt(token).ok())
            .ok_or(Rejection::Invalid)?;

        if context.user != user {
            return Err(Rejection::WrongUser);
        }

        if unix_now() - context.issued_at > LIFETIME_SECONDS {
            return Err(Rejection::Expired);
        }

        Ok(context)
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}
