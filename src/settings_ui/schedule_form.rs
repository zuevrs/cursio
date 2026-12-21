//! The form of a schedule, on the Schedules page: New automation at the top of the page, and Edit on an open row of it. A schedule
//! is made, changed and taken out here as a `[[schedule]]` of the config file, with what else the file says left as it is.
//!
//! The form asks in the order a person thinks it (`build171_automation_form_calm`): a Name, and under it one optional line of what the Automation is for (`about`: the person's own
//! words, shown on its open row, and nothing starts from it); What it starts (An agent or A command, and the one thing
//! that goes with it, the first message of an agent or the command line); the Agent, as the chips of the agents that are here; When, as a KIND of time
//! chosen from a list (`schedule_when`: every few minutes, hourly, daily, weekdays, some days, once, on file change) with only the fields that kind needs;
//! and Where, as the projects that are known and `Choose…`, with the folder typed under them. What is stored is the words of the language of `schedule.rs`
//! and nothing else: the kinds write them and read them back, and a time that no kind can say stays as it was typed under "More options" (`Type it
//! yourself`). What is wrong is a sentence under the field that it is about (`Refusal`, `Place`): under the time one line says when it comes next in
//! words, or what is wrong with it (`unread_time`, from what `schedule::Spec::parse` says), and under it up to three of the runs that are to come, on a clock that is named, as the scheduler will
//! arm them; under Where, what a run would start, on which Computer and in which Folder (`preview`). Everything else is under "More options": the start line of an
//! agent, for flags, the time as it is typed, what to do when a run is due while the one before it
//! goes on, and the free check that is asked before a run that starts by itself (`only_if`: it goes on only if the check prints something). Save and Cancel are the foot of the page and stay in sight. A schedule that the config's reader would leave out is not saved (the form says
//! why, and `config_edit` refuses it again if this check and the reader ever differ). Nothing here starts anything: Save only writes the file.
//!
//! The rules and the text sit in `Draft` and `check_when`, plain values with tests; `schedule_form/view.rs` only draws a `Draft` and hands what was
//! typed to them. So are the pills under the field of a command (`QUICK_AIMS`: one click writes the command that is run) and the
//! templates of the empty page (`TEMPLATES`): each is data that makes a `Draft`. The agents are chips (`schedule_agents`: the agents that are here, the
//! same list as the `+` menu has); a press CHOOSES one and writes no field (`Draft::picking`), the start line is typed for flags and wins over the chip
//! when it names the agent, and a word that no card names is told under it (`schedule_agent_word::agent_note`), as `cursio schedule list` tells it.

use super::*;
use super::schedule_agents;
use super::schedule_when::{self, Asked, Parts, Refused, WhenKind};
use crate::config::{Overlap, ScheduleConfig};
use crate::config_edit::ScheduleFields;
use crate::schedule::{self, Spec};
use crate::schedule_agent_word::agent_note;
use crate::schedule_make::sketch::{Clock, Origin, Sketch};
use crate::schedule_words::{unix_now, when_words};
use crate::elapsed::span_fine;
use crate::zone::{DAY, Zone, civil_from_days};
use gpui_kit::App;

mod preview;
mod rebase;
mod view;

/// How many of the next times of a `when` the form lists: as many as the scheduler's own preview tells.
const NEXT_TIMES: usize = preview::MOST;

/// The line under the buttons keeps its height when it has nothing to say, so that the card does not jump as one types.
const NOTE_HEIGHT: f32 = 17.0;

/// What the choice between Skip and Wait is asked as: it is about a run that comes due while the one before it is still going.
const OVERLAP_ASK: &str = tr_const!("If the last run is not done:");

/// What a form drafted from a message says under When while the message gave no time that could be read, and what Save says while that is so. The form that changes an Automation says it too, where the message
/// said something of when that made no time (`TimeLeft::Unread`).
const TIME_ASKED: &str = tr_const!("Choose when it should run: the message does not say a time that can be read");

/// What the form that changes an Automation says under When, and Save says, while the message gave a time on a clock that the Automation does not have (`TimeLeft::OtherClock`).
const OTHER_CLOCK: &str = tr_const!("Choose when it should run: the message gives its time on a clock that this Automation does not use");

/// What the review of a draft from a message says of its words: that they are only asked of the agent, and (where it is so) that making them plain took something out.
const UNTRUSTED_WORDS: &str = tr_const!("These words are only asked of the agent. They are never run as a command, and they do not choose the folder, the agent or the Computer.");
const ALTERED_WORDS: &str = tr_const!("What shows nothing in the message was left out, and each line break became a space");

/// How much of the words that every run asks the agent the review shows: they are shown whole up to here, and what is beyond is counted, not hidden.
const REVIEW_CHARS: usize = 1200;

/// What a schedule starts, as the form has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Starts {
    Agent,
    Command,
}

impl Starts {
    fn word(&self) -> &'static str {
        match self {
            Starts::Agent => "agent",
            Starts::Command => "command",
        }
    }
}

/// What a quick pick or a template starts: an agent by its name, or a command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Aim {
    Agent(&'static str),
    Command(&'static str),
}

impl Aim {
    /// What is typed for it: the agent's name, or the command.
    pub(super) fn words(self) -> &'static str {
        match self {
            Aim::Agent(words) | Aim::Command(words) => words,
        }
    }

    /// What it does, in a sentence: `Starts claude`, `Runs cargo test`.
    pub(super) fn starts(self) -> String {
        match self {
            Aim::Agent(agent) => tr_f!("Starts {agent}", agent = agent),
            Aim::Command(command) => tr_f!("Runs {command}", command = command),
        }
    }

    /// Whether the form offers it as a pick for what it starts: commands under the field of a command (an agent is offered as a chip over
    /// the field of the agent, and a template that starts one is a card of the empty page).
    fn is_for(self, starts: &Starts) -> bool {
        matches!((self, starts), (Aim::Agent(_), Starts::Agent) | (Aim::Command(_), Starts::Command))
    }
}

/// What the form has typed in it, as plain text: what the checks and the written entry are made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Draft {
    name: String,
    when: String,
    /// The part of the time that cannot be read, when the time is one of the kinds (`schedule_when::compose`): it is told at its part and comes first.
    when_refusal: Option<Refused>,
    project: String,
    /// The start line that was typed (`claude --model opus`): what is run when it is not blank, and what a chip does not write.
    agent: String,
    /// The program of the chip that was pressed (`claude`), which is what runs while no start line is typed.
    agent_pick: String,
    prompt: String,
    command: String,
    /// The free check that is asked before a run that starts by itself (`only_if`): blank is none.
    only_if: String,
    /// One line of what it is for (`about`): blank is none.
    about: String,
    starts: Starts,
    queue: bool,
}

impl Draft {
    /// What a new schedule begins as: an agent, skipping a run that is due while the one before it goes on.
    fn blank() -> Draft {
        Draft {
            name: String::new(),
            // A new automation runs every day at nine until it is told otherwise: a time that is always there, and that the kinds show.
            when: "daily 09:00".to_string(),
            when_refusal: None,
            project: String::new(),
            agent: String::new(),
            agent_pick: String::new(),
            prompt: String::new(),
            command: String::new(),
            only_if: String::new(),
            about: String::new(),
            starts: Starts::Agent,
            queue: false,
        }
    }

    /// Whether the two hold the same words and choices. What is worked out from them (`when_refusal`, which follows the clock) is not one.
    fn says_the_same(&self, other: &Draft) -> bool {
        let bare = |draft: &Draft| Draft { when_refusal: None, ..draft.clone() };
        bare(self) == bare(other)
    }

    /// What a message makes (`schedule_make::sketch`), as the form says it: the words are what the agent is asked, the folder and the agent are the Thread's, and the time is the one that the message said. Where
    /// it said none, the form has the time that a new Automation begins with, and holds Save until a part of When is chosen (`Drafted::time_asked`). `taken` are the names that the other Automations have, and the ones
    /// that an Automation that was taken out left runs under (`SettingsView::schedule_names_held`).
    fn of_sketch(sketch: &Sketch, taken: &[String]) -> Draft {
        let agent_pick = sketch.origin.agent.clone().filter(|word| schedule_agents::is_a_binary(word)).unwrap_or_default();
        Draft {
            name: free_name(&sketch.name, taken),
            when: sketch.when.clone().unwrap_or_else(|| Draft::blank().when),
            project: sketch.origin.folder.clone().unwrap_or_default(),
            agent_pick,
            prompt: sketch.prompt.clone(),
            ..Draft::blank()
        }
    }

    /// What a message makes when an Automation already has the name that its words make (`schedule_make::find`): that Automation as it is, with only what the message says laid over it, so that the form is the
    /// change of it and the lines of what changes (`preview::changes_of`) tell the difference, and no second Automation is made under another name. The words are the prompt of one that starts an agent, and the
    /// time is the one that the message said, where it said it on the clock that the Automation has (no zone named and none of its own, or the same zone): a time on another clock is not carried over, for it would be
    /// read on this one, and the form says so (`time_left_over`). The folder, the agent, the Computer, the zone and whether it is on are the Automation's own and are never taken from the Thread, so the agent that
    /// a rule asks is the one that was chosen for it.
    fn of_sketch_over(entry: &ScheduleConfig, sketch: &Sketch) -> Draft {
        let own = Draft::of(entry);
        let when = sketch.when.clone().filter(|_| Draft::on_its_clock(entry, sketch)).unwrap_or_else(|| own.when.clone());
        let prompt = if own.starts == Starts::Agent { sketch.prompt.clone() } else { own.prompt.clone() };
        Draft { when, prompt, ..own }
    }

    /// Whether the time that a message says is on the clock that the times of `entry` are on: no zone named and none of its own, or the same zone. Words that name a zone that cannot be read are no clock.
    fn on_its_clock(entry: &ScheduleConfig, sketch: &Sketch) -> bool {
        match &sketch.clock {
            Clock::Local => entry.tz.is_none(),
            Clock::Named(zone) => entry.tz.as_deref() == Some(zone.as_str()),
            Clock::Unclear(_) => false,
        }
    }

    /// What a message leaves unsettled in the time of `entry`, which it changes: a time that it gives on another clock than the Automation's (the form never writes the zone, so that time is not laid over it), or
    /// something of when that made no time at all. A message that says nothing of when leaves nothing unsettled and the time stays as it is; a time that is read on the Automation's own clock is laid over it and is
    /// told by the lines of what changes. Nothing is left as it is in silence: the person is told, and Save waits for a part of When to be chosen or typed.
    fn time_left_over(entry: &ScheduleConfig, sketch: &Sketch) -> Option<TimeLeft> {
        match (&sketch.when, sketch.when_unread) {
            (Some(_), _) if !Draft::on_its_clock(entry, sketch) => Some(TimeLeft::OtherClock),
            (None, true) => Some(TimeLeft::Unread),
            _ => None,
        }
    }

    /// Whether a message of a Thread that is `origin` is of the place that `entry` is of, so that the same words in a Thread of another folder or on another Computer make a new Automation and do not change this
    /// one. The Computer is the same one, and the folder is the same where both say one. The agent is not asked: the Thread of another agent is the case that must leave the agent of the rule as it is.
    fn is_of_the_place(entry: &ScheduleConfig, origin: &Origin) -> bool {
        fn said(text: &Option<String>) -> Option<&str> {
            text.as_deref().map(str::trim).filter(|text| !text.is_empty())
        }
        let folder = match (said(&origin.folder), entry.project_dir()) {
            (Some(thread), Some(own)) => thread == own,
            _ => true,
        };
        folder && said(&origin.computer) == said(&entry.machine)
    }

    /// Whether the words of a message have a place in `entry`: only an Automation that starts an agent has one, and it is its prompt. One that starts a command is asked a program and no words, for the words of a
    /// message are only ever asked of an agent and are never run as a command, so a message laid over it would be left out in silence. Such a message is a new Automation instead, as one that is not of the place of
    /// the rule is, and the rule is not opened or touched.
    fn takes_the_words(entry: &ScheduleConfig) -> bool {
        entry.command_text().is_none()
    }

    /// What a schedule of the config says, to be changed.
    fn of(schedule: &ScheduleConfig) -> Draft {
        let starts = match schedule.command_text() {
            Some(_) => Starts::Command,
            None => Starts::Agent,
        };
        let text = |said: Option<&str>| said.unwrap_or_default().to_string();
        // A bare program of an agent's card is the chip that is lit; anything else (flags, a path, a word that no card names) is the start line, as it was written.
        let word = text(schedule.agent_name());
        let (agent, agent_pick) = if schedule_agents::is_a_binary(&word) { (String::new(), word) } else { (word, String::new()) };
        Draft {
            name: schedule.name.clone(),
            when: schedule.when.clone(),
            when_refusal: None,
            project: text(schedule.project_dir()),
            agent,
            agent_pick,
            prompt: text(schedule.prompt_text()),
            command: text(schedule.command_text()),
            only_if: text(schedule.only_if_text()),
            about: text(schedule.about_text()),
            starts,
            queue: schedule.on_overlap == Overlap::Queue,
        }
    }

    /// The same draft at this time.
    fn at(self, when: &str) -> Draft {
        Draft { when: when.to_string(), ..self }
    }

    /// The program that starts the agent: the start line when one is typed (flags, or a word of its own), else the one that a chip chose.
    pub(super) fn agent_line(&self) -> &str {
        if self.agent.trim().is_empty() { &self.agent_pick } else { &self.agent }
    }

    /// The same draft with the agent of a chip chosen: nothing is written into the start line. A start line that names the same agent keeps its flags,
    /// and one that was typed for another agent is taken away, so that the chip says what runs.
    pub(super) fn picking(self, word: &str) -> Draft {
        let keeps = schedule_agents::names(&self.agent, word);
        Draft { starts: Starts::Agent, agent: if keeps { self.agent } else { String::new() }, agent_pick: word.to_string(), ..self }
    }

    /// The same draft starting this: the kind of it, and the one field of that kind. What the other kind has typed in its fields
    /// stays, for when that kind is asked for again, and `fields` leaves it out of what is written. An agent is CHOSEN (the chip), so a start line typed
    /// for another one is dropped.
    fn aiming(self, aim: Aim) -> Draft {
        match aim {
            Aim::Agent(agent) => Draft { starts: Starts::Agent, agent: String::new(), agent_pick: agent.to_string(), ..self },
            Aim::Command(command) => Draft { starts: Starts::Command, command: command.to_string(), ..self },
        }
    }

    /// Whether it starts this already, which the pill of it says by being the one that is picked.
    fn aims_at(&self, aim: Aim) -> bool {
        match (aim, &self.starts) {
            (Aim::Agent(agent), Starts::Agent) => self.agent_line().trim() == agent,
            (Aim::Command(command), Starts::Command) => self.command.trim() == command,
            _ => false,
        }
    }

    /// The keys of the entry that this says: only what the kind of schedule has (a command has no agent).
    fn fields(&self) -> ScheduleFields {
        let some = |text: &str| Some(text.trim().to_string()).filter(|text| !text.is_empty());
        let mut fields =
            ScheduleFields { name: self.name.trim().to_string(), when: self.when.trim().to_string(), queue: self.queue, ..Default::default() };
        match &self.starts {
            Starts::Agent => {
                fields.agent = some(self.agent_line());
                fields.prompt = some(&self.prompt);
                fields.project = some(&self.project);
            }
            Starts::Command => {
                fields.command = some(&self.command);
                fields.project = some(&self.project);
            }
        }
        // The check is asked before a run of either kind, and either kind says what it is for.
        fields.only_if = some(&self.only_if);
        fields.about = some(&self.about);
        fields
    }

    /// What is wrong with it, and where, or nothing when the config's reader would keep it. `others` are the names of the other schedules there are.
    fn refusal(&self, others: &[String]) -> Option<Refusal> {
        let said = |at: Place, text: String| Some(Refusal { at, text });
        let name = config::rig_word(&self.name);
        if name.is_empty() {
            return said(Place::Name, tr!("It needs a name").to_string());
        }
        if name.chars().count() > config::MOST_SCHEDULE_NAME {
            return said(Place::Name, tr_f!("The name can be {} characters at most", config::MOST_SCHEDULE_NAME));
        }
        if others.iter().any(|other| crate::fold::lower(&config::rig_word(other)) == crate::fold::lower(&name)) {
            return said(Place::Name, tr_f!("An automation called {name} is there already", name = name));
        }
        // A part of a kind that cannot be read is told at its part, before the words that it would have made.
        if let Some(wrong) = &self.when_refusal {
            return said(Place::When(wrong.at), wrong.text.clone());
        }
        if self.when.trim().is_empty() {
            return said(Place::When(Asked::Typed), tr!("It needs a time").to_string());
        }
        if let Err(error) = Spec::parse(&self.when) {
            return said(Place::When(Asked::Typed), tr_f!("Not read: {}", unread_time(&self.when, &error)));
        }
        match self.starts {
            Starts::Agent if self.agent_line().trim().is_empty() => said(Place::Agent, tr!("It needs an agent to start").to_string()),
            Starts::Command if self.command.trim().is_empty() => said(Place::Command, tr!("It needs a command to run").to_string()),
            _ => None,
        }
    }

    /// The sentence of `refusal`, for the tests that read what is said and not where.
    #[cfg(test)]
    fn problem(&self, others: &[String]) -> Option<String> {
        self.refusal(others).map(|refusal| refusal.text)
    }

    /// `refusal`, and the one thing that only the clock knows: a moment (`at 2026-11-06 09:00`) that has gone by, or is more than ten years ahead,
    /// on the clock of `zone` as of `now`. The reader of the config keeps a moment that has gone by (an entry that ran stays in the file), so the
    /// form is where one that was never to run is refused.
    pub(super) fn refusal_as_of(&self, others: &[String], zone: &Zone, now: i64) -> Option<Refusal> {
        if let Some(refusal) = self.refusal(others) {
            return Some(refusal);
        }
        Spec::parse_as_of(&self.when, now, zone)
            .err()
            .map(|error| Refusal { at: Place::When(Asked::Typed), text: tr_f!("Not read: {}", unread_time(&self.when, &error)) })
    }
}

/// Where a sentence of the form is drawn: under the field that it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Name,
    Command,
    Agent,
    /// Under the parts of When: the one that is wrong, or the words that were typed.
    When(Asked),
}

/// What is wrong and where it is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Refusal {
    pub(super) at: Place,
    pub(super) text: String,
}

/// `name`, or the first of `name-2`, `name-3` and so on that no other Automation has, within the length that a name may have: a name that a message makes is a first draft, and the form must not open on a refusal.
fn free_name(name: &str, taken: &[String]) -> String {
    let held = |name: &str| taken.iter().any(|other| crate::fold::lower(&config::rig_word(other)) == crate::fold::lower(name));
    if !held(name) {
        return name.to_string();
    }
    (2..)
        .map(|number| {
            let tail = format!("-{number}");
            let room = config::MOST_SCHEDULE_NAME.saturating_sub(tail.chars().count());
            format!("{}{tail}", crate::graphemes::head(name, room).trim_end_matches('-'))
        })
        .find(|candidate| !held(candidate))
        .unwrap_or_default()
}

/// The day after today on the clock of `zone`, as `2026-11-06`: what the date of `Once` begins as. It is always a day that is still to come.
pub(super) fn tomorrow(zone: &Zone, now: i64) -> String {
    let (year, month, day) = civil_from_days(zone.local_of(now).div_euclid(DAY) + 1);
    format!("{year:04}-{month:02}-{day:02}")
}

/// What one click runs: the id that scripts know the pill by, and the command. The pill says it as it is typed. The agents are not here: they
/// are the chips over the field of the agent (`schedule_agents`), the ones that are on this computer, where these three words were a guess
/// that `claude`, `codex` and `omp` are what a person has (build140, t2).
const QUICK_AIMS: [(&str, Aim); 2] = [("cargo-test", Aim::Command("cargo test")), ("git-status", Aim::Command("git status -sb"))];

/// A schedule to start from, for a page that has none: its card says what it is, and a click opens the form with it filled in.
pub(super) struct Template {
    /// What the card is known by to scripts: `schedule-tpl-{id}`.
    pub(super) id: &'static str,
    /// The word over the card.
    pub(super) title: &'static str,
    /// What a schedule made from it is called: one word, as the form likes a name.
    pub(super) name: &'static str,
    pub(super) when: &'static str,
    pub(super) aim: Aim,
    /// What it is for, in a line. An agent is asked it first.
    pub(super) about: &'static str,
}

pub(super) const TEMPLATES: [Template; 4] = [
    Template {
        id: "triage",
        title: tr_const!("Morning triage"),
        name: "morning-triage",
        when: "weekdays 09:00",
        aim: Aim::Agent("claude"),
        about: tr_const!("Summarize open PRs and failing checks"),
    },
    Template {
        id: "tests",
        title: tr_const!("Nightly test sweep"),
        name: "nightly-test-sweep",
        when: "daily 02:00",
        aim: Aim::Command("cargo test"),
        about: tr_const!("Run the tests overnight, flag failures"),
    },
    Template {
        id: "health",
        title: tr_const!("Repo health check"),
        name: "repo-health-check",
        when: "every 2h",
        aim: Aim::Command("git status -sb"),
        about: tr_const!("Check uncommitted and unpushed work"),
    },
    Template {
        id: "changelog",
        title: tr_const!("Weekly changelog"),
        name: "weekly-changelog",
        when: "weekly fri 17:00",
        aim: Aim::Agent("claude"),
        about: tr_const!("Draft release notes from this week’s commits"),
    },
];

impl Template {
    /// The form made from it. An agent is asked what the card says the schedule is for; a command is only run.
    fn draft(&self) -> Draft {
        let draft = Draft { name: self.name.to_string(), ..Draft::blank() }.at(self.when).aiming(self.aim);
        match self.aim {
            Aim::Agent(_) => Draft { prompt: tr!(self.about).to_string(), ..draft },
            Aim::Command(_) => draft,
        }
    }
}

/// What the time that was typed comes to, for the lines under its field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WhenCheck {
    /// Nothing is typed yet.
    Empty,
    /// A time on the clock: when it is next, a line each, as `cursio schedule check` tells them.
    Times(Vec<String>),
    /// An event has no time: this says what starts it.
    Event(String),
    /// It is not a time: what to try, or what is wrong with it (`unread_time`).
    Wrong(String),
}

/// What a time that cannot be read is told as, in one sentence that says what to try. The reader's own (`column 1: `sometimes` does not
/// start a schedule: every, daily, weekdays, weekly, on, or the five fields of a cron line`) names a column and lists the whole
/// grammar. A time that no kind of time starts is what a person meets, so it is told with two to copy; any other mistake keeps the
/// reader's words, which say what is wrong, without the column.
pub(super) fn unread_time(when: &str, error: &schedule::SpecError) -> String {
    let when = when.trim();
    if error.message.contains("does not start a schedule") {
        tr_f!("\"{when}\" is not a time. Try every 30m or weekdays 09:00.", when = when)
    } else {
        format!("\"{when}\": {}.", error.message.trim_end_matches('.'))
    }
}

/// What a `when` says, on the clock of `zone`, as of `now`.
pub(super) fn check_when(text: &str, zone: &Zone, now: i64) -> WhenCheck {
    if text.trim().is_empty() {
        return WhenCheck::Empty;
    }
    match Spec::parse_as_of(text, now, zone) {
        Err(error) => WhenCheck::Wrong(unread_time(text, &error)),
        Ok(spec) if spec.is_event() => WhenCheck::Event(when_words(text)),
        Ok(spec) => WhenCheck::Times(
            schedule::upcoming(&spec, now, zone, NEXT_TIMES).into_iter().map(|at| tr_f!("{}  (in {})", zone.show(at), span_fine(at - now))).collect(),
        ),
    }
}

/// When the time that was typed comes next, as an instant: the first of the times that `check_when` lists. An event has none.
fn next_instant(text: &str, zone: &Zone, now: i64) -> Option<i64> {
    let spec = Spec::parse_as_of(text, now, zone).ok().filter(|spec| !spec.is_event())?;
    schedule::upcoming(&spec, now, zone, 1).into_iter().next()
}

/// The one line under the parts of When.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WhenLine {
    /// Nothing is said yet.
    Nothing,
    /// When it comes next, in words: `Next: Mon 9 Nov, 09:00 (Moscow time)`.
    Next(String),
    /// An event has no time: what starts it.
    Event(String),
    /// What is wrong, and the part of the time that it is about.
    Wrong(Refused),
}

/// What a form that was drafted from a message holds besides the words that its fields say: where the Automation runs and on which clock (which no field of the form is), and what is still asked of the
/// person before Save is let through. A form of any other kind has none of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Drafted {
    /// The Computer that the new Automation runs on: none is this one. It begins as the Computer of the Thread that the message is in, and the person may change it.
    pub(super) computer: Option<String>,
    /// The Computer of the Thread that the message is in, where it is not this one: the form offers it beside `This computer` for as long as it is open.
    pub(super) thread_computer: Option<String>,
    /// The zone that its times are on, by name: none is this computer's clock.
    pub(super) tz: Option<String>,
    /// The zone that the message named and the reader of the config knows: it is offered beside `This computer` and `UTC`.
    pub(super) offered: Option<String>,
    /// The words of the message that name a zone that cannot be read, while the clock is still to be chosen.
    pub(super) unclear: Option<String>,
    /// The message said no time that could be read, and none has been chosen since: Save is refused until a part of When is chosen.
    pub(super) time_asked: bool,
    /// Making the message plain changed it (what shows nothing, a control character, a line break): the review says so.
    pub(super) altered: bool,
    /// The name that the draft was given. While the field still says it, it is the form's own first draft and not the person's choice, so Save moves it clear of the names that the history holds
    /// (`SettingsView::schedule_names_held`): the history of an Automation that was taken out is read again by a new one that is given its name.
    pub(super) name: String,
}

impl Drafted {
    /// What the form holds besides its fields, for the draft that `sketch` made under the name `given`.
    fn of(sketch: &Sketch, given: &str) -> Drafted {
        let (tz, offered, unclear) = match &sketch.clock {
            Clock::Local => (None, None, None),
            Clock::Named(name) => (Some(name.clone()), Some(name.clone()), None),
            Clock::Unclear(words) => (None, None, Some(words.clone())),
        };
        Drafted {
            computer: sketch.origin.computer.clone(),
            thread_computer: sketch.origin.computer.clone(),
            tz,
            offered,
            unclear,
            time_asked: sketch.asks_time(),
            altered: sketch.altered,
            name: given.to_string(),
        }
    }
}

/// What a message left unsettled in the time of the Automation that it changes (`Draft::time_left_over`), for as long as no part of When has been chosen or typed. The time of the Automation is as it was and
/// nothing of the message's is written over it: the form says what is unsettled under When and Save is refused (`ScheduleForm::still_asked`), the same as a draft that a message made with no time. Closing the
/// form leaves the Automation as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimeLeft {
    /// The message says something of when that did not make a time: more than one, one that cannot be read, a rhythm with no time of day or a time of day with no rhythm.
    Unread,
    /// The message gives a time on a clock that the Automation does not have, or words that name a clock and cannot be read.
    OtherClock,
}

impl TimeLeft {
    /// What it says under When and what a refused Save says.
    fn words(self) -> String {
        match self {
            TimeLeft::Unread => tr!(TIME_ASKED).to_string(),
            TimeLeft::OtherClock => tr!(OTHER_CLOCK).to_string(),
        }
    }
}

/// What the form held when Save was pressed, kept until the file says that it was written. A write that fails (a disk that is full, a file that cannot be changed) opens the form again as it was
/// (`SettingsView::schedule_unsaved_back`), so that what was typed, or drafted from a message and read through, is not lost with the Save.
pub(super) struct Unsaved {
    editing: Option<String>,
    draft: Draft,
    /// What the form read when it was opened, so that a way out of it still asks `Discard what you typed?` for what no Save has kept.
    opened: Draft,
    zone: Zone,
    drafted: Option<Drafted>,
    more: bool,
    /// The entry that the Save was asked against (`ScheduleForm::base`): a write that finds the entry moved is told against it, and so is a form that is put back after a write that failed.
    base: Option<ScheduleConfig>,
}

/// What a Save found when the Automation that the form changes was no longer what the form opened on (`SettingsView::schedule_late`). It is told over what Save would change, until the form is put away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Meanwhile {
    /// Someone else changed it: what they did, a line for each thing. The form has been brought up to date, and nothing was written.
    Changed(Vec<String>),
    /// Someone else took it out: there is nothing to change, so nothing is written and the words stay in the form.
    Gone,
}

/// The probe name of the group that tells it, which the page is taken to when it is told (`bring_into_sight`).
const MEANWHILE_ID: &str = "schedule-form-meanwhile";

/// What the form keeps between frames.
pub(super) struct ScheduleForm {
    /// Whether the form is on the page, and the schedule it changes (none: a new one).
    pub(super) open: bool,
    editing: Option<String>,
    /// The entry that is changed, as the config had it when the form opened, or when a Save last found it changed (`schedule_late`): a Save that finds the config's entry not the same brings the form up to date before it writes,
    /// and the lines of what changes are told against it.
    base: Option<ScheduleConfig>,
    /// What a form that a message drafted still asks, and where it runs (`Drafted`): none for a form that began any other way.
    drafted: Option<Drafted>,
    /// What a message left unsettled in the time of the Automation that the form changes, until a part of When is chosen or typed (`TimeLeft`): none for a form that began any other way.
    time_left: Option<TimeLeft>,
    name: Entity<Field>,
    /// The time as it is typed (`Type it yourself`): the words that are stored. A kind writes them and a person's typing is read back into a kind.
    when: Entity<Field>,
    /// The kind of time that the words are, with the fields of the parts it has (`schedule_when`) and the days of `Some days`.
    kind: WhenKind,
    minutes: Entity<Field>,
    time: Entity<Field>,
    date: Entity<Field>,
    glob: Entity<Field>,
    days: u8,
    project: Entity<Field>,
    /// The start line.
    agent: Entity<Field>,
    /// The program of the chip that was pressed: no field holds it (a chip writes none).
    agent_pick: String,
    prompt: Entity<Field>,
    command: Entity<Field>,
    /// The free check, under More options.
    check: Entity<Field>,
    /// What it is for, under the name.
    about: Entity<Field>,
    starts: Starts,
    queue: bool,
    /// The clock the next times are told on: the zone the schedule names, or this computer's.
    zone: Zone,
    /// What a try to save said was wrong, and where it is told.
    note: Option<Refusal>,
    /// The schedule whose Delete was pressed once: a second press takes it out.
    pub(super) sure: Option<String>,
    /// Whether "More options" is open.
    more: bool,
    /// What the form read when it was opened, or when it was last brought up to date: a form that still reads so is put away at once, and one that does not asks first (`words_changed`).
    opened: Draft,
    /// What a Save found changed in the Automation after the form opened on it, and told: drawn over what changes.
    meanwhile: Option<Meanwhile>,
    /// Whether the form asks `Discard what you typed?`: a way out of it was pressed while it held words that were not saved.
    pub(super) leaving: bool,
    /// What the form held when Save put it away, until the write is told to have gone through or to have failed (`Unsaved`).
    unsaved: Option<Unsaved>,
    /// A write found the entry moved and the form was brought up to date on what the FILE said then (`schedule_refused_back`): the copy of the config that the window has may be older than that, so a Save is no
    /// longer asked against it (`schedule_late`) and the write decides, as it did. Until the form is put away.
    writer_decides: bool,
    /// What the card of the runs to come was made from and says, to be made again only when what it is made from changes (`preview`).
    card: std::cell::RefCell<Option<(preview::Made, preview::Card)>>,
    /// Each change of a field is a new frame: the lines under the time follow what is typed.
    _watch: Vec<gpui_kit::Subscription>,
}

/// What the grey text in the field of the words says: that they are optional, and an example of the words (the first card's), as the field of the folder says
/// `Optional, like ~/app` (b1895).
const PROMPT_HINT: &str = tr_const!("Optional, like Summarize open PRs");

/// The same for the line of what the Automation is for, under its name.
const ABOUT_HINT: &str = tr_const!("Optional, like Checks the tests each night");

/// The same for the free check under More options, and the one sentence under it that says what it does: it is asked, it is free, and nothing starts when it says nothing.
const CHECK_HINT: &str = tr_const!("Optional, like git status --short");
const CHECK_NOTE: &str = tr_const!("Runs first, in the folder above, before each run that starts by itself. If it prints nothing, nothing starts.");

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

impl ScheduleForm {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> ScheduleForm {
        // The label over a field says what it is for and stays while it is filled; the hint inside is only an example of what goes in.
        let name = field("nightly-review", theme, window, cx);
        let when = field("every 30m, weekdays 09:00", theme, window, cx);
        let minutes = field("30", theme, window, cx);
        let time = field("09:00", theme, window, cx);
        let date = field("2026-11-09", theme, window, cx);
        let glob = field("src/**", theme, window, cx);
        let project = field(tr!("Optional, like ~/app"), theme, window, cx);
        let agent = field("claude", theme, window, cx);
        let prompt = field(tr!(PROMPT_HINT), theme, window, cx);
        let command = field("make test", theme, window, cx);
        let check = field(tr!(CHECK_HINT), theme, window, cx);
        let about = field(tr!(ABOUT_HINT), theme, window, cx);
        let mut watch: Vec<gpui_kit::Subscription> = [&name, &project, &agent, &prompt, &command, &check, &about]
            .into_iter()
            .map(|one| {
                cx.subscribe(one, |this, _, _: &FieldEvent, cx| {
                    this.schedules.form.note = None;
                    this.schedules.form.leaving = false;
                    cx.notify();
                })
            })
            .collect();
        // What is typed as the words of the time is read back into a kind and its parts; what is typed in a part writes the words (a field that is put a text in by the
        // form itself announces nothing, so neither can start the other).
        watch.push(cx.subscribe_in(&when, window, |this, when, _: &FieldEvent, window, cx| {
            let typed = when.read(cx).text().to_string();
            this.schedules.form.note = None;
            this.schedules.form.leaving = false;
            this.schedules.form.time_answered();
            this.schedules.form.read_when(&typed, window, cx);
            cx.notify();
        }));
        for part in [&minutes, &time, &date, &glob] {
            watch.push(cx.subscribe_in(part, window, |this, _, _: &FieldEvent, window, cx| {
                this.schedules.form.note = None;
                this.schedules.form.leaving = false;
                this.schedules.form.time_answered();
                this.schedules.form.write_when(window, cx);
                cx.notify();
            }));
        }
        ScheduleForm {
            open: false,
            editing: None,
            base: None,
            drafted: None,
            time_left: None,
            name,
            when,
            kind: WhenKind::Daily,
            minutes,
            time,
            date,
            glob,
            days: Parts::default().days,
            project,
            agent,
            agent_pick: String::new(),
            prompt,
            command,
            check,
            about,
            starts: Starts::Agent,
            queue: false,
            zone: Zone::local(),
            note: None,
            sure: None,
            more: false,
            opened: Draft::blank(),
            meanwhile: None,
            leaving: false,
            unsaved: None,
            writer_decides: false,
            card: std::cell::RefCell::new(None),
            _watch: watch,
        }
    }

    /// What a Save put away is let go of: the write went through (the config the window is told of is the one with the entry in it), or something else was chosen since.
    pub(super) fn forget_unsaved(&mut self) {
        self.unsaved = None;
    }

    /// Every field, for the theme to be told of.
    pub(super) fn fields(&self) -> [&Entity<Field>; 12] {
        [&self.name, &self.when, &self.project, &self.agent, &self.prompt, &self.command, &self.minutes, &self.time, &self.date, &self.glob, &self.check, &self.about]
    }

    /// What the fields of the parts say.
    fn parts(&self, cx: &App) -> Parts {
        let text = |field: &Entity<Field>| field.read(cx).text().to_string();
        Parts { minutes: text(&self.minutes), time: text(&self.time), date: text(&self.date), glob: text(&self.glob), days: self.days }
    }

    /// The fields of the parts say this. Nothing is announced: the form is the one that writes them.
    fn show_parts(&mut self, parts: &Parts, window: &mut Window, cx: &mut Context<SettingsView>) {
        for (field, text) in [(&self.minutes, &parts.minutes), (&self.time, &parts.time), (&self.date, &parts.date), (&self.glob, &parts.glob)] {
            field.update(cx, |field, cx| field.preset(text, window, cx));
        }
        self.days = parts.days;
    }

    /// The words of the time are what the kind and its parts say, when they can be said (a part that cannot be read leaves the words as they were, and the form
    /// refuses them until it is put right: `when_refusal`). A kind that is typed has no words of its own.
    fn write_when(&mut self, window: &mut Window, cx: &mut Context<SettingsView>) {
        if self.kind == WhenKind::Typed {
            return;
        }
        if let Ok(words) = schedule_when::compose(self.kind, &self.parts(cx)) {
            self.when.update(cx, |field, cx| field.preset(&words, window, cx));
        }
    }

    /// The words of the time were typed: the kind that they are, with what they say in its parts, or `Type it yourself` for words that no kind says. The words
    /// stay as they were typed.
    fn read_when(&mut self, typed: &str, window: &mut Window, cx: &mut Context<SettingsView>) {
        match schedule_when::read(typed) {
            Some((kind, parts)) => {
                self.kind = kind;
                self.show_parts(&parts, window, cx);
            }
            None => self.kind = WhenKind::Typed,
        }
    }

    /// The part of the time that cannot be read now, for the kinds that write the words: what it says is wrong, or a moment that has gone by.
    fn when_refusal(&self, cx: &App) -> Option<Refused> {
        if self.kind == WhenKind::Typed {
            return None;
        }
        match schedule_when::compose(self.kind, &self.parts(cx)) {
            Err(wrong) => Some(wrong),
            Ok(words) if self.kind == WhenKind::Once => Spec::parse_as_of(&words, unix_now(), &self.zone).err().map(|error| Refused {
                at: Asked::Date,
                text: schedule_when::sentence(&error.message),
            }),
            Ok(_) => None,
        }
    }

    /// What a try to save said about this place, if it said anything.
    pub(super) fn said_at(&self, at: Place) -> Option<String> {
        self.note.as_ref().filter(|note| note.at == at).map(|note| note.text.clone())
    }

    /// A part of When was chosen or typed: what a message left unsettled in the time (a draft that asked it, or the change of an Automation that it left as it was) is answered. Whatever the time says now is what the
    /// person chose.
    fn time_answered(&mut self) {
        self.time_left = None;
        if let Some(drafted) = &mut self.drafted {
            drafted.time_asked = false;
        }
    }

    /// What a form that a message made still asks before Save is let through, as the refusal that says it: for the change of an Automation, the time that the message left unsettled; for a draft, the time, then the
    /// clock. None for a form that no message made, and for one that has been answered.
    pub(super) fn still_asked(&self) -> Option<Refusal> {
        if let Some(left) = self.time_left {
            return Some(Refusal { at: Place::When(Asked::Typed), text: left.words() });
        }
        let drafted = self.drafted.as_ref()?;
        if drafted.time_asked {
            return Some(Refusal { at: Place::When(Asked::Typed), text: tr!(TIME_ASKED).to_string() });
        }
        drafted.unclear.as_ref().map(|words| Refusal { at: Place::When(Asked::Typed), text: tr_f!("Choose the clock the times are on: the message says {words}", words = words) })
    }

    /// The clock that the times of a draft are on was chosen: `tz` by name, none for this computer's. What the message said of it is answered, and the next runs are told on that clock.
    pub(super) fn choose_clock(&mut self, tz: Option<String>) {
        let zone = tz.as_deref().and_then(|name| Zone::named(name).ok()).unwrap_or_else(Zone::local);
        if let Some(drafted) = &mut self.drafted {
            drafted.tz = tz;
            drafted.unclear = None;
            self.zone = zone;
            self.note = None;
        }
    }

    /// The Computer that the new Automation of a draft runs on was chosen: none is this one.
    pub(super) fn choose_computer(&mut self, computer: Option<String>) {
        if let Some(drafted) = &mut self.drafted {
            drafted.computer = computer;
            self.note = None;
        }
    }

    /// The line under When: what is wrong (a part, or the words that were typed), else when it comes next in words.
    pub(super) fn when_line(&self, draft: &Draft, now: i64) -> WhenLine {
        if let Some(wrong) = &draft.when_refusal {
            return WhenLine::Wrong(wrong.clone());
        }
        // A try to save found the time wrong in a way that only a try tells (no time at all).
        if let Some(Refusal { at: Place::When(at), text }) = &self.note {
            return WhenLine::Wrong(Refused { at: *at, text: text.clone() });
        }
        match check_when(&draft.when, &self.zone, now) {
            WhenCheck::Empty => WhenLine::Nothing,
            WhenCheck::Wrong(text) => WhenLine::Wrong(Refused { at: Asked::Typed, text }),
            WhenCheck::Event(words) => WhenLine::Event(words),
            WhenCheck::Times(_) => match next_instant(&draft.when, &self.zone, now) {
                Some(at) => WhenLine::Next(tr_f!("Next: {}", schedule_when::next_words(at, &self.zone, now))),
                None => WhenLine::Nothing,
            },
        }
    }

    /// Whether the form says something else than it did when it opened: words were typed or chosen that no Save has kept.
    pub(super) fn words_changed(&self, cx: &App) -> bool {
        self.open && !self.opened.says_the_same(&self.draft(cx))
    }

    /// What is typed now.
    fn draft(&self, cx: &App) -> Draft {
        let text = |field: &Entity<Field>| field.read(cx).text().to_string();
        Draft {
            name: text(&self.name),
            when: text(&self.when),
            when_refusal: self.when_refusal(cx),
            project: text(&self.project),
            agent: text(&self.agent),
            agent_pick: self.agent_pick.clone(),
            prompt: text(&self.prompt),
            command: text(&self.command),
            only_if: text(&self.check),
            about: text(&self.about),
            starts: self.starts.clone(),
            queue: self.queue,
        }
    }

    /// The form says what a draft says.
    fn fill(&mut self, draft: &Draft, window: &mut Window, cx: &mut Context<SettingsView>) {
        let texts = [
            (&self.name, &draft.name),
            (&self.when, &draft.when),
            (&self.project, &draft.project),
            (&self.agent, &draft.agent),
            (&self.prompt, &draft.prompt),
            (&self.command, &draft.command),
            (&self.check, &draft.only_if),
            (&self.about, &draft.about),
        ];
        for (field, text) in texts {
            field.update(cx, |field, cx| {
                if text.is_empty() {
                    field.clear(window, cx);
                } else {
                    field.preset(text, window, cx);
                }
            });
        }
        self.agent_pick = draft.agent_pick.clone();
        self.starts = draft.starts.clone();
        self.queue = draft.queue;
        // The kind that the words are, and the parts of it that they say; a kind that the words do not say has the parts a kind begins with.
        self.show_parts(&Parts::default(), window, cx);
        self.read_when(&draft.when, window, cx);
    }

    /// What the form says, for tests and scripts.
    pub(super) fn describe(&self, cx: &App) -> String {
        if !self.open {
            return "  schedule form: closed\n".to_string();
        }
        let draft = self.draft(cx);
        let mut out = format!(
            "  schedule form: {}\n    name {:?} | when {:?} | starts {} | project {:?} | agent {:?} | prompt {:?} | command {:?} | overlap {}\n",
            match &self.editing {
                Some(name) => format!("changing {name}"),
                None => "new".to_string(),
            },
            draft.name,
            draft.when,
            draft.starts.word(),
            draft.project,
            draft.agent,
            draft.prompt,
            draft.command,
            if draft.queue { "queue" } else { "skip" },
        );
        if !draft.agent_pick.is_empty() {
            out.push_str(&format!("    agent picked: {:?}\n", draft.agent_pick));
        }
        out.push_str(&format!("    check first {:?}\n    what it is for {:?}\n", draft.only_if, draft.about));
        if let Some(drafted) = &self.drafted {
            out.push_str(&format!(
                "    drafted from a message: computer {} | clock {} | time asked {} | clock asked {} | made plain {}\n",
                drafted.computer.as_deref().unwrap_or("here"),
                drafted.tz.as_deref().unwrap_or("local"),
                drafted.time_asked,
                drafted.unclear.as_deref().map_or("no".to_string(), |words| format!("{words:?}")),
                drafted.altered,
            ));
        }
        if let Some(asked) = self.still_asked() {
            out.push_str(&format!("    save waits: {}\n", asked.text));
        }
        if self.leaving {
            out.push_str("    asks: Discard what you typed?\n");
        }
        match &self.meanwhile {
            Some(Meanwhile::Changed(lines)) => {
                out.push_str("    changed meanwhile:\n");
                for line in lines {
                    out.push_str(&format!("      {line}\n"));
                }
            }
            Some(Meanwhile::Gone) => out.push_str("    changed meanwhile: taken out\n"),
            None => {}
        }
        let parts = self.parts(cx);
        let of_kind = match self.kind {
            WhenKind::Minutes => format!(" | minutes {:?}", parts.minutes),
            WhenKind::Hourly | WhenKind::Typed => String::new(),
            WhenKind::Daily | WhenKind::Weekdays => format!(" | time {:?}", parts.time),
            WhenKind::SomeDays => format!(" | days {} | time {:?}", schedule_when::day_words(parts.days), parts.time),
            WhenKind::Once => format!(" | date {:?} | time {:?}", parts.date, parts.time),
            WhenKind::FileChange => format!(" | files {:?}", parts.glob),
        };
        out.push_str(&format!("    when kind: {}{of_kind}\n", self.kind.words()));
        // The one line under the parts of When, as it is drawn.
        match self.when_line(&draft, unix_now()) {
            WhenLine::Nothing => {}
            WhenLine::Next(said) | WhenLine::Event(said) => out.push_str(&format!("    when line: {said}\n")),
            WhenLine::Wrong(wrong) => out.push_str(&format!("    when line: {}\n", wrong.text)),
        }
        match check_when(&draft.when, &self.zone, unix_now()) {
            WhenCheck::Empty => out.push_str("    when says: nothing yet\n"),
            WhenCheck::Wrong(why) => out.push_str(&format!("    when is wrong: {why}\n")),
            WhenCheck::Event(words) => out.push_str(&format!("    when is an event: {words}\n")),
            WhenCheck::Times(times) => {
                out.push_str(&format!("    when comes next, {} time{}:\n", times.len(), if times.len() == 1 { "" } else { "s" }));
                for time in times {
                    out.push_str(&format!("      {time}\n"));
                }
            }
        }
        // What is under the field of the agent: a word that no card names (the line is drawn only for it).
        if let Some(note) = agent_note(draft.agent_line()).filter(|_| draft.starts == Starts::Agent) {
            out.push_str(&format!("    agent says: {note}\n"));
        }
        out.push_str(&format!("    more options: {}\n", if self.more { "open" } else { "shut" }));
        out.push_str(&format!("    overlap asks: {OVERLAP_ASK} Skip | Wait\n"));
        if let Some(note) = &self.note {
            out.push_str(&format!("    note: {}\n", note.text));
        }
        out
    }
}

/// Whether the options under "More options" hold something the person set, so that a form that changes it shows them: a start line (flags, or a
/// word of its own), a wait for the run that is going, or a free check. The first message is no option any more: it is under What.
fn editing_has_options(draft: &Draft, editing: bool) -> bool {
    editing && (draft.queue || !draft.agent.trim().is_empty() || !draft.only_if.trim().is_empty())
}

impl SettingsView {
    /// The names of the schedules that the one in the form is not: what its own name may not be.
    fn other_schedules(&self) -> Vec<String> {
        let own = self.schedules.form.editing.as_deref().map(|name| config::rig_word(name).to_lowercase());
        self.config.schedules.list.iter().map(|one| one.name.clone()).filter(|name| Some(config::rig_word(name).to_lowercase()) != own).collect()
    }

    /// "New schedule": the form opens empty, with the keyboard in its name.
    pub(super) fn schedule_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.schedule_open_form(None, Draft::blank(), Zone::local(), window, cx);
    }

    /// "Edit" on a row: the form opens with what the schedule says.
    pub(super) fn schedule_edit(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The form that is open and holds words that no Save has kept is not written over by another row's Edit: it asks first.
        if self.schedule_asks_first(cx) {
            return;
        }
        let Some(schedule) = self.config.schedules.list.iter().find(|one| one.name == name) else { return };
        let (draft, zone) = (Draft::of(schedule), schedule.zone().unwrap_or_else(|_| Zone::local()));
        // What the open row said is in the form now, so the row is put away.
        self.schedules.open = None;
        self.schedule_open_form(Some(name.to_string()), draft, zone, window, cx);
    }

    /// "Edit" on a row that the reader of the config refused: the form opens with its name and the words of its time that could not be
    /// read, to be put right. What else the entry says stays in the file, and Save writes the form's words over it.
    pub(super) fn schedule_edit_refused(&mut self, name: &str, when: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.schedule_asks_first(cx) {
            return;
        }
        let draft = Draft { name: name.to_string(), when: when.to_string(), ..Draft::blank() };
        self.schedules.open = None;
        self.schedule_open_form(Some(name.to_string()), draft, Zone::local(), window, cx);
    }

    /// A card of the empty page: the form opens with what the template says, and the keyboard goes to the folder, which is the one
    /// thing that a template cannot know.
    pub(super) fn schedule_from_template(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template) = TEMPLATES.get(ix) else { return };
        self.schedule_open_form(None, template.draft(), Zone::local(), window, cx);
        let focus = self.schedules.form.project.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// `Make an automation…` on a message of a Thread: the page of the Automations opens on the form of a new one, with the draft that the message makes (`schedule_make::sketch`) and the keyboard in its name. Nothing is
    /// saved, scheduled or started: the form is the person's to read, change and save, and what it still asks (a time or a clock the message did not make clear) is answered before Save is let through. A form that
    /// holds words that no Save has kept is asked about first, as the Edit of another row asks, and the draft is not put over it.
    ///
    /// Where an Automation that starts an agent (`Draft::takes_the_words`) already has the name that the words make, in the folder and on the Computer of the Thread (`Draft::is_of_the_place`), the form is the change of
    /// THAT Automation and not the making of another under a name with a number: it opens as its Edit does, with the words and the time that the message says laid over it (`Draft::of_sketch_over`), the lines of what
    /// changes and the runs to come as they are for any change, and the keyboard in its name. Nothing is written until Save, and Cancel leaves the entry as the config has it. The Thread gives such a form nothing (no
    /// agent, folder or Computer) and the Automation stays on or off as it was. The same words in a Thread of another folder or Computer are a new Automation, as they were, and so are the same words over an Automation
    /// that starts a command: it has no place for them, and it is left exactly as it is while the message is drafted as a new one, so that nothing of the message is lost in silence.
    ///
    /// A time that the message says but that cannot be laid over the Automation (another clock, or something of when that made no time) is never left out in silence: the time stays as the Automation has it, the form
    /// says under When what is unsettled (`TimeLeft`) and Save is refused until a part of When is chosen or typed, as a draft that a message made with no time is. A message that says nothing of when asks nothing.
    pub fn show_schedule_sketch(&mut self, sketch: &Sketch, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Schedules, window, cx);
        if self.schedule_asks_first(cx) {
            return;
        }
        let rule = crate::schedule_make::find(&self.config, &sketch.name).filter(|entry| Draft::is_of_the_place(entry, &sketch.origin) && Draft::takes_the_words(entry));
        if let Some(entry) = rule.cloned() {
            let (draft, zone) = (Draft::of_sketch_over(&entry, sketch), entry.zone().unwrap_or_else(|_| Zone::local()));
            self.schedules.open = None;
            self.schedule_open_form(Some(entry.name.clone()), draft, zone, window, cx);
            self.schedules.form.time_left = Draft::time_left_over(&entry, sketch);
            self.bring_into_sight(Page::Schedules, "schedule-form-name");
            cx.notify();
            return;
        }
        let draft = Draft::of_sketch(sketch, &self.schedule_names_held());
        let zone = match &sketch.clock {
            Clock::Named(name) => Zone::named(name).unwrap_or_else(|_| Zone::local()),
            _ => Zone::local(),
        };
        let given = draft.name.clone();
        self.schedules.open = None;
        self.schedule_open_form(None, draft, zone, window, cx);
        self.schedules.form.drafted = Some(Drafted::of(sketch, &given));
        self.bring_into_sight(Page::Schedules, "schedule-form-name");
        cx.notify();
    }

    /// The names that a new Automation is not given by a draft: those of the Automations that are there, and those of the Automations that were taken out and left runs in the history. The history is kept by
    /// name, so a new Automation under the name of one that was taken out would be shown with that one's last run and counts, and its next time would be told from them (`Due now`, for a time that came before it
    /// was made). The history that has not been read yet holds none.
    fn schedule_names_held(&self) -> Vec<String> {
        let mut names: Vec<String> = self.config.schedules.list.iter().map(|one| one.name.clone()).collect();
        for run in &self.schedules.history {
            if !names.contains(&run.schedule) {
                names.push(run.schedule.clone());
            }
        }
        names
    }

    fn schedule_open_form(&mut self, editing: Option<String>, draft: Draft, zone: Zone, window: &mut Window, cx: &mut Context<Self>) {
        // The entry as the config has it now: what the lines of what changes are told against, and what Save finds still there (`schedule_late`).
        let base = editing.as_deref().and_then(|name| self.config.schedules.list.iter().find(|one| one.name == name)).cloned();
        let form = &mut self.schedules.form;
        form.open = true;
        form.editing = editing;
        form.base = base;
        form.meanwhile = None;
        form.writer_decides = false;
        form.drafted = None;
        form.time_left = None;
        // A form that is opened is the person's now: what an earlier Save put away is not put back over it.
        form.unsaved = None;
        // The card of the runs to come that an earlier form made is not this form's: what it says of what changes is told against the entry that THIS form opened on.
        *form.card.borrow_mut() = None;
        form.zone = zone;
        form.note = None;
        form.sure = None;
        // What the options hold is shown when the automation that is changed has it set; a new one has the defaults.
        form.more = editing_has_options(&draft, form.editing.is_some());
        form.fill(&draft, window, cx);
        // The words of a time that no kind says are shown where they are typed.
        if form.kind == WhenKind::Typed && !draft.when.trim().is_empty() {
            form.more = true;
        }
        form.opened = form.draft(cx);
        form.leaving = false;
        let focus = form.name.read(cx).focus.clone();
        window.focus(&focus, cx);
        // The form is at the top of the page, where the click on a row was not.
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        // Where offers the projects that are known: the ones found in the folders of the settings are read when the form opens and the Projects page has not.
        if self.roots_found.is_none() && self.roots_looking.is_none() {
            self.look_in_roots(cx);
        }
        cx.notify();
    }

    /// The form is put away with what was typed in it, and the keyboard is the window's again. Save does this once what was typed is written, and `Discard` once it is not wanted; Cancel
    /// and Escape come by `schedule_cancel`, which asks first where there is something to lose.
    pub(super) fn schedule_close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.schedules.form;
        form.open = false;
        form.editing = None;
        form.base = None;
        form.meanwhile = None;
        form.writer_decides = false;
        form.drafted = None;
        form.time_left = None;
        form.note = None;
        form.more = false;
        form.leaving = false;
        form.fill(&Draft::blank(), window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Whether a way out of the form has to ask: it holds words that no Save has kept. The question is put then (`Discard what you typed?`), and nothing is put away.
    fn schedule_asks_first(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.schedules.form.words_changed(cx) {
            return false;
        }
        self.schedules.form.leaving = true;
        cx.notify();
        true
    }

    /// Cancel, and Escape in a field with nothing in it: a form that says what it said when it opened is put away, and one with words typed in it asks first, so that a press meant for
    /// something else does not throw them away.
    pub(super) fn schedule_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.schedule_asks_first(cx) {
            self.schedule_close_form(window, cx);
        }
    }

    /// `Keep editing`: the question is put away and the form is as it was.
    pub(super) fn schedule_keep_editing(&mut self, cx: &mut Context<Self>) {
        self.schedules.form.leaving = false;
        cx.notify();
    }

    /// A way out of the whole window (Command W, the red button, Close, Escape on the page) with the form of an Automation open and words in it that no Save has kept: it asks, as Cancel
    /// does, and the window stays. The same way pressed again is the yes, but Escape on the question is `Keep editing`, as it is on every question.
    pub(crate) fn schedule_way_out(&mut self, by_escape: bool, cx: &mut Context<Self>) {
        let form = &mut self.schedules.form;
        if self.page == Page::Schedules && form.words_changed(cx) {
            if form.leaving && by_escape {
                form.leaving = false;
                cx.notify();
                return;
            }
            if !form.leaving {
                form.leaving = true;
                cx.notify();
                return;
            }
        }
        cx.emit(SettingsEvent::Close);
    }

    /// Save: what was typed is checked as the reader of the config would, and only what it would keep is written.
    pub(super) fn schedule_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.schedules.form.draft(cx);
        if let Some(why) = draft.refusal_as_of(&self.other_schedules(), &self.schedules.form.zone, unix_now()) {
            self.schedules.form.note = Some(why);
            cx.notify();
            return;
        }
        // What a draft from a message still asks of the person is answered before anything is written.
        if let Some(why) = self.schedules.form.still_asked() {
            self.schedules.form.note = Some(why);
            cx.notify();
            return;
        }
        // An entry that changed after the form opened on it is not written over: the form is brought up to date and says what changed, and the next Save writes.
        if self.schedule_late(&draft, window, cx) {
            return;
        }
        let mut fields = draft.fields();
        let pick = match self.schedules.form.editing.clone() {
            // Held to the entry that the form stands on: the copy of the config that the window has (`schedule_late`) can be a second older than the file, and only the write sees the file as it is.
            Some(name) => match &self.schedules.form.base {
                Some(base) => Pick::UpdateScheduleFrom { name, was: ScheduleFields::of_entry(base), fields },
                None => Pick::UpdateSchedule { name, fields },
            },
            None => {
                // The zone and the Computer of a new Automation that a message drafted, as they stand in the form; any other new one has this computer's clock and this computer.
                if let Some(drafted) = &self.schedules.form.drafted {
                    fields.tz = drafted.tz.clone();
                    fields.machine = drafted.computer.clone();
                    // The name that the form made is moved clear of an Automation that was taken out and left its runs under it, as the draft was where the history was read before it was made: the
                    // history may have come after. A name that the person changed is theirs.
                    if fields.name == drafted.name {
                        fields.name = free_name(&fields.name, &self.schedule_names_held());
                    }
                }
                Pick::AddSchedule(fields)
            }
        };
        // The form is put away for the write, and kept until the write is told: a file that cannot be written puts it back as it was (`schedule_unsaved_back`).
        let form = &self.schedules.form;
        let unsaved = Unsaved { editing: form.editing.clone(), draft, opened: form.opened.clone(), zone: form.zone.clone(), drafted: form.drafted.clone(), more: form.more, base: form.base.clone() };
        self.schedule_close_form(window, cx);
        self.schedules.form.unsaved = Some(unsaved);
        self.pick(pick, cx);
    }

    /// The write of a Save did not go through: the form that was put away for it is open again with what it held, the words that were typed and, for a draft from a message, what it asks and where it runs, and
    /// a way out of it still asks before it throws them away. What the config says is as it was, and the page says why (`fail`, told by the shell right after). Nothing happens where no Save is waiting for the
    /// write, or where a form is open already.
    pub(crate) fn schedule_unsaved_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.schedule_put_back(window, cx);
    }

    /// The write of a Save found that the Automation was not what the form stood on, and `moved` says where it stands in the file (`Change::UpdateScheduleFrom`; the shell tells it right after `fail`). The form
    /// is open again as for any write that failed, and then brought up to date as a Save that finds the entry changed brings it (`schedule_late_against`): what the other change did is in the form where the
    /// person left a thing alone, what they typed stays, and the lines of what changed are told over what Save would change. The line that the page says besides (`fail`) is not said twice. Whatever the
    /// other change was, the form now stands on the entry as the file has it, so the next Save is asked against that and is written unless the entry moved again.
    pub(crate) fn schedule_refused_back(&mut self, moved: &crate::config_edit::Moved, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.schedule_put_back(window, cx) else { return };
        // The copy that the window has of the config may be older than the file the write read: from here the write decides.
        self.schedules.form.writer_decides = true;
        if self.schedule_late_against(moved.now.clone(), &draft, window, cx) {
            self.problem = None;
            return;
        }
        // Nothing that the form says or writes differs between what the person typed and the file (they chose what the other change chose, or it was a thing that the form does not know): there is nothing to tell,
        // and the next Save is asked against the file as it stands.
        if let Some(now) = &moved.now {
            self.schedules.form.base = Some(now.clone());
        }
        cx.notify();
    }

    /// The form that was put away for a Save is open again with what it held (`Unsaved`), and the draft that it had is given back, to be told against what the entry says. None where no Save is waiting for the write,
    /// or a form is open already.
    fn schedule_put_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Draft> {
        let unsaved = self.schedules.form.unsaved.take()?;
        if self.schedules.form.open {
            return None;
        }
        let Unsaved { editing, draft, opened, zone, drafted, more, base } = unsaved;
        self.schedule_open_form(editing, draft.clone(), zone, window, cx);
        let form = &mut self.schedules.form;
        form.drafted = drafted;
        form.opened = opened;
        form.more = more;
        // The entry that the Save was asked against, and not the window's copy of the moment (it is the same unless the poll has brought a newer one in between).
        form.base = base;
        cx.notify();
        Some(draft)
    }

    /// Whether a Save of a change finds that the Automation is no longer what the form was opened on, so that it is not to go on: someone else changed it, or took it out, after the form opened (a hand on the file,
    /// another window, an agent's card that was said yes to). Writing would put the person's whole form over what they never saw, and closing the form would lose what they typed, so neither happens. A change that
    /// the form says or writes brings the form up to date: what the other change did to a thing that the person left alone is in the form, the person's own words stay (`rebase::rebase`), the lines of what the other
    /// change did are told over what Save would change now (`Meanwhile`), and the page is taken to them. That Save writes nothing; the next one does, once it has been read. An entry that was taken out is told so, and
    /// the form stays as it is. What the other change left to the file (a switch, a zone, a Computer, a limit) is not asked about: Save writes none of it. Never for a new Automation, nor for one that the config's
    /// reader had refused (it has no entry to compare). This asks the window's copy of the config, which the shell brings up to date a second after the file changes; a change that came in that second is
    /// found by the write itself, which asks the file (`Change::UpdateScheduleFrom`) and gives the form back as `schedule_refused_back`.
    fn schedule_late(&mut self, draft: &Draft, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let form = &self.schedules.form;
        // After a write found the entry moved, the form stands on what the file said then, which the window's copy may not have caught up with: the write is what decides, as it did.
        if form.writer_decides {
            return false;
        }
        let Some(name) = form.editing.as_deref() else { return false };
        let now = self.config.schedules.list.iter().find(|one| one.name == name).cloned();
        self.schedule_late_against(now, draft, window, cx)
    }

    /// `schedule_late` against the entry as it stands now: `now`, which is none where there is none of that name any more.
    fn schedule_late_against(&mut self, now: Option<ScheduleConfig>, draft: &Draft, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let form = &self.schedules.form;
        let (Some(_), Some(was)) = (form.editing.as_deref(), form.base.as_ref()) else { return false };
        let late = match now {
            Some(now) if now == *was => return false,
            Some(now) => match rebase::rebase(was, &form.opened, draft, &now) {
                Some(rebased) => Some((now, rebased)),
                None => return false,
            },
            None => None,
        };
        let form = &mut self.schedules.form;
        form.note = None;
        form.leaving = false;
        match late {
            None => form.meanwhile = Some(Meanwhile::Gone),
            Some((now, rebased)) => {
                form.zone = now.zone().unwrap_or_else(|_| Zone::local());
                form.base = Some(now.clone());
                *form.card.borrow_mut() = None;
                // What the form opened on is the entry as it stands now, so that a way out of it asks only about what the person typed: the form says what an Edit of the entry would say, which is read back, and then what it is to say.
                form.fill(&Draft::of(&now), window, cx);
                form.opened = form.draft(cx);
                form.fill(&rebased.draft, window, cx);
                if form.kind == WhenKind::Typed || editing_has_options(&rebased.draft, true) {
                    form.more = true;
                }
                form.meanwhile = Some(Meanwhile::Changed(rebased.lines));
            }
        }
        self.bring_into_sight(Page::Schedules, MEANWHILE_ID);
        cx.notify();
        true
    }

    /// Delete takes two presses: the first (the list of the row) asks, and the row says what the second (its Delete) will do.
    pub(super) fn schedule_delete(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.schedules.form.sure.as_deref() == Some(name) {
            self.schedules.form.sure = None;
            self.pick(Pick::ForgetSchedule(name.to_string()), cx);
        } else {
            self.schedules.form.sure = Some(name.to_string());
        }
        cx.notify();
    }

    /// Keep: the question of a Delete is put away, and the automation stays.
    pub(super) fn schedule_keep(&mut self, cx: &mut Context<Self>) {
        self.schedules.form.sure = None;
        cx.notify();
    }

    /// "More options": the options of the form are shown, or put away again (and the keyboard goes back to the name if it was in a field
    /// of them, which is not on the screen any more).
    pub(super) fn schedule_toggle_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_in_a_field = self.schedule_has_keyboard(window, cx);
        self.schedules.form.more = !self.schedules.form.more;
        if was_in_a_field && !self.schedule_has_keyboard(window, cx) {
            let focus = self.schedules.form.name.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// The fields that are on the screen, in the order Tab goes through them: the order the form is drawn in.
    fn schedule_shown(&self, cx: &App) -> Vec<Entity<Field>> {
        let form = &self.schedules.form;
        let chips = !self.schedule_agent_list(&form.draft(cx)).is_empty();
        let mut shown = vec![form.name.clone(), form.about.clone()];
        shown.push(match form.starts {
            Starts::Agent => form.prompt.clone(),
            Starts::Command => form.command.clone(),
        });
        // Where no agent is here the start line is in the place of the chips, and where one is it is under "More options", which Tab reaches only while that is open.
        if form.starts == Starts::Agent && !chips {
            shown.push(form.agent.clone());
        }
        // The fields of the parts of the kind that is chosen, as they are drawn.
        match form.kind {
            WhenKind::Minutes => shown.push(form.minutes.clone()),
            WhenKind::Hourly | WhenKind::Typed => {}
            WhenKind::Daily | WhenKind::Weekdays | WhenKind::SomeDays => shown.push(form.time.clone()),
            WhenKind::Once => shown.extend([form.date.clone(), form.time.clone()]),
            WhenKind::FileChange => shown.push(form.glob.clone()),
        }
        shown.push(form.project.clone());
        if form.more {
            if form.starts == Starts::Agent && chips {
                shown.push(form.agent.clone());
            }
            shown.push(form.when.clone());
            shown.push(form.check.clone());
        }
        shown
    }

    /// The kind of time was chosen from the list: the words follow it (`Once` begins tomorrow, as `Once` did when it was a pill), and `Type it yourself` opens the
    /// place where the words are typed.
    pub(super) fn schedule_pick_kind(&mut self, kind: WhenKind, window: &mut Window, cx: &mut Context<Self>) {
        let was_in_a_field = self.schedule_has_keyboard(window, cx);
        let form = &mut self.schedules.form;
        // Choosing the kind that the form has already is an answer to what a draft from a message asked of the time, or what a message left unsettled in the time of the Automation that it changes: the person chose it.
        let asked = form.time_left.is_some() || form.drafted.as_ref().is_some_and(|drafted| drafted.time_asked);
        form.time_answered();
        if form.kind == kind {
            if asked {
                cx.notify();
            }
            return;
        }
        form.note = None;
        form.kind = kind;
        match kind {
            WhenKind::Typed => form.more = true,
            WhenKind::Once if form.date.read(cx).text().trim().is_empty() => {
                let day = tomorrow(&form.zone, unix_now());
                form.date.update(cx, |field, cx| field.preset(&day, window, cx));
            }
            _ => {}
        }
        form.write_when(window, cx);
        // A field that was in sight and is not any more (the minutes of the kind that was) gives the keyboard back to the name.
        if was_in_a_field && !self.schedule_has_keyboard(window, cx) {
            let focus = self.schedules.form.name.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// A day of `Some days` was pressed: it is in the words, or it is not.
    pub(super) fn schedule_toggle_day(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.schedules.form;
        form.days ^= 1 << ix;
        form.time_answered();
        form.write_when(window, cx);
    }

    /// Whether the keyboard is in a field of the form.
    pub(super) fn schedule_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.schedules.form.open && self.schedule_shown(cx).into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Escape in a field of the form empties it (Command Z brings the words back); in an empty one it puts the form away, asking first if words were typed in it, and not the settings.
    /// On the question it is `Keep editing`.
    pub(super) fn schedule_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.schedules.form.leaving {
            self.schedule_keep_editing(cx);
            return;
        }
        let typed = self.schedule_shown(cx).into_iter().find(|field| field.read(cx).focus.is_focused(window) && !field.read(cx).text().is_empty());
        match typed {
            Some(field) => field.update(cx, |field, cx| field.erase(window, cx)),
            None => self.schedule_cancel(window, cx),
        }
    }

    /// Tab goes to the next field of the form that is on the screen, and Shift-Tab to the one before it.
    pub(super) fn schedule_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.schedule_shown(cx);
        let at = fields.iter().position(|field| field.read(cx).focus.is_focused(window)).unwrap_or(0);
        let to = &fields[if back { (at + fields.len() - 1) % fields.len() } else { (at + 1) % fields.len() }];
        let focus = to.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// A chip of a known project: the folder is written into the field under the chips as it is typed (`~/app`).
    fn schedule_pick_project(&mut self, shown: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.schedules.form.project.update(cx, |field, cx| field.preset(shown, window, cx));
    }

    /// `Choose…`: the system's dialog for a folder (a script answers it with `answer_paths`), and what it answers is written the same way.
    fn schedule_choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    let home = crate::procinfo::home();
                    let shown = projects::shown(&path, home.as_deref());
                    this.schedule_pick_project(&shown, window, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

impl SettingsView {
    /// Types into a field of the form of an Automation as a script does (the step `settingsautomation`, b893) and as the window tests do: `name`, `when`, `project`,
    /// the fields of the parts of a time (`minutes`, `time`, `date`, `glob`),
    /// `agent` (the start line), `prompt`, `command`, `check` (the free check under More options) or `about` (what it is for). What was in the field is replaced, so no text empties it. False for a field that the form has not, and nothing is
    /// typed: a typo in a scene is a line on stderr, not a panic that takes the app down.
    pub fn type_schedule(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A start line is under More options where agents are chips, so it is opened for the line that is typed.
        let opens_more = match which {
            "agent" => !text.is_empty() && !self.schedule_agent_list(&self.schedules.form.draft(cx)).is_empty(),
            // The words of a time that a kind says are shown by the kind; the ones that none says are shown where they are typed.
            "when" => !text.trim().is_empty() && schedule_when::read(text).is_none(),
            // The check is under More options, which is opened for the one that is typed.
            "check" => !text.trim().is_empty(),
            _ => false,
        };
        let form = &mut self.schedules.form;
        let field = match which {
            "name" => form.name.clone(),
            "when" => form.when.clone(),
            "project" => form.project.clone(),
            "agent" => form.agent.clone(),
            "prompt" => form.prompt.clone(),
            "command" => form.command.clone(),
            "check" => form.check.clone(),
            "about" => form.about.clone(),
            "minutes" => form.minutes.clone(),
            "time" => form.time.clone(),
            "date" => form.date.clone(),
            "glob" => form.glob.clone(),
            _ => return false,
        };
        if opens_more {
            form.more = true;
        }
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
        true
    }
}

#[cfg(test)]
mod once_tests;
#[cfg(test)]
mod hint_tests;
#[cfg(test)]
mod names_folded_tests;
#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod about_tests;
#[cfg(test)]
mod leave_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod changes_tests;
#[cfg(test)]
mod rebase_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn msk() -> Zone {
        Zone::fixed("MSK", 3 * 3600)
    }

    /// Thursday 2025-10-09, a quarter to noon on the clock of Moscow.
    const NOW: i64 = 1_760_000_000;

    fn draft(name: &str, when: &str) -> Draft {
        Draft { name: name.into(), when: when.into(), starts: Starts::Command, command: "make".into(), ..Draft::blank() }
    }

    #[test]
    // Mended to the NEW fact (his A1455: up to three upcoming runs, the scheduler's own number), not loosened: the form tells three times, not five.
    fn a_time_on_the_clock_says_its_next_three_runs_on_the_clock_of_its_zone() {
        let WhenCheck::Times(times) = check_when("daily 09:00", &msk(), NOW) else { panic!("a time on the clock") };
        assert_eq!(times.len(), 3);
        assert!(times[0].starts_with("Fri 2025-10-10 09:00 +03:00") && times[0].ends_with("(in 21h 6m)"), "{times:?}");
        assert!(times[2].starts_with("Sun 2025-10-12 09:00 +03:00"), "{times:?}");
        let WhenCheck::Times(often) = check_when("  every 30m ", &msk(), NOW) else { panic!("a time on the clock") };
        assert!(often[0].ends_with("(in 30m)") && often[1].ends_with("(in 1h)"), "{often:?}");
    }

    #[test]
    fn what_is_not_a_time_is_said_in_a_sentence_that_says_what_to_try_and_an_event_has_no_time() {
        assert_eq!(check_when("", &msk(), NOW), WhenCheck::Empty);
        assert_eq!(check_when("   ", &msk(), NOW), WhenCheck::Empty);
        let WhenCheck::Wrong(why) = check_when("sometimes", &msk(), NOW) else { panic!("not a schedule") };
        assert_eq!(why, "\"sometimes\" is not a time. Try every 30m or weekdays 09:00.");
        let WhenCheck::Wrong(why) = check_when("every 30x", &msk(), NOW) else { panic!("not a schedule") };
        assert!(why.starts_with("\"every 30x\": ") && why.contains("is not a unit") && !why.contains("column"), "the reader's words, without its column: {why}");
        let WhenCheck::Wrong(why) = check_when("every", &msk(), NOW) else { panic!("not a schedule") };
        assert!(why.contains("how often"), "{why}");
        assert_eq!(
            check_when("on file_changed \"src/**\"", &msk(), NOW),
            WhenCheck::Event("When files that match src/** change and are quiet for 30 seconds".to_string())
        );
        assert_eq!(
            check_when("on agent_done \"duo/builder\"", &msk(), NOW),
            WhenCheck::Event("When builder of duo is done".to_string())
        );
    }

    /// An agent's field was offered `cargo test` and `git status -sb` among `claude`, `codex` and `omp`: a pill is of the kind chosen. Mended to the
    /// NEW fact of build140 (t2), not loosened: the agents are no pills any more but the chips of the ones that are here (`schedule_agents`), so
    /// the pills of what starts are commands only, and an agent's field has none under it.
    #[test]
    fn the_picks_of_what_to_start_are_those_of_the_kind_that_is_asked_for_and_the_agents_are_chips_not_picks() {
        let commands: Vec<Aim> = QUICK_AIMS.iter().map(|&(_, aim)| aim).filter(|aim| aim.is_for(&Starts::Command)).collect();
        assert!(commands.len() >= 2, "a command's field is offered some: {commands:?}");
        assert!(commands.iter().all(|aim| matches!(aim, Aim::Command(_))), "a command's field is offered what is not its own: {commands:?}");
        let agents: Vec<Aim> = QUICK_AIMS.iter().map(|&(_, aim)| aim).filter(|aim| aim.is_for(&Starts::Agent)).collect();
        assert!(agents.is_empty(), "the field of an agent has no pill under it, its chips are over it: {agents:?}");
        assert!(QUICK_AIMS.iter().all(|(_, aim)| matches!(aim, Aim::Command(_))), "no agent word is a guess in the table any more");
        // A pick of a kind makes a draft of that kind, so the pills that are shown after a click are the ones of what it chose.
        for (_, aim) in QUICK_AIMS {
            assert!(aim.is_for(&Draft::blank().aiming(aim).starts), "{aim:?}");
        }
    }

    /// What the reader says of a time it cannot read, and what a person is told in its place: the time as it was typed, and what to try.
    #[test]
    fn a_time_that_cannot_be_read_is_told_in_one_sentence_with_two_to_try_and_without_the_readers_column() {
        let told = |when: &str| unread_time(when, &Spec::parse(when).expect_err("not a time"));
        // The reader's own sentence names a column and lists the whole grammar: that is what was on the page.
        assert!(Spec::parse("sometimes").unwrap_err().to_string().starts_with("column 1: `sometimes` does not start a schedule: every, daily"));
        for (typed, said) in [
            ("sometimes", "\"sometimes\" is not a time. Try every 30m or weekdays 09:00."),
            ("  sometimes soon ", "\"sometimes soon\" is not a time. Try every 30m or weekdays 09:00."),
            ("tomorrow", "\"tomorrow\" is not a time. Try every 30m or weekdays 09:00."),
        ] {
            assert_eq!(told(typed), said);
        }
        // Any other mistake keeps the reader's words, which say what is wrong: the time before them, and no column.
        for (typed, part) in [("every 30x", "is not a unit"), ("daily 9am", "is not a time of day"), ("every 30", "a unit is missing")] {
            let said = told(typed);
            assert!(said.starts_with(&format!("\"{typed}\": ")) && said.contains(part) && said.ends_with('.') && !said.contains("column"), "{said}");
        }
    }

    #[test]
    fn a_draft_is_refused_for_what_the_reader_of_the_config_would_refuse_it_for() {
        let others = vec!["Nightly".to_string(), "docs".to_string()];
        assert_eq!(draft("tidy", "daily 09:00").problem(&others), None);
        assert_eq!(draft("", "daily 09:00").problem(&others).as_deref(), Some("It needs a name"));
        assert_eq!(draft("  ", "daily 09:00").problem(&others).as_deref(), Some("It needs a name"));
        assert!(draft("a-name-of-more-than-twenty-characters", "daily 09:00").problem(&others).is_some_and(|why| why.contains("20 characters")));
        // A name is another's however it is cased or spaced, and a name with spaces is one word to the reader.
        assert_eq!(draft("nightly", "daily 09:00").problem(&others).as_deref(), Some("An automation called nightly is there already"));
        assert_eq!(draft(" Docs ", "daily 09:00").problem(&others).as_deref(), Some("An automation called Docs is there already"));
        assert_eq!(draft("tidy up", "daily 09:00").problem(&["tidy-up".to_string()]).as_deref(), Some("An automation called tidy-up is there already"));
        assert_eq!(draft("tidy", "").problem(&others).as_deref(), Some("It needs a time"));
        assert_eq!(
            draft("tidy", "sometimes").problem(&others).as_deref(),
            Some("Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00.")
        );
        let agent = Draft { starts: Starts::Agent, ..draft("tidy", "daily 09:00") };
        assert_eq!(agent.problem(&others).as_deref(), Some("It needs an agent to start"));
        let command = Draft { command: " ".into(), ..draft("tidy", "daily 09:00") };
        assert_eq!(command.problem(&others).as_deref(), Some("It needs a command to run"));
    }

    #[test]
    fn a_draft_writes_only_what_its_kind_of_schedule_has_and_nothing_that_is_blank() {
        let command = Draft { project: " ~/app ".into(), agent: "left over".into(), prompt: "left over".into(), queue: true, ..draft(" nightly ", " daily 03:00 ") };
        assert_eq!(
            command.fields(),
            ScheduleFields { name: "nightly".into(), when: "daily 03:00".into(), command: Some("make".into()), project: Some("~/app".into()), queue: true, ..Default::default() },
            "what a command has no use for is not written, and the words are trimmed"
        );
        let agent = Draft { starts: Starts::Agent, agent: "claude".into(), prompt: "Review it.".into(), command: "left over".into(), ..draft("review", "weekdays 09:00") };
        assert_eq!(
            agent.fields(),
            ScheduleFields { name: "review".into(), when: "weekdays 09:00".into(), agent: Some("claude".into()), prompt: Some("Review it.".into()), ..Default::default() }
        );
        assert_eq!(Draft { prompt: "  ".into(), starts: Starts::Agent, agent: "codex".into(), ..draft("x", "every 1h") }.fields().prompt, None, "a blank is not a word");
    }

    #[test]
    fn what_a_schedule_of_the_config_says_is_what_the_form_opens_with() {
        let text = "[[schedule]]\nname = \"build\"\nwhen = \"weekdays 18:30\"\ncommand = \"make\"\nproject = \"~/app\"\non_overlap = \"queue\"\n[[schedule]]\nname = \"review\"\nwhen = \"daily 09:00\"\nagent = \"claude\"\nprompt = \"Review it.\"\n";
        let list = config::Config::parse(text).unwrap().schedules.list;
        let command = Draft::of(&list[0]);
        assert_eq!((command.starts.clone(), command.command.as_str(), command.project.as_str(), command.queue), (Starts::Command, "make", "~/app", true));
        // Mended to the NEW fact of build171 (f1), not loosened: an agent that is the bare program of a card is the CHIP that is lit and nothing is typed for it; the start line
        // holds only what a chip cannot say (flags, a path, a word that no card names), and the program that runs is the one or the other (`agent_line`).
        let agent = Draft::of(&list[1]);
        assert_eq!(
            (agent.starts.clone(), agent.agent.as_str(), agent.agent_pick.as_str(), agent.agent_line(), agent.prompt.as_str(), agent.queue),
            (Starts::Agent, "", "claude", "claude", "Review it.", false)
        );
        let flagged = config::Config::parse("[[schedule]]\nname = \"fast\"\nwhen = \"daily 09:00\"\nagent = \"codex --profile fast\"\n").unwrap().schedules.list;
        let flagged = Draft::of(&flagged[0]);
        assert_eq!((flagged.agent.as_str(), flagged.agent_pick.as_str()), ("codex --profile fast", ""), "flags are the start line, and no chip is chosen for them");
        // What is opened is what is written back: a change that changes nothing writes the same keys.
        assert_eq!(command.fields(), ScheduleFields { name: "build".into(), when: "weekdays 18:30".into(), command: Some("make".into()), project: Some("~/app".into()), queue: true, ..Default::default() });
        assert_eq!(agent.fields().agent.as_deref(), Some("claude"));
        assert_eq!(flagged.fields().agent.as_deref(), Some("codex --profile fast"));
    }

    /// Mended to the NEW fact of build171 (f2), not loosened: there are no pills for the time any more (`QUICK_TIMES` is gone): each KIND of time writes, from what it begins
    /// with, a time that the reader of the config keeps, and only the one for files is an event. The pills that are left are the commands, which are still told apart.
    #[test]
    fn every_time_a_kind_writes_is_one_the_reader_of_the_config_keeps_and_the_pills_left_are_told_apart() {
        let begins = Parts { date: "2031-06-15".into(), ..Parts::default() };
        let mut events: Vec<&str> = Vec::new();
        for kind in schedule_when::KINDS.into_iter().filter(|kind| *kind != WhenKind::Typed) {
            let when = schedule_when::compose(kind, &begins).unwrap_or_else(|wrong| panic!("{}: {wrong:?}", kind.words()));
            let spec = Spec::parse(&when).unwrap_or_else(|error| panic!("{}: `{when}` is not a schedule: {error}", kind.words()));
            if spec.is_event() {
                events.push(kind.words());
            }
        }
        assert_eq!(events, ["On file change"], "the one for files is an event, the others are times on the clock");
        let names: std::collections::HashSet<&str> = schedule_when::KINDS.iter().map(|kind| kind.words()).collect();
        assert_eq!(names.len(), schedule_when::KINDS.len(), "the list says each kind in words of its own");
        let aims: std::collections::HashSet<&str> = QUICK_AIMS.iter().map(|(id, _)| *id).collect();
        assert_eq!(aims.len(), QUICK_AIMS.len());
        let said: Vec<&str> = QUICK_AIMS.iter().map(|(_, aim)| aim.words()).collect();
        // Mended to the new fact (build140, t2): the words `claude`, `codex` and `omp` are the chips of the agents that are here, not pills.
        assert_eq!(said, ["cargo test", "git status -sb"]);
    }

    #[test]
    fn a_pill_changes_the_one_thing_it_is_for_and_is_the_one_picked_while_that_is_what_is_typed() {
        let typed = Draft { prompt: "Review it.".into(), project: "~/app".into(), queue: true, ..draft("tidy", "every 30m") };
        // A time leaves the rest as it was.
        let daily = typed.clone().at("daily 09:00");
        assert_eq!((daily.when.as_str(), daily.name.as_str(), daily.command.as_str(), daily.project.as_str(), daily.queue), ("daily 09:00", "tidy", "make", "~/app", true));
        // What starts is the kind and the one field of that kind; what the other kind had typed stays, for when it is asked for again.
        // Mended to the NEW fact of build171 (f1), not loosened: an agent is CHOSEN (`agent_pick`, the chip) and no start line is typed for it, so what it starts is `agent_line`.
        let agent = typed.clone().aiming(Aim::Agent("codex"));
        assert_eq!((agent.starts.clone(), agent.agent_line(), agent.agent.as_str(), agent.command.as_str(), agent.prompt.as_str()), (Starts::Agent, "codex", "", "make", "Review it."));
        let command = agent.clone().aiming(Aim::Command("cargo test"));
        assert_eq!((command.starts.clone(), command.command.as_str(), command.agent_line()), (Starts::Command, "cargo test", "codex"));
        assert_eq!(command.fields().agent, None, "what a command has no use for is not written");
        // The pill of what is typed is the one picked, by its words and not by the kind alone.
        assert!(command.aims_at(Aim::Command("cargo test")) && !command.aims_at(Aim::Command("git status -sb")));
        assert!(!command.aims_at(Aim::Agent("codex")), "an agent that was typed before is not what starts now");
        assert!(agent.aims_at(Aim::Agent("codex")) && !agent.aims_at(Aim::Agent("claude")));
        assert!(Draft { command: " cargo test ".into(), ..command }.aims_at(Aim::Command("cargo test")), "spaces are not words");
    }

    #[test]
    fn every_template_makes_a_form_that_can_be_saved_as_it_is_and_says_what_its_card_says() {
        let ids: std::collections::HashSet<&str> = TEMPLATES.iter().map(|template| template.id).collect();
        assert_eq!(ids.len(), TEMPLATES.len(), "scripts know a card by its id");
        for template in &TEMPLATES {
            let made = template.draft();
            assert_eq!(made.problem(&[]), None, "{}: the reader of the config would refuse it", template.title);
            assert!(made.name.chars().count() <= config::MOST_SCHEDULE_NAME && !made.name.contains(' '), "{}: {}", template.title, made.name);
            assert!(made.aims_at(template.aim), "{}", template.title);
        }
        let said: Vec<String> = TEMPLATES.iter().map(|template| when_words(template.when)).collect();
        assert_eq!(said, ["Every weekday at 09:00", "Every day at 02:00", "Every 2 hours", "Every Friday at 17:00"]);
        let triage = TEMPLATES[0].draft();
        assert_eq!(
            triage.fields(),
            ScheduleFields {
                name: "morning-triage".into(),
                when: "weekdays 09:00".into(),
                agent: Some("claude".into()),
                prompt: Some("Summarize open PRs and failing checks".into()),
                ..Default::default()
            },
            "an agent is asked what the card says the schedule is for"
        );
        let sweep = TEMPLATES[1].draft();
        assert_eq!(
            sweep.fields(),
            ScheduleFields { name: "nightly-test-sweep".into(), when: "daily 02:00".into(), command: Some("cargo test".into()), ..Default::default() },
            "a command is only run, and the folder is the one thing a card cannot know"
        );
    }
}
