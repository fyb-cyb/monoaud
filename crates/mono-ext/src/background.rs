//! Service worker logic.
//!
//! IMPORTANT: MV3 requires event listeners to be registered synchronously
//! on the first tick. `extension/background.js` registers them in JS and
//! forwards events here once wasm is ready. Rust never calls
//! `addListener` for wake-up events.

use wasm_bindgen::prelude::*;

use crate::messages::TabId;

/// Called once by `background.js` after wasm init.
#[wasm_bindgen]
pub fn background_start() {
    crate::init_common();
    crate::log("background started");
}

/// `chrome.runtime.onMessage` forwarder. Returns the response (or `undefined`).
///
/// Handles `PopupRequest` (from popup) and `OffscreenEvent` (from offscreen).
#[wasm_bindgen]
pub async fn background_on_message(message: JsValue, sender: JsValue) -> Result<JsValue, JsValue> {
    let _ = (message, sender);
    // TODO(v0.1):
    //   - deserialize into PopupRequest / OffscreenEvent based on `target`
    //   - Toggle  -> toggle_tab(tab_id)
    //   - GetStatus -> PopupResponse::Status
    //   - OffscreenEvent::Failed -> clear badge, log
    Ok(JsValue::UNDEFINED)
}

/// `chrome.commands.onCommand` forwarder (keyboard shortcut "toggle-mono").
#[wasm_bindgen]
pub async fn background_on_command(command: String, tab: JsValue) -> Result<(), JsValue> {
    let _ = (command, tab);
    // TODO(v0.2): if command == "toggle-mono" -> toggle_tab(tab.id)
    Ok(())
}

/// `chrome.tabs.onRemoved` forwarder.
#[wasm_bindgen]
pub async fn background_on_tab_removed(tab_id: TabId) -> Result<(), JsValue> {
    let _ = tab_id;
    // TODO(v0.1): if active -> send OffscreenCommand::Stop, update state, maybe close offscreen
    Ok(())
}

/// Start or stop mono for a tab.
#[allow(dead_code)] // TODO(v0.1): remove once wired up
async fn toggle_tab(tab_id: TabId) -> Result<bool, JsValue> {
    let _ = tab_id;
    // TODO(v0.1):
    //   start:
    //     1. ensure_offscreen_document()
    //     2. chrome::tab_capture_get_media_stream_id({ targetTabId })
    //     3. send OffscreenCommand::Start { tab_id, stream_id, settings }
    //     4. set badge "M", save state
    //   stop:
    //     1. send OffscreenCommand::Stop
    //     2. clear badge, save state
    //     3. if no active tabs -> chrome::offscreen_close_document()
    Ok(false)
}

/// Create the offscreen document if it does not exist yet, then wait for
/// its `OffscreenEvent::Ready`.
#[allow(dead_code)] // TODO(v0.1): remove once wired up
async fn ensure_offscreen_document() -> Result<(), JsValue> {
    // TODO(v0.1):
    //   runtime.getContexts({ contextTypes: ["OFFSCREEN_DOCUMENT"] })
    //   offscreen.createDocument({ url: "offscreen.html", reasons: ["USER_MEDIA"],
    //                              justification: "Convert tab audio to mono" })
    Ok(())
}
