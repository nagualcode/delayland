//! Concretism Design interactive components (`concretism-design/references/composicao.md`):
//!
//! - **Kandinsky Trio (`forma-valor`)**: Circle (`disco.metades` — blue), Square
//!   (`quadrado.sala` — red), Triangle (`triangulo.cunha` — yellow)
//! - **Capsule toggle**: pill in rest -> filled rounded-8 plate when chosen (shape changes!)
//! - **Round / Cookie toggle**: circle in rest -> 9-wave rotated cookie when chosen!
//! - **Choice row**: rounded outer row, square-5 inner tiles -> filled pill when selected!
//! - **Rail slider**: left name, right value, 10 px split bar!
//! - **Stage rulers**: 11 ticks + draggable disc on edge of stage!
//! - **Concretist tabs**: bold word + 4 px bar underneath!
//! - **Geometric preset signs**: 22×22 square flat icons for the preset list!

use core::f32::consts::{FRAC_PI_2, TAU};

use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use truce_core::editor::PluginContext;

use crate::factory::PresetCategory;
use crate::params::DelaylandParams;
use crate::ui::look::{
    INK_AMARELO, INK_AZUL, INK_CEU, INK_LARANJA, INK_PAPEL, INK_TINTA, INK_VERDE, INK_VERMELHO,
    INK_VIOLETA, Scheme, font_bold, font_reg, mix, rgb,
};

/// Which Kandinsky geometric form renders a `forma-valor` control.
#[derive(Clone, Copy, Debug)]
pub enum KandinskyKind {
    /// Blue circle split in two (`disco.metades`) -> Delay Out (echo mix weight).
    CircleMetades,
    /// Red nested room (`quadrado.sala`) -> Feedback (depth / runaway).
    SquareSala,
    /// Yellow opening wedge (`triangulo.cunha`) -> Mod Depth (sweep opening).
    TriangleCunha,
}

/// Interactive Kandinsky geometric control (`forma-valor`), supporting vertical/horizontal
/// drag, Shift fine drag, mouse wheel, and double-click reset to default.
#[allow(clippy::too_many_arguments)]
pub fn kandinsky_control(
    ui: &mut Ui,
    ctx: &PluginContext<DelaylandParams>,
    scheme: &Scheme,
    rect: Rect,
    kind: KandinskyKind,
    param_id: u32,
    name: &str,
    value_text: &str,
    norm: f64,
    default_norm: f64,
    hint: &str,
    hovered_hint: &mut Option<String>,
) {
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        *hovered_hint = Some(hint.to_owned());
    }

    handle_continuous_gesture(ui, ctx, &resp, param_id, norm, default_norm, true);

    let p = ui.painter();
    let label_h = 34.0;
    let shape_side = (rect.width().min(rect.height() - label_h) - 6.0).clamp(40.0, 86.0);
    let shape_center = Pos2::new(rect.center().x, rect.top() + shape_side * 0.5 + 2.0);
    let shape_rect = Rect::from_center_size(shape_center, Vec2::splat(shape_side));
    let t = norm.clamp(0.0, 1.0) as f32;

    match kind {
        KandinskyKind::CircleMetades => {
            // `disco.metades`: blue & paper/alto split at x = left + t * width
            let r = shape_side * 0.48;
            let fill_active = scheme.azul;
            let fill_rest = scheme.alto;
            p.circle_filled(shape_center, r, fill_rest);

            // Clipped vertical slice of the circle for exact concrete split
            let steps = 40;
            let split_x = shape_center.x + (t * 2.0 - 1.0) * r;
            let mut poly = Vec::with_capacity(steps + 2);
            for i in 0..=steps {
                let ang = -FRAC_PI_2 + (i as f32 / steps as f32) * core::f32::consts::PI;
                let px = shape_center.x + r * ang.cos();
                let py = shape_center.y + r * ang.sin();
                if px >= split_x {
                    poly.push(Pos2::new(px, py));
                }
            }
            if split_x < shape_center.x + r {
                let dx = (split_x - shape_center.x).clamp(-r, r);
                let dy = (r * r - dx * dx).max(0.0).sqrt();
                poly.push(Pos2::new(split_x, shape_center.y + dy));
                poly.push(Pos2::new(split_x, shape_center.y - dy));
            }
            if poly.len() >= 3 {
                p.add(Shape::convex_polygon(poly, fill_active, Stroke::NONE));
            }
            // Crisp vertical dividing hair in background ink (like manual p. 40!)
            if t > 0.04 && t < 0.96 {
                let dx = (split_x - shape_center.x).clamp(-r, r);
                let dy = (r * r - dx * dx).max(0.0).sqrt();
                p.line_segment(
                    [
                        Pos2::new(split_x, shape_center.y - dy),
                        Pos2::new(split_x, shape_center.y + dy),
                    ],
                    Stroke::new(2.0_f32, scheme.fundo),
                );
            }
            if resp.hovered() || resp.dragged() {
                p.circle_stroke(shape_center, r + 2.5, Stroke::new(2.0_f32, scheme.sobre));
            }
        }
        KandinskyKind::SquareSala => {
            // `quadrado.sala`: perspective room walls shrinking inner square as t grows!
            let outer = shape_rect.shrink(2.0);
            p.rect_filled(outer, CornerRadius::ZERO, scheme.vermelho);

            let inner_frac = 0.86 - 0.56 * t;
            let inner = Rect::from_center_size(shape_center, outer.size() * inner_frac);
            // Four corner perspective lines
            let stroke = Stroke::new(1.8_f32, scheme.fundo);
            p.line_segment([outer.left_top(), inner.left_top()], stroke);
            p.line_segment([outer.right_top(), inner.right_top()], stroke);
            p.line_segment([outer.left_bottom(), inner.left_bottom()], stroke);
            p.line_segment([outer.right_bottom(), inner.right_bottom()], stroke);

            // Inner wall: turns bright paper/sobre in normal range, shifts warm/urgent above 80% (runaway!)
            let inner_col = if t > 0.808 {
                rgb(INK_VERMELHO)
            } else {
                scheme.alto
            };
            p.rect_filled(inner, CornerRadius::ZERO, inner_col);
            p.rect_stroke(inner, CornerRadius::ZERO, stroke, StrokeKind::Inside);

            if resp.hovered() || resp.dragged() {
                p.rect_stroke(
                    outer.expand(2.5),
                    CornerRadius::ZERO,
                    Stroke::new(2.0_f32, scheme.sobre),
                    StrokeKind::Outside,
                );
            }
        }
        KandinskyKind::TriangleCunha => {
            // `triangulo.cunha`: equilateral yellow triangle with opening inner light cone!
            let r = shape_rect.shrink(2.0);
            let apex = Pos2::new(r.center().x, r.top());
            let bl = Pos2::new(r.left(), r.bottom());
            let br = Pos2::new(r.right(), r.bottom());

            p.add(Shape::convex_polygon(
                vec![apex, br, bl],
                scheme.alto,
                Stroke::NONE,
            ));

            // Opening wedge proportional to t (0 = thin slit, 1 = full yellow triangle)
            let half_w = (r.width() * 0.5) * (0.08 + 0.92 * t);
            let w_l = Pos2::new(r.center().x - half_w, r.bottom());
            let w_r = Pos2::new(r.center().x + half_w, r.bottom());
            p.add(Shape::convex_polygon(
                vec![apex, w_r, w_l],
                scheme.amarelo,
                Stroke::NONE,
            ));

            if resp.hovered() || resp.dragged() {
                p.add(Shape::closed_line(
                    vec![
                        Pos2::new(apex.x, apex.y - 2.5),
                        Pos2::new(br.x + 2.5, br.y + 1.5),
                        Pos2::new(bl.x - 2.5, bl.y + 1.5),
                    ],
                    Stroke::new(2.0_f32, scheme.sobre),
                ));
            }
        }
    }

    // Name in bold, value below (exact typography hierarchy from manual p. 40)
    p.text(
        Pos2::new(rect.center().x, shape_rect.bottom() + 10.0),
        Align2::CENTER_CENTER,
        name,
        font_bold(14.5),
        scheme.sobre,
    );
    p.text(
        Pos2::new(rect.center().x, shape_rect.bottom() + 26.0),
        Align2::CENTER_CENTER,
        value_text,
        font_reg(13.0),
        scheme.fraco,
    );
}

/// Concretist capsule toggle (`cápsula`):
/// Rest = full pill (`radius = height/2`), Chosen = filled rectangular plate (`radius = 6`)
/// with inverted ink! Changes SHAPE as well as color (readable in grayscale!).
#[allow(clippy::too_many_arguments)]
pub fn capsule_toggle(
    ui: &mut Ui,
    scheme: &Scheme,
    rect: Rect,
    label: &str,
    active: bool,
    urgent_red: bool,
    hint: &str,
    hovered_hint: &mut Option<String>,
) -> bool {
    let resp = ui.allocate_rect(rect, Sense::click());
    if resp.hovered() {
        *hovered_hint = Some(hint.to_owned());
    }

    let p = ui.painter();
    let rad = if active {
        CornerRadius::same(6)
    } else {
        CornerRadius::same((rect.height() * 0.5).round() as u8)
    };

    let (bg, fg) = if active {
        if urgent_red {
            (rgb(INK_VERMELHO), rgb(INK_PAPEL))
        } else {
            (scheme.sobre, scheme.fundo)
        }
    } else if resp.is_pointer_button_down_on() {
        (scheme.pressed(), scheme.sobre)
    } else if resp.hovered() {
        (scheme.hovered(), scheme.sobre)
    } else {
        (scheme.baixo, scheme.sobre)
    };

    p.rect_filled(rect, rad, bg);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        if active {
            font_bold(13.5)
        } else {
            font_reg(13.5)
        },
        fg,
    );
    resp.clicked()
}

/// Concretist round button (`redondo`):
/// Circle in rest -> 9-wave rotated cookie (`biscoito de nove ondas, girado 20°`) when active!
#[allow(clippy::too_many_arguments)]
pub fn cookie_toggle(
    ui: &mut Ui,
    scheme: &Scheme,
    center: Pos2,
    radius: f32,
    active: bool,
    symbol: &str,
    hint: &str,
    hovered_hint: &mut Option<String>,
) -> bool {
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.2));
    let resp = ui.allocate_rect(rect, Sense::click());
    if resp.hovered() {
        *hovered_hint = Some(hint.to_owned());
    }

    let p = ui.painter();
    let (bg, fg) = if active {
        (scheme.sobre, scheme.fundo)
    } else if resp.hovered() {
        (scheme.hovered(), scheme.sobre)
    } else {
        (scheme.baixo, scheme.sobre)
    };

    if active {
        // 9-wave scalloped cookie rotated by 20 degrees (exact Kinetophon spec!)
        let pts = 72;
        let rot = 20.0_f32.to_radians();
        let mut poly = Vec::with_capacity(pts);
        for i in 0..pts {
            let a = (i as f32 / pts as f32) * TAU + rot;
            let wave = 1.0 + 0.11 * (9.0 * a).sin();
            poly.push(Pos2::new(
                center.x + radius * wave * a.cos(),
                center.y + radius * wave * a.sin(),
            ));
        }
        p.add(Shape::convex_polygon(poly, bg, Stroke::NONE));
    } else {
        p.circle_filled(center, radius, bg);
    }

    p.text(center, Align2::CENTER_CENTER, symbol, font_bold(13.0), fg);
    resp.clicked()
}

/// Concretist choice row (`escolha`):
/// Outer caps are rounded; unselected cells have small radius (`4`), selected cell
/// morphs into a full filled pill (`radius = height/2`) with inverted ink!
#[allow(clippy::too_many_arguments)]
pub fn choice_row(
    ui: &mut Ui,
    scheme: &Scheme,
    rect: Rect,
    labels: &[&str],
    selected: usize,
    hint: &str,
    hovered_hint: &mut Option<String>,
) -> Option<usize> {
    let n = labels.len().max(1);
    let gap = 2.0;
    let cw = (rect.width() - gap * (n - 1) as f32) / n as f32;
    let pill_r = (rect.height() * 0.5).round() as u8;
    let mut clicked = None;

    for (i, &lbl) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * (cw + gap), rect.top()),
            Vec2::new(cw, rect.height()),
        );
        let resp = ui.allocate_rect(r, Sense::click());
        if resp.hovered() {
            *hovered_hint = Some(hint.to_owned());
        }
        let is_sel = i == selected;
        let corner = if is_sel {
            CornerRadius::same(pill_r)
        } else {
            CornerRadius {
                nw: if i == 0 { pill_r } else { 4 },
                sw: if i == 0 { pill_r } else { 4 },
                ne: if i + 1 == n { pill_r } else { 4 },
                se: if i + 1 == n { pill_r } else { 4 },
            }
        };
        let (bg, fg) = if is_sel {
            (scheme.sobre, scheme.fundo)
        } else if resp.hovered() {
            (scheme.hovered(), scheme.sobre)
        } else {
            (scheme.baixo, scheme.sobre)
        };
        let p = ui.painter();
        p.rect_filled(r, corner, bg);
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            lbl,
            if is_sel {
                font_bold(13.0)
            } else {
                font_reg(13.0)
            },
            fg,
        );
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Concretist rail slider (`trilho`):
/// Name on left, value on right, 10 px solid bar split cleanly at the value mark.
#[allow(clippy::too_many_arguments)]
pub fn rail_slider(
    ui: &mut Ui,
    ctx: &PluginContext<DelaylandParams>,
    scheme: &Scheme,
    rect: Rect,
    param_id: u32,
    name: &str,
    value_text: &str,
    norm: f64,
    default_norm: f64,
    hint: &str,
    hovered_hint: &mut Option<String>,
) {
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        *hovered_hint = Some(hint.to_owned());
    }

    // Horizontal direct-scrub + drag + wheel + double-click reset
    let bar_h = 10.0;
    let bar = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - bar_h - 2.0),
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
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let step = if ui.input(|i| i.modifiers.shift) {
                0.003
            } else {
                0.015
            };
            let next = (norm + f64::from(scroll.signum()) * step).clamp(0.0, 1.0);
            ctx.automate(param_id, next);
        }
    }

    let p = ui.painter();
    p.text(
        Pos2::new(rect.left(), rect.top() + 8.0),
        Align2::LEFT_CENTER,
        name,
        font_bold(13.5),
        scheme.sobre,
    );
    p.text(
        Pos2::new(rect.right(), rect.top() + 8.0),
        Align2::RIGHT_CENTER,
        value_text,
        font_reg(13.0),
        scheme.fraco,
    );

    // Split concretist rail (gap of 4 px at the value position!)
    let t = norm.clamp(0.0, 1.0) as f32;
    let split_x = bar.left() + t * bar.width();
    let gap = 4.0;
    if split_x - gap * 0.5 > bar.left() {
        let left_bar = Rect::from_min_max(
            bar.min,
            Pos2::new((split_x - gap * 0.5).min(bar.right()), bar.max.y),
        );
        p.rect_filled(left_bar, CornerRadius::same(2), scheme.sobre);
    }
    if split_x + gap * 0.5 < bar.right() {
        let right_bar = Rect::from_min_max(
            Pos2::new((split_x + gap * 0.5).max(bar.left()), bar.min.y),
            bar.max,
        );
        p.rect_filled(right_bar, CornerRadius::same(2), scheme.alto);
    }
    // Crisp vertical marker inside the split
    p.line_segment(
        [
            Pos2::new(split_x, bar.top() - 2.0),
            Pos2::new(split_x, bar.bottom() + 2.0),
        ],
        Stroke::new(2.0_f32, scheme.sobre),
    );
}

/// Concretist stage horizontal ruler (`régua` at bottom of stage):
/// 11 vertical ticks + 20 px disc + word on the right end.
#[allow(clippy::too_many_arguments)]
pub fn stage_ruler_h(
    ui: &mut Ui,
    ctx: &PluginContext<DelaylandParams>,
    scheme: &Scheme,
    rect: Rect,
    param_id: u32,
    label: &str,
    norm: f64,
    default_norm: f64,
    hint: &str,
    hovered_hint: &mut Option<String>,
) {
    let label_w = 82.0;
    let track = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top()),
        Pos2::new(
            (rect.right() - label_w).max(rect.left() + 60.0),
            rect.bottom(),
        ),
    );
    let resp = ui.allocate_rect(track.expand(4.0), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        *hovered_hint = Some(hint.to_owned());
    }

    if resp.drag_started() {
        ctx.begin_edit(param_id);
    }
    if resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
            ctx.set_param(param_id, f64::from(t));
        }
    }
    if resp.drag_stopped() {
        ctx.end_edit(param_id);
    }
    if resp.clicked() && !resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
            ctx.automate(param_id, f64::from(t));
        }
    }
    if resp.double_clicked() {
        ctx.automate(param_id, default_norm);
    }

    let p = ui.painter();
    let cy = track.center().y;
    for i in 0..11 {
        let x = track.left() + (i as f32 / 10.0) * track.width();
        let h = if i % 5 == 0 { 9.0 } else { 6.0 };
        p.line_segment(
            [Pos2::new(x, cy - h), Pos2::new(x, cy + h)],
            Stroke::new(1.5_f32, scheme.sobre),
        );
    }
    let dx = track.left() + norm.clamp(0.0, 1.0) as f32 * track.width();
    p.circle_filled(Pos2::new(dx, cy), 9.5, scheme.sobre);
    if resp.hovered() || resp.dragged() {
        p.circle_stroke(Pos2::new(dx, cy), 12.0, Stroke::new(1.8_f32, scheme.sobre));
    }

    p.text(
        Pos2::new(rect.right(), cy),
        Align2::RIGHT_CENTER,
        label,
        font_reg(13.5),
        scheme.sobre,
    );
}

/// Concretist stage vertical ruler (`régua` on right margin of stage):
/// Word at top, 11 horizontal ticks, draggable 20 px disc (bottom = 0, top = 1).
#[allow(clippy::too_many_arguments)]
pub fn stage_ruler_v(
    ui: &mut Ui,
    ctx: &PluginContext<DelaylandParams>,
    scheme: &Scheme,
    rect: Rect,
    param_id: u32,
    label: &str,
    norm: f64,
    default_norm: f64,
    hint: &str,
    hovered_hint: &mut Option<String>,
) {
    let p = ui.painter().clone();
    p.text(
        Pos2::new(rect.center().x, rect.top() + 8.0),
        Align2::CENTER_CENTER,
        label,
        font_reg(13.0),
        scheme.sobre,
    );

    let track = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + 26.0),
        Pos2::new(rect.right(), (rect.bottom() - 10.0).max(rect.top() + 66.0)),
    );
    let resp = ui.allocate_rect(track.expand(4.0), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        *hovered_hint = Some(hint.to_owned());
    }

    if resp.drag_started() {
        ctx.begin_edit(param_id);
    }
    if resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = 1.0 - ((pos.y - track.top()) / track.height().max(1.0)).clamp(0.0, 1.0);
            ctx.set_param(param_id, f64::from(t));
        }
    }
    if resp.drag_stopped() {
        ctx.end_edit(param_id);
    }
    if resp.clicked() && !resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = 1.0 - ((pos.y - track.top()) / track.height().max(1.0)).clamp(0.0, 1.0);
            ctx.automate(param_id, f64::from(t));
        }
    }
    if resp.double_clicked() {
        ctx.automate(param_id, default_norm);
    }

    let cx = track.center().x;
    for i in 0..11 {
        let y = track.top() + (i as f32 / 10.0) * track.height();
        let w = if i % 5 == 0 { 8.0 } else { 5.5 };
        p.line_segment(
            [Pos2::new(cx - w, y), Pos2::new(cx + w, y)],
            Stroke::new(1.5_f32, scheme.sobre),
        );
    }
    let dy = track.bottom() - norm.clamp(0.0, 1.0) as f32 * track.height();
    p.circle_filled(Pos2::new(cx, dy), 9.5, scheme.sobre);
    if resp.hovered() || resp.dragged() {
        p.circle_stroke(Pos2::new(cx, dy), 12.0, Stroke::new(1.8_f32, scheme.sobre));
    }
}

/// Concretist tab bar (`abas`): bold active tab with 4 px bar below.
pub fn tab_strip(
    ui: &mut Ui,
    scheme: &Scheme,
    rect: Rect,
    tabs: &[&str],
    active: usize,
) -> Option<usize> {
    let mut clicked = None;
    let w = rect.width() / tabs.len().max(1) as f32;
    for (i, &label) in tabs.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * w, rect.top()),
            Vec2::new(w, rect.height()),
        );
        let resp = ui.allocate_rect(r, Sense::click());
        let is_on = i == active;
        let p = ui.painter();
        p.text(
            Pos2::new(r.left() + 2.0, r.center().y - 2.0),
            Align2::LEFT_CENTER,
            label,
            if is_on {
                font_bold(14.5)
            } else {
                font_reg(14.5)
            },
            if is_on { scheme.sobre } else { scheme.fraco },
        );
        if is_on {
            let bar = Rect::from_min_size(
                Pos2::new(r.left() + 2.0, r.bottom() - 4.0),
                Vec2::new((r.width() - 14.0).max(20.0), 4.0),
            );
            p.rect_filled(bar, CornerRadius::ZERO, scheme.sobre);
        }
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Concretist flat geometric sign (`sinal`, 22×22 square, zero corner radius,
/// max 3 inks, distinct per preset family & index — never decorative!).
pub fn draw_preset_sign(p: &egui::Painter, rect: Rect, cat: PresetCategory, variant: usize) {
    let (bg_hex, _) = cat.stage_and_panel_hex();
    let bg = rgb(bg_hex);
    let ink = rgb(INK_TINTA);
    let paper = rgb(INK_PAPEL);
    let accent = match cat {
        PresetCategory::Factory1983 => rgb(INK_LARANJA),
        PresetCategory::BlackBoxReference => rgb(INK_CEU),
        PresetCategory::DubAriwa => rgb(INK_VERMELHO),
        PresetCategory::RockGuitar => rgb(INK_VIOLETA),
        PresetCategory::PopStudio => rgb(INK_AZUL),
        PresetCategory::AmbientRack => rgb(INK_AMARELO),
    };

    p.rect_filled(rect, CornerRadius::ZERO, bg);
    let c = rect.center();
    let s = rect.width();

    match (cat, variant % 4) {
        (PresetCategory::Factory1983, 0) => {
            // Concentric echo rings (`anel.concentrico`)
            p.circle_filled(c, s * 0.38, accent);
            p.circle_filled(c, s * 0.22, bg);
            p.circle_filled(c, s * 0.11, ink);
        }
        (PresetCategory::Factory1983, 1) => {
            // Two overlapping discs (doubling)
            p.circle_filled(Pos2::new(c.x - s * 0.14, c.y), s * 0.27, accent);
            p.circle_filled(Pos2::new(c.x + s * 0.14, c.y), s * 0.27, ink);
        }
        (PresetCategory::Factory1983, 2) => {
            // Diagonal bars (chorus/sweep)
            p.rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(c.x, rect.max.y)),
                CornerRadius::ZERO,
                rgb(INK_CEU),
            );
            p.circle_filled(c, s * 0.26, ink);
        }
        (PresetCategory::Factory1983, _) => {
            // Split wedge (flanging/slap)
            p.add(Shape::convex_polygon(
                vec![
                    rect.left_bottom(),
                    rect.right_bottom(),
                    Pos2::new(c.x, rect.top() + 2.0),
                ],
                ink,
                Stroke::NONE,
            ));
            p.circle_filled(Pos2::new(c.x, c.y + 3.0), s * 0.13, accent);
        }
        (PresetCategory::BlackBoxReference, 0) => {
            p.circle_stroke(c, s * 0.32, Stroke::new(2.0_f32, accent));
            p.circle_filled(c, s * 0.12, ink);
        }
        (PresetCategory::BlackBoxReference, 1) => {
            p.line_segment(
                [
                    Pos2::new(rect.left() + 3.0, c.y),
                    Pos2::new(rect.right() - 3.0, c.y),
                ],
                Stroke::new(2.0_f32, accent),
            );
            p.circle_filled(Pos2::new(c.x, c.y), s * 0.18, ink);
        }
        (PresetCategory::BlackBoxReference, 2) => {
            for k in 0..3 {
                let x = rect.left() + 3.0 + k as f32 * (s * 0.29);
                p.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(x, rect.top() + 4.0),
                        Pos2::new(x + s * 0.18, rect.bottom() - 4.0),
                    ),
                    CornerRadius::ZERO,
                    if k == 1 { accent } else { ink },
                );
            }
        }
        (PresetCategory::BlackBoxReference, _) => {
            p.rect_filled(rect.shrink(3.0), CornerRadius::ZERO, ink);
            p.circle_filled(c, s * 0.2, accent);
        }
        (PresetCategory::DubAriwa, 0 | 2) => {
            // Progressive scaled echo bars (`faixa.progressiva`)
            for k in 0..3 {
                let x = rect.left() + 3.0 + k as f32 * (s * 0.28);
                let h = s * (0.76 - 0.18 * k as f32);
                let r = Rect::from_min_size(
                    Pos2::new(x, rect.bottom() - h - 2.0),
                    Vec2::new(s * 0.20, h),
                );
                p.rect_filled(r, CornerRadius::ZERO, if k == 0 { ink } else { paper });
            }
        }
        (PresetCategory::DubAriwa, _) => {
            // Runaway red core inside black square
            p.rect_filled(rect.shrink(3.0), CornerRadius::ZERO, ink);
            p.circle_filled(c, s * 0.24, accent);
        }
        (PresetCategory::RockGuitar, 0 | 2) => {
            // Dual offset squares (EVH / Dual WDW)
            let q = s * 0.48;
            p.rect_filled(
                Rect::from_min_size(rect.min + Vec2::splat(2.0), Vec2::splat(q)),
                CornerRadius::ZERO,
                ink,
            );
            p.rect_filled(
                Rect::from_min_size(rect.max - Vec2::splat(q + 2.0), Vec2::splat(q)),
                CornerRadius::ZERO,
                accent,
            );
        }
        (PresetCategory::RockGuitar, _) => {
            // Dotted-eighth chevron / triangle
            p.add(Shape::convex_polygon(
                vec![
                    rect.left_top() + Vec2::new(2.0, 2.0),
                    Pos2::new(rect.right() - 2.0, c.y),
                    rect.left_bottom() + Vec2::new(2.0, -2.0),
                ],
                ink,
                Stroke::NONE,
            ));
            p.circle_filled(Pos2::new(rect.right() - 4.5, c.y), 2.5, accent);
        }
        (PresetCategory::PopStudio, _) => {
            // Mirrored semicircles (studio stereo)
            p.circle_filled(c, s * 0.36, accent);
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(c.x, rect.top() + 2.0),
                    rect.max - Vec2::splat(2.0),
                ),
                CornerRadius::ZERO,
                paper,
            );
            p.circle_filled(Pos2::new(c.x + 2.0, c.y), s * 0.16, ink);
        }
        (PresetCategory::AmbientRack, _) => {
            // Orbit ring + comet (`orbita.cometa`)
            p.circle_stroke(c, s * 0.32, Stroke::new(2.2_f32, paper));
            p.circle_filled(Pos2::new(c.x + s * 0.22, c.y - s * 0.22), s * 0.15, accent);
            p.circle_filled(c, s * 0.12, ink);
        }
    }
}

/// Shared continuous gesture handler (vertical/horizontal drag + Shift + wheel + double-click).
fn handle_continuous_gesture(
    ui: &Ui,
    ctx: &PluginContext<DelaylandParams>,
    resp: &egui::Response,
    param_id: u32,
    norm: f64,
    default_norm: f64,
    vertical_primary: bool,
) {
    if resp.drag_started() {
        ctx.begin_edit(param_id);
    }
    if resp.dragged() {
        let delta = resp.drag_delta();
        let d = if vertical_primary {
            (-delta.y + delta.x * 0.5) as f64
        } else {
            (delta.x - delta.y * 0.5) as f64
        };
        let sens = if ui.input(|i| i.modifiers.shift) {
            0.0012
        } else {
            0.0052
        };
        ctx.set_param(param_id, (norm + d * sens).clamp(0.0, 1.0));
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
                0.003
            } else {
                0.018
            };
            ctx.automate(
                param_id,
                (norm + f64::from(scroll.signum()) * step).clamp(0.0, 1.0),
            );
        }
    }
}

/// Flat concretist 6-segment input level meter (no glow, no gradients).
pub fn draw_input_bar_meter(p: &egui::Painter, scheme: &Scheme, rect: Rect, peak_lin: f32) {
    let db = if peak_lin > 1.0e-5 {
        20.0 * peak_lin.log10() + 6.0
    } else {
        -60.0
    };
    let thresholds = [-20.0, -12.0, -6.0, 0.0, 3.0, 6.0];
    let gap = 3.0;
    let w = (rect.width() - gap * 5.0) / 6.0;
    for (i, &th) in thresholds.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * (w + gap), rect.top()),
            Vec2::new(w, rect.height()),
        );
        let lit = db >= th;
        let col = if !lit {
            mix(scheme.fundo, scheme.alto, 0.65)
        } else if i >= 4 {
            rgb(INK_VERMELHO)
        } else if i == 3 {
            rgb(INK_AMARELO)
        } else {
            rgb(INK_VERDE)
        };
        p.rect_filled(r, CornerRadius::ZERO, col);
    }
}
