//! The form of a schedule, on the Schedules page: New schedule at the top of the page, and Edit on a row of it. A schedule is
//! made, changed and taken out here as a `[[schedule]]` of the config file, with what else the file says left as it is.
//!
//! What is typed is checked as it is typed. Under the field for the time (`when`) the next times it comes are told on the
//! clock of the schedule, or what is wrong with it and where, in the reader's own words (`schedule::Spec::parse`); a
//! schedule that the config's reader would leave out is not saved (the form says why, and `config_edit` refuses it again if
//! this check and the reader ever differ). Nothing here starts anything: Save only writes the file.
//!
//! The rules and the text sit in `Draft` and `check_when`, plain values with tests; the window code below them only
//! draws a `Draft` and hands what was typed to them.

use super::*;
use crate::config::{Overlap, ScheduleConfig};
use crate::config_edit::ScheduleFields;
use crate::schedule::{self, Spec};
use crate::schedule_words::{unix_now, when_words};
use crate::scheduler::span;
use crate::zone::Zone;
use gpui_kit::App;

/// How many of the next times of a `when` the form lists.
const NEXT_TIMES: usize = 5;

/// The width of the fields that hold one word (a name, an agent), beside the one that holds a sentence.
const FORM_NAME: f32 = 190.0;

/// The line under the buttons keeps its height when it has nothing to say, so that the card does not jump as one types.
const NOTE_HEIGHT: f32 = 17.0;

/// What a schedule starts, as the form has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Starts {
    Agent,
    Command,
    /// A rig is chosen in the file: the form shows it, and the entry keeps it.
    Rig(String),
}

impl Starts {
    fn word(&self) -> &'static str {
        match self {
            Starts::Agent => "agent",
            Starts::Command => "command",
            Starts::Rig(_) => "rig",
        }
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
        let starts = match (schedule.rig_name(), schedule.command_text()) {
            (Some(rig), _) => Starts::Rig(rig.to_string()),
            (None, Some(_)) => Starts::Command,
            (None, None) => Starts::Agent,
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

    /// The keys of the entry that this says: only what the kind of schedule has (a command has no agent, and a rig is not here).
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
            // The rig has its own place to start in; what it is asked first is the one thing here that it takes.
            Starts::Rig(_) => fields.prompt = some(&self.prompt),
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
            return Some(format!("A schedule called {name} is there already"));
        }
        if self.when.trim().is_empty() {
            return Some("It needs a time".to_string());
        }
        if let Err(error) = Spec::parse(&self.when) {
            return Some(format!("The time is not a schedule: {error}"));
        }
        match self.starts {
            Starts::Agent if self.agent.trim().is_empty() => Some("It needs an agent to start".to_string()),
            Starts::Command if self.command.trim().is_empty() => Some("It needs a command to run".to_string()),
            _ => None,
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
    /// It is not a schedule: where, and why.
    Wrong(String),
}

/// What a `when` says, on the clock of `zone`, as of `now`.
pub(super) fn check_when(text: &str, zone: &Zone, now: i64) -> WhenCheck {
    if text.trim().is_empty() {
        return WhenCheck::Empty;
    }
    match Spec::parse(text) {
        Err(error) => WhenCheck::Wrong(error.to_string()),
        Ok(spec) if spec.is_event() => WhenCheck::Event(when_words(text)),
        Ok(spec) => WhenCheck::Times(
            schedule::upcoming(&spec, now, zone, NEXT_TIMES).into_iter().map(|at| format!("{}  (in {})", zone.show(at), span(at - now))).collect(),
        ),
    }
}

/// What the form keeps between frames.
pub(super) struct ScheduleForm {
    /// Whether the form is on the page, and the schedule it changes (none: a new one).
    open: bool,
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
    /// Each change of a field is a new frame: the lines under the time follow what is typed.
    _watch: Vec<gpui_kit::Subscription>,
}

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

impl ScheduleForm {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> ScheduleForm {
        let name = field("Name, like nightly-review", theme, window, cx);
        let when = field("When: every 30m, weekdays 09:00, on file_changed \"src/**\"", theme, window, cx);
        let project = field("Project folder, like ~/app", theme, window, cx);
        let agent = field("Agent, like claude", theme, window, cx);
        let prompt = field("What it is asked first, if anything", theme, window, cx);
        let command = field("Command, like make test", theme, window, cx);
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
            Starts::Agent => shown.extend([&self.agent, &self.prompt, &self.project]),
            Starts::Command => shown.extend([&self.command, &self.project]),
            Starts::Rig(_) => shown.push(&self.prompt),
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
                out.push_str(&format!("    when comes next, {} times:\n", times.len()));
                for time in times {
                    out.push_str(&format!("      {time}\n"));
                }
            }
        }
        if let Some(note) = &self.note {
            out.push_str(&format!("    note: {note}\n"));
        }
        out
    }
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
    fn schedule_edit(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(schedule) = self.config.schedules.list.iter().find(|one| one.name == name) else { return };
        let (draft, zone) = (Draft::of(schedule), schedule.zone().unwrap_or_else(|_| Zone::local()));
        self.schedule_open_form(Some(name.to_string()), draft, zone, window, cx);
    }

    fn schedule_open_form(&mut self, editing: Option<String>, draft: Draft, zone: Zone, window: &mut Window, cx: &mut Context<Self>) {
        let form = &mut self.schedules.form;
        form.open = true;
        form.editing = editing;
        form.zone = zone;
        form.note = None;
        form.sure = None;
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
        form.fill(&Draft::blank(), window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Save: what was typed is checked as the reader of the config would, and only what it would keep is written.
    pub(super) fn schedule_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.schedules.form.draft(cx);
        if let Some(why) = draft.problem(&self.other_schedules()) {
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

    /// Delete takes two presses: the first says what it will do.
    fn schedule_delete(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.schedules.form.sure.as_deref() == Some(name) {
            self.schedules.form.sure = None;
            self.pick(Pick::ForgetSchedule(name.to_string()), cx);
        } else {
            self.schedules.form.sure = Some(name.to_string());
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

    /// The top of the page: the button that makes a schedule, and the form when it is open.
    pub(super) fn schedule_top(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let form = &self.schedules.form;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(named(
                        widgets::button("schedule-new", "New schedule", if form.open { Kind::Secondary } else { Kind::Primary }, theme)
                            .when(form.open && form.editing.is_none(), |button| button.opacity(0.5))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.schedule_new(window, cx))),
                        || "schedule-new".to_string(),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(theme.text_dim)
                            .child("What starts a rig, an agent or a command by itself, and when. It is written to the config file."),
                    ),
            )
            .when(form.open, |column| column.child(self.schedule_form(window, cx)))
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

    /// The card of the form.
    fn schedule_form(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let form = &self.schedules.form;
        let draft = form.draft(cx);
        let check = check_when(&draft.when, &form.zone, unix_now());
        let problem = draft.problem(&self.other_schedules());
        let mono = SharedString::from(self.config.font.family.clone());
        let title = match &form.editing {
            Some(name) => format!("Change {name}"),
            None => "New schedule".to_string(),
        };

        let name = self.text_box("schedule-form-name", &form.name, false, window, cx).flex_none().w(px(FORM_NAME));
        let when = self.text_box("schedule-form-when", &form.when, matches!(check, WhenCheck::Wrong(_)), window, cx).flex_1();
        // Under the time: when it comes, or what is wrong with it.
        let lines: Vec<(String, Hsla, bool)> = match &check {
            WhenCheck::Empty => vec![(
                "every 30m, daily 09:00, weekdays 18:30, weekly mon 10:00, a cron line, or on file_changed \"src/**\"".to_string(),
                theme.text_faint,
                false,
            )],
            WhenCheck::Wrong(why) => vec![(why.clone(), theme.danger, false)],
            WhenCheck::Event(words) => vec![(words.clone(), theme.ok, false)],
            WhenCheck::Times(times) => std::iter::once((format!("Next runs, on the clock of {}:", form.zone.name()), theme.text_dim, false))
                .chain(times.iter().map(|time| (time.clone(), theme.ok, true)))
                .collect(),
        };
        let checked = named(
            div()
                .id("schedule-form-when-check")
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .px(px(2.0))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .children(lines.into_iter().map(|(text, color, aligned)| {
                    div().text_color(color).when(aligned, |line| line.font_family(mono.clone())).child(SharedString::from(text))
                })),
            || "schedule-form-when-check".to_string(),
        );

        // What it starts.
        let starts = match &form.starts {
            Starts::Rig(rig) => div().flex_none().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(format!(
                "Starts the rig {rig}, which is chosen in the config file."
            ))),
            _ => div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("Starts"))
                .child(self.schedule_chip("schedule-form-starts-agent", "An agent", form.starts == Starts::Agent, |this| this.schedules.form.starts = Starts::Agent, cx))
                .child(self.schedule_chip("schedule-form-starts-command", "A command", form.starts == Starts::Command, |this| this.schedules.form.starts = Starts::Command, cx)),
        };
        let prompt = self.text_box("schedule-form-prompt", &form.prompt, false, window, cx).flex_1();
        let what = match form.starts {
            Starts::Agent => div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(self.text_box("schedule-form-agent", &form.agent, false, window, cx).flex_none().w(px(FORM_NAME)))
                .child(prompt),
            Starts::Command => div().flex().items_center().gap(px(8.0)).child(self.text_box("schedule-form-command", &form.command, false, window, cx).flex_1()),
            Starts::Rig(_) => div().flex().items_center().gap(px(8.0)).child(prompt),
        };
        let project = self.text_box("schedule-form-project", &form.project, false, window, cx).flex_1();

        let overlap = named(
            div()
                .id("schedule-form-overlap")
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("When a run is due while the one before it goes on"))
                .child(self.schedule_chip("schedule-form-overlap-skip", "Skip it", !form.queue, |this| this.schedules.form.queue = false, cx))
                .child(self.schedule_chip("schedule-form-overlap-queue", "Wait for it", form.queue, |this| this.schedules.form.queue = true, cx)),
            || "schedule-form-overlap".to_string(),
        );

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
                .gap(px(10.0))
                .p(px(14.0))
                .rounded(px(controls::RADIUS_CARD))
                .border_1()
                .border_color(theme.accent)
                .bg(theme.card)
                .child(self.caption(title))
                .child(div().flex().items_center().gap(px(8.0)).child(name).child(when))
                .child(checked)
                .child(starts)
                .child(what)
                .when(!matches!(form.starts, Starts::Rig(_)), |card| card.child(div().flex().items_center().gap(px(8.0)).child(project)))
                .child(overlap)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(named(
                            widgets::button("schedule-form-save", "Save schedule", Kind::Primary, theme)
                                .when(problem.is_some(), |button| button.opacity(0.5))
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

    /// The Edit and Delete of a row of the list.
    pub(super) fn schedule_row_buttons(&self, ix: usize, name: &str, cx: &mut Context<Self>) -> (AnyElement, AnyElement) {
        let theme = self.theme;
        let (edit_name, delete_name) = (name.to_string(), name.to_string());
        let (edit_id, delete_id) = (format!("schedule-edit-{name}"), format!("schedule-delete-{name}"));
        let sure = self.schedules.form.sure.as_deref() == Some(name);
        let edit = named(
            widgets::button(("schedule-edit", ix), "Edit", Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.schedule_edit(&edit_name, window, cx))),
            move || edit_id,
        );
        let delete = named(
            widgets::button(("schedule-delete", ix), if sure { "Sure? Deletes it" } else { "Delete" }, Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.schedule_delete(&delete_name, cx))),
            move || delete_id,
        );
        (edit.into_any_element(), delete.into_any_element())
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl SettingsView {
    /// Sets a field of the form to what is typed: `name`, `when`, `project`, `agent`, `prompt` or `command`.
    pub(super) fn type_schedule(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let form = &self.schedules.form;
        let field = match which {
            "name" => &form.name,
            "when" => &form.when,
            "project" => &form.project,
            "agent" => &form.agent,
            "prompt" => &form.prompt,
            "command" => &form.command,
            other => panic!("the schedule form has no field called {other}"),
        };
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }
}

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
    fn what_is_not_a_time_is_said_with_its_place_and_an_event_has_no_time() {
        assert_eq!(check_when("", &msk(), NOW), WhenCheck::Empty);
        assert_eq!(check_when("   ", &msk(), NOW), WhenCheck::Empty);
        let WhenCheck::Wrong(why) = check_when("sometimes", &msk(), NOW) else { panic!("not a schedule") };
        assert!(why.starts_with("column 1: `sometimes` does not start a schedule"), "{why}");
        let WhenCheck::Wrong(why) = check_when("every 30x", &msk(), NOW) else { panic!("not a schedule") };
        assert!(why.starts_with("column 9: ") && why.contains("is not a unit"), "the mistake is at the unit of the second word: {why}");
        let WhenCheck::Wrong(why) = check_when("every", &msk(), NOW) else { panic!("not a schedule") };
        assert!(why.contains("how often"), "{why}");
        assert_eq!(
            check_when("on file_changed \"src/**\"", &msk(), NOW),
            WhenCheck::Event("When files that match src/** change and are quiet for 30 seconds".to_string())
        );
        assert_eq!(
            check_when("on agent_done \"duo/builder\"", &msk(), NOW),
            WhenCheck::Event("When builder of the rig duo is done".to_string())
        );
    }

    #[test]
    fn a_draft_is_refused_for_what_the_reader_of_the_config_would_refuse_it_for() {
        let others = vec!["Nightly".to_string(), "docs".to_string()];
        assert_eq!(draft("tidy", "daily 09:00").problem(&others), None);
        assert_eq!(draft("", "daily 09:00").problem(&others).as_deref(), Some("It needs a name"));
        assert_eq!(draft("  ", "daily 09:00").problem(&others).as_deref(), Some("It needs a name"));
        assert!(draft("a-name-of-more-than-twenty-characters", "daily 09:00").problem(&others).is_some_and(|why| why.contains("20 characters")));
        // A name is another's however it is cased or spaced, and a name with spaces is one word to the reader.
        assert_eq!(draft("nightly", "daily 09:00").problem(&others).as_deref(), Some("A schedule called nightly is there already"));
        assert_eq!(draft(" Docs ", "daily 09:00").problem(&others).as_deref(), Some("A schedule called Docs is there already"));
        assert_eq!(draft("tidy up", "daily 09:00").problem(&["tidy-up".to_string()]).as_deref(), Some("A schedule called tidy-up is there already"));
        assert_eq!(draft("tidy", "").problem(&others).as_deref(), Some("It needs a time"));
        assert!(draft("tidy", "sometimes").problem(&others).is_some_and(|why| why.starts_with("The time is not a schedule: column 1:")));
        let agent = Draft { starts: Starts::Agent, ..draft("tidy", "daily 09:00") };
        assert_eq!(agent.problem(&others).as_deref(), Some("It needs an agent to start"));
        let command = Draft { command: " ".into(), ..draft("tidy", "daily 09:00") };
        assert_eq!(command.problem(&others).as_deref(), Some("It needs a command to run"));
        // A rig is chosen in the file: nothing more is asked for it here.
        let rig = Draft { starts: Starts::Rig("duo".into()), command: String::new(), ..draft("pair", "every 2h") };
        assert_eq!(rig.problem(&others), None);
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
        let rig = Draft { starts: Starts::Rig("duo".into()), prompt: "Go.".into(), project: "~/never".into(), ..draft("pair", "every 2h") };
        assert_eq!(rig.fields(), ScheduleFields { name: "pair".into(), when: "every 2h".into(), prompt: Some("Go.".into()), ..Default::default() }, "the rig is not written");
        assert_eq!(Draft { prompt: "  ".into(), starts: Starts::Agent, agent: "codex".into(), ..draft("x", "every 1h") }.fields().prompt, None, "a blank is not a word");
    }

    #[test]
    fn what_a_schedule_of_the_config_says_is_what_the_form_opens_with() {
        let text = "[[rig]]\nname = \"duo\"\n[[rig.seat]]\nname = \"a\"\nrun = \"x\"\n[[schedule]]\nname = \"build\"\nwhen = \"weekdays 18:30\"\ncommand = \"make\"\nproject = \"~/app\"\non_overlap = \"queue\"\n[[schedule]]\nname = \"review\"\nwhen = \"daily 09:00\"\nagent = \"claude\"\nprompt = \"Review it.\"\n[[schedule]]\nname = \"pair\"\nwhen = \"every 2h\"\nrig = \"duo\"\n";
        let list = config::Config::parse(text).unwrap().schedules.list;
        let command = Draft::of(&list[0]);
        assert_eq!((command.starts.clone(), command.command.as_str(), command.project.as_str(), command.queue), (Starts::Command, "make", "~/app", true));
        let agent = Draft::of(&list[1]);
        assert_eq!((agent.starts.clone(), agent.agent.as_str(), agent.prompt.as_str(), agent.queue), (Starts::Agent, "claude", "Review it.", false));
        assert_eq!(Draft::of(&list[2]).starts, Starts::Rig("duo".into()));
        // What is opened is what is written back: a change that changes nothing writes the same keys.
        assert_eq!(command.fields(), ScheduleFields { name: "build".into(), when: "weekdays 18:30".into(), command: Some("make".into()), project: Some("~/app".into()), queue: true, ..Default::default() });
    }
}
