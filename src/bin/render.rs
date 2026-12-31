//! Offline CLI renderer and CPU real-time benchmark for Delayland.
//!
//! Usage:
//! ```text
//! delayland-render <out.wav> <mode|preset> [seconds] [sample_rate]
//! ```
//! Modes:
//! - `ir-x1-off`   : Hardware IR mode (TIME x1, FILTER OFF, Delay Only, 10 ms, FB 0, OUT 60)
//! - `ir-x1-on`    : Hardware IR mode (TIME x1, FILTER ON,  Delay Only, 10 ms, FB 0, OUT 60)
//! - `ir-x2-off`   : Hardware IR mode (TIME x2, FILTER OFF, Delay Only, 10 ms, FB 0, OUT 60)
//! - `ir-x2-on`    : Hardware IR mode (TIME x2, FILTER ON,  Delay Only, 10 ms, FB 0, OUT 60)
//! - `a1`..`b4`    : Render authentic 1983 factory memory A-1..B-4 on a test pluck/chord
//! - `bench`       : Run CPU x-real-time benchmark (steady, runaway feedback, idle sleep)

use std::env;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

use delayland::dsp::channel::ChannelParams;
use delayland::dsp::{DelaylandDsp, StereoMode};
use delayland::factory::HARDWARE_MEMORIES;
use delayland::params::DelaylandParams;
use truce::prelude::*;

fn write_wav_f32(path: &str, sr: u32, left: &[f32], right: &[f32]) -> std::io::Result<()> {
    let channels: u16 = 2;
    let bits_per_sample: u16 = 32;
    let num_frames = left.len().min(right.len());
    let data_bytes = (num_frames * usize::from(channels) * 4) as u32;
    let mut w = BufWriter::new(File::create(path)?);

    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_bytes).to_le_bytes())?;
    w.write_all(b"WAVE")?;

    // fmt chunk (IEEE float = 3)
    w.write_all(b"fmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&3u16.to_le_bytes())?;
    w.write_all(&channels.to_le_bytes())?;
    w.write_all(&sr.to_le_bytes())?;
    let byte_rate = sr * u32::from(channels) * 4;
    w.write_all(&byte_rate.to_le_bytes())?;
    let block_align = channels * 4;
    w.write_all(&block_align.to_le_bytes())?;
    w.write_all(&bits_per_sample.to_le_bytes())?;

    // data chunk
    w.write_all(b"data")?;
    w.write_all(&data_bytes.to_le_bytes())?;
    for i in 0..num_frames {
        w.write_all(&left[i].to_le_bytes())?;
        w.write_all(&right[i].to_le_bytes())?;
    }
    w.flush()
}

fn ir_params(time_x2: bool, filter_on: bool) -> ChannelParams {
    ChannelParams {
        // 10 ms base -> 10 ms in x1, 20 ms in x2 (well inside 1 s IR window)
        delay_time_ms: 10.0,
        feedback: 0.0,
        delay_out: 60.0, // Exact 1:1 unity
        mod_rate: 0.0,
        mod_depth: 0.0,
        input_att_db: 0.0,
        unigain_minus20: false,
        filter_on,
        time_x2,
        delay_phase_inv: false,
        mod_on: false,
        invert_cv: false,
        feedback_phase_inv: false,
        hold: false,
        time_expand: 1.0,
        delay_only: true,
    }
}

fn run_bench(sr: f64) {
    let total_frames = (sr * 10.0) as usize; // 10 seconds of stereo audio
    let mut dsp = DelaylandDsp::new(sr);

    // 1. Steady musical load (Dual Stereo INV CV + MOD + FILTER + Feedback 55)
    let mut p = ChannelParams {
        delay_time_ms: 300.0,
        feedback: 55.0,
        delay_out: 60.0,
        mod_rate: 30.0,
        mod_depth: 45.0,
        input_att_db: 0.0,
        unigain_minus20: false,
        filter_on: true,
        time_x2: false,
        delay_phase_inv: false,
        mod_on: true,
        invert_cv: false,
        feedback_phase_inv: false,
        hold: false,
        time_expand: 1.0,
        delay_only: false,
    };
    dsp.snap_controls(&p, 15.0, false);

    let t0 = Instant::now();
    let mut acc = 0.0f32;
    for i in 0..total_frames {
        let s = (i as f32 * 0.03).sin() * 0.25;
        let (l, r) = dsp.process_frame(s, s, &p, StereoMode::DualStereoInvCv, 15.0, false, true);
        acc += l + r;
    }
    let dt_steady = t0.elapsed().as_secs_f64();
    let xrt_steady = 10.0 / dt_steady;

    // 2. Worst-case runaway self-oscillation (FEEDBACK 99, TIME x2, VR8 x1.5)
    p.feedback = 99.0;
    p.time_x2 = true;
    p.time_expand = 1.5;
    let t1 = Instant::now();
    for i in 0..total_frames {
        let s = if i < 200 { 0.5 } else { 0.0 };
        let (l, r) = dsp.process_frame(s, s, &p, StereoMode::DualStereoInvCv, 15.0, false, true);
        acc += l + r;
    }
    let dt_runaway = t1.elapsed().as_secs_f64();
    let xrt_runaway = 10.0 / dt_runaway;

    // 3. Idle sleep after silence
    dsp.all_sound_off();
    p.feedback = 30.0;
    p.delay_time_ms = 50.0;
    p.time_x2 = false;
    p.time_expand = 1.0;
    for _ in 0..(sr as usize) {
        let _ = dsp.process_frame(0.0, 0.0, &p, StereoMode::Mixed, 0.0, false, true);
    }
    let sleeping = dsp.is_sleeping();
    let t2 = Instant::now();
    for _ in 0..total_frames {
        let (l, r) = dsp.process_frame(0.0, 0.0, &p, StereoMode::Mixed, 0.0, false, true);
        acc += l + r;
    }
    let dt_idle = t2.elapsed().as_secs_f64();
    let xrt_idle = 10.0 / dt_idle;

    println!("Delayland CPU benchmark @ {sr:.0} Hz (10 s stereo):");
    println!("  Steady Dual Stereo INV CV : {xrt_steady:6.1}x real-time ({dt_steady:.3} s)");
    println!("  Worst-case FB=99 runaway  : {xrt_runaway:6.1}x real-time ({dt_runaway:.3} s)");
    println!("  Idle sleep (sleeping={sleeping:<5}): {xrt_idle:6.1}x real-time ({dt_idle:.3} s)");
    std::hint::black_box(acc);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: delayland-render <out.wav|bench> [mode] [seconds] [sample_rate]");
        std::process::exit(1);
    }

    if args[1] == "bench" {
        let sr = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(48_000.0);
        run_bench(sr);
        return;
    }

    let out_path = &args[1];
    let mode = args.get(2).map_or("a1", String::as_str);
    let secs: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let sr: f64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(48_000.0);

    let mut dsp = DelaylandDsp::new(sr);
    let num_frames = (secs * sr).round() as usize;
    let mut out_l = vec![0.0f32; num_frames];
    let mut out_r = vec![0.0f32; num_frames];

    match mode {
        "ir-x1-off" | "ir-x1-on" | "ir-x2-off" | "ir-x2-on" => {
            let x2 = mode.contains("x2");
            let flt = mode.ends_with("on");
            let p = ir_params(x2, flt);
            dsp.snap_controls(&p, 0.0, false);

            // Linear-regime impulse (-12 dBFS = 0.25) well below HeadAmp/Ferrite knees
            for i in 0..num_frames {
                let imp = if i == 64 { 0.25f32 } else { 0.0f32 };
                let (l, r) = dsp.process_frame(imp, imp, &p, StereoMode::DelayOnly, 0.0, false, false);
                out_l[i] = l;
                out_r[i] = r;
            }
        }
        _ => {
            let idx = match mode.to_ascii_lowercase().as_str() {
                "a1" | "a-1" => 0,
                "a2" | "a-2" => 1,
                "a3" | "a-3" => 2,
                "a4" | "a-4" => 3,
                "b1" | "b-1" => 4,
                "b2" | "b-2" => 5,
                "b3" | "b-3" => 6,
                "b4" | "b-4" => 7,
                _ => 0,
            };
            let params = DelaylandParams::default();
            delayland::factory::apply_memory_direct(&params, &HARDWARE_MEMORIES[idx]);
            let ch = params.snapshot_channel();
            let smode = params.output_mode.value().to_dsp();
            let off = f64::from(params.stereo_offset_ms.value());
            dsp.snap_controls(&ch, off, false);

            // Short musical guitar-like harmonic pluck at t=0.05s
            let start = (0.05 * sr) as usize;
            let dur = (0.18 * sr) as usize;
            for i in 0..num_frames {
                let s = if i >= start && i < start + dur {
                    let t = (i - start) as f64 / sr;
                    let env = (-t * 18.0).exp() * (1.0 - (-t * 400.0).exp());
                    let sig = 0.55 * (core::f64::consts::TAU * 330.0 * t).sin()
                        + 0.25 * (core::f64::consts::TAU * 660.0 * t).sin()
                        + 0.12 * (core::f64::consts::TAU * 990.0 * t).sin();
                    (sig * env * 0.4) as f32
                } else {
                    0.0
                };
                let (l, r) = dsp.process_frame(s, s, &ch, smode, off, false, true);
                out_l[i] = l;
                out_r[i] = r;
            }
        }
    }

    write_wav_f32(out_path, sr as u32, &out_l, &out_r).expect("write wav");
    let peak = out_l
        .iter()
        .chain(out_r.iter())
        .map(|s| s.abs())
        .fold(0.0f32, f32::max);
    println!("Wrote {out_path} ({mode}, {secs:.2}s @ {sr:.0} Hz, peak={peak:.4})");
}
