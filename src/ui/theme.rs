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

    // Flat look (the paused glass resolves to Solid): panel glass flattened
    // over the window fill, so panels keep the design's lighter tone.
    pub const PANEL_SOLID: Color32 = Color32::from_rgb(0xDF, 0xD9, 0xD4);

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
    pub const XL: f32 = 28.0;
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
    pub const SETTINGS_BODY_INK_DROP: f32 = 1.0;
    pub const STATS_TICK_GAP: f32 = 6.0;
}

pub mod opacity {
    pub const STRIKE: f32 = 0.5;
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
        let json: Value = serde_json::from_str(include_str!("../../design/tokens.json")).unwrap();
        let v = resolve_token(&json, "color.text.primary");
        assert_eq!(v.as_str().unwrap(), "#2E3B43");
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn tokens_match_theme() {
        let json: Value = serde_json::from_str(include_str!("../../design/tokens.json")).unwrap();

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
            ("color.bg.panel-solid", color::PANEL_SOLID),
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
            ("icon.size.xl", icon::XL),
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
            ("size.settings.body-ink-drop", size::SETTINGS_BODY_INK_DROP),
            ("size.stats.tick-gap", size::STATS_TICK_GAP),
            ("size.top-bar.height", size::TOP_BAR_H),
        ];
        for (path, val) in sizes {
            let v = resolve_token(&json, path);
            let s = v.as_str().unwrap();
            let n: f32 = s.trim_end_matches("px").parse().unwrap();
            assert!((n - val).abs() < 1e-6, "{path}");
        }

        // Opacity
        {
            let v = resolve_token(&json, "opacity.strike");
            let n = v.as_f64().unwrap();
            assert!(
                (n - f64::from(opacity::STRIKE)).abs() < 1e-6,
                "opacity.strike"
            );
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
        ];
        for (path, val) in motion {
            let v = resolve_token(&json, path);
            let s = v.as_str().unwrap();
            let ms: f32 = s.trim_end_matches("ms").parse().unwrap();
            assert!((ms / 1000.0 - val).abs() < 1e-6, "{path}");
        }
    }
}

#[cfg(test)]
mod contrast {
    //! WCAG 2.2 contrast checks for the design tokens (Q1, criterion 1).
    //!
    //! The helpers are pure on purpose: they take colours, not egui state, so the
    //! ratios can be recomputed by hand. The pair table lists the text/background
    //! and icon/background pairs the app draws from the theme constants; the test
    //! composites translucent fills over white and over Ink as the worst cases.

    use super::color::{
        ACCENT, ACCENT_SOFT, BG_WINDOW, DATA_HIGHLIGHT, DATA_NEUTRAL, ICON, INK, ON_ACCENT,
        PANEL_SOLID, PAPER, SURFACE, TEXT_2, TEXT_3, TEXT_ACCENT,
    };
    use super::Color32;

    /// WCAG relative luminance of an opaque colour, in 0.0 (black) to 1.0 (white).
    fn luminance(rgb: Color32) -> f32 {
        let linear = [
            linearise(f32::from(rgb.r())),
            linearise(f32::from(rgb.g())),
            linearise(f32::from(rgb.b())),
        ];
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    }

    /// Linearises one sRGB channel (0..=255) to linear light.
    fn linearise(channel: f32) -> f32 {
        let c = channel / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// The WCAG contrast ratio of two opaque colours: 1.0 for the same colour,
    /// 21.0 for black on white.
    fn contrast_ratio(fg: Color32, bg: Color32) -> f32 {
        let lighter = luminance(fg).max(luminance(bg));
        let darker = luminance(fg).min(luminance(bg));
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Alpha-composites a translucent `fg` over opaque `over`, as the CSS over
    /// operator does, and returns the opaque result.
    fn composite_over(fg: Color32, over: Color32) -> Color32 {
        let alpha = f32::from(fg.a()) / 255.0;
        let blend = |f: f32, o: f32| f * alpha + o * (1.0 - alpha);
        Color32::from_rgba_unmultiplied(
            blend(f32::from(fg.r()), f32::from(over.r())).round() as u8,
            blend(f32::from(fg.g()), f32::from(over.g())).round() as u8,
            blend(f32::from(fg.b()), f32::from(over.b())).round() as u8,
            255,
        )
    }

    /// WCAG AA: 4.5:1 for text, 3:1 for large text and for icons and chart bars.
    const TEXT_AA: f32 = 4.5;
    const LARGE_TEXT_AA: f32 = 3.0;
    const ICON_AA: f32 = 3.0;
    /// 18 pt bold, in px (14 pt * 96 / 72).
    const LARGE_TEXT_BOLD: f32 = 18.66;
    /// 18 pt, in px (18 pt * 96 / 72).
    const LARGE_TEXT: f32 = 24.0;

    /// Whether text at `size_px` is large enough to need only the 3:1 AA ratio.
    fn is_large_text(size_px: f32, bold: bool) -> bool {
        size_px >= LARGE_TEXT || (bold && size_px >= LARGE_TEXT_BOLD)
    }

    /// The WCAG AA ratio a pair needs for its kind and size.
    fn required_ratio(size_px: f32, bold: bool, kind: PairKind) -> f32 {
        match kind {
            PairKind::Text => {
                if is_large_text(size_px, bold) {
                    LARGE_TEXT_AA
                } else {
                    TEXT_AA
                }
            }
            PairKind::Icon => ICON_AA,
        }
    }

    /// The worst backdrops a translucent fill can sit on: the lightest (Paper)
    /// and the darkest (Ink) the design allows.
    const BACKDROPS: [Color32; 2] = [PAPER, INK];

    /// The lowest contrast ratio a foreground gets over a background, taking
    /// the worst case: a translucent fill composited over white or over Ink.
    fn worst_case_ratio(fg: Color32, bg: Color32) -> f32 {
        let mut worst = f32::MAX;
        for backdrop in BACKDROPS {
            let effective = composite_over(bg, backdrop);
            worst = worst.min(contrast_ratio(fg, effective));
        }
        worst
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum PairKind {
        /// Text: 4.5:1, or 3:1 when it is large.
        Text,
        /// An icon or a chart bar: 3:1.
        Icon,
    }

    #[derive(Clone, Copy, Debug)]
    struct ContrastPair {
        /// Stable name of the pair, for the report and the known failures.
        name: &'static str,
        /// The foreground: the text or icon colour.
        fg: Color32,
        /// The background the foreground sits on.
        bg: Color32,
        /// The font size in logical px; ignored for icons.
        size_px: f32,
        /// Bold at least 14 pt (18.66 px), which makes smaller text large.
        bold: bool,
        kind: PairKind,
    }

    /// Every text/background and icon/background pair the app draws, from the
    /// theme constants and the screens that use them.
    const PAIRS: &[ContrastPair] = &[
        // The timer screen.
        ContrastPair {
            name: "timer.digits",
            fg: ON_ACCENT,
            bg: ACCENT,
            size_px: super::type_::DISPLAY.size,
            bold: true,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "timer.timeup",
            fg: INK,
            bg: BG_WINDOW,
            size_px: super::type_::HEADLINE.size,
            bold: true,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "task.input",
            fg: INK,
            bg: PANEL_SOLID,
            size_px: super::type_::BODY.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "task.input.hint",
            fg: TEXT_2,
            bg: PANEL_SOLID,
            size_px: super::type_::MICRO.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "task.card.title",
            fg: INK,
            bg: PAPER,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "task.card.done",
            fg: TEXT_2,
            bg: PAPER,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "task.card.meta",
            fg: TEXT_2,
            bg: PAPER,
            size_px: super::type_::MICRO.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "task.card.edit_hint",
            fg: TEXT_3,
            bg: PAPER,
            size_px: super::type_::MICRO.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "focus.line",
            fg: TEXT_2,
            bg: BG_WINDOW,
            size_px: super::type_::BODY.size,
            bold: false,
            kind: PairKind::Text,
        },
        // The stats screen.
        ContrastPair {
            name: "stats.card.label",
            fg: TEXT_2,
            bg: PANEL_SOLID,
            size_px: super::type_::SUBTITLE.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "stats.card.number",
            fg: TEXT_ACCENT,
            bg: PANEL_SOLID,
            size_px: super::type_::DISPLAY.size,
            bold: true,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "stats.card.caption",
            fg: TEXT_2,
            bg: BG_WINDOW,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "stats.summary",
            fg: INK,
            bg: BG_WINDOW,
            size_px: super::type_::BODY.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "stats.bar.today",
            fg: DATA_HIGHLIGHT,
            bg: PANEL_SOLID,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "stats.bar.other",
            fg: DATA_NEUTRAL,
            bg: PANEL_SOLID,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "stats.bar.hover",
            fg: TEXT_2,
            bg: PANEL_SOLID,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "stats.tick",
            fg: TEXT_3,
            bg: BG_WINDOW,
            size_px: super::type_::MICRO.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "stats.tooltip",
            fg: INK,
            bg: PAPER,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "stats.tooltip.more",
            fg: TEXT_3,
            bg: PAPER,
            size_px: super::type_::MICRO.size,
            bold: false,
            kind: PairKind::Text,
        },
        // Buttons, round buttons and the slider.
        ContrastPair {
            name: "button.filled",
            fg: ON_ACCENT,
            bg: ACCENT,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "button.outline",
            fg: TEXT_ACCENT,
            bg: BG_WINDOW,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "button.ghost",
            fg: TEXT_2,
            bg: BG_WINDOW,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "round.filled",
            fg: ON_ACCENT,
            bg: ACCENT,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "round.outline",
            fg: INK,
            bg: BG_WINDOW,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "round.ghost",
            fg: TEXT_2,
            bg: BG_WINDOW,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "slider.knob",
            fg: PAPER,
            bg: ACCENT,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "slider.fill",
            fg: ACCENT,
            bg: PAPER,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        // The top bar.
        ContrastPair {
            name: "topbar.icon",
            fg: ICON,
            bg: BG_WINDOW,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "topbar.icon.pressed",
            fg: ICON,
            bg: SURFACE,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        // Tabs on a panel, and the chip (its own Surface fill).
        ContrastPair {
            name: "tabs.active",
            fg: TEXT_ACCENT,
            bg: PANEL_SOLID,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "tabs.inactive",
            fg: TEXT_2,
            bg: PANEL_SOLID,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "tabs.separator",
            fg: TEXT_2,
            bg: PANEL_SOLID,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "chip",
            fg: TEXT_2,
            bg: SURFACE,
            size_px: super::type_::CAPTION.size,
            bold: false,
            kind: PairKind::Text,
        },
        // The settings stepper and the pill.
        ContrastPair {
            name: "stepper.label",
            fg: INK,
            bg: PAPER,
            size_px: super::type_::SUBTITLE.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "stepper.sign",
            fg: TEXT_2,
            bg: PAPER,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
        ContrastPair {
            name: "pill.time",
            fg: INK,
            bg: super::color::PILL_FROST,
            size_px: super::type_::HEADLINE.size,
            bold: true,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "pill.line",
            fg: TEXT_2,
            bg: super::color::PILL_FROST,
            size_px: super::type_::MICRO.size,
            bold: false,
            kind: PairKind::Text,
        },
        ContrastPair {
            name: "pill.break_ring",
            fg: ACCENT_SOFT,
            bg: super::color::PILL_FROST,
            size_px: 0.0,
            bold: false,
            kind: PairKind::Icon,
        },
    ];

    /// Pairs that fail WCAG AA today. The contrast test accepts these and no
    /// others: a new failure is added here with the reason, and fixing one means
    /// removing it, which needs a token change and a docs/decisions.md row, the
    /// maintainer's call.
    const KNOWN_FAILURES: &[&str] = &[
        // The break ring's progress arc is Primary soft (tomato-300), which the
        // design uses as decoration and never for text. Over the pill's paper
        // fill it reaches 2.81:1, and composited over Ink — the worst case —
        // 1.91:1, below the 3:1 an icon or chart bar needs.
        "pill.break_ring",
    ];

    #[test]
    fn black_on_white_has_the_wcag_maximum() {
        assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 1e-3);
    }

    #[test]
    fn the_same_colour_has_ratio_one() {
        assert!((contrast_ratio(INK, INK) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_white_on_accent_reference_pair_meets_the_design_value() {
        // design/tokens.json: text and glyphs on accent fills are 4.8:1.
        assert!((contrast_ratio(ON_ACCENT, ACCENT) - 4.8).abs() < 0.05);
    }

    #[test]
    fn translucent_fills_composite_over_the_backdrop() {
        let frost = super::color::PILL_FROST;
        assert_eq!(
            composite_over(frost, BG_WINDOW).a(),
            255,
            "the composite is opaque"
        );
        let over_ink = composite_over(frost, INK);
        assert!(
            over_ink.r() > INK.r() && over_ink.r() < 255,
            "white at 90% over Ink is grey, not white"
        );
        assert_eq!(
            composite_over(INK, BG_WINDOW),
            INK,
            "an opaque fill is its own composite"
        );
        assert_eq!(
            composite_over(Color32::TRANSPARENT, BG_WINDOW),
            BG_WINDOW,
            "a transparent fill leaves the backdrop alone"
        );
    }

    #[test]
    fn large_text_and_icons_need_the_lower_ratio() {
        assert_eq!(required_ratio(24.0, true, PairKind::Text), 3.0);
        assert_eq!(required_ratio(18.66, true, PairKind::Text), 3.0);
        assert_eq!(required_ratio(18.0, true, PairKind::Text), 4.5);
        assert_eq!(required_ratio(18.0, false, PairKind::Text), 4.5);
        assert_eq!(required_ratio(32.0, true, PairKind::Text), 3.0);
        assert_eq!(required_ratio(12.0, false, PairKind::Text), 4.5);
        assert_eq!(required_ratio(20.0, false, PairKind::Icon), 3.0);
    }

    #[test]
    fn every_used_pair_meets_wcag_aa_or_is_a_known_failure() {
        for pair in PAIRS {
            let ratio = worst_case_ratio(pair.fg, pair.bg);
            let required = required_ratio(pair.size_px, pair.bold, pair.kind);
            if KNOWN_FAILURES.contains(&pair.name) {
                assert!(
                    ratio < required,
                    "known failure {} now passes ({ratio:.2} >= {required}:1)",
                    pair.name
                );
            } else {
                assert!(
                    ratio >= required,
                    "{} is {ratio:.2}:1, below the required {required}:1",
                    pair.name
                );
            }
        }
    }

    /// Prints every pair with the ratio the helpers computed, for the contrast
    /// report in docs/workflows/contrast.md.
    #[test]
    fn contrast_pairs_report() {
        for pair in PAIRS {
            let ratio = worst_case_ratio(pair.fg, pair.bg);
            let required = required_ratio(pair.size_px, pair.bold, pair.kind);
            println!(
                "{} fg=#{:02X}{:02X}{:02X} bg=#{:02X}{:02X}{:02X} size={:5} bold={} kind={:?} required={:.2} ratio={:.2}",
                pair.name,
                pair.fg.r(),
                pair.fg.g(),
                pair.fg.b(),
                pair.bg.r(),
                pair.bg.g(),
                pair.bg.b(),
                pair.size_px,
                pair.bold,
                pair.kind,
                required,
                ratio,
            );
        }
    }
}
