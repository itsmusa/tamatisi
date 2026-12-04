//! Single-line text input: a pill on a panel surface, with an Edit icon and
//! Body text. When focused it turns Paper with a 1.5 px Primary stroke, and
//! shows a hint ("Enter") at the right in Micro `TEXT_3`.
//!
//! Enter submits and Esc cancels. The widget does not undo edits on cancel; it
//! reports the cancel and the caller restores its own copy of the text.

use eframe::egui::{
    self, Align2, Key, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, Vec2, WidgetInfo,
};

use crate::brush::ShapeCache;
use crate::glass;
use crate::icons::{self, Icon};
use crate::theme::{color, icon, radius, space, type_};

use super::{focus_ring, EDIT_STROKE, MIN_HIT};

/// Height of the field. No token: the pill is 40 px on FigCraft screen 15
/// (y 200–239 at 1x), a fully rounded end on each side.
pub const INPUT_H: f32 = 40.0;

/// Ink of the pencil: Text 2 (`#4E565A`) in the FigCraft frames. Text 3 fails
/// AA on the unfocused input's Surface fill.
const PENCIL_INK: eframe::egui::Color32 = color::TEXT_2;

/// What happened to a text input this frame.
pub struct TextInputResponse {
    pub response: Response,
    /// Enter was pressed while the field had focus.
    pub submitted: bool,
    /// Esc was pressed while the field had focus. Focus is released.
    pub cancelled: bool,
}

/// Draw the field. `focused` forces the focused look, for callers that track
/// focus themselves; the real keyboard focus also turns it on.
pub fn text_input(
    ui: &mut Ui,
    text: &mut String,
    placeholder: &str,
    hint: &str,
    focused: bool,
    // Kept for the callers: the fill and outline are no longer hand-drawn.
    _cache: &mut ShapeCache,
) -> TextInputResponse {
    let (rect, outer) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), INPUT_H), Sense::hover());
    let id = outer.id.with("edit");
    let painter = ui.painter().clone();
    // Ctrl+N focuses the field (K2). `command` is Ctrl on Linux.
    if ui.input(|input| input.modifiers.command && input.key_pressed(Key::N)) {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let active = focused || ui.memory(|memory| memory.has_focus(id));

    let fill = if active {
        color::PAPER
    } else {
        glass::field_fill(ui.ctx())
    };
    // A plain rounded fill, as the panels use. A hand-drawn fan has seams where its
    // triangles overlap, which show through a translucent fill as hairlines.
    painter.rect_filled(rect, radius::FULL, fill);
    if active {
        // A plain stroke, as the editing row has: the hand-drawn one breaks at 1.5 px.
        painter.rect_stroke(
            rect.shrink(EDIT_STROKE / 2.0),
            radius::FULL,
            Stroke::new(EDIT_STROKE, color::ACCENT),
            StrokeKind::Inside,
        );
    }

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + space::L + icon::S / 2.0, rect.center().y),
        Vec2::splat(icon::S),
    );
    // The pencil sits 16 px in from the pill's end on screen 15, which puts the
    // hint text at x 240. Its ink is Text 2 in the FigCraft frames.
    icons::paint(ui, Icon::Edit, icon::S, PENCIL_INK, icon_rect);

    let hint_galley = active
        .then(|| painter.layout_no_wrap(hint.to_owned(), type_::MICRO.font_id(), color::TEXT_3));
    let hint_width = hint_galley
        .as_ref()
        .map_or(0.0, |galley| galley.size().x + space::S);

    let text_left = icon_rect.right() + space::S;
    let text_right = rect.right() - space::M - hint_width;
    let text_rect = Rect::from_center_size(
        Pos2::new((text_left + text_right) / 2.0, rect.center().y),
        Vec2::new(text_right - text_left, type_::BODY.line_height),
    );
    // A child Ui places the field without taking more space from the parent:
    // the pill above already reserved it. The field grows to the minimum hit
    // target, centred on its text, so the drawn text does not move.
    let field_rect = Rect::from_center_size(
        text_rect.center(),
        Vec2::new(text_rect.width(), text_rect.height().max(MIN_HIT)),
    );
    let mut field_ui = ui.new_child(UiBuilder::new().max_rect(field_rect));
    // egui paints the hint in the style's weak text colour, and ignores the
    // colour on the hint's RichText. Text 2, not Text 3: the unfocused input
    // sits on Surface (AA).
    field_ui.style_mut().visuals.weak_text_color = Some(color::TEXT_2);
    let response = field_ui.add(
        TextEdit::singleline(text)
            .id(id)
            // The Body family is set on the hint itself: a plain RichText
            // falls back to egui's default face, not the design's.
            .hint_text(egui::RichText::new(placeholder).font(type_::BODY.font_id()))
            .frame(egui::Frame::NONE)
            .font(type_::BODY.font_id())
            .text_color(color::INK)
            .desired_width(field_rect.width())
            .min_size(Vec2::new(field_rect.width(), field_rect.height()))
            .align(Align2::LEFT_CENTER),
    );

    // A screen reader needs a name for the field; the hint text is the name a
    // sighted user sees when it is empty.
    response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, placeholder));

    if let Some(galley) = hint_galley {
        let pos = Pos2::new(
            rect.right() - space::M - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(pos, galley, color::TEXT_3);
    }

    let submitted = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    // TextEdit gives up focus on Esc itself, so accept either state.
    let escaped = ui.input(|input| input.key_pressed(Key::Escape));
    let cancelled = escaped && (response.has_focus() || response.lost_focus());
    if cancelled {
        ui.memory_mut(|memory| memory.surrender_focus(id));
    }

    focus_ring(ui, &response, rect, radius::FULL);
    TextInputResponse {
        response,
        submitted,
        cancelled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{self, key_events, settle};
    use eframe::egui::{Event, Vec2};

    const SIZE: Vec2 = Vec2::new(320.0, 120.0);

    /// One frame of the field, with `events`. Returns the reported flags.
    fn frame(
        ctx: &egui::Context,
        cache: &mut ShapeCache,
        text: &mut String,
        time: f64,
        events: Vec<Event>,
    ) -> (bool, bool) {
        let mut flags = (false, false);
        test_support::frame(ctx, SIZE, time, events, |ui| {
            let out = text_input(ui, text, "Task name", "Enter", false, cache);
            flags = (out.submitted, out.cancelled);
        });
        flags
    }

    /// Focuses the field with Tab, after a settle.
    fn focus(ctx: &egui::Context, cache: &mut ShapeCache, text: &mut String) {
        settle(ctx, SIZE, |ui| {
            text_input(ui, text, "Task name", "Enter", false, cache);
        });
        frame(ctx, cache, text, 3.0, key_events(egui::Key::Tab));
    }

    #[test]
    fn pencil_ink_is_text_2() {
        assert_eq!(PENCIL_INK, color::TEXT_2);
        assert_ne!(PENCIL_INK, color::ICON_MUTED);
    }

    #[test]
    fn enter_submits_the_typed_text() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut text = String::new();
        focus(&ctx, &mut cache, &mut text);

        frame(
            &ctx,
            &mut cache,
            &mut text,
            3.1,
            vec![Event::Text("Write notes".into())],
        );
        assert_eq!(text, "Write notes");

        let (submitted, cancelled) =
            frame(&ctx, &mut cache, &mut text, 3.2, key_events(Key::Enter));
        assert!(submitted, "Enter submits");
        assert!(!cancelled);
    }

    #[test]
    fn escape_cancels_and_releases_focus() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut text = String::new();
        focus(&ctx, &mut cache, &mut text);

        let (submitted, cancelled) =
            frame(&ctx, &mut cache, &mut text, 3.1, key_events(Key::Escape));
        assert!(cancelled, "Esc cancels");
        assert!(!submitted);

        let mut still_focused = true;
        test_support::frame(&ctx, SIZE, 3.2, Vec::new(), |ui| {
            let out = text_input(ui, &mut text, "Task name", "Enter", false, &mut cache);
            still_focused = out.response.has_focus();
        });
        assert!(!still_focused, "Esc gives up focus");
    }

    #[test]
    fn enter_without_focus_does_nothing() {
        let ctx = test_support::ctx();
        let mut cache = ShapeCache::new();
        let mut text = String::new();
        settle(&ctx, SIZE, |ui| {
            text_input(ui, &mut text, "Task name", "Enter", false, &mut cache);
        });
        let (submitted, cancelled) =
            frame(&ctx, &mut cache, &mut text, 3.0, key_events(Key::Enter));
        assert!(!submitted && !cancelled);
    }
}
