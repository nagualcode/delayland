//! Delayland UI module.
//!
//! - **`hardware`** (active during hardware calibration & A/B refinement):
//!   Classic 1983 Roland SDE-3000 rack front-panel interface for 1:1 comparison
//!   against the physical unit.
//! - **`concretist`** (preserved intact alongside `look`, `parts`, and `figure`):
//!   Authorial Jardim Sonoro Concretism Design UI with 3 lights, Echo Field,
//!   and on-demand 24-preset grid — ready to re-enable whenever desired.

pub mod concretist;
pub mod figure;
pub mod hardware;
pub mod look;
pub mod parts;

use std::sync::Arc;

use truce_core::editor::Editor;

use crate::params::DelaylandParams;
use crate::ui::look::LightMode;

/// Active plugin editor: Classic 1983 Roland SDE-3000 rack hardware UI.
pub fn build_editor(params: Arc<DelaylandParams>) -> Box<dyn Editor> {
    hardware::build_hardware_editor(params)
}

/// Preserved Concretist editor builder (for future activation and visual regression tests).
pub fn build_editor_for_state(
    params: Arc<DelaylandParams>,
    preset_idx: usize,
    light: LightMode,
    preset_grid_open: bool,
) -> Box<dyn Editor> {
    concretist::build_editor_for_state(params, preset_idx, light, preset_grid_open)
}
