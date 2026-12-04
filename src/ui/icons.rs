//! Hand-drawn UI icons, rasterised to textures by `art`.

use eframe::egui::{Color32, Id, Pos2, Rect, Ui};

use crate::art::TextureCache;

/// One row per icon: variant, then the file in `assets/icons/ui/`, which
/// `design/tools/copy_ui_icons.py` copies from `design/icons/`.
macro_rules! icons {
    ($($variant:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($variant),*
        }

        impl Icon {
            pub const ALL: &'static [Icon] = &[$(Icon::$variant),*];

            /// The embedded SVG source. `currentColor` is replaced at rasterise time.
            pub fn svg(self) -> &'static [u8] {
                match self {
                    $(Icon::$variant => include_bytes!(concat!("../../assets/icons/ui/", $file))),*
                }
            }

            /// The file name in `design/icons/`.
            pub fn file_name(self) -> &'static str {
                match self {
                    $(Icon::$variant => $file),*
                }
            }
        }
    };
}

icons! {
    Calendar => "calendar.svg",
    CaretDown => "caret-down.svg",
    Chart => "chart.svg",
    ChartActive => "chart-active.svg",
    ChevronDown => "chevron-down.svg",
    ChevronLeft => "chevron-left.svg",
    ChevronRight => "chevron-right.svg",
    ChevronUp => "chevron-up.svg",
    Close => "close.svg",
    Delete => "delete.svg",
    Edit => "edit.svg",
    Expand => "expand.svg",
    Grip => "grip.svg",
    Mini => "mini.svg",
    Music => "music.svg",
    MusicMuted => "music-muted.svg",
    Pause => "pause.svg",
    Play => "play.svg",
    Settings => "settings.svg",
    Skip => "skip.svg",
    Task => "task.svg",
    TaskDone => "task-done.svg",
    Tomato => "tomato.svg",
    TomatoFilled => "tomato-filled.svg",
}

const CACHE_ID: &str = "tamatisi_icon_cache";

/// Paints `icon` filling `rect`. The icon is rasterised at `size_pt` points
/// times the context's pixels-per-point, so it stays sharp at any scale.
/// `tint` replaces the icon's `currentColor` (RGB only; accent parts keep
/// their colour).
pub fn paint(ui: &mut Ui, icon: Icon, size_pt: f32, tint: Color32, rect: Rect) {
    let ctx = ui.ctx().clone();
    let px = ((size_pt * ctx.pixels_per_point()).round() as u32).max(1);
    // Take the cache out first: `load_texture` needs the context lock that
    // `data_mut` holds, so loading inside the closure deadlocks.
    let mut cache = ctx.data_mut(|data| {
        std::mem::take(data.get_temp_mut_or_default::<TextureCache>(Id::unique(CACHE_ID)))
    });
    let handle = cache.get(&ctx, icon, px, tint);
    ctx.data_mut(|data| {
        *data.get_temp_mut_or_default::<TextureCache>(Id::unique(CACHE_ID)) = cache;
    });
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(handle.id(), rect, uv, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_match_design_icons() {
        let design = concat!(env!("CARGO_MANIFEST_DIR"), "/design/icons/");
        for icon in Icon::ALL {
            let path = format!("{design}{}", icon.file_name());
            let disk = std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}"));
            assert!(
                icon.svg() == disk.as_slice(),
                "assets/icons/ui/{} differs from {path}; run `bun run icons`",
                icon.file_name()
            );
        }
    }

    #[test]
    fn there_are_24_icons() {
        assert_eq!(Icon::ALL.len(), 24);
    }
}
