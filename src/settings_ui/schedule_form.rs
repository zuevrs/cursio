//! The form of a schedule, on the Schedules page: New automation at the top of the page, and Edit on an open row of it. A schedule
//! is made, changed and taken out here as a `[[schedule]]` of the config file, with what else the file says left as it is.
//!
//! The form asks four things: a name, when (with its times to pick from, as words), what to run, and a folder. What is typed is
//! checked as it is typed: under the field for the time (`when`) one line says when it comes next, or what is wrong with it in
//! one sentence (`unread_time`, from what `schedule::Spec::parse` says). Everything else is under "More options": the first message
//! an agent is asked, the next five times on the clock of the schedule, and what to do when a run is due while the one before it
//! goes on. A schedule that the config's reader would leave out is not saved (the form says why, and `config_edit` refuses it again if
//! this check and the reader ever differ). Nothing here starts anything: Save only writes the file.
//!
//! The rules and the text sit in `Draft` and `check_when`, plain values with tests; the window code below them only
//! draws a `Draft` and hands what was typed to them. So are the pills under the fields (`QUICK_TIMES`, `QUICK_AIMS`: one click
//! writes a time, or the command that is run) and the templates of the empty page (`TEMPLATES`): each is data that makes a `Draft`.
//! The agents are chips over the field of the agent (`schedule_agents`: the agents that are here, the same list as the `+` menu has); a
//! press writes the program that starts one, the word can be typed over for anything else, and a word that no card names is told under
//! the field (`schedule_agent_word::agent_note`), as `cursio schedule list` tells it.

use super::*;
use super::schedule_agents::{self, AgentChip};
use crate::config::{Overlap, ScheduleConfig};
use crate::config_edit::ScheduleFields;
use crate::schedule::{self, Spec};
use crate::schedule_agent_word::agent_note;
use crate::schedule_words::{unix_now, when_words};
use crate::elapsed::span_fine;
use crate::zone::{DAY, Zone, civil_from_days};
use gpui_kit::App;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};

/// How many of the next times of a `when` the form lists.
const NEXT_TIMES: usize = 5;

/// The width of the fields that hold one word (a name, an agent), beside the one that holds a sentence.
const FORM_NAME: f32 = 190.0;

/// Under this width of the window Name and When are on two lines (b927): side by side Name keeps `FORM_NAME` and the time is left what is over, about
/// 130 points at 410, where the one moment that the pill `Once` writes (`at 2026-11-06 09:00`) was cut to `at 2026-11-06 09:0`. From it the time has
/// 240 points or more beside Name, and the two stand in one row as they did.
const TWO_LINES_UNDER: f32 = 520.0;

/// The line under the buttons keeps its height when it has nothing to say, so that the card does not jump as one types.
const NOTE_HEIGHT: f32 = 17.0;

/// What the choice between Skip and Wait is asked as: it is about a run that comes due while the one before it is still going.
const OVERLAP_ASK: &str = "If the last run is not done:";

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
            Aim::Agent(agent) => format!("Starts {agent}"),
            Aim::Command(command) => format!("Runs {command}"),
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
    project: String,
    agent: String,
    prompt: String,
    command: String,
    starts: Starts,
    queue: bool,
}

impl Draft {
    /// What a new schedule begins as: an agent, skipping a run that is due while the one before it goes on.
    fn blank() -> Draft {
        Draft {
            name: String::new(),
            when: String::new(),
            project: String::new(),
            agent: String::new(),
            prompt: String::new(),
            command: String::new(),
            starts: Starts::Agent,
            queue: false,
        }
    }

    /// What a schedule of the config says, to be changed.
    fn of(schedule: &ScheduleConfig) -> Draft {
        let starts = match schedule.command_text() {
            Some(_) => Starts::Command,
            None => Starts::Agent,
        };
        let text = |said: Option<&str>| said.unwrap_or_default().to_string();
        Draft {
            name: schedule.name.clone(),
            when: schedule.when.clone(),
            project: text(schedule.project_dir()),
            agent: text(schedule.agent_name()),
            prompt: text(schedule.prompt_text()),
            command: text(schedule.command_text()),
            starts,
            queue: schedule.on_overlap == Overlap::Queue,
        }
    }

    /// The same draft at this time.
    fn at(self, when: &str) -> Draft {
        Draft { when: when.to_string(), ..self }
    }

    /// The same draft starting this: the kind of it, and the one field of that kind. What the other kind has typed in its fields
    /// stays, for when that kind is asked for again, and `fields` leaves it out of what is written.
    fn aiming(self, aim: Aim) -> Draft {
        match aim {
            Aim::Agent(agent) => Draft { starts: Starts::Agent, agent: agent.to_string(), ..self },
            Aim::Command(command) => Draft { starts: Starts::Command, command: command.to_string(), ..self },
        }
    }

    /// Whether it starts this already, which the pill of it says by being the one that is picked.
    fn aims_at(&self, aim: Aim) -> bool {
        match (aim, &self.starts) {
            (Aim::Agent(agent), Starts::Agent) => self.agent.trim() == agent,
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
                fields.agent = some(&self.agent);
                fields.prompt = some(&self.prompt);
                fields.project = some(&self.project);
            }
            Starts::Command => {
                fields.command = some(&self.command);
                fields.project = some(&self.project);
            }
        }
        fields
    }

    /// What is wrong with it, in a line, or nothing when the config's reader would keep it. `others` are the names of the other
    /// schedules there are.
    fn problem(&self, others: &[String]) -> Option<String> {
        let name = config::rig_word(&self.name);
        if name.is_empty() {
            return Some("It needs a name".to_string());
        }
        if name.chars().count() > config::MOST_SCHEDULE_NAME {
            return Some(format!("The name is the front of the names of its panes: {} characters at most", config::MOST_SCHEDULE_NAME));
        }
        if others.iter().any(|other| config::rig_word(other).to_lowercase() == name.to_lowercase()) {
            return Some(format!("An automation called {name} is there already"));
        }
        if self.when.trim().is_empty() {
            return Some("It needs a time".to_string());
        }
        if let Err(error) = Spec::parse(&self.when) {
            return Some(format!("Not read: {}", unread_time(&self.when, &error)));
        }
        match self.starts {
            Starts::Agent if self.agent.trim().is_empty() => Some("It needs an agent to start".to_string()),
            Starts::Command if self.command.trim().is_empty() => Some("It needs a command to run".to_string()),
            _ => None,
        }
    }

    /// `problem`, and the one thing that only the clock knows: a moment (`at 2026-11-06 09:00`) that has gone by, or is more than ten years ahead,
    /// on the clock of `zone` as of `now`. The reader of the config keeps a moment that has gone by (an entry that ran stays in the file), so the
    /// form is where one that was never to run is refused.
    pub(super) fn problem_as_of(&self, others: &[String], zone: &Zone, now: i64) -> Option<String> {
        if let Some(problem) = self.problem(others) {
            return Some(problem);
        }
        Spec::parse_as_of(&self.when, now, zone).err().map(|error| format!("Not read: {}", unread_time(&self.when, &error)))
    }
}

/// What the pill `Once` writes: tomorrow at 09:00 on the clock of `zone`, as `at 2026-11-06 09:00`, which a person then changes into the date and the
/// time that they want. It is always a moment that is still to come.
pub(super) fn once_when(zone: &Zone, now: i64) -> String {
    let (year, month, day) = civil_from_days(zone.local_of(now).div_euclid(DAY) + 1);
    format!("at {year:04}-{month:02}-{day:02} 09:00")
}

/// Whether what is typed in the field for the time is one moment, or begins to be (the pill of `Once` is lit by it).
fn is_a_moment(when: &str) -> bool {
    let word = when.split_whitespace().next().unwrap_or("");
    word.eq_ignore_ascii_case("at")
}

/// The times that one click puts in the field for the time: the id that scripts know the pill by, what the pill says, and what is
/// written. Each is a time that the reader of the config accepts (a test sees to it).
const QUICK_TIMES: [(&str, &str, &str); 5] = [
    ("30m", "Every 30m", "every 30m"),
    ("hourly", "Hourly", "every 1h"),
    ("daily", "Daily 09:00", "daily 09:00"),
    ("weekdays", "Weekdays 09:00", "weekdays 09:00"),
    ("change", "On file change", "on file_changed \"src/**\""),
];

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
        title: "Morning triage",
        name: "morning-triage",
        when: "weekdays 09:00",
        aim: Aim::Agent("claude"),
        about: "Summarize open PRs and failing checks",
    },
    Template {
        id: "tests",
        title: "Nightly test sweep",
        name: "nightly-test-sweep",
        when: "daily 02:00",
        aim: Aim::Command("cargo test"),
        about: "Run the tests overnight, flag failures",
    },
    Template {
        id: "health",
        title: "Repo health check",
        name: "repo-health-check",
        when: "every 2h",
        aim: Aim::Command("git status -sb"),
        about: "Check uncommitted and unpushed work",
    },
    Template {
        id: "changelog",
        title: "Weekly changelog",
        name: "weekly-changelog",
        when: "weekly fri 17:00",
        aim: Aim::Agent("claude"),
        about: "Draft release notes from this week’s commits",
    },
];

impl Template {
    /// The form made from it. An agent is asked what the card says the schedule is for; a command is only run.
    fn draft(&self) -> Draft {
        let draft = Draft { name: self.name.to_string(), ..Draft::blank() }.at(self.when).aiming(self.aim);
        match self.aim {
            Aim::Agent(_) => Draft { prompt: self.about.to_string(), ..draft },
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
        format!("\"{when}\" is not a time. Try every 30m or weekdays 09:00.")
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
            schedule::upcoming(&spec, now, zone, NEXT_TIMES).into_iter().map(|at| format!("{}  (in {})", zone.show(at), span_fine(at - now))).collect(),
        ),
    }
}

/// What the form keeps between frames.
pub(super) struct ScheduleForm {
    /// Whether the form is on the page, and the schedule it changes (none: a new one).
    pub(super) open: bool,
    editing: Option<String>,
    name: Entity<Field>,
    when: Entity<Field>,
    project: Entity<Field>,
    agent: Entity<Field>,
    prompt: Entity<Field>,
    command: Entity<Field>,
    starts: Starts,
    queue: bool,
    /// The clock the next times are told on: the zone the schedule names, or this computer's.
    zone: Zone,
    /// What a try to save said was wrong.
    note: Option<String>,
    /// The schedule whose Delete was pressed once: a second press takes it out.
    pub(super) sure: Option<String>,
    /// Whether "More options" is open.
    more: bool,
    /// Each change of a field is a new frame: the lines under the time follow what is typed.
    _watch: Vec<gpui_kit::Subscription>,
}

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

impl ScheduleForm {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> ScheduleForm {
        // The label over a field says what it is for and stays while it is filled; the hint inside is only an example of what goes in.
        let name = field("nightly-review", theme, window, cx);
        let when = field("every 30m, weekdays 09:00", theme, window, cx);
        let project = field("Optional, like ~/app", theme, window, cx);
        let agent = field("claude", theme, window, cx);
        let prompt = field("Optional", theme, window, cx);
        let command = field("make test", theme, window, cx);
        let watch = [&name, &when, &project, &agent, &prompt, &command]
            .into_iter()
            .map(|one| {
                cx.subscribe(one, |this, _, _: &FieldEvent, cx| {
                    this.schedules.form.note = None;
                    cx.notify();
                })
            })
            .collect();
        ScheduleForm {
            open: false,
            editing: None,
            name,
            when,
            project,
            agent,
            prompt,
            command,
            starts: Starts::Agent,
            queue: false,
            zone: Zone::local(),
            note: None,
            sure: None,
            more: false,
            _watch: watch,
        }
    }

    /// Every field, for the theme to be told of.
    pub(super) fn fields(&self) -> [&Entity<Field>; 6] {
        [&self.name, &self.when, &self.project, &self.agent, &self.prompt, &self.command]
    }

    /// The fields that are on the screen, in the order Tab goes through them.
    fn shown(&self) -> Vec<&Entity<Field>> {
        let mut shown = vec![&self.name, &self.when];
        match self.starts {
            Starts::Agent => shown.extend([&self.agent, &self.project]),
            Starts::Command => shown.extend([&self.command, &self.project]),
        }
        // The first message is under "More options", and is reached by Tab only while that is open.
        if self.more && self.starts == Starts::Agent {
            shown.push(&self.prompt);
        }
        shown
    }

    /// What is typed now.
    fn draft(&self, cx: &App) -> Draft {
        let text = |field: &Entity<Field>| field.read(cx).text().to_string();
        Draft {
            name: text(&self.name),
            when: text(&self.when),
            project: text(&self.project),
            agent: text(&self.agent),
            prompt: text(&self.prompt),
            command: text(&self.command),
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
        self.starts = draft.starts.clone();
        self.queue = draft.queue;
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
        if let Some(note) = agent_note(&draft.agent).filter(|_| draft.starts == Starts::Agent) {
            out.push_str(&format!("    agent says: {note}\n"));
        }
        out.push_str(&format!("    more options: {}\n", if self.more { "open" } else { "shut" }));
        out.push_str(&format!("    overlap asks: {OVERLAP_ASK} Skip | Wait\n"));
        if let Some(note) = &self.note {
            out.push_str(&format!("    note: {note}\n"));
        }
        out
    }
}

/// Whether the options under "More options" hold something the person set, so that a form that changes it shows them: a first
/// message, or a wait for the run that is going.
fn editing_has_options(draft: &Draft, editing: bool) -> bool {
    editing && (draft.queue || !draft.prompt.trim().is_empty())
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
        let Some(schedule) = self.config.schedules.list.iter().find(|one| one.name == name) else { return };
        let (draft, zone) = (Draft::of(schedule), schedule.zone().unwrap_or_else(|_| Zone::local()));
        // What the open row said is in the form now, so the row is put away.
        self.schedules.open = None;
        self.schedule_open_form(Some(name.to_string()), draft, zone, window, cx);
    }

    /// "Edit" on a row that the reader of the config refused: the form opens with its name and the words of its time that could not be
    /// read, to be put right. What else the entry says stays in the file, and Save writes the form's words over it.
    pub(super) fn schedule_edit_refused(&mut self, name: &str, when: &str, window: &mut Window, cx: &mut Context<Self>) {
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

    fn schedule_open_form(&mut self, editing: Option<String>, draft: Draft, zone: Zone, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.schedules.form;
        form.open = true;
        form.editing = editing;
        form.zone = zone;
        form.note = None;
        form.sure = None;
        // What the options hold is shown when the automation that is changed has it set; a new one has the defaults.
        form.more = editing_has_options(&draft, form.editing.is_some());
        form.fill(&draft, window, cx);
        let focus = form.name.read(cx).focus.clone();
        window.focus(&focus, cx);
        // The form is at the top of the page, where the click on a row was not.
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// Cancel: the form is put away with what was typed in it, and the keyboard is the window's again.
    pub(super) fn schedule_close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.schedules.form;
        form.open = false;
        form.editing = None;
        form.note = None;
        form.more = false;
        form.fill(&Draft::blank(), window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Save: what was typed is checked as the reader of the config would, and only what it would keep is written.
    pub(super) fn schedule_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.schedules.form.draft(cx);
        if let Some(why) = draft.problem_as_of(&self.other_schedules(), &self.schedules.form.zone, unix_now()) {
            self.schedules.form.note = Some(why);
            cx.notify();
            return;
        }
        let fields = draft.fields();
        let pick = match self.schedules.form.editing.clone() {
            Some(name) => Pick::UpdateSchedule { name, fields },
            None => Pick::AddSchedule(fields),
        };
        self.schedule_close_form(window, cx);
        self.pick(pick, cx);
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

    /// "More options": the options of the form are shown, or put away again (and the keyboard goes back to the window if it was in
    /// one of them, which is not on the screen any more).
    pub(super) fn schedule_toggle_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.schedules.form;
        form.more = !form.more;
        if !form.more && form.prompt.read(cx).focus.is_focused(window) {
            let focus = form.name.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Whether the keyboard is in a field of the form.
    pub(super) fn schedule_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.schedules.form.open && self.schedules.form.shown().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Escape in a field of the form empties it; in an empty one it puts the form away, and not the settings.
    pub(super) fn schedule_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.schedules.form.shown().into_iter().find(|field| field.read(cx).focus.is_focused(window) && !field.read(cx).text().is_empty()).cloned();
        match typed {
            Some(field) => field.update(cx, |field, cx| field.clear(window, cx)),
            None => self.schedule_close_form(window, cx),
        }
    }

    /// Tab goes to the next field of the form that is on the screen, and Shift-Tab to the one before it.
    pub(super) fn schedule_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.schedules.form.shown();
        let at = fields.iter().position(|field| field.read(cx).focus.is_focused(window)).unwrap_or(0);
        let to = fields[if back { (at + fields.len() - 1) % fields.len() } else { (at + 1) % fields.len() }];
        let focus = to.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// The top of the page: the line that has the button that makes a schedule at its right, or the form once it is open. The form
    /// has a title of its own (New automation, or Change and the name), so the button that opened it is not drawn over it: that was the
    /// same words twice. At the left of the line is the one sentence of a page that has none ("Nothing runs on its own yet."), or the
    /// word over the list that is under it.
    pub(super) fn schedule_top(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let top = div().flex_none().flex().flex_col().gap(px(12.0));
        if self.schedules.form.open {
            return top.child(self.schedule_form(window, cx));
        }
        let empty = self.config.schedules.list.is_empty() && self.config.schedules.problems.is_empty();
        let left = if empty {
            named(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(controls::MD))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(theme.text_dim)
                    .child(schedules::NOTHING_RUNS),
                || "schedules-empty".to_string(),
            )
        } else {
            div().flex_1().min_w_0().child(self.block_title("Your automations", ""))
        };
        // The button ends where the switches of the rows do: the room of one row at the right of it, as the title has at the left.
        top.child(named(
            div().flex().items_center().gap(px(12.0)).child(left).child(named(
                div().flex_none().pr(px(controls::MD)).child(named(
                    widgets::button("schedule-new", "New automation", Kind::Primary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_new(window, cx))),
                    || "schedule-new".to_string(),
                )),
                || "schedule-head-end".to_string(),
            )),
            || "schedule-head".to_string(),
        ))
    }

    /// A choice of the form that is a row of chips, one of them picked.
    fn schedule_chip(&self, id: &'static str, label: &'static str, chosen: bool, set: impl Fn(&mut SettingsView) + 'static, cx: &mut Context<Self>) -> AnyElement {
        named(
            widgets::chip(id, label, chosen, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.schedules.form.note = None;
                set(this);
                cx.notify();
            })),
            || id.to_string(),
        )
        .into_any_element()
    }

    /// A pill under a field of the form, drawn as a button (a tone behind its words, which a chip does not have at rest). A click
    /// changes what is typed, by `change`, and puts the result in the fields; the pill of what is typed already is drawn as picked.
    fn schedule_pill(
        &self,
        id: (&'static str, usize),
        name: String,
        label: &'static str,
        chosen: bool,
        change: impl Fn(Draft) -> Draft + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        named(
            Button::new(id)
                .label(label)
                .with_size(Size::Small)
                .h(px(26.0))
                .px(px(10.0))
                .flex_none()
                .text_size(px(12.5))
                .secondary()
                .selected(chosen)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let draft = change(this.schedules.form.draft(cx));
                    this.schedules.form.note = None;
                    this.schedules.form.fill(&draft, window, cx);
                    cx.notify();
                })),
            move || name,
        )
        .into_any_element()
    }

    /// The agents that are here, as the form offers them over the field of the agent: the list of the `+` menu (`catalogue::picking_order`, read
    /// as the Agents page has it), each with the program its card says starts it. Nothing for a form that runs a command, and nothing where no
    /// agent is here: the field is all there is then, as it was.
    fn schedule_agent_list(&self, draft: &Draft) -> Vec<AgentChip> {
        if draft.starts != Starts::Agent {
            return Vec::new();
        }
        let named = self.shown().default_chat_agent;
        schedule_agents::chips(self.catalogue_entries(), named.as_deref(), &|entry| self.catalogue_state(&entry.id))
    }

    /// One agent that is here, as a chip over the field of the agent: its mark, its name and, fainter, where it stands (the words of the `+` menu).
    /// A press writes the program that starts it into the field, as a pill writes a time, and the chip of the agent that is typed is picked. The
    /// field stays: a word typed over it is as good, and what is none of the cards' is told under it.
    fn schedule_agent_chip(&self, ix: usize, chip: &AgentChip, chosen: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let word = chip.word;
        let tile = 18.0;
        let mark = widgets::brand_tile(tile, widgets::tile_corner(tile), crate::mark::auto_rgb(&chip.name), crate::chat_ui::agent_list::face_of(&chip.name), None, theme);
        named(
            Button::new(("schedule-form-agent-chip", ix))
                .with_size(Size::Small)
                .h(px(26.0))
                .pl(px(4.0))
                .pr(px(10.0))
                .gap(px(6.0))
                .flex_none()
                .text_size(px(12.5))
                .secondary()
                .selected(chosen)
                .child(mark)
                .child(div().max_w(px(150.0)).truncate().child(SharedString::from(chip.name.clone())))
                .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(chip.state))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let draft = this.schedules.form.draft(cx).aiming(Aim::Agent(word));
                    this.schedules.form.note = None;
                    this.schedules.form.fill(&draft, window, cx);
                    cx.notify();
                })),
            move || format!("schedule-form-agent-chip-{word}"),
        )
        .into_any_element()
    }

    /// The chips of the open form, for tests and scripts: `agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in, lit)`, the lit one being
    /// the agent that is typed. Nothing while the form is shut, runs a command or has no agent to offer.
    pub(super) fn describe_agent_chips(&self, cx: &gpui_kit::App) -> String {
        let form = &self.schedules.form;
        if !form.open {
            return String::new();
        }
        let draft = form.draft(cx);
        let chips = self.schedule_agent_list(&draft);
        if chips.is_empty() {
            return String::new();
        }
        let told: Vec<String> = chips
            .iter()
            .map(|chip| format!("{} ({}, {}{})", chip.name, chip.word, chip.state, if schedule_agents::is_chosen(&draft.agent, chip) { ", lit" } else { "" }))
            .collect();
        format!("    agent chips: {}\n", told.join(" | "))
    }

    /// A field of the form with what it is called over it. The label stays when the field is filled, which the hint inside a field
    /// cannot do. The label is lined up with the words in the field, and scripts know it as `schedule-form-label-{key}`.
    fn schedule_labelled(&self, key: &'static str, label: &'static str, field: Stateful<Div>) -> Div {
        div().flex().flex_col().gap(px(4.0)).min_w_0().child(named(
            div().flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(label),
            move || format!("schedule-form-label-{key}"),
        )).child(field)
    }

    /// The card of the form: what it asks (a name, when, what to run, a folder) and, under "More options", the rest.
    fn schedule_form(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let form = &self.schedules.form;
        let draft = form.draft(cx);
        let check = check_when(&draft.when, &form.zone, unix_now());
        let problem = draft.problem_as_of(&self.other_schedules(), &form.zone, unix_now());
        // One click puts a time in the field for it, and one chooses what starts: the pill of what is typed already is the one picked.
        let pills = || div().flex().flex_wrap().items_center().gap(px(6.0));
        let times = pills()
            .children(QUICK_TIMES.iter().enumerate().map(|(ix, &(id, label, when))| {
                let (name, chosen) = (format!("schedule-form-time-{id}"), draft.when.trim() == when);
                self.schedule_pill(("schedule-form-time", ix), name, label, chosen, move |draft| draft.at(when), cx)
            }))
            // One moment, once: tomorrow at nine to begin with, written as the words the person changes (the date is the one thing that no
            // fixed pill can hold).
            .child({
                let once = once_when(&form.zone, unix_now());
                self.schedule_pill(("schedule-form-time", QUICK_TIMES.len()), "schedule-form-time-once".to_string(), "Once", is_a_moment(&draft.when), move |draft| draft.at(&once), cx)
            });
        // Only the picks of the kind that is chosen: commands under a command's field. An agent has no pill under its field: the agents that are here
        // are the chips over it.
        let has_aims = QUICK_AIMS.iter().any(|(_, aim)| aim.is_for(&form.starts));
        let aims = pills().children(QUICK_AIMS.iter().enumerate().filter(|(_, (_, aim))| aim.is_for(&form.starts)).map(|(ix, &(id, aim))| {
            let (name, chosen) = (format!("schedule-form-aim-{id}"), draft.aims_at(aim));
            self.schedule_pill(("schedule-form-aim", ix), name, aim.words(), chosen, move |draft| draft.aiming(aim), cx)
        }));
        // The agents that are here, over the field of the agent, and what is told of a word that none of the cards names under it.
        let here = self.schedule_agent_list(&draft);
        let chips = (!here.is_empty()).then(|| {
            pills().children(here.iter().enumerate().map(|(ix, chip)| {
                let chosen = schedule_agents::is_chosen(&draft.agent, chip);
                self.schedule_agent_chip(ix, chip, chosen, cx)
            }))
        });
        let unknown = agent_note(&draft.agent);
        let mono = SharedString::from(self.config.font.family.clone());
        let title = match &form.editing {
            Some(name) => format!("Change {name}"),
            None => "New automation".to_string(),
        };

        // Name over When under `TWO_LINES_UNDER` (the time is as wide as the form then), and beside it from there.
        let two_lines = f32::from(crate::scale::viewport(window).width) < TWO_LINES_UNDER;
        let name = self.schedule_labelled("name", "Name", self.text_box("schedule-form-name", &form.name, false, window, cx)).flex_none().w(px(FORM_NAME));
        let when = self
            .schedule_labelled("when", "When", self.text_box("schedule-form-when", &form.when, matches!(check, WhenCheck::Wrong(_)), window, cx))
            .when(two_lines, |when| when.w_full())
            .when(!two_lines, |when| when.flex_1());
        // Under the time: one line. It says when it comes next, what an event is, or what is wrong with it, and nothing while nothing
        // is typed (the field's own hint and the pills are the examples). The line keeps its height, so that the form does not jump as
        // one types.
        let (said_when, said_color) = match &check {
            WhenCheck::Empty => (None, theme.text_faint),
            WhenCheck::Wrong(why) => (Some(why.clone()), theme.danger),
            WhenCheck::Event(words) => (Some(words.clone()), theme.ok),
            WhenCheck::Times(times) => (times.first().map(|first| format!("Next: {first}")), theme.ok),
        };
        let checked = named(
            div()
                .id("schedule-form-when-check")
                .flex_none()
                .flex()
                .items_center()
                .min_h(px(NOTE_HEIGHT))
                .px(px(controls::MD))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(said_color)
                .when_some(said_when, |line, said| line.child(SharedString::from(said))),
            || "schedule-form-when-check".to_string(),
        );

        // What it starts.
        let starts = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("Starts"))
            .child(self.schedule_chip("schedule-form-starts-agent", "An agent", form.starts == Starts::Agent, |this| this.schedules.form.starts = Starts::Agent, cx))
            .child(self.schedule_chip("schedule-form-starts-command", "A command", form.starts == Starts::Command, |this| this.schedules.form.starts = Starts::Command, cx));
        let what = match form.starts {
            // The chips, the field with its label, and one line under it that keeps its height (as the line under the time does) so that the form
            // does not jump as a word is typed: it says something only of a word that no card names, and that the word is run as a command.
            Starts::Agent => div()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .children(chips)
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.0))
                        .child(self.schedule_labelled("agent", "Agent", self.text_box("schedule-form-agent", &form.agent, false, window, cx)).flex_none().w(px(FORM_NAME))),
                )
                .child(
                    div().flex_none().min_h(px(NOTE_HEIGHT)).when_some(unknown, |line, said| {
                        line.child(named(
                            div()
                                .id("schedule-form-agent-note")
                                .min_w_0()
                                .px(px(controls::MD))
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .text_color(theme.text_dim)
                                .child(said),
                            || "schedule-form-agent-note".to_string(),
                        ))
                    }),
                ),
            Starts::Command => div()
                .flex()
                .items_start()
                .gap(px(8.0))
                .child(self.schedule_labelled("command", "Command", self.text_box("schedule-form-command", &form.command, false, window, cx)).flex_1()),
        };
        let project = self
            .schedule_labelled("project", "Project folder", self.text_box("schedule-form-project", &form.project, false, window, cx))
            .flex_1();

        // "More options": what a person leaves as it is until there is a reason. A press opens it under itself.
        let more_open = form.more;
        let more = named(
            div()
                .id("schedule-form-more")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::XS))
                .px(px(controls::MD))
                .h(px(controls::ROW))
                .cursor_pointer()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_toggle_more(window, cx)))
                .child(div().text_size(px(12.5)).text_color(theme.text_dim).child("More options"))
                .child(glyph(if more_open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint)),
            || "schedule-form-more".to_string(),
        );
        let options = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .when(form.starts == Starts::Agent, |options| {
                options.child(self.schedule_labelled("prompt", "First message", self.text_box("schedule-form-prompt", &form.prompt, false, window, cx)))
            })
            .when_some(
                match &check {
                    WhenCheck::Times(times) => Some(times.clone()),
                    _ => None,
                },
                |options, times| {
                    options.child(named(
                        div()
                            .id("schedule-form-next")
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .px(px(controls::MD))
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .child(div().text_color(theme.text_dim).child(SharedString::from(format!("Next runs, on the clock of {}:", form.zone.name()))))
                            .children(times.into_iter().map(|time| div().text_color(theme.ok).font_family(mono.clone()).child(SharedString::from(time)))),
                        || "schedule-form-next".to_string(),
                    ))
                },
            )
            .child(named(
                div()
                    .id("schedule-form-overlap")
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(controls::MD))
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(OVERLAP_ASK))
                    .child(self.schedule_chip("schedule-form-overlap-skip", "Skip", !form.queue, |this| this.schedules.form.queue = false, cx))
                    .child(self.schedule_chip("schedule-form-overlap-queue", "Wait", form.queue, |this| this.schedules.form.queue = true, cx)),
                || "schedule-form-overlap".to_string(),
            ));

        let (said, shown) = match (&form.note, &problem) {
            (Some(note), _) => (Some(note.clone()), theme.danger),
            (None, Some(problem)) => (Some(problem.clone()), theme.text_faint),
            (None, None) => (None, theme.text_faint),
        };
        named(
            div()
                .id("schedule-form")
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .child(controls::settings_section_header(title, "", &theme))
                .child(div().flex().items_start().gap(px(8.0)).when(two_lines, |row| row.flex_col()).child(name).child(when))
                .child(times)
                .child(checked)
                .child(starts)
                .child(what)
                .when(has_aims, |form| form.child(aims))
                .child(div().flex().items_start().gap(px(8.0)).child(project))
                .child(more)
                .when(more_open, |form| form.child(options))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(named(
                            widgets::button("schedule-form-save", "Save automation", if problem.is_none() { Kind::Primary } else { Kind::Secondary }, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_submit(window, cx))),
                            || "schedule-form-save".to_string(),
                        ))
                        .child(named(
                            widgets::button("schedule-form-cancel", "Cancel", Kind::Quiet, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_close_form(window, cx))),
                            || "schedule-form-cancel".to_string(),
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h(px(NOTE_HEIGHT))
                                .px(px(2.0))
                                .text_size(px(12.0))
                                .text_color(shown)
                                .when_some(said, |line, said| line.child(SharedString::from(said))),
                        ),
                ),
            || "schedule-form".to_string(),
        )
    }

}

impl SettingsView {
    /// Types into a field of the form of an Automation as a script does (the step `settingsautomation`, b893) and as the window tests do: `name`, `when`, `project`,
    /// `agent`, `prompt` or `command`. What was in the field is replaced, so no text empties it. False for a field that the form has not, and nothing is typed: a
    /// typo in a scene is a line on stderr, not a panic that takes the app down.
    pub fn type_schedule(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let form = &self.schedules.form;
        let field = match which {
            "name" => &form.name,
            "when" => &form.when,
            "project" => &form.project,
            "agent" => &form.agent,
            "prompt" => &form.prompt,
            "command" => &form.command,
            _ => return false,
        };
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
    fn a_time_on_the_clock_says_its_next_five_runs_on_the_clock_of_its_zone() {
        let WhenCheck::Times(times) = check_when("daily 09:00", &msk(), NOW) else { panic!("a time on the clock") };
        assert_eq!(times.len(), 5);
        assert!(times[0].starts_with("Fri 2025-10-10 09:00 +03:00") && times[0].ends_with("(in 21h 6m)"), "{times:?}");
        assert!(times[4].starts_with("Tue 2025-10-14 09:00 +03:00"), "{times:?}");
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
        let agent = Draft::of(&list[1]);
        assert_eq!((agent.starts.clone(), agent.agent.as_str(), agent.prompt.as_str(), agent.queue), (Starts::Agent, "claude", "Review it.", false));
        // What is opened is what is written back: a change that changes nothing writes the same keys.
        assert_eq!(command.fields(), ScheduleFields { name: "build".into(), when: "weekdays 18:30".into(), command: Some("make".into()), project: Some("~/app".into()), queue: true, ..Default::default() });
    }

    #[test]
    fn every_time_a_pill_writes_is_one_the_reader_of_the_config_keeps_and_the_pills_are_told_apart() {
        for (id, label, when) in QUICK_TIMES {
            assert!(Spec::parse(when).is_ok(), "{label} ({id}): `{when}` is not a schedule");
        }
        let ids: std::collections::HashSet<&str> = QUICK_TIMES.iter().map(|(id, ..)| *id).collect();
        assert_eq!(ids.len(), QUICK_TIMES.len(), "scripts know a pill by its id");
        let events: Vec<&str> = QUICK_TIMES.iter().filter(|(.., when)| Spec::parse(when).is_ok_and(|spec| spec.is_event())).map(|(id, ..)| *id).collect();
        assert_eq!(events, ["change"], "the one for files is an event, the others are times on the clock");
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
        let agent = typed.clone().aiming(Aim::Agent("codex"));
        assert_eq!((agent.starts.clone(), agent.agent.as_str(), agent.command.as_str(), agent.prompt.as_str()), (Starts::Agent, "codex", "make", "Review it."));
        let command = agent.clone().aiming(Aim::Command("cargo test"));
        assert_eq!((command.starts.clone(), command.command.as_str(), command.agent.as_str()), (Starts::Command, "cargo test", "codex"));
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
