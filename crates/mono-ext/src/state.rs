//! Persistent state.
//!
//! - Active tabs: `chrome.storage.session` (survives service worker sleep,
//!   cleared on browser restart).
//! - User settings: `chrome.storage.sync`.

use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use crate::{
    chrome,
    messages::{from_js, to_js, Settings, TabId},
};

pub const KEY_ACTIVE_TABS: &str = "activeTabs";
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

pub async fn save_active_tabs(tabs: &[TabId]) {
    let Ok(val) = to_js(&tabs) else {
        return;
    };
    let obj = js_sys::Object::new();
    if js_sys::Reflect::set(&obj, &JsValue::from_str(KEY_ACTIVE_TABS), &val).is_ok() {
        let _ = JsFuture::from(chrome::storage_session_set(&obj)).await;
    }
}

pub async fn load_settings() -> Settings {
    let key = JsValue::from_str(KEY_SETTINGS);
    let Ok(res) = JsFuture::from(chrome::storage_sync_get(&key)).await else {
        return Settings::default();
    };
    let Ok(val) = js_sys::Reflect::get(&res, &key) else {
        return Settings::default();
    };
    if val.is_undefined() || val.is_null() {
        return Settings::default();
    }
    from_js::<Settings>(val).map(Settings::sanitized).unwrap_or_default()
}

pub async fn save_settings(settings: &Settings) {
    let Ok(val) = to_js(settings) else {
        return;
    };
    let obj = js_sys::Object::new();
    if js_sys::Reflect::set(&obj, &JsValue::from_str(KEY_SETTINGS), &val).is_ok() {
        let _ = JsFuture::from(chrome::storage_sync_set(&obj)).await;
    }
}
