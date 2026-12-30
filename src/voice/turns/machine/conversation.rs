//! A call can listen and answer independently of the Thread's single outstanding turn.
//! Only explicit call controls are answered locally. Requests belong to the Thread.
use super::*;
use crate::i18n::{self, Lang};

#[derive(Default)]
pub(super) struct Conversation {
    pub(super) enabled: bool,
    pub(super) interrupted: Option<TurnId>,
    pub(super) announced: Option<(TurnId, String)>,
    pub(super) realtime: bool,
    last_answer: Option<String>,
    dispatched: VecDeque<(TurnId, Instant, String)>,
    pub(super) sound_observed: bool,
    pub(super) speaker_tail: Option<Instant>,
    local_clock: Option<(CaptureId, std::sync::Arc<crate::speech::local::ear::SampleClock>)>,
}

// Recognition can repeat a final under a new capture ID while a reply is
// pending. Keep short-lived references across both native and emulated steers.
impl Conversation {
    pub(super) fn dispatched(&mut self, turn: TurnId, text: &str, now: Instant) {
        if self.dispatched.len() == 8 { self.dispatched.pop_front(); }
        self.dispatched.push_back((turn, now, text.to_owned()));
    }

    pub(super) fn refused(&mut self, turn: TurnId) {
        self.dispatched.retain(|(id, _, _)| *id != turn);
    }

    pub(super) fn duplicate(&mut self, text: &str, now: Instant) -> bool {
        self.dispatched.retain(|(_, at, _)| now.saturating_duration_since(*at) < Duration::from_secs(5));
        self.dispatched.iter().any(|(_, _, prior)| echo::is_press_echo(text, prior))
    }
}

mod companion;
pub(crate) use companion::suggest_step;

enum Local { Check, Status, Repeat, Window }

// A recognizer can drop the entire title between the lookup and the press.
// Never infer that missing title from the last turn or from the nearest button.
fn missing_button(text: &str) -> bool {
    let lower = text.to_lowercase().replace('ё', "е");
    let words = lower.split(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '!' | '?'))
        .filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let body = words.strip_prefix("найди в этом окне ").or_else(|| words.strip_prefix("найди "));
    matches!(body, Some("кнопку" | "кнопку нажми" | "кнопку и нажми" | "кнопку нажми ее" | "кнопку и нажми ее" | "кнопку нажми на нее"))
        || matches!(words.as_str(), "нажми кнопку" | "нажми на кнопку" | "press the button" | "click the button" | "find the button and click it")
}

fn intent(text: &str) -> Option<Local> {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.trim_end_matches(['?', '!', '.', '…']).to_lowercase();
    if matches!(words.as_str(), "can you hear me" | "are you there" | "ты меня слышишь" | "слышишь меня" | "ты слышишь меня" | "меня слышишь" | "слышишь" | "меня слышно" | "слышно меня" | "слышно" | "ты здесь" | "ты на связи") { return Some(Local::Check) }
    if matches!(words.as_str(), "what are you doing" | "what are you doing now" | "how is it going" | "are you still working" |  "что ты делаешь" | "что ты сейчас делаешь" | "что сейчас делаешь" | "как дела с задачей" | "что с задачей" | "ты ещё работаешь") { return Some(Local::Status) }
    if matches!(words.as_str(), "repeat" | "repeat that" | "repeat the answer" | "повтори" | "повтори ответ" | "повтори последний ответ") { return Some(Local::Repeat) }
    if matches!(words.as_str(), "is my screen shared" | "can you see my window" | "ты видишь окно" | "ты видишь моё окно" | "ты видишь мое окно") { return Some(Local::Window) }
    None
}

fn language(words: &str) -> Lang {
    if words.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')) { Lang::Ru } else { Lang::En }
}

impl Machine {
    pub(crate) fn conversation(&mut self, _port: u16, _model: &str) {
        self.forget_answers();
        self.conversation.enabled = true;
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn audio_target(&mut self, voice: &crate::config::VoiceConfig) -> bool {
        let selected = voice.realtime_port != 0 || !voice.realtime_model.is_empty() || !voice.realtime_voice.is_empty();
        #[cfg(target_os = "macos")]
        let changed = self.audio.configure(voice.realtime_port, &voice.realtime_model, &voice.realtime_voice,
            super::super::realtime::supported(voice));
        #[cfg(windows)]
        let changed = self.conversation.realtime != selected;
        self.conversation.realtime = selected;
        if changed { self.forget_answers(); }
        changed && (self.cap.is_some() || self.talk.is_some())
    }

    pub(crate) fn realtime_selected(&self) -> bool {
        self.conversation.enabled && self.conversation.realtime && self.edit.is_none()
    }

    fn realtime_available(&self) -> bool {
        #[cfg(target_os = "macos")]
        if self.audio.endpoint.is_some() && self.cfg.on_device && self.is_ours()
            && self.look.as_ref().is_some_and(|l| l.facts.lent_under.is_none() && !l.facts.awaits_tool) {
            return true;
        }
        false
    }

    pub(super) fn refuse_realtime(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        #[cfg(target_os = "macos")]
        self.audio.fail();
        self.pause(Pause::ReplyLost, now, fx);
        let why = format!("{} · {} · {}", tr!("Realtime"), tr!("Voice unavailable"), tr!("Retry"));
        self.notice = Some((Notice::Failed(why), None));
    }

    pub(super) fn check_realtime(&mut self, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if !self.realtime_selected() || self.realtime_available() { return true }
        self.refuse_realtime(now, fx);
        false
    }

    #[cfg(target_os = "macos")]
    pub(super) fn realtime_question(&mut self, capture: CaptureId, now: Instant, fx: &mut Vec<Effect>) {
        if !self.realtime_available() || !self.audio.capture.as_ref().is_some_and(|(id, _)| *id == capture) {
            return self.refuse_realtime(now, fx);
        }
        self.shut = None;
        self.speeches += 1;
        let id = SpeechId::new(self.call, self.speeches);
        // Keep the existing watch, key and mute controls. Only the transport
        // can finish this speech. No placeholder text goes to the synthesizer.
        self.spoken = None;
        self.talk = Some(Talk { id, text: String::new(), until: now + Duration::from_secs(180), kind: Saying::Announce });
        self.phase = Phase::Speaking;
        fx.push(Effect::Realtime(id));
    }

    #[cfg(target_os = "macos")]
    pub(super) fn realtime_tick(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        match self.audio.poll() {
            Ok(Some(id)) => self.spoke(id, Spoke::Finished, now),
            Ok(None) if !self.talk.as_ref().is_some_and(|t| self.audio.reply == Some(t.id) && now >= t.until) => {}
            _ => self.refuse_realtime(now, fx),
        }
    }

    pub(super) fn is_conversation(&self) -> bool {
        self.conversation.enabled && self.mode == Mode::HandsFree && self.armed && !self.muted
            && !self.mic_taken && !self.ask_waits && self.edit.is_none() && self.kept.is_none()
            && self.look.as_ref().is_some_and(|look| look.binding.as_ref() == Some(&self.binding)
                && !look.facts.awaits_tool && listen_verdict(&look.facts).is_ok())
    }

    // Only the waiting state may open a second capture. The agent still owns the original turn.
    pub(super) fn listen_during_work(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.is_conversation() && self.phase == Phase::Waiting && self.talk.is_none() && self.held.is_none()
            && self.side.is_none() && self.reopen_at.is_none_or(|at| now >= at)
            && self.sent.as_ref().is_some_and(|s| s.began && s.press.is_none() && now.saturating_duration_since(s.at) >= Duration::from_millis(100))
        {
            self.open(false, now, fx);
        }
    }

    // A reply must never wait for the full recognition timeout, or cut off the start of a question.
    fn quietly_listening(&mut self, now: Instant) -> bool {
        self.phase == Phase::Listening && self.cap.as_mut().is_some_and(|c| !c.held && !c.over && c.words.is_empty()
            && c.before.is_empty() && c.last.is_none() && !c.crossed_handoff && !c.sound.holds(now))
    }

    pub(super) fn take_floor(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.conversation.enabled && self.quietly_listening(now) {
            self.drop_capture(fx);
            self.rest(now, Duration::ZERO);
        }
    }

    pub(super) fn answer_in_call(&mut self, _capture: CaptureId, text: &str, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if !self.is_conversation() || self.is_the_replys_own(text, now) || self.is_a_sentence_heard_back(text, now) {
            return false;
        }
        let lang = language(text);
        let say = |key| i18n::text_for(lang, key).to_owned();
        let Some(look) = &self.look else { return false };
        let busy = self.sent.is_some() || look.facts.working;
        let local = intent(text);
        let repeat = matches!(&local, Some(Local::Repeat));
        let reply = match local {
            None if look.facts.lent_under.is_some() && missing_button(text) => say(tr_const!("Which button should I press?")),
            Some(Local::Check) => say(tr_const!("I can hear you.")),
            Some(Local::Status) => {
                if self.sent.as_ref().is_some_and(|s| s.press.is_some()) {
                    say(tr_const!("Checking the button in the window."))
                } else if busy {
                    say(tr_const!("The agent is still working. I'm listening."))
                } else if self.held.is_some() {
                    say(tr_const!("The reply is ready. I'll read it now."))
                } else {
                    say(tr_const!("I'm listening. No task is running here."))
                }
            }
            Some(Local::Window) if look.facts.lent_under.is_some() => say(tr_const!("The window is shared.")),
            Some(Local::Window) => say(tr_const!("No window is shared.")),
            Some(Local::Repeat) => self.conversation.last_answer.clone().unwrap_or_else(|| say(tr_const!("No answer yet."))),
            None => return false,
        };
        if !repeat {
            self.note_answer(&reply);
        }
        self.say(reply, Saying::Announce, now, fx);
        true
    }

    pub(crate) fn local_clock(&mut self, clock: Option<(CaptureId, std::sync::Arc<crate::speech::local::ear::SampleClock>)>) {
        self.conversation.local_clock = clock;
    }

    pub(super) fn conversation_tick(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.local_audio_pending(now) { return }
        if self.held.is_some() && self.quietly_listening(now) && self.sent.is_none() && self.is_conversation() {
            self.take_floor(now, fx);
        }
    }

    // A tick follows the microphone poll. Reconcile what was actually recorded
    // with the partial delivered in that poll before either pause timer can fire.
    fn local_audio_pending(&mut self, now: Instant) -> bool {
        if self.mode != Mode::HandsFree || !matches!(self.phase, Phase::Listening | Phase::Pending) { return false }
        let Some(cap) = &mut self.cap else { return false };
        if cap.over || cap.stopped.is_some() { return false }
        let Some((_, clock)) = self.conversation.local_clock.as_ref().filter(|(id, _)| *id == cap.id) else { return false };
        let quiet = clock.quiet(&cap.words);
        if quiet.is_none() {
            self.listening_since = Some(now);
            cap.grace = None;
            self.phase = Phase::Listening;
        }
        if !cap.words.is_empty() {
            // Do not charge a second pause after a slow decode, or advance
            // the endpoint through an underrun with no incoming samples.
            cap.words_at = now.checked_sub(quiet.unwrap_or_default()).unwrap_or(cap.since);
            if let Some((due, _)) = &mut cap.grace {
                // Incomplete clauses wait for actual samples, even if a
                // callback stalls while the deadline is pending.
                *due = cap.words_at + CLAUSE_QUIET;
            }
        }
        quiet.is_none()
    }

    pub(crate) fn settled_question(&self, id: CaptureId) -> bool {
        self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_none())
            && self.cap.as_ref().is_some_and(|c| c.id == id && !c.held && !c.crossed_handoff && c.lent_from.is_none()
                && !c.words.is_empty() && self.is_conversation())
    }

    pub(super) fn local_segment(&self) -> bool {
        self.cap.as_ref().is_some_and(|cap| !cap.over && cap.stopped.is_none()
            && self.conversation.local_clock.as_ref().is_some_and(|(id, _)| *id == cap.id))
    }

    // A short burst after a reply can still be the start of a longer
    // sentence. Only a recognized control gets the shorter deadline.
    pub(super) fn endpoint(&self, words: &str) -> (Duration, Duration) {
        let t = &self.cfg.timing;
        if self.local_segment() {
            let pause = super::super::state::LOCAL_QUIET;
            return (pause, if incomplete_clause(words) { CLAUSE_QUIET } else { pause });
        }
        let pause = t.end_of_speech;
        if quick_control(words) || (self.is_conversation() && (intent(words).is_some()
            || (self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some()) && goes_on::complete_lookup(words)))) {
            (CONTROL_QUIET, CONTROL_QUIET)
        } else if incomplete_clause(words) {
            (pause, t.grace.max(CLAUSE_QUIET))
        } else {
            (pause, t.grace)
        }
    }

    // A soft interruption should hold the screen before the recognizer has a transcript. Only adjust
    // the detector that pauses actions, never the stream used to recognize or authorize a command.
    pub(crate) fn guarding_work(&self) -> bool {
        self.conversation.enabled && self.sent.as_ref().is_some_and(|s| s.began)
            && self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some())
    }

    pub(super) fn forget_answers(&mut self) {
        self.conversation.last_answer = None;
    }

    pub(super) fn note_answer(&mut self, words: &str) {
        if self.conversation.enabled {
            self.conversation.last_answer = Some(words.to_string());
        }
    }
}

impl Machine {
    // The host can report a completed step before the agent finishes composing its answer.
    // Nothing here sends an action, or turns a stale observation into a reply.
    pub(super) fn report_button(&mut self, label: String, now: Instant, fx: &mut Vec<Effect>) {
        if !self.is_conversation() || !self.guarding_work() || self.early.is_some() || self.talk.is_some()
            || self.held.is_some() || self.side.is_some()
            || !(self.phase == Phase::Waiting || self.quietly_listening(now)) { return }
        let Some(sent) = &self.sent else { return };
        let turn = sent.id;
        if sent.press.is_some() || self.conversation.interrupted == Some(turn) { return }
        let title = label.to_lowercase();
        let tag = if language(&sent.text) == Lang::Ru { "ru" } else { "en" };
        let text = i18n::spoken_reply(tag, tr_const!("Clicked {what}"), &[("what", &label)]);
        self.conversation.announced = Some((turn, title));
        self.take_floor(now, fx);
        self.say_shown(text, None, Saying::Announce, true, now, fx);
    }

    pub(super) fn report_wait(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if !self.is_conversation() || !self.guarding_work() || self.ask_waits || self.early.is_some() || self.talk.is_some()
            || self.held.is_some() || self.side.is_some()
            || !(self.phase == Phase::Waiting || self.quietly_listening(now)) { return }
        let Some(sent) = &mut self.sent else { return };
        if self.conversation.interrupted == Some(sent.id) || !sent.progress.due(now, self.cfg.timing.begin_within) {
            return;
        }
        let tag = if language(&sent.text) == Lang::Ru { "ru" } else { "en" };
        let text = i18n::spoken_reply(tag, tr_const!("The agent is still working. I'm listening."), &[]);
        self.take_floor(now, fx);
        self.say_shown(text, None, Saying::Announce, true, now, fx);
    }

    pub(crate) fn already_reported(&self, turn: TurnId, text: &str) -> bool {
        let Some((id, title)) = &self.conversation.announced else { return false };
        if turn != *id || !self.sent.as_ref().is_some_and(|s| s.id == turn && s.progress.single_step()) { return false }
        let mut spoken = clean::speakable(text, self.cfg.most_spoken);
        if spoken.cut || spoken.left_out.any() { return false }
        // Only drop a description the short spoken answer would omit anyway.
        // Keep the entire reply in the Thread, including the observed state.
        clean::brief_click(&mut spoken);
        let lower = spoken.text.trim().trim_end_matches('.').to_lowercase();
        clean::repeats_click(&lower, title)
    }
}
