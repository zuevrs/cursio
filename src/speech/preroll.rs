//! The last stretch of what a watch heard, held in memory for a talk that may begin in it, and nowhere else.
//!
//! A watch (`Microphone::watch`) opens the microphone for its level alone, with no recognizer behind it. When a person is found speaking over the voice, the talk that begins is given the
//! sound from just before they were found (`Microphone::adopt`), so that their first words are not lost: this holds that sound. It keeps no more than it was told to, in the pieces that the
//! system handed over and the oldest let go of first. It is never written, never recognized and never sent: it is given up once, to the recognizer of the one talk that it was kept for, or it
//! is dropped with the watch.

use std::collections::VecDeque;
use std::time::Duration;

/// Pieces of sound, each with how long it lasts, of which the newest stretch is held.
pub struct Preroll<T> {
    pieces: VecDeque<(T, Duration)>,
    held: Duration,
    keep: Duration,
}

impl<T> Preroll<T> {
    /// Holds nothing, and will hold the newest `keep` of what it is given (and the newest piece, however long it is).
    pub fn new(keep: Duration) -> Preroll<T> {
        Preroll { pieces: VecDeque::new(), held: Duration::ZERO, keep }
    }

    /// Takes in the newest piece, which lasts `length`, and lets go of the oldest for as long as what is left would still hold `keep`.
    pub fn push(&mut self, piece: T, length: Duration) {
        // An empty callback must never extend the queue without advancing its clock.
        if length.is_zero() {
            return;
        }
        self.pieces.push_back((piece, length));
        self.held += length;
        loop {
            let Some(&(_, oldest)) = self.pieces.front() else { break };
            if self.pieces.len() < 2 || self.held - oldest < self.keep {
                break;
            }
            self.held -= oldest;
            self.pieces.pop_front();
        }
    }

    /// How much sound is held.
    #[cfg(test)]
    pub fn held(&self) -> Duration {
        self.held
    }

    /// Gives up the newest pieces that cover the last `ago` (a piece that begins before that comes whole), oldest first. Nothing is held after it: the sound before is for the one talk that asked.
    pub fn take(&mut self, ago: Duration) -> Vec<T> {
        let mut covered = Duration::ZERO;
        let mut from = self.pieces.len();
        while from > 0 && covered < ago {
            from -= 1;
            covered += self.pieces[from].1;
        }
        let newest = self.pieces.drain(from..).map(|(piece, _)| piece).collect();
        self.pieces.clear();
        self.held = Duration::ZERO;
        newest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIECE: Duration = Duration::from_millis(100);

    fn filled(keep_ms: u64, pieces: u32) -> Preroll<u32> {
        let mut held = Preroll::new(Duration::from_millis(keep_ms));
        for piece in 0..pieces {
            held.push(piece, PIECE);
        }
        held
    }

    #[test]
    fn empty_callbacks_release_their_buffers_immediately() {
        let mut ring = Preroll::new(PIECE);
        let token = std::rc::Rc::new(());
        ring.push(token.clone(), Duration::ZERO);
        assert_eq!(std::rc::Rc::strong_count(&token), 1);
    }

    #[test]
    fn startup_longer_than_the_lookback_preserves_the_onset_once() {
        let mut held = filled(2500, 25);
        let onset = held.take(Duration::from_millis(250));
        for piece in 25..35 {
            held.push(piece, PIECE);
        }
        let audio: Vec<_> = onset.into_iter().chain(held.take(Duration::from_millis(2500))).collect();
        assert_eq!(audio, (22..35).collect::<Vec<_>>());
        assert!(held.take(Duration::MAX).is_empty());
    }

    #[test]
    fn what_is_held_is_the_newest_stretch_and_the_oldest_is_let_go_of() {
        let mut held = filled(500, 10);
        assert!(held.held() >= Duration::from_millis(500) && held.held() < Duration::from_millis(600), "{:?}", held.held());
        assert_eq!(held.take(Duration::from_secs(10)), vec![5, 6, 7, 8, 9]);
    }

    #[test]
    fn the_memory_does_not_grow_with_how_long_the_watch_listens() {
        let mut held = filled(500, 100_000);
        assert!(held.held() < Duration::from_millis(600), "{:?}", held.held());
        assert_eq!(held.take(Duration::from_secs(3600)).len(), 5);
    }

    #[test]
    fn the_sound_asked_for_is_the_newest_that_covers_it_whole_pieces_and_oldest_first() {
        let mut held = filled(500, 5);
        assert_eq!(held.take(Duration::from_millis(250)), vec![2, 3, 4], "a piece that begins before it comes whole");
        let mut held = filled(500, 5);
        assert_eq!(held.take(Duration::from_millis(300)), vec![2, 3, 4], "what is covered exactly takes no more");
        let mut held = filled(500, 5);
        assert_eq!(held.take(Duration::from_millis(100)), vec![4]);
    }

    #[test]
    fn nothing_asked_for_gives_nothing_and_more_than_is_held_gives_all_of_it() {
        let mut held = filled(500, 5);
        assert!(held.take(Duration::ZERO).is_empty());
        let mut held = filled(500, 5);
        assert_eq!(held.take(Duration::from_secs(60)), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn what_was_given_up_is_given_once_and_the_watch_holds_nothing_after() {
        let mut held = filled(500, 5);
        assert_eq!(held.take(Duration::from_millis(200)), vec![3, 4]);
        assert_eq!(held.held(), Duration::ZERO);
        assert!(held.take(Duration::from_secs(60)).is_empty());
        held.push(7, PIECE);
        assert_eq!(held.take(Duration::from_secs(60)), vec![7], "it holds again from the next piece on");
    }

    #[test]
    fn a_piece_longer_than_all_that_is_kept_stays_until_the_rest_holds_what_was_asked_and_nothing_is_held_before_the_first() {
        let mut held = Preroll::new(Duration::from_millis(500));
        assert!(held.take(Duration::from_secs(1)).is_empty());
        held.push(1, Duration::from_secs(5));
        assert_eq!(held.held(), Duration::from_secs(5), "the newest piece is kept however long it is");
        for piece in 2..=5 {
            held.push(piece, PIECE);
        }
        assert_eq!(held.held(), Duration::from_millis(5400), "while the rest would hold less than was asked to be kept, the long one stays");
        held.push(6, PIECE);
        assert_eq!(held.take(Duration::from_secs(60)), vec![2, 3, 4, 5, 6], "and it goes as soon as the rest holds it");
    }
}
