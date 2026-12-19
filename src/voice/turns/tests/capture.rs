//! The conversation over a capture path that is synthetic from the microphone up: the engine (`Turns`) and the adapter of the system's microphone (`SenseMic`) are the real ones, and what stands
//! where the system's recognizer stands is a script. A person says words at the moments that the test says, a microphone takes the sound that falls inside the time that it is open, and a
//! recognizer tells the words that it had taken, a little after each, and its last words a little after it is asked for them. Nothing is opened, heard or waited for: time is the test's.
//!
//! This is where a word that is lost between the person and the engine shows. A test that hands the engine the recognizer's words at the moments that it chooses (`machine`, `driver`) cannot say
//! whether a word was ever taken, nor whether the key was let go before it ended.

use super::super::*;
use super::fixtures::*;
use crate::speech::{Access, Ear, Heard, Settings, Sink, Trouble};
use crate::voice::Senses;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What a recognizer of Russian says, written as the source of a test must write it (no Cyrillic in a source): the words for "hello", "how", "things" and "stop", and a greeting for a reply.
const PRIVET: &str = "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}";
const KAK: &str = "\u{43a}\u{430}\u{43a}";
const DELA: &str = "\u{434}\u{435}\u{43b}\u{430}";
const STOP: &str = "\u{441}\u{442}\u{43e}\u{43f}";
const REPLY: &str = "\u{417}\u{434}\u{440}\u{430}\u{432}\u{441}\u{442}\u{432}\u{443}\u{439}\u{442}\u{435}! \u{427}\u{435}\u{43c} \u{43f}\u{43e}\u{43c}\u{43e}\u{447}\u{44c}?";

/// One word that the person says: when it begins and when it ends, in milliseconds of the room's clock.
#[derive(Clone, Copy)]
struct Word {
    text: &'static str,
    from: u64,
    to: u64,
}

/// What the recognizer is like. The numbers are of one that is neither quick nor slow, and a test that is about one of them sets it.
#[derive(Clone, Copy)]
struct Ears {
    /// From the call that opens it to the first sound that it takes: the microphone coming up.
    start: u64,
    /// From the end of a word to the words so far that have it.
    lag: u64,
    /// From being asked for its last words to giving them.
    last: u64,
    /// How much of a word it must have taken to make it out, in percent.
    enough: u64,
    /// How long it listens to a room where nothing is said before it gives up with the failure that says so (none: it never does).
    patience: Option<u64>,
    /// How long after the last word that it took it ends by itself, with its last words, while the microphone is still open (none: it never does).
    ends_by_itself: Option<u64>,
}

impl Default for Ears {
    fn default() -> Self {
        Ears { start: 120, lag: 250, last: 500, enough: 70, patience: None, ends_by_itself: None }
    }
}

/// One microphone that was opened, and what became of it.
struct Open {
    opened: u64,
    stopped: Option<u64>,
    /// How many times the recognizer was asked for its last words.
    stops: u32,
    cancelled: bool,
    ended: bool,
    told: usize,
    sink: Sink,
}

/// The room: what is said in it, the microphones that were opened in it, and the time.
struct Room {
    t0: Instant,
    now: u64,
    ears: Ears,
    said: Vec<Word>,
    opens: Vec<Open>,
    languages: Vec<String>,
}

thread_local! {
    /// The room of the test that runs on this thread: the system's way to listen is a function, and it finds the room here.
    static ROOM: RefCell<Option<Rc<RefCell<Room>>>> = const { RefCell::new(None) };
}

fn room() -> Rc<RefCell<Room>> {
    ROOM.with(|room| room.borrow().clone()).expect("a room")
}

/// What time it is in the room, for the adapter's own clock.
fn room_clock() -> Instant {
    let room = room();
    let room = room.borrow();
    room.t0 + Duration::from_millis(room.now)
}

/// The microphone as the recognizer holds it: to stop it, or to let go of it.
struct Mouth {
    room: Rc<RefCell<Room>>,
    at: usize,
}

impl Ear for Mouth {
    fn stop(&self) {
        let mut room = self.room.borrow_mut();
        let now = room.now;
        room.opens[self.at].stopped.get_or_insert(now);
        room.opens[self.at].stops += 1;
    }

    fn cancel(&self) {
        self.room.borrow_mut().opens[self.at].cancelled = true;
    }
}

fn listen(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    let room = room();
    let at = {
        let mut inside = room.borrow_mut();
        let opened = inside.now;
        inside.languages.push(settings.language.clone());
        inside.opens.push(Open { opened, stopped: None, stops: 0, cancelled: false, ended: false, told: 0, sink });
        inside.opens.len() - 1
    };
    Ok(Box::new(Mouth { room, at }))
}

impl Room {
    /// A room with nobody in it, at the moment `t0`, and as for time: it is the test's, and goes on only when the test says.
    fn new(t0: Instant, ears: Ears) -> Rc<RefCell<Room>> {
        let room = Rc::new(RefCell::new(Room { t0, now: 0, ears, said: Vec::new(), opens: Vec::new(), languages: Vec::new() }));
        ROOM.with(|slot| *slot.borrow_mut() = Some(room.clone()));
        room
    }

    /// Time goes on to `t`: each open microphone takes what is said, and its recognizer tells what it has made of it.
    fn step(&mut self, t: u64) {
        self.now = t;
        let ears = self.ears;
        // What has not begun to be said is not in the room yet.
        let said: Vec<Word> = self.said.iter().copied().filter(|word| word.from <= t).collect();
        for open in self.opens.iter_mut().filter(|open| !open.cancelled && !open.ended) {
            let from = open.opened + ears.start;
            let to = open.stopped.unwrap_or(u64::MAX);
            // What was taken of a word is the part of it that fell inside the time that the microphone was open and taking sound.
            let taken: Vec<&Word> = said
                .iter()
                .filter(|word| {
                    let (begins, ends) = (word.from.max(from), word.to.min(to).min(t));
                    ends > begins && (ends - begins) * 100 >= (word.to - word.from) * ears.enough
                })
                .collect();
            let known: Vec<&str> = taken.iter().filter(|word| word.to.min(to) + ears.lag <= t).map(|word| word.text).collect();
            if known.len() > open.told {
                open.told = known.len();
                open.sink.unbounded_send(Heard::Words(known.join(" "))).ok();
            }
            // How loud it is, fifteen times a second, for as long as the microphone takes sound.
            if t >= from && t <= to && t % 60 == 0 {
                let speaking = said.iter().any(|word| word.from <= t && t <= word.to);
                open.sink.unbounded_send(Heard::Level(if speaking { 0.4 } else { 0.03 })).ok();
            }
            if let Some(stopped) = open.stopped {
                if t >= stopped + ears.last {
                    open.ended = true;
                    open.sink.unbounded_send(Heard::Said(known.join(" "))).ok();
                }
                continue;
            }
            // The recognizer that ends by itself, or gives up on a room where nothing is said.
            let last_word = taken.iter().map(|word| word.to.min(t)).max();
            if let (Some(after), Some(last)) = (ears.ends_by_itself, last_word)
                && t >= last + after
            {
                open.ended = true;
                open.sink.unbounded_send(Heard::Said(known.join(" "))).ok();
            } else if let (Some(patience), None) = (ears.patience, last_word)
                && t >= from + patience
            {
                open.ended = true;
                open.sink.unbounded_send(Heard::Failed(Trouble::NoSpeech.words().expect("the words of a room where nothing was said"))).ok();
            }
        }
    }
}

fn granted() -> Access {
    Access::Ready
}

fn not_asked(_: Sink) {}

/// A conversation over the synthetic capture path, and a person who does what the test says.
struct Stage {
    turns: Turns,
    voice: Rc<RefCell<VoiceState>>,
    room: Rc<RefCell<Room>>,
    clock: Clock,
    now: u64,
    /// What went to the Thread, in order.
    sent: Vec<Submission>,
}

impl Stage {
    fn new(config: Config, ears: Ears) -> Stage {
        let clock = Clock::new();
        let room = Room::new(clock.at(0), ears);
        let voice = Rc::new(RefCell::new(VoiceState::default()));
        let senses = Senses { access: granted, ask: not_asked, listen };
        let mut turns = Turns::new(Box::new(SenseMic::with_clock(senses, room_clock)), Box::new(FakeVoice(voice.clone())));
        turns.start(binding(Agent::Claude), config, open_look(Agent::Claude), clock.at(0)).expect("the conversation begins");
        Stage { turns, voice, room, clock, now: 0, sent: Vec::new() }
    }

    /// A conversation by the key, in Russian.
    fn by_key(ears: Ears) -> Stage {
        Stage::new(Config { language: "ru-RU".into(), ..Config::default() }, ears)
    }

    /// A conversation that was begun hands-free, which listens from its first moment, as the window has it do when the person asked for it so.
    fn hands_free(ears: Ears) -> Stage {
        let mut stage = Stage::new(Config { language: "ru-RU".into(), hands_free: true, ..Config::default() }, ears);
        let at = stage.at(0);
        stage.turns.listen(at);
        stage
    }

    fn at(&self, ms: u64) -> Instant {
        self.clock.at(ms)
    }

    /// The person says `words`: each with the moment that it begins and the moment that it ends.
    fn says(&mut self, words: &[(&'static str, u64, u64)]) {
        self.room.borrow_mut().said.extend(words.iter().map(|&(text, from, to)| Word { text, from, to }));
    }

    /// Time goes on to `ms`: the room moves ten milliseconds at a time, and the window looks at the conversation every hundred, as its beat does.
    fn run_to(&mut self, ms: u64) {
        while self.now < ms {
            self.now += 10;
            self.room.borrow_mut().step(self.now);
            if self.now % 100 == 0 {
                let at = self.at(self.now);
                if let Some(submission) = self.turns.tick(at) {
                    self.took(submission);
                }
            }
        }
    }

    /// The Thread takes the message at once, and shows it as a turn of the person.
    fn took(&mut self, submission: Submission) {
        let at = self.at(self.now);
        self.turns.submitted(submission.turn, Submitted::Accepted, at);
        self.sent.push(submission);
    }

    fn key_down(&mut self, ms: u64) {
        self.run_to(ms);
        let at = self.at(ms);
        if let Some(submission) = self.turns.key_down(false, false, at) {
            self.took(submission);
        }
    }

    fn key_up(&mut self, ms: u64) {
        self.run_to(ms);
        let at = self.at(ms);
        if let Some(submission) = self.turns.key_up(at) {
            self.took(submission);
        }
    }

    /// The person holds the key from `from` to `to`.
    fn hold(&mut self, from: u64, to: u64) {
        self.key_down(from);
        self.key_up(to);
    }

    fn end(&mut self, ms: u64) {
        self.run_to(ms);
        let at = self.at(ms);
        self.turns.end(at);
    }

    /// The person presses Stop speaking.
    fn interrupt(&mut self, ms: u64) {
        self.run_to(ms);
        let at = self.at(ms);
        self.turns.interrupt(at);
    }

    /// The person presses Start listening.
    fn start_listening(&mut self, ms: u64) {
        self.run_to(ms);
        let at = self.at(ms);
        if let Some(submission) = self.turns.listen(at) {
            self.took(submission);
        }
    }

    /// The agent answers the last message, as its adapter tells it.
    fn agent_answers(&mut self, asked: &str, reply: &str) {
        let at = self.at(self.now);
        for event in claude_turn(asked, reply) {
            self.turns.thread_event(7, &event, at);
        }
    }

    /// The voice reports that it is done with the reply that it was saying.
    fn voice_done(&mut self, ms: u64) {
        self.run_to(ms);
        let id = self.voice.borrow().last();
        self.voice.borrow_mut().ended.push((id, Spoke::Finished));
        self.run_to(ms + 100);
    }

    /// The recognizer of the `index`th microphone that was opened fails, in the words that the system says it in.
    fn fails(&mut self, index: usize, why: &str) {
        let mut room = self.room.borrow_mut();
        room.opens[index].ended = true;
        room.opens[index].sink.unbounded_send(Heard::Failed(why.to_string())).ok();
    }

    fn texts(&self) -> Vec<String> {
        self.sent.iter().map(|submission| submission.text.clone()).collect()
    }

    fn snapshot(&self) -> Snapshot {
        self.turns.snapshot(self.at(self.now)).expect("a conversation is going")
    }

    /// How many microphones were opened in all.
    fn opened(&self) -> usize {
        self.room.borrow().opens.len()
    }

    /// Whether every microphone that was opened is shut: it said its last, or it was let go of.
    fn all_shut(&self) -> bool {
        self.room.borrow().opens.iter().all(|open| open.ended || open.cancelled)
    }

    fn said_aloud(&self) -> Vec<String> {
        self.voice.borrow().said.iter().map(|(_, text, _)| text.clone()).collect()
    }
}

// ---- the talks of a conversation by the key ------------------------------------------------------------------------------------------------------

#[test]
fn a_short_word_in_russian_that_the_key_was_held_over_is_sent_whole_and_the_microphone_is_shut_after_it() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 300, 800)]);
    stage.hold(0, 1000);
    stage.run_to(4000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "not a letter of it is left on the way");
    assert_eq!(stage.room.borrow().languages, vec!["ru-RU".to_string()], "the recognizer was asked for Russian");
    assert_eq!(stage.opened(), 1);
    assert!(stage.all_shut(), "the microphone is not left open behind the talk");
    assert_eq!(stage.snapshot().phase, Phase::Waiting, "and the agent is waited for");
}

#[test]
fn a_word_that_ends_a_little_after_the_key_is_let_go_is_heard_whole() {
    // The person lets go as they finish, and some of them a little before: the end of the word is still said into the microphone.
    for release in [900u64, 800, 700, 600] {
        let mut stage = Stage::by_key(Ears::default());
        stage.says(&[(PRIVET, 300, 800)]);
        stage.hold(0, release);
        stage.run_to(4000);
        assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the key was let go at {release} ms, and the word ended at 800");
    }
}

#[test]
fn what_is_said_long_after_the_key_is_let_go_is_not_heard() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 300, 800), (STOP, 2000, 2400)]);
    stage.hold(0, 900);
    stage.run_to(4000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the microphone does not stay open for what comes after the talk");
}

#[test]
fn a_talk_that_is_ended_while_its_microphone_waits_out_the_tail_is_let_go_of_and_sends_nothing() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 300, 800)]);
    stage.hold(0, 900);
    stage.end(950);
    stage.run_to(4000);
    assert!(stage.texts().is_empty(), "a call that is over sends nothing");
    assert!(stage.all_shut());
    assert!(stage.room.borrow().opens[0].stopped.is_none(), "the recognizer was not asked for last words that nobody waits for");
}

#[test]
fn a_key_held_over_a_silence_hears_nothing_and_a_word_that_is_said_again_goes() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 5300, 5800)]);
    stage.hold(0, 2000);
    stage.run_to(4000);
    assert!(stage.texts().is_empty(), "nothing was said, and nothing goes");
    assert_eq!(stage.snapshot().notice, Some(Notice::HeardNothing), "the person is told so");
    assert_eq!(stage.snapshot().phase, Phase::Idle);
    stage.hold(5000, 6000);
    stage.run_to(8000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the word that is said again goes");
    assert_eq!(stage.opened(), 2, "each talk had a microphone of its own");
    assert!(stage.all_shut());
}

#[test]
fn a_reply_is_read_aloud_once_the_words_went_and_the_key_over_it_cuts_it_and_the_next_words_are_heard_from_the_first() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 300, 800), (STOP, 3100, 3500)]);
    stage.hold(0, 1000);
    stage.run_to(2000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    stage.agent_answers(PRIVET, REPLY);
    stage.run_to(2500);
    assert_eq!(stage.said_aloud(), vec![REPLY.to_string()], "the reply is read");
    assert_eq!(stage.snapshot().phase, Phase::Speaking);
    // The person presses the key over the voice: it is cut, and the microphone is open for the word that they begin at once.
    stage.key_down(3000);
    assert_eq!(stage.voice.borrow().stopped.len(), 1, "the voice was cut by the key");
    assert_eq!(stage.snapshot().phase, Phase::Listening);
    stage.key_up(3700);
    stage.run_to(6000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string(), STOP.to_string()], "what was said over the voice is a message of its own");
    assert_eq!(stage.opened(), 2);
}

#[test]
fn the_end_of_the_call_lets_go_of_a_microphone_that_is_open_and_nothing_that_comes_later_goes() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 300, 800)]);
    stage.key_down(0);
    stage.end(1000);
    stage.run_to(5000);
    assert!(stage.texts().is_empty());
    assert!(stage.all_shut(), "the microphone is let go of by the end itself");
    assert!(!stage.turns.active());
}

#[test]
fn a_second_talk_after_the_reply_was_read_is_heard_as_the_first_was() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 300, 800), (KAK, 4300, 4600), (DELA, 4650, 5100)]);
    stage.hold(0, 1000);
    stage.run_to(2000);
    stage.agent_answers(PRIVET, REPLY);
    stage.voice_done(3000);
    assert_eq!(stage.snapshot().phase, Phase::Idle, "the reply was read to its end");
    stage.hold(4000, 5300);
    stage.run_to(8000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string(), format!("{KAK} {DELA}")]);
    assert!(stage.all_shut());
}

// ---- a key that is still down when the recognizer is over -----------------------------------------------------------------------------------------

#[test]
fn a_recognizer_that_ends_by_itself_under_a_key_that_is_held_does_not_leave_the_person_with_nobody_to_hear_them() {
    // The person says a word, thinks for a moment with the key down, and says the rest: the recognizer gave its last words at the pause.
    let mut stage = Stage::by_key(Ears { ends_by_itself: Some(1500), ..Ears::default() });
    stage.says(&[(PRIVET, 300, 800), (KAK, 3500, 3900), (DELA, 3950, 4400)]);
    stage.key_down(0);
    stage.run_to(3000);
    assert_eq!(stage.snapshot().phase, Phase::Listening, "it still listens: the key is down");
    assert_eq!(stage.opened(), 2, "by another microphone, for the rest of the talk");
    assert_eq!(stage.snapshot().words, PRIVET, "and the words so far are the whole of what was said");
    stage.key_up(4600);
    stage.run_to(8000);
    assert_eq!(stage.texts(), vec![format!("{PRIVET} {KAK} {DELA}")], "the whole of the talk is one message");
    assert!(stage.all_shut());
}

#[test]
fn the_words_of_a_talk_whose_recognizer_ended_are_shown_with_what_comes_after_them() {
    let mut stage = Stage::by_key(Ears { ends_by_itself: Some(1500), ..Ears::default() });
    stage.says(&[(PRIVET, 300, 800), (KAK, 3500, 3900)]);
    stage.key_down(0);
    stage.run_to(4600);
    assert_eq!(stage.snapshot().words, format!("{PRIVET} {KAK}"));
}

#[test]
fn a_key_held_through_a_silence_that_the_recognizer_gave_up_on_is_listened_to_still() {
    // The recognizer gives up after five seconds of a room where nothing is said: the person who thinks with the key down is no fault, and is not told that nothing was heard.
    let mut stage = Stage::by_key(Ears { patience: Some(5000), ..Ears::default() });
    stage.says(&[(PRIVET, 7300, 7800)]);
    stage.key_down(0);
    stage.run_to(6500);
    let shown = stage.snapshot();
    assert_eq!((shown.phase, shown.notice), (Phase::Listening, None), "the strip still says that it listens, and says nothing else");
    assert_eq!(stage.opened(), 2);
    stage.key_up(8500);
    stage.run_to(12_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    assert!(stage.all_shut());
}

#[test]
fn a_hold_that_is_long_is_ended_for_the_person_at_the_most_that_one_talk_lasts_whatever_recognizers_it_went_over() {
    let mut stage = Stage::by_key(Ears { patience: Some(5000), ..Ears::default() });
    stage.key_down(0);
    stage.run_to(54_900);
    assert_eq!(stage.snapshot().phase, Phase::Listening);
    assert!(stage.opened() > 5, "a recognizer after another for as long as the key was down");
    stage.run_to(55_300);
    assert_eq!(stage.snapshot().phase, Phase::Finalizing, "the talk was ended at its longest, and its age is the first recognizer's");
    stage.run_to(60_000);
    assert_eq!(stage.snapshot().phase, Phase::Idle);
    assert!(stage.all_shut());
}

#[test]
fn a_recognizer_that_gives_up_at_once_is_not_begun_again_and_again() {
    // A recognizer that fails as soon as it is opened is a fault: nobody is listened to by one after another of them, and the person is told, as they always were.
    let mut stage = Stage::by_key(Ears { patience: Some(0), ..Ears::default() });
    stage.key_down(0);
    stage.run_to(500);
    assert_ne!(stage.snapshot().notice, None, "the person is told that nothing was heard");
    stage.run_to(10_000);
    assert_eq!(stage.opened(), 1);
}

#[test]
fn what_a_recognizer_said_in_full_is_not_lost_to_the_failure_of_the_one_after_it() {
    let mut stage = Stage::by_key(Ears { ends_by_itself: Some(1500), ..Ears::default() });
    stage.says(&[(PRIVET, 300, 800)]);
    stage.key_down(0);
    stage.run_to(3000);
    assert_eq!(stage.opened(), 2);
    stage.fails(1, &Trouble::Interrupted.words().expect("the words"));
    stage.run_to(3500);
    stage.key_up(4000);
    stage.run_to(6000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the words that were said in full go when the key is let go");
}

#[test]
fn what_a_recognizer_said_in_full_is_sent_when_the_last_words_of_the_one_after_it_do_not_come() {
    let mut stage = Stage::by_key(Ears { ends_by_itself: Some(1500), last: 100_000, ..Ears::default() });
    stage.says(&[(PRIVET, 300, 800)]);
    stage.key_down(0);
    stage.run_to(3000);
    stage.key_up(4000);
    stage.run_to(6000);
    assert!(stage.texts().is_empty(), "the last words are still waited for");
    stage.run_to(8000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "they did not come in time, and the words before them are the talk");
    assert!(stage.all_shut());
}

// ---- a conversation that was begun hands-free ---------------------------------------------------------------------------------------------------

#[test]
fn a_conversation_that_was_begun_hands_free_listens_at_once_through_a_silence_and_hears_the_word_that_is_said_in_it() {
    let mut stage = Stage::hands_free(Ears { patience: Some(5000), ..Ears::default() });
    stage.says(&[(PRIVET, 12_300, 12_800)]);
    stage.run_to(100);
    assert_eq!(stage.opened(), 1, "the microphone was opened for it, and no key was held");
    assert_eq!(stage.snapshot().phase, Phase::Listening);
    stage.run_to(20_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the silence was listened through, and the word was heard");
    assert!(stage.opened() > 1, "the recognizer that gave up on the silence was begun again");
}

#[test]
fn a_hands_free_conversation_hears_a_word_that_is_said_again_after_the_reply_was_read() {
    let mut stage = Stage::hands_free(Ears::default());
    stage.says(&[(PRIVET, 600, 1100), (STOP, 9500, 9900)]);
    stage.run_to(6000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    stage.agent_answers(PRIVET, REPLY);
    stage.run_to(6500);
    assert_eq!(stage.said_aloud(), vec![REPLY.to_string()]);
    stage.voice_done(7000);
    stage.run_to(15_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string(), STOP.to_string()], "it listens again by itself, and the second word is heard too");
}

#[test]
fn a_hands_free_call_goes_through_two_phrases_a_reply_that_is_cut_a_silence_and_a_recovery_and_ends_with_the_microphone_off() {
    let mut stage = Stage::hands_free(Ears::default());
    let second = format!("{KAK} {DELA}");
    stage.says(&[(PRIVET, 700, 1200), (KAK, 9000, 9300), (DELA, 9350, 9700)]);
    // The first phrase is heard with no key, waits out its pause, and goes once.
    stage.run_to(6500);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    assert!(stage.all_shut(), "the microphone is shut while the Thread has the words");
    // The agent answers, the answer is read, and nothing listens while it is.
    stage.run_to(7000);
    stage.agent_answers(PRIVET, REPLY);
    stage.run_to(7600);
    assert_eq!(stage.said_aloud(), vec![REPLY.to_string()]);
    assert_eq!((stage.snapshot().phase, stage.all_shut()), (Phase::Speaking, true), "the voice is not heard by the microphone");
    // The person cuts the reply: the voice stops, and the call listens again by itself after a moment.
    stage.interrupt(8000);
    assert_eq!(stage.voice.borrow().stopped.len(), 1);
    stage.run_to(8200);
    assert!(stage.all_shut(), "the room still rings with the voice that was cut");
    stage.run_to(8800);
    assert_eq!((stage.snapshot().phase, stage.all_shut()), (Phase::Listening, false), "and it listens");
    // The second phrase is heard and goes.
    stage.run_to(15_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string(), second.clone()], "two phrases, each once and whole");
    stage.agent_answers(&second, REPLY);
    stage.run_to(15_600);
    assert_eq!(stage.said_aloud().len(), 2, "the second answer is read");
    stage.voice_done(17_000);
    stage.run_to(18_000);
    assert_eq!(stage.snapshot().phase, Phase::Listening, "it listens after the answer was read");
    // Nothing is said for as long as a listening waits: the call gives up, tells why, and the microphone is shut.
    stage.run_to(49_000);
    let shown = stage.snapshot();
    assert_eq!(shown.phase, Phase::Idle);
    assert!(stage.all_shut(), "a call that listens to nobody does not hold the microphone");
    let opened = stage.opened();
    stage.run_to(60_000);
    assert_eq!(stage.opened(), opened, "and it does not open it again by itself");
    // Start listening is the recovery: it listens again.
    stage.start_listening(61_000);
    assert_eq!((stage.snapshot().phase, stage.all_shut()), (Phase::Listening, false));
    assert_eq!(stage.opened(), opened + 1);
    // The end lets go of the microphone, and nothing opens it after.
    stage.end(62_000);
    assert!(stage.all_shut(), "the microphone is off with the end");
    stage.run_to(80_000);
    assert_eq!(stage.opened(), opened + 1);
    assert_eq!(stage.texts(), vec![PRIVET.to_string(), second], "nothing else went");
}

#[test]
fn a_hands_free_call_whose_recognizer_failed_says_so_and_listens_again_when_it_is_asked_to() {
    let mut stage = Stage::hands_free(Ears::default());
    stage.says(&[(PRIVET, 5300, 5800)]);
    stage.run_to(1000);
    stage.fails(0, "The input changed");
    stage.run_to(1200);
    assert_eq!(stage.snapshot().notice, Some(Notice::Failed("The input changed".into())), "the person is told");
    assert_eq!(stage.snapshot().phase, Phase::Idle);
    assert!(stage.all_shut());
    stage.run_to(4000);
    assert_eq!(stage.opened(), 1, "a failure is not retried behind the person's back");
    stage.start_listening(5000);
    assert_eq!(stage.snapshot().phase, Phase::Listening);
    stage.run_to(12_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the word that is said after it was asked again is heard");
}

#[test]
fn the_end_of_a_hands_free_call_lets_go_of_the_microphone_that_listens() {
    let mut stage = Stage::hands_free(Ears::default());
    stage.run_to(2000);
    assert_eq!(stage.opened(), 1);
    stage.end(2100);
    stage.run_to(6000);
    assert!(stage.all_shut());
    assert_eq!(stage.opened(), 1, "nothing was opened again");
}

// ---- the adapter of the microphone alone -------------------------------------------------------------------------------------------------------

/// The adapter over a room whose time the test sets, and one microphone opened in it.
fn adapter() -> (SenseMic, CaptureId, Rc<RefCell<Room>>) {
    let room = Room::new(Clock::new().at(0), Ears::default());
    let mut mic = SenseMic::with_clock(Senses { access: granted, ask: not_asked, listen }, room_clock);
    let id = CaptureId::new(Call::next(), 1);
    mic.open(id, "ru-RU", false).expect("the microphone opens");
    (mic, id, room)
}

fn set(room: &Rc<RefCell<Room>>, ms: u64) {
    room.borrow_mut().now = ms;
}

#[test]
fn the_recognizer_is_asked_for_its_last_words_when_the_tail_is_over_and_only_once() {
    let (mut mic, id, room) = adapter();
    set(&room, 1000);
    mic.stop(id);
    mic.stop(id);
    set(&room, 1100);
    mic.poll();
    assert_eq!(room.borrow().opens[0].stops, 0, "the end of the last word is still taken");
    assert!(mic.busy(), "and the window goes on looking at it");
    set(&room, 1500);
    mic.poll();
    assert_eq!(room.borrow().opens[0].stops, 1, "the tail is not longer than a moment");
    set(&room, 2000);
    mic.stop(id);
    set(&room, 2600);
    mic.poll();
    assert_eq!(room.borrow().opens[0].stops, 1, "a recognizer that was asked is not asked again");
}

#[test]
fn a_talk_that_is_cancelled_while_its_microphone_waits_out_the_tail_is_never_asked_for_its_last_words() {
    let (mut mic, id, room) = adapter();
    set(&room, 1000);
    mic.stop(id);
    set(&room, 1100);
    mic.cancel(id);
    set(&room, 3000);
    assert!(mic.poll().is_empty());
    assert_eq!(room.borrow().opens[0].stops, 0);
    assert!(room.borrow().opens[0].cancelled, "it was let go of at once");
    assert!(!mic.busy());
}
