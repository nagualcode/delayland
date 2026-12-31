//! Concretism Design visual system for Delayland:
//! exact port of `concretism-design/scripts/esquema.py` (`Scheme::of`, `planes`,
//! `chao`), WCAG 2.0 contrast calculation, the 11 Jardim Sonoro house inks,
//! Jost (Regular + Bold) + Inter-signs font registration, and damped springs.

use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId};

// ============================================================================
// The 11 Jardim Sonoro House Inks (`concretism-design/references/cor.md`)
// ============================================================================

pub const INK_PAPEL: u32 = 0xEDE5D2;
pub const INK_TINTA: u32 = 0x23211D;
pub const INK_BRANCO: u32 = 0xF7F3EA;
pub const INK_NOITE: u32 = 0x17181B;
pub const INK_NOITE_DEEP: u32 = 0x0F1012;
pub const INK_VERMELHO: u32 = 0xC8402F;
pub const INK_LARANJA: u32 = 0xD9742B;
pub const INK_AMARELO: u32 = 0xE6B73E;
pub const INK_VERDE: u32 = 0x0B8F86;
pub const INK_AZUL: u32 = 0x1F4C96;
pub const INK_CEU: u32 = 0x86BCC9;
pub const INK_ROSA: u32 = 0xCE6A9B;
pub const INK_VIOLETA: u32 = 0x5F4C9E;

pub const JOST_REGULAR_BYTES: &[u8] = include_bytes!("../../assets/fonts/Jost-Regular.ttf");
const JOST_BOLD_BYTES: &[u8] = include_bytes!("../../assets/fonts/Jost-Bold.ttf");
const INTER_SIGNS_BYTES: &[u8] = include_bytes!("../../assets/fonts/Inter-signs.ttf");

/// Install Jost Regular (`Proportional`) and Jost Bold (`Monospace`) with
/// `Inter-signs` fallback into `egui::Context`.
///
/// Binding Bold to the built-in `Monospace` family guarantees zero panics on
/// frame 0 (before `set_fonts` takes effect on frame 1) while giving true
/// two-weight Jost typography across every live DAW frame.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "jost-regular".to_owned(),
        Arc::new(FontData::from_static(JOST_REGULAR_BYTES)),
    );
    fonts.font_data.insert(
        "jost-bold".to_owned(),
        Arc::new(FontData::from_static(JOST_BOLD_BYTES)),
    );
    fonts.font_data.insert(
        "inter-signs".to_owned(),
        Arc::new(FontData::from_static(INTER_SIGNS_BYTES)),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec!["jost-regular".to_owned(), "inter-signs".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec!["jost-bold".to_owned(), "inter-signs".to_owned()],
    );

    ctx.set_fonts(fonts);
}

#[inline]
#[must_use]
pub fn font_reg(size: f32) -> FontId {
    FontId::proportional(size)
}

#[inline]
#[must_use]
pub fn font_bold(size: f32) -> FontId {
    FontId::monospace(size)
}

// ============================================================================
// Color Math (exact port of `concretism-design/scripts/esquema.py`)
// ============================================================================

#[inline]
#[must_use]
pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

#[inline]
#[must_use]
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 {
        (f32::from(x) + (f32::from(y) - f32::from(x)) * t + 0.5)
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Multiply blend of two flat concretist inks (`duas tintas, três cores`).
#[inline]
#[must_use]
pub fn overprint(a: Color32, b: Color32) -> Color32 {
    let mul = |x: u8, y: u8| -> u8 { ((u16::from(x) * u16::from(y)) / 255) as u8 };
    Color32::from_rgb(mul(a.r(), b.r()), mul(a.g(), b.g()), mul(a.b(), b.b()))
}

#[inline]
#[must_use]
fn relative_luminance(c: Color32) -> f64 {
    let chan = |v: u8| -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b())
}

#[inline]
#[must_use]
pub fn contrast_ratio(a: Color32, b: Color32) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Nearest safe text ground (`Kit.chao`): returns `c` unchanged if `papel` or
/// `tinta` already reaches WCAG 4.6:1, else steps toward black/white until safe.
#[must_use]
pub fn chao(c: Color32) -> Color32 {
    let papel = rgb(INK_PAPEL);
    let tinta = rgb(INK_TINTA);
    for k in 0..60 {
        let t = 0.01 * (k as f32);
        for target in [Color32::BLACK, Color32::WHITE] {
            let q = mix(c, target, t);
            if contrast_ratio(q, papel).max(contrast_ratio(q, tinta)) >= 4.6 {
                return q;
            }
        }
    }
    c
}

/// Computed color roles for a single concretist plane (`Scheme::of`).
///
/// Every widget reads only from `Scheme` so controls work identically across
/// all stage inks and all 3 lighting modes (`papel`, `cor`, `noite`) with
/// guaranteed WCAG >= 4.6 text contrast.
#[derive(Clone, Copy, Debug)]
pub struct Scheme {
    pub fundo: Color32,
    pub sobre: Color32,
    pub fraco: Color32,
    pub baixo: Color32,
    pub alto: Color32,
    pub azul: Color32,
    pub vermelho: Color32,
    pub amarelo: Color32,
    pub escuro: bool,
}

impl Scheme {
    #[must_use]
    pub fn of(raw_bg: Color32) -> Self {
        let g = chao(raw_bg);
        let papel = rgb(INK_PAPEL);
        let tinta = rgb(INK_TINTA);
        let branco = rgb(INK_BRANCO);

        let escuro = contrast_ratio(g, papel) >= contrast_ratio(g, tinta);
        let sobre = if escuro { papel } else { tinta };
        let forte = !escuro && relative_luminance(g) < 0.62;

        let (para, b, a) = if escuro {
            (papel, 0.13_f32, 0.30_f32)
        } else if forte {
            (branco, 0.32_f32, 0.60_f32)
        } else {
            (tinta, 0.08_f32, 0.20_f32)
        };

        let mut baixo = mix(g, para, b);
        let alto = mix(g, para, a);
        if escuro && contrast_ratio(baixo, papel) < 4.6 {
            baixo = mix(g, Color32::BLACK, 0.24);
        }

        let mut fraco = sobre;
        for k in 0..15 {
            let cand = mix(g, sobre, 0.72 + 0.02 * (k as f32));
            if contrast_ratio(cand, g).min(contrast_ratio(cand, baixo)) >= 4.6 {
                fraco = cand;
                break;
            }
        }

        let (azul, vermelho, amarelo) = if escuro {
            (rgb(0x5B8BD6), rgb(0xE8705C), rgb(0xEFC75A))
        } else {
            (rgb(INK_AZUL), rgb(INK_VERMELHO), rgb(INK_AMARELO))
        };

        Self {
            fundo: g,
            sobre,
            fraco,
            baixo,
            alto,
            azul,
            vermelho,
            amarelo,
            escuro,
        }
    }

    #[inline]
    #[must_use]
    pub fn hovered(&self) -> Color32 {
        mix(self.baixo, self.sobre, 0.08)
    }

    #[inline]
    #[must_use]
    pub fn pressed(&self) -> Color32 {
        mix(self.baixo, self.sobre, 0.14)
    }
}

/// The 3 concretist lighting modes (`0 = papel`, `1 = cor`, `2 = noite`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightMode {
    Papel,
    Cor,
    Noite,
}

impl LightMode {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Papel => Self::Cor,
            Self::Cor => Self::Noite,
            Self::Noite => Self::Papel,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Papel => "light: papel",
            Self::Cor => "light: cor",
            Self::Noite => "light: noite",
        }
    }
}

/// Compute `(topo, largo, base)` schemes for the right panel (and preset rail)
/// given the neighbor color `vizinho` and the active `LightMode`.
#[must_use]
pub fn panel_planes(vizinho: Color32, light: LightMode) -> (Scheme, Scheme, Scheme) {
    let papel = rgb(INK_PAPEL);
    let tinta = rgb(INK_TINTA);
    let branco = rgb(INK_BRANCO);
    let noite = rgb(INK_NOITE_DEEP);

    let darken_until_safe = |target: Color32, start: f32| -> Color32 {
        for k in 0..41 {
            let q = mix(vizinho, target, start + 0.02 * (k as f32));
            if contrast_ratio(q, papel) >= 6.8 {
                return q;
            }
        }
        target
    };

    let (topo_c, largo_c, base_c) = match light {
        LightMode::Papel => (vizinho, mix(branco, vizinho, 0.03), tinta),
        LightMode::Cor => {
            let largo = darken_until_safe(rgb(0x20160E), 0.50);
            (vizinho, largo, mix(largo, Color32::BLACK, 0.45))
        }
        LightMode::Noite => (
            darken_until_safe(noite, 0.40),
            mix(vizinho, noite, 0.90),
            rgb(0x08090A),
        ),
    };

    (Scheme::of(topo_c), Scheme::of(largo_c), Scheme::of(base_c))
}

/// Damped spring for tactile concretist motion (`rapida`, `media`, `lenta`).
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    vel: f32,
    damping: f32,
    stiffness: f32,
}

impl Spring {
    #[must_use]
    pub const fn new(initial: f32, damping: f32, stiffness: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            vel: 0.0,
            damping,
            stiffness,
        }
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.001, 0.05);
        let c = 2.0 * self.damping * self.stiffness.sqrt();
        let force = -self.stiffness * (self.value - self.target) - c * self.vel;
        self.vel += force * dt;
        self.value += self.vel * dt;
        if (self.value - self.target).abs() < 0.0005 && self.vel.abs() < 0.001 {
            self.value = self.target;
            self.vel = 0.0;
        }
    }
}
