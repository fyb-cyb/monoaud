//! Service worker logic.
//!
//! IMPORTANT: MV3 requires event listeners to be registered synchronously
//! on the first tick. `extension/background.js` registers them in JS and
//! forwards events here once wasm is ready. Rust never calls
//! `addListener` for wake-up events.

use std::cell::RefCell;

use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::JsFuture;

use crate::{
    chrome,
    messages::{
        envelope_to_js, from_js, js_err_to_string, target, to_js, BackgroundMessage,
        OffscreenCommand, OffscreenEvent, PopupRequest, PopupResponse, Settings, TabId,
    },
    state,
};

struct PendingReady {
    promise: js_sys::Promise,
    resolve: js_sys::Function,
    reject: js_sys::Function,
}

thread_local! {
    static PENDING_READY: RefCell<Option<PendingReady>> = const { RefCell::new(None) };
    static CURRENT_SETTINGS: RefCell<Option<Settings>> = const { RefCell::new(None) };
}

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
pub async fn background_on_message(message: JsValue, _sender: JsValue) -> Result<JsValue, JsValue> {
    let msg: BackgroundMessage = from_js(message)?;
    match msg {
        BackgroundMessage::Popup(req) => handle_popup_request(req).await,
        BackgroundMessage::Offscreen(ev) => {
            handle_offscreen_event(ev).await;
            Ok(JsValue::UNDEFINED)
        }
    }
}

async fn load_settings_cached() -> Settings {
    if let Some(cached) = CURRENT_SETTINGS.with(|cell| *cell.borrow()) {
        return cached;
    }
    let loaded = state::load_settings().await;
    CURRENT_SETTINGS.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(newer) = *borrow {
            newer
        } else {
            *borrow = Some(loaded);
            loaded
        }
    })
}

async fn handle_popup_request(req: PopupRequest) -> Result<JsValue, JsValue> {
    match req {
        PopupRequest::GetStatus { tab_id } => {
            let active_tabs = load_reconciled_active_tabs().await;
            let settings = load_settings_cached().await;
            to_js(&PopupResponse::Status {
                tab_id,
                active: active_tabs.contains(&tab_id),
                settings,
            })
        }
        PopupRequest::Toggle { tab_id } => match toggle_tab(tab_id).await {
            Ok(active) => {
                let settings = load_settings_cached().await;
                to_js(&PopupResponse::Status { tab_id, active, settings })
            }
            Err(err) => to_js(&PopupResponse::Error { message: js_err_to_string(err) }),
        },
        PopupRequest::UpdateSettings { settings, persist_sync } => {
            let settings = settings.sanitized();
            CURRENT_SETTINGS.with(|cell| {
                *cell.borrow_mut() = Some(settings);
            });
            if has_offscreen_document().await.unwrap_or(false) {
                let latest = CURRENT_SETTINGS.with(|cell| cell.borrow().unwrap_or(settings));
                let _ =
                    send_to_offscreen(OffscreenCommand::UpdateSettings { settings: latest }).await;
            }
            let latest = CURRENT_SETTINGS.with(|cell| cell.borrow().unwrap_or(settings));
            state::save_settings(&latest, persist_sync).await;
            Ok(JsValue::UNDEFINED)
        }
    }
}

async fn handle_offscreen_event(ev: OffscreenEvent) {
    match ev {
        OffscreenEvent::Ready => {
            let pending = PENDING_READY.with(|cell| cell.borrow_mut().take());
            if let Some(pending) = pending {
                let _ = pending.resolve.call0(&JsValue::UNDEFINED);
            }
        }
        OffscreenEvent::InitFailed { message } => {
            crate::log(&format!("offscreen init failed: {message}"));
            let pending = PENDING_READY.with(|cell| cell.borrow_mut().take());
            if let Some(pending) = pending {
                let _ = pending.reject.call1(&JsValue::UNDEFINED, &JsValue::from_str(&message));
            }
            close_offscreen_if_open().await;
        }
        OffscreenEvent::Failed { tab_id, message } => {
            crate::log(&format!("offscreen failed for tab {tab_id}: {message}"));
            let (_, active_tabs) = remove_active_tab(tab_id).await;
            set_badge(tab_id, false).await;
            if active_tabs.is_empty() {
                close_offscreen_if_open().await;
            }
        }
        OffscreenEvent::Stopped { tab_id } => {
            let (was_present, active_tabs) = remove_active_tab(tab_id).await;
            if was_present {
                set_badge(tab_id, false).await;
            }
            if active_tabs.is_empty() {
                close_offscreen_if_open().await;
            }
        }
        OffscreenEvent::Started { .. } => {}
    }
}

/// `chrome.commands.onCommand` forwarder (keyboard shortcut "toggle-mono").
#[wasm_bindgen]
pub async fn background_on_command(command: String, tab: JsValue) -> Result<(), JsValue> {
    if command != "toggle-mono" {
        return Ok(());
    }
    let tab_id = match extract_tab_id(&tab) {
        Some(id) => id,
        None => query_active_tab_id().await?,
    };
    if let Err(err) = toggle_tab(tab_id).await {
        crate::log(&format!("command toggle failed for tab {tab_id}: {}", js_err_to_string(err)));
    }
    Ok(())
}

/// `chrome.tabs.onRemoved` forwarder.
#[wasm_bindgen]
pub async fn background_on_tab_removed(tab_id: TabId) -> Result<(), JsValue> {
    let active_tabs = state::load_active_tabs().await;
    if !active_tabs.contains(&tab_id) {
        return Ok(());
    }
    if has_offscreen_document().await.unwrap_or(false) {
        let _ = send_to_offscreen(OffscreenCommand::Stop { tab_id }).await;
    }
    let (_, remaining) = remove_active_tab(tab_id).await;
    if remaining.is_empty() {
        close_offscreen_if_open().await;
    }
    Ok(())
}

/// `chrome.storage.onChanged` forwarder for cross-device `storage.sync` updates.
#[wasm_bindgen]
pub async fn background_on_storage_changed(new_value: JsValue) -> Result<(), JsValue> {
    if new_value.is_undefined() || new_value.is_null() {
        return Ok(());
    }
    let Ok(incoming) = from_js::<Settings>(new_value).map(Settings::sanitized) else {
        return Ok(());
    };
    let already_current = CURRENT_SETTINGS.with(|cell| *cell.borrow() == Some(incoming));
    if already_current {
        return Ok(());
    }
    CURRENT_SETTINGS.with(|cell| {
        *cell.borrow_mut() = Some(incoming);
    });
    state::save_settings(&incoming, false).await;
    if has_offscreen_document().await.unwrap_or(false) {
        let latest = CURRENT_SETTINGS.with(|cell| cell.borrow().unwrap_or(incoming));
        let _ = send_to_offscreen(OffscreenCommand::UpdateSettings { settings: latest }).await;
    }
    Ok(())
}

async fn load_reconciled_active_tabs() -> Vec<TabId> {
    let active_tabs = state::load_active_tabs().await;
    if active_tabs.is_empty() {
        return active_tabs;
    }
    let has_pending = PENDING_READY.with(|cell| cell.borrow().is_some());
    if has_pending {
        return active_tabs;
    }
    if matches!(has_offscreen_document().await, Ok(false)) {
        let still_no_pending = PENDING_READY.with(|cell| cell.borrow().is_none());
        if still_no_pending {
            state::save_active_tabs(&[]).await;
            for tab_id in active_tabs {
                set_badge(tab_id, false).await;
            }
            return Vec::new();
        }
    }
    active_tabs
}

async fn add_active_tab(tab_id: TabId) -> Vec<TabId> {
    let mut active_tabs = state::load_active_tabs().await;
    if !active_tabs.contains(&tab_id) {
        active_tabs.push(tab_id);
        state::save_active_tabs(&active_tabs).await;
    }
    active_tabs
}

async fn remove_active_tab(tab_id: TabId) -> (bool, Vec<TabId>) {
    let mut active_tabs = state::load_active_tabs().await;
    let was_present = active_tabs.contains(&tab_id);
    if was_present {
        active_tabs.retain(|&id| id != tab_id);
        state::save_active_tabs(&active_tabs).await;
    }
    (was_present, active_tabs)
}

/// Start or stop mono for a tab.
async fn toggle_tab(tab_id: TabId) -> Result<bool, JsValue> {
    let active_tabs = load_reconciled_active_tabs().await;

    if active_tabs.contains(&tab_id) {
        if has_offscreen_document().await.unwrap_or(false) {
            let _ = send_to_offscreen(OffscreenCommand::Stop { tab_id }).await;
        }
        let (_, remaining) = remove_active_tab(tab_id).await;
        set_badge(tab_id, false).await;
        if remaining.is_empty() {
            close_offscreen_if_open().await;
        }
        return Ok(false);
    }

    let capture_opts = js_sys::Object::new();
    js_sys::Reflect::set(
        &capture_opts,
        &JsValue::from_str("targetTabId"),
        &JsValue::from_f64(tab_id as f64),
    )?;
    let stream_val = JsFuture::from(chrome::tab_capture_get_media_stream_id(&capture_opts)).await?;
    let stream_id = stream_val
        .as_string()
        .ok_or_else(|| JsValue::from_str("failed to obtain tab media stream id"))?;

    ensure_offscreen_document().await?;

    let settings = load_settings_cached().await;
    let resp =
        match send_to_offscreen(OffscreenCommand::Start { tab_id, stream_id, settings }).await {
            Ok(resp) => resp,
            Err(err) => {
                if state::load_active_tabs().await.is_empty() {
                    close_offscreen_if_open().await;
                }
                return Err(err);
            }
        };

    match from_js::<OffscreenEvent>(resp) {
        Ok(OffscreenEvent::Started { tab_id: started_id }) if started_id == tab_id => {}
        Ok(OffscreenEvent::Failed { message, .. }) => {
            if state::load_active_tabs().await.is_empty() {
                close_offscreen_if_open().await;
            }
            return Err(JsValue::from_str(&message));
        }
        _ => {
            if state::load_active_tabs().await.is_empty() {
                close_offscreen_if_open().await;
            }
            return Err(JsValue::from_str("unexpected response from offscreen document"));
        }
    }

    let latest = load_settings_cached().await;
    if latest != settings {
        let _ = send_to_offscreen(OffscreenCommand::UpdateSettings { settings: latest }).await;
    }
    add_active_tab(tab_id).await;
    set_badge(tab_id, true).await;
    Ok(true)
}

async fn send_to_offscreen(cmd: OffscreenCommand) -> Result<JsValue, JsValue> {
    let msg = envelope_to_js(target::OFFSCREEN, cmd)?;
    JsFuture::from(chrome::runtime_send_message(&msg)).await
}

async fn has_offscreen_document() -> Result<bool, JsValue> {
    let filter = js_sys::Object::new();
    let types = js_sys::Array::of1(&JsValue::from_str("OFFSCREEN_DOCUMENT"));
    js_sys::Reflect::set(&filter, &JsValue::from_str("contextTypes"), &types)?;
    let contexts_val = JsFuture::from(chrome::runtime_get_contexts(&filter)).await?;
    let contexts: js_sys::Array = contexts_val.dyn_into()?;
    Ok(contexts.length() > 0)
}

/// Create the offscreen document if it does not exist yet, then wait for
/// its `OffscreenEvent::Ready`.
async fn ensure_offscreen_document() -> Result<(), JsValue> {
    if let Some(promise) =
        PENDING_READY.with(|cell| cell.borrow().as_ref().map(|p| p.promise.clone()))
    {
        let _ = JsFuture::from(promise).await?;
        return Ok(());
    }

    if has_offscreen_document().await? {
        if let Some(promise) =
            PENDING_READY.with(|cell| cell.borrow().as_ref().map(|p| p.promise.clone()))
        {
            let _ = JsFuture::from(promise).await?;
        }
        return Ok(());
    }

    if let Some(promise) =
        PENDING_READY.with(|cell| cell.borrow().as_ref().map(|p| p.promise.clone()))
    {
        let _ = JsFuture::from(promise).await?;
        return Ok(());
    }

    let mut resolve_fn: Option<js_sys::Function> = None;
    let mut reject_fn: Option<js_sys::Function> = None;
    let ready_promise = js_sys::Promise::new(&mut |resolve, reject| {
        resolve_fn = Some(resolve);
        reject_fn = Some(reject);
    });
    if let (Some(resolve), Some(reject)) = (resolve_fn, reject_fn) {
        PENDING_READY.with(|cell| {
            *cell.borrow_mut() =
                Some(PendingReady { promise: ready_promise.clone(), resolve, reject });
        });
    }

    let params = js_sys::Object::new();
    js_sys::Reflect::set(&params, &JsValue::from_str("url"), &JsValue::from_str("offscreen.html"))?;
    let reasons = js_sys::Array::of1(&JsValue::from_str("USER_MEDIA"));
    js_sys::Reflect::set(&params, &JsValue::from_str("reasons"), &reasons)?;
    js_sys::Reflect::set(
        &params,
        &JsValue::from_str("justification"),
        &JsValue::from_str("Convert tab audio to mono"),
    )?;

    if let Err(err) = JsFuture::from(chrome::offscreen_create_document(&params)).await {
        let pending = PENDING_READY.with(|cell| cell.borrow_mut().take());
        if let Some(pending) = pending {
            let _ = pending.reject.call1(&JsValue::UNDEFINED, &err);
        }
        return Err(err);
    }

    let _ = JsFuture::from(ready_promise).await?;
    Ok(())
}

async fn close_offscreen_if_open() {
    let pending = PENDING_READY.with(|cell| cell.borrow_mut().take());
    if let Some(pending) = pending {
        let _ = pending
            .reject
            .call1(&JsValue::UNDEFINED, &JsValue::from_str("offscreen document closed"));
    }
    if has_offscreen_document().await.unwrap_or(false) {
        let _ = JsFuture::from(chrome::offscreen_close_document()).await;
    }
}

async fn set_badge(tab_id: TabId, active: bool) {
    let text_details = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &text_details,
        &JsValue::from_str("tabId"),
        &JsValue::from_f64(tab_id as f64),
    );
    let _ = js_sys::Reflect::set(
        &text_details,
        &JsValue::from_str("text"),
        &JsValue::from_str(if active { "M" } else { "" }),
    );
    let _ = JsFuture::from(chrome::action_set_badge_text(&text_details)).await;

    if active {
        let color_details = js_sys::Object::new();
        let _ = js_sys::Reflect::set(
            &color_details,
            &JsValue::from_str("tabId"),
            &JsValue::from_f64(tab_id as f64),
        );
        let _ = js_sys::Reflect::set(
            &color_details,
            &JsValue::from_str("color"),
            &JsValue::from_str("#0e7490"),
        );
        let _ = JsFuture::from(chrome::action_set_badge_background_color(&color_details)).await;
    }
}

fn extract_tab_id(tab: &JsValue) -> Option<TabId> {
    if !tab.is_object() {
        return None;
    }
    js_sys::Reflect::get(tab, &JsValue::from_str("id"))
        .ok()
        .and_then(|v| v.as_f64())
        .map(|n| n as TabId)
}

async fn query_active_tab_id() -> Result<TabId, JsValue> {
    let query = js_sys::Object::new();
    js_sys::Reflect::set(&query, &JsValue::from_str("active"), &JsValue::TRUE)?;
    js_sys::Reflect::set(&query, &JsValue::from_str("currentWindow"), &JsValue::TRUE)?;
    let tabs_val = JsFuture::from(chrome::tabs_query(&query)).await?;
    let tabs: js_sys::Array = tabs_val.dyn_into()?;
    if tabs.length() == 0 {
        return Err(JsValue::from_str("no active tab"));
    }
    extract_tab_id(&tabs.get(0)).ok_or_else(|| JsValue::from_str("active tab has no id"))
}
