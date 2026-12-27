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
//! A short, complete order for a window that the Thread has lent (`Machine::is_a_quick_order`) has less to wait for, and nothing else has. "Open the settings" is the whole of what was said and the
//! window is the agent's to move, so the grace period of such a phrase is `Timing::order_grace` and a sound with no words in it puts its end off for at most `Timing::order_sound_wait`. It is the wait
//! that is shorter and never the speech: what the person says or sounds in that time puts the end off as it does for any phrase, and a cancel drops it as it does any phrase. A phrase that is not wholly an
//! order of a kind that `is_a_short_order` knows (a fragment, two orders in one, a question, a long request, anything that sends, spends, deletes or answers for the person, or words of another language)
//! keeps the whole of its grace, and so does every phrase over a window that is not lent.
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
    first: Option<Instant>,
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
            self.first.get_or_insert(at);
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
    /// The last moment at which the person was heard to say or to sound anything in this talk: the later of the recognizer's last change of words and the last stretch of sound.
    fn last_heard(&mut self) -> Instant {
        self.sound.last().map_or(self.words_at, |sound| sound.max(self.words_at))
    }

    /// When the phrase of this talk goes if nothing more is said and it is not cancelled. The grace period is counted from the last that the person was heard to say or to sound, the later of the
    /// recognizer's last change of words and the last stretch of sound, so that the quiet that ended the phrase is inside it and no second wait follows it. A phrase that is found out late (a
    /// recognizer that says its last words by itself after a long quiet) goes as soon as it is found, and never before `now`.
    pub(super) fn goes_at(&mut self, now: Instant, grace: Duration) -> Instant {
        (self.last_heard() + grace).max(now)
    }
}

impl Machine {
    /// A pause between answers in a hands-free call or between orders in a shared window is normal.
    /// No missing input, changed grant, earlier words or unready Thread qualifies. A recognizer that restarted gets time for its first level.
    pub(super) fn quiet_between_turns(&self, cap: &Cap, now: Instant) -> bool {
        use super::super::evidence::SETTLE;
        let at = cap.stopped.unwrap_or(now);
        // Even a very quiet room gives changing levels. A missing stream, pure zeros or a full meter frozen at a single value is not evidence of live input.
        let fresh = cap.sound.beat_at.is_some_and(|last| at.saturating_duration_since(last) < SETTLE);
        let live = fresh && self.levels.iter().any(|level| level.is_finite() && *level > 0.0)
            && (self.levels.len() < LEVELS || self.levels.iter().any(|level| *level != self.levels[0]));
        let shared = self.attended && cap.lent_from.as_ref().is_some_and(|mark| {
            self.look.as_ref().is_some_and(|look| look.facts.lent_under.as_ref() == Some(mark) && !look.facts.awaits_tool)
        });
        self.mode == Mode::HandsFree && (shared || self.between_answers(cap)) && self.can_listen() && self.edit.is_none() && self.kept.is_none()
            && !cap.held && !cap.lent_moved && !cap.heard_without_tool && cap.before.is_empty() && cap.words.is_empty() && !cap.evidence.had_words()
            && (live || at.saturating_duration_since(cap.opened) < SETTLE)
    }

    // Only a call that already spoke back may continue through room tone. Preserve the initial
    // microphone check, and never let this exception follow a window grant or a pending task.
    fn between_answers(&self, cap: &Cap) -> bool {
        !self.attended && self.is_conversation() && self.sent.is_none() && self.held.is_none()
            && self.spoken.as_ref().is_some_and(|speech| !speech.sample)
            && cap.lent_from.is_none() && self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_none())
    }

    // A natural endpoint or a measured short burst followed by live
    // quiet can finish an answer. Missing levels never prove a pause.
    pub(super) fn settled_answer(&self, cap: &Cap, text: &str, now: Instant) -> bool {
        if cap.held || cap.lent_moved || cap.heard_without_tool || cap.crossed_handoff
            || !cap.before.is_empty() || !self.between_answers(cap)
        {
            return false;
        }
        let sound = &cap.sound;
        let short = sound.first.zip(sound.seen).is_some_and(|(first, last)| {
            last.saturating_duration_since(first) <= self.cfg.timing.end_of_speech
        });
        let settled = if cap.over {
            sound.first.is_none() || short
        } else {
            short && sound.talking.has_levels(now) && !sound.talking.speaking(now)
        };
        settled && !self.playback_copy(cap.id, text, now)
    }

    /// Whether the end of what was said is not to be taken now, because a person is speaking: their sound is in the levels, and the last words are not so old that the sound is more likely to be no
    /// one's. What the recognizer said in full is what goes, and a recognizer that was asked for its last words is given the time that it was promised, so neither is waited for by the sound. A short order
    /// is a few words, so a sound that has made none in `Timing::order_sound_wait` is no more of it.
    pub(super) fn sound_holds_the_end(&mut self, now: Instant) -> bool {
        let sound_wait = if self.is_a_quick_order(now) { self.cfg.timing.order_sound_wait.min(SOUND_WAIT) } else { SOUND_WAIT };
        let wait = self.cfg.timing.end_of_speech + sound_wait;
        let Some(cap) = self.cap.as_mut() else { return false };
        if cap.over || cap.stopped.is_some() || now.saturating_duration_since(cap.words_at) >= wait {
            return false;
        }
        cap.sound.holds(now)
    }

    /// A person speaks while the phrase waits to go: the time that it has is counted again from their sound. A short order that nobody speaks over (the sound that held it is over, or was held to its
    /// bound) goes `Timing::order_grace` after the last that was heard of the person, and never later than it would have gone: the shorter time only ever takes from the wait, and what is said or sounded
    /// in it gives the whole of it back.
    pub(super) fn put_off_by_sound(&mut self, now: Instant) {
        let quick = self.is_a_quick_order(now);
        let t = &self.cfg.timing;
        let (grace, order_grace) = (t.grace, t.order_grace.min(t.grace));
        if self.sound_holds_the_end(now) {
            let until = now + if quick { order_grace } else { grace };
            if let Some((at, _)) = self.cap.as_mut().and_then(|cap| cap.grace.as_mut()) {
                *at = (*at).max(until);
            }
        } else if quick && let Some(cap) = self.cap.as_mut() {
            let by = (cap.last_heard() + order_grace).max(now);
            if let Some((at, _)) = cap.grace.as_mut() {
                *at = (*at).min(by);
            }
        }
    }

    /// Whether the phrase of the open talk is a short, complete order for a window that is lent to this Thread, so that it goes sooner (`Timing::order_grace`, `Timing::order_sound_wait`). It is said
    /// hands-free over a window that the Thread has lent, it is an order that `is_a_short_order` knows and nothing else, nothing is kept that it would go with, and it is neither the reply that the voice
    /// said nor the sentence that the person asked to hear it by, given back by the room. Whatever fails any of that is waited for as every phrase is.
    pub(super) fn is_a_quick_order(&self, now: Instant) -> bool {
        let Some(cap) = self.cap.as_ref() else { return false };
        if cap.held || cap.stopped.is_some() {
            return false;
        }
        let text = match &cap.last {
            Some(last) if cap.over => last.clone(),
            _ => joined(&cap.before, &cap.words),
        };
        self.is_a_quick_order_text(&text, now)
    }

    fn is_a_quick_order_text(&self, text: &str, now: Instant) -> bool {
        self.mode == Mode::HandsFree
            && self.kept.is_none()
            && self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some())
            && is_a_short_order(text)
            && !self.is_the_replys_own(text, now)
            && !self.is_a_sentence_heard_back(text, now)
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
            || self.playback_copy(cap.id, &text, now)
        {
            return;
        }
        // Whether what was said in full is a short order is asked before the talk that said it is gone, and the time that such an order has is counted from what that talk last heard of the person: the
        // shorter time is taken from the wait that is carried over, and never added to it.
        let quick = self.is_a_quick_order_text(&text, now);
        let order_grace = t.order_grace.min(t.grace);
        let Some(mut old) = self.cap.take() else { return };
        let order_at = (old.last_heard() + order_grace).max(now);
        // The microphone that the recognizer left open is closed, as `finished` does.
        fx.push(Effect::Cancel(old.id));
        // A talk that a cut began was a person's, as these words show: what is said next is theirs too, and cutting in is not shut by it.
        let interrupted = self.cut_talk == Some(old.id) && self.is_conversation();
        if !interrupted {
            self.cut_talk_ended(old.id, &text, now);
        }
        if self.adopted.is_some_and(|(id, _)| id == old.id) {
            self.adopted = None;
        }
        let id = self.begin_capture(false, now);
        if interrupted {
            self.cut_talk = Some(id);
        }
        #[cfg(target_os = "macos")]
        {
            if self.audio.unverified == Some(old.id) {
                self.audio.unverified = Some(id);
            }
            self.conversation.completed = self.audio.capture.take()
                .filter(|(capture, _)| *capture == old.id && old.before.is_empty())
                .map(|(_, tap)| (id, tap));
        }
        self.phase = Phase::Pending;
        if let Some(cap) = self.cap.as_mut() {
            cap.opened = old.opened;
            cap.heard_without_tool = old.heard_without_tool;
            cap.heard_under = old.heard_under;
            // The same utterance still needs one uninterrupted window grant.
            cap.lent_from = old.lent_from;
            cap.lent_moved = old.lent_moved;
            cap.crossed_handoff = old.crossed_handoff;
            cap.evidence = old.evidence;
            cap.before = text;
            cap.grace = old.grace.map(|(at, _)| (if quick { at.min(order_at) } else { at }, String::new()));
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
    pub(super) fn keep_a_phrase(&mut self, text: String, why: Refusal, now: Instant) {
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
        let under = self.cap.as_ref().filter(|cap| !cap.crossed_handoff).and_then(|cap| cap.heard_under.clone());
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

/// The most words that a short order has, not counting a word of politeness: a longer phrase is a request, or dictation, and its end is waited for as any phrase's is.
const MOST_ORDER_WORDS: usize = 6;

/// Speech recognition vocabulary is independent of the language of the window. If the vocabulary cannot be read, every utterance gets the full wait.
#[derive(serde::Deserialize)]
struct Vocabulary {
    lookups: Vec<(String, String, String)>,
    polite: std::collections::HashSet<String>,
    order_verbs: std::collections::HashSet<String>,
    order_alone: std::collections::HashSet<String>,
    joins: std::collections::HashSet<String>,
    leaves_open: std::collections::HashSet<String>,
    for_the_person: std::collections::HashSet<String>,
    for_the_person_stems: std::collections::HashSet<String>,
    modifiers: std::collections::HashSet<String>,
    clicks: std::collections::HashSet<String>,
}

static ORDERS: std::sync::LazyLock<Option<Vocabulary>> = std::sync::LazyLock::new(|| toml::from_str(include_str!("short_orders.toml")).ok());

/// Whether `text` is a short, complete order for a window, in English or in Russian, of the kind that nothing said after it changes: one of `ORDER_VERBS` and a few words that say what it is done to, with no
/// word that joins another order to it, that leaves it open, or that `FOR_THE_PERSON` has. It ends in a full stop, a bang or nothing: any other mark inside it or at its end (a comma, a question, a dash,
/// three dots) says that more is to come or that the sentence is no order. What is not wholly known is no order here, and is waited for as any phrase is.
pub(super) fn is_a_short_order(text: &str) -> bool {
    let Some(vocab) = ORDERS.as_ref() else { return false };
    let text = text.to_lowercase().replace('ё', "е");
    let trimmed = text.trim();
    let body = trimmed.strip_suffix(['.', '!']).unwrap_or(trimmed).trim_end();
    if body.is_empty() || !body.chars().all(|c| c.is_alphanumeric() || c.is_whitespace() || matches!(c, '-' | '\'' | '\u{2019}')) {
        return false;
    }
    let mut words: Vec<&str> = body.split_whitespace().collect();
    if words.first().is_some_and(|word| vocab.polite.contains(*word)) {
        words.remove(0);
    }
    if words.last().is_some_and(|word| vocab.polite.contains(*word)) {
        words.pop();
    }
    // The kind of click is a word before the click, and is no part of what is clicked.
    if words.len() > 1 && vocab.modifiers.contains(words[0]) && vocab.clicks.contains(words[1]) {
        words.remove(0);
    }
    let Some(&verb) = words.first() else { return false };
    if words.len() > MOST_ORDER_WORDS || !vocab.order_verbs.contains(verb) {
        return false;
    }
    if words.len() == 1 {
        return vocab.order_alone.contains(verb);
    }
    let last = words[words.len() - 1];
    !vocab.leaves_open.contains(last)
        && !words.iter().any(|word| vocab.joins.contains(*word) || vocab.for_the_person.contains(*word) || vocab.for_the_person_stems.iter().any(|stem| word.starts_with(stem.as_str())))
}

// Keep the original label intact. Only the closed lookup grammar is eligible
// for the same checks as a direct press, never a partial or a second request.
pub(super) fn lookup_title(words: &str) -> Option<String> {
    let vocab = ORDERS.as_ref()?;
    let text = words.trim();
    let body = text.strip_suffix(['.', '!']).unwrap_or(text);
    let lower = body.to_lowercase().replace('ё', "е");
    vocab.lookups.iter().find_map(|(prefix, suffix, verb)| {
        let title = lower.strip_prefix(prefix)?.strip_suffix(suffix)?.trim();
        if title.is_empty() || !is_a_short_order(&format!("{verb} {title}")) {
            return None;
        }
        let original = body.split_whitespace().skip(prefix.split_whitespace().count())
            .take(title.split_whitespace().count()).collect::<Vec<_>>().join(" ");
        (original.to_lowercase().replace('ё', "е") == title).then_some(original)
    })
}

pub(super) fn complete_lookup(words: &str) -> bool {
    lookup_title(words).is_some()
}

#[cfg(test)]
mod tests {
    use super::{complete_lookup, is_a_short_order};

    #[test]
    fn only_complete_unambiguous_lookups_use_the_short_wait() {
        assert!(complete_lookup("Найди в этом окне кнопку Настройки и нажми её."));
        assert!(complete_lookup("Find the Contacts button and click it"));
        for words in ["Найди кнопку Удалить и нажми её", "Найди кнопку Контакты и нажми", "Find the Send button and click it", "Find the Tools button and click it twice"] {
            assert!(!complete_lookup(words));
        }
    }

    #[test]
    fn a_short_complete_order_for_a_window_is_known_in_english_and_in_russian() {
        for text in [
            "Open the settings.", "open settings", "Please open the settings", "open the settings please", "Click the Save button.", "click on the settings icon", "Scroll down.", "scroll down a little bit",
            "Go back.", "go to the settings tab", "Select all.", "switch to the browser", "Close this tab", "double click the file", "right-click the icon", "Refresh.", "reload", "Maximize", "press escape",
            "Открой настройки.", "открой настройки пожалуйста", "Пожалуйста открой настройки", "нажми на кнопку сохранить", "закрой окно", "прокрути вниз", "перейди на вкладку браузера", "Обнови.",
            "Нажми Escape", "Щёлкни по значку.",
        ] {
            assert!(is_a_short_order(text), "{text:?}");
        }
    }

    #[test]
    fn a_fragment_two_orders_a_long_request_or_a_question_is_no_short_order() {
        for text in [
            // Not finished: a word that wants more, or an order that has no object.
            "open", "open the", "click on", "click on the", "open the settings and", "go to", "scroll", "click the blue", "open my", "open the first", "show me how", "please", "открой", "открой настройки и",
            "нажми на", "нажми на синюю", "right click",
            // More than one order, or more than a few words.
            "open the settings and click save", "open the terminal then close it", "открой почту и календарь", "click save, then close", "open the settings page in the sidebar menu",
            "click the save button in the dialog",
            // A question, a sentence, or the sign of more to come.
            "can you open the settings", "open the settings?", "Open the settings, please.", "open the settings...", "open the settings.. ", "what is the settings page", "open the settings;",
            // Not an order for a window.
            "delete the file", "send it", "tell me about the settings", "the settings", "hello", "",
        ] {
            assert!(!is_a_short_order(text), "{text:?}");
        }
    }

    #[test]
    fn what_answers_for_the_person_sends_spends_or_takes_away_is_never_a_short_order() {
        for text in [
            "click yes", "click ok", "press enter", "click delete", "select all and delete", "click allow", "go ahead", "go on", "click continue", "click send", "click buy now", "open the password manager",
            "click accept", "choose remove", "press return", "click install", "click apply", "open the token", "log out", "нажми ок", "нажми да", "нажми разрешить", "нажми удалить", "нажми отправить",
            "открой пароли", "нажми подтвердить", "нажми продолжить", "выбери оплатить",
        ] {
            assert!(!is_a_short_order(text), "{text:?}");
        }
    }
}
