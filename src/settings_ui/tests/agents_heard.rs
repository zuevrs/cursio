//! What a row of the Agents page says of whether Cursio has heard the agent (`build195_customize_heard_and_read`, h4): the words for how long ago, and
//! which agent a pane that has been heard belongs to. The row as it is drawn is `window_tests/agents_heard_row.rs`.

use super::*;
use crate::vendors::VendorId;
use crate::wire::{AgentState, PaneInfo, PaneStatus};
use crate::testkit::wire::pane_info_for_test;
use std::time::Duration;

#[test]
fn how_long_ago_an_agent_was_heard_is_said_in_the_windows_own_words_for_a_time() {
    let words = |secs: u64| agents_page::heard_word(Some(Duration::from_secs(secs)));
    assert_eq!(words(5), "Heard just now");
    // `elapsed::ago` is the one spelling of a time that the window has (`2m`, `3h`: never `2 min`, never `3 h`: `words_test::spelled_time`).
    assert_eq!(words(2 * 60), "Heard 2m ago");
    assert_eq!(words(3 * 3600), "Heard 3h ago");
    assert_eq!(words(30 * 3600), "Heard yesterday");
    assert_eq!(agents_page::heard_word(None), "Not heard yet");
}

#[test]
fn not_heard_yet_is_said_only_of_an_agent_that_is_used_in_a_terminal_tab_and_a_pane_that_was_heard_is_said_anywhere() {
    let heard = Some(Duration::from_secs(3 * 3600));
    // A Thread has its state from the agent's own protocol: with no pane heard it says nothing, where a Terminal tab says that none was.
    assert_eq!(agents_page::heard_said(None, false), None);
    assert_eq!(agents_page::heard_said(None, true), Some(agents_page::heard_word(None)));
    for in_a_terminal in [false, true] {
        assert_eq!(agents_page::heard_said(heard, in_a_terminal), Some(agents_page::heard_word(heard)), "a pane that spoke is said, whichever way the agent opens now");
    }
}

/// A pane of the server's list that was heard `secs` ago and runs `process`, whose agent called itself `name` in its words.
fn pane(id: u32, process: &str, name: Option<&str>, secs: Option<u64>) -> PaneInfo {
    let status = PaneStatus { state: AgentState::Done, message: None, serial: 1, task: None, activity: None, agent: name.map(str::to_string), subagents: Vec::new(), session: None, doing: None };
    PaneInfo { process: process.into(), status: Some(status), heard_secs: secs, ..pane_info_for_test(id) }
}

#[test]
fn a_pane_that_was_heard_counts_for_the_agent_it_says_it_is_or_else_the_one_that_runs_in_it_and_the_newest_word_wins() {
    let panes = [
        pane(1, "node", Some("Claude Code"), Some(400)),
        pane(2, "claude", None, Some(30)),
        pane(3, "codex", Some("Codex"), Some(120)),
        pane(4, "zsh", None, Some(5)),
        pane(5, "gemini", Some("Gemini"), None),
    ];
    let heard = agents_page::heard_by_agent(&panes);
    assert_eq!(heard.get(&VendorId::Claude), Some(&Duration::from_secs(30)), "two panes of one agent: the newest word");
    assert_eq!(heard.get(&VendorId::Codex), Some(&Duration::from_secs(120)));
    assert_eq!(heard.len(), 2, "a program that is no agent, and an agent that was not heard, are not in it: {heard:?}");
}
