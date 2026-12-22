//! A hands-free call in a Thread that the person lent a window to by their Go, from the first words said before the client of its agent was offered the tool to what the call does when the client lists it,
//! over the real station of window control that the test makes in the place of the app's (`Isolated`: the real relay, server of the tools and adapter of the agent over stand-ins for the platform and the
//! agent's program). What the Thread says of itself is `ChatView::voice_facts_for`, by the lease and the offer of that station, and the words go through the message submit of the window: nothing is told to
//! the call or to the Thread but the way that the app tells it. The window does not tell this station each frame, so the test does (`up`, `agent_is`).
//!
//! Not real: the microphone, the voice, the agent's program, the window of the system and the socket of the command. No device, account, agent or platform other than this stand-in is covered.

use super::gear::ScratchConfig;
use super::joinflow::messages_told;
use super::screen_words::named;
use super::*;
use crate::screen::attended_ui as share;
use crate::testkit::screen::attended_host::Isolated;
use crate::voice::turns::{KeptWhy, Mode};

/// What the recognizer tells of the first phrase as it goes: the time since the person began, and the words so far.
const FIRST_AS_HEARD: [(u64, &str); 2] = [(200, "run the"), (700, WORDS)];
/// Long enough for the first phrase to be said and held: nothing goes in that time.
const HELD_BY: u64 = 9_000;
/// What the person says to end the call.
const HANG_UP: &str = "End the call.";

/// What the Thread says of itself to the call now: whether it is ready, whether it waits for the client to have the tool, and whether the window is lent to it under a yes.
fn look_of(s: &Scene, cx: &mut TestAppContext) -> (bool, bool, bool) {
    s.o.shell.read_with(cx, |shell, cx| {
        let look = shell.local().read(cx).voice_look(PANE, cx);
        (look.facts.ready, look.facts.awaits_tool, look.facts.lent_under.is_some())
    })
}

/// A call that began hands-free in a Thread that the person's Go lent a window to, whose first words were said before the client of its agent was offered the tool, and are held. The fields are in the
/// order that they are let go of: the window's lock goes before the one controller of the process, which was taken before it.
struct Held {
    _config: ScratchConfig,
    s: Scene,
    station: Isolated,
    thread: String,
    /// The instant that the words were held at.
    at: u64,
}

fn first_words_held(cx: &mut TestAppContext, with_the_right_to_work: bool) -> Held {
    let station = Isolated::new(PANE);
    let s = scene(cx, "Claude Code", true);
    let config = ScratchConfig::held();
    let thread = named(&s, cx, PANE);
    station.up(&thread);
    station.go(&thread);
    if with_the_right_to_work {
        station.press(share::Intent::Access(share::Reach::Work));
    }
    assert_eq!(look_of(&s, cx), (false, true, true), "the window is lent and the client has not the tool: the Thread is not ready for words, and says under which yes");
    s.begin(cx, true);
    assert_eq!((s.snapshot(cx).mode, s.phase(cx)), (Mode::HandsFree, Phase::Listening), "the call listens from its first moment");
    let at = s.speaks_free(cx, 500, &FIRST_AS_HEARD, WORDS, HELD_BY);
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((WORDS.to_string(), KeptWhy::NotSent(Refusal::NotReady))), "the first words are kept as words that did not go");
    assert!(spoken().is_empty() && messages_told().is_empty(), "no prompt went before the client had the tool: {:?}", spoken());
    Held { _config: config, s, station, thread, at }
}

#[gpui_kit::test]
fn first_words_said_before_the_client_has_the_tool_go_once_when_it_lists_it_and_the_call_ends_by_voice_with_no_further_send(cx: &mut TestAppContext) {
    let h = first_words_held(cx, false);
    let (s, station, at) = (&h.s, &h.station, h.at);

    // 1. A list that the server composed and could not write to the client is no list: the words still wait.
    let unwritten = station.asks_for_the_list();
    station.fails_to_write(&unwritten);
    s.beats_until(cx, at + 100, at + 700);
    assert_eq!(look_of(s, cx), (false, true, true), "the client was not given the tool");
    assert!(spoken().is_empty(), "nothing went for a list that was not written: {:?}", spoken());

    // 2. The client is given the list under the same yes: the words go by themselves, once.
    assert!(station.lists_the_tool(), "the tool is in the list while the window is lent");
    assert_eq!(look_of(s, cx), (true, false, true), "offered under the same yes: ready, nothing awaited");
    s.beats_until(cx, at + 800, at + 1_400);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the held words went once");
    assert_eq!(messages_told().len(), 1, "one message was told to the agent: {:?}", messages_told());
    s.line_says(cx, Outcome::Heard);
    s.at(cx, at + 1_500);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");

    // 3. The agent answers, the reply is said once, and the call listens again.
    s.a_turn(cx, Agent::Claude, WORDS, REPLY);
    s.at(cx, at + 1_800);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the reply of the agent, all of it, once");
    s.voice_ends(cx, at + 5_000);
    s.beats_until(cx, at + 5_100, at + 7_000);
    assert_eq!(s.phase(cx), Phase::Listening, "the microphone is open again for the person's turn");

    // 4. The person ends the call by voice: it is no message for the agent, and a list that is written after it sends nothing.
    let over = s.speaks_free(cx, at + 7_100, &[(200, "end the call")], HANG_UP, at + 19_000);
    assert_eq!(s.seat_is(cx), None, "the call is over");
    assert_eq!(spoken(), vec![WORDS.to_string()], "no further prompt went to the agent: {:?}", spoken());
    assert_eq!(messages_told().len(), 1, "one message in all: {:?}", messages_told());
    assert_eq!((s.stops_told(), s.answers_told()), (0, 0), "the agent was never stopped or answered by the call");
    assert!(station.lists_the_tool());
    s.beats_until(cx, over + 100, over + 400);
    assert_eq!(spoken().len(), 1, "a call that is over sends nothing");
}

#[gpui_kit::test]
fn the_right_to_work_taken_back_while_first_words_wait_leaves_them_for_the_persons_press_and_a_press_sends_once(cx: &mut TestAppContext) {
    let h = first_words_held(cx, true);
    let (s, station, at) = (&h.s, &h.station, h.at);

    // The person takes the right to work back: the lease that could work the window is replaced by one that cannot, and the client has not the tool under that.
    station.press(share::Intent::Access(share::Reach::Look));
    s.beats_until(cx, at + 100, at + 700);
    assert_eq!(look_of(s, cx), (false, true, true), "the client was not offered the tool under the lease that took the place of the one that worked");
    assert!(station.lists_the_tool());
    s.beats_until(cx, at + 800, at + 1_600);
    assert_eq!(look_of(s, cx), (true, false, true), "offered under the new lease");
    assert!(spoken().is_empty() && messages_told().is_empty(), "words said under the right to work do not go under the lease that took its place: {:?}", spoken());
    let kept = s.snapshot(cx).kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((WORDS.to_string(), KeptWhy::NotSent(Refusal::NotReady))), "they stay with the person");

    // The person's own press sends them, once.
    s.press(cx, at + 1_700, CallPanelEvent::Resend);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the press sent them once");
    s.press(cx, at + 1_800, CallPanelEvent::Resend);
    s.beats_until(cx, at + 1_900, at + 2_400);
    assert_eq!(spoken().len(), 1, "a second press sends nothing: nothing is kept any more");
}

/// The lease that the first words were said under ends by `ends` while they wait: a list that was composed under it is written after another Go, and the client lists the tool under the new yes. None of
/// that sends the held words; the person's press does, once.
fn the_lease_ends_while_first_words_wait(cx: &mut TestAppContext, ends: fn(&Isolated)) {
    let h = first_words_held(cx, false);
    let (s, station, thread, at) = (&h.s, &h.station, h.thread.as_str(), h.at);
    let late = station.asks_for_the_list();
    assert!(late.has_the_tool);

    ends(station);
    s.beats_until(cx, at + 100, at + 700);
    assert_eq!(look_of(s, cx), (true, false, false), "no window is lent: the Thread is ready and no yes is left to wait under");
    assert!(spoken().is_empty(), "the end of the lease did not send the words: {:?}", spoken());
    assert!(!station.lists_the_tool(), "no window is lent: the tool is in no list");

    // The person says Go again: a new yes. The list that was composed under the one that went is written late, and is no offer under this one.
    station.the_system_gives_the_access_back();
    station.go(thread);
    station.writes(&late);
    s.beats_until(cx, at + 800, at + 1_400);
    assert_eq!(look_of(s, cx), (false, true, true), "the late list did not offer the tool under the new yes");
    assert!(spoken().is_empty(), "a late list sent nothing: {:?}", spoken());

    // The client lists the tool under the new yes: the words were said under the yes that went, so they wait for the person.
    assert!(station.lists_the_tool());
    s.beats_until(cx, at + 1_500, at + 2_300);
    assert_eq!(look_of(s, cx), (true, false, true));
    assert!(spoken().is_empty() && messages_told().is_empty(), "words held under one yes do not go by themselves under another: {:?}", spoken());
    s.press(cx, at + 2_400, CallPanelEvent::Resend);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the person's press sent them once");
}

#[gpui_kit::test]
fn a_stop_and_another_go_while_first_words_wait_do_not_let_a_late_list_send_them(cx: &mut TestAppContext) {
    the_lease_ends_while_first_words_wait(cx, |station| station.stop());
}

#[gpui_kit::test]
fn the_system_taking_the_access_back_while_first_words_wait_does_not_let_a_late_list_send_them(cx: &mut TestAppContext) {
    the_lease_ends_while_first_words_wait(cx, Isolated::the_system_takes_the_access_back);
}

#[gpui_kit::test]
fn a_thread_that_became_another_agent_while_first_words_wait_is_never_sent_them_by_a_late_list(cx: &mut TestAppContext) {
    let h = first_words_held(cx, false);
    let (s, station, thread, at) = (&h.s, &h.station, h.thread.as_str(), h.at);
    let late = station.asks_for_the_list();

    // The Thread becomes another agent's: the call stands still, and the list that comes late, before the window has told the station, sends nothing.
    s.agent_says(cx, PANE, vec![Event::Reset, hello("Codex", 5000 + s.number)]);
    s.beats_until(cx, at + 100, at + 700);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "it stands still: {:?}", s.phase(cx));
    station.writes(&late);
    s.beats_until(cx, at + 800, at + 1_400);
    assert!(spoken().is_empty(), "a late list sent nothing: {:?}", spoken());

    // The window tells the station of the new agent: what was lent ends, and resuming the call does not carry the words over.
    station.agent_is(thread, "codex");
    assert!(!station.is_open(), "what was lent to the Thread ended with its task");
    s.press(cx, at + 1_500, CallPanelEvent::Resume);
    s.beats_until(cx, at + 1_600, at + 2_200);
    assert!(spoken().is_empty() && messages_told().is_empty(), "nothing was sent to the new agent: {:?}", spoken());
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "it is not carried over to the new agent: {:?}", s.phase(cx));
}
