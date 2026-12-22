//! A hands-free talk that goes on over the end of a phrase.
//!
//! A recognizer says its last words by itself when the person pauses, and the microphone that it had goes with it. Hands-free, that is the middle of a talk and not its end: the phrase waits out
//! its grace period, in which the person may say more, and a microphone that is shut for that time hears nobody. So the talk goes on over a recognizer of its own, from where the last one ended, as
//! it does under a key that is held (`held`): what the one before it said in full stands in front of what the next says (`Cap::before`), and the whole is one message, sent once.
//!
//! The end of a phrase is not taken while a person is speaking either. The words of a recognizer come after the voice, and its last words after the pause that it waited for, so the clock of the
//! words alone can run out on a person who has begun again. The levels of the microphone say it, read as the watch for a cut reads them (`onset::Talking`): a stretch of sound that a person makes
//! puts the end off while it lasts and a moment after it, for at most `SOUND_WAIT` from the last words, so that a room that is never quiet does not hold a phrase for ever. A hum that stays one
//! level is the room, and is not waited for.
//!
//! A microphone that went, that another part of the app took, or a leave to listen that was withdrawn is no quiet room: it is told, and a phrase that was said in full is not lost with it. It is kept
//! (`keep_what_was_said_in_full`) and is not sent, nothing listens over it, and it goes once, when the person says so. A talk by the key that loses its microphone keeps what it said in full the same
//! way (`held`).
//!
//! The first words of a talk are not lost without a trace where a recognizer ends them either: the last words that come empty or never come, a recognizer that fails after them, a window that is left
//! and a machine that sleeps under an open talk. What was said in full is kept as above, and what a recognizer had made of the first words is kept as text to write over by hand (`keep_what_was_heard`,
//! `keep_as_heard`), and is never sent by anything but the person's own Send. A Thread that is moved, or that cannot be reached, keeps a phrase that was said in full the same way (`keep_a_phrase`), in
//! place of first words that were kept before it and behind words that wait for an agent at work.
//!
//! On a Mac the speech layer begins the recognizer again by itself inside one talk (`speech::restart`) and says the talk's last words only when it cannot go on. What ends a capture there is the
//! end of that talk, and the one new talk that is begun here is the only restart made here: a capture that is no more than a second old is not gone on over, a failure of the new talk begins
//! nothing (the phrase goes when its grace period is out), and a loss that the old capture names after the new one began is let go of with it.

use super::super::onset::Talking;
use super::held::WELL_BEGUN;
use super::*;
use crate::speech::MIC_GONE;

/// How long after the last frame of a person's sound the end of a phrase is still put off: more than the dip between two words, so that speech is one stretch, and less than a pause to think.
const SOUND_HOLD: Duration = Duration::from_millis(400);

/// How long from the last words a sound may put the end of a phrase off. A recognizer has made words of speech in a few seconds: a sound that has made none by then is not waited for any more.
const SOUND_WAIT: Duration = Duration::from_secs(4);

/// What the levels of a talk's microphone say of a person's sound in it, as they come. It keeps the shape of the levels only, as `Talking` does.
#[derive(Default)]
pub(super) struct Sounding {
    talking: Talking,
    /// The levels that came together at `beat_at`: a microphone gives them in a beat, the last of them at its end, and they are read as such.
    beat: Vec<f32>,
    beat_at: Option<Instant>,
    /// The last moment at which a person was taken to be speaking.
    seen: Option<Instant>,
}

impl Sounding {
    /// A level of the microphone, read at `now`.
    pub(super) fn note(&mut self, level: f32, now: Instant) {
        if self.beat_at.is_some_and(|at| at != now) {
            self.read();
        }
        self.beat_at = Some(now);
        self.beat.push(level);
    }

    /// The levels of the last beat are looked at together.
    fn read(&mut self) {
        let Some(at) = self.beat_at else { return };
        if self.beat.is_empty() {
            return;
        }
        self.talking.frames(&self.beat, at);
        self.beat.clear();
        if self.talking.speaking(at) {
            self.seen = Some(at);
        }
    }

    /// Whether a person was speaking within a moment before `now`.
    pub(super) fn holds(&mut self, now: Instant) -> bool {
        self.read();
        self.seen.is_some_and(|seen| now.saturating_duration_since(seen) < SOUND_HOLD)
    }

    /// The last moment at which a person was taken to be speaking, if one was.
    pub(super) fn last(&mut self) -> Option<Instant> {
        self.read();
        self.seen
    }
}

impl Cap {
    /// When the phrase of this talk goes if nothing more is said and it is not cancelled. The grace period is counted from the last that the person was heard to say or to sound, the later of the
    /// recognizer's last change of words and the last stretch of sound, so that the quiet that ended the phrase is inside it and no second wait follows it. A phrase that is found out late (a
    /// recognizer that says its last words by itself after a long quiet) goes as soon as it is found, and never before `now`.
    pub(super) fn goes_at(&mut self, now: Instant, grace: Duration) -> Instant {
        let last = self.sound.last().map_or(self.words_at, |sound| sound.max(self.words_at));
        (last + grace).max(now)
    }
}

impl Machine {
    /// Whether the end of what was said is not to be taken now, because a person is speaking: their sound is in the levels, and the last words are not so old that the sound is more likely to be no
    /// one's. What the recognizer said in full is what goes, and a recognizer that was asked for its last words is given the time that it was promised, so neither is waited for by the sound.
    pub(super) fn sound_holds_the_end(&mut self, now: Instant) -> bool {
        let wait = self.cfg.timing.end_of_speech + SOUND_WAIT;
        let Some(cap) = self.cap.as_mut() else { return false };
        if cap.over || cap.stopped.is_some() || now.saturating_duration_since(cap.words_at) >= wait {
            return false;
        }
        cap.sound.holds(now)
    }

    /// A person speaks while the phrase waits to go: the time that it has is counted again from their sound.
    pub(super) fn put_off_by_sound(&mut self, now: Instant) {
        if !self.sound_holds_the_end(now) {
            return;
        }
        let until = now + self.cfg.timing.grace;
        if let Some((at, _)) = self.cap.as_mut().and_then(|cap| cap.grace.as_mut()) {
            *at = (*at).max(until);
        }
    }

    /// The recognizer of a hands-free talk said its last words by itself, and the phrase waits to go: the talk goes on over a recognizer of its own, with the time that the phrase has. It does not
    /// where the talk is as long as one may be, where the recognizer ended at once (that is a fault and no end of what it was asked to hear, and a fault never becomes a loop of recognizers),
    /// where there was nothing in what it said, and where what it said is the voice's own coming back: those wait as they always did and go when their time is out.
    pub(super) fn goes_on(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(cap) = self.cap.as_ref() else { return };
        let Some(text) = cap.last.clone() else { return };
        let t = &self.cfg.timing;
        if self.mode != Mode::HandsFree
            || cap.stopped.is_some()
            || now.saturating_duration_since(cap.since) < WELL_BEGUN
            || now.saturating_duration_since(cap.opened) >= t.longest
            || self.is_the_replys_own(&text, now)
            || self.is_a_sentence_heard_back(&text, now)
        {
            return;
        }
        let Some(old) = self.cap.take() else { return };
        // The microphone that the recognizer left open is closed, as `finished` does.
        fx.push(Effect::Cancel(old.id));
        // A talk that a cut began was a person's, as these words show: what is said next is theirs too, and cutting in is not shut by it.
        self.cut_talk_ended(old.id, &text, now);
        if self.adopted.is_some_and(|(id, _)| id == old.id) {
            self.adopted = None;
        }
        let id = self.begin_capture(false, now);
        self.phase = Phase::Pending;
        if let Some(cap) = self.cap.as_mut() {
            cap.opened = old.opened;
            cap.heard_without_tool = old.heard_without_tool;
            cap.heard_under = old.heard_under;
            cap.evidence = old.evidence;
            cap.before = text;
            cap.grace = old.grace.map(|(at, _)| (at, String::new()));
        }
        fx.push(Effect::Open { id });
    }

    /// A phrase that was said in full waits to go with a recognizer begun after it that has made no words of its own: there is nothing more to wait for it with.
    pub(super) fn nothing_more_was_said(&self) -> bool {
        self.mode == Mode::HandsFree && self.cap.as_ref().is_some_and(|cap| !cap.over && cap.stopped.is_none() && !cap.before.is_empty() && cap.words.is_empty())
    }

    /// The phrase that waits is the talk: what was said in full stands as its last words, as when the recognizer says them itself.
    pub(super) fn settle_on_what_was_heard(&mut self) {
        if let Some(cap) = self.cap.as_mut() {
            cap.over = true;
            cap.last = Some(cap.before.clone());
        }
    }

    /// What a person said in full that a loss must not take away: the last words of a recognizer that said them for a phrase that waits to go, or what the recognizers before the open one said in full
    /// (`Cap::before`). What the open one has made of anything after that is partial, and is no phrase.
    pub(super) fn said_in_full(&self) -> Option<String> {
        let cap = self.cap.as_ref()?;
        let said = if cap.over { cap.last.as_deref() } else { Some(cap.before.as_str()) };
        said.filter(|said| !said.trim().is_empty()).map(str::to_string)
    }

    /// The microphone went, was taken, or the leave to listen was withdrawn, while a phrase that was said in full waits to go (or is being asked for its last words): the phrase is whole and the
    /// person's. It is not sent, because what it waited out its grace period for, a moment to cancel it in, is cut short by the loss and nothing is sent after a leave is withdrawn; and it is not let go
    /// of either: it is kept as words that did not go are (`Kept`), and the person sends it again, writes it over or lets it go once the call can listen. `why` is the system's own words for what went,
    /// where it has any, and the person is told by the notice of the loss. Nothing is listened over kept words, and what is said after them takes their place, so that a phrase that is said
    /// again is not sent twice; only words that wait for an agent at work stay, in front of it as one text, for they were never said again.
    pub(super) fn keep_what_was_said_in_full(&mut self, why: &str) {
        if self.mode != Mode::HandsFree || self.edit.is_some() || !matches!(self.phase, Phase::Listening | Phase::Pending | Phase::Finalizing) {
            return;
        }
        match self.said_in_full() {
            Some(text) => {
                self.kept = Some(match self.kept.take() {
                    // Words that wait for an agent at work stay kept for it and in front of what was said after them, as at `commit`: neither takes the other's place.
                    Some(Kept { text: before, why: KeptWhy::NotSent(Refusal::Busy) }) => Kept { text: joined(&before, &text), why: KeptWhy::NotSent(Refusal::Busy) },
                    _ => Kept { text, why: KeptWhy::NotSent(Refusal::Declined(why.to_string())) },
                });
            }
            None => self.keep_what_was_heard(),
        }
    }

    /// The Thread that the window shows is another one (a session that was begun again in the pane, another agent, another account) while a phrase that was said in full waits to go, or is being asked
    /// for its last words. The phrase is for the Thread that the call was begun with, so nothing is handed to the one that is there now, and the talk is cut at once, as at `commit` when the look
    /// comes a moment later. It is kept as that does too, as words that did not go for that reason: a look that comes just before the grace period is out must not decide whether the person still has
    /// them. They are sent again only once the Thread they were said to is back (`resume` waits for it and `commit` asks again), and the end of the call hands them over the field to put in or let go of.
    /// Words that were only partly heard are no phrase. Words that are kept already give way to it or stay in front of it as at `commit` (`keep_a_phrase`).
    pub(super) fn keep_what_was_said_to_a_thread_that_moved(&mut self, now: Instant) {
        if self.mode != Mode::HandsFree || self.edit.is_some() || !matches!(self.phase, Phase::Listening | Phase::Pending | Phase::Finalizing) {
            return;
        }
        if let Some(text) = self.said_in_full() {
            self.keep_a_phrase(text, Refusal::Target, now);
        }
    }

    /// The Thread cannot be reached (its link is down, or it is over) while a phrase that was said in full waits to go, or is being asked for its last words. The call stands still without the person
    /// having asked for it, and what was said is not taken away with it without a trace, as when a window is left: the phrase is kept as words that did not go for the very reason that `commit` would
    /// find a moment later, and is sent again once, by the person, when the Thread can be reached and the call goes on. First words that were only partly heard are kept to write over.
    pub(super) fn keep_what_was_said_to_a_thread_out_of_reach(&mut self, now: Instant) {
        if self.mode != Mode::HandsFree || self.edit.is_some() || !matches!(self.phase, Phase::Listening | Phase::Pending | Phase::Finalizing) {
            return;
        }
        match self.said_in_full() {
            Some(text) => {
                let why = self.look.as_ref().and_then(|look| verdict(&look.facts, &text).err()).unwrap_or(Refusal::LinkDown);
                self.keep_a_phrase(text, why, now);
            }
            None => self.keep_what_was_heard(),
        }
    }

    /// Keeps a phrase that was said in full as words that did not go for `why`, and says so. What is said after kept words takes their place, so that a phrase that is said again is not sent twice,
    /// as at `commit`; words that wait for an agent at work stay in front of it as one text, since they were never said again, and words that may have gone (`KeptWhy::Uncertain`) are not taken away.
    fn keep_a_phrase(&mut self, text: String, why: Refusal, now: Instant) {
        let text = match &self.kept {
            Some(Kept { why: KeptWhy::Uncertain, .. }) => return,
            Some(Kept { text: before, why: KeptWhy::NotSent(Refusal::Busy) }) => joined(before, &text),
            _ => text,
        };
        self.keep(text, KeptWhy::NotSent(why.clone()), Notice::NotSent(why), now);
    }

    /// The window is lent to the Thread and the client of its agent has not been offered the tool (`Facts::awaits_tool`) while a phrase that was said in full waits out its grace period, with nothing
    /// more said after it. The phrase is kept at once as words that did not go, and the talk that waited with it is let go of. It is then the person's Go that the words were said inside, and it is
    /// what lets them go: once the client is offered the tool under that very yes, in the Thread they were said to, they are sent again once by the next look (`follow_the_tool_wait`), without a
    /// press. A Stop, another Go, another Thread or a pause of the call end that, as does a talk that was heard under more than one yes or under none (`Cap::heard_under`): those words wait for the
    /// person's press. Words that are being said over it, and a message that is put together, are not touched: `commit` asks again when they come to it.
    pub(super) fn hold_what_waits_for_the_tool(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.mode != Mode::HandsFree || self.edit.is_some() || self.kept.is_some() || self.phase != Phase::Pending {
            return;
        }
        if !self.cap.as_ref().is_some_and(|cap| cap.over) && !self.nothing_more_was_said() {
            return;
        }
        let Some(text) = self.said_in_full() else { return };
        let under = self.cap.as_ref().and_then(|cap| cap.heard_under.clone());
        let armed = self.armed;
        self.drop_capture(fx);
        self.keep(text.clone(), KeptWhy::NotSent(Refusal::NotReady), Notice::NotSent(Refusal::NotReady), now);
        self.tool_wait = under.map(|under| ToolWait { text, under, armed });
        self.armed = false;
        self.rest(now, Duration::ZERO);
    }

    /// What the open recognizer had heard so far, where a talk is lost before anything of it was said in full (`said_in_full` has nothing): the person's first words, which are text for them to write
    /// over by hand and nothing more. Only where nothing is kept, or the words that are kept are only partly heard themselves and what is heard now takes their place: words that wait for the person,
    /// whole or not, are never taken away for these. Where something was said in full this keeps nothing, and what the open recognizer made of anything after it is never put beside it: it is partial,
    /// and a recognizer that goes on may repeat what came before.
    pub(super) fn keep_what_was_heard(&mut self) {
        if self.said_in_full().is_some() {
            return;
        }
        let Some(heard) = self.cap.as_ref().map(|cap| cap.words.clone()) else { return };
        self.keep_as_heard(&heard);
    }

    /// The same, for words that a recognizer that is gone already had made so far (`finished` has taken it): the last words of a talk that came empty, or never came. `heard` is only put where
    /// nothing is kept, or where what is kept is partial too and the newer words take its place.
    pub(super) fn keep_as_heard(&mut self, heard: &str) {
        if !matches!(&self.kept, None | Some(Kept { why: KeptWhy::Partial, .. })) {
            return;
        }
        let heard = heard.trim();
        if !heard.is_empty() {
            self.kept = Some(Kept { text: heard.to_string(), why: KeptWhy::Partial });
        }
    }
}

/// Whether `why` is what the adapter says of a microphone that went away: Windows says it as the failure of what listens, the Mac's adapter as a microphone that was lost (`Input::MicLost`).
pub(super) fn is_mic_gone(why: &str) -> bool {
    why == tr!(MIC_GONE).to_string()
}
