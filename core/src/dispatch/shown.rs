//! What a window may show of the assignments that are not panes yet. The window does not read the ledger as it draws: a timer hands the ledger's file to `look` away from the window's
//! thread, and what comes back is the few rows that the roster of a Manager shows. A row holds no prompt and no secret: the name of the work, how it stands, the Computer it is about and
//! the plain sentence of why it waits. The same look also hands over the workers of Managers that run on other Computers (`Helper`), which the sheet that writes one reply to the helpers of a Manager
//! lists with where each is exactly, so that a reply never goes to another pane that has the number.

use super::facts::Doing;
use super::judge::Why;
use super::ledger::{Assignment, State, Store, same_run};
use super::relay::Bound;
use super::words;
use std::time::SystemTime;

/// How an assignment that is not a pane stands, as a roster says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// No Computer fits now, and one may later.
    Waiting,
    /// A place is held on a Computer, or the start was sent and is not answered yet.
    Starting,
    /// The start may have been made and what became of it cannot be told: it is held for the person and is never sent again.
    Held,
}

/// One row of a roster: an assignment of a Manager that has no pane yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The assignment's id, which `drive::cancel` takes.
    pub id: String,
    /// The pane of the Manager that asked.
    pub manager: u32,
    /// The run of the session server that the Manager was a pane of when it asked (`Assignment::manager_server`): none where that was not written down.
    pub server: Option<u64>,
    /// What the work is called: its name, else its program.
    pub name: String,
    pub stand: Stand,
    /// The Computer the row is about (`Some(None)` is this one): the first that would take the work once what keeps it waiting passes, the one a place is held on, or the one the start may be
    /// running on. None where no Computer has been looked at yet.
    pub computer: Option<Option<String>>,
    /// Why it waits, as one plain sentence that begins with that Computer (`words::why`), or what the Computer said of a start that cannot be told.
    pub why: Option<String>,
}

/// A worker of a Manager that began on another Computer, as a reply to it has to know it: where it is exactly (the Computer, its pane, and the run of that Computer's session server and the process of
/// the pane as the first look at it bound them: `relay::Bound`), and how it stood when it was last looked at. It holds no prompt and no secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Helper {
    /// The assignment's id: the one name of this worker, whatever number its pane has.
    pub id: String,
    /// The pane of the Manager that asked, and the run of the session server that it was a pane of (`Assignment::manager_server`).
    pub manager: u32,
    pub server: Option<u64>,
    /// What the work is called: its name, else its program.
    pub name: String,
    /// The agent that runs it, by the name of its program, and the project it works in, by its name.
    pub agent: String,
    pub project: String,
    /// The Computer, by the name that the person gave it, and the pane of that Computer's session server.
    pub computer: String,
    pub pane: u32,
    /// It runs in the pane's own screen and not as a Thread (`--terminal`).
    pub terminal: bool,
    /// The run of that session server and the process of the pane, once a look has found them: none where nothing says that the pane is this worker's.
    pub bound: Option<Bound>,
    /// Whether it is followed now (`Assignment::followed`).
    pub followed: bool,
    /// What its agent was doing when it was last looked at; none while it has said nothing.
    pub doing: Option<Doing>,
    /// Following has ended: its program ended, its pane is gone, or the pane is not known to be its own any more.
    pub ended: bool,
}

/// The worker that `item` is, when it began on another Computer and is at work, or has done what it was asked and is still followed (`Assignment::followed`: its place is free and its pane is its own,
/// as far as the last look found): none for work that waits, began on this Computer (its Manager has its pane in its own session), or is over and no longer followed.
pub fn helper_of(item: &Assignment) -> Option<Helper> {
    let (computer, pane) = match &item.state {
        State::Started { computer: Some(computer), pane, .. } => (computer, *pane),
        State::Over { computer: Some(computer), pane, .. } if item.followed().is_some() => (computer, *pane),
        _ => return None,
    };
    let name = item.order.name.as_deref().or_else(|| item.order.words.first().map(String::as_str)).unwrap_or("worker");
    let relay = item.relay.as_ref();
    Some(Helper {
        id: item.id.clone(),
        manager: item.manager,
        server: item.manager_server,
        name: crate::graphemes::head(name, 40).to_string(),
        agent: item.need.agent.clone(),
        project: item.need.project.as_ref().map(|project| project.name.clone()).unwrap_or_default(),
        computer: computer.clone(),
        pane,
        terminal: item.order.terminal,
        bound: relay.and_then(|relay| relay.bound.clone()),
        followed: item.followed().is_some(),
        doing: relay.and_then(|relay| relay.handled).map(|(doing, _)| doing),
        ended: relay.is_some_and(|relay| relay.ended.is_some()),
    })
}

/// The workers of every assignment that has one, oldest first.
pub fn helpers_of(items: &[Assignment]) -> Vec<Helper> {
    items.iter().filter_map(helper_of).collect()
}

/// The workers of the Manager that is the pane `pane` of the run `run` of the session server now, in the order they were asked: the pane that has the number after the server was started again is not
/// the Manager that asked before (`same_run`), and a worker that says no run goes by the number alone.
pub fn helpers_for(helpers: &[Helper], pane: u32, run: Option<u64>) -> impl Iterator<Item = &Helper> {
    helpers.iter().filter(move |helper| helper.manager == pane && same_run(helper.server, run))
}

/// How closely the timer looks for what a Manager is told of its workers on other Computers (`relay`), when no row waits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Watching {
    /// Nothing is followed and nothing is to be told: the timer only reads the file.
    #[default]
    Off,
    /// Workers are followed that are over: the Manager may give one more work, and its next end is told. They are looked at now and then.
    Idle,
    /// A worker is at work (it may stop to ask something), or a notice is not handed over yet: as close as a row that waits.
    Active,
}

/// How closely the workers of `items` that are followed are to be looked at.
pub fn watching(items: &[Assignment]) -> Watching {
    let mut watching = Watching::Off;
    for item in items {
        let to_tell = item.relay.as_ref().is_some_and(|relay| relay.notice.is_some());
        if to_tell || (item.followed().is_some() && matches!(item.state, State::Started { .. })) {
            return Watching::Active;
        }
        if item.followed().is_some() {
            watching = Watching::Idle;
        }
    }
    watching
}

/// What a look at the ledger's file found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Looked {
    /// The rows now, or none where the file is the one that was read the last time.
    pub rows: Option<Vec<Row>>,
    /// How closely the timer is to go on looking when no row waits, for the workers on other Computers that are followed (`relay`). None where the file is the one that was read the last time,
    /// like the rows.
    pub watching: Option<Watching>,
    /// The workers that began on other Computers and are at work or still followed (`helper_of`), for a reply to them; none where the file is the one that was read the last time, like the rows.
    pub helpers: Option<Vec<Helper>>,
    /// What the file was when it was read, to hand in at the next look.
    pub seen: Option<Mark>,
}

/// A file as the last look saw it: when it changed and how long it was.
pub type Mark = (SystemTime, u64);

/// The row of one assignment, if it has one: a waiting one, one whose start is being made, or one that is held for the person.
pub fn row_of(item: &Assignment) -> Option<Row> {
    let name = item.order.name.as_deref().or_else(|| item.order.words.first().map(String::as_str)).unwrap_or("worker");
    let name = crate::graphemes::head(name, 40).to_string();
    let (stand, computer, why) = match &item.state {
        State::Waiting => {
            let mends = mending(&item.reasons);
            let said = mends.map(|(computer, why)| words::why(computer.as_deref(), why));
            (Stand::Waiting, mends.map(|(computer, _)| computer.clone()), said)
        }
        State::Reserved { computer, .. } | State::Sent { computer, .. } => (Stand::Starting, Some(computer.clone()), None),
        State::Unknown { computer, why, .. } => (Stand::Held, Some(computer.clone()), Some(crate::graphemes::head(why.lines().next().unwrap_or_default(), 160).to_string())),
        State::Started { .. } | State::Over { .. } | State::Refused { .. } | State::Cancelled { .. } => return None,
    };
    Some(Row { id: item.id.clone(), manager: item.manager, server: item.manager_server, name, stand, computer, why })
}

/// The rows of every assignment that has one, oldest first.
pub fn rows_of(items: &[Assignment]) -> Vec<Row> {
    items.iter().filter_map(row_of).collect()
}

/// The rows of the Manager that is the pane `pane` of the run `run` of the session server now, in the order they were asked: the pane that has the number after the server was started again is not
/// the Manager that asked before (`same_run`), and a row that says no run goes by the number alone.
pub fn rows_for(rows: &[Row], pane: u32, run: Option<u64>) -> impl Iterator<Item = &Row> {
    rows.iter().filter(move |row| row.manager == pane && same_run(row.server, run))
}

/// Whether something is still to be done for a row: it waits for a Computer or its start is being made. A row that is held waits for the person only.
pub fn busy(rows: &[Row]) -> bool {
    rows.iter().any(|row| row.stand != Stand::Held)
}

/// How a file stands now, as a look takes it: when it changed and its length; none where it is not there.
fn mark_of(store: &Store) -> Option<Mark> {
    let meta = std::fs::metadata(store.file()).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Reads the ledger when its file is not the one that `last` saw (or `last` is none), and says what the rows are now. A ledger that cannot be read has no rows to show and is left alone.
pub fn look(store: &Store, last: Option<Mark>) -> Looked {
    let seen = mark_of(store);
    if seen.is_some() && seen == last {
        return Looked { rows: None, watching: None, helpers: None, seen };
    }
    match (seen, store.read()) {
        (Some(_), Ok(ledger)) => Looked { rows: Some(rows_of(&ledger.items)), watching: Some(watching(&ledger.items)), helpers: Some(helpers_of(&ledger.items)), seen },
        // The file is gone (or never was): nothing is waiting.
        (None, _) => Looked { rows: Some(Vec::new()), watching: Some(Watching::Off), helpers: Some(Vec::new()), seen },
        // A file that cannot be read now (a newer Cursio's, or one being written): the last rows stand and the next look tries again.
        (Some(_), Err(_)) => Looked { rows: None, watching: None, helpers: None, seen: None },
    }
}

/// The Computer that work waits for and why: the first reason that waiting can mend (the Computer comes back, has room again, its account is refilled); where none can, the first that was
/// looked at, so that a row still says something about a start that is about to be refused.
fn mending(reasons: &[(Option<String>, Why)]) -> Option<&(Option<String>, Why)> {
    reasons.iter().find(|(_, why)| why.may_pass()).or_else(|| reasons.first())
}
