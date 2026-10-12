//! The command palette: everything that can be done, one search away. Agents
//! come first, since starting one is what it is most often opened for.

use crate::agents::{Agent, Form};
use crate::assets;
use crate::field::{Field, FieldEvent};
use crate::theme::{Scheme, Theme, schemes};
use crate::widgets;
use gpui_kit::component::IndexPath;
use gpui_kit::component::list::{List, ListDelegate, ListItem, ListState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, BoxShadow, Context, Entity, EventEmitter, FocusHandle, HighlightStyle, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render,
    ScrollStrategy, SharedString, Styled, StyledText, Subscription, WeakEntity, Window, div, point, px, svg,
};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Rows shown at once.
const ROWS: usize = 8;
const ROW_HEIGHT: f32 = 48.0;

/// Things the window can do by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    SplitRight,
    SplitDown,
    ClosePane,
    CloseTab,
    RenameTab,
    /// The tabs of one project side by side, each project with its colour.
    GroupTabs,
    /// The tabs of the project of the tab in front, folded into one chip of the strip.
    FoldProject,
    /// The tabs of every project that is folded, back in the strip.
    UnfoldProjects,
    /// The tab in front kept among the tabs of its project, whatever its shell does.
    PinTab,
    /// The tab in front let go of the project it was pinned to.
    UnpinTab,
    /// A colour and a picture for the agent in the pane in front, to tell it
    /// by in the tabs and the rail.
    MarkAgent,
    NextTab,
    PreviousTab,
    /// The tabs, to go to one by name: those that ask something of the user first.
    GoToTab,
    /// What is selected, put on the line of an agent, to ask about it.
    AskAgent,
    NextPane,
    PreviousPane,
    NextAttention,
    /// The card of the agent that wants the user most, from the rail.
    AnswerAgents,
    /// A frame drawn round something on the screen, and its picture put in
    /// the pane.
    PointAtScreen,
    EqualizePanes,
    ToggleAppearance,
    Bigger,
    Smaller,
    ActualSize,
    ClearScreen,
    Find,
    FindNext,
    FindPrevious,
    /// The commands that were run in the shell before, to put one on the line
    /// again.
    History,
    /// The files of the project, beside the panes.
    Files,
    /// The card beside the panes, at the sessions of the project: the agents
    /// at work in it, and the ones it had before, to go back to.
    Sessions,
    /// The card beside the panes, at what has changed in the project.
    Changes,
    /// A file of the project by a few letters of its name, to put its name
    /// on the line of the pane.
    FindFile,
    /// The projects that were worked in lately, to go to one by name.
    Projects,
    OpenSettings,
    OpenWelcome,
    /// The settings, at the other computers, with the name to be typed.
    AddComputer,
    /// The settings, at what an agent can be given to use: Cursio's tools.
    ToolsForAgents,
    Quit,
    QuitAndEnd,
    /// Every tab at once, as small cards with a live picture of each screen.
    ShowAllTabs,
    /// The schemes of colour the window can wear, to try on and choose from.
    ChangeTheme,
    /// The desktop shows through the window, or stops.
    ToggleGlass,
    /// The tabs down the left side of the window, in a list that says how each agent is.
    VerticalTabs,
    /// The tabs in a strip along the top, as they were.
    HorizontalTabs,
}

impl Command {
    pub const ALL: &'static [Command] = &[
        Command::NewTab,
        Command::SplitRight,
        Command::SplitDown,
        Command::ClosePane,
        Command::CloseTab,
        Command::RenameTab,
        Command::GroupTabs,
        Command::FoldProject,
        Command::UnfoldProjects,
        Command::PinTab,
        Command::UnpinTab,
        Command::VerticalTabs,
        Command::HorizontalTabs,
        Command::MarkAgent,
        Command::NextTab,
        Command::PreviousTab,
        Command::GoToTab,
        Command::ShowAllTabs,
        Command::AskAgent,
        Command::NextPane,
        Command::PreviousPane,
        Command::NextAttention,
        Command::AnswerAgents,
        Command::PointAtScreen,
        Command::EqualizePanes,
        Command::Find,
        Command::FindNext,
        Command::FindPrevious,
        Command::History,
        Command::Files,
        Command::Sessions,
        Command::Changes,
        Command::FindFile,
        Command::Projects,
        Command::ClearScreen,
        Command::ToggleAppearance,
        Command::ChangeTheme,
        Command::ToggleGlass,
        Command::Bigger,
        Command::Smaller,
        Command::ActualSize,
        Command::OpenSettings,
        Command::OpenWelcome,
        Command::AddComputer,
        Command::ToolsForAgents,
        Command::Quit,
        Command::QuitAndEnd,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Command::NewTab => "New Tab",
            Command::SplitRight => "Split Right",
            Command::SplitDown => "Split Down",
            Command::ClosePane => "Close Pane",
            Command::CloseTab => "Close Tab",
            Command::RenameTab => "Rename Tab",
            Command::GroupTabs => "Group Tabs by Project",
            Command::FoldProject => "Fold This Project's Tabs into One",
            Command::UnfoldProjects => "Unfold the Projects' Tabs",
            Command::PinTab => "Pin This Tab to Its Project",
            Command::UnpinTab => "Unpin This Tab",
            Command::MarkAgent => "Mark This Agent",
            Command::NextTab => "Next Tab",
            Command::PreviousTab => "Previous Tab",
            Command::GoToTab => "Go to a Tab",
            Command::AskAgent => "Ask an Agent About the Selection",
            Command::NextPane => "Next Pane",
            Command::PreviousPane => "Previous Pane",
            Command::NextAttention => "Next Pane That Needs You",
            Command::AnswerAgents => "Answer Agents",
            Command::PointAtScreen => "Point at the Screen",
            Command::EqualizePanes => "Equalize Panes",
            Command::ToggleAppearance => "Switch Light or Dark",
            Command::ChangeTheme => "Change Theme...",
            Command::ToggleGlass => "Toggle Translucent Window",
            Command::Bigger => "Bigger Text",
            Command::Smaller => "Smaller Text",
            Command::ActualSize => "Actual Text Size",
            Command::ClearScreen => "Clear Screen",
            Command::Find => "Find",
            Command::FindNext => "Find Next",
            Command::FindPrevious => "Find Previous",
            Command::History => "Command History",
            Command::Files => "Show or Hide Files",
            Command::Sessions => "Show the Sessions of the Project",
            Command::Changes => "Show What Changed",
            Command::FindFile => "Find a File",
            Command::Projects => "Go to a Project",
            Command::OpenSettings => "Open Settings",
            Command::OpenWelcome => "Welcome and Setup",
            Command::AddComputer => "Add Another Computer",
            Command::ToolsForAgents => "Tools for Agents",
            Command::Quit => "Quit Cursio",
            Command::QuitAndEnd => "Quit and End All Sessions",
            Command::ShowAllTabs => "Show All Tabs",
            Command::VerticalTabs => "Switch to Vertical Tabs",
            Command::HorizontalTabs => "Switch to Horizontal Tabs",
        }
    }

    pub fn shortcut(self) -> Option<&'static str> {
        Some(match self {
            Command::NewTab => "⌘T",
            Command::SplitRight => "⌘D",
            Command::SplitDown => "⇧⌘D",
            Command::ClosePane => "⌘W",
            Command::CloseTab => "⇧⌘W",
            Command::NextTab => "⇧⌘]",
            Command::PreviousTab => "⇧⌘[",
            Command::NextPane => "⌘]",
            Command::PreviousPane => "⌘[",
            Command::NextAttention => "⌘J",
            Command::EqualizePanes => "⌃⌘=",
            Command::ToggleAppearance => "⇧⌘L",
            Command::Bigger => "⌘+",
            Command::Smaller => "⌘−",
            Command::ActualSize => "⌘0",
            Command::ClearScreen => "⌘K",
            Command::Find => "⌘F",
            Command::FindNext => "⌘G",
            Command::FindPrevious => "⇧⌘G",
            Command::AskAgent => "⇧⌘A",
            Command::History => "⌘R",
            Command::Files => "⌘B",
            Command::FindFile => "⇧⌘B",
            Command::Projects => "⌘O",
            Command::ShowAllTabs => "⇧⌘\\",
            Command::Sessions
            | Command::Changes
            | Command::RenameTab
            | Command::GroupTabs
            | Command::FoldProject
            | Command::UnfoldProjects
            | Command::PinTab
            | Command::UnpinTab
            | Command::GoToTab
            | Command::MarkAgent
            | Command::ChangeTheme
            | Command::ToggleGlass
            | Command::OpenSettings
            | Command::OpenWelcome
            | Command::AddComputer
            | Command::ToolsForAgents
            | Command::AnswerAgents
            | Command::VerticalTabs
            | Command::HorizontalTabs
            | Command::PointAtScreen => return None,
            Command::Quit => "⌘Q",
            Command::QuitAndEnd => "⌥⌘Q",
        })
    }

    /// Other words someone might look for it by.
    pub fn keywords(self) -> &'static str {
        match self {
            Command::NewTab => "open terminal shell window",
            Command::SplitRight => "pane vertical divide side",
            Command::SplitDown => "pane horizontal divide below",
            Command::ClosePane => "kill remove end",
            Command::CloseTab => "kill remove end",
            Command::RenameTab => "name title label call tab",
            Command::GroupTabs => "tabs projects together order sort arrange organise organize colour color workspace group side by side",
            Command::FoldProject => "collapse hide tabs project group one chip fold shrink fewer less clutter many",
            Command::UnfoldProjects => "expand show tabs project group fold collapse open all back",
            Command::PinTab => "keep stay tab project group fixed lock anchor attach sticky cd away drift moves",
            Command::UnpinTab => "release unlock detach free tab project group let go loose",
            Command::MarkAgent => "colour color icon picture look tag label mark tell apart identity avatar emoji",
            Command::NextTab => "switch forward",
            Command::PreviousTab => "switch back",
            Command::GoToTab => "list tabs switch find open jump inbox needs you asks waiting projects",
            Command::AskAgent => "selected selection text paste send explain error output question ask agent claude codex line prompt highlight",
            Command::NextPane => "focus switch forward",
            Command::PreviousPane => "focus switch back",
            Command::NextAttention => "jump agent waiting asking done failed attention inbox needs",
            Command::AnswerAgents => "inbox rail card agents permission question reply waiting needs answer keys",
            Command::PointAtScreen => "screenshot picture image region frame area show agent look this capture select draw point",
            Command::EqualizePanes => "balance resize same size layout",
            Command::ToggleAppearance => "theme dark mode light mode appearance",
            Command::ChangeTheme => "theme colour color scheme dark light palette solarized gruvbox nord dracula tokyo catppuccin one rose pine everforest kanagawa ayu",
            Command::ToggleGlass => "translucent transparent glass blur frosted see through desktop vibrancy window background",
            Command::Bigger => "zoom in font larger increase",
            Command::Smaller => "zoom out font decrease",
            Command::ActualSize => "zoom reset font default",
            Command::ClearScreen => "clean reset history",
            Command::Find => "search text in this pane scrollback history look for",
            Command::FindNext => "search older match",
            Command::FindPrevious => "search newer match",
            Command::History => "commands ran before earlier past recent shell zsh bash fish again repeat last terminal line warp",
            Command::Files => "tree folder folders project explorer sidebar browse directory navigator mention file agent git",
            Command::Sessions => "agents running earlier past previous resume continue go back session history project card sidebar",
            Command::Changes => "changes changed diff git modified files review since commit patch lines hunk send agent sidebar card",
            Command::FindFile => "search open quick go to file name mention at agent prompt path fuzzy project",
            Command::Projects => "project folder repo repository git switch change recent open workspace directory go to branch",
            Command::OpenSettings => "config preferences configuration toml agents font",
            Command::OpenWelcome => "welcome first run setup set up hooks install agents onboarding intro",
            Command::AddComputer => "machine remote ssh server host connect mac mini linux another other new",
            Command::ToolsForAgents => {
                "mcp give agents use panes browser screen computer use mouse keyboard screenshot picture look read only install claude codex cursor omp pi opencode"
            }
            Command::Quit => "exit close window detach keep running",
            Command::QuitAndEnd => "exit kill sessions stop everything shutdown",
            Command::ShowAllTabs => {
                "overview grid thumbnails pictures preview miniature mission control expose all tabs see every agent screens live needs you working find"
            }
            Command::VerticalTabs => "sidebar side list left column tabs layout agents status vertical rex",
            Command::HorizontalTabs => "strip top bar row tabs layout horizontal sidebar back default",
        }
    }
}

/// Getting Cursio set up: each is a command of Cursio's own, run in a tab where
/// what it says can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    /// So the rail knows what Claude Code and Codex are doing.
    InstallHooks,
    RemoveHooks,
    /// What is set up, and what is not.
    Doctor,
}

impl Setup {
    pub const ALL: [Setup; 3] = [Setup::Doctor, Setup::InstallHooks, Setup::RemoveHooks];

    pub fn title(self) -> &'static str {
        match self {
            Setup::InstallHooks => "Install Agent Hooks",
            Setup::RemoveHooks => "Remove Agent Hooks",
            Setup::Doctor => "Check Setup",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Setup::InstallHooks => "so the rail knows what Claude Code and Codex are doing",
            Setup::RemoveHooks => "takes Cursio's lines out of their settings again",
            Setup::Doctor => "what is set up for Cursio, and what is not",
        }
    }

    fn keywords(self) -> &'static str {
        match self {
            Setup::InstallHooks => "setup hooks claude codex status rail install enable onboarding",
            Setup::RemoveHooks => "setup hooks claude codex status rail uninstall disable remove",
            Setup::Doctor => "setup doctor check onboarding help what is missing status machines",
        }
    }

    /// What is typed into the new tab. `CURSIO_BIN` is the program that is
    /// running, which is how it is found even when it is in no `PATH`.
    pub fn command(self) -> &'static str {
        match self {
            Setup::InstallHooks => "\"$CURSIO_BIN\" hooks install",
            Setup::RemoveHooks => "\"$CURSIO_BIN\" hooks uninstall",
            Setup::Doctor => "\"$CURSIO_BIN\" doctor --machines",
        }
    }
}

/// What picking a row does.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Command(Command),
    Agent(Agent),
    /// Go to the tab at this position.
    Tab(usize),
    /// Show this machine's shells, connecting first if need be.
    Machine(String),
    /// Start the agents of a rig (or, with `down`, end them).
    Rig { name: String, down: bool },
    Setup(Setup),
    /// The program in this pane is an agent, though Cursio does not know it.
    Teach(String),
    /// A command that was run before: to be put on the command line again.
    History(String),
    /// Go to this project: its tab when there is one, else a new tab in it.
    Project(PathBuf),
    /// Put the agent of this pane in its other form: a conversation, or its own screen.
    Switch { chat: bool },
    /// Dress the window in the scheme with this id.
    Scheme(&'static str),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub choice: Choice,
    pub title: String,
    /// A second, quieter line.
    pub detail: Option<String>,
    pub keywords: String,
    /// It asks something of the user: it is shown as such, and listed first.
    pub urgent: bool,
    /// A colour it has (a project's), as `0xRRGGBB`.
    pub tint: Option<u32>,
}

impl Entry {
    pub fn command(command: Command) -> Entry {
        Entry {
            choice: Choice::Command(command),
            title: command.title().to_string(),
            detail: None,
            keywords: command.keywords().to_string(),
            urgent: false,
            tint: None,
        }
    }

    pub fn agent(agent: &Agent) -> Entry {
        Entry {
            choice: Choice::Agent(agent.clone()),
            title: agent.name.clone(),
            detail: Some(agent.shown()),
            keywords: format!("agent ai coding {}", agent.command),
            urgent: false,
            tint: None,
        }
    }

    /// A machine that is open (to go to) or one that is only known (to
    /// connect to).
    pub fn machine(name: &str, host: Option<&str>, open: bool) -> Entry {
        Entry {
            choice: Choice::Machine(name.to_string()),
            title: format!("{} {name}", if open { "Switch to" } else { "Connect to" }),
            detail: Some(host.unwrap_or("this Mac").to_string()),
            keywords: "machine computer remote ssh server host".to_string(),
            urgent: false,
            tint: None,
        }
    }

    /// Puts the agent of the pane in its other form, where it goes on from its session.
    pub fn switch(agent: &str, chat: bool) -> Entry {
        Entry {
            choice: Choice::Switch { chat },
            title: format!("Switch {agent} to {}", if chat { "Chat" } else { "Terminal" }),
            detail: Some(
                if chat {
                    "a conversation that Cursio draws; it goes on from the session"
                } else {
                    "its own screen, as in any terminal; it goes on from the session"
                }
                .to_string(),
            ),
            keywords: "switch view chat terminal tui screen conversation form agent resume".to_string(),
            urgent: false,
            tint: None,
        }
    }

    /// Tells that what runs in the pane is an agent.
    pub fn teach(program: &str) -> Entry {
        Entry {
            choice: Choice::Teach(program.to_string()),
            title: format!("Track {program} as an Agent"),
            detail: Some("show it in the rail, and tell you when it waits for you".to_string()),
            keywords: "agent track follow teach add rail unknown program treat".to_string(),
            urgent: false,
            tint: None,
        }
    }

    pub fn setup(setup: Setup) -> Entry {
        Entry {
            choice: Choice::Setup(setup),
            title: setup.title().to_string(),
            detail: Some(setup.detail().to_string()),
            keywords: setup.keywords().to_string(),
            urgent: false,
            tint: None,
        }
    }

    /// A scheme of colours, as the picker of them lists it: the family stands at the right, and is a word to look
    /// it up by.
    pub fn scheme(scheme: &Scheme) -> Entry {
        Entry {
            choice: Choice::Scheme(scheme.id),
            title: scheme.name.to_string(),
            detail: None,
            keywords: format!("theme colour color scheme {} {}", scheme.family.name(), scheme.id),
            urgent: false,
            tint: None,
        }
    }

    /// A rig of the config file: to start, or to end.
    pub fn rig(name: &str, seats: usize, down: bool) -> Entry {
        Entry {
            choice: Choice::Rig { name: name.to_string(), down },
            title: format!("{} rig {name}", if down { "Stop" } else { "Start" }),
            detail: Some(format!("{seats} agent{}", if seats == 1 { "" } else { "s" })),
            keywords: "rig team agents group orchestra start stop".to_string(),
            urgent: false,
            tint: None,
        }
    }

    /// A command that was run before.
    pub fn history(command: &str) -> Entry {
        Entry {
            choice: Choice::History(command.to_string()),
            title: command.to_string(),
            detail: None,
            keywords: String::new(),
            urgent: false,
            tint: None,
        }
    }

    /// A project that was worked in lately: its name, and where it is and
    /// which branch it is on.
    pub fn project(root: &Path, branch: Option<&str>, home: Option<&Path>, open: bool) -> Entry {
        let mut detail = crate::projects::shown(root, home);
        if let Some(branch) = branch {
            detail.push_str(" \u{b7} ");
            detail.push_str(branch);
        }
        if open {
            detail.push_str(" \u{b7} open in a tab");
        }
        Entry {
            choice: Choice::Project(root.to_path_buf()),
            title: crate::projects::name_of(root),
            detail: Some(detail),
            keywords: "project folder repo repository git switch go to open recent".to_string(),
            urgent: false,
            tint: None,
        }
    }

    /// It asks something of the user.
    pub fn asking(mut self) -> Entry {
        self.urgent = true;
        self
    }

    /// It has a colour: the one of the project it belongs to.
    pub fn tinted(mut self, rgb: u32) -> Entry {
        self.tint = Some(rgb);
        self
    }

    pub fn tab(index: usize, heading: &str, folder: Option<&str>) -> Entry {
        Entry {
            choice: Choice::Tab(index),
            title: heading.to_string(),
            detail: folder.map(str::to_string),
            keywords: format!("go to switch tab {}", index + 1),
            urgent: false,
            tint: None,
        }
    }
}

pub enum PaletteEvent {
    /// A row was picked. `alternate` is the second way of running it: for an
    /// agent, beside the current pane instead of in a tab of its own. `other` is for an agent that has two forms (a
    /// chat and its own screen): the one that is not the first.
    Run { choice: Choice, alternate: bool, other: bool },
    Dismiss,
    /// The chosen row is a scheme, and the window is to wear it while it is: nothing is kept until it is run.
    Preview(&'static str),
}

impl EventEmitter<PaletteEvent> for Palette {}

/// What a palette that lists the commands that were run before says and uses.
struct Past {
    /// What is said when there is nothing to list, and why.
    nothing: String,
    /// The font the commands are written in.
    mono: SharedString,
}

pub struct Palette {
    field: Entity<Field>,
    entries: Vec<Entry>,
    hits: Vec<Hit>,
    selected: usize,
    /// The list of the component library that draws the rows that are in sight, and scrolls them.
    list: Entity<ListState<Rows>>,
    /// The rows are to be made again from the hits, and the list is to be taken to the row that is chosen,
    /// the next time it is drawn.
    remake: bool,
    reveal: bool,
    theme: Theme,
    /// Set when the entries are the commands that were run before.
    past: Option<Past>,
    /// Set when the entries are the projects: what is said when there are none.
    note: Option<String>,
    /// Set when the entries are the tabs, and nothing else.
    tabs: bool,
    /// Set when the entries are the schemes of colour: which one the window is in, to be ticked.
    themes: Option<&'static str>,
    _subscription: Subscription,
}

/// An entry that matches the query.
#[derive(Clone, Debug)]
struct Hit {
    entry: usize,
    /// Which characters of the title matched, to be shown.
    matched: Vec<usize>,
}

impl Palette {
    pub fn new(entries: Vec<Entry>, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, "Search commands, agents and tabs", None, None, theme, window, cx)
    }

    /// A palette of the projects that were worked in lately, the latest
    /// first. `nothing` is what is said when there are none.
    pub fn projects(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(entries, "Go to a project", None, Some(nothing), theme, window, cx)
    }

    /// A palette of the tabs, and nothing else: a way to go to one by its name.
    pub fn tabs(entries: Vec<Entry>, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, "Go to a tab", None, None, theme, window, cx);
        palette.tabs = true;
        palette
    }

    /// A palette of the schemes of colour, on the one that is in use. Moving to a row says so in
    /// `PaletteEvent::Preview`, so that the window can wear the scheme before it is chosen.
    pub fn themes(entries: Vec<Entry>, current: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, "Select Theme...", None, None, theme, window, cx);
        palette.themes = Some(current);
        if let Some(at) = palette.hits.iter().position(|hit| palette.entries[hit.entry].choice == Choice::Scheme(current)) {
            palette.selected = at;
        }
        palette
    }

    /// A palette of the commands that were run before, newest first. `nothing`
    /// is what is said when there are none, and why.
    pub fn history(
        commands: &[String],
        nothing: String,
        mono: SharedString,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entries = commands.iter().map(|command| Entry::history(command)).collect();
        Self::build(entries, "Search the commands you ran", Some(Past { nothing, mono }), None, theme, window, cx)
    }

    fn build(
        entries: Vec<Entry>,
        placeholder: &'static str,
        past: Option<Past>,
        note: Option<String>,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| Field::new(placeholder, theme, 16.0, window, cx));
        let subscription = cx.subscribe(&field, |this, _, _: &FieldEvent, cx| {
            this.refilter(cx);
        });
        let rows = Rows {
            lines: Vec::new(),
            selected: 0,
            theme,
            mono: past.as_ref().map(|past| past.mono.clone()),
            palette: cx.weak_entity(),
        };
        let list = cx.new(|cx| ListState::new(rows, window, cx));
        let mut palette = Palette {
            field,
            entries,
            hits: Vec::new(),
            selected: 0,
            list,
            remake: true,
            reveal: true,
            theme,
            past,
            note,
            tabs: false,
            themes: None,
            _subscription: subscription,
        };
        palette.rank();
        palette.focus_handle(cx).focus(window, cx);
        palette
    }

    /// Whether this lists the commands that were run before.
    pub fn is_history(&self) -> bool {
        self.past.is_some()
    }

    /// Whether this lists the projects.
    pub fn is_projects(&self) -> bool {
        self.note.is_some()
    }

    /// Whether this lists the tabs, and nothing else.
    pub fn is_tabs(&self) -> bool {
        self.tabs
    }


    /// The commands that were being fetched have come (or there are none, and
    /// `nothing` says why).
    pub fn fill_history(&mut self, commands: &[String], nothing: String, cx: &mut Context<Self>) {
        let Some(past) = &mut self.past else {
            return;
        };
        past.nothing = nothing;
        self.entries = commands.iter().map(|command| Entry::history(command)).collect();
        self.refilter(cx);
    }

    /// What it lists and which row is chosen, for tests.
    pub fn describe(&self, cx: &gpui_kit::App) -> String {
        let count = self.hits.len();
        let mut out = format!(
            "palette: {}, query {:?}, {count} result{}\n",
            if self.past.is_some() {
                "history"
            } else if self.note.is_some() {
                "projects"
            } else if self.tabs {
                "tabs"
            } else if self.themes.is_some() {
                "themes"
            } else {
                "everything"
            },
            self.query(cx),
            if count == 1 { "" } else { "s" },
        );
        if self.entries.is_empty()
            && let Some(nothing) = self.past.as_ref().map(|past| &past.nothing).or(self.note.as_ref())
        {
            out.push_str(&format!("  nothing: {nothing}\n"));
        }
        for (ix, hit) in self.hits.iter().enumerate().take(ROWS) {
            let entry = &self.entries[hit.entry];
            // What starts an agent is told too: it is the way it is started that is looked at.
            let how = match (&entry.choice, &entry.detail) {
                (Choice::Agent(_) | Choice::Tab(_), Some(detail)) => format!("  [{detail}]"),
                (Choice::Scheme(id), _) => format!("  [{id}{}]", if self.themes == Some(id) { ", in use" } else { "" }),
                _ => String::new(),
            };
            out.push_str(&format!("  {} {}{how}\n", if ix == self.selected { ">" } else { " " }, entry.title));
        }
        out
    }

    /// Types into the query, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    pub fn focus_handle(&self, cx: &gpui_kit::App) -> FocusHandle {
        self.field.read(cx).focus.clone()
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.field.update(cx, |field, cx| field.set_theme(theme, cx));
        cx.notify();
    }

    /// Swaps the list, as when more agents were found; what was typed stays.
    pub fn set_entries(&mut self, entries: Vec<Entry>, cx: &mut Context<Self>) {
        let chosen = self.hits.get(self.selected).map(|hit| self.entries[hit.entry].choice.clone());
        self.entries = entries;
        self.rank();
        if let Some(chosen) = chosen
            && let Some(at) = self
                .hits
                .iter()
                .position(|hit| self.entries[hit.entry].choice == chosen)
            {
                self.selected = at;
            }
        self.keep_selected_in_view();
        cx.notify();
    }

    fn query(&self, cx: &gpui_kit::App) -> String {
        self.field.read(cx).text().to_string()
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        self.rank_with(&self.query(cx));
        self.selected = 0;
        self.reveal = true;
        self.moved(cx);
        cx.notify();
    }

    /// The chosen row is another one. When the rows are schemes, the window is told to wear it.
    fn moved(&self, cx: &mut Context<Self>) {
        if self.themes.is_none() {
            return;
        }
        if let Some(Choice::Scheme(id)) = self.hits.get(self.selected).map(|hit| &self.entries[hit.entry].choice) {
            cx.emit(PaletteEvent::Preview(id));
        }
    }

    fn rank(&mut self) {
        self.rank_with("");
    }

    fn rank_with(&mut self, query: &str) {
        self.hits = rank(&self.entries, query);
        self.remake = true;
    }

    /// The chosen row is one of the rows, and the list is taken to it when it is next drawn.
    fn keep_selected_in_view(&mut self) {
        if self.selected >= self.hits.len() {
            self.selected = self.hits.len().saturating_sub(1);
        }
        self.reveal = true;
    }

    /// The rows as the list is given them: everything that is drawn of a row, ready.
    fn lines(&self) -> Vec<Line> {
        self.hits
            .iter()
            .map(|hit| {
                let entry = &self.entries[hit.entry];
                let trailing = match &entry.choice {
                    Choice::Command(command) => command.shortcut().map_or(Trailing::None, |keys| Trailing::Keys(keys.to_string())),
                    Choice::Agent(agent) => Trailing::Agent(agent.twin.as_deref().map(crate::agents::form_of)),
                    Choice::History(_) => Trailing::History,
                    Choice::Project(_) => Trailing::Project,
                    Choice::Tab(index) if *index < 9 => Trailing::Tab(*index),
                    Choice::Scheme(id) => Trailing::Scheme {
                        family: schemes::find(id).map_or("", |scheme| scheme.family.name()),
                        current: self.themes == Some(*id),
                    },
                    _ => Trailing::None,
                };
                Line {
                    title: SharedString::from(entry.title.clone()),
                    ranges: highlight_ranges(&entry.title, &hit.matched),
                    detail: entry.detail.clone().map(SharedString::from),
                    icon: icon_for(&entry.choice),
                    urgent: entry.urgent,
                    tint: entry.tint.map(|rgb| gpui_kit::rgb(rgb).into()),
                    agent: matches!(entry.choice, Choice::Agent(_)),
                    swatch: match &entry.choice {
                        Choice::Scheme(id) => schemes::find(id).map(Swatch::of),
                        _ => None,
                    },
                    trailing,
                }
            })
            .collect()
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.hits.len() as isize;
        if count == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).rem_euclid(count) as usize;
        self.keep_selected_in_view();
        self.moved(cx);
        cx.notify();
    }

    fn page(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.hits.len() as isize;
        if count == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).clamp(0, count - 1) as usize;
        self.keep_selected_in_view();
        self.moved(cx);
        cx.notify();
    }

    fn run(&mut self, at: usize, alternate: bool, other: bool, cx: &mut Context<Self>) {
        if let Some(hit) = self.hits.get(at) {
            let choice = self.entries[hit.entry].choice.clone();
            cx.emit(PaletteEvent::Run { choice, alternate, other });
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let m = &keystroke.modifiers;
        match (keystroke.key.as_str(), m.control, m.platform, m.shift) {
            ("escape", ..) => cx.emit(PaletteEvent::Dismiss),
            ("enter", _, platform, _) => self.run(self.selected, platform, m.alt, cx),
            ("up", ..) | ("p", true, ..) => self.step(-1, cx),
            ("down", ..) | ("n", true, ..) => self.step(1, cx),
            ("tab", _, _, false) => self.step(1, cx),
            ("tab", _, _, true) => self.step(-1, cx),
            ("pageup", ..) => self.page(-(ROWS as isize), cx),
            ("pagedown", ..) => self.page(ROWS as isize, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// Entries that match the query, best first. With nothing typed, all of them
/// in the order given.
///
/// A title that the query follows closely comes first, then a word of the
/// keywords or of the second line that the query begins, and last a title in
/// which the letters are only scattered: those are found, but never above a
/// better kind of match.
fn rank(entries: &[Entry], query: &str) -> Vec<Hit> {
    let mut scored: Vec<(i32, usize, Vec<usize>)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if query.trim().is_empty() {
            scored.push((0, index, Vec::new()));
            continue;
        }
        let mut best: Option<(i32, Vec<usize>)> = None;
        let mut consider = |score: i32, matched: Vec<usize>| {
            if best.as_ref().is_none_or(|(top, _)| score > *top) {
                best = Some((score, matched));
            }
        };
        if let Some((score, matched)) = fuzzy(query, &entry.title) {
            if firm(&entry.title, &matched) {
                consider(200 + score, matched);
            } else {
                consider(score.clamp(1, 80), matched);
            }
        }
        if let Some(score) = loose(query, &entry.keywords) {
            consider(100 + score, Vec::new());
        }
        if let Some(score) = entry.detail.as_deref().and_then(|text| loose(query, text)) {
            consider(90 + score, Vec::new());
        }
        if let Some((score, matched)) = best {
            scored.push((score, index, matched));
        }
    }
    // The sort is stable: equally good matches stay in the order given.
    scored.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    scored
        .into_iter()
        .map(|(_, entry, matched)| Hit { entry, matched })
        .collect()
}

/// Whether a match reads as intended: every letter either begins a word or
/// follows the one before it, or the query is a whole piece of the title.
fn firm(title: &str, matched: &[usize]) -> bool {
    let chars: Vec<char> = title.chars().collect();
    let run = matched.windows(2).all(|pair| pair[1] == pair[0] + 1);
    if run && matched.len() >= 3 {
        return true;
    }
    matched.iter().enumerate().all(|(at, &place)| {
        place == 0
            || boundary(chars[place - 1])
            || (at > 0 && matched[at - 1] + 1 == place)
    })
}

/// How the quieter fields (the keywords, the second line) are searched: the
/// query has to begin one of their words, or sit whole inside them. Letters
/// scattered through a long text would otherwise find too much.
fn loose(query: &str, text: &str) -> Option<i32> {
    let wanted: String = query
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if wanted.is_empty() {
        return Some(0);
    }
    let text = text.to_lowercase();
    if text
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| word.starts_with(&wanted))
    {
        return Some(10);
    }
    (wanted.chars().count() >= 3 && text.contains(&wanted)).then_some(4)
}

fn lower(ch: char) -> char {
    ch.to_lowercase().next().unwrap_or(ch)
}

fn boundary(ch: char) -> bool {
    !ch.is_alphanumeric()
}

/// Whether the letters of `query` appear in `text` in order, and how well:
/// runs of letters, and letters that start a word, score higher. Also which
/// characters of the text matched.
pub fn fuzzy(query: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    let wanted: Vec<char> = query
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .map(lower)
        .collect();
    if wanted.is_empty() {
        return Some((0, Vec::new()));
    }
    let chars: Vec<char> = text.chars().collect();
    let folded: Vec<char> = chars.iter().copied().map(lower).collect();
    if folded.len() < wanted.len() {
        return None;
    }

    let mut best: Option<(i32, Vec<usize>)> = None;
    for start in 0..folded.len() {
        if folded[start] != wanted[0] {
            continue;
        }
        // From this start, take each next letter at its earliest place.
        let mut positions = vec![start];
        let mut from = start + 1;
        let mut complete = true;
        for &letter in &wanted[1..] {
            match folded[from.min(folded.len())..].iter().position(|&ch| ch == letter) {
                Some(offset) => {
                    positions.push(from + offset);
                    from += offset + 1;
                }
                None => {
                    complete = false;
                    break;
                }
            }
        }
        if !complete {
            // Later starts only have less text left.
            break;
        }
        let mut score = 0;
        let mut previous: Option<usize> = None;
        for &at in &positions {
            score += 2;
            if at == 0 {
                score += 9;
            } else if boundary(chars[at - 1]) {
                score += 7;
            }
            if let Some(before) = previous {
                if at == before + 1 {
                    score += 6;
                } else {
                    score -= ((at - before - 1) as i32).min(4);
                }
            }
            previous = Some(at);
        }
        if positions[0] == 0 {
            score += 4;
        }
        // A shorter text that matches is the more likely meaning.
        score -= (chars.len() as i32) / 10;
        if best.as_ref().is_none_or(|(top, _)| score > *top) {
            best = Some((score, positions));
        }
    }
    best
}

// ---- drawing ---------------------------------------------------------------

fn keycap(text: impl Into<SharedString>, theme: Theme) -> impl IntoElement {
    div()
        .h(px(20.0))
        .min_w(px(20.0))
        .px(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(theme.chip)
        .text_size(px(11.5))
        .text_color(theme.text_dim)
        .child(text.into())
}

fn icon_for(choice: &Choice) -> &'static str {
    match choice {
        // An agent that is known has its own logo.
        Choice::Agent(agent) => crate::mark::auto_logo(&agent.name).unwrap_or(assets::BOT),
        Choice::Command(_) => assets::ZAP,
        Choice::Tab(_) | Choice::History(_) => assets::PROMPT,
        Choice::Machine(_) => assets::SERVER,
        Choice::Rig { .. } | Choice::Teach(_) | Choice::Switch { .. } => assets::BOT,
        Choice::Setup(Setup::Doctor) => assets::CHECK,
        Choice::Setup(_) => assets::ZAP,
        Choice::Project(_) => assets::FOLDER,
        // A scheme is drawn as its colours (`Swatch`), not with an icon.
        Choice::Scheme(_) => assets::ZAP,
    }
}

/// Merges matched positions into character ranges, as byte ranges of `text`.
fn highlight_ranges(text: &str, matched: &[usize]) -> Vec<Range<usize>> {
    let offsets: Vec<usize> = text
        .char_indices()
        .map(|(at, _)| at)
        .chain(std::iter::once(text.len()))
        .collect();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for &at in matched {
        let Some(&start) = offsets.get(at) else {
            continue;
        };
        let Some(&end) = offsets.get(at + 1) else {
            continue;
        };
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

/// What a row of the palette is, ready to be drawn.
struct Line {
    title: SharedString,
    /// Which pieces of the title are what was typed, as byte ranges.
    ranges: Vec<Range<usize>>,
    detail: Option<SharedString>,
    icon: &'static str,
    /// It asks something of the user.
    urgent: bool,
    /// The colour of its project.
    tint: Option<Hsla>,
    agent: bool,
    /// What stands in place of the icon, for a scheme: how it looks.
    swatch: Option<Swatch>,
    trailing: Trailing,
}

/// A scheme in little: its ground, and the colours it is known by.
#[derive(Clone, Copy)]
struct Swatch {
    ground: Hsla,
    dots: [Hsla; 4],
}

impl Swatch {
    /// The tile that stands where an icon would: the ground of the scheme, and its colours as four dots.
    fn tile(self, theme: Theme) -> gpui_kit::Div {
        div()
            .size(px(28.0))
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .content_center()
            .gap(px(2.0))
            .p(px(7.0))
            .rounded(px(8.0))
            .bg(self.ground)
            .border_1()
            .border_color(theme.text.opacity(0.16))
            .children(self.dots.map(|dot| div().size(px(5.0)).rounded_full().bg(dot)))
    }

    fn of(scheme: &Scheme) -> Swatch {
        let term = &scheme.term;
        let ansi = |at: usize| crate::theme::to_hsla(term.ansi[at]);
        Swatch {
            ground: crate::theme::to_hsla(term.bg),
            dots: [Theme::from_scheme(scheme).accent, ansi(1), ansi(2), ansi(4)],
        }
    }
}

/// What stands at the end of a row: the keys of a command, or, for the row that is chosen, what the keys do with it.
enum Trailing {
    None,
    Keys(String),
    /// An agent: the form it has besides the one it starts in, when it has two.
    Agent(Option<Form>),
    History,
    Project,
    Tab(usize),
    /// A scheme: its family, in words, and a tick when it is the one in use.
    Scheme { family: &'static str, current: bool },
}

/// The rows, for the list of the component library to draw. The list keeps the rows that are in sight and no
/// others, scrolls, and has the scrollbar; which row is chosen, and what the rows are, the palette says.
struct Rows {
    lines: Vec<Line>,
    selected: usize,
    theme: Theme,
    /// The font the commands are written in, when the commands that were run before are listed.
    mono: Option<SharedString>,
    palette: WeakEntity<Palette>,
}

impl ListDelegate for Rows {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.lines.len()
    }

    fn render_item(&mut self, ix: IndexPath, _: &mut Window, _: &mut Context<ListState<Self>>) -> Option<ListItem> {
        let line = self.lines.get(ix.row)?;
        let (theme, row) = (self.theme, ix.row);
        let chosen = row == self.selected;
        let highlights = line
            .ranges
            .iter()
            .cloned()
            .map(|range| {
                (
                    range,
                    HighlightStyle {
                        color: Some(theme.accent),
                        font_weight: Some(gpui_kit::FontWeight::BOLD),
                        ..Default::default()
                    },
                )
            })
            .collect::<Vec<_>>();
        let hints = |hints: Vec<(&'static str, &'static str)>| {
            let mut row = div().flex().items_center().gap(px(5.0)).text_size(px(11.5)).text_color(theme.text_faint);
            for (keys, what) in hints {
                row = row.child(keycap(keys, theme)).child(what);
            }
            row.into_any_element()
        };
        let trailing = match &line.trailing {
            Trailing::Keys(keys) => Some(
                div().flex().gap(px(3.0)).children(keys.chars().map(|key| keycap(key.to_string(), theme))).into_any_element(),
            ),
            Trailing::Agent(other) if chosen => {
                let mut keys = vec![("\u{21b5}", "new tab"), ("\u{2318}\u{21b5}", "split")];
                match other {
                    Some(Form::Chat) => keys.push(("\u{2325}\u{21b5}", "as chat")),
                    Some(Form::Terminal) => keys.push(("\u{2325}\u{21b5}", "in terminal")),
                    None => {}
                }
                Some(hints(keys))
            }
            Trailing::History if chosen => Some(hints(vec![("\u{21b5}", "on the line"), ("\u{2318}\u{21b5}", "run")])),
            Trailing::Project if chosen => Some(hints(vec![("\u{21b5}", "go there"), ("\u{2318}\u{21b5}", "new tab")])),
            Trailing::Tab(index) => Some(
                div().flex().gap(px(3.0)).child(keycap("\u{2318}", theme)).child(keycap((index + 1).to_string(), theme)).into_any_element(),
            ),
            Trailing::Scheme { family, current } => Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_size(px(12.0))
                    .text_color(theme.text_faint)
                    .child(*family)
                    // The tick has its place whether it is shown or not, so that the family words line up.
                    .child(div().size(px(14.0)).flex().items_center().justify_center().when(*current, |tick| {
                        tick.child(svg().path(assets::CHECK).size(px(14.0)).text_color(theme.accent))
                    }))
                    .into_any_element(),
            ),
            _ => None,
        };
        // What it asks of the user, or the colour of its project, tints its icon.
        let hue: Option<Hsla> = if line.urgent { Some(theme.waiting) } else { line.tint };
        let palette = self.palette.clone();
        let content = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(match line.swatch {
                Some(swatch) => swatch.tile(theme),
                None => div()
                    .size(px(28.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .bg(hue.map_or(theme.chip, |hue| hue.opacity(0.16)))
                    .child(
                        svg()
                            .path(line.icon)
                            .size(px(15.0))
                            .flex_none()
                            .text_color(hue.unwrap_or(if line.agent { theme.accent } else { theme.text_dim })),
                    ),
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .overflow_hidden()
                    .child(
                        div()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .when_some(self.mono.clone(), |title, mono| title.font_family(mono).text_size(px(13.0)))
                            .when(self.mono.is_none(), |title| title.text_size(px(14.0)).font_weight(gpui_kit::FontWeight::MEDIUM))
                            .text_color(theme.text)
                            .child(StyledText::new(line.title.clone()).with_highlights(highlights)),
                    )
                    .when_some(line.detail.clone(), |column, detail| {
                        column.child(
                            div()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_size(px(11.5))
                                .text_color(theme.text_faint)
                                .child(detail),
                        )
                    }),
            )
            .when_some(trailing, |row, trailing| row.child(div().flex_none().child(trailing)));
        Some(
            ListItem::new(("palette-row", row))
                .h(px(ROW_HEIGHT))
                .mx(px(8.0))
                .px(px(10.0))
                .py(px(0.0))
                .rounded(px(11.0))
                .cursor_pointer()
                // Pointing at a row chooses it, as the keys do.
                .on_mouse_enter(move |_, _, cx| {
                    palette
                        .update(cx, |palette, cx| {
                            if palette.selected != row {
                                palette.selected = row;
                                palette.moved(cx);
                                cx.notify();
                            }
                        })
                        .ok();
                })
                .child(content),
        )
    }

    fn set_selected_index(&mut self, ix: Option<IndexPath>, _: &mut Window, _: &mut Context<ListState<Self>>) {
        if let Some(ix) = ix {
            self.selected = ix.row;
        }
    }

    /// A row was clicked: it is run, the second way when the second key was down.
    fn confirm(&mut self, secondary: bool, _: &mut Window, cx: &mut Context<ListState<Self>>) {
        let row = self.selected;
        self.palette.update(cx, |palette, cx| palette.run(row, secondary, false, cx)).ok();
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let viewport = window.viewport_size();
        let shown = self.hits.len().min(ROWS);
        // The list of the library is given the rows when they are not the ones it has, and told which is chosen.
        if std::mem::take(&mut self.remake) {
            let lines = self.lines();
            self.list.update(cx, |list, cx| {
                list.delegate_mut().lines = lines;
                cx.notify();
            });
        }
        let (selected, any) = (self.selected, !self.hits.is_empty());
        self.list.update(cx, |list, cx| {
            let rows = list.delegate_mut();
            rows.theme = theme;
            rows.selected = selected;
            if any && list.selected_index().map(|ix| ix.row) != Some(selected) {
                list.set_selected_index(Some(IndexPath::new(selected)), window, cx);
            }
        });
        if std::mem::take(&mut self.reveal) && any {
            self.list.update(cx, |list, cx| list.scroll_to_item(IndexPath::new(selected), ScrollStrategy::Nearest, window, cx));
        }
        let empty = self.hits.is_empty();
        // Why there is nothing: no commands at all, or none like the query.
        let nothing = match (&self.past, &self.note) {
            (Some(past), _) if self.entries.is_empty() => past.nothing.clone(),
            (None, Some(note)) if self.entries.is_empty() => note.clone(),
            _ => "Nothing matches".to_string(),
        };
        let past = self.past.is_some();
        let themes = self.themes.is_some();
        let list = div()
            .id("palette-list")
            .h(px(shown as f32 * ROW_HEIGHT + 12.0))
            .child(List::new(&self.list).py(px(6.0)));

        div()
            .id("palette")
            .key_context("Palette")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px((f32::from(viewport.height) * 0.14).max(56.0)))
            .bg(theme.scrim)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.emit(PaletteEvent::Dismiss)),
            )
            .child(widgets::arrive(
                div()
                    .w(px(640.0))
                    .max_w(gpui_kit::relative(0.94))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(px(18.0))
                    .bg(theme.overlay)
                    .border_1()
                    .border_color(theme.overlay_border)
                    .shadow(vec![BoxShadow {
                        color: gpui_kit::black().opacity(0.28),
                        offset: point(px(0.0), px(18.0)),
                        blur_radius: px(48.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    // A click inside is not a click on the scrim.
                    .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                        cx.stop_propagation()
                    })
                    .child(
                        div()
                            .h(px(56.0))
                            .px(px(18.0))
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                svg()
                                    .path(assets::SEARCH)
                                    .size(px(18.0))
                                    .flex_none()
                                    .text_color(theme.text_faint),
                            )
                            .when(themes, |row| {
                                row.child(
                                    div()
                                        .h(px(24.0))
                                        .px(px(9.0))
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .rounded(px(7.0))
                                        .bg(theme.chip)
                                        .text_size(px(12.5))
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(theme.text)
                                        .child("Theme"),
                                )
                            })
                            .child(div().flex_1().min_w_0().child(self.field.clone())),
                    )
                    .child(div().h(px(1.0)).bg(theme.overlay_border))
                    .when(!empty, |card| card.child(list))
                    .when(empty, |card| {
                        card.child(
                            div()
                                .min_h(px(86.0))
                                .px(px(24.0))
                                .py(px(14.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_center()
                                .text_size(px(13.0))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(nothing)),
                        )
                    })
                    .child(div().h(px(1.0)).bg(theme.overlay_border))
                    .child(
                        div()
                            .h(px(34.0))
                            .px(px(16.0))
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .text_size(px(11.5))
                            .text_color(theme.text_faint)
                            .child(hint("↑↓", "select", theme))
                            .child(hint("↵", if themes { "keep" } else if past { "on the line" } else { "run" }, theme))
                            .when(past, |hints| hints.child(hint("⌘↵", "run", theme)))
                            .child(hint("esc", if themes { "put it back" } else { "close" }, theme))
                            .child(div().flex_1())
                            .child(SharedString::from(match self.hits.len() {
                                1 => "1 result".to_string(),
                                count => format!("{count} results"),
                            })),
                    ),
                "palette-card",
            ))
    }
}

fn hint(keys: &'static str, what: &'static str, theme: Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(keycap(keys, theme))
        .child(what)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Appearance;

    fn positions(query: &str, text: &str) -> Option<Vec<usize>> {
        fuzzy(query, text).map(|(_, positions)| positions)
    }

    fn scheme_titles(entries: &[Entry], query: &str) -> Vec<String> {
        rank(entries, query).iter().map(|hit| entries[hit.entry].title.clone()).collect()
    }

    #[test]
    fn the_picker_lists_the_schemes_in_the_order_of_the_catalog() {
        let entries: Vec<Entry> = schemes::all().iter().map(Entry::scheme).collect();
        let catalog: Vec<String> = schemes::all().iter().map(|scheme| scheme.name.to_string()).collect();
        assert_eq!(scheme_titles(&entries, ""), catalog);
        assert_eq!(&catalog[..2], ["Cursio Dark", "Cursio Light"]);
        assert_eq!(entries[0].choice, Choice::Scheme("dark"));
    }

    #[test]
    fn typing_narrows_the_schemes_by_name_and_by_family() {
        let entries: Vec<Entry> = schemes::all().iter().map(Entry::scheme).collect();
        assert_eq!(scheme_titles(&entries, "nord").first().map(String::as_str), Some("Nord"));
        assert_eq!(scheme_titles(&entries, "tokyo").first().map(String::as_str), Some("Tokyo Night"));
        assert_eq!(scheme_titles(&entries, "gruv").len(), 2);
        assert!(scheme_titles(&entries, "zzzz").is_empty());
        // The family is a word to look by: the light ones come first for "light", whatever their names.
        let light = scheme_titles(&entries, "light");
        let families: Vec<Appearance> = light
            .iter()
            .map(|title| schemes::all().iter().find(|scheme| scheme.name == title).unwrap().family)
            .collect();
        let lights = schemes::all().iter().filter(|scheme| scheme.family == Appearance::Light).count();
        assert!(families.len() >= lights && families[..lights].iter().all(|family| *family == Appearance::Light), "{light:?}");
    }

    #[test]
    fn the_commands_of_the_looks_are_there_to_be_found() {
        assert!(Command::ALL.contains(&Command::ChangeTheme) && Command::ALL.contains(&Command::ToggleGlass));
        assert_eq!(Command::ChangeTheme.title(), "Change Theme...");
        assert_eq!(Command::ToggleGlass.title(), "Toggle Translucent Window");
        for word in ["theme", "colour", "color", "scheme", "dark", "light"] {
            assert!(Command::ChangeTheme.keywords().split(' ').any(|keyword| keyword == word), "{word}");
        }
        let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
        let first = |query: &str| scheme_titles(&entries, query).into_iter().next();
        assert_eq!(first("change theme").as_deref(), Some("Change Theme..."));
        // The title is what is typed, so it comes before the command that has "theme" among its other words.
        assert_eq!(first("theme").as_deref(), Some("Change Theme..."));
        assert_eq!(first("scheme").as_deref(), Some("Change Theme..."));
        assert_eq!(first("translucent").as_deref(), Some("Toggle Translucent Window"));
        assert_eq!(first("blur").as_deref(), Some("Toggle Translucent Window"));
    }

    #[test]
    fn letters_must_come_in_order() {
        assert!(fuzzy("ntb", "New Tab").is_some());
        assert!(fuzzy("tbn", "New Tab").is_none());
        assert!(fuzzy("xyz", "New Tab").is_none());
        assert!(fuzzy("", "anything").is_some());
        assert!(fuzzy("  ", "anything").is_some());
    }

    #[test]
    fn case_does_not_matter_and_spaces_are_free() {
        assert_eq!(positions("SPLIT R", "Split Right"), Some(vec![0, 1, 2, 3, 4, 6]));
        assert_eq!(positions("клод", "Клод Код"), Some(vec![0, 1, 2, 3]));
    }

    #[test]
    fn word_starts_beat_scattered_letters() {
        // "nt" is the start of both words of "New Tab", and two letters
        // scattered through "Next Tab Right" are worse.
        let (tight, at) = fuzzy("nt", "New Tab").unwrap();
        assert_eq!(at, vec![0, 4]);
        let (loose, _) = fuzzy("nt", "Equalize Panes Not").unwrap();
        assert!(tight > loose);
    }

    #[test]
    fn a_better_alignment_is_found_after_a_worse_first_one() {
        // The first "s" of "Close Pane Side" is inside a word; the best
        // match for "sid" is the word "Side".
        let at = positions("sid", "Close Side").unwrap();
        assert_eq!(at, vec![6, 7, 8]);
    }

    fn entries() -> Vec<Entry> {
        vec![
            Entry::agent(&Agent {
                twin: None,
                name: "Claude Code".into(),
                command: "claude".into(),
                listed: false,
            }),
            Entry::command(Command::NewTab),
            Entry::command(Command::SplitRight),
            Entry::command(Command::ToggleAppearance),
            Entry::tab(0, "cursio", Some("my-project")),
            Entry::command(Command::SplitDown),
        ]
    }

    #[test]
    fn nothing_typed_lists_everything_in_order() {
        let hits = rank(&entries(), "");
        assert_eq!(hits.iter().map(|hit| hit.entry).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn typing_narrows_and_ranks() {
        let all = entries();
        let hits = rank(&all, "spl");
        assert_eq!(hits.len(), 2);
        assert_eq!(all[hits[0].entry].title, "Split Right");
        assert_eq!(hits[0].matched, vec![0, 1, 2]);

        // Words that only the keywords have still find the command.
        let hits = rank(&all, "dark");
        assert_eq!(all[hits[0].entry].title, "Switch Light or Dark");

        // A name beats a mention in the keywords.
        let hits = rank(&all, "claude");
        assert_eq!(all[hits[0].entry].title, "Claude Code");
        assert!(rank(&all, "zzz").is_empty());

        // Two letters do not find a command through a word they are only
        // scattered across.
        let hits = rank(&all, "kp");
        assert!(hits.is_empty(), "{hits:?}");
        assert_eq!(rank(&all, "mode").len(), 1);

        // Letters strewn across a title do not outrank a word that starts
        // with the query: "go" is for the tabs, not for "Switch Light or Dark".
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query)
                .iter()
                .map(|hit| all[hit.entry].title.clone())
                .collect()
        };
        let found = titles("go");
        let tab = found.iter().position(|title| title == "cursio").unwrap();
        let scattered = found.iter().position(|title| title == "Switch Light or Dark");
        assert!(scattered.is_none_or(|scattered| tab < scattered), "{found:?}");
        // Whereas the first letters of the words are as good as a prefix.
        assert_eq!(titles("sd").first().map(String::as_str), Some("Split Down"));
    }

    #[test]
    fn a_rig_is_found_by_its_name_or_by_what_it_is() {
        let mut all = entries();
        all.push(Entry::rig("review", 2, false));
        all.push(Entry::rig("review", 2, true));
        all.push(Entry::rig("solo", 1, false));
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query).iter().map(|hit| all[hit.entry].title.clone()).collect()
        };
        assert_eq!(titles("rig rev"), ["Start rig review", "Stop rig review"]);
        assert_eq!(titles("stop rig"), ["Stop rig review"]);
        assert!(titles("orchestra").contains(&"Start rig solo".to_string()));
        assert_eq!(all[all.len() - 1].detail.as_deref(), Some("1 agent"));
        assert_eq!(all[all.len() - 3].detail.as_deref(), Some("2 agents"));
        assert_eq!(
            all[all.len() - 2].choice,
            Choice::Rig { name: "review".into(), down: true }
        );
    }

    #[test]
    fn setting_up_is_found_by_what_it_is_for() {
        let mut all = entries();
        all.extend(Setup::ALL.iter().map(|setup| Entry::setup(*setup)));
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query).iter().map(|hit| all[hit.entry].title.clone()).collect()
        };
        assert_eq!(titles("hooks"), ["Install Agent Hooks", "Remove Agent Hooks"]);
        assert_eq!(titles("doctor"), ["Check Setup"]);
        assert_eq!(titles("uninstall"), ["Remove Agent Hooks"]);
        let first = titles("onboarding");
        assert!(first.contains(&"Check Setup".to_string()) && first.contains(&"Install Agent Hooks".to_string()), "{first:?}");
        assert!(!first.contains(&"Remove Agent Hooks".to_string()), "{first:?}");
        // Each is a command of Cursio's own, found by the program that runs.
        for setup in Setup::ALL {
            assert!(setup.command().starts_with("\"$CURSIO_BIN\" "), "{setup:?}");
        }
        assert_eq!(Setup::Doctor.command(), "\"$CURSIO_BIN\" doctor --machines");
    }

    #[test]
    fn a_project_is_found_by_its_name_and_by_where_it_is_and_is_said_where_and_on_which_branch() {
        let home = Path::new("/Users/me");
        let mut all = entries();
        all.push(Entry::project(Path::new("/Users/me/code/dockyard"), Some("main"), Some(home), false));
        all.push(Entry::project(Path::new("/Users/me/work/billing-api"), Some("feature/x"), Some(home), true));
        all.push(Entry::project(Path::new("/opt/tools"), None, Some(home), false));
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query).iter().map(|hit| all[hit.entry].title.clone()).collect()
        };
        // By name, with a few of its letters.
        assert_eq!(titles("billing")[0], "billing-api");
        assert_eq!(titles("bapi")[0], "billing-api");
        // By the folder it is in (letters strewn over a title may come after it, not before).
        assert_eq!(titles("work")[0], "billing-api");
        assert!(titles("code").contains(&"dockyard".to_string()));
        // By what it is.
        assert!(titles("repo").contains(&"tools".to_string()));
        // Said where it is, which branch, and that it is open.
        let said = |name: &str| all.iter().find(|entry| entry.title == name).and_then(|entry| entry.detail.clone());
        assert_eq!(said("dockyard").as_deref(), Some("~/code/dockyard \u{b7} main"));
        assert_eq!(said("billing-api").as_deref(), Some("~/work/billing-api \u{b7} feature/x \u{b7} open in a tab"));
        assert_eq!(said("tools").as_deref(), Some("/opt/tools"));
        assert_eq!(
            all.iter().find(|entry| entry.title == "tools").map(|entry| entry.choice.clone()),
            Some(Choice::Project(PathBuf::from("/opt/tools")))
        );
        // The command that lists them is found by its name, and has its key.
        let all: Vec<Entry> = Command::ALL.iter().map(|command| Entry::command(*command)).collect();
        let found: Vec<String> = rank(&all, "project").iter().map(|hit| all[hit.entry].title.clone()).collect();
        assert_eq!(found.first().map(String::as_str), Some("Go to a Project"));
        assert_eq!(Command::Projects.shortcut(), Some("\u{2318}O"));
    }

    #[test]
    fn commands_that_were_run_are_found_by_a_few_of_their_letters() {
        let ran = [
            "docker compose up -d",
            "git commit -m \"first\"",
            "git status",
            "cargo build --release",
            "ssh macmini",
        ];
        let all: Vec<Entry> = ran.iter().map(|command| Entry::history(command)).collect();
        let titles = |query: &str| -> Vec<String> {
            rank(&all, query).iter().map(|hit| all[hit.entry].title.clone()).collect()
        };
        // Nothing typed: the order they were given in, which is newest first.
        assert_eq!(titles(""), ran);
        // The first letters of the words, or the words as they are.
        assert_eq!(titles("gs")[0], "git status");
        assert_eq!(titles("git st")[0], "git status");
        assert_eq!(titles("cbr")[0], "cargo build --release");
        assert_eq!(titles("mac"), ["ssh macmini"]);
        // Only the title is looked in: there is nothing else to say about one.
        assert!(titles("history").is_empty());
        assert!(titles("zzz").is_empty());
        // Each is put back as it was typed.
        assert_eq!(all[1].choice, Choice::History("git commit -m \"first\"".to_string()));
    }

    #[test]
    fn the_command_history_is_a_command_with_a_key() {
        assert!(Command::ALL.contains(&Command::History));
        assert_eq!(Command::History.shortcut(), Some("⌘R"));
        let mut keys: Vec<&str> = Command::ALL.iter().filter_map(|command| command.shortcut()).collect();
        let count = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), count, "two commands on one key");
    }

    #[test]
    fn matched_letters_become_byte_ranges() {
        assert_eq!(highlight_ranges("Split", &[0, 1, 3]), vec![0..2, 3..4]);
        // Two bytes per letter.
        assert_eq!(highlight_ranges("привет", &[0, 1, 5]), vec![0..4, 10..12]);
        assert!(highlight_ranges("ab", &[7]).is_empty());
    }
}
