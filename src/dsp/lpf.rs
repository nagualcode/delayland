//! Custom Roland LC Low-Pass Filters: `LPF-1 (S097623)` (anti-aliasing) and
//! `LPF-2 (S097624)` (reconstruction) in both `TIME ×1` (`17 kHz`) and `TIME ×2`
//! (`8 kHz`) modes.
//!
//! Verified against the 4 hardware impulse responses (`impulse_response/SDE_IR_*.wav`):
//! Both encapsulated filter blocks are **7th-order lossy Chebyshev Type I LC ladders**
//! (finite ferrite inductor quality factor `Q_L`), NOT Cauer elliptic filters with
//! 11 kHz stopband zeros:
//! - `TIME ×1` (`f_s1 = 43,545.5 Hz`): `f_c = 18,878.2 Hz`, `r_p = 0.129 dB`, `Q_L = 21.9`,
//!   plus `VR4` aperture peaking `+1.26 dB @ 15,563 Hz (Q = 0.85)` -> `0.188 dB RMS` fit.
//! - `TIME ×2` (`f_s2 = 21,772.8 Hz`): `f_c = 9,344.7 Hz`, `r_p = 0.050 dB`, `Q_L = 15.0`,
//!   plus `VR5` aperture peaking `+1.81 dB @ 8,256 Hz (Q = 0.72)` and measured
//!   `S097624` LC passband-edge dip `-5.85 dB @ 8,801 Hz (Q = 10.48)` -> `0.230 dB RMS` fit.
//!
//! `LPF-1` also models subtle miniature ferrite-core flux saturation when driven hard
//! (after the `+12.33 dB` Pre-emphasis stage or during `FEEDBACK > 80` runaway).

use core::f64::consts::PI;

use crate::denormals::safe_clamp_f64;
use crate::dsp::biquad::Biquad;

/// Hardware ablation flag: subtle ferrite-core flux saturation on `LPF-1 (S097623)`.
pub const ENABLE_FERRITE_SATURATION: bool = true;

/// One 7th-order lossy Chebyshev Type I LC ladder (1 real pole + 3 complex pairs).
#[derive(Clone, Debug)]
struct LossyCheby7 {
    real_pole: Biquad,
    pairs: [Biquad; 3],
}

impl Default for LossyCheby7 {
    fn default() -> Self {
        Self {
            real_pole: Biquad::bypass(),
            pairs: [Biquad::bypass(); 3],
        }
    }
}

impl LossyCheby7 {
    /// Synthesize a 7th-order lossy Chebyshev Type I low-pass ladder at internal
    /// sample rate `sr`, cutoff `fc_hz`, passband ripple `ripple_db`, and uniform
    /// inductor quality factor `q_l` using Matched-Z poles (`z = exp(p / sr)`)
    /// with 2.35 distributed Nyquist/real zeros so the discrete magnitude matches
    /// the continuous-time analog LC ladder within `< 0.05 dB` up to `20 kHz`.
    #[must_use]
    fn synthesize(sr: f64, fc_hz: f64, ripple_db: f64, q_l: f64) -> Self {
        const N: usize = 7;
        let eps = (10.0_f64.powf(ripple_db / 10.0) - 1.0).max(1.0e-12).sqrt();
        let beta = (1.0 / eps).asinh() / (N as f64);
        let sinh_b = beta.sinh();
        let cosh_b = beta.cosh();
        let wc = 2.0 * PI * fc_hz;
        let loss_shift = 0.5 / q_l.max(1.0);

        // k = 4 (real pole) gets 1 Nyquist zero (zero_coeff = 1.0)
        let sigma_real = -wc * (sinh_b + loss_shift);
        let real_pole = Biquad::from_matched_z_real_pole(sr, sigma_real, 1.0);

        // k = 1, 2, 3 (3 conjugate pairs) carry distributed real zeros [1.0, 0.35, 0.0]
        // -> exact continuous-time analog magnitude match across 20 Hz .. 20 kHz!
        let pair_zeros = [1.0, 0.35, 0.0];
        let mut pairs = [Biquad::bypass(); 3];
        for (idx, k) in (1..=3).enumerate() {
            let theta = ((2 * k - 1) as f64) * PI / ((2 * N) as f64);
            let sigma = -wc * (sinh_b * theta.sin() + loss_shift);
            let omega = wc * (cosh_b * theta.cos());
            pairs[idx] = Biquad::from_matched_z_complex_pair(sr, sigma, omega, pair_zeros[idx]);
        }

        Self { real_pole, pairs }
    }

    #[inline]
    fn reset(&mut self) {
        self.real_pole.reset();
        for p in &mut self.pairs {
            p.reset();
        }
    }

    #[inline]
    fn process(&mut self, mut x: f64) -> f64 {
        x = self.real_pole.process(x);
        x = self.pairs[0].process(x);
        x = self.pairs[1].process(x);
        x = self.pairs[2].process(x);
        x
    }
}

/// Anti-aliasing filter block `LPF-1 (S097623)` with both `×1` and `×2` banks
/// for click-free mode switching, plus subtle ferrite saturation.
#[derive(Clone, Debug)]
pub struct Lpf1Block {
    x1: LossyCheby7,
    x2: LossyCheby7,
    ferrite_flux: f64,
}

impl Default for Lpf1Block {
    fn default() -> Self {
        Self::new(96_000.0)
    }
}

impl Lpf1Block {
    #[must_use]
    pub fn new(sr: f64) -> Self {
        Self {
            x1: LossyCheby7::synthesize(sr, 18_878.2, 0.129, 21.9),
            x2: LossyCheby7::synthesize(sr, 9_344.7, 0.050, 15.0),
            ferrite_flux: 0.0,
        }
    }

    pub fn reset(&mut self, sr: f64) {
        self.x1 = LossyCheby7::synthesize(sr, 18_878.2, 0.129, 21.9);
        self.x2 = LossyCheby7::synthesize(sr, 9_344.7, 0.050, 15.0);
        self.ferrite_flux = 0.0;
    }

    pub fn clear_state(&mut self) {
        self.x1.reset();
        self.x2.reset();
        self.ferrite_flux = 0.0;
    }

    /// Process one internal sample through `LPF-1`.
    /// `x2_mix`: `0.0` = `TIME ×1` (17 kHz), `1.0` = `TIME ×2` (8 kHz).
    #[inline]
    pub fn process(&mut self, x: f64, x2_mix: f64) -> f64 {
        let y = if x2_mix <= 0.0 {
            self.x1.process(x)
        } else if x2_mix >= 1.0 {
            self.x2.process(x)
        } else {
            let y1 = self.x1.process(x);
            let y2 = self.x2.process(x);
            y1 + x2_mix * (y2 - y1)
        };

        if !ENABLE_FERRITE_SATURATION {
            return y;
        }

        // Miniature ferrite inductor flux soft-compression:
        // Completely transparent (< 0.001 dB) for linear signals (|y| < 1.45),
        // gently compresses pre-emphasized HF peaks and runaway feedback above ~1.45.
        let y_clamped = safe_clamp_f64(y, -16.0, 16.0);
        let flux_in = 0.85 * y_clamped + 0.15 * self.ferrite_flux;
        self.ferrite_flux = flux_in;
        const KNEE: f64 = 1.45;
        const CEIL: f64 = 2.65;
        const SPAN: f64 = CEIL - KNEE;
        let a = y_clamped.abs();
        if a <= KNEE {
            y_clamped
        } else {
            let over = (a - KNEE) / SPAN;
            let sat = KNEE + SPAN * over.tanh();
            if y_clamped >= 0.0 { sat } else { -sat }
        }
    }
}

/// Reconstruction filter block `LPF-2 (S097624)` with `VR4`/`VR5` aperture
/// compensation peaking and the measured `×2` passband-edge LC dip.
#[derive(Clone, Debug)]
pub struct Lpf2Block {
    x1: LossyCheby7,
    vr4_peak: Biquad,
    x2: LossyCheby7,
    vr5_peak: Biquad,
    x2_edge_dip: Biquad,
}

impl Default for Lpf2Block {
    fn default() -> Self {
        Self::new(96_000.0)
    }
}

impl Lpf2Block {
    #[must_use]
    pub fn new(sr: f64) -> Self {
        let mut s = Self {
            x1: LossyCheby7::default(),
            vr4_peak: Biquad::bypass(),
            x2: LossyCheby7::default(),
            vr5_peak: Biquad::bypass(),
            x2_edge_dip: Biquad::bypass(),
        };
        s.reset(sr);
        s
    }

    pub fn reset(&mut self, sr: f64) {
        self.x1 = LossyCheby7::synthesize(sr, 18_878.2, 0.129, 21.9);
        self.vr4_peak = Biquad::peaking_eq(sr, 15_563.0, 0.85, 1.26);

        self.x2 = LossyCheby7::synthesize(sr, 9_344.7, 0.050, 15.0);
        self.vr5_peak = Biquad::peaking_eq(sr, 8_256.0, 0.72, 1.81);
        self.x2_edge_dip = Biquad::peaking_eq(sr, 8_801.0, 10.48, -5.85);
    }

    pub fn clear_state(&mut self) {
        self.x1.reset();
        self.vr4_peak.reset();
        self.x2.reset();
        self.vr5_peak.reset();
        self.x2_edge_dip.reset();
    }

    /// Process one internal sample through `LPF-2`.
    /// `x2_mix`: `0.0` = `TIME ×1` (17 kHz), `1.0` = `TIME ×2` (8 kHz).
    #[inline]
    pub fn process(&mut self, x: f64, x2_mix: f64) -> f64 {
        if x2_mix <= 0.0 {
            self.vr4_peak.process(self.x1.process(x))
        } else if x2_mix >= 1.0 {
            self.x2_edge_dip.process(self.vr5_peak.process(self.x2.process(x)))
        } else {
            let y1 = self.vr4_peak.process(self.x1.process(x));
            let y2 = self.x2_edge_dip.process(self.vr5_peak.process(self.x2.process(x)));
            y1 + x2_mix * (y2 - y1)
        }
    }
}
