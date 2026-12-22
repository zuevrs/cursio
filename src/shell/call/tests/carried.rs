//! A conversation that listens by itself is carried over the person's own press of "Switch to" (`shell/call/carried.rs`): the window leaves the front while the app of the shared window is brought to it, and
//! the call goes on where the person is, with the strip over that app lit, the next command heard there and the answer said once, for as long as everything that it stands on holds. The first thing that
//! stops holding ends it for good, and nothing brings it back by itself: not the strip, not the app, not time. A call that does not listen by itself, one that stood still before the press, one that the
//! person paused, and a press that was made before the call began carry nothing, and sharing a window begins no conversation. The share, the strip and the app are the test's own, and the microphone and the
//! voice are stand-ins: no screen, app, device or real Mac is touched, and the timing of a real window that loses and gains the keyboard is not tried here.

use super::handed::{Away, lit, order_at_work, press_the_strip, thread_of};
use super::*;
use crate::screen::attended_host::bridge::Stage;
use crate::screen::attended_ui as share;

/// What the person says in the other app.
const NEXT: &str = "open the second note";

/// The share of a window of Notes that `thread` holds, going on, with the strip up and nothing pressed: the app of the window was not asked for.
fn shared(thread: &str) {
    crate::testkit::screen::attended_ui::reset();
    share::with(|strip| {
        let recipient = share::Recipient { agent: "Codex".to_string(), computer: None };
        let window = share::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
        strip.choose(thread, recipient, window, share::Asked::Person).expect("a window may be chosen");
        strip.intend(share::Intent::Share).expect("the share asks");
        strip.apply(share::Event::Granted { frame: None });
        strip.strip_is(true);
    });
}

/// The share that the Thread held is over and it holds another, of the window `id` of `app`: the strip is up, the app has the keyboard and the microphone is lit, so that all that the carrying asks
/// of a share is there but the window that it began with.
fn another_share(thread: &str, id: u32, app: &str) {
    share::with(|strip| {
        strip.apply(share::Event::Ended(share::EndWhy::WindowGone));
        strip.dismiss();
        let recipient = share::Recipient { agent: "Codex".to_string(), computer: None };
        let window = share::Scope::Window { id, app: app.to_string(), title: app.to_string() };
        strip.choose(thread, recipient, window, share::Asked::Person).expect("a window may be chosen");
        strip.intend(share::Intent::Share).expect("the share asks");
        strip.apply(share::Event::Granted { frame: None });
        strip.apply(share::Event::Handed(true));
        strip.apply(share::Event::Listening(true));
        strip.strip_is(true);
    });
}

/// The person's press of "Switch to": the app of the window is asked to come in front, and has not answered yet.
fn switch_to() {
    assert_eq!(share::with(|strip| strip.intend(share::Intent::Front)), Some(share::Request::Front), "the press of Switch to is taken");
}

/// The app of the window says that it has the keyboard.
fn the_app_has_the_keyboard() {
    share::with(|strip| strip.apply(share::Event::Handed(true)));
}

/// A hands-free call to Codex that listens from its first moment, in Cursio, in the Thread that holds a share of a window: nothing was pressed. The scene and the name of the Thread.
fn listening(cx: &mut TestAppContext) -> (Scene, String) {
    crate::testkit::screen::attended_ui::reset();
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    assert_eq!(s.phase(cx), Phase::Listening, "a call that is hands-free listens from its first moment");
    let thread = thread_of(&s, cx);
    shared(&thread);
    s.at(cx, 100);
    assert_eq!((s.phase(cx), lit()), (Phase::Listening, false), "sharing a window changes nothing for a call that is in Cursio, and lights nothing");
    (s, thread)
}

/// The person presses "Switch to" in a call that listens: the window leaves the front while the app is brought to it, and the app has not said anything yet. The beat that follows is the first look that
/// finds the person elsewhere.
fn pressed(cx: &mut TestAppContext) -> (Scene, String, Away) {
    let (s, thread) = listening(cx);
    switch_to();
    let away = Away::new();
    s.at(cx, 1_000);
    assert_eq!(s.phase(cx), Phase::Listening, "the call did not stand still for the press");
    assert!(lit(), "the strip over the app says that it listens");
    (s, thread, away)
}

/// The same, and the app has the keyboard.
fn carried_call(cx: &mut TestAppContext) -> (Scene, String, Away) {
    let (s, thread, away) = pressed(cx);
    the_app_has_the_keyboard();
    s.at(cx, 1_200);
    assert_eq!((s.phase(cx), lit()), (Phase::Listening, true), "an app that has the keyboard is what the carrying stands on");
    (s, thread, away)
}

/// What the person finds once `end` has stopped one thing that the carrying stands on (`from` is when the last beat was): the call is where it is when the person is elsewhere (`still`), the strip is dark,
/// the microphone that was open was let go of, and nothing brings any of it back by itself. The strip may be in sight again, the app may have the keyboard once more and time may pass, and nobody opens a
/// microphone.
fn stands_still_after(s: &Scene, cx: &mut TestAppContext, thread: &str, how: &str, still: Phase, from: u64, end: impl FnOnce(&Scene, &mut TestAppContext, &str)) {
    let (id, opened) = (s.mic.borrow().last(), s.mic.borrow().opened.len());
    end(s, cx, thread);
    s.at(cx, from + 100);
    s.at(cx, from + 200);
    assert_eq!(s.phase(cx), still, "{how}: the call is where the person is");
    assert!(!lit(), "{how}: the strip is dark");
    assert!(s.mic.borrow().cancelled.contains(&id), "{how}: the microphone was let go of");
    share::with(|strip| {
        strip.strip_is(true);
        strip.apply(share::Event::Handed(true));
    });
    s.at(cx, from + 2_000);
    s.at(cx, from + 60_000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), lit()), (still, opened, false), "{how}: nothing listens again by itself");
}

/// A call that is carried over the person's press, and `end` of one thing that it stands on.
fn ends_with(cx: &mut TestAppContext, how: &str, still: Phase, end: impl FnOnce(&Scene, &mut TestAppContext, &str)) {
    let (s, thread, _away) = carried_call(cx);
    stands_still_after(&s, cx, &thread, how, still, 1_200, end);
}

// ---- the call goes on --------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_hands_free_call_that_listens_goes_on_over_the_persons_switch_to_hears_the_next_command_there_and_says_its_answer_once(cx: &mut TestAppContext) {
    let (s, _) = listening(cx);
    let (id, opened) = (s.mic.borrow().last(), s.mic.borrow().opened.len());

    // 1. The person presses "Switch to": the window leaves the front while the app is brought to it, and at that very look the call is where the person goes. It is the microphone that was open, never shut
    // and opened again, and the strip over the app says that it listens.
    switch_to();
    let _away = Away::new();
    s.at(cx, 1_000);
    assert_eq!(s.phase(cx), Phase::Listening, "the call did not stand still for the press");
    assert!(lit(), "the strip says that it listens");
    assert_eq!((s.mic.borrow().opened.len(), s.mic.borrow().cancelled.contains(&id)), (opened, false), "it is the same microphone, and it was never let go of");

    // 2. The app has the keyboard: nothing changes.
    the_app_has_the_keyboard();
    s.at(cx, 1_200);
    assert_eq!((s.phase(cx), lit()), (Phase::Listening, true));

    // 3. The next command is said there: it goes to the Thread once, and no dictation of the Thread's own is begun beside the call.
    let went = s.speaks_free(cx, 2_000, &[(200, NEXT)], NEXT, 14_000);
    assert_eq!(spoken(), vec![NEXT.to_string()], "what was said in the other app went to the Thread, once");
    assert!(s.o.shell.read_with(cx, |shell, _| !shell.voice.has_the_microphone()), "and no dictation was begun beside the call");
    assert!(lit(), "the strip still says that it listens");

    // 4. The Thread takes the words and the agent answers: the answer is said once, all of it, with the microphone shut while it is said, and the call listens after it as it always does.
    s.line_says(cx, Outcome::Heard);
    s.at(cx, went + 200);
    s.a_turn(cx, Agent::Codex, NEXT, REPLY);
    s.at(cx, went + 600);
    assert_eq!(s.phase(cx), Phase::Speaking);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the answer of the agent is said once, all of it");
    assert_eq!(s.mic.borrow().opened.len(), opened, "the microphone is shut while the voice speaks");
    s.voice_ends(cx, went + 4_000);
    s.at(cx, went + 4_900);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), lit()), (Phase::Listening, opened + 1, true), "the call listens after its answer, from where the person is");
    assert_eq!((s.heard_aloud().len(), spoken().len(), s.stops_told()), (1, 1, 0), "one answer was said, one message went, and the agent was never told to stop");
}

#[gpui_kit::test]
fn an_order_that_the_agent_has_is_not_sent_again_over_the_switch_to_and_its_answer_is_said_there_once_and_listened_after(cx: &mut TestAppContext) {
    let (s, thread) = order_at_work(cx);
    shared(&thread);
    s.at(cx, 5_300);
    let opened = s.mic.borrow().opened.len();

    // The call waits for the answer where the person goes: the order is not sent again, the agent is not told to stop, and no words are kept for the person to settle.
    switch_to();
    let _away = Away::new();
    s.at(cx, 5_400);
    the_app_has_the_keyboard();
    s.at(cx, 5_500);
    assert_eq!((s.phase(cx), lit()), (Phase::Waiting, true), "the call waits for the answer where the person is, and says so");
    assert_eq!((spoken(), s.stops_told()), (vec![WORDS.to_string()], 0), "the order went once and nothing stopped the agent");
    assert!(s.snapshot(cx).kept.is_none(), "an order that the agent has is no words that did not go");

    // The answer comes there: it is said once, all of it, with the microphone shut while it is said, and the call listens after it.
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5_700);
    assert_eq!(s.phase(cx), Phase::Speaking);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the answer is said once, all of it");
    assert!(!s.snapshot(cx).reply_held, "and it is not put aside");
    assert_eq!(s.mic.borrow().opened.len(), opened, "the microphone is shut while the voice speaks");
    s.voice_ends(cx, 9_000);
    s.at(cx, 9_900);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), lit()), (Phase::Listening, opened + 1, true), "it listens after the answer");
    assert_eq!((s.heard_aloud().len(), spoken().len()), (1, 1), "nothing was said again or sent again");
}

// ---- the first thing that stops holding ends it for good ---------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_strip_that_is_gone_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "a strip that is gone", Phase::Paused(Pause::Inactive), |_, _, _| share::with(|strip| strip.strip_is(false)));
}

#[gpui_kit::test]
fn a_microphone_that_the_person_turned_off_on_the_strip_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "the lit microphone turned off", Phase::Paused(Pause::Inactive), |_, _, _| {
        share::with(|strip| strip.intend(share::Intent::Listen(false)));
    });
}

#[gpui_kit::test]
fn an_app_that_has_not_the_keyboard_any_more_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "an app that is not in front any more", Phase::Paused(Pause::Inactive), |_, _, _| share::with(|strip| strip.apply(share::Event::Handed(false))));
}

#[gpui_kit::test]
fn a_share_that_the_person_stopped_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "a share that is over", Phase::Paused(Pause::Inactive), |_, _, _| {
        share::with(|strip| strip.intend(share::Intent::Stop));
    });
}

#[gpui_kit::test]
fn a_lease_that_is_lost_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "a lease that is lost", Phase::Paused(Pause::Inactive), |_, _, _| {
        share::with(|strip| strip.apply(share::Event::Ended(share::EndWhy::Lost("the window is not lent any more".to_string()))));
    });
}

#[gpui_kit::test]
fn a_share_of_another_window_of_the_app_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "another window of the same app", Phase::Paused(Pause::Inactive), |_, _, thread| another_share(thread, 8, "Notes"));
}

#[gpui_kit::test]
fn a_share_of_a_window_of_another_app_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "a window of another app", Phase::Paused(Pause::Inactive), |_, _, thread| another_share(thread, 7, "Mail"));
}

#[gpui_kit::test]
fn a_thread_that_the_person_leaves_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "another Thread in front", Phase::Paused(Pause::Inactive), |s, cx, _| {
        s.thread(cx, OTHER);
        s.go_to(cx, OTHER);
    });
}

#[gpui_kit::test]
fn a_pause_of_the_persons_own_ends_the_carrying_and_stays_theirs(cx: &mut TestAppContext) {
    ends_with(cx, "the person's pause", Phase::Paused(Pause::Person), |s, cx, _| s.press(cx, 1_250, CallPanelEvent::Pause));
}

#[gpui_kit::test]
fn the_persons_stop_of_the_listening_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "the person's stop", Phase::Idle, |s, cx, _| s.press(cx, 1_250, CallPanelEvent::StopListening));
}

#[gpui_kit::test]
fn a_permission_that_is_taken_away_ends_the_carrying_and_is_not_given_back_by_itself(cx: &mut TestAppContext) {
    ends_with(cx, "a lost permission", Phase::Paused(Pause::Permission), |s, _, _| {
        s.mic.borrow_mut().events.push(MicEvent::Access(Err("Microphone access is off in System Settings".into())));
    });
}

#[gpui_kit::test]
fn a_microphone_that_is_lost_ends_the_carrying(cx: &mut TestAppContext) {
    ends_with(cx, "a lost microphone", Phase::Paused(Pause::Device), |s, _, _| {
        let id = s.mic.borrow().last();
        s.mic.borrow_mut().events.push(MicEvent::Lost(id, "the headset was unplugged".into()));
    });
}

#[gpui_kit::test]
fn a_press_that_the_app_turned_away_ends_the_carrying(cx: &mut TestAppContext) {
    let (s, thread, _away) = pressed(cx);
    stands_still_after(&s, cx, &thread, "a press that was turned away", Phase::Paused(Pause::Inactive), 1_000, |_, _, _| {
        share::with(|strip| strip.apply(share::Event::Turned(share::Turned::Front("The window did not come in front".to_string()))));
    });
}

#[gpui_kit::test]
fn an_app_that_does_not_answer_is_waited_for_a_moment_and_not_for_ever(cx: &mut TestAppContext) {
    let (s, thread, _away) = pressed(cx);
    s.at(cx, 3_500);
    assert_eq!((s.phase(cx), lit()), (Phase::Listening, true), "the app is given a moment to say that it has the keyboard");
    // The press was made at 1.0 s: at 4.1 s the app has not answered for more than the moment that it is given.
    stands_still_after(&s, cx, &thread, "an app that never answered", Phase::Paused(Pause::Inactive), 4_000, |_, _, _| {});
}

#[gpui_kit::test]
fn the_end_of_the_call_leaves_nothing_lit_and_nothing_open(cx: &mut TestAppContext) {
    let (s, _thread, _away) = carried_call(cx);
    let (id, opened) = (s.mic.borrow().last(), s.mic.borrow().opened.len());
    s.press(cx, 1_300, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the call is over");
    assert!(!lit(), "the strip is dark with it");
    assert!(s.mic.borrow().cancelled.contains(&id), "the microphone was let go of");
    s.at(cx, 2_000);
    s.at(cx, 60_000);
    assert_eq!((s.mic.borrow().opened.len(), lit()), (opened, false), "nothing is listened to or lit again");
}

#[gpui_kit::test]
fn a_call_that_the_person_turned_off_on_the_strip_listens_again_only_at_their_next_press_of_the_microphone(cx: &mut TestAppContext) {
    let (s, thread, _away) = carried_call(cx);
    let opened = s.mic.borrow().opened.len();
    share::with(|strip| strip.intend(share::Intent::Listen(false)));
    s.at(cx, 1_300);
    s.at(cx, 1_400);
    assert_eq!((s.phase(cx), lit()), (Phase::Paused(Pause::Inactive), false), "the call stands still where the person is");
    s.at(cx, 30_000);
    assert_eq!(s.mic.borrow().opened.len(), opened, "nothing opens it again by itself");

    // Their next press of the microphone is the yes, as it is where nothing carried the call: it listens, for as long as the hand-over and the strip stand.
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 30_100);
    assert_eq!(press.stage(), Stage::Open);
    assert!(lit(), "the strip says that it listens");
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, opened + 1), "the call listens, with one microphone of its own");
}

#[gpui_kit::test]
fn the_person_back_in_cursio_ends_the_carrying_with_no_pause_and_a_later_leave_of_the_window_stands_the_call_still(cx: &mut TestAppContext) {
    let (s, _thread, away) = carried_call(cx);
    let id = s.mic.borrow().last();
    drop(away);
    s.at(cx, 1_400);
    assert_eq!(s.phase(cx), Phase::Listening, "in Cursio the call goes on as it always does");
    assert!(!lit(), "and the strip says nothing of a call that the person has in front of them");
    assert!(!s.mic.borrow().cancelled.contains(&id), "its microphone was never let go of");

    // Leaving the window by any way but "Switch to" stands it still, as it always did.
    let _away = Away::new();
    s.at(cx, 1_600);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert!(s.mic.borrow().cancelled.contains(&id), "and lets go of the microphone");
}

// ---- nothing is carried that the person did not begin and press for ----------------------------------------------------------------------------

#[gpui_kit::test]
fn sharing_a_window_and_pressing_switch_to_begin_no_conversation_and_open_no_microphone(cx: &mut TestAppContext) {
    crate::testkit::screen::attended_ui::reset();
    let s = scene(cx, "Codex", true);
    let thread = thread_of(&s, cx);
    shared(&thread);
    switch_to();
    let _away = Away::new();
    s.at(cx, 1_000);
    the_app_has_the_keyboard();
    s.at(cx, 60_000);
    assert_eq!(s.seat_is(cx), None, "no conversation was begun");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "no microphone was opened or asked for");
    assert!(!lit(), "and the strip says nothing of a conversation");
}

#[gpui_kit::test]
fn a_window_that_leaves_the_front_with_no_press_of_switch_to_stands_the_call_still_though_a_window_is_shared(cx: &mut TestAppContext) {
    let (s, _) = listening(cx);
    let opened = s.mic.borrow().opened.len();
    let _away = Away::new();
    s.at(cx, 1_000);
    assert_eq!((s.phase(cx), lit()), (Phase::Paused(Pause::Inactive), false), "the share is no hand-over: the call stands still as it always did");
    // The app having the keyboard is no press of the person's either.
    the_app_has_the_keyboard();
    s.at(cx, 60_000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), lit()), (Phase::Paused(Pause::Inactive), opened, false));
}

#[gpui_kit::test]
fn a_call_that_the_person_paused_is_not_carried_by_a_press_of_switch_to(cx: &mut TestAppContext) {
    let (s, _) = listening(cx);
    s.press(cx, 500, CallPanelEvent::Pause);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person));
    let opened = s.mic.borrow().opened.len();
    switch_to();
    let _away = Away::new();
    s.at(cx, 1_000);
    the_app_has_the_keyboard();
    s.at(cx, 60_000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), lit()), (Phase::Paused(Pause::Person), opened, false), "their pause is theirs until they go on");
}

#[gpui_kit::test]
fn a_call_that_stood_still_before_the_press_is_not_carried_by_it(cx: &mut TestAppContext) {
    let (s, _) = listening(cx);
    let _away = Away::new();
    s.at(cx, 500);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();
    switch_to();
    s.at(cx, 1_000);
    the_app_has_the_keyboard();
    s.at(cx, 60_000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), lit()), (Phase::Paused(Pause::Inactive), opened, false), "a call that was not going is not gone on with by a press of Switch to");
}

#[gpui_kit::test]
fn a_call_that_is_spoken_to_by_a_key_is_not_carried_by_a_press_of_switch_to(cx: &mut TestAppContext) {
    crate::testkit::screen::attended_ui::reset();
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    let thread = thread_of(&s, cx);
    shared(&thread);
    s.at(cx, 100);
    switch_to();
    let _away = Away::new();
    s.at(cx, 1_000);
    the_app_has_the_keyboard();
    s.at(cx, 60_000);
    assert_eq!((s.phase(cx), lit()), (Phase::Idle, false), "a call that listens only to a key has nothing to carry");
    assert!(s.mic.borrow().opened.is_empty(), "and listens to nothing until the key is held");
}

#[gpui_kit::test]
fn a_press_of_switch_to_that_came_before_the_call_began_is_none_of_its(cx: &mut TestAppContext) {
    crate::testkit::screen::attended_ui::reset();
    let s = scene(cx, "Codex", true);
    let thread = thread_of(&s, cx);
    shared(&thread);
    switch_to();
    s.begin(cx, true);
    s.at(cx, 100);
    assert_eq!(s.phase(cx), Phase::Listening);
    let _away = Away::new();
    s.at(cx, 1_000);
    the_app_has_the_keyboard();
    s.at(cx, 60_000);
    assert_eq!((s.phase(cx), lit()), (Phase::Paused(Pause::Inactive), false), "the call is carried by the person's press made while it goes, and by no press that came before it");
}
