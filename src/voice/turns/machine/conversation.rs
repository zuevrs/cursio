//! A call can listen and answer independently of the Thread's single outstanding turn.
//! Only a completed utterance starts a question. A conversational answer has no path to a tool.
use super::*;
use crate::i18n::{self, Lang};

#[derive(Default)]
pub(super) struct Conversation {
    pub(super) enabled: bool,
    pub(super) interrupted: Option<TurnId>,
    pub(super) announced: Option<(TurnId, String)>,
    // A natural final can open another recognizer for the grace period.
    // The new microphone may have recorded only silence.
    #[cfg(target_os = "macos")]
    pub(super) completed: Option<(CaptureId, crate::voice::turns::realtime::Tap)>,
    model: Option<companion::Model>,
    pending: Option<companion::Question>,
    last_answer: Option<String>,
    previous: Option<(String, String)>,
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
    pub(crate) fn conversation(&mut self, port: u16, model: &str) {
        self.forget_answers();
        self.conversation.enabled = true;
        self.conversation.model = companion::Model::new(port, model);
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn audio_target(&mut self, voice: &crate::config::VoiceConfig) {
        if self.audio.configure(voice.realtime_port, &voice.realtime_model, &voice.realtime_voice) {
            self.forget_answers();
            if let Some((_, tap)) = self.conversation.completed.take() { tap.discard(); }
        }
    }

    pub(super) fn is_conversation(&self) -> bool {
        self.conversation.enabled && self.mode == Mode::HandsFree && self.armed && self.focus && !self.muted
            && !self.mic_taken && !self.ask_waits && self.edit.is_none() && self.kept.is_none()
            && self.look.as_ref().is_some_and(|look| look.binding.as_ref() == Some(&self.binding)
                && !look.facts.awaits_tool && listen_verdict(&look.facts).is_ok())
    }

    // Only the waiting state may open a second capture. The agent still owns the original turn.
    pub(super) fn listen_during_work(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.is_conversation() && self.phase == Phase::Waiting && self.talk.is_none() && self.held.is_none()
            && self.early.is_none() && self.side.is_none() && self.reopen_at.is_none_or(|at| now >= at)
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
            None => {
                // A question can still be a request about the shared window.
                // Keep its audio and words away from the unrelated companion.
                if look.facts.lent_under.is_some() || !companion::question(text) { return false }
                #[cfg(target_os = "macos")]
                if let Some(endpoint) = self.audio.endpoint.clone()
                    && let Some((_, tap)) = self.audio.capture.take().filter(|(id, _)| *id == _capture)
                {
                    self.audio.pending = Some(crate::voice::turns::realtime::Reply::start(endpoint, text, Some(tap), self.conversation.previous.clone()));
                    self.rest(now, Duration::ZERO);
                    return true
                }
                let Some(model) = self.conversation.model.as_ref() else {
                    // A missing recording must never turn a voice-only question into
                    // a Thread submission, even when only the audio backend is set.
                    #[cfg(target_os = "macos")]
                    if self.audio.selected {
                        self.keep_a_phrase(text.to_owned(), Refusal::Command, now);
                        self.armed = false;
                        self.rest(now, Duration::ZERO);
                        return true;
                    }
                    return false;
                };
                self.conversation.pending = Some(model.ask(text, self.conversation.previous.as_ref(), now));
                self.rest(now, Duration::ZERO);
                return true;
            }
        };
        if !repeat {
            self.note_answer(&reply);
        }
        self.say(reply, Saying::Announce, now, fx);
        true
    }

    pub(super) fn conversation_tick(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.held.is_some() && self.quietly_listening(now) && self.sent.is_none() && self.is_conversation() {
            self.take_floor(now, fx);
            return;
        }
        #[cfg(target_os = "macos")]
        if self.audio.pending.is_some() {
            if !self.is_conversation() || matches!(self.phase, Phase::Paused(_) | Phase::Ended(_)) {
                self.audio.pending = None;
                return
            }
            if !matches!(self.phase, Phase::Idle | Phase::Waiting) && !self.quietly_listening(now) { return }
            let Some(ok) = self.audio.pending.as_mut().and_then(|q| q.ready()) else { return };
            let Some(q) = self.audio.pending.take() else { return };
            if q.cut() { return }
            self.take_floor(now, fx);
            if ok {
                self.say(String::new(), Saying::Announce, now, fx);
                if let Some(talk) = self.talk.as_mut() {
                    talk.until = now + Duration::from_secs(32);
                    self.audio.schedule(talk.id, q);
                }
            } else {
                let reason = i18n::text_for(language(&q.question), tr_const!("The voice model didn't reply. Nothing was sent to the Thread."));
                self.say(reason.to_owned(), Saying::Announce, now, fx);
            }
            return
        }
        if self.conversation.pending.is_none() { return }
        if !self.is_conversation() || matches!(self.phase, Phase::Paused(_) | Phase::Ended(_)) {
            self.conversation.pending = None;
            return;
        }
        if !matches!(self.phase, Phase::Idle | Phase::Waiting) && !self.quietly_listening(now) { return }
        let Some(answer) = self.conversation.pending.as_ref().and_then(|q| q.poll(now)) else { return };
        let Some(question) = self.conversation.pending.take() else { return };
        self.take_floor(now, fx);
        let text = if let Some(reply) = answer {
            self.conversation.previous = Some((question.words, reply.clone()));
            self.conversation.last_answer = Some(reply.clone());
            reply
        } else {
            i18n::text_for(language(&question.words), tr_const!("The voice model didn't reply. Nothing was sent to the Thread.")).to_owned()
        };
        self.say(text, Saying::Announce, now, fx);
    }

    pub(crate) fn settled_question(&self, id: CaptureId) -> bool {
        self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_none())
            && self.cap.as_ref().is_some_and(|c| c.id == id && !c.held && self.quick_conversation(&c.words))
    }

    pub(super) fn quick_conversation(&self, words: &str) -> bool {
        self.is_conversation() && (intent(words).is_some() || spoken_hang_up(words)
            || (self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some()) && goes_on::complete_lookup(words))
            || (self.has_voice_backend() && words.split_whitespace().count() >= 3 && companion::question(words)))
    }

    // A soft interruption should hold the screen before the recognizer has a transcript. Only adjust
    // the detector that pauses actions, never the stream used to recognize or authorize a command.
    pub(crate) fn guarding_work(&self) -> bool {
        self.conversation.enabled && self.sent.as_ref().is_some_and(|s| s.began)
            && self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some())
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn remember_audio(&mut self, speech: SpeechId, question: String, answer: String) {
        if !self.is_conversation() || !self.talk.as_ref().is_some_and(|talk| {
            talk.id == speech && talk.kind == Saying::Announce && talk.text.is_empty()
        }) {
            return;
        }
        if answer.is_empty() {
            self.conversation.previous = None;
            self.conversation.last_answer = None;
            return;
        }
        if let Some(spoken) = &mut self.spoken && spoken.text.is_empty() {
            spoken.text = answer.clone();
        }
        self.conversation.last_answer = Some(answer.clone());
        self.conversation.previous = Some((question, answer));
    }

    fn has_voice_backend(&self) -> bool {
        #[cfg(target_os = "macos")]
        if self.audio.selected { return true }
        self.conversation.model.is_some()
    }

    pub(super) fn forget_answers(&mut self) {
        self.cancel_answer();
        self.conversation.previous = None;
        self.conversation.last_answer = None;
    }

    pub(super) fn cancel_answer(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.audio.cancel();
        }
        self.conversation.pending = None;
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
            || self.held.is_some() || self.conversation.pending.is_some() || self.side.is_some()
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
            || self.held.is_some() || self.conversation.pending.is_some() || self.side.is_some()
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
