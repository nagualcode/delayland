//! Mandatory quality-gate suite plus black-box proxy and circuit verification tests.

use std::fs;
use std::path::Path;
use std::time::Duration;

use truce::prelude::*;
use truce_core::config::AudioConfig;
use truce_core::events::{Event, EventBody, EventList, TransportInfo};
use truce_core::export::PluginExport;
use truce_core::plugin::PluginRuntime;
use truce_core::process::ProcessContext;
use truce_core::rt;
use truce_test::{InputSource, assertions, driver};

use crate::Plugin;
use crate::dsp::channel::{
    ChannelParams, Sde3000Channel, delay_out_panel_to_gain, feedback_panel_to_gain,
};
use crate::dsp::emphasis::EmphasisAndFilter;
use crate::dsp::oversample::{Downsampler2x, Upsampler2x};
use crate::dsp::vco_lfo::{NOMINAL_FS_X1, VcoLfo};
use crate::dsp::{DelaylandDsp, StereoMode};
use crate::factory::apply_memory_direct;
use crate::params::{DelaylandParams, OutputRouting, UnigainLevel};

// ============================================================================
// 1. Metadata, Buses, Editor, Parameters, and State Resilience
// ============================================================================

#[test]
fn info_and_buses_are_valid() {
    truce_test::assert_valid_info::<Plugin>();
    truce_test::assert_au_type_codes_ascii::<Plugin>();
    truce_test::assert_fourcc_roundtrip::<Plugin>();
    truce_test::assert_bus_config_effect::<Plugin>();
    truce_test::assert_has_editor::<Plugin>();
    truce_test::assert_param_defaults_match::<Plugin>();
    truce_test::assert_param_normalized_roundtrip::<Plugin>();
    truce_test::assert_no_duplicate_param_ids::<Plugin>();
}

#[test]
fn state_round_trips_and_survives_garbage() {
    truce_test::assert_state_round_trip::<Plugin>();
    truce_test::assert_corrupt_state_no_crash::<Plugin>();
    truce_test::assert_empty_state_no_crash::<Plugin>();
}

// ============================================================================
// 2. Silence, MIDI CC 120 (All Sound Off), RT-Paranoid Allocation Discipline
// ============================================================================

#[test]
fn untouched_it_is_quiet() {
    let result = driver!(Plugin)
        .sample_rate(48_000.0)
        .duration(Duration::from_millis(500))
        .input(InputSource::Silence)
        .run();
    assertions::assert_no_nans(&result);
    assertions::assert_silence(&result);
}

#[test]
fn all_sound_off_is_at_once() {
    let mut plugin = Plugin::create();
    plugin.init();
    plugin.reset(&AudioConfig::new(48_000.0, 256));

    // Push into maximum self-oscillation (FEEDBACK = 99) + HOLD + short delay
    let params = plugin.params_arc();
    params.delay_time_ms.set_value(20.0);
    params.feedback.set_value(99);
    params.delay_out.set_value(80);
    params.output_mode.set_value(OutputRouting::DelayOnly);

    let transport = TransportInfo::default();
    let mut out_events = EventList::with_capacity(16);
    let empty_events = EventList::with_capacity(4);

    let mut in_l = vec![0.0f32; 256];
    let mut in_r = vec![0.0f32; 256];
    let mut out_l = vec![0.0f32; 256];
    let mut out_r = vec![0.0f32; 256];

    // Excite runaway self-oscillation with a short burst
    for b in 0..40 {
        for i in 0..256 {
            let s = if b == 0 && i < 64 { 0.45 } else { 0.0 };
            in_l[i] = s;
            in_r[i] = s;
        }
        let ins = [&in_l[..], &in_r[..]];
        let mut outs = [&mut out_l[..], &mut out_r[..]];
        let mut buf = truce_core::buffer::AudioBuffer::from_slices_checked(&ins, &mut outs, 256);
        let mut ctx = ProcessContext::new(&transport, 48_000.0, 256, &mut out_events);
        plugin.process(&mut buf, &empty_events, &mut ctx);
    }

    let peak_before = out_l
        .iter()
        .chain(out_r.iter())
        .map(|s| s.abs())
        .fold(0.0f32, f32::max);
    assert!(
        peak_before > 0.1,
        "expected loud FEEDBACK=99 self-oscillation before CC 120, got {peak_before}"
    );

    // Send MIDI CC 120 (All Sound Off) at sample 0 with zero input
    in_l.fill(0.0);
    in_r.fill(0.0);
    let mut cc120 = EventList::with_capacity(4);
    cc120.push(Event::new(
        0,
        EventBody::ControlChange {
            group: 0,
            channel: 0,
            cc: 120,
            value: 0,
        },
    ));
    {
        let ins = [&in_l[..], &in_r[..]];
        let mut outs = [&mut out_l[..], &mut out_r[..]];
        let mut buf = truce_core::buffer::AudioBuffer::from_slices_checked(&ins, &mut outs, 256);
        let mut ctx = ProcessContext::new(&transport, 48_000.0, 256, &mut out_events);
        plugin.process(&mut buf, &cc120, &mut ctx);
    }

    let peak_after = out_l
        .iter()
        .chain(out_r.iter())
        .map(|s| s.abs())
        .fold(0.0f32, f32::max);
    assert!(
        peak_after < 1.0e-4,
        "CC 120 All Sound Off must silence runaway feedback immediately, got {peak_after}"
    );
}

#[test]
fn process_is_allocation_free() {
    #[cfg(feature = "rt-paranoid")]
    assert!(
        rt::is_active(),
        "rt-paranoid feature is enabled but RtCheckAlloc is not active!"
    );

    let mut plugin = Plugin::create();
    plugin.init();
    plugin.reset(&AudioConfig::new(48_000.0, 256));

    let params = plugin.params_arc();
    let transport = TransportInfo::default();
    let mut out_events = EventList::with_capacity(16);
    let empty_events = EventList::with_capacity(4);

    let mut in_l = vec![0.0f32; 256];
    let mut in_r = vec![0.0f32; 256];
    let mut out_l = vec![0.0f32; 256];
    let mut out_r = vec![0.0f32; 256];
    for i in 0..256 {
        let s = (i as f32 * 0.08).sin() * 0.3;
        in_l[i] = s;
        in_r[i] = s;
    }

    let (_, violations) = rt::audit(|| {
        let _rt = rt::RtSection::enter();
        for block in 0..16 {
            // Exercise switch & mode toggles right inside the RT audio audit!
            params.filter.set_value(block % 2 == 1);
            params.time_x2.set_value(block % 4 >= 2);
            params.hold.set_value(block == 8 || block == 9);
            params.delay_phase.set_value(block % 3 == 0);
            params.feedback_phase.set_value(block % 5 == 0);
            params.output_mode.set_value(match block % 3 {
                0 => OutputRouting::Mixed,
                1 => OutputRouting::DelayOnly,
                _ => OutputRouting::DualStereoInvCv,
            });
            params.delay_time_ms.set_value(20.0 + (block as f64) * 55.0);

            let ins = [&in_l[..], &in_r[..]];
            let mut outs = [&mut out_l[..], &mut out_r[..]];
            let mut buf =
                truce_core::buffer::AudioBuffer::from_slices_checked(&ins, &mut outs, 256);
            let mut ctx = ProcessContext::new(&transport, 48_000.0, 256, &mut out_events);
            let _ = plugin.process(&mut buf, &empty_events, &mut ctx);
        }
    });

    assert_eq!(
        violations, 0,
        "process() incurred {violations} RT allocations/locks!"
    );
}

#[cfg(feature = "rt-paranoid")]
#[test]
fn the_rt_checker_catches_an_allocation() {
    assert!(rt::is_active());
    let (_, violations) = rt::audit(|| {
        let _rt = rt::RtSection::enter();
        let v: Vec<u8> = Vec::with_capacity(2048);
        std::hint::black_box(v.as_ptr());
    });
    assert!(
        violations >= 1,
        "negative control failed: rt::audit did not detect intentional heap allocation!"
    );
}

// ============================================================================
// 3. Host Poisoning, Switch Safety, Extremes, Presets, and Idle Sleep
// ============================================================================

#[test]
fn a_bad_sample_from_the_host_does_not_silence_the_plugin() {
    let mut plugin = Plugin::create();
    plugin.init();
    plugin.reset(&AudioConfig::new(48_000.0, 256));
    let params = plugin.params_arc();
    params.delay_time_ms.set_value(15.0);
    params.feedback.set_value(55);
    params.delay_out.set_value(60);
    params.filter.set_value(true);

    let transport = TransportInfo::default();
    let mut out_events = EventList::with_capacity(16);
    let empty_events = EventList::with_capacity(4);

    let mut in_l = vec![0.0f32; 256];
    let mut in_r = vec![0.0f32; 256];
    let mut out_l = vec![0.0f32; 256];
    let mut out_r = vec![0.0f32; 256];

    // Block 0: poison input with NaN, +Inf, -Inf, subnormal
    in_l[0] = f32::NAN;
    in_l[1] = f32::INFINITY;
    in_l[2] = f32::NEG_INFINITY;
    in_l[3] = 1.0e-42;
    in_r[0] = f32::NEG_INFINITY;
    in_r[1] = f32::NAN;

    {
        let ins = [&in_l[..], &in_r[..]];
        let mut outs = [&mut out_l[..], &mut out_r[..]];
        let mut buf = truce_core::buffer::AudioBuffer::from_slices_checked(&ins, &mut outs, 256);
        let mut ctx = ProcessContext::new(&transport, 48_000.0, 256, &mut out_events);
        plugin.process(&mut buf, &empty_events, &mut ctx);
    }

    assert!(
        out_l.iter().chain(out_r.iter()).all(|s| s.is_finite()),
        "NaN/Inf leaked out of process()!"
    );

    // Next blocks: clean sine wave must come through cleanly and audibly!
    let mut recovered_peak = 0.0f32;
    for b in 0..8 {
        for i in 0..256 {
            let t = (b * 256 + i) as f32 / 48_000.0;
            let s = (core::f32::consts::TAU * 440.0 * t).sin() * 0.25;
            in_l[i] = s;
            in_r[i] = s;
        }
        let ins = [&in_l[..], &in_r[..]];
        let mut outs = [&mut out_l[..], &mut out_r[..]];
        let mut buf = truce_core::buffer::AudioBuffer::from_slices_checked(&ins, &mut outs, 256);
        let mut ctx = ProcessContext::new(&transport, 48_000.0, 256, &mut out_events);
        plugin.process(&mut buf, &empty_events, &mut ctx);
        assert!(out_l.iter().chain(out_r.iter()).all(|s| s.is_finite()));
        for &s in out_l.iter().chain(out_r.iter()) {
            recovered_peak = recovered_peak.max(s.abs());
        }
    }
    assert!(
        recovered_peak > 0.1,
        "plugin remained silent after NaN input! peak={recovered_peak}"
    );
}

#[test]
fn switch_toggles_never_cost_the_sound() {
    let mut dsp = DelaylandDsp::new(48_000.0);
    let mut base = ChannelParams {
        delay_time_ms: 40.0,
        feedback: 45.0,
        delay_out: 60.0,
        mod_rate: 25.0,
        mod_depth: 35.0,
        input_att_db: 0.0,
        unigain_minus20: false,
        filter_on: false,
        time_x2: false,
        delay_phase_inv: false,
        mod_on: true,
        invert_cv: false,
        feedback_phase_inv: false,
        hold: false,
        time_expand: 1.0,
        reference_block: None,
        delay_only: false,
    };
    dsp.snap_controls(&base, 10.0, false);

    // Run 1.5 seconds of continuous audio while flipping every single switch
    let sr = 48_000.0;
    let total = 72_000;
    let mut max_peak = 0.0f32;
    let mut window_energy = 0.0f64;

    for i in 0..total {
        let s = (core::f64::consts::TAU * 330.0 * (i as f64) / sr).sin() as f32 * 0.25;
        let phase = i / 6_000;
        base.filter_on = phase % 2 == 1;
        base.time_x2 = (phase / 2) % 2 == 1;
        base.delay_phase_inv = phase == 4 || phase == 5;
        base.feedback_phase_inv = phase == 6 || phase == 7;
        base.mod_on = phase != 8;
        base.hold = phase == 9;
        let bypass = phase == 10;
        let mode = match phase % 3 {
            0 => StereoMode::Mixed,
            1 => StereoMode::DelayOnly,
            _ => StereoMode::DualStereoInvCv,
        };

        let (l, r) = dsp.process_frame(s, s, &base, mode, 10.0, bypass, true);
        assert!(l.is_finite() && r.is_finite(), "non-finite sample at i={i}");
        max_peak = max_peak.max(l.abs()).max(r.abs());

        if i >= 6_000 {
            window_energy += f64::from(l * l + r * r);
        }
    }

    assert!(
        max_peak < 6.0,
        "switch toggle caused spike: peak={max_peak}"
    );
    assert!(
        window_energy > 100.0,
        "switch toggles silenced audio: energy={window_energy}"
    );
}

#[test]
fn extreme_settings_stay_finite_and_bounded() {
    for &sr in &[44_100.0, 48_000.0, 96_000.0] {
        let mut dsp = DelaylandDsp::new(sr);
        let p = ChannelParams {
            delay_time_ms: 1500.0,
            feedback: 99.0,
            delay_out: 99.0,
            mod_rate: 99.0,
            mod_depth: 99.0,
            input_att_db: 6.0,
            unigain_minus20: true,
            filter_on: false,
            time_x2: true,
            delay_phase_inv: true,
            mod_on: true,
            invert_cv: false,
            feedback_phase_inv: true,
            hold: false,
            time_expand: 1.5,
            reference_block: None,
            delay_only: false,
        };
        dsp.snap_controls(&p, 50.0, false);

        let frames = (sr * 1.0) as usize;
        let mut peak = 0.0f32;
        for i in 0..frames {
            let s = (core::f64::consts::TAU * 1000.0 * (i as f64) / sr).sin() as f32 * 0.9;
            let (l, r) =
                dsp.process_frame(s, s, &p, StereoMode::DualStereoInvCv, 50.0, false, true);
            assert!(
                l.is_finite() && r.is_finite(),
                "non-finite at sr={sr}, i={i}"
            );
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert!(
            peak < 8.0,
            "extreme runaway exceeded safety bound at sr={sr}: peak={peak}"
        );
    }
}

#[test]
fn every_preset_parses_sounds_and_stays_bounded() {
    use crate::factory::FACTORY_PRESETS;

    // 1. Verify all 28 built-in presets (hardware slots, proxy translations, and studio presets)
    for mem in &FACTORY_PRESETS {
        let params = DelaylandParams::default();
        apply_memory_direct(&params, mem);
        let ch = params.snapshot_channel_with_bpm(120.0);
        let mode = params.output_mode.value().to_dsp();
        let off = f64::from(params.stereo_offset_ms.value());
        let mut dsp = DelaylandDsp::new(48_000.0);
        dsp.snap_controls(&ch, off, false);

        let mut peak = 0.0f32;
        for i in 0..24_000 {
            let s = if i < 400 {
                (i as f32 * 0.05).sin() * 0.35
            } else {
                0.0
            };
            let (l, r) = dsp.process_frame(s, s, &ch, mode, off, false, true);
            assert!(l.is_finite() && r.is_finite(), "NaN in preset {}", mem.slot);
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert!(
            peak > 0.05 && peak < 6.0,
            "preset {} ({}) unexpected peak={peak}",
            mem.slot,
            mem.name
        );
    }

    // 2. Verify every .preset file on disk is pure ASCII, has UUID, valid param keys, and sounds
    let preset_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
    let mut files = Vec::new();
    for entry in fs::read_dir(&preset_root).expect("read presets dir") {
        let cat = entry.expect("cat entry").path();
        if cat.is_dir() {
            for f in fs::read_dir(&cat).expect("read category") {
                let p = f.expect("preset entry").path();
                if p.extension().and_then(|e| e.to_str()) == Some("preset") {
                    files.push(p);
                }
            }
        }
    }
    assert!(
        files.len() >= 28,
        "expected >= 28 preset files, found {}",
        files.len()
    );

    let valid_fields = [
        "delay_time_ms",
        "tempo_sync",
        "sync_division",
        "feedback",
        "delay_out",
        "mod_rate",
        "mod_depth",
        "input_att_db",
        "filter",
        "time_x2",
        "delay_phase",
        "mod_on",
        "feedback_phase",
        "hold",
        "unigain",
        "time_expand",
        "output_mode",
        "stereo_offset_ms",
        "vintage_reference",
        "bypass",
    ];

    for path in files {
        let fname = path.file_name().unwrap().to_str().unwrap();
        assert!(
            fname.is_ascii(),
            "preset filename must be pure ASCII: {fname}"
        );
        let body = fs::read_to_string(&path).expect("read preset");
        assert!(body.contains("uuid = "), "{fname} missing uuid");
        assert!(body.contains("[params]"), "{fname} missing [params]");

        let mut in_params = false;
        let params = DelaylandParams::default();
        for line in body.lines() {
            let trimmed = line.trim();
            if trimmed == "[params]" {
                in_params = true;
                continue;
            }
            if !in_params || trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let (k, v) = trimmed.split_once('=').expect("key = value");
            let k = k.trim();
            let v = v.trim();
            assert!(
                valid_fields.contains(&k),
                "{fname} references unknown param field `{k}`"
            );
            match k {
                "delay_time_ms" => params.delay_time_ms.set_value(v.parse().unwrap()),
                "tempo_sync" => params.tempo_sync.set_value(v.parse().unwrap()),
                "sync_division" => params.sync_division.set_index(v.parse().unwrap()),
                "feedback" => params.feedback.set_value(v.parse().unwrap()),
                "delay_out" => params.delay_out.set_value(v.parse().unwrap()),
                "mod_rate" => params.mod_rate.set_value(v.parse().unwrap()),
                "mod_depth" => params.mod_depth.set_value(v.parse().unwrap()),
                "input_att_db" => params.input_att_db.set_value(v.parse().unwrap()),
                "filter" => params.filter.set_value(v.parse().unwrap()),
                "time_x2" => params.time_x2.set_value(v.parse().unwrap()),
                "delay_phase" => params.delay_phase.set_value(v.parse().unwrap()),
                "mod_on" => params.mod_on.set_value(v.parse().unwrap()),
                "feedback_phase" => params.feedback_phase.set_value(v.parse().unwrap()),
                "hold" => params.hold.set_value(v.parse().unwrap()),
                "unigain" => params.unigain.set_index(v.parse().unwrap()),
                "time_expand" => params.time_expand.set_value(v.parse().unwrap()),
                "output_mode" => params.output_mode.set_index(v.parse().unwrap()),
                "stereo_offset_ms" => params.stereo_offset_ms.set_value(v.parse().unwrap()),
                "vintage_reference" => params.vintage_reference.set_value(v.parse().unwrap()),
                "bypass" => params.bypass.set_value(v.parse().unwrap()),
                _ => unreachable!(),
            }
        }

        let ch = params.snapshot_channel_with_bpm(120.0);
        let mode = params.output_mode.value().to_dsp();
        let off = f64::from(params.stereo_offset_ms.value());
        let mut dsp = DelaylandDsp::new(48_000.0);
        dsp.snap_controls(&ch, off, params.bypass.value());

        let mut peak = 0.0f32;
        for i in 0..32_000 {
            let s = if i < 600 {
                (i as f32 * 0.06).sin() * 0.35
            } else {
                0.0
            };
            let (l, r) = dsp.process_frame(s, s, &ch, mode, off, params.bypass.value(), true);
            assert!(l.is_finite() && r.is_finite(), "NaN in preset {fname}");
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert!(
            peak > 0.05 && peak < 6.0,
            "preset {fname} unexpected peak={peak}"
        );
    }
}

#[test]
fn black_box_presets_only_enable_sde_compatible_controls() {
    use crate::factory::{FACTORY_PRESETS, PresetCategory};

    let proxy: Vec<_> = FACTORY_PRESETS
        .iter()
        .filter(|mem| mem.category == PresetCategory::BlackBoxReference)
        .collect();
    assert_eq!(proxy.len(), 4);

    let expected = [
        ("REF-1", 500.0, 45),
        ("REF-2", 283.0, 48),
        ("REF-3", 97.0, 0),
        ("REF-4", 107.0, 0),
    ];
    for (mem, (slot, time_ms, feedback)) in proxy.iter().zip(expected) {
        assert_eq!(mem.slot, slot);
        assert_eq!(mem.delay_time_ms, time_ms);
        assert_eq!(mem.feedback, feedback);
        assert_eq!(mem.delay_out, 60);
        assert_eq!(mem.input_att_db, 0.0);
        assert!(!mem.tempo_sync);
        assert!(!mem.filter);
        assert!(!mem.time_x2);
        assert!(!mem.delay_phase);
        assert!(!mem.mod_on);
        assert!(!mem.feedback_phase);
        assert!(!mem.hold);
        assert_eq!(mem.time_expand, 1.0);
        assert_eq!(mem.stereo_offset_ms, 0.0);
    }
}

#[test]
fn sleeps_when_silent_and_wakes_on_input() {
    let mut dsp = DelaylandDsp::new(48_000.0);
    let p = ChannelParams {
        delay_time_ms: 40.0,
        feedback: 30.0,
        delay_out: 60.0,
        mod_rate: 20.0,
        mod_depth: 0.0,
        input_att_db: 0.0,
        unigain_minus20: false,
        filter_on: false,
        time_x2: false,
        delay_phase_inv: false,
        mod_on: false,
        invert_cv: false,
        feedback_phase_inv: false,
        hold: false,
        time_expand: 1.0,
        reference_block: None,
        delay_only: true,
    };
    dsp.snap_controls(&p, 0.0, false);

    // 1 second of silence should put both channels to sleep
    for _ in 0..48_000 {
        let _ = dsp.process_frame(0.0, 0.0, &p, StereoMode::DelayOnly, 0.0, false, true);
    }
    assert!(
        dsp.is_sleeping(),
        "expected idle sleep after 1 s of silence"
    );

    // Feed a short pulse -> must wake immediately and produce delayed output at ~40 ms!
    let mut delayed_peak = 0.0f32;
    for i in 0..4_800 {
        let s = if i < 64 { 0.4 } else { 0.0 };
        let (l, _) = dsp.process_frame(s, s, &p, StereoMode::DelayOnly, 0.0, false, true);
        if i > 1_500 {
            delayed_peak = delayed_peak.max(l.abs());
        }
    }
    assert!(!dsp.is_sleeping(), "must wake up on input");
    assert!(
        delayed_peak > 0.15,
        "woken delay did not output delayed echo! peak={delayed_peak}"
    );
}

// ============================================================================
// 4. White-Box Roland SDE-3000 Circuit & Studio Extension Verification Tests
// ============================================================================

#[test]
fn daw_tempo_sync_locks_to_host_bpm_and_divisions() {
    use crate::params::SyncDivision;

    let params = DelaylandParams::default();
    params.tempo_sync.set_value(true);
    params.sync_division.set_value(SyncDivision::EighthDotted);
    params.time_x2.set_value(false);
    params.time_expand.set_value(1.0);

    // 1/8 dotted at 120 BPM = 0.75 * 500 ms = 375.0 ms
    let ms_120 = params.effective_delay_ms_with_bpm(120.0);
    assert!(
        (ms_120 - 375.0).abs() < 0.01,
        "expected 375 ms, got {ms_120}"
    );

    // Engaging TIME x2 + VR8 x1.25 must preserve exact 375.0 ms heard echo!
    params.time_x2.set_value(true);
    params.time_expand.set_value(1.25);
    let ms_x2_vr8 = params.effective_delay_ms_with_bpm(120.0);
    assert!(
        (ms_x2_vr8 - 375.0).abs() < 0.01,
        "TIME x2 + VR8 must stay locked to 375 ms when synced, got {ms_x2_vr8}"
    );

    // Whole note at 90 BPM = 2666.67 ms (reachable in TIME x2!)
    params.sync_division.set_value(SyncDivision::Whole);
    params.time_expand.set_value(1.0);
    let ms_whole_90 = params.effective_delay_ms_with_bpm(90.0);
    assert!(
        (ms_whole_90 - 2666.6667).abs() < 0.5,
        "expected 2666.67 ms, got {ms_whole_90}"
    );

    // Verify real audio echo arrival time through Plugin::process at 150 BPM, 1/16 (100 ms = 4800 samples @ 48 kHz)
    let mut plugin = Plugin::create();
    plugin.init();
    plugin.reset(&AudioConfig::new(48_000.0, 256));
    let p = plugin.params_arc();
    p.tempo_sync.set_value(true);
    p.sync_division.set_value(SyncDivision::Sixteenth);
    p.time_x2.set_value(false);
    p.feedback.set_value(0);
    p.delay_out.set_value(60);
    p.mod_on.set_value(false);
    p.output_mode.set_value(OutputRouting::DelayOnly);

    let mut transport = TransportInfo::default();
    transport.tempo = 150.0; // 1/16 = 100.0 ms = 4800 samples @ 48 kHz
    let mut out_events = EventList::with_capacity(8);
    let empty_events = EventList::with_capacity(4);
    let mut in_l = vec![0.0f32; 256];
    let mut in_r = vec![0.0f32; 256];
    let mut out_l = vec![0.0f32; 256];
    let mut out_r = vec![0.0f32; 256];
    let mut full_out = Vec::with_capacity(6400);

    for b in 0..25 {
        in_l.fill(0.0);
        in_r.fill(0.0);
        if b == 0 {
            in_l[0] = 0.4;
            in_r[0] = 0.4;
        }
        let ins = [&in_l[..], &in_r[..]];
        let mut outs = [&mut out_l[..], &mut out_r[..]];
        let mut buf = truce_core::buffer::AudioBuffer::from_slices_checked(&ins, &mut outs, 256);
        let mut ctx = ProcessContext::new(&transport, 48_000.0, 256, &mut out_events);
        plugin.process(&mut buf, &empty_events, &mut ctx);
        full_out.extend_from_slice(&out_l);
    }

    let (peak_idx, peak_val) = full_out
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap();
    assert!(peak_val.abs() > 0.1, "synced echo missing: peak={peak_val}");
    // Allow ±120 samples (~2.5 ms) for 20-sample oversampler + LPF group delay
    assert!(
        (peak_idx as i64 - 4800).abs() < 120,
        "1/16 @ 150 BPM echo arrived at sample {peak_idx}, expected ~4800"
    );
}

#[test]
fn concretist_schemes_pass_wcag_contrast() {
    use crate::factory::PresetCategory;
    use crate::ui::look::{LightMode, Scheme, contrast_ratio, panel_planes, rgb};

    for cat in PresetCategory::ALL {
        let (stage_hex, neighbor_hex) = cat.stage_and_panel_hex();
        let stage = Scheme::of(rgb(stage_hex));
        assert!(
            contrast_ratio(stage.sobre, stage.fundo) >= 4.5,
            "stage sobre contrast too low for {:?}",
            cat
        );
        assert!(
            contrast_ratio(stage.fraco, stage.fundo) >= 4.5,
            "stage fraco contrast too low for {:?}",
            cat
        );

        for light in [LightMode::Papel, LightMode::Cor, LightMode::Noite] {
            let (topo, largo, base) = panel_planes(rgb(neighbor_hex), light);
            for (name, s) in [("topo", topo), ("largo", largo), ("base", base)] {
                let c_sobre = contrast_ratio(s.sobre, s.fundo);
                let c_fraco = contrast_ratio(s.fraco, s.fundo);
                assert!(
                    c_sobre >= 4.5,
                    "{cat:?}/{light:?}/{name} sobre contrast {c_sobre:.2} < 4.5"
                );
                assert!(
                    c_fraco >= 4.5,
                    "{cat:?}/{light:?}/{name} fraco contrast {c_fraco:.2} < 4.5"
                );
            }
        }
    }
}

#[test]
fn pre_and_de_emphasis_cancel_cleanly() {
    let sr = 96_000.0;
    let mut ef = EmphasisAndFilter::new(sr);
    ef.reset(sr, false);

    for &freq in &[50.0, 500.0, 2_567.0, 6_000.0, 10_610.0, 17_000.0] {
        ef.clear_state();
        let n = 8_000;
        let mut in_rms = 0.0;
        let mut out_rms = 0.0;
        for i in 0..n {
            let x = (core::f64::consts::TAU * freq * (i as f64) / sr).sin();
            let pre = ef.process_pre_emphasis(x);
            let y = ef.process_de_emphasis(pre);
            if i >= 2_000 {
                in_rms += x * x;
                out_rms += y * y;
            }
        }
        let db = 10.0 * (out_rms / in_rms).log10();
        assert!(
            db.abs() < 0.02,
            "Pre/De-emphasis did not cancel at {freq} Hz: error = {db:+.4} dB"
        );
    }
}

#[test]
fn filter_network_matches_schematic_shelves() {
    let sr = 96_000.0;
    let mut ef = EmphasisAndFilter::new(sr);
    ef.reset(sr, true);

    let measure_db = |freq: f64| -> f64 {
        let mut e = EmphasisAndFilter::new(sr);
        e.reset(sr, true);
        let n = 48_000;
        let mut in_sq = 0.0;
        let mut out_sq = 0.0;
        for i in 0..n {
            let x = (core::f64::consts::TAU * freq * (i as f64) / sr).sin();
            let hf = e.process_loop_hf_filter(x);
            let y = e.process_delay_out_lf_filter(hf);
            if i >= 24_000 {
                in_sq += x * x;
                out_sq += y * y;
            }
        }
        10.0 * (out_sq / in_sq).log10()
    };

    let db_20 = measure_db(20.0);
    let db_1k = measure_db(1_000.0);
    let db_15k = measure_db(15_000.0);

    assert!(
        (db_20 - (-7.1)).abs() < 0.6,
        "FILTER 20 Hz mismatch: got {db_20:.2} dB (expected ~-7.1 dB)"
    );
    assert!(
        db_1k.abs() < 0.35,
        "FILTER 1 kHz mismatch: got {db_1k:.2} dB (expected ~0.0 dB)"
    );
    assert!(
        (db_15k - (-7.7)).abs() < 0.8,
        "FILTER 15 kHz mismatch: got {db_15k:.2} dB (expected ~-7.7 dB)"
    );
}

#[test]
fn feedback_80_and_out_60_are_exact_unity() {
    assert!((feedback_panel_to_gain(80.0) - 1.0).abs() < 1.0e-9);
    assert!(feedback_panel_to_gain(90.0) > 1.1);
    assert_eq!(feedback_panel_to_gain(0.0), 0.0);

    assert!((delay_out_panel_to_gain(60.0) - 1.0).abs() < 1.0e-9);
    assert!(delay_out_panel_to_gain(99.0) > 1.9);
    assert_eq!(delay_out_panel_to_gain(0.0), 0.0);
}

#[test]
fn black_box_feedback_repeat_period_matches_na_delay3000() {
    use crate::factory::FACTORY_PRESETS;
    let params = DelaylandParams::default();
    apply_memory_direct(&params, &FACTORY_PRESETS[9]);
    let mut p = params.snapshot_channel();
    assert_eq!(p.reference_block, Some(128));
    p.delay_only = true;
    for block in [128, 512, 8192] {
        p.reference_block = Some(block);
        let mut channel = Sde3000Channel::new(48000., 0.);
        let output: Vec<_> = (0..48000)
            .map(|i| channel.process_sample(if i == 64 { 0.1 } else { 0. }, &p))
            .collect();
        let first = 64 + 13590;
        let second = first + 13583 + block;
        for index in [first, second] {
            assert!(output[index] < output[index - 1] && output[index] < output[index + 1]);
        }
        assert!((output[first] + 0.00757855).abs() < 0.0001);
        assert!((output[second] / output[first] - 0.485).abs() < 0.01);
        channel.clear_audio_memory();
        for _ in 0..48000 {
            assert_eq!(channel.process_sample(0., &p), 0.);
        }
    }
    apply_memory_direct(&params, &FACTORY_PRESETS[0]);
    assert_eq!(params.snapshot_channel().reference_block, None);
}

#[test]
fn black_box_vintage_tone_matches_proxy_sweep() {
    let params = DelaylandParams::default();
    apply_memory_direct(&params, &crate::factory::FACTORY_PRESETS[10]);
    let mut p = params.snapshot_channel();
    p.delay_only = true;
    for (hz, db) in [(1000., 0.), (4000., -4.13), (5000., -8.22), (8000., -23.27)] {
        let mut ch = Sde3000Channel::new(48000., 0.);
        let mut energy = 0.;
        for i in 0..12000 {
            let x = 0.1 * (core::f64::consts::TAU * hz * i as f64 / 48000.).sin();
            let y = ch.process_sample(x, &p);
            if i >= 7200 {
                energy += y * y;
            }
        }
        let gain = 10. * (energy / (4800. * 0.005 * 0.3952_f64.powi(2))).log10();
        assert!((gain - db).abs() < 0.3, "{hz} Hz: {gain} dB");
    }
}

#[test]
fn unipolar_modulation_only_shortens_delay() {
    let sr = 96_000.0;
    let mut vco = VcoLfo::new(sr, 0.0);
    let mut min_fs = f64::INFINITY;
    let mut max_fs = 0.0f64;

    for _ in 0..96_000 {
        let (fs, _) = vco.step(60.0, 99.0, true, false, false, 1.0, sr);
        min_fs = min_fs.min(fs);
        max_fs = max_fs.max(fs);
    }

    assert!(
        min_fs >= NOMINAL_FS_X1 * 0.998,
        "unipolar mod dipped below nominal VCO clock: min_fs={min_fs} vs {NOMINAL_FS_X1}"
    );
    assert!(
        max_fs > NOMINAL_FS_X1 * 1.45 && max_fs < NOMINAL_FS_X1 * 1.52,
        "expected ~1.5x max VCO sweep at DEPTH=99, got {:.3}x",
        max_fs / NOMINAL_FS_X1
    );
}

#[test]
fn hold_freezes_dram_and_loops_with_zero_input() {
    let mut ch = Sde3000Channel::new(48_000.0, 0.0);
    let mut p = ChannelParams {
        delay_time_ms: 50.0,
        feedback: 0.0,
        delay_out: 60.0,
        mod_rate: 0.0,
        mod_depth: 0.0,
        input_att_db: 0.0,
        unigain_minus20: false,
        filter_on: false,
        time_x2: false,
        delay_phase_inv: false,
        mod_on: false,
        invert_cv: false,
        feedback_phase_inv: false,
        hold: false,
        time_expand: 1.0,
        reference_block: None,
        delay_only: true,
    };
    ch.snap_controls(&p);

    for i in 0..2_880 {
        let s = (core::f64::consts::TAU * 440.0 * (i as f64) / 48_000.0).sin() * 0.35;
        let _ = ch.process_sample(s, &p);
    }

    p.hold = true;
    let mut late_peak = 0.0f64;
    for i in 0..24_000 {
        let y = ch.process_sample(0.0, &p);
        if i > 20_000 {
            late_peak = late_peak.max(y.abs());
        }
    }
    assert!(
        late_peak > 0.2,
        "HOLD failed to sustain frozen DRAM loop after 10 cycles! peak={late_peak}"
    );
}

#[test]
fn oversampler_2x_unity_passband() {
    let mut up = Upsampler2x::new();
    let mut dn = Downsampler2x::new();
    let mut imp_out = Vec::with_capacity(64);
    for i in 0..64 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let [u0, u1] = up.process(x);
        imp_out.push(dn.process(u0, u1));
    }
    let dc_sum: f64 = imp_out.iter().sum();
    let (peak_idx, peak_val) = imp_out
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap();
    assert!(
        (dc_sum - 1.0).abs() < 1.0e-5,
        "2x oversampler DC gain error: {dc_sum}"
    );
    assert_eq!(peak_idx, 20, "expected exact 20-sample linear-phase delay");
    assert!(
        *peak_val > 0.85 && *peak_val <= 1.0,
        "expected sharp impulse peak near 0.90-0.96, got {peak_val}"
    );
    up.reset();
    dn.reset();
    let mut in_sq = 0.0;
    let mut out_sq = 0.0;
    for i in 0..4000 {
        let x = (core::f64::consts::TAU * 16_000.0 * (i as f64) / 48_000.0).sin();
        let [u0, u1] = up.process(x);
        let y = dn.process(u0, u1);
        if i >= 200 {
            in_sq += x * x;
            out_sq += y * y;
        }
    }
    let db_16k = 10.0 * (out_sq / in_sq).log10();
    assert!(
        db_16k.abs() < 0.05,
        "2x oversampler 16 kHz passband ripple too large: {db_16k:+.4} dB"
    );
}

#[test]
fn unigain_minus20_increases_headamp_drive() {
    let params_p4 = DelaylandParams::default();
    params_p4.unigain.set_value(UnigainLevel::Plus4dBm);
    let params_m20 = DelaylandParams::default();
    params_m20.unigain.set_value(UnigainLevel::Minus20dBm);

    let mut ch_p4 = Sde3000Channel::new(48_000.0, 0.0);
    let mut ch_m20 = Sde3000Channel::new(48_000.0, 0.0);
    let p4 = params_p4.snapshot_channel();
    let m20 = params_m20.snapshot_channel();
    ch_p4.snap_controls(&p4);
    ch_m20.snap_controls(&m20);

    let mut peak_p4 = 0.0f64;
    let mut peak_m20 = 0.0f64;
    for i in 0..400 {
        let s = (core::f64::consts::TAU * 500.0 * (i as f64) / 48_000.0).sin() * 0.05;
        peak_p4 = peak_p4.max(ch_p4.process_sample(s, &p4).abs());
        peak_m20 = peak_m20.max(ch_m20.process_sample(s, &m20).abs());
    }
    assert!(
        peak_m20 > peak_p4 * 4.0,
        "UNIGAIN -20 dBm should boost head-amp gain significantly: p4={peak_p4}, m20={peak_m20}"
    );
}

#[test]
#[ignore = "headless UI screenshot capture for visual inspection"]
fn render_ui_screenshot() {
    use crate::factory::FACTORY_PRESETS;
    use crate::ui::look::LightMode;
    use std::io::Write;

    let save_ppm = |path: &str, rgba: &[u8], w: u32, h: u32| {
        let mut file = std::io::BufWriter::new(std::fs::File::create(path).expect("create ppm"));
        write!(file, "P6\n{w} {h}\n255\n").expect("ppm header");
        for px in rgba.chunks_exact(4) {
            file.write_all(&px[..3]).expect("ppm rgb");
        }
        file.flush().expect("ppm flush");
    };

    let cases = [
        ("dub_ariwa", 8usize, LightMode::Papel, false), // Ariwa Mad Professor (SDE-3000 main, Papel, SYNC 1/8D)
        ("rock_evh", 13usize, LightMode::Noite, false), // EVH 5150 WDW (SDE-3000 main, Noite, Dual INV CV)
        ("preset_grid", 8usize, LightMode::Cor, true),  // On-demand 24-preset grid (Cor light)
    ];

    for (tag, idx, light, grid_open) in cases {
        let params = std::sync::Arc::new(DelaylandParams::default());
        apply_memory_direct(&params, &FACTORY_PRESETS[idx]);
        let mut editor = crate::ui::build_editor_for_state(params.clone(), idx, light, grid_open);
        let (rgba, w, h) = editor
            .screenshot(params)
            .expect("headless wgpu screenshot failed");
        let path = format!("/tmp/delayland_c_{tag}.ppm");
        save_ppm(&path, &rgba, w, h);
        println!("Saved {tag} ({w}x{h}) -> {path}");
    }

    // Classic hardware (active) UI
    for (tag, idx) in [("hw_a1", 0usize), ("hw_ariwa", 8usize)] {
        let params = std::sync::Arc::new(DelaylandParams::default());
        apply_memory_direct(&params, &FACTORY_PRESETS[idx]);
        let mut editor = crate::ui::build_editor(params.clone());
        let (rgba, w, h) = editor.screenshot(params).expect("hw screenshot failed");
        let path = format!("/tmp/delayland_c_{tag}.ppm");
        save_ppm(&path, &rgba, w, h);
        println!("Saved {tag} ({w}x{h}) -> {path}");
    }
}
