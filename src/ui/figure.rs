//! The Stage Live Figure (`figura viva`) for Delayland:
//!
//! Answers the core question:
//! **"How does each echo return in time, darken through the filter, and breathe in modulation?"**
//!
//! Built strictly with flat concretist inks and multiply overprinting (`duas tintas,
//! três cores`), inside the stage frame (`figura dentro, palavras fora`), with
//! zero shadows, zero gradients, and zero decorative wallpaper geometry.

use core::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke};
use truce::prelude::*;

use crate::dsp::channel::feedback_panel_to_gain;
use crate::params::{DelaylandParams, OutputRouting, sanitize_bpm};
use crate::ui::look::{
    INK_AMARELO, INK_AZUL, INK_CEU, INK_LARANJA, INK_PAPEL, INK_TINTA, INK_VERDE, INK_VERMELHO,
    INK_VIOLETA, Scheme, mix, overprint, rgb,
};

/// Live telemetry & animated state fed to the stage figure each frame.
#[derive(Clone, Copy, Debug)]
pub struct FigureTelemetry {
    pub input_env: f32,
    pub lfo_tri: f32,
    pub comp_range_norm: f32,
    pub host_bpm: f64,
}

/// Draw the Delayland concretist Echo Field strictly within `frame`.
///
/// Nothing is ever painted outside `frame`, guaranteeing that no figure ink
/// ever touches a word on the stage.
pub fn draw_echo_field(
    p: &egui::Painter,
    frame: Rect,
    stage_scheme: &Scheme,
    params: &DelaylandParams,
    tel: FigureTelemetry,
) {
    let eff_ms = params.effective_delay_ms_with_bpm(tel.host_bpm) as f32;
    let fb = params.feedback.value() as f64;
    let fb_gain = feedback_panel_to_gain(fb) as f32;
    let out_norm = (params.delay_out.value() as f32 / 99.0).clamp(0.0, 1.0);
    let mod_on = params.mod_on.value();
    let mod_depth = (params.mod_depth.value() as f32 / 99.0).clamp(0.0, 1.0);
    let filter_on = params.filter.value();
    let time_x2 = params.time_x2.value();
    let dly_inv = params.delay_phase.value();
    let fb_inv = params.feedback_phase.value();
    let hold = params.hold.value();
    let vr8 = params.time_expand.value().clamp(1.0, 1.5);
    let tempo_sync = params.tempo_sync.value();
    let mode = params.output_mode.value();
    let stereo_off = params.stereo_offset_ms.value();
    let is_dual = mode == OutputRouting::DualStereoInvCv;
    let is_runaway = fb > 80.0;

    // Pick 2 contrasting flat concretist inks against this stage ground
    // (`poucas tintas, em tamanhos bem diferentes`, `vermelho` reserved for NOW/runaway/hold!)
    let (ink_primary, ink_secondary, ink_line) = pick_figure_inks(stage_scheme);
    let ink_now = rgb(INK_VERMELHO);
    let ink_over = overprint(ink_primary, ink_secondary);

    let base_r = (frame.height() * 0.21).clamp(24.0, 68.0);
    let cx_origin = frame.left() + (base_r * 1.22).max(frame.width() * 0.17);
    let cy_axis = frame.center().y;
    let max_span_x = (frame.right() - cx_origin - base_r * 0.5).max(120.0);

    // 1. Fixed geometric reference axis (`deixe algo parado: eixo, chão, aro`)
    p.line_segment(
        [
            Pos2::new(frame.left(), cy_axis),
            Pos2::new(frame.right(), cy_axis),
        ],
        Stroke::new(2.0_f32, ink_line),
    );

    // When DAW Tempo Sync is ON, draw crisp rhythmic beat-grid ticks along the axis
    if tempo_sync {
        let bpm = sanitize_bpm(tel.host_bpm) as f32;
        let beats = params.sync_division.value().beats() as f32;
        let _ = (bpm, beats);
        let grid_n = 8;
        for g in 1..=grid_n {
            let gx = cx_origin + (g as f32 / grid_n as f32) * max_span_x;
            let tick_h = if g % 4 == 0 { 14.0 } else { 7.0 };
            p.line_segment(
                [
                    Pos2::new(gx, cy_axis - tick_h),
                    Pos2::new(gx, cy_axis + tick_h),
                ],
                Stroke::new(1.5_f32, mix(stage_scheme.fundo, ink_line, 0.55)),
            );
        }
    }

    // 2. Compute time spacing (log-compressed across 0..4500 ms so 3 ms flanger,
    //    300 ms echo, and 4500 ms VR8 ambient all read cleanly in 0..100!)
    let time_norm = ((eff_ms + 4.0).ln() - 4.0_f32.ln()) / ((4500.0_f32 + 4.0).ln() - 4.0_f32.ln());
    let time_norm = time_norm.clamp(0.0, 1.0);
    let step_x = (max_span_x * (0.065 + 0.145 * time_norm)).max(16.0);

    // Unipolar VCO modulation shift (`0 V .. -6 V` ONLY shortens delay -> pulls LEFT!)
    let mod_shift_a = if mod_on {
        -step_x * 0.333 * mod_depth * tel.lfo_tri
    } else {
        0.0
    };
    let mod_shift_b = if mod_on {
        -step_x * 0.333 * mod_depth * (1.0 - tel.lfo_tri)
    } else {
        0.0
    };

    // 3. Draw the Echo Progression (`repetir + escalar + deslocar`)
    let max_echoes: usize = 7;

    if is_dual {
        let off_frac = (stereo_off / 500.0).clamp(-0.85, 0.85);
        let right_step_x = (step_x * (1.0 + 0.45 * off_frac)).clamp(14.0, max_span_x * 0.28);
        for k in 1..=max_echoes {
            let amp = echo_amplitude(k, fb_gain, hold);
            if amp < 0.035 && k > 1 {
                break;
            }
            let x = cx_origin + (k as f32) * (right_step_x + mod_shift_b * 0.65);
            if x - base_r * 0.4 > frame.right() {
                break;
            }
            let visual_amp = amp.clamp(0.06, 1.25).powf(0.62);
            let r = (base_r * visual_amp * (0.48 + 0.52 * out_norm)).min(frame.height() * 0.34);
            let phase_sign = echo_polarity(k, dly_inv, fb_inv);
            let y_off = (r * 0.48) * (if phase_sign < 0.0 { -1.0 } else { 1.0 });
            let center = Pos2::new(x.min(frame.right() - r), cy_axis + y_off);
            let filter_cut = if filter_on {
                (k as f32 * 0.13).min(0.72)
            } else {
                0.0
            };
            draw_echo_disc(
                p,
                center,
                r,
                ink_secondary,
                stage_scheme.fundo,
                ink_line,
                out_norm,
                filter_cut,
                time_x2,
                vr8,
                true,
                k == 1,
            );
        }
    }

    // Primary (Left / Mono) Echo Train
    for k in 1..=max_echoes {
        let amp = echo_amplitude(k, fb_gain, hold);
        if amp < 0.035 && k > 1 {
            break;
        }
        let x = cx_origin + (k as f32) * (step_x + mod_shift_a * 0.65);
        if x - base_r * 0.4 > frame.right() {
            break;
        }
        let visual_amp = amp.clamp(0.06, 1.25).powf(0.62);
        let r = (base_r * visual_amp * (0.48 + 0.52 * out_norm)).min(frame.height() * 0.34);
        let phase_sign = echo_polarity(k, dly_inv, fb_inv);
        let y_off = if is_dual {
            -(r * 0.48) * (if phase_sign < 0.0 { -1.0 } else { 1.0 })
        } else if dly_inv || fb_inv {
            -(r * 0.38) * phase_sign
        } else {
            0.0
        };
        let center = Pos2::new(x.min(frame.right() - r), cy_axis + y_off);
        let filter_cut = if filter_on {
            (k as f32 * 0.13).min(0.72)
        } else {
            0.0
        };
        let fill = if is_runaway && k >= 3 {
            ink_now
        } else if is_dual && k % 2 == 0 {
            ink_over
        } else {
            ink_primary
        };
        draw_echo_disc(
            p,
            center,
            r,
            fill,
            stage_scheme.fundo,
            ink_line,
            out_norm,
            filter_cut,
            time_x2,
            vr8,
            false,
            k == 1,
        );
    }

    // 4. Origin Nucleus (Left): 12+2-bit Compander 3-Range Concentric Rings + Live Input + HOLD
    let nuc_center = Pos2::new(cx_origin, cy_axis);
    let ring_radii = [base_r * 0.96, base_r * 0.66, base_r * 0.38];
    let active_ring = if tel.comp_range_norm > 0.75 {
        0 // 0 dB full range
    } else if tel.comp_range_norm > 0.25 {
        1 // -11.73 dB mid range
    } else {
        2 // -22.61 dB low range
    };

    for (idx, &rr) in ring_radii.iter().enumerate() {
        let is_active = idx == active_ring;
        let stroke_w = if is_active { 2.8_f32 } else { 1.2_f32 };
        let col = if is_active && (hold || is_runaway) {
            ink_now
        } else if is_active {
            ink_line
        } else {
            mix(stage_scheme.fundo, ink_line, 0.42)
        };
        p.circle_stroke(nuc_center, rr, Stroke::new(stroke_w, col));
    }

    // Solid center disc: live audio pulse or HOLD frozen red core (`vermelho = agora!`)
    let pulse_r = base_r * (0.20 + 0.34 * tel.input_env.clamp(0.0, 1.0));
    if hold {
        // HOLD: inverted solid red core with hollow center ring
        p.circle_filled(nuc_center, base_r * 0.34, ink_now);
        p.circle_filled(nuc_center, base_r * 0.14, stage_scheme.fundo);
    } else if is_runaway {
        p.circle_filled(nuc_center, pulse_r.max(base_r * 0.26), ink_now);
    } else {
        p.circle_filled(nuc_center, pulse_r, ink_line);
        if tel.input_env > 0.04 {
            p.circle_filled(nuc_center, (pulse_r * 0.55).max(3.0), ink_now);
        }
    }

    // 5. Unipolar Modulation Comet (`orbita.cometa`) on the outer nucleus ring when MOD is ON
    if mod_on && mod_depth > 0.01 {
        let orb_r = base_r * 1.12;
        // Arc spans only the UPPER/LEFT unipolar quadrant (0 .. -pi*depth) -> visually proves unipolarity!
        let sweep = PI * (0.15 + 0.85 * mod_depth);
        let start_ang = -FRAC_PI_2;
        let cur_ang = start_ang - sweep * tel.lfo_tri;
        draw_arc_stroke(
            p,
            nuc_center,
            orb_r,
            start_ang - sweep,
            start_ang,
            Stroke::new(2.0_f32, ink_line),
        );
        let comet = Pos2::new(
            nuc_center.x + orb_r * cur_ang.cos(),
            nuc_center.y + orb_r * cur_ang.sin(),
        );
        p.circle_filled(comet, 5.5, ink_now);

        if is_dual {
            // Mirrored INV CV comet on the bottom half moving in 180 deg opposition!
            let cur_ang_b = FRAC_PI_2 + sweep * (1.0 - tel.lfo_tri);
            draw_arc_stroke(
                p,
                nuc_center,
                orb_r,
                FRAC_PI_2,
                FRAC_PI_2 + sweep,
                Stroke::new(1.8_f32, ink_secondary),
            );
            let comet_b = Pos2::new(
                nuc_center.x + orb_r * cur_ang_b.cos(),
                nuc_center.y + orb_r * cur_ang_b.sin(),
            );
            p.circle_filled(comet_b, 5.0, ink_secondary);
        }
    }
}

/// Echo scale factor for repetition `k >= 1`.
fn echo_amplitude(k: usize, fb_gain: f32, hold: bool) -> f32 {
    if k == 1 {
        return 1.0;
    }
    if hold {
        return 0.88;
    }
    if fb_gain <= 0.001 {
        return 0.0;
    }
    fb_gain.powi((k - 1) as i32)
}

/// Polarity (`+1` or `-1`) of repetition `k` under `DELAY PHASE` and `FEEDBACK PHASE`.
fn echo_polarity(k: usize, dly_inv: bool, fb_inv: bool) -> f32 {
    let mut s = if dly_inv { -1.0 } else { 1.0 };
    if fb_inv && k % 2 == 0 {
        s = -s;
    }
    s
}

/// Render one geometric echo disc/wedge with:
/// - `out_norm`: solid fill when audible, outline-only when `OUT == 0`
/// - `filter_cut`: progressive angular wedge removed (`TR23` HF darkening)
/// - `time_x2` & `vr8 > 1.01`: concretist horizontal age/clock slats (`retícula`)
#[allow(clippy::too_many_arguments)]
fn draw_echo_disc(
    p: &egui::Painter,
    center: Pos2,
    r: f32,
    fill: Color32,
    bg: Color32,
    line: Color32,
    out_norm: f32,
    filter_cut: f32,
    time_x2: bool,
    vr8: f32,
    is_secondary: bool,
    is_first: bool,
) {
    if out_norm < 0.02 {
        p.circle_stroke(center, r, Stroke::new(1.5_f32, line));
        return;
    }

    if filter_cut > 0.02 {
        let open_span = TAU * (1.0 - filter_cut * 0.65);
        let start = -open_span * 0.5;
        let steps = 28;
        let mut poly = Vec::with_capacity(steps + 2);
        poly.push(center);
        for i in 0..=steps {
            let a = start + (i as f32 / steps as f32) * open_span;
            poly.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
        }
        p.add(Shape::convex_polygon(poly, fill, Stroke::NONE));
    } else {
        p.circle_filled(center, r, fill);
    }

    // `TIME ×2` (21.77 kHz clock) and `VR8 > 1.0` (down to 14.5 kHz):
    // concretist horizontal age bands slicing the disc cleanly in background ink!
    let age = (if time_x2 { 0.45 } else { 0.0 } + (vr8 - 1.0) * 1.1).clamp(0.0, 1.0);
    if age > 0.1 && r > 12.0 {
        let bands = if vr8 > 1.15 { 4 } else { 2 };
        let band_h = (1.6 + age * 2.2).min(r * 0.22);
        for b in 0..bands {
            let frac = ((b as f32 + 1.0) / (bands as f32 + 1.0)) * 2.0 - 1.0;
            let y = center.y + frac * r * 0.72;
            let half_w = (r * r - (y - center.y).powi(2)).max(0.0).sqrt();
            let slat = Rect::from_center_size(
                Pos2::new(center.x, y),
                egui::vec2(half_w * 2.0 + 1.0, band_h),
            );
            p.rect_filled(slat, CornerRadius::ZERO, bg);
        }
    }

    // Crisp architectural outer ring on first echo when OUT > 60 (+0..+6 dB boost)
    if out_norm > 0.62 && !is_secondary && is_first {
        p.circle_stroke(center, r + 4.0, Stroke::new(1.8_f32, line));
    }
}

fn draw_arc_stroke(p: &egui::Painter, center: Pos2, r: f32, a0: f32, a1: f32, stroke: Stroke) {
    let steps = 28;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = a0 + (i as f32 / steps as f32) * (a1 - a0);
        pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
    }
    p.add(Shape::line(pts, stroke));
}

/// Choose 2 vivid concretist figure inks + axis ink harmonized with the stage ground.
fn pick_figure_inks(stage: &Scheme) -> (Color32, Color32, Color32) {
    let bg = stage.fundo;
    // Match against our 5 category stage grounds so every stage has high-impact
    // 3-ink graphic clarity (like Pelican covers!)
    if bg == rgb(INK_PAPEL) {
        // 1983 Factory (Papel): Roland Laranja + Azul + Tinta
        (rgb(INK_LARANJA), rgb(INK_AZUL), rgb(INK_TINTA))
    } else if bg == rgb(INK_LARANJA) {
        // Dub & Ariwa (Laranja): Amarelo + Tinta + Tinta
        (rgb(INK_AMARELO), rgb(INK_CEU), rgb(INK_TINTA))
    } else if bg == rgb(INK_AMARELO) {
        // Rock & Guitar (Amarelo): Violeta + Azul + Tinta
        (rgb(INK_VIOLETA), rgb(INK_AZUL), rgb(INK_TINTA))
    } else if bg == rgb(INK_CEU) {
        // Pop & Studio (Céu): Azul + Amarelo + Tinta
        (rgb(INK_AZUL), rgb(INK_AMARELO), rgb(INK_TINTA))
    } else {
        // Ambient & Rack (Verde): Papel + Amarelo + Tinta
        let _ = INK_VERDE;
        (rgb(INK_PAPEL), rgb(INK_AMARELO), rgb(INK_TINTA))
    }
}
