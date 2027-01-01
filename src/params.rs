//! Parameter schema for Delayland (Roland SDE-3000 white-box model).
//!
//! Includes all 1983 Roland SDE-3000 front and rear panel controls, plus
//! creative studio extensions: DAW Tempo Sync with 14 classic rhythmic
//! divisions and Dual Stereo (`INV CV`) twin-unit routing with wide L/R offset.

use truce::prelude::*;

use crate::dsp::StereoMode;
use crate::dsp::channel::ChannelParams;

/// Rear-panel `UNIGAIN` input sensitivity switch (`[SCH]` Service Notes p. 19).
#[derive(Debug, ParamEnum)]
pub enum UnigainLevel {
    #[name = "+4 dBm"]
    Plus4dBm,
    #[name = "-20 dBm"]
    Minus20dBm,
}

/// Output routing & stereo configuration.
#[derive(Debug, ParamEnum)]
pub enum OutputRouting {
    #[name = "Mix Out"]
    Mixed,
    #[name = "Delay Only"]
    DelayOnly,
    #[name = "Dual Stereo (INV CV)"]
    DualStereoInvCv,
}

impl OutputRouting {
    #[inline]
    #[must_use]
    pub const fn to_dsp(self) -> StereoMode {
        match self {
            Self::Mixed => StereoMode::Mixed,
            Self::DelayOnly => StereoMode::DelayOnly,
            Self::DualStereoInvCv => StereoMode::DualStereoInvCv,
        }
    }
}

/// Classic musical note divisions for DAW Tempo Sync (`1/1` down to `1/32`,
/// including dotted and triplet subdivisions).
#[derive(Debug, ParamEnum)]
pub enum SyncDivision {
    #[name = "1/1"]
    Whole,
    #[name = "1/2D"]
    HalfDotted,
    #[name = "1/2"]
    Half,
    #[name = "1/2T"]
    HalfTriplet,
    #[name = "1/4D"]
    QuarterDotted,
    #[name = "1/4"]
    Quarter,
    #[name = "1/4T"]
    QuarterTriplet,
    #[name = "1/8D"]
    EighthDotted,
    #[name = "1/8"]
    Eighth,
    #[name = "1/8T"]
    EighthTriplet,
    #[name = "1/16D"]
    SixteenthDotted,
    #[name = "1/16"]
    Sixteenth,
    #[name = "1/16T"]
    SixteenthTriplet,
    #[name = "1/32"]
    ThirtySecond,
}

impl SyncDivision {
    pub const ALL: [Self; 14] = [
        Self::Whole,
        Self::HalfDotted,
        Self::Half,
        Self::HalfTriplet,
        Self::QuarterDotted,
        Self::Quarter,
        Self::QuarterTriplet,
        Self::EighthDotted,
        Self::Eighth,
        Self::EighthTriplet,
        Self::SixteenthDotted,
        Self::Sixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
    ];

    /// Length of one division in quarter-note beats (`1/4` = `1.0`).
    #[inline]
    #[must_use]
    pub const fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::HalfDotted => 3.0,
            Self::Half => 2.0,
            Self::HalfTriplet => 4.0 / 3.0,
            Self::QuarterDotted => 1.5,
            Self::Quarter => 1.0,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::EighthDotted => 0.75,
            Self::Eighth => 0.5,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::SixteenthDotted => 0.375,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
        }
    }

    /// Compact label for rhythmic grid buttons.
    #[inline]
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Whole => "1/1",
            Self::HalfDotted => "1/2·",
            Self::Half => "1/2",
            Self::HalfTriplet => "1/2T",
            Self::QuarterDotted => "1/4·",
            Self::Quarter => "1/4",
            Self::QuarterTriplet => "1/4T",
            Self::EighthDotted => "1/8·",
            Self::Eighth => "1/8",
            Self::EighthTriplet => "1/8T",
            Self::SixteenthDotted => "1/16·",
            Self::Sixteenth => "1/16",
            Self::SixteenthTriplet => "1/16T",
            Self::ThirtySecond => "1/32",
        }
    }
}

/// Sanitize host BPM (`15..400 BPM`, fallback `120.0 BPM` when host provides `0`).
#[inline]
#[must_use]
pub fn sanitize_bpm(raw_bpm: f64) -> f64 {
    if raw_bpm.is_finite() && (15.0..=400.0).contains(&raw_bpm) {
        raw_bpm
    } else {
        120.0
    }
}

#[derive(Params)]
pub struct DelaylandParams {
    // --- Front-Panel Digital Section ---
    /// Base delay time in `TIME ×1` (`0.0..1500.0 ms`; physically doubled to
    /// `3000 ms` when `TIME ×2` is engaged and expanded up to `4500 ms` by rear `VR8`).
    #[param(
        name = "Delay Time",
        short_name = "Time",
        range = "skewed(0.0, 1500.0, 0.35)",
        default = 250.0,
        unit = "ms"
    )]
    pub delay_time_ms: FloatParam,

    /// Lock delay time to host DAW transport BPM via `sync_division`.
    #[param(name = "Tempo Sync", short_name = "Sync", default = false)]
    pub tempo_sync: BoolParam,

    /// Musical note division when `Tempo Sync` is active (`1/1` .. `1/32`, dotted & triplet).
    #[param(name = "Sync Division", short_name = "Div", default = 5)]
    pub sync_division: EnumParam<SyncDivision>,

    /// Feedback level (`RM-2`: `0..99`, `80` = exact unity `1.0`, `81..99` = analog runaway).
    #[param(
        name = "Feedback",
        short_name = "FB",
        range = "discrete(0, 99)",
        default = 35
    )]
    pub feedback: IntParam,

    /// Delay Output level (`RM-1`: `0..99`, `60` = exact 1:1 unity, `61..99` = up to `+6 dB`).
    #[param(
        name = "Delay Out",
        short_name = "Out",
        range = "discrete(0, 99)",
        default = 30
    )]
    pub delay_out: IntParam,

    /// Modulation LFO Rate (`IC47 BA662A`: `0..99` -> `0.05..10.0 Hz` exponential).
    #[param(
        name = "Mod Rate",
        short_name = "Rate",
        range = "discrete(0, 99)",
        default = 40
    )]
    pub mod_rate: IntParam,

    /// Modulation Depth (`IC48/IC49`: `0..99`, unipolar `0..-6 V` -> `100%..66.7%` delay).
    #[param(
        name = "Mod Depth",
        short_name = "Depth",
        range = "discrete(0, 99)",
        default = 5
    )]
    pub mod_depth: IntParam,

    // --- Front-Panel Analog Input ---
    /// Front-panel `INPUT ATT` (`VR1 100kΩ`, `-22..+6 dB`, `0 dB` calibrated unity).
    #[param(
        name = "Input Att",
        short_name = "In Att",
        range = "linear(-22.0, 6.0)",
        default = 0.0,
        unit = "dB",
        smooth = "exp(5)"
    )]
    pub input_att_db: FloatParam,

    // --- Front-Panel Illuminated Tactile Switches ---
    /// `FILTER`: 3-JFET split filter (`TR23` HF shelf, `TR76` -9.9 dB LF shelf, `TR44` loop HPF).
    #[param(name = "Filter", short_name = "Filter", default = true)]
    pub filter: BoolParam,

    /// `TIME ×2`: halves VCO clock (`21.77 kHz`) and switches `LPF-1`/`LPF-2` to `9.3 kHz`.
    #[param(name = "Time x2", short_name = "x2", default = false)]
    pub time_x2: BoolParam,

    /// `DELAY PHASE`: inverts delay output polarity (`TR78`, 180°).
    #[param(name = "Delay Phase", short_name = "Dly Inv", default = true)]
    pub delay_phase: BoolParam,

    /// `MOD`: enables unipolar triangle VCO modulation.
    #[param(name = "Modulation", short_name = "Mod", default = true)]
    pub mod_on: BoolParam,

    /// `FEEDBACK PHASE`: inverts feedback loop polarity (`TR43`, 180°).
    #[param(name = "Feedback Phase", short_name = "FB Inv", default = false)]
    pub feedback_phase: BoolParam,

    /// `HOLD`: inhibits DRAM writes while VCO keeps clocking (freezes & pitch-shifts loop).
    #[param(name = "Hold", short_name = "Hold", default = false)]
    pub hold: BoolParam,

    // --- Rear-Panel & Studio Rack Controls ---
    /// Rear `UNIGAIN` switch (`+4 dBm` line / `-20 dBm` high-gain instrument drive).
    #[param(name = "Unigain", short_name = "Unigain", default = 0)]
    pub unigain: EnumParam<UnigainLevel>,

    /// Rear `TIME ×1.0–×1.5` (`VR8`) VCO clock slowdown trim (`1.0..1.5`).
    #[param(
        name = "Time Expand (VR8)",
        short_name = "VR8",
        range = "linear(1.0, 1.5)",
        default = 1.0,
        smooth = "exp(8)"
    )]
    pub time_expand: FloatParam,

    /// Output jack & stereo rack mode (`Mix Out`, `Delay Only`, `Dual Stereo INV CV`).
    #[param(name = "Output Mode", short_name = "Mode", default = 0)]
    pub output_mode: EnumParam<OutputRouting>,

    /// Right-channel time offset in `Dual Stereo (INV CV)` mode (`-500..+500 ms`
    /// symmetrically skewed for both micro-widening `±1..20 ms` and iconic EVH
    /// dual-unit `400 ms / 800 ms` rigs).
    #[param(
        name = "Stereo Time Offset",
        short_name = "R Offset",
        range = "sym_skewed(-500.0, 500.0, 0.45, 0.0)",
        default = 0.0,
        unit = "ms"
    )]
    pub stereo_offset_ms: FloatParam,

    /// Standard host bypass parameter.
    #[param(
        name = "Bypass",
        short_name = "Bypass",
        default = false,
        flags = "automatable | bypass"
    )]
    pub bypass: BoolParam,

    /// Front-panel power. The host bypass remains independent.
    #[param(name = "Power", default = true)]
    pub power: BoolParam,

    // --- Lock-Free Telemetry Meters ---
    /// Head-amp input peak (`1.0` = `±9.5 V` / `+6 dB` red LED).
    #[meter]
    pub input_meter: MeterSlot,

    /// Red `RATE` LED brightness (`0.0..1.0` triangle LFO pulse).
    #[meter]
    pub lfo_led: MeterSlot,

    /// Active 12+2-bit compander range (`0.0` = -22.6 dB, `0.5` = -11.7 dB, `1.0` = 0 dB).
    #[meter]
    pub comp_range: MeterSlot,

    #[meter]
    pub clock_lamp: MeterSlot,
    #[meter]
    pub rate_lamp: MeterSlot,

    // Only the editor and host state codec access this. Never read in process().
    #[persist]
    pub(crate) rack_memories: std::sync::RwLock<Vec<Option<crate::memory::PanelSetting>>>,
}

impl DelaylandParams {
    /// Resolve the base `TIME ×1` DRAM address time in milliseconds (`0..1500 ms`)
    /// given `host_bpm`.
    ///
    /// When `tempo_sync` is ON, divides the rhythmic target `ms` by the active
    /// physical VCO slowdown (`(time_x2 ? 2 : 1) * vr8`) so the heard echo lands
    /// dead-on the DAW grid while preserving the narrower LC filters and VSR
    /// clock color!
    #[inline]
    #[must_use]
    pub fn resolved_base_delay_ms(&self, host_bpm: f64) -> f64 {
        if self.tempo_sync.value() {
            let bpm = sanitize_bpm(host_bpm);
            let target_eff_ms = (60_000.0 / bpm) * self.sync_division.value().beats();
            let x2 = if self.time_x2.value() { 2.0 } else { 1.0 };
            let vr8 = f64::from(self.time_expand.value()).clamp(1.0, 1.5);
            (target_eff_ms / (x2 * vr8)).clamp(0.0, 1500.0)
        } else {
            f64::from(self.delay_time_ms.value()).clamp(0.0, 1500.0)
        }
    }

    /// Snapshot current parameters into a `ChannelParams` struct at a given host BPM.
    #[inline]
    #[must_use]
    pub fn snapshot_channel_with_bpm(&self, host_bpm: f64) -> ChannelParams {
        ChannelParams {
            delay_time_ms: self.resolved_base_delay_ms(host_bpm),
            feedback: self.feedback.value_f64(),
            delay_out: self.delay_out.value_f64(),
            mod_rate: self.mod_rate.value_f64(),
            mod_depth: self.mod_depth.value_f64(),
            input_att_db: f64::from(self.input_att_db.value()),
            unigain_minus20: self.unigain.value() == UnigainLevel::Minus20dBm,
            filter_on: self.filter.value(),
            time_x2: self.time_x2.value(),
            delay_phase_inv: self.delay_phase.value(),
            mod_on: self.mod_on.value(),
            invert_cv: false,
            feedback_phase_inv: self.feedback_phase.value(),
            hold: self.hold.value(),
            time_expand: f64::from(self.time_expand.value()),
            delay_only: self.output_mode.value() == OutputRouting::DelayOnly,
        }
    }

    /// Convenience snapshot at default `120.0 BPM` (used when offline / no transport).
    #[inline]
    #[must_use]
    pub fn snapshot_channel(&self) -> ChannelParams {
        self.snapshot_channel_with_bpm(120.0)
    }

    /// Effective heard delay time in milliseconds (accounting for `tempo_sync`,
    /// `TIME ×2`, and rear `VR8` clock slowdown).
    #[inline]
    #[must_use]
    pub fn effective_delay_ms_with_bpm(&self, host_bpm: f64) -> f64 {
        let base = self.resolved_base_delay_ms(host_bpm);
        let x2 = if self.time_x2.value() { 2.0 } else { 1.0 };
        let vr8 = f64::from(self.time_expand.value()).clamp(1.0, 1.5);
        base * x2 * vr8
    }

    #[inline]
    #[must_use]
    pub fn effective_delay_ms(&self) -> f64 {
        self.effective_delay_ms_with_bpm(120.0)
    }
}
