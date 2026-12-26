//! A talk that goes on over a recognizer that ended by itself, with none of its sound lost and none of it heard twice.
//!
//! The recognizer of macOS ends a request on its own: where the person pauses it says what it has as final, and where it heard nothing it fails. A request that has ended takes no more sound, and
//! what it was given between the point where it ended and the moment that it said so was heard by nobody. Beginning the next request when that is said, with what comes after, lets that stretch go,
//! and the beginning of what the person said next with it; giving the next request all that was held would have it hear again what the one before said in full. So the sound that no request has said
//! in full is held, in memory and for no longer than the talk needs it, and the next request begins with the part of it that the one before did not cover.
//!
//! A request may also show words as it goes and then say none as its last: it ends empty, or it fails, at the pause or when the last words were asked for. Those words were never said in full and
//! are never taken for the talk's, but the sound they were made of is held, so the request that follows hears it once more. Where that sound lies is told by the times that the system gave the words
//! in the sound it was given, where it gave any (`Answer::Timed`), and by when the words were shown where it gave none; never by how loud the sound is: a voice may be softer than a click or a cough
//! that came before it, and a quiet that is cut away must never be a word that is lost. In the middle of a talk that request begins a little before the first of the words and goes on listening. At the
//! stop it is a request of another kind: it is given only the stretch from a little before the first words to a little after the last, all at once, and is told that no more comes; it shows no words
//! as it goes. So it has none of the long quiet that the talk waited through before the first word or after the last, which a recognizer may take for the end of everything. Where the system gave no
//! times, the stretch is told by when the words were shown, and its end has the lag of their showing as quiet. What a request that hears again says in full is the talk's, unless it is the hearing at
//! the stop and says less than was shown of the same sound (the end of the words, or the beginning, or a few of them): that is no last words, and the talk ends with none, so that the words that were
//! shown are the person's to take in hand and nothing that is less than they said is sent. Only a request's own last words are ever the talk's. Words that a request shows as results and then says
//! none as its last are not, whatever it is, and however much they are like the words that the live requests showed: two results that agree are two results, and neither is a last. So where the
//! hearing at the stop says none as well, the talk ends with none, and that holds where an earlier request said its words in full too: that is a part of what the person said, and words were shown
//! after it that nobody said in full, so the part is not sent alone. Every word that was shown is the person's to take in hand, and to send themselves. At the stop the one hearing is made once.
//!
//! A recognizer may also tell the end of a request late, or lose the last words at the pause, and the sound that is said while that is on its way is held and heard all the same. A request that failed with
//! no words is followed by one that is given the newest sound as far back as the recognizer was seen to be late (`Talk::behind`), and no further than `MOST_UNSURE`. Words that were heard again in the
//! middle of the talk and said as none are heard once more as at the stop, over the stretch that they lie in, and the talk goes on listening after what that says in full. Where the system can say that
//! the request that was running had ended before the last words were asked for (`Recognizer::is_over`), the sound that came after it ended is heard once, as at the stop; where it cannot say, that
//! request is taken to have heard to the end. A hearing at the stop that says its words in full and ends before the end of what it was given leaves the rest unheard, and the rest is heard once more
//! by a request of its own (`Talk::rest_from`): never a chain, and where it cannot be heard, what was said in full is a part of what the person said and is not sent, so the talk ends with none and
//! the words as they were shown are the person's to take in hand.
//!
//! What the system's recognizer is, how its answers are read and where the sound comes from are the other side's (`Recognizer`): this is only the order of things, and it is the same for a stand-in.

use log::info;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

/// How long a request must have listened before its end is taken for the end of what it was asked to hear and not for a fault: one that ends at once, again and again, is not begun again, so that a
/// fault never becomes a loop. The conversation holds a talk by the key to the same rule.
const WELL_BEGUN: Duration = Duration::from_secs(1);

/// The most sound that is held for a restart. What lies further back is let go of, the oldest first, so that a long talk never holds more than this, and no request is given more than this at once.
/// It must hold a phrase of ordinary length with the quiet before it and the quiet that the conversation waits through after it, which the pause and the grace alone make more than ten seconds:
/// where it held ten, the first words of a long phrase were let go of before the request that hears them again was begun.
const MOST_HELD: Duration = Duration::from_secs(30);

/// How much sound is given to a request that hears again where the system gave no times for the words, before the moment that the first words were shown and after the moment of the last. A
/// recognizer shows words a moment after they are said, so what they were made of lies before that moment: the reach is longer than the slowest to show them is, and only the quiet that came before
/// it is let go of, since a recognizer that is given seconds of nothing before the first word or after the last may say none of the words between. The tail is short because the last words were shown a
/// moment after they ended, and all of that moment is quiet at the end of what the recognizer is then told is all. The stretch is told by when the words were shown and never by how loud the sound is.
const ONSET_REACH: Duration = Duration::from_millis(4000);
const TAIL: Duration = Duration::from_millis(300);

/// One untimed result can be the beginning of a command. Keep the rest through a short stop, including the pause before the call asks for the final words.
/// A long silence is still trimmed as usual, since replaying seconds of silence can make the recognizer discard the words altogether.
const SHORT_STOP: Duration = Duration::from_millis(2500);

/// The same where the system timed the words: a little before the beginning of the first and a little after the end of the last, since that is where the words lie and not where they were shown. A
/// long quiet at the end of what a request is given is what a recognizer was seen to say none of its words after, so the tail is no longer than the ending of a word needs.
const LEAD_TIMED: Duration = Duration::from_millis(2000);
const TAIL_TIMED: Duration = Duration::from_millis(600);

/// How far apart two times of the same sound may be and still be one moment: the system's times are of its own, rounded and made of what it heard.
const SLACK: Duration = Duration::from_millis(250);

/// How many answers that came after their request was over are traced in one talk.
const LATE_TRACED: u32 = 3;

/// How much of the newest sound the next request is given when the one before it ended without saying how far it heard (it said nothing, or said its words with no time on them): the moments
/// before it said that it was over, which it may not have heard, and no more, so that what it did hear is not heard twice.
const UNSURE: Duration = Duration::from_millis(1500);

/// The most of the newest sound that the next request is given when the one before it failed with no words and the recognizer was seen to tell the end of a request later than `UNSURE` (`Talk::behind`).
/// What it hears again is quiet that the one before it heard and made nothing of, so nothing is heard twice; it stays under the stretch of quiet after which a recognizer gives up on a room, so that a
/// request that is given it at once does not give up before it has heard the sound that follows.
const MOST_UNSURE: Duration = Duration::from_millis(4000);

/// What the system's recognizer is asked to do for a talk. A request is one stretch of listening, and its epoch is the number that its answers carry back (`Talk::heard`).
pub trait Recognizer {
    /// A piece of sound as the microphone gave it. It is cheap to copy, and it is given to more than one request when it is held for a restart.
    type Sound: Clone;
    type Request;

    /// Begins a request for the language and the settings of this talk. Where it cannot, why in words.
    fn begin(&mut self, epoch: u64) -> Result<Self::Request, String>;
    fn append(&mut self, request: &Self::Request, sound: &Self::Sound);
    /// No more sound comes: the request says its last words.
    fn end_audio(&mut self, request: &Self::Request);
    /// The request is let go of, and what it has is dropped.
    fn cancel(&mut self, request: &Self::Request);
    /// Whether the leave to listen still stands, and where it does not, the words that say so. Asked before a request is begun again, since the person may have taken the leave back while the
    /// talk went on.
    fn allowed(&self) -> Result<(), String>;
    /// Begins a request that is given all of `sounds` at once and is told that no more comes, and that shows no words as it goes: what it says is its last, and nothing else. It is the one that hears
    /// again at the stop what an earlier request showed and said none of as its last, and it is a request of its own on purpose: none of the words, hints or marks of the live ones.
    fn begin_closed(&mut self, epoch: u64, sounds: &[Self::Sound]) -> Result<Self::Request, String>;
    /// Whether the system has already ended this request by itself without saying so yet (its last words, or why it failed, are still on their way), where the system can tell: what the request is
    /// given from then on is heard by nobody. Asked when the last words are asked for. A system that cannot tell says no, and the talk then takes the request for one that heard to the end.
    fn is_over(&self, _request: &Self::Request) -> bool {
        false
    }
    /// What the system says of a request right now, as `name=value` pairs of numbers and kinds and never of words, for the trace of how it ended: where the system says nothing, none.
    fn facts(&self, _request: &Self::Request) -> Option<String> {
        None
    }
}

/// What a request says, as the other side reads it from the system.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// The words so far of this request, which may still change.
    Words(String),
    /// The request is over, and these are its words in full. `covered` is how far into the sound that it was given they reach, where the system times them.
    Final { text: String, covered: Option<Duration> },
    /// The request failed. `again` is whether that is the recognizer's own end (it heard nothing, or its service went) and not a fault in what it was asked to do.
    Failed { why: String, again: bool },
    /// The words so far, as `Words`, with where the system places them in the sound that the request was given: the beginning of the first and the end of the last, from the beginning of that sound.
    /// A system that times none of them says `Words`.
    Timed { text: String, begins: Duration, ends: Duration },
}

/// What a talk has to tell, in the order that it happens: the words of the talk as a whole, and not of one request.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The words so far, which may still change.
    Words(String),
    /// The talk is over, with these words. They are told once.
    Said(String),
    /// The talk is over without a word, and why.
    Failed(String),
}

/// A piece of sound, where it lies in the talk and how long it lasts.
struct Piece<S> {
    sound: S,
    start: Duration,
    length: Duration,
}

/// The sound that no request has said in full yet, in the order that it came. It is in memory and nowhere else, and it is let go of when the talk ends, however it ends.
struct Held<S> {
    pieces: VecDeque<Piece<S>>,
    /// Where in the talk the next piece begins: the length of all the sound that came, held or not.
    end: Duration,
    /// How much sound is held.
    kept: Duration,
}

impl<S: Clone> Held<S> {
    fn new() -> Held<S> {
        Held { pieces: VecDeque::new(), end: Duration::ZERO, kept: Duration::ZERO }
    }

    /// Takes in the newest piece, and lets go of the oldest for as long as more than `MOST_HELD` is held (the newest piece is kept, however long it is).
    fn push(&mut self, sound: S, length: Duration) {
        self.pieces.push_back(Piece { sound, start: self.end, length });
        self.end += length;
        self.kept += length;
        while self.kept > MOST_HELD && self.pieces.len() > 1 {
            if let Some(oldest) = self.pieces.pop_front() {
                self.kept -= oldest.length;
            }
        }
    }

    /// The pieces that end after `at`, oldest first, each with where it begins. The piece that `at` falls in comes whole.
    fn after(&self, at: Duration) -> Vec<(S, Duration)> {
        self.pieces.iter().filter(|piece| piece.start + piece.length > at).map(|piece| (piece.sound.clone(), piece.start)).collect()
    }

    /// The pieces that end after `at` and begin before `until`, oldest first, each with where it begins.
    fn between(&self, at: Duration, until: Duration) -> Vec<(S, Duration)> {
        self.pieces
            .iter()
            .filter(|piece| piece.start + piece.length > at && piece.start < until)
            .map(|piece| (piece.sound.clone(), piece.start))
            .collect()
    }

    /// Lets go of the pieces that end by `at`.
    fn release_to(&mut self, at: Duration) {
        while self.pieces.front().is_some_and(|piece| piece.start + piece.length <= at) {
            if let Some(oldest) = self.pieces.pop_front() {
                self.kept -= oldest.length;
            }
        }
    }

    fn clear(&mut self) {
        self.pieces.clear();
        self.kept = Duration::ZERO;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The microphone gives sound, and a request that ends by itself is begun again.
    Listening,
    /// The last words were asked for: no sound is taken, and no request is begun again, but the one that hears again what a request showed and said none of as its last (`Talk::ended`).
    Stopping,
    /// The talk has said its last, or was let go of: nothing is taken, begun or told.
    Over,
}

/// The request that takes the sound now.
struct Running<Q> {
    request: Q,
    epoch: u64,
    /// Where in the talk the first sound that it was given lies. The system times the words of a request from there.
    origin: Duration,
    /// When it was begun, for the rule that one that ends at once is not begun again.
    since: Instant,
    /// Its words so far, which may still change.
    text: String,
    /// It was begun over sound that an earlier request had shown words of and never said in full (`Talk::ended`). That is the one more hearing that those words have: a request like it that ends
    /// the same way is not followed by another, so that it is never a loop.
    retry: bool,
    /// It is the one hearing at the stop (`Talk::hear_again`): it was given all of its sound at once and shows no words as it goes, so none that it shows are told. Its `text` is the last that it showed,
    /// which is only counted for the trace: it is never its last words, which are what it says as its last.
    closed: bool,
    /// Where in the talk the last sound that it was given lies, for a request that was given all of its sound at once: what is held after that was given to nobody that could hear it.
    given_to: Duration,
}

/// How a request ended by itself.
enum Ending {
    Said { covered: Option<Duration> },
    /// It said nothing as its last words, though it had shown some before (or was begun to hear them again): what was shown was never said in full, and it is not known why it is gone.
    Unsaid,
    Failed { why: String, again: bool },
    /// The hearing at the stop said words, and fewer of them than were shown of the same sound (`leaves_out`): it was given less than the words were made of, and what it says is less than the person
    /// said. It is not the talk's words, and nothing of the talk is said in full by it.
    Cut,
}

/// The words of the parts, each as it was said, with one space between.
fn joined<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts.into_iter().map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The words of a text as they are compared: each in lower case and with no mark in it, so that a recognizer's capitals and stops are not a difference.
fn words_of(text: &str) -> Vec<String> {
    let bare = |word: &str| word.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    text.split_whitespace().map(bare).filter(|word| !word.is_empty()).collect()
}

/// Whether `said` leaves out much of `shown`, the words that were shown of the same sound: it has fewer words, and they are the end of those that were shown, or the beginning of them, or few of
/// them (less than six in ten). A request that was given less of the sound than the words were made of says that, and the person said more than it says. Where `said` has as many words, or more, it
/// leaves out none, whatever the recognizer made of them.
fn leaves_out(shown: &str, said: &str) -> bool {
    let (shown, said) = (words_of(shown), words_of(said));
    shown.len() > said.len() && (said.len() * 10 < shown.len() * 6 || shown.starts_with(&said) || shown.ends_with(&said))
}

/// How far into its sound the words of a request reach, from the times that the system gives them: for each word, where it begins and how long it lasts, in seconds from the beginning of what the
/// request was given. None where it timed no word, and where its numbers are no time (not a number, or too long for a duration): they come from the system, and are never to bring a panic on the
/// thread that it calls from.
pub fn reach(words: impl IntoIterator<Item = (f64, f64)>) -> Option<Duration> {
    let end = words.into_iter().map(|(begins, lasts)| begins + lasts).filter(|end| end.is_finite()).fold(0.0, f64::max);
    Duration::try_from_secs_f64(end).ok().filter(|reach| !reach.is_zero())
}

/// Where the system places the words of a transcription in the sound that its request was given: the beginning of the first and the end of the last, from the beginning of that sound, out of the same
/// numbers as `reach` (for each word, where it begins and how long it lasts). None where it timed none of them, and where it timed only some: a word that has no time (both numbers nothing) is the
/// sign of a system that times its words only when it says them in full, and the times of the rest are then not where the words lie. None too for numbers that are no time.
pub fn span(words: impl IntoIterator<Item = (f64, f64)>) -> Option<(Duration, Duration)> {
    let (mut begins, mut ends) = (f64::MAX, 0.0f64);
    let mut counted = false;
    for (at, lasts) in words {
        if !at.is_finite() || !lasts.is_finite() || at < 0.0 || lasts < 0.0 || (at == 0.0 && lasts == 0.0) {
            return None;
        }
        begins = begins.min(at);
        ends = ends.max(at + lasts);
        counted = true;
    }
    if !counted {
        return None;
    }
    Some((Duration::try_from_secs_f64(begins).ok()?, Duration::try_from_secs_f64(ends).ok()?))
}

/// One talk, from the moment the microphone opens until its last words are told or it is let go of: the requests that it takes one after the other, and the sound that is held between them.
pub struct Talk<R: Recognizer> {
    rec: R,
    stage: Stage,
    now: Option<Running<R::Request>>,
    /// What the requests before this one said in full, each as it said it.
    said: Vec<String>,
    /// The words of the talk as they were last told, so that the same words are not told again.
    told: String,
    held: Held<R::Sound>,
    /// How many requests were begun: the epoch of the newest.
    began: u64,
    /// The microphone was taken away: no sound comes, and no request is begun again.
    gone: bool,
    /// The one hearing at the stop was begun (`hear_again`): a talk has it once, so that a request that says none is the end of it and never a loop.
    at_stop: bool,
    /// Where in the talk's sound the first words were shown that no request has said in full yet, and the last (`stretch_from`). The sound that they were made of lies before these moments.
    shown_first: Option<Duration>,
    shown_last: Option<Duration>,
    /// Where in the talk's sound the system placed those words, where it timed them (`Answer::Timed`): the beginning of the first and the end of the last. That is where they lie; the moments that they
    /// were shown at come later than they were said by as long as the system takes to show a word.
    spoken: Option<(Duration, Duration)>,
    /// How many answers came after their request was over (`LATE_TRACED` of them are traced), and how many words of the hearing at the stop, which is asked for none, were.
    late: u32,
    shown_closed: u32,
    /// When the last words were asked for, for the trace of how long a request that says none as its last took to say so.
    asked_stop: Option<Instant>,
    /// How late the recognizer was seen to tell that a request had ended by itself: the most sound that came after where its words in full reached, before it said so (`ended`), for a request that was
    /// not begun to hear sound again. A request that failed with no words is followed by one over that much of the newest sound (`unsure`), so that a phrase that was begun while the failure was on its
    /// way is heard from its first word.
    behind: Duration,
    /// The request that was running when the last words were asked for had been ended by the system already (`Recognizer::is_over`): what came after it ended is held and was heard by nobody, so when
    /// its own words come, the sound after them is heard once, as at the stop (`ended`).
    over_at_stop: bool,
    /// Where the sound begins that the one hearing at the stop was not given, when the request that was running at the stop had ended by itself before it (`over_at_stop`): nobody heard it. It is heard
    /// once, by a request of its own, when that hearing has said its words (`ended`), and where it cannot be, what the talk said is a part of what the person said and is not sent as the whole (`end`).
    rest_from: Option<Duration>,
    /// The sound that nobody heard was heard once (`rest_from`): a talk has it once, so that what that says is the end of it and never a loop.
    rest_heard: bool,
}

impl<R: Recognizer> Talk<R> {
    pub fn new(rec: R) -> Talk<R> {
        Talk {
            rec,
            stage: Stage::Listening,
            now: None,
            said: Vec::new(),
            told: String::new(),
            held: Held::new(),
            began: 0,
            gone: false,
            at_stop: false,
            shown_first: None,
            shown_last: None,
            spoken: None,
            late: 0,
            shown_closed: 0,
            asked_stop: None,
            behind: Duration::ZERO,
            over_at_stop: false,
            rest_from: None,
            rest_heard: false,
        }
    }

    /// Begins the first request, which is given no sound yet. What a watch held for the talk that begins in it is given by `feed` right after, oldest first, so that a request is not begun while the
    /// microphone's thread is kept waiting. Where it cannot begin, why in words, and the talk is over.
    pub fn start(&mut self, at: Instant) -> Result<(), String> {
        let begun = self.begin_at(at, Duration::ZERO, false);
        if begun.is_err() {
            self.stage = Stage::Over;
            self.held.clear();
        }
        begun
    }

    /// How many requests were begun so far: the first, and one for each that took the talk up where a request ended by itself.
    pub fn begun(&self) -> u64 {
        self.began
    }

    /// The microphone gave this sound. It goes to the request that is running, and it is held for the one that may follow.
    pub fn feed(&mut self, sound: R::Sound, length: Duration) {
        if self.stage != Stage::Listening || self.gone || length.is_zero() {
            return;
        }
        // A request that hears sound again at once (`hear_again`) was told that no more comes: it takes none, and what comes while it hears is held for the request that goes on after it.
        if let Some(now) = self.now.as_ref().filter(|now| !now.closed) {
            self.rec.append(&now.request, &sound);
        }
        self.held.push(sound, length);
    }

    /// A request answered. An answer of a request that was let go of, or that the talk has gone past, changes nothing.
    pub fn heard(&mut self, at: Instant, epoch: u64, answer: Answer) -> Vec<Told> {
        let mut told = Vec::new();
        if self.stage == Stage::Over || self.now.as_ref().is_none_or(|now| now.epoch != epoch) {
            // What comes after its request is over changes nothing, but that it comes is what a look at the end of a talk needs to know: the first few are traced, by kind and by length.
            self.late += 1;
            if self.late <= LATE_TRACED {
                let (kind, characters, reach) = trace_of(&answer);
                info!("voice talk: an answer of request {epoch} came after it was over: {kind}, {characters} characters, reaching {reach} ms, {} requests so far", self.began);
            }
            return told;
        }
        // The times of the words are told apart from the words: they are the talk's to note, and the rest is as `Words` always was.
        let (answer, timed) = match answer {
            Answer::Timed { text, begins, ends } => (Answer::Words(text), Some((begins, ends))),
            other => (other, None),
        };
        let closed = self.now.as_ref().is_some_and(|now| now.closed);
        // Words as they come are many: the first of a request is traced, and so is every end of one. The hearing at the stop is asked for none, so what it shows is traced as that.
        let first_words = matches!(&answer, Answer::Words(text) if !text.trim().is_empty()) && !closed && self.now.as_ref().is_some_and(|now| now.text.trim().is_empty());
        if first_words {
            let (_, characters, _) = trace_of(&answer);
            let (begins, ends) = timed.map_or((0, 0), |(begins, ends)| (begins.as_millis(), ends.as_millis()));
            info!(
                "voice talk: request {epoch} showed_words, {characters} characters, {} ms into the talk, timed {}, from {begins} to {ends} ms",
                self.held.end.as_millis(),
                timed.is_some()
            );
        } else if !matches!(answer, Answer::Words(_)) {
            let (kind, characters, reach) = trace_of(&answer);
            info!("voice talk: request {epoch} {kind}, {characters} characters, reaching {reach} ms");
        }
        match answer {
            Answer::Words(text) => {
                // The one hearing at the stop is asked for no words as it goes, and none that it shows are told: they are not the talk's words while it hears, and they are never its last words, whatever they
                // are like. A system may show its words so anyway and then say none as its last, so that it showed words, and how many characters, is kept for the trace of that (`Answer::Final`).
                if closed {
                    if !text.trim().is_empty() {
                        if self.shown_closed < LATE_TRACED {
                            self.shown_closed += 1;
                            info!("voice talk: request {epoch}, the hearing at the stop, showed {} characters, {} ms into the talk, though it was asked for none: not told, and not its last words", text.chars().count(), self.held.end.as_millis());
                        }
                        if let Some(now) = self.now.as_mut() {
                            now.text = text;
                        }
                    }
                    return told;
                }
                let origin = self.now.as_ref().map_or(Duration::ZERO, |now| now.origin);
                if let Some((begins, ends)) = timed {
                    self.spoke(origin, begins, ends);
                }
                if let Some(now) = self.now.as_mut() {
                    if text != now.text && !text.trim().is_empty() {
                        // Where in the talk's sound these words were shown tells where the sound that they were made of lies (`stretch_from`), where the system gave no times for them. A request that hears sound
                        // again is given it all at once and shows its words as it hears them, not as they were said: only a request that listened as the sound came tells where the first of them lies. The
                        // last of them it may.
                        self.shown_last = Some(self.held.end);
                        if !now.retry {
                            self.shown_first.get_or_insert(self.held.end);
                        }
                    }
                    now.text = text;
                }
                self.tell_words(&mut told);
            }
            Answer::Final { text, covered } => {
                let Some(was) = self.now.take() else { return told };
                if text.trim().is_empty() {
                    // How long after the last words were asked for it said so, in milliseconds, and -1 where they were not asked for yet. What it showed of its own before is only counted: a system may finish
                    // a request with an empty last after words that were results, and those results are no last words, however much they are like what the live requests showed. Only a request's own last
                    // words are ever the talk's.
                    let after = self.asked_stop.map_or(-1, |asked| asked.elapsed().as_millis() as i128);
                    let facts = self.rec.facts(&was.request).map(|facts| format!(", {facts}")).unwrap_or_default();
                    info!(
                        "voice talk: request {epoch} said no words as its last, {after} ms after the last words were asked for, hearing at the stop {}, {} characters of results before it{facts}",
                        was.closed,
                        was.text.chars().count()
                    );
                }
                // The hearing at the stop that says less than was shown of the same sound was given less of it than the words were made of: it says the end of them and not the beginning, or the
                // beginning and not the end. That is not what the person said. It is not the talk's words, and it is not sent: the talk ends with none, and what was shown is theirs to take in hand.
                let shown = self.shown_since_said();
                let leaves = !text.trim().is_empty() && leaves_out(&shown, &text);
                let cut = was.closed && leaves;
                // A request in the middle of a talk that says less than it showed is only traced: the talk goes on, and the number of words is what a later look at a trace needs to tell where a beginning went.
                if leaves {
                    let (said_words, shown_words) = (words_of(&text).len(), words_of(&shown).len());
                    if cut {
                        info!("voice talk: request {epoch} said {said_words} of the {shown_words} words that were shown, it is not taken for the last words");
                    } else {
                        info!("voice talk: request {epoch} said {said_words} of the {shown_words} words that were shown, in the middle of the talk, taken as said");
                    }
                }
                let ending = if cut {
                    Ending::Cut
                } else if text.trim().is_empty() && (was.retry || !was.text.trim().is_empty()) {
                    Ending::Unsaid
                } else {
                    if !text.trim().is_empty() {
                        self.said.push(text);
                        // What was shown is said in full: the words that follow are shown by the requests that follow, and are timed by them.
                        (self.shown_first, self.shown_last, self.spoken) = (None, None, None);
                    }
                    Ending::Said { covered }
                };
                self.ended(at, was, ending, &mut told);
            }
            Answer::Failed { why, again } => {
                let Some(was) = self.now.take() else { return told };
                if let Some(facts) = self.rec.facts(&was.request) {
                    info!("voice talk: request {epoch} failed, {facts}");
                }
                self.ended(at, was, Ending::Failed { why, again }, &mut told);
            }
            // Turned into `Words` above, with its times.
            Answer::Timed { .. } => {}
        }
        told
    }

    /// Notes where in the talk's sound the system placed words that a request showed: `begins` and `ends` are from the beginning of what that request was given, which began at `origin`. Times that
    /// put the words past the end of all the sound that there is are no times of this sound (a system cannot have heard what was not given to it), and are not noted.
    fn spoke(&mut self, origin: Duration, begins: Duration, ends: Duration) {
        let (first, last) = (origin.saturating_add(begins), origin.saturating_add(ends));
        if begins > ends || last > self.held.end + SLACK {
            return;
        }
        let (from, to) = self.spoken.unwrap_or((first, last));
        self.spoken = Some((from.min(first), to.max(last)));
    }

    /// Where the words that no request has said in full yet lie in the talk's sound, as the system timed them, where those times agree with when the words were shown: words are shown after they were
    /// said, and by no more than the reach, so times that put them later than the moment that they were shown at, or earlier by more than that, are no times of this sound.
    fn spoken_span(&self) -> Option<(Duration, Duration)> {
        let (first, last) = self.spoken?;
        let near = |shown: Duration, said: Duration| said <= shown + SLACK && shown.saturating_sub(said) <= ONSET_REACH;
        let agrees = self.shown_first.is_none_or(|shown| near(shown, first)) && self.shown_last.is_none_or(|shown| near(shown, last));
        agrees.then_some((first, last))
    }

    /// The person asked for the last words: the request that is running is told that no more sound comes, and no request is begun again after it, except the one hearing of sound that it showed words
    /// of and said none as its last (`ended`). The words come as the talk's last, from that request, and an answer of one that ended by itself before it is told that way too. What is held stays
    /// until they are told, for that one hearing, and no longer: it is let go of when the talk ends, however it does.
    pub fn stop(&mut self) {
        if self.stage != Stage::Listening {
            return;
        }
        self.stage = Stage::Stopping;
        self.asked_stop = Some(Instant::now());
        match &self.now {
            Some(now) => {
                info!("voice talk: stop asked, request {} is told that no more sound comes, {} ms of sound held", now.epoch, self.held.kept.as_millis());
                // Asked before the request is told that no more comes, which is when a request that ended by itself and one that was ended by that look alike. A request that hears sound again was given
                // what it was given when it was begun and took none after, so what came after is heard by nobody either.
                self.over_at_stop = if now.closed { self.held.end > now.given_to.saturating_add(TAIL) } else { self.rec.is_over(&now.request) };
                if !now.closed {
                    self.rec.end_audio(&now.request);
                }
            }
            None => info!("voice talk: stop asked, no request is running"),
        }
    }

    /// The talk is let go of: the request that is running is cancelled, and nothing that was heard or held is kept or told.
    pub fn cancel(&mut self) {
        if self.stage != Stage::Over {
            info!("voice talk: let go of, {} ms of sound held", self.held.kept.as_millis());
        }
        self.stage = Stage::Over;
        self.held.clear();
        self.said.clear();
        if let Some(now) = self.now.take() {
            self.rec.cancel(&now.request);
        }
    }

    /// The microphone was taken away from under the talk (the input was pulled out, or the default one was changed): no sound comes from it again, so what is held for a restart is let go of, and a
    /// request that ends by itself from now on is the end of the talk's words and is told so, with what was said in full.
    pub fn lost(&mut self) {
        info!("voice talk: the microphone is gone, {} ms of sound held is let go of", self.held.kept.as_millis());
        self.gone = true;
        self.held.clear();
    }

    /// The talk goes on over a request of its own, from `from`, or ends where it cannot.
    fn ended(&mut self, at: Instant, was: Running<R::Request>, ending: Ending, told: &mut Vec<Told>) {
        // A request that showed words and then ended with none as its last (it said nothing, or it failed) leaves words that nobody said in full, and the sound that they were made of is still held. So
        // does one that was begun to hear those words again and says none: they are still not said in full.
        let shown = !was.text.trim().is_empty();
        let unsaid = (shown || was.retry) && matches!(ending, Ending::Unsaid | Ending::Failed { again: true, .. });
        let cut = matches!(ending, Ending::Cut);
        let said_none = matches!(ending, Ending::Unsaid);
        // Where the words that it said in full end, where it says how far they reach.
        let reached = match &ending {
            Ending::Said { covered: Some(covered) } => Some(was.origin.saturating_add(*covered)),
            _ => None,
        };
        // The request that was running at the stop ended by itself before it, so the sound that came after that is still to be heard, and its own end tells where it begins.
        let over = self.over_at_stop && matches!(ending, Ending::Said { .. } | Ending::Unsaid | Ending::Failed { again: true, .. });
        // How late the recognizer tells that a request ended by itself is read off a request that listened as the sound came: the sound that came after where its words in full reached, or after the
        // words that it showed where it said none of them. One that was given sound all at once heard quiet that came long before it was begun, and the talk that is asked for its last words has waited
        // for the person: neither tells how late a recognizer is.
        if self.stage == Stage::Listening && !was.retry {
            let reached = match &ending {
                Ending::Unsaid if shown => self.shown_last,
                _ => reached,
            };
            if let Some(reached) = reached {
                self.behind = self.behind.max(self.held.end.saturating_sub(reached));
            }
        }
        let how = match (&ending, unsaid) {
            (Ending::Said { .. }, _) => "said_its_last",
            (Ending::Cut, _) => "said_less_than_was_shown",
            (_, true) => "said_none_of_the_words_it_showed",
            (Ending::Unsaid, false) => "said_nothing",
            (Ending::Failed { again: true, .. }, false) => "failed_as_its_own_end",
            (Ending::Failed { .. }, false) => "failed",
        };
        // Where the next request begins: after what this one said in full, where it says how far that reaches; from the beginning of it where it only had words that it did not finish; and otherwise
        // at the last moments, which it may not have heard.
        let (from, again, mut fault) = match ending {
            Ending::Said { covered: Some(covered) } => (was.origin.saturating_add(covered), true, None),
            Ending::Said { covered: None } => (self.held.end.saturating_sub(UNSURE), true, None),
            Ending::Unsaid => (was.origin, true, None),
            Ending::Failed { why, again } if shown => (was.origin, again, Some(why)),
            Ending::Failed { why, again } => (self.held.end.saturating_sub(self.unsure()), again, Some(why)),
            Ending::Cut => (was.origin, false, None),
        };
        let from = from.max(was.origin);
        // Those words are heard again once: a request that was begun for it and ends the same way is the end of it, so that sound that no request will say is never a loop.
        let hears_again = unsaid && !was.retry;
        // A watch can deliver the first syllables faster than wall time. Give
        // an early silence endpoint one replacement on this same microphone.
        // Leave retry false for unseen words so a second immediate failure ends it.
        let elapsed = at.saturating_duration_since(was.since);
        let early_silence = was.epoch == 1 && self.held.end > was.origin
            && elapsed < WELL_BEGUN
            && matches!(&fault, Some(why) if super::Trouble::told(why) == super::Trouble::NoSpeech);
        let well_begun = was.retry || early_silence || elapsed >= WELL_BEGUN;
        info!("voice talk: request {} ended, {how}, {} ms of its sound, {} requests so far", was.epoch, self.held.end.saturating_sub(was.origin).as_millis(), self.began);
        if self.stage == Stage::Listening && !self.gone && again && well_begun && (hears_again || !unsaid) {
            // A request that hears again does not hear the quiet that came long before the words were first shown, and hears all of the sound from a little before them.
            let from = if early_silence {
                was.origin
            } else if unsaid {
                self.stretch_from(from).0
            } else {
                from
            };
            match self.rec.allowed().and_then(|()| self.begin_at(at, from, unsaid)) {
                Ok(()) => return self.tell_words(told),
                Err(why) => fault = Some(why),
            }
        } else if self.stage == Stage::Stopping && (unsaid || over) && !self.at_stop && !self.held.after(was.origin).is_empty() {
            // The last words were asked for and the request that had words said none (a request that heard them again in the middle of the talk counts too): the words are heard once more, over what
            // was held of them and no more (a microphone that is gone leaves none, `lost`), by a request that is given all of it at once and shows no words. What it says is the last. Only what a
            // request says in full is told as the talk's words: the words that were shown are never taken for them. A request that the system had ended by itself before the stop (`over`) is heard
            // again too, over the sound that came after its words: nobody heard that.
            match self.rec.allowed().and_then(|()| self.hear_again(at, from)) {
                Ok(true) => {
                    self.at_stop = true;
                    return;
                }
                Ok(false) => {}
                Err(why) => fault = Some(why),
            }
        } else if self.stage == Stage::Listening && !self.gone && said_none && was.retry && !was.closed && !self.held.after(was.origin).is_empty() {
            // The words were heard again over everything that was held, the quiet after them too, and none of them was said as the last: that quiet is what a recognizer takes for the end of everything.
            // They are heard once more as at the stop, over the stretch that they lie in and none of the quiet after it, and the talk goes on listening over what comes after what that says in full.
            match self.rec.allowed().and_then(|()| self.hear_again(at, was.origin)) {
                Ok(true) => return self.tell_words(told),
                Ok(false) => {}
                Err(why) => fault = Some(why),
            }
        }
        // The request that was running at the stop ended by itself, so what came after it ended was heard by nobody but the one hearing at the stop. Where that says its words in full and ends before the
        // end of what it was given, the rest was not heard by it either; where it was not given all of it, that was not heard. It is heard once, over all of what is left.
        if self.stage == Stage::Stopping && was.closed && self.at_stop && self.over_at_stop && !self.rest_heard && !cut {
            if let Some(reached) = reached {
                self.rest_from = (reached.saturating_add(TAIL) < self.held.end).then_some(reached);
            }
        }
        if self.stage == Stage::Stopping && was.closed && !self.rest_heard && !cut && !self.gone && fault.is_none() {
            if let Some(rest) = self.rest_from.take() {
                self.rest_heard = true;
                match self.rec.allowed().and_then(|()| self.hear_rest(at, rest)) {
                    Ok(true) => return,
                    Ok(false) => {}
                    Err(why) => {
                        // It cannot be heard, so what was said in full is a part of what the person said (`end`).
                        self.rest_from = Some(rest);
                        fault = Some(why);
                    }
                }
            }
        }
        // Words that were shown and never said in full are not taken back where the talk ends with others that were (`end`): they stay as they were last told, for the person.
        self.end(fault, cut, told);
    }

    /// Begins the one hearing of the sound held from `from` on that no request was given while it could hear it (`rest_from`), all at once and told that no more comes, and that shows no words. False
    /// where there is none.
    fn hear_rest(&mut self, at: Instant, from: Duration) -> Result<bool, String> {
        let replay = self.held.between(from, self.held.end);
        let Some(origin) = replay.first().map(|(_, start)| *start) else { return Ok(false) };
        self.began += 1;
        let epoch = self.began;
        let count = replay.len();
        let sounds: Vec<R::Sound> = replay.into_iter().map(|(sound, _)| sound).collect();
        let request = self.rec.begin_closed(epoch, &sounds)?;
        info!("voice talk: request {epoch} begun at the stop from {} ms over {count} pieces, {} ms of sound that no request heard, it shows no words", origin.as_millis(), self.held.end.saturating_sub(origin).as_millis());
        self.now = Some(Running { request, epoch, origin, since: at, text: String::new(), retry: true, closed: true, given_to: self.held.end });
        Ok(true)
    }

    /// How much of the newest sound the next request is given when the one before it failed with no words: the moments before the failure was told, and as far back as the recognizer was seen to be late.
    fn unsure(&self) -> Duration {
        UNSURE.max(self.behind).min(MOST_UNSURE)
    }

    /// Where the sound from `from` on that is worth hearing again begins and ends. Where the system timed the words that were shown of it, that is `LEAD_TIMED` before where the first of them lies and
    /// `TAIL_TIMED` after where the last does (`spoken_span`), so that the quiet at either end is a moment and not as long as the words took to be shown. Where it did not, it is told by when the words
    /// were shown: `ONSET_REACH` before the moment of the first of them, and a moment after the last. Never by how loud it is, so that nothing that a recognizer made words of is cut away for being
    /// soft. Where no words were shown, all of it from `from` on.
    fn stretch_from(&self, from: Duration) -> (Duration, Duration) {
        if let Some((first, last)) = self.spoken_span() {
            let begins = from.max(first.saturating_sub(LEAD_TIMED));
            let until = last.saturating_add(TAIL_TIMED).min(self.held.end);
            return (begins, until.max(begins));
        }
        let begins = self.shown_first.map_or(from, |first| from.max(first.saturating_sub(ONSET_REACH)));
        let until = self.shown_last.map_or(self.held.end, |last| {
            let only_result = self.spoken.is_none() && self.shown_first == Some(last);
            if self.stage == Stage::Stopping && only_result && self.held.end.saturating_sub(last) <= SHORT_STOP {
                self.held.end
            } else {
                (last + TAIL).min(self.held.end)
            }
        });
        (begins, until.max(begins))
    }

    /// Begins a request, gives it the sound held from `from` on, and lets go of what lies before it. `retry` is for one that hears again what an earlier request showed and did not say in full.
    fn begin_at(&mut self, at: Instant, from: Duration, retry: bool) -> Result<(), String> {
        self.began += 1;
        let epoch = self.began;
        let request = self.rec.begin(epoch)?;
        let replay = self.held.after(from);
        let origin = replay.first().map_or(self.held.end, |(_, start)| *start);
        for (sound, _) in &replay {
            self.rec.append(&request, sound);
        }
        info!(
            "voice talk: request {epoch} begun from {} ms over {} pieces, {} ms of sound, hears again {retry}",
            origin.as_millis(),
            replay.len(),
            self.held.end.saturating_sub(origin).as_millis()
        );
        self.held.release_to(origin);
        self.now = Some(Running { request, epoch, origin, since: at, text: String::new(), retry, closed: false, given_to: Duration::ZERO });
        Ok(())
    }

    /// Begins the one hearing of what a request showed and said none of as its last, at the stop or in the middle of the talk: the sound held from `from` on, cut to the stretch that the words were
    /// shown in (`stretch_from`), is given all at once to a request that shows no words and is told that no more comes. False where there is nothing to hear.
    fn hear_again(&mut self, at: Instant, from: Duration) -> Result<bool, String> {
        let (begins, until) = self.stretch_from(from);
        let replay = self.held.between(begins, until);
        let Some(origin) = replay.first().map(|(_, start)| *start) else { return Ok(false) };
        self.rest_from = (self.over_at_stop && until < self.held.end).then_some(until);
        self.began += 1;
        let epoch = self.began;
        let count = replay.len();
        let sounds: Vec<R::Sound> = replay.into_iter().map(|(sound, _)| sound).collect();
        let request = self.rec.begin_closed(epoch, &sounds)?;
        // How much sound it is given before the words and after them, and by what that was told: the numbers that a look at a trace needs to tell a quiet that is too long from words that were cut.
        let (marks, by) = match (self.spoken_span(), self.shown_first.zip(self.shown_last)) {
            (Some(marks), _) => (Some(marks), "the times that the system gave the words"),
            (None, Some(marks)) => (Some(marks), "when the words were shown"),
            (None, None) => (None, "no words shown"),
        };
        let (before, after) = marks.map_or((0, 0), |(first, last)| (first.saturating_sub(origin).as_millis(), until.saturating_sub(last).as_millis()));
        info!(
            "voice talk: request {epoch} begun at the stop from {} ms over {count} pieces, {} ms of sound out of {} ms held, words shown from {} ms to {} ms, told by {by}: {before} ms of it before the first words and {after} ms after the last, it shows no words",
            origin.as_millis(),
            until.saturating_sub(origin).as_millis(),
            self.held.end.saturating_sub(from).as_millis(),
            self.shown_first.map_or(0, |first| first.as_millis()),
            self.shown_last.map_or(0, |last| last.as_millis())
        );
        self.now = Some(Running { request, epoch, origin, since: at, text: String::new(), retry: true, closed: true, given_to: until });
        Ok(true)
    }

    /// The talk cannot go on, so what it said in full is its last words; where it said none, the fault is what it tells. Where the hearing at the stop said less than was shown (`cut`), or words were
    /// shown after what was said in full and no request said them (`shown_first`), or sound came after the request that was running had ended and nobody heard it (`rest_from`), it ends with none:
    /// what was said in full before is a part of what the person said, and a part is not sent as if it were the whole. The words as they were last told, all of them, are the person's to take in hand, and the fault, where there is one, is what is told.
    fn end(&mut self, fault: Option<String>, cut: bool, told: &mut Vec<Told>) {
        self.stage = Stage::Over;
        self.held.clear();
        let part = !self.said.is_empty() && (self.shown_first.is_some() || self.rest_from.is_some());
        let words = if cut || part { String::new() } else { joined(self.said.iter().map(String::as_str)) };
        info!("voice talk: over, {} characters said in full, cut {cut}, part {part}, failed {}", words.chars().count(), fault.is_some() && words.is_empty());
        told.push(match fault {
            Some(why) if words.is_empty() => Told::Failed(why),
            _ => Told::Said(words),
        });
    }

    /// The words that were shown of the sound that no request has said in full yet: all that were told, less the words that were said in full before them.
    fn shown_since_said(&self) -> String {
        let said = words_of(&joined(self.said.iter().map(String::as_str))).len();
        words_of(&self.told).into_iter().skip(said).collect::<Vec<_>>().join(" ")
    }

    /// Tells the words so far of the whole talk, if they are not the ones that were told last.
    fn tell_words(&mut self, told: &mut Vec<Told>) {
        let live = self.now.as_ref().map_or("", |now| now.text.as_str());
        let words = joined(self.said.iter().map(String::as_str).chain([live]));
        // A request that hears again what an earlier one showed has to come to those words from the first of them: until its words are those and more they are not told, so that what is shown is
        // never cut short, never lacks its beginning and is never taken back while it does.
        if self.now.as_ref().is_some_and(|now| now.retry) && !words.starts_with(&self.told) {
            return;
        }
        if words != self.told {
            self.told.clone_from(&words);
            told.push(Told::Words(words));
        }
    }
}

/// What a trace says of an answer: what kind it is, how long its words are and how far it says it reaches, and never the words, which are what the person said, nor the system's own account of
/// a failure.
fn trace_of(answer: &Answer) -> (&'static str, usize, u128) {
    match answer {
        Answer::Words(text) => ("showed_words", text.chars().count(), 0),
        Answer::Timed { text, ends, .. } => ("showed_words", text.chars().count(), ends.as_millis()),
        Answer::Final { text, covered } => ("said_in_full", text.chars().count(), covered.map_or(0, |covered| covered.as_millis())),
        Answer::Failed { again: true, .. } => ("failed_as_its_own_end", 0, 0),
        Answer::Failed { .. } => ("failed", 0, 0),
    }
}

/// What came to a talk and has not been given to it yet, in the order that it came: the owner's calls stand in the same line as the sound and the answers, so that a stop is never given before the sound
/// that was taken ahead of it.
enum Event<S> {
    Sound(S, Duration),
    Answer(u64, Answer),
    Stop,
    Cancel,
    Lost,
}

/// What waits for the talk. The sound that waits is held to the same most as the sound held for a restart: where the one in the talk is stalled for longer, the oldest sound that waits is let go of, so
/// that a recognizer that does not answer never has memory grow without end. What is let go of was never given to any request, so no request has a gap that the others do not.
struct Inbox<S> {
    events: VecDeque<Event<S>>,
    /// How much sound waits in `events`.
    sound: Duration,
}

impl<S> Inbox<S> {
    fn push(&mut self, event: Event<S>) {
        if let Event::Sound(_, length) = &event {
            if length.is_zero() {
                return;
            }
            self.sound += *length;
        }
        self.events.push_back(event);
        while self.sound > MOST_HELD {
            let Some(oldest) = self.events.iter().position(|event| matches!(event, Event::Sound(..))) else { break };
            if let Some(Event::Sound(_, length)) = self.events.remove(oldest) {
                self.sound -= length;
            }
        }
    }

    fn pop(&mut self) -> Option<Event<S>> {
        let event = self.events.pop_front()?;
        if let Event::Sound(_, length) = &event {
            self.sound -= *length;
        }
        Some(event)
    }
}

/// A talk that the microphone's thread, the system's answers and its owner reach at once. None of them waits for another: what comes while the talk is busy is left for the one that is in it, which gives
/// it before it lets go. The microphone's thread must not be kept, and the system's callback and the owner's thread must not wait on a lock that is held while sound is handed to the system, which
/// may itself be waiting for either of them.
pub struct Shared<R: Recognizer> {
    /// What came while the talk was busy, in the order that it came.
    inbox: Mutex<Inbox<R::Sound>>,
    talk: Mutex<Talk<R>>,
    tell: Box<dyn Fn(Told) + Send + Sync>,
    /// What time it is when an answer comes, for the rule that a request that ends at once is not begun again: the program's own clock, or a test's.
    now: fn() -> Instant,
}

fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<R: Recognizer> Shared<R> {
    /// A talk over `rec`, whose words are told to `tell`, in order, by whichever thread has the talk when they come.
    pub fn new(rec: R, tell: impl Fn(Told) + Send + Sync + 'static) -> Shared<R> {
        Shared::timed(rec, tell, Instant::now)
    }

    /// The same over a clock of a test's own, which time never goes by on but when the test says: a request is held to `WELL_BEGUN` by it, and a test that feeds a talk faster than the room speaks
    /// would have every request that ends by itself taken for a fault.
    #[cfg(test)]
    pub fn with_clock(rec: R, tell: impl Fn(Told) + Send + Sync + 'static, now: fn() -> Instant) -> Shared<R> {
        Shared::timed(rec, tell, now)
    }

    fn timed(rec: R, tell: impl Fn(Told) + Send + Sync + 'static, now: fn() -> Instant) -> Shared<R> {
        Shared {
            inbox: Mutex::new(Inbox { events: VecDeque::new(), sound: Duration::ZERO }),
            talk: Mutex::new(Talk::new(rec)),
            tell: Box::new(tell),
            now,
        }
    }

    /// Sound from the microphone.
    pub fn sound(&self, sound: R::Sound, length: Duration) {
        self.post(Event::Sound(sound, length));
    }

    /// An answer of the request with this epoch.
    pub fn answer(&self, epoch: u64, answer: Answer) {
        self.post(Event::Answer(epoch, answer));
    }

    /// The person asked for the last words (`Talk::stop`).
    pub fn stop(&self) {
        self.post(Event::Stop);
    }

    /// The talk is let go of (`Talk::cancel`).
    pub fn cancel(&self) {
        // A busy recognizer may already have queued a final or a restart.
        // Revoke both before it drains. Release native buffers outside the lock.
        let discarded = {
            let mut inbox = locked(&self.inbox);
            inbox.sound = Duration::ZERO;
            let pending = std::mem::take(&mut inbox.events);
            inbox.push(Event::Cancel);
            pending
        };
        drop(discarded);
        self.run();
    }

    /// The microphone was taken away (`Talk::lost`).
    pub fn lost(&self) {
        self.post(Event::Lost);
    }

    /// Does `then` with the talk, after whatever came before it, and tells how it went. It waits for the talk, so it is for the one call that has to know, before the microphone is open and
    /// nothing else holds the talk: a call from a thread that others wait on, or that the system may be waiting on, is a `stop`, a `cancel` or a `lost`.
    pub fn with<T>(&self, then: impl FnOnce(&mut Talk<R>) -> T) -> T {
        let mut talk = locked(&self.talk);
        self.drain(&mut talk);
        let done = then(&mut talk);
        drop(talk);
        self.run();
        done
    }

    fn post(&self, event: Event<R::Sound>) {
        locked(&self.inbox).push(event);
        self.run();
    }

    /// Gives what waits to the talk if it is free. If it is not, whoever is in it gives it when it lets go, so nothing waits for good.
    fn run(&self) {
        loop {
            let mut talk = match self.talk.try_lock() {
                Ok(talk) => talk,
                Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            self.drain(&mut talk);
            drop(talk);
            if locked(&self.inbox).events.is_empty() {
                return;
            }
        }
    }

    fn drain(&self, talk: &mut Talk<R>) {
        loop {
            let next = locked(&self.inbox).pop();
            let Some(event) = next else { return };
            match event {
                Event::Sound(sound, length) => talk.feed(sound, length),
                Event::Answer(epoch, answer) => {
                    for told in talk.heard((self.now)(), epoch, answer) {
                        (self.tell)(told);
                    }
                }
                Event::Stop => talk.stop(),
                Event::Cancel => talk.cancel(),
                Event::Lost => talk.lost(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Weak};

    /// How long a block of sound lasts, and how many blocks make a word.
    const BLOCK: Duration = Duration::from_millis(20);
    const WORD: u32 = 10;

    /// What is said in a scene and where each word begins, in blocks from where the speech does: a phrase, the room for thirty blocks, a second phrase that begins where the room ends, the
    /// room again, and a third.
    const SAID: [(u32, &str); 11] = [
        (0, "turn"),
        (10, "on"),
        (20, "the"),
        (30, "lights"),
        (70, "and"),
        (80, "open"),
        (90, "the"),
        (100, "door"),
        (150, "now"),
        (160, "run"),
        (170, "it"),
    ];
    const FIRST: &str = "turn on the lights";
    const SECOND: &str = "and open the door";
    const THIRD: &str = "now run it";

    /// A request of the stand-in: the blocks that it was given, and the block from which it no longer heard them (the recognizer had ended it by itself, and nobody knew yet).
    struct Given {
        blocks: Vec<u32>,
        deaf_from: Option<u32>,
        /// How many blocks of the room come before the first word.
        room: u32,
    }

    impl Given {
        /// The words that it was given all the blocks of, each with the block that it ends at.
        fn words(&self) -> Vec<(u32, &'static str)> {
            let heard: Vec<u32> = self.blocks.iter().copied().filter(|block| self.deaf_from.is_none_or(|from| *block < from)).collect();
            SAID.iter()
                .map(|(start, word)| (start + self.room, *word))
                .filter(|(start, _)| (*start..*start + WORD).all(|block| heard.contains(&block)))
                .map(|(start, word)| (start + WORD, word))
                .collect()
        }

        fn text(&self) -> String {
            joined(self.words().into_iter().map(|(_, word)| word))
        }

        /// How far into the sound that it was given its last word reaches, the way the system times it.
        fn covered(&self) -> Option<Duration> {
            let first = *self.blocks.first()?;
            Some(BLOCK * (self.words().last()?.0 - first))
        }
    }

    /// A recognizer that hears what it is given of what `SAID` says, and has the epochs and the calls of the system.
    #[derive(Default)]
    struct Stand {
        requests: Vec<Given>,
        ended: Vec<u64>,
        /// The requests that were begun closed (`begin_closed`), which are given their sound at once and ended.
        closed: Vec<u64>,
        cancelled: Vec<u64>,
        /// Why the leave to listen is gone, once it is.
        refused: Option<String>,
        /// The recognizer is not there for the next request.
        unavailable: bool,
        room: u32,
        /// The talk that it is in, for a stand-in that calls back at once (as a system may) from inside the call that it is in.
        me: Option<Weak<Shared<Stand>>>,
        echoes: bool,
        answers_at_once: Option<String>,
        /// The system says that the request that runs has ended by itself already (`Recognizer::is_over`).
        over: bool,
    }

    impl Recognizer for Stand {
        type Sound = u32;
        type Request = u64;

        fn begin(&mut self, epoch: u64) -> Result<u64, String> {
            if self.unavailable {
                return Err("not available".to_string());
            }
            assert_eq!(epoch as usize, self.requests.len() + 1, "the epochs count up from one");
            self.requests.push(Given { blocks: Vec::new(), deaf_from: None, room: self.room });
            if let (Some(words), Some(me)) = (self.answers_at_once.clone(), self.me.as_ref().and_then(Weak::upgrade)) {
                me.answer(epoch, Answer::Words(words));
            }
            Ok(epoch)
        }

        fn append(&mut self, request: &u64, sound: &u32) {
            self.requests[*request as usize - 1].blocks.push(*sound);
            if let (true, true, Some(me)) = (self.echoes, *sound < 100, self.me.as_ref().and_then(Weak::upgrade)) {
                me.sound(sound + 100, BLOCK);
            }
        }

        fn end_audio(&mut self, request: &u64) {
            self.ended.push(*request);
        }

        fn cancel(&mut self, request: &u64) {
            self.cancelled.push(*request);
        }

        fn allowed(&self) -> Result<(), String> {
            self.refused.clone().map_or(Ok(()), Err)
        }

        fn begin_closed(&mut self, epoch: u64, sounds: &[u32]) -> Result<u64, String> {
            let request = self.begin(epoch)?;
            for sound in sounds {
                self.append(&request, sound);
            }
            self.end_audio(&request);
            self.closed.push(epoch);
            Ok(request)
        }

        fn is_over(&self, _request: &u64) -> bool {
            self.over
        }
    }

    /// A talk over the stand-in, and the clock of its sound, which runs a block at a time.
    struct Scene {
        talk: Talk<Stand>,
        start: Instant,
        next: u32,
        told: Vec<Told>,
    }

    impl Scene {
        fn new() -> Scene {
            Scene::after_room(0)
        }

        /// A scene whose speech begins after this many blocks of the room.
        fn after_room(room: u32) -> Scene {
            let start = Instant::now();
            let mut talk = Talk::new(Stand { room, ..Stand::default() });
            talk.start(start).expect("the stand-in begins");
            Scene { talk, start, next: 0, told: Vec::new() }
        }

        fn now(&self) -> Instant {
            self.start + BLOCK * self.next
        }

        /// The microphone gives this many more blocks.
        fn hear(&mut self, blocks: u32) {
            for _ in 0..blocks {
                self.talk.feed(self.next, BLOCK);
                self.next += 1;
            }
        }

        fn given(&self, epoch: u64) -> &Given {
            &self.talk.rec.requests[epoch as usize - 1]
        }

        fn requests(&self) -> usize {
            self.talk.rec.requests.len()
        }

        /// The recognizer ends request `epoch` by itself: it hears nothing from block `from` on, and nobody is told yet.
        fn ends_at(&mut self, epoch: u64, from: u32) {
            self.talk.rec.requests[epoch as usize - 1].deaf_from = Some(from);
        }

        fn answer(&mut self, epoch: u64, answer: Answer) {
            let now = self.now();
            let told = self.talk.heard(now, epoch, answer);
            self.told.extend(told);
        }

        /// Request `epoch` says what it heard as its last words, and how far into its sound they reach.
        fn says_its_last(&mut self, epoch: u64) {
            let (text, covered) = (self.given(epoch).text(), self.given(epoch).covered());
            self.answer(epoch, Answer::Final { text, covered });
        }

        fn says_so_far(&mut self, epoch: u64) {
            let text = self.given(epoch).text();
            self.answer(epoch, Answer::Words(text));
        }

        fn fails(&mut self, epoch: u64, why: &str, again: bool) {
            self.answer(epoch, Answer::Failed { why: why.to_string(), again });
        }

        fn held(&self) -> usize {
            self.talk.held.pieces.len()
        }

        /// The microphone gives sound up to block `until`, and request `epoch` shows the words that it was given as each of them is complete, as a recognizer does a moment after they are said: the
        /// moment that words are shown at is what the stretch that is heard again is told by (`Talk::stretch_from`).
        fn hear_and_show(&mut self, epoch: u64, until: u32) {
            let room = self.talk.rec.room;
            let ends: Vec<u32> = SAID.iter().map(|(start, _)| start + room + WORD).filter(|end| *end > self.next && *end <= until).collect();
            for end in ends {
                self.hear(end - self.next);
                self.says_so_far(epoch);
            }
            self.hear(until.saturating_sub(self.next));
        }

        /// The microphone gives sound up to block `until`, and request `epoch` shows each word `lag` blocks after it was said, as a recognizer that is slow to show them does: with where it heard the
        /// words in what it was given where `timed` (`Answer::Timed`), and with none where it was not.
        fn hear_and_show_late(&mut self, epoch: u64, until: u32, lag: u32, timed: bool) {
            let room = self.talk.rec.room;
            let first = self.given(epoch).blocks.first().copied().unwrap_or(0);
            for (k, (start, _)) in SAID.iter().enumerate() {
                let (end, shown_at) = (start + room + WORD, start + room + WORD + lag);
                if shown_at > until {
                    break;
                }
                self.hear(shown_at.saturating_sub(self.next));
                let text = joined(SAID[..=k].iter().map(|(_, word)| *word));
                let answer = if timed {
                    Answer::Timed { text, begins: BLOCK * (SAID[0].0 + room - first), ends: BLOCK * (end - first) }
                } else {
                    Answer::Words(text)
                };
                self.answer(epoch, answer);
            }
            self.hear(until.saturating_sub(self.next));
        }

        /// The talk's last words, if it has told them.
        fn last_words(&self) -> Option<&str> {
            self.told.iter().rev().find_map(|told| match told {
                Told::Said(words) => Some(words.as_str()),
                _ => None,
            })
        }
    }

    /// The first scene: the first phrase, the room, and the second phrase that begins at block 70, where the recognizer ended its first request without telling anyone yet.
    fn at_the_pause() -> Scene {
        let mut scene = Scene::new();
        scene.hear(70);
        scene.ends_at(1, 70);
        scene
    }

    #[test]
    fn a_second_phrase_that_begins_where_the_recognizer_ended_is_heard_from_its_first_word() {
        let mut scene = at_the_pause();
        // The second phrase has begun when the final of the first request comes.
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(42);
        scene.talk.stop();
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
        assert_eq!(scene.requests(), 2);
    }

    #[test]
    fn the_next_request_is_given_what_the_last_one_did_not_say_in_full_and_nothing_twice() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(42);
        // The last word of the first phrase ends at block 40: the second request begins there, and has every block after it once, in order.
        assert_eq!(scene.given(2).blocks, (40..120).collect::<Vec<_>>());
        // The first request is not given sound again once it said its last.
        assert_eq!(scene.given(1).blocks, (0..78).collect::<Vec<_>>());
        assert_eq!(scene.held(), 80, "what the first request said in full is let go of");
    }

    #[test]
    fn a_final_that_is_late_by_any_while_costs_no_word_and_repeats_none() {
        for late in [0, 1, 5, 13, 25, 40] {
            let mut scene = at_the_pause();
            scene.hear(late);
            scene.says_its_last(1);
            scene.hear(120 - 70 - late);
            scene.talk.stop();
            scene.says_its_last(2);
            assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()), "late by {late} blocks");
            let blocks = &scene.given(2).blocks;
            assert!(blocks.windows(2).all(|pair| pair[1] == pair[0] + 1), "no block is missed or given twice, late by {late}: {blocks:?}");
        }
    }

    #[test]
    fn a_request_begun_empty_after_the_final_loses_the_beginning_of_the_next_phrase() {
        // How a talk went on before the sound was held: the first request said its last words at the pause, and the request that was begun for the rest was given only what the microphone gave
        // from the moment that it was open, a few blocks after the final came.
        let first = Given { blocks: (0..78).collect(), deaf_from: Some(70), room: 0 };
        let after = Given { blocks: (90..120).collect(), deaf_from: None, room: 0 };
        let before = joined([first.text().as_str(), after.text().as_str()]);
        assert_eq!(before, format!("{FIRST} the door"), "the first words of the second phrase were gone");

        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(42);
        scene.talk.stop();
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
    }

    #[test]
    fn the_talk_goes_on_over_each_pause_the_same_way() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(72);
        // The second request ends by itself at the second pause (block 150), and says so a few blocks late.
        scene.ends_at(2, 150);
        scene.hear(8);
        assert_eq!(scene.given(2).blocks.last(), Some(&157));
        scene.says_its_last(2);
        scene.hear(42);
        scene.talk.stop();
        scene.says_its_last(3);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND} {THIRD}").as_str()));
        assert_eq!(scene.given(3).blocks, (110..200).collect::<Vec<_>>());
        assert_eq!(scene.told.iter().filter(|told| matches!(told, Told::Said(_))).count(), 1, "the words are told as the last once");
    }

    #[test]
    fn the_words_told_are_those_of_the_whole_talk_and_the_same_ones_are_not_told_twice() {
        let mut scene = at_the_pause();
        scene.says_so_far(1);
        scene.says_so_far(1);
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(10);
        scene.says_so_far(2);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Words(format!("{FIRST} and"))]);
    }

    #[test]
    fn a_stop_before_a_late_final_tells_what_it_said_and_does_not_give_the_held_sound_to_another_request() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.talk.stop();
        // Mended to the new fact: what is held stays at the stop, for the one hearing again of a request that shows words and says none as its last, and is let go of when the last words are told.
        assert_eq!(scene.held(), 78, "what was held for a restart waits for the last words");
        assert_eq!(scene.talk.rec.ended, vec![1]);
        scene.says_its_last(1);
        assert_eq!(scene.last_words(), Some(FIRST));
        assert_eq!(scene.requests(), 1, "nothing is begun after a stop");
        // A tap that was still in flight gives sound that nobody takes.
        scene.hear(5);
        assert_eq!(scene.given(1).blocks.len(), 78);
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_stop_asks_the_request_that_is_running_for_its_last_words() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(10);
        scene.talk.stop();
        assert_eq!(scene.talk.rec.ended, vec![2]);
        // Mended to the new fact: what is held stays until the last words are told (a request that shows words and says none as its last is heard again over it).
        assert_eq!(scene.held(), 48);
        assert!(scene.last_words().is_none(), "the last words are the request's to say");
        scene.says_its_last(2);
        assert_eq!(scene.held(), 0, "and it is let go of when they are");
    }

    /// The system ends a request that showed words with no words as its last: how a request that was heard goes silent when it is asked for its last words.
    fn says_nothing_as_its_last(scene: &mut Scene, epoch: u64) {
        scene.answer(epoch, Answer::Final { text: String::new(), covered: None });
    }

    #[test]
    fn a_request_that_showed_words_and_says_none_as_its_last_when_asked_is_heard_again_over_all_it_was_given() {
        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        // Nothing is told of it: the words that were shown are not the talk's last. It is asked once more, over the sound from the first that it was given, and is told that no more comes.
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string())]);
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.given(2).blocks, (0..40).collect::<Vec<_>>());
        assert_eq!(scene.talk.rec.ended, vec![1, 2]);
        scene.says_its_last(2);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Said(FIRST.to_string())]);
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn words_that_a_request_showed_are_never_told_as_the_last_when_it_says_none_the_second_time_either() {
        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.requests(), 2, "it is heard again once, and a talk is never a loop");
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Said(String::new())]);
        assert_eq!(scene.held(), 0);
        // Late answers of either request change nothing.
        scene.says_its_last(2);
        scene.says_its_last(1);
        assert_eq!(scene.told.len(), 2);
    }

    /// The blocks that the reach before the moment of the first words and the moment after the last make.
    fn reach_and_tail() -> (u32, u32) {
        ((ONSET_REACH.as_millis() / BLOCK.as_millis()) as u32, (TAIL.as_millis() / BLOCK.as_millis()) as u32)
    }

    /// A talk that showed the three phrases (blocks 100 to 280) as they were said, and was asked for its last words after three seconds more of the room: the request says none as its last, and the
    /// hearing at the stop is begun and waits for what it says.
    fn at_the_stop_with_all_shown() -> Scene {
        let mut scene = Scene::after_room(100);
        scene.hear_and_show(1, 280);
        scene.hear(160);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.talk.rec.closed, vec![2], "the hearing at the stop is begun");
        scene
    }

    #[test]
    fn the_hearing_at_the_stop_is_given_the_words_from_before_they_were_first_shown_and_none_of_the_long_quiet_that_came_before() {
        // The call that lost the beginning of a phrase: twenty-seven seconds of room, the three phrases with a pause between them (blocks 1350 to 1530), and three seconds more of the room that the
        // pause and the grace of a conversation wait through before the last words are asked for. The words are shown as they are said.
        let mut scene = Scene::after_room(1350);
        scene.hear_and_show(1, 1530);
        scene.hear(160);
        let all = format!("{FIRST} {SECOND} {THIRD}");
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        let (reach, tail) = reach_and_tail();
        let given = &scene.given(2).blocks;
        // The first word was complete, and shown, at block 1360, and the last at 1530.
        assert_eq!(given, &(1360 - reach..1530 + tail).collect::<Vec<_>>(), "from the reach before the moment of the first words to a moment after the last, and none of the quiet before");
        assert!((1350..1530).all(|block| given.contains(&block)), "every block of the words is given, the pauses between the phrases among them");
        assert_eq!(scene.talk.rec.closed, vec![2], "a request that is given its sound at once, of its own");
        assert_eq!(scene.talk.rec.ended, vec![1, 2], "and is told that no more comes");
        assert_eq!(scene.told.last(), Some(&Told::Words(all.clone())));
        assert!(scene.last_words().is_none(), "none of what it shows is told as the last before it says its last");
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(all.as_str()), "and the first word of the first phrase is in it");
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_quiet_before_the_first_words_that_is_shorter_than_the_reach_is_given_whole_and_what_the_call_waits_through_after_the_last_is_not() {
        let mut scene = at_the_stop_with_all_shown();
        let (_, tail) = reach_and_tail();
        assert_eq!(scene.given(2).blocks, (0..280 + tail).collect::<Vec<_>>());
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND} {THIRD}").as_str()));
    }

    #[test]
    fn the_first_syllable_of_a_long_phrase_is_heard_again_at_the_stop_over_a_quiet_that_is_longer_than_the_old_hold() {
        // The three phrases take 3.6 seconds, and the quiet after them 14.4: all of it was more than the ten seconds that were once held, and what was said first was let go of by then.
        let mut scene = Scene::new();
        scene.hear_and_show(1, 180);
        scene.hear(720);
        assert!(scene.held() > 500, "more than ten seconds are held");
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        let (_, tail) = reach_and_tail();
        assert_eq!(scene.given(2).blocks, (0..180 + tail).collect::<Vec<_>>(), "from the first block of the first word, and none of the long quiet after the last");
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND} {THIRD}").as_str()), "with every word of it, the first among them");
    }

    #[test]
    fn where_the_system_places_words_is_the_beginning_of_the_first_and_the_end_of_the_last_and_none_where_it_gave_no_times() {
        let ms = Duration::from_millis;
        assert_eq!(span([(10.5, 0.4), (11.0, 0.5), (12.25, 0.75)]), Some((ms(10_500), ms(13_000))));
        assert_eq!(span([(0.0, 0.5)]), Some((ms(0), ms(500))), "a first word at the very beginning of the sound is a time");
        assert_eq!(span([]), None, "no words, no place");
        assert_eq!(span([(10.5, 0.4), (0.0, 0.0)]), None, "a word with no time is the sign of a system that times only what it says in full, and the times of the others are not where they lie");
        for bad in [f64::NAN, f64::INFINITY, -1.0] {
            assert_eq!(span([(bad, 0.5)]), None, "{bad}");
            assert_eq!(span([(1.0, bad)]), None, "{bad}");
        }
        assert_eq!(span([(1e300, 1.0)]), None, "a number that is too long for a duration is no time, and brings no panic");
    }

    /// The blocks that the quiet before the first words and the quiet after the last make where the system timed the words.
    fn lead_and_tail_timed() -> (u32, u32) {
        ((LEAD_TIMED.as_millis() / BLOCK.as_millis()) as u32, (TAIL_TIMED.as_millis() / BLOCK.as_millis()) as u32)
    }

    #[test]
    fn a_hearing_at_the_stop_is_given_the_quiet_around_the_words_that_the_system_timed_and_not_as_long_as_they_took_to_be_shown() {
        // The three phrases lie in blocks 100 to 280, and the system shows each word forty blocks (800 ms) after it was said, which is how a recognizer that is slow to show its words is: it says where
        // it heard them, and then the quiet after the last of them is a moment, and not the forty blocks that the last words took to come.
        let mut scene = Scene::after_room(100);
        scene.hear_and_show_late(1, 320, 40, true);
        scene.hear(160);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        let (lead, tail) = lead_and_tail_timed();
        assert_eq!(scene.given(2).blocks, (100 - lead..280 + tail).collect::<Vec<_>>(), "from a moment before where the first word lies to a moment after where the last does");
        assert!(scene.told.contains(&Told::Words(format!("{FIRST} {SECOND} {THIRD}"))), "the words that were timed are shown as any are");
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND} {THIRD}").as_str()));
    }

    #[test]
    fn the_same_words_shown_with_no_times_are_heard_again_over_the_stretch_that_their_showing_tells() {
        let mut scene = Scene::after_room(100);
        scene.hear_and_show_late(1, 320, 40, false);
        scene.hear(160);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        let (reach, tail) = reach_and_tail();
        // The first word was shown at block 150 and the last at 320.
        assert_eq!(scene.given(2).blocks, (0..320 + tail).collect::<Vec<_>>(), "the reach before the moment of the first, and a moment after the last: {reach} blocks before");
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND} {THIRD}").as_str()));
    }

    #[test]
    fn times_that_are_not_of_the_sound_that_there_is_are_not_the_stretch_and_the_showing_is() {
        let (reach, tail) = reach_and_tail();
        // A system that places its words twenty seconds into sound of which there are three has said where it heard nothing of this sound.
        let mut scene = Scene::after_room(100);
        scene.hear(150);
        scene.answer(1, Answer::Timed { text: FIRST.to_string(), begins: BLOCK * 1000, ends: BLOCK * 1010 });
        scene.hear(170);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.given(2).blocks, (0..150 + tail).collect::<Vec<_>>(), "the stretch is told by when the words were shown");

        // So has one that times only some of what it shows: the first words were shown at block 110 with no times, and the next are placed later than they were shown.
        let mut scene = Scene::after_room(100);
        scene.hear(110);
        scene.answer(1, Answer::Words(FIRST.to_string()));
        scene.hear(40);
        scene.answer(1, Answer::Timed { text: format!("{FIRST} and"), begins: BLOCK * 140, ends: BLOCK * 148 });
        scene.hear(170);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.given(2).blocks, (0..150 + tail).collect::<Vec<_>>(), "and so is the stretch of words whose times were no earlier than the first showing of them");

        // And one whose times put the words far before the moment that they were shown at, which is no lag of a recognizer that shows its words as it goes.
        let mut scene = Scene::after_room(100);
        scene.hear(400);
        scene.answer(1, Answer::Timed { text: FIRST.to_string(), begins: Duration::ZERO, ends: BLOCK * 10 });
        scene.hear(100);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.given(2).blocks, (400 - reach..400 + tail).collect::<Vec<_>>(), "words that were shown eight seconds after the times that were put on them are told by when they were shown");
    }

    #[test]
    fn a_hearing_at_the_stop_that_shows_words_and_says_none_as_its_last_says_none_whatever_it_showed() {
        // Mended to the new fact: the last that a hearing showed used to be its last words where it left out none of the words that were shown. Two results that agree are two results, and neither is
        // a last: only what a request says as its last is the talk's, and the talk that has none ends with none.
        let all = format!("{FIRST} {SECOND} {THIRD}");
        for shown in [all.clone(), format!("{SECOND} {THIRD}"), format!("{FIRST} {SECOND}"), THIRD.to_string(), format!("{all} please")] {
            let mut scene = at_the_stop_with_all_shown();
            let told = scene.told.len();
            // Its words come as results of their own: a first that is less, and then the ones that this case shows.
            scene.answer(2, Answer::Words(FIRST.to_string()));
            scene.answer(2, Answer::Words(shown.clone()));
            assert_eq!(scene.told.len(), told, "none that it shows are told while it hears");
            says_nothing_as_its_last(&mut scene, 2);
            assert_eq!(scene.told.last(), Some(&Told::Said(String::new())), "what it showed, `{shown}`, is no last words, and the talk ends with none");
            assert_eq!(scene.told.iter().rev().nth(1), Some(&Told::Words(all.clone())), "and the words that the live request showed are the person's, with their beginning");
            assert!(scene.told.iter().all(|told| !matches!(told, Told::Said(words) if !words.is_empty())), "no part of the phrase is sent, and none of it twice");
            assert_eq!(scene.requests(), 2, "and nothing is heard a third time");
            assert_eq!(scene.held(), 0);
        }
    }

    #[test]
    fn two_results_that_agree_on_a_cut_beginning_and_a_negation_that_is_not_finished_are_no_last_words_and_nothing_is_sent() {
        // The live request showed words that lack the beginning of the phrase and end on a negation that was never finished, it says none as its last, and the hearing at the stop shows the very same
        // words and says none as well: nothing says what the person meant by it, so nothing is sent, and the words are theirs to take in hand.
        let shown = "the lights and do not";
        let mut scene = Scene::after_room(100);
        scene.hear(200);
        scene.answer(1, Answer::Words(shown.to_string()));
        scene.hear(160);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.talk.rec.closed, vec![2], "the hearing at the stop is begun");
        scene.answer(2, Answer::Words(shown.to_string()));
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.told, vec![Told::Words(shown.to_string()), Told::Said(String::new())], "the words as they were shown are the person's, and none is the talk's");
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_request_that_is_not_the_hearing_at_the_stop_never_has_its_shown_words_taken_for_its_last() {
        // The live request showed all of them and says none: nothing is said by it, and the one hearing says what it hears.
        let mut scene = at_the_stop_with_all_shown();
        assert!(scene.last_words().is_none(), "the words that the live request showed are not told as the last");
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.told.last(), Some(&Told::Said(String::new())), "and a hearing that shows none and says none says none");
    }

    #[test]
    fn the_first_words_of_a_recognizer_that_is_slow_to_show_them_are_heard_again_while_it_shows_them_within_the_reach() {
        // Its first words come three seconds after they were said, which is 150 blocks: all that was said by then is in the first words that it shows.
        let mut scene = Scene::after_room(1350);
        scene.hear(1350 + 150);
        scene.says_so_far(1);
        scene.hear_and_show(1, 1530);
        scene.hear(160);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        let (reach, _) = reach_and_tail();
        assert_eq!(scene.given(2).blocks.first(), Some(&(1500 - reach)), "the reach is from the moment that the words were shown, and the first word is within it");
        assert!(scene.given(2).blocks.contains(&1350));
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND} {THIRD}").as_str()));
    }

    #[test]
    fn a_hearing_at_the_stop_that_lacks_the_first_words_because_they_were_shown_too_late_is_not_sent() {
        // A recognizer that shows its first words five seconds after they were said, which is more than the reach: what the hearing at the stop is given begins after them, and what it says is the rest
        // of the phrase. That is less than was said, and it is never sent as if it were all of it: the words that were shown are the person's.
        let mut scene = Scene::after_room(1350);
        scene.hear(1350 + 250);
        scene.says_so_far(1);
        scene.hear(40);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        let all = format!("{FIRST} {SECOND} {THIRD}");
        assert!(!scene.given(2).blocks.contains(&1350), "the first word is not given: it was shown too late for the reach");
        scene.says_its_last(2);
        assert_eq!(scene.told.last(), Some(&Told::Said(String::new())), "what it says lacks the beginning: nothing is said in full");
        assert_eq!(scene.told.iter().rev().nth(1), Some(&Told::Words(all)), "and the words as they were shown, with their beginning, are the last that was told");
        assert!(scene.told.iter().all(|told| !matches!(told, Told::Said(words) if !words.is_empty())));
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_hearing_at_the_stop_that_says_less_than_was_shown_is_not_the_talks_words_and_the_words_that_were_shown_are_the_persons() {
        let shown = format!("{FIRST} {SECOND} {THIRD}");
        for less in [
            THIRD.to_string(),
            FIRST.to_string(),
            "turn it".to_string(),
            "on the lights and open the door now run it".to_string(),
            "turn on the lights and open the door now run".to_string(),
            format!("{SECOND} {THIRD}"),
        ] {
            let mut scene = at_the_stop_with_all_shown();
            scene.answer(2, Answer::Final { text: less.clone(), covered: None });
            assert_eq!(scene.told.last(), Some(&Told::Said(String::new())), "`{less}` is less than was said, and it is not sent");
            assert_eq!(scene.told.iter().rev().nth(1), Some(&Told::Words(shown.clone())), "`{less}` does not take back what was shown");
            assert!(scene.told.iter().all(|told| !matches!(told, Told::Said(words) if !words.is_empty())));
            assert_eq!(scene.requests(), 2, "and it is not heard a third time");
            assert_eq!(scene.held(), 0);
        }
    }

    #[test]
    fn a_hearing_at_the_stop_that_says_the_words_as_a_recognizer_writes_them_is_the_talks_last_words() {
        let shown = format!("{FIRST} {SECOND} {THIRD}");
        for said in [
            "Turn on the lights. And open the door. Now run it.".to_string(),
            format!("{shown} please"),
            "turn on the light and open the door now run it".to_string(),
            "turn on the lights open the door now run it".to_string(),
            "turn on the lights and open the door now ran it".to_string(),
        ] {
            let mut scene = at_the_stop_with_all_shown();
            scene.answer(2, Answer::Final { text: said.clone(), covered: None });
            assert_eq!(scene.told.last(), Some(&Told::Said(said.clone())), "`{said}` is as much as was shown, in other words or with marks: it is what was said");
        }
    }

    #[test]
    fn a_hearing_at_the_stop_that_says_less_of_the_second_phrase_does_not_send_the_first_alone() {
        // The first phrase was said in full at the pause; the second was shown, its request says none as its last, and the hearing at the stop says the end of it only.
        let mut scene = Scene::new();
        scene.hear_and_show(1, 70);
        scene.ends_at(1, 70);
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear_and_show(2, 120);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.given(3).blocks, (40..120).collect::<Vec<_>>(), "the second phrase is heard again from where the first was said in full");
        scene.answer(3, Answer::Final { text: "the door".to_string(), covered: None });
        assert_eq!(scene.told.last(), Some(&Told::Said(String::new())), "less than was said of the second phrase is no last words, and nothing is sent of the first alone");
        assert_eq!(scene.told.iter().rev().nth(1), Some(&Told::Words(format!("{FIRST} {SECOND}"))), "both phrases, as shown, are the person's");
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_request_that_hears_again_in_the_middle_of_the_talk_is_not_held_to_what_was_shown_and_the_talk_goes_on() {
        // Only the hearing at the stop is: in the middle of a talk the person goes on, and a talk that ended at a pause would leave out what they say next.
        let mut scene = Scene::new();
        scene.hear_and_show(1, 120);
        scene.fails(1, "No speech detected", true);
        assert_eq!(scene.requests(), 2, "the words were shown and the request failed: they are heard again, from the first of them");
        scene.answer(2, Answer::Final { text: SECOND.to_string(), covered: Some(BLOCK * 110) });
        assert_eq!(scene.requests(), 3, "what it said in full is the talk's so far, and the talk goes on over a request of its own");
        assert!(scene.told.iter().all(|told| !matches!(told, Told::Said(_) | Told::Failed(_))), "and nothing is told as the last");
    }

    #[test]
    fn the_stretch_that_is_heard_again_is_told_by_the_words_that_no_request_has_said_in_full_and_not_by_the_ones_before() {
        // The first phrase is said in full at the pause. The person waits eighteen seconds, and the words come again: the request that has them is the one that is heard again.
        let mut scene = Scene::new();
        scene.hear_and_show(1, 70);
        scene.ends_at(1, 70);
        scene.hear(8);
        scene.talk.rec.room = 1000;
        scene.says_its_last(1);
        scene.hear_and_show(2, 1180);
        scene.hear(100);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        let (reach, tail) = reach_and_tail();
        assert_eq!(scene.given(3).blocks, (1010 - reach..1180 + tail).collect::<Vec<_>>(), "from the reach before the words that were shown last, and not from the first of the talk");
        scene.says_its_last(3);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {FIRST} {SECOND} {THIRD}").as_str()));
    }

    #[test]
    fn the_moment_that_a_request_shows_words_it_hears_again_is_not_the_moment_that_they_were_said() {
        // The first request shows the first phrase as it is said, and fails as the recognizer's own end. The one that hears it again is given all of it at once and shows it when it is begun.
        let mut scene = Scene::after_room(300);
        scene.hear_and_show(1, 340);
        scene.hear(260);
        scene.fails(1, "No speech detected", true);
        let (reach, tail) = reach_and_tail();
        assert_eq!(scene.given(2).blocks.first(), Some(&(310 - reach)), "it hears from the reach before the first words were shown");
        scene.says_so_far(2);
        scene.hear(40);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        // Mended to the new fact: it ends a moment after the last words were shown (block 600) as the tail is now, which is shorter than the 600 milliseconds that this line ended it at.
        assert_eq!(scene.given(3).blocks, (310 - reach..600 + tail).collect::<Vec<_>>(), "and the hearing at the stop is begun from there too, and not from the moment that the words came again");
        scene.says_its_last(3);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND} {THIRD}").as_str()));
    }

    #[test]
    fn the_words_that_a_request_shows_as_it_hears_again_and_goes_on_listening_are_given_to_the_hearing_at_the_stop() {
        let mut scene = Scene::new();
        scene.hear_and_show(1, 70);
        scene.fails(1, "No speech detected", true);
        scene.hear_and_show(2, 120);
        scene.hear(40);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        let (_, tail) = reach_and_tail();
        assert_eq!(scene.given(3).blocks, (0..110 + tail).collect::<Vec<_>>(), "to a moment after the last words that the request that went on listening showed, and not after the first request's");
        scene.says_its_last(3);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
    }

    #[test]
    fn what_a_hearing_leaves_out_of_the_words_that_were_shown_is_the_end_of_them_or_the_beginning_or_few_of_them() {
        for (shown, said, out) in [
            ("turn on the lights", "turn on the lights", false),
            ("turn on the lights", "Turn on the lights.", false),
            ("turn on the lights", "on the lights", true),
            ("turn on the lights", "turn on the", true),
            ("turn on the lights", "turn lights", true),
            ("turn on the lights now", "turn on lights now", false),
            ("turn on the lights", "turn on the light", false),
            ("turn on", "turn on the lights", false),
            ("", "turn on", false),
            ("turn on the lights", "", true),
            ("Включи свет в гостиной", "включи свет в гостиной.", false),
            ("Включи свет в гостиной", "Свет в гостиной.", true),
        ] {
            assert_eq!(leaves_out(shown, said), out, "`{said}` of `{shown}`");
        }
    }

    #[test]
    fn a_hearing_at_the_stop_that_says_none_is_the_end_and_the_words_that_were_shown_are_not_the_talks() {
        let mut scene = Scene::after_room(100);
        scene.hear_and_show(1, 280);
        scene.hear(120);
        let shown = format!("{FIRST} {SECOND} {THIRD}");
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.requests(), 2, "the words are heard once more at the stop, and never a third time");
        assert_eq!(scene.told.last(), Some(&Told::Said(String::new())), "what was shown never goes as what was said");
        assert_eq!(scene.told.iter().rev().nth(1), Some(&Told::Words(shown)));
        assert!(scene.told.iter().all(|told| !matches!(told, Told::Said(words) if !words.is_empty())));
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn the_hearing_at_the_stop_shows_no_words_as_it_goes() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        let told = scene.told.clone();
        // A system that gives it words anyway: they are not the talk's, and they are not what it says as its last.
        scene.answer(2, Answer::Words("on the".to_string()));
        scene.answer(2, Answer::Words(format!("{FIRST} and")));
        assert_eq!(scene.told, told);
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(FIRST));
    }

    #[test]
    fn a_request_that_heard_again_in_the_middle_of_the_talk_and_says_none_at_the_stop_is_heard_once_more() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.requests(), 2, "heard again in the middle of the talk, over a request that goes on listening");
        assert!(scene.talk.rec.closed.is_empty());
        scene.hear(10);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.requests(), 3, "and once more at the stop");
        assert_eq!(scene.talk.rec.closed, vec![3]);
        says_nothing_as_its_last(&mut scene, 3);
        assert_eq!(scene.requests(), 3, "which is the end of it");
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Said(String::new())]);
        // And one that says its words is the talk's last.
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        scene.hear(10);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        scene.says_its_last(3);
        assert_eq!(scene.last_words(), Some(FIRST));
    }

    #[test]
    fn the_words_that_a_request_showed_are_not_replaced_by_the_end_of_them_or_by_other_words_while_the_sound_is_heard_again() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        // The hearing that lacks the first words of what was shown, and the one that makes other words of them, are not told: the beginning of what the person said is not lost to them.
        scene.answer(2, Answer::Words("on the lights".to_string()));
        scene.answer(2, Answer::Words("Turn on the lights".to_string()));
        scene.answer(2, Answer::Words(String::new()));
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string())]);
        scene.answer(2, Answer::Words(format!("{FIRST} and")));
        assert_eq!(scene.told.last(), Some(&Told::Words(format!("{FIRST} and"))), "the words that are the same and more are");
    }

    #[test]
    fn a_hearing_that_cannot_be_given_the_leave_at_the_stop_tells_why_and_never_the_shown_words() {
        let mut scene = Scene::after_room(100);
        scene.hear_and_show(1, 280);
        scene.hear(120);
        let shown = format!("{FIRST} {SECOND} {THIRD}");
        scene.talk.stop();
        scene.talk.rec.refused = Some("Speech Recognition is off".to_string());
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.told.last(), Some(&Told::Failed("Speech Recognition is off".to_string())));
        assert_eq!(scene.told.iter().rev().nth(1), Some(&Told::Words(shown)));
    }

    #[test]
    fn what_a_trace_says_of_an_answer_is_its_kind_and_length_and_never_its_words() {
        for answer in [
            Answer::Words("hunter2 the secret door".to_string()),
            Answer::Final { text: "hunter2 the secret door".to_string(), covered: Some(Duration::from_millis(1500)) },
            Answer::Failed { why: "hunter2 the secret door".to_string(), again: true },
        ] {
            let trace = format!("{:?}", trace_of(&answer));
            assert!(["hunter2", "secret", "door"].iter().all(|word| !trace.contains(word)), "the trace has the words: {trace}");
        }
        assert_eq!(trace_of(&Answer::Words("héllo".to_string())), ("showed_words", 5, 0));
        assert_eq!(trace_of(&Answer::Final { text: "héllo".to_string(), covered: Some(Duration::from_millis(1500)) }), ("said_in_full", 5, 1500));
        assert_eq!(trace_of(&Answer::Final { text: String::new(), covered: None }), ("said_in_full", 0, 0));
        assert_eq!(trace_of(&Answer::Failed { why: "x".to_string(), again: false }), ("failed", 0, 0));
        assert_eq!(trace_of(&Answer::Failed { why: "x".to_string(), again: true }), ("failed_as_its_own_end", 0, 0));
    }

    #[test]
    fn one_untimed_result_does_not_cut_the_rest_of_a_short_command_off_the_retry() {
        // The recognizer showed a prefix at 12 s, then failed at the stop at 14.1 s. The next words were still in the microphone buffers.
        for fails_again in [false, true] {
            let mut scene = Scene::after_room(560);
            scene.hear(600);
            scene.says_so_far(1);
            scene.hear(105);
            scene.talk.stop();
            scene.fails(1, "No speech detected", true);
            assert_eq!(scene.given(2).blocks, (400..705).collect::<Vec<_>>());
            if fails_again {
                scene.fails(2, "No speech detected", true);
                assert_eq!(scene.last_words(), None, "the preview must never stand in for a final answer");
            } else {
                scene.says_its_last(2);
                assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
            }
            assert_eq!(scene.requests(), 2);
            assert_eq!(scene.held(), 0);
        }
    }

    #[test]
    fn a_request_that_showed_words_and_fails_as_the_recognizers_own_end_when_asked_to_stop_is_heard_again() {
        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        scene.fails(1, "No speech detected", true);
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.talk.rec.ended, vec![1, 2]);
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(FIRST));
        // The second one fails the same way: the talk ends with the fault, and the words that were shown are not told as its words.
        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        scene.fails(1, "No speech detected", true);
        scene.fails(2, "No speech detected", true);
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Failed("No speech detected".to_string())]);
    }

    #[test]
    fn a_fault_and_a_request_that_showed_no_words_are_not_heard_again_when_asked_to_stop() {
        // A fault that is not the recognizer's own end is what it is.
        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        scene.fails(1, "The operation could not be completed", false);
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Failed("The operation could not be completed".to_string())]);
        // A request that showed nothing has nothing that was never said.
        let mut scene = Scene::new();
        scene.hear(40);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.told, vec![Told::Said(String::new())]);
        let mut scene = Scene::new();
        scene.hear(40);
        scene.talk.stop();
        scene.fails(1, "No speech detected", true);
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.told, vec![Told::Failed("No speech detected".to_string())]);
    }

    #[test]
    fn a_microphone_that_is_gone_and_a_leave_that_was_taken_back_leave_no_hearing_again_at_the_stop() {
        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        scene.talk.lost();
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.requests(), 1, "no sound is left to hear");
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Said(String::new())]);

        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        scene.talk.rec.refused = Some("Speech Recognition is off".to_string());
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Failed("Speech Recognition is off".to_string())]);

        let mut scene = Scene::new();
        scene.hear(40);
        scene.says_so_far(1);
        scene.talk.stop();
        scene.talk.rec.unavailable = true;
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Failed("not available".to_string())]);
    }

    #[test]
    fn a_request_that_showed_words_and_says_none_as_its_last_mid_talk_is_heard_again_from_its_first_sound() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        // Not the last moments only, as for a request that said nothing at all: everything that it was given, so that the words it showed are said.
        assert_eq!(scene.given(2).blocks, (0..78).collect::<Vec<_>>());
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string())], "the words that were shown are not taken back");
        scene.hear(42);
        scene.talk.stop();
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
        assert_eq!(scene.requests(), 2);
    }

    #[test]
    fn a_request_that_says_none_as_its_last_and_had_shown_none_is_begun_again_on_the_last_moments_only() {
        let mut scene = Scene::after_room(300);
        scene.hear(305);
        says_nothing_as_its_last(&mut scene, 1);
        let first = 305 - (UNSURE.as_millis() / BLOCK.as_millis()) as u32;
        assert_eq!(scene.given(2).blocks, (first..305).collect::<Vec<_>>(), "a room that was heard is not heard again");
        assert!(scene.told.is_empty());
    }

    #[test]
    fn sound_that_is_heard_again_and_still_not_said_is_heard_once_more_as_at_the_stop_and_then_ends_the_talk_and_never_loops() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        assert_eq!(scene.requests(), 2);
        scene.says_so_far(2);
        says_nothing_as_its_last(&mut scene, 2);
        // Mended to the new fact (it said that a request that was begun to hear again is not followed by another like it, and that the talk ends with two requests): the words are heard once more over
        // the stretch that they lie in, by a request that is given it all at once, and where that says none too the talk ends and it is never heard a fourth time.
        assert_eq!(scene.talk.rec.closed, vec![3], "the hearing of the words alone is begun");
        assert_eq!(scene.requests(), 3);
        says_nothing_as_its_last(&mut scene, 3);
        assert_eq!(scene.requests(), 3, "and nothing is heard a fourth time");
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Said(String::new())], "the talk ends, and the words that were shown are the person's, not the talk's");
        assert_eq!(scene.held(), 0);
        scene.hear(5);
        assert_eq!(scene.given(3).blocks.len(), 60, "no sound is taken once the talk is over");
    }

    /// The first phrase, shown by the request and heard again by one that was given the quiet after it too: both say none as their last, and the second one is heard once more over the stretch of the words.
    fn heard_again_over_the_quiet() -> Scene {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        scene.says_so_far(2);
        says_nothing_as_its_last(&mut scene, 2);
        scene
    }

    #[test]
    fn words_that_a_hearing_again_says_none_of_in_the_middle_of_the_talk_are_heard_over_their_stretch_and_the_talk_goes_on_after_them() {
        let mut scene = heard_again_over_the_quiet();
        assert_eq!(scene.talk.rec.closed, vec![3], "heard once more, by a request of its own");
        assert_eq!(scene.given(3).blocks, (0..60).collect::<Vec<_>>(), "over what was held, all at once");
        assert_eq!(scene.talk.rec.ended, vec![3], "and told that no more comes, which no other request was told: they ended by themselves");
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string())], "none of it is told yet");
        // The second phrase comes while that request is heard: it takes none of it, and what it did not take is held.
        scene.hear(60);
        assert_eq!(scene.given(3).blocks.len(), 60, "a request that was told that no more comes takes no more sound");
        scene.says_its_last(3);
        assert_eq!(scene.requests(), 4, "the talk goes on listening over a request of its own");
        assert_eq!(scene.given(4).blocks, (40..120).collect::<Vec<_>>(), "from where the words that were said in full end, with the second phrase from its first word and nothing twice");
        scene.talk.stop();
        scene.says_its_last(4);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
        assert_eq!(scene.told.iter().filter(|told| matches!(told, Told::Said(_))).count(), 1, "the words are told as the last once");
        assert_eq!(scene.talk.rec.ended, vec![3, 4], "and no request is told twice that no more comes");
    }

    #[test]
    fn a_stop_while_the_words_are_heard_once_more_waits_for_them_and_ends_with_what_they_say() {
        let mut scene = heard_again_over_the_quiet();
        scene.talk.stop();
        assert_eq!(scene.talk.rec.ended, vec![3], "the request that was told already is not told again");
        assert!(scene.last_words().is_none(), "the last words are what that request says");
        scene.says_its_last(3);
        assert_eq!(scene.last_words(), Some(FIRST));
        assert_eq!(scene.requests(), 3, "nothing is begun after a stop");
    }

    #[test]
    fn the_words_heard_once_more_in_the_middle_of_the_talk_that_a_leave_taken_back_cannot_begin_end_the_talk_with_why() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        scene.says_so_far(2);
        scene.talk.rec.refused = Some("speech recognition is off".to_string());
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Failed("speech recognition is off".to_string())]);
    }

    /// The talk of a recognizer whose first request ends at block 70 and tells its final `wait` blocks after that, and whose second request then fails with no words 60 blocks later: the blocks that the
    /// request begun after that failure is given.
    fn after_a_late_end_and_a_failure(wait: u32) -> Vec<u32> {
        let mut scene = at_the_pause();
        scene.hear(wait);
        scene.says_its_last(1);
        scene.hear(60);
        scene.fails(2, "no speech detected", true);
        assert_eq!(scene.requests(), 3, "a request that heard nothing is begun again");
        scene.given(3).blocks.clone()
    }

    #[test]
    fn a_request_that_fails_with_no_words_is_begun_again_over_as_far_back_as_the_recognizer_was_seen_to_be_late() {
        let blocks_in = |span: Duration| (span.as_millis() / BLOCK.as_millis()) as u32;
        // The words of the first phrase end at block 40, and the first request ends at block 70.
        // A final soon after that: the recognizer was not seen to be late for long, so the new request is given the usual stretch of the newest sound.
        let blocks = after_a_late_end_and_a_failure(8);
        assert_eq!(blocks.len() as u32, blocks_in(UNSURE));
        assert_eq!(blocks.last(), Some(&(70 + 8 + 60 - 1)), "up to the newest sound");
        // A final 120 blocks after that: the recognizer was late by all that came after the words it said in full, and the new request is given that, in order and none twice.
        let blocks = after_a_late_end_and_a_failure(120);
        let late = 70 + 120 - 40;
        assert_eq!(blocks.len() as u32, late);
        assert_eq!(blocks.first(), Some(&(70 + 120 + 60 - late)));
        assert!(blocks.windows(2).all(|pair| pair[1] == pair[0] + 1), "in order, none twice");
        // A final later than any recognizer is waited for: no further back than the most.
        let blocks = after_a_late_end_and_a_failure(300);
        assert_eq!(blocks.len() as u32, blocks_in(MOST_UNSURE));
    }

    #[test]
    fn a_stop_before_the_late_final_of_a_request_that_the_system_had_ended_hears_the_sound_that_came_after_it_ended() {
        let mut scene = at_the_pause();
        scene.hear(50);
        // The system says that the request ended by itself before the last words were asked for: the second phrase, which came after, was heard by nobody.
        scene.talk.rec.over = true;
        scene.talk.stop();
        scene.says_its_last(1);
        assert_eq!(scene.talk.rec.closed, vec![2], "the sound after what it said in full is heard, once");
        assert_eq!(scene.given(2).blocks, (40..120).collect::<Vec<_>>(), "from where its words end, with the second phrase from its first word");
        assert!(scene.last_words().is_none(), "the last words are what that says");
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
        assert_eq!(scene.told.iter().filter(|told| matches!(told, Told::Said(_))).count(), 1);
        assert_eq!(scene.requests(), 2, "and nothing is heard a third time");
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn what_the_hearing_after_a_request_that_ended_before_the_stop_says_none_of_is_not_a_reason_to_lose_what_was_said_before() {
        let mut scene = at_the_pause();
        scene.hear(50);
        scene.talk.rec.over = true;
        scene.talk.stop();
        scene.says_its_last(1);
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.last_words(), Some(FIRST), "what was said in full is the talk's, and nothing was shown after it");
        assert_eq!(scene.requests(), 2);
        // A recognizer that cannot say whether a request ended (the default) is taken to have heard to the end: nothing is heard after its words.
        let mut scene = at_the_pause();
        scene.hear(50);
        scene.talk.stop();
        scene.says_its_last(1);
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.last_words(), Some(FIRST));
    }

    #[test]
    fn what_was_said_in_full_is_not_sent_alone_when_the_words_after_it_were_shown_and_never_said() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(42);
        scene.says_so_far(2);
        assert_eq!(scene.told.last(), Some(&Told::Words(format!("{FIRST} {SECOND}"))));
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        says_nothing_as_its_last(&mut scene, 3);
        // Mended to the new fact: the words after the first phrase were taken back from what was shown, and the talk ended with the phrase that was said in full, which sent a part of what the person
        // said as if it were the whole. Now the words stay as they were shown, and the talk ends with none.
        assert_eq!(&scene.told[scene.told.len() - 2..], [Told::Words(format!("{FIRST} {SECOND}")), Told::Said(String::new())]);
        assert!(scene.told.iter().all(|told| !matches!(told, Told::Said(words) if !words.is_empty())), "no part of the phrase is sent");
        assert_eq!(scene.requests(), 3);
    }

    #[test]
    fn words_shown_after_a_phrase_that_was_said_in_full_are_not_said_by_a_hearing_that_shows_the_same_words_and_says_none() {
        // The phrase before the pause was said in full; the words after it, which the person said, were shown by the request that followed and it says none as its last, and the hearing at the stop
        // shows the very same words and says none too. The first phrase is a part of what was said and is not sent alone, and the two results that agree do not make the rest a last.
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(42);
        scene.says_so_far(2);
        scene.talk.stop();
        says_nothing_as_its_last(&mut scene, 2);
        assert_eq!(scene.talk.rec.closed, vec![3], "the hearing at the stop is begun over what was shown and not said");
        scene.answer(3, Answer::Words(SECOND.to_string()));
        says_nothing_as_its_last(&mut scene, 3);
        assert_eq!(&scene.told[scene.told.len() - 2..], [Told::Words(format!("{FIRST} {SECOND}")), Told::Said(String::new())], "both phrases, as they were shown, are the person's");
        assert!(scene.told.iter().all(|told| !matches!(told, Told::Said(words) if !words.is_empty())), "and no part of them is sent");
        assert_eq!(scene.requests(), 3, "and nothing is heard a fourth time");
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn the_words_that_were_shown_are_not_cut_short_while_the_sound_is_heard_again() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        scene.answer(2, Answer::Words("turn on".to_string()));
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string())], "the second request has not come to them yet");
        scene.answer(2, Answer::Words(format!("{FIRST} and")));
        assert_eq!(scene.told.last(), Some(&Told::Words(format!("{FIRST} and"))), "and what it makes of the sound when it has is told");
        // A request that was not begun to hear again says what it says.
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.answer(2, Answer::Words("and".to_string()));
        assert_eq!(scene.told.last(), Some(&Told::Words(format!("{FIRST} and"))));
    }

    #[test]
    fn a_request_that_hears_sound_again_and_says_its_last_at_once_is_not_taken_for_one_that_ends_at_once() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        says_nothing_as_its_last(&mut scene, 1);
        // It answers in the very moment that it was begun, as a recognizer does that is given seconds of sound at once.
        scene.says_its_last(2);
        assert_eq!(scene.requests(), 3, "the talk goes on over a third request");
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string())]);
        // One that fails is the end of it, however soon.
        let mut scene = Scene::new();
        scene.hear(60);
        scene.says_so_far(1);
        scene.fails(1, "Speech recognition was interrupted", true);
        scene.fails(2, "Speech recognition was interrupted", true);
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.told, vec![Told::Words(FIRST.to_string()), Told::Failed("Speech recognition was interrupted".to_string())]);
    }

    #[test]
    fn a_cancelled_talk_lets_go_of_what_it_held_and_tells_nothing_more() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(10);
        let told = scene.told.clone();
        scene.talk.cancel();
        assert_eq!(scene.talk.rec.cancelled, vec![2]);
        assert_eq!(scene.held(), 0);
        scene.says_its_last(2);
        scene.fails(2, "late", false);
        scene.hear(5);
        assert_eq!(scene.told, told, "nothing is told after a cancel");
        assert_eq!(scene.given(2).blocks.len(), 48);
        assert_eq!(scene.requests(), 2);
    }

    #[test]
    fn the_next_talk_is_given_none_of_the_sound_that_a_cancelled_talk_held() {
        let mut first = at_the_pause();
        first.hear(8);
        first.says_its_last(1);
        first.hear(5);
        // A change of language, or anything else, ends the talk and begins another in its own.
        first.talk.cancel();
        let mut second = Scene::new();
        second.hear(3);
        assert_eq!(second.given(1).blocks, vec![0, 1, 2]);
        assert_eq!(first.held(), 0);
    }

    #[test]
    fn a_leave_that_was_taken_back_ends_the_talk_with_what_it_said_and_begins_nothing() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.talk.rec.refused = Some("Speech Recognition is off".to_string());
        scene.says_its_last(1);
        assert_eq!(scene.last_words(), Some(FIRST));
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.held(), 0);
        scene.hear(5);
        assert_eq!(scene.given(1).blocks.len(), 78, "no sound is taken once the talk is over");
    }

    #[test]
    fn a_leave_taken_back_where_nothing_was_said_tells_why() {
        let mut scene = Scene::after_room(300);
        scene.hear(305);
        scene.talk.rec.refused = Some("Speech Recognition is off".to_string());
        scene.fails(1, "Heard nothing", true);
        assert_eq!(scene.told, vec![Told::Failed("Speech Recognition is off".to_string())]);
        assert_eq!(scene.requests(), 1);
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_route_change_lets_go_of_the_held_sound_and_the_talk_ends_with_what_was_said_at_the_next_pause() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        // The second request has listened long enough for its end to be the end of what it was asked to hear.
        scene.hear(60);
        // The input was changed, and the system stopped the stream: nothing comes through it again.
        scene.talk.lost();
        assert_eq!(scene.held(), 0);
        scene.hear(5);
        assert_eq!(scene.given(2).blocks.len(), 98, "no sound comes from a microphone that is gone");
        scene.ends_at(2, 110);
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
        assert_eq!(scene.requests(), 2, "no request is begun on a microphone that is gone");
    }

    #[test]
    fn a_route_change_before_a_late_final_keeps_the_words_of_that_final() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.talk.lost();
        assert_eq!(scene.held(), 0);
        scene.says_its_last(1);
        assert_eq!(scene.last_words(), Some(FIRST));
        assert_eq!(scene.requests(), 1);
    }

    #[test]
    fn adopted_onset_survives_early_silence_and_a_stale_final() {
        for _ in 0..3 {
            let mut scene = Scene::new();
            scene.hear(24);
            scene.fails(1, &super::super::Trouble::NoSpeech.words().unwrap(), true);
            assert_eq!(scene.given(2).blocks, (0..24).collect::<Vec<_>>());
            scene.answer(1, Answer::Final { text: "obsolete".into(), covered: None });
            assert!(scene.told.is_empty());
            scene.hear(16);
            scene.talk.stop();
            scene.says_its_last(2);
            assert_eq!(scene.last_words(), Some(FIRST));
            assert_eq!(scene.held(), 0);
        }
    }

    #[test]
    fn immediate_silence_cannot_spin_or_restart_after_cancel() {
        let why = super::super::Trouble::NoSpeech.words().unwrap();
        for cancel in [false, true] {
            let mut scene = Scene::new();
            scene.hear(10);
            scene.fails(1, &why, true);
            if cancel {
                scene.talk.cancel();
            }
            scene.fails(2, &why, true);
            assert_eq!(scene.requests(), 2);
            assert_eq!(scene.held(), 0);
            assert_eq!(scene.told.is_empty(), cancel);
        }
    }

    #[test]
    fn a_request_that_ends_at_once_is_not_begun_again() {
        let mut scene = Scene::after_room(300);
        scene.hear(20);
        scene.fails(1, "Speech recognition was interrupted", true);
        assert_eq!(scene.told, vec![Told::Failed("Speech recognition was interrupted".to_string())]);
        assert_eq!(scene.requests(), 1, "a fault is not a loop");
    }

    #[test]
    fn a_fault_that_is_not_the_recognizers_own_end_is_told_and_not_begun_again() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(60);
        scene.fails(2, "The operation could not be completed", false);
        assert_eq!(scene.last_words(), Some(FIRST), "what was said in full is the talk's last words");
        assert_eq!(scene.requests(), 2);
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_failure_with_nothing_said_before_it_is_told_as_it_was() {
        let mut scene = Scene::after_room(300);
        scene.hear(60);
        scene.talk.stop();
        scene.fails(1, "Heard nothing", true);
        assert_eq!(scene.told, vec![Told::Failed("Heard nothing".to_string())]);
        assert_eq!(scene.requests(), 1, "no request is begun after a stop");
    }

    #[test]
    fn a_recognizer_that_heard_nothing_is_begun_again_on_the_last_moments_only() {
        let mut scene = Scene::after_room(300);
        scene.hear(305);
        scene.ends_at(1, 300);
        scene.fails(1, "Heard nothing", true);
        let given = &scene.given(2).blocks;
        let first = 305 - (UNSURE.as_millis() / BLOCK.as_millis()) as u32;
        assert_eq!(given, &(first..305).collect::<Vec<_>>(), "the room that it heard is not given again, and the first word that it did not is");
        scene.hear(105);
        scene.talk.stop();
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
    }

    #[test]
    fn a_request_whose_service_went_is_begun_again_on_all_it_was_given_when_it_had_not_said_its_words() {
        let mut scene = Scene::new();
        scene.hear(60);
        scene.answer(1, Answer::Words("turn on".to_string()));
        scene.fails(1, "Speech recognition was interrupted", true);
        assert_eq!(scene.given(2).blocks, (0..60).collect::<Vec<_>>());
        scene.hear(60);
        scene.talk.stop();
        scene.says_its_last(2);
        assert_eq!(scene.last_words(), Some(format!("{FIRST} {SECOND}").as_str()));
        assert_eq!(scene.told.first(), Some(&Told::Words("turn on".to_string())));
    }

    #[test]
    fn the_answer_of_a_request_that_was_let_go_of_changes_nothing() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        scene.hear(10);
        let told = scene.told.clone();
        scene.answer(1, Answer::Words("something that is not there".to_string()));
        scene.fails(1, "late", false);
        scene.says_its_last(1);
        scene.answer(7, Answer::Words("a request that never was".to_string()));
        assert_eq!(scene.told, told);
        assert_eq!(scene.requests(), 2);
        scene.says_so_far(2);
        assert_eq!(scene.told.len(), told.len() + 1, "the request that is running still answers");
    }

    #[test]
    fn what_is_held_never_passes_the_most_and_a_final_that_reaches_back_further_gives_what_is_there() {
        let mut scene = Scene::new();
        // A minute of sound with no pause in it.
        scene.hear(3000);
        assert!(scene.talk.held.kept <= MOST_HELD);
        assert!(scene.held() as u32 <= (MOST_HELD.as_millis() / BLOCK.as_millis()) as u32 + 1);
        scene.ends_at(1, 3000);
        scene.answer(1, Answer::Final { text: "all of it".to_string(), covered: Some(Duration::from_secs(1)) });
        let blocks = &scene.given(2).blocks;
        assert!(BLOCK * blocks.len() as u32 <= MOST_HELD, "no request is given more than the most that is held");
        assert_eq!(blocks.last(), Some(&2999));
        assert!(blocks.windows(2).all(|pair| pair[1] == pair[0] + 1));
    }

    #[test]
    fn a_final_that_says_it_covered_more_than_was_given_gives_the_next_request_nothing_old() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.answer(1, Answer::Final { text: FIRST.to_string(), covered: Some(Duration::from_secs(600)) });
        assert!(scene.given(2).blocks.is_empty());
        scene.hear(2);
        assert_eq!(scene.given(2).blocks, vec![78, 79]);
    }

    #[test]
    fn a_final_that_says_it_covered_the_longest_time_there_is_does_not_overflow_where_the_request_began_late() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.says_its_last(1);
        // The second request began at block 40, a little way into the talk, and what its final says it covered is added to that.
        scene.hear(60);
        scene.answer(2, Answer::Final { text: SECOND.to_string(), covered: Some(Duration::MAX) });
        assert_eq!(scene.requests(), 3, "the talk goes on over a third request");
        assert!(scene.given(3).blocks.is_empty(), "which is given nothing that was said before");
    }

    #[test]
    fn a_final_with_words_and_no_time_gives_the_next_request_the_last_moments_only() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.answer(1, Answer::Final { text: FIRST.to_string(), covered: None });
        let first = 78 - (UNSURE.as_millis() / BLOCK.as_millis()) as u32;
        assert_eq!(scene.given(2).blocks, (first..78).collect::<Vec<_>>());
    }

    #[test]
    fn a_request_that_cannot_be_begun_again_ends_the_talk_with_what_was_said() {
        let mut scene = at_the_pause();
        scene.hear(8);
        scene.talk.rec.unavailable = true;
        scene.says_its_last(1);
        assert_eq!(scene.last_words(), Some(FIRST));
        assert_eq!(scene.held(), 0);
    }

    #[test]
    fn a_talk_that_cannot_begin_is_over_and_holds_nothing() {
        let mut talk = Talk::new(Stand { unavailable: true, ..Stand::default() });
        assert_eq!(talk.start(Instant::now()), Err("not available".to_string()));
        assert_eq!(talk.held.pieces.len(), 0);
        talk.feed(3, BLOCK);
        assert_eq!(talk.held.pieces.len(), 0);
    }

    #[test]
    fn the_sound_that_a_watch_held_is_the_first_the_first_request_is_given() {
        let mut talk = Talk::new(Stand::default());
        talk.start(Instant::now()).expect("begins");
        // The first five are what the watch held, given as soon as the request has begun; the next four come from the microphone.
        for block in 0..9 {
            talk.feed(block, BLOCK);
        }
        assert_eq!(talk.rec.requests[0].blocks, (0..9).collect::<Vec<_>>(), "what was held, and then what comes, in order");
        assert_eq!(talk.now.as_ref().map(|now| now.origin), Some(Duration::ZERO), "the request's own time begins with the first of what the watch held");
    }

    #[test]
    fn how_far_the_words_reach_is_where_the_last_of_them_ends_and_never_a_number_that_is_no_time() {
        assert_eq!(reach([(0.5, 0.25), (1.0, 0.5), (0.0, 0.5)]), Some(Duration::from_millis(1500)), "the last to end, in whatever order they are given");
        assert_eq!(reach([]), None);
        assert_eq!(reach([(0.0, 0.0)]), None, "words that end where they begin, at the start, reach nowhere");
        assert_eq!(reach([(f64::NAN, 1.0), (2.0, 0.5)]), Some(Duration::from_millis(2500)), "a word with no time is not counted, and the others are");
        assert_eq!(reach([(f64::NAN, 1.0), (1.0, f64::INFINITY), (-3.0, 1.0)]), None);
        assert_eq!(reach([(1e30, 1.0)]), None, "a time that no duration can hold is no time, and no panic");
    }

    #[test]
    fn what_is_held_is_the_newest_stretch_and_a_piece_is_given_whole_where_a_time_falls_in_it() {
        let mut held = Held::new();
        for block in 0..10u32 {
            held.push(block, BLOCK);
        }
        let from = held.after(BLOCK * 3 + BLOCK / 2);
        assert_eq!(from.iter().map(|(block, _)| *block).collect::<Vec<_>>(), (3..10).collect::<Vec<_>>());
        assert_eq!(from[0].1, BLOCK * 3);
        held.release_to(BLOCK * 3);
        assert_eq!(held.pieces.front().map(|piece| piece.sound), Some(3));
        assert_eq!(held.kept, BLOCK * 7);
        held.clear();
        assert_eq!((held.pieces.len(), held.kept), (0, Duration::ZERO));
        assert_eq!(held.end, BLOCK * 10, "the talk's own time goes on");
    }

    #[test]
    fn the_words_of_a_talk_are_joined_with_one_space_and_none_of_nothing() {
        assert_eq!(joined(["", " Hello. ", "", "how are you"]), "Hello. how are you");
        assert_eq!(joined([]), "");
    }

    fn talk_that_is_shared(set: impl FnOnce(&mut Stand)) -> (Arc<Shared<Stand>>, Arc<Mutex<Vec<Told>>>) {
        let told = Arc::new(Mutex::new(Vec::new()));
        let sink = told.clone();
        let shared = Arc::new_cyclic(|me| {
            let mut stand = Stand { me: Some(me.clone()), ..Stand::default() };
            set(&mut stand);
            Shared::new(stand, move |what| locked(&sink).push(what))
        });
        (shared, told)
    }

    #[test]
    fn sound_that_comes_while_the_talk_is_busy_is_given_to_it_in_order_by_the_one_that_is_in_it() {
        let (shared, _) = talk_that_is_shared(|stand| stand.echoes = true);
        shared.with(|talk| talk.start(Instant::now()).expect("begins"));
        // The stand-in answers a call by calling the talk, from inside the call: the new sound waits, and is given right after, before the next that comes.
        shared.sound(1, BLOCK);
        shared.sound(2, BLOCK);
        assert_eq!(shared.with(|talk| talk.rec.requests[0].blocks.clone()), vec![1, 101, 2, 102]);
        assert!(locked(&shared.inbox).events.is_empty());
    }

    #[test]
    fn what_comes_while_the_owner_is_in_the_talk_is_given_when_it_lets_go() {
        let (shared, _) = talk_that_is_shared(|_| {});
        shared.with(|talk| talk.start(Instant::now()).expect("begins"));
        shared.with(|_| shared.sound(7, BLOCK));
        assert!(locked(&shared.inbox).events.is_empty(), "nothing waits for good");
        assert_eq!(shared.with(|talk| talk.rec.requests[0].blocks.clone()), vec![7]);
    }

    #[test]
    fn an_answer_that_the_system_gives_from_inside_the_call_that_begins_a_request_is_not_lost() {
        let (shared, told) = talk_that_is_shared(|stand| stand.answers_at_once = Some("hello".to_string()));
        shared.with(|talk| talk.start(Instant::now()).expect("begins"));
        assert_eq!(*locked(&told), vec![Told::Words("hello".to_string())]);
    }

    #[test]
    fn what_a_stop_follows_is_given_before_it_and_an_answer_after_it_is_the_last_words() {
        let (shared, told) = talk_that_is_shared(|_| {});
        shared.with(|talk| talk.start(Instant::now()).expect("begins"));
        shared.with(|_| {
            shared.sound(1, BLOCK);
            shared.sound(2, BLOCK);
        });
        shared.stop();
        shared.sound(3, BLOCK);
        shared.answer(1, Answer::Final { text: "hello".to_string(), covered: None });
        assert_eq!(shared.with(|talk| (talk.rec.requests[0].blocks.clone(), talk.rec.ended.clone())), (vec![1, 2], vec![1]));
        assert_eq!(*locked(&told), vec![Told::Said("hello".to_string())]);
    }

    #[test]
    fn handover_queues_the_entire_onset_before_a_synchronous_callback() {
        let (shared, _) = talk_that_is_shared(|stand| stand.echoes = true);
        shared.with(|talk| talk.start(Instant::now()).unwrap());
        shared.with(|talk| {
            shared.sound(0, Duration::ZERO);
            for piece in 1..=4 {
                shared.sound(piece, BLOCK);
            }
            assert!(talk.rec.requests[0].blocks.is_empty());
        });
        shared.sound(5, BLOCK);
        assert_eq!(shared.with(|talk| talk.rec.requests[0].blocks.clone()), [1, 2, 3, 4, 101, 102, 103, 104, 5, 105]);
        shared.cancel();
        assert_eq!(shared.with(|talk| talk.held.pieces.len()), 0);
    }

    #[test]
    fn cancellation_supersedes_a_queued_final_and_does_not_affect_the_next_talk() {
        let (old, told) = talk_that_is_shared(|_| {});
        old.with(|talk| talk.start(Instant::now()).expect("first start"));
        old.with(|_| {
            old.sound(1, BLOCK);
            old.stop();
            old.answer(1, Answer::Final { text: "obsolete".into(), covered: None });
            old.cancel();
            old.cancel();
        });
        let (next, heard) = talk_that_is_shared(|_| {});
        next.with(|talk| talk.start(Instant::now()).expect("next start"));
        old.answer(1, Answer::Final { text: "late".into(), covered: None });
        next.sound(2, BLOCK);
        next.stop();
        next.answer(1, Answer::Final { text: "fresh".into(), covered: None });
        assert!(locked(&told).is_empty());
        assert_eq!(old.with(|talk| talk.rec.cancelled.clone()), vec![1]);
        assert_eq!(*locked(&heard), vec![Told::Said("fresh".into())]);
    }

    #[test]
    fn a_cancel_and_a_lost_microphone_that_come_while_the_talk_is_busy_are_done_in_the_line_of_the_sound() {
        let (shared, _) = talk_that_is_shared(|_| {});
        shared.with(|talk| talk.start(Instant::now()).expect("begins"));
        shared.with(|_| {
            shared.sound(1, BLOCK);
            shared.lost();
            shared.sound(2, BLOCK);
        });
        assert_eq!(shared.with(|talk| (talk.rec.requests[0].blocks.clone(), talk.held.pieces.len())), (vec![1], 0));
        shared.with(|_| {
            shared.cancel();
            shared.sound(3, BLOCK);
        });
        assert!(locked(&shared.inbox).events.is_empty(), "nothing waits for good");
        assert_eq!(shared.with(|talk| (talk.rec.requests[0].blocks.clone(), talk.rec.cancelled.clone())), (vec![1], vec![1]));
    }

    #[test]
    fn sound_that_waits_for_a_talk_that_is_stalled_is_held_to_the_most_and_the_newest_is_given() {
        let (shared, _) = talk_that_is_shared(|_| {});
        shared.with(|talk| talk.start(Instant::now()).expect("begins"));
        let waited = (MOST_HELD.as_millis() / BLOCK.as_millis()) as u32;
        shared.with(|_| {
            // The recognizer does not answer for a long while, and the microphone goes on.
            for block in 0..waited * 3 {
                shared.sound(block, BLOCK);
            }
            assert!(locked(&shared.inbox).sound <= MOST_HELD);
            shared.stop();
        });
        let given = shared.with(|talk| talk.rec.requests[0].blocks.clone());
        assert_eq!(given, (waited * 2..waited * 3).collect::<Vec<_>>(), "the newest sound that waited, in order, and none out of it");
        assert_eq!(shared.with(|talk| talk.rec.ended.clone()), vec![1], "what is not sound is never let go of");
    }

    #[test]
    fn sound_from_many_threads_is_all_given_to_the_request_each_thread_in_its_own_order() {
        let (shared, _) = talk_that_is_shared(|_| {});
        shared.with(|talk| talk.start(Instant::now()).expect("begins"));
        // Eight seconds of sound in all: less than the most that is let wait, so that none is let go of however the threads run.
        let threads: Vec<_> = (0..4u32)
            .map(|thread| {
                let shared = shared.clone();
                std::thread::spawn(move || {
                    for piece in 0..100 {
                        shared.sound(thread * 1000 + piece, BLOCK);
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("a thread of sound");
        }
        assert!(locked(&shared.inbox).events.is_empty(), "no sound is left waiting for a thread that has gone");
        let blocks = shared.with(|talk| talk.rec.requests[0].blocks.clone());
        assert_eq!(blocks.len(), 400);
        for thread in 0..4u32 {
            let own: Vec<u32> = blocks.iter().copied().filter(|block| block / 1000 == thread).collect();
            assert_eq!(own, (0..100).map(|piece| thread * 1000 + piece).collect::<Vec<_>>());
        }
    }
}
