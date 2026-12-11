//! Popup UI logic. The markup lives in `extension/popup/popup.html`;
//! Rust wires up events and talks to the service worker.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    rc::Rc,
};

use wasm_bindgen::{closure::Closure, prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};

use crate::{
    chrome,
    messages::{
        envelope_to_js, from_js, js_err_to_string, target, AudioPreset, MeterFrame, MonoMode,
        OutputRoute, PopupRequest, PopupResponse, Settings, TabId, ThemeMode,
    },
};

const MODES: [MonoMode; 4] =
    [MonoMode::Average, MonoMode::EqualPower, MonoMode::LeftOnly, MonoMode::RightOnly];
const THEMES: [ThemeMode; 3] = [ThemeMode::Auto, ThemeMode::Light, ThemeMode::Dark];
const ROUTES: [OutputRoute; 3] = [OutputRoute::Both, OutputRoute::LeftOnly, OutputRoute::RightOnly];
const SCOPES: [bool; 2] = [false, true];
const CLIP_HOLD_MS: f64 = 850.0;

thread_local! {
    static POPUP_DOM: RefCell<Option<Rc<PopupDom>>> = const { RefCell::new(None) };
    static METER_PORT: RefCell<Option<JsValue>> = const { RefCell::new(None) };
}

struct PopupDom {
    window: web_sys::Window,
    root: Option<web_sys::Element>,
    status: Option<web_sys::Element>,
    toggle: Option<web_sys::HtmlButtonElement>,
    toggle_title: Option<web_sys::Element>,
    toggle_hint: Option<web_sys::Element>,
    meter_wrap: Option<web_sys::Element>,
    meter_rms: Option<web_sys::HtmlElement>,
    meter_peak: Option<web_sys::HtmlElement>,
    clip_badge: Option<web_sys::Element>,
    active_tabs_bar: Option<web_sys::Element>,
    active_tabs_text: Option<web_sys::Element>,
    stop_all: Option<web_sys::HtmlButtonElement>,
    settings_card: Option<web_sys::Element>,
    scope_group: Option<web_sys::Element>,
    scope_buttons: Vec<(bool, web_sys::Element)>,
    preset_buttons: Vec<(AudioPreset, web_sys::Element)>,
    balance_field: Option<web_sys::Element>,
    balance: Option<web_sys::HtmlInputElement>,
    balance_value: Option<web_sys::HtmlButtonElement>,
    balance_fill: Option<web_sys::HtmlElement>,
    gain: Option<web_sys::HtmlInputElement>,
    gain_value: Option<web_sys::Element>,
    gain_fill: Option<web_sys::HtmlElement>,
    gain_field: Option<web_sys::Element>,
    soft_clip: Option<web_sys::HtmlInputElement>,
    phase_invert: Option<web_sys::HtmlInputElement>,
    reset_settings: Option<web_sys::Element>,
    mode_group: Option<web_sys::Element>,
    mode_buttons: Vec<(MonoMode, web_sys::Element)>,
    route_group: Option<web_sys::Element>,
    route_buttons: Vec<(OutputRoute, web_sys::Element)>,
    theme_group: Option<web_sys::Element>,
    theme_buttons: Vec<(ThemeMode, web_sys::Element)>,
    error: Option<web_sys::Element>,
    error_text: Option<web_sys::Element>,
    tab_id: Cell<TabId>,
    current_active: Cell<bool>,
    current_mode: Cell<MonoMode>,
    current_route: Cell<OutputRoute>,
    current_theme: Cell<ThemeMode>,
    scope_is_tab: Cell<bool>,
    last_clip_ms: Cell<f64>,
    last_rms_milli: Cell<i32>,
    last_peak_tenths: Cell<i32>,
    last_clip_shown: Cell<bool>,
    last_preset: Cell<Option<Option<AudioPreset>>>,
    last_balance_pct: Cell<i32>,
    last_balance_pos_hundredths: Cell<i32>,
    last_balance_disabled: Cell<Option<bool>>,
    last_gain_pct: Cell<i32>,
    last_gain_scale_ten_thousandths: Cell<i32>,
    last_boosted: Cell<Option<bool>>,
    last_is_default: Cell<Option<bool>>,
    pending_ipc_settings: Cell<Option<Settings>>,
    ipc_raf_scheduled: Cell<bool>,
    pending_meter: Cell<Option<(f32, f32, bool)>>,
    meter_raf_scheduled: Cell<bool>,
    clip_timer_scheduled: Cell<bool>,
}

fn collect_attr_buttons<T>(
    doc: &web_sys::Document,
    selector: &str,
    attr: &str,
    mut parse: impl FnMut(&str) -> Option<T>,
) -> Vec<(T, web_sys::Element)> {
    let mut out = Vec::new();
    if let Ok(nodes) = doc.query_selector_all(selector) {
        for i in 0..nodes.length() {
            if let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) {
                if let Some(val) = el.get_attribute(attr).and_then(|s| parse(&s)) {
                    out.push((val, el));
                }
            }
        }
    }
    out
}

impl PopupDom {
    fn resolve(window: web_sys::Window, doc: &web_sys::Document) -> Self {
        let get_input = |id: &str| {
            doc.get_element_by_id(id).and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
        };
        let get_button = |id: &str| {
            doc.get_element_by_id(id).and_then(|e| e.dyn_into::<web_sys::HtmlButtonElement>().ok())
        };
        let get_html = |id: &str| {
            doc.get_element_by_id(id).and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        };

        let mode_buttons = collect_attr_buttons(doc, "#mode-group .mode-btn", "data-mode", |s| {
            Some(MonoMode::from_str_lossy(s))
        });
        let theme_buttons =
            collect_attr_buttons(doc, "#theme-group .theme-btn", "data-theme-mode", |s| {
                Some(ThemeMode::from_str_lossy(s))
            });
        let route_buttons =
            collect_attr_buttons(doc, "#route-group .route-btn", "data-route", |s| {
                Some(OutputRoute::from_str_lossy(s))
            });
        let scope_buttons =
            collect_attr_buttons(doc, "#scope-group .scope-btn", "data-scope", |s| match s {
                "tab" => Some(true),
                "global" => Some(false),
                _ => None,
            });
        let preset_buttons =
            collect_attr_buttons(doc, "#preset-group .preset-btn", "data-preset", |s| {
                AudioPreset::from_str_lossy(s)
            });

        Self {
            window,
            root: doc.document_element(),
            status: doc.get_element_by_id("status"),
            toggle: get_button("toggle"),
            toggle_title: doc.get_element_by_id("toggle-title"),
            toggle_hint: doc.get_element_by_id("toggle-hint"),
            meter_wrap: doc.get_element_by_id("meter-wrap"),
            meter_rms: get_html("meter-rms"),
            meter_peak: get_html("meter-peak"),
            clip_badge: doc.get_element_by_id("clip-badge"),
            active_tabs_bar: doc.get_element_by_id("active-tabs-bar"),
            active_tabs_text: doc.get_element_by_id("active-tabs-text"),
            stop_all: get_button("stop-all"),
            settings_card: doc.get_element_by_id("settings"),
            scope_group: doc.get_element_by_id("scope-group"),
            scope_buttons,
            preset_buttons,
            balance_field: doc.get_element_by_id("balance-field"),
            balance: get_input("balance"),
            balance_value: get_button("balance-value"),
            balance_fill: get_html("balance-fill"),
            gain: get_input("gain"),
            gain_value: doc.get_element_by_id("gain-value"),
            gain_fill: get_html("gain-fill"),
            gain_field: doc.get_element_by_id("gain-field"),
            soft_clip: get_input("soft-clip"),
            phase_invert: get_input("phase-invert"),
            reset_settings: doc.get_element_by_id("reset-settings"),
            mode_group: doc.get_element_by_id("mode-group"),
            mode_buttons,
            route_group: doc.get_element_by_id("route-group"),
            route_buttons,
            theme_group: doc.get_element_by_id("theme-group"),
            theme_buttons,
            error: doc.get_element_by_id("error"),
            error_text: doc.get_element_by_id("error-text"),
            tab_id: Cell::new(-1),
            current_active: Cell::new(false),
            current_mode: Cell::new(MonoMode::default()),
            current_route: Cell::new(OutputRoute::default()),
            current_theme: Cell::new(ThemeMode::default()),
            scope_is_tab: Cell::new(false),
            last_clip_ms: Cell::new(0.0),
            last_rms_milli: Cell::new(-1),
            last_peak_tenths: Cell::new(-1),
            last_clip_shown: Cell::new(false),
            last_preset: Cell::new(None),
            last_balance_pct: Cell::new(i32::MIN),
            last_balance_pos_hundredths: Cell::new(i32::MIN),
            last_balance_disabled: Cell::new(None),
            last_gain_pct: Cell::new(i32::MIN),
            last_gain_scale_ten_thousandths: Cell::new(i32::MIN),
            last_boosted: Cell::new(None),
            last_is_default: Cell::new(None),
            pending_ipc_settings: Cell::new(None),
            ipc_raf_scheduled: Cell::new(false),
            pending_meter: Cell::new(None),
            meter_raf_scheduled: Cell::new(false),
            clip_timer_scheduled: Cell::new(false),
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
    let dom = Rc::new(PopupDom::resolve(window.clone(), &doc));
    POPUP_DOM.with(|cell| {
        *cell.borrow_mut() = Some(Rc::clone(&dom));
    });

    let tab_id = match chrome::query_active_tab_id().await {
        Ok(id) => id,
        Err(err) => {
            show_error(&dom, &js_err_to_string(err));
            enable_transitions_after_paint(&window, &doc);
            return Ok(());
        }
    };
    dom.tab_id.set(tab_id);

    open_meter_port(tab_id);

    match send_request(PopupRequest::GetStatus { tab_id }).await {
        Ok(resp) => apply_status_response(&dom, resp),
        Err(err) => show_error(&dom, &js_err_to_string(err)),
    }

    wire_events(&dom, tab_id)?;
    enable_transitions_after_paint(&window, &doc);
    Ok(())
}

fn enable_transitions_after_paint(window: &web_sys::Window, doc: &web_sys::Document) {
    let Some(body) = doc.body() else {
        return;
    };
    let win = window.clone();
    let outer = Closure::once_into_js(move || {
        let inner = Closure::once_into_js(move || {
            let _ = body.class_list().remove_1("no-transitions");
        });
        let _ = win.request_animation_frame(inner.unchecked_ref());
    });
    let _ = window.request_animation_frame(outer.unchecked_ref());
}

/// Live audio meter update forwarded from `popup.js`.
#[wasm_bindgen]
pub fn popup_on_meter(message: JsValue) {
    let Ok(frame) = from_js::<MeterFrame>(message) else {
        return;
    };
    POPUP_DOM.with(|cell| {
        let borrow = cell.borrow();
        let Some(dom) = borrow.as_ref() else {
            return;
        };
        if dom.tab_id.get() != frame.tab_id || !dom.current_active.get() {
            return;
        }
        dom.pending_meter.set(Some((frame.rms, frame.peak, frame.clipped)));
        if !dom.meter_raf_scheduled.replace(true) {
            let dom_raf = Rc::clone(dom);
            let cb = Closure::once_into_js(move || {
                dom_raf.meter_raf_scheduled.set(false);
                if dom_raf.current_active.get() {
                    if let Some((rms, peak, clipped)) = dom_raf.pending_meter.take() {
                        render_meter_values(&dom_raf, rms, peak, clipped);
                        schedule_clip_clear_if_needed(&dom_raf);
                    }
                } else {
                    dom_raf.pending_meter.set(None);
                }
            });
            if dom.window.request_animation_frame(cb.unchecked_ref()).is_err() {
                dom.meter_raf_scheduled.set(false);
                if let Some((rms, peak, clipped)) = dom.pending_meter.take() {
                    render_meter_values(dom, rms, peak, clipped);
                    schedule_clip_clear_if_needed(dom);
                }
            }
        }
    });
}

fn open_meter_port(tab_id: TabId) {
    let info = js_sys::Object::new();
    if crate::set_js_prop(&info, "name", &JsValue::from_str(&format!("popup-meter:{tab_id}")))
        .is_ok()
    {
        let port = chrome::runtime_connect(&info.into());
        METER_PORT.with(|cell| {
            *cell.borrow_mut() = Some(port);
        });
    }
}

fn apply_status_response(dom: &PopupDom, resp: PopupResponse) {
    match resp {
        PopupResponse::Status { active, settings, active_tab_count, tab_has_override, .. } => {
            render_status(dom, active);
            render_active_tabs_bar(dom, active, active_tab_count);
            render_scope(dom, tab_has_override);
            render_settings(dom, &settings);
        }
        PopupResponse::Error { message } => show_error(dom, &message),
    }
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

fn wire_radiogroup_keys<T: Copy + PartialEq + 'static>(
    group: &Option<web_sys::Element>,
    items: &'static [T],
    dom: &Rc<PopupDom>,
    get_current: impl Fn(&PopupDom) -> T + 'static,
    on_select: impl Fn(&Rc<PopupDom>, T) + 'static,
) -> Result<(), JsValue> {
    let Some(group_el) = group else {
        return Ok(());
    };
    let dom_cb = Rc::clone(dom);
    let cb =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
            let next_idx = match ev.key().as_str() {
                "ArrowRight" | "ArrowDown" | "ArrowLeft" | "ArrowUp" => {
                    let is_rtl =
                        dom_cb.root.as_ref().and_then(|r| r.get_attribute("dir")).as_deref()
                            == Some("rtl");
                    let step: isize = match ev.key().as_str() {
                        "ArrowRight" => {
                            if is_rtl {
                                -1
                            } else {
                                1
                            }
                        }
                        "ArrowLeft" => {
                            if is_rtl {
                                1
                            } else {
                                -1
                            }
                        }
                        "ArrowDown" => 1,
                        "ArrowUp" => -1,
                        _ => unreachable!(),
                    };
                    let current = get_current(&dom_cb);
                    let idx = items.iter().position(|&item| item == current).unwrap_or(0) as isize;
                    (idx + step).rem_euclid(items.len() as isize) as usize
                }
                "Home" => 0,
                "End" => items.len().saturating_sub(1),
                _ => return,
            };
            ev.prevent_default();
            on_select(&dom_cb, items[next_idx]);
        });
    group_el.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())?;
    cb.forget();
    Ok(())
}

fn switch_scope(dom: &Rc<PopupDom>, to_tab: bool) {
    if dom.scope_is_tab.get() == to_tab {
        return;
    }
    if to_tab {
        render_scope(dom, true);
        let settings = read_settings(dom);
        send_settings(dom, settings, false);
    } else {
        dom.pending_ipc_settings.set(None);
        let tab_id = dom.tab_id.get();
        let dom_async = Rc::clone(dom);
        spawn_local(async move {
            clear_error(&dom_async);
            match send_request(PopupRequest::ClearTabOverride { tab_id }).await {
                Ok(resp) => apply_status_response(&dom_async, resp),
                Err(err) => show_error(&dom_async, &js_err_to_string(err)),
            }
        });
    }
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
                    Ok(resp) => apply_status_response(&dom, resp),
                    Err(err) => show_error(&dom, &js_err_to_string(err)),
                }
                set_toggle_disabled(&dom, false);
            });
        });
        toggle_el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    if let Some(stop_all_el) = &dom.stop_all {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            let dom = Rc::clone(&dom_cb);
            spawn_local(async move {
                clear_error(&dom);
                match send_request(PopupRequest::StopAll { tab_id }).await {
                    Ok(resp) => apply_status_response(&dom, resp),
                    Err(err) => show_error(&dom, &js_err_to_string(err)),
                }
            });
        });
        stop_all_el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    for &(is_tab, ref el) in &dom.scope_buttons {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            switch_scope(&dom_cb, is_tab);
        });
        el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }
    wire_radiogroup_keys(
        &dom.scope_group,
        &SCOPES,
        dom,
        |d| d.scope_is_tab.get(),
        |d, next| {
            switch_scope(d, next);
            focus_button(&d.scope_buttons, next);
        },
    )?;

    for &(preset, ref el) in &dom.preset_buttons {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            let settings = preset.apply(dom_cb.current_theme.get());
            render_settings(&dom_cb, &settings);
            send_settings(&dom_cb, settings, true);
        });
        el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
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
    wire_radiogroup_keys(
        &dom.mode_group,
        &MODES,
        dom,
        |d| d.current_mode.get(),
        |d, next| {
            render_mode(d, next);
            focus_button(&d.mode_buttons, next);
            apply_and_send_settings(d, true);
        },
    )?;

    for &(route, ref el) in &dom.route_buttons {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            render_route(&dom_cb, route);
            apply_and_send_settings(&dom_cb, true);
        });
        el.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }
    wire_radiogroup_keys(
        &dom.route_group,
        &ROUTES,
        dom,
        |d| d.current_route.get(),
        |d, next| {
            render_route(d, next);
            focus_button(&d.route_buttons, next);
            apply_and_send_settings(d, true);
        },
    )?;

    let input_controls: [(Option<&web_sys::HtmlInputElement>, &str, bool); 6] = [
        (dom.balance.as_ref(), "input", false),
        (dom.balance.as_ref(), "change", true),
        (dom.gain.as_ref(), "input", false),
        (dom.gain.as_ref(), "change", true),
        (dom.soft_clip.as_ref(), "change", true),
        (dom.phase_invert.as_ref(), "change", true),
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

    struct ResetTrigger<'a> {
        trigger: Option<web_sys::EventTarget>,
        input: &'a Option<web_sys::HtmlInputElement>,
        event: &'static str,
        default_val: &'static str,
        is_balance: bool,
    }
    let reset_triggers = [
        ResetTrigger {
            trigger: dom.balance_value.as_ref().map(|e| e.clone().into()),
            input: &dom.balance,
            event: "click",
            default_val: "0.50",
            is_balance: true,
        },
        ResetTrigger {
            trigger: dom.balance.as_ref().map(|e| e.clone().into()),
            input: &dom.balance,
            event: "dblclick",
            default_val: "0.50",
            is_balance: true,
        },
        ResetTrigger {
            trigger: dom.gain_value.as_ref().map(|e| e.clone().into()),
            input: &dom.gain,
            event: "click",
            default_val: "1.00",
            is_balance: false,
        },
        ResetTrigger {
            trigger: dom.gain.as_ref().map(|e| e.clone().into()),
            input: &dom.gain,
            event: "dblclick",
            default_val: "1.00",
            is_balance: false,
        },
    ];
    for item in reset_triggers {
        if let (Some(trigger_el), Some(input_el)) = (item.trigger, item.input) {
            let dom_cb = Rc::clone(dom);
            let input_el = input_el.clone();
            let is_balance = item.is_balance;
            let default_val = item.default_val;
            let cb = Closure::<dyn FnMut()>::new(move || {
                if is_balance
                    && matches!(dom_cb.current_mode.get(), MonoMode::LeftOnly | MonoMode::RightOnly)
                {
                    return;
                }
                input_el.set_value(default_val);
                apply_and_send_settings(&dom_cb, true);
            });
            trigger_el.add_event_listener_with_callback(item.event, cb.as_ref().unchecked_ref())?;
            cb.forget();
        }
    }

    if let Some(reset_btn) = &dom.reset_settings {
        let dom_cb = Rc::clone(dom);
        let cb = Closure::<dyn FnMut()>::new(move || {
            let defaults = Settings { theme: dom_cb.current_theme.get(), ..Settings::default() };
            render_settings(&dom_cb, &defaults);
            send_settings(&dom_cb, defaults, true);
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
    wire_radiogroup_keys(
        &dom.theme_group,
        &THEMES,
        dom,
        |d| d.current_theme.get(),
        |d, next| {
            render_theme(d, next);
            focus_button(&d.theme_buttons, next);
            apply_and_send_settings(d, true);
        },
    )?;

    Ok(())
}

fn apply_and_send_settings(dom: &Rc<PopupDom>, persist_sync: bool) {
    let settings = read_settings(dom);
    render_readouts(dom, &settings);
    if persist_sync {
        dom.pending_ipc_settings.set(None);
        send_settings(dom, settings, true);
        return;
    }
    dom.pending_ipc_settings.set(Some(settings));
    if !dom.ipc_raf_scheduled.replace(true) {
        let dom_raf = Rc::clone(dom);
        let cb = Closure::once_into_js(move || {
            dom_raf.ipc_raf_scheduled.set(false);
            if let Some(latest) = dom_raf.pending_ipc_settings.take() {
                send_settings(&dom_raf, latest, false);
            }
        });
        if dom.window.request_animation_frame(cb.unchecked_ref()).is_err() {
            dom.ipc_raf_scheduled.set(false);
            if let Some(latest) = dom.pending_ipc_settings.take() {
                send_settings(dom, latest, false);
            }
        }
    }
}

fn send_settings(dom: &PopupDom, settings: Settings, persist_sync: bool) {
    dom.pending_ipc_settings.set(None);
    let tab_id = if dom.scope_is_tab.get() { Some(dom.tab_id.get()) } else { None };
    let persist_sync = persist_sync && tab_id.is_none();
    spawn_local(async move {
        if let Ok(msg) = envelope_to_js(
            target::BACKGROUND,
            PopupRequest::UpdateSettings { tab_id, settings, persist_sync },
        ) {
            let _ = JsFuture::from(chrome::runtime_send_message(&msg)).await;
        }
    });
}

fn render_status(dom: &PopupDom, active: bool) {
    dom.current_active.set(active);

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

    if let Some(meter_wrap) = &dom.meter_wrap {
        if active {
            let _ = meter_wrap.remove_attribute("hidden");
        } else {
            let _ = meter_wrap.set_attribute("hidden", "");
            dom.pending_meter.set(None);
            dom.last_clip_ms.set(0.0);
            render_meter_values(dom, 0.0, 0.0, false);
        }
    }
}

fn meter_scales(rms: f32, peak: f32) -> (f32, f32) {
    let rms_sanitized = if rms.is_finite() { rms.clamp(0.0, 1.0) } else { 0.0 };
    let peak_sanitized = if peak.is_finite() { peak.clamp(0.0, 1.0) } else { 0.0 };
    (rms_sanitized.sqrt().min(1.0), (peak_sanitized.sqrt() * 100.0).min(100.0))
}

fn render_meter_values(dom: &PopupDom, rms: f32, peak: f32, clipped: bool) {
    let (rms_scale, peak_pct) = meter_scales(rms, peak);
    let rms_milli = (rms_scale * 1000.0).round() as i32;
    if rms_milli != dom.last_rms_milli.get() {
        dom.last_rms_milli.set(rms_milli);
        if let Some(el) = &dom.meter_rms {
            set_css_prop(el, "transform", &format!("scaleX({rms_scale:.3})"));
        }
    }

    let peak_tenths = (peak_pct * 10.0).round() as i32;
    if peak_tenths != dom.last_peak_tenths.get() {
        dom.last_peak_tenths.set(peak_tenths);
        if let Some(el) = &dom.meter_peak {
            set_css_prop(el, "transform", &format!("translateX({peak_pct:.1}%)"));
        }
    }

    let now = js_sys::Date::now();
    if clipped {
        dom.last_clip_ms.set(now);
    }
    let show_clip =
        clipped || (dom.last_clip_ms.get() > 0.0 && now - dom.last_clip_ms.get() < CLIP_HOLD_MS);
    if show_clip != dom.last_clip_shown.get() {
        dom.last_clip_shown.set(show_clip);
        if let Some(badge) = &dom.clip_badge {
            set_class(badge, "clipping", show_clip);
        }
    }
}

fn schedule_clip_clear_if_needed(dom: &Rc<PopupDom>) {
    if !dom.current_active.get() || !dom.last_clip_shown.get() {
        return;
    }
    if dom.clip_timer_scheduled.replace(true) {
        return;
    }
    let now = js_sys::Date::now();
    let remaining_ms = (CLIP_HOLD_MS - (now - dom.last_clip_ms.get())).ceil();
    if remaining_ms <= 0.0 {
        dom.clip_timer_scheduled.set(false);
        dom.last_clip_shown.set(false);
        if let Some(badge) = &dom.clip_badge {
            set_class(badge, "clipping", false);
        }
        return;
    }
    let dom_cb = Rc::clone(dom);
    let cb = Closure::once_into_js(move || {
        dom_cb.clip_timer_scheduled.set(false);
        if !dom_cb.current_active.get() {
            return;
        }
        let now = js_sys::Date::now();
        let elapsed = now - dom_cb.last_clip_ms.get();
        if dom_cb.last_clip_ms.get() > 0.0 && elapsed < CLIP_HOLD_MS {
            schedule_clip_clear_if_needed(&dom_cb);
        } else if dom_cb.last_clip_shown.replace(false) {
            if let Some(badge) = &dom_cb.clip_badge {
                set_class(badge, "clipping", false);
            }
        }
    });
    if dom
        .window
        .set_timeout_with_callback_and_timeout_and_arguments_0(
            cb.unchecked_ref(),
            remaining_ms as i32,
        )
        .is_err()
    {
        dom.clip_timer_scheduled.set(false);
    }
}

fn should_show_active_tabs_bar(current_active: bool, active_tab_count: usize) -> bool {
    active_tab_count > 1 || (active_tab_count > 0 && !current_active)
}

fn render_active_tabs_bar(dom: &PopupDom, current_active: bool, active_tab_count: usize) {
    let show = should_show_active_tabs_bar(current_active, active_tab_count);
    if let Some(bar) = &dom.active_tabs_bar {
        if show {
            let _ = bar.remove_attribute("hidden");
        } else {
            let _ = bar.set_attribute("hidden", "");
        }
    }
    if show {
        if let Some(text) = &dom.active_tabs_text {
            let label = if active_tab_count == 1 {
                i18n_or("activeTabsSingle", "1 active tab")
            } else {
                i18n_or("activeTabsMany", "{count} active tabs")
                    .replace("{count}", &active_tab_count.to_string())
            };
            text.set_text_content(Some(&label));
        }
    }
}

fn render_scope(dom: &PopupDom, is_tab: bool) {
    dom.scope_is_tab.set(is_tab);
    set_radio_checked(&dom.scope_buttons, is_tab);
    if let Some(card) = &dom.settings_card {
        set_class(card, "scope-tab", is_tab);
    }
}

fn render_settings(dom: &PopupDom, settings: &Settings) {
    render_theme(dom, settings.theme);
    render_mode(dom, settings.mode);
    render_route(dom, settings.output_route);
    if let Some(balance) = &dom.balance {
        balance.set_value(&format!("{:.2}", settings.balance));
    }
    if let Some(gain) = &dom.gain {
        gain.set_value(&format!("{:.2}", settings.gain));
    }
    if let Some(clip_el) = &dom.soft_clip {
        clip_el.set_checked(settings.soft_clip);
    }
    if let Some(phase_el) = &dom.phase_invert {
        phase_el.set_checked(settings.phase_invert_right);
    }
    render_readouts(dom, settings);
}

fn set_radio_checked<T: PartialEq>(buttons: &[(T, web_sys::Element)], active_val: T) {
    for (val, el) in buttons {
        let selected = *val == active_val;
        let _ = el.set_attribute("aria-checked", if selected { "true" } else { "false" });
        let _ = el.set_attribute("tabindex", if selected { "0" } else { "-1" });
    }
}

fn focus_button<T: PartialEq>(buttons: &[(T, web_sys::Element)], target_val: T) {
    if let Some((_, el)) = buttons.iter().find(|(v, _)| *v == target_val) {
        if let Some(html_el) = el.dyn_ref::<web_sys::HtmlElement>() {
            let _ = html_el.focus();
        }
    }
}

fn render_theme(dom: &PopupDom, theme: ThemeMode) {
    dom.current_theme.set(theme);
    if let Some(root) = &dom.root {
        let _ = root.set_attribute("data-theme", theme.as_str());
    }
    set_radio_checked(&dom.theme_buttons, theme);
}

fn render_mode(dom: &PopupDom, mode: MonoMode) {
    dom.current_mode.set(mode);
    set_radio_checked(&dom.mode_buttons, mode);
}

fn render_route(dom: &PopupDom, route: OutputRoute) {
    dom.current_route.set(route);
    set_radio_checked(&dom.route_buttons, route);
}

fn format_balance_text(balance: f32) -> (i32, Cow<'static, str>) {
    let pct = ((balance - 0.5) * 200.0).round() as i32;
    let text = if pct.abs() <= 2 {
        Cow::Borrowed("50 / 50")
    } else if pct < 0 {
        Cow::Owned(format!("L {}%", -pct))
    } else {
        Cow::Owned(format!("R {pct}%"))
    };
    (pct, text)
}

fn render_readouts(dom: &PopupDom, settings: &Settings) {
    let matched_preset = AudioPreset::detect(settings);
    if Some(matched_preset) != dom.last_preset.get() {
        dom.last_preset.set(Some(matched_preset));
        for (preset, el) in &dom.preset_buttons {
            let pressed = matched_preset == Some(*preset);
            let _ = el.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
        }
    }

    let balance_disabled = matches!(settings.mode, MonoMode::LeftOnly | MonoMode::RightOnly);
    if Some(balance_disabled) != dom.last_balance_disabled.get() {
        dom.last_balance_disabled.set(Some(balance_disabled));
        if let Some(field) = &dom.balance_field {
            set_class(field, "is-disabled", balance_disabled);
        }
        if let Some(bal_el) = &dom.balance {
            bal_el.set_disabled(balance_disabled);
        }
        if let Some(btn) = &dom.balance_value {
            btn.set_disabled(balance_disabled);
        }
    }

    let (pct, balance_text) = format_balance_text(settings.balance);
    if pct != dom.last_balance_pct.get() {
        dom.last_balance_pct.set(pct);

        if let Some(el) = &dom.balance_value {
            el.set_text_content(Some(&balance_text));
        }

        if let Some(bal_el) = &dom.balance {
            let _ = bal_el.set_attribute("aria-valuetext", &balance_text);
            set_class(bal_el, "is-left", pct < -2);
            set_class(bal_el, "is-right", pct > 2);
        }

        if let Some(fill_el) = &dom.balance_fill {
            set_class(fill_el, "is-right", pct > 2);
        }
    }

    let balance_hundredths = (settings.balance * 10_000.0).round() as i32;
    if balance_hundredths != dom.last_balance_pos_hundredths.get() {
        dom.last_balance_pos_hundredths.set(balance_hundredths);
        if let Some(fill_el) = &dom.balance_fill {
            let pos = settings.balance * 100.0;
            let start = pos.min(50.0);
            let width = (pos - 50.0).abs() / 100.0;
            set_css_prop(
                fill_el,
                "transform",
                &format!("translateX({start:.2}%) scaleX({width:.4})"),
            );
        }
    }

    let gain_pct = (settings.gain * 100.0).round() as i32;
    if gain_pct != dom.last_gain_pct.get() {
        dom.last_gain_pct.set(gain_pct);
        let gain_text = format!("{gain_pct}%");
        if let Some(el) = &dom.gain_value {
            el.set_text_content(Some(&gain_text));
        }

        if let Some(gain_el) = &dom.gain {
            let _ = gain_el.set_attribute("aria-valuetext", &gain_text);
        }
    }

    let fill_scale = (settings.gain / 2.0).clamp(0.0, 1.0);
    let fill_ten_thousandths = (fill_scale * 10_000.0).round() as i32;
    if fill_ten_thousandths != dom.last_gain_scale_ten_thousandths.get() {
        dom.last_gain_scale_ten_thousandths.set(fill_ten_thousandths);
        if let Some(fill_el) = &dom.gain_fill {
            set_css_prop(fill_el, "transform", &format!("scaleX({fill_scale:.4})"));
        }
    }

    let boosted = settings.gain > 1.005;
    if Some(boosted) != dom.last_boosted.get() {
        dom.last_boosted.set(Some(boosted));
        if let Some(gain_field) = &dom.gain_field {
            set_class(gain_field, "boosted", boosted);
        }
    }

    let is_default = is_default_settings(settings);
    if Some(is_default) != dom.last_is_default.get() {
        dom.last_is_default.set(Some(is_default));
        if let Some(reset_btn) = &dom.reset_settings {
            if is_default {
                let _ = reset_btn.set_attribute("hidden", "");
            } else {
                let _ = reset_btn.remove_attribute("hidden");
            }
        }
    }
}

fn is_default_settings(settings: &Settings) -> bool {
    let def = Settings::default();
    settings.mode == def.mode
        && (settings.balance - def.balance).abs() <= 0.005
        && (settings.gain - def.gain).abs() <= 0.005
        && settings.soft_clip == def.soft_clip
        && settings.output_route == def.output_route
        && settings.phase_invert_right == def.phase_invert_right
}

fn read_settings(dom: &PopupDom) -> Settings {
    let theme = dom.current_theme.get();
    let mode = dom.current_mode.get();
    let output_route = dom.current_route.get();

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
    let phase_invert_right = dom.phase_invert.as_ref().is_some_and(|el| el.checked());

    Settings { mode, balance, gain, soft_clip, output_route, phase_invert_right, theme }.sanitized()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_scales_sanitizes_non_finite_and_clamps() {
        assert_eq!(meter_scales(f32::NAN, f32::NAN), (0.0, 0.0));
        assert_eq!(meter_scales(f32::INFINITY, f32::NEG_INFINITY), (0.0, 0.0));
        assert_eq!(meter_scales(-0.5, -0.1), (0.0, 0.0));
        assert_eq!(meter_scales(0.25, 0.25), (0.5, 50.0));
        assert_eq!(meter_scales(2.0, 2.0), (1.0, 100.0));
    }

    #[test]
    fn format_balance_text_deadzone_and_extremes() {
        assert_eq!(format_balance_text(0.5), (0, Cow::Borrowed("50 / 50")));
        assert_eq!(format_balance_text(0.49), (-2, Cow::Borrowed("50 / 50")));
        assert_eq!(format_balance_text(0.51), (2, Cow::Borrowed("50 / 50")));
        assert_eq!(format_balance_text(0.0), (-100, Cow::Owned("L 100%".into())));
        assert_eq!(format_balance_text(0.25), (-50, Cow::Owned("L 50%".into())));
        assert_eq!(format_balance_text(1.0), (100, Cow::Owned("R 100%".into())));
        assert_eq!(format_balance_text(0.75), (50, Cow::Owned("R 50%".into())));
    }

    #[test]
    fn is_default_settings_checks_audio_fields_and_ignores_theme() {
        assert!(is_default_settings(&Settings::default()));
        assert!(is_default_settings(&Settings { theme: ThemeMode::Dark, ..Settings::default() }));

        let within_tol = Settings { balance: 0.504, gain: 0.996, ..Settings::default() };
        assert!(is_default_settings(&within_tol));

        assert!(!is_default_settings(&Settings {
            mode: MonoMode::EqualPower,
            ..Settings::default()
        }));
        assert!(!is_default_settings(&Settings { balance: 0.52, ..Settings::default() }));
        assert!(!is_default_settings(&Settings { gain: 1.02, ..Settings::default() }));
        assert!(!is_default_settings(&Settings { soft_clip: true, ..Settings::default() }));
        assert!(!is_default_settings(&Settings {
            output_route: OutputRoute::LeftOnly,
            ..Settings::default()
        }));
        assert!(!is_default_settings(&Settings {
            phase_invert_right: true,
            ..Settings::default()
        }));
    }

    #[test]
    fn should_show_active_tabs_bar_matrix() {
        assert!(!should_show_active_tabs_bar(false, 0));
        assert!(!should_show_active_tabs_bar(true, 1));
        assert!(should_show_active_tabs_bar(false, 1));
        assert!(should_show_active_tabs_bar(true, 2));
        assert!(should_show_active_tabs_bar(false, 2));
    }
}
