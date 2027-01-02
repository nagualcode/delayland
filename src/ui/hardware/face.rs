//! Artwork coordinates are in a 1320 × 224 rack. The two original shots
//! are sampled directly, with the moving parts and VFD drawn at display DPI.
use crate::ui::look::font_reg;
use egui::{Align2, Color32 as C, Painter, Pos2, Rect, Stroke, TextureHandle, Vec2, pos2, vec2};

pub(super) const AMBER: C = C::from_rgb(255, 167, 92);
pub(super) const RED: C = C::from_rgb(255, 28, 51);
pub(super) const GREEN: C = C::from_rgb(119, 254, 48);
pub(super) const CYAN: C = C::from_rgb(110, 255, 245);
pub(super) const SILVER: C = C::from_rgb(226, 224, 218);

pub(super) struct Photos {
    panel: TextureHandle,
    memory: TextureHandle,
}
impl Photos {
    pub fn load(ctx: &egui::Context) -> Self {
        let load = |name, bytes: &'static [u8]| {
            let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
                .read_info()
                .expect("bundled rack artwork");
            let mut data = vec![0; reader.output_buffer_size().unwrap()];
            let frame = reader.next_frame(&mut data).unwrap();
            let size = [frame.width as usize, frame.height as usize];
            let pixels = egui::ColorImage::from_rgb(size, &data);
            ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR)
        };
        Self {
            panel: load(
                "SDE panel",
                include_bytes!("../../../assets/rack/panel.png"),
            ),
            memory: load(
                "SDE keys",
                include_bytes!("../../../assets/rack/memory.png"),
            ),
        }
    }
}

pub(super) struct Face {
    pub p: Painter,
    origin: Pos2,
    pub s: f32,
}
impl Face {
    pub fn new(p: Painter, r: Rect) -> Self {
        let s = (r.width() / 1320.).min(r.height() / 224.);
        Self {
            p,
            origin: r.center() - vec2(660., 112.) * s,
            s,
        }
    }
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.s
    }
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.s)
    }
    pub fn text(&self, x: f32, y: f32, label: &str, size: f32, c: C) {
        self.p.text(
            self.at(x, y),
            Align2::CENTER_CENTER,
            label,
            font_reg((size * self.s).max(8.)),
            c,
        );
    }
    pub fn bold(&self, x: f32, y: f32, label: &str, size: f32, c: C) {
        self.p.text(
            self.at(x, y),
            Align2::CENTER_CENTER,
            label,
            crate::ui::look::font_bold((size * self.s).max(8.)),
            c,
        );
    }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), width: f32, color: C) {
        self.p.line_segment(
            [self.at(a.0, a.1), self.at(b.0, b.1)],
            Stroke::new(width * self.s, color),
        );
    }
    pub fn lamp(&self, x: f32, y: f32, w: f32, h: f32, c: C) {
        for (spread, alpha) in [(8., 0.045), (4., 0.11), (1.5, 0.25), (0., 1.)] {
            self.p.rect_filled(
                self.rect(x - w / 2., y - h / 2., w, h)
                    .expand(spread * self.s),
                (h / 2. + spread).min(w / 2.) * self.s,
                c.gamma_multiply(alpha),
            );
        }
        self.p.rect_filled(
            self.rect(x - w * 0.28, y - h * 0.29, w * 0.54, h * 0.26),
            1.,
            C::from_white_alpha(105),
        );
    }
    pub fn chassis(&self, photos: &Photos) {
        let photo = |texture: &TextureHandle, src: [f32; 4], dst: Rect, shade: u8| {
            let [x, y, x2, y2] = src;
            let uv = |u, v| pos2(u / texture.size_vec2().x, v / texture.size_vec2().y);
            self.p.image(
                texture.id(),
                dst,
                Rect::from_min_max(uv(x, y), uv(x2, y2)),
                C::from_gray(shade),
            );
        };
        // Brushed metal running above and below the inset glass.
        photo(
            &photos.panel,
            [135., 696., 1371., 819.],
            self.rect(36., 2., 1248., 146.),
            255,
        );
        photo(
            &photos.panel,
            [135., 696., 404., 819.],
            self.rect(36., 2., 265., 146.),
            255,
        );
        photo(
            &photos.panel,
            [1246., 696., 1371., 819.],
            self.rect(1160., 2., 124., 146.),
            255,
        );
        photo(
            &photos.panel,
            [405., 805., 1244., 818.],
            self.rect(301., 2., 859., 22.),
            245,
        );
        photo(
            &photos.panel,
            [405., 805., 1244., 818.],
            self.rect(301., 124., 859., 24.),
            245,
        );
        photo(
            &photos.memory,
            [130., 351., 1499., 776.],
            self.rect(301., 24., 319., 100.),
            250,
        );
        self.line((303., 14.), (394., 14.), 1., SILVER);
        self.line((453., 14.), (545., 14.), 1., SILVER);
        self.text(423.5, 14., "MEMORY", 12., SILVER);
        photo(
            &photos.panel,
            [1030., 714., 1246., 802.],
            self.rect(940., 24., 220., 100.),
            255,
        );
        self.p
            .rect_filled(self.rect(620., 24., 320., 100.), 0., C::from_rgb(9, 11, 14));
        // Keep the photographed switch edges. Print the legends at native DPI.
        let plate = |x, y, w, h| {
            if x < 300. || x > 1160. {
                photo(
                    &photos.panel,
                    [405., 805., 405. + w, 818.],
                    self.rect(x, y, w, h),
                    205,
                );
            } else {
                self.p
                    .rect_filled(self.rect(x, y, w, h), 1., C::from_rgb(13, 14, 16));
            }
        };
        plate(37., 4., 103., 36.);
        self.bold(89., 22., "YD-3000", 21., AMBER);
        plate(1162., 3., 120., 31.);
        self.bold(1222., 18., "Yoshidelay", 20., AMBER);
        plate(65., 43., 59., 22.);
        self.bold(94., 54., "BYPASS", 12., C::WHITE);
        plate(1204., 37., 73., 26.);
        self.bold(1240., 50., "POWER", 13., C::WHITE);
        for (y, label) in [(76., "ON"), (115., "OFF")] {
            plate(1185., y - 9., 24., 18.);
            self.text(1197., y, label, 11., C::WHITE);
        }
        plate(160., 18., 24., 110.);
        for (i, label) in ["+6", "+3", "0", "−6", "−10", "−20"].iter().enumerate() {
            self.text(172., 31.5 + 17.2 * i as f32, label, 12., C::WHITE);
        }
        plate(183., 9., 107., 120.);
        self.bold(228., 22., "INPUT", 14., SILVER);
        self.text(228., 38., "dB", 11., SILVER);
        for (x, y, label) in [
            (201., 115., "−22"),
            (195., 90., "−10"),
            (202., 65., "−5"),
            (228., 53., "0"),
            (256., 65., "+3"),
            (264., 90., "+4"),
            (257., 115., "+6"),
        ] {
            self.text(x, y, label, 12., C::WHITE);
        }
        self.p
            .circle_filled(self.at(227.6, 90.), 22. * self.s, C::BLACK);
        self.p.circle_stroke(
            self.at(227.6, 90.),
            21. * self.s,
            Stroke::new(self.s, C::from_gray(90)),
        );
        for (i, label) in ["BANK", "1", "2", "3", "4"].iter().enumerate() {
            let x = 325.5 + 49. * i as f32;
            plate(x - 22., 42., 44., 24.);
            self.bold(x, 54., label, if i == 0 { 12. } else { 16. }, C::WHITE);
        }
        for (i, (top, lower, color)) in [
            ("FILTER", "", SILVER),
            ("TIME", "×2", SILVER),
            ("DELAY", "PHASE", CYAN),
            ("MOD", "", CYAN),
            ("FB", "PHASE", C::from_rgb(222, 240, 140)),
        ]
        .iter()
        .enumerate()
        {
            let x = 325.5 + 49. * i as f32;
            plate(x - 22., 91., 44., 28.);
            self.text(
                x,
                if lower.is_empty() { 105. } else { 99. },
                top,
                11.5,
                *color,
            );
            if !lower.is_empty() {
                self.text(x, 111., lower, 11.5, *color);
            }
        }
        plate(566., 39., 53., 79.);
        self.text(592., 51., "RATE", 12., SILVER);
        self.text(592., 74., "CLOCK", 12., SILVER);
        self.text(592., 94., "DELAY", 11., SILVER);
        self.text(592., 107., "ON/OFF", 11., SILVER);
        for (i, label) in ["TIME", "FB", "OUT", "RATE", "DEPTH"].iter().enumerate() {
            let x = 962. + 44. * i as f32;
            plate(x - 20., 59., 40., 30.);
            self.text(
                x,
                74.,
                label,
                11.5,
                [
                    SILVER,
                    C::from_rgb(228, 241, 144),
                    CYAN,
                    C::from_rgb(147, 213, 255),
                    C::from_rgb(147, 213, 255),
                ][i],
            );
        }
        // Specular reflection across the smoked display cover.
        for i in 0..15 {
            self.p.rect_filled(
                self.rect(620., 25. + i as f32 * 2., 320., 2.),
                0.,
                C::from_white_alpha(15 - i),
            );
        }
        for x in [0., 1284.] {
            photo(
                &photos.panel,
                [374., 778., 401., 818.],
                self.rect(x, 2., 36., 146.),
                138,
            );
            self.line((x, 2.), (x, 148.), 2., C::BLACK);
            for y in [21., 128.] {
                let center = self.at(x + 18., y);
                self.p.rect_filled(
                    Rect::from_center_size(center, vec2(27., 18.) * self.s),
                    8.,
                    C::from_gray(9),
                );
                for (r, v) in [(10., 14), (8.5, 118), (7.7, 38), (6.4, 61)] {
                    self.p.circle_filled(center, self.s * r, C::from_gray(v));
                }
                for dir in [vec2(4., 2.), vec2(-2., 4.)] {
                    self.p.line_segment(
                        [center - dir * self.s, center + dir * self.s],
                        Stroke::new(2. * self.s, C::from_gray(10)),
                    );
                }
            }
        }
        self.line((0., 2.), (1320., 2.), 1.5, C::from_gray(148));
        self.line((0., 148.), (1320., 148.), 2., C::from_gray(15));
        self.line((0., 152.), (1320., 152.), 1., C::from_gray(72));
    }
    pub fn input(&self, gain: f32, peak: f32, bypass: bool) {
        let center = self.at(227.6, 90.);
        let r = 16. * self.s;
        // The scale is asymmetric. 0 dB points straight up on the original.
        let angle = if gain <= 0. {
            270. + if gain < -10. {
                -90. + (gain + 10.) * 3.75
            } else {
                gain * 9.
            }
        } else {
            270. + if gain < 3. {
                gain * 15.
            } else if gain < 4. {
                45. + (gain - 3.) * 45.
            } else {
                90. + (gain - 4.) * 22.5
            }
        };
        let dir = Vec2::angled(angle.to_radians());
        self.p.circle_filled(center, r + 1., C::from_gray(14));
        // Small lip and directional highlight on the orange cap.
        for i in 0..16 {
            let k = i as f32 / 16.;
            let c = if i == 0 {
                C::from_rgb(154, 68, 8)
            } else {
                C::from_rgb(247 + i / 2, 112 + i * 4, 9 + i * 2)
            };
            self.p
                .circle_filled(center - vec2(0.26, 0.35) * k * r, r * (1. - k), c);
        }
        self.p.line_segment(
            [center + dir * r * 0.3, center + dir * r],
            Stroke::new(2.6 * self.s, C::from_gray(20)),
        );
        let db = 6. + 20. * peak.max(0.00001).log10();
        for (i, threshold) in [6., 3., 0., -6., -10., -20.].into_iter().enumerate() {
            if db >= threshold {
                let color = match i {
                    0 | 1 => RED,
                    2 => C::from_rgb(255, 224, 67),
                    _ => GREEN,
                };
                self.lamp(151., 31.5 + 17.2 * i as f32, 14., 6., color);
            }
        }
        if bypass {
            self.lamp(55.5, 55.5, 14., 6., RED);
        }
    }

    pub fn display(&self, time: f64, values: [i64; 4], powered: bool) {
        for (x, w, label) in [(628., 185., "DELAY"), (817., 115., "MODULATION")] {
            let gap = label.len() as f32 * 3.9;
            let cx = x + w * 0.5;
            for (a, b) in [
                ((x, 41.), (cx - gap, 41.)),
                ((cx + gap, 41.), (x + w, 41.)),
                ((x + w, 41.), (x + w - 5., 108.)),
                ((x + w - 5., 108.), (x - 5., 108.)),
                ((x - 5., 108.), (x, 41.)),
            ] {
                self.line(a, b, 1., SILVER);
            }
            self.text(cx, 41., label, 12., C::WHITE);
        }
        let decimal = time < 9.95;
        let t = if decimal {
            (time * 10.).round()
        } else {
            time.round()
        } as i64;
        let fields = [
            (671., t, 4, "TIME"),
            (744., values[0], 2, "FEEDBACK"),
            (789., values[1], 2, "OUT"),
            (844., values[2], 2, "RATE"),
            (902., values[3], 2, "DEPTH"),
        ];
        for (x, n, count, label) in fields {
            let w = count as f32 * 16.;
            self.p.rect_filled(
                self.rect(x - w / 2. - 1., 53., w + 2., 30.),
                1.,
                C::from_rgb(24, 42, 43),
            );
            for i in 0..count {
                let col = x + w / 2. - 16. * (i as f32 + 1.);
                let v = n / 10_i64.pow(i);
                self.digit(
                    col + 1.,
                    56.,
                    if !powered || (v == 0 && i >= if decimal { 2 } else { 1 } && count == 4) {
                        10
                    } else {
                        v as usize % 10
                    },
                );
                if count == 4 && i == 1 && decimal {
                    self.lamp(col + 14., 79., 2.4, 2.4, CYAN);
                }
            }
            for side in [-1., 1.] {
                let end = x + side * w * 0.34;
                self.line((end, 85.), (end, 88.), 0.85, SILVER);
                self.line((end, 88.), (x, 88.), 0.85, SILVER);
            }
            self.line((x, 88.), (x, 91.), 0.85, SILVER);
            self.text(x, 98., label, 10.5, C::WHITE);
        }
        self.text(712., 78., "ms", 9., SILVER);
    }

    fn digit(&self, x: f32, y: f32, n: usize) {
        const MASK: [u8; 11] = [0x3f, 6, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 7, 0x7f, 0x6f, 0];
        let segments = [
            (2., 1., 11., 1.),
            (12., 2., 12., 11.),
            (12., 13., 12., 22.),
            (2., 23., 11., 23.),
            (1., 13., 1., 22.),
            (1., 2., 1., 11.),
            (2., 12., 11., 12.),
        ];
        for (i, (a, b, c, d)) in segments.into_iter().enumerate() {
            let on = MASK[n] & (1 << i) != 0;
            let start = (x + a + (12. - b) * 0.043, y + b);
            let end = (x + c + (12. - d) * 0.043, y + d);
            if on {
                for (w, k) in [(10., 0.04), (7., 0.09), (4., 0.23), (2.5, 1.)] {
                    self.p.add(egui::Shape::line(
                        vec![self.at(start.0, start.1), self.at(end.0, end.1)],
                        Stroke::new(w * self.s, CYAN.gamma_multiply(k)),
                    ));
                }
            } else {
                self.line(start, end, 2.4, C::from_rgb(36, 54, 52));
            }
        }
    }
}
