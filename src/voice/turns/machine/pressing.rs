//! The one order that the host carries out in place of the Thread: a press of a button of the window that the Thread was lent (`press`).
//!
//! It is decided at the moment that the words of a talk would go to the Thread, and only for a talk that was said hands-free, in front, to the Thread that the call is tied to, over a window that was lent
//! to it under one yes from the first sound of the talk to its last words, and whose words are exactly one order to press a button (`press::exact_order`). Anything else goes to the Thread as it always did,
//! with the whole conversation, the history and the model behind it. The order that goes to the host is handed over once (`Effect::Press`) and is never handed to the Thread, whatever comes of it: a press that
//! the host could not prove is told as not proved, and is not sent again by anyone.
//!
//! While it is out the turn stands as taken, so nothing else goes beside it (a second order is kept for the person as any words are while a turn is at work). It is given up, and what the host comes to is then
//! told by nobody, at a stop, a pause, the end of the call, another Thread, another yes of the window, and when nothing is told of it in time (`PRESS_WITHIN`). What it came to is told once, in the words that the
//! window gives (`Input::Pressed`), as the answer to what was asked, and the call listens after it as after any answer.

use super::super::press::exact_order;
use super::*;
use std::sync::atomic::Ordering;

/// How long a press is waited for when the window says nothing of it: the window gives the host less than this and says "not confirmed" (`Shell::call_presses_over`), so this is for a window that does not, and
/// a call that waited for ever would stand still. What comes after it is let go of.
const PRESS_WITHIN: Duration = Duration::from_secs(30);

impl Machine {
    /// The press that `text` is, where it is exactly one order to press a button of the window and the talk that said it was held under the one yes that the Thread is lent the window under (`window`, which
    /// is none where the talk was heard under none or under two) and still is. None for anything else: a call that is not hands-free, not in front, another Thread, words that were heard while the client
    /// of the agent had not the window tool, a Thread whose window is lent under another yes, words that are put after others that were kept (they are then not what was said), and words that are not that order.
    pub(super) fn press_in(&self, text: &str, look: &Look, window: Option<&String>, heard_without_tool: bool) -> Option<Press> {
        // A previous recognizer's partial stays editable until the next complete phrase replaces it. It is never joined to that phrase
        // (commit_heard), so it cannot supply any part of an order spoken under the new grant after Switch to.
        let kept = self.kept.as_ref().is_some_and(|kept| !self.attended || kept.why != KeptWhy::Partial);
        if self.mode != Mode::HandsFree || !self.focus || heard_without_tool || kept || look.binding.as_ref() != Some(&self.binding) {
            return None;
        }
        let mark = look.facts.lent_under.as_ref().filter(|mark| window == Some(*mark))?;
        let title = exact_order(text).or_else(|| {
            if !self.conversation.enabled { return None }
            let title = super::goes_on::lookup_title(text)?;
            // Reject hedges and negations even when a window contains a label
            // that could look like part of the command.
            super::super::press::lookup_order(&title)
        })?;
        Some(Press { title, mark: mark.clone(), cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)) })
    }

    /// The host is done with the press of `turn`: what the window says of it is told once, as the answer to what the person asked, and the call listens after it. A press that was given up, or for another
    /// turn, says nothing here.
    pub(super) fn pressed(&mut self, turn: TurnId, said: Option<String>, now: Instant, fx: &mut Vec<Effect>) {
        if self.sent.as_ref().is_none_or(|sent| sent.id != turn || sent.press.is_none()) {
            self.ignored += 1;
            return;
        }
        self.over_turn();
        let words = squeezed(&said.unwrap_or_default());
        if words.is_empty() {
            if !matches!(self.phase, Phase::Paused(why) if why != Pause::Uncertain) && self.talk.is_none() && self.cap.is_none() {
                self.rest(now, Duration::ZERO);
            }
            return;
        }
        let speakable = clean::Speakable { text: words, cut: false, left_out: clean::LeftOut::default(), shown: None, press_result: true };
        // The same places that an answer of the agent has: it waits for a talk that is open, for what is being said and for a call that stands still, and is said where the call is waiting for it.
        if matches!(self.phase, Phase::Paused(why) if why != Pause::Uncertain) || self.cap.is_some() || self.talk.is_some() {
            self.held = Some(speakable);
            self.read_where_attended(now, fx);
        } else {
            self.read(speakable, now, fx);
        }
    }

    /// The press that is waited for is given up: the host is told by the flag, the turn is over, and nothing is said of it or handed to the Thread in its place. Whether there was one.
    pub(super) fn cancel_press(&mut self) -> bool {
        let Some(press) = self.sent.as_ref().and_then(|sent| sent.press.as_ref()) else { return false };
        press.cancelled.store(true, Ordering::SeqCst);
        self.sent = None;
        true
    }

    /// The look says what the window is lent to the Thread under now: a talk that began under another yes (or none) is no talk for the window, and a press that went under another yes, or for another Thread, is
    /// given up.
    pub(super) fn window_moved(&mut self, now: Instant) {
        let Some((here, under)) = self.look.as_ref().map(|look| (look.binding.as_ref() == Some(&self.binding), look.facts.lent_under.clone())) else { return };
        if let Some(cap) = self.cap.as_mut()
            && cap.lent_from != under
        {
            cap.lent_moved = true;
            cap.crossed_handoff |= self.attended && self.mode == Mode::HandsFree;
        }
        let out_of_place = self.sent.as_ref().and_then(|sent| sent.press.as_ref()).is_some_and(|press| !here || under.as_deref() != Some(press.mark.as_str()));
        if out_of_place && self.cancel_press() && self.phase == Phase::Waiting {
            self.rest(now, Duration::ZERO);
        }
    }

    /// Only a new recognizer may hear a new order after Switch to. Never cut a phrase, even before its first transcript.
    pub(super) fn drain_for_handoff(&mut self, now: Instant) -> bool {
        // can_listen already blocks every retained message except a previous capture's unsendable partial.
        if !self.attended || self.mode != Mode::HandsFree || !self.can_listen()
            || !self.look.as_ref().is_some_and(|look| look.facts.lent_under.is_some() && !look.facts.awaits_tool)
        {
            return false;
        }
        self.cap.as_mut().is_some_and(|cap| {
            cap.crossed_handoff && !cap.held && !cap.over && cap.stopped.is_none() && cap.before.is_empty()
                && cap.words.is_empty() && !cap.evidence.had_words() && !cap.sound.holds(now)
        })
    }

    /// Whether the press that is waited for has been out for `PRESS_WITHIN`.
    pub(super) fn press_overdue(&self, now: Instant) -> bool {
        self.sent.as_ref().is_some_and(|sent| sent.press.is_some() && now.saturating_duration_since(sent.at) >= PRESS_WITHIN)
    }
}
