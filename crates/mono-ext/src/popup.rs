//! Popup UI logic. The markup lives in `extension/popup/popup.html`;
//! Rust wires up events and talks to the service worker.

use wasm_bindgen::{closure::Closure, prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};

use crate::{
    chrome,
    messages::{
        envelope_to_js, from_js, js_err_to_string, target, MonoMode, PopupRequest, PopupResponse,
        Settings, TabId,
    },
};

/// Called by `popup/popup.js` after wasm init.
#[wasm_bindgen]
pub async fn popup_start() -> Result<(), JsValue> {
    crate::init_common();

    let window = web_sys::window().ok_or_else(|| JsValue::from_str("missing window"))?;
    let doc = window.document().ok_or_else(|| JsValue::from_str("missing document"))?;

    apply_i18n(&doc);

    let tab_id = match query_active_tab_id().await {
        Ok(id) => id,
        Err(err) => {
            show_error(&doc, &js_err_to_string(err));
            return Ok(());
        }
    };

    match send_request(PopupRequest::GetStatus { tab_id }).await {
        Ok(PopupResponse::Status { active, settings, .. }) => {
            render_status(&doc, active);
            render_settings(&doc, &settings);
        }
        Ok(PopupResponse::Error { message }) => show_error(&doc, &message),
        Err(err) => show_error(&doc, &js_err_to_string(err)),
    }

    wire_events(&doc, tab_id)?;
    Ok(())
}

fn apply_i18n(doc: &web_sys::Document) {
    let Ok(nodes) = doc.query_selector_all("[data-i18n]") else {
        return;
    };
    for i in 0..nodes.length() {
        let Some(node) = nodes.item(i) else {
            continue;
        };
        let Ok(el) = node.dyn_into::<web_sys::Element>() else {
            continue;
        };
        if let Some(key) = el.get_attribute("data-i18n") {
            let msg = chrome::i18n_get_message(&key);
            if !msg.is_empty() {
                el.set_text_content(Some(&msg));
            }
        }
    }
}

fn wire_events(doc: &web_sys::Document, tab_id: TabId) -> Result<(), JsValue> {
    if let Some(toggle_el) = doc.get_element_by_id("toggle") {
        let doc_cb = doc.clone();
        let cb = Closure::<dyn FnMut()>::new(move || {
            let doc = doc_cb.clone();
            spawn_local(async move {
                set_toggle_disabled(&doc, true);
                clear_error(&doc);
                match send_request(PopupRequest::Toggle { tab_id }).await {
                    Ok(PopupResponse::Status { active, settings, .. }) => {
                        render_status(&doc, active);
                        render_settings(&doc, &settings);
                    }
                    Ok(PopupResponse::Error { message }) => show_error(&doc, &message),
                    Err(err) => show_error(&doc, &js_err_to_string(err)),
                }
                set_toggle_disabled(&doc, false);
            });
        });
        toggle_el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    for (id, event_name) in
        [("mode", "change"), ("balance", "input"), ("gain", "input"), ("soft-clip", "change")]
    {
        if let Some(el) = doc.get_element_by_id(id) {
            let doc_cb = doc.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let doc = doc_cb.clone();
                let settings = read_settings(&doc);
                render_readouts(&doc, &settings);
                spawn_local(async move {
                    if let Ok(msg) = envelope_to_js(
                        target::BACKGROUND,
                        PopupRequest::UpdateSettings { settings },
                    ) {
                        let _ = JsFuture::from(chrome::runtime_send_message(&msg)).await;
                    }
                });
            });
            el.add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    Ok(())
}

fn render_status(doc: &web_sys::Document, active: bool) {
    if let Some(status) = doc.get_element_by_id("status") {
        let key = if active { "statusOn" } else { "statusOff" };
        let label = chrome::i18n_get_message(key);
        let fallback = if active { "Mono" } else { "Off" };
        status.set_text_content(Some(if label.is_empty() { fallback } else { &label }));
        let _ = if active {
            status.class_list().add_1("active")
        } else {
            status.class_list().remove_1("active")
        };
    }

    if let Some(toggle) = doc.get_element_by_id("toggle") {
        let _ = if active {
            toggle.class_list().add_1("active")
        } else {
            toggle.class_list().remove_1("active")
        };
        let _ = toggle.set_attribute("aria-pressed", if active { "true" } else { "false" });
    }
}

fn render_settings(doc: &web_sys::Document, settings: &Settings) {
    if let Some(mode_el) =
        doc.get_element_by_id("mode").and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok())
    {
        mode_el.set_value(settings.mode.as_str());
    }
    if let Some(bal_el) = doc
        .get_element_by_id("balance")
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        bal_el.set_value(&format!("{:.2}", settings.balance));
    }
    if let Some(gain_el) =
        doc.get_element_by_id("gain").and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        gain_el.set_value(&format!("{:.2}", settings.gain));
    }
    if let Some(clip_el) = doc
        .get_element_by_id("soft-clip")
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        clip_el.set_checked(settings.soft_clip);
    }
    render_readouts(doc, settings);
}

fn render_readouts(doc: &web_sys::Document, settings: &Settings) {
    if let Some(el) = doc.get_element_by_id("balance-value") {
        let pct = ((settings.balance - 0.5) * 200.0).round() as i32;
        let text = if pct.abs() <= 2 {
            "50 / 50".to_string()
        } else if pct < 0 {
            format!("L {}%", -pct)
        } else {
            format!("R {pct}%")
        };
        el.set_text_content(Some(&text));
    }
    if let Some(el) = doc.get_element_by_id("gain-value") {
        let pct = (settings.gain * 100.0).round() as i32;
        el.set_text_content(Some(&format!("{pct}%")));
    }
}

fn read_settings(doc: &web_sys::Document) -> Settings {
    let mode = doc
        .get_element_by_id("mode")
        .and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok())
        .map(|el| MonoMode::from_str_lossy(&el.value()))
        .unwrap_or_default();

    let balance = doc
        .get_element_by_id("balance")
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
        .and_then(|el| el.value().parse::<f32>().ok())
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);

    let gain = doc
        .get_element_by_id("gain")
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
        .and_then(|el| el.value().parse::<f32>().ok())
        .unwrap_or(1.0)
        .clamp(0.0, 2.0);

    let soft_clip = doc
        .get_element_by_id("soft-clip")
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|el| el.checked())
        .unwrap_or(false);

    Settings { mode, balance, gain, soft_clip }
}

fn set_toggle_disabled(doc: &web_sys::Document, disabled: bool) {
    if let Some(btn) = doc
        .get_element_by_id("toggle")
        .and_then(|e| e.dyn_into::<web_sys::HtmlButtonElement>().ok())
    {
        btn.set_disabled(disabled);
    }
}

fn show_error(doc: &web_sys::Document, msg: &str) {
    if let Some(el) = doc.get_element_by_id("error") {
        el.set_text_content(Some(msg));
        let _ = el.remove_attribute("hidden");
    }
}

fn clear_error(doc: &web_sys::Document) {
    if let Some(el) = doc.get_element_by_id("error") {
        el.set_text_content(Some(""));
        let _ = el.set_attribute("hidden", "");
    }
}

async fn send_request(req: PopupRequest) -> Result<PopupResponse, JsValue> {
    let msg = envelope_to_js(target::BACKGROUND, req)?;
    let resp = JsFuture::from(chrome::runtime_send_message(&msg)).await?;
    from_js(resp)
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
    let first = tabs.get(0);
    let id = js_sys::Reflect::get(&first, &JsValue::from_str("id"))?
        .as_f64()
        .ok_or_else(|| JsValue::from_str("active tab has no id"))?;
    Ok(id as TabId)
}
