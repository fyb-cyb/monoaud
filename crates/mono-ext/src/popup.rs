//! Popup UI logic. The markup lives in `extension/popup/popup.html`;
//! Rust wires up events and talks to the service worker.

use wasm_bindgen::{closure::Closure, prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};

use crate::{
    chrome,
    messages::{
        envelope_to_js, from_js, js_err_to_string, target, MonoMode, PopupRequest, PopupResponse,
        Settings, TabId, ThemeMode,
    },
};

const MODES: [MonoMode; 4] =
    [MonoMode::Average, MonoMode::EqualPower, MonoMode::LeftOnly, MonoMode::RightOnly];
const THEMES: [ThemeMode; 3] = [ThemeMode::Auto, ThemeMode::Light, ThemeMode::Dark];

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

fn i18n_or(key: &str, fallback: &str) -> String {
    let msg = chrome::i18n_get_message(key);
    if msg.is_empty() {
        fallback.to_string()
    } else {
        msg
    }
}

fn apply_i18n(doc: &web_sys::Document) {
    if let Some(root) = doc.document_element() {
        let dir = chrome::i18n_get_message("@@bidi_dir");
        if dir == "rtl" || dir == "ltr" {
            let _ = root.set_attribute("dir", &dir);
        }
        let ui_locale = chrome::i18n_get_message("@@ui_locale");
        if !ui_locale.is_empty() {
            let _ = root.set_attribute("lang", &ui_locale.replace('_', "-"));
        }
    }

    doc.set_title(&i18n_or("extName", "MonoAud"));

    if let Ok(nodes) = doc.query_selector_all("[data-i18n]") {
        for i in 0..nodes.length() {
            let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) else {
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

    if let Ok(nodes) = doc.query_selector_all("[data-i18n-title]") {
        for i in 0..nodes.length() {
            let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) else {
                continue;
            };
            if let Some(key) = el.get_attribute("data-i18n-title") {
                let msg = chrome::i18n_get_message(&key);
                if !msg.is_empty() {
                    let _ = el.set_attribute("title", &msg);
                    let _ = el.set_attribute("aria-label", &msg);
                }
            }
        }
    }

    if let Ok(nodes) = doc.query_selector_all("[data-i18n-aria-label]") {
        for i in 0..nodes.length() {
            let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) else {
                continue;
            };
            if let Some(key) = el.get_attribute("data-i18n-aria-label") {
                let msg = chrome::i18n_get_message(&key);
                if !msg.is_empty() {
                    let _ = el.set_attribute("aria-label", &msg);
                }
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

    if let Ok(mode_btns) = doc.query_selector_all("#mode-group .mode-btn") {
        for i in 0..mode_btns.length() {
            let Some(el) = mode_btns.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok())
            else {
                continue;
            };
            let Some(mode_str) = el.get_attribute("data-mode") else {
                continue;
            };
            let mode = MonoMode::from_str_lossy(&mode_str);
            let doc_cb = doc.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                render_mode(&doc_cb, mode);
                apply_and_send_settings(&doc_cb, true);
            });
            el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    if let Some(mode_group) = doc.get_element_by_id("mode-group") {
        let doc_cb = doc.clone();
        let cb =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
                let step = match ev.key().as_str() {
                    "ArrowRight" | "ArrowDown" => 1isize,
                    "ArrowLeft" | "ArrowUp" => -1isize,
                    _ => return,
                };
                ev.prevent_default();
                let current = read_mode(&doc_cb);
                let idx = MODES.iter().position(|&m| m == current).unwrap_or(0) as isize;
                let next_idx = (idx + step).rem_euclid(MODES.len() as isize) as usize;
                let next_mode = MODES[next_idx];
                render_mode(&doc_cb, next_mode);
                focus_mode_button(&doc_cb, next_mode);
                apply_and_send_settings(&doc_cb, true);
            });
        mode_group.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    for (id, event_name, persist_sync) in [
        ("balance", "input", false),
        ("balance", "change", true),
        ("gain", "input", false),
        ("gain", "change", true),
        ("soft-clip", "change", true),
    ] {
        if let Some(el) = doc.get_element_by_id(id) {
            let doc_cb = doc.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                apply_and_send_settings(&doc_cb, persist_sync);
            });
            el.add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    for (trigger_id, event_name, input_id, default_val) in [
        ("balance-value", "click", "balance", "0.50"),
        ("balance", "dblclick", "balance", "0.50"),
        ("gain-value", "click", "gain", "1.00"),
        ("gain", "dblclick", "gain", "1.00"),
    ] {
        if let Some(el) = doc.get_element_by_id(trigger_id) {
            let doc_cb = doc.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                set_range_value(&doc_cb, input_id, default_val);
                apply_and_send_settings(&doc_cb, true);
            });
            el.add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    if let Some(reset_btn) = doc.get_element_by_id("reset-settings") {
        let doc_cb = doc.clone();
        let cb = Closure::<dyn FnMut()>::new(move || {
            let defaults = Settings { theme: read_theme(&doc_cb), ..Settings::default() };
            render_settings(&doc_cb, &defaults);
            send_settings(defaults, true);
        });
        reset_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    if let Ok(theme_btns) = doc.query_selector_all("#theme-group .theme-btn") {
        for i in 0..theme_btns.length() {
            let Some(el) = theme_btns.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok())
            else {
                continue;
            };
            let Some(theme_str) = el.get_attribute("data-theme-mode") else {
                continue;
            };
            let theme = ThemeMode::from_str_lossy(&theme_str);
            let doc_cb = doc.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                render_theme(&doc_cb, theme);
                apply_and_send_settings(&doc_cb, true);
            });
            el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    if let Some(theme_group) = doc.get_element_by_id("theme-group") {
        let doc_cb = doc.clone();
        let cb =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
                let step = match ev.key().as_str() {
                    "ArrowRight" | "ArrowDown" => 1isize,
                    "ArrowLeft" | "ArrowUp" => -1isize,
                    _ => return,
                };
                ev.prevent_default();
                let current = read_theme(&doc_cb);
                let idx = THEMES.iter().position(|&t| t == current).unwrap_or(0) as isize;
                let next_idx = (idx + step).rem_euclid(THEMES.len() as isize) as usize;
                let next_theme = THEMES[next_idx];
                render_theme(&doc_cb, next_theme);
                focus_theme_button(&doc_cb, next_theme);
                apply_and_send_settings(&doc_cb, true);
            });
        theme_group.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    Ok(())
}

fn apply_and_send_settings(doc: &web_sys::Document, persist_sync: bool) {
    let settings = read_settings(doc);
    render_readouts(doc, &settings);
    send_settings(settings, persist_sync);
}

fn send_settings(settings: Settings, persist_sync: bool) {
    spawn_local(async move {
        if let Ok(msg) = envelope_to_js(
            target::BACKGROUND,
            PopupRequest::UpdateSettings { settings, persist_sync },
        ) {
            let _ = JsFuture::from(chrome::runtime_send_message(&msg)).await;
        }
    });
}

fn render_status(doc: &web_sys::Document, active: bool) {
    if let Some(status) = doc.get_element_by_id("status") {
        let (key, fallback) = if active { ("statusOn", "Mono") } else { ("statusOff", "Off") };
        status.set_text_content(Some(&i18n_or(key, fallback)));
        set_class(&status, "active", active);
    }

    if let Some(toggle) = doc.get_element_by_id("toggle") {
        set_class(&toggle, "active", active);
        let _ = toggle.set_attribute("aria-pressed", if active { "true" } else { "false" });
    }

    if let Some(title) = doc.get_element_by_id("toggle-title") {
        let (key, fallback) =
            if active { ("toggleDisable", "Mono active") } else { ("toggleEnable", "Enable mono") };
        title.set_text_content(Some(&i18n_or(key, fallback)));
    }

    if let Some(hint) = doc.get_element_by_id("toggle-hint") {
        let (key, fallback) = if active {
            ("toggleDisableHint", "Click to return to stereo")
        } else {
            ("toggleEnableHint", "Mix this tab's audio to mono")
        };
        hint.set_text_content(Some(&i18n_or(key, fallback)));
    }
}

fn render_settings(doc: &web_sys::Document, settings: &Settings) {
    render_theme(doc, settings.theme);
    render_mode(doc, settings.mode);
    set_range_value(doc, "balance", &format!("{:.2}", settings.balance));
    set_range_value(doc, "gain", &format!("{:.2}", settings.gain));
    if let Some(clip_el) = doc
        .get_element_by_id("soft-clip")
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        clip_el.set_checked(settings.soft_clip);
    }
    render_readouts(doc, settings);
}

fn render_theme(doc: &web_sys::Document, theme: ThemeMode) {
    let target_theme = theme.as_str();
    if let Some(root) = doc.document_element() {
        let _ = root.set_attribute("data-theme", target_theme);
    }
    let Ok(btns) = doc.query_selector_all("#theme-group .theme-btn") else {
        return;
    };
    for i in 0..btns.length() {
        let Some(el) = btns.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) else {
            continue;
        };
        let is_selected = el.get_attribute("data-theme-mode").as_deref() == Some(target_theme);
        let _ = el.set_attribute("aria-checked", if is_selected { "true" } else { "false" });
        let _ = el.set_attribute("tabindex", if is_selected { "0" } else { "-1" });
    }
}

fn focus_theme_button(doc: &web_sys::Document, theme: ThemeMode) {
    let selector = format!(r#"#theme-group .theme-btn[data-theme-mode="{}"]"#, theme.as_str());
    if let Ok(Some(el)) = doc.query_selector(&selector) {
        if let Ok(html_el) = el.dyn_into::<web_sys::HtmlElement>() {
            let _ = html_el.focus();
        }
    }
}

fn render_mode(doc: &web_sys::Document, mode: MonoMode) {
    let target_mode = mode.as_str();
    let Ok(btns) = doc.query_selector_all("#mode-group .mode-btn") else {
        return;
    };
    for i in 0..btns.length() {
        let Some(el) = btns.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) else {
            continue;
        };
        let is_selected = el.get_attribute("data-mode").as_deref() == Some(target_mode);
        let _ = el.set_attribute("aria-checked", if is_selected { "true" } else { "false" });
        let _ = el.set_attribute("tabindex", if is_selected { "0" } else { "-1" });
    }
}

fn focus_mode_button(doc: &web_sys::Document, mode: MonoMode) {
    let selector = format!(r#"#mode-group .mode-btn[data-mode="{}"]"#, mode.as_str());
    if let Ok(Some(el)) = doc.query_selector(&selector) {
        if let Ok(html_el) = el.dyn_into::<web_sys::HtmlElement>() {
            let _ = html_el.focus();
        }
    }
}

fn render_readouts(doc: &web_sys::Document, settings: &Settings) {
    let pct = ((settings.balance - 0.5) * 200.0).round() as i32;
    let balance_text = if pct.abs() <= 2 {
        "50 / 50".to_string()
    } else if pct < 0 {
        format!("L {}%", -pct)
    } else {
        format!("R {pct}%")
    };

    if let Some(el) = doc.get_element_by_id("balance-value") {
        el.set_text_content(Some(&balance_text));
    }

    if let Some(bal_el) = doc.get_element_by_id("balance") {
        let _ = bal_el.set_attribute("aria-valuetext", &balance_text);
        let pos = settings.balance * 100.0;
        let (start, end) = if pos < 50.0 { (pos, 50.0) } else { (50.0, pos) };
        set_css_prop(&bal_el, "--fill-start", &format!("{start:.2}%"));
        set_css_prop(&bal_el, "--fill-end", &format!("{end:.2}%"));
        set_class(&bal_el, "is-left", pct < -2);
        set_class(&bal_el, "is-right", pct > 2);
    }

    let gain_pct = (settings.gain * 100.0).round() as i32;
    let gain_text = format!("{gain_pct}%");
    if let Some(el) = doc.get_element_by_id("gain-value") {
        el.set_text_content(Some(&gain_text));
    }

    if let Some(gain_el) = doc.get_element_by_id("gain") {
        let _ = gain_el.set_attribute("aria-valuetext", &gain_text);
        let fill = (settings.gain / 2.0 * 100.0).clamp(0.0, 100.0);
        set_css_prop(&gain_el, "--fill-pct", &format!("{fill:.2}%"));
    }

    if let Some(gain_field) = doc.get_element_by_id("gain-field") {
        set_class(&gain_field, "boosted", settings.gain > 1.005);
    }

    if let Some(reset_btn) = doc.get_element_by_id("reset-settings") {
        if is_default_settings(settings) {
            let _ = reset_btn.set_attribute("hidden", "");
        } else {
            let _ = reset_btn.remove_attribute("hidden");
        }
    }
}

fn is_default_settings(settings: &Settings) -> bool {
    let def = Settings::default();
    settings.mode == def.mode
        && (settings.balance - def.balance).abs() <= 0.005
        && (settings.gain - def.gain).abs() <= 0.005
        && settings.soft_clip == def.soft_clip
}

fn read_theme(doc: &web_sys::Document) -> ThemeMode {
    doc.query_selector(r#"#theme-group .theme-btn[aria-checked="true"]"#)
        .ok()
        .flatten()
        .and_then(|el| el.get_attribute("data-theme-mode"))
        .map(|s| ThemeMode::from_str_lossy(&s))
        .unwrap_or_default()
}

fn read_mode(doc: &web_sys::Document) -> MonoMode {
    doc.query_selector(r#"#mode-group .mode-btn[aria-checked="true"]"#)
        .ok()
        .flatten()
        .and_then(|el| el.get_attribute("data-mode"))
        .map(|s| MonoMode::from_str_lossy(&s))
        .unwrap_or_default()
}

fn read_settings(doc: &web_sys::Document) -> Settings {
    let theme = read_theme(doc);
    let mode = read_mode(doc);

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

    Settings { mode, balance, gain, soft_clip, theme }.sanitized()
}

fn set_range_value(doc: &web_sys::Document, id: &str, value: &str) {
    if let Some(input) =
        doc.get_element_by_id(id).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        input.set_value(value);
    }
}

fn set_class(el: &web_sys::Element, class_name: &str, enabled: bool) {
    let _ = if enabled {
        el.class_list().add_1(class_name)
    } else {
        el.class_list().remove_1(class_name)
    };
}

fn set_css_prop(el: &web_sys::Element, name: &str, value: &str) {
    if let Some(html_el) = el.dyn_ref::<web_sys::HtmlElement>() {
        let _ = html_el.style().set_property(name, value);
    }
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
    if let Some(text_el) = doc.get_element_by_id("error-text") {
        text_el.set_text_content(Some(msg));
    }
    if let Some(el) = doc.get_element_by_id("error") {
        if doc.get_element_by_id("error-text").is_none() {
            el.set_text_content(Some(msg));
        }
        let _ = el.remove_attribute("hidden");
    }
}

fn clear_error(doc: &web_sys::Document) {
    if let Some(text_el) = doc.get_element_by_id("error-text") {
        text_el.set_text_content(Some(""));
    }
    if let Some(el) = doc.get_element_by_id("error") {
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
