//! What the ring of the context says: the last GOOD reading of what the agent said, and not the last thing it said.
//!
//! An agent says how full its context is with each request it makes, and some of what it says is no reading. The adapter of Claude Code says `used: 0` when a request BEGINS, before the request
//! has a count: the recorded runs of 2026-12-10 and 2026-12-11 (`acp/tests/captures/claude-*`) say `0`, `23339`, `0`, `24717`, `0`, `24828` in the one turn, and only the update that ends a turn
//! carries what the session cost. Gemini CLI says `used: 0` all the while. A window that took each report as it came had the ring fall to nothing and come back at each request, and the
//! cost come and go. `hold` is the rule that stops it, as one pure function that a table tests; `Readout` is what a Thread keeps around it, and it learns from the events that the Thread is told
//! anyway what the function must know of the moment: that the person asked for a compaction or a clear, that the agent says it compacted, that the session is another one, that the model changed.
//!
//! The window and the engine run the SAME `Readout` over the SAME events, so what the engine keeps for a window that comes later is what the windows that were there show. A count that was never
//! said is not made up: before the first report the ring says nothing, and a window said with no count is no ring until a count is said (`Usage::ring_words`).

use super::parts::{Basis, Fresh, Held, Snapshot};
use super::{Event, Limit, Setting, Usage, compaction_words};

/// What the last reports that disagreed with the reading said, each waiting for a second to say the same: a count under the one held, and a window other than the one held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Doubt {
    pub used: Option<u64>,
    pub size: Option<u64>,
}

/// What a Thread knows of the moment a report comes at, besides the report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    /// The context was cut on purpose (the agent compacted it): the next count is believed, lower or not.
    pub cut: bool,
    /// The model, or the agent's own choice of window, changed since the reading was made: the next window is believed.
    pub moved: bool,
}

/// The rule. `held` is what the ring says, `doubt` what earlier reports that disagreed said, `said` the report that comes, `moment` what else is known; the answer is what the ring says
/// after it (none while there is nothing to say) and what is doubted now.
///
/// - A report that says nothing at all (no count, no window, no cost) says that there is no reading: what was said of a session that is left says nothing of the one that begins.
/// - A count under the one held is held, whatever it says, unless the context was cut or a second report in a row says a count under it as well. A count of nothing is never believed while
///   there is a count held, for it is what a request says that has not been counted yet; where nothing was counted it stands, as a ring that has no count.
/// - A window other than the one held is held until the model or the agent's choice of window changed, the context was cut, or a second report in a row says the same other one. A report
///   that says no window leaves the one held. A window said under the very count and cost that are held is no flip of a request but the agent's own word for it (what the engine tells when
///   the agent says its window, `acp::engine::context_window`), and is believed at once.
/// - What the session cost never falls, and a report that says none leaves the one held: an agent says it with the update that ends a turn and not with the ones in it.
pub fn hold(held: Option<&Usage>, doubt: Doubt, said: &Usage, moment: Moment) -> (Option<Usage>, Doubt) {
    if said.used == 0 && said.size == 0 && said.cost.is_none() {
        return (None, Doubt::default());
    }
    let (held_used, held_size) = held.map_or((0, 0), |held| (held.used, held.size));
    let corrected = held.is_some_and(|held| said.used == held.used && said.cost.as_ref().is_none_or(|cost| held.cost.as_ref() == Some(cost)));
    let mut next = Doubt::default();

    let size = if said.size == 0 {
        held_size
    } else if held_size == 0 || said.size == held_size || moment.moved || moment.cut || corrected || doubt.size == Some(said.size) {
        said.size
    } else {
        next.size = Some(said.size);
        held_size
    };

    let used = if said.used >= held_used {
        said.used
    } else if said.used == 0 {
        held_used
    } else if moment.cut || doubt.used.is_some() {
        said.used
    } else {
        next.used = Some(said.used);
        held_used
    };

    let cost = match (said.cost.as_ref(), held.and_then(|held| held.cost.as_ref())) {
        (Some(said), Some(held)) if said.currency == held.currency && said.amount < held.amount => Some(held.clone()),
        (Some(said), _) => Some(said.clone()),
        (None, held) => held.cloned(),
    };

    let now = Usage { used, size, cost };
    ((now.used > 0 || now.size > 0 || now.cost.is_some()).then_some(now), next)
}

/// What a message of the person does to the context, by the word it begins with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// The agent is asked to sum the context up: what it says next is believed.
    Compact,
    /// The agent is asked to begin the conversation again: what it said of the context is not true any more.
    Clear,
}

fn asked_by(text: &str) -> Option<Asked> {
    let word = text.trim_start().strip_prefix('/')?.split_whitespace().next()?;
    match word.to_ascii_lowercase().as_str() {
        "compact" | "compress" => Some(Asked::Compact),
        "clear" | "new" | "reset" => Some(Asked::Clear),
        _ => None,
    }
}

/// What of the settings the window of an agent can depend on: the model and anything that says a window or a context. The agent's own choice of how big the window is (Claude Code's
/// `[1m]` models) is part of the model's value, and an agent that has it as an option of its own names it so.
fn window_settings(items: &[Setting]) -> Vec<(String, String)> {
    let says_window = |word: &str| {
        let word = word.to_ascii_lowercase();
        word == "model" || word.contains("context") || word.contains("window")
    };
    items.iter().filter(|setting| says_window(&setting.id) || says_window(&setting.category)).map(|setting| (setting.id.clone(), setting.current.clone())).collect()
}

/// Where the agent said that it compacts the context by itself (`Event::AutoCompact`), with the settings of the model and the window that it was said under: it is the point of that model and
/// that window, and goes with them.
#[derive(Clone, Debug, PartialEq)]
struct Point {
    limit: Limit,
    under: Option<Vec<(String, String)>>,
}

/// What a Thread keeps of what the agent said of its context: the reading, and what lets the rule know the moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Readout {
    held: Option<Usage>,
    doubt: Doubt,
    /// The agent compacts, or was asked to: until a count comes, the next one is believed.
    cut: bool,
    /// The model or the choice of window changed: until a window comes, the next one is believed.
    moved: bool,
    /// The session the conversation is of, so that another one is known when it is told.
    session: Option<String>,
    /// The agent the conversation is with, so that another one is known when it comes up.
    who: Option<String>,
    /// The settings that a window depends on, as they were told last.
    settings: Option<Vec<(String, String)>>,
    /// Where the agent says that it compacts by itself, while it holds (`auto_compact`).
    point: Option<Point>,
    /// The model that the settings told last name, for the snapshot of what the context is made of to be of the model that is in use.
    model: Option<String>,
    /// What the agent or Cursio's reading of its answer said the context is made of, while it holds (`parts`): of this session, this agent and this model, and aged by the turn that began after it.
    parts: Option<Held>,
}

impl Readout {
    /// What the ring says: none until the agent has said something to say.
    pub fn shown(&self) -> Option<&Usage> {
        self.held.as_ref()
    }

    /// What is told to a window that comes later, in place of what was said: the reading.
    pub fn told(&self) -> Option<Event> {
        self.held.as_ref().map(|held| Event::Usage { used: held.used, size: held.size, cost: held.cost.clone() })
    }

    /// Where the agent says that it compacts the context by itself, as long as what it said it for stands: none where it said nothing or no longer.
    pub fn limit(&self) -> Option<Limit> {
        self.point.as_ref().map(|point| point.limit)
    }

    /// What is told to a window that comes later of where the agent compacts by itself, in the place of what was said.
    pub fn told_limit(&self) -> Option<Event> {
        self.limit().map(|limit| Event::AutoCompact { limit: Some(limit) })
    }

    /// The Thread, the agent and the model that what is said of the context is of, as far as they are known.
    pub fn basis(&self) -> Basis {
        Basis { who: self.who.clone(), session: self.session.clone(), model: self.model.clone() }
    }

    /// What the context is made of, as it was said last for this session, this agent and this model, with how old it is: none where nothing was said and where it went with the session.
    pub fn parts(&self) -> Option<&Held> {
        self.parts.as_ref()
    }

    /// What is told to a window that comes later of what the context is made of, in the place of what was said: the snapshot, and whether a turn has begun since it was made.
    pub fn told_parts(&self) -> Option<Event> {
        self.parts.as_ref().map(|held| Event::ContextParts { parts: Snapshot::clone(&held.snapshot), older: held.fresh == Fresh::Older })
    }

    /// The reading is not known any more: what the agent said of a conversation that is over says nothing of the one that begins.
    fn forget(&mut self) {
        self.held = None;
        self.doubt = Doubt::default();
        self.cut = false;
        self.moved = false;
        self.point = None;
        self.parts = None;
    }

    /// Takes in what a Thread is told, in the order it is told. For a report: whether it changed anything that the reading or the rule keeps, which is what a window is told it for; a report
    /// that changes nothing is no news. For any other event the answer is not asked for.
    pub fn watch(&mut self, event: &Event) -> bool {
        match event {
            Event::Usage { used, size, cost } => {
                let said = Usage { used: *used, size: *size, cost: cost.clone() };
                let (held, doubt) = hold(self.held.as_ref(), self.doubt, &said, Moment { cut: self.cut, moved: self.moved });
                // A count that was said ends the cut, and a window that was said ends the move.
                let (cut, moved) = (self.cut && said.used == 0, self.moved && said.size == 0);
                let changed = held != self.held || doubt != self.doubt || cut != self.cut || moved != self.moved;
                (self.held, self.doubt, self.cut, self.moved) = (held, doubt, cut, moved);
                changed
            }
            Event::Reset => {
                let changed = *self != Readout::default();
                *self = Readout::default();
                changed
            }
            // Another session is another context. The same one told again (the agent was reached for again) is the same.
            Event::Hello { who, session, .. } => {
                if let Some(session) = session {
                    if self.session.as_ref().is_some_and(|known| known != session) {
                        self.forget();
                    }
                    self.session = Some(session.clone());
                }
                // The point was said by an agent: the one that comes up in its place has said none, and what it said the context is made of is not what this one's is.
                if self.who.as_ref().is_some_and(|known| known != who) {
                    self.forget();
                }
                self.who = Some(who.clone());
                false
            }
            Event::AutoCompact { limit } => {
                let point = limit.map(|limit| Point { limit, under: self.settings.clone() });
                let changed = point != self.point;
                self.point = point;
                changed
            }
            Event::User { text, queued: false, .. } => {
                // A message of the person begins a turn, and the context grows with it: what was said of it before is of an earlier moment.
                if let Some(held) = &mut self.parts {
                    held.fresh = Fresh::Older;
                }
                match asked_by(text) {
                    Some(Asked::Compact) => {
                        self.cut = true;
                        false
                    }
                    Some(Asked::Clear) => {
                        self.forget();
                        false
                    }
                    None => false,
                }
            }
            // A turn takes up what was asked of it, and the context grows with it, whatever began it: a message that waited behind another turn was told when it was said and is told no more when
            // its turn begins, and a report of a helper or a turn of the agent's own is told as no message at all. What was said of the context before is of an earlier moment for every one of them.
            Event::Started => {
                if let Some(held) = &mut self.parts {
                    held.fresh = Fresh::Older;
                }
                false
            }
            // The agent says that it compacts, or that it did: what was said of a context that is summed up is of one that is not there any more.
            Event::Note { text, .. } if compaction_words::done_of(text).is_some() => {
                self.cut = true;
                self.held = None;
                self.doubt = Doubt::default();
                self.parts.take().is_some()
            }
            Event::Working { doing: Some(doing), .. } if doing.starts_with("Compacting context") => {
                self.cut = true;
                if let Some(held) = &mut self.parts {
                    held.fresh = Fresh::Older;
                }
                false
            }
            Event::ContextParts { parts, older } => {
                // Another Thread's, another agent's or another model's is no snapshot of this one; and one that was made before the one that is held is a late one.
                if !parts.basis.fits(&self.basis()) || self.parts.as_ref().is_some_and(|held| held.snapshot.basis == parts.basis && held.snapshot.at > parts.at) {
                    return false;
                }
                let held = Held { snapshot: std::sync::Arc::new(parts.clone()), fresh: if *older { Fresh::Older } else { Fresh::Current } };
                let changed = self.parts.as_ref() != Some(&held);
                self.parts = Some(held);
                changed
            }
            Event::Settings { items } => {
                self.model = items.iter().find(|setting| setting.id == "model" || setting.category == "model").map(|setting| setting.current.clone()).filter(|model| !model.is_empty());
                // What was said the context is made of was said for a model: another one has another context.
                if self.parts.as_ref().is_some_and(|held| !held.snapshot.basis.fits(&self.basis())) {
                    self.parts = None;
                }
                let now = window_settings(items);
                if self.settings.as_ref().is_some_and(|known| *known != now) {
                    self.held = None;
                    self.doubt = Doubt::default();
                    self.parts = None;
                    self.moved = true;
                }
                // A point that was said under another model or another window is not this one's.
                if self.point.as_ref().and_then(|point| point.under.as_ref()).is_some_and(|under| *under != now) {
                    self.point = None;
                }
                self.settings = Some(now);
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod limit_tests;
#[cfg(test)]
mod parts_tests;
#[cfg(test)]
mod omp_parts_tests;
#[cfg(test)]
mod parts_totals_tests;
