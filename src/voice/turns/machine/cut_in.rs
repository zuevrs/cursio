//! Watch only while a reply plays. A failed watch stays closed for that reply,
//! then the next playback gets a fresh measurement on the current route.

use super::super::barge::{CutIn, Limit, Platform, Processing, Route, Sound, Way, decide};
use super::super::onset::{Onset, Sight};
use super::*;

/// The microphone, open for its level alone while a reply is said.
pub(super) struct Watch {
    pub(super) id: CaptureId,
    route: Route,
    /// What the levels come to: a person, or a room that cannot tell one.
    onset: Onset,
    /// When the person who was last told apart began, so that one stretch of speech is counted once.
    person: Option<Instant>,
}

impl Machine {
    /// The conversation wants to be told the sound path on every beat: only a person who asked to cut in by speaking has any use for it.
    pub fn wants_sound(&self) -> bool {
        self.cfg.interrupt_by_voice && !matches!(self.phase, Phase::Ended(_))
    }

    // A built-in call uses processing on the watch and on the talk adopted from it.
    // The ordinary microphone must still hear a first phrase from another application.
    pub(crate) fn process_regular_input(&self) -> bool {
        self.wants_sound() && self.mode == Mode::HandsFree && self.cfg.platform != Platform::Mac
    }

    /// The watch that is open now, if one is.
    pub fn watching(&self) -> Option<CaptureId> {
        self.watch.as_ref().map(|watch| watch.id)
    }

    /// How many times a person was told apart from the voice while it was said (a test's way of seeing that speech was noticed and the voice's own leak was not).
    pub fn onsets(&self) -> u32 {
        self.onsets
    }

    /// What is said of cutting in: nothing unless it was asked for, and then that it is on, or exactly why it is not.
    pub fn cut_in(&self) -> CutIn {
        let decision = self.decision();
        if self.phase == Phase::Speaking && self.watch.is_none() && decision.is_ok() {
            return CutIn::Held(Limit::NoWatch);
        }
        CutIn::of(&decision)
    }

    fn decision(&self) -> Result<Way, Limit> {
        let way = decide(self.cfg.platform, self.cfg.interrupt_by_voice, self.mode == Mode::HandsFree, &self.sound, self.cfg.proven)?;
        match &self.shut {
            Some(limit) => Err(limit.clone()),
            None => Ok(way),
        }
    }

    /// The system says where the voice goes now. A route that is not the one that was measured gives what shut cutting in another chance. A reading that names no route is no evidence of
    /// a change, and the one that comes after it is held to the route that was last named: a lock is never lifted for want of an answer.
    pub(super) fn sounded(&mut self, sound: Sound) {
        if sound.route != Route::Unknown {
            if sound.route != self.named {
                self.shut = None;
            }
            self.named = sound.route;
        }
        if self.watch.is_some() && self.sound.route == Route::Speakers && sound.route == Route::Speakers
            && sound.processing != Processing::On && self.shut.is_none()
            // The PC opens WASAPI asynchronously. Allow only the initial measurement
            // to wait for readback. Once verified, losing it retires the watch.
            && !(self.cfg.platform == Platform::Windows && sound.processing == Processing::Unknown
                && self.sound.processing == Processing::Unknown)
        {
            // No readback from a running input, or processing went away. Never reopen on every tick.
            self.shut = Some(Limit::Speakers);
        }
        self.sound = sound;
    }

    // A closed input cannot say whether processing is actually running. A proven
    // speaker route can open for measurement only. No level is used until readback.
    pub(crate) fn measuring_speakers(&self) -> bool {
        self.watch.is_some() && self.sound.route == Route::Speakers
    }

    fn can_measure_processing(&self) -> bool {
        self.cfg.platform.has_a_path() && self.cfg.interrupt_by_voice && self.mode == Mode::HandsFree
            && self.sound.watch && self.sound.route == Route::Speakers
            // Off can describe the ordinary recognizer we just cancelled. Only the
            // new watch can establish whether its own echo control is running.
            && (self.sound.processing == Processing::Unknown || (self.watch.is_none()
                && self.cfg.platform == Platform::Mac && self.sound.processing == Processing::Off))
            && self.shut.is_none() && (self.cfg.proven.contains(&(self.cfg.platform, Way::Cancelled))
                || (self.cfg.platform == Platform::Windows && self.cfg.proven.contains(&(Platform::Windows, Way::ActiveCancellationOnly))))
    }

    pub(super) fn sync_watch(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        // The driver polls the route before draining levels. A formerly
        // isolated input cannot vouch for a different route in that batch.
        if self.watch.as_ref().is_some_and(|watch| watch.route != self.sound.route)
            && let Some(old) = self.watch.take()
        {
            fx.push(Effect::Unwatch(old.id));
            // Processing was measured on the old speaker input. Retire
            // that graph before judging the new route on the next beat.
            if self.cfg.platform == Platform::Mac && old.route == Route::Speakers { return }
        }
        let wanted = self.phase == Phase::Speaking && self.can_listen() && (self.decision().is_ok() || self.can_measure_processing());
        match (self.watch.is_some(), wanted) {
            (false, true) => {
                // On Mac, opening the processed speaker input rebuilds the
                // output graph. After a device handoff wait for the next Speak.
                let starting = matches!(fx.last(), Some(Effect::Speak { .. }));
                #[cfg(target_os = "macos")]
                let starting = starting || matches!(fx.last(), Some(Effect::Realtime(_)));
                if self.cfg.platform == Platform::Mac && self.sound.route == Route::Speakers && !starting {
                    return;
                }
                // Readback from an ordinary capture cannot authorize the next
                // Windows watch. The driver reports that watch's own stream.
                if self.cfg.platform == Platform::Windows && self.sound.route == Route::Speakers {
                    self.sound.processing = Processing::Unknown;
                }
                self.captures += 1;
                let id = CaptureId::new(self.call, self.captures);
                self.watch = Some(Watch { id, route: self.sound.route, onset: Onset::new(self.cfg.tuning.clone(), now), person: None });
                // Starting voice processing rebuilds the Mac audio graph. Do it before
                // playback so the transition cannot cut a syllable out of the reply.
                let at = if self.measuring_speakers() && starting {
                    fx.len() - 1
                } else {
                    fx.len()
                };
                fx.insert(at, Effect::Watch { id });
            }
            (true, false) => {
                if let Some(watch) = self.watch.take() {
                    fx.push(Effect::Unwatch(watch.id));
                }
            }
            _ => {}
        }
    }

    /// Whether `id` names the watch that is open now.
    pub(super) fn is_watch(&self, id: CaptureId) -> bool {
        self.watch.as_ref().is_some_and(|watch| watch.id == id)
    }

    pub(crate) fn duplex_reply(&self) -> Option<&str> {
        let talk = self.talk.as_ref()?;
        (self.conversation.enabled && self.measuring_speakers() && talk.kind != Saying::Sample)
            .then_some(talk.text.as_str())
    }

    /// The local recognizer opened for this reply. Only its independent
    /// transcript can interrupt, even if a level arrives first.
    pub(crate) fn require_watch_words(&mut self, id: CaptureId) {
        if let Some(watch) = self.watch.as_mut().filter(|w| w.id == id) {
            watch.onset.require_words();
        }
    }

    pub(super) fn recognized_interruption(&mut self, id: CaptureId, now: Instant, fx: &mut Vec<Effect>) {
        if self.is_watch(id) && self.decision().is_ok() && self.can_listen() && self.duplex_reply().is_some() {
            self.person_cuts_in(now, now, fx);
        }
    }

    /// What the watch says. It has no recognizer: a level is all it gives, and what else it claims to say is let go of, unread.
    pub(super) fn watched(&mut self, heard: Heard, now: Instant, fx: &mut Vec<Effect>) {
        match heard {
            Heard::Level(level) => self.watch_levels(&[level], now, fx),
            Heard::Failed(why) => self.watch_lost(why, fx),
            Heard::Access(answer) => self.access(answer, now, fx),
            Heard::Words(_) | Heard::Said(_) => self.ignored += 1,
        }
    }

    /// A level of the microphone: a person who begins to speak is counted, and a voice or a room that cannot be told from one shuts the microphone.
    pub(super) fn watch_levels(&mut self, levels: &[f32], now: Instant, fx: &mut Vec<Effect>) {
        if self.decision().is_err() { return }
        let Some(watch) = &mut self.watch else { return };
        match watch.onset.batch(levels, now) {
            Sight::Nothing => {}
            Sight::Leak => self.shut_cut_in(Limit::Leaks, fx),
            Sight::Person { began } => {
                if watch.person != Some(began) {
                    watch.person = Some(began);
                    self.person_cuts_in(began, now, fx);
                }
            }
        }
    }

    /// A person was told apart from the voice, over it. The voice is silenced, and the microphone that was open for its level becomes their talk, from just before they began.
    fn person_cuts_in(&mut self, began: Instant, now: Instant, fx: &mut Vec<Effect>) {
        let Some(watch) = self.watch.take() else { return };
        self.onsets += 1;
        let preroll = watch.onset.preroll(began, now);
        #[cfg(target_os = "macos")]
        let from_audio = self.audio.reply.is_some();
        self.cut_voice(now, fx);
        let id = self.begin_capture(false, now);
        #[cfg(target_os = "macos")]
        if from_audio { self.audio.unverified = Some(id); }
        // The quiet that ends a hands-free listening is counted from the cut and not from a talk that was over long ago.
        self.listening_since = Some(now);
        self.adopted = Some((id, now));
        self.cut_talk = Some(id);
        fx.push(Effect::Adopt { watch: watch.id, id, preroll });
    }

    /// The talk that a cut began has had no words for as long as it may: the guard took a sound for a person, and is shut. Words that came show that it was right.
    pub(super) fn adopted_silent(&mut self, now: Instant) {
        let Some((id, at)) = self.adopted else { return };
        match self.cap.as_ref().filter(|cap| cap.id == id) {
            // A short interruption can arrive as a final without any partial.
            Some(cap) if !cap.words.is_empty() || cap.last.is_some() || !cap.before.is_empty() => self.adopted = None,
            Some(_) if now.saturating_duration_since(at) >= self.cfg.tuning.words_within => {
                self.adopted = None;
                self.shut = Some(Limit::Mistook);
            }
            Some(_) => {}
            // The talk is over, by the person's own doing or by what came of it: nothing was shown wrong.
            None => self.adopted = None,
        }
    }

    /// The talk that a cut began has said its last words: if they are the reply's own, what was told for a person was the voice in the microphone, and cutting in is shut until the next reply.
    pub(super) fn cut_talk_ended(&mut self, id: CaptureId, text: &str, now: Instant) {
        if self.cut_talk != Some(id) {
            return;
        }
        self.cut_talk = None;
        if self.is_the_replys_own(&squeezed(text), now) {
            self.shut = Some(Limit::Leaks);
        }
    }

    /// The talk that a cut began failed, or the microphone went: with no words yet, cutting in is shut for the reason that was given.
    pub(super) fn adopted_failed(&mut self, id: CaptureId, why: &str) {
        let Some((adopted, _)) = self.adopted else { return };
        if adopted != id {
            return;
        }
        self.adopted = None;
        if self.cap.as_ref().is_none_or(|cap| cap.words.is_empty()) {
            self.shut = Some(Limit::Mic(why.to_string()));
        }
    }

    /// A microphone that has given no level for as long as it may is dead, and cannot tell anyone from the voice: it is shut. Asked on every beat.
    pub(super) fn watch_starved(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.watch.as_ref().is_some_and(|watch| watch.onset.starved(now)) {
            self.shut_cut_in(Limit::Mic(String::new()), fx);
        }
    }

    /// The microphone could not be opened for the watch, or went away. Cutting in is shut until the next reply or route change; the voice goes on.
    pub(super) fn watch_lost(&mut self, why: String, fx: &mut Vec<Effect>) {
        self.shut_cut_in(Limit::Mic(why), fx);
    }

    /// The watch is shut and cutting in stays shut, with its reason, until the next reply or route change.
    fn shut_cut_in(&mut self, limit: Limit, fx: &mut Vec<Effect>) {
        if let Some(watch) = self.watch.take() {
            fx.push(Effect::Unwatch(watch.id));
        }
        self.shut = Some(limit);
    }
}
