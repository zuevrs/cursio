//! The conversation over a talk that goes on where the recognizer ends by itself: the engine (`Turns`), the adapter of the system's microphone (`SenseMic`) and the order of a talk that the system's
//! recognizer is given (`speech::restart`) are the real ones, the person's voice is two phrases that are made in memory (`speech::synthetic`), and what stands where the system's recognizer stands
//! is a script that says only what it was really given. Nothing is opened, heard or waited for: time is the test's, and no microphone, recognizer, leave or account of this computer is asked.
//!
//! This is where a phrase that is lost at the pause between two shows in what the Thread is sent. A recognizer that is a script of the words (`capture`) cannot say whether a word that begins as the
//! recognizer ends was ever taken, and the order of a talk that the key still holds when its recognizer is over (`held`) is the conversation's own, which opens another microphone for the rest.
//! What the system's recognizer really does at a pause, and how long after it says so, is for a tester to find on a real Mac: nothing here says it.

use super::super::*;
use super::fixtures::*;
use crate::speech::synthetic::{self, FIRST, Run, SECOND, Source, Ways, loud, phrase_ms};
use crate::speech::{Access, Ear, Heard, Settings, Sink, heard_of};
use crate::voice::Senses;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// From the call that opens a microphone to the first sound that it takes: the microphone coming up.
const COMES_UP: u64 = 120;
/// Where the first phrase begins, and how long the person waits after it before the second.
const FIRST_AT: u64 = 300;
const WAIT: u64 = 800;

/// One microphone that was opened, and what became of it.
struct Open {
    run: Rc<RefCell<Run>>,
    sink: Sink,
    /// The talk told its last words, or why there are none.
    over: Arc<AtomicBool>,
    /// When the recognizer was asked for its last words.
    stopped: Option<u64>,
    cancelled: bool,
}

/// The room: the time in it, what is said in it, and the microphones that were opened in it.
struct Room {
    now: u64,
    source: Source,
    ways: Ways,
    opens: Vec<Open>,
}

thread_local! {
    /// The room of the test that runs on this thread: the system's way to listen is a function, and it finds the room here.
    static ROOM: RefCell<Option<Rc<RefCell<Room>>>> = const { RefCell::new(None) };
}

fn room() -> Rc<RefCell<Room>> {
    ROOM.with(|room| room.borrow().clone()).expect("a room")
}

/// The microphone as the conversation holds it: to stop it, or to let go of it.
struct Mouth {
    room: Rc<RefCell<Room>>,
    at: usize,
}

impl Mouth {
    fn run(&self) -> Rc<RefCell<Run>> {
        self.room.borrow().opens[self.at].run.clone()
    }
}

impl Ear for Mouth {
    fn stop(&self) {
        {
            let mut room = self.room.borrow_mut();
            let now = room.now;
            room.opens[self.at].stopped.get_or_insert(now);
        }
        self.run().borrow_mut().stop();
    }

    fn cancel(&self) {
        self.room.borrow_mut().opens[self.at].cancelled = true;
        self.run().borrow_mut().cancel();
    }
}

/// The system's way to listen, as a conversation is given it: a talk over the script of a recognizer, whose microphone takes the sound of the room.
fn listen(_: &Settings, sink: Sink) -> Result<Box<dyn Ear>, String> {
    let room = room();
    let (source, ways, now) = {
        let room = room.borrow();
        (room.source.clone(), room.ways, room.now)
    };
    let over = Arc::new(AtomicBool::new(false));
    let ended = over.clone();
    let told = sink.clone();
    let run = Run::begin(source, ways, now, now + COMES_UP, move |said| {
        let heard = heard_of(said);
        if matches!(heard, Heard::Said(_) | Heard::Failed(_)) {
            ended.store(true, Ordering::SeqCst);
        }
        told.unbounded_send(heard).ok();
    })?;
    let at = {
        let mut inside = room.borrow_mut();
        inside.opens.push(Open { run: Rc::new(RefCell::new(run)), sink, over, stopped: None, cancelled: false });
        inside.opens.len() - 1
    };
    Ok(Box::new(Mouth { room, at }))
}

fn granted() -> Access {
    Access::Ready
}

fn not_asked(_: Sink) {}

/// A conversation over the room, and a person who does what the test says.
struct Stage {
    turns: Turns,
    room: Rc<RefCell<Room>>,
    clock: Clock,
    now: u64,
    /// What went to the Thread, in order.
    sent: Vec<Submission>,
}

impl Stage {
    fn new(config: Config, source: Source, ways: Ways) -> Stage {
        let clock = Clock::new();
        let room = Rc::new(RefCell::new(Room { now: 0, source, ways, opens: Vec::new() }));
        ROOM.with(|slot| *slot.borrow_mut() = Some(room.clone()));
        synthetic::set_clock(0);
        let senses = Senses { access: granted, ask: not_asked, listen };
        let voice = Rc::new(RefCell::new(VoiceState::default()));
        let mut turns = Turns::new(Box::new(SenseMic::with_clock(senses, synthetic::clock)), Box::new(FakeVoice(voice)));
        turns.start(binding(Agent::Claude), config, open_look(Agent::Claude), clock.at(0)).expect("the conversation begins");
        Stage { turns, room, clock, now: 0, sent: Vec::new() }
    }

    /// A conversation by the key, in Russian.
    fn by_key(source: Source) -> Stage {
        Stage::new(Config { language: "ru-RU".into(), ..Config::default() }, source, Ways::default())
    }

    /// A conversation that was begun hands-free, which listens from its first moment.
    fn hands_free(source: Source) -> Stage {
        let mut stage = Stage::new(Config { language: "ru-RU".into(), hands_free: true, ..Config::default() }, source, Ways::default());
        let at = stage.at(0);
        stage.turns.listen(at);
        stage
    }

    fn at(&self, ms: u64) -> Instant {
        self.clock.at(ms)
    }

    /// Time goes on to `ms`: the room moves ten milliseconds at a time, each open microphone takes the sound of it and its recognizer says what it has, and the window looks at the conversation
    /// every hundred, as its beat does.
    fn run_to(&mut self, ms: u64) {
        while self.now < ms {
            self.now += 10;
            synthetic::set_clock(self.now);
            let runs: Vec<(Rc<RefCell<Run>>, Sink)> = {
                let mut room = self.room.borrow_mut();
                room.now = self.now;
                room.opens.iter().filter(|open| !open.cancelled).map(|open| (open.run.clone(), open.sink.clone())).collect()
            };
            for (run, sink) in runs {
                run.borrow_mut().to(self.now, |tick, block| {
                    // About fifteen times a second, as the tap of a real microphone hands it on: loud where a person speaks, and as a live room is where nobody does.
                    if tick % 60 == 0 {
                        sink.unbounded_send(Heard::Level(if loud(block) { 0.4 } else { 0.03 })).ok();
                    }
                });
            }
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

    fn end(&mut self, ms: u64) {
        self.run_to(ms);
        let at = self.at(ms);
        self.turns.end(at);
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

    /// Whether every microphone that was opened is shut: its talk said its last, or it was let go of.
    fn all_shut(&self) -> bool {
        self.room.borrow().opens.iter().all(|open| open.cancelled || open.over.load(Ordering::SeqCst))
    }

    /// What each recognizer request of the `index`th microphone was given.
    fn requests(&self, index: usize) -> Vec<synthetic::Seen> {
        let run = self.room.borrow().opens[index].run.clone();
        let seen = run.borrow().callbacks.requests();
        seen
    }
}

/// A room in which `FIRST` is said, and `WAIT` milliseconds after it ends, `SECOND`: the room, where the first ends and where the second does.
fn two_phrases() -> (Source, u64, u64) {
    let first_end = FIRST_AT + phrase_ms(FIRST);
    let second_at = first_end + WAIT;
    let second_end = second_at + phrase_ms(SECOND);
    (Source::saying(&[(FIRST_AT, FIRST), (second_at, SECOND)], second_end + 12_000), first_end, second_end)
}

fn both() -> String {
    format!("{FIRST} {SECOND}")
}

// ---- a talk by the key, over a pause that the recognizer ends its request at ------------------------------------------------------------------

#[test]
fn two_phrases_said_over_a_pause_under_a_key_that_is_held_go_as_one_message_by_one_microphone() {
    let (source, _, second_end) = two_phrases();
    let mut stage = Stage::by_key(source);
    stage.key_down(0);
    // The first phrase is over at 1300; the recognizer ends its request at 2000 and says its words in full at 2400, while the second phrase is being said.
    stage.run_to(3000);
    assert_eq!(stage.snapshot().phase, Phase::Listening, "the key is down: it still listens");
    assert_eq!(stage.opened(), 1, "over the microphone that it began with: the recognizer's end at the pause is no end of the talk");
    assert_eq!(stage.requests(0).len(), 2, "and the talk went on over a request of its own");
    let words = stage.snapshot().words;
    assert!(words.starts_with(FIRST), "the words so far are the first phrase and what has been said of the second: `{words}`");
    stage.key_up(second_end + 300);
    stage.run_to(second_end + 6000);
    assert_eq!(stage.texts(), vec![both()], "the whole of the talk is one message, and the first word of the second phrase is in it");
    assert!(stage.all_shut(), "the microphone is not left open behind the talk");
    assert_eq!(stage.requests(0).iter().filter(|request| request.ended_audio).count(), 1, "the recognizer was asked for its last words once, of the request that was running");
}

#[test]
fn a_word_that_begins_while_the_recognizer_has_ended_and_not_said_so_is_in_the_message_when_the_key_is_let_go_just_after() {
    let (source, first_end, _) = two_phrases();
    let mut stage = Stage::by_key(source);
    stage.key_down(0);
    // `then` begins at 2100, between the end of the request and its words in full, and the key is let go of a moment after.
    stage.key_up(first_end + WAIT + 100);
    stage.run_to(first_end + 6000);
    let sent = stage.texts();
    assert_eq!(sent.len(), 1, "one message: {sent:?}");
    assert!(sent[0].starts_with(&format!("{FIRST} then")), "the word that was begun before the key was let go of is not lost: {sent:?}");
    assert!(both().starts_with(&sent[0]), "what is sent is the words of the talk in the order that they were said, and none of them twice: {sent:?}");
    assert!(stage.all_shut());
}

#[test]
fn a_call_that_is_ended_over_the_second_phrase_sends_nothing_and_leaves_no_microphone_open() {
    let (source, _, _) = two_phrases();
    let mut stage = Stage::by_key(source);
    stage.key_down(0);
    stage.end(2900);
    stage.run_to(9000);
    assert!(stage.texts().is_empty(), "a call that is over sends nothing, not even the first phrase that was said in full");
    assert!(stage.all_shut());
    assert!(stage.room.borrow().opens[0].stopped.is_none(), "the recognizer was not asked for last words that nobody waits for");
    let requests = stage.requests(0);
    assert!(requests.last().is_some_and(|request| request.cancelled), "the request that was running was let go of");
    let given = requests.iter().map(|request| request.given.len()).sum::<usize>();
    stage.run_to(12_000);
    assert_eq!(stage.requests(0).iter().map(|request| request.given.len()).sum::<usize>(), given, "and no sound is given to it after");
}

// ---- a conversation that was begun hands-free ---------------------------------------------------------------------------------------------------

#[test]
fn a_hands_free_call_hears_two_phrases_over_a_pause_as_one_message_by_one_microphone() {
    // The second phrase begins less than a second after the first, which the conversation takes for no end of what is said, and a request of the recognizer ends in the pause.
    let first_end = 700 + phrase_ms(FIRST);
    let second_at = first_end + WAIT;
    let source = Source::saying(&[(700, FIRST), (second_at, SECOND)], second_at + phrase_ms(SECOND) + 15_000);
    let mut stage = Stage::hands_free(source);
    stage.run_to(20_000);
    assert_eq!(stage.texts(), vec![both()], "the two phrases are one message, and the first word of the second is in it");
    assert_eq!(stage.opened(), 1, "by the one microphone that the call opened: the end of a request at the pause did not end the talk");
    assert!(stage.all_shut());
}

// ---- a recognizer that says none of its words as its last after the quiet that the conversation waits through -----------------------------------

/// A conversation that was begun hands-free over a recognizer that never ends a request by itself and, told that no more sound comes after `unsaid` milliseconds of quiet, says none of the words that
/// it showed as its last: what a real Mac was seen to do at the stop of a phrase in a call, and the stand-in for the cause that the talk is built against.
fn hands_free_over_a_quiet_that_says_none(source: Source, unsaid: u64) -> Stage {
    hands_free_over(source, Ways { pause: 600_000, patience: 600_000, unsaid_after: unsaid, ..Ways::default() })
}

/// A conversation that was begun hands-free over a recognizer that is as `ways` say.
fn hands_free_over(source: Source, ways: Ways) -> Stage {
    // These replay scenarios need enough quiet to make the recognizer return an empty final.
    let mut stage = Stage::new(Config { language: "ru-RU".into(), ..long_grace_config() }, source, ways);
    let at = stage.at(0);
    stage.turns.listen(at);
    stage
}

#[test]
fn a_hands_free_phrase_goes_when_the_recognizer_says_none_as_its_last_after_the_quiet_that_the_call_waits_through() {
    // The phrase is over at 1700. The grace of the call (two seconds from the last words, the pause that ends the phrase inside it) and the tail of the microphone make more than the second and a half of
    // quiet that this recognizer needs to say none of its words, before the recognizer is asked for its last words.
    let source = Source::saying(&[(700, FIRST)], 700 + phrase_ms(FIRST) + 15_000);
    let mut stage = hands_free_over_a_quiet_that_says_none(source, 1500);
    stage.run_to(20_000);
    assert_eq!(stage.texts(), vec![FIRST.to_string()], "the phrase is what was said in full by the request that heard it again, and it goes once");
    let requests = stage.requests(0);
    assert_eq!(requests.len(), 2, "one request that showed the words as they were said, and one that heard them again");
    assert!(requests.iter().all(|request| request.ended_audio), "both were told that no more comes");
    assert!(stage.all_shut(), "the microphone is not left open behind the call");
}

#[test]
fn the_first_word_after_a_long_wait_goes_with_the_phrase_when_the_words_are_heard_again_at_the_stop() {
    // Twelve seconds go by before the first word, and more than the recognizer takes for the end of everything go by after the last: what is given to hear again is the words and a moment around them.
    let source = Source::saying(&[(12_000, FIRST)], 12_000 + phrase_ms(FIRST) + 15_000);
    let mut stage = hands_free_over_a_quiet_that_says_none(source, 1500);
    stage.run_to(30_000);
    assert_eq!(stage.texts(), vec![FIRST.to_string()], "every word of it, the first among them");
    assert!(stage.all_shut());
}

#[test]
fn words_that_the_recognizer_says_none_of_when_they_are_heard_again_are_kept_for_the_person_and_never_sent() {
    let source = Source::saying(&[(700, FIRST)], 700 + phrase_ms(FIRST) + 15_000);
    // Even the moment of quiet that the words are given to be heard again is more than it takes.
    let mut stage = hands_free_over_a_quiet_that_says_none(source, 100);
    stage.run_to(12_000);
    assert!(stage.texts().is_empty(), "words that were only shown are not sent as if they were said in full: {:?}", stage.texts());
    let kept = stage.snapshot().kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((FIRST.to_string(), KeptWhy::Partial)), "they are the person's to take in hand, with their beginning");
    assert_eq!(stage.requests(0).len(), 2, "they were heard once more, and never a third time");
}

#[test]
fn a_phrase_with_a_pause_inside_it_said_after_a_wait_of_twenty_seven_seconds_goes_once_and_whole() {
    // The call that lost the beginning of a phrase on a real Mac: the person waits twenty-seven seconds, says a phrase with a pause inside it that the call takes for no end of it, and the call waits
    // through the pause and the grace before it asks the recognizer for its last words.
    let second_at = 27_000 + phrase_ms(FIRST) + 900;
    let end = second_at + phrase_ms(SECOND);
    let source = Source::saying(&[(27_000, FIRST), (second_at, SECOND)], end + 15_000);
    let room = source.clone();
    let mut stage = hands_free_over_a_quiet_that_says_none(source, 1500);
    stage.run_to(end + 12_000);
    assert_eq!(stage.texts(), vec![both()], "every word of it goes, the first among them, and it goes once");
    let requests = stage.requests(0);
    assert_eq!(requests.len(), 2, "one request that showed the words as they were said, and one that heard them again");
    let places: Vec<usize> = requests[1].given.iter().map(|block| room.position(block).expect("a block of the room")).collect();
    assert!((0..room.len()).filter(|&at| loud(&room.block(at))).all(|at| places.contains(&at)), "every block of a person's sound was given to the request that heard it again, the pause among them");
    assert!(places[0] as u64 * synthetic::BLOCK_MS >= 22_000, "and none of the first twenty-two seconds of the wait");
    assert!(stage.all_shut(), "the microphone is not left open behind the call");
}

#[test]
fn a_phrase_whose_first_words_what_is_heard_again_at_the_stop_misses_is_kept_for_the_person_and_none_of_it_is_sent() {
    // A recognizer that, given sound all at once, makes nothing of its first second: what it says of the phrase lacks its first words, which is less than was said, and it is never sent.
    let source = Source::saying(&[(300, FIRST)], 300 + phrase_ms(FIRST) + 15_000);
    let mut stage = hands_free_over(source, Ways { pause: 600_000, patience: 600_000, unsaid_after: 1500, deaf_first: 1000, ..Ways::default() });
    stage.run_to(12_000);
    assert!(stage.texts().is_empty(), "less than was said is not sent as if it were all of it: {:?}", stage.texts());
    let kept = stage.snapshot().kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((FIRST.to_string(), KeptWhy::Partial)), "the words as they were shown, with their beginning, are the person's to take in hand");
    assert_eq!(stage.requests(0).len(), 2, "they were heard once more, and never a third time");
}

// ---- a phrase that the recognizer shows late, and says none of as its last --------------------------------------------------------------------

/// The call that a real Mac gave an empty last words on, in the stand-in's numbers: a phrase with a pause inside it said from ten seconds in, shown nine tenths of a second after the words were
/// said, by a recognizer that never ends a request by itself and says none of its words as its last when what it is given ends in a quiet of a second or more. The conversation waits through
/// more than two seconds of quiet before it asks the recognizer for its last words. The room, and where the phrase ends.
fn slow_showing(timed_words: bool, shows_before_none: bool) -> (Stage, u64) {
    let second_at = 10_000 + phrase_ms(FIRST) + 900;
    let end = second_at + phrase_ms(SECOND);
    let source = Source::saying(&[(10_000, FIRST), (second_at, SECOND)], end + 15_000);
    let ways = Ways { pause: 600_000, patience: 600_000, partial: 900, unsaid_after: 1000, timed_words, shows_before_none, ..Ways::default() };
    (hands_free_over(source, ways), end)
}

#[test]
fn a_phrase_shown_late_with_the_times_of_its_words_goes_once_and_whole_when_the_recognizer_says_none_as_its_last() {
    let (mut stage, end) = slow_showing(true, false);
    stage.run_to(end + 12_000);
    assert_eq!(stage.texts(), vec![both()], "every word of it goes, the first among them and the ones after the pause, and it goes once");
    assert_eq!(stage.requests(0).len(), 2, "one request that showed the words as they were said, and one that heard them again, and never a third");
    assert!(stage.all_shut(), "the microphone is not left open behind the call");
}

#[test]
fn the_same_phrase_shown_late_with_no_times_is_kept_for_the_person_and_none_of_it_is_sent_where_the_quiet_is_too_long() {
    let (mut stage, end) = slow_showing(false, false);
    stage.run_to(end + 12_000);
    assert!(stage.texts().is_empty(), "nothing is said in full, and words that were only shown are not sent: {:?}", stage.texts());
    let kept = stage.snapshot().kept.map(|kept| (kept.text, kept.why));
    assert_eq!(kept, Some((both(), KeptWhy::Partial)), "they are the person's to take in hand, with their beginning");
    assert_eq!(stage.requests(0).len(), 2, "they were heard once more, and never a third time");
}

#[test]
fn a_phrase_that_the_hearing_at_the_stop_showed_whole_and_said_none_as_its_last_is_kept_for_the_person_and_none_of_it_is_sent() {
    // Mended to the new fact: the words that the hearing at the stop showed as results of its own, the very words that the live request showed, used to go as its last. Two results that agree are no
    // last words: the call sends nothing of them by itself, they are kept whole for the person, who takes them in hand and sends them themselves.
    let (mut stage, end) = slow_showing(false, true);
    stage.run_to(end + 12_000);
    assert!(stage.texts().is_empty(), "nothing is said in full, and no result that was only shown is sent: {:?}", stage.texts());
    let snapshot = stage.snapshot();
    assert_eq!(snapshot.kept.as_ref().map(|kept| (kept.text.clone(), kept.why.clone())), Some((both(), KeptWhy::Partial)), "all of the words, with their beginning, are the person's");
    assert!(!snapshot.kept_ways.resend, "they are not offered to be sent as they are");
    assert!(snapshot.can_edit(), "they are offered to be taken in hand");
    assert_eq!(stage.requests(0).len(), 2, "heard once more, and never a third time");
}
