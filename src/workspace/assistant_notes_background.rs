//! What wakes an assistant in the background, as the card of its notes shows it (`assistant_notes.rs`): for each trigger what it waits for and when it is next due, who would do the work and where, with
//! what rights, what is looked at without a model, whether a request that costs may start, how much of each limit is used, what the last wake came to, what was left and why, and what the runs cost
//! as far as the agent said. Four buttons ask for the only things a person can do with one that is there: try it once by hand, turn it on, pause it, and resume it; a fifth, `Remove`, takes away one that
//! is off, paused or over (`removable`). Under the list stands the one way to add another: when it wakes, what it should do, and a press on `Add`.
//!
//! WHAT IT TOUCHES is nothing of its own. The card asks `Wake` for what to show, for the four things above and for adding one; the window's own `Wake` reads the files of the triggers and the tasks and
//! asks the `Driver` (`assistant_triggers::driver`) and writes nothing else. Showing a trigger starts no agent and asks no model, and a trigger that was only made starts nothing until a person has
//! tried it as it is and said yes to turning it on, in two presses, here or anywhere. A trigger that is on wakes only in a step of the window's clock (`Wake::clock`, stepped while one is on), and a
//! run that wakes is offered as a try is: it waits for a yes.
//!
//! A new rule starts disabled. A Project without a conversation can keep a draft rule too.
//! An existing conversation remains bound to its exact identity.
//!
//! WHAT IS TYPED AND NOT ADDED is the person's until the card is left. A card that gives way to a Thread, or is opened over again, puts the two lines aside in the memory of the window (`Unsent`) and has
//! them again when it is opened for the same assistant and the same binding; another Project shows its own lines and never the ones typed for the first. Close, Escape and a click away drop what was typed
//! and what was put aside for that assistant, and nothing is ever written down.
//!
//! WHAT IT KEEPS APART is what is easily taken for one: a run that was LEFT (nothing changed, a limit was used, the Computer was asleep) is no failure and is never told as one; a LIMIT counts runs
//! and is never money; and spend that nobody reported is NOT NONE.

mod interval;
pub(super) use interval::save_interval;
mod editor;
mod review;
mod recovery;
pub(super) mod gates;
pub(super) mod capture;
pub(super) mod topic;
use recovery::available;

use super::assistant_notes::{Card, dollars, outcome_words, sentence};
use super::delegate::wake::Clock;
use super::*;
use crate::assistant_memory::history::Row;
use crate::assistant_tasks::record::Access;
use crate::assistant_triggers::Fault as WakeFault;
use crate::assistant_triggers::event::{WHEN_FOUR_HOURS, WHEN_FILES, WHEN_HOURLY, WHEN_WEEKDAYS};
use crate::assistant_triggers::history::outcome_of;
use crate::assistant_triggers::preview::{Check, First, Preview, Stop as RunStop, Waits, Who};
use crate::assistant_triggers::record::{Pause, Stage, Stand, TriggerId};
use crate::assistant_triggers::status::{Line, Said, Status};
use crate::assistants::agent::Part;
use crate::assistants::binding::Binding;
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::lines::agent_name;
use crate::assistants::snapshot::Snapshot;
use crate::design;

const INSPECT: &str = tr_const!("Inspect recent Project changes and report risks and follow-up checks. Do not change files.");

fn inspect_tasks() -> [&'static str; 2] {
    [INSPECT, crate::i18n::text_for(crate::i18n::Lang::Ru, INSPECT)]
}

use crate::assistant_triggers::event::{CHECK_IN, SWEEP, check_in_tasks, sweep_tasks};

/// What a person can ask of one trigger from the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Do {
    /// The one run by hand that shows what it does, before it is turned on.
    Try,
    /// Turn it on, once it was tried as it is.
    TurnOn,
    Pause,
    Resume,
    /// One check after a missed event or before resuming.
    Check,
}

/// One trigger as the card shows it: where it stands, and what it would do now (or why that cannot be told).
pub(super) struct Wakes {
    pub(super) status: Status,
    pub(super) preview: Result<Preview, WakeFault>,
}

/// What a person says when background work is added. Who it is for is the card's assistant, and the Thread that it is made from is that assistant's own conversation in `project`: neither is said
/// here, so that neither can be anything else.
pub(super) struct Ask {
    pub(super) check_in: bool,
    pub(super) project: ProjectId,
    /// What it waits for, in the words of an Automation (`schedule.rs`): `weekdays 09:00`, `every 1h`, `on file_changed "src/**"`.
    pub(super) when: String,
    /// What the assistant is told each time it wakes, as the person wrote it.
    pub(super) brief: String,
}

/// Whether background work can be added to an assistant in a Project, and if not, why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Making {
    /// Local Project for which the assistant has a current grant.
    Ready(ProjectId),
    /// There is no Project that it may work in to make anything in.
    NoProject,
    /// The assistant or its local grant is unavailable.
    NotYet,
}

/// The binding of the assistant's own Thread in `project`, where it has had its first conversation there on this Computer: what background work is made from, and where what it finds is owed.
fn own_thread<'a>(base: &'a Snapshot, who: &AssistantId, project: &ProjectId) -> Option<&'a Binding> {
    base.binding_of(who, Part::Talks, project).filter(|binding| binding.who.host.is_empty() && binding.conversation.is_some())
}

/// Creation requires a local grant, even before the first conversation.
pub(super) fn making_of(base: &Snapshot, who: &AssistantId, project: Option<&ProjectId>) -> Making {
    let Some(project) = project else { return Making::NoProject };
    if base.get(who).is_some_and(|one| one.is_active() && one.host.is_empty() && one.allowed.iter().any(|a| a.project == *project)) { Making::Ready(project.clone()) } else { Making::NotYet }
}

/// Whose two lines of new background work these are: the assistant's, in the Project that the work would be made in, over the binding of its own Thread there. What is typed for one is never given to
/// another: not to another assistant, not to another Project, and not to a Thread that was begun over again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Whose {
    pub(super) assistant: AssistantId,
    pub(super) project: ProjectId,
    pub(super) binding: BindingId,
}

/// Whose the lines are for `who` in `project`, as the assistants stand in `base`: none where no background work can be added (`making_of`), and the lines are not drawn then.
pub(super) fn whose_of(base: &Snapshot, who: &AssistantId, project: Option<&ProjectId>) -> Option<Whose> {
    let project = project?;
    if !matches!(making_of(base, who, Some(project)), Making::Ready(_)) { return None }
    let binding = own_thread(base, who, project).map(|tie| tie.id.clone()).or_else(|| {
        // Only a draft key. Never persist a fabricated binding in a Caller.
        let digest = crate::sha256::hex(format!("{who}/{project}/{}", base.get(who)?.revision).as_bytes());
        BindingId::parse(&format!("bind-{}", &digest[..32]))
    })?;
    Some(Whose { assistant: who.clone(), project: project.clone(), binding })
}

/// The most sets of lines that are kept at once: a person types for a few Projects, and the oldest is let go of first.
const MOST_UNSENT: usize = 8;

/// What was typed in the two lines of new background work and not added, while the card is away for a moment: kept in the memory of this window and nowhere else, for whose it was typed, and given back
/// to those once and to nothing else. A card that is left (Close, Escape, a click away) drops it, and so does a window that is closed: it is never written down.
#[derive(Default)]
pub(super) struct Unsent {
    pub(super) selected: Option<Whose>,
    kept: Vec<(Whose, String, String)>,
    gates: Vec<gates::Draft>,
    pub(super) rules: super::assistant_rules::Panel,
    pub(super) captures: std::collections::HashMap<BindingId, capture::CaptureState>,
}

impl Unsent {
    /// Keeps the two lines for `whose`, in place of what was kept for them before. Two empty lines keep nothing, and let go of what was kept.
    pub(super) fn set_aside(&mut self, whose: Whose, when: &str, what: &str) {
        self.selected = None;
        self.kept.retain(|(have, _, _)| *have != whose);
        if when.trim().is_empty() && what.trim().is_empty() {
            return;
        }
        if self.kept.len() == MOST_UNSENT {
            self.kept.remove(0);
        }
        self.kept.push((whose, when.to_string(), what.to_string()));
    }

    /// What was kept for exactly `whose`, which is not kept after this.
    pub(super) fn take(&mut self, whose: &Whose) -> Option<(String, String)> {
        self.selected = None;
        let at = self.kept.iter().position(|(have, _, _)| have == whose)?;
        let (_, when, what) = self.kept.remove(at);
        Some((when, what))
    }

    /// Lets go of all that was kept for `assistant`, in every Project: the person cancelled.
    pub(super) fn forget(&mut self, assistant: &AssistantId) {
        self.selected = None;
        self.gates.retain(|g| !g.belongs(assistant));
        self.rules = Default::default();
        self.kept.retain(|(have, _, _)| &have.assistant != assistant);
    }
}

/// The most letters of what a piece of background work is called when the person only said what it does.
const MOST_NAME: usize = 60;

/// What a piece of background work is called: the first words of what it does, on one line, and never a word cut in half.
pub(super) fn name_of(brief: &str) -> String {
    let line = brief.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = crate::graphemes::head(&line, MOST_NAME);
    let whole = if cut.len() < line.len() && !line[cut.len()..].starts_with(' ') { cut.rsplit_once(' ').map_or(cut, |(front, _)| front) } else { cut };
    whole.trim_end().to_string()
}

/// Where the card gets what wakes an assistant and what became of it, and how it asks for the things above. Each call reads the files as they are now: the card holds no copy that could be old.
pub(super) trait Wake {
    /// The triggers of `who` and how each stands at the moment `now`, in the order they were made.
    fn shown(&self, who: &AssistantId, now: i64) -> Vec<Wakes> {
        self.inspect(who, now)
    }
    /// Following a history link must never settle outstanding runs.
    fn inspect(&self, who: &AssistantId, now: i64) -> Vec<Wakes>;
    /// What `who` did: one row for each run or event that was left, newest first.
    fn journal(&self, who: &AssistantId, project: &ProjectId) -> crate::workspace::assistant_space::run_history::Journal;
    #[cfg_attr(not(test), expect(dead_code, reason = "Only tests read unscoped history, but Engine implements this method in every build"))]
    fn rows(&self, who: &AssistantId) -> Vec<Row>;
    /// The Project history has its own task rows and cannot show runs from other Projects.
    fn project_runs(&self, who: &AssistantId, project: &ProjectId, tasks: &[crate::assistant_tasks::record::Operation]) -> Vec<Row>;
    /// A person's press. What is refused comes back as it was said.
    fn act(&self, id: &TriggerId, what: Do, now: i64) -> Result<(), WakeFault>;
    /// Only the driver knows which offer this press actually created.
    fn request_run(&self, id: &TriggerId, what: Do, now: i64) -> Result<Option<u64>, WakeFault> {
        self.act(id, what, now).map(|_| None)
    }
    /// Read the original instructions on a copy or check-in request, never on a render.
    fn original(&self, _id: &TriggerId) -> Option<crate::assistant_triggers::record::Trigger> {
        None
    }
    /// Save a reviewed change without starting a trial or turning on the trigger.
    fn reschedule(&self, _rule: &crate::assistant_triggers::record::Trigger, _brief: Option<&str>, _when: &'static str, _now: i64) -> Result<(), WakeFault> {
        Err(WakeFault::Unsupported(tr!("This rule is unavailable. Reopen Background to refresh the list.")))
    }

    fn edit_watch(&self, _rule: &crate::assistant_triggers::record::Trigger, _brief: String, _when: String, _now: i64) -> Result<(), WakeFault> {
        Err(WakeFault::Unsupported(tr!("This rule is unavailable. Reopen Background to refresh the list.")))
    }

    /// The window verifies the same binding again while resolving the source of the new rule.
    fn make_bound(&self, who: &AssistantId, ask: Ask, _expected: &BindingId, now: i64) -> Result<TriggerId, WakeFault> {
        self.make(who, ask, now)
    }

    /// Adds the background work that `ask` says to `who`, SWITCHED OFF, and says which it is. What is refused comes back as it was said, and nothing is made then.
    fn make(&self, who: &AssistantId, ask: Ask, now: i64) -> Result<TriggerId, WakeFault> {
        let _ = (who, ask, now);
        Err(WakeFault::Unsupported(tr!("Background work cannot be added from this window")))
    }
    /// Takes the trigger away, as it stands now: what it ran stays in the history. What is refused comes back as it was said, and nothing is taken then.
    fn remove(&self, id: &TriggerId) -> Result<(), WakeFault> {
        let _ = id;
        Err(WakeFault::Unsupported(tr!("Background work cannot be removed from this window")))
    }
    /// What steps the triggers that are on while the window is open, where there is one: the card itself only asks, and a trigger that is on wakes only in a step of this.
    fn clock(&self) -> Option<Clock> {
        None
    }
}

/// How a line of the card is inked: the card turns it into a colour of the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Say {
    Plain,
    Quiet,
    Warn,
    Bad,
    Good,
}

/// Whether background work can be taken away now, from how it stands and how its latest run came to: only where it is off, paused or over, and no run of it goes or waits for a yes. What is on is
/// paused first, so that nothing is taken from under a run that is about to begin. The files may be newer than the card, so a press that is refused is said in words all the same.
pub(super) fn removable(said: Said, last_run: Option<Stage>) -> bool {
    matches!(said, Said::Off | Said::Done | Said::PausedByYou | Said::Paused(_)) && !last_run.is_some_and(Stage::is_open)
}

/// Where a run that waits for a yes waits, where one does: the preview stands over the Thread that made the work, and the person answers it there. Nothing is said of a run that is not waiting.
pub(super) fn waiting_hint(status: &Status) -> Option<String> {
    status.last_run.as_ref().filter(|run| run.stage == Stage::Waiting).map(|_| tr!("Its preview waits on the Thread that made it: say yes or no there").to_string())
}

/// What a refusal of a trigger says, in the window's words where it is a common one.
pub(super) fn wake_fault_words(fault: &WakeFault) -> String {
    match fault {
        WakeFault::NotTrialled => tr!("It was not tried as it is now: try it once, look at what it did, then turn it on").to_string(),
        WakeFault::Busy => tr!("A run of it is going or waits for your yes").to_string(),
        // The data layer says "delete some first", and the card has `Remove`. A book of runs that is full (`what` is not the triggers) is not mended by taking triggers away, so it keeps its own words.
        WakeFault::Full { what, .. } if what.starts_with("triggers") => tr!("There is as much background work as Cursio keeps: remove some first").to_string(),
        WakeFault::Stale { .. } => tr!("It was changed somewhere else meanwhile: the list is read again, look at it and try once more").to_string(),
        WakeFault::Unknown(_) => tr!("That one is not there any more: it may have been deleted").to_string(),
        other => sentence(&other.to_string()),
    }
}

/// What a pause is for, in the window's words.
pub(super) fn pause_words(why: Pause) -> String {
    match why {
        Pause::Manual => tr!("Paused by you").to_string(),
        Pause::Failures => tr!("Paused after three failed runs").to_string(),
        Pause::Scope => tr!("Paused: the assistant may not work here any more").to_string(),
        Pause::Changed => tr!("Paused: what it runs as has changed").to_string(),
        Pause::TooBroad => tr!("Paused: too many files to look at").to_string(),
    }
}

/// How a trigger stands, in a few words and one ink.
pub(super) fn said_words(said: Said) -> (String, Say) {
    match said {
        Said::Off => (tr!("Off").to_string(), Say::Quiet),
        Said::Done => (tr!("Over").to_string(), Say::Quiet),
        Said::PausedByYou => (tr!("Paused by you").to_string(), Say::Warn),
        Said::Paused(why) => (pause_words(why), Say::Warn),
        Said::WaitingForYou => (tr!("Waiting for you").to_string(), Say::Warn),
        Said::Running => (tr!("Running").to_string(), Say::Quiet),
        Said::Finished => (tr!("Finished").to_string(), Say::Good),
        Said::NoChange => (tr!("Nothing changed").to_string(), Say::Quiet),
        Said::Skipped(_) => (tr!("Left without a run").to_string(), Say::Quiet),
        Said::Asleep => (tr!("The Computer was asleep").to_string(), Say::Quiet),
        Said::Offline => (tr!("There was no network").to_string(), Say::Quiet),
        Said::TimedOut => (tr!("Took too long").to_string(), Say::Bad),
        Said::Failed => (tr!("Failed").to_string(), Say::Bad),
        Said::Stopped => (tr!("Stopped").to_string(), Say::Quiet),
        Said::Quiet => (tr!("On, and nothing has happened yet").to_string(), Say::Quiet),
    }
}

pub(super) fn precise_time(zone: &crate::zone::Zone, at: i64) -> String {
    review::with_seconds(&zone.show(at), zone.civil(at).second)
}

fn waits_words(waits: &Waits) -> String {
    match waits {
        Waits::Times { next, .. } if next.is_empty() => tr!("No moment is left").to_string(),
        Waits::Times { zone, own, next } => {
            let times = next.iter().map(|at| precise_time(zone, *at)).collect::<Vec<_>>().join("; ");
            if *own { tr_f!("Next: {times}", times = times) } else { tr_f!("Next, in the time zone of this Computer: {times}", times = times) }
        }
        Waits::Files { glob, every, debounce } => tr_f!(
            "Looks at the files {glob} about every {every} while Cursio is open, and counts a change once they stay as they are for {debounce}",
            glob = glob,
            every = crate::elapsed::span(*every),
            debounce = crate::elapsed::span(*debounce)
        ),
        Waits::News { event } => tr_f!("News on GitHub: {event}", event = event.word()),
        Waits::Unreadable(why) => sentence(why),
    }
}

/// What is looked at without a model, by a short name each.
fn check_name(check: Check) -> &'static str {
    match check {
        Check::Clock => tr!("the clock"),
        Check::Content => tr!("the content of the files"),
        Check::News => tr!("the news"),
        Check::Same => tr!("who it runs as"),
        Check::LastRun => tr!("the last run"),
        Check::Limits => tr!("the limits"),
    }
}

/// What of a trigger is not what it was turned on for, in the window's words.
fn differs_words(what: &str) -> String {
    match what {
        _ if what == Stand::COMPUTER => tr!("the Computer").to_string(),
        _ if what == Stand::ACCOUNT => tr!("the account the agent is signed in as").to_string(),
        _ if what == Stand::AGENT => tr!("the agent or the model that does the work").to_string(),
        _ if what == Stand::FOLDER => tr!("the Project's folder").to_string(),
        other => other.to_string(),
    }
}

/// What the line over the lines that add background work says: where the work is made. The folder that Cursio made for the assistant alone (`own`) is no Project that the person named, and its name on
/// the disk is the name the assistant had when it was made, which it may not have now: it is said for what it is, as the head of the card says it.
pub(super) fn add_words(own: bool, place: &str) -> String {
    if own {
        tr!("Add background work in its own folder. It is switched off until you turn it on").to_string()
    } else {
        tr_f!("Add background work in {project}. It is switched off until you turn it on", project = place)
    }
}

/// What stands where nothing can be added yet because the assistant has not talked in the place: the Project, or the folder of its own.
pub(super) fn first_talk_words(own: bool) -> &'static str {
    if own {
        tr!("Background work is made from the assistant's own Thread in its own folder, and it has none here yet: talk with it once first, and it can be added")
    } else {
        tr!("Background work is made from the assistant's own Thread in the Project, and it has none here yet: talk with it once first, and it can be added")
    }
}

/// What the last wake came to, in the history's words.
fn last_words(line: &Line) -> String {
    outcome_words(outcome_of(line.stage, line.skip))
}

/// The record's own line of why, where the last wake has one: what stands after the first colon of the words that the status made of it.
fn last_reason(line: &Line) -> Option<String> {
    use crate::assistant_triggers::{limits::Held, record::Skip};
    let (_, why) = line.words.split_once(": ")?;
    // A skip records what was true at that instant. The run's own entry shows whether it still needs approval.
    if line.skip == Some(Skip::Busy) && why == Held::WaitsForYes.words() {
        return None;
    }
    Some(sentence(why))
}

/// A manual pause includes its own stock explanation. Keep any more specific note.
fn pause_note(why: Pause, note: &str) -> Option<String> {
    let note = note.trim();
    (!note.is_empty() && !note.eq_ignore_ascii_case(why.words())).then(|| sentence(note))
}

/// What the card says of one trigger, line by line: the words and how they are inked. Nothing here asks a model, a clock of its own or the disk, so that what is shown is what a test pinned.
pub(super) fn lines_of(wake: &Wakes, now: i64) -> Vec<(String, Say)> {
    let status = &wake.status;
    let mut out: Vec<(String, Say)> = Vec::new();
    if wake.preview.is_ok() {
        out.push((tr_f!("Trigger: {schedule}", schedule = status.when.as_str()), Say::Plain));
    }
    let mut details = Vec::new();
    match &wake.preview {
        Err(fault) => out.push((wake_fault_words(fault), Say::Bad)),
        Ok(preview) => {
            if !matches!(preview.first, First::Paused(_) | First::Over) || !matches!(&preview.waits, Waits::Times { .. }) {
                out.push((waits_words(&preview.waits), Say::Plain));
            }
            details.push((tr!("Limits count runs and never money. What a run cost is only what the agent reported, and not reported is not none").to_string(), Say::Quiet));
            let usage = &preview.usage;
            out.push((
                tr_f!(
                    "Runs in the last day: {a} of {am} for this one, {b} of {bm} for the assistant, {c} of {cm} in all",
                    a = usage.trigger.today,
                    am = usage.trigger.per_day,
                    b = usage.assistant.today,
                    bm = usage.assistant.per_day,
                    c = usage.person.today,
                    cm = usage.person.per_day
                ),
                Say::Plain,
            ));
            out.push((
                tr_f!(
                    "Runs going now: {a} of {am} for this one, {b} of {bm} for the assistant, {c} of {cm} in all",
                    a = usage.trigger.going,
                    am = usage.trigger.at_once,
                    b = usage.assistant.going,
                    bm = usage.assistant.at_once,
                    c = usage.person.going,
                    cm = usage.person.at_once
                ),
                Say::Plain,
            ));


            match &preview.who {
                Who::Ready(stand) => {
                    let agent = match &stand.model {
                        Some(model) => format!("{} \u{b7} {model}", agent_name(&stand.agent)),
                        None => agent_name(&stand.agent),
                    };
                    let computer = if stand.host.is_empty() { tr!("on this Computer").to_string() } else { tr_f!("on {host}", host = stand.host) };
                    details.push((
                        if stand.account.is_empty() {
                            tr_f!("Runs as {agent} {computer}, in {folder}", agent = agent, computer = computer, folder = stand.folder)
                        } else {
                            tr_f!("Runs as {agent}, account {account}, {computer}, in {folder}", agent = agent, account = stand.account, computer = computer, folder = stand.folder)
                        },
                        Say::Quiet,
                    ));
                }
                Who::Cannot(barred) => details.push((tr_f!("It cannot run now: {why}", why = barred.words()), Say::Warn)),
            }
            if let Some(what) = preview.differs {
                details.push((tr_f!("What it was turned on for has changed: {what}", what = differs_words(what)), Say::Warn));
            }
            details.push((
                match preview.access {
                    Access::Read => tr!("It only reads: it changes no file").to_string(),
                    Access::Edit => tr!("It may change files, in a Worktree of its own and never in the Project's folder").to_string(),
                },
                Say::Quiet,
            ));
            details.push((
                match preview.first {
                    First::Trial => tr!("Nothing runs by itself until you have tried it once and turned it on").to_string(),
                    First::SwitchOn => tr!("Tried as it is. Nothing runs by itself until you turn it on").to_string(),
                    First::Running => tr!("It is on: it runs by itself only for an event that passed every check").to_string(),
                    First::Paused(_) => tr!("Nothing runs by itself while it is paused").to_string(),
                    First::Over => tr!("It is over: nothing runs").to_string(),
                },
                Say::Plain,
            ));
            let checks = preview.checks.iter().map(|check| check_name(*check)).collect::<Vec<_>>().join(", ");
            details.push((tr_f!("Looked at without a model: {checks}. Only an event that passes all of them may ask one", checks = checks), Say::Quiet));
            match &preview.charge.by_hand {
                Ok(()) if pending_run(status.last_run.as_ref()) => {}
                Ok(()) => details.push((tr!("A run you ask for may start now, and may cost a request").to_string(), Say::Quiet)),
                Err(stop) if same_block(&preview.who, stop) => {}
                Err(stop) => out.push((tr_f!("A run you ask for cannot start now: {why}", why = stop.words()), Say::Warn)),
            }
        }
    }
    if let Some((why, note)) = &status.paused {
        out.push((pause_words(*why), Say::Warn));
        if let Some(extra) = pause_note(*why, note) {
            out.push((extra, Say::Quiet));
        }
    } else if status.failures > 0 {
        out.push((
            tr_f!("Failed runs in a row: {n} of {most}. At {most} it pauses by itself", n = status.failures, most = status.guard_after),
            Say::Warn,
        ));
    }
    if let Some(last) = &status.last {
        let when = crate::elapsed::ago((now - last.at).max(0));
        out.push((tr_f!("Last: {what}, {when}", what = last_words(last), when = when), Say::Plain));
        if let Some(why) = last_reason(last) {
            out.push((why, Say::Quiet));
        }
    }
    if let Some(hint) = waiting_hint(status) {
        out.push((hint, Say::Quiet));
    }
    if let Some(run) = previous_run(status.last.as_ref(), status.last_run.as_ref()) {
        let when = crate::elapsed::ago(now.saturating_sub(run.at).max(0));
        out.push((tr_f!("Last run: {what}, {when}", what = last_words(run), when = when), Say::Plain));
        if let Some(why) = last_reason(run) {
            out.push((why, Say::Quiet));
        }
    }
    if status.counts.skipped > 0 {
        out.push((tr_n!(status.counts.skipped, "{n} event was left without a run", "{n} events were left without a run"), Say::Quiet));
    }
    if status.counts.repeats > 0 {
        out.push((tr_n!(status.counts.repeats, "The same event came {n} more time and was left alone", "The same event came {n} more times and was left alone"), Say::Quiet));
    }
    out.extend(missed_notice(status));
    out.extend(details);
    // What the runs cost: none asked of a model is a certain nothing, and a run whose cost nobody said is not that.
    let spent = &status.cost;
    let total = spent.reported + spent.unreported;
    if status.counts.invoked == 0 && total == 0 {
        out.push((tr!("No request has been made yet, so nothing has been spent").to_string(), Say::Quiet));
    } else if spent.reported == 0 {
        out.push((tr!("The agent did not report what the runs cost, and that is not the same as nothing").to_string(), Say::Quiet));
    } else {
        let tokens = spent.tokens.map(|tokens| crate::diff::thousands(tokens as usize));
        let said = match (tokens, spent.micro_usd) {
            (Some(tokens), Some(micro)) => tr_f!("Reported for {runs} of {all} runs: {tokens} tokens, cost {cost}", runs = spent.reported, all = total, tokens = tokens, cost = dollars(micro)),
            (Some(tokens), None) => tr_f!("Reported for {runs} of {all} runs: {tokens} tokens; the cost was not reported", runs = spent.reported, all = total, tokens = tokens),
            (None, Some(micro)) => tr_f!("Reported for {runs} of {all} runs: cost {cost}", runs = spent.reported, all = total, cost = dollars(micro)),
            (None, None) => tr!("The agent did not report what the runs cost, and that is not the same as nothing").to_string(),
        };
        out.push((said, Say::Quiet));
        if spent.unreported > 0 {
            out.push((
                tr_n!(
                    spent.unreported,
                    "{n} run did not report its cost, and that is not the same as nothing",
                    "{n} runs did not report their cost, and that is not the same as nothing"
                ),
                Say::Quiet,
            ));
        }
    }
    out
}

/// A skipped event must not displace a real run, even while approval is pending.
fn recent_activity<'a>(event: Option<&'a Line>, run: Option<&'a Line>) -> Option<&'a Line> {
    run.or(event)
}

/// The same door can prevent both scheduled and manual work. Only a separate reason needs a second warning.
fn same_block(who: &Who, stop: &RunStop) -> bool {
    matches!((who, stop), (Who::Cannot(first), RunStop::Cannot(second)) if first == second)
}

fn missed_notice(status: &Status) -> Option<(String, Say)> {
    let missed = status.missed.as_ref()?;
    Some((
        tr_n!(
            missed.count,
            "{n} scheduled run was missed",
            "{n} scheduled runs were missed"
        ),
        Say::Warn,
    ))
}

fn preview_next(waits: &Waits, now: i64) -> Option<i64> {
    let Waits::Times { next, .. } = waits else { return None };
    next.iter().copied().find(|at| *at > now)
}

fn summary_of(wake: &Wakes, now: i64, acts: &[Do]) -> Vec<(String, Say)> {
    let status = &wake.status;
    let mut rows = Vec::new();
    if let Ok(preview) = &wake.preview {
        let cadence = if status.when == WHEN_FOUR_HOURS { tr!("Every 4 hours") } else { status.when.as_str() };
        let schedule = match (&status.next, &preview.waits) {
            (crate::assistant_triggers::status::Next::At(at), Waits::Times { zone, .. }) => {
                if *at <= now && let Some(next) = preview_next(&preview.waits, now) {
                    tr_f!("{schedule} · Due: {due} · Next: {next}", schedule = cadence, due = precise_time(zone, *at), next = precise_time(zone, next))
                } else {
                    tr_f!("{schedule} · Next: {next}", schedule = cadence, next = precise_time(zone, *at))
                }
            }
            (crate::assistant_triggers::status::Next::Off, Waits::Times { .. }) => cadence.to_string(),
            (_, Waits::Files { .. }) => status.when.clone(),
            (_, other) => waits_words(other),
        };
        rows.push((schedule, Say::Plain));
        rows.push((preview.folder.clone(), Say::Quiet));
        if matches!(&preview.waits, Waits::Files { .. }) && status.looked.looks > 0 {
            rows.push((tr_f!("File checks this session · {quiet} of {total} skipped without a request",
                quiet = status.looked.quiet, total = status.looked.looks), Say::Quiet));
        }
        if matches!(&preview.who, Who::Cannot(crate::assistant_triggers::door::Barred::Changed(_))) && preview.made_in.binding.is_some() {
            rows.push((tr!("If the original Thread ended, copy to draft in the same Project. Review the draft, then remove the old rule before adding its replacement.").to_string(), Say::Warn));
        }
        if let Who::Cannot(reason) = &preview.who {
            rows.push((tr_f!("It cannot run now: {why}", why = reason.words()), Say::Warn));
        }
        if let Some(change) = preview.differs {
            if let Who::Ready(stand) = &preview.who {
                rows.push((tr_f!("Current settings · {agent} · {host} · {account} · {folder}",
                    agent = stand.model.as_ref().map_or_else(|| agent_name(&stand.agent), |model| format!("{} · {model}", agent_name(&stand.agent))),
                    host = if stand.host.is_empty() { tr!("on this Computer") } else { stand.host.as_str() },
                    account = stand.account, folder = stand.folder), Say::Plain));
            }
            rows.push((tr_f!("What it was turned on for has changed: {what}", what = differs_words(change)), Say::Warn));
        }
        if let Err(stop) = &preview.charge.by_hand
            && !same_block(&preview.who, stop)
        {
            rows.push((tr_f!("A run you ask for cannot start now: {why}", why = stop.words()), Say::Warn));
        }
        if acts.iter().any(|act| matches!(act, Do::Try | Do::Check | Do::TurnOn | Do::Resume)) {
            let access = match preview.access {
                Access::Read => tr!("Read only · Requests may cost money"),
                Access::Edit => tr!("May edit its own Worktree · Requests may cost money"),
            };
            rows.push((access.to_string(), Say::Quiet));
        }
    } else if let Err(fault) = &wake.preview {
        rows.push((wake_fault_words(fault), Say::Bad));
    }
    if let Some((notice, tone)) = missed_notice(status) {
        let detail = match (&status.missed, &wake.preview) {
            (Some(missed), Ok(Preview { waits: Waits::Times { zone, .. }, .. })) => {
                tr_f!("{notice} · Last due: {due}", notice = notice, due = precise_time(zone, missed.to))
            }
            _ => notice,
        };
        rows.push((detail, tone));
    }
    if let Some((due, count)) = status.counts.held && let Some(latest) = &status.last {
        let reason = last_words(latest);
        let notice = match wake.preview.as_ref().map(|preview| &preview.waits) {
            Ok(Waits::Times { zone, .. }) => {
                tr_f!("Skipped: {count} · Last due: {due} · {reason}", count = count, due = precise_time(zone, due), reason = reason)
            }
            _ => tr_f!("Skipped: {count} · {reason}", count = count, reason = reason),
        };
        rows.push((notice, Say::Warn));
    }
    if let Some((why, note)) = &status.paused {
        if *why != Pause::Manual {
            rows.push((pause_words(*why), Say::Warn));
        }
        if let Some(reason) = pause_note(*why, note) {
            rows.push((reason, Say::Warn));
        }
    }
    // A file check can fail or wait behind an open run. Keep the run and its
    // approval visible, but do not let an older success hide the newer event.
    if status.counts.held.is_none() && status.missed.is_none()
        && let (Some(event), Some(run)) = (&status.last, &status.last_run)
        && event.n > run.n && event.stage == Stage::Skipped
    {
        let when = crate::elapsed::ago(now.saturating_sub(event.at).max(0));
        rows.push((tr_f!("Latest event: {what}, {when}", what = last_words(event), when = when), Say::Warn));
        if let Some(reason) = last_reason(event) {
            rows.push((reason, Say::Quiet));
        }
    }
    if let Some(run) = recent_activity(status.last.as_ref(), status.last_run.as_ref()) {
        let when = crate::elapsed::ago(now.saturating_sub(run.at).max(0));
        let outcome = match run.stage {
            Stage::Waiting => tr!("Awaiting approval").to_string(),
            Stage::Skipped => tr!("Skipped").to_string(),
            _ => last_words(run),
        };
        rows.push((tr_f!("Last: {what}, {when}", what = outcome, when = when), Say::Quiet));
        if !run.stage.is_open() && let Some(reason) = last_reason(run) {
            rows.push((reason, Say::Quiet));
        }
    } else {
        rows.push((tr!("No runs yet").to_string(), Say::Quiet));
    }
    if waiting_operation(status).is_none() && let Some(hint) = waiting_hint(status) {
        rows.push((hint, Say::Warn));
    }
    rows
}

fn waiting_operation(status: &Status) -> Option<String> {
    let run = status.last_run.as_ref()?;
    if run.stage != Stage::Waiting {
        return None;
    }
    run.task.as_ref().map(ToString::to_string)
}

fn pending_run(last: Option<&Line>) -> bool {
    last.is_some_and(|run| run.stage.is_open())
}

fn previous_run<'a>(event: Option<&Line>, run: Option<&'a Line>) -> Option<&'a Line> {
    run.filter(|line| event.is_none_or(|latest| latest.n != line.n))
}

/// What can be asked of one trigger now: only what its state allows and what may start. Turning on, pausing and resuming start nothing, so they do not wait for the limits; a run by hand does, and
/// is not offered where it is held, for the line above says why.
pub(super) fn acts_of(wake: &Wakes) -> Vec<Do> {
    let Ok(preview) = &wake.preview else {
        use crate::assistant_triggers::status::Next;
        return if matches!(wake.status.next, Next::At(_) | Next::Files { .. } | Next::News) {
            vec![Do::Pause]
        } else {
            Vec::new()
        };
    };
    let able = matches!(preview.who, Who::Ready(_));
    if preview.differs.is_some() && preview.first == First::Running {
        return vec![Do::Pause];
    }
    // A real running Thread proves that the trial started. Changing the schedule
    // must not start another run or approve a pending offer.
    let last = wake.status.last_run.as_ref();
    if able && last.is_some_and(|line| line.stage == Stage::Running && line.native.is_some()) {
        match preview.first {
            First::SwitchOn => return vec![Do::TurnOn],
            First::Paused(Pause::Manual) if preview.differs.is_none() => return vec![Do::Resume],
            _ => {}
        }
    }
    let open = pending_run(last) || matches!(wake.status.said, Said::Running | Said::WaitingForYou);
    if preview.differs.is_some() && preview.first == First::SwitchOn {
        return if able && !open && preview.charge.by_hand.is_ok() { vec![Do::Try] } else { Vec::new() };
    }
    let missed = wake.status.missed.is_some() || wake.status.counts.held.is_some();
    let check = recovery::needs_check(last.map(|run| run.stage), missed);
    available(preview.first, able, open, preview.charge.by_hand.is_ok(), check, wake.status.failures)
}

impl Do {
    fn words(self) -> &'static str {
        match self {
            Do::Try => tr!("Try once"),
            Do::TurnOn => tr!("Turn on"),
            Do::Pause => tr!("Pause"),
            Do::Resume => tr!("Resume"),
            Do::Check => tr!("Check once now"),
        }
    }

    /// The name that a script finds the button by.
    fn key(self) -> &'static str {
        match self {
            Do::Try => "try",
            Do::TurnOn => "on",
            Do::Pause => "pause",
            Do::Resume => "resume",
            Do::Check => "check",
        }
    }
}

impl Workspace {
    fn notes_review_request(&mut self, id: &TriggerId, receipt: u64, op: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.delegate.forget();
        self.notes_reload();
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let request = card.wakes.iter().find(|item| &item.status.id == id)
            .filter(|item| review::same_run(Some(receipt), item.status.last_run.as_ref().map(|run| run.n)))
            .filter(|item| review::matches_request(&card.id, &item.status.assistant, waiting_operation(&item.status).as_deref(), op));
        if let Some(item) = request
            && let Some(rule) = self.assistants.notes.wake.original(id)
            && rule.assistant == card.id && rule.revision == item.status.revision
            && super::assistant_space::source_is_current(&card.base, &card.id, &rule.project, &rule.source)
            && let Some(pane) = self.delegate_parent_of(&rule.source, cx)
            && let Some(offer) = self.delegation_of(pane, cx).offers.iter().find(|offer| offer.op == op)
            && let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone())
        {
            self.set_notes_aside(cx);
            self.reveal(pane, window, cx);
            chat.update(cx, |chat, cx| chat.review_operation(offer, cx));
            self.focus_current(window, cx);
        } else if let Some(card) = self.assistants.notes.card.as_mut() {
            card.fault = Some(tr!("Request unavailable. Check the latest run and reopen the original Thread.").to_string());
        }
        cx.notify();
    }

    /// A press on an action: it is asked of `Wake`, and everything is read again after it, whatever came of it. What was refused is in the card, in words.
    pub(super) fn notes_wake_do(&mut self, id: TriggerId, what: Do, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(owner) = self.assistants.notes.card.as_ref().map(|card| card.id.clone()) {
            self.wake_look(&owner);
        }
        let wake = self.assistants.notes.wake.clone();
        let made = if matches!(what, Do::Try | Do::Check) {
            wake.request_run(&id, what, self.notes_now())
        } else {
            wake.act(&id, what, self.notes_now()).map(|_| None)
        };
        // A try is offered as a task that waits for a yes: the Thread that made the trigger is to show it at once, not at the next second.
        self.delegate.forget();
        self.notes_reload();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.fault = made.as_ref().err().map(wake_fault_words);
        }
        if let Ok(Some(receipt)) = made.as_ref()
            && let Some(op) = self.assistants.notes.card.as_ref()
                .and_then(|card| card.wakes.iter().find(|item| item.status.id == id))
                .filter(|item| review::same_run(Some(*receipt), item.status.last_run.as_ref().map(|run| run.n)))
                .and_then(|item| waiting_operation(&item.status))
        {
            self.notes_review_request(&id, *receipt, &op, window, cx);
        }
        // A trigger that is on wakes only while the window steps it (`delegate/wake.rs`): turning it on, or putting it back, starts that where it is not running.
        if made.is_ok() && matches!(what, Do::TurnOn | Do::Resume) {
            // Take the baseline now, even when another assistant already started the clock.
            self.step_triggers(window, cx);
            self.keep_triggers_stepped(window, cx);
        }
        cx.notify();
    }

    /// Recheck the stored rule even after the person confirms the displayed revision.
    pub(super) fn notes_wake_remove(&mut self, id: TriggerId, cx: &mut Context<Self>) {
        let wake = self.assistants.notes.wake.clone();
        let current = self.assistants.notes.card.as_ref().and_then(|card| card.wakes.iter()
            .find(|item| item.status.id == id && item.status.assistant == card.id));
        if !current.is_some_and(|item| wake.original(&id).is_some_and(|rule|
            rule.assistant == item.status.assistant && rule.revision == item.status.revision))
        {
            self.notes_reload();
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.fault = Some(tr!("The rule or its permissions changed. Review it again.").to_string());
            }
            cx.notify();
            return;
        }
        let made = wake.remove(&id);
        self.notes_reload();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.fault = made.err().map(|fault| wake_fault_words(&fault));
        }
        cx.notify();
    }

    /// An expanded rule belongs to the selected assistant, Project and original Thread.
    fn notes_change_interval(&mut self, rule: &crate::assistant_triggers::record::Trigger, when: &'static str, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(owner) = card.whose_lines() else { return };
        if owner.assistant != rule.assistant || owner.project != rule.project
            || Some(&owner.binding) != rule.source.binding.as_ref()
            || card.expanded_wake.as_ref() != Some(&rule.id)
            || whose_of(&self.assistants.store.read(), &card.id, Some(&rule.project)).as_ref() != Some(&owner)
        {
            self.notes_reload();
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.fault = Some(tr!("The original Thread ended. Review the task in the current Thread before adding it.").to_string());
            }
            cx.notify();
            return;
        }
        let replacement = check_in_tasks().contains(&rule.brief.trim()).then(|| tr!(INSPECT));
        let result = self.assistants.notes.wake.reschedule(rule, replacement, when, self.notes_now());
        self.notes_reload();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.fault = result.err().map(|error| wake_fault_words(&error));
            if card.fault.is_none() {
                self.say_plain_here(tr!("Timing changed. Try it once before turning it on.").to_string(), cx);
            }
        }
        cx.notify();
    }

    /// A trigger and the actions available in its current state.
    fn notes_wake_block(&self, wake: &Wakes, at: usize, moment: i64, expanded: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ink = |say: Say| match say {
            Say::Plain => theme.text,
            Say::Quiet => theme.text_dim,
            Say::Warn => theme.warn,
            Say::Bad => theme.danger,
            Say::Good => theme.ok,
        };
        let (word, say) = match &wake.preview {
            Ok(preview) if matches!(preview.first, First::Paused(_)) => (tr!("Paused").to_string(), Say::Warn),
            Ok(preview) if preview.first == First::Running => (tr!("On").to_string(), Say::Good),
            _ => said_words(wake.status.said),
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(wake.status.name.clone())))
            .child(div().flex_none().text_size(px(11.5)).text_color(ink(say)).child(SharedString::from(word)));
        let actions = acts_of(wake);
        let summary = summary_of(wake, moment, &actions);
        let id = wake.status.id.clone();
        let label = if expanded { tr!("Show less") } else { tr!("Details") };
        let details = self.notes_button(format!("assistant-notes-wake-details-{at}"), label, widgets::Kind::Quiet, cx, move |this, _, cx| {
            if let Some(card) = this.assistants.notes.card.as_mut() {
                card.expanded_wake = (card.expanded_wake.as_ref() != Some(&id)).then(|| id.clone());
                card.inspected_rule = card.expanded_wake.as_ref().and_then(|id| this.assistants.notes.wake.original(id));
                cx.notify();
            }
        });
        // A pause can move Remove under the pointer. Replace all row
        // controls with a choice bound to one rule, never to its position.
        let key = (wake.status.id.clone(), wake.status.revision);
        let confirming = self.assistants.notes.card.as_ref().and_then(|card| card.removing_wake.as_ref()) == Some(&key);
        let can_remove = removable(wake.status.said, wake.status.last_run.as_ref().map(|line| line.stage));
        let removing = can_remove.then(|| {
            let rule = key.clone();
            self.notes_button(format!("assistant-notes-wake-remove-{at}"), tr!("Remove"), widgets::Kind::Quiet, cx, move |this, _, cx| {
                if let Some(card) = this.assistants.notes.card.as_mut()
                    && card.wakes.iter().any(|w| w.status.id == rule.0 && w.status.revision == rule.1) {
                    card.removing_wake = Some(rule.clone());
                    cx.notify();
                }
            })
        });
        let copy_id = wake.status.id.clone();
        let copy_revision = wake.status.revision;
        let copy = self.notes_button(format!("assistant-notes-wake-copy-{at}"), tr!("Copy to draft"), widgets::Kind::Quiet, cx, move |this, window, cx| {
            this.notes_copy_rule(&copy_id, copy_revision, window, cx);
        });
        let review = wake.status.last_run.as_ref().map(|run| run.n).zip(waiting_operation(&wake.status)).map(|(receipt, op)| {
            let id = wake.status.id.clone();
            self.notes_button(format!("assistant-notes-wake-review-{at}"), tr!("Review request"), widgets::Kind::Primary, cx, move |this, window, cx| {
                this.notes_review_request(&id, receipt, &op, window, cx);
            })
        });
        let changed = wake.preview.as_ref().is_ok_and(|preview| preview.differs.is_some() || preview.first == First::Paused(Pause::Changed));
        let controls = actions
            .into_iter()
            .map(|what| {
                let id = wake.status.id.clone();
                let kind = if what == Do::Try || what == Do::TurnOn { widgets::Kind::Primary } else { widgets::Kind::Secondary };
                if what == Do::Resume && changed && !expanded {
                    return self.notes_button(format!("assistant-notes-wake-inspect-{at}"), tr!("Review changes"), kind, cx, move |this, _, cx| {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.expanded_wake = Some(id.clone());
                            card.inspected_rule = this.assistants.notes.wake.original(&id);
                            cx.notify();
                        }
                    });
                }
                let revision = wake.status.revision;
                let seen = wake.status.last_run.as_ref().map(|run| run.n);
                let missed = wake.status.missed.clone();
                let held = wake.status.counts.held;
                let identity = wake.preview.as_ref().ok().map(|preview| preview.who.clone());
                let label = if changed && what == Do::Resume { tr!("Resume with changes") } else { what.words() };
                self.notes_button(format!("assistant-notes-wake-{at}-{}", what.key()), label, kind, cx, move |this, window, cx| {
                    this.notes_reload();
                    let current = this.assistants.notes.card.as_ref().and_then(|card| card.wakes.iter()
                        .find(|item| item.status.id == id && item.status.assistant == card.id));
                    if !current.is_some_and(|item| item.status.revision == revision
                        && review::same_run(seen, item.status.last_run.as_ref().map(|run| run.n))
                        && item.status.missed == missed && item.status.counts.held == held
                        && item.preview.as_ref().ok().map(|preview| &preview.who) == identity.as_ref()
                        && acts_of(item).contains(&what))
                    {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.fault = Some(tr!("The rule or its permissions changed. Review it again.").to_string());
                        }
                        cx.notify();
                        return;
                    }
                    this.notes_wake_do(id.clone(), what, window, cx)
                })
            });
        let acts: Vec<gpui_kit::AnyElement> = if confirming && can_remove {
            let keep = self.notes_button(format!("assistant-notes-wake-keep-{at}"), tr!("Keep"), widgets::Kind::Quiet, cx, |this, _, cx| {
                if let Some(card) = this.assistants.notes.card.as_mut() {
                    card.removing_wake = None;
                    cx.notify();
                }
            });
            let yes = self.notes_button(format!("assistant-notes-wake-confirm-{at}"), tr!("Remove this Automation"), widgets::Kind::Primary, cx, move |this, _, cx| {
                let Some(card) = this.assistants.notes.card.as_mut() else { return };
                if card.removing_wake.as_ref() != Some(&key) { return }
                card.removing_wake = None;
                this.notes_wake_remove(key.0.clone(), cx);
            });
            vec![keep, yes]
        } else {
            review.into_iter().chain(controls).chain([details, copy]).chain(removing).collect()
        };
        let buttons = div().flex().flex_wrap().items_center().gap(px(design::XS)).children(acts);
        let inspected = self.assistants.notes.card.as_ref().and_then(|card| card.inspected_rule.as_ref())
            .filter(|rule| expanded && rule.id == wake.status.id && rule.assistant == wake.status.assistant && rule.revision == wake.status.revision);
        let instructions = inspected.map(|rule| Self::notes_line(gates::split(&rule.brief).map_or(rule.brief.as_str(), |(_, body)| body).into(), theme.text));
        let gate = inspected.and_then(|rule| gates::summary(rule, moment)).map(|text| Self::notes_line(text, theme.text_dim));
        let change = inspected.filter(|rule| {
            rule.access == Access::Read && rule.tz.is_none()
                && matches!(wake.status.said, Said::Off | Said::PausedByYou)
                && self.assistants.notes.card.as_ref().and_then(|card| card.whose_lines())
                    .is_some_and(|owner| owner.project == rule.project && Some(&owner.binding) == rule.source.binding.as_ref())
                && (check_in_tasks().contains(&rule.brief.trim()) || inspect_tasks().contains(&rule.brief.trim()))
        }).map(|rule| {
            let options = [
                ("hour", tr!("Hourly"), WHEN_HOURLY),
                ("4h", tr!("Every 4 hours"), WHEN_FOUR_HOURS),
                ("daily", tr!("Daily"), crate::assistant_triggers::event::WHEN_DAILY),
                ("files", tr!("On file change"), WHEN_FILES),
            ].into_iter().filter_map(|(key, label, when)| {
                if rule.when == when { return None }
                let saved = (*rule).clone();
                Some(self.notes_button(format!("assistant-notes-interval-{at}-{key}"), label, widgets::Kind::Quiet, cx,
                    move |this, _, cx| this.notes_change_interval(&saved, when, cx)))
            }).collect::<Vec<_>>();
            let replacement = check_in_tasks().contains(&rule.brief.trim()).then(|| {
                Self::notes_line(tr_f!("The four-hour task will be replaced with: {task}", task = tr!(INSPECT)), theme.text)
            });
            let hint = tr!("Change timing · After saving, run a trial before turning it back on. Only changes in src/** count.");
            div().flex().flex_col().children(replacement).child(Self::notes_line(hint.to_string(), theme.text_dim))
                .child(div().flex().flex_wrap().gap(px(design::XS)).children(options))
        });
        let lines = expanded.then(|| lines_of(wake, moment)).into_iter().flatten()
            .filter(|line| !summary.contains(line))
            .map(|(words, say)| Self::notes_line(words, ink(say)));
        let block = div()
            .id(SharedString::from(format!("assistant-notes-wake-{at}")))
            .w_full()
            .flex()
            .flex_col()
            .gap(px(design::XS))
            .px(px(design::SM))
            .py(px(design::SM))
            .bg(design::wash(&theme))
            .shaped(design::Form::Control)
            .child(head)
            .child(buttons)
            .children(summary.iter().map(|(words, say)| Self::notes_line(words.clone(), ink(*say))))
            .children(instructions)
            .children(gate)
            .children(change)
            .children(lines);
        probe::named(block, move || format!("assistant-notes-wake-{at}")).into_any_element()
    }

    // Read only on a press. Titles are shortened and two Projects can have the same title.
    // Include paused and inactive rules even if the original Thread has since closed.
    fn notes_existing_check_in(&self, who: &AssistantId, project: &ProjectId, cadence: &str, tasks: &[&str]) -> Option<TriggerId> {
        let wake = &self.assistants.notes.wake;
        wake.inspect(who, self.notes_now()).into_iter()
            .filter(|item| item.status.when == cadence && item.status.said != Said::Done)
            .find_map(|item| {
                let rule = wake.original(&item.status.id)?;
                (&rule.assistant == who && &rule.project == project && rule.access == Access::Read
                    && editor::same_check_in(&rule.when, &rule.brief, cadence, tasks)).then_some(rule.id)
            })
    }

    fn notes_review_existing(&mut self, id: TriggerId, cx: &mut Context<Self>) {
        self.notes_reload();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.inspected_rule = self.assistants.notes.wake.original(&id);
            card.expanded_wake = Some(id);
            card.fault = Some(tr!("This Project already has this check-in. Review its status above. Your draft is still here.").to_string());
        }
        cx.notify();
    }

    fn notes_check_in(&mut self, cadence: &'static str, sweep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Making::Ready(project) = card.making() else { return };
        let (task, tasks) = if sweep { (tr!(SWEEP), sweep_tasks()) } else if cadence == WHEN_FOUR_HOURS { (tr!(CHECK_IN), check_in_tasks()) } else { (tr!(INSPECT), inspect_tasks()) };
        if self.gate(card).is_some() {
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.fault = Some(tr!("Turn off the Watch Gate before choosing a check-in.").into());
            }
            cx.notify();
            return;
        }
        let existing = self.notes_existing_check_in(&card.id, &project, cadence, &tasks);
        let schedule = card.when.read(cx).text();
        let instructions = card.what.read(cx).text();
        let choice = editor::choose_preset(schedule, instructions, cadence, task, existing, [
            (WHEN_FOUR_HOURS, check_in_tasks()), (WHEN_FILES, inspect_tasks()), (WHEN_FOUR_HOURS, sweep_tasks()),
        ]);
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        match choice {
            editor::CheckIn::Existing(id) => return self.notes_review_existing(id, cx),
            editor::CheckIn::Keep => {
                card.fault = Some(tr!("Finish your draft or clear both fields before choosing a check-in.").to_string());
            }
            editor::CheckIn::Fill | editor::CheckIn::Review => {
                card.fault = None;
                self.assistants.notes.unsent.selected = (cadence == WHEN_FOUR_HOURS).then(|| card.whose_lines()).flatten();
                if matches!(choice, editor::CheckIn::Fill) {
                    card.when.update(cx, |field, cx| field.preset(cadence, window, cx));
                    card.what.update(cx, |field, cx| field.preset(task, window, cx));
                }
                let focus = card.what.read(cx).focus.clone();
                window.focus(&focus, cx);
            }
        }
        cx.notify();
    }

    /// Add saves an inactive rule, even before the first conversation. A refusal keeps
    /// what was typed and says why in the card. What is made is listed at once, with the press that tries it: nothing is run, said yes to or turned on by this one.
    pub(super) fn notes_make_wake(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Making::Ready(project) = card.making() else { return };
        let (who, lines) = (card.id.clone(), (card.when.clone(), card.what.clone()));
        let (when, brief) = (lines.0.read(cx).text().trim().to_string(), lines.1.read(cx).text().trim().to_string());
        if when.is_empty() || brief.is_empty() {
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.fault = Some(tr!("Say when it should wake and what it should do").to_string());
            }
            cx.notify();
            return;
        }
        let wake = self.assistants.notes.wake.clone();
        let Some(owner) = card.whose_lines() else { return };
        let current = self.assistants.store.read();
        if whose_of(&current, &who, Some(&project)).as_ref() != Some(&owner) {
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.fault = Some(tr!("The original Thread ended. Review the task in the current Thread before adding it.").to_string());
            }
            cx.notify();
            return;
        }
        let Ok(brief) = self.gate_brief(card, cx).and_then(|b| gates::validate(&when, &b).map(|_| b)) else {
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.fault = Some(tr!("Choose a repeating time and check the watch target and task.").into());
            }
            cx.notify();
            return;
        };
        // make_bound still checks exact duplicates under the backend lock.
        if let Some(tasks) = [check_in_tasks(), inspect_tasks(), sweep_tasks()].into_iter().find(|tasks| tasks.contains(&brief.as_str()))
            && let Some(id) = self.notes_existing_check_in(&who, &project, &when, &tasks)
        {
            self.notes_review_existing(id, cx);
            return;
        }
        let check_in = self.gate(card).is_none() && self.assistants.notes.unsent.selected.as_ref() == Some(&owner)
            && lines.0.read(cx).text() == WHEN_FOUR_HOURS && (check_in_tasks().contains(&lines.1.read(cx).text()) || sweep_tasks().contains(&lines.1.read(cx).text()));
        let made = wake.make_bound(&who, Ask { project, when, brief, check_in }, &owner.binding, self.notes_now());
        if made.is_ok() {
            self.notes_reload();
        }
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.fault = made.as_ref().err().map(wake_fault_words);
        }
        if let Ok(id) = made {
            self.choose_gate(None, window, cx);
            self.assistants.notes.unsent.selected = None;
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.inspected_rule = self.assistants.notes.wake.original(&id);
                card.expanded_wake = Some(id);
            }
            for line in [&lines.0, &lines.1] {
                line.update(cx, |field, cx| field.clear(window, cx));
            }
            self.say_plain_here(tr!("Added, and switched off. Try it once, look at what it did, then turn it on").to_string(), cx);
        }
        cx.notify();
    }

    /// What stands in the two lines is put aside for whose it is, to be in them again when the card is next opened for the same assistant and the same binding. It is for the ways that the card gives
    /// way without being sent away: a Thread is gone to, or the card is opened over again. The card itself is not touched, and what a person ended (`leave_assistant_notes`) is never put aside.
    pub(super) fn notes_set_lines_aside(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(whose) = card.whose_lines() else { return };
        let (when, what) = (card.when.read(cx).text().to_string(), card.what.read(cx).text().to_string());
        self.assistants.notes.unsent.set_aside(whose, &when, &what);
    }

    /// What was put aside for whose the lines are now is put in them, and they are emptied where nothing was: what stands in them is only ever what was typed for the Project they show. It is what a card
    /// that was just made is given, for the assistant and the binding that it shows.
    pub(super) fn notes_put_lines_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let (when, what, whose) = (card.when.clone(), card.what.clone(), card.whose_lines());
        match whose.and_then(|whose| self.assistants.notes.unsent.take(&whose)) {
            Some((first, second)) => {
                when.update(cx, |field, cx| field.preset(&first, window, cx));
                what.update(cx, |field, cx| field.preset(&second, window, cx));
            }
            None => {
                for line in [&when, &what] {
                    line.update(cx, |field, cx| field.clear(window, cx));
                }
            }
        }
    }

    /// Another Project is shown (`before` is whose the lines were until now): what was typed is put aside for the Project that it was typed for, and the lines hold what was put aside for the one that
    /// is shown now. Nothing that was typed for one Project can be added in another.
    pub(super) fn notes_follow_lines(&mut self, before: Option<Whose>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        if card.whose_lines() == before {
            return;
        }
        let (when, what) = (card.when.read(cx).text().to_string(), card.what.read(cx).text().to_string());
        if let Some(before) = before {
            self.assistants.notes.unsent.set_aside(before, &when, &what);
        }
        self.notes_put_lines_back(window, cx);
    }

    fn notes_copy_rule(&mut self, id: &TriggerId, revision: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.assistants.notes.unsent.selected = None;
        let rule = self.assistants.notes.wake.original(id);
        let has_gate = self.assistants.notes.card.as_ref().is_some_and(|c| self.gate(c).is_some());
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let Some(rule) = rule.filter(|rule| rule.assistant == card.id && rule.revision == revision) else {
            card.fault = Some(tr!("This rule is unavailable. Reopen Background to refresh the list.").to_string());
            cx.notify();
            return;
        };
        let error = if card.making() != Making::Ready(rule.project.clone()) {
            Some(tr!("Select the original Project and talk to the assistant there first."))
        } else if has_gate || gates::split(&rule.brief).is_err() || rule.tz.is_some() || !editor::can_copy(card.when.read(cx).text(), card.what.read(cx).text(), &rule.brief) || rule.when.chars().any(char::is_control) {
            Some(tr!("Copy needs empty fields, local time and a single line of instructions."))
        } else {
            None
        };
        card.fault = error.map(str::to_string);
        if error.is_none() {
            card.when.update(cx, |field, cx| field.preset(&rule.when, window, cx));
            let Ok((choice, body)) = gates::split(&rule.brief) else { return };
            card.what.update(cx, |field, cx| field.preset(body, window, cx));
            let focus = card.what.read(cx).focus.clone();
            self.choose_gate(choice, window, cx);
            self.restore_gate_status(&rule);
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn notes_task_template(&mut self, text: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.assistants.notes.unsent.selected = None;
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.fault = None;
        let line = card.what.clone();
        let draft = editor::insert_task(line.read(cx).text(), text);
        line.update(cx, |field, cx| field.preset(&draft, window, cx));
        let focus = line.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// A press on one of the times that are asked for most: its words are put in the line, to be read, changed and refused like anything typed there.
    fn notes_preset_when(&mut self, words: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.assistants.notes.unsent.selected = None;
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.fault = None;
        let line = card.when.clone();
        line.update(cx, |field, cx| field.preset(words, window, cx));
        let focus = line.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What stands under the list: the words that say why nothing can be added yet, or the lines that add it.
    fn notes_wake_new(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let note = |words: &'static str, name: &'static str| probe::named(div().child(Self::notes_line(words.to_string(), theme.text_dim)), move || name.to_string()).into_any_element();
        let Some((_, place)) = card.work_place() else {
            return note(tr!("It may work in no Project yet, so no background work can be added: allow one in its settings first"), "assistant-notes-wake-no-project");
        };
        let own = card.works_in_its_own_folder();
        if card.making() == Making::NotYet {
            return note(first_talk_words(own), "assistant-notes-wake-first");
        }
        let caption = Self::notes_line(add_words(own, place), theme.text);
        let label = if own { tr!("Folder check-in every 4 hours") } else { tr!("Project check-in every 4 hours") };
        let check_in = self.notes_button("assistant-notes-wake-check-in".to_string(), label, widgets::Kind::Secondary, cx,
            |this, window, cx| this.notes_check_in(WHEN_FOUR_HOURS, false, window, cx));
        let sweep = self.notes_button("assistant-notes-wake-sweep".into(), tr!("Review active work every 4 hours"), widgets::Kind::Secondary, cx,
            |this, window, cx| this.notes_check_in(WHEN_FOUR_HOURS, true, window, cx));
        let changes = self.notes_button("assistant-notes-wake-changes".to_string(), tr!("Only when src/** changes"), widgets::Kind::Secondary, cx,
            |this, window, cx| this.notes_check_in(WHEN_FILES, false, window, cx));
        let when = self.notes_well(&card.when, "assistant-notes-wake-when", window, cx);
        let times: Vec<gpui_kit::AnyElement> = [
            ("weekdays", tr!("Weekdays"), WHEN_WEEKDAYS),
            ("minute", tr!("Every minute"), crate::assistant_triggers::event::WHEN_MINUTE),
            ("daily", tr!("Daily"), crate::assistant_triggers::event::WHEN_DAILY),
            ("hourly", tr!("Hourly"), WHEN_HOURLY),
            ("4h", tr!("Every 4 hours"), crate::assistant_triggers::event::WHEN_FOUR_HOURS),
            ("files", tr!("On file change"), WHEN_FILES),
        ]
            .into_iter()
            .map(|(key, words, text)| self.notes_button(format!("assistant-notes-wake-when-{key}"), words, widgets::Kind::Quiet, cx, move |this, window, cx| this.notes_preset_when(text, window, cx)))
            .collect();
        let tasks: Vec<_> = [
            ("inspect", tr!("Inspect changes"), tr!(INSPECT)),
            ("memory", tr!("Review memory"), tr!("Review saved decisions for outdated or conflicting guidance. Suggest corrections without changing memory or files.")),
        ].into_iter().map(|(key, label, text)| {
            self.notes_button(format!("assistant-notes-wake-task-{key}"), label, widgets::Kind::Quiet, cx,
                move |this, window, cx| this.notes_task_template(text, window, cx))
        }).collect();
        let watches = self.gate_editor(card, window, cx);
        let what = self.notes_well(&card.what, "assistant-notes-wake-what", window, cx);
        let add = self.notes_button("assistant-notes-wake-add".to_string(), tr!("Add"), widgets::Kind::Primary, cx, |this, window, cx| this.notes_make_wake(window, cx));
        let save = card.inspected_rule.as_ref().filter(|rule| {
            card.expanded_wake.as_ref() == Some(&rule.id) && rule.assistant == card.id && card.work_place().is_some_and(|(p, _)| p == &rule.project)
                && rule.access == Access::Read && rule.tz.is_none() && !rule.is_enabled()
                && (self.gate(card).is_some() || rule.brief.starts_with("[watch "))
        }).map(|rule| {
            let rule = rule.clone();
            self.notes_button("assistant-watch-save".into(), tr!("Update selected Automation"), widgets::Kind::Secondary, cx,
                move |this, window, cx| {
                    let Some(card) = this.assistants.notes.card.as_ref() else { return };
                    if card.inspected_rule.as_ref() != Some(&rule) || card.work_place().is_none_or(|(p, _)| p != &rule.project) { return }
                    let (what, when) = (card.what.clone(), card.when.clone());
                    let Ok(brief) = this.gate_brief(card, cx) else {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.fault = Some(tr!("Choose a repeating time and check the watch target and task.").into());
                        }
                        cx.notify();
                        return;
                    };
                    let result = this.assistants.notes.wake.edit_watch(&rule, brief, when.read(cx).text().trim().into(), this.notes_now());
                    if result.is_ok() {
                        this.choose_gate(None, window, cx);
                        this.notes_reload();
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.inspected_rule = this.assistants.notes.wake.original(&rule.id);
                            card.fault = None;
                        }
                        for field in [&what, &when] { field.update(cx, |line, cx| line.clear(window, cx)); }
                    } else if let Some(card) = this.assistants.notes.card.as_mut() {
                        card.fault = result.as_ref().err().map(wake_fault_words);
                    }
                    cx.notify();
                })
        });
        let schedule = card.when.read(cx).text().trim();
        let instructions = card.what.read(cx).text().trim();
        use crate::assistant_triggers::event::Source;
        let mut behavior = None;
        let preview = (!schedule.is_empty()).then(|| {
            let (words, ink) = match Source::parse(schedule) {
                Ok(Source::Time(spec)) => {
                    behavior = Some(if self.gate(card).is_some() {
                        if self.gate_brief(card, cx).and_then(|b| gates::validate(schedule, &b)).is_ok() { tr!("Only changes can request a run. A manual trial still asks for approval.") }
                        else { tr!("Choose a repeating time and check the watch target and task.") }
                    } else { tr!("Timed checks can request a run even without changes.") });
                    let zone = crate::zone::Zone::local();
                    match crate::schedule::next_after(&spec, self.notes_now(), &zone) {
                        Some(at) => (tr_f!("If turned on now · Next: {time}", time = precise_time(&zone, at)), theme.text_dim),
                        None => (tr!("No moment is left").to_string(), theme.warn),
                    }
                }
                Ok(Source::Files { glob, .. }) => {
                    behavior = Some(tr!("Unchanged files skip the request. A manual trial still asks for approval."));
                    (tr_f!("Watch for changes in {pattern}", pattern = glob), theme.text_dim)
                }
                Ok(Source::Github(_)) => (tr!("Choose a time or a file change in this window.").to_string(), theme.warn),
                Err(error) => (wake_fault_words(&error), theme.warn),
            };
            Self::notes_line(words, ink)
        });
        let fixed = check_in_tasks().contains(&instructions);
        let review = (fixed || sweep_tasks().contains(&instructions) || inspect_tasks().contains(&instructions)).then(|| {
            Self::notes_line(tr_f!("Review the check-in for {place}. Add saves it without turning it on. Try once opens a request in the original Thread. Approve it there, review the result, then choose Turn on.", place = place), theme.text)
        });
        let mismatch = (fixed && schedule != WHEN_FOUR_HOURS).then(|| {
            Self::notes_line(tr!("This task always looks back four hours. Adjust the instructions to match that interval.").to_string(), theme.warn)
        });
        let task = (!instructions.is_empty()).then(|| Self::notes_line(instructions.to_string(), theme.text));
        let quota = crate::assistant_triggers::record::Quota::default();
        let limits = tr_f!("Read only · Up to {runs} runs per day · {minutes} each", runs = quota.per_day, minutes = crate::elapsed::span(u64::from(quota.minutes) * 60));
        let block = div()
            .id("assistant-notes-wake-new")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(design::XS))
            .px(px(design::SM))
            .py(px(design::SM))
            .bg(design::wash(&theme))
            .shaped(design::Form::Control)
            .child(caption)
            .child(div().flex().flex_wrap().gap(px(design::XS)).child(check_in).child(sweep).child(changes))
            .child(div().flex().flex_wrap().items_center().gap(px(design::XS)).children(times))
            .child(when)
            .child(Self::notes_line(tr!("Task · Templates append to your instructions").to_string(), theme.text_dim))
            .child(div().flex().flex_wrap().items_center().gap(px(design::XS)).children(tasks))
            .child(watches)
            .child(what)
            .child(Self::notes_line(tr!("Preview").to_string(), theme.text))
            .children(review)
            .when(fixed && schedule == WHEN_FOUR_HOURS && self.assistants.notes.unsent.selected.is_some(), |block| {
                block.child(Self::notes_line(tr!("After sleep or restart, only the latest check-in due today can run late.").to_string(), theme.text_dim))
            })
            .children(preview)
            .children(mismatch)
            .children(behavior.map(|words| Self::notes_line(words.to_string(), theme.text_dim)))
            .children(task)
            .child(Self::notes_line(limits, theme.text_dim))
            .child(Self::notes_line(tr!("Add saves an inactive rule. Approving a trial or a later request may cost money.").to_string(), theme.text_dim))
            .child(div().flex().items_center().gap(px(design::XS)).child(add).children(save));
        probe::named(block, || "assistant-notes-wake-new".to_string()).into_any_element()
    }

    /// The list of what wakes the assistant, and under it the way to add more.
    pub(super) fn notes_background_view(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let moment = self.notes_now();
        let mut out = Vec::new();
        if let Some((project, _)) = card.work_place()
            && let Some(tie) = own_thread(&card.base, &card.id, project)
        {
            let key = tie.id.clone();
            let enabled = self.assistants.notes.unsent.captures.get(&key).is_some_and(capture::CaptureState::enabled);
            let target = crate::assistant_memory::context::Use { assistant: &card.id, project, host: &tie.who.host,
                agent: &tie.who.agent, account: &tie.who.account, key: key.as_str(), binding: Some(&key) };
            let mut counts = capture::CaptureState::default();
            counts.refresh(&crate::assistant_memory::capture::inherited(&card.book, &card.base, &target, &[]));
            let label = if enabled { tr!("Stop suggesting memories") } else { tr!("Suggest memories from new messages") };
            let toggle = self.notes_button("assistant-memory-capture".into(), label, widgets::Kind::Secondary, cx, move |this, window, cx| {
                let states = &mut this.assistants.notes.unsent.captures;
                if enabled { states.remove(&key); } else {
                    states.entry(key.clone()).or_default().set_enabled(true);
                    this.capture_settled(true, cx);
                    this.keep_triggers_stepped(window, cx);
                }
                cx.notify();
            });
            out.push(div().flex().flex_wrap().items_center().gap(px(design::XS)).child(toggle)
                .child(Self::notes_line(tr_f!("Inherited preferences: {count}", count = counts.inherited_count()), theme.text_dim)).into_any_element());
        }
        if card.wakes.is_empty() {
            out.push(Self::notes_line(tr!("Nothing wakes this assistant in the background yet").to_string(), theme.text_dim));
        }
        out.extend(card.wakes.iter().enumerate().map(|(at, wake)| self.notes_wake_block(wake, at, moment, card.expanded_wake.as_ref() == Some(&wake.status.id), cx)));
        out.push(self.notes_wake_new(card, window, cx));
        if let Some(owner) = card.whose_lines() { out.push(self.standing_editor(owner, cx)); }
        out
    }
}

#[cfg(test)]
mod make_tests;

#[cfg(test)]
mod remove_tests;

#[cfg(test)]
mod unsent_tests;

#[cfg(test)]
mod activity_tests;
