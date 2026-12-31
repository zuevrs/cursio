//! The decisions as one read of the file left them, in memory: what to ask of them, and the changes that are made to a copy before it is written back.
//!
//! A `Book` is made from one read of the file (`Memory::read`) and is not kept: it is the view of that moment, and a change made by another window after it is not in it. Whoever changes anything does
//! it through `Memory::change`, which reads again under the turn, makes the change to the newest copy and writes it whole. A change that is made from what a person saw says the revision of the
//! decision it saw (`seen`) and is refused as `Fault::Stale` when the decision has been changed since: a change made to what it was not made from would take away what another window made. Nothing here
//! touches a disk, so every rule of what may be done is tested on data alone.

#[path = "review.rs"]
pub mod review;
#[path = "review_policy.rs"]
pub mod review_policy;

use super::file::{Doc, Found, Loaded};
use super::id::DecisionId;
use super::record::{Decision, Earlier, Mark, Proposer, Reach, Source, State};
use super::scope::{Anchor, Standing, standing};
use super::words;
use super::{Fault, MOST_DECISIONS, MOST_EARLIER, MOST_MARKS, MOST_PER_PROJECT, MOST_PROPOSED, MOST_UNREAD};
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::snapshot::Snapshot;
use serde_json::{Map, Value};

/// The decisions and the marks of one read of the file.
#[derive(Clone, Debug)]
pub struct Book {
    pub(super) decisions: Vec<Decision>,
    pub(super) marks: Vec<Mark>,
    /// Rows that nothing could be made of (they did not read, or had the id of one that is there), as they were found.
    pub(super) unread: Vec<Value>,
    /// The keys of the file that this build does not know.
    pub(super) other: Map<String, Value>,
    /// How many times the file had been written when it was read.
    pub(super) revision: u64,
    /// What reading found: a file of a newer build, or one that could not be read, is a book that may not be written back.
    pub(super) found: Found,
    /// Whether a change was made to it: a change that finds everything as it should be writes nothing.
    pub(super) dirty: bool,
}

/// What removing a decision left behind, so that a person can be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Removed {
    /// What the decision was: a proposal that was never said yes to, or a decision that was.
    pub was: State,
    /// In how many conversations and tasks it had been handed to an agent. It is never handed on again, and what an agent was already told stays in the agent's own history.
    pub given: usize,
}

impl Book {
    /// The decisions that a read of the file holds. A row that cannot be read is not lost: it is kept as it was (`unread`) and written back with the others.
    pub fn from_loaded(loaded: Loaded) -> Book {
        let Loaded { doc, found } = loaded;
        let Doc { revision, decisions: rows, marks: lines, unread, other, .. } = doc;
        let mut unread = unread;
        let mut decisions: Vec<Decision> = Vec::with_capacity(rows.len());
        for row in rows {
            match serde_json::from_value::<Decision>(row.clone()) {
                Ok(one) if !decisions.iter().any(|have| have.id == one.id) => decisions.push(one),
                _ => unread.push(row),
            }
        }
        let mut marks: Vec<Mark> = Vec::with_capacity(lines.len());
        for row in lines {
            match serde_json::from_value::<Mark>(row.clone()) {
                Ok(one) => marks.push(one),
                Err(_) => unread.push(row),
            }
        }
        let over = unread.len().saturating_sub(MOST_UNREAD);
        unread.drain(..over);
        Book { decisions, marks, unread, other, revision, found, dirty: false }
    }

    /// The file as it is to be written: the decisions, the marks, the rows that could not be read, and every key that this build does not know, as they were.
    pub(super) fn to_doc(&self, revision: u64) -> Result<Doc, Fault> {
        let rows = |values: Result<Vec<Value>, serde_json::Error>| values.map_err(|error| Fault::Disk(error.to_string()));
        let decisions = rows(self.decisions.iter().map(serde_json::to_value).collect())?;
        let marks = rows(self.marks.iter().map(serde_json::to_value).collect())?;
        Ok(Doc { version: super::file::VERSION, revision, decisions, marks, unread: self.unread.clone(), other: self.other.clone() })
    }

    /// What reading found.
    pub fn found(&self) -> &Found {
        &self.found
    }

    /// How many times the file had been written when this was read.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn has_unread_rows(&self) -> bool {
        !self.unread.is_empty()
    }

    /// Rows of the file that nothing could be made of, as they were found: nothing in them is used, and nothing in them is lost.
    #[cfg(any(test, test_support))]
    pub fn unread(&self) -> &[Value] {
        &self.unread
    }

    /// Every decision, in the order they were made.
    pub fn all(&self) -> &[Decision] {
        &self.decisions
    }

    /// The decision with this id.
    pub fn get(&self, id: &DecisionId) -> Option<&Decision> {
        self.decisions.iter().find(|one| &one.id == id)
    }

    /// The decisions that `assistant` keeps for `project`, in the order they were made.
    pub fn of<'a>(&'a self, assistant: &'a AssistantId, project: &'a ProjectId) -> impl Iterator<Item = &'a Decision> + 'a {
        self.decisions.iter().filter(move |one| &one.owner == assistant && &one.project == project)
    }

    /// In how many conversations and tasks the decision was handed to an agent.
    pub fn given_count(&self, id: &DecisionId) -> usize {
        let mut keys: Vec<&str> = self.marks.iter().filter(|mark| &mark.decision == id).map(|mark| mark.key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.len()
    }

    /// Makes a decision of the words that a person said yes to, for the assistant and the Project of `at`, and says its id. The same words again are the same decision: a proposal of those words
    /// is accepted by this, and one that was accepted stays as it is.
    pub fn save(&mut self, at: &Anchor, words: &str, source: Option<Source>, now: u64) -> Result<DecisionId, Fault> {
        let id = self.add(at, words, State::Accepted, Proposer::Person, source, now)?;
        self.restore_words(at.assistant(), at.project(), &words::clean(words)?);
        Ok(id)
    }

    /// Puts words forward as a decision that nobody has said yes to: it is shown and it is INERT, and given to no work until `accept`. At most `MOST_PROPOSED` wait for one assistant in one Project:
    /// a newer one lets go of the oldest, and no proposal ever crowds out a decision.
    pub fn put_forward(&mut self, at: &Anchor, words: &str, source: Option<Source>, now: u64) -> Result<DecisionId, Fault> {
        self.add(at, words, State::Proposed, Proposer::Assistant, source, now)
    }

    fn add(&mut self, at: &Anchor, words: &str, state: State, proposer: Proposer, source: Option<Source>, now: u64) -> Result<DecisionId, Fault> {
        let text = words::clean(words)?;
        let source = source.map(words::clean_source).transpose()?;
        if state == State::Proposed {
            self.check_proposal(at.assistant(), at.project(), &text)?;
        }
        let key = words::key(&text);
        let mine = |one: &Decision| &one.owner == at.assistant() && &one.project == at.project();
        if let Some(place) = self.decisions.iter().position(|one| mine(one) && words::key(&one.text) == key) {
            let have = &mut self.decisions[place];
            if have.state == State::Retired {
                return Err(Fault::Scope("restore the decision in memory review first"));
            }
            let id = have.id.clone();
            if have.state == State::Proposed && state == State::Accepted {
                have.state = State::Accepted;
                have.revision += 1;
                have.changed = now;
                if have.source.is_none() {
                    have.source = source;
                }
                self.dirty = true;
            }
            return Ok(id);
        }
        if state == State::Proposed {
            while self.decisions.iter().filter(|one| mine(one) && one.state == State::Proposed).count() >= MOST_PROPOSED {
                let Some(oldest) = self.decisions.iter().enumerate()
                    .filter(|(_, one)| mine(one) && one.state == State::Proposed)
                    .min_by_key(|(_, one)| one.changed.max(one.made)).map(|(index, _)| index) else { break };
                let gone = self.decisions.remove(oldest);
                self.marks.retain(|mark| mark.decision != gone.id);
            }
        }
        if self.decisions.iter().filter(|one| mine(one)).count() >= MOST_PER_PROJECT {
            return Err(Fault::Full { what: "decisions for one Project", most: MOST_PER_PROJECT });
        }
        if self.decisions.len() >= MOST_DECISIONS {
            return Err(Fault::Full { what: "decisions", most: MOST_DECISIONS });
        }
        let id = DecisionId::fresh(|taken| self.decisions.iter().any(|one| &one.id == taken)).ok_or(Fault::NoId)?;
        self.decisions.push(Decision {
            id: id.clone(),
            owner: at.assistant().clone(),
            project: at.project().clone(),
            reach: Reach::Project,
            text,
            state,
            proposer,
            required: false,
            source,
            made: now,
            changed: now,
            revision: 1,
            before: Vec::new(),
            other: Map::new(),
        });
        self.dirty = true;
        Ok(id)
    }

    /// The decision `id` for a change that the caller made from a view of it at revision `seen`: it has to be there, be of the assistant and the Project of `at`, and not changed since that view.
    fn open_for(&mut self, at: &Anchor, id: &DecisionId, seen: u64) -> Result<&mut Decision, Fault> {
        let one = self.decisions.iter_mut().find(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if &one.owner != at.assistant() || &one.project != at.project() {
            return Err(Fault::Scope("that decision is of another assistant or another Project"));
        }
        if one.state == State::Retired {
            return Err(Fault::Scope("restore the decision in memory review first"));
        }
        if one.revision != seen {
            return Err(Fault::Stale { revision: one.revision });
        }
        Ok(one)
    }

    /// Keep identity, provenance, scope, edit history and delivery marks together.
    pub fn set_retired(&mut self, at: &Anchor, shown: &Decision, retire: bool, now: u64) -> Result<(), Fault> {
        let one = self.decisions.iter_mut().find(|item| item.id == shown.id).ok_or_else(|| Fault::Unknown(shown.id.clone()))?;
        let expected = if retire { State::Accepted } else { State::Retired };
        if one != shown || one.state != expected || &one.owner != at.assistant() || &one.project != at.project()
            || one.required || one.other.get("pinned").is_some_and(|flag| flag.as_bool() != Some(false))
            || one.revision >= u64::MAX - 1 || self.revision == u64::MAX
        {
            return Err(Fault::Stale { revision: one.revision });
        }
        one.state = if retire { State::Retired } else { State::Accepted };
        one.revision += 1;
        one.changed = now;
        self.dirty = true;
        Ok(())
    }

    /// Says yes to a proposal, as it was seen at revision `seen`. A decision that was said yes to already stays as it is.
    pub fn accept(&mut self, at: &Anchor, id: &DecisionId, seen: u64, now: u64) -> Result<(), Fault> {
        let one = self.open_for(at, id, seen)?;
        if one.state == State::Accepted {
            return Ok(());
        }
        one.state = State::Accepted;
        one.revision += 1;
        one.changed = now;
        self.dirty = true;
        Ok(())
    }

    /// Says that a decision is a rule that must be kept, or that it is a note again, as it was seen at revision `seen`. A hand-off tells a rule whatever the person leaves out of it. The words and the reach
    /// are not touched, and `undo` does not take this back: it is a change of its own.
    pub fn require(&mut self, at: &Anchor, id: &DecisionId, seen: u64, required: bool, now: u64) -> Result<(), Fault> {
        let one = self.open_for(at, id, seen)?;
        if one.required == required {
            return Ok(());
        }
        one.required = required;
        one.revision += 1;
        one.changed = now;
        self.dirty = true;
        Ok(())
    }

    /// A pin protects an accepted decision from retirement without changing its delivery scope.
    pub fn set_pinned(&mut self, at: &Anchor, id: &DecisionId, seen: u64, pinned: bool, now: u64) -> Result<(), Fault> {
        let one = self.open_for(at, id, seen)?;
        if !one.is_accepted() || one.other.get("pinned").is_some_and(|flag| !flag.is_boolean()) {
            return Err(Fault::Stale { revision: one.revision });
        }
        if one.other.get("pinned").and_then(Value::as_bool).unwrap_or(false) == pinned { return Ok(()) }
        if one.revision >= u64::MAX - 1 { return Err(Fault::TooBig) }
        if pinned {
            one.other.insert("pinned".into(), Value::Bool(true));
        } else {
            one.other.remove("pinned");
        }
        one.revision += 1;
        one.changed = now;
        self.dirty = true;
        Ok(())
    }

    fn check_distinct(&self, at: &Anchor, id: &DecisionId, text: &str) -> Result<(), Fault> {
        let key = words::key(text);
        if self.decisions.iter().any(|other| &other.id != id && &other.owner == at.assistant() && &other.project == at.project() && words::key(&other.text) == key) {
            return Err(Fault::Text("another decision says that already".to_string()));
        }
        Ok(())
    }

    /// Puts other words in the place of a decision's, as it was seen at revision `seen`. The words that were are kept to take the change back (`undo`), the newest `MOST_EARLIER` of them. The words of
    /// another decision of the same assistant in the same Project are refused: they would be one decision written twice.
    pub fn edit(&mut self, at: &Anchor, id: &DecisionId, seen: u64, words: &str, now: u64) -> Result<(), Fault> {
        let text = words::clean(words)?;
        self.check_distinct(at, id, &text)?;
        let one = self.open_for(at, id, seen)?;
        if one.text == text {
            return Ok(());
        }
        keep_earlier(one, now);
        one.text = text;
        one.revision += 1;
        one.changed = now;
        self.dirty = true;
        Ok(())
    }

    /// Makes the work that a decision is for narrower, as it was seen at revision `seen`: from all of the assistant's work in the Project to one agent's. A decision is never made wider: for more the words
    /// are written again.
    pub fn narrow(&mut self, at: &Anchor, id: &DecisionId, seen: u64, to: Reach, now: u64) -> Result<(), Fault> {
        let to = words::clean_reach(to)?;
        let one = self.open_for(at, id, seen)?;
        match (&one.reach, &to) {
            (now_is, to) if now_is == to => return Ok(()),
            (Reach::Project, Reach::Agent { .. }) => {}
            _ => return Err(Fault::Wider),
        }
        keep_earlier(one, now);
        one.reach = to;
        one.revision += 1;
        one.changed = now;
        self.dirty = true;
        Ok(())
    }

    /// Takes the newest change of the words or of the reach back, as it was seen at revision `seen`.
    pub fn undo(&mut self, at: &Anchor, id: &DecisionId, seen: u64, now: u64) -> Result<(), Fault> {
        let one = self.open_for(at, id, seen)?;
        let previous = one.before.first().ok_or_else(|| Fault::Text("there is no change to take back".to_string()))?;
        // Old files can contain history from before validation. Never
        // restore a different spelling or silently widen malformed scope.
        if words::clean(&previous.text)? != previous.text || words::clean_reach(previous.reach.clone())? != previous.reach {
            return Err(Fault::Text("the earlier decision cannot be restored as saved".into()));
        }
        if previous.text != one.text {
            let text = previous.text.clone();
            self.check_distinct(at, id, &text)?;
        }
        let one = self.open_for(at, id, seen)?;
        let Earlier { text, reach, .. } = one.before.remove(0);
        one.text = text;
        one.reach = reach;
        one.revision += 1;
        one.changed = now;
        self.dirty = true;
        Ok(())
    }

    /// Takes a decision away, as it was seen at revision `seen`: it is given to no new work, and nothing of it is kept, the marks of where it was handed to included. It does not need the assistant to be
    /// in use or the Project to be allowed: what cannot be reached can still be removed.
    pub fn remove(&mut self, id: &DecisionId, seen: u64) -> Result<Removed, Fault> {
        let place = self.decisions.iter().position(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        if self.decisions[place].revision != seen {
            return Err(Fault::Stale { revision: self.decisions[place].revision });
        }
        let given = self.given_count(id);
        let gone = self.decisions.remove(place);
        self.suppress(&gone);
        self.marks.retain(|mark| mark.decision != gone.id);
        self.dirty = true;
        Ok(Removed { was: gone.state, given })
    }

    /// Removes every decision of `assistant` for `project`, and says how many went.
    pub fn clear(&mut self, assistant: &AssistantId, project: &ProjectId) -> usize {
        for row in self.of(assistant, project).cloned().collect::<Vec<_>>() {
            self.suppress(&row);
        }
        self.drop_where(|one| &one.owner == assistant && &one.project == project)
    }

    /// Removes every decision of `assistant`, for the day it is let go of, and says how many went.
    pub fn let_go_of(&mut self, assistant: &AssistantId) -> usize {
        self.drop_where(|one| &one.owner == assistant)
    }

    /// Removes every decision of an assistant that no one has any more, and says how many went: what an assistant remembers goes with it.
    pub fn drop_unowned(&mut self, assistants: &Snapshot) -> usize {
        self.drop_where(|one| assistants.get(&one.owner).is_none())
    }

    fn drop_where(&mut self, gone: impl Fn(&Decision) -> bool) -> usize {
        let before = self.decisions.len();
        let ids: Vec<DecisionId> = self.decisions.iter().filter(|one| gone(one)).map(|one| one.id.clone()).collect();
        if ids.is_empty() {
            return 0;
        }
        self.decisions.retain(|one| !ids.contains(&one.id));
        self.marks.retain(|mark| !ids.contains(&mark.decision));
        self.dirty = true;
        before - self.decisions.len()
    }

    /// How a decision stands with the assistants as they are now.
    pub fn standing_of(&self, assistants: &Snapshot, one: &Decision) -> Standing {
        standing(assistants, &one.owner, &one.project)
    }

    /// Records that decisions were handed to an agent as what the key `key` is for, so that a conversation that is gone back to is not told the same words again. A decision at a revision that was
    /// recorded for the key stays as it was; the newest `MOST_MARKS` marks are kept.
    pub(super) fn mark_given(&mut self, key: &str, agent: &str, items: &[(DecisionId, u64)], now: u64) {
        for (decision, revision) in items {
            if self.marks.iter().any(|mark| &mark.decision == decision && mark.revision == *revision && mark.key == key) {
                continue;
            }
            self.marks.push(Mark { decision: decision.clone(), revision: *revision, key: key.to_string(), agent: agent.to_string(), at: now });
            self.dirty = true;
        }
        let over = self.marks.len().saturating_sub(MOST_MARKS);
        if over > 0 {
            self.marks.drain(..over);
            self.dirty = true;
        }
    }

    /// Whether `decision` at `revision` was handed to the conversation or task `key`.
    pub(super) fn was_given(&self, key: &str, decision: &DecisionId, revision: u64) -> bool {
        self.marks.iter().any(|mark| &mark.decision == decision && mark.revision == revision && mark.key == key)
    }
}

/// Keeps how the decision was, to take a change back: the newest first, no more than `MOST_EARLIER`.
fn keep_earlier(one: &mut Decision, now: u64) {
    // Correcting a legacy credential must not copy it into undo history.
    if words::sensitive(&one.text) {
        return;
    }
    one.before.insert(0, Earlier { text: one.text.clone(), reach: one.reach.clone(), at: now });
    one.before.truncate(MOST_EARLIER);
}

#[cfg(test)]
mod pin_tests {
    use super::*;
    use crate::assistant_memory::fixtures::{memory_at, people, place};

    #[test]
    fn pins_survive_reload_and_edits_and_guard_retirement_independently_of_required() {
        let world = people();
        let at = world.anchor(&world.mira, &world.app);
        let memory = memory_at(&place("pins"));
        let id = memory.change(|book, now| book.save(&at, "Use small patches", None, now)).unwrap();
        let read = || memory.read().get(&id).unwrap().clone();
        let original = read();
        memory.change(|book, now| book.set_pinned(&at, &id, original.revision, true, now)).unwrap();
        let pinned = read();
        assert_eq!(pinned.revision, original.revision + 1);
        assert!(matches!(memory.change(|book, now| book.set_pinned(&at, &id, original.revision, false, now)), Err(Fault::Stale { .. })));
        memory.change(|book, now| book.edit(&at, &id, pinned.revision, "Use small commits", now)).unwrap();
        let edited = read();
        assert_eq!(edited.other.get("pinned"), Some(&Value::Bool(true)));
        assert!(!edited.required && edited.reach == original.reach);
        assert!(memory.change(|book, now| book.set_retired(&at, &edited, true, now)).is_err());
        memory.change(|book, now| book.set_pinned(&at, &id, edited.revision, false, now)).unwrap();
        let unpinned = read();
        assert!(!unpinned.other.contains_key("pinned"));
        memory.change(|book, now| book.set_retired(&at, &unpinned, true, now)).unwrap();
        assert_eq!(read().state, State::Retired);
    }
}
