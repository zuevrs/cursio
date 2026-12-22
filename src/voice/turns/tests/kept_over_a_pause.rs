//! What a hands-free talk keeps when the call stands still without the person asking, after first words that came to nothing or while a phrase waits to go, and what the person has to do to go on
//! (`machine.rs`: `pause`, `looked`; `machine/goes_on.rs`: `keep_what_was_said_in_full`, `keep_what_was_said_to_a_thread_that_moved`, `keep_what_was_said_to_a_thread_out_of_reach`; `machine/held.rs`:
//! `failed_under_the_key`). A recognizer that ended with nothing to say leaves the first words it heard as text to write over (`KeptWhy::Partial`); they are never sent by anything but the person's own
//! Send. A phrase that was said in full after them is the newest thing the person said, so it is kept in their place whichever way the call is made to stand still (a window that is left, a machine that
//! sleeps, a microphone that goes, a leave that is taken back, a Thread that is moved or whose link is down), and words that wait for an agent at work stay in front of it as one text. A recognizer that
//! fails after its own last words takes none of them back. Run with no devices and a clock that only moves when the test says. The words are made up for the tests, and nothing here says what a
//! recognizer does with a real voice or what a real connection does when it drops.

use super::super::*;
use super::fixtures::*;
use super::heard_in_a_loss::{HEARD, opened_by, partly, sends, typed};
use super::kept_in_a_loss::{opened, stands_by};
use super::next_phrase::{failed, gone, listening, waiting};
use crate::speech::Trouble;

/// What `waiting` has said in full.
const PHRASE: &str = "Open the settings.";
/// What is said in full after it, or after first words that came to nothing.
const NEXT: &str = "Check the docs.";
/// What the system says of a leave that it will not give.
const WHY: &str = "Microphone access is off in System Settings";

fn kept_as(text: &str, why: Refusal) -> Option<Kept> {
    Some(Kept { text: text.into(), why: KeptWhy::NotSent(why) })
}

/// The window sees that the link of the Thread that the call is with is down.
fn link_down() -> Input {
    Input::Look(look_with(Agent::Claude, Facts { link_up: false, ..Facts::open() }))
}

/// The window shows another Thread than the one that the call was begun with.
fn moved() -> Input {
    Input::Look(Look { binding: Some(Binding { thread: 8, ..binding(Agent::Claude) }), facts: Facts::open() })
}

/// What happens that makes a call stand still without the person asking (the capture that is open then is the one that it names, where it names one), the pause that it is, and why the words that
/// it keeps did not go: the system's own words where it has any, and the Thread's own reason where the Thread is the cause.
type Way = (&'static str, fn(CaptureId) -> Input, Pause, Refusal);

fn ways() -> [Way; 6] {
    [
        ("a window that is left", |_| Input::Focus(false), Pause::Inactive, Refusal::Declined(String::new())),
        ("a machine that sleeps", |_| Input::Sleep, Pause::Sleep, Refusal::Declined(String::new())),
        ("a microphone that goes", |capture| Input::MicLost { capture, why: gone() }, Pause::Device, Refusal::Declined(gone())),
        ("a leave that is taken back", |_| Input::Access(Err(WHY.into())), Pause::Permission, Refusal::Declined(WHY.into())),
        ("a Thread that moves", |_| moved(), Pause::Target, Refusal::Target),
        ("a connection that drops", |_| link_down(), Pause::Link, Refusal::LinkDown),
    ]
}

/// The next phrase of a call that listens, said in full by the capture that was just opened (a talk of less than a second is not gone on over): its words and then its last words, and nothing more,
/// so that the phrase waits out its grace period. The capture that is open then.
fn says_in_full(b: &mut Bench, id: CaptureId, from: u64, phrase: &str) -> CaptureId {
    b.at(from, words(id, &phrase.to_lowercase()));
    b.at(from + 300, said(id, phrase));
    b.id()
}

/// What was handed to the Thread, in order.
fn went(b: &Bench) -> Vec<String> {
    b.submitted().into_iter().map(|(_, text)| text).collect()
}

// A phrase that waits to go when the link goes.

#[test]
fn a_connection_that_drops_while_a_phrase_waits_keeps_it_and_it_goes_once_when_it_is_back_and_the_person_says_so() {
    let (mut b, _, second) = waiting();
    let fx = b.at(1700, link_down());
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(1700);
    assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Paused(Pause::Link), Some(Notice::NotSent(Refusal::LinkDown)), kept_as(PHRASE, Refusal::LinkDown)));
    assert!(b.submitted().is_empty(), "the phrase did not go: the grace period that it waited out was cut short by the loss");
    assert_eq!(b.m.unsent().as_deref(), Some(PHRASE), "the end of the call would hand it over the field, and not take it away");
    // The grace period runs out over a call that stands still: nothing goes, nothing listens, and nothing that the person presses hands it to a Thread that cannot be reached.
    stands_by(&mut b, 2000);
    assert!(b.at(70_000, Input::Resend).is_empty() && b.at(70_100, Input::Resume).is_empty() && b.at(70_200, Input::Listen).is_empty());
    assert_eq!((b.phase(), b.submitted().len(), opened(&b)), (Phase::Paused(Pause::Link), 0, 2));
    // The link is back. The call does not go on by itself, and nothing listens over the words that wait.
    assert!(b.at(80_000, Input::Look(open_look(Agent::Claude))).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Link));
    assert!(b.at(80_100, Input::Resume).is_empty());
    assert_eq!((b.phase(), b.snap(80_100).kept), (Phase::Idle, kept_as(PHRASE, Refusal::LinkDown)));
    stands_by(&mut b, 81_000);
    // The person sends it, once.
    let fx = b.at(150_000, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(150_100, Input::Resend).is_empty(), "a second press sends nothing");
    assert_eq!((went(&b), b.snap(150_200).kept), (vec![PHRASE.to_string()], None));
}

#[test]
fn a_connection_that_drops_under_first_words_that_no_recognizer_said_in_full_keeps_them_to_write_over_and_sends_nothing() {
    let (mut b, first) = listening();
    b.at(300, words(first, HEARD));
    let fx = b.at(700, link_down());
    assert_eq!(fx, vec![Effect::Cancel(first)], "{fx:?}");
    let shown = b.snap(700);
    assert_eq!((shown.phase, shown.kept.clone(), shown.kept_ways), (Phase::Paused(Pause::Link), partly(HEARD), KeptWays::default()));
    assert_eq!(b.m.unsent().as_deref(), Some(HEARD), "the end of the call would hand them over the field, and not take them away");
    stands_by(&mut b, 1000);
    // Back, and gone on with: half of a phrase is not sent as it is, and the person writes it over and sends what they wrote, once.
    b.at(70_000, Input::Look(open_look(Agent::Claude)));
    assert!(b.at(70_100, Input::Resume).is_empty());
    assert!(b.at(70_200, Input::Resend).is_empty(), "half of a phrase is not sent as it is");
    assert!(b.at(70_300, Input::Edit).is_empty(), "writing over opens no microphone");
    assert_eq!((b.snap(70_300).message.as_deref(), opened(&b)), (Some(HEARD), 1));
    b.at(70_400, typed("open the settings page"));
    let fx = b.at(70_500, Input::Send);
    assert_eq!(sends(&fx), ["open the settings page"], "{fx:?}");
    assert!(b.at(70_600, Input::Send).is_empty());
    assert_eq!(went(&b), ["open the settings page"]);
}

// First words that came to nothing, and the phrase that is said after them.

#[test]
fn a_phrase_said_after_first_words_that_came_to_nothing_is_kept_in_their_place_whichever_way_the_call_stands_still() {
    for (name, what, pause, why) in ways() {
        let (mut b, first) = listening();
        b.at(300, words(first, HEARD));
        // The recognizer ends by itself with nothing to say: the first words are kept to write over, and the call listens again.
        b.at(16_000, said(first, ""));
        assert_eq!(b.snap(16_000).kept, partly(HEARD), "{name}");
        let second = opened_by(&b.at(16_100, Input::Tick));
        // What is said next is said in full, and the call stands still while that phrase waits to go.
        let open = says_in_full(&mut b, second, 16_400, NEXT);
        let fx = b.at(16_800, what(open));
        assert!(fx.iter().all(|effect| matches!(effect, Effect::Cancel(_))), "{name}: nothing is sent or begun by it: {fx:?}");
        let shown = b.snap(16_800);
        assert_eq!((shown.phase, shown.kept), (Phase::Paused(pause), kept_as(NEXT, why)), "{name}: the newest phrase is kept, in place of the first words");
        assert_eq!(b.m.unsent().as_deref(), Some(NEXT), "{name}");
        stands_by(&mut b, 17_000);
        assert!(b.submitted().is_empty(), "{name}: nothing went, and the first words never do");
    }
}

#[test]
fn first_words_that_came_to_nothing_are_never_sent_by_a_pause_a_resume_or_a_press_on_send_again_and_the_next_phrase_goes_once() {
    let (mut b, first) = listening();
    b.at(300, words(first, HEARD));
    b.at(16_000, said(first, ""));
    let second = opened_by(&b.at(16_100, Input::Tick));
    // The window is left under a talk that is open, and the first words stay kept.
    assert_eq!(b.at(17_000, Input::Focus(false)), vec![Effect::Cancel(second)]);
    assert_eq!(b.snap(17_000).kept, partly(HEARD));
    // Back, and gone on with: nothing is sent by it, and the call listens for what is said now.
    b.at(18_000, Input::Focus(true));
    let fx = b.at(18_100, Input::Resume);
    assert!(sends(&fx).is_empty(), "{fx:?}");
    assert!(b.at(18_200, Input::Resend).is_empty(), "half of a phrase is not sent as it is");
    let third = opened_by(&b.at(18_700, Input::Tick));
    assert_eq!(b.snap(18_700).kept, partly(HEARD), "the first words stay in sight until something takes their place");
    // The next phrase is said in full while the connection drops, and is kept in their place.
    let open = says_in_full(&mut b, third, 19_000, NEXT);
    assert_eq!(open, third);
    let fx = b.at(19_500, link_down());
    assert_eq!(fx, vec![Effect::Cancel(third)], "{fx:?}");
    let shown = b.snap(19_500);
    assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Paused(Pause::Link), Some(Notice::NotSent(Refusal::LinkDown)), kept_as(NEXT, Refusal::LinkDown)));
    stands_by(&mut b, 20_000);
    assert!(b.submitted().is_empty(), "nothing went over all of that");
    // The link is back, and the person goes on. The phrase goes once, when they send it again, and never with the words that it took the place of.
    b.at(90_000, Input::Look(open_look(Agent::Claude)));
    assert!(b.at(90_100, Input::Resume).is_empty());
    stands_by(&mut b, 91_000);
    let fx = b.at(160_000, Input::Resend);
    assert_eq!(sends(&fx), [NEXT], "{fx:?}");
    assert!(b.at(160_100, Input::Resend).is_empty());
    assert_eq!((went(&b), b.snap(160_200).kept), (vec![NEXT.to_string()], None));
}

// Words that wait for an agent at work.

#[test]
fn words_that_wait_for_an_agent_at_work_stay_in_front_of_a_phrase_that_is_kept_when_the_call_stands_still() {
    for (name, what, pause, why) in ways() {
        let (mut b, first) = listening();
        b.at(100, Input::Look(look_with(Agent::Claude, Facts { working: true, ..Facts::open() })));
        b.at(500, words(first, "open the settings"));
        b.at(1500, said(first, PHRASE));
        // The agent is at work, so the phrase is not sent when its grace period is out: it is kept for the agent, and nothing listens until the person asks.
        let fx = b.at(5000, Input::Tick);
        assert!(sends(&fx).is_empty(), "{name}: {fx:?}");
        assert_eq!(b.snap(5000).kept, kept_as(PHRASE, Refusal::Busy), "{name}");
        // The person asks it to listen over those words, and says something more in full, and the call is made to stand still while that waits to go.
        let third = opened_by(&b.at(6000, Input::Listen));
        let open = says_in_full(&mut b, third, 6100, NEXT);
        let fx = b.at(6500, what(open));
        assert!(sends(&fx).is_empty(), "{name}: {fx:?}");
        // Both are kept, the first in front, as one text. The reason is the Thread's where the Thread is the cause; where it is not, the agent is still at work.
        let reason = if matches!(pause, Pause::Target | Pause::Link) { why } else { Refusal::Busy };
        let both = format!("{PHRASE} {NEXT}");
        let shown = b.snap(6500);
        assert_eq!((shown.phase, shown.kept), (Phase::Paused(pause), kept_as(&both, reason)), "{name}");
        assert_eq!(b.m.unsent().as_deref(), Some(both.as_str()), "{name}");
        assert!(b.submitted().is_empty(), "{name}");
    }
}

#[test]
fn a_phrase_that_is_said_again_over_kept_words_takes_their_place_when_the_thread_moves_or_cannot_be_reached() {
    for (name, what, pause, why) in ways().into_iter().filter(|(_, _, pause, _)| matches!(pause, Pause::Target | Pause::Link)) {
        // A phrase was kept when the microphone was taken. The person gives it back, asks the call to listen over those words, and says the phrase in full again.
        let (mut b, _, _) = waiting();
        b.at(2000, Input::MicTaken(true));
        assert_eq!(b.snap(2000).kept, kept_as(PHRASE, Refusal::Declined(String::new())), "{name}");
        b.at(2100, Input::MicTaken(false));
        let third = opened_by(&b.at(3000, Input::Listen));
        let open = says_in_full(&mut b, third, 3100, NEXT);
        let fx = b.at(3500, what(open));
        assert!(sends(&fx).is_empty(), "{name}: {fx:?}");
        // What is said after kept words takes their place, so that a phrase that is said again is not sent twice: it is the one that is kept, and the Thread's reason is why it did not go.
        let shown = b.snap(3500);
        assert_eq!((shown.phase, shown.kept), (Phase::Paused(pause), kept_as(NEXT, why)), "{name}");
        assert_eq!(b.m.unsent().as_deref(), Some(NEXT), "{name}");
        assert!(b.submitted().is_empty(), "{name}");
    }
}

// A recognizer that fails after its own last words.

#[test]
fn a_recognizer_that_fails_after_its_own_last_words_takes_none_of_them_back() {
    let kinds = [Trouble::NoSpeech.words().unwrap(), Trouble::Interrupted.words().unwrap(), "The recognizer stopped".to_string()];
    for kind in kinds {
        let (mut b, _, second) = waiting();
        // The recognizer that was begun for what comes next says its last words in its first second, which is too soon to go on over, and then fails.
        assert!(b.at(1600, said(second, "And quit.")).is_empty());
        let fx = b.at(1700, failed(second, &kind));
        assert!(sends(&fx).is_empty(), "{kind:?}: {fx:?}");
        let shown = b.snap(1700);
        assert_eq!((shown.phase, shown.kept, shown.notice), (Phase::Pending, None, None), "{kind:?}: the failure is no loss of what was said in full");
        // The phrase is all that was said in full, and it goes once when its time is out.
        let fx = b.at(5000, Input::Tick);
        assert_eq!(sends(&fx), ["Open the settings. And quit."], "{kind:?}: {fx:?}");
        assert_eq!(b.submitted().len(), 1, "{kind:?}");
    }
}

// A failure that is not final, and a retry.

#[test]
fn a_failure_of_the_recognizer_after_first_words_is_retried_by_the_person_and_the_old_words_never_go() {
    for kind in [Trouble::Interrupted.words().unwrap(), "The recognizer stopped".to_string()] {
        let (mut b, first) = listening();
        b.at(300, words(first, HEARD));
        let fx = b.at(5000, failed(first, &kind));
        assert_eq!(fx, vec![Effect::Cancel(first)], "{kind:?}: {fx:?}");
        let shown = b.snap(5000);
        assert_eq!((shown.phase, shown.notice, shown.kept, shown.armed), (Phase::Idle, Some(Notice::Failed(kind.clone())), partly(HEARD), false), "{kind:?}");
        stands_by(&mut b, 6000);
        assert_eq!((b.submitted().len(), opened(&b)), (0, 1), "{kind:?}: no retry is made behind the person's back");
        // The person retries. The first words stay in sight, and nothing is sent by asking.
        let fx = b.at(70_000, Input::Listen);
        let second = opened_by(&fx);
        assert!(sends(&fx).is_empty(), "{kind:?}: {fx:?}");
        assert_eq!(b.snap(70_000).kept, partly(HEARD), "{kind:?}");
        // The retry fails too, with nothing heard in a stretch that was long enough: that is a quiet room, and the call listens on with the first words kept.
        let fx = b.at(73_000, failed(second, &Trouble::Interrupted.words().unwrap()));
        assert_eq!(fx, vec![Effect::Cancel(second)], "{kind:?}: {fx:?}");
        assert_eq!(b.snap(73_000).kept, partly(HEARD), "{kind:?}");
        let third = opened_by(&b.at(73_100, Input::Tick));
        // And once more after newer first words: they take the place of the old, and the call waits for the person again.
        b.at(74_000, words(third, "and the theme"));
        let fx = b.at(76_000, failed(third, &kind));
        assert_eq!(fx, vec![Effect::Cancel(third)], "{kind:?}: {fx:?}");
        let shown = b.snap(76_000);
        assert_eq!((shown.phase, shown.kept, shown.armed), (Phase::Idle, partly("and the theme"), false), "{kind:?}");
        assert!(b.submitted().is_empty(), "{kind:?}: nothing of it went");
        // One more try, and what is said in full goes once and alone.
        let fourth = opened_by(&b.at(80_000, Input::Listen));
        let open = says_in_full(&mut b, fourth, 80_100, NEXT);
        let fx = b.at(83_000, Input::Tick);
        assert!(matches!(&fx[..], [Effect::Cancel(id), Effect::Submit { text, .. }] if *id == open && text == NEXT), "{kind:?}: {fx:?}");
        assert_eq!((went(&b), b.snap(83_100).kept), (vec![NEXT.to_string()], None), "{kind:?}");
    }
}
