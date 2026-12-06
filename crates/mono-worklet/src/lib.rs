//! # mono-worklet
//!
//! Compiled to `mono_worklet.wasm` and instantiated *inside* the
//! AudioWorkletGlobalScope by `extension/worklet/processor.js`.
//!
//! The worklet scope has no `fetch`/`TextDecoder`, so this crate uses a raw
//! C ABI instead of wasm-bindgen. The JS side:
//!   1. calls `mono_init(MAX_CHANNELS)` once,
//!   2. gets channel buffer pointers via `mono_channel_ptr(i)`,
//!   3. copies input samples into wasm memory, calls `mono_process`,
//!   4. copies results back to the output.
//!
//! Real-time rules: no allocation after `mono_init`, no panics, no locks.

use mono_dsp::{Mode, Params};

/// One Web Audio render quantum.
pub const FRAMES: usize = 128;
/// Supports up to 7.1.
pub const MAX_CHANNELS: usize = 8;

// Single-threaded worklet: static buffers are fine.
// TODO(v0.1): replace `static mut` with a safer wrapper if desired.
static mut BUFFERS: [[f32; FRAMES]; MAX_CHANNELS] = [[0.0; FRAMES]; MAX_CHANNELS];
static mut PARAMS: Params =
    Params { mode: Mode::Average, balance: 0.5, gain: 1.0, soft_clip: false };

/// Called once after instantiation. Returns frames per quantum.
#[no_mangle]
pub extern "C" fn mono_init() -> u32 {
    FRAMES as u32
}

/// Pointer to channel `index`'s buffer (`FRAMES` f32s) in wasm memory.
#[no_mangle]
pub extern "C" fn mono_channel_ptr(index: u32) -> *mut f32 {
    let i = (index as usize).min(MAX_CHANNELS - 1);
    // SAFETY: single-threaded worklet, index clamped.
    unsafe { core::ptr::addr_of_mut!(BUFFERS[i]) as *mut f32 }
}

#[no_mangle]
pub extern "C" fn mono_set_mode(mode: u32) {
    unsafe { PARAMS.mode = Mode::from_u32(mode) };
}

#[no_mangle]
pub extern "C" fn mono_set_balance(balance: f32) {
    unsafe { PARAMS.balance = balance.clamp(0.0, 1.0) };
}

#[no_mangle]
pub extern "C" fn mono_set_gain(gain: f32) {
    unsafe { PARAMS.gain = gain.max(0.0) };
}

#[no_mangle]
pub extern "C" fn mono_set_soft_clip(enabled: u32) {
    unsafe { PARAMS.soft_clip = enabled != 0 };
}

/// Process `frames` samples of `channels` channels in place.
/// After the call, every channel buffer holds the same mono signal.
#[no_mangle]
pub extern "C" fn mono_process(frames: u32, channels: u32) {
    let _frames = (frames as usize).min(FRAMES);
    let _channels = (channels as usize).min(MAX_CHANNELS);
    // TODO(v0.1):
    //   1 ch  -> nothing to do
    //   2 ch  -> mono_dsp::downmix_stereo
    //   >2 ch -> mono_dsp::downmix_multichannel into BUFFERS[0], then copy to the rest
}
