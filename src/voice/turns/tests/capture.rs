//! The conversation over a capture path that is synthetic from the microphone up: the engine (`Turns`) and the adapter of the system's microphone (`SenseMic`) are the real ones, and what stands
//! where the system's recognizer stands is a script. A person says words at the moments that the test says, a microphone takes the sound that falls inside the time that it is open, and a
//! recognizer tells the words that it had taken, a little after each, and its last words a little after it is asked for them. Nothing is opened, heard or waited for: time is the test's.
//!
//! This is where a word that is lost between the person and the engine shows. A test that hands the engine the recognizer's words at the moments that it chooses (`machine`, `driver`) cannot say
//! whether a word was ever taken, nor whether the key was let go before it ended.

use super::super::*;
use super::fixtures::*;
use crate::speech::{Access, Ear, Heard, MIC_GONE, Settings, Sink, Trouble};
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
    /// How loud a room is where nobody speaks: a live room reads about this, and a microphone that is muted, or that the system will not give to the program, reads exact zeros.
    floor: f32,
    /// There is no input on this computer at all: no microphone can be opened.
    no_input: bool,
}

impl Default for Ears {
    fn default() -> Self {
        Ears { start: 120, lag: 250, last: 500, enough: 70, patience: None, ends_by_itself: None, floor: 0.03, no_input: false }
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
    /// The input went away from under it (it was pulled out, or the default one was changed): no sound comes of it again, and the system says so when it is asked.
    gone: bool,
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
    /// What the system says of Cursio's leave to listen: yes, unless a test is about the leave.
    access: Access,
    /// The question that the system put to the person, which the person's answer goes to.
    question: Option<Sink>,
    /// How many times the system was asked to put its question.
    asked: u32,
    /// Sounds that are in the room and are no word (a door, keys, a fan): from, to, and how loud.
    noise: Vec<(u64, u64, f32)>,
    /// Stretches of time in which the microphone hands on no loudness, though it goes on taking sound: levels that never come.
    dropouts: Vec<(u64, u64)>,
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

    fn lost(&self) -> Option<String> {
        let room = self.room.borrow();
        let open = &room.opens[self.at];
        (open.gone && !open.cancelled).then(|| tr!(MIC_GONE).to_string())
    }
}

fn listen(settings: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    let room = room();
    let at = {
        let mut inside = room.borrow_mut();
        if inside.ears.no_input {
            return Err(tr!("There is no microphone to listen to").to_string());
        }
        let opened = inside.now;
        inside.languages.push(settings.language.clone());
        inside.opens.push(Open { opened, stopped: None, stops: 0, cancelled: false, ended: false, told: 0, gone: false, sink });
        inside.opens.len() - 1
    };
    Ok(Box::new(Mouth { room, at }))
}

impl Room {
    /// A room with nobody in it, at the moment `t0`, and as for time: it is the test's, and goes on only when the test says.
    fn new(t0: Instant, ears: Ears) -> Rc<RefCell<Room>> {
        let room = Rc::new(RefCell::new(Room {
            t0,
            now: 0,
            ears,
            said: Vec::new(),
            opens: Vec::new(),
            languages: Vec::new(),
            access: Access::Ready,
            question: None,
            asked: 0,
            noise: Vec::new(),
            dropouts: Vec::new(),
        }));
        ROOM.with(|slot| *slot.borrow_mut() = Some(room.clone()));
        room
    }

    /// Time goes on to `t`: each open microphone takes what is said, and its recognizer tells what it has made of it.
    fn step(&mut self, t: u64) {
        self.now = t;
        let ears = self.ears;
        let (noise, dropouts) = (self.noise.clone(), self.dropouts.clone());
        // What has not begun to be said is not in the room yet.
        let said: Vec<Word> = self.said.iter().copied().filter(|word| word.from <= t).collect();
        // A microphone that went takes no more sound and says no more: what it had said stands.
        for open in self.opens.iter_mut().filter(|open| !open.cancelled && !open.ended && !open.gone) {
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
            if t >= from && t <= to && t % 60 == 0 && !dropouts.iter().any(|&(begins, ends)| (begins..=ends).contains(&t)) {
                let speaking = said.iter().any(|word| word.from <= t && t <= word.to);
                let loudest = noise.iter().filter(|&&(begins, ends, _)| (begins..=ends).contains(&t)).map(|&(_, _, level)| level).fold(if speaking { 0.4 } else { ears.floor }, f32::max);
                open.sink.unbounded_send(Heard::Level(loudest)).ok();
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

/// What the system says of the leave to listen, as the room has it.
fn room_access() -> Access {
    room().borrow().access.clone()
}

/// The system is asked to put its question to the person: it keeps the place where the answer goes.
fn room_ask(sink: Sink) {
    let room = room();
    let mut room = room.borrow_mut();
    room.asked += 1;
    room.question = Some(sink);
}

/// What the adapter tells of a microphone that went, in the words that a person reads.
fn gone() -> String {
    tr!(MIC_GONE).to_string()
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
        let senses = Senses { access: room_access, ask: room_ask, listen };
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

    /// Long gaps between phrases need a longer grace than the live endpoint.
    fn long_pause(ears: Ears) -> Stage {
        let mut stage = Stage::new(Config { language: "ru-RU".into(), ..long_grace_config() }, ears);
        stage.start_listening(0);
        stage
    }

    /// The shell enables conversation handling before it starts a hands-free call.
    fn live(ears: Ears) -> Stage {
        let config = Config { language: "ru-RU".into(), ..hands_free_config() }.for_system_call();
        let mut stage = Stage::new(config, ears);
        stage.turns.conversation(0, "");
        stage.start_listening(0);
        stage
    }

    /// Words arrive at 1400 ms and the natural final at 1500 ms leaves a
    /// continuation window until at least 2750 ms on a live call.
    fn early_final() -> Stage {
        let mut stage = Stage::live(Ears { ends_by_itself: Some(400), ..Ears::default() });
        stage.says(&[(PRIVET, 500, 1100)]);
        stage.run_to(1400);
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

    /// The person presses Resume on a call that stands still.
    fn resume(&mut self, ms: u64) {
        self.run_to(ms);
        let at = self.at(ms);
        if let Some(submission) = self.turns.resume(at) {
            self.took(submission);
        }
    }

    /// The person says yes to the question that the system put to them.
    fn allows(&mut self, ms: u64) {
        self.run_to(ms);
        let mut room = self.room.borrow_mut();
        room.access = Access::Ready;
        if let Some(question) = room.question.take() {
            question.unbounded_send(Heard::Access(Ok(()))).ok();
        }
    }

    /// The input that the `index`th microphone listens to is pulled out at `ms`.
    fn unplug(&mut self, ms: u64, index: usize) {
        self.run_to(ms);
        self.room.borrow_mut().opens[index].gone = true;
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
    // MENDED TO THE NEW FACT: they are waited for five seconds (`Timing::finalize`) and not three.
    stage.run_to(8000);
    assert!(stage.texts().is_empty(), "they are still waited for after three seconds");
    stage.run_to(10_000);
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
    // Hands-free now treats stop as a control, so use an ordinary word for the next prompt.
    stage.says(&[(PRIVET, 600, 1100), (DELA, 9500, 9900)]);
    stage.run_to(6000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    stage.agent_answers(PRIVET, REPLY);
    stage.run_to(6500);
    assert_eq!(stage.said_aloud(), vec![REPLY.to_string()]);
    stage.voice_done(7000);
    stage.run_to(15_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string(), DELA.to_string()], "it listens again by itself, and the second word is heard too");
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

// ---- a phrase that waits to go, and a person who goes on speaking --------------------------------------------------------------------------------

#[test]
fn live_speech_resuming_before_the_deadline_keeps_both_parts_of_the_phrase() {
    let mut stage = Stage::early_final();
    stage.run_to(1500);
    assert_eq!(stage.snapshot().phase, Phase::Pending);
    // The second recognizer hears speech before the deadline but returns words after it.
    stage.says(&[(KAK, 1620, 2050), (DELA, 2100, 2500)]);
    stage.run_to(1900);
    assert!(stage.texts().is_empty());
    assert_eq!(stage.snapshot().phase, Phase::Pending);
    stage.run_to(5000);
    assert_eq!(stage.texts(), vec![format!("{PRIVET} {KAK} {DELA}")]);
    assert!(stage.all_shut());
}

#[test]
fn what_is_said_while_a_phrase_that_the_recognizer_ended_by_itself_waits_to_go_is_heard_and_goes_with_it_once() {
    // The recognizer says its last words by itself a little after the word, and the microphone that it had is shut with them: what the person says next, in the time that the phrase waits to go,
    // has to be heard by another, and the whole is one message.
    let mut stage = Stage::long_pause(Ears { ends_by_itself: Some(700), ..Ears::default() });
    stage.says(&[(PRIVET, 500, 1100), (KAK, 3000, 3300), (DELA, 3400, 3800)]);
    stage.run_to(10_000);
    assert_eq!(stage.texts(), vec![format!("{PRIVET} {KAK} {DELA}")], "one message, once, with every word of it");
    assert!(stage.opened() > 1, "a microphone was open for the rest of the phrase");
}

#[test]
fn a_phrase_that_the_recognizer_ended_by_itself_goes_once_and_leaves_no_microphone_open() {
    let mut stage = Stage::hands_free(Ears { ends_by_itself: Some(700), ..Ears::default() });
    stage.says(&[(PRIVET, 500, 1100)]);
    stage.run_to(8000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    assert!(stage.all_shut(), "the microphone that waited for what comes after the phrase is let go of with it");
}

#[test]
fn a_person_who_goes_on_speaking_past_the_end_of_the_grace_period_is_heard_to_the_end() {
    // The person begins the next word as the grace period of the first is out, the recognizer has no word of it yet, and they go on for a second after the microphone would have been shut on them.
    // MENDED TO THE NEW FACT: the grace period is counted from the last words (shown at 1400 ms), so it is out at 3400 ms and not at 4600 ms, and the next word begins 200 ms before that, as it did.
    let mut stage = Stage::long_pause(Ears::default());
    stage.says(&[(PRIVET, 500, 1100), (KAK, 3200, 3800), (DELA, 3900, 4800)]);
    stage.run_to(14_000);
    assert_eq!(stage.texts(), vec![format!("{PRIVET} {KAK} {DELA}")], "the long answer is not clipped");
}

#[test]
fn a_sound_that_looks_like_speech_and_makes_no_words_holds_the_phrase_for_a_while_and_no_longer() {
    let mut stage = Stage::long_pause(Ears::default());
    stage.says(&[(PRIVET, 500, 1100)]);
    // Bursts of a syllable's length for a minute, as a person who goes on and on in the next room makes them.
    stage.room.borrow_mut().noise = (3000..60_000).step_by(450).map(|from| (from, from + 300, 0.4)).collect();
    stage.run_to(6200);
    assert!(stage.texts().is_empty(), "a sound that is a person's is waited for");
    stage.run_to(14_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "and is not waited for for ever");
}

#[test]
fn a_steady_hum_is_the_room_and_the_phrase_goes_at_its_time() {
    let mut stage = Stage::hands_free(Ears::default());
    stage.says(&[(PRIVET, 500, 1100)]);
    stage.room.borrow_mut().noise = vec![(0, 60_000, 0.4)];
    stage.run_to(7000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
}

#[test]
fn a_microphone_that_went_and_said_so_as_a_failure_is_told_and_not_begun_again_as_a_quiet_room_is() {
    // Windows tells the loss of an input as the failure of what listens to it, in the words that the Mac's adapter says it in.
    let mut stage = Stage::hands_free(Ears::default());
    stage.says(&[(KAK, 16_500, 16_800)]);
    stage.run_to(3000);
    stage.fails(0, &gone());
    stage.run_to(3200);
    let shown = stage.snapshot();
    assert_eq!((shown.phase, shown.notice), (Phase::Paused(Pause::Device), Some(Notice::Failed(gone()))), "the person is told what became of the microphone");
    stage.run_to(15_000);
    assert_eq!(stage.opened(), 1, "no microphone was opened in its place behind the person's back");
    assert!(stage.texts().is_empty());
    // Resume is the recovery.
    stage.resume(16_000);
    stage.run_to(24_000);
    assert_eq!(stage.texts(), vec![KAK.to_string()], "what is said after it was resumed is heard");
}

#[test]
fn a_microphone_that_goes_while_a_finished_phrase_waits_to_go_keeps_the_phrase_and_the_call_stands_still() {
    let mut stage = Stage::early_final();
    stage.run_to(1500);
    assert_eq!(stage.snapshot().phase, Phase::Pending);
    assert_eq!(stage.opened(), 2, "the phrase waits to go, with a microphone open behind it");
    stage.unplug(1600, 1);
    stage.run_to(2800);
    // MENDED TO THE NEW FACT: what was said in full is kept for the person and no longer goes over a microphone that went (`keep_what_was_said_in_full`).
    assert!(stage.texts().is_empty(), "what was said in full is not sent over a microphone that went");
    let shown = stage.snapshot();
    assert_eq!((shown.phase, shown.notice), (Phase::Paused(Pause::Device), Some(Notice::Failed(gone()))), "the person is told that the microphone went");
    assert_eq!(shown.kept.map(|kept| kept.text), Some(PRIVET.to_string()), "and the words wait for them");
    stage.run_to(12_000);
    assert_eq!(stage.opened(), 2, "nothing was opened in its place");
    assert!(stage.texts().is_empty());
}

#[test]
fn a_leave_that_is_taken_back_while_a_finished_phrase_waits_to_go_keeps_the_phrase_and_nothing_listens_until_the_person_says_so() {
    let mut stage = Stage::early_final();
    assert_eq!(stage.opened(), 1);
    // The leave is taken back in System Settings while the recognizer waits for the end of the phrase: the microphone that the call asks for next is refused.
    let why = "Microphone access is off in System Settings".to_string();
    stage.room.borrow_mut().access = Access::Refused(why.clone());
    stage.run_to(2600);
    let shown = stage.snapshot();
    assert_eq!((shown.phase, shown.notice), (Phase::Paused(Pause::Permission), Some(Notice::Failed(why))), "the call stands still where the leave can be given");
    assert_eq!(shown.kept.map(|kept| kept.text), Some(PRIVET.to_string()), "what was said in full is kept for the person");
    assert!(stage.texts().is_empty(), "and it is not sent over a leave that was taken back");
    assert_eq!(stage.opened(), 1, "nothing was opened in its place");
    stage.run_to(20_000);
    assert_eq!((stage.opened(), stage.texts().len()), (1, 0), "nothing listens and nothing goes behind the person's back");
    // The leave is given again and the call is resumed: the words still wait, nothing listens over them, and they go once, when the person says so.
    stage.room.borrow_mut().access = Access::Ready;
    stage.resume(21_000);
    stage.run_to(30_000);
    assert_eq!((stage.snapshot().phase, stage.opened(), stage.texts().len()), (Phase::Idle, 1, 0));
    let at = stage.at(30_000);
    if let Some(submission) = stage.turns.resend(at) {
        stage.took(submission);
    }
    stage.run_to(30_600);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the phrase goes");
    let at = stage.at(30_600);
    assert!(stage.turns.resend(at).is_none(), "and goes once");
}

#[test]
fn a_microphone_that_dictation_takes_while_a_finished_phrase_waits_to_go_keeps_the_phrase_until_the_person_sends_it() {
    let mut stage = Stage::early_final();
    stage.run_to(1500);
    assert_eq!(stage.snapshot().phase, Phase::Pending);
    assert_eq!(stage.opened(), 2, "the phrase waits to go, with a microphone open behind it");
    stage.run_to(1600);
    let at = stage.at(1600);
    assert!(stage.turns.mic_taken(true, at).is_none(), "nothing is sent by it");
    stage.run_to(2600);
    assert!(stage.all_shut(), "the microphone is let go of for the dictation");
    stage.run_to(10_000);
    let at = stage.at(10_000);
    assert!(stage.turns.mic_taken(false, at).is_none());
    stage.run_to(20_000);
    assert_eq!((stage.opened(), stage.texts().len()), (2, 0), "nothing was sent, and nothing listens over words that wait");
    assert_eq!(stage.snapshot().kept.map(|kept| kept.text), Some(PRIVET.to_string()));
    let at = stage.at(20_000);
    if let Some(submission) = stage.turns.resend(at) {
        stage.took(submission);
    }
    stage.run_to(20_600);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "they go once, when the person says so");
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

// ---- the leave to listen, before anything is opened -----------------------------------------------------------------------------------------------

#[test]
fn a_leave_that_was_not_asked_for_yet_is_asked_once_and_nothing_is_opened_until_the_person_presses_again() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 7300, 7800)]);
    stage.room.borrow_mut().access = Access::Undecided;
    stage.hold(0, 500);
    stage.run_to(1000);
    assert_eq!(stage.room.borrow().asked, 1, "the system was asked to put its own question");
    assert_eq!(stage.snapshot().notice, Some(Notice::AccessAsked));
    assert_eq!(stage.opened(), 0, "and nothing was opened while the question stands");
    stage.allows(1500);
    stage.run_to(1800);
    assert_eq!(stage.snapshot().notice, Some(Notice::AccessGiven), "the person is told that the leave was given");
    stage.run_to(7000);
    assert_eq!(stage.opened(), 0, "a leave that was given opens nothing by itself: the key that asked for it is not held any more");
    // The next press listens, and the system is not asked again.
    stage.hold(7000, 8000);
    stage.run_to(11_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    assert_eq!(stage.room.borrow().asked, 1);
    assert!(stage.all_shut());
}

#[test]
fn a_leave_that_the_system_refuses_is_told_in_its_words_opens_nothing_and_asks_nobody_until_it_is_given_and_the_call_resumed() {
    let mut stage = Stage::new(Config { language: "ru-RU".into(), hands_free: true, ..Config::default() }, Ears::default());
    let why = "Microphone access is off in System Settings".to_string();
    stage.room.borrow_mut().access = Access::Refused(why.clone());
    let at = stage.at(0);
    stage.turns.listen(at);
    stage.run_to(200);
    let shown = stage.snapshot();
    assert_eq!(shown.phase, Phase::Paused(Pause::Permission), "the call stands still where the way to the leave is in view");
    assert_eq!(shown.notice, Some(Notice::Failed(why)));
    assert_eq!((stage.opened(), stage.room.borrow().asked), (0, 0), "nothing was opened, and nobody was asked: the leave is in System Settings");
    stage.run_to(8000);
    assert_eq!(stage.opened(), 0, "and it is not tried again behind the person's back");
    // The person gives the leave in System Settings and resumes the call.
    stage.room.borrow_mut().access = Access::Ready;
    stage.says(&[(KAK, 9500, 9900)]);
    stage.resume(9000);
    stage.run_to(16_000);
    assert_eq!(stage.texts(), vec![KAK.to_string()]);
    assert_eq!(stage.opened(), 1);
}

// ---- a microphone that goes away, one that is not there, and what each is told as ------------------------------------------------------------------

#[test]
fn an_input_that_is_pulled_out_under_a_held_key_is_told_as_that_and_the_next_press_starts_clean() {
    let mut stage = Stage::by_key(Ears::default());
    stage.says(&[(PRIVET, 300, 800), (STOP, 5300, 5600)]);
    stage.key_down(0);
    stage.unplug(1000, 0);
    stage.run_to(1200);
    let shown = stage.snapshot();
    assert_eq!(shown.notice, Some(Notice::Failed(gone())), "the person is told what became of the microphone, and not that nothing was heard");
    assert_eq!(shown.phase, Phase::Idle);
    assert!(stage.all_shut(), "the microphone that went is let go of at once");
    stage.key_up(1500);
    stage.run_to(4500);
    assert!(stage.texts().is_empty(), "a talk that was cut off by the loss of its microphone is not sent as if it were whole");
    assert_eq!(stage.opened(), 1, "nothing opened a microphone in its place behind the person's back");
    // The next press is a talk of its own, on the input that is there now.
    stage.hold(5000, 5800);
    stage.run_to(9000);
    assert_eq!(stage.texts(), vec![STOP.to_string()]);
    assert_eq!(stage.opened(), 2);
    assert!(stage.all_shut());
}

#[test]
fn a_hands_free_call_whose_input_went_stands_still_and_listens_again_only_when_it_is_resumed() {
    // The recognizer gives up on the silence every five seconds and is begun again, as hands-free does; the input is pulled out after longer than the quiet that it listens through is told by.
    let mut stage = Stage::hands_free(Ears { patience: Some(5000), ..Ears::default() });
    // Hands-free now treats stop as a control, so use an ordinary word for the next prompt.
    stage.says(&[(PRIVET, 22_300, 22_800), (DELA, 28_300, 28_700)]);
    stage.unplug(3000, 0);
    stage.run_to(3200);
    let shown = stage.snapshot();
    assert_eq!(shown.phase, Phase::Paused(Pause::Device), "the call stands still where the way back is in view");
    assert_eq!(shown.notice, Some(Notice::Failed(gone())));
    assert!(stage.all_shut(), "and nothing holds the microphone");
    // Nothing listens behind the person's back, however long they are away and whatever is said meanwhile.
    stage.run_to(25_000);
    assert_eq!(stage.opened(), 1, "no microphone was opened in its place");
    assert!(stage.texts().is_empty(), "what was said while nothing listened is not heard");
    assert_eq!(stage.snapshot().phase, Phase::Paused(Pause::Device));
    // Resume is the recovery: the call listens again, on a microphone that is opened now.
    stage.resume(26_000);
    stage.run_to(26_200);
    assert_eq!((stage.snapshot().phase, stage.all_shut()), (Phase::Listening, false));
    assert_eq!(stage.opened(), 2);
    stage.run_to(36_000);
    assert_eq!(stage.texts(), vec![DELA.to_string()], "the word that is said after it was resumed is heard, and the one before is not");
    // The end lets go of what listens, and nothing opens it after.
    stage.end(37_000);
    assert!(stage.all_shut());
    let opened = stage.opened();
    stage.run_to(50_000);
    assert_eq!(stage.opened(), opened);
}

#[test]
fn what_was_half_heard_when_the_input_went_is_dropped_and_never_sent() {
    let mut stage = Stage::hands_free(Ears::default());
    stage.says(&[(PRIVET, 300, 800), (KAK, 900, 1300)]);
    stage.run_to(1200);
    assert_eq!(stage.snapshot().words, PRIVET, "a part of the phrase had been heard");
    stage.unplug(1200, 0);
    stage.run_to(1400);
    assert_eq!(stage.snapshot().phase, Phase::Paused(Pause::Device));
    stage.run_to(8000);
    assert!(stage.texts().is_empty(), "a part of a phrase that nobody finished is not a message");
    assert!(stage.all_shut());
}

#[test]
fn a_call_that_is_begun_with_no_input_at_all_says_so_opens_nothing_and_listens_when_one_is_there_and_it_is_asked() {
    let mut stage = Stage::hands_free(Ears { no_input: true, ..Ears::default() });
    stage.says(&[(PRIVET, 9300, 9800)]);
    stage.run_to(200);
    let shown = stage.snapshot();
    assert_eq!(shown.notice, Some(Notice::Failed(tr!("There is no microphone to listen to").to_string())), "told as what it is: there is none");
    assert_ne!(shown.notice, Some(Notice::NoSound), "which is not a microphone that gave no sound");
    assert_eq!((shown.phase, shown.listening), (Phase::Idle, false));
    stage.run_to(8000);
    assert_eq!(stage.opened(), 0, "an open that was refused is not tried again behind the person's back");
    // An input is plugged in, and the person asks again.
    stage.room.borrow_mut().ears.no_input = false;
    stage.start_listening(9000);
    assert_eq!(stage.snapshot().phase, Phase::Listening);
    stage.run_to(16_000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()]);
    assert_eq!(stage.opened(), 1);
}

#[test]
fn a_quiet_room_a_microphone_that_gives_nothing_a_failed_recognizer_and_a_lost_input_are_four_different_things() {
    // Hands-free listens for as long as it waits (thirty seconds) to a room where nobody speaks, and tells what it was; a notice that is not sticky is shown for a few seconds.
    let told = |ears: Ears, then: &dyn Fn(&mut Stage)| -> (Phase, Option<Notice>) {
        let mut stage = Stage::hands_free(ears);
        then(&mut stage);
        let shown = stage.snapshot();
        (shown.phase, shown.notice)
    };
    let quiet = told(Ears::default(), &|stage| stage.run_to(31_500));
    let zeros = told(Ears { floor: 0.0, ..Ears::default() }, &|stage| stage.run_to(31_500));
    let failed = told(Ears::default(), &|stage| {
        stage.run_to(3000);
        stage.fails(0, "The recognizer would not go on");
        stage.run_to(3200);
    });
    let lost = told(Ears::default(), &|stage| {
        stage.unplug(3000, 0);
        stage.run_to(3200);
    });
    assert_eq!(quiet, (Phase::Idle, Some(Notice::Silence)), "sound, and nobody spoke in it");
    assert_eq!(zeros, (Phase::Idle, Some(Notice::NoSound)), "exact zeros: nothing came from the microphone");
    assert_eq!(failed, (Phase::Idle, Some(Notice::Failed("The recognizer would not go on".into()))), "the system's own words for what the recognizer did");
    assert_eq!(lost, (Phase::Paused(Pause::Device), Some(Notice::Failed(gone()))), "the microphone itself went");
}

// ---- the end of a talk, and a person who is still saying it ------------------------------------------------------------------------------------

#[test]
fn a_word_that_goes_on_after_the_key_is_let_go_is_heard_whole_by_a_recognizer_that_needs_all_of_it() {
    // The end of the word is what the person has not said yet when they let go, and what a recognizer that makes a word out only of the whole of it needs.
    let mut stage = Stage::by_key(Ears { enough: 100, ..Ears::default() });
    stage.says(&[(PRIVET, 300, 1100)]);
    stage.hold(0, 700);
    stage.run_to(4000);
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "the key was let go at 700 and the word went on to 1100");
    assert!(stage.all_shut());
}

#[test]
fn a_person_who_goes_on_speaking_after_levels_went_missing_for_a_moment_is_still_waited_for() {
    let mut stage = Stage::by_key(Ears { enough: 100, ..Ears::default() });
    stage.says(&[(STOP, 300, 1500)]);
    // The microphone hands on no loudness between 700 and 900, though it goes on taking sound.
    stage.room.borrow_mut().dropouts.push((700, 900));
    stage.hold(0, 1000);
    stage.run_to(4000);
    assert_eq!(stage.texts(), vec![STOP.to_string()], "the word ended after the key was let go, and after the loudness came back");
}

#[test]
fn live_slow_speech_with_two_thinking_pauses_is_one_prompt_even_across_recognizers() {
    for ends_by_itself in [None, Some(400)] {
        let mut stage = Stage::live(Ears { ends_by_itself, ..Ears::default() });
        stage.says(&[("Compare", 500, 1000), ("both files", 1700, 2300), ("for errors", 3300, 3900)]);
        stage.run_to(3900);
        assert!(stage.texts().is_empty(), "the pauses were 700 and 1000 ms");
        stage.run_to(8000);
        assert_eq!(stage.texts(), ["Compare both files for errors"]);
        assert_eq!(stage.opened() > 1, ends_by_itself.is_some());
    }
}

#[test]
fn a_short_first_phrase_and_a_second_after_a_natural_pause_go_as_one_message() {
    let mut stage = Stage::hands_free(Ears::default());
    stage.says(&[(PRIVET, 700, 1200), (KAK, 2100, 2400), (DELA, 2450, 2900)]);
    stage.run_to(12_000);
    assert_eq!(stage.texts(), vec![format!("{PRIVET} {KAK} {DELA}")], "a pause of less than a second is no end of what is said");
    assert!(stage.all_shut());
}

#[test]
fn a_second_phrase_that_begins_as_the_pause_after_the_first_comes_to_its_end_is_not_cut_off() {
    let mut stage = Stage::long_pause(Ears::default());
    // The first phrase is sent in the end when nothing follows its last words for two seconds and more; the second begins just before that, and is said into the microphone as it is let go of.
    // MENDED TO THE NEW FACT: the two seconds are counted from the last words (shown at 1500 ms), so the first phrase is out at 3500 ms and not at 4700 ms, and the second begins 200 ms before that, as it did.
    stage.says(&[(PRIVET, 700, 1200), (KAK, 3300, 3600), (DELA, 3650, 4100)]);
    stage.run_to(12_000);
    assert_eq!(stage.texts(), vec![format!("{PRIVET} {KAK} {DELA}")], "one message, and the whole of it");
    assert!(stage.all_shut());
}

/// A hands-free phrase said alone in a room with `noise` in it: the moment that its recognizer was asked for its last words, and what was sent.
fn one_phrase_in(noise: &[(u64, u64, f32)]) -> (u64, Vec<String>) {
    let mut stage = Stage::hands_free(Ears::default());
    stage.says(&[(PRIVET, 700, 1200)]);
    stage.room.borrow_mut().noise.extend_from_slice(noise);
    stage.run_to(12_000);
    let asked = stage.room.borrow().opens[0].stopped.expect("the recognizer was asked for its last words");
    (asked, stage.texts())
}

#[test]
fn a_door_that_slams_just_after_a_phrase_that_stood_still_was_ended_is_no_word_and_holds_nothing_back() {
    let (plain, sent) = one_phrase_in(&[]);
    assert_eq!(sent, vec![PRIVET.to_string()]);
    // MENDED TO THE NEW FACT: a phrase that has stood still in its words and its sound for the whole of the call's grace has no end of a word to wait for, so its recognizer is asked for its last
    // words the moment that the call ends it, and a door that slams just after is not heard in it and delays nothing. The tail used to be waited out first, and the door was waited out with it.
    let (slammed, sent) = one_phrase_in(&[(3650, 3800, 0.9)]);
    assert_eq!(sent, vec![PRIVET.to_string()], "a noise is no word: what was said goes once, as it was");
    assert_eq!(slammed, plain, "the door came after the phrase was ended, and the ask did not wait for it");
}

#[test]
fn a_hands_free_phrase_is_asked_for_its_last_words_the_moment_the_call_ends_it_and_goes_as_soon_as_they_are_said() {
    // Only the live call shares its quiet deadline with the recognizer.
    let mut stage = Stage::live(Ears::default());
    stage.says(&[(PRIVET, 700, 1200)]);
    let (mut ended, mut handed) = (None, None);
    for ms in (100..=8000).step_by(100) {
        stage.run_to(ms);
        if ended.is_none() && stage.snapshot().phase == Phase::Finalizing {
            ended = Some(ms);
        }
        if handed.is_none() && !stage.texts().is_empty() {
            handed = Some(ms);
        }
    }
    let (ended, handed) = (ended.expect("the call ended the phrase"), handed.expect("the phrase went"));
    let asked = stage.room.borrow().opens[0].stopped.expect("the recognizer was asked for its last words");
    assert_eq!(asked, ended, "the phrase had stood still, so no time went by between the end that the call decided on and the ask");
    assert!(handed - asked <= Ears::default().last + 100, "it went within a beat of the recognizer's own time for its last words: asked at {asked}, handed over at {handed}");
    assert_eq!(stage.texts(), vec![PRIVET.to_string()], "once, and whole");
}

#[test]
fn keys_a_door_and_a_fan_in_a_room_where_nobody_speaks_send_nothing_and_end_nothing() {
    let mut stage = Stage::hands_free(Ears::default());
    stage.room.borrow_mut().noise.extend_from_slice(&[(2000, 2100, 0.9), (4000, 4060, 0.8), (6000, 9000, 0.3), (12_000, 12_200, 0.9)]);
    stage.run_to(20_000);
    assert!(stage.texts().is_empty(), "no word was said, and none is made of a noise");
    assert!(stage.room.borrow().opens.iter().all(|open| open.stops == 0), "no phrase was ended by one");
    assert_eq!(stage.snapshot().phase, Phase::Listening, "and the call goes on listening");
}

// ---- the tail of a talk, in the adapter alone --------------------------------------------------------------------------------------------------

/// Time goes on in the room from `from` to `to`: each microphone that was opened hands on a level every sixty milliseconds, as `levels` says of the one that was opened `index`th (none: it hands
/// on nothing then), and the window looks at the adapter every hundred, as its beat does. What is handed on to a microphone that was let go of has nowhere to go.
fn run_with(mic: &mut SenseMic, room: &Rc<RefCell<Room>>, from: u64, to: u64, levels: &dyn Fn(usize, u64) -> Option<f32>) {
    for tens in (from / 10 + 1)..=(to / 10) {
        let t = tens * 10;
        set(room, t);
        if t.is_multiple_of(60) {
            let opened = room.borrow().opens.len();
            for index in 0..opened {
                if let Some(level) = levels(index, t) {
                    room.borrow().opens[index].sink.unbounded_send(Heard::Level(level)).ok();
                }
            }
        }
        if t.is_multiple_of(100) {
            mic.poll();
        }
    }
}

/// The same for the one microphone that `adapter` opened.
fn run(mic: &mut SenseMic, room: &Rc<RefCell<Room>>, from: u64, to: u64, levels: &dyn Fn(u64) -> Option<f32>) {
    run_with(mic, room, from, to, &|_, t| levels(t));
}

/// A room where a person speaks from `from` to `to`, and it is quiet before and after.
fn speaking_in(from: u64, to: u64) -> impl Fn(u64) -> Option<f32> {
    move |t| Some(if (from..=to).contains(&t) { 0.4 } else { 0.03 })
}

fn asked_for_last_words_at(room: &Rc<RefCell<Room>>) -> Option<u64> {
    room.borrow().opens[0].stopped
}

/// The same for the microphone that was opened `index`th.
fn asked_at(room: &Rc<RefCell<Room>>, index: usize) -> Option<u64> {
    room.borrow().opens[index].stopped
}

#[test]
fn a_person_who_is_still_speaking_when_the_tail_is_over_is_waited_for_a_moment() {
    let (mut mic, id, room) = adapter();
    let levels = speaking_in(1000, 1500);
    run(&mut mic, &room, 0, 1100, &levels);
    mic.stop(id);
    run(&mut mic, &room, 1100, 1400, &levels);
    assert_eq!(asked_for_last_words_at(&room), None, "the least of the tail is over, and the person is still speaking");
    run(&mut mic, &room, 1400, 2500, &levels);
    let at = asked_for_last_words_at(&room).expect("it was asked in the end");
    assert!((1600..=1800).contains(&at), "a moment after the last of the speech: {at}");
}

#[test]
fn a_person_who_goes_on_speaking_is_waited_for_no_longer_than_the_most() {
    let (mut mic, id, room) = adapter();
    // Speech that does not end, and swings as speech does.
    let levels = |t: u64| Some(if (t / 60).is_multiple_of(2) { 0.5 } else { 0.2 });
    run(&mut mic, &room, 0, 2000, &levels);
    mic.stop(id);
    run(&mut mic, &room, 2000, 2600, &levels);
    assert_eq!(asked_for_last_words_at(&room), None, "a person who is speaking is waited for");
    run(&mut mic, &room, 2600, 3000, &levels);
    assert_eq!(asked_for_last_words_at(&room), Some(2700), "and the most that is waited is 700 milliseconds");
}

#[test]
fn a_quiet_room_and_a_click_do_not_make_the_tail_longer() {
    let (mut mic, id, room) = adapter();
    let levels = |t: u64| Some(if t == 1500 { 0.9 } else { 0.03 });
    run(&mut mic, &room, 0, 1400, &levels);
    mic.stop(id);
    run(&mut mic, &room, 1400, 2000, &levels);
    assert_eq!(asked_for_last_words_at(&room), Some(1700), "the tail was the least of it, and a click that fell in it did not lengthen it");
}

#[test]
fn a_noise_that_went_on_for_long_does_not_make_the_tail_longer() {
    let (mut mic, id, room) = adapter();
    let levels = |t: u64| Some(if t >= 500 { 0.3 } else { 0.03 });
    run(&mut mic, &room, 0, 4000, &levels);
    mic.stop(id);
    run(&mut mic, &room, 4000, 4600, &levels);
    assert_eq!(asked_for_last_words_at(&room), Some(4300), "a fan is the room, and nobody waits for it");
}

#[test]
fn a_microphone_that_gave_no_levels_lately_is_not_waited_for() {
    let (mut mic, id, room) = adapter();
    let levels = |t: u64| if t > 1500 { None } else { Some(if t >= 1000 { 0.4 } else { 0.03 }) };
    run(&mut mic, &room, 0, 2500, &levels);
    mic.stop(id);
    run(&mut mic, &room, 2500, 3000, &levels);
    assert_eq!(asked_for_last_words_at(&room), Some(2800), "nothing is known of what the microphone hears, and the tail is the ordinary one");
}

#[test]
fn a_person_who_is_heard_again_after_levels_that_never_came_is_waited_for_as_any_is() {
    let (mut mic, id, room) = adapter();
    let levels = |t: u64| {
        if (1560..2940).contains(&t) {
            None
        } else {
            Some(if (1000..=1500).contains(&t) || (3000..=3500).contains(&t) { 0.4 } else { 0.03 })
        }
    };
    run(&mut mic, &room, 0, 3300, &levels);
    mic.stop(id);
    run(&mut mic, &room, 3300, 4200, &levels);
    let at = asked_for_last_words_at(&room).expect("it was asked in the end");
    assert!((3650..=3900).contains(&at), "the speech that came after the hole is waited for, and the plain tail would have ended at 3600: {at}");
}

/// Words that the recognizer of the microphone shows, which the adapter takes in at its next look.
fn shows(room: &Rc<RefCell<Room>>, words: &str) {
    room.borrow().opens[0].sink.unbounded_send(Heard::Words(words.into())).ok();
}

#[test]
fn a_talk_that_has_stood_still_in_its_words_and_its_sound_is_asked_for_its_last_words_the_moment_it_is_asked_to_stop() {
    let (mut mic, id, room) = adapter();
    let levels = speaking_in(300, 1000);
    run(&mut mic, &room, 0, 1100, &levels);
    shows(&room, PRIVET);
    run(&mut mic, &room, 1100, 3000, &levels);
    assert_eq!(asked_for_last_words_at(&room), None, "nobody has asked it to stop");
    mic.stop(id);
    assert_eq!(asked_for_last_words_at(&room), Some(3000), "no tail is waited out: no word is on its way");
    mic.stop(id);
    run(&mut mic, &room, 3000, 3600, &levels);
    assert_eq!(room.borrow().opens[0].stops, 1, "and it is asked once");
}

// Only 1350 ms of stable words and room tone can omit the ordinary live tail.
#[test]
fn only_a_stable_conversational_phrase_can_skip_the_extra_tail() {
    for (last, expected) in [(1100, Some(3000)), (1500, Some(3000)), (1700, None)] {
        let (mut mic, id, room) = adapter();
        let levels = speaking_in(300, 1000);
        run(&mut mic, &room, 0, last, &levels);
        shows(&room, PRIVET);
        run(&mut mic, &room, last, 3000, &levels);
        mic.stop_question(id);
        assert_eq!(asked_for_last_words_at(&room), expected);
    }
}

#[test]
fn a_talk_whose_words_moved_a_moment_ago_keeps_its_tail() {
    let (mut mic, id, room) = adapter();
    let levels = speaking_in(300, 1000);
    run(&mut mic, &room, 0, 1100, &levels);
    shows(&room, PRIVET);
    run(&mut mic, &room, 1100, 2900, &levels);
    shows(&room, &format!("{PRIVET} {KAK}"));
    run(&mut mic, &room, 2900, 3000, &levels);
    mic.stop(id);
    assert_eq!(asked_for_last_words_at(&room), None, "a word was shown a moment ago, and the end of another may be on its way");
    run(&mut mic, &room, 3000, 3600, &levels);
    assert_eq!(asked_for_last_words_at(&room), Some(3300), "the tail is the plain one, from the ask");
}

#[test]
fn a_talk_in_which_a_voice_was_heard_a_moment_ago_keeps_its_tail_though_its_words_stand_still() {
    let (mut mic, id, room) = adapter();
    // The recognizer shows its words at 1100 and has none of the voice that comes again between 2300 and 2600.
    let levels = |t: u64| Some(if (300..=1000).contains(&t) || (2300..=2600).contains(&t) { 0.4 } else { 0.03 });
    run(&mut mic, &room, 0, 1100, &levels);
    shows(&room, PRIVET);
    run(&mut mic, &room, 1100, 3000, &levels);
    mic.stop(id);
    assert_eq!(asked_for_last_words_at(&room), None, "a voice was heard less than a second ago");
    run(&mut mic, &room, 3000, 3600, &levels);
    assert_eq!(asked_for_last_words_at(&room), Some(3300), "the tail is the plain one, from the ask");
}

#[test]
fn a_microphone_that_gave_no_levels_lately_keeps_its_tail_whatever_its_words_say() {
    let (mut mic, id, room) = adapter();
    let levels = |t: u64| if t > 1500 { None } else { Some(if (300..=1000).contains(&t) { 0.4 } else { 0.03 }) };
    run(&mut mic, &room, 0, 1100, &levels);
    shows(&room, PRIVET);
    run(&mut mic, &room, 1100, 3000, &levels);
    mic.stop(id);
    assert_eq!(asked_for_last_words_at(&room), None, "nothing is known of what the microphone hears");
    run(&mut mic, &room, 3000, 3600, &levels);
    assert_eq!(asked_for_last_words_at(&room), Some(3300), "the plain tail is waited out");
}

#[test]
fn what_one_capture_showed_does_not_settle_the_next_one_that_is_opened() {
    let (mut mic, first, room) = adapter();
    let levels = speaking_in(300, 1000);
    run(&mut mic, &room, 0, 1100, &levels);
    shows(&room, PRIVET);
    run(&mut mic, &room, 1100, 2000, &levels);
    mic.cancel(first);
    let second = CaptureId::new(Call::next(), 2);
    mic.open(second, "ru-RU", false).expect("the next microphone opens");
    run_with(&mut mic, &room, 2000, 3000, &|index, t| levels(t).filter(|_| index == 1));
    mic.stop(second);
    assert_eq!(asked_at(&room, 1), None, "it has shown no word of its own, and nothing that the first showed is in it");
    run_with(&mut mic, &room, 3000, 3600, &|index, t| levels(t).filter(|_| index == 1));
    assert_eq!(asked_at(&room, 1), Some(3300), "the plain tail");
}

#[test]
fn what_the_recognizer_tells_goes_on_in_the_order_that_it_came_and_a_capture_that_said_its_last_is_let_go() {
    let (mut mic, id, room) = adapter();
    let sink = room.borrow().opens[0].sink.clone();
    set(&room, 500);
    for heard in [Heard::Level(0.1), Heard::Words(PRIVET.into()), Heard::Level(0.2), Heard::Said(PRIVET.into()), Heard::Level(0.3)] {
        sink.unbounded_send(heard).ok();
    }
    assert_eq!(
        mic.poll(),
        vec![
            MicEvent::Heard(id, Heard::Level(0.1)),
            MicEvent::Heard(id, Heard::Words(PRIVET.into())),
            MicEvent::Heard(id, Heard::Level(0.2)),
            MicEvent::Heard(id, Heard::Said(PRIVET.into())),
        ],
        "nothing is held back, and nothing that comes after the last words goes"
    );
    assert!(!mic.busy(), "and its microphone is let go of");
}

#[test]
fn a_recognizer_that_is_gone_is_told_as_one_that_ended_without_saying_why() {
    let (mut mic, id, room) = adapter();
    room.borrow_mut().opens.clear();
    assert_eq!(mic.poll(), vec![MicEvent::Heard(id, Heard::Failed(String::new()))]);
    assert!(!mic.busy());
}

// ---- what is told of a person's speech belongs to the capture that it was heard in --------------------------------------------------------------

/// Speech that does not end and swings as speech does in the microphone that was opened first, and a quiet room in every other.
fn speech_in_the_first_only(index: usize, t: u64) -> Option<f32> {
    Some(if index != 0 {
        0.03
    } else if (t / 60).is_multiple_of(2) {
        0.5
    } else {
        0.2
    })
}

#[test]
fn the_speech_in_one_capture_does_not_hold_the_end_of_another_that_is_open_beside_it() {
    let (mut mic, first, room) = adapter();
    let second = CaptureId::new(Call::next(), 2);
    mic.open(second, "ru-RU", false).expect("a second one opens");
    run_with(&mut mic, &room, 0, 1400, &speech_in_the_first_only);
    mic.stop(first);
    mic.stop(second);
    run_with(&mut mic, &room, 1400, 2300, &speech_in_the_first_only);
    assert_eq!(asked_at(&room, 1), Some(1700), "the quiet one was asked for its last words after the plain tail");
    assert_eq!(asked_at(&room, 0), Some(2100), "and the one that was spoken in after the most that is waited");
}

/// A person was speaking in a capture when it ended in the way that `end` says, and the microphone that is opened next is asked to stop at 1400 in a quiet room: the moment that its
/// recognizer was asked for its last words.
fn the_next_one_is_asked_at(end: fn(&mut SenseMic, CaptureId, &Rc<RefCell<Room>>)) -> Option<u64> {
    let (mut mic, first, room) = adapter();
    run_with(&mut mic, &room, 0, 1000, &speech_in_the_first_only);
    end(&mut mic, first, &room);
    let second = CaptureId::new(Call::next(), 2);
    mic.open(second, "ru-RU", false).expect("the next microphone opens");
    run_with(&mut mic, &room, 1000, 1400, &speech_in_the_first_only);
    mic.stop(second);
    run_with(&mut mic, &room, 1400, 2200, &speech_in_the_first_only);
    asked_at(&room, 1)
}

fn end_by_cancel(mic: &mut SenseMic, id: CaptureId, _: &Rc<RefCell<Room>>) {
    mic.cancel(id);
}

fn end_by_loss(mic: &mut SenseMic, id: CaptureId, room: &Rc<RefCell<Room>>) {
    room.borrow_mut().opens[0].gone = true;
    assert_eq!(mic.poll(), vec![MicEvent::Lost(id, gone())], "it is told once, and it is let go of");
}

#[test]
fn a_capture_that_was_cancelled_while_a_person_spoke_holds_nothing_of_the_next_microphone() {
    assert_eq!(the_next_one_is_asked_at(end_by_cancel), Some(1700), "the plain tail: nothing of the speech before it is in the microphone that is opened after");
}

#[test]
fn a_capture_whose_microphone_went_while_a_person_spoke_holds_nothing_of_the_next_microphone() {
    assert_eq!(the_next_one_is_asked_at(end_by_loss), Some(1700), "the plain tail: nothing of the speech before it is in the microphone that is opened after");
}

/// A recognizer that says something at once when it is asked for its last words: a level, and the last words after it.
struct Blurts(Sink);

impl Ear for Blurts {
    fn stop(&self) {
        self.0.unbounded_send(Heard::Level(0.2)).ok();
        self.0.unbounded_send(Heard::Said(PRIVET.into())).ok();
    }

    fn cancel(&self) {}
}

/// Opens a recognizer that has said a level already.
fn blurt(_: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    sink.unbounded_send(Heard::Level(0.1)).ok();
    Ok(Box::new(Blurts(sink)))
}

#[test]
fn what_a_recognizer_says_as_it_is_asked_for_its_last_words_goes_after_what_it_said_before_and_once() {
    let room = Room::new(Clock::new().at(0), Ears::default());
    let mut mic = SenseMic::with_clock(Senses { access: granted, ask: not_asked, listen: blurt }, room_clock);
    let id = CaptureId::new(Call::next(), 1);
    mic.open(id, "ru-RU", false).expect("the microphone opens");
    set(&room, 1000);
    mic.stop(id);
    set(&room, 1300);
    assert_eq!(
        mic.poll(),
        vec![
            MicEvent::Heard(id, Heard::Level(0.1)),
            MicEvent::Heard(id, Heard::Level(0.2)),
            MicEvent::Heard(id, Heard::Said(PRIVET.into())),
        ],
        "what came before the ask, then what came with it, each once and in its order"
    );
    assert!(mic.poll().is_empty(), "and nothing again");
    assert!(!mic.busy());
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

#[test]
fn a_microphone_that_went_from_under_a_capture_is_told_once_and_let_go_of_at_once() {
    let (mut mic, id, room) = adapter();
    set(&room, 500);
    assert!(mic.poll().is_empty(), "a microphone that is where it was says nothing");
    room.borrow_mut().opens[0].gone = true;
    assert_eq!(mic.poll(), vec![MicEvent::Lost(id, gone())]);
    assert!(room.borrow().opens[0].cancelled, "the stream is closed with the loss, and not left to the recognizer to find out");
    assert!(!mic.busy(), "and nothing is waited for any more");
    assert!(mic.poll().is_empty(), "it is told once");
    mic.cancel(id);
    assert_eq!(room.borrow().opens.len(), 1, "no other microphone was opened by the loss, or by what came after it");
}

#[test]
fn what_the_recognizer_said_before_the_microphone_went_is_told_first() {
    let (mut mic, id, room) = adapter();
    room.borrow().opens[0].sink.unbounded_send(Heard::Words("one".into())).expect("the channel is open");
    room.borrow_mut().opens[0].gone = true;
    assert_eq!(mic.poll(), vec![MicEvent::Heard(id, Heard::Words("one".into())), MicEvent::Lost(id, gone())]);
}

#[test]
fn a_recognizer_that_ended_as_the_microphone_went_is_told_as_it_ended_and_not_as_a_loss() {
    let (mut mic, id, room) = adapter();
    room.borrow().opens[0].sink.unbounded_send(Heard::Failed("The recognizer would not go on".into())).expect("the channel is open");
    room.borrow_mut().opens[0].gone = true;
    assert_eq!(mic.poll(), vec![MicEvent::Heard(id, Heard::Failed("The recognizer would not go on".into()))], "what it says of itself is not hidden by what became of the device");
    assert!(!mic.busy());
}

#[test]
fn a_microphone_that_goes_once_the_talk_was_asked_to_stop_is_no_loss_of_what_was_said() {
    let (mut mic, id, room) = adapter();
    set(&room, 1000);
    mic.stop(id);
    room.borrow_mut().opens[0].gone = true;
    set(&room, 1100);
    assert!(mic.poll().is_empty(), "the end of a talk is not a loss: the recognizer has the sound that it took");
    set(&room, 1300);
    assert!(mic.poll().is_empty());
    assert_eq!(room.borrow().opens[0].stops, 1, "and it is asked for its last words as it always is");
    assert!(mic.busy(), "and they are waited for");
}
