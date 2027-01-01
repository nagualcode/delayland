//! Curated preset library for Delayland (24 presets across 5 families):
//!
//! 1. **1983 factory** — All 8 authentic Roland SDE-3000 factory memories (`A-1`..`B-4`)
//!    transcribed verbatim from the 1983 Owner's Manual (`[MAN]`).
//! 2. **classic delays** — Six SDE-3000-compatible vintage settings (mono and dual-stereo
//!    pairs with no extra non-SDE-3000 effects).
//! 3. **artist legacy** — Four presets inspired by designer Yoshi Ikegami's accounts
//!    (Steve Vai twin rack, Pat Metheny fusion stereo, Larry Carlton micro chorus,
//!    and discrete `TR43`/`TR78` analog phase flanger).

use truce::prelude::*;
use truce_core::editor::PluginContext;

use crate::params::{DelaylandParams, OutputRouting, SyncDivision, UnigainLevel};

/// Preset family (determines group header in internal preset list and the
/// concretist stage color, following the Jardim Sonoro visual system).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetCategory {
    Factory1983,
    BlackBoxReference,
    ArtistLegacy,
    DualRack,
    Experimental,
}

impl PresetCategory {
    pub const ALL: [Self; 5] = [
        Self::Factory1983,
        Self::BlackBoxReference,
        Self::ArtistLegacy,
        Self::DualRack,
        Self::Experimental,
    ];

    /// Concretist lowercase group label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Factory1983 => "1983 factory",
            Self::BlackBoxReference => "classic delays",
            Self::DualRack => "dual rack",
            Self::Experimental => "experimental",
            Self::ArtistLegacy => "artist legacy",
        }
    }

    /// Directory name for `.preset` files (pure ASCII).
    #[must_use]
    pub const fn dir_name(self) -> &'static str {
        match self {
            Self::Factory1983 => "Factory-1983",
            Self::BlackBoxReference => "BlackBox-Reference",
            Self::DualRack => "Dual-Rack",
            Self::Experimental => "Experimental",
            Self::ArtistLegacy => "Artist-Legacy",
        }
    }

    /// Stage background RGB hex (`concretism-design` house inks) + neighbor color
    /// for the right-hand control panel (`topo / largo / base` computed via `Scheme::of`).
    #[must_use]
    pub const fn stage_and_panel_hex(self) -> (u32, u32) {
        match self {
            // Papel stage, Laranja (Roland warmth) panel neighbor
            Self::Factory1983 => (0xEDE5D2, 0xD9742B),
            Self::BlackBoxReference => (0xEDE5D2, 0x1F4C96),
            // Amarelo stage, Violeta panel neighbor
            Self::DualRack => (0xEDE5D2, 0x5F4C9E),
            Self::Experimental => (0xE6B73E, 0x1F4C96),
            Self::ArtistLegacy => (0xE6B73E, 0x5F4C9E),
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

/// All 24 curated factory, classic & artist legacy presets (indices `0..8` are the 1983
/// Roland SDE-3000 factory memories `A-1` through `B-4`).
pub const FACTORY_PRESETS: [FactoryMemory; 24] = [
    // =========================================================================
    // 1. 1983 FACTORY (Exact 8 Roland SDE-3000 Owner's Manual pp. 13-14 `[MAN]`)
    // =========================================================================
    FactoryMemory {
        slot: "A-1",
        category: PresetCategory::Factory1983,
        name: "a-1 echo",
        subtitle: "1983 manual #1: 250 ms, FB 35, OUT 30, FLT, DLY-INV, subtle MOD 05.",
        file_stem: "A1_Echo",
        delay_time_ms: 250.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 35,
        delay_out: 30,
        mod_rate: 40,
        mod_depth: 5,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: true,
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
        name: "a-2 echo slow attack",
        subtitle: "1983 manual #2: 300 ms, FB 55, OUT 45, FLT, MOD off.",
        file_stem: "A2_Echo_Slow_Attack",
        delay_time_ms: 300.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 55,
        delay_out: 45,
        mod_rate: 0,
        mod_depth: 0,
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
        slot: "A-3",
        category: PresetCategory::Factory1983,
        name: "a-3 weak echo",
        subtitle: "1983 manual #3: 160 ms, FB 55, OUT 10, FLT, MOD 34/12.",
        file_stem: "A3_Weak_Echo",
        delay_time_ms: 160.0,
        tempo_sync: false,
        sync_division: SyncDivision::Eighth,
        feedback: 55,
        delay_out: 10,
        mod_rate: 34,
        mod_depth: 12,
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
        slot: "A-4",
        category: PresetCategory::Factory1983,
        name: "a-4 doubling",
        subtitle: "1983 manual #4: 70 ms, FB 12, OUT 50, DLY-INV + FB-INV.",
        file_stem: "A4_Doubling",
        delay_time_ms: 70.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 12,
        delay_out: 50,
        mod_rate: 68,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: true,
        mod_on: true,
        feedback_phase: true,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "B-1",
        category: PresetCategory::Factory1983,
        name: "b-1 chorus 1",
        subtitle: "1983 manual #5: 26 ms, FB 0, OUT 60, FLT, DLY-INV, MOD 40/99.",
        file_stem: "B1_Chorus_1",
        delay_time_ms: 26.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 0,
        delay_out: 60,
        mod_rate: 40,
        mod_depth: 99,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: true,
        mod_on: true,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "B-2",
        category: PresetCategory::Factory1983,
        name: "b-2 chorus 2",
        subtitle: "1983 manual #6: 25 ms (TIME x2), FB 40, OUT 60, FLT, DLY/FB-INV, MOD 75/30.",
        file_stem: "B2_Chorus_2",
        delay_time_ms: 12.5,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 40,
        delay_out: 60,
        mod_rate: 75,
        mod_depth: 30,
        input_att_db: 0.0,
        filter: true,
        time_x2: true,
        delay_phase: true,
        mod_on: true,
        feedback_phase: true,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "B-3",
        category: PresetCategory::Factory1983,
        name: "b-3 flanger",
        subtitle: "1983 manual #7: 2.5 ms, FB 68, OUT 60, FLT, DLY/FB-INV, MOD 35/99.",
        file_stem: "B3_Flanger",
        delay_time_ms: 2.5,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 68,
        delay_out: 60,
        mod_rate: 35,
        mod_depth: 99,
        input_att_db: 0.0,
        filter: true,
        time_x2: false,
        delay_phase: true,
        mod_on: true,
        feedback_phase: true,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "B-4",
        category: PresetCategory::Factory1983,
        name: "b-4 sound on sound",
        subtitle: "1983 manual #8: 3000 ms (TIME x2), FB 0, OUT 45, MOD on, depth 00.",
        file_stem: "B4_Single_Delay_SOS",
        delay_time_ms: 1500.0,
        tempo_sync: false,
        sync_division: SyncDivision::Whole,
        feedback: 0,
        delay_out: 45,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
        time_x2: true,
        delay_phase: false,
        mod_on: true,
        feedback_phase: true,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    // =========================================================================
    // 2. CLASSIC DELAYS (SDE-3000-compatible controls only; extra effects omitted)
    // =========================================================================
    FactoryMemory {
        slot: "REF-1",
        category: PresetCategory::BlackBoxReference,
        name: "vintage mono",
        subtitle: "500 ms, FB 45, mono delay.",
        file_stem: "Reference_Vintage_Mono",
        delay_time_ms: 500.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 45,
        delay_out: 60,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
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
        slot: "REF-2",
        category: PresetCategory::BlackBoxReference,
        name: "vintage stereo",
        subtitle: "500 ms, FB 45, dual stereo offset 79 ms.",
        file_stem: "Reference_Vintage_Stereo",
        delay_time_ms: 500.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 45,
        delay_out: 60,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: false,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 79.0,
    },
    FactoryMemory {
        slot: "REF-3",
        category: PresetCategory::BlackBoxReference,
        name: "mono space echo",
        subtitle: "283 ms, FB 48, mono echo.",
        file_stem: "Reference_Mono_Space_283",
        delay_time_ms: 283.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 48,
        delay_out: 60,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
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
        slot: "REF-4",
        category: PresetCategory::BlackBoxReference,
        name: "stereo space echo",
        subtitle: "283 ms, FB 48, dual stereo offset 68 ms.",
        file_stem: "Reference_Stereo_Space_283",
        delay_time_ms: 283.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 48,
        delay_out: 60,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: false,
        mod_on: false,
        feedback_phase: false,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::DualStereoInvCv,
        stereo_offset_ms: 68.0,
    },
    FactoryMemory {
        slot: "REF-5",
        category: PresetCategory::BlackBoxReference,
        name: "slapback delay 01",
        subtitle: "97 ms, FB 0, mono slapback.",
        file_stem: "Reference_Slapback_97",
        delay_time_ms: 97.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 0,
        delay_out: 60,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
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
        slot: "REF-6",
        category: PresetCategory::BlackBoxReference,
        name: "slapback delay 02",
        subtitle: "107 ms, FB 0, mono slapback.",
        file_stem: "Reference_Slapback_107",
        delay_time_ms: 107.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 0,
        delay_out: 60,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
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
    // =========================================================================
    // 3. ARTIST LEGACY (From Yoshi Ikegami interviews & discrete phase design)
    // =========================================================================
    FactoryMemory {
        slot: "Y-1",
        category: PresetCategory::ArtistLegacy,
        name: "dual stereo vai",
        subtitle: "1985 twin SDE-3000 lead rig: TIME x2, FILTER, subtle MOD 03.",
        file_stem: "Dual_Stereo_Vai",
        delay_time_ms: 385.0,
        tempo_sync: false,
        sync_division: SyncDivision::Quarter,
        feedback: 42,
        delay_out: 60,
        mod_rate: 26,
        mod_depth: 3,
        input_att_db: 0.0,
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
        slot: "Y-2",
        category: PresetCategory::ArtistLegacy,
        name: "fusion stereo metheny",
        subtitle: "Wide 16/28 ms dual-unit fusion chorus/echo halo.",
        file_stem: "Fusion_Stereo_Metheny",
        delay_time_ms: 16.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 10,
        delay_out: 58,
        mod_rate: 18,
        mod_depth: 38,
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
        stereo_offset_ms: 12.0,
    },
    FactoryMemory {
        slot: "Y-3",
        category: PresetCategory::ArtistLegacy,
        name: "micro chorus carlton",
        subtitle: "Clean 14/23 ms studio guitar widener with FILTER.",
        file_stem: "Micro_Chorus_Carlton",
        delay_time_ms: 14.0,
        tempo_sync: false,
        sync_division: SyncDivision::Sixteenth,
        feedback: 8,
        delay_out: 54,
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
        slot: "Y-4",
        category: PresetCategory::ArtistLegacy,
        name: "analog phase flange",
        subtitle: "TR43/TR78 discrete phase inverters in rich jet comb.",
        file_stem: "Analog_Phase_Flange",
        delay_time_ms: 3.6,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 72,
        delay_out: 60,
        mod_rate: 16,
        mod_depth: 76,
        input_att_db: 0.0,
        filter: false,
        time_x2: false,
        delay_phase: true,
        mod_on: true,
        feedback_phase: true,
        hold: false,
        unigain: UnigainLevel::Plus4dBm,
        time_expand: 1.0,
        output_mode: OutputRouting::Mixed,
        stereo_offset_ms: 0.0,
    },
    FactoryMemory {
        slot: "Y-5",
        category: PresetCategory::ArtistLegacy,
        name: "night 252",
        subtitle: "Reported 252 ms lead setting. Unreported switches assumed off.",
        file_stem: "Night_252",
        delay_time_ms: 252.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 17,
        delay_out: 99,
        mod_rate: 0,
        mod_depth: 0,
        input_att_db: 0.0,
        filter: false,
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
        slot: "Y-6",
        category: PresetCategory::ArtistLegacy,
        name: "sustain 1500",
        subtitle: "Sound-on-sound study. 1500 ms with a modeled 25 second decay.",
        file_stem: "Sustain_1500",
        delay_time_ms: 1500.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 58,
        delay_out: 48,
        mod_rate: 0,
        mod_depth: 0,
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
        slot: "D-1",
        category: PresetCategory::DualRack,
        name: "twin 400 800",
        subtitle: "Long right return with opposing clock modulation.",
        file_stem: "Twin_400_800",
        delay_time_ms: 400.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 36,
        delay_out: 36,
        mod_rate: 22,
        mod_depth: 2,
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
        stereo_offset_ms: 400.0,
    },
    FactoryMemory {
        slot: "D-2",
        category: PresetCategory::DualRack,
        name: "wide doubler",
        subtitle: "Short stereo spread with opposing pitch motion.",
        file_stem: "Wide_Doubler",
        delay_time_ms: 14.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 6,
        delay_out: 44,
        mod_rate: 38,
        mod_depth: 26,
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
        slot: "X-1",
        category: PresetCategory::Experimental,
        name: "slow orbit",
        subtitle: "Full-depth clock sweep from the second test video.",
        file_stem: "Slow_Orbit",
        delay_time_ms: 120.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 0,
        delay_out: 60,
        mod_rate: 12,
        mod_depth: 99,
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
        slot: "X-2",
        category: PresetCategory::Experimental,
        name: "dark recirculation",
        subtitle: "Narrow bandwidth and repeated loop filtering below unity.",
        file_stem: "Dark_Recirculation",
        delay_time_ms: 265.0,
        tempo_sync: false,
        sync_division: SyncDivision::ThirtySecond,
        feedback: 72,
        delay_out: 30,
        mod_rate: 9,
        mod_depth: 3,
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
    recall(ctx, mem, false);
}

/// A hardware channel key recalls only the panel (manual p. 10). Leave
/// analog levels, rear controls and plugin routing at their current positions.
pub(crate) fn recall_panel(ctx: &PluginContext<DelaylandParams>, slot: usize) {
    let (mem, _) = ctx.params().panel_memory(slot);
    recall(ctx, &mem, true);
}

fn recall(ctx: &PluginContext<DelaylandParams>, mem: &FactoryMemory, panel_only: bool) {
    let p = ctx.params();
    let infos = p.param_infos();
    let set_norm = |id: u32, plain: f64| {
        if let Some(info) = infos.iter().find(|i| i.id == id) {
            ctx.automate(id, info.range.normalize(plain));
        }
    };

    set_norm(p.delay_time_ms.id(), mem.delay_time_ms);
    set_norm(p.tempo_sync.id(), if mem.tempo_sync { 1.0 } else { 0.0 });
    set_norm(p.feedback.id(), mem.feedback as f64);
    set_norm(p.delay_out.id(), mem.delay_out as f64);
    set_norm(p.mod_rate.id(), mem.mod_rate as f64);
    set_norm(p.mod_depth.id(), mem.mod_depth as f64);
    set_norm(p.filter.id(), if mem.filter { 1.0 } else { 0.0 });
    set_norm(p.time_x2.id(), if mem.time_x2 { 1.0 } else { 0.0 });
    set_norm(p.delay_phase.id(), if mem.delay_phase { 1.0 } else { 0.0 });
    set_norm(p.mod_on.id(), if mem.mod_on { 1.0 } else { 0.0 });
    set_norm(
        p.feedback_phase.id(),
        if mem.feedback_phase { 1.0 } else { 0.0 },
    );
    if panel_only {
        return;
    }
    set_norm(p.sync_division.id(), mem.sync_division.to_index() as f64);
    set_norm(p.input_att_db.id(), mem.input_att_db);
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
