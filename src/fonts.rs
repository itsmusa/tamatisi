//! Bundled fonts for the egui UI.
//!
//! Inter is the proportional face; JetBrains Mono is used for monospaced text.
//! The files live in `assets/fonts` and are embedded at compile time, so the
//! app does not depend on any system fonts being installed.

use std::sync::Arc;

use eframe::egui;

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const JETBRAINS_MONO_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf");

/// Install the bundled fonts on `ctx`.
///
/// Inter becomes the primary proportional font and JetBrains Mono the primary
/// monospaced font. The remaining egui defaults stay registered as fallbacks so
/// glyphs missing from Inter (icons, emoji) still render.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "Inter".to_owned(),
        Arc::new(egui::FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "Inter SemiBold".to_owned(),
        Arc::new(egui::FontData::from_static(INTER_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "JetBrains Mono".to_owned(),
        Arc::new(egui::FontData::from_static(JETBRAINS_MONO_SEMIBOLD)),
    );

    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .splice(0..0, ["Inter".to_owned(), "Inter SemiBold".to_owned()]);

    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrains Mono".to_owned());

    ctx.set_fonts(fonts);
}
