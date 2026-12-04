//! Layout geometry for the Timer screen.
//!
//! Pure functions from the body rectangle to every control's rectangle, so the
//! screen only draws and the tests can find clicks without hard-coding them.

use eframe::egui::{Pos2, Rect, Vec2};

use crate::mascot;
use crate::theme::type_;
use crate::widgets::tabs;
use crate::widgets::text_input::INPUT_H;

use super::{
    BOTTOM_PAD, CAPTION_H, CARD_PAD_TOP, CARD_PAD_X, CHIP_H, COLUMN_W, COLUMN_X, CONTROLS_GAP,
    CONTROL_GAP, DIAL_H, DIAL_W, EMPTY_CAPTION_LINES, EMPTY_GAP, EMPTY_ICON, EMPTY_PAD_BOTTOM,
    EMPTY_PAD_TOP, GAP, LINE_H, LIST_INSET, LIST_PAD_BOTTOM, LIST_PAD_TOP, MAIN_D, ROW_GAP,
    RUN_BOTTOM, RUN_CHIP_TOP, RUN_GAP, RUN_LINE_TO_CONTROLS, SEE_ALL_W, SIDE_D, TITLE_GAP,
};

/// The row of controls: Music, main and third, centred on `centre_x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub music: Rect,
    pub main: Rect,
    pub third: Rect,
}

/// Every rectangle of the Home layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HomeLayout {
    /// The half-face mascot's area, from the window's left edge to the column.
    pub mascot: Rect,
    pub dial: Rect,
    pub input: Rect,
    pub card: Rect,
    pub tabs: Rect,
    pub see_all: Rect,
    /// Where the empty state sits: the card below the tabs.
    pub empty: Rect,
    /// Where the rows scroll: the card below the tabs. `None` for the empty state.
    pub list: Option<Rect>,
    pub controls: Controls,
}

/// What the card holds below its tabs. The card hugs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardBody {
    /// No rows: the empty state (screen 15).
    Empty,
    /// Rows of this total height, gaps included. The card grows to hold them
    /// until the controls need the room; the list then scrolls.
    List(f32),
}

/// The total height of rows with heights `heights`, with the gaps between them.
pub fn list_height(heights: &[f32]) -> f32 {
    let rows: f32 = heights.iter().sum();
    rows + ROW_GAP * heights.len().saturating_sub(1) as f32
}

/// The controls row with its centre line at `main_centre_y`.
fn controls_at(centre_x: f32, main_centre_y: f32) -> Controls {
    let main = Rect::from_center_size(Pos2::new(centre_x, main_centre_y), Vec2::splat(MAIN_D));
    let reach = MAIN_D / 2.0 + CONTROL_GAP + SIDE_D / 2.0;
    let side = |dx: f32| {
        Rect::from_center_size(Pos2::new(centre_x + dx, main_centre_y), Vec2::splat(SIDE_D))
    };
    Controls {
        music: side(-reach),
        main,
        third: side(reach),
    }
}

/// Every rectangle of a running layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunningLayout {
    /// The chip's row: full body width, the chip centred in it.
    pub chip: Rect,
    /// The mascot's box, 260 px wide (less when the window is short).
    pub mascot: Rect,
    /// The time, or "Time up!": the box the text is centred in.
    pub time: Rect,
    /// The task line, when the state has one.
    pub line: Option<Rect>,
    pub controls: Controls,
    /// Under the controls: the Stop caption while Stop is armed.
    pub caption: Rect,
}

/// The running layout (screens 2–6, 12, 13) for the body below the top bar.
///
/// The column is top-anchored, as in the design: the chip sits 20 px under the
/// top bar, and everything below it follows. `time_h` is the height of the time
/// block (36 for the countdown, 28 for "Time up!"), so "Time up!" lifts the
/// controls by 8 px. With no line, the column moves so that it stays centred on
/// the same line. In a short window the mascot gives up height first.
pub fn running_layout(body: Rect, has_line: bool, time_h: f32) -> RunningLayout {
    let centre_x = body.center().x;
    // Without a line the column loses the line and its gap (30 px); half of it
    // comes off the top, so the column stays centred.
    let line_block = if has_line { LINE_H + RUN_GAP } else { 0.0 };
    let top = body.top() + RUN_CHIP_TOP + (LINE_H + RUN_GAP - line_block) / 2.0;

    // Everything in the column except the mascot, from the chip's top.
    let fixed = CHIP_H + RUN_GAP + RUN_GAP + time_h + line_block + RUN_LINE_TO_CONTROLS + MAIN_D;
    let room = body.bottom() - RUN_BOTTOM - top - fixed;
    // Whole pixels: a fractional height moves the controls off the design's grid
    // (the main button's outline then covers 65 rows instead of 64).
    let mascot_h = room.clamp(0.0, mascot::BOX_H).round();

    let chip_row =
        Rect::from_min_size(Pos2::new(body.left(), top), Vec2::new(body.width(), CHIP_H));
    let mascot = Rect::from_min_size(
        Pos2::new(centre_x - mascot::BOX_W / 2.0, chip_row.bottom() + RUN_GAP),
        Vec2::new(mascot::BOX_W, mascot_h),
    );
    let time = Rect::from_min_size(
        Pos2::new(body.left(), mascot.bottom() + RUN_GAP),
        Vec2::new(body.width(), time_h),
    );
    let line = has_line.then(|| {
        Rect::from_min_size(
            Pos2::new(body.left(), time.bottom() + RUN_GAP),
            Vec2::new(body.width(), LINE_H),
        )
    });
    let above_controls = line.map_or(time.bottom(), |line| line.bottom());
    let controls = controls_at(
        centre_x,
        above_controls + RUN_LINE_TO_CONTROLS + MAIN_D / 2.0,
    );
    let caption = Rect::from_min_size(
        Pos2::new(body.left(), controls.main.bottom() + RUN_GAP),
        Vec2::new(body.width(), CAPTION_H),
    );

    RunningLayout {
        chip: chip_row,
        mascot,
        time,
        line,
        controls,
        caption,
    }
}

/// The Home controls: they follow the card (`CONTROLS_GAP` below `card_bottom`),
/// and stay on the window when a short window would push them off the bottom.
fn home_controls(body: Rect, centre_x: f32, card_bottom: f32) -> Controls {
    let follows_card = card_bottom + CONTROLS_GAP + MAIN_D / 2.0;
    let pinned = body.bottom() - BOTTOM_PAD - MAIN_D / 2.0;
    controls_at(centre_x, follows_card.min(pinned))
}

/// The height of the empty state: icon, title and two caption lines. Pure, so
/// the layout needs no font measurement; the text is centred inside this box.
pub(super) fn empty_block_height() -> f32 {
    EMPTY_ICON
        + EMPTY_GAP
        + type_::SUBTITLE.line_height
        + TITLE_GAP
        + EMPTY_CAPTION_LINES * type_::CAPTION.line_height
}

/// The Home layout (screens 1, 15 and 16). The task card hugs its content, so
/// the controls sit just under it. A short window (520 px) shrinks the card
/// first, from the bottom, and a long list scrolls inside it.
pub fn home_layout(body: Rect, body_kind: CardBody) -> HomeLayout {
    let column_x = body.left() + COLUMN_X;
    let centre_x = column_x + COLUMN_W / 2.0;

    let dial = Rect::from_min_size(
        Pos2::new(centre_x - DIAL_W / 2.0, body.top()),
        Vec2::new(DIAL_W, DIAL_H),
    );
    let input = Rect::from_min_size(
        Pos2::new(column_x, dial.bottom() + GAP),
        Vec2::new(COLUMN_W, INPUT_H),
    );

    let card_top = input.bottom() + GAP;
    let tabs_h = tabs::row_height(&type_::CAPTION);
    let content_h = match body_kind {
        CardBody::Empty => {
            CARD_PAD_TOP + tabs_h + EMPTY_PAD_TOP + empty_block_height() + EMPTY_PAD_BOTTOM
        }
        CardBody::List(height) => CARD_PAD_TOP + tabs_h + LIST_PAD_TOP + height + LIST_PAD_BOTTOM,
    };
    let controls = home_controls(body, centre_x, card_top + content_h);
    let card_bottom = (card_top + content_h)
        .min(controls.main.top() - CONTROLS_GAP)
        .max(card_top);
    let card = Rect::from_min_max(
        Pos2::new(column_x, card_top),
        Pos2::new(column_x + COLUMN_W, card_bottom),
    );

    let tabs_rect = Rect::from_min_size(
        card.min + Vec2::new(CARD_PAD_X, CARD_PAD_TOP),
        Vec2::new(
            card.width() - 2.0 * CARD_PAD_X,
            tabs::row_height(&type_::CAPTION),
        ),
    );
    let see_all = Rect::from_min_max(
        Pos2::new(card.right() - CARD_PAD_X - SEE_ALL_W, tabs_rect.top()),
        Pos2::new(card.right() - CARD_PAD_X, tabs_rect.bottom()),
    );
    let empty = Rect::from_min_max(Pos2::new(card.left(), tabs_rect.bottom()), card.max);
    let list = match body_kind {
        CardBody::Empty => None,
        CardBody::List(_) => {
            let top = tabs_rect.bottom() + LIST_PAD_TOP;
            Some(Rect::from_min_max(
                Pos2::new(card.left() + LIST_INSET, top),
                Pos2::new(
                    card.right() - LIST_INSET,
                    (card.bottom() - LIST_PAD_BOTTOM).max(top),
                ),
            ))
        }
    };

    // Kept where it was when the controls sat at the bottom: the controls now
    // move up with the card, and the mascot must not move with them.
    let mascot_bottom = body.bottom() - BOTTOM_PAD - MAIN_D / 2.0;
    let mascot = Rect::from_min_max(body.min, Pos2::new(column_x, mascot_bottom));

    HomeLayout {
        mascot,
        dial,
        input,
        card,
        tabs: tabs_rect,
        see_all,
        empty,
        list,
        controls,
    }
}
