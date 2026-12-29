//! The walk of `second_turn`, by the hands-free way, and the same call told once from its start to its end with a microphone that is lost in it. Nobody holds a key: the conversation listens by
//! itself, takes a phrase when its pause is over, and listens again when the reply is read. Between the steps of the person, the agent and the Thread (`Walk`) the microphone is taken, goes or is
//! refused, the system's leave is withdrawn and given back, a recognizer fails or says its last words late or never, and the person starts it listening, stops, pauses, mutes, sends again the words
//! that were kept, or lets go of them. Beside what the key's walk holds at every step, these hold: one microphone, open only for a talk; no words of a person handed over twice, whatever came
//! between (a refusal, a loss, a restart of the agent); words that were kept go only when the person says so, and by that once; the end of a call gives back what it kept; and a conversation that
//! has nothing more to wait for does not stand in the middle of a talk or a hand-over. A failure names its seed. A stand-in microphone and recognizer say what is written here, which is the order of
//! what a real one does and nothing of its sound.

use super::super::next_phrase::gone;
use super::*;
use crate::speech::{Access, Trouble};

const ASKED: &str = "Open the settings.";
const ASKED_AGAIN: &str = "Run the tests.";
const REPLY: &str = "The settings are open. Nothing else changed.";
const REPLY_AGAIN: &str = "Every test passes now.";

// The call told once, with the failure that the walk makes at random.

/// A phrase said to a call that listens, from the moment `from` at which its microphone was opened: the words as they come, the pause that ends it, and the last words of the recognizer, which
/// are what goes.
fn phrase(rig: &mut Rig, from: u64, words: &str, last: &str) -> Submission {
    assert!(rig.hear(from + 500, Heard::Words(words.into())).is_none());
    assert!(rig.turns.tick(rig.at(from + 1700)).is_none(), "the pause that ends it has begun, and nothing has gone");
    assert!(rig.turns.tick(rig.at(from + 3700)).is_none(), "its grace has run out, and nothing goes before the last words come");
    rig.hear(from + 3800, Heard::Said(last.into())).expect("the phrase goes after its pause")
}

fn read(rig: &Rig) -> Vec<String> {
    rig.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
}

#[test]
fn a_hands_free_call_that_loses_its_microphone_after_a_phrase_keeps_the_phrase_and_sends_it_once_when_asked() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, hands_free_config());
        let mut handed: Vec<String> = Vec::new();
        // Start: one press, nothing held, and the microphone is open.
        assert!(rig.turns.listen(rig.at(0)).is_none());
        assert_eq!(rig.snap(0).phase, Phase::Listening, "{agent:?}");

        // The first phrase goes once, and its reply is read with the microphone shut.
        let first = phrase(&mut rig, 0, "open the settings", ASKED);
        handed.push(first.text.clone());
        rig.deliver(3900, &first, &turn_of(agent, ASKED, REPLY));
        assert_eq!(read(&rig), [REPLY], "{agent:?}");
        assert!(!rig.snap(4000).listening, "{agent:?}: the microphone is not open over the voice");

        // The person stops the voice; the room has a moment, and the call listens again without a press.
        assert!(rig.turns.interrupt(rig.at(5000)).is_none());
        assert_eq!(rig.snap(5000).phase, Phase::Idle, "{agent:?}");
        assert!(rig.turns.tick(rig.at(5400)).is_none());
        assert_eq!((rig.snap(5400).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 2), "{agent:?}");

        // The second phrase is said in full by the recognizer, which ends by itself, and the talk goes on over a recognizer of its own: and then the microphone is gone from under it.
        // The loss at 7100 ms must fall inside the grace that ends at 7150 ms.
        assert!(rig.hear(6800, Heard::Words("run the tests".into())).is_none());
        assert!(rig.hear(6900, Heard::Said(ASKED_AGAIN.into())).is_none());
        assert_eq!(rig.mic.borrow().opened.len(), 3, "{agent:?}: the talk goes on, and nothing has gone");
        assert_eq!(rig.snap(6900).phase, Phase::Pending);
        let third = rig.mic.borrow().last();
        rig.mic.borrow_mut().events.push(MicEvent::Lost(third, gone()));
        assert!(rig.turns.tick(rig.at(7100)).is_none(), "{agent:?}: a phrase that was said in full is not sent over a microphone that went");
        let shown = rig.snap(7100);
        assert_eq!(shown.phase, Phase::Paused(Pause::Device), "{agent:?}");
        assert_eq!(shown.kept.as_ref().map(|kept| kept.text.as_str()), Some(ASKED_AGAIN), "{agent:?}: the words are kept, and said to be");
        assert_eq!(rig.turns.unsent().as_deref(), Some(ASKED_AGAIN), "{agent:?}: the end of the call would give them back, and not take them away");

        // Nothing is begun by itself over them, however long they wait.
        for ms in (10_000..=70_000).step_by(5000) {
            assert!(rig.turns.tick(rig.at(ms)).is_none(), "{agent:?} at {ms}");
        }
        assert_eq!(rig.mic.borrow().opened.len(), 3, "{agent:?}: no microphone was opened over what was kept");

        // The person goes on, and sends them: once.
        assert!(rig.turns.resume(rig.at(71_000)).is_none());
        assert_eq!(rig.mic.borrow().opened.len(), 3, "{agent:?}: going on does not listen over words that are kept");
        assert!(rig.snap(71_000).kept_ways.resend, "{agent:?}: and the person may send them again");
        let again = rig.turns.resend(rig.at(72_000)).expect("the words that were kept go when the person says so");
        assert_eq!(again.text, ASKED_AGAIN, "{agent:?}");
        handed.push(again.text.clone());
        assert!(rig.turns.resend(rig.at(72_100)).is_none(), "{agent:?}: a second press sends nothing");
        rig.deliver(72_200, &again, &turn_of(agent, ASKED_AGAIN, REPLY_AGAIN));
        assert_eq!(read(&rig), [REPLY, REPLY_AGAIN], "{agent:?}: the second reply is read, and the first is not read again");
        assert_eq!(rig.snap(72_300).kept, None, "{agent:?}");

        // The reading ends, the call listens again, and its end gives back nothing, shuts the microphone, and leaves nothing that opens it.
        rig.voice_done(75_000, Spoke::Finished);
        assert!(rig.turns.tick(rig.at(75_800)).is_none());
        assert_eq!((rig.snap(75_800).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 4), "{agent:?}");
        assert_eq!(rig.turns.unsent(), None, "{agent:?}");
        let open = rig.mic.borrow().last();
        rig.turns.end(rig.at(76_000));
        assert!(rig.mic.borrow().cancelled.contains(&open) && !rig.turns.active(), "{agent:?}");
        assert!(rig.turns.tick(rig.at(90_000)).is_none());
        assert_eq!((rig.mic.borrow().opened.len(), read(&rig).len()), (4, 2), "{agent:?}: nothing opens or speaks after the end");
        assert_eq!(handed, [ASKED, ASKED_AGAIN], "{agent:?}: two messages, each once");
        assert_eq!(rig.turns.ignored(), 0, "{agent:?}");
    }
}

/// A hands-free call whose first phrase went and whose reply was read; the call listens again, and the person has said the first words of a second phrase, no more, when the microphone goes
/// from under it. Returns the recognizer that was lost, and what was handed over so far.
fn lost_in_the_first_words_of_a_second_phrase(rig: &mut Rig, agent: Agent) -> (CaptureId, Vec<String>) {
    assert!(rig.turns.listen(rig.at(0)).is_none());
    let first = phrase(rig, 0, "open the settings", ASKED);
    rig.deliver(3900, &first, &turn_of(agent, ASKED, REPLY));
    assert_eq!(read(rig), [REPLY], "{agent:?}");
    rig.voice_done(5000, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(5800)).is_none());
    assert_eq!((rig.snap(5800).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 2), "{agent:?}");
    assert!(rig.hear(6300, Heard::Words("run the tests".into())).is_none());
    let lost = rig.mic.borrow().last();
    rig.mic.borrow_mut().events.push(MicEvent::Lost(lost, gone()));
    assert!(rig.turns.tick(rig.at(6500)).is_none(), "{agent:?}: half of a phrase is not sent over a microphone that went");
    let shown = rig.snap(6500);
    assert_eq!(shown.phase, Phase::Paused(Pause::Device), "{agent:?}");
    assert_eq!(shown.kept, Some(Kept { text: "run the tests".into(), why: KeptWhy::Partial }), "{agent:?}: the first words are kept, and said to be only partly heard");
    assert!(shown.can_edit() && !shown.kept_ways.resend, "{agent:?}: they are for the person to write over, and are not offered to be sent as they are");
    assert_eq!(rig.turns.unsent().as_deref(), Some("run the tests"), "{agent:?}: the end of the call would give them back, and not take them away");
    // What the recognizer that was lost says late is nobody's, and the quiet that follows begins nothing and sends nothing, however long it lasts.
    let before = rig.turns.ignored();
    rig.mic.borrow_mut().events.push(MicEvent::Heard(lost, Heard::Said("Run the tests and the docs.".into())));
    rig.mic.borrow_mut().events.push(MicEvent::Lost(lost, gone()));
    assert!(rig.turns.tick(rig.at(6600)).is_none());
    assert_eq!(rig.turns.ignored(), before + 2, "{agent:?}: both were let go of and counted");
    for ms in (10_000..=70_000).step_by(5000) {
        assert!(rig.turns.tick(rig.at(ms)).is_none(), "{agent:?} at {ms}");
    }
    assert_eq!((rig.mic.borrow().opened.len(), rig.snap(70_000).kept.map(|kept| kept.text)), (2, Some("run the tests".into())), "{agent:?}");
    assert!(rig.turns.resend(rig.at(71_000)).is_none(), "{agent:?}: a press on send again does not hand them over");
    (lost, vec![ASKED.to_string()])
}

#[test]
fn a_hands_free_call_that_loses_its_microphone_in_the_first_words_of_a_phrase_keeps_them_to_write_over_and_sends_what_is_written_once() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, hands_free_config());
        let (_, mut handed) = lost_in_the_first_words_of_a_second_phrase(&mut rig, agent);
        // The person takes them in hand: no microphone is opened for it, and the call does not stand in the middle of anything.
        assert!(rig.turns.edit(rig.at(72_000)).is_none());
        let shown = rig.snap(72_000);
        assert_eq!((shown.phase, shown.message.as_deref(), shown.kept), (Phase::Editing, Some("run the tests"), None), "{agent:?}");
        assert_eq!(rig.mic.borrow().opened.len(), 2, "{agent:?}: writing over opens no microphone");
        // A resume, the beat of the clock and a press on send again send nothing, and change nothing of the message.
        assert!(rig.turns.resume(rig.at(73_000)).is_none());
        assert!(rig.turns.tick(rig.at(74_000)).is_none());
        assert!(rig.turns.resend(rig.at(74_500)).is_none());
        assert_eq!(rig.snap(74_600).message.as_deref(), Some("run the tests"), "{agent:?}");
        // They write on, and send it: once, and it is what they wrote.
        assert!(rig.turns.edited("run the tests and the docs", "run the tests and the docs".len(), false, rig.at(75_000)).is_none());
        let again = rig.turns.send(rig.at(76_000)).expect("the message that was written goes when the person sends it");
        assert_eq!(again.text, "run the tests and the docs", "{agent:?}");
        handed.push(again.text.clone());
        assert!(rig.turns.send(rig.at(76_100)).is_none() && rig.turns.resend(rig.at(76_200)).is_none(), "{agent:?}: a second press sends nothing");
        rig.deliver(76_300, &again, &turn_of(agent, &again.text, REPLY_AGAIN));
        assert_eq!(read(&rig), [REPLY, REPLY_AGAIN], "{agent:?}: the second reply is read, and the first is not read again");
        // The reading ends. A call that stood still does not listen behind the person's back, and the next phrase goes once when they start it.
        rig.voice_done(80_000, Spoke::Finished);
        assert!(rig.turns.tick(rig.at(81_000)).is_none());
        assert_eq!((rig.snap(81_000).phase, rig.mic.borrow().opened.len()), (Phase::Idle, 2), "{agent:?}");
        assert!(rig.turns.listen(rig.at(82_000)).is_none());
        assert_eq!(rig.mic.borrow().opened.len(), 3, "{agent:?}");
        let third = phrase(&mut rig, 82_000, "check the docs", "Check the docs.");
        handed.push(third.text.clone());
        rig.deliver(86_000, &third, &turn_of(agent, "Check the docs.", "The docs are fine."));
        assert_eq!(handed, [ASKED, "run the tests and the docs", "Check the docs."], "{agent:?}: three messages, each once");
        assert_eq!(rig.turns.unsent(), None, "{agent:?}");
    }
}

#[test]
fn a_hands_free_call_that_loses_its_microphone_in_the_first_words_and_is_resumed_listens_again_and_hands_over_only_what_is_said_next() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, hands_free_config());
        let (lost, mut handed) = lost_in_the_first_words_of_a_second_phrase(&mut rig, agent);
        // The person goes on without writing anything: nothing is sent by it, the first words stay in sight, and the next capture is for the input that is there now.
        assert!(rig.turns.resume(rig.at(72_000)).is_none());
        assert!(rig.turns.tick(rig.at(72_100)).is_none());
        let fresh = rig.mic.borrow().last();
        assert_ne!(fresh, lost, "{agent:?}");
        assert_eq!((rig.snap(72_100).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 3), "{agent:?}");
        assert_eq!(rig.snap(72_100).kept.map(|kept| kept.text), Some("run the tests".into()), "{agent:?}");
        // What is said next is a phrase of its own: it goes once, and it takes the place of the first words, which are not sent with it or after it.
        let next = phrase(&mut rig, 72_100, "check the docs", "Check the docs.");
        handed.push(next.text.clone());
        rig.deliver(76_000, &next, &turn_of(agent, "Check the docs.", REPLY_AGAIN));
        assert_eq!(rig.snap(76_100).kept, None, "{agent:?}");
        assert_eq!(rig.turns.unsent(), None, "{agent:?}");
        assert!(rig.turns.resend(rig.at(76_200)).is_none(), "{agent:?}");
        assert_eq!(handed, [ASKED, "Check the docs."], "{agent:?}: the first words never went");
        assert_eq!(read(&rig), [REPLY, REPLY_AGAIN], "{agent:?}");
    }
}

/// A hands-free call whose first phrase was taken by the Thread, which has not begun its answer: the reply is awaited. Returns what the agent will tell of it.
fn reply_awaited(agent: Agent) -> (Rig, Vec<Event>) {
    let mut rig = Rig::new(agent, hands_free_config());
    assert!(rig.turns.listen(rig.at(0)).is_none());
    let first = phrase(&mut rig, 0, "open the settings", ASKED);
    rig.turns.submitted(first.turn, Submitted::Accepted, rig.at(3900));
    assert_eq!((rig.snap(3950).phase, rig.snap(3950).armed), (Phase::Waiting, true), "{agent:?}");
    (rig, turn_of(agent, ASKED, REPLY))
}

/// The reading of the reply ends, and the room has its moment: what the call does then.
fn after_the_reading(rig: &mut Rig, at: u64) -> (Phase, usize) {
    rig.voice_done(at, Spoke::Finished);
    assert!(rig.turns.tick(rig.at(at + 800)).is_none());
    (rig.snap(at + 800).phase, rig.mic.borrow().opened.len())
}

#[test]
fn a_hands_free_call_that_was_left_and_gone_back_to_while_a_reply_was_awaited_listens_again_after_the_reply() {
    for agent in AGENTS {
        let (mut rig, reply) = reply_awaited(agent);
        // The window is left while the agent works, and the call stands still. It is gone back to and resumed with the reply still awaited.
        assert!(rig.turns.focus(false, rig.at(4100)).is_none());
        assert_eq!(rig.snap(4100).phase, Phase::Paused(Pause::Inactive), "{agent:?}");
        assert!(rig.turns.focus(true, rig.at(5000)).is_none());
        assert!(rig.turns.resume(rig.at(5100)).is_none());
        assert_eq!(rig.snap(5100).phase, Phase::Waiting, "{agent:?}");
        for event in &reply {
            rig.turns.thread_event(7, event, rig.at(6000));
        }
        assert_eq!(read(&rig), [REPLY], "{agent:?}");
        assert_eq!(after_the_reading(&mut rig, 9000), (Phase::Listening, 2), "{agent:?}: the call listens again by itself, as it did before the window was left");
    }
}

#[test]
fn a_hands_free_call_that_was_paused_while_its_reply_came_listens_again_after_the_reply_is_read_when_it_is_resumed() {
    for agent in AGENTS {
        let (mut rig, reply) = reply_awaited(agent);
        assert!(rig.turns.pause(rig.at(4100)).is_none());
        for event in &reply {
            rig.turns.thread_event(7, event, rig.at(6000));
        }
        assert!(read(&rig).is_empty(), "{agent:?}: nothing is said to a person who paused the call");
        assert!(rig.turns.resume(rig.at(7000)).is_none());
        assert_eq!(read(&rig), [REPLY], "{agent:?}: the reply that was held is read when the call goes on");
        assert_eq!(after_the_reading(&mut rig, 9000), (Phase::Listening, 2), "{agent:?}");
    }
}

#[test]
fn a_call_that_is_not_hands_free_does_not_listen_by_itself_after_it_was_paused_and_resumed_over_a_reply() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, Config::default());
        let first = talk(&mut rig, 0, ASKED);
        rig.turns.submitted(first.turn, Submitted::Accepted, rig.at(1100));
        assert!(rig.turns.pause(rig.at(1200)).is_none());
        assert!(rig.turns.resume(rig.at(1300)).is_none());
        for event in &turn_of(agent, ASKED, REPLY) {
            rig.turns.thread_event(7, event, rig.at(2000));
        }
        assert_eq!(after_the_reading(&mut rig, 4000), (Phase::Idle, 1), "{agent:?}: only the key opens the microphone");
        assert!(!rig.snap(4800).armed, "{agent:?}");
    }
}

#[test]
fn a_hands_free_call_that_is_asked_to_listen_while_it_is_muted_listens_when_it_is_not() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, hands_free_config());
        assert!(rig.turns.mute(true, rig.at(0)).is_none());
        assert!(rig.turns.listen(rig.at(100)).is_none());
        assert_eq!(rig.mic.borrow().opened.len(), 0, "{agent:?}: nothing is heard by a call that is muted");
        // However long it is muted, it opens nothing, and it asks for nothing more of the person.
        for ms in (1000..=20_000).step_by(1000) {
            assert!(rig.turns.tick(rig.at(ms)).is_none(), "{agent:?} at {ms}");
        }
        assert_eq!((rig.snap(20_000).armed, rig.mic.borrow().opened.len()), (true, 0), "{agent:?}");
        assert!(rig.turns.mute(false, rig.at(21_000)).is_none());
        assert!(rig.turns.tick(rig.at(21_100)).is_none());
        assert_eq!((rig.snap(21_100).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 1), "{agent:?}: and it listens by itself when it is not muted");
    }
}

#[test]
fn a_hands_free_call_that_is_asked_to_listen_while_another_part_of_the_app_has_the_microphone_listens_when_it_is_given_back() {
    for agent in AGENTS {
        let mut rig = Rig::new(agent, hands_free_config());
        assert!(rig.turns.mic_taken(true, rig.at(0)).is_none());
        assert!(rig.turns.listen(rig.at(100)).is_none());
        assert_eq!(rig.mic.borrow().opened.len(), 0, "{agent:?}: a microphone that is not the call's is not opened");
        for ms in (1000..=20_000).step_by(1000) {
            assert!(rig.turns.tick(rig.at(ms)).is_none(), "{agent:?} at {ms}");
        }
        assert_eq!(rig.mic.borrow().opened.len(), 0, "{agent:?}");
        assert!(rig.turns.mic_taken(false, rig.at(21_000)).is_none());
        assert!(rig.turns.tick(rig.at(21_100)).is_none());
        assert_eq!((rig.snap(21_100).phase, rig.mic.borrow().opened.len()), (Phase::Listening, 1), "{agent:?}: and it listens by itself when it is given back");
    }
}

// The walk.

/// The last words that a recognizer says of `words`: a sentence.
fn last_of(words: &str) -> String {
    let mut chars = words.chars();
    let head = chars.next().map(|first| first.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{head}{}.", chars.as_str())
}

/// The numbers of the phrases that a message is made of: each phrase that the person says has one of its own, and goes to the agent once.
fn numbers_of(text: &str) -> Vec<u32> {
    text.to_lowercase().split("number ").skip(1).filter_map(|rest| rest.get(..3)?.parse().ok()).collect()
}

/// What a walk came to, added up over the seeds: a walk that never gets a phrase handed over, kept, sent again or read proves nothing, and the test says so.
#[derive(Default, Debug)]
struct Seen {
    /// Messages handed to the Thread, and how many of them were read back.
    handed: u32,
    read: u32,
    /// Times that words were kept, sent again by the person, and let go of by them.
    kept: u32,
    resent: u32,
    let_go: u32,
    /// Times that words that were only partly heard were kept, and written over by hand and sent by the person.
    partial: u32,
    written: u32,
    /// Talks that were opened, and microphones that were lost under one.
    talks: u32,
    lost: u32,
    /// Times that the conversation stood still, and how many calls were begun again.
    paused: u32,
    renewed: u32,
}

impl Seen {
    fn add(&mut self, more: Seen) {
        self.handed += more.handed;
        self.read += more.read;
        self.kept += more.kept;
        self.resent += more.resent;
        self.let_go += more.let_go;
        self.partial += more.partial;
        self.written += more.written;
        self.talks += more.talks;
        self.lost += more.lost;
        self.paused += more.paused;
        self.renewed += more.renewed;
    }
}

/// A hands-free conversation walked at random, and what the person has said into the talks that it opened.
struct Free {
    walk: Walk,
    /// What was said into each talk, as its recognizer has it so far.
    said: Vec<(CaptureId, String)>,
    /// The talks whose last words were given, or were never going to be.
    ended: Vec<CaptureId>,
    /// How many things the person said, so that each has a number of its own.
    phrases: u32,
    taken: bool,
    muted: bool,
    asleep: bool,
    /// Whether the window is the one in front.
    focused: bool,
    seen: Seen,
    /// Whether words were kept at the last look, and whether they were only partly heard.
    kept_before: bool,
    partial_before: bool,
    /// Whether the steps are those of the walk, and not of the quiet at its end.
    counting: bool,
}

impl Free {
    fn new(seed: u64) -> Free {
        let mut free = Free {
            walk: Walk::with(seed, hands_free_config()),
            said: Vec::new(),
            ended: Vec::new(),
            phrases: 0,
            taken: false,
            muted: false,
            asleep: false,
            focused: true,
            seen: Seen::default(),
            kept_before: false,
            partial_before: false,
            counting: true,
        };
        // The call is begun by one press of Start: it listens at once (`Shell::call_start`).
        free.start_listening();
        free
    }

    fn start_listening(&mut self) {
        let now = self.walk.now();
        let got = self.walk.rig.turns.listen(now);
        self.walk.handed(got);
    }

    fn shown(&self) -> Snapshot {
        self.walk.rig.turns.snapshot(self.walk.rig.at(self.walk.ms)).expect("a conversation is going")
    }

    /// The talks that the microphone is open for: one is a talk, and none is a conversation that is not listening. A talk whose last words were asked for has its microphone shut already.
    fn open_talks(&self) -> Vec<CaptureId> {
        let mic = self.walk.rig.mic.borrow();
        mic.opened.iter().filter(|id| !mic.cancelled.contains(id) && !mic.stopped.contains(id)).copied().collect()
    }

    fn person_speaks(&mut self) {
        let Some(&id) = self.open_talks().last() else {
            self.walk.note("the person speaks and nobody listens".into());
            return;
        };
        if self.ended.contains(&id) {
            return;
        }
        self.phrases += 1;
        let words = match self.said.iter().find(|(talk, _)| *talk == id) {
            None => format!("say number {:03}", self.phrases),
            // A recognizer that has words already goes on with what the person adds.
            Some((_, so_far)) => format!("{so_far} and number {:03}", self.phrases),
        };
        for _ in 0..self.walk.dice.below(3) {
            self.walk.recognizer(Some(id), Heard::Level(0.5));
        }
        self.walk.note(format!("the person says {words:?} into talk {}", id.number()));
        match self.said.iter_mut().find(|(talk, _)| *talk == id) {
            Some(entry) => entry.1 = words.clone(),
            None => self.said.push((id, words.clone())),
        }
        self.walk.recognizer(Some(id), Heard::Words(words));
    }

    /// The recognizer of talk `id` says its last words once, as it does by itself at a pause or when it was asked for them.
    fn gives_its_last_words(&mut self, id: CaptureId) {
        let Some((_, words)) = self.said.iter().find(|(talk, _)| *talk == id) else { return };
        if self.ended.contains(&id) {
            return;
        }
        let last = last_of(words);
        self.ended.push(id);
        self.walk.note(format!("the recognizer of talk {} says its last words {last:?}", id.number()));
        self.walk.finals.push(last.clone());
        self.walk.recognizer(Some(id), Heard::Said(last));
    }

    fn the_recognizer_ends_by_itself(&mut self) {
        if let Some(&id) = self.open_talks().last() {
            self.gives_its_last_words(id);
        }
    }

    /// Time goes by with nothing else happening, and the conversation is looked at once at the end of it.
    fn time_passes(&mut self, ms: u64) {
        self.walk.ms += ms;
        let now = self.walk.rig.at(self.walk.ms);
        let got = self.walk.rig.turns.tick(now);
        self.walk.handed(got);
        self.recognizers_answer();
    }

    /// The person says a phrase into the talk that is open, and is quiet: the phrase waits out its pause and its grace, and goes. Now and then something happens in the middle of it.
    fn person_says_a_phrase(&mut self) {
        self.person_speaks();
        self.and_then_something_else();
        let pause = 1250 + self.walk.dice.below(600);
        self.time_passes(pause);
        self.and_then_something_else();
        if self.walk.dice.below(2) == 0 {
            self.the_recognizer_ends_by_itself();
        }
        self.and_then_something_else();
        let grace = 2050 + self.walk.dice.below(800);
        self.time_passes(grace);
        self.time_passes(300);
    }

    fn and_then_something_else(&mut self) {
        match self.walk.dice.below(14) {
            0 => self.walk.tell(1),
            1 => self.walk.the_voice_says(),
            2 => self.walk.observe(),
            3 => self.walk.late_words_of_an_old_talk(),
            4 => self.the_microphone_is_troubled(),
            _ => {}
        }
    }

    /// A recognizer that was asked for its last words gives them, nearly always. Now and then it never does, and the conversation does not wait for it for ever.
    fn recognizers_answer(&mut self) {
        let asked: Vec<CaptureId> = {
            let mic = self.walk.rig.mic.borrow();
            mic.stopped.iter().filter(|id| !mic.cancelled.contains(id)).copied().collect()
        };
        for id in asked {
            if self.ended.contains(&id) || !self.said.iter().any(|(talk, _)| *talk == id) {
                continue;
            }
            if self.walk.dice.below(10) == 0 {
                self.walk.note(format!("the recognizer of talk {} never says its last words", id.number()));
                self.ended.push(id);
            } else {
                self.gives_its_last_words(id);
            }
        }
    }

    fn the_microphone_is_troubled(&mut self) {
        let talk = self.open_talks().last().copied();
        match self.walk.dice.below(9) {
            0 | 1 => {
                // The input goes from under a talk, or a talk that is old is said to have lost it, late.
                let Some(id) = talk.or_else(|| self.walk.rig.mic.borrow().opened.last().copied()) else { return };
                self.seen.lost += u32::from(talk.is_some());
                self.walk.note(format!("the microphone of talk {} goes", id.number()));
                self.walk.rig.mic.borrow_mut().events.push(MicEvent::Lost(id, gone()));
                self.looks();
            }
            2 => {
                self.taken = !self.taken;
                self.walk.note(format!("another part of the app {} the microphone", if self.taken { "takes" } else { "gives back" }));
                let now = self.walk.now();
                let got = self.walk.rig.turns.mic_taken(self.taken, now);
                self.walk.handed(got);
            }
            3 => {
                self.walk.note("the system withdraws its leave".into());
                self.walk.rig.mic.borrow_mut().events.push(MicEvent::Access(Err("Microphone access is off in System Settings".into())));
                self.looks();
            }
            4 => {
                self.walk.note("the system gives its leave".into());
                self.walk.rig.mic.borrow_mut().events.push(MicEvent::Access(Ok(())));
                self.looks();
            }
            5 | 6 => {
                let why = match self.walk.dice.below(4) {
                    0 => Trouble::NoSpeech.words().unwrap_or_default(),
                    1 => Trouble::Interrupted.words().unwrap_or_default(),
                    2 => Trouble::DictationOff.words().unwrap_or_default(),
                    _ => "The recognizer broke".to_string(),
                };
                self.walk.note(format!("the recognizer of the talk fails: {why:?}"));
                self.walk.recognizer(talk, Heard::Failed(why));
            }
            _ => {
                let mut mic = self.walk.rig.mic.borrow_mut();
                mic.fail_open = if mic.fail_open.is_some() { None } else { Some(gone()) };
                let now = mic.fail_open.is_some();
                drop(mic);
                self.walk.note(format!("the microphone {} be opened", if now { "cannot" } else { "can again" }));
            }
        }
    }

    /// The conversation is looked at, and the microphone's side says what it has.
    fn looks(&mut self) {
        let now = self.walk.now();
        let got = self.walk.rig.turns.tick(now);
        self.walk.handed(got);
    }

    /// A person who presses something has the Mac awake and the window in front.
    fn person_comes_to_the_window(&mut self) {
        if std::mem::take(&mut self.asleep) {
            let now = self.walk.now();
            let got = self.walk.rig.turns.wake(now);
            self.walk.handed(got);
        }
        if !std::mem::replace(&mut self.focused, true) {
            let now = self.walk.now();
            let got = self.walk.rig.turns.focus(true, now);
            self.walk.handed(got);
        }
    }

    /// What the window and the Mac do that is no one's press: the window is in front or is not, and the Mac sleeps or wakes.
    fn the_world_moves(&mut self) {
        let now = self.walk.now();
        let got = if self.walk.dice.below(2) == 0 {
            self.focused = self.walk.dice.below(2) == 0;
            self.walk.note(format!("the window {} its focus", if self.focused { "has" } else { "loses" }));
            self.walk.rig.turns.focus(self.focused, now)
        } else {
            self.asleep = !self.asleep;
            self.walk.note(format!("the Mac {}", if self.asleep { "sleeps" } else { "wakes" }));
            if self.asleep { self.walk.rig.turns.sleep(now) } else { self.walk.rig.turns.wake(now) }
        };
        self.walk.handed(got);
    }

    fn person_acts(&mut self) {
        self.person_comes_to_the_window();
        let now = self.walk.now();
        let got = match self.walk.dice.below(7) {
            0..=2 => {
                self.walk.note("the person starts it listening".into());
                self.walk.rig.turns.listen(now)
            }
            3 => {
                self.walk.note("the person cancels".into());
                self.walk.rig.turns.cancel(now)
            }
            4 => {
                self.walk.note("the person says stop".into());
                self.walk.rig.turns.interrupt(now)
            }
            5 => {
                self.walk.note("the call is paused".into());
                self.walk.rig.turns.pause(now)
            }
            _ => {
                self.muted = !self.muted;
                self.walk.note(format!("the person {} the microphone", if self.muted { "mutes" } else { "unmutes" }));
                self.walk.rig.turns.mute(self.muted, now)
            }
        };
        self.walk.handed(got);
    }

    /// A person who finds the call standing still does what its strip says: gives the window its focus back, wakes the Mac, gives the microphone back, goes on, and listens.
    fn person_returns(&mut self) {
        self.walk.note("the person comes back to the call".into());
        let mut got = Vec::new();
        let now = self.walk.now();
        if std::mem::take(&mut self.asleep) {
            got.push(self.walk.rig.turns.wake(now));
        }
        self.focused = true;
        got.push(self.walk.rig.turns.focus(true, now));
        if std::mem::take(&mut self.taken) {
            got.push(self.walk.rig.turns.mic_taken(false, now));
        }
        got.push(self.walk.rig.turns.resume(now));
        if self.walk.dice.below(2) == 0 {
            got.push(self.walk.rig.turns.listen(now));
        }
        for one in got {
            self.walk.handed(one);
        }
        // A conversation that is gone on with is a conversation that listens, as it was before it stood still: at once where nothing is waited for, and when the reply is read where one is.
        let shown = self.shown();
        if !matches!(shown.phase, Phase::Paused(_) | Phase::Editing | Phase::Ended(_)) && !shown.armed {
            self.walk.fail(&format!("a call that was gone on with does not listen: {:?}", shown.phase));
        }
    }

    /// What the person does with words that were kept: sends them again, which hands over those words and no others and does it once, or lets go of them.
    fn person_decides_on_kept(&mut self) {
        self.person_comes_to_the_window();
        let shown = self.shown();
        // Words that were only partly heard are written over by hand where the call stands, as the strip offers it, and no microphone is needed for it.
        let heard_in_part = shown.kept.as_ref().is_some_and(|kept| kept.why == KeptWhy::Partial);
        if heard_in_part && shown.can_edit() && matches!(shown.phase, Phase::Idle | Phase::Paused(_)) && self.walk.dice.below(2) == 0 {
            return self.person_writes_over_what_was_heard();
        }
        // A call that stands still is gone on with first, as the strip asks, and then they are sent again.
        if matches!(shown.phase, Phase::Paused(_)) && shown.kept.is_some() && self.walk.dice.below(5) != 0 {
            self.walk.note("the person goes on".into());
            let now = self.walk.now();
            let got = self.walk.rig.turns.resume(now);
            self.walk.handed(got);
        }
        let before = self.shown().kept;
        // Words that may have gone are settled by the person, and what the conversation waited for is left with them: the reply to a message that may not have been taken is not read for them.
        if before.as_ref().is_some_and(|kept| kept.why == KeptWhy::Uncertain) {
            self.walk.told.iter_mut().filter(|told| !told.spoken).for_each(|told| told.lost = true);
        }
        let now = self.walk.now();
        if self.walk.dice.below(4) == 0 {
            self.walk.note("the person lets go of the words that were kept".into());
            self.seen.let_go += u32::from(before.is_some());
            let got = self.walk.rig.turns.discard(now);
            self.walk.handed(got);
            if self.shown().kept.is_some() {
                self.walk.fail("words that the person let go of are still kept");
            }
            return;
        }
        self.walk.note("the person sends the words that were kept again".into());
        let got = self.walk.rig.turns.resend(now);
        match (&got, &before) {
            (Some(sent), Some(kept)) if sent.text == kept.text => {}
            (Some(sent), _) => self.walk.fail(&format!("a press on send again handed over {:?}, and the words that were kept are {:?}", sent.text, before)),
            (None, _) => {}
        }
        let handed = got.is_some();
        self.seen.resent += u32::from(handed);
        self.walk.handed(got);
        if handed && !self.walk.told.last().is_some_and(|told| told.refused) {
            let now = self.walk.now();
            if self.walk.rig.turns.resend(now).is_some() {
                self.walk.fail("a second press on send again handed the words over a second time");
            }
        }
    }

    /// The person takes words that were only partly heard into their own hands, writes on after them and sends what they wrote: it opens no microphone, hands nothing over before the press, and goes
    /// once. Where the Thread cannot take it now, the message is let go of, and nothing is sent later by itself.
    fn person_writes_over_what_was_heard(&mut self) {
        let Some(Kept { text, .. }) = self.shown().kept else { return };
        self.walk.note(format!("the person writes over {text:?} by hand"));
        let now = self.walk.now();
        let opened = self.walk.rig.mic.borrow().opened.len();
        let got = self.walk.rig.turns.edit(now);
        self.walk.handed(got);
        let shown = self.shown();
        if shown.phase != Phase::Editing || shown.message.as_deref() != Some(text.as_str()) || shown.kept.is_some() {
            self.walk.fail(&format!("words that were only partly heard were not taken in hand: {shown:?}"));
            return;
        }
        if self.walk.rig.mic.borrow().opened.len() != opened || !self.open_talks().is_empty() {
            self.walk.fail("a microphone was opened to write words over");
        }
        let typed = format!("{text} please");
        self.walk.rig.turns.edited(&typed, typed.len(), false, now);
        self.walk.finals.push(typed);
        let got = self.walk.rig.turns.send(now);
        let went = got.is_some();
        self.walk.handed(got);
        self.seen.written += u32::from(went);
        // A message that the Thread refused is in the field again, and the person's next press is a send of its own; one that was taken goes once.
        let refused = self.walk.told.last().is_some_and(|told| told.refused);
        if went && !refused && self.walk.rig.turns.send(now).is_some() {
            self.walk.fail("a second press on send handed the message over a second time");
        }
        if !went || refused {
            let got = self.walk.rig.turns.discard(now);
            self.walk.handed(got);
        }
        self.walk.finals.clear();
    }

    /// The call is ended, which gives back the words that it kept, and another is begun in the Thread, as a window does it.
    fn a_call_is_begun_again(&mut self) {
        self.walk.note("the call is ended and another is begun".into());
        self.seen.renewed += 1;
        let kept = self.shown().kept.filter(|kept| matches!(kept.why, KeptWhy::NotSent(_) | KeptWhy::Partial)).map(|kept| kept.text.trim().to_string());
        if self.walk.rig.turns.unsent() != kept {
            self.walk.fail(&format!("the end of the call would give back {:?}, and the words that were refused or only partly heard are {kept:?}", self.walk.rig.turns.unsent()));
        }
        let now = self.walk.now();
        self.walk.rig.turns.end(now);
        let tied = Binding { generation: self.walk.session, ..binding(self.walk.rig.agent) };
        let look = self.walk.look();
        self.walk.working_seen = look.facts.working;
        let now = self.walk.now();
        self.walk.rig.turns.start(tied, hands_free_config(), look, now).expect("a call is begun again");
        self.walk.begun_with = self.walk.session;
        self.walk.finals.clear();
        self.taken = false;
        self.muted = false;
        self.asleep = false;
        self.focused = true;
        self.start_listening();
    }

    /// What holds after every step, beside what the key's walk checks (`Walk::check`).
    fn holds(&mut self) {
        let shown = self.shown();
        let open = self.open_talks();
        if open.len() > 1 {
            self.walk.fail(&format!("{} microphones are open at once", open.len()));
        }
        let talking = matches!(shown.phase, Phase::Listening | Phase::Pending | Phase::Editing);
        if !open.is_empty() && !talking {
            self.walk.fail(&format!("a microphone is open and the conversation is {:?}", shown.phase));
        }
        // A microphone is open only where the call was asked to listen, and nothing that the person or the window did since says otherwise.
        if !open.is_empty() {
            if !shown.armed {
                self.walk.fail("a microphone is open and the call is not asked to listen");
            }
            let (taken, muted, asleep, focused) = (self.taken, self.muted, self.asleep, self.focused);
            if taken || muted || asleep || !focused {
                self.walk.fail(&format!("a microphone is open, taken {taken}, muted {muted}, asleep {asleep}, window in front {focused}"));
            }
        }
        if open.is_empty() && shown.listening && !matches!(shown.phase, Phase::Finalizing) {
            self.walk.fail(&format!("the conversation says that it listens and no microphone is open: {:?}", shown.phase));
        }
        self.seen.kept += u32::from(self.counting && shown.kept.is_some() && !self.kept_before);
        self.kept_before = shown.kept.is_some();
        let partial = shown.kept.as_ref().is_some_and(|kept| kept.why == KeptWhy::Partial);
        self.seen.partial += u32::from(self.counting && partial && !self.partial_before);
        self.partial_before = partial;
        self.seen.paused += u32::from(self.counting && matches!(shown.phase, Phase::Paused(_)));
        // Words that are kept may be handed over by the person's own press, which is made of what was said. Words that were only partly heard are none of it: they are never handed over as they
        // are, and a message that is made of them is the person's own (`person_writes_over_what_was_heard`).
        if let Some(kept) = shown.kept.as_ref().filter(|kept| kept.why != KeptWhy::Partial) {
            if !self.walk.finals.contains(&kept.text) {
                self.walk.finals.push(kept.text.clone());
            }
        }
        // No words of a person went to the agent twice.
        let mut seen: Vec<u32> = Vec::new();
        for told in self.walk.told.iter().filter(|told| !told.refused) {
            for number in numbers_of(&told.text) {
                if seen.contains(&number) {
                    self.walk.fail(&format!("the words of phrase {number} were handed over twice"));
                }
                seen.push(number);
            }
        }
        self.walk.check();
    }

    fn run(mut self, steps: usize) -> Seen {
        for _ in 0..steps {
            if matches!(self.shown().phase, Phase::Paused(_)) && self.walk.dice.below(100) < 40 {
                self.person_returns();
                self.recognizers_answer();
                self.holds();
                continue;
            }
            match self.walk.dice.below(100) {
                0..=34 => self.person_says_a_phrase(),
                35..=52 => {
                    let most = 1 + self.walk.dice.below(4) as usize;
                    self.walk.tell(most)
                }
                53..=56 => self.walk.the_agent_is_stopped(),
                57..=64 => self.walk.the_voice_says(),
                65..=69 => self.walk.time_goes(),
                70..=73 => self.the_microphone_is_troubled(),
                74..=76 => self.person_acts(),
                77..=78 => self.the_world_moves(),
                79..=84 => self.person_decides_on_kept(),
                85 => {
                    // What the agent told and nobody heard is in the Thread, and the new run does not tell it again.
                    self.walk.told.iter_mut().filter(|told| !told.spoken).for_each(|told| told.lost = true);
                    self.walk.the_agent_is_started_again()
                }
                86 => self.a_call_is_begun_again(),
                87 => self.walk.the_agent_works_on_its_own(),
                _ => self.walk.observe(),
            }
            self.recognizers_answer();
            self.holds();
        }
        self.settles();
        self.seen.handed = self.walk.told.len() as u32;
        self.seen.read = self.walk.told.iter().filter(|told| told.spoken).count() as u32;
        self.seen.talks = self.walk.rig.mic.borrow().opened.len() as u32;
        self.seen
    }

    /// The world turns kind and the person goes on, and the conversation is left alone for a long time: it does not stand in the middle of a talk, a hand-over or a reading.
    fn settles(&mut self) {
        self.counting = false;
        self.walk.note("the world turns kind".into());
        self.walk.tell(usize::MAX);
        self.walk.own_work = false;
        self.walk.observe();
        {
            let mut mic = self.walk.rig.mic.borrow_mut();
            mic.fail_open = None;
            mic.access = Access::Ready;
        }
        (self.taken, self.focused, self.muted, self.asleep) = (false, true, false, false);
        let now = self.walk.now();
        let got = self.walk.rig.turns.mic_taken(false, now);
        self.walk.handed(got);
        let now = self.walk.now();
        let got = self.walk.rig.turns.focus(true, now);
        self.walk.handed(got);
        let now = self.walk.now();
        let got = self.walk.rig.turns.mute(false, now);
        self.walk.handed(got);
        let now = self.walk.now();
        let got = self.walk.rig.turns.wake(now);
        self.walk.handed(got);
        let now = self.walk.now();
        let got = self.walk.rig.turns.resume(now);
        self.walk.handed(got);
        for _ in 0..240 {
            self.walk.ms += 1000;
            // The window looks at the Thread at every beat, and then at the conversation (`Shell::call_tick_at`).
            self.walk.observe();
            let now = self.walk.rig.at(self.walk.ms);
            let got = self.walk.rig.turns.tick(now);
            self.walk.handed(got);
            self.recognizers_answer();
            self.walk.tell(usize::MAX);
            let ended: Vec<SpeechId> = self.walk.rig.voice.borrow().said.iter().map(|(id, _, _)| *id).collect();
            if let Some(&last) = ended.last() {
                self.walk.rig.voice.borrow_mut().ended.push((last, Spoke::Finished));
            }
            self.holds();
        }
        let shown = self.shown();
        if matches!(shown.phase, Phase::Finalizing | Phase::Pending | Phase::Sending | Phase::Speaking | Phase::Waiting) {
            self.walk.fail(&format!("the conversation was left alone for four minutes and still stands in {:?}", shown.phase));
        }
        // A call that was asked to listen and has nothing in its way is not left waiting to listen: it listens, or it gave up and said so.
        if shown.phase == Phase::Idle && shown.armed && shown.kept.as_ref().is_none_or(|kept| kept.why == KeptWhy::Partial) {
            let (taken, muted, asleep, focused) = (self.taken, self.muted, self.asleep, self.focused);
            self.walk.fail(&format!("the conversation is asked to listen, has nothing in its way, and does not: {shown:?}, taken {taken}, muted {muted}, asleep {asleep}, window in front {focused}"));
        }
        // What the agent told to its end in a call that went on is read by the end of it, or was let go of for a reason that the walk knows (`lost`).
        if !matches!(shown.phase, Phase::Paused(_)) {
            let current = self.walk.rig.turns.call();
            if let Some(told) = self.walk.told.iter().find(|told| Some(told.call) == current && told.finished && !told.lost && !told.refused && !told.spoken) {
                self.walk.fail(&format!("a reply that the agent told to its end was never read: {:?}, the conversation is {shown:?}, and read so far {:?}", told.reply, read(&self.walk.rig)));
            }
        }
    }
}

#[test]
fn a_hands_free_conversation_walked_at_random_with_every_loss_of_its_microphone_hands_nothing_over_twice_and_keeps_what_was_said() {
    let mut total = Seen::default();
    for seed in 1..=300 {
        total.add(Free::new(seed).run(100));
    }
    println!("{total:?}");
    // A walk that did none of these would pass and prove nothing.
    assert!(total.handed >= 100 && total.read >= 50, "too few messages were handed over and read: {total:?}");
    assert!(total.kept >= 20 && total.resent >= 5 && total.let_go >= 3, "too few words were kept, sent again or let go of: {total:?}");
    assert!(total.lost >= 20 && total.paused >= 100 && total.renewed >= 20, "too few losses, pauses or new calls: {total:?}");
    assert!(total.partial >= 10 && total.written >= 3, "too few words that were only partly heard were kept or written over: {total:?}");
}
