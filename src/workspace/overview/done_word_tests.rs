//! One word for an agent that has finished (S3-6 of the third audit; the owner chose `Done` with the age after it, 2026-10-20): the Sessions
//! list said `Done` and a card of the Board said `finished just now`. Now both say `Done`, the Board with how long ago, and `Idle` stays the
//! word of an agent that has said nothing, with no turn behind it. The windows are of GPUI's test platform with plain panes that say how
//! they stand (no program starts).

use super::names_tests::{Opened, attach_tab, open, pane_info, quiet_workspace, status_of};
use super::*;
use crate::wire::AgentState;
use crate::workspace::popover_kit;
use gpui_kit::TestAppContext;

/// Three agents in a tab each: `builder` ended its turn well (its hook said `Done`), `quiet` has said nothing (no hook has spoken for it) and
/// `busy` is at work.
fn three_states(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        attach_tab(&mut ws, &pane_info(1, "claude", Some(status_of(AgentState::Done, "Done", "Fix the build", 1))), Some("builder"), window, cx);
        attach_tab(&mut ws, &pane_info(2, "claude", None), Some("quiet"), window, cx);
        attach_tab(&mut ws, &pane_info(3, "claude", Some(status_of(AgentState::Working, "Working", "Write the docs", 1))), Some("busy"), window, cx);
        ws.active = 0;
        ws
    })
}

/// What `describe` says in a view.
fn described(cx: &mut TestAppContext, opened: &Opened, mode: ViewMode) -> String {
    open(cx, opened, mode);
    opened.2.update(cx, |ws, cx| {
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        out
    })
}

/// The `foot:` line under the card of `ix` in a dump of the Board: the picture and the words.
fn foot_of(dump: &str, ix: usize) -> String {
    let at = dump.lines().position(|line| line.contains(&format!("card {ix}:"))).unwrap_or_else(|| panic!("no card {ix} in:\n{dump}"));
    dump.lines().skip(at + 1).take_while(|line| line.starts_with("      ")).find_map(|line| line.trim().strip_prefix("foot: ")).unwrap_or_else(|| panic!("no foot for card {ix} in:\n{dump}")).to_string()
}

#[gpui_kit::test]
fn a_card_of_the_board_says_done_and_not_finished_for_an_agent_that_ended_well(cx: &mut TestAppContext) {
    let opened = three_states(cx);
    let dump = described(cx, &opened, ViewMode::Board);
    let foot = foot_of(&dump, 0);
    // The word is the one of every list of agents, the age after it as the ladder says it (`just now` here: the agent ended a moment ago).
    assert!(foot.ends_with("| Done just now"), "{foot}");
    assert!(!dump.contains("finished"), "no card says `finished` any more:\n{dump}");
}

#[gpui_kit::test]
fn an_agent_that_has_said_nothing_is_idle_on_the_board_and_has_no_check(cx: &mut TestAppContext) {
    let opened = three_states(cx);
    let dump = described(cx, &opened, ViewMode::Board);
    // `quiet` has finished nothing: it is not `Done`, and the check is for an agent that finished, so its foot has a dash.
    assert_eq!(foot_of(&dump, 1), "dash | Idle", "{dump}");
    assert!(foot_of(&dump, 0).starts_with("check | "), "what finished keeps its check: {dump}");
    assert!(foot_of(&dump, 2).starts_with("play | running"), "what is at work keeps its words: {dump}");
}

#[gpui_kit::test]
fn the_sessions_word_and_the_board_foot_are_one_word_for_the_state(cx: &mut TestAppContext) {
    let opened = three_states(cx);
    let board = described(cx, &opened, ViewMode::Board);
    opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let word_of = |pane: PaneId| agents.iter().find(|agent| agent.key == (ws.machine.clone(), pane)).map(|agent| agent.word()).expect("an agent");
        assert_eq!(word_of(1), "Done", "an agent that ended its turn well was `Idle`");
        assert_eq!(word_of(2), "Idle", "an agent that has said nothing keeps the word that it has no turn behind it");
        assert!(foot_of(&board, 0).contains(word_of(1)), "the foot of the same agent says {}: {board}", word_of(1));
        assert!(foot_of(&board, 1).contains(word_of(2)), "the foot of the same agent says {}: {board}", word_of(2));
    });
}
