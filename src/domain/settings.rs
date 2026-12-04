//! Settings types and their validation. Pure: no file access. The JSON file is
//! read and written by `store::settings`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Window,
    Pill,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub focus_min: u32,
    pub break_min: u32,
    pub idle_reset_min: u32,
    pub sound: bool,
    pub volume: f32,
    pub autostart: bool,
    pub hide_in_fullscreen: bool,
    /// Pill position. Window-mode position goes in `window_pos`.
    pub pos: Option<Position>,
    pub mode: Mode,
    pub window_pos: Option<Position>,
    pub daily_goal: u32,
    pub reduce_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            focus_min: 25,
            break_min: 5,
            idle_reset_min: 15,
            sound: true,
            volume: 0.6,
            autostart: false,
            hide_in_fullscreen: false,
            pos: None,
            mode: Mode::Window,
            window_pos: None,
            daily_goal: 4,
            reduce_motion: false,
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        self.focus_min = self.focus_min.clamp(1, 120);
        self.break_min = self.break_min.clamp(1, 60);
        self.idle_reset_min = self.idle_reset_min.clamp(1, 120);
        self.daily_goal = self.daily_goal.clamp(1, 12);
        self.volume = self.volume.clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_clamps_each_range_at_both_ends() {
        let cases = [(0, 1), (u32::MAX, 120)];
        for (input, expected) in cases {
            let mut settings = Settings {
                focus_min: input,
                ..Settings::default()
            };
            settings.sanitize();
            assert_eq!(settings.focus_min, expected);

            let mut settings = Settings {
                idle_reset_min: input,
                ..Settings::default()
            };
            settings.sanitize();
            assert_eq!(settings.idle_reset_min, expected);
        }

        for (input, expected) in [(0, 1), (u32::MAX, 60)] {
            let mut settings = Settings {
                break_min: input,
                ..Settings::default()
            };
            settings.sanitize();
            assert_eq!(settings.break_min, expected);
        }

        for (input, expected) in [(0, 1), (u32::MAX, 12)] {
            let mut settings = Settings {
                daily_goal: input,
                ..Settings::default()
            };
            settings.sanitize();
            assert_eq!(settings.daily_goal, expected);
        }
    }

    #[test]
    fn sanitize_keeps_values_inside_the_ranges() {
        let mut settings = Settings {
            focus_min: 25,
            break_min: 5,
            idle_reset_min: 15,
            daily_goal: 4,
            volume: 0.6,
            ..Settings::default()
        };
        settings.sanitize();
        assert_eq!(settings.focus_min, 25);
        assert_eq!(settings.break_min, 5);
        assert_eq!(settings.idle_reset_min, 15);
        assert_eq!(settings.daily_goal, 4);
        assert!((settings.volume - 0.6).abs() < f32::EPSILON);
    }

    #[test]
    fn sanitize_clamps_volume() {
        let mut settings = Settings {
            volume: 2.0,
            ..Settings::default()
        };
        settings.sanitize();
        assert!((settings.volume - 1.0).abs() < f32::EPSILON);

        settings.volume = -1.0;
        settings.sanitize();
        assert!(settings.volume.abs() < f32::EPSILON);
    }

    #[test]
    fn mode_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&Mode::Window).unwrap(), "\"window\"");
        assert_eq!(serde_json::to_string(&Mode::Pill).unwrap(), "\"pill\"");
        assert_eq!(Mode::default(), Mode::Window);
    }

    #[test]
    fn settings_round_trip_with_all_fields() {
        let settings = Settings {
            focus_min: 30,
            break_min: 10,
            idle_reset_min: 20,
            sound: false,
            volume: 0.4,
            autostart: true,
            hide_in_fullscreen: true,
            pos: Some(Position { x: -10, y: 40 }),
            mode: Mode::Pill,
            window_pos: Some(Position { x: 120, y: 80 }),
            daily_goal: 8,
            reduce_motion: true,
        };

        let text = serde_json::to_string(&settings).unwrap();
        let mut loaded: Settings = serde_json::from_str(&text).unwrap();
        loaded.sanitize();

        assert_eq!(loaded.focus_min, 30);
        assert_eq!(loaded.break_min, 10);
        assert_eq!(loaded.idle_reset_min, 20);
        assert!(!loaded.sound);
        assert!((loaded.volume - 0.4).abs() < f32::EPSILON);
        assert!(loaded.autostart);
        assert!(loaded.hide_in_fullscreen);
        assert_eq!(loaded.pos, Some(Position { x: -10, y: 40 }));
        assert_eq!(loaded.mode, Mode::Pill);
        assert_eq!(loaded.window_pos, Some(Position { x: 120, y: 80 }));
        assert_eq!(loaded.daily_goal, 8);
        assert!(loaded.reduce_motion);
    }
}
