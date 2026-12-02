//! Optional caching of online answers.

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A place to keep online answers so repeated checks do not hit VIES or HMRC again.
///
/// The trait is synchronous and object safe on purpose: implement it over a database, Redis or
/// the framework's cache with a thin wrapper. The checker stores only definitive answers (valid
/// or not valid), never errors or outages.
pub trait VatCache: Send + Sync + fmt::Debug {
    /// The value stored under `key`, if present and not expired.
    fn get(&self, key: &str) -> Option<String>;

    /// Store `value` under `key` for `ttl`.
    fn put(&self, key: &str, value: String, ttl: Duration);
}

/// An in-process cache with expiry, good for tests and single-instance applications.
#[derive(Debug, Default)]
pub struct MemoryCache {
    entries: Mutex<HashMap<String, (Instant, String)>>,
}

impl MemoryCache {
    /// An empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many entries are stored, expired ones included until they are read.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.lock().map_or(0, |entries| entries.len())
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl VatCache for MemoryCache {
    fn get(&self, key: &str) -> Option<String> {
        let mut entries = self.entries.lock().ok()?;

        match entries.get(key) {
            Some((expires, value)) if *expires > Instant::now() => Some(value.clone()),
            Some(_) => {
                entries.remove(key);

                None
            }
            None => None,
        }
    }

    fn put(&self, key: &str, value: String, ttl: Duration) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert(key.to_owned(), (Instant::now() + ttl, value));
        }
    }
}
