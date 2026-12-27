//! Making a trigger, changing it, and switching it on and off: the steps that a person takes, each a change to a `Book` that is written whole or not at all.
//!
//! A trigger is made SWITCHED OFF and stays so until it has been tried by hand (`claim` with a trial, which starts a Thread that the person sees) and a person says yes to switching it on
//! (`enable`). Making it looks at nothing, arms nothing and calls no model. A change to what it says or does (not to its limits) takes the trial back and switches it off, so that what runs is
//! always what a person saw run.

use super::book::Book;
use super::event::Source;
use super::record::{Cause, Cursor, Pause, Quota, Stand, State, Trial, Trigger, TriggerId};
use super::store::Triggers;
use super::{Fault, MOST_BRIEF, MOST_PER_ASSISTANT, MOST_TRIGGERS, one_line};
use crate::assistant_tasks::record::{Access, Caller};
use crate::assistant_tasks::store::Tasks;
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::store::Store as People;
use crate::zone::Zone;
use serde_json::Map;
use std::path::PathBuf;

/// What a person asks for when a trigger is made.
#[derive(Clone, Debug)]
pub struct Make {
    pub assistant: AssistantId,
    /// The folder of the project that it works in; the assistant has to be allowed there.
    pub folder: PathBuf,
    pub name: String,
    pub when: String,
    pub tz: Option<String>,
    pub brief: String,
    pub access: Access,
    /// The Thread of the assistant that it is made in: the results are owed to it.
    pub source: Caller,
    pub quota: Quota,
}

/// A trigger as `Book::create` takes it: with the project and the folder as the system says them, which the caller asked of the assistants (`Triggers::make`) and never took from the person's words.
#[derive(Clone, Debug)]
pub struct Draft {
    pub assistant: AssistantId,
    pub project: ProjectId,
    pub folder: String,
    pub name: String,
    pub when: String,
    pub tz: Option<String>,
    pub brief: String,
    pub access: Access,
    pub source: Caller,
    pub quota: Quota,
}

/// What a person changes: what is left out stays as it is. A time zone is changed by `Some(None)` (this computer's) or `Some(Some(name))`.
#[derive(Clone, Debug, Default)]
pub struct Edit {
    pub name: Option<String>,
    pub when: Option<String>,
    pub tz: Option<Option<String>>,
    pub brief: Option<String>,
    pub access: Option<Access>,
    pub quota: Option<Quota>,
}

/// A line of words, one line, of a name's size, or why not.
fn words(raw: &str, what: &'static str) -> Result<String, Fault> {
    crate::assistants::names::line(raw, what, false).map_err(|fault| Fault::Text(fault.to_string()))
}

/// The brief as it may be kept: something to say, no longer than `MOST_BRIEF`, and nothing in it that a terminal would take for a command (a line break and a tab are text, the rest of the control
/// characters are not). What is too long is refused and never cut: a cut brief is not what was shown.
fn brief_ok(text: &str) -> Result<(), Fault> {
    if text.trim().is_empty() {
        return Err(Fault::Text("the brief is empty".to_string()));
    }
    if text.len() > MOST_BRIEF {
        return Err(Fault::Text(format!("the brief is longer than {MOST_BRIEF} bytes: give the assistant less to start from")));
    }
    if text.chars().any(|one| one.is_control() && !matches!(one, '\n' | '\r' | '\t')) {
        return Err(Fault::Text("the brief has control characters in it".to_string()));
    }
    Ok(())
}

/// The zone that a time is told in: the one that was named, else this computer's.
pub fn zone_of(tz: Option<&str>) -> Result<Zone, Fault> {
    match tz {
        Some(name) => Zone::named(name).map_err(Fault::Text),
        None => Ok(Zone::local()),
    }
}

fn caller_ok(caller: &Caller) -> Result<Caller, Fault> {
    if !caller.host.is_empty() {
        return Err(Fault::Text("a trigger works on this Computer: make it in a Thread that runs here".to_string()));
    }
    Ok(Caller { host: String::new(), agent: words(&caller.agent, "agent")?, thread: words(&caller.thread, "Thread")?, binding: caller.binding.clone() })
}

fn state_fault(trigger: &Trigger, doing: &'static str) -> Fault {
    Fault::State { id: trigger.id.clone(), doing, state: trigger.state.words() }
}

impl Book {
    /// Writes the trigger that `draft` says down, SWITCHED OFF, and says its id. Nothing is looked at, nothing is armed and no model is called.
    pub fn create(&mut self, draft: Draft, now: i64, zone: &Zone) -> Result<TriggerId, Fault> {
        let name = words(&draft.name, "name")?;
        brief_ok(&draft.brief)?;
        let when = draft.when.trim().to_string();
        let source = Source::parse_new(&when, now, zone)?;
        if draft.tz.is_some() && !source.is_time() {
            return Err(Fault::Text("a time zone is for a trigger that wakes at a time".to_string()));
        }
        let quota = draft.quota.checked()?;
        let caller = caller_ok(&draft.source)?;
        if self.triggers.len() >= MOST_TRIGGERS {
            return Err(Fault::Full { what: "triggers", most: MOST_TRIGGERS });
        }
        if self.of_assistant(&draft.assistant).count() >= MOST_PER_ASSISTANT {
            return Err(Fault::Full { what: "triggers for one assistant", most: MOST_PER_ASSISTANT });
        }
        let id = TriggerId::fresh(|id| self.get(id).is_some()).ok_or(Fault::NoId)?;
        self.dirty = true;
        self.triggers.push(Trigger {
            id: id.clone(),
            assistant: draft.assistant,
            project: draft.project,
            folder: draft.folder,
            name,
            when,
            tz: draft.tz,
            brief: draft.brief,
            access: draft.access,
            source: caller,
            quota,
            state: State::Disabled,
            approved: None,
            trial: None,
            cursor: Cursor::default(),
            revision: 1,
            made: now,
            changed: now,
            other: Map::new(),
        });
        Ok(id)
    }

    /// Changes the trigger as the form `edit` says, as it was seen at revision `seen`. What changes what the trigger does (anything but its limits) takes the trial back, switches it off and forgets what
    /// it was switched on for; it is refused while a run of the trigger is going, which is of the trigger as it was.
    pub fn edit(&mut self, id: &TriggerId, seen: u64, edit: Edit, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let have = &self.triggers[at];
        if have.revision != seen {
            return Err(Fault::Stale { revision: have.revision });
        }
        if matches!(have.state, State::Done { .. }) {
            return Err(state_fault(have, "changed"));
        }
        let mut next = have.clone();
        if let Some(name) = edit.name {
            next.name = words(&name, "name")?;
        }
        if let Some(brief) = edit.brief {
            brief_ok(&brief)?;
            next.brief = brief;
        }
        // A form that sends the words it was opened on again changes nothing there. Only words that differ are asked as a new moment, so that a one-time moment that has gone by does not stop a change of the brief.
        let when_changed = edit.when.as_ref().is_some_and(|when| when.trim() != have.when);
        if let Some(when) = edit.when {
            next.when = when.trim().to_string();
        }
        if let Some(tz) = edit.tz {
            next.tz = tz;
        }
        if let Some(access) = edit.access {
            next.access = access;
        }
        if let Some(quota) = edit.quota {
            next.quota = quota.checked()?;
        }
        let zone = zone_of(next.tz.as_deref())?;
        let source = if when_changed { Source::parse_new(&next.when, now, &zone)? } else { Source::parse(&next.when)? };
        if next.tz.is_some() && !source.is_time() {
            return Err(Fault::Text("a time zone is for a trigger that wakes at a time".to_string()));
        }
        if next.digest() != have.digest() {
            if self.is_busy(id) {
                return Err(Fault::Busy);
            }
            next.other.remove(super::record::CHECK_IN_ORIGIN);
            next.approved = None;
            if matches!(next.state, State::Enabled { .. } | State::Paused { .. }) {
                next.state = State::Disabled;
            }
            next.cursor = Cursor { seq: next.cursor.seq, counted_from: next.cursor.seq, ..Cursor::default() };
        }
        if next == *have {
            return Ok(());
        }
        next.revision += 1;
        next.changed = now;
        self.triggers[at] = next;
        self.dirty = true;
        Ok(())
    }

    /// Takes the trigger away, as it was seen at revision `seen`. Its receipts stay, so that what it ran is still counted against the day's limits and is still in the history. Refused while a run is going.
    pub fn delete(&mut self, id: &TriggerId, seen: u64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        if self.triggers[at].revision != seen {
            return Err(Fault::Stale { revision: self.triggers[at].revision });
        }
        if self.is_busy(id) {
            return Err(Fault::Busy);
        }
        self.triggers.remove(at);
        self.dirty = true;
        Ok(())
    }

    /// Older books can still point at a trial that failed after its Thread started.
    pub(super) fn has_trial(&self, one: &Trigger) -> bool {
        let Some(trial) = one.trial.as_ref().filter(|_| one.trial_current()) else { return false };
        let Some(receipt) = self.receipt(&one.id, trial.n) else { return false };
        receipt.cause == Cause::Trial && receipt.native.is_some() && receipt.stage.shows_trial()
    }

    /// Switches the trigger on, for what `stand` says it would run as now. It has to have been tried by hand as it is (a Thread was started by the trial and the trigger has not changed since); a one-time
    /// moment that has gone by is refused. From here the trigger is looked at: what happened before this moment is none of its business (the first look at files is only a look, not an event).
    pub fn enable(&mut self, id: &TriggerId, stand: Stand, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let have = &self.triggers[at];
        match have.state {
            State::Enabled { .. } => return Ok(()),
            State::Disabled => {}
            State::Paused { .. } => return Err(state_fault(have, "switched on: resume it")),
            State::Done { .. } => return Err(state_fault(have, "switched on")),
        }
        if !self.has_trial(have) {
            return Err(Fault::NotTrialled);
        }
        let zone = zone_of(have.tz.as_deref())?;
        if let Source::Time(spec) = Source::parse(&have.when)?
            && matches!(spec, crate::schedule::Spec::Once { .. })
            && crate::schedule::instant_of(&spec, &zone).is_some_and(|moment| moment <= now)
        {
            return Err(Fault::Text("that moment has gone by: change it to a time ahead".to_string()));
        }
        let one = self.trigger_mut(at);
        one.approved = Some(stand);
        one.state = State::Enabled { since: now };
        one.cursor.restart(now);
        one.revision += 1;
        one.changed = now;
        Ok(())
    }

    /// Switches the trigger off, by a person's word: nothing is looked at or armed. A run that is going is left to go on.
    pub fn disable(&mut self, id: &TriggerId, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        match self.triggers[at].state {
            State::Disabled => return Ok(()),
            State::Done { .. } => return Err(state_fault(&self.triggers[at], "switched off")),
            State::Enabled { .. } | State::Paused { .. } => {}
        }
        let one = self.trigger_mut(at);
        one.state = State::Disabled;
        one.approved = None;
        one.revision += 1;
        one.changed = now;
        Ok(())
    }

    /// Pauses the trigger, saying why and what to do (`note`); a person resumes it. A trigger that is not on is left as it is, and one that is paused already keeps the reason it was paused for.
    pub fn pause(&mut self, id: &TriggerId, why: Pause, note: &str, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        if !self.triggers[at].is_enabled() {
            return Ok(());
        }
        let one = self.trigger_mut(at);
        one.state = State::Paused { why, note: one_line(note), at: now };
        one.cursor.pause_told = why == Pause::Manual;
        one.revision += 1;
        one.changed = now;
        Ok(())
    }

    /// Puts a paused trigger back on, for what `stand` says it would run as now: a person's yes that takes the changes of agent, account or folder as they are. What came while it was paused is left
    /// (it is looked at from here), and the count of failures starts again.
    pub fn resume(&mut self, id: &TriggerId, stand: Stand, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        match self.triggers[at].state {
            State::Enabled { .. } => return Ok(()),
            State::Paused { .. } => {}
            State::Disabled | State::Done { .. } => return Err(state_fault(&self.triggers[at], "resumed")),
        }
        let one = self.trigger_mut(at);
        one.approved = Some(stand);
        one.state = State::Enabled { since: now };
        one.cursor.restart(now);
        one.revision += 1;
        one.changed = now;
        Ok(())
    }

    /// Writes down that the run by hand `n` showed what the trigger does, as it is now.
    pub(super) fn tried(&mut self, id: &TriggerId, n: u64, now: i64) -> Result<(), Fault> {
        let at = self.slot(id)?;
        let digest = self.triggers[at].digest();
        let one = self.trigger_mut(at);
        one.trial = Some(Trial { digest, n, at: now });
        one.changed = now;
        Ok(())
    }
}

impl Triggers {
    /// Makes the trigger that `ask` says, SWITCHED OFF. The assistant is asked first (it has to be in use, and allowed in the folder, which is looked at on the disk now), and so is the Thread it is made
    /// in: it must be this assistant's own conversation or a Thread that belongs to no assistant, and never the Thread of a task, which makes no triggers.
    pub fn make(&self, people: &People, tasks: &Tasks, ask: Make, now: i64) -> Result<TriggerId, Fault> {
        self.make_checked(people, tasks, ask, now, false, false)
    }

    /// The card has no separate name for two copies of the same request. Check under the write lock across windows.
    pub(crate) fn make_once(&self, people: &People, tasks: &Tasks, ask: Make, now: i64) -> Result<TriggerId, Fault> {
        self.make_checked(people, tasks, ask, now, true, false)
    }

    pub(crate) fn make_check_in(&self, people: &People, tasks: &Tasks, ask: Make, now: i64) -> Result<TriggerId, Fault> {
        self.make_checked(people, tasks, ask, now, true, true)
    }

    fn make_checked(&self, people: &People, tasks: &Tasks, ask: Make, now: i64, unique: bool, check_in: bool) -> Result<TriggerId, Fault> {
        let zone = zone_of(ask.tz.as_deref())?;
        let source = caller_ok(&ask.source)?;
        if tasks.read().child_of_thread(&source.host, &source.agent, &source.thread).is_some() {
            return Err(Fault::Recursion);
        }
        let assistants = people.read();
        if let Some((other, _)) = assistants.owner_of_conversation(&source.host, &source.agent, &source.thread)
            && other.id != ask.assistant
        {
            return Err(Fault::Scope("this Thread is the conversation of another assistant: make the trigger in the conversation of the assistant that is to do the work".to_string()));
        }
        let cleared = assistants.clear(&ask.assistant, "", &ask.folder).map_err(|denied| Fault::Scope(denied.to_string()))?;
        let draft = Draft {
            assistant: ask.assistant,
            project: cleared.project,
            folder: cleared.folder.to_string_lossy().into_owned(),
            name: ask.name,
            when: ask.when,
            tz: ask.tz,
            brief: ask.brief,
            access: ask.access,
            source,
            quota: ask.quota,
        };
        self.change(|book| {
            if unique && book.of_assistant(&draft.assistant).any(|one| {
                one.project == draft.project && one.folder == draft.folder && one.access == draft.access
                    && one.when == draft.when.trim() && one.tz == draft.tz && one.brief.trim() == draft.brief.trim()
                    && !matches!(one.state, State::Done { .. })
            }) {
                return Err(Fault::Text("This assistant already has that trigger. Check its schedule and last run.".into()));
            }
            let id = book.create(draft, now, &zone)?;
            if check_in {
                let slot = book.slot(&id)?;
                let rule = book.trigger_mut(slot);
                rule.other.insert(super::record::CHECK_IN_ORIGIN.into(), id.as_str().into());
                if !rule.catches_up() {
                    return Err(Fault::Text("Invalid check-in definition".into()));
                }
            }
            Ok(id)
        })
    }
}
