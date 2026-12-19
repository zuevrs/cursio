//! The sentence of the voice (`Turns::sample`) while something else is going on around it: a reply that waits for it or is put aside for it, a second sentence, a stop, a pause, a failed voice,
//! a microphone that is shut or lost, the end of the call. What is kept apart is the sentence and what the conversation is: the sentence is never a message, a stop of it is a stop whichever way
//! it is asked for, and what is read after it is read as any reply is. Stand-ins for the microphone and the voice; the time is the test's.

use super::super::*;
use super::fixtures::*;
use crate::chat::Event;
use crate::speech::Heard;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const SENTENCE: &str = "This is how replies will sound.";
const OTHER_VOICE: &str = "Another voice says this one instead.";
const REPLY: &str = "The suite is green. Two files changed.";

fn said(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

/// Nothing goes to the Thread: what these calls would hand over is nothing.
fn nothing_goes(sent: Option<Submission>, when: &str) {
    assert!(sent.is_none(), "{when}: nothing may go, and this did: {sent:?}");
}

/// The person says a message with the key, the Thread takes it and the agent is at work. What the agent will tell is returned.
fn at_work(rig: &mut Rig) -> Vec<Event> {
    rig.turns.key_down(false, false, rig.at(0));
    rig.hear(300, Heard::Words("fix the parser".into()));
    rig.turns.key_up(rig.at(900));
    let sent = rig.hear(1000, Heard::Said("Fix the parser.".into())).expect("the words go");
    let events = claude_turn("Fix the parser.", REPLY);
    rig.turns.submitted(sent.turn, Submitted::Accepted, rig.at(1050));
    for event in &events[..2] {
        rig.turns.thread_event(7, event, rig.at(1060));
    }
    assert_eq!(rig.snap(1100).phase, Phase::Waiting, "the agent is at work");
    events
}

/// The agent has answered and the reply is being read.
fn reply_is_being_read(rig: &mut Rig) {
    let events = at_work(rig);
    for event in &events[2..] {
        rig.turns.thread_event(7, event, rig.at(1100));
    }
    assert_eq!(rig.snap(1200).phase, Phase::Speaking);
    assert_eq!(said(rig), [REPLY]);
}

#[test]
fn a_sentence_that_is_stopped_is_stopped_for_good_by_the_stop_and_by_the_key_of_a_hands_free_call() {
    for key in [false, true] {
        let mut rig = Rig::new(Agent::Claude, hands_free_config());
        nothing_goes(rig.turns.hands_free(false, rig.at(0)), "push to talk");
        reply_is_being_read(&mut rig);
        nothing_goes(rig.turns.hands_free(true, rig.at(1250)), "hands-free");
        nothing_goes(rig.turns.listen(rig.at(1260)), "armed while the voice speaks");
        assert!(rig.turns.sample(SENTENCE, rig.at(1500)));
        let sentence = rig.voice.borrow().last();
        assert!(rig.snap(1500).reply_held, "the reply is put aside for it");
        if key {
            nothing_goes(rig.turns.key_down(false, false, rig.at(1700)), "the key");
        } else {
            nothing_goes(rig.turns.interrupt(rig.at(1700)), "the stop");
        }
        assert!(rig.voice.borrow().stopped.contains(&sentence), "key {key}: the sentence is cut");
        assert!(!rig.snap(1700).reply_held, "key {key}: the reply that was put aside is left in the Thread");
        nothing_goes(rig.turns.tick(rig.at(9000)), "time");
        assert_eq!(said(&rig), [REPLY, SENTENCE], "key {key}: and nothing is begun again");
        assert!(rig.snap(9000).armed, "key {key}: hands-free listens, as it does after any stop");
    }
}

#[test]
fn the_key_of_a_hands_free_call_still_stops_a_reply_that_is_read_and_a_sentence_that_has_no_reply_behind_it() {
    // The reply is read and the key stops it: it is not read again, and what was never put aside is not made up.
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    nothing_goes(rig.turns.hands_free(false, rig.at(0)), "push to talk");
    reply_is_being_read(&mut rig);
    let reply = rig.voice.borrow().last();
    nothing_goes(rig.turns.hands_free(true, rig.at(1250)), "hands-free");
    nothing_goes(rig.turns.listen(rig.at(1260)), "armed");
    nothing_goes(rig.turns.key_down(false, false, rig.at(1500)), "the key over the reply");
    assert_eq!(rig.voice.borrow().stopped, vec![reply]);
    nothing_goes(rig.turns.tick(rig.at(9000)), "time");
    assert_eq!(said(&rig), [REPLY], "the reply is not read again");
    // A sentence with nothing behind it is stopped by the key, and nothing is said in its place.
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    nothing_goes(rig.turns.listen(rig.at(0)), "armed");
    assert!(rig.turns.sample(SENTENCE, rig.at(100)));
    let sentence = rig.voice.borrow().last();
    nothing_goes(rig.turns.key_down(false, false, rig.at(300)), "the key over the sentence");
    assert_eq!(rig.voice.borrow().stopped, vec![sentence]);
    nothing_goes(rig.turns.tick(rig.at(9000)), "time");
    assert_eq!(said(&rig), [SENTENCE]);
}

/// A voice that is told to fail the first things that it is asked to say, and that tells what the process held when it said each of the others.
struct StumblingVoice {
    stumbles: Rc<Cell<u32>>,
    said: Rc<RefCell<Vec<(String, bool)>>>,
    live: Option<SpeechId>,
}

impl Speaker for StumblingVoice {
    fn speak(&mut self, id: SpeechId, text: &str, _language: &str) -> Result<(), NoVoice> {
        if self.stumbles.get() > 0 {
            self.stumbles.set(self.stumbles.get() - 1);
            return Err(NoVoice::Failed("the synthesizer stumbled".into()));
        }
        self.said.borrow_mut().push((text.to_string(), preferences().anywhere));
        self.live = Some(id);
        Ok(())
    }

    fn stop(&mut self, id: SpeechId) {
        if self.live == Some(id) {
            self.live = None;
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        Vec::new()
    }

    fn busy(&self) -> bool {
        self.live.is_some()
    }
}

#[test]
fn a_sentence_that_cannot_be_said_does_not_lend_its_voice_to_the_reply_that_is_read_again_in_its_place() {
    let stumbles = Rc::new(Cell::new(0));
    let said = Rc::new(RefCell::new(Vec::new()));
    let (_, mic, _) = devices();
    let clock = Clock::new();
    let voice = StumblingVoice { stumbles: stumbles.clone(), said: said.clone(), live: None };
    let mut turns = Turns::new(Box::new(FakeMic(mic.clone())), Box::new(voice));
    turns.start(binding(Agent::Claude), Config::default(), open_look(Agent::Claude), clock.at(0)).expect("the conversation begins");
    let mut rig = Rig { turns, mic, voice: Rc::new(RefCell::new(VoiceState::default())), clock, agent: Agent::Claude, facts: Facts::open() };
    let chosen = Prefs { voice: "stand-in.milena".into(), pace: Pace::Fast, anywhere: false };
    set_preferences(chosen.clone());
    let events = at_work(&mut rig);
    for event in &events[2..] {
        rig.turns.thread_event(7, event, rig.at(1100));
    }
    assert_eq!(*said.borrow(), [(REPLY.to_string(), false)], "a reply goes to the voice that fits its language");
    // The voice stumbles over the sentence, and the reply that was put aside for it is read again at once.
    stumbles.set(1);
    assert!(rig.turns.sample(SENTENCE, rig.at(1500)));
    assert_eq!(*said.borrow(), [(REPLY.to_string(), false), (REPLY.to_string(), false)], "it is read again as it was the first time, and not by the voice of the sentence");
    assert_eq!(rig.snap(1500).notice, Some(Notice::NoVoice(NoVoice::Failed("the synthesizer stumbled".into()))), "the person is told");
    assert_eq!(preferences(), chosen, "and what the person chose is as it was");
    // A sentence that is said is still said by the chosen voice whatever its language, and the reply after it is read by the language that it is in.
    rig.turns.interrupt(rig.at(2000));
    assert!(rig.turns.sample(SENTENCE, rig.at(2100)));
    assert_eq!(said.borrow().last(), Some(&(SENTENCE.to_string(), true)));
    assert_eq!(preferences(), chosen);
    set_preferences(Prefs::default());
}

#[test]
fn going_on_over_a_sentence_in_a_hands_free_call_lets_the_room_go_quiet_before_it_listens() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    nothing_goes(rig.turns.listen(rig.at(0)), "armed");
    nothing_goes(rig.turns.pause(rig.at(100)), "pause");
    assert!(rig.turns.sample(SENTENCE, rig.at(200)));
    let opened = rig.mic.borrow().opened.len();
    nothing_goes(rig.turns.resume(rig.at(500)), "going on");
    nothing_goes(rig.turns.tick(rig.at(500)), "the same instant");
    assert_eq!(rig.mic.borrow().opened.len(), opened, "the voice was cut this instant: the microphone is not opened in it");
    nothing_goes(rig.turns.tick(rig.at(900)), "a moment later");
    assert_eq!(rig.mic.borrow().opened.len(), opened + 1, "it listens once the room is quiet, as it does after the stop");
    assert_eq!(rig.snap(900).phase, Phase::Listening);
    // Going on over a pause that no sentence was said over is as it was: it listens at once.
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    nothing_goes(rig.turns.listen(rig.at(0)), "armed");
    nothing_goes(rig.turns.pause(rig.at(100)), "pause");
    let opened = rig.mic.borrow().opened.len();
    nothing_goes(rig.turns.resume(rig.at(500)), "going on");
    nothing_goes(rig.turns.tick(rig.at(500)), "the same instant");
    assert_eq!(rig.mic.borrow().opened.len(), opened + 1);
}

#[test]
fn a_second_sentence_before_the_first_is_over_takes_its_place_while_the_agent_is_at_work() {
    for finished_first in [false, true] {
        let mut rig = Rig::new(Agent::Claude, Config::default());
        let events = at_work(&mut rig);
        assert!(rig.turns.sample(SENTENCE, rig.at(1200)));
        let first = rig.voice.borrow().last();
        if finished_first {
            // It was done in the very instant that the second voice was asked for: its word is not yet taken.
            rig.voice.borrow_mut().ended.push((first, Spoke::Finished));
        }
        assert!(rig.turns.sample(OTHER_VOICE, rig.at(1400)));
        assert_eq!(rig.voice.borrow().stopped, vec![first], "finished {finished_first}: the first is cut");
        assert_eq!(rig.snap(1400).saying.as_deref(), Some(OTHER_VOICE));
        let ignored = rig.turns.ignored();
        if !finished_first {
            rig.voice.borrow_mut().ended.push((first, Spoke::Cut));
            rig.voice.borrow_mut().ended.push((first, Spoke::Finished));
        }
        nothing_goes(rig.turns.tick(rig.at(1500)), "the end of the first, late");
        assert!(rig.turns.ignored() > ignored, "finished {finished_first}: what is said of the first is let go of");
        assert_eq!(rig.snap(1500).phase, Phase::Speaking, "finished {finished_first}: the second goes on");
        assert_eq!(rig.snap(1500).saying.as_deref(), Some(OTHER_VOICE));
        for event in &events[2..] {
            nothing_goes(rig.turns.thread_event(7, event, rig.at(1600)), "the reply");
        }
        assert!(rig.snap(1600).reply_held, "finished {finished_first}: the reply waits for the second");
        assert_eq!(said(&rig), [SENTENCE, OTHER_VOICE]);
        rig.voice_done(2600, Spoke::Finished);
        assert_eq!(said(&rig), [SENTENCE, OTHER_VOICE, REPLY], "finished {finished_first}: and is read once the second is over");
        assert_eq!(rig.mic.borrow().opened.len(), 1, "the microphone was opened for the message and for nothing else");
        rig.voice_done(5000, Spoke::Finished);
        assert_eq!(rig.snap(5000).phase, Phase::Idle);
        assert_eq!(said(&rig).len(), 3, "nothing is said a fourth time");
    }
}

#[test]
fn a_stop_over_a_sentence_while_the_agent_is_at_work_goes_back_to_waiting_and_the_reply_that_comes_is_read() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let events = at_work(&mut rig);
    assert!(rig.turns.sample(SENTENCE, rig.at(1200)));
    let sentence = rig.voice.borrow().last();
    nothing_goes(rig.turns.interrupt(rig.at(1400)), "the stop");
    assert_eq!(rig.voice.borrow().stopped, vec![sentence]);
    assert_eq!(rig.snap(1400).phase, Phase::Waiting, "the agent is still at work");
    nothing_goes(rig.turns.tick(rig.at(9000)), "time");
    assert_eq!(said(&rig), [SENTENCE], "nothing begins again by itself");
    rig.voice.borrow_mut().ended.push((sentence, Spoke::Cut));
    nothing_goes(rig.turns.tick(rig.at(9100)), "the end of what was cut, late");
    assert_eq!(rig.snap(9100).phase, Phase::Waiting);
    for event in &events[2..] {
        rig.turns.thread_event(7, event, rig.at(9200));
    }
    assert_eq!(said(&rig), [SENTENCE, REPLY], "a reply that comes after the stop is not behind it: it is read as any");
}

#[test]
fn a_paused_call_keeps_the_reply_for_its_return_whether_the_sentence_is_heard_to_its_end_or_gone_on_over() {
    for gone_on_over in [false, true] {
        let mut rig = Rig::new(Agent::Claude, Config::default());
        let events = at_work(&mut rig);
        nothing_goes(rig.turns.pause(rig.at(1150)), "pause");
        assert!(rig.turns.sample(SENTENCE, rig.at(1200)));
        let sentence = rig.voice.borrow().last();
        assert_eq!(rig.snap(1200).phase, Phase::Paused(Pause::Person));
        for event in &events[2..] {
            nothing_goes(rig.turns.thread_event(7, event, rig.at(1300)), "the reply");
        }
        assert!(rig.snap(1300).reply_held);
        if gone_on_over {
            nothing_goes(rig.turns.resume(rig.at(1400)), "going on");
            assert!(rig.voice.borrow().stopped.contains(&sentence), "going on cuts the sentence");
            assert_eq!(said(&rig), [SENTENCE, REPLY], "and the reply is read at once, and once");
            assert_eq!(rig.snap(1400).phase, Phase::Speaking);
        } else {
            rig.voice_done(2500, Spoke::Finished);
            assert_eq!(rig.snap(2500).phase, Phase::Paused(Pause::Person), "a sentence is no going on");
            assert_eq!(said(&rig), [SENTENCE], "the reply waits for the return");
            nothing_goes(rig.turns.resume(rig.at(2600)), "going on");
            assert_eq!(said(&rig), [SENTENCE, REPLY]);
        }
        rig.voice.borrow_mut().ended.push((sentence, Spoke::Finished));
        nothing_goes(rig.turns.tick(rig.at(2700)), "the end of the sentence, late");
        assert_eq!(said(&rig).len(), 2, "gone on over {gone_on_over}: nothing is said again");
        assert_eq!(rig.mic.borrow().opened.len(), 1, "the microphone was opened for the message and for nothing else");
    }
}

#[test]
fn a_message_that_is_put_together_is_where_it_was_after_a_sentence_over_a_pause() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    nothing_goes(rig.turns.edit(rig.at(0)), "the person takes the message in hand");
    nothing_goes(rig.turns.edited("fix the par", 11, false, rig.at(10)), "typing");
    nothing_goes(rig.turns.pause(rig.at(100)), "pause");
    assert!(rig.turns.sample(SENTENCE, rig.at(200)));
    assert_eq!(rig.snap(200).message.as_deref(), Some("fix the par"), "the sentence is no part of it");
    nothing_goes(rig.turns.edited("fix the parser", 14, false, rig.at(300)), "typing while it stands still");
    assert_eq!(rig.snap(300).message.as_deref(), Some("fix the par"), "a message that stands still takes no edits");
    nothing_goes(rig.turns.resume(rig.at(400)), "going on");
    assert_eq!(rig.snap(400).phase, Phase::Editing, "it is the person's again");
    assert_eq!(rig.snap(400).message.as_deref(), Some("fix the par"));
    let sentence = rig.voice.borrow().last();
    rig.voice.borrow_mut().ended.push((sentence, Spoke::Finished));
    nothing_goes(rig.turns.tick(rig.at(500)), "the end of the sentence, late");
    assert_eq!(rig.snap(500).phase, Phase::Editing);
    let sent = rig.turns.send(rig.at(600)).expect("it goes when the person sends it");
    assert_eq!(sent.text, "fix the par", "and it is what was typed and nothing else");
    assert!(rig.mic.borrow().opened.is_empty());
}

#[test]
fn what_the_person_chose_is_what_the_next_reply_is_read_with_after_every_end_of_a_sentence() {
    let chosen = Prefs { voice: "stand-in.milena".into(), pace: Pace::Fast, anywhere: false };
    for end in ["said to its end", "stopped", "no voice", "words in the making", "replaced", "the call ends"] {
        set_preferences(chosen.clone());
        let mut rig = Rig::new(Agent::Claude, Config::default());
        match end {
            "said to its end" => {
                assert!(rig.turns.sample(SENTENCE, rig.at(0)));
                rig.voice_done(1000, Spoke::Finished);
            }
            "stopped" => {
                assert!(rig.turns.sample(SENTENCE, rig.at(0)));
                nothing_goes(rig.turns.interrupt(rig.at(100)), "the stop");
            }
            "no voice" => {
                rig.voice.borrow_mut().refuse = Some(NoVoice::Unavailable);
                assert!(rig.turns.sample(SENTENCE, rig.at(0)));
            }
            "words in the making" => {
                rig.turns.key_down(false, false, rig.at(0));
                rig.hear(100, Heard::Words("fix".into()));
                assert!(!rig.turns.sample(SENTENCE, rig.at(200)), "the person is talking");
            }
            "replaced" => {
                assert!(rig.turns.sample(SENTENCE, rig.at(0)));
                assert!(rig.turns.sample(OTHER_VOICE, rig.at(100)));
                rig.voice_done(1000, Spoke::Finished);
            }
            _ => {
                assert!(rig.turns.sample(SENTENCE, rig.at(0)));
                rig.turns.end(rig.at(100));
            }
        }
        assert_eq!(preferences(), chosen, "{end}: the next reply is read with what was chosen");
    }
    set_preferences(Prefs::default());
}

#[test]
fn ending_the_call_over_a_sentence_while_the_agent_is_at_work_lets_go_of_everything() {
    let mut rig = Rig::new(Agent::Claude, Config::default());
    let events = at_work(&mut rig);
    assert!(rig.turns.sample(SENTENCE, rig.at(1200)));
    let sentence = rig.voice.borrow().last();
    rig.turns.end(rig.at(1300));
    assert_eq!(rig.voice.borrow().stopped, vec![sentence]);
    assert!(!rig.turns.active());
    rig.voice.borrow_mut().ended.push((sentence, Spoke::Finished));
    nothing_goes(rig.turns.tick(rig.at(1400)), "the end of the sentence, late");
    for event in &events[2..] {
        nothing_goes(rig.turns.thread_event(7, event, rig.at(1500)), "the reply of a call that is over");
    }
    assert_eq!(said(&rig), [SENTENCE], "a call that is over reads nothing");
}

#[test]
fn a_muted_microphone_stays_shut_after_a_sentence_and_listens_when_it_is_let_be() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    nothing_goes(rig.turns.listen(rig.at(0)), "armed");
    nothing_goes(rig.turns.mute(true, rig.at(100)), "mute");
    assert!(rig.turns.sample(SENTENCE, rig.at(200)), "a mute does not stop the sentence that was asked for");
    let opened = rig.mic.borrow().opened.len();
    rig.voice_done(1500, Spoke::Finished);
    nothing_goes(rig.turns.tick(rig.at(5000)), "time");
    assert_eq!(rig.mic.borrow().opened.len(), opened, "a muted microphone is not opened after the sentence");
    assert!(rig.snap(5000).muted);
    nothing_goes(rig.turns.mute(false, rig.at(5100)), "unmute");
    nothing_goes(rig.turns.tick(rig.at(5200)), "time");
    assert_eq!(rig.mic.borrow().opened.len(), opened + 1, "and it is when the person lets it be");
}

#[test]
fn a_microphone_that_cannot_be_opened_after_a_sentence_is_told_and_nothing_goes() {
    let mut rig = Rig::new(Agent::Claude, hands_free_config());
    nothing_goes(rig.turns.listen(rig.at(0)), "armed");
    assert!(rig.turns.sample(SENTENCE, rig.at(200)));
    rig.mic.borrow_mut().fail_open = Some("the device went".into());
    rig.voice_done(1500, Spoke::Finished);
    nothing_goes(rig.turns.tick(rig.at(2300)), "time");
    let shown = rig.snap(2300);
    assert!(matches!(shown.notice, Some(Notice::Failed(_))), "the person is told: {:?}", shown.notice);
    assert_eq!(shown.phase, Phase::Idle);
    assert!(shown.saying.is_none() && shown.kept.is_none() && shown.words.is_empty(), "the sentence left nothing behind");
    // A device that is lost when no talk is open is nobody's to lose.
    rig.turns.mic_lost("the device went".into(), rig.at(2400));
    assert_eq!(rig.snap(2400).phase, Phase::Idle);
}

#[test]
fn sleep_and_a_window_that_is_left_cut_the_sentence_and_nothing_comes_back_by_itself() {
    for sleep in [true, false] {
        let mut rig = Rig::new(Agent::Claude, hands_free_config());
        nothing_goes(rig.turns.hands_free(false, rig.at(0)), "push to talk");
        reply_is_being_read(&mut rig);
        nothing_goes(rig.turns.hands_free(true, rig.at(1250)), "hands-free");
        nothing_goes(rig.turns.listen(rig.at(1260)), "armed");
        assert!(rig.turns.sample(SENTENCE, rig.at(1500)));
        let sentence = rig.voice.borrow().last();
        if sleep {
            nothing_goes(rig.turns.sleep(rig.at(1600)), "sleep");
            nothing_goes(rig.turns.wake(rig.at(5000)), "wake");
        } else {
            nothing_goes(rig.turns.focus(false, rig.at(1600)), "the window is left");
            nothing_goes(rig.turns.focus(true, rig.at(5000)), "the window is back");
        }
        assert!(rig.voice.borrow().stopped.contains(&sentence), "sleep {sleep}: the sentence is cut");
        nothing_goes(rig.turns.tick(rig.at(9000)), "time");
        assert!(matches!(rig.snap(9000).phase, Phase::Paused(_)), "sleep {sleep}: the call stands still");
        assert_eq!(said(&rig), [REPLY, SENTENCE], "sleep {sleep}: nothing is said by itself");
        nothing_goes(rig.turns.resume(rig.at(9100)), "going on");
        assert_eq!(said(&rig), [REPLY, SENTENCE, REPLY], "sleep {sleep}: the reply that was put aside is read on the return, once");
        assert_eq!(rig.snap(9100).phase, Phase::Speaking);
    }
}
