//! A start that the engine gave up on for taking too long (`build240`, his A710): the Thread says ONE sentence of its own, `Claude Code did not start in time`,
//! as the title of the card of a Thread that was asked for a session and as the line of the band of one that was not, with the buttons that those always had and
//! what the agent itself printed behind `Details`. What the engine guessed of the cause (a slow network, a question about the protocol) is not in the Thread: it
//! stays on the screen of the Terminal, where it was said. The notes are strings; no agent is run.

use super::*;
use super::window_tests::{room_of, spots};
use crate::chat::Event;
use gpui_kit::TestAppContext;

const ID: &str = "00000000-0000-4000-8000-00000000d240";
const FIRST: &str = "the agent did not answer when Cursio started it; the first it printed was: npm WARN something";
const SILENT: &str = "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?";
const LAUNCHER: &str = "`npx` did not start the agent in 2m: a slow or missing network is the usual cause. It asks the npm registry when it starts and downloads a new release first. Try again starts it once more.";
// The words of a start whose card says that it is long and whose program was still there (`Engine::slow_start_words`): one with a line that the agent last printed, one that was getting itself ready, one that printed nothing.
const SLOW_LAST: &str = "the agent did not answer when Cursio started it, after 2m: its first start can take minutes, a later one is quick, and it had not finished; the last it printed was: loading the runtime";
const SLOW_READY: &str = "the agent did not answer when Cursio started it, after 15m: it was still getting itself ready, and starting it again picks up where it stopped; the last it printed was: hermes: preparing dependencies";
const SLOW_QUIET: &str = "the agent did not answer when Cursio started it, after 2m: its first start can take minutes, a later one is quick, and it had printed nothing";

#[test]
fn the_ways_the_engine_gives_up_on_a_start_are_one_sentence_that_names_no_cause() {
    for said in [FIRST, SILENT, LAUNCHER, SLOW_LAST, SLOW_READY, SLOW_QUIET] {
        assert!(is_start_timeout(said), "{said}");
        let plain = plain_error(said);
        assert_eq!(plain.line, words::DID_NOT_START, "{said}");
        assert_eq!(plain.action, Some(Action::TryAgain), "{said}");
        assert!(!plain.line.to_ascii_lowercase().contains("network") && !plain.line.contains("protocol"), "no cause is guessed: {}", plain.line);
    }
    assert_eq!(plain_error(FIRST).details, "npm WARN something", "only what the agent printed is behind Details");
    for said in [SILENT, LAUNCHER, SLOW_QUIET] {
        assert_eq!(plain_error(said).details, "", "{said}: the engine's own words are not words of the agent's");
    }
    // The words of a slow start carry the LAST line that the agent printed, and that line is the agent's own: it is behind Details as the first is for every other start, and the engine's own sentence (what it was doing, and that
    // another start is quick) stays on the screen of the Terminal, where it was said.
    assert_eq!(plain_error(SLOW_LAST).details, "loading the runtime");
    assert_eq!(plain_error(SLOW_READY).details, "hermes: preparing dependencies");
}

#[test]
fn other_words_are_not_taken_for_a_start_that_was_given_up_on() {
    for said in [
        "the agent ended (exit code 1)",
        "no session: Resource not found",
        "the agent said nothing for 30s after it was asked for a session",
        "signing in failed: no sign of it",
        "Rate limit reached",
        "",
    ] {
        assert!(!is_start_timeout(said), "{said:?}");
    }
}

#[test]
fn a_session_that_the_agent_never_answered_is_told_as_that_and_not_as_a_stop_with_an_error() {
    use super::errors_form::say;
    for said in ["the agent said nothing for 2m after it was asked for a session", "the agent said nothing for 30s after it was asked for a session"] {
        assert!(is_session_timeout(said), "{said}");
        assert!(!is_start_timeout(said), "{said}: the program was there and spoke, so it is no start that was given up on");
        let plain = plain_error(said);
        assert_eq!(plain.line, tr!(say::NO_ANSWER), "{said}");
        assert_ne!(plain.line, tr!(say::STOPPED), "{said}: the agent did not stop");
        assert_eq!(plain.action, Some(Action::TryAgain), "{said}");
    }
    for said in ["the agent said nothing for 2m after it was asked to stop", "the agent ended (exit code 1)", "no session: Resource not found", ""] {
        assert!(!is_session_timeout(said), "{said:?}");
    }
}

#[test]
fn the_sentence_names_the_agent_where_it_is_known() {
    assert_eq!(did_not_start_line("Claude Code"), "Claude Code did not start in time");
    assert_eq!(did_not_start_line("  omp "), "omp did not start in time");
    assert_eq!(did_not_start_line(""), "The agent did not start in time");
    assert_eq!(reason_line("Codex", FIRST), "Codex did not start in time", "the card's reason names the agent as a session that is gone does");
}

/// A Thread whose start was given up on: it says so, and the program prints two lines after it.
fn gave_up(session: Option<&str>) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: session.map(str::to_string) },
        Event::Note { text: FIRST.into(), bad: true },
        Event::Note { text: "npm WARN something\nnpm WARN another".into(), bad: false },
        Event::Over,
    ]
}

#[gpui_kit::test]
fn the_card_of_a_session_that_did_not_come_in_time_says_so_in_its_title_with_the_agents_words_behind_details(cx: &mut TestAppContext) {
    let room = room_of(cx, true, gave_up(Some(ID)));
    let seen = spots(cx, room.handle);
    for name in ["chat-state-card", "chat-state-title", "chat-state-retry", "chat-state-terminal", "chat-state-details"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    assert!(!seen.contains_key("chat-state-reason"), "the title says it, and no second line says it again: {seen:?}");
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), "failed: Claude Code did not start in time [2 lines]"));
}

#[gpui_kit::test]
fn a_new_thread_that_did_not_come_in_time_is_a_band_that_says_so_and_offers_to_try_again(cx: &mut TestAppContext) {
    let room = room_of(cx, true, gave_up(None));
    let seen = spots(cx, room.handle);
    for name in ["chat-ended", "chat-ended-line", "chat-ended-resume", "chat-ended-terminal", "chat-ended-details"] {
        assert!(seen.contains_key(name), "{name} is not drawn: {seen:?}");
    }
    cx.update(|cx| assert_eq!(room.states.read(cx).line(cx), "ended: Claude Code did not start in time"));
}

#[gpui_kit::test]
fn a_session_that_failed_for_another_reason_keeps_its_old_title_and_reason(cx: &mut TestAppContext) {
    let told = vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some(ID.into()) },
        Event::Note { text: "no session: no such session".into(), bad: true },
        Event::Over,
    ];
    let room = room_of(cx, true, told);
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-reason") && seen.contains_key("chat-state-title"), "{seen:?}");
    // Mended to the new fact: the title of the card names the agent.
    cx.update(|cx| assert!(room.states.read(cx).line(cx).starts_with("failed: Claude Code did not open this Thread: Claude Code no longer has the earlier messages")));
}
