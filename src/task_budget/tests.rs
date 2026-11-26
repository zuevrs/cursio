//! The rules of the budget of a Task and its file, with no window (b1721).

use super::*;
use std::time::Duration;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-task-budget-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_stepper_goes_up_and_down_the_steps_and_off_is_under_the_least() {
    assert_eq!(higher(None), Some(2), "off goes to the least step");
    assert_eq!(higher(Some(10)), Some(20));
    assert_eq!(higher(Some(500)), Some(500), "the last step stays");
    assert_eq!(lower(Some(10)), Some(5));
    assert_eq!(lower(Some(2)), None, "under the least step the budget is off");
    assert_eq!(lower(None), None, "what is off stays off");
    assert_eq!(higher(Some(7)), Some(10), "a number that was written by hand goes to the step over it");
    assert_eq!(lower(Some(7)), Some(5), "and to the step under it");
}

#[test]
fn a_task_is_over_when_it_has_cost_all_it_may_and_what_the_person_added_counts() {
    assert!(!spent_up(Some(10), 0, 9_999_999_999), "a nanodollar under the budget is under it");
    assert!(spent_up(Some(10), 0, 10_000_000_000), "the budget itself is spent up");
    assert!(!spent_up(Some(10), 10, 19_999_999_999), "ten added: the room is twenty");
    assert!(spent_up(Some(10), 10, 20_000_000_000));
    assert!(!spent_up(None, 0, u64::MAX), "no budget is no limit");
}

#[test]
fn a_task_that_has_cost_nothing_is_never_stopped_for_its_budget() {
    assert!(!spent_up(Some(2), 0, 0), "an agent that says nothing of its cost is not stopped");
    assert!(!spent_up(Some(u32::MAX), u32::MAX, 0));
    assert_eq!(allowed(u32::MAX, u32::MAX), 8_589_934_590_000_000_000, "two numbers that fill their size make a sum and no overflow");
}

#[test]
fn add_gives_whole_budgets_until_the_task_has_room_again_and_never_less_than_one() {
    assert_eq!(to_add(10, 0, 10_000_000_000), 10, "just spent up: one more budget");
    assert_eq!(to_add(10, 0, 25_000_000_000), 20, "twenty-five spent: two more make thirty, which is room");
    assert_eq!(to_add(10, 0, 30_000_000_000), 30, "thirty spent: thirty more make forty, the room that is over what was spent");
    assert_eq!(to_add(10, 10, 20_000_000_000), 10, "ten were added before: twenty is spent up, ten more");
    for (budget, added, spent) in [(10, 0, 10_000_000_000u64), (10, 0, 25_000_000_000), (5, 15, 99_000_000_000), (2, 0, 2_000_000_001)] {
        let by = to_add(budget, added, spent);
        assert!(!spent_up(Some(budget), added + by, spent), "{budget} {added} {spent}: after adding {by} the Task has room");
        assert_eq!(by % budget, 0, "whole budgets only");
    }
    assert_eq!(to_add(0, 0, 5_000_000_000), 5, "a budget of nothing is read as one dollar: no division by nothing");
    assert_eq!(to_add(u32::MAX, u32::MAX, u64::MAX), u32::MAX, "what does not fit stops at the most");
}

#[test]
fn money_is_said_in_dollars_the_way_the_page_of_the_plan_says_it() {
    assert_eq!(dollars_said(10), "$10");
    assert_eq!(dollars_said(2), "$2");
    assert_eq!(dollars_said(100), "$100");
    assert_eq!(dollars_said(1_200), "$1,200");
    assert_eq!(spent_said(10_370_000_000), "$10.37");
    assert_eq!(spent_said(0), "$0.00");
    assert_eq!(spent_said(1_234_000_000_000), "$1,234");
}

#[test]
fn only_dollars_that_are_a_number_are_counted_as_what_a_thread_cost() {
    assert_eq!(nanos_of(1.5, "USD"), 1_500_000_000);
    assert_eq!(nanos_of(1.5, "usd"), 1_500_000_000, "the code is read in any case");
    assert_eq!(nanos_of(1.5, ""), 1_500_000_000, "an agent that names no money says dollars, as the record reads it");
    assert_eq!(nanos_of(1.5, "EUR"), 0, "another money is not summed with dollars");
    assert_eq!(nanos_of(f64::NAN, "USD"), 0);
    assert_eq!(nanos_of(f64::INFINITY, "USD"), 0);
    assert_eq!(nanos_of(-3.0, "USD"), 0);
    assert_eq!(nanos_of(0.0, "USD"), 0);
}

#[test]
fn what_the_person_adds_is_kept_for_the_folder_of_the_task_and_adds_up() {
    let dir = folder("adds");
    let (a, b) = (Path::new("/work/task-a"), Path::new("/work/task-b"));
    let now = SystemTime::now();
    assert_eq!(added_in(&dir, a), 0, "nothing was added yet");
    assert_eq!(add_in(&dir, a, 10, now), 10);
    assert_eq!(add_in(&dir, a, 5, now), 15, "a second press adds to the first");
    assert_eq!(added_in(&dir, a), 15, "read again from the file");
    assert_eq!(added_in(&dir, b), 0, "the other Task has its own budget");
    assert!(dir.join(FILE_NAME).is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_is_nothing_added_and_the_next_press_writes_a_good_one() {
    let dir = folder("cut");
    std::fs::write(dir.join(FILE_NAME), b"{\"tasks\": [ {\"folder\": \"/a\", \"added\": ").unwrap();
    assert_eq!(added_in(&dir, Path::new("/a")), 0, "a file that a crash cut says nothing");
    assert_eq!(add_in(&dir, Path::new("/a"), 10, SystemTime::now()), 10);
    assert_eq!(added_in(&dir, Path::new("/a")), 10);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_row_that_is_not_a_row_of_this_build_is_left_out_and_the_others_are_kept() {
    let dir = folder("rows");
    let text = r#"{"tasks": [{"folder": "/a", "added": 5, "at": 1}, 7, {"folder": "/b"}, {"folder": "/c", "added": 20, "at": 2}]}"#;
    std::fs::write(dir.join(FILE_NAME), text).unwrap();
    assert_eq!(added_in(&dir, Path::new("/a")), 5);
    assert_eq!(added_in(&dir, Path::new("/c")), 20);
    assert_eq!(added_in(&dir, Path::new("/b")), 0, "a row with no amount is no row");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_tasks_added_to_longest_ago_go_when_the_file_holds_too_many() {
    let dir = folder("many");
    let start = SystemTime::now();
    for n in 0..MOST_TASKS + 3 {
        add_in(&dir, Path::new(&format!("/work/task-{n}")), 1, start + Duration::from_secs(n as u64));
    }
    assert_eq!(load_in(&dir).tasks.len(), MOST_TASKS);
    assert_eq!(added_in(&dir, Path::new("/work/task-0")), 0, "the first one was added to longest ago");
    assert_eq!(added_in(&dir, Path::new(&format!("/work/task-{}", MOST_TASKS + 2))), 1, "the last one stays");
    let _ = std::fs::remove_dir_all(&dir);
}
