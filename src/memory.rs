//! The eight writable panel memories are local to a plugin instance. The
//! library stays immutable, so recalling a factory patch is always possible.
use crate::factory::FactoryMemory;
use crate::params::DelaylandParams;
use truce::prelude::*;

#[derive(State, Copy, Clone, Default, Debug, PartialEq)]
pub(crate) struct PanelSetting {
    ms: f32,
    feedback: u8,
    out: u8,
    rate: u8,
    depth: u8,
    filter: bool,
    x2: bool,
    delay_phase: bool,
    modulation: bool,
    feedback_phase: bool,
}

impl PanelSetting {
    pub fn capture(p: &DelaylandParams, bpm: f64) -> Self {
        Self {
            ms: p.resolved_base_delay_ms(bpm) as f32,
            feedback: p.feedback.value() as u8,
            out: p.delay_out.value() as u8,
            rate: p.mod_rate.value() as u8,
            depth: p.mod_depth.value() as u8,
            filter: p.filter.value(),
            x2: p.time_x2.value(),
            delay_phase: p.delay_phase.value(),
            modulation: p.mod_on.value(),
            feedback_phase: p.feedback_phase.value(),
        }
    }

    pub fn matches(&self, m: &FactoryMemory) -> bool {
        (self.ms as f64 - m.delay_time_ms).abs() < 0.001
            && self.feedback as i64 == m.feedback
            && self.out as i64 == m.delay_out
            && self.rate as i64 == m.mod_rate
            && self.depth as i64 == m.mod_depth
            && self.filter == m.filter
            && self.x2 == m.time_x2
            && self.delay_phase == m.delay_phase
            && self.modulation == m.mod_on
            && self.feedback_phase == m.feedback_phase
    }

    fn overlay(self, mut m: FactoryMemory) -> FactoryMemory {
        if !(0.0..=1500.0).contains(&self.ms)
            || [self.feedback, self.out, self.rate, self.depth]
                .into_iter()
                .any(|n| n > 99)
        {
            return m;
        }
        m.delay_time_ms = self.ms.into();
        m.feedback = self.feedback.into();
        m.delay_out = self.out.into();
        m.mod_rate = self.rate.into();
        m.mod_depth = self.depth.into();
        m.filter = self.filter;
        m.time_x2 = self.x2;
        m.delay_phase = self.delay_phase;
        m.mod_on = self.modulation;
        m.feedback_phase = self.feedback_phase;
        m
    }
}

impl DelaylandParams {
    pub(crate) fn store_panel(&self, slot: usize, bpm: f64) {
        let setting = PanelSetting::capture(self, bpm);
        if let Ok(mut slots) = self.rack_memories.write() {
            slots.resize(8, None);
            slots[slot] = Some(setting);
        }
    }

    pub(crate) fn panel_memory(&self, slot: usize) -> (FactoryMemory, bool) {
        let factory = crate::factory::HARDWARE_MEMORIES[slot];
        let saved = self
            .rack_memories
            .read()
            .ok()
            .and_then(|v| v.get(slot).copied().flatten());
        (
            saved.map_or(factory, |s| s.overlay(factory)),
            saved.is_some(),
        )
    }
}
