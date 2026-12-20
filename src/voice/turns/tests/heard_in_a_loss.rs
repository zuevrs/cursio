//! Words that a talk had only partly heard when what it was said into was lost (`machine/goes_on.rs`, `keep_what_was_heard`; `machine/editing.rs`, `put_what_was_heard_in_the_message`): the first
//! words of what the person said, which no recognizer had said in full. They are the person's, and they are kept as text to write over by hand (`KeptWhy::Partial`), never as a phrase that is
//! whole: nothing sends them, not the loss, not a beat of the clock, not a resume, not a press on send again, and not anything that the old recognizer says late; and they are never put beside
//! words that were said in full, which are the phrase. The person writes them over (`Input::Edit`, which opens no microphone) and sends what they wrote, once, to the Thread that the call is with.
//! Run with no devices and a clock that only moves when the test says.

use super::super::*;
use super::fixtures::*;
use super::kept_in_a_loss::{opened, stands_by};
use super::next_phrase::{failed, gone, listening, waiting};

/// What the first talk had heard when its input went.
pub(super) const HEARD: &str = "open the settings";

pub(super) fn partly(text: &str) -> Option<Kept> {
    Some(Kept { text: text.into(), why: KeptWhy::Partial })
}

pub(super) fn typed(text: &str) -> Input {
    Input::Edited { text: text.into(), caret: text.len(), composing: false }
}

/// What the effects hand to the Thread.
pub(super) fn sends(effects: &[Effect]) -> Vec<&str> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Submit { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// A hands-free conversation whose first talk had heard `HEARD` and nothing more when its input went, and the recognizer that was lost.
fn lost_in_the_first_words() -> (Bench, CaptureId) {
    let (mut b, id) = listening();
    b.at(300, words(id, HEARD));
    let fx = b.at(700, Input::MicLost { capture: id, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
    (b, id)
}

/// What the recognizer that was lost says late, and the loss that is told again: nobody's words, and nothing is begun by them.
pub(super) fn late_words_of(b: &mut Bench, id: CaptureId, from: u64) {
    let late = [said(id, "Open the settings and quit."), Input::MicLost { capture: id, why: gone() }, words(id, "and quit"), failed(id, "late"), level(id, 0.9)];
    let before = b.m.ignored();
    for (n, input) in late.into_iter().enumerate() {
        let fx = b.at(from + 100 * n as u64, input);
        assert!(fx.is_empty(), "{fx:?}");
    }
    assert_eq!(b.m.ignored(), before + 5, "each was let go of and counted");
}

// What is kept, and what is not done with it.

#[test]
fn a_talk_that_loses_its_input_before_anything_was_said_in_full_keeps_the_first_words_as_text_to_write_over_and_sends_nothing() {
    let (mut b, id) = lost_in_the_first_words();
    let shown = b.snap(700);
    assert_eq!((shown.phase, shown.notice.clone(), shown.kept.clone()), (Phase::Paused(Pause::Device), Some(Notice::Failed(gone())), partly(HEARD)));
    assert_eq!(shown.kept_ways, KeptWays::default(), "half of a phrase is never offered to be sent as it is");
    assert!(shown.can_edit(), "the person may take it in hand, with no microphone");
    assert!(b.submitted().is_empty(), "the loss sends nothing");
    assert_eq!(b.m.unsent().as_deref(), Some(HEARD), "the end of the call would hand them to the field of the Thread, and not take them away");
    // However long the call stands still, nothing is begun and nothing goes.
    stands_by(&mut b, 1000);
    late_words_of(&mut b, id, 70_000);
    assert_eq!(b.snap(71_000).kept, partly(HEARD), "what came late is not put beside the words that were kept, and it replaces none of them");
    // A press on send again does not hand them over: not while the call stands still, and not once it is gone on with.
    assert!(b.at(72_000, Input::Resend).is_empty());
    assert!(b.at(72_100, Input::Resume).is_empty());
    let ignored = b.m.ignored();
    assert!(b.at(72_200, Input::Resend).is_empty());
    assert_eq!((b.m.ignored(), b.submitted().len()), (ignored + 1, 0));
}

#[test]
fn the_first_words_of_a_lost_talk_are_written_over_without_a_microphone_and_go_once_when_the_person_sends_them() {
    let (mut b, id) = lost_in_the_first_words();
    let asked = opened(&b);
    // The person takes them in hand: no microphone is asked for, and the failure that was told is told no more.
    assert!(b.at(5000, Input::Edit).is_empty());
    let shown = b.snap(5000);
    assert_eq!((shown.phase, shown.message.as_deref(), shown.kept.clone(), shown.notice.clone()), (Phase::Editing, Some(HEARD), None, None));
    assert!(!shown.can_edit() && !shown.listening);
    assert_eq!(opened(&b), asked, "writing over opens no microphone");
    // What came late from the recognizer that was lost, the beat of the clock, a resume and a press on send again send nothing and change nothing of the message.
    late_words_of(&mut b, id, 6000);
    for at in (10_000..70_000).step_by(5000) {
        assert!(b.at(at, Input::Tick).is_empty(), "at {at}");
    }
    assert!(b.at(70_000, Input::Resume).is_empty());
    assert!(b.at(70_100, Input::Resend).is_empty());
    assert_eq!((b.snap(70_200).message.as_deref(), b.phase(), b.submitted().len(), opened(&b)), (Some(HEARD), Phase::Editing, 0, asked));
    // The person writes on, and sends: once, and what they wrote.
    b.at(80_000, typed("open the settings and the theme"));
    let fx = b.at(80_100, Input::Send);
    assert_eq!(sends(&fx), ["open the settings and the theme"], "{fx:?}");
    assert!(b.at(80_200, Input::Send).is_empty(), "a second press sends nothing");
    assert!(b.at(80_300, Input::Resend).is_empty());
    assert_eq!((b.submitted().len(), opened(&b)), (1, asked));
    assert_eq!(b.m.unsent(), None, "nothing is left to give back");
}

#[test]
fn the_first_words_of_a_lost_talk_go_to_the_thread_the_call_is_with_and_to_no_other() {
    let (mut b, _) = lost_in_the_first_words();
    b.at(1000, Input::Edit);
    b.at(1100, typed("open the settings please"));
    // The person is in another Thread when they press: it is not the one that the call is with, and nothing is handed to it.
    let other = Binding { thread: 8, ..binding(Agent::Claude) };
    b.at(2000, Input::Look(Look { binding: Some(other), facts: Facts::open() }));
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert!(b.at(2100, Input::Send).is_empty());
    assert!(b.at(2200, Input::Resume).is_empty(), "the call does not go on in a Thread that is not its own");
    assert!(b.submitted().is_empty());
    // Back in the Thread of the call, the person goes on, and the message is where they left it.
    b.at(3000, Input::Look(open_look(Agent::Claude)));
    assert!(b.at(3100, Input::Resume).is_empty());
    let shown = b.snap(3100);
    assert_eq!((shown.phase, shown.message.as_deref()), (Phase::Editing, Some("open the settings please")));
    let fx = b.at(3200, Input::Send);
    assert_eq!(sends(&fx), ["open the settings please"], "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_call_that_is_resumed_instead_listens_again_and_what_is_said_next_takes_the_place_of_the_first_words_and_goes_once() {
    let (mut b, id) = lost_in_the_first_words();
    // The person goes on, and the next capture is for the input that is there now.
    let mut fx = b.at(5000, Input::Resume);
    fx.extend(b.at(5100, Input::Tick));
    assert!(sends(&fx).is_empty(), "going on sends nothing: {fx:?}");
    let fresh = b.id();
    assert_ne!(fresh, id);
    assert_eq!(opened(&b), 2);
    assert_eq!(b.snap(5100).kept, partly(HEARD), "the first words stay in sight until something takes their place");
    assert!(b.submitted().is_empty(), "going on sent nothing");
    b.at(5400, words(fresh, "check the docs"));
    b.at(6800, Input::Tick);
    b.at(8800, Input::Tick);
    let fx = b.at(8900, said(fresh, "Check the docs."));
    let sent: Vec<_> = sends(&fx).into_iter().chain(sends(&b.at(9000, Input::Tick))).map(str::to_string).collect();
    assert_eq!(sent, ["Check the docs."], "{fx:?}");
    assert_eq!(b.snap(9100).kept, None, "what was said next took the place of the words that were only partly heard");
    assert_eq!(b.submitted().len(), 1, "the first words never went, and what was said goes once");
}

#[test]
fn words_that_were_only_partly_heard_never_take_the_place_of_words_that_were_said_in_full() {
    // A phrase said in full is kept when the microphone is taken; the person starts listening again by hand, says something, and the microphone goes again before anything is whole. What is kept
    // is still the phrase, and it is not put together with half of what came after it.
    let (mut b, _, second) = waiting();
    b.at(2000, Input::MicTaken(true));
    let shown = b.snap(2000);
    assert_eq!(shown.kept.as_ref().map(|kept| (kept.text.as_str(), kept.why.clone())), Some(("Open the settings.", KeptWhy::NotSent(Refusal::Declined(String::new())))));
    assert_eq!(b.at(2100, Input::MicTaken(false)), vec![]);
    let fresh = opened_by(&b.at(3000, Input::Listen));
    assert_ne!(fresh, second);
    b.at(3300, words(fresh, "and then the"));
    let fx = b.at(3600, Input::MicLost { capture: fresh, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(fresh)], "{fx:?}");
    assert_eq!(b.snap(3600).kept, shown.kept, "the phrase that was said in full is what is kept, and half of what followed is not put beside it");
    assert!(b.submitted().is_empty());
}

// The talk of a message that is being put together.

#[test]
fn an_input_that_is_lost_under_a_message_that_is_put_together_puts_what_was_heard_into_it_and_keeps_what_was_typed() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Edit);
    b.at(100, typed("fix the"));
    let fx = b.at(200, Input::Listen);
    let id = opened_by(&fx);
    b.at(600, words(id, "failing tests"));
    let fx = b.at(900, Input::MicLost { capture: id, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
    let shown = b.snap(900);
    assert_eq!((shown.phase, shown.message.as_deref(), shown.kept), (Phase::Paused(Pause::Device), Some("fix the failing tests"), None), "what was typed is kept, and what was heard is in it to be written over");
    assert!(b.submitted().is_empty());
    late_words_of(&mut b, id, 1000);
    assert_eq!(b.snap(2000).message.as_deref(), Some("fix the failing tests"), "what came late is not put in a second time");
    // The person goes on where they were, and the message is theirs to send, once.
    assert!(b.at(3000, Input::Resume).is_empty());
    assert_eq!((b.phase(), b.snap(3000).message.as_deref()), (Phase::Editing, Some("fix the failing tests")));
    let fx = b.at(3100, Input::Send);
    assert_eq!(sends(&fx), ["fix the failing tests"], "{fx:?}");
    assert!(b.at(3200, Input::Send).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn an_input_that_is_lost_under_the_key_while_a_message_is_put_together_puts_in_what_was_said_in_full_or_else_what_was_heard_once() {
    // The key holds the talk of a message that has "please" in it. The recognizer says its last words by itself and they wait for the key to be let go: the loss must not take them away, and the key
    // that is let go after it must not put them in a second time. Where the recognizer had said nothing in full, what it had heard so far goes in instead.
    for (said_in_full, expected) in [(true, "please Run the tests."), (false, "please run the tests")] {
        let mut b = Bench::new(Config::default());
        b.at(0, Input::Edit);
        b.at(100, typed("please"));
        b.at(200, down());
        let id = b.id();
        b.at(600, words(id, "run the tests"));
        if said_in_full {
            b.at(900, said(id, "Run the tests."));
            assert_eq!(b.snap(900).message.as_deref(), Some("please"), "the last words wait for the key to be let go");
        }
        let fx = b.at(1000, Input::MicLost { capture: id, why: gone() });
        assert_eq!(fx, vec![Effect::Cancel(id)], "{said_in_full}: {fx:?}");
        assert_eq!(b.snap(1000).message.as_deref(), Some(expected), "{said_in_full}");
        assert!(b.at(1100, Input::KeyUp).is_empty(), "{said_in_full}: the key that is let go puts nothing in a second time");
        assert_eq!(b.snap(1200).message.as_deref(), Some(expected), "{said_in_full}");
        assert!(b.submitted().is_empty(), "{said_in_full}");
        let fx = b.at(1300, Input::Send);
        assert_eq!(sends(&fx), [expected], "{said_in_full}: {fx:?}");
    }
}

pub(super) fn opened_by(fx: &[Effect]) -> CaptureId {
    fx.iter().find_map(|effect| if let Effect::Open { id } = effect { Some(*id) } else { None }).expect("a microphone was asked for")
}

// What the strip may offer, and what the engine then does.

#[test]
fn the_strip_offers_to_write_words_over_only_where_asking_takes_them_in_hand_and_opens_no_microphone() {
    // (what is kept, whether the person may be offered the way, and whether the engine then puts them in a message)
    let mut cases: Vec<(&str, Bench, bool)> = Vec::new();
    let (b, _) = lost_in_the_first_words();
    cases.push(("partly heard, input lost", b, true));
    let (mut b, id) = listening();
    b.at(300, words(id, HEARD));
    b.at(500, Input::MicTaken(true));
    cases.push(("partly heard, microphone taken", b, true));
    let (mut b, _, second) = waiting();
    b.at(2000, Input::MicLost { capture: second, why: gone() });
    cases.push(("said in full, input lost", b, true));
    let (mut b, _, _) = waiting();
    b.at(2000, Input::Access(Err("Microphone access is off in System Settings".into())));
    cases.push(("said in full, leave taken back", b, true));
    let (mut b, id) = listening();
    b.at(500, Input::MicLost { capture: id, why: gone() });
    cases.push(("nothing heard, input lost", b, false));
    let (mut b, _) = listening();
    b.at(500, Input::Pause);
    cases.push(("nothing heard, paused by the person", b, false));
    let (b, _) = listening();
    cases.push(("listening, nothing heard yet", b, false));
    let (mut b, id) = listening();
    b.at(300, words(id, HEARD));
    cases.push(("listening, words come", b, true));
    for (what, mut b, edits) in cases {
        let shown = b.snap(1000);
        assert_eq!(shown.can_edit(), edits, "{what}: {shown:?}");
        let asked = opened(&b);
        let fx = b.at(1100, Input::Edit);
        if shown.can_edit() {
            assert_eq!(b.phase(), Phase::Editing, "{what}: what the strip offers is taken in hand");
            assert!(fx.iter().all(|effect| !matches!(effect, Effect::Open { .. })), "{what}: {fx:?}");
            assert_eq!(opened(&b), asked, "{what}");
        } else if matches!(shown.phase, Phase::Paused(_)) {
            assert_eq!(b.phase(), shown.phase, "{what}: where nothing is offered, nothing is taken in hand");
        }
        assert!(b.submitted().is_empty(), "{what}: writing over sends nothing");
    }
}
