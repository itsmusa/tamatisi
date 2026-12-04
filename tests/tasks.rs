//! Pure task-list operations with fixed dates: add, complete/uncomplete,
//! rename, delete, reorder and roll-over. No file is read or written.

use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDate, TimeZone};

use tamatisi::tasks::{TaskError, TaskList};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, 15).expect("valid date")
}

fn earlier(days: u64) -> NaiveDate {
    today()
        .checked_sub_days(chrono::Days::new(days))
        .expect("valid earlier date")
}

/// A fixed completion time, converted to `Local` without reading the clock.
/// 11:00 Berlin keeps the same date in every zone the project tests on.
fn at(day: NaiveDate, hour: u32) -> DateTime<Local> {
    const CET: i32 = 3600;
    FixedOffset::east_opt(CET)
        .expect("valid offset")
        .with_ymd_and_hms(day.year(), day.month(), day.day(), hour, 0, 0)
        .single()
        .expect("unambiguous local time")
        .with_timezone(&Local)
}

fn list_with(titles: &[&str]) -> TaskList {
    let mut list = TaskList::default();
    for title in titles {
        list.add(title, today()).expect("valid title");
    }
    list
}

fn open_titles(list: &TaskList) -> Vec<String> {
    list.open_today(today())
        .iter()
        .map(|task| task.title.clone())
        .collect()
}

#[test]
fn add_trims_and_appends_to_todays_open_list() {
    let mut list = TaskList::default();
    let first = list.add("  Write report  ", today()).expect("valid title");
    let second = list.add("Review", today()).expect("valid title");

    assert_eq!((first, second), (1, 2));
    assert_eq!(list.next_id, 3);
    assert_eq!(list.get(first).expect("task exists").title, "Write report");
    assert_eq!(list.get(first).expect("task exists").order, 0);
    assert_eq!(list.get(second).expect("task exists").order, 1);
    assert_eq!(open_titles(&list), ["Write report", "Review"]);
}

#[test]
fn add_rejects_empty_long_and_whitespace_titles() {
    let mut list = TaskList::default();

    assert_eq!(list.add("", today()), Err(TaskError::Empty));
    assert_eq!(list.add("   \t ", today()), Err(TaskError::Empty));
    assert_eq!(list.add(&"a".repeat(121), today()), Err(TaskError::TooLong));
    // 120 characters is allowed even when they are multi-byte.
    assert!(list.add(&"é".repeat(120), today()).is_ok());
    assert_eq!(list.open_count(today()), 1);
}

#[test]
fn complete_removes_from_open_and_keeps_the_first_done_time() {
    let mut list = list_with(&["a", "b", "c"]);

    list.complete(1, at(today(), 9)).expect("task exists");
    assert_eq!(open_titles(&list), ["b", "c"]);
    assert_eq!(list.get(2).expect("task exists").order, 0);
    assert_eq!(
        list.get(1).expect("task exists").done_at,
        Some(at(today(), 9))
    );

    list.complete(1, at(today(), 11)).expect("task exists");
    assert_eq!(
        list.get(1).expect("task exists").done_at,
        Some(at(today(), 9)),
        "completing twice keeps the first time"
    );
    assert_eq!(list.complete(99, at(today(), 9)), Err(TaskError::NotFound));
}

#[test]
fn uncomplete_puts_the_task_last_among_the_open_tasks() {
    let mut list = list_with(&["a", "b"]);
    list.complete(1, at(today(), 9)).expect("task exists");

    list.uncomplete(1).expect("task exists");

    assert!(list.get(1).expect("task exists").done_at.is_none());
    assert_eq!(open_titles(&list), ["b", "a"]);
    assert_eq!(list.uncomplete(99), Err(TaskError::NotFound));
}

#[test]
fn rename_edits_and_trims_the_title() {
    let mut list = list_with(&["Draft"]);

    list.rename(1, "  Final  ").expect("task exists");
    assert_eq!(list.get(1).expect("task exists").title, "Final");

    assert_eq!(list.rename(1, " "), Err(TaskError::Empty));
    assert_eq!(list.rename(1, &"c".repeat(121)), Err(TaskError::TooLong));
    assert_eq!(list.get(1).expect("task exists").title, "Final");
    assert_eq!(list.rename(99, "Other"), Err(TaskError::NotFound));
}

#[test]
fn delete_removes_a_task_and_renumbers_the_open_list() {
    let mut list = list_with(&["a", "b", "c"]);

    list.delete(2).expect("task exists");

    assert_eq!(open_titles(&list), ["a", "c"]);
    assert!(list.get(2).is_none());
    assert_eq!(list.get(3).expect("task exists").order, 1);
    assert_eq!(list.delete(2), Err(TaskError::NotFound));
}

#[test]
fn move_to_reorders_open_tasks_and_clamps_the_index() {
    let mut list = list_with(&["a", "b", "c", "d"]);

    list.move_to(1, 2).expect("open task");
    assert_eq!(open_titles(&list), ["b", "c", "a", "d"]);

    list.move_to(4, 0).expect("open task");
    assert_eq!(open_titles(&list), ["d", "b", "c", "a"]);

    list.move_to(4, 99).expect("open task");
    assert_eq!(open_titles(&list), ["b", "c", "a", "d"]);

    let orders: Vec<u32> = list.open_today(today()).iter().map(|t| t.order).collect();
    assert_eq!(orders, [0, 1, 2, 3]);
}

#[test]
fn add_at_the_id_limit_returns_an_error_and_changes_nothing() {
    let mut list = list_with(&["a"]);
    list.next_id = u64::MAX;
    let before = list.clone();

    assert_eq!(
        list.add("b", today()),
        Err(TaskError::IdsExhausted),
        "an exhausted id counter is an error, not a panic or a wrap"
    );
    assert_eq!(list, before, "a refused add leaves the list untouched");
}

#[test]
fn roll_over_carries_unfinished_tasks_after_todays_own() {
    let mut list = TaskList::default();
    list.add("day before 1", earlier(2)).expect("valid title");
    list.add("yesterday 1", earlier(1)).expect("valid title");
    list.add("yesterday 2", earlier(1)).expect("valid title");
    list.add("today 1", today()).expect("valid title");

    assert_eq!(list.roll_over(today()), 3);

    assert_eq!(
        open_titles(&list),
        ["today 1", "day before 1", "yesterday 1", "yesterday 2"]
    );
    assert!(
        list.tasks
            .iter()
            .filter(|task| task.done_at.is_none())
            .all(|task| task.day == today()),
        "every open task belongs to today after the roll-over"
    );
    assert_eq!(
        list.roll_over(today()),
        0,
        "a second roll-over moves nothing"
    );
}

#[test]
fn roll_over_leaves_completed_tasks_on_their_day() {
    let mut list = TaskList::default();
    let id = list.add("old, done", earlier(1)).expect("valid title");
    list.complete(id, at(earlier(1), 8)).expect("task exists");

    assert_eq!(list.roll_over(today()), 0);
    assert_eq!(list.get(id).expect("task exists").day, earlier(1));
    assert_eq!(
        list.get(id).expect("task exists").done_at,
        Some(at(earlier(1), 8))
    );
}
