//! Classic 1983 Roland SDE-3000 Hardware Rack UI for Delayland.
//!
//! Designed for 1:1 visual and ergonomic comparison against the physical
//! Roland SDE-3000 front panel during circuit calibration and hardware A/B
//! refinement (the authorial Concretism Design UI is preserved intact in
//! `src/ui/concretist.rs`).
//!
//! Left-to-right layout mirrors the real 1983 unit:
//! `POWER/BYPASS & INPUT` -> `MODULATION` -> `DIGITAL DELAY TIME DISPLAY & SWITCHES`
//! -> `FEEDBACK & DELAY OUT` -> `MEMORY (A-1..B-4 + 28-preset selector)`.

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use truce::prelude::*;
use truce_core::editor::{Editor, PluginContext};
use truce_egui::{EditorUi, EguiEditor};

use crate::factory::{FACTORY_PRESETS, recall_memory_in_ui};
use crate::params::{DelaylandParams, OutputRouting, SyncDivision, UnigainLevel, sanitize_bpm};
use crate::ui::look::{JOST_REGULAR_BYTES, font_bold, font_reg, install_fonts};

// Classic 1983 Roland Rack Palette
const CHASSIS_BG: Color32 = Color32::from_rgb(24, 26, 29);
const CHASSIS_EAR: Color32 = Color32::from_rgb(17, 19, 21);
const PANEL_LINE: Color32 = Color32::from_rgb(76, 82, 89);
const SILKSCREEN: Color32 = Color32::from_rgb(225, 228, 232);
const SILK_DIM: Color32 = Color32::from_rgb(142, 149, 158);
const ROLAND_ACCENT: Color32 = Color32::from_rgb(44, 130, 152);
const LED_WINDOW_BG: Color32 = Color32::from_rgb(10, 16, 13);
const LED_WINDOW_BORDER: Color32 = Color32::from_rgb(45, 52, 56);
const LED_GREEN: Color32 = Color32::from_rgb(78, 245, 138);
const LED_GREEN_DIM: Color32 = Color32::from_rgb(24, 62, 40);
const LED_AMBER: Color32 = Color32::from_rgb(245, 184, 52);
const LED_RED: Color32 = Color32::from_rgb(242, 68, 52);
const LED_RED_OFF: Color32 = Color32::from_rgb(66, 24, 22);
const BTN_OFF_BG: Color32 = Color32::from_rgb(42, 46, 52);
const BTN_ON_BG: Color32 = Color32::from_rgb(56, 60, 68);
const KNOB_BODY: Color32 = Color32::from_rgb(36, 39, 44);
const KNOB_CAP: Color32 = Color32::from_rgb(52, 56, 63);
const KNOB_RIM: Color32 = Color32::from_rgb(92, 98, 108);

/// Build the classic 1983 Roland SDE-3000 rack `EguiEditor` (`1040 × 380`).
pub fn build_hardware_editor(params: Arc<DelaylandParams>) -> Box<dyn Editor> {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = CHASSIS_BG;
    visuals.window_fill = CHASSIS_BG;

    Box::new(
        EguiEditor::with_ui(params, (1040, 380), HardwareSde3000Ui::new())
            .with_visuals(visuals)
            .with_font(JOST_REGULAR_BYTES)
            .resizable(true)
            .min_size((840, 320)),
    )
}

struct HardwareSde3000Ui {
    fonts_loaded: bool,
    active_preset: usize,
    meter_env: f32,
}

impl HardwareSde3000Ui {
    fn new() -> Self {
        Self {
            fonts_loaded: false,
            active_preset: 0,
            meter_env: 0.0,
        }
    }

    fn apply_preset(&mut self, ctx: &PluginContext<DelaylandParams>, idx: usize) {
        let idx = idx % FACTORY_PRESETS.len();
        self.active_preset = idx;
        recall_memory_in_ui(ctx, &FACTORY_PRESETS[idx]);
    }
}

impl EditorUi<DelaylandParams> for HardwareSde3000Ui {
    fn ui(&mut self, ui: &mut Ui, ctx: &PluginContext<DelaylandParams>) {
        if !self.fonts_loaded {
            install_fonts(ui.ctx());
            self.fonts_loaded = true;
        }

        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));

        let raw_peak = ctx.get_meter(ctx.params().input_meter.id()).clamp(0.0, 1.5);
        if raw_peak > self.meter_env {
            self.meter_env += 0.50 * (raw_peak - self.meter_env);
        } else {
            self.meter_env += 0.06 * (raw_peak - self.meter_env);
            if self.meter_env < 0.001 {
                self.meter_env = 0.0;
            }
        }
        let lfo_tri = ctx.get_meter(ctx.params().lfo_led.id()).clamp(0.0, 1.0);
        let host_bpm = sanitize_bpm(ctx.transport().map_or(120.0, |t| t.tempo));

        let avail = ui.available_rect_before_wrap();
        let p = ui.painter();
        p.rect_filled(avail, CornerRadius::ZERO, CHASSIS_BG);

        // Rack ears (left & right 24 px mounting flanges with slotted screw holes)
        let ear_w = 24.0;
        let left_ear = Rect::from_min_size(avail.min, Vec2::new(ear_w, avail.height()));
        let right_ear = Rect::from_min_size(
            Pos2::new(avail.right() - ear_w, avail.top()),
            Vec2::new(ear_w, avail.height()),
        );
        draw_rack_ear(p, left_ear);
        draw_rack_ear(p, right_ear);

        // Inner front panel
        let panel = Rect::from_min_max(
            Pos2::new(left_ear.right(), avail.top()),
            Pos2::new(right_ear.left(), avail.bottom()),
        );

        // Top silkscreen header strip (38 px)
        let header_h = 38.0;
        let header = Rect::from_min_size(panel.min, Vec2::new(panel.width(), header_h));
        self.draw_header(ui, ctx, header);

        // Roland signature teal/silver horizontal hairline
        let y_rule = header.bottom();
        ui.painter().line_segment(
            [
                Pos2::new(panel.left(), y_rule),
                Pos2::new(panel.right(), y_rule),
            ],
            Stroke::new(2.0_f32, ROLAND_ACCENT),
        );

        // Main rack body: 5 hardware sections left-to-right
        let body = Rect::from_min_max(
            Pos2::new(panel.left() + 8.0, y_rule + 8.0),
            Pos2::new(panel.right() - 8.0, panel.bottom() - 8.0),
        );
        let w = body.width();
        let weights = [0.145_f32, 0.165, 0.31, 0.19, 0.19];
        let mut x = body.left();
        let mut secs = [Rect::NOTHING; 5];
        for (i, &wt) in weights.iter().enumerate() {
            let sw = if i == 4 { body.right() - x } else { w * wt };
            secs[i] = Rect::from_min_size(Pos2::new(x, body.top()), Vec2::new(sw, body.height()));
            if i > 0 {
                ui.painter().line_segment(
                    [
                        Pos2::new(x, body.top() + 4.0),
                        Pos2::new(x, body.bottom() - 4.0),
                    ],
                    Stroke::new(1.0_f32, PANEL_LINE),
                );
            }
            x += sw;
        }

        self.draw_sec_input(ui, ctx, secs[0]);
        self.draw_sec_modulation(ui, ctx, secs[1], lfo_tri);
        self.draw_sec_delay_time(ui, ctx, secs[2], host_bpm);
        self.draw_sec_feedback_out(ui, ctx, secs[3]);
        self.draw_sec_memory(ui, ctx, secs[4]);
    }
}

impl HardwareSde3000Ui {
    fn draw_header(&mut self, ui: &mut Ui, ctx: &PluginContext<DelaylandParams>, rect: Rect) {
        let p = ui.painter();
        let cy = rect.center().y;

        p.text(
            Pos2::new(rect.left() + 14.0, cy),
            Align2::LEFT_CENTER,
            "DELAYLAND",
            font_bold(18.0),
            SILKSCREEN,
        );
        p.text(
            Pos2::new(rect.left() + 132.0, cy + 1.0),
            Align2::LEFT_CENTER,
            "DIGITAL DELAY  SDE-3000 (1983)  ·  YOSHI IKEGAMI TRIBUTE",
            font_reg(10.5),
            SILK_DIM,
        );

        // Compact preset navigator on the right of the header: < Preset Name >
        let bypass_w = 70.0;
        let bypass_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 14.0 - bypass_w * 0.5, cy),
            Vec2::new(bypass_w, 24.0),
        );
        let bypass_val = ctx.params().bypass.value();
        if hardware_button(ui, bypass_rect, "BYPASS", bypass_val, LED_RED) {
            ctx.automate(ctx.params().bypass.id(), if bypass_val { 0.0 } else { 1.0 });
        }

        let nav_w = 240.0;
        let nav_rect = Rect::from_center_size(
            Pos2::new(bypass_rect.left() - 14.0 - nav_w * 0.5, cy),
            Vec2::new(nav_w, 24.0),
        );
        let prev_r = Rect::from_min_size(nav_rect.min, Vec2::new(24.0, 24.0));
        let next_r = Rect::from_min_size(
            Pos2::new(nav_rect.right() - 24.0, nav_rect.top()),
            Vec2::new(24.0, 24.0),
        );
        let mid_r = Rect::from_min_max(
            Pos2::new(prev_r.right() + 2.0, nav_rect.top()),
            Pos2::new(next_r.left() - 2.0, nav_rect.bottom()),
        );

        if small_flat_btn(ui, prev_r, "<") {
            let prev = (self.active_preset + FACTORY_PRESETS.len() - 1) % FACTORY_PRESETS.len();
            self.apply_preset(ctx, prev);
        }
        if small_flat_btn(ui, next_r, ">") {
            let next = (self.active_preset + 1) % FACTORY_PRESETS.len();
            self.apply_preset(ctx, next);
        }
        let mp = ui.painter();
        mp.rect_filled(mid_r, CornerRadius::same(2), LED_WINDOW_BG);
        mp.rect_stroke(
            mid_r,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, LED_WINDOW_BORDER),
            StrokeKind::Inside,
        );
        mp.text(
            mid_r.center(),
            Align2::CENTER_CENTER,
            format!(
                "{:02}: {}",
                self.active_preset + 1,
                FACTORY_PRESETS[self.active_preset].name
            ),
            font_bold(10.5),
            LED_GREEN,
        );
    }

    /// Section 1: INPUT (LEVEL LED ladder, INPUT ATT knob, UNIGAIN +4/-20 dBm).
    fn draw_sec_input(&mut self, ui: &mut Ui, ctx: &PluginContext<DelaylandParams>, rect: Rect) {
        let x0 = rect.left() + 10.0;
        let w = rect.width() - 20.0;
        let params = ctx.params();

        section_title(ui.painter(), rect, "INPUT");

        // 6-LED vertical/horizontal level meter
        let meter_r = Rect::from_min_size(Pos2::new(x0, rect.top() + 28.0), Vec2::new(w, 22.0));
        draw_led_meter(ui.painter(), meter_r, self.meter_env);

        // INPUT ATT rotary knob
        let knob_r = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.top() + 118.0),
            Vec2::new(86.0, 96.0),
        );
        let att_id = params.input_att_db.id();
        hardware_knob(
            ui,
            ctx,
            knob_r,
            att_id,
            "INPUT ATT",
            &format!("{:+.1} dB", params.input_att_db.value()),
            f64::from(ctx.get_param(att_id)),
            22.0 / 28.0,
            None,
        );

        // UNIGAIN +4 / -20 dBm
        ui.painter().text(
            Pos2::new(rect.center().x, rect.bottom() - 44.0),
            Align2::CENTER_CENTER,
            "UNIGAIN (REAR)",
            font_reg(9.5),
            SILK_DIM,
        );
        let u_r = Rect::from_min_size(Pos2::new(x0, rect.bottom() - 32.0), Vec2::new(w, 26.0));
        let is_m20 = params.unigain.value() == UnigainLevel::Minus20dBm;
        let half = (w - 4.0) * 0.5;
        let r1 = Rect::from_min_size(u_r.min, Vec2::new(half, 26.0));
        let r2 = Rect::from_min_size(
            Pos2::new(u_r.left() + half + 4.0, u_r.top()),
            Vec2::new(half, 26.0),
        );
        if hardware_button(ui, r1, "+4 dBm", !is_m20, LED_GREEN) {
            ctx.automate(params.unigain.id(), 0.0);
        }
        if hardware_button(ui, r2, "-20 dBm", is_m20, LED_AMBER) {
            ctx.automate(params.unigain.id(), 1.0);
        }
    }

    /// Section 2: MODULATION (RATE knob, DEPTH knob, LFO LED, MOD switch).
    fn draw_sec_modulation(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        lfo_tri: f32,
    ) {
        let x0 = rect.left() + 10.0;
        let w = rect.width() - 20.0;
        let params = ctx.params();

        section_title(ui.painter(), rect, "MODULATION");

        // Live LFO LED indicator
        let led_c = Pos2::new(rect.right() - 18.0, rect.top() + 12.0);
        let mod_on = params.mod_on.value();
        let led_col = if mod_on {
            let b = (0.35 + 0.65 * lfo_tri).clamp(0.0, 1.0);
            Color32::from_rgb((242.0 * b) as u8, (68.0 * b) as u8, (52.0 * b) as u8)
        } else {
            LED_RED_OFF
        };
        ui.painter().circle_filled(led_c, 4.5, led_col);

        // RATE & DEPTH knobs stacked cleanly
        let rate_r = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.top() + 80.0),
            Vec2::new(92.0, 92.0),
        );
        let rate_id = params.mod_rate.id();
        hardware_knob(
            ui,
            ctx,
            rate_r,
            rate_id,
            "RATE",
            &format!("{}", params.mod_rate.value()),
            f64::from(ctx.get_param(rate_id)),
            25.0 / 99.0,
            None,
        );

        let depth_r = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.top() + 186.0),
            Vec2::new(92.0, 92.0),
        );
        let depth_id = params.mod_depth.id();
        hardware_knob(
            ui,
            ctx,
            depth_r,
            depth_id,
            "DEPTH",
            &format!("{}", params.mod_depth.value()),
            f64::from(ctx.get_param(depth_id)),
            30.0 / 99.0,
            None,
        );

        // MOD illuminated switch
        let mod_r = Rect::from_min_size(Pos2::new(x0, rect.bottom() - 32.0), Vec2::new(w, 26.0));
        if hardware_button(ui, mod_r, "MOD", mod_on, LED_RED) {
            ctx.automate(params.mod_on.id(), if mod_on { 0.0 } else { 1.0 });
        }
    }

    /// Section 3: DELAY TIME (Classic green LED digital display + 5 tactile switches + Time/Sync/VR8).
    fn draw_sec_delay_time(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        host_bpm: f64,
    ) {
        let x0 = rect.left() + 12.0;
        let w = rect.width() - 24.0;
        let params = ctx.params();

        section_title(ui.painter(), rect, "DELAY TIME");

        // Classic dark green LED display window
        let disp = Rect::from_min_size(Pos2::new(x0, rect.top() + 26.0), Vec2::new(w, 72.0));
        let p = ui.painter();
        p.rect_filled(disp, CornerRadius::same(3), LED_WINDOW_BG);
        p.rect_stroke(
            disp,
            CornerRadius::same(3),
            Stroke::new(1.5_f32, LED_WINDOW_BORDER),
            StrokeKind::Inside,
        );

        let synced = params.tempo_sync.value();
        let eff_ms = params.effective_delay_ms_with_bpm(host_bpm);
        let x2 = params.time_x2.value();
        let flt = params.filter.value();
        let hold = params.hold.value();

        // Main numeric digits
        let digits = if synced {
            format!("{}   {:.0}", params.sync_division.value().label(), eff_ms)
        } else if eff_ms >= 1000.0 {
            format!("{:.0} ms", eff_ms)
        } else {
            format!("{:.1} ms", eff_ms)
        };
        p.text(
            Pos2::new(disp.left() + 14.0, disp.top() + 30.0),
            Align2::LEFT_CENTER,
            digits,
            font_bold(30.0),
            LED_GREEN,
        );

        // Status LEDs inside display window
        let status_y = disp.bottom() - 14.0;
        let badges = [
            ("x1", !x2, LED_GREEN),
            ("x2", x2, LED_AMBER),
            ("SYNC", synced, LED_GREEN),
            ("FILTER", flt, LED_AMBER),
            ("HOLD", hold, LED_RED),
        ];
        let mut bx = disp.left() + 14.0;
        for (lbl, on, col) in badges {
            p.text(
                Pos2::new(bx, status_y),
                Align2::LEFT_CENTER,
                lbl,
                font_bold(10.0),
                if on { col } else { LED_GREEN_DIM },
            );
            bx += lbl.len() as f32 * 7.2 + 16.0;
        }
        p.text(
            Pos2::new(disp.right() - 12.0, disp.top() + 16.0),
            Align2::RIGHT_CENTER,
            if x2 { "9.3 kHz" } else { "16 kHz" },
            font_reg(10.0),
            LED_GREEN,
        );
        if synced {
            p.text(
                Pos2::new(disp.right() - 12.0, disp.top() + 34.0),
                Align2::RIGHT_CENTER,
                format!("{:.0} BPM", host_bpm),
                font_reg(10.0),
                LED_GREEN,
            );
        }

        // Row of 5 authentic SDE-3000 illuminated tactile buttons right below display
        let btn_y = disp.bottom() + 10.0;
        let gap = 5.0;
        let bw = (w - gap * 4.0) / 5.0;
        let bh = 32.0;

        let b0 = Rect::from_min_size(Pos2::new(x0, btn_y), Vec2::new(bw, bh));
        let b1 = Rect::from_min_size(Pos2::new(x0 + (bw + gap), btn_y), Vec2::new(bw, bh));
        let b2 = Rect::from_min_size(Pos2::new(x0 + 2.0 * (bw + gap), btn_y), Vec2::new(bw, bh));
        let b3 = Rect::from_min_size(Pos2::new(x0 + 3.0 * (bw + gap), btn_y), Vec2::new(bw, bh));
        let b4 = Rect::from_min_size(Pos2::new(x0 + 4.0 * (bw + gap), btn_y), Vec2::new(bw, bh));

        if hardware_button(ui, b0, "TIME x2", x2, LED_RED) {
            ctx.automate(params.time_x2.id(), if x2 { 0.0 } else { 1.0 });
        }
        if hardware_button(ui, b1, "FILTER", flt, LED_RED) {
            ctx.automate(params.filter.id(), if flt { 0.0 } else { 1.0 });
        }
        let dp = params.delay_phase.value();
        if hardware_button(ui, b2, "DLY INV", dp, LED_RED) {
            ctx.automate(params.delay_phase.id(), if dp { 0.0 } else { 1.0 });
        }
        let fbp = params.feedback_phase.value();
        if hardware_button(ui, b3, "FB INV", fbp, LED_RED) {
            ctx.automate(params.feedback_phase.id(), if fbp { 0.0 } else { 1.0 });
        }
        if hardware_button(ui, b4, "HOLD", hold, LED_RED) {
            ctx.automate(params.hold.id(), if hold { 0.0 } else { 1.0 });
        }

        // Delay Time slider OR DAW Sync Division selector
        let row2_y = btn_y + bh + 14.0;
        let sync_btn_w = 78.0;
        let sync_r = Rect::from_min_size(Pos2::new(x0, row2_y), Vec2::new(sync_btn_w, 28.0));
        if hardware_button(ui, sync_r, "DAW SYNC", synced, LED_GREEN) {
            ctx.automate(params.tempo_sync.id(), if synced { 0.0 } else { 1.0 });
        }

        let time_ctrl_r = Rect::from_min_size(
            Pos2::new(sync_r.right() + 8.0, row2_y),
            Vec2::new(w - sync_btn_w - 8.0, 28.0),
        );
        if synced {
            let cur = params.sync_division.value();
            let cur_idx = SyncDivision::ALL
                .iter()
                .position(|&d| d == cur)
                .unwrap_or(5);
            let p_r = Rect::from_min_size(time_ctrl_r.min, Vec2::new(28.0, 28.0));
            let n_r = Rect::from_min_size(
                Pos2::new(time_ctrl_r.right() - 28.0, time_ctrl_r.top()),
                Vec2::new(28.0, 28.0),
            );
            let m_r = Rect::from_min_max(
                Pos2::new(p_r.right() + 4.0, time_ctrl_r.top()),
                Pos2::new(n_r.left() - 4.0, time_ctrl_r.bottom()),
            );
            if small_flat_btn(ui, p_r, "-") {
                let next = cur_idx.saturating_sub(1);
                ctx.automate(
                    params.sync_division.id(),
                    next as f64 / (SyncDivision::ALL.len() - 1) as f64,
                );
            }
            if small_flat_btn(ui, n_r, "+") {
                let next = (cur_idx + 1).min(SyncDivision::ALL.len() - 1);
                ctx.automate(
                    params.sync_division.id(),
                    next as f64 / (SyncDivision::ALL.len() - 1) as f64,
                );
            }
            let mp = ui.painter();
            mp.rect_filled(m_r, CornerRadius::same(2), LED_WINDOW_BG);
            mp.text(
                m_r.center(),
                Align2::CENTER_CENTER,
                format!("DIV: {}", cur.label()),
                font_bold(12.0),
                LED_GREEN,
            );
        } else {
            let tid = params.delay_time_ms.id();
            hardware_slider(
                ui,
                ctx,
                time_ctrl_r,
                tid,
                "TIME",
                &format!("{:.1} ms", params.delay_time_ms.value()),
                f64::from(ctx.get_param(tid)),
                0.45,
            );
        }

        // Bottom: Rear VR8 Clock Trim (×1.00 .. ×1.50)
        let vr8_r = Rect::from_min_size(Pos2::new(x0, rect.bottom() - 34.0), Vec2::new(w, 28.0));
        let vr8_id = params.time_expand.id();
        hardware_slider(
            ui,
            ctx,
            vr8_r,
            vr8_id,
            "VR8 CLOCK TRIM",
            &format!("×{:.2}", params.time_expand.value()),
            f64::from(ctx.get_param(vr8_id)),
            0.0,
        );
    }

    /// Section 4: FEEDBACK & DELAY OUT (knobs + Output Mode + R Offset).
    fn draw_sec_feedback_out(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
    ) {
        let x0 = rect.left() + 10.0;
        let w = rect.width() - 20.0;
        let params = ctx.params();

        section_title(ui.painter(), rect, "FEEDBACK / OUT");

        // FEEDBACK & DELAY OUT side-by-side knobs
        let half = w * 0.5;
        let fb_r = Rect::from_center_size(
            Pos2::new(x0 + half * 0.5, rect.top() + 86.0),
            Vec2::new(82.0, 96.0),
        );
        let fb_id = params.feedback.id();
        hardware_knob(
            ui,
            ctx,
            fb_r,
            fb_id,
            "FEEDBACK",
            &format!("{}", params.feedback.value()),
            f64::from(ctx.get_param(fb_id)),
            35.0 / 99.0,
            Some((80.0 / 99.0, LED_RED)),
        );

        let out_r = Rect::from_center_size(
            Pos2::new(x0 + half * 1.5, rect.top() + 86.0),
            Vec2::new(82.0, 96.0),
        );
        let out_id = params.delay_out.id();
        hardware_knob(
            ui,
            ctx,
            out_r,
            out_id,
            "DELAY OUT",
            &format!("{}", params.delay_out.value()),
            f64::from(ctx.get_param(out_id)),
            60.0 / 99.0,
            Some((60.0 / 99.0, LED_GREEN)),
        );

        // Output Routing: MIX | WET | DUAL
        let mode_y = rect.top() + 162.0;
        let mode_idx = match params.output_mode.value() {
            OutputRouting::Mixed => 0,
            OutputRouting::DelayOnly => 1,
            OutputRouting::DualStereoInvCv => 2,
        };
        let bw = (w - 8.0) / 3.0;
        for (i, lbl) in ["MIX", "WET", "DUAL"].iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(x0 + i as f32 * (bw + 4.0), mode_y),
                Vec2::new(bw, 26.0),
            );
            if hardware_button(ui, r, lbl, mode_idx == i, LED_GREEN) {
                ctx.automate(params.output_mode.id(), i as f64 / 2.0);
            }
        }

        // Stereo R Offset slider
        let off_r = Rect::from_min_size(Pos2::new(x0, rect.bottom() - 34.0), Vec2::new(w, 28.0));
        let off_id = params.stereo_offset_ms.id();
        hardware_slider(
            ui,
            ctx,
            off_r,
            off_id,
            "R OFFSET",
            &format!("{:+.1} ms", params.stereo_offset_ms.value()),
            f64::from(ctx.get_param(off_id)),
            0.5,
        );
    }

    /// Section 5: MEMORY (Authentic 8 physical buttons A-1..A-4 & B-1..B-4).
    fn draw_sec_memory(&mut self, ui: &mut Ui, ctx: &PluginContext<DelaylandParams>, rect: Rect) {
        let x0 = rect.left() + 10.0;
        let w = rect.width() - 20.0;

        section_title(ui.painter(), rect, "MEMORY (1983)");

        let gap = 6.0;
        let bw = (w - gap) * 0.5;
        let bh = 38.0;
        let start_y = rect.top() + 34.0;

        let labels = ["A-1", "B-1", "A-2", "B-2", "A-3", "B-3", "A-4", "B-4"];
        let indices = [0usize, 4, 1, 5, 2, 6, 3, 7];

        for i in 0..8 {
            let row = i / 2;
            let col = i % 2;
            let mem_idx = indices[i];
            let r = Rect::from_min_size(
                Pos2::new(
                    x0 + col as f32 * (bw + gap),
                    start_y + row as f32 * (bh + gap),
                ),
                Vec2::new(bw, bh),
            );
            let active = self.active_preset == mem_idx;
            if hardware_button(ui, r, labels[i], active, LED_AMBER) {
                self.apply_preset(ctx, mem_idx);
            }
        }

        ui.painter().text(
            Pos2::new(rect.center().x, rect.bottom() - 16.0),
            Align2::CENTER_CENTER,
            "USE < > IN HEADER FOR ALL 24",
            font_reg(9.0),
            SILK_DIM,
        );
    }
}

// ============================================================================
// Classic Roland Hardware Primitives
// ============================================================================

fn draw_rack_ear(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect, CornerRadius::ZERO, CHASSIS_EAR);
    for &frac in &[0.16_f32, 0.84_f32] {
        let slot = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.top() + rect.height() * frac),
            Vec2::new(11.0, 18.0),
        );
        p.rect_filled(slot, CornerRadius::same(5), Color32::from_rgb(8, 9, 10));
        p.rect_stroke(
            slot,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, PANEL_LINE),
            StrokeKind::Inside,
        );
    }
}

fn section_title(p: &egui::Painter, rect: Rect, title: &str) {
    p.text(
        Pos2::new(rect.center().x, rect.top() + 10.0),
        Align2::CENTER_CENTER,
        title,
        font_bold(10.5),
        SILKSCREEN,
    );
}

fn small_flat_btn(ui: &mut Ui, rect: Rect, label: &str) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    let bg = if resp.hovered() {
        BTN_ON_BG
    } else {
        BTN_OFF_BG
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(2), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0_f32, PANEL_LINE),
        StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font_bold(12.0),
        SILKSCREEN,
    );
    resp.clicked()
}

/// Classic Roland illuminated rectangular tactile switch with top LED slit.
fn hardware_button(ui: &mut Ui, rect: Rect, label: &str, active: bool, led_color: Color32) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    let p = ui.painter();
    let bg = if active {
        BTN_ON_BG
    } else if resp.hovered() {
        Color32::from_rgb(48, 52, 59)
    } else {
        BTN_OFF_BG
    };
    p.rect_filled(rect, CornerRadius::same(2), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0_f32, if active { SILK_DIM } else { PANEL_LINE }),
        StrokeKind::Inside,
    );

    // Top LED bar
    let led_r = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.top() + 3.0),
        Vec2::new((rect.width() - 12.0).max(8.0), 3.0),
    );
    p.rect_filled(
        led_r,
        CornerRadius::ZERO,
        if active {
            led_color
        } else {
            Color32::from_rgb(28, 30, 34)
        },
    );

    p.text(
        Pos2::new(rect.center().x, rect.center().y + 2.5),
        Align2::CENTER_CENTER,
        label,
        font_bold(10.0),
        if active { SILKSCREEN } else { SILK_DIM },
    );
    resp.clicked()
}

/// Classic 6-LED input level meter (`-20 .. +10 dB`).
fn draw_led_meter(p: &egui::Painter, rect: Rect, peak_lin: f32) {
    let db = if peak_lin > 1.0e-5 {
        20.0 * peak_lin.log10()
    } else {
        -60.0
    };
    let thresholds = [-24.0_f32, -16.0, -10.0, -5.0, -1.5, 0.5];
    let gap = 4.0;
    let cw = (rect.width() - gap * 5.0) / 6.0;
    for (i, &th) in thresholds.iter().enumerate() {
        let lit = db >= th;
        let col = if i == 5 {
            if lit { LED_RED } else { LED_RED_OFF }
        } else if i == 4 {
            if lit {
                LED_AMBER
            } else {
                Color32::from_rgb(56, 44, 18)
            }
        } else if lit {
            LED_GREEN
        } else {
            LED_GREEN_DIM
        };
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * (cw + gap), rect.top()),
            Vec2::new(cw, rect.height() - 8.0),
        );
        p.rect_filled(r, CornerRadius::same(1), col);
    }
    p.text(
        Pos2::new(rect.left(), rect.bottom() - 2.0),
        Align2::LEFT_CENTER,
        "-20",
        font_reg(8.0),
        SILK_DIM,
    );
    p.text(
        Pos2::new(rect.right(), rect.bottom() - 2.0),
        Align2::RIGHT_CENTER,
        "CLIP",
        font_reg(8.0),
        SILK_DIM,
    );
}

/// Classic Roland rotary knob with 270° sweep, optional unity tick, drag/wheel/double-click.
#[allow(clippy::too_many_arguments)]
fn hardware_knob(
    ui: &mut Ui,
    ctx: &PluginContext<DelaylandParams>,
    rect: Rect,
    param_id: u32,
    label: &str,
    value_str: &str,
    norm: f64,
    default_norm: f64,
    unity_mark: Option<(f32, Color32)>,
) {
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    if resp.drag_started() {
        ctx.begin_edit(param_id);
    }
    if resp.dragged() {
        let dy = -resp.drag_delta().y as f64;
        let scale = if ui.input(|i| i.modifiers.shift) {
            0.0012
        } else {
            0.005
        };
        ctx.set_param(param_id, (norm + dy * scale).clamp(0.0, 1.0));
    }
    if resp.drag_stopped() {
        ctx.end_edit(param_id);
    }
    if resp.double_clicked() {
        ctx.automate(param_id, default_norm);
    }
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let step = if ui.input(|i| i.modifiers.shift) {
                0.005
            } else {
                0.02
            };
            ctx.automate(
                param_id,
                (norm + f64::from(scroll.signum()) * step).clamp(0.0, 1.0),
            );
        }
    }

    let p = ui.painter();
    let r = (rect.width().min(rect.height() - 32.0) * 0.44).clamp(18.0, 26.0);
    let center = Pos2::new(rect.center().x, rect.top() + r + 14.0);

    // Optional unity reference tick (FB=80 red, OUT=60 green)
    let start_ang = 135.0_f32.to_radians();
    let sweep = 270.0_f32.to_radians();
    if let Some((u_t, u_col)) = unity_mark {
        let a = start_ang + u_t * sweep;
        p.line_segment(
            [
                Pos2::new(
                    center.x + (r + 3.0) * a.cos(),
                    center.y + (r + 3.0) * a.sin(),
                ),
                Pos2::new(
                    center.x + (r + 8.0) * a.cos(),
                    center.y + (r + 8.0) * a.sin(),
                ),
            ],
            Stroke::new(2.0_f32, u_col),
        );
    }

    // Knob skirt & cap
    p.circle_filled(center, r, KNOB_BODY);
    p.circle_stroke(center, r, Stroke::new(1.5_f32, KNOB_RIM));
    p.circle_filled(center, r * 0.72, KNOB_CAP);

    // White pointer line
    let ang = start_ang + (norm.clamp(0.0, 1.0) as f32) * sweep;
    p.line_segment(
        [
            Pos2::new(
                center.x + r * 0.25 * ang.cos(),
                center.y + r * 0.25 * ang.sin(),
            ),
            Pos2::new(
                center.x + (r - 2.0) * ang.cos(),
                center.y + (r - 2.0) * ang.sin(),
            ),
        ],
        Stroke::new(2.5_f32, SILKSCREEN),
    );

    p.text(
        Pos2::new(center.x, rect.top() + 5.0),
        Align2::CENTER_CENTER,
        label,
        font_bold(9.5),
        SILKSCREEN,
    );
    p.text(
        Pos2::new(center.x, center.y + r + 11.0),
        Align2::CENTER_CENTER,
        value_str,
        font_reg(10.0),
        LED_GREEN,
    );
}

/// Compact hardware horizontal slider.
#[allow(clippy::too_many_arguments)]
fn hardware_slider(
    ui: &mut Ui,
    ctx: &PluginContext<DelaylandParams>,
    rect: Rect,
    param_id: u32,
    label: &str,
    value_str: &str,
    norm: f64,
    default_norm: f64,
) {
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let bar = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - 8.0),
        Pos2::new(rect.right(), rect.bottom() - 2.0),
    );
    if resp.drag_started() {
        ctx.begin_edit(param_id);
    }
    if resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if ui.input(|i| i.modifiers.shift) {
                let dx = resp.drag_delta().x as f64;
                ctx.set_param(param_id, (norm + dx * 0.0012).clamp(0.0, 1.0));
            } else {
                let t = ((pos.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
                ctx.set_param(param_id, f64::from(t));
            }
        }
    }
    if resp.drag_stopped() {
        ctx.end_edit(param_id);
    }
    if resp.clicked() && !resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
            ctx.automate(param_id, f64::from(t));
        }
    }
    if resp.double_clicked() {
        ctx.automate(param_id, default_norm);
    }

    let p = ui.painter();
    p.text(
        Pos2::new(rect.left(), rect.top() + 8.0),
        Align2::LEFT_CENTER,
        label,
        font_bold(9.5),
        SILK_DIM,
    );
    p.text(
        Pos2::new(rect.right(), rect.top() + 8.0),
        Align2::RIGHT_CENTER,
        value_str,
        font_reg(10.0),
        LED_GREEN,
    );

    p.rect_filled(bar, CornerRadius::same(1), LED_WINDOW_BG);
    let fill_w = bar.width() * norm.clamp(0.0, 1.0) as f32;
    let fill = Rect::from_min_size(bar.min, Vec2::new(fill_w, bar.height()));
    p.rect_filled(fill, CornerRadius::same(1), ROLAND_ACCENT);
}
