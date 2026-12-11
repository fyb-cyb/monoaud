//! Minimal `chrome.*` bindings. `web-sys` does not cover extension APIs,
//! so we declare only what we use. Promise-returning APIs map to
//! `js_sys::Promise` and are awaited with `wasm_bindgen_futures::JsFuture`.
//!
//! Add new bindings here instead of calling `js_sys::Reflect` ad hoc.

use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::JsFuture;

use crate::messages::TabId;

#[wasm_bindgen]
extern "C" {
    // chrome.runtime ------------------------------------------------------
    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = sendMessage)]
    pub fn runtime_send_message(message: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = getURL)]
    pub fn runtime_get_url(path: &str) -> String;

    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = getContexts)]
    pub fn runtime_get_contexts(filter: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "runtime"], js_name = connect)]
    pub fn runtime_connect(connect_info: &JsValue) -> JsValue;

    // chrome.tabCapture ---------------------------------------------------
    #[wasm_bindgen(js_namespace = ["chrome", "tabCapture"], js_name = getMediaStreamId)]
    pub fn tab_capture_get_media_stream_id(options: &JsValue) -> js_sys::Promise;

    // chrome.offscreen ----------------------------------------------------
    #[wasm_bindgen(js_namespace = ["chrome", "offscreen"], js_name = createDocument)]
    pub fn offscreen_create_document(params: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "offscreen"], js_name = closeDocument)]
    pub fn offscreen_close_document() -> js_sys::Promise;

    // chrome.action -------------------------------------------------------
    #[wasm_bindgen(js_namespace = ["chrome", "action"], js_name = setBadgeText)]
    pub fn action_set_badge_text(details: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "action"], js_name = setBadgeBackgroundColor)]
    pub fn action_set_badge_background_color(details: &JsValue) -> js_sys::Promise;

    // chrome.tabs ---------------------------------------------------------
    #[wasm_bindgen(js_namespace = ["chrome", "tabs"], js_name = query)]
    pub fn tabs_query(query: &JsValue) -> js_sys::Promise;

    // chrome.storage ------------------------------------------------------
    #[wasm_bindgen(js_namespace = ["chrome", "storage", "session"], js_name = get)]
    pub fn storage_session_get(keys: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "storage", "session"], js_name = set)]
    pub fn storage_session_set(items: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "storage", "local"], js_name = get)]
    pub fn storage_local_get(keys: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "storage", "local"], js_name = set)]
    pub fn storage_local_set(items: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "storage", "sync"], js_name = get)]
    pub fn storage_sync_get(keys: &JsValue) -> js_sys::Promise;

    #[wasm_bindgen(js_namespace = ["chrome", "storage", "sync"], js_name = set)]
    pub fn storage_sync_set(items: &JsValue) -> js_sys::Promise;

    // chrome.i18n ---------------------------------------------------------
    #[wasm_bindgen(js_namespace = ["chrome", "i18n"], js_name = getMessage)]
    pub fn i18n_get_message(name: &str) -> String;
}

/// Extract the numeric tab ID from a Chrome `Tab` object.
pub(crate) fn extract_tab_id(tab: &JsValue) -> Option<TabId> {
    if !tab.is_object() {
        return None;
    }
    js_sys::Reflect::get(tab, &JsValue::from_str("id"))
        .ok()
        .and_then(|v| v.as_f64())
        .map(|n| n as TabId)
}

/// Query the active tab in the current window and return its tab ID.
pub(crate) async fn query_active_tab_id() -> Result<TabId, JsValue> {
    let query = js_sys::Object::new();
    crate::set_js_prop(&query, "active", &JsValue::TRUE)?;
    crate::set_js_prop(&query, "currentWindow", &JsValue::TRUE)?;
    let tabs_val = JsFuture::from(tabs_query(&query)).await?;
    let tabs: js_sys::Array = tabs_val.dyn_into()?;
    if tabs.length() == 0 {
        return Err(JsValue::from_str("no active tab"));
    }
    extract_tab_id(&tabs.get(0)).ok_or_else(|| JsValue::from_str("active tab has no id"))
}
