//! Top-level Delayland DSP engine: authentic Mono/Mixed SDE-3000 rack unit,
//! Delay-Only send/return mode, and **Dual Stereo (`INV CV`)** twin-unit rack
//! mode (recreating the studio / EVH stereo trick of cabling Unit A `INV OUT`
//! into Unit B `CV IN` with optional L/R time offset).

pub mod biquad;
pub mod channel;
pub mod compander;
pub mod emphasis;
pub mod headamp;
pub mod lpf;
pub mod oversample;
pub mod vco_lfo;
mod vintage;
mod vintage_data;

use crate::denormals::sanitize_f32;
use crate::dsp::channel::{ChannelParams, Sde3000Channel};

/// Output routing & stereo topology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoMode {
    /// Single authentic mono/linked SDE-3000 `MIX OUT` (Direct + Delay).
    Mixed,
    /// Single authentic `DELAY OUT` jack (100% wet, ideal for DAW aux sends & IR verification).
    DelayOnly,
    /// Twin SDE-3000 rack units in stereo with phase-inverted modulation
    /// (`Unit A INV OUT -> Unit B CV IN`) and configurable R-channel time offset.
    DualStereoInvCv,
}

#[derive(Clone, Debug)]
pub struct DelaylandDsp {
    left: Sde3000Channel,
    right: Sde3000Channel,
    /// Click-free bypass crossfade (`0.0` = active, `1.0` = true bypass).
    bypass_mix: f64,
    bypass_step: f64,
}

impl Default for DelaylandDsp {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}

impl DelaylandDsp {
    #[must_use]
    pub fn new(host_sr: f64) -> Self {
        let mut s = Self {
            left: Sde3000Channel::new(host_sr, 0.0),
            right: Sde3000Channel::new(host_sr, 0.37),
            bypass_mix: 0.0,
            bypass_step: 1.0 / (0.005 * host_sr.max(1000.0)),
        };
        s.reset(host_sr);
        s
    }

    pub fn reset(&mut self, host_sr: f64) {
        self.left.reset(host_sr, 0.0);
        self.right.reset(host_sr, 0.37);
        self.bypass_step = 1.0 / (0.005 * host_sr.max(1000.0));
        self.bypass_mix = 0.0;
    }

    /// Real-time-safe memory flush (MIDI CC 120 All Sound Off).
    pub fn all_sound_off(&mut self) {
        self.left.clear_audio_memory();
        self.right.clear_audio_memory();
    }

    /// Snap switch/gain smoothers immediately (for offline IR tests or init).
    pub fn snap_controls(&mut self, base: &ChannelParams, stereo_offset_ms: f64, bypass: bool) {
        self.left.snap_controls(base);
        let mut r = *base;
        r.delay_time_ms = (base.delay_time_ms + stereo_offset_ms).clamp(0.0, 1500.0);
        self.right.snap_controls(&r);
        self.bypass_mix = if bypass { 1.0 } else { 0.0 };
    }

    /// Process one stereo (or mono-duplicated) frame at host sample rate.
    ///
    /// Returns `(out_l, out_r)` with guaranteed finite `f32` outputs.
    #[inline]
    pub fn process_frame(
        &mut self,
        in_l: f32,
        in_r: f32,
        base: &ChannelParams,
        mode: StereoMode,
        stereo_offset_ms: f64,
        bypass: bool,
        is_stereo: bool,
    ) -> (f32, f32) {
        let xl = f64::from(sanitize_f32(in_l));
        let xr = f64::from(sanitize_f32(in_r));

        // Smooth 5 ms bypass crossfade so toggling bypass never clicks or silences audio
        let target_byp = if bypass { 1.0 } else { 0.0 };
        if (self.bypass_mix - target_byp).abs() <= self.bypass_step {
            self.bypass_mix = target_byp;
        } else if self.bypass_mix < target_byp {
            self.bypass_mix += self.bypass_step;
        } else {
            self.bypass_mix -= self.bypass_step;
        }

        let mut pl = *base;
        pl.delay_only = mode == StereoMode::DelayOnly;
        pl.invert_cv = false;

        let (wet_l, wet_r) = if !is_stereo {
            let yl = self.left.process_sample(xl, &pl);
            (yl, yl)
        } else {
            let mut pr = pl;
            if mode == StereoMode::DualStereoInvCv {
                // Keep LFOs strictly phase-locked at 180° opposition (INV OUT -> CV IN)
                self.right.vco_lfo.sync_phase_from(&self.left.vco_lfo);
                pr.invert_cv = true;
                pr.delay_time_ms = (base.delay_time_ms + stereo_offset_ms).clamp(0.0, 1500.0);
            } else {
                // True stereo input through twin matched SDE-3000 channels
                self.right.vco_lfo.sync_phase_from(&self.left.vco_lfo);
                pr.invert_cv = false;
            }
            let yl = self.left.process_sample(xl, &pl);
            let yr = self.right.process_sample(xr, &pr);
            (yl, yr)
        };

        let out_l = wet_l + self.bypass_mix * (xl - wet_l);
        let out_r = wet_r + self.bypass_mix * (xr - wet_r);

        #[allow(clippy::cast_possible_truncation)]
        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    /// Peak input level normalized to `1.0` = `±9.5 V` (`+6 dB` red LED) for UI meter.
    #[inline]
    #[must_use]
    pub fn input_meter_peak(&self) -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        (self.left.last_input_peak.max(self.right.last_input_peak) as f32).clamp(0.0, 2.0)
    }

    /// LFO triangle pulse in `[0.0, 1.0]` for the front-panel red `RATE` LED.
    #[inline]
    #[must_use]
    pub fn lfo_led(&self) -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        (self.left.last_lfo_led as f32).clamp(0.0, 1.0)
    }

    /// Active compander range (`0` = 0 dB, `1` = -11.7 dB, `2` = -22.6 dB) encoded as `0.0..1.0`.
    #[inline]
    #[must_use]
    pub fn compander_range_norm(&self) -> f32 {
        match self.left.last_comp_range {
            0 => 1.0,
            1 => 0.5,
            _ => 0.0,
        }
    }

    /// Returns true if both channels are in idle sleep mode.
    #[inline]
    #[must_use]
    pub fn is_sleeping(&self) -> bool {
        self.left.is_sleeping() && self.right.is_sleeping()
    }
}
