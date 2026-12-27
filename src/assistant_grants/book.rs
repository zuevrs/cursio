//! The yes's and the rules of one read of the file, in memory: what to ask of them, and the changes that are made to a copy before it is written back.
//!
//! A `Book` is the view of one moment. Whoever changes it does it through `Grants::change`, which reads the file again under the turn to change it, makes the change to the newest copy and
//! writes it whole, so two changes at one moment are made one after the other and neither is lost. Nothing here touches a disk, so every rule of what a yes allows is tested on data alone.
//!
//! A yes is for ONE task (its id, and what the task is bound to), is given to ONE preview (its digest), and is used ONCE: `begin` takes it from `Given` to `Starting` in the same write that
//! checks it, so of two starts at one moment only one gets it. What a start came to is `finish`: the Thread is there, nothing was started for certain (the yes is good for another try that a
//! person asks for), or it cannot be told (nothing more is started under it).

use super::file::{Doc, Loaded};
use super::id::{GrantId, RuleId};
use super::packet::Preview;
use super::record::{By, Entry, Event, GRANT_LIFE, Grant, RULE_LIFE_MOST, RULE_USES_MOST, Rule, RuleState, State, Why};
use super::refusal::Refused;
use super::scope::{Class, Material};
use crate::assistant_tasks::file::Found;
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::{Access, Executor, Operation};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use serde_json::{Map, Value};

/// The most yes's in the file, ended ones too. A new one lets go of the oldest that ended, or whose task is settled.
pub const MOST_GRANTS: usize = 120;
/// The most rules that are in use at once.
pub const MOST_RULES: usize = 24;
/// The most lines of the log: the newest.
pub const MOST_LOG: usize = 400;
/// The most rows that could not be read that are kept as they were found.
pub const MOST_UNREAD: usize = 32;

/// What is known when a task is offered for a yes.
#[derive(Clone, Debug)]
pub struct Offering {
    pub operation: OperationId,
    pub owner: AssistantId,
    pub project: ProjectId,
    pub host: String,
    pub account: String,
    pub executor: Executor,
    pub access: Access,
    pub class: Class,
    /// `Operation::digest` of the task that was written down.
    pub task: String,
    /// What the assistant is now (`rule::standing`).
    pub standing: String,
    pub preview: Preview,
}

/// What an offer came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub id: GrantId,
    /// False where this very preview was offered for this task already: the same yes is answered again and nothing is added.
    pub fresh: bool,
}

/// What a yes came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approved {
    pub id: GrantId,
    /// False where the same yes had been given to the same preview already: nothing is changed.
    pub fresh: bool,
}

/// What a start under a yes came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finished {
    /// The Thread is there.
    Started { native: String },
    /// Nothing was started, for certain.
    Nothing,
    /// It cannot be told.
    Unknown,
}

/// How long and how often a rule may be used, as a person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub uses: u32,
    pub seconds: u64,
}

/// The yes's and rules of one read of the file.
#[derive(Clone, Debug)]
pub struct Book {
    pub(super) grants: Vec<Grant>,
    pub(super) rules: Vec<Rule>,
    pub(super) log: Vec<Entry>,
    pub(super) unread: Vec<Value>,
    pub(super) other: Map<String, Value>,
    pub(super) revision: u64,
    pub(super) found: Found,
    /// Whether a change was made to it: a change that finds everything as it should be writes nothing.
    pub(super) dirty: bool,
}

impl Book {
    /// The book that a read of the file holds. A row that cannot be read is not lost: it is kept as it was and written back with the others.
    pub fn from_loaded(loaded: Loaded) -> Book {
        let Loaded { doc, found } = loaded;
        let Doc { revision, grants: grant_rows, rules: rule_rows, log: log_rows, unread, other, .. } = doc;
        let mut unread = unread;
        let mut grants: Vec<Grant> = Vec::with_capacity(grant_rows.len());
        for row in grant_rows {
            match serde_json::from_value::<Grant>(row.clone()) {
                Ok(one) if !grants.iter().any(|have| have.id == one.id) => grants.push(one),
                _ => unread.push(row),
            }
        }
        let mut rules: Vec<Rule> = Vec::with_capacity(rule_rows.len());
        for row in rule_rows {
            match serde_json::from_value::<Rule>(row.clone()) {
                Ok(one) if !rules.iter().any(|have| have.id == one.id) => rules.push(one),
                _ => unread.push(row),
            }
        }
        let mut log = Vec::with_capacity(log_rows.len());
        for row in log_rows {
            match serde_json::from_value::<Entry>(row.clone()) {
                Ok(one) => log.push(one),
                Err(_) => unread.push(row),
            }
        }
        let over = unread.len().saturating_sub(MOST_UNREAD);
        unread.drain(..over);
        Book { grants, rules, log, unread, other, revision, found, dirty: false }
    }

    /// The file as it is to be written.
    pub(super) fn to_doc(&self, revision: u64) -> Result<Doc, Refused> {
        let rows = |values: Result<Vec<Value>, serde_json::Error>| values.map_err(|error| Refused::Disk(error.to_string()));
        Ok(Doc {
            version: super::file::VERSION,
            revision,
            grants: rows(self.grants.iter().map(serde_json::to_value).collect())?,
            rules: rows(self.rules.iter().map(serde_json::to_value).collect())?,
            log: rows(self.log.iter().map(serde_json::to_value).collect())?,
            unread: self.unread.clone(),
            other: self.other.clone(),
        })
    }

    pub fn found(&self) -> &Found {
        &self.found
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Rows that nothing was made of, as they were found.
    pub fn unread(&self) -> &[Value] {
        &self.unread
    }

    /// Every yes, in the order they were made.
    pub fn grants(&self) -> &[Grant] {
        &self.grants
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The log, oldest first.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn log(&self) -> &[Entry] {
        &self.log
    }

    pub fn grant(&self, id: &GrantId) -> Option<&Grant> {
        self.grants.iter().find(|one| &one.id == id)
    }

    pub fn rule(&self, id: &RuleId) -> Option<&Rule> {
        self.rules.iter().find(|one| &one.id == id)
    }

    /// The yes of this task that can still be used or looked at as one, where there is one.
    pub fn live_of(&self, operation: &OperationId) -> Option<&Grant> {
        self.grants.iter().rev().find(|one| &one.operation == operation && one.state.is_live())
    }

    /// The yes of this task: the live one, else the newest that ended.
    pub fn of_operation(&self, operation: &OperationId) -> Option<&Grant> {
        self.live_of(operation).or_else(|| self.grants.iter().rev().find(|one| &one.operation == operation))
    }

    /// The previews that wait for a yes, oldest first.
    #[cfg(any(test, not(feature = "gui")))]
    pub fn pending(&self) -> impl Iterator<Item = &Grant> {
        self.grants.iter().filter(|one| one.state == State::Offered)
    }

    fn note(&mut self, at: u64, event: Event, operation: Option<&OperationId>, grant: Option<&GrantId>, rule: Option<&RuleId>, code: Option<&str>) {
        self.dirty = true;
        self.log.push(Entry { at, event, operation: operation.cloned(), grant: grant.cloned(), rule: rule.cloned(), code: code.map(str::to_string) });
        let over = self.log.len().saturating_sub(MOST_LOG);
        self.log.drain(..over);
    }

    /// Writes down that something was refused, by its code only.
    pub fn note_refusal(&mut self, operation: Option<&OperationId>, grant: Option<&GrantId>, refused: &Refused, now: u64) {
        self.note(now, Event::Refused, operation, grant, None, Some(refused.code()));
    }

    fn slot_of(&self, id: &GrantId) -> Result<usize, Refused> {
        self.grants.iter().position(|one| &one.id == id).ok_or(Refused::NoGrant)
    }

    /// Where the yes of this task is, or why there is none that can be used: the newest that ended says why.
    fn slot_for(&self, operation: &OperationId) -> Result<usize, Refused> {
        if let Some(at) = self.grants.iter().rposition(|one| &one.operation == operation && one.state.is_live()) {
            return Ok(at);
        }
        match self.grants.iter().rev().find(|one| &one.operation == operation).map(|one| &one.state) {
            Some(State::Declined { .. }) => Err(Refused::Declined),
            Some(State::Revoked { why, .. }) => Err(Refused::Ended(*why)),
            Some(State::Lapsed { .. }) => Err(Refused::Lapsed),
            _ => Err(Refused::NoGrant),
        }
    }

    /// Lets the yes's and the rules that ran out go: an unused yes lapses at its time, a rule lapses at its time or is spent with its last use. Written whenever anything else is.
    pub fn sweep(&mut self, now: u64) {
        let lapsing: Vec<(GrantId, OperationId)> =
            self.grants.iter().filter(|one| matches!(one.state, State::Offered | State::Given) && one.until <= now).map(|one| (one.id.clone(), one.operation.clone())).collect();
        for (id, operation) in lapsing {
            if let Ok(at) = self.slot_of(&id) {
                self.grants[at].state = State::Lapsed { at: now };
                self.grants[at].shown = None;
                self.grants[at].changed = now;
            }
            self.note(now, Event::Lapsed, Some(&operation), Some(&id), None, None);
        }
        let ending: Vec<RuleId> = self.rules.iter().filter(|one| one.is_active() && one.until <= now).map(|one| one.id.clone()).collect();
        for id in ending {
            if let Some(one) = self.rules.iter_mut().find(|one| one.id == id) {
                one.state = RuleState::Lapsed { at: now };
            }
            self.note(now, Event::RuleEnded, None, None, Some(&id), Some("lapsed"));
        }
    }

    /// The yes of this task that can be used or said yes to, or why there is none.
    pub fn grant_for(&self, operation: &OperationId) -> Result<&Grant, Refused> {
        self.slot_for(operation).map(|at| &self.grants[at])
    }

    /// Writes down that a task was offered for a yes: the preview, bound to the task by its id and by what the task is bound to. One task has one live yes. The same preview for the same assistant
    /// again finds it. Another preview, or the same for an assistant that was changed since, takes the place of one that waits or was given and that nothing was started under: that yes is taken
    /// back (`Why::Replaced`), so that a yes to what was shown before is never a yes to what is shown now.
    pub fn offer(&mut self, offering: Offering, settled: &[OperationId], now: u64) -> Result<Offered, Refused> {
        let existing = self.live_of(&offering.operation).map(|have| (have.id.clone(), have.preview == offering.preview.digest() && have.standing == offering.standing, have.state.clone()));
        if let Some((id, same, state)) = existing {
            if same {
                return Ok(Offered { id, fresh: false });
            }
            match state {
                State::Offered | State::Given => self.revoke(&id, Why::Replaced, now)?,
                State::Uncertain { .. } => return Err(Refused::Uncertain),
                State::Starting { .. } | State::Started { .. } => return Err(Refused::Used),
                State::Declined { .. } | State::Revoked { .. } | State::Lapsed { .. } => {}
            }
        }
        if self.grants.len() >= MOST_GRANTS {
            self.make_room(settled)?;
        }
        let id = GrantId::fresh(|taken| self.grant(taken).is_some()).ok_or(Refused::NoId)?;
        let Offering { operation, owner, project, host, account, executor, access, class, task, standing, preview } = offering;
        self.note(now, Event::Offered, Some(&operation), Some(&id), None, None);
        self.grants.push(Grant {
            id: id.clone(),
            operation,
            owner,
            project,
            host,
            account,
            executor,
            access,
            class,
            actions: preview.actions(),
            material: preview.material(),
            task,
            preview: preview.digest().to_string(),
            brief: preview.brief_digest().to_string(),
            folder: preview.folder().to_owned(),
            shown: Some(preview),
            standing,
            by: None,
            state: State::Offered,
            tries: 0,
            made: now,
            changed: now,
            until: now + GRANT_LIFE,
            other: Map::new(),
        });
        Ok(Offered { id, fresh: true })
    }

    /// Lets go of the oldest yes that ended, or whose task is settled, to make room for a new one.
    fn make_room(&mut self, settled: &[OperationId]) -> Result<(), Refused> {
        let ended = self.grants.iter().position(|one| !one.state.is_live());
        let done = || self.grants.iter().position(|one| matches!(one.state, State::Started { .. }) && settled.contains(&one.operation));
        let Some(at) = ended.or_else(done) else { return Err(Refused::Full { what: "yes's", most: MOST_GRANTS }) };
        self.grants.remove(at);
        self.dirty = true;
        Ok(())
    }

    /// Says yes to the preview whose digest is `seen`, for the task `operation`. The same yes to the same preview again changes nothing; a yes to another preview than the one that is offered is
    /// refused, and so is one for an assistant that is not what it was when the preview was made.
    pub fn approve(&mut self, operation: &OperationId, seen: &str, by: By, standing: &str, now: u64) -> Result<Approved, Refused> {
        let at = self.slot_for(operation)?;
        let grant = &self.grants[at];
        match grant.state {
            State::Offered => {}
            State::Given => {
                return if grant.preview == seen { Ok(Approved { id: grant.id.clone(), fresh: false }) } else { Err(Refused::Changed("what you were shown")) };
            }
            State::Starting { .. } | State::Started { .. } => return Err(Refused::Used),
            State::Uncertain { .. } => return Err(Refused::Uncertain),
            State::Declined { .. } | State::Revoked { .. } | State::Lapsed { .. } => return Err(Refused::NoGrant),
        }
        if grant.until <= now {
            return Err(Refused::Lapsed);
        }
        if grant.preview != seen {
            return Err(Refused::Changed("what you were shown"));
        }
        if grant.standing != standing {
            return Err(Refused::Standing);
        }
        let (id, event) = (grant.id.clone(), if by == By::Person { Event::Approved } else { Event::ApprovedByRule });
        let one = &mut self.grants[at];
        one.state = State::Given;
        one.by = Some(by);
        one.changed = now;
        one.until = now + GRANT_LIFE;
        self.dirty = true;
        self.note(now, event, Some(operation), Some(&id), None, None);
        Ok(Approved { id, fresh: true })
    }

    /// Says no to a preview that waits for a yes.
    pub fn decline(&mut self, operation: &OperationId, now: u64) -> Result<(), Refused> {
        let at = match self.slot_for(operation) {
            // Saying no twice is saying it once.
            Err(Refused::Declined) => return Ok(()),
            other => other?,
        };
        match self.grants[at].state {
            State::Offered => {}
            State::Given => return Err(Refused::Changed("what is asked: a yes was given already, so it is taken back instead")),
            State::Starting { .. } | State::Started { .. } => return Err(Refused::Used),
            State::Uncertain { .. } => return Err(Refused::Uncertain),
            State::Declined { .. } | State::Revoked { .. } | State::Lapsed { .. } => return Ok(()),
        }
        let id = self.grants[at].id.clone();
        let one = &mut self.grants[at];
        one.state = State::Declined { at: now };
        one.shown = None;
        one.changed = now;
        self.dirty = true;
        self.note(now, Event::Declined, Some(operation), Some(&id), None, None);
        Ok(())
    }

    /// Takes a yes back. Nothing more is started under it, and nothing more is sent to its Thread. A Thread that works already is not reached into: stopping it is another thing. One that ended
    /// already stays as it was.
    pub fn revoke(&mut self, id: &GrantId, why: Why, now: u64) -> Result<(), Refused> {
        let at = self.slot_of(id)?;
        if !self.grants[at].state.is_live() {
            return Ok(());
        }
        let operation = self.grants[at].operation.clone();
        let one = &mut self.grants[at];
        one.state = State::Revoked { at: now, why };
        one.shown = None;
        one.changed = now;
        self.dirty = true;
        self.note(now, Event::Revoked, Some(&operation), Some(id), None, Some(why.code()));
        Ok(())
    }

    /// Takes the yes that a start is being made under, in the same write that checks it: from `Given` to `Starting`. Of two starts at one moment only one gets it.
    pub fn begin(&mut self, operation: &OperationId, key: &str, run: &str, now: u64) -> Result<GrantId, Refused> {
        let at = self.slot_for(operation)?;
        let grant = &self.grants[at];
        match grant.state {
            State::Given => {}
            State::Offered => return Err(Refused::NotYet),
            State::Starting { .. } => return Err(Refused::Starting),
            State::Started { .. } => return Err(Refused::Used),
            State::Uncertain { .. } => return Err(Refused::Uncertain),
            State::Declined { .. } | State::Revoked { .. } | State::Lapsed { .. } => return Err(Refused::NoGrant),
        }
        if grant.until <= now {
            return Err(Refused::Lapsed);
        }
        let id = grant.id.clone();
        let one = &mut self.grants[at];
        one.state = State::Starting { key: key.to_string(), run: run.to_string(), at: now };
        one.changed = now;
        self.dirty = true;
        Ok(id)
    }

    /// Writes what the start made under the try `key` came to. A yes that was taken back in the middle of the start stays taken back.
    pub fn finish(&mut self, operation: &OperationId, key: &str, how: Finished, now: u64) {
        self.finish_for(operation, key, how, now, None);
    }

    pub(super) fn finish_for(&mut self, operation: &OperationId, key: &str, how: Finished, now: u64, sent: Option<&Operation>) {
        let Some(at) = self.grants.iter().rposition(|one| &one.operation == operation && matches!(&one.state, State::Starting { key: have, .. } if have == key)) else { return };
        let id = self.grants[at].id.clone();
        let (state, event, code) = match how {
            Finished::Started { native } => (State::Started { native, at: now }, Event::Started, None),
            Finished::Nothing => (State::Given, Event::StartRefused, None),
            Finished::Unknown => (State::Uncertain { key: key.to_string(), at: now }, Event::StartUnproven, None),
        };
        // Revocation can race the starter. A failed start must not restore authority that ended during the attempt.
        let withdrawn = matches!(state, State::Given) && match &self.grants[at].by {
            Some(By::Rule { rule }) => self.rule(rule).is_none_or(|one| !matches!(one.state, RuleState::Active | RuleState::Spent { .. })),
            _ => false,
        };
        let one = &mut self.grants[at];
        // Only a direct guarded acknowledgement carries the original request.
        // Settling an abandoned grant from a task cannot create a receipt in reverse.
        if let (Some(task), State::Starting { run, .. }, State::Started { native, .. }) = (sent, &one.state, &state)
            && task.start.as_ref().is_some_and(|mark| mark.key == key && mark.run == *run)
            && let Some(stamp) = crate::assistant_tasks::recover::launch_stamp(task, native)
        {
            one.other.insert("launch_v1".into(), Value::String(stamp));
        }
        if matches!(state, State::Given) {
            one.tries += 1;
        }
        if !matches!(state, State::Given | State::Uncertain { .. }) {
            one.shown = None;
        }
        one.state = state;
        one.changed = now;
        self.dirty = true;
        self.note(now, event, Some(operation), Some(&id), None, code);
        if withdrawn {
            let _ = self.revoke(&id, Why::Rule, now);
        }
    }

    /// Settles a yes whose start was marked by another run of Cursio that was cut short: where the task has its Thread (`child`) the start was made, and where it has none it cannot be told. A
    /// start that this run is making is left alone.
    pub fn settle(&mut self, operation: &OperationId, child: Option<&str>, run: &str, now: u64) {
        let Some(at) = self.grants.iter().rposition(|one| &one.operation == operation && matches!(&one.state, State::Starting { run: made_by, .. } if made_by != run)) else { return };
        let State::Starting { key, .. } = self.grants[at].state.clone() else { return };
        let how = match child {
            Some(native) => Finished::Started { native: native.to_string() },
            None => Finished::Unknown,
        };
        // `finish` looks for the mark by its key, which is the one that was just read.
        self.finish(operation, &key, how, now);
    }

    /// A saved summary cannot widen a personal approval or understate what a standing rule would send.
    /// After a successful start only the access and its actions can still be compared.
    fn check_scope(grant: &Grant) -> Result<(), Refused> {
        if grant.actions != super::scope::Actions::of(grant.access) {
            return Err(Refused::Changed("what the task may do"));
        }
        let Some(shown) = &grant.shown else {
            return if matches!(grant.state, State::Started { .. }) { Ok(()) } else { Err(Refused::Changed("what you were shown")) };
        };
        if !shown.intact() || shown.digest() != grant.preview || shown.brief_digest() != grant.brief
            || shown.recipient() != &grant.owner || shown.project() != &grant.project || shown.folder() != grant.folder
            || shown.executor() != &grant.executor || shown.host() != grant.host || shown.account() != grant.account
            || shown.access() != grant.access || shown.material() != grant.material
        {
            return Err(Refused::Changed("what you were shown"));
        }
        Ok(())
    }

    /// Check eligibility before creating or replacing a working binding.
    pub(super) fn rule_source(&self, from: &GrantId, bounds: Bounds) -> Result<&Grant, Refused> {
        let grant = self.grant(from).ok_or(Refused::NoGrant)?;
        if grant.folder.is_empty() {
            return Err(Refused::Changed("the folder"));
        }
        if grant.by != Some(By::Person) {
            return Err(Refused::Rule("a rule is made from a yes that a person gave, not from one that a rule gave"));
        }
        if !matches!(grant.state, State::Given | State::Starting { .. } | State::Started { .. }) {
            return Err(Refused::Rule("a rule is made from a yes that is in use: this one was not given, or ended"));
        }
        Self::check_scope(grant)?;
        // What the assistant decided goes along only where a person was shown it for this very task, so no rule is made from a yes that took some along, and none that exists covers one (`fits`).
        if grant.material > Material::Files {
            return Err(Refused::Rule("a task that takes the assistant's decisions along is asked for each time, so no rule is made from it"));
        }
        if bounds.uses == 0 || bounds.uses > RULE_USES_MOST {
            return Err(Refused::Rule("a rule is good for a few uses: at least one and no more than the most that it may have"));
        }
        if bounds.seconds < 60 || bounds.seconds > RULE_LIFE_MOST {
            return Err(Refused::Rule("a rule lasts for a few days at most, and for a minute at least"));
        }
        Ok(grant)
    }

    /// Makes the rule that a person opts in to from the yes `from`, as narrow as that yes: the same assistant, agent, account, Computer, project and kind of asking, no more that the task may do and
    /// no more that goes along with it, for `bounds`. The same rule again is the one that is there.
    pub fn make_rule(&mut self, from: &GrantId, bounds: Bounds, binding: BindingId, now: u64) -> Result<RuleId, Refused> {
        let grant = self.rule_source(from, bounds)?.clone();
        let same = |one: &&Rule| {
            one.is_active()
                && one.owner == grant.owner
                && one.standing == grant.standing
                && one.binding == binding
                && one.project == grant.project
                && one.folder == grant.folder
                && one.host == grant.host
                && one.account == grant.account
                && one.executor == grant.executor
                && one.class == grant.class
                && one.actions == grant.actions
                && one.material == grant.material
        };
        if let Some(have) = self.rules.iter().find(same) {
            return Ok(have.id.clone());
        }
        if self.rules.iter().filter(|one| one.is_active()).count() >= MOST_RULES {
            return Err(Refused::Full { what: "rules in use", most: MOST_RULES });
        }
        let id = RuleId::fresh(|taken| self.rule(taken).is_some()).ok_or(Refused::NoId)?;
        if self.rules.len() >= 2 * MOST_RULES
            && let Some(oldest) = self.rules.iter().position(|one| !one.is_active())
        {
            self.rules.remove(oldest);
        }
        self.dirty = true;
        self.note(now, Event::RuleMade, Some(&grant.operation), Some(from), Some(&id), None);
        self.rules.push(Rule {
            id: id.clone(),
            owner: grant.owner,
            binding,
            project: grant.project,
            folder: grant.folder,
            host: grant.host,
            account: grant.account,
            executor: grant.executor,
            class: grant.class,
            actions: grant.actions,
            material: grant.material,
            standing: grant.standing,
            from: from.clone(),
            made: now,
            until: now + bounds.seconds,
            uses: bounds.uses,
            used: 0,
            state: RuleState::Active,
            other: Map::new(),
        });
        Ok(id)
    }

    /// Whether the rule covers the yes: it is in use, has uses and time left, is of the same assistant, agent, account, Computer, project and kind of asking, and allows at least as much as the
    /// task needs and as goes along with it. The words of the refusal say what is wider than the rule.
    pub fn fits(rule: &Rule, grant: &Grant, now: u64) -> Result<(), Refused> {
        if !rule.is_active() || rule.until <= now || rule.used >= rule.uses {
            return Err(Refused::Rule("the rule is not in use any more"));
        }
        Self::within_scope(rule, grant)
    }

    pub(super) fn within_scope(rule: &Rule, grant: &Grant) -> Result<(), Refused> {
        if rule.owner != grant.owner || rule.project != grant.project {
            return Err(Refused::Rule("the rule is for another assistant or another project"));
        }
        if rule.host != grant.host || rule.account != grant.account || rule.executor != grant.executor {
            return Err(Refused::Rule("the rule is for another Computer, account, agent or model"));
        }
        if rule.folder.is_empty() || rule.folder != grant.folder {
            return Err(Refused::Changed("the folder"));
        }
        if rule.class != grant.class {
            return Err(Refused::Rule("the rule is for another kind of asking"));
        }
        if !rule.actions.covers(grant.actions) {
            return Err(Refused::Rule("the task would be allowed to do more than the rule allows"));
        }
        Self::check_scope(grant)?;
        let shown = grant.shown.as_ref().ok_or(Refused::Changed("what you were shown"))?;
        if shown.passages().iter().any(|part| part.source == super::packet::PERSONALITY_SOURCE) {
            return Err(Refused::Rule("sharing personality requires confirmation for this task"));
        }
        if rule.material > Material::Files || rule.material < grant.material {
            return Err(Refused::Rule("more would go along with the task than the rule allows"));
        }
        if rule.standing != grant.standing {
            return Err(Refused::Standing);
        }
        Ok(())
    }

    /// The first rule in use that covers the yes for `operation` as it is offered, where there is one.
    pub fn rule_for(&self, operation: &OperationId, now: u64) -> Option<RuleId> {
        let grant = self.live_of(operation).filter(|one| one.state == State::Offered)?;
        self.rules.iter().find(|rule| Book::fits(rule, grant, now).is_ok()).map(|rule| rule.id.clone())
    }

    /// Gives the yes to the offered task by the rule `rule`, which has one use fewer for it. A task that the rule does not cover is not given one: it asks again.
    pub fn use_rule(&mut self, rule: &RuleId, operation: &OperationId, now: u64) -> Result<Approved, Refused> {
        let at = self.slot_for(operation)?;
        if self.grants[at].state != State::Offered {
            return Err(Refused::Changed("what is offered: it was not waiting for a yes"));
        }
        let kept = self.rule(rule).ok_or(Refused::NoRule)?;
        Book::fits(kept, &self.grants[at], now)?;
        let standing = self.grants[at].standing.clone();
        let preview = self.grants[at].preview.clone();
        let approved = self.approve(operation, &preview, By::Rule { rule: rule.clone() }, &standing, now)?;
        let Some(slot) = self.rules.iter().position(|one| &one.id == rule) else { return Ok(approved) };
        self.rules[slot].used += 1;
        let spent = self.rules[slot].used >= self.rules[slot].uses;
        if spent {
            self.rules[slot].state = RuleState::Spent { at: now };
        }
        self.dirty = true;
        self.note(now, Event::RuleUsed, Some(operation), Some(&approved.id), Some(rule), None);
        if spent {
            self.note(now, Event::RuleEnded, None, None, Some(rule), Some("spent"));
        }
        Ok(approved)
    }

    /// Takes back the yes that a standing rule gave to the task `operation` and that nothing was started under, and gives the rule the one use that this yes took: a request that is made again with a
    /// part left out, or let go of, costs the rule what one handoff costs and no more. Only the rule that gave the yes is given the use, once, and no other rule and no other task is reached: the yes
    /// is not a live one when this is done, so a second call finds none and gives nothing back. A rule that ended for another reason is left as it is, and a rule that was used up is in use again for
    /// that one use only while its time is not out. A yes that a person gave, one that is being used or was, and one that nobody has said yes to are not reached: each answers as `decline` would.
    pub fn give_back(&mut self, operation: &OperationId, now: u64) -> Result<(), Refused> {
        let at = self.slot_for(operation)?;
        match self.grants[at].state {
            State::Given => {}
            State::Offered => return Err(Refused::NotYet),
            State::Starting { .. } | State::Started { .. } => return Err(Refused::Used),
            State::Uncertain { .. } => return Err(Refused::Uncertain),
            State::Declined { .. } | State::Revoked { .. } | State::Lapsed { .. } => return Err(Refused::NoGrant),
        }
        let Some(By::Rule { rule }) = self.grants[at].by.clone() else {
            return Err(Refused::Changed("what is asked: a yes that a person gave is taken back by the person"));
        };
        let id = self.grants[at].id.clone();
        self.revoke(&id, Why::Person, now)?;
        let Some(slot) = self.rules.iter().position(|one| one.id == rule) else { return Ok(()) };
        let kept = &mut self.rules[slot];
        if kept.used == 0 || !matches!(kept.state, RuleState::Active | RuleState::Spent { .. }) {
            return Ok(());
        }
        kept.used -= 1;
        if matches!(kept.state, RuleState::Spent { .. }) && kept.until > now {
            kept.state = RuleState::Active;
        }
        self.dirty = true;
        self.note(now, Event::RuleGivenBack, Some(operation), Some(&id), Some(&rule), None);
        Ok(())
    }

    /// Takes a rule back. Yes's that it gave and that nothing was started under are taken back with it; a task that works is not reached into.
    pub fn revoke_rule(&mut self, id: &RuleId, now: u64) -> Result<(), Refused> {
        let at = self.rules.iter().position(|one| &one.id == id).ok_or(Refused::NoRule)?;
        // The last use can still belong to an unstarted preview. A later edit must not bring a revoked rule back.
        if !matches!(self.rules[at].state, RuleState::Active | RuleState::Spent { .. }) {
            return Ok(());
        }
        self.rules[at].state = RuleState::Revoked { at: now };
        self.dirty = true;
        self.note(now, Event::RuleRevoked, None, None, Some(id), None);
        self.end_given_by(id, Why::Rule, now);
        Ok(())
    }

    /// Ends a rule that no longer holds, and says why.
    pub fn invalidate_rule(&mut self, id: &RuleId, why: Why, now: u64) {
        let Some(at) = self.rules.iter().position(|one| &one.id == id && one.is_active()) else { return };
        self.rules[at].state = RuleState::Invalid { at: now, why };
        self.dirty = true;
        self.note(now, Event::RuleInvalid, None, None, Some(id), Some(why.code()));
        self.end_given_by(id, Why::Rule, now);
    }

    /// Takes back the yes's that the rule gave and that nothing was started under.
    fn end_given_by(&mut self, rule: &RuleId, why: Why, now: u64) {
        let given: Vec<GrantId> =
            self.grants.iter().filter(|one| one.state == State::Given && one.by == Some(By::Rule { rule: rule.clone() })).map(|one| one.id.clone()).collect();
        for id in given {
            let _ = self.revoke(&id, why, now);
        }
    }
}

impl Grant {
    /// Whether this yes covers `task` as it stands now: it is the yes of this very task, is in a place where it covers what is asked, and what the task is bound to is what the yes was given
    /// to. Asked of a task that was not started, it is the yes to a start; asked of one that was, it is the yes to a message for its Thread. The words of the refusal say what is the matter.
    pub fn covers(&self, task: &Operation, now: u64) -> Result<(), Refused> {
        if self.operation != task.id {
            return Err(Refused::Changed("the task"));
        }
        match &self.state {
            State::Offered => return Err(Refused::NotYet),
            State::Declined { .. } => return Err(Refused::Declined),
            State::Revoked { why, .. } => return Err(Refused::Ended(*why)),
            State::Lapsed { .. } => return Err(Refused::Lapsed),
            State::Uncertain { .. } => return Err(Refused::Uncertain),
            // A child alone cannot prove which launch succeeded. Recovery binds it
            // to this grant before any further use.
            State::Starting { .. } => return Err(Refused::Starting),
            State::Given if self.until <= now => return Err(Refused::Lapsed),
            State::Given if task.child.is_some() => return Err(Refused::Changed("the task: a Thread was started for it that this yes did not start")),
            State::Started { native, .. } => {
                if self.child_of(task)? != native.as_str() {
                    return Err(Refused::Changed("the Thread"));
                }
                return Ok(());
            }
            State::Given => {}
        }
        self.matches_task(task)
    }

    /// Recovery has the task's launch receipt before the grant has its Thread.
    pub(super) fn child_of<'a>(&self, task: &'a Operation) -> Result<&'a str, Refused> {
        if self.operation != task.id || task.grant.as_deref() != Some(self.id.as_str()) {
            return Err(Refused::Changed("the task"));
        }
        self.matches_task(task)?;
        task.child.as_ref().map(|child| child.native.as_str()).filter(|name| !name.trim().is_empty()).ok_or(Refused::Changed("the Thread"))
    }

    fn matches_task(&self, task: &Operation) -> Result<(), Refused> {
        if self.task != task.digest {
            return Err(Refused::Changed(match &self.shown {
                Some(shown) => shown.is_the_task(task).err().unwrap_or("what the task would run as"),
                None => "what the task would run as",
            }));
        }
        if self.owner != task.owner || self.project != task.project || self.host != task.host || self.account != task.account || self.executor != task.executor || self.access != task.access {
            return Err(Refused::Changed("what the task would run as"));
        }
        if !self.folder.is_empty() && self.folder != task.folder {
            return Err(Refused::Changed("the folder"));
        }
        if self.class != Class::of(&task.origin) || !self.actions.covers(super::scope::Actions::of(task.access)) {
            return Err(Refused::Changed("what the task would run as"));
        }
        if task.packet.digest != self.brief {
            return Err(Refused::Changed("the brief"));
        }
        Ok(())
    }
}
