//! What a conversation does with words said while the agent is at work: they are kept and never lost, they never join the turn or wait behind it by themselves, and the person's own press hands
//! them over beside the turn (queue) or into it (steer) where the session of the Thread said it takes them there, once, with the order kept and no second copy. The order of it is run on the
//! machine alone (`Bench`), and the three agents' turns with stand-in devices (`Rig`).

use super::fixtures::*;
use super::super::*;
use crate::chat::{Event, How as Ended};
use crate::speech::Heard;

const REPLY: &str = "The fix is in the parser. Nothing else changed.";

const STEERS: AtWork = AtWork { queues: true, steers: true };
const QUEUES: AtWork = AtWork { queues: true, steers: false };
const NEITHER: AtWork = AtWork { queues: false, steers: false };

/// A Thread whose agent is at work, and what its session says it does with a message told now.
fn at_work(agent: Agent, at_work: AtWork) -> Look {
    look_with(agent, Facts { working: true, at_work, ..Facts::open() })
}

/// A message of the conversation that the Thread took, and that the agent is at work on: the conversation waits for its reply.
fn working(agent: Agent, config: Config, place: AtWork) -> (Bench, TurnId) {
    let mut b = Bench::with(agent, config);
    let turn = b.talk(0, 900, "refactor the engine");
    b.at(1000, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1100, Input::Saw(Seen::Took { turn, queued: false }));
    b.at(1200, Input::Look(at_work(agent, place)));
    assert_eq!(b.phase(), Phase::Waiting);
    (b, turn)
}

/// The person holds the key from `from` and says `phrase`; returns what the conversation asked for when the recognizer gave its last words.
fn say_again(b: &mut Bench, from: u64, phrase: &str) -> Vec<Effect> {
    b.at(from, down());
    let id = b.id();
    b.at(from + 200, words(id, phrase));
    b.at(from + 900, Input::KeyUp);
    b.at(from + 1000, said(id, phrase))
}

fn replied(b: &mut Bench, ms: u64, turn: TurnId, text: &str) -> Vec<Effect> {
    b.at(ms, Input::Saw(Seen::Replied { turn, text: text.into() }))
}

/// How many times words were handed over beside a turn.
fn handed_over(b: &Bench) -> usize {
    b.log.iter().filter(|effect| matches!(effect, Effect::HandOver { .. })).count()
}

// ---- keeping what is said

#[test]
fn a_key_pressed_while_the_agent_works_on_the_last_message_listens_and_keeps_what_is_said() {
    let (mut b, turn) = working(Agent::Claude, Config::default(), NEITHER);
    let fx = b.at(2000, down());
    assert!(matches!(&fx[..], [Effect::Open { .. }]), "the person asked for the microphone, and it is shown to be open: {fx:?}");
    assert_eq!(b.phase(), Phase::Listening);
    let id = b.id();
    b.at(2200, words(id, "and the tests"));
    b.at(2900, Input::KeyUp);
    assert!(b.at(3000, said(id, "and the tests")).is_empty(), "nothing goes by itself");
    let shown = b.snap(3000);
    assert_eq!(shown.kept, Some(Kept { text: "and the tests".into(), why: KeptWhy::NotSent(Refusal::Busy) }));
    assert_eq!(shown.notice, Some(Notice::NotSent(Refusal::Busy)));
    assert_eq!(b.phase(), Phase::Waiting, "the message that went is still waited for");
    assert_eq!(b.submitted().len(), 1);
    // Its reply is read as it would have been, and what was kept stays.
    let fx = replied(&mut b, 4000, turn, "Done.");
    assert!(matches!(&fx[..], [Effect::Speak { .. }]), "{fx:?}");
    assert!(b.snap(4000).kept.is_some());
}

#[test]
fn words_kept_for_a_turn_at_work_grow_with_the_next_phrase_and_are_never_replaced() {
    let (mut b, _turn) = working(Agent::Codex, Config::default(), NEITHER);
    say_again(&mut b, 2000, "check the logs");
    say_again(&mut b, 5000, "and the build too");
    assert_eq!(b.snap(6100).kept.map(|kept| kept.text), Some("check the logs and the build too".to_string()), "both are the person's, in the order they were said");
    assert_eq!(b.submitted().len(), 1);
}

#[test]
fn words_kept_for_a_reason_that_has_passed_are_not_joined_to_what_is_said_after_it() {
    // "Yes, allow it" was kept for a question that is gone; what is said next is no part of it.
    let mut b = Bench::new(Config::default());
    b.at(0, down());
    let id = b.id();
    b.at(300, words(id, "yes allow it"));
    b.at(400, Input::Look(look_with(Agent::Claude, Facts { ask_waits: true, working: true, ..Facts::open() })));
    b.at(900, Input::KeyUp);
    b.at(1000, said(id, "yes allow it"));
    assert_eq!(b.snap(1000).kept.map(|kept| kept.why), Some(KeptWhy::NotSent(Refusal::AskWaits)));
    b.at(2000, Input::Look(open_look(Agent::Claude)));
    let fx = say_again(&mut b, 3000, "run the tests");
    let [Effect::Submit { text, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(text, "run the tests");
}

#[test]
fn a_question_that_waits_is_answered_on_the_screen_and_no_microphone_is_opened_for_it_while_the_agent_works() {
    let (mut b, _) = working(Agent::Codex, Config::default(), STEERS);
    b.at(1500, Input::Look(look_with(Agent::Codex, Facts { working: true, ask_waits: true, at_work: STEERS, ..Facts::open() })));
    assert!(b.at(2000, down()).is_empty());
    assert_eq!(b.snap(2000).notice, Some(Notice::Cannot(Refusal::AskWaits)));
    assert_eq!(b.phase(), Phase::Waiting);
}

#[test]
fn a_press_for_a_place_that_comes_while_a_question_waits_changes_nothing_that_was_kept_and_the_places_are_back_when_it_is_answered() {
    let (mut b, _turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    let kept = Kept { text: "also run the tests".into(), why: KeptWhy::NotSent(Refusal::Busy) };
    assert_eq!(b.snap(3100).kept, Some(kept.clone()));
    assert_eq!(b.snap(3100).kept_ways, KeptWays { resend: false, queue: true, steer: true });
    // The question comes: no place is offered, and a press that was already on its way is refused as the question that waits, and nothing more.
    b.at(3200, Input::Look(look_with(Agent::Codex, Facts { working: true, ask_waits: true, at_work: STEERS, ..Facts::open() })));
    assert_eq!(b.snap(3200).kept_ways, KeptWays::default());
    assert!(b.at(3300, Input::Queue).is_empty() && b.at(3301, Input::Steer).is_empty());
    assert_eq!(b.snap(3400).notice, Some(Notice::Cannot(Refusal::AskWaits)));
    assert_eq!(b.snap(3400).kept, Some(kept.clone()), "the words are still kept for the turn that is at work, and not for the question");
    assert_eq!((b.submitted().len(), handed_over(&b)), (1, 0));
    // Answered on the screen, the places are back and still the person's to ask for.
    b.at(4000, Input::Look(at_work(Agent::Codex, STEERS)));
    assert_eq!(b.snap(4000).kept_ways, KeptWays { resend: false, queue: true, steer: true });
    let fx = b.at(4100, Input::Steer);
    assert!(matches!(&fx[..], [Effect::HandOver { delivery: Delivery::Steer, tracked: false, .. }]), "{fx:?}");
}

#[test]
fn hands_free_does_not_open_the_microphone_by_itself_while_the_agent_is_at_work() {
    let mut b = Bench::new(hands_free_config());
    b.at(0, Input::Look(at_work(Agent::Claude, QUEUES)));
    b.at(100, Input::Listen);
    assert!(b.m.open_capture().is_some(), "the person's own press listens once, as for any words that can be kept");
    let id = b.id();
    b.at(300, words(id, "check the logs"));
    b.at(2000, Input::Tick);
    b.at(4000, Input::Tick);
    let fx = b.at(4100, said(id, "check the logs"));
    assert!(fx.iter().all(|effect| !matches!(effect, Effect::Submit { .. } | Effect::HandOver { .. })), "{fx:?}");
    assert!(b.snap(4100).kept.is_some());
    assert!(!b.snap(4100).armed, "it does not go on listening to what cannot be sent");
    for ms in [5000, 10_000, 40_000] {
        assert!(b.at(ms, Input::Tick).is_empty(), "no microphone is opened behind the person's back");
    }
}

// ---- where kept words may go

#[test]
fn nothing_is_offered_for_words_kept_for_a_turn_at_work_until_the_session_says_it_takes_them_there() {
    for (place, queue, steer) in [(NEITHER, false, false), (QUEUES, true, false), (STEERS, true, true)] {
        // The conversation is with a Codex Thread, as the look is: a bench of another agent would stand still at once, tied to another Thread.
        let mut b = Bench::with(Agent::Codex, Config::default());
        b.at(0, Input::Look(at_work(Agent::Codex, place)));
        say_again(&mut b, 100, "check the logs");
        let ways = b.snap(1200).kept_ways;
        assert_eq!(ways, KeptWays { resend: false, queue, steer }, "{place:?}: sending again would only be refused again while the turn is at work");
        // A press of a place that was not offered hands nothing over and keeps what was kept.
        let mut asked = Vec::new();
        if !queue {
            asked.extend(b.at(1300, Input::Queue));
        }
        if !steer {
            asked.extend(b.at(1400, Input::Steer));
        }
        assert!(asked.is_empty(), "{place:?}: {asked:?}");
        assert!(b.snap(1500).kept.is_some(), "{place:?}");
    }
}

#[test]
fn a_press_of_queue_hands_words_kept_for_another_turn_over_once_and_the_reply_to_them_is_waited_for() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Look(at_work(Agent::Claude, QUEUES)));
    say_again(&mut b, 100, "check the logs");
    let fx = b.at(1300, Input::Queue);
    let [Effect::HandOver { turn, text, delivery, tracked }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!((text.as_str(), *delivery, *tracked), ("check the logs", Delivery::Queue, true));
    assert_eq!(b.phase(), Phase::Sending);
    assert!(b.snap(1300).kept.is_none() && b.snap(1300).notice.is_none(), "what was handed over is no longer kept");
    // Pressed twice, it is one message.
    assert!(b.at(1301, Input::Queue).is_empty());
    assert!(b.at(1302, Input::Steer).is_empty());
    let turn = *turn;
    b.at(1400, Input::Sent { turn, outcome: Submitted::Accepted });
    b.at(1500, Input::Saw(Seen::Took { turn, queued: true }));
    assert_eq!(b.phase(), Phase::Waiting);
    let fx = replied(&mut b, 9000, turn, "The logs are clean.");
    assert!(matches!(&fx[..], [Effect::Speak { text, .. }] if text == "The logs are clean."), "{fx:?}");
    assert_eq!(b.m.ignored(), 0);
}

#[test]
fn a_press_of_steer_puts_words_kept_for_another_turn_into_it_and_the_reply_is_waited_for_from_them() {
    let mut b = Bench::with(Agent::Codex, Config::default());
    b.at(0, Input::Look(at_work(Agent::Codex, STEERS)));
    say_again(&mut b, 100, "also check the logs");
    let fx = b.at(1300, Input::Steer);
    let [Effect::HandOver { text, delivery, tracked, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!((text.as_str(), *delivery, *tracked), ("also check the logs", Delivery::Steer, true));
    assert_eq!(handed_over(&b), 1);
}

#[test]
fn words_kept_while_a_message_of_the_conversation_is_at_work_are_handed_over_beside_it_and_its_reply_is_still_read() {
    let (mut b, turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    assert_eq!(b.snap(3100).kept_ways, KeptWays { resend: false, queue: true, steer: true });
    let fx = b.at(3200, Input::Steer);
    let [Effect::HandOver { turn: second, delivery: Delivery::Steer, tracked: false, .. }] = &fx[..] else { panic!("{fx:?}") };
    let second = *second;
    assert_ne!(second, turn);
    assert_eq!(b.phase(), Phase::Waiting, "the first message is still what is waited for");
    assert!(b.at(3201, Input::Steer).is_empty(), "one hand-over is out at a time");
    assert!(b.at(3202, Input::Queue).is_empty());
    b.at(3300, Input::Sent { turn: second, outcome: Submitted::Accepted });
    assert_eq!(b.m.ignored(), 0);
    let fx = replied(&mut b, 5000, turn, "Both are done.");
    assert!(matches!(&fx[..], [Effect::Speak { text, .. }] if text == "Both are done."), "{fx:?}");
    assert_eq!(b.snap(5000).kept, None);
    assert_eq!(handed_over(&b), 1);
}

#[test]
fn nothing_else_goes_while_a_hand_over_beside_a_turn_waits_for_the_answer_of_the_thread() {
    let (mut b, turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    let fx = b.at(3200, Input::Steer);
    let [Effect::HandOver { turn: second, .. }] = &fx[..] else { panic!("{fx:?}") };
    let second = *second;
    // The turn ends and its reply is read; the Thread is free, and the answer about the hand-over has not come.
    let fx = replied(&mut b, 3500, turn, "Done.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    b.at(3600, Input::Spoke { speech: *id, how: Spoke::Finished });
    b.at(3700, Input::Look(open_look(Agent::Codex)));
    assert_eq!(b.phase(), Phase::Idle);
    let fx = say_again(&mut b, 4000, "and the lints");
    assert!(fx.iter().all(|effect| !matches!(effect, Effect::Submit { .. } | Effect::HandOver { .. })), "{fx:?}");
    assert_eq!(b.snap(5100).kept.map(|kept| kept.text), Some("and the lints".to_string()), "kept, and not put before the first");
    b.at(5200, Input::Sent { turn: second, outcome: Submitted::Accepted });
    assert_eq!(b.submitted().len(), 1);
    assert_eq!(handed_over(&b), 1);
}

#[test]
fn a_thread_that_refuses_the_steer_keeps_the_words_and_the_first_reply_is_not_lost() {
    let (mut b, turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    let fx = b.at(3200, Input::Steer);
    let [Effect::HandOver { turn: second, .. }] = &fx[..] else { panic!("{fx:?}") };
    let second = *second;
    assert!(b.at(3300, Input::Sent { turn: second, outcome: Submitted::Refused(Refusal::Busy) }).is_empty());
    assert_eq!(b.snap(3300).kept, Some(Kept { text: "also run the tests".into(), why: KeptWhy::NotSent(Refusal::Busy) }));
    assert_eq!(b.phase(), Phase::Waiting);
    let fx = replied(&mut b, 5000, turn, "The first one is done.");
    assert!(matches!(&fx[..], [Effect::Speak { .. }]), "the reply to the first message is read: {fx:?}");
}

#[test]
fn a_hand_over_that_may_or_may_not_have_gone_is_kept_as_such_and_never_sent_again_by_itself() {
    let (mut b, turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    let fx = b.at(3200, Input::Steer);
    let [Effect::HandOver { turn: second, .. }] = &fx[..] else { panic!("{fx:?}") };
    let second = *second;
    b.at(3300, Input::Sent { turn: second, outcome: Submitted::Uncertain });
    assert_eq!(b.snap(3300).kept.map(|kept| kept.why), Some(KeptWhy::Uncertain));
    assert_eq!(b.snap(3300).notice, Some(Notice::Uncertain));
    assert_eq!(b.phase(), Phase::Waiting, "the first message goes on being waited for");
    for ms in [4000, 20_000, 120_000] {
        assert!(b.at(ms, Input::Tick).iter().all(|effect| !matches!(effect, Effect::Submit { .. } | Effect::HandOver { .. })));
    }
    assert!(b.at(121_000, Input::Steer).is_empty() && b.at(121_001, Input::Queue).is_empty(), "a doubt is not settled by a place beside the turn");
    assert_eq!((b.submitted().len(), handed_over(&b)), (1, 1));
    assert!(matches!(&replied(&mut b, 122_000, turn, "Done.")[..], [Effect::Speak { .. }]), "the first message still has its reply");
}

#[test]
fn a_hand_over_that_the_window_never_answers_is_a_doubt_after_the_time_it_is_given() {
    let (mut b, _turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    b.at(3200, Input::Steer);
    b.at(10_000, Input::Tick);
    assert_eq!(b.snap(10_000).kept, None, "eight seconds have not passed");
    b.at(11_300, Input::Tick);
    assert_eq!(b.snap(11_300).kept.map(|kept| kept.why), Some(KeptWhy::Uncertain));
    assert_eq!(b.phase(), Phase::Waiting);
}

/// Words that were handed over beside the turn and were given up as a doubt for want of an answer.
fn doubted(agent: Agent) -> (Bench, TurnId, TurnId) {
    let (mut b, turn) = working(agent, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    let fx = b.at(3200, Input::Steer);
    let [Effect::HandOver { turn: second, .. }] = &fx[..] else { panic!("{fx:?}") };
    let second = *second;
    b.at(11_300, Input::Tick);
    assert_eq!(b.snap(11_300).kept, Some(Kept { text: "also run the tests".into(), why: KeptWhy::Uncertain }));
    (b, turn, second)
}

#[test]
fn words_that_may_have_gone_beside_the_turn_are_not_replaced_by_the_next_words() {
    let (mut b, turn, _second) = doubted(Agent::Codex);
    // Nobody listens until the doubt is settled: what is said now would take its place.
    assert!(b.at(12_000, down()).is_empty());
    assert_eq!(b.snap(12_000).notice, Some(Notice::Uncertain));
    assert_eq!(b.phase(), Phase::Waiting);
    assert_eq!(b.snap(12_000).kept.map(|kept| kept.text), Some("also run the tests".to_string()));
    // The first reply is read as ever, and then the same holds in the quiet that follows.
    let fx = replied(&mut b, 13_000, turn, "Done.");
    let [Effect::Speak { id, .. }] = &fx[..] else { panic!("{fx:?}") };
    b.at(13_100, Input::Spoke { speech: *id, how: Spoke::Finished });
    assert_eq!(b.phase(), Phase::Idle);
    assert!(b.at(14_000, down()).is_empty(), "no microphone is opened over a doubt");
    assert_eq!(b.snap(14_000).notice, Some(Notice::Uncertain));
    // Letting the words go settles it, and the microphone is the person's again.
    b.at(15_000, Input::Discard);
    assert!(matches!(&b.at(16_000, down())[..], [Effect::Open { .. }]));
}

#[test]
fn an_answer_that_comes_late_settles_the_doubt_the_way_the_thread_says_and_only_once() {
    // It did go: nothing is kept any more, and nothing was sent.
    let (mut b, _turn, second) = doubted(Agent::Codex);
    b.at(13_000, Input::Sent { turn: second, outcome: Submitted::Accepted });
    assert_eq!(b.snap(13_000).kept, None);
    assert_eq!((b.submitted().len(), handed_over(&b)), (1, 1));
    let ignored = b.m.ignored();
    b.at(13_100, Input::Sent { turn: second, outcome: Submitted::Refused(Refusal::Busy) });
    assert_eq!(b.snap(13_100).kept, None, "the same answer twice is let go of");
    assert_eq!(b.m.ignored(), ignored + 1);
    // It did not go: the words are kept as they were, for the person to send again.
    let (mut b, _turn, second) = doubted(Agent::Omp);
    b.at(13_000, Input::Sent { turn: second, outcome: Submitted::Refused(Refusal::LinkDown) });
    assert_eq!(b.snap(13_000).kept, Some(Kept { text: "also run the tests".into(), why: KeptWhy::NotSent(Refusal::LinkDown) }));
    assert_eq!((b.submitted().len(), handed_over(&b)), (1, 1), "and nothing was sent again");
    // The Thread still cannot say: the doubt stays a doubt.
    let (mut b, _turn, second) = doubted(Agent::Codex);
    b.at(13_000, Input::Sent { turn: second, outcome: Submitted::Uncertain });
    assert_eq!(b.snap(13_000).kept.map(|kept| kept.why), Some(KeptWhy::Uncertain));
}

#[test]
fn an_answer_that_comes_late_does_not_bring_back_words_that_the_person_let_go() {
    let (mut b, _turn, second) = doubted(Agent::Codex);
    b.at(12_000, Input::Discard);
    assert_eq!(b.snap(12_000).kept, None);
    b.at(13_000, Input::Sent { turn: second, outcome: Submitted::Refused(Refusal::LinkDown) });
    assert_eq!(b.snap(13_000).kept, None, "they were let go of, and are not kept again");
    assert_eq!((b.submitted().len(), handed_over(&b)), (1, 1));
    // Nor does an answer that comes after the end.
    let (mut b, _turn, second) = doubted(Agent::Codex);
    b.at(12_000, Input::End);
    assert!(b.at(13_000, Input::Sent { turn: second, outcome: Submitted::Accepted }).is_empty());
}

#[test]
fn a_callback_for_a_hand_over_that_comes_after_the_end_changes_nothing() {
    let (mut b, _turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    let fx = b.at(3200, Input::Steer);
    let [Effect::HandOver { turn: second, .. }] = &fx[..] else { panic!("{fx:?}") };
    let second = *second;
    b.at(3250, Input::End);
    assert!(b.at(3300, Input::Sent { turn: second, outcome: Submitted::Refused(Refusal::Busy) }).is_empty());
    assert!(b.at(3400, Input::Sent { turn: second, outcome: Submitted::Uncertain }).is_empty());
    assert!(matches!(b.phase(), Phase::Ended(End::Person)));
    assert!(b.snap(3500).kept.is_none(), "nothing came back to be sent again");
}

#[test]
fn a_link_that_went_down_and_came_back_hands_over_nothing_by_itself_and_a_press_while_it_is_down_does_nothing() {
    let (mut b, _turn) = working(Agent::Codex, Config::default(), STEERS);
    say_again(&mut b, 2000, "also run the tests");
    b.at(3100, Input::Look(look_with(Agent::Codex, Facts { working: true, link_up: false, at_work: STEERS, ..Facts::open() })));
    assert_eq!(b.phase(), Phase::Paused(Pause::Link));
    assert!(b.at(3200, Input::Queue).is_empty() && b.at(3201, Input::Steer).is_empty());
    b.at(4000, Input::Look(at_work(Agent::Codex, STEERS)));
    b.at(5000, Input::Tick);
    assert_eq!(b.phase(), Phase::Paused(Pause::Link), "the link coming back begins nothing");
    assert_eq!((b.submitted().len(), handed_over(&b)), (1, 0));
    assert_eq!(b.snap(5000).kept.map(|kept| kept.text), Some("also run the tests".to_string()));
    // The person goes on, and only their press hands the words over.
    b.at(6000, Input::Resume);
    assert_eq!(b.phase(), Phase::Waiting);
    assert_eq!(handed_over(&b), 0);
    let fx = b.at(6100, Input::Queue);
    assert!(matches!(&fx[..], [Effect::HandOver { delivery: Delivery::Queue, tracked: false, .. }]), "{fx:?}");
}

#[test]
fn a_thread_that_became_free_takes_the_words_of_a_press_as_a_turn_of_their_own() {
    let mut b = Bench::new(Config::default());
    b.at(0, Input::Look(at_work(Agent::Claude, QUEUES)));
    say_again(&mut b, 100, "check the logs");
    // The turn ends before the press.
    b.at(1250, Input::Look(open_look(Agent::Claude)));
    let fx = b.at(1300, Input::Queue);
    let [Effect::Submit { text, .. }] = &fx[..] else { panic!("{fx:?}") };
    assert_eq!(text, "check the logs");
}

#[test]
fn a_press_after_the_thread_changed_hands_over_nothing() {
    for other in [
        Binding { thread: 8, ..binding(Agent::Codex) },
        Binding { account: "personal".into(), ..binding(Agent::Codex) },
        Binding { generation: 2, ..binding(Agent::Codex) },
        Binding { host: "build-box".into(), ..binding(Agent::Codex) },
    ] {
        let mut b = Bench::with(Agent::Codex, Config::default());
        b.at(0, Input::Look(at_work(Agent::Codex, STEERS)));
        say_again(&mut b, 100, "check the logs");
        b.at(1250, Input::Look(Look { binding: Some(other.clone()), facts: Facts { working: true, at_work: STEERS, ..Facts::open() } }));
        assert_eq!(b.phase(), Phase::Paused(Pause::Target), "{other:?}");
        assert!(b.at(1300, Input::Steer).is_empty() && b.at(1301, Input::Queue).is_empty(), "{other:?}");
        assert_eq!((b.submitted().len(), handed_over(&b)), (0, 0), "{other:?}");
    }
}

// ---- the reply and the microphone

#[test]
fn a_reply_that_comes_while_the_person_is_talking_is_held_and_the_words_go_as_a_message_if_the_agent_is_free() {
    let (mut b, turn) = working(Agent::Claude, Config::default(), NEITHER);
    b.at(2000, down());
    let id = b.id();
    b.at(2200, words(id, "and the tests"));
    // The agent is done in the middle of it: the voice never talks over the microphone.
    b.at(2400, Input::Look(open_look(Agent::Claude)));
    assert!(replied(&mut b, 2500, turn, "The engine is refactored.").is_empty());
    assert!(b.snap(2500).reply_held);
    assert_eq!(b.phase(), Phase::Listening);
    b.at(2900, Input::KeyUp);
    // The agent is free, so what was said goes as a message of its own; the held reply is let go for it, as any reply is for the next message.
    let fx = b.at(3000, said(id, "and the tests"));
    assert!(matches!(&fx[..], [Effect::Submit { text, .. }] if text == "and the tests"), "{fx:?}");
    assert!(!b.snap(3000).reply_held);
}

#[test]
fn a_reply_that_came_while_the_person_talked_is_read_after_a_talk_that_sent_nothing() {
    let (mut b, turn) = working(Agent::Claude, Config::default(), NEITHER);
    b.at(2000, down());
    let id = b.id();
    b.at(2100, words(id, "uh"));
    assert!(replied(&mut b, 2200, turn, "The engine is refactored.").is_empty());
    // The key was a tap: nothing was said, the microphone is shut, and the reply is read now.
    let fx = b.at(2250, Input::KeyUp);
    assert!(fx.contains(&Effect::Cancel(id)), "{fx:?}");
    assert!(fx.iter().any(|effect| matches!(effect, Effect::Speak { text, .. } if text == "The engine is refactored.")), "{fx:?}");
    assert_eq!(b.phase(), Phase::Speaking);
}

#[test]
fn the_key_over_a_reply_that_is_read_cuts_the_voice_and_opens_the_microphone_while_another_turn_is_at_work() {
    let (mut b, turn) = working(Agent::Codex, Config::default(), STEERS);
    let fx = replied(&mut b, 2000, turn, "First part done.");
    let [Effect::Speak { id: speech, .. }] = &fx[..] else { panic!("{fx:?}") };
    let speech = *speech;
    // A turn that someone else began is at work while the reply is read.
    b.at(2100, Input::Look(at_work(Agent::Codex, STEERS)));
    let fx = b.at(2200, down());
    assert_eq!(fx.len(), 2, "{fx:?}");
    assert_eq!(fx[0], Effect::Silence(speech), "the key stops the voice and nothing else");
    assert!(matches!(fx[1], Effect::Open { .. }));
}

// ---- the three agents, with stand-in devices

fn spoken(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

/// The person holds the key from `from` and says `words`; what the conversation hands to the Thread comes back.
fn talk_at(rig: &mut Rig, from: u64, words: &str) -> Option<Submission> {
    assert!(rig.turns.key_down(false, false, rig.at(from)).is_none());
    assert!(rig.hear(from + 300, Heard::Words(words.into())).is_none());
    assert!(rig.turns.key_up(rig.at(from + 900)).is_none());
    rig.hear(from + 1000, Heard::Said(words.into()))
}

fn user_says(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

fn looks(rig: &mut Rig, ms: u64, working: bool, at_work: AtWork) {
    rig.facts = Facts { working, at_work, ..Facts::open() };
    let look = rig.look();
    rig.turns.observe(look, rig.at(ms));
}

#[test]
fn each_agent_is_steered_into_the_turn_that_is_at_work_and_the_reply_to_the_whole_turn_is_read_once() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let first = talk_at(&mut rig, 0, "Fix the parser.").expect("it goes");
        let mut told = turn_of(agent, "Fix the parser.", REPLY);
        let end = told.pop().unwrap();
        rig.deliver(1100, &first, &told);
        looks(&mut rig, 1200, true, STEERS);
        assert_eq!(rig.snap(1200).phase, Phase::Waiting, "{agent:?}");
        // The person goes on talking while the agent works: it is kept, and no message goes.
        assert!(talk_at(&mut rig, 2000, "Also fix the lexer.").is_none(), "{agent:?}");
        assert_eq!(rig.snap(3100).kept_ways, KeptWays { resend: false, queue: true, steer: true }, "{agent:?}");
        let second = rig.turns.steer(rig.at(3200)).expect("the press hands the words over");
        assert_eq!(second.delivery, Delivery::Steer, "{agent:?}");
        assert_eq!(second.text, "Also fix the lexer.");
        assert!(rig.turns.steer(rig.at(3201)).is_none() && rig.turns.queue(rig.at(3202)).is_none(), "{agent:?}: not twice");
        // The Thread takes it in; the agent goes on and ends its turn.
        rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(3300));
        for event in [user_says("Also fix the lexer.", true), Event::Started] {
            rig.turns.thread_event(7, &event, rig.at(3400));
        }
        assert!(spoken(&rig).is_empty(), "{agent:?}: nothing is read while the turn is at work");
        rig.turns.thread_event(7, &end, rig.at(5000));
        assert_eq!(spoken(&rig), vec![REPLY.to_string()], "{agent:?}: the reply of the turn, once");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}");
        assert_eq!(rig.snap(5000).kept, None, "{agent:?}");
    }
}

#[test]
fn each_agent_takes_words_kept_for_another_turn_behind_it_and_its_reply_to_them_is_read_once() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        // A turn that the conversation did not begin is at work (the person typed, or the agent began it itself).
        looks(&mut rig, 100, true, QUEUES);
        assert!(talk_at(&mut rig, 1000, "Then run the tests.").is_none(), "{agent:?}");
        assert_eq!(rig.snap(2100).kept_ways, KeptWays { resend: false, queue: true, steer: false }, "{agent:?}");
        assert!(rig.turns.steer(rig.at(2150)).is_none(), "{agent:?}: not offered, not done");
        let queued = rig.turns.queue(rig.at(2200)).expect("the press hands the words over");
        assert_eq!(queued.delivery, Delivery::Queue, "{agent:?}");
        rig.turns.submitted(queued.turn, Submitted::Accepted, rig.at(2300));
        rig.turns.thread_event(7, &user_says("Then run the tests.", true), rig.at(2300));
        assert_eq!(rig.snap(2400).phase, Phase::Waiting, "{agent:?}");
        // The turn that was ahead ends, and ours begins and ends.
        rig.turns.thread_event(7, &done(Ended::Fine), rig.at(9000));
        assert!(spoken(&rig).is_empty(), "{agent:?}: the end of another turn is no reply to us");
        let mut told = turn_of(agent, "Then run the tests.", REPLY);
        told.remove(0);
        for event in &told {
            rig.turns.thread_event(7, event, rig.at(9500));
        }
        assert_eq!(spoken(&rig), vec![REPLY.to_string()], "{agent:?}");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}");
    }
}

#[test]
fn an_agent_whose_session_has_not_said_it_takes_a_message_into_a_turn_is_offered_the_queue_only() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    looks(&mut rig, 100, true, QUEUES);
    assert!(talk_at(&mut rig, 1000, "Then run the tests.").is_none());
    assert!(rig.turns.steer(rig.at(2200)).is_none());
    assert_eq!(rig.snap(2200).kept.map(|kept| kept.text), Some("Then run the tests.".to_string()));
    // Letting them go leaves nothing to hand over.
    rig.turns.discard(rig.at(2300));
    assert!(rig.turns.queue(rig.at(2400)).is_none() && rig.turns.steer(rig.at(2401)).is_none());
}

#[test]
fn a_press_after_the_conversation_ended_hands_over_nothing_and_a_late_outcome_is_let_go_of() {
    let mut rig = Rig::new(Agent::Codex, Config::default());
    looks(&mut rig, 100, true, STEERS);
    assert!(talk_at(&mut rig, 1000, "Then run the tests.").is_none());
    let queued = rig.turns.queue(rig.at(2200)).expect("handed over");
    rig.turns.end(rig.at(2300));
    assert!(rig.turns.steer(rig.at(2400)).is_none());
    assert!(rig.turns.submitted(queued.turn, Submitted::Refused(Refusal::Busy), rig.at(2500)).is_none());
    assert!(rig.turns.snapshot(rig.at(2600)).is_none());
}
