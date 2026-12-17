//! Telling a person who begins to speak from the room, and from a voice that leaks into the microphone, by the level alone.
//!
//! It is fed the microphone's level at about fifteen frames a second (`Heard::Level`) and keeps nothing else: no sound, no words, no recording. It says `Person` only when a stretch of
//! level that is well above what the room was is long enough, is made of enough frames and swings the way speech does; a click, a knock, a cough that is over before it is long enough, a
//! steady hum and a loud room are not that. It says `Leak` when what was heard before anyone spoke is already too loud to tell a person from, which is how a voice that comes back into the
//! microphone shows itself, and then the microphone is shut for the call and the key or the button is the way (`Limit::Leaks`).
//!
//! What it cannot do: a level says how loud, not what. A person who speaks over a voice that leaks cannot be told from it, a person who is already talking when the watch opens looks
//! like a leak and is treated as one, and loud music that begins and swings like speech can pass for a person. It is a guard for a sound path that already keeps the voice out (`barge`),
//! not a way to cut in without one. Its numbers are those of a first guess, checked against synthetic levels only; they are to be tuned on real equipment before any way is proven.

use std::time::{Duration, Instant};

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
            settle: Duration::from_millis(600),
            ratio: 3.0,
            margin: 0.08,
            confirm: Duration::from_millis(300),
            frames: 4,
            gap: Duration::from_millis(250),
            density: 0.6,
            swing: 1.6,
            steady: Duration::from_millis(1500),
            leak: 0.15,
            leak_for: Duration::from_millis(400),
            blind: Duration::from_millis(1500),
            preroll: Duration::from_millis(300),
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
    began: Instant,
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

pub struct Onset {
    tuning: Tuning,
    opened: Instant,
    floor: f32,
    last: Option<Instant>,
    stretch: Option<Stretch>,
    leaking_since: Option<Instant>,
}

/// How quickly the floor follows: slowly once it is settled, so that speech does not become the room.
const SETTLED_PACE: Duration = Duration::from_millis(2000);
/// How quickly it learns in the first moments.
const SETTLING_PACE: Duration = Duration::from_millis(150);

impl Onset {
    pub fn new(tuning: Tuning, now: Instant) -> Onset {
        Onset { tuning, opened: now, floor: 0.0, last: None, stretch: None, leaking_since: None }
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

    /// Takes the next level.
    pub fn feed(&mut self, level: f32, now: Instant) -> Sight {
        let level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 };
        let dt = self.last.map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        self.last = Some(now);
        let settling = now.saturating_duration_since(self.opened) < self.tuning.settle;
        let hot = !settling && level > self.floor * self.tuning.ratio + self.tuning.margin;
        if settling {
            self.follow(level, dt, SETTLING_PACE);
        } else if !hot && self.stretch.is_none() {
            self.follow(level, dt, SETTLED_PACE);
        }
        if self.leaks(now) {
            return Sight::Leak;
        }
        if hot {
            self.extend(level, now);
        } else if let Some(stretch) = &mut self.stretch {
            stretch.seen += 1;
            stretch.low = stretch.low.min(level);
            if now.saturating_duration_since(stretch.last_hot) >= self.tuning.gap {
                self.stretch = None;
            }
        }
        self.settle_a_steady_stretch(now);
        match &self.stretch {
            Some(stretch)
                if stretch.frames >= self.tuning.frames
                    && stretch.frames as f32 >= stretch.seen as f32 * self.tuning.density
                    && stretch.last_hot.saturating_duration_since(stretch.began) >= self.tuning.confirm
                    && stretch.high >= stretch.low.max(0.01) * self.tuning.swing =>
            {
                Sight::Person { began: stretch.began }
            }
            _ => Sight::Nothing,
        }
    }

    /// The floor goes toward the level, at the pace of one time constant.
    fn follow(&mut self, level: f32, dt: Duration, pace: Duration) {
        let share = if dt.is_zero() { 1.0 } else { 1.0 - (-dt.as_secs_f32() / pace.as_secs_f32()).exp() };
        self.floor += (level - self.floor) * share;
    }

    fn extend(&mut self, level: f32, now: Instant) {
        match &mut self.stretch {
            Some(stretch) => {
                stretch.last_hot = now;
                stretch.frames += 1;
                stretch.seen += 1;
                stretch.low = stretch.low.min(level);
                stretch.high = stretch.high.max(level);
                stretch.sum += level;
                stretch.count += 1;
            }
            None => self.stretch = Some(Stretch { began: now, last_hot: now, frames: 1, seen: 1, low: level, high: level, sum: level, count: 1 }),
        }
    }

    /// A stretch that stays this level for long and does not swing is a hum that began: it is the room now.
    fn settle_a_steady_stretch(&mut self, now: Instant) {
        let Some(stretch) = &self.stretch else { return };
        if now.saturating_duration_since(stretch.began) >= self.tuning.steady && stretch.high < stretch.low.max(0.01) * self.tuning.swing {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// About fifteen frames a second, as the microphone gives them.
    const FRAME: Duration = Duration::from_millis(66);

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
    }

    /// What speech does to a level: bursts of a syllable with a dip between them.
    const SPEECH: [f32; 12] = [0.40, 0.55, 0.50, 0.15, 0.45, 0.60, 0.20, 0.50, 0.55, 0.12, 0.45, 0.50];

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
        // Three frames of speech are about two hundred milliseconds: a cough or a word that was not begun.
        assert_eq!(feed.levels(&SPEECH[..3]), Sight::Nothing);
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
        let seen = feed.levels(&[0.0, 0.0, 0.5, 0.6, 0.2, 0.0]);
        assert!(feed.since_open() < feed.onset.tuning().settle + FRAME);
        assert!(!matches!(seen, Sight::Person { .. }), "{seen:?}");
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
        assert_eq!(feed.onset.preroll(began, began + Duration::from_millis(300)), Duration::from_millis(600));
        assert_eq!(feed.onset.preroll(began, began + Duration::from_secs(5)), Duration::from_millis(2000));
    }
}
