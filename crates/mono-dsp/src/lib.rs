//! # mono-dsp
//!
//! Pure downmix algorithms used by the MonoAud audio worklet.
//!
//! Rules for this crate (see `AGENTS.md`):
//! - `no_std`, no allocation, no panics on the hot path.
//! - Every public function works on caller-provided slices.
//! - Every algorithm has unit tests in this crate.

#![no_std]

pub mod layout;
pub mod modes;

pub use modes::{Mode, Params};

/// Downmix planar stereo audio in place: after the call `left` and `right`
/// contain the same mono signal.
///
/// `left.len()` must equal `right.len()` (one render quantum is 128 frames).
pub fn downmix_stereo(left: &mut [f32], right: &mut [f32], params: &Params) {
    // TODO(v0.1): implement every `Mode` (see docs/ARCHITECTURE.md §3).
    //   - apply `params.balance` before mixing
    //   - optional soft clip when `params.soft_clip` is true
    let _ = (left, right, params);
}

/// Downmix N planar channels (e.g. 5.1) into `out` (mono).
///
/// Channel order follows the Web Audio "discrete" layout, see [`layout`].
pub fn downmix_multichannel(inputs: &[&[f32]], out: &mut [f32], params: &Params) {
    // TODO(v0.1): 1 ch -> copy, 2 ch -> stereo rules, 6/8 ch -> ITU-R BS.775 coefficients.
    let _ = (inputs, out, params);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "TODO(v0.1): enable once downmix_stereo is implemented"]
    fn average_mode_outputs_identical_channels() {
        let mut l = [1.0_f32, 0.5, -1.0, 0.0];
        let mut r = [0.0_f32, 0.5, 1.0, 0.0];
        downmix_stereo(&mut l, &mut r, &Params::default());
        assert_eq!(l, r);
        assert_eq!(l, [0.5, 0.5, 0.0, 0.0]);
    }

    #[test]
    #[ignore = "TODO(v0.1)"]
    fn left_only_copies_left_channel() {
        let mut l = [0.3_f32; 4];
        let mut r = [0.9_f32; 4];
        let p = Params { mode: Mode::LeftOnly, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p);
        assert_eq!(r, [0.3; 4]);
    }
}
