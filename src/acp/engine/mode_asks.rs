//! A request of an agent to go into a mode, answered for the person where they said that it may be (the switch `Plan without asking`; the rule is `mode_switch.rs`, and this is what it is asked from).
//!
//! The agent's call is told apart by its card, not by its words: the card says which title is a request to go INTO which mode (`VendorAcpQuirks::mode_entered_by`: Claude Code's `EnterPlanMode`, the one request of
//! this kind that has been seen), and what the same card says that mode lets the agent do is its row of `mode_power`. A call whose title the card does not say, one that carries a plan, and one that offers more than a yes
//! for this once (a yes for good, an offer of a kind that is not known) are taken for a request to leave planning, which is never answered here. The mode that the agent is in now is the one its settings say.
//!
//! Where the rule says yes, the agent is answered with its own offer that allows the call once, and the Thread says what was done in the place where the card would have stood: a quiet line, `Switched to Plan mode`,
//! with the name that the agent gives the mode. The pane's own screen says it too, as it says what `--approve` answered.

use super::super::mode_switch::{Decision, Request, decide};
use super::*;
use crate::vendors::power::{Level, mode_row};

/// Whether an ask offers a yes for this once and nothing that goes beyond one: exactly one offer that allows the call once and none that allows it for good or is of a kind that is not known (the offers
/// that refuse still share the same optionId namespace on the wire).
fn offers_one_yes_and_no_more(offers: &[Offer]) -> bool {
    let mut ids = std::collections::HashSet::new();
    offers.iter().all(|offer| {
        !offer.id.trim().is_empty() && ids.insert(offer.id.as_str()) && !matches!(offer.way, Way::AllowAlways | Way::Other)
    }) && offers.iter().filter(|offer| offer.way == Way::AllowOnce).count() == 1
}

impl Engine {
    /// Makes the engine answer a request to go into a mode, where it may, when `by` says the person allowed it (the config's `agents_may_switch_mode`), asked at each request. `cursio acp` sets it
    /// (`switches_modes_by`); an engine that nobody set it for answers none.
    pub(crate) fn switches_modes_by(&mut self, by: fn() -> bool) {
        self.mode_switch = by;
    }

    /// The mode that the agent is in now, as its settings say it: its id, the same word as a row of the card's `mode_power`. None for an agent that lists no mode.
    fn mode_now(&self) -> Option<&str> {
        self.settings.iter().find(|setting| setting.id == "mode").map(|setting| setting.current.as_str())
    }

    /// What the rule is asked of a request that is a `switch_mode` ask: which of its two kinds it is, as the card of the agent tells it, and the offer and the name of the mode where the rule says to answer.
    /// None where the person is to be asked, which is every ask that is not of that kind, every one while the switch is off, and every one that the rule keeps for the person.
    fn mode_switch_answer(&self, ask: &Ask) -> Option<(usize, String)> {
        if ask.kind != "switch_mode" {
            return None;
        }
        let card = self.vendor();
        let entered = card.and_then(|card| Some((card, card.acp_quirks.mode_entered_by(&ask.title)?)));
        let (request, target) = match entered {
            Some((card, id)) if ask.plan.is_none() && offers_one_yes_and_no_more(&ask.offers) => {
                let row = mode_row(card, id);
                (Request::Enter(row.map_or(Level::Unknown, |row| row.level)), row.map(|row| (id, row.name)))
            }
            _ => (Request::LeavePlan, None),
        };
        let current = card.zip(self.mode_now()).and_then(|(card, now)| mode_row(card, now)).map_or(Level::Unknown, |row| row.level);
        if decide((self.mode_switch)(), request, current, self.opts.tools) != Decision::Answer {
            return None;
        }
        let at = ask.offers.iter().position(|offer| offer.way == Way::AllowOnce)?;
        let (id, own_name) = target?;
        // The name that the agent gives the mode in its own list is what the person reads on the bar of the Thread; the card's is what is left when the agent's list has no such mode.
        let named = self.settings.iter().find(|setting| setting.id == "mode").and_then(|setting| setting.choices.iter().find(|choice| choice.value == id)).map(|choice| choice.name.clone());
        Some((at, named.unwrap_or_else(|| own_name.to_string())))
    }

    /// Answers a request to go into a mode for the person, once, and says so, where the rule says to (`mode_switch_answer`). True where it did, and the ask is no card.
    pub(super) fn answer_mode_switch(&mut self, id: &Value, ask: &Ask, out: &mut Vec<Out>) -> bool {
        let Some((at, mode)) = self.mode_switch_answer(ask) else {
            return false;
        };
        out.push(Out::Agent(reply(id, selected(ask, at))));
        let words = tr_f!("Switched to {mode} mode", mode = mode);
        self.window(out, chat::Event::Note { text: words.clone(), bad: false });
        let shown = format!("  {} {}", self.look.green("\u{2713}"), self.look.dim(&cut(&words, self.room())));
        self.line(out, Block::Tool, &shown);
        true
    }
}
