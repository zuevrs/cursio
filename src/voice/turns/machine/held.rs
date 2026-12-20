//! A talk by the key that the key still holds when its recognizer is over.
//!
//! A recognizer ends a stretch of listening by itself: it says its last words when the person pauses, and it gives up on a room where nothing is said. Where it did that while the key was down,
//! what the person said next had nobody to hear it, and the strip still said that it listened. The key is the person's turn for as long as it is down, so the conversation goes on listening
//! for as long: it begins a recognizer for the rest of the talk, and what the one before it said in full stands in front of what the next says (`Cap::before`). The talk is one message when the key
//! is let go, and its age, which is what a tap is told from a talk by and what ends a hold that is too long, is the first recognizer's.

use super::*;

/// How long a recognizer must have listened before its end is taken for the end of what it was asked to hear and not for a fault: one that ends at once, again and again, is not begun again, so
/// that a fault never becomes a loop.
pub(super) const WELL_BEGUN: Duration = Duration::from_secs(1);

/// What was said before, and what is said now, as one text.
pub(super) fn joined(before: &str, now: &str) -> String {
    match (before.is_empty(), now.is_empty()) {
        (true, _) => now.to_string(),
        (_, true) => before.to_string(),
        _ => format!("{before} {now}"),
    }
}

impl Machine {
    /// Whether the key is down on a talk whose recognizer has listened long enough for its end to be the end of what it was asked to hear.
    fn held_through(&self, now: Instant) -> bool {
        self.mode == Mode::PushToTalk && self.phase == Phase::Listening && self.cap.as_ref().is_some_and(|cap| cap.held && now.saturating_duration_since(cap.since) >= WELL_BEGUN)
    }

    /// The recognizer of the talk that the key holds said its last words by itself: the person goes on, and the words go when the key is let go.
    pub(super) fn said_under_the_key(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.held_through(now) {
            self.go_on(now, fx);
        }
    }

    /// The talk goes on over a recognizer of its own, from where the last one ended.
    fn go_on(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(old) = self.cap.take() else { return };
        // The microphone that the recognizer left open is closed, as `finished` does.
        fx.push(Effect::Cancel(old.id));
        let id = self.begin_capture(true, now);
        if let Some(cap) = self.cap.as_mut() {
            cap.opened = old.opened;
            cap.evidence = old.evidence;
            cap.before = old.last.unwrap_or(old.before);
        }
        fx.push(Effect::Open { id });
    }

    /// The recognizer failed. A recognizer that gave up on a room where nothing was said, under a key that is still down, is no fault: the person goes on. Where the talk has words that an earlier
    /// recognizer said in full, a failure of a later one does not take them with it: they are the talk's last words, and go when the key is let go (at once where it is). Whether the failure was met
    /// here, so that nothing else is done of it.
    pub(super) fn failed_under_the_key(&mut self, nothing_said: bool, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if nothing_said && self.held_through(now) {
            self.go_on(now, fx);
            return true;
        }
        let Some(cap) = self.cap.as_mut().filter(|cap| !cap.before.is_empty()) else { return false };
        cap.over = true;
        cap.last = Some(cap.before.clone());
        if self.phase == Phase::Finalizing {
            self.finished(now, fx);
        }
        true
    }

    /// The last words of the talk did not come in time: the words of the recognizers before it are the talk, and go. Whether there were any.
    pub(super) fn timed_out_with_words_before(&mut self, now: Instant, fx: &mut Vec<Effect>) -> bool {
        let Some(cap) = self.cap.as_mut().filter(|cap| !cap.before.is_empty()) else { return false };
        cap.last = Some(cap.before.clone());
        cap.over = true;
        // The recognizer that gave no last words is let go of, since it was asked and did not answer.
        fx.push(Effect::Cancel(cap.id));
        self.finished(now, fx);
        true
    }
}
