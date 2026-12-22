//! The scheduler: the thread of the session server that starts what the config's `[[schedule]]` entries say when it is
//! due, follows each run until its seats are done, and writes what happened to the history (`runs.rs`).
//!
//! What is decided is in `Engine`, which knows no clock, no socket and no file: it is told the time and given a `Host`
//! that starts, looks at and ends panes, and that is all the tests need. `Live` is the host of the real server and
//! `start` is the thread that drives the engine once a second.
//!
//! A computer that sleeps, or a clock that is set, never makes a burst: a schedule that was due while nothing ran is
//! made up once (when it was not too long ago), a clock that goes back arms every schedule again from where it is.
//! A run is written to the history before its pane is asked for, so a server that ends in between is not made up for
//! by giving the same work to a second agent.

use crate::config::{self, Config, Overlap, ScheduleConfig};
use crate::control;
use crate::runs::{self, Run, Seat, Status};
use crate::schedule::{self, Spec};
use crate::schedule_check::{self, Checked};
use crate::server::Line;
use crate::wire::{AgentState, Launch, PaneInfo, Request};
use crate::zone::{Unix, Zone};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How often, in seconds, the panes of the runs that go on are looked at.
const LOOK_EVERY: i64 = 2;
/// How often the files that an event waits on are looked at.
const FILES_EVERY: i64 = 5;
/// A run that was due this long ago, or less, is still made up; a later one is only told as skipped. Someone who opens the
/// laptop at nine at night does not want the morning's run then.
pub(crate) const CATCH_UP: i64 = 12 * 3600;
/// An `every` automation has a short catch-up window: if the computer or server was off past this, it is skipped and
/// armed from now instead of running hours or days late.
const LATE_WINDOW: i64 = 15 * 60;
/// Later than this, a run is a catch-up and not the run of its time.
const LATE: i64 = 90;
/// A clock that is found this far before where it was has been set back.
const JUMP_BACK: i64 = 60;
/// How often, in seconds, the zone of this computer is looked at again for the Automations that keep its time.
const ZONE_EVERY: i64 = 30;
/// What the seat is called in a schedule's run.
const SEAT: &str = "run";
/// How many times one Automation may start inside one chain of Automations that follow one another (`on agent_done`). Two of them that wait for each other's agent would otherwise start
/// each other for ever: the fourth start is not made, and the history says so.
const CHAIN_CAP: usize = 3;

pub(crate) fn unix_now() -> Unix {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

/// A stretch of the wall clock that the steady clock did not go through, at least this long, is a sleep of the computer (or a step of the clock forward) and not a slow turn of the loop.
const SLEPT: i64 = 60;

/// What of `wall` seconds on the wall clock was slept, when `steady` is how long the clock that stands still while the computer sleeps went on: none for a stretch under `SLEPT`, and none
/// for a wall clock that stood still or went back (`Engine::put_back` is for that).
fn slept_by(wall: i64, steady: Duration) -> i64 {
    let lost = wall.saturating_sub(i64::try_from(steady.as_secs()).unwrap_or(i64::MAX));
    if lost >= SLEPT { lost } else { 0 }
}

/// The Automations that wait for something on GitHub (`on github pr_opened`): what is asked of the host for them, and what the host keeps between two looks.
pub(crate) mod github;

/// When an Automation runs next, told without arming or starting anything: the next three times on the clock of its zone, or why there are none.
pub(crate) mod preview;

/// The Automations that wait for an agent to fail (`on agent_failed`): a rescuer is started once for each failure of a seat, and never again for a seat that fails straight after it.
mod rescue;

/// Which server gave the pane of each seat that the host started: a seat is its pane on that server and on no other, and one that cannot be shown to be is not acted on.
mod held;
use held::Held;

/// What the agent of a run used, as its own session file says it, and how the host comes to that file.
mod used;
use used::Said;

// ---- what a run starts ---------------------------------------------------------------------

/// What one run starts: a pane named after the run (`nightly-7/run`).
#[derive(Clone, Debug)]
pub struct Job {
    pub run: u64,
    pub name: String,
    pub cwd: Option<String>,
    pub command: String,
    pub prompt: Option<String>,
    pub machine: Option<String>,
}

/// The pane that a schedule starts, named after the run (`nightly-7/run`) so that the panes of runs never meet, and a
/// person sees whose they are.
pub fn job_for(schedule: &ScheduleConfig, id: u64) -> Result<Job, String> {
    // An agent is asked its prompt; a program is run and the pane ends with it, so that it is seen to be done.
    let (command, prompt) = match (schedule.agent_name(), schedule.command_text()) {
        (Some(agent), _) => (agent.to_string(), schedule.prompt_text().map(str::to_string)),
        (None, Some(command)) => (format!("{command}; exit"), None),
        (None, None) => return Err("it starts nothing".to_string()),
    };
    let home = crate::procinfo::home();
    let cwd = schedule.project_dir().map(|dir| crate::worktree::expand(dir, home.as_deref()));
    let front = config::rig_word(&format!("{}-{id}", schedule.name));
    let name = format!("{front}/{SEAT}");
    Ok(Job {
        run: id,
        name,
        cwd,
        command,
        prompt,
        machine: schedule.machine_name().map(str::to_string),
    })
}

/// Whether `front` is the front of a pane of a run of the schedule `name`: `name-12`.
fn is_run_of(front: &str, name: &str) -> bool {
    let Some(rest) = front.get(name.len()..) else {
        return false;
    };
    front[..name.len()].eq_ignore_ascii_case(name)
        && rest.strip_prefix('-').is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a pane is `schedule/seat`: of a named pane `schedule/seat`, or of a run of the schedule called `schedule`, so that
/// one schedule can follow another.
pub fn is_seat(pane: &str, rig: &str, seat: &str) -> bool {
    let Some((front, name)) = pane.rsplit_once('/') else {
        return false;
    };
    name.eq_ignore_ascii_case(seat) && (front.eq_ignore_ascii_case(rig) || is_run_of(front, rig))
}

/// The glob that an event waits on, made absolute where the schedule says where its things are, and `~` written out.
fn watch_glob(schedule: &ScheduleConfig, glob: &str) -> String {
    let home = crate::procinfo::home();
    let tilde = |path: &str| match (path.strip_prefix('~'), &home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(crate::os_paths::separators()) => format!("{}{rest}", home.display()),
        _ => path.to_string(),
    };
    let glob = tilde(glob);
    // A glob is written with `/` between folders on every system (`schedule::glob_matches` holds it against paths written so), so what
    // Windows wrote with `\` (a home folder, a root of the disk) is turned into the same words.
    let made = if crate::os_paths::is_rooted(&glob) {
        glob
    } else {
        match schedule.project_dir() {
            // A `.\` that a prompt wrote in front is a `./` as well: the dot is no folder of the project.
            Some(root) => format!("{}/{}", tilde(root).trim_end_matches(crate::os_paths::separators()), crate::os_paths::with_slashes(&glob).trim_start_matches("./")),
            None => glob,
        }
    };
    crate::os_paths::with_slashes(&made).into_owned()
}

// ---- how a run stands ---------------------------------------------------------------------

/// What a seat of a run is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Working,
    /// Waits on a question that only the person can answer.
    Waiting(String),
    Done,
    Failed(String),
}

/// How many seconds a program has to come up in front of the shell it was typed into.
const SETTLE: i64 = 30;

/// What a pane says of its seat: an agent by what it last said, a program by how it ended. A pane that is not there
/// was closed by the person, and there is nothing left to wait for. A seat that said nothing and has the shell in
/// front again, after the time to start, is an agent that ended (an agent that is running says something). What a shell is called is the one
/// table that every place asks (`procinfo::is_shell`), so a seat on a Computer whose shell is `pwsh`, `xonsh` or `elvish` ends as one on a Mac does.
pub fn look_of(pane: Option<&PaneInfo>, age: i64) -> Look {
    let Some(pane) = pane else {
        return Look::Done;
    };
    match (pane.exited, &pane.status) {
        (Some(0), _) => Look::Done,
        (Some(code), _) => Look::Failed(format!("{} ended with code {code}", pane.name.as_deref().unwrap_or("a seat"))),
        (None, Some(status)) => match status.state {
            AgentState::Working => Look::Working,
            AgentState::Waiting => {
                let question = status.message.clone().filter(|text| !text.trim().is_empty());
                Look::Waiting(question.unwrap_or_else(|| "waits for you".to_string()))
            }
            AgentState::Done => Look::Done,
            AgentState::Error => Look::Failed(status.message.clone().unwrap_or_else(|| "the agent reported an error".to_string())),
        },
        (None, None) if age >= SETTLE && crate::procinfo::is_shell(&pane.process) => Look::Done,
        (None, None) => Look::Working,
    }
}

/// How a run stands, from its seats, when it began `age` seconds ago: waiting on a question comes before going on,
/// and a failure is told when nothing is left that goes on.
pub fn judge(looks: &[Look], age: i64, max_minutes: u32) -> (Status, Option<String>) {
    let waiting = looks.iter().find_map(|look| if let Look::Waiting(question) = look { Some(question.clone()) } else { None });
    let failed = looks.iter().find_map(|look| if let Look::Failed(error) = look { Some(error.clone()) } else { None });
    let goes_on = looks.iter().any(|look| matches!(look, Look::Working | Look::Waiting(_)));
    if goes_on && age >= i64::from(max_minutes) * 60 {
        let note = match waiting {
            Some(question) => format!("still going after {max_minutes} minutes, and waiting: {question}"),
            None => format!("still going after {max_minutes} minutes"),
        };
        return (Status::TimedOut, Some(note));
    }
    if let Some(question) = waiting {
        return (Status::NeedsYou, Some(question));
    }
    if looks.contains(&Look::Working) {
        return (Status::Running, None);
    }
    match failed {
        Some(error) => (Status::Failed, Some(error)),
        None => (Status::Done, None),
    }
}

// ---- the engine ----------------------------------------------------------------------------

/// What the engine needs of the world.
pub trait Host {
    /// Looks at the panes of these computers (`None` is this one), once, for what `look` and `turns` say next.
    fn refresh(&mut self, machines: &[Option<String>]);
    /// How each of the seats of a run, which began `age` seconds ago, is doing, as of the last `refresh`.
    fn look(&mut self, run: u64, seats: &[Seat], age: i64) -> Vec<Look>;
    /// The names of the panes of this computer whose agent finished a turn since the last call.
    fn turns(&mut self) -> Vec<String>;
    /// The names of the panes of this computer whose agent stopped because something went wrong since the last call: each failure once (what a pane said before it was first seen is no news). A host that cannot tell says none.
    fn failures(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// Starts the run. The seats that are up; or why none is, with what was started ended again.
    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String>;
    /// Ends panes.
    fn close(&mut self, seats: &[Seat]);
    /// Whether the files that the glob matches have changed since it was last asked of.
    fn changed(&mut self, glob: &str) -> bool;
    /// What went wrong after a run began, in what it did in the background: the run, and what to tell.
    fn notes(&mut self) -> Vec<(u64, String)>;
    /// Asks GitHub what happened in the folders that Automations wait on (`on github ...`), and does not wait for the answer: `watches` is everything that is waited for now, and what is not in it is forgotten.
    /// What GitHub said comes back through `github_heard`. A host that has no GitHub to ask asks nothing.
    fn github_ask(&mut self, _watches: &[github::Watch]) {}
    /// What GitHub said since this was last asked: what is new for each folder and event that was waited for.
    fn github_heard(&mut self) -> Vec<github::Heard> {
        Vec::new()
    }
    /// Runs the free check of an Automation (`only_if`) in `cwd`, and says what it came to. A host that has no way to run one says that it spoke, so that the run starts.
    fn check(&mut self, _command: &str, _cwd: Option<&str>) -> Checked {
        Checked::Said
    }
    /// The config that is in force now, told when the thread has read it again: the computers and the other words that the host looks things up in. A host that looks nothing up in it ignores it.
    fn config_read(&mut self, _config: &Config) {}
    /// What the agent `agent` used in the seats of a run that has just ended, as it recorded it (`runs::Spent`): asked once, as the run ends. What is not known is none, and it is never made up: not from a time,
    /// nor from a price. A host that has no way to know says none.
    fn spent(&mut self, _agent: &str, _seats: &[Seat]) -> Option<runs::Spent> {
        None
    }
}

struct Slot {
    schedule: ScheduleConfig,
    spec: Spec,
    zone: Zone,
    /// When it is next due: never, for an event.
    due: Option<Unix>,
    /// A run that is due while another goes on, and waits for it (`on_overlap = "queue"`): what started it.
    queued: Option<String>,
    /// The files that an event waits on changed last at this time, and are not quiet yet.
    changed: Option<Unix>,
    /// What keeps GitHub from being asked for an event that waits on it, as it was last told in the history (`LookTrouble::kind`): it is told once, and again after a look that went well.
    github_trouble: Option<&'static str>,
    /// Its times are the clock's of this computer: it names no zone, and its time is one of a day (`at`, a calendar). The zone is looked at again as the computer's changes (`follow_zone`).
    local: bool,
    /// A moment that this engine told done (it ran, was made up, or came too late): its time is gone for good. The history cannot always say so after a correction of the clock, for a run that
    /// went on at the correction began before the moment by the clock that was put right (`put_back`), so a clock that is put back across it, or a zone that is taken up, asks this and not the history.
    used: bool,
    /// The latest time of a calendar (`daily 09:00`) that has come due, as `start_due` found it, and what a run that begins for its time from now on is the run of (`Engine::moments`): a time of a calendar
    /// has no key to say that it was used, so the line of that run is the only word that it was. An interval, an event and a moment have none here (a moment has its own instant, `schedule::instant_of`).
    came: Option<Unix>,
}

impl Slot {
    /// When it is due from `now`, as `first_due` has it, except that a moment that this engine began has nothing to come.
    fn due_again(&self, runs: &[Run], now: Unix, remember: bool) -> Option<Unix> {
        if self.used {
            return None;
        }
        first_due(runs, &self.spec, &self.zone, &self.schedule, now, remember, None)
    }
}

fn same(a: &ScheduleConfig, b: &ScheduleConfig) -> bool {
    a.name == b.name && a.when == b.when && a.tz == b.tz && a.enabled == b.enabled
}

static ARMED_AT: OnceLock<Mutex<BTreeMap<String, Unix>>> = OnceLock::new();

fn armed_map() -> &'static Mutex<BTreeMap<String, Unix>> {
    ARMED_AT.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Where the table of marks is kept: one file for every program that writes or reads it (the server, `cursio schedule`, a window).
#[cfg(not(test))]
fn armed_path() -> Option<PathBuf> {
    Some(crate::config::data_dir().join("schedule-armed.json"))
}

/// A test has no such file unless it names one (`marks_in_test`): the tests of a run would otherwise write one table.
#[cfg(test)]
fn armed_path() -> Option<PathBuf> {
    ARMED_FILE.with(|file| file.borrow().clone())
}

#[cfg(test)]
thread_local! {
    static ARMED_FILE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// What `marks_in_test` hands out: dropping it puts the thread of the test back to having no file of marks.
#[cfg(test)]
pub(crate) struct MarksInTest;

#[cfg(test)]
impl Drop for MarksInTest {
    fn drop(&mut self) {
        ARMED_FILE.with(|file| *file.borrow_mut() = None);
    }
}

/// For as long as the result is held, the marks of this test's thread are kept in `path` as a program keeps them: `save_armed` writes there, and `armed_at` and a start of the server read there.
#[cfg(test)]
pub(crate) fn marks_in_test(path: &Path) -> MarksInTest {
    ARMED_FILE.with(|file| *file.borrow_mut() = Some(path.to_path_buf()));
    MarksInTest
}

/// Records in memory that `name` was armed from `at` so `schedule_cmd::next_due` agrees with `Engine`.
pub fn note_armed(name: &str, at: Unix) {
    lock(armed_map()).insert(name.to_string(), at);
}

/// The table of marks in `path`: empty where there is no file, where it cannot be read and where it is no table of times.
fn read_armed(path: &Path) -> BTreeMap<String, Unix> {
    std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// What the file of marks says, which is what every program has of the others' marks.
fn stored_marks() -> BTreeMap<String, Unix> {
    armed_path().map(|path| read_armed(&path)).unwrap_or_default()
}

/// Records that `name` was armed from `at` both in memory and on disk for CLI and window readers. The file is every program's: it is read again and only `name` is put in it, because a program that
/// began later holds none of the others' marks in its memory, and writing its own table over the file would take them away.
pub fn save_armed(name: &str, at: Unix) {
    note_armed(name, at);
    save_mark(name, at);
}

/// Puts in the file of marks only that `name` was armed from `at`: what a program that writes a switch on of an Automation (`config_edit`) leaves for a server that is not running to find when it starts, and for the
/// list of every program. A server that is running reads the file again by itself and arms from its own time, which takes the place of this one (`save_armed`).
pub(crate) fn save_mark(name: &str, at: Unix) {
    if let Some(path) = armed_path() {
        let mut stored = read_armed(&path);
        stored.insert(name.to_string(), at);
        let _ = write_armed(&path, &stored);
    }
}

/// The Automations that `after` has on and `before` had off, as `after` names them: what a write of the config file that does that is a switch on of, and is marked for (`save_mark`). A new one is not one of them (it has no
/// run for a start to go on from), nor is one that was on, one that is off, or one that went away.
pub(crate) fn switched_on(before: &[ScheduleConfig], after: &[ScheduleConfig]) -> Vec<String> {
    let held = |one: &ScheduleConfig| crate::config::rig_held(&one.name);
    after.iter().filter(|now| now.enabled && before.iter().any(|was| !was.enabled && held(was) == held(now))).map(|now| now.name.clone()).collect()
}

/// Puts the table of armed schedules in `path`, whole or not at all: a write that is cut (a full disk, a folder that cannot be written
/// in) leaves the file that was there, and a program that reads it meanwhile (`cursio schedule`, a window) never meets half of it.
/// It takes the path so that a test can reach it: `save_armed` does not write in tests.
fn write_armed(path: &Path, armed: &BTreeMap<String, Unix>) -> std::io::Result<()> {
    let text = serde_json::to_string(armed)?;
    crate::scrollsave::write_atomic_file(path, text.as_bytes(), 0o600)
}

/// When `name` was last armed from `now` (for instance when re-enabled after being off): what this program noted, else what the file of marks says.
pub fn armed_at(name: &str) -> Option<Unix> {
    let noted = lock(armed_map()).get(name).copied();
    noted.or_else(|| stored_marks().get(name).copied())
}

/// Whether a run of `name` is the run of the moment `at`: one that began at its time (`schedule`) or that made it up (`catch-up`), and began at or after it.
/// A run by hand (`manual`) is not: running a moment now does not use it up.
fn is_run_of_moment(run: &Run, name: &str, at: Unix) -> bool {
    run.schedule == name && (run.why == "schedule" || run.why == "catch-up") && run.started >= at
}

/// Whether the moment of an entry (`when = "at 2026-11-06 09:00"`) has been used: the entry is told done (the scheduler writes that when the time comes), or
/// the history has a run of its time. The history is the second word because the entry is told done a moment after the run begins, and a write that failed
/// leaves the history as the only one. An entry that is no moment has not been used.
pub(crate) fn once_ran(schedule: &ScheduleConfig, runs: &[Run]) -> bool {
    if schedule.is_done() {
        return true;
    }
    let (Ok(spec), Ok(zone)) = (schedule.spec(), schedule.zone()) else {
        return false;
    };
    schedule::instant_of(&spec, &zone).is_some_and(|at| runs.iter().any(|run| is_run_of_moment(run, &schedule.name, at)))
}

/// Whether the time `at` of a moment came before `mark`, when the Automation was armed (switched on again, or made new): it came while the Automation was off, or before it was there. A moment that is
/// behind that is not run, by a server that goes on (`reload` arms what is still ahead) nor by one that starts after it, and it is not due in the list that tells when each is next. A mark that is ahead
/// of the clock (put back since) says nothing.
pub(crate) fn behind_the_mark(at: Unix, mark: Option<Unix>, now: Unix) -> bool {
    mark.is_some_and(|armed| armed <= now && at <= armed)
}

/// When a moment is due. Never once it has been used (`once_ran`). At the start of the server (`remember`) it is the moment itself, also when that
/// is behind (`start_due` makes it up inside `CATCH_UP`, and says that it was missed after it), unless it is behind the `mark` that the start finds (`behind_the_mark`); on a new config it is what is still ahead.
fn once_due(runs: &[Run], spec: &Spec, zone: &Zone, schedule: &ScheduleConfig, now: Unix, remember: bool, mark: Option<Unix>) -> Option<Unix> {
    let at = schedule::instant_of(spec, zone)?;
    if once_ran(schedule, runs) || behind_the_mark(at, mark, now) {
        return None;
    }
    (remember || at > now).then_some(at)
}

/// When `name` last began on its time (`schedule`) or made one up (`catch-up`), as the history has it at `now`. A run that is dated after `now` was begun by a clock that was ahead and
/// was put right since: it is taken as begun now, for a schedule that goes on from a date that has not come is held back until the clock reaches it.
pub(crate) fn last_began(runs: &[Run], name: &str, now: Unix) -> Option<Unix> {
    runs.iter().filter(|run| run.schedule == name && (run.why == "schedule" || run.why == "catch-up")).map(|run| run.started.min(now)).max()
}

/// Where an Automation that repeats goes on from: the later of when it last began a run (`last_began`) and `mark`, when it was armed (switched on again, or changed). What was due before the mark came
/// while it was off or was another one, and is not owed. A mark that is ahead of the clock says nothing. It is what a start of the server and the list that tells when each is next (`schedule_cmd::next_due`) both go on from.
pub(crate) fn counted_from(runs: &[Run], name: &str, now: Unix, mark: Option<Unix>) -> Option<Unix> {
    last_began(runs, name, now).into_iter().chain(mark.filter(|armed| *armed <= now)).max()
}

/// When a schedule is next due, from when it last ran (or was armed, `counted_from`) and not from now on a restart, so that what was due while the
/// server was not running is found and made up. `mark` is the one that the file says, which only a start of the server asks. Nothing for an event.
fn first_due(runs: &[Run], spec: &Spec, zone: &Zone, schedule: &ScheduleConfig, now: Unix, remember: bool, mark: Option<Unix>) -> Option<Unix> {
    if matches!(spec, Spec::Once { .. }) {
        return once_due(runs, spec, zone, schedule, now, remember, mark);
    }
    let after = remember.then(|| counted_from(runs, &schedule.name, now, mark)).flatten();
    schedule::next_after(spec, after.unwrap_or(now), zone)
}

pub struct Engine {
    config: Config,
    slots: Vec<Slot>,
    /// Every run that is kept, oldest first.
    runs: Vec<Run>,
    next_id: u64,
    last: Unix,
    looked: Unix,
    polled: Unix,
    /// When the panes of a run are ended, if the person has not by then: twice its time.
    deadlines: Vec<(Unix, u64)>,
    /// The runs that changed since the last `take_changed`.
    touched: Vec<u64>,
    /// The moments (`at ...`) whose time has come since the last `take_finished`: the name of the entry and the `when` it was told as, to be
    /// written into the config as done.
    finished: Vec<(String, String)>,
    /// For a run that an agent's turn started (`on agent_done`): the Automations that led to it, the first first and its own last. A pane of the person's own, or of a run that was started by a clock or
    /// by files, begins a chain, and its run has none. It is kept in memory: a server that starts again begins every chain anew.
    chains: HashMap<u64, Vec<String>>,
    /// The chain that a run which waits for the one before it (`on_overlap = "queue"`) will have, by the name of its Automation.
    queued_chains: HashMap<String, Vec<String>>,
    /// The rescuers that were started, as the name of the Automation and the pane that it was started for, until that pane finishes a turn (`rescue`): a worker that fails again straight after its rescuer is not rescued again,
    /// which is what keeps a rescuer and a worker that fails every time from running for ever. It is kept in memory: a server that starts again begins anew.
    rescued: Vec<(String, String)>,
    /// When GitHub was last asked what the Automations that wait on it need.
    github_asked: Unix,
    /// When the zone of this computer was last looked at.
    zoned: Unix,
    /// For a run that goes on: the seconds in which the computer slept or the clock was stepped forward (`slept`). They are no part of its age. In memory only: a server that starts again ends what was going.
    slept: HashMap<u64, i64>,
    /// The Automations that the guard switched off since the last `take_switched_off`: the thread writes `enabled = false` for each into the config.
    switched_off: Vec<String>,
    /// The time limit (`max_minutes`) that each Automation had when the config last named it, so that a run which goes on when its Automation is taken out of the config (removed, renamed, a line
    /// half written) keeps the limit it was given and is not timed out at an hour. In memory only.
    limits: HashMap<String, u32>,
    /// For a run that this engine began for a moment (`at ...`) or for a time of a calendar (`daily 09:00`), by that time or as a catch-up: the instant of that time. A run by hand is no run of a time.
    /// In memory only (`as_written`).
    moments: HashMap<u64, Unix>,
    /// What writes a run down before its pane is asked for (`write_ahead`), which the thread that keeps the history gives. A pane is asked for in a step and the runs are written after it, so a server that
    /// ends in between has started an agent that no line of the history knows, and its next start makes the same time up and gives the same work again.
    ahead: Option<Box<dyn Fn(&Run) + Send + Sync>>,
}

impl Engine {
    /// An engine for a config, with the history as it was. A run that was going when the server stopped is over: its
    /// panes died with the server. Those runs, as they are now, are the second answer, to be written down. A line with a seat is a run that went on, and says so. A line with none is the one that was written before
    /// its pane was asked for (`write_ahead`), and the server may have stopped before the agent was asked for or just after: it says that it is not known whether the run started, and never that it went on. Neither is
    /// given again by itself, for the time of each was used up when its line was written (`counted_from`); a person's Run now is the one more try.
    pub fn new(config: Config, history: Vec<Run>, now: Unix) -> (Engine, Vec<Run>) {
        let mut runs = history;
        let mut recovered = Vec::new();
        for run in &mut runs {
            if !run.status.over() {
                run.status = Status::Failed;
                run.finished = Some(now);
                let said = if run.seats.is_empty() { crate::runs::STOPPED_BEFORE_SEAT } else { crate::runs::STOPPED_WHILE_RAN };
                run.note = Some(said.to_string());
                run.read = false;
                recovered.push(run.clone());
            }
        }
        let next_id = runs.iter().map(|run| run.id).max().map_or(1, |id| id + 1);
        let mut engine = Engine {
            config: Config::default(),
            slots: Vec::new(),
            runs,
            next_id,
            last: now,
            looked: now - LOOK_EVERY,
            polled: now - FILES_EVERY,
            deadlines: Vec::new(),
            touched: Vec::new(),
            finished: Vec::new(),
            chains: HashMap::new(),
            queued_chains: HashMap::new(),
            rescued: Vec::new(),
            github_asked: now - github::EVERY,
            zoned: now,
            slept: HashMap::new(),
            switched_off: Vec::new(),
            limits: HashMap::new(),
            moments: HashMap::new(),
            ahead: None,
        };
        engine.arm(config, now, true);
        (engine, recovered)
    }

    /// Has `write` put each run down before its pane is asked for, as the line that the history will have of it until its step is over: going, and with no seat yet. A start of the server that
    /// finds that line ends the run as one that the server left going (`new`) and goes on from its time, where it would find nothing, make the same time up and give the same work to a second agent.
    /// What `write` cannot write does not stop the run: it is started as it was, and a server that ends then leaves no line, as it always did.
    pub fn write_ahead(&mut self, write: impl Fn(&Run) + Send + Sync + 'static) {
        self.ahead = Some(Box::new(write));
    }

    fn write_ahead_of(&self, run: &Run) {
        if let Some(write) = &self.ahead {
            write(&self.as_written(run.clone()));
        }
    }

    /// Takes a new config. A schedule that is the same keeps when it is due and what waits; one that is new or that
    /// says something else is armed from now, as it is not what the history is about.
    pub fn reload(&mut self, config: Config, now: Unix) {
        self.arm(config, now, false);
    }

    fn arm(&mut self, config: Config, now: Unix, remember: bool) {
        // A start goes on from the history and from the marks that the file has, read once: what an earlier life of the server in this program noted is forgotten, and the file is left as it is, for
        // the marks are the file's (it is the one place where a program that began later, and the list, find when an Automation was switched on again).
        let stored = if remember { stored_marks() } else { BTreeMap::new() };
        if remember {
            let mut map = lock(armed_map());
            for schedule in &config.schedules.list {
                map.remove(&schedule.name);
            }
        }
        let mut slots = Vec::new();
        for schedule in &config.schedules.list {
            self.limits.insert(schedule.name.clone(), schedule.max_minutes);
            let (Ok(spec), Ok(zone)) = (schedule.spec(), schedule.zone()) else {
                continue;
            };
            let carried = self
                .slots
                .iter_mut()
                .find(|slot| same(&slot.schedule, schedule))
                .map(|slot| (slot.due, slot.used, slot.queued.take(), slot.changed.take(), slot.github_trouble.take(), slot.came));
            let (due, used, queued, changed, github_trouble, came) = match carried {
                Some(carried) => carried,
                None => {
                    if !remember && schedule.enabled {
                        save_armed(&schedule.name, now);
                    }
                    (first_due(&self.runs, &spec, &zone, schedule, now, remember, stored.get(&schedule.name).copied()), false, None, None, None, None)
                }
            };
            let local = schedule.tz.as_deref().is_none_or(|tz| tz.trim().is_empty()) && matches!(spec, Spec::At(_) | Spec::Once { .. });
            slots.push(Slot { schedule: schedule.clone(), spec, zone, due, queued, changed, github_trouble, local, used, came });
        }
        self.config = config;
        self.slots = slots;
        let (slots, chains) = (&self.slots, &mut self.queued_chains);
        chains.retain(|name, _| slots.iter().any(|slot| slot.schedule.name == *name && slot.queued.is_some()));
    }

    /// Arms every schedule from `now`, as a new config arms them: a moment that has run is not armed again, for the clock that is put back
    /// across it would otherwise find it ahead and start it a second time. The entry's key and the history say so (`once_ran`), and so does the engine's own word (`Slot::used`)
    /// where the history cannot: the run of the moment that went on was taken back with the clock (`put_back`), to before the moment.
    fn rearm(&mut self, now: Unix) {
        for slot in &mut self.slots {
            slot.due = slot.due_again(&self.runs, now, false);
            slot.changed = None;
        }
        self.looked = now - LOOK_EVERY;
        self.polled = now - FILES_EVERY;
        self.github_asked = now - github::EVERY;
        self.zoned = now - ZONE_EVERY;
    }

    /// Takes up the zone of this computer when it has changed. An Automation that names no zone keeps the time of the computer's, and a person who travels moves the computer to another one: its next time is
    /// found again from now, in that zone, where it would otherwise go on in the zone of the day the server began (a moment that is behind in the new zone is made up or told missed, as at a start).
    fn follow_zone(&mut self, now: Unix) {
        if now - self.zoned < ZONE_EVERY {
            return;
        }
        self.zoned = now;
        if !self.slots.iter().any(|slot| slot.local) {
            return;
        }
        let here = Zone::local();
        for slot in self.slots.iter_mut().filter(|slot| slot.local && slot.zone != here) {
            slot.zone = here.clone();
            slot.due = slot.due_again(&self.runs, now, matches!(slot.spec, Spec::Once { .. }));
        }
    }

    /// The clock went back by `by` seconds: what the runs that go on hold of it goes back with it (when each began, and when its panes are ended). A run would otherwise stand at a negative age
    /// until the clock caught up, and its time-out, and the sight that a seat has ended, would be put off for that long. The history is written otherwise for the run of a moment or of a time of a calendar (`as_written`).
    fn put_back(&mut self, by: i64) {
        let mut going = Vec::new();
        for run in self.runs.iter_mut().filter(|run| !run.status.over()) {
            run.started -= by;
            going.push(run.id);
        }
        for (at, _) in &mut self.deadlines {
            *at -= by;
        }
        for id in going {
            self.touch(id);
        }
    }

    /// The computer slept, or the clock was stepped forward, for `by` seconds in which the runs that go on did not work (the thread finds it by `slept_by`). That stretch is no part of their age, so
    /// that a night asleep is no time out, and the panes of a run are ended at twice the time that it could work. The history keeps the time that a run began at.
    pub fn slept(&mut self, by: i64) {
        if by <= 0 {
            return;
        }
        for run in self.runs.iter().filter(|run| !run.status.over()) {
            *self.slept.entry(run.id).or_default() += by;
        }
        for (at, _) in &mut self.deadlines {
            *at += by;
        }
    }

    /// How many things keep the server from ending when nothing else does: the schedules that are on and have a time to come (a moment that
    /// has run has none), and the runs that go on.
    pub fn wanted(&self) -> usize {
        let waiting = self.slots.iter().filter(|slot| slot.schedule.enabled && !(matches!(slot.spec, Spec::Once { .. }) && slot.due.is_none()));
        waiting.count() + self.runs.iter().filter(|run| !run.status.over()).count()
    }

    /// The moments whose time has come since this was last called, each as the name of its entry and the `when` it says: the thread writes them
    /// into the config as done (`mark_done`), so that a server that starts again does not run them again.
    pub fn take_finished(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.finished)
    }

    /// The Automations that the guard switched off since this was last called: the thread writes each of them into the config as off (`switch_off_in`), so that a server
    /// that starts again, and the page of the settings, find it off.
    pub fn take_switched_off(&mut self) -> Vec<String> {
        std::mem::take(&mut self.switched_off)
    }

    /// The runs that changed since this was last called, as they are now.
    pub fn take_changed(&mut self) -> Vec<Run> {
        let ids = std::mem::take(&mut self.touched);
        ids.into_iter().filter_map(|id| self.runs.iter().find(|run| run.id == id).cloned()).collect()
    }

    /// Every run that is kept, oldest first.
    #[cfg(test)]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    fn touch(&mut self, id: u64) {
        if !self.touched.contains(&id) {
            self.touched.push(id);
        }
    }

    /// The runs are kept to the newest 500, as the history is: the quiet ones go first (`runs::forget_oldest`), and then the oldest that are over.
    fn trim(&mut self) {
        let mut over = self.runs.len().saturating_sub(runs::MOST_RUNS);
        // The run that was made last stays, quiet or not: whoever made it is about to ask for it by its number.
        let newest = self.runs.last().map(|run| run.id);
        self.runs.retain(|run| {
            if over > 0 && run.status == Status::Quiet && Some(run.id) != newest {
                over -= 1;
                false
            } else {
                true
            }
        });
        self.runs.retain(|run| {
            if over > 0 && run.status.over() {
                over -= 1;
                false
            } else {
                true
            }
        });
        if !self.chains.is_empty() {
            let kept: HashSet<u64> = self.runs.iter().map(|run| run.id).collect();
            self.chains.retain(|id, _| kept.contains(id));
            self.slept.retain(|id, _| kept.contains(id));
        }
        if !self.moments.is_empty() {
            let kept: HashSet<u64> = self.runs.iter().map(|run| run.id).collect();
            self.moments.retain(|id, _| kept.contains(id));
        }
    }

    /// A run as the history is to have it. A clock that is put back takes the start of a run that goes on back with it (`put_back`), and the run of a moment, or of a time of a calendar, then begins before its time: its line
    /// could no longer say whose run it is. A start of the server that finds neither the key of the entry (a config that cannot be written never has it; a calendar has none) nor another line would make a moment
    /// again (`once_ran`), and would find the time of a calendar still to come after that line and make it up (`last_began`). The run of a time is written as begun at that time at the earliest and as long as it
    /// went on, so that its line goes on saying whose it is. Any other run (an interval's, an event's, one by hand) is written as it is.
    fn as_written(&self, mut run: Run) -> Run {
        if let Some(&at) = self.moments.get(&run.id)
            && run.started < at
        {
            let by = at - run.started;
            run.started = at;
            run.finished = run.finished.map(|end| end + by);
        }
        run
    }

    /// The Automations that led to a pane, when a run of an Automation is its seat: the chain that a run which its agent's turn starts belongs to. Any other pane is where a chain begins.
    fn chain_of(&self, pane: &str) -> Vec<String> {
        let Some((front, _)) = pane.split_once('/') else {
            return Vec::new();
        };
        let Some(id) = front.rsplit_once('-').and_then(|(_, digits)| digits.parse::<u64>().ok()) else {
            return Vec::new();
        };
        // The number must be the one of a run whose pane this is: a pane of the person's own that is called `build-7/lead` is not the seat of run 7 of another name.
        if !self.runs.iter().any(|run| run.id == id && is_run_of(front, &run.schedule)) {
            return Vec::new();
        }
        self.chains.get(&id).cloned().unwrap_or_default()
    }

    fn remember_chain(&mut self, id: u64, chain: Vec<String>) {
        if !chain.is_empty() {
            self.chains.insert(id, chain);
        }
    }

    fn active(&self, name: &str) -> Option<&Run> {
        self.runs.iter().rev().find(|run| run.schedule == name && !run.status.over())
    }

    /// What the agent of the run at `at` used, as the host knows it: asked of a run of an Automation that starts an agent, and of none that starts a program (it has no session to read). An Automation that is
    /// not in the config any more has no agent to ask of, and what it used is not known.
    fn spent_of(&self, at: usize, host: &mut dyn Host) -> Option<runs::Spent> {
        let run = &self.runs[at];
        let agent = self.slots.iter().find(|slot| slot.schedule.name == run.schedule)?.schedule.agent_name()?;
        host.spent(agent, &run.seats)
    }

    /// How long a run of `name` may go on: what the Automation says now, or what it said when it was last in the config.
    fn max_minutes(&self, name: &str) -> u32 {
        let named = self.slots.iter().find(|slot| slot.schedule.name == name).map(|slot| slot.schedule.max_minutes);
        named.or_else(|| self.limits.get(name).copied()).unwrap_or(60)
    }

    /// Starts a run of a schedule, whatever it is doing, and says what became of it. A run that comes by itself first asks the free check of its Automation, when it has one
    /// (`only_if`): one whose check printed nothing is a quiet run, which starts nothing and wakes no agent, and one whose check could not be run has failed. A run that a person
    /// asked for by hand never asks it.
    fn begin(&mut self, i: usize, why: &str, now: Unix, host: &mut dyn Host) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let schedule = self.slots[i].schedule.clone();
        self.slots[i].changed = None;
        if matches!(why, "schedule" | "catch-up")
            && let Some(at) = schedule::instant_of(&self.slots[i].spec, &self.slots[i].zone).or(self.slots[i].came)
        {
            self.moments.insert(id, at);
        }
        let mut run = Run {
            id,
            schedule: schedule.name.clone(),
            started: now,
            finished: None,
            status: Status::Running,
            why: why.to_string(),
            seats: Vec::new(),
            note: None,
            read: false,
            finding: None,
            spent: None,
        };
        let job = job_for(&schedule, id).map(|job| github::with_event(job, &schedule, why));
        let asked = match (&job, schedule.only_if_text()) {
            (Ok(job), Some(check)) if why != "manual" => Some(host.check(check, job.cwd.as_deref())),
            _ => None,
        };
        if let Some(Checked::Reported(found)) = &asked {
            run.finding = Some(*found);
        }
        match (asked, job) {
            (Some(Checked::Quiet), _) => {
                run.status = Status::Quiet;
                run.finished = Some(now);
                run.read = true;
                run.note = Some("its check printed nothing".to_string());
            }
            (Some(Checked::Failed(error)), _) => {
                run.status = Status::Failed;
                run.finished = Some(now);
                run.note = Some(format!("its check failed: {error}"));
            }
            (_, job) => {
                let started = match job {
                    Ok(job) => {
                        // The run is on the history before its pane exists: a server that ends before the step does leaves this line, and the next start does not give the work again.
                        self.write_ahead_of(&run);
                        host.start(&job)
                    }
                    Err(error) => Err(error),
                };
                match started {
                    Ok(seats) => {
                        run.seats = seats;
                        self.deadlines.push((now + i64::from(schedule.max_minutes) * 120, id));
                    }
                    Err(error) => {
                        run.status = Status::Failed;
                        run.finished = Some(now);
                        run.note = Some(error);
                    }
                }
            }
        }
        self.runs.push(run);
        self.trim();
        self.touch(id);
        id
    }

    /// A run that was not made, so that the history says so.
    fn skip(&mut self, name: &str, why: &str, now: Unix, note: String) {
        let id = self.next_id;
        self.next_id += 1;
        self.runs.push(Run {
            id,
            schedule: name.to_string(),
            started: now,
            finished: Some(now),
            status: Status::Skipped,
            why: why.to_string(),
            seats: Vec::new(),
            note: Some(note),
            read: true,
            finding: None,
            spent: None,
        });
        self.trim();
        self.touch(id);
    }

    /// A schedule is due, or its event happened: it starts, unless the run before it goes on.
    fn fire(&mut self, i: usize, why: &str, now: Unix, host: &mut dyn Host) {
        self.fire_in(i, why, now, host, Vec::new());
    }

    /// The same for a run that has a chain behind it (`chain`, which ends with this Automation), which it keeps if it waits for the run before it. It says whether a run began or now waits for the one before it:
    /// not when the run was skipped, or one was waiting already.
    fn fire_in(&mut self, i: usize, why: &str, now: Unix, host: &mut dyn Host, chain: Vec<String>) -> bool {
        let name = self.slots[i].schedule.name.clone();
        if let Some(going) = self.active(&name).map(|run| run.id) {
            return match self.slots[i].schedule.on_overlap {
                Overlap::Queue if self.slots[i].queued.is_none() => {
                    self.slots[i].queued = Some(why.to_string());
                    self.queued_chains.insert(name, chain);
                    true
                }
                Overlap::Queue => false,
                Overlap::Skip => {
                    self.skip(&name, why, now, format!("run {going} was still going"));
                    false
                }
            };
        }
        let id = self.begin(i, why, now, host);
        self.remember_chain(id, chain);
        true
    }

    /// Starts a run of the schedule at once, as a person asks: also one that is off, and not while it goes on.
    pub fn run_now(&mut self, name: &str, now: Unix, host: &mut dyn Host) -> Result<Run, String> {
        let names: Vec<&str> = self.slots.iter().map(|slot| slot.schedule.name.as_str()).collect();
        let i = self
            .slots
            .iter()
            .position(|slot| slot.schedule.name.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| {
                if names.is_empty() {
                    format!("no schedule is called {name}: there are none that can run (`cursio doctor` says what is wrong with them)")
                } else {
                    format!("no schedule is called {name} (there are: {})", names.join(", "))
                }
            })?;
        let schedule = self.slots[i].schedule.name.clone();
        if let Some(going) = self.active(&schedule) {
            return Err(format!("{schedule} is running already (run {})", going.id));
        }
        let id = self.begin(i, "manual", now, host);
        self.runs.iter().find(|run| run.id == id).cloned().ok_or_else(|| "the run is gone".to_string())
    }

    /// Does what is due at `now`: follows the runs, starts what is due, ends what is overdue.
    pub fn step(&mut self, now: Unix, host: &mut dyn Host) {
        if now + JUMP_BACK < self.last {
            self.put_back(self.last - now);
            self.rearm(now);
        }
        self.last = now;
        self.end_old(now, host);
        if now - self.looked >= LOOK_EVERY {
            self.looked = now;
            self.follow(now, host);
        }
        for (id, note) in host.notes() {
            if let Some(run) = self.runs.iter_mut().find(|run| run.id == id && !run.status.over()) {
                run.status = Status::Failed;
                run.finished = Some(now);
                run.read = false;
                run.note = Some(note);
                self.touch(id);
            }
        }
        // What failed is counted before anything is started on its account: the start that waited for a run must not wake an agent for the failure that switches its Automation off.
        self.guard(now);
        for i in 0..self.slots.len() {
            if self.slots[i].queued.is_some() && self.active(&self.slots[i].schedule.name).is_none() {
                let why = self.slots[i].queued.take().unwrap_or_default();
                let chain = self.queued_chains.remove(&self.slots[i].schedule.name).unwrap_or_default();
                let id = self.begin(i, &why, now, host);
                self.remember_chain(id, chain);
            }
        }
        self.follow_zone(now);
        self.start_due(now, host);
        self.watch_files(now, host);
        self.watch_github(now, host);
        self.guard(now);
    }

    /// The guard: an Automation whose runs failed `runs::GUARD_AFTER` times one after another is switched off, here at once (nothing more of it starts, what waits for a
    /// run is dropped) and, by `take_switched_off`, in the config. The history says so in a line of its own, which is also where the next count begins. It looks at the runs
    /// that changed, so a run that fails in any of the ways (it could not start, a pane said so, the time ran out) is counted the same, except that a failure of the provider, of a limit or of
    /// the network is not the run's own and is not counted (`runs::Blame`).
    fn guard(&mut self, now: Unix) {
        let mut failed: Vec<String> = Vec::new();
        for id in &self.touched {
            let Some(run) = self.runs.iter().find(|run| run.id == *id) else {
                continue;
            };
            if matches!(run.status, Status::Failed | Status::TimedOut) && !failed.contains(&run.schedule) {
                failed.push(run.schedule.clone());
            }
        }
        for name in failed {
            let on = self.slots.iter().any(|slot| slot.schedule.name == name && slot.schedule.enabled);
            if on && runs::failures_in_a_row(&self.runs, &name) >= runs::GUARD_AFTER {
                self.switch_off(&name, now);
            }
        }
    }

    fn switch_off(&mut self, name: &str, now: Unix) {
        for slot in self.slots.iter_mut().filter(|slot| slot.schedule.name == name) {
            slot.schedule.enabled = false;
            slot.queued = None;
            slot.changed = None;
        }
        self.queued_chains.remove(name);
        self.skip(name, runs::GUARD, now, format!("switched off after {} failures in a row", runs::GUARD_AFTER));
        self.switched_off.push(name.to_string());
    }

    /// Keeps an Automation off that the guard switched off and whose `enabled = false` is not written in the config yet: a read of the config that brings it back on, as the file still says it, must not
    /// start it again before the mark is written. `entry` is the entry as the config had it when the guard switched it off; one that has been changed since is the person's newer word, and is left as it is.
    fn hold_off(&mut self, entry: &ScheduleConfig) {
        for slot in self.slots.iter_mut().filter(|slot| slot.schedule.enabled && slot.schedule == *entry) {
            slot.schedule.enabled = false;
            slot.queued = None;
            slot.changed = None;
            self.queued_chains.remove(&entry.name);
        }
    }

    /// Ends the panes of the runs that are twice as old as they may be.
    fn end_old(&mut self, now: Unix, host: &mut dyn Host) {
        let (past, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.deadlines).into_iter().partition(|(at, _)| *at <= now);
        self.deadlines = later;
        for (_, id) in past {
            if let Some(run) = self.runs.iter().find(|run| run.id == id) {
                let seats = run.seats.clone();
                host.close(&seats);
            }
        }
    }

    /// Starts the schedules that are due.
    fn start_due(&mut self, now: Unix, host: &mut dyn Host) {
        for i in 0..self.slots.len() {
            let Some(due) = self.slots[i].due.filter(|due| *due <= now) else {
                continue;
            };
            // What is next is found from now and not from what was missed, so that a night asleep is one run.
            let mut latest = due;
            if !matches!(self.slots[i].spec, Spec::Every(_)) {
                for _ in 0..5000 {
                    match schedule::next_after(&self.slots[i].spec, latest, &self.slots[i].zone) {
                        Some(next) if next <= now => latest = next,
                        _ => break,
                    }
                }
            }
            let slot = &mut self.slots[i];
            slot.due = schedule::next_after(&slot.spec, now, &slot.zone);
            if !slot.schedule.enabled {
                continue;
            }
            let late = now - latest;
            let limit = if matches!(slot.spec, Spec::Every(_)) { LATE_WINDOW } else { CATCH_UP };
            let name = slot.schedule.name.clone();
            if matches!(slot.spec, Spec::At(_)) {
                slot.came = Some(latest);
            }
            // A moment has only this one time: whatever comes of it (a run, a run that was made up, or one that was too late and is only told),
            // the entry is done, and no start of the server makes it again.
            if matches!(slot.spec, Spec::Once { .. }) {
                slot.used = true;
                self.finished.push((name.clone(), slot.schedule.when.clone()));
            }
            if late > limit {
                let note = format!("it was due {}, while the computer or Cursio's background server was off", crate::elapsed::ago(late));
                self.skip(&name, "catch-up", now, note);
                continue;
            }
            self.fire(i, if late > LATE { "catch-up" } else { "schedule" }, now, host);
        }
    }

    /// Looks at the panes of the runs that go on, and at the agents that finished a turn.
    fn follow(&mut self, now: Unix, host: &mut dyn Host) {
        let mut machines: Vec<Option<String>> = Vec::new();
        for run in self.runs.iter().filter(|run| !run.status.over()) {
            for seat in &run.seats {
                if !machines.contains(&seat.machine) {
                    machines.push(seat.machine.clone());
                }
            }
        }
        let turns = self.slots.iter().any(|slot| slot.schedule.enabled && matches!(slot.spec, Spec::AgentDone { .. } | Spec::AgentFailed { .. }));
        if turns && !machines.contains(&None) {
            machines.push(None);
        }
        // Also when there is nothing to look at: the host lets go of the connections it had.
        host.refresh(&machines);
        if machines.is_empty() {
            return;
        }
        let going: Vec<u64> = self.runs.iter().filter(|run| !run.status.over()).map(|run| run.id).collect();
        for id in going {
            let Some(at) = self.runs.iter().position(|run| run.id == id) else {
                continue;
            };
            let max = self.max_minutes(&self.runs[at].schedule);
            let age = now - self.runs[at].started - self.slept.get(&id).copied().unwrap_or(0);
            let looks = host.look(id, &self.runs[at].seats, age);
            let (status, note) = judge(&looks, age, max);
            let changed = self.runs[at].status != status || self.runs[at].note != note;
            // What the agent used is asked once, as the run ends: a run that goes on has not used what it will, and nor has one
            // that ran out of time, whose agent is at work until its panes are closed.
            let ended = changed && status.over() && status != Status::TimedOut;
            let spent = if ended { self.spent_of(at, host) } else { None };
            let run = &mut self.runs[at];
            if changed {
                run.status = status;
                run.note = note;
                run.read = false;
                if status.over() {
                    run.finished = Some(now);
                    run.spent = spent;
                }
                self.touch(id);
            }
        }
        // A run that failed in this look is counted before a turn that the same look found starts its Automation again.
        self.guard(now);
        if turns {
            let done = host.turns();
            // A pane that finished a turn is a worker that works again: a failure of it is a new one, and gets a rescuer of its own.
            for pane in &done {
                self.forgive(pane);
            }
            for pane in done {
                let chain = self.chain_of(&pane);
                let hits: Vec<usize> = (0..self.slots.len())
                    .filter(|&i| {
                        let slot = &self.slots[i];
                        // The runs of a schedule do not start the schedule again.
                        let own = pane.split_once('/').is_some_and(|(front, _)| is_run_of(front, &slot.schedule.name));
                        match &slot.spec {
                            Spec::AgentDone { rig, seat } => slot.schedule.enabled && !own && is_seat(&pane, rig, seat),
                            _ => false,
                        }
                    })
                    .collect();
                for i in hits {
                    let name = self.slots[i].schedule.name.clone();
                    let times = chain.iter().filter(|link| **link == name).count();
                    if times >= CHAIN_CAP {
                        self.skip(&name, "agent_done", now, format!("it already started {times} times in this chain of Automations that follow one another, and the chain stops here"));
                        continue;
                    }
                    let mut chain = chain.clone();
                    chain.push(name);
                    self.fire_in(i, "agent_done", now, host, chain);
                }
            }
            for pane in host.failures() {
                self.rescue(&pane, now, host);
            }
        } else {
            // What the panes said while no Automation waited for it is let go of, not kept: an Automation that is switched on later would otherwise start for a turn or a failure from before it existed.
            drop((host.turns(), host.failures()));
        }
    }

    /// Looks at the files that events wait on, and starts the runs of those that have been quiet long enough.
    fn watch_files(&mut self, now: Unix, host: &mut dyn Host) {
        if now - self.polled >= FILES_EVERY {
            self.polled = now;
            for i in 0..self.slots.len() {
                let Spec::FileChanged { glob, .. } = &self.slots[i].spec else {
                    continue;
                };
                if !self.slots[i].schedule.enabled {
                    continue;
                }
                let glob = watch_glob(&self.slots[i].schedule, glob);
                let changed = host.changed(&glob);
                // What a run does to the files is not what starts the next one.
                let going = self.active(&self.slots[i].schedule.name).is_some();
                if changed && !going {
                    self.slots[i].changed = Some(now);
                }
            }
        }
        for i in 0..self.slots.len() {
            let Spec::FileChanged { debounce, .. } = &self.slots[i].spec else {
                continue;
            };
            let debounce = *debounce;
            if self.slots[i].changed.is_some_and(|at| now - at >= debounce) {
                self.slots[i].changed = None;
                self.fire(i, "file_changed", now, host);
            }
        }
    }

    /// Hears what GitHub said since the last step, and asks it again when it is time: a pull request that is news starts a run of each Automation that waits for that event in that project.
    fn watch_github(&mut self, now: Unix, host: &mut dyn Host) {
        for heard in host.github_heard() {
            self.github_heard(heard, now, host);
        }
        if now - self.github_asked < github::EVERY {
            return;
        }
        self.github_asked = now;
        let mut watches: Vec<github::Watch> = Vec::new();
        for slot in self.slots.iter().filter(|slot| slot.schedule.enabled) {
            if let (Spec::Github { event }, Some(folder)) = (&slot.spec, github::folder_of(&slot.schedule)) {
                let watch = github::Watch { folder, event: *event };
                if !watches.contains(&watch) {
                    watches.push(watch);
                }
            }
        }
        // Also when there is nothing to wait for: the host lets go of what it knew, so that an Automation that is switched on again begins from what GitHub says then.
        host.github_ask(&watches);
    }

    /// What GitHub said of one folder and event: a run for each pull request that is news of it, or, once, why it could not be asked.
    fn github_heard(&mut self, heard: github::Heard, now: Unix, host: &mut dyn Host) {
        for i in 0..self.slots.len() {
            let slot = &self.slots[i];
            let Spec::Github { event } = slot.spec else {
                continue;
            };
            if event != heard.event || !slot.schedule.enabled || github::folder_of(&slot.schedule).as_deref() != Some(heard.folder.as_str()) {
                continue;
            }
            let name = slot.schedule.name.clone();
            match &heard.outcome {
                Ok(numbers) => {
                    self.slots[i].github_trouble = None;
                    for &number in numbers.iter().take(github::MOST_AT_ONCE) {
                        self.fire(i, &github::why_of(event, number), now, host);
                    }
                    if numbers.len() > github::MOST_AT_ONCE {
                        let left = numbers.len() - github::MOST_AT_ONCE;
                        self.skip(&name, "github", now, format!("{left} more pull requests came at the same time, and none of them started a run"));
                    }
                }
                Err(trouble) => {
                    if self.slots[i].github_trouble != Some(trouble.kind) {
                        self.slots[i].github_trouble = Some(trouble.kind);
                        self.skip(&name, "github", now, trouble.words.clone());
                    }
                }
            }
        }
    }
}

// ---- the host of the real server -------------------------------------------------------------

/// The host of the session server: its panes are asked of the server itself over its socket, as a client does, and
/// the panes of another computer over ssh.
pub struct Live {
    config: Config,
    socket: PathBuf,
    lines: Lines<Line>,
    listed: HashMap<String, Vec<PaneInfo>>,
    /// The server that listed each Computer's panes (`Line::server_id`), as of the last `refresh`. A server that is started again is another one, and gives the numbers of its panes again.
    servers: HashMap<String, u64>,
    /// The server that gave the pane of each seat that this host started, by Computer, number and name: a seat is the pane of that number on that server and on no other.
    held: Held,
    /// The session that the pane of each seat last said it was in: what a run's agent used is read from the file of that session when the run is over, and its pane may be gone by then.
    said: Said,
    serials: HashMap<u32, u64>,
    turned: Vec<String>,
    /// The panes whose agent stopped because something went wrong since `failures` was last asked, the newest last (`rescue::MOST_TOLD` of them are kept: nobody may be waiting for them).
    failed: Vec<String>,
    /// The runs whose prompts are not said yet: their agents are not done, whatever the agents say before it.
    pending: Arc<Mutex<HashSet<u64>>>,
    told: Arc<Mutex<Vec<(u64, String)>>>,
    files: HashMap<String, BTreeMap<String, (u128, u64)>>,
    /// What GitHub said to the Automations that wait on it, and which folders it is being asked of: the threads that ask (`github_ask`) and this one both use it.
    github: Arc<Mutex<github::Listening>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the panes of this computer said since they were last looked at, by the serial of what each says: the names of those whose agent finished a turn, and of those whose agent stopped because something
/// went wrong. A pane is news when its serial is higher than the one that was seen before, and only then: what a pane said when it was first seen is no news, and the same words that stand there for
/// hours are one failure, not one at each look.
fn news_of(serials: &mut HashMap<u32, u64>, panes: &[PaneInfo]) -> (Vec<String>, Vec<String>) {
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for pane in panes {
        let Some(status) = &pane.status else {
            continue;
        };
        let before = serials.insert(pane.id, status.serial);
        if before.is_some_and(|before| before < status.serial)
            && let Some(name) = &pane.name
        {
            match status.state {
                AgentState::Done => done.push(name.clone()),
                AgentState::Error => failed.push(name.clone()),
                AgentState::Working | AgentState::Waiting => {}
            }
        }
    }
    (done, failed)
}

/// Forgets the serial of every pane that is not listed any more: a pane's number is never given again, and a server that runs for weeks
/// would otherwise keep an entry for each pane it has ever had (a Manager that opens a few hundred helpers a day).
fn forget_gone(serials: &mut HashMap<u32, u64>, panes: &[PaneInfo]) {
    let alive: HashSet<u32> = panes.iter().map(|pane| pane.id).collect();
    serials.retain(|id, _| alive.contains(id));
}

/// What the line of a job is typed as into the pane that it gets: the line, as it is written. A pane of this Windows has a shell that reads the end
/// of a program's line in a way of its own (`os_shell::with_exit_for`: `cmd` reads no `;`, and PowerShell ends with 0 whatever the program did), so the
/// line is spelt for the shell it goes into; the pane of another computer has the shell of that computer, which is not known here.
fn typed_line(job: &Job) -> String {
    #[cfg(windows)]
    if job.machine.is_none() {
        return crate::os_shell::with_exit_for(Path::new(&crate::pty::user_shell()), &job.command);
    }
    job.command.clone()
}

/// What a job asks of the server: a pane of its own with the line typed into it. The key is the run's own (the name of its pane has the run's number in
/// it), so that a start that is made again because its answer was lost is answered with the pane that the first one made, and is not made twice.
fn launch_of(job: &Job) -> Launch {
    Launch {
        cwd: job.cwd.clone(),
        name: Some(job.name.clone()),
        input: Some(format!("{}\r", typed_line(job))),
        parent_pane: None,
        idem: Some(format!("schedule {}", job.name)),
    }
}

/// A new line to the session server of `machine`: the server of this computer over its socket, or the one of the computer that the config names, over ssh.
fn connect_line(socket: &Path, config: &Config, machine: Option<&str>) -> Result<Line, String> {
    match machine {
        None => crate::os_socket::Stream::connect(socket)
            .and_then(Line::over)
            .map_err(|error| format!("the session server: {}", crate::io_words::why(&error))),
        Some(name) => {
            let found = control::find_machine(config, name)?;
            control::connect_to(Some(&found), false)
        }
    }
}

/// The lines that are open to session servers, one for each machine (`""` is the server of this computer).
struct Lines<L> {
    open: HashMap<String, L>,
}

impl<L> Lines<L> {
    fn new() -> Lines<L> {
        Lines { open: HashMap::new() }
    }

    /// The line of `machine`, opened with `connect` when there is none.
    fn get(&mut self, machine: &str, connect: impl FnOnce() -> Result<L, String>) -> Result<&mut L, String> {
        match self.open.entry(machine.to_string()) {
            std::collections::hash_map::Entry::Occupied(line) => Ok(line.into_mut()),
            std::collections::hash_map::Entry::Vacant(room) => Ok(room.insert(connect()?)),
        }
    }

    /// The line of `machine` is let go, and the next one is opened from the start.
    fn forget(&mut self, machine: &str) {
        self.open.remove(machine);
    }

    /// One call over the line of `machine`, which is opened with `connect` when there is none, and not made again: it is for what is not worth a second try. A call
    /// that fails is the sign of a dead line (a connection that dropped while it was held says so only when it is used), so the line is let go of, and the next call
    /// opens a new one instead of finding this one dead until the next look at the panes lets it go (b4608). The answer is none when the line could not be had or
    /// the call failed.
    fn call<T, E>(&mut self, machine: &str, connect: impl FnOnce() -> Result<L, String>, attempt: impl FnOnce(&mut L) -> Result<T, E>) -> Option<T> {
        let line = self.get(machine, connect).ok()?;
        match attempt(line) {
            Ok(done) => Some(done),
            Err(_) => {
                self.forget(machine);
                None
            }
        }
    }

    /// Lets go of the lines of every machine but the ones that are asked about: a line that nothing is waiting on would only be kept open, and kept
    /// dead when its connection has dropped.
    fn keep_only(&mut self, machines: &[Option<String>]) {
        self.open.retain(|key, _| machines.iter().any(|machine| machine.as_deref().unwrap_or_default() == key.as_str()));
    }

    /// Sends over the line of `machine`, which is opened with `connect` when there is none. A send that fails may have failed because the line is dead (a
    /// connection that dropped while it was held says so only when it is used), so the line is let go of and the send is made once more over a new one. When
    /// that fails too no line is kept, and the next send opens one again.
    fn send<T>(&mut self, machine: &str, mut connect: impl FnMut() -> Result<L, String>, mut attempt: impl FnMut(&mut L) -> Result<T, String>) -> Result<T, String> {
        if let Ok(done) = attempt(self.get(machine, &mut connect)?) {
            return Ok(done);
        }
        self.forget(machine);
        let outcome = attempt(self.get(machine, &mut connect)?);
        if outcome.is_err() {
            self.forget(machine);
        }
        outcome
    }
}

impl<L: Send> Lines<L> {
    /// What each of `machines` answers to `ask`, every machine at the same time: its line is taken from the lines that are open or opened with `connect` when there is none, and `ask`
    /// is put to it. A computer that does not answer (an ssh that waits ten seconds for a computer that is switched off) holds up its own answer and no other's, where the machines
    /// asked one after the other would hold up each of the ones after it for as long as the ones before it waited. A line that answered is kept for the next look; one that could not be
    /// opened, or whose question failed, is let go of, as a dead line is (`call`), and the next look opens a new one. A machine that is named twice is asked once.
    fn ask_all<T: Send>(
        &mut self,
        machines: &[Option<String>],
        connect: impl Fn(Option<&str>) -> Result<L, String> + Sync,
        ask: impl Fn(&mut L) -> Result<T, String> + Sync,
    ) -> Vec<(String, Result<T, String>)> {
        let mut each: Vec<(String, Option<&str>, Option<L>)> = Vec::new();
        for machine in machines {
            let key = machine.clone().unwrap_or_default();
            if each.iter().any(|(named, ..)| *named == key) {
                continue;
            }
            let line = self.open.remove(&key);
            each.push((key, machine.as_deref(), line));
        }
        let (connect, ask) = (&connect, &ask);
        let answered: Vec<(String, Option<L>, Result<T, String>)> = std::thread::scope(|scope| {
            let threads: Vec<_> = each
                .into_iter()
                .map(|(key, machine, line)| {
                    scope.spawn(move || {
                        let mut line = match line {
                            Some(line) => Ok(line),
                            None => connect(machine),
                        };
                        let answer = match &mut line {
                            Ok(line) => ask(line),
                            Err(error) => Err(error.clone()),
                        };
                        let kept = if answer.is_ok() { line.ok() } else { None };
                        (key, kept, answer)
                    })
                })
                .collect();
            threads.into_iter().filter_map(|thread| thread.join().ok()).collect()
        });
        answered
            .into_iter()
            .map(|(key, line, answer)| {
                if let Some(line) = line {
                    self.open.insert(key.clone(), line);
                }
                (key, answer)
            })
            .collect()
    }
}

impl Live {
    pub fn new(config: Config, socket: PathBuf) -> Live {
        Live {
            config,
            socket,
            lines: Lines::new(),
            listed: HashMap::new(),
            servers: HashMap::new(),
            held: Held::default(),
            said: Said::default(),
            serials: HashMap::new(),
            turned: Vec::new(),
            failed: Vec::new(),
            pending: Arc::new(Mutex::new(HashSet::new())),
            told: Arc::new(Mutex::new(Vec::new())),
            files: HashMap::new(),
            github: Arc::new(Mutex::new(github::Listening::default())),
        }
    }

    pub fn configure(&mut self, config: Config) {
        self.config = config;
    }
}

impl Host for Live {
    fn refresh(&mut self, machines: &[Option<String>]) {
        self.listed.clear();
        self.servers.clear();
        // A server with nothing to wait for must not be kept up by the connection that looks at it.
        self.lines.keep_only(machines);
        // Every machine is looked at at the same time: a Computer that is off makes its ssh wait out its time, and the ones that are on are not kept waiting for it. A machine that cannot be looked
        // at is not listed, and its line is asked for again from the start next time.
        let (socket, config) = (&self.socket, &self.config);
        let answers = self.lines.ask_all(machines, |machine| connect_line(socket, config, machine), |line| control::panes_of(line).map(|panes| (panes, line.server_id())));
        for (machine, answer) in answers {
            if let Ok((panes, server)) = answer {
                self.servers.insert(machine.clone(), server);
                self.listed.insert(machine, panes);
            }
        }
        // A pane that its own server no longer lists is over: its number is not given again by that server, so there is nothing left to tell about it.
        let (listed, servers) = (&self.listed, &self.servers);
        self.held.retain(|machine, pane, began| {
            !(servers.get(machine) == Some(&began) && listed.get(machine).is_some_and(|panes| panes.iter().all(|listed| listed.id != pane)))
        });
        // What the seats' panes say of their sessions is noted now: a run is seen to be over after its pane may be gone, and what its agent used is read from the session's file.
        if let (Some(panes), Some(server)) = (self.listed.get(""), self.servers.get("").copied()) {
            self.said.note(server, panes, &self.held);
        }
        // The first time a pane is seen is what it already said: only what it says after is a turn that ended.
        if let Some(panes) = self.listed.get(&String::new()) {
            let (done, failed) = news_of(&mut self.serials, panes);
            self.turned.extend(done);
            for name in &failed {
                rescue::tell(&mut self.failed, name);
            }
            forget_gone(&mut self.serials, panes);
        }
    }

    fn look(&mut self, run: u64, seats: &[Seat], age: i64) -> Vec<Look> {
        // A run is not over while its prompt is being said, nor while the reason it could not be said waits to be taken (`notes`): the thread that failed closes the pane before it tells why, and a
        // pane that is gone reads as one that the person closed, which would end the run as done and drop the reason.
        if lock(&self.pending).contains(&run) || lock(&self.told).iter().any(|(told, _)| *told == run) {
            return seats.iter().map(|_| Look::Working).collect();
        }
        seats
            .iter()
            .map(|seat| {
                if !seat.watch {
                    return Look::Done;
                }
                let machine = seat.machine.as_deref().unwrap_or_default();
                match self.listed.get(machine) {
                    // A computer that cannot be reached is not a seat that is done.
                    None => Look::Working,
                    // The pane of that number on a server that was started again is another pane: the seat went with the server that held it, as a pane that the person closed does. So is the pane of a
                    // seat that this host has no note of: it is not read for what its number says.
                    Some(panes) => {
                        let kept = self.held.is_kept(machine, seat.pane, &seat.name, self.servers.get(machine).copied());
                        look_of(panes.iter().find(|pane| kept && pane.id == seat.pane), age)
                    }
                }
            })
            .collect()
    }

    fn turns(&mut self) -> Vec<String> {
        std::mem::take(&mut self.turned)
    }

    fn failures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.failed)
    }

    /// What the agent used, from the file of the session that each seat's pane last said it was in. An agent that keeps no files that are read here, a seat on another Computer (its files are there), a pane that
    /// said no session and a file that is not found are no number: what the run used is told only where every seat can be.
    fn spent(&mut self, agent: &str, seats: &[Seat]) -> Option<runs::Spent> {
        let product = crate::sessions::Product::try_from(crate::vendors::by_name(agent)?).ok().filter(|product| product.keeps_files())?;
        let digests: Vec<Option<crate::sessions::Digest>> = seats
            .iter()
            .map(|seat| {
                let (session, cwd) = self.said.of(seat)?;
                crate::sessions::digest(&crate::sessions::past_here(product, Path::new(cwd.unwrap_or_default()), session)?)
            })
            .collect();
        seats.iter().for_each(|seat| self.said.release(seat));
        used::of_seats(&digests)
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        let config = self.config.clone();
        if let Some(name) = job.machine.as_deref() {
            control::find_machine(&config, name)?;
        }
        if job.machine.is_none()
            && let Some(cwd) = job.cwd.as_deref()
            && !Path::new(cwd).is_dir()
        {
            return Err(format!("{}: {cwd} is not a folder", job.name));
        }
        let launch = launch_of(job);
        let socket = &self.socket;
        let (pane, server) = self.lines.send(
            job.machine.as_deref().unwrap_or_default(),
            || connect_line(socket, &config, job.machine.as_deref()),
            |line| control::launch(line, launch.clone()).map(|pane| (pane, line.server_id())),
        )?;
        self.held.bind(job.machine.as_deref().unwrap_or_default(), pane, &job.name, server);
        let seat = Seat {
            pane,
            name: job.name.clone(),
            machine: job.machine.clone(),
            watch: true,
        };
        if let Some(prompt) = job.prompt.clone() {
            let (run, socket, pending, told) = (job.run, self.socket.clone(), self.pending.clone(), self.told.clone());
            let (seat_name, machine) = (job.name.clone(), job.machine.clone());
            lock(&pending).insert(run);
            let spawned = std::thread::Builder::new().name("schedule prompts".into()).spawn(move || {
                let outcome = connect_line(&socket, &config, machine.as_deref()).and_then(|mut line| {
                    if line.server_id() != server {
                        return Err("the server was started again, and the pane went with it".to_string());
                    }
                    control::wait_until_up(&mut line, pane)?;
                    control::say(&mut line, pane, &prompt, true)
                });
                if let Err(error) = outcome {
                    lock(&told).push((run, format!("the prompt was not said: {seat_name}: {error}")));
                }
                lock(&pending).remove(&run);
            });
            if spawned.is_err() {
                lock(&self.pending).remove(&job.run);
            }
        }
        Ok(vec![seat])
    }

    fn close(&mut self, seats: &[Seat]) {
        for seat in seats {
            let (socket, config, machine) = (&self.socket, &self.config, seat.machine.as_deref());
            let request = Request::Close { pane: seat.pane };
            let held = &self.held;
            self.lines.call(machine.unwrap_or_default(), || connect_line(socket, config, machine), |line| {
                // Asked on the line that is to say yes or no, so that the server that is there is the one that is asked: the number of a seat of a server that was started again is another pane's now, and
                // a seat that this host has no note of is not closed by its number.
                if !held.is_kept(machine.unwrap_or_default(), seat.pane, &seat.name, Some(line.server_id())) {
                    return Ok(());
                }
                line.call(&request).map(|_| ())
            });
            // A seat is closed once, at its time limit: nothing is asked of its pane after it, so what is known of it goes too.
            self.held.release(machine.unwrap_or_default(), seat.pane, &seat.name);
        }
    }

    fn changed(&mut self, glob: &str) -> bool {
        let now = snapshot(glob);
        match self.files.insert(glob.to_string(), now.clone()) {
            Some(before) => before != now,
            // The first look is what the files are, not a change.
            None => false,
        }
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        std::mem::take(&mut *lock(&self.told))
    }

    fn github_ask(&mut self, watches: &[github::Watch]) {
        let asks = lock(&self.github).begin(watches, unix_now());
        for (folder, events) in asks {
            let (shared, looking) = (self.github.clone(), folder.clone());
            // `gh` may take as long as its own limit to answer, which is long on a bad network, so it is asked from a thread that nothing waits for. The folder is not asked again until it has answered.
            let spawned = std::thread::Builder::new().name("schedule github".into()).spawn(move || {
                let said = crate::gitops::ask_here(Path::new(&looking), &events);
                lock(&shared).end(&looking, said);
            });
            if spawned.is_err() {
                lock(&self.github).abandon(&folder);
            }
        }
    }

    fn github_heard(&mut self) -> Vec<github::Heard> {
        lock(&self.github).take()
    }

    fn check(&mut self, command: &str, cwd: Option<&str>) -> Checked {
        schedule_check::run(command, cwd.map(Path::new), schedule_check::PATIENCE)
    }

    fn config_read(&mut self, config: &Config) {
        self.configure(config.clone());
    }
}

/// The files that a glob matches, with when they were changed and how big they are. Folders that git ignores are not
/// looked into.
fn snapshot(glob: &str) -> BTreeMap<String, (u128, u64)> {
    snapshot_within(glob, MOST_WALKED)
}

/// The most levels below its folder that a look at the files of a glob goes.
const MOST_DEEP: usize = 16;

/// The most entries, files and folders, that one look at the files of a glob goes through. A glob in a project of millions of files, or in the home folder, is looked at in part, and not for as long
/// as it takes at every poll on the thread that starts the runs. The walk goes in the order of the names, so that the part that it looks at is the same part each time and a look that was cut
/// is not taken for a change.
const MOST_WALKED: usize = 100_000;

/// How many levels below its folder a glob can name a file: a `*` and a `?` stay inside one name, so a glob without `**` goes as deep as it has names after its folder and no deeper is looked at.
/// A glob with `**` goes as deep as a look does (`MOST_DEEP`).
fn glob_depth(glob: &str) -> usize {
    if glob.contains("**") {
        return MOST_DEEP;
    }
    let folder = schedule::glob_folder(glob);
    glob[folder.len()..].split('/').filter(|name| !name.is_empty()).count().clamp(1, MOST_DEEP)
}

/// `snapshot` that goes through at most `most` entries.
fn snapshot_within(glob: &str, most: usize) -> BTreeMap<String, (u128, u64)> {
    let folder = schedule::glob_folder(glob);
    let folder = if folder.is_empty() { "." } else { folder };
    let mut files = BTreeMap::new();
    let walk = ignore::WalkBuilder::new(folder).max_depth(Some(glob_depth(glob))).sort_by_file_name(|first, second| first.cmp(second)).build();
    for entry in walk.filter_map(Result::ok).take(most) {
        let Some(path) = entry.path().to_str() else {
            continue;
        };
        if !entry.file_type().is_some_and(|kind| kind.is_file()) || !schedule::glob_matches(glob, &crate::os_paths::with_slashes(path)) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let at = meta.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |time| time.as_nanos());
        files.insert(path.to_string(), (at, meta.len()));
        if files.len() >= 50_000 {
            break;
        }
    }
    files
}

// ---- the thread ----------------------------------------------------------------------------

/// How often the thread looks while no schedule is on and no run goes: only to see whether the config changed, which a server that a window keeps up hears of in seconds. A look every second for that was a wake of the whole
/// process each second for nothing. It is shorter than the time the standing server waits before it ends for having nothing to keep (`server::IDLE_BEFORE_EXIT`), so that a schedule that was just switched on is heard of in time.
pub const IDLE_TICK: Duration = Duration::from_secs(3);

/// What the scheduler thread is given.
pub struct Setup {
    /// The socket of the session server whose panes the runs are in.
    pub socket: PathBuf,
    pub history: PathBuf,
    /// The config as it is now, asked again when `watched` changes, or why there is none to be had: a file that cannot be read says nothing of what is to run, and the thread goes on with the
    /// config it has (`Thread::reread`) instead of taking the defaults for it.
    pub config: Box<dyn Fn() -> Result<Config, String> + Send>,
    /// A file whose change means that the config may have changed.
    pub watched: Option<PathBuf>,
    /// How often the thread looks, at most; it sleeps in between.
    pub tick: Duration,
    /// How often it looks while nothing is on and nothing goes (`Engine::wanted` is 0): see `IDLE_TICK`.
    pub idle_tick: Duration,
}

impl Setup {
    /// How long the thread sleeps before it looks again when `wanted` things keep the server (`Engine::wanted`): `tick` while any does, and the slow `idle_tick` while none does.
    pub fn pause(&self, wanted: usize) -> Duration {
        if wanted == 0 { self.idle_tick } else { self.tick }
    }

    /// What the standing session server uses: its own socket, the user's config and the history next to its state.
    pub fn standing() -> Setup {
        Setup {
            socket: crate::config::socket_path(),
            history: runs::path(),
            config: Box::new(|| read_config(&crate::config::config_path())),
            watched: Some(crate::config::config_path()),
            tick: Duration::from_secs(1),
            idle_tick: IDLE_TICK,
        }
    }
}

/// The config in the file at `path`, as `Config::load` reads it, except for what it does with a file that cannot be read: that is no config, and is told as the reason (`Err`). `Config::load` gives the
/// defaults then, and the defaults have no Automation in them, so a thread that took them for the person's word would forget every Automation it had while a mistake stands in the file (a person
/// is in the middle of typing it, an editor writes it in two steps), and would find each of them new when the mistake is put right. A file that is not there is the defaults, as it is for `Config::load`;
/// a value that is not what its key takes is left out and the rest is read.
fn read_config(path: &Path) -> Result<Config, String> {
    let text = match crate::os_fs::read_text(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(error) => return Err(crate::io_words::cannot("read", path.display(), &error)),
    };
    match Config::parse_keeping_the_good_keys(&text) {
        Ok((config, _left_out)) => Ok(config),
        Err(error) => Err(format!("{}: {}", path.display(), Config::mistake_in(&text, &error))),
    }
}

enum Message {
    RunNow { name: String, reply: Sender<Result<String, String>> },
    /// Only the tests end the thread: the standing server ends with the process.
    #[cfg(all(test, unix))]
    Stop,
}

/// The way to a scheduler thread.
pub struct Handle {
    sender: Sender<Message>,
    // Read by `stop`, which is for a Unix.
    #[cfg(all(test, unix))]
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Handle {
    /// Starts a run of a schedule now. What was started, or why not.
    pub fn run_now(&self, name: &str) -> Result<String, String> {
        let (reply, answer) = mpsc::channel();
        self.sender.send(Message::RunNow { name: name.to_string(), reply }).map_err(|_| "the scheduler has stopped".to_string())?;
        // A run on another computer can take a while to come up.
        answer.recv_timeout(Duration::from_secs(120)).map_err(|_| "the scheduler did not answer".to_string())?
    }

    /// Ends the thread, and waits for it.
    #[cfg(all(test, unix))]
    pub fn stop(&self) {
        let _ = self.sender.send(Message::Stop);
        if let Some(thread) = lock(&self.thread).take() {
            let _ = thread.join();
        }
    }
}

/// How many things keep the standing server from ending: see `Engine::wanted`.
static WANTED: AtomicUsize = AtomicUsize::new(0);

/// Whether the session server is to stay up with no pane and no window: while schedules are on, or runs go on.
pub fn keeps_server() -> bool {
    WANTED.load(Ordering::Relaxed) > 0
}

static STANDING: OnceLock<Handle> = OnceLock::new();

/// Starts the scheduler of the standing session server.
pub fn standing() {
    let _ = STANDING.set(start(Setup::standing()));
}

/// Starts a run of a schedule in the standing server; what was started, or why not.
pub fn run_now(name: &str) -> Result<String, String> {
    match STANDING.get() {
        Some(handle) => handle.run_now(name),
        None => Err("this session server keeps no schedules: it is the one inside a window (they run in the standing server, \
                     which starts with `cursio spawn` or a pane)"
            .to_string()),
    }
}

/// Starts the thread.
pub fn start(setup: Setup) -> Handle {
    let (sender, inbox) = mpsc::channel();
    let _thread = std::thread::Builder::new().name("schedules".into()).spawn(move || work(setup, inbox)).ok();
    Handle {
        sender,
        #[cfg(all(test, unix))]
        thread: Mutex::new(_thread),
    }
}

/// Writes into the config at `path` that the moment of an entry has come: `done = "<when>"` in the `[[schedule]]` called `name`, by the config's own
/// writer (`config_edit`: whole or not at all, a link kept, the file as it was kept beside it the first time, what else the file says left as it
/// is). The key is the one thing the scheduler writes there. It says which `when` it ran, so that an entry whose `when` is changed later (by
/// the form or by hand) is not done any more.
pub(crate) fn mark_done(path: &Path, name: &str, when: &str) -> Result<(), String> {
    let change = crate::config_edit::Change::SetInEntry {
        array: "schedule",
        name: name.to_string(),
        key: "done",
        value: crate::config_edit::Setting::Text(when.trim().to_string()),
    };
    crate::config_edit::save_in(path, &[change]).map(|_| ())
}

/// Writes into the config at `path` that the guard switched an Automation off: `enabled = false` in the `[[schedule]]` called `name`, the way the switch of the page and
/// `cursio schedule disable` write it, so that every reader finds it off.
pub(crate) fn switch_off_in(path: &Path, name: &str) -> Result<(), String> {
    let change = crate::config_edit::Change::SetInEntry {
        array: "schedule",
        name: name.to_string(),
        key: "enabled",
        value: crate::config_edit::Setting::Bool(false),
    };
    crate::config_edit::save_in(path, &[change]).map(|_| ())
}

fn stamp(path: Option<&Path>) -> Option<(Option<SystemTime>, u64)> {
    let meta = std::fs::metadata(path?).ok()?;
    Some((meta.modified().ok(), meta.len()))
}

/// How long, in seconds, the thread waits before it tries again to write what could not be written (what is new is tried at once): a disk that is full, or a config that cannot be changed, is not likely to be
/// better a moment later, and a file that is never writable (a link into a folder that is kept as it is) would be tried at every turn for ever.
const RETRY_EVERY: i64 = 15;

/// What the thread has decided and could not write yet. A run is kept as its newest state, which is all that the history takes of it (the last line of a run is the run); the two marks of the config are each
/// written only into the entry that they were decided for, so that a try that comes late never writes over a word that the person has put there since (`Thread::save_marks`).
///
/// A moment is kept from running twice by three things that each stand alone: the thread's own memory (`Slot::used`), the key of its entry and the line of its run in the history. The key and the line outlast a start
/// of the server, and one of them is enough. The line is written before the pane is asked for (`Engine::write_ahead`), so that a server that ends in the very step that started the run leaves it, and a start
/// of the server that finds it does not give the same work again. When neither can be written, only the memory is left, which holds for as long as the thread lives: a start of the server after that finds nothing that says the moment
/// ran, and runs it again, at its time when that is still ahead (a clock that was put back) and at once when it is not more than `CATCH_UP` behind. There is no way round that: what could not be saved cannot be
/// found again, and the thread keeps trying until it can. A time of a calendar (`daily 09:00`) has the line alone, and no key: a line that is never written is a time that a start of the server makes up, once, as a catch-up.
#[derive(Default)]
struct Unsaved {
    /// The runs by their numbers, as they stood when they last changed.
    runs: BTreeMap<u64, Run>,
    /// A moment that has come: the name of its entry and the `when` that it ran as (`Engine::take_finished`).
    moments: Vec<(String, String)>,
    /// An Automation that the guard switched off, as its entry stood in the config when it did (`Engine::take_switched_off`).
    switched_off: Vec<ScheduleConfig>,
    /// The runs are not tried again before this time, nor the marks before `marks_at`: the history and the config are two files that fail each by itself.
    runs_at: Unix,
    marks_at: Unix,
}

/// The runs with a pane on this computer that the scheduler thread of this process has made, as each last stood, by the history that the thread writes them to. The history is what a start of the server reads again,
/// and a place that has to know at once which panes a run began (the guard of the Automations that an agent asks for, `server_automation`) cannot count on it: a line that could not be written (a full disk, a folder that
/// is not the person's) is not in it, and a file that cannot be read gives nothing. The thread knows what it started, and says so here. In memory only, and of this process only: a start of the server begins with none,
/// as the panes of the runs that went on are gone with it, so that what is held here is always a pane of the server that asks.
static KNOWN: OnceLock<Mutex<HashMap<PathBuf, BTreeMap<u64, Run>>>> = OnceLock::new();

fn known_map() -> &'static Mutex<HashMap<PathBuf, BTreeMap<u64, Run>>> {
    KNOWN.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Notes `run` as the thread that writes `history` has it now. A run with no pane on this computer is of no use to the one who asks, and how many are held is bounded as the history is.
pub(crate) fn note_known(history: &Path, run: &Run) {
    if run.seats.iter().all(|seat| seat.machine.is_some()) {
        return;
    }
    let mut known = lock(known_map());
    let held = known.entry(history.to_path_buf()).or_default();
    held.insert(run.id, run.clone());
    while held.len() > runs::MOST_RUNS {
        held.pop_first();
    }
}

/// The runs that the thread that writes `history` has made, oldest first: none for a history that no thread of this process writes.
pub(crate) fn runs_known(history: &Path) -> Vec<Run> {
    lock(known_map()).get(history).map(|held| held.values().cloned().collect()).unwrap_or_default()
}

/// Lets go of what the thread that wrote `history` held, when a thread begins on it: those runs are of a life that is over.
fn forget_known(history: &Path) {
    lock(known_map()).remove(history);
}

/// Whether a try that is to be made at `at` still waits at `now`. A clock that was put back leaves `at` further off than a wait is long, and that wait is over: a retry is never put off by the hours that the clock lost.
fn waits(at: Unix, now: Unix) -> bool {
    now < at && at - now <= RETRY_EVERY
}

/// What the answer to a run by hand says while the config cannot be read: the schedules are as the thread had them before the mistake, and the reason.
fn unread_words(why: &str) -> String {
    format!("the settings file cannot be read, so the Automations are as they were before: {why}")
}

/// The scheduler thread without its waiting: the engine, how the config file stood when it was read, and what is still to be written. A turn is told the time and is given the host, so that all of it can be
/// driven with a clock and a host of a test, and files of its own.
struct Thread {
    setup: Setup,
    engine: Engine,
    /// How the config file stood when it was last read.
    seen: Option<(Option<SystemTime>, u64)>,
    /// Why the config file could not be read at the last look, for as long as it cannot be: the thread goes on with the Automations that it has, and looks at the file again at each turn.
    unread: Option<String>,
    unsaved: Unsaved,
}

impl Thread {
    /// A thread for `setup` that begins at `now`, and the config its engine began with (the host is made from it). A config that cannot be read at the start is the defaults, and is looked at again at each turn.
    fn begin(setup: Setup, now: Unix) -> (Thread, Config) {
        forget_known(&setup.history);
        // The stamp is taken before the file is read, so that a change that is made while it is being read is seen at the next turn.
        let seen = stamp(setup.watched.as_deref());
        let (config, unread) = match (setup.config)() {
            Ok(config) => (config, None),
            Err(why) => (Config::default(), Some(why)),
        };
        let (engine, recovered) = Engine::new(config.clone(), runs::load_to_begin(&setup.history), now);
        let mut thread = Thread { setup, engine, seen, unread, unsaved: Unsaved::default() };
        // A run goes on the history before its pane is asked for. A line that cannot be written then is not lost: the turn that made the run writes it, and tries again, as it always did.
        let history = thread.setup.history.clone();
        thread.engine.write_ahead(move |run| {
            let _ = runs::record(&history, run);
        });
        thread.unsaved.runs.extend(recovered.into_iter().map(|run| (run.id, run)));
        thread.save_runs(now);
        (thread, config)
    }

    /// A run that a person asked for by hand, and what is told of it. While the config cannot be read the run is of the Automation as the thread has it, which is what the file said before, and the answer says so.
    fn run_now(&mut self, name: &str, now: Unix, host: &mut dyn Host) -> Result<String, String> {
        let result = self.engine.run_now(name, now, host).and_then(|run| match (run.status, &run.note) {
            (Status::Failed, note) => Err(format!("run {} of {} did not start: {}", run.id, run.schedule, note.as_deref().unwrap_or("it failed"))),
            _ => Ok(format!("run {} of {} started", run.id, run.schedule)),
        });
        self.save(now);
        match (result, &self.unread) {
            (Ok(told), Some(why)) => Ok(format!("{told} ({})", unread_words(why))),
            (Err(told), Some(why)) => Err(format!("{told} ({})", unread_words(why))),
            (result, None) => result,
        }
    }

    /// One turn of the loop at `now`: the config is read again when its file has changed, what is due is done, and what that came to is written.
    fn turn(&mut self, now: Unix, host: &mut dyn Host) {
        self.reread(now, host);
        self.engine.step(now, host);
        self.save(now);
    }

    /// Reads the config again when its file is not as it was when it was last read, or could not be read then. A file that cannot be read says nothing of what is to run (the defaults that `Config::load`
    /// gives for it have no Automation in them): the engine goes on with what it has, its times, what waits and what has run, and is told the new config when the file can be read, and not before.
    fn reread(&mut self, now: Unix, host: &mut dyn Host) {
        let stamped = stamp(self.setup.watched.as_deref());
        if stamped == self.seen && self.unread.is_none() {
            return;
        }
        match (self.setup.config)() {
            Ok(config) => {
                (self.seen, self.unread) = (stamped, None);
                host.config_read(&config);
                self.engine.reload(config, now);
                // An Automation that the guard switched off, whose mark the file has not got yet, is not brought back on by what the file still says.
                for entry in &self.unsaved.switched_off {
                    self.engine.hold_off(entry);
                }
            }
            Err(why) => self.unread = Some(why),
        }
    }

    /// Writes what the engine has to be written: the runs that changed into the history, then the moments that came and the Automations that the guard switched off into the config. What cannot be written is
    /// kept and tried again (`RETRY_EVERY`), and what is written is not written again. A run that changed is noted for those who ask which panes a run began (`note_known`) whether it can be written or not.
    fn save(&mut self, now: Unix) {
        for run in self.engine.take_changed() {
            let run = self.engine.as_written(run);
            note_known(&self.setup.history, &run);
            self.unsaved.runs.insert(run.id, run);
        }
        while self.unsaved.runs.len() > runs::MOST_RUNS {
            self.unsaved.runs.pop_first();
        }
        self.unsaved.moments.extend(self.engine.take_finished());
        for name in self.engine.take_switched_off() {
            if let Some(entry) = self.engine.config.schedules.list.iter().find(|one| one.name == name) {
                self.unsaved.switched_off.push(entry.clone());
            }
        }
        // The runs are written first: a write of the config that fails leaves the history, which the next start reads (`once_due`).
        self.save_runs(now);
        self.save_marks(now);
    }

    fn save_runs(&mut self, now: Unix) {
        if waits(self.unsaved.runs_at, now) {
            return;
        }
        while let Some((&id, run)) = self.unsaved.runs.first_key_value() {
            if runs::record(&self.setup.history, run).is_err() {
                self.unsaved.runs_at = now + RETRY_EVERY;
                return;
            }
            self.unsaved.runs.remove(&id);
        }
    }

    /// Writes the marks into the config, each into the entry that it was decided for and into no other: an entry that is gone, or has been changed since, is the person's newer word and is not written over.
    fn save_marks(&mut self, now: Unix) {
        let Some(path) = self.setup.watched.clone() else {
            // There is no file to write in.
            self.unsaved.moments.clear();
            self.unsaved.switched_off.clear();
            return;
        };
        if waits(self.unsaved.marks_at, now) {
            return;
        }
        let mut failed = false;
        for (name, when) in std::mem::take(&mut self.unsaved.moments) {
            if !self.owes_done(&name, &when) {
                continue;
            }
            if failed || mark_done(&path, &name, &when).is_err() {
                failed = true;
                self.unsaved.moments.push((name, when));
            }
        }
        for entry in std::mem::take(&mut self.unsaved.switched_off) {
            if self.engine.config.schedules.list.iter().find(|one| one.name == entry.name) != Some(&entry) {
                continue;
            }
            if failed || switch_off_in(&path, &entry.name).is_err() {
                failed = true;
                self.unsaved.switched_off.push(entry);
            }
        }
        if failed {
            self.unsaved.marks_at = now + RETRY_EVERY;
        }
    }

    /// Whether the config still has the entry called `name` as the moment that ran as `when`, and does not say that it has run: the one thing that `mark_done` is for. An entry that is gone, or whose moment has been
    /// changed to another, is not marked (the key says which `when` ran, so a mark on the new moment would be no word of it), and one that says so already needs nothing.
    fn owes_done(&self, name: &str, when: &str) -> bool {
        let Some(entry) = self.engine.config.schedules.list.iter().find(|one| one.name == name) else {
            return false;
        };
        matches!((Spec::parse(when), entry.spec()), (Ok(ran @ Spec::Once { .. }), Ok(now)) if ran == now) && !entry.is_done()
    }
}

fn work(setup: Setup, inbox: Receiver<Message>) {
    let socket = setup.socket.clone();
    let (mut thread, config) = Thread::begin(setup, unix_now());
    let mut host = Live::new(config, socket);
    let (mut wall, mut steady) = (unix_now(), Instant::now());
    loop {
        let heard = inbox.recv_timeout(thread.setup.pause(thread.engine.wanted()));
        // The wall clock went on and the steady one, which stands still while the computer sleeps, did not: the runs that go on were not working in that time.
        let now = unix_now();
        thread.engine.slept(slept_by(now - wall, steady.elapsed()));
        (wall, steady) = (now, Instant::now());
        match heard {
            Err(RecvTimeoutError::Disconnected) => break,
            #[cfg(all(test, unix))]
            Ok(Message::Stop) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Message::RunNow { name, reply }) => {
                let result = thread.run_now(&name, unix_now(), &mut host);
                let _ = reply.send(result);
            }
        }
        thread.turn(unix_now(), &mut host);
        WANTED.store(thread.engine.wanted(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod armed_tests;

#[cfg(test)]
mod forget_tests;

#[cfg(test)]
mod once_tests;

#[cfg(test)]
mod windows_globs_tests;

#[cfg(test)]
mod clock_back_tests;

#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod lines_at_once_tests;

#[cfg(test)]
mod shells_tests;

#[cfg(test)]
mod chain_tests;

#[cfg(test)]
mod github_tests;
#[cfg(test)]
mod guard_tests;

#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod rescue_tests;

#[cfg(test)]
mod future_run_tests;

#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod preview_parity_tests;

#[cfg(test)]
mod put_back_tests;
#[cfg(test)]
mod slept_run_tests;

#[cfg(test)]
mod zone_change_tests;

#[cfg(test)]
mod walk_bound_tests;

#[cfg(test)]
mod summary_tests;

#[cfg(test)]
mod lifecycle_tests;

#[cfg(test)]
mod server_life_tests;

#[cfg(test)]
mod thread_tests;

#[cfg(test)]
mod repeating_tests;

#[cfg(test)]
mod spent_tests;

#[cfg(test)]
mod used_tests;

#[cfg(test)]
mod spent_live_tests;

#[cfg(test)]
mod reenable_tests;

#[cfg(test)]
mod written_first_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// 2025-10-09 08:53:20 UTC, and nine o'clock that morning.
    const T0: Unix = 1_760_000_000;
    const NINE: Unix = T0 + 400;
    const DAY: i64 = 86_400;

    #[derive(Default)]
    struct Fake {
        /// What every seat is doing; working, when nothing is said.
        look: Option<Look>,
        started: Vec<Job>,
        failing: Option<String>,
        closed: Vec<u32>,
        turned: Vec<String>,
        changing: bool,
        told: Vec<(u64, String)>,
    }

    impl Host for Fake {
        fn refresh(&mut self, _: &[Option<String>]) {}

        fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
            seats.iter().map(|_| self.look.clone().unwrap_or(Look::Working)).collect()
        }

        fn turns(&mut self) -> Vec<String> {
            std::mem::take(&mut self.turned)
        }

        fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
            if let Some(error) = &self.failing {
                return Err(error.clone());
            }
            self.started.push(job.clone());
            Ok(vec![Seat { pane: 100 + 10 * job.run as u32, name: job.name.clone(), machine: job.machine.clone(), watch: true }])
        }

        fn close(&mut self, seats: &[Seat]) {
            self.closed.extend(seats.iter().map(|seat| seat.pane));
        }

        fn changed(&mut self, _: &str) -> bool {
            self.changing
        }

        fn notes(&mut self) -> Vec<(u64, String)> {
            std::mem::take(&mut self.told)
        }
    }

    fn config(text: &str) -> Config {
        let config = Config::parse(text).unwrap();
        assert_eq!(config.schedules.problems, Vec::<String>::new());
        config
    }

    fn engine(text: &str, history: Vec<Run>, now: Unix) -> Engine {
        Engine::new(config(text), history, now).0
    }

    fn entry(name: &str, when: &str, more: &str) -> String {
        let when = when.replace('\\', "\\\\").replace('"', "\\\"");
        format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n{more}\n")
    }

    fn last(engine: &Engine) -> Run {
        engine.runs().last().cloned().unwrap()
    }

    fn old_run(id: u64, name: &str, started: i64) -> Run {
        Run {
            id,
            schedule: name.into(),
            started,
            finished: Some(started + 60),
            status: Status::Done,
            why: "schedule".into(),
            seats: Vec::new(),
            note: None,
            read: true,
            finding: None,
            spent: None,
        }
    }

    #[test]
    fn a_run_starts_when_due_and_is_followed_to_its_end() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("tests", "every 30m", ""), Vec::new(), T0);
        engine.step(T0 + 29 * 60, &mut host);
        assert!(engine.take_changed().is_empty());
        engine.step(T0 + 30 * 60, &mut host);
        let changed = engine.take_changed();
        assert_eq!(changed.len(), 1);
        assert_eq!((changed[0].status, changed[0].why.as_str()), (Status::Running, "schedule"));
        assert_eq!(changed[0].seats[0].name, "tests-1/run");
        assert_eq!(host.started[0].command.as_str(), "cargo test; exit", "a program ends with itself");
        engine.step(T0 + 30 * 60 + 1, &mut host);
        assert!(engine.take_changed().is_empty(), "a look at the panes is not made every second");
        host.look = Some(Look::Done);
        engine.step(T0 + 30 * 60 + 2, &mut host);
        let run = last(&engine);
        assert_eq!((run.status, run.finished, run.read), (Status::Done, Some(T0 + 30 * 60 + 2), false));
        assert_eq!(engine.take_changed().len(), 1);
        engine.step(T0 + 60 * 60 + 2, &mut host);
        assert_eq!(last(&engine).id, 2, "and the next comes on its time");
    }

    #[test]
    fn a_missed_run_is_made_up_once_if_it_was_not_too_long_ago() {
        let mut host = Fake::default();
        // Last ran yesterday at nine; now it is noon, and nine o'clock today was missed.
        let mut engine = engine(&entry("daily", "daily 09:00", ""), vec![old_run(4, "daily", NINE - DAY)], NINE + 3 * 3600);
        engine.step(NINE + 3 * 3600, &mut host);
        assert_eq!(engine.runs().len(), 2);
        let run = last(&engine);
        assert_eq!((run.id, run.why.as_str(), run.status), (5, "catch-up", Status::Running));
        engine.step(NINE + 3 * 3600 + 5, &mut host);
        assert_eq!(engine.runs().len(), 2, "not twice");
        assert_eq!(engine.slots[0].due, Some(NINE + DAY), "and the next is tomorrow's");
    }

    #[test]
    fn a_run_missed_by_too_long_is_told_as_skipped() {
        let mut host = Fake::default();
        // Last ran two days ago; it is nine at night, twelve hours and more since nine this morning.
        let now = NINE + 12 * 3600 + 60;
        let mut engine = engine(&entry("daily", "daily 09:00", ""), vec![old_run(1, "daily", NINE - 2 * DAY)], now);
        engine.step(now, &mut host);
        let run = last(&engine);
        assert_eq!(run.status, Status::Skipped);
        assert!(run.note.unwrap().contains("12h"), "the history says how late it was");
        assert!(host.started.is_empty());
        assert!(run.read, "a skipped run is not news");
    }

    #[test]
    fn a_clock_that_jumps_forward_makes_one_run_and_no_burst() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("hourly", "every 1h", ""), Vec::new(), T0);
        engine.step(T0 + 10 * DAY, &mut host);
        assert_eq!(engine.runs().len(), 1);
        assert!(engine.slots[0].due.unwrap() > T0 + 10 * DAY);
        // Forty nights asleep are one run, the last that was due, and it is a catch-up: three hours late.
        let mut daily = engine_for_daily();
        daily.step(NINE + 40 * DAY + 3 * 3600, &mut host);
        assert_eq!(daily.runs().len(), 1);
        assert_eq!((last(&daily).status, last(&daily).why.as_str()), (Status::Running, "catch-up"));
        assert_eq!(daily.slots[0].due, Some(NINE + 41 * DAY));
    }

    fn engine_for_daily() -> Engine {
        engine(&entry("daily", "daily 09:00", ""), Vec::new(), T0)
    }

    #[test]
    fn a_clock_that_is_set_back_arms_the_schedules_again() {
        let mut host = Fake::default();
        let mut engine = engine_for_daily();
        engine.step(T0 + 5, &mut host);
        assert_eq!(engine.slots[0].due, Some(NINE));
        // Three days back: what is due is nine o'clock then, not four days from now.
        let back = T0 - 3 * DAY;
        engine.step(back, &mut host);
        assert_eq!(engine.slots[0].due, Some(NINE - 3 * DAY));
        assert!(engine.runs().is_empty());
        engine.step(NINE - 3 * DAY, &mut host);
        assert_eq!(engine.runs().len(), 1);
    }

    #[test]
    fn a_run_that_overlaps_is_skipped_by_default() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("tests", "every 10m", ""), Vec::new(), T0);
        engine.step(T0 + 600, &mut host);
        engine.step(T0 + 1200, &mut host);
        let runs = engine.runs();
        assert_eq!(runs.len(), 2);
        assert_eq!((runs[0].status, runs[1].status), (Status::Running, Status::Skipped));
        assert_eq!(runs[1].note.as_deref(), Some("run 1 was still going"));
        assert_eq!(host.started.len(), 1);
    }

    #[test]
    fn a_run_that_overlaps_waits_its_turn_when_asked_to_and_only_one_waits() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("tests", "every 10m", "on_overlap = \"queue\""), Vec::new(), T0);
        engine.step(T0 + 600, &mut host);
        engine.step(T0 + 1200, &mut host);
        engine.step(T0 + 1800, &mut host);
        assert_eq!(engine.runs().len(), 1, "two dues while it goes on are one that waits");
        host.look = Some(Look::Done);
        engine.step(T0 + 1802, &mut host);
        assert_eq!(engine.runs().len(), 2);
        assert_eq!((engine.runs()[0].status, engine.runs()[1].status), (Status::Done, Status::Running));
        engine.step(T0 + 1804, &mut host);
        assert_eq!(engine.runs().len(), 2, "and it is not started again");
    }

    #[test]
    fn a_run_that_takes_too_long_is_timed_out_and_its_panes_closed_at_twice_the_time() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("slow", "every 100h", "max_minutes = 10"), Vec::new(), T0);
        engine.step(T0 + 100 * 3600, &mut host);
        let begun = T0 + 100 * 3600;
        engine.step(begun + 9 * 60, &mut host);
        assert_eq!(last(&engine).status, Status::Running);
        engine.step(begun + 10 * 60, &mut host);
        let run = last(&engine);
        assert_eq!(run.status, Status::TimedOut);
        assert_eq!(run.note.as_deref(), Some("still going after 10 minutes"));
        assert!(host.closed.is_empty(), "the panes stay for a person to look at");
        engine.step(begun + 19 * 60, &mut host);
        assert!(host.closed.is_empty());
        engine.step(begun + 20 * 60, &mut host);
        assert_eq!(host.closed, vec![run.seats[0].pane]);
    }

    #[test]
    fn a_seat_that_waits_on_a_question_needs_the_person_until_it_is_answered() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("agent", "every 100h", ""), Vec::new(), T0);
        engine.step(T0 + 100 * 3600, &mut host);
        let at = T0 + 100 * 3600;
        host.look = Some(Look::Waiting("Allow edits to src/lib.rs?".into()));
        engine.step(at + 2, &mut host);
        let run = last(&engine);
        assert_eq!((run.status, run.note.as_deref()), (Status::NeedsYou, Some("Allow edits to src/lib.rs?")));
        assert_eq!(run.finished, None);
        assert_eq!(runs::inbox(engine.runs()).len(), 1);
        host.look = Some(Look::Working);
        engine.step(at + 4, &mut host);
        assert_eq!((last(&engine).status, last(&engine).note), (Status::Running, None));
        host.look = Some(Look::Done);
        engine.step(at + 6, &mut host);
        assert_eq!(last(&engine).status, Status::Done);
    }

    #[test]
    fn a_run_that_cannot_start_is_failed_and_the_next_still_comes() {
        let mut host = Fake { failing: Some("no seat came up".into()), ..Fake::default() };
        let mut engine = engine(&entry("tests", "every 10m", ""), Vec::new(), T0);
        engine.step(T0 + 600, &mut host);
        let run = last(&engine);
        assert_eq!((run.status, run.note.as_deref(), run.finished), (Status::Failed, Some("no seat came up"), Some(T0 + 600)));
        host.failing = None;
        engine.step(T0 + 1200, &mut host);
        assert_eq!((engine.runs().len(), last(&engine).status), (2, Status::Running));
    }

    #[test]
    fn a_failure_in_the_background_ends_the_run() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("tests", "every 10m", ""), Vec::new(), T0);
        engine.step(T0 + 600, &mut host);
        host.told.push((1, "the prompt was not said: review: no agent came up".into()));
        engine.step(T0 + 601, &mut host);
        assert_eq!(last(&engine).status, Status::Failed);
        assert!(last(&engine).note.unwrap().contains("no agent came up"));
    }

    #[test]
    fn a_server_that_stopped_leaves_no_run_going() {
        let mut going = old_run(7, "tests", T0 - 100);
        going.status = Status::Running;
        going.finished = None;
        let (engine, recovered) = Engine::new(config(&entry("tests", "every 30m", "")), vec![going], T0);
        assert_eq!(recovered.len(), 1);
        assert_eq!((recovered[0].status, recovered[0].finished), (Status::Failed, Some(T0)));
        assert_eq!(engine.runs()[0].status, Status::Failed);
        assert_eq!(engine.next_id, 8);
    }

    #[test]
    fn a_server_that_stopped_says_that_a_run_went_on_only_when_its_line_has_a_seat() {
        // The two lines that a server can leave of a run that was going: the one written before its pane was asked for has no seat, and the one written after the step has.
        let mut before_pane = old_run(7, "tests", T0 - 100);
        (before_pane.status, before_pane.finished) = (Status::Running, None);
        let mut with_seat = old_run(8, "tests", T0 - 50);
        (with_seat.status, with_seat.finished) = (Status::Running, None);
        with_seat.seats = vec![Seat { pane: 180, name: "tests-8/run".into(), machine: None, watch: true }];
        let (engine, recovered) = Engine::new(config(&entry("tests", "every 30m", "")), vec![before_pane, with_seat], T0);
        let told: Vec<(u64, Status, Option<&str>)> = recovered.iter().map(|run| (run.id, run.status, run.note.as_deref())).collect();
        assert_eq!(told, [(7, Status::Failed, Some(runs::STOPPED_BEFORE_SEAT)), (8, Status::Failed, Some(runs::STOPPED_WHILE_RAN))]);
        assert_eq!(recovered.iter().map(Run::start_unknown).collect::<Vec<_>>(), [true, false], "only the line with no seat is a run that is not known to have started");
        assert!(recovered.iter().all(|run| !run.read && run.end_unknown()), "both are news for the person, and neither has a time that it took");
        assert_eq!(engine.next_id, 9);
    }

    #[test]
    fn a_schedule_that_is_off_does_not_start_by_itself_but_a_person_can_run_it() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("tests", "every 10m", "enabled = false"), Vec::new(), T0);
        engine.step(T0 + 3600, &mut host);
        assert!(engine.runs().is_empty());
        assert_eq!(engine.wanted(), 0, "and it does not keep the server up");
        let run = engine.run_now("TESTS", T0 + 3601, &mut host).unwrap();
        assert_eq!((run.why.as_str(), run.status), ("manual", Status::Running));
        let error = engine.run_now("tests", T0 + 3602, &mut host).unwrap_err();
        assert!(error.contains("running already (run 1)"), "{error}");
        let error = engine.run_now("nope", T0 + 3602, &mut host).unwrap_err();
        assert!(error.contains("(there are: tests)"), "{error}");
    }

    #[test]
    fn an_agent_that_finished_a_turn_starts_the_schedule_that_waits_for_it() {
        let mut host = Fake::default();
        let text = entry("review", "on agent_done \"build/lead\"", "");
        let mut engine = engine(&text, Vec::new(), T0);
        engine.step(T0 + 10, &mut host);
        assert!(engine.runs().is_empty());
        host.turned = vec!["build/other".into(), "notes/lead".into()];
        engine.step(T0 + 12, &mut host);
        assert!(engine.runs().is_empty(), "another seat, another rig");
        host.turned = vec!["build/lead".into()];
        engine.step(T0 + 14, &mut host);
        assert_eq!((engine.runs().len(), last(&engine).why.as_str()), (1, "agent_done"));
        // Its own panes do not start it again, and a run of a schedule that is called that counts as its rig.
        host.turned = vec!["review-1/run".into()];
        engine.step(T0 + 16, &mut host);
        assert_eq!(engine.runs().len(), 1);
        assert!(is_seat("build-12/lead", "build", "lead"));
        assert!(!is_seat("build-x/lead", "build", "lead"));
        assert!(!is_seat("builder/lead", "build", "lead"));
        assert!(is_seat("Build/Lead", "build", "lead"));
        assert!(!is_seat("lead", "build", "lead"));
    }

    #[test]
    fn files_that_changed_start_a_run_once_they_have_been_quiet_long_enough() {
        let mut host = Fake::default();
        let text = entry("check", "on file_changed \"src/**/*.rs\" debounce 30s", "");
        let mut engine = engine(&text, Vec::new(), T0);
        host.changing = true;
        engine.step(T0 + 5, &mut host);
        engine.step(T0 + 10, &mut host);
        host.changing = false;
        engine.step(T0 + 39, &mut host);
        assert!(engine.runs().is_empty(), "a change at +10 is quiet at +40");
        engine.step(T0 + 40, &mut host);
        assert_eq!((engine.runs().len(), last(&engine).why.as_str()), (1, "file_changed"));
        engine.step(T0 + 100, &mut host);
        assert_eq!(engine.runs().len(), 1, "once");
    }

    #[test]
    fn what_a_run_does_to_the_files_does_not_start_the_next_one() {
        let mut host = Fake::default();
        let text = entry("check", "on file_changed \"src/**/*.rs\" debounce 5s", "");
        let mut engine = engine(&text, Vec::new(), T0);
        host.changing = true;
        engine.step(T0 + 5, &mut host);
        host.changing = false;
        engine.step(T0 + 10, &mut host);
        assert_eq!(engine.runs().len(), 1);
        // It writes files while it goes on.
        host.changing = true;
        engine.step(T0 + 15, &mut host);
        engine.step(T0 + 20, &mut host);
        host.changing = false;
        host.look = Some(Look::Done);
        engine.step(T0 + 25, &mut host);
        assert_eq!(last(&engine).status, Status::Done);
        engine.step(T0 + 40, &mut host);
        assert_eq!(engine.runs().len(), 1, "nothing changed but what the run changed");
    }

    #[test]
    fn a_reload_keeps_what_is_the_same_and_arms_what_changed_from_now() {
        let mut host = Fake::default();
        let mut engine = engine(&(entry("a", "every 30m", "") + &entry("b", "every 30m", "")), Vec::new(), T0);
        engine.step(T0 + 600, &mut host);
        let both = config(&(entry("a", "every 30m", "") + &entry("b", "every 5m", "")));
        engine.reload(both, T0 + 600);
        assert_eq!(engine.slots[0].due, Some(T0 + 1800), "a is what it was");
        assert_eq!(engine.slots[1].due, Some(T0 + 900), "b is armed from now, and not from a history that was another's");
        engine.reload(config(&entry("b", "every 5m", "")), T0 + 700);
        assert_eq!(engine.slots.len(), 1);
    }

    #[test]
    fn a_program_and_an_agent_are_started_as_one_seat() {
        let config = config(
            r#"
[[schedule]]
name = "audit"
when = "daily 03:00"
agent = "claude"
project = "~/work/app"
prompt = "look for dead code"
machine = "box"

[[schedule]]
name = "build"
when = "every 2h"
command = "make all"

[[machine]]
name = "box"
host = "me@box"
"#,
        );
        let audit = job_for(&config.schedules.list[0], 3).unwrap();
        assert_eq!(audit.name, "audit-3/run");
        assert_eq!((audit.command.as_str(), audit.prompt.as_deref()), ("claude", Some("look for dead code")));
        assert_eq!(audit.machine.as_deref(), Some("box"));
        // By the parts of the path and not by its letters: the folder of a Windows ends in `work\app`, and the parts are the same on every system.
        assert!(audit.cwd.as_deref().is_some_and(|cwd| Path::new(cwd).ends_with("work/app") && !cwd.starts_with('~')), "{:?}", audit.cwd);
        let build = job_for(&config.schedules.list[1], 4).unwrap();
        assert_eq!((build.command.as_str(), build.prompt.as_deref()), ("make all; exit", None));
    }

    #[test]
    fn how_a_run_stands_is_judged_from_its_seats() {
        let working = Look::Working;
        let done = Look::Done;
        let failed = Look::Failed("ended with code 2".into());
        let waiting = Look::Waiting("ok?".into());
        let table = [
            (vec![], 0, Status::Done, None),
            (vec![done.clone()], 0, Status::Done, None),
            (vec![working.clone(), done.clone()], 0, Status::Running, None),
            (vec![failed.clone(), working.clone()], 0, Status::Running, None),
            (vec![failed.clone(), done.clone()], 0, Status::Failed, Some("ended with code 2")),
            (vec![waiting.clone(), working.clone()], 0, Status::NeedsYou, Some("ok?")),
            (vec![waiting.clone()], 3600, Status::TimedOut, Some("still going after 60 minutes, and waiting: ok?")),
            (vec![working.clone()], 3600, Status::TimedOut, Some("still going after 60 minutes")),
            (vec![done.clone()], 99_999, Status::Done, None),
        ];
        for (looks, age, status, note) in table {
            assert_eq!(judge(&looks, age, 60), (status, note.map(str::to_string)), "{looks:?} at {age}");
        }
    }

    fn pane(process: &str, exited: Option<i32>, status: Option<serde_json::Value>) -> PaneInfo {
        serde_json::from_value(serde_json::json!({
            "id": 1, "pid": 2, "cols": 80, "rows": 24, "scrollback": 0, "process": process,
            "exited": exited, "status": status, "name": "x-1/run"
        }))
        .unwrap()
    }

    #[test]
    fn a_pane_says_how_its_seat_is() {
        let said = |state: AgentState, message: Option<&str>| Some(serde_json::json!({"state": state, "message": message, "serial": 1}));
        assert_eq!(look_of(None, 0), Look::Done, "the person closed it");
        assert_eq!(look_of(Some(&pane("sleep", Some(0), None)), 0), Look::Done);
        assert!(matches!(look_of(Some(&pane("make", Some(2), None)), 0), Look::Failed(text) if text.contains("code 2")));
        assert_eq!(look_of(Some(&pane("claude", None, said(AgentState::Working, None))), 0), Look::Working);
        assert_eq!(look_of(Some(&pane("claude", None, said(AgentState::Waiting, Some("Allow?")))), 0), Look::Waiting("Allow?".into()));
        assert_eq!(look_of(Some(&pane("claude", None, said(AgentState::Waiting, Some("  ")))), 0), Look::Waiting("waits for you".into()));
        assert_eq!(look_of(Some(&pane("claude", None, said(AgentState::Done, None))), 0), Look::Done);
        assert!(matches!(look_of(Some(&pane("claude", None, said(AgentState::Error, Some("rate limit")))), 0), Look::Failed(text) if text == "rate limit"));
        // Nothing said: it is starting, until the shell has been in front long enough that nothing is.
        assert_eq!(look_of(Some(&pane("zsh", None, None)), 5), Look::Working);
        assert_eq!(look_of(Some(&pane("zsh", None, None)), SETTLE), Look::Done);
        assert_eq!(look_of(Some(&pane("-zsh", None, None)), SETTLE), Look::Done);
        assert_eq!(look_of(Some(&pane("claude", None, None)), 3600), Look::Working);
    }

    #[test]
    fn every_shell_that_cursio_knows_in_front_of_a_seat_says_that_the_agent_ended() {
        // The seat may be on a Computer, whose shell is whatever its person runs: the scheduler asks the one list of shells, not a list of its own.
        for shell in ["csh", "xonsh", "elvish", "pwsh", "login", "-bash", "-pwsh"] {
            assert_eq!(look_of(Some(&pane(shell, None, None)), 5), Look::Working, "{shell}: still starting when the time to start has not passed");
            assert_eq!(look_of(Some(&pane(shell, None, None)), SETTLE), Look::Done, "{shell}: in front again after the time to start");
        }
        // A program of a person's that only looks like a shell's name is no shell.
        for program in ["claude", "node", "python3", "bashful", "cursio"] {
            assert_eq!(look_of(Some(&pane(program, None, None)), 3600), Look::Working, "{program}");
        }
    }

    #[test]
    fn an_automation_that_is_every_hour_is_not_run_two_days_late() {
        let mut host = Fake::default();
        let mut engine = engine(&entry("hourly_wake", "every 1h", ""), vec![old_run(1, "hourly_wake", T0)], T0);
        assert_eq!(engine.slots[0].due, Some(T0 + 3600));

        // Two days asleep: the missed hourly run is skipped, not started two days late, and the next is an hour from wake.
        let wake = T0 + 2 * DAY;
        engine.step(wake, &mut host);
        assert!(host.started.is_empty(), "an hourly automation must not run two days late on wake");
        let skipped = last(&engine);
        assert_eq!((skipped.status, skipped.why.as_str()), (Status::Skipped, "catch-up"));
        assert_eq!(engine.slots[0].due, Some(wake + 3600));
        assert_eq!(
            crate::schedule_cmd::next_due(&engine.config.schedules.list[0], engine.runs(), wake),
            Some(wake + 3600),
            "next_due agrees with the engine after a skipped wake"
        );

        // Turning a disabled hourly automation back on after two days re-arms it from now, and next_due agrees.
        let off = config(&entry("hourly_reenable", "every 1h", "enabled = false"));
        let (mut engine2, _) = Engine::new(off, vec![old_run(1, "hourly_reenable", T0)], T0);
        let rearmed_at = T0 + 2 * DAY;
        let on = config(&entry("hourly_reenable", "every 1h", "enabled = true"));
        engine2.reload(on.clone(), rearmed_at);
        assert_eq!(engine2.slots[0].due, Some(rearmed_at + 3600), "re-enabling re-arms from now, not from before it was off");
        assert_eq!(
            crate::schedule_cmd::next_due(&on.schedules.list[0], engine2.runs(), rearmed_at),
            Some(rearmed_at + 3600),
            "next_due agrees with the engine on a re-enabled automation instead of saying Due now"
        );
        engine2.step(rearmed_at, &mut host);
        assert!(host.started.is_empty(), "re-enabling does not fire immediately for a run from two days ago");
    }
}
