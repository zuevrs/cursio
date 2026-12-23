//! What an open microphone gave while one talk was on, and what that says when the talk ended with no words.
//!
//! Nothing here guesses why. The microphone's loudness is what the tap hands on as the sound comes (`Heard::Level`, about fifteen a second, from 0 to 1, where ordinary speech is about a half),
//! and a talk that ends with no words is told apart by what was seen of it: no loudness arrived at all, it was silence from the first reading to the last, it was so faint that a recognizer
//! takes no words from it, or there was sound and the recognizer made nothing of it. The leave of the system and the language are read before a talk opens (`Microphone::access`, `Limits`):
//! a leave that is refused never opens a talk, so it is never told from here.

use super::state::Notice;
use std::time::Duration;

/// A reading below this is silence: the sound that a muted microphone, or one that the system will not give to a program, hands on is exact zeros, and no room that is alive reads as low as this.
pub const SILENT_BELOW: f32 = 0.004;

/// A talk whose loudest reading stayed below this is too faint for a recognizer to take words from.
pub const FAINT_BELOW: f32 = 0.03;

/// How long a microphone is given to hand on its first reading before the lack of one is a fact: an engine takes a moment to start.
pub const SETTLE: Duration = Duration::from_millis(600);

/// The readings of the microphone over one talk, or over the stretch that hands-free has been listening.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Evidence {
    readings: u32,
    peak: f32,
    words: bool,
}

impl Evidence {
    /// One reading of the microphone's loudness arrived.
    pub fn note(&mut self, level: f32) {
        self.readings += 1;
        self.peak = self.peak.max(level.clamp(0.0, 1.0));
    }

    /// The recognizer gave words, even if no more than a part of a phrase: sound reached it, whatever the readings of the microphone say.
    pub fn note_words(&mut self) {
        self.words = true;
    }

    /// Even a retracted partial means the recognizer was not empty at hand-over.
    pub(super) fn had_words(&self) -> bool {
        self.words
    }

    /// How many readings came.
    pub fn readings(&self) -> u32 {
        self.readings
    }

    /// The loudest of them.
    pub fn peak(&self) -> f32 {
        self.peak
    }

    /// Whether what came is known to be silence: the microphone was given `open` to begin and nothing came, or everything that came was below `SILENT_BELOW`.
    pub fn silent(&self, open: Duration) -> bool {
        !self.words && open >= SETTLE && (self.readings == 0 || self.peak < SILENT_BELOW)
    }

    /// What a talk that was open for `open` and ended with no words comes to: that the microphone gave no sound, that it gave too little, or that sound reached the recognizer and nothing came of it.
    pub fn without_words(&self, open: Duration) -> Notice {
        self.without(open, Notice::HeardNothing)
    }

    /// What hands-free that listened for `open` and gave up for want of anything said comes to: the same facts, and that there was sound and nobody spoke in it.
    pub fn without_speech(&self, open: Duration) -> Notice {
        self.without(open, Notice::Silence)
    }

    fn without(&self, open: Duration, otherwise: Notice) -> Notice {
        if self.silent(open) {
            Notice::NoSound
        } else if !self.words && open >= SETTLE && self.peak < FAINT_BELOW {
            Notice::Faint
        } else {
            otherwise
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Duration = Duration::from_secs(2);

    fn read(levels: &[f32]) -> Evidence {
        let mut evidence = Evidence::default();
        for level in levels {
            evidence.note(*level);
        }
        evidence
    }

    #[test]
    fn a_microphone_that_handed_on_nothing_gave_no_sound() {
        assert_eq!(Evidence::default().without_words(OPEN), Notice::NoSound);
    }

    #[test]
    fn readings_that_are_all_zero_are_no_sound_too() {
        assert_eq!(read(&[0.0; 30]).without_words(OPEN), Notice::NoSound);
    }

    #[test]
    fn a_talk_that_has_only_just_begun_is_not_told_to_be_silent() {
        let short = Duration::from_millis(400);
        assert_eq!(Evidence::default().without_words(short), Notice::HeardNothing, "an engine that is still starting has not been heard to say nothing");
        assert!(!Evidence::default().silent(short));
    }

    #[test]
    fn sound_that_is_there_but_faint_says_so() {
        assert_eq!(read(&[0.01, 0.02, 0.012]).without_words(OPEN), Notice::Faint);
    }

    #[test]
    fn sound_of_an_ordinary_level_with_no_words_is_only_that() {
        assert_eq!(read(&[0.05, 0.4, 0.2]).without_words(OPEN), Notice::HeardNothing);
    }

    #[test]
    fn one_loud_reading_among_zeros_is_not_silence() {
        let evidence = read(&[0.0, 0.0, 0.5, 0.0]);
        assert!(!evidence.silent(OPEN));
        assert_eq!(evidence.without_words(OPEN), Notice::HeardNothing);
    }

    #[test]
    fn words_that_came_show_that_sound_reached_the_recognizer_whatever_the_readings_say() {
        let mut evidence = Evidence::default();
        evidence.note_words();
        assert_eq!(evidence.without_words(OPEN), Notice::HeardNothing, "a part of a phrase came, so it is not told that the microphone gave nothing");
        let mut faint = read(&[0.01]);
        faint.note_words();
        assert_eq!(faint.without_words(OPEN), Notice::HeardNothing);
    }

    #[test]
    fn a_reading_that_is_not_a_number_is_no_sound() {
        let evidence = read(&[f32::NAN, f32::NAN]);
        assert_eq!(evidence.readings(), 2);
        assert_eq!(evidence.peak(), 0.0, "a number that is none is not a loudest reading");
        assert_eq!(evidence.without_words(OPEN), Notice::NoSound);
    }
}
