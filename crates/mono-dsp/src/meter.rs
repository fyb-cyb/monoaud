//! Real-time peak/RMS level metering and clipping detection (`no_std`).

/// Computes `sqrt(x)` for `no_std` targets using IEEE-754 seed + Newton-Raphson.
#[inline]
fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    // Initial bit-level approximation (fast inverse-ish seed via half exponent).
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fbb_4000);
    // Three Newton-Raphson iterations give full f32 precision.
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

/// Real-time audio level meter accumulating peak, sum-of-squares, and clipping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelMeter {
    peak: f32,
    sum_sq: f32,
    sample_count: u32,
    clipped: bool,
}

impl LevelMeter {
    /// Create a zeroed meter.
    #[inline]
    pub const fn new() -> Self {
        Self { peak: 0.0, sum_sq: 0.0, sample_count: 0, clipped: false }
    }

    /// Reset accumulated measurements for the next reporting window.
    #[inline]
    pub fn reset(&mut self) {
        self.peak = 0.0;
        self.sum_sq = 0.0;
        self.sample_count = 0;
        self.clipped = false;
    }

    /// Record one sample: `pre_clip` triggers `clipped` when `|pre_clip| > 1.0`,
    /// while `post_clip` feeds the measured peak and RMS level.
    #[inline]
    pub fn observe(&mut self, pre_clip: f32, post_clip: f32) {
        if pre_clip.is_finite() && pre_clip.abs() > 1.0 {
            self.clipped = true;
        }
        let s = if post_clip.is_finite() { post_clip } else { 0.0 };
        let abs_s = s.abs();
        if abs_s > self.peak {
            self.peak = abs_s;
        }
        self.sum_sq += s * s;
        self.sample_count = self.sample_count.saturating_add(1);
    }

    /// Maximum absolute post-clip sample observed since the last [`reset`](Self::reset).
    #[inline]
    pub const fn peak(&self) -> f32 {
        self.peak
    }

    /// Whether any pre-clip sample exceeded `±1.0` since the last [`reset`](Self::reset).
    #[inline]
    pub const fn clipped(&self) -> bool {
        self.clipped
    }

    /// Root-mean-square level of post-clip samples since the last [`reset`](Self::reset).
    #[inline]
    pub fn rms(&self) -> f32 {
        if self.sample_count == 0 {
            return 0.0;
        }
        sqrt_f32(self.sum_sq / (self.sample_count as f32))
    }
}

impl Default for LevelMeter {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}
