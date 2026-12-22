//! A talk whose words come after the person lent a window anew (`dictation_target.rs`): the key opened it, the levels of the microphone said when the person's sound began, and the recognizer gives
//! its last words, and sometimes its first, late. What was said before the new share is written as the dictation that it is and is never a command to the window that was lent after it, and holds
//! nothing back from it; what was said after it is the person's to it, a stop above all. A controller is one for the whole process, so these tests are one at a time (`ALONE`).

use super::screen::{Installed, named};
use super::*;
use crate::screen::attended::{Authority, Grant, Scope};
use crate::testkit::screen::attended::{ALONE, Rig as Screen};
use crate::unpoisoned::Locked as _;
use std::time::{Duration, Instant};

/// The key is tapped: a talk begins, and nothing has been heard of it yet.
fn tap(cx: &mut TestAppContext, o: &Opened) {
    key(cx, o, true);
    key(cx, o, false);
}

/// A person begins to speak in a quiet room: the levels of the microphone, before the recognizer has given a word. They are read at the time they arrive, so there are enough of them that one slow
/// frame does not hide the sound.
fn a_voice(cx: &mut TestAppContext, o: &Opened) {
    for level in [0.01, 0.01, 0.40, 0.55, 0.50, 0.15, 0.45, 0.60, 0.20, 0.50, 0.55, 0.12, 0.45, 0.50] {
        hears(cx, o, Heard::Level(level));
    }
}

/// The person lends the window `window` to the Thread, over the one that is lent: the share is given anew.
fn lend(screen: &Screen, thread: &str, window: &str) -> Grant {
    screen.fake.move_to(window);
    screen.controller.grant(thread, window, Scope::Window, Authority::Do, 600_000).expect("the person's yes is taken")
}

#[gpui_kit::test]
fn what_was_said_before_a_new_share_is_written_as_dictation_and_is_no_command_to_the_window_lent_after_it(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-dictation-reshare-old");
    let o = scene(cx);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    let mut share = screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    let before = sent(cx, &o);
    let mut written = String::new();
    // Each talk begins while a window is lent, the person speaks, and lends another before the recognizer has given a word: its last words come with no word before them, or its first word comes late.
    let talks = [("show me the error", None), ("stop", None), ("show me the error", Some("show me")), ("stop", Some("stop"))];
    for (n, (words, first)) in talks.into_iter().enumerate() {
        tap(cx, &o);
        a_voice(cx, &o);
        let next = lend(&screen, &thread, &format!("w{}", n + 2));
        assert_ne!(share.lease, next.lease, "{words}");
        share = next;
        let ops = screen.fake.ops();
        if let Some(first) = first {
            hears(cx, &o, Heard::Words(first.to_string()));
        }
        stop_listening(cx, &o);
        hears(cx, &o, Heard::Said(words.to_string()));
        written.push_str(&format!("{words} "));
        assert_eq!(draft_of(cx, &o, THREAD), written, "{words}: written in the field of the Thread, as the words of every talk are");
        assert_eq!(screen.fake.ops(), ops, "{words}: nothing was asked of the window that was lent after them");
        assert_eq!(screen.controller.lease_of(&thread), Some(share.lease.clone()), "{words}: the share that the person gave stands as they gave it");
        assert_eq!(screen.look(&thread, &share)["ok"], true, "{words}: and is not held back");
    }
    assert!(
        screen.fake.shown().is_empty() && screen.fake.clicks().is_empty() && screen.fake.typed().is_empty() && screen.fake.keyed().is_empty(),
        "nothing was done in any window"
    );
    // The person says the stop again, now that the window is the one that they lent: it is theirs to it, and it stops it.
    tap(cx, &o);
    a_voice(cx, &o);
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("stop".to_string()));
    assert_eq!(screen.controller.lease_of(&thread), None, "said again after the new share, the stop stops it");
    assert_eq!(draft_of(cx, &o, THREAD), written, "and is not written");
    assert_eq!(sent(cx, &o), before, "no terminal was asked to send a byte");
}

#[gpui_kit::test]
fn a_stop_said_after_a_new_share_stops_it_whether_the_key_was_pressed_before_the_share_or_after_it(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-dictation-reshare-stop");
    let o = scene(cx);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    let before = sent(cx, &o);
    for (n, key_first) in [true, false].into_iter().enumerate() {
        // A key that was pressed before the person lent the window opened the talk for the share that stood then; the sound of what they say came after the new one, and the last words come alone.
        if key_first {
            tap(cx, &o);
        }
        let share = lend(&screen, &thread, &format!("w{}", n + 2));
        if !key_first {
            tap(cx, &o);
        }
        a_voice(cx, &o);
        stop_listening(cx, &o);
        hears(cx, &o, Heard::Said("stop".to_string()));
        assert_eq!(screen.controller.lease_of(&thread), None, "key first: {key_first}: the stop took the share that the person gave away");
        assert_eq!(screen.look(&thread, &share)["code"], "revoked", "key first: {key_first}");
        assert_eq!((draft_of(cx, &o, THREAD), kept_in(cx, &o, THREAD)), (String::new(), None), "key first: {key_first}: a stop that the screen took is not written");
    }
    assert_eq!(sent(cx, &o), before, "no terminal was asked to send a byte");
}

#[gpui_kit::test]
fn speech_before_a_new_share_holds_nothing_back_from_it_while_the_agent_works_and_speech_after_it_does(cx: &mut TestAppContext) {
    let _alone = ALONE.locked();
    let _store = no_accounts("shell-dictation-reshare-hold");
    let o = scene(cx);
    at_work(cx, &o);
    let thread = named(cx, &o);
    let screen = Screen::new();
    screen.open(&thread);
    let first = screen.grant_for(&thread, Authority::Do, 600_000);
    let _installed = Installed::by(&screen);
    // The person spoke over the agent's work to the window that was lent, and lent another before the recognizer gave a word: the first word comes late, and it is no hold on the new share.
    tap(cx, &o);
    a_voice(cx, &o);
    let second = lend(&screen, &thread, "w2");
    assert_ne!(first.lease, second.lease);
    hears(cx, &o, Heard::Words("wait why did you click that".to_string()));
    assert_eq!(screen.look(&thread, &second)["ok"], true, "what was said before the new share holds nothing back from it");
    assert_eq!(screen.fake.pauses(), 0, "the window's backend was told nothing");
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("wait why did you click that".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "wait why did you click that ", "the words are the person's to the agent, written as always");
    // They speak over it again, now: that is a real interruption of the share that they gave, and it is held back before the sentence is over.
    tap(cx, &o);
    a_voice(cx, &o);
    hears(cx, &o, Heard::Words("wait why did you click that".to_string()));
    assert_eq!(screen.look(&thread, &second)["code"], "paused", "a person who speaks over the agent at work holds the new share back");
    assert_eq!(screen.fake.pauses(), 1);
    stop_listening(cx, &o);
    hears(cx, &o, Heard::Said("wait why did you click that".to_string()));
    assert_eq!(draft_of(cx, &o, THREAD), "wait why did you click that wait why did you click that ");
    assert_eq!(screen.controller.lease_of(&thread), Some(second.lease.clone()), "held back, not ended");
}

#[test]
fn the_levels_of_a_talk_say_once_when_a_persons_sound_began_and_a_quiet_room_or_a_knock_says_nothing() {
    let start = Instant::now();
    let at = |frame: u64| start + Duration::from_millis(66 * frame);
    let mut sound = Sound::default();
    for frame in 0..9 {
        assert!(!sound.begins(0.01, at(frame)), "a quiet room is nobody speaking");
    }
    // One frame above the room is a knock, and what follows it is the room again.
    for (frame, level) in [0.6, 0.01, 0.01, 0.01, 0.01, 0.01].into_iter().enumerate() {
        assert!(!sound.begins(level, at(9 + frame as u64)), "a knock is no person");
    }
    // A voice: told once, at its second frame above the room, and never again while it goes on.
    let told: Vec<bool> = [0.4, 0.55, 0.5, 0.15, 0.45].into_iter().enumerate().map(|(frame, level)| sound.begins(level, at(15 + frame as u64))).collect();
    assert_eq!(told, [false, true, false, false, false]);
}
