//! [black-box] NA Vintage one-tap transfer. See tools/identify_vintage.py.
//! Keep the block-dependent return and output coloration out of Roland's DRAM.
use super::{
    channel::{ChannelParams, delay_out_panel_to_gain},
    vintage_data::*,
};

#[derive(Clone, Debug, Default)]
pub(super) struct Vintage {
    line: Vec<f64>,
    write: usize,
    pre: &'static [f64],
    input: Vec<f64>,
    history: Vec<f64>,
    taps: &'static [f64],
    pole: f64,
    dc: f64,
    rate: f64,
}

impl Vintage {
    pub fn reset(&mut self, rate: f64) {
        self.rate = rate;
        let filters: (&[f64], &[f64]) = match rate as u32 {
            44100 => (&PRE_44100, &FIR_44100),
            48000 => (&PRE_48000, &FIR_48000),
            88200 => (&PRE_88200, &FIR_88200),
            96000 => (&PRE_96000, &FIR_96000),
            176400 => (&PRE_176400, &FIR_176400),
            192000 => (&PRE_192000, &FIR_192000),
            _ => (&[], &[]),
        };
        (self.pre, self.taps) = filters;
        self.line.resize((rate * 1.5).ceil() as usize + 16385, 0.);
        self.input.resize(self.pre.len(), 0.);
        self.history.resize(self.taps.len(), 0.);
        self.pole = (-core::f64::consts::TAU * 10. / rate).exp();
        self.clear();
    }

    pub fn clear(&mut self) {
        self.line.fill(0.);
        self.input.fill(0.);
        self.history.fill(0.);
        self.write = 0;
        self.dc = 0.;
    }

    pub fn supported(&self) -> bool {
        !self.taps.is_empty()
    }

    fn read(&self, lag: usize) -> f64 {
        self.line[(self.write + self.line.len() - lag) % self.line.len()]
    }

    pub fn process(&mut self, x: f64, p: &ChannelParams, block: usize) -> f64 {
        // [black-box] 283 ms resolves to 13583 frames at 48 kHz.
        let ms = p.delay_time_ms.round().clamp(0., 1500.);
        let delay = ((ms / 1000. * self.rate) as usize).max(1);
        let dry = x * 10f64.powf(p.input_att_db / 20.);
        let sign = if p.feedback_phase_inv { -1. } else { 1. };
        // [black-box] Small-signal burst ratios at 10, 25, 45, 48, 60 and 80 percent.
        let feedback = self.read(delay + block.min(16384)) * sign * p.feedback / 100.;
        let delayed = self.read(delay);
        self.line[self.write] = (dry + feedback).clamp(-4., 4.);
        self.write = (self.write + 1) % self.line.len();

        // [INFER] Wiener-Hammerstein model. Sine rectification identifies the
        // input filter magnitude. Assign its minimum phase to the input stage.
        self.input.rotate_right(1);
        self.input[0] = delayed;
        let delayed: f64 = self.input.iter().zip(self.pre).map(|(a, b)| a * b).sum();
        let v = delayed.clamp(INPUT[0], INPUT[INPUT.len() - 1]);
        let i = INPUT.partition_point(|&a| a < v).max(1);
        let t = (v - INPUT[i - 1]) / (INPUT[i] - INPUT[i - 1]);
        self.history.rotate_right(1);
        self.history[0] = OUTPUT[i - 1] + t * (OUTPUT[i] - OUTPUT[i - 1]);
        let filtered: f64 = self.history.iter().zip(self.taps).map(|(a, b)| a * b).sum();
        let ac = filtered - self.dc;
        self.dc += (1. - self.pole) * ac;
        let wet =
            ac * delay_out_panel_to_gain(p.delay_out) * if p.delay_phase_inv { -1. } else { 1. };
        if p.delay_only {
            wet
        } else {
            0.75 * (dry + wet)
        }
    }
}
