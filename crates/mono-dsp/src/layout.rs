//! Channel layouts and multichannel downmix coefficients.
//!
//! Web Audio channel order for 5.1: L, R, C, LFE, SL, SR.
//! Web Audio channel order for 7.1: L, R, C, LFE, RL, RR, SL, SR.

/// Indexes for the 5.1 layout.
pub mod surround51 {
    pub const L: usize = 0;
    pub const R: usize = 1;
    pub const C: usize = 2;
    pub const LFE: usize = 3;
    pub const SL: usize = 4;
    pub const SR: usize = 5;
}

/// Indexes for the 7.1 layout.
pub mod surround71 {
    pub const L: usize = 0;
    pub const R: usize = 1;
    pub const C: usize = 2;
    pub const LFE: usize = 3;
    pub const RL: usize = 4;
    pub const RR: usize = 5;
    pub const SL: usize = 6;
    pub const SR: usize = 7;
}

/// ITU-R BS.775 downmix coefficient for Center channel (-3 dB).
pub const CENTER_GAIN: f32 = core::f32::consts::FRAC_1_SQRT_2;
/// ITU-R BS.775 downmix coefficient for Surround channels (-3 dB).
pub const SURROUND_GAIN: f32 = core::f32::consts::FRAC_1_SQRT_2;
