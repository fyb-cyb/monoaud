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

/// Which physical output channel(s) receive the mono signal.
///
/// The `u32` values are part of the worklet C ABI (`mono_set_output_route`)
/// and the extension message protocol. Do not reorder.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputRoute {
    /// Send the mono signal to both left and right channels.
    #[default]
    Both = 0,
    /// Send the mono signal only to the left channel (right is muted).
    LeftOnly = 1,
    /// Send the mono signal only to the right channel (left is muted).
    RightOnly = 2,
}

impl OutputRoute {
    /// Convert from the ABI value. Unknown values fall back to `Both`.
    #[inline]
    pub const fn from_u32(v: u32) -> Self {
        match v {
            1 => OutputRoute::LeftOnly,
            2 => OutputRoute::RightOnly,
            _ => OutputRoute::Both,
        }
    }

    /// Output channel gains `(left_gain, right_gain)`.
    #[inline]
    pub const fn channel_gains(self) -> (f32, f32) {
        match self {
            OutputRoute::Both => (1.0, 1.0),
            OutputRoute::LeftOnly => (1.0, 0.0),
            OutputRoute::RightOnly => (0.0, 1.0),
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
    /// Which output channel(s) carry the mono signal.
    pub output_route: OutputRoute,
    /// Invert polarity of the right input channel before downmixing.
    pub phase_invert_right: bool,
}

impl Params {
    /// Default runtime parameters.
    pub const DEFAULT: Self = Self {
        mode: Mode::Average,
        balance: 0.5,
        gain: 1.0,
        soft_clip: false,
        output_route: OutputRoute::Both,
        phase_invert_right: false,
    };
}

impl Default for Params {
    #[inline]
    fn default() -> Self {
        Self::DEFAULT
    }
}
