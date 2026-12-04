//! Debug-only gallery: every widget in every state on one scrolling screen, for
//! visual review against the FigCraft Pill page and Screens 17 and 19.
//!
//! Run it with `cargo run -- --widget-gallery`.
//!
//! Some states only appear with input. Hover and press show on the controls
//! under the pointer. Focus shows after Tab (Space or Enter then activates).
//! Rows and fields that take a `state` or `focused` argument are drawn in that
//! state directly.

use eframe::egui::{self, Rect, ScrollArea, Ui, Vec2};

use crate::brush::ShapeCache;
use crate::icons::Icon;
use crate::theme::{color, type_};

use super::chip::chip;
use super::popover::popover;
use super::ring::ring;
use super::round_button::{round_button, Kind as RoundKind};
use super::slider::slider;
use super::stepper::stepper;
use super::tabs::tabs;
use super::task_row::{task_row, RowState, TaskView};
use super::text_button::{text_button, Kind as TextKind};
use super::text_input::text_input;
use super::toggle::toggle;
use super::tooltip::tooltip;

/// The gallery's window options, including the app's forced-X11 event loop.
fn options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([520.0, 900.0]),
        event_loop_builder: Some(Box::new(crate::force_x11_event_loop)),
        ..Default::default()
    }
}

/// Starts the gallery window. Called from `main` when `--widget-gallery` is passed.
pub fn run() -> eframe::Result {
    eframe::run_native(
        "Tamatisi widget gallery",
        options(),
        Box::new(|cc| {
            crate::fonts::install(&cc.egui_ctx);
            Ok(Box::new(Gallery::default()))
        }),
    )
}

struct Gallery {
    cache: ShapeCache,
    tab: usize,
    toggle_on: bool,
    stepper_value: u32,
    slider_value: f32,
    input: String,
    rows: Vec<(TaskView, RowState)>,
}

impl Default for Gallery {
    fn default() -> Self {
        let row = |title: &str, meta: &str, state| {
            (
                TaskView {
                    title: title.into(),
                    meta: meta.into(),
                    current: false,
                },
                state,
            )
        };
        Self {
            cache: ShapeCache::new(),
            tab: 0,
            toggle_on: true,
            stepper_value: 4,
            slider_value: 0.4,
            input: String::new(),
            rows: vec![
                row("Write the report", "Today · 2 pomodoros", RowState::Normal),
                row("Review notes", "Today · 1 pomodoro", RowState::Hover),
                row("Plan the week", "No pomodoros yet", RowState::Editing),
                row("Email Sam", "Today · 1 pomodoro", RowState::Done),
            ],
        }
    }
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        ScrollArea::vertical().show(ui, |ui| self.show(ui));
    }
}

impl Gallery {
    fn show(&mut self, ui: &mut Ui) {
        section(
            ui,
            "Round buttons · Filled, Outline, Ghost, Armed at 64, 44, 32",
        );
        for kind in [
            RoundKind::Filled,
            RoundKind::Outline,
            RoundKind::Ghost,
            RoundKind::Armed,
        ] {
            ui.horizontal(|ui| {
                for size in [64.0, 44.0, 32.0] {
                    round_button(ui, kind, "Start", Icon::Play, size, &mut self.cache);
                }
            });
        }

        section(ui, "Text buttons · Filled, Outline");
        ui.horizontal(|ui| {
            text_button(ui, "Start break", TextKind::Filled, &mut self.cache);
            text_button(ui, "Reset", TextKind::Outline, &mut self.cache);
        });

        section(ui, "Chip");
        ui.horizontal(|ui| {
            chip(ui, "Focus · 1 of 4");
        });

        section(ui, "Tabs · pick one");
        if let Some(index) = tabs(ui, ["To-do", "Completed"], self.tab, &type_::SUBTITLE) {
            self.tab = index;
        }

        section(ui, "Toggle · on and off");
        ui.horizontal(|ui| {
            if toggle(ui, self.toggle_on, "Toggle", &mut self.cache).clicked() {
                self.toggle_on = !self.toggle_on;
            }
            toggle(ui, !self.toggle_on, "Toggle", &mut self.cache);
        });

        section(ui, "Stepper · 1 to 8 blocks; Shift steps by 5");
        if let Some(value) = stepper(
            ui,
            self.stepper_value,
            (1, 8),
            "blocks",
            "Block count",
            &mut self.cache,
        ) {
            self.stepper_value = value;
        }

        section(ui, "Slider · 0 to 1");
        slider(ui, &mut self.slider_value, "Slider", &mut self.cache);

        section(ui, "Ring · 0, half, full");
        ui.horizontal(|ui| {
            for progress in [0.0, 0.5, 1.0] {
                let rect = Rect::from_min_size(ui.next_widget_position(), Vec2::splat(48.0));
                ring(
                    ui,
                    rect,
                    progress,
                    color::ACCENT,
                    Icon::TomatoFilled,
                    &mut self.cache,
                );
                ui.add_space(12.0);
            }
        });

        section(ui, "Text input · idle, then focused (Enter hint)");
        text_input(
            ui,
            &mut self.input,
            "Task name",
            "Enter",
            false,
            &mut self.cache,
        );
        ui.add_space(6.0);
        text_input(
            ui,
            &mut self.input,
            "Task name",
            "Enter",
            true,
            &mut self.cache,
        );

        section(ui, "Task rows · Normal, Hover, Editing, Done");
        for (task, state) in &mut self.rows {
            task_row(ui, task, *state, &mut self.cache);
        }

        section(ui, "Tooltip and popover");
        let anchor = ui.next_widget_position() + Vec2::new(60.0, 0.0);
        tooltip(ui.painter(), anchor, &["Focus · 1 of 4", "25 min"]);
        ui.add_space(72.0);
        popover(ui, ui.next_widget_position(), |ui| {
            ui.label("Expand");
            ui.label("Settings…");
            ui.label("Quit");
        });
        ui.add_space(72.0);
    }
}

/// A small heading above each group, in Caption `TEXT_2`.
fn section(ui: &mut Ui, title: &str) {
    ui.add_space(12.0);
    ui.label(
        egui::RichText::new(title)
            .font(type_::CAPTION.font_id())
            .color(color::TEXT_2),
    );
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_gallery_forces_the_x11_event_loop() {
        assert!(
            super::options().event_loop_builder.is_some(),
            "the debug gallery must use the app's forced-X11 hook"
        );
    }
}
