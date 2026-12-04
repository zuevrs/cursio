//! The line that says the list of past sessions is the newest of what the files have (`Newest {cap} shown`): it stands under the rows of the list of tabs where the read stopped at its cap with
//! sessions behind it, and it is not there where the read ended by itself, even at exactly the cap. The card of the strip has the same line (`session_block_tests`). The number is the cap's own
//! constant (`session_rows::read_cap`), so no test types it.

use super::past_rows_tests::{column, described, sessions_of};
use super::session_archive_tests::{read_again, settle};
use super::*;
use crate::workspace::popover_kit::{drawn, spots};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_line_of_the_cap_is_under_the_past_rows_at_201_sessions_and_is_not_there_at_200(cx: &mut TestAppContext) {
    let cap = session_rows::read_cap(false);
    assert_eq!(cap, session_rows::READ_PROJECT, "the list of a project is cut at the cap of a project");

    // One more than the cap: the files had a session that the list does not have, and the line is under the rows and the line of the foot.
    let (_guard, handle, view) = column(cx, false, sessions_of("cap-over", cap + 1));
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "side-past-cut"), ["side-past-cut"], "{cap} + 1 sessions: the line is in the list");
    let all = spots(cx, handle, "");
    let (more, line) = (all["session-more"], all["side-past-cut"]);
    assert!(line[1] >= more[1] + more[3] - 0.5, "the line stands under the foot of the rows: {more:?} {line:?}");
    assert!(described(cx, &view).contains(&format!("| {}", cut_words(cap))), "and the harness reads it: {}", described(cx, &view));

    // Exactly the cap: the read ended by itself and nothing was left out, so there is nothing to say.
    read_again(cx, &view, sessions_of("cap-at", cap));
    settle(cx, handle);
    assert!(drawn(cx, handle, "side-past-cut").is_empty(), "{cap} sessions: no line");
    assert!(!described(cx, &view).contains(&cut_words(cap)), "nor in the harness: {}", described(cx, &view));
    // Mended to the new fact (his A1234b, rule 8): a project lists its three newest and `More (N)`, where it listed twelve.
    assert!(described(cx, &view).contains("past: on | 3 rows"), "the rows are there, as they were: {}", described(cx, &view));
}
