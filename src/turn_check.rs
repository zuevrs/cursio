//! The check of a turn at its end (`b1508`, his A828: «проверка после хода»).
//!
//! A plugin that says `checks_turns = true` in its manifest is asked once when an agent's turn ends, before the pane is Done: `turn.check`, with
//! the pane, the agent, the folder, the agent's closing words and the files the turn changed (`plugin_proto::TurnCheckParams`). It answers
//! `{ verdict: "pass" | "hold" | "ask", reason? }`. It may hold Done and may allow nothing: there is no answer that lets an agent's question
//! through, starts a helper or turns a plugin on, and an answer that is not one of the three words is a pass.
//!
//! This file is the part that needs no server and no process, so that every rule of it is a plain test:
//! - what an answer is (`answer_of`): anything that is not an object with a known verdict word, a late answer, a crash and no answer are a pass,
//!   and the reason is cut to 200 chars and made fit to be shown;
//! - what several plugins' answers come to (`strictest`): the plugins are asked together and a hold beats an ask, which beats a pass; one plugin
//!   can never take back another's hold;
//! - the loop guard (`Strikes`): a plugin that held three turn ends of one pane in a row is not asked for the next one, so that an agent and a
//!   plugin that will never agree cannot keep a pane from ever being Done;
//! - what a request carries (`params_of`): every field is bounded;
//! - the words of a hold (`line`), the one line that the rail's second line and the Thread's row say.
//!
//! Who is asked and how long the host waits is the plugin host's (`plugin_host/turn_asks.rs`); where Done is kept and let go is the server's
//! (`server_turn_check.rs`).

use crate::plugin_proto::TurnCheckParams;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

/// How long the host waits for the plugins that check a turn: an answer that comes later is a pass, and the turn ends then and not when the
/// slowest plugin is done.
pub const ASK_WAIT: Duration = Duration::from_secs(2);
/// The most chars of the agent's closing words that a plugin is given.
pub const SUMMARY_MOST: usize = 2_000;
/// The most files that a request names.
pub const CHANGED_MOST: usize = 200;
/// The most chars of a path that a request names (a longer one is cut at a whole cluster).
const PATH_MOST: usize = 1_024;
/// The most chars of a reason that is kept.
pub const REASON_MOST: usize = 200;
/// How many turn ends of one pane a plugin may hold in a row: it is not asked for the next one, the turn ends (the loop guard).
pub const HOLDS_IN_A_ROW: u32 = 3;
/// How many panes the loop guard remembers for one plugin: the oldest is forgotten first, so a server that has run for weeks holds no more than
/// one that has just begun.
const PANES_KEPT: usize = 256;

/// What a plugin says of a turn that ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing to say: the turn is Done as it was.
    #[default]
    Pass,
    /// The turn is not Done: the pane needs the person, with the reason.
    Hold,
    /// As `Hold`, and the person is asked `Done?`: Done anyway, or tell the agent what the plugin found.
    Ask,
}

impl Verdict {
    /// The word of the wire (a test says it back to the plugin's own words).
    #[cfg(test)]
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::Hold => "hold",
            Verdict::Ask => "ask",
        }
    }

    /// Whether the turn is kept from being Done.
    pub fn holds(self) -> bool {
        self != Verdict::Pass
    }

    /// How hard the verdict holds: a hold has no way out in the Thread but the person's own words to the agent, an ask has two buttons.
    fn strength(self) -> u8 {
        match self {
            Verdict::Pass => 0,
            Verdict::Ask => 1,
            Verdict::Hold => 2,
        }
    }
}

/// One plugin's answer: the verdict and, for a hold, why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub verdict: Verdict,
    /// Why, made fit to be shown (`plugin_proto::shown`) and at most `REASON_MOST` chars; empty where the plugin said none (and always for a pass).
    pub reason: String,
}

impl Answer {
    pub fn pass() -> Answer {
        Answer::default()
    }
}

/// What an answer is, from the JSON a plugin sent for `pane`'s turn. Anything that is not an object that says one of the three words is a pass:
/// a verdict in capital letters, a verdict that is not a string, a missing verdict, a list, a number. An answer that names another pane (`pane`
/// is a key of it) is a pass, for it is not about this turn. Keys that are not known are not read: nothing a plugin adds to the answer does
/// anything. A reason that is not a string is none.
pub fn answer_of(value: &Value, pane: u32) -> Answer {
    let Some(object) = value.as_object() else { return Answer::pass() };
    if let Some(named) = object.get("pane")
        && named.as_u64() != Some(u64::from(pane))
    {
        return Answer::pass();
    }
    let verdict = match object.get("verdict").and_then(Value::as_str) {
        Some("hold") => Verdict::Hold,
        Some("ask") => Verdict::Ask,
        _ => return Answer::pass(),
    };
    let reason = object.get("reason").and_then(Value::as_str).map(reason_of).unwrap_or_default();
    Answer { verdict, reason }
}

/// A reason made fit to be shown on the rail and in the Thread: a line, at most `REASON_MOST` chars with an ellipsis where it was cut (the
/// ellipsis is one of them). A plugin's words are not trusted with a window.
pub fn reason_of(text: &str) -> String {
    crate::plugin_proto::shown(text, REASON_MOST - 1)
}

/// What the answers of the plugins that were asked come to: the plugin that holds, its name, and its reason.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub verdict: Verdict,
    /// The name that the person knows the plugin by (its manifest's `name`), empty for a pass.
    pub plugin: String,
    pub reason: String,
}

impl Outcome {
    pub fn pass() -> Outcome {
        Outcome::default()
    }
}

/// The strictest of the answers, each with the name of the plugin that gave it: a hold over an ask over a pass, and of two that are as strict the
/// first (the plugins are given in the order of their ids, so the same answers always come to the same line).
pub fn strictest(answers: &[(String, Answer)]) -> Outcome {
    let mut best: Option<&(String, Answer)> = None;
    for one in answers {
        if one.1.verdict.strength() > best.map_or(0, |(_, answer)| answer.verdict.strength()) {
            best = Some(one);
        }
    }
    match best {
        Some((plugin, answer)) => Outcome { verdict: answer.verdict, plugin: plugin.clone(), reason: answer.reason.clone() },
        None => Outcome::pass(),
    }
}

/// The loop guard of one plugin: how many turn ends of each pane it has held in a row. A plugin that held `HOLDS_IN_A_ROW` of them is not asked
/// for the next, which then ends the turn, and it is not asked about that pane again: only a pass could wipe the count, and it is never asked.
/// The turn ends are the person's and the agent's to carry on with; a plugin that cannot be satisfied is not to keep a pane from being Done.
#[derive(Clone, Debug, Default)]
pub struct Strikes {
    held: BTreeMap<u32, u32>,
}

impl Strikes {
    /// Whether the plugin is asked about the next turn end of `pane`.
    pub fn asks(&self, pane: u32) -> bool {
        self.held.get(&pane).copied().unwrap_or(0) < HOLDS_IN_A_ROW
    }

    /// What the plugin answered at a turn end of `pane`: a hold or an ask is one more in a row, a pass wipes the count.
    pub fn note(&mut self, pane: u32, verdict: Verdict) {
        if !verdict.holds() {
            self.held.remove(&pane);
            return;
        }
        if !self.held.contains_key(&pane) && self.held.len() >= PANES_KEPT {
            // The pane with the lowest number is the oldest: numbers are never given twice.
            if let Some(oldest) = self.held.keys().next().copied() {
                self.held.remove(&oldest);
            }
        }
        let count = self.held.entry(pane).or_insert(0);
        *count = count.saturating_add(1);
    }

    /// The plugin starts afresh (it was turned off, reloaded or stopped): it is asked about every pane again.
    pub fn forget(&mut self) {
        self.held.clear();
    }

    /// How many panes are remembered.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.held.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}

/// The request for a turn that ended, every field bounded: the closing words at 2,000 chars and the files at 200 (a path at 1,024 chars), the
/// agent's name and the folder cut at whole clusters. `ts` is when it ended, in milliseconds.
pub fn params_of(pane: u32, ts: u64, agent: Option<&str>, cwd: Option<&str>, summary: Option<&str>, changed: &[String]) -> TurnCheckParams {
    TurnCheckParams {
        pane,
        ts,
        agent: crate::graphemes::head(agent.unwrap_or_default().trim(), 200).to_string(),
        cwd: crate::graphemes::head(cwd.unwrap_or_default(), PATH_MOST).to_string(),
        summary: crate::graphemes::head(summary.unwrap_or_default().trim(), SUMMARY_MOST).to_string(),
        changed: changed.iter().take(CHANGED_MOST).map(|path| crate::graphemes::head(path, PATH_MOST).to_string()).collect(),
    }
}

/// What every hold begins with (`line`): the rail and the cards know a question that begins so as a hold, and say it in its own words (`activity`).
pub const HELD_BY: &str = "Held by ";

/// What the card that asks to turn a plugin on, and `cursio plugin enable`, say of a plugin whose manifest has `checks_turns = true`: what it can do and,
/// as plainly, what it cannot.
pub const CHECKS_TURNS_LINE: &str = "Checks a turn at its end: can hold Done, never allow";

/// The one line that says a turn is held: `Held by Demo: the tests are red`. It is what the second line of the rail and the row of the Thread say,
/// so the two never differ. A hold with no reason says who holds it.
pub fn line(plugin: &str, reason: &str) -> String {
    let plugin = plugin.trim();
    let plugin = if plugin.is_empty() { "a plugin" } else { plugin };
    let reason = reason.trim();
    if reason.is_empty() { format!("{HELD_BY}{plugin}") } else { format!("{HELD_BY}{plugin}: {reason}") }
}

/// Whether the words that a pane asks are the line of a hold (`line`), which the rail says as they are and not after `Needs you: `.
pub fn is_hold_line(words: &str) -> bool {
    words.trim_start().starts_with(HELD_BY)
}

#[cfg(test)]
#[path = "turn_check_tests.rs"]
mod tests;
