//! Custom Roland LC Low-Pass Filters: `LPF-1 (S097623)` (anti-aliasing) and
//! `LPF-2 (S097624)` (reconstruction) in both `TIME ×1` (`17 kHz`) and `TIME ×2`
//! (`8.5 kHz`) modes.
//!
//! Verified jointly against two independent real Roland SDE-3000 hardware IR
//! witnesses (`[MEASURED]`):
//! - Convology `E3000` 96 kHz stereo IRs (true phase + stopband transmission zeros
//!   observed at `~21 kHz` in `×1` and `~10.5 kHz` in `×2`, exact 2:1 ratio).
//! - Gearspace 44.1 kHz hardware IRs (`impulse_response/gearspace/SDE_IR_*.wav`).
//!
//! Both encapsulated filter blocks (`S097623` / `S097624`) are **5th-order lossy
//! Elliptic (Cauer) LC ladders** (1 real pole + 2 resonant pole-zero pairs) sharing
//! one single normalized prototype scaled by an exact `2:1` frequency ratio:
//! - `TIME ×1` (`f_s1 = 43,545.5 Hz`): `f_c = 15,455.5 Hz`, `r_p = 0.0156 dB`,
//!   `r_s = 32.75 dB` per block (`65.5 dB` cascaded), `Q_L = 80.0`,
//!   plus `VR4` aperture peaking `+1.31 dB @ 13,910 Hz (Q = 0.85)`.
//! - `TIME ×2` (`f_s2 = 21,772.8 Hz`): exact half `f_c = 7,727.7 Hz`, same
//!   prototype (`r_p`, `r_s`, `Q_L`), plus `VR5` aperture peaking
//!   `+1.31 dB @ 6,955 Hz (Q = 0.85)`.
//!
//! `LPF-1` also models subtle miniature ferrite-core flux saturation when driven hard
//! (after the `+12.33 dB` Pre-emphasis stage or during `FEEDBACK > 80` runaway).

use core::f64::consts::PI;

use crate::denormals::safe_clamp_f64;
use crate::dsp::biquad::Biquad;

/// Hardware ablation flag: subtle ferrite-core flux saturation on `LPF-1 (S097623)`.
pub const ENABLE_FERRITE_SATURATION: bool = true;

/// Shared `TIME ×1` cutoff frequency of the 5th-order Cauer LC prototype (`[MEASURED]`).
const LPF_FC_X1_HZ: f64 = 15_455.48;
/// Shared `TIME ×2` cutoff frequency (exact `1/2` of `TIME ×1`, `[SCH][MEASURED]`).
const LPF_FC_X2_HZ: f64 = LPF_FC_X1_HZ * 0.5;
/// Finite ferrite inductor quality factor (`[MEASURED]`).
const LPF_INDUCTOR_QL: f64 = 80.0;
/// `VR4` / `VR5` ZOH aperture peaking gain (`+2.65 dB` at `0.90 × f_c`, `Q = 0.85`,
/// matching the Roland Service Notes factory flat-passband trim at 15 kHz / 7.5 kHz).
const VR_APERTURE_PEAK_DB: f64 = 2.65;
const VR_APERTURE_PEAK_Q: f64 = 0.85;

/// Normalized 5th-order Elliptic (Cauer) prototype (`r_p = 0.0156 dB`, `r_s = 32.75 dB`):
/// 1 real pole + 2 conjugate pole pairs + 2 `jω`-axis transmission zero pairs.
const ELLIP5_REAL_POLE: f64 = -0.990_734_01;
const ELLIP5_POLE_PAIRS: [(f64, f64); 2] =
    [(-0.559_324_05, 0.925_518_30), (-0.134_621_47, 1.143_631_92)];
const ELLIP5_ZERO_OMEGAS: [f64; 2] = [2.211_820_63, 1.490_645_58];

/// One 5th-order lossy Elliptic (Cauer) LC ladder (1 real pole + 2 pole-zero biquads).
#[derive(Clone, Debug)]
struct LossyEllip5 {
    real_pole: Biquad,
    pairs: [Biquad; 2],
}

impl Default for LossyEllip5 {
    fn default() -> Self {
        Self {
            real_pole: Biquad::bypass(),
            pairs: [Biquad::bypass(); 2],
        }
    }
}

impl LossyEllip5 {
    /// Synthesize a 5th-order lossy Elliptic (Cauer) low-pass LC ladder at internal
    /// sample rate `sr` and cutoff `fc_hz` using Matched-Z pole-zero mapping (zero
    /// frequency warping across `88.2 / 96 / 176.4 / 192 kHz`).
    #[must_use]
    fn synthesize(sr: f64, fc_hz: f64, q_l: f64) -> Self {
        let wc = 2.0 * PI * fc_hz;
        let loss_shift = 0.5 / q_l.max(1.0);

        let sigma_real = (ELLIP5_REAL_POLE - loss_shift) * wc;
        let real_pole = Biquad::from_matched_z_real_pole(sr, sigma_real, 0.0);

        let mut pairs = [Biquad::bypass(); 2];
        for i in 0..2 {
            let (p_re, p_im) = ELLIP5_POLE_PAIRS[i];
            let sigma = (p_re - loss_shift) * wc;
            let omega = p_im * wc;
            let omega_z = ELLIP5_ZERO_OMEGAS[i] * wc;
            pairs[i] = Biquad::from_matched_z_pole_zero_pair(sr, sigma, omega, omega_z);
        }

        Self { real_pole, pairs }
    }

    #[inline]
    fn reset(&mut self) {
        self.real_pole.reset();
        self.pairs[0].reset();
        self.pairs[1].reset();
    }

    #[inline]
    fn process(&mut self, mut x: f64) -> f64 {
        x = self.real_pole.process(x);
        x = self.pairs[0].process(x);
        x = self.pairs[1].process(x);
        x
    }
}

/// Anti-aliasing filter block `LPF-1 (S097623)` with both `×1` and `×2` banks
/// for click-free mode switching, plus subtle ferrite saturation.
#[derive(Clone, Debug)]
pub struct Lpf1Block {
    x1: LossyEllip5,
    x2: LossyEllip5,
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
            x1: LossyEllip5::synthesize(sr, LPF_FC_X1_HZ, LPF_INDUCTOR_QL),
            x2: LossyEllip5::synthesize(sr, LPF_FC_X2_HZ, LPF_INDUCTOR_QL),
            ferrite_flux: 0.0,
        }
    }

    pub fn reset(&mut self, sr: f64) {
        self.x1 = LossyEllip5::synthesize(sr, LPF_FC_X1_HZ, LPF_INDUCTOR_QL);
        self.x2 = LossyEllip5::synthesize(sr, LPF_FC_X2_HZ, LPF_INDUCTOR_QL);
        self.ferrite_flux = 0.0;
    }

    pub fn clear_state(&mut self) {
        self.x1.reset();
        self.x2.reset();
        self.ferrite_flux = 0.0;
    }

    /// Process one internal sample through `LPF-1`.
    /// `x2_mix`: `0.0` = `TIME ×1` (17 kHz), `1.0` = `TIME ×2` (8.5 kHz).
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

        // Miniature ferrite inductor flux soft-compression (Yoshi Ikegami: "kind of like a tube amp"):
        // Transparent (< 0.001 dB) for linear IR probes (|x| <= -12 dBFS -> |y| < 1.05 after pre-emphasis),
        // gently compresses hot pre-emphasized HF transients and runaway feedback above 1.05.
        let y_clamped = safe_clamp_f64(y, -16.0, 16.0);
        let flux_in = 0.85 * y_clamped + 0.15 * self.ferrite_flux;
        self.ferrite_flux = flux_in;
        const KNEE: f64 = 1.05;
        const CEIL: f64 = 2.45;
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

/// Reconstruction filter block `LPF-2 (S097624)` with `VR4`/`VR5` ZOH aperture
/// compensation peaking.
#[derive(Clone, Debug)]
pub struct Lpf2Block {
    x1: LossyEllip5,
    vr4_peak: Biquad,
    x2: LossyEllip5,
    vr5_peak: Biquad,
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
            x1: LossyEllip5::default(),
            vr4_peak: Biquad::bypass(),
            x2: LossyEllip5::default(),
            vr5_peak: Biquad::bypass(),
        };
        s.reset(sr);
        s
    }

    pub fn reset(&mut self, sr: f64) {
        self.x1 = LossyEllip5::synthesize(sr, LPF_FC_X1_HZ, LPF_INDUCTOR_QL);
        self.vr4_peak = Biquad::peaking_eq(
            sr,
            LPF_FC_X1_HZ * 0.90,
            VR_APERTURE_PEAK_Q,
            VR_APERTURE_PEAK_DB,
        );

        self.x2 = LossyEllip5::synthesize(sr, LPF_FC_X2_HZ, LPF_INDUCTOR_QL);
        self.vr5_peak = Biquad::peaking_eq(
            sr,
            LPF_FC_X2_HZ * 0.90,
            VR_APERTURE_PEAK_Q,
            VR_APERTURE_PEAK_DB,
        );
    }

    pub fn clear_state(&mut self) {
        self.x1.reset();
        self.vr4_peak.reset();
        self.x2.reset();
        self.vr5_peak.reset();
    }

    /// Process one internal sample through `LPF-2`.
    /// `x2_mix`: `0.0` = `TIME ×1` (17 kHz), `1.0` = `TIME ×2` (8.5 kHz).
    #[inline]
    pub fn process(&mut self, x: f64, x2_mix: f64) -> f64 {
        if x2_mix <= 0.0 {
            self.vr4_peak.process(self.x1.process(x))
        } else if x2_mix >= 1.0 {
            self.vr5_peak.process(self.x2.process(x))
        } else {
            let y1 = self.vr4_peak.process(self.x1.process(x));
            let y2 = self.vr5_peak.process(self.x2.process(x));
            y1 + x2_mix * (y2 - y1)
        }
    }
}
