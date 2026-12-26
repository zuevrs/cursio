//! What a hand-off tells the next agent of what was decided for the work: the decisions of a Project's own assistant, as `handoff::recall` asks for them.
//!
//! A hand-off asks one read-only question, which records apply to this Project, and it keeps nothing of its own. This answers it from the decisions that are kept already (`store`), so that there is
//! one file of what a person decided and not a second one for hand-offs. Every call reads the decisions and the assistants again, so a decision that was changed, taken back or removed a moment ago
//! is what the next hand-off sees.
//!
//! - WHOSE: the assistant that is this Project's own and in use. Where the Project has two or more of its own, the hand-off says which Thread its work comes from (`Ask::thread`) and the words are those of the
//!   assistant that has that conversation in a binding in use, its rules and its notes and nothing of another's: one assistant's decisions are never told in another's place, and each one's rules bind the work
//!   that is its own. Work that is not the work of just one of them (an ordinary Thread, one of another assistant's, one that has not said its conversation yet, or one that two of them both claim) is told the
//!   words of none, and where an assistant that is in use kept something that a hand-off tells, that would leave a rule or a note untold, so the keeper says why instead of an empty list and the hand-off is
//!   stopped, as it is for a file that cannot be read. A Project that has none says nothing. The personal assistant's are not told to a Project that it is allowed in, for being allowed there is not being asked.
//! - HOW MUCH: what the assistant's own decisions reach (the Project, and all of its work), what it may use now (in use and allowed in the Project, `scope::standing`) and what the hand-off asks for (this
//!   Project and this account, `recall::pick`) at once, and nothing that any of them leaves out. What the assistant is for (its role) is said with whose the words are, and widens nothing.
//! - WHICH: only what a person said yes to (a proposal is inert), and only what is for all of the assistant's work in the Project: a decision narrowed to one agent is left out, because a hand-off
//!   says the account of the agent that takes the work and not which agent it is.
//! - HOW MANY: at most `MOST_RECORDS`, rules first and then the ones changed last, and none that `recall` would refuse (empty, or longer than `MOST_LETTERS` once its words are made one line): one such
//!   optional record is left out. A hand-off cannot take only some of the rules. A decision is not written that way (`words::clean` asks `recall::fits`), so only a file from elsewhere has one.
//! - HOW IT BINDS: a decision that a person marked as a rule is a `Constraint` and the others are `Memory`. The number of its revision is the one that the decision has, so a changed decision is another
//!   revision to a card that was made from the old one.
//! - WHERE IT CAME FROM: told as the agent, the Thread's id and its name, and the link is `Stale` always: a passage of a Thread is found by what it said, which the number of a message that is kept here
//!   is not, so no link is offered from a hand-off. The card of the assistant is where that number takes a person back.
//!
//! Where the assistant is gone, put away, or no longer allowed in the Project, nothing is told and nothing is removed: the decisions wait for the assistant to be back.
//!
//! A task that an assistant hands to another agent is a different asking (`Keeper::read_of`): nothing is told of it without a person's choice, so the keeper only says what the NAMED assistant may offer
//! for one task, its own decisions for the Project and never another assistant's, and what the person chooses goes along with that one task and no other (`assistant_grants::packet`).
//!
//! Where the decisions cannot be read (a newer Cursio saved them, or the file is held) and the Project has an assistant of its own, or the assistants cannot while something is kept for the Project, it
//! is not known what must be kept: the keeper says why instead of an empty list, and the hand-off is stopped (`Picked::unread`), where an empty list would let a rule that was written down go untold
//! without a word. A Project that has no assistant of its own has nothing written down for it to lose, and a file that cannot be read stops no hand-off there.

#[cfg(test)]
mod isolation;

use super::book::Book;
use super::record::{Decision, Reach as Narrowed};
use super::scope::{Standing, standing};
use super::store::Memory;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::{Assistant, Scope};
use crate::assistants::snapshot::Snapshot;
use crate::assistants::store::Store;
use crate::handoff::recall::{self, Ask, Helper, Keeper, Kind, Link, Origin, Record, Spot, Unread, MOST_RECORDS};
use std::collections::BTreeSet;

/// The decisions of the Project's own assistant, asked for by a hand-off.
#[derive(Clone, Debug)]
pub struct Decided {
    memory: Memory,
    assistants: Store,
}

/// What a hand-off is told: the records, and the assistant that they were bound to where the Project has more than one of its own.
type Told = (Vec<Record>, Option<Helper>);

impl Decided {
    /// The decisions in `memory`, for the assistants in `assistants`.
    pub fn new(memory: Memory, assistants: Store) -> Decided {
        Decided { memory, assistants }
    }

    /// The decisions of this person on this computer.
    pub fn here() -> Decided {
        Decided::new(Memory::here(), Store::here())
    }

    /// What a hand-off for `ask` is told now, from the files as they are now.
    fn told(&self, ask: &Ask) -> Result<Told, Unread> {
        // A Project that is not known is never guessed: nothing of a Project applies.
        let Some(project) = ask.project.as_ref() else { return Ok((Vec::new(), None)) };
        let assistants = self.assistants.read();
        // A file that cannot be read is not an empty one: what it holds may be a rule, so the hand-off says so and stops, and does not go on as if nothing were kept. Which assistant is the Project's
        // own cannot be told from the assistants, so it matters only if something was said yes to for the Project, and that the decisions say.
        if let Some(fault) = assistants.found().forbids_writing() {
            let book = self.memory.read();
            if let Some(unreadable) = book.found().forbids_writing() {
                return Err(Unread { why: unreadable.to_string() });
            }
            return if book.all().iter().any(|one| &one.project == project && one.is_accepted()) { Err(Unread { why: fault.to_string() }) } else { Ok((Vec::new(), None)) };
        }
        let own: Vec<&Assistant> = assistants.active().filter(|one| matches!(&one.scope, Scope::Project { project: owned } if owned == project)).collect();
        // A known Thread belonging to a personal assistant, another Project
        // or a retired binding must not fall through to the sole Project owner.
        if let Some(thread) = ask.thread.as_deref() {
            let foreign = assistants.all().iter().any(|assistant| {
                assistant.bindings.iter().any(|binding| {
                    binding.conversation.as_deref() == Some(thread)
                        && (!binding.is_active() || &binding.project != project || !own.iter().any(|one| one.id == assistant.id))
                })
            });
            if foreign && !own.is_empty() {
                return self.of_no_one_alone(&assistants, &own, project);
            }
        }
        // One assistant of its own is the whole memory of the Project, whatever Thread asks. With more than one, the words are those of the assistant whose Thread the work comes from, found by the
        // conversation that the Thread says, in the bindings that are in use now, and never by a guess.
        let (owner, helper) = match own.as_slice() {
            [] => return Ok((Vec::new(), None)),
            [only] => (*only, None),
            several => match tied_to(several, project, ask.thread.as_deref()) {
                Some(one) => (one, Some(Helper { name: one.name.clone(), role: one.role.trim().to_string() })),
                None => return self.of_no_one_alone(&assistants, several, project),
            },
        };
        let owner = owner.id.clone();
        // An assistant that may not work in the Project any more tells nothing, and the card does not say that nothing was written down for it: what it wrote waits for it to be back.
        if standing(&assistants, &owner, project) != Standing::Live {
            return Ok((Vec::new(), None));
        }
        let book = self.memory.read();
        if let Some(fault) = book.found().forbids_writing() {
            return Err(Unread { why: fault.to_string() });
        }
        Ok((applying(&book, &owner, project, ask, false)?, helper))
    }

    /// What `owner` may hand over with one task that it gives to another agent, from the files as they are now: its own decisions for the Project of `ask`, whatever other assistants the Project has, and
    /// none of theirs. It is `told` for a named assistant, asked for what a person may CHOOSE from and not for what is told without asking: only what a person said yes to, and only what reaches all
    /// of the assistant's work in the Project, as there; the same ones that a hand-off tells, rules first, at most `MOST_RECORDS`. A decision whose words the redactor would change (a key, a token, a login
    /// in an address) is not offered at all, for it would not go along as it was written. An assistant that is gone, put away or not allowed in the Project offers none, and what it wrote waits for it to
    /// be back. Where the assistants or the decisions cannot be read the answer says why, and nothing is guessed. `ask.thread` and `ask.account` say nothing here.
    fn told_of(&self, owner: &AssistantId, ask: &Ask) -> Result<Vec<Record>, Unread> {
        let Some(project) = ask.project.as_ref() else { return Ok(Vec::new()) };
        let assistants = self.assistants.read();
        if let Some(fault) = assistants.found().forbids_writing() {
            return Err(Unread { why: fault.to_string() });
        }
        if standing(&assistants, owner, project) != Standing::Live {
            return Ok(Vec::new());
        }
        let book = self.memory.read();
        if let Some(fault) = book.found().forbids_writing() {
            return Err(Unread { why: fault.to_string() });
        }
        applying(&book, owner, project, ask, true)
    }

    /// Work that is not the work of just one of the assistants that the Project has of its own: none of their words is told, for one assistant's are never told in another's place. Where one that is in use
    /// kept something that a hand-off tells, a rule or a note would go untold, so that is said and the hand-off is stopped; where nothing was kept it is a hand-off that was never told anything, and it goes on
    /// as it always did.
    fn of_no_one_alone(&self, assistants: &Snapshot, several: &[&Assistant], project: &ProjectId) -> Result<Told, Unread> {
        let book = self.memory.read();
        if let Some(fault) = book.found().forbids_writing() {
            return Err(Unread { why: fault.to_string() });
        }
        let kept = several
            .iter()
            .filter(|one| standing(assistants, &one.id, project) == Standing::Live)
            .any(|one| book.of(&one.id, project).any(|decision| decision.is_accepted() && decision.reach == Narrowed::Project));
        if !kept {
            return Ok((Vec::new(), None));
        }
        Err(Unread {
            why: format!(
                "this Project has {} assistants of its own and decisions are kept for them, and it is not known which of them this work is for: hand it off from the Thread of that assistant, or put the others away",
                several.len()
            ),
        })
    }
}

impl Keeper for Decided {
    fn read(&self, ask: &Ask) -> Result<Vec<Record>, Unread> {
        self.told(ask).map(|(records, _)| records)
    }

    fn read_whose(&self, ask: &Ask) -> (Result<Vec<Record>, Unread>, Option<Helper>) {
        match self.told(ask) {
            Ok((records, helper)) => (Ok(records), helper),
            Err(unread) => (Err(unread), None),
        }
    }

    fn read_of(&self, owner: &AssistantId, ask: &Ask) -> Result<Vec<Record>, Unread> {
        self.told_of(owner, ask)
    }
}

/// The decisions of `owner` in `project` that a hand-off may carry, as it reads them: only what was said yes to and reaches all of the assistant's work in the Project, rules first and then the ones
/// changed last, none that `recall` would refuse (empty, or longer than `MOST_LETTERS` on one line), at most `MOST_RECORDS`. With `unredacted` a decision whose words the redactor would change is left
/// out too, so that what a person is offered to hand over is exactly what would go.
fn applying(book: &Book, owner: &AssistantId, project: &ProjectId, ask: &Ask, unredacted: bool) -> Result<Vec<Record>, Unread> {
    let mut mine: Vec<&Decision> = book.of(owner, project).filter(|one| one.is_accepted() && one.reach == Narrowed::Project).collect();
    mine.sort_by(|a, b| b.required.cmp(&a.required).then_with(|| b.changed.cmp(&a.changed)).then_with(|| b.made.cmp(&a.made)).then_with(|| a.id.cmp(&b.id)));
    let nothing_left_out = BTreeSet::new();
    let required = mine.iter().filter(|one| one.required).count();
    let offered: Vec<Record> = mine.into_iter()
        .filter(|one| !unredacted || crate::report::redact(&one.text) == one.text)
        .map(|one| record_of(one, ask))
        .filter(|record| recall::pick(Ok(vec![record.clone()]), ask, &nothing_left_out).unread().is_none())
        .take(MOST_RECORDS)
        .collect();
    if required > MOST_RECORDS {
        return Err(Unread { why: format!("{required} rules apply and at most {MOST_RECORDS} can go along") });
    }
    if offered.iter().filter(|record| record.kind == Kind::Constraint).count() != required {
        return Err(Unread { why: "a required rule cannot be included in full".to_string() });
    }
    Ok(offered)
}

/// The one of `several` that has the conversation `thread` of `project` in a binding in use: whose Thread that is. None where none has it (an ordinary Thread, one of another assistant's, or one that has not said
/// its conversation yet) and where more than one has it (the store gives a conversation to one binding of an agent, but another agent may use the same id): whose it is cannot be told, and none is guessed.
fn tied_to<'a>(several: &[&'a Assistant], project: &ProjectId, thread: Option<&str>) -> Option<&'a Assistant> {
    let thread = thread?;
    let mut tied = several.iter().copied().filter(|one| one.bindings.iter().any(|binding| binding.is_active() && &binding.project == project && binding.conversation.as_deref() == Some(thread)));
    match (tied.next(), tied.next()) {
        (Some(one), None) => Some(one),
        _ => None,
    }
}

/// One decision as a hand-off reads it.
fn record_of(one: &Decision, ask: &Ask) -> Record {
    let origin = one.source.as_ref().map(|source| Origin {
        agent: source.agent.clone(),
        session: source.thread.clone(),
        title: source.title.clone(),
        spot: Spot { marks: Vec::new(), nth: 0, of: 0, before: 0 },
        link: Link::Stale,
    });
    Record {
        id: one.id.as_str().to_string(),
        revision: one.revision,
        kind: if one.required { Kind::Constraint } else { Kind::Memory },
        text: one.text.clone(),
        reach: recall::Reach { project: ask.project.clone(), account: None },
        origin,
    }
}
