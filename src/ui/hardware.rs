//! Photographic rack face with a separate utility strip for studio controls.
mod face;
use crate::factory::{FACTORY_PRESETS, recall_memory_in_ui, recall_panel};
use crate::memory::PanelSetting;
use crate::params::{DelaylandParams, OutputRouting, UnigainLevel, sanitize_bpm};
use crate::ui::look::{JOST_REGULAR_BYTES, install_fonts};
use egui::{Color32 as C, Rect, Sense, Stroke, StrokeKind, Ui};
use face::{CYAN, Face, GREEN, Photos, RED, SILVER};
use std::sync::Arc;
use truce::prelude::*;
use truce_core::editor::{Editor, PluginContext};
use truce_egui::{EditorUi, EguiEditor};

type Host = PluginContext<DelaylandParams>;
const BACK: C = C::from_rgb(23, 23, 26);

pub fn build_hardware_editor(params: Arc<DelaylandParams>) -> Box<dyn Editor> {
    rack_editor(params, false)
}

pub(crate) fn rack_editor(params: Arc<DelaylandParams>, browser: bool) -> Box<dyn Editor> {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACK;
    visuals.window_fill = BACK;
    Box::new(
        EguiEditor::with_ui(
            params,
            (1320, 224),
            Rack {
                browser,
                ..Default::default()
            },
        )
        .with_visuals(visuals)
        .with_font(JOST_REGULAR_BYTES)
        .resizable(true)
        .min_size((990, 168))
        .aspect_ratio(Some((1320, 224))),
    )
}

#[derive(Default)]
struct Rack {
    browser: bool,
    photos: Option<Photos>,
    bank_b: bool,
    slot: Option<usize>,
    library: Option<usize>,
    pressed: Option<(usize, f64)>,
    saved: Option<(usize, f64)>,
    repeat: Option<(usize, f64)>,
    meter: f32,
    displayed_expand: Option<f64>,
    initialized: bool,
}

fn hit(ui: &Ui, r: Rect, id: impl std::hash::Hash, drag: bool) -> egui::Response {
    let resp = ui.interact(
        r,
        ui.id().with(id),
        if drag {
            Sense::click_and_drag()
        } else {
            Sense::click()
        },
    );
    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(r, 1., C::from_black_alpha(57));
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 1., C::from_white_alpha(15));
    }
    resp.on_hover_cursor(if drag {
        egui::CursorIcon::ResizeVertical
    } else {
        egui::CursorIcon::PointingHand
    })
}

fn set_plain(ctx: &Host, id: u32, value: f64) {
    if let Some(info) = ctx.params().param_infos().iter().find(|i| i.id == id) {
        ctx.automate(id, info.range.normalize(value).clamp(0., 1.));
    }
}

fn wheel_delta(input: &egui::InputState) -> f32 {
    input
        .raw
        .events
        .iter()
        .filter_map(|event| match event {
            egui::Event::MouseWheel { delta, .. } => Some(delta.y),
            _ => None,
        })
        .sum()
}

fn drag(ctx: &Host, resp: &egui::Response, id: u32, default: f64) {
    // Accumulate below one integer step so slow movements and Shift
    // drags survive discrete host parameter rounding.
    let mut norm = ctx.get_param(id) as f64;
    let drag_id = resp.id.with("start");
    let fine = resp.ctx.input(|i| i.modifiers.shift);
    if resp.drag_started() {
        ctx.begin_edit(id);
        resp.ctx.data_mut(|data| data.insert_temp(drag_id, norm));
    }
    if resp.dragged() {
        let delta = -resp.drag_delta().y as f64 * if fine { 0.0005 } else { 0.005 };
        norm = resp.ctx.data_mut(|data| {
            let next = (data.get_temp::<f64>(drag_id).unwrap_or(norm) + delta).clamp(0., 1.);
            data.insert_temp(drag_id, next);
            next
        });
        ctx.set_param(id, norm);
    }
    if resp.drag_stopped() {
        ctx.end_edit(id);
    }
    if resp.double_clicked() {
        set_plain(ctx, id, default);
    }
    if resp.hovered() {
        let dy = resp.ctx.input(wheel_delta);
        if dy != 0. {
            ctx.automate(
                id,
                (norm + dy.signum() as f64 * if fine { 0.001 } else { 0.01 }).clamp(0., 1.),
            );
        }
    }
}

// TIME advances tenths through 9.9 ms and whole milliseconds above it.
fn next_time(ms: f64, dir: f64, fast: bool) -> f64 {
    let step = if fast {
        10.
    } else if ms < 9.999 || (dir < 0. && ms <= 10.001) {
        0.1
    } else {
        1.
    };
    ((ms / step).round() + dir) * step
}

impl EditorUi<DelaylandParams> for Rack {
    fn state_changed(&mut self, _: &Host) {
        self.initialized = false;
        self.displayed_expand = None;
        self.pressed = None;
        self.saved = None;
    }
    fn ui(&mut self, ui: &mut Ui, ctx: &Host) {
        let p = ctx.params();
        let bpm = sanitize_bpm(ctx.transport().map_or(120., |t| t.tempo));
        let now = ui.input(|i| i.time);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
        if !self.initialized {
            let panel = PanelSetting::capture(p, bpm);
            self.library = FACTORY_PRESETS.iter().position(|m| {
                panel.matches(m)
                    && p.output_mode.value() == m.output_mode
                    && p.tempo_sync.value() == m.tempo_sync
            });
            self.slot = (0..8).find(|&i| panel.matches(&p.panel_memory(i).0));
            self.bank_b = self.slot.is_some_and(|i| i >= 4);
            self.initialized = true;
        }
        let raw = ctx.get_meter(p.input_meter.id());
        self.meter = raw.max(self.meter * (-ui.input(|i| i.stable_dt) / 0.16).exp());
        let f = Face::new(ui.painter().clone(), ui.available_rect_before_wrap());
        let photos = self.photos.get_or_insert_with(|| {
            install_fonts(ui.ctx());
            Photos::load(ui.ctx())
        });
        if self.browser {
            self.grid(ui, &f, ctx);
            return;
        }
        f.chassis(photos);
        let bypass = p.bypass.value();
        let power = p.power.value();
        if hit(ui, f.rect(1200., 68., 77., 63.), "power", false)
            .on_hover_text("Power · Off clears echoes and passes dry audio")
            .clicked()
        {
            ctx.automate(p.power.id(), f64::from(!power));
        }
        if !power {
            self.meter = 0.;
            self.pressed = None;
            self.repeat = None;
            self.displayed_expand = None;
            f.input(p.input_att_db.value(), 0., false);
            f.display(0., [0; 4], false);
            self.strip(ui, &f, ctx, bpm);
            return;
        }
        f.input(p.input_att_db.value(), self.meter, bypass);
        let knob = hit(ui, f.rect(183., 29., 91., 95.), "input", true).on_hover_text(format!(
            "Input {:+.1} dB  ·  Double-click for unity",
            p.input_att_db.value()
        ));
        drag(ctx, &knob, p.input_att_db.id(), 0.);
        if hit(ui, f.rect(45., 68., 77., 63.), "bypass", false)
            .on_hover_text("Bypass · Keep the delay running")
            .clicked()
        {
            ctx.automate(p.bypass.id(), f64::from(!bypass));
        }
        let lit = |y, c| f.lamp(557.7, y, 9., 9., c);
        if ctx.get_meter(p.rate_lamp.id()) > 0.5 {
            lit(51., RED);
        }
        if ctx.get_meter(p.clock_lamp.id()) > 0.5 {
            lit(74., GREEN);
        }
        lit(96., RED);
        self.keys(ui, &f, ctx, bpm, now);

        // Owner's manual p. 9: moving VR8 with MOD on leaves the VFD
        // at its last clock measurement. Switching MOD off refreshes it.
        let ratio = f64::from(p.time_expand.value());
        if !p.mod_on.value() || p.tempo_sync.value() {
            self.displayed_expand = Some(ratio);
        }
        let expansion = *self.displayed_expand.get_or_insert(ratio);
        let ms =
            p.resolved_base_delay_ms(bpm) * if p.time_x2.value() { 2. } else { 1. } * expansion;
        let vals = [
            p.feedback.value(),
            p.delay_out.value(),
            p.mod_rate.value(),
            p.mod_depth.value(),
        ];
        f.display(ms, vals, true);
        self.rockers(ui, &f, ctx, now, ms, expansion);
        self.strip(ui, &f, ctx, bpm);
    }
}

impl Rack {
    fn keys(&mut self, ui: &Ui, f: &Face, ctx: &Host, bpm: f64, now: f64) {
        let p = ctx.params();
        let key = |i: usize, y| f.rect(301. + 49. * i as f32, y, 49., 50.);
        if hit(ui, key(0, 24.), "bank", false)
            .on_hover_text("Select bank A / B")
            .clicked()
        {
            self.bank_b = !self.bank_b;
        }
        let bank_color = if self.bank_b { GREEN } else { RED };
        f.lamp(317., 35., 11., 4., bank_color);
        let held = p.hold.value();
        for i in 0..4 {
            let slot = usize::from(self.bank_b) * 4 + i;
            let (mem, user) = p.panel_memory(slot);
            let resp = hit(ui, key(i + 1, 24.), ("memory", slot), true)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if held {
                    "Release HOLD to change memories".to_owned()
                } else {
                    format!(
                        "{} · {}\nTap to recall  ·  Hold 2 s to store",
                        mem.slot,
                        if user { "saved panel" } else { mem.name }
                    )
                });
            let mut light = self.slot == Some(slot);
            if !held && resp.is_pointer_button_down_on() && resp.contains_pointer() {
                let (_, start) = *self.pressed.get_or_insert((slot, now));
                let elapsed = now - start;
                if elapsed >= 2. && !self.saved.is_some_and(|(s, t)| s == slot && t >= start) {
                    p.store_panel(slot, bpm);
                    self.slot = Some(slot);
                    self.library = None;
                    self.saved = Some((slot, now));
                }
                f.line(
                    (305. + 49. * (i + 1) as f32, 71.),
                    (
                        305. + 49. * (i + 1) as f32 + 40. * (elapsed as f32 / 2.).min(1.),
                        71.,
                    ),
                    2.,
                    GREEN,
                );
            } else if self.pressed.is_some_and(|(s, _)| s == slot) || resp.clicked() {
                let (_, start) = self.pressed.take().unwrap_or((slot, now));
                if !held
                    && (resp.hovered() || resp.clicked())
                    && now - start < 2.
                    && !self.saved.is_some_and(|(s, t)| s == slot && t >= start)
                {
                    recall_panel(ctx, slot);
                    self.slot = Some(slot);
                    self.library = (!user).then_some(slot);
                    self.displayed_expand = None;
                }
            }
            if let Some((s, at)) = self.saved
                && s == slot
                && now - at < 0.9
            {
                light = ((now - at) * 10.) as i32 % 2 == 0;
            }
            if light {
                f.lamp(366. + 49. * i as f32, 35., 11., 4., bank_color);
            }
        }
        for (i, (id, on, name)) in [
            (p.filter.id(), p.filter.value(), "Delay filter"),
            (
                p.time_x2.id(),
                p.time_x2.value(),
                "Time ×2 · 8 kHz bandwidth",
            ),
            (
                p.delay_phase.id(),
                p.delay_phase.value(),
                "Invert delay polarity",
            ),
            (p.mod_on.id(), p.mod_on.value(), "Modulation"),
            (
                p.feedback_phase.id(),
                p.feedback_phase.value(),
                "Invert feedback polarity",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if hit(ui, key(i, 74.), name, false)
                .on_hover_text(name)
                .clicked()
            {
                ctx.automate(id, f64::from(!on));
            }
            if on {
                f.lamp(317. + 49. * i as f32, 84.5, 11., 4., RED);
            }
        }
    }

    fn rockers(&mut self, ui: &Ui, f: &Face, ctx: &Host, now: f64, ms: f64, expansion: f64) {
        let p = ctx.params();
        let ids = [
            p.delay_time_ms.id(),
            p.feedback.id(),
            p.delay_out.id(),
            p.mod_rate.id(),
            p.mod_depth.id(),
        ];
        let labels = [
            "Time",
            "Feedback · unity at 80",
            "Delay out · unity at 60",
            "Rate",
            "Depth",
        ];
        let mut down = false;
        for (i, id) in ids.into_iter().enumerate() {
            if i == 0 && p.hold.value() {
                continue;
            }
            let adjust = |dir: f64, fast: bool| {
                if i == 0 && p.tempo_sync.value() {
                    let k = p.sync_division.value().to_index() as f64;
                    set_plain(ctx, p.sync_division.id(), (k - dir).clamp(0., 13.));
                } else if i == 0 {
                    let ratio = expansion * if p.time_x2.value() { 2. } else { 1. };
                    set_plain(ctx, id, (next_time(ms, dir, fast) / ratio).clamp(0., 1500.));
                } else {
                    let val = ctx.get_param_plain(id) as f64;
                    set_plain(
                        ctx,
                        id,
                        (val + dir * if fast { 10. } else { 1. }).clamp(0., 99.),
                    );
                }
            };
            for side in 0..2 {
                let key = i * 2 + side;
                let dir = if side == 0 { 1. } else { -1. };
                let r = f.rect(940. + 44. * i as f32, 24. + 50. * side as f32, 44., 50.);
                let resp = hit(ui, r, ("rocker", key), true)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{}  ·  Hold to repeat  ·  Shift ×10", labels[i]));
                let fast = ui.input(|i| i.modifiers.shift);
                if resp.is_pointer_button_down_on() && resp.contains_pointer() {
                    down = true;
                    match self.repeat {
                        Some((k, due)) if k == key => {
                            if now >= due {
                                adjust(dir, fast);
                                self.repeat = Some((key, (due + 0.078).max(now)));
                            }
                        }
                        _ => {
                            adjust(dir, fast);
                            self.repeat = Some((key, now + 0.32));
                        }
                    }
                } else if resp.clicked() && self.repeat.is_none() {
                    adjust(dir, fast);
                }
                if resp.hovered() {
                    let wheel = ui.input(wheel_delta);
                    if wheel != 0. {
                        adjust(wheel.signum() as f64, fast);
                    }
                }
            }
            let (x, w) = [
                (628., 88.),
                (719., 48.),
                (768., 46.),
                (818., 54.),
                (874., 56.),
            ][i];
            let resp = hit(ui, f.rect(x, 47., w, 57.), ("display", id), true);
            let default = [250., 35., 30., 40., 5.][i];
            if i == 0 && p.tempo_sync.value() {
                drag(ctx, &resp, p.sync_division.id(), 5.);
            } else {
                drag(ctx, &resp, id, default);
            }
        }
        if !down {
            self.repeat = None;
        }
    }

    fn load(&mut self, ctx: &Host, index: usize) {
        recall_memory_in_ui(ctx, &FACTORY_PRESETS[index]);
        self.library = Some(index);
        self.slot = (index < 8).then_some(index);
        self.bank_b = (4..8).contains(&index);
        self.displayed_expand = None;
        self.browser = false;
    }

    fn grid(&mut self, ui: &Ui, f: &Face, ctx: &Host) {
        let held = ctx.params().hold.value();
        f.bold(103., 22., "YOSHIDELAY 3000", 18., face::AMBER);
        f.text(278., 22., "PRESET LIBRARY", 15., SILVER);
        if held {
            f.text(660., 22., "Release HOLD to load a preset", 15., CYAN);
        }
        let close = f.rect(1190., 7., 114., 30.);
        f.p.rect_filled(close, 4., C::from_gray(56));
        f.bold(1247., 22., "CLOSE   ×", 14., C::WHITE);
        if hit(ui, close, "close", false).clicked()
            || ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.browser = false;
            return;
        }
        for (i, m) in FACTORY_PRESETS.iter().enumerate() {
            let x = 15. + 215. * (i % 6) as f32;
            let y = 44. + 35. * (i / 6) as f32;
            let selected = self.library == Some(i);
            let rect = f.rect(x, y, 209., 30.);
            let accent = match m.category {
                crate::factory::PresetCategory::Factory1983 => face::AMBER,
                crate::factory::PresetCategory::BlackBoxReference => CYAN,
                crate::factory::PresetCategory::ArtistLegacy => C::from_rgb(222, 184, 255),
                crate::factory::PresetCategory::DualRack => C::from_rgb(148, 203, 255),
                crate::factory::PresetCategory::Experimental => GREEN,
                crate::factory::PresetCategory::AriwaDub => C::from_rgb(255, 149, 133),
            };
            f.p.rect_filled(
                rect,
                4.,
                if selected {
                    accent
                } else {
                    C::from_rgb(43, 44, 49)
                },
            );
            let ink = if selected { BACK } else { C::WHITE };
            f.bold(
                x + 19.,
                y + 15.,
                &format!("{:02}", i + 1),
                13.,
                if selected { BACK } else { accent },
            );
            f.line(
                (x + 35., y + 6.),
                (x + 35., y + 24.),
                1.,
                ink.gamma_multiply(0.45),
            );
            let title = m.name.to_uppercase();
            let width =
                f.p.layout_no_wrap(title.clone(), crate::ui::look::font_reg(14. * f.s), ink)
                    .size()
                    .x;
            f.text(
                x + 122.,
                y + 15.,
                &title,
                14. * (156. * f.s / width).min(1.),
                ink,
            );
            if hit(ui, rect, ("load", i), false)
                .on_hover_text(format!("{} · {}", m.category.label(), m.subtitle))
                .clicked()
                && !held
            {
                self.load(ctx, i);
                return;
            }
        }
    }

    fn strip(&mut self, ui: &Ui, f: &Face, ctx: &Host, bpm: f64) {
        let p = ctx.params();
        let hold = p.hold.value();
        let panel = PanelSetting::capture(p, bpm);
        for x in [338., 451., 615., 731., 907., 1123.] {
            f.line((x, 163.), (x, 209.), 1., C::from_gray(9));
            f.line((x + 1., 163.), (x + 1., 209.), 1., C::from_gray(53));
        }
        let button = |x, w, label: &str, active: bool| {
            let r = f.rect(x, 178., w, 31.);
            f.p.rect_filled(r.expand(1.), 3., C::from_gray(6));
            f.p.rect_filled(r, 3., C::from_gray(if active { 12 } else { 42 }));
            if !active {
                f.line((x + 2., 179.), (x + w - 2., 179.), 1., C::from_gray(85));
                f.line((x + 2., 207.), (x + w - 2., 207.), 2., C::from_gray(25));
            }
            f.p.rect_stroke(
                r,
                3.,
                Stroke::new(1.0_f32, C::from_gray(63)),
                StrokeKind::Inside,
            );
            f.text(
                x + w / 2.,
                193.,
                label,
                13.,
                if active { CYAN } else { SILVER },
            );
            hit(ui, r, ("strip", x as i32), false)
        };
        for (x, label) in [
            (182., "YOSHIDELAY 3000    /    PRESETS"),
            (394., "UNIGAIN"),
            (533., "TIME EXPAND"),
            (673., "REMOTE"),
            (819., "DAW SYNC"),
            (1015., "OUTPUT"),
            (1207., "R OFFSET"),
        ] {
            f.text(x, 165., label, 12., SILVER);
        }
        let n = FACTORY_PRESETS.len();
        let previous = button(36., 30., "<", false).clicked();
        let next = button(298., 30., ">", false).clicked();
        let title = if let Some(slot) = self.slot
            && self.library.is_none()
        {
            format!("{}   USER", FACTORY_PRESETS[slot].slot)
        } else if let Some(idx) = self.library {
            let m = &FACTORY_PRESETS[idx];
            format!(
                "{}{}",
                m.name.to_uppercase(),
                if panel.matches(m) { "" } else { "  *" }
            )
        } else {
            "MANUAL".into()
        };
        if button(69., 226., &title, true)
            .on_hover_text("Browse presets")
            .clicked()
        {
            self.browser = true;
        }
        if (previous || next) && !hold {
            let idx = self
                .library
                .or(self.slot)
                .unwrap_or(if next { n - 1 } else { 0 });
            self.load(
                ctx,
                if previous {
                    (idx + n - 1) % n
                } else {
                    (idx + 1) % n
                },
            );
        }
        let guitar = p.unigain.value() == UnigainLevel::Minus20dBm;
        if button(348., 92., if guitar { "−20 dBm" } else { "+4 dBm" }, guitar).clicked() {
            ctx.automate(p.unigain.id(), f64::from(!guitar));
        }
        let slider = |x, w, id, txt: &str, default| {
            let r = f.rect(x, 178., w, 31.);
            f.p.rect_filled(r, 3., C::from_gray(12));
            f.text(x + w / 2., 192., txt, 13., SILVER);
            let mark = x + 5. + (w - 10.) * ctx.get_param(id);
            f.line((x + 5., 205.), (x + w - 5., 205.), 1., C::from_gray(73));
            f.line((mark - 3., 205.), (mark + 3., 205.), 2., CYAN);
            let resp = hit(ui, r, ("trim", id), true).on_hover_text(
                "Drag vertically · Shift for fine adjustment · Double-click to reset",
            );
            drag(ctx, &resp, id, default);
        };
        slider(
            462.,
            142.,
            p.time_expand.id(),
            &format!("× {:.3}", p.time_expand.value()),
            1.,
        );
        let can_hold = p.snapshot_channel_with_bpm(bpm).hold_available();
        let pedal =
            button(626., 94., "HOLD", hold).on_hover_text("Freeze loop · Requires at least 20 ms");
        if pedal.clicked() && (can_hold || hold) {
            ctx.automate(p.hold.id(), f64::from(!hold));
        }
        let sync = p.tempo_sync.value();
        if button(
            742.,
            154.,
            &if sync {
                format!("{}    {:.1} BPM", p.sync_division.value().label(), bpm)
            } else {
                "FREE".into()
            },
            sync,
        )
        .on_hover_text("Toggle sync · TIME keys set the division")
        .clicked()
            && !hold
        {
            ctx.automate(p.tempo_sync.id(), f64::from(!sync));
        }
        let routing = p.output_mode.value();
        let out = match routing {
            OutputRouting::Mixed => "MIXED",
            OutputRouting::DelayOnly => "DELAY ONLY",
            OutputRouting::DualStereoInvCv => "DUAL STEREO   INV CV",
        };
        if button(918., 194., out, routing != OutputRouting::Mixed).clicked() {
            ctx.automate(
                p.output_mode.id(),
                ((routing.to_index() + 1) % 3) as f64 / 2.,
            );
        }
        slider(
            1134.,
            150.,
            p.stereo_offset_ms.id(),
            &format!("{:+.1} ms", p.stereo_offset_ms.value()),
            0.,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput, pos2, vec2};
    use truce_core::editor::ClosureBridge;

    #[test]
    fn panel_controls_store_recall_and_survive_host_state() {
        let p = Arc::new(DelaylandParams::default());
        let read = p.clone();
        let plain = p.clone();
        let write = p.clone();
        let host = Host::new(
            Arc::new(ClosureBridge {
                begin_edit: Box::new(|_| {}),
                set_param: Box::new(move |id, v| write.set_normalized(id, v)),
                end_edit: Box::new(|_| {}),
                request_resize: Box::new(|_, _| false),
                get_param: Box::new(move |id| read.get_normalized(id).unwrap()),
                get_param_plain: Box::new(move |id| plain.get_plain(id).unwrap()),
                format_param: Box::new(|_| String::new()),
                get_meter: Box::new(|_| 0.),
                get_state: Box::new(Vec::new),
                set_state: Box::new(|_| {}),
                transport: Box::new(|| None),
            }),
            p.clone(),
        );
        let gui = egui::Context::default();
        let mut rack = Rack::default();
        let mut frame = |time, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1320., 224.))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let _ = gui.run_ui(input, |ui| rack.ui(ui, &host));
        };
        frame(0., vec![]);
        let mut press = |x, y, t, duration| {
            let pos = pos2(x, y);
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frame(t, vec![Event::PointerMoved(pos), button(true)]);
            frame(t + duration, vec![]);
            frame(t + duration + 0.01, vec![button(false)]);
            frame(t + duration + 0.02, vec![]); // layout the new screen before the next click
        };
        assert!(PanelSetting::capture(&p, 120.).matches(&FACTORY_PRESETS[0]));
        press(1005., 40., 0.1, 0.04);
        assert_eq!(p.feedback.value(), 36);
        press(323., 42., 0.3, 0.04); // bank B
        press(423., 42., 0.5, 0.04); // B-2
        assert!(p.time_x2.value());
        assert!((p.effective_delay_ms() - 25.).abs() < 0.001);
        press(960., 40., 0.7, 0.04);
        assert!((p.effective_delay_ms() - 26.).abs() < 0.001);
        press(1005., 40., 0.9, 0.4);
        assert_eq!(p.feedback.value(), 42);
        press(520., 42., 1.5, 2.1); // save into B-4
        assert_eq!(p.panel_memory(7).0.feedback, 42);
        press(376., 42., 4., 0.04); // B-1
        assert_eq!(p.feedback.value(), 0);
        p.input_att_db.set_value(-5.);
        p.time_expand.set_value(1.25);
        p.output_mode.set_value(OutputRouting::DelayOnly);
        press(520., 42., 4.3, 0.04);
        assert_eq!(p.feedback.value(), 42);
        assert!((p.input_att_db.value() + 5.).abs() < 0.001);
        assert_eq!(p.output_mode.value(), OutputRouting::DelayOnly);
        assert!((p.effective_delay_ms() - 32.5).abs() < 0.001);
        let restored = DelaylandParams::default();
        restored.load_persist(&p.serialize_persist());
        assert!(PanelSetting::capture(&p, 120.).matches(&restored.panel_memory(7).0));
        assert_eq!(FACTORY_PRESETS[7].feedback, 0);
        press(180., 190., 4.4, 0.02);
        press(1240., 22., 4.5, 0.02);
        assert_eq!(p.feedback.value(), 42);
        assert_eq!(p.output_mode.value(), OutputRouting::DelayOnly);
        press(673., 190., 4.6, 0.04);
        assert!(p.hold.value());
        press(376., 42., 4.9, 0.04);
        press(960., 40., 5.2, 0.04);
        assert_eq!(p.feedback.value(), 42);
        assert!((p.effective_delay_ms() - 32.5).abs() < 0.001);
        press(673., 190., 5.5, 0.04);
        press(180., 190., 5.7, 0.04);
        press(80., 62., 5.9, 0.04);
        assert!(PanelSetting::capture(&p, 120.).matches(&FACTORY_PRESETS[0]));
        press(1005., 40., 6.1, 0.04);
        assert_eq!(p.feedback.value(), 36);
        press(180., 190., 6.4, 0.04);
        press(330., 199., 6.6, 0.04); // Brixton Aux in the fifth row
        assert_eq!(p.output_mode.value(), OutputRouting::DelayOnly);
        assert_eq!(p.effective_delay_ms(), 303.);
    }
}
