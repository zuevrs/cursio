//! A hands-free call in a Thread that the person lent a window to by their Go, and the one order to press a button of that window said to it (`pressed.rs`), over the real station of window control that the test
//! makes in the place of the app's (`Isolated`) and a host that stands in the test for the press itself (`pressed::stand_in`): the order goes to the host once, for this Thread and under this yes, and never to the
//! agent; what the host comes to is said by the call and the call listens again; a press that the host does not answer in time, or that a stop gives up, is never claimed afterwards; and words that are not
//! exactly that one order go to the agent as before.
//!
//! Not real: the press of a button, the host's own proof of it, the microphone, the voice, the agent's program and the platform. No device, account, agent or platform other than these stand-ins is covered.

use super::gear::ScratchConfig;
use super::joinflow::messages_told;
use super::screen_words::named;
use super::super::pressed::stand_in;
use super::*;
use crate::screen::attended_ui as share;
use crate::testkit::screen::attended_host::Isolated;
use crate::voice::turns::Mode;

/// Long enough for an order to be said, to go, and for what came of it to be said.
const SAID_BY: u64 = 9_000;

/// The yes that the window is lent to the Thread under now.
fn lent_under(s: &Scene, cx: &mut TestAppContext) -> Option<String> {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_look(PANE, cx).facts.lent_under)
}

/// A hands-free call in a Thread whose window is lent under a yes with the right to work, and whose client has the tool. The fields are in the order that they are let go of: the window's lock goes before the
/// one controller of the process, which was taken before it.
struct Lent {
    _config: ScratchConfig,
    s: Scene,
    _station: Isolated,
    thread: String,
}

fn lent_call(cx: &mut TestAppContext) -> Lent {
    let station = Isolated::new(PANE);
    let s = scene(cx, "Claude Code", true);
    let config = ScratchConfig::held();
    let thread = named(&s, cx, PANE);
    station.up(&thread);
    station.go(&thread);
    station.press(share::Intent::Access(share::Reach::Work));
    assert!(station.lists_the_tool(), "the client has the tool while the window is lent");
    assert!(lent_under(&s, cx).is_some(), "the window is lent under a yes");
    s.begin(cx, true);
    assert_eq!((s.snapshot(cx).mode, s.phase(cx)), (Mode::HandsFree, Phase::Listening), "the call listens from its first moment");
    Lent { _config: config, s, _station: station, thread }
}

/// The person speaks to a call that listens, from `from` on, as `speaks_free` has it, until the voice is asked to say something (or `until`). The instant it stopped at.
fn speaks_until_the_voice_answers(s: &Scene, cx: &mut TestAppContext, from: u64, pieces: &[(u64, &str)], last: &str, until: u64) -> u64 {
    let Some(capture) = s.mic.borrow().opened.last().copied() else { return from };
    let before = s.heard_aloud().len();
    let (mut told, mut given, mut at) = (0, false, from);
    while at <= until {
        while told < pieces.len() && from + pieces[told].0 <= at {
            s.hears(pieces[told].1);
            told += 1;
        }
        s.at(cx, at);
        if !given && s.mic.borrow().stopped.contains(&capture) {
            given = true;
            s.said(last);
        }
        if s.heard_aloud().len() > before {
            return at;
        }
        at += 100;
    }
    at
}

/// The person says the one order to press the button Save to a call that listens, and the host answers `answer`: the order goes to the host and not to the agent, the call says `told` once, and listens again.
fn the_order_is_said(cx: &mut TestAppContext, answer: Option<bool>, told: &str) {
    let host = stand_in::says(answer);
    let h = lent_call(cx);
    let s = &h.s;
    let mark = lent_under(s, cx).expect("the window is lent under a yes");
    let at = speaks_until_the_voice_answers(s, cx, 500, &[(200, "press button"), (700, "press button save")], "Press button Save.", SAID_BY);
    assert_eq!(host.asked(), vec![(h.thread.clone(), mark, "Save".to_string())], "the host was asked once, for this Thread and under this yes");
    assert!(spoken().is_empty() && messages_told().is_empty(), "the order went to no agent: {:?}", spoken());
    assert_eq!(s.heard_aloud(), vec![told.to_string()], "what the host came to is said, once");
    assert_eq!((s.stops_told(), s.answers_told()), (0, 0), "the agent was never stopped or answered by the call");

    // The voice is done, and the call listens again, as after any answer; nothing is asked of the host again.
    s.voice_ends(cx, at + 1_000);
    s.beats_until(cx, at + 1_100, at + 3_000);
    assert_eq!(s.phase(cx), Phase::Listening, "the microphone is open again for the person's next words");
    assert_eq!(host.asked().len(), 1, "the host is never asked again");
    assert!(spoken().is_empty(), "nothing went to the agent afterwards: {:?}", spoken());
}

#[gpui_kit::test]
fn the_order_to_press_a_button_goes_to_the_host_once_and_a_press_that_was_made_is_said_and_the_call_listens_again(cx: &mut TestAppContext) {
    the_order_is_said(cx, Some(true), "Clicked Save");
}

#[gpui_kit::test]
fn a_press_that_the_host_refused_is_said_as_not_made_and_is_never_sent_to_the_agent_instead(cx: &mut TestAppContext) {
    the_order_is_said(cx, Some(false), "Not clicked: Save");
}

#[gpui_kit::test]
fn a_press_that_the_host_could_not_prove_is_said_as_not_confirmed_and_is_never_sent_again(cx: &mut TestAppContext) {
    the_order_is_said(cx, None, "Not confirmed: Save");
}

#[gpui_kit::test]
fn a_press_that_the_host_does_not_answer_is_told_as_not_confirmed_and_given_up_and_a_late_answer_says_nothing(cx: &mut TestAppContext) {
    let host = stand_in::says(Some(true));
    host.slow();
    let h = lent_call(cx);
    let s = &h.s;
    // The window waits twenty seconds for the host, and the call says it at once after them.
    let at = speaks_until_the_voice_answers(s, cx, 500, &[(200, "press button"), (700, "press button save")], "Press button Save.", 30_000);
    assert!(at > 20_000, "the call said nothing of the press before the window had waited for the host: {at}");
    assert_eq!(host.asked().len(), 1, "the host was asked once");
    assert_eq!(host.given_up(), vec![true], "and was told to stop by the flag of the press");
    assert_eq!(s.heard_aloud(), vec!["Not confirmed: Save".to_string()], "what is said is that it is not confirmed, once, and not that it was clicked");
    // The host comes to its answer after all: the press was given up, so nothing more is said or sent.
    host.answers();
    s.at(cx, at + 200);
    s.at(cx, at + 300);
    assert_eq!(s.heard_aloud(), vec!["Not confirmed: Save".to_string()], "a late answer says nothing: nothing is claimed after what was said");
    assert_eq!(host.asked().len(), 1, "the host is never asked again");
    assert!(spoken().is_empty() && messages_told().is_empty(), "nothing went to the agent: {:?}", spoken());
}

#[gpui_kit::test]
fn a_stop_gives_up_the_press_that_the_host_has_not_answered_and_a_late_answer_says_nothing(cx: &mut TestAppContext) {
    let host = stand_in::says(Some(true));
    host.slow();
    let h = lent_call(cx);
    let s = &h.s;
    let at = speaks_until_the_voice_answers(s, cx, 500, &[(200, "press button"), (700, "press button save")], "Press button Save.", 4_000);
    assert_eq!(host.asked().len(), 1, "the host was asked once");
    assert_eq!(host.given_up(), vec![false], "the press stands while nothing stops it");
    assert_eq!(s.phase(cx), Phase::Waiting, "the call waits for what the host comes to");
    s.press(cx, at + 100, CallPanelEvent::StopSpeaking);
    assert_eq!(host.given_up(), vec![true], "the stop gave the press up: the host is told by the flag");
    // The host comes to its answer after all, and the call says nothing of it and sends nothing.
    host.answers();
    s.beats_until(cx, at + 200, at + 1_500);
    assert!(s.heard_aloud().is_empty(), "nothing is said of a press that was given up: {:?}", s.heard_aloud());
    assert!(spoken().is_empty() && messages_told().is_empty(), "nothing went to the agent: {:?}", spoken());
    assert_eq!((s.stops_told(), s.answers_told()), (0, 0), "the agent was never stopped or answered by the call");
    assert_eq!(s.phase(cx), Phase::Listening, "the call listens again for the person's next words");
}

#[gpui_kit::test]
fn words_that_are_not_exactly_the_one_order_go_to_the_agent_and_the_host_is_not_asked(cx: &mut TestAppContext) {
    let host = stand_in::says(Some(true));
    let h = lent_call(cx);
    let said = "Press button Save and close the window.";
    h.s.speaks_free(cx, 500, &[(200, "press button save"), (700, "press button save and close the window")], said, SAID_BY);
    assert_eq!(spoken(), vec![said.to_string()], "they went to the agent, as any words do: {:?}", spoken());
    assert!(host.asked().is_empty(), "the host was asked for nothing: {:?}", host.asked());
}

#[test]
fn the_confirmation_uses_the_call_language_even_with_an_english_window() {
    for outcome in [Some(true), Some(false), None] {
        let en = super::super::pressed::words("en-US", "Save", outcome);
        let ru = super::super::pressed::words("ru-RU", "Save", outcome);
        assert!(ru.contains("Save") && en.contains("Save"));
        assert_ne!(en, ru);
        assert_eq!(en, super::super::pressed::words("en", "Save", outcome));
    }
}

#[gpui_kit::test]
fn a_spoken_button_result_heard_back_is_skipped_before_the_next_command_without_resume(cx: &mut TestAppContext) {
    let host = stand_in::says(Some(true));
    let h = lent_call(cx);
    let s = &h.s;
    let mark = lent_under(s, cx).unwrap();
    let first = speaks_until_the_voice_answers(s, cx, 500, &[(200, "press button"), (700, "press button save")], "Press button Save.", SAID_BY);
    let saved = super::super::pressed::words("en", "Save", Some(true));
    assert_eq!(s.heard_aloud(), [saved.clone()]);
    s.voice_ends(cx, first + 1000);
    s.beats_until(cx, first + 1100, first + 2000);
    assert_eq!(s.phase(cx), Phase::Listening);
    s.speaks_free(cx, first + 2100, &[(200, &saved)], &saved, first + 6200);
    assert!(spoken().is_empty() && messages_told().is_empty());
    assert_eq!(s.phase(cx), Phase::Listening);
    let next = speaks_until_the_voice_answers(s, cx, first + 6300, &[(200, "press button"), (700, "press button open")], "Press button Open.", first + 15000);
    assert_eq!(host.asked(), vec![(h.thread.clone(), mark.clone(), "Save".to_string()), (h.thread.clone(), mark, "Open".to_string())]);
    assert_eq!(s.heard_aloud(), [saved, super::super::pressed::words("en", "Open", Some(true))]);
    s.voice_ends(cx, next + 1000);
    s.beats_until(cx, next + 1100, next + 2000);
    assert_eq!(s.phase(cx), Phase::Listening);
    assert!(spoken().is_empty() && messages_told().is_empty());
}
