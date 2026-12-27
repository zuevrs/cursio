//! The owner of the door that the tasks ask: does a yes cover this task, as it stands now?
//!
//! `Covering` is put in the dispatcher's place of `NoGrants` (`Dispatcher::granting`). It answers for exactly one task: the yes that was made for its id, which has to be given, not out of time, not
//! taken back, and bound to what the task is bound to; and the assistant has to be what it was when the yes was given. It looks at the file every time and keeps nothing. It never says yes for
//! anyone: a yes is made by a person (`Handoffs::approve`) or by a rule that a person made, and never by being asked about.
//!
//! The yes is used by the guarded start (`guard`), in the same write that checks it. Asking here is read only and may be done any number of times.

use super::id::GrantId;
use super::ledger::Grants;
use super::refusal::Refused;
use super::rule;
use crate::assistant_tasks::ports::{Authority, Verdict};
use crate::assistant_tasks::record::Operation;
use crate::assistants::store::Store as People;

pub struct Covering<'a> {
    pub grants: &'a Grants,
    pub people: &'a People,
}

impl Covering<'_> {
    /// The yes that covers `task`, or why none does.
    pub fn verdict(&self, task: &Operation) -> Result<GrantId, Refused> {
        let book = self.grants.read();
        if let Some(refused) = super::file::forbids_writing(book.found()) {
            return Err(refused);
        }
        let grant = book.grant_for(&task.id)?;
        let now = self.grants.now();
        grant.covers(task, now)?;
        if task.child.is_none() {
            super::guard::reviewed(grant, task)?;
        }
        let people = self.people.read();
        if task.child.is_none() {
            rule::reserved(&book, &people, grant, now).map_err(Refused::Ended)?;
        }
        if rule::held_since(&people, &grant.owner, &grant.project, &grant.standing, task.made).is_err() {
            return Err(Refused::Standing);
        }
        Ok(grant.id.clone())
    }
}

impl Authority for Covering<'_> {
    fn check(&self, task: &Operation) -> Verdict {
        match self.verdict(task) {
            Ok(id) => Verdict::Covered { grant: id.to_string() },
            Err(refused) => Verdict::Refused(refused.to_string()),
        }
    }
}
