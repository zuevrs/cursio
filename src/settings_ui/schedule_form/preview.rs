//! What the form of an Automation says of the runs that are to come, before anything is saved: up to three times from the scheduler's own preview (`scheduler::preview`), each on a clock that is
//! named, and what a run would start, on which Computer and in which Folder. The form only asks. Nothing is armed, written, started or run for a preview, the free check (`only_if`) is never
//! asked, and what is typed is no entry of the config until Save writes it.

use super::*;
use crate::config::MachineConfig;
use crate::runs::Run;
use crate::scheduler::preview::{Preview, Wrong};

/// The name that a draft of a new Automation is asked under. No history and no moment of arming belong to it: what the scheduler knows by the name of an Automation that was taken out
/// must not tell the next runs of another that is only being typed.
const NEW: &str = "\u{0}";

/// How many times the card lists (the scheduler's own preview tells this many at the most).
pub(super) const MOST: usize = crate::scheduler::preview::MOST;

/// The entry that Save would write, as the scheduler would hold it. `base` is the entry that is changed: its zone, its Computer, its switch and the rest of what the file keeps beside what the
/// form asks are the entry's own. A new one has the defaults.
pub(super) fn entry_of(draft: &Draft, base: Option<&ScheduleConfig>) -> ScheduleConfig {
    let fields = draft.fields();
    ScheduleConfig {
        name: base.map_or_else(|| NEW.to_string(), |base| base.name.clone()),
        when: fields.when,
        tz: base.and_then(|base| base.tz.clone()),
        command: fields.command,
        project: fields.project,
        agent: fields.agent,
        prompt: fields.prompt,
        on_overlap: if fields.queue { Overlap::Queue } else { Overlap::default() },
        enabled: base.is_none_or(|base| base.enabled),
        // How long a run may take is not when it begins: the preview does not look at it.
        max_minutes: base.map_or(60, |base| base.max_minutes),
        machine: base.and_then(|base| base.machine.clone()),
        done: base.and_then(|base| base.done.clone()),
        only_if: fields.only_if,
        about: fields.about,
    }
}

/// What the card is about, apart from the words that tell it: times that are to come, or the one reason that there are none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// There are times to come.
    Runs,
    /// The time came and nothing has run it: a time to come follows it only where the entry goes on.
    Due,
    /// The Automation is off.
    Off,
    /// It waits for something to happen, not for a time.
    Event,
    /// A moment that has been used.
    Spent,
    /// The words of the time cannot be read.
    Unread,
    /// The clock that the entry names is not one that this computer has.
    Zone,
}

/// What the form says under When and under Where about the runs to come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Card {
    /// Whether there are times, and if there are none, which of the reasons it is.
    pub(super) why: Why,
    /// What stands over the times (`Next runs, on the clock of Europe/Moscow:`) or, where there are none, why: nothing where the line under When says it already (words that cannot be read).
    pub(super) head: String,
    /// The times that are to come, one line each, the first being the one that the scheduler arms: none for an Automation that is off, that waits for something to happen or that has none left.
    pub(super) times: Vec<String>,
    /// Whether the head tells something that is to be put right (a clock that this computer does not know), and not a quiet fact (it is off, it waits for an event).
    pub(super) care: bool,
    /// What a run would start, on which Computer and in which Folder, as short facts that stand one after another.
    pub(super) starts: Vec<String>,
    /// What stops a run from starting where it is said to, if anything: a Computer that is not on the list of Computers.
    pub(super) trouble: Option<String>,
    /// What Save would change in the entry that the form was opened on, a line for each thing (`changes_of`): none for a new one and for a form that changes nothing. `card_of` leaves it empty:
    /// it is told against the entry as the form opened on it, which only the form has.
    pub(super) changes: Vec<String>,
}

fn times_lines(zone: &crate::zone::Zone, times: &[i64], now: i64) -> Vec<String> {
    times.iter().take(MOST).map(|&at| tr_f!("{}  (in {})", zone.show(at), span_fine(at - now))).collect()
}

/// What the entry is told by: the runs to come as the scheduler would arm them as of `now`, and what each would start. `history` is what the runs of this computer left.
pub(super) fn card_of(entry: &ScheduleConfig, history: &[Run], machines: &[MachineConfig], now: i64) -> Card {
    let (starts, trouble) = starts_of(entry, machines);
    let card = |why: Why, head: String, times: Vec<String>, care: bool| Card { why, head, times, care, starts: starts.clone(), trouble: trouble.clone(), changes: Vec::new() };
    match Preview::of_entry(entry, history, now) {
        Preview::Runs { zone, times } => card(Why::Runs, tr_f!("Next runs, on the clock of {}:", zone.name()), times_lines(&zone, &times, now), false),
        Preview::Missed { zone, times, .. } => {
            let head = tr!("Due now: its time came and nothing has run it").to_string();
            card(Why::Due, head, times_lines(&zone, &times, now), false)
        }
        Preview::Paused => card(Why::Off, tr!("Off: nothing is planned until it is switched on").to_string(), Vec::new(), false),
        Preview::Event => card(Why::Event, tr!("Not at a time: it starts when something happens").to_string(), Vec::new(), false),
        // A moment that ran is used; one that is behind us and never ran has gone by (the list says `Done` and `Missed` for the same two).
        Preview::Spent if crate::scheduler::once_ran(entry, history) => card(Why::Spent, tr!("Nothing is left to come: that moment is used").to_string(), Vec::new(), false),
        Preview::Spent => card(Why::Spent, tr!("Nothing is left to come: that moment has gone by").to_string(), Vec::new(), false),
        // The words of the time that cannot be read are told under the time itself, where they are typed.
        Preview::Wrong(Wrong::When(_)) => card(Why::Unread, String::new(), Vec::new(), false),
        Preview::Wrong(Wrong::Zone(why)) => card(Why::Zone, tr_f!("Its time zone cannot be used: {why}", why = why), Vec::new(), true),
    }
}

/// How much of one side of a changed thing a line of what changes says: a longer text is cut, with an ellipsis, between whole characters.
const SIDE: usize = 70;

/// What Save would change in the entry `was`, a line for each thing that is different, as `When: Every day at 09:00 → On weekdays at 07:30`: what the form writes (`now`) against what the config has. What stays the
/// same has no line, and the keys that the form does not write (its zone, its Computer, its limit, whether it is on) are not told: they are not changed. A text is shown plain (`program_status::shown`), cut at `SIDE`.
pub(super) fn changes_of(was: &ScheduleConfig, now: &ScheduleFields) -> Vec<String> {
    let said = |what: &str, before: String, after: String| (before != after).then(|| tr_f!("{what}: {before} \u{2192} {after}", what = what, before = before, after = after));
    let text = |one: Option<&str>| match one.map(str::trim).filter(|one| !one.is_empty()) {
        Some(one) => crate::program_status::shown(one, SIDE),
        None => tr!("none").to_string(),
    };
    let overlap = |queue: bool| if queue { tr!("Wait") } else { tr!("Skip") }.to_string();
    [
        said(tr!("Name"), text(Some(&was.name)), text(Some(&now.name))),
        said(tr!("When"), when_words(&was.when), when_words(&now.when)),
        said(tr!("Agent"), text(was.agent_name()), text(now.agent.as_deref())),
        said(tr!("Command"), text(was.command_text()), text(now.command.as_deref())),
        said(tr!("Folder"), text(was.project_dir()), text(now.project.as_deref())),
        said(tr!("Prompt"), text(was.prompt_text()), text(now.prompt.as_deref())),
        said(tr!("Check first"), text(was.only_if_text()), text(now.only_if.as_deref())),
        said(tr!("What it is for"), text(was.about_text()), text(now.about.as_deref())),
        said(tr!("If the last run is not done"), overlap(was.on_overlap == Overlap::Queue), overlap(now.queue)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// What a run of the entry would start, as short facts: the agent (by the name of its card where one names it) or the command, the Computer and the Folder. A Computer that is not on
/// the list is said so, and is the one thing that is told as a trouble.
fn starts_of(entry: &ScheduleConfig, machines: &[MachineConfig]) -> (Vec<String>, Option<String>) {
    let what = match (entry.command_text(), entry.agent_name()) {
        (Some(command), _) => tr_f!("Command: {command}", command = command),
        (None, Some(agent)) => {
            let card: Option<&str> = super::super::schedules::agent_of(entry);
            tr_f!("Agent: {agent}", agent = card.unwrap_or(agent))
        }
        (None, None) => tr!("Nothing to start yet").to_string(),
    };
    let (computer, listed) = super::super::schedules::computer_of(entry, machines);
    let trouble = (!listed).then(|| computer.clone());
    let folder = match entry.project_dir() {
        Some(dir) => dir.to_string(),
        None => tr!("where the background server runs").to_string(),
    };
    (vec![what, tr_f!("Computer: {computer}", computer = computer), tr_f!("Folder: {}", folder)], trouble)
}

/// What the card is made from, to know when it is made again: the card follows what is typed and the second, and a file is read for it, so it is not made for every frame.
#[derive(Clone, PartialEq)]
pub(super) struct Made {
    entry: ScheduleConfig,
    /// The name as it is typed: the entry of a change keeps its own name, and a new one is told what it is called by the lines of what changes.
    typed_name: String,
    history: usize,
    machines: Vec<String>,
    now: i64,
}

impl SettingsView {
    /// The card of the form as it stands: for the entry that is changed or, for a new one, what is typed. It is made once for each second and each change.
    pub(super) fn schedule_card(&self, draft: &Draft, now: i64) -> Card {
        let form = &self.schedules.form;
        let base = form.editing.as_deref().and_then(|name| self.config.schedules.list.iter().find(|one| one.name == name));
        let mut entry = entry_of(draft, base);
        // A new Automation that a message drafted says the zone and the Computer that it was given and the person chose (`Drafted`): the runs to come are told on that clock, and what a run starts on that Computer.
        if base.is_none()
            && let Some(drafted) = &form.drafted
        {
            entry.tz = drafted.tz.clone();
            entry.machine = drafted.computer.clone();
        }
        let machines: Vec<String> = self.config.machines.iter().map(|machine| machine.name.clone()).collect();
        let made = Made { entry: entry.clone(), typed_name: draft.name.trim().to_string(), history: self.schedules.history.len(), machines, now };
        if let Some((was, card)) = form.card.borrow().as_ref()
            && *was == made
        {
            return card.clone();
        }
        let mut card = card_of(&entry, &self.schedules.history, &self.config.machines, now);
        // What changes is told against the entry as the form opened on it, so that a change that was made to the config meanwhile is not taken for the person's own.
        card.changes = form.base.as_ref().map(|opened| changes_of(opened, &draft.fields())).unwrap_or_default();
        *form.card.borrow_mut() = Some((made, card.clone()));
        card
    }

    /// What the card says, for tests and scripts: the head over the times, the times, and what a run would start.
    pub(in crate::settings_ui) fn describe_card(&self, cx: &gpui_kit::App) -> String {
        let form = &self.schedules.form;
        if !form.open {
            return String::new();
        }
        let card = self.schedule_card(&form.draft(cx), unix_now());
        let head = if card.head.is_empty() { "-" } else { card.head.as_str() };
        let mut out = if card.care { format!("    next runs: {head} (to put right)\n") } else { format!("    next runs: {head}\n") };
        for time in &card.times {
            out.push_str(&format!("      {time}\n"));
        }
        out.push_str(&format!("    starts: {}\n", card.starts.join(" | ")));
        for change in &card.changes {
            out.push_str(&format!("    change: {change}\n"));
        }
        out
    }
}
