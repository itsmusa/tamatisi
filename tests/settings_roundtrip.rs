//! Settings JSON round trips, defaults for older files, clamping and unknown
//! fields. Pure serde only: no file in `~/.config` is touched.

use tamatisi::settings::{Mode, Position, Settings};

#[test]
fn every_field_survives_a_json_round_trip() {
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

    let text = serde_json::to_string(&settings).expect("settings serialize");
    let loaded: Settings = serde_json::from_str(&text).expect("settings parse");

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

#[test]
fn an_old_file_without_the_newer_fields_loads_their_defaults() {
    let old = r#"{
        "focus_min": 30,
        "sound": false
    }"#;

    let loaded: Settings = serde_json::from_str(old).expect("partial settings parse");

    assert_eq!(loaded.focus_min, 30, "the fields that are there are kept");
    assert!(!loaded.sound);
    assert_eq!(loaded.break_min, Settings::default().break_min);
    assert_eq!(loaded.idle_reset_min, Settings::default().idle_reset_min);
    assert_eq!(loaded.volume, Settings::default().volume);
    assert!(!loaded.autostart);
    assert!(!loaded.hide_in_fullscreen);
    assert_eq!(loaded.pos, None);
    assert_eq!(loaded.mode, Mode::Window);
    assert_eq!(loaded.window_pos, None);
    assert_eq!(loaded.daily_goal, 4);
    assert!(!loaded.reduce_motion);
}

#[test]
fn sanitize_clamps_each_range_at_both_ends() {
    let cases = [
        ("focus_min", 0, 1, 999, 120),
        ("break_min", 0, 1, 999, 60),
        ("idle_reset_min", 0, 1, 999, 120),
        ("daily_goal", 0, 1, 999, 12),
    ];

    for (field, low, low_expected, high, high_expected) in cases {
        let mut low_settings = Settings::default();
        set_minutes(&mut low_settings, field, low);
        low_settings.sanitize();
        assert_eq!(
            minutes(&low_settings, field),
            low_expected,
            "{field} low end"
        );

        let mut high_settings = Settings::default();
        set_minutes(&mut high_settings, field, high);
        high_settings.sanitize();
        assert_eq!(
            minutes(&high_settings, field),
            high_expected,
            "{field} high end"
        );
    }
}

#[test]
fn sanitize_keeps_values_inside_the_ranges_and_clamps_volume() {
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

    settings.volume = 2.0;
    settings.sanitize();
    assert!((settings.volume - 1.0).abs() < f32::EPSILON);

    settings.volume = -1.0;
    settings.sanitize();
    assert!(settings.volume.abs() < f32::EPSILON);
}

#[test]
fn unknown_fields_are_tolerated() {
    let text = r#"{
        "focus_min": 30,
        "future_field": { "nested": [1, 2, 3] },
        "another_one": "later"
    }"#;

    let loaded: Settings = serde_json::from_str(text).expect("unknown fields are ignored");

    assert_eq!(loaded.focus_min, 30);
    assert_eq!(loaded.break_min, Settings::default().break_min);
    assert_eq!(loaded.mode, Mode::Window);
}

fn set_minutes(settings: &mut Settings, field: &str, value: u32) {
    match field {
        "focus_min" => settings.focus_min = value,
        "break_min" => settings.break_min = value,
        "idle_reset_min" => settings.idle_reset_min = value,
        "daily_goal" => settings.daily_goal = value,
        other => panic!("unknown field {other}"),
    }
}

fn minutes(settings: &Settings, field: &str) -> u32 {
    match field {
        "focus_min" => settings.focus_min,
        "break_min" => settings.break_min,
        "idle_reset_min" => settings.idle_reset_min,
        "daily_goal" => settings.daily_goal,
        other => panic!("unknown field {other}"),
    }
}
