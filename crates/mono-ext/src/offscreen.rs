//! Offscreen document logic: owns the AudioContext and one audio graph per tab.
//!
//! Graph per tab:
//!   MediaStreamAudioSourceNode -> AudioWorkletNode("mono-processor") -> GainNode -> destination
//!
//! The worklet wasm is compiled here (`WebAssembly.compile`) and passed to the
//! processor via `processorOptions.module`, because the worklet scope cannot fetch.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

use wasm_bindgen::{closure::Closure, prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};

use crate::{
    chrome,
    messages::{
        envelope_to_js, from_js, js_err_to_string, target, to_js, MeterFrame, OffscreenCommand,
        OffscreenEvent, Settings, TabId,
    },
};

pub const WORKLET_SCRIPT: &str = "worklet/processor.js";
pub const WORKLET_WASM: &str = "pkg/mono_worklet.wasm";
pub const PROCESSOR_NAME: &str = "mono-processor";

struct TabGraph {
    stream: web_sys::MediaStream,
    source: web_sys::MediaStreamAudioSourceNode,
    worklet: web_sys::AudioWorkletNode,
    gain: web_sys::GainNode,
    onended_closures: Vec<(web_sys::MediaStreamTrack, Closure<dyn FnMut()>)>,
    port_onmessage: Option<Closure<dyn FnMut(web_sys::MessageEvent)>>,
}

struct OffscreenState {
    ctx: web_sys::AudioContext,
    worklet_module: js_sys::WebAssembly::Module,
    tabs: HashMap<TabId, TabGraph>,
    tab_generations: HashMap<TabId, u64>,
    meter_tab: Option<TabId>,
}

thread_local! {
    static STATE: RefCell<Option<OffscreenState>> = const { RefCell::new(None) };
}

/// Called once by `offscreen.js` after wasm init.
/// Ends by sending `OffscreenEvent::Ready` to the service worker.
#[wasm_bindgen]
pub async fn offscreen_start() -> Result<(), JsValue> {
    crate::init_common();
    crate::log("offscreen starting");

    let opts = web_sys::AudioContextOptions::new();
    opts.set_latency_hint(&JsValue::from_str("interactive"));
    let ctx = web_sys::AudioContext::new_with_context_options(&opts)?;

    let script_url = chrome::runtime_get_url(WORKLET_SCRIPT);
    let add_module_fut = JsFuture::from(ctx.audio_worklet()?.add_module(&script_url)?);

    let window = web_sys::window().ok_or_else(|| JsValue::from_str("missing window"))?;
    let wasm_url = chrome::runtime_get_url(WORKLET_WASM);
    let fetch_fut = JsFuture::from(window.fetch_with_str(&wasm_url));

    add_module_fut.await?;
    let resp_val = fetch_fut.await?;
    let resp: web_sys::Response = resp_val.dyn_into()?;
    if !resp.ok() {
        return Err(JsValue::from_str(&format!(
            "failed to fetch worklet wasm: HTTP {}",
            resp.status()
        )));
    }
    let buf = JsFuture::from(resp.array_buffer()?).await?;
    let module_val = JsFuture::from(js_sys::WebAssembly::compile(&buf)).await?;
    let worklet_module: js_sys::WebAssembly::Module = module_val.dyn_into()?;

    STATE.with(|cell| {
        *cell.borrow_mut() = Some(OffscreenState {
            ctx,
            worklet_module,
            tabs: HashMap::new(),
            tab_generations: HashMap::new(),
            meter_tab: None,
        });
    });

    crate::log("offscreen ready");
    let ready_msg = envelope_to_js(target::BACKGROUND, OffscreenEvent::Ready)?;
    let _ = JsFuture::from(chrome::runtime_send_message(&ready_msg)).await;
    Ok(())
}

/// `chrome.runtime.onMessage` forwarder for `OffscreenCommand`s.
#[wasm_bindgen]
pub async fn offscreen_on_message(message: JsValue) -> Result<JsValue, JsValue> {
    let cmd: OffscreenCommand = from_js(message)?;
    match cmd {
        OffscreenCommand::Start { tab_id, stream_id, settings } => {
            match start_tab(tab_id, &stream_id, settings).await {
                Ok(()) => to_js(&OffscreenEvent::Started { tab_id }),
                Err(err) => {
                    let msg = js_err_to_string(err);
                    crate::log(&format!("start_tab({tab_id}) failed: {msg}"));
                    to_js(&OffscreenEvent::Failed { tab_id, message: msg })
                }
            }
        }
        OffscreenCommand::Stop { tab_id } => {
            stop_tab(tab_id);
            to_js(&OffscreenEvent::Stopped { tab_id })
        }
        OffscreenCommand::StopAll => {
            stop_all_tabs();
            Ok(JsValue::UNDEFINED)
        }
        OffscreenCommand::UpdateSettings { tab_id, exclude_tabs, settings } => {
            apply_settings(tab_id, &exclude_tabs, settings);
            Ok(JsValue::UNDEFINED)
        }
        OffscreenCommand::SetMeterTab { tab_id } => {
            set_meter_tab(tab_id);
            Ok(JsValue::UNDEFINED)
        }
    }
}

fn settings_to_params_js(settings: &Settings) -> Result<JsValue, JsValue> {
    let obj = js_sys::Object::new();
    crate::set_js_prop(&obj, "type", &JsValue::from_str("params"))?;
    crate::set_js_prop(&obj, "mode", &JsValue::from_f64(settings.mode.abi() as f64))?;
    crate::set_js_prop(&obj, "balance", &JsValue::from_f64(settings.balance as f64))?;
    crate::set_js_prop(&obj, "gain", &JsValue::from_f64(settings.gain as f64))?;
    crate::set_js_prop(&obj, "soft_clip", &JsValue::from_bool(settings.soft_clip))?;
    crate::set_js_prop(
        &obj,
        "output_route",
        &JsValue::from_f64(settings.output_route.abi() as f64),
    )?;
    crate::set_js_prop(
        &obj,
        "phase_invert_right",
        &JsValue::from_bool(settings.phase_invert_right),
    )?;
    Ok(obj.into())
}

fn meter_control_js(enabled: bool) -> Result<JsValue, JsValue> {
    let obj = js_sys::Object::new();
    crate::set_js_prop(&obj, "type", &JsValue::from_str("meter"))?;
    crate::set_js_prop(&obj, "enabled", &JsValue::from_bool(enabled))?;
    Ok(obj.into())
}

fn stop_worklet_js() -> Result<JsValue, JsValue> {
    let obj = js_sys::Object::new();
    crate::set_js_prop(&obj, "type", &JsValue::from_str("stop"))?;
    Ok(obj.into())
}

async fn start_tab(tab_id: TabId, stream_id: &str, settings: Settings) -> Result<(), JsValue> {
    stop_tab(tab_id);

    let (ctx, worklet_module, generation) = STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let state =
            borrow.as_mut().ok_or_else(|| JsValue::from_str("offscreen not initialized"))?;
        let entry = state.tab_generations.entry(tab_id).or_insert(0);
        *entry = entry.wrapping_add(1);
        Ok::<_, JsValue>((state.ctx.clone(), state.worklet_module.clone(), *entry))
    })?;

    if ctx.state() == web_sys::AudioContextState::Suspended {
        JsFuture::from(ctx.resume()?).await?;
    }

    let mandatory = js_sys::Object::new();
    crate::set_js_prop(&mandatory, "chromeMediaSource", &JsValue::from_str("tab"))?;
    crate::set_js_prop(&mandatory, "chromeMediaSourceId", &JsValue::from_str(stream_id))?;

    let audio_constraints = js_sys::Object::new();
    crate::set_js_prop(&audio_constraints, "mandatory", &mandatory)?;

    let constraints = web_sys::MediaStreamConstraints::new();
    constraints.set_audio(&audio_constraints);
    constraints.set_video(&JsValue::FALSE);

    let window = web_sys::window().ok_or_else(|| JsValue::from_str("missing window"))?;
    let media_devices = window.navigator().media_devices()?;
    let stream_val =
        JsFuture::from(media_devices.get_user_media_with_constraints(&constraints)?).await?;
    let stream: web_sys::MediaStream = stream_val.dyn_into()?;

    let still_current = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|state| state.tab_generations.get(&tab_id) == Some(&generation))
    });
    if !still_current {
        stop_stream_tracks(&stream);
        return Err(JsValue::from_str("tab capture superseded"));
    }

    let (source, worklet, gain) = match build_tab_graph(&ctx, &worklet_module, &stream, &settings) {
        Ok(nodes) => nodes,
        Err(err) => {
            stop_stream_tracks(&stream);
            return Err(err);
        }
    };

    let mut onended_closures = Vec::new();
    let tracks = stream.get_tracks();
    for i in 0..tracks.length() {
        if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
            let cb = Closure::<dyn FnMut()>::new(move || {
                spawn_local(async move {
                    let is_current_active = STATE.with(|cell| {
                        cell.borrow().as_ref().is_some_and(|state| {
                            state.tab_generations.get(&tab_id) == Some(&generation)
                                && state.tabs.contains_key(&tab_id)
                        })
                    });
                    if !is_current_active {
                        return;
                    }
                    stop_tab(tab_id);
                    if let Ok(msg) =
                        envelope_to_js(target::BACKGROUND, OffscreenEvent::Stopped { tab_id })
                    {
                        let _ = JsFuture::from(chrome::runtime_send_message(&msg)).await;
                    }
                });
            });
            track.set_onended(Some(cb.as_ref().unchecked_ref()));
            onended_closures.push((track, cb));
        }
    }

    let port_onmessage = if let Ok(port) = worklet.port() {
        let last_was_silent = Cell::new(false);
        let cb =
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |ev: web_sys::MessageEvent| {
                let should_send = STATE.with(|cell| {
                    cell.borrow().as_ref().is_some_and(|state| {
                        state.meter_tab == Some(tab_id)
                            && state.tab_generations.get(&tab_id) == Some(&generation)
                    })
                });
                if !should_send {
                    return;
                }
                let data = ev.data();
                if !data.is_object() {
                    return;
                }
                let Ok(kind) = js_sys::Reflect::get(&data, &JsValue::from_str("type")) else {
                    return;
                };
                if kind.as_string().as_deref() != Some("meter") {
                    return;
                }
                let peak = js_sys::Reflect::get(&data, &JsValue::from_str("peak"))
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;
                let rms = js_sys::Reflect::get(&data, &JsValue::from_str("rms"))
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;
                let clipped = js_sys::Reflect::get(&data, &JsValue::from_str("clipped"))
                    .ok()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let is_silent = peak == 0.0 && rms == 0.0 && !clipped;
                if is_silent && last_was_silent.get() {
                    return;
                }
                last_was_silent.set(is_silent);
                if let Ok(msg) =
                    envelope_to_js(target::POPUP, MeterFrame { tab_id, peak, rms, clipped })
                {
                    spawn_local(async move {
                        let _ = JsFuture::from(chrome::runtime_send_message(&msg)).await;
                    });
                }
            });
        port.set_onmessage(Some(cb.as_ref().unchecked_ref()));
        Some(cb)
    } else {
        None
    };

    let mut meter_enable_port = None;
    let replaced = STATE.with(|cell| {
        if let Some(state) = cell.borrow_mut().as_mut() {
            if state.meter_tab == Some(tab_id) {
                meter_enable_port = worklet.port().ok();
            }
            Ok(state.tabs.insert(
                tab_id,
                TabGraph { stream, source, worklet, gain, onended_closures, port_onmessage },
            ))
        } else {
            Err(TabGraph { stream, source, worklet, gain, onended_closures, port_onmessage })
        }
    });
    if let Some(port) = meter_enable_port {
        if let Ok(msg) = meter_control_js(true) {
            let _ = port.post_message(&msg);
        }
    }
    match replaced {
        Ok(Some(old)) => teardown_tab_graph(old),
        Ok(None) => {}
        Err(orphaned) => teardown_tab_graph(orphaned),
    }

    Ok(())
}

fn build_tab_graph(
    ctx: &web_sys::AudioContext,
    worklet_module: &js_sys::WebAssembly::Module,
    stream: &web_sys::MediaStream,
    settings: &Settings,
) -> Result<
    (web_sys::MediaStreamAudioSourceNode, web_sys::AudioWorkletNode, web_sys::GainNode),
    JsValue,
> {
    let source = ctx.create_media_stream_source(stream)?;

    let node_opts = web_sys::AudioWorkletNodeOptions::new();
    node_opts.set_number_of_inputs(1);
    node_opts.set_number_of_outputs(1);
    let output_counts = js_sys::Array::of1(&JsValue::from_f64(2.0));
    node_opts.set_output_channel_count(&output_counts);

    let proc_opts = js_sys::Object::new();
    crate::set_js_prop(&proc_opts, "module", worklet_module)?;
    crate::set_js_prop(&proc_opts, "settings", &settings_to_params_js(settings)?)?;
    node_opts.set_processor_options(Some(&proc_opts));

    let worklet = web_sys::AudioWorkletNode::new_with_options(ctx, PROCESSOR_NAME, &node_opts)?;
    let gain = ctx.create_gain()?;
    gain.gain().set_value(1.0);

    source.connect_with_audio_node(&worklet)?;
    worklet.connect_with_audio_node(&gain)?;
    gain.connect_with_audio_node(&ctx.destination())?;

    Ok((source, worklet, gain))
}

fn stop_stream_tracks(stream: &web_sys::MediaStream) {
    let tracks = stream.get_tracks();
    for i in 0..tracks.length() {
        if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
            track.stop();
        }
    }
}

fn teardown_tab_graph(graph: TabGraph) {
    for (track, _cb) in graph.onended_closures {
        track.set_onended(None);
    }
    if let Ok(port) = graph.worklet.port() {
        if let Ok(msg) = stop_worklet_js() {
            let _ = port.post_message(&msg);
        }
        if graph.port_onmessage.is_some() {
            port.set_onmessage(None);
        }
        port.close();
    }
    let _ = graph.source.disconnect();
    let _ = graph.worklet.disconnect();
    let _ = graph.gain.disconnect();
    stop_stream_tracks(&graph.stream);
}

fn stop_tab(tab_id: TabId) {
    let graph = STATE.with(|cell| {
        cell.borrow_mut().as_mut().and_then(|state| {
            let entry = state.tab_generations.entry(tab_id).or_insert(0);
            *entry = entry.wrapping_add(1);
            state.tabs.remove(&tab_id)
        })
    });

    if let Some(graph) = graph {
        teardown_tab_graph(graph);
    }
}

fn stop_all_tabs() {
    let graphs: Vec<TabGraph> = STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(state) = borrow.as_mut() else {
            return Vec::new();
        };
        for &tab_id in state.tabs.keys() {
            let entry = state.tab_generations.entry(tab_id).or_insert(0);
            *entry = entry.wrapping_add(1);
        }
        state.tabs.drain().map(|(_, graph)| graph).collect()
    });
    for graph in graphs {
        teardown_tab_graph(graph);
    }
}

fn apply_settings(tab_id: Option<TabId>, exclude_tabs: &[TabId], settings: Settings) {
    let Ok(msg) = settings_to_params_js(&settings) else {
        return;
    };
    STATE.with(|cell| {
        if let Some(state) = cell.borrow().as_ref() {
            if let Some(target_id) = tab_id {
                if let Some(graph) = state.tabs.get(&target_id) {
                    if let Ok(port) = graph.worklet.port() {
                        let _ = port.post_message(&msg);
                    }
                }
            } else {
                for (&id, graph) in state.tabs.iter() {
                    if exclude_tabs.contains(&id) {
                        continue;
                    }
                    if let Ok(port) = graph.worklet.port() {
                        let _ = port.post_message(&msg);
                    }
                }
            }
        }
    });
}

fn set_meter_tab(tab_id: Option<TabId>) {
    let (Ok(enable_msg), Ok(disable_msg)) = (meter_control_js(true), meter_control_js(false))
    else {
        return;
    };
    STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(state) = borrow.as_mut() else {
            return;
        };
        state.meter_tab = tab_id;
        for (&id, graph) in state.tabs.iter() {
            if let Ok(port) = graph.worklet.port() {
                let msg = if tab_id == Some(id) { &enable_msg } else { &disable_msg };
                let _ = port.post_message(msg);
            }
        }
    });
}
