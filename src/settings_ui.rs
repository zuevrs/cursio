//! The settings: the choices that are made often, as switches and steppers.
//! Each one is written to `config.toml` as it is made (the rest of the file
//! stays as the user wrote it) and is in effect at once. What is not here is
//! in the file, which is one click away.

use crate::agent_sense;
use crate::speech::{self, Access};
use crate::config::{self, Config, MachineConfig, RailShow, RailSide, ThemeChoice};
use crate::config_edit::{Pick, Shortcut};
use crate::field::Field;
use crate::hotkey;
use crate::remote;
use crate::theme::Theme;
use crate::workspace::{round_button, soft_shadow};
use crate::assets;
use gpui_kit::prelude::FluentBuilder as _;
use std::collections::HashMap;
use gpui_kit::{
    AppContext as _, ClickEvent, Context, Div, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, white,
};

/// What the settings ask of the window.
pub enum SettingsEvent {
    /// A setting was changed: it is to be written, and put into effect.
    Pick(Pick),
    /// The file is to be opened in an editor.
    OpenFile,
    /// A shortcut is being recorded, or is not any more: the shortcuts that
    /// work from anywhere are to be let go of meanwhile, so that pressing one
    /// of them says which key it is rather than doing what it does.
    Recording(bool),
    /// The welcome is asked for: it sets agents up.
    Welcome,
    /// macOS is to be asked now for the microphone and speech recognition.
    AllowVoice,
    /// The computer of this name is to be opened, and the settings put away.
    OpenMachine(String),
    Close,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

/// The sizes the text can be, and the steps between.
pub const TEXT_SIZES: (f32, f32) = (9.0, 32.0);
/// The seconds an answer can wait to be taken back.
pub const UNDO_SECONDS: (f32, f32) = (0.0, 5.0);
const UNDO_STEP: f32 = 0.5;
/// The seconds a command runs, or an agent is quiet, before it is told, and
/// the steps between.
const QUIET_SECONDS: (u64, u64) = (0, 300);
const QUIET_STEP: u64 = 5;
/// The languages that dictation is offered in; any other is in the file.
const LANGUAGES: [(&str, &str); 3] = [("System", ""), ("English", "en-US"), ("\u{420}\u{443}\u{441}\u{441}\u{43a}\u{438}\u{439}", "ru-RU")];

const WIDTH: f32 = 580.0;
/// The row under the field of the programs, where a refused name is told.
const NOTE_HEIGHT: f32 = 16.0;

/// What is known of a computer of the list. Nothing is, until it is asked:
/// adding one, or pressing Try.
#[derive(Clone, Debug, PartialEq)]
enum Standing {
    Trying,
    Installing,
    /// It answers; and where Cursio was just put on it, if that was done.
    Reached(Option<String>),
    /// It does not, and why, as `remote::reach` says it.
    Failed(String),
}

pub struct SettingsView {
    focus: FocusHandle,
    /// What the file says now: what the controls show.
    config: Config,
    /// The theme that is in use, which the keyboard may have chosen: it is
    /// what the controls show, rather than what the file says.
    chosen: ThemeChoice,
    theme: Theme,
    /// What went wrong with the last change, if something did.
    problem: Option<String>,
    program: Entity<Field>,
    /// A program that was typed is not a name that can be followed.
    bad_name: bool,
    /// What a program of the palette is called, and what starts it.
    agent_name: Entity<Field>,
    agent_command: Entity<Field>,
    /// Why what was typed for the palette was not taken.
    agent_note: Option<String>,
    /// What another computer is called, and where ssh goes to reach it.
    machine_name: Entity<Field>,
    machine_host: Entity<Field>,
    /// Why what was typed for a computer was not taken.
    machine_note: Option<String>,
    /// How the computers that were asked stand, by name.
    standing: HashMap<String, Standing>,
    /// Where the body is scrolled to: what is asked of a computer is at its
    /// end, and is shown there.
    scroll: ScrollHandle,
    /// The shortcut that is being recorded: the keys pressed next are it.
    recording: Option<Shortcut>,
    /// Why what was pressed is not a shortcut.
    refused: Option<String>,
    /// What the system said about the shortcuts that are set.
    trouble: Vec<String>,
    /// Whether macOS lets Cursio listen.
    access: Access,
}

impl SettingsView {
    pub fn new(config: &Config, theme: Theme, chosen: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let program = cx.new(|cx| Field::new("A program, like my-agent", theme, 13.0, cx));
        let agent_name = cx.new(|cx| Field::new("A name, like My agent", theme, 13.0, cx));
        let agent_command = cx.new(|cx| Field::new("What starts it, like my-agent --fast", theme, 13.0, cx));
        let machine_name = cx.new(|cx| Field::new("A name, like Mac mini", theme, 13.0, cx));
        let machine_host = cx.new(|cx| Field::new("Where ssh goes, like me@mini.local", theme, 13.0, cx));
        let view = SettingsView {
            focus: cx.focus_handle(),
            config: config.clone(),
            chosen,
            theme,
            problem: None,
            program,
            bad_name: false,
            agent_name,
            agent_command,
            agent_note: None,
            machine_name,
            machine_host,
            machine_note: None,
            standing: HashMap::new(),
            scroll: ScrollHandle::new(),
            recording: None,
            refused: None,
            trouble: Vec::new(),
            access: speech::access(),
        };
        window.focus(&view.focus, cx);
        view
    }

    /// The file says this now.
    pub fn show(&mut self, config: &Config, chosen: ThemeChoice, cx: &mut Context<Self>) {
        self.config = config.clone();
        self.chosen = chosen;
        self.problem = None;
        cx.notify();
    }

    /// The end of the settings, where the other computers are, with the
    /// keyboard in the field for the name of one to be added.
    pub fn show_machines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.scroll_to_bottom();
        let focus = self.machine_name.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What macOS said about the microphone may have changed.
    pub fn refresh_access(&mut self, cx: &mut Context<Self>) {
        let access = speech::access();
        if access != self.access {
            self.access = access;
            cx.notify();
        }
    }

    /// A change could not be made; this says why.
    pub fn fail(&mut self, problem: String, cx: &mut Context<Self>) {
        self.problem = Some(problem);
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme.appearance != theme.appearance {
            self.theme = theme;
            for field in [&self.program, &self.agent_name, &self.agent_command, &self.machine_name, &self.machine_host] {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            cx.notify();
        }
    }

    /// Types into the field of the programs, as an input method would.
    pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.program.update(cx, |field, cx| field.type_text(text, cx));
    }

    /// Types into the fields of the palette's programs: the name, or what
    /// starts it.
    pub fn type_agent(&mut self, command: bool, text: &str, cx: &mut Context<Self>) {
        let field = if command { &self.agent_command } else { &self.agent_name };
        field.update(cx, |field, cx| field.type_text(text, cx));
    }

    /// Types into the fields of another computer: its name, or where ssh goes.
    pub fn type_machine(&mut self, host: bool, text: &str, cx: &mut Context<Self>) {
        let field = if host { &self.machine_host } else { &self.machine_name };
        field.update(cx, |field, cx| field.type_text(text, cx));
    }

    /// What the system said about the shortcuts that are set.
    pub fn set_trouble(&mut self, trouble: Vec<String>, cx: &mut Context<Self>) {
        if self.trouble != trouble {
            self.trouble = trouble;
            cx.notify();
        }
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        window.focus(&self.focus, cx);
    }

    /// What the settings say, for tests.
    pub fn describe(&self) -> String {
        let config = &self.config;
        format!(
            "settings: open\n  theme: {:?}\n  text size: {}\n  copy on select: {}\n  option as meta: {}\n  visual bell: {}\n  notifications: {}\n  rail: {:?} on the {:?}, undo {} s\n  agents: {}\n  shortcuts: window {}, dictation {}, agents {}; menu bar icon {}{}\n  dictation: {}, key {:?}, send {}, on this Mac {}, language {}\n  microphone: {}\n  notify: bell {}, programs {}, finished after {} s, quiet for {} s\n  palette: {}\n  machines: {}\n{}{}",
            self.chosen,
            config.font.size,
            config.terminal.copy_on_select,
            config.terminal.option_as_meta,
            config.terminal.visual_bell,
            config.notifications.enabled,
            config.rail.show,
            config.rail.side,
            config.rail.undo,
            config.agent_programs.join(", "),
            describe_key(config.hotkey.enabled, &config.hotkey.key),
            describe_key(config.voice.enabled, &config.voice.key),
            describe_key(!config.rail.key.trim().is_empty(), &config.rail.key),
            if config.menubar.icon { "on" } else { "off" },
            match self.recording {
                Some(which) => format!("; recording {which:?}{}", self.refused.as_ref().map(|why| format!(" (refused: {why})")).unwrap_or_default()),
                None => String::new(),
            },
            if config.voice.enabled { "on" } else { "off" },
            config.voice.mode,
            config.voice.send,
            config.voice.on_device,
            if config.voice.language.is_empty() { "system" } else { &config.voice.language },
            match &self.access {
                Access::Ready => "allowed".to_string(),
                Access::Undecided => "not asked yet".to_string(),
                Access::Refused(why) => format!("refused: {why}"),
            },
            config.notifications.bell,
            config.notifications.programs,
            config.notifications.finished_after,
            config.notifications.agent_idle,
            if config.agents.is_empty() {
                "none".to_string()
            } else {
                config.agents.iter().map(|one| format!("{} = {}", one.name, one.command)).collect::<Vec<_>>().join("; ")
            },
            self.describe_machines(),
            self.problem.as_ref().map(|problem| format!("  problem: {problem}\n")).unwrap_or_default(),
            self.agent_note.as_ref().map(|note| format!("  palette note: {note}\n")).unwrap_or_default(),
        ) + &self.machine_note.as_ref().map(|note| format!("  machine note: {note}\n")).unwrap_or_default()
    }

    /// The computers of the list, and how each one stands, for tests.
    fn describe_machines(&self) -> String {
        if self.config.machines.is_empty() {
            return "none".to_string();
        }
        self.config
            .machines
            .iter()
            .map(|machine| {
                let how = match self.standing.get(machine.name.trim()) {
                    None => "not asked".to_string(),
                    Some(Standing::Trying) => "asking".to_string(),
                    Some(Standing::Installing) => "installing".to_string(),
                    Some(Standing::Reached(None)) => "reached".to_string(),
                    Some(Standing::Reached(Some(put))) => format!("reached, cursio put at {put}"),
                    Some(Standing::Failed(why)) => format!(
                        "failed{}: {}",
                        if remote::is_missing(why) { " (cursio can be installed)" } else { "" },
                        why.lines().next().unwrap_or("")
                    ),
                };
                format!("{} = {} ({how})", machine.name, machine.host)
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn pick(&mut self, pick: Pick, cx: &mut Context<Self>) {
        self.problem = None;
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        cx.emit(SettingsEvent::Pick(pick));
    }

    // ---- recording a shortcut ------------------------------------------------

    /// What the next keys pressed are to be, or not any more.
    fn record(&mut self, which: Shortcut, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording == Some(which) {
            self.stop_recording(cx);
            return;
        }
        let begun = self.recording.is_none();
        self.recording = Some(which);
        self.refused = None;
        // The keys are for this panel: not for a field that is typed in.
        window.focus(&self.focus, cx);
        if begun {
            cx.emit(SettingsEvent::Recording(true));
        }
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        if self.recording.take().is_some() {
            self.refused = None;
            cx.emit(SettingsEvent::Recording(false));
            cx.notify();
        }
    }

    /// What another shortcut that is set already is, when it is this one.
    fn used_by(&self, which: Shortcut, spec: &str) -> Option<&'static str> {
        let asked = hotkey::parse(spec).ok()?;
        let config = &self.config;
        [
            (Shortcut::Window, "Show Cursio", config.hotkey.enabled, &config.hotkey.key),
            (Shortcut::Dictation, "Dictation", config.voice.enabled, &config.voice.key),
            (Shortcut::Agents, "Answering agents", !config.rail.key.trim().is_empty(), &config.rail.key),
        ]
        .into_iter()
        .find(|(other, _, on, key)| *other != which && *on && hotkey::parse(key).ok() == Some(asked))
        .map(|(_, name, ..)| name)
        // The key for pointing at the screen is set in the file only.
        .or_else(|| {
            (config.region.enabled && hotkey::parse(&config.region.key).ok() == Some(asked))
                .then_some("Pointing at the screen")
        })
    }

    /// A key was pressed while a shortcut is being recorded.
    fn record_key(&mut self, which: Shortcut, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let held = &stroke.modifiers;
        let bare = !held.control && !held.alt && !held.shift && !held.platform;
        match stroke.key.as_str() {
            "escape" if bare => self.stop_recording(cx),
            "backspace" | "delete" if bare => {
                self.stop_recording(cx);
                self.pick(Pick::Shortcut(which, None), cx);
            }
            key => match hotkey::spec_for(key, held.control, held.alt, held.shift, held.platform) {
                Err(why) => {
                    self.refused = Some(why);
                    cx.notify();
                }
                Ok(spec) => {
                    if let Some(other) = self.used_by(which, &spec) {
                        self.refused = Some(format!("{other} uses that already"));
                        cx.notify();
                        return;
                    }
                    self.stop_recording(cx);
                    self.pick(Pick::Shortcut(which, Some(spec)), cx);
                }
            },
        }
    }

    /// Adds what is typed in the field to the programs that are followed.
    fn add_program(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.program.read(cx).text().trim().to_string();
        if typed.is_empty() {
            return;
        }
        if !agent_sense::teachable(&typed) {
            self.bad_name = true;
            cx.notify();
            return;
        }
        self.bad_name = false;
        self.program.update(cx, |field, cx| field.clear(cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::Track(typed), cx);
    }

    /// Adds the name and what starts it to the programs of the palette.
    fn add_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.agent_name.read(cx).text().trim().to_string();
        let command = self.agent_command.read(cx).text().trim().to_string();
        if name.is_empty() && command.is_empty() {
            return;
        }
        if name.is_empty() || command.is_empty() {
            self.agent_note = Some("A name, and what starts it: both are needed".to_string());
            cx.notify();
            return;
        }
        if self.config.agents.iter().any(|one| one.name.trim().eq_ignore_ascii_case(&name)) {
            self.agent_note = Some("There is one with that name already".to_string());
            cx.notify();
            return;
        }
        self.agent_note = None;
        for field in [&self.agent_name, &self.agent_command] {
            field.update(cx, |field, cx| field.clear(cx));
        }
        window.focus(&self.focus, cx);
        self.pick(Pick::AddAgent { name, command }, cx);
    }

    /// Adds what is typed in the fields to the other computers, and asks the
    /// computer at once whether it answers.
    fn add_machine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.machine_name.read(cx).text().trim().to_string();
        let host = self.machine_host.read(cx).text().trim().to_string();
        if name.is_empty() && host.is_empty() {
            return;
        }
        if name.is_empty() || host.is_empty() {
            self.machine_note = Some("A name, and where ssh goes: both are needed".to_string());
            cx.notify();
            return;
        }
        if self.config.machines.iter().any(|one| one.name.trim().eq_ignore_ascii_case(&name)) {
            self.machine_note = Some("There is one with that name already".to_string());
            cx.notify();
            return;
        }
        if !remote::is_place(&host) {
            self.machine_note = Some("That is not a place ssh can go to: no spaces, and not starting with -".to_string());
            cx.notify();
            return;
        }
        self.machine_note = None;
        for field in [&self.machine_name, &self.machine_host] {
            field.update(cx, |field, cx| field.clear(cx));
        }
        window.focus(&self.focus, cx);
        self.pick(Pick::AddMachine { name: name.clone(), host: host.clone() }, cx);
        self.reach(MachineConfig { name, host, command: None, ssh_args: Vec::new() }, None, cx);
    }

    /// The computer is taken off the list, and what was known of it goes.
    fn forget_machine(&mut self, name: String, cx: &mut Context<Self>) {
        self.standing.remove(name.trim());
        self.pick(Pick::ForgetMachine(name), cx);
    }

    fn machine_named(&self, name: &str) -> Option<MachineConfig> {
        self.config.machines.iter().find(|machine| machine.name.trim() == name).cloned()
    }

    fn asking(&self, name: &str) -> bool {
        matches!(self.standing.get(name), Some(Standing::Trying | Standing::Installing))
    }

    /// The Try button: does the computer answer?
    fn try_machine(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.asking(name) {
            return;
        }
        if let Some(machine) = self.machine_named(name) {
            self.reach(machine, None, cx);
        }
    }

    /// Asks the computer whether it answers: ssh to it, and Cursio there
    /// saying so. The window does not wait for it. `put` is where Cursio was
    /// just put there, to be told with the answer.
    fn reach(&mut self, machine: MachineConfig, put: Option<String>, cx: &mut Context<Self>) {
        let name = machine.name.trim().to_string();
        self.standing.insert(name.clone(), Standing::Trying);
        self.scroll.scroll_to_bottom();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { remote::reach(&machine) }).await;
            let _ = this.update(cx, |this, cx| {
                // It may have been taken off the list while it was asked.
                if this.standing.get(&name) == Some(&Standing::Trying) {
                    let standing = match answer {
                        Ok(()) => Standing::Reached(put),
                        Err(why) => Standing::Failed(why),
                    };
                    this.standing.insert(name, standing);
                    this.keep_answer_in_view();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// An answer comes in below the computers, which may be below what is in
    /// the window: when the end of the settings is what is looked at, it
    /// stays so.
    fn keep_answer_in_view(&self) {
        if self.scroll.max_offset().y + self.scroll.offset().y < px(80.0) {
            self.scroll.scroll_to_bottom();
        }
    }

    /// The Install button: Cursio is copied to the computer, which is then
    /// asked again.
    fn install_machine(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.asking(name) {
            return;
        }
        let Some(machine) = self.machine_named(name) else { return };
        let name = name.to_string();
        self.standing.insert(name.clone(), Standing::Installing);
        self.scroll.scroll_to_bottom();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let there = machine.clone();
            let done = cx.background_executor().spawn(async move { remote::install(&there) }).await;
            let _ = this.update(cx, |this, cx| {
                if this.standing.get(&name) != Some(&Standing::Installing) {
                    return;
                }
                match done {
                    Ok(put) => this.reach(machine, Some(put), cx),
                    Err(why) => {
                        this.standing.insert(name, Standing::Failed(why));
                        this.keep_answer_in_view();
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(which) = self.recording {
            self.record_key(which, event, cx);
            cx.stop_propagation();
            return;
        }
        let in_program = self.program.read(cx).focus.is_focused(window);
        let in_name = self.agent_name.read(cx).focus.is_focused(window);
        let in_command = self.agent_command.read(cx).focus.is_focused(window);
        let in_machine = self.machine_name.read(cx).focus.is_focused(window);
        let in_host = self.machine_host.read(cx).focus.is_focused(window);
        match event.keystroke.key.as_str() {
            "escape" => {
                if in_program && !self.program.read(cx).text().is_empty() {
                    self.bad_name = false;
                    self.program.update(cx, |field, cx| field.clear(cx));
                } else if in_name && !self.agent_name.read(cx).text().is_empty() {
                    self.agent_note = None;
                    self.agent_name.update(cx, |field, cx| field.clear(cx));
                } else if in_command && !self.agent_command.read(cx).text().is_empty() {
                    self.agent_note = None;
                    self.agent_command.update(cx, |field, cx| field.clear(cx));
                } else if in_machine && !self.machine_name.read(cx).text().is_empty() {
                    self.machine_note = None;
                    self.machine_name.update(cx, |field, cx| field.clear(cx));
                } else if in_host && !self.machine_host.read(cx).text().is_empty() {
                    self.machine_note = None;
                    self.machine_host.update(cx, |field, cx| field.clear(cx));
                } else {
                    cx.emit(SettingsEvent::Close);
                }
                cx.stop_propagation();
            }
            "enter" if in_program => {
                self.add_program(window, cx);
                cx.stop_propagation();
            }
            // From the name to what starts it, and from there it is done.
            "enter" if in_name => {
                if self.agent_name.read(cx).text().trim().is_empty() {
                    self.agent_note = Some("A name, and what starts it: both are needed".to_string());
                    cx.notify();
                } else {
                    let focus = self.agent_command.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                cx.stop_propagation();
            }
            "enter" if in_command => {
                self.add_agent(window, cx);
                cx.stop_propagation();
            }
            // The same for another computer.
            "enter" if in_machine => {
                if self.machine_name.read(cx).text().trim().is_empty() {
                    self.machine_note = Some("A name, and where ssh goes: both are needed".to_string());
                    cx.notify();
                } else {
                    let focus = self.machine_host.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                cx.stop_propagation();
            }
            "enter" if in_host => {
                self.add_machine(window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    // ---- the controls ------------------------------------------------------

    fn switch(&self, id: &'static str, on: bool, pick: fn(bool) -> Pick, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        div()
            .id(id)
            .w(px(38.0))
            .h(px(22.0))
            .flex_none()
            .flex()
            .items_center()
            .px(px(2.0))
            .rounded_full()
            .cursor_pointer()
            .bg(if on { theme.accent } else { theme.text_faint })
            .when(on, |track| track.justify_end())
            .child(
                div()
                    .size(px(18.0))
                    .rounded_full()
                    .bg(white())
                    .shadow(soft_shadow(gpui_kit::black().opacity(0.25), 3.0)),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick(!on), cx)))
    }

    /// Choices of which one is the one, as words in a pill.
    fn segments<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: &[(&'static str, T)],
        current: T,
        pick: fn(T) -> Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let options = options.iter().map(|(label, value)| (SharedString::from(*label), *value)).collect();
        self.choices(id, options, current, pick, cx)
    }

    /// The same, for choices that are not known beforehand.
    fn choices<T: Clone + PartialEq + 'static>(
        &self,
        id: &'static str,
        options: Vec<(SharedString, T)>,
        current: T,
        pick: fn(T) -> Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded_full()
            .bg(theme.chip)
            .children(options.into_iter().enumerate().map(|(ix, (label, value))| {
                let active = value == current;
                div()
                    .id((id, ix))
                    .h(px(24.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .cursor_pointer()
                    .text_size(px(12.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .when(active, |segment| {
                        segment
                            .bg(theme.pill_active)
                            .border_1()
                            .border_color(theme.pill_active_border)
                            .text_color(theme.text)
                            .shadow(soft_shadow(theme.card_shadow, 4.0))
                    })
                    .when(!active, |segment| {
                        segment.text_color(theme.text_dim).hover(|style| style.bg(theme.pill_hover))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick(value.clone()), cx)))
            }))
    }

    /// A number that goes up and down by a step.
    fn stepper(
        &self,
        id: &'static str,
        shown: String,
        down: Option<Pick>,
        up: Option<Pick>,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let button = |which: usize, label: &'static str, pick: Option<Pick>, cx: &mut Context<Self>| {
            let live = pick.is_some();
            div()
                .id((id, which))
                .size(px(26.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme.chip)
                .text_size(px(15.0))
                .text_color(if live { theme.text } else { theme.text_faint })
                .when(live, |button| button.cursor_pointer().hover(|style| style.bg(theme.pill_hover)))
                .child(label)
                .when_some(pick, |button, pick| {
                    button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))
                })
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(button(0, "\u{2212}", down, cx))
            .child(
                div()
                    .w(px(54.0))
                    .flex()
                    .justify_center()
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(shown)),
            )
            .child(button(1, "+", up, cx))
    }

    fn row(&self, title: &'static str, detail: Option<&'static str>, control: impl IntoElement) -> Div {
        let faint = self.theme.text_faint;
        self.row_with(title, detail.map(|detail| (SharedString::from(detail), faint)), control)
    }

    /// A row whose words under the title may be of another colour, and not
    /// known beforehand.
    fn row_with(
        &self,
        title: &'static str,
        detail: Option<(SharedString, gpui_kit::Hsla)>,
        control: impl IntoElement,
    ) -> Div {
        let theme = self.theme;
        div()
            .min_h(px(42.0))
            .py(px(5.0))
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(title),
                    )
                    .when_some(detail, |column, (detail, color)| {
                        column.child(div().text_size(px(11.5)).text_color(color).child(detail))
                    }),
            )
            .child(control)
    }

    fn section(&self, title: &'static str) -> Div {
        div()
            .flex_none()
            .pt(px(14.0))
            .pb(px(0.0))
            .text_size(px(11.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(theme_faint(self.theme))
            .child(title.to_uppercase())
    }

    fn rule(&self) -> Div {
        div().h(px(1.0)).bg(self.theme.card_border)
    }

    /// Rows, with a line between each.
    fn rows(&self, list: Vec<Div>) -> Div {
        // Nothing in the body is squeezed to fit: it scrolls.
        let mut column = div().flex_none().flex().flex_col();
        for (ix, row) in list.into_iter().enumerate() {
            if ix > 0 {
                column = column.child(self.rule());
            }
            column = column.child(row);
        }
        column
    }

    /// A line to type in, in a pill. A click in it puts the keyboard there.
    fn text_box(&self, id: &'static str, field: &Entity<Field>, refused: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let focus = field.read(cx).focus.clone();
        div()
            .id(id)
            .min_w_0()
            .h(px(30.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .rounded_full()
            .bg(theme.chip)
            .border_1()
            .border_color(if refused { theme.danger } else { gpui_kit::transparent_black() })
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                window.focus(&focus, cx);
                cx.stop_propagation();
            })
            .child(div().flex_1().min_w_0().child(field.clone()))
    }

    /// A row under a field, of its own, so that nothing moves when what was
    /// typed is refused.
    fn note_under_field(&self, note: Option<SharedString>) -> Div {
        div()
            .h(px(NOTE_HEIGHT))
            .px(px(12.0))
            .text_size(px(11.5))
            .text_color(self.theme.danger)
            .when_some(note, |row, note| row.child(note))
    }

    fn programs(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let listed = &self.config.agent_programs;
        let chips: Vec<_> = listed.iter().enumerate().map(|(ix, program)| {
            let forget = program.clone();
            div()
                .flex_none()
                .h(px(26.0))
                .pl(px(11.0))
                .pr(px(4.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded_full()
                .bg(theme.chip)
                .text_size(px(12.5))
                .text_color(theme.text)
                .child(SharedString::from(program.clone()))
                .child(
                    round_button(("forget-agent", ix), assets::CLOSE, theme, 18.0).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.pick(Pick::Forget(forget.clone()), cx),
                    )),
                )
        }).collect();
        let field = self.text_box("program-field", &self.program, self.bad_name, cx).flex_1();
        div()
            .flex_none()
            .py(px(8.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child(
                        "Cursio follows the coding agents it knows by name. Programs you add here are \
                         followed too, in the rail and in notifications. Cursio also offers to track \
                         a program that looks like an agent.",
                    ),
            )
            .when(!listed.is_empty(), |column| {
                column.child(div().flex().flex_wrap().gap(px(6.0)).children(chips))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(field)
                    .child(
                        self.text_button("add-program", "Add", true).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| this.add_program(window, cx),
                        )),
                    ),
            )
            .child(self.note_under_field(self.bad_name.then(|| {
                SharedString::from("That is not the name of a program: letters, digits and - _ . + only.")
            })))
    }

    /// The programs that the palette starts, which the user named.
    fn palette_agents(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let listed: Vec<_> = self
            .config
            .agents
            .iter()
            .enumerate()
            .map(|(ix, one)| {
                let forget = one.name.clone();
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(32.0))
                    .child(
                        div()
                            .w(px(150.0))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(one.name.clone())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(mono.clone())
                            .text_size(px(11.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(one.command.clone())),
                    )
                    .child(
                        round_button(("forget-palette", ix), assets::CLOSE, theme, 22.0).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.pick(Pick::ForgetAgent(forget.clone()), cx),
                        )),
                    )
            })
            .collect();
        let name = self.text_box("agent-name", &self.agent_name, false, cx).flex_none().w(px(170.0));
        let command = self.text_box("agent-command", &self.agent_command, false, cx).flex_1();
        div()
            .flex_none()
            .py(px(8.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div().text_size(px(11.5)).text_color(theme.text_faint).child(
                    "Programs that the command palette (\u{2318}P) starts in a new tab, besides the ones \
                     Cursio knows. What starts it is typed as you would type it in a terminal.",
                ),
            )
            .when(!listed.is_empty(), |column| column.child(div().flex().flex_col().children(listed)))
            .child(
                div().flex().items_center().gap(px(8.0)).child(name).child(command).child(
                    self.text_button("add-agent", "Add", true).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| this.add_agent(window, cx),
                    )),
                ),
            )
            .child(self.note_under_field(self.agent_note.clone().map(SharedString::from)))
    }

    /// The other computers, which Cursio reaches over ssh.
    fn machines(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let listed: Vec<Div> = self
            .config
            .machines
            .iter()
            .enumerate()
            .map(|(ix, machine)| {
                let name = machine.name.trim().to_string();
                let standing = self.standing.get(&name);
                let (told, color) = match standing {
                    None => (String::new(), theme.text_faint),
                    Some(Standing::Trying) => ("Asking\u{2026}".to_string(), theme.text_faint),
                    Some(Standing::Installing) => ("Putting Cursio there\u{2026}".to_string(), theme.text_faint),
                    Some(Standing::Reached(None)) => ("Reached, and Cursio answers there".to_string(), theme.accent),
                    Some(Standing::Reached(Some(put))) => {
                        (format!("Cursio was put at {put}, and answers there"), theme.accent)
                    }
                    Some(Standing::Failed(why)) => (why.clone(), theme.danger),
                };
                let missing = matches!(standing, Some(Standing::Failed(why)) if remote::is_missing(why));
                let lines: Vec<Div> = told
                    .lines()
                    .map(|line| div().child(SharedString::from(line.to_string())))
                    .collect();
                let reached = matches!(standing, Some(Standing::Reached(_)));
                let (try_name, install_name, forget_name, open_name) =
                    (name.clone(), name.clone(), machine.name.clone(), machine.name.clone());
                div()
                    .flex_none()
                    .py(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .h(px(30.0))
                            .child(
                                div()
                                    .w(px(110.0))
                                    .flex_none()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.0))
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .text_color(theme.text)
                                    .child(SharedString::from(name.clone())),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(mono.clone())
                                    .text_size(px(11.5))
                                    .text_color(theme.text_faint)
                                    .child(SharedString::from(machine.host.clone())),
                            )
                            .when(reached, |row| {
                                row.child(self.text_button(("open-machine", ix), "Open", true).on_click(cx.listener(
                                    move |_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenMachine(open_name.clone())),
                                )))
                            })
                            .child(self.text_button(("try-machine", ix), "Try", false).on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| this.try_machine(&try_name, cx),
                            )))
                            .child(round_button(("forget-machine", ix), assets::CLOSE, theme, 22.0).on_click(
                                cx.listener(move |this, _: &ClickEvent, _, cx| this.forget_machine(forget_name.clone(), cx)),
                            )),
                    )
                    .when(!lines.is_empty(), |column| {
                        column.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .text_size(px(11.5))
                                .text_color(color)
                                .children(lines),
                        )
                    })
                    .when(missing, |column| {
                        column.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .pt(px(4.0))
                                .child(
                                    div().flex_1().min_w_0().text_size(px(11.5)).text_color(theme.text_faint).child(
                                        "Cursio can copy itself there over ssh, to ~/.local/bin/cursio, \
                                         if that computer is of the same kind as this one.",
                                    ),
                                )
                                .child(self.text_button(("install-machine", ix), "Install there", true).on_click(
                                    cx.listener(move |this, _: &ClickEvent, _, cx| this.install_machine(&install_name, cx)),
                                )),
                        )
                    })
            })
            .collect();
        let name = self.text_box("machine-name", &self.machine_name, false, cx).flex_none().w(px(150.0));
        let host = self.text_box("machine-host", &self.machine_host, false, cx).flex_1();
        div()
            .flex_none()
            .py(px(8.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div().text_size(px(11.5)).text_color(theme.text_faint).child(
                    "Computers whose terminals Cursio shows next to this one's, reached over ssh with \
                     your own keys. Nothing is asked of one until it is added, or Try is pressed.",
                ),
            )
            .when(!listed.is_empty(), |column| column.child(div().flex().flex_col().children(listed)))
            .child(
                div().flex().items_center().gap(px(8.0)).child(name).child(host).child(
                    self.text_button("add-machine", "Add", true).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| this.add_machine(window, cx),
                    )),
                ),
            )
            .child(self.note_under_field(self.machine_note.clone().map(SharedString::from)))
    }

    /// The keys of a shortcut that works from anywhere: a click, and the next
    /// keys pressed are the shortcut.
    fn shortcut(&self, which: Shortcut, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let config = &self.config;
        let (spec, on, id) = match which {
            Shortcut::Window => (config.hotkey.key.as_str(), config.hotkey.enabled, 0usize),
            Shortcut::Dictation => (config.voice.key.as_str(), config.voice.enabled, 1),
            Shortcut::Agents => (config.rail.key.as_str(), !config.rail.key.trim().is_empty(), 2),
        };
        let recording = self.recording == Some(which);
        let valid = hotkey::parse(spec).is_ok();
        let shown = if recording {
            "Press the keys\u{2026}".to_string()
        } else if !on {
            "Off".to_string()
        } else {
            describe_key(true, spec)
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id(("shortcut", id))
                    .h(px(28.0))
                    .min_w(px(104.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(theme.chip)
                    .border_1()
                    .border_color(if recording {
                        theme.accent
                    } else if on && !valid {
                        theme.danger
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if recording {
                        theme.accent
                    } else if !on {
                        theme.text_faint
                    } else {
                        theme.text
                    })
                    .hover(|style| style.bg(theme.pill_hover))
                    .child(SharedString::from(shown))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.record(which, window, cx))),
            )
            .when(on && !recording && which != Shortcut::Dictation, |row| {
                row.child(
                    round_button(("shortcut-off", id), assets::CLOSE, theme, 22.0).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.pick(Pick::Shortcut(which, None), cx),
                    )),
                )
            })
    }

    /// The row about what macOS lets Cursio listen to, when it does not yet:
    /// what it says, and a button to be asked now if it has not been asked.
    fn access_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        match &self.access {
            Access::Ready => None,
            Access::Undecided => Some(self.row(
                "Microphone and speech",
                Some("macOS has not been asked yet: it asks the first time you dictate, or now"),
                self.text_button("allow-voice", "Allow\u{2026}", true)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::AllowVoice))),
            )),
            Access::Refused(why) => Some(self.row_with(
                "Microphone and speech",
                Some((SharedString::from(why.clone()), self.theme.danger)),
                div(),
            )),
        }
    }

    /// The words under the title of a shortcut's row: what it does, or while
    /// it is recorded, what to press, or why that cannot be.
    fn shortcut_detail(&self, which: Shortcut, does: &'static str) -> (SharedString, gpui_kit::Hsla) {
        if self.recording == Some(which) {
            return match &self.refused {
                Some(why) => (SharedString::from(why.clone()), self.theme.danger),
                None => (
                    SharedString::from(
                        "Press the keys you want. Esc leaves it as it is, Backspace turns it off".to_string(),
                    ),
                    self.theme.accent,
                ),
            };
        }
        (SharedString::from(does), self.theme.text_faint)
    }

    fn text_button(&self, id: impl Into<ElementId>, label: &'static str, primary: bool) -> Stateful<Div> {
        let theme = self.theme;
        div()
            .id(id)
            .h(px(30.0))
            .px(px(16.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .text_size(px(12.5))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .when(primary, |this| this.bg(theme.accent).text_color(white()).hover(|style| style.opacity(0.88)))
            .when(!primary, |this| {
                this.bg(theme.chip).text_color(theme.text_dim).hover(|style| style.bg(theme.pill_hover))
            })
            .child(label)
    }
}

/// A number of seconds, or that it is off.
fn seconds_shown(seconds: u64) -> String {
    if seconds == 0 { "Off".to_string() } else { format!("{seconds} s") }
}

/// The step below a number of seconds, on the steps of the stepper, when there
/// is one.
fn shorter(seconds: u64) -> Option<u64> {
    (seconds > QUIET_SECONDS.0).then(|| (seconds - 1) / QUIET_STEP * QUIET_STEP)
}

/// The step above it, when there is one.
fn longer(seconds: u64) -> Option<u64> {
    let next = (seconds / QUIET_STEP + 1) * QUIET_STEP;
    (next <= QUIET_SECONDS.1).then_some(next)
}

fn theme_faint(theme: Theme) -> gpui_kit::Hsla {
    theme.text_faint
}

/// A shortcut as a person reads it, or that it is off.
pub(crate) fn describe_key(on: bool, spec: &str) -> String {
    if !on {
        return "off".to_string();
    }
    match hotkey::parse(spec) {
        Ok(key) => key.describe(),
        Err(_) => format!("{spec:?} (not valid)"),
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let viewport = window.viewport_size();
        let height = (f32::from(viewport.height) * 0.9).min(740.0);
        let config = self.config.clone();
        let size = config.font.size;
        let undo = config.rail.undo;
        let place = crate::install::shown(&config::config_path());

        let theme_choice = self.segments(
            "theme",
            &[("Auto", ThemeChoice::Auto), ("Light", ThemeChoice::Light), ("Dark", ThemeChoice::Dark)],
            self.chosen,
            Pick::Theme,
            cx,
        );
        let text_size = self.stepper(
            "size",
            format!("{size:.0} pt"),
            (size - 1.0 >= TEXT_SIZES.0).then_some(Pick::FontSize(size - 1.0)),
            (size + 1.0 <= TEXT_SIZES.1).then_some(Pick::FontSize(size + 1.0)),
            cx,
        );
        let copy = self.switch("copy-on-select", config.terminal.copy_on_select, Pick::CopyOnSelect, cx);
        let meta = self.switch("option-as-meta", config.terminal.option_as_meta, Pick::OptionAsMeta, cx);
        let bell = self.switch("visual-bell", config.terminal.visual_bell, Pick::VisualBell, cx);
        let notifications = self.switch("notifications", config.notifications.enabled, Pick::Notifications, cx);
        let show = self.segments(
            "rail-show",
            &[("Auto", RailShow::Auto), ("Always", RailShow::Always), ("Never", RailShow::Never)],
            config.rail.show,
            Pick::RailShow,
            cx,
        );
        let side = self.segments(
            "rail-side",
            &[("Left", RailSide::Left), ("Right", RailSide::Right)],
            config.rail.side,
            Pick::RailSide,
            cx,
        );
        let undo_stepper = self.stepper(
            "undo",
            if undo <= 0.0 { "Off".to_string() } else { format!("{undo:.1} s") },
            (undo - UNDO_STEP >= UNDO_SECONDS.0).then_some(Pick::RailUndo(undo - UNDO_STEP)),
            (undo + UNDO_STEP <= UNDO_SECONDS.1).then_some(Pick::RailUndo(undo + UNDO_STEP)),
            cx,
        );
        let programs = self.programs(cx);
        let palette_agents = self.palette_agents(cx);
        let machines = self.machines(cx);
        let mono = SharedString::from(config.font.family.clone());

        let window_key = self.shortcut(Shortcut::Window, cx);
        let agents_key = self.shortcut(Shortcut::Agents, cx);
        let voice_key = self.shortcut(Shortcut::Dictation, cx);
        let menu_bar = self.switch("menubar-icon", config.menubar.icon, Pick::MenuBarIcon, cx);
        let voice = &config.voice;
        let dictation = self.switch("dictation", voice.enabled, Pick::Dictation, cx);
        let voice_mode = self.segments(
            "voice-mode",
            &[("Hold", config::VoiceMode::Hold), ("Toggle", config::VoiceMode::Toggle)],
            voice.mode,
            Pick::DictationMode,
            cx,
        );
        let voice_send = self.switch("voice-send", voice.send, Pick::DictationSend, cx);
        let voice_device = self.switch("voice-device", voice.on_device, Pick::DictationOnDevice, cx);
        let languages = {
            let mut options: Vec<(SharedString, String)> =
                LANGUAGES.iter().map(|(label, code)| (SharedString::from(*label), code.to_string())).collect();
            // A language that was written in the file is shown as it is.
            if !options.iter().any(|(_, code)| *code == voice.language) {
                options.push((SharedString::from(voice.language.clone()), voice.language.clone()));
            }
            self.choices("voice-language", options, voice.language.clone(), Pick::DictationLanguage, cx)
        };
        let told = &config.notifications;
        let told_bell = self.switch("told-bell", told.bell, Pick::NotifyBell, cx);
        let told_programs = self.switch("told-programs", told.programs, Pick::NotifyPrograms, cx);
        let told_finished = self.stepper(
            "told-finished",
            seconds_shown(told.finished_after),
            shorter(told.finished_after).map(Pick::NotifyFinished),
            longer(told.finished_after).map(Pick::NotifyFinished),
            cx,
        );
        let told_quiet = self.stepper(
            "told-quiet",
            seconds_shown(told.agent_idle),
            shorter(told.agent_idle).map(Pick::NotifyQuiet),
            longer(told.agent_idle).map(Pick::NotifyQuiet),
            cx,
        );

        let mut dictation_rows = vec![self.row(
            "Dictation",
            Some("Hold the key, say it, and let go: the words are typed in the pane you are in"),
            dictation,
        )];
        if voice.enabled {
            dictation_rows.push(self.row_with(
                "Dictation key",
                Some(self.shortcut_detail(Shortcut::Dictation, "Works from anywhere, in any app")),
                voice_key,
            ));
            // What macOS says is told when it is not yes.
            dictation_rows.extend(self.access_row(cx));
            dictation_rows.extend([
                self.row(
                    "The key works as",
                    Some("Hold it while you talk, or press it once to start and once to stop"),
                    voice_mode,
                ),
                self.row("Press Return after", Some("Sends what you said, as if you had typed it"), voice_send),
                self.row(
                    "Recognize on this Mac",
                    Some("Your voice stays here, when the language is installed for it"),
                    voice_device,
                ),
                self.row(
                    "Language",
                    Some("Which one you speak. Any other is a code in config.toml, like de-DE"),
                    languages,
                ),
            ]);
        }
        let mut agent_rows = vec![self.row(
            "Notifications",
            Some("Tell you when an agent waits for you, or a command ends"),
            notifications,
        )];
        if config.notifications.enabled {
            agent_rows.extend([
                self.row("Bell", Some("A program rings the bell while you are somewhere else"), told_bell),
                self.row(
                    "Messages from programs",
                    Some("Agents and tools that ask for your attention themselves"),
                    told_programs,
                ),
                self.row("A command that ends", Some("Tells when one that ran this long is done"), told_finished),
                self.row(
                    "An agent that goes quiet",
                    Some("Tells when it is done, or waits for you, after this long"),
                    told_quiet,
                ),
            ]);
        }
        agent_rows.extend([
            self.row("Rail", Some("A thin strip at the edge; a pill when you are needed"), show),
            self.row("Rail side", None, side),
            self.row("Take an answer back for", Some("An answer picked on the card waits, and Esc takes it back"), undo_stepper),
            self.row(
                "Set up your agents",
                Some("What tells Cursio how Claude Code, Codex, pi and OpenCode are doing"),
                self.text_button("open-welcome", "Open", false)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Welcome))),
            ),
        ]);

        let body = div()
            .id("settings-body")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.0))
            .pb(px(10.0))
            .flex()
            .flex_col()
            .child(self.section("Appearance"))
            .child(self.rows(vec![
                self.row("Theme", Some("Auto follows the system when Cursio opens"), theme_choice),
                self.row("Text size", Some("What every pane uses, and \u{2318}0 goes back to"), text_size),
            ]))
            .child(self.section("Terminal"))
            .child(self.rows(vec![
                self.row("Copy on select", Some("What the mouse selects is copied as soon as you let go"), copy),
                self.row("Option as Meta", Some("Option sends Escape-prefixed keys, as shells expect"), meta),
                self.row("Visual bell", Some("The pane flashes when a program rings the bell"), bell),
            ]))
            .child(self.section("Shortcuts"))
            .child(self.rows(vec![
                self.row_with(
                    "Show Cursio",
                    Some(self.shortcut_detail(Shortcut::Window, "Brings the window up from anywhere, and sends it away again")),
                    window_key,
                ),
                self.row_with(
                    "Answer agents",
                    Some(self.shortcut_detail(Shortcut::Agents, "Opens the card of the agent that waits for you most")),
                    agents_key,
                ),
                self.row("Menu bar icon", Some("Cursio's icon at the top of the screen, with its menu"), menu_bar),
            ]))
            .children(self.trouble.iter().map(|line| {
                div()
                    .flex_none()
                    .pb(px(4.0))
                    .text_size(px(11.5))
                    .text_color(theme.danger)
                    .child(SharedString::from(line.clone()))
            }))
            .child(self.section("Dictation"))
            .child(self.rows(dictation_rows))
            .child(self.section("Agents"))
            .child(self.rows(agent_rows))
            .child(self.section("Programs that are agents"))
            .child(programs)
            .child(self.section("Agents for the palette"))
            .child(palette_agents)
            .child(self.section("Other computers"))
            .child(machines);

        div()
            .id("settings")
            .key_context("Settings")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px((f32::from(viewport.height) * 0.05).max(24.0)))
            .bg(theme.scrim)
            .track_focus(&self.focus)
            // While a shortcut is recorded every key is for it, and no
            // action of the app takes the key before it is seen.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if let Some(which) = this.recording {
                    this.record_key(which, event, cx);
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(SettingsEvent::Close)),
            )
            .child(
                div()
                    .w(px(WIDTH))
                    .max_w(gpui_kit::relative(0.94))
                    .h(px(height))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(px(18.0))
                    .bg(theme.overlay)
                    .border_1()
                    .border_color(theme.overlay_border)
                    .shadow(soft_shadow(gpui_kit::black().opacity(0.28), 48.0))
                    // A click inside is not a click on the scrim; it takes the
                    // keyboard back from the field.
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .h(px(58.0))
                            .flex_none()
                            .pl(px(24.0))
                            .pr(px(14.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(16.0))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("Settings"),
                            )
                            .child(
                                round_button("settings-close", assets::CLOSE, theme, 28.0)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Close))),
                            ),
                    )
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(body)
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .when_some(self.problem.clone(), |card, problem| {
                        card.child(
                            div()
                                .flex_none()
                                .px(px(24.0))
                                .py(px(8.0))
                                .max_h(px(90.0))
                                .overflow_hidden()
                                .text_size(px(11.5))
                                .text_color(theme.danger)
                                .child(SharedString::from(problem)),
                        )
                    })
                    .child(
                        div()
                            .h(px(54.0))
                            .flex_none()
                            .px(px(24.0))
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_family(mono)
                                    .text_size(px(11.0))
                                    .text_color(theme.text_faint)
                                    .child(SharedString::from(place)),
                            )
                            .child(
                                self.text_button("open-config", "Open config.toml", false)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenFile))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_stay_inside_what_is_allowed() {
        assert!(TEXT_SIZES.0 < TEXT_SIZES.1 && UNDO_SECONDS.0 < UNDO_SECONDS.1);
        // Zero is where the undo is off, and a step lands on it.
        assert_eq!(UNDO_SECONDS.0 % UNDO_STEP, 0.0);
        assert!(
            QUIET_SECONDS.0 < QUIET_SECONDS.1
                && QUIET_SECONDS.0.is_multiple_of(QUIET_STEP)
                && QUIET_SECONDS.1.is_multiple_of(QUIET_STEP)
        );
    }

    #[test]
    fn seconds_step_by_five_and_land_on_the_steps() {
        assert_eq!((shorter(10), longer(10)), (Some(5), Some(15)));
        // A number that was written by hand goes to the step next to it.
        assert_eq!((shorter(7), longer(7)), (Some(5), Some(10)));
        assert_eq!((shorter(5), longer(5)), (Some(0), Some(10)));
        // Zero is off, and there is nothing below it; nor above the top.
        assert_eq!((shorter(0), longer(0)), (None, Some(5)));
        assert_eq!(longer(QUIET_SECONDS.1), None);
        assert_eq!(longer(QUIET_SECONDS.1 - 1), Some(QUIET_SECONDS.1));
        assert_eq!(seconds_shown(0), "Off");
        assert_eq!(seconds_shown(30), "30 s");
    }

    #[test]
    fn a_shortcut_is_told_as_a_person_reads_it() {
        assert_eq!(describe_key(true, "ctrl-alt-i"), "\u{2303}\u{2325}I");
        assert_eq!(describe_key(false, "ctrl-alt-i"), "off");
        assert!(describe_key(true, "i").contains("not valid"));
        // What can be written in the file is what the languages list holds.
        assert!(LANGUAGES.iter().all(|(label, _)| !label.is_empty()));
        assert_eq!(LANGUAGES[0].1, "", "the first is the system's");
    }

}
