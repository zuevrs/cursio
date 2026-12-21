//! A call that stands still for another Thread and is paused and resumed before the window is back. A call is tied to one Thread: for as long as the window shows another, what was put aside for it is
//! not read and the microphone is not opened for it, whatever stopped it (the window's leaving, the person's pause, a sleep) and in whatever order. Once the window is back and the person resumes it, it
//! goes on where it was, and the reply that waited is read, once. Around it, what stays as it was: words that may have gone are the person's to settle, a call that stands still for another Thread is
//! resumed for the Thread it was begun for and for no other, and a pause of the person's with the window on the Thread. Each is run with every agent.

use super::*;

/// A Thread that is not the call's.
pub(super) fn elsewhere(agent: Agent) -> Look {
    Look { binding: Some(Binding { thread: 8, ..binding(agent) }), facts: Facts::open() }
}

/// A call after its first turn, whose second message is answered while the person follows up by the key: the reply is put aside until the talk is over.
fn with_a_reply_put_aside(agent: Agent) -> Rig {
    let mut rig = Rig::new(agent, Config::default());
    first_turn(&mut rig, agent);
    rig.voice_done(3000, Spoke::Finished);
    let second = talk(&mut rig, 4000, SECOND);
    rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(5100));
    assert_eq!(rig.snap(5100).phase, Phase::Waiting, "{agent:?}");
    assert!(rig.turns.key_down(false, false, rig.at(5200)).is_none(), "{agent:?}: the person goes on talking");
    for event in turn_of(agent, SECOND, SECOND_REPLY) {
        assert!(rig.turns.thread_event(7, &event, rig.at(5300)).is_none(), "{agent:?}");
    }
    assert!(rig.snap(5300).reply_held, "{agent:?}: the reply waits for the talk");
    assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: and is not read over it");
    rig
}

/// What holds from the stop at another Thread until the window is back, whatever came between: nothing is read, the key opens no microphone, the call stands still for the Thread and the reply that was
/// put aside is still put aside. `opened` is the number of microphones that were opened before it.
fn stands_still(rig: &mut Rig, agent: Agent, opened: usize, from: u64, what: &str) {
    assert_eq!(spoken(rig), [FIRST_REPLY], "{agent:?} {what}: what was put aside for the Thread is not read while the window shows another");
    assert_eq!(rig.snap(from).phase, Phase::Paused(Pause::Target), "{agent:?} {what}");
    assert!(rig.snap(from).reply_held, "{agent:?} {what}: it is still put aside for the Thread that it is of");
    assert!(rig.turns.key_down(false, false, rig.at(from + 100)).is_none(), "{agent:?} {what}");
    assert!(rig.turns.key_up(rig.at(from + 150)).is_none(), "{agent:?} {what}");
    assert_eq!(rig.mic.borrow().opened.len(), opened, "{agent:?} {what}: no microphone is opened for a Thread that the window does not show");
    for second in 1..=40u64 {
        assert!(rig.turns.tick(rig.at(from + 200 + second * 1000)).is_none(), "{agent:?} {what}");
    }
    assert_eq!(spoken(rig), [FIRST_REPLY], "{agent:?} {what}: nothing is read later either");
    assert_eq!(rig.mic.borrow().opened.len(), opened, "{agent:?} {what}");
    assert_eq!(rig.snap(from + 41_000).phase, Phase::Paused(Pause::Target), "{agent:?} {what}");
}

/// The window is back at the Thread, and the person resumes the call: it goes on where it was, and the reply that waited is read now, once.
fn comes_back_and_goes_on(rig: &mut Rig, agent: Agent, from: u64, what: &str) {
    assert!(rig.turns.observe(open_look(agent), rig.at(from)).is_none(), "{agent:?} {what}");
    assert_eq!(spoken(rig), [FIRST_REPLY], "{agent:?} {what}: the window's coming back reads nothing by itself");
    assert_eq!(rig.snap(from + 100).phase, Phase::Paused(Pause::Target), "{agent:?} {what}: and goes on with nothing");
    assert!(rig.turns.resume(rig.at(from + 1000)).is_none(), "{agent:?} {what}");
    assert_eq!(spoken(rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?} {what}: the reply that waited is read now, once");
    assert!(!rig.snap(from + 1100).reply_held, "{agent:?} {what}");
    rig.voice_done(from + 5000, Spoke::Finished);
    assert_eq!(rig.snap(from + 5100).phase, Phase::Idle, "{agent:?} {what}");
    assert!(rig.turns.tick(rig.at(from + 30_000)).is_none(), "{agent:?} {what}");
    assert_eq!(spoken(rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?} {what}: and not again");
}

#[test]
fn a_reply_that_waits_is_not_read_for_another_thread_by_a_pause_and_a_resume_before_the_window_is_back() {
    for agent in AGENTS {
        let mut rig = with_a_reply_put_aside(agent);
        assert!(rig.turns.observe(elsewhere(agent), rig.at(5400)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(5400).phase, Phase::Paused(Pause::Target), "{agent:?}: the window left, and the call stands still for the Thread");
        let opened = rig.mic.borrow().opened.len();
        assert!(rig.turns.pause(rig.at(5500)).is_none(), "{agent:?}");
        assert!(rig.turns.resume(rig.at(5600)).is_none(), "{agent:?}");
        stands_still(&mut rig, agent, opened, 5700, "after a pause and a resume");
        comes_back_and_goes_on(&mut rig, agent, 50_000, "after a pause and a resume");
    }
}

#[test]
fn a_reply_that_waits_is_not_read_for_another_thread_by_a_sleep_a_waking_and_a_resume_before_the_window_is_back() {
    for agent in AGENTS {
        let mut rig = with_a_reply_put_aside(agent);
        assert!(rig.turns.observe(elsewhere(agent), rig.at(5400)).is_none(), "{agent:?}");
        let opened = rig.mic.borrow().opened.len();
        assert!(rig.turns.sleep(rig.at(5500)).is_none(), "{agent:?}");
        assert!(rig.turns.wake(rig.at(5600)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(5600).phase, Phase::Paused(Pause::Sleep), "{agent:?}: waking is not resuming");
        assert!(rig.turns.resume(rig.at(5700)).is_none(), "{agent:?}");
        stands_still(&mut rig, agent, opened, 5800, "after a sleep, a waking and a resume");
        comes_back_and_goes_on(&mut rig, agent, 50_000, "after a sleep, a waking and a resume");
    }
}

#[test]
fn a_reply_that_came_over_a_pause_is_not_read_for_another_thread_when_the_window_moved_under_the_pause() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        let second = talk(&mut rig, 4000, SECOND);
        rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(5100));
        assert!(rig.turns.pause(rig.at(5200)).is_none(), "{agent:?}");
        for event in turn_of(agent, SECOND, SECOND_REPLY) {
            assert!(rig.turns.thread_event(7, &event, rig.at(5300)).is_none(), "{agent:?}");
        }
        assert!(rig.snap(5300).reply_held, "{agent:?}: nothing is said to a person who paused the call");
        // The window moves under the pause, and the person resumes before it is back: the reply is not read for the Thread that is shown.
        assert!(rig.turns.observe(elsewhere(agent), rig.at(5400)).is_none(), "{agent:?}");
        let opened = rig.mic.borrow().opened.len();
        assert!(rig.turns.resume(rig.at(5500)).is_none(), "{agent:?}");
        stands_still(&mut rig, agent, opened, 5600, "after the window moved under a pause");
        comes_back_and_goes_on(&mut rig, agent, 50_000, "after the window moved under a pause");
    }
}

#[test]
fn a_reply_that_waits_is_read_once_when_the_window_is_back_before_the_pause_and_the_resume() {
    for agent in AGENTS {
        let mut rig = with_a_reply_put_aside(agent);
        assert!(rig.turns.observe(elsewhere(agent), rig.at(5400)).is_none(), "{agent:?}");
        assert!(rig.turns.observe(open_look(agent), rig.at(5500)).is_none(), "{agent:?}");
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: the window's coming back reads nothing by itself");
        // The person's pause and resume with the window on the Thread are what they always were.
        assert!(rig.turns.pause(rig.at(5600)).is_none(), "{agent:?}");
        assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}");
        assert!(rig.turns.resume(rig.at(5700)).is_none(), "{agent:?}");
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}: the reply is read, once");
        rig.voice_done(9000, Spoke::Finished);
        assert!(rig.turns.tick(rig.at(30_000)).is_none(), "{agent:?}");
        assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?}: and not again");
    }
}

#[test]
fn a_call_that_listens_by_itself_does_not_open_the_microphone_for_another_thread_after_a_pause_and_a_resume_and_listens_again_only_when_resumed_at_its_thread() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, hands_free_config());
        assert!(rig.turns.listen(rig.at(100)).is_none(), "{agent:?}");
        assert_eq!((rig.snap(100).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 1), "{agent:?}");
        assert!(rig.turns.observe(elsewhere(agent), rig.at(200)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(200).phase, Phase::Paused(Pause::Target), "{agent:?}");
        assert!(rig.turns.pause(rig.at(300)).is_none(), "{agent:?}");
        assert!(rig.turns.resume(rig.at(400)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(400).phase, Phase::Paused(Pause::Target), "{agent:?}: the call does not go on, and does not listen, for a Thread that the window does not show");
        for second in 1..=60u64 {
            assert!(rig.turns.tick(rig.at(400 + second * 1000)).is_none(), "{agent:?}");
        }
        assert!(rig.turns.key_down(false, false, rig.at(61_000)).is_none(), "{agent:?}");
        assert!(rig.turns.key_up(rig.at(61_100)).is_none(), "{agent:?}");
        assert_eq!(rig.mic.borrow().opened.len(), 1, "{agent:?}: neither a tick nor the key opens a microphone for it");
        // The window is back: nothing is begun by that, and the call listens again once the person resumes it.
        assert!(rig.turns.observe(open_look(agent), rig.at(62_000)).is_none(), "{agent:?}");
        for second in 1..=10u64 {
            assert!(rig.turns.tick(rig.at(62_000 + second * 1000)).is_none(), "{agent:?}");
        }
        assert_eq!((rig.snap(72_000).phase, rig.mic.borrow().opened.len()), (Phase::Paused(Pause::Target), 1), "{agent:?}: coming back opens nothing");
        assert!(rig.turns.resume(rig.at(73_000)).is_none(), "{agent:?}");
        assert!(rig.turns.tick(rig.at(74_000)).is_none(), "{agent:?}");
        assert_eq!((rig.snap(74_000).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 2), "{agent:?}: it listens again for the Thread it was begun for");
    }
}

#[test]
fn words_that_may_have_gone_stay_the_persons_whatever_is_pressed_while_the_window_shows_another_thread_and_go_once_when_they_say_so() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let sent = talk(&mut rig, 0, FIRST);
        rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1100));
        // The Thread took them and never showed them as a turn: the call does not know whether they went.
        assert!(rig.turns.tick(rig.at(40_000)).is_none(), "{agent:?}");
        let before = rig.snap(40_000);
        assert_eq!(before.phase, Phase::Paused(Pause::Uncertain), "{agent:?}");
        assert_eq!(before.kept.as_ref().map(|kept| (kept.why.clone(), kept.text.clone())), Some((KeptWhy::Uncertain, FIRST.to_string())), "{agent:?}");
        assert!(rig.turns.observe(elsewhere(agent), rig.at(41_000)).is_none(), "{agent:?}");
        assert!(rig.turns.pause(rig.at(41_100)).is_none(), "{agent:?}");
        assert!(rig.turns.resume(rig.at(41_200)).is_none(), "{agent:?}");
        assert!(rig.turns.sleep(rig.at(41_300)).is_none(), "{agent:?}");
        assert!(rig.turns.wake(rig.at(41_400)).is_none(), "{agent:?}");
        assert!(rig.turns.resume(rig.at(41_500)).is_none(), "{agent:?}");
        let after = rig.snap(41_600);
        assert_eq!(after.phase, Phase::Paused(Pause::Uncertain), "{agent:?}: a stop and a resume do not settle the doubt");
        assert_eq!(after.kept, before.kept, "{agent:?}: and the words are as they were");
        assert!(spoken(&rig).is_empty(), "{agent:?}");
        assert!(rig.turns.observe(open_look(agent), rig.at(42_000)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(42_100).phase, Phase::Paused(Pause::Uncertain), "{agent:?}: neither does the window's coming back");
        let again = rig.turns.resend(rig.at(43_000)).expect("the person sends the words again");
        assert_eq!(again.text, FIRST, "{agent:?}");
        assert!(rig.turns.resend(rig.at(43_100)).is_none(), "{agent:?}: and the second press is nothing");
    }
}

#[test]
fn a_call_that_stands_still_for_another_thread_is_resumed_only_for_the_thread_it_was_begun_for() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        first_turn(&mut rig, agent);
        rig.voice_done(3000, Spoke::Finished);
        assert!(rig.turns.observe(elsewhere(agent), rig.at(4000)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4000).phase, Phase::Paused(Pause::Target), "{agent:?}");
        assert!(rig.turns.resume(rig.at(4100)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4100).phase, Phase::Paused(Pause::Target), "{agent:?}: not resumed for the Thread that the window shows");
        assert!(rig.turns.pause(rig.at(4200)).is_none(), "{agent:?}");
        assert!(rig.turns.resume(rig.at(4300)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4300).phase, Phase::Paused(Pause::Target), "{agent:?}: nor after a pause of the person's");
        assert!(rig.turns.observe(open_look(agent), rig.at(4400)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4400).phase, Phase::Paused(Pause::Target), "{agent:?}: coming back begins nothing");
        assert!(rig.turns.resume(rig.at(4500)).is_none(), "{agent:?}");
        assert_eq!(rig.snap(4500).phase, Phase::Idle, "{agent:?}: resumed for the Thread that it was begun for");
        assert_eq!(rig.mic.borrow().opened.len(), 1, "{agent:?}: push to talk opens nothing by itself");
    }
}

#[test]
fn a_pause_and_a_sleep_with_the_window_on_the_thread_read_the_reply_that_came_over_them_when_the_call_is_resumed_once() {
    for agent in AGENTS {
        for asleep in [false, true] {
            let mut rig = Rig::new(agent, Config::default());
            first_turn(&mut rig, agent);
            rig.voice_done(3000, Spoke::Finished);
            let second = talk(&mut rig, 4000, SECOND);
            rig.turns.submitted(second.turn, Submitted::Accepted, rig.at(5100));
            let stop = if asleep { rig.turns.sleep(rig.at(5200)) } else { rig.turns.pause(rig.at(5200)) };
            assert!(stop.is_none(), "{agent:?}");
            for event in turn_of(agent, SECOND, SECOND_REPLY) {
                assert!(rig.turns.thread_event(7, &event, rig.at(5300)).is_none(), "{agent:?}");
            }
            assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?} asleep {asleep}: nothing is said to a person who stopped the call");
            assert!(rig.snap(5300).reply_held, "{agent:?} asleep {asleep}");
            if asleep {
                assert!(rig.turns.wake(rig.at(6000)).is_none(), "{agent:?}");
                assert_eq!(spoken(&rig), [FIRST_REPLY], "{agent:?}: waking is not resuming");
            }
            assert!(rig.turns.resume(rig.at(7000)).is_none(), "{agent:?}");
            assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?} asleep {asleep}: the reply is read when the call is resumed");
            assert!(!rig.snap(7100).reply_held, "{agent:?}");
            rig.voice_done(9000, Spoke::Finished);
            assert_eq!(rig.snap(9000).phase, Phase::Idle, "{agent:?}");
            assert!(rig.turns.tick(rig.at(30_000)).is_none(), "{agent:?}");
            assert_eq!(spoken(&rig), [FIRST_REPLY, SECOND_REPLY], "{agent:?} asleep {asleep}: once");
        }
    }
}
