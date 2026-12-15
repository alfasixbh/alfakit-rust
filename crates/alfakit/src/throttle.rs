//! Attempt counting as PHP's `RateLimiter` does it: a fixed window. The first attempt opens a
//! window of `decay` seconds; after `max` attempts in it the key is locked until the window
//! ends (five failed sign-ins lock the form until a minute after the first). Laravel Rust's
//! `rate_limit` spreads a limit evenly instead (one attempt back every 12 seconds for five a
//! minute), which locks for seconds, not for what is left of the minute.

use std::time::{SystemTime, UNIX_EPOCH};

use laravel::time::ToSpan;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

/// The attempt count (an integer, counted atomically) and the end of its window, in seconds
/// since the Unix epoch, as PHP's `{key}` and `{key}:timer`.
fn keys(key: &str) -> (String, String) {
    (format!("alfakit-throttle:{key}"), format!("alfakit-throttle:{key}:timer"))
}

/// The seconds until another attempt is allowed when the key has had `max` attempts in its
/// window (PHP's `tooManyAttempts()` and `availableIn()`), else `None`.
pub(crate) async fn too_many(key: &str, max: u32) -> laravel::Result<Option<u64>> {
    let (attempts, timer) = keys(key);
    let count = laravel::cache::get::<i64>(&attempts).await?.unwrap_or(0);

    if count < i64::from(max) {
        return Ok(None);
    }

    let now = now();
    match laravel::cache::get::<u64>(&timer).await?.filter(|resets_at| *resets_at > now) {
        Some(resets_at) => Ok(Some((resets_at - now).max(1))),
        // The window has ended: start again (PHP's `resetAttempts()`).
        None => {
            clear(key).await?;
            Ok(None)
        }
    }
}

/// Counts an attempt; the first one opens a window of `decay` seconds (PHP's `hit()`). Both
/// writes are atomic, so concurrent attempts are all counted.
pub(crate) async fn hit(key: &str, decay: u64) -> laravel::Result<()> {
    let (attempts, timer) = keys(key);
    let decay = decay.max(1);
    let ttl = (decay as i64).seconds();

    laravel::cache::add(&timer, now() + decay, ttl).await?;
    laravel::cache::increment_or_add(&attempts, 1, ttl).await?;

    Ok(())
}

/// Forgets the key's attempts (PHP's `clear()`).
pub(crate) async fn clear(key: &str) -> laravel::Result<()> {
    let (attempts, timer) = keys(key);
    laravel::cache::forget(&attempts).await?;
    laravel::cache::forget(&timer).await?;

    Ok(())
}
