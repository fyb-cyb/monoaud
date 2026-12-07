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

#[inline(always)]
fn sanitize_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.max(0.0)
    } else {
        1.0
    }
}

#[inline(always)]
fn sanitize_balance(balance: f32) -> f32 {
    if balance.is_finite() {
        balance.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

#[inline(always)]
fn finish<const SOFT_CLIP: bool>(sample: f32) -> f32 {
    if SOFT_CLIP {
        soft_clip(sample)
    } else {
        sample
    }
}

#[derive(Clone, Copy)]
enum StereoMix {
    Weighted { wl: f32, wr: f32 },
    LeftOnly(f32),
    RightOnly(f32),
}

impl StereoMix {
    #[inline]
    fn prepare(params: &Params) -> Self {
        let gain = sanitize_gain(params.gain);
        match params.mode {
            Mode::Average => {
                let b = sanitize_balance(params.balance);
                Self::Weighted { wl: (1.0 - b) * gain, wr: b * gain }
            }
            Mode::EqualPower => {
                let b = sanitize_balance(params.balance);
                let scale = 2.0 * core::f32::consts::FRAC_1_SQRT_2 * gain;
                Self::Weighted { wl: (1.0 - b) * scale, wr: b * scale }
            }
            Mode::LeftOnly => Self::LeftOnly(gain),
            Mode::RightOnly => Self::RightOnly(gain),
        }
    }
}

#[inline(always)]
fn scale_in_place<const SOFT_CLIP: bool>(samples: &mut [f32], scale: f32) {
    for sample in samples.iter_mut() {
        *sample = finish::<SOFT_CLIP>(*sample * scale);
    }
}

#[inline(always)]
fn copy_scaled<const SOFT_CLIP: bool>(src: &[f32], dst: &mut [f32], scale: f32) {
    for (d, &s) in dst.iter_mut().zip(src) {
        *d = finish::<SOFT_CLIP>(s * scale);
    }
}

#[inline(always)]
fn downmix_stereo_inner<const SOFT_CLIP: bool>(
    left: &mut [f32],
    right: &mut [f32],
    mix: StereoMix,
) {
    match mix {
        StereoMix::Weighted { wl, wr } => {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let m = finish::<SOFT_CLIP>(*l * wl + *r * wr);
                *l = m;
                *r = m;
            }
        }
        StereoMix::LeftOnly(gain) => {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let m = finish::<SOFT_CLIP>(*l * gain);
                *l = m;
                *r = m;
            }
        }
        StereoMix::RightOnly(gain) => {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let m = finish::<SOFT_CLIP>(*r * gain);
                *l = m;
                *r = m;
            }
        }
    }
}

#[inline(always)]
fn downmix_2ch_out<const SOFT_CLIP: bool>(l: &[f32], r: &[f32], out: &mut [f32], mix: StereoMix) {
    match mix {
        StereoMix::Weighted { wl, wr } => {
            for ((dst, &ls), &rs) in out.iter_mut().zip(l).zip(r) {
                *dst = finish::<SOFT_CLIP>(ls * wl + rs * wr);
            }
        }
        StereoMix::LeftOnly(gain) => copy_scaled::<SOFT_CLIP>(l, out, gain),
        StereoMix::RightOnly(gain) => copy_scaled::<SOFT_CLIP>(r, out, gain),
    }
}

#[inline(always)]
fn downmix_51_out<const SOFT_CLIP: bool>(inputs: &[&[f32]], out: &mut [f32], mix: StereoMix) {
    use layout::{surround51 as ch, CENTER_GAIN, SURROUND_GAIN};
    let len = out.len();
    let l = &inputs[ch::L][..len];
    let r = &inputs[ch::R][..len];
    let c = &inputs[ch::C][..len];
    let sl = &inputs[ch::SL][..len];
    let sr = &inputs[ch::SR][..len];

    match mix {
        StereoMix::Weighted { wl, wr } => {
            for i in 0..len {
                let cv = c[i] * CENTER_GAIN;
                let lv = l[i] + cv + sl[i] * SURROUND_GAIN;
                let rv = r[i] + cv + sr[i] * SURROUND_GAIN;
                out[i] = finish::<SOFT_CLIP>(lv * wl + rv * wr);
            }
        }
        StereoMix::LeftOnly(gain) => {
            for i in 0..len {
                let lv = l[i] + c[i] * CENTER_GAIN + sl[i] * SURROUND_GAIN;
                out[i] = finish::<SOFT_CLIP>(lv * gain);
            }
        }
        StereoMix::RightOnly(gain) => {
            for i in 0..len {
                let rv = r[i] + c[i] * CENTER_GAIN + sr[i] * SURROUND_GAIN;
                out[i] = finish::<SOFT_CLIP>(rv * gain);
            }
        }
    }
}

#[inline(always)]
fn downmix_71_out<const SOFT_CLIP: bool>(inputs: &[&[f32]], out: &mut [f32], mix: StereoMix) {
    use layout::{surround71 as ch, CENTER_GAIN, SURROUND_GAIN};
    let len = out.len();
    let l = &inputs[ch::L][..len];
    let r = &inputs[ch::R][..len];
    let c = &inputs[ch::C][..len];
    let rl = &inputs[ch::RL][..len];
    let rr = &inputs[ch::RR][..len];
    let sl = &inputs[ch::SL][..len];
    let sr = &inputs[ch::SR][..len];

    match mix {
        StereoMix::Weighted { wl, wr } => {
            for i in 0..len {
                let cv = c[i] * CENTER_GAIN;
                let lv = l[i] + cv + (rl[i] + sl[i]) * SURROUND_GAIN;
                let rv = r[i] + cv + (rr[i] + sr[i]) * SURROUND_GAIN;
                out[i] = finish::<SOFT_CLIP>(lv * wl + rv * wr);
            }
        }
        StereoMix::LeftOnly(gain) => {
            for i in 0..len {
                let lv = l[i] + c[i] * CENTER_GAIN + (rl[i] + sl[i]) * SURROUND_GAIN;
                out[i] = finish::<SOFT_CLIP>(lv * gain);
            }
        }
        StereoMix::RightOnly(gain) => {
            for i in 0..len {
                let rv = r[i] + c[i] * CENTER_GAIN + (rr[i] + sr[i]) * SURROUND_GAIN;
                out[i] = finish::<SOFT_CLIP>(rv * gain);
            }
        }
    }
}

/// Apply gain and optional soft clipping to a single mono buffer in place.
pub fn process_mono(samples: &mut [f32], params: &Params) {
    let gain = sanitize_gain(params.gain);
    if !params.soft_clip && gain == 1.0 {
        return;
    }
    if params.soft_clip {
        scale_in_place::<true>(samples, gain);
    } else {
        scale_in_place::<false>(samples, gain);
    }
}

/// Downmix planar stereo audio in place: after the call `left` and `right`
/// contain the same mono signal.
///
/// `left.len()` must equal `right.len()` (one render quantum is 128 frames).
pub fn downmix_stereo(left: &mut [f32], right: &mut [f32], params: &Params) {
    let len = left.len().min(right.len());
    if len == 0 {
        return;
    }
    let left = &mut left[..len];
    let right = &mut right[..len];
    let mix = StereoMix::prepare(params);
    if params.soft_clip {
        downmix_stereo_inner::<true>(left, right, mix);
    } else {
        downmix_stereo_inner::<false>(left, right, mix);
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
    if len == 0 {
        return;
    }
    let out = &mut out[..len];
    match inputs.len() {
        1 => {
            let gain = sanitize_gain(params.gain);
            let ch = &inputs[0][..len];
            if params.soft_clip {
                copy_scaled::<true>(ch, out, gain);
            } else {
                copy_scaled::<false>(ch, out, gain);
            }
        }
        2 => {
            let mix = StereoMix::prepare(params);
            let l = &inputs[0][..len];
            let r = &inputs[1][..len];
            if params.soft_clip {
                downmix_2ch_out::<true>(l, r, out, mix);
            } else {
                downmix_2ch_out::<false>(l, r, out, mix);
            }
        }
        6 => {
            let mix = StereoMix::prepare(params);
            if params.soft_clip {
                downmix_51_out::<true>(inputs, out, mix);
            } else {
                downmix_51_out::<false>(inputs, out, mix);
            }
        }
        8 => {
            let mix = StereoMix::prepare(params);
            if params.soft_clip {
                downmix_71_out::<true>(inputs, out, mix);
            } else {
                downmix_71_out::<false>(inputs, out, mix);
            }
        }
        n => {
            let scale = (1.0 / (n as f32)) * sanitize_gain(params.gain);
            out.copy_from_slice(&inputs[0][..len]);
            for ch in &inputs[1..] {
                for (dst, &src) in out.iter_mut().zip(&ch[..len]) {
                    *dst += src;
                }
            }
            if params.soft_clip {
                scale_in_place::<true>(out, scale);
            } else {
                scale_in_place::<false>(out, scale);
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

    #[test]
    fn left_and_right_only_ignore_nan_in_other_channel() {
        let mut l = [0.25_f32, -0.5];
        let mut r = [f32::NAN, f32::INFINITY];
        downmix_stereo(&mut l, &mut r, &Params { mode: Mode::LeftOnly, ..Params::DEFAULT });
        assert_eq!(l, [0.25, -0.5]);
        assert_eq!(r, [0.25, -0.5]);

        let mut l = [f32::NAN, f32::NEG_INFINITY];
        let mut r = [-0.25_f32, 0.75];
        downmix_stereo(&mut l, &mut r, &Params { mode: Mode::RightOnly, ..Params::DEFAULT });
        assert_eq!(l, [-0.25, 0.75]);
        assert_eq!(r, [-0.25, 0.75]);
    }

    #[test]
    fn equal_power_with_balance_gain_and_soft_clip() {
        let mut l = [1.0_f32, 0.5];
        let mut r = [0.5_f32, 1.0];
        let p = Params { mode: Mode::EqualPower, balance: 0.25, gain: 2.0, soft_clip: true };
        downmix_stereo(&mut l, &mut r, &p);
        assert_eq!(l, r);

        let scale = 2.0 * core::f32::consts::FRAC_1_SQRT_2 * 2.0;
        let expected0 = soft_clip((1.0 * 0.75 + 0.5 * 0.25) * scale);
        let expected1 = soft_clip((0.5 * 0.75 + 1.0 * 0.25) * scale);
        assert_close(l[0], expected0, 1e-6);
        assert_close(l[1], expected1, 1e-6);
    }

    #[test]
    fn process_mono_identity_fast_path_preserves_samples() {
        let mut buf = [0.0_f32, -0.5, 1.5, -2.0];
        let orig = buf;
        process_mono(&mut buf, &Params::DEFAULT);
        assert_eq!(buf, orig);
    }

    #[test]
    fn multichannel_51_and_71_modes_and_soft_clip() {
        use layout::{CENTER_GAIN, SURROUND_GAIN};

        let l = [1.0_f32];
        let r = [0.2_f32];
        let c = [0.5_f32];
        let lfe = [10.0_f32];
        let sl = [0.4_f32];
        let sr = [0.1_f32];
        let mut out = [0.0_f32; 1];

        let p51 = Params { mode: Mode::EqualPower, balance: 0.5, gain: 2.0, soft_clip: true };
        downmix_multichannel(&[&l, &r, &c, &lfe, &sl, &sr], &mut out, &p51);
        let lv = l[0] + c[0] * CENTER_GAIN + sl[0] * SURROUND_GAIN;
        let rv = r[0] + c[0] * CENTER_GAIN + sr[0] * SURROUND_GAIN;
        let expected51 = soft_clip((lv + rv) * core::f32::consts::FRAC_1_SQRT_2 * 2.0);
        assert_close(out[0], expected51, 1e-6);

        let rl = [0.3_f32];
        let rr = [0.2_f32];
        let p71 = Params { mode: Mode::LeftOnly, balance: 0.9, gain: 1.5, soft_clip: true };
        downmix_multichannel(&[&l, &r, &c, &lfe, &rl, &rr, &sl, &sr], &mut out, &p71);
        let lv71 = l[0] + c[0] * CENTER_GAIN + (rl[0] + sl[0]) * SURROUND_GAIN;
        assert_close(out[0], soft_clip(lv71 * 1.5), 1e-6);
    }
}
