//! A plugin's No at a helper's permission ask (`agents.answer` with `deny`). What a helper asks to be allowed is the user's to allow, and a plugin can
//! be written by an agent in one turn, so what it types at such an ask is refused whatever it says (`guard_plugin_answer`); the one answer it may give
//! is the agent's own No. What says No is the agent's to say, so the plugin gives no text: the card of the agent gives the first word of its refusing
//! offer (`vendors::refusal`), the helper's screen is read ONCE, the one offer that begins with that word is found, and the keys that `cursio answer`
//! presses for it are pressed. A number is never typed: the third offer of one Claude Code is its No and of another `Yes, and switch to auto mode`.
//!
//! Nothing is pressed, and the plugin is told so in words, when the card says nothing of how the agent says No, when no offer on the screen is it or two
//! are, when the pane asks nothing, and, as for any input, while a person is typing there. The keys are then read once more the way the answer guard
//! reads an agent's own keys (`Pane::ask_seen`), so that what is pressed is known to choose a refusal and never an offer that lets the helper go on.

use super::*;
use crate::plugin_proto::{ERR_BAD_PARAMS, ERR_BUSY_TYPING, ERR_REFUSED, ERR_TIMEOUT};

/// The words of a refusal for an agent whose card says nothing of how it says No: it is not guessed, for a guess at a No could press a Yes. They name
/// the two places where the user refuses, as the guard's own refusal does (`permission_refusal`).
pub(super) fn unknown_no(target: u32) -> String {
    format!(
        "refused: Cursio does not know how this agent says No to its ask, so it does not guess: tell the user, who refuses it on the Board or in pane {target}"
    )
}

/// The words of a refusal for a screen where no offer is the agent's No, or two are (the user is the one to say which).
pub(super) fn no_offer_says_no(target: u32) -> String {
    format!(
        "refused: no offer on the screen of pane {target} says No in this agent's words, or two do: tell the user, who refuses it on the Board or in pane {target}"
    )
}

/// The words of a refusal for a pane that asks nothing now: the helper went on, or never asked, and there is no ask for a No to answer.
pub(super) fn nothing_asked(target: u32) -> String {
    format!("refused: pane {target} asks nothing now, so there is nothing to refuse: wait until it asks")
}

impl Server {
    /// The agent's own No at the helper's ask in pane `target_id`: what the plugin is told, and the offer that was pressed.
    pub(super) fn plugin_deny(self: &Arc<Self>, target_id: u32) -> Result<serde_json::Value, (String, String)> {
        let Some(target) = self.pane(target_id) else {
            return Err((ERR_BAD_PARAMS.into(), "no such pane".into()));
        };
        let now = Instant::now();
        // One reading of the pane, under its lock: what it waits for, who the agent is, what is on its screen and what a person is doing there.
        let (keys, offer) = {
            let inner = lock(&target.inner);
            if inner.exited.is_some() {
                return Err((ERR_BAD_PARAMS.into(), "the program in that pane has ended".into()));
            }
            if target.target_input_state(&inner) != TargetInputState::WaitingForPerson {
                return Err((ERR_REFUSED.into(), nothing_asked(target_id)));
            }
            // The program in front is looked up first and the agent's own word after it, as a Stop is (`terminal_stop_of`).
            let agent = inner.status.as_ref().and_then(|status| status.agent.as_deref());
            let refusal = crate::vendors::refusal::of(Some(inner.process.as_str()), agent);
            if !refusal.is_known() {
                return Err((ERR_REFUSED.into(), unknown_no(target_id)));
            }
            let screen = snapshot::text_marked(&inner.term, 0);
            let found = menu::find(&screen).and_then(|menu| refusal.pick(&menu.options).map(|at| (at, menu.options[at].clone())));
            let Some((at, label)) = found else {
                return Err((ERR_REFUSED.into(), no_offer_says_no(target_id)));
            };
            // The keys are made from this very reading, as `cursio answer` makes them, and only if the offer is still the one that was picked.
            let Ok(control::Answering::Press { keys, option, .. }) = control::answering(&screen, Some(&(at + 1).to_string()), Some(&label)) else {
                return Err((ERR_REFUSED.into(), no_offer_says_no(target_id)));
            };
            // What the answer guard reads of these keys, as it reads an agent's own: they choose an offer of the list, and that offer refuses.
            if Pane::ask_seen(&inner, &HeldInput::Keys { keys: keys.clone() }, None).chosen_refuses != Some(true) {
                return Err((ERR_REFUSED.into(), no_offer_says_no(target_id)));
            }
            // A person who is typing in the pane is waited for, and the keys are not kept for later: a key pressed when the helper is done is no answer.
            let typing = inner.last_human_key_at.is_some_and(|at| now.saturating_duration_since(at) < HUMAN_TYPING_COOLDOWN);
            match decide_input(InputCaller::Agent, TargetInputState::Idle, typing, false, false) {
                InputDecision::Send => (keys, option),
                InputDecision::HoldUntilIdle => return Err((ERR_BUSY_TYPING.into(), TARGET_BUSY.into())),
                InputDecision::Refuse(words) => return Err((ERR_BUSY_TYPING.into(), words)),
            }
        };
        self.after_input(&target);
        let (tx, rx) = mpsc::channel();
        self.press(target_id, keys, move |res| {
            let _ = tx.send(res);
        });
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Ok(())) => Ok(serde_json::json!({ "ok": true, "chosen": offer })),
            Ok(Err(msg)) => Err((ERR_BAD_PARAMS.into(), msg)),
            Err(_) => Err((ERR_TIMEOUT.into(), "answer timed out".into())),
        }
    }
}
