//! Offscreen document logic: owns the AudioContext and one audio graph per tab.
//!
//! Graph per tab:
//!   MediaStreamAudioSourceNode -> AudioWorkletNode("mono-processor") -> GainNode -> destination
//!
//! The worklet wasm is compiled here (`WebAssembly.compile`) and passed to the
//! processor via `processorOptions.module`, because the worklet scope cannot fetch.

use wasm_bindgen::prelude::*;

use crate::messages::{Settings, TabId};

pub const WORKLET_SCRIPT: &str = "worklet/processor.js";
pub const WORKLET_WASM: &str = "pkg/mono_worklet.wasm";
pub const PROCESSOR_NAME: &str = "mono-processor";

/// Called once by `offscreen.js` after wasm init.
/// Should end by sending `OffscreenEvent::Ready` to the service worker.
#[wasm_bindgen]
pub async fn offscreen_start() -> Result<(), JsValue> {
    crate::init_common();
    crate::log("offscreen started");
    // TODO(v0.1):
    //   1. create shared AudioContext (latencyHint: "interactive")
    //   2. audio_worklet().add_module(WORKLET_SCRIPT)
    //   3. fetch + WebAssembly.compile(WORKLET_WASM), keep the Module
    //   4. send OffscreenEvent::Ready
    Ok(())
}

/// `chrome.runtime.onMessage` forwarder for `OffscreenCommand`s.
#[wasm_bindgen]
pub async fn offscreen_on_message(message: JsValue) -> Result<JsValue, JsValue> {
    let _ = message;
    // TODO(v0.1): dispatch Start / Stop / UpdateSettings
    Ok(JsValue::UNDEFINED)
}

#[allow(dead_code)] // TODO(v0.1): remove once wired up
async fn start_tab(tab_id: TabId, stream_id: &str, settings: Settings) -> Result<(), JsValue> {
    let _ = (tab_id, stream_id, settings);
    // TODO(v0.1):
    //   getUserMedia({ audio: { mandatory: { chromeMediaSource: "tab", chromeMediaSourceId } } })
    //   build graph, store in a thread_local HashMap<TabId, AudioGraph>
    //   send OffscreenEvent::Started / Failed
    Ok(())
}

#[allow(dead_code)] // TODO(v0.1): remove once wired up
fn stop_tab(tab_id: TabId) {
    let _ = tab_id;
    // TODO(v0.1): stop MediaStream tracks, disconnect nodes, remove from map
}

#[allow(dead_code)] // TODO(v0.2): remove once wired up
fn apply_settings(settings: Settings) {
    let _ = settings;
    // TODO(v0.2): post { type: "params", ... } to every worklet node's port
}
