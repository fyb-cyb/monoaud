//! Channel layouts and multichannel downmix coefficients.
//!
//! Web Audio channel order for 5.1: L, R, C, LFE, SL, SR.

/// Indexes for the 5.1 layout.
pub mod surround51 {
    pub const L: usize = 0;
    pub const R: usize = 1;
    pub const C: usize = 2;
    pub const LFE: usize = 3;
    pub const SL: usize = 4;
    pub const SR: usize = 5;
}

// TODO(v0.1): ITU-R BS.775 downmix coefficients (C and surrounds at -3 dB, LFE dropped).
// pub const CENTER_GAIN: f32 = core::f32::consts::FRAC_1_SQRT_2;
// pub const SURROUND_GAIN: f32 = core::f32::consts::FRAC_1_SQRT_2;
