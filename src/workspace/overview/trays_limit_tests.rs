//! A card of the Board whose run stopped at a limit of its agent's plan says so (b5054). The head of a pane, the vertical tabs and the list of what goes on say it by `limit_mark`, and the Board's card said that
//! the run stopped, in the ink of a failure, beside them. Its foot now says what `limit_mark` says, the word of a helper's card under its Manager says the limit's word, and the ink is a variant of its own (the
//! amber of a state word and not the red of a failure: which colour is the theme's, so no test here reads one); a failure that is no limit keeps what it had. The windows are of GPUI's test platform with plain panes
//! that say how they stand (no program starts).

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::{limit_mark, popover_kit};
use gpui_kit::TestAppContext;

const CAPPED: &str = "Rate limit reached. Try again in 2h";
const BROKEN: &str = "Build failed: missing semicolon in settings.rs";

/// Two tabs of their own whose last run failed: `capped` stopped at the limit of its plan, `broken` for another reason.
fn two_failures(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        attach_tab(&mut ws, &pane_info(1, "claude", Some(status_of(AgentState::Error, CAPPED, "Fix the build", 1))), Some("capped"), window, cx);
        attach_tab(&mut ws, &pane_info(2, "claude", Some(status_of(AgentState::Error, BROKEN, "Write the docs", 2))), Some("broken"), window, cx);
        ws.active = 0;
        ws
    })
}

/// A Manager at work with two helpers that failed, one at the limit of its plan and one for another reason.
fn a_family(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let manager = pane_info(1, "claude", Some(status_of(AgentState::Working, "Leading the release", "Lead the release, start the others", 1)));
        attach_tab(&mut ws, &manager, Some("claude"), window, cx);
        for (id, name, said) in [(2, "capped", CAPPED), (3, "broken", BROKEN)] {
            attach_tab(&mut ws, &pane_info(id, "claude", Some(status_of(AgentState::Error, said, said, 1))), Some(name), window, cx);
            ws.session.set_parent_pane(id, 1);
        }
        ws.active = 0;
        ws
    })
}

/// What `describe` says in a view.
fn described(cx: &mut TestAppContext, opened: &Opened) -> String {
    open(cx, opened);
    opened.2.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The line that begins with `key` under the card of `ix` in a dump of the Board.
fn line_of(dump: &str, ix: usize, key: &str) -> String {
    let at = dump.lines().position(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{dump}"));
    dump.lines().skip(at + 1).take_while(|line| line.starts_with("      ")).find_map(|line| line.trim().strip_prefix(key)).unwrap_or_else(|| panic!("no `{key}` for card {ix} in:\n{dump}")).to_string()
}

#[gpui_kit::test]
fn the_foot_of_a_card_that_stopped_at_a_limit_says_what_the_head_of_its_pane_says_and_one_that_failed_otherwise_does_not(cx: &mut TestAppContext) {
    // Mended to the new fact (it said `Limit · back in 2h` for these panes): they are taken up with the status they had, as they are when Cursio is started again, so the window found them at their stop and
    // has no moment to count the two hours from. The foot says `Limit` and no time; the time that was kept for a Thread's own reset is `limit_found_window_tests`'.
    let limit = limit_mark::words_of(CAPPED, crate::limits::now(), 0, Some(rail::LimitFound::default())).expect("the agent worded a limit of its plan");
    assert_eq!(limit, tr!("Limit").to_string(), "a pane found at its stop counts nothing from the moment it was found");
    assert_eq!(limit_mark::words(BROKEN, crate::limits::now()), None, "the other failure is no limit");
    let opened = two_failures(cx);
    let dump = described(cx, &opened);
    let (capped, broken) = (line_of(&dump, 0, "foot: "), line_of(&dump, 1, "foot: "));
    assert!(capped.ends_with(&format!("| {limit}")), "the card says what the head of its pane says ({limit}): {capped}");
    assert!(!broken.contains(&limit), "a failure that is no limit does not say it: {broken}");
}

#[test]
fn only_a_failure_that_asks_nothing_and_is_a_limit_has_the_ink_of_a_limit() {
    // `of_card(asks, failed, limit, quiet)`: the limit is a way of worded failure, so it matters only to a card that failed and asks nothing.
    assert_eq!(FootInk::of_card(false, true, true, false), FootInk::Limit);
    assert_eq!(FootInk::of_card(false, true, false, false), FootInk::Failed);
    assert_eq!(FootInk::of_card(true, true, true, false), FootInk::Asks, "a card that asks is what asks, whatever stopped it");
    assert_ne!(FootInk::of_card(false, false, true, false), FootInk::Limit, "a card that did not fail has no limit to say");
    assert_ne!(FootInk::of_card(false, false, true, true), FootInk::Limit);
}

#[gpui_kit::test]
fn the_board_sets_the_foot_of_a_card_that_stopped_at_a_limit_in_the_ink_of_a_limit_and_the_other_failure_in_the_ink_of_a_failure(cx: &mut TestAppContext) {
    let opened = two_failures(cx);
    let dump = described(cx, &opened);
    let (capped, broken) = (line_of(&dump, 0, "ink: "), line_of(&dump, 1, "ink: "));
    assert!(capped.starts_with(FootInk::Limit.word()), "{capped}");
    assert!(broken.starts_with(FootInk::Failed.word()), "{broken}");
}

#[gpui_kit::test]
fn the_card_of_a_helper_that_stopped_at_a_limit_says_the_limit_in_its_word_and_the_other_says_that_it_failed(cx: &mut TestAppContext) {
    let opened = a_family(cx);
    let dump = described(cx, &opened);
    assert_eq!(line_of(&dump, 1, "word: "), tr!("Limit").to_string(), "the helper at the limit of its plan: {dump}");
    assert_eq!(line_of(&dump, 2, "word: "), steps::state_word(Some(rail::Look::Error), None), "the helper whose build broke is worded as every failed card is: {dump}");
}
