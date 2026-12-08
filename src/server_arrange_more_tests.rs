//! The arranging verbs that came after the first seven, at the server's door (`server_arrange.rs`): the two that are a person's alone (a tab brought back, a keyboard that goes to the next pane) are refused to an agent before
//! any window is asked, the other five follow the family rule that the first seven do, a person's command is offered to the windows and what the first of them says is the answer, and a tab that no window has closed lately is
//! told in words that are about no pane. The panes and the stand-in windows are those of `server_arrange_tests.rs`; no agent runs.

use super::arranging_tests::{GRAND, HELPER, MANAGER, OTHER, SHELL, arranged, asked, error_words, family, window_that};
use crate::wire::{Arrange, Edge, Outcome, REFUSED, Toward};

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
