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

    // 1. Verify all built-in presets (hardware slots, proxy translations, and studio presets)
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
        files.len() == FACTORY_PRESETS.len(),
        "preset count differs from library, found {}",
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
    assert_eq!(proxy.len(), 6);

    let expected = [
        ("REF-1", 500.0, 45, 0.0),
        ("REF-2", 500.0, 45, 79.0),
        ("REF-3", 283.0, 48, 0.0),
        ("REF-4", 283.0, 48, 68.0),
        ("REF-5", 97.0, 0, 0.0),
        ("REF-6", 107.0, 0, 0.0),
    ];
    for (mem, (slot, time_ms, feedback, offset_ms)) in proxy.iter().zip(expected) {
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
        assert_eq!(mem.stereo_offset_ms, offset_ms);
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
fn elliptic_lc_lpf_matches_exact_2_to_1_x1_x2_ratio() {
    use crate::dsp::lpf::{Lpf1Block, Lpf2Block};

    let sr = 96_000.0;
    let measure_db = |freq_hz: f64, x2: bool| -> f64 {
        let mut lpf1 = Lpf1Block::new(sr);
        let mut lpf2 = Lpf2Block::new(sr);
        let x2_mix = if x2 { 1.0 } else { 0.0 };
        let mut energy = 0.0;
        let n = 8192;
        for i in 0..n {
            let x = 0.1 * (core::f64::consts::TAU * freq_hz * i as f64 / sr).sin();
            let y = lpf2.process(lpf1.process(x, x2_mix), x2_mix);
            if i >= n / 2 {
                energy += y * y;
            }
        }
        let rms = (energy / (n as f64 / 2.0)).sqrt();
        20.0 * (rms / (0.1 / core::f64::consts::SQRT_2)).log10()
    };

    // Passband flat at 1 kHz in both modes
    assert!(measure_db(1_000.0, false).abs() < 0.15);
    assert!(measure_db(1_000.0, true).abs() < 0.15);

    // Independent ×2 edge loss appears in both Gearspace filter states.
    let dip = measure_db(8_810., true);
    assert!(dip < measure_db(8_000., true) - 3.);
    assert!(dip < measure_db(9_500., true) - 0.5);

    // Gearspace is about -12 dB at 20/10 kHz including ~3 dB of ZOH loss.
    // Test the LC ladders separately here, including stopband rejection.
    let x1_20k = measure_db(20_000.0, false);
    let x2_10k = measure_db(10_000.0, true);
    assert!(measure_db(23_000.0, false) < -40.0);
    assert!(measure_db(11_500.0, true) < -40.0);
    assert!(
        (-13.0..-7.0).contains(&x1_20k),
        "expected x1 20 kHz near -10 dB, got {x1_20k:.2} dB"
    );
    assert!(
        (-13.0..-7.0).contains(&x2_10k),
        "expected x2 10 kHz near -10 dB, got {x2_10k:.2} dB"
    );
    assert!(
        (x1_20k - x2_10k).abs() < 2.5,
        "expected 2:1 symmetry between x1@20k ({x1_20k:.2}) and x2@10k ({x2_10k:.2})"
    );
}

#[test]
fn analog_phase_inverter_leaves_audible_hf_residual_when_summed_with_dry() {
    use crate::dsp::headamp::AnalogPhaseInverter;

    let sr = 96_000.0;
    let mut tr78 = AnalogPhaseInverter::new_delay_phase(sr);
    tr78.snap(true);

    // Sum normal + TR78 inverted at 5 kHz: ideal digital cancels to -inf dB,
    // while real discrete TR78 (C17=0.01uF, R227=680ohm -> 23.4 kHz pole) leaves ~-14 dB.
    let mut sum_sq = 0.0;
    let mut ref_sq = 0.0;
    let n = 4096;
    for i in 0..n {
        let x = 0.25 * (core::f64::consts::TAU * 5_000.0 * i as f64 / sr).sin();
        let inv = tr78.process(x, true);
        if i >= n / 2 {
            let s = x + inv;
            sum_sq += s * s;
            ref_sq += x * x;
        }
    }
    let residual_db = 10.0 * (sum_sq / ref_sq).log10();
    assert!(
        residual_db > -24.0 && residual_db < -12.0,
        "expected TR78 5 kHz sum residual around -21 dB (vs -inf digital), got {residual_db:.2} dB"
    );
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

    // Independent video check at TIME 263, DEPTH 43 (cW2VDLDs4Wc).
    let mut vco_mid = VcoLfo::new(sr, 0.0);
    let mut mid_max = 0.0f64;
    for _ in 0..96_000 {
        let (fs, _) = vco_mid.step(60.0, 43.0, true, false, false, 1.0, sr);
        mid_max = mid_max.max(fs);
    }
    let mid_ratio = mid_max / NOMINAL_FS_X1;
    assert!(
        (263.0 / mid_ratio - 224.0).abs() < 3.0,
        "expected about 224 ms minimum at DEPTH 43, got {mid_ratio:.4}x"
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

    // 1. Small signal (-34 dBFS = 0.02): true UNIGAIN maintains ~1:1 unity output
    //    while internal HeadAmp input peak is +24 dB (~15.85x) hotter (`[SCH p. 19]`)!
    let mut peak_p4 = 0.0f64;
    let mut peak_m20 = 0.0f64;
    for i in 0..400 {
        let s = (core::f64::consts::TAU * 500.0 * (i as f64) / 48_000.0).sin() * 0.02;
        peak_p4 = peak_p4.max(ch_p4.process_sample(s, &p4).abs());
        peak_m20 = peak_m20.max(ch_m20.process_sample(s, &m20).abs());
    }
    let ratio = peak_m20 / peak_p4;
    assert!(
        (ratio - 1.0).abs() < 0.06,
        "UNIGAIN -20 dBm should keep 1:1 unity gain on small signals: ratio={ratio:.4}"
    );
    assert!(
        ch_m20.last_input_peak > ch_p4.last_input_peak * 12.0,
        "UNIGAIN -20 dBm should drive internal headamp ~+24 dB hotter: p4={}, m20={}",
        ch_p4.last_input_peak,
        ch_m20.last_input_peak
    );
}

#[test]
#[ignore = "headless UI screenshot capture for visual inspection"]
fn render_ui_screenshot() {
    use crate::factory::FACTORY_PRESETS;
    use crate::ui::look::LightMode;
    use std::io::Write;

    let save_ppm = |path: &Path, rgba: &[u8], w: u32, h: u32| {
        let mut file = std::io::BufWriter::new(std::fs::File::create(path).expect("create ppm"));
        write!(file, "P6\n{w} {h}\n255\n").expect("ppm header");
        for px in rgba.chunks_exact(4) {
            file.write_all(&px[..3]).expect("ppm rgb");
        }
        file.flush().expect("ppm flush");
    };

    let cases = [
        ("factory_a1", 0usize, LightMode::Papel, false),
        ("classic_stereo", 9usize, LightMode::Noite, false),
        ("preset_grid", 8usize, LightMode::Cor, true),
    ];

    for (tag, idx, light, grid_open) in cases {
        let params = std::sync::Arc::new(DelaylandParams::default());
        apply_memory_direct(&params, &FACTORY_PRESETS[idx]);
        let mut editor = crate::ui::build_editor_for_state(params.clone(), idx, light, grid_open);
        let (rgba, w, h) = editor
            .screenshot(params)
            .expect("headless wgpu screenshot failed");
        let path = std::env::temp_dir().join(format!("delayland_c_{tag}.ppm"));
        save_ppm(&path, &rgba, w, h);
        println!("Saved {tag} ({w}x{h}) -> {}", path.display());
    }

    // Classic hardware (active) UI
    for (tag, idx) in [
        ("hw_a1", 0usize),
        ("hw_ariwa", 24usize),
        ("hw_grid", 0usize),
    ] {
        let params = std::sync::Arc::new(DelaylandParams::default());
        apply_memory_direct(&params, &FACTORY_PRESETS[idx]);
        let mut editor = crate::ui::hardware::rack_editor(params.clone(), tag == "hw_grid");
        let (rgba, w, h) = editor.screenshot(params).expect("hw screenshot failed");
        let path = std::env::temp_dir().join(format!("delayland_c_{tag}.ppm"));
        save_ppm(&path, &rgba, w, h);
        println!("Saved {tag} ({w}x{h}) -> {}", path.display());
    }
}

#[test]
fn measured_lamp_periods_and_free_running_clock() {
    for (rate, period) in [
        (9., 17.1),
        (12., 13.36),
        (22., 8.26),
        (38., 3.17),
        (45., 2.11),
        (87., 0.205),
    ] {
        assert!((VcoLfo::rate_to_hz(rate) * period - 1.).abs() < 0.01);
    }
    let mut dsp = DelaylandDsp::new(44100.);
    let mut p = DelaylandParams::default().snapshot_channel();
    p.delay_time_ms = 332.;
    p.mod_rate = 22.;
    p.mod_on = false;
    dsp.snap_controls(&p, 0., false);
    let mut prev = false;
    let mut flashes = vec![];
    for i in 0..(44100 * 5) {
        dsp.process_frame(0., 0., &p, StereoMode::Mixed, 0., false, true);
        if dsp.clock_lit() && !prev {
            flashes.push(i);
        }
        prev = dsp.clock_lit();
        if i == 44100 {
            assert!(dsp.rate_lit());
        }
    }
    assert!(!dsp.rate_lit());
    assert_eq!(flashes.len(), 16);
    assert!(
        flashes
            .windows(2)
            .all(|t| ((t[1] - t[0]) as f64 / 44.1 - 332.).abs() < 0.1)
    );
}

#[test]
fn hold_minimum_and_release_keep_the_original_phrase_in_phase() {
    let mut p = DelaylandParams::default().snapshot_channel();
    p.mod_on = false;
    p.feedback = 0.;
    p.delay_only = true;
    p.delay_time_ms = 9.9;
    p.time_x2 = true;
    assert!(!p.hold_available());
    p.delay_time_ms = 10.;
    assert!(p.hold_available());
    let mut ch = Sde3000Channel::new(48_000., 0.);
    ch.snap_controls(&p);
    for n in 0..4000 {
        ch.process_sample((n as f64 * 0.12).sin() * 0.2, &p);
    }
    p.hold = true;
    for _ in 0..1477 {
        ch.process_sample(0., &p);
    }
    let mut frozen = ch.clone();
    let mut released = p;
    released.hold = false;
    for _ in 0..930 {
        let y = ch.process_sample(0., &released);
        assert_eq!(y, frozen.process_sample(0., &p));
    }
}

#[test]
fn bypass_impulse_matches_reported_latency_at_every_rate() {
    for (sr, delay) in [
        (44100., 20),
        (48000., 20),
        (88200., 0),
        (96000., 0),
        (192000., 0),
    ] {
        let mut dsp = DelaylandDsp::new(sr);
        let p = DelaylandParams::default().snapshot_channel();
        dsp.snap_controls(&p, 0., true);
        assert_eq!(dsp.latency(), delay);
        for n in 0..64 {
            let input = if n == 0 { 0.25 } else { 0. };
            let (l, r) = dsp.process_frame(input, -input, &p, StereoMode::Mixed, 0., true, true);
            let want = if n == delay { 0.25 } else { 0. };
            assert!((l - want).abs() < 1e-6 && (r + want).abs() < 1e-6);
        }
    }
}

#[test]
fn power_discards_the_tail_but_bypass_keeps_it() {
    let ch = ChannelParams {
        delay_time_ms: 100.,
        feedback: 0.,
        delay_out: 60.,
        mod_on: false,
        ..DelaylandParams::default().snapshot_channel()
    };
    for power in [true, false] {
        let mut dsp = DelaylandDsp::new(48_000.);
        dsp.snap_controls(&ch, 0., false);
        let mut peak = 0.0_f32;
        for i in 0..7_000 {
            let off = (500..3_000).contains(&i);
            dsp.set_power(power || !off);
            let x = if i == 0 || i == 1_000 { 0.25 } else { 0. };
            let (y, _) =
                dsp.process_frame(x, x, &ch, StereoMode::DelayOnly, 0., off && power, false);
            if i == 1020 {
                assert_eq!(y, 0.25);
            }
            if i > 4_000 {
                peak = peak.max(y.abs());
            }
        }
        if power {
            assert!(peak > 0.01);
        } else {
            assert!(peak < 1e-5);
        }
    }
}

#[test]
fn tail_tracks_clock_feedback_and_hold() {
    let p = DelaylandParams::default();
    let mut ch = p.snapshot_channel();
    let frames = |c: &ChannelParams| crate::tail_estimate(&p, c, 48000.);
    let normal = frames(&ch);
    assert!((48000..240000).contains(&normal));
    ch.time_x2 = true;
    assert!(frames(&ch) > normal);
    ch.hold = true;
    assert_eq!(frames(&ch), u32::MAX);
    ch.hold = false;
    ch.feedback = 80.;
    assert_eq!(frames(&ch), u32::MAX);
}

#[test]
fn ganged_input_switch_does_not_jump_on_direct_path() {
    let mut ch = DelaylandParams::default().snapshot_channel();
    ch.delay_out = 0.;
    let mut unit = Sde3000Channel::new(48000., 0.);
    unit.snap_controls(&ch);
    for i in 0..16000 {
        ch.unigain_minus20 = (2000..10000).contains(&i);
        let x = 0.01 * (i as f64 * 0.13).sin();
        assert!(unit.process_sample(x, &ch).abs() < 0.012);
    }
}

#[test]
fn feedback_passes_follow_rm2_and_filter_loss() {
    let measure = |feedback, filter_on, frequency: f64| {
        let mut ch = DelaylandParams::default().snapshot_channel();
        ch.delay_only = true;
        ch.delay_time_ms = 100.;
        ch.delay_out = 60.;
        ch.feedback = feedback;
        ch.filter_on = filter_on;
        ch.mod_on = false;
        let mut unit = Sde3000Channel::new(48000., 0.);
        unit.snap_controls(&ch);
        let mut energy = [0.; 4];
        for i in 0..21600 {
            let x = if i < 960 {
                0.05 * (std::f64::consts::TAU * frequency * i as f64 / 48000.).sin()
            } else {
                0.
            };
            let y = unit.process_sample(x, &ch);
            if i >= 2400 {
                energy[(i - 2400) / 4800] += y * y;
            }
        }
        (energy[3] / energy[0]).powf(1. / 6.)
    };
    for fb in [35., 60., 75., 79., 80., 81.] {
        let gain = measure(fb, false, 1000.);
        println!("FB {fb} gain {gain:.4}");
        assert!((gain - feedback_panel_to_gain(fb)).abs() < 0.035);
    }
    assert!(measure(60., true, 8000.) < measure(60., false, 8000.) * 0.8);
    assert!(measure(60., true, 50.) < measure(60., false, 50.) * 0.95);
}

#[test]
fn regeneration_builds_then_releases_without_latching() {
    for sr in [44100., 48000., 96000.] {
        let mut p = DelaylandParams::default().snapshot_channel();
        p.feedback = 92.;
        p.delay_time_ms = 35.;
        p.delay_only = true;
        p.delay_phase_inv = false;
        p.delay_out = 60.;
        p.filter_on = false;
        p.mod_on = false;
        let mut unit = Sde3000Channel::new(sr, 0.);
        unit.snap_controls(&p);
        let mut energy = [0.; 3];
        for i in 0..3 * sr as usize {
            if i == sr as usize {
                p.feedback = 25.;
            }
            let x = if i < (sr * 0.01) as usize {
                0.08 * (std::f64::consts::TAU * 1000. * i as f64 / sr).sin()
            } else {
                0.
            };
            let y = unit.process_sample(x, &p);
            assert!(y.is_finite() && y.abs() < 2.);
            let t = i as f64 / sr;
            if t < 0.1 {
                energy[0] += y * y;
            }
            if (0.9..1.).contains(&t) {
                energy[1] += y * y;
            }
            if t >= 2.9 {
                energy[2] += y * y;
            }
        }
        assert!(energy[1] > energy[0] * 10.);
        assert!(energy[2] < 1e-8);
    }
}

#[test]
fn free_clock_wander_is_bounded_and_resettable() {
    let mut osc = VcoLfo::new(96000., 0.);
    let mut run = || {
        let mut last = 0.;
        for _ in 0..192000 {
            last = osc.step(12., 0., false, false, false, 1., 96000.).0 / NOMINAL_FS_X1;
            assert!((last - 1.).abs() <= 0.000101);
        }
        osc.reset(96000., 0.);
        last
    };
    assert_eq!(run(), run());
}

#[test]
fn brixton_returns_only_fixed_dub_echoes() {
    let mem = crate::factory::FACTORY_PRESETS
        .iter()
        .find(|m| m.file_stem == "Brixton_Aux")
        .unwrap();
    let params = DelaylandParams::default();
    apply_memory_direct(&params, mem);
    let ch = params.snapshot_channel_with_bpm(86.);
    assert_eq!(params.effective_delay_ms_with_bpm(132.), 303.);
    let mode = params.output_mode.value().to_dsp();
    let mut dsp = DelaylandDsp::new(48_000.);
    dsp.snap_controls(&ch, 0., false);
    let mut energy = [0.0_f64; 4];
    let mut peak = [0.0_f32; 4];
    let mut at = [0; 4];
    let mut side = 0.;
    for i in 0..48_000 {
        let x = if i < 960 {
            0.15 * (i as f32 * std::f32::consts::TAU * 800. / 48000.).sin()
        } else {
            0.
        };
        let (l, r) = dsp.process_frame(x, x, &ch, mode, 0., false, true);
        side += f64::from(l - r).powi(2);
        let k = (i + 7272) / 14544;
        energy[k] += f64::from(l).powi(2);
        if l.abs() > peak[k] {
            peak[k] = l.abs();
            at[k] = i;
        }
    }
    // Independent rack clocks allow small phase differences on a mono send.
    assert!(side < 0.03 * energy.iter().sum::<f64>());
    assert!(energy[1] > 0.01 && energy[0] < energy[1] * 1e-5);
    for k in 1..=3 {
        assert!(at[k].abs_diff(k * 14544 + 480) < 600);
        if k > 1 {
            let loss = 10. * (energy[k - 1] / energy[k]).log10();
            assert!((2.8..4.3).contains(&loss), "echo {k} lost {loss} dB");
        }
    }
}
