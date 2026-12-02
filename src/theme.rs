use eframe::egui::{epaint::Shadow, Color32};

pub struct TextStyleSpec {
    pub family: &'static str,
    pub size: f32,
    pub line_height: f32,
}

impl TextStyleSpec {
    pub fn font_id(&self) -> eframe::egui::FontId {
        eframe::egui::FontId::new(
            self.size,
            eframe::egui::FontFamily::Name(self.family.into()),
        )
    }
}

pub mod color {
    use super::Color32;
    pub const BG_WINDOW: Color32 = Color32::from_rgb(0xED, 0xE8, 0xE6);
    pub const PAPER: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub const SAND: Color32 = Color32::from_rgb(0xE4, 0xD9, 0xC5);
    pub const SURFACE: Color32 = Color32::from_rgb(0xD3, 0xCC, 0xC5);
    pub const INK: Color32 = Color32::from_rgb(0x2E, 0x3B, 0x43);
    pub const TEXT_2: Color32 = Color32::from_rgb(0x4E, 0x56, 0x5A);
    pub const TEXT_3: Color32 = Color32::from_rgb(0x65, 0x68, 0x69);
    pub const TEXT_DISABLED: Color32 = Color32::from_rgb(0x92, 0x95, 0x98);
    pub const TEXT_ACCENT: Color32 = Color32::from_rgb(0x8C, 0x3F, 0x32);
    pub const ON_ACCENT: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub const ACCENT: Color32 = Color32::from_rgb(0xC7, 0x46, 0x2D);
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x8C, 0x3F, 0x32);
    pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xDA, 0x83, 0x71);
    pub const ICON: Color32 = Color32::from_rgb(0x2E, 0x3B, 0x43);
    pub const ICON_MUTED: Color32 = Color32::from_rgb(0x65, 0x68, 0x69);
    pub const ICON_ACCENT: Color32 = Color32::from_rgb(0xC7, 0x46, 0x2D);
    pub const BORDER: Color32 = Color32::from_rgb(0xD3, 0xCC, 0xC5);
    pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x92, 0x95, 0x98);
    pub const DATA_NEUTRAL: Color32 = Color32::from_rgb(0x65, 0x68, 0x69);
    pub const DATA_HIGHLIGHT: Color32 = Color32::from_rgb(0xC7, 0x46, 0x2D);

    // Frost look (F7; panels are solid so captions on them pass AA).
    pub const WINDOW_FROST: Color32 = Color32::from_rgba_unmultiplied_const(0xED, 0xE8, 0xE6, 0xFC);
    pub const PANEL_FROST: Color32 = Color32::from_rgba_unmultiplied_const(0xD3, 0xCC, 0xC5, 0xFF);
    pub const PILL_FROST: Color32 = Color32::from_rgba_unmultiplied_const(0xFF, 0xFF, 0xFF, 230);

    // KDE blur look (not used until later).
    pub const PILL_BLUR: Color32 = Color32::from_rgba_unmultiplied_const(0xFF, 0xFF, 0xFF, 0x80);
    pub const WINDOW_BLUR: Color32 = Color32::from_rgba_unmultiplied_const(0xED, 0xE8, 0xE6, 0xCC);
    pub const PANEL_BLUR: Color32 = Color32::from_rgba_unmultiplied_const(0xD3, 0xCC, 0xC5, 0x8C);
}

pub mod type_ {
    use super::TextStyleSpec;
    pub const DISPLAY: TextStyleSpec = TextStyleSpec {
        family: "display",
        size: 32.0,
        line_height: 36.0,
    };
    pub const HEADLINE: TextStyleSpec = TextStyleSpec {
        family: "display",
        size: 24.0,
        line_height: 28.0,
    };
    pub const TITLE: TextStyleSpec = TextStyleSpec {
        family: "ui-bold",
        size: 16.0,
        line_height: 20.0,
    };
    pub const SUBTITLE: TextStyleSpec = TextStyleSpec {
        family: "ui-semibold",
        size: 14.0,
        line_height: 18.0,
    };
    pub const BODY: TextStyleSpec = TextStyleSpec {
        family: "ui",
        size: 13.0,
        line_height: 18.0,
    };
    pub const CAPTION: TextStyleSpec = TextStyleSpec {
        family: "ui-medium",
        size: 12.0,
        line_height: 16.0,
    };
    pub const MICRO: TextStyleSpec = TextStyleSpec {
        family: "ui",
        size: 11.0,
        line_height: 14.0,
    };
    pub const DIAL: TextStyleSpec = TextStyleSpec {
        family: "hand",
        size: 24.0,
        line_height: 28.0,
    };
}

pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

pub mod radius {
    pub const S: f32 = 6.0;
    pub const M: f32 = 10.0;
    pub const L: f32 = 16.0;
    pub const WINDOW: f32 = 12.0;
    pub const FULL: f32 = 999.0;
}

pub mod icon {
    pub const S: f32 = 16.0;
    pub const M: f32 = 20.0;
    pub const L: f32 = 24.0;
}

pub mod size {
    pub const WINDOW_W: f32 = 483.0;
    pub const WINDOW_H: f32 = 640.0;
    pub const WINDOW_MIN_H: f32 = 520.0;
    pub const PILL_H: f32 = 56.0;
    pub const PILL_RING: f32 = 40.0;
    pub const PILL_GAP: f32 = 10.0;
    pub const PILL_END: f32 = 14.0;
    pub const TOGGLE_W: f32 = 36.0;
    pub const TOGGLE_H: f32 = 20.0;
    pub const STEPPER: f32 = 24.0;
    pub const TOP_BAR_H: f32 = 56.0;
    pub const ROUND: f32 = 32.0;
}

pub mod shadow {
    use super::{Color32, Shadow};
    pub const RAISED: Shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0x2E, 0x3B, 0x43, 0x26),
    };
}

pub mod motion {
    pub const MICRO: f32 = 0.12;
    pub const CONTROLS: f32 = 0.16;
    pub const STATE: f32 = 0.18;
    pub const DOT_PULSE: f32 = 0.18;
    pub const WIDTH: f32 = 0.30;
    pub const BREATH: f32 = 0.40;
    pub const REVEAL: f32 = 0.42;
    pub const FLASH: f32 = 0.60;
    pub const ARMED: f32 = 2.0;
    pub const HOVER_HOLD: f32 = 0.10;
    pub const DOUBLE_CLICK: f32 = 0.40;
    pub const MASCOT_CLIP: f32 = 2.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn parse_hex(s: &str) -> (u8, u8, u8, u8) {
        let s = s.trim_start_matches('#');
        if s.len() == 6 {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap();
            let g = u8::from_str_radix(&s[2..4], 16).unwrap();
            let b = u8::from_str_radix(&s[4..6], 16).unwrap();
            (r, g, b, 255)
        } else if s.len() == 8 {
            let r = u8::from_str_radix(&s[0..2], 16).unwrap();
            let g = u8::from_str_radix(&s[2..4], 16).unwrap();
            let b = u8::from_str_radix(&s[4..6], 16).unwrap();
            let a = u8::from_str_radix(&s[6..8], 16).unwrap();
            (r, g, b, a)
        } else {
            panic!("bad hex: {s}");
        }
    }

    fn resolve_token(root: &Value, path: &str) -> Value {
        let mut cur = root;
        for part in path.split('.') {
            cur = &cur[part];
        }
        resolve_value(root, cur.get("$value").unwrap_or(cur))
    }

    fn resolve_value(root: &Value, v: &Value) -> Value {
        match v {
            Value::String(s) => {
                let t = s.trim();
                if t.starts_with('{') && t.ends_with('}') {
                    resolve_token(root, &t[1..t.len() - 1])
                } else {
                    v.clone()
                }
            }
            Value::Object(map) => {
                let mut out = map.clone();
                for (_, val) in out.iter_mut() {
                    if let Value::String(s) = val {
                        let t = s.trim();
                        if t.starts_with('{') && t.ends_with('}') {
                            *val = resolve_value(root, val);
                        }
                    }
                }
                Value::Object(out)
            }
            _ => v.clone(),
        }
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#FFFFFF"), (255, 255, 255, 255));
        assert_eq!(parse_hex("#00000080"), (0, 0, 0, 128));
        assert_eq!(parse_hex("#C7462D"), (0xC7, 0x46, 0x2D, 255));
    }

    #[test]
    fn reference_resolution() {
        let json: Value = serde_json::from_str(include_str!("../design/tokens.json")).unwrap();
        let v = resolve_token(&json, "color.text.primary");
        assert_eq!(v.as_str().unwrap(), "#2E3B43");
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn tokens_match_theme() {
        let json: Value = serde_json::from_str(include_str!("../design/tokens.json")).unwrap();

        // Color tokens (path, (r,g,b,a)).
        let colors: &[(&str, Color32)] = &[
            ("color.bg.window", color::BG_WINDOW),
            ("color.bg.paper", color::PAPER),
            ("color.bg.sand", color::SAND),
            ("color.bg.surface", color::SURFACE),
            ("color.text.primary", color::INK),
            ("color.text.secondary", color::TEXT_2),
            ("color.text.tertiary", color::TEXT_3),
            ("color.text.disabled", color::TEXT_DISABLED),
            ("color.text.accent", color::TEXT_ACCENT),
            ("color.text.on-accent", color::ON_ACCENT),
            ("color.accent.default", color::ACCENT),
            ("color.accent.hover", color::ACCENT_HOVER),
            ("color.accent.soft", color::ACCENT_SOFT),
            ("color.icon.default", color::ICON),
            ("color.icon.muted", color::ICON_MUTED),
            ("color.icon.accent", color::ICON_ACCENT),
            ("color.border.default", color::BORDER),
            ("color.border.strong", color::BORDER_STRONG),
            ("color.data.neutral", color::DATA_NEUTRAL),
            ("color.data.highlight", color::DATA_HIGHLIGHT),
            ("color.bg.glass", color::PILL_BLUR),
            ("color.bg.window-glass", color::WINDOW_BLUR),
            ("color.bg.panel-glass", color::PANEL_BLUR),
            ("color.bg.window-frost", color::WINDOW_FROST),
            ("color.bg.panel-frost", color::PANEL_FROST),
            ("color.bg.glass-frost", color::PILL_FROST),
        ];
        for (path, expected) in colors {
            let v = resolve_token(&json, path);
            let (r, g, b, a) = parse_hex(v.as_str().unwrap());
            fn mul_frac_round(val: u8, frac: u8) -> u8 {
                let p = (val as u16) * (frac as u16) + 128;
                ((p + (p >> 8)) >> 8) as u8
            }
            let (pr, pg, pb) = if a == 0 || a == 255 {
                (r, g, b)
            } else {
                (
                    mul_frac_round(r, a),
                    mul_frac_round(g, a),
                    mul_frac_round(b, a),
                )
            };
            assert_eq!(
                (pr, pg, pb, a),
                (expected.r(), expected.g(), expected.b(), expected.a()),
                "{path}"
            );
        }

        // Space
        let space: &[(&str, f32)] = &[
            ("space.xs", space::XS),
            ("space.s", space::S),
            ("space.m", space::M),
            ("space.l", space::L),
            ("space.xl", space::XL),
            ("space.xxl", space::XXL),
        ];
        for (path, val) in space {
            let v = resolve_token(&json, path);
            let s = v.as_str().unwrap();
            let n: f32 = s.trim_end_matches("px").parse().unwrap();
            assert!((n - val).abs() < 1e-6, "{path}");
        }

        // Radius
        let radius: &[(&str, f32)] = &[
            ("radius.s", radius::S),
            ("radius.m", radius::M),
            ("radius.l", radius::L),
            ("radius.window", radius::WINDOW),
        ];
        for (path, val) in radius {
            let v = resolve_token(&json, path);
            let s = v.as_str().unwrap();
            let n: f32 = s.trim_end_matches("px").parse().unwrap();
            assert!((n - val).abs() < 1e-6, "{path}");
        }
        // radius.full
        {
            let v = resolve_token(&json, "radius.full");
            let s = v.as_str().unwrap();
            let n: f32 = s.trim_end_matches("px").parse().unwrap();
            assert!((n - radius::FULL).abs() < 1e-6, "radius.full");
        }

        // Icon sizes
        let icons: &[(&str, f32)] = &[
            ("icon.size.s", icon::S),
            ("icon.size.m", icon::M),
            ("icon.size.l", icon::L),
        ];
        for (path, val) in icons {
            let v = resolve_token(&json, path);
            let s = v.as_str().unwrap();
            let n: f32 = s.trim_end_matches("px").parse().unwrap();
            assert!((n - val).abs() < 1e-6, "{path}");
        }

        // Size
        let sizes: &[(&str, f32)] = &[
            ("size.window.width", size::WINDOW_W),
            ("size.window.height", size::WINDOW_H),
            ("size.window.min-height", size::WINDOW_MIN_H),
            ("size.pill.height", size::PILL_H),
            ("size.pill.ring", size::PILL_RING),
            ("size.pill.gap", size::PILL_GAP),
            ("size.pill.end-pad", size::PILL_END),
            ("size.control.toggle-width", size::TOGGLE_W),
            ("size.control.toggle-height", size::TOGGLE_H),
            ("size.control.stepper", size::STEPPER),
            ("size.control.round", size::ROUND),
            ("size.top-bar.height", size::TOP_BAR_H),
        ];
        for (path, val) in sizes {
            let v = resolve_token(&json, path);
            let s = v.as_str().unwrap();
            let n: f32 = s.trim_end_matches("px").parse().unwrap();
            assert!((n - val).abs() < 1e-6, "{path}");
        }

        // Shadow raised
        {
            let v = resolve_token(&json, "shadow.raised");
            let (r, g, b, a) = parse_hex(v["color"].as_str().unwrap());
            fn mul_frac_round(val: u8, frac: u8) -> u8 {
                let p = (val as u16) * (frac as u16) + 128;
                ((p + (p >> 8)) >> 8) as u8
            }
            let (pr, pg, pb) = if a == 0 || a == 255 {
                (r, g, b)
            } else {
                (
                    mul_frac_round(r, a),
                    mul_frac_round(g, a),
                    mul_frac_round(b, a),
                )
            };
            assert_eq!(
                (pr, pg, pb, a),
                (
                    shadow::RAISED.color.r(),
                    shadow::RAISED.color.g(),
                    shadow::RAISED.color.b(),
                    shadow::RAISED.color.a()
                ),
                "shadow.raised.color"
            );
            let ox: i8 = v["offsetX"]
                .as_str()
                .unwrap()
                .trim_end_matches("px")
                .parse()
                .unwrap();
            let oy: i8 = v["offsetY"]
                .as_str()
                .unwrap()
                .trim_end_matches("px")
                .parse()
                .unwrap();
            assert_eq!(ox, shadow::RAISED.offset[0], "shadow.raised.offsetX");
            assert_eq!(oy, shadow::RAISED.offset[1], "shadow.raised.offsetY");
            let blur: u8 = v["blur"]
                .as_str()
                .unwrap()
                .trim_end_matches("px")
                .parse()
                .unwrap();
            assert_eq!(blur, shadow::RAISED.blur, "shadow.raised.blur");
        }

        // Typography sizes
        let typos: &[(&str, f32, f32)] = &[
            (
                "typography.display",
                type_::DISPLAY.size,
                type_::DISPLAY.line_height,
            ),
            (
                "typography.headline",
                type_::HEADLINE.size,
                type_::HEADLINE.line_height,
            ),
            (
                "typography.title",
                type_::TITLE.size,
                type_::TITLE.line_height,
            ),
            (
                "typography.subtitle",
                type_::SUBTITLE.size,
                type_::SUBTITLE.line_height,
            ),
            ("typography.body", type_::BODY.size, type_::BODY.line_height),
            (
                "typography.caption",
                type_::CAPTION.size,
                type_::CAPTION.line_height,
            ),
            (
                "typography.micro",
                type_::MICRO.size,
                type_::MICRO.line_height,
            ),
            ("typography.dial", type_::DIAL.size, type_::DIAL.line_height),
        ];
        for (path, sz, lh) in typos {
            let v = resolve_token(&json, path);
            let s: f32 = v["fontSize"]
                .as_str()
                .unwrap()
                .trim_end_matches("px")
                .parse()
                .unwrap();
            let l: f32 = v["lineHeight"]
                .as_str()
                .unwrap()
                .trim_end_matches("px")
                .parse()
                .unwrap();
            assert!((s - sz).abs() < 1e-6, "{path} size");
            assert!((l - lh).abs() < 1e-6, "{path} lineHeight");
        }
        // The dial's duration is the hand face (Gaegu Bold), white on accent.
        let dial = resolve_token(&json, "typography.dial");
        assert_eq!(dial["fontFamily"][0], "Gaegu", "typography.dial family");
        assert_eq!(dial["fontWeight"], 700, "typography.dial weight");
        assert_eq!(type_::DIAL.family, "hand", "DIAL family");

        // Motion (ms -> seconds)
        let motion: &[(&str, f32)] = &[
            ("motion.micro", motion::MICRO),
            ("motion.controls", motion::CONTROLS),
            ("motion.state", motion::STATE),
            ("motion.dot-pulse", motion::DOT_PULSE),
            ("motion.width", motion::WIDTH),
            ("motion.breath", motion::BREATH),
            ("motion.reveal", motion::REVEAL),
            ("motion.flash", motion::FLASH),
            ("motion.armed", motion::ARMED),
            ("motion.hover-hold", motion::HOVER_HOLD),
            ("motion.double-click", motion::DOUBLE_CLICK),
            ("motion.mascot-clip", motion::MASCOT_CLIP),
        ];
        for (path, val) in motion {
            let v = resolve_token(&json, path);
            let s = v.as_str().unwrap();
            let ms: f32 = s.trim_end_matches("ms").parse().unwrap();
            assert!((ms / 1000.0 - val).abs() < 1e-6, "{path}");
        }
    }
}
