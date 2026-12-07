//! Offscreen document logic: owns the AudioContext and one audio graph per tab.
//!
//! Graph per tab:
//!   MediaStreamAudioSourceNode -> AudioWorkletNode("mono-processor") -> GainNode -> destination
//!
//! The worklet wasm is compiled here (`WebAssembly.compile`) and passed to the
//! processor via `processorOptions.module`, because the worklet scope cannot fetch.

use std::{cell::RefCell, collections::HashMap};

use wasm_bindgen::{closure::Closure, prelude::*, JsCast};
use wasm_bindgen_futures::{spawn_local, JsFuture};

use crate::{
    chrome,
    messages::{
        envelope_to_js, from_js, js_err_to_string, target, to_js, OffscreenCommand, OffscreenEvent,
        Settings, TabId,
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
}

struct OffscreenState {
    ctx: web_sys::AudioContext,
    worklet_module: js_sys::WebAssembly::Module,
    tabs: HashMap<TabId, TabGraph>,
    tab_generations: HashMap<TabId, u64>,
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
    JsFuture::from(ctx.audio_worklet()?.add_module(&script_url)?).await?;

    let window = web_sys::window().ok_or_else(|| JsValue::from_str("missing window"))?;
    let wasm_url = chrome::runtime_get_url(WORKLET_WASM);
    let resp_val = JsFuture::from(window.fetch_with_str(&wasm_url)).await?;
    let resp: web_sys::Response = resp_val.dyn_into()?;
    if !resp.ok() {
        return Err(JsValue::from_str(&format!(
            "failed to fetch worklet wasm: HTTP {}",
            resp.status()
        )));
    }
    let buf = JsFuture::from(resp.array_buffer()?).await?;
    let bytes = js_sys::Uint8Array::new(&buf);
    let module_val = JsFuture::from(js_sys::WebAssembly::compile(&bytes)).await?;
    let worklet_module: js_sys::WebAssembly::Module = module_val.dyn_into()?;

    STATE.with(|cell| {
        *cell.borrow_mut() = Some(OffscreenState {
            ctx,
            worklet_module,
            tabs: HashMap::new(),
            tab_generations: HashMap::new(),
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
        OffscreenCommand::UpdateSettings { settings } => {
            apply_settings(settings);
            Ok(JsValue::UNDEFINED)
        }
    }
}

fn settings_to_params_js(settings: &Settings) -> Result<JsValue, JsValue> {
    let obj = js_sys::Object::new();
    js_sys::Reflect::set(&obj, &JsValue::from_str("type"), &JsValue::from_str("params"))?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("mode"),
        &JsValue::from_f64(settings.mode.abi() as f64),
    )?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("balance"),
        &JsValue::from_f64(settings.balance as f64),
    )?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("gain"),
        &JsValue::from_f64(settings.gain as f64),
    )?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("soft_clip"),
        &JsValue::from_bool(settings.soft_clip),
    )?;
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
    js_sys::Reflect::set(
        &mandatory,
        &JsValue::from_str("chromeMediaSource"),
        &JsValue::from_str("tab"),
    )?;
    js_sys::Reflect::set(
        &mandatory,
        &JsValue::from_str("chromeMediaSourceId"),
        &JsValue::from_str(stream_id),
    )?;

    let audio_constraints = js_sys::Object::new();
    js_sys::Reflect::set(&audio_constraints, &JsValue::from_str("mandatory"), &mandatory)?;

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

    let replaced = STATE.with(|cell| {
        if let Some(state) = cell.borrow_mut().as_mut() {
            Ok(state
                .tabs
                .insert(tab_id, TabGraph { stream, source, worklet, gain, onended_closures }))
        } else {
            Err(TabGraph { stream, source, worklet, gain, onended_closures })
        }
    });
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
    js_sys::Reflect::set(&proc_opts, &JsValue::from_str("module"), worklet_module)?;
    js_sys::Reflect::set(
        &proc_opts,
        &JsValue::from_str("settings"),
        &settings_to_params_js(settings)?,
    )?;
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

fn apply_settings(settings: Settings) {
    let Ok(msg) = settings_to_params_js(&settings) else {
        return;
    };
    STATE.with(|cell| {
        if let Some(state) = cell.borrow().as_ref() {
            for graph in state.tabs.values() {
                if let Ok(port) = graph.worklet.port() {
                    let _ = port.post_message(&msg);
                }
            }
        }
    });
}
