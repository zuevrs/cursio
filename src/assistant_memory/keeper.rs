//! What a hand-off tells the next agent of what was decided for the work: the decisions of a Project's own assistant, as `handoff::recall` asks for them.
//!
//! A hand-off asks one read-only question, which records apply to this Project, and it keeps nothing of its own. This answers it from the decisions that are kept already (`store`), so that there is
//! one file of what a person decided and not a second one for hand-offs. Every call reads the decisions and the assistants again, so a decision that was changed, taken back or removed a moment ago
//! is what the next hand-off sees.
//!
//! - WHOSE: the assistant that is this Project's own and in use. A Project that has none, or two, says nothing: a hand-off does not say which assistant it is for, and one assistant's decisions are never
//!   told in another's place. The personal assistant's are not told to a Project that it is allowed in, for being allowed there is not being asked.
//! - WHICH: only what a person said yes to (a proposal is inert), and only what is for all of the assistant's work in the Project: a decision narrowed to one agent is left out, because a hand-off
//!   says the account of the agent that takes the work and not which agent it is.
//! - HOW MANY: at most `MOST_RECORDS`, rules first and then the ones changed last, and none that `recall` would refuse (empty, or longer than `MOST_LETTERS` once its words are made one line): one such
//!   record would stop every hand-off, so it is left out here instead of being cut. A decision is not written that way (`words::clean` asks `recall::fits`), so only a file from elsewhere has one.
//! - HOW IT BINDS: a decision that a person marked as a rule is a `Constraint` and the others are `Memory`. The number of its revision is the one that the decision has, so a changed decision is another
//!   revision to a card that was made from the old one.
//! - WHERE IT CAME FROM: told as the agent, the Thread's id and its name, and the link is `Stale` always: a passage of a Thread is found by what it said, which the number of a message that is kept here
//!   is not, so no link is offered from a hand-off. The card of the assistant is where that number takes a person back.
//!
//! Where the assistant is gone, put away, or no longer allowed in the Project, nothing is told and nothing is removed: the decisions wait for the assistant to be back.
//!
//! Where the decisions cannot be read (a newer Cursio saved them, or the file is held) and the Project has an assistant of its own, or the assistants cannot while something is kept for the Project, it
//! is not known what must be kept: the keeper says why instead of an empty list, and the hand-off is stopped (`Picked::unread`), where an empty list would let a rule that was written down go untold
//! without a word. A Project that has no assistant of its own has nothing written down for it to lose, and a file that cannot be read stops no hand-off there.

use super::record::{Decision, Reach as Narrowed};
use super::scope::{Standing, standing};
use super::store::Memory;
use crate::assistants::record::Scope;
use crate::assistants::store::Store;
use crate::handoff::recall::{self, Ask, Keeper, Kind, Link, Origin, Record, Spot, Unread, MOST_RECORDS};
use std::collections::BTreeSet;

/// The decisions of the Project's own assistant, asked for by a hand-off.
#[derive(Clone, Debug)]
pub struct Decided {
    memory: Memory,
    assistants: Store,
}

impl Decided {
    /// The decisions in `memory`, for the assistants in `assistants`.
    pub fn new(memory: Memory, assistants: Store) -> Decided {
        Decided { memory, assistants }
    }

    /// The decisions of this person on this computer.
    pub fn here() -> Decided {
        Decided::new(Memory::here(), Store::here())
    }
}

impl Keeper for Decided {
    fn read(&self, ask: &Ask) -> Result<Vec<Record>, Unread> {
        // A Project that is not known is never guessed: nothing of a Project applies.
        let Some(project) = ask.project.as_ref() else { return Ok(Vec::new()) };
        let assistants = self.assistants.read();
        // A file that cannot be read is not an empty one: what it holds may be a rule, so the hand-off says so and stops, and does not go on as if nothing were kept. Which assistant is the Project's
        // own cannot be told from the assistants, so it matters only if something was said yes to for the Project, and that the decisions say.
        if let Some(fault) = assistants.found().forbids_writing() {
            let book = self.memory.read();
            if let Some(unreadable) = book.found().forbids_writing() {
                return Err(Unread { why: unreadable.to_string() });
            }
            return if book.all().iter().any(|one| &one.project == project && one.is_accepted()) { Err(Unread { why: fault.to_string() }) } else { Ok(Vec::new()) };
        }
        let mut own = assistants.active().filter(|one| matches!(&one.scope, Scope::Project { project: owned } if owned == project));
        let (Some(owner), None) = (own.next(), own.next()) else { return Ok(Vec::new()) };
        let owner = owner.id.clone();
        if standing(&assistants, &owner, project) != Standing::Live {
            return Ok(Vec::new());
        }
        let book = self.memory.read();
        if let Some(fault) = book.found().forbids_writing() {
            return Err(Unread { why: fault.to_string() });
        }
        let mut mine: Vec<&Decision> = book.of(&owner, project).filter(|one| one.is_accepted() && one.reach == Narrowed::Project).collect();
        mine.sort_by(|a, b| b.required.cmp(&a.required).then_with(|| b.changed.cmp(&a.changed)).then_with(|| b.made.cmp(&a.made)).then_with(|| a.id.cmp(&b.id)));
        let nothing_left_out = BTreeSet::new();
        let records: Vec<Record> = mine
            .into_iter()
            .map(|one| record_of(one, ask))
            .filter(|record| recall::pick(Ok(vec![record.clone()]), ask, &nothing_left_out).unread().is_none())
            .take(MOST_RECORDS)
            .collect();
        Ok(records)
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
