//! Telling a person who begins to speak from the room, and from a voice that leaks into the microphone, by the level alone.
//!
//! It is fed the microphone's level at about fifteen frames a second (`Heard::Level`) and keeps nothing else: no sound, no words, no recording. It says `Person` only when a stretch of
//! level that is well above what the room was is long enough, is made of enough frames and swings the way speech does; a click, a knock, a cough that is over before it is long enough, a
//! steady hum and a loud room are not that. It says `Leak` when what was heard before anyone spoke is already too loud to tell a person from, which is how a voice that comes back into the
//! microphone shows itself, and then the microphone is shut for the reply and the key or the button is the way (`Limit::Leaks`).
//!
//! What it cannot do: a level says how loud, not what. A person who speaks over a voice that leaks cannot be told from it, a person who is already talking when the watch opens looks
//! like a leak and is treated as one, and loud music that begins and swings like speech can pass for a person. It is a guard for a sound path that already keeps the voice out (`barge`),
//! not a way to cut in without one. Its numbers are those of a first guess, checked against synthetic levels only; they are to be tuned on real equipment before any way is proven.
//!
//! `Talking` is the other use of the same level: not whether a person begins to speak over a voice, but whether a person's own sound is still coming in a microphone that is open for a talk, so
//! that the end of the talk does not cut off a word or a phrase that is being said. It is as ready to take a short word for speech as `Onset` is slow to, because what it costs when it is
//! wrong is a moment of waiting, and what a word that is cut off costs is the word.
//!
//! Both are told the level a frame at a time, and both are made to live with what a real path does to it: levels that come together after the window looked away, and levels that never come.

use std::time::{Duration, Instant};

/// How far apart the microphone hands on its levels: the tap gives one for every third buffer of a thousand and twenty-four samples, about fifteen a second. Levels that come together were read
/// one frame apart, the last of them when they came, and not all at once.
pub const FRAME: Duration = Duration::from_millis(66);

/// The numbers of the guard.
#[derive(Clone, Debug)]
pub struct Tuning {
    /// How long the level is only learned from after the microphone opens: nothing is taken for a person in it.
    pub settle: Duration,
    /// A level is above the room when it is more than this many times the floor and more than `margin` over it.
    pub ratio: f32,
    pub margin: f32,
    /// How long a stretch above the room must last, and how many frames it must have, before it is taken for a person.
    pub confirm: Duration,
    pub frames: u32,
    /// A stretch is over when this long passed with no frame above the room.
    pub gap: Duration,
    /// The share of the frames of a stretch that must be above the room. Speech is loud in most of its frames and keys, knocks and a cough are loud in a few.
    pub density: f32,
    /// The least swing of a stretch (its highest level over its lowest) that speech has and a hum does not.
    pub swing: f32,
    /// How long a stretch may be steady before it is taken for the new room.
    pub steady: Duration,
    /// A floor above this is the voice (or a room that is too loud) in the microphone, when it lasts for `leak_for`.
    pub leak: f32,
    pub leak_for: Duration,
    /// How long the microphone may give no level at all before it is taken for dead.
    pub blind: Duration,
    /// What is kept of the sound before the first frame above the room, so that the first word of a person is not lost.
    pub preroll: Duration,
    /// The most that is ever kept.
    pub most_preroll: Duration,
    /// How long after a cut the words of the person are waited for. A cut that has none by then was made for a sound that was no person: the guard was wrong, and it is shut.
    pub words_within: Duration,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            settle: Duration::from_millis(150),
            ratio: 3.0,
            margin: 0.08,
            confirm: Duration::from_millis(100),
            frames: 3,
            gap: Duration::from_millis(250),
            density: 0.6,
            swing: 1.35,
            steady: Duration::from_millis(1500),
            leak: 0.15,
            leak_for: Duration::from_millis(400),
            blind: Duration::from_millis(1500),
            preroll: Duration::from_millis(500),
            most_preroll: Duration::from_millis(2000),
            words_within: Duration::from_secs(3),
        }
    }
}

/// What a level comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    Nothing,
    /// A person began to speak at `began` and has gone on long enough to be sure.
    Person { began: Instant },
    /// The voice is in the microphone, or the room is too loud to tell, and nobody can be told from it.
    Leak,
}

/// A stretch of levels above the room.
struct Stretch {
    /// The first frame above the room that was seen.
    began: Instant,
    /// Where a person who made the stretch is told to have begun: `began`, or the last frame that was seen before it where levels never came in between, since the first word may be in the hole.
    onset: Instant,
    last_hot: Instant,
    /// The frames above the room, and all the frames from the first of them to the last that is looked at.
    frames: u32,
    seen: u32,
    low: f32,
    high: f32,
    /// The sum of the levels, for what the new room is if the stretch turns out to be steady.
    sum: f32,
    count: u32,
}

impl Stretch {
    fn begin(level: f32, now: Instant, onset: Instant) -> Stretch {
        Stretch { began: now, onset, last_hot: now, frames: 1, seen: 1, low: level, high: level, sum: level, count: 1 }
    }

    /// A frame above the room.
    fn add(&mut self, level: f32, now: Instant) {
        self.last_hot = now;
        self.frames += 1;
        self.seen += 1;
        self.low = self.low.min(level);
        self.high = self.high.max(level);
        self.sum += level;
        self.count += 1;
    }

    /// A frame inside the stretch that is not above the room.
    fn skip(&mut self, level: f32) {
        self.seen += 1;
        self.low = self.low.min(level);
    }

    /// Confirm early only if two consecutive frames stay near the peak.
    /// A fading impact or a cough with alternating peaks can swing just as far.
    /// Give less distinct speech four frame intervals to establish itself.
    fn confirms(&self, previous: f32, level: f32, tuning: &Tuning) -> bool {
        let span = self.last_hot.saturating_duration_since(self.began);
        let sustained_peak = previous.min(level) * tuning.swing >= self.high;
        self.frames >= tuning.frames
            && self.frames as f32 >= self.seen as f32 * tuning.density
            && span >= tuning.confirm
            && self.high >= self.low.max(0.01) * tuning.swing
            && (sustained_peak || span >= FRAME * 4)
    }

    /// Whether the stretch has stayed this level for `lasted` and does not swing: a hum, and not speech.
    fn steady(&self, now: Instant, lasted: Duration, swing: f32) -> bool {
        now.saturating_duration_since(self.began) >= lasted && self.high < self.low.max(0.01) * swing
    }
}

pub struct Onset {
    tuning: Tuning,
    opened: Instant,
    floor: f32,
    last: Option<Instant>,
    stretch: Option<Stretch>,
    leaking_since: Option<Instant>,
    anchor: f32,
    previous_hot: f32,
    processed: bool,
    quiet_since: Option<Instant>,
}

/// How quickly the floor follows: slowly once it is settled, so that speech does not become the room.
const SETTLED_PACE: Duration = Duration::from_millis(2000);
/// How quickly it learns in the first moments.
const SETTLING_PACE: Duration = Duration::from_millis(150);

impl Onset {
    pub fn new(tuning: Tuning, now: Instant) -> Onset {
        Onset { tuning, opened: now, floor: 0.0, last: None, stretch: None, leaking_since: None, anchor: 0.0, previous_hot: 0.0, processed: false, quiet_since: None }
    }

    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// The microphone gave no level for longer than it may: it is taken for dead.
    pub fn starved(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last.unwrap_or(self.opened)) >= self.tuning.blind
    }

    /// How much of the sound before `now` the recognizer is to be given if a person began at `began`: from a little before the first frame above the room, and never more than the most.
    pub fn preroll(&self, began: Instant, now: Instant) -> Duration {
        (now.saturating_duration_since(began) + self.tuning.preroll).min(self.tuning.most_preroll)
    }

    /// Polling may return a whole utterance. Backdate the measurements,
    /// keeping the decision and the preroll deadline on the live clock.
    pub fn batch(&mut self, levels: &[f32], now: Instant) -> Sight {
        let start = self.last.unwrap_or(self.opened);
        let count = levels.len().max(1) as u32;
        let spacing = (now.saturating_duration_since(start) / count).min(FRAME);
        for (index, level) in levels.iter().enumerate() {
            let back = spacing * (count - 1 - index as u32);
            let at = now.checked_sub(back).unwrap_or(now).max(start);
            let sight = self.feed(*level, at);
            if sight != Sight::Nothing {
                return sight;
            }
        }
        Sight::Nothing
    }

    /// A processed watch can also supply independent words. Until a quiet
    /// baseline is established only those words may interrupt playback.
    pub(super) fn require_words(&mut self) {
        self.processed = true;
    }

    /// Takes the next level.
    pub fn feed(&mut self, level: f32, now: Instant) -> Sight {
        let level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 };
        let before = self.last;
        // Levels that come together were read a frame apart: no time between two of them is one frame and not none, which is for the very first alone (it sets the floor to itself).
        let dt = before.map_or(Duration::ZERO, |last| {
            let dt = now.saturating_duration_since(last);
            if dt.is_zero() { FRAME } else { dt }
        });
        // Levels that never came leave a hole, and no stretch that was begun goes across it.
        let unseen = before.filter(|_| dt >= self.tuning.gap);
        if unseen.is_some() {
            self.stretch = None;
        }
        self.last = Some(now);
        if self.processed && (unseen.is_some() || self.quiet_since.is_none_or(|since|
            now.saturating_duration_since(since) < self.tuning.settle))
        {
            if unseen.is_some() || level > self.tuning.leak {
                self.quiet_since = None;
            } else {
                self.quiet_since.get_or_insert(now);
            }
            // The local recognizer can open mid-syllable. Learn the troughs
            // immediately. Peaks can raise the estimate but only a sustained
            // loud floor without speech-like variation closes this watch.
            self.follow(level, dt, SETTLING_PACE);
            self.floor = self.floor.min(level);
            if unseen.is_some() || level > self.anchor * self.tuning.swing || self.anchor > level * self.tuning.swing {
                self.leaking_since = None;
                self.anchor = level;
            }
            return if self.leaks(now) { Sight::Leak } else { Sight::Nothing };
        }
        let settling = now.saturating_duration_since(self.opened) < self.tuning.settle;
        let hot = !settling && level > self.floor * self.tuning.ratio + self.tuning.margin;
        if settling {
            self.follow(level, dt, SETTLING_PACE);
        } else if !hot && self.stretch.is_none() {
            // Follow a falling noise floor quickly without learning the first syllable as noise.
            self.follow(level, dt, if level < self.floor { SETTLING_PACE } else { SETTLED_PACE });
        }
        if self.leaks(now) {
            return Sight::Leak;
        }
        if hot {
            self.extend(level, now, unseen);
        } else if self.processed {
            // A click must not disqualify the next sustained syllable.
            self.stretch = None;
        } else if let Some(stretch) = &mut self.stretch {
            stretch.skip(level);
            if now.saturating_duration_since(stretch.last_hot) >= self.tuning.gap {
                self.stretch = None;
            }
        }
        self.settle_a_steady_stretch(now);
        let previous = std::mem::replace(&mut self.previous_hot, if hot { level } else { 0.0 });
        match &self.stretch {
            // With a playback reference, require consecutive hot frames and
            // a sustained crest. A sparse or rapidly changing signal still
            // needs independent words, even after the ordinary guard expires.
            Some(stretch) if hot && stretch.confirms(previous, level, &self.tuning)
                && (!self.processed || previous.min(level) >= stretch.high * 0.8) =>
                Sight::Person { began: stretch.onset },
            _ => Sight::Nothing,
        }
    }

    /// The floor goes toward the level, at the pace of one time constant.
    fn follow(&mut self, level: f32, dt: Duration, pace: Duration) {
        let share = if dt.is_zero() { 1.0 } else { 1.0 - (-dt.as_secs_f32() / pace.as_secs_f32()).exp() };
        self.floor += (level - self.floor) * share;
    }

    /// A frame above the room. `unseen` is the last frame that was seen before a hole in the levels that this one comes after, if it does.
    fn extend(&mut self, level: f32, now: Instant, unseen: Option<Instant>) {
        match &mut self.stretch {
            Some(stretch) => stretch.add(level, now),
            // After a hole the first word may be anywhere in it: the onset is the last frame that was seen, so that what is kept of the sound reaches back to it.
            None => self.stretch = Some(Stretch::begin(level, now, unseen.unwrap_or(now))),
        }
    }

    /// A stretch that stays this level for long and does not swing is a hum that began: it is the room now.
    fn settle_a_steady_stretch(&mut self, now: Instant) {
        let Some(stretch) = &self.stretch else { return };
        if stretch.steady(now, self.tuning.steady, self.tuning.swing) {
            self.floor = stretch.sum / stretch.count.max(1) as f32;
            self.stretch = None;
        }
    }

    /// The floor has been too loud to tell a person from for long enough.
    fn leaks(&mut self, now: Instant) -> bool {
        if self.floor > self.tuning.leak {
            let since = *self.leaking_since.get_or_insert(now);
            now.saturating_duration_since(since) >= self.tuning.leak_for
        } else {
            self.leaking_since = None;
            false
        }
    }
}

/// How far above the room a level is for `Talking`: more than this many times the floor and more than the margin over it. It asks less than the guard does, so that a short word and a quiet voice are heard.
const VOICE_RATIO: f32 = 2.5;
const VOICE_MARGIN: f32 = 0.05;
/// What the room is taken for until it has been heard: a quiet one, so that a person who is already talking when the microphone opens is above it from the first frame.
const VOICE_FIRST_FLOOR: f32 = 0.05;
const SLICE: Duration = Duration::from_millis(20);
const PAUSE: Duration = Duration::from_millis(120);

/// A stretch is over when it is this long since a frame above the room, and levels that never came for this long are a hole that no stretch goes across.
const VOICE_GAP: Duration = Duration::from_millis(250);
/// The least that a stretch is made of to be a person's sound: two frames, which a short word has and a click has not.
const VOICE_FRAMES: u32 = 2;
/// The share of the frames of a stretch that must be above the room: speech is loud in most of its frames, and keys pressed in a row are loud in a few.
const VOICE_DENSITY: f32 = 0.6;
/// How long a stretch may stay at one level before it is the room, and how little it may swing to be one.
const VOICE_STEADY: Duration = Duration::from_millis(1500);
const VOICE_SWING: f32 = 1.6;
/// How long after the last frame of a person's sound they are still taken to be speaking: more than the dip between two syllables, and less than a pause between two phrases.
const LINGER: Duration = Duration::from_millis(200);

/// What the levels of a microphone that is open for a talk say of a person's own sound in it, as they come. It keeps nothing of the sound: only the shape of the levels.
#[derive(Default)]
pub struct Talking {
    floor: f32,
    last: Option<Instant>,
    stretch: Option<Stretch>,
    /// The last frame of a stretch that was taken for a person's sound.
    heard: Option<Instant>,
    peak: f32,
    quiet: Duration,
}

impl Talking {
    /// The levels that came together at `now`, in the order that they were read. They were read a frame apart, the last of them at `now`, and none of them before the level that came before them:
    /// a window that looked away for a while is not told that the sound it missed was all at the moment that it looked back.
    pub fn frames(&mut self, levels: &[f32], now: Instant) {
        let count = levels.len() as u32;
        for (index, level) in levels.iter().enumerate() {
            let back = FRAME * (count - 1 - index as u32);
            let mut at = now.checked_sub(back).unwrap_or(now);
            if let Some(last) = self.last {
                at = at.max(last + Duration::from_millis(1));
            }
            self.feed(*level, at);
        }
    }

    /// Takes the next level, read at `at`.
    pub fn feed(&mut self, level: f32, at: Instant) {
        let level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 };
        let before = self.last;
        if before.is_some_and(|last| at < last) {
            return;
        }
        let dt = before.map_or(Duration::ZERO, |last| at.saturating_duration_since(last));
        self.last = Some(at);
        // Levels that never came leave a hole: nothing is known of what was in it, and no stretch is added up across it.
        if before.is_some() && dt >= VOICE_GAP {
            self.stretch = None;
            self.peak = 0.0;
            self.quiet = Duration::ZERO;
        }
        if before.is_none() {
            self.floor = level.min(VOICE_FIRST_FLOOR);
        }
        let hot = level > self.floor * VOICE_RATIO + VOICE_MARGIN;
        // Normalize variable meter intervals to 20 ms. Missing callbacks cannot
        // supply evidence of quiet, nor can a burst count the same interval twice.
        let step = dt.min(FRAME);
        let slices = step.as_secs_f32() / SLICE.as_secs_f32();
        if level < self.floor {
            self.floor += (level - self.floor) * (1.0 - 0.7_f32.powf(slices));
        } else {
            self.floor = (self.floor.max(0.0001) * 1.003_f32.powf(slices)).min(level);
        }
        if hot {
            if self.quiet >= PAUSE {
                self.stretch = None;
                self.peak = 0.0;
            }
            self.quiet = Duration::ZERO;
        } else if self.quiet >= PAUSE || (self.peak > 0.0
            && (level < self.peak * 0.12 || (self.peak > self.floor * 4.0 && level <= self.floor * 1.5)))
        {
            self.quiet = (self.quiet + step).min(PAUSE);
        } else {
            self.quiet = Duration::ZERO;
        }
        if hot {
            match &mut self.stretch {
                Some(stretch) => stretch.add(level, at),
                None => self.stretch = Some(Stretch::begin(level, at, at)),
            }
        } else if let Some(stretch) = &mut self.stretch {
            stretch.skip(level);
            if at.saturating_duration_since(stretch.last_hot) >= VOICE_GAP {
                self.stretch = None;
            }
        }
        // A noise that stays one level is the room once it has lasted, and then a person is heard over it or not at all.
        if let Some(stretch) = &self.stretch
            && stretch.steady(at, VOICE_STEADY, VOICE_SWING)
        {
            self.floor = stretch.sum / stretch.count.max(1) as f32;
            self.stretch = None;
        }
        if let Some(stretch) = &self.stretch
            && stretch.frames >= VOICE_FRAMES
            && stretch.frames as f32 >= stretch.seen as f32 * VOICE_DENSITY
        {
            self.heard = Some(stretch.last_hot);
            self.peak = self.peak.max(stretch.high);
        }
    }

    /// Whether a person's sound was seen within a moment before `now`. A microphone that gave no levels lately is not waited for.
    pub fn speaking(&self, now: Instant) -> bool {
        // A measured pause may release the tail early. Keep the original
        // last-voice timestamp for callers that require a longer final silence.
        !self.speculative_pause() && self.heard_within(now, LINGER)
    }

    /// The early signal applies only to confirmed speech and expires on new sound.
    pub(super) fn speculative_pause(&self) -> bool {
        self.heard.is_some() && self.quiet >= PAUSE
    }

    /// Whether a person's sound was seen within `span` before `now`: how long a talk has been quiet, which `speaking` does not say.
    pub fn heard_within(&self, now: Instant, span: Duration) -> bool {
        self.heard.is_some_and(|heard| now.saturating_duration_since(heard) < span)
    }

    /// Whether levels are coming in: one came a moment ago. A quiet that is told by levels is known; a microphone that gives none is only silent, and nothing is known of what is in it.
    pub fn has_levels(&self, now: Instant) -> bool {
        self.last.is_some_and(|last| now.saturating_duration_since(last) < VOICE_GAP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Feeder {
        onset: Onset,
        at: Instant,
        base: Instant,
    }

    impl Feeder {
        fn new() -> Feeder {
            let base = Instant::now();
            Feeder { onset: Onset::new(Tuning::default(), base), at: base, base }
        }

        /// Feeds levels one frame apart and gives the first thing that was seen besides nothing.
        fn levels(&mut self, levels: &[f32]) -> Sight {
            let mut first = Sight::Nothing;
            for level in levels {
                self.at += FRAME;
                let seen = self.onset.feed(*level, self.at);
                if first == Sight::Nothing {
                    first = seen;
                }
            }
            first
        }

        fn quiet(&mut self, seconds: f32) -> Sight {
            let frames = (seconds / FRAME.as_secs_f32()) as usize;
            self.levels(&vec![0.02; frames])
        }

        fn since_open(&self) -> Duration {
            self.at - self.base
        }

        /// The microphone gives no level for `ms`, as one that was stalled or lost frames does.
        fn skip(&mut self, ms: u64) {
            self.at += Duration::from_millis(ms);
        }
    }

    /// What speech does to a level: bursts of a syllable with a dip between them.
    const SPEECH: [f32; 12] = [0.40, 0.55, 0.50, 0.15, 0.45, 0.60, 0.20, 0.50, 0.55, 0.12, 0.45, 0.50];

    #[test]
    fn a_processed_watch_does_not_learn_opening_syllables_as_a_continuous_leak() {
        let mut feed = Feeder::new();
        feed.onset.require_words();
        for peak in [0.33, 0.58, 0.78] {
            assert_eq!(feed.levels(&[peak, peak * 0.8, 0.07, peak, 0.09]), Sight::Nothing);
        }
        assert_eq!(feed.levels(&[0.48; 48]), Sight::Leak);
    }

    #[test]
    fn processed_speech_after_a_quiet_baseline_can_beat_the_decoder() {
        let mut feed = Feeder::new();
        feed.onset.require_words();
        assert_eq!(feed.quiet(0.5), Sight::Nothing);
        assert_eq!(feed.levels(&[0.8, 0.18, 0.02]), Sight::Nothing);
        assert_eq!(feed.quiet(0.4), Sight::Nothing);
        let began = feed.at + FRAME;
        assert_eq!(feed.levels(&SPEECH[..2]), Sight::Nothing);
        assert_eq!(feed.levels(&SPEECH[2..3]), Sight::Person { began });
        assert!(feed.at - began <= feed.onset.tuning().confirm + FRAME);
    }

    #[test]
    fn pcm_click_then_speech_cuts_within_one_confirmation_and_keeps_the_first_frame() {
        let mut feed = Feeder::new();
        let frame = |amp: i16| {
            let pcm: Vec<_> = (0..1056).map(|i| if i % 80 < 40 { amp } else { -amp }).collect();
            crate::speech::local::audio::level(&pcm)
        };
        let room = frame(160);
        assert_eq!(feed.levels(&[room; 16]), Sight::Nothing);
        assert_eq!(feed.levels(&[frame(7200)]), Sight::Nothing);
        assert_eq!(feed.levels(&[room; 6]), Sight::Nothing);
        let start = feed.at + FRAME;
        for amp in [3200, 4400, 4000, 1200, 3600, 4800, 1600, 4000] {
            if let Sight::Person { began } = feed.levels(&[frame(amp)]) {
                assert_eq!(began, start);
                assert!(feed.at - began <= feed.onset.tuning().confirm + FRAME);
                assert!(feed.onset.preroll(began, feed.at) >= feed.at - start);
                return;
            }
        }
        panic!("no onset");
    }

    #[test]
    fn delayed_poll_covers_the_first_word_but_does_not_invent_elapsed_time() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        let last = feed.at;
        let now = last + FRAME * 15;
        let mut burst = SPEECH.to_vec();
        burst.extend([0.02; 3]);
        let Sight::Person { began } = feed.onset.batch(&burst, now) else { panic!("missed the entire utterance") };
        assert_eq!(began, last + FRAME);
        assert!(feed.onset.preroll(began, now) >= now - began);

        let mut fresh = Feeder::new();
        fresh.quiet(1.0);
        assert_eq!(fresh.onset.batch(&burst, fresh.at + FRAME), Sight::Nothing);
    }

    #[test]
    fn a_quiet_room_is_nothing() {
        let mut feed = Feeder::new();
        assert_eq!(feed.quiet(5.0), Sight::Nothing);
    }

    #[test]
    fn speech_after_a_quiet_room_is_a_person_who_began_at_the_first_frame_above_it() {
        let mut feed = Feeder::new();
        assert_eq!(feed.quiet(1.0), Sight::Nothing);
        let first_frame = feed.at + FRAME;
        match feed.levels(&SPEECH) {
            Sight::Person { began } => assert_eq!(began, first_frame),
            other => panic!("expected a person, got {other:?}"),
        }
    }

    #[test]
    fn a_person_is_not_taken_for_one_before_the_stretch_is_long_enough() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        // Two frames span just 66 ms. A third varying frame now confirms speech.
        assert_eq!(feed.levels(&SPEECH[..2]), Sight::Nothing);
        assert!(matches!(feed.levels(&SPEECH[2..3]), Sight::Person { .. }));
    }

    #[test]
    fn a_loud_start_needs_sustained_speech_and_keeps_the_first_frame() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        assert_eq!(feed.levels(&[1.0, 0.45, 0.16]), Sight::Nothing);
        assert_eq!(feed.quiet(0.5), Sight::Nothing);
        let began = feed.at + FRAME;
        assert_eq!(feed.levels(&[0.36, 0.22, 0.37, 0.21]), Sight::Nothing);
        assert_eq!(feed.levels(&[0.32]), Sight::Person { began });
    }

    #[test]
    fn a_click_a_knock_and_two_of_them_apart_are_not_a_person() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        assert_eq!(feed.levels(&[0.9]), Sight::Nothing);
        assert_eq!(feed.quiet(0.5), Sight::Nothing);
        assert_eq!(feed.levels(&[0.9, 0.8]), Sight::Nothing);
        assert_eq!(feed.quiet(0.5), Sight::Nothing);
        assert_eq!(feed.levels(&[0.9]), Sight::Nothing);
        assert_eq!(feed.quiet(1.0), Sight::Nothing, "what came before is not added up across a gap");
    }

    #[test]
    fn keys_pressed_in_a_row_are_no_person_because_they_are_loud_in_too_few_frames() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        // A key every third frame, for three seconds: each is loud and over, and the stretch of them is mostly quiet.
        let typing: Vec<f32> = (0..45).map(|frame| if frame % 3 == 0 { 0.5 } else { 0.02 }).collect();
        assert_eq!(feed.levels(&typing), Sight::Nothing);
    }

    #[test]
    fn a_steady_loud_stretch_that_does_not_swing_is_not_speech() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        // A fan that was switched on: loud and flat. It is no person; once it has lasted it is the room.
        assert_eq!(feed.levels(&[0.30; 20]), Sight::Nothing);
    }

    #[test]
    fn a_steady_loud_room_that_lasts_becomes_the_floor_and_is_then_a_leak_that_closes_the_microphone() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        let seen = feed.levels(&[0.30; 60]);
        assert_eq!(seen, Sight::Leak, "a room that loud cannot tell a person from the voice");
    }

    #[test]
    fn a_voice_that_is_in_the_microphone_before_anyone_spoke_is_a_leak() {
        let mut feed = Feeder::new();
        // The voice of the reply, as loud as a person would be, from the moment the microphone opened.
        assert_eq!(feed.levels(&[0.45, 0.50, 0.20, 0.45, 0.55, 0.25, 0.40, 0.50, 0.15, 0.45, 0.50, 0.30, 0.45, 0.50]), Sight::Leak);
    }

    #[test]
    fn a_quiet_leak_below_what_could_be_told_is_not_one_and_does_not_trigger() {
        let mut feed = Feeder::new();
        // Faint, swinging sound far below speech: the floor takes it and nothing is above it.
        let faint = [0.05, 0.08, 0.04, 0.07, 0.05, 0.09, 0.04, 0.06];
        for _ in 0..6 {
            assert_eq!(feed.levels(&faint), Sight::Nothing);
        }
    }

    #[test]
    fn a_person_who_is_already_talking_when_the_microphone_opens_is_treated_as_a_leak() {
        let mut feed = Feeder::new();
        assert_eq!(feed.levels(&SPEECH.repeat(2)), Sight::Leak);
    }

    #[test]
    fn nothing_that_is_said_before_the_microphone_has_settled_is_a_person() {
        let mut feed = Feeder::new();
        // A burst of speech inside the settling time cannot be taken for one: it is not known yet what the room is.
        let seen = feed.levels(&[0.5, 0.2]);
        assert!(feed.since_open() < feed.onset.tuning().settle + FRAME);
        assert!(!matches!(seen, Sight::Person { .. }), "{seen:?}");
    }

    #[test]
    fn word_confirmation_still_detects_a_leaking_or_stalled_watch() {
        let mut feed = Feeder::new();
        feed.onset.require_words();
        assert_eq!(feed.levels(&[0.39; 25]), Sight::Leak);
        assert!(feed.onset.starved(feed.at + feed.onset.tuning().blind));
    }

    #[test]
    fn a_microphone_that_gives_no_level_for_long_is_dead() {
        let mut feed = Feeder::new();
        feed.quiet(0.5);
        assert!(!feed.onset.starved(feed.at + Duration::from_millis(1000)));
        assert!(feed.onset.starved(feed.at + Duration::from_millis(1600)));
        let never = Onset::new(Tuning::default(), feed.base);
        assert!(never.starved(feed.base + Duration::from_millis(1600)), "one that never gave a level is counted from when it opened");
    }

    #[test]
    fn a_level_that_is_not_a_number_or_is_out_of_range_is_taken_as_none_or_full() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        assert_eq!(feed.levels(&[f32::NAN, f32::INFINITY, -3.0]), Sight::Nothing);
    }

    #[test]
    fn what_is_kept_before_the_first_word_is_a_little_and_never_more_than_the_most() {
        let feed = Feeder::new();
        let began = feed.base + Duration::from_secs(1);
        // The watch now keeps half a second before the onset as well as confirmation time.
        assert_eq!(feed.onset.preroll(began, began + Duration::from_millis(300)), Duration::from_millis(800));
        assert_eq!(feed.onset.preroll(began, began + Duration::from_secs(5)), Duration::from_millis(2000));
    }

    #[test]
    fn a_stretch_is_not_made_of_levels_on_both_sides_of_a_hole() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        // Speech that swings, a hole of a second in which no level came, and one more frame above the room: two stretches, and neither is a person.
        assert_eq!(feed.levels(&[0.5, 0.3]), Sight::Nothing);
        feed.skip(1000);
        assert_eq!(feed.levels(&[0.45]), Sight::Nothing, "a level after a hole is not the third frame of what came before it");
    }

    #[test]
    fn a_person_who_is_first_seen_after_a_hole_is_told_to_have_begun_where_the_room_was_last_seen_quiet() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        let last_quiet = feed.at;
        feed.skip(500);
        match feed.levels(&SPEECH) {
            Sight::Person { began } => assert_eq!(began, last_quiet, "the first word may be anywhere in the hole"),
            other => panic!("expected a person, got {other:?}"),
        }
    }

    #[test]
    fn levels_that_come_together_do_not_move_the_floor_to_the_last_of_them() {
        let mut feed = Feeder::new();
        feed.quiet(1.0);
        // The window looked away and three levels come at once: the last is only a little above the room, and it is not the room.
        feed.at += FRAME;
        for level in [0.02, 0.02, 0.13] {
            feed.onset.feed(level, feed.at);
        }
        let first_frame = feed.at + FRAME;
        match feed.levels(&SPEECH) {
            Sight::Person { began } => assert_eq!(began, first_frame, "a floor that had jumped to the last of the three would not have counted the first frame of the speech"),
            other => panic!("expected a person, got {other:?}"),
        }
    }

    /// A microphone that a `Talking` listens to, and the moment that it is asked.
    struct Hearer {
        talking: Talking,
        at: Instant,
    }

    impl Hearer {
        fn new() -> Hearer {
            Hearer { talking: Talking::default(), at: Instant::now() }
        }

        /// Levels one frame apart.
        fn levels(&mut self, levels: &[f32]) {
            for level in levels {
                self.at += FRAME;
                self.talking.feed(*level, self.at);
            }
        }

        fn quiet(&mut self, frames: usize) {
            self.levels(&vec![0.02; frames]);
        }

        /// Whether a person is heard speaking `ms` after the last level.
        fn speaking_after(&self, ms: u64) -> bool {
            self.talking.speaking(self.at + Duration::from_millis(ms))
        }
    }

    /// A short word of Russian: a syllable or two, over before a stretch of the guard could be sure of it.
    const WORD: [f32; 4] = [0.15, 0.45, 0.50, 0.30];

    #[test]
    fn measured_pause_is_speculative_and_resumes_with_speech() {
        let mut talk = Talking::default();
        let mut at = Instant::now();
        talk.feed(0.04, at);
        at += SLICE;
        talk.feed(0.02, at);
        assert!((talk.floor - 0.034).abs() < 0.00001);
        at += SLICE;
        talk.feed(0.05, at);
        assert!((talk.floor - 0.034 * 1.003).abs() < 0.00001);
        for level in [0.45, 0.32] {
            at += SLICE;
            talk.feed(level, at);
        }
        for tick in 1..=6 {
            at += SLICE;
            talk.feed(0.02, at);
            assert_eq!(talk.speaking(at), tick < 6);
            assert_eq!(talk.speculative_pause(), tick == 6);
        }
        assert!(talk.heard_within(at, LINGER));
        for level in [0.25, 0.35] {
            at += SLICE;
            talk.feed(level, at);
        }
        assert!(talk.speaking(at));
    }

    #[test]
    fn a_quiet_room_has_nobody_speaking_in_it() {
        let mut hear = Hearer::new();
        hear.quiet(75);
        assert!(!hear.speaking_after(0));
    }

    #[test]
    fn a_short_word_is_speech_while_it_is_said_and_for_a_moment_after_it_and_then_it_is_over() {
        let mut hear = Hearer::new();
        hear.quiet(16);
        hear.levels(&WORD);
        assert!(hear.speaking_after(0));
        assert!(hear.speaking_after(150), "the dip between two syllables is no end");
        assert!(!hear.speaking_after(250), "a moment of quiet is the end");
    }

    #[test]
    fn a_click_two_clicks_apart_and_keys_pressed_in_a_row_are_nobody_speaking() {
        let mut hear = Hearer::new();
        hear.quiet(16);
        hear.levels(&[0.9]);
        assert!(!hear.speaking_after(0), "one frame is a click");
        hear.quiet(10);
        hear.levels(&[0.9, 0.02, 0.02, 0.9]);
        assert!(!hear.speaking_after(0), "two clicks that are three frames apart are two clicks");
        hear.quiet(10);
        let typing: Vec<f32> = (0..45).map(|frame| if frame % 3 == 0 { 0.5 } else { 0.02 }).collect();
        hear.levels(&typing);
        assert!(!hear.speaking_after(0), "a key every third frame is mostly quiet");
    }

    #[test]
    fn two_loud_frames_in_a_row_are_taken_for_a_word_because_a_short_word_is_no_longer() {
        let mut hear = Hearer::new();
        hear.quiet(16);
        hear.levels(&[0.5, 0.4]);
        assert!(hear.speaking_after(0));
    }

    #[test]
    fn a_noise_that_stays_one_level_is_waited_for_a_while_and_then_it_is_the_room() {
        let mut hear = Hearer::new();
        hear.quiet(16);
        hear.levels(&[0.30; 10]);
        assert!(hear.speaking_after(0), "a fan that was just switched on cannot yet be told from speech");
        hear.levels(&[0.30; 50]);
        assert!(!hear.speaking_after(0), "once it has lasted it is the room, and nothing is waited for");
        hear.quiet(10);
        hear.levels(&WORD);
        assert!(hear.speaking_after(0), "a person who speaks when it is switched off is heard: the floor falls as quickly as the room does");
    }

    #[test]
    fn a_person_who_is_already_talking_when_the_microphone_opens_is_heard() {
        let mut hear = Hearer::new();
        hear.levels(&[0.5, 0.5, 0.4, 0.55, 0.2]);
        assert!(hear.speaking_after(0), "the first frame is not taken for the room");
    }

    #[test]
    fn speech_over_a_room_that_is_not_quiet_is_heard_and_so_is_a_quiet_voice_in_a_quiet_room() {
        let mut hear = Hearer::new();
        hear.levels(&[0.06, 0.05, 0.07, 0.06].repeat(6));
        hear.levels(&[0.35, 0.45, 0.40, 0.20, 0.40]);
        assert!(hear.speaking_after(0));
        let mut hush = Hearer::new();
        hush.levels(&[0.015; 16]);
        hush.levels(&[0.12, 0.20, 0.18, 0.10, 0.22]);
        assert!(hush.speaking_after(0));
    }

    #[test]
    fn levels_that_come_two_at_a_time_tell_what_the_same_levels_a_frame_apart_do() {
        let mut apart = Hearer::new();
        apart.quiet(16);
        apart.levels(&SPEECH);
        let start = Instant::now();
        let mut together = Talking::default();
        let mut now = start + FRAME * 16;
        together.frames(&[0.02; 16], now);
        for pair in SPEECH.chunks(2) {
            now += FRAME * 2;
            together.frames(pair, now);
        }
        assert!(apart.speaking_after(0));
        assert!(together.speaking(now));
        assert!(!together.speaking(now + Duration::from_millis(250)));
    }

    #[test]
    fn levels_that_were_read_before_a_stall_are_not_sound_that_is_going_on_now() {
        let mut talking = Talking::default();
        let start = Instant::now();
        talking.frames(&[0.02; 15], start + Duration::from_secs(1));
        // The window looked away for two seconds, and what came meanwhile is twenty levels: six of speech, and then a room that was quiet again.
        let now = start + Duration::from_secs(3);
        let mut stalled = vec![0.4_f32; 6];
        stalled.extend([0.03; 14]);
        talking.frames(&stalled, now);
        assert!(!talking.speaking(now), "the speech was over a second ago, whatever moment the window saw it at");
    }

    #[test]
    fn a_sound_is_not_added_up_across_a_hole_in_the_levels() {
        let mut hear = Hearer::new();
        hear.quiet(16);
        hear.levels(&[0.5]);
        hear.at += Duration::from_millis(600);
        hear.levels(&[0.5]);
        assert!(!hear.speaking_after(0), "one frame, none for a while, and one more are two clicks and not a word");
    }

    #[test]
    fn a_person_who_speaks_again_after_a_hole_is_heard_again() {
        let mut hear = Hearer::new();
        hear.quiet(16);
        hear.levels(&SPEECH);
        assert!(hear.speaking_after(0));
        hear.at += Duration::from_millis(1500);
        hear.quiet(10);
        assert!(!hear.speaking_after(0), "nothing that came before the hole is going on after it");
        hear.levels(&WORD);
        assert!(hear.speaking_after(0));
    }

    #[test]
    fn a_level_that_is_not_a_number_is_no_sound() {
        let mut hear = Hearer::new();
        hear.quiet(16);
        hear.levels(&[f32::NAN, f32::INFINITY, -3.0, f32::NEG_INFINITY]);
        assert!(!hear.speaking_after(0));
    }

    #[test]
    fn a_talk_says_how_long_it_has_been_quiet_and_whether_the_levels_that_say_so_are_still_coming() {
        let mut hear = Hearer::new();
        let span = Duration::from_millis(1500);
        assert!(!hear.talking.has_levels(hear.at), "a microphone that gave no level has no quiet that is known");
        assert!(!hear.talking.heard_within(hear.at, span), "and nobody was heard in it");
        hear.quiet(16);
        hear.levels(&WORD);
        let after = |ms: u64| hear.at + Duration::from_millis(ms);
        assert!(hear.talking.has_levels(after(0)));
        assert!(hear.talking.has_levels(after(100)), "a beat of the window is not a hole");
        assert!(!hear.talking.has_levels(after(300)), "levels that did not come for a quarter of a second are a hole");
        assert!(hear.talking.heard_within(after(0), span));
        assert!(hear.talking.heard_within(after(1400), span), "the person was heard a second and a half ago, no more");
        assert!(!hear.talking.heard_within(after(1600), span), "and after that the talk has been quiet for the span");
        assert!(hear.talking.speaking(after(100)) && !hear.talking.speaking(after(250)), "what `speaking` says is the same, over a moment");
    }

    /// The levels of a talk as a conversation takes them: a beat of a tenth of a second at a time, and the one or two levels that came in a beat are given one by one with the moment of the beat.
    struct Beats {
        talking: Talking,
        start: Instant,
        beat: u64,
    }

    impl Beats {
        fn new() -> Beats {
            Beats { talking: Talking::default(), start: Instant::now(), beat: 0 }
        }

        /// The next beat, with the levels that came in it.
        fn give(&mut self, levels: &[f32]) {
            self.beat += 1;
            let now = self.now();
            for level in levels {
                self.talking.feed(*level, now);
            }
        }

        /// Beats in which the microphone gave no level at all, and the window went on looking.
        fn blank(&mut self, beats: u64) {
            self.beat += beats;
        }

        fn now(&self) -> Instant {
            self.start + Duration::from_millis(100 * self.beat)
        }

        fn speaking(&self) -> bool {
            self.talking.speaking(self.now())
        }
    }

    #[test]
    fn levels_given_one_by_one_with_the_moment_of_their_beat_are_speech_for_a_beat_after_the_last_of_them() {
        let mut beats = Beats::new();
        for _ in 0..10 {
            beats.give(&[0.03, 0.03]);
        }
        assert!(!beats.speaking(), "a quiet room");
        for _ in 0..4 {
            beats.give(&[0.45, 0.50]);
            assert!(beats.speaking(), "two frames of a person that are given at one moment are two frames");
        }
        beats.give(&[0.03, 0.03]);
        assert!(beats.speaking(), "a tenth of a second after the last of the speech they are still speaking");
        beats.give(&[0.03, 0.03]);
        assert!(!beats.speaking(), "and two tenths of a second after it they are not");
    }

    #[test]
    fn what_came_before_beats_that_gave_no_level_does_not_go_on_after_them() {
        let mut beats = Beats::new();
        for _ in 0..10 {
            beats.give(&[0.03, 0.03]);
        }
        for _ in 0..4 {
            beats.give(&[0.45, 0.50]);
        }
        assert!(beats.speaking());
        beats.blank(4);
        assert!(!beats.speaking(), "what is not heard is not speech that goes on");
        beats.give(&[0.5]);
        assert!(!beats.speaking(), "the speech before the hole is not added to the one frame after it");
        beats.give(&[0.5, 0.45]);
        assert!(beats.speaking(), "and a person who speaks on is heard as any is");
    }

    #[test]
    fn a_talk_that_opens_with_a_person_already_speaking_is_heard_from_its_first_beat_and_holds_nothing_of_another() {
        let mut beats = Beats::new();
        beats.give(&[0.5, 0.45]);
        assert!(beats.speaking(), "the first frames are not taken for the room");
        let another = Talking::default();
        assert!(!another.speaking(beats.now()), "a talk that is begun after it has nothing of it");
    }
}
