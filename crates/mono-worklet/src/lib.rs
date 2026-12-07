//! # mono-worklet
//!
//! Compiled to `mono_worklet.wasm` and instantiated *inside* the
//! AudioWorkletGlobalScope by `extension/worklet/processor.js`.
//!
//! The worklet scope has no `fetch`/`TextDecoder`, so this crate uses a raw
//! C ABI instead of wasm-bindgen. The JS side:
//!   1. calls `mono_init()` once,
//!   2. gets channel buffer pointers via `mono_channel_ptr(i)`,
//!   3. copies input samples into wasm memory, calls `mono_process`,
//!   4. copies results back to the output.
//!
//! Real-time rules: no allocation after `mono_init`, no panics, no locks.

#![cfg_attr(all(not(test), target_arch = "wasm32"), no_std)]

use core::cell::UnsafeCell;

use mono_dsp::{Mode, Params};

#[cfg(all(not(test), target_arch = "wasm32"))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}

/// One Web Audio render quantum.
pub const FRAMES: usize = 128;
/// Supports up to 7.1.
pub const MAX_CHANNELS: usize = 8;

struct WorkletState {
    buffers: [[f32; FRAMES]; MAX_CHANNELS],
    scratch: [f32; FRAMES],
    params: Params,
}

/// Single-threaded worklet state wrapper.
///
/// # Safety
/// AudioWorklet execution is single-threaded per processor instance; wasm32
/// has a single thread here without shared-memory atomics.
struct SyncCell(UnsafeCell<WorkletState>);

unsafe impl Sync for SyncCell {}

impl SyncCell {
    const fn new() -> Self {
        Self(UnsafeCell::new(WorkletState {
            buffers: [[0.0; FRAMES]; MAX_CHANNELS],
            scratch: [0.0; FRAMES],
            params: Params::DEFAULT,
        }))
    }

    #[inline]
    #[allow(clippy::mut_from_ref)]
    unsafe fn get_mut(&self) -> &mut WorkletState {
        unsafe { &mut *self.0.get() }
    }
}

static STATE: SyncCell = SyncCell::new();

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
    unsafe { STATE.get_mut().buffers[i].as_mut_ptr() }
}

#[no_mangle]
pub extern "C" fn mono_set_mode(mode: u32) {
    unsafe { STATE.get_mut().params.mode = Mode::from_u32(mode) };
}

#[no_mangle]
pub extern "C" fn mono_set_balance(balance: f32) {
    let clamped = if balance.is_finite() { balance.clamp(0.0, 1.0) } else { 0.5 };
    unsafe { STATE.get_mut().params.balance = clamped };
}

#[no_mangle]
pub extern "C" fn mono_set_gain(gain: f32) {
    let sanitized = if gain.is_finite() { gain.clamp(0.0, 2.0) } else { 1.0 };
    unsafe { STATE.get_mut().params.gain = sanitized };
}

#[no_mangle]
pub extern "C" fn mono_set_soft_clip(enabled: u32) {
    unsafe { STATE.get_mut().params.soft_clip = enabled != 0 };
}

/// Process `frames` samples of `channels` channels in place.
/// After the call, every channel buffer holds the same mono signal.
#[no_mangle]
pub extern "C" fn mono_process(frames: u32, channels: u32) {
    let frames = (frames as usize).min(FRAMES);
    let channels = (channels as usize).min(MAX_CHANNELS);
    if frames == 0 || channels == 0 {
        return;
    }

    // SAFETY: single-threaded worklet; all slices remain disjoint within this call.
    let state = unsafe { STATE.get_mut() };

    match channels {
        1 => {
            mono_dsp::process_mono(&mut state.buffers[0][..frames], &state.params);
        }
        2 => {
            let (first, rest) = state.buffers.split_at_mut(1);
            mono_dsp::downmix_stereo(
                &mut first[0][..frames],
                &mut rest[0][..frames],
                &state.params,
            );
        }
        _ => {
            let mut slices: [&[f32]; MAX_CHANNELS] = [&[]; MAX_CHANNELS];
            for (dst, src) in slices.iter_mut().zip(&state.buffers).take(channels) {
                *dst = &src[..frames];
            }
            mono_dsp::downmix_multichannel(
                &slices[..channels],
                &mut state.scratch[..frames],
                &state.params,
            );
            for buf in state.buffers.iter_mut().take(channels) {
                buf[..frames].copy_from_slice(&state.scratch[..frames]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn reset_defaults() {
        mono_set_mode(0);
        mono_set_balance(0.5);
        mono_set_gain(1.0);
        mono_set_soft_clip(0);
        unsafe {
            STATE.get_mut().buffers = [[0.0; FRAMES]; MAX_CHANNELS];
        }
    }

    #[test]
    fn init_and_single_channel_process() {
        let _guard = TEST_LOCK.lock().unwrap();
        reset_defaults();
        assert_eq!(mono_init(), FRAMES as u32);

        mono_set_gain(2.0);
        mono_set_soft_clip(0);
        unsafe {
            let ch0 = std::slice::from_raw_parts_mut(mono_channel_ptr(0), 4);
            ch0.copy_from_slice(&[0.25, -0.5, 0.0, 0.1]);
        }
        mono_process(4, 1);
        unsafe {
            let ch0 = std::slice::from_raw_parts(mono_channel_ptr(0), 4);
            assert_eq!(ch0, &[0.5, -1.0, 0.0, 0.2]);
        }
    }

    #[test]
    fn stereo_process_mixes_and_duplicates() {
        let _guard = TEST_LOCK.lock().unwrap();
        reset_defaults();
        unsafe {
            let ch0 = std::slice::from_raw_parts_mut(mono_channel_ptr(0), 4);
            ch0.copy_from_slice(&[1.0, 0.0, -0.5, 0.25]);
            let ch1 = std::slice::from_raw_parts_mut(mono_channel_ptr(1), 4);
            ch1.copy_from_slice(&[0.0, 1.0, 0.5, 0.75]);
        }
        mono_process(4, 2);
        unsafe {
            let ch0 = std::slice::from_raw_parts(mono_channel_ptr(0), 4);
            let ch1 = std::slice::from_raw_parts(mono_channel_ptr(1), 4);
            assert_eq!(ch0, &[0.5, 0.5, 0.0, 0.5]);
            assert_eq!(ch0, ch1);
        }
    }

    #[test]
    fn multichannel_process_fills_all_channels() {
        let _guard = TEST_LOCK.lock().unwrap();
        reset_defaults();
        unsafe {
            for c in 0..6u32 {
                let ch = std::slice::from_raw_parts_mut(mono_channel_ptr(c), 2);
                ch.fill(0.0);
            }
            *mono_channel_ptr(0) = 1.0; // L
            *mono_channel_ptr(3) = 50.0; // LFE (dropped)
        }
        mono_process(1, 6);
        unsafe {
            for c in 0..6u32 {
                let v = *mono_channel_ptr(c);
                assert!((v - 0.5).abs() < 1e-6, "channel {c} got {v}");
            }
        }
    }

    #[test]
    fn non_finite_and_out_of_range_params_are_sanitized() {
        let _guard = TEST_LOCK.lock().unwrap();
        reset_defaults();

        mono_set_balance(f32::NAN);
        mono_set_gain(f32::INFINITY);
        unsafe {
            let params = STATE.get_mut().params;
            assert_eq!(params.balance, 0.5);
            assert_eq!(params.gain, 1.0);
        }

        mono_set_balance(f32::NEG_INFINITY);
        mono_set_gain(f32::NAN);
        unsafe {
            let params = STATE.get_mut().params;
            assert_eq!(params.balance, 0.5);
            assert_eq!(params.gain, 1.0);
        }

        mono_set_balance(5.0);
        mono_set_gain(10.0);
        unsafe {
            let params = STATE.get_mut().params;
            assert_eq!(params.balance, 1.0);
            assert_eq!(params.gain, 2.0);
        }

        mono_set_balance(-2.0);
        mono_set_gain(-3.0);
        unsafe {
            let params = STATE.get_mut().params;
            assert_eq!(params.balance, 0.0);
            assert_eq!(params.gain, 0.0);
        }
    }
}
