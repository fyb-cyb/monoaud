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
pub mod meter;
pub mod modes;
pub mod smoother;

pub use meter::LevelMeter;
pub use modes::{Mode, OutputRoute, Params};
pub use smoother::{ParamSmoother, StereoSmoother};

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
        let right_sign = if params.phase_invert_right { -1.0 } else { 1.0 };
        match params.mode {
            Mode::Average => {
                let b = sanitize_balance(params.balance);
                Self::Weighted { wl: (1.0 - b) * gain, wr: b * gain * right_sign }
            }
            Mode::EqualPower => {
                let b = sanitize_balance(params.balance);
                let scale = 2.0 * core::f32::consts::FRAC_1_SQRT_2 * gain;
                Self::Weighted { wl: (1.0 - b) * scale, wr: b * scale * right_sign }
            }
            Mode::LeftOnly => Self::LeftOnly(gain),
            Mode::RightOnly => Self::RightOnly(gain * right_sign),
        }
    }

    #[inline]
    const fn weights(self) -> (f32, f32) {
        match self {
            StereoMix::Weighted { wl, wr } => (wl, wr),
            StereoMix::LeftOnly(gain) => (gain, 0.0),
            StereoMix::RightOnly(gain) => (0.0, gain),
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
    route: OutputRoute,
) {
    let (gl, gr) = route.channel_gains();
    match mix {
        StereoMix::Weighted { wl, wr } => {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let m = finish::<SOFT_CLIP>(*l * wl + *r * wr);
                *l = m * gl;
                *r = m * gr;
            }
        }
        StereoMix::LeftOnly(gain) => {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let m = finish::<SOFT_CLIP>(*l * gain);
                *l = m * gl;
                *r = m * gr;
            }
        }
        StereoMix::RightOnly(gain) => {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let m = finish::<SOFT_CLIP>(*r * gain);
                *l = m * gl;
                *r = m * gr;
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
/// contain the mono signal routed according to `params.output_route`.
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
        downmix_stereo_inner::<true>(left, right, mix, params.output_route);
    } else {
        downmix_stereo_inner::<false>(left, right, mix, params.output_route);
    }
}

/// Route a mono buffer into planar stereo `(left, right)` outputs according to `route`.
pub fn apply_output_route(mono: &[f32], left: &mut [f32], right: &mut [f32], route: OutputRoute) {
    let len = mono.len().min(left.len()).min(right.len());
    if len == 0 {
        return;
    }
    let src = &mono[..len];
    let dst_l = &mut left[..len];
    let dst_r = &mut right[..len];
    match route {
        OutputRoute::Both => {
            dst_l.copy_from_slice(src);
            dst_r.copy_from_slice(src);
        }
        OutputRoute::LeftOnly => {
            dst_l.copy_from_slice(src);
            dst_r.fill(0.0);
        }
        OutputRoute::RightOnly => {
            dst_l.fill(0.0);
            dst_r.copy_from_slice(src);
        }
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

/// Stateful real-time processor combining parameter smoothing, downmixing,
/// output ear routing, and optional level metering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Processor {
    smoother: StereoSmoother,
    meter: LevelMeter,
    metering_enabled: bool,
}

impl Processor {
    /// Create a new processor with default settled smoother and metering disabled.
    #[inline]
    pub const fn new() -> Self {
        Self { smoother: StereoSmoother::new(), meter: LevelMeter::new(), metering_enabled: false }
    }

    /// Enable or disable real-time peak/RMS metering. Disabling resets the meter.
    #[inline]
    pub fn set_metering(&mut self, enabled: bool) {
        self.metering_enabled = enabled;
        if !enabled {
            self.meter.reset();
        }
    }

    /// Access the accumulated level meter.
    #[inline]
    pub const fn meter(&self) -> &LevelMeter {
        &self.meter
    }

    /// Reset accumulated meter readings for the next reporting window.
    #[inline]
    pub fn reset_meter(&mut self) {
        self.meter.reset();
    }

    /// Snap the internal parameter smoother to stereo `params` immediately (useful in tests).
    pub fn snap_params(&mut self, params: &Params) {
        let (wl, wr) = StereoMix::prepare(params).weights();
        let (gl, gr) = params.output_route.channel_gains();
        self.smoother.wl.reset(wl);
        self.smoother.wr.reset(wr);
        self.smoother.out_l.reset(gl);
        self.smoother.out_r.reset(gr);
    }

    /// Snap the internal parameter smoother to mono-input `params` immediately (useful in tests).
    pub fn snap_mono_params(&mut self, params: &Params) {
        let gain = sanitize_gain(params.gain);
        let (gl, gr) = params.output_route.channel_gains();
        self.smoother.wl.reset(gain);
        self.smoother.wr.reset(0.0);
        self.smoother.out_l.reset(gl);
        self.smoother.out_r.reset(gr);
    }

    /// Process a mono input slice into stereo `(out_l, out_r)` outputs with smoothing and metering.
    pub fn process_mono_to_stereo(
        &mut self,
        input: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        params: &Params,
    ) {
        let len = input.len().min(out_l.len()).min(out_r.len());
        if len == 0 {
            return;
        }
        let gain = sanitize_gain(params.gain);
        let (gl, gr) = params.output_route.channel_gains();
        self.smoother.set_targets(gain, 0.0, gl, gr);

        let src = &input[..len];
        let dst_l = &mut out_l[..len];
        let dst_r = &mut out_r[..len];
        match (params.soft_clip, self.metering_enabled) {
            (false, false) => self.mono_loop::<false, false>(src, dst_l, dst_r, gain, gl, gr),
            (true, false) => self.mono_loop::<true, false>(src, dst_l, dst_r, gain, gl, gr),
            (false, true) => self.mono_loop::<false, true>(src, dst_l, dst_r, gain, gl, gr),
            (true, true) => self.mono_loop::<true, true>(src, dst_l, dst_r, gain, gl, gr),
        }
    }

    #[inline(always)]
    fn mono_loop<const SOFT_CLIP: bool, const METER: bool>(
        &mut self,
        src: &[f32],
        dst_l: &mut [f32],
        dst_r: &mut [f32],
        gain: f32,
        gl: f32,
        gr: f32,
    ) {
        if self.smoother.is_settled() {
            for ((&s, l), r) in src.iter().zip(dst_l.iter_mut()).zip(dst_r.iter_mut()) {
                let pre = s * gain;
                let post = finish::<SOFT_CLIP>(pre);
                if METER {
                    self.meter.observe(pre, post);
                }
                *l = post * gl;
                *r = post * gr;
            }
        } else {
            for ((&s, l), r) in src.iter().zip(dst_l.iter_mut()).zip(dst_r.iter_mut()) {
                let g = self.smoother.wl.step();
                let _ = self.smoother.wr.step();
                let ol = self.smoother.out_l.step();
                let or = self.smoother.out_r.step();
                let pre = s * g;
                let post = finish::<SOFT_CLIP>(pre);
                if METER {
                    self.meter.observe(pre, post);
                }
                *l = post * ol;
                *r = post * or;
            }
        }
    }

    /// Process planar stereo buffers in place with smoothing, phase invert, output route, and metering.
    pub fn process_stereo(&mut self, left: &mut [f32], right: &mut [f32], params: &Params) {
        let len = left.len().min(right.len());
        if len == 0 {
            return;
        }
        let left = &mut left[..len];
        let right = &mut right[..len];

        let mix = StereoMix::prepare(params);
        let (wl, wr) = mix.weights();
        let (gl, gr) = params.output_route.channel_gains();
        self.smoother.set_targets(wl, wr, gl, gr);

        if self.smoother.is_settled() && !self.metering_enabled {
            if params.soft_clip {
                downmix_stereo_inner::<true>(left, right, mix, params.output_route);
            } else {
                downmix_stereo_inner::<false>(left, right, mix, params.output_route);
            }
            return;
        }

        match (params.soft_clip, self.metering_enabled) {
            (false, false) => self.stereo_loop::<false, false>(left, right, wl, wr, gl, gr),
            (true, false) => self.stereo_loop::<true, false>(left, right, wl, wr, gl, gr),
            (false, true) => self.stereo_loop::<false, true>(left, right, wl, wr, gl, gr),
            (true, true) => self.stereo_loop::<true, true>(left, right, wl, wr, gl, gr),
        }
    }

    #[inline(always)]
    fn stereo_loop<const SOFT_CLIP: bool, const METER: bool>(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        wl: f32,
        wr: f32,
        gl: f32,
        gr: f32,
    ) {
        if self.smoother.is_settled() {
            match (wl != 0.0, wr != 0.0) {
                (true, true) => {
                    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                        let pre = *l * wl + *r * wr;
                        let post = finish::<SOFT_CLIP>(pre);
                        if METER {
                            self.meter.observe(pre, post);
                        }
                        *l = post * gl;
                        *r = post * gr;
                    }
                }
                (true, false) => {
                    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                        let pre = *l * wl;
                        let post = finish::<SOFT_CLIP>(pre);
                        if METER {
                            self.meter.observe(pre, post);
                        }
                        *l = post * gl;
                        *r = post * gr;
                    }
                }
                (false, true) => {
                    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                        let pre = *r * wr;
                        let post = finish::<SOFT_CLIP>(pre);
                        if METER {
                            self.meter.observe(pre, post);
                        }
                        *l = post * gl;
                        *r = post * gr;
                    }
                }
                (false, false) => {
                    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                        let pre = 0.0;
                        let post = finish::<SOFT_CLIP>(pre);
                        if METER {
                            self.meter.observe(pre, post);
                        }
                        *l = post * gl;
                        *r = post * gr;
                    }
                }
            }
        } else {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let c_wl = self.smoother.wl.step();
                let c_wr = self.smoother.wr.step();
                let c_gl = self.smoother.out_l.step();
                let c_gr = self.smoother.out_r.step();
                let ls = if c_wl != 0.0 { *l * c_wl } else { 0.0 };
                let rs = if c_wr != 0.0 { *r * c_wr } else { 0.0 };
                let pre = ls + rs;
                let post = finish::<SOFT_CLIP>(pre);
                if METER {
                    self.meter.observe(pre, post);
                }
                *l = post * c_gl;
                *r = post * c_gr;
            }
        }
    }

    /// Apply optional soft clipping to an unclipped mono buffer, observe metering
    /// (recording pre-clip overshoots even when soft-clipped), and route to `(out_l, out_r)`.
    pub fn finish_and_route_mono(
        &mut self,
        pre_clip_mono: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        soft_clip_enabled: bool,
        route: OutputRoute,
    ) {
        let len = pre_clip_mono.len().min(out_l.len()).min(out_r.len());
        if len == 0 {
            return;
        }
        if !soft_clip_enabled && !self.metering_enabled {
            apply_output_route(pre_clip_mono, out_l, out_r, route);
            return;
        }
        let src = &pre_clip_mono[..len];
        let dst_l = &mut out_l[..len];
        let dst_r = &mut out_r[..len];
        let (gl, gr) = route.channel_gains();
        match (soft_clip_enabled, self.metering_enabled) {
            (false, false) => unreachable!(),
            (true, false) => self.finish_route_loop::<true, false>(src, dst_l, dst_r, gl, gr),
            (false, true) => self.finish_route_loop::<false, true>(src, dst_l, dst_r, gl, gr),
            (true, true) => self.finish_route_loop::<true, true>(src, dst_l, dst_r, gl, gr),
        }
    }

    #[inline(always)]
    fn finish_route_loop<const SOFT_CLIP: bool, const METER: bool>(
        &mut self,
        src: &[f32],
        dst_l: &mut [f32],
        dst_r: &mut [f32],
        gl: f32,
        gr: f32,
    ) {
        for ((&pre, l), r) in src.iter().zip(dst_l.iter_mut()).zip(dst_r.iter_mut()) {
            let post = finish::<SOFT_CLIP>(pre);
            if METER {
                self.meter.observe(pre, post);
            }
            *l = post * gl;
            *r = post * gr;
        }
    }

    /// Route an already-downmixed mono slice into `(out_l, out_r)` and observe metering if enabled.
    pub fn route_mono_to_stereo(
        &mut self,
        mono: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        route: OutputRoute,
    ) {
        self.finish_and_route_mono(mono, out_l, out_r, false, route);
    }

    /// Downmix N planar channels into `scratch`, then route to `(out_l, out_r)` with optional metering.
    pub fn process_multichannel(
        &mut self,
        inputs: &[&[f32]],
        scratch: &mut [f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        params: &Params,
    ) {
        if inputs.is_empty() || scratch.is_empty() || out_l.is_empty() || out_r.is_empty() {
            return;
        }
        let len = inputs
            .iter()
            .fold(scratch.len().min(out_l.len()).min(out_r.len()), |acc, ch| acc.min(ch.len()));
        if len == 0 {
            return;
        }
        let mono = &mut scratch[..len];
        let unclipped = Params { soft_clip: false, ..*params };
        downmix_multichannel(inputs, mono, &unclipped);
        self.finish_and_route_mono(mono, out_l, out_r, params.soft_clip, params.output_route);
    }
}

impl Default for Processor {
    #[inline]
    fn default() -> Self {
        Self::new()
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
        let p = Params {
            mode: Mode::EqualPower,
            balance: 0.25,
            gain: 2.0,
            soft_clip: true,
            ..Params::default()
        };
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

        let p51 = Params {
            mode: Mode::EqualPower,
            balance: 0.5,
            gain: 2.0,
            soft_clip: true,
            ..Params::default()
        };
        downmix_multichannel(&[&l, &r, &c, &lfe, &sl, &sr], &mut out, &p51);
        let lv = l[0] + c[0] * CENTER_GAIN + sl[0] * SURROUND_GAIN;
        let rv = r[0] + c[0] * CENTER_GAIN + sr[0] * SURROUND_GAIN;
        let expected51 = soft_clip((lv + rv) * core::f32::consts::FRAC_1_SQRT_2 * 2.0);
        assert_close(out[0], expected51, 1e-6);

        let rl = [0.3_f32];
        let rr = [0.2_f32];
        let p71 = Params {
            mode: Mode::LeftOnly,
            balance: 0.9,
            gain: 1.5,
            soft_clip: true,
            ..Params::default()
        };
        downmix_multichannel(&[&l, &r, &c, &lfe, &rl, &rr, &sl, &sr], &mut out, &p71);
        let lv71 = l[0] + c[0] * CENTER_GAIN + (rl[0] + sl[0]) * SURROUND_GAIN;
        assert_close(out[0], soft_clip(lv71 * 1.5), 1e-6);
    }

    #[test]
    fn output_route_mutes_unused_ear() {
        let mut l = [0.6_f32, -0.4];
        let mut r = [0.2_f32, 0.8];
        let p_left = Params { output_route: OutputRoute::LeftOnly, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_left);
        assert_close(l[0], 0.4, 1e-6);
        assert_close(l[1], 0.2, 1e-6);
        assert_eq!(r, [0.0, 0.0]);

        let mut l = [0.6_f32, -0.4];
        let mut r = [0.2_f32, 0.8];
        let p_right = Params { output_route: OutputRoute::RightOnly, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_right);
        assert_eq!(l, [0.0, 0.0]);
        assert_close(r[0], 0.4, 1e-6);
        assert_close(r[1], 0.2, 1e-6);

        assert_eq!(OutputRoute::from_u32(0), OutputRoute::Both);
        assert_eq!(OutputRoute::from_u32(1), OutputRoute::LeftOnly);
        assert_eq!(OutputRoute::from_u32(2), OutputRoute::RightOnly);
        assert_eq!(OutputRoute::from_u32(99), OutputRoute::Both);
    }

    #[test]
    fn phase_invert_right_recovers_out_of_phase_stereo() {
        // Out-of-phase stereo (L = -R) cancels without phase invert and sums with it.
        let mut l = [0.5_f32, -0.8];
        let mut r = [-0.5_f32, 0.8];
        downmix_stereo(&mut l, &mut r, &Params::default());
        assert_close(l[0], 0.0, 1e-6);
        assert_close(l[1], 0.0, 1e-6);

        let mut l = [0.5_f32, -0.8];
        let mut r = [-0.5_f32, 0.8];
        let p_inv = Params { phase_invert_right: true, ..Params::default() };
        downmix_stereo(&mut l, &mut r, &p_inv);
        assert_close(l[0], 0.5, 1e-6);
        assert_close(l[1], -0.8, 1e-6);
        assert_eq!(l, r);
    }

    #[test]
    fn param_smoother_converges_without_step_jump() {
        let mut s = ParamSmoother::new(0.0);
        assert!(s.is_settled());
        s.set_target(1.0);
        assert!(!s.is_settled());

        let first = s.step();
        assert!(first > 0.0 && first < 0.02);
        let mut prev = first;
        for _ in 0..4000 {
            let cur = s.step();
            assert!(cur >= prev);
            prev = cur;
        }
        assert!(s.is_settled());
        assert_eq!(s.step(), 1.0);
    }

    #[test]
    fn level_meter_tracks_peak_rms_and_clipping() {
        let mut meter = LevelMeter::new();
        assert_eq!(meter.peak(), 0.0);
        assert_eq!(meter.rms(), 0.0);
        assert!(!meter.clipped());

        // Unit-amplitude square wave -> RMS = 1.0, peak = 1.0, not clipped.
        for s in [1.0_f32, -1.0, 1.0, -1.0] {
            meter.observe(s, s);
        }
        assert_close(meter.peak(), 1.0, 1e-6);
        assert_close(meter.rms(), 1.0, 1e-5);
        assert!(!meter.clipped());

        // Pre-clip > 1.0 sets clipped flag even if soft-clipped post sample <= 1.0.
        meter.reset();
        meter.observe(1.5, soft_clip(1.5));
        assert!(meter.clipped());
        assert!(meter.peak() < 1.0 && meter.peak() > 0.8);
    }

    #[test]
    fn processor_smooths_and_meters_stereo() {
        let mut proc = Processor::new();
        proc.set_metering(true);
        let p = Params {
            gain: 2.0,
            soft_clip: true,
            output_route: OutputRoute::LeftOnly,
            ..Params::default()
        };
        let mut l = [0.6_f32; 128];
        let mut r = [0.6_f32; 128];
        proc.process_stereo(&mut l, &mut r, &p);

        // First sample should smoothly ramp instead of jumping straight to final gain.
        assert!(l[0] < l[127]);
        // Output route LeftOnly starts ramping right channel down toward 0.
        assert!(r[127] < r[0]);
        assert!(proc.meter().peak() > 0.0);
        assert!(proc.meter().rms() > 0.0);

        proc.reset_meter();
        assert_eq!(proc.meter().peak(), 0.0);
        assert_eq!(proc.meter().rms(), 0.0);
        assert!(!proc.meter().clipped());
    }

    #[test]
    fn mode_and_output_route_abi_and_channel_gains() {
        assert_eq!(Mode::from_u32(0), Mode::Average);
        assert_eq!(Mode::from_u32(1), Mode::EqualPower);
        assert_eq!(Mode::from_u32(2), Mode::LeftOnly);
        assert_eq!(Mode::from_u32(3), Mode::RightOnly);
        assert_eq!(Mode::from_u32(4), Mode::Average);
        assert_eq!(Mode::from_u32(u32::MAX), Mode::Average);

        assert_eq!(OutputRoute::Both.channel_gains(), (1.0, 1.0));
        assert_eq!(OutputRoute::LeftOnly.channel_gains(), (1.0, 0.0));
        assert_eq!(OutputRoute::RightOnly.channel_gains(), (0.0, 1.0));
    }

    #[test]
    fn soft_clip_exact_boundaries_and_monotonicity() {
        assert_eq!(soft_clip(3.0), 1.0);
        assert_eq!(soft_clip(-3.0), -1.0);
        assert_eq!(soft_clip(f32::INFINITY), 1.0);
        assert_eq!(soft_clip(f32::NEG_INFINITY), -1.0);

        let near_pos = soft_clip(2.5);
        let near_neg = soft_clip(-2.5);
        assert!(near_pos < 1.0 && near_pos > 0.99);
        assert!(near_neg > -1.0 && near_neg < -0.99);

        let mut prev = -1.0_f32;
        for step in -29..=29 {
            let x = (step as f32) * 0.1;
            let y = soft_clip(x);
            assert!(y > prev, "non-monotonic at x={x}: {y} <= {prev}");
            prev = y;
        }
        assert!(soft_clip(3.0) > prev);
    }

    #[test]
    fn apply_output_route_modes_and_length_guards() {
        let mono = [0.25_f32, -0.5, 0.75];
        let mut l = [9.0_f32; 4];
        let mut r = [9.0_f32; 2];
        apply_output_route(&mono, &mut l, &mut r, OutputRoute::Both);
        assert_eq!(l, [0.25, -0.5, 9.0, 9.0]);
        assert_eq!(r, [0.25, -0.5]);

        let mut l_only = [0.0_f32; 3];
        let mut r_only = [1.0_f32; 3];
        apply_output_route(&mono, &mut l_only, &mut r_only, OutputRoute::LeftOnly);
        assert_eq!(l_only, [0.25, -0.5, 0.75]);
        assert_eq!(r_only, [0.0, 0.0, 0.0]);

        let mut l_muted = [1.0_f32; 3];
        let mut r_pass = [0.0_f32; 3];
        apply_output_route(&mono, &mut l_muted, &mut r_pass, OutputRoute::RightOnly);
        assert_eq!(l_muted, [0.0, 0.0, 0.0]);
        assert_eq!(r_pass, [0.25, -0.5, 0.75]);

        let mut empty_l: [f32; 0] = [];
        let mut empty_r = [5.0_f32; 2];
        apply_output_route(&mono, &mut empty_l, &mut empty_r, OutputRoute::Both);
        assert_eq!(empty_r, [5.0, 5.0]);
    }

    #[test]
    fn downmix_stereo_empty_mismatched_and_phase_invert_combinations() {
        let mut empty: [f32; 0] = [];
        let mut non_empty = [0.5_f32; 2];
        downmix_stereo(&mut empty, &mut non_empty, &Params::default());
        assert_eq!(non_empty, [0.5, 0.5]);

        let mut l_short = [1.0_f32, 0.5];
        let mut r_long = [0.0_f32, 0.5, 9.0];
        downmix_stereo(&mut l_short, &mut r_long, &Params::default());
        assert_eq!(l_short, [0.5, 0.5]);
        assert_eq!(r_long, [0.5, 0.5, 9.0]);

        let mut l = [0.2_f32, -0.6];
        let mut r = [0.4_f32, -0.8];
        let p_right_inv = Params {
            mode: Mode::RightOnly,
            phase_invert_right: true,
            gain: 1.5,
            ..Params::default()
        };
        downmix_stereo(&mut l, &mut r, &p_right_inv);
        assert_close(l[0], -0.6, 1e-6);
        assert_close(l[1], 1.2, 1e-6);
        assert_eq!(l, r);

        let mut l = [0.8_f32];
        let mut r = [-0.4_f32];
        let p_ep_inv = Params {
            mode: Mode::EqualPower,
            balance: 0.25,
            gain: 1.5,
            phase_invert_right: true,
            ..Params::default()
        };
        downmix_stereo(&mut l, &mut r, &p_ep_inv);
        let scale = 2.0 * core::f32::consts::FRAC_1_SQRT_2 * 1.5;
        let expected = (0.8 * 0.75 + 0.4 * 0.25) * scale;
        assert_close(l[0], expected, 1e-6);
        assert_eq!(l, r);
    }

    #[test]
    fn downmix_multichannel_edge_cases_and_modes() {
        let mut out = [7.0_f32; 2];
        downmix_multichannel(&[], &mut out, &Params::default());
        assert_eq!(out, [7.0, 7.0]);

        let ch = [0.5_f32; 2];
        let mut empty_out: [f32; 0] = [];
        downmix_multichannel(&[&ch], &mut empty_out, &Params::default());

        let empty_ch: [f32; 0] = [];
        downmix_multichannel(&[&ch, &empty_ch], &mut out, &Params::default());
        assert_eq!(out, [7.0, 7.0]);

        use layout::{CENTER_GAIN, SURROUND_GAIN};
        let l = [0.1_f32];
        let r = [0.4_f32];
        let c = [0.5_f32];
        let lfe = [20.0_f32];
        let rl = [0.2_f32];
        let rr = [0.3_f32];
        let sl = [0.1_f32];
        let sr = [0.2_f32];
        let mut out1 = [0.0_f32; 1];

        let p_right_inv = Params {
            mode: Mode::RightOnly,
            phase_invert_right: true,
            gain: 2.0,
            ..Params::default()
        };
        downmix_multichannel(&[&l, &r, &c, &lfe, &sl, &sr], &mut out1, &p_right_inv);
        let rv51 = r[0] + c[0] * CENTER_GAIN + sr[0] * SURROUND_GAIN;
        assert_close(out1[0], -rv51 * 2.0, 1e-6);

        downmix_multichannel(&[&l, &r, &c, &lfe, &rl, &rr, &sl, &sr], &mut out1, &p_right_inv);
        let rv71 = r[0] + c[0] * CENTER_GAIN + (rr[0] + sr[0]) * SURROUND_GAIN;
        assert_close(out1[0], -rv71 * 2.0, 1e-6);

        let ch0 = [1.5_f32];
        let ch1 = [1.5_f32];
        let ch2 = [1.5_f32];
        let mut out3 = [0.0_f32; 1];
        let p_3ch = Params { gain: 2.0, soft_clip: true, ..Params::default() };
        downmix_multichannel(&[&ch0, &ch1, &ch2], &mut out3, &p_3ch);
        assert_eq!(out3[0], 1.0);
    }

    #[test]
    fn param_smoother_boundaries_reset_and_non_finite() {
        let mut s = ParamSmoother::new(1.0);
        s.set_target(f32::NAN);
        s.set_target(f32::INFINITY);
        assert_eq!(s.current(), 1.0);
        assert!(s.is_settled());

        s.set_target(0.0);
        assert!(!s.is_settled());
        let mut prev = 1.0;
        for _ in 0..4000 {
            let cur = s.step();
            assert!(cur <= prev);
            prev = cur;
        }
        assert!(s.is_settled());
        assert_eq!(s.step(), 0.0);

        s.reset(0.5);
        s.reset(f32::NEG_INFINITY);
        assert_eq!(s.current(), 0.5);
        assert!(s.is_settled());

        s.reset(0.5);
        s.set_target(0.5 + ParamSmoother::EPSILON * 2.0);
        assert!(!s.is_settled());

        s.reset(0.5);
        s.set_target(0.5 + ParamSmoother::EPSILON * 0.5);
        assert!(s.is_settled());
        assert_eq!(s.step(), 0.5 + ParamSmoother::EPSILON * 0.5);

        let mut stereo = StereoSmoother::new();
        assert!(stereo.is_settled());
        stereo.set_targets(0.5, 0.5, 1.0, 0.0);
        assert!(!stereo.is_settled());
    }

    #[test]
    fn level_meter_boundaries_negative_peak_and_non_finite() {
        let mut meter = LevelMeter::new();
        meter.observe(1.0, 1.0);
        meter.observe(-1.0, -1.0);
        assert!(!meter.clipped());
        assert_close(meter.peak(), 1.0, 1e-6);

        meter.observe(-1.001, -0.9);
        assert!(meter.clipped());
        assert_close(meter.peak(), 1.0, 1e-6);

        meter.reset();
        meter.observe(-0.9, -0.9);
        assert!(!meter.clipped());
        assert_close(meter.peak(), 0.9, 1e-6);

        meter.reset();
        meter.observe(0.0, 0.0);
        meter.observe(1.0, 1.0);
        assert_close(meter.rms(), core::f32::consts::FRAC_1_SQRT_2, 1e-5);

        meter.reset();
        meter.observe(f32::NAN, f32::INFINITY);
        meter.observe(f32::NEG_INFINITY, f32::NAN);
        assert!(!meter.clipped());
        assert_eq!(meter.peak(), 0.0);
        assert_eq!(meter.rms(), 0.0);
    }

    #[test]
    fn processor_mono_to_stereo_smoothing_routing_and_clipping() {
        let mut proc = Processor::new();
        let mut empty_in: [f32; 0] = [];
        let mut out_l = [3.0_f32; 2];
        let mut out_r = [3.0_f32; 2];
        proc.process_mono_to_stereo(&empty_in, &mut out_l, &mut out_r, &Params::default());
        assert_eq!(out_l, [3.0, 3.0]);
        assert_eq!(out_r, [3.0, 3.0]);

        proc.set_metering(true);
        let p = Params {
            gain: 2.0,
            soft_clip: true,
            output_route: OutputRoute::RightOnly,
            ..Params::default()
        };
        let input = [0.8_f32; 1024];
        let mut l = [0.0_f32; 1024];
        let mut r = [0.0_f32; 1024];
        proc.process_mono_to_stereo(&input, &mut l, &mut r, &p);
        assert!(r[1023] > r[0]);
        assert!(l[1023] < l[0] && l[1023] < 0.02);
        assert!(proc.meter().clipped());

        proc.reset_meter();
        proc.snap_mono_params(&p);
        proc.process_mono_to_stereo(&[0.8, 0.8], &mut l[..2], &mut r[..2], &p);
        assert_eq!(l[..2], [0.0, 0.0]);
        assert_close(r[0], soft_clip(1.6), 1e-6);
        assert!(proc.meter().clipped());
        assert_close(proc.meter().peak(), soft_clip(1.6), 1e-6);

        let _ = &mut empty_in;
    }

    #[test]
    fn processor_stereo_settled_metering_all_weight_branches_and_disable() {
        let mut proc = Processor::new();
        let mut empty: [f32; 0] = [];
        let mut non_empty = [1.0_f32; 2];
        proc.process_stereo(&mut empty, &mut non_empty, &Params::default());
        assert_eq!(non_empty, [1.0, 1.0]);

        proc.set_metering(true);

        // (true, true): Average
        let p_avg = Params::default();
        proc.snap_params(&p_avg);
        let mut l = [0.8_f32, 0.2];
        let mut r = [0.4_f32, 0.6];
        proc.process_stereo(&mut l, &mut r, &p_avg);
        assert_close(l[0], 0.6, 1e-6);
        assert_close(l[1], 0.4, 1e-6);
        assert_close(proc.meter().peak(), 0.6, 1e-6);

        // (true, false): LeftOnly
        proc.reset_meter();
        let p_left = Params { mode: Mode::LeftOnly, ..Params::default() };
        proc.snap_params(&p_left);
        let mut l = [0.7_f32];
        let mut r = [0.1_f32];
        proc.process_stereo(&mut l, &mut r, &p_left);
        assert_close(l[0], 0.7, 1e-6);
        assert_close(proc.meter().peak(), 0.7, 1e-6);

        // (false, true): RightOnly
        proc.reset_meter();
        let p_right = Params { mode: Mode::RightOnly, ..Params::default() };
        proc.snap_params(&p_right);
        let mut l = [0.1_f32];
        let mut r = [-0.9_f32];
        proc.process_stereo(&mut l, &mut r, &p_right);
        assert_close(l[0], -0.9, 1e-6);
        assert_close(proc.meter().peak(), 0.9, 1e-6);

        // (false, false): gain 0.0
        proc.reset_meter();
        let p_zero = Params { gain: 0.0, ..Params::default() };
        proc.snap_params(&p_zero);
        let mut l = [0.9_f32];
        let mut r = [0.9_f32];
        proc.process_stereo(&mut l, &mut r, &p_zero);
        assert_eq!(l, [0.0]);
        assert_eq!(r, [0.0]);
        assert_eq!(proc.meter().peak(), 0.0);

        // Disabling metering resets accumulated meter values.
        let p_clip = Params { gain: 2.0, ..Params::default() };
        proc.snap_params(&p_clip);
        let mut l = [0.9_f32];
        let mut r = [0.9_f32];
        proc.process_stereo(&mut l, &mut r, &p_clip);
        assert!(proc.meter().clipped());
        proc.set_metering(false);
        assert_eq!(proc.meter().peak(), 0.0);
        assert_eq!(proc.meter().rms(), 0.0);
        assert!(!proc.meter().clipped());
    }

    #[test]
    fn processor_multichannel_soft_clip_preserves_clipping_detection() {
        let mut proc = Processor::new();
        proc.set_metering(true);

        let l = [1.0_f32; 2];
        let r = [1.0_f32; 2];
        let c = [0.5_f32; 2];
        let lfe = [5.0_f32; 2];
        let sl = [0.5_f32; 2];
        let sr = [0.5_f32; 2];
        let mut scratch = [0.0_f32; 2];
        let mut out_l = [0.0_f32; 2];
        let mut out_r = [9.0_f32; 2];
        let p = Params {
            gain: 2.0,
            soft_clip: true,
            output_route: OutputRoute::LeftOnly,
            ..Params::default()
        };

        proc.process_multichannel(
            &[&l, &r, &c, &lfe, &sl, &sr],
            &mut scratch,
            &mut out_l,
            &mut out_r,
            &p,
        );
        assert!(proc.meter().clipped());
        assert!(out_l[0] > 0.8 && out_l[0] <= 1.0);
        assert_eq!(out_r, [0.0, 0.0]);

        // Empty slice guard leaves outputs untouched.
        let mut untouched = [4.0_f32; 2];
        proc.process_multichannel(&[], &mut scratch, &mut untouched, &mut out_r, &p);
        assert_eq!(untouched, [4.0, 4.0]);
    }
}
