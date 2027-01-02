//! Custom Roland LC Low-Pass Filters: `LPF-1 (S097623)` (anti-aliasing) and
//! `LPF-2 (S097624)` (reconstruction) in both `TIME ×1` (`17 kHz`) and `TIME ×2`
//! (`8.5 kHz`) modes.
//!
//! Approximation of the two potted sections, jointly tuned to the four
//! Gearspace sweeps and cross-checked against the local E3000 first taps.
//! The fitted poles include losses. These are not measured component values.
//! See docs/CALIBRATION.md for the differing transition bands.
//!
//! `LPF-1` also models subtle miniature ferrite-core flux saturation when driven hard
//! (after the `+12.33 dB` Pre-emphasis stage or during `FEEDBACK > 80` runaway).

use core::f64::consts::PI;

use crate::denormals::safe_clamp_f64;
use crate::dsp::biquad::Biquad;

/// Hardware ablation flag: subtle ferrite-core flux saturation on `LPF-1 (S097623)`.
pub const ENABLE_FERRITE_SATURATION: bool = true;

// Shared frequency scale, not the -3 dB point. Keep the two ranges 2:1.
const LPF_FC_X1_HZ: f64 = 16_429.0;
const LPF_FC_X2_HZ: f64 = LPF_FC_X1_HZ * 0.5;
const VR_APERTURE_PEAK_DB: f64 = 1.194;
const VR_APERTURE_PEAK_Q: f64 = 0.5346;
const VR_PEAK_RATIO: f64 = 0.89669;

const REAL_POLE: f64 = -0.93495;
// (real pole component, imaginary component, transmission zero frequency)
const SECTIONS: [(f64, f64, f64); 3] = [
    (-0.50823, 1.08804, 2.06305),
    (-0.43274, 1.53089, 1.73508),
    (-0.15688, 1.24849, 1.53831),
];

/// One 7th-order lossy Elliptic (Cauer) LC ladder (1 real pole + 3 pole-zero biquads).
#[derive(Clone, Debug)]
struct LcLadder {
    real_pole: Biquad,
    pairs: [Biquad; 3],
}

impl Default for LcLadder {
    fn default() -> Self {
        Self {
            real_pole: Biquad::bypass(),
            pairs: [Biquad::bypass(); 3],
        }
    }
}

impl LcLadder {
    /// Synthesize a 7th-order lossy Elliptic (Cauer) low-pass LC ladder at internal
    /// sample rate `sr` and cutoff `fc_hz` using Matched-Z pole-zero mapping (zero
    /// frequency warping across `88.2 / 96 / 176.4 / 192 kHz`).
    #[must_use]
    fn synthesize(sr: f64, fc_hz: f64) -> Self {
        let wc = 2.0 * PI * fc_hz;

        let sigma_real = REAL_POLE * wc;
        let real_pole = Biquad::from_matched_z_real_pole(sr, sigma_real, 0.0);

        let pairs = SECTIONS.map(|(re, im, zero)| {
            Biquad::from_matched_z_pole_zero_pair(sr, re * wc, im * wc, zero * wc)
        });
        Self { real_pole, pairs }
    }

    #[inline]
    fn reset(&mut self) {
        self.real_pole.reset();
        for pair in &mut self.pairs {
            pair.reset();
        }
    }

    #[inline]
    fn process(&mut self, mut x: f64) -> f64 {
        x = self.real_pole.process(x);
        for pair in &mut self.pairs {
            x = pair.process(x);
        }
        x
    }
}

// Phenomenological leaky play operator. The state follows a bounded
// hysteresis loop with a dead band on reversals. Only strong signals
// reach the knee. The clock-independent leakage erases remanence at rest.
// These are listening-model constants, not measured B-H data.
#[derive(Clone, Debug)]
struct Core {
    memory: f64,
    leak: f64,
}
impl Core {
    fn new(sr: f64) -> Self {
        Self {
            memory: 0.,
            leak: (-1. / (0.003 * sr.max(1000.))).exp(),
        }
    }
    #[inline]
    fn process(&mut self, input: f64, knee: f64, span: f64) -> f64 {
        if !ENABLE_FERRITE_SATURATION {
            return input;
        }
        let x = safe_clamp_f64(input, -16., 16.);
        let field = x.clamp(-1.5, 1.5);
        let remanence = (self.memory * self.leak).clamp(field - 0.24, field + 0.24);
        self.memory = if remanence.abs() < 1e-14 {
            0.
        } else {
            remanence
        };
        // Same-polarity magnetization reduces incremental headroom.
        let onset = knee - 0.11 * self.memory * x.signum();
        let excess = x.abs() - onset;
        if excess <= 0. {
            return x;
        }
        let width = knee + span - onset;
        (onset + width * (excess / width).tanh()).copysign(x)
    }
}

/// LPF-1 with clock-range switching and a stateful ferrite model.
#[derive(Clone, Debug)]
pub struct Lpf1Block {
    x1: LcLadder,
    x2: LcLadder,
    core: Core,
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
            x1: LcLadder::synthesize(sr, LPF_FC_X1_HZ),
            x2: LcLadder::synthesize(sr, LPF_FC_X2_HZ),
            core: Core::new(sr),
        }
    }

    pub fn reset(&mut self, sr: f64) {
        self.x1 = LcLadder::synthesize(sr, LPF_FC_X1_HZ);
        self.x2 = LcLadder::synthesize(sr, LPF_FC_X2_HZ);
        self.core = Core::new(sr);
    }

    pub fn clear_state(&mut self) {
        self.x1.reset();
        self.x2.reset();
        self.core.memory = 0.;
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

        self.core.process(y, 1.05, 1.40)
    }
}

/// Reconstruction filter block `LPF-2 (S097624)` with `VR4`/`VR5` ZOH aperture
/// compensation peaking.
#[derive(Clone, Debug)]
pub struct Lpf2Block {
    x1: LcLadder,
    vr4_peak: Biquad,
    x2: LcLadder,
    vr5_peak: Biquad,
    x2_edge: Biquad,
    core: Core,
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
            x1: LcLadder::default(),
            vr4_peak: Biquad::bypass(),
            x2: LcLadder::default(),
            vr5_peak: Biquad::bypass(),
            x2_edge: Biquad::bypass(),
            core: Core::new(sr),
        };
        s.reset(sr);
        s
    }

    pub fn reset(&mut self, sr: f64) {
        self.x1 = LcLadder::synthesize(sr, LPF_FC_X1_HZ);
        self.core = Core::new(sr);
        self.vr4_peak = Biquad::peaking_eq(
            sr,
            LPF_FC_X1_HZ * VR_PEAK_RATIO,
            VR_APERTURE_PEAK_Q,
            VR_APERTURE_PEAK_DB,
        );

        self.x2 = LcLadder::synthesize(sr, LPF_FC_X2_HZ);
        // Both ×2 captures show a dip around 8.8 kHz, including FILTER off.
        // Model this as a loss in the switched reconstruction path. Its
        // position within the two physical LC modules is undetermined.
        self.x2_edge = Biquad::peaking_eq(sr, 8_810., 10.5, -4.7);
        self.vr5_peak = Biquad::peaking_eq(
            sr,
            LPF_FC_X2_HZ * VR_PEAK_RATIO,
            VR_APERTURE_PEAK_Q,
            VR_APERTURE_PEAK_DB,
        );
    }

    pub fn clear_state(&mut self) {
        self.x1.reset();
        self.vr4_peak.reset();
        self.x2.reset();
        self.vr5_peak.reset();
        self.x2_edge.reset();
        self.core.memory = 0.;
    }

    /// Process one internal sample through `LPF-2`.
    /// `x2_mix`: `0.0` = `TIME ×1` (17 kHz), `1.0` = `TIME ×2` (8.5 kHz).
    #[inline]
    pub fn process(&mut self, x: f64, x2_mix: f64) -> f64 {
        let y = if x2_mix <= 0.0 {
            self.vr4_peak.process(self.x1.process(x))
        } else if x2_mix >= 1.0 {
            self.x2_edge
                .process(self.vr5_peak.process(self.x2.process(x)))
        } else {
            let y1 = self.vr4_peak.process(self.x1.process(x));
            let y2 = self
                .x2_edge
                .process(self.vr5_peak.process(self.x2.process(x)));
            y1 + x2_mix * (y2 - y1)
        };
        self.core.process(y, 0.94, 0.65)
    }
}

#[test]
fn ferrite_remembers_direction_and_relaxes_at_rest() {
    for sr in [88_200., 96_000., 192_000.] {
        let mut rising = Core::new(sr);
        let mut falling = Core::new(sr);
        falling.process(1.5, 1.05, 1.4);
        let a = rising.process(1.15, 1.05, 1.4);
        let b = falling.process(1.15, 1.05, 1.4);
        assert!(a > b + 0.0001);
        for _ in 0..(sr * 0.05) as usize {
            assert_eq!(falling.process(0., 1.05, 1.4), 0.);
        }
        assert_eq!(a, falling.process(1.15, 1.05, 1.4));
        assert_eq!(falling.process(0.2, 1.05, 1.4), 0.2);
    }
}
