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

/// Smooth `tanh`-style soft clipper for `no_std` environments.
///
/// Uses a Padé `[3/3]` approximation clamped outside `[-3, 3]` so outputs stay
/// strictly within `[-1.0, 1.0]` and unity-sloped near `0.0`.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    if x.is_nan() {
        return 0.0;
    }
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline]
fn finalize(sample: f32, params: &Params) -> f32 {
    let gain = if params.gain.is_finite() { params.gain.max(0.0) } else { 1.0 };
    let scaled = sample * gain;
    if params.soft_clip {
        soft_clip(scaled)
    } else {
        scaled
    }
}

#[inline]
fn mix_stereo_sample(l: f32, r: f32, params: &Params) -> f32 {
    let b = if params.balance.is_finite() { params.balance.clamp(0.0, 1.0) } else { 0.5 };
    let wl = 2.0 * (1.0 - b);
    let wr = 2.0 * b;
    let mixed = match params.mode {
        Mode::Average => (l * wl + r * wr) * 0.5,
        Mode::EqualPower => (l * wl + r * wr) * core::f32::consts::FRAC_1_SQRT_2,
        Mode::LeftOnly => l,
        Mode::RightOnly => r,
    };
    finalize(mixed, params)
}

/// Apply gain and optional soft clipping to a single mono buffer in place.
pub fn process_mono(samples: &mut [f32], params: &Params) {
    for sample in samples.iter_mut() {
        *sample = finalize(*sample, params);
    }
}

/// Downmix planar stereo audio in place: after the call `left` and `right`
/// contain the same mono signal.
///
/// `left.len()` must equal `right.len()` (one render quantum is 128 frames).
pub fn downmix_stereo(left: &mut [f32], right: &mut [f32], params: &Params) {
    let len = left.len().min(right.len());
    for i in 0..len {
        let m = mix_stereo_sample(left[i], right[i], params);
        left[i] = m;
        right[i] = m;
    }
}

/// Downmix N planar channels (e.g. 5.1) into `out` (mono).
///
/// Channel order follows the Web Audio "discrete" layout, see [`layout`].
pub fn downmix_multichannel(inputs: &[&[f32]], out: &mut [f32], params: &Params) {
    if inputs.is_empty() || out.is_empty() {
        return;
    }
    let len = inputs.iter().fold(out.len(), |acc, ch| acc.min(ch.len()));
    match inputs.len() {
        1 => {
            let ch = inputs[0];
            for i in 0..len {
                out[i] = finalize(ch[i], params);
            }
        }
        2 => {
            let l = inputs[0];
            let r = inputs[1];
            for i in 0..len {
                out[i] = mix_stereo_sample(l[i], r[i], params);
            }
        }
        6 => {
            use layout::{surround51 as ch, CENTER_GAIN, SURROUND_GAIN};
            for i in 0..len {
                let c = inputs[ch::C][i] * CENTER_GAIN;
                let l = inputs[ch::L][i] + c + inputs[ch::SL][i] * SURROUND_GAIN;
                let r = inputs[ch::R][i] + c + inputs[ch::SR][i] * SURROUND_GAIN;
                out[i] = mix_stereo_sample(l, r, params);
            }
        }
        8 => {
            use layout::{surround71 as ch, CENTER_GAIN, SURROUND_GAIN};
            for i in 0..len {
                let c = inputs[ch::C][i] * CENTER_GAIN;
                let l =
                    inputs[ch::L][i] + c + (inputs[ch::RL][i] + inputs[ch::SL][i]) * SURROUND_GAIN;
                let r =
                    inputs[ch::R][i] + c + (inputs[ch::RR][i] + inputs[ch::SR][i]) * SURROUND_GAIN;
                out[i] = mix_stereo_sample(l, r, params);
            }
        }
        n => {
            let inv = 1.0 / (n as f32);
            for (i, dst) in out[..len].iter_mut().enumerate() {
                let mut sum = 0.0;
                for ch in inputs {
                    sum += ch[i];
                }
                *dst = finalize(sum * inv, params);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(a: f32, b: f32, eps: f32) {
        assert!((a - b).abs() <= eps, "expected {a} ≈ {b} (eps={eps})");
    }

    #[test]
    fn average_mode_outputs_identical_channels() {
        let mut l = [1.0_f32, 0.5, -1.0, 0.0];
        let mut r = [0.0_f32, 0.5, 1.0, 0.0];
        downmix_stereo(&mut l, &mut r, &Params::default());
        assert_eq!(l, r);
        assert_eq!(l, [0.5, 0.5, 0.0, 0.0]);
    }

    #[test]
    fn equal_power_mode_scales_by_frac_1_sqrt_2() {
        let mut l = [1.0_f32, 0.5, -0.5, 0.0];
        let mut r = [0.0_f32, 0.5, 0.5, 0.0];
        let p = Params { mode: Mode::EqualPower, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p);
        assert_eq!(l, r);
        let k = core::f32::consts::FRAC_1_SQRT_2;
        assert_close(l[0], k, 1e-6);
        assert_close(l[1], k, 1e-6);
        assert_close(l[2], 0.0, 1e-6);
        assert_close(l[3], 0.0, 1e-6);
    }

    #[test]
    fn left_only_copies_left_channel() {
        let mut l = [0.3_f32; 4];
        let mut r = [0.9_f32; 4];
        let p = Params { mode: Mode::LeftOnly, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p);
        assert_eq!(l, [0.3; 4]);
        assert_eq!(r, [0.3; 4]);
    }

    #[test]
    fn right_only_copies_right_channel() {
        let mut l = [0.3_f32; 4];
        let mut r = [0.9_f32; 4];
        let p = Params { mode: Mode::RightOnly, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p);
        assert_eq!(l, [0.9; 4]);
        assert_eq!(r, [0.9; 4]);
    }

    #[test]
    fn balance_shifts_weight_between_left_and_right() {
        let mut l = [0.8_f32, 0.8];
        let mut r = [0.2_f32, 0.2];
        let p_left = Params { balance: 0.0, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_left);
        assert_close(l[0], 0.8, 1e-6);
        assert_eq!(l, r);

        let mut l = [0.8_f32, 0.8];
        let mut r = [0.2_f32, 0.2];
        let p_right = Params { balance: 1.0, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_right);
        assert_close(l[0], 0.2, 1e-6);
        assert_eq!(l, r);

        let mut l = [0.8_f32];
        let mut r = [0.2_f32];
        let p_mid = Params { balance: 0.5, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_mid);
        assert_close(l[0], 0.5, 1e-6);
    }

    #[test]
    fn gain_scales_output_and_clamps_negative_to_zero() {
        let mut l = [0.4_f32, -0.4];
        let mut r = [0.4_f32, -0.4];
        let p = Params { gain: 1.5, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p);
        assert_close(l[0], 0.6, 1e-6);
        assert_close(l[1], -0.6, 1e-6);

        let mut l = [0.4_f32];
        let mut r = [0.4_f32];
        let p_neg = Params { gain: -2.0, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_neg);
        assert_eq!(l, [0.0]);
    }

    #[test]
    fn soft_clip_properties_and_integration() {
        assert_eq!(soft_clip(0.0), 0.0);
        assert_eq!(soft_clip(f32::NAN), 0.0);
        assert_close(soft_clip(0.01), 0.01, 1e-4);
        assert_close(soft_clip(0.75), -soft_clip(-0.75), 1e-6);
        assert_eq!(soft_clip(5.0), 1.0);
        assert_eq!(soft_clip(-5.0), -1.0);
        assert!(soft_clip(1.5) < 1.0 && soft_clip(1.5) > 0.8);

        let mut l = [1.0_f32, -1.0];
        let mut r = [1.0_f32, -1.0];
        let p = Params { gain: 3.0, soft_clip: true, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p);
        assert_eq!(l, [1.0, -1.0]);
        assert_eq!(r, [1.0, -1.0]);
    }

    #[test]
    fn process_mono_applies_gain_and_soft_clip() {
        let mut buf = [0.5_f32, -1.5, 0.0];
        let p = Params { gain: 2.0, soft_clip: true, ..Params::default() };
        process_mono(&mut buf, &p);
        assert!(buf[0] > 0.7 && buf[0] < 1.0);
        assert_eq!(buf[1], -1.0);
        assert_eq!(buf[2], 0.0);
    }

    #[test]
    fn multichannel_1_and_2_channels() {
        let c0 = [0.25_f32, -0.5, 0.75];
        let mut out = [0.0_f32; 3];
        let p = Params { gain: 2.0, ..Params::default() };
        downmix_multichannel(&[&c0], &mut out, &p);
        assert_eq!(out, [0.5, -1.0, 1.5]);

        let l = [1.0_f32, 0.0];
        let r = [0.0_f32, 1.0];
        let mut out2 = [0.0_f32; 2];
        downmix_multichannel(&[&l, &r], &mut out2, &Params::default());
        assert_eq!(out2, [0.5, 0.5]);
    }

    #[test]
    fn multichannel_51_follows_itu_bs775_and_drops_lfe() {
        use layout::{CENTER_GAIN, SURROUND_GAIN};
        let l = [1.0_f32, 0.0];
        let r = [0.0_f32, 0.0];
        let c = [0.0_f32, 1.0];
        let lfe = [10.0_f32, 10.0];
        let sl = [0.0_f32, 0.0];
        let sr = [0.0_f32, 1.0];
        let mut out = [0.0_f32; 2];

        downmix_multichannel(&[&l, &r, &c, &lfe, &sl, &sr], &mut out, &Params::default());
        assert_close(out[0], 0.5, 1e-6);
        let expected_1 = (CENTER_GAIN + (CENTER_GAIN + SURROUND_GAIN)) * 0.5;
        assert_close(out[1], expected_1, 1e-6);
    }

    #[test]
    fn multichannel_71_and_fallback_and_mismatched_lengths() {
        use layout::{CENTER_GAIN, SURROUND_GAIN};
        let l = [0.0_f32];
        let r = [0.0_f32];
        let c = [0.0_f32];
        let lfe = [99.0_f32];
        let rl = [1.0_f32];
        let rr = [0.0_f32];
        let sl = [0.0_f32];
        let sr = [1.0_f32];
        let mut out = [0.0_f32; 1];
        downmix_multichannel(&[&l, &r, &c, &lfe, &rl, &rr, &sl, &sr], &mut out, &Params::default());
        let _ = CENTER_GAIN;
        assert_close(out[0], SURROUND_GAIN, 1e-6);

        let ch = [0.4_f32, 0.8, 1.2];
        let ch_short = [0.8_f32, 0.4];
        let mut out_short = [9.0_f32; 4];
        downmix_multichannel(&[&ch, &ch_short, &ch, &ch_short], &mut out_short, &Params::default());
        assert_close(out_short[0], 0.6, 1e-6);
        assert_close(out_short[1], 0.6, 1e-6);
        assert_eq!(out_short[2], 9.0);
        assert_eq!(out_short[3], 9.0);
    }

    #[test]
    fn non_finite_params_do_not_poison_output() {
        let mut l = [0.8_f32, -0.4];
        let mut r = [0.2_f32, 0.6];
        let p_nan_bal = Params { balance: f32::NAN, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_nan_bal);
        assert!(l.iter().all(|v| v.is_finite()));
        assert_close(l[0], 0.5, 1e-6);
        assert_close(l[1], 0.1, 1e-6);
        assert_eq!(l, r);

        let mut l = [0.8_f32, -0.4];
        let mut r = [0.2_f32, 0.6];
        let p_inf_bal = Params { balance: f32::INFINITY, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_inf_bal);
        assert!(l.iter().all(|v| v.is_finite()));
        assert_close(l[0], 0.5, 1e-6);
        assert_close(l[1], 0.1, 1e-6);
        assert_eq!(l, r);

        let mut buf_nan = [0.5_f32, -0.25];
        let p_nan_gain = Params { gain: f32::NAN, ..Params::default() };
        process_mono(&mut buf_nan, &p_nan_gain);
        assert!(buf_nan.iter().all(|v| v.is_finite()));
        assert_close(buf_nan[0], 0.5, 1e-6);
        assert_close(buf_nan[1], -0.25, 1e-6);

        let mut buf_inf = [0.5_f32, -0.25];
        let p_inf_gain = Params { gain: f32::INFINITY, ..Params::default() };
        process_mono(&mut buf_inf, &p_inf_gain);
        assert!(buf_inf.iter().all(|v| v.is_finite()));
        assert_close(buf_inf[0], 0.5, 1e-6);
        assert_close(buf_inf[1], -0.25, 1e-6);
    }
}
