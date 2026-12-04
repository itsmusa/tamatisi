//! Bundled fonts for the egui UI.
//!
//! Montserrat ExtraBold is the display face (countdown, headlines) and Nunito
//! Sans in four weights is the UI face. Gaegu Bold is the hand-drawn face for
//! the tomato dial's duration. The files live in `assets/fonts` and are embedded
//! at compile time, so the app does not depend on any system fonts being installed.
//!
//! Family names match `theme::type_` specs: `display`, `ui`, `ui-medium`,
//! `ui-semibold`, `ui-bold`, `hand`. Each family ends with egui's default
//! proportional fonts so glyphs missing from the brand fonts (emoji, symbols)
//! still render.

use std::sync::Arc;

use eframe::egui;

const GAEGU_BOLD: &[u8] = include_bytes!("../../assets/fonts/Gaegu-Bold.ttf");
const MONTSERRAT_EXTRABOLD: &[u8] = include_bytes!("../../assets/fonts/Montserrat-ExtraBold.ttf");
const NUNITO_SANS_REGULAR: &[u8] = include_bytes!("../../assets/fonts/NunitoSans-Regular.ttf");
const NUNITO_SANS_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/NunitoSans-Medium.ttf");
const NUNITO_SANS_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/NunitoSans-SemiBold.ttf");
const NUNITO_SANS_BOLD: &[u8] = include_bytes!("../../assets/fonts/NunitoSans-Bold.ttf");

/// Build the font definitions with the brand families registered.
fn definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();

    // Read egui's own font list so the brand families end with the same
    // fallbacks for glyphs they lack.
    let fallbacks = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    for (name, bytes) in [
        ("gaegu-bold", GAEGU_BOLD),
        ("montserrat-extrabold", MONTSERRAT_EXTRABOLD),
        ("nunito-regular", NUNITO_SANS_REGULAR),
        ("nunito-medium", NUNITO_SANS_MEDIUM),
        ("nunito-semibold", NUNITO_SANS_SEMIBOLD),
        ("nunito-bold", NUNITO_SANS_BOLD),
    ] {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    }

    for (family, font) in [
        ("display", "montserrat-extrabold"),
        ("ui", "nunito-regular"),
        ("ui-medium", "nunito-medium"),
        ("ui-semibold", "nunito-semibold"),
        ("ui-bold", "nunito-bold"),
        ("hand", "gaegu-bold"),
    ] {
        let mut list = Vec::with_capacity(fallbacks.len() + 1);
        list.push(font.to_owned());
        list.extend(fallbacks.iter().cloned());
        fonts
            .families
            .insert(egui::FontFamily::Name(family.into()), list);
    }

    fonts
}

/// Install the bundled fonts on `ctx`.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::type_;

    fn run_frame(ctx: &egui::Context) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(320.0, 120.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label("Tamatisi 11:11");
            });
        });
        output.textures_delta.clear();
    }

    #[test]
    fn fonts_install_without_panic() {
        let ctx = egui::Context::default();
        install(&ctx);
        run_frame(&ctx);
    }

    #[test]
    fn theme_families_are_registered() {
        let ctx = egui::Context::default();
        install(&ctx);
        run_frame(&ctx);

        let specs = [
            type_::DISPLAY,
            type_::HEADLINE,
            type_::TITLE,
            type_::SUBTITLE,
            type_::BODY,
            type_::CAPTION,
            type_::MICRO,
            type_::DIAL,
        ];

        for spec in specs {
            let family = egui::FontFamily::Name(spec.family.into());
            assert!(
                ctx.fonts(|f| f.families()).contains(&family),
                "{}",
                spec.family
            );
            // A width above zero means the family resolved and its font loaded.
            let width = ctx.fonts_mut(|f| f.glyph_width(&spec.font_id(), '0'));
            assert!(width > 0.0, "{}", spec.family);
        }
    }
}
