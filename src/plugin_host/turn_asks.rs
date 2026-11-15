//! The ask of a turn that ended (`b1508`): the host's side of `turn.check`.
//!
//! The way a request goes to a plugin is the one that a fence and an open go (`Engine::fence`, `Engine::open`): an id from the plugin's own
//! counter, the id kept with its deadline in the plugin's slot, the line sent, the answer found by its id in `on_stdout_line`, and a deadline that
//! `tick` and `next_due` know. What is new is that ONE turn end asks every plugin that checks at once and wants ONE answer: the strictest of them
//! (`turn_check::strictest`). So the plugins' answers are folded in a `Round` that the engine keeps by the token the server gave the turn end, and
//! the round ends in one `EngineEffect::TurnChecked` when the last of them has answered, or when two seconds have passed, whichever comes first.
//!
//! The host fails open in every way (the check can hold Done and can do nothing else):
//! - a plugin that is not running, is off, is not approved for the manifest it has now (a plugin that adds `checks_turns` has to be turned on
//!   again, for the approval is of the manifest's bytes), has not answered `init`, has no `checks_turns` or is in safe mode is not asked;
//! - an answer that is late, that is an error, that is not an object with a verdict word, that names another pane, a second answer to the same
//!   request, and an answer of a plugin that stopped are a pass;
//! - a plugin that held three turn ends of one pane in a row is not asked for the next (`turn_check::Strikes`).
//!
//! Nothing in an answer is a way to anything else: the answer is read by `turn_check::answer_of` and what is not one of its two keys is not looked
//! at, the host answers a plugin's calls as it always did (this file adds no call), and the one thing that lets a held turn go is the person's own
//! word, which no plugin can send (`server_turn_check`).

use super::*;
use crate::plugin_proto::{METHOD_TURN_CHECK, TurnCheckParams};
use crate::turn_check::{self, Answer, Outcome};
use std::collections::BTreeSet;

/// A `turn.check` request that waits for one plugin's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnWait {
    /// The turn end that asked: what the server gave `Engine::check_turn`.
    pub token: u64,
    /// The pane whose turn it is: an answer that names another one is not about it.
    pub pane: u32,
}

/// One turn end that is being asked about: who has not answered, and what the others said.
#[derive(Clone, Debug)]
pub struct Round {
    deadline: Instant,
    waiting: BTreeSet<String>,
    /// `(plugin id, the name the person knows it by, its answer)`.
    answers: Vec<(String, String, Answer)>,
}

impl PluginSlot {
    /// Whether the plugin is one that the host may ask about a turn right now: it said `checks_turns`, the person turned that manifest on, and
    /// it is running and has answered `init`.
    fn checks_turns_now(&self, safe_mode: bool) -> bool {
        !safe_mode
            && self.enabled
            && self.approved
            && self.run_id.is_some()
            && self.status == PluginStatus::Running
            && self.init_deadline.is_none()
            && self.manifest.as_ref().is_ok_and(|manifest| manifest.checks_turns)
    }
}

impl Engine {
    /// How many plugins check a turn now: the server asks this, which costs nothing, before it keeps a Done to ask them.
    pub fn checkers(&self) -> usize {
        self.slots.values().filter(|slot| slot.checks_turns_now(self.safe_mode)).count()
    }

    /// Asks every plugin that checks turns, all at once, about the turn that ended in `params.pane`. The one answer comes back as
    /// `EngineEffect::TurnChecked { token }`, and so does every way that nobody asked: with no plugin to ask it is a pass at once.
    pub fn check_turn(&mut self, token: u64, params: &TurnCheckParams, now: Instant) -> Vec<EngineEffect> {
        let pane = params.pane;
        let mut effects = Vec::new();
        let mut waiting = BTreeSet::new();
        for slot in self.slots.values_mut() {
            if !slot.checks_turns_now(self.safe_mode) || !slot.strikes.asks(pane) {
                continue;
            }
            let Some(run_id) = slot.run_id else { continue };
            let rpc_id = slot.next_rpc_id;
            slot.next_rpc_id += 1;
            slot.turn_checks.insert(rpc_id, TurnWait { token, pane });
            let line = RpcFrame::Request(RpcRequest::call(rpc_id, METHOD_TURN_CHECK, params)).to_line();
            effects.push(EngineEffect::SendLine { id: slot.id.clone(), run_id, line });
            waiting.insert(slot.id.clone());
        }
        if waiting.is_empty() {
            effects.push(EngineEffect::TurnChecked { token, outcome: Outcome::pass() });
        } else {
            self.turn_rounds.insert(token, Round { deadline: now + turn_check::ASK_WAIT, waiting, answers: Vec::new() });
        }
        effects
    }

    /// A plugin answered a `turn.check` (`wait` is what its slot kept of the request; the slot has let it go already, so a second answer to
    /// the same request finds nothing and is not read). `answer` is what it said: a response with an error is a pass, as is any shape that
    /// `turn_check::answer_of` does not read.
    pub(super) fn turn_answered(&mut self, id: &str, wait: &TurnWait, answer: Option<&Value>) -> Vec<EngineEffect> {
        let Some(slot) = self.slots.get_mut(id) else { return Vec::new() };
        let said = answer.map_or_else(Answer::pass, |value| turn_check::answer_of(value, wait.pane));
        // An error is no verdict and does not count for or against the plugin; any word of a verdict does (a hold is one more in a row, a pass
        // wipes the count).
        if answer.is_some() {
            slot.strikes.note(wait.pane, said.verdict);
        }
        let name = slot.shown_name();
        let Some(round) = self.turn_rounds.get_mut(&wait.token) else { return Vec::new() };
        if round.waiting.remove(id) {
            round.answers.push((id.to_string(), name, said));
        }
        self.settled(wait.token)
    }

    /// The round of `token` is over when nobody is waited for: the effect that says the strictest answer.
    fn settled(&mut self, token: u64) -> Vec<EngineEffect> {
        if self.turn_rounds.get(&token).is_none_or(|round| !round.waiting.is_empty()) {
            return Vec::new();
        }
        let Some(mut round) = self.turn_rounds.remove(&token) else { return Vec::new() };
        round.answers.sort_by(|a, b| a.0.cmp(&b.0));
        let answers: Vec<(String, Answer)> = round.answers.into_iter().map(|(_, name, answer)| (name, answer)).collect();
        vec![EngineEffect::TurnChecked { token, outcome: turn_check::strictest(&answers) }]
    }

    /// What `tick` owes the asks that are open: a plugin that is gone (it failed, was stopped or was turned off: its slot let go of the request)
    /// or is late (the round's two seconds are up) is a pass, and a round with nobody left to wait for is over. The turn ends at the deadline and
    /// not when the slowest plugin is done.
    pub(super) fn turn_tick(&mut self, now: Instant) -> Vec<EngineEffect> {
        if self.turn_rounds.is_empty() {
            return Vec::new();
        }
        let mut effects = Vec::new();
        let tokens: Vec<u64> = self.turn_rounds.keys().copied().collect();
        for token in tokens {
            let Some(round) = self.turn_rounds.get(&token) else { continue };
            let late = now >= round.deadline;
            let gone: Vec<String> = round
                .waiting
                .iter()
                .filter(|id| late || !self.slots.get(*id).is_some_and(|slot| slot.turn_checks.values().any(|wait| wait.token == token)))
                .cloned()
                .collect();
            for id in &gone {
                if let Some(slot) = self.slots.get_mut(id) {
                    slot.turn_checks.retain(|_, wait| wait.token != token);
                }
            }
            if let Some(round) = self.turn_rounds.get_mut(&token) {
                for id in &gone {
                    round.waiting.remove(id);
                }
            }
            effects.extend(self.settled(token));
        }
        effects
    }

    /// The first deadline of an open ask.
    pub(super) fn turn_due(&self) -> Option<Instant> {
        self.turn_rounds.values().map(|round| round.deadline).min()
    }
}
