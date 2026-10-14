//! The settings: the choices that are made often, as switches and steppers.
//! Each one is written to `config.toml` as it is made (the rest of the file
//! stays as the user wrote it) and is in effect at once. What is not here is
//! in the file, which is one click away.

use crate::agent_sense;
use crate::agents;
use crate::assets;
use crate::config::{self, Config, MachineConfig, RailShow, RailSide, ThemeChoice};
use crate::config_edit::{Pick, Shortcut};
use crate::controls;
use crate::field::{Field, FieldEvent};
use crate::hotkey;
use crate::mcp_setup;
use crate::probe::{self, named};
use crate::settings_search;
use crate::projects;
use crate::remote;
use crate::speech::{self, Access};
use crate::theme::{Theme, schemes};
use crate::welcome;
use crate::widgets::{self, Kind};
use crate::workspace::glyph;
use gpui_kit::component::sidebar::{SidebarItem as _, SidebarMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, ElementId, Entity, EventEmitter, HighlightStyle, StyledText,
    FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Task,
    Window, div, point,
};
use std::collections::{HashMap, HashSet};

mod computers;
pub use computers::Computing;
mod checkpoints_page;
mod library_page;
mod schedules;
mod catalogue_page;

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
    /// The rail is to go back to the middle of its edge.
    RailMiddle,
    /// macOS is to be asked now for the microphone and speech recognition.
    AllowVoice,
    /// The computer of this name is to be opened, and the settings put away.
    OpenMachine(String),
    /// The frame for pointing at the screen is to be drawn now, as the key
    /// would, and the settings put away to let it be drawn on the window.
    PointAtScreen,
    Close,
    /// The picker of the looks of the window is asked for, and the settings put away to let it be seen.
    PickTheme,
    /// The computer of this name, which is open, is let go of and taken up again, to use the Cursio that was just put on it.
    ReconnectMachine(String),
    /// A tab is to be opened that runs this line (the chat with an agent, or its sign-in), and the settings put away.
    StartChat(String),
    /// A tab is to be opened with this line typed into its shell and not run (how to install an agent), and the settings put away.
    TypeInNewTab(String),
    /// The dialog that brings another terminal's settings along is asked for, over the settings.
    Import,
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

/// How many lines a pane may keep to scroll back through: the steps of the
/// setting (the file may say any number up to the most).
const SCROLLBACK_STEPS: [usize; 7] = [1_000, 2_000, 5_000, 10_000, 20_000, 50_000, 100_000];

/// A number of lines, as the setting shows it: `10k`.
fn lines_shown(lines: usize) -> String {
    if lines >= 1000 && lines.is_multiple_of(1000) { format!("{}k", lines / 1000) } else { lines.to_string() }
}

const WIDTH: f32 = 820.0;
/// The side of the card that lists the pages.
const SIDEBAR: f32 = 196.0;
/// The row under the field of the programs, where a refused name is told.
const NOTE_HEIGHT: f32 = 16.0;
/// The room between one section of a page and the next: what a heading has over it.
const SECTION_GAP: f32 = 24.0;
/// The height of a row's title line, which its control is centred on.
const TITLE_LINE: f32 = 22.0;
/// Under this width of the window the pages are a strip over the page, not a list beside it.
const NARROW: f32 = 760.0;
/// How wide the first of two fields of a form is: the name of what is added.
const FORM_NAME: f32 = 160.0;
/// The step of the line height.
const LINE_STEP: f32 = 0.05;

/// The families the field of fallbacks starts with: what the config names, or what Cursio asks for when it names none.
fn fallback_names(font: &config::FontConfig) -> Vec<String> {
    font.fallback.clone().unwrap_or_else(|| crate::termfont::DEFAULT_FALLBACKS.iter().map(|name| name.to_string()).collect())
}

/// The fonts that are offered for the panes: the ones of this list that are
/// installed (a few that programmers use), at most four, and the one that is
/// set whatever it is, so that what is in use can be seen and kept.
fn fonts_to_choose(set: &str, installed: &[String]) -> Vec<(SharedString, String)> {
    const KNOWN: [&str; 10] = [
        "Menlo",
        "SF Mono",
        "Monaco",
        "JetBrains Mono",
        "Fira Code",
        "Hack",
        "Source Code Pro",
        "IBM Plex Mono",
        "Geist Mono",
        "Courier New",
    ];
    let has = |name: &str| installed.iter().any(|font| font.eq_ignore_ascii_case(name));
    let mut chosen: Vec<String> = Vec::new();
    if !set.trim().is_empty() {
        chosen.push(set.trim().to_string());
    }
    for name in KNOWN {
        if chosen.len() >= 4 {
            break;
        }
        if has(name) && !chosen.iter().any(|one| one.eq_ignore_ascii_case(name)) {
            chosen.push(name.to_string());
        }
    }
    chosen.sort_by_key(|name| KNOWN.iter().position(|known| known.eq_ignore_ascii_case(name)).unwrap_or(usize::MAX));
    chosen.into_iter().map(|name| (SharedString::from(name.clone()), name)).collect()
}

/// The pages of the settings, in the order they are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Appearance,
    Terminal,
    Projects,
    Shortcuts,
    Dictation,
    Notifications,
    Agents,
    Tools,
    Computers,
    Library,
    Schedules,
}

impl Page {
    const ALL: [Page; 11] = [
        Page::Appearance,
        Page::Terminal,
        Page::Projects,
        Page::Shortcuts,
        Page::Dictation,
        Page::Notifications,
        Page::Agents,
        Page::Tools,
        Page::Computers,
        Page::Library,
        Page::Schedules,
    ];

    fn title(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance",
            Page::Terminal => "Terminal",
            Page::Projects => "Projects",
            Page::Shortcuts => "Shortcuts",
            Page::Dictation => "Dictation",
            Page::Notifications => "Notifications",
            Page::Agents => "Agents",
            Page::Tools => "Tools",
            Page::Computers => "Computers",
            Page::Library => "Library",
            Page::Schedules => "Schedules",
        }
    }

    /// What the page is for, under its title.
    fn about(self) -> &'static str {
        match self {
            Page::Appearance => "How Cursio looks.",
            Page::Terminal => "How the panes behave.",
            Page::Projects => "Where your projects live, so that they are listed before you have worked in them.",
            Page::Shortcuts => "Keys that work from anywhere, in any app.",
            Page::Dictation => "Talk, and the words are typed where you are.",
            Page::Notifications => "When Cursio tells you something while you are elsewhere.",
            Page::Agents => "The coding agents Cursio follows, and the rail that shows them.",
            Page::Tools => "What you can show an agent, and what Cursio lets an agent do.",
            Page::Computers => "Other computers, whose terminals open as tabs here: over ssh, with your own keys.",
            Page::Library => "Prompts, skills and MCP servers, kept once, for every agent to use.",
            Page::Schedules => "What starts by itself: when, how it last went, and a way to run it now.",
        }
    }

    /// The name that tests know it by.
    fn name(self) -> String {
        self.title().to_lowercase()
    }

    fn next(self, forward: bool) -> Page {
        let at = Page::ALL.iter().position(|page| *page == self).unwrap_or(0);
        let count = Page::ALL.len();
        Page::ALL[if forward { (at + 1) % count } else { (at + count - 1) % count }]
    }
}

/// One thing on a page, which a search looks through.
enum Item {
    /// A word over what follows, inside a page.
    Heading(&'static str),
    /// A setting: what it is, what it does, and the control that changes it.
    Row(Row),
    /// Something that is more than a row: a list that grows, a form. `label` is what a search lists it as.
    Block { label: &'static str, words: &'static str, body: AnyElement },
    /// A line about what is wrong.
    Trouble(SharedString),
}

struct Row {
    title: &'static str,
    detail: Option<(SharedString, Hsla)>,
    /// More words that find it, which it does not say (a row that declares none is found by its label and what it says).
    words: &'static str,
    control: AnyElement,
}

/// The programs that the agents that can be run over ACP are run by.
fn acp_programs() -> Vec<&'static str> {
    agents::both_ways().into_iter().filter_map(agents::needs_over_acp).collect()
}

/// What one agent has of Cursio's tools: whether it is on this Mac, and what
/// its own list says.
struct ToolEntry {
    agent: mcp_setup::Agent,
    here: bool,
    standing: mcp_setup::Standing,
}

/// What every agent that can have the tools has of them, as it is now.
fn read_tools() -> Vec<ToolEntry> {
    let exe = std::env::current_exe().unwrap_or_default();
    mcp_setup::Agent::ALL
        .into_iter()
        .map(|agent| ToolEntry {
            agent,
            here: mcp_setup::installed(agent),
            standing: mcp_setup::standing(mcp_setup::listed(agent), &exe),
        })
        .collect()
}

/// What an agent that is given the tools can do with them, in a sentence.
fn tools_about(set: config::ToolsSet) -> &'static str {
    match set {
        config::ToolsSet::Panes => "Run agents in Cursio's panes, and use a browser of Cursio's own, which has nothing of yours in it",
        config::ToolsSet::Look => "The same, to look at only: nothing is typed, nothing is clicked",
        config::ToolsSet::Screen => {
            "The two, and the screen: pictures of windows, the mouse, the keyboard. macOS asks you to allow it the first time"
        }
    }
}

/// How far the steps of reaching a computer have come: a mark and a few words
/// for each, and what is said under them (with whether it is bad news).
struct Steps {
    marks: [Mark; 3],
    words: [&'static str; 3],
    note: Option<(String, bool)>,
}

/// How far one of the steps of connecting to a computer has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Todo,
    Now,
    Done,
    /// It is not so, and it can be made so with a click.
    Missing,
    Failed,
}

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

/// What is known of the agents on a computer: how each stands with Cursio
/// there. Nothing is, until the list is opened.
#[derive(Clone, Debug, PartialEq)]
enum There {
    Looking,
    Seen(Vec<welcome::Entry>),
    /// It could not say, and why.
    Unsaid(String),
}

/// A row that goes with what is searched for: where it is, what it says, and the letters of its name that were looked for.
struct Found {
    page: Page,
    title: &'static str,
    detail: SharedString,
    marks: Vec<std::ops::Range<usize>>,
}

/// The row that a search took the person to, lit for a moment so that it is seen among the others.
struct Flash {
    page: Page,
    title: &'static str,
    /// Whether the page was scrolled to it already: it is once, and the person's own scrolling is let be after.
    scrolled: std::cell::Cell<bool>,
}

/// How long the row that was gone to stays lit.
const FLASH: std::time::Duration = std::time::Duration::from_millis(1800);

/// The page that was open last, kept for the next time the settings are opened (and, in a file, the next time Cursio is).
static LAST_PAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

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
    /// The file the commands that were run are read from, as it is typed.
    history_file: Entity<Field>,
    /// The families that are typed for the font to draw what it lacks from.
    fallback: Entity<Field>,
    /// The installed families that are monospace, once they were measured (nothing while they are).
    mono: Option<Vec<String>>,
    mono_looking: Option<Task<()>>,
    /// The folder that is typed to look for projects in, and why it was not taken.
    root_field: Entity<Field>,
    root_note: Option<String>,
    /// The projects that are in the folders that the config names, once they
    /// were looked for (nothing while they are).
    roots_found: Option<Vec<std::path::PathBuf>>,
    roots_looking: Option<Task<()>>,
    /// Which of those folders were not folders when they were looked for. The disk is asked where the projects are looked for and
    /// never where the page is drawn: a folder on a volume that does not answer would hold the window at every frame.
    roots_missing: Vec<std::path::PathBuf>,
    /// What a program of the palette is called, and what starts it.
    agent_name: Entity<Field>,
    agent_command: Entity<Field>,
    /// Why what was typed for the palette was not taken.
    agent_note: Option<String>,
    /// What another computer is called, and where ssh goes to reach it.
    machine_name: Entity<Field>,
    machine_host: Entity<Field>,
    /// What is done to the computers besides listing them: updating Cursio there, ports, files.
    computers: computers::Extras,
    /// What the schedules did, and what was done to them from the page.
    schedules: schedules::Extras,
    /// Why what was typed for a computer was not taken.
    machine_note: Option<String>,
    /// How the computers that were asked stand, by name.
    standing: HashMap<String, Standing>,
    /// Which build of Cursio is on each computer that answered, against this one.
    builds: HashMap<String, remote::Build>,
    /// The computer that was just added: the steps of reaching it are shown.
    connecting: Option<String>,
    /// The names that the user's ssh config gives to computers.
    ssh_hosts: Vec<crate::machines::SshHost>,
    /// The computer whose agents are listed under it, what is known of the
    /// agents of each computer that was asked, and what was said of a click
    /// that set one up there (which agent, the words, and whether it went wrong).
    agents_there: Option<String>,
    there: HashMap<String, There>,
    there_said: HashMap<String, (welcome::Agent, Vec<String>, bool)>,
    /// The agent that is being set up on a computer, or taken out.
    there_busy: Option<(String, welcome::Agent)>,
    /// The page that is open.
    page: Page,
    /// What is looked for in every page, and where it is typed.
    search: Entity<Field>,
    _search_changes: Subscription,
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
    /// What each agent has of Cursio's tools.
    tools: Vec<ToolEntry>,
    /// The agent whose tools are being put on its list, or taken off it.
    tools_busy: Option<mcp_setup::Agent>,
    /// What was done for an agent, in a few words, and whether it went wrong:
    /// until the page is left.
    tools_said: Vec<(mcp_setup::Agent, String, bool)>,
    /// Whether Claude Code's status line is Cursio's, which is how Cursio is told its limits, and whether that is
    /// being changed; what went wrong when it was, until the page is left.
    claude_limits: bool,
    limits_busy: bool,
    limits_said: Option<String>,
    /// Which of the programs that agents are run over ACP by are on this computer.
    acp_found: HashSet<String>,
    /// Whether the user's shell was asked for them, which it is once.
    acp_asked: bool,
    _acp_look: Option<Task<()>>,
    /// The rows that the search showed in the last frame, in the order they were shown, and the one the keyboard is on.
    results_shown: Vec<(Page, &'static str)>,
    cursor: usize,
    /// How many rows each page has of what is searched for, as the list of pages tells it.
    counts: [usize; Page::ALL.len()],
    /// The row that was gone to, while it is lit, and the place it was laid out at (to scroll to it once).
    flash: Option<Flash>,
    flash_at: std::cell::Cell<Option<usize>>,
    _flash_task: Option<Task<()>>,
    /// The Library page: what the library holds, its form, and the change that is being looked at.
    library: library_page::LibraryPage,
    /// The Chat agents list of the Agents page: how each agent stands, and the form of one of your own.
    catalogue: catalogue_page::CataloguePage,
}

impl SettingsView {
    pub fn new(config: &Config, theme: Theme, chosen: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let program = cx.new(|cx| Field::new("A program, like my-agent", theme, 13.0, window, cx));
        let history_file = cx.new(|cx| {
            let mut field = Field::new("Where the shell keeps it, like ~/.cache/zsh/history", theme, 13.0, window, cx);
            field.preset(&config.terminal.history_file, window, cx);
            field
        });
        let fallback = cx.new(|cx| {
            let mut field = Field::new("Symbols Nerd Font Mono, ...", theme, 13.0, window, cx);
            field.preset(&crate::termfont::list_text(&fallback_names(&config.font)), window, cx);
            field
        });
        let root_field = cx.new(|cx| Field::new("A folder, like ~/code", theme, 13.0, window, cx));
        let agent_name = cx.new(|cx| Field::new("A name, like My agent", theme, 13.0, window, cx));
        let agent_command = cx.new(|cx| Field::new("What starts it, like my-agent --fast", theme, 13.0, window, cx));
        let machine_name = cx.new(|cx| Field::new("Name", theme, 13.0, window, cx));
        let machine_host = cx.new(|cx| Field::new("me@mini.local, or a name from your ssh config", theme, 13.0, window, cx));
        let search = cx.new(|cx| Field::new("Search", theme, 13.0, window, cx));
        let library = library_page::LibraryPage::new(theme, window, cx);
        let catalogue = catalogue_page::CataloguePage::new(config, theme, window, cx);
        let search_changes = cx.subscribe(&search, |this, _, _: &FieldEvent, cx| {
            // What was typed is a new search: the keyboard is on its best row again.
            this.cursor = 0;
            cx.notify();
        });
        let computers = computers::Extras::new(theme, window, cx);
        let view = SettingsView {
            focus: cx.focus_handle(),
            config: config.clone(),
            chosen,
            theme,
            problem: None,
            program,
            bad_name: false,
            history_file,
            fallback,
            mono: None,
            mono_looking: None,
            root_field,
            root_note: None,
            roots_found: None,
            roots_looking: None,
            roots_missing: Vec::new(),
            agent_name,
            agent_command,
            agent_note: None,
            machine_name,
            machine_host,
            computers,
            schedules: schedules::Extras::new(),
            machine_note: None,
            standing: HashMap::new(),
            builds: HashMap::new(),
            connecting: None,
            ssh_hosts: crate::machines::ssh_hosts_kept(),
            agents_there: None,
            there: HashMap::new(),
            there_said: HashMap::new(),
            there_busy: None,
            page: Page::ALL[LAST_PAGE.load(std::sync::atomic::Ordering::Relaxed).min(Page::ALL.len() - 1)],
            search,
            _search_changes: search_changes,
            scroll: ScrollHandle::new(),
            recording: None,
            refused: None,
            trouble: Vec::new(),
            access: speech::access(),
            tools: read_tools(),
            tools_busy: None,
            tools_said: Vec::new(),
            claude_limits: crate::install::usage_on(),
            limits_busy: false,
            limits_said: None,
            acp_found: agents::installed(&acp_programs(), &agents::search_dirs()),
            acp_asked: false,
            _acp_look: None,
            results_shown: Vec::new(),
            cursor: 0,
            counts: [0; Page::ALL.len()],
            flash: None,
            flash_at: std::cell::Cell::new(None),
            _flash_task: None,
            library,
            catalogue,
        };
        window.focus(&view.focus, cx);
        let mut view = view;
        if view.page == Page::Schedules {
            view.look_at_schedules(cx);
        }
        // The page of the agents may be the one that opens first: its list is read, and what a sign-in left is asked again.
        if view.page == Page::Agents {
            view.catalogue_open(cx);
        }
        view.library_refresh(cx);
        view.look_at_ssh_hosts(cx);
        view
    }

    /// ssh's own names are read out of the way of the window (their files are in the home, which may be on a volume that does not
    /// answer), and are shown when they have been read: until then, what was read last.
    fn look_at_ssh_hosts(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async { crate::machines::read_ssh_hosts() }).await;
            let _ = this.update(cx, |this, cx| {
                if this.ssh_hosts != found {
                    this.ssh_hosts = found;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The file says this now.
    pub fn show(&mut self, config: &Config, chosen: ThemeChoice, cx: &mut Context<Self>) {
        let roots_changed = self.config.project_roots != config.project_roots;
        self.config = config.clone();
        self.catalogue_refresh();
        self.chosen = chosen;
        self.problem = None;
        self.look_at_ssh_hosts(cx);
        if roots_changed {
            self.look_in_roots(cx);
        }
        if self.page == Page::Schedules {
            self.look_at_schedules(cx);
        }
        cx.notify();
    }

    /// The page of the other computers, with the keyboard in the field for
    /// the name of one to be added.
    pub fn show_machines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Computers, window, cx);
        self.connecting = None;
        let focus = self.machine_name.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The page of the tools that agents are given.
    pub fn show_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Tools, window, cx);
        cx.notify();
    }

    /// Opens a page, and puts what was searched for away.
    fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        self.page = page;
        LAST_PAGE.store(Page::ALL.iter().position(|known| *known == page).unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
        if page == Page::Projects {
            self.root_note = None;
            self.look_in_roots(cx);
        }
        if page == Page::Agents {
            self.look_for_acp_agents(cx);
            self.catalogue_open(cx);
        }
        if page == Page::Schedules {
            self.look_at_schedules(cx);
        }
        if page == Page::Tools && self.tools_busy.is_none() {
            // What an agent has of the tools may have been changed from outside.
            self.tools = read_tools();
            self.tools_said.clear();
        }
        if page == Page::Tools && !self.limits_busy {
            self.claude_limits = crate::install::usage_on();
            self.limits_said = None;
        }
        if page == Page::Library {
            self.library_open(cx);
        }
        self.search.update(cx, |field, cx| field.clear(window, cx));
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// Types into the search, as an input method would.
    pub fn type_search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |field, cx| field.type_text(text, window, cx));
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
        if self.theme != theme {
            self.theme = theme;
            for field in [
                &self.program,
                &self.agent_name,
                &self.agent_command,
                &self.machine_name,
                &self.machine_host,
                &self.history_file,
                &self.root_field,
                &self.search,
            ] {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            for field in self.library.fields() {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            for field in self.catalogue.fields() {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            cx.notify();
        }
    }

    /// Types into the field of the programs, as an input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.program.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Types into the fields of the palette's programs: the name, or what
    /// starts it.
    pub fn type_agent(&mut self, command: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = if command { &self.agent_command } else { &self.agent_name };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Types into the fields of another computer: its name, or where ssh goes.
    pub fn type_machine(&mut self, host: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = if host { &self.machine_host } else { &self.machine_name };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Types into the field of the history file.
    pub fn type_history(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.history_file.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Puts text in the field of the folder that projects are looked for in,
    /// in place of what was there.
    pub fn type_root(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.root_field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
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
    pub fn describe(&self, cx: &gpui_kit::App) -> String {
        let config = &self.config;
        let searched = self.search.read(cx).text().to_string();
        format!(
            "settings: open\n  page: {}{}\n  theme: {:?}\n  text size: {}\n  font: {}\n  copy on select: {}\n  option as meta: {}\n  visual bell: {}\n  notifications: {}\n  rail: {:?} on the {:?}, undo {} s\n  agents started outside Cursio: {}\n  agents: {}\n  shortcuts: window {}, dictation {}, agents {}; menu bar icon {}{}\n  dictation: {}, key {:?}, send {}, on this Mac {}, language {}\n  microphone: {}\n  notify: bell {}, programs {}, finished after {} s, quiet for {} s\n  palette: {}\n  region: key {}, talk {}\n  machines: {}\n  commands: suggest {}, history at once {}, history file {:?}\n  tab menu: {}\n{}{}",
            self.page.name(),
            if searched.is_empty() { String::new() } else { format!("\n  search: {searched:?}") },
            self.chosen,
            config.font.size,
            config.font.family,
            config.terminal.copy_on_select,
            config.terminal.option_as_meta,
            config.terminal.visual_bell,
            config.notifications.enabled,
            config.rail.show,
            config.rail.side,
            config.rail.undo,
            if config.rail.outside { "shown" } else { "hidden" },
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
            describe_key(config.region.enabled, &config.region.key),
            config.region.talk,
            self.describe_machines(),
            config.terminal.suggest,
            config.terminal.history_at_once,
            config.terminal.history_file,
            config.terminal.tab_menu,
            self.problem.as_ref().map(|problem| format!("  problem: {problem}\n")).unwrap_or_default(),
            self.agent_note.as_ref().map(|note| format!("  palette note: {note}\n")).unwrap_or_default(),
        ) + &self.machine_note.as_ref().map(|note| format!("  machine note: {note}\n")).unwrap_or_default()
            + &self.describe_form(cx)
            + &self.describe_font()
            + &self.describe_computers()
            + &self.library_describe()
            + &self.describe_schedules()
            + &self.catalogue_describe(cx)
    }

    /// What the font section says, for tests: what is chosen, and what that comes to.
    fn describe_font(&self) -> String {
        let font = &self.config.font;
        let installed = self.installed_names();
        format!(
            "  terminal font: {} {} pt, line height {:.2}, ligatures {} ({}), weight {}, fallback [{}], monospace {}\n",
            font.family,
            font.size,
            font.line_height,
            if crate::termfont::ligatures_on(font) { "on" } else { "off" },
            if font.ligatures.is_some() { "set" } else { "by the family" },
            font.weight.word(),
            crate::termfont::fallbacks(font, &installed).join(", "),
            self.mono.as_ref().map_or("not measured".to_string(), |list| format!("{} families", list.len())),
        )
    }

    /// What is typed for a computer, and how far reaching the one that was
    /// just added has come, for tests.
    fn describe_form(&self, cx: &gpui_kit::App) -> String {
        let (name, host) = (self.machine_name.read(cx).text(), self.machine_host.read(cx).text());
        let mut out = String::new();
        if !name.is_empty() || !host.is_empty() {
            out.push_str(&format!("  machine form: name {name:?}, host {host:?}\n"));
        }
        if let Some((name, steps)) =
            self.connecting.as_deref().and_then(|name| Some((name, self.progress(name)?)))
        {
            let marks: Vec<String> = steps.marks.iter().map(|mark| format!("{mark:?}").to_lowercase()).collect();
            out.push_str(&format!("  connecting: {name}, steps {}\n", marks.join(" ")));
        }
        out.push_str(&format!("  scrollback: {}\n", self.config.terminal.scrollback));
        out.push_str(&format!("  interface: {}%, {}\n", self.config.ui_scale.0, self.config.density.word()));
        if !self.results_shown.is_empty() {
            let shown: Vec<String> =
                self.results_shown.iter().map(|(page, title)| format!("{}/{title}", page.name())).collect();
            out.push_str(&format!("  results: {} (the keyboard is on {})\n", shown.join("; "), self.cursor));
            let counts: Vec<String> = Page::ALL
                .iter()
                .zip(self.counts)
                .filter(|(_, count)| *count > 0)
                .map(|(page, count)| format!("{} {count}", page.name()))
                .collect();
            out.push_str(&format!("  counts: {}\n", counts.join(", ")));
        }
        if let Some(flash) = &self.flash {
            out.push_str(&format!("  lit: {} on {}\n", flash.title, flash.page.name()));
        }
        if !self.config.project_roots.is_empty() {
            out.push_str(&format!("  project roots: {}\n", self.config.project_roots.join(", ")));
        }
        if !self.config.project_roots.is_empty()
            && let Some(found) = &self.roots_found
        {
            let names: Vec<String> = found.iter().map(|project| projects::name_of(project)).collect();
            out.push_str(&format!("  projects found: {}\n", names.join(", ")));
        }
        if let Some(note) = &self.root_note {
            out.push_str(&format!("  root note: {note}\n"));
        }
        for machine in &self.config.machines {
            match self.builds.get(machine.name.trim()) {
                Some(remote::Build::Same) => out.push_str(&format!("  build there: {}: same\n", machine.name)),
                Some(remote::Build::Other(id)) => out.push_str(&format!("  build there: {}: other {id}\n", machine.name)),
                Some(remote::Build::Older) => out.push_str(&format!("  build there: {}: older\n", machine.name)),
                None => {}
            }
        }
        if let Some(name) = self.agents_there.as_deref() {
            match self.there.get(name) {
                None | Some(There::Looking) => out.push_str(&format!("  agents there: {name}: looking\n")),
                Some(There::Unsaid(why)) => out.push_str(&format!("  agents there: {name}: unsaid: {why}\n")),
                Some(There::Seen(entries)) => {
                    let list: Vec<String> = entries
                        .iter()
                        .map(|entry| {
                            let how = match &entry.standing {
                                welcome::Standing::Absent => "absent".to_string(),
                                welcome::Standing::Open => "not set up".to_string(),
                                welcome::Standing::Some(have, all) => format!("partly {have} of {all}"),
                                welcome::Standing::Untrusted => "untrusted".to_string(),
                                welcome::Standing::Old => "old".to_string(),
                                welcome::Standing::Done => "set up".to_string(),
                                welcome::Standing::Itself => "needs nothing".to_string(),
                                welcome::Standing::Trouble(problem) => format!("trouble {problem}"),
                            };
                            format!("{} {how}", entry.agent.title())
                        })
                        .collect();
                    out.push_str(&format!("  agents there: {name}: {}\n", list.join(", ")));
                }
            }
            if let Some((agent, lines, bad)) = self.there_said.get(name) {
                for line in lines {
                    out.push_str(&format!("  agents there said ({}{}): {line}\n", agent.title(), if *bad { ", trouble" } else { "" }));
                }
            }
        }
        out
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
                format!("{} = {} ({how}{})", machine.name, machine.host, if machine.watch { ", watched" } else { "" })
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
            (Shortcut::Region, "Pointing at the screen", config.region.enabled, &config.region.key),
            (Shortcut::NextWaiting, "Next agent that waits", !config.next_waiting.trim().is_empty(), &config.next_waiting),
        ]
        .into_iter()
        .find(|(other, _, on, key)| *other != which && *on && hotkey::parse(key).ok() == Some(asked))
        .map(|(_, name, ..)| name)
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
        self.program.update(cx, |field, cx| field.clear(window, cx));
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
            field.update(cx, |field, cx| field.clear(window, cx));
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
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        window.focus(&self.focus, cx);
        self.pick(Pick::AddMachine { name: name.clone(), host: host.clone() }, cx);
        self.connecting = Some(name.clone());
        self.reach(MachineConfig { name, host, command: None, ssh_args: Vec::new(), watch: false }, None, cx);
    }

    /// A name of the ssh config was pointed at: it is the name of the
    /// computer, and where ssh goes.
    fn suggest_machine(&mut self, alias: &str, window: &mut Window, cx: &mut Context<Self>) {
        for field in [&self.machine_name, &self.machine_host] {
            field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.type_text(alias, window, cx);
            });
        }
        self.machine_note = None;
        cx.notify();
    }

    /// The computer is taken off the list, and what was known of it goes.
    fn forget_machine(&mut self, name: String, cx: &mut Context<Self>) {
        self.standing.remove(name.trim());
        self.builds.remove(name.trim());
        self.there.remove(name.trim());
        self.there_said.remove(name.trim());
        self.computers.forget(name.trim());
        if self.agents_there.as_deref() == Some(name.trim()) {
            self.agents_there = None;
        }
        if self.connecting.as_deref() == Some(name.trim()) {
            self.connecting = None;
        }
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
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (answer, build, kept) = cx
                .background_executor()
                .spawn(async move {
                    let answer = remote::reach(&machine);
                    // Which build is there is asked of a computer that answered, and which ones it keeps.
                    let build = if answer.is_ok() { remote::build_there(&machine) } else { None };
                    let kept = if answer.is_ok() { crate::remote_update::look(&crate::remote_update::Job { ssh: &remote::over(&machine), host: &machine.host, dir: crate::remote_update::HOME_DIR }).ok() } else { None };
                    (answer, build, kept)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // It may have been taken off the list while it was asked.
                if this.standing.get(&name) == Some(&Standing::Trying) {
                    let standing = match answer {
                        Ok(()) => Standing::Reached(put),
                        Err(why) => Standing::Failed(why),
                    };
                    match build {
                        Some(build) => this.builds.insert(name.clone(), build),
                        None => this.builds.remove(&name),
                    };
                    this.computers.learned(&name, kept.as_ref());
                    this.standing.insert(name, standing);
                    cx.notify();
                }
            });
        })
        .detach();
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
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// The Agents button: how the agents there stand is listed under the
    /// computer, or put away again.
    fn toggle_agents_there(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.agents_there.as_deref() == Some(name) {
            self.agents_there = None;
            cx.notify();
            return;
        }
        self.agents_there = Some(name.to_string());
        self.look_there(name, cx);
    }

    /// Asks Cursio on the computer how each agent stands there (`cursio hooks
    /// look`, which changes nothing). An older Cursio does not know that, and
    /// is told to be brought up to date.
    fn look_there(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(machine) = self.machine_named(name) else { return };
        if self.there.get(name) == Some(&There::Looking) {
            return;
        }
        self.there.insert(name.to_string(), There::Looking);
        cx.notify();
        let name = name.to_string();
        cx.spawn(async move |this, cx| {
            let told = cx
                .background_executor()
                .spawn(async move { remote::exec(&machine, &["hooks".to_string(), "look".to_string()], false) })
                .await;
            let _ = this.update(cx, |this, cx| {
                // It may have been taken off the list while it was asked.
                if this.machine_named(&name).is_none() {
                    return;
                }
                let now = match told {
                    Ok(done) if done.code == 0 => {
                        let entries = welcome::parse_lines(&done.stdout);
                        if entries.is_empty() {
                            There::Unsaid("Cursio there did not say how the agents are".to_string())
                        } else {
                            There::Seen(entries)
                        }
                    }
                    Ok(_) => There::Unsaid(
                        "Cursio there is older and cannot say what is set up: bring it up to date with Update there".to_string(),
                    ),
                    Err(why) => There::Unsaid(why.to_string()),
                };
                this.there.insert(name, now);
                cx.notify();
            });
        })
        .detach();
    }

    /// Sets an agent up on the computer, or takes what was set up out: Cursio
    /// there does it to the settings of the agent, and says what it did. Only a
    /// click gets here. The computer is looked at again after.
    fn change_there(&mut self, name: &str, agent: welcome::Agent, take_out: bool, cx: &mut Context<Self>) {
        if self.there_busy.is_some() {
            return;
        }
        let Some(machine) = self.machine_named(name) else { return };
        self.there_busy = Some((name.to_string(), agent));
        self.there_said.remove(name);
        cx.notify();
        let name = name.to_string();
        cx.spawn(async move |this, cx| {
            let verb = if take_out { "uninstall" } else { "install" };
            let told = cx
                .background_executor()
                .spawn(async move {
                    remote::exec(&machine, &["hooks".to_string(), verb.to_string(), agent.word().to_string()], false)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (lines, bad) = match told {
                    Ok(done) => {
                        let mut lines: Vec<String> =
                            done.stdout.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect();
                        if done.code != 0 {
                            lines.extend(done.stderr.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string));
                        }
                        (lines, done.code != 0)
                    }
                    Err(why) => (vec![why.to_string()], true),
                };
                this.there_busy = None;
                this.there_said.insert(name.clone(), (agent, lines, bad));
                // How they stand now is what the computer says, not what was hoped.
                this.there.remove(&name);
                this.look_there(&name, cx);
            });
        })
        .detach();
    }

    /// Has Claude Code's status line tell Cursio its limits, or stops that (`cursio hooks install|uninstall claude
    /// --usage`). It is a file of Claude Code's that is changed, so the window does not wait for it.
    fn change_limits(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.limits_busy {
            return;
        }
        self.limits_busy = true;
        self.limits_said = None;
        // The switch is where it was asked to be at once; what it came to is read when it is done.
        self.claude_limits = on;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (_, problem) = cx
                .background_executor()
                .spawn(async move { crate::install::usage_change(if on { "install" } else { "uninstall" }) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.claude_limits = crate::install::usage_on();
                this.limits_busy = false;
                this.limits_said = problem;
                cx.notify();
            });
        })
        .detach();
    }

    /// Gives an agent Cursio's tools, as they are chosen above, or takes them
    /// away. The agent's own command may take a while: the window does not wait.
    fn change_tools(&mut self, agent: mcp_setup::Agent, remove: bool, cx: &mut Context<Self>) {
        if self.tools_busy.is_some() {
            return;
        }
        self.tools_busy = Some(agent);
        self.tools_said.retain(|(said_of, ..)| *said_of != agent);
        cx.notify();
        let serve = self.config.tools.set.options().words();
        cx.spawn(async move |this, cx| {
            let lines = cx
                .background_executor()
                .spawn(async move {
                    match std::env::current_exe() {
                        Ok(exe) => mcp_setup::change_one(agent, remove, false, false, &serve, &exe),
                        Err(error) => vec![mcp_setup::Line::failed(format!("where is cursio? {error}"))],
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.tools = read_tools();
                this.tools_busy = None;
                // What went wrong is told as it was; what went right in a few words.
                let said = match lines.iter().find(|line| line.bad) {
                    Some(line) => (line.text.clone(), true),
                    None if remove => ("Taken away".to_string(), false),
                    None => ("Given: it takes them up the next time it starts".to_string(), false),
                };
                this.tools_said.push((agent, said.0, said.1));
                cx.notify();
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
        let in_search = self.search.read(cx).focus.is_focused(window);
        let in_history = self.history_file.read(cx).focus.is_focused(window);
        let in_fallback = self.fallback.read(cx).focus.is_focused(window);
        let in_root = self.root_field.read(cx).focus.is_focused(window);
        let in_library = self.library_has_keyboard(window, cx);
        let in_catalogue = self.catalogue_has_keyboard(window, cx);
        let in_field = in_program || in_name || in_command || in_machine || in_host || in_search || in_history || in_root || in_fallback
            || in_library
            || in_catalogue
            || self.computers.is_typing(window, cx);
        if self.computers_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let held = &event.keystroke.modifiers;
        let bare = !held.control && !held.alt && !held.shift && !held.platform;
        match event.keystroke.key.as_str() {
            "escape" => {
                if in_program && !self.program.read(cx).text().is_empty() {
                    self.bad_name = false;
                    self.program.update(cx, |field, cx| field.clear(window, cx));
                } else if in_name && !self.agent_name.read(cx).text().is_empty() {
                    self.agent_note = None;
                    self.agent_name.update(cx, |field, cx| field.clear(window, cx));
                } else if in_command && !self.agent_command.read(cx).text().is_empty() {
                    self.agent_note = None;
                    self.agent_command.update(cx, |field, cx| field.clear(window, cx));
                } else if in_machine && !self.machine_name.read(cx).text().is_empty() {
                    self.machine_note = None;
                    self.machine_name.update(cx, |field, cx| field.clear(window, cx));
                } else if in_host && !self.machine_host.read(cx).text().is_empty() {
                    self.machine_note = None;
                    self.machine_host.update(cx, |field, cx| field.clear(window, cx));
                } else if in_root && !self.root_field.read(cx).text().is_empty() {
                    self.root_note = None;
                    self.root_field.update(cx, |field, cx| field.clear(window, cx));
                } else if in_library && self.library_escape(window, cx) {
                    // The field of the library's form was emptied.
                } else if in_catalogue && self.catalogue_escape(window, cx) {
                    // The field of the form of an agent of your own was emptied.
                } else if !self.search.read(cx).text().is_empty() {
                    // What was searched for goes first; the page that was
                    // open is back, and the keyboard with it.
                    self.search.update(cx, |field, cx| field.clear(window, cx));
                    window.focus(&self.focus, cx);
                } else {
                    cx.emit(SettingsEvent::Close);
                }
                cx.stop_propagation();
            }
            "enter" if in_program => {
                self.add_program(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_history => {
                self.use_history_file(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_fallback => {
                self.use_fallback(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_root => {
                self.add_root(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_library => {
                self.library_add(window, cx);
                cx.stop_propagation();
            }
            "enter" if in_catalogue => {
                self.catalogue_submit(window, cx);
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
            // The two fields of a form: Tab goes to the other, and Shift-Tab back.
            "tab" if in_name || in_command || in_machine || in_host => {
                let to = if in_name {
                    &self.agent_command
                } else if in_command {
                    &self.agent_name
                } else if in_machine {
                    &self.machine_host
                } else {
                    &self.machine_name
                };
                let focus = to.read(cx).focus.clone();
                window.focus(&focus, cx);
                cx.stop_propagation();
            }
            "tab" if in_library => {
                self.library_tab(held.shift, window, cx);
                cx.stop_propagation();
            }
            "tab" if in_catalogue => {
                self.catalogue_tab(held.shift, window, cx);
                cx.stop_propagation();
            }
            // Tab does not go on to what is behind the settings.
            "tab" => cx.stop_propagation(),
            // What was found: the arrows move through it and Return goes to the row; with nothing found it has nothing to say.
            "enter" if in_search => {
                self.open_result(self.cursor, window, cx);
                cx.stop_propagation();
            }
            "down" | "up" if in_search && !self.results_shown.is_empty() => {
                self.move_result(event.keystroke.key == "down", cx);
                cx.stop_propagation();
            }
            // Looking for something: a slash, as in a browser, or Cmd-F.
            "/" if bare && !in_field => self.focus_search(window, cx),
            "f" if held.platform && !held.control && !held.alt => self.focus_search(window, cx),
            // The pages, one after the other, with the arrows.
            "down" | "up" if bare && !in_field && self.search.read(cx).text().is_empty() => {
                self.go(self.page.next(event.keystroke.key == "down"), window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.search.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
        cx.stop_propagation();
    }

    // ---- the controls ------------------------------------------------------

    fn switch(&self, id: &'static str, on: bool, pick: fn(bool) -> Pick, cx: &mut Context<Self>) -> Stateful<Div> {
        self.switch_for(id, id.to_string(), on, pick, cx)
    }

    /// A switch among many of its kind: what is named in the harness is `name`.
    fn switch_for(
        &self,
        id: impl Into<ElementId>,
        name: String,
        on: bool,
        pick: impl Fn(bool) -> Pick + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        // The library's switch: it glides to its other end by itself, takes the keyboard
        // (Tab to it, Space flips it) and shows where the keyboard is.
        let id: ElementId = id.into();
        named(
            // A flex box, so that the mark of its name (which is out of the flow) is at its
            // start, and not after the switch.
            div().id(id.clone()).flex().flex_none().child(
                Switch::new((id, "switch"))
                    .checked(on)
                    .on_click(cx.listener(move |this, flipped: &bool, _, cx| this.pick(pick(*flipped), cx))),
            ),
            move || name.clone(),
        )
    }

    /// The switch of Claude Code's limits: not a setting of Cursio's (it is not in the config), so it has its own
    /// listener instead of a `Pick`.
    fn limits_switch(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let id: ElementId = "claude-limits".into();
        named(
            div().id(id.clone()).flex().flex_none().child(
                Switch::new((id, "switch"))
                    .checked(self.claude_limits)
                    .on_click(cx.listener(|this, flipped: &bool, _, cx| this.change_limits(*flipped, cx))),
            ),
            || "claude-limits".to_string(),
        )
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
        // The library's row of choices: the chosen one is raised, and the raising glides
        // from one to the next.
        let chosen = options.iter().position(|(_, value)| *value == current);
        let values: Vec<T> = options.iter().map(|(_, value)| value.clone()).collect();
        let tabs = options.into_iter().enumerate().map(|(ix, (label, _))| {
            let slug = probe::slug(&label, || ix.to_string());
            named(Tab::new().label(label), move || format!("{id}-{slug}"))
        });
        div().flex_none().child(
            TabBar::new(id)
                .segmented()
                .with_size(Size::Small)
                .when_some(chosen, |bar, chosen| bar.selected_index(chosen))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    if let Some(value) = values.get(*ix) {
                        this.pick(pick(value.clone()), cx);
                    }
                }))
                .children(tabs),
        )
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
        let button = |which: usize, icon: &'static str, pick: Option<Pick>, cx: &mut Context<Self>| {
            named(
                controls::icon_button((id, which), icon, theme)
                    .disabled(pick.is_none())
                    .when_some(pick, |button, pick| {
                        button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))
                    }),
                move || format!("{id}-{}", if which == 0 { "down" } else { "up" }),
            )
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .child(button(0, assets::MINUS, down, cx))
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
            .child(button(1, assets::PLUS, up, cx))
    }

    /// A setting: its name, what it does in words that can be read, and the
    /// control that changes it.
    fn row(&self, title: &'static str, detail: &'static str, words: &'static str, control: impl IntoElement) -> Item {
        let told = Some((SharedString::from(detail), self.theme.text_dim));
        self.row_told(title, told, words, control)
    }

    /// A row whose words under the title may be of another colour, and not
    /// known beforehand.
    fn row_told(
        &self,
        title: &'static str,
        detail: Option<(SharedString, Hsla)>,
        words: &'static str,
        control: impl IntoElement,
    ) -> Item {
        Item::Row(Row { title, detail, words, control: control.into_any_element() })
    }

    fn rule(&self) -> Div {
        div().flex_none().h(px(1.0)).bg(self.theme.card_border)
    }

    /// What is on a page, as it is laid out: a line between rows, and a word
    /// over each group.
    fn lay_out(&self, items: Vec<Item>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut laid = Vec::new();
        let mut after_row = false;
        let mut after_heading = false;
        for (ix, item) in items.into_iter().enumerate() {
            let under_heading = std::mem::replace(&mut after_heading, false);
            match item {
                Item::Heading(text) => {
                    after_row = false;
                    after_heading = true;
                    laid.push(
                        self.caption(text)
                            .pt(px(if ix == 0 { 0.0 } else { SECTION_GAP }))
                            .pb(px(4.0))
                            .into_any_element(),
                    );
                }
                Item::Row(row) => {
                    if after_row {
                        laid.push(self.rule().into_any_element());
                    }
                    after_row = true;
                    // With words under the title the control stands on the title's line, whatever the words come to;
                    // with none it is the middle of the row.
                    let told = row.detail.is_some();
                    let lit = self.flash.as_ref().is_some_and(|flash| flash.page == self.page && flash.title == row.title);
                    if lit && self.flash.as_ref().is_some_and(|flash| !flash.scrolled.get()) {
                        self.flash_at.set(Some(laid.len()));
                    }
                    laid.push(
                        div()
                            .flex_none()
                            .relative()
                            .when(lit, |line| {
                                // A wash that fades where motion is wanted, and stays while the row is lit where it is not.
                                let wash = div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(px(-controls::SM))
                                    .right(px(-controls::SM))
                                    .rounded(px(controls::RADIUS_CARD))
                                    .bg(theme.accent.opacity(0.16));
                                line.child(widgets::eased(widgets::moves(), wash, "settings-flash", FLASH, |wash: Div, done| {
                                    wash.opacity(widgets::Motion::clear(done, FLASH, widgets::Motion::FAST, widgets::Motion::SLOW))
                                }))
                            })
                            .min_h(px(crate::scale::row_height(crate::scale::Row::Setting)))
                            .py(px(crate::scale::row_pad(crate::scale::Row::Setting)))
                            .flex()
                            .when(told, |line| line.items_start())
                            .when(!told, |line| line.items_center())
                            .gap(px(controls::XL))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .line_height(px(TITLE_LINE))
                                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                                            .text_color(theme.text)
                                            .child(row.title),
                                    )
                                    .when_some(row.detail, |column, (detail, color)| {
                                        column.child(
                                            div()
                                                .text_size(px(12.0))
                                                .line_height(px(17.0))
                                                .text_color(color)
                                                .child(detail),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .when(told, |control| control.h(px(TITLE_LINE)))
                                    .child(row.control),
                            )
                            .into_any_element(),
                    );
                }
                Item::Block { body, .. } => {
                    after_row = false;
                    // A block has a word over it of its own, so it is a section: the room a
                    // heading has, unless a heading is what it follows.
                    if ix > 0 && !under_heading {
                        laid.push(div().flex_none().h(px(SECTION_GAP)).into_any_element());
                    }
                    laid.push(body);
                }
                Item::Trouble(line) => {
                    after_row = false;
                    laid.push(
                        div()
                            .flex_none()
                            .pt(px(8.0))
                            .text_size(px(12.0))
                            .text_color(theme.danger)
                            .child(line)
                            .into_any_element(),
                    );
                }
            }
        }
        laid
    }

    /// A line to type in. A click in it puts the keyboard there, and the
    /// keyboard being there is seen.
    fn text_box(
        &self,
        id: &'static str,
        field: &Entity<Field>,
        refused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        let focus = field.read(cx).focus.clone();
        let focused = focus.is_focused(window);
        named(
            div()
                .id(id)
                .min_w_0()
                .h(px(controls::CONTROL))
                .px(px(controls::SM + 2.0))
                .flex()
                .items_center()
                .rounded(px(controls::RADIUS))
                .bg(theme.chip)
                .border_1()
                .border_color(if refused {
                    theme.danger
                } else if focused {
                    theme.accent
                } else {
                    gpui_kit::transparent_black()
                })
                .when(focused && !refused, |boxed| boxed.shadow(controls::focus_ring(&theme)))
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(div().flex_1().min_w_0().child(field.clone())),
            || id.to_string(),
        )
    }

    /// A row under a field, of its own, so that nothing moves when what was
    /// typed is refused.
    fn note_under_field(&self, note: Option<SharedString>) -> Div {
        div()
            .h(px(NOTE_HEIGHT))
            .px(px(2.0))
            .text_size(px(12.0))
            .text_color(self.theme.danger)
            .when_some(note, |row, note| row.child(note))
    }

    /// A word in capitals over a section of a page: the same over a group of rows and over a form.
    fn caption(&self, title: impl AsRef<str>) -> Div {
        div()
            .flex_none()
            .text_size(px(11.5))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(self.theme.text_dim)
            .child(title.as_ref().to_uppercase())
    }

    /// What a section is for, in words that are read once.
    fn lead(&self, about: &'static str) -> Div {
        div().flex_none().text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(about)
    }

    /// What a block says of itself, over its form: the word over it, and what it is for.
    fn block_title(&self, title: &'static str, about: &'static str) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(self.caption(title))
            .when(!about.is_empty(), |column| column.child(self.lead(about)))
    }

    /// What was added, as a list: one card, a line between one and the next. The lists of
    /// computers, of folders, of programs and of agents are all this.
    fn list_card(&self, rows: Vec<Div>) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(controls::RADIUS_CARD))
            .border_1()
            .border_color(theme.card_border)
            .children(
                rows.into_iter().enumerate().map(|(ix, row)| row.when(ix > 0, |row| row.border_t_1().border_color(theme.card_border))),
            )
    }

    /// One line of such a list: room to read it, and what can be done with it at the right.
    fn list_row(&self) -> Div {
        div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(14.0))
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .flex().items_center().gap(px(12.0))
    }

    /// The agents that can be given Cursio's tools: which have them, and a
    /// button for what can be done about it.
    fn tools_agents(&self, cx: &mut Context<Self>) -> Div {
        use mcp_setup::Standing as Has;
        let theme = self.theme;
        let wanted = self.config.tools.set.options();
        let words = wanted.words();
        let rows = self.tools.iter().enumerate().map(|(ix, entry)| {
            let agent = entry.agent;
            let slug = probe::slug(agent.title(), String::new);
            let busy = self.tools_busy == Some(agent);
            // What it says, in what colour; the button that gives or updates, and whether there is one that takes away.
            let (detail, color, give, take) = if busy {
                ("Working on it\u{2026}".to_string(), theme.text_dim, None, false)
            } else if !entry.here {
                ("Not found on this Mac".to_string(), theme.text_faint, None, false)
            } else {
                match &entry.standing {
                    Has::Absent => ("Has none of them".to_string(), theme.text_dim, Some("Give"), false),
                    Has::Current(serve) if *serve == words => {
                        (format!("Has them: it can {}", wanted.can()), theme.accent, None, true)
                    }
                    Has::Current(serve) => {
                        let can = crate::mcp::Options::parse(serve).map(|options| options.can()).unwrap_or_default();
                        (format!("Has another set: it can {can}. Update gives it the one chosen above"), theme.text_dim, Some("Update"), true)
                    }
                    Has::Elsewhere { command, gone: true } => {
                        (format!("Starts {command} for them, which is not there any more"), theme.text_dim, Some("Update"), true)
                    }
                    Has::Elsewhere { command, gone: false } => {
                        (format!("Starts {command} for them, which is not this Cursio"), theme.text_dim, Some("Update"), true)
                    }
                    Has::Broken(why) => (why.clone(), theme.danger, None, false),
                }
            };
            let said = self.tools_said.iter().find(|(said_of, ..)| *said_of == agent);
            let give = give.map(|label| {
                let slug = slug.clone();
                named(
                    widgets::button(("tools-give", ix), label, Kind::Primary, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.change_tools(agent, false, cx))),
                    move || format!("tools-give-{slug}"),
                )
            });
            let take = take.then(|| {
                let slug = slug.clone();
                named(
                    widgets::button(("tools-take", ix), "Take away", Kind::Quiet, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.change_tools(agent, true, cx))),
                    move || format!("tools-take-{slug}"),
                )
            });
            let dim = !entry.here;
            let face = match crate::mark::auto_logo(agent.title()) {
                Some(path) => widgets::Face::Logo(path),
                None => widgets::Face::Initials(crate::rail::monogram(agent.title())),
            };
            self.list_row()
                .child(
                    div()
                        .when(dim, |this| this.opacity(0.5))
                        .child(widgets::disc(28.0, crate::mark::auto_rgb(agent.title()), face, None, theme)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(if dim { theme.text_faint } else { theme.text })
                                .child(agent.title()),
                        )
                        .child(div().text_size(px(12.0)).text_color(color).child(SharedString::from(detail)))
                        .when_some(said, |column, (_, text, bad)| {
                            column.child(
                                div()
                                    .pt(px(2.0))
                                    .text_size(px(11.0))
                                    .text_color(if *bad { theme.danger } else { theme.text_dim })
                                    .child(SharedString::from(text.clone())),
                            )
                        }),
                )
                .child(div().flex_none().flex().gap(px(6.0)).children(take).children(give))
        });
        self.list_card(rows.collect())
    }

    fn programs(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let listed = &self.config.agent_programs;
        let chips: Vec<_> = listed
            .iter()
            .enumerate()
            .map(|(ix, program)| {
                let forget = program.clone();
                div()
                    .flex_none()
                    .h(px(28.0))
                    .pl(px(11.0))
                    .pr(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .rounded(px(controls::RADIUS))
                    .bg(theme.chip)
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .child(SharedString::from(program.clone()))
                    .child(named(
                        controls::icon_button(("forget-agent", ix), assets::CLOSE, theme).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.pick(Pick::Forget(forget.clone()), cx),
                        )),
                        move || format!("forget-agent-{ix}"),
                    ))
            })
            .collect();
        let field = self.text_box("program-field", &self.program, self.bad_name, window, cx).flex_1();
        let ready = !self.program.read(cx).text().trim().is_empty();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(
                "Programs that are agents",
                "Cursio follows the coding agents it knows by name. A program added here is followed too, in \
                 the rail and in notifications. Cursio also offers to track a program that looks like an agent.",
            ))
            .when(!listed.is_empty(), |column| column.child(div().flex().flex_wrap().gap(px(6.0)).children(chips)))
            .child(div().flex().items_center().gap(px(8.0)).child(field).child(named(
                widgets::button("add-program", "Add", Kind::Primary, theme)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_program(window, cx))),
                || "add-program".to_string(),
            )))
            .child(self.note_under_field(self.bad_name.then(|| {
                SharedString::from("That is not the name of a program: letters, digits and - _ . + only.")
            })))
    }

    /// The agents that can be run in their own screen or over ACP, each with
    /// a switch: the ones that are on this computer, and the ones that were
    /// switched on.
    fn over_acp(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let shown: Vec<&'static str> = agents::both_ways()
            .into_iter()
            .filter(|name| {
                agents::starts_as_chat(&self.config, name)
                    || agents::needs_over_acp(name).is_some_and(|program| self.acp_found.contains(program))
            })
            .collect();
        let none = shown.is_empty();
        let rows: Vec<Div> = shown
            .into_iter()
            .enumerate()
            .map(|(ix, name)| {
                let on = agents::starts_as_chat(&self.config, name);
                let here = agents::needs_over_acp(name).is_some_and(|program| self.acp_found.contains(program));
                let slug = probe::slug(name, || ix.to_string());
                let face = match crate::mark::auto_logo(name) {
                    Some(path) => widgets::Face::Logo(path),
                    None => widgets::Face::Initials(crate::rail::monogram(name)),
                };
                let (said, color) = match (on, here) {
                    (true, false) => ("A chat first, but it is not found on this computer", theme.warn),
                    (true, true) => ("A chat first: Cursio draws it, and is told what it asks and what it does", theme.text_dim),
                    (false, _) => ("Its own screen first, as in any terminal", theme.text_dim),
                };
                self.list_row()
                    .child(widgets::disc(28.0, crate::mark::auto_rgb(name), face, None, theme))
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
                                    .child(name),
                            )
                            .child(div().text_size(px(12.0)).text_color(color).child(said)),
                    )
                    .child(self.switch_for(
                        ("acp-agent", ix),
                        format!("acp-{slug}"),
                        on,
                        move |on| Pick::AcpAgent(name.to_string(), on),
                        cx,
                    ))
            })
            .collect();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(
                "How they start",
                "These agents can be worked with in two ways: as a chat, which Cursio draws (ACP is a protocol that \
                 many agents speak: the agent tells Cursio exactly what it does and what it asks), and in its own \
                 screen, as in any terminal. On, Enter in the palette starts the chat, and Alt-Enter the screen; \
                 off, the other way round. Either is one switch away in a pane. Only agents found on this \
                 computer are listed.",
            ))
            .when(none, |column| {
                column.child(self.list_card(vec![div().child(
                    controls::state_block(controls::Phase::Empty, controls::Room::Panel, "No agent that speaks ACP was found here", &theme)
                        .icon(assets::BOT)
                        .named("state-acp-none"),
                )]))
            })
            .when(!none, |column| column.child(self.list_card(rows)))
    }

    /// The programs that the palette starts, which the user named.
    fn palette_agents(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let listed: Vec<_> = self
            .config
            .agents
            .iter()
            .enumerate()
            .map(|(ix, one)| {
                let forget = one.name.clone();
                self.list_row()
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
                            .text_size(px(12.0))
                            .text_color(theme.text_dim)
                            .child(SharedString::from(one.command.clone())),
                    )
                    .child(named(
                        controls::icon_button(("forget-palette", ix), assets::CLOSE, theme).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| this.pick(Pick::ForgetAgent(forget.clone()), cx),
                        )),
                        move || format!("forget-palette-{ix}"),
                    ))
            })
            .collect();
        let name = self.text_box("agent-name", &self.agent_name, false, window, cx).flex_none().w(px(FORM_NAME));
        let command = self.text_box("agent-command", &self.agent_command, false, window, cx).flex_1();
        let ready = !self.agent_name.read(cx).text().trim().is_empty() && !self.agent_command.read(cx).text().trim().is_empty();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(
                "Programs for the palette",
                "What the command palette (\u{2318}P) starts in a new tab, besides the agents Cursio knows. \
                 What starts it is typed as you would type it in a terminal.",
            ))
            .when(!listed.is_empty(), |column| column.child(self.list_card(listed)))
            .child(div().flex().items_center().gap(px(8.0)).child(name).child(command).child(named(
                widgets::button("add-agent", "Add", Kind::Primary, theme)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_agent(window, cx))),
                || "add-agent".to_string(),
            )))
            .child(self.note_under_field(self.agent_note.clone().map(SharedString::from)))
    }

    /// How a computer of the list stands, in a word, and in what colour; and
    /// the dot that says it before the word is read.
    fn standing_of(&self, name: &str) -> (&'static str, Hsla, Option<Hsla>) {
        let theme = self.theme;
        match self.standing.get(name) {
            None => ("Not asked yet", theme.text_dim, None),
            Some(Standing::Trying) => ("Asking\u{2026}", theme.text_dim, None),
            Some(Standing::Installing) => ("Putting Cursio there\u{2026}", theme.text_dim, None),
            Some(Standing::Reached(_)) => ("Ready", theme.ok, Some(theme.ok)),
            Some(Standing::Failed(why)) if remote::is_missing(why) => {
                ("Cursio is not there yet", theme.warn, Some(theme.waiting))
            }
            Some(Standing::Failed(_)) => ("Cannot be reached", theme.danger, Some(theme.danger)),
        }
    }

    /// The other computers, which Cursio reaches over ssh: the ones that are added.
    fn machine_list(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let rows: Vec<Div> = self
            .config
            .machines
            .iter()
            .enumerate()
            .map(|(ix, machine)| {
                let name = machine.name.trim().to_string();
                let standing = self.standing.get(&name);
                let (word, color, dot) = self.standing_of(&name);
                let missing = matches!(standing, Some(Standing::Failed(why)) if remote::is_missing(why));
                let reached = matches!(standing, Some(Standing::Reached(_)));
                let asking = self.asking(&name);
                // What went wrong is told under the computer, unless the
                // steps of reaching it, which say it, are on the page.
                let told: Vec<String> = match standing {
                    _ if self.connecting.as_deref() == Some(name.as_str()) => Vec::new(),
                    Some(Standing::Failed(why)) => why.lines().map(str::to_string).collect(),
                    Some(Standing::Reached(Some(put))) => vec![format!("Cursio was put at {put}, and answers there")],
                    _ => Vec::new(),
                };
                let failed = matches!(standing, Some(Standing::Failed(_)));
                // Whether the Cursio there is this build, once the computer has answered.
                let build = self.builds.get(&name).filter(|_| reached);
                let behind = build.is_some_and(remote::Build::is_behind);
                let (try_name, install_name, forget_name, open_name) =
                    (name.clone(), name.clone(), machine.name.clone(), machine.name.clone());
                let (agents_name, update_name, watch_name) = (name.clone(), name.clone(), name.clone());
                let agents_open = reached && self.agents_there.as_deref() == Some(name.as_str());
                div()
                    .flex_none()
                    .px(px(14.0))
                    .py(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .min_h(px(32.0))
                            .child(match dot {
                                Some(color) => widgets::dot(color, 8.0),
                                None => div().size(px(8.0)).flex_none().rounded_full().border_1().border_color(theme.text_faint),
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_size(px(13.5))
                                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                                            .text_color(theme.text)
                                            .child(SharedString::from(name.clone())),
                                    )
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .font_family(mono.clone())
                                            .text_size(px(11.5))
                                            .text_color(theme.text_dim)
                                            .child(SharedString::from(machine.host.clone())),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.5))
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .text_color(color)
                                    .child(word),
                            )
                            // Watched: its agents are on the rail whether or not it is open, asked after every few seconds.
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("Watch"))
                                    .child(self.switch_for(
                                        ("watch-machine", ix),
                                        format!("watch-machine-{ix}"),
                                        machine.watch,
                                        move |on| Pick::WatchMachine(watch_name.clone(), on),
                                        cx,
                                    )),
                            )
                            .when(reached, |row| {
                                row.child(named(
                                    widgets::button(("open-machine", ix), "Open", Kind::Primary, theme).on_click(
                                        cx.listener(move |_, _: &ClickEvent, _, cx| {
                                            cx.emit(SettingsEvent::OpenMachine(open_name.clone()))
                                        }),
                                    ),
                                    move || format!("open-machine-{ix}"),
                                ))
                                .child(named(
                                    widgets::button(
                                        ("agents-machine", ix),
                                        "Agents",
                                        if agents_open { Kind::Primary } else { Kind::Secondary },
                                        theme,
                                    )
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.toggle_agents_there(&agents_name, cx)
                                    })),
                                    move || format!("agents-machine-{ix}"),
                                ))
                                .child(named(
                                    widgets::button(
                                        ("update-machine", ix),
                                        "Update there",
                                        if behind { Kind::Primary } else { Kind::Secondary },
                                        theme,
                                    )
                                        .when(asking, |button| button.opacity(0.5))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            this.update_machine(&update_name, false, cx)
                                        })),
                                    move || format!("update-machine-{ix}"),
                                ))
                            })
                            .when(missing, |row| {
                                row.child(named(
                                    widgets::button(("install-machine", ix), "Install there", Kind::Primary, theme)
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            this.install_machine(&install_name, cx)
                                        })),
                                    move || format!("install-machine-{ix}"),
                                ))
                            })
                            .child(named(
                                widgets::button(
                                    ("try-machine", ix),
                                    if failed && !missing { "Try again" } else { "Check" },
                                    Kind::Secondary,
                                    theme,
                                )
                                .when(asking, |button| button.opacity(0.5))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.try_machine(&try_name, cx))),
                                move || format!("try-machine-{ix}"),
                            ))
                            .child(named(
                                controls::icon_button(("forget-machine", ix), assets::CLOSE, theme).on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| this.forget_machine(forget_name.clone(), cx),
                                )),
                                move || format!("forget-machine-{ix}"),
                            )),
                    )
                    .when(!told.is_empty(), |column| {
                        column.child(
                            div()
                                .pl(px(18.0))
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .text_color(if failed && !missing { theme.danger } else { theme.text_dim })
                                .children(told.into_iter().map(|line| div().child(SharedString::from(line)))),
                        )
                    })
                    .when_some(build, |column, build| {
                        column.child(
                            div()
                                .pl(px(18.0))
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .text_color(if behind { theme.warn } else { theme.text_dim })
                                .child(SharedString::from(match build {
                                    remote::Build::Same => format!("The Cursio there is this one (build {})", crate::BUILD),
                                    remote::Build::Other(id) => format!(
                                        "Another build of Cursio is there ({id}; this one is {}): Update there puts this one there",
                                        crate::BUILD
                                    ),
                                    remote::Build::Older => {
                                        "An older Cursio is there, which cannot say which build it is: Update there puts this one there".to_string()
                                    }
                                })),
                        )
                    })
                    .child(self.computers_under(&name, ix, window, cx))
                    .when(agents_open, |column| column.child(self.agents_block(&name, cx)))
            })
            .collect();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.caption("Your computers"))
            .child(self.list_card(rows))
    }

    /// A way to add a computer: what it is called, where ssh goes, and the names that the ssh config gives.
    fn machine_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        // The computers that the person's ssh knows: the names its config gives, and under them, quieter, the ones that
        // ssh has been to (known_hosts). One that Cursio has on its list already is marked, and is not offered again.
        let used: Vec<(String, String)> = self.config.machines.iter().map(|one| (one.name.clone(), one.host.clone())).collect();
        let typed = self.machine_name.read(cx).text().trim().to_string();
        let chips = |found: crate::machines::Found, most: usize, cx: &mut Context<Self>| -> Vec<AnyElement> {
            self.ssh_hosts
                .iter()
                .filter(|host| host.found == found)
                .take(most)
                .map(|host| {
                    let alias = host.name.clone();
                    if host.is_used(&used) {
                        return named(
                            controls::chip(SharedString::from(format!("ssh-used-{alias}")), SharedString::from(alias.clone()), theme)
                                .icon(assets::CHECK)
                                .selected(true)
                                .opacity(0.7),
                            move || format!("ssh-used-{alias}"),
                        )
                        .into_any_element();
                    }
                    let chosen = typed.eq_ignore_ascii_case(&alias);
                    let pointed = alias.clone();
                    let label = alias.clone();
                    named(
                        widgets::chip(SharedString::from(format!("ssh-host-{alias}")), SharedString::from(alias.clone()), chosen, theme)
                            .when(found == crate::machines::Found::KnownHosts, |chip| chip.opacity(0.7))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.suggest_machine(&pointed, window, cx))),
                        move || format!("ssh-host-{label}"),
                    )
                    .into_any_element()
                })
                .collect()
        };
        let suggestions = chips(crate::machines::Found::Config, 10, cx);
        let seen_before = chips(crate::machines::Found::KnownHosts, 8, cx);
        // Where the one that is named in the first field goes, when its config says.
        let goes_to = self
            .ssh_hosts
            .iter()
            .find(|host| host.name.eq_ignore_ascii_case(&typed))
            .and_then(|host| host.detail())
            .map(|detail| format!("ssh goes to {detail}"));

        let name = self.text_box("machine-name", &self.machine_name, false, window, cx).flex_none().w(px(FORM_NAME));
        let host = self.text_box("machine-host", &self.machine_host, false, window, cx).flex_1();
        let steps = self.connecting.as_deref().and_then(|name| self.steps(name));
        let ready = !typed.is_empty() && !self.machine_host.read(cx).text().trim().is_empty();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(
                "Add a computer",
                "Cursio goes there over ssh, with your own keys, and asks for nothing. The terminals it \
                 has there open as tabs next to the ones here.",
            ))
            .when(!suggestions.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().mr(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim).child("From your ssh config"))
                        .children(suggestions),
                )
            })
            .when(!seen_before.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().mr(px(4.0)).text_size(px(12.0)).text_color(theme.text_faint).child("ssh has been to"))
                        .children(seen_before),
                )
            })
            .when_some(goes_to, |column, goes_to| {
                column.child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(goes_to)))
            })
            .child(div().flex().items_center().gap(px(8.0)).child(name).child(host).child(named(
                widgets::button("add-machine", "Connect", Kind::Primary, theme)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_machine(window, cx))),
                || "add-machine".to_string(),
            )))
            .child(self.note_under_field(self.machine_note.clone().map(SharedString::from)))
            .when_some(steps, |column, steps| column.child(steps))
    }

    /// The agents on a computer, and how each stands with Cursio there, with a
    /// button for what a click could do: Cursio there writes into the settings
    /// of an agent only when it is pressed, and keeps the file as it was.
    fn agents_block(&self, name: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let said = self.there_said.get(name);
        let busy = self.there_busy.as_ref().filter(|(machine, _)| machine == name).map(|(_, agent)| *agent);
        let mut block = div()
            .ml(px(18.0))
            .mt(px(2.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .p(px(10.0))
            .rounded(px(controls::RADIUS))
            .bg(theme.chip)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(format!(
                        "So that the agents on {name} tell Cursio when they work, wait or are done. Set up writes into \
                         the agent\u{2019}s own settings there, and only when you press it: the file as it was is kept beside it."
                    ))),
            );
        match self.there.get(name) {
            None | Some(There::Looking) => {
                block = block.child(controls::state_block(controls::Phase::Loading, controls::Room::Panel, "Looking\u{2026}", &theme));
            }
            Some(There::Unsaid(why)) => {
                let (again, mono) = (name.to_string(), SharedString::from(self.config.font.family.clone()));
                block = block.child(
                    controls::state_block(controls::Phase::Failed, controls::Room::Panel, "Could not ask the agents there", &theme)
                        .hint("Check that Cursio answers on that computer.")
                        .reason(why, mono)
                        .retry(
                            format!("there-try-again-{}", probe::slug(name, || "computer".to_string())),
                            cx.listener(move |this, _: &ClickEvent, _, cx| this.look_there(&again, cx)),
                        ),
                );
            }
            Some(There::Seen(entries)) => {
                let mut absent: Vec<&'static str> = Vec::new();
                for (ix, entry) in entries.iter().enumerate() {
                    if entry.standing == welcome::Standing::Absent {
                        absent.push(entry.agent.title());
                        continue;
                    }
                    block = block.child(self.agent_there_row(name, ix, entry, said, busy, cx));
                }
                if !absent.is_empty() {
                    block = block.child(
                        div()
                            .pt(px(4.0))
                            .text_size(px(11.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(format!("Not found on {name}: {}", absent.join(", ")))),
                    );
                }
            }
        }
        block
    }

    /// One agent on a computer: what it is, how it stands there, and the button.
    fn agent_there_row(
        &self,
        machine: &str,
        ix: usize,
        entry: &welcome::Entry,
        said: Option<&(welcome::Agent, Vec<String>, bool)>,
        busy: Option<welcome::Agent>,
        cx: &mut Context<Self>,
    ) -> Div {
        use welcome::Standing as How;
        let theme = self.theme;
        let agent = entry.agent;
        let (detail, color) = match &entry.standing {
            How::Absent => (String::new(), theme.text_dim),
            How::Open => ("Not set up".to_string(), theme.text_dim),
            How::Some(have, all) => (format!("{have} of {all} hooks are in"), theme.warn),
            How::Untrusted => ("The hooks are in, and Codex does not trust them yet".to_string(), theme.warn),
            How::Old => ("An older Cursio\u{2019}s extension is there".to_string(), theme.warn),
            How::Done => (format!("Set up in {}", entry.place), theme.ok),
            How::Itself => ("Needs nothing: it says how it is by itself".to_string(), theme.ok),
            How::Trouble(problem) => (problem.clone(), theme.danger),
        };
        let working = busy == Some(agent);
        let (set_name, take_name) = (machine.to_string(), machine.to_string());
        let word = probe::slug(agent.title(), String::new);
        let button = if working {
            Some(div().text_size(px(12.0)).text_color(theme.text_dim).child("Working\u{2026}").into_any_element())
        } else if entry.standing.can_set_up() {
            let slug = word.clone();
            Some(
                named(
                    widgets::button(("there-setup", ix), "Set up", Kind::Primary, theme)
                        .when(busy.is_some(), |button| button.opacity(0.5))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.change_there(&set_name, agent, false, cx))),
                    move || format!("there-setup-{slug}"),
                )
                .into_any_element(),
            )
        } else if entry.standing == welcome::Standing::Done {
            let slug = word.clone();
            Some(
                named(
                    widgets::button(("there-takeout", ix), "Take out", Kind::Quiet, theme)
                        .when(busy.is_some(), |button| button.opacity(0.5))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.change_there(&take_name, agent, true, cx))),
                    move || format!("there-takeout-{slug}"),
                )
                .into_any_element(),
            )
        } else {
            None
        };
        let lines = said.filter(|(said_of, ..)| *said_of == agent);
        // Which program it is, by its logo, as in the welcome.
        let face = match crate::mark::auto_logo(agent.title()) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(crate::rail::monogram(agent.title())),
        };
        div()
            .flex_none()
            .py(px(4.0))
            .flex()
            .items_start()
            .gap(px(10.0))
            .child(
                div()
                    .pt(px(1.0))
                    .child(widgets::disc(22.0, crate::mark::auto_rgb(agent.title()), face, None, theme)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(agent.title()),
                    )
                    .child(div().text_size(px(12.0)).text_color(color).child(SharedString::from(detail)))
                    .when_some(lines, |column, (_, lines, bad)| {
                        column.children(lines.iter().map(|line| {
                            div()
                                .text_size(px(11.0))
                                .text_color(if *bad { theme.danger } else { theme.text_dim })
                                .child(SharedString::from(line.clone()))
                        }))
                    }),
            )
            .when_some(button, |row, button| row.child(button))
    }

    /// How far the steps of reaching a computer have come, in words, and what
    /// is said under them (and whether it is bad news).
    fn progress(&self, name: &str) -> Option<Steps> {
        let machine = self.machine_named(name)?;
        let steps = |marks: [Mark; 3], words: [&'static str; 3], note: Option<(String, bool)>| Steps { marks, words, note };
        Some(match self.standing.get(name) {
            None => steps([Mark::Todo; 3], ["Reach it over ssh", "Look for Cursio there", "Open it as a tab"], None),
            Some(Standing::Trying) => steps(
                [Mark::Now, Mark::Todo, Mark::Todo],
                ["Reaching it over ssh", "Look for Cursio there", "Open it as a tab"],
                None,
            ),
            Some(Standing::Installing) => steps(
                [Mark::Done, Mark::Now, Mark::Todo],
                ["Reached over ssh", "Putting Cursio there", "Open it as a tab"],
                None,
            ),
            Some(Standing::Reached(put)) => steps(
                [Mark::Done, Mark::Done, Mark::Now],
                ["Reached over ssh", "Cursio answers there", "Open it as a tab"],
                put.as_ref().map(|put| (format!("Cursio was put at {put}."), false)),
            ),
            Some(Standing::Failed(why)) if remote::is_missing(why) => steps(
                [Mark::Done, Mark::Missing, Mark::Todo],
                ["Reached over ssh", "Cursio is not there yet", "Open it as a tab"],
                Some((
                    format!(
                        "Cursio can copy itself to {}, to ~/.local/bin/cursio, if that computer is of the same \
                         kind as this one. Press Install there above.",
                        machine.name.trim()
                    ),
                    false,
                )),
            ),
            Some(Standing::Failed(why)) => steps(
                [Mark::Failed, Mark::Todo, Mark::Todo],
                ["Could not reach it over ssh", "Look for Cursio there", "Open it as a tab"],
                Some((why.clone(), true)),
            ),
        })
    }

    /// The steps of reaching a computer that was just added, each one as far
    /// as it has come: it answers over ssh, Cursio is there, and its tabs
    /// can be opened.
    fn steps(&self, name: &str) -> Option<Div> {
        let theme = self.theme;
        let Steps { marks, words, note } = self.progress(name)?;
        let note = note.map(|(text, bad)| (text, if bad { theme.danger } else { theme.text_dim }));
        let steps: Vec<AnyElement> = marks
            .iter()
            .zip(words)
            .enumerate()
            .flat_map(|(ix, (mark, word))| {
                let badge = div()
                    .size(px(20.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .text_size(px(11.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .map(|badge| match mark {
                        Mark::Done => badge.bg(theme.ok).child(glyph(assets::CHECK, controls::ICON_SMALL, theme.on_fill)),
                        Mark::Missing => badge.bg(theme.waiting).child(glyph(assets::ALERT, controls::ICON_SMALL, theme.on_fill)),
                        Mark::Failed => badge.bg(theme.danger).child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.on_fill)),
                        Mark::Now => {
                            badge.border_2().border_color(theme.accent).text_color(theme.accent).child((ix + 1).to_string())
                        }
                        Mark::Todo => badge.bg(theme.chip).text_color(theme.text_faint).child((ix + 1).to_string()),
                    });
                let step = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(badge)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(match mark {
                                Mark::Todo => theme.text_faint,
                                Mark::Now => theme.text,
                                Mark::Done => theme.text_dim,
                                Mark::Missing => theme.warn,
                                Mark::Failed => theme.danger,
                            })
                            .child(word),
                    )
                    .into_any_element();
                let line = (ix < 2)
                    .then(|| div().w(px(18.0)).h(px(1.0)).flex_none().bg(theme.card_border).into_any_element());
                [Some(step), line].into_iter().flatten()
            })
            .collect();
        Some(
            div()
                .flex_none()
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .rounded(px(controls::RADIUS))
                .bg(theme.chip)
                .child(div().flex().flex_wrap().items_center().gap(px(10.0)).children(steps))
                .when_some(note, |column, (text, color)| {
                    column.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(color)
                            .children(text.lines().map(|line| div().child(SharedString::from(line.to_string())))
                                .collect::<Vec<_>>()),
                    )
                }),
        )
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
            Shortcut::Region => (config.region.key.as_str(), config.region.enabled, 3),
            Shortcut::NextWaiting => (config.next_waiting.as_str(), !config.next_waiting.trim().is_empty(), 4),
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
            .child(named(
                div()
                    .id(("shortcut", id))
                    .h(px(30.0))
                    .min_w(px(112.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(controls::RADIUS))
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
                    .active(|style| style.bg(theme.pill_active))
                    .child(SharedString::from(shown))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.record(which, window, cx))),
                move || format!("shortcut-{id}"),
            ))
            .when(on && !recording && which != Shortcut::Dictation, |row| {
                row.child(named(
                    controls::icon_button(("shortcut-off", id), assets::CLOSE, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.pick(Pick::Shortcut(which, None), cx),
                    )),
                    move || format!("shortcut-off-{id}"),
                ))
            })
    }

    /// The row about what macOS lets Cursio listen to, when it does not yet:
    /// what it says, and a button to be asked now if it has not been asked.
    fn access_row(&self, cx: &mut Context<Self>) -> Option<Item> {
        match &self.access {
            Access::Ready => None,
            Access::Undecided => Some(self.row(
                "Microphone and speech",
                "macOS has not been asked yet: it asks the first time you dictate, or now",
                "permission allow access",
                named(
                    widgets::button("allow-voice", "Allow\u{2026}", Kind::Primary, self.theme)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::AllowVoice))),
                    || "allow-voice".to_string(),
                ),
            )),
            Access::Refused(why) => Some(self.row_told(
                "Microphone and speech",
                Some((SharedString::from(why.clone()), self.theme.danger)),
                "permission denied access",
                div(),
            )),
        }
    }

    /// The words under the title of a shortcut's row: what it does, or while
    /// it is recorded, what to press, or why that cannot be.
    fn shortcut_detail(&self, which: Shortcut, does: &'static str) -> (SharedString, Hsla) {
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
        (SharedString::from(does), self.theme.text_dim)
    }

    // ---- the pages ------------------------------------------------------------

    /// What is on a page.
    fn items(&self, page: Page, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        match page {
            Page::Appearance => self.appearance_items(cx),
            Page::Terminal => self.terminal_items(window, cx),
            Page::Projects => vec![Item::Block {
                label: "Project folders",
                words: "projects folders roots where code repos repositories git look find known directory list palette",
                body: self.roots_block(window, cx).into_any_element(),
            }],
            Page::Shortcuts => self.shortcut_items(cx),
            Page::Dictation => self.dictation_items(cx),
            Page::Notifications => self.notification_items(cx),
            Page::Agents => self.agent_items(window, cx),
            Page::Tools => self.tool_items(cx),
            Page::Computers => {
                let words = "computers machines ssh remote server host install connect add mac mini";
                let mut items = Vec::new();
                if !self.config.machines.is_empty() {
                    items.push(Item::Block { label: "Your computers", words, body: self.machine_list(window, cx).into_any_element() });
                }
                items.push(Item::Block { label: "Add a computer", words, body: self.machine_form(window, cx).into_any_element() });
                items
            }
            Page::Library => self.library_items(window, cx),
            Page::Schedules => self.schedule_items(cx),
        }
    }

    fn appearance_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let size = config.font.size;
        let theme_choice = self.segments(
            "theme",
            &[("Auto", ThemeChoice::Auto), ("Light", ThemeChoice::Light), ("Dark", ThemeChoice::Dark)],
            self.chosen,
            Pick::Theme,
            cx,
        );
        // The scheme in use is on the button that opens the list of them, with the window showing each as it is moved to.
        let scheme = named(
            widgets::button("theme-picker", schemes::find(self.theme.scheme).map_or("Cursio", |scheme| scheme.name), Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::PickTheme))),
            || "theme-picker".to_string(),
        );
        let glass_here = crate::theme::glass_supported();
        let glass = self.switch("glass", config.glass, Pick::Glass, cx);
        let glass = if glass_here {
            glass
        } else {
            // The choice is kept in the file, and it does nothing here: the tooltip says why.
            glass.tooltip(widgets::tip(
                "Not shown by this build",
                Some("The blur is the macOS app's; here the choice is only kept in config.toml"),
                None,
                self.theme,
            ))
        };
        let glass_detail = if glass_here {
            "The panes and the bar let the desktop show through, blurred. Text keeps its contrast"
        } else {
            "The macOS app lets the desktop show through the panes and the bar. This build cannot show it, and keeps the choice"
        };
        let tabs_layout = self.segments(
            "tabs-layout",
            &[("Horizontal", config::TabsLayout::Horizontal), ("Vertical", config::TabsLayout::Vertical)],
            config.tabs,
            Pick::Tabs,
            cx,
        );
        let agent_icons = self.segments(
            "agent-icons",
            &[("Plain", config::AgentIcons::Plain), ("Brand", config::AgentIcons::Brand), ("Colour", config::AgentIcons::Colour)],
            config.agent_icons,
            Pick::AgentIcons,
            cx,
        );
        let text_size = self.stepper(
            "size",
            format!("{size:.0} pt"),
            (size - 1.0 >= TEXT_SIZES.0).then_some(Pick::FontSize(size - 1.0)),
            (size + 1.0 <= TEXT_SIZES.1).then_some(Pick::FontSize(size + 1.0)),
            cx,
        );
        let ui_scale = self.stepper(
            "ui-scale",
            format!("{}%", config.ui_scale.0),
            (config.ui_scale.0 > config::UiScale::LEAST).then(|| Pick::UiScale(config.ui_scale.stepped(false).0)),
            (config.ui_scale.0 < config::UiScale::MOST).then(|| Pick::UiScale(config.ui_scale.stepped(true).0)),
            cx,
        );
        let density = self.segments(
            "density",
            &[("Comfortable", config::Density::Comfortable), ("Compact", config::Density::Compact)],
            config.density,
            Pick::Density,
            cx,
        );
        let menu_bar = self.switch("menubar-icon", config.menubar.icon, Pick::MenuBarIcon, cx);
        let fonts = fonts_to_choose(&config.font.family, &cx.text_system().all_font_names());
        let font = self.choices("font", fonts, config.font.family.clone(), Pick::FontFamily, cx);
        // What a tab says of itself: one switch for each fact, saved as the list `tab_facts`.
        let shown = config.tab_facts;
        let details = div().flex().items_center().gap(px(18.0)).children(
            [("branch", "Branch", crate::facts::Fact::Branch), ("ports", "Ports", crate::facts::Fact::Ports), ("last", "Last message", crate::facts::Fact::Last)]
                .into_iter()
                .enumerate()
                .map(|(at, (word, label, fact))| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().text_size(px(12.5)).text_color(self.theme.text_dim).child(label))
                        .child(self.switch_for(("tab-facts", at), format!("tab-facts-{word}"), shown.has(fact), move |on| Pick::TabFacts(shown.with(fact, on)), cx))
                })
                .collect::<Vec<_>>(),
        );
        vec![
            self.row("Theme", "Auto follows the system when Cursio opens", "dark light colours appearance", theme_choice),
            self.row(
                "Color scheme",
                "The colours of the terminal and the window together. Moving through the list tries each one on, Enter keeps it",
                "theme colour color scheme palette solarized gruvbox nord dracula tokyo catppuccin one dark rose pine everforest kanagawa ayu",
                scheme,
            ),
            self.row_told(
                "Translucent window",
                Some((SharedString::from(glass_detail), self.theme.text_dim)),
                "glass blur transparent translucent frosted vibrancy desktop see through",
                glass,
            ),
            self.row(
                "Tabs",
                "Along the top of the window, or down its left side, where every tab says how its agent is",
                "vertical horizontal sidebar side top strip list agents",
                tabs_layout,
            ),
            self.row(
                "Agent icons",
                "How agents are told apart: a quiet tile with the logo in the text\u{2019}s colour, the logo in the agent\u{2019}s own colour, or a disc filled with it. A colour or picture chosen for a tab is always a disc",
                "agent icons logo marks plain brand colour color disc tile multicolour quiet calm",
                agent_icons,
            ),
            self.row(
                "Interface size",
                "How big the bars, lists and panels are, 85% to 140%; \u{2325}\u{2318}0 goes back to 100%. The text of the panes has its own size, below",
                "ui scale zoom interface size bigger smaller chrome magnify percent display retina",
                ui_scale,
            ),
            self.row(
                "Density",
                "Compact makes the rows of the lists lower: the sessions, files, changes, tabs, the palette and these settings",
                "density compact comfortable tight rows spacing dense roomy lists",
                density,
            ),
            self.row("Text size", "What every pane uses, and \u{2318}0 goes back to", "font zoom bigger smaller", text_size),
            self.row(
                "Font",
                "What the panes are drawn in, at once. The line height, ligatures and more of the font are under Terminal",
                "font family typeface monospace menlo monaco mono jetbrains fira courier",
                font,
            ),
            self.row(
                "Menu bar icon",
                "Cursio's icon at the top of the screen. A click opens its list; with \u{2325} held it shows or hides the window",
                "tray status bar",
                menu_bar,
            ),
            self.row(
                "Tab details",
                "What a tab says of itself under its name and on its card: the branch with how many files changed, the ports its programs listen on, and the last thing its agent said",
                "tab details facts branch git dirty ports localhost server last message agent said sidebar overview",
                details,
            ),
            self.row(
                "Import",
                "Bring along the font, colours, scrollback and Option key of Ghostty, WezTerm, iTerm2, Alacritty or Terminal.app. Nothing is read until you choose which, and the config is copied first",
                "import migrate move bring ghostty wezterm iterm iterm2 alacritty terminal.app settings colours colors theme another terminal",
                named(
                    widgets::button("import-terminal", "Import from another terminal\u{2026}", Kind::Secondary, self.theme)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Import))),
                    || "import-terminal".to_string(),
                ),
            ),
        ]
    }

    fn terminal_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let copy = self.switch("copy-on-select", config.terminal.copy_on_select, Pick::CopyOnSelect, cx);
        let meta = self.switch("option-as-meta", config.terminal.option_as_meta, Pick::OptionAsMeta, cx);
        let bell = self.switch("visual-bell", config.terminal.visual_bell, Pick::VisualBell, cx);
        let suggest = self.switch("suggest", config.terminal.suggest, Pick::Suggest, cx);
        let tab_menu = self.switch("tab-menu", config.terminal.tab_menu, Pick::TabMenu, cx);
        let at_once = self.switch("history-at-once", config.terminal.history_at_once, Pick::HistoryAtOnce, cx);
        let notify_commands = self.switch("notify-commands", config.terminal.notify_commands, Pick::NotifyCommands, cx);
        let kept = self.switch("scrollback-saved", config.terminal.scrollback_saved > 0, Pick::ScrollbackSaved, cx);
        let now = config.terminal.scrollback;
        let scrollback = self.stepper(
            "scrollback",
            lines_shown(now),
            SCROLLBACK_STEPS.iter().rev().find(|steps| **steps < now).map(|steps| Pick::Scrollback(*steps)),
            SCROLLBACK_STEPS.iter().find(|steps| **steps > now).map(|steps| Pick::Scrollback(*steps)),
            cx,
        );
        vec![
            self.row("Copy on select", "What the mouse selects is copied as soon as you let go", "clipboard mouse", copy),
            self.row("Option as Meta", "Option sends Escape-prefixed keys, as shells expect", "alt escape keyboard", meta),
            self.row("Visual bell", "The pane flashes when a program rings the bell", "flash beep sound", bell),
            self.row(
                "Scrollback",
                "How many lines each pane keeps to scroll back through, from the next time Cursio opens. The more, the more memory a long session takes",
                "history lines buffer scroll back memory output",
                scrollback,
            ),
            Item::Heading("Commands"),
            self.row(
                "Show the rest of a command",
                "Grey text after what you type, from the commands you ran before. \u{2192} takes it, \u{2325}\u{2192} one word",
                "suggest autosuggest complete history inline grey continue warp fish",
                suggest,
            ),
            self.row(
                "Tab menu",
                "Tab at a zsh or fish prompt lists what the line can be completed with (subcommands, flags, folders) and what each is for. \u{2191}\u{2193} choose, Enter takes, Esc closes",
                "tab complete completion menu list flags subcommands options folders warp zsh fish",
                tab_menu,
            ),
            self.row(
                "Save each command at once",
                "zsh writes a command to its history file when it is run, not when the shell ends. For panes started from now on",
                "history zsh inc_append_history write save file",
                at_once,
            ),
            Item::Block {
                label: "History file",
                words: "history file histfile path commands where zsh bash fish",
                body: self.history_file_block(window, cx).into_any_element(),
            },
            self.row(
                "Tell me when a long command ends",
                "A command that ran for more than ten seconds and is over while Cursio is in the background says so, with the status it ended with. For shells that say where their commands are",
                "notify notification finished done exit status long command block osc 133 background",
                notify_commands,
            ),
        ]
        .into_iter()
        .chain(self.font_items(window, cx))
        .chain([
            Item::Heading("History on disk"),
            self.row(
                "Keep each pane\u{2019}s history on disk",
                "The last 5,000 lines of a pane (with their colours) are saved while it is quiet and when the session server ends, in a folder only you can read, and shown in the pane that takes its place after a restart. What a program printed is in it as it was: turn this off to keep nothing, and what was kept is deleted",
                "scrollback history save disk persist restore restart crash lines private",
                kept,
            ),
        ])
        .collect()
    }

    /// The installed families, as the system lists them (asked once).
    fn installed_names(&self) -> Vec<String> {
        crate::termfont::INSTALLED.get().cloned().unwrap_or_default()
    }

    /// Measures which of the installed families are monospace, out of the way of the window, the first time the
    /// page is shown.
    fn look_for_monospace(&mut self, cx: &mut Context<Self>) {
        if self.mono.is_some() || self.mono_looking.is_some() {
            return;
        }
        let text_system = cx.text_system().clone();
        let names = crate::termfont::installed(cx).to_vec();
        self.mono_looking = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { crate::termfont::monospace_families(&text_system, &names) }).await;
            this.update(cx, |this, cx| {
                this.mono = Some(found);
                this.mono_looking = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// The families the picker offers: the monospace ones the system has once they are measured (the few that
    /// programmers use until then), and the one that is set whatever it is.
    fn families_to_choose(&self) -> Vec<String> {
        let set = self.config.font.family.trim();
        let mut names: Vec<String> = match &self.mono {
            Some(found) => found.clone(),
            None => fonts_to_choose(set, &self.installed_names()).into_iter().map(|(_, name)| name).collect(),
        };
        if !set.is_empty() && !names.iter().any(|name| name.eq_ignore_ascii_case(set)) {
            names.insert(0, set.to_string());
        }
        names
    }

    /// The part of the Terminal page that is about the font: what the panes are drawn in, how large and how tall,
    /// ligatures, what fills in for a glyph the font lacks, and a preview that is drawn as the panes are.
    fn font_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let font = &self.config.font;
        let theme = self.theme;
        let families = self.families_to_choose();
        let measuring = self.mono.is_none();
        let chips = families.iter().enumerate().map(|(ix, family)| {
            let chosen = family.eq_ignore_ascii_case(&font.family);
            let slug = probe::slug(family, || ix.to_string());
            let pick = Pick::FontFamily(family.clone());
            named(
                widgets::chip(("font-family", ix), family.clone(), chosen, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx))),
                move || format!("font-family-{slug}"),
            )
        });
        let picker = named(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(6.0))
                .max_w(px(420.0))
                .children(chips)
                .when(measuring, |list| {
                    list.child(div().h(px(26.0)).flex().items_center().text_size(px(12.0)).text_color(theme.text_dim).child("Looking for more..."))
                }),
            || "font-family".to_string(),
        );

        let size = font.size;
        let size_stepper = named(
            self.stepper(
                "font-size",
                format!("{size:.0} pt"),
                (size - 1.0 >= TEXT_SIZES.0).then_some(Pick::FontSize(size - 1.0)),
                (size + 1.0 <= TEXT_SIZES.1).then_some(Pick::FontSize(size + 1.0)),
                cx,
            ),
            || "font-size".to_string(),
        );
        let line = font.line_height;
        let (lowest, highest) = config::LINE_HEIGHTS;
        let tidy = |value: f32| (value * 100.0).round() / 100.0;
        let line_stepper = named(
            self.stepper(
                "font-line-height",
                format!("{line:.2}"),
                (line - LINE_STEP >= lowest - 0.001).then(|| Pick::FontLineHeight(tidy((line - LINE_STEP).max(lowest)))),
                (line + LINE_STEP <= highest + 0.001).then(|| Pick::FontLineHeight(tidy((line + LINE_STEP).min(highest)))),
                cx,
            ),
            || "font-line-height".to_string(),
        );
        let ligatures = self.switch("font-ligatures", crate::termfont::ligatures_on(font), Pick::FontLigatures, cx);
        let weight = self.segments(
            "font-weight",
            &[("Light", config::FontWeight::Light), ("Regular", config::FontWeight::Regular), ("Medium", config::FontWeight::Medium)],
            font.weight,
            Pick::FontWeight,
            cx,
        );
        vec![
            Item::Heading("Terminal font"),
            self.row(
                "Family",
                "The monospace families this Mac has. Every pane changes as one is picked",
                "font family typeface monospace menlo monaco mono jetbrains fira courier terminal",
                picker,
            ),
            self.row("Size", "What every pane uses, and \u{2318}0 goes back to", "font size zoom bigger smaller terminal text", size_stepper),
            self.row(
                "Line height",
                "The space from one line to the next. 1.00 is what Cursio has always had; box lines still join",
                "font line height spacing leading gap rows terminal",
                line_stepper,
            ),
            self.row(
                "Ligatures",
                "Forms -> => != === >= and the like where the family has them (JetBrains Mono, Fira Code, Cascadia Code ...). Never across a change of colour, nor at the cursor",
                "font ligatures ligature arrows programming code calt terminal",
                ligatures,
            ),
            self.row(
                "Weight",
                "A family that has no face of that weight is drawn regular",
                "font weight light medium regular thin heavy terminal",
                weight,
            ),
            Item::Block {
                label: "Fallback fonts",
                words: "font fallback symbols nerd powerline icons emoji missing glyph tofu terminal",
                body: self.fallback_block(window, cx).into_any_element(),
            },
            Item::Block { label: "Font preview", words: "font preview sample terminal", body: self.font_preview().into_any_element() },
        ]
    }

    /// The field of the families that fill in for a glyph the font lacks, and which of them are installed.
    fn fallback_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let installed = self.installed_names();
        let typed = self.fallback.read(cx).text().to_string();
        let marks = crate::termfont::checked(&typed, &installed).into_iter().enumerate().map(|(ix, (name, there))| {
            let (mark, color) = if there { ("\u{2713}", theme.ok) } else { ("\u{2717}", theme.text_dim) };
            let slug = probe::slug(&name, || ix.to_string());
            named(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(12.0))
                    .child(div().text_color(color).child(mark))
                    .child(div().text_color(if there { theme.text } else { theme.text_dim }).child(SharedString::from(if there { name } else { format!("{name} (not installed)") }))),
                move || format!("font-fallback-{}-{slug}", if there { "yes" } else { "no" }),
            )
        });
        let field = self.text_box("font-fallback-field", &self.fallback, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(
                "Fonts for what the font lacks",
                "A glyph that the family does not have is drawn from the first of these that has it: the Nerd Font symbols of a prompt, say. \
                 Names that are not installed are skipped. Emoji and CJK come from the system after these.",
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(field)
                    .child(named(
                        widgets::button("font-fallback-use", "Use", Kind::Primary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_fallback(window, cx))),
                        || "font-fallback-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("font-fallback-reset", "Reset", Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.reset_fallback(window, cx))),
                        || "font-fallback-reset".to_string(),
                    )),
            )
            .child(div().flex().flex_wrap().gap_x(px(14.0)).gap_y(px(2.0)).children(marks))
    }

    /// The families that were typed are the ones that fill in.
    fn use_fallback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.fallback.read(cx).text().to_string();
        window.focus(&self.focus, cx);
        self.pick(Pick::FontFallback(crate::termfont::parse_list(&typed)), cx);
    }

    /// Back to the families that Cursio asks for when nothing is said.
    fn reset_fallback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let names: Vec<String> = crate::termfont::DEFAULT_FALLBACKS.iter().map(|name| name.to_string()).collect();
        self.fallback.update(cx, |field, cx| field.preset(&crate::termfont::list_text(&names), window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::FontFallback(names), cx);
    }

    /// The sample strings, in what is chosen: the family, the size, the height of a line, ligatures, the weight and
    /// the families that fill in. They are drawn by the same font system as the panes, though not on a grid.
    fn font_preview(&self) -> Div {
        let font = &self.config.font;
        let theme = self.theme;
        let installed = self.installed_names();
        let look = crate::termfont::Look::of(font, &installed);
        let size = font.size;
        let line = (size * crate::termfont::BASE_LINE * font.line_height).round();
        let features = gpui_kit::FontFeatures(std::sync::Arc::new(
            if look.ligatures { crate::termfont::LIGATURES_ON.to_vec() } else { crate::termfont::LIGATURES_OFF.to_vec() }
                .into_iter()
                .map(|(tag, value)| (tag.to_string(), value))
                .collect(),
        ));
        let weight = match font.weight {
            config::FontWeight::Light => gpui_kit::FontWeight::LIGHT,
            config::FontWeight::Regular => gpui_kit::FontWeight::NORMAL,
            config::FontWeight::Medium => gpui_kit::FontWeight::MEDIUM,
        };
        // The panes' own text is not scaled (a pane is drawn at the size the person chose for it, whatever the size of the
        // interface), so the sample of it is not either: its lengths are real ones, `scale::raw`, and not `px`.
        let sample = |text: &'static str| div().h(crate::scale::raw(line)).flex().items_center().whitespace_nowrap().child(text);
        let mut body = div()
            .id("font-preview-text")
            .flex_none()
            .flex()
            .flex_col()
            .p(px(12.0))
            .rounded(px(controls::RADIUS))
            .bg(crate::theme::to_hsla(theme.term.bg))
            .text_color(crate::theme::to_hsla(theme.term.fg))
            .font_family(SharedString::from(font.family.clone()))
            .font_features(features)
            .font_weight(weight)
            .text_size(crate::scale::raw(size))
            .overflow_hidden()
            .child(sample("The quick brown fox -> => != == === >= <= :: |> <| ... www"))
            .child(sample("\u{e0b0} \u{e0a0} \u{f015} \u{f121}  symbols of the Nerd Fonts"))
            .child(sample("\u{1f600} \u{1f469}\u{200d}\u{1f4bb} \u{1f1f7}\u{1f1fa} \u{2705} \u{26a1} \u{2764}\u{fe0f}"))
            .child(sample("\u{65e5}\u{672c}\u{8a9e} \u{d55c}\u{ad6d}\u{c5b4} \u{4e2d}\u{6587} abc"))
            .child(sample("\u{251c}\u{2500}\u{2500} \u{2514}\u{2500}\u{2500}  e\u{301} n\u{303} a\u{308}"))
            .child(
                div()
                    .h(crate::scale::raw(line))
                    .flex()
                    .items_center()
                    .gap(crate::scale::raw(size * 0.6))
                    .child(div().font_weight(gpui_kit::FontWeight::BOLD).child("bold"))
                    .child(div().italic().child("italic"))
                    .child(div().underline().child("underline"))
                    .child(div().line_through().child("strike")),
            );
        if !look.fallbacks.is_empty() {
            body.text_style().font_fallbacks = Some(gpui_kit::FontFallbacks::from_fonts(look.fallbacks.clone()));
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.block_title("Preview", ""))
            .child(named(body, || "font-preview".to_string()))
    }

    /// Where the commands that were run are read from, and a way to say so
    /// when it is not where the shell keeps them.
    fn history_file_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let env = crate::history::Env::current();
        let kind = crate::history::Kind::of(&crate::pty::shell_name()).unwrap_or(crate::history::Kind::Zsh);
        let reading = match crate::history::locate(kind, &env, &self.config.terminal.history_file) {
            Some((path, crate::history::Origin::Named)) => {
                format!("Reading {}, as you said.", crate::history::shown(&path, &env))
            }
            Some((path, crate::history::Origin::Startup(from))) => format!(
                "Reading {}, which {} says.",
                crate::history::shown(&path, &env),
                crate::history::shown(&from, &env)
            ),
            Some((path, crate::history::Origin::Usual)) => {
                format!("Reading {}, where {} keeps it.", crate::history::shown(&path, &env), kind.name())
            }
            None => "There is no home folder to look in.".to_string(),
        };
        let field = self.text_box("history-file-field", &self.history_file, false, window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(
                "Where the commands are read from",
                "Command History (\u{2318}R) and the grey rest of a command come from the history of your shell. \
                 Cursio finds the file by itself; if yours is somewhere it cannot tell, say where.",
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(field)
                    .child(named(
                        widgets::button("history-file-use", "Use", Kind::Primary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_history_file(window, cx))),
                        || "history-file-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("history-file-clear", "Reset", Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear_history_file(window, cx))),
                        || "history-file-clear".to_string(),
                    )),
            )
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(reading)))
    }

    /// The file that was typed is the one the commands are read from.
    fn use_history_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.history_file.read(cx).text().trim().to_string();
        window.focus(&self.focus, cx);
        self.pick(Pick::HistoryFile(typed), cx);
    }

    /// Back to where the shell keeps it.
    fn clear_history_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.history_file.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::HistoryFile(String::new()), cx);
    }

    // ---- where projects are looked for ----------------------------------------

    /// Looks for the projects that are in the folders the config names, out of
    /// the way of the window, to say how many there are, and which.
    /// Asks the user's shell which of the programs agents are run over ACP by
    /// are installed, once: the files in the usual places were looked at when
    /// the window opened, and this catches what only a login shell knows about.
    fn look_for_acp_agents(&mut self, cx: &mut Context<Self>) {
        if self.acp_asked {
            return;
        }
        self.acp_asked = true;
        let programs: Vec<String> = acp_programs().into_iter().map(str::to_string).collect();
        self._acp_look = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { agents::ask_login_shell(&programs) }).await;
            let _ = this.update(cx, |this, cx| {
                let before = this.acp_found.len();
                this.acp_found.extend(found);
                if this.acp_found.len() != before {
                    cx.notify();
                }
            });
        }));
    }

    fn look_in_roots(&mut self, cx: &mut Context<Self>) {
        let home = crate::procinfo::home();
        let roots: Vec<std::path::PathBuf> =
            self.config.project_roots.iter().filter_map(|root| projects::expand_root(root, home.as_deref())).collect();
        if roots.is_empty() {
            self.roots_found = Some(Vec::new());
            self.roots_missing.clear();
            self.roots_looking = None;
            cx.notify();
            return;
        }
        self.roots_found = None;
        self.roots_looking = Some(cx.spawn(async move |this, cx| {
            let (found, missing) = cx
                .background_executor()
                .spawn(async move {
                    let missing = missing_folders(&roots);
                    (projects::scan(&roots, home.as_deref()), missing)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.roots_found = Some(found);
                this.roots_missing = missing;
                this.roots_looking = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The folder that was typed is one to look for projects in.
    fn add_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.root_field.read(cx).text().trim().to_string();
        if typed.is_empty() {
            self.root_note = Some("A folder, like ~/code".to_string());
            cx.notify();
            return;
        }
        self.add_root_named(typed, window, cx);
    }

    fn add_root_named(&mut self, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        let root = typed.trim().trim_end_matches('/').to_string();
        let home = crate::procinfo::home();
        let note = match projects::expand_root(&root, home.as_deref()) {
            _ if root == "~" => Some("That is the whole home folder: name a folder in it, like ~/code".to_string()),
            None => Some("Say it from the home folder (~/code) or from the root of the disk (/srv/git)".to_string()),
            Some(folder) if !folder.is_dir() => Some(format!("{root} is not a folder here")),
            Some(_) if self.config.project_roots.iter().any(|one| one == &root) => Some(format!("{root} is looked in already")),
            Some(_) => None,
        };
        self.root_note = note;
        if self.root_note.is_some() {
            cx.notify();
            return;
        }
        self.root_field.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::AddProjectRoot(root), cx);
    }

    /// A folder is not looked in any more.
    fn forget_root(&mut self, root: String, cx: &mut Context<Self>) {
        self.root_note = None;
        self.pick(Pick::ForgetProjectRoot(root), cx);
    }

    /// The folders that projects are looked for in, with how many are in each,
    /// the usual ones that could be added with a click, and a way to say another.
    fn roots_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let home = crate::procinfo::home();
        let folders: Vec<Option<std::path::PathBuf>> =
            self.config.project_roots.iter().map(|root| projects::expand_root(root, home.as_deref())).collect();
        let rows: Vec<Div> = self
            .config
            .project_roots
            .iter()
            .zip(&folders)
            .enumerate()
            .map(|(ix, (root, folder))| {
                let forget = root.clone();
                let there = folder.as_ref().is_some_and(|folder| !self.roots_missing.contains(folder));
                let count = folder.as_ref().and_then(|folder| {
                    self.roots_found.as_ref().map(|found| found.iter().filter(|project| project.starts_with(folder)).count())
                });
                let (words, color) = match (there, count) {
                    (false, _) => ("not a folder here".to_string(), theme.danger),
                    (true, Some(1)) => ("1 project".to_string(), theme.text_dim),
                    (true, Some(count)) => (format!("{count} projects"), theme.text_dim),
                    (true, None) => ("looking\u{2026}".to_string(), theme.text_faint),
                };
                self.list_row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(mono.clone())
                            .text_size(px(12.5))
                            .text_color(theme.text)
                            .child(SharedString::from(root.clone())),
                    )
                    .child(div().flex_none().text_size(px(12.0)).text_color(color).child(SharedString::from(words)))
                    .child(named(
                        controls::icon_button(("forget-root", ix), assets::CLOSE, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.forget_root(forget.clone(), cx))),
                        move || format!("forget-root-{ix}"),
                    ))
            })
            .collect();

        // The usual places for projects that are there, and not named yet.
        let named_folders: Vec<std::path::PathBuf> = folders.iter().flatten().cloned().collect();
        let usual: Vec<(String, std::path::PathBuf)> = home
            .as_deref()
            .map(|home| {
                projects::usual_roots(home, &named_folders)
                    .into_iter()
                    .map(|folder| (projects::shown(&folder, Some(home)), folder))
                    .collect()
            })
            .unwrap_or_default();
        let suggestions: Vec<AnyElement> = usual
            .into_iter()
            .enumerate()
            .map(|(ix, (shown, _))| {
                let take = shown.clone();
                named(
                    widgets::chip(("root-suggest", ix), SharedString::from(shown), false, theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.add_root_named(take.clone(), window, cx),
                    )),
                    move || format!("root-suggest-{ix}"),
                )
                .into_any_element()
            })
            .collect();

        // What was found, in a line: a few names, and how many more.
        let found = match (&self.roots_found, self.config.project_roots.is_empty()) {
            (_, true) => None,
            (None, false) => Some("Looking\u{2026}".to_string()),
            (Some(found), false) if found.is_empty() => {
                Some("No project found: a project is a folder with a git repository in it.".to_string())
            }
            (Some(found), false) => {
                let names: Vec<String> = found.iter().take(8).map(|project| projects::name_of(project)).collect();
                let more = found.len().saturating_sub(names.len());
                let mut text = format!("Found {}: {}", found.len(), names.join(", "));
                if more > 0 {
                    text.push_str(&format!(" and {more} more"));
                }
                Some(text)
            }
        };
        let field = self.text_box("root-field", &self.root_field, false, window, cx).flex_1();
        let ready = !self.root_field.read(cx).text().trim().is_empty();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(
                "Folders to look in",
                "Cursio lists the projects you have worked in. Name the folders that hold your projects, and the folders \
                 in them that have a git repository are listed too (the project chip in the bar, \u{2318}O), before you \
                 have worked in them.",
            ))
            .child(self.list_card(if rows.is_empty() {
                vec![div().child(
                    controls::state_block(controls::Phase::Empty, controls::Room::Panel, "No folder named yet", &theme)
                        .icon(assets::FOLDER)
                        .hint("Only the projects you work in are listed.")
                        .named("state-roots-empty"),
                )]
            } else {
                rows
            }))
            .when_some(found, |column, text| {
                column.child(div().flex_none().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text)))
            })
            .when(!suggestions.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().mr(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim).child("Look in"))
                        .children(suggestions),
                )
            })
            .child(div().flex().items_center().gap(px(8.0)).child(field).child(named(
                widgets::button("add-root", "Add", Kind::Primary, theme)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_root(window, cx))),
                || "add-root".to_string(),
            )))
            .child(self.note_under_field(self.root_note.clone().map(SharedString::from)))
    }

    /// The rows of pointing at the screen: the key, and talking after it.
    fn region_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![self.row_told(
            "Point at the screen",
            Some(self.shortcut_detail(
                Shortcut::Region,
                "Draw a frame round something on the screen: its picture goes on the line, for the agent to see",
            )),
            "hotkey global region screenshot picture capture frame",
            self.shortcut(Shortcut::Region, cx),
        )];
        if self.config.region.enabled {
            items.push(self.row(
                "Talk after the frame",
                "Dictation starts once the frame is drawn, to say what to look at",
                "voice microphone region screenshot",
                self.switch("region-talk", self.config.region.talk, Pick::RegionTalk, cx),
            ));
        }
        items
    }

    /// The page of tools: what the user shows an agent, and what Cursio lets
    /// an agent do.
    fn tool_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let tools_set = self.segments(
            "tools-set",
            &[
                ("Panes and browser", config::ToolsSet::Panes),
                ("Look only", config::ToolsSet::Look),
                ("Also the screen", config::ToolsSet::Screen),
            ],
            config.tools.set,
            Pick::Tools,
            cx,
        );
        let theme = self.theme;
        let mut items = vec![Item::Heading("Show an agent something")];
        items.extend(self.region_items(cx));
        items.push(self.row(
            "Try it now",
            "Draws the frame as the key does: the picture goes to the pane you were in",
            "point screen frame picture region screenshot show agent button",
            named(
                widgets::button("region-now", "Point at the screen", Kind::Secondary, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::PointAtScreen))),
                || "region-now".to_string(),
            ),
        ));
        // (Above the rest of the page, which a script that scrolls to the end and clicks where a row is drawn counts on
        // staying where it is.)
        items.extend(vec![
            Item::Heading("Limits"),
            self.row_told(
                "Show Claude Code's limits",
                Some(match &self.limits_said {
                    Some(problem) => (SharedString::from(problem.clone()), self.theme.danger),
                    None => (
                        SharedString::from(
                            "Wraps Claude Code's status line (yours runs inside it, as it did) to read its 5-hour and weekly limits; off puts yours back",
                        ),
                        self.theme.text_dim,
                    ),
                }),
                "claude code limits usage 5 hour weekly week status line statusline show",
                self.limits_switch(cx),
            ),
        ]);
        items.extend(vec![
            Item::Heading("Give agents tools"),
            Item::Block {
                label: "What agents can use",
                words: "mcp tools give agents panes browser screen computer use pictures mouse keyboard",
                body: self
                    .lead(
                        "An agent that has them can run other agents in Cursio's panes and read what they answer, use \
                         a browser of Cursio's own, and, if you allow it, see the screen and work the mouse and the \
                         keyboard. It starts them itself, when it needs them: here you give them to it, once.",
                    )
                    .pb(px(6.0))
                    .into_any_element(),
            },
            self.row_told(
                "What they can do",
                Some((SharedString::from(tools_about(config.tools.set)), self.theme.text_dim)),
                "mcp tools panes browser screen look read only computer use mouse keyboard",
                tools_set,
            ),
            self.row(
                "In Cursio's chats",
                "The agent of a chat that begins from now on has them too, as chosen above. A chat that is running keeps what it began with",
                "mcp tools chat chats acp give agents panes browser screen",
                self.switch_for(
                    "chat-tools",
                    "chat-tools".to_string(),
                    config.chat_tools != config::ChatTools::None,
                    {
                        let level = config::ChatTools::of(config.tools.set);
                        move |on| Pick::ChatTools(if on { level } else { config::ChatTools::None })
                    },
                    cx,
                ),
            ),
            Item::Block {
                label: "Which agents have the tools",
                words: "mcp tools claude codex cursor omp pi opencode give update take away",
                body: self.tools_agents(cx).into_any_element(),
            },
            Item::Block {
                label: "How an agent finds the tools",
                words: "mcp tools how agent knows finds learns own browser overlap duplicate instructions ask",
                body: self
                    .block_title(
                        "How an agent knows",
                        "It finds them itself. When an agent starts, it asks Cursio which tools there are and what each \
                         is for, and Cursio tells it how to use them; one that was already running has to be started \
                         again. An agent with a browser or a screen of its own keeps it: Cursio's are named cursio, and \
                         nothing takes the place of the others. To be sure it has them, ask it: \u{201c}What can you do \
                         with the cursio tools?\u{201d}",
                    )
                    .into_any_element(),
            },
        ]);
        items
    }

    fn shortcut_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![
            self.row_told(
                "Show Cursio",
                Some(self.shortcut_detail(
                    Shortcut::Window,
                    "Brings the window up from anywhere, and sends it away again",
                )),
                "hotkey global summon window",
                self.shortcut(Shortcut::Window, cx),
            ),
            self.row_told(
                "Answer agents",
                Some(self.shortcut_detail(
                    Shortcut::Agents,
                    "Opens the card of the agent that waits for you most",
                )),
                "hotkey global rail inbox card waiting",
                self.shortcut(Shortcut::Agents, cx),
            ),
        ];
        items.extend(self.region_items(cx));
        items.push(self.row_told(
            "Dictation key",
            Some(self.shortcut_detail(Shortcut::Dictation, "Works from anywhere, in any app")),
            "hotkey global voice talk microphone speech",
            self.shortcut(Shortcut::Dictation, cx),
        ));
        items.push(self.row_told(
            "Next agent that waits",
            Some(self.shortcut_detail(
                Shortcut::NextWaiting,
                "Goes to the agent that has waited for you longest; again, to the next",
            )),
            "hotkey global rail jump next waiting agent asks finished failed longest cycle",
            self.shortcut(Shortcut::NextWaiting, cx),
        ));
        items.extend(self.trouble.iter().map(|line| Item::Trouble(SharedString::from(line.clone()))));
        items
    }

    fn dictation_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let dictation = self.switch("dictation", voice.enabled, Pick::Dictation, cx);
        let mut items = vec![self.row(
            "Dictation",
            "Hold the key, say it, and let go: the words are typed in the pane you are in",
            "voice talk microphone speech",
            dictation,
        )];
        if voice.enabled {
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
            items.push(self.row_told(
                "Dictation key",
                Some(self.shortcut_detail(Shortcut::Dictation, "Works from anywhere, in any app")),
                "hotkey global voice talk microphone speech",
                self.shortcut(Shortcut::Dictation, cx),
            ));
            // What macOS says is told when it is not yes.
            items.extend(self.access_row(cx));
            items.extend([
                self.row(
                    "The key works as",
                    "Hold it while you talk, or press it once to start and once to stop",
                    "hold toggle push to talk",
                    voice_mode,
                ),
                self.row(
                    "Press Return after",
                    "Sends what you said, as if you had typed it",
                    "enter send submit",
                    voice_send,
                ),
                self.row(
                    "Recognize on this Mac",
                    "Your voice stays here, when the language is installed for it",
                    "offline privacy on device",
                    voice_device,
                ),
                self.row(
                    "Language",
                    "Which one you speak. Any other is a code in config.toml, like de-DE",
                    "speech english russian",
                    languages,
                ),
            ]);
        }
        items
    }

    fn notification_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let told = &self.config.notifications;
        let notifications = self.switch("notifications", told.enabled, Pick::Notifications, cx);
        // The number on the Dock icon is of the asks that wait, and it is its own switch: it does not depend on the banners.
        let dock = self.switch("dock-badge", self.config.dock_badge(), Pick::DockBadge, cx);
        let mut items = vec![
            self.row("Notifications", "Tell you when an agent waits for you, or a command ends", "alerts banner", notifications),
            self.row(
                "Dock badge",
                "The number of agents that ask for you, on the Dock icon while Cursio is not in front",
                "badge dock icon count number red asks waiting",
                dock,
            ),
        ];
        if told.enabled {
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
            items.extend([
                self.row("Bell", "A program rings the bell while you are somewhere else", "beep sound", told_bell),
                self.row(
                    "Messages from programs",
                    "Agents and tools that ask for your attention themselves",
                    "osc escape sequence",
                    told_programs,
                ),
                self.row("A command that ends", "Tells when one that ran this long is done", "finished long running", told_finished),
                self.row(
                    "An agent that goes quiet",
                    "Tells when it is done, or waits for you, after this long",
                    "idle waiting silent",
                    told_quiet,
                ),
            ]);
        }
        items
    }

    fn agent_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let undo = config.rail.undo;
        let show = self.segments(
            "rail-show",
            &[("Smart", RailShow::Auto), ("Always", RailShow::Always), ("Off", RailShow::Never)],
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
        let outside = self.switch("rail-outside", config.rail.outside, Pick::RailOutside, cx);
        let middle = named(
            widgets::button("rail-position-middle", "Middle", Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::RailMiddle))),
            || "rail-position-middle".to_string(),
        );
        let welcome = named(
            widgets::button("open-welcome", "Open", Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Welcome))),
            || "open-welcome".to_string(),
        );
        let mut items = vec![
            Item::Heading("The rail"),
            self.row(
                "Rail",
                "A notch at the edge of the screen with a mark for each agent. Point at it to open it. Smart shows it while Cursio is not in front, Always with Cursio in front too",
                "edge pill strip notch smart auto always never off",
                show,
            ),
            self.row("Rail side", "Which edge of the screen it is at. Drag it to move it along the edge or across", "left right edge drag move", side),
            self.row(
                "Rail position",
                "Where along the edge it is. Drag it along the edge, or to the other one; the button puts it back in the middle",
                "middle center drag move reset",
                middle,
            ),
            self.row(
                "Take an answer back for",
                "An answer picked on the card waits, and Esc takes it back",
                "undo esc",
                undo_stepper,
            ),
            self.row(
                "Show agents started outside Cursio",
                "Claude Code and Codex in iTerm or an editor's terminal, once their hooks are set up: under the others, with the app they run in",
                "outside elsewhere iterm cursor vscode terminal ssh",
                outside,
            ),
            Item::Heading("Setting up"),
            self.row(
                "Set up your agents",
                "What tells Cursio how Claude Code, Codex, pi and OpenCode are doing",
                "welcome hooks claude codex pi opencode",
                welcome,
            ),
            Item::Block {
                label: "Agents over ACP",
                words: "acp protocol agent client own screen switch cursor gemini copilot goose over",
                body: self.over_acp(cx).into_any_element(),
            },
        ];
        // The agents that can be chatted with, one by one, go with how the ones above start.
        items.extend(self.catalogue_items(window, cx));
        items.extend([
            Item::Block {
                label: "Programs to follow",
                words: "programs agents follow track names custom",
                body: self.programs(window, cx).into_any_element(),
            },
            Item::Block {
                label: "Agents in the palette",
                words: "palette command start launch agents custom",
                body: self.palette_agents(window, cx).into_any_element(),
            },
        ]);
        items.extend(self.checkpoint_items(cx));
        items
    }

    /// The rows of every page that go with what is typed, grouped under the pages in the order of the pages, the best first
    /// in each. A row that two pages have is told once. A block (a list, a form) is looked for by what it is called.
    fn found_rows(&self, query: &str, window: &Window, cx: &mut Context<Self>) -> Vec<Found> {
        struct Known {
            page: Page,
            title: &'static str,
            detail: String,
            words: &'static str,
        }
        let mut known: Vec<Known> = Vec::new();
        for page in Page::ALL {
            for item in self.items(page, window, cx) {
                let (title, detail, words) = match &item {
                    Item::Row(row) => {
                        (row.title, row.detail.as_ref().map(|(detail, _)| detail.to_string()).unwrap_or_default(), row.words)
                    }
                    Item::Block { label, words, .. } => (*label, String::new(), *words),
                    Item::Heading(_) | Item::Trouble(_) => continue,
                };
                if !known.iter().any(|other| other.title == title) {
                    known.push(Known { page, title, detail, words });
                }
            }
        }
        let entries: Vec<settings_search::Entry> = known
            .iter()
            .map(|one| settings_search::Entry { page: one.page.title(), label: one.title, detail: &one.detail, keywords: one.words })
            .collect();
        let mut found: Vec<Found> = settings_search::rank(query, &entries)
            .into_iter()
            .map(|hit| {
                let one = &known[hit.index];
                Found { page: one.page, title: one.title, detail: SharedString::from(one.detail.clone()), marks: hit.marks }
            })
            .collect();
        // Under the names of the pages, in their order; a stable sort keeps the best first within each.
        found.sort_by_key(|hit| Page::ALL.iter().position(|page| *page == hit.page));
        found
    }

    /// What was found, as lines to pick from: the name of each page that has some, its number, and under it the rows with the
    /// letters that were looked for written stronger. The one the keyboard is on is lit.
    fn result_rows(&self, found: &[Found], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut out = Vec::new();
        let mut under: Option<Page> = None;
        for (n, hit) in found.iter().enumerate() {
            if under != Some(hit.page) {
                under = Some(hit.page);
                let count = found.iter().filter(|other| other.page == hit.page).count();
                out.push(
                    self.caption(format!("{}  \u{b7}  {count}", hit.page.title()))
                        .pt(px(if n == 0 { 0.0 } else { SECTION_GAP }))
                        .pb(px(4.0))
                        .into_any_element(),
                );
            }
            let chosen = n == self.cursor;
            let title = hit.title;
            // The letters are marked by their place among the characters; the text takes places among the bytes.
            let at: Vec<usize> = hit.title.char_indices().map(|(at, _)| at).chain(Some(hit.title.len())).collect();
            let strong = HighlightStyle {
                color: Some(theme.accent),
                font_weight: Some(gpui_kit::FontWeight::BOLD),
                ..Default::default()
            };
            let marks: Vec<_> = hit
                .marks
                .iter()
                .filter(|mark| mark.end < at.len())
                .map(|mark| (at[mark.start]..at[mark.end], strong))
                .collect();
            let line = div()
                .id(("settings-result", n))
                .w_full()
                .flex_none()
                .px(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Setting) - 1.0))
                .rounded(px(controls::RADIUS_CARD))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .cursor_pointer()
                .when(chosen, |line| line.bg(controls::active_fill(&theme)))
                .when(!chosen, |line| line.hover(|style| style.bg(controls::hover_fill(&theme))))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.open_result(n, window, cx)))
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(TITLE_LINE))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(StyledText::new(SharedString::from(title)).with_highlights(marks)),
                )
                .when(!hit.detail.is_empty(), |line| {
                    line.child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(theme.text_dim)
                            .child(hit.detail.clone()),
                    )
                });
            out.push(named(line, move || format!("settings-result-{n}")).into_any_element());
        }
        out
    }

    /// Goes to the row that was picked in the list of what was found: its page opens, the search is put away, and the row is
    /// lit for a moment where it is.
    fn open_result(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&(page, title)) = self.results_shown.get(at) else { return };
        self.go(page, window, cx);
        window.focus(&self.focus, cx);
        self.flash = Some(Flash { page, title, scrolled: std::cell::Cell::new(false) });
        self._flash_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            let _ = this.update(cx, |this, cx| {
                this.flash = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The keyboard goes to the next or the last of what was found.
    fn move_result(&mut self, forward: bool, cx: &mut Context<Self>) {
        let last = self.results_shown.len().saturating_sub(1);
        self.cursor = if forward { (self.cursor + 1).min(last) } else { self.cursor.saturating_sub(1) };
        cx.notify();
    }

    /// The side of the card: what is looked for, the pages, and the file. When the window is narrow it is a strip over the
    /// page instead, with the pages as chips that wrap.
    fn sidebar(&self, narrow: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let place = crate::install::shown(&config::config_path());
        let searching = !self.search.read(cx).text().is_empty();
        let focused = self.search.read(cx).focus.is_focused(window);
        let focus = self.search.read(cx).focus.clone();
        let search = named(
            div()
                .id("search")
                .h(px(controls::CONTROL))
                .px(px(controls::SM + 2.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .rounded(px(controls::RADIUS))
                .bg(theme.chip)
                .border_1()
                .border_color(if focused { theme.accent } else { gpui_kit::transparent_black() })
                .when(focused, |boxed| boxed.shadow(controls::focus_ring(&theme)))
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_dim))
                .child(div().flex_1().min_w_0().child(self.search.clone()))
                .when(searching, |row| {
                    row.child(named(
                        controls::small_button("search-clear", assets::CLOSE, theme).on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.search.update(cx, |field, cx| field.clear(window, cx));
                                window.focus(&this.focus, cx);
                            },
                        )),
                        || "search-clear".to_string(),
                    ))
                }),
            || "search".to_string(),
        );
        let search = named(search, || "settings-search".to_string());
        let open_config = named(
            widgets::button("open-config", "Open config.toml", Kind::Secondary, theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenFile))),
            || "open-config".to_string(),
        );
        if narrow {
            return div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .p(px(controls::MD))
                .bg(theme.sidebar)
                .border_b_1()
                .border_color(theme.card_border)
                .child(search)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(controls::XS))
                        .children(Page::ALL.iter().enumerate().map(|(ix, page)| {
                            let page = *page;
                            named(
                                controls::chip(
                                    ("page-chip", ix),
                                    if searching { format!("{} {}", page.title(), self.counts[ix]) } else { page.title().to_string() },
                                    theme,
                                )
                                    .selected(page == self.page && !searching)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        this.go(page, window, cx);
                                        window.focus(&this.focus, cx);
                                    })),
                                move || format!("page-{}", page.name()),
                            )
                        }))
                        .child(open_config),
                );
        }
        div()
            .w(px(SIDEBAR))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .p(px(12.0))
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.card_border)
            .child(search)
            .child(div().h(px(8.0)).flex_none())
            // The pages are the library's menu items: it draws the one that is open and the one that is pointed at,
            // and says which is which to what reads the screen aloud.
            .children(Page::ALL.into_iter().enumerate().map(|(ix, page)| {
                let active = page == self.page && !searching;
                let count = self.counts[ix];
                let item = SidebarMenuItem::new(page.title())
                    .active(active)
                    .text_size(px(13.0))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.go(page, window, cx);
                        window.focus(&this.focus, cx);
                    }))
                    .render(SharedString::from(format!("page-item-{}", page.name())), window, cx);
                named(
                    div()
                        .relative()
                        .w_full()
                        .flex_none()
                        .when(searching && count == 0, |row| row.opacity(0.5))
                        .child(item)
                        .when(searching, |row| {
                            row.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right(px(controls::MD))
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.5))
                                    .text_color(if count > 0 { theme.accent } else { theme.text_faint })
                                    .child(SharedString::from(count.to_string())),
                            )
                        }),
                    move || format!("page-{}", page.name()),
                )
            }))
            .child(div().flex_1())
            .child(open_config)
            .child(
                div()
                    .pt(px(6.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(mono)
                    .text_size(px(10.5))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(place)),
            )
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
        probe::forget();
        let theme = self.theme;
        let viewport = crate::scale::viewport(window);
        let height = (f32::from(viewport.height) * 0.88).min(680.0);
        if self.page == Page::Terminal || !self.search.read(cx).text().trim().is_empty() {
            self.look_for_monospace(cx);
        }

        let query = self.search.read(cx).text().trim().to_string();
        let searching = !query.is_empty();
        let found = if searching { self.found_rows(&query, window, cx) } else { Vec::new() };
        self.results_shown = found.iter().map(|hit| (hit.page, hit.title)).collect();
        self.cursor = self.cursor.min(found.len().saturating_sub(1));
        self.counts = Page::ALL.map(|page| found.iter().filter(|hit| hit.page == page).count());
        let items = if searching { Vec::new() } else { self.items(self.page, window, cx) };
        let none_found = searching && found.is_empty();
        let (title, about) = if searching {
            let about = if found.is_empty() {
                format!("Nothing found for \u{201c}{query}\u{201d}.")
            } else {
                format!("{} found for \u{201c}{query}\u{201d}. Up and down to move, Return to go to the setting.", found.len())
            };
            ("Search", about)
        } else {
            (self.page.title(), self.page.about().to_string())
        };

        let narrow = f32::from(viewport.width) < NARROW;
        let sidebar = self.sidebar(narrow, window, cx);
        let body = named(
            div()
                .id("settings-body")
                .track_scroll(&self.scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(28.0))
                .pt(px(18.0))
                .pb(px(24.0))
                .flex()
                .flex_col()
                .children(if searching { self.result_rows(&found, cx) } else { self.lay_out(items) })
                .when(none_found, |body| {
                    body.child(
                        controls::state_block(
                            controls::Phase::Empty,
                            controls::Room::Page,
                            format!("No setting goes with \u{201c}{query}\u{201d}"),
                            &theme,
                        )
                        .icon(assets::SEARCH)
                        .hint("Try another word, or look through the pages at the left.")
                        .named("state-settings-search"),
                    )
                }),
            || "settings-body".to_string(),
        );

        if let Some(at) = self.flash_at.take() {
            self.scroll.scroll_to_top_of_item(at);
            if let Some(flash) = &self.flash {
                flash.scrolled.set(true);
            }
        }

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
            .pt(px((f32::from(viewport.height) * 0.06).max(24.0)))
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
            .child(widgets::arrive(
                widgets::card(theme)
                    .rounded(px(controls::RADIUS_BIG))
                    .flex_row()
                    .when(narrow, |card| card.flex_col())
                    .w(px(WIDTH))
                    .max_w(gpui_kit::relative(0.94))
                    .h(px(height))
                    // A click inside is not a click on the scrim; it takes the
                    // keyboard back from the field.
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                    }))
                    .child(sidebar)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .when(!narrow, |column| column.h_full())
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .h(px(72.0))
                                    .flex_none()
                                    .pl(px(28.0))
                                    .pr(px(14.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .border_b_1()
                                    .border_color(theme.card_border)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_size(px(18.0))
                                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                    .text_color(theme.text)
                                                    .child(title),
                                            )
                                            .child(
                                                div()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_size(px(12.5))
                                                    .text_color(theme.text_dim)
                                                    .child(SharedString::from(about)),
                                            ),
                                    )
                                    .child(named(
                                        controls::icon_button("settings-close", assets::CLOSE, theme)
                                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Close))),
                                        || "settings-close".to_string(),
                                    )),
                            )
                            .child(widgets::scrolling(body, &self.scroll))
                            .when_some(self.problem.clone(), |column, problem| {
                                column.child(
                                    div()
                                        .flex_none()
                                        .px(px(28.0))
                                        .py(px(8.0))
                                        .max_h(px(90.0))
                                        .overflow_hidden()
                                        .border_t_1()
                                        .border_color(theme.card_border)
                                        .text_size(px(12.0))
                                        .text_color(theme.danger)
                                        .child(SharedString::from(problem)),
                                )
                            }),
                    ),
                "settings-card",
            ))
    }
}

/// Which of the folders are not folders. It asks the disk of each, so it is for a thread that is not the window's.
fn missing_folders(folders: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    folders.iter().filter(|folder| !folder.is_dir()).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_that_are_not_there_are_told_and_a_file_is_not_a_folder() {
        let dir = std::env::temp_dir().join(format!("cursio-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("code")).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let (code, notes, gone) = (dir.join("code"), dir.join("notes.txt"), dir.join("gone"));
        assert_eq!(missing_folders(&[code.clone(), notes.clone(), gone.clone()]), [notes, gone]);
        assert!(missing_folders(&[code]).is_empty() && missing_folders(&[]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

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

    #[test]
    fn the_fonts_offered_are_installed_ones_and_the_one_that_is_set() {
        let installed: Vec<String> =
            ["Arial", "Courier New", "Menlo", "Monaco", "Hack", "JetBrains Mono", "Fira Code"].map(String::from).to_vec();
        let names = |set: &str| -> Vec<String> {
            fonts_to_choose(set, &installed).into_iter().map(|(_, name)| name).collect()
        };
        // Known programming fonts that are there, in the order of the list, four at most.
        assert_eq!(names("Menlo"), ["Menlo", "Monaco", "JetBrains Mono", "Fira Code"]);
        // What is set stays on offer, whatever it is, and is not offered twice.
        assert_eq!(names("Comic Mono"), ["Menlo", "Monaco", "JetBrains Mono", "Comic Mono"]);
        assert_eq!(names("monaco"), ["Menlo", "monaco", "JetBrains Mono", "Fira Code"]);
        // Nothing installed that is known: only what is set.
        assert_eq!(fonts_to_choose("Menlo", &[]).len(), 1);
        assert!(fonts_to_choose("", &[]).is_empty());
    }

}
