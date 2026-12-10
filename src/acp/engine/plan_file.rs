//! The plan that an agent saves as a FILE and asks nothing about (`VendorAcpQuirks::plan_in_file`; Antigravity's `plan` mode).
//!
//! Such an agent sends no plan update and no request for a permission: its plan is a write of a file in its own folder, and its words say that the person can hit Proceed on it. The Thread
//! draws the plan as the agent's words in the place of the row of that file (`Transcript::plan_written`), and when the turn is over, well, and nothing else begins, it asks about it as any
//! plan is asked about (`What::Plan`, the card `Accept “…”?`), with ONE button, `Proceed`. Nothing of the agent's was asked, so nothing is answered to it: the line that the card would be
//! answered with is taken out of what goes to the agent (`route_plan_replies`, as the question of the tool is, `tool_ask`) and is what the person would have done by hand.
//!
//! `Proceed` is that: the Thread goes out of `plan` into the mode that it was in before (the settings tell it as they change, `plan_file_mode_seen`; where that was not seen, the first mode of the
//! agent's own list that is not `plan`), and says `Proceed with the plan.` as the person's message, so that the agent builds what it planned. A Thread that is not in `plan` only says the words.
//! A card that is dismissed asks nothing and sends nothing, and a turn that begins for any reason puts the card away (`plan_file_over`): it is the card of a Thread at rest.

use super::*;

/// What the id of the card begins with: no request of an agent has it, so nothing that is answered to it can be taken for one.
const ID_PREFIX: &str = "cursio-plan-";

/// The one button of the card: the word that the agent itself says for it.
const PROCEED: &str = "Proceed";

/// What the person's message is when `Proceed` is pressed.
const PROCEED_WORDS: &str = "Proceed with the plan.";

/// The most characters of the plan's title that the card says.
const MOST_TITLE: usize = 70;

/// What the engine keeps of it.
#[derive(Default)]
pub(super) struct Held {
    /// The id under which the card was asked and what a window knows it by, while it waits.
    card: Option<(String, u64)>,
    /// The mode that the Thread was in before it went to `plan`, as the settings told it.
    before: Option<String>,
    /// The mode that the settings said last, to see one that changes.
    mode: Option<String>,
}

/// Whether a mode is the one that only plans: the same reading that the window has (`Chat::in_plan_mode`).
fn is_plan(mode: &str) -> bool {
    mode.eq_ignore_ascii_case("plan")
}

/// What the card calls the plan: its first line, with the marks of a heading and of bold words taken off. A plan with no line to read is called `Plan`.
fn title_of(words: &str) -> String {
    let line = words.lines().map(|line| line.trim().trim_start_matches('#').trim().trim_matches('*').trim()).find(|line| !line.is_empty());
    line.map_or_else(|| "Plan".to_string(), |line| cut(line, MOST_TITLE))
}

impl Engine {
    /// The turn is over. A plan that a call of it saved as a file is asked about now, when the turn ended well (a turn that was stopped or failed has no plan to go on with), the Thread is at
    /// rest with nothing that waits to be sent, and a person is there to answer (a window that shows the Thread: a card that no window is told of would hold the list of asks for nobody).
    pub(super) fn plan_file_card(&mut self, good: bool, out: &mut Vec<Out>) {
        let Some((call, words)) = self.transcript.take_plan_file() else {
            return;
        };
        if !good || !self.opts.interactive || !self.chat.on || self.phase != Phase::Idle || !self.queue.is_empty() || !self.asks.is_empty() || self.is_replaying() {
            return;
        }
        let title = title_of(&words);
        let id = format!("{ID_PREFIX}{}", self.next_id());
        let question = format!("Accept \u{201c}{}\u{201d}?", cut(&title, self.room().saturating_sub(12)));
        let chat_id = self.next_ask();
        self.plan_file.card = Some((id.clone(), chat_id));
        let mut ask = standing_in(&call, &title);
        // The plan as the agent wrote it goes to the window with the ask, so that the card of it is the card of every plan.
        ask.plan = Some(words).filter(|plan| !plan.trim().is_empty());
        self.asks.push_back(Pending { id: json!(id), ask, choice: Choice::new(question, vec![PROCEED.to_string()]), what: What::Plan, chat_id, window: None });
        self.queued(out);
    }

    /// A turn begins: the card of a Thread at rest is put away, with its window's, and nothing is said to the agent of it.
    pub(super) fn plan_file_over(&mut self, out: &mut Vec<Out>) {
        let Some((card, chat_id)) = self.plan_file.card.take() else {
            return;
        };
        let Some(at) = self.asks.iter().position(|pending| pending.id.as_str() == Some(card.as_str())) else {
            return;
        };
        if let Some(pending) = self.asks.remove(at) {
            if at == 0 {
                let erase = pending.choice.erase();
                self.put(out, &erase);
                self.page.fresh = true;
            }
            self.window(out, chat::Event::Answered { id: chat_id, label: None, ok: false });
        }
    }

    /// What the engine would send to the agent under the id of the card is the person's answer to the card, and is not sent: nothing was asked of the agent. A `Proceed` is what it says (`proceed`);
    /// any other answer (the card was let go of) is nothing.
    pub(super) fn route_plan_replies(&mut self, out: &mut Vec<Out>) {
        let Some((card, _)) = self.plan_file.card.clone() else {
            return;
        };
        let mut answered = None;
        let mut kept = Vec::with_capacity(out.len());
        for item in std::mem::take(out) {
            if let Out::Agent(line) = &item
                && line.contains(&card)
                && let Ok(message) = serde_json::from_str::<Value>(line)
                && message.get("id").and_then(Value::as_str) == Some(card.as_str())
                && message.get("method").is_none()
            {
                let outcome = message.get("result").and_then(|result| result.get("outcome")).and_then(|outcome| text(outcome, "outcome"));
                answered = Some(outcome == Some("accepted"));
                continue;
            }
            kept.push(item);
        }
        *out = kept;
        let Some(accepted) = answered else {
            return;
        };
        self.plan_file.card = None;
        if accepted {
            self.proceed(out);
        }
    }

    /// `Proceed`: out of `plan` where the Thread is in it, then the person's words.
    fn proceed(&mut self, out: &mut Vec<Out>) {
        if let Some(mode) = self.mode_out_of_plan() {
            self.change("mode", &mode, out);
        }
        self.said(PROCEED_WORDS.to_string(), Vec::new(), out);
    }

    /// The mode to go to when the Thread is in `plan`: the one it was in before, if the agent still lists it, else the first of the agent's own list that is not `plan`. None for a Thread that is not in
    /// `plan`, or whose agent lists no other mode.
    fn mode_out_of_plan(&self) -> Option<String> {
        let mode = self.settings.iter().find(|setting| setting.id == "mode")?;
        if !is_plan(&mode.current) {
            return None;
        }
        let listed = |value: &str| !is_plan(value) && mode.choices.iter().any(|choice| choice.value == value);
        self.plan_file.before.clone().filter(|before| listed(before)).or_else(|| mode.choices.iter().map(|choice| choice.value.clone()).find(|value| listed(value)))
    }

    /// The settings were told: a mode that went to `plan` from another is what `Proceed` goes back to, and one that left it leaves nothing to go back to.
    pub(super) fn plan_file_mode_seen(&mut self) {
        let now = self.settings.iter().find(|setting| setting.id == "mode").map(|setting| setting.current.clone());
        match (&self.plan_file.mode, &now) {
            (Some(was), Some(now)) if is_plan(now) && !is_plan(was) => self.plan_file.before = Some(was.clone()),
            (_, Some(now)) if !is_plan(now) => self.plan_file.before = None,
            _ => {}
        }
        self.plan_file.mode = now;
    }
}
