//! A conversation that is listened to from the strip while the person has handed the screen to the app of the shared window (`shell/call/handed.rs`): the press of the strip's microphone is the person's
//! yes, it stands only while the hand-over and the strip do, and every end of it leaves the conversation standing still, with nothing open, and never gone on with by itself. The share, the strip and the
//! press are the test's own and the microphone is a stand-in: no screen, app or device is touched.
//!
//! An order that the agent already has goes through the hand-over once (`order_at_work`): the call stands still with it where it was and sends nothing again; an answer that comes while the person is in the
//! other app by their own hand-over is said to them there at once, once, with the microphone shut (an answer that comes where the screen was not handed over, with the strip gone, or after the person's own pause
//! waits for them; one that is being said when the hand-over ends is stopped and waits whole); a press that comes first opens nothing until there is an answer to hear and an answer to give; a press
//! for a Thread that is not in front is refused with all of it where it was; and a click that the window refused for a lost keyboard is not made by the hand-over, the answer or the press, only the person's
//! spoken go on from the strip lets the window go, and the agent has to look again. Not here: the press of "Switch to" itself (`screen/attended_host/bridge/front_tests.rs`), a real Mac, voice or
//! recognizer, and an answer that is being said at the very moment the screen is handed.

use super::screen_words::Installed;
use super::*;
use crate::screen::attended::{Authority, Signal, thread_name};
use crate::screen::attended_host::bridge::{Desktop, Ending, Press, Stage};
use crate::screen::attended_ui as share;
use crate::shell::strip_voice::Ask;
use crate::testkit::screen::attended::{ALONE, Rig as Screen};
use crate::unpoisoned::Locked as _;
use std::sync::Arc;

/// The window is not the one in front, as the app counts that, until this is dropped: the person is in the app that the screen was handed to.
pub(super) struct Away;

impl Away {
    pub(super) fn new() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// The share of a window of Notes that `thread` holds, going on, with the strip up and the screen handed to the app of the window.
fn handed(thread: &str) {
    crate::testkit::screen::attended_ui::reset();
    share::with(|strip| {
        let recipient = share::Recipient { agent: "Codex".to_string(), computer: None };
        let window = share::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
        strip.choose(thread, recipient, window, share::Asked::Person).expect("a window may be chosen");
        strip.intend(share::Intent::Share).expect("the share asks");
        strip.apply(share::Event::Granted { frame: None });
        strip.apply(share::Event::Handed(true));
        strip.strip_is(true);
    });
}

pub(super) fn thread_of(s: &Scene, cx: &mut TestAppContext) -> String {
    s.o.shell.read_with(cx, |shell, cx| thread_name(shell.local().read(cx).voice_chat_to_stop(PANE).expect("a Thread").entity_id().as_u64()))
}

/// Whether the strip's microphone is lit.
pub(super) fn lit() -> bool {
    share::with(|strip| strip.live().is_some_and(|live| live.listening))
}

/// The person presses the strip's microphone, and the window answers it.
pub(super) fn press_the_strip(s: &Scene, cx: &mut TestAppContext, thread: &str) -> Arc<Press> {
    let press = Press::new(thread, Arc::new(Desktop));
    let begun = press.clone();
    ask(cx, &s.o, move |shell, window, cx| shell.strip_voice(Ask::Begin(begun), window, cx));
    press
}

fn can_listen_from_the_strip(s: &Scene, cx: &mut TestAppContext, thread: &str) -> bool {
    let thread = thread.to_string();
    s.o.shell.read_with(cx, |shell, cx| shell.call_can_be_handed_to(&thread, cx))
}

#[gpui_kit::test]
fn a_press_of_the_strips_microphone_over_a_handed_screen_lets_a_hands_free_call_listen_from_there_and_not_a_moment_after_the_hand_over(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    let thread = thread_of(&s, cx);
    handed(&thread);
    let _away = Away::new();
    // The person is in the other app: the conversation stands still, as it does when the window leaves the front, and nothing is open.
    s.at(cx, 1200);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();

    // The press is the person's yes: the strip is lit, and the conversation listens from where the person is.
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 1400);
    assert_eq!(press.stage(), Stage::Open);
    assert!(lit(), "the strip says that it listens");
    assert_eq!(s.phase(cx), Phase::Listening);
    assert_eq!(s.mic.borrow().opened.len(), opened + 1, "the microphone was opened by the conversation, once");
    assert!(s.o.shell.read_with(cx, |shell, _| !shell.voice.has_the_microphone()), "and no dictation of the Thread's own is begun beside it");

    // The app is not the one that has the keyboard any more: at the next beat nothing is listened to, the strip is dark, and nothing opens again by itself.
    let id = s.mic.borrow().last();
    share::with(|strip| strip.apply(share::Event::Handed(false)));
    s.at(cx, 1600);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert!(s.mic.borrow().cancelled.contains(&id), "the microphone was let go of");
    assert_eq!(press.stage(), Stage::Over);
    assert!(!lit());
    s.at(cx, 9000);
    assert_eq!(s.mic.borrow().opened.len(), opened + 1, "it does not listen again by itself, whatever the app does");
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
}

#[gpui_kit::test]
fn a_strip_that_is_gone_stops_what_is_listened_to_at_the_next_beat_with_no_word_from_anybody(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    let thread = thread_of(&s, cx);
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 1200);
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 1400);
    assert_eq!(s.phase(cx), Phase::Listening);

    // The app that draws the strip says it is gone, and the hand-over has not been told yet: what is heard is heard only while the strip is in sight.
    share::with(|strip| strip.strip_is(false));
    s.at(cx, 1600);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert_eq!(press.stage(), Stage::Over);
    assert!(!lit());
}

#[gpui_kit::test]
fn the_same_press_in_a_push_to_talk_call_begins_the_persons_turn_and_the_next_press_ends_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    let thread = thread_of(&s, cx);
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 1000);
    assert!(s.mic.borrow().opened.is_empty(), "a conversation that is spoken to by a key listens to nothing until it is");

    let press = press_the_strip(&s, cx, &thread);
    assert_eq!(press.stage(), Stage::Open);
    assert!(lit());
    assert_eq!(s.mic.borrow().opened.len(), 1, "the person's turn began: the microphone was opened for it");

    // The second press turns the microphone off: the turn is over as it is when a key is let go, the strip is dark, and nothing opens again.
    ask(cx, &s.o, {
        let press = press.clone();
        move |shell, window, cx| shell.strip_voice(Ask::End(press, Ending::Finish), window, cx)
    });
    assert_eq!(press.stage(), Stage::Over);
    assert!(!lit());
    s.at(cx, 5000);
    assert_eq!(s.mic.borrow().opened.len(), 1, "nothing is listened to after it");
}

#[gpui_kit::test]
fn nothing_is_listened_to_from_the_strip_unless_the_screen_is_handed_the_strip_is_up_and_the_thread_is_the_calls(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    let thread = thread_of(&s, cx);
    crate::testkit::screen::attended_ui::reset();
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "nothing is shared");

    handed(&thread);
    assert!(can_listen_from_the_strip(&s, cx, &thread));
    assert!(!can_listen_from_the_strip(&s, cx, "another-thread"), "the share is the Thread's that holds it");

    share::with(|strip| strip.strip_is(false));
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "with no strip in sight there is nothing to press and nothing to see");
    share::with(|strip| {
        strip.strip_is(true);
        strip.apply(share::Event::Handed(false));
    });
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "a screen that was not handed to the app is a window that is not the person's to talk from");

    share::with(|strip| strip.apply(share::Event::Handed(true)));
    assert!(can_listen_from_the_strip(&s, cx, &thread));
    s.thread(cx, OTHER);
    s.go_to(cx, OTHER);
    assert!(!can_listen_from_the_strip(&s, cx, &thread), "a conversation is tied to one Thread, and a press for another is not its yes");
}

/// A hands-free call to Codex whose order went once and was taken by the Thread: the agent is at work and has not answered, and the person is in Cursio. The scene, and the name of the call's Thread.
pub(super) fn order_at_work(cx: &mut TestAppContext) -> (Scene, String) {
    let s = a_phrase_that_waits(cx, "Codex");
    s.at(cx, 4900);
    s.said(WORDS);
    s.at(cx, 5000);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 5200);
    assert_eq!(s.phase(cx), Phase::Waiting, "the agent is at work");
    assert_eq!(spoken(), vec![WORDS.to_string()], "the order went once");
    let thread = thread_of(&s, cx);
    (s, thread)
}

#[gpui_kit::test]
fn an_order_the_agent_has_when_the_person_goes_to_the_shared_app_is_not_sent_again_and_its_answer_is_said_to_them_there_once_with_the_microphone_shut(cx: &mut TestAppContext) {
    let (s, thread) = order_at_work(cx);
    handed(&thread);
    let _away = Away::new();

    // 1. The person is in the other app: the call stands still with the order where it was. It is not sent again, the agent is not told to stop, and no words are kept for the person to settle.
    s.at(cx, 5400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();
    assert_eq!((spoken(), s.stops_told()), (vec![WORDS.to_string()], 0), "the order went once and nothing stopped the agent");
    assert!(s.snapshot(cx).kept.is_none(), "an order that the agent has is no words that did not go");

    // 2. The answer comes while they are in the app that they handed the screen to, which is their own "Switch to" and is live: it is said to them there at once, once, all of it, and the microphone stays shut
    // while it is said. (Mended to the new fact: it used to wait, put aside, for the press of the strip's microphone, which left a person who had asked for the click to hear nothing until they resumed.)
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5600);
    assert_eq!(s.phase(cx), Phase::Speaking);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the answer of the agent is said once, all of it");
    assert!(!s.snapshot(cx).reply_held, "and it is not put aside");
    assert_eq!(s.mic.borrow().opened.len(), opened, "the microphone is shut while the voice speaks");

    // 3. When it has been said the call stands still as it was: nothing is listened to however long they stay, and nothing is said again or sent again by itself.
    s.voice_ends(cx, 10_000);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    s.at(cx, 30_000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), s.heard_aloud().len(), spoken().len()), (Phase::Paused(Pause::Inactive), opened, 1, 1));

    // 4. The press of the strip's microphone is their yes: there is nothing left to say, and the call listens, for as long as the press and the hand-over stand.
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 30_100);
    assert_eq!(press.stage(), Stage::Open);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, opened + 1));
    assert_eq!(s.heard_aloud().len(), 1, "the answer is not said a second time");

    // 5. The hand-over ends: the microphone is let go of, the call stands still, and nothing is said again, sent again or opened again by itself.
    let id = s.mic.borrow().last();
    share::with(|strip| strip.apply(share::Event::Handed(false)));
    s.at(cx, 30_300);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert!(s.mic.borrow().cancelled.contains(&id), "the microphone was let go of");
    assert_eq!(press.stage(), Stage::Over);
    s.at(cx, 80_000);
    assert_eq!((s.mic.borrow().opened.len(), s.heard_aloud().len(), spoken().len()), (opened + 1, 1, 1), "no second microphone, no second saying and no second message");
}

#[gpui_kit::test]
fn a_press_of_the_strips_microphone_while_the_agent_still_has_the_order_opens_nothing_and_the_answer_that_comes_is_said_and_listened_after_only_while_the_press_stands(cx: &mut TestAppContext) {
    let (s, thread) = order_at_work(cx);
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 5400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();

    // The press comes first: the call goes on waiting for the answer with the order where it was, and a person who has nothing to answer yet is not listened to.
    s.at(cx, 9000);
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 9100);
    assert_eq!(press.stage(), Stage::Open);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Waiting, opened));
    s.at(cx, 12_000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), spoken()), (Phase::Waiting, opened, vec![WORDS.to_string()]), "the order is not sent again and nothing listens while the agent has it");

    // The answer comes while the press stands: it is said once, the microphone is shut while it is said, and the call listens after it.
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 12_300);
    assert_eq!(s.phase(cx), Phase::Speaking);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()]);
    assert_eq!(s.mic.borrow().opened.len(), opened);
    s.voice_ends(cx, 17_000);
    s.at(cx, 17_900);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, opened + 1));

    // The strip goes: nothing is listened to from that beat, and nothing comes back by itself.
    share::with(|strip| strip.strip_is(false));
    s.at(cx, 18_100);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert_eq!(press.stage(), Stage::Over);
    s.at(cx, 60_000);
    assert_eq!((s.mic.borrow().opened.len(), s.heard_aloud().len(), spoken().len()), (opened + 1, 1, 1));
}

#[gpui_kit::test]
fn a_press_of_the_strips_microphone_while_another_thread_is_in_front_is_refused_and_leaves_the_order_and_its_answer_where_they_were_until_the_thread_is_back(cx: &mut TestAppContext) {
    let (s, thread) = order_at_work(cx);
    s.thread(cx, OTHER);
    s.go_to(cx, OTHER);
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 5400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5600);
    assert!(s.snapshot(cx).reply_held);

    // The person is in the other app and in another Thread of Cursio: the press is for a Thread that is not in front, and the call is not theirs to listen from.
    let refused = press_the_strip(&s, cx, &thread);
    s.at(cx, 5800);
    assert_ne!(refused.stage(), Stage::Open);
    assert!(!lit());
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Paused(Pause::Inactive), opened));
    assert!(s.heard_aloud().is_empty() && s.snapshot(cx).reply_held, "the answer is still put aside and nothing was said");
    assert_eq!(spoken(), vec![WORDS.to_string()], "the order is not sent again");

    // The person goes back to the Thread of the call, still in the app that the screen was handed to: the answer is said to them there at once, once, with the microphone shut (mended to the new fact: it used to
    // wait for the press). The press that is the call's now is the yes: the answer is not said again, and the call listens once it is said.
    s.go_to(cx, PANE);
    s.at(cx, 6000);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the answer is said once, when the Thread of the call is in front again");
    assert_eq!(s.mic.borrow().opened.len(), opened, "the microphone is shut while it is said");
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 6100);
    assert_eq!(press.stage(), Stage::Open);
    assert_eq!(s.heard_aloud().len(), 1, "the answer is not said a second time");
    assert_eq!(s.mic.borrow().opened.len(), opened, "the microphone is still shut while it is said");
}

#[gpui_kit::test]
fn a_click_that_was_refused_for_a_lost_keyboard_is_not_made_by_the_hand_over_the_answer_or_the_press_and_the_spoken_go_on_from_the_strip_lets_the_agent_look_again(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let (s, thread) = order_at_work(cx);
    let screen = Screen::new();
    let _installed = Installed::by(&screen);
    let grant = screen.grant_for(&thread, Authority::Do, 600_000);

    // 1. The agent looks at the window that was lent and the preview is made. The person is in Cursio, so the window has not the keyboard: the click is refused and not made.
    let seen = screen.look(&thread, &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    assert!(screen.controller.signal(Signal::FocusLost), "the window lost the keyboard");
    let refused = screen.click(&thread, &grant, &seen["frame"], "Save");
    assert_eq!(refused["code"], "paused", "{refused}");
    assert!(screen.fake.clicks().is_empty(), "nothing was pressed");

    // 2. The person goes to the app of the window: Cursio is not in front and the call stands still with the order where it was. Being in the app is no go on: the window is held back still.
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 5400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "the hand-over lets nothing go");

    // 3. The answer comes while they are in the app that they handed the screen to: it is said to them there at once (mended to the new fact: it used to wait for the press), and it is no go on either.
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5600);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()], "the answer is said at once");
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "an answer lets nothing go");
    s.voice_ends(cx, 9000);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive), "and the call stands still after it");

    // 4. The press of the strip's microphone is the call's yes and not the window's: the call listens, the answer is not said again, and the window is held back still.
    screen.wait(10);
    s.at(cx, 14_000);
    let press = press_the_strip(&s, cx, &thread);
    s.at(cx, 14_100);
    assert_eq!((press.stage(), s.phase(cx)), (Stage::Open, Phase::Listening));
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()]);
    assert_eq!(screen.look(&thread, &grant)["code"], "paused", "the press lets nothing go");
    assert_eq!(screen.fake.resumes(), 0, "the window's backend was not told to go on");

    // 5. The call listens. What the person says now is the window's: "continue" is its go on and no message for the agent. The agent has to look again, and then works the window once.
    s.speaks_free(cx, 15_000, &[(200, "continue")], "continue", 23_000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the go on was no message for the agent");
    assert!(screen.told().iter().any(|event| matches!(event, crate::screen::attended::Event::Resumed { .. })), "{:?}", screen.told());
    assert_eq!(screen.fake.resumes(), 1, "the window's backend was told to go on, once");
    let stale = screen.click(&thread, &grant, &seen["frame"], "Save");
    assert_ne!(stale["ok"], true, "what the agent saw before it was held back is not what it works on now: {stale}");
    assert!(screen.fake.clicks().is_empty(), "nothing was pressed on a picture that is old");
    let fresh = screen.look(&thread, &grant);
    assert_eq!(fresh["ok"], true, "{fresh}");
    let made = screen.click(&thread, &grant, &fresh["frame"], "Save");
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(screen.fake.clicks(), ["Save"], "the click was made once, after the go on and a new look");
}

#[gpui_kit::test]
fn an_answer_that_waited_because_the_window_was_left_for_another_reason_is_said_once_when_the_screen_is_handed_to_the_app(cx: &mut TestAppContext) {
    let (s, thread) = order_at_work(cx);
    let _away = Away::new();

    // 1. The person is in some other app and has handed nothing over: the call stands still, and the answer that comes is put aside and not said, however long it waits.
    s.at(cx, 5400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5600);
    s.at(cx, 30_000);
    assert!(s.heard_aloud().is_empty(), "nothing is said to a person who is in an app that the screen was not handed to: {:?}", s.heard_aloud());
    assert!(s.snapshot(cx).reply_held, "the answer waits for them");

    // 2. They hand the screen to the app of the shared window: at the next beat the answer is said to them there, once, and nothing is opened for it.
    handed(&thread);
    s.at(cx, 30_200);
    assert_eq!(s.phase(cx), Phase::Speaking);
    assert_eq!(s.heard_aloud(), vec![REPLY.to_string()]);
    assert!(!s.snapshot(cx).reply_held, "it is no longer put aside");
    assert_eq!(s.mic.borrow().opened.len(), opened, "the hand-over is no focus: the microphone is shut");

    // 3. When it is said the call stands still, and goes on standing still for as long as they stay.
    s.voice_ends(cx, 35_000);
    s.at(cx, 60_000);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), s.heard_aloud().len(), spoken().len()), (Phase::Paused(Pause::Inactive), opened, 1, 1));
}

#[gpui_kit::test]
fn a_hand_over_that_is_over_before_the_answer_comes_says_nothing_and_one_that_ends_while_it_is_said_stops_the_voice_and_leaves_the_whole_answer_for_the_next_time(cx: &mut TestAppContext) {
    let (s, thread) = order_at_work(cx);
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 5400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    let opened = s.mic.borrow().opened.len();

    // 1. Before: the strip is gone at the beat before the answer comes, so the hand-over is not live: nothing is said, and the answer is put aside.
    share::with(|strip| strip.strip_is(false));
    s.at(cx, 5500);
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5700);
    assert!(s.heard_aloud().is_empty(), "no hand-over, no saying: {:?}", s.heard_aloud());
    assert!(s.snapshot(cx).reply_held);

    // 2. The person hands the screen over again: the answer is said.
    handed(&thread);
    s.at(cx, 6000);
    assert_eq!((s.phase(cx), s.heard_aloud()), (Phase::Speaking, vec![REPLY.to_string()]));

    // 3. During: the hand-over ends while it is said. The voice is stopped with it, nothing is opened, and the whole answer is put aside again for the person's own go on, and is not said by itself.
    share::with(|strip| strip.apply(share::Event::Handed(false)));
    s.at(cx, 6200);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert_eq!(s.voice.borrow().stopped.len(), 1, "the voice was stopped");
    assert!(s.snapshot(cx).reply_held, "all of the answer waits");
    s.at(cx, 40_000);
    assert_eq!((s.heard_aloud().len(), s.mic.borrow().opened.len(), spoken().len()), (1, opened, 1), "nothing is said, opened or sent again by itself");
}

#[gpui_kit::test]
fn a_pause_of_the_persons_own_is_kept_in_the_shared_app_and_the_answer_waits_for_their_go_on(cx: &mut TestAppContext) {
    let (s, thread) = order_at_work(cx);

    // They paused the call themselves and then went to the app of the shared window: the hand-over does not take that back, and the answer is put aside as for any pause of their own.
    s.press(cx, 5300, CallPanelEvent::Pause);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person));
    handed(&thread);
    let _away = Away::new();
    s.at(cx, 5500);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person));
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 5700);
    s.at(cx, 30_000);
    assert!(s.heard_aloud().is_empty(), "they asked for the stop: {:?}", s.heard_aloud());
    assert!(s.snapshot(cx).reply_held);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person));
}
