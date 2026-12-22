//! The message that the person puts together while a conversation is on: what they say, type and paste is one text, and it is theirs to send.
//!
//! It begins when the person asks for it (`Input::Edit`), with what is being said, what waits to go, or what was kept for them. From then on nothing goes by itself: not when a
//! hands-free pause ends, not when the key is let go, not with the last words of a talk that come late. Words that are said go into the text where the talk began (`Message`), and only
//! their last form, never a partial; where a talk's last words come empty after words that were shown, what was heard so far goes in instead, for the person to write over (`heard_to_write_over`).
//! One `Input::Send` hands the text to the Thread through the very path that a spoken message takes (`commit`), so the same questions are asked and
//! the same answers keep it; what the Thread refuses, or may not have taken, is still in the field, and nothing is ever sent again by itself.

use super::*;

/// A message under the person's hands.
pub(super) struct Edit {
    pub(super) msg: Message,
    /// It goes as soon as the last words of the talk that is open are in.
    pub(super) send_after: bool,
}

impl Machine {
    /// The person takes the message into their own hands.
    pub(super) fn begin_edit(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.edit.is_some() {
            return;
        }
        match self.phase {
            Phase::Idle | Phase::Listening | Phase::Finalizing | Phase::Pending => {}
            // Words that may or may not have gone: they are the person's to write again, and nothing was sent a second time.
            Phase::Paused(Pause::Uncertain) if self.kept.is_some() => {}
            // Words that were kept when the microphone went, the leave to listen was taken back, the window was left or the machine slept: the person writes them over, and it opens no microphone
            // (`Snapshot::can_edit` is the same rule).
            Phase::Paused(Pause::Device | Pause::Permission | Pause::Inactive | Pause::Sleep) if self.kept.is_some() => {}
            _ => return,
        }
        let msg = match self.kept.take() {
            Some(kept) => Message::of(&kept.text),
            None => Message::new(),
        };
        self.clear_sticky_notice();
        // Words that the person writes over are theirs: nothing of them goes by itself while they do or after they let them go.
        self.tool_wait = None;
        if self.sent.take().is_some() {
            fx.push(Effect::Disarm);
        }
        self.carried = None;
        self.reopen_at = None;
        self.listening_since = None;
        self.edit = Some(Edit { msg, send_after: false });
        self.phase = Phase::Editing;
        // A talk that is open is asked for its last words, which go into the message when they are in. What it had so far is not text, unless its last words come empty.
        let over = match self.cap.as_mut() {
            Some(cap) => {
                cap.grace = None;
                if !cap.over && cap.stopped.is_none() {
                    cap.stopped = Some(now);
                    fx.push(Effect::Stop(cap.id));
                }
                cap.over
            }
            None => return,
        };
        if let Some(edit) = self.edit.as_mut() {
            edit.msg.begin_talk();
        }
        if over {
            self.finished(now, fx);
        }
    }

    /// What the field of the message holds now.
    pub(super) fn edited(&mut self, text: &str, caret: usize, composing: bool) {
        // A message that is not under the person's hands (the conversation is paused) takes no edits: the field shows it and does not change it.
        if self.phase != Phase::Editing {
            self.ignored += 1;
            return;
        }
        let Some(edit) = self.edit.as_mut() else {
            self.ignored += 1;
            return;
        };
        if edit.msg.edited(text, caret, composing) {
            self.clear_sticky_notice();
        }
    }

    /// The person sends the message that they put together. A talk that is open gives its last words first, and then it goes, once.
    pub(super) fn send(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        if self.phase != Phase::Editing {
            self.ignored += 1;
            return;
        }
        let Some(edit) = self.edit.as_mut() else { return };
        // Letters that an input method has marked are not yet the person's words: the key that ends them is not a send.
        if edit.msg.composing() {
            self.ignored += 1;
            return;
        }
        let Some(cap) = self.cap.as_ref() else {
            return self.send_now(now, fx);
        };
        edit.send_after = true;
        let (over, stopped) = (cap.over, cap.stopped.is_some());
        if over {
            return self.finished(now, fx);
        }
        if !stopped {
            self.finalize(now, fx);
        }
    }

    /// Hands the message to the Thread, if the Thread takes it: otherwise it stays in the field, and says why.
    fn send_now(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let Some(edit) = self.edit.as_ref() else { return };
        let text = edit.msg.to_send();
        if text.is_empty() {
            return;
        }
        if let Some(why) = self.blocked(&text) {
            self.tell(Notice::NotSent(why), now);
            return;
        }
        let Some(edit) = self.edit.take() else { return };
        // What was said aloud last is no echo of words that were typed.
        self.spoken = None;
        let before = self.turns;
        self.commit(text, now, fx);
        if self.turns > before {
            self.carried = Some((TurnId::new(self.call, self.turns), edit));
            return;
        }
        // Nothing went (`blocked` asked what `commit` asks): the message is where it was.
        self.kept = None;
        self.edit = Some(edit);
        if !matches!(self.phase, Phase::Paused(_)) {
            self.phase = Phase::Editing;
            self.reopen_at = None;
        }
    }

    /// Why the Thread cannot take this text now, if it cannot: the questions that `commit` asks.
    fn blocked(&self, text: &str) -> Option<Refusal> {
        let Some(look) = &self.look else { return Some(Refusal::Target) };
        if look.binding.as_ref() != Some(&self.binding) {
            return Some(Refusal::Target);
        }
        verdict(&look.facts, text).err()
    }

    /// The Thread did not take a message that was put together: it is under the person's hands again, as it was, and they are told why.
    pub(super) fn give_back(&mut self, turn: TurnId, why: &Refusal, now: Instant) -> bool {
        // An answer that comes after the call moved on (the words may have gone, or the Thread said it took them) is the plain way's to handle: the text is kept for the person there.
        let Some((id, edit)) = self.carried.take() else { return false };
        if id != turn || self.phase != Phase::Sending {
            return false;
        }
        self.edit = Some(edit);
        self.tell(Notice::NotSent(why.clone()), now);
        self.armed = false;
        self.phase = Phase::Editing;
        self.listening_since = None;
        self.reopen_at = None;
        true
    }

    /// A message that was handed over lost its Thread before the Thread said whether it took it: it is not known to have gone, and it is in the field again.
    pub(super) fn carried_back(&mut self, now: Instant) {
        if let Some((_, edit)) = self.carried.take() {
            self.edit = Some(edit);
            self.tell(Notice::Uncertain, now);
        }
    }

    /// What a talk that is part of the message had heard so far, where its last words came empty: a recognizer may show words and say none as its last (`speech::restart`), and the person who asked
    /// to write would then have nothing of what they said. What was heard is theirs, as it is kept to write over outside a message (`keep_as_heard`): it goes into the message as text and is never
    /// sent by that. A send that waits for the last words sends what was written and never a part of what was said, so it takes none.
    pub(super) fn heard_to_write_over(&self, cap: &Cap) -> Option<String> {
        let sends_when_they_come = self.edit.as_ref().is_some_and(|edit| edit.send_after);
        let heard = cap.words.trim();
        (cap.last.is_none() && !sends_when_they_come && !heard.is_empty()).then(|| heard.to_string())
    }

    /// The last words of a talk that was part of the message: they go into it, and nothing is sent by their coming.
    pub(super) fn merged(&mut self, words: Option<String>, now: Instant, fx: &mut Vec<Effect>) {
        let echo = words.as_deref().is_some_and(|words| self.echo_of_reply(words, now) || self.is_a_sentence_heard_back(words, now));
        match (&words, echo) {
            (None, _) => self.tell(Notice::HeardNothing, now),
            (Some(_), true) => self.tell(Notice::Echo, now),
            _ => {}
        }
        let mut send = false;
        if let Some(edit) = self.edit.as_mut() {
            match words.filter(|_| !echo) {
                Some(words) => {
                    edit.msg.said(&words);
                }
                None => edit.msg.end_talk(),
            }
            send = std::mem::take(&mut edit.send_after);
        }
        self.rest(now, Duration::ZERO);
        if send {
            self.send_now(now, fx);
        }
    }

    /// What the microphone heard is the reply that was said aloud a moment ago.
    fn echo_of_reply(&self, words: &str, now: Instant) -> bool {
        matches!(&self.spoken, Some(Spoken { text, until, .. }) if until.is_none_or(|until| now <= until) && echo::is_echo(words, text))
    }

    /// The microphone went from under a talk that is part of the message that the person puts together (`mic_lost`, `mic_taken`): what the recognizer had said in full, which waits for the key to be let
    /// go, or else what it had heard so far, is theirs, and it goes into the message at the place that was kept for it, to be written over like any other text of it, so that the first words are not
    /// lost with the microphone. It is put in once, since the talk is dropped right after and `finished` puts nothing in for a talk that is gone. Nothing is sent by it, and what was typed is not touched.
    pub(super) fn put_what_was_heard_in_the_message(&mut self) {
        let (Some(edit), Some(cap)) = (self.edit.as_mut(), self.cap.as_ref()) else { return };
        let heard = if cap.over { cap.last.as_deref().unwrap_or_default() } else { cap.words.as_str() };
        edit.msg.said(heard);
    }

    /// A talk that was part of the message is gone without its words: the place that was kept for them is let go of, and a send that waited for them does not wait any longer.
    pub(super) fn talk_dropped(&mut self) {
        if let Some(edit) = self.edit.as_mut() {
            edit.msg.end_talk();
            edit.send_after = false;
        }
    }

    /// The microphone is open: while a message is put together it stays what it is, and the words that come have their place in it.
    pub(super) fn listening_phase(&mut self) {
        match self.edit.as_mut() {
            Some(edit) => edit.msg.begin_talk(),
            None => self.phase = Phase::Listening,
        }
    }

    /// The person throws the message away: the field is empty, and nothing is said of it again.
    pub(super) fn discard_edit(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        // A message that is out is not in the field any more, and what is waited for is not stopped from here.
        if self.edit.take().is_none() {
            return;
        }
        self.drop_capture(fx);
        self.carried = None;
        self.clear_sticky_notice();
        if self.phase == Phase::Editing {
            // Hands-free does not listen for what was thrown away: it is the person who says when.
            self.armed = false;
            self.rest(now, Duration::ZERO);
        }
    }

    /// Time while the message is put together: a talk that is open is given its moment, and nothing else goes by the clock.
    pub(super) fn editing_tick(&mut self, now: Instant, fx: &mut Vec<Effect>) {
        let t = self.cfg.timing.clone();
        let Some(cap) = &self.cap else { return };
        let age = now.saturating_duration_since(cap.opened);
        let quiet = now.saturating_duration_since(cap.words_at);
        let spoke = !cap.words.is_empty();
        let (held, stopped) = (cap.held, cap.stopped);
        if let Some(stopped) = stopped {
            if now.saturating_duration_since(stopped) >= t.finalize {
                // The recognizer did not give its last words: what it had is partial, and is not put into the message.
                self.drop_capture(fx);
                self.tell(Notice::DidNotFinish, now);
                self.rest(now, Duration::ZERO);
            }
            return;
        }
        let over = match self.mode {
            Mode::PushToTalk => held && age >= t.longest,
            Mode::HandsFree => age >= t.longest || (spoke && quiet >= t.end_of_speech),
        };
        if over {
            return self.finalize(now, fx);
        }
        if self.mode == Mode::HandsFree && !spoke && self.listening_since.is_some_and(|since| now.saturating_duration_since(since) >= t.silence_limit) {
            // What it comes to is what the microphone gave over the stretch, as it is outside a message (`evidence`).
            let open = self.listening_since.map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
            let notice = self.stretch.without_speech(open);
            self.drop_capture(fx);
            self.armed = false;
            self.tell(notice, now);
            self.rest(now, Duration::ZERO);
        }
    }

    /// The words that the end of the conversation would take away with it, for the window to hand on first (`Shell::end_call`) or to ask about before the end of the window lets go of them
    /// (`Shell::call_message_waits`): the message that the person put together, as a send would have handed it over, and the words that the Thread refused or that were only partly heard when the microphone went, and that wait for them (`kept`), the
    /// message first. Words that MAY have gone (`KeptWhy::Uncertain`) are not among them: they are never offered a second time by chance, and the Thread's own book keeps them. None where
    /// there is nothing but blanks, and none once the conversation is over: it holds nothing in hand then, and what it kept went with the Thread that was closed or the app that quit. The person's own
    /// end is the one that is still asked: a spoken hang-up ends the conversation inside its beat, before the window can ask, and what it kept is theirs to have over the field as at the button's end.
    pub fn unsent(&self) -> Option<String> {
        if matches!(self.phase, Phase::Ended(why) if why != End::Person) {
            return None;
        }
        let refused = self.kept.as_ref().filter(|kept| matches!(kept.why, KeptWhy::NotSent(_) | KeptWhy::Partial)).map(|kept| kept.text.trim().to_string());
        let parts: Vec<String> = self.edit.as_ref().map(|edit| edit.msg.to_send()).into_iter().chain(refused).filter(|part| !part.is_empty()).collect();
        (!parts.is_empty()).then(|| parts.join("\n\n"))
    }

    /// What the strip shows of the message: its text, where the caret is in it, and why it cannot go, if it cannot.
    pub(super) fn message_view(&self) -> (Option<String>, usize, Option<Refusal>) {
        let Some(edit) = &self.edit else { return (None, 0, None) };
        let text = edit.msg.to_send();
        let blocked = if text.is_empty() { None } else { self.blocked(&text) };
        (Some(edit.msg.text().to_string()), edit.msg.caret(), blocked)
    }
}
