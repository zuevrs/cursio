//! The Automations page of the settings (`Page::Schedules`): "New automation" at the top, at the right of the line that names the
//! list (the form is `schedule_form.rs`, and takes that line's place while it is open), and under it one row for each automation
//! of the config. A row is one line: a dot that says how it stands, its name, how long to the next run (`in 13h`) and its switch;
//! a run that failed, needs the person or goes on has its word before that, and a failed one has under the line the one line of why it
//! failed with `Open Thread`. A press on the line opens the rest under it: when it runs in words, when it comes next, what it starts, how
//! its runs went, and Run now, Edit and Delete. The ones the config's reader refused are a line and the one sentence of what is wrong with them. A
//! page with none says so in one line and lists four to start from; a press on one opens the form with it filled in. The way to
//! the file is the link at the foot of the Settings window: the form writes the keys it knows, and the rest is said there.

use super::schedule_form::{ScheduleForm, TEMPLATES, Template, unread_time};
use super::*;
use crate::config::ScheduleConfig;
use crate::runs::summary::{Period, Summary};
use crate::runs::{self, Run, Status};
use crate::elapsed::{ago, span_fine};
use crate::schedule::Spec;
use crate::scheduler::preview::Preview;
use crate::schedule_words::summary::{period_label, summary_lines};
use crate::schedule_words::{blame_words, guard_words, history_of, history_row_words, last_words, next_words, short_month, unix_now, what_words, when_line, when_words, word_of};
use std::path::PathBuf;
use std::time::Duration;

/// How often the history is read again while the page is open.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How many runs of a schedule its history shows.
const MOST_HISTORY: usize = 6;
/// How many rows a list has before only the ones near the screen are drawn.
const WINDOWED_FROM: usize = 16;
/// How wide the word for the last run is where the list says one it has no room for (a row that is refused): the same in every such row, so that the words line up.
const RESULT_WIDTH: f32 = 64.0;
/// The least room the words for the next run are given in a wide window (`in 13h`, `in 12h 40m`, `Due now`, `Paused`, `On event`, the day of one that is far off): the same in every row, so that the
/// switches line up whichever row says what. The longest of the rows widens it (`next_room`), since words that are cut are the one fact that the row is for. A narrow window gives each its own width.
const NEXT_WIDTH: f32 = 80.0;
/// What a letter of those words takes at the size they are set in: an estimate, since the room is fixed before a row is drawn.
const NEXT_LETTER: f32 = 7.0;
/// The most room they are given: a longer one is cut at the end, and the name does not give up more than this for it.
const NEXT_MOST: f32 = 150.0;
/// How much room the line under the name of a row takes: what a row adds to the height of the line that the long list is windowed by.
const SUB_HEIGHT: f32 = 17.0 + controls::SM;
/// The most letters of why a run failed that the one line under its row shows: the rest is in the Thread that `Open Thread` opens, and in the history of the open row.
const REASON_LETTERS: usize = 90;

/// What the search of the settings finds the page's blocks by, besides their words over them.
/// Besides what the blocks said before, it keeps the words of the strip and of the line about the file that this page no longer has
/// as blocks (active, ok, failed, next, due, count, glance, config, file, options, yet): a person who looks for them still reaches the page.
const SCHEDULE_WORDS: &str = "automations automation schedules schedule run runs every daily weekly cron when time timer automatic repeat history job inbox new add edit delete active ok failed next up due count config file options toml glance nothing yet empty none";
const TEMPLATE_WORDS: &str = "automations schedules templates template start example morning triage nightly test sweep repo health check weekly changelog";
/// The one sentence of an empty list of automations: the page says it, the popover of the bar says it, and the tooltip of the bar says it,
/// all by this one constant, so that the three cannot drift apart; the search lists the page by the same words.
pub(crate) const NOTHING_RUNS: &str = tr_const!("No automations yet");

/// What Run now was answered, under the row of the automation.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    text: String,
    /// Whether it went wrong: it is red, and it stays until the next press.
    wrong: bool,
    /// The run that the server said it started, which is what the words are about.
    run: Option<u64>,
}

impl Said {
    /// Whether the words are still to be read. What was said of a run that began is told while it goes on: once the history has it
    /// ended, the row says how it went and the green line goes. A refusal stays until the next press.
    fn stands(&self, history: &[Run]) -> bool {
        match self.run {
            Some(id) => !history.iter().any(|run| run.id == id && run.status != Status::Running),
            None => true,
        }
    }
}

/// The number of the run that the server says it started: `run 3 of oops started` is the third.
fn run_told(text: &str) -> Option<u64> {
    text.strip_prefix("run ")?.split(' ').next()?.parse().ok()
}

/// A line of the history under a row. The newest run is what the closed row above is about: it says how that run went when it is not the quiet kind (`status_told`), and the line under it says
/// why a failure failed (`said_told`), so the history does not tell either a second time and keeps what the row does not: when the run was and how long it took.
fn history_line(run: &Run, status_told: bool, said_told: bool, now: i64) -> String {
    history_row_words(run, now, status_told, said_told)
}

/// What a row says that takes the clock and the history to say: made once for each second and each change of the list, not for
/// each frame.
#[derive(Clone)]
struct CachedRow {
    standing: Standing,
    /// When it runs, in words: the open row has them first.
    when: String,
    /// How its last run went, in one word: the line says it only where it is not the quiet kind (failed, asks, goes on).
    result: &'static str,
    /// Why it is off, when the guard switched it off (after failures in a row), said first when the row is open.
    guard: Option<String>,
    /// What it is for, in its owner's words (`about`), said under that when the row is open.
    about: Option<String>,
    /// When it comes next, said first when the row is open (an event has no next time).
    next_line: Option<String>,
    /// What the line at rest says of the next run, whatever it is (`in 13h`, `Due now`, `Paused`, `On event`): a word for why there is none, never a blank (`next_slot`).
    next: String,
    /// What stands under the name: how the last run went, what starts and on which Computer (`facts_line`), and whether any of it is a trouble.
    sub: String,
    sub_care: bool,
    what: String,
}

struct CachedSchedules {
    now: i64,
    schedules: Vec<ScheduleConfig>,
    refused_len: usize,
    rows: Vec<Option<CachedRow>>,
}

/// What the page keeps besides the config.
pub(super) struct Extras {
    /// What the schedules of this computer did, as the history file had it when it was last read.
    pub(super) history: Vec<Run>,
    /// The schedule whose row is open: what it starts, how its runs went, and what can be done to it.
    pub(super) open: Option<String>,
    /// How far back the summary under the open row looks (`Summary`): one choice for the page, and a week until a person chooses another.
    pub(super) period: Period,
    /// What was said when a schedule was asked to run now.
    said: HashMap<String, Said>,
    /// The schedules that were asked to run and have not been answered, each as it was when it was asked: what the server says is told of that one and of no other that has its name by then.
    asking: HashMap<String, ScheduleConfig>,
    /// Whether the history has been read: until it has, a row says nothing of how its last run went, since it would say that it never ran.
    pub(super) loaded: bool,
    /// The number of the read of the history that is the newest: an answer of an older read is not taken, nor is one that a test or a newer read has replaced.
    reads: u64,
    /// Whether the folder that an Automation of this computer starts in is there, as the last look found it. It is looked at in the background, on the same turn as the history.
    folders: HashMap<PathBuf, bool>,
    /// How the server is asked to run one (`schedule_cmd::ask_to_run`): a test puts one of its own in the place of it, which starts nothing.
    pub(super) ask: fn(&str) -> Result<String, String>,
    /// Reads the history again now and then while the page is open.
    watching: Option<Task<()>>,
    /// The form that makes and changes a schedule.
    pub(super) form: ScheduleForm,
    /// Cached words of the rows for the current second and schedule list.
    cache: std::cell::RefCell<Option<CachedSchedules>>,
}

impl Extras {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Extras {
        Extras {
            history: Vec::new(),
            open: None,
            period: Period::Week,
            said: HashMap::new(),
            asking: HashMap::new(),
            loaded: false,
            reads: 0,
            folders: HashMap::new(),
            ask: crate::schedule_cmd::ask_to_run,
            watching: None,
            form: ScheduleForm::new(theme, window, cx),
            cache: std::cell::RefCell::new(None),
        }
    }
}

/// How the dot of a schedule looks: its last run says how it stands, and one that is off is a ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Off,
    Fine,
    Asks,
    Failed,
    Going,
}

fn standing_of(enabled: bool, history: &[Run], name: &str) -> Standing {
    if !enabled {
        return Standing::Off;
    }
    match runs::last_run(history, name).map(|run| run.status) {
        Some(Status::Failed | Status::TimedOut) => Standing::Failed,
        Some(Status::NeedsYou) => Standing::Asks,
        Some(Status::Running) => Standing::Going,
        Some(Status::Done | Status::Skipped | Status::Quiet) | None => Standing::Fine,
    }
}

/// How its last run went, in the one word the line has for it (`word_of`): what the history says of the newest run, and "Not run" for an
/// automation that has not run yet.
fn result_of(history: &[Run], name: &str) -> &'static str {
    runs::last_run(history, name).map_or(tr!("Not run"), word_of)
}

/// How the last runs of a schedule went, the oldest first, as many as the history of a row lists (`MOST_HISTORY`): what the dots of the chart say. A schedule that has
/// not run has none.
fn recent_of(history: &[Run], name: &str) -> Vec<Status> {
    // The line of the guard says that an Automation was switched off; it is no run, and has no dot.
    let mut recent: Vec<Status> = history_of(history, name, usize::MAX).into_iter().filter(|run| !run.is_guard()).take(MOST_HISTORY).map(|run| run.status).collect();
    recent.reverse();
    recent
}

/// What the card of the agent that an automation starts calls it, where the agent's word names a card: a word that none names is a command and has no mark.
pub(super) fn agent_of(schedule: &ScheduleConfig) -> Option<&'static str> {
    let word = schedule.agent.as_deref()?;
    crate::vendors::by_name(word).map(|vendor| vendor.spec().display_name)
}

/// What an automation says of its next run, as "Next: tomorrow 03:00 (in 3h)". An event has no next time (its own words are on the line), and one that is off has none either: its switch says
/// that. One that is due at once or never due says so.
fn next_said(schedule: &ScheduleConfig, history: &[Run], now: i64) -> Option<String> {
    if !schedule.enabled || schedule.spec().is_ok_and(|spec| spec.is_event()) {
        return None;
    }
    // A moment that has run is told by its own words (`Ran once, 6 Nov 09:00`): it has no next time to say.
    if schedule.spec().is_ok_and(|spec| matches!(spec, crate::schedule::Spec::Once { .. })) && crate::scheduler::once_ran(schedule, history) {
        return None;
    }
    let next = next_words(schedule, history, now);
    Some(if next.contains(" (in ") { tr_f!("Next: {next}", next = next) } else { tr_f!("Next: {}", next.to_lowercase()) })
}

/// What the open row says of the next run: only what its line at rest does not (`next_short`: how long to it, or `Due now`) and what the words of its time do not (a moment that is still ahead
/// is the moment). That is a time that never comes, which has no span to say on the line.
fn next_line(schedule: &ScheduleConfig, history: &[Run], now: i64) -> Option<String> {
    let said = next_said(schedule, history, now)?;
    let once = schedule.spec().is_ok_and(|spec| matches!(spec, crate::schedule::Spec::Once { .. }));
    (!once && next_short(schedule, history, now).is_none()).then_some(said)
}

/// What the line of a row says of the next run, in the room it has: how long to it (`in 13h`, the words that `next_said` has in its brackets) or `Due now` for one that missed its time. Nothing
/// for what has no next time (off, an event, a moment that has run, a time that never comes): its switch and its own words say it. Nothing either for a moment that is still ahead: its words
/// are the moment (`Once, 15 Jun 2031 09:00`), and `in 1681d 12h` beside them says nothing more (and is another picture every hour).
fn next_short(schedule: &ScheduleConfig, history: &[Run], now: i64) -> Option<String> {
    next_said(schedule, history, now)?;
    let due = crate::schedule_cmd::next_due(schedule, history, now)?;
    if due <= now {
        return Some(tr!("Due now").to_string());
    }
    if schedule.spec().is_ok_and(|spec| matches!(spec, Spec::Once { .. })) {
        return None;
    }
    Some(tr_f!("in {span}", span = crate::elapsed::span_fine(due - now)))
}

/// How far off a next run is when the line at rest says its day and not how long to it: `in 1681d 12h` is no help to a person and is another picture every hour.
const FAR_OFF: i64 = 60 * 86_400;

/// What the line at rest says of the next run, whatever it is: how long to it (`in 13h`), the day of one that is far off, or the one word that says why there is none, so that no row is
/// left blank for a reason that is not told: it is off (`Paused`), it waits for something to happen (`On event`), its time came and nothing ran it (`Due now`), its moment ran (`Done`) or
/// went by (`Missed`), or its time cannot be told here (`Unavailable`). It is the first of what `scheduler::preview` tells, as the form and the scheduler have it.
fn next_slot(schedule: &ScheduleConfig, history: &[Run], now: i64) -> String {
    match Preview::of_entry(schedule, history, now) {
        Preview::Paused => tr!("Paused").to_string(),
        Preview::Event => tr!("On event").to_string(),
        Preview::Missed { .. } => tr!("Due now").to_string(),
        Preview::Runs { zone, times } => match times.first() {
            Some(&due) if due - now > FAR_OFF => {
                let civil = zone.civil(due);
                format!("{} {} {}", civil.day, short_month(civil.month), civil.year)
            }
            Some(&due) => tr_f!("in {span}", span = span_fine(due - now)),
            None => tr!("Unavailable").to_string(),
        },
        Preview::Spent if crate::scheduler::once_ran(schedule, history) => tr!("Done").to_string(),
        Preview::Spent => tr!("Missed").to_string(),
        Preview::Wrong(_) => tr!("Unavailable").to_string(),
    }
}

/// How the last run of an Automation went, as it is said under its name: the word of the run (`Said`, `Failed`, `Missed`) and how long ago, or that it has not run. What is still going says so.
/// A moment that was used while the history has nothing of it (the history was trimmed, or its write failed) did run, and `Not run yet` would contradict the `Done` beside the row: it says so.
fn previous_words(history: &[Run], schedule: &ScheduleConfig, now: i64) -> String {
    let Some(run) = runs::last_run(history, &schedule.name) else {
        let used = crate::scheduler::once_ran(schedule, history);
        return if used { tr!("Ran, result not kept").to_string() } else { tr!("Not run yet").to_string() };
    };
    match run.status {
        Status::Running | Status::NeedsYou => word_of(run).to_string(),
        _ => tr_f!("{word} {when}", word = word_of(run), when = ago(now - run.at())),
    }
}

/// Where an Automation runs, in words, and whether that is a place that there is: this computer unless it names a Computer, and then that Computer's name. A name that is not on the list of
/// Computers says so (the reader of the config leaves such an entry out, so it is seen only between a Computer being forgotten and the file being read again).
pub(super) fn computer_of(schedule: &ScheduleConfig, machines: &[MachineConfig]) -> (String, bool) {
    match schedule.machine_name() {
        None => (tr!("This computer").to_string(), true),
        Some(name) if machines.iter().any(|machine| machine.name == name) => (name.to_string(), true),
        Some(name) => (tr_f!("{name} is not in your Computers", name = name), false),
    }
}

/// What an Automation starts, in few words: the name of the card of its agent where one names it, or the word that was written; the command, cut to a line.
fn starts_short(schedule: &ScheduleConfig) -> String {
    match (schedule.command_text(), schedule.agent_name()) {
        (Some(command), _) => crate::graphemes::head(command.lines().next().unwrap_or_default(), COMMAND_LETTERS).to_string(),
        (None, Some(agent)) => agent_of(schedule).unwrap_or(agent).to_string(),
        (None, None) => tr!("Starts nothing").to_string(),
    }
}

/// How many letters of a command the line under a name keeps.
const COMMAND_LETTERS: usize = 30;

/// What stands under the name of a row: how the last run went (left out until the history has been read, since it would say that it never ran), what starts, on which Computer, and a folder that was
/// looked for and is not there. Only facts that were found; the second is whether one of them is a trouble.
pub(super) fn facts_line(schedule: &ScheduleConfig, history: Option<&[Run]>, machines: &[MachineConfig], folder_missing: bool, now: i64) -> (String, bool) {
    let (computer, listed) = computer_of(schedule, machines);
    let mut parts: Vec<String> = history.map(|history| previous_words(history, schedule, now)).into_iter().collect();
    parts.push(starts_short(schedule));
    parts.push(computer);
    if folder_missing {
        parts.push(tr!("Folder not found").to_string());
    }
    (parts.join("  \u{b7}  "), folder_missing || !listed)
}

/// What the page says of an automation that the reader of the config left out: a name for its row, and one sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Refused {
    /// What the row is called: the name in the file, or its place when it had none; nothing when the line did not say.
    name: String,
    /// What is wrong, from "Not read:" on.
    said: String,
    /// Whether `name` is the one the entry has in the file (and not its place in the list): the one a row can be mended or taken out by.
    named: bool,
    /// The words of its time that could not be read, when that is what was wrong: what the form of Edit starts with.
    when: String,
}

/// The reader's line about an entry that it left out (`schedule "bad": when = "sometimes": column 1: ...`, `schedule number 2: has no
/// name`) as the row says it: the name over the row, and a sentence that begins with "Not read:". A time that cannot be read is told
/// as the form tells it (`unread_time`); the rest are the reader's words, with the word of the page (an automation) for its own, and
/// "it" before a verb that had the name before it. A line of a shape that is not known is kept as it was.
fn refused_words(problem: &str) -> Refused {
    let (name, why, named) = if let Some((name, why)) = problem.strip_prefix("schedule \"").and_then(|rest| rest.split_once("\": ")) {
        (name.to_string(), why, true)
    } else if let Some((place, why)) = problem.strip_prefix("schedule number ").and_then(|rest| rest.split_once(": ")) {
        (tr_f!("Automation {place}", place = place), why, false)
    } else {
        (String::new(), problem, false)
    };
    let time = why.strip_prefix("when = \"").and_then(|rest| rest.rsplit_once("\": column ")).and_then(|(when, _)| Some((when, Spec::parse(when).err()?)));
    let when = time.as_ref().map(|(when, _)| when.to_string()).unwrap_or_default();
    let said = match time {
        Some((when, error)) => unread_time(when, &error),
        None => {
            let why = why.replace("is a second schedule of that name", "is a second automation of that name");
            let sentence = if ["says ", "starts ", "has ", "is "].iter().any(|verb| why.starts_with(verb)) { format!("it {why}") } else { why };
            if sentence.ends_with('.') { sentence } else { format!("{sentence}.") }
        }
    };
    Refused { name, said: tr_f!("Not read: {said}", said = said), named, when }
}

/// Why a run failed, in the one line the row shows under itself: the first line of what the run's note says, cut to `REASON_LETTERS`. A run that the provider, a limit or the network failed says
/// that first, and that it does not count toward the guard (`runs::Blame`), so that a person who sees three of them in a row knows why the Automation is still on. Nothing where the run said
/// nothing, so that the row says the word of how it went instead.
pub(super) fn failure_reason(run: &Run) -> Option<String> {
    let line = run.note.as_deref()?.lines().map(str::trim).find(|line| !line.is_empty())?;
    let said = crate::graphemes::head(line, REASON_LETTERS);
    Some(match blame_words(run.blame()) {
        Some(blame) => tr_f!("{blame}, not counted: {said}", blame = blame, said = said),
        None => said.to_string(),
    })
}

/// What a row says under itself when its last run failed: the run's number, why (the first line of its note, or the word for how it ended where the run said nothing) and whether the run
/// has a Thread to open. Nothing for a row whose last run did not fail.
fn failure_of(history: &[Run], name: &str, standing: Standing, result: &str) -> Option<(u64, String, bool)> {
    if standing != Standing::Failed {
        return None;
    }
    let run = runs::last_run(history, name)?;
    Some((run.id, failure_reason(run).unwrap_or_else(|| result.to_string()), !run.seats.is_empty()))
}

/// Which of these folders are there. A path is read where the window does not wait for it (`look_at_schedules`).
fn folders_found(folders: &[PathBuf]) -> HashMap<PathBuf, bool> {
    folders.iter().map(|dir| (dir.clone(), dir.is_dir())).collect()
}

impl SettingsView {
    /// The page is open: the history and the folders are read, and again every few seconds for as long as the page stays open. The disk is read on another thread (`read_later`), the first
    /// time at once: the window draws the page meanwhile, and what a row says of its last run waits for the answer. A page that is opened again while it is being looked at asks once more.
    pub(super) fn look_at_schedules(&mut self, cx: &mut Context<Self>) {
        self.schedules.cache.borrow_mut().take();
        if self.schedules.watching.is_some() {
            self.read_schedules_now(cx);
            return;
        }
        self.schedules.watching = Some(cx.spawn(async move |this, cx| {
            let mut first = true;
            loop {
                if !first {
                    cx.background_executor().timer(LOOK_EVERY).await;
                }
                first = false;
                let Ok((ticket, folders)) = this.update(cx, |this, _| (this.next_schedule_read(), this.schedule_folders())) else {
                    break;
                };
                let found = crate::read_later::off_the_window(cx.background_executor(), move || (runs::load(&runs::path()), folders_found(&folders))).await;
                let open = this.update(cx, |this, cx| {
                    if this.page != Page::Schedules {
                        this.schedules.watching = None;
                        return false;
                    }
                    this.take_schedule_read(ticket, found, cx);
                    true
                });
                if !open.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// The number of a read of the history that is about to be asked for: it is the newest, and an answer of an older one is not taken.
    fn next_schedule_read(&mut self) -> u64 {
        self.schedules.reads += 1;
        self.schedules.reads
    }

    /// What a read of the history and of the folders found is taken, when no newer read has been asked for since.
    fn take_schedule_read(&mut self, ticket: u64, (history, folders): (Vec<Run>, HashMap<PathBuf, bool>), cx: &mut Context<Self>) {
        if self.schedules.reads != ticket {
            return;
        }
        if !self.schedules.loaded || self.schedules.history != history || self.schedules.folders != folders {
            self.schedules.loaded = true;
            self.schedules.history = history;
            self.schedules.folders = folders;
            self.schedules.cache.borrow_mut().take();
            cx.notify();
        }
    }

    /// One read now, on another thread: the history and the folders, taken when they arrive if no newer read was asked for.
    fn read_schedules_now(&mut self, cx: &mut Context<Self>) {
        let ticket = self.next_schedule_read();
        let folders = self.schedule_folders();
        cx.spawn(async move |this, cx| {
            let found = crate::read_later::off_the_window(cx.background_executor(), move || (runs::load(&runs::path()), folders_found(&folders))).await;
            let _ = this.update(cx, |this, cx| this.take_schedule_read(ticket, found, cx));
        })
        .detach();
    }

    /// The folders that the Automations of this computer start in, as paths of this computer: what a look is made at. A folder of another Computer is not here to be looked at.
    pub(super) fn schedule_folders(&self) -> Vec<PathBuf> {
        let home = crate::procinfo::home();
        let mut folders: Vec<PathBuf> = self
            .config
            .schedules
            .list
            .iter()
            .filter(|one| one.machine_name().is_none())
            .filter_map(|one| one.project_dir())
            .map(|dir| PathBuf::from(crate::worktree::expand(dir, home.as_deref())))
            .collect();
        folders.sort();
        folders.dedup();
        folders
    }

    /// "Run now": the session server is asked to start a run of the schedule, and what it says is shown under the row, of the Automation that was asked: one that was changed, taken out or made
    /// again under the same name while the server was being asked is not told what was said of the one before it.
    pub(super) fn run_schedule_now(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.config.schedules.list.iter().find(|one| one.name == name).cloned() else { return };
        if self.schedules.asking.contains_key(name) {
            return;
        }
        self.schedules.asking.insert(name.to_string(), entry);
        self.schedules.said.insert(name.to_string(), Said { text: tr!("Asking Cursio's background server").to_string(), wrong: false, run: None });
        cx.notify();
        let (asked, ask) = (name.to_string(), self.schedules.ask);
        cx.spawn(async move |this, cx| {
            let name = asked.clone();
            let answer = cx.background_executor().spawn(async move { ask(&asked) }).await;
            let _ = this.update(cx, |this, cx| {
                let asked_of = this.schedules.asking.remove(&name);
                let now = this.config.schedules.list.iter().find(|one| one.name == name);
                if asked_of.is_some() && now == asked_of.as_ref() {
                    let said = match answer {
                        Ok(text) => Said { run: run_told(&text), text, wrong: false },
                        Err(why) => Said { text: why, wrong: true, run: None },
                    };
                    this.schedules.said.insert(name, said);
                } else {
                    this.schedules.said.remove(&name);
                }
                this.read_schedules_now(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// "Show history": the last runs of the schedule are listed under its row, or put away again.
    fn show_schedule_history(&mut self, name: &str, cx: &mut Context<Self>) {
        self.schedules.open = if self.schedules.open.as_deref() == Some(name) { None } else { Some(name.to_string()) };
        cx.notify();
    }

    /// The choice of how far back the summary under the open row looks.
    pub(super) fn schedule_set_period(&mut self, period: Period, cx: &mut Context<Self>) {
        if self.schedules.period != period {
            self.schedules.period = period;
            cx.notify();
        }
    }

    /// The history, set by hand: a window test has no history file of the computer it runs on to read.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn set_schedule_history(&mut self, history: Vec<Run>) {
        // A read that is on its way is older than what is set now.
        self.schedules.reads += 1;
        self.schedules.loaded = true;
        self.schedules.history = history;
        self.schedules.cache.borrow_mut().take();
    }

    /// What a search lists the page by: the blocks of `schedule_items`, in the same order (a test keeps the two equal).
    pub(super) fn schedules_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let schedules = &self.config.schedules;
        let mut rows = vec![(tr!("New automation"), String::new(), SCHEDULE_WORDS, None)];
        if schedules.list.is_empty() && schedules.problems.is_empty() {
            // With the form open it is the page: the templates are back once it is put away.
            if !self.schedules.form.open {
                rows.push((tr!("Start from a template"), String::new(), TEMPLATE_WORDS, None));
            }
        } else {
            rows.push((tr!("Your automations"), String::new(), SCHEDULE_WORDS, None));
        }
        rows
    }

    fn ensure_schedule_cache(&self, now: i64) {
        let schedules = &self.config.schedules.list;
        let refused_len = self.config.schedules.problems.len();
        let mut cache = self.schedules.cache.borrow_mut();
        let valid = cache.as_ref().is_some_and(|cached| {
            cached.now == now && cached.refused_len == refused_len && cached.schedules == *schedules
        });
        if !valid {
            *cache = Some(CachedSchedules { now, schedules: schedules.clone(), refused_len, rows: vec![None; schedules.len()] });
        }
    }

    fn cached_schedule_row(&self, ix: usize, schedule: &ScheduleConfig, now: i64) -> CachedRow {
        self.ensure_schedule_cache(now);
        let mut cache = self.schedules.cache.borrow_mut();
        let cached = cache.as_mut().expect("cache populated");
        if let Some(Some(row)) = cached.rows.get(ix) {
            return row.clone();
        }
        let history = &self.schedules.history;
        // A folder is said not to be there only when it was looked at and was not; a folder of another Computer is not looked at here.
        let home = crate::procinfo::home();
        let missing = schedule.machine_name().is_none()
            && schedule.project_dir().is_some_and(|dir| self.schedules.folders.get(&PathBuf::from(crate::worktree::expand(dir, home.as_deref()))) == Some(&false));
        let (sub, sub_care) = facts_line(schedule, self.schedules.loaded.then_some(history.as_slice()), &self.config.machines, missing, now);
        let row = CachedRow {
            standing: standing_of(schedule.enabled, history, &schedule.name),
            when: when_line(schedule, history),
            result: result_of(history, &schedule.name),
            guard: (!schedule.enabled && runs::guarded(history, &schedule.name).is_some()).then(guard_words),
            about: schedule.about_text().map(str::to_string),
            next_line: next_line(schedule, history, now),
            next: next_slot(schedule, history, now),
            sub,
            sub_care,
            what: what_words(schedule),
        };
        if let Some(slot) = cached.rows.get_mut(ix) {
            *slot = Some(row.clone());
        }
        row
    }

    /// What is on the page: the line that holds the button that makes an automation (the form, once it is open), then the list of
    /// them, or, when there is none, the line that says so over four to start from.
    pub(super) fn schedule_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let schedules = &self.config.schedules;
        let top = Item::Block { label: tr!("New automation"), #[cfg(test)] words: SCHEDULE_WORDS, body: self.schedule_top(window, cx).into_any_element() };
        if schedules.list.is_empty() && schedules.problems.is_empty() {
            // With the form open it is the page: the templates are under it again once it is put away (a row opens the form, so
            // there is nothing left to pick from).
            if self.schedules.form.open {
                return vec![top];
            }
            let body = self.schedule_templates(cx).into_any_element();
            // The word over the four is the page's own kind of title, as every other group of rows has; the longer words stay the name a search finds the block by.
            return vec![
                top,
                Item::Heading(tr!("Templates")),
                Item::Block { label: tr!("Start from a template"), #[cfg(test)] words: TEMPLATE_WORDS, body },
            ];
        }
        vec![top, Item::Block { label: tr!("Your automations"), #[cfg(test)] words: SCHEDULE_WORDS, body: self.schedule_list(cx).into_any_element() }]
    }

    /// What a page with no automation offers to start from: the four templates as a list, a name and, quietly, when it runs. What a
    /// template is for and what it starts are in the tooltip of its row, since a command is not a word to read beside a time. A press
    /// opens the form with it.
    fn schedule_templates(&self, cx: &mut Context<Self>) -> Div {
        let rows = TEMPLATES.iter().enumerate().map(|(ix, template)| self.template_row(ix, template, cx)).collect();
        div().flex_none().flex().flex_col().gap(px(controls::SM)).child(self.list_card(rows))
    }

    fn template_row(&self, ix: usize, template: &Template, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = template.id;
        let tip = format!("{}. {}", tr!(template.about), template.aim.starts());
        let press = named(
            self.row_stop(
            self.press_area()
                .id(("schedule-template", ix))
                .tooltip(widgets::tip_of(tip, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.schedule_from_template(ix, window, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.5))
                        .font_weight(crate::theme::medium())
                        .text_color(theme.text)
                        .child(tr!(template.title)),
                )
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_size(px(12.0))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(when_words(template.when))),
                ),
                &format!("schedule-tpl-{id}"),
                cx,
            ),
            move || format!("schedule-tpl-{id}"),
        );
        self.list_row_to_press().child(press)
    }

    /// A row for each automation the config has, and one for each that its reader refused.
    fn schedule_list(&self, cx: &mut Context<Self>) -> Div {
        let now = unix_now();
        let list = &self.config.schedules.list;
        let len = list.len();
        let mut rows: Vec<Div> = Vec::new();
        // A long list draws the rows near the screen and a spacer for the rest. A row that is open (or asks again) is taller than the
        // rest, so with one open every row is drawn.
        let windowed = len > WINDOWED_FROM && self.schedules.open.is_none() && self.schedules.form.sure.is_none();
        if !windowed {
            let room = self.next_room(list.iter().enumerate(), now);
            for (ix, schedule) in list.iter().enumerate() {
                rows.push(self.schedule_row(ix, schedule, now, room, cx));
            }
        } else {
            let row_h = crate::scale::row_height(crate::scale::Row::Listed) + SUB_HEIGHT;
            let rows_y = 90.0;
            let scroll_y = (-f32::from(self.scroll.offset().y)).max(0.0);
            let win_top = (scroll_y - 350.0).max(0.0);
            let win_bottom = scroll_y + 680.0 + 350.0;
            let first = ((win_top - rows_y) / row_h).floor().max(0.0) as usize;
            let first = first.min(len);
            let last = ((win_bottom - rows_y) / row_h).ceil().max(0.0) as usize;
            let last = last.clamp(first, len);
            if first > 0 {
                rows.push(div().w_full().flex_none().h(px(first as f32 * row_h)));
            }
            let room = self.next_room(list.iter().enumerate().take(last).skip(first), now);
            for (ix, schedule) in list.iter().enumerate().take(last).skip(first) {
                rows.push(self.schedule_row(ix, schedule, now, room, cx));
            }
            if last < len {
                rows.push(div().w_full().flex_none().h(px((len - last) as f32 * row_h)));
            }
        }
        // What the reader of the config refused: each one with what is wrong with it, so that it is not lost without a word.
        for (ix, problem) in self.config.schedules.problems.iter().enumerate() {
            rows.push(self.refused_row(ix, problem, cx));
        }
        named(self.list_card(rows), || "schedule-list".to_string())
    }

    /// The room that the words for the next run take in every row of the rows that are drawn: at least `NEXT_WIDTH`, and as much as the longest of them needs, so that none is cut where the
    /// window has the room (`in 1h 37m` is `через 1ч 37мин` in Russian) and the switches still line up.
    pub(super) fn next_room<'a>(&self, rows: impl Iterator<Item = (usize, &'a ScheduleConfig)>, now: i64) -> f32 {
        let longest = rows.map(|(ix, schedule)| crate::graphemes::clusters(&self.cached_schedule_row(ix, schedule, now).next).count()).max().unwrap_or(0);
        (longest as f32 * NEXT_LETTER).clamp(NEXT_WIDTH, NEXT_MOST)
    }

    /// One automation: a line, and under it, once the line is pressed, the rest. The line is a dot that says how it stands, its name, how long to
    /// its next run and its switch (which is not part of the press); a run that failed, needs the person or goes on says so in one word before the
    /// next run. A failed one has, under the line and open or not, the one line of why it failed and the way into its Thread. What the person asked of
    /// it (a run, a delete) is told inside the open part.
    fn schedule_row(&self, ix: usize, schedule: &ScheduleConfig, now: i64, room: f32, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let n = ix + 1;
        let name = schedule.name.clone();
        let open = self.schedules.open.as_deref() == Some(name.as_str());
        let cached = self.cached_schedule_row(ix, schedule, now);
        let (dot, ink) = match cached.standing {
            Standing::Off => (theme.text_faint, theme.text_faint),
            Standing::Fine => (theme.ok, theme.text_dim),
            Standing::Asks => (theme.waiting, theme.warn),
            Standing::Failed => (theme.danger, theme.danger),
            Standing::Going => (theme.working(), theme.text_dim),
        };
        let (press_name, switch_name) = (name.clone(), name.clone());
        // In a narrow window the next run has no fixed room: it takes what it says.
        let narrow = self.rows_wrap.get();
        let next = named(
            div()
                .flex_none()
                .when(!narrow, |column| column.w(px(room)).overflow_hidden().text_ellipsis())
                .whitespace_nowrap()
                .text_right()
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .child(SharedString::from(cached.next.clone())),
            move || format!("schedule-next-{n}"),
        );
        // A word before the next run only for what is not quiet: a run that failed, one that asks, one that goes on. A row that is fine says it with its dot.
        let told = matches!(cached.standing, Standing::Failed | Standing::Asks | Standing::Going).then(|| {
            named(
                div().flex_none().whitespace_nowrap().text_size(px(12.0)).text_color(ink).child(cached.result),
                move || format!("schedule-result-{n}"),
            )
        });
        let press = named(
            self.row_stop(
            self.press_area()
                .id(("schedule-row", ix))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show_schedule_history(&press_name, cx)))
                .child(widgets::dot(dot, 8.0))
                .child(named(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.5))
                        .font_weight(crate::theme::medium())
                        .text_color(theme.text)
                        .child(SharedString::from(name.clone())),
                    move || format!("schedule-text-{n}"),
                ))
                .children(told)
                .child(next)
                .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint)),
                &format!("schedule-row-{n}"),
                cx,
            ),
            move || format!("schedule-row-{n}"),
        );
        let switch = self.switch_for(("schedule-on", ix), format!("schedule-switch-{n}"), schedule.enabled, move |on| Pick::ScheduleEnabled(switch_name.clone(), on), cx);
        let line = self.list_row_to_press().child(press).child(div().flex_none().flex().items_center().child(switch));
        let failure = self.schedule_failure(ix, schedule, &cached, cx);
        // Under the name: how the last run went, what starts and where, in the quiet ink (a trouble in the colour of a word that says a state).
        let sub = named(
            div()
                .flex_none()
                .min_w_0()
                .pl(px(controls::MD + 8.0 + controls::MD))
                .pr(px(controls::MD))
                .pb(px(controls::SM))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(if cached.sub_care { theme.warn } else { theme.text_faint })
                .child(SharedString::from(cached.sub.clone())),
            move || format!("schedule-sub-{n}"),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(line)
            .child(sub)
            .children(failure)
            .when(open, |row| row.child(self.schedule_unfolded(ix, schedule, &cached, now, cx)))
    }

    /// The one line under a row whose last run failed: why, in the words of the run's note cut to a line, and the way into the Thread that the run began (`Open Thread`, where it
    /// has a pane that is still to be found; the shell says so if it is gone). Nothing for a row whose last run did not fail.
    fn schedule_failure(&self, ix: usize, schedule: &ScheduleConfig, cached: &CachedRow, cx: &mut Context<Self>) -> Option<Div> {
        let (id, reason, has_thread) = failure_of(&self.schedules.history, &schedule.name, cached.standing, cached.result)?;
        let theme = self.theme;
        let n = ix + 1;
        let thread = has_thread.then(|| {
            named(
                widgets::button(("schedule-thread", ix), tr!("Open Thread"), Kind::Secondary, theme).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenRun(id)))),
                move || format!("schedule-thread-{n}"),
            )
        });
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .pl(px(controls::MD + 8.0 + controls::MD))
                .pr(px(controls::MD))
                .pb(px(controls::SM))
                .child(named(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(theme.danger)
                        .child(SharedString::from(reason)),
                    move || format!("schedule-why-{n}"),
                ))
                .children(thread),
        )
    }

    /// What a row says once it is pressed: when it runs, when it comes next, what it starts, how its last runs went and what can be done to it.
    /// It is in line with the name of the row, under it.
    fn schedule_unfolded(&self, ix: usize, schedule: &ScheduleConfig, cached: &CachedRow, now: i64, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let history = &self.schedules.history;
        let name = schedule.name.clone();
        let asking = self.schedules.asking.contains_key(&name);
        let said = self.schedules.said.get(&name).filter(|said| said.stands(history)).cloned();
        let sure = self.schedules.form.sure.as_deref() == Some(name.as_str());
        let line = |text: String, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text));
        let runs_shown = history_of(history, &name, MOST_HISTORY);
        // The closed row has said how the newest run went when it is not the quiet kind, and the line under it has told why a failure failed: the history does not say either again.
        let status_told = matches!(cached.standing, Standing::Failed | Standing::Asks | Standing::Going);
        let why_told = cached.standing == Standing::Failed;
        let (run_name, edit_name, delete_name) = (name.clone(), name.clone(), name.clone());
        let n = ix + 1;
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(controls::XS))
            .pt(px(controls::XS))
            .child(named(
                widgets::button(("schedule-run-now", ix), tr!("Run now"), Kind::Quiet, theme)
                    .disabled(asking)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.run_schedule_now(&run_name, cx))),
                move || format!("schedule-run-{n}"),
            ))
            .child(named(
                widgets::button(("schedule-edit", ix), tr!("Edit"), Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.schedule_edit(&edit_name, window, cx))),
                {
                    let probe = format!("schedule-edit-{name}");
                    move || probe
                },
            ))
            .child(named(
                controls::destructive_button(("schedule-delete-open", ix), tr!("Delete"), false, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.schedule_delete(&delete_name, cx))),
                {
                    let probe = format!("schedule-delete-{name}");
                    move || probe
                },
            ));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .pl(px(controls::MD + 8.0 + controls::MD))
            .pr(px(controls::MD))
            .pb(px(controls::MD))
            // What the guard did is first: an Automation that is off for this reason is not off because the person said so.
            .children(cached.guard.clone().map(|text| named(line(text, theme.warn), move || format!("schedule-guard-{n}"))))
            // The words of the time, which the line of the row no longer has.
            .child(named(line(cached.when.clone(), theme.text_dim), move || format!("schedule-open-when-{n}")))
            // What it is for, as its owner wrote it.
            .children(cached.about.clone().map(|text| named(line(text, theme.text_dim), move || format!("schedule-about-{n}"))))
            .children(cached.next_line.clone().map(|next| line(next, theme.text_dim)))
            // What it starts is not cut: this is where a person reads it.
            .child(line(cached.what.clone(), theme.text_faint))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(theme.text_dim)
                    .when(runs_shown.is_empty(), |lines| lines.child(tr!("No runs yet")))
                    // A run whose check said nothing is a grey line: there was nothing to read.
                    .children(runs_shown.iter().enumerate().map(|(at, run)| {
                        div().when(run.status == Status::Quiet, |line| line.text_color(theme.text_faint)).child(SharedString::from(history_line(run, status_told && at == 0, why_told && at == 0, now)))
                    })),
            )
            // What the whole history of it comes to, over a period that the person chooses: only where it has a history to count.
            .when(!runs_shown.is_empty(), |column| column.child(self.schedule_summary(ix, &name, now, cx)))
            .when_some(said, |column, said| column.child(line(said.text, if said.wrong { theme.danger } else { theme.ok })))
            .child(actions)
            .when(sure, |column| column.child(self.schedule_confirm(ix, &name, cx)))
    }

    /// What the history of an open row comes to over the chosen period: the choice of the period, and under it a line for each thing that there is to say (`schedule_words::summary_lines`).
    /// It is counted from the history that the page has read and from nothing else.
    fn schedule_summary(&self, ix: usize, name: &str, now: i64, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let period = self.schedules.period;
        let summary = Summary::of(&self.schedules.history, name, period, now);
        let n = ix + 1;
        let words = Period::CHOICES
            .iter()
            .map(|choice| controls::Word { label: SharedString::from(period_label(*choice)), probe: format!("schedule-period-{}-{n}", choice.word()), tip: None })
            .collect();
        let this = cx.entity();
        let at = Period::CHOICES.iter().position(|choice| *choice == period);
        let bar = controls::words_track(SharedString::from(format!("schedule-period-{n}")), words, at, theme, move |chosen, _, cx| {
            if let Some(choice) = Period::CHOICES.get(chosen).copied() {
                this.update(cx, |this, cx| this.schedule_set_period(choice, cx));
            }
        });
        div()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .pt(px(controls::XS))
            .child(div().flex_none().child(bar))
            .child(named(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(theme.text_dim)
                    .children(summary_lines(&summary).into_iter().map(|line| div().child(SharedString::from(line)))),
                move || format!("schedule-summary-{n}"),
            ))
    }

    /// The question under a row whose Delete was chosen: Delete takes two presses, and the second is on a line of its own, with the
    /// way back.
    fn schedule_confirm(&self, ix: usize, name: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let n = name.to_string();
        let delete_name = name.to_string();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.0))
                    .text_color(theme.text)
                    .child(SharedString::from(tr_f!("Delete {name}? It is taken out of the settings file.", name = name))),
            )
            .child(named(
                controls::destructive_button(("schedule-delete", ix), tr!("Delete"), true, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.schedule_delete(&delete_name, cx))),
                move || format!("schedule-delete-sure-{n}"),
            ))
            .child(named(
                widgets::button(("schedule-keep", ix), tr!("Keep"), Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.schedule_keep(cx))),
                move || format!("schedule-keep-{}", ix + 1),
            ))
    }

    /// The name that a refused entry is mended or taken out by: the one it has in the file, as long as no automation that was kept has
    /// it too (the first table of that name in the file is the kept one, and a Delete would take that one out instead).
    fn refused_handle(&self, refused: &Refused) -> Option<String> {
        let word = |name: &str| crate::fold::lower(&config::rig_word(name));
        let shared = self.config.schedules.list.iter().any(|kept| word(&kept.name) == word(&refused.name));
        (refused.named && !refused.name.trim().is_empty() && !shared).then(|| refused.name.clone())
    }

    /// The row of an automation that the reader of the config refused: a line (a dot, its name, "Not read" and an arrow) and the one
    /// sentence of what is wrong with it, which stays in view. The arrow opens Edit and Delete as it does on every other row (P3-10 of
    /// the third audit: to mend a rule whose time "is not a time" a person had to open the config file by hand). An entry that has no
    /// name of its own, or whose name a kept automation has too, has nothing to be mended or taken out by, so it stays a line with its
    /// sentence.
    fn refused_row(&self, ix: usize, problem: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let n = ix + 1;
        let refused = refused_words(problem);
        let handle = self.refused_handle(&refused);
        let open = handle.as_deref().is_some_and(|name| self.schedules.open.as_deref() == Some(name));
        let name_label = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(13.5))
            .font_weight(crate::theme::medium())
            .text_color(theme.text)
            .child(SharedString::from(if refused.name.is_empty() { tr!("An automation").to_string() } else { refused.name.clone() }));
        let state = div().flex_none().w(px(RESULT_WIDTH)).whitespace_nowrap().text_right().text_size(px(12.0)).text_color(theme.danger).child(tr!("Not read"));
        let line = match handle.clone() {
            None => self.list_row().child(widgets::dot(theme.danger, 8.0)).child(name_label).child(state),
            Some(name) => {
                let press = named(
                    self.row_stop(
                        self.press_area()
                            .id(("schedule-refused-row", ix))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show_schedule_history(&name, cx)))
                            .child(widgets::dot(theme.danger, 8.0))
                            .child(name_label)
                            .child(state)
                            .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint)),
                        &format!("schedule-refused-row-{n}"),
                        cx,
                    ),
                    move || format!("schedule-refused-row-{n}"),
                );
                self.list_row_to_press().child(press)
            }
        };
        let said = named(
            div()
                .id(("schedule-refused", ix))
                .pl(px(controls::MD + 8.0 + controls::MD))
                .pr(px(controls::MD))
                .pb(px(controls::MD))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(theme.danger),
            move || format!("schedule-refused-{n}"),
        )
        .child(SharedString::from(refused.said.clone()));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(line)
            .child(said)
            .when_some(handle.filter(|_| open), |row, name| row.child(self.refused_actions(ix, &name, &refused.when, cx)))
    }

    /// What an open refused row offers: Edit (the form, with the words of its time that could not be read in the field) and Delete
    /// (two presses, with the question and the way back that every row has). The ids come after those of the rows that were kept.
    fn refused_actions(&self, ix: usize, name: &str, when: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let at = self.config.schedules.list.len() + ix;
        let sure = self.schedules.form.sure.as_deref() == Some(name);
        let (edit_name, edit_when, delete_name) = (name.to_string(), when.to_string(), name.to_string());
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .pl(px(controls::MD + 8.0 + controls::MD))
            .pr(px(controls::MD))
            .pb(px(controls::MD))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(controls::XS))
                    .child(named(
                        widgets::button(("schedule-edit", at), tr!("Edit"), Kind::Quiet, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.schedule_edit_refused(&edit_name, &edit_when, window, cx))),
                        {
                            let probe = format!("schedule-edit-{name}");
                            move || probe
                        },
                    ))
                    .child(named(
                        controls::destructive_button(("schedule-delete-open", at), tr!("Delete"), false, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.schedule_delete(&delete_name, cx))),
                        {
                            let probe = format!("schedule-delete-{name}");
                            move || probe
                        },
                    )),
            )
            .when(sure, |column| column.child(self.schedule_confirm(at, name, cx)))
    }

    /// The schedules, for tests: one line each, what is said of the ones that were refused, what Run now answered, and the form.
    pub(super) fn describe_schedules(&self, cx: &gpui_kit::App) -> String {
        let now = unix_now();
        let history = &self.schedules.history;
        let mut out = format!("  schedules: {}, refused {}\n", self.config.schedules.list.len(), self.config.schedules.problems.len());
        if self.config.schedules.list.is_empty() && self.config.schedules.problems.is_empty() && !self.schedules.form.open {
            out.push_str(&format!("    nothing: {NOTHING_RUNS}\n"));
            let titles: Vec<&str> = TEMPLATES.iter().map(|template| template.title).collect();
            out.push_str(&format!("    templates: {}\n", titles.join(", ")));
        }
        for (ix, schedule) in self.config.schedules.list.iter().enumerate() {
            out.push_str(&format!(
                "    {}: {} | {} | {} | next {} | last {}{}{}{}{}{}{}\n",
                ix + 1,
                schedule.name,
                if schedule.enabled { "on" } else { "off" },
                when_line(schedule, history),
                next_words(schedule, history, now),
                last_words(history, &schedule.name, now),
                // What the line has for the next run at rest, which is always a word, and what stands under the name.
                {
                    let cached = self.cached_schedule_row(ix, schedule, now);
                    format!(" | at rest {} | under {}", cached.next, cached.sub)
                },
                if self.schedules.open.as_deref() == Some(schedule.name.as_str()) { " | history shown" } else { "" },
                self.schedules
                    .said
                    .get(&schedule.name)
                    .filter(|said| said.stands(history))
                    .map_or(String::new(), |said| format!(" | said {:?}{}", said.text, if said.wrong { " (wrong)" } else { "" })),
                // The chart of the last runs, the oldest first, and the mark of the agent: said only where the row has them, so that every other report is what it was.
                Some(recent_of(history, &schedule.name))
                    .filter(|recent| !recent.is_empty())
                    .map_or(String::new(), |recent| format!(" | runs {}", recent.iter().map(|status| status.word()).collect::<Vec<_>>().join(","))),
                agent_of(schedule).map_or(String::new(), |title| format!(" | agent {title}")),
                // The line under a row that failed: why, and whether it can open the Thread of the run.
                failure_of(history, &schedule.name, standing_of(schedule.enabled, history, &schedule.name), result_of(history, &schedule.name))
                    .map_or(String::new(), |(_, why, thread)| if thread { format!(" | failed: {why} (Open Thread)") } else { format!(" | failed: {why}") }),
            ));
        }
        // What the open row's history comes to over the chosen period, where it has a history to count.
        if let Some(open) = self.schedules.open.as_deref().filter(|open| history.iter().any(|run| run.schedule == *open)) {
            let summary = Summary::of(history, open, self.schedules.period, now);
            out.push_str(&format!("    summary {open}: {} | {}\n", summary.period.word(), summary_lines(&summary).join(" | ")));
        }
        for problem in &self.config.schedules.problems {
            let refused = refused_words(problem);
            let name = if refused.name.is_empty() { String::new() } else { format!("{} | ", refused.name) };
            // A refused row that has a name of its own opens, as every row does: what it offers is Edit and Delete.
            let opens = match self.refused_handle(&refused) {
                Some(handle) if self.schedules.open.as_deref() == Some(handle.as_str()) => " | open (Edit, Delete)",
                Some(_) => " | opens",
                None => "",
            };
            out.push_str(&format!("    refused: {name}{}{opens}\n", refused.said));
        }
        if let Some(name) = &self.schedules.form.sure {
            out.push_str(&format!("    delete asked once: {name}\n"));
        }
        out.push_str(&self.schedules.form.describe(cx));
        out.push_str(&self.describe_card(cx));
        out.push_str(&self.describe_agent_chips(cx));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule_words::history_words;

    fn run(id: u64, schedule: &str, status: Status) -> Run {
        Run { id, schedule: schedule.to_string(), started: 1, finished: Some(2), status, why: "manual".into(), seats: Vec::new(), note: None, read: false, finding: None, spent: None }
    }

    #[test]
    fn the_dot_of_a_schedule_follows_its_last_run_and_a_schedule_that_is_off_is_a_ring() {
        let history = [run(1, "a", Status::Failed), run(2, "a", Status::Done), run(3, "b", Status::Failed), run(4, "c", Status::NeedsYou)];
        assert_eq!(standing_of(true, &history, "a"), Standing::Fine, "its last run, not its worst");
        assert_eq!(standing_of(true, &history, "b"), Standing::Failed);
        assert_eq!(standing_of(true, &history, "c"), Standing::Asks);
        assert_eq!(standing_of(true, &history, "new"), Standing::Fine, "one that has not run is not in trouble");
        assert_eq!(standing_of(false, &history, "b"), Standing::Off, "off is off, whatever it did");
    }

    const NOW: i64 = 1_760_000_000;

    fn entries(toml: &str) -> Vec<ScheduleConfig> {
        Config::parse(toml).unwrap().schedules.list
    }

    /// A run that the scheduler started on its own, at this time.
    fn on_time(id: u64, schedule: &str, started: i64) -> Run {
        Run { why: "schedule".into(), started, finished: Some(started + 1), ..run(id, schedule, Status::Done) }
    }

    /// A command that runs every day at 03:00 on UTC, a clock that is the same on every computer.
    fn daily() -> ScheduleConfig {
        entries("[[schedule]]\nname = \"oops\"\nwhen = \"daily 03:00\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"~/proj\"\n").remove(0)
    }

    #[test]
    fn the_line_of_a_row_says_when_it_runs_and_how_long_to_the_next_run_and_the_open_row_does_not_say_it_again() {
        // NOW is 08:53 on UTC, so the next 03:00 is tomorrow's.
        assert_eq!(when_words(&daily().when), "Every day at 03:00");
        let next = next_said(&daily(), &[], NOW).expect("a time on the clock has a next one");
        assert!(next.starts_with("Next: tomorrow 03:00 (in "), "{next}");
        assert!(!next.contains("cargo test") && !next.contains("Runs "), "what it starts has a line of its own: {next}");
        assert_eq!(next_line(&daily(), &[], NOW), None, "the line of the row says how long to it, so the open row has no line for it");
        let every = entries("[[schedule]]\nname = \"s\"\nwhen = \"every 2h\"\ncommand = \"git status -sb\"\n").remove(0);
        assert_eq!(when_words(&every.when), "Every 2 hours");
        assert!(next_said(&every, &[], NOW).is_some_and(|line| line.starts_with("Next: ") && !line.contains("git status")));
        assert_eq!(next_line(&every, &[], NOW), None);
    }

    #[test]
    fn the_line_says_how_long_to_the_next_run_in_the_brackets_of_the_open_row_and_nothing_where_there_is_none() {
        // NOW is 08:53 on UTC: the next 03:00 is 18 h 6 min away, and the open row says it in its brackets.
        let said = next_words(&daily(), &[], NOW);
        assert_eq!(next_short(&daily(), &[], NOW).as_deref(), Some("in 18h 6m"));
        assert!(said.ends_with("(in 18h 6m)"), "the line has the words of the open row's brackets: {said}");
        // What was missed is due now, as the open row says.
        let missed = [on_time(1, "oops", NOW - 2 * 86_400)];
        assert_eq!(next_short(&daily(), &missed, NOW).as_deref(), Some("Due now"));
        // Off, an event and a moment that has run say it by their own words, and the line has none for the next run.
        let off = ScheduleConfig { enabled: false, ..daily() };
        assert_eq!(next_short(&off, &[], NOW), None);
        let event = entries("[[schedule]]\nname = \"watch\"\nwhen = 'on file_changed \"src/**\"'\ncommand = \"true\"\n").remove(0);
        assert_eq!(next_short(&event, &[], NOW), None);
        // A moment that is ahead is its own words on the line (`Once, 15 Jun 2031 09:00`); one that was missed an hour ago is made up at once, so it is due now; and one that
        // is older than the catch-up (`next_due`: twelve hours) is only told as missed when the server starts, so the line has no next run for it.
        let ahead = entries("[[schedule]]\nname = \"later\"\nwhen = \"at 2031-06-15 09:00\"\ntz = \"UTC\"\ncommand = \"true\"\n").remove(0);
        assert_eq!(next_short(&ahead, &[], NOW), None);
        let missed_once = entries("[[schedule]]\nname = \"gone\"\nwhen = \"at 2025-10-09 07:53\"\ntz = \"UTC\"\ncommand = \"true\"\n").remove(0);
        assert_eq!(next_short(&missed_once, &[], NOW).as_deref(), Some("Due now"));
        let long_gone = entries("[[schedule]]\nname = \"older\"\nwhen = \"at 2025-10-01 09:00\"\ntz = \"UTC\"\ncommand = \"true\"\n").remove(0);
        assert_eq!(next_short(&long_gone, &[], NOW), None);
    }

    #[test]
    fn what_is_missed_is_due_now_and_one_that_is_off_or_an_event_has_no_next_line() {
        // It ran on its own two days ago and nothing ran it since: it is overdue, and the line of its row says so.
        let missed = [on_time(1, "oops", NOW - 2 * 86_400)];
        assert_eq!(next_said(&daily(), &missed, NOW).as_deref(), Some("Next: due now"));
        assert_eq!(next_line(&daily(), &missed, NOW), None);
        // A moment that is still ahead is the words of its time, which the open row has first; one that never comes is the one case that has a line of its own.
        let ahead = entries("[[schedule]]\nname = \"later\"\nwhen = \"at 2031-06-15 09:00\"\ntz = \"UTC\"\ncommand = \"true\"\n").remove(0);
        assert_eq!(next_line(&ahead, &[], NOW), None);
        // Off says it by its switch, and an event says when it comes by its own words on the line.
        let off = ScheduleConfig { enabled: false, ..daily() };
        assert_eq!(next_line(&off, &[], NOW), None);
        let event = entries("[[schedule]]\nname = \"watch\"\nwhen = 'on file_changed \"src/**\"'\ncommand = \"true\"\n").remove(0);
        assert_eq!(next_line(&event, &[], NOW), None);
        assert_eq!(when_words(&event.when), "When files that match src/** change and are quiet for 30 seconds");
    }

    #[test]
    fn the_word_for_the_last_run_is_the_one_word_of_the_newest_one_and_not_run_when_there_is_none() {
        assert_eq!(result_of(&[], "oops"), "Not run");
        let history = [run(1, "oops", Status::Failed), run(2, "oops", Status::Done), run(3, "other", Status::Failed)];
        assert_eq!(result_of(&history, "oops"), word_of(&history[1]), "the newest run, not the worst");
        assert_ne!(result_of(&history, "oops"), result_of(&history, "other"), "a run that said something and one that failed are two words");
        for status in [Status::Running, Status::NeedsYou, Status::Done, Status::Failed, Status::TimedOut, Status::Skipped, Status::Quiet] {
            let word = result_of(&[run(9, "x", status)], "x");
            assert_eq!(word, word_of(&run(9, "x", status)));
            assert!(!word.contains(' ') || word.split(' ').count() == 2, "one word, or the two that a status is: {word}");
        }
    }

    /// The failure of a run was in the row ("Last: Failed 3s ago: oops-3/run ended with code 3") and again in the first line under it
    /// when the history was opened: its word, and its reason.
    #[test]
    fn a_failure_is_told_once_in_the_row_and_not_again_in_the_first_line_of_the_history() {
        let failed = Run { note: Some("oops-3/run ended with code 3\nmore of it".into()), ..run(3, "oops", Status::Failed) };
        let row = last_words(std::slice::from_ref(&failed), "oops", NOW);
        assert!(row.starts_with("Failed ") && row.ends_with(": oops-3/run ended with code 3"), "{row}");
        // The row has the word and the line under it has the reason: what is left of the newest run is when it was, how long it took and what started it.
        let first = history_line(&failed, true, true, NOW);
        assert!(!first.starts_with("Failed") && first.ends_with(", by hand") && first.contains(", took ") && !first.contains("ended with code 3"), "the row has the word and the reason: {first}");
        // An older run is told in the history alone, so its line keeps its word and what it said.
        let older = history_line(&failed, false, false, NOW);
        assert!(older.starts_with("Failed, ") && older.ends_with(": oops-3/run ended with code 3"), "{older}");
        // The row does not tell what a run that went well said, so the history does; and a row that asks says the word and not what the run said.
        let done = Run { note: Some("all 12 passed".into()), ..run(4, "oops", Status::Done) };
        assert!(!last_words(std::slice::from_ref(&done), "oops", NOW).contains("all 12 passed"));
        assert!(history_line(&done, false, false, NOW).starts_with("Said, ") && history_line(&done, false, false, NOW).ends_with(": all 12 passed"));
        assert!(history_line(&done, true, false, NOW).ends_with(": all 12 passed") && !history_line(&done, true, false, NOW).starts_with("Said"));
        // A run that said nothing has nothing to cut, and a run of a kind that every run of the schedule is (`on its time`) does not say what started it.
        let silent = run(5, "oops", Status::Failed);
        assert_eq!(history_line(&silent, false, false, NOW), history_words(&silent, NOW));
        let on_its_time = Run { why: "schedule".into(), ..run(6, "oops", Status::Done) };
        assert!(history_words(&on_its_time, NOW).ends_with(", on its time") && !history_line(&on_its_time, false, false, NOW).contains("on its time"));
    }

    /// "run 3 of oops started" stayed in green under a row that already showed the run, failed, in red.
    #[test]
    fn the_green_line_of_a_run_that_began_goes_when_that_run_is_over_and_a_refusal_stays() {
        assert_eq!(run_told("run 3 of oops started"), Some(3));
        assert_eq!(run_told("Cursio's background server is not running"), None);
        assert_eq!(run_told("run x of oops started"), None);
        let said = Said { text: "run 3 of oops started".into(), wrong: false, run: run_told("run 3 of oops started") };
        assert!(said.stands(&[]), "the history does not have the run yet");
        assert!(said.stands(&[run(3, "oops", Status::Running)]), "it is going");
        for over in [Status::Done, Status::Failed, Status::TimedOut, Status::Skipped, Status::NeedsYou] {
            assert!(!said.stands(&[run(3, "oops", over)]), "{over:?}: the run is over, and the row says how it went");
        }
        assert!(said.stands(&[run(2, "oops", Status::Failed)]), "an older run that ended is not this one");
        let asking = Said { text: "Asking Cursio's background server".into(), wrong: false, run: None };
        let refused = Said { text: "Cursio's background server is not running".into(), wrong: true, run: None };
        assert!(asking.stands(&[run(3, "oops", Status::Failed)]) && refused.stands(&[run(3, "oops", Status::Failed)]), "these are told until the next press");
    }

    /// The lines that the reader of the config really writes for what it leaves out, one for each way an entry is wrong.
    fn refused(toml: &str) -> Refused {
        let problems = Config::parse(toml).unwrap().schedules.problems;
        assert_eq!(problems.len(), 1, "one entry is left out: {problems:?}");
        refused_words(&problems[0])
    }

    #[test]
    fn what_the_reader_left_out_is_a_name_and_a_sentence_that_begins_with_not_read_and_says_what_to_try() {
        let entry = |name: &str, when: &str, rest: &str| format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\n{rest}");
        for (toml, name, said) in [
            // The line of the page that was: `schedule "bad": when = "sometimes": column 1: `sometimes` does not start a schedule: every, daily, ...`
            (entry("bad", "sometimes", "command = \"true\"\n"), "bad", "Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00."),
            (
                entry("slow", "every 30", "command = \"true\"\n"),
                "slow",
                "Not read: \"every 30\": a unit is missing: m for minutes, h for hours, d for days.",
            ),
            (entry("both", "every 1h", "command = \"true\"\nagent = \"claude\"\n"), "both", "Not read: it says a command and an agent: it starts the one or the other."),
            (
                entry("idle", "every 1h", ""),
                "idle",
                "Not read: it starts nothing: say `agent = \"claude\"`, or `command = \"...\"`.",
            ),
            (
                entry("far", "every 1h", "rig = \"duo\"\n"),
                "far",
                "Not read: this rule starts a rig, and rigs are gone: choose an agent or a command.",
            ),
            ("[[schedule]]\nwhen = \"every 1h\"\ncommand = \"true\"\n".to_string(), "Automation 1", "Not read: missing field `name`."),
            (
                format!("{}{}", entry("twin", "every 1h", "command = \"true\"\n"), entry("twin", "every 2h", "command = \"true\"\n")),
                "twin",
                "Not read: it is a second automation of that name.",
            ),
        ] {
            let told = refused(&toml);
            assert_eq!((told.name.as_str(), told.said.as_str()), (name, said), "{toml}");
            assert!(!told.said.contains("column") && !told.said.contains("schedule"), "the page has neither the reader's column nor its word: {}", told.said);
        }
        // A line of a shape that is not known is kept as it was, with the sentence's start before it.
        let odd = refused_words("`schedule` is not a list of [[schedule]] tables");
        assert_eq!((odd.name.as_str(), odd.said.as_str()), ("", "Not read: `schedule` is not a list of [[schedule]] tables."));
    }
}
