//! Mod-table cache and download glue for the Craft tool.
//!
//! All filesystem paths are injected: the app passes its cache folder and the
//! shopkeeper (Tauri state, gpui state) logs and stores the resulting table.
//! The portable item-engine crate owns the on-disk shape and the conversion.

use std::path::Path;

use item_engine::{store, ModTable};

/// Unix seconds, the clock used for cache freshness and table stamps.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What startup's cache load / background refresh produced.
#[derive(Debug, Clone)]
pub enum LoadOutcome {
    /// A cached table under a day old was used without a download.
    Fresh(ModTable),
    /// The cache was missing or stale and a fresh download succeeded.
    Downloaded(ModTable),
    /// The download failed; the stale cached table stays in use.
    CachedAfterFailure(ModTable, String),
    /// No table is available; the string says why.
    None(String),
}

/// A table loaded from `cache_dir`, if a valid one is cached.
pub fn load_cached(cache_dir: &Path) -> Option<ModTable> {
    store::load(cache_dir)
}

/// Load the cached table when fresh, otherwise download and save it. A failed
/// download keeps the cached table in use.
pub async fn load_or_refresh(
    cache_dir: &Path,
    client: &reqwest::Client,
    now: u64,
) -> LoadOutcome {
    let cached = store::load(cache_dir);
    if let Some(table) = &cached {
        if store::is_fresh(table, now) {
            return LoadOutcome::Fresh(table.clone());
        }
    }
    match store::refresh(client, cache_dir, now).await {
        Ok(table) => LoadOutcome::Downloaded(table),
        Err(error) => match cached {
            Some(table) => LoadOutcome::CachedAfterFailure(table, error),
            None => LoadOutcome::None(error),
        },
    }
}

/// "Refresh now": download and save a new table. A failure leaves the cached
/// file untouched.
pub async fn refresh_now(
    cache_dir: &Path,
    client: &reqwest::Client,
    now: u64,
) -> Result<ModTable, String> {
    store::refresh(client, cache_dir, now).await
}
