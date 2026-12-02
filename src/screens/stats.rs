//! Stats screen: this week (H3, FigCraft screens 11 and 18). Two totals cards
//! (To-do, Completed), the summary line and a bar chart of the last seven days.
//!
//! The numbers, the layout, the bar rectangles and the hover test are pure
//! functions, so the tests can check them without a window. The screen only
//! draws what they return.

use chrono::{Days, NaiveDate};
use eframe::egui::{Align2, Color32, CornerRadius, Painter, Pos2, Rect, Ui, Vec2};

use crate::glass::{self, Look};
use crate::history::{self, BlockRecord};
use crate::tasks::{self, TaskList};
use crate::theme::{color, radius, shadow, space, type_, TextStyleSpec};
use crate::ui::Action;

// ---------- design values ----------
//
// Positions are read from FigCraft screen 11 (483 × 640, body top at 56). They
// are not tokens yet: as in the other screens, the look is what has to match.
// Colours, type and radii come from `theme`.

/// Days in the chart: the seven days ending today (H2's `by_day`).
const DAYS: usize = 7;
/// Side margin of the content from the window's edges (40 px on screen 11).
const MARGIN_X: f32 = 40.0;
/// Totals cards: top from the body's top, height, text inset (screen 11).
const CARD_TOP: f32 = 34.0;
const CARD_H: f32 = 90.0;
const CARD_GAP: f32 = space::L;
const CARD_PAD: f32 = 20.0;
/// Text offsets inside a card, from its top: the label, then the number.
const CARD_LABEL_TOP: f32 = 16.0;
const CARD_NUMBER_TOP: f32 = 37.0;
/// "Pomodoros by day" and the summary, from the body's top.
const CAPTION_TOP: f32 = 138.0;
const SUMMARY_TOP: f32 = 157.0;
/// The plot: value top at `PLOT_TOP`, zero at `PLOT_BOTTOM` (screen 11 gridlines
/// at y 300 and 522, body top 56). The tick labels sit left of it, in `AXIS_W`.
const PLOT_TOP: f32 = 244.0;
const PLOT_BOTTOM: f32 = 466.0;
const AXIS_W: f32 = 24.0;
const TICK_GAP: f32 = 5.0;
/// The axis always reaches at least 12, so an empty week (screen 18) and a
/// 10-pomodoro week (screen 11) share the same gridlines.
const AXIS_FLOOR: u32 = 10;
/// Bars: 24 px wide, rounded at the top (4 px).
const BAR_W: f32 = 24.0;
const BAR_RADIUS: u8 = 4;
/// Gap from a bar's top to the value above today's bar, and from a bar's top to
/// the tooltip's bottom edge.
const VALUE_GAP: f32 = 4.0;
const TIP_GAP: f32 = 10.0;
/// Tooltip box: 24 px side padding (`space::XL`), 7 px top and bottom, 2 px
/// between the date and the count (screen 11's box is 119 × 47).
const TIP_PAD_X: f32 = space::XL;
const TIP_PAD_Y: f32 = 7.0;
const TIP_LINE_GAP: f32 = 2.0;
/// Weekday labels: their top sits this far under the baseline.
const X_LABEL_TOP: f32 = 6.0;
/// How far under the plot the weekday labels reach, for the hover area.
const X_LABEL_H: f32 = 16.0;
/// The empty-state note is centred this far above the plot's centre (screen 18).
const NOTE_OFFSET_Y: f32 = -8.0;

/// Copy of the screen (FigCraft screens 11 and 18).
const TITLE: &str = "This week";
const TODO_LABEL: &str = "To-do";
const COMPLETED_LABEL: &str = "Completed";
const CAPTION: &str = "Pomodoros by day";
const TODAY_LABEL: &str = "Today";
const EMPTY_NOTE: &str = "Finish a focus block and it shows up here";

// ---------- pure logic ----------

/// The two totals: open tasks today, and tasks completed in the seven days
/// ending today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Totals {
    pub to_do: usize,
    pub completed: usize,
}

/// Everything the screen shows for the week ending on `today`.
#[derive(Clone, Debug, PartialEq)]
pub struct Week {
    /// Pomodoros per day, oldest first; the last entry is today.
    pub days: [(NaiveDate, u32); DAYS],
    pub totals: Totals,
    /// "41 pomodoros · 17h 5m of focus", or "No pomodoros yet".
    pub summary: String,
    /// Gridline values of the chart, from 0 up to the top of the axis.
    pub ticks: Vec<u32>,
}

impl Week {
    /// Pomodoros per day alone, oldest first.
    pub fn counts(&self) -> [u32; DAYS] {
        std::array::from_fn(|index| self.days[index].1)
    }

    /// Pomodoros in the week.
    pub fn pomodoros(&self) -> u32 {
        self.counts().iter().sum()
    }
}

/// The week ending on `today` from the block records and the task list (H3).
pub fn week(records: &[BlockRecord], tasks: &TaskList, today: NaiveDate) -> Week {
    let first = today
        .checked_sub_days(Days::new(DAYS as u64 - 1))
        .unwrap_or(NaiveDate::MIN);
    let days = history::by_day(records, today);
    let pomodoros: u32 = days.iter().map(|(_, count)| count).sum();
    let minutes = history::focus_minutes(records, first, today);
    let counts = days.map(|(_, count)| count);
    Week {
        days,
        totals: Totals {
            to_do: tasks.open_count(today),
            completed: tasks.done_count(first, today),
        },
        summary: history::week_summary(pomodoros, minutes),
        ticks: axis(&counts),
    }
}

/// Gridlines for the counts: round values up to the largest count, and never
/// below `AXIS_FLOOR`.
pub fn axis(counts: &[u32; DAYS]) -> Vec<u32> {
    let largest = counts.iter().copied().max().unwrap_or(0);
    history::nice_ticks(largest.max(AXIS_FLOOR))
}

/// Where the card rectangles and text sit, and the plot, for a body rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatsLayout {
    /// The title's top-left corner (the top of the body).
    pub title: Pos2,
    /// The To-do and Completed cards, side by side.
    pub cards: [Rect; 2],
    /// "Pomodoros by day" and the summary line, top-left corners.
    pub caption: Pos2,
    pub summary: Pos2,
    /// The plot: its top edge is the top gridline, its bottom edge is zero.
    pub plot: Rect,
}

/// The layout of the screen inside `body`.
pub fn layout(body: Rect) -> StatsLayout {
    let left = body.left() + MARGIN_X;
    let right = body.right() - MARGIN_X;
    // Whole pixels: the design's cards are 194 and 193 px wide, so their edges
    // land on 40, 234 and 250 (the half pixel goes to the first card).
    let first_w = ((right - left - CARD_GAP) / 2.0).round();
    let second_left = left + first_w + CARD_GAP;
    let top = body.top();
    let card =
        |x: f32, w: f32| Rect::from_min_size(Pos2::new(x, top + CARD_TOP), Vec2::new(w, CARD_H));
    StatsLayout {
        title: Pos2::new(left, top),
        cards: [card(left, first_w), card(second_left, right - second_left)],
        caption: Pos2::new(left, top + CAPTION_TOP),
        summary: Pos2::new(left, top + SUMMARY_TOP),
        plot: Rect::from_min_max(
            Pos2::new(left + AXIS_W, top + PLOT_TOP),
            Pos2::new(right, top + PLOT_BOTTOM),
        ),
    }
}

/// The part of the plot that belongs to day `index` (0 = six days ago). The
/// seven slots split the plot's width evenly.
pub fn slot_rect(plot: Rect, index: usize) -> Rect {
    let width = plot.width() / DAYS as f32;
    let left = plot.left() + width * index as f32;
    Rect::from_min_max(
        Pos2::new(left, plot.top()),
        Pos2::new(left + width, plot.bottom()),
    )
}

/// The y of a gridline with value `value` on an axis that tops out at `top`.
pub fn gridline_y(plot: Rect, value: u32, top: u32) -> f32 {
    plot.bottom() - plot.height() * value as f32 / top.max(1) as f32
}

/// The bar rectangles: each bar is `BAR_W` wide, centred in its slot, and as
/// tall as its count is of the top gridline. A zero count gives a zero-height
/// rectangle at the baseline. `ticks` are the gridlines from `axis`.
pub fn bar_rects(counts: [u32; DAYS], plot: Rect, ticks: &[u32]) -> [Rect; DAYS] {
    let top = ticks.last().copied().unwrap_or(1).max(1);
    std::array::from_fn(|index| {
        let centre = slot_rect(plot, index).center().x;
        let scale = plot.height() / top as f32;
        let height = counts[index].min(top) as f32 * scale;
        Rect::from_min_max(
            Pos2::new(centre - BAR_W / 2.0, plot.bottom() - height),
            Pos2::new(centre + BAR_W / 2.0, plot.bottom()),
        )
    })
}

/// The day under `pos`, if any. The hover area is the plot and the weekday
/// labels under it, column by column.
pub fn day_at(pos: Pos2, plot: Rect) -> Option<usize> {
    let area = Rect::from_min_max(
        plot.left_top(),
        Pos2::new(plot.right(), plot.bottom() + X_LABEL_H),
    );
    if !area.contains(pos) {
        return None;
    }
    let width = plot.width() / DAYS as f32;
    let index = ((pos.x - plot.left()) / width) as usize;
    Some(index.min(DAYS - 1))
}

/// The two lines of a day's tooltip: "Fri 27 Nov" and "9 pomodoros".
pub fn tooltip_lines(day: NaiveDate, count: u32) -> [String; 2] {
    [
        day.format("%a %-d %b").to_string(),
        tasks::pomodoro_text(count),
    ]
}

/// The tooltip box for a bar: centred over it, its bottom edge `TIP_GAP` above
/// the bar's top.
pub fn tooltip_rect(bar: Rect, text: Vec2) -> Rect {
    let size = Vec2::new(text.x + TIP_PAD_X * 2.0, text.y + TIP_PAD_Y * 2.0);
    let bottom = bar.top() - TIP_GAP;
    Rect::from_min_size(
        Pos2::new(bar.center().x - size.x / 2.0, bottom - size.y),
        size,
    )
}

/// The bar's top on a whole pixel, rounded down, as the design draws it. The
/// bottom stays on the baseline.
fn snap_top(bar: Rect) -> Rect {
    Rect::from_min_max(Pos2::new(bar.left(), bar.top().floor()), bar.max)
}

/// The colour of a bar: today's is the highlight, a bar under the pointer is
/// Text 2, the others are the neutral data colour (screen 11).
pub fn bar_colour(index: usize, hovered: Option<usize>) -> Color32 {
    if hovered == Some(index) {
        color::TEXT_2
    } else if index == DAYS - 1 {
        color::DATA_HIGHLIGHT
    } else {
        color::DATA_NEUTRAL
    }
}

/// The weekday label under a bar, or "Today" for the last one.
fn day_label(index: usize, day: NaiveDate) -> String {
    if index == DAYS - 1 {
        TODAY_LABEL.to_owned()
    } else {
        day.format("%a").to_string()
    }
}

// ---------- state ----------

/// What the screen keeps between frames.
#[derive(Debug, Default)]
pub struct StatsUiState {
    /// The bar the pointer was over last frame.
    hovered: Option<usize>,
    /// Debug builds only: a bar kept hovered (`--debug-hover-bar`), since the
    /// compare tool cannot move the pointer.
    #[cfg(debug_assertions)]
    pinned: Option<usize>,
}

impl StatsUiState {
    /// Keeps bar `index` hovered from now on (debug builds only).
    #[cfg(debug_assertions)]
    pub fn pin_bar_for_debug(&mut self, index: usize) {
        self.pinned = Some(index.min(DAYS - 1));
    }

    /// The bar whose tooltip shows: the pinned one in a debug run, else the hovered one.
    fn shown(&self) -> Option<usize> {
        #[cfg(debug_assertions)]
        if let Some(pinned) = self.pinned {
            return Some(pinned);
        }
        self.hovered
    }
}

/// What the screen reads each frame. `ui.rs` builds it from the app state.
pub struct StatsCtx<'a> {
    /// Every finished focus block (H1). The screen takes the seven days from it.
    pub records: &'a [BlockRecord],
    pub tasks: &'a TaskList,
    /// Today's local date: the chart ends on it.
    pub today: NaiveDate,
    /// The window's look: the totals cards are panels.
    pub look: Look,
}

// ---------- drawing ----------

/// Draws the screen in `body`. The screen takes no actions yet.
pub fn show(ui: &mut Ui, body: Rect, ctx: &StatsCtx, state: &mut StatsUiState) -> Option<Action> {
    let week = week(ctx.records, ctx.tasks, ctx.today);
    let lay = layout(body);
    state.hovered = ui
        .input(|input| input.pointer.hover_pos())
        .and_then(|pos| day_at(pos, lay.plot));
    let painter = ui.painter();

    painter.text(
        lay.title,
        Align2::LEFT_TOP,
        TITLE,
        type_::TITLE.font_id(),
        color::INK,
    );
    draw_cards(painter, &lay, &week, ctx.look);
    painter.text(
        lay.caption,
        Align2::LEFT_TOP,
        CAPTION,
        type_::CAPTION.font_id(),
        color::TEXT_2,
    );
    painter.text(
        lay.summary,
        Align2::LEFT_TOP,
        &week.summary,
        type_::BODY.font_id(),
        color::INK,
    );
    draw_chart(painter, &lay, &week, state.shown());
    None
}

/// The two totals: label (Subtitle, Text 2) and number (Display, Primary deep).
fn draw_cards(painter: &Painter, lay: &StatsLayout, week: &Week, look: Look) {
    let totals = [
        (TODO_LABEL, week.totals.to_do),
        (COMPLETED_LABEL, week.totals.completed),
    ];
    for (rect, (label, number)) in lay.cards.iter().zip(totals) {
        glass::panel(painter, *rect, look);
        let x = rect.left() + CARD_PAD;
        painter.text(
            Pos2::new(x, rect.top() + CARD_LABEL_TOP),
            Align2::LEFT_TOP,
            label,
            type_::SUBTITLE.font_id(),
            color::TEXT_2,
        );
        painter.text(
            Pos2::new(x, rect.top() + CARD_NUMBER_TOP),
            Align2::LEFT_TOP,
            number.to_string(),
            type_::DISPLAY.font_id(),
            color::TEXT_ACCENT,
        );
    }
}

/// Gridlines and their values, the bars, the value above today's bar, the
/// tooltip of the shown bar, the weekday labels and, with no pomodoros, the note.
fn draw_chart(painter: &Painter, lay: &StatsLayout, week: &Week, shown: Option<usize>) {
    let plot = lay.plot;
    let top = week.ticks.last().copied().unwrap_or(1);
    for &value in &week.ticks {
        let y = gridline_y(plot, value, top);
        let line = Rect::from_min_size(Pos2::new(plot.left(), y), Vec2::new(plot.width(), 1.0));
        painter.rect_filled(line, 0.0, color::SURFACE);
        painter.text(
            Pos2::new(plot.left() - TICK_GAP, y + 0.5),
            Align2::RIGHT_CENTER,
            value.to_string(),
            type_::MICRO.font_id(),
            color::TEXT_3,
        );
    }

    let counts = week.counts();
    let bars = bar_rects(counts, plot, &week.ticks).map(snap_top);
    let has_data = week.pomodoros() > 0;
    if has_data {
        for (index, bar) in bars.iter().enumerate() {
            if bar.height() <= 0.0 {
                continue;
            }
            let corners = CornerRadius {
                nw: BAR_RADIUS,
                ne: BAR_RADIUS,
                sw: 0,
                se: 0,
            };
            painter.rect_filled(*bar, corners, bar_colour(index, shown));
        }
        let today_bar = bars[DAYS - 1];
        painter.text(
            Pos2::new(today_bar.center().x, today_bar.top() - VALUE_GAP),
            Align2::CENTER_BOTTOM,
            counts[DAYS - 1].to_string(),
            type_::CAPTION.font_id(),
            color::INK,
        );
    }

    for (index, (day, _)) in week.days.iter().enumerate() {
        let x = slot_rect(plot, index).center().x;
        let label_color = if index == DAYS - 1 {
            color::INK
        } else {
            color::TEXT_3
        };
        painter.text(
            Pos2::new(x, plot.bottom() + X_LABEL_TOP),
            Align2::CENTER_TOP,
            day_label(index, *day),
            type_::MICRO.font_id(),
            label_color,
        );
    }

    if !has_data {
        painter.text(
            Pos2::new(plot.center().x, plot.center().y + NOTE_OFFSET_Y),
            Align2::CENTER_CENTER,
            EMPTY_NOTE,
            type_::BODY.font_id(),
            color::TEXT_3,
        );
    } else if let Some(index) = shown {
        draw_tooltip(painter, bars[index], week.days[index], counts[index]);
    }
}

/// The hover tooltip of a bar (screen 11): a Paper box with the raised shadow.
/// The date is Micro Text 3, the count Caption Ink.
fn draw_tooltip(painter: &Painter, bar: Rect, day: (NaiveDate, u32), count: u32) {
    let [date, pomodoros] = tooltip_lines(day.0, count);
    let date_style: &TextStyleSpec = &type_::MICRO;
    let count_style: &TextStyleSpec = &type_::CAPTION;
    let date_galley = painter.layout_no_wrap(date, date_style.font_id(), color::TEXT_3);
    let count_galley = painter.layout_no_wrap(pomodoros, count_style.font_id(), color::INK);
    let text = Vec2::new(
        date_galley.size().x.max(count_galley.size().x),
        date_galley.size().y + TIP_LINE_GAP + count_galley.size().y,
    );
    let rect = tooltip_rect(bar, text);
    painter.add(shadow::RAISED.as_shape(rect, radius::S));
    painter.rect_filled(rect, radius::S, color::PAPER);
    let centre_x = rect.center().x;
    let top = rect.top() + TIP_PAD_Y;
    painter.galley(
        Pos2::new(centre_x - date_galley.size().x / 2.0, top),
        date_galley,
        color::TEXT_3,
    );
    painter.galley(
        Pos2::new(
            centre_x - count_galley.size().x / 2.0,
            top + type_::MICRO.line_height + TIP_LINE_GAP,
        ),
        count_galley,
        color::INK,
    );
}

#[cfg(test)]
mod tests {
    use chrono::{Local, TimeZone};
    use eframe::egui::pos2;

    use super::*;

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, n).unwrap()
    }

    /// Noon on `day`, in local time (the tests run in the local zone).
    fn noon(day: NaiveDate) -> chrono::DateTime<Local> {
        Local
            .from_local_datetime(&day.and_hms_opt(12, 0, 0).unwrap())
            .earliest()
            .unwrap()
    }

    /// `counts[i]` blocks ended on `today - (6 - i)` days, 25 minutes each.
    fn records(counts: [u32; DAYS], today: NaiveDate) -> Vec<BlockRecord> {
        let mut out = Vec::new();
        for (index, count) in counts.iter().enumerate() {
            let day = today - Days::new(6 - index as u64);
            for _ in 0..*count {
                out.push(BlockRecord {
                    ended_at: noon(day),
                    minutes: 25,
                    task_id: None,
                });
            }
        }
        out
    }

    /// The screen 11 numbers: Tue 6, Wed 8, Thu 5, Fri 9, Sat 3, Sun 0, Today 10.
    const SAMPLE: [u32; DAYS] = [6, 8, 5, 9, 3, 0, 10];

    fn plot() -> Rect {
        Rect::from_min_max(pos2(64.0, 300.0), pos2(443.0, 522.0))
    }

    fn body() -> Rect {
        Rect::from_min_size(pos2(0.0, 56.0), Vec2::new(483.0, 584.0))
    }

    #[test]
    fn totals_count_open_today_and_completed_in_the_week() {
        let today = day(30);
        let mut list = TaskList::default();
        let open = list.add("open", today).unwrap();
        let done = list.add("done", today).unwrap();
        let old = list.add("old", day(20)).unwrap();
        list.complete(done, noon(day(26))).unwrap();
        list.complete(old, noon(day(20))).unwrap();
        let totals = week(&[], &list, today).totals;
        assert_eq!(
            totals,
            Totals {
                to_do: 1,
                completed: 1
            }
        );
        assert!(list.get(open).is_some());
    }

    #[test]
    fn week_sums_the_seven_days_ending_today() {
        let today = day(30);
        let w = week(&records(SAMPLE, today), &TaskList::default(), today);
        assert_eq!(w.counts(), SAMPLE);
        assert_eq!(w.days[0].0, day(24));
        assert_eq!(w.days[6].0, today);
        assert_eq!(w.pomodoros(), 41);
        assert_eq!(w.summary, "41 pomodoros · 17h 5m of focus");
    }

    #[test]
    fn week_ignores_blocks_older_than_seven_days() {
        let today = day(30);
        let mut records = records([0; DAYS], today);
        records.push(BlockRecord {
            ended_at: noon(day(23)),
            minutes: 25,
            task_id: None,
        });
        let w = week(&records, &TaskList::default(), today);
        assert_eq!(w.pomodoros(), 0);
        assert_eq!(w.summary, "No pomodoros yet");
    }

    #[test]
    fn summary_strings_for_zero_one_and_many() {
        let today = day(30);
        let text = |counts| week(&records(counts, today), &TaskList::default(), today).summary;
        assert_eq!(text([0; DAYS]), "No pomodoros yet");
        assert_eq!(text([0, 0, 0, 0, 0, 0, 1]), "1 pomodoro · 25m of focus");
        assert_eq!(text(SAMPLE), "41 pomodoros · 17h 5m of focus");
    }

    #[test]
    fn axis_reaches_at_least_twelve_and_grows_with_the_data() {
        assert_eq!(axis(&[0; DAYS]), vec![0, 4, 8, 12]);
        assert_eq!(axis(&SAMPLE), vec![0, 4, 8, 12]);
        assert_eq!(axis(&[41, 0, 0, 0, 0, 0, 0]), vec![0, 20, 40, 60]);
    }

    #[test]
    fn bars_are_proportional_and_stay_below_the_top_gridline() {
        let ticks = axis(&SAMPLE);
        let bars = bar_rects(SAMPLE, plot(), &ticks);
        let scale = plot().height() / 12.0;
        for (index, count) in SAMPLE.iter().enumerate() {
            let bar = bars[index];
            assert!(
                (bar.height() - *count as f32 * scale).abs() < 0.01,
                "bar {index}"
            );
            assert_eq!(bar.bottom(), plot().bottom());
            assert!(
                bar.top() >= plot().top(),
                "bar {index} above the top gridline"
            );
            assert_eq!(bar.width(), BAR_W);
        }
        assert_eq!(bars[5].height(), 0.0, "Sunday has no bar");
    }

    #[test]
    fn bars_are_centred_in_their_seven_slots() {
        let ticks = axis(&SAMPLE);
        let bars = bar_rects(SAMPLE, plot(), &ticks);
        for (index, bar) in bars.iter().enumerate() {
            let centre = slot_rect(plot(), index).center().x;
            assert!((bar.center().x - centre).abs() < 0.01);
        }
        assert!(
            (bars[0].center().x - 91.0).abs() < 1.0,
            "Tue sits near screen 11's 90.5"
        );
    }

    #[test]
    fn gridlines_run_from_zero_to_the_top_value() {
        let top = 12;
        assert_eq!(gridline_y(plot(), 12, top), 300.0);
        assert_eq!(gridline_y(plot(), 0, top), 522.0);
        assert_eq!(gridline_y(plot(), 8, top), 374.0);
    }

    #[test]
    fn hover_returns_the_day_under_the_pointer() {
        let plot = plot();
        for index in 0..DAYS {
            let centre = slot_rect(plot, index).center();
            assert_eq!(day_at(centre, plot), Some(index));
        }
        assert_eq!(day_at(pos2(63.0, 400.0), plot), None, "left of the plot");
        assert_eq!(day_at(pos2(200.0, 100.0), plot), None, "above the plot");
        assert_eq!(
            day_at(pos2(200.0, 530.0), plot),
            Some(2),
            "weekday labels count"
        );
        assert_eq!(day_at(pos2(442.9, 400.0), plot), Some(6), "right edge");
    }

    #[test]
    fn tooltip_lines_show_the_date_and_the_count() {
        assert_eq!(
            tooltip_lines(day(27), 9),
            ["Fri 27 Nov".to_owned(), "9 pomodoros".to_owned()]
        );
        assert_eq!(tooltip_lines(day(24), 1)[1], "1 pomodoro");
    }

    #[test]
    fn tooltip_sits_centred_above_its_bar() {
        let bar = bar_rects(SAMPLE, plot(), &axis(&SAMPLE))[3];
        let rect = tooltip_rect(bar, Vec2::new(70.0, 32.0));
        assert_eq!(rect.center().x, bar.center().x);
        assert_eq!(rect.bottom(), bar.top() - TIP_GAP);
    }

    #[test]
    fn bar_colours_follow_today_and_hover() {
        assert_eq!(bar_colour(0, None), color::DATA_NEUTRAL);
        assert_eq!(bar_colour(6, None), color::DATA_HIGHLIGHT);
        assert_eq!(bar_colour(3, Some(3)), color::TEXT_2);
        assert_eq!(bar_colour(6, Some(6)), color::TEXT_2);
    }

    #[test]
    fn empty_week_has_no_data_and_the_default_axis() {
        let w = week(&[], &TaskList::default(), day(30));
        assert_eq!(w.pomodoros(), 0);
        assert_eq!(w.summary, "No pomodoros yet");
        assert_eq!(w.ticks, vec![0, 4, 8, 12]);
    }

    #[test]
    fn layout_puts_two_cards_side_by_side_inside_the_margins() {
        let lay = layout(body());
        assert_eq!(lay.cards[0].left(), MARGIN_X);
        assert_eq!(lay.cards[1].right(), 483.0 - MARGIN_X);
        assert!((lay.cards[0].right() + CARD_GAP - lay.cards[1].left()).abs() < 0.01);
        assert_eq!(lay.cards[0].top(), 90.0);
        assert_eq!(lay.cards[0].height(), CARD_H);
        assert_eq!(lay.plot.top(), 300.0);
        assert_eq!(lay.plot.bottom(), 522.0);
        assert_eq!(lay.plot.left(), 64.0);
        assert_eq!(lay.plot.right(), 443.0);
    }

    #[test]
    fn stats_state_pins_the_bar_for_the_debug_flag() {
        let mut state = StatsUiState::default();
        assert_eq!(state.shown(), None);
        state.hovered = Some(1);
        assert_eq!(state.shown(), Some(1));
        state.pin_bar_for_debug(3);
        assert_eq!(state.shown(), Some(3));
    }
}
