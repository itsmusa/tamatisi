//! The window icon (taskbar and Alt-Tab), decoded from the tomato PNG the tray
//! already embeds.

use std::sync::{Arc, OnceLock};

use eframe::egui::IconData;

/// The tray's tomato art: the same 32 px PNG the notification area uses.
const TOMATO_PNG: &[u8] = include_bytes!("../../assets/icons/tray.png");

static WINDOW_ICON: OnceLock<Option<Arc<IconData>>> = OnceLock::new();

/// The window icon, decoded once for the process. `None` when the embedded PNG
/// cannot be read; the window then keeps the toolkit's default icon.
pub fn get() -> Option<Arc<IconData>> {
    WINDOW_ICON
        .get_or_init(|| match decode(TOMATO_PNG) {
            Ok(icon) => Some(Arc::new(icon)),
            Err(err) => {
                eprintln!("window icon: {err}");
                None
            }
        })
        .clone()
}

/// Decodes a PNG into egui's icon form: straight RGBA bytes and the pixel size.
fn decode(png: &[u8]) -> Result<IconData, String> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|err| format!("failed to decode the tomato PNG: {err}"))?;
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_embedded_tomato() {
        let icon = get().expect("the embedded tray.png decodes");
        assert_eq!((icon.width, icon.height), (32, 32));
        assert_eq!(icon.rgba.len(), 32 * 32 * 4);
    }

    #[test]
    fn rejects_bytes_that_are_not_a_png() {
        assert!(decode(b"not a png").is_err());
    }
}
