//! How long the window's thread is held by five thousand Sessions in the list of the left column (`big_cases_hold_tests` says what a hold is and how it is told). A tool, not a check: nothing is
//! asserted, and nothing is made unless `CURSIO_BIG_TSV` names the file that the rows are added to.

use super::big_cases_hold_tests::{frames_run, press, type_letters, wheel};
use super::past_rows_tests::{sessions_of, window_of};
use crate::config::TabsLayout;
use crate::testkit::holds::{Holds, Table, asked, size_of};
use crate::workspace::popover_kit::spots;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn big_case_sessions_in_the_list(cx: &mut TestAppContext) {
    if !asked() {
        return;
    }
    let count = size_of("CURSIO_BIG_SESSIONS", 5_000);
    let table = Table::new(&format!("sessions_{count}"));
    let list = sessions_of("big", count);
    let mut opened = Holds::default();
    let (_guard, handle, view) = opened.time(|| window_of(cx, TabsLayout::Vertical, true, 3, list));
    table.put("open_the_window_with_the_sessions", opened);
    table.put("frames_first_8", frames_run(cx, handle, &view, 8));
    table.put("frame_at_rest", frames_run(cx, handle, &view, 8));
    let drawn = spots(cx, handle, "session-").len();
    table.note("session_controls_drawn", drawn);

    // The list of the left column is scrolled.
    let at = (120.0, 400.0);
    let (handler, frames) = wheel(cx, handle, &view, at, -120.0, 30);
    table.put("scroll_30_steps_handler", handler);
    table.put("scroll_30_steps_frames", frames);
    let (handler, frames) = wheel(cx, handle, &view, at, -4000.0, 20);
    table.put("fling_20_screens_handler", handler);
    table.put("fling_20_screens_frames", frames);

    // `More sessions` is pressed, a batch of rows at a time, as a person who looks for an old session does.
    let (mut handlers, mut frames) = (Holds::default(), Holds::default());
    for _ in 0..size_of("CURSIO_BIG_MORE_PRESSES", 40) {
        if !spots(cx, handle, "session-more").contains_key("session-more") {
            break;
        }
        let (handler, after) = press(cx, handle, &view, "session-more", "session-more");
        handlers = handlers.with(handler);
        frames = frames.with(after);
    }
    table.put("press_more_sessions_handler", handlers);
    table.put("press_more_sessions_frames", frames);
    table.note("session_controls_drawn_after_the_presses", spots(cx, handle, "session-").len());

    // The filter of the foot is opened and a word is typed in it a letter at a time: every title has the word, so that the list is told to list all of them after each key (a filter looks
    // through all that were read), and then a letter that no title has.
    let (handler, frames) = press(cx, handle, &view, "side-", "side-filter-open");
    table.put("filter_opens_handler", handler);
    table.put("filter_opens_frames", frames);
    let (handler, frames) = type_letters(cx, handle, &view, "S");
    table.put("filter_first_letter_handler", handler);
    table.put("filter_first_letter_frames", frames);
    let (handler, frames) = type_letters(cx, handle, &view, "ession");
    table.put("filter_six_more_letters_handler", handler);
    table.put("filter_six_more_letters_frames", frames);
    table.note("session_controls_drawn_with_the_filter", spots(cx, handle, "session-").len());
    let (handler, frames) = type_letters(cx, handle, &view, "x");
    table.put("filter_a_letter_no_title_has_handler", handler);
    table.put("filter_a_letter_no_title_has_frames", frames);
}
