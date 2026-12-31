//! Delayland Concretism Design UI (`concretism-design` / Jardim Sonoro standard)
//! organized heuristically after the original 1983 Roland SDE-3000 front panel:
//!
//! - **Top Bar (`y = 0..92`, 5 px signature rule across full width):**
//!   `delayland` title · `< [grid] Current Preset >` (clicking the name opens the
//!   full-window 24-preset grid) · 3-light cookie (`papel / cor / noite`) & `bypass`.
//! - **Upper Band (`Stage + Digital Time Readout`):**
//!   Left `34%` = SDE-3000 Time Readout (`ms` or DAW Sync division + BPM, live
//!   clock bandwidth, interactive time slider or 14-division DAW sync matrix).
//!   Right `66%` = Live Concretist Echo Field (`figura dentro, palavras fora`).
//! - **Lower Band (Left-to-Right Roland SDE-3000 Signal Flow, 5 touching flat planes):**
//!   1. `INPUT` (6-bar flat meter, `att`, `+4 / -20 dBm`)
//!   2. `MODULATION` (Yellow Triangle `depth`, `rate`, `mod active`)
//!   3. `CLOCK & DRAM` (`daw sync`, `×1 / ×2`, `vr8 trim`, `hold freeze`)
//!   4. `FEEDBACK` (Red Square `feedback`, `filter 3-jfet`, `fb phase inv`)
//!   5. `DELAY OUT` (Blue Disk `out`, `mode: mix / wet / dual`, `out inv`, `offset`)
//! - **Preset Grid View (on-demand):** clicking the preset name turns the body into
//!   a clean 4-column concretist grid of all 24 curated presets grouped by family.
//! - **Fixed Footer:** contextual explanation of the hovered control (no floating popups).

use std::sync::Arc;

use crate::ui::look;

use egui::{Align2, CornerRadius, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2};
use truce::prelude::*;
use truce_core::editor::{Editor, PluginContext};
use truce_egui::{EguiEditor, EditorUi};

use crate::factory::{FACTORY_PRESETS, PresetCategory, recall_memory_in_ui};
use crate::params::{DelaylandParams, OutputRouting, SyncDivision, UnigainLevel, sanitize_bpm};
use crate::ui::figure::{FigureTelemetry, draw_echo_field};
use crate::ui::look::{
    LightMode, Scheme, font_bold, font_reg, install_fonts, panel_planes, rgb,
};
use crate::ui::parts::{
    KandinskyKind, capsule_toggle, choice_row, cookie_toggle, draw_input_bar_meter,
    draw_preset_sign, kandinsky_control, rail_slider,
};

/// Build the resizable concretist `EguiEditor` for Delayland (`1020 × 680`,
/// exact 6×4 = 3:2 grid ratio, minimum `760 × 520`).
pub fn build_editor(params: Arc<DelaylandParams>) -> Box<dyn Editor> {
    build_editor_for_state(params, 0, LightMode::Cor, false)
}

/// Build an editor initialized to a specific preset index, light mode, and
/// preset-grid state (used by multi-state concretism screenshot verification).
pub fn build_editor_for_state(
    params: Arc<DelaylandParams>,
    preset_idx: usize,
    light: LightMode,
    preset_grid_open: bool,
) -> Box<dyn Editor> {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = rgb(look::INK_PAPEL);
    visuals.window_fill = rgb(look::INK_PAPEL);

    let mut ui = DelaylandConcretistUi::new();
    ui.active_preset = preset_idx % FACTORY_PRESETS.len();
    ui.light = light;
    ui.preset_grid_open = preset_grid_open;

    Box::new(
        EguiEditor::with_ui(params, (1020, 680), ui)
            .with_visuals(visuals)
            .with_font(look::JOST_REGULAR_BYTES)
            .resizable(true)
            .min_size((760, 520)),
    )
}

struct DelaylandConcretistUi {
    fonts_loaded: bool,
    light: LightMode,
    active_preset: usize,
    preset_grid_open: bool,
    /// Smoothed live audio envelope (fast attack ~50%, gentle fall ~6% per frame).
    meter_env: f32,
}

impl DelaylandConcretistUi {
    fn new() -> Self {
        Self {
            fonts_loaded: false,
            light: LightMode::Cor,
            active_preset: 0,
            preset_grid_open: false,
            meter_env: 0.0,
        }
    }

    fn apply_preset(&mut self, ctx: &PluginContext<DelaylandParams>, idx: usize) {
        let idx = idx % FACTORY_PRESETS.len();
        self.active_preset = idx;
        recall_memory_in_ui(ctx, &FACTORY_PRESETS[idx]);
    }
}

impl EditorUi<DelaylandParams> for DelaylandConcretistUi {
    fn ui(&mut self, ui: &mut Ui, ctx: &PluginContext<DelaylandParams>) {
        if !self.fonts_loaded {
            install_fonts(ui.ctx());
            self.fonts_loaded = true;
        }

        // Escape closes the preset grid cleanly
        if self.preset_grid_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.preset_grid_open = false;
        }

        // 30 fps live redraw (`concretism-design/references/composicao.md`)
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));

        // Fast-attack / slow-release live input envelope (`sobe 50%, desce 6%`)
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
        let comp_norm = ctx.get_meter(ctx.params().comp_range.id()).clamp(0.0, 1.0);
        let host_bpm = sanitize_bpm(ctx.transport().map_or(120.0, |t| t.tempo));

        let preset = &FACTORY_PRESETS[self.active_preset];
        let (stage_hex, neighbor_hex) = preset.category.stage_and_panel_hex();
        let stage_scheme = Scheme::of(rgb(stage_hex));
        let (topo_scheme, largo_scheme, base_scheme) = panel_planes(rgb(neighbor_hex), self.light);

        let avail = ui.available_rect_before_wrap();
        let top_h = (avail.height() * 0.138).clamp(80.0, 96.0);
        let footer_h = 34.0;
        let line_y = avail.top() + top_h;

        let top_rect = Rect::from_min_size(avail.min, Vec2::new(avail.width(), top_h));
        let body_rect = Rect::from_min_max(
            Pos2::new(avail.left(), line_y),
            Pos2::new(avail.right(), avail.bottom() - footer_h),
        );
        let footer_rect = Rect::from_min_max(
            Pos2::new(avail.left(), avail.bottom() - footer_h),
            avail.max,
        );

        let mut hovered_hint: Option<String> = None;

        // 1. Top Bar (Title | < Preset Name (opens grid) > | 3-Light Cookie & Bypass)
        self.draw_top_bar(
            ui,
            ctx,
            top_rect,
            line_y,
            &topo_scheme,
            &stage_scheme,
            &mut hovered_hint,
        );

        // 2. Body: Either Full-Window Preset Grid OR SDE-3000 Hardware Flow
        if self.preset_grid_open {
            self.draw_preset_grid(
                ui,
                ctx,
                body_rect,
                &largo_scheme,
                &base_scheme,
                &mut hovered_hint,
            );
        } else {
            self.draw_hardware_body(
                ui,
                ctx,
                body_rect,
                &stage_scheme,
                &topo_scheme,
                &largo_scheme,
                &base_scheme,
                FigureTelemetry {
                    input_env: self.meter_env,
                    lfo_tri,
                    comp_range_norm: comp_norm,
                    host_bpm,
                },
                &mut hovered_hint,
            );
        }

        // 3. Fixed Footer Explanation Bar
        self.draw_footer(ui, footer_rect, &base_scheme, hovered_hint.as_deref());
    }
}

impl DelaylandConcretistUi {
    /// Top header bar spanning full width, terminated by the signature 5 px horizontal rule.
    #[allow(clippy::too_many_arguments)]
    fn draw_top_bar(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        line_y: f32,
        topo: &Scheme,
        stage: &Scheme,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, topo.fundo);

        let margin_x = 24.0;
        let cy = rect.center().y - 2.0;

        // Left: Brand title ("delayland") + Yoshi Ikegami 1983 subtitle
        p.text(
            Pos2::new(rect.left() + margin_x, cy - 11.0),
            Align2::LEFT_CENTER,
            "delayland",
            font_bold(24.0),
            topo.sobre,
        );
        p.text(
            Pos2::new(rect.left() + margin_x, cy + 13.0),
            Align2::LEFT_CENTER,
            "1983 digital delay · yoshi ikegami",
            font_reg(11.0),
            topo.fraco,
        );

        // Center: < [Preset Name — click for grid] >
        let preset = &FACTORY_PRESETS[self.active_preset];
        let nav_w = (rect.width() * 0.43).clamp(320.0, 460.0);
        let nav_h = 44.0;
        let nav_rect =
            Rect::from_center_size(Pos2::new(rect.center().x, cy), Vec2::new(nav_w, nav_h));

        let btn_w = 34.0;
        let prev_rect = Rect::from_min_size(nav_rect.min, Vec2::new(btn_w, nav_h));
        let next_rect = Rect::from_min_size(
            Pos2::new(nav_rect.right() - btn_w, nav_rect.top()),
            Vec2::new(btn_w, nav_h),
        );
        let name_rect = Rect::from_min_max(
            Pos2::new(prev_rect.right() + 4.0, nav_rect.top()),
            Pos2::new(next_rect.left() - 4.0, nav_rect.bottom()),
        );

        let prev_resp = ui.interact(prev_rect, ui.id().with("top_prev"), Sense::click());
        let next_resp = ui.interact(next_rect, ui.id().with("top_next"), Sense::click());
        let name_resp = ui.interact(name_rect, ui.id().with("top_preset_name"), Sense::click());

        // Previous arrow
        let prev_bg = if prev_resp.hovered() {
            topo.sobre
        } else {
            topo.baixo
        };
        let prev_fg = if prev_resp.hovered() {
            topo.fundo
        } else {
            topo.sobre
        };
        p.rect_filled(prev_rect, CornerRadius::ZERO, prev_bg);
        p.text(
            prev_rect.center(),
            Align2::CENTER_CENTER,
            "<",
            font_bold(16.0),
            prev_fg,
        );
        if prev_resp.clicked() {
            let prev = (self.active_preset + FACTORY_PRESETS.len() - 1) % FACTORY_PRESETS.len();
            self.apply_preset(ctx, prev);
        }
        if prev_resp.hovered() {
            *hovered_hint = Some("previous preset in the 24-memory library".to_string());
        }

        // Next arrow
        let next_bg = if next_resp.hovered() {
            topo.sobre
        } else {
            topo.baixo
        };
        let next_fg = if next_resp.hovered() {
            topo.fundo
        } else {
            topo.sobre
        };
        p.rect_filled(next_rect, CornerRadius::ZERO, next_bg);
        p.text(
            next_rect.center(),
            Align2::CENTER_CENTER,
            ">",
            font_bold(16.0),
            next_fg,
        );
        if next_resp.clicked() {
            let next = (self.active_preset + 1) % FACTORY_PRESETS.len();
            self.apply_preset(ctx, next);
        }
        if next_resp.hovered() {
            *hovered_hint = Some("next preset in the 24-memory library".to_string());
        }

        // Preset Name button (paints in stage color when open; shows 2x2 grid icon)
        let active_btn_bg = if self.preset_grid_open {
            stage.fundo
        } else if name_resp.hovered() {
            topo.sobre
        } else {
            topo.baixo
        };
        let active_btn_ink = if self.preset_grid_open {
            stage.sobre
        } else if name_resp.hovered() {
            topo.fundo
        } else {
            topo.sobre
        };
        let active_btn_weak = if self.preset_grid_open {
            stage.fraco
        } else if name_resp.hovered() {
            topo.fundo
        } else {
            topo.fraco
        };
        p.rect_filled(name_rect, CornerRadius::ZERO, active_btn_bg);

        // Family geometric sign on left of preset button
        let sign_rect = Rect::from_center_size(
            Pos2::new(name_rect.left() + 18.0, name_rect.center().y),
            Vec2::splat(16.0),
        );
        draw_preset_sign(p, sign_rect, preset.category, self.active_preset);

        // Preset name + index/category
        let text_left = name_rect.left() + 34.0;
        p.text(
            Pos2::new(text_left, name_rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            preset.name,
            font_bold(14.0),
            active_btn_ink,
        );
        let sub_text = if self.preset_grid_open {
            "click to return to rack".to_string()
        } else {
            format!(
                "{:02}/{} · {} · click for grid",
                self.active_preset + 1,
                FACTORY_PRESETS.len(),
                preset.category.label()
            )
        };
        p.text(
            Pos2::new(text_left, name_rect.center().y + 10.0),
            Align2::LEFT_CENTER,
            sub_text,
            font_reg(10.0),
            active_btn_weak,
        );

        // Right side of preset button: 2×2 concretist grid icon (or X when open)
        let gx = name_rect.right() - 18.0;
        let gy = name_rect.center().y;
        if self.preset_grid_open {
            p.line_segment(
                [Pos2::new(gx - 5.0, gy - 5.0), Pos2::new(gx + 5.0, gy + 5.0)],
                Stroke::new(2.0_f32, active_btn_ink),
            );
            p.line_segment(
                [Pos2::new(gx + 5.0, gy - 5.0), Pos2::new(gx - 5.0, gy + 5.0)],
                Stroke::new(2.0_f32, active_btn_ink),
            );
        } else {
            for r in 0..2 {
                for c in 0..2 {
                    let sq = Rect::from_min_size(
                        Pos2::new(gx - 6.0 + c as f32 * 7.0, gy - 6.0 + r as f32 * 7.0),
                        Vec2::splat(5.0),
                    );
                    p.rect_filled(sq, CornerRadius::ZERO, active_btn_ink);
                }
            }
        }

        if name_resp.clicked() {
            self.preset_grid_open = !self.preset_grid_open;
        }
        if name_resp.hovered() {
            *hovered_hint = Some(if self.preset_grid_open {
                "close preset grid and return to the SDE-3000 panel".to_string()
            } else {
                "open the full 24-preset grid (1983 factory, dub, rock, pop, ambient)".to_string()
            });
        }

        // Right: 3-light cookie + Bypass toggle
        let bypass_rect = Rect::from_center_size(
            Pos2::new(rect.right() - margin_x - 36.0, cy),
            Vec2::new(72.0, 28.0),
        );
        let bypass_val = ctx.params().bypass.value();
        if capsule_toggle(
            ui,
            topo,
            bypass_rect,
            "bypass",
            bypass_val,
            true,
            "smooth true bypass (5 ms equal-power crossfade)",
            hovered_hint,
        ) {
            ctx.automate(
                ctx.params().bypass.id(),
                if bypass_val { 0.0 } else { 1.0 },
            );
        }

        let cookie_center = Pos2::new(bypass_rect.left() - 28.0, cy);
        let light_active = self.light != LightMode::Papel;
        let light_sym = match self.light {
            LightMode::Papel => "P",
            LightMode::Cor => "C",
            LightMode::Noite => "N",
        };
        if cookie_toggle(
            ui,
            topo,
            cookie_center,
            15.0,
            light_active,
            light_sym,
            &format!(
                "switch light mode: papel / cor / noite (current: {})",
                match self.light { LightMode::Papel => "papel", LightMode::Cor => "cor", LightMode::Noite => "noite" }
            ),
            hovered_hint,
        ) {
            self.light = self.light.next();
        }

        // Signature 5 px horizontal rule across full width
        ui.painter().line_segment(
            [
                Pos2::new(rect.left(), line_y - 2.5),
                Pos2::new(rect.right(), line_y - 2.5),
            ],
            Stroke::new(5.0_f32, topo.sobre),
        );
    }

    /// Full-window 24-preset grid overlay (4 columns, grouped by family).
    fn draw_preset_grid(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        largo: &Scheme,
        base: &Scheme,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, largo.fundo);

        let pad_x = 24.0;
        let pad_y = 14.0;
        let inner = rect.shrink2(Vec2::new(pad_x, pad_y));

        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ScrollArea::vertical()
                .id_salt("preset_grid_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let cols = 4usize;
                    let gap = 10.0;
                    let total_w = ui.available_width();
                    let card_w = ((total_w - gap * (cols as f32 - 1.0)) / cols as f32).max(160.0);
                    let card_h = 54.0;

                    for cat in PresetCategory::ALL {
                        let (cat_hex, _) = cat.stage_and_panel_hex();
                        let cat_scheme = Scheme::of(rgb(cat_hex));

                        // Family header strip with color bar
                        let (hdr_rect, _) =
                            ui.allocate_exact_size(Vec2::new(total_w, 22.0), Sense::hover());
                        let hp = ui.painter();
                        hp.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(hdr_rect.left(), hdr_rect.center().y - 5.0),
                                Vec2::new(14.0, 10.0),
                            ),
                            CornerRadius::ZERO,
                            cat_scheme.fundo,
                        );
                        hp.text(
                            Pos2::new(hdr_rect.left() + 22.0, hdr_rect.center().y),
                            Align2::LEFT_CENTER,
                            cat.label(),
                            font_bold(12.0),
                            largo.sobre,
                        );

                        // Collect indices in this category
                        let indices: Vec<usize> = FACTORY_PRESETS
                            .iter()
                            .enumerate()
                            .filter(|(_, m)| m.category == cat)
                            .map(|(i, _)| i)
                            .collect();

                        for row_chunk in indices.chunks(cols) {
                            let (row_rect, _) = ui.allocate_exact_size(
                                Vec2::new(total_w, card_h + 6.0),
                                Sense::hover(),
                            );
                            for (col_i, &idx) in row_chunk.iter().enumerate() {
                                let mem = &FACTORY_PRESETS[idx];
                                let selected = idx == self.active_preset;
                                let card_rect = Rect::from_min_size(
                                    Pos2::new(
                                        row_rect.left() + col_i as f32 * (card_w + gap),
                                        row_rect.top(),
                                    ),
                                    Vec2::new(card_w, card_h),
                                );
                                let resp = ui.interact(
                                    card_rect,
                                    ui.id().with(("grid_preset", idx)),
                                    Sense::click(),
                                );

                                let bg = if selected {
                                    cat_scheme.fundo
                                } else if resp.hovered() {
                                    largo.sobre
                                } else {
                                    base.fundo
                                };
                                let fg = if selected {
                                    cat_scheme.sobre
                                } else if resp.hovered() {
                                    largo.fundo
                                } else {
                                    base.sobre
                                };
                                let weak = if selected {
                                    cat_scheme.fraco
                                } else if resp.hovered() {
                                    largo.fundo
                                } else {
                                    base.fraco
                                };

                                let cp = ui.painter();
                                cp.rect_filled(card_rect, CornerRadius::ZERO, bg);
                                // Left accent stripe in family color on unselected cards
                                if !selected {
                                    cp.rect_filled(
                                        Rect::from_min_size(
                                            card_rect.min,
                                            Vec2::new(4.0, card_rect.height()),
                                        ),
                                        CornerRadius::ZERO,
                                        cat_scheme.fundo,
                                    );
                                }

                                let sign_rect = Rect::from_center_size(
                                    Pos2::new(card_rect.left() + 20.0, card_rect.center().y),
                                    Vec2::splat(16.0),
                                );
                                draw_preset_sign(cp, sign_rect, cat, idx);

                                let tx = card_rect.left() + 36.0;
                                let clip = Rect::from_min_max(
                                    Pos2::new(tx, card_rect.top()),
                                    Pos2::new(card_rect.right() - 8.0, card_rect.bottom()),
                                );
                                let clipped = cp.with_clip_rect(clip);
                                clipped.text(
                                    Pos2::new(tx, card_rect.top() + 19.0),
                                    Align2::LEFT_CENTER,
                                    mem.name,
                                    font_bold(12.5),
                                    fg,
                                );
                                clipped.text(
                                    Pos2::new(tx, card_rect.top() + 37.0),
                                    Align2::LEFT_CENTER,
                                    mem.subtitle,
                                    font_reg(10.0),
                                    weak,
                                );

                                if resp.clicked() {
                                    self.apply_preset(ctx, idx);
                                    self.preset_grid_open = false;
                                }
                                if resp.hovered() {
                                    *hovered_hint = Some(format!(
                                        "{} — {} ({})",
                                        mem.name,
                                        mem.subtitle,
                                        cat.label()
                                    ));
                                }
                            }
                        }
                        ui.add_space(6.0);
                    }
                });
        });
    }

    /// Main hardware-inspired body:
    /// - Upper band (`~44%` height): Left = SDE-3000 Digital Time Display + DAW Sync
    ///   Divisions; Right = Live Concretist Echo Field (`palco`).
    /// - Lower band (`~56%` height): 5 flat touching columns following the exact
    ///   left-to-right signal flow of the 1983 Roland SDE-3000 front panel:
    ///   `INPUT` → `MODULATION` → `CLOCK & DRAM` → `FEEDBACK` → `DELAY OUT`.
    #[allow(clippy::too_many_arguments)]
    fn draw_hardware_body(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        stage: &Scheme,
        topo: &Scheme,
        largo: &Scheme,
        base: &Scheme,
        telemetry: FigureTelemetry,
        hovered_hint: &mut Option<String>,
    ) {
        let upper_h = (rect.height() * 0.44).clamp(185.0, 260.0);
        let upper_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), upper_h));
        let lower_rect =
            Rect::from_min_max(Pos2::new(rect.left(), upper_rect.bottom()), rect.max);

        // Upper Band: Left Time Readout (36%) | Right Echo Field Stage (64%)
        let readout_w = (upper_rect.width() * 0.36).clamp(300.0, 400.0);
        let readout_rect = Rect::from_min_size(upper_rect.min, Vec2::new(readout_w, upper_h));
        let stage_rect = Rect::from_min_max(
            Pos2::new(readout_rect.right(), upper_rect.top()),
            upper_rect.max,
        );

        self.draw_time_display_module(
            ui,
            ctx,
            readout_rect,
            largo,
            telemetry.host_bpm,
            hovered_hint,
        );
        self.draw_echo_stage(ui, ctx, stage_rect, stage, telemetry, hovered_hint);

        // Lower Band: 5 Hardware Modules Left-to-Right
        let w = lower_rect.width();
        let col_weights = [0.175_f32, 0.20, 0.215, 0.195, 0.215];
        let mut x = lower_rect.left();
        let mut cols = [Rect::NOTHING; 5];
        for (i, &wt) in col_weights.iter().enumerate() {
            let cw = if i == 4 {
                lower_rect.right() - x
            } else {
                w * wt
            };
            cols[i] = Rect::from_min_size(
                Pos2::new(x, lower_rect.top()),
                Vec2::new(cw, lower_rect.height()),
            );
            x += cw;
        }

        // Alternating flat planes (`base / largo / base / largo / topo`) — zero shadows/frames
        self.draw_col_input(ui, ctx, cols[0], base, hovered_hint);
        self.draw_col_modulation(ui, ctx, cols[1], largo, hovered_hint);
        self.draw_col_delay_time(ui, ctx, cols[2], base, hovered_hint);
        self.draw_col_feedback(ui, ctx, cols[3], largo, hovered_hint);
        self.draw_col_output(ui, ctx, cols[4], topo, hovered_hint);
    }

    /// Upper-left module: SDE-3000 Digital Time Display + Free Time slider OR 14-division DAW Sync grid.
    fn draw_time_display_module(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        scheme: &Scheme,
        host_bpm: f64,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, scheme.fundo);

        let pad = 20.0;
        let x0 = rect.left() + pad;
        let w = rect.width() - pad * 2.0;

        let params = ctx.params();
        let synced = params.tempo_sync.value();
        let eff_ms = params.effective_delay_ms_with_bpm(host_bpm);
        let x2 = params.time_x2.value();

        // Label + clock bandwidth
        p.text(
            Pos2::new(x0, rect.top() + 18.0),
            Align2::LEFT_CENTER,
            if synced {
                "delay time · daw sync"
            } else {
                "delay time · free ms"
            },
            font_bold(11.0),
            scheme.fraco,
        );
        let bw = if x2 { "9.3 kHz · x2" } else { "16 kHz · x1" };
        p.text(
            Pos2::new(x0 + w, rect.top() + 18.0),
            Align2::RIGHT_CENTER,
            bw,
            font_reg(10.5),
            scheme.fraco,
        );

        // Large digital readout (concretist nod to the SDE-3000's central LED display)
        let big_str = if synced {
            format!(
                "{}  ({:.0} ms)",
                params.sync_division.value().label(),
                eff_ms
            )
        } else if eff_ms >= 1000.0 {
            format!("{:.0} ms", eff_ms)
        } else {
            format!("{:.1} ms", eff_ms)
        };
        p.text(
            Pos2::new(x0, rect.top() + 50.0),
            Align2::LEFT_CENTER,
            big_str,
            font_bold(28.0),
            scheme.sobre,
        );
        if synced {
            p.text(
                Pos2::new(x0 + w, rect.top() + 52.0),
                Align2::RIGHT_CENTER,
                format!("{:.0} bpm", host_bpm),
                font_bold(12.0),
                scheme.fraco,
            );
        }

        // Control area below readout: 14-division DAW grid when synced, or wide free-time slider
        let ctrl_top = rect.top() + 80.0;
        let ctrl_h = (rect.bottom() - ctrl_top - 14.0).max(60.0);

        if synced {
            let cur_div = params.sync_division.value();
            let cols = 7usize;
            let rows = 2usize;
            let gap = 4.0;
            let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            let ch = ((ctrl_h - gap) / rows as f32).clamp(24.0, 34.0);
            for (i, &div) in SyncDivision::ALL.iter().enumerate() {
                let r = i / cols;
                let c = i % cols;
                let cell = Rect::from_min_size(
                    Pos2::new(
                        x0 + c as f32 * (cw + gap),
                        ctrl_top + r as f32 * (ch + gap),
                    ),
                    Vec2::new(cw, ch),
                );
                let resp = ui.interact(cell, ui.id().with(("sync_div", i)), Sense::click());
                let selected = div == cur_div;
                let bg = if selected {
                    scheme.sobre
                } else if resp.hovered() {
                    scheme.hovered()
                } else {
                    scheme.baixo
                };
                let fg = if selected {
                    scheme.fundo
                } else {
                    scheme.sobre
                };
                p.rect_filled(cell, CornerRadius::ZERO, bg);
                p.text(
                    cell.center(),
                    Align2::CENTER_CENTER,
                    div.label(),
                    font_bold(11.0),
                    fg,
                );
                if resp.clicked() {
                    let norm = i as f64 / (SyncDivision::ALL.len() - 1) as f64;
                    ctx.automate(params.sync_division.id(), norm);
                }
                if resp.hovered() {
                    *hovered_hint = Some(format!(
                        "sync division {} — locks heard echo to DAW tempo while keeping ×2/VR8 clock",
                        div.label()
                    ));
                }
            }
        } else {
            let sl_rect = Rect::from_min_size(Pos2::new(x0, ctrl_top + 8.0), Vec2::new(w, 46.0));
            let pid = params.delay_time_ms.id();
            let norm = f64::from(ctx.get_param(pid));
            let val_str = format!("{:.1} ms base", params.delay_time_ms.value());
            rail_slider(
                ui,
                ctx,
                scheme,
                sl_rect,
                pid,
                "base delay (0–1500 ms)",
                &val_str,
                norm,
                0.45,
                "base delay time (0–1500 ms; doubled to 3000 ms in ×2, 4500 ms with VR8)",
                hovered_hint,
            );
        }
    }

    /// Upper-right module: Live Concretist Echo Field (`palco`).
    fn draw_echo_stage(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        stage: &Scheme,
        telemetry: FigureTelemetry,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, stage.fundo);

        let fig_rect = rect.shrink2(Vec2::new(18.0, 14.0));
        draw_echo_field(p, fig_rect, stage, ctx.params(), telemetry);

        let resp = ui.interact(rect, ui.id().with("echo_stage_hover"), Sense::hover());
        if resp.hovered() {
            *hovered_hint = Some(
                "echo field: spacing = time/sync · size = feedback · wedges = 3-JFET filter · comet = unipolar LFO · mirror = dual stereo"
                    .to_string(),
            );
        }
    }

    /// Column 1: `INPUT` (Headamp TR120/121, 6-bar meter, ATT, +4/-20 dBm).
    fn draw_col_input(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        scheme: &Scheme,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, scheme.fundo);

        let pad = 16.0;
        let x0 = rect.left() + pad;
        let w = rect.width() - pad * 2.0;
        let mut y = rect.top() + 18.0;

        p.text(
            Pos2::new(x0, y),
            Align2::LEFT_CENTER,
            "input",
            font_bold(12.0),
            scheme.sobre,
        );
        p.text(
            Pos2::new(x0 + w, y),
            Align2::RIGHT_CENTER,
            "tr120",
            font_reg(10.0),
            scheme.fraco,
        );
        y += 20.0;

        // Flat 6-bar input meter
        let meter_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 16.0));
        draw_input_bar_meter(p, scheme, meter_rect, self.meter_env);
        y += 30.0;

        let params = ctx.params();

        // Input ATT slider
        let att_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 42.0));
        let att_id = params.input_att_db.id();
        rail_slider(
            ui,
            ctx,
            scheme,
            att_rect,
            att_id,
            "att",
            &format!("{:+.1} dB", params.input_att_db.value()),
            f64::from(ctx.get_param(att_id)),
            22.0 / 28.0,
            "input attenuator driving TR120 headamp and TR121 rail clipper",
            hovered_hint,
        );
        y += 60.0;

        // UNIGAIN +4 / -20 dBm
        ui.painter().text(
            Pos2::new(x0, y),
            Align2::LEFT_CENTER,
            "unigain level",
            font_reg(10.5),
            scheme.fraco,
        );
        y += 14.0;
        let uni_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 28.0));
        let uni_idx = if params.unigain.value() == UnigainLevel::Minus20dBm {
            1
        } else {
            0
        };
        if let Some(new_uni) = choice_row(
            ui,
            scheme,
            uni_rect,
            &["+4 dBm", "-20 dBm"],
            uni_idx,
            "UNIGAIN switch: -20 dBm boosts TR120 by +24 dB (classic dub preamp drive)",
            hovered_hint,
        ) {
            ctx.automate(params.unigain.id(), new_uni as f64);
        }
    }

    /// Column 2: `MODULATION` (Yellow Triangle `depth`, `rate` slider, `mod on/off`).
    fn draw_col_modulation(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        scheme: &Scheme,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, scheme.fundo);

        let pad = 16.0;
        let x0 = rect.left() + pad;
        let w = rect.width() - pad * 2.0;
        let mut y = rect.top() + 18.0;

        p.text(
            Pos2::new(x0, y),
            Align2::LEFT_CENTER,
            "modulation",
            font_bold(12.0),
            scheme.sobre,
        );
        p.text(
            Pos2::new(x0 + w, y),
            Align2::RIGHT_CENTER,
            "ba662a",
            font_reg(10.0),
            scheme.fraco,
        );
        y += 18.0;

        let params = ctx.params();

        // Yellow Triangle Kandinsky: Depth
        let tri_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 102.0));
        let depth_id = params.mod_depth.id();
        kandinsky_control(
            ui,
            ctx,
            scheme,
            tri_rect,
            KandinskyKind::TriangleCunha,
            depth_id,
            "depth",
            &format!("{}", params.mod_depth.value()),
            f64::from(ctx.get_param(depth_id)),
            30.0 / 99.0,
            "unipolar modulation depth (0–99): sweeps VCO upward only (1.0×..1.5×), shortening delay",
            hovered_hint,
        );
        y += 114.0;

        // Rate slider
        let rate_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 42.0));
        let rate_id = params.mod_rate.id();
        rail_slider(
            ui,
            ctx,
            scheme,
            rate_rect,
            rate_id,
            "rate",
            &format!("{}", params.mod_rate.value()),
            f64::from(ctx.get_param(rate_id)),
            25.0 / 99.0,
            "BA662A exponential triangle LFO rate (0–99 -> 0.05–10 Hz)",
            hovered_hint,
        );
        y += 56.0;

        // Mod ON/OFF toggle
        let mod_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 28.0));
        let mod_on = params.mod_on.value();
        if capsule_toggle(
            ui,
            scheme,
            mod_rect,
            "mod active",
            mod_on,
            false,
            "enable/disable BA662A triangle LFO modulation",
            hovered_hint,
        ) {
            ctx.automate(params.mod_on.id(), if mod_on { 0.0 } else { 1.0 });
        }
    }

    /// Column 3: `CLOCK & DRAM` (`sync`, `×1 / ×2`, `vr8`, `hold`).
    fn draw_col_delay_time(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        scheme: &Scheme,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, scheme.fundo);

        let pad = 16.0;
        let x0 = rect.left() + pad;
        let w = rect.width() - pad * 2.0;
        let mut y = rect.top() + 18.0;

        p.text(
            Pos2::new(x0, y),
            Align2::LEFT_CENTER,
            "clock & dram",
            font_bold(12.0),
            scheme.sobre,
        );
        p.text(
            Pos2::new(x0 + w, y),
            Align2::RIGHT_CENTER,
            "12+2 bit",
            font_reg(10.0),
            scheme.fraco,
        );
        y += 22.0;

        let params = ctx.params();

        // DAW Sync toggle
        let sync_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 30.0));
        let synced = params.tempo_sync.value();
        if capsule_toggle(
            ui,
            scheme,
            sync_rect,
            "daw tempo sync",
            synced,
            false,
            "lock delay time to DAW BPM using the 14 classic note divisions above",
            hovered_hint,
        ) {
            ctx.automate(params.tempo_sync.id(), if synced { 0.0 } else { 1.0 });
        }
        y += 42.0;

        // Range ×1 / ×2
        ui.painter().text(
            Pos2::new(x0, y),
            Align2::LEFT_CENTER,
            "time range",
            font_reg(10.5),
            scheme.fraco,
        );
        y += 12.0;
        let rng_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 28.0));
        let x2_idx = if params.time_x2.value() { 1 } else { 0 };
        if let Some(new_x2) = choice_row(
            ui,
            scheme,
            rng_rect,
            &["x1 · 16k", "x2 · 9.3k"],
            x2_idx,
            "×1 = 16 kHz LPF-1 (0–1500 ms) · ×2 = halved VSR clock & 9.3 kHz LPF-2 (0–3000 ms)",
            hovered_hint,
        ) {
            ctx.automate(params.time_x2.id(), new_x2 as f64);
        }
        y += 44.0;

        // VR8 Clock Trim
        let vr8_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 42.0));
        let vr8_id = params.time_expand.id();
        rail_slider(
            ui,
            ctx,
            scheme,
            vr8_rect,
            vr8_id,
            "vr8 trim",
            &format!("×{:.2}", params.time_expand.value()),
            f64::from(ctx.get_param(vr8_id)),
            0.0,
            "internal VR8 clock trim (×1.0..×1.5): slows VSR clock up to 4500 ms with vintage aliasing",
            hovered_hint,
        );
        y += 56.0;

        // HOLD Freeze
        let hold_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 30.0));
        let hold_val = params.hold.value();
        if capsule_toggle(
            ui,
            scheme,
            hold_rect,
            "hold freeze",
            hold_val,
            true,
            "hardware HOLD: freezes DRAM buffer and loops it infinitely (varispeed playable via time/VR8)",
            hovered_hint,
        ) {
            ctx.automate(params.hold.id(), if hold_val { 0.0 } else { 1.0 });
        }
    }

    /// Column 4: `FEEDBACK` (Red Square `feedback`, 3-JFET `filter`, `fb phase`).
    fn draw_col_feedback(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        scheme: &Scheme,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, scheme.fundo);

        let pad = 16.0;
        let x0 = rect.left() + pad;
        let w = rect.width() - pad * 2.0;
        let mut y = rect.top() + 18.0;

        p.text(
            Pos2::new(x0, y),
            Align2::LEFT_CENTER,
            "feedback",
            font_bold(12.0),
            scheme.sobre,
        );
        p.text(
            Pos2::new(x0 + w, y),
            Align2::RIGHT_CENTER,
            "3-jfet",
            font_reg(10.0),
            scheme.fraco,
        );
        y += 18.0;

        let params = ctx.params();

        // Red Square Kandinsky: Feedback
        let sq_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 102.0));
        let fb_id = params.feedback.id();
        kandinsky_control(
            ui,
            ctx,
            scheme,
            sq_rect,
            KandinskyKind::SquareSala,
            fb_id,
            "feedback",
            &format!("{}", params.feedback.value()),
            f64::from(ctx.get_param(fb_id)),
            35.0 / 99.0,
            "feedback (0–99): 80 = exact unity; >80 enters authentic dub self-oscillation",
            hovered_hint,
        );
        y += 118.0;

        // 3-JFET Filter toggle
        let flt_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 30.0));
        let flt_val = params.filter.value();
        if capsule_toggle(
            ui,
            scheme,
            flt_rect,
            "filter 3-jfet",
            flt_val,
            false,
            "3-JFET FILTER (TR23 HF loop darkening + TR76 -9.9 dB LF shelf + TR44 48 Hz HPF)",
            hovered_hint,
        ) {
            ctx.automate(params.filter.id(), if flt_val { 0.0 } else { 1.0 });
        }
        y += 42.0;

        // Feedback Phase
        let fbp_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 28.0));
        let fbp_val = params.feedback_phase.value();
        if capsule_toggle(
            ui,
            scheme,
            fbp_rect,
            "fb phase inv",
            fbp_val,
            false,
            "invert feedback loop polarity (hollow flanging & Ariwa dub texture)",
            hovered_hint,
        ) {
            ctx.automate(params.feedback_phase.id(), if fbp_val { 0.0 } else { 1.0 });
        }
    }

    /// Column 5: `DELAY OUT` (Blue Disk `out`, `mode: mix / wet / dual`, `out inv`, `offset`).
    fn draw_col_output(
        &mut self,
        ui: &mut Ui,
        ctx: &PluginContext<DelaylandParams>,
        rect: Rect,
        scheme: &Scheme,
        hovered_hint: &mut Option<String>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, scheme.fundo);

        let pad = 16.0;
        let x0 = rect.left() + pad;
        let w = rect.width() - pad * 2.0;
        let mut y = rect.top() + 18.0;

        p.text(
            Pos2::new(x0, y),
            Align2::LEFT_CENTER,
            "delay out",
            font_bold(12.0),
            scheme.sobre,
        );
        p.text(
            Pos2::new(x0 + w, y),
            Align2::RIGHT_CENTER,
            "dual unit",
            font_reg(10.0),
            scheme.fraco,
        );
        y += 18.0;

        let params = ctx.params();

        // Blue Disk Kandinsky: Delay Out
        let dk_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 96.0));
        let out_id = params.delay_out.id();
        kandinsky_control(
            ui,
            ctx,
            scheme,
            dk_rect,
            KandinskyKind::CircleMetades,
            out_id,
            "out",
            &format!("{}", params.delay_out.value()),
            f64::from(ctx.get_param(out_id)),
            60.0 / 99.0,
            "delay output level (0–99): 60 = exact unity gain (hardware reference)",
            hovered_hint,
        );
        y += 104.0;

        // Output Routing: Mix | Wet | Dual
        let mode_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 26.0));
        let mode_idx = match params.output_mode.value() {
            OutputRouting::Mixed => 0,
            OutputRouting::DelayOnly => 1,
            OutputRouting::DualStereoInvCv => 2,
        };
        if let Some(new_mode) = choice_row(
            ui,
            scheme,
            mode_rect,
            &["mix", "wet", "dual"],
            mode_idx,
            "output routing: Mix Out | Delay Only (send/return) | Dual Stereo (twin SDE-3000 INV CV)",
            hovered_hint,
        ) {
            ctx.automate(params.output_mode.id(), new_mode as f64 / 2.0);
        }
        y += 34.0;

        // Out Phase Inv
        let dp_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 26.0));
        let dp_val = params.delay_phase.value();
        if capsule_toggle(
            ui,
            scheme,
            dp_rect,
            "delay phase inv",
            dp_val,
            false,
            "invert delayed output polarity (TR78 180° comb-filter cancellation)",
            hovered_hint,
        ) {
            ctx.automate(params.delay_phase.id(), if dp_val { 0.0 } else { 1.0 });
        }
        y += 34.0;

        // Stereo Offset slider
        let off_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 40.0));
        let off_id = params.stereo_offset_ms.id();
        rail_slider(
            ui,
            ctx,
            scheme,
            off_rect,
            off_id,
            "r offset",
            &format!("{:+.1} ms", params.stereo_offset_ms.value()),
            f64::from(ctx.get_param(off_id)),
            0.5,
            "right-channel delay offset (±500 ms: micro-shift widening or EVH 400/800 ms dual rig)",
            hovered_hint,
        );
    }

    /// Fixed footer explanation line (never floating tooltips).
    fn draw_footer(
        &self,
        ui: &mut Ui,
        rect: Rect,
        scheme: &Scheme,
        hovered_hint: Option<&str>,
    ) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, scheme.fundo);
        p.line_segment(
            [
                Pos2::new(rect.left(), rect.top()),
                Pos2::new(rect.right(), rect.top()),
            ],
            Stroke::new(1.0_f32, scheme.baixo),
        );

        let text = hovered_hint.unwrap_or(
            "roland sde-3000 (1983) · input > modulation > clock & dram > feedback > delay out · click preset name for grid",
        );
        p.text(
            Pos2::new(rect.left() + 24.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            font_reg(11.0),
            scheme.fraco,
        );
    }
}
