//! A hands-free conversation that loses its microphone in the first words of a phrase, from the window around it: the words that were heard and that no recognizer said in full stay in sight as text to write
//! over and are never handed to the Thread as they are, the way to where an input is chosen is the system's own Sound settings and changes nothing in the call, what the lost capture tells late is nobody's,
//! going on is the person's own press, and what the person sends goes once, to the Thread that the call is with, with the note that they had in its field as it was. The engine is the real one with stand-ins
//! for the microphone, the voice and the clock; the settings file is a scratch one and the door to the system's settings is only noted. Not run here: a microphone that is really pulled out, the system's
//! own pane, a native window.

use super::gear::ScratchConfig;
use super::joinflow::messages_told;
use super::*;
use crate::call_panel::CallChoice;
use crate::voice::turns::{CaptureId, KeptWhy, Snapshot};

/// What the talk had heard when its input went, what the person wrote it over to, and what they say next.
const HEARD: &str = "open the sett";
const WRITTEN: &str = "open the settings";
const NEXT: &str = "now the docs please";
const NEXT_AS_HEARD: [(u64, &str); 2] = [(200, "now the docs"), (900, NEXT)];
/// What a person types in the field of the Thread before the call and leaves there, and the words that the system gives for the input that went.
const DRAFT: &str = "a note of my own";
const LOST: &str = "The microphone was unplugged";

/// A hands-free conversation with a note in the field of its Thread, whose microphone is pulled out while the first words of a phrase were heard and none was said in full: the scene, the scratch settings,
/// the capture that was lost, and what the field held before.
fn lost_in_the_first_words(cx: &mut TestAppContext) -> (Scene, ScratchConfig, CaptureId, String) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    s.writes(cx, PANE, DRAFT);
    let draft = s.draft_in(cx, PANE);
    assert!(draft.contains(DRAFT), "the note is in the field: {draft:?}");
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let old = s.mic.borrow().last();
    s.hears(HEARD);
    s.at(cx, 1300);
    assert_eq!(s.phase(cx), Phase::Listening, "the first words are heard and none is said in full");
    s.mic.borrow_mut().events.push(MicEvent::Lost(old, LOST.to_string()));
    s.at(cx, 1400);
    (s, config, old, draft)
}

/// What the Thread of the conversation was given to draw of it.
fn drawn(s: &Scene, cx: &mut TestAppContext) -> Snapshot {
    match s.strip_in(cx, PANE).expect("the Thread was given the call to draw").what {
        What::Call { snapshot } => *snapshot,
        _ => panic!("the Thread draws a call"),
    }
}

/// What the capture that was lost tells late: the last words that it had, and the loss again.
fn tells_late(s: &Scene, old: CaptureId) {
    s.mic.borrow_mut().events.push(MicEvent::Heard(old, Heard::Said(HEARD.to_string())));
    s.mic.borrow_mut().events.push(MicEvent::Lost(old, LOST.to_string()));
}

/// The session that the stand-in of Codex names for the Thread of the conversation: what the Thread that was handed a message says of itself.
fn the_thread_of_the_call(s: &Scene) -> Option<String> {
    Some(synthetic_session("Codex", s.number * 10 + PANE))
}

#[gpui_kit::test]
fn the_first_words_of_a_lost_input_stay_in_sight_as_text_and_nothing_is_handed_over_or_opened_in_its_place(cx: &mut TestAppContext) {
    let (s, _config, _old, draft) = lost_in_the_first_words(cx);
    let standing = s.snapshot(cx);
    assert_eq!(standing.phase, Phase::Paused(Pause::Device), "the call stands still, and says why");
    assert_eq!(standing.kept.as_ref().map(|kept| (kept.text.as_str(), kept.why.clone())), Some((HEARD, KeptWhy::Partial)), "what was heard is kept as text, and not as a phrase that was said");
    assert!(standing.can_edit(), "and it may be written over");
    let strip = drawn(&s, cx);
    assert_eq!((strip.phase, strip.kept.as_ref().map(|kept| kept.text.as_str())), (Phase::Paused(Pause::Device), Some(HEARD)), "the strip is given the same");
    for at in [1500, 3000, 9000] {
        s.at(cx, at);
    }
    assert!(spoken().is_empty(), "nothing was handed to the Thread, by the loss or by the time that went by: {:?}", spoken());
    assert_eq!(s.mic.borrow().opened.len(), 1, "no microphone was opened in its place");
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Device), "the call waits for the person");
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
}

#[gpui_kit::test]
fn the_way_to_an_input_opens_the_sound_settings_of_the_system_and_changes_nothing_in_the_call(cx: &mut TestAppContext) {
    let (s, _config, _old, draft) = lost_in_the_first_words(cx);
    assert_eq!(cx.opened_url(), None, "the loss opened nothing");
    s.press(cx, 1500, CallPanelEvent::Choose(CallChoice::SoundSettings));
    let door = cx.opened_url().expect("the door was handed to the system");
    assert!(!door.is_empty() && door.contains(':'), "an address of the system's own: {door}");
    let standing = s.snapshot(cx);
    assert_eq!(standing.phase, Phase::Paused(Pause::Device), "the call still waits: choosing an input is not going on");
    assert_eq!(standing.kept.as_ref().map(|kept| kept.text.as_str()), Some(HEARD), "with the same words kept");
    assert!(s.mic.borrow().opened.len() == 1 && s.mic.borrow().asked == 0, "no microphone was opened or asked for");
    s.at(cx, 3000);
    assert!(spoken().is_empty(), "nothing was handed over: {:?}", spoken());
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
}

#[gpui_kit::test]
fn the_first_words_of_a_lost_input_are_written_over_and_go_once_to_the_thread_of_the_call_when_the_person_sends_them(cx: &mut TestAppContext) {
    let (s, _config, old, draft) = lost_in_the_first_words(cx);
    // The person looks for an input in the settings of the system and comes back; the capture that was lost tells what it had, late. Neither is a message.
    s.press(cx, 1500, CallPanelEvent::Choose(CallChoice::SoundSettings));
    tells_late(&s, old);
    s.at(cx, 1600);
    assert!(spoken().is_empty(), "what the lost capture tells late is nobody's: {:?}", spoken());
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Device));
    // Writing them over takes them in hand with no microphone, and going on from there is no send either.
    s.press(cx, 1700, CallPanelEvent::Edit);
    assert_eq!(s.phase(cx), Phase::Editing, "they are in the person's hands");
    assert_eq!(s.snapshot(cx).message.as_deref(), Some(HEARD), "as they were heard");
    assert_eq!(s.mic.borrow().opened.len(), 1, "and writing them over opened no microphone");
    s.press(cx, 1800, CallPanelEvent::Edited { text: WRITTEN.to_string(), caret: WRITTEN.len(), composing: false });
    s.press(cx, 1900, CallPanelEvent::Resume);
    for at in [2000, 3000, 9000] {
        s.at(cx, at);
    }
    assert!(spoken().is_empty(), "nothing goes by itself: {:?}", spoken());
    assert_eq!((s.phase(cx), s.snapshot(cx).message.as_deref().map(str::to_string)), (Phase::Editing, Some(WRITTEN.to_string())), "the message is where the person left it");
    // The person sends it: once, whole, to the Thread that the call is with, and what the old capture says again, a second press and the beats add nothing.
    s.press(cx, 9100, CallPanelEvent::Send);
    assert_eq!(messages_told(), vec![(the_thread_of_the_call(&s), WRITTEN.to_string())], "one message, as it was written, to the Thread of the call");
    assert_eq!(s.phase(cx), Phase::Sending);
    tells_late(&s, old);
    s.press(cx, 9150, CallPanelEvent::Send);
    s.at(cx, 9200);
    s.at(cx, 9400);
    assert_eq!(spoken(), vec![WRITTEN.to_string()], "once");
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
    // The call goes on as any call does: the Thread takes the words, the agent answers, the voice says it, and the person's next phrase goes once, to the same Thread.
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 9500);
    s.a_turn(cx, Agent::Codex, WRITTEN, REPLY);
    s.at(cx, 9800);
    assert_eq!(s.phase(cx), Phase::Speaking, "the reply is being said");
    s.voice_ends(cx, 14_000);
    s.press(cx, 14_100, CallPanelEvent::Listen);
    assert_eq!(s.mic.borrow().opened.len(), 2, "a microphone is opened when the person asks for one");
    let went = s.speaks_free(cx, 14_200, &NEXT_AS_HEARD, NEXT, 40_000);
    assert!(went < 40_000, "the next phrase went");
    assert_eq!(messages_told(), vec![(the_thread_of_the_call(&s), WRITTEN.to_string()), (the_thread_of_the_call(&s), NEXT.to_string())], "each phrase went once, to the Thread of the call");
    s.beats_until(cx, went + 100, went + 500);
    assert_eq!(spoken().len(), 2, "and the beats that follow send nothing");
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
}

#[gpui_kit::test]
fn a_call_whose_input_is_back_and_is_resumed_by_the_person_listens_again_and_hands_over_only_what_is_said_next_once(cx: &mut TestAppContext) {
    let (s, _config, old, draft) = lost_in_the_first_words(cx);
    s.press(cx, 1500, CallPanelEvent::Choose(CallChoice::SoundSettings));
    tells_late(&s, old);
    s.at(cx, 1600);
    // Coming back to the Thread is no asking to go on, and neither are the beats.
    for at in [2000, 3000] {
        s.at(cx, at);
    }
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len(), spoken().len()), (Phase::Paused(Pause::Device), 1, 0), "it waits, with the microphone shut");
    // The person goes on, in the strip: the next capture is for the input that is there now, and it sends nothing by being opened.
    s.press(cx, 3100, CallPanelEvent::Resume);
    s.at(cx, 3300);
    assert_eq!(s.phase(cx), Phase::Listening, "they asked for it");
    assert_eq!(s.mic.borrow().opened.len(), 2, "with a microphone of its own");
    assert!(spoken().is_empty(), "going on handed nothing over: {:?}", spoken());
    assert_eq!(s.snapshot(cx).kept.as_ref().map(|kept| kept.text.as_str()), Some(HEARD), "the first words stay in sight until something takes their place");
    // The old capture says once more what it had: the capture that listens is another, and the words are not its.
    tells_late(&s, old);
    s.at(cx, 3400);
    assert!(spoken().is_empty(), "{:?}", spoken());
    // What is said next goes once, whole, to the Thread of the call, and takes the place of the words that were kept.
    let went = s.speaks_free(cx, 3500, &NEXT_AS_HEARD, NEXT, 40_000);
    assert!(went < 40_000, "the phrase went");
    assert_eq!(messages_told(), vec![(the_thread_of_the_call(&s), NEXT.to_string())], "only what was said next, once");
    assert!(s.snapshot(cx).kept.is_none(), "the first words are not kept beside a phrase that was said: {:?}", s.snapshot(cx).kept.as_ref().map(|kept| kept.text.clone()));
    s.beats_until(cx, went + 100, went + 500);
    assert_eq!(spoken().len(), 1, "and the beats that follow send nothing");
    assert_eq!(s.draft_in(cx, PANE), draft, "the note in the field is as it was");
}
