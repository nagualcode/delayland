//! Curated preset library for Delayland (24 presets across 5 families):
//!
//! 1. **1983 factory** — All 8 authentic Roland SDE-3000 factory memories (`A-1`..`B-4`)
//!    transcribed verbatim from the 1983 Owner's Manual (`[MAN]`).
//! 2. **dub & ariwa** — Homage to Mad Professor / Ariwa Studio, King Tubby, and UK Steppers.
//! 3. **rock & guitar** — Iconic 1980s dual-SDE-3000 rigs (EVH 5150 WDW, Dublin dotted 1/8,
//!    Steve Vai Passion lead, Arena Solo, Shoegaze).
//! 4. **pop & studio** — 1980s vocal micro-shift, Tokyo synth brass, ballad quarter-note vox,
//!    1984 gated-snare slap.
//! 5. **ambient & rack** — Stereo seesaw `INV CV` chorus and infinite `HOLD` pitch-shift freeze.

use truce::prelude::*;
use truce_core::editor::PluginContext;

use crate::params::{DelaylandParams, OutputRouting, SyncDivision, UnigainLevel};

/// Preset family (determines group header in internal preset list and the
/// concretist stage color, following the Jardim Sonoro visual system).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetCategory {
    Factory1983,
    DubAriwa,
    RockGuitar,
    PopStudio,
    AmbientRack,
}

impl PresetCategory {
    pub const ALL: [Self; 5] = [
        Self::Factory1983,
        Self::DubAriwa,
        Self::RockGuitar,
        Self::PopStudio,
        Self::AmbientRack,
    ];

    /// Concretist lowercase group label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Factory1983 => "1983 factory",
            Self::DubAriwa => "dub & ariwa",
            Self::RockGuitar => "rock & guitar",
            Self::PopStudio => "pop & studio",
            Self::AmbientRack => "ambient & rack",
        }
    }

    /// Directory name for `.preset` files (pure ASCII).
    #[must_use]
    pub const fn dir_name(self) -> &'static str {
        match self {
            Self::Factory1983 => "Factory-1983",
            Self::DubAriwa => "Dub-Ariwa",
            Self::RockGuitar => "Rock-Guitar",
            Self::PopStudio => "Pop-Studio",
            Self::AmbientRack => "Ambient-Rack",
        }
    }

    /// Stage background RGB hex (`concretism-design` house inks) + neighbor color
    /// for the right-hand control panel (`topo / largo / base` computed via `Scheme::of`).
    #[must_use]
    pub const fn stage_and_panel_hex(self) -> (u32, u32) {
        match self {
            // Papel stage, Laranja (Roland warmth) panel neighbor
            Self::Factory1983 => (0xEDE5D2, 0xD9742B),
            // Laranja stage (Ariwa/Dub heat), Azul panel neighbor
            Self::DubAriwa => (0xD9742B, 0x1F4C96),
            // Amarelo stage (Arena/Rock light), Violeta panel neighbor
            Self::RockGuitar => (0xE6B73E, 0x5F4C9E),
            // Céu stage (80s Pop/Studio air), Azul panel neighbor
            Self::PopStudio => (0x86BCC9, 0x1F4C96),
            // Verde chão-safe (#219991) stage (Ambient/Rack depth), Laranja panel neighbor
            Self::AmbientRack => (0x219991, 0xD9742B),
        }
    }
}

/// One complete Delayland preset / memory snapshot.
#[derive(Clone, Copy, Debug)]
pub struct FactoryMemory {
    pub slot: &'static str,
    pub category: PresetCategory,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub file_stem: &'static str,
    pub delay_time_ms: f64,
    pub tempo_sync: bool,
    pub sync_division: SyncDivision,
    pub feedback: i64,
    pub delay_out: i64,
    pub mod_rate: i64,
    pub mod_depth: i64,
    pub input_att_db: f64,
    pub filter: bool,
    pub time_x2: bool,
    pub delay_phase: bool,
    pub mod_on: bool,
    pub feedback_phase: bool,
    pub hold: bool,
    pub unigain: UnigainLevel,
    pub time_expand: f64,
    pub output_mode: OutputRouting,
    pub stereo_offset_ms: f64,
}

/// All 24 curated factory & classic presets (indices `0..8` are the exact 1983
/// Roland SDE-3000 factory memories `A-1` through `B-4`).
pub const FACTORY_PRESETS: [FactoryMemory; 24] = [
    // =========================================================================
    // 1. 1983 FACTORY (Exact 8 Roland SDE-3000 Owner's Manual Memories A-1..B-4)
    // =========================================================================
    FactoryMemory {
        slot: "A-1",
        category: PresetCategory::Factory1983,
        name: "a-1 echo",
        subtitle: "1983 factory memory. Warm 300 ms echo.",
        file_stem: "A1_Echo",
        delay_time_ms: 300.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 35,
        delay_out: 60,
        mod_rate: 25,
        mod_depth: 30,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "A-2",
        category: PresetCategory::Factory1983,
        name: "a-2 vocal doubling",
        subtitle: "1983 memory. 19 ms lead thickening, filtered.",
        file_stem: "A2_Vocal_Doubling",
        delay_time_ms: 19.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 0,
        delay_out: 55,
        mod_rate: 14,
        mod_depth: 22,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 4.0,
    },
    FactoryMemory {
        slot: "A-3",
        category: PresetCategory::Factory1983,
        name: "a-3 chorus",
        subtitle: "1983 memory. 15 ms unipolar triangle chorus.",
        file_stem: "A3_Chorus",
        delay_time_ms: 15.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 12,
        delay_out: 60,
        mod_rate: 22,
        mod_depth: 45,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 3.5,
    },
    FactoryMemory {
        slot: "A-4",
        category: PresetCategory::Factory1983,
        name: "a-4 flanging",
        subtitle: "1983 memory. 3.2 ms jet sweep, FB phase inv.",
        file_stem: "A4_Flanging",
        delay_time_ms: 3.2,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 68,
        delay_out: 60,
        mod_rate: 18,
        mod_depth: 72,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: true,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.5,
    },
    FactoryMemory {
        slot: "B-1",
        category: PresetCategory::Factory1983,
        name: "b-1 vibrato",
        subtitle: "1983 memory. 100% wet unipolar pitch sweep.",
        file_stem: "B1_Vibrato",
        delay_time_ms: 5.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 0,
        delay_out: 60,
        mod_rate: 62,
        mod_depth: 38,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DelayOnly,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "B-2",
        category: PresetCategory::Factory1983,
        name: "b-2 slapback",
        subtitle: "1983 memory. 115 ms filtered slapback echo.",
        file_stem: "B2_Slapback_Echo",
        delay_time_ms: 115.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 18,
        delay_out: 58,
        mod_rate: 10,
        mod_depth: 10,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: false,
        mod_on: false,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "B-3",
        category: PresetCategory::Factory1983,
        name: "b-3 echo + chorus",
        subtitle: "1983 memory. 420 ms chorus echo, phase inv.",
        file_stem: "B3_Echo_Chorus",
        delay_time_ms: 420.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 48,
        delay_out: 60,
        mod_rate: 32,
        mod_depth: 42,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: true,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 18.0,
    },
    FactoryMemory {
        slot: "B-4",
        category: PresetCategory::Factory1983,
        name: "b-4 sound on sound",
        subtitle: "1983 memory. 2400 ms TIME x2 long loop.",
        file_stem: "B4_Long_Delay_SOS",
        delay_time_ms: 1200.0,
        tempo_sync: false,
        sync_division: SyncDivision::Whole,
        feedback: 76,
        delay_out: 60,
        mod_rate: 12,
        mod_depth: 16,
        input_att_db: 0.0,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },

    // =========================================================================
    // 2. DUB & ARIWA (Mad Professor / Ariwa Studio, King Tubby, UK Steppers)
    // =========================================================================
    FactoryMemory {
        slot: "D-1",
        category: PresetCategory::DubAriwa,
        name: "ariwa mad professor",
        subtitle: "Dotted 1/8 dub throw darkened by TR23 & TR44.",
        file_stem: "Ariwa_Mad_Professor_Dub",
        delay_time_ms: 375.0,
        tempo_sync: true,
        sync_division: SyncDivision::EighthDotted,
        feedback: 76,
        delay_out: 64,
        mod_rate: 18,
        mod_depth: 22,
        input_att_db: 3.0,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "D-2",
        category: PresetCategory::DubAriwa,
        name: "mad prof runaway",
        subtitle: "Feedback 86 driving TR121 & ferrite saturation.",
        file_stem: "Mad_Professor_Runaway",
        delay_time_ms: 340.0,
        tempo_sync: true,
        sync_division: SyncDivision::EighthDotted,
        feedback: 86,
        delay_out: 56,
        mod_rate: 48,
        mod_depth: 64,
        input_att_db: 3.5,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "D-3",
        category: PresetCategory::DubAriwa,
        name: "ariwa cosmic vr8",
        subtitle: "VR8 x1.5 + TIME x2: 14.5 kHz VSR dub clouds.",
        file_stem: "Ariwa_Cosmic_VR8_Dub",
        delay_time_ms: 1480.0,
        tempo_sync: false,
        sync_division: SyncDivision::Whole,
        feedback: 74,
        delay_out: 64,
        mod_rate: 14,
        mod_depth: 28,
        input_att_db: 2.0,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.5,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 28.0,
    },
    FactoryMemory {
        slot: "D-4",
        category: PresetCategory::DubAriwa,
        name: "king tubby preamp",
        subtitle: "Quarter-triplet throw via UNIGAIN -20 dBm.",
        file_stem: "King_Tubby_Preamp_Dub",
        delay_time_ms: 333.0,
        tempo_sync: true,
        sync_division: SyncDivision::QuarterTriplet,
        feedback: 68,
        delay_out: 60,
        mod_rate: 12,
        mod_depth: 14,
        input_att_db: -8.0,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Minus20dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "D-5",
        category: PresetCategory::DubAriwa,
        name: "uk steppers offbeat",
        subtitle: "Synced 1/8 INV CV stagger for snare throws.",
        file_stem: "UK_Steppers_Offbeat",
        delay_time_ms: 250.0,
        tempo_sync: true,
        sync_division: SyncDivision::Eighth,
        feedback: 64,
        delay_out: 62,
        mod_rate: 22,
        mod_depth: 26,
        input_att_db: 1.5,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 34.0,
    },

    // =========================================================================
    // 3. ROCK & GUITAR (EVH 5150 WDW, U2/Edge, Steve Vai, Arena, Shoegaze)
    // =========================================================================
    FactoryMemory {
        slot: "R-1",
        category: PresetCategory::RockGuitar,
        name: "evh 5150 wet dry wet",
        subtitle: "Dual rack: 395 ms left / 795 ms right, phase inv.",
        file_stem: "EVH_5150_WDW_Dual",
        delay_time_ms: 395.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 34,
        delay_out: 60,
        mod_rate: 20,
        mod_depth: 24,
        input_att_db: 1.5,
        filter: true,
        time_x2: false,
        delay_phase: true,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 400.0,
    },
    FactoryMemory {
        slot: "R-2",
        category: PresetCategory::RockGuitar,
        name: "dublin dotted eighth",
        subtitle: "Synced 1/8 dotted chime with warm 3-JFET rolloff.",
        file_stem: "Dublin_Dotted_Eighth",
        delay_time_ms: 375.0,
        tempo_sync: true,
        sync_division: SyncDivision::EighthDotted,
        feedback: 46,
        delay_out: 58,
        mod_rate: 24,
        mod_depth: 26,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "R-3",
        category: PresetCategory::RockGuitar,
        name: "passion dual lead",
        subtitle: "Wide INV CV lead sustain with 24 ms spread.",
        file_stem: "Passion_Dual_Lead",
        delay_time_ms: 385.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 42,
        delay_out: 60,
        mod_rate: 28,
        mod_depth: 36,
        input_att_db: 2.0,
        filter: true,
        time_x2: true,
        delay_phase: true,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 24.0,
    },
    FactoryMemory {
        slot: "R-4",
        category: PresetCategory::RockGuitar,
        name: "80s arena solo tail",
        subtitle: "Quarter-note TIME x2 tail behind high-gain lead.",
        file_stem: "80s_Arena_Solo_Tail",
        delay_time_ms: 500.0,
        tempo_sync: true,
        sync_division: SyncDivision::Quarter,
        feedback: 52,
        delay_out: 56,
        mod_rate: 22,
        mod_depth: 30,
        input_att_db: 2.0,
        filter: true,
        time_x2: true,
        delay_phase: true,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 18.0,
    },
    FactoryMemory {
        slot: "R-5",
        category: PresetCategory::RockGuitar,
        name: "shoegaze wash",
        subtitle: "Dotted quarter TIME x2 blur with lush VCO drift.",
        file_stem: "Shoegaze_Wash",
        delay_time_ms: 750.0,
        tempo_sync: true,
        sync_division: SyncDivision::QuarterDotted,
        feedback: 74,
        delay_out: 64,
        mod_rate: 16,
        mod_depth: 56,
        input_att_db: 1.0,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 42.0,
    },

    // =========================================================================
    // 4. POP & STUDIO (1980s Vocal Micro-Shift, Tokyo Brass, Ballad, Snare)
    // =========================================================================
    FactoryMemory {
        slot: "P-1",
        category: PresetCategory::PopStudio,
        name: "80s vocal micro-shift",
        subtitle: "16 / 25 ms INV CV halo with TR76 low-shelf.",
        file_stem: "80s_Vocal_Micro_Shift",
        delay_time_ms: 16.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 0,
        delay_out: 52,
        mod_rate: 14,
        mod_depth: 24,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 9.0,
    },
    FactoryMemory {
        slot: "P-2",
        category: PresetCategory::PopStudio,
        name: "tokyo synth brass",
        subtitle: "1983 city-pop polysynth widener in 17 kHz mode.",
        file_stem: "Tokyo_Synth_Brass",
        delay_time_ms: 24.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 10,
        delay_out: 58,
        mod_rate: 20,
        mod_depth: 46,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 14.0,
    },
    FactoryMemory {
        slot: "P-3",
        category: PresetCategory::PopStudio,
        name: "ballad quarter vox",
        subtitle: "Synced 1/4 pop vocal throw, filtered & wide.",
        file_stem: "Ballad_Quarter_Vox",
        delay_time_ms: 500.0,
        tempo_sync: true,
        sync_division: SyncDivision::Quarter,
        feedback: 36,
        delay_out: 52,
        mod_rate: 22,
        mod_depth: 28,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 16.0,
    },
    FactoryMemory {
        slot: "P-4",
        category: PresetCategory::PopStudio,
        name: "1984 gate snare",
        subtitle: "92 ms unfiltered snare dimension, phase inv.",
        file_stem: "1984_Gate_Snare_Slap",
        delay_time_ms: 92.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 12,
        delay_out: 60,
        mod_rate: 10,
        mod_depth: 0,
        input_att_db: 1.0,
        filter: false,
        time_x2: false,
        delay_phase: true,
        mod_on: false,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },

    // =========================================================================
    // 5. AMBIENT & RACK (Seesaw INV CV Chorus, VR8 Pitch-Shift Hold)
    // =========================================================================
    FactoryMemory {
        slot: "X-1",
        category: PresetCategory::AmbientRack,
        name: "stereo seesaw chorus",
        subtitle: "Twin SDE-3000 INV OUT -> CV IN 180° motion.",
        file_stem: "Stereo_Seesaw_Chorus",
        delay_time_ms: 14.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 8,
        delay_out: 60,
        mod_rate: 20,
        mod_depth: 52,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 7.0,
    },
    FactoryMemory {
        slot: "X-2",
        category: PresetCategory::AmbientRack,
        name: "vr8 pitch-shift hold",
        subtitle: "Press HOLD to freeze DRAM, then sweep VR8.",
        file_stem: "VR8_Pitch_Shift_Hold",
        delay_time_ms: 520.0,
        tempo_sync: false,
        sync_division: SyncDivision::Half,
        feedback: 70,
        delay_out: 62,
        mod_rate: 12,
        mod_depth: 22,
        input_att_db: 0.0,
        filter: true,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.18,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 20.0,
    },
];

/// First 8 slots are the exact 1983 Roland SDE-3000 Bank A/B memories (`A-1`..`B-4`).
pub const HARDWARE_MEMORIES: &[FactoryMemory] = &[
    FACTORY_PRESETS[0],
    FACTORY_PRESETS[1],
    FACTORY_PRESETS[2],
    FACTORY_PRESETS[3],
    FACTORY_PRESETS[4],
    FACTORY_PRESETS[5],
    FACTORY_PRESETS[6],
    FACTORY_PRESETS[7],
];

/// Recall a preset through `PluginContext` so host automation & undo record
/// every parameter change cleanly.
pub fn recall_memory_in_ui(ctx: &PluginContext<DelaylandParams>, mem: &FactoryMemory) {
    let p = ctx.params();
    let infos = p.param_infos();
    let set_norm = |id: u32, plain: f64| {
        if let Some(info) = infos.iter().find(|i| i.id == id) {
            ctx.automate(id, info.range.normalize(plain));
        }
    };

    set_norm(p.delay_time_ms.id(), mem.delay_time_ms);
    set_norm(p.tempo_sync.id(), if mem.tempo_sync { 1.0 } else { 0.0 });
    set_norm(p.sync_division.id(), mem.sync_division.to_index() as f64);
    set_norm(p.feedback.id(), mem.feedback as f64);
    set_norm(p.delay_out.id(), mem.delay_out as f64);
    set_norm(p.mod_rate.id(), mem.mod_rate as f64);
    set_norm(p.mod_depth.id(), mem.mod_depth as f64);
    set_norm(p.input_att_db.id(), mem.input_att_db);
    set_norm(p.filter.id(), if mem.filter { 1.0 } else { 0.0 });
    set_norm(p.time_x2.id(), if mem.time_x2 { 1.0 } else { 0.0 });
    set_norm(p.delay_phase.id(), if mem.delay_phase { 1.0 } else { 0.0 });
    set_norm(p.mod_on.id(), if mem.mod_on { 1.0 } else { 0.0 });
    set_norm(
        p.feedback_phase.id(),
        if mem.feedback_phase { 1.0 } else { 0.0 },
    );
    set_norm(p.hold.id(), if mem.hold { 1.0 } else { 0.0 });
    set_norm(p.unigain.id(), mem.unigain.to_index() as f64);
    set_norm(p.time_expand.id(), mem.time_expand);
    set_norm(p.output_mode.id(), mem.output_mode.to_index() as f64);
    set_norm(p.stereo_offset_ms.id(), mem.stereo_offset_ms);
}

/// Apply a preset directly to `DelaylandParams` (for offline CLI render & tests).
pub fn apply_memory_direct(p: &DelaylandParams, mem: &FactoryMemory) {
    p.delay_time_ms.set_value(mem.delay_time_ms);
    p.tempo_sync.set_value(mem.tempo_sync);
    p.sync_division.set_value(mem.sync_division);
    p.feedback.set_value(mem.feedback);
    p.delay_out.set_value(mem.delay_out);
    p.mod_rate.set_value(mem.mod_rate);
    p.mod_depth.set_value(mem.mod_depth);
    p.input_att_db.set_value(mem.input_att_db);
    p.filter.set_value(mem.filter);
    p.time_x2.set_value(mem.time_x2);
    p.delay_phase.set_value(mem.delay_phase);
    p.mod_on.set_value(mem.mod_on);
    p.feedback_phase.set_value(mem.feedback_phase);
    p.hold.set_value(mem.hold);
    p.unigain.set_value(mem.unigain);
    p.time_expand.set_value(mem.time_expand);
    p.output_mode.set_value(mem.output_mode);
    p.stereo_offset_ms.set_value(mem.stereo_offset_ms);
}
