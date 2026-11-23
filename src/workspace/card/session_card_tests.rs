//! The card on a row of an earlier session (b3371, `session_facts`) through the real input path: a hand that rests on the title of a row finds a card that has
//! the title and a line for each of the facts, whether or not the title was cut and whichever agent's the session is. What the lines say is the pure
//! `session_facts::rows`; these say that the window gives it the facts of the row, and that a row has the card where it had none.

use super::session_archive_tests::{panel, past, settle, ROOT};
use super::session_hand_tests::rest_on;
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// How many lines the card has, the title's included, where a hand rests on the title of the only row of the panel: none for no card.
fn lines_of_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<usize> {
    let row = spots(cx, handle, "session-earlier-")["session-earlier-0"];
    rest_on(cx, handle, (row[0] + 40.0, row[1] + row[3] / 2.0))?;
    Some((0..).take_while(|line| crate::probe::drawn_of(&format!("tooltip-row-{line}")).is_some()).count())
}

#[gpui_kit::test]
fn a_row_whose_title_fits_has_a_card_with_the_folder_the_computer_the_agent_and_where_it_was_read_from(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = panel(cx, 300.0, vec![past("card-1", "Fix the loader", 30)]);
    settle(cx, handle);
    assert_eq!(lines_of_the_card(cx, handle), Some(5), "the title, the folder, the computer, the agent and where it was read from: half an hour old, and a title that fits");
}

#[gpui_kit::test]
fn the_card_of_a_session_that_was_in_a_worktree_of_the_project_has_a_line_more_for_it(cx: &mut TestAppContext) {
    let in_a_copy = sessions::Past { cwd: PathBuf::from(format!("{ROOT}-worktrees/fix-loader")), ..past("card-2", "Fix the loader", 30) };
    let (_guard, handle, _view) = panel(cx, 300.0, vec![in_a_copy]);
    settle(cx, handle);
    assert_eq!(lines_of_the_card(cx, handle), Some(6), "the same five lines, and the worktree between the computer and the agent");
}

#[gpui_kit::test]
fn the_card_of_another_agents_session_is_there_too_whatever_its_age(cx: &mut TestAppContext) {
    let codex = sessions::Past { product: sessions::Product::Codex, ..past("card-3", "Fix the loader", 600) };
    let (_guard, handle, _view) = panel(cx, 300.0, vec![codex]);
    settle(cx, handle);
    assert_eq!(lines_of_the_card(cx, handle), Some(5), "ten hours old and not Claude's: nothing about its resume, and the facts all the same");
}
