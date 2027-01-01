//! **Delayland** — White-box circuit model of the 1983 Roland SDE-3000 Digital
//! Delay (in tribute to Yoshi Ikegami).

#![allow(clippy::cast_precision_loss)]

pub mod chips;
pub mod denormals;
pub mod dsp;
pub mod factory;
mod memory;
pub mod params;
pub mod ui;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use truce::prelude::*;
use truce_core::events::EventBody;

use crate::denormals::NoDenormals;
use crate::dsp::DelaylandDsp;
use crate::params::{DelaylandParams, sanitize_bpm};

// Install the RT checking allocator when built/tested with `--features rt-paranoid`.
truce::enable_rt_paranoid!();

/// Plugin descriptor (stateless; live audio state lives in [`DelaylandState`]).
pub struct Delayland;

/// Per-instance mutable audio state owned by the truce shell.
#[derive(Default)]
pub struct DelaylandState {
    pub dsp: DelaylandDsp,
    pub sample_rate: f64,
    tail_frames: u32,
}

// Conservative -100 dB decay estimate with margin for passband ripple.
// Preserve infinite tails for HOLD and near-regenerative settings.
fn tail_estimate(params: &DelaylandParams, ch: &dsp::channel::ChannelParams, sr: f64) -> u32 {
    if !params.power.value() {
        return (0.005 * sr).ceil() as u32;
    }
    let gain = dsp::channel::feedback_panel_to_gain(ch.feedback) * 1.08;
    if ch.hold || gain >= 1.0 {
        return u32::MAX;
    }
    let passes = if gain == 0.0 {
        1.0
    } else {
        1.0 + (1e-5_f64.ln() / gain.ln()).ceil()
    };
    let mut longest = *ch;
    if params.output_mode.value() == params::OutputRouting::DualStereoInvCv {
        longest.delay_time_ms =
            (ch.delay_time_ms + f64::from(params.stereo_offset_ms.value()).max(0.)).min(1500.);
    }
    ((0.6 + passes * (0.002 + longest.panel_ms() * 0.001)) * sr).ceil() as u32
}

impl PluginLogic for Delayland {
    type Params = DelaylandParams;
    type DspState = DelaylandState;

    fn bus_layouts() -> Vec<BusLayout> {
        BusLayout::stereo_and_mono()
    }

    fn reset(state: &mut Self::DspState, params: &Self::Params, config: &AudioConfig) {
        state.sample_rate = config.sample_rate;
        state.dsp.reset(config.sample_rate);
        let ch = params.snapshot_channel_with_bpm(120.0);
        state.tail_frames = tail_estimate(params, &ch, config.sample_rate);
        state.dsp.snap_controls(
            &ch,
            if params.output_mode.value() == params::OutputRouting::DualStereoInvCv {
                f64::from(params.stereo_offset_ms.value())
            } else {
                0.0
            },
            params.bypass.value() || !params.power.value(),
        );
    }

    fn latency(state: &Self::DspState) -> u32 {
        state.dsp.latency()
    }

    // HOLD and regenerative feedback can run indefinitely.
    fn tail(state: &Self::DspState) -> u32 {
        state.tail_frames
    }

    fn process(
        state: &mut Self::DspState,
        params: &Self::Params,
        buffer: &mut AudioBuffer,
        events: &EventList,
        context: &mut ProcessContext,
    ) -> ProcessStatus {
        let _no_denormals = NoDenormals::enter();

        // MIDI CC 120 (All Sound Off) immediately flushes DRAM & feedback loop
        // — even during FEEDBACK 81..99 self-oscillation or HOLD!
        let mut all_sound_off_at: Option<usize> = None;
        for ev in events.iter() {
            if let EventBody::ControlChange { cc: 120, .. } = ev.body {
                all_sound_off_at = Some(ev.sample_offset as usize);
            }
        }

        let num_frames = buffer.num_samples();
        let num_in = buffer.num_input_channels();
        let num_out = buffer.num_output_channels();
        if num_frames == 0 || num_out == 0 {
            return ProcessStatus::Normal;
        }

        let is_stereo = num_out >= 2;
        let mode = params.output_mode.value().to_dsp();
        let stereo_offset_ms = f64::from(params.stereo_offset_ms.value());
        let bypass = params.bypass.value();
        state.dsp.set_power(params.power.value());
        let host_bpm = sanitize_bpm(context.transport.tempo);
        let tempo_sync = params.tempo_sync.value();
        let sync_target_eff_ms = if tempo_sync {
            (60_000.0 / host_bpm) * params.sync_division.value().beats()
        } else {
            0.0
        };
        let x2_mult = if params.time_x2.value() { 2.0 } else { 1.0 };

        // Base snapshot for discrete/switch params; smoothed FloatParams are read
        // sample-accurately inside the loop below.
        let mut ch_params = params.snapshot_channel_with_bpm(host_bpm);

        state.tail_frames = tail_estimate(params, &ch_params, state.sample_rate);
        if let Some(0) = all_sound_off_at {
            state.dsp.all_sound_off();
        }

        for i in 0..num_frames {
            if all_sound_off_at == Some(i) && i > 0 {
                state.dsp.all_sound_off();
            }

            // Advance per-sample smoothers on continuous analog controls
            ch_params.input_att_db = f64::from(params.input_att_db.read());
            let vr8 = f64::from(params.time_expand.read()).clamp(1.0, 1.5);
            ch_params.time_expand = vr8;
            if tempo_sync {
                ch_params.delay_time_ms = (sync_target_eff_ms / (x2_mult * vr8)).clamp(0.0, 1500.0);
            }

            let in_l = if num_in >= 1 { buffer.input(0)[i] } else { 0.0 };
            let in_r = if num_in >= 2 {
                buffer.input(1)[i]
            } else {
                in_l
            };

            let (out_l, out_r) = state.dsp.process_frame(
                in_l,
                in_r,
                &ch_params,
                mode,
                stereo_offset_ms,
                bypass,
                is_stereo,
            );

            buffer.output(0)[i] = out_l;
            if is_stereo {
                buffer.output(1)[i] = out_r;
            }
        }

        // Update lock-free UI meters once per block
        context.set_meter(params.input_meter.id(), state.dsp.input_meter_peak());
        context.set_meter(params.lfo_led.id(), state.dsp.lfo_led());
        context.set_meter(params.clock_lamp.id(), f32::from(state.dsp.clock_lit()));
        context.set_meter(params.rate_lamp.id(), f32::from(state.dsp.rate_lit()));
        context.set_meter(params.comp_range.id(), state.dsp.compander_range_norm());

        if state.dsp.is_sleeping() {
            ProcessStatus::Normal
        } else {
            ProcessStatus::KeepAlive
        }
    }

    fn editor(params: Arc<Self::Params>) -> Box<dyn Editor> {
        ui::build_editor(params)
    }
}

truce::plugin! {
    logic: Delayland,
    params: DelaylandParams,
}
