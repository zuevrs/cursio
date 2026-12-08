//! The arranging verbs that came after the first seven, at the server's door (`server_arrange.rs`): the two that are a person's alone (a tab brought back, a keyboard that goes to the next pane) are refused to an agent before
//! any window is asked, the other five follow the family rule that the first seven do, a person's command is offered to the windows and what the first of them says is the answer, and a tab that no window has closed lately is
//! told in words that are about no pane. The panes and the stand-in windows are those of `server_arrange_tests.rs`; no agent runs.

use super::arranging_tests::{GRAND, HELPER, MANAGER, OTHER, SHELL, arranged, asked, error_words, family, older_seat, older_window_that, window_that};
use crate::wire::{Arrange, Edge, Outcome, REFUSED, Toward, ZoomTo};

/// The five that an agent may ask for within its family, for `pane`.
fn five(pane: u32) -> Vec<Arrange> {
    vec![
        Arrange::Equalize { pane },
        Arrange::Park { pane },
        Arrange::Float { pane, on: None },
        Arrange::MoveTab { pane, edge: Edge::Right },
        Arrange::PinTab { pane, on: true },
    ]
}

#[test]
fn the_two_verbs_that_are_a_persons_are_refused_to_an_agent_before_any_window_is_asked() {
    let (server, _kept) = family();
    let window = window_that(&server, 1, |_, _| panic!("no window is asked for what an agent may not ask"));
    let ours = [
        Arrange::ReopenTab,
        Arrange::FocusToward { pane: HELPER, toward: Toward::Next },
        Arrange::FocusToward { pane: MANAGER, toward: Toward::Side(Edge::Left) },
    ];
    for what in ours {
        // The pane of an agent, the pane of its helper, the MCP server's word that it runs for an agent, and a pane that is not there (which counts for an agent's): each is an agent.
        for (from, agent) in [(Some(MANAGER), false), (Some(HELPER), false), (None, true), (Some(9_998), false)] {
            let message = error_words(server.arrange_with(what.clone(), from, agent, |_, _| panic!("no pane is started")));
            assert!(message.starts_with(REFUSED), "{what:?} from {from:?} (agent {agent}): {message}");
        }
    }
    assert!(window.finish().is_empty());
}

#[test]
fn a_person_may_ask_for_them_and_the_window_that_has_the_pane_answers() {
    let (server, _kept) = family();
    let window = window_that(&server, 1, |what, _| Some(Outcome::Done { said: Some(format!("{} done", what.verb())) }));
    let reply = asked(&server, Arrange::FocusToward { pane: OTHER, toward: Toward::Previous }, None, false);
    assert_eq!(arranged(reply), (1, None, Some("focus done".into())));
    let reply = asked(&server, Arrange::ReopenTab, None, false);
    assert_eq!(arranged(reply), (1, None, Some("tab reopen done".into())));
    assert_eq!(window.finish().len(), 2);
}

#[test]
fn the_other_five_follow_the_family_rule_as_the_first_seven_do() {
    let (server, _kept) = family();
    let window = window_that(&server, 1, |what, _| Some(Outcome::Done { said: Some(format!("{} done", what.verb())) }));
    // The Manager's own pane, the helper it started and the helper's helper are its to arrange.
    for pane in [MANAGER, HELPER, GRAND] {
        for what in five(pane) {
            let reply = asked(&server, what.clone(), Some(MANAGER), false);
            assert_eq!(arranged(reply), (1, None, Some(format!("{} done", what.verb()))), "{what:?}");
        }
    }
    // Another agent's pane, and a pane that a person started, are not: refused, and no window is asked.
    for pane in [OTHER, SHELL] {
        for what in five(pane) {
            let message = error_words(asked(&server, what.clone(), Some(MANAGER), false));
            assert!(message.starts_with(REFUSED) && message.contains(&format!("pane {pane} is not yours")), "{what:?}: {message}");
        }
    }
    // A helper's own hands do not reach the pane of its Manager either.
    let message = error_words(asked(&server, Arrange::Park { pane: MANAGER }, Some(HELPER), false));
    assert!(message.contains(&format!("pane {MANAGER} is not yours")), "{message}");
    assert_eq!(window.finish().len(), 15, "only the fifteen that were allowed reached the window");
}

#[test]
fn a_tab_that_no_window_has_closed_lately_is_told_in_words_that_are_about_no_pane_and_with_no_window_nothing_was_done() {
    let (server, _kept) = family();
    let window = window_that(&server, 1, |_, _| Some(Outcome::Absent));
    let message = error_words(asked(&server, Arrange::ReopenTab, None, false));
    assert!(message.contains("closed lately") && !message.contains("pane 0"), "{message}");
    assert_eq!(window.finish().len(), 1);
    let (bare, _bare_kept) = family();
    assert_eq!(arranged(bare.arrange_with(Arrange::ReopenTab, None, false, |_, _| panic!("no pane is started"))), (0, None, None));
}

#[test]
fn a_window_that_never_said_it_knows_the_new_verbs_is_offered_none_and_the_caller_is_told_it_is_older() {
    let (server, _kept) = family();
    let (_old, queue) = older_seat(&server, 1);
    let mut all = five(MANAGER);
    all.push(Arrange::ReopenTab);
    all.push(Arrange::FocusToward { pane: OTHER, toward: Toward::Next });
    for what in all {
        let message = error_words(asked(&server, what.clone(), None, false));
        assert!(message.contains("older Cursio") && message.contains("quit Cursio") && message.contains("panes keep running"), "{what:?}: {message}");
        assert!(!message.starts_with(REFUSED), "{what:?}: no rule held it back, the window is old: {message}");
    }
    // The words name the command that was asked, as a person types it, and the one window is told of as one.
    let message = error_words(asked(&server, Arrange::Park { pane: SHELL }, None, false));
    assert!(message.starts_with("the open window was started by an older Cursio") && message.contains("`cursio pane park`"), "{message}");
    let message = error_words(asked(&server, Arrange::PinTab { pane: SHELL, on: false }, None, false));
    assert!(message.contains("`cursio tab unpin`"), "{message}");
    assert!(queue.try_recv().is_err(), "a window that cannot read a verb is sent no frame for it: it would end its link at the frame");
    // Two of them are told of as two.
    let (two, _kept_two) = family();
    let (_a, _a_queue) = older_seat(&two, 1);
    let (_b, _b_queue) = older_seat(&two, 2);
    let message = error_words(asked(&two, Arrange::Equalize { pane: SHELL }, None, false));
    assert!(message.starts_with("the open windows were started by an older Cursio") && message.contains("do not know `cursio pane equalize`"), "{message}");
}

#[test]
fn the_first_seven_verbs_still_go_to_an_older_window_and_the_new_ones_only_to_a_window_that_said_it_knows_them() {
    let (server, _kept) = family();
    let old = older_window_that(&server, 1, |what, _| Some(Outcome::Done { said: Some(format!("older: {}", what.verb())) }));
    let reply = asked(&server, Arrange::Focus { pane: SHELL }, None, false);
    assert_eq!(arranged(reply), (1, None, Some("older: focus".into())));
    // A window of this build comes: a new verb is offered to it and to no other, and the first seven go to the oldest window still, as they did.
    let current = window_that(&server, 2, |what, _| Some(Outcome::Done { said: Some(format!("current: {}", what.verb())) }));
    let reply = asked(&server, Arrange::Park { pane: SHELL }, None, false);
    assert_eq!(arranged(reply), (1, None, Some("current: park".into())));
    let reply = asked(&server, Arrange::Zoom { pane: SHELL, to: ZoomTo::On }, None, false);
    assert_eq!(arranged(reply), (1, None, Some("older: zoom".into())));
    assert_eq!(old.finish().len(), 2, "the older window was offered the two of the first seven and no new verb");
    assert_eq!(current.finish().len(), 1, "and the window of this build the one new verb");
}

#[test]
fn where_the_window_of_this_build_has_not_the_pane_the_caller_is_told_that_an_older_window_was_passed_by() {
    let (server, _kept) = family();
    let old = older_window_that(&server, 1, |_, _| panic!("an older window is not asked for a new verb"));
    let current = window_that(&server, 2, |_, _| Some(Outcome::Absent));
    let message = error_words(asked(&server, Arrange::Park { pane: SHELL }, None, false));
    assert!(message.contains("no open window shows pane"), "{message}");
    assert!(message.contains("one open window was started by an older Cursio") && message.contains("`cursio pane park`"), "{message}");
    assert_eq!(current.finish().len(), 1);
    assert!(old.finish().is_empty());
    // A refusal is a rule: it is said as the window worded it, and nothing is added to it.
    let (ruled, _ruled_kept) = family();
    let passed = older_window_that(&ruled, 1, |_, _| panic!("an older window is not asked for a new verb"));
    let refusing = window_that(&ruled, 2, |_, _| Some(Outcome::Refused { why: "refused: the person is renaming that tab right now".into() }));
    let message = error_words(asked(&ruled, Arrange::PinTab { pane: SHELL, on: true }, None, false));
    assert_eq!(message, "refused: the person is renaming that tab right now");
    assert_eq!(refusing.finish().len(), 1);
    assert!(passed.finish().is_empty());
}
