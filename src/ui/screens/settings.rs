//! Settings screen (FigCraft screen 19, S3): the Timer, Sound and Window
//! groups. A control changes nothing itself. It returns a `SettingChange`, and
//! `main.rs` applies it: the shared copy and the engine change at once, and the
//! file is saved after a quiet period (`SaveQueue`).

use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Layout, Painter, Pos2, Rect, Role, ScrollArea, Sense, Ui,
    UiBuilder, Vec2, WidgetInfo,
};

use crate::brush::ShapeCache;
use crate::glass::{self, Look};
use crate::settings::Settings;
use crate::theme::{color, size, space, type_};
use crate::ui::Action;
use crate::widgets::slider::{self, slider};
use crate::widgets::stepper::stepper_with_width;
use crate::widgets::text_button::{text_button_fixed, Kind};
use crate::widgets::toggle::toggle;

/// Side inset of the column: the design puts it 40 px in (`space::XXL` + `space::S`).
const INSET: f32 = space::XXL + space::S;
/// Gap between the title and the first caption, and between groups. No token: 14 px in the design.
const GROUP_GAP: f32 = 14.0;
/// Gap from a caption to its card (`space::S`).
const CAPTION_GAP: f32 = space::S;
/// Card padding above and below its rows (`space::XS`).
const CARD_PAD: f32 = space::XS;
/// Row inset from the card's sides (`space::L`).
const ROW_INSET: f32 = space::L;
/// A row with one line of text. No token: 40 px in the design.
const ROW_H: f32 = 40.0;
/// A row with a hint under its label. No token: 44 px in the design.
const ROW_HINT_H: f32 = 44.0;
/// Width of every stepper in the column: the design's 116 px, so the − buttons line up.
const STEPPER_W: f32 = 116.0;
/// Size of the Pill position Reset button: 58 × 28 in the design.
const RESET_SIZE: Vec2 = Vec2::new(58.0, 28.0);
/// Width of the volume slider. No token: 140 px in the design.
const SLIDER_W: f32 = 140.0;

/// Stepper limits. They match `Settings::sanitize` (S1).
pub const FOCUS_RANGE: (u32, u32) = (1, 120);
pub const BREAK_RANGE: (u32, u32) = (1, 60);
pub const IDLE_RANGE: (u32, u32) = (1, 120);
pub const GOAL_RANGE: (u32, u32) = (1, 12);

/// How long the changes must be quiet before they are saved (S3, criterion 4).
pub const SAVE_DELAY: Duration = Duration::from_millis(300);

/// One change the screen asks for. Carries plain values so it is `Copy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingChange {
    Focus(u32),
    Break(u32),
    IdleReset(u32),
    DailyGoal(u32),
    Sound(bool),
    /// `preview` is true on release: the focus-end sound plays once at `value`.
    Volume {
        value: f32,
        preview: bool,
    },
    Autostart(bool),
    HideInFullscreen(bool),
    ReduceMotion(bool),
    /// Clears the saved pill position, so the pill returns to its default place.
    ResetPillPosition,
}

impl SettingChange {
    /// Writes the change into `settings`. Values are clamped to their ranges.
    pub fn apply(self, settings: &mut Settings) {
        match self {
            Self::Focus(minutes) => settings.focus_min = minutes,
            Self::Break(minutes) => settings.break_min = minutes,
            Self::IdleReset(minutes) => settings.idle_reset_min = minutes,
            Self::DailyGoal(blocks) => settings.daily_goal = blocks,
            Self::Sound(on) => settings.sound = on,
            Self::Volume { value, .. } => settings.volume = value,
            Self::Autostart(on) => settings.autostart = on,
            Self::HideInFullscreen(on) => settings.hide_in_fullscreen = on,
            Self::ReduceMotion(on) => settings.reduce_motion = on,
            Self::ResetPillPosition => settings.pos = None,
        }
        settings.sanitize();
    }
}

/// Turns a change into the one that should be kept, once the system has
/// answered. Start with Linux keeps the toggle where the system left it, as the
/// tray does: a failed sync reverts the toggle.
pub fn settle_change(
    change: SettingChange,
    sync: impl FnOnce(bool) -> Result<(), String>,
) -> SettingChange {
    match change {
        SettingChange::Autostart(wanted) => match sync(wanted) {
            Ok(()) => change,
            Err(err) => {
                eprintln!("failed to update autostart: {err}");
                SettingChange::Autostart(!wanted)
            }
        },
        other => other,
    }
}

/// Changes waiting to be saved. A later change to the same setting replaces
/// the earlier one, so the last value is the one saved.
#[derive(Debug, Default)]
pub struct SaveQueue {
    changes: Vec<SettingChange>,
    due: Option<Instant>,
}

impl SaveQueue {
    pub fn push(&mut self, change: SettingChange, now: Instant) {
        let kind = std::mem::discriminant(&change);
        self.changes
            .retain(|pending| std::mem::discriminant(pending) != kind);
        self.changes.push(change);
        self.due = Some(now + SAVE_DELAY);
    }

    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// True once `SAVE_DELAY` has passed since the last change.
    pub fn due(&self, now: Instant) -> bool {
        self.due.is_some_and(|due| now >= due)
    }

    /// Hands over the waiting changes and clears the timer.
    pub fn take(&mut self) -> Vec<SettingChange> {
        self.due = None;
        std::mem::take(&mut self.changes)
    }
}

/// The rows of the screen, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Focus,
    Break,
    IdleReset,
    DailyGoal,
    Sound,
    Volume,
    AutoStart,
    HideInFullscreen,
    PillPosition,
    ReduceMotion,
}

/// A row and where it sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub row: Row,
    pub rect: Rect,
}

/// A caption and its card.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub caption: &'static str,
    /// Top left of the caption.
    pub caption_at: Pos2,
    pub card: Rect,
    pub rows: Vec<Placed>,
}

/// Where everything sits, in the same coordinates as the origin it was given.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenLayout {
    /// Top left of the title.
    pub title_at: Pos2,
    pub groups: Vec<Group>,
    /// Height of the whole column, for the scroll area.
    pub height: f32,
}

/// Each group's rows, with whether the row has a hint line.
const TIMER: &[(Row, bool)] = &[
    (Row::Focus, false),
    (Row::Break, false),
    (Row::IdleReset, true),
    (Row::DailyGoal, false),
];
const SOUND: &[(Row, bool)] = &[(Row::Sound, false), (Row::Volume, false)];
const WINDOW: &[(Row, bool)] = &[
    (Row::AutoStart, false),
    (Row::HideInFullscreen, true),
    (Row::PillPosition, false),
    (Row::ReduceMotion, false),
];

fn row_height(hint: bool) -> f32 {
    if hint {
        ROW_HINT_H
    } else {
        ROW_H
    }
}

/// Places the column at `origin` in a `width` wide area. Pure, so tests can
/// check every position against the design.
pub fn layout(origin: Pos2, width: f32) -> ScreenLayout {
    let left = origin.x + INSET;
    let content_w = (width - 2.0 * INSET).max(0.0);
    let mut y = origin.y + type_::TITLE.line_height + GROUP_GAP;
    let mut groups = Vec::new();
    for (caption, rows) in [("Timer", TIMER), ("Sound", SOUND), ("Window", WINDOW)] {
        let caption_at = pos2(left, y);
        y += type_::CAPTION.line_height + CAPTION_GAP;

        let card_h = CARD_PAD * 2.0 + rows.iter().map(|&(_, hint)| row_height(hint)).sum::<f32>();
        let card = Rect::from_min_size(pos2(left, y), vec2(content_w, card_h));

        let mut row_top = card.top() + CARD_PAD;
        let mut placed = Vec::with_capacity(rows.len());
        for &(row, hint) in rows {
            let h = row_height(hint);
            let rect = Rect::from_min_size(
                pos2(card.left() + ROW_INSET, row_top),
                vec2(card.width() - 2.0 * ROW_INSET, h),
            );
            placed.push(Placed { row, rect });
            row_top += h;
        }
        groups.push(Group {
            caption,
            caption_at,
            card,
            rows: placed,
        });
        y = card.bottom() + GROUP_GAP;
    }
    ScreenLayout {
        title_at: pos2(left, origin.y),
        groups,
        height: y - GROUP_GAP - origin.y,
    }
}

/// The label of a row and its hint, if it has one.
fn copy(row: Row) -> (&'static str, Option<&'static str>) {
    match row {
        Row::Focus => ("Focus", None),
        Row::Break => ("Break", None),
        Row::IdleReset => (
            "Reset when idle",
            Some("Paused or waiting this long goes back to focus"),
        ),
        Row::DailyGoal => ("Daily goal", None),
        Row::Sound => ("Sound at the end of a block", None),
        Row::Volume => ("Volume", None),
        Row::AutoStart => ("Start with Linux", None),
        Row::HideInFullscreen => (
            "Hide in full screen",
            Some("The pill hides while a full-screen app is in front"),
        ),
        Row::PillPosition => ("Pill position", None),
        Row::ReduceMotion => ("Reduce motion", None),
    }
}

/// Vertical centres of a row's label and, with a hint, the hint. A row with a
/// hint centres its two lines as a block: the label, then the hint.
pub fn text_centres(rect: Rect, hint: bool) -> (f32, Option<f32>) {
    if !hint {
        return (rect.center().y, None);
    }
    let block = type_::BODY.line_height + type_::MICRO.line_height;
    let top = rect.top() + (rect.height() - block) / 2.0;
    (
        top + type_::BODY.line_height / 2.0,
        Some(top + type_::BODY.line_height + type_::MICRO.line_height / 2.0),
    )
}

/// Draws the screen in `body` and returns the action of this frame, if a
/// control was used.
pub fn show(
    ui: &mut Ui,
    body: Rect,
    settings: &Settings,
    shapes: &mut ShapeCache,
) -> Option<Action> {
    let mut action = None;
    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let lay = layout(ui.cursor().min, ui.available_width());
                ui.allocate_exact_size(vec2(ui.available_width(), lay.height), Sense::hover());

                let painter = ui.painter().clone();
                text(
                    &painter,
                    lay.title_at + vec2(0.0, type_::TITLE.line_height / 2.0),
                    "Settings",
                    type_::TITLE.font_id(),
                    color::INK,
                );
                for group in &lay.groups {
                    text(
                        &painter,
                        group.caption_at + vec2(0.0, type_::CAPTION.line_height / 2.0),
                        group.caption,
                        type_::CAPTION.font_id(),
                        color::TEXT_2,
                    );
                    glass::panel(&painter, group.card, Look::Frost);
                    for placed in &group.rows {
                        let next = row(ui, placed, settings, shapes);
                        action = action.or(next);
                    }
                }
            });
    });
    action
}

/// Draws one row's label and hint, then its control. Returns the change, if any.
fn row(
    ui: &mut Ui,
    placed: &Placed,
    settings: &Settings,
    shapes: &mut ShapeCache,
) -> Option<Action> {
    let rect = placed.rect;
    let (label, hint) = copy(placed.row);
    let (label_y, hint_y) = text_centres(rect, hint.is_some());
    let painter = ui.painter().clone();
    text(
        &painter,
        pos2(rect.left(), label_y + size::SETTINGS_BODY_INK_DROP),
        label,
        type_::BODY.font_id(),
        color::INK,
    );
    if let (Some(hint), Some(hint_y)) = (hint, hint_y) {
        micro_text(&painter, pos2(rect.left(), hint_y), hint);
    }

    let change = match placed.row {
        Row::Focus => step(
            ui,
            rect,
            settings.focus_min,
            FOCUS_RANGE,
            "min",
            label,
            shapes,
        )
        .map(SettingChange::Focus),
        Row::Break => step(
            ui,
            rect,
            settings.break_min,
            BREAK_RANGE,
            "min",
            label,
            shapes,
        )
        .map(SettingChange::Break),
        Row::IdleReset => step(
            ui,
            rect,
            settings.idle_reset_min,
            IDLE_RANGE,
            "min",
            label,
            shapes,
        )
        .map(SettingChange::IdleReset),
        Row::DailyGoal => step(
            ui,
            rect,
            settings.daily_goal,
            GOAL_RANGE,
            "blocks",
            label,
            shapes,
        )
        .map(SettingChange::DailyGoal),
        Row::Sound => switch(ui, rect, settings.sound, label, shapes)
            .then_some(SettingChange::Sound(!settings.sound)),
        Row::Volume => volume(ui, rect, settings.volume, label, shapes),
        Row::AutoStart => switch(ui, rect, settings.autostart, label, shapes)
            .then_some(SettingChange::Autostart(!settings.autostart)),
        Row::HideInFullscreen => switch(ui, rect, settings.hide_in_fullscreen, label, shapes)
            .then_some(SettingChange::HideInFullscreen(
                !settings.hide_in_fullscreen,
            )),
        Row::PillPosition => {
            reset(ui, rect, label, shapes).then_some(SettingChange::ResetPillPosition)
        }
        Row::ReduceMotion => switch(ui, rect, settings.reduce_motion, label, shapes)
            .then_some(SettingChange::ReduceMotion(!settings.reduce_motion)),
    };
    change.map(Action::Setting)
}

fn text(painter: &Painter, at: Pos2, text: &str, font: egui::FontId, color: egui::Color32) {
    painter.text(at, Align2::LEFT_CENTER, text, font, color);
}

/// Letter spacing of the Micro style, as a share of its size (0.01 em in
/// `tokens.md`). `theme::type_` has no field for it yet.
const MICRO_TRACKING_EM: f32 = 0.01;

/// A hint line: Micro, Text 2, with the style's letter spacing.
fn micro_text(painter: &Painter, at: Pos2, text: &str) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::text::TextFormat {
            font_id: type_::MICRO.font_id(),
            color: color::TEXT_2,
            extra_letter_spacing: type_::MICRO.size * MICRO_TRACKING_EM,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let top_left = at - vec2(0.0, galley.size().y / 2.0);
    painter.galley(top_left, galley, color::TEXT_2);
}

/// Runs `add` in `rect`, laid out right to left, so the control sits at the
/// card's inner edge.
fn control<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::right_to_left(Align::Center));
    ui.scope_builder(builder, add).inner
}

/// A stepper. `label` is the row's label, used in the buttons' accessible
/// names. Returns the new value when a press moves it.
fn step(
    ui: &mut Ui,
    rect: Rect,
    value: u32,
    range: (u32, u32),
    unit: &str,
    label: &str,
    shapes: &mut ShapeCache,
) -> Option<u32> {
    let next = control(ui, rect, |ui| {
        stepper_with_width(ui, value, range, unit, label, Some(STEPPER_W), shapes)
    })?;
    (next != value).then_some(next)
}

/// A toggle. `label` is the row's label, used as its accessible name. True when
/// it was clicked.
fn switch(ui: &mut Ui, rect: Rect, on: bool, label: &str, shapes: &mut ShapeCache) -> bool {
    control(ui, rect, |ui| toggle(ui, on, label, shapes)).clicked()
}

/// The Reset button of Pill position. `row_label` names the row it resets, so
/// a screen reader hears "Reset pill position" rather than a bare "Reset".
/// True when it was clicked.
fn reset(ui: &mut Ui, rect: Rect, row_label: &str, shapes: &mut ShapeCache) -> bool {
    control(ui, rect, |ui| {
        let response = text_button_fixed(ui, "Reset", Kind::Outline, RESET_SIZE, shapes);
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("Reset {}", row_label.to_lowercase()),
            )
        });
        response
    })
    .clicked()
}

/// The volume slider. `label` is the row's label, used as its accessible name.
/// Moving it asks for a change; releasing it also asks for a preview of the
/// focus-end sound.
fn volume(
    ui: &mut Ui,
    rect: Rect,
    value: f32,
    label: &str,
    shapes: &mut ShapeCache,
) -> Option<SettingChange> {
    let mut volume = value;
    let slider_rect = Rect::from_min_size(
        pos2(
            rect.right() - SLIDER_W,
            rect.center().y - slider::HIT_HEIGHT / 2.0,
        ),
        vec2(SLIDER_W, slider::HIT_HEIGHT),
    );
    let response = ui
        .scope_builder(UiBuilder::new().max_rect(slider_rect), |ui| {
            slider(ui, &mut volume, label, shapes)
        })
        .inner;
    if response.drag_stopped() || response.clicked() {
        Some(SettingChange::Volume {
            value: volume,
            preview: true,
        })
    } else if response.changed() {
        Some(SettingChange::Volume {
            value: volume,
            preview: false,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Position;
    use crate::widgets::test_support::{self, click_events, settle};
    use eframe::egui::{Modifiers, Vec2};

    const SIZE: Vec2 = Vec2::new(483.0, 640.0);
    fn body() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(483.0, 640.0))
    }

    fn row_rect(lay: &ScreenLayout, group: usize, index: usize) -> Rect {
        lay.groups[group].rows[index].rect
    }

    #[test]
    fn layout_matches_screen_19() {
        let lay = layout(pos2(0.0, 56.0), 483.0);
        assert_eq!(lay.title_at, pos2(40.0, 56.0));
        assert_eq!(lay.groups[0].caption_at, pos2(40.0, 90.0), "Timer caption");
        assert_eq!(
            lay.groups[0].card,
            Rect::from_min_size(pos2(40.0, 114.0), vec2(403.0, 172.0))
        );
        assert_eq!(
            row_rect(&lay, 0, 0),
            Rect::from_min_size(pos2(56.0, 118.0), vec2(371.0, 40.0)),
            "Focus"
        );
        assert_eq!(
            row_rect(&lay, 0, 2),
            Rect::from_min_size(pos2(56.0, 198.0), vec2(371.0, 44.0)),
            "Reset when idle has a hint"
        );
        assert_eq!(lay.groups[1].caption_at, pos2(40.0, 300.0), "Sound caption");
        assert_eq!(lay.groups[1].card.height(), 88.0);
        assert_eq!(
            lay.groups[2].caption_at,
            pos2(40.0, 426.0),
            "Window caption"
        );
        assert_eq!(
            row_rect(&lay, 2, 1),
            Rect::from_min_size(pos2(56.0, 494.0), vec2(371.0, 44.0)),
            "Hide in full screen has a hint"
        );
        assert_eq!(
            row_rect(&lay, 2, 2),
            Rect::from_min_size(pos2(56.0, 538.0), vec2(371.0, 40.0)),
            "Pill position"
        );
        assert_eq!(
            row_rect(&lay, 2, 3),
            Rect::from_min_size(pos2(56.0, 578.0), vec2(371.0, 40.0)),
            "Reduce motion"
        );
    }

    #[test]
    fn column_is_566_high_like_the_design() {
        assert_eq!(layout(pos2(0.0, 0.0), 483.0).height, 566.0);
    }

    #[test]
    fn window_order_follows_the_design_not_the_plan() {
        let lay = layout(pos2(0.0, 0.0), 483.0);
        let rows: Vec<Row> = lay.groups[2].rows.iter().map(|p| p.row).collect();
        assert_eq!(
            rows,
            [
                Row::AutoStart,
                Row::HideInFullscreen,
                Row::PillPosition,
                Row::ReduceMotion
            ]
        );
    }

    #[test]
    fn two_line_rows_centre_their_text_block() {
        let rect = Rect::from_min_size(pos2(56.0, 198.0), vec2(371.0, 44.0));
        let (label, hint) = text_centres(rect, true);
        assert_eq!(label, 198.0 + 6.0 + 9.0, "label box is 6..24 in the row");
        assert_eq!(
            hint,
            Some(198.0 + 24.0 + 7.0),
            "hint box is 24..38 in the row"
        );
        assert_eq!(
            text_centres(rect, false),
            (220.0, None),
            "one line: centred"
        );
    }

    #[test]
    fn each_change_writes_only_its_own_field() {
        let base = Settings {
            pos: Some(Position { x: 10, y: 20 }),
            ..Settings::default()
        };
        let cases = [
            (SettingChange::Focus(40), "focus_min"),
            (SettingChange::Break(10), "break_min"),
            (SettingChange::IdleReset(20), "idle_reset_min"),
            (SettingChange::DailyGoal(6), "daily_goal"),
            (SettingChange::Sound(false), "sound"),
            (
                SettingChange::Volume {
                    value: 0.3,
                    preview: false,
                },
                "volume",
            ),
            (SettingChange::Autostart(true), "autostart"),
            (SettingChange::HideInFullscreen(true), "hide_in_fullscreen"),
            (SettingChange::ReduceMotion(true), "reduce_motion"),
            (SettingChange::ResetPillPosition, "pos"),
        ];
        for (change, field) in cases {
            let mut settings = base.clone();
            change.apply(&mut settings);
            assert_eq!(changed_fields(&base, &settings), vec![field], "{change:?}");
        }
    }

    /// The names of the fields that differ between two settings.
    fn changed_fields(before: &Settings, after: &Settings) -> Vec<String> {
        let before = serde_json::to_value(before).unwrap();
        let after = serde_json::to_value(after).unwrap();
        before
            .as_object()
            .unwrap()
            .iter()
            .filter(|(key, value)| after.get(*key) != Some(value))
            .map(|(key, _)| key.clone())
            .collect()
    }

    #[test]
    fn steppers_stay_inside_their_ranges() {
        // Each stepper's change, the field it writes, and its range.
        type Stepper = (fn(u32) -> SettingChange, fn(&Settings) -> u32, (u32, u32));
        let steppers: [Stepper; 4] = [
            (SettingChange::Focus, |s| s.focus_min, FOCUS_RANGE),
            (SettingChange::Break, |s| s.break_min, BREAK_RANGE),
            (SettingChange::IdleReset, |s| s.idle_reset_min, IDLE_RANGE),
            (SettingChange::DailyGoal, |s| s.daily_goal, GOAL_RANGE),
        ];
        for (make, read, (min, max)) in steppers {
            let mut settings = Settings::default();
            make(0).apply(&mut settings);
            assert_eq!(read(&settings), min, "below the range");
            make(u32::MAX).apply(&mut settings);
            assert_eq!(read(&settings), max, "above the range");
        }
    }

    #[test]
    fn volume_clamps_to_zero_and_one() {
        let mut settings = Settings::default();
        let volume = |value| SettingChange::Volume {
            value,
            preview: false,
        };
        volume(2.0).apply(&mut settings);
        assert_eq!(settings.volume, 1.0);
        volume(-0.5).apply(&mut settings);
        assert_eq!(settings.volume, 0.0);
    }

    #[test]
    fn five_quick_clicks_make_one_save_with_the_last_value() {
        let t0 = Instant::now();
        let mut queue = SaveQueue::default();
        let mut saves: Vec<Vec<SettingChange>> = Vec::new();

        for (step, focus) in [26, 27, 28, 29, 30].into_iter().enumerate() {
            let now = t0 + Duration::from_millis(step as u64 * 50);
            queue.push(SettingChange::Focus(focus), now);
            save_when_due(&mut queue, now, &mut saves);
        }
        assert!(saves.is_empty(), "still inside the quiet period");

        save_when_due(&mut queue, t0 + Duration::from_millis(400), &mut saves);
        assert!(saves.is_empty(), "300 ms after the last click is not yet");

        save_when_due(&mut queue, t0 + Duration::from_millis(500), &mut saves);
        assert_eq!(saves, vec![vec![SettingChange::Focus(30)]]);

        save_when_due(&mut queue, t0 + Duration::from_secs(5), &mut saves);
        assert_eq!(saves.len(), 1, "nothing is left to save");
        assert!(queue.is_empty());
    }

    /// The saver the app would call: writes the waiting changes once they are due.
    fn save_when_due(queue: &mut SaveQueue, now: Instant, saves: &mut Vec<Vec<SettingChange>>) {
        if queue.due(now) {
            saves.push(queue.take());
        }
    }

    #[test]
    fn a_failed_autostart_change_reverts_the_toggle() {
        assert_eq!(
            settle_change(SettingChange::Autostart(true), |_| Ok(())),
            SettingChange::Autostart(true)
        );
        assert_eq!(
            settle_change(SettingChange::Autostart(true), |_| Err("no folder".into())),
            SettingChange::Autostart(false)
        );
        assert_eq!(
            settle_change(SettingChange::Autostart(false), |_| Err("no folder".into())),
            SettingChange::Autostart(true)
        );
        assert_eq!(
            settle_change(SettingChange::Sound(false), |_| panic!("not called")),
            SettingChange::Sound(false)
        );
    }

    /// One frame of the screen with `events`, after it has settled.
    fn run(settings: &Settings, modifiers: Modifiers, events: Vec<egui::Event>) -> Option<Action> {
        let ctx = test_support::ctx();
        let mut shapes = ShapeCache::default();
        let mut draw = |ui: &mut Ui| show(ui, body(), settings, &mut shapes);
        settle(&ctx, SIZE, &mut draw);
        test_support::frame_with_modifiers(&ctx, SIZE, 3.0, events, modifiers, &mut draw)
    }

    /// The centre of the stepper's plus button in the row at `rect`.
    fn plus_at(rect: Rect) -> Pos2 {
        pos2(rect.right() - 12.0, rect.center().y)
    }

    fn lay() -> ScreenLayout {
        layout(pos2(0.0, 0.0), 483.0)
    }

    #[test]
    fn controls_are_named_by_their_row_labels() {
        let ctx = test_support::ctx();
        ctx.enable_accesskit();
        let mut shapes = ShapeCache::default();
        let settings = Settings::default();
        let mut draw = |ui: &mut Ui| show(ui, body(), &settings, &mut shapes);
        settle(&ctx, SIZE, &mut draw);
        let (_, output) = test_support::frame_output(&ctx, SIZE, 3.0, Vec::new(), &mut draw);
        let labels = test_support::labels(&output);
        for expected in [
            "Decrease Focus",
            "Increase Focus",
            "Decrease Break",
            "Increase Break",
            "Decrease Reset when idle",
            "Increase Reset when idle",
            "Decrease Daily goal",
            "Increase Daily goal",
            "Sound at the end of a block",
            "Volume",
            "Start with Linux",
            "Hide in full screen",
            "Reset pill position",
            "Reduce motion",
        ] {
            assert!(
                labels.iter().any(|label| label == expected),
                "missing label {expected:?} in {labels:?}"
            );
        }
    }

    #[test]
    fn clicking_plus_asks_for_one_more_minute() {
        let rect = row_rect(&lay(), 0, 0);
        let action = run(
            &Settings::default(),
            Modifiers::default(),
            click_events(plus_at(rect)),
        );
        assert_eq!(action, Some(Action::Setting(SettingChange::Focus(26))));
    }

    #[test]
    fn shift_click_plus_steps_by_five() {
        let rect = row_rect(&lay(), 0, 0);
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let action = run(&Settings::default(), shift, click_events(plus_at(rect)));
        assert_eq!(action, Some(Action::Setting(SettingChange::Focus(30))));
    }

    #[test]
    fn a_stepper_at_its_limit_asks_for_nothing() {
        let rect = row_rect(&lay(), 0, 0);
        let settings = Settings {
            focus_min: 120,
            ..Settings::default()
        };
        let action = run(&settings, Modifiers::default(), click_events(plus_at(rect)));
        assert_eq!(action, None);
    }

    #[test]
    fn clicking_the_sound_toggle_turns_sound_off() {
        let rect = row_rect(&lay(), 1, 0);
        let action = run(
            &Settings::default(),
            Modifiers::default(),
            click_events(pos2(rect.right() - 18.0, rect.center().y)),
        );
        assert_eq!(action, Some(Action::Setting(SettingChange::Sound(false))));
    }

    #[test]
    fn clicking_reset_asks_to_clear_the_pill_position() {
        let rect = row_rect(&lay(), 2, 2);
        let action = run(
            &Settings::default(),
            Modifiers::default(),
            click_events(pos2(rect.right() - 20.0, rect.center().y)),
        );
        assert_eq!(
            action,
            Some(Action::Setting(SettingChange::ResetPillPosition))
        );
    }

    #[test]
    fn a_volume_click_asks_for_a_preview_at_the_new_value() {
        let rect = row_rect(&lay(), 1, 1);
        // The track runs from 8 px in from the slider's left edge to 8 px short of its right.
        let slider_left = rect.right() - SLIDER_W;
        let track_left = slider_left + 8.0;
        let track_right = rect.right() - 8.0;
        let x = (track_left + track_right) / 2.0;
        let action = run(
            &Settings::default(),
            Modifiers::default(),
            click_events(pos2(x, rect.center().y)),
        );
        match action {
            Some(Action::Setting(SettingChange::Volume { value, preview })) => {
                assert!(preview, "a click releases the slider");
                assert!(
                    (value - 0.5).abs() < 0.03,
                    "middle of the track, got {value}"
                );
            }
            other => panic!("expected a volume change, got {other:?}"),
        }
    }
}
