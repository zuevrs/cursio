//! The previews of the window of omp's sessions (the pane at the side of the list says what the row that is lit holds): the preview of the lit row is read first, and the rows round it after it, so that an arrow
//! finds the preview of the row it lights where it is already. A test moves the clock past the rest that the light takes before its preview is asked for, and says what was read, and in which order, from the
//! files of a made-up home. No agent runs, and no folder of the person's own is read.

use super::growth::{click_at, drawn_at};
use super::staged::{fields, file_of_session, long_home};
use super::*;
use crate::chat_ui::omp_sheets::{forget_previews, hold_the_rest, previews_arrived};

/// The files that the previews which reached the sheet were read from, in the order they reached it.
pub(super) fn read_files() -> Vec<String> {
    previews_arrived().iter().map(|id| Path::new(id).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()).collect()
}

/// The clock moved past the rest of the light, and what that asks for read.
pub(super) fn rested(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_preview_of_the_lit_row_is_read_first_and_then_those_of_the_rows_round_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("previews-first", 60);
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    let before = report(cx, handle, &view);
    assert!(before.contains("| lit Session 00 |") && before.contains("| glance none |"), "the light is on the first row and has not rested on it yet: {before}");
    assert!(read_files().is_empty(), "nothing is read before the light has rested");
    rested(cx);
    let first_round: Vec<String> = (0..12).map(file_of_session).collect();
    assert_eq!(read_files(), first_round, "the lit row first, then the rows below it, as far as a round goes");
    let after = report(cx, handle, &view);
    assert!(after.contains("| glance Session 00 |"), "the pane has the preview of the lit row: {after}");
}

#[gpui_kit::test]
fn an_arrow_finds_the_preview_of_the_row_it_lights_already_read_and_the_next_round_is_ahead_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("previews-ahead", 60);
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    rested(cx);
    assert_eq!(read_files().len(), 12, "the first round");
    forget_previews();
    for _ in 0..11 {
        press(cx, handle, "down");
    }
    let said = report(cx, handle, &view);
    assert!(said.contains("| lit Session 11 |") && said.contains("| glance Session 11 |"), "the preview of the row the arrows came to was read before they came: {said}");
    assert!(read_files().is_empty(), "an arrow reads nothing at once: the light rests first");
    rested(cx);
    let next_round: Vec<String> = (12..24).map(file_of_session).collect();
    assert_eq!(read_files(), next_round, "the rows below the lit one, the nearest first: the rows above it have theirs");
}

#[gpui_kit::test]
fn a_list_that_is_short_has_every_preview_read_and_nothing_is_read_twice(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("previews-short", 5);
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    rested(cx);
    let all: Vec<String> = (0..5).map(file_of_session).collect();
    assert_eq!(read_files(), all, "the five sessions of the folder, once each");
    forget_previews();
    press(cx, handle, "down");
    rested(cx);
    assert!(read_files().is_empty(), "a row that was read is not read again when the light comes to it");
}

#[gpui_kit::test]
fn a_press_on_a_row_has_its_preview_read_at_once_and_an_arrow_still_lets_the_light_rest(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("previews-press", 60);
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    assert!(read_files().is_empty(), "nothing is asked for before the light has rested or a press has put it on a row");
    let fourth = drawn_at(cx, handle, "omp-resume-row-3");
    click_at(cx, handle, fourth);
    let pressed = report(cx, handle, &view);
    assert!(pressed.contains("| lit Session 03 |") && pressed.contains("| glance Session 03 |"), "the press lit the fourth row and its preview is on the pane with no rest between: {pressed}");
    assert_eq!(read_files().first(), Some(&file_of_session(3)), "the row that was pressed has its preview read first");
    forget_previews();
    press(cx, handle, "down");
    report(cx, handle, &view);
    assert!(read_files().is_empty(), "an arrow still lets the light rest before it asks");
    rested(cx);
    assert!(!read_files().is_empty(), "and it asks when the light has rested");
}

#[gpui_kit::test]
fn the_older_rows_that_join_do_not_put_the_rest_of_the_light_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("previews-join", 60);
    let hold = hold_the_rest();
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    // The light rests for 60 ms before it asks for a preview: 40 of them pass, and then the older rows join the list.
    cx.executor().advance_clock(Duration::from_millis(40));
    cx.run_until_parked();
    assert!(read_files().is_empty(), "the light has not rested yet");
    hold.send(()).unwrap();
    let whole = report(cx, handle, &view);
    assert_eq!(fields(&whole)[1], "ready", "the older rows have joined: {whole}");
    // 30 more pass: the rest that the light began with is over, and the older rows did not begin it again.
    cx.executor().advance_clock(Duration::from_millis(30));
    cx.run_until_parked();
    assert_eq!(read_files().first(), Some(&file_of_session(0)), "the preview of the lit row is read when the light has rested, as if the older rows had not come");
}
