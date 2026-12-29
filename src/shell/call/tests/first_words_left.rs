//! A hands-free conversation whose first words of a phrase were heard and then left without the person asking for it: the recognizer ended with nothing to say, or the computer went to sleep during the call. The
//! words that were heard stay in sight as text to write over and are never handed to the Thread as they are; the person sends what they wrote once, to the Thread that the call is with, with the note
//! that they had in its field as it was; the reply is said; and what is said next goes once. What the capture that was let go of tells late is nobody's, and coming back to the Thread is no asking to go
//! on. The engine is the real one with stand-ins for the microphone, the voice and the clock; the settings file is a scratch one. The words are made up. Not run here: a real recognizer that ends a
//! talk empty, a native window.

use super::gear::ScratchConfig;
use super::joinflow::messages_told;
use super::*;
use crate::voice::turns::{CaptureId, KeptWhy, Notice, Snapshot};

/// What the talk had heard when it was left, what the person wrote it over to, and what they say next.
const HEARD: &str = "open the sett";
const WRITTEN: &str = "open the settings";
const NEXT: &str = "now the docs please";
const NEXT_AS_HEARD: [(u64, &str); 2] = [(200, "now the docs"), (900, NEXT)];
/// What a person types in the field of the Thread before the call and leaves there.
const DRAFT: &str = "a note of my own";

/// A hands-free conversation with Claude Code and a note in the field of its Thread, which listens, and whose recognizer has heard the first words of a phrase and none in full: the scene, the
/// scratch settings, the capture, and what the field held before.
fn first_words_heard(cx: &mut TestAppContext) -> (Scene, ScratchConfig, CaptureId, String) {
    let s = scene(cx, "Claude Code", true);
    let config = ScratchConfig::held();
    s.thread(cx, OTHER);
    s.writes(cx, PANE, DRAFT);
    let draft = s.draft_in(cx, PANE);
    assert!(draft.contains(DRAFT), "the note is in the field: {draft:?}");
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let first = s.mic.borrow().last();
    s.hears(HEARD);
    s.at(cx, 1300);
    assert_eq!(s.phase(cx), Phase::Listening, "the first words are heard and none is said in full");
    (s, config, first, draft)
}

/// What the Thread of the conversation was given to draw of it.
fn drawn(s: &Scene, cx: &mut TestAppContext) -> Snapshot {
    match s.strip_in(cx, PANE).expect("the Thread was given the call to draw").what {
        What::Call { snapshot } => *snapshot,
        _ => panic!("the Thread draws a call"),
    }
}

/// The session that the stand-in of the agent names for the Thread of the conversation.
fn the_thread_of_the_call(s: &Scene) -> Option<String> {
    Some(synthetic_session(&s.who, s.number * 10 + PANE))
}

/// The words that were kept, with why, as the engine says them.
fn kept_of(snapshot: &Snapshot) -> Option<(&str, KeptWhy)> {
    snapshot.kept.as_ref().map(|kept| (kept.text.as_str(), kept.why.clone()))
}

/// The beats go on until the capture is asked for its last words, and what it says then is nothing. The instant of the beat that took it in.
pub(super) fn comes_out_empty(s: &Scene, cx: &mut TestAppContext, capture: CaptureId, from: u64) -> u64 {
    let mut at = from;
    while at < from + 40_000 && !s.mic.borrow().stopped.contains(&capture) {
        at += 100;
        s.at(cx, at);
    }
    assert!(s.mic.borrow().stopped.contains(&capture), "the recognizer was asked for its last words");
    s.mic.borrow_mut().events.push(MicEvent::Heard(capture, Heard::Said(String::new())));
    at += 100;
    s.at(cx, at);
    at
}

/// The person has written the kept words over and sends them: the message goes once, as it was written, to the Thread that the call is with, whatever the old capture says again and however often the
/// press comes. The instant that it was done at.
fn written_over_and_sent(s: &Scene, cx: &mut TestAppContext, old: CaptureId, from: u64, draft: &str) -> u64 {
    s.press(cx, from, CallPanelEvent::Edited { text: WRITTEN.to_string(), caret: WRITTEN.len(), composing: false });
    for at in [from + 1000, from + 8000] {
        s.at(cx, at);
    }
    assert!(spoken().is_empty(), "nothing goes by itself: {:?}", spoken());
    assert_eq!((s.phase(cx), s.snapshot(cx).message.as_deref().map(str::to_string)), (Phase::Editing, Some(WRITTEN.to_string())), "the message is where the person left it");
    s.press(cx, from + 8100, CallPanelEvent::Send);
    assert_eq!(messages_told(), vec![(the_thread_of_the_call(s), WRITTEN.to_string())], "one message, as it was written, to the Thread of the call");
    assert_eq!(s.phase(cx), Phase::Sending);
    s.mic.borrow_mut().events.push(MicEvent::Heard(old, Heard::Said(HEARD.to_string())));
    s.press(cx, from + 8150, CallPanelEvent::Send);
    s.at(cx, from + 8200);
    assert_eq!(spoken(), vec![WRITTEN.to_string()], "once");
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
    from + 8200
}

/// The Thread takes the message, the agent answers and the voice says it to its end. The instant that it ended at.
fn answered(s: &Scene, cx: &mut TestAppContext, from: u64) -> u64 {
    s.line_says(cx, Outcome::Heard);
    s.at(cx, from + 100);
    s.a_turn(cx, Agent::Claude, WRITTEN, REPLY);
    s.at(cx, from + 400);
    assert_eq!(s.phase(cx), Phase::Speaking, "the reply is being said");
    s.voice_ends(cx, from + 5000);
    from + 5000
}

/// What is said next goes once, whole, to the Thread of the call, after the message that the person sent, and the beats that follow send nothing.
fn said_next_goes_once(s: &Scene, cx: &mut TestAppContext, from: u64, draft: &str) {
    let went = s.speaks_free(cx, from, &NEXT_AS_HEARD, NEXT, from + 40_000);
    assert!(went < from + 40_000, "the next phrase went");
    assert_eq!(
        messages_told(),
        vec![(the_thread_of_the_call(s), WRITTEN.to_string()), (the_thread_of_the_call(s), NEXT.to_string())],
        "each phrase went once, to the Thread of the call"
    );
    assert!(s.snapshot(cx).kept.is_none(), "nothing of the first words is kept beside a phrase that was said");
    s.beats_until(cx, went + 100, went + 500);
    assert_eq!(spoken().len(), 2, "and the beats that follow send nothing");
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
}

#[gpui_kit::test]
fn the_first_words_of_a_talk_that_ends_with_nothing_to_say_are_kept_to_write_over_and_go_once_when_the_person_sends_them(cx: &mut TestAppContext) {
    let (s, _config, first, draft) = first_words_heard(cx);
    let ended = comes_out_empty(&s, cx, first, 1300);
    let standing = s.snapshot(cx);
    assert_eq!(kept_of(&standing), Some((HEARD, KeptWhy::Partial)), "what was heard is kept as text, and not as a phrase that was said");
    assert_eq!(standing.notice, Some(Notice::HeardNothing), "the talk that came to nothing says so");
    assert!(standing.can_edit(), "and the words may be written over");
    assert_eq!(kept_of(&drawn(&s, cx)), Some((HEARD, KeptWhy::Partial)), "the strip is given the same");
    assert!(spoken().is_empty(), "nothing was handed to the Thread by a talk that came to nothing: {:?}", spoken());
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
    // The call listens again by itself, as a hands-free call does, and the first words stay in sight while it does.
    s.beats_until(cx, ended + 100, ended + 400);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, 2), "it listens again, with a microphone of its own");
    let second = s.mic.borrow().last();
    assert_ne!(second, first);
    assert_eq!(kept_of(&s.snapshot(cx)), Some((HEARD, KeptWhy::Partial)), "the first words stay until something takes their place");
    assert!(s.snapshot(cx).can_edit(), "and are offered while the call listens");
    // The person takes them in hand: that microphone is asked for its last words, none is opened, and what it says changes nothing.
    s.press(cx, ended + 500, CallPanelEvent::Edit);
    assert_eq!(s.phase(cx), Phase::Editing, "they are in the person's hands");
    assert_eq!(s.snapshot(cx).message.as_deref(), Some(HEARD), "as they were heard");
    assert!(s.mic.borrow().stopped.contains(&second), "the microphone that was open is asked to end");
    assert_eq!(s.mic.borrow().opened.len(), 2, "and writing them over opened no other");
    s.mic.borrow_mut().events.push(MicEvent::Heard(second, Heard::Said(String::new())));
    let at = written_over_and_sent(&s, cx, first, ended + 600, &draft);
    let spoke_to = answered(&s, cx, at);
    // The call listens as it did before, and what is said next goes once.
    s.beats_until(cx, spoke_to + 100, spoke_to + 3000);
    assert_eq!(s.phase(cx), Phase::Listening, "the microphone is open again for the person's turn");
    said_next_goes_once(&s, cx, spoke_to + 3100, &draft);
}

#[gpui_kit::test]
fn sleep_while_away_keeps_the_first_words_to_edit_and_send_once(cx: &mut TestAppContext) {
    let (s, _config, first, draft) = first_words_heard(cx);
    s.go_to(cx, OTHER);
    s.at(cx, 1400);
    // Leaving the tab preserves capture. Sleep still retires it and keeps partial words.
    assert_eq!(s.phase(cx), Phase::Listening);
    assert!(!s.mic.borrow().cancelled.contains(&first));
    ask(cx, &s.o, |shell, _, cx| shell.call_slept(cx));
    let standing = s.snapshot(cx);
    assert_eq!(standing.phase, Phase::Paused(Pause::Sleep));
    assert_eq!(kept_of(&standing), Some((HEARD, KeptWhy::Partial)), "what was heard is kept as text, and not as a phrase that was said");
    assert!(s.mic.borrow().cancelled.contains(&first), "the microphone was let go of");
    assert!(standing.can_edit(), "and the words may be written over");
    // What the capture that was let go of tells late is nobody's, and coming back is no asking to go on.
    s.mic.borrow_mut().events.push(MicEvent::Heard(first, Heard::Said(HEARD.to_string())));
    s.at(cx, 1500);
    s.go_to(cx, PANE);
    for at in [2000, 3000, 9000] {
        s.at(cx, at);
    }
    assert!(spoken().is_empty(), "nothing was handed to the Thread, by the loss, the late words or the time that went by: {:?}", spoken());
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Paused(Pause::Sleep), 1), "it waits for the person, with no microphone opened in its place");
    assert_eq!(kept_of(&drawn(&s, cx)), Some((HEARD, KeptWhy::Partial)), "the Thread is given the same words to show in the strip");
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
    // The person writes them over, which takes them in hand with no microphone, and sends them: once, as written.
    s.press(cx, 9100, CallPanelEvent::Edit);
    assert_eq!(s.phase(cx), Phase::Editing, "they are in the person's hands");
    assert_eq!(s.snapshot(cx).message.as_deref(), Some(HEARD), "as they were heard");
    assert_eq!(s.mic.borrow().opened.len(), 1, "and writing them over opened no microphone");
    let at = written_over_and_sent(&s, cx, first, 9200, &draft);
    let spoke_to = answered(&s, cx, at);
    // A call that was left stands still after the reply and listens when the person asks it to; what is said then goes once.
    assert_eq!(s.phase(cx), Phase::Idle, "it does not listen again by itself");
    s.press(cx, spoke_to + 100, CallPanelEvent::Listen);
    assert_eq!(s.mic.borrow().opened.len(), 2, "a microphone is opened when the person asks for one");
    said_next_goes_once(&s, cx, spoke_to + 200, &draft);
}
