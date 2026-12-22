//! A talk by the key that the key still holds when its recognizer is over.
//!
//! A recognizer ends a stretch of listening by itself: it says its last words when the person pauses, and it gives up on a room where nothing is said. Where it did that while the key was down,
//! what the person said next had nobody to hear it, and the strip still said that it listened. The key is the person's turn for as long as it is down, so the conversation goes on listening
//! for as long: it begins a recognizer for the rest of the talk, and what the one before it said in full stands in front of what the next says (`Cap::before`). The talk is one message when the key
//! is let go, and its age, which is what a tap is told from a talk by and what ends a hold that is too long, is the first recognizer's. A microphone that goes under the key is no end of what the
//! recognizer was asked to hear either: what was said in full is kept for the person and is not sent by the key that is let go after it (`keep_what_was_said_under_the_key`).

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
    pub(super) fn held_through(&self, now: Instant) -> bool {
        self.mode == Mode::PushToTalk && self.phase == Phase::Listening && self.cap.as_ref().is_some_and(|cap| cap.held && now.saturating_duration_since(cap.since) >= WELL_BEGUN)
    }

    /// The recognizer of the talk that the key holds said its last words by itself: the person goes on, and the words go when the key is let go.
    pub(super) fn said_under_the_key(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if !self.held_through(now) {
            return;
        }
        // A recognizer that showed words and says none leaves no phrase to go on from: what it showed, and what was said in full before it, are the person's to write over, and nothing is sent (`finished`).
        if self.cap.as_ref().is_some_and(|cap| cap.last.is_none() && !cap.words.is_empty()) {
            return self.finished(now, fx);
        }
        self.go_on(now, fx);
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
    /// recognizer said in full, a failure of a later one does not take them with it: they are the talk's last words, and go when the key is let go (at once where it is), unless that recognizer showed
    /// words after them (`part_only`), which are then no part to go alone, and unless it said last words of its own before it failed, which stand with them. Whether the failure was met here, so that
    /// nothing else is done of it.
    pub(super) fn failed_under_the_key(&mut self, nothing_said: bool, why: &str, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if nothing_said && self.held_through(now) {
            self.go_on(now, fx);
            return true;
        }
        // A recognizer that said last words of its own before it failed has said them: they stand with the ones before it, and the failure takes nothing of them with it.
        let said_itself = self.said_last_words_itself();
        // A recognizer that showed words after them and failed is not the end of a talk that ends with the part alone (`keep_the_part_and_what_followed`).
        if !said_itself && self.part_only() {
            self.keep_the_part_and_what_followed(Notice::Failed(why.to_string()), now, fx);
            return true;
        }
        let Some(cap) = self.cap.as_mut().filter(|cap| !cap.before.is_empty()) else { return false };
        if !said_itself {
            cap.over = true;
            cap.last = Some(cap.before.clone());
        }
        if self.phase == Phase::Finalizing {
            self.finished(now, fx);
        }
        true
    }

    /// The microphone went from under a talk that the key holds, or held a moment ago and whose last words are waited for (`mic_lost`): what the recognizers before the open one said in full, or the
    /// last words that the open one said by itself in its first second, are the person's, and they are not sent. The key that is let go after a loss ends a talk that is over, and a call that lost
    /// its microphone is no call to send from behind the person's back. They are kept as the words of a phrase that waits to go are (`keep_what_was_said_in_full`): the person sends them again, writes
    /// them over or lets them go, and what is said next takes their place. What the open recognizer had made of anything after them is partial, and goes with the talk. Words that wait for an agent at
    /// work (`Refusal::Busy`) stay kept for it and stay in front of them: neither takes the other's place, as at `commit`.
    pub(super) fn keep_what_was_said_under_the_key(&mut self, why: &str) {
        if self.mode != Mode::PushToTalk || self.edit.is_some() || !matches!(self.phase, Phase::Listening | Phase::Finalizing) {
            return;
        }
        let Some(said) = self.said_in_full() else { return self.keep_what_was_heard() };
        self.kept = Some(match self.kept.take() {
            Some(Kept { text: before, why: KeptWhy::NotSent(Refusal::Busy) }) => Kept { text: joined(&before, &said), why: KeptWhy::NotSent(Refusal::Busy) },
            _ => Kept { text: said, why: KeptWhy::NotSent(Refusal::Declined(why.to_string())) },
        });
    }

    /// Whether the open recognizer said last words of its own, after what the ones before it said in full: its last words are more than what stood before them (`Cap::before`).
    fn said_last_words_itself(&self) -> bool {
        self.cap.as_ref().is_some_and(|cap| cap.over && cap.last.as_deref().is_some_and(|last| last != cap.before))
    }

    /// Whether the open recognizer showed words after what an earlier one said in full: what was said in full is then only a part of what the person said, and the words after it were never said in full.
    fn part_only(&self) -> bool {
        self.cap.as_ref().is_some_and(|cap| !cap.before.is_empty() && !cap.words.is_empty())
    }

    /// The talk ends with a part that was said in full and words that came after it and never were: the part is not sent as the whole, since what a person said after it may take it back (a negation that
    /// is not finished is no phrase). All that was heard, the part and what followed it, is kept as text to write over by hand (`keep_as_heard`), and nothing is sent.
    fn keep_the_part_and_what_followed(&mut self, notice: Notice, now: Instant, fx: &mut Vec<Effect>) {
        let heard = self.cap.as_ref().map(|cap| joined(&cap.before, &cap.words));
        if let Some(heard) = heard {
            self.keep_as_heard(&heard);
        }
        self.drop_capture(fx);
        self.tell(notice, now);
        self.armed = false;
        self.rest(now, Duration::ZERO);
    }

    /// The last words of the talk did not come in time: the words of the recognizers before it are the talk, and go, unless the open recognizer showed words after them (`part_only`). Whether there were any.
    pub(super) fn timed_out_with_words_before(&mut self, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if self.part_only() {
            self.keep_the_part_and_what_followed(Notice::DidNotFinish, now, fx);
            return true;
        }
        let Some(cap) = self.cap.as_mut().filter(|cap| !cap.before.is_empty()) else { return false };
        cap.last = Some(cap.before.clone());
        cap.over = true;
        // The recognizer that gave no last words is let go of, since it was asked and did not answer.
        fx.push(Effect::Cancel(cap.id));
        self.finished(now, fx);
        true
    }
}
