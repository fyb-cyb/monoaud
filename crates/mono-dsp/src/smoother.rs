//! Lock-free, allocation-free parameter smoothing for click/pop-free updates.

/// One-pole exponential smoother (`~4.2 ms` time constant at 48 kHz).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSmoother {
    current: f32,
    target: f32,
}

impl ParamSmoother {
    /// Smoothing factor per sample (`1 - exp(-1 / (tau * fs))` ≈ 0.005 at 48 kHz).
    pub const ALPHA: f32 = 0.005;
    /// Snap threshold once `|target - current| <= EPSILON` (~-80 dB, avoids f32 ULP stalls).
    pub const EPSILON: f32 = 1e-4;

    /// Create a settled smoother initialized at `initial`.
    #[inline]
    pub const fn new(initial: f32) -> Self {
        Self { current: initial, target: initial }
    }

    /// Update the target value. Non-finite inputs are ignored.
    #[inline]
    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    /// Immediately snap both current and target to `value`.
    #[inline]
    pub fn reset(&mut self, value: f32) {
        if value.is_finite() {
            self.current = value;
            self.target = value;
        }
    }

    /// Return the current smoothed value.
    #[inline]
    pub const fn current(&self) -> f32 {
        self.current
    }

    /// Return `true` when no further per-sample interpolation is needed.
    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.target - self.current).abs() <= Self::EPSILON
    }

    /// Advance the smoother by one sample and return the smoothed value.
    #[inline]
    pub fn step(&mut self) -> f32 {
        let diff = self.target - self.current;
        if diff.abs() <= Self::EPSILON {
            self.current = self.target;
        } else {
            self.current += diff * Self::ALPHA;
        }
        self.current
    }
}

/// Smoothed stereo downmix weights and per-ear output gains.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSmoother {
    pub wl: ParamSmoother,
    pub wr: ParamSmoother,
    pub out_l: ParamSmoother,
    pub out_r: ParamSmoother,
}

impl StereoSmoother {
    /// Create a smoother initialized to default `Average` (`0.5 / 0.5`) and `Both` (`1.0 / 1.0`).
    #[inline]
    pub const fn new() -> Self {
        Self {
            wl: ParamSmoother::new(0.5),
            wr: ParamSmoother::new(0.5),
            out_l: ParamSmoother::new(1.0),
            out_r: ParamSmoother::new(1.0),
        }
    }

    /// Set target downmix weights and output channel gains.
    #[inline]
    pub fn set_targets(&mut self, wl: f32, wr: f32, out_l: f32, out_r: f32) {
        self.wl.set_target(wl);
        self.wr.set_target(wr);
        self.out_l.set_target(out_l);
        self.out_r.set_target(out_r);
    }

    /// Return `true` if all four smoothed parameters have converged to their targets.
    #[inline]
    pub fn is_settled(&self) -> bool {
        self.wl.is_settled()
            && self.wr.is_settled()
            && self.out_l.is_settled()
            && self.out_r.is_settled()
    }
}

impl Default for StereoSmoother {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}
