//! Attempt counting as PHP's `RateLimiter` does it: a fixed window. The first attempt opens a
//! window of `decay` seconds; after `max` attempts in it the key is locked until the window
//! ends (five failed sign-ins lock the form until a minute after the first). Laravel Rust's
//! `rate_limit` spreads a limit evenly instead (one attempt back every 12 seconds for five a
//! minute), which locks for seconds, not for what is left of the minute.

use std::time::{SystemTime, UNIX_EPOCH};

use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Window {
    attempts: u32,
    /// When the window ends, in seconds since the Unix epoch.
    resets_at: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

fn cache_key(key: &str) -> String {
    format!("alfakit-throttle:{key}")
}

async fn window(key: &str, now: u64) -> laravel::Result<Option<Window>> {
    // An unreadable entry (another format) counts as no attempts.
    let window = laravel::cache::get::<Window>(&cache_key(key)).await.ok().flatten();

    Ok(window.filter(|window| window.resets_at > now))
}

/// The seconds until another attempt is allowed when the key has had `max` attempts in its
/// window (PHP's `tooManyAttempts()` and `availableIn()`), else `None`.
pub(crate) async fn too_many(key: &str, max: u32) -> laravel::Result<Option<u64>> {
    let now = now();

    Ok(window(key, now).await?.filter(|window| window.attempts >= max).map(|window| (window.resets_at - now).max(1)))
}

/// Counts an attempt; the first one opens a window of `decay` seconds (PHP's `hit()`).
pub(crate) async fn hit(key: &str, decay: u64) -> laravel::Result<()> {
    let now = now();
    let window = match window(key, now).await? {
        Some(window) => Window { attempts: window.attempts.saturating_add(1), resets_at: window.resets_at },
        None => Window { attempts: 1, resets_at: now + decay.max(1) },
    };
    let ttl = (window.resets_at - now) as i64;

    laravel::cache::put(&cache_key(key), &window, ttl.seconds()).await
}

/// Forgets the key's attempts (PHP's `clear()`).
pub(crate) async fn clear(key: &str) -> laravel::Result<()> {
    laravel::cache::forget(&cache_key(key)).await?;

    Ok(())
}
