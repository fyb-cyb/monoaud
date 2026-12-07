//! Popup UI logic. The markup lives in `extension/popup/popup.html`;
//! Rust wires up events and talks to the service worker.

use std::{borrow::Cow, cell::Cell, rc::Rc};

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

struct PopupDom {
    root: Option<web_sys::Element>,
    status: Option<web_sys::Element>,
    toggle: Option<web_sys::HtmlButtonElement>,
    toggle_title: Option<web_sys::Element>,
    toggle_hint: Option<web_sys::Element>,
    balance: Option<web_sys::HtmlInputElement>,
    balance_value: Option<web_sys::Element>,
    gain: Option<web_sys::HtmlInputElement>,
    gain_value: Option<web_sys::Element>,
    gain_field: Option<web_sys::Element>,
    soft_clip: Option<web_sys::HtmlInputElement>,
    reset_settings: Option<web_sys::Element>,
    mode_group: Option<web_sys::Element>,
    mode_buttons: Vec<(MonoMode, web_sys::Element)>,
    theme_group: Option<web_sys::Element>,
    theme_buttons: Vec<(ThemeMode, web_sys::Element)>,
    error: Option<web_sys::Element>,
    error_text: Option<web_sys::Element>,
    current_mode: Cell<MonoMode>,
    current_theme: Cell<ThemeMode>,
}

impl PopupDom {
    fn resolve(doc: &web_sys::Document) -> Self {
        let get_input = |id: &str| {
            doc.get_element_by_id(id).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
        };

        let mut mode_buttons = Vec::new();
        if let Ok(nodes) = doc.query_selector_all("#mode-group .mode-btn") {
            for i in 0..nodes.length() {
                if let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok())
                {
                    if let Some(mode_str) = el.get_attribute("data-mode") {
                        mode_buttons.push((MonoMode::from_str_lossy(&mode_str), el));
                    }
                }
            }
        }

        let mut theme_buttons = Vec::new();
        if let Ok(nodes) = doc.query_selector_all("#theme-group .theme-btn") {
            for i in 0..nodes.length() {
                if let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok())
                {
                    if let Some(theme_str) = el.get_attribute("data-theme-mode") {
                        theme_buttons.push((ThemeMode::from_str_lossy(&theme_str), el));
                    }
                }
            }
        }

        Self {
            root: doc.document_element(),
            status: doc.get_element_by_id("status"),
            toggle: doc
                .get_element_by_id("toggle")
                .and_then(|e| e.dyn_into::<web_sys::HtmlButtonElement>().ok()),
            toggle_title: doc.get_element_by_id("toggle-title"),
            toggle_hint: doc.get_element_by_id("toggle-hint"),
            balance: get_input("balance"),
            balance_value: doc.get_element_by_id("balance-value"),
            gain: get_input("gain"),
            gain_value: doc.get_element_by_id("gain-value"),
            gain_field: doc.get_element_by_id("gain-field"),
            soft_clip: get_input("soft-clip"),
            reset_settings: doc.get_element_by_id("reset-settings"),
            mode_group: doc.get_element_by_id("mode-group"),
            mode_buttons,
            theme_group: doc.get_element_by_id("theme-group"),
            theme_buttons,
            error: doc.get_element_by_id("error"),
            error_text: doc.get_element_by_id("error-text"),
            current_mode: Cell::new(MonoMode::default()),
            current_theme: Cell::new(ThemeMode::default()),
        }
    }
}

/// Called by `popup/popup.js` after wasm init.
#[wasm_bindgen]
pub async fn popup_start() -> Result<(), JsValue> {
    crate::init_common();

    let window = web_sys::window().ok_or_else(|| JsValue::from_str("missing window"))?;
    let doc = window.document().ok_or_else(|| JsValue::from_str("missing document"))?;

    apply_i18n(&doc);
    let dom = Rc::new(PopupDom::resolve(&doc));

    let tab_id = match chrome::query_active_tab_id().await {
        Ok(id) => id,
        Err(err) => {
            show_error(&dom, &js_err_to_string(err));
            return Ok(());
        }
    };

    match send_request(PopupRequest::GetStatus { tab_id }).await {
        Ok(PopupResponse::Status { active, settings, .. }) => {
            render_status(&dom, active);
            render_settings(&dom, &settings);
        }
        Ok(PopupResponse::Error { message }) => show_error(&dom, &message),
        Err(err) => show_error(&dom, &js_err_to_string(err)),
    }

    wire_events(&dom, tab_id)?;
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

fn apply_i18n_selector<F>(doc: &web_sys::Document, selector: &str, attr: &str, mut apply: F)
where
    F: FnMut(&web_sys::Element, &str),
{
    let Ok(nodes) = doc.query_selector_all(selector) else {
        return;
    };
    for i in 0..nodes.length() {
        let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) else {
            continue;
        };
        if let Some(key) = el.get_attribute(attr) {
            let msg = chrome::i18n_get_message(&key);
            if !msg.is_empty() {
                apply(&el, &msg);
            }
        }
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

    apply_i18n_selector(doc, "[data-i18n]", "data-i18n", |el, msg| {
        el.set_text_content(Some(msg));
    });
    apply_i18n_selector(doc, "[data-i18n-title]", "data-i18n-title", |el, msg| {
        let _ = el.set_attribute("title", msg);
        let _ = el.set_attribute("aria-label", msg);
    });
    apply_i18n_selector(doc, "[data-i18n-aria-label]", "data-i18n-aria-label", |el, msg| {
        let _ = el.set_attribute("aria-label", msg);
    });
}

fn wire_events(dom: &Rc<PopupDom>, tab_id: TabId) -> Result<(), JsValue> {
    if let Some(toggle_el) = &dom.toggle {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            let dom = Rc::clone(&dom_cb);
            spawn_local(async move {
                set_toggle_disabled(&dom, true);
                clear_error(&dom);
                match send_request(PopupRequest::Toggle { tab_id }).await {
                    Ok(PopupResponse::Status { active, settings, .. }) => {
                        render_status(&dom, active);
                        render_settings(&dom, &settings);
                    }
                    Ok(PopupResponse::Error { message }) => show_error(&dom, &message),
                    Err(err) => show_error(&dom, &js_err_to_string(err)),
                }
                set_toggle_disabled(&dom, false);
            });
        });
        toggle_el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    for &(mode, ref el) in &dom.mode_buttons {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            render_mode(&dom_cb, mode);
            apply_and_send_settings(&dom_cb, true);
        });
        el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    if let Some(mode_group) = &dom.mode_group {
        let dom_cb = Rc::clone(dom);
        let cb =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
                let step = match ev.key().as_str() {
                    "ArrowRight" | "ArrowDown" => 1isize,
                    "ArrowLeft" | "ArrowUp" => -1isize,
                    _ => return,
                };
                ev.prevent_default();
                let current = dom_cb.current_mode.get();
                let idx = MODES.iter().position(|&m| m == current).unwrap_or(0) as isize;
                let next_idx = (idx + step).rem_euclid(MODES.len() as isize) as usize;
                let next_mode = MODES[next_idx];
                render_mode(&dom_cb, next_mode);
                focus_mode_button(&dom_cb, next_mode);
                apply_and_send_settings(&dom_cb, true);
            });
        mode_group.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    let input_controls: [(Option<&web_sys::HtmlInputElement>, &str, bool); 5] = [
        (dom.balance.as_ref(), "input", false),
        (dom.balance.as_ref(), "change", true),
        (dom.gain.as_ref(), "input", false),
        (dom.gain.as_ref(), "change", true),
        (dom.soft_clip.as_ref(), "change", true),
    ];
    for (el, event_name, persist_sync) in input_controls {
        if let Some(el) = el {
            let dom_cb = Rc::clone(dom);
            let cb = Closure::<dyn FnMut()>::new(move || {
                apply_and_send_settings(&dom_cb, persist_sync);
            });
            el.add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    let reset_triggers: [(
        &Option<web_sys::EventTarget>,
        &Option<web_sys::HtmlInputElement>,
        &str,
        &str,
    ); 4] = [
        (&dom.balance_value.as_ref().map(|e| e.clone().into()), &dom.balance, "click", "0.50"),
        (&dom.balance.as_ref().map(|e| e.clone().into()), &dom.balance, "dblclick", "0.50"),
        (&dom.gain_value.as_ref().map(|e| e.clone().into()), &dom.gain, "click", "1.00"),
        (&dom.gain.as_ref().map(|e| e.clone().into()), &dom.gain, "dblclick", "1.00"),
    ];
    for (trigger, target_input, event_name, default_val) in reset_triggers {
        if let (Some(trigger_el), Some(input_el)) = (trigger, target_input) {
            let dom_cb = Rc::clone(dom);
            let input_el = input_el.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                input_el.set_value(default_val);
                apply_and_send_settings(&dom_cb, true);
            });
            trigger_el.add_event_listener_with_callback(event_name, cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    if let Some(reset_btn) = &dom.reset_settings {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            let defaults = Settings { theme: dom_cb.current_theme.get(), ..Settings::default() };
            render_settings(&dom_cb, &defaults);
            send_settings(defaults, true);
        });
        reset_btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    for &(theme, ref el) in &dom.theme_buttons {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            render_theme(&dom_cb, theme);
            apply_and_send_settings(&dom_cb, true);
        });
        el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    if let Some(theme_group) = &dom.theme_group {
        let dom_cb = Rc::clone(dom);
        let cb =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
                let step = match ev.key().as_str() {
                    "ArrowRight" | "ArrowDown" => 1isize,
                    "ArrowLeft" | "ArrowUp" => -1isize,
                    _ => return,
                };
                ev.prevent_default();
                let current = dom_cb.current_theme.get();
                let idx = THEMES.iter().position(|&t| t == current).unwrap_or(0) as isize;
                let next_idx = (idx + step).rem_euclid(THEMES.len() as isize) as usize;
                let next_theme = THEMES[next_idx];
                render_theme(&dom_cb, next_theme);
                focus_theme_button(&dom_cb, next_theme);
                apply_and_send_settings(&dom_cb, true);
            });
        theme_group.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    Ok(())
}

fn apply_and_send_settings(dom: &PopupDom, persist_sync: bool) {
    let settings = read_settings(dom);
    render_readouts(dom, &settings);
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

fn render_status(dom: &PopupDom, active: bool) {
    if let Some(status) = &dom.status {
        let (key, fallback) = if active { ("statusOn", "Mono") } else { ("statusOff", "Off") };
        status.set_text_content(Some(&i18n_or(key, fallback)));
        set_class(status, "active", active);
    }

    if let Some(toggle) = &dom.toggle {
        set_class(toggle, "active", active);
        let _ = toggle.set_attribute("aria-pressed", if active { "true" } else { "false" });
    }

    if let Some(title) = &dom.toggle_title {
        let (key, fallback) =
            if active { ("toggleDisable", "Mono active") } else { ("toggleEnable", "Enable mono") };
        title.set_text_content(Some(&i18n_or(key, fallback)));
    }

    if let Some(hint) = &dom.toggle_hint {
        let (key, fallback) = if active {
            ("toggleDisableHint", "Click to return to stereo")
        } else {
            ("toggleEnableHint", "Mix this tab's audio to mono")
        };
        hint.set_text_content(Some(&i18n_or(key, fallback)));
    }
}

fn render_settings(dom: &PopupDom, settings: &Settings) {
    render_theme(dom, settings.theme);
    render_mode(dom, settings.mode);
    if let Some(balance) = &dom.balance {
        balance.set_value(&format!("{:.2}", settings.balance));
    }
    if let Some(gain) = &dom.gain {
        gain.set_value(&format!("{:.2}", settings.gain));
    }
    if let Some(clip_el) = &dom.soft_clip {
        clip_el.set_checked(settings.soft_clip);
    }
    render_readouts(dom, settings);
}

fn render_theme(dom: &PopupDom, theme: ThemeMode) {
    dom.current_theme.set(theme);
    if let Some(root) = &dom.root {
        let _ = root.set_attribute("data-theme", theme.as_str());
    }
    for (btn_theme, el) in &dom.theme_buttons {
        let is_selected = *btn_theme == theme;
        let _ = el.set_attribute("aria-checked", if is_selected { "true" } else { "false" });
        let _ = el.set_attribute("tabindex", if is_selected { "0" } else { "-1" });
    }
}

fn focus_theme_button(dom: &PopupDom, theme: ThemeMode) {
    if let Some((_, el)) = dom.theme_buttons.iter().find(|(t, _)| *t == theme) {
        if let Some(html_el) = el.dyn_ref::<web_sys::HtmlElement>() {
            let _ = html_el.focus();
        }
    }
}

fn render_mode(dom: &PopupDom, mode: MonoMode) {
    dom.current_mode.set(mode);
    for (btn_mode, el) in &dom.mode_buttons {
        let is_selected = *btn_mode == mode;
        let _ = el.set_attribute("aria-checked", if is_selected { "true" } else { "false" });
        let _ = el.set_attribute("tabindex", if is_selected { "0" } else { "-1" });
    }
}

fn focus_mode_button(dom: &PopupDom, mode: MonoMode) {
    if let Some((_, el)) = dom.mode_buttons.iter().find(|(m, _)| *m == mode) {
        if let Some(html_el) = el.dyn_ref::<web_sys::HtmlElement>() {
            let _ = html_el.focus();
        }
    }
}

fn render_readouts(dom: &PopupDom, settings: &Settings) {
    let pct = ((settings.balance - 0.5) * 200.0).round() as i32;
    let balance_text: Cow<'static, str> = if pct.abs() <= 2 {
        Cow::Borrowed("50 / 50")
    } else if pct < 0 {
        Cow::Owned(format!("L {}%", -pct))
    } else {
        Cow::Owned(format!("R {pct}%"))
    };

    if let Some(el) = &dom.balance_value {
        el.set_text_content(Some(&balance_text));
    }

    if let Some(bal_el) = &dom.balance {
        let _ = bal_el.set_attribute("aria-valuetext", &balance_text);
        let pos = settings.balance * 100.0;
        let (start, end) = if pos < 50.0 { (pos, 50.0) } else { (50.0, pos) };
        set_css_prop(bal_el, "--fill-start", &format!("{start:.2}%"));
        set_css_prop(bal_el, "--fill-end", &format!("{end:.2}%"));
        set_class(bal_el, "is-left", pct < -2);
        set_class(bal_el, "is-right", pct > 2);
    }

    let gain_pct = (settings.gain * 100.0).round() as i32;
    let gain_text = format!("{gain_pct}%");
    if let Some(el) = &dom.gain_value {
        el.set_text_content(Some(&gain_text));
    }

    if let Some(gain_el) = &dom.gain {
        let _ = gain_el.set_attribute("aria-valuetext", &gain_text);
        let fill = (settings.gain / 2.0 * 100.0).clamp(0.0, 100.0);
        set_css_prop(gain_el, "--fill-pct", &format!("{fill:.2}%"));
    }

    if let Some(gain_field) = &dom.gain_field {
        set_class(gain_field, "boosted", settings.gain > 1.005);
    }

    if let Some(reset_btn) = &dom.reset_settings {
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

fn read_settings(dom: &PopupDom) -> Settings {
    let theme = dom.current_theme.get();
    let mode = dom.current_mode.get();

    let balance = dom
        .balance
        .as_ref()
        .and_then(|el| el.value().parse::<f32>().ok())
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);

    let gain = dom
        .gain
        .as_ref()
        .and_then(|el| el.value().parse::<f32>().ok())
        .unwrap_or(1.0)
        .clamp(0.0, 2.0);

    let soft_clip = dom.soft_clip.as_ref().is_some_and(|el| el.checked());

    Settings { mode, balance, gain, soft_clip, theme }.sanitized()
}

fn set_class(el: &web_sys::Element, class_name: &str, enabled: bool) {
    let _ = if enabled {
        el.class_list().add_1(class_name)
    } else {
        el.class_list().remove_1(class_name)
    };
}

fn set_css_prop(el: &web_sys::HtmlElement, name: &str, value: &str) {
    let _ = el.style().set_property(name, value);
}

fn set_toggle_disabled(dom: &PopupDom, disabled: bool) {
    if let Some(btn) = &dom.toggle {
        btn.set_disabled(disabled);
    }
}

fn show_error(dom: &PopupDom, msg: &str) {
    if let Some(text_el) = &dom.error_text {
        text_el.set_text_content(Some(msg));
    }
    if let Some(el) = &dom.error {
        if dom.error_text.is_none() {
            el.set_text_content(Some(msg));
        }
        let _ = el.remove_attribute("hidden");
    }
}

fn clear_error(dom: &PopupDom) {
    if let Some(text_el) = &dom.error_text {
        text_el.set_text_content(Some(""));
    }
    if let Some(el) = &dom.error {
        let _ = el.set_attribute("hidden", "");
    }
}

async fn send_request(req: PopupRequest) -> Result<PopupResponse, JsValue> {
    let msg = envelope_to_js(target::BACKGROUND, req)?;
    let resp = JsFuture::from(chrome::runtime_send_message(&msg)).await?;
    from_js(resp)
}
