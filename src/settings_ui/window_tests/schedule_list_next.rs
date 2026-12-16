//! The next run on the line of a row at rest (`build171_automation_form_calm`, f3): how long to it (`in 13h`) stands on the line, so a row says when it comes next
//! without being opened. What has no next time (off, an event) says why in a word (`Paused`, `On event`) in the same place, a row whose last run was fine says no word of how it went on its line (the line under the name has it, `schedule_preview.rs`), and in a
//! narrow window the next run is what the line keeps beside the name. MENDED to the new fact (the calm line): the words of the time moved into the open row and the
//! word for the last run is said only where it is not the quiet kind, so the pins of where each stood on the line (left to right, one under another) are deleted.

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
fn a_row_at_rest_names_the_next_run_and_one_that_is_off_or_an_event_says_why_it_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &three());
    let shut = drawn(cx, handle);
    for probe in ["schedule-text-1", "schedule-next-1", "schedule-switch-1"] {
        assert!(shut.has(probe), "{probe} is on the line of a row that is shut; what is: {:?}", shut.0.keys().collect::<Vec<_>>());
    }
    let (text, next, switch) = (shut.at("schedule-text-1"), shut.at("schedule-next-1"), shut.at("schedule-switch-1"));
    assert!(text.right() <= next.x + 1.0 && next.right() <= switch.x + 1.0, "the name, then the next run, then the switch: {text:?} {next:?} {switch:?}");
    assert!(!shut.has("schedule-when-1") && !shut.has("schedule-result-1"), "the words of the time are in the open row, and a run that was never made has no word of how it went");

    let told = said(cx, &view);
    let first = at_rest(&told, 1).unwrap_or_else(|| panic!("the line says what it has for the next run: {told}"));
    assert!(first.starts_with("in ") && first.ends_with(['h', 'm', 's']), "how long to it, as the open row says it in its brackets: {first}");
    assert!(told.contains(&format!("(in {})", first.trim_start_matches("in "))), "the same words as the `Next:` of the open row: {told}");

    // Mended to the NEW fact (his A1455: a row says when it runs next, or why it does not), not loosened: one that is off and an event each say a word of their own, in the place where the
    // others say how long to it, so that no row is left blank for a reason that is not told.
    assert!(shut.has("schedule-next-2") && shut.has("schedule-next-3"), "a word of why there is no next run for an off one or an event");
    let (off, event) = (at_rest(&told, 2), at_rest(&told, 3));
    assert!(off.as_deref().is_some_and(|word| !word.trim().is_empty()) && event.as_deref().is_some_and(|word| !word.trim().is_empty()) && off != event, "{told}");
    assert!(same(shut.at("schedule-switch-2").x, switch.x) && same(shut.at("schedule-switch-3").x, switch.x), "the switches line up whichever row has a next run");

    // The line is where it was when the row opens, and the open row says when it runs in words.
    click(cx, handle, "schedule-row-1");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-next-1") && same(open.at("schedule-next-1").x, next.x) && same(open.at("schedule-next-1").y, next.y), "the line does not move when the row opens");
    assert!(open.has("schedule-open-when-1"), "the open row says when it runs: {:?}", open.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn in_a_narrow_window_the_line_keeps_the_next_run_and_the_name_has_room(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &three());
    let boxes = narrow(cx, handle, 410.0, 836.0);
    for probe in ["schedule-text-1", "schedule-next-1", "schedule-switch-1"] {
        assert!(boxes.has(probe), "{probe} is on the line at 410 points; what is: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (text, next) = (boxes.at("schedule-text-1"), boxes.at("schedule-next-1"));
    // 57 points at 410, measured before: room for a name of seven letters (`nightly`) whole, which is what the line gives the name when it has nothing else of words beside it.
    assert!(text.w >= 50.0, "the name has room to be read: {text:?}");
    assert!(text.right() <= next.x + 1.0, "the name, then the next run: {text:?} {next:?}");
    assert!(boxes.at("schedule-switch-1").right() <= 410.0, "and the switch is inside the window");

    // The words of the time are the first line of the open row.
    click(cx, handle, "schedule-row-1");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-open-when-1"), "the open row says when it runs: {:?}", open.0.keys().collect::<Vec<_>>());
    assert!(open.at("schedule-open-when-1").y >= open.at("schedule-row-1").bottom() - 1.0, "under the line: {:?} {:?}", open.at("schedule-open-when-1"), open.at("schedule-row-1"));
    assert!(said(cx, &view).contains("history shown"));
}
