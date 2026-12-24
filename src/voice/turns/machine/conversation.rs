//! A call can listen and answer independently of the Thread's single outstanding turn.
//! Only a completed utterance starts a question. A conversational answer has no path to a tool.
use super::*;
use crate::i18n::{self, Lang};

#[derive(Default)]
pub(super) struct Conversation {
    pub(super) enabled: bool,
    model: Option<companion::Model>,
    pending: Option<companion::Question>,
    last_answer: Option<String>,
    previous: Option<(String, String)>,
}

mod companion;

enum Local { Check, Status, Repeat, Window }

fn intent(text: &str) -> Option<Local> {
    let words = text.trim().trim_end_matches(['?', '!', '.', '…']).to_lowercase();
    if matches!(words.as_str(), "can you hear me" | "are you there" | "ты меня слышишь" | "меня слышно" | "ты здесь" | "ты на связи") { return Some(Local::Check) }
    if matches!(words.as_str(), "what are you doing" | "what are you doing now" | "how is it going" | "are you still working" |  "что ты делаешь" | "что ты сейчас делаешь" | "что сейчас делаешь" | "как дела с задачей" | "что с задачей" | "ты ещё работаешь") { return Some(Local::Status) }
    if matches!(words.as_str(), "repeat that" | "repeat the answer" | "повтори ответ" | "повтори последний ответ") { return Some(Local::Repeat) }
    if matches!(words.as_str(), "is my screen shared" | "can you see my window" | "ты видишь окно" | "ты видишь моё окно" | "ты видишь мое окно") { return Some(Local::Window) }
    None
}

fn language(words: &str) -> Lang {
    if words.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')) { Lang::Ru } else { Lang::En }
}

impl Machine {
    pub(crate) fn conversation(&mut self, port: u16, model: &str) {
        self.conversation.enabled = true;
        self.conversation.model = companion::Model::new(port, model);
    }

    fn is_conversation(&self) -> bool {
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

    pub(super) fn answer_in_call(&mut self, text: &str, now: Instant, fx: &mut Vec<Effect>) -> bool {
        if !self.is_conversation() || self.is_the_replys_own(text, now) || self.is_a_sentence_heard_back(text, now) {
            return false;
        }
        let lang = language(text);
        let say = |key| i18n::text_for(lang, key).to_owned();
        let Some(look) = &self.look else { return false };
        let busy = self.sent.is_some() || look.facts.working;
        let reply = match intent(text) {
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
                let Some(model) = self.conversation.model.as_ref() else { return false };
                if !companion::question(text) { return false }
                self.conversation.pending = Some(model.ask(text, self.conversation.previous.as_ref(), now));
                self.rest(now, Duration::ZERO);
                return true;
            }
        };
        self.say(reply, Saying::Announce, now, fx);
        true
    }

    pub(super) fn conversation_tick(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.held.is_some() && self.quietly_listening(now) && self.sent.is_none() && self.is_conversation() {
            self.take_floor(now, fx);
            return;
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

    pub(super) fn quick_conversation(&self, words: &str) -> bool {
        self.is_conversation() && (intent(words).is_some() || spoken_hang_up(words)
            || (self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some()) && complete_lookup(words))
            || (self.conversation.model.is_some() && words.split_whitespace().count() >= 3 && companion::question(words)))
    }

    // A soft interruption should hold the screen before the recognizer has a transcript. Only adjust
    // the detector that pauses actions, never the stream used to recognize or authorize a command.
    pub(crate) fn guarding_work(&self) -> bool {
        self.conversation.enabled && self.sent.as_ref().is_some_and(|s| s.began)
            && self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some())
    }

    pub(super) fn cancel_answer(&mut self) {
        self.conversation.pending = None;
    }

    pub(super) fn note_answer(&mut self, words: &str) {
        if self.conversation.enabled {
            self.conversation.last_answer = Some(words.to_string());
        }
    }
}

// This only reduces the wait for final speech. The original request still goes through
// the agent and every screen check. Keep the usual delay for risky or unfinished orders.
fn complete_lookup(words: &str) -> bool {
    let lower = words.trim().trim_end_matches(['.', '!']).to_lowercase().replace('ё', "е");
    let title = lower.strip_prefix("найди в этом окне кнопку ").or_else(|| lower.strip_prefix("найди кнопку "));
    if let Some(title) = title.and_then(|v| v.strip_suffix(" и нажми ее").or_else(|| v.strip_suffix(" нажми на нее"))) {
        return goes_on::is_a_short_order(&format!("нажми {title}"))
    }
    lower.strip_prefix("find the ").and_then(|v| v.strip_suffix(" button and click it"))
        .is_some_and(|title| goes_on::is_a_short_order(&format!("click {title}")))
}

#[test]
fn only_complete_unambiguous_lookups_use_the_short_wait() {
    assert!(complete_lookup("Найди в этом окне кнопку Настройки и нажми её."));
    assert!(complete_lookup("Find the Contacts button and click it"));
    for words in ["Найди кнопку Удалить и нажми её", "Найди кнопку Контакты и нажми", "Find the Send button and click it", "Find the Tools button and click it twice"] {
        assert!(!complete_lookup(words));
    }
}
