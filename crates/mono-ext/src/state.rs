//! Persistent state.
//!
//! - Active tabs: `chrome.storage.session` (survives service worker sleep,
//!   cleared on browser restart).
//! - User settings: `chrome.storage.sync`.

use crate::messages::{Settings, TabId};

pub const KEY_ACTIVE_TABS: &str = "activeTabs";
pub const KEY_SETTINGS: &str = "settings";

/// Load the set of tabs currently converted to mono.
pub async fn load_active_tabs() -> Vec<TabId> {
    // TODO(v0.1): chrome::storage_session_get(KEY_ACTIVE_TABS) -> serde_wasm_bindgen::from_value
    Vec::new()
}

pub async fn save_active_tabs(tabs: &[TabId]) {
    // TODO(v0.1)
    let _ = tabs;
}

pub async fn load_settings() -> Settings {
    // TODO(v0.2): chrome::storage_sync_get(KEY_SETTINGS), fallback to default
    Settings::default()
}

pub async fn save_settings(settings: &Settings) {
    // TODO(v0.2)
    let _ = settings;
}
