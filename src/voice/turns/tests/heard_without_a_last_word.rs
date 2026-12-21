//! The first words of a talk when a recognizer ends it with nothing to say, or when the call stands still without the person asking (`machine.rs`: `finished`, `failed`, `pause`, the wait for the last
//! words in `tick`; `machine/goes_on.rs`: `keep_as_heard`): a talk whose last words come empty or never come, a recognizer that fails after the first words, a window that is left, a machine that sleeps.
//! What a recognizer had heard so far is no phrase and none of these sends it, but none loses it without a trace either: it is kept as text to write over by hand (`KeptWhy::Partial`), or put in
//! the message of a person who asked to write (`machine/editing.rs`: `heard_to_write_over`), and what was said in full is kept as words that did not go are. The person's own pause keeps nothing. The person comes back to the same Thread, writes the words over (`Input::Edit`, which opens no
//! microphone) and sends them once; what is said after goes once, and what an old recognizer says late changes nothing. Run with no devices and a clock that only moves when the test says. The words
//! are made up for the tests, and nothing here says what a recognizer does with a real voice.

use super::super::*;
use super::fixtures::*;
use super::heard_in_a_loss::{HEARD, late_words_of, opened_by, partly, sends, typed};
use super::kept_in_a_loss::{opened, stands_by};
use super::next_phrase::{failed, goes, listening, waiting};

const EDITED: &str = "open the settings page";

/// What the call asked for, in order, as plain words and the numbers of its captures, and none of what was said: which microphone it opened, asked for its last words and let go of, and how many
/// messages it handed over.
fn course(b: &Bench) -> Vec<String> {
    b.log
        .iter()
        .filter_map(|effect| match effect {
            Effect::Open { id } => Some(format!("open {id:?}")),
            Effect::Stop(id) => Some(format!("stop {id:?}")),
            Effect::Cancel(id) => Some(format!("cancel {id:?}")),
            Effect::Submit { .. } => Some("submit".to_string()),
            _ => None,
        })
        .collect()
}

/// The Thread takes the message that went last, and the agent replies; the reply is said to its end.
fn answered(b: &mut Bench, from: u64, reply: &str) {
    let turn = b.submitted().last().map(|(turn, _)| *turn).expect("a message went");
    b.at(from, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(from + 100, Input::Saw(Seen::Took { turn, queued: false }));
    let fx = b.at(from + 200, Input::Saw(Seen::Replied { turn, text: reply.into() }));
    if let Some(Effect::Speak { id, .. }) = fx.iter().find(|effect| matches!(effect, Effect::Speak { .. })) {
        b.at(from + 1200, Input::Spoke { speech: *id, how: Spoke::Finished });
    }
}

/// The next phrase of a call that listens, said at once by the capture that was just opened (a talk of less than a second is not gone on over), with its grace period let to run out. What went.
fn says_next(b: &mut Bench, id: CaptureId, from: u64, phrase: &str) -> Vec<Effect> {
    b.at(from, words(id, &phrase.to_lowercase()));
    b.at(from + 300, said(id, phrase));
    b.at(from + 2400, Input::Tick)
}

/// What was handed to the Thread, in order.
fn went(b: &Bench) -> Vec<String> {
    b.submitted().into_iter().map(|(_, text)| text).collect()
}

// A talk whose last words come empty, or never come.

#[test]
fn a_last_word_that_comes_empty_after_the_first_words_keeps_them_to_write_over_and_the_person_sends_what_they_wrote_once() {
    let (mut b, first) = listening();
    b.at(300, words(first, HEARD));
    // The recognizer ends by itself sixteen seconds in with nothing to say; the thirty seconds after which hands-free gives up on a quiet room are far.
    let fx = b.at(16_000, said(first, ""));
    assert_eq!(fx, vec![Effect::Cancel(first)], "{fx:?}");
    let shown = b.snap(16_000);
    assert_eq!((shown.phase, shown.notice.clone(), shown.kept.clone()), (Phase::Idle, Some(Notice::HeardNothing), partly(HEARD)));
    assert_eq!(shown.kept_ways, KeptWays::default(), "half of a phrase is never offered to be sent as it is");
    assert!(shown.can_edit() && b.submitted().is_empty(), "it can be taken in hand, and nothing went");
    // Hands-free listens again, and what the recognizer that ended says late is nobody's.
    let second = opened_by(&b.at(16_100, Input::Tick));
    assert_ne!(second, first);
    late_words_of(&mut b, first, 17_000);
    let shown = b.snap(18_000);
    assert_eq!((shown.phase, shown.kept.clone()), (Phase::Listening, partly(HEARD)), "what came late changed nothing");
    assert!(shown.can_edit(), "the first words are offered while the call listens again, or nothing would give them back");
    // The person takes them in hand while it listens: the microphone that is open is asked for its last words, and none is begun.
    let asked = opened(&b);
    let fx = b.at(18_100, Input::Edit);
    assert_eq!(fx, vec![Effect::Stop(second)], "{fx:?}");
    let shown = b.snap(18_100);
    assert_eq!((shown.phase, shown.message.as_deref(), shown.kept), (Phase::Editing, Some(HEARD), None));
    assert_eq!(opened(&b), asked);
    // The talk that was begun last ends with nothing too: the message is where it was, and nothing goes by itself.
    assert!(b.at(18_300, said(second, "")).is_empty());
    for at in (20_000..80_000).step_by(5000) {
        assert!(b.at(at, Input::Tick).is_empty(), "at {at}");
    }
    assert_eq!((b.snap(80_000).message.as_deref(), b.submitted().len()), (Some(HEARD), 0));
    b.at(81_000, typed(EDITED));
    let fx = b.at(81_100, Input::Send);
    assert_eq!(sends(&fx), [EDITED], "{fx:?}");
    assert!(b.at(81_200, Input::Send).is_empty(), "a second press sends nothing");
    // The reply is read, the call listens as it did, and a new phrase goes once and is answered.
    answered(&mut b, 82_000, "Opened.");
    let third = opened_by(&b.at(90_000, Input::Tick));
    let fx = says_next(&mut b, third, 90_100, "Check the docs.");
    assert!(goes(&fx, third, "Check the docs."), "{fx:?}");
    answered(&mut b, 95_000, "Checked.");
    assert_eq!(went(&b), [EDITED, "Check the docs."], "one message for each thing the person sent");
    assert_eq!(b.snap(96_000).kept, None);
    assert_eq!(
        course(&b),
        [format!("open {first:?}"), format!("cancel {first:?}"), format!("open {second:?}"), format!("stop {second:?}"), "submit".into(), format!("open {third:?}"), format!("cancel {third:?}"), "submit".into()],
        "the order of what the call asked for, and of what it handed over"
    );
}

/// A phrase of eight seconds as the recognizer showed it: made up for the test, shown at 11.2, 14.0 and 17.4 seconds into the talk.
const LONG: &str = "open the settings page and then check the build log for the failing test now";

/// A hands-free talk that was shown `LONG` as it came, and when the call asked for its last words (it waits out the quiet and the grace period for that).
fn long_phrase_asked_for(b: &mut Bench, id: CaptureId) -> u64 {
    b.at(11_200, words(id, "open the settings page and"));
    b.at(14_000, words(id, "open the settings page and then check the build"));
    b.at(17_400, words(id, LONG));
    for at in (17_500..30_000).step_by(100) {
        let fx = b.at(at, Input::Tick);
        if fx.contains(&Effect::Stop(id)) {
            return at;
        }
        assert!(fx.is_empty(), "at {at}: {fx:?}");
    }
    panic!("the last words were never asked for");
}

#[test]
fn a_long_phrase_whose_last_words_come_empty_is_kept_or_written_over_whole_and_neither_it_nor_a_part_of_it_is_sent() {
    // Not asked to write: what was heard is kept to write over, what comes late is nobody's, and the phrase that is said next goes once, alone.
    let (mut b, first) = listening();
    let stop = long_phrase_asked_for(&mut b, first);
    assert_eq!(b.phase(), Phase::Finalizing);
    assert!(b.at(stop + 1500, said(first, "")).is_empty());
    let shown = b.snap(stop + 1500);
    assert_eq!((shown.phase, shown.notice.clone(), shown.kept.clone()), (Phase::Idle, Some(Notice::HeardNothing), partly(LONG)));
    assert_eq!(shown.kept_ways, KeptWays::default(), "no way to send it as it is");
    assert!(shown.can_edit() && b.submitted().is_empty());
    late_words_of(&mut b, first, stop + 1600);
    assert_eq!(b.snap(stop + 2100).kept, partly(LONG), "what came late changed nothing");
    let second = opened_by(&b.at(stop + 2200, Input::Tick));
    let fx = says_next(&mut b, second, stop + 2300, "Check the docs.");
    assert!(goes(&fx, second, "Check the docs."), "{fx:?}");
    assert_eq!(went(&b), ["Check the docs."], "the next phrase goes once, alone");
    assert_eq!(b.snap(stop + 6000).kept, None, "and it takes the place of the words that were kept");
    // Asked to write while the last words are asked for: the words that were heard are not text while the talk is open, and are the message when its last words come empty.
    let (mut b, first) = listening();
    let stop = long_phrase_asked_for(&mut b, first);
    assert!(b.at(stop + 500, Input::Edit).is_empty(), "they were asked for already");
    let shown = b.snap(stop + 500);
    assert_eq!((shown.phase, shown.message.as_deref(), shown.words.as_str()), (Phase::Editing, Some(""), LONG), "shown as heard, and not yet text");
    assert!(b.at(stop + 1500, said(first, "")).is_empty());
    let shown = b.snap(stop + 1500);
    assert_eq!((shown.phase, shown.message.as_deref(), shown.notice, shown.kept), (Phase::Editing, Some(LONG), None, None), "they are the person's, to write over");
    assert!(b.submitted().is_empty(), "nothing went");
    late_words_of(&mut b, first, stop + 1600);
    assert_eq!(b.snap(stop + 2100).message.as_deref(), Some(LONG), "what came late changed nothing");
    b.at(stop + 3000, typed(EDITED));
    let fx = b.at(stop + 3100, Input::Send);
    assert_eq!(sends(&fx), [EDITED], "{fx:?}");
    assert!(b.at(stop + 3200, Input::Send).is_empty(), "a second press sends nothing");
    // A send that waits for the last words sends what was written and never a part of what was said.
    let (mut b, first) = listening();
    let stop = long_phrase_asked_for(&mut b, first);
    b.at(stop + 400, Input::Edit);
    b.at(stop + 500, typed("ok go"));
    assert!(b.at(stop + 600, Input::Send).is_empty(), "it waits for the last words");
    let fx = b.at(stop + 1500, said(first, ""));
    assert_eq!(sends(&fx), ["ok go"], "{fx:?}");
    assert_eq!(went(&b), ["ok go"]);
}

#[test]
fn a_recognizer_whose_last_words_never_come_leaves_the_first_words_kept_and_sends_nothing() {
    let (mut b, id) = listening();
    b.at(300, words(id, HEARD));
    // The quiet that ends a phrase, the grace period, and the five seconds that the last words are given.
    assert!(b.at(1500, Input::Tick).is_empty());
    assert_eq!(b.at(3500, Input::Tick), vec![Effect::Stop(id)]);
    assert_eq!(b.at(8500, Input::Tick), vec![Effect::Cancel(id)]);
    let shown = b.snap(8500);
    assert_eq!((shown.phase, shown.notice.clone(), shown.kept.clone(), shown.armed), (Phase::Idle, Some(Notice::DidNotFinish), partly(HEARD), false));
    assert!(shown.can_edit());
    // The last words that come after all are nobody's.
    assert!(b.at(9000, said(id, "Open the settings.")).is_empty());
    stands_by(&mut b, 10_000);
    assert!(b.submitted().is_empty());
    assert!(b.at(70_000, Input::Edit).is_empty());
    assert_eq!(b.snap(70_000).message.as_deref(), Some(HEARD));
    b.at(70_100, typed(EDITED));
    assert_eq!(sends(&b.at(70_200, Input::Send)), [EDITED]);
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_recognizer_that_fails_after_the_first_words_leaves_them_kept_and_the_call_does_not_listen_again_by_itself() {
    let (mut b, id) = listening();
    b.at(300, words(id, HEARD));
    let fx = b.at(5000, failed(id, "The recognizer stopped"));
    assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
    let shown = b.snap(5000);
    assert_eq!(
        (shown.phase, shown.notice.clone(), shown.kept.clone(), shown.armed),
        (Phase::Idle, Some(Notice::Failed("The recognizer stopped".into())), partly(HEARD), false)
    );
    stands_by(&mut b, 6000);
    assert_eq!((b.submitted().len(), opened(&b)), (0, 1), "nothing went and nothing was begun behind the person's back");
}

#[test]
fn a_talk_by_the_key_whose_last_words_come_empty_keeps_the_first_words_to_write_over_too() {
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, HEARD));
    b.at(900, Input::KeyUp);
    assert!(b.at(1000, said(id, "  ")).is_empty());
    let shown = b.snap(1000);
    assert_eq!((shown.phase, shown.notice.clone(), shown.kept.clone()), (Phase::Idle, Some(Notice::HeardNothing), partly(HEARD)));
    assert!(shown.can_edit() && b.submitted().is_empty());
    assert!(b.at(1100, Input::Edit).is_empty());
    assert_eq!(b.snap(1100).message.as_deref(), Some(HEARD));
    b.at(1200, typed(EDITED));
    assert_eq!(sends(&b.at(1300, Input::Send)), [EDITED]);
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_talk_that_heard_nothing_keeps_nothing_and_neither_does_a_window_that_is_left_under_it() {
    let (mut b, id) = listening();
    assert_eq!(b.at(5000, said(id, "")), vec![Effect::Cancel(id)]);
    assert_eq!(b.snap(5000).kept, None);
    let (mut b, id) = listening();
    assert_eq!(b.at(5000, Input::Focus(false)), vec![Effect::Cancel(id)]);
    let shown = b.snap(5000);
    assert_eq!((shown.phase, shown.kept.clone(), shown.can_edit()), (Phase::Paused(Pause::Inactive), None, false));
}

#[test]
fn first_words_that_are_heard_later_take_the_place_of_first_words_that_were_kept_and_never_the_place_of_words_that_wait() {
    let (mut b, first) = listening();
    b.at(300, words(first, "open the"));
    b.at(16_000, said(first, ""));
    assert_eq!(b.snap(16_000).kept, partly("open the"));
    let second = opened_by(&b.at(16_100, Input::Tick));
    b.at(16_400, words(second, HEARD));
    b.at(17_000, Input::Focus(false));
    assert_eq!(b.snap(17_000).kept, partly(HEARD), "the newer first words are the ones that are kept");
    // Words that wait for the person, said in full, are never taken away by first words.
    let (mut b, _, _) = waiting();
    b.at(2000, Input::MicTaken(true));
    let waits = b.snap(2000).kept;
    assert!(matches!(&waits, Some(Kept { why: KeptWhy::NotSent(_), .. })), "{waits:?}");
    b.at(2100, Input::MicTaken(false));
    let third = opened_by(&b.at(3000, Input::Listen));
    b.at(3300, words(third, "and then the"));
    let fx = b.at(3600, Input::Focus(false));
    assert_eq!(fx, vec![Effect::Cancel(third)], "{fx:?}");
    assert_eq!(b.snap(3600).kept, waits);
}

// A window that is left, a machine that sleeps, a pause that was asked for.

#[test]
fn a_window_that_is_left_under_the_first_words_keeps_them_and_the_person_comes_back_to_write_them_over_and_send_them_once() {
    let (mut b, first) = listening();
    b.at(300, words(first, HEARD));
    // The window is left: the call stands still because of that, and the pause says so, which a pause that was asked for does not.
    let fx = b.at(5000, Input::Focus(false));
    assert_eq!(fx, vec![Effect::Cancel(first)], "{fx:?}");
    let shown = b.snap(5000);
    assert_eq!((shown.phase, shown.notice.clone(), shown.kept.clone()), (Phase::Paused(Pause::Inactive), None, partly(HEARD)));
    assert_eq!(shown.kept_ways, KeptWays::default());
    assert!(shown.can_edit() && b.submitted().is_empty());
    // However long it stands still nothing is begun and nothing goes, and what the recognizer that was let go of says late is nobody's.
    late_words_of(&mut b, first, 6000);
    stands_by(&mut b, 10_000);
    assert_eq!((b.snap(70_000).kept, opened(&b)), (partly(HEARD), 1));
    // Back in the same Thread. Coming back is no asking to go on, and the words are still there.
    assert!(b.at(80_000, Input::Focus(true)).is_empty());
    assert!(b.at(80_050, Input::Look(open_look(Agent::Claude))).is_empty());
    let shown = b.snap(80_100);
    assert_eq!((shown.phase, shown.kept.clone()), (Phase::Paused(Pause::Inactive), partly(HEARD)));
    assert!(b.at(80_200, Input::Resend).is_empty(), "half of a phrase is not sent as it is");
    // The person takes them in hand: no microphone is asked for, and what is late is still nobody's.
    assert!(b.at(80_300, Input::Edit).is_empty());
    let shown = b.snap(80_300);
    assert_eq!((shown.phase, shown.message.as_deref(), shown.kept), (Phase::Editing, Some(HEARD), None));
    late_words_of(&mut b, first, 81_000);
    assert_eq!(opened(&b), 1);
    b.at(82_000, typed(EDITED));
    let fx = b.at(82_100, Input::Send);
    assert_eq!(sends(&fx), [EDITED], "{fx:?}");
    assert!(b.at(82_200, Input::Send).is_empty());
    answered(&mut b, 83_000, "Opened.");
    // It was paused, and going on is the person's own press: it did not listen by itself after the reply.
    stands_by(&mut b, 90_000);
    let shown = b.snap(150_000);
    assert_eq!((shown.phase, shown.armed, opened(&b)), (Phase::Idle, false, 1));
    let second = opened_by(&b.at(160_000, Input::Listen));
    let fx = says_next(&mut b, second, 160_100, "Check the docs.");
    assert!(goes(&fx, second, "Check the docs."), "{fx:?}");
    answered(&mut b, 165_000, "Checked.");
    assert_eq!(went(&b), [EDITED, "Check the docs."], "one message for each thing the person sent");
    assert_eq!(
        course(&b),
        [format!("open {first:?}"), format!("cancel {first:?}"), "submit".into(), format!("open {second:?}"), format!("cancel {second:?}"), "submit".into()],
        "the order of what the call asked for, and of what it handed over"
    );
}

#[test]
fn a_call_that_is_resumed_after_a_window_was_left_listens_again_and_the_next_phrase_takes_the_place_of_the_first_words_and_goes_once() {
    let (mut b, first) = listening();
    b.at(300, words(first, HEARD));
    b.at(5000, Input::Focus(false));
    b.at(6000, Input::Focus(true));
    let fx = b.at(6100, Input::Resume);
    assert!(sends(&fx).is_empty(), "going on sends nothing: {fx:?}");
    // What the recognizer that was let go of says late is nobody's, whether or not the next one is open.
    late_words_of(&mut b, first, 6200);
    let second = opened_by(&b.at(6700, Input::Tick));
    assert_ne!(second, first);
    let shown = b.snap(6800);
    assert_eq!((shown.phase, shown.kept.clone()), (Phase::Listening, partly(HEARD)), "the first words stay in sight until something takes their place");
    assert!(shown.can_edit());
    let fx = says_next(&mut b, second, 6900, "Check the docs.");
    assert!(goes(&fx, second, "Check the docs."), "{fx:?}");
    assert_eq!(b.snap(10_000).kept, None, "what was said next took the place of the first words");
    assert_eq!(went(&b), ["Check the docs."], "and went once");
}

#[test]
fn only_a_window_that_is_left_or_a_machine_that_sleeps_keeps_the_first_words_and_each_pause_says_which_it_is() {
    // (what happens, the pause that it is, whether the first words are kept)
    let cases = [(Input::Focus(false), Pause::Inactive, true), (Input::Sleep, Pause::Sleep, true), (Input::Pause, Pause::Person, false)];
    for (what, why, keeps) in cases {
        let (mut b, first) = listening();
        b.at(300, words(first, HEARD));
        let fx = b.at(5000, what.clone());
        assert_eq!(fx, vec![Effect::Cancel(first)], "{what:?}: {fx:?}");
        let shown = b.snap(5000);
        assert_eq!(shown.phase, Phase::Paused(why), "{what:?}");
        assert_eq!(shown.kept, if keeps { partly(HEARD) } else { None }, "{what:?}");
        assert_eq!(shown.can_edit(), keeps, "{what:?}: the person is offered what the engine takes in hand");
        let fx = b.at(5100, Input::Edit);
        assert!(fx.is_empty(), "{what:?}: asking opens no microphone: {fx:?}");
        assert_eq!(b.phase(), if keeps { Phase::Editing } else { Phase::Paused(why) }, "{what:?}");
        assert!(b.submitted().is_empty(), "{what:?}");
    }
}

#[test]
fn a_phrase_that_waits_to_go_when_the_window_is_left_is_kept_whole_and_half_of_what_came_after_it_is_not_put_beside_it() {
    let (mut b, _, second) = waiting();
    b.at(2000, words(second, "and then the"));
    let fx = b.at(2100, Input::Focus(false));
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let phrase = Some(Kept { text: "Open the settings.".into(), why: KeptWhy::NotSent(Refusal::Declined(String::new())) });
    let shown = b.snap(2100);
    assert_eq!((shown.phase, shown.kept.clone()), (Phase::Paused(Pause::Inactive), phrase.clone()));
    assert!(b.submitted().is_empty());
    // Back, and gone on with: the phrase is not listened over, it is offered once, and it goes once when the person says so.
    b.at(3000, Input::Focus(true));
    b.at(3100, Input::Resume);
    assert_eq!((b.phase(), b.snap(3100).kept), (Phase::Idle, phrase));
    stands_by(&mut b, 4000);
    let fx = b.at(70_000, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "Open the settings."), "{fx:?}");
    assert!(b.at(70_100, Input::Resend).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

// A talk that is part of a message that is put together.

#[test]
fn a_window_that_is_left_under_a_message_that_is_put_together_puts_what_was_heard_into_it_and_keeps_what_was_typed() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Edit);
    b.at(100, typed("fix the"));
    let id = opened_by(&b.at(200, Input::Listen));
    b.at(600, words(id, "failing tests"));
    let fx = b.at(900, Input::Focus(false));
    assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
    let shown = b.snap(900);
    assert_eq!(
        (shown.phase, shown.message.as_deref(), shown.kept),
        (Phase::Paused(Pause::Inactive), Some("fix the failing tests"), None),
        "what was typed is kept, and what was heard is in it to be written over"
    );
    assert!(b.submitted().is_empty());
    late_words_of(&mut b, id, 1000);
    assert_eq!(b.snap(2000).message.as_deref(), Some("fix the failing tests"), "what came late is not put in a second time");
    // Back at the Thread, the person goes on where they were: the message is theirs to send, once.
    b.at(3000, Input::Focus(true));
    assert!(b.at(3100, Input::Resume).is_empty());
    assert_eq!((b.phase(), b.snap(3100).message.as_deref()), (Phase::Editing, Some("fix the failing tests")));
    let fx = b.at(3200, Input::Send);
    assert_eq!(sends(&fx), ["fix the failing tests"], "{fx:?}");
    assert!(b.at(3300, Input::Send).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_recognizer_that_fails_under_a_message_that_is_put_together_puts_what_was_heard_into_it_too() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Edit);
    b.at(100, typed("fix the"));
    let id = opened_by(&b.at(200, Input::Listen));
    b.at(600, words(id, "failing tests"));
    let fx = b.at(900, failed(id, "The recognizer stopped"));
    assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
    let shown = b.snap(900);
    assert_eq!((shown.phase, shown.message.as_deref(), shown.kept), (Phase::Editing, Some("fix the failing tests"), None));
    assert!(b.submitted().is_empty());
    // The message is the person's to send, once, and nothing was begun behind their back.
    let before = opened(&b);
    for at in (2000..40_000).step_by(5000) {
        assert!(b.at(at, Input::Tick).is_empty(), "at {at}");
    }
    assert_eq!((opened(&b), b.submitted().len()), (before, 0));
    let fx = b.at(41_000, Input::Send);
    assert_eq!(sends(&fx), ["fix the failing tests"], "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}

// A phrase that was about to go, whose recognizer is asked for its last words and says nothing.

#[test]
fn a_phrase_that_goes_by_itself_and_the_next_whose_last_words_come_empty_after_the_ask_send_one_message_and_keep_the_other_to_write_over() {
    let (mut b, first) = listening();
    // The first phrase is said and goes by itself once its grace period is out: the way a hands-free call is meant to go.
    let fx = says_next(&mut b, first, 100, "Open the settings.");
    assert!(goes(&fx, first, "Open the settings."), "{fx:?}");
    answered(&mut b, 5000, "Opened.");
    let second = opened_by(&b.at(9000, Input::Tick));
    // The second is only begun: its first words are heard, the quiet that ends a phrase puts it where it waits to go, and when its grace period is out the recognizer is asked for its last words.
    b.at(9100, words(second, HEARD));
    assert!(b.at(10_300, Input::Tick).is_empty());
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.at(12_300, Input::Tick), vec![Effect::Stop(second)]);
    assert_eq!(b.phase(), Phase::Finalizing);
    // It answers with nothing at all: nothing is sent, and the first words are not lost.
    let fx = b.at(12_500, said(second, ""));
    assert!(sends(&fx).is_empty(), "{fx:?}");
    let shown = b.snap(12_500);
    assert_eq!((shown.phase, shown.notice.clone(), shown.kept.clone()), (Phase::Idle, Some(Notice::HeardNothing), partly(HEARD)));
    assert!(shown.can_edit());
    assert_eq!(went(&b), ["Open the settings."], "one message, and it is the first phrase");
    // The call listens again by itself; the person writes the kept words over and sends them, once, and the answer is read.
    let third = opened_by(&b.at(12_600, Input::Tick));
    assert_ne!(third, second);
    let fx = b.at(13_000, Input::Edit);
    assert_eq!(fx, vec![Effect::Stop(third)], "{fx:?}");
    assert_eq!((b.phase(), b.snap(13_000).message.as_deref()), (Phase::Editing, Some(HEARD)));
    // The microphone that was open is asked for its last words and has none; a send waits for them, and the message is where it was.
    assert!(b.at(13_050, said(third, "")).is_empty());
    b.at(13_100, typed(EDITED));
    let fx = b.at(13_200, Input::Send);
    assert_eq!(sends(&fx), [EDITED], "{fx:?}");
    assert!(b.at(13_300, Input::Send).is_empty(), "a second press sends nothing");
    answered(&mut b, 14_000, "Opened the page.");
    assert_eq!(went(&b), ["Open the settings.", EDITED], "each thing the person sent went once, in its turn");
    assert_eq!(b.snap(15_000).kept, None);
}
