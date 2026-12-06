//! Popup UI logic. The markup lives in `extension/popup/popup.html`;
//! Rust wires up events and talks to the service worker.

use wasm_bindgen::prelude::*;

/// Called by `popup/popup.js` after wasm init.
#[wasm_bindgen]
pub async fn popup_start() -> Result<(), JsValue> {
    crate::init_common();
    // TODO(v0.1):
    //   1. tabs.query({ active: true, currentWindow: true }) -> tab_id
    //   2. send PopupRequest::GetStatus, render toggle state
    //   3. #toggle click -> PopupRequest::Toggle
    // TODO(v0.2):
    //   #mode change, #balance input, #gain input -> PopupRequest::UpdateSettings
    //   i18n: fill [data-i18n] elements via chrome.i18n.getMessage
    Ok(())
}
