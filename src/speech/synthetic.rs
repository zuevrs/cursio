#![cfg(any(test, feature = "offscreen"))]

//! Two phrases made in memory, and a recognizer that is a script of its own over them: what a talk that goes on over a recognizer that ends by itself (`restart`) is tried with, with no microphone
//! opened, no system recognizer asked, and nothing heard, played or waited for.
//!
//! A room is a stretch of sound at 16 kHz, in blocks of twenty milliseconds as a microphone hands it on, in which a person says words at the moments that a test names. A word is a tone at a pitch of
//! its own, and the recognizer says the word that has that pitch. What it says is read off the sound that it was really given, so a stretch of sound that is lost on the way is a word that is not
//! said, and a stretch that is given to it twice is a word that is said twice. It ends a request where the person pauses and says its words in full a little later, and it hears nothing of what is
//! given to a request that has ended: that is how `restart` takes the system's recognizer to be, and whether the system's is so on a real Mac is the one thing that nothing here can say. It can also be
//! one that, told that no more sound comes after a long quiet, says none of the words that it showed (`Ways::unsaid_after`): what a real Mac did in a call, and the stand-in for the cause of it that
//! the talk is built against; and one that, given sound all at once, misses its first moments (`Ways::deaf_first`): the stand-in for the beginning of a phrase that a real Mac was seen to lose at the
//! stop; one that shows the words as it goes with the times that it places them at in what it was given (`Ways::timed_words`); and one that shows its words as a result of its own before it says none
//! as its last (`Ways::shows_before_none`): each as the system may or may not be. Which cause the system has is not known from here either.
//! Time is the test's: the room moves a block at a time when it is told to, and nothing here reads the program's clock or waits.

use super::restart::{Answer, Recognizer, Shared, Told};
use std::cell::Cell;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a block of sound lasts, in milliseconds: about what a microphone hands on at a time.
pub const BLOCK_MS: u64 = 20;
const RATE: usize = 16_000;
const BLOCK: usize = RATE / 1000 * BLOCK_MS as usize;
/// How long a word lasts, and how still it is between the words of a phrase.
const WORD_MS: u64 = 280;
const BETWEEN_MS: u64 = 80;
/// How loud a word is, and how long it takes to come up and to die away, so that no word begins or ends with a click.
const TONE: f32 = 0.5;
const RAMP: usize = RATE / 100;
/// The loudness (root mean square) from which a block has a person in it, and from which it is all tone: the blocks at the two ends of a word are the first and not the second.
const LOUD: f32 = 0.05;
const STEADY: f32 = 0.33;
/// How many blocks of stillness end a word that was being heard, and how many blocks of steady tone make a word out: what is heard of a word for less is no word.
const MOST_QUIET: u32 = 3;
const LEAST_STEADY: u32 = 8;
/// What the system says of a request that heard no speech.
const NO_SPEECH: &str = "no speech detected";

/// The words that a person can say in a room, and the pitch in hertz of the tone that each is.
const WORDS: [(&str, f32); 8] =
    [("check", 220.0), ("the", 262.0), ("build", 330.0), ("then", 392.0), ("open", 440.0), ("board", 494.0), ("and", 587.0), ("stop", 659.0)];

/// The first of two phrases, and the second, as the recognizer says them.
pub const FIRST: &str = "check the build";
pub const SECOND: &str = "then open the board";

/// How long a phrase takes to say, in milliseconds.
pub fn phrase_ms(phrase: &str) -> u64 {
    let words = phrase.split_whitespace().count() as u64;
    (words * (WORD_MS + BETWEEN_MS)).saturating_sub(BETWEEN_MS)
}

/// A block of sound: samples between -1 and 1. A clone is the same sound, and costs no more than a count.
pub type Block = Arc<[f32]>;

fn rms(block: &[f32]) -> f32 {
    (block.iter().map(|sample| sample * sample).sum::<f32>() / block.len().max(1) as f32).sqrt()
}

/// Whether a block has a person's sound in it.
pub fn loud(block: &[f32]) -> bool {
    rms(block) >= LOUD
}

/// How many times the sound of a block crosses zero: a tone of `f` hertz does so about `f / 25` times in twenty milliseconds.
fn crossings(block: &[f32]) -> u32 {
    block.windows(2).filter(|pair| (pair[0] >= 0.0) != (pair[1] >= 0.0)).count() as u32
}

/// The sound of a room from its first moment on, where people say what a test says and it is still where they do not.
#[derive(Clone)]
pub struct Source {
    blocks: Arc<Vec<Block>>,
}

impl Source {
    /// A room in which each of `says` is said from its moment (milliseconds from the first of the room), word after word, and which lasts for `length` milliseconds.
    pub fn saying(says: &[(u64, &str)], length: u64) -> Source {
        let mut samples = vec![0.0f32; length.div_ceil(BLOCK_MS) as usize * BLOCK];
        for &(from, phrase) in says {
            let mut at = from;
            for word in phrase.split_whitespace() {
                let pitch = WORDS.iter().find(|(known, _)| *known == word).map(|&(_, pitch)| pitch).unwrap_or_else(|| panic!("`{word}` is no word of the room"));
                tone(&mut samples, at, pitch);
                at += WORD_MS + BETWEEN_MS;
            }
        }
        Source { blocks: Arc::new(samples.chunks(BLOCK).map(Block::from).collect()) }
    }

    /// The `index`th block of the room: stillness where the room has run out.
    pub fn block(&self, index: usize) -> Block {
        self.blocks.get(index).cloned().unwrap_or_else(|| Block::from(vec![0.0; BLOCK]))
    }

    /// How many blocks the room has.
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Where in the room a block lies, told by the very sound of it: none for one that is not the room's own.
    pub fn position(&self, block: &Block) -> Option<usize> {
        self.blocks.iter().position(|own| Arc::ptr_eq(own, block))
    }
}

/// A tone of `pitch` hertz for as long as a word lasts, written into `samples` from `from` milliseconds on.
fn tone(samples: &mut [f32], from: u64, pitch: f32) {
    let begin = from as usize * RATE / 1000;
    let length = WORD_MS as usize * RATE / 1000;
    for n in 0..length {
        let Some(sample) = samples.get_mut(begin + n) else { break };
        let ramp = (n.min(length - 1 - n) as f32 / RAMP as f32).min(1.0);
        *sample = TONE * ramp * (std::f32::consts::TAU * pitch * n as f32 / RATE as f32).sin();
    }
}

/// How the recognizer behaves, in milliseconds: the numbers are of one that is neither quick nor slow, and a test that is about one of them sets it.
#[derive(Clone, Copy, Debug)]
pub struct Ways {
    /// How much sound with nobody in it ends a request that has had words: the pause.
    pub pause: u64,
    /// From the end of its input to its words in full.
    pub lag: u64,
    /// From the end of a word to the words so far that have it.
    pub partial: u64,
    /// From being told that no more sound comes to its last words.
    pub end_lag: u64,
    /// How much sound with nobody in it a request listens to before it gives up with the failure that says so.
    pub patience: u64,
    /// How much sound with nobody in it at the end of what a request was given makes it say none as its last when it is told that no more comes, though it showed words as it went: a recognizer
    /// that takes the quiet for the end of everything and has nothing of what came before it. None for a recognizer that does not (0), which is how the others are.
    pub unsaid_after: u64,
    /// How much of the sound at the beginning of what a request that was begun closed (`Recognizer::begin_closed`) is given it makes nothing of: a recognizer that is given sound all at once and
    /// misses its first moments, which is how the first words of a phrase were seen to be lost at the stop. None for a recognizer that does not (0), which is how the others are.
    pub deaf_first: u64,
    /// The words that a request shows as it goes come with where it places them in what it was given, the beginning of the first and the end of the last (`Answer::Timed`): a system that times its
    /// words as it hears them. Not for a recognizer that does not (false), which is how the others are.
    pub timed_words: bool,
    /// A request that says none as its last for the quiet at the end of what it was given (`unsaid_after`) shows the words that it made out as a result of its own just before, closed or not: a
    /// recognizer that finishes with an empty last after its words were results. Not for a recognizer that does not (false), which is how the others are.
    pub shows_before_none: bool,
    /// A request that ends by itself at a pause, where the person has stopped speaking, says none of the words that it showed as its last: a recognizer whose last words are lost where it takes the
    /// quiet after them for the end of everything. Not for a recognizer that does not (false), which is how the others are, and never for the one that hears sound again at the stop.
    pub unsaid_at_pause: bool,
}

impl Default for Ways {
    fn default() -> Self {
        Ways { pause: 700, lag: 400, partial: 150, end_lag: 500, patience: 5000, unsaid_after: 0, deaf_first: 0, timed_words: false, shows_before_none: false, unsaid_at_pause: false }
    }
}

/// What one request was given, for a test to read.
#[derive(Clone)]
pub struct Seen {
    /// The number of the request in its talk: the epoch that its answers carry back.
    pub epoch: u64,
    /// The sound that it took, in the order that it was given.
    pub given: Vec<Block>,
    /// How many blocks were given to it after its input had ended, which it did not hear.
    pub dropped: usize,
    pub cancelled: bool,
    /// It was told that no more sound comes.
    pub ended_audio: bool,
}

/// A word that is being heard: how many blocks of it were steady, and how often they crossed zero.
struct Hearing {
    steady: u32,
    crossings: u32,
    /// Where the first block of it begins, in the sound that this request was given.
    begins: u64,
}

struct Request {
    seen: Seen,
    /// The words that it made out, each with where it ends in the sound that this request was given.
    words: Vec<(&'static str, u64)>,
    /// Where the first of them begins in that sound.
    begins: Option<u64>,
    hearing: Option<Hearing>,
    /// How many blocks in a row had nobody in them.
    quiet: u32,
    /// Where the last block that had somebody in it ends, in the sound that this request was given.
    loud_until: u64,
    /// Its input has ended: it takes no more sound.
    closed: bool,
    /// It shows the words that it makes out as it goes. One that was begun to hear sound again at the stop (`Recognizer::begin_closed`) does not.
    partials: bool,
    /// It makes nothing of the sound that ends by this moment of what it was given, in milliseconds (`Ways::deaf_first`).
    deaf_until: u64,
}

impl Request {
    fn said(&self) -> String {
        self.words.iter().map(|(text, _)| *text).collect::<Vec<_>>().join(" ")
    }

    /// How far into its sound its words reach.
    fn reach(&self) -> Option<Duration> {
        self.words.last().map(|&(_, end)| Duration::from_millis(end))
    }

    /// What it shows as it goes: its words, with where it places them where it times them.
    fn shown(&self, timed: bool) -> Answer {
        match (timed, self.begins, self.reach()) {
            (true, Some(begins), Some(ends)) => Answer::Timed { text: self.said(), begins: Duration::from_millis(begins), ends },
            _ => Answer::Words(self.said()),
        }
    }

    /// The word that was being heard is over. It is a word if enough of it was steady, and the pitch that it crossed zero at says which; where it is one this says so.
    fn finish_word(&mut self) -> bool {
        let Some(hearing) = self.hearing.take() else { return false };
        if hearing.steady < LEAST_STEADY {
            return false;
        }
        let pitch = hearing.crossings as f32 / (2.0 * hearing.steady as f32 * BLOCK_MS as f32 / 1000.0);
        let (text, _) = WORDS.iter().copied().min_by(|a, b| (a.1 - pitch).abs().total_cmp(&(b.1 - pitch).abs())).expect("the room has words");
        self.begins.get_or_insert(hearing.begins);
        self.words.push((text, self.loud_until));
        true
    }
}

struct Inner {
    /// What time it is for the recognizer, in milliseconds: what its answers are due by.
    now: u64,
    ways: Ways,
    /// What `allowed` says.
    leave: Result<(), String>,
    /// Why a request cannot be begun, where it cannot.
    refuse: Option<String>,
    requests: Vec<Request>,
    /// The answers that are not given yet: when each is due, the epoch of its request and the answer.
    due: Vec<(u64, u64, Answer)>,
}

impl Inner {
    fn begin(&mut self, epoch: u64) -> Result<usize, String> {
        if let Some(why) = &self.refuse {
            return Err(why.clone());
        }
        let seen = Seen { epoch, given: Vec::new(), dropped: 0, cancelled: false, ended_audio: false };
        self.requests.push(Request { seen, words: Vec::new(), begins: None, hearing: None, quiet: 0, loud_until: 0, closed: false, partials: true, deaf_until: 0 });
        Ok(self.requests.len() - 1)
    }

    /// A request that is given all of `sounds` at once, told that no more comes, and that shows no words as it goes.
    fn begin_closed(&mut self, epoch: u64, sounds: &[Block]) -> Result<usize, String> {
        let at = self.begin(epoch)?;
        self.requests[at].partials = false;
        self.requests[at].deaf_until = self.ways.deaf_first;
        for sound in sounds {
            self.append(at, sound);
        }
        self.end_audio(at);
        Ok(at)
    }

    fn append(&mut self, at: usize, block: &Block) {
        let (now, ways) = (self.now, self.ways);
        let request = &mut self.requests[at];
        if request.closed {
            request.seen.dropped += 1;
            return;
        }
        request.seen.given.push(block.clone());
        let end = request.seen.given.len() as u64 * BLOCK_MS;
        let level = if end <= request.deaf_until { 0.0 } else { rms(block) };
        let mut made_out = false;
        if level >= LOUD {
            request.quiet = 0;
            request.loud_until = end;
            let hearing = request.hearing.get_or_insert(Hearing { steady: 0, crossings: 0, begins: end - BLOCK_MS });
            if level >= STEADY {
                hearing.steady += 1;
                hearing.crossings += crossings(block);
            }
        } else {
            request.quiet += 1;
            if request.quiet >= MOST_QUIET {
                made_out = request.finish_word();
            }
        }
        if made_out && request.partials {
            self.due.push((now + ways.partial, request.seen.epoch, request.shown(ways.timed_words)));
        }
        if request.hearing.is_some() {
            return;
        }
        // Where the person pauses after words, the request ends and says them in full; where nobody has said a word for long, it gives up.
        if !request.words.is_empty() && end - request.loud_until >= ways.pause {
            request.closed = true;
            let answer = if ways.unsaid_at_pause && request.partials {
                Answer::Final { text: String::new(), covered: None }
            } else {
                Answer::Final { text: request.said(), covered: request.reach() }
            };
            self.due.push((now + ways.lag, request.seen.epoch, answer));
        } else if request.words.is_empty() && end >= ways.patience {
            request.closed = true;
            self.due.push((now + ways.lag, request.seen.epoch, Answer::Failed { why: NO_SPEECH.to_string(), again: true }));
        }
    }

    fn end_audio(&mut self, at: usize) {
        let (now, ways) = (self.now, self.ways);
        let request = &mut self.requests[at];
        request.seen.ended_audio = true;
        if request.closed {
            return;
        }
        request.finish_word();
        request.closed = true;
        let quiet_at_the_end = request.seen.given.len() as u64 * BLOCK_MS - request.loud_until;
        let answer = if request.words.is_empty() {
            Answer::Failed { why: NO_SPEECH.to_string(), again: true }
        } else if ways.unsaid_after > 0 && quiet_at_the_end >= ways.unsaid_after {
            if ways.shows_before_none {
                self.due.push((now + ways.end_lag, request.seen.epoch, request.shown(false)));
            }
            Answer::Final { text: String::new(), covered: None }
        } else {
            Answer::Final { text: request.said(), covered: request.reach() }
        };
        self.due.push((now + ways.end_lag, request.seen.epoch, answer));
    }

    fn cancel(&mut self, at: usize) {
        let request = &mut self.requests[at];
        request.seen.cancelled = true;
        request.closed = true;
        let epoch = request.seen.epoch;
        self.due.retain(|(_, of, _)| *of != epoch);
    }
}

fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The recognizer, as a talk (`restart::Shared`) is given it.
pub struct Scripted {
    inner: Arc<Mutex<Inner>>,
}

/// What the system does on its own side of the recognizer: its clock, the answers that come due on it, and what it was given. A test holds this and the talk holds `Scripted`.
#[derive(Clone)]
pub struct Callbacks {
    inner: Arc<Mutex<Inner>>,
}

impl Scripted {
    pub fn new(ways: Ways) -> (Scripted, Callbacks) {
        let inner = Arc::new(Mutex::new(Inner { now: 0, ways, leave: Ok(()), refuse: None, requests: Vec::new(), due: Vec::new() }));
        (Scripted { inner: inner.clone() }, Callbacks { inner })
    }
}

impl Recognizer for Scripted {
    type Sound = Block;
    type Request = usize;

    fn begin(&mut self, epoch: u64) -> Result<usize, String> {
        locked(&self.inner).begin(epoch)
    }

    fn append(&mut self, request: &usize, sound: &Block) {
        locked(&self.inner).append(*request, sound);
    }

    fn end_audio(&mut self, request: &usize) {
        locked(&self.inner).end_audio(*request);
    }

    fn cancel(&mut self, request: &usize) {
        locked(&self.inner).cancel(*request);
    }

    fn allowed(&self) -> Result<(), String> {
        locked(&self.inner).leave.clone()
    }

    fn begin_closed(&mut self, epoch: u64, sounds: &[Block]) -> Result<usize, String> {
        locked(&self.inner).begin_closed(epoch, sounds)
    }

    /// A request that ended by itself (a pause, or a room that nobody spoke in) and was not told that no more sound comes: it is over, and its answer is on its way.
    fn is_over(&self, request: &usize) -> bool {
        let inner = locked(&self.inner);
        let request = &inner.requests[*request];
        request.closed && !request.seen.ended_audio
    }
}

impl Callbacks {
    /// It is now `now` milliseconds for the recognizer.
    pub fn at(&self, now: u64) {
        locked(&self.inner).now = now;
    }

    /// The answers that have come due by now, with the epoch of the request that each is of, in the order that they fall due, and no more of them.
    pub fn due(&self) -> Vec<(u64, Answer)> {
        let mut inner = locked(&self.inner);
        let now = inner.now;
        let (mut ready, later): (Vec<_>, Vec<_>) = std::mem::take(&mut inner.due).into_iter().partition(|(when, ..)| *when <= now);
        inner.due = later;
        ready.sort_by_key(|(when, ..)| *when);
        ready.into_iter().map(|(_, epoch, answer)| (epoch, answer)).collect()
    }

    /// What the leave to listen is from now on: where it is none, a request that ends by itself is not begun again.
    pub fn leave(&self, allowed: Result<(), String>) {
        locked(&self.inner).leave = allowed;
    }

    /// From now on no request can be begun, for this reason.
    pub fn refuse(&self, why: &str) {
        locked(&self.inner).refuse = Some(why.to_string());
    }

    /// What each request that was begun has been given, oldest first.
    pub fn requests(&self) -> Vec<Seen> {
        locked(&self.inner).requests.iter().map(|request| request.seen.clone()).collect()
    }
}

thread_local! {
    static START: Instant = Instant::now();
    static NOW: Cell<u64> = const { Cell::new(0) };
}

/// What time it is in the room of the test that runs on this thread: the clock that a talk is given (`restart::Shared::with_clock`), which goes on only when `set_clock` says.
pub fn clock() -> Instant {
    START.with(|start| *start + Duration::from_millis(NOW.get()))
}

pub fn set_clock(ms: u64) {
    NOW.set(ms);
}

/// A talk over the recognizer, with a microphone that takes the sound of a room as time goes on in it.
pub struct Run {
    pub talk: Arc<Shared<Scripted>>,
    pub callbacks: Callbacks,
    source: Source,
    /// How far the room has gone, in milliseconds.
    done: u64,
    /// The first block of the room that the microphone takes.
    first: usize,
    /// The microphone takes sound.
    open: bool,
}

impl Run {
    /// A talk begun at `at` milliseconds whose microphone takes the sound of the room from `takes_from` on, and whose words go to `tell`. Where the first request cannot begin, why in words.
    pub fn begin(source: Source, ways: Ways, at: u64, takes_from: u64, tell: impl Fn(Told) + Send + Sync + 'static) -> Result<Run, String> {
        set_clock(at);
        let (recognizer, callbacks) = Scripted::new(ways);
        callbacks.at(at);
        let talk = Arc::new(Shared::with_clock(recognizer, tell, clock));
        talk.with(|talk| talk.start(clock()))?;
        Ok(Run { talk, callbacks, source, done: at, first: takes_from.div_ceil(BLOCK_MS) as usize, open: true })
    }

    /// Time goes on in the room to `to` milliseconds, a block at a time: the microphone hands the block that ended to the talk (and to `each`, with the moment, as the tap of a real one hands its level
    /// on), and the answers that fell due are given as the system gives them.
    pub fn to(&mut self, to: u64, mut each: impl FnMut(u64, &Block)) {
        loop {
            let tick = (self.done / BLOCK_MS + 1) * BLOCK_MS;
            if tick > to {
                break;
            }
            self.done = tick;
            set_clock(tick);
            self.callbacks.at(tick);
            let index = (tick / BLOCK_MS - 1) as usize;
            if self.open && index >= self.first {
                let block = self.source.block(index);
                each(tick, &block);
                self.talk.sound(block, Duration::from_millis(BLOCK_MS));
            }
            for (epoch, answer) in self.callbacks.due() {
                self.talk.answer(epoch, answer);
            }
        }
        set_clock(to);
        self.callbacks.at(to);
    }

    /// The microphone is closed and the talk is asked for its last words.
    pub fn stop(&mut self) {
        self.open = false;
        self.talk.stop();
    }

    /// The talk is let go of.
    pub fn cancel(&mut self) {
        self.open = false;
        self.talk.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A talk over a room, and what it told, in the order that it told it.
    struct Bench {
        run: Run,
        told: Arc<Mutex<Vec<Told>>>,
        source: Source,
    }

    impl Bench {
        fn open(source: Source, ways: Ways) -> Bench {
            let told = Arc::new(Mutex::new(Vec::new()));
            let record = told.clone();
            let run = Run::begin(source.clone(), ways, 0, 0, move |said| locked(&record).push(said)).expect("the first request begins");
            Bench { run, told, source }
        }

        fn to(&mut self, ms: u64) {
            self.run.to(ms, |_, _| {});
        }

        fn told(&self) -> Vec<Told> {
            locked(&self.told).clone()
        }

        /// Where in the room each block that a request was given lies.
        fn places(&self) -> Vec<Vec<usize>> {
            self.run
                .callbacks
                .requests()
                .iter()
                .map(|request| request.given.iter().map(|block| self.source.position(block).expect("a block of the room")).collect())
                .collect()
        }
    }

    const FIRST_AT: u64 = 300;

    /// A room in which `FIRST` is said and, `gap` milliseconds after it ends, `SECOND`: the room, where the first ends and where the second does.
    fn two_phrases(gap: u64) -> (Source, u64, u64) {
        let first_end = FIRST_AT + phrase_ms(FIRST);
        let second_at = first_end + gap;
        let second_end = second_at + phrase_ms(SECOND);
        (Source::saying(&[(FIRST_AT, FIRST), (second_at, SECOND)], second_end + 8000), first_end, second_end)
    }

    fn both() -> String {
        format!("{FIRST} {SECOND}")
    }

    /// The blocks of a room that have a person's sound in them.
    fn loud_places(source: &Source) -> Vec<usize> {
        (0..source.len()).filter(|&at| loud(&source.block(at))).collect()
    }

    /// What a talk would hear that begins its next request when the one before it says it is over, with the sound that comes from then on and nothing of what came before: what the words of a room come to
    /// without `restart`. It is here to show that a room can tell the two apart.
    fn heard_without_what_is_held(source: &Source, ways: Ways, stop_at: u64) -> String {
        let (mut recognizer, callbacks) = Scripted::new(ways);
        let mut request = recognizer.begin(1).expect("a request");
        let (mut said, mut epoch) = (Vec::new(), 1);
        let mut stopped = false;
        for tick in (BLOCK_MS..=stop_at + 5000).step_by(BLOCK_MS as usize) {
            callbacks.at(tick);
            if tick <= stop_at {
                recognizer.append(&request, &source.block((tick / BLOCK_MS - 1) as usize));
            } else if !stopped {
                recognizer.end_audio(&request);
                stopped = true;
            }
            for (_, answer) in callbacks.due() {
                if let Answer::Final { text, .. } = answer {
                    said.push(text);
                    if !stopped {
                        epoch += 1;
                        request = recognizer.begin(epoch).expect("the next request");
                    }
                }
            }
        }
        said.join(" ")
    }

    #[test]
    fn each_word_of_the_room_is_said_by_its_own_pitch_and_nobody_in_a_room_is_given_up_on() {
        let all = "check the build then open the board and stop";
        let source = Source::saying(&[(100, all)], 100 + phrase_ms(all) + 1000);
        let mut bench = Bench::open(source, Ways::default());
        bench.to(100 + phrase_ms(all) + 100);
        bench.run.stop();
        bench.to(100 + phrase_ms(all) + 1500);
        assert_eq!(bench.told().last(), Some(&Told::Said(all.to_string())), "every pitch is its own word, and the words come as they were said");
        // A room where nobody speaks is given up on after its patience: the request is begun again and nothing is told.
        let mut quiet = Bench::open(Source::saying(&[], 20_000), Ways::default());
        quiet.to(5600);
        assert_eq!(quiet.run.callbacks.requests().len(), 2, "the request that heard nobody was begun again");
        assert!(quiet.told().is_empty(), "and that is no word and no end");
    }

    #[test]
    fn two_phrases_over_a_pause_are_said_whole_over_two_requests_with_every_sound_of_a_person_given_to_one() {
        let (source, first_end, second_end) = two_phrases(800);
        let mut bench = Bench::open(source.clone(), Ways::default());
        bench.to(second_end + 300);
        bench.run.stop();
        bench.to(second_end + 3000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(both())), "the talk's last words are the two phrases");
        assert_eq!(told.iter().filter(|said| matches!(said, Told::Said(_) | Told::Failed(_))).count(), 1, "and are told once, at the end");
        // The words so far only ever grow by what was said next, and never say a word twice.
        let mut before = String::new();
        for said in &told {
            if let Told::Words(words) = said {
                assert!(words.starts_with(&before) && words.len() > before.len(), "`{words}` after `{before}`");
                before.clone_from(words);
            }
        }
        assert_eq!(before, both(), "the second phrase is heard from its first word on");

        let places = bench.places();
        assert_eq!(places.len(), 2, "the recognizer ended one request by itself, and the talk began the next");
        assert_eq!(bench.run.talk.with(|talk| talk.begun()), 2, "the talk counts the requests that it began");
        for blocks in &places {
            assert!(blocks.windows(2).all(|pair| pair[1] == pair[0] + 1), "a request is given sound in the order that it came, with none skipped and none twice");
        }
        assert_eq!(places[1][0] as u64, first_end / BLOCK_MS, "the second request begins where the words of the first end, and not later");
        for at in loud_places(&source) {
            let given = places.iter().filter(|blocks| blocks.contains(&at)).count();
            assert_eq!(given, 1, "block {at} of a person's sound was given to {given} requests");
        }
        let first = &bench.run.callbacks.requests()[0];
        assert!(first.dropped > 0, "the first request ended by itself and did not hear what was given to it after: that is what was held");
    }

    #[test]
    fn what_a_talk_without_what_is_held_hears_loses_the_first_word_that_the_second_phrase_begins_with() {
        let (source, _, second_end) = two_phrases(800);
        let heard = heard_without_what_is_held(&source, Ways::default(), second_end + 300);
        assert_eq!(heard, format!("{FIRST} open the board"), "`then` was said while the request had ended and the next had not begun");
        let mut bench = Bench::open(source, Ways::default());
        bench.to(second_end + 300);
        bench.run.stop();
        bench.to(second_end + 3000);
        assert_eq!(bench.told().last(), Some(&Told::Said(both())), "the talk that holds it has the word");
    }

    #[test]
    fn a_final_that_comes_early_or_late_costs_no_word_and_gives_none_twice() {
        for lag in [50, 400, 900, 1500] {
            let (source, _, second_end) = two_phrases(800);
            let mut bench = Bench::open(source.clone(), Ways { lag, ..Ways::default() });
            bench.to(second_end + 300);
            bench.run.stop();
            bench.to(second_end + 4000);
            assert_eq!(bench.told().last(), Some(&Told::Said(both())), "the final of the first request came {lag} ms after it ended its input");
            let places = bench.places();
            for at in loud_places(&source) {
                let given = places.iter().filter(|blocks| blocks.contains(&at)).count();
                assert_eq!(given, 1, "lag {lag}: block {at} of a person's sound was given to {given} requests");
            }
        }
    }

    #[test]
    fn a_stop_in_the_middle_of_the_second_phrase_gives_the_words_that_were_said_and_begins_no_request() {
        let (source, first_end, _) = two_phrases(800);
        let mut bench = Bench::open(source, Ways::default());
        // `then` and `open` are said by now, `the` has hardly begun: what is heard of a word for so short a time is no word.
        bench.to(first_end + 800 + 2 * (WORD_MS + BETWEEN_MS) + 100);
        bench.run.stop();
        bench.to(first_end + 6000);
        assert_eq!(bench.told().last(), Some(&Told::Said(format!("{FIRST} then open"))));
        assert_eq!(bench.run.callbacks.requests().len(), 2, "no request was begun for the last words");
        assert!(bench.run.callbacks.requests()[1].ended_audio, "the request that was running was told that no more sound comes");
    }

    #[test]
    fn a_leave_that_is_taken_back_between_the_phrases_ends_the_talk_with_the_first_and_gives_the_recognizer_no_more() {
        let (source, first_end, second_end) = two_phrases(800);
        let mut bench = Bench::open(source, Ways::default());
        bench.to(first_end + 200);
        bench.run.callbacks.leave(Err("speech recognition is off".to_string()));
        bench.to(first_end + 2000);
        assert_eq!(bench.told().last(), Some(&Told::Said(FIRST.to_string())), "the words that were said in full are the talk's, and nothing is begun without a leave");
        let (told, given) = (bench.told().len(), bench.run.callbacks.requests().iter().map(|request| request.given.len()).sum::<usize>());
        bench.to(second_end + 3000);
        let after = bench.run.callbacks.requests();
        assert_eq!(after.len(), 1, "no request was begun again");
        assert_eq!(after.iter().map(|request| request.given.len()).sum::<usize>(), given, "and the sound that came after was given to none");
        assert_eq!(bench.told().len(), told, "the talk is over: nothing is told after its last words");
    }

    #[test]
    fn a_cancel_in_the_middle_of_the_second_phrase_tells_nothing_and_gives_the_recognizer_no_more() {
        let (source, first_end, second_end) = two_phrases(800);
        let mut bench = Bench::open(source, Ways::default());
        bench.to(first_end + 1200);
        bench.run.cancel();
        let (told, given) = (bench.told().len(), bench.run.callbacks.requests().iter().map(|request| request.given.len()).sum::<usize>());
        bench.to(second_end + 3000);
        let requests = bench.run.callbacks.requests();
        assert!(requests.last().is_some_and(|request| request.cancelled), "the request that was running was let go of");
        assert_eq!(bench.told().len(), told, "nothing is told of a talk that was let go of, not even what it had said in full");
        assert!(bench.told().iter().all(|said| !matches!(said, Told::Said(_) | Told::Failed(_))));
        assert_eq!(requests.iter().map(|request| request.given.len()).sum::<usize>(), given, "and none of the sound that came after is given to a request");
    }

    #[test]
    fn a_request_that_cannot_be_begun_again_ends_the_talk_with_the_words_that_were_said() {
        let (source, first_end, _) = two_phrases(800);
        let mut bench = Bench::open(source, Ways::default());
        bench.to(first_end + 200);
        bench.run.callbacks.refuse("the recognizer is busy");
        bench.to(first_end + 2000);
        assert_eq!(bench.told().last(), Some(&Told::Said(FIRST.to_string())));
        assert_eq!(bench.run.callbacks.requests().len(), 1);
    }

    /// A room in which `FIRST` is said from `at` on and nobody speaks for `after` milliseconds more, and a recognizer that never ends a request by itself and says none of its words as its last when it
    /// is told that no more comes after `unsaid` milliseconds of quiet (none, for 0): where the phrase ends, and the talk.
    fn a_long_quiet(at: u64, after: u64, unsaid: u64) -> (Bench, u64) {
        let end = at + phrase_ms(FIRST);
        let source = Source::saying(&[(at, FIRST)], end + after + 10_000);
        let ways = Ways { pause: 600_000, patience: 600_000, unsaid_after: unsaid, ..Ways::default() };
        (Bench::open(source, ways), end)
    }

    #[test]
    fn a_recognizer_that_says_none_of_its_words_after_a_long_quiet_says_them_when_they_are_heard_again_at_the_stop() {
        let (mut bench, end) = a_long_quiet(FIRST_AT, 4000, 1500);
        // The conversation waits four seconds after the last word before it asks for the last words.
        bench.to(end + 4000);
        assert_eq!(bench.told().last(), Some(&Told::Words(FIRST.to_string())), "the words were shown as they were said, and are not the last words");
        bench.run.stop();
        bench.to(end + 8000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(FIRST.to_string())), "the phrase is the talk's last words: {told:?}");
        assert_eq!(told.iter().filter(|said| matches!(said, Told::Said(_) | Told::Failed(_))).count(), 1, "and they are told once");
        let seen = bench.run.callbacks.requests();
        assert_eq!(seen.len(), 2, "the words were heard once more, by a request of its own");
        assert!(seen[0].ended_audio && seen[1].ended_audio, "and each was told that no more comes");
        let places = bench.places();
        let quiet_after = (*places[1].last().expect("it was given sound") as u64 + 1) * BLOCK_MS - end;
        assert!(quiet_after < 1500, "it was given less quiet after the last word than the recognizer takes for the end of everything: {quiet_after} ms");
        for at in loud_places(&bench.source) {
            assert!(places[1].contains(&at), "block {at} of a person's sound was not given to the request that heard it again");
        }
    }

    #[test]
    fn the_first_word_said_after_a_long_wait_is_in_the_words_heard_again_and_the_wait_is_not() {
        let (mut bench, end) = a_long_quiet(12_000, 4000, 1500);
        bench.to(end + 4000);
        bench.run.stop();
        bench.to(end + 8000);
        assert_eq!(bench.told().last(), Some(&Told::Said(FIRST.to_string())), "the first word is in the last words");
        let places = bench.places();
        assert_eq!(places.len(), 2);
        assert!(places[0].len() > 800, "the first request was given all of the wait");
        // Mended to the new fact: the stretch begins a reach of four seconds before the moment that the first words were shown, and no longer a moment before the first sound of them, so it is more than
        // it was and a good deal less than the twelve seconds of the wait.
        assert!(places[1].len() < 300, "and the one that heard the words again was given the few seconds before them that the reach is, and not the wait: {} blocks", places[1].len());
        for at in loud_places(&bench.source) {
            assert!(places[1].contains(&at), "block {at} of a person's sound was not given to the request that heard it again");
        }
    }

    #[test]
    fn a_recognizer_that_says_its_last_words_after_a_long_quiet_is_not_asked_again() {
        let (mut bench, end) = a_long_quiet(FIRST_AT, 4000, 0);
        bench.to(end + 4000);
        bench.run.stop();
        bench.to(end + 8000);
        assert_eq!(bench.told().last(), Some(&Told::Said(FIRST.to_string())));
        assert_eq!(bench.run.callbacks.requests().len(), 1, "a request that says its last words is the last");
    }

    #[test]
    fn a_phrase_with_a_pause_inside_it_said_after_a_wait_of_twenty_seven_seconds_is_said_whole_when_it_is_heard_again() {
        // The call that lost the beginning of a phrase: the person waits twenty-seven seconds and says a phrase with a pause of two seconds inside it, and the call waits three seconds more.
        let second_at = 27_000 + phrase_ms(FIRST) + 2000;
        let end = second_at + phrase_ms(SECOND);
        let source = Source::saying(&[(27_000, FIRST), (second_at, SECOND)], end + 10_000);
        let ways = Ways { pause: 600_000, patience: 600_000, unsaid_after: 1500, ..Ways::default() };
        let mut bench = Bench::open(source, ways);
        bench.to(end + 3200);
        bench.run.stop();
        bench.to(end + 8000);
        assert_eq!(bench.told().last(), Some(&Told::Said(both())), "every word of it, the first among them, and the words after the pause");
        let places = bench.places();
        assert_eq!(places.len(), 2);
        assert!(places[0].len() > 1300, "the first request was given all of the wait");
        assert!(places[1].len() < 500, "and the one that heard the words again was given the few seconds around them: {} blocks", places[1].len());
        for at in loud_places(&bench.source) {
            assert!(places[1].contains(&at), "block {at} of a person's sound was not given to the request that heard it again, the pause among them");
        }
        let begins = places[1][0] as u64 * BLOCK_MS;
        assert!(begins >= 27_000 - 5000, "none of the first twenty-two seconds of the wait is given: it begins at {begins} ms");
    }

    #[test]
    fn a_recognizer_that_misses_the_first_moments_of_what_it_is_given_at_once_says_less_than_was_shown_and_none_of_it_is_the_talks_words() {
        // The words begin at 300 milliseconds, so what is heard again at the stop is given them from the first block of the talk, and that recognizer makes nothing of its first second.
        let end = FIRST_AT + phrase_ms(FIRST);
        let source = Source::saying(&[(FIRST_AT, FIRST)], end + 14_000);
        let ways = Ways { pause: 600_000, patience: 600_000, unsaid_after: 1500, deaf_first: 1000, ..Ways::default() };
        let mut bench = Bench::open(source, ways);
        bench.to(end + 4000);
        assert_eq!(bench.told().last(), Some(&Told::Words(FIRST.to_string())), "the words were shown, with their beginning");
        bench.run.stop();
        bench.to(end + 8000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(String::new())), "what it says lacks the first words: nothing is said in full, and the talk ends with none: {told:?}");
        assert!(told.iter().all(|said| !matches!(said, Told::Said(words) if !words.is_empty())), "and no part of the phrase is sent");
        assert_eq!(bench.run.callbacks.requests().len(), 2, "it was heard once more, and never a third time");
    }

    #[test]
    fn the_same_recognizer_says_every_word_when_what_is_heard_again_begins_in_the_quiet_before_them() {
        // The words begin twelve seconds in, so the stretch begins four seconds before them, and what the recognizer makes nothing of is the first second of that quiet.
        let end = 12_000 + phrase_ms(FIRST);
        let source = Source::saying(&[(12_000, FIRST)], end + 14_000);
        let ways = Ways { pause: 600_000, patience: 600_000, unsaid_after: 1500, deaf_first: 1000, ..Ways::default() };
        let mut bench = Bench::open(source, ways);
        bench.to(end + 4000);
        bench.run.stop();
        bench.to(end + 8000);
        assert_eq!(bench.told().last(), Some(&Told::Said(FIRST.to_string())));
    }

    /// The call that a real Mac gave an empty last words on, in the stand-in's numbers: both phrases of the room said from ten seconds in, with the pause of 800 ms between them, and shown `lag`
    /// milliseconds after the words were said, by a recognizer that never ends a request by itself and says none of its words as its last when what it was given ends in a quiet of a second or more
    /// (`shows_before_none`: after it showed them as a result of its own). Where the phrases end, and the talk.
    fn a_slow_showing(lag: u64, timed: bool, shows_before_none: bool) -> (Bench, u64) {
        let second_at = 10_000 + phrase_ms(FIRST) + 800;
        let end = second_at + phrase_ms(SECOND);
        let source = Source::saying(&[(10_000, FIRST), (second_at, SECOND)], end + 12_000);
        let ways = Ways { pause: 600_000, patience: 600_000, partial: lag, unsaid_after: 1000, timed_words: timed, shows_before_none, ..Ways::default() };
        (Bench::open(source, ways), end)
    }

    /// How much quiet the request that heard again at the stop was given after the last word, and before the first, in milliseconds.
    fn quiet_around(bench: &Bench, end: u64, begins: u64) -> (u64, u64) {
        let places = bench.places();
        let (first, last) = (places[1][0] as u64 * BLOCK_MS, (*places[1].last().expect("it was given sound") as u64 + 1) * BLOCK_MS);
        (begins.saturating_sub(first), last.saturating_sub(end))
    }

    #[test]
    fn words_shown_nine_tenths_of_a_second_late_with_times_are_said_whole_at_the_stop_over_a_quiet_that_is_less_than_a_second() {
        let (mut bench, end) = a_slow_showing(900, true, false);
        // The call waits three and a half seconds after the last word before it asks for the last words.
        bench.to(end + 3500);
        assert_eq!(bench.told().last(), Some(&Told::Words(both())), "the words were shown as they were said, and are not the last words");
        bench.run.stop();
        bench.to(end + 9000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(both())), "every word of it, the first among them, and the ones after the pause: {told:?}");
        assert_eq!(told.iter().filter(|said| matches!(said, Told::Said(_) | Told::Failed(_))).count(), 1, "told once");
        assert_eq!(bench.run.callbacks.requests().len(), 2, "heard once more, and never a third time");
        let (before, after) = quiet_around(&bench, end, 10_000);
        assert!(after < 1000, "the quiet after the last word that it was given is less than what the recognizer takes for the end of everything: {after} ms");
        assert!(before <= 2200, "and the quiet before the first is the one that the times tell, not the four seconds that the showing of the first would: {before} ms");
        let places = bench.places();
        for at in loud_places(&bench.source) {
            assert!(places[1].contains(&at), "block {at} of a person's sound was not given to the request that heard it again, the pause among them");
        }
    }

    #[test]
    fn the_same_words_shown_with_no_times_are_kept_for_the_person_and_none_of_them_is_sent_where_the_quiet_is_too_long() {
        let (mut bench, end) = a_slow_showing(900, false, false);
        bench.to(end + 3500);
        bench.run.stop();
        bench.to(end + 9000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(String::new())), "nothing is said in full: the talk ends with none, and what was shown is the person's: {told:?}");
        assert!(told.contains(&Told::Words(both())), "the words that were shown are still the ones that were told as they came");
        assert!(told.iter().all(|said| !matches!(said, Told::Said(words) if !words.is_empty())), "and no part of the phrase is sent");
        assert_eq!(bench.run.callbacks.requests().len(), 2, "it was heard once more, and never a third time");
        let (_, after) = quiet_around(&bench, end, 10_000);
        assert!(after >= 1000, "that is the quiet that the stand-in makes nothing of: {after} ms");
    }

    #[test]
    fn a_hearing_at_the_stop_that_showed_all_the_words_and_says_none_as_its_last_says_none_and_the_words_are_the_persons() {
        // Mended to the new fact: the words that a hearing showed as results of its own, all of them the words that the live request showed, were its last where it said none. Two results that agree are
        // two results, and neither is a last: the talk ends with none, and not one word of the phrase is sent.
        let (mut bench, end) = a_slow_showing(900, false, true);
        bench.to(end + 3500);
        bench.run.stop();
        bench.to(end + 9000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(String::new())), "what it showed as results is no last words: {told:?}");
        assert!(told.contains(&Told::Words(both())), "and the words as the live request showed them are the ones that were told, the person's to take in hand");
        assert!(told.iter().all(|said| !matches!(said, Told::Said(words) if !words.is_empty())), "no part of the phrase is sent");
        assert_eq!(told.iter().filter(|said| matches!(said, Told::Said(_) | Told::Failed(_))).count(), 1, "told once");
        assert_eq!(bench.run.callbacks.requests().len(), 2, "heard once more, and never a third time");
    }

    #[test]
    fn a_hearing_at_the_stop_that_showed_less_than_the_words_and_says_none_as_its_last_gives_none_of_them() {
        // The words begin at 300 ms, so what is heard again is given them from the first block of the talk, and the recognizer makes nothing of its first second: it shows the end of the phrase as a result
        // of its own and says none as its last.
        let end = FIRST_AT + phrase_ms(FIRST);
        let source = Source::saying(&[(FIRST_AT, FIRST)], end + 14_000);
        let ways = Ways { pause: 600_000, patience: 600_000, unsaid_after: 100, deaf_first: 1000, shows_before_none: true, ..Ways::default() };
        let mut bench = Bench::open(source, ways);
        bench.to(end + 4000);
        assert_eq!(bench.told().last(), Some(&Told::Words(FIRST.to_string())), "the words were shown, with their beginning");
        bench.run.stop();
        bench.to(end + 8000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(String::new())), "what it showed lacks the first words: nothing is said in full: {told:?}");
        assert!(told.iter().all(|said| !matches!(said, Told::Said(words) if !words.is_empty())), "and no part of the phrase is sent");
    }

    /// What a person who says two phrases and goes quiet between them is owed, whatever the recognizer does at the pause: the two phrases are the last words, so that the first word of the second is
    /// not lost and no word of the first is said twice, they are told once, and they are never told as none.
    fn both_phrases_once(bench: &Bench, what: &str) {
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Said(both())), "{what}: the last words are the two phrases, with the first word of the second: {told:?}");
        assert_eq!(told.iter().filter(|said| matches!(said, Told::Said(_) | Told::Failed(_))).count(), 1, "{what}: told once");
    }

    /// Where both phrases cannot be had as the last words, nothing is sent of one alone: the talk ends once with none, and the words as they were shown, both phrases, are the person's to take in hand.
    fn both_phrases_or_a_whole_draft(bench: &Bench, what: &str) {
        let told = bench.told();
        let ends: Vec<&Told> = told.iter().filter(|said| matches!(said, Told::Said(_) | Told::Failed(_))).collect();
        assert_eq!(ends.len(), 1, "{what}: told once: {told:?}");
        if ends[0] == &Told::Said(both()) {
            return;
        }
        assert_eq!(ends[0], &Told::Said(String::new()), "{what}: neither both phrases nor a draft: {told:?}");
        let draft = told.iter().rev().find_map(|said| if let Told::Words(words) = said { Some(words.clone()) } else { None });
        assert_eq!(draft, Some(both()), "{what}: the draft that is left for the person has both phrases: {told:?}");
    }

    #[test]
    fn a_long_pause_after_words_whose_last_is_lost_costs_neither_phrase_nor_the_first_word_of_the_second() {
        // The recognizer shows the first phrase as it goes and says none of it as its last at the pause, and it says none of it again when it is given it over the quiet that came after.
        let ways = Ways { unsaid_at_pause: true, ..Ways::default() };
        for gap in [800, 3000, 6000, 12_000, 31_000] {
            for after in [300, 3000] {
                let (source, _, second_end) = two_phrases(gap);
                let mut bench = Bench::open(source, ways);
                bench.to(second_end + after);
                bench.run.stop();
                bench.to(second_end + after + 9000);
                both_phrases_once(&bench, &format!("a pause of {gap} ms, stopped {after} ms after the second phrase"));
            }
        }
    }

    #[test]
    fn the_first_phrase_whose_last_words_are_lost_at_the_pause_is_heard_alone_once_and_the_second_goes_on_from_it() {
        let (source, first_end, second_end) = two_phrases(6000);
        let mut bench = Bench::open(source.clone(), Ways { unsaid_at_pause: true, ..Ways::default() });
        bench.to(second_end + 300);
        bench.run.stop();
        bench.to(second_end + 9000);
        both_phrases_once(&bench, "a pause of six seconds");
        // The talk's words so far only grow by what was said next: nothing is taken back, and nothing is said twice.
        let mut before = String::new();
        for said in bench.told() {
            if let Told::Words(words) = said {
                assert!(words.starts_with(&before) && words.len() > before.len(), "`{words}` after `{before}`");
                before = words;
            }
        }
        assert_eq!(before, both());
        // The first request and the one that heard it again ended by themselves and said none of it; the third heard the words alone and was told that no more comes.
        let seen = bench.run.callbacks.requests();
        assert!(!seen[0].ended_audio && !seen[1].ended_audio && seen[2].ended_audio, "the words were heard once more by a request of their own");
        // The talk goes on from where that request's words end: the requests after it are given none of the first phrase, and the second phrase once, from its first word.
        let places = bench.places();
        assert_eq!(places[3][0] as u64, first_end / BLOCK_MS, "the request that goes on begins where the words that were said in full end, and not later");
        for at in loud_places(&source) {
            let later = places[3..].iter().filter(|blocks| blocks.contains(&at)).count();
            let wanted = if (at as u64) * BLOCK_MS < first_end { 0 } else { 1 };
            assert_eq!(later, wanted, "block {at} of a person's sound was given to {later} of the requests that go on, and wanted {wanted}");
        }
    }

    #[test]
    fn ends_that_the_recognizer_tells_late_after_a_long_pause_cost_no_first_word_and_repeat_none() {
        // The end of a request, said by its last words or by the failure that says that nobody spoke, comes a second, two and three late: what is said while it is on its way is held, and is heard.
        for lag in [1000, 2000, 3000] {
            for gap in (500..=14_000).step_by(250) {
                for after in [300, 9000] {
                    let (source, _, second_end) = two_phrases(gap);
                    let mut bench = Bench::open(source, Ways { lag, ..Ways::default() });
                    bench.to(second_end + after);
                    bench.run.stop();
                    bench.to(second_end + after + 12_000);
                    both_phrases_once(&bench, &format!("ends told {lag} ms late, a pause of {gap} ms, stopped {after} ms after the second phrase"));
                }
            }
        }
    }

    #[test]
    fn a_lost_last_that_is_told_late_costs_no_first_word_where_the_room_was_quiet_as_long_as_the_recognizer_waits() {
        // The recognizer loses the last words at every pause and tells that a request is over a second and a half late. The first phrase is heard again, and a request that hears only quiet gives up
        // after five seconds, so a second phrase that begins about then is where the sound that is heard again must reach back far enough: to where the words that were shown ended, not to a fixed moment.
        let ways = Ways { lag: 1500, unsaid_at_pause: true, ..Ways::default() };
        for gap in [4500, 5000, 5500, 6000] {
            for after in [300, 3000] {
                let (source, _, second_end) = two_phrases(gap);
                let mut bench = Bench::open(source, ways);
                bench.to(second_end + after);
                bench.run.stop();
                bench.to(second_end + after + 15_000);
                both_phrases_once(&bench, &format!("a pause of {gap} ms, stopped {after} ms after the second phrase"));
            }
        }
    }

    #[test]
    fn a_second_phrase_said_while_a_lost_last_is_told_late_is_heard_once_and_is_never_left_out_of_the_message() {
        // The recognizer loses the last words at every pause, and tells that a request is over one and a half and a second late, so the second phrase is said while the words of the first are being
        // heard again, and the stop comes before that is told: the rest is heard by a request of its own, once, from where the words that were said in full end, and the first phrase is never sent alone.
        for lag in [1000, 1500] {
            for gap in [750, 1000, 1500, 2000, 2500, 3000, 3500] {
                for after in [300, 3000] {
                    let (source, _, second_end) = two_phrases(gap);
                    let mut bench = Bench::open(source, Ways { lag, unsaid_at_pause: true, ..Ways::default() });
                    bench.to(second_end + after);
                    bench.run.stop();
                    bench.to(second_end + after + 15_000);
                    both_phrases_or_a_whole_draft(&bench, &format!("ends told {lag} ms late, a pause of {gap} ms, stopped {after} ms after the second phrase"));
                    assert!(bench.run.callbacks.requests().len() <= 8, "recognition is bounded: {} requests", bench.run.callbacks.requests().len());
                }
            }
        }
    }

    #[test]
    fn a_second_phrase_that_cannot_be_heard_is_kept_for_the_person_and_the_first_is_never_sent_alone() {
        // The same talk, where the recognizer stops taking requests just as the words of the first phrase have been heard again: the rest cannot be heard. What was said in full is a part of what the
        // person said, so nothing is sent, and the words as they were shown are the person's to take in hand.
        let (source, _, second_end) = two_phrases(1500);
        let mut bench = Bench::open(source, Ways { lag: 1500, unsaid_at_pause: true, ..Ways::default() });
        bench.to(second_end + 300);
        bench.run.stop();
        let mut at = second_end + 300;
        while bench.run.callbacks.requests().len() < 3 && at < second_end + 20_000 {
            at += 20;
            bench.to(at);
        }
        assert_eq!(bench.run.callbacks.requests().len(), 3, "the words of the first phrase were heard again at the stop");
        bench.run.callbacks.refuse("the recognizer is busy");
        bench.to(at + 15_000);
        let told = bench.told();
        assert_eq!(told.last(), Some(&Told::Failed("the recognizer is busy".to_string())), "nothing is sent, and the person is told why: {told:?}");
        assert!(told.iter().all(|said| !matches!(said, Told::Said(words) if !words.is_empty())), "no part of what was said is sent: {told:?}");
        assert!(told.contains(&Told::Words(FIRST.to_string())), "the words that were shown stay for the person: {told:?}");
        assert_eq!(bench.run.callbacks.requests().len(), 3, "and nothing is begun again");
    }

    #[test]
    fn a_stop_before_the_late_final_of_a_request_that_had_ended_hears_the_second_phrase_once() {
        let (source, _, second_end) = two_phrases(800);
        let mut bench = Bench::open(source.clone(), Ways { lag: 3000, ..Ways::default() });
        // The first request ended at the pause and its final is three seconds on its way: the second phrase was said and the last words were asked for before it came.
        bench.to(second_end + 300);
        bench.run.stop();
        bench.to(second_end + 9000);
        both_phrases_once(&bench, "a final told three seconds late");
        let places = bench.places();
        assert_eq!(places.len(), 2, "the sound that no request heard was heard once, by one request of its own");
        for at in loud_places(&source) {
            let given = places.iter().filter(|blocks| blocks.contains(&at)).count();
            assert_eq!(given, 1, "block {at} of a person's sound was given to {given} requests");
        }
    }

    #[test]
    fn an_answer_of_a_request_that_was_over_changes_nothing_in_the_phrase_that_follows() {
        let (source, first_end, second_end) = two_phrases(800);
        let mut bench = Bench::open(source, Ways::default());
        // The second phrase is half said when the request of the first, which said its last words long ago, says them again, shows more and fails.
        bench.to(first_end + 800 + 2 * (WORD_MS + BETWEEN_MS) + 200);
        let before = bench.told();
        let covered = Some(Duration::from_millis(phrase_ms(FIRST)));
        bench.run.talk.answer(1, Answer::Final { text: FIRST.to_string(), covered });
        bench.run.talk.answer(1, Answer::Words(format!("{FIRST} {FIRST}")));
        bench.run.talk.answer(1, Answer::Failed { why: "an answer that came late".to_string(), again: false });
        assert_eq!(bench.told(), before, "what a request that was over says is not the phrase that follows, and ends nothing");
        bench.to(second_end + 300);
        bench.run.stop();
        bench.to(second_end + 3000);
        both_phrases_once(&bench, "stale answers in the second phrase");
    }
}
