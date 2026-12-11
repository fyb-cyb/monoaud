//! Persistent state.
//!
//! - Active tabs: `chrome.storage.session` (survives service worker sleep,
//!   cleared on browser restart).
//! - User settings: `chrome.storage.local` (immediate, no write-rate quota)
//!   with `chrome.storage.sync` fallback/commit.

use std::collections::HashMap;

use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use crate::{
    chrome,
    messages::{from_js, to_js, Settings, TabId},
};

pub const KEY_ACTIVE_TABS: &str = "activeTabs";
pub const KEY_TAB_SETTINGS: &str = "tabSettings";
pub const KEY_SETTINGS: &str = "settings";

/// Load the set of tabs currently converted to mono.
pub async fn load_active_tabs() -> Vec<TabId> {
    let key = JsValue::from_str(KEY_ACTIVE_TABS);
    let Ok(res) = JsFuture::from(chrome::storage_session_get(&key)).await else {
        return Vec::new();
    };
    let Ok(val) = js_sys::Reflect::get(&res, &key) else {
        return Vec::new();
    };
    if val.is_undefined() || val.is_null() {
        return Vec::new();
    }
    from_js::<Vec<TabId>>(val).unwrap_or_default()
}

pub fn start_save_active_tabs(tabs: &[TabId]) -> Option<JsFuture> {
    let val = to_js(&tabs).ok()?;
    let obj = js_sys::Object::new();
    crate::set_js_prop(&obj, KEY_ACTIVE_TABS, &val).ok()?;
    Some(JsFuture::from(chrome::storage_session_set(&obj)))
}

pub async fn save_active_tabs(tabs: &[TabId]) {
    if let Some(fut) = start_save_active_tabs(tabs) {
        let _ = fut.await;
    }
}

fn decode_settings_from_storage(res: JsValue, key: &JsValue) -> Option<Settings> {
    let val = js_sys::Reflect::get(&res, key).ok()?;
    if val.is_undefined() || val.is_null() {
        return None;
    }
    from_js::<Settings>(val).ok().map(Settings::sanitized)
}

pub async fn load_settings() -> Settings {
    let key = JsValue::from_str(KEY_SETTINGS);
    if let Ok(res) = JsFuture::from(chrome::storage_local_get(&key)).await {
        if let Some(settings) = decode_settings_from_storage(res, &key) {
            return settings;
        }
    }
    if let Ok(res) = JsFuture::from(chrome::storage_sync_get(&key)).await {
        if let Some(settings) = decode_settings_from_storage(res, &key) {
            return settings;
        }
    }
    Settings::default()
}

pub async fn save_settings(settings: &Settings, persist_sync: bool) {
    let Ok(val) = to_js(settings) else {
        return;
    };
    let obj = js_sys::Object::new();
    if crate::set_js_prop(&obj, KEY_SETTINGS, &val).is_ok() {
        let local_fut = JsFuture::from(chrome::storage_local_set(&obj));
        let sync_fut = persist_sync.then(|| JsFuture::from(chrome::storage_sync_set(&obj)));
        let _ = local_fut.await;
        if let Some(sync_fut) = sync_fut {
            let _ = sync_fut.await;
        }
    }
}

/// Load per-tab setting overrides from `chrome.storage.session`.
/// Stored as `Vec<(TabId, Settings)>` to avoid numeric-key JS object pitfalls.
pub async fn load_tab_overrides() -> HashMap<TabId, Settings> {
    let key = JsValue::from_str(KEY_TAB_SETTINGS);
    let Ok(res) = JsFuture::from(chrome::storage_session_get(&key)).await else {
        return HashMap::new();
    };
    let Ok(val) = js_sys::Reflect::get(&res, &key) else {
        return HashMap::new();
    };
    if val.is_undefined() || val.is_null() {
        return HashMap::new();
    }
    from_js::<Vec<(TabId, Settings)>>(val)
        .unwrap_or_default()
        .into_iter()
        .map(|(id, s)| (id, s.sanitized()))
        .collect()
}

pub fn start_save_tab_overrides(overrides: &HashMap<TabId, Settings>) -> Option<JsFuture> {
    let pairs: Vec<(TabId, Settings)> = overrides.iter().map(|(&id, &s)| (id, s)).collect();
    let val = to_js(&pairs).ok()?;
    let obj = js_sys::Object::new();
    crate::set_js_prop(&obj, KEY_TAB_SETTINGS, &val).ok()?;
    Some(JsFuture::from(chrome::storage_session_set(&obj)))
}

pub async fn save_tab_overrides(overrides: &HashMap<TabId, Settings>) {
    if let Some(fut) = start_save_tab_overrides(overrides) {
        let _ = fut.await;
    }
}
