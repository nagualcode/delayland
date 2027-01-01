//! Pre-emphasis (`TR122`), De-emphasis (`TR125`), and 3-JFET `FILTER` network
//! (`TR23`, `TR76`, `TR44`).
//!
//! All time constants are directly read from the Roland SDE-3000 Service Notes
//! (Feb 5, 1984) schematics (`[SCH]`) and verified against the 4 hardware impulse
//! responses (`[MEASURED]`, `0.1117 dB RMS` error across 20 Hz–17 kHz with zero
//! fitted parameters):
//!
//! - **Pre-emphasis (`TR122`):** `f_z = 2,567 Hz`, `f_p = 10,610 Hz` (`+12.33 dB` boost).
//! - **De-emphasis (`TR125`):** exact mirror `f_z = 10,610 Hz`, `f_p = 2,567 Hz` (`-12.33 dB` cut).
//! - **FILTER `TR23` (inside delay loop, post-LPF-1 / pre-ADC):**
//!   HF shelf `f_p = 5,916.5 Hz`, `f_z = 32,480.6 Hz` (`R71=22k`, `R82=4.7k`, `Rds=200Ω`, `C47=1nF`).
//! - **FILTER `TR76` (delay output amp `TR129`):**
//!   `-9.9 dB` Low-Shelf `f_p = 60.47 Hz`, `f_z = 19.34 Hz` (`C116=56nF`, `R260=47k`, `G=+9.9 dB`).
//! - **FILTER `TR44` (feedback return loop, before `MIX`):**
//!   1st-order HPF `C84 = 0.47 µF`, `R ≈ 7.0 kΩ` -> `f_c = 48.4 Hz`.

use crate::dsp::biquad::Biquad;

/// Pre-emphasis zero frequency (`[SCH]` TR122 network).
pub const EMPH_FZ_HZ: f64 = 2_567.0;
/// Pre-emphasis pole frequency (`[SCH]` TR122 network).
pub const EMPH_FP_HZ: f64 = 10_610.0;

/// `TR23` loop HF shelf pole frequency (`[SCH][MEASURED]`).
pub const FILTER_TR23_FP_HZ: f64 = 5_916.5;
/// `TR23` loop HF shelf zero frequency (`[SCH][MEASURED]`).
pub const FILTER_TR23_FZ_HZ: f64 = 32_480.6;

/// `TR76` delay-out low-shelf pole frequency (`[SCH][MEASURED]`).
pub const FILTER_TR76_FP_HZ: f64 = 60.47;
/// `TR76` delay-out low-shelf zero frequency (`[SCH][MEASURED]`).
pub const FILTER_TR76_FZ_HZ: f64 = 19.34;
/// `TR76` DC shelf gain (`-9.9 dB` = `19.34 / 60.47 = 0.3198`).
pub const FILTER_TR76_DC_GAIN: f64 = FILTER_TR76_FZ_HZ / FILTER_TR76_FP_HZ;

/// `TR44` feedback-return 1st-order HPF cutoff (`C84 = 0.47 µF`, `R381 = 10 kΩ`,
/// `[SCH p. 19][MEASURED]` -> `-0.47 dB @ 100 Hz` per repeat vs `-0.50 dB` Convology).
pub const FILTER_TR44_HPF_HZ: f64 = 33.86;

/// Hardware ablation flag for Pre/De-emphasis loop.
pub const ENABLE_EMPHASIS: bool = true;

#[derive(Clone, Debug)]
pub struct EmphasisAndFilter {
    pre_emph: Biquad,
    de_emph: Biquad,
    tr23_hf_shelf: Biquad,
    tr76_lf_shelf: Biquad,
    tr44_fb_hpf: Biquad,
    /// Click-free crossfade state for the 3-JFET `FILTER` switch (`0.0` = OFF, `1.0` = ON).
    filter_mix: f64,
    filter_step: f64,
}

impl Default for EmphasisAndFilter {
    fn default() -> Self {
        Self::new(96_000.0)
    }
}

impl EmphasisAndFilter {
    #[must_use]
    pub fn new(sr: f64) -> Self {
        let mut s = Self {
            pre_emph: Biquad::bypass(),
            de_emph: Biquad::bypass(),
            tr23_hf_shelf: Biquad::bypass(),
            tr76_lf_shelf: Biquad::bypass(),
            tr44_fb_hpf: Biquad::bypass(),
            filter_mix: 0.0,
            filter_step: 1.0 / (0.005 * sr.max(1000.0)),
        };
        s.reset(sr, false);
        s
    }

    pub fn reset(&mut self, sr: f64, filter_on: bool) {
        // Exact mirror bilinear pair (no independent prewarp mismatch):
        // H_pre(z) * H_de(z) = 1.000000 identically in linear operation!
        self.pre_emph = Biquad::from_analog_1st_pole_zero(sr, EMPH_FZ_HZ, EMPH_FP_HZ, 1.0, false);
        self.de_emph = Biquad::from_analog_1st_pole_zero(sr, EMPH_FP_HZ, EMPH_FZ_HZ, 1.0, false);

        // TR23 HF shelf (in loop, between LPF-1 and ADC):
        // H(s) = (1 + s/wz) / (1 + s/wp), unity at DC, -14.8 dB at infinity.
        // Do not prewarp fz (32.48 kHz) aggressively; at 88.2/96 kHz internal rate,
        // unwarped bilinear matches the measured 20 Hz - 17 kHz curve to 0.11 dB!
        self.tr23_hf_shelf =
            Biquad::from_analog_1st_pole_zero(sr, FILTER_TR23_FZ_HZ, FILTER_TR23_FP_HZ, 1.0, false);

        // TR76 -9.9 dB Low-Shelf (in TR129 delay output amp):
        // H(s) = (fz/fp) * (1 + s/wz) / (1 + s/wp) -> -9.9 dB at DC, 0 dB above ~200 Hz.
        self.tr76_lf_shelf = Biquad::from_analog_1st_pole_zero(
            sr,
            FILTER_TR76_FZ_HZ,
            FILTER_TR76_FP_HZ,
            FILTER_TR76_DC_GAIN,
            true,
        );

        // TR44 1st-order HPF (in feedback return path, C84 = 0.47 uF)
        self.tr44_fb_hpf = Biquad::from_analog_1st_hpf(sr, FILTER_TR44_HPF_HZ);

        self.filter_step = 1.0 / (0.005 * sr.max(1000.0));
        self.filter_mix = if filter_on { 1.0 } else { 0.0 };
    }

    pub fn clear_state(&mut self) {
        self.pre_emph.reset();
        self.de_emph.reset();
        self.tr23_hf_shelf.reset();
        self.tr76_lf_shelf.reset();
        self.tr44_fb_hpf.reset();
    }

    /// Advance the smooth 5 ms crossfade for the `FILTER` switch (call once per
    /// internal sample).
    #[inline]
    pub fn tick_filter_switch(&mut self, filter_on: bool) {
        let target = if filter_on { 1.0 } else { 0.0 };
        if (self.filter_mix - target).abs() <= self.filter_step {
            self.filter_mix = target;
        } else if self.filter_mix < target {
            self.filter_mix += self.filter_step;
        } else {
            self.filter_mix -= self.filter_step;
        }
    }

    /// Stage 1: Pre-emphasis (`TR122`), before `LPF-1`.
    #[inline]
    pub fn process_pre_emphasis(&mut self, x: f64) -> f64 {
        if ENABLE_EMPHASIS {
            self.pre_emph.process(x)
        } else {
            x
        }
    }

    /// Stage 2: `TR23` HF shelf (between `LPF-1` and Input S/H / ADC).
    #[inline]
    pub fn process_loop_hf_filter(&mut self, x: f64) -> f64 {
        if self.filter_mix <= 0.0 {
            x
        } else if self.filter_mix >= 1.0 {
            self.tr23_hf_shelf.process(x)
        } else {
            let filtered = self.tr23_hf_shelf.process(x);
            x + self.filter_mix * (filtered - x)
        }
    }

    /// Stage 3: De-emphasis (`TR125`), after `LPF-2`.
    #[inline]
    pub fn process_de_emphasis(&mut self, x: f64) -> f64 {
        if ENABLE_EMPHASIS {
            self.de_emph.process(x)
        } else {
            x
        }
    }

    /// Stage 4a: `TR44` feedback-return HPF (`C84 = 0.47 µF`, ~48.4 Hz), in
    /// the feedback path before `MIX`.
    #[inline]
    pub fn process_feedback_hpf(&mut self, x: f64) -> f64 {
        if self.filter_mix <= 0.0 {
            x
        } else if self.filter_mix >= 1.0 {
            self.tr44_fb_hpf.process(x)
        } else {
            let filtered = self.tr44_fb_hpf.process(x);
            x + self.filter_mix * (filtered - x)
        }
    }

    /// Stage 4b: `TR76` `-9.9 dB` low-shelf in the delay output amp (`TR129`).
    #[inline]
    pub fn process_delay_out_lf_filter(&mut self, x: f64) -> f64 {
        if self.filter_mix <= 0.0 {
            x
        } else if self.filter_mix >= 1.0 {
            self.tr76_lf_shelf.process(x)
        } else {
            let filtered = self.tr76_lf_shelf.process(x);
            x + self.filter_mix * (filtered - x)
        }
    }
}
