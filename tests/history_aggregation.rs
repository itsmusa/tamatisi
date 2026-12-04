//! Pure history aggregation with fixed dates. Nothing here reads the clock or
//! the history file.

use chrono::{DateTime, FixedOffset, Local, NaiveDate, TimeZone};

use tamatisi::history::{by_day, finished_on, focus_minutes, nice_ticks, BlockRecord};

/// A fixed wall-clock time, converted to `Local` without reading the clock. The
/// fixtures use 11:00 Berlin time, which keeps the same calendar date in every
/// zone the project tests on.
fn local(day: u32, hour: u32) -> DateTime<Local> {
    const CET: i32 = 3600;
    FixedOffset::east_opt(CET)
        .expect("valid offset")
        .with_ymd_and_hms(2026, 6, day, hour, 0, 0)
        .single()
        .expect("unambiguous local time")
        .with_timezone(&Local)
}

fn record(day: u32, hour: u32, minutes: u32) -> BlockRecord {
    BlockRecord {
        ended_at: local(day, hour),
        minutes,
        task_id: None,
    }
}

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, day).expect("valid date")
}

/// A week with a gap, several blocks on some days, and one day outside it.
fn week() -> Vec<BlockRecord> {
    vec![
        record(9, 11, 25),
        record(13, 11, 25),
        record(14, 11, 25),
        record(14, 12, 50),
        record(15, 11, 25),
        record(15, 12, 25),
        record(15, 13, 25),
        record(16, 11, 25),
    ]
}

#[test]
fn finished_on_counts_the_blocks_of_one_local_day() {
    let records = week();

    assert_eq!(finished_on(&records, day(15)), 3);
    assert_eq!(finished_on(&records, day(14)), 2);
    assert_eq!(finished_on(&records, day(16)), 1);
    assert_eq!(finished_on(&records, day(8)), 0);
    assert_eq!(finished_on(&[], day(15)), 0);
}

#[test]
fn by_day_returns_seven_days_ending_on_today_oldest_first() {
    let counts = by_day(&week(), day(15));

    assert_eq!(
        counts,
        [
            (day(9), 1),
            (day(10), 0),
            (day(11), 0),
            (day(12), 0),
            (day(13), 1),
            (day(14), 2),
            (day(15), 3),
        ]
    );

    let empty = by_day(&[], day(15));
    assert_eq!(empty.len(), 7);
    assert_eq!(empty[0].0, day(9));
    assert_eq!(empty[6].0, day(15));
    assert!(empty.iter().all(|&(_, count)| count == 0));
}

#[test]
fn focus_minutes_sums_an_inclusive_date_range() {
    let records = week();

    assert_eq!(focus_minutes(&records, day(13), day(15)), 175);
    assert_eq!(focus_minutes(&records, day(14), day(15)), 150);
    assert_eq!(focus_minutes(&records, day(15), day(15)), 75);
    assert_eq!(focus_minutes(&records, day(10), day(12)), 0);
    assert_eq!(focus_minutes(&[], day(13), day(15)), 0);
}

#[test]
fn nice_ticks_are_round_values_with_headroom() {
    assert_eq!(nice_ticks(0), vec![0, 1]);
    assert_eq!(nice_ticks(1), vec![0, 1, 2]);
    assert_eq!(nice_ticks(2), vec![0, 1, 2, 3]);
    assert_eq!(nice_ticks(9), vec![0, 4, 8, 12]);
    assert_eq!(nice_ticks(10), vec![0, 4, 8, 12]);
    assert_eq!(nice_ticks(41), vec![0, 20, 40, 60]);

    for max in 0..=200 {
        let ticks = nice_ticks(max);
        assert_eq!(ticks[0], 0, "max {max}");
        assert!(
            *ticks.last().expect("a last tick") > max,
            "max {max}: {ticks:?}"
        );
        let step = ticks[1];
        assert!(
            ticks.windows(2).all(|pair| pair[1] - pair[0] == step),
            "max {max}: {ticks:?}"
        );
    }
}
