//! Simple TTL cache utility. Wraps any `T` with an expiry timestamp.
//! Used by lazy modules (calendar, weather) to avoid re-fetching during
//! a session when data is still fresh.

use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct Cached<T> {
    value: T,
    expires_at: Instant,
}

impl<T> Cached<T> {
    /// Store `value` for `ttl` duration.
    pub fn new(value: T, ttl: Duration) -> Self {
        Self {
            value,
            expires_at: Instant::now() + ttl,
        }
    }

    /// Returns `Some(&T)` if still valid, `None` if expired.
    pub fn get(&self) -> Option<&T> {
        if Instant::now() < self.expires_at {
            Some(&self.value)
        } else {
            None
        }
    }

    /// Check whether the entry has expired.
    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }

    /// Force-expire so the next `get()` returns `None`.
    pub fn invalidate(&mut self) {
        self.expires_at = Instant::now();
    }

    /// Consume and return inner value regardless of TTL.
    pub fn into_inner(self) -> T {
        self.value
    }
}

/// Convenience: `Option<Cached<T>>` — None means "never fetched", Some means "fetched (may be stale)".
pub type MaybeCached<T> = Option<Cached<T>>;

/// Helper to retrieve from `MaybeCached<T>` if fresh.
pub fn get_fresh<T>(cache: &MaybeCached<T>) -> Option<&T> {
    cache.as_ref()?.get()
}
