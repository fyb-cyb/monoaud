//! Service worker logic.
//!
//! IMPORTANT: MV3 requires event listeners to be registered synchronously
//! on the first tick. `extension/background.js` registers them in JS and
//! forwards events here once wasm is ready. Rust never calls
//! `addListener` for wake-up events.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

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
    static TAB_OVERRIDES: RefCell<Option<HashMap<TabId, Settings>>> = const { RefCell::new(None) };
    static ACTIVE_TABS: RefCell<Option<Vec<TabId>>> = const { RefCell::new(None) };
    static STARTING_TABS: RefCell<HashSet<TabId>> = RefCell::new(HashSet::new());
    static METER_TAB: RefCell<Option<TabId>> = const { RefCell::new(None) };
    static NOOP_CATCH: Closure<dyn FnMut(JsValue)> = Closure::new(|_: JsValue| {});
}

struct StartingTabGuard(TabId);

impl Drop for StartingTabGuard {
    fn drop(&mut self) {
        STARTING_TABS.with(|cell| {
            cell.borrow_mut().remove(&self.0);
        });
    }
}

fn has_starting_tabs() -> bool {
    STARTING_TABS.with(|cell| !cell.borrow().is_empty())
}

fn should_close_offscreen(active_tabs: &[TabId]) -> bool {
    active_tabs.is_empty() && !has_starting_tabs()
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

async fn ensure_tab_overrides_loaded() -> HashMap<TabId, Settings> {
    if let Some(cached) = TAB_OVERRIDES.with(|cell| cell.borrow().clone()) {
        return cached;
    }
    let loaded = state::load_tab_overrides().await;
    TAB_OVERRIDES.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(existing) = borrow.as_ref() {
            existing.clone()
        } else {
            *borrow = Some(loaded.clone());
            loaded
        }
    })
}

async fn ensure_active_tabs_loaded() -> Vec<TabId> {
    if let Some(cached) = ACTIVE_TABS.with(|cell| cell.borrow().clone()) {
        return cached;
    }
    let loaded = state::load_active_tabs().await;
    ACTIVE_TABS.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(existing) = borrow.as_ref() {
            existing.clone()
        } else {
            *borrow = Some(loaded.clone());
            loaded
        }
    })
}

async fn effective_settings_for_tab(tab_id: TabId) -> (Settings, bool) {
    let overrides = ensure_tab_overrides_loaded().await;
    let global = load_settings_cached().await;
    if let Some(&tab_settings) = overrides.get(&tab_id) {
        return (Settings { theme: global.theme, ..tab_settings }, true);
    }
    (global, false)
}

async fn build_status_response(tab_id: TabId, active_tabs: &[TabId]) -> PopupResponse {
    let (settings, tab_has_override) = effective_settings_for_tab(tab_id).await;
    PopupResponse::Status {
        tab_id,
        active: active_tabs.contains(&tab_id),
        settings,
        active_tab_count: active_tabs.len(),
        tab_has_override,
    }
}

async fn handle_popup_request(req: PopupRequest) -> Result<JsValue, JsValue> {
    match req {
        PopupRequest::GetStatus { tab_id } => {
            let active_tabs = load_reconciled_active_tabs().await;
            to_js(&build_status_response(tab_id, &active_tabs).await)
        }
        PopupRequest::Toggle { tab_id } => match toggle_tab(tab_id).await {
            Ok(_) => {
                let active_tabs = ensure_active_tabs_loaded().await;
                to_js(&build_status_response(tab_id, &active_tabs).await)
            }
            Err(err) => to_js(&PopupResponse::Error { message: js_err_to_string(err) }),
        },
        PopupRequest::UpdateSettings { tab_id: Some(target_tab), settings, .. } => {
            let settings = settings.sanitized();
            let global = load_settings_cached().await;
            if settings.theme != global.theme {
                let updated_global = CURRENT_SETTINGS.with(|cell| {
                    let mut borrow = cell.borrow_mut();
                    let base = borrow.unwrap_or(global);
                    let updated = Settings { theme: settings.theme, ..base };
                    *borrow = Some(updated);
                    updated
                });
                state::save_settings(&updated_global, true).await;
            }
            let _ = ensure_tab_overrides_loaded().await;
            let fut = TAB_OVERRIDES.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let overrides = borrow.get_or_insert_with(HashMap::new);
                overrides.insert(target_tab, settings);
                state::start_save_tab_overrides(overrides)
            });
            if let Some(fut) = fut {
                let _ = fut.await;
            }
            if has_offscreen_document().await.unwrap_or(false) {
                let _ = send_to_offscreen(OffscreenCommand::UpdateSettings {
                    tab_id: Some(target_tab),
                    exclude_tabs: Vec::new(),
                    settings,
                })
                .await;
            }
            Ok(JsValue::UNDEFINED)
        }
        PopupRequest::UpdateSettings { tab_id: None, settings, persist_sync } => {
            let settings = settings.sanitized();
            let unchanged = CURRENT_SETTINGS.with(|cell| *cell.borrow() == Some(settings));
            if unchanged && !persist_sync {
                return Ok(JsValue::UNDEFINED);
            }
            CURRENT_SETTINGS.with(|cell| {
                *cell.borrow_mut() = Some(settings);
            });
            let exclude_tabs: Vec<TabId> =
                ensure_tab_overrides_loaded().await.keys().copied().collect();
            if has_offscreen_document().await.unwrap_or(false) {
                let latest = CURRENT_SETTINGS.with(|cell| cell.borrow().unwrap_or(settings));
                let _ = send_to_offscreen(OffscreenCommand::UpdateSettings {
                    tab_id: None,
                    exclude_tabs,
                    settings: latest,
                })
                .await;
            }
            let latest = CURRENT_SETTINGS.with(|cell| cell.borrow().unwrap_or(settings));
            state::save_settings(&latest, persist_sync).await;
            Ok(JsValue::UNDEFINED)
        }
        PopupRequest::ClearTabOverride { tab_id } => {
            let _ = ensure_tab_overrides_loaded().await;
            let fut = TAB_OVERRIDES.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let overrides = borrow.get_or_insert_with(HashMap::new);
                if overrides.remove(&tab_id).is_some() {
                    state::start_save_tab_overrides(overrides)
                } else {
                    None
                }
            });
            if let Some(fut) = fut {
                let _ = fut.await;
            }
            let global = load_settings_cached().await;
            if has_offscreen_document().await.unwrap_or(false) {
                let _ = send_to_offscreen(OffscreenCommand::UpdateSettings {
                    tab_id: Some(tab_id),
                    exclude_tabs: Vec::new(),
                    settings: global,
                })
                .await;
            }
            let active_tabs = load_reconciled_active_tabs().await;
            to_js(&build_status_response(tab_id, &active_tabs).await)
        }
        PopupRequest::StopAll { tab_id } => {
            STARTING_TABS.with(|cell| cell.borrow_mut().clear());
            let active_tabs = load_reconciled_active_tabs().await;
            if has_offscreen_document().await.unwrap_or(false) {
                let _ = send_to_offscreen(OffscreenCommand::StopAll).await;
            }
            clear_active_tabs().await;
            for id in active_tabs {
                set_badge(id, false).await;
            }
            if !has_starting_tabs() {
                close_offscreen_if_open().await;
            }
            let latest_active = ensure_active_tabs_loaded().await;
            to_js(&build_status_response(tab_id, &latest_active).await)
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
            if should_close_offscreen(&active_tabs) {
                close_offscreen_if_open().await;
            }
        }
        OffscreenEvent::Stopped { tab_id } => {
            let (was_present, active_tabs) = remove_active_tab(tab_id).await;
            if was_present {
                set_badge(tab_id, false).await;
            }
            if should_close_offscreen(&active_tabs) {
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
    let tab_id = match chrome::extract_tab_id(&tab) {
        Some(id) => id,
        None => chrome::query_active_tab_id().await?,
    };
    if let Err(err) = toggle_tab(tab_id).await {
        crate::log(&format!("command toggle failed for tab {tab_id}: {}", js_err_to_string(err)));
    }
    Ok(())
}

/// `chrome.tabs.onRemoved` forwarder.
#[wasm_bindgen]
pub async fn background_on_tab_removed(tab_id: TabId) -> Result<(), JsValue> {
    METER_TAB.with(|cell| {
        if *cell.borrow() == Some(tab_id) {
            *cell.borrow_mut() = None;
        }
    });

    let _ = ensure_tab_overrides_loaded().await;
    let fut = TAB_OVERRIDES.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let overrides = borrow.get_or_insert_with(HashMap::new);
        if overrides.remove(&tab_id).is_some() {
            state::start_save_tab_overrides(overrides)
        } else {
            None
        }
    });
    if let Some(fut) = fut {
        let _ = fut.await;
    }

    let was_starting = STARTING_TABS.with(|cell| cell.borrow_mut().remove(&tab_id));
    let active_tabs = ensure_active_tabs_loaded().await;
    if !was_starting && !active_tabs.contains(&tab_id) {
        return Ok(());
    }
    if has_offscreen_document().await.unwrap_or(false) {
        let _ = send_to_offscreen(OffscreenCommand::Stop { tab_id }).await;
    }
    let (_, remaining) = remove_active_tab(tab_id).await;
    if should_close_offscreen(&remaining) {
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
    let exclude_tabs: Vec<TabId> = ensure_tab_overrides_loaded().await.keys().copied().collect();
    if has_offscreen_document().await.unwrap_or(false) {
        let latest = CURRENT_SETTINGS.with(|cell| cell.borrow().unwrap_or(incoming));
        let _ = send_to_offscreen(OffscreenCommand::UpdateSettings {
            tab_id: None,
            exclude_tabs,
            settings: latest,
        })
        .await;
    }
    Ok(())
}

/// `chrome.runtime.onConnect` forwarder for live popup metering.
#[wasm_bindgen]
pub async fn background_on_meter_connect(tab_id: TabId) -> Result<(), JsValue> {
    METER_TAB.with(|cell| {
        *cell.borrow_mut() = Some(tab_id);
    });
    if has_offscreen_document().await.unwrap_or(false) {
        let _ = send_to_offscreen(OffscreenCommand::SetMeterTab { tab_id: Some(tab_id) }).await;
    }
    Ok(())
}

/// `port.onDisconnect` forwarder for live popup metering.
#[wasm_bindgen]
pub async fn background_on_meter_disconnect(tab_id: TabId) -> Result<(), JsValue> {
    let should_clear = METER_TAB.with(|cell| {
        if *cell.borrow() == Some(tab_id) {
            *cell.borrow_mut() = None;
            true
        } else {
            false
        }
    });
    if should_clear && has_offscreen_document().await.unwrap_or(false) {
        let _ = send_to_offscreen(OffscreenCommand::SetMeterTab { tab_id: None }).await;
    }
    Ok(())
}

async fn load_reconciled_active_tabs() -> Vec<TabId> {
    let active_tabs = ensure_active_tabs_loaded().await;
    if active_tabs.is_empty() {
        return active_tabs;
    }
    let has_pending = PENDING_READY.with(|cell| cell.borrow().is_some());
    if has_pending || has_starting_tabs() {
        return active_tabs;
    }
    if matches!(has_offscreen_document().await, Ok(false)) {
        let still_no_pending = PENDING_READY.with(|cell| cell.borrow().is_none());
        if still_no_pending && !has_starting_tabs() {
            clear_active_tabs().await;
            for tab_id in active_tabs {
                set_badge(tab_id, false).await;
            }
            return Vec::new();
        }
    }
    active_tabs
}

async fn add_active_tab(tab_id: TabId) -> Vec<TabId> {
    let _ = ensure_active_tabs_loaded().await;
    let (tabs, fut) = ACTIVE_TABS.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let tabs = borrow.get_or_insert_with(Vec::new);
        let fut = if !tabs.contains(&tab_id) {
            tabs.push(tab_id);
            state::start_save_active_tabs(tabs)
        } else {
            None
        };
        (tabs.clone(), fut)
    });
    if let Some(fut) = fut {
        let _ = fut.await;
    }
    tabs
}

async fn remove_active_tab(tab_id: TabId) -> (bool, Vec<TabId>) {
    let _ = ensure_active_tabs_loaded().await;
    let (was_present, tabs, fut) = ACTIVE_TABS.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let tabs = borrow.get_or_insert_with(Vec::new);
        let was_present = tabs.contains(&tab_id);
        let fut = if was_present {
            tabs.retain(|&id| id != tab_id);
            state::start_save_active_tabs(tabs)
        } else {
            None
        };
        (was_present, tabs.clone(), fut)
    });
    if let Some(fut) = fut {
        let _ = fut.await;
    }
    (was_present, tabs)
}

async fn clear_active_tabs() {
    let _ = ensure_active_tabs_loaded().await;
    let fut = ACTIVE_TABS.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let tabs = borrow.get_or_insert_with(Vec::new);
        if tabs.is_empty() {
            None
        } else {
            tabs.clear();
            state::start_save_active_tabs(tabs)
        }
    });
    if let Some(fut) = fut {
        let _ = fut.await;
    }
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
        if should_close_offscreen(&remaining) {
            close_offscreen_if_open().await;
        }
        return Ok(false);
    }

    let already_starting = STARTING_TABS.with(|cell| !cell.borrow_mut().insert(tab_id));
    if already_starting {
        return Ok(false);
    }
    let guard = StartingTabGuard(tab_id);

    let capture_opts = js_sys::Object::new();
    crate::set_js_prop(&capture_opts, "targetTabId", &JsValue::from_f64(tab_id as f64))?;
    let stream_val = JsFuture::from(chrome::tab_capture_get_media_stream_id(&capture_opts)).await?;
    let stream_id = stream_val
        .as_string()
        .ok_or_else(|| JsValue::from_str("failed to obtain tab media stream id"))?;

    ensure_offscreen_document().await?;

    if !STARTING_TABS.with(|cell| cell.borrow().contains(&tab_id)) {
        drop(guard);
        let remaining = ensure_active_tabs_loaded().await;
        if should_close_offscreen(&remaining) {
            close_offscreen_if_open().await;
        }
        return Ok(false);
    }

    let (settings, _) = effective_settings_for_tab(tab_id).await;
    let resp =
        match send_to_offscreen(OffscreenCommand::Start { tab_id, stream_id, settings }).await {
            Ok(resp) => resp,
            Err(err) => {
                drop(guard);
                let remaining = ensure_active_tabs_loaded().await;
                if should_close_offscreen(&remaining) {
                    close_offscreen_if_open().await;
                }
                return Err(err);
            }
        };

    match from_js::<OffscreenEvent>(resp) {
        Ok(OffscreenEvent::Started { tab_id: started_id }) if started_id == tab_id => {}
        Ok(OffscreenEvent::Failed { message, .. }) => {
            drop(guard);
            let remaining = ensure_active_tabs_loaded().await;
            if should_close_offscreen(&remaining) {
                close_offscreen_if_open().await;
            }
            return Err(JsValue::from_str(&message));
        }
        _ => {
            drop(guard);
            let remaining = ensure_active_tabs_loaded().await;
            if should_close_offscreen(&remaining) {
                close_offscreen_if_open().await;
            }
            return Err(JsValue::from_str("unexpected response from offscreen document"));
        }
    }

    if !STARTING_TABS.with(|cell| cell.borrow().contains(&tab_id)) {
        drop(guard);
        if has_offscreen_document().await.unwrap_or(false) {
            let _ = send_to_offscreen(OffscreenCommand::Stop { tab_id }).await;
        }
        let remaining = ensure_active_tabs_loaded().await;
        if should_close_offscreen(&remaining) {
            close_offscreen_if_open().await;
        }
        return Ok(false);
    }

    let (latest, _) = effective_settings_for_tab(tab_id).await;
    if latest != settings {
        let _ = send_to_offscreen(OffscreenCommand::UpdateSettings {
            tab_id: Some(tab_id),
            exclude_tabs: Vec::new(),
            settings: latest,
        })
        .await;
    }
    if METER_TAB.with(|cell| *cell.borrow() == Some(tab_id)) {
        let _ = send_to_offscreen(OffscreenCommand::SetMeterTab { tab_id: Some(tab_id) }).await;
    }
    add_active_tab(tab_id).await;
    drop(guard);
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
    crate::set_js_prop(&filter, "contextTypes", &types)?;
    let contexts_val = JsFuture::from(chrome::runtime_get_contexts(&filter)).await?;
    let contexts: js_sys::Array = contexts_val.dyn_into()?;
    Ok(contexts.length() > 0)
}

fn pending_ready_promise() -> Option<js_sys::Promise> {
    PENDING_READY.with(|cell| cell.borrow().as_ref().map(|p| p.promise.clone()))
}

/// Create the offscreen document if it does not exist yet, then wait for
/// its `OffscreenEvent::Ready`.
async fn ensure_offscreen_document() -> Result<(), JsValue> {
    if let Some(promise) = pending_ready_promise() {
        let _ = JsFuture::from(promise).await?;
        return Ok(());
    }

    if has_offscreen_document().await? {
        if let Some(promise) = pending_ready_promise() {
            let _ = JsFuture::from(promise).await?;
        }
        return Ok(());
    }

    if let Some(promise) = pending_ready_promise() {
        let _ = JsFuture::from(promise).await?;
        return Ok(());
    }

    let mut resolve_fn: Option<js_sys::Function> = None;
    let mut reject_fn: Option<js_sys::Function> = None;
    let ready_promise = js_sys::Promise::new(&mut |resolve, reject| {
        resolve_fn = Some(resolve);
        reject_fn = Some(reject);
    });
    NOOP_CATCH.with(|cb| {
        let _ = ready_promise.catch(cb);
    });
    if let (Some(resolve), Some(reject)) = (resolve_fn, reject_fn) {
        PENDING_READY.with(|cell| {
            *cell.borrow_mut() =
                Some(PendingReady { promise: ready_promise.clone(), resolve, reject });
        });
    }

    let params = js_sys::Object::new();
    crate::set_js_prop(&params, "url", &JsValue::from_str("offscreen.html"))?;
    let reasons = js_sys::Array::of1(&JsValue::from_str("USER_MEDIA"));
    crate::set_js_prop(&params, "reasons", &reasons)?;
    crate::set_js_prop(&params, "justification", &JsValue::from_str("Convert tab audio to mono"))?;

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
    let _ = crate::set_js_prop(&text_details, "tabId", &JsValue::from_f64(tab_id as f64));
    let _ = crate::set_js_prop(
        &text_details,
        "text",
        &JsValue::from_str(if active { "M" } else { "" }),
    );
    let text_fut = JsFuture::from(chrome::action_set_badge_text(&text_details));

    let color_fut = if active {
        let color_details = js_sys::Object::new();
        let _ = crate::set_js_prop(&color_details, "tabId", &JsValue::from_f64(tab_id as f64));
        let _ = crate::set_js_prop(&color_details, "color", &JsValue::from_str("#0e7490"));
        Some(JsFuture::from(chrome::action_set_badge_background_color(&color_details)))
    } else {
        None
    };

    let _ = text_fut.await;
    if let Some(color_fut) = color_fut {
        let _ = color_fut.await;
    }
}
