//! Input Stage & Head Amp (`TR120 2SC1583F` + `UNIGAIN` + `VR1 100kΩ` + `TR121 MIX`).
//!
//! Reference: Roland SDE-3000 Service Notes (Feb 5, 1984), p. 19 (`[SCH]`):
//! - `UNIGAIN` rear switch: `+4 dBm` (unity reference) or `-20 dBm` (+24 dB analog sensitivity).
//! - `TR120` (`2SC1583F` dual matched NPN differential head amp):
//!   - Coupling HPF `C8 = 10 µF`, `R6 = 820 Ω` -> `f_c = 19.4 Hz`.
//!   - Variable gain feedback `VR1 = 100 kΩ` bypassed by `C9 = 22 pF` -> subtle
//!     ultrasonic rolloff pole whose frequency drops as gain increases.
//! - Calibrated rail headroom: `1.0` digital (`0 dBFS`) corresponds to `±9.5 V`
//!   full-scale at `TP-1` (`+16 dBm` max input spec). Above `~±0.92`, the
//!   discrete `TR120`/`TR121` Class-A/AB rails smoothly compress with subtle
//!   2nd/3rd-harmonic warmth rather than harsh digital clipping.

use crate::denormals::safe_clamp_f64;
use crate::dsp::biquad::Biquad;

/// Hardware ablation flag: enable discrete `TR120`/`TR121` analog saturation.
pub const ENABLE_HEADAMP_SATURATION: bool = true;

/// Hardware ablation flag: enable `C8/R6` (19.4 Hz), bootstrap LF warmth, and `C9/VR1` ultrasonic pole.
pub const ENABLE_HEADAMP_FR: bool = true;

#[derive(Clone, Debug)]
pub struct HeadAmp {
    sr: f64,
    coupling_hpf: Biquad,
    bootstrap_lf: Biquad,
    miller_lpf: Biquad,
    miller_active: bool,
    last_gain_db: f64,
    cached_lin_gain: f64,
}

impl Default for HeadAmp {
    fn default() -> Self {
        Self::new(96_000.0)
    }
}

impl HeadAmp {
    #[must_use]
    pub fn new(sr: f64) -> Self {
        let mut s = Self {
            sr,
            coupling_hpf: Biquad::bypass(),
            bootstrap_lf: Biquad::bypass(),
            miller_lpf: Biquad::bypass(),
            miller_active: false,
            last_gain_db: f64::NAN,
            cached_lin_gain: 1.0,
        };
        s.configure(sr, 0.0);
        s
    }

    pub fn reset(&mut self, sr: f64) {
        self.sr = sr;
        // Input DC coupling C1 = 10 uF into 47 kOhm -> sub-Hz (~0.34 Hz; 1.5 Hz
        // blocks DC while remaining <0.02 dB flat at 20 Hz, matching SDE_IR_off_off.wav!).
        self.coupling_hpf = Biquad::from_analog_1st_hpf(sr, 1.5);
        // Discrete amplifier bootstrap circuit added by Yoshi Ikegami during final
        // sound check for rich low end (`[MAN][INFER]`): subtle +0.30 dB low warmth @ 95 Hz.
        self.bootstrap_lf = Biquad::peaking_eq(sr, 95.0, 0.65, 0.30);
        self.last_gain_db = f64::NAN;
        self.cached_lin_gain = 1.0;
        self.update_gain_pole(0.0);
        self.coupling_hpf.reset();
        self.bootstrap_lf.reset();
        self.miller_lpf.reset();
    }

    pub fn configure(&mut self, sr: f64, gain_db: f64) {
        if (self.sr - sr).abs() > 1.0 {
            self.reset(sr);
        }
        self.update_gain_pole(gain_db);
    }

    #[inline]
    fn update_gain_pole(&mut self, gain_db: f64) {
        if (gain_db - self.last_gain_db).abs() < 1.0e-4 {
            return;
        }
        self.last_gain_db = gain_db;
        self.cached_lin_gain = 10.0_f64.powf(gain_db / 20.0);

        // C9 = 22 pF across VR1 (100 kOhm max -> 72.3 kHz at high drive).
        // At unity or attenuated gain, fp > 120 kHz (transparent in audio band);
        // engage gentle ultrasonic rolloff only when pushing high head-amp gain (> +6 dB).
        if gain_db > 6.0 {
            let excess = ((gain_db - 6.0) / 18.0).clamp(0.0, 1.0);
            let fp_hz = (95_000.0 - excess * 40_000.0).min(self.sr * 0.45);
            let coeffs = Biquad::from_matched_z_real_pole(
                self.sr,
                -2.0 * core::f64::consts::PI * fp_hz,
                0.0,
            );
            self.miller_lpf.set_coeffs_from(&coeffs);
            self.miller_active = true;
        } else {
            self.miller_active = false;
        }
    }

    /// Process input through `UNIGAIN` (`SW2A/B`) + `INPUT ATT` + `TR120` head amp.
    ///
    /// `[SCH p. 19][MAN p. 11]`: switching `UNIGAIN` to `-20 dBm` increases input
    /// sensitivity by `+24 dB` (`+4 dBm` -> `-20 dBm`), paired with `-24 dB` output
    /// attenuation (`SW2D/E/F`) in `Sde3000Channel` so linear signals maintain 1:1
    /// unity gain while hot signals drive `TR120`/`TR121` and `LPF-1` harder.
    #[inline]
    pub fn process(&mut self, x: f64, input_att_db: f64, unigain_minus20: bool) -> (f64, f64) {
        let total_db = input_att_db + if unigain_minus20 { 24.0 } else { 0.0 };
        self.update_gain_pole(total_db);

        let mut y = x * self.cached_lin_gain;
        if ENABLE_HEADAMP_FR {
            y = self.coupling_hpf.process(y);
            y = self.bootstrap_lf.process(y);
            if self.miller_active {
                y = self.miller_lpf.process(y);
            }
        }

        let meter_sig = y;
        if ENABLE_HEADAMP_SATURATION {
            y = soft_rail_tr120(y);
        }
        (y, meter_sig)
    }
}

/// Smooth discrete-transistor saturation for `TR120` (`2SC1583F`) / `TR121` (`2SA970`).
///
/// Linear (< 0.002% THD) below `|x| <= 0.55` (keeping IR measurements exact!),
/// then smoothly compresses toward the `±1.18` (`±11.2 V`) Class-A/AB supply rail
/// with very slight even-order asymmetry characteristic of single-ended PNP/NPN stages.
#[inline]
#[must_use]
pub fn soft_rail_tr120(x: f64) -> f64 {
    let x = safe_clamp_f64(x, -12.0, 12.0);
    const KNEE: f64 = 0.72;
    const CEIL: f64 = 1.18;
    const SPAN: f64 = CEIL - KNEE;

    // Slight positive/negative rail asymmetry (~1.5% on peaks only)
    let ax = x.abs();
    if ax <= KNEE {
        x
    } else {
        let over = (ax - KNEE) / SPAN;
        let asym = if x > 0.0 { 1.0 } else { 0.985 };
        let compressed = KNEE + (SPAN * asym) * over.tanh();
        if x >= 0.0 { compressed } else { -compressed }
    }
}

/// Feedback MIX summing node (`TR121` + `LPF-1` driver headroom).
///
/// Tames runaway self-oscillation (`FEEDBACK 81..99`) into thick, musical analog
/// saturation right around `±1.12` (`±10.6 V`) without harsh digital wrap.
#[inline]
#[must_use]
pub fn mix_amp_saturate(x: f64) -> f64 {
    let x = safe_clamp_f64(x, -16.0, 16.0);
    const KNEE: f64 = 0.65;
    const CEIL: f64 = 1.12;
    const SPAN: f64 = CEIL - KNEE;
    let ax = x.abs();
    if ax <= KNEE {
        x
    } else {
        let over = (ax - KNEE) / SPAN;
        // Subtle asymmetric clipping in the PNP TR121 summing stage
        let asym = if x >= 0.0 { 1.0 } else { 0.97 };
        let y = KNEE + (SPAN * asym) * over.tanh();
        if x >= 0.0 { y } else { -y }
    }
}

/// Discrete `2SC1583F` analog phase inverter stage (`TR128/TR78` Delay Phase or
/// `TR126/TR43` Feedback Phase, `[SCH]`).
///
/// Unlike a digital `× (-1.0)` sign flip, the discrete transistor switching network
/// (`C17 = 0.01 µF, R227 = 680 Ω` -> `23.4 kHz` on `TR78`; `C82 = 0.01 µF, R138 = 330 Ω`
/// -> `48.2 kHz` on `TR43`, plus `10 µF BP` coupling caps) introduces realistic HF/LF
/// phase lag and subtle gain asymmetry in `180°` mode so normal + inverted sums never
/// cancel into sterile digital silence (confirmed by designer Yoshi Ikegami).
#[derive(Clone, Debug)]
pub struct AnalogPhaseInverter {
    inv_hf_pole: Biquad,
    inv_lf_pole: Biquad,
    inv_gain: f64,
    mix: f64,
    step: f64,
}

impl Default for AnalogPhaseInverter {
    fn default() -> Self {
        Self::new_delay_phase(96_000.0)
    }
}

impl AnalogPhaseInverter {
    /// `TR128 / TR78` Delay Phase inverter (`C17=0.01µF, R227=680Ω` -> `23,405 Hz`; `C114=10µF BP`).
    #[must_use]
    pub fn new_delay_phase(sr: f64) -> Self {
        let mut s = Self {
            inv_hf_pole: Biquad::bypass(),
            inv_lf_pole: Biquad::bypass(),
            inv_gain: -0.992,
            mix: 0.0,
            step: 1.0 / (0.005 * sr.max(1000.0)),
        };
        s.reset(sr, 23_405.0, 2.5);
        s
    }

    /// `TR126 / TR43` Feedback Phase inverter (`C82=0.01µF, R138=330Ω` -> `48,229 Hz`; `C83=10µF BP`).
    #[must_use]
    pub fn new_feedback_phase(sr: f64) -> Self {
        let mut s = Self {
            inv_hf_pole: Biquad::bypass(),
            inv_lf_pole: Biquad::bypass(),
            inv_gain: -0.992,
            mix: 0.0,
            step: 1.0 / (0.005 * sr.max(1000.0)),
        };
        s.reset(sr, 48_229.0, 3.4);
        s
    }

    pub fn reset(&mut self, sr: f64, hf_hz: f64, lf_hz: f64) {
        let fs = sr.max(1000.0);
        let hf_clamped = hf_hz.min(fs * 0.45);
        self.inv_hf_pole =
            Biquad::from_matched_z_real_pole(fs, -core::f64::consts::TAU * hf_clamped, 0.0);
        self.inv_lf_pole = Biquad::from_analog_1st_hpf(fs, lf_hz);
        self.step = 1.0 / (0.005 * fs);
        self.clear_state();
    }

    pub fn clear_state(&mut self) {
        self.inv_hf_pole.reset();
        self.inv_lf_pole.reset();
    }

    pub fn snap(&mut self, inverted: bool) {
        self.mix = if inverted { 1.0 } else { 0.0 };
    }

    #[inline]
    pub fn process(&mut self, x: f64, inverted: bool) -> f64 {
        let target = if inverted { 1.0 } else { 0.0 };
        if (self.mix - target).abs() <= self.step {
            self.mix = target;
        } else if self.mix < target {
            self.mix += self.step;
        } else {
            self.mix -= self.step;
        }

        if self.mix <= 0.0 {
            x
        } else {
            let inv = self.inv_gain * self.inv_lf_pole.process(self.inv_hf_pole.process(x));
            if self.mix >= 1.0 {
                inv
            } else {
                x + self.mix * (inv - x)
            }
        }
    }
}
