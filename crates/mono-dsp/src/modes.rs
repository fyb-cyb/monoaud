//! Downmix modes and runtime parameters.

/// How left/right are combined into mono.
///
/// The `u32` values are part of the worklet C ABI (`set_mode`) and the
/// extension message protocol. Do not reorder.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// `m = (L + R) / 2`
    #[default]
    Average = 0,
    /// `m = (L + R) * FRAC_1_SQRT_2`
    EqualPower = 1,
    /// `m = L`
    LeftOnly = 2,
    /// `m = R`
    RightOnly = 3,
}

impl Mode {
    /// Convert from the ABI value. Unknown values fall back to `Average`.
    #[inline]
    pub const fn from_u32(v: u32) -> Self {
        match v {
            1 => Mode::EqualPower,
            2 => Mode::LeftOnly,
            3 => Mode::RightOnly,
            _ => Mode::Average,
        }
    }
}

/// Runtime parameters, updated from the popup via the offscreen document.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub mode: Mode,
    /// 0.0 = full left, 0.5 = center, 1.0 = full right.
    pub balance: f32,
    /// Output gain (linear).
    pub gain: f32,
    /// Apply a soft clipper to avoid hard clipping after summing.
    pub soft_clip: bool,
}

impl Params {
    /// Default runtime parameters.
    pub const DEFAULT: Self =
        Self { mode: Mode::Average, balance: 0.5, gain: 1.0, soft_clip: false };
}

impl Default for Params {
    #[inline]
    fn default() -> Self {
        Self::DEFAULT
    }
}
