//! The line under `Starting` for a start whose shell was slow (`cards::SLOW_SHELL`, `Terminal::slow_shell`): the line that starts the agent is typed to the
//! shell when the wait for it gives up and is read when the shell has got through its startup files, so the agent starts late whatever it does. The server notes
//! it and the window tells the pane (`Workspace::look_at_notes`); here the pane is told by hand. The sentence stands under the first line as soon as it is known,
//! before the wait for the agent's first word is over (and in a picture that takes no clock), the agent's own line follows it after that wait, and it goes with the
//! agent's first word. A start that begins again has none, and nor has the first install of an adapter, which is its own wait. The wait is counted on the clock
//! that the test moves (`widgets::advance_clock`), as in `silent_start`.

use super::silent_start::{at, bottom, drawn, drawn_with_the_line, starting, steady};
use super::*;
use crate::chat_ui::cards::{SLOW_SHELL, shell_words, under_late, under_starting};
use std::time::Duration;

/// What every agent's silent line says, with the way to its Terminal where it has one: the words that follow the sentence of a slow shell.
const SILENT: &str = "It has not answered yet. Its Terminal may show why.";

#[test]
fn the_words_of_a_slow_shell_go_before_what_is_known_of_a_silent_agent_and_a_shell_that_was_not_slow_changes_nothing() {
    assert_eq!(under_starting(false, SILENT.to_string()), SILENT);
    assert_eq!(under_starting(true, SILENT.to_string()), format!("{SLOW_SHELL} {SILENT}"));
    assert!(SLOW_SHELL.starts_with("Your shell is slow to start"), "{SLOW_SHELL}");
}

#[test]
fn a_shell_that_is_not_through_has_started_no_agent_and_what_is_said_is_of_the_shell_alone() {
    let silent = SILENT.to_string();
    // The program is up (it said a word, or the notes say that the shell started it): the agent is the one that is silent, as it always was.
    assert_eq!(under_late(true, true, "Claude Code", None, true, silent.clone()), under_starting(true, silent.clone()));
    assert_eq!(under_late(false, false, "Claude Code", None, true, silent.clone()), silent, "a shell that was not slow changes nothing");
    assert_eq!(under_late(false, true, "Claude Code", None, true, silent.clone()), silent);
    // It is not: the agent was never started, so nothing is said of its not having answered, and an agent that has a screen of its own has the way to it named.
    let shell = under_late(true, false, "Claude Code", None, true, silent.clone());
    assert_eq!(shell, shell_words("Claude Code", None, true));
    assert!(shell.starts_with(SLOW_SHELL.trim_end_matches('.')), "{shell}");
    assert!(!shell.contains(silent.split('.').next().unwrap_or_default()), "{shell}");
    assert_ne!(shell, SLOW_SHELL, "the way to the Terminal is named for an agent that has one");
    assert_eq!(shell_words("An agent with no card", None, true), SLOW_SHELL, "and is not named for one that has none");
}

#[gpui_kit::test]
fn a_start_whose_shell_is_slow_and_whose_program_is_not_up_says_the_shells_words_after_the_wait_too(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, _handle, terminal, view) = starting(cx, "Claude Code");
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.set_slow_shell(cx);
            terminal.program_not_heard();
        });
        let shell = view.read(cx).silent_describe(cx).expect("a start has words under it");
        assert_ne!(shell, format!("{SLOW_SHELL} {SILENT}"), "the shell has not started the agent: {shell}");
        assert!(!shell.contains(SILENT.split('.').next().unwrap_or_default()), "{shell}");
        // The program says its first word: it was up, and it is the agent that is silent, as it was.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: None }], cx));
        assert_eq!(view.read(cx).silent_describe(cx), Some(format!("{SLOW_SHELL} {SILENT}")));
    });
}

#[gpui_kit::test]
fn a_start_whose_shell_was_slow_says_so_under_its_first_line_as_soon_as_it_is_known(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = starting(cx, "Claude Code");
    assert_eq!(cx.update(|cx| view.read(cx).silent_describe(cx)).as_deref(), Some(SILENT), "a shell that was not slow adds nothing");
    cx.update_window(handle, |_, window, cx| {
        let before = drawn_with_the_line(window, cx);
        assert!(!before.contains_key("chat-starting-silent"), "nothing more is said at first: {:?}", before.keys().collect::<Vec<_>>());
        let line = at(&before, "chat-starting");
        // The notes of the server say the shell was slow: the sentence stands under the first line at once, long before the wait for the agent is over.
        terminal.update(cx, |terminal, cx| terminal.set_slow_shell(cx));
        assert!(terminal.read(cx).slow_shell());
        assert_eq!(view.read(cx).silent_describe(cx), Some(format!("{SLOW_SHELL} {SILENT}")), "the sentence first, then what the agent's silence would say");
        let after = drawn(window, cx);
        let said = at(&after, "chat-starting-silent");
        assert_eq!(at(&after, "chat-starting"), line, "the first line is where it was");
        assert!(said.1 >= bottom(line) - 0.5, "the sentence stands under the first line: {said:?} {line:?}");
        assert!(said.3 > 0.0 && said.2 > 0.0 && said.0 >= line.0, "and has its room, in the column of the first: {said:?} {line:?}");
        if steady() {
            return;
        }
        // The wait for the agent's first word is over (Claude Code's card says 20 s): the same one line holds both, and nothing else is added under it.
        widgets::advance_clock(Duration::from_secs(25));
        let late = drawn(window, cx);
        assert!(late.contains_key("chat-starting-silent") && late.contains_key("chat-starting"), "{:?}", late.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_sentence_goes_with_the_agents_first_word_and_a_start_that_begins_again_has_none(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = starting(cx, "omp");
    cx.update_window(handle, |_, window, cx| {
        drawn_with_the_line(window, cx);
        terminal.update(cx, |terminal, cx| terminal.set_slow_shell(cx));
        assert!(drawn(window, cx).contains_key("chat-starting-silent"));
        // The agent is up: neither line is there, and nothing is told of its silence.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }], cx));
        let up = drawn(window, cx);
        assert!(!up.contains_key("chat-starting") && !up.contains_key("chat-starting-silent"), "{:?}", up.keys().collect::<Vec<_>>());
        assert_eq!(view.read(cx).silent_describe(cx), None);
        // A Thread begun again in the pane is a start of its own, with a shell that is up: it has no word of a slow one.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: false, session: None }], cx));
        assert!(!terminal.read(cx).slow_shell(), "the new start does not carry the old one's shell");
        let again = drawn_with_the_line(window, cx);
        assert!(again.contains_key("chat-starting") && !again.contains_key("chat-starting-silent"), "{:?}", again.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_first_install_of_an_adapter_is_its_own_wait_and_says_nothing_of_the_shell(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = starting(cx, "Claude Code");
    cx.update_window(handle, |_, window, cx| {
        drawn_with_the_line(window, cx);
        terminal.update(cx, |terminal, cx| {
            terminal.set_slow_shell(cx);
            terminal.hears(&[Event::Preparing { who: "Claude Code".into(), secs: 3 }], cx);
        });
        assert_eq!(view.read(cx).silent_describe(cx).as_deref(), Some(SILENT), "the shell is long past while the adapter is put on this computer");
        assert!(!drawn(window, cx).contains_key("chat-starting-silent"), "and no second line stands under the install's");
    })
    .unwrap();
}
