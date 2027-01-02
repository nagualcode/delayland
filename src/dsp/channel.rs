//! One complete **Roland SDE-3000** hardware unit (`Sde3000Channel`).
//!
//! Full ADA Feedback Loop (`[SCH]` Service Notes pp. 19–26):
//! ```text
//! INPUT -> UNIGAIN -> HeadAmp (TR120) --+-> DIRECT --------------------+
//!                                       |                              |
//!                                       +-> MIX (TR121) <- FB Return   |
//!                                             |                        |
//!                                        Pre-emphasis (TR122)          |
//!                                             |                        |
//!                                        LPF-1 (S097623 + ferrite)     |
//!                                             |                        |
//!                                        FILTER TR23 HF shelf          |
//!                                             |                        |
//!                                        Input S/H -> 12+2-bit ADC     |
//!                                             |                        |
//!                                        65,536-sample DRAM (VCO clk)  |
//!                                        (HOLD inhibits DRAM writes)   |
//!                                             |                        |
//!                                        12+2-bit DAC -> Output ZOH    |
//!                                             |                        |
//!                                        LPF-2 (S097624 + VR4/VR5)     |
//!                                             |                        |
//!                                        De-emphasis (TR125)           |
//!                                        /                 \           |
//!                                   [Feedback]         [Delay Out]     |
//!                                   FB Phase (0/180)   OUT RM-1 (60=1) |
//!                                   FB RM-2 (80=1)     Dly Phase       |
//!                                   FILTER TR44 HPF    FILTER TR76 LF  |
//!                                        |                  \          v
//!                                    (to MIX)              MIX OUT (TR127)
//! ```

use crate::denormals::{safe_clamp_f64, sanitize_f64};
use crate::dsp::compander::{Compander, DramWord, ENABLE_COMPANDING_PCM};
use crate::dsp::emphasis::EmphasisAndFilter;
use crate::dsp::headamp::{AnalogPhaseInverter, HeadAmp, mix_amp_saturate};
use crate::dsp::lpf::{Lpf1Block, Lpf2Block};
use crate::dsp::oversample::{Downsampler2x, Upsampler2x};
use crate::dsp::vco_lfo::{NOMINAL_FS_X1, NOMINAL_FS_X2, VcoLfo};

/// Exact Roland SDE-3000 DRAM depth: `65,536` (`64 K`) samples (`2^16`).
pub const DRAM_SIZE: usize = 65_536;
const DRAM_MASK: usize = DRAM_SIZE - 1;

/// Per-sample control snapshot passed into `Sde3000Channel::process_sample`.
#[derive(Clone, Copy, Debug)]
pub struct ChannelParams {
    /// Base delay time in milliseconds (for `TIME ×1`: `0.0..1500.0 ms`;
    /// automatically doubled when `time_x2` is true -> up to `3000 ms`, and
    /// expanded up to `1.5×` by `time_expand` -> up to `4500 ms`).
    pub delay_time_ms: f64,
    /// `FEEDBACK` (`0..99`, `80` = exact unity `1.0`, `81..99` = runaway).
    pub feedback: f64,
    /// `DELAY OUT` (`0..99`, `60` = exact 1:1 unity, `61..99` = up to `+6 dB`).
    pub delay_out: f64,
    /// `MOD RATE` (`0..99`, `0.05..10.0 Hz`).
    pub mod_rate: f64,
    /// `MOD DEPTH` (`0..99`, unipolar `0..−6 V` -> `100%..66.7%`).
    pub mod_depth: f64,
    /// `INPUT ATT` (`-22.0..+6.0 dB`).
    pub input_att_db: f64,
    /// Rear `UNIGAIN` (`false` = `+4 dBm`, `true` = `-20 dBm`).
    pub unigain_minus20: bool,
    /// Front `FILTER` toggle (3-JFET split network).
    pub filter_on: bool,
    /// Front `TIME ×2` toggle (halves VCO clock & switches to 9.5 kHz LC filters).
    pub time_x2: bool,
    /// Front `DELAY PHASE` toggle (`TR78` 180°).
    pub delay_phase_inv: bool,
    /// Front `MOD` toggle.
    pub mod_on: bool,
    /// Invert LFO triangle phase (`INV OUT -> CV IN` for Channel B in Dual Stereo).
    pub invert_cv: bool,
    /// Front `FEEDBACK PHASE` toggle (`TR43` 180°).
    pub feedback_phase_inv: bool,
    /// Front `HOLD` toggle (inhibits DRAM writes while VCO keeps clocking).
    pub hold: bool,
    /// Rear `TIME ×1.0–×1.5` (`VR8`) clock slowdown ratio (`1.0..1.5`).
    pub time_expand: f64,
    /// `true` = `Delay Only` (`DELAY OUT` jack), `false` = `Mixed` (`MIX OUT` jack).
    pub delay_only: bool,
}

impl ChannelParams {
    /// Nominal panel time, independent of the instantaneous LFO excursion.
    pub fn panel_ms(&self) -> f64 {
        self.delay_time_ms * if self.time_x2 { 2.0 } else { 1.0 } * self.time_expand
    }

    pub fn hold_available(&self) -> bool {
        self.panel_ms() >= 20.0 - 1e-5
    }
}

/// Convert front-panel `FEEDBACK` (`0..99`) to loop gain (`80` = exact `1.000`).
#[inline]
#[must_use]
pub fn feedback_panel_to_gain(fb: f64) -> f64 {
    let f = fb.clamp(0.0, 99.0);
    if f <= 0.001 {
        0.0
    } else if f <= 80.0 {
        // Musical taper hitting exact 1.000 at 80 (`[MAN]` calibration)
        (f / 80.0).powf(1.25)
    } else {
        // 81..99: genuine analog runaway up to 1.38x (tamed by TR121 + LPF-1 ferrite)
        1.0 + 0.38 * ((f - 80.0) / 19.0)
    }
}

/// Convert front-panel `DELAY OUT` (`0..99`) to linear gain (`60` = exact `1.000`).
#[inline]
#[must_use]
pub fn delay_out_panel_to_gain(out: f64) -> f64 {
    let o = out.clamp(0.0, 99.0);
    if o <= 0.001 {
        0.0
    } else if o <= 60.0 {
        // Musical taper hitting exact 1:1 unity at 60 (`[MAN]` spec)
        (o / 60.0).powf(1.5)
    } else {
        // 61..99: +6 dB boost above 1:1 unity
        10.0_f64.powf(6.0 * ((o - 60.0) / 39.0) / 20.0)
    }
}

#[derive(Clone, Debug)]
pub struct Sde3000Channel {
    host_sr: f64,
    internal_sr: f64,
    oversample_2x: bool,

    upsampler: Upsampler2x,
    downsampler: Downsampler2x,
    /// Delay-matched direct path so `MIX OUT` sums `DIRECT + DELAY` phase-accurately
    /// even when 2× oversampling is active (matches the 20-sample round-trip FIR delay).
    direct_align_buf: [f64; 32],
    direct_align_pos: usize,

    headamp: HeadAmp,
    emph_filter: EmphasisAndFilter,
    lpf1: Lpf1Block,
    lpf2: Lpf2Block,
    compander: Compander,
    pub vco_lfo: VcoLfo,

    /// 65,536-sample DRAM storing 12+2-bit companded words (preallocated once in `reset`).
    dram: Vec<DramWord>,
    /// Floating-point mirror DRAM used only when `ENABLE_COMPANDING_PCM == false`.
    dram_float: Vec<f64>,
    write_ptr: usize,

    /// Variable-Sample-Rate (VSR) clock accumulator in `[0.0, 1.0)`.
    vco_phase: f64,
    /// 4-point history of internal ADC input for Catmull-Rom cubic S/H strobe
    /// interpolation (eliminates sample-rate-dependent linear-interp HF droop).
    adc_hist: [f64; 3],
    /// Output Sample-and-Hold (Zero-Order Hold) latch values.
    dac_target: f64,
    zoh_curr: f64,
    zoh_prev: f64,

    /// Feedback return state (1 internal tick delay around the analog loop).
    fb_state: f64,
    return_coupling: crate::dsp::biquad::Biquad,
    overload: f64,
    recovery: f64,

    /// Click-free `UNIGAIN` output attenuator (`SW2D/E/F`: `1.0` in `+4 dBm`, `-24 dB` in `-20 dBm`).
    unigain_out_gain: f64,
    unigain_out_alpha: f64,

    /// Click-free crossfade for `TIME ×2` LPF switching (`0.0` = ×1, `1.0` = ×2).
    x2_mix: f64,
    x2_step: f64,

    /// Discrete analog phase inverters (`TR128/TR78` Delay Phase, `TR126/TR43` Feedback Phase).
    dly_phase: AnalogPhaseInverter,
    fb_phase: AnalogPhaseInverter,

    /// Click-free smoothed `FEEDBACK` and `DELAY OUT` gains (cached to avoid per-sample `powf`).
    fb_gain_smooth: f64,
    out_gain_smooth: f64,
    cached_fb_panel: f64,
    cached_fb_gain: f64,
    cached_out_panel: f64,
    cached_out_gain: f64,
    gain_alpha: f64,

    /// Click-free digital address jump crossfade (front-panel `TIME` changes).
    active_delay_samples: usize,
    old_delay_samples: usize,
    tap_xfade: f64,
    tap_xfade_step: f64,

    /// Frozen loop pointer & length when `HOLD` is engaged.
    hold_active: bool,
    clock_phase: f64,
    pub clock_lit: bool,
    meter_release: f64,

    /// Idle sleep detector (`performance.md` #10).
    silent_frames: usize,
    is_sleeping: bool,
    tail_energy: f64,

    /// Telemetry for UI meters/LEDs (updated lock-free).
    pub last_input_peak: f64,
    pub last_lfo_led: f64,
    pub last_comp_range: u8,
}

impl Default for Sde3000Channel {
    fn default() -> Self {
        Self::new(48_000.0, 0.0)
    }
}

impl Sde3000Channel {
    #[must_use]
    pub fn new(host_sr: f64, drift_seed: f64) -> Self {
        let mut ch = Self {
            host_sr: 48_000.0,
            internal_sr: 96_000.0,
            oversample_2x: true,
            upsampler: Upsampler2x::new(),
            downsampler: Downsampler2x::new(),
            direct_align_buf: [0.0; 32],
            direct_align_pos: 0,
            headamp: HeadAmp::default(),
            emph_filter: EmphasisAndFilter::default(),
            lpf1: Lpf1Block::default(),
            lpf2: Lpf2Block::default(),
            compander: Compander::default(),
            vco_lfo: VcoLfo::default(),
            dram: vec![DramWord::default(); DRAM_SIZE],
            dram_float: if ENABLE_COMPANDING_PCM {
                Vec::new()
            } else {
                vec![0.0; DRAM_SIZE]
            },
            write_ptr: 0,
            vco_phase: 0.0,
            adc_hist: [0.0; 3],
            dac_target: 0.,
            zoh_curr: 0.0,
            zoh_prev: 0.0,
            fb_state: 0.0,
            return_coupling: crate::dsp::biquad::Biquad::bypass(),
            overload: 0.,
            recovery: 0.,
            unigain_out_gain: 1.0,
            unigain_out_alpha: 0.002,
            x2_mix: 0.0,
            x2_step: 1.0 / 960.0,
            dly_phase: AnalogPhaseInverter::new_delay_phase(96_000.0),
            fb_phase: AnalogPhaseInverter::new_feedback_phase(96_000.0),
            fb_gain_smooth: 0.0,
            out_gain_smooth: 1.0,
            cached_fb_panel: -1.0,
            cached_fb_gain: 0.0,
            cached_out_panel: -1.0,
            cached_out_gain: 1.0,
            gain_alpha: 0.002,
            active_delay_samples: 4355,
            old_delay_samples: 4355,
            tap_xfade: 1.0,
            tap_xfade_step: 1.0 / 512.0,
            hold_active: false,
            clock_phase: 0.0,
            clock_lit: false,
            meter_release: 1.0,
            silent_frames: 0,
            is_sleeping: false,
            tail_energy: 0.0,
            last_input_peak: 0.0,
            last_lfo_led: 0.0,
            last_comp_range: 2,
        };
        ch.reset(host_sr, drift_seed);
        ch
    }

    /// Re-initialize all filters and preallocate DRAM for a new host sample rate.
    /// Not real-time safe (called from `PluginLogic::reset`).
    pub fn reset(&mut self, host_sr: f64, drift_seed: f64) {
        self.host_sr = host_sr.max(8_000.0);
        self.oversample_2x = self.host_sr <= 50_000.0;
        self.internal_sr = if self.oversample_2x {
            self.host_sr * 2.0
        } else {
            self.host_sr
        };

        if self.dram.len() != DRAM_SIZE {
            self.dram.resize(DRAM_SIZE, DramWord::default());
        }
        if !ENABLE_COMPANDING_PCM && self.dram_float.len() != DRAM_SIZE {
            self.dram_float.resize(DRAM_SIZE, 0.0);
        }

        self.upsampler.reset();
        self.downsampler.reset();
        self.direct_align_buf = [0.0; 32];
        self.direct_align_pos = 0;

        self.headamp.reset(self.internal_sr);
        self.emph_filter.reset(self.internal_sr, false);
        self.lpf1.reset(self.internal_sr);
        self.lpf2.reset(self.internal_sr);
        self.compander.reset(NOMINAL_FS_X1);
        self.vco_lfo.reset(self.internal_sr, drift_seed);

        self.x2_step = 1.0 / (0.010 * self.internal_sr);
        self.dly_phase.reset(self.internal_sr, 23_405.0, 2.5);
        self.fb_phase.reset(self.internal_sr, 48_229.0, 3.4);
        self.gain_alpha = 1.0 - (-1.0 / (0.004 * self.internal_sr)).exp();
        self.unigain_out_alpha = self.gain_alpha;
        // Separate subsonic coupling from the switchable TR44 bass cut.
        self.return_coupling =
            crate::dsp::biquad::Biquad::from_analog_1st_hpf(self.internal_sr, 2.0);
        self.recovery = (-1. / (0.012 * self.internal_sr)).exp();
        self.meter_release = (-1.0 / (0.08 * self.internal_sr)).exp();

        self.clear_audio_memory();
    }

    /// Real-time-safe memory flush (`All Sound Off` CC 120 or preset clear).
    /// Zero allocations — overwrites preallocated DRAM and zeroes all filter states.
    pub fn clear_audio_memory(&mut self) {
        self.dram.fill(DramWord::default());
        if !self.dram_float.is_empty() {
            self.dram_float.fill(0.0);
        }
        self.upsampler.reset();
        self.downsampler.reset();
        self.direct_align_buf = [0.0; 32];
        self.direct_align_pos = 0;
        self.headamp.reset(self.internal_sr);
        self.emph_filter.clear_state();
        self.lpf1.clear_state();
        self.lpf2.clear_state();
        self.dly_phase.clear_state();
        self.fb_phase.clear_state();
        self.compander.reset(NOMINAL_FS_X1);
        self.write_ptr = 0;
        self.vco_phase = 0.0;
        self.adc_hist = [0.0; 3];
        self.dac_target = 0.;
        self.zoh_curr = 0.0;
        self.zoh_prev = 0.0;
        self.fb_state = 0.0;
        self.return_coupling.reset();
        self.overload = 0.;
        self.hold_active = false;
        self.clock_phase = 0.0;
        self.clock_lit = false;
        self.tail_energy = 0.0;
        self.silent_frames = 0;
        self.is_sleeping = false;
        self.last_input_peak = 0.0;
    }

    /// Snap smoothed switch/gain state immediately (used right after `reset()`
    /// or when rendering offline IRs so the first sample has exact switch state).
    pub fn snap_controls(&mut self, p: &ChannelParams) {
        self.emph_filter.reset(self.internal_sr, p.filter_on);
        self.x2_mix = if p.time_x2 { 1.0 } else { 0.0 };
        self.dly_phase.snap(p.delay_phase_inv);
        self.fb_phase.snap(p.feedback_phase_inv);
        self.fb_gain_smooth = feedback_panel_to_gain(p.feedback);
        self.out_gain_smooth = delay_out_panel_to_gain(p.delay_out);
        self.unigain_out_gain = if p.unigain_minus20 {
            10.0_f64.powf(-24.0 / 20.0)
        } else {
            1.0
        };
        let target_samples = Self::delay_ms_to_dram_samples(p.delay_time_ms);
        self.active_delay_samples = target_samples;
        self.old_delay_samples = target_samples;
        self.tap_xfade = 1.0;
    }

    /// Map the front-panel base delay time (`0.0..1500.0 ms` in `TIME ×1`) to
    /// exact DRAM sample count.
    ///
    /// Notice the real Roland SDE-3000 hardware physics:
    /// The digital address counter holds the **same** sample count `N` when you
    /// press `TIME ×2` or turn rear `TIME ×1.5` — doubling the displayed time
    /// happens physically because the VCO clock slows down by 2× (or 1.5×)!
    #[inline]
    #[must_use]
    pub fn delay_ms_to_dram_samples(base_time_ms: f64) -> usize {
        let ms = base_time_ms.clamp(0.0, 1500.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = ((ms * 0.001) * NOMINAL_FS_X1).round() as usize;
        // Minimum 1 DRAM sample (0 ms on hardware still goes through A/D -> 1 tick -> D/A)
        samples.clamp(1, DRAM_SIZE - 4)
    }

    /// Wake the channel from idle sleep.
    #[inline]
    pub fn wake(&mut self) {
        self.is_sleeping = false;
        self.silent_frames = 0;
    }

    /// Returns `true` if the channel is currently in low-CPU idle sleep.
    #[inline]
    #[must_use]
    pub fn is_sleeping(&self) -> bool {
        self.is_sleeping
    }

    /// Process a single host-rate sample (`f64`), advancing the internal 2×
    /// oversampled analog/VSR circuit and returning the output sample (`f64`).
    #[inline]
    pub fn process_sample(&mut self, input: f64, p: &ChannelParams) -> f64 {
        let x = sanitize_f64(input);

        // Idle sleep check (`performance.md` #10):
        // Never sleep if HOLD is active, FEEDBACK is near/above unity (self-oscillation),
        // or input has energy.
        let holding = p.hold && (self.hold_active || p.hold_available());
        let can_sleep = !holding && p.feedback < 76.0;
        if x.abs() > 1.0e-6 || !can_sleep {
            self.silent_frames = 0;
            self.is_sleeping = false;
        } else if self.is_sleeping {
            // Keep LFO phase ticking cheaply so LED & chorus stay alive
            let (fs, led) = self.vco_lfo.step(
                p.mod_rate,
                p.mod_depth,
                p.mod_on,
                p.invert_cv,
                p.time_x2,
                p.time_expand,
                self.host_sr,
            );
            self.active_delay_samples = Self::delay_ms_to_dram_samples(p.delay_time_ms);
            self.tap_xfade = 1.0;
            self.tick_clock(fs / self.host_sr);
            self.last_lfo_led = led;
            self.last_input_peak = 0.0;
            return 0.0;
        }

        // Update digital address target (front-panel TIME) with click-free 12 ms tap crossfade
        let target_samples = Self::delay_ms_to_dram_samples(p.delay_time_ms);
        if !self.hold_active
            && target_samples != self.active_delay_samples
            && self.tap_xfade >= 0.999
        {
            self.old_delay_samples = self.active_delay_samples;
            self.active_delay_samples = target_samples;
            self.tap_xfade_step =
                p.time_expand * if p.time_x2 { 2.0 } else { 1.0 } / (0.012 * NOMINAL_FS_X1);
            self.tap_xfade = 0.0;
        }

        let out = if self.oversample_2x {
            let [u0, u1] = self.upsampler.process(x);
            let (d0, w0) = self.process_internal_tick(u0, p);
            let (d1, w1) = self.process_internal_tick(u1, p);
            let wet = self.downsampler.process(w0, w1);

            let direct_host = self.align_direct_2x(d0, d1);
            if p.delay_only { wet } else { direct_host + wet }
        } else {
            let (direct, wet) = self.process_internal_tick(x, p);
            if p.delay_only { wet } else { direct + wet }
        };

        // Track tail energy & transition into idle sleep after 0.5 s + full delay time of silence
        let out_clean = sanitize_f64(out);
        self.tail_energy =
            0.999 * self.tail_energy + 0.001 * (out_clean.abs() + self.fb_state.abs());
        if can_sleep && x.abs() <= 1.0e-6 && self.tail_energy < 1.0e-6 {
            self.silent_frames = self.silent_frames.saturating_add(1);
            // Wait at least 0.5 s + current effective delay length before sleeping so
            // a clean single repeat at 3000 ms is never truncated!
            let eff_delay_s = (p.delay_time_ms * 0.001)
                * if p.time_x2 { 2.0 } else { 1.0 }
                * p.time_expand.clamp(1.0, 1.5);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let sleep_wait = ((0.5 + eff_delay_s + 0.1) * self.host_sr) as usize;
            if self.silent_frames > sleep_wait {
                self.is_sleeping = true;
            }
        } else {
            self.silent_frames = 0;
        }

        out_clean
    }

    /// Delay-align the direct (dry) path to match the `20`-host-sample group delay
    /// of `Upsampler2x -> Downsampler2x`.
    #[inline]
    fn align_direct_2x(&mut self, d0: f64, d1: f64) -> f64 {
        // Upsampler already delayed d0 by 10 host samples; delay by 10 more -> exact 20!
        let _ = d1;
        self.direct_align_buf[self.direct_align_pos] = d0;
        let out = self.direct_align_buf[self.direct_align_pos.wrapping_sub(10) & 31];
        self.direct_align_pos = (self.direct_align_pos + 1) & 31;
        out
    }

    /// One tick of the continuous-time analog + Variable-Sample-Rate (VSR) circuit
    /// at `self.internal_sr`.
    ///
    /// Returns `(direct_sample, delay_out_sample)`.
    #[inline]
    fn process_internal_tick(&mut self, x: f64, p: &ChannelParams) -> (f64, f64) {
        // 1. Smooth switches & attenuators
        self.emph_filter.tick_filter_switch(p.filter_on);

        let target_x2 = if p.time_x2 { 1.0 } else { 0.0 };
        if (self.x2_mix - target_x2).abs() <= self.x2_step {
            self.x2_mix = target_x2;
        } else if self.x2_mix < target_x2 {
            self.x2_mix += self.x2_step;
        } else {
            self.x2_mix -= self.x2_step;
        }

        if (p.feedback - self.cached_fb_panel).abs() > 1.0e-4 {
            self.cached_fb_panel = p.feedback;
            self.cached_fb_gain = feedback_panel_to_gain(p.feedback);
        }
        self.fb_gain_smooth += self.gain_alpha * (self.cached_fb_gain - self.fb_gain_smooth);

        if (p.delay_out - self.cached_out_panel).abs() > 1.0e-4 {
            self.cached_out_panel = p.delay_out;
            self.cached_out_gain = delay_out_panel_to_gain(p.delay_out);
        }
        self.out_gain_smooth += self.gain_alpha * (self.cached_out_gain - self.out_gain_smooth);

        // 2. UNIGAIN + INPUT ATT + Head Amp (TR120 2SC1583F)
        // Move the two ganged pads together. A hard +24 dB step against
        // a ramped output pad previously sent a spike through MIX and DRAM.
        let target = if p.unigain_minus20 {
            0.06309573444801933
        } else {
            1.0
        };
        self.unigain_out_gain += self.unigain_out_alpha * (target - self.unigain_out_gain);
        let drive = if (target - self.unigain_out_gain).abs() < 1e-7 {
            self.unigain_out_gain = target;
            if p.unigain_minus20 { 24.0 } else { 0.0 }
        } else {
            -20.0 * self.unigain_out_gain.log10()
        };
        let (head_out, meter_sig) = self.headamp.process(x, p.input_att_db + drive, false);
        let m_abs = meter_sig.abs();
        if m_abs > self.last_input_peak {
            self.last_input_peak = m_abs;
        } else {
            self.last_input_peak *= self.meter_release;
        }

        // 3. MIX summing amp (TR121): Direct input + Feedback Return
        let holding = p.hold && (self.hold_active || p.hold_available());
        let mix_in = if holding {
            // During HOLD, feedback input to DRAM is frozen; MIX still accepts
            // audio smoothly for monitoring when HOLD releases
            self.fb_state
        } else {
            head_out + self.fb_state
        };
        // Short overload recovery at the summing node. The actual loop
        // recirculates compressed samples. Never multiply by a repeat count.
        let headroom = 1. - 0.065 * self.overload;
        let mix_sat = headroom * mix_amp_saturate(mix_in / headroom);
        let stress = (mix_in.abs() - 0.65).clamp(0., 1.);
        self.overload = stress.max(self.overload * self.recovery);
        if self.overload < 1e-12 {
            self.overload = 0.;
        }

        // 4. Pre-emphasis (TR122: +12.33 dB HF boost) -> LPF-1 (S097623 + ferrite)
        let pre = self.emph_filter.process_pre_emphasis(mix_sat);
        let lpf1_out = self.lpf1.process(pre, self.x2_mix);

        // 5. FILTER TR23 HF shelf (inside loop, between LPF-1 and Input S/H)
        let adc_in = self.emph_filter.process_loop_hf_filter(lpf1_out);

        // 6. VCO Clock & LFO step (true variable sample rate!)
        let (vco_fs, lfo_led) = self.vco_lfo.step(
            p.mod_rate,
            p.mod_depth,
            p.mod_on,
            p.invert_cv,
            p.time_x2,
            p.time_expand,
            self.internal_sr,
        );
        self.last_lfo_led = lfo_led;

        // 7. Variable-Sample-Rate S/H + 12+2-bit Companding DRAM + Output ZOH
        let clock_step = (vco_fs / self.internal_sr).clamp(0.01, 0.98);
        self.tick_clock(clock_step);
        self.vco_phase += clock_step;

        let zoh_out = if self.vco_phase >= 1.0 {
            self.vco_phase -= 1.0;
            // Fractional instant within the interval `[n-2, n-1]` where the VCO strobe
            // fired (1 internal tick of latency gives 4-point Catmull-Rom cubic accuracy
            // with < 0.05 dB HF droop across 44.1 / 48 / 88.2 / 96 kHz).
            let frac = (self.vco_phase / clock_step).clamp(0.0, 1.0);
            let t = 1.0 - frac; // 0 at y1 (n-2), 1 at y2 (n-1)
            let y0 = self.adc_hist[0];
            let y1 = self.adc_hist[1];
            let y2 = self.adc_hist[2];
            let y3 = adc_in;
            let c0 = y1;
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            let sample_at_strobe = ((c3 * t + c2) * t + c1) * t + c0;

            self.compander.update_vco_sr(vco_fs);
            self.zoh_prev = self.zoh_curr;
            let target = self.clock_dram_strobe(sample_at_strobe, holding);
            // Average the residual from a first-order DAC step over one
            // strobe period. For T >> tau, its area is delta * tau.
            // The target settles before the next strobe. Never feed the
            // averaged error back into the converter or frozen DRAM.
            const SETTLING_S: f64 = 80e-9; // inferred, independent of host rate
            self.zoh_curr = if ENABLE_COMPANDING_PCM {
                target + (self.dac_target - target) * (SETTLING_S * vco_fs)
            } else {
                target
            };
            self.dac_target = target;

            // Exact sub-sample integrated ZOH step: eliminates host-vs-VCO clock beating
            // while preserving 100% of the authentic physical sinc(pi*f/f_vco) aperture!
            self.zoh_prev * (1.0 - frac) + self.zoh_curr * frac
        } else {
            self.zoh_curr
        };
        self.adc_hist[0] = self.adc_hist[1];
        self.adc_hist[1] = self.adc_hist[2];
        self.adc_hist[2] = adc_in;

        // 8. LPF-2 (S097624 + VR4/VR5 aperture peaking) -> De-emphasis (TR125)
        let lpf2_out = self.lpf2.process(zoh_out, self.x2_mix);
        let de_out = sanitize_f64(self.emph_filter.process_de_emphasis(lpf2_out));

        // 9a. Feedback Path: Feedback Phase (TR126/TR43) -> RM-2 -> FILTER TR44 HPF -> MIX
        let fb_phased = self.fb_phase.process(de_out, p.feedback_phase_inv);
        let fb_raw = fb_phased * self.fb_gain_smooth;
        let fb_filtered = self.emph_filter.process_feedback_hpf(fb_raw);
        // Bound internal loop state tightly against runaway overflow / NaN
        self.fb_state = safe_clamp_f64(self.return_coupling.process(fb_filtered), -4.0, 4.0);

        // 9b. Delay Out Path: OUT RM-1 (60=1:1) -> Delay Phase (TR128/TR78) -> FILTER TR76 LF shelf
        let dly_phased = self.dly_phase.process(de_out, p.delay_phase_inv);
        let dly_raw = dly_phased * self.out_gain_smooth;
        let dly_out = self.emph_filter.process_delay_out_lf_filter(dly_raw);

        // 10. UNIGAIN ganged output pad (`SW2D/E/F`, `[SCH p. 19][MAN p. 11]`):
        // -24 dB on BOTH MIXED OUT and DELAY OUT when UNIGAIN = -20 dBm so overall
        // linear gain stays 1:1 while internal HeadAmp/ADC/LPF-1 run +24 dB hotter.
        (
            sanitize_f64(head_out * self.unigain_out_gain),
            sanitize_f64(dly_out * self.unigain_out_gain),
        )
    }

    // Green lamp flashes for about one frame at 30 fps in cW2VDLDs4Wc.
    #[inline]
    fn tick_clock(&mut self, ticks: f64) {
        self.clock_phase += ticks;
        let length = self.active_delay_samples as f64;
        if self.clock_phase >= length {
            self.clock_phase %= length;
        }
        self.clock_lit = self.clock_phase < 0.035 * NOMINAL_FS_X1;
    }

    /// Execute one hardware DRAM VCO clock strobe:
    /// - Writes new 12+2-bit word (unless `HOLD` is engaged)
    /// - Reads delayed 12+2-bit word (with click-free dual-tap crossfade on time change)
    /// - Expands back through `AM6012` D/A + `HI-303` range attenuator.
    #[inline]
    fn clock_dram_strobe(&mut self, analog_in: f64, hold: bool) -> f64 {
        self.hold_active = hold;
        if hold {
            // Recirculate the original bits, without sampling or requantizing.
            // A rolling representation of the frozen segment keeps the next
            // read in phase on release, including midway through the phrase.
            let idx = self.write_ptr.wrapping_sub(self.active_delay_samples) & DRAM_MASK;
            let out = self.read_dram(idx);
            if ENABLE_COMPANDING_PCM {
                self.dram[self.write_ptr] = self.dram[idx];
            } else {
                self.dram_float[self.write_ptr] = self.dram_float[idx];
            }
            self.write_ptr = (self.write_ptr + 1) & DRAM_MASK;
            self.tap_xfade = 1.0;
            return out;
        }

        // Normal recording: encode via 12+2-bit companding SAR ADC -> write DRAM
        if ENABLE_COMPANDING_PCM {
            let word = self.compander.encode(analog_in);
            self.last_comp_range = word.range;
            self.dram[self.write_ptr] = word;
        } else {
            self.dram_float[self.write_ptr] = analog_in;
        }

        // Read delayed sample (with 12 ms smooth crossfade if front-panel TIME jumped)
        let cur_idx = self.write_ptr.wrapping_sub(self.active_delay_samples) & DRAM_MASK;
        let out = if self.tap_xfade < 1.0 {
            let old_idx = self.write_ptr.wrapping_sub(self.old_delay_samples) & DRAM_MASK;
            let a = self.read_dram(old_idx);
            let b = self.read_dram(cur_idx);
            // Smooth cosine-like S-curve crossfade
            let t = self.tap_xfade;
            let w = t * t * (3.0 - 2.0 * t);
            self.tap_xfade = (self.tap_xfade + self.tap_xfade_step).min(1.0);
            a + w * (b - a)
        } else {
            self.read_dram(cur_idx)
        };

        self.write_ptr = (self.write_ptr + 1) & DRAM_MASK;
        out
    }

    #[inline]
    fn read_dram(&self, idx: usize) -> f64 {
        if ENABLE_COMPANDING_PCM {
            Compander::decode(self.dram[idx])
        } else {
            self.dram_float[idx]
        }
    }

    /// Expose nominal VCO clock rate (`43,545.5 Hz` or `21,772.8 Hz`) for diagnostics.
    #[must_use]
    pub const fn nominal_vco_rate(time_x2: bool) -> f64 {
        if time_x2 {
            NOMINAL_FS_X2
        } else {
            NOMINAL_FS_X1
        }
    }
}
