//! A phrase that was said in full and waits to go, when what it was said into is lost: the microphone that another part of the app takes or that goes, a leave to listen that is taken back, a
//! recognizer that the system refuses after the first, and what the person does next (`machine/goes_on.rs`, `keep_what_was_said_in_full`). The phrase is kept as words that did not go are: it is
//! not sent after a loss, nothing listens over it, it goes once and when the person says so, and what an old recognizer says late changes nothing of it. A stop that the person asked for still lets
//! go of the whole talk. Run with no devices and a clock that only moves when the test says.

use super::super::*;
use super::fixtures::*;
use super::next_phrase::{failed, gone, goes, listening, waiting};

/// What `waiting` has said in full.
const PHRASE: &str = "Open the settings.";
/// What the system says of a leave that it will not give.
const WHY: &str = "Microphone access is off in System Settings";

/// The words that were kept for what went, with the system's own words for it where it has any.
fn kept(why: &str) -> Option<Kept> {
    Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::Declined(why.into())) })
}

/// The conversation is looked at every five seconds from `from` on, for a minute: it opens no microphone and hands nothing to the Thread.
pub(super) fn stands_by(b: &mut Bench, from: u64) {
    for at in (from..from + 60_000).step_by(5000) {
        let fx = b.at(at, Input::Tick);
        assert!(fx.is_empty(), "at {at}: {fx:?}");
    }
}

/// How many times a microphone was asked for, in all.
pub(super) fn opened(b: &Bench) -> usize {
    b.log.iter().filter(|effect| matches!(effect, Effect::Open { .. })).count()
}

// What is lost while the phrase waits.

#[test]
fn a_microphone_that_another_part_of_the_app_takes_while_a_phrase_waits_keeps_the_phrase_and_sends_it_once_when_asked() {
    let (mut b, _, second) = waiting();
    let fx = b.at(2000, Input::MicTaken(true));
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(2000);
    assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Idle, Some(Notice::MicTaken), kept("")));
    assert!(b.submitted().is_empty(), "what was said waits for the person, and is not sent");
    assert_eq!(b.m.unsent().as_deref(), Some(PHRASE), "the end of the call would hand them to the composer, and not take them away");
    // Nothing listens while the microphone is taken, nor after it was given back: the words are the person's to settle first.
    stands_by(&mut b, 3000);
    assert!(b.at(70_000, Input::MicTaken(false)).is_empty());
    stands_by(&mut b, 71_000);
    // The person sends them, once.
    let fx = b.at(140_000, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(140_100, Input::Resend).is_empty(), "a second press sends nothing");
    assert_eq!((b.submitted().len(), opened(&b)), (1, 2), "one message, and no microphone was opened over it");
}

#[test]
fn a_leave_that_is_taken_back_while_a_phrase_waits_keeps_the_phrase_sends_nothing_and_listens_to_nobody() {
    // The system says that the leave is gone; the recognizer that was begun for what comes next is refused; the system asks the person again.
    let ways: [(fn(CaptureId) -> Input, Phase, &str); 3] = [
        (|_| Input::Access(Err(WHY.into())), Phase::Paused(Pause::Permission), WHY),
        (|capture| Input::Refused { capture, why: WHY.into() }, Phase::Paused(Pause::Permission), WHY),
        (|capture| Input::AccessAsked { capture }, Phase::Idle, ""),
    ];
    for (way, stands, why) in ways {
        let (mut b, _, second) = waiting();
        let fx = b.at(2000, way(second));
        assert!(fx.iter().all(|effect| !matches!(effect, Effect::Submit { .. } | Effect::Open { .. })), "nothing is sent or opened by the loss: {fx:?}");
        let shown = b.snap(2000);
        assert_eq!((shown.phase, shown.kept), (stands, kept(why)), "{why:?}");
        assert!(b.submitted().is_empty(), "nothing is sent over a leave that is gone");
        stands_by(&mut b, 3000);
        if matches!(stands, Phase::Paused(_)) {
            assert!(b.at(70_000, Input::Listen).is_empty() && b.at(70_100, down()).is_empty(), "a call that stands still does not listen when it is asked to");
        }
        assert_eq!((opened(&b), b.submitted().len()), (2, 0), "no microphone was opened and nothing went");
    }
}

#[test]
fn a_microphone_that_goes_while_more_is_said_over_a_phrase_that_waited_keeps_only_the_phrase() {
    let (mut b, _, second) = waiting();
    b.at(2000, words(second, "and the"));
    assert_eq!(b.phase(), Phase::Listening);
    let fx = b.at(2100, failed(second, &gone()));
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(2100);
    assert_eq!((shown.phase, shown.kept), (Phase::Paused(Pause::Device), kept(&gone())));
    assert!(b.submitted().is_empty(), "half of what came after the phrase is not sent");
}

#[test]
fn a_loss_while_the_last_words_of_what_came_after_a_phrase_are_asked_for_keeps_the_phrase() {
    let (mut b, _, second) = waiting();
    b.at(2000, words(second, "and"));
    assert_eq!(b.phase(), Phase::Listening);
    b.at(3300, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    assert_eq!(b.at(5300, Input::Tick), vec![Effect::Stop(second)]);
    assert_eq!(b.phase(), Phase::Finalizing);
    let fx = b.at(5400, Input::MicLost { capture: second, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(5400);
    assert_eq!((shown.phase, shown.kept), (Phase::Paused(Pause::Device), kept(&gone())));
    assert!(b.submitted().is_empty(), "what was only partly heard of the rest is not sent");
}

#[test]
fn a_loss_while_a_phrase_that_the_recognizer_has_not_finished_waits_keeps_what_was_heard_as_text_to_write_over_and_sends_nothing() {
    // MENDED TO THE NEW FACT: this pin said that nothing was kept. Half of a phrase is still never kept as if it were whole (it is not sent, however long it waits, and it is not offered to be sent
    // again), but the words are the person's own, and they are kept as text for them to write over by hand (`KeptWhy::Partial`).
    let (mut b, id) = listening();
    b.at(500, words(id, "open the settings"));
    b.at(1800, Input::Tick);
    assert_eq!(b.phase(), Phase::Pending);
    let fx = b.at(2000, Input::MicTaken(true));
    assert_eq!(fx, vec![Effect::Cancel(id)], "{fx:?}");
    let shown = b.snap(2000);
    assert_eq!(shown.kept, Some(Kept { text: "open the settings".into(), why: KeptWhy::Partial }), "the words that were heard are kept, and said to be only partly heard");
    assert_eq!(shown.kept_ways, KeptWays::default(), "half of a phrase is never offered to be sent as it is");
    assert!(b.submitted().is_empty());
    let ignored = b.m.ignored();
    assert!(b.at(2100, Input::Resend).is_empty(), "a press on send again does not hand half of a phrase over");
    assert_eq!((b.m.ignored(), b.submitted().len()), (ignored + 1, 0));
    assert_eq!(b.m.unsent().as_deref(), Some("open the settings"), "the end of the call would hand them to the composer, and not take them away");
}

// What comes late, and what the person does next.

#[test]
fn what_an_old_recognizer_says_late_changes_nothing_of_the_words_that_were_kept() {
    let (mut b, first, second) = waiting();
    b.at(2000, Input::MicTaken(true));
    let before = b.m.ignored();
    let late = [
        words(first, "open the settings and quit"),
        said(first, "Open the settings and quit."),
        words(second, "and the theme"),
        said(second, "And the theme."),
        failed(second, "late"),
        level(second, 0.9),
    ];
    for (n, input) in late.into_iter().enumerate() {
        let fx = b.at(2100 + 100 * n as u64, input);
        assert!(fx.is_empty(), "{fx:?}");
    }
    assert_eq!(b.m.ignored(), before + 6, "each was let go of and counted");
    let shown = b.snap(3000);
    assert_eq!(shown.words, "");
    assert_eq!((shown.phase, shown.kept), (Phase::Idle, kept("")));
    stands_by(&mut b, 4000);
    assert!(b.submitted().is_empty());
}

#[test]
fn a_partial_that_a_failed_recognizer_says_late_is_not_sent_and_the_phrase_goes_once() {
    let (mut b, _, second) = waiting();
    assert!(b.at(2000, failed(second, "The recognizer would not go on")).is_empty());
    assert!(b.at(2100, words(second, "and the theme")).is_empty());
    // The continuation inherits the original deadline, even after a failure.
    assert!(b.at(2200, said(second, "And quit.")).is_empty());
    let ignored = b.m.ignored();
    assert!(b.at(2300, failed(second, "late")).is_empty());
    assert_eq!(b.m.ignored(), ignored + 1);
    assert!(b.at(2499, Input::Tick).is_empty());
    let fx = b.at(2500, Input::Tick);
    assert!(goes(&fx, second, PHRASE), "only what was said in full goes: {fx:?}");
    assert!(b.at(5500, Input::Tick).is_empty());
    assert!(b.at(9000, Input::Tick).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_manual_retry_after_a_leave_was_taken_back_neither_loses_nor_doubles_the_words_that_were_kept() {
    let (mut b, _, second) = waiting();
    b.at(2000, Input::Refused { capture: second, why: WHY.into() });
    assert_eq!(b.phase(), Phase::Paused(Pause::Permission));
    // Nothing listens while it stands still, however long it does.
    stands_by(&mut b, 3000);
    // The person resumes before the leave is given back: the call is ready, the words still wait, and nothing is opened over them.
    assert!(b.at(70_000, Input::Resume).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    stands_by(&mut b, 71_000);
    // The person asks it to listen: the system still refuses, the call stands still again, and the words are kept once, as they were.
    let fx = b.at(140_000, Input::Listen);
    let third = b.id();
    assert_eq!(fx, vec![Effect::Open { id: third }], "{fx:?}");
    let fx = b.at(140_100, Input::Refused { capture: third, why: WHY.into() });
    assert_eq!(fx, vec![Effect::Cancel(third)], "{fx:?}");
    let shown = b.snap(140_100);
    assert_eq!((shown.phase, shown.kept), (Phase::Paused(Pause::Permission), kept(WHY)));
    // The leave is given back and the call resumed: they go once, when the person says so.
    assert!(b.at(150_000, Input::Resume).is_empty());
    let fx = b.at(150_100, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(150_200, Input::Resend).is_empty());
    assert_eq!((b.submitted().len(), opened(&b)), (1, 3));
}

#[test]
fn words_that_are_said_again_after_a_loss_take_the_place_of_the_ones_that_were_kept_and_go_once() {
    let (mut b, _, _) = waiting();
    b.at(2000, Input::MicTaken(true));
    b.at(3000, Input::MicTaken(false));
    // The person asks it to listen and says the phrase again.
    let fx = b.at(4000, Input::Listen);
    let third = b.id();
    assert_eq!(fx, vec![Effect::Open { id: third }], "{fx:?}");
    b.at(4100, words(third, "open the settings"));
    assert!(b.at(4400, said(third, PHRASE)).is_empty(), "a talk that is no more than a second old is not gone on over");
    let fx = b.at(6500, Input::Tick);
    assert!(goes(&fx, third, PHRASE), "{fx:?}");
    assert_eq!(b.snap(6500).kept, None, "the words that were kept went with it, and are not kept to be sent a second time");
    assert!(b.at(70_000, Input::Resend).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

// The Thread that the phrase was said to moves while it waits: a session that is begun again in the pane, another agent, another account or Computer.

/// The phrase that `waiting` has said in full, kept for the Thread that it was said to, as `commit` keeps a phrase that the Thread is not the one for.
fn kept_for_its_thread() -> Option<Kept> {
    Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::Target) })
}

/// The window shows `other` and no longer the Thread that `waiting` was begun with.
fn moved_to(other: Binding) -> Input {
    Input::Look(Look { binding: Some(other), facts: Facts::open() })
}

#[test]
fn a_thread_that_moves_while_a_phrase_waits_cancels_it_and_keeps_it_for_the_one_it_was_said_to() {
    for other in [
        Binding { thread: 8, ..binding(Agent::Claude) },
        Binding { agent: Agent::Codex, ..binding(Agent::Claude) },
        Binding { account: "personal".into(), ..binding(Agent::Claude) },
        Binding { generation: 2, ..binding(Agent::Claude) },
        Binding { host: "build-box".into(), ..binding(Agent::Claude) },
    ] {
        let (mut b, _, second) = waiting();
        let fx = b.at(1700, moved_to(other.clone()));
        assert_eq!(fx, vec![Effect::Cancel(second)], "{other:?}: {fx:?}");
        let shown = b.snap(1700);
        assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Paused(Pause::Target), Some(Notice::NotSent(Refusal::Target)), kept_for_its_thread()), "{other:?}");
        // The grace period of the phrase runs out over a call that stands still: nothing goes, nothing listens, and nothing that the person presses hands it to the Thread that is there now.
        stands_by(&mut b, 2000);
        assert!(b.at(70_000, Input::Resend).is_empty() && b.at(70_100, Input::Resume).is_empty() && b.at(70_200, Input::Listen).is_empty(), "{other:?}");
        let shown = b.snap(70_200);
        assert_eq!((shown.phase, shown.kept, b.submitted().len()), (Phase::Paused(Pause::Target), kept_for_its_thread(), 0), "{other:?}");
        assert_eq!(b.m.unsent().as_deref(), Some(PHRASE), "{other:?}: the end of the call would hand them over the field and not take them away");
    }
}

#[test]
fn a_phrase_that_was_kept_for_a_thread_that_moved_goes_once_to_that_thread_when_it_is_back_and_the_person_says_so() {
    let (mut b, _, _) = waiting();
    b.at(1700, moved_to(Binding { generation: 2, ..binding(Agent::Claude) }));
    stands_by(&mut b, 2000);
    // The Thread that it was said to is the window's again: the call does not go on by itself, and nothing listens over the words.
    assert!(b.at(70_000, Input::Look(open_look(Agent::Claude))).is_empty());
    assert_eq!(b.phase(), Phase::Paused(Pause::Target));
    assert!(b.at(70_100, Input::Resume).is_empty());
    assert_eq!(b.phase(), Phase::Idle);
    stands_by(&mut b, 71_000);
    let fx = b.at(140_000, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(140_100, Input::Resend).is_empty(), "a second press sends nothing");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_thread_that_moves_while_more_is_said_over_a_phrase_that_waited_keeps_only_the_phrase_for_the_one_it_was_said_to() {
    let (mut b, _, second) = waiting();
    b.at(2000, words(second, "and the"));
    assert_eq!(b.phase(), Phase::Listening);
    let fx = b.at(2100, moved_to(Binding { generation: 2, ..binding(Agent::Claude) }));
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(2100);
    assert_eq!((shown.phase, shown.kept), (Phase::Paused(Pause::Target), kept_for_its_thread()));
    assert!(b.submitted().is_empty(), "half of what came after the phrase is not sent");
}

// What the person asks for, and what the speech layer of a Mac leaves.

// MENDED TO THE NEW FACT: a window that is left (`Input::Focus(false)`) was listed here as a stop that the person asked for. It is not: nobody asked for it, and a talk under it keeps what was said, as it
// does for a microphone that goes (`heard_without_a_last_word`). The stops that the person did ask for still keep nothing.
#[test]
fn a_stop_that_the_person_asked_for_still_lets_go_of_the_whole_talk_and_keeps_nothing() {
    let stops = [Input::Cancel, Input::Pause, Input::End, Input::Mute(true)];
    for stop in stops {
        let (mut b, _, second) = waiting();
        let fx = b.at(2000, stop.clone());
        assert_eq!(fx, vec![Effect::Cancel(second)], "{stop:?}: {fx:?}");
        assert_eq!(b.snap(2000).kept, None, "{stop:?}: a talk that the person stopped is not kept");
        stands_by(&mut b, 3000);
        assert!(b.submitted().is_empty(), "{stop:?}");
    }
}

#[test]
fn a_talk_that_could_not_go_on_is_gone_on_over_once_and_the_loss_that_it_names_after_that_is_let_go_of() {
    // The speech layer of a Mac says the words of a talk whose microphone went, and then that it went, in one beat: the words begin the one new talk, and the loss names the talk that is over.
    let (mut b, first) = listening();
    b.at(500, words(first, "open the settings"));
    let fx = b.at(1500, said(first, PHRASE));
    let second = b.id();
    assert_eq!(fx, vec![Effect::Cancel(first), Effect::Open { id: second }], "{fx:?}");
    let ignored = b.m.ignored();
    assert!(b.at(1500, Input::MicLost { capture: first, why: gone() }).is_empty());
    assert_eq!(b.m.ignored(), ignored + 1);
    // The new talk cannot be opened on the input that went: it is told, the phrase is kept, and nothing is begun in its place.
    let fx = b.at(1600, Input::OpenFailed { capture: second, why: gone() });
    assert_eq!(fx, vec![Effect::Cancel(second)], "{fx:?}");
    let shown = b.snap(1600);
    assert_eq!((shown.phase, shown.notice, shown.kept), (Phase::Paused(Pause::Device), Some(Notice::Failed(gone())), kept(&gone())));
    stands_by(&mut b, 2000);
    assert_eq!((opened(&b), b.submitted().len()), (2, 0), "the first talk and the one that went on over it, and no third");
}

// The agent is not ready for words yet: the window is lent to its Thread and its client was not offered the tool under that yes (`Facts::ready`, as the window gives it).

/// The window shows the Thread that `waiting` was begun with, and the agent of it is not ready for words.
fn not_ready() -> Input {
    Input::Look(Look { binding: Some(binding(Agent::Claude)), facts: Facts { ready: false, ..Facts::open() } })
}

/// The phrase that `waiting` has said in full, kept as words that did not go because the agent was not ready.
fn kept_for_an_agent_that_was_not_ready() -> Option<Kept> {
    Some(Kept { text: PHRASE.into(), why: KeptWhy::NotSent(Refusal::NotReady) })
}

#[test]
fn a_phrase_that_waits_for_an_agent_that_is_not_ready_is_kept_and_goes_once_when_it_is_sent_again_after_the_agent_is_ready() {
    let (mut b, _, _) = waiting();
    b.at(1700, not_ready());
    // The grace period of the phrase runs out: it does not go, and it is kept as words that did not go.
    b.at(4000, Input::Tick);
    assert!(b.submitted().is_empty());
    assert_eq!(b.snap(4000).kept, kept_for_an_agent_that_was_not_ready());
    // Nothing sends it by itself however long the call stands by, and a press while the agent is still not ready sends nothing: the words stay.
    stands_by(&mut b, 5000);
    let fx = b.at(70_000, Input::Resend);
    assert!(b.submitted().is_empty(), "{fx:?}");
    assert_eq!(b.snap(70_000).kept, kept_for_an_agent_that_was_not_ready());
    assert_eq!(b.m.unsent().as_deref(), Some(PHRASE), "the end of the call would hand them over the field and not take them away");
    // The agent is ready: the press sends the words once, and a second press sends nothing.
    b.at(70_100, Input::Look(open_look(Agent::Claude)));
    let fx = b.at(70_200, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(70_300, Input::Resend).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_phrase_that_was_kept_for_an_agent_that_was_not_ready_is_not_sent_by_itself_when_the_agent_is_ready_after_all() {
    // The window was lent and its client had not the tool, and then the person stopped or the client listed it: the agent is ready, and the words that were kept wait for the person's press.
    let (mut b, _, _) = waiting();
    b.at(1700, not_ready());
    b.at(4000, Input::Tick);
    b.at(4500, Input::Look(open_look(Agent::Claude)));
    let fx = b.at(5000, Input::Tick);
    assert!(b.submitted().is_empty(), "{fx:?}");
    assert_eq!(b.snap(5000).kept, kept_for_an_agent_that_was_not_ready());
    stands_by(&mut b, 6000);
    assert!(b.submitted().is_empty());
    let fx = b.at(70_000, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
}

#[test]
fn an_agent_that_is_ready_again_before_the_grace_period_of_a_phrase_runs_out_lets_it_go_as_it_always_did() {
    let (mut b, _, _) = waiting();
    b.at(1700, not_ready());
    b.at(2000, Input::Look(open_look(Agent::Claude)));
    let fx = b.at(4000, Input::Tick);
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Submit { text, .. } if text == PHRASE)), "{fx:?}");
    assert_eq!(b.snap(4000).kept, None);
    assert_eq!(b.submitted().len(), 1);
}

// The window is lent to the Thread and the client of its agent has not the tool (`Facts::awaits_tool`): a phrase that waits is held at once. Where the window names no yes that it is lent under
// (`Facts::lent_under` is none, as in the looks here), what makes the agent ready later does not send it; where it names one, the phrase goes by itself under that very yes (`client_listing.rs`).

/// The window shows the Thread that `waiting` was begun with, its agent is not ready for words, and the reason is the tool that its client has not been offered. The window names no yes.
fn awaiting_the_tool() -> Input {
    Input::Look(Look { binding: Some(binding(Agent::Claude)), facts: Facts { ready: false, awaits_tool: true, ..Facts::open() } })
}

// MENDED TO THE NEW FACT: the pin holds where the window names no yes (this look names none), which is the only case in which no look sends the held phrase. Under a named yes the next look that finds
// the client with the tool under that yes sends it once, and a Stop, another Go and another Thread leave it for the person's press (`client_listing.rs`).
#[test]
fn a_phrase_that_waits_while_the_client_has_not_the_tool_is_held_at_once_and_no_later_look_sends_it() {
    let (mut b, _, second) = waiting();
    let fx = b.at(1700, awaiting_the_tool());
    assert!(fx.contains(&Effect::Cancel(second)), "the talk that waited with the phrase is let go of: {fx:?}");
    let shown = b.snap(1700);
    assert_eq!((shown.notice, shown.kept), (Some(Notice::NotSent(Refusal::NotReady)), kept_for_an_agent_that_was_not_ready()));
    // The client lists the tool, or the person stops: the agent is ready, and the grace period of the phrase would be out long ago. Nothing goes by itself.
    b.at(2000, Input::Look(open_look(Agent::Claude)));
    stands_by(&mut b, 2500);
    assert!(b.submitted().is_empty());
    assert_eq!(b.snap(70_000).kept, kept_for_an_agent_that_was_not_ready());
    // The person's press sends it once.
    let fx = b.at(70_000, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert!(b.at(70_100, Input::Resend).is_empty());
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn a_phrase_that_was_held_for_the_tool_is_not_sent_to_another_thread_that_is_ready_and_goes_once_to_the_one_it_was_said_to() {
    let (mut b, _, _) = waiting();
    b.at(1700, awaiting_the_tool());
    // The window shows another Thread whose agent is ready: nothing goes to it, whatever is pressed.
    b.at(2000, moved_to(Binding { generation: 2, ..binding(Agent::Claude) }));
    stands_by(&mut b, 2500);
    assert!(b.at(70_000, Input::Resend).is_empty() && b.submitted().is_empty());
    assert_eq!(b.snap(70_000).kept, kept_for_an_agent_that_was_not_ready());
    // The Thread that the phrase was said to is back, and ready: the person's press sends it there, once.
    b.at(70_100, Input::Look(open_look(Agent::Claude)));
    assert!(b.at(70_200, Input::Resume).is_empty());
    let fx = b.at(70_300, Input::Resend);
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == PHRASE), "{fx:?}");
    assert_eq!(b.submitted().len(), 1);
}
