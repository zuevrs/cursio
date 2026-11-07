//! The next run on the line of a row at rest (`build171_automation_form_calm`, f3): how long to it (`in 13h`) stands beside how the last run went, so a row says when
//! it comes next without being opened. What has no next time (off, an event) leaves its place empty, and in a narrow window, where the words of the time and the next
//! run do not both fit beside a name, the next run is what the line keeps.

use super::welcome_settings::narrow;
use super::*;

/// One that runs (every day at 03:00 on UTC), one that is off, and one that is an event: the three kinds of line.
fn three() -> Config {
    Config::parse(concat!(
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ntz = \"UTC\"\ncommand = \"make\"\nproject = \"~/app\"\n",
        "[[schedule]]\nname = \"idle\"\nwhen = \"every 1h\"\ncommand = \"make\"\nenabled = false\n",
        "[[schedule]]\nname = \"watch\"\nwhen = 'on file_changed \"src/**\"'\ncommand = \"true\"\n",
    ))
    .unwrap()
}

/// What the line of row `n` says it has at rest for the next run, from `describe`: `in 13h`, or nothing.
fn at_rest(told: &str, n: usize) -> Option<String> {
    let line = told.lines().find(|line| line.trim_start().starts_with(&format!("{n}: ")))?;
    line.split(" | at rest ").nth(1).map(|rest| rest.split(" | ").next().unwrap_or_default().to_string())
}

#[gpui_kit::test]
fn a_row_at_rest_names_the_next_run_beside_how_the_last_one_went(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &three());
    let shut = drawn(cx, handle);
    for probe in ["schedule-when-1", "schedule-next-1", "schedule-result-1"] {
        assert!(shut.has(probe), "{probe} is on the line of a row that is shut; what is: {:?}", shut.0.keys().collect::<Vec<_>>());
    }
    let (when, next, result) = (shut.at("schedule-when-1"), shut.at("schedule-next-1"), shut.at("schedule-result-1"));
    assert!(when.right() <= next.x + 1.0 && next.right() <= result.x + 1.0, "the words of the time, then the next run, then how it went: {when:?} {next:?} {result:?}");
    assert!(same(next.y, result.y) && same(next.h, result.h), "on one line: {next:?} {result:?}");

    let told = said(cx, &view);
    let first = at_rest(&told, 1).unwrap_or_else(|| panic!("the line says what it has for the next run: {told}"));
    assert!(first.starts_with("in ") && first.ends_with(|c: char| c == 'h' || c == 'm' || c == 's'), "how long to it, as the open row says it in its brackets: {first}");
    assert!(told.contains(&format!("(in {})", first.trim_start_matches("in "))), "the same words as the `Next:` of the open row: {told}");

    // One that is off has no next run, and an event has its own words on the line: the place stays empty, and has no control.
    assert!(!shut.has("schedule-next-2") && !shut.has("schedule-next-3"), "no next run to name for an off one or an event");
    assert_eq!((at_rest(&told, 2), at_rest(&told, 3)), (None, None), "{told}");
    assert!(same(shut.at("schedule-result-2").x, result.x) && same(shut.at("schedule-result-3").x, result.x), "the words for the last run line up whichever row has a next run");
    assert!(same(shut.at("schedule-when-3").right(), when.right()), "and so do the words of the time: the place of the next run is kept");

    // The line is where it was when the row opens.
    click(cx, handle, "schedule-row-1");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-next-1") && same(open.at("schedule-next-1").x, next.x) && same(open.at("schedule-next-1").y, next.y), "the line does not move when the row opens");
    assert!(!open.has("schedule-open-when-1"), "the words of the time are on the line, so the open row does not say them again");
}

#[gpui_kit::test]
fn in_a_narrow_window_the_line_keeps_the_next_run_and_the_name_has_room(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &three());
    let boxes = narrow(cx, handle, 410.0, 836.0);
    for probe in ["schedule-text-1", "schedule-next-1", "schedule-result-1", "schedule-switch-1"] {
        assert!(boxes.has(probe), "{probe} is on the line at 410 points; what is: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("schedule-when-1"), "the words of the time are not on a line of 410 points, where the next run and the name need the room: the open row has them");
    let (text, next, result) = (boxes.at("schedule-text-1"), boxes.at("schedule-next-1"), boxes.at("schedule-result-1"));
    // 57 points at 410, measured: room for a name of seven letters (`nightly`) whole, which is what the line gives the name when it has no words of the time beside it.
    assert!(text.w >= 50.0, "the name has room to be read: {text:?}");
    assert!(text.right() <= next.x + 1.0 && next.right() <= result.x + 1.0, "the name, the next run, how it went: {text:?} {next:?} {result:?}");
    assert!(boxes.at("schedule-switch-1").right() <= 410.0, "and the switch is inside the window");

    // The words of the time are the first line of the open row, which the line had no room for.
    click(cx, handle, "schedule-row-1");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-open-when-1"), "the open row says when it runs: {:?}", open.0.keys().collect::<Vec<_>>());
    assert!(open.at("schedule-open-when-1").y >= open.at("schedule-row-1").bottom() - 1.0, "under the line: {:?} {:?}", open.at("schedule-open-when-1"), open.at("schedule-row-1"));
    assert!(said(cx, &view).contains("history shown"));
}
