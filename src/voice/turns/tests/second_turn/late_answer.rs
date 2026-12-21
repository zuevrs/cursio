//! What the Thread tells late of words that may have gone: that it took them, that the turn begins, the first phrase of its reply, the reply, the end of a turn that was stopped. With the window on
//! the Thread it settles the doubt as it always did. With the window on another Thread it settles it the same way (the words went, and are no longer kept for the person), and the call stands still
//! for the Thread that it was begun with: nothing of it is said for the Thread that is shown, no microphone is opened for it, and a reply that comes is put aside until the window is back and the
//! person resumes the call. Each is run with every agent, with every way that the words came to be in doubt, for the first message of a call and for one that follows a turn that was read.

use super::target_then_pause::elsewhere;
use super::*;

/// A reply that is long enough for its first phrase to be said before the turn is over.
const TOLD: &str = "The parser dropped the last token of every line. I found it in the lexer, where the end of the line was never emitted. The fix is one change in the lexer, and the tests that failed now pass. Nothing else needed to change.";

/// How the words of a message came to be in doubt.
#[derive(Clone, Copy, Debug)]
enum Doubt {
    /// The Thread took them and never showed them as a turn.
    Unshown,
    /// The window did not say whether the Thread took them.
    Unsaid,
    /// The window said that they may have gone.
    Maybe,
}

const DOUBTS: [Doubt; 3] = [Doubt::Unshown, Doubt::Unsaid, Doubt::Maybe];

/// What the Thread tells late of the message.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Late {
    /// That it took the words.
    Accepted,
    /// That the turn begins.
    Took,
    /// That the turn is at work and the agent has said a whole first phrase of its reply.
    Early,
    /// That the turn is over, with its reply.
    Replied,
    /// That the turn was stopped and has no reply.
    Stopped,
}

const LATE: [Late; 5] = [Late::Accepted, Late::Took, Late::Early, Late::Replied, Late::Stopped];

/// What the Thread tells of a turn: `accepted` and `now` where it tells it late, `rest` once the call goes on with its Thread, and the reply that is read of it, once, if there is one.
struct LateTurn {
    accepted: bool,
    now: Vec<Event>,
    rest: Vec<Event>,
    reply: Option<&'static str>,
}

fn late_turn(agent: Agent, late: Late, asked: &str, reply: &'static str) -> LateTurn {
    let turn = turn_of(agent, asked, reply);
    match late {
        Late::Accepted => LateTurn { accepted: true, now: Vec::new(), rest: turn, reply: Some(reply) },
        Late::Took => LateTurn { accepted: false, now: turn[..2].to_vec(), rest: turn[2..].to_vec(), reply: Some(reply) },
        Late::Early => {
            // The agent says its reply a few words at a time: the first piece begins a message, and the others go on from it.
            let mut now = turn[..2].to_vec();
            now.extend(TOLD.split_inclusive(' ').enumerate().map(|(at, piece)| Event::Said { text: piece.into(), fresh: at == 0 }));
            LateTurn { accepted: false, now, rest: vec![done(Ended::Fine)], reply: Some(TOLD) }
        }
        Late::Replied => LateTurn { accepted: false, now: turn, rest: Vec::new(), reply: Some(reply) },
        Late::Stopped => LateTurn { accepted: false, now: stopped_turn(asked), rest: Vec::new(), reply: None },
    }
}

fn tell_late(rig: &mut Rig, sent: &Submission, turn: &LateTurn, ms: u64, what: &str) {
    if turn.accepted {
        assert!(rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(ms)).is_none(), "{what}");
    }
    for event in &turn.now {
        assert!(rig.turns.thread_event(7, event, rig.at(ms)).is_none(), "{what}");
    }
}

/// How long after the words were handed over the call has said that it does not know whether they went, in milliseconds: more than the longest of the times that the window and the Thread are given.
fn time_to_doubt() -> u64 {
    let timing = Config::default().timing;
    timing.send_within.max(timing.begin_within).as_millis() as u64 + 1000
}

/// A call whose message may or may not have gone (`how`), with the window on another Thread if `away`. `second` is a message that follows a turn that was answered and read. Returns the call, what was
/// handed over, the time that the call stands at, and what was read so far.
fn in_doubt(agent: Agent, how: Doubt, second: bool, away: bool) -> (Rig, Submission, u64, Vec<String>) {
    let mut rig = Rig::new(agent, Config::default());
    let (asked, handed) = if second {
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        (SECOND, 5000)
    } else {
        (FIRST, 1000)
    };
    let sent = talk(&mut rig, handed - 1000, asked);
    match how {
        Doubt::Unshown => assert!(rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(handed + 100)).is_none(), "{agent:?}"),
        Doubt::Unsaid => {}
        Doubt::Maybe => assert!(rig.turns.submitted(sent.turn, Submitted::Uncertain, rig.at(handed + 100)).is_none(), "{agent:?}"),
    }
    let at = handed + 100 + time_to_doubt();
    assert!(rig.turns.tick(rig.at(at)).is_none(), "{agent:?} {how:?}");
    let doubt = rig.snap(at);
    assert_eq!(doubt.phase, Phase::Paused(Pause::Uncertain), "{agent:?} {how:?}");
    assert_eq!(doubt.kept, Some(Kept { text: asked.into(), why: KeptWhy::Uncertain }), "{agent:?} {how:?}");
    if away {
        assert!(rig.turns.observe(elsewhere(agent), rig.at(at + 1000)).is_none(), "{agent:?} {how:?}");
    }
    let before = spoken(&rig);
    (rig, sent, at + 1000, before)
}

#[test]
fn what_the_thread_tells_late_of_words_that_may_have_gone_settles_them_and_leaves_the_call_standing_still_for_its_thread_until_the_person_resumes_it_there() {
    for agent in AGENTS {
        for how in DOUBTS {
            for second in [false, true] {
                for late in LATE {
                    let what = format!("{agent:?}, {how:?}, second {second}, {late:?}");
                    let (asked, reply) = if second { (SECOND, SECOND_REPLY) } else { (FIRST, FIRST_REPLY) };
                    let turn = late_turn(agent, late, asked, reply);
                    let (mut rig, sent, at, before) = in_doubt(agent, how, second, true);
                    let opened = rig.mic.borrow().opened.len();
                    let held = late == Late::Replied;

                    // The words went: they are no longer kept for the person, and it is the call's own Thread that it stands still for.
                    tell_late(&mut rig, &sent, &turn, at + 1_000, &what);
                    let shown = rig.snap(at + 1_100);
                    assert_eq!(shown.kept, None, "{what}: the words are known to have gone");
                    assert_ne!(shown.notice, Some(Notice::Uncertain), "{what}");
                    assert_eq!(spoken(&rig), before, "{what}: nothing is said for a Thread that the window does not show");
                    assert_eq!(shown.phase, Phase::Paused(Pause::Target), "{what}: the call stands still for the Thread that it was begun with");
                    assert_eq!(shown.reply_held, held, "{what}: a reply is put aside for the Thread that it is of");

                    // Whatever is pressed, and however long it takes, nothing is read and no microphone is opened for the Thread that is shown.
                    assert!(rig.turns.key_down(false, false, rig.at(at + 1_200)).is_none(), "{what}");
                    assert!(rig.turns.key_up(rig.at(at + 1_250)).is_none(), "{what}");
                    assert!(rig.turns.resume(rig.at(at + 1_300)).is_none(), "{what}");
                    for tick in 1..=40u64 {
                        assert!(rig.turns.tick(rig.at(at + 1_300 + tick * 1000)).is_none(), "{what}");
                    }
                    assert_eq!(spoken(&rig), before, "{what}: nothing is read later either");
                    assert_eq!(rig.mic.borrow().opened.len(), opened, "{what}: no microphone is opened for it");
                    let later = rig.snap(at + 42_000);
                    assert_eq!((later.phase, later.reply_held), (Phase::Paused(Pause::Target), held), "{what}: it is resumed for no Thread but its own");
                    assert!(rig.turns.resend(rig.at(at + 42_100)).is_none(), "{what}: the words went, and are not sent again");

                    // The window is back at the Thread: that begins nothing.
                    assert!(rig.turns.observe(open_look(agent), rig.at(at + 49_000)).is_none(), "{what}");
                    assert!(rig.turns.tick(rig.at(at + 49_500)).is_none(), "{what}");
                    assert_eq!(spoken(&rig), before, "{what}: the window's coming back reads nothing by itself");
                    assert_eq!(rig.snap(at + 49_600).phase, Phase::Paused(Pause::Target), "{what}");
                    assert_eq!(rig.mic.borrow().opened.len(), opened, "{what}");

                    // The person resumes the call, and it goes on where it was: what was put aside is read now, once, and the rest of a turn that is at work is told to a call that has its Thread.
                    assert!(rig.turns.resume(rig.at(at + 50_000)).is_none(), "{what}");
                    let mut expected = before.clone();
                    if held {
                        expected.push(reply.to_string());
                    }
                    assert_eq!(spoken(&rig), expected, "{what}: what was put aside is read when the call is resumed, and nothing else is");
                    if !turn.rest.is_empty() {
                        assert_eq!(rig.snap(at + 50_050).phase, Phase::Waiting, "{what}: the turn is still at work");
                        for event in &turn.rest {
                            assert!(rig.turns.thread_event(7, event, rig.at(at + 50_100)).is_none(), "{what}");
                        }
                        expected.extend(turn.reply.map(String::from));
                        assert_eq!(spoken(&rig), expected, "{what}: the reply is read once the turn is over");
                    }
                    if turn.reply.is_some() {
                        rig.voice_done(at + 54_000, Spoke::Finished);
                    }
                    assert_eq!(rig.snap(at + 54_100).phase, Phase::Idle, "{what}");
                    assert!(rig.turns.tick(rig.at(at + 84_000)).is_none(), "{what}");
                    assert_eq!(spoken(&rig), expected, "{what}: and not again");
                    assert_eq!(rig.mic.borrow().opened.len(), opened, "{what}: push to talk opens nothing by itself");
                }
            }
        }
    }
}

#[test]
fn what_the_thread_tells_late_of_words_that_may_have_gone_settles_them_as_it_did_while_the_window_shows_the_thread() {
    for agent in AGENTS {
        for how in DOUBTS {
            for second in [false, true] {
                for late in [Late::Accepted, Late::Took, Late::Replied, Late::Stopped] {
                    let what = format!("{agent:?}, {how:?}, second {second}, {late:?}");
                    let (asked, reply) = if second { (SECOND, SECOND_REPLY) } else { (FIRST, FIRST_REPLY) };
                    let turn = late_turn(agent, late, asked, reply);
                    let (mut rig, sent, at, before) = in_doubt(agent, how, second, false);
                    tell_late(&mut rig, &sent, &turn, at + 1_000, &what);
                    let shown = rig.snap(at + 1_100);
                    assert_eq!(shown.kept, None, "{what}: the words are known to have gone");
                    assert_ne!(shown.notice, Some(Notice::Uncertain), "{what}");
                    assert!(!shown.reply_held, "{what}");
                    let mut expected = before.clone();
                    match late {
                        Late::Accepted | Late::Took => {
                            assert_eq!(shown.phase, Phase::Waiting, "{what}: the reply is waited for");
                            assert_eq!(spoken(&rig), expected, "{what}");
                            for event in &turn.rest {
                                assert!(rig.turns.thread_event(7, event, rig.at(at + 1_500)).is_none(), "{what}");
                            }
                            expected.extend(turn.reply.map(String::from));
                        }
                        Late::Replied => {
                            assert_eq!(shown.phase, Phase::Speaking, "{what}: the reply is read at once");
                            expected.extend(turn.reply.map(String::from));
                        }
                        Late::Stopped => assert_eq!(shown.phase, Phase::Idle, "{what}"),
                        Late::Early => unreachable!(),
                    }
                    assert_eq!(spoken(&rig), expected, "{what}: the reply is read once, and at once");
                }
            }
        }
    }
}

#[test]
fn a_reply_that_is_told_after_the_window_is_back_and_before_the_call_is_resumed_waits_for_the_person() {
    for agent in AGENTS {
        for how in DOUBTS {
            for second in [false, true] {
                let what = format!("{agent:?}, {how:?}, second {second}");
                let (asked, reply) = if second { (SECOND, SECOND_REPLY) } else { (FIRST, FIRST_REPLY) };
                let turn = late_turn(agent, Late::Took, asked, reply);
                let (mut rig, sent, at, before) = in_doubt(agent, how, second, true);
                let opened = rig.mic.borrow().opened.len();
                // The turn shows while the window is elsewhere, and the window is back before the reply is told.
                tell_late(&mut rig, &sent, &turn, at + 1_000, &what);
                assert_eq!(rig.snap(at + 1_100).phase, Phase::Paused(Pause::Target), "{what}");
                assert!(rig.turns.observe(open_look(agent), rig.at(at + 9_000)).is_none(), "{what}");
                for event in &turn.rest {
                    assert!(rig.turns.thread_event(7, event, rig.at(at + 10_000)).is_none(), "{what}");
                }
                assert!(rig.snap(at + 10_100).reply_held, "{what}: the reply waits for the person to resume the call");
                for tick in 1..=10u64 {
                    assert!(rig.turns.tick(rig.at(at + 10_100 + tick * 1000)).is_none(), "{what}");
                }
                assert_eq!(spoken(&rig), before, "{what}: it is not read by itself");
                assert_eq!(rig.mic.borrow().opened.len(), opened, "{what}");
                assert!(rig.turns.resume(rig.at(at + 21_000)).is_none(), "{what}");
                let expected = [before.clone(), vec![reply.to_string()]].concat();
                assert_eq!(spoken(&rig), expected, "{what}: it is read when the call is resumed, once");
                rig.voice_done(at + 25_000, Spoke::Finished);
                assert_eq!(rig.snap(at + 25_100).phase, Phase::Idle, "{what}");
                assert!(rig.turns.tick(rig.at(at + 55_000)).is_none(), "{what}");
                assert_eq!(spoken(&rig), expected, "{what}: and not again");
                assert_eq!(rig.mic.borrow().opened.len(), opened, "{what}");
            }
        }
    }
}

#[test]
fn a_call_that_listens_by_itself_opens_no_microphone_for_the_thread_that_the_window_shows_when_a_late_answer_comes_and_listens_again_once_resumed_at_its_own() {
    for agent in AGENTS {
        for how in DOUBTS {
            for late in [Late::Took, Late::Replied] {
                let what = format!("{agent:?}, {how:?}, {late:?}");
                let turn = late_turn(agent, late, FIRST, FIRST_REPLY);
                let mut rig = Rig::new(agent, hands_free_config());
                assert!(rig.turns.listen(rig.at(0)).is_none(), "{what}");
                assert!(rig.hear(500, Heard::Words("run the tests".into())).is_none(), "{what}");
                assert!(rig.turns.tick(rig.at(1700)).is_none(), "{what}");
                assert!(rig.turns.tick(rig.at(3700)).is_none(), "{what}");
                let sent = rig.hear(3800, Heard::Said(FIRST.into())).expect("the phrase goes after its pause");
                match how {
                    Doubt::Unshown => assert!(rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(3900)).is_none(), "{what}"),
                    Doubt::Unsaid => {}
                    Doubt::Maybe => assert!(rig.turns.submitted(sent.turn, Submitted::Uncertain, rig.at(3900)).is_none(), "{what}"),
                }
                let at = 3900 + time_to_doubt();
                assert!(rig.turns.tick(rig.at(at)).is_none(), "{what}");
                assert_eq!(rig.snap(at).phase, Phase::Paused(Pause::Uncertain), "{what}");
                assert!(rig.turns.observe(elsewhere(agent), rig.at(at + 1_000)).is_none(), "{what}");
                let opened = rig.mic.borrow().opened.len();
                tell_late(&mut rig, &sent, &turn, at + 2_000, &what);
                let shown = rig.snap(at + 2_100);
                assert_eq!((shown.phase, shown.kept), (Phase::Paused(Pause::Target), None), "{what}: it stands still for its Thread, and the words went");
                assert!(spoken(&rig).is_empty(), "{what}: nothing is said for a Thread that the window does not show");
                for tick in 1..=60u64 {
                    assert!(rig.turns.tick(rig.at(at + 2_100 + tick * 1000)).is_none(), "{what}");
                }
                assert!(rig.turns.listen(rig.at(at + 63_000)).is_none(), "{what}");
                assert_eq!(rig.mic.borrow().opened.len(), opened, "{what}: no microphone is opened for the Thread that the window shows");
                // The window is back, and the person resumes the call: the reply that waited is read, and the call listens again for its own Thread once it is read.
                assert!(rig.turns.observe(open_look(agent), rig.at(at + 70_000)).is_none(), "{what}");
                assert!(rig.turns.tick(rig.at(at + 71_000)).is_none(), "{what}");
                assert_eq!((rig.snap(at + 71_100).phase, rig.mic.borrow().opened.len()), (Phase::Paused(Pause::Target), opened), "{what}: coming back opens nothing");
                assert!(rig.turns.resume(rig.at(at + 72_000)).is_none(), "{what}");
                for event in &turn.rest {
                    assert!(rig.turns.thread_event(7, event, rig.at(at + 72_100)).is_none(), "{what}");
                }
                assert_eq!(spoken(&rig), [FIRST_REPLY], "{what}: the reply is read once");
                rig.voice_done(at + 76_000, Spoke::Finished);
                assert!(rig.turns.tick(rig.at(at + 80_000)).is_none(), "{what}");
                assert_eq!((rig.snap(at + 80_100).phase, rig.mic.borrow().opened.len()), (Phase::Listening, opened + 1), "{what}: it listens again for the Thread it was begun for");
                assert_eq!(spoken(&rig), [FIRST_REPLY], "{what}: and the reply is not read again");
            }
        }
    }
}
