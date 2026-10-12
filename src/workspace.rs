//! The window's content: a bar of tabs along the top and, under it, the
//! panes of the current tab as cards on the glass.

mod card;

use crate::actions::*;
use crate::agent_sense::{self, Seen, Sense};
use crate::agents::{self, Agent, Form};
use crate::ask;
use crate::assets;
use crate::chat_ui::{ChatEvent, ChatView};
use crate::config::{Config, RailShow, RailSide, State, SummonStyle, TabState, ThemeChoice, WindowState};
use crate::config_edit::{self, Change, Pick};
use crate::far::{self, Far, Question};
use crate::field::{Field, FieldEvent};
use crate::files;
use crate::files_list;
use crate::history;
use crate::layout::{self, Axis, Direction, Divider, Layout, Node, PaneId, Rect};
use crate::machines::{self, Machines};
use crate::mark::{self, Mark};
use crate::menu::Press;
use crate::notify::{self, Kind, Note};
use crate::palette::{Choice, Command, Entry, Palette, PaletteEvent, Setup};
use crate::probe;
use crate::procinfo::is_shell;
use crate::projects::{self, Found, Recents};
use crate::rail;
use crate::rigs;
use crate::session::{News, Session};
use crate::tabs::{self, DraggedTab, TabGhost};
use crate::terminal::{Terminal, TerminalEvent};
use crate::theme::{Appearance, Theme};
use crate::view::{TerminalView, TerminalViewEvent};
use crate::widgets;
use crate::wire::{AgentState, PaneInfo, Request};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::tab::{Tab as ViewTab, TabBar};
use gpui_kit::component::tree::{TreeEvent, TreeItem, TreeState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AppContext as _, BoxShadow, ClickEvent, ClipboardItem, Context, DismissEvent, ElementId,
    Entity, EventEmitter, FocusHandle, Focusable as _, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Render, ScrollHandle, ScrollStrategy, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div,
    canvas, point, px, svg,
};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Height of the bar with the tabs; the traffic lights sit in its left end.
pub(crate) const BAR_HEIGHT: f32 = 46.0;
/// Space between the window edge and the panes.
const INSET: f32 = 12.0;
/// Space between neighbouring panes; a divider lives in it.
const GAP: f32 = 8.0;
const HEADER_HEIGHT: f32 = 30.0;
/// How wide the files beside the panes are, until they are taken by the edge.
const FILES_WIDTH: f32 = 244.0;
/// The least they are made, and the most, of the width of the window.
const FILES_LEAST: f32 = 180.0;
const FILES_MOST: f32 = 0.5;
/// How often the folders that are open are read again, for changes.
const FILES_EVERY: Duration = Duration::from_secs(2);
/// How often what has not come yet from another computer is looked for, until it has.
const FILES_QUICKLY: Duration = Duration::from_millis(150);
/// How often git is asked what has changed in the project that is shown (and
/// not before three times as long as the last asking took).
const CHANGES_EVERY: Duration = Duration::from_secs(4);
/// How many files the search of the files lists.
const FOUND_MOST: usize = 200;
/// How often the folders of the panes are looked at for the project they are in.
const PROJECTS_EVERY: Duration = Duration::from_millis(1500);
/// How long what was found in the folders that projects are looked for in is taken to be so.
const SCANNED_EVERY: Duration = Duration::from_secs(60);
/// How long the files that the search looks through are taken to be what the
/// project has, before they are read again.
const INDEX_FRESH: Duration = Duration::from_secs(10);
pub(crate) const CARD_RADIUS: f32 = 14.0;
/// Where the bar's content starts, clear of the traffic lights.
pub(crate) const BAR_LEFT: f32 = 88.0;
const FONT_STEP: f32 = 1.0;
const FONT_MIN: f32 = 9.0;
const FONT_MAX: f32 = 32.0;

/// A few words in the corner of a pane, for a moment: that something was
/// copied, that an agent is followed, that something could not be done.
struct PaneNote {
    /// Which note it is (each is its own animation).
    id: u64,
    text: String,
    /// It says that something went wrong.
    bad: bool,
    /// How long it stays.
    lasts: Duration,
}

/// The small note in the corner of a pane. It stays for a moment and fades;
/// for someone who asked for less motion it stays, and goes.
fn pane_note(note: &PaneNote, theme: Theme, still: bool) -> impl IntoElement {
    let (copy, said, bad, lasts) = (note.id, note.text.clone(), note.bad, note.lasts);
    let note = div()
        .absolute()
        .right(px(18.0))
        .bottom(px(12.0))
        .h(px(24.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .rounded_full()
        .bg(theme.overlay)
        .border_1()
        .border_color(theme.overlay_border)
        .max_w(px(640.0))
        .text_size(px(11.5))
        .text_color(theme.text_dim)
        .child(if bad {
            glyph(assets::ALERT, 12.0, theme.danger)
        } else {
            glyph(assets::CHECK, 12.0, theme.accent)
        })
        .child(div().min_w_0().truncate().child(SharedString::from(said)));
    if still {
        note.into_any_element()
    } else {
        note.with_animation(
            ("note", copy),
            Animation::new(lasts).with_easing(|delta| if delta < 0.7 { 1.0 } else { 1.0 - (delta - 0.7) / 0.3 }),
            |note, delta| note.opacity(delta.clamp(0.0, 1.0)),
        )
        .into_any_element()
    }
}

/// What it takes to put the agent of a pane in its other form.
struct Switch {
    product: crate::sessions::Product,
    /// The form it is in.
    from: Form,
    /// The session it is in, when it has said: what it is gone back to by. Without one, the other form starts anew.
    session: Option<String>,
    /// A turn is going on, or a question waits: to switch is to break it off.
    working: bool,
    cwd: Option<PathBuf>,
}

/// How long a second click, which says that a turn may be broken off, is waited for.
const SWITCH_CONFIRM: Duration = Duration::from_secs(6);

struct Pane {
    view: Entity<TerminalView>,
    /// The conversation, when the program in the pane tells one (`cursio acp`): it shows in the place of
    /// the screen, which is one click away.
    chat: Option<Entity<ChatView>>,
    /// Whether it is the conversation that is shown, when there is one.
    chat_shown: bool,
    terminal: Entity<Terminal>,
    started: Instant,
    /// A bell rang while nobody was looking: an agent finished, a build broke.
    attention: bool,
    /// The bell rang while it was in view: which flash it is showing, and
    /// until the time it fades.
    flash: Option<u64>,
    /// What the pane says for a moment: what the mouse or ⌘C just copied,
    /// that an agent is followed.
    note: Option<PaneNote>,
    /// What the pane has looked like, to tell an agent that is not known by
    /// name.
    sense: Sense,
    /// Since when the pane has been in a tab that is not in front, if it is
    /// in one: after a while it lets go of most of its history.
    hidden_since: Option<Instant>,
    /// What the screen of an agent that says nothing shows of how it is.
    seen: Option<Seen>,
    /// What the user marked the pane with: a colour and a picture to tell
    /// its agent by.
    mark: Mark,
    /// The project the folder of the pane is in, and its branch, as they were
    /// last looked at.
    project: Option<Found>,
    _subscriptions: Vec<Subscription>,
}

impl Pane {
    /// Whether what is shown is the conversation, and not the screen.
    fn shows_chat(&self) -> bool {
        self.chat_shown && self.chat.is_some()
    }

    /// Where the keyboard is when it is in this pane: in the field of the conversation, or on the screen.
    fn focus_handle(&self, cx: &gpui_kit::App) -> FocusHandle {
        match &self.chat {
            Some(chat) if self.chat_shown => chat.read(cx).focus.clone(),
            _ => self.view.read(cx).focus.clone(),
        }
    }
}

/// The colour of the disc of a pane that has no agent in it and was not marked.
const SHELL_GREY: u32 = 0x8b92a1;

/// The disc a tab shows for one of its panes.
struct Badge {
    pane: PaneId,
    face: widgets::Face,
    tint: u32,
    look: rail::Look,
    /// What it is and how it is, in a line, for the tooltip.
    said: String,
}

/// The menu to mark a pane with, open under the bar.
struct MarkMenu {
    pane: PaneId,
    /// Where it was asked for, across the window.
    at: f32,
}

struct Tab {
    id: u64,
    root: Node,
    focused: PaneId,
    /// The name the user gave it; without one it shows what runs in it.
    name: Option<String>,
    /// The project the user pinned it to: it stays among that project's tabs, whatever its shell does.
    pinned: Option<PathBuf>,
}

/// A tab's name being typed, in the place of the name.
struct Renaming {
    tab: u64,
    field: Entity<Field>,
}

/// How long an agent that said it was at work may print nothing before it is
/// taken to have been stopped, which it does not report.
const STALE_WORK: Duration = Duration::from_secs(30);

/// How long what the folder of an agent says of Cursio is taken to be so,
/// before it is read again.
const STANDING_EVERY: Duration = Duration::from_secs(4);

/// The same, for another computer, which is asked over ssh.
const STANDING_THERE_EVERY: Duration = Duration::from_secs(20);

/// How long the pane flashes when the bell rings.
const FLASH: Duration = Duration::from_millis(320);

/// How long a pane says that something was copied, or done.
const NOTED: Duration = Duration::from_millis(1100);
/// A copy of this many characters or more is told to be one that can be asked about,
/// the first few times in a run of Cursio.
const ASK_HINT_FROM: usize = 24;
const ASK_HINTS: u8 = 4;

/// How long a word about the whole window stays, and one about a trouble.
const SETTLED: Duration = Duration::from_millis(2600);
const TROUBLED: Duration = Duration::from_secs(7);

/// How long the terminals of a tab are in the background before they let go
/// of most of their history (the server has it, and gives it back).
const LIGHT_AFTER: Duration = Duration::from_secs(45);

/// The same, for a test, which cannot wait that long.
fn light_after() -> Duration {
    std::env::var("CURSIO_LIGHT_AFTER_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(LIGHT_AFTER)
}

/// How long a program has to have run before it is looked at for being an
/// agent: a command that is over in a moment is not one.
const SENSE_AFTER: Duration = Duration::from_secs(5);

/// How long after words are typed into an agent that Return follows.
const REPLY_DELAY: Duration = Duration::from_millis(160);

/// How long between the keys that answer a menu.
const KEY_DELAY: Duration = Duration::from_millis(70);

/// A divider being dragged.
struct Drag {
    path: Vec<bool>,
    axis: Axis,
    parent: Rect,
}

/// What the window needs to hear from a workspace.
pub enum WorkspaceEvent {
    /// The last tab was closed: there is nothing left to show.
    Emptied,
    /// The user picked light or dark; every machine follows.
    Appearance(Appearance),
    /// The user zoomed; every machine follows.
    FontSize(f32),
    /// A machine was picked in the palette.
    OpenMachine(String),
    /// The window is to go away, and the programs stay.
    Quit,
    /// The window is to go away, and the programs end.
    QuitAndEnd,
    /// Something happened that the user would want to hear of while the
    /// window is away.
    Notify(Note),
    /// Something to say that is about no pane: a rig that would not start.
    Tell(String),
    /// The rail's card is asked for, as the inbox key asks for it.
    Inbox,
    /// A frame is to be drawn over the screen, as its key asks for it.
    PointAtScreen,
    /// The config file was changed from here: every machine takes it up.
    ConfigChanged,
    /// The settings are asked for, from the palette or the menu.
    Settings,
    /// The welcome is asked for, from the palette or the menu.
    Welcome,
    /// A choice about the rail was made in the menu of the bar.
    RailPick(Pick),
    /// The rail is to go back to the middle of its edge.
    RailMiddle,
    /// The settings are to be opened at the other computers.
    AddComputer,
    /// The settings are to be opened at the tools that agents are given.
    Tools,
}

impl EventEmitter<WorkspaceEvent> for Workspace {}

/// What the rail's menu in the bar shows, as the window says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailInfo {
    pub show: RailShow,
    pub side: RailSide,
    /// It was taken from the middle of its edge.
    pub moved: bool,
}

impl Default for RailInfo {
    fn default() -> Self {
        RailInfo { show: RailShow::Auto, side: RailSide::Right, moved: false }
    }
}

/// What the window keeps about itself, saved with this Mac's layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    /// The machines that are open, besides this one.
    pub machines: Vec<String>,
    /// The machine that was in front.
    pub machine: Option<String>,
    pub style: Option<SummonStyle>,
    /// Whether the window comes over full-screen apps, when chosen.
    pub fullscreen: Option<bool>,
    /// The edge the rail is on, when it was moved from the one the config says.
    pub rail_side: Option<crate::config::RailSide>,
    /// How far down the edge the rail is, when it was taken along it.
    pub rail_at: Option<f64>,
}

/// The projects the panes are in, and the latest of those that were worked in.
#[derive(Default)]
struct Projects {
    recents: Recents,
    /// The folder of the pane in front, as it was last looked at.
    front: Option<PathBuf>,
    /// When the folders of the panes were last looked at; nothing when they
    /// are to be looked at now.
    at: Option<Instant>,
    reading: Option<Task<()>>,
    /// Looks at the folders every little while, so that a branch that was
    /// changed is seen in a window that nothing else is drawing.
    watch: Option<Task<()>>,
    /// Where home is on the other computer, as it said, for what is shown of
    /// the folders (`~/code/app`).
    far_home: Option<PathBuf>,
    /// The projects in the folders that the config names, as they were last
    /// looked for, and when; the look is taken out of the way of the window.
    scanned: Vec<PathBuf>,
    scanned_at: Option<Instant>,
    scanning: Option<Task<()>>,
}

/// The files of the project beside the panes, when they are shown.
#[derive(Default)]
struct FilesPanel {
    open: bool,
    /// The folder of the pane it follows, as it was last looked at.
    following: Option<PathBuf>,
    tree: Option<files::Tree>,
    /// The tree of the library that draws the rows of it, made when the files are first shown; what its rows were
    /// last made of (a summary), the folder of the pane at the time, how many there were, and what git marks them with.
    list: Option<Entity<TreeState>>,
    list_made: u64,
    list_here: Option<PathBuf>,
    list_rows: usize,
    looks: files_list::Looks,
    /// Reads the open folders again now and then, for as long as they are shown.
    watch: Option<Task<()>>,
    /// How wide it is, once it was taken by its edge.
    width: Option<f32>,
    /// Its edge is being dragged.
    resizing: bool,
    /// Where a file is looked for by a few letters of its name. It is made
    /// when it is first wanted.
    search: Option<Entity<Field>>,
    /// What the search looks through: the files of the project as they were
    /// last read, and the reading that is on its way.
    index: Option<FilesIndex>,
    reading: Option<Task<()>>,
    /// What goes with what was typed, as places in the index, the best first,
    /// and which of them the keys are on.
    found: Vec<usize>,
    pick: usize,
    results: ScrollHandle,
    /// On another computer: the project of the folder of the pane is being asked of it.
    finding: Option<Task<()>>,
    /// On another computer: the folders that are open are being asked of it.
    reading_far: Option<Task<()>>,
    /// On another computer: why it could not be asked, in words.
    trouble: Option<String>,
    /// What git is asked of what has changed in the project, when it was last
    /// asked, and how long that took.
    changing: Option<Task<()>>,
    changes_at: Option<Instant>,
    changes_took: Duration,
    /// Only the files that have changed are listed.
    changed_only: bool,
    /// What else the card shows: the sessions and the changes.
    card: card::Card,
}

/// The files of a project, by their paths from its root.
struct FilesIndex {
    root: PathBuf,
    files: Arc<Vec<String>>,
    at: Instant,
}

/// The menu of a file or a folder of the files, open where it was asked for.
struct FilesMenu {
    /// Where, across the window and down it.
    at: (f32, f32),
    /// The menu itself, the library's: it has the keys, and says when it is let go.
    popup: Entity<PopupMenu>,
    _let_go: Subscription,
}

/// The menu of a pane, open where the right button was pressed in it.
struct PaneMenu {
    pane: PaneId,
    /// Where, across the window and down it.
    at: (f32, f32),
    /// Something is selected in it.
    selected: bool,
    /// Which agent would be asked about the selection.
    ask: Who,
    /// The menu itself, the library's: it has the keys, and says when it is let go.
    popup: Entity<PopupMenu>,
    _let_go: Subscription,
}

/// What the menu of a pane does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaneDo {
    Copy,
    Paste,
    /// What is selected is put on the line of the agent that is in front, or the only one there is.
    Ask,
    /// The same, to an agent that is picked from a list of them.
    AskWhich,
    SelectAll,
    Clear,
}

/// An agent that something can be put on the line of: where it is, and how it looks.
#[derive(Clone)]
struct Recipient {
    pane: PaneId,
    name: String,
    /// The name of the tab, or the folder it is in.
    place: Option<String>,
    tint: u32,
    face: widgets::Face,
    look: rail::Look,
}

/// Which agent something goes to when it is sent to "the agent", from where
/// the keyboard is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Who {
    /// The pane the keyboard is in is an agent: it goes there.
    Here(String),
    /// The keyboard is in a pane that is not one, and there is one agent.
    One(String),
    /// And there are several: they are listed, and one is picked.
    Many,
    /// There is none.
    Nobody,
}

/// What is sent to an agent that is picked.
#[derive(Clone, Debug)]
enum Send {
    /// What was selected, made ready to be asked about (`ask::for_agent`).
    Ask(String),
    /// A file or a folder: its name, as that agent takes names.
    Mention(PathBuf),
    /// A piece of a change that is looked at.
    Hunk(String),
    /// The comments written on the lines of the changes, as one message.
    Review(String),
    /// Where the picture of a part of the screen was put.
    Picture(String),
}

impl Send {
    /// What the list of agents asks.
    fn question(&self) -> &'static str {
        match self {
            Send::Ask(_) => "Ask which agent?",
            Send::Mention(_) => "Put the name in which agent's prompt?",
            Send::Hunk(_) | Send::Review(_) => "Send to which agent?",
            Send::Picture(_) => "Show the picture to which agent?",
        }
    }

    /// What is said where it was put.
    fn said(&self) -> &'static str {
        match self {
            Send::Ask(_) => "Put on the line: add your question, and send it",
            Send::Mention(_) => "Name put on the line",
            Send::Hunk(_) => "Put on the line: add to it, and send it",
            Send::Review(_) => "Comments put on the line: add to them, and send",
            Send::Picture(_) => "Picture put on the line: say what about it",
        }
    }
}

/// Where the picture of a part of the screen was put.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// On the line of the agent of that name.
    Agent(String),
    /// A list of agents was opened, to pick one.
    Asking,
    /// On the line of the pane in front: there is no agent.
    Pane,
    /// There was no pane.
    Nowhere,
}

/// The list of agents that something is to be sent to one of.
struct AgentPick {
    send: Send,
    choices: Vec<Recipient>,
    /// Which is lit for the keyboard.
    cursor: usize,
    /// Where, across the window and down it.
    at: (f32, f32),
}

/// What the menu of a file does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilesDo {
    /// Its name goes on the line of the pane.
    Mention,
    /// Its name goes on the line of an agent that is not the pane in front: the only one, or one that is picked.
    MentionAgent,
    /// A tab in the folder.
    Tab,
    /// A tab that shows what changed in the file.
    Diff,
    Show,
    Open,
    /// With an editor: the name of the app.
    Edit(&'static str),
    CopyPath,
    CopyRelative,
}

pub struct Workspace {
    pub theme: Theme,
    tabs: Vec<Tab>,
    active: usize,
    panes: HashMap<PaneId, Pane>,
    next_tab: u64,
    session: Session,
    config: Config,
    default_font_size: f32,
    font_size: f32,
    /// The machine whose shells these are; `None` for this Mac.
    machine: Option<String>,
    machines: Entity<Machines>,
    /// What the computer that these shells are on tells of its disk: the files
    /// and projects of its panes, and what Tab offers there. None for this Mac.
    far: Option<Arc<Far>>,
    /// The commands that were run in the shells here, as they were last read:
    /// what the grey rest of a command is taken from.
    history: Arc<history::Cache>,
    /// Whether this is the machine in front of the window.
    in_front: bool,
    /// What the window keeps about itself.
    extras: Extras,
    /// How many panes here were last said to be asking for attention.
    reported_attention: usize,
    /// Where the current tab's panes were last put.
    layout: Layout,
    drag: Option<Drag>,
    tab_scroll: ScrollHandle,
    /// The projects whose tabs are folded into one chip in the strip (their root folders).
    folded: HashSet<PathBuf>,
    /// What the strip of tabs was last seen to be (its room, how many tabs,
    /// whether it is moved): its room depends on what is laid out in it, so a
    /// change is looked at once more, until what is laid out and the room agree.
    strip_seen: (f32, usize, bool),
    /// The strip was changed and has not been put on a whole tab yet.
    strip_settling: bool,
    /// The tab that was opened last: it arrives (fades in) rather than appears.
    arrived: Option<u64>,
    /// How wide the free space after the tabs was when last drawn: with the
    /// strip itself, the room the tabs have.
    spare: Rc<Cell<f32>>,
    files: FilesPanel,
    projects: Projects,
    files_menu: Option<FilesMenu>,
    /// Where the keyboard was put while that menu was open, to be taken out of it if the menu goes without being closed.
    files_menu_focus: Option<FocusHandle>,
    pane_menu: Option<PaneMenu>,
    pane_menu_focus: Option<FocusHandle>,
    /// The list of agents that something is to be sent to one of.
    pick: Option<AgentPick>,
    pick_focus: FocusHandle,
    /// How many times a copy told that it can be asked about.
    ask_hints: u8,
    /// Where the keyboard is while a change is looked at.
    peek_focus: FocusHandle,

    /// Whether the arrangement of the window is kept for next time.
    /// Whether the screen is what a pane shows when its program tells a conversation, as the user last chose.
    screen_first: bool,
    /// A pane whose agent is at work was asked to be switched to its other form: the second ask, in time, is
    /// what breaks the turn off.
    switching: Option<(PaneId, Instant)>,
    persist: bool,
    /// The user picked light or dark with the keyboard, and means it.
    appearance_chosen: bool,
    save_task: Option<Task<()>>,
    last_saved: String,
    /// Where the window is, to open it there next time.
    window_state: Option<WindowState>,

    renaming: Option<Renaming>,
    /// How many times a pane has flashed; each flash is its own animation.
    flashes: u64,
    /// The same for the notes of the panes.
    notes: u64,
    /// Programs the user said are no agents (until Cursio is opened again).
    not_agents: HashSet<String>,
    /// How the rail is, and whether its menu in the bar is open.
    rail_info: RailInfo,
    rail_menu: bool,
    mark_menu: Option<MarkMenu>,
    /// Where the keyboard is while the menu to mark a pane is open, so that Esc closes it.
    mark_focus: FocusHandle,
    /// How the agents that run here stand with Cursio, as their folders say:
    /// looked at now and then, and when it is when they were looked at.
    standings: HashMap<crate::welcome::Agent, (Instant, crate::welcome::Standing)>,
    /// The look at how they stand on another computer, while it is being taken.
    looking_there: Option<Task<()>>,
    /// Panes whose agent said it was at work, and then showed a question on its
    /// screen: to be told of to the user at the next look.
    asked: Vec<PaneId>,

    /// What the find bar looked for last, offered again when it is reopened.
    last_find: String,

    palette: Option<Entity<Palette>>,
    palette_events: Option<Subscription>,
    /// Every agent that could be offered, and which programs were found, so
    /// that the palette shows the ones that can actually be started.
    candidates: Vec<Agent>,
    found: HashSet<String>,
    scanned: bool,
    _scan: Option<Task<()>>,
    /// Looks for agents that have gone quiet.
    _quiet: Option<Task<()>>,
    /// Hears of panes that something else started, named, or closed.
    _news: Option<Task<()>>,
    /// Asks another computer for the commands that were run in its shell.
    remote_history: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

/// Where the commands that were run are: in the files of this Mac, or on the
/// computer that the shells of a window are on.
fn history_place(config: &Config, machine: Option<&str>) -> history::Place {
    match machine {
        None => history::Place::Here(config.terminal.history_file.clone()),
        Some(name) => match config.machines.iter().find(|known| known.name == name) {
            Some(known) => history::Place::There(known.clone()),
            None => history::Place::Nowhere,
        },
    }
}

/// What a machine of the config tells of its disk.
fn far_of(config: &Config, machine: Option<&str>) -> Option<Arc<Far>> {
    let name = machine?;
    config.machines.iter().find(|known| known.name == name).map(Far::new)
}

impl Workspace {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        appearance: Appearance,
        config: Config,
        session: Session,
        state: State,
        machine: Option<String>,
        machines: Entity<Machines>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let default_font_size = config.font.size.clamp(FONT_MIN, FONT_MAX);
        let font_size = if session.persistent() {
            state
                .font_size
                .map_or(default_font_size, |size| size.clamp(FONT_MIN, FONT_MAX))
        } else {
            default_font_size
        };
        let persist = session.persistent();
        let appearance_chosen = persist && state.appearance.is_some();
        let theme = Theme::new(appearance);
        session.set_palette(&theme.term);

        let mut subscriptions = Vec::new();
        // Whatever ends the program, the arrangement is written down first.
        subscriptions.push(cx.on_app_quit({
            move |this: &mut Workspace, cx: &mut Context<Workspace>| {
                this.save_now(cx);
                async {}
            }
        }));
        // The chips in the bar change when the machines do.
        subscriptions.push(cx.observe(&machines, |_, _, cx| cx.notify()));

        let candidates = agents::candidates(&config);
        let binaries: Vec<&str> = candidates.iter().flat_map(Agent::programs).collect();
        let found = agents::installed(&binaries, &agents::search_dirs());

        let extras = Extras {
            machines: state.machines.clone(),
            machine: state.machine.clone(),
            style: state.style,
            fullscreen: state.fullscreen,
            rail_side: state.rail_side,
            rail_at: state.rail_at,
        };
        let history = history::Cache::new(history_place(&config, machine.as_deref()));
        let far = far_of(&config, machine.as_deref());
        let mut workspace = Workspace {
            theme,
            tabs: Vec::new(),
            active: 0,
            panes: HashMap::new(),
            next_tab: 1,
            session,
            config,
            default_font_size,
            font_size,
            machine,
            machines,
            far,
            history,
            in_front: true,
            extras,
            reported_attention: 0,
            layout: Layout::default(),
            drag: None,
            tab_scroll: ScrollHandle::new(),
            folded: state.folded.iter().cloned().collect(),
            strip_seen: (0.0, 0, false),
            strip_settling: false,
            arrived: None,
            spare: Rc::default(),
            files: FilesPanel {
                open: state.files,
                width: state.files_width,
                card: card::Card::saved(state.files_view.as_deref(), state.session_names.clone()),
                ..FilesPanel::default()
            },
            projects: Projects { recents: Recents::new(&state.projects), ..Projects::default() },
            files_menu: None,
            files_menu_focus: None,
            pane_menu: None,
            pane_menu_focus: None,
            pick: None,
            pick_focus: cx.focus_handle(),
            ask_hints: 0,
            peek_focus: cx.focus_handle(),
            persist,
            screen_first: persist && state.screen_first,
            switching: None,
            appearance_chosen,
            save_task: None,
            last_saved: String::new(),
            window_state: state.window,
            renaming: None,
            flashes: 0,
            notes: 0,
            not_agents: HashSet::new(),
            rail_info: RailInfo::default(),
            rail_menu: false,
            mark_menu: None,
            mark_focus: cx.focus_handle(),
            standings: HashMap::new(),
            looking_there: None,
            asked: Vec::new(),
            last_find: String::new(),
            palette: None,
            palette_events: None,
            candidates,
            found,
            scanned: false,
            _scan: None,
            _quiet: None,
            _news: None,
            remote_history: None,
            _subscriptions: subscriptions,
        };
        workspace.restore(&state, window, cx);
        workspace.start_listening(window, cx);
        workspace
    }

    /// Puts the window back as it was: the panes the server kept, in the
    /// arrangement that was saved. When the server is new (the machine was
    /// restarted), the arrangement comes back with fresh shells in the same
    /// folders.
    fn restore(&mut self, state: &State, window: &mut Window, cx: &mut Context<Self>) {
        let live: HashMap<u32, PaneInfo> = self
            .session
            .panes()
            .iter()
            .map(|info| (info.id, info.clone()))
            .collect();
        let same_server = self.persist && state.server_id == self.session.server_id();
        let mut shown: HashSet<u32> = HashSet::new();

        let saved: &[TabState] = if self.persist { &state.tabs } else { &[] };
        for tab in saved {
            // What the user marked the panes with goes to the panes they are now.
            let mut marked: Vec<(PaneId, Mark)> = Vec::new();
            let mut resolve = |pane: u32, cwd: Option<&str>| -> Option<PaneId> {
                let made = if same_server {
                    // The program carries on where it was: attach to it. One
                    // that has ended quietly while we were away is let go.
                    let info = live.get(&pane)?;
                    if info.exited == Some(0) {
                        return None;
                    }
                    shown.insert(pane);
                    self.attach_pane(info, window, cx)
                } else {
                    self.spawn_pane(cwd.map(PathBuf::from), None, window, cx)
                };
                if let Some(mark) = tab.marks.get(&pane).map(|text| Mark::parse(text)).filter(|mark| !mark.is_empty()) {
                    marked.push((made, mark));
                }
                Some(made)
            };
            let Some(root) = Node::from_state(&tab.root, &mut resolve) else {
                continue;
            };
            for (id, mark) in marked {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.mark = mark;
                }
            }
            let focused = if same_server { tab.focused } else { 0 };
            let focused = if root.contains(focused) {
                focused
            } else {
                root.leaves()[0]
            };
            let id = self.next_tab;
            self.next_tab += 1;
            self.tabs.push(Tab {
                id,
                root,
                focused,
                name: tab.name.clone(),
                pinned: tab.pinned.as_ref().map(PathBuf::from),
            });
        }
        self.active = state.active.min(self.tabs.len().saturating_sub(1));

        // Panes the server runs that no tab shows: each gets one.
        let mut strays: Vec<&PaneInfo> = live
            .values()
            .filter(|info| !shown.contains(&info.id))
            .collect();
        strays.sort_by_key(|info| info.id);
        for info in strays {
            if info.exited == Some(0) {
                self.session.request(&Request::Close { pane: info.id });
                continue;
            }
            let pane = self.attach_pane(info, window, cx);
            let id = self.next_tab;
            self.next_tab += 1;
            self.tabs.push(Tab {
                id,
                root: Node::Leaf(pane),
                focused: pane,
                name: info.name.clone(),
                pinned: None,
            });
        }

        if self.tabs.is_empty() {
            self.open_tab(start_directory(), None, window, cx);
        } else {
            self.focus_current(window, cx);
            self.scroll_to_tab(self.active);
        }
        self.touch(cx);
    }

    // ---- panes and tabs --------------------------------------------------

    fn spawn_pane(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        let id = self.session.new_pane_id();
        let session = self.session.clone();
        let palette = self.theme.term;
        let scrollback = self.config.terminal.scrollback;
        let history_at_once = self.config.terminal.history_at_once;
        let tsp = crate::tsp::wanted(&self.config.tsp_agents, input.as_deref());
        let terminal = cx.new(|cx| {
            let mut terminal = Terminal::spawn(&session, id, cwd, input, scrollback, palette, cx);
            terminal.history_at_once = history_at_once;
            terminal.tsp = tsp;
            terminal
        });
        self.add_pane(id, terminal, window, cx)
    }

    /// A pane the server was already running.
    fn attach_pane(&mut self, info: &PaneInfo, window: &mut Window, cx: &mut Context<Self>) -> PaneId {
        let session = self.session.clone();
        let palette = self.theme.term;
        let terminal = cx.new(|cx| Terminal::attach(&session, info, palette, cx));
        let id = self.add_pane(info.id, terminal, window, cx);
        // What an agent said while there was no window to hear it is still
        // news.
        if info.status.is_some()
            && let Some(pane) = self.panes.get_mut(&id) {
                pane.attention = true;
            }
        id
    }

    fn add_pane(
        &mut self,
        id: PaneId,
        terminal: Entity<Terminal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        let theme = self.theme;
        let font_size = px(self.font_size);
        let family = SharedString::from(self.config.font.family.clone());
        let option_as_meta = self.config.terminal.option_as_meta;
        let copy_on_select = self.config.terminal.copy_on_select;
        let suggest = self.config.terminal.suggest;
        // The list of what Tab offers is the shell's, asked on this Mac: a pane
        // on another computer has its own Tab, unless that computer tells of its own.
        let tab_menu = self.config.terminal.tab_menu && (self.machine.is_none() || self.far.is_some());
        let far = self.far.clone();
        let history = self.history.clone();
        let view = cx.new(|cx| TerminalView::new(terminal.clone(), theme, font_size, window, cx));
        view.update(cx, |view, _| {
            view.font_family = family;
            view.option_as_meta = option_as_meta;
            view.copy_on_select = copy_on_select;
            view.suggest = suggest;
            view.tab_menu = tab_menu;
            view.far = far;
            view.history = Some(history);
        });
        let subscriptions = vec![
            cx.subscribe_in(&terminal, window, move |this, _, event: &TerminalEvent, window, cx| {
                match event {
                    TerminalEvent::Title => {
                        // What runs in it, or the folder it is in, is
                        // different: the project may be.
                        this.projects.at = None;
                        // The folder is part of what is saved.
                        this.touch(cx);
                        cx.notify();
                    }
                    TerminalEvent::Bell => this.bell(id, window, cx),
                    TerminalEvent::Notice(notice) => this.attend(
                        id,
                        Kind::Message,
                        notice.title.clone(),
                        Some(notice.body.clone()),
                        window,
                        cx,
                    ),
                    TerminalEvent::Finished { program, took } => {
                        this.finished(id, program, *took, window, cx)
                    }
                    TerminalEvent::Exited(code) => this.pane_exited(id, *code, window, cx),
                    TerminalEvent::Status { was } => this.status_changed(id, *was, window, cx),
                    // Something to show, and the rail and the header are
                    // told that it changed.
                    TerminalEvent::Subagents => cx.notify(),
                    TerminalEvent::Chat => this.chat_changed(id, window, cx),
                }
            }),
            cx.subscribe_in(&view, window, move |this, _, event: &TerminalViewEvent, window, cx| {
                match event {
                    TerminalViewEvent::Focused => this.note_focus(id, cx),
                    TerminalViewEvent::Typed => {
                        if let Some(pane) = this.panes.get(&id) {
                            pane.terminal.update(cx, |terminal, cx| terminal.acknowledge(cx));
                        }
                    }
                    TerminalViewEvent::FindClosed(query) => {
                        if !query.is_empty() {
                            this.last_find = query.clone();
                        }
                    }
                    TerminalViewEvent::Copied(chars) => this.note_copy(id, *chars, cx),
                    TerminalViewEvent::Menu(at) => this.open_pane_menu(id, *at, window, cx),
                }
            }),
        ];
        self.panes.insert(
            id,
            Pane {
                view,
                chat: None,
                chat_shown: true,
                terminal,
                started: Instant::now(),
                attention: false,
                flash: None,
                note: None,
                sense: Sense::default(),
                hidden_since: None,
                seen: None,
                mark: Mark::default(),
                project: None,
                _subscriptions: subscriptions,
            },
        );
        id
    }

    fn open_tab(
        &mut self,
        cwd: Option<PathBuf>,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A tab stands with the tabs of its project, when it has one.
        let project = match (&cwd, &self.machine) {
            (Some(dir), None) => projects::find(dir, crate::procinfo::home().as_deref()),
            _ => None,
        };
        let at = {
            let others: Vec<Option<&Path>> =
                self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            tabs::place_for(&others, project.as_ref().map(|found| found.root.as_path()))
        };
        let pane = self.spawn_pane(cwd, input, window, cx);
        // Known from the start, not when the folders are next looked at: its colour is there at once.
        if let Some(created) = self.panes.get_mut(&pane) {
            created.project = project;
        }
        let id = self.next_tab;
        self.next_tab += 1;
        self.tabs.insert(
            at,
            Tab {
                id,
                root: Node::Leaf(pane),
                focused: pane,
                name: None,
                pinned: None,
            },
        );
        self.active = at;
        self.arrived = Some(id);
        self.scroll_to_tab(self.active);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// Ends a pane's program and forgets the pane.
    fn drop_pane(&mut self, id: PaneId, cx: &gpui_kit::App) {
        if let Some(pane) = self.panes.remove(&id) {
            pane.terminal.read(cx).close();
        }
    }

    /// The directory a new pane should start in: where the focused one is.
    fn current_directory(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        let tab = self.tabs.get(self.active)?;
        self.panes
            .get(&tab.focused)?
            .terminal
            .read(cx)
            .cwd
            .clone()
            .or_else(start_directory)
    }

    /// Types words that were dictated into the pane the keyboard is in. They
    /// are not run unless `send` says Return follows.
    pub fn dictate(&mut self, words: &str, send: bool, cx: &mut Context<Self>) {
        let Some(pane) = self.focused_pane() else {
            return;
        };
        let terminal = pane.terminal.clone();
        terminal.update(cx, |terminal, cx| {
            // A space after, so that the next words do not run into these.
            if send {
                terminal.paste(words);
                terminal.input(&b"\r"[..]);
            } else {
                terminal.paste(&format!("{words} "));
            }
            // Dictating is answering whatever the program asked.
            terminal.acknowledge(cx);
        });
    }

    /// Types text into the pane the keyboard is in, as a paste would, with a
    /// space after it for what follows. It is not an answer to what the
    /// program asked, and does not say it is. Whether there was a pane to type
    /// into is told.
    pub fn paste_into_focused(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.focused_pane() else {
            return false;
        };
        let terminal = pane.terminal.clone();
        terminal.update(cx, |terminal, _| terminal.paste(&format!("{text} ")));
        true
    }

    fn focused_pane(&self) -> Option<&Pane> {
        let tab = self.tabs.get(self.active)?;
        self.panes.get(&tab.focused)
    }

    // ---- the files ---------------------------------------------------------

    /// Shows the files of the project beside the panes, or puts them away.
    pub fn toggle_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.open = !self.files.open;
        if !self.files.open {
            self.files.watch = None;
            self.files_menu = None;
            self.files.card.put_away();
            // The keyboard does not stay in a place that is not there.
            if self.files.search.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) {
                self.focus_current(window, cx);
            }
        }
        self.touch(cx);
        cx.notify();
    }

    /// Whether the pane the keyboard is in runs an agent: what a file is
    /// named to is told by it.
    fn focused_runs_agent(&self, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.focused_pane() else {
            return false;
        };
        let terminal = pane.terminal.read(cx);
        terminal.exited.is_none()
            && !terminal.lost
            && (terminal.status.is_some() || terminal.process.as_deref().is_some_and(|process| self.is_agent(process)))
    }

    /// Keeps the files on the project of the pane the keyboard is in, as that
    /// pane moves from folder to folder or another pane is in front, and has
    /// them read again now and then. Called with every frame; it does
    /// something only when something is different.
    fn follow_files(&mut self, cx: &mut Context<Self>) {
        self.follow_files_tree(cx);
        self.sync_files_list(cx);
        if self.files.open {
            self.card_follow(cx);
        }
    }

    fn follow_files_tree(&mut self, cx: &mut Context<Self>) {
        if !self.files.open {
            return;
        }
        if self.files.watch.is_none() {
            self.files.watch = Some(cx.spawn(async move |this, cx| {
                let mut wait = FILES_EVERY;
                loop {
                    cx.background_executor().timer(wait).await;
                    let Ok((shown, quickly)) = this.update(cx, |this, cx| {
                        this.files_tick(cx);
                        (this.files.open, this.files_waiting())
                    }) else {
                        break;
                    };
                    if !shown {
                        break;
                    }
                    wait = if quickly { FILES_QUICKLY } else { FILES_EVERY };
                }
            }));
        }
        // What a machine over there has is asked of it.
        if self.machine.is_some() {
            self.follow_files_far(cx);
            return;
        }
        let cwd = self.current_directory(cx);
        if cwd == self.files.following {
            return;
        }
        self.files.following = cwd.clone();
        let Some(cwd) = cwd else {
            self.files.tree = None;
            return;
        };
        let root = files::root_of(&cwd);
        let mut another = false;
        match self.files.tree.as_mut() {
            Some(tree) if tree.root() == root => tree.reveal(&cwd),
            _ => {
                let mut tree = files::Tree::new(root);
                tree.reveal(&cwd);
                self.files.tree = Some(tree);
                another = true;
            }
        }
        // What was typed to find a file is looked for in this project now.
        if another {
            self.files.index = None;
            self.files.reading = None;
            self.search_changed(cx);
            self.files.changes_at = None;
            self.files.changed_only = false;
            self.ask_changes(cx);
        }
        // Where the pane is should be in view.
        if let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(&cwd)) {
            self.scroll_files_to(line, cx);
        }
    }

    /// The tree of the library the rows of the files are drawn by, made the first time it is wanted. When one of
    /// its folders is opened or shut (by a click, or by the keys) the files are told, and open or shut it.
    fn files_list(&mut self, cx: &mut Context<Self>) -> Entity<TreeState> {
        if let Some(list) = &self.files.list {
            return list.clone();
        }
        let list = cx.new(|cx| TreeState::new(cx));
        cx.subscribe(&list, |this, _, event: &TreeEvent, cx| this.files_list_event(event, cx)).detach();
        self.files.list = Some(list.clone());
        list
    }

    /// A folder was opened or shut in the tree of the library: the files are told, which read what is in it, here
    /// or over there, and the rows are made again from them.
    fn files_list_event(&mut self, event: &TreeEvent, cx: &mut Context<Self>) {
        let (id, open) = match event {
            TreeEvent::Expanded(id) => (id, true),
            TreeEvent::Collapsed(id) => (id, false),
        };
        if !files_list::is_path(id) {
            return;
        }
        let path = PathBuf::from(id.as_ref());
        if let Some(tree) = self.files.tree.as_mut()
            && tree.is_open(&path) != open
        {
            tree.toggle(&path);
        }
        // What is over there is asked for now, and the folder says so until it has come.
        self.read_far(cx);
        self.sync_files_list(cx);
        cx.notify();
    }

    /// Has the tree of the library show the rows of the files as they are now, when they are not as they were:
    /// the row that is picked is the folder of the pane, and stays where a click put it until that moves.
    fn sync_files_list(&mut self, cx: &mut Context<Self>) {
        if !self.files.open || self.files.card.view != card::View::Files {
            return;
        }
        let Some(tree) = self.files.tree.as_ref() else {
            return;
        };
        let only = self.files.changed_only && tree.changed() > 0;
        let rows = if only { tree.changed_rows() } else { tree.rows() };
        let here = self.files.following.clone();
        let signature = files_list::signature(tree, &rows, here.as_deref(), only);
        if self.files.list.is_some() && signature == self.files.list_made {
            return;
        }
        let items = files_list::items(&rows, tree.root());
        *self.files.looks.borrow_mut() = files_list::looks(tree, &rows);
        self.files.list_rows = rows.len();
        self.files.list_made = signature;
        let moved = here != self.files.list_here;
        let here_id = here.as_ref().map(|path| SharedString::from(path.to_string_lossy().into_owned()));
        self.files.list_here = here;
        let list = self.files_list(cx);
        list.update(cx, |list, cx| {
            let kept = list.selected_item().map(|item| item.id.clone());
            list.set_items(items, cx);
            let picked = if moved { here_id.clone().or(kept) } else { kept.or(here_id.clone()) };
            if let Some(id) = picked {
                list.set_selected_item(Some(&TreeItem::new(id, "")), cx);
            }
        });
    }

    /// Takes the tree of the files to a row, the least that shows it.
    fn scroll_files_to(&mut self, line: usize, cx: &mut Context<Self>) {
        let list = self.files_list(cx);
        list.update(cx, |list, _| list.scroll_to_item(line, ScrollStrategy::Nearest));
    }

    /// What is done every little while for the files that are shown: the open
    /// folders are read again, here or over there.
    fn files_tick(&mut self, cx: &mut Context<Self>) {
        self.card_follow(cx);
        if self.machine.is_some() {
            // What could not be asked is asked again, a little later.
            if self.files.trouble.is_some() && self.files.finding.is_none() {
                self.files.following = None;
                cx.notify();
            }
            self.read_far(cx);
            self.ask_changes(cx);
            return;
        }
        if let Some(tree) = self.files.tree.as_mut()
            && tree.refresh()
        {
            cx.notify();
        }
        self.ask_changes(cx);
    }

    /// Whether something that was asked of another computer has not come yet.
    fn files_waiting(&self) -> bool {
        self.machine.is_some()
            && (self.files.finding.is_some()
                || self.files.reading_far.is_some()
                || self.files.tree.as_ref().is_some_and(|tree| tree.is_waiting()))
    }

    /// The files of a machine over there: the project of the folder of the
    /// pane in front is asked of it, and the folders that are open are read
    /// there, out of the way of the window.
    fn follow_files_far(&mut self, cx: &mut Context<Self>) {
        let Some(far) = self.far.clone() else {
            let said = "This computer is not in the config any more.".to_string();
            if self.files.trouble.as_ref() != Some(&said) {
                self.files.trouble = Some(said);
            }
            return;
        };
        let cwd = self.front_folder(cx);
        if cwd == self.files.following {
            return;
        }
        self.files.following = cwd.clone();
        let Some(cwd) = cwd else {
            self.files.tree = None;
            return;
        };
        // Still in the project that is shown: the tree is only taken to the folder.
        if let Some(tree) = self.files.tree.as_mut()
            && cwd.starts_with(tree.root())
        {
            tree.reveal(&cwd);
            let line = tree.line_of(&cwd);
            if let Some(line) = line {
                self.scroll_files_to(line, cx);
            }
            self.read_far(cx);
            return;
        }
        if self.files.finding.is_some() {
            // What is being asked is for another folder: it is asked again when it is back.
            self.files.following = None;
            return;
        }
        let asked = cwd.clone();
        self.files.finding = Some(cx.spawn(async move |this, cx| {
            let dir = far::text_of(&asked);
            let told = cx.background_executor().spawn(async move { far.ask(Question::Root { dir }) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.finding = None;
                this.far_found(&asked, told, cx);
            });
        }));
    }

    /// The other computer said which project a folder is in.
    fn far_found(&mut self, asked: &Path, told: Result<far::Told, String>, cx: &mut Context<Self>) {
        // The pane moved on while it was being asked.
        if self.files.following.as_deref() != Some(asked) {
            self.files.following = None;
            cx.notify();
            return;
        }
        let told = match told {
            Ok(told) => told,
            Err(why) => {
                // Asked again after a while, by the look at the files every little while.
                self.files.trouble = Some(why);
                cx.notify();
                return;
            }
        };
        self.files.trouble = None;
        if let Some(home) = told.home.as_deref() {
            self.projects.far_home = Some(PathBuf::from(home));
        }
        let Some(root) = told.root.as_deref().map(PathBuf::from) else {
            return;
        };
        let mut another = false;
        match self.files.tree.as_mut() {
            Some(tree) if tree.root() == root => tree.reveal(asked),
            _ => {
                let mut tree = files::Tree::far(root);
                tree.set_branch(told.branch.clone());
                tree.reveal(asked);
                self.files.tree = Some(tree);
                another = true;
            }
        }
        if another {
            self.files.index = None;
            self.files.reading = None;
            self.search_changed(cx);
            self.files.changes_at = None;
            self.files.changed_only = false;
            self.ask_changes(cx);
        }
        self.read_far(cx);
        cx.notify();
    }

    /// Asks the other computer what the folders that are open have, and the
    /// branch, all at once. What is asked is not asked again while it is on its way.
    fn read_far(&mut self, cx: &mut Context<Self>) {
        let Some(far) = self.far.clone() else { return };
        let Some(tree) = self.files.tree.as_ref() else { return };
        if self.files.reading_far.is_some() {
            return;
        }
        let root = tree.root().to_path_buf();
        let dirs = tree.wanted();
        let mut questions: Vec<Question> = dirs.iter().map(|dir| Question::List { dir: far::text_of(dir) }).collect();
        questions.push(Question::Branch { root: far::text_of(&root) });
        self.files.reading_far = Some(cx.spawn(async move |this, cx| {
            let answers = cx.background_executor().spawn(async move { far.ask_all(questions) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.reading_far = None;
                this.far_read(&root, &dirs, answers, cx);
            });
        }));
    }

    /// The other computer said what the folders have.
    fn far_read(&mut self, root: &Path, dirs: &[PathBuf], answers: Vec<Result<far::Told, String>>, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_mut() else { return };
        // Another project is shown now.
        if tree.root() != root {
            return;
        }
        let mut changed = false;
        let mut trouble = None;
        for (dir, answer) in dirs.iter().zip(&answers) {
            match answer {
                Ok(told) => changed |= tree.fill(dir, told.listing(dir)),
                Err(why) => trouble = Some(why.clone()),
            }
        }
        if let Some(Ok(told)) = answers.get(dirs.len()) {
            changed |= tree.set_branch(told.branch.clone());
        }
        if self.files.trouble != trouble {
            self.files.trouble = trouble;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// How wide the card of the files is, in a window this wide.
    fn files_width(&self, window_width: f32) -> f32 {
        let most = (window_width * FILES_MOST).max(FILES_LEAST);
        self.files.width.unwrap_or(FILES_WIDTH).clamp(FILES_LEAST, most)
    }

    /// The edge of the card is being taken along: it is as wide as it is from
    /// the left of the window to the pointer. Letting go ends it.
    fn drag_files(&mut self, event: &MouseMoveEvent, window_width: f32, cx: &mut Context<Self>) {
        if !self.files.resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.files.resizing = false;
            self.touch(cx);
            cx.notify();
            return;
        }
        let most = (window_width * FILES_MOST).max(FILES_LEAST);
        self.files.width = Some((f32::from(event.position.x) - INSET).clamp(FILES_LEAST, most));
        cx.notify();
    }

    /// A click on a line of the files: a folder opens or closes, and a file
    /// is named on the line of the pane the keyboard is in.
    fn file_clicked(&mut self, path: &Path, dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        if dir {
            if let Some(tree) = self.files.tree.as_mut() {
                tree.toggle(path);
            }
            // What is over there is asked for now, and the folder says so until it has come.
            self.read_far(cx);
            cx.notify();
            return;
        }
        self.mention_path(path, window, cx);
    }

    /// Puts the name of a file or a folder on the line of the pane the
    /// keyboard is in, and the keyboard back there: with an `@` for an agent,
    /// and as a shell is told one for a shell.
    fn mention_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let base = self.current_directory(cx).unwrap_or_default();
        let text = files::mention(path, &base, self.focused_runs_agent(cx));
        if self.paste_into_focused(&text, cx) {
            self.focus_current(window, cx);
        }
    }

    // ---- finding a file ----------------------------------------------------

    /// Puts the keyboard where a file is looked for by a few letters of its
    /// name, with the files shown for it.
    pub fn find_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What a machine over there has is looked through there.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if !self.files.open {
            self.files.open = true;
            self.touch(cx);
        }
        let field = self.files_search(window, cx);
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// The place a file is looked for in, made the first time it is wanted.
    fn files_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Field> {
        if let Some(field) = &self.files.search {
            return field.clone();
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new("Find a file", theme, 12.5, window, cx));
        cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| this.search_changed(cx)).detach();
        self.files.search = Some(field.clone());
        field
    }

    /// What was typed to find a file.
    fn files_query(&self, cx: &gpui_kit::App) -> String {
        self.files.search.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// What is typed is different: what goes with it is looked for, in the
    /// files of the project that are read first when they have not been, or
    /// not lately.
    fn search_changed(&mut self, cx: &mut Context<Self>) {
        self.files.pick = 0;
        let query = self.files_query(cx);
        if query.is_empty() {
            self.files.found.clear();
            cx.notify();
            return;
        }
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else {
            return;
        };
        let stale = self.files.index.as_ref().is_none_or(|index| index.root != root || index.at.elapsed() > INDEX_FRESH);
        if stale && self.files.reading.is_none() {
            self.read_index(root, cx);
        }
        self.search_now(&query);
        cx.notify();
    }

    /// Reads the files of a project, out of the way of the window.
    fn read_index(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let far = self.far.clone();
        self.files.reading = Some(cx.spawn(async move |this, cx| {
            let listed = {
                let root = root.clone();
                cx.background_executor()
                    .spawn(async move {
                        match far {
                            Some(far) => {
                                far.ask(Question::Index { root: far::text_of(&root) }).map(|told| told.files).unwrap_or_default()
                            }
                            None => files::index(&root),
                        }
                    })
                    .await
            };
            let _ = this.update(cx, |this, cx| {
                this.files.reading = None;
                this.files.index = Some(FilesIndex { root, files: Arc::new(listed), at: Instant::now() });
                let query = this.files_query(cx);
                this.search_now(&query);
                cx.notify();
            });
        }));
    }

    /// Looks, in the files that were read, for what goes with the query.
    fn search_now(&mut self, query: &str) {
        let root = self.files.tree.as_ref().map(|tree| tree.root());
        self.files.found = match &self.files.index {
            Some(index) if root == Some(index.root.as_path()) => files::find(&index.files, query, FOUND_MOST),
            _ => Vec::new(),
        };
        self.files.pick = self.files.pick.min(self.files.found.len().saturating_sub(1));
    }

    /// The file the keys are on among those found.
    fn picked_file(&self) -> Option<PathBuf> {
        let index = self.files.index.as_ref()?;
        let at = *self.files.found.get(self.files.pick)?;
        Some(index.root.join(index.files.get(at)?))
    }

    /// What was typed is taken back, and the keyboard goes back to the pane.
    fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.search.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// A key in the place where a file is looked for that is not for the
    /// text: Enter names the file that is picked, Esc gives the keyboard
    /// back, and the arrows pick another.
    fn search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.end_search(window, cx),
            "enter" => match self.picked_file() {
                Some(path) => {
                    self.mention_path(&path, window, cx);
                    if let Some(field) = self.files.search.clone() {
                        field.update(cx, |field, cx| field.clear(window, cx));
                    }
                }
                None => return,
            },
            "down" | "up" => {
                let last = self.files.found.len().saturating_sub(1);
                self.files.pick = if event.keystroke.key == "down" {
                    (self.files.pick + 1).min(last)
                } else {
                    self.files.pick.saturating_sub(1)
                };
                self.files.results.scroll_to_item(self.files.pick);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A file that was found is clicked: its name goes on the line of the pane.
    fn found_clicked(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.mention_path(path, window, cx);
        if let Some(field) = self.files.search.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
    }

    // ---- projects ------------------------------------------------------------

    /// Learns which project each pane is in, and which branch it is on, and
    /// keeps the latest of the projects. The folders are looked at out of the
    /// way of the window, now and then and when what runs in a pane changed.
    /// Called with every frame; it does something only when it is due.
    fn follow_projects(&mut self, cx: &mut Context<Self>) {
        // What a machine over there has is looked at there.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.projects.scanned_at.is_none_or(|at| at.elapsed() >= SCANNED_EVERY) {
            self.scan_projects(cx);
        }
        if self.projects.watch.is_none() {
            self.projects.watch = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(PROJECTS_EVERY).await;
                    if this.update(cx, |this, cx| this.follow_projects(cx)).is_err() {
                        break;
                    }
                }
            }));
        }
        if self.projects.reading.is_some() {
            return;
        }
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        let at = self.front_folder(cx);
        let due = self.projects.at.is_none_or(|at| at.elapsed() >= PROJECTS_EVERY);
        if at == self.projects.front && !due {
            return;
        }
        self.projects.front = at;
        self.projects.at = Some(Instant::now());
        let asked: Vec<(PaneId, PathBuf)> = self
            .panes
            .iter()
            .filter_map(|(id, pane)| {
                let terminal = pane.terminal.read(cx);
                terminal.cwd.clone().filter(|_| terminal.exited.is_none()).map(|cwd| (*id, cwd))
            })
            .collect();
        let home = crate::procinfo::home();
        let far = self.far.clone();
        self.projects.reading = Some(cx.spawn(async move |this, cx| {
            let (found, far_home) = cx
                .background_executor()
                .spawn(async move {
                    let Some(far) = far else {
                        let found = asked.into_iter().map(|(id, cwd)| (id, projects::find(&cwd, home.as_deref()))).collect::<Vec<_>>();
                        return (found, None);
                    };
                    // Over there: all the folders are asked at once. A pane that could not be asked
                    // about is left as it was.
                    let questions = asked.iter().map(|(_, cwd)| Question::Project { dir: far::text_of(cwd) }).collect();
                    let mut far_home = None;
                    let found = asked
                        .into_iter()
                        .zip(far.ask_all(questions))
                        .filter_map(|((id, _), answer)| {
                            let told = answer.ok()?;
                            far_home = far_home.take().or(told.home.clone());
                            let project = told.root.map(|root| Found { root: PathBuf::from(root), branch: told.branch });
                            Some((id, project))
                        })
                        .collect::<Vec<_>>();
                    (found, far_home)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.projects.reading = None;
                if let Some(home) = far_home {
                    this.projects.far_home = Some(PathBuf::from(home));
                }
                this.note_projects(found, front, cx);
                // Frames that came while the folders were being looked at did
                // nothing; if what they would have looked at is different
                // now, one more is asked for.
                if this.projects.at.is_none() || this.front_folder(cx) != this.projects.front {
                    cx.notify();
                }
            });
        }));
    }

    /// Looks for the projects in the folders that the config names (the
    /// projects that are known before they were worked in), out of the way of
    /// the window. What a computer over there has is not looked for from here.
    fn scan_projects(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.projects.scanning.is_some() {
            return;
        }
        let home = crate::procinfo::home();
        let roots: Vec<PathBuf> =
            self.config.project_roots.iter().filter_map(|named| projects::expand_root(named, home.as_deref())).collect();
        self.projects.scanned_at = Some(Instant::now());
        if roots.is_empty() {
            self.projects.scanned.clear();
            return;
        }
        self.projects.scanning = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { projects::scan(&roots, home.as_deref()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.projects.scanning = None;
                this.projects.scanned_at = Some(Instant::now());
                if this.projects.scanned != found {
                    this.projects.scanned = found;
                    cx.notify();
                }
            });
        }));
    }

    /// The folder of the pane in front.
    fn front_folder(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        let tab = self.tabs.get(self.active)?;
        self.panes.get(&tab.focused)?.terminal.read(cx).cwd.clone()
    }

    /// What was found of the projects of the panes: shown in their headers,
    /// the one in front made the latest, the others known.
    fn note_projects(&mut self, found: Vec<(PaneId, Option<Found>)>, front: Option<PaneId>, cx: &mut Context<Self>) {
        let mut changed = false;
        let mut kept = false;
        for (id, project) in found {
            let Some(pane) = self.panes.get_mut(&id) else {
                continue;
            };
            if pane.project != project {
                pane.project = project.clone();
                changed = true;
            }
            let Some(project) = project else {
                continue;
            };
            kept |= if Some(id) == front {
                self.projects.recents.touch(&project.root)
            } else {
                self.projects.recents.know(&project.root)
            };
        }
        if kept {
            self.touch(cx);
        }
        if changed {
            cx.notify();
        }
    }

    /// The projects that were worked in lately, the latest first, as the
    /// palette lists them, and whether a tab is in each. What is not there
    /// any more is left out.
    fn project_entries(&self, cx: &gpui_kit::App) -> Vec<(Entry, bool)> {
        // What a machine over there has is known by what it told: its folders are not looked at from here.
        if self.machine.is_some() {
            if self.far.is_none() {
                return Vec::new();
            }
            let home = self.projects.far_home.clone();
            return self
                .projects
                .recents
                .list()
                .iter()
                .map(|root| {
                    let open = self.tab_in(root, cx).is_some();
                    // The branch is known of a project that a pane is in.
                    let branch = self
                        .panes
                        .values()
                        .find_map(|pane| pane.project.as_ref().filter(|found| found.root == *root))
                        .and_then(|found| found.branch.clone());
                    (Entry::project(root, branch.as_deref(), home.as_deref(), open), open)
                })
                .collect();
        }
        let home = crate::procinfo::home();
        // What was worked in lately comes first; then what was found in the folders that are named, by name.
        let recent = self.projects.recents.list();
        recent
            .iter()
            .chain(self.projects.scanned.iter().filter(|root| !recent.contains(root)))
            .filter(|root| root.is_dir())
            .map(|root| {
                let open = self.tab_in(root, cx).is_some();
                (Entry::project(root, files::branch_of(root).as_deref(), home.as_deref(), open), open)
            })
            .collect()
    }

    /// The tab that has a pane in a project, from the one in front on: one
    /// whose pane in front is in it before one that has another pane there.
    fn tab_in(&self, root: &Path, cx: &gpui_kit::App) -> Option<usize> {
        let inside = |id: &PaneId| {
            self.panes
                .get(id)
                .is_some_and(|pane| pane.terminal.read(cx).cwd.as_deref().is_some_and(|cwd| projects::contains(root, cwd)))
        };
        let order = (self.active..self.tabs.len()).chain(0..self.active);
        order
            .clone()
            .find(|&ix| inside(&self.tabs[ix].focused))
            .or_else(|| order.into_iter().find(|&ix| self.tabs[ix].root.leaves().iter().any(inside)))
    }

    /// Opens the list of the projects; the key that opens it closes it again.
    fn open_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_projects = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_projects());
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if was_projects {
            return;
        }
        let nothing = match &self.machine {
            Some(machine) if self.far.is_none() => format!("{machine} is not in the config any more."),
            Some(machine) => format!("No project of {machine} yet. A folder with a git repository in it is one as soon as a pane is in it."),
            None => "No project yet. A folder with a git repository in it is one as soon as a pane is in it.".to_string(),
        };
        let entries = self.project_entries(cx).into_iter().map(|(entry, _)| entry).collect();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::projects(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// Goes to a project: to the tab that is in it, when there is one and a
    /// tab of its own was not asked for, else to a new tab in it.
    fn open_project(&mut self, root: PathBuf, new_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_none() && !root.is_dir() {
            if self.projects.recents.forget(&root) {
                self.touch(cx);
            }
            let shown = projects::shown(&root, crate::procinfo::home().as_deref());
            cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
            return;
        }
        if self.projects.recents.touch(&root) {
            self.touch(cx);
        }
        if !new_tab && let Some(ix) = self.tab_in(&root, cx) {
            self.select_tab_at(ix, window, cx);
            return;
        }
        self.open_tab(Some(root), None, window, cx);
    }

    // ---- asking an agent, and the menu of a pane ---------------------------

    /// The agents that something can be put on the line of, the one the
    /// keyboard is in first when it is one, then those in the same tab as they
    /// stand, then those in other tabs: the one that asks something of the
    /// user before the one that was lately at something.
    fn agent_choices(&self, cx: &gpui_kit::App) -> Vec<Recipient> {
        let Some(tab) = self.tabs.get(self.active) else {
            return Vec::new();
        };
        let agents = self.agents(cx);
        let choice = |agent: &rail::Agent| Recipient {
            pane: agent.key.1,
            name: agent.title().to_string(),
            place: agent.place.clone(),
            tint: agent.tint(),
            face: match (agent.mark.glyph_path(), agent.logo()) {
                (Some(path), _) => widgets::Face::Glyph(path),
                (None, Some(path)) => widgets::Face::Logo(path),
                (None, None) => widgets::Face::Initials(agent.monogram()),
            },
            look: agent.look,
        };
        let leaves = tab.root.leaves();
        let at = leaves.iter().position(|id| *id == tab.focused).unwrap_or(0);
        let mut out: Vec<Recipient> = (0..leaves.len())
            .filter_map(|step| {
                let id = leaves[(at + step) % leaves.len()];
                agents.iter().find(|agent| agent.key.1 == id).map(&choice)
            })
            .collect();
        let mut others: Vec<&rail::Agent> = agents.iter().filter(|agent| !tab.root.contains(agent.key.1)).collect();
        others.sort_by_key(|agent| (agent.look != rail::Look::Waiting, agent.for_secs));
        out.extend(others.into_iter().map(choice));
        out
    }

    /// Which agent something goes to when it is sent to "the agent".
    fn who(&self, cx: &gpui_kit::App) -> (Who, Vec<Recipient>) {
        let choices = self.agent_choices(cx);
        let here = self.tabs.get(self.active).map(|tab| tab.focused);
        let who = match choices.as_slice() {
            [] => Who::Nobody,
            [first, ..] if Some(first.pane) == here => Who::Here(first.name.clone()),
            [only] => Who::One(only.name.clone()),
            _ => Who::Many,
        };
        (who, choices)
    }

    /// Whether a pane keeps what is pasted in it as one piece: lines that are
    /// not would run there as commands.
    fn keeps_pastes(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes
            .get(&pane)
            .is_some_and(|pane| pane.terminal.read(cx).mode().contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE))
    }

    /// Puts something on the line of an agent, for the person to add to and
    /// send from there; the agent is brought in front. Nothing is sent.
    fn deliver(&mut self, pane: PaneId, send: Send, window: &mut Window, cx: &mut Context<Self>) {
        let said = send.said();
        let text = match &send {
            Send::Ask(text) | Send::Hunk(text) | Send::Review(text) | Send::Picture(text) => text.clone(),
            Send::Mention(path) => {
                let base = self.current_directory(cx).unwrap_or_default();
                files::mention(path, &base, true)
            }
        };
        // Lines that are not kept as one paste would run there as commands.
        if text.contains('\n') && !self.keeps_pastes(pane, cx) {
            self.say_here(ask::NOT_KEPT.to_string(), true, cx);
            return;
        }
        self.reveal(pane, window, cx);
        // A line is left with a space after it, for what follows.
        let text = if text.ends_with('\n') { text } else { format!("{text} ") };
        if let Some(found) = self.panes.get(&pane) {
            found.terminal.update(cx, |terminal, _| terminal.paste(&text));
        }
        self.say_for(pane, said.to_string(), false, SETTLED, cx);
        match send {
            Send::Hunk(_) => self.close_peek(window, cx),
            Send::Review(_) => self.review_sent(window, cx),
            _ => {}
        }
    }

    /// Sends something to "the agent": where the keyboard is when it is one, the
    /// only one there is, or the one that is picked from a list. Whether it
    /// went (or the list was opened) is told.
    fn send_to_agent(&mut self, send: Send, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (who, choices) = self.who(cx);
        match who {
            Who::Nobody => {
                self.say_here(ask::NO_AGENT.to_string(), true, cx);
                false
            }
            Who::Here(_) | Who::One(_) => {
                let Some(first) = choices.first() else { return false };
                let pane = first.pane;
                self.deliver(pane, send, window, cx);
                true
            }
            Who::Many => {
                self.open_pick(send, choices, window, cx);
                true
            }
        }
    }

    /// Puts what is selected in the pane in front on the line of an agent, for
    /// the person to ask about it: the question is typed after it, and sent
    /// from there. The agent is brought in front. Nothing is sent.
    pub fn ask_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.selection_text(cx).and_then(|selected| ask::for_agent(&selected)) else {
            self.say_here(ask::NOTHING_SELECTED.to_string(), true, cx);
            return;
        };
        self.send_to_agent(Send::Ask(text), window, cx);
    }

    /// Puts where a picture is on the line of an agent, for it to look at it:
    /// the pane the keyboard is in when that is one, the only agent there is,
    /// or, with several, the one that is picked from a list (`choose`) or else
    /// the one in front of the others in the list. With no agent it is put on
    /// the line of the pane in front, as a path is.
    pub fn show_agent(&mut self, typed: &str, choose: bool, window: &mut Window, cx: &mut Context<Self>) -> Shown {
        let (who, choices) = self.who(cx);
        match (who, choices.first().map(|first| first.pane)) {
            (Who::Here(name) | Who::One(name), Some(pane)) => {
                self.deliver(pane, Send::Picture(typed.to_string()), window, cx);
                Shown::Agent(name)
            }
            (Who::Many, Some(pane)) if !choose => {
                let name = choices.first().map(|first| first.name.clone()).unwrap_or_default();
                self.deliver(pane, Send::Picture(typed.to_string()), window, cx);
                Shown::Agent(name)
            }
            (Who::Many, _) => {
                self.open_pick(Send::Picture(typed.to_string()), choices, window, cx);
                Shown::Asking
            }
            _ if self.paste_into_focused(typed, cx) => Shown::Pane,
            _ => Shown::Nowhere,
        }
    }

    /// Opens the list of agents that something is to be sent to one of, with
    /// the keyboard in it.
    fn open_pick(&mut self, send: Send, choices: Vec<Recipient>, window: &mut Window, cx: &mut Context<Self>) {
        let size = window.viewport_size();
        let at = (f32::from(size.width) / 2.0 - 140.0, f32::from(size.height) * 0.26);
        self.pick = Some(AgentPick { send, choices, cursor: 0, at });
        self.pane_menu = None;
        self.files_menu = None;
        self.mark_menu = None;
        self.rail_menu = false;
        window.focus(&self.pick_focus, cx);
        cx.notify();
    }

    fn close_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pick.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// Sends what was to be sent to the agent that is the `ix`th of the list.
    fn pick_do(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.pick.take() else {
            return;
        };
        self.focus_current(window, cx);
        let Some(choice) = pick.choices.get(ix) else {
            return;
        };
        if self.panes.contains_key(&choice.pane) {
            self.deliver(choice.pane, pick.send, window, cx);
        }
        cx.notify();
    }

    /// The keys of the list of agents: the arrows move, Enter picks, and a number picks that one.
    fn pick_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pick) = self.pick.as_mut() else { return };
        let last = pick.choices.len().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "down" | "tab" | "j" => pick.cursor = (pick.cursor + 1).min(last),
            "up" | "k" => pick.cursor = pick.cursor.saturating_sub(1),
            "enter" => {
                let at = pick.cursor;
                cx.stop_propagation();
                self.pick_do(at, window, cx);
                return;
            }
            key => match key.parse::<usize>() {
                Ok(n) if (1..=9).contains(&n) && n <= pick.choices.len() => {
                    cx.stop_propagation();
                    self.pick_do(n - 1, window, cx);
                    return;
                }
                _ => return,
            },
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Opens the menu of a pane where the right button was pressed in it. The
    /// keyboard goes to it, to be given back when it is closed.
    fn open_pane_menu(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.note_focus(id, cx);
        let selected = self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).selection_text().is_some());
        let (ask, _) = self.who(cx);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let items = Self::pane_menu_items(selected, &ask);
        // A line sets the ask, and the rest of the screen, apart.
        let apart = |what: PaneDo| matches!(what, PaneDo::Ask | PaneDo::AskWhich | PaneDo::SelectAll);
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(268.0));
            for (label, key, shortcut, what, enabled) in items {
                if apart(what) {
                    menu = menu.separator();
                }
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        probe::named(widgets::menu_line(label.clone(), Some(shortcut.into()), enabled, theme), move || {
                            format!("pane-menu-{key}")
                        })
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.pane_menu_do(what, id, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_pane_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.focus(&focus, cx);
        self.pane_menu_focus = Some(focus);
        self.pane_menu = Some(PaneMenu { pane: id, at: (f32::from(at.x), f32::from(at.y)), selected, ask, popup, _let_go: let_go });
        self.files_menu = None;
        self.mark_menu = None;
        self.rail_menu = false;
        cx.notify();
    }

    fn close_pane_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane_menu.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// What the menu of a pane has, in the order it is shown: the label, the
    /// name the probes know it by, the keys that do the same, what it does, and
    /// whether it can be done now.
    fn pane_menu_items(selected: bool, ask: &Who) -> Vec<(String, &'static str, &'static str, PaneDo, bool)> {
        let mut items = Vec::new();
        if selected {
            items.push(("Copy".to_string(), "copy", "\u{2318}C", PaneDo::Copy, true));
        }
        items.push(("Paste".to_string(), "paste", "\u{2318}V", PaneDo::Paste, true));
        // Which agent is asked: the one in front, the only one, or one that is picked from a list.
        match (ask, selected) {
            (Who::Here(name) | Who::One(name), true) => {
                items.push((format!("Ask {name} about this"), "ask", "\u{21e7}\u{2318}A", PaneDo::Ask, true));
            }
            (Who::Many, true) => {
                items.push(("Ask an agent about this\u{2026}".to_string(), "ask", "\u{21e7}\u{2318}A", PaneDo::AskWhich, true));
            }
            (_, selected) => {
                let label = if selected { "Ask an agent about this" } else { "Ask an agent about the selection" };
                items.push((label.to_string(), "ask", "\u{21e7}\u{2318}A", PaneDo::Ask, false));
            }
        }
        items.push(("Select all".to_string(), "select-all", "\u{2318}A", PaneDo::SelectAll, true));
        items.push(("Clear screen".to_string(), "clear", "\u{2318}K", PaneDo::Clear, true));
        items
    }

    /// Does what was picked in the menu of a pane, and closes the menu.
    fn pane_menu_do(&mut self, what: PaneDo, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        let Some(view) = self.panes.get(&pane).map(|pane| pane.view.clone()) else {
            return;
        };
        match what {
            PaneDo::Copy => {
                view.update(cx, |view, cx| view.copy_selection(cx));
            }
            PaneDo::Paste => view.update(cx, |view, cx| view.paste_text(cx)),
            PaneDo::Ask | PaneDo::AskWhich => self.ask_agent(window, cx),
            PaneDo::SelectAll => view.update(cx, |view, cx| view.select_everything(cx)),
            PaneDo::Clear => view.read(cx).terminal.read(cx).clear_screen(),
        }
        cx.notify();
    }

    // ---- what can be done with a file --------------------------------------

    /// Opens the menu of a file or a folder where it was asked for. The
    /// keyboard goes to it, to be given back when it is closed.
    fn open_files_menu(&mut self, path: PathBuf, dir: bool, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let mark = self.files.tree.as_ref().and_then(|tree| tree.mark_of(&path));
        // The pane in front takes the name as it is. An agent that is not in front is another place it can go.
        let agent = match self.who(cx).0 {
            who @ (Who::One(_) | Who::Many) => who,
            _ => Who::Nobody,
        };
        let far = self.far.is_some();
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let items = Self::files_menu_items(dir, far, mark.is_some(), &agent);
        let popup = PopupMenu::build(window, cx, {
            let path = path.clone();
            move |mut menu, _, _| {
                menu = menu.min_w(px(252.0));
                for (label, key, what) in items {
                    let (this, path) = (this.clone(), path.clone());
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| {
                            probe::named(widgets::menu_line(label.clone(), None, true, theme), {
                                let key = key.clone();
                                move || format!("files-menu-{key}")
                            })
                        })
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.files_menu_do(what, path.clone(), window, cx)).ok();
                        }),
                    );
                }
                menu
            }
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_files_menu(window, cx));
        let focus = popup.focus_handle(cx);
        // When the press is over: the tree of the files takes the keyboard on a press that is on it, after the row has
        // had it, and the menu is to have it, for Esc and the arrows.
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        self.files_menu_focus = Some(focus);
        self.files_menu = Some(FilesMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.mark_menu = None;
        self.rail_menu = false;
        cx.notify();
    }

    fn close_files_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_menu.take().is_some() {
            // The row the menu was of is outlined by the tree until its rows are made again.
            self.files.list_made = 0;
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// What the menu of a file has, in the order it is shown: the label, the
    /// name the probes know it by, and what it does.
    fn files_menu_items(dir: bool, far: bool, changed: bool, agent: &Who) -> Vec<(String, String, FilesDo)> {
        let item = |label: &str, key: &str, what: FilesDo| (label.to_string(), key.to_string(), what);
        let mut items = vec![item("Put its name in the prompt", "mention", FilesDo::Mention)];
        match agent {
            Who::One(name) => {
                items.push((format!("Put its name in {name}\u{2019}s prompt"), "mention-agent".to_string(), FilesDo::MentionAgent));
            }
            Who::Many => {
                items.push(item("Put its name in an agent\u{2019}s prompt\u{2026}", "mention-agent", FilesDo::MentionAgent));
            }
            Who::Here(_) | Who::Nobody => {}
        }
        if !dir && changed {
            items.push(item("Show what changed", "diff", FilesDo::Diff));
        }
        if far {
            // What is on another computer is not for the Finder or the apps of this Mac.
            if dir {
                items.push(item("Open a tab here", "tab", FilesDo::Tab));
            }
        } else if dir {
            items.push(item("Open a tab here", "tab", FilesDo::Tab));
            items.push(item("Show in Finder", "show", FilesDo::Show));
        } else {
            items.push(item("Show in Finder", "show", FilesDo::Show));
            items.push(item("Open", "open", FilesDo::Open));
            for editor in files::editors() {
                items.push((format!("Open in {}", editor.name), format!("edit-{}", probe::slug(editor.name, || "editor".into())), FilesDo::Edit(editor.app)));
            }
        }
        items.push(item("Copy path", "copy", FilesDo::CopyPath));
        items.push(item("Copy path from the project", "copy-relative", FilesDo::CopyRelative));
        items
    }

    /// Does what was picked in the menu of a file, and closes the menu.
    fn files_menu_do(&mut self, what: FilesDo, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.files_menu = None;
        self.focus_current(window, cx);
        match what {
            FilesDo::Mention => self.mention_path(&path, window, cx),
            FilesDo::MentionAgent => {
                self.send_to_agent(Send::Mention(path), window, cx);
            }
            FilesDo::Tab => self.open_tab(Some(path), None, window, cx),
            FilesDo::Diff => self.show_changes(&path, window, cx),
            FilesDo::Show => files::open(&path, files::Open::Show),
            FilesDo::Open => files::open(&path, files::Open::Default),
            FilesDo::Edit(app) => files::open(&path, files::Open::With(app)),
            FilesDo::CopyPath | FilesDo::CopyRelative => {
                let text = match (what, self.files.tree.as_ref()) {
                    (FilesDo::CopyRelative, Some(tree)) => {
                        path.strip_prefix(tree.root()).unwrap_or(&path).to_string_lossy().into_owned()
                    }
                    _ => path.to_string_lossy().into_owned(),
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.say(id, "Copied".to_string(), false, cx);
                }
            }
        }
        cx.notify();
    }

    /// A tab in the project that shows what changed in a file, as git says it
    /// (what is new to git is shown against nothing).
    fn show_changes(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let Some(mark) = tree.mark_of(path) else { return };
        let root = tree.root().to_path_buf();
        let inside = crate::view::shell_quote(&path.strip_prefix(&root).unwrap_or(path).to_string_lossy());
        let command = if mark == files::Mark::Untracked {
            format!("git diff --no-index -- /dev/null {inside}")
        } else {
            format!("git diff HEAD -- {inside}")
        };
        self.open_tab(Some(root), Some(format!("{command}\r")), window, cx);
    }

    /// Asks git what has changed in the project that is shown, here or over
    /// there, out of the way of the window. Not while it is being asked, and
    /// not more often than it is worth: a big project takes git a while.
    fn ask_changes(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        if self.files.changing.is_some() {
            return;
        }
        let far = match (&self.machine, &self.far) {
            (Some(_), Some(far)) => Some(far.clone()),
            (Some(_), None) => return,
            (None, _) => None,
        };
        let wait = CHANGES_EVERY.max(self.files.changes_took * 3);
        if self.files.changes_at.is_some_and(|at| at.elapsed() < wait) {
            return;
        }
        self.files.changes_at = Some(Instant::now());
        let root = tree.root().to_path_buf();
        self.files.changing = Some(cx.spawn(async move |this, cx| {
            let started = Instant::now();
            let asked = root.clone();
            let said = cx
                .background_executor()
                .spawn(async move {
                    match far {
                        Some(far) => far.ask(Question::Status { root: far::text_of(&asked) }).map(|told| told.changes),
                        None => crate::disk::status(&asked),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.changing = None;
                this.files.changes_took = started.elapsed();
                this.changes_came(&root, said, cx);
            });
        }));
    }

    /// Git said what has changed. Where it could not say, what was known stays.
    fn changes_came(&mut self, root: &Path, said: Result<Vec<crate::disk::Change>, String>, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_mut() else { return };
        if tree.root() != root {
            return;
        }
        let news = match said {
            Ok(list) => tree.set_changes(list),
            Err(_) => false,
        };
        // Only the changed ones were listed, and none are left: the tree is what there is to see.
        if !tree.has_changes() {
            self.files.changed_only = false;
        }
        if news {
            cx.notify();
        }
    }

    // ---- the rail ----------------------------------------------------------

    /// The agents here: every pane that runs one, and every pane that has an
    /// agent say how it is, in the order of the tabs.
    pub fn agents(&self, cx: &gpui_kit::App) -> Vec<rail::Agent> {
        let mut agents = Vec::new();
        for tab in &self.tabs {
            for id in tab.root.leaves() {
                let Some(pane) = self.panes.get(&id) else {
                    continue;
                };
                let terminal = pane.terminal.read(cx);
                if terminal.exited.is_some() || terminal.lost {
                    continue;
                }
                let process = terminal.process.as_deref();
                // A pane that tells a conversation is an agent's, whatever
                // program it is that tells it, and whether or not it has
                // said how it is just now: what it said is let go of when its
                // user types, and its next word comes after.
                let chatting = terminal.chat().is_some();
                let known = chatting || process.is_some_and(|process| self.is_agent(process));
                if terminal.status.is_none() && !known {
                    continue;
                }
                // An agent that says what it is called is that, whatever
                // program it is that talks to it.
                let told_by = terminal.chat().map(|chat| chat.who.as_str()).filter(|who| !who.is_empty());
                let name = match (terminal.status.as_ref().and_then(|status| status.agent.clone()), told_by, process) {
                    (Some(name), _, _) => name,
                    (None, Some(who), _) => who.to_string(),
                    (None, None, Some(process)) if !is_shell(process) => self.program_name(process),
                    _ => "Agent".to_string(),
                };
                // An agent that says nothing is read from its screen: the line
                // that says how to stop it is work, a question is a question.
                // One that went quiet after working is taken to want its user.
                let (look, guessed) = match (&terminal.status, pane.seen) {
                    // One whose hooks do not say when it asks, and is at work by
                    // them, is asking when its screen says so.
                    (Some(status), Some(Seen::Asking)) if status.state == AgentState::Working => {
                        (rail::Look::Waiting, true)
                    }
                    (Some(status), _) => (rail::Look::of(status.state), false),
                    // One that tells a conversation says how it is, and it
                    // says nothing when there is nothing: that is not a quiet
                    // to read as wanting its user.
                    (None, _) if chatting => (rail::Look::Idle, false),
                    (None, Some(Seen::Asking)) => (rail::Look::Waiting, true),
                    (None, Some(Seen::Working)) => (rail::Look::Working, true),
                    (None, None) if pane.attention => (rail::Look::Waiting, true),
                    (None, None) => (rail::Look::Idle, false),
                };
                let silence = self.silence_of(process, terminal.status.is_some(), pane.seen.is_some());
                let status = terminal.status.as_ref();
                // A tab of its own that is named after a seat of a rig is
                // that seat: it is called so, and the rig is where it is.
                let seat = match (&tab.root, tab.name.as_deref()) {
                    (Node::Leaf(_), Some(name)) => rigs::seat_of(&self.config.rigs, name),
                    _ => None,
                };
                agents.push(rail::Agent {
                    key: (self.machine.clone(), id),
                    name,
                    seat: seat.map(|(_, seat)| seat.to_string()),
                    place: match seat {
                        Some((rig, _)) => Some(rig.to_string()),
                        None => tab.name.clone().or_else(|| terminal.folder()),
                    },
                    look,
                    message: status.and_then(|status| status.message.clone()),
                    task: status.and_then(|status| status.task.clone()),
                    activity: status.and_then(|status| status.activity.clone()),
                    for_secs: terminal
                        .status_age()
                        .or_else(|| terminal.running_for())
                        .map_or(0, |age| age.as_secs()),
                    guessed,
                    silence,
                    subagents: status.map(|status| status.subagents.clone()).unwrap_or_default(),
                    mark: pane.mark,
                });
            }
        }
        agents
    }

    /// What a pane's screen says now, for the rail's card.
    pub fn pane_screen(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        Some(self.panes.get(&id)?.terminal.read(cx).screen_text())
    }

    /// The same, with the buttons on it marked: what a question is read from.
    pub fn pane_screen_marked(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        Some(self.panes.get(&id)?.terminal.read(cx).screen_text_marked())
    }

    /// The window says how the rail is: what its menu in the bar shows.
    pub fn set_rail_info(&mut self, info: RailInfo, cx: &mut Context<Self>) {
        if self.rail_info != info {
            self.rail_info = info;
            cx.notify();
        }
    }

    fn toggle_rail_menu(&mut self, cx: &mut Context<Self>) {
        self.rail_menu = !self.rail_menu;
        self.mark_menu = None;
        cx.notify();
    }

    // ---- marks -------------------------------------------------------------

    /// Opens the menu to mark a pane with, near where it was asked for. The
    /// keyboard goes to it, to be given back to the pane when it is closed.
    fn open_mark_menu(&mut self, pane: PaneId, at: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.panes.contains_key(&pane) {
            self.mark_menu = Some(MarkMenu { pane, at });
            self.rail_menu = false;
            window.focus(&self.mark_focus, cx);
            cx.notify();
        }
    }

    fn close_mark_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mark_menu.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// What the user marked a pane with changed: it is kept, and shown.
    fn set_mark(&mut self, id: PaneId, mark: Mark, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get_mut(&id)
            && pane.mark != mark
        {
            pane.mark = mark;
            self.touch(cx);
            cx.notify();
        }
    }

    /// What a tab tells of its panes: a disc for each, the program's logo or
    /// letters for an agent, the prompt for a shell that is none.
    fn badges(&self, leaves: &[PaneId], agents: &[rail::Agent]) -> Vec<Badge> {
        leaves
            .iter()
            .filter_map(|id| {
                let pane = self.panes.get(id)?;
                match agents.iter().find(|agent| agent.key == (self.machine.clone(), *id)) {
                    Some(agent) => Some(Badge {
                        pane: *id,
                        face: match pane.mark.glyph_path() {
                            Some(path) => widgets::Face::Glyph(path),
                            // Where discs lie over one another there is room for one letter.
                            None => own_face(Some(agent), leaves.len() > 1),
                        },
                        tint: agent.tint(),
                        // A failure that was seen is over, as far as a tab goes.
                        look: match agent.look {
                            rail::Look::Error if !pane.attention => rail::Look::Idle,
                            look => look,
                        },
                        said: {
                            let mut said = format!("{} \u{b7} {}", agent.title(), agent.look.word());
                            // What it asks, or what failed, is what the tab has to say.
                            if matches!(agent.look, rail::Look::Waiting | rail::Look::Error)
                                && let Some(message) = agent.message.as_deref().map(str::trim).filter(|message| !message.is_empty())
                            {
                                let cut: String = message.chars().take(90).collect();
                                said.push_str(&format!(": {cut}{}", if message.chars().count() > 90 { "\u{2026}" } else { "" }));
                            }
                            said
                        },
                    }),
                    // A pane that has no agent in it: a shell, in a grey that is nobody's colour
                    // until it is marked. What wants the user is a ring, as with an agent.
                    None => Some(Badge {
                        pane: *id,
                        face: widgets::Face::Glyph(pane.mark.glyph_path().unwrap_or(assets::PROMPT)),
                        tint: pane.mark.tint_rgb().unwrap_or(SHELL_GREY),
                        look: if pane.attention { rail::Look::Waiting } else { rail::Look::Idle },
                        said: if pane.attention { "Shell \u{b7} wants you".to_string() } else { "Shell".to_string() },
                    }),
                }
            })
            .collect()
    }

    /// Why the agent in a pane says nothing of how it is, when that is for the
    /// user to put right. What Cursio sets up is in the folders of the computer
    /// the agent runs on: this Mac's, or what Cursio there says of its own.
    fn silence_of(&self, process: Option<&str>, speaks: bool, seen: bool) -> Option<rail::Silence> {
        if speaks {
            return None;
        }
        let agent = crate::welcome::Agent::of_program(process?)?;
        let (_, standing) = self.standings.get(&agent)?;
        rail::silence_of(agent, standing, seen)
    }

    /// Looks at what the agents that say nothing show on their screens, and at
    /// how their folders stand with Cursio, so that the rail has something to
    /// say of them. Whether anything changed is the answer.
    fn look_at_silent_agents(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        let mut kinds: Vec<crate::welcome::Agent> = Vec::new();
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        for id in ids {
            let (terminal, silent, blind, process) = {
                let Some(pane) = self.panes.get(&id) else {
                    continue;
                };
                let terminal = pane.terminal.read(cx);
                let silent = terminal.status.is_none()
                    && terminal.exited.is_none()
                    && !terminal.lost
                    && terminal.process.as_deref().is_some_and(|process| self.is_agent(process));
                // An agent that says it is at work, and has no word for when it asks
                // (Cursor's hooks have none): its screen is read for that.
                let blind = terminal.exited.is_none()
                    && !terminal.lost
                    && terminal.status.as_ref().is_some_and(|status| status.state == AgentState::Working)
                    && terminal
                        .process
                        .as_deref()
                        .and_then(crate::welcome::Agent::of_program)
                        .is_some_and(|agent| !agent.tells_when_it_asks());
                (pane.terminal.clone(), silent, blind, terminal.process.clone())
            };
            let seen = if silent || blind { agent_sense::seen(&terminal.read(cx).screen_text()) } else { None };
            if let Some(pane) = self.panes.get_mut(&id)
                && pane.seen != seen
            {
                // It began to ask: a thing for the user to be told of, as when an
                // agent says so itself.
                if blind && seen == Some(Seen::Asking) {
                    self.asked.push(id);
                }
                pane.seen = seen;
                changed = true;
            }
            if silent
                && let Some(agent) = process.as_deref().and_then(crate::welcome::Agent::of_program)
                && !kinds.contains(&agent)
            {
                kinds.push(agent);
            }
        }
        // Another computer's folders are not looked at from here: Cursio there says how they stand.
        if self.machine.is_some() {
            self.look_over_there(kinds, cx);
            return changed;
        }
        for agent in kinds {
            let stale = self.standings.get(&agent).is_none_or(|(at, _)| at.elapsed() >= STANDING_EVERY);
            if !stale {
                continue;
            }
            let now = crate::welcome::standing_running(agent);
            if self.standings.get(&agent).is_none_or(|(_, before)| *before != now) {
                changed = true;
            }
            self.standings.insert(agent, (Instant::now(), now));
        }
        changed
    }

    /// How the agents that say nothing stand with Cursio on the computer this
    /// is of: asked of Cursio there (`cursio hooks look`, which changes
    /// nothing), as often as a thing over ssh may be, and not while it is being
    /// asked. The agents that are running are said to be there, so that their
    /// programs need not be found on the path of a shell that is not theirs.
    /// An older Cursio there cannot say, and then nothing is offered.
    fn look_over_there(&mut self, kinds: Vec<crate::welcome::Agent>, cx: &mut Context<Self>) {
        if kinds.is_empty() || self.looking_there.is_some() {
            return;
        }
        let stale = kinds
            .iter()
            .any(|agent| self.standings.get(agent).is_none_or(|(at, _)| at.elapsed() >= STANDING_THERE_EVERY));
        if !stale {
            return;
        }
        let Some(machine) = self
            .machine
            .as_deref()
            .and_then(|name| self.config.machines.iter().find(|known| known.name == name))
            .cloned()
        else {
            return;
        };
        let mut args = vec!["hooks".to_string(), "look".to_string()];
        args.extend(kinds.iter().map(|agent| agent.word().to_string()));
        self.looking_there = Some(cx.spawn(async move |this, cx| {
            let told = cx.background_executor().spawn(async move { crate::remote::exec(&machine, &args, false) }).await;
            let _ = this.update(cx, |this, cx| {
                this.looking_there = None;
                let now = Instant::now();
                let entries = match told {
                    Ok(done) if done.code == 0 => crate::welcome::parse_lines(&done.stdout),
                    _ => Vec::new(),
                };
                if entries.is_empty() {
                    // It could not say (an older Cursio, or no answer): nothing is offered for what is not known, and it is asked again later.
                    for agent in kinds {
                        let cannot = crate::welcome::Standing::Trouble("it could not be asked".to_string());
                        this.standings.insert(agent, (now, cannot));
                    }
                } else {
                    for entry in entries {
                        this.standings.insert(entry.agent, (now, entry.standing));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// The user asked for the agent in a pane to be set up, so that it says
    /// how it is. What was done, or what went wrong, is said in the pane.
    pub fn set_up_pane(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let agent = self
            .panes
            .get(&id)
            .and_then(|pane| pane.terminal.read(cx).process.clone())
            .as_deref()
            .and_then(crate::welcome::Agent::of_program);
        let Some(agent) = agent else {
            return;
        };
        if let Some(name) = self.machine.clone() {
            self.set_up_over_there(id, agent, name, cx);
            return;
        }
        let (_, problem) = crate::welcome::set_up(agent);
        // How it stands is looked at again at once.
        self.standings.remove(&agent);
        self.look_at_silent_agents(cx);
        match problem {
            Some(problem) => self.say_for(id, problem, true, TROUBLED, cx),
            None => {
                let text = format!("Set up. {} says how it is from its next start", agent.title());
                self.say_for(id, text, false, SETTLED, cx);
            }
        }
        cx.notify();
    }

    /// The same for an agent on another computer: Cursio there puts its hooks
    /// into the agent's settings there (`cursio hooks install`), and what it
    /// says of that is said in the pane. Only a click gets here.
    fn set_up_over_there(&mut self, id: PaneId, agent: crate::welcome::Agent, name: String, cx: &mut Context<Self>) {
        let Some(machine) = self.config.machines.iter().find(|known| known.name == name).cloned() else {
            let text = format!("{name} is not among the computers of the settings any more");
            self.say_for(id, text, true, TROUBLED, cx);
            return;
        };
        let args = vec!["hooks".to_string(), "install".to_string(), agent.word().to_string()];
        cx.spawn(async move |this, cx| {
            let told = cx.background_executor().spawn(async move { crate::remote::exec(&machine, &args, false) }).await;
            let _ = this.update(cx, |this, cx| {
                // How it stands is looked at again at once.
                this.standings.remove(&agent);
                match told {
                    Ok(done) if done.code == 0 => {
                        let text = format!("Set up on {name}. {} says how it is from its next start", agent.title());
                        this.say_for(id, text, false, SETTLED, cx);
                    }
                    Ok(done) => {
                        let said = [done.stderr.as_str(), done.stdout.as_str()]
                            .into_iter()
                            .flat_map(str::lines)
                            .map(str::trim)
                            .find(|line| !line.is_empty())
                            .unwrap_or("it did not say why")
                            .to_string();
                        this.say_for(id, said, true, TROUBLED, cx);
                    }
                    Err(why) => this.say_for(id, why.to_string(), true, TROUBLED, cx),
                }
                this.look_at_silent_agents(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Answers an agent with words. They are typed in as a paste, and sent a
    /// moment later: a program that is shown a paste and a Return together
    /// takes the Return for a part of the paste.
    pub fn reply_to(&mut self, id: PaneId, text: &str, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        terminal.update(cx, |terminal, cx| {
            terminal.paste(&text);
            // Answering is moving on from whatever the agent said.
            terminal.acknowledge(cx);
        });
        let terminal = terminal.downgrade();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(REPLY_DELAY).await;
            let _ = terminal.update(cx, |terminal, _| terminal.input(&b"\r"[..]));
        })
        .detach();
    }

    /// Presses keys in a pane one after another, as a person would: a menu
    /// that is read one key at a time would take them all at once for one.
    pub fn press_in(&mut self, id: PaneId, keys: Vec<Press>, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.downgrade()) else {
            return;
        };
        cx.spawn(async move |_, cx| {
            for (at, key) in keys.into_iter().enumerate() {
                if at > 0 {
                    cx.background_executor().timer(KEY_DELAY).await;
                }
                let sent = terminal.update(cx, |terminal, cx| {
                    let application = terminal.mode().contains(alacritty_terminal::term::TermMode::APP_CURSOR);
                    terminal.input(key.bytes(application));
                    terminal.acknowledge(cx);
                });
                if sent.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// The user has seen what an agent said: it is no longer news.
    pub fn clear_status(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.attention = false;
            pane.terminal.update(cx, |terminal, cx| terminal.acknowledge(cx));
        }
        self.report_attention(cx);
        cx.notify();
    }

    /// Moves the keyboard to the focused pane of the current tab.
    fn focus_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.focused_pane() {
            let focus = pane.focus_handle(cx);
            window.focus(&focus, cx);
        }
        // What is in front now has its history back at once.
        self.tune_history(cx);
    }

    /// Has the terminals of tabs that were in the background for a while let
    /// go of most of their history (a wide terminal's ten thousand lines are
    /// tens of megabytes, and the server holds them as well), and gives it
    /// back to the ones that are in front.
    fn tune_history(&mut self, cx: &mut Context<Self>) {
        let shown = self.tabs.get(self.active).map(|tab| tab.root.leaves()).unwrap_or_default();
        let after = light_after();
        let now = Instant::now();
        let mut let_go = false;
        for (id, pane) in self.panes.iter_mut() {
            if shown.contains(id) {
                pane.hidden_since = None;
                pane.terminal.update(cx, |terminal, _| terminal.restore());
            } else {
                let since = *pane.hidden_since.get_or_insert(now);
                if now.duration_since(since) >= after {
                    let_go |= pane.terminal.update(cx, |terminal, _| terminal.lighten());
                }
            }
        }
        if let_go {
            crate::memory::give_back();
        }
    }

    /// Notices which pane the keyboard is really in: a click focuses a
    /// terminal on its own, and focus events are not delivered to a window
    /// that is not the active one.
    fn sync_focus(&mut self, window: &Window, cx: &gpui_kit::App) -> bool {
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        // Whatever rang is in front of the user now.
        if notify::window_active(window) && self.in_front
            && let Some(pane) = self.panes.get_mut(&tab.focused) {
                pane.attention = false;
            }
        let focused = tab.root.leaves().into_iter().find(|id| {
            self.panes
                .get(id)
                .is_some_and(|pane| pane.focus_handle(cx).is_focused(window))
        });
        match focused {
            Some(id) if self.tabs[self.active].focused != id => {
                self.tabs[self.active].focused = id;
                true
            }
            _ => false,
        }
    }

    fn note_focus(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.root.contains(id))
            && tab.focused != id {
                tab.focused = id;
                self.touch(cx);
                cx.notify();
            }
    }

    /// A program in the pane began to tell a conversation, or stopped: the conversation is shown, or the
    /// screen is back.
    fn chat_changed(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let (has, had) = match self.panes.get(&id) {
            Some(pane) => (pane.terminal.read(cx).chat().is_some(), pane.chat.is_some()),
            None => return,
        };
        let here = self.tabs.get(self.active).is_some_and(|tab| tab.focused == id);
        if has && !had {
            let theme = self.theme;
            let mono = SharedString::from(self.config.font.family.clone());
            let terminal = self.panes[&id].terminal.clone();
            let both = terminal
                .read(cx)
                .chat()
                .is_some_and(|chat| crate::sessions::Product::named(&chat.who).is_some());
            let local = self.machine.is_none();
            let chat = cx.new(|cx| ChatView::new(terminal, theme, mono, local, window, cx));
            let focused = cx.subscribe(&chat, move |this, _, event: &ChatEvent, cx| match event {
                ChatEvent::Focused => this.note_focus(id, cx),
            });
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat = Some(chat);
                // Its screen is Cursio's own program talking; the agent's is one switch away (see `switch_form`).
                pane.chat_shown = !self.screen_first || both;
                pane._subscriptions.push(focused);
            }
            // The keyboard goes where it will be wanted: to say something to the agent.
            if here {
                self.focus_current(window, cx);
            }
        } else if !has && had {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.chat = None;
            }
            if here {
                self.focus_current(window, cx);
            }
        }
        cx.notify();
    }

    /// The conversation is shown, or the screen of the program: what the pane's two words at the top say.
    fn show_chat(&mut self, id: PaneId, chat: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        if pane.chat.is_none() || pane.chat_shown == chat {
            return;
        }
        pane.chat_shown = chat;
        // What was chosen is what the next pane that tells a conversation will show.
        self.screen_first = !chat;
        self.touch(cx);
        self.focus_pane(id, window, cx);
    }

    /// What the agent of a pane can be switched to, when it can: the ones that are in a form of their own and
    /// can go back to a session in the other one (see `sessions::Product`).
    fn switch_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Switch> {
        use crate::sessions::Product;
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost || terminal.reconnecting {
            return None;
        }
        let (product, from, working) = match terminal.chat() {
            // A conversation, told by `cursio acp`: its agent is what it says it is.
            Some(chat) => (Product::named(&chat.who)?, Form::Chat, chat.working.is_some()),
            // The agent in its own screen: it is the program in front, or says what it is.
            None => {
                let product = terminal
                    .process
                    .as_deref()
                    .and_then(Product::named)
                    .or_else(|| terminal.status.as_ref().and_then(|status| status.agent.as_deref()).and_then(Product::named))?;
                let busy = terminal
                    .status
                    .as_ref()
                    .is_some_and(|status| matches!(status.state, AgentState::Working | AgentState::Waiting))
                    || pane.seen.is_some();
                (product, Form::Terminal, busy)
            }
        };
        Some(Switch {
            product,
            from,
            session: terminal.session().map(str::to_string),
            working,
            cwd: terminal.cwd.clone(),
        })
    }

    /// What the agent of a pane is turned to by the two words at the top of it, when it has them.
    fn form_to_switch_to(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Form> {
        self.switch_of(id, cx).map(|switch| switch.from.other())
    }

    /// Puts the agent of a pane in its other form: its own screen, or a conversation. It goes back to the session
    /// it is in (the agent says which: see `Terminal::session`), so what was said is there, and the agent goes on
    /// from it; with no session yet, the other form starts anew. A turn that is going on is broken off, which
    /// the user is asked once: the same ask again, in a few seconds, does it.
    fn switch_form(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(switch) = self.switch_of(id, cx) else {
            return;
        };
        if switch.working && !self.switching.is_some_and(|(pane, at)| pane == id && at.elapsed() < SWITCH_CONFIRM) {
            self.switching = Some((id, Instant::now()));
            self.say_for(
                id,
                format!(
                    "{} is at work. Switch to the {} again to break it off and go on from where it is.",
                    switch.product.name(),
                    switch.from.other().word(),
                ),
                false,
                SWITCH_CONFIRM,
                cx,
            );
            return;
        }
        self.switching = None;
        let session = switch.session.as_deref();
        let command = match switch.from.other() {
            Form::Chat => switch.product.chat(session),
            Form::Terminal => switch.product.terminal(session),
        };
        let Some(command) = command else {
            return;
        };
        self.replace_pane(id, format!("{command}\r"), switch.cwd, switch.session.clone(), window, cx);
    }

    /// A new pane, with `input` typed into its shell, in the place of this one: the same tab, the same room, the
    /// same neighbours, the same mark, and the keyboard where it was. The old one is ended.
    fn replace_pane(
        &mut self,
        id: PaneId,
        input: String,
        cwd: Option<PathBuf>,
        session: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.tabs.iter().position(|tab| tab.root.contains(id)) else {
            return;
        };
        let (mark, project) = match self.panes.get(&id) {
            Some(pane) => (pane.mark, pane.project.clone()),
            None => return,
        };
        // The old one goes first: a session is not to be in two agents at once.
        self.drop_pane(id, cx);
        let new = self.spawn_pane(cwd, Some(input), window, cx);
        if let Some(created) = self.panes.get_mut(&new) {
            created.mark = mark;
            created.project = project;
            // It goes back to a session that is known, and the pane knows it before the agent says so: the way back
            // to the other form is there from the first moment.
            if let Some(session) = session {
                created.terminal.update(cx, |terminal, _| terminal.resumes(session));
            }
        }
        let tab = &mut self.tabs[ix];
        tab.root.replace(id, new);
        if tab.focused == id {
            tab.focused = new;
        }
        self.card_moved(id, new);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    pub fn focus_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.root.contains(id) {
                tab.focused = id;
            }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    fn bell(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.attend(id, Kind::Bell, None, None, window, cx);
        let in_view = self
            .tabs
            .get(self.active)
            .is_some_and(|tab| tab.root.contains(id));
        if in_view && self.config.terminal.visual_bell {
            self.flash(id, cx);
        }
        cx.notify();
    }

    // ---- telling the user ----------------------------------------------------

    /// Whether the user is looking at this pane right now.
    fn watched(&self, id: PaneId, window: &Window) -> bool {
        notify::window_active(window)
            && self.in_front
            && self
                .tabs
                .get(self.active)
                .is_some_and(|tab| tab.focused == id)
    }

    fn is_agent(&self, process: &str) -> bool {
        self.candidates.iter().any(|agent| agent.binaries().contains(&process))
    }

    /// What a program is called when something is said about it: an agent
    /// by its name, anything else as it was started.
    fn program_name(&self, program: &str) -> String {
        self.candidates
            .iter()
            .find(|agent| agent.binaries().contains(&program))
            .map_or_else(|| program.to_string(), |agent| agents::plain(&agent.name).to_string())
    }

    // ---- agents that are not known by name -----------------------------------

    /// The program in front of a pane, when it could be an agent that Cursio
    /// does not know by name: not a shell, not an agent that is followed
    /// already, and a name that can be written in the config.
    fn unknown_program(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        if terminal.exited.is_some() || terminal.lost {
            return None;
        }
        let program = terminal.process.as_deref()?;
        (!is_shell(program) && !self.is_agent(program) && agent_sense::teachable(program))
            .then(|| program.to_string())
    }

    /// Looks at what the programs in the panes show, to tell an agent that is
    /// not known by name. It only ever suggests.
    fn look_for_unknown_agents(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        for id in ids {
            let program = self.unknown_program(id, cx).filter(|program| {
                !agent_sense::never(program) && !self.not_agents.contains(program)
            });
            let Some(pane) = self.panes.get_mut(&id) else {
                continue;
            };
            let terminal = pane.terminal.clone();
            // An agent that says what it is needs no guessing at, and a
            // command that is over in a moment is not one.
            let program = program.filter(|_| {
                let terminal = terminal.read(cx);
                terminal.status.is_none() && terminal.running_for().is_some_and(|ran| ran >= SENSE_AFTER)
            });
            changed |= pane.sense.look(program.as_deref(), || terminal.read(cx).screen_text());
        }
        if changed {
            cx.notify();
        }
    }

    /// The program of a pane that looks like an agent Cursio could follow,
    /// when the user has not said no.
    fn suggestion(&self, id: PaneId) -> Option<String> {
        let program = self.panes.get(&id)?.sense.seems()?;
        (!self.not_agents.contains(program) && !self.is_agent(program)).then(|| program.to_string())
    }

    /// The user said that a program is an agent: it is written in the config,
    /// where the agents to follow are, and followed from then on.
    fn teach(&mut self, program: &str, id: PaneId, cx: &mut Context<Self>) {
        let name = agents::title_of(program);
        match config_edit::save(&[Change::AddProgram(program.to_string())]) {
            Ok(_) => {
                cx.emit(WorkspaceEvent::ConfigChanged);
                self.say(id, format!("Tracking {name}"), false, cx);
            }
            Err(error) => {
                eprintln!("cursio: {error}");
                self.say(id, "Could not save to the config".to_string(), true, cx);
            }
        }
    }

    /// The user said that a program is no agent, whatever it looks like.
    fn not_an_agent(&mut self, program: &str, cx: &mut Context<Self>) {
        self.not_agents.insert(program.to_string());
        cx.notify();
    }

    /// What a pane is called when something is said about it: the name of
    /// its tab, else the agent it runs, else what the tab would say.
    fn pane_name(&self, id: PaneId, cx: &gpui_kit::App) -> String {
        if let Some(name) = self
            .tabs
            .iter()
            .find(|tab| tab.root.contains(id))
            .and_then(|tab| tab.name.clone())
        {
            return name;
        }
        let Some(pane) = self.panes.get(&id) else {
            return "Terminal".to_string();
        };
        let terminal = pane.terminal.read(cx);
        match terminal.process.as_deref() {
            Some(process) if !is_shell(process) => self.program_name(process),
            _ => terminal.heading(),
        }
    }

    /// The words of a notification about a pane.
    fn note(
        &self,
        id: PaneId,
        kind: Kind,
        title: Option<String>,
        text: Option<String>,
        cx: &gpui_kit::App,
    ) -> Note {
        let title = title.unwrap_or_else(|| self.pane_name(id, cx));
        let title = match &self.machine {
            Some(machine) => format!("{machine} \u{b7} {title}"),
            None => title,
        };
        let folder = self
            .panes
            .get(&id)
            .and_then(|pane| pane.terminal.read(cx).folder());
        let with_folder = |text: String| match &folder {
            Some(folder) => format!("{text} \u{b7} {folder}"),
            None => text,
        };
        let body = match (kind, text) {
            (Kind::Message, Some(text)) => text,
            (Kind::Bell, _) => with_folder("Needs your attention".to_string()),
            (Kind::Waiting, Some(text)) => with_folder(text),
            (Kind::Waiting, None) => with_folder("Waiting for you".to_string()),
            (Kind::Failed, Some(text)) => with_folder(text),
            (Kind::Failed, None) => with_folder("Stopped with an error".to_string()),
            (Kind::Finished, Some(text)) => with_folder(text),
            (_, text) => text.unwrap_or_default(),
        };
        Note {
            machine: self.machine.clone(),
            pane: id,
            kind,
            title,
            body,
        }
    }

    /// Something happened in a pane that wants a look. If nobody is watching
    /// it, it is marked; if the window is away, the system is told as well.
    fn attend(
        &mut self,
        id: PaneId,
        kind: Kind,
        title: Option<String>,
        text: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.watched(id, window) {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.attention = true;
            }
            self.report_attention(cx);
        }
        let settings = &self.config.notifications;
        let wanted = settings.enabled
            && match kind {
                Kind::Bell => settings.bell,
                Kind::Message => settings.programs,
                Kind::Finished | Kind::Waiting | Kind::Failed => true,
            };
        if wanted && !notify::window_active(window) {
            let note = self.note(id, kind, title, text, cx);
            cx.emit(WorkspaceEvent::Notify(note));
        }
        cx.notify();
    }

    /// An agent in a pane said how it is (see `hooks`). Waiting, done and
    /// failing want a look; going on with the work does not.
    fn status_changed(
        &mut self,
        id: PaneId,
        _was: Option<AgentState>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(status) = self
            .panes
            .get(&id)
            .and_then(|pane| pane.terminal.read(cx).status.clone())
        else {
            cx.notify();
            return;
        };
        match status.state {
            AgentState::Waiting => {
                self.attend(id, Kind::Waiting, None, status.message, window, cx);
            }
            AgentState::Done => {
                let text = status.message.unwrap_or_else(|| "Done".to_string());
                self.attend(id, Kind::Finished, None, Some(text), window, cx);
            }
            AgentState::Error => {
                self.attend(id, Kind::Failed, None, status.message, window, cx);
            }
            AgentState::Working => {
                // Answered, or on to the next thing: nothing is wanted now.
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.attention = false;
                }
                self.report_attention(cx);
            }
        }
        cx.notify();
    }

    /// The program that was in the foreground ended.
    fn finished(
        &mut self,
        id: PaneId,
        program: &str,
        took: Duration,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let settings = &self.config.notifications;
        if !settings.enabled
            || settings.finished_after == 0
            || took < Duration::from_secs(settings.finished_after)
        {
            return;
        }
        let text = format!("Finished after {}", notify::how_long(took));
        let title = self.program_name(program);
        self.attend(id, Kind::Finished, Some(title), Some(text), window, cx);
    }

    /// Starts looking, now and then, for agents that have gone quiet.
    fn start_listening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let idle = self.config.notifications.agent_idle;
        let every = Duration::from_millis(if idle == 0 { 1000 } else { (idle * 500).clamp(250, 1000) });
        self._quiet = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(every).await;
                let looked = this.update_in(cx, |this, window, cx| this.look_for_quiet(window, cx));
                if looked.is_err() {
                    break;
                }
            }
        }));
        let mut news = self.session.news();
        self._news = Some(cx.spawn_in(window, async move |this, cx| {
            use futures::StreamExt as _;
            while let Some(news) = news.next().await {
                if this
                    .update_in(cx, |this, window, cx| this.on_news(news, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// Something happened to the panes that this window did not do: the
    /// command line started one, named one, or closed one.
    fn on_news(&mut self, news: News, window: &mut Window, cx: &mut Context<Self>) {
        match news {
            News::Appeared(info) => self.adopt(&info, window, cx),
            News::Named { pane, name } => {
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|tab| matches!(tab.root, Node::Leaf(only) if only == pane))
                {
                    tab.name = name;
                    self.touch(cx);
                    cx.notify();
                }
            }
            News::Gone(pane) => self.close_pane_by_id(pane, window, cx),
        }
    }

    /// A pane that was started from outside gets a tab of its own, behind
    /// the one in front: whoever started it did not ask for the window.
    fn adopt(&mut self, info: &PaneInfo, window: &mut Window, cx: &mut Context<Self>) {
        if self.panes.contains_key(&info.id) {
            return;
        }
        if info.exited == Some(0) {
            self.session.request(&Request::Close { pane: info.id });
            return;
        }
        let pane = self.attach_pane(info, window, cx);
        let id = self.next_tab;
        self.next_tab += 1;
        self.tabs.push(Tab {
            id,
            root: Node::Leaf(pane),
            focused: pane,
            name: info.name.clone(),
            pinned: None,
        });
        self.touch(cx);
        cx.notify();
    }

    /// An agent that worked for a while and has stopped printing is done, or
    /// waiting for an answer.
    fn look_for_quiet(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.tune_history(cx);
        self.look_for_unknown_agents(cx);
        if self.look_at_silent_agents(cx) {
            cx.notify();
        }
        for id in std::mem::take(&mut self.asked) {
            if self.panes.contains_key(&id) {
                self.attend(id, Kind::Waiting, None, None, window, cx);
            }
        }
        // An agent that said it was at work, and went silent, was stopped.
        let at_work: Vec<Entity<Terminal>> = self
            .panes
            .values()
            .filter(|pane| pane.terminal.read(cx).status.is_some())
            .map(|pane| pane.terminal.clone())
            .collect();
        for terminal in at_work {
            terminal.update(cx, |terminal, cx| terminal.forget_stale(STALE_WORK, cx));
        }
        let settings = &self.config.notifications;
        if !settings.enabled || settings.agent_idle == 0 {
            return;
        }
        let quiet = Duration::from_secs(settings.agent_idle);
        let work = quiet.min(Duration::from_secs(3));
        let agents: Vec<(PaneId, Entity<Terminal>)> = self
            .panes
            .iter()
            .filter(|(_, pane)| {
                let terminal = pane.terminal.read(cx);
                // An agent that says how it is needs no guessing at.
                terminal.status.is_none()
                    && terminal
                        .process
                        .as_deref()
                        .is_some_and(|process| self.is_agent(process))
            })
            .map(|(id, pane)| (*id, pane.terminal.clone()))
            .collect();
        for (id, terminal) in agents {
            if terminal.update(cx, |terminal, _| terminal.went_quiet(quiet, work)) {
                self.attend(id, Kind::Waiting, None, None, window, cx);
            }
        }
    }

    /// What a pane wants of the user, if anything: lower is more pressing. An
    /// agent that waits comes first, then one that failed, then whatever
    /// else rang or finished and has not been looked at.
    fn urgency(&self, id: PaneId, cx: &gpui_kit::App) -> Option<u8> {
        let pane = self.panes.get(&id)?;
        match pane.terminal.read(cx).status.as_ref().map(|status| status.state) {
            Some(AgentState::Waiting) => Some(0),
            Some(AgentState::Error) => Some(1),
            _ => pane.attention.then_some(2),
        }
    }

    /// Goes to the next pane that wants a look, the most pressing first and
    /// the nearest after the tab in front among equals.
    pub fn next_attention(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.tabs.len();
        if count == 0 {
            return;
        }
        let mut best: Option<(u8, usize, PaneId)> = None;
        // Starting after this tab, round to this one, which comes last.
        for step in 1..=count {
            let ix = (self.active + step) % count;
            for id in self.tabs[ix].root.leaves() {
                // The pane in front, which the user is looking at, is not
                // what is wanted; another pane of its tab may be.
                if ix == self.active && id == self.tabs[ix].focused {
                    continue;
                }
                if let Some(urgency) = self.urgency(id, cx)
                    && best.is_none_or(|(most, _, _)| urgency < most) {
                        best = Some((urgency, step, id));
                    }
            }
        }
        if let Some((_, _, id)) = best {
            self.reveal(id, window, cx);
        }
    }

    /// Brings a pane in front of the user, as when its notification is
    /// clicked.
    pub fn reveal(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tabs.iter().position(|tab| tab.root.contains(id)) else {
            return false;
        };
        self.active = ix;
        self.tabs[ix].focused = id;
        self.scroll_to_tab(ix);
        self.drag = None;
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.attention = false;
        }
        self.report_attention(cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        true
    }

    /// Lights the pane up for a moment, so that a bell is not missed by
    /// someone with the sound off. A pane that is still flashing from the
    /// last bell is left to finish: a program ringing in a loop must not
    /// strobe.
    pub fn flash(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        if pane.flash.is_some() {
            return;
        }
        self.flashes += 1;
        let flash = self.flashes;
        pane.flash = Some(flash);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(pane) = this.panes.get_mut(&id)
                    && pane.flash == Some(flash) {
                        pane.flash = None;
                        cx.notify();
                    }
            });
        })
        .detach();
    }

    /// Says, for a moment, that something was copied: with a copy that
    /// happens on its own, a person would not know otherwise.
    fn note_copy(&mut self, id: PaneId, chars: usize, cx: &mut Context<Self>) {
        let mut said = if chars > 1 { format!("Copied {chars} characters") } else { "Copied".to_string() };
        // Something worth copying is often something to ask about: the first
        // few times, with an agent to ask, the note says how.
        if chars >= ASK_HINT_FROM
            && self.ask_hints < ASK_HINTS
            && let Some(asked) = match self.who(cx).0 {
                Who::Here(name) | Who::One(name) => Some(name),
                Who::Many => Some("an agent".to_string()),
                Who::Nobody => None,
            }
        {
            self.ask_hints += 1;
            said.push_str(&format!(" \u{b7} \u{21e7}\u{2318}A asks {asked}"));
            self.say_for(id, said, false, SETTLED, cx);
            return;
        }
        self.say(id, said, false, cx);
    }

    /// Says something in the corner of a pane, for a moment.
    fn say(&mut self, id: PaneId, text: String, bad: bool, cx: &mut Context<Self>) {
        self.say_for(id, text, bad, NOTED, cx);
    }

    /// Says something about the whole window, in the corner of the pane that
    /// has the keyboard: that the settings were taken up, or what is wrong
    /// with them.
    pub fn say_here(&mut self, text: String, bad: bool, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        self.say_for(id, text, bad, if bad { TROUBLED } else { SETTLED }, cx);
    }

    fn say_for(&mut self, id: PaneId, text: String, bad: bool, lasts: Duration, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        self.notes += 1;
        let which = self.notes;
        pane.note = Some(PaneNote { id: which, text, bad, lasts });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(lasts).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(pane) = this.panes.get_mut(&id)
                    && pane.note.as_ref().is_some_and(|now| now.id == which)
                {
                    pane.note = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn pane_exited(&mut self, id: PaneId, code: i32, window: &mut Window, cx: &mut Context<Self>) {
        // A shell that dies at once has something to say; leave it on screen.
        let young = self
            .panes
            .get(&id)
            .is_some_and(|pane| pane.started.elapsed() < Duration::from_secs(2));
        if code != 0 && young {
            cx.notify();
            return;
        }
        self.close_pane_by_id(id, window, cx);
    }

    fn split(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        self.split_with(axis, None, window, cx);
    }

    /// Splits the focused pane; the new shell is handed `input` as soon as
    /// it is up, as if it had been typed.
    fn split_with(
        &mut self,
        axis: Axis,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        let cwd = self.current_directory(cx);
        let new = self.spawn_pane(cwd, input, window, cx);
        let tab = &mut self.tabs[self.active];
        tab.root.split(target, new, axis);
        tab.focused = new;
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    fn close_pane_by_id(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| tab.root.contains(id)) else {
            return;
        };
        let order = self.tabs[ix].root.leaves();
        let position = order.iter().position(|pane| *pane == id).unwrap_or(0);
        let root = std::mem::replace(&mut self.tabs[ix].root, Node::Leaf(id));
        match root.remove(id) {
            Some(rest) => {
                let tab = &mut self.tabs[ix];
                tab.root = rest;
                if tab.focused == id {
                    // The pane that was after it, else the one before.
                    let remaining = tab.root.leaves();
                    tab.focused = order
                        .iter()
                        .skip(position + 1)
                        .chain(order.iter().take(position).rev())
                        .copied()
                        .find(|pane| remaining.contains(pane))
                        .unwrap_or(remaining[0]);
                }
            }
            None => {
                self.tabs.remove(ix);
                if self.tabs.is_empty() {
                    self.drop_pane(id, cx);
                    cx.emit(WorkspaceEvent::Emptied);
                    return;
                }
                if self.active > ix || self.active >= self.tabs.len() {
                    self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
                }
            }
        }
        self.drop_pane(id, cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    fn close_tab_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(ix);
        for pane in tab.root.leaves() {
            self.drop_pane(pane, cx);
        }
        if self.tabs.is_empty() {
            cx.emit(WorkspaceEvent::Emptied);
            return;
        }
        if ix < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    fn select_tab_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.tabs.len() && ix != self.active {
            // A tab that is folded away is gone to by unfolding its project.
            if let Some(root) = self.tab_root_at(ix) {
                self.folded.remove(&root);
            }
            self.active = ix;
            self.scroll_to_tab(ix);
            self.drag = None;
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
        }
    }

    fn step_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        // The tabs that are folded away are not stepped through: they are one chip, to click.
        let shown: Vec<bool> = (0..self.tabs.len()).map(|ix| !self.tab_folded(ix)).collect();
        let ix = tabs::step(&shown, self.active, delta);
        self.select_tab_at(ix, window, cx);
    }

    fn step_pane(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let order = tab.root.leaves();
        let current = order.iter().position(|pane| *pane == tab.focused).unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(order.len() as isize) as usize;
        self.focus_pane(order[next], window, cx);
    }

    fn move_focus(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if let Some(next) = layout::neighbour(&self.layout, tab.focused, direction) {
            self.focus_pane(next, window, cx);
        }
    }

    // ---- naming and moving tabs -------------------------------------------

    /// What a tab says: the name it was given, or else what runs in it and
    /// the folder it is in.
    fn tab_label(&self, ix: usize, cx: &gpui_kit::App) -> (String, Option<String>) {
        let Some(tab) = self.tabs.get(ix) else {
            return Default::default();
        };
        if let Some(name) = &tab.name {
            return (name.clone(), None);
        }
        self.panes
            .get(&tab.focused)
            .map(|pane| {
                let terminal = pane.terminal.read(cx);
                let name = terminal.heading();
                let folder = terminal.folder().filter(|folder| *folder != name);
                (name, folder)
            })
            .unwrap_or_default()
    }

    /// Puts a field where the tab's name is, with the name selected so that
    /// typing replaces it. Enter keeps what was typed, Escape does not, and
    /// so does clicking elsewhere; an empty name gives the tab back its
    /// automatic one.
    fn start_rename(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let id = tab.id;
        if self.renaming.as_ref().is_some_and(|renaming| renaming.tab == id) {
            return;
        }
        // One at a time.
        self.finish_rename(true, false, window, cx);
        let current = self.tab_label(ix, cx).0;
        self.select_tab_at(ix, window, cx);

        let theme = self.theme;
        let field = cx.new(|cx| {
            let mut field = Field::new("Name this tab", theme, 12.5, window, cx);
            field.preset(&current, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.renaming = Some(Renaming { tab: id, field });
        self.scroll_to_tab(ix);
        cx.notify();
    }

    /// Ends the renaming, keeping the name or not. When it was ended with
    /// the keyboard the terminal gets the keyboard back; when it was ended
    /// by a click elsewhere, that click has already decided where it is.
    fn finish_rename(&mut self, keep: bool, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        if keep {
            let typed = renaming.field.read(cx).text().to_string();
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == renaming.tab) {
                tab.name = tabs::clean_name(&typed);
            }
            self.touch(cx);
        }
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Puts the tabs of one project side by side, the projects in the order
    /// their first tab is in. The tab in front stays in front.
    fn group_tabs(&mut self, cx: &mut Context<Self>) {
        let order = {
            let projects: Vec<Option<&Path>> =
                self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            tabs::grouped_order(&projects)
        };
        if order.iter().enumerate().all(|(now, was)| now == *was) {
            return;
        }
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let mut old: Vec<Option<Tab>> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
        self.tabs = order.iter().filter_map(|ix| old[*ix].take()).collect();
        self.active = front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(0);
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
    }

    /// Carries the tab with this id to the place `to`; the one in front stays
    /// in front.
    fn move_tab(&mut self, id: u64, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if tabs::move_item(&mut self.tabs, from, to) {
            self.active = tabs::follow(self.active, from, to);
            self.scroll_to_tab(self.active);
            self.touch(cx);
            cx.notify();
        }
    }

    /// Pins the tab with this id to a project (or lets it go): the project it is grouped under, whatever its
    /// shell does.
    fn set_pin(&mut self, id: u64, root: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if tab.pinned != root {
            tab.pinned = root;
            self.touch(cx);
            cx.notify();
        }
    }

    /// A tab carried onto the tab at `to`: it goes there, and among the tabs of another project it is pinned to
    /// that one (carried back to its own, or to tabs that are in none, it is let go of).
    fn drop_tab_on(&mut self, id: u64, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let pin = {
            let carried = &self.tabs[from];
            let natural = self.tab_project(carried).map(|found| found.root.as_path());
            let target = self.tabs.get(to).and_then(|tab| self.tab_group(tab));
            tabs::pin_after_drop(carried.pinned.as_deref(), natural, target)
        };
        self.move_tab(id, to, cx);
        self.set_pin(id, pin, cx);
    }

    /// A tab carried onto the chip of a project's folded tabs: it joins them, after the last of them, pinned to
    /// the project.
    fn drop_tab_on_project(&mut self, id: u64, root: &Path, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let (at, pin) = {
            let groups: Vec<Option<&Path>> = self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let carried = &self.tabs[from];
            let natural = self.tab_project(carried).map(|found| found.root.as_path());
            (tabs::place_in(&groups, from, root), tabs::pin_after_drop(carried.pinned.as_deref(), natural, Some(root)))
        };
        self.move_tab(id, at, cx);
        self.set_pin(id, pin, cx);
    }

    /// Pins the tab in front to the project it is grouped under: it stays among that project's tabs when its
    /// shell goes to another folder.
    fn pin_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        match self.tab_group(tab).map(Path::to_path_buf) {
            Some(root) => {
                let name = projects::name_of(&root);
                self.set_pin(id, Some(root), cx);
                self.say_here(format!("Pinned to {name}: it stays among that project's tabs"), false, cx);
            }
            None => self.say_here("This tab is not in a project: there is nothing to pin it to".to_string(), true, cx),
        }
    }

    /// Lets the tab in front go of the project it was pinned to: it goes with the project its shell is in.
    fn unpin_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        if tab.pinned.is_none() {
            self.say_here("This tab is not pinned".to_string(), true, cx);
            return;
        }
        self.set_pin(id, None, cx);
        self.say_here("Unpinned: it goes with the project its shell is in".to_string(), false, cx);
    }

    // ---- what is kept for next time -----------------------------------------

    /// Notes that the arrangement changed; it is written out a moment later,
    /// once, however many changes there were.
    fn touch(&mut self, cx: &mut Context<Self>) {
        if !self.persist || self.save_task.is_some() {
            return;
        }
        self.save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = this.update(cx, |this, cx| {
                this.save_task = None;
                this.save_now(cx);
            });
        }));
    }

    fn state(&self, cx: &gpui_kit::App) -> State {
        let cwd_of = |id: PaneId| -> Option<String> {
            let terminal = self.panes.get(&id)?.terminal.read(cx);
            terminal.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned())
        };
        State {
            server_id: self.session.server_id(),
            active: self.active,
            tabs: self
                .tabs
                .iter()
                .map(|tab| TabState {
                    root: tab.root.to_state(&cwd_of),
                    focused: tab.focused,
                    name: tab.name.clone(),
                    pinned: tab.pinned.as_ref().map(|root| root.to_string_lossy().into_owned()),
                    marks: tab
                        .root
                        .leaves()
                        .into_iter()
                        .filter_map(|id| Some((id, self.panes.get(&id)?.mark.text()?)))
                        .collect(),
                })
                .collect(),
            appearance: self.appearance_chosen.then(|| match self.theme.appearance {
                Appearance::Light => "light".to_string(),
                Appearance::Dark => "dark".to_string(),
            }),
            font_size: ((self.font_size - self.default_font_size).abs() > f32::EPSILON)
                .then_some(self.font_size),
            window: self.window_state,
            machines: self.extras.machines.clone(),
            machine: self.extras.machine.clone(),
            style: self.extras.style,
            fullscreen: self.extras.fullscreen,
            rail_side: self.extras.rail_side,
            rail_at: self.extras.rail_at,
            files: self.files.open,
            files_width: self.files.width.filter(|width| (width - FILES_WIDTH).abs() > 0.5),
            files_view: self.files.card.view.saved(),
            projects: self.projects.recents.list().to_vec(),
            session_names: self.files.card.names.clone(),
            screen_first: self.screen_first,
            folded: {
                let mut open: Vec<PathBuf> = self
                    .folded
                    .iter()
                    .filter(|root| (0..self.tabs.len()).any(|ix| self.tab_root_at(ix).as_ref() == Some(*root)))
                    .cloned()
                    .collect();
                open.sort();
                open
            },
        }
    }

    /// Notes where the window is; a change is saved with the rest.
    pub fn set_window_state(&mut self, now: WindowState, cx: &mut Context<Self>) {
        if self.window_state != Some(now) {
            self.window_state = Some(now);
            self.touch(cx);
        }
    }

    /// What the window keeps about itself changed.
    pub fn set_extras(&mut self, extras: Extras, cx: &mut Context<Self>) {
        if self.extras != extras {
            self.extras = extras;
            self.touch(cx);
        }
    }

    pub fn save_now(&mut self, cx: &gpui_kit::App) {
        if !self.persist || self.tabs.is_empty() {
            return;
        }
        let state = self.state(cx);
        let Ok(text) = serde_json::to_string(&state) else {
            return;
        };
        if text == self.last_saved {
            return;
        }
        if state.save_for(self.machine.as_deref()).is_ok() {
            self.last_saved = text;
        }
    }

    // ---- appearance ------------------------------------------------------

    /// The user zoomed: the other machines follow.
    fn apply_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.set_font_size(size, cx);
        cx.emit(WorkspaceEvent::FontSize(self.font_size));
    }

    fn set_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        let size = size.clamp(FONT_MIN, FONT_MAX);
        if (size - self.font_size).abs() < f32::EPSILON {
            return;
        }
        self.font_size = size;
        self.touch(cx);
        let size = px(self.font_size);
        for pane in self.panes.values() {
            pane.view.update(cx, |view, cx| view.set_font_size(size, cx));
        }
        cx.notify();
    }

    /// Another machine was zoomed; this one follows.
    pub fn sync_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.set_font_size(size, cx);
    }

    /// Light or dark, or what the system says, as it is chosen in the settings.
    pub fn choose_theme(&mut self, choice: ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        let appearance = match choice {
            ThemeChoice::Light => Appearance::Light,
            ThemeChoice::Dark => Appearance::Dark,
            ThemeChoice::Auto => match cx.window_appearance() {
                gpui_kit::WindowAppearance::Dark | gpui_kit::WindowAppearance::VibrantDark => Appearance::Dark,
                _ => Appearance::Light,
            },
        };
        self.appearance_chosen = choice != ThemeChoice::Auto;
        if self.theme.appearance == appearance {
            self.touch(cx);
        } else {
            self.set_theme(appearance, window, cx);
        }
    }

    /// What the theme is: light or dark when it was chosen (with the
    /// keyboard, or in the settings), and what the config says otherwise.
    pub fn theme_choice(&self) -> ThemeChoice {
        match (self.appearance_chosen, self.theme.appearance) {
            (false, _) => self.config.theme,
            (true, Appearance::Light) => ThemeChoice::Light,
            (true, Appearance::Dark) => ThemeChoice::Dark,
        }
    }

    /// The config was changed: what can be taken up while the window is open
    /// is. (The keys that are registered with the system, and what is read
    /// once when Cursio opens, are for the next time.)
    pub fn apply_config(&mut self, new: &Config, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.config, new.clone());
        if (new.font.size - old.font.size).abs() > f32::EPSILON {
            self.default_font_size = new.font.size.clamp(FONT_MIN, FONT_MAX);
            self.set_font_size(self.default_font_size, cx);
        }
        if new.terminal.option_as_meta != old.terminal.option_as_meta
            || new.terminal.copy_on_select != old.terminal.copy_on_select
        {
            let (option_as_meta, copy_on_select) = (new.terminal.option_as_meta, new.terminal.copy_on_select);
            for pane in self.panes.values() {
                pane.view.update(cx, |view, _| {
                    view.option_as_meta = option_as_meta;
                    view.copy_on_select = copy_on_select;
                });
            }
        }
        if new.project_roots != old.project_roots {
            // What is looked for in is what the config says now.
            self.projects.scanning = None;
            self.projects.scanned_at = None;
            self.scan_projects(cx);
        }
        if new.terminal.suggest != old.terminal.suggest {
            let suggest = new.terminal.suggest;
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.suggest = suggest;
                    cx.notify();
                });
            }
        }
        if new.terminal.tab_menu != old.terminal.tab_menu {
            let tab_menu = new.terminal.tab_menu && (self.machine.is_none() || self.far.is_some());
            for pane in self.panes.values() {
                pane.view.update(cx, |view, cx| {
                    view.tab_menu = tab_menu;
                    cx.notify();
                });
            }
        }
        if new.terminal.history_file != old.terminal.history_file || new.machines != old.machines {
            self.history.set_place(history_place(new, self.machine.as_deref()));
        }
        // A machine that was changed in the config is asked over a connection of its own again.
        if new.machines != old.machines
            && let Some(name) = self.machine.clone()
        {
            let was = old.machines.iter().find(|known| known.name == name);
            let is = new.machines.iter().find(|known| known.name == name);
            if was != is {
                self.far = far_of(new, Some(&name));
                self.files.following = None;
                self.files.finding = None;
                self.files.reading_far = None;
                self.files.trouble = None;
                self.files.tree = None;
                let far = self.far.clone();
                let tab_menu = new.terminal.tab_menu && far.is_some();
                for pane in self.panes.values() {
                    pane.view.update(cx, |view, _| {
                        view.far = far.clone();
                        view.tab_menu = tab_menu;
                    });
                }
            }
        }
        if new.agents != old.agents
            || new.agent_programs != old.agent_programs
            || new.acp_agents != old.acp_agents
            || new.builtin_agents != old.builtin_agents
        {
            self.candidates = agents::candidates(new);
        }
        cx.notify();
    }

    /// The user picked light or dark: the other machines follow.
    fn apply_theme(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        self.appearance_chosen = true;
        self.set_theme(appearance, window, cx);
        cx.emit(WorkspaceEvent::Appearance(appearance));
    }

    /// Another machine's was picked; this one follows.
    pub fn sync_appearance(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme.appearance != appearance {
            self.appearance_chosen = true;
            self.set_theme(appearance, window, cx);
        }
    }

    fn set_theme(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = Theme::new(appearance);
        let theme = self.theme;
        for pane in self.panes.values() {
            pane.view.update(cx, |view, cx| view.set_theme(theme, cx));
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| chat.set_theme(theme, cx));
            }
        }
        self.session.set_palette(&theme.term);
        if let Some(palette) = &self.palette {
            palette.update(cx, |palette, cx| palette.set_theme(theme, cx));
        }
        if let Some(field) = &self.files.search {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        if let Some(field) = self.files.card.field() {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        self.touch(cx);
        crate::theme::apply_component_theme(appearance, cx);
        #[cfg(target_os = "macos")]
        crate::macos::set_appearance(window, appearance);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
        cx.notify();
    }

    // ---- what the window around it asks of it ------------------------------

    /// Gives the keyboard to the pane that had it.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
    }

    /// Whether this is the machine the window is showing.
    pub fn set_in_front(&mut self, in_front: bool, cx: &mut Context<Self>) {
        if self.in_front != in_front {
            self.in_front = in_front;
            cx.notify();
        }
    }

    /// A tab with a new shell, as when the last one was closed.
    pub fn open_fresh_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cwd = start_directory();
        self.open_tab(cwd, None, window, cx);
    }

    /// Opens the palette at the machines.
    pub fn open_machine_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_none() {
            self.toggle_palette(window, cx);
        }
        if let Some(palette) = self.palette.clone() {
            palette.update(cx, |palette, cx| palette.type_text("machine", window, cx));
        }
    }

    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    /// How many panes here ask to be looked at.
    pub fn attention(&self) -> usize {
        self.panes.values().filter(|pane| pane.attention).count()
    }

    /// Lets the chip of this machine know how many panes here ask to be
    /// looked at.
    fn report_attention(&mut self, cx: &mut Context<Self>) {
        let attention = self.attention();
        if attention == self.reported_attention {
            return;
        }
        self.reported_attention = attention;
        let name = match &self.machine {
            Some(name) => SharedString::from(name.clone()),
            None => self.machines.read(cx).chips[0].name.clone(),
        };
        self.machines
            .update(cx, |machines, cx| machines.set_attention(&name, attention, cx));
    }

    /// Ends the conversation with this machine's server; what runs there
    /// carries on.
    pub fn disconnect(&mut self, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.session.close();
    }

    // ---- what the test harness needs ------------------------------------

    /// Types as the input method would: into whatever has the keyboard.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(palette) = self.palette.clone() {
            palette.update(cx, |palette, cx| palette.type_text(text, window, cx));
            return;
        }
        if let Some(field) = self.renaming.as_ref().map(|renaming| renaming.field.clone()) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The place a file is looked for in, when the keyboard is there.
        if let Some(field) = self.files.search.clone()
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The place a comment on a line of a change is typed in, when the keyboard is there.
        if let Some(field) = self.files.card.comment_field_here(window, cx) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        // The place a session is named in.
        if let Some(field) = self.files.card.naming_field_here() {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return;
        }
        let Some(pane) = self.focused_pane() else {
            return;
        };
        // The conversation, when that is what is shown, has the field to write to the agent in.
        if let Some(chat) = pane.chat.clone().filter(|_| pane.shows_chat()) {
            chat.update(cx, |chat, cx| chat.type_text(text, window, cx));
            return;
        }
        let view = pane.view.clone();
        if view.update(cx, |view, cx| view.type_into_find(text, window, cx)) {
            return;
        }
        view.update(cx, |view, cx| view.type_input(text, cx));
    }

    /// Puts files on the message being written in the conversation of the pane in front, as if they were dropped
    /// there.
    pub fn attach_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if let Some(chat) = self.focused_pane().and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.attach(paths, cx));
        }
    }

    /// What the conversation of the pane in front is, for tests: which view is shown, what is written, and a
    /// line for each thing said.
    pub fn chat_report(&self, cx: &gpui_kit::App) -> String {
        let Some(pane) = self.focused_pane() else {
            return String::new();
        };
        let Some(log) = pane.terminal.read(cx).chat() else {
            return "no conversation\n".to_string();
        };
        let mut out = format!(
            "view: {}\nagent: {} in {}{}\n",
            if pane.shows_chat() { "chat" } else { "screen" },
            log.who,
            log.cwd,
            if log.ready { "" } else { " (starting)" },
        );
        if let Some(chat) = &pane.chat {
            out.push_str(&format!("draft: {:?}\n", chat.read(cx).draft(cx)));
            let attached = chat.read(cx).attached();
            if !attached.is_empty() {
                out.push_str(&format!("attached: {attached:?}\n"));
            }
            if let Some((rows, at)) = chat.read(cx).offers() {
                out.push_str(&format!("offers: {rows:?} chosen {at}\n"));
            }
        }
        if !log.commands.is_empty() {
            out.push_str(&format!("commands: {:?}\n", log.commands.iter().map(|command| command.name.as_str()).collect::<Vec<_>>()));
        }
        for line in log.describe() {
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    /// Rings the bell in the focused pane, as a program would.
    pub fn ring(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.bell(id, window, cx);
        }
    }

    /// Cuts the connection to the session server.
    pub fn sever(&self) {
        self.session.sever();
    }

    pub fn screen_text(&self, cx: &gpui_kit::App) -> String {
        self.focused_pane()
            .map(|pane| pane.terminal.read(cx).screen_text())
            .unwrap_or_default()
    }

    pub fn selection_text(&self, cx: &gpui_kit::App) -> Option<String> {
        self.focused_pane()?.terminal.read(cx).selection_text()
    }

    /// How much of its history each terminal holds, and whether it has let go of most of it: a line
    /// for each pane, for tests.
    pub fn history_report(&self, cx: &gpui_kit::App) -> String {
        let mut out = String::new();
        for (ix, tab) in self.tabs.iter().enumerate() {
            for id in tab.root.leaves() {
                if let Some(pane) = self.panes.get(&id) {
                    let terminal = pane.terminal.read(cx);
                    out.push_str(&format!(
                        "tab {ix} pane {id}: {} lines{}\n",
                        terminal.history(),
                        if terminal.is_light() { ", let go of" } else { "" }
                    ));
                }
            }
        }
        out
    }

    /// One line per tab and pane, for tests.
    pub fn describe(&self, cx: &gpui_kit::App) -> String {
        let mut out = String::new();
        let tints = self.tab_tints();
        for (ix, tab) in self.tabs.iter().enumerate() {
            out.push_str(&format!(
                "{} tab {ix}{}{}{}{}\n",
                if ix == self.active { ">" } else { " " },
                if ix == self.active { " (active)" } else { "" },
                tab.name
                    .as_ref()
                    .map(|name| format!(" \"{name}\""))
                    .unwrap_or_default(),
                // The colour of its project, when the tabs show colours.
                tints
                    .get(ix)
                    .copied()
                    .flatten()
                    .map(|tint| format!(" [colour: {}]", mark::TINTS[tint].0))
                    .unwrap_or_default(),
                // The project it was pinned to.
                tab.pinned
                    .as_deref()
                    .map(|root| format!(" [pinned: {}]", projects::name_of(root)))
                    .unwrap_or_default(),
            ));
            for id in tab.root.leaves() {
                let (heading, link) = self
                    .panes
                    .get(&id)
                    .map(|pane| {
                        let terminal = pane.terminal.read(cx);
                        let mut link = if terminal.lost {
                            " [lost]".to_string()
                        } else if terminal.reconnecting {
                            " [reconnecting]".to_string()
                        } else {
                            String::new()
                        };
                        if let Some(status) = &terminal.status {
                            link.push_str(&format!(" [{}", status.state.word()));
                            if let Some(message) = &status.message {
                                link.push_str(&format!(": {message}"));
                            }
                            let helpers = status.subagents.iter().filter(|sub| !sub.done).count();
                            if helpers > 0 {
                                link.push_str(&format!(" | {helpers} subagent{}", if helpers == 1 { "" } else { "s" }));
                            }
                            link.push(']');
                        }
                        if self.suggestion(id).is_some() {
                            link.push_str(" [looks like an agent]");
                        }
                        match self.panes.get(&id).and_then(|pane| pane.seen) {
                            Some(Seen::Working) => link.push_str(" [seen: working]"),
                            Some(Seen::Asking) => link.push_str(" [seen: asking]"),
                            None => {}
                        }
                        if let Some(note) = self.panes.get(&id).and_then(|pane| pane.note.as_ref()) {
                            link.push_str(&format!(" [note{}: {}]", if note.bad { " (trouble)" } else { "" }, note.text));
                        }
                        if let Some(hint) = self.panes.get(&id).and_then(|pane| pane.view.read(cx).hint_now(cx)) {
                            link.push_str(&format!(" [hint: {hint:?}]"));
                        }
                        if let Some(list) = self.panes.get(&id).and_then(|pane| pane.view.read(cx).offer_text()) {
                            link.push_str(&format!(" [tab menu: {list}]"));
                        }
                        if let Some(find) = self.panes.get(&id).and_then(|pane| pane.view.read(cx).find.clone()) {
                            link.push_str(&format!(" [find: {}]", find.read(cx).describe()));
                        }
                        if terminal.is_light() {
                            link.push_str(&format!(" [light: {} lines held]", terminal.history()));
                        }
                        if let Some(mark) = self.panes.get(&id).map(|pane| pane.mark).filter(|mark| !mark.is_empty()) {
                            link.push_str(&format!(" [mark: {}]", mark.words()));
                        }
                        if let Some(project) = self.panes.get(&id).and_then(|pane| pane.project.as_ref()) {
                            link.push_str(&format!(
                                " [project: {}{}]",
                                projects::name_of(&project.root),
                                project.branch.as_ref().map(|branch| format!(" on {branch}")).unwrap_or_default()
                            ));
                        }
                        (terminal.heading(), link)
                    })
                    .unwrap_or_default();
                out.push_str(&format!(
                    "    {} pane {id}: {heading}{link}\n",
                    if id == tab.focused { "*" } else { " " }
                ));
            }
        }
        // What the strip of tabs shows: where it is, and how far it is moved.
        let strip = self.tab_scroll.bounds();
        out.push_str(&format!(
            "strip: {:.0} {:.0} {:.0} {:.0}, scrolled {:.0}\n",
            f32::from(strip.origin.x),
            f32::from(strip.origin.y),
            f32::from(strip.size.width),
            f32::from(strip.size.height),
            -f32::from(self.tab_scroll.offset().x),
        ));
        // The projects whose tabs are folded into one chip, and what each chip stands for.
        for item in self.strip_items() {
            if let tabs::Item::Folded { root, tabs: members } = item {
                let asking: usize = members
                    .iter()
                    .filter_map(|ix| self.tabs.get(*ix))
                    .map(|tab| {
                        tab.root
                            .leaves()
                            .iter()
                            .filter(|pane| {
                                self.panes.get(pane).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
                            })
                            .count()
                    })
                    .sum();
                out.push_str(&format!(
                    "folded: {} ({} tabs{})\n",
                    projects::name_of(&root),
                    members.len(),
                    if asking > 0 { format!(", {asking} asking") } else { String::new() }
                ));
            }
        }
        // What the chip in the bar says of the project the pane in front is in.
        out.push_str(&match self.bar_project() {
            Some(found) => format!(
                "bar: projects chip: {}{}\n",
                projects::name_of(&found.root),
                found.branch.map(|branch| format!(" on {branch}")).unwrap_or_default()
            ),
            None => "bar: projects chip: Projects\n".to_string(),
        });
        // What the card of the files is on, and what is wrong when it cannot be.
        if self.files.open {
            match &self.files.tree {
                Some(tree) => out.push_str(&format!(
                    "files: {}{}{}\n",
                    tree.root().display(),
                    tree.branch().map(|branch| format!(" on {branch}")).unwrap_or_default(),
                    if tree.is_waiting() { " (reading)" } else { "" },
                )),
                None => out.push_str("files: no folder\n"),
            }
            if let Some(tree) = &self.files.tree
                && tree.changed() > 0
            {
                let rows = tree.changed_rows();
                let named: Vec<String> = rows
                    .iter()
                    .filter_map(|row| match row {
                        files::Row::Item { entry, .. } => {
                            Some(format!("{} {}", entry.name, tree.mark_of(&entry.path).map_or("?", files::Mark::letter)))
                        }
                        _ => None,
                    })
                    .collect();
                out.push_str(&format!(
                    "files changes: {}{}: {}\n",
                    tree.changed(),
                    if self.files.changed_only { " (only them shown)" } else { "" },
                    named.join(", ")
                ));
            }
            if let Some(trouble) = &self.files.trouble {
                out.push_str(&format!("files trouble: {}\n", trouble.lines().next().unwrap_or_default()));
            }
            self.card_describe(&mut out, cx);
        }
        if self.rail_menu {
            out.push_str("rail menu: open\n");
        }
        if let Some(menu) = &self.mark_menu {
            out.push_str(&format!("mark menu: open (pane {})\n", menu.pane));
        }
        if let Some(menu) = &self.pane_menu {
            let items: Vec<String> = Self::pane_menu_items(menu.selected, &menu.ask)
                .into_iter()
                .map(|(label, _, _, _, enabled)| if enabled { label } else { format!("{label} (not now)") })
                .collect();
            out.push_str(&format!("pane menu: open (pane {}): {}\n", menu.pane, items.join(", ")));
        }
        if let Some(pick) = &self.pick {
            let names: Vec<String> = pick
                .choices
                .iter()
                .map(|choice| match &choice.place {
                    Some(place) => format!("{} ({place})", choice.name),
                    None => choice.name.clone(),
                })
                .collect();
            out.push_str(&format!("pick: {}: {}\n", pick.send.question(), names.join(", ")));
        }
        if let Some(palette) = &self.palette {
            out.push_str(&palette.read(cx).describe(cx));
        }
        out
    }

    // ---- actions ---------------------------------------------------------

    /// Everything the menus, the keys and the palette can ask for.
    fn run_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::NewTab => {
                let cwd = self.current_directory(cx);
                self.open_tab(cwd, None, window, cx);
            }
            Command::SplitRight => self.split(Axis::Columns, window, cx),
            Command::SplitDown => self.split(Axis::Rows, window, cx),
            Command::ClosePane => {
                if let Some(tab) = self.tabs.get(self.active) {
                    let id = tab.focused;
                    self.close_pane_by_id(id, window, cx);
                }
            }
            Command::CloseTab => self.close_tab_at(self.active, window, cx),
            Command::RenameTab => self.start_rename(self.active, window, cx),
            Command::GroupTabs => self.group_tabs(cx),
            Command::FoldProject => self.fold_front_project(window, cx),
            Command::UnfoldProjects => self.unfold_all(cx),
            Command::PinTab => self.pin_front_tab(cx),
            Command::UnpinTab => self.unpin_front_tab(cx),
            Command::GoToTab => self.open_tabs(window, cx),
            Command::AskAgent => self.ask_agent(window, cx),
            Command::MarkAgent => {
                if let Some(tab) = self.tabs.get(self.active) {
                    let id = tab.focused;
                    self.open_mark_menu(id, BAR_LEFT + 150.0, window, cx);
                }
            }
            Command::NextAttention => self.next_attention(window, cx),
            Command::AnswerAgents => cx.emit(WorkspaceEvent::Inbox),
            Command::PointAtScreen => cx.emit(WorkspaceEvent::PointAtScreen),
            Command::NextTab => self.step_tab(1, window, cx),
            Command::PreviousTab => self.step_tab(-1, window, cx),
            Command::NextPane => self.step_pane(1, window, cx),
            Command::PreviousPane => self.step_pane(-1, window, cx),
            Command::EqualizePanes => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.root.equalize();
                    self.touch(cx);
                    cx.notify();
                }
            }
            Command::ToggleAppearance => {
                let appearance = self.theme.appearance.toggled();
                self.apply_theme(appearance, window, cx);
            }
            Command::Bigger => self.apply_font_size(self.font_size + FONT_STEP, cx),
            Command::Smaller => self.apply_font_size(self.font_size - FONT_STEP, cx),
            Command::ActualSize => self.apply_font_size(self.default_font_size, cx),
            Command::ClearScreen => {
                if let Some(pane) = self.focused_pane() {
                    pane.terminal.read(cx).clear_screen();
                }
            }
            Command::Find => self.open_find(window, cx),
            Command::FindNext => self.find_step(true, window, cx),
            Command::FindPrevious => self.find_step(false, window, cx),
            Command::History => self.open_history(window, cx),
            Command::Files => self.toggle_files(window, cx),
            Command::Sessions => self.card_open(card::View::Sessions, window, cx),
            Command::Changes => self.card_open(card::View::Changes, window, cx),
            Command::FindFile => self.find_file(window, cx),
            Command::Projects => self.open_projects(window, cx),
            Command::OpenSettings => cx.emit(WorkspaceEvent::Settings),
            Command::OpenWelcome => cx.emit(WorkspaceEvent::Welcome),
            Command::AddComputer => cx.emit(WorkspaceEvent::AddComputer),
            Command::ToolsForAgents => cx.emit(WorkspaceEvent::Tools),
            Command::Quit => cx.emit(WorkspaceEvent::Quit),
            Command::QuitAndEnd => cx.emit(WorkspaceEvent::QuitAndEnd),
        }
    }

    fn on_new_tab(&mut self, _: &NewTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NewTab, window, cx);
    }

    fn on_close_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::CloseTab, window, cx);
    }

    fn on_rename_tab(&mut self, _: &RenameTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::RenameTab, window, cx);
    }

    fn on_close_pane(&mut self, _: &ClosePane, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ClosePane, window, cx);
    }

    fn on_split_right(&mut self, _: &SplitRight, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SplitRight, window, cx);
    }

    fn on_split_down(&mut self, _: &SplitDown, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::SplitDown, window, cx);
    }

    fn on_next_attention(&mut self, _: &NextAttention, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NextAttention, window, cx);
    }

    fn on_next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NextTab, window, cx);
    }

    fn on_previous_tab(&mut self, _: &PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::PreviousTab, window, cx);
    }

    fn on_select_tab(&mut self, action: &SelectTab, window: &mut Window, cx: &mut Context<Self>) {
        // The tabs are numbered as they are seen: those folded away have no number. The last tab
        // answers to the highest number, as in browsers.
        let shown: Vec<usize> = (0..self.tabs.len()).filter(|ix| !self.tab_folded(*ix)).collect();
        let ix = if action.0 == 8 { shown.last().copied() } else { shown.get(action.0).copied() };
        if let Some(ix) = ix {
            self.select_tab_at(ix, window, cx);
        }
    }

    fn on_next_pane(&mut self, _: &FocusNextPane, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::NextPane, window, cx);
    }

    fn on_previous_pane(
        &mut self,
        _: &FocusPreviousPane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_command(Command::PreviousPane, window, cx);
    }

    fn on_equalize(&mut self, _: &EqualizePanes, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::EqualizePanes, window, cx);
    }

    fn on_toggle_appearance(
        &mut self,
        _: &ToggleAppearance,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_command(Command::ToggleAppearance, window, cx);
    }

    fn on_bigger(&mut self, _: &IncreaseFontSize, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Bigger, window, cx);
    }

    fn on_smaller(&mut self, _: &DecreaseFontSize, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Smaller, window, cx);
    }

    fn on_reset_size(&mut self, _: &ResetFontSize, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ActualSize, window, cx);
    }

    fn on_open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenSettings, window, cx);
    }

    fn on_open_welcome(&mut self, _: &OpenWelcome, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::OpenWelcome, window, cx);
    }

    fn on_open_find(&mut self, _: &OpenFind, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Find, window, cx);
    }

    fn on_find_next(&mut self, _: &FindNext, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FindNext, window, cx);
    }

    fn on_find_previous(&mut self, _: &FindPrevious, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FindPrevious, window, cx);
    }

    fn on_ask_agent(&mut self, _: &AskAgent, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::AskAgent, window, cx);
    }

    fn on_open_history(&mut self, _: &OpenHistory, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::History, window, cx);
    }

    fn on_toggle_files(&mut self, _: &ToggleFiles, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Files, window, cx);
    }

    fn on_open_projects(&mut self, _: &OpenProjects, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::Projects, window, cx);
    }

    fn on_find_file(&mut self, _: &FindFile, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::FindFile, window, cx);
    }

    /// Opens the bar for finding text in the focused pane.
    fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.focused_pane().map(|pane| pane.view.clone()) else {
            return;
        };
        let remembered = self.last_find.clone();
        view.update(cx, |view, cx| view.open_find(&remembered, window, cx));
    }

    /// The next match in the focused pane, toward older text or newer; with
    /// no find bar open, it opens.
    fn find_step(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.focused_pane().map(|pane| pane.view.clone()) else {
            return;
        };
        if !view.update(cx, |view, cx| view.find_step(older, cx)) {
            self.open_find(window, cx);
        }
    }

    fn on_minimize(&mut self, _: &Minimize, window: &mut Window, _: &mut Context<Self>) {
        window.minimize_window();
    }

    fn on_zoom(&mut self, _: &Zoom, window: &mut Window, _: &mut Context<Self>) {
        window.zoom_window();
    }

    /// Ends the programs this window's server runs, and the app with them.
    pub fn quit_and_end(&mut self, cx: &mut Context<Self>) {
        self.session.shutdown();
        // The server needs a moment to hang everything up before the
        // connection closes.
        std::thread::sleep(Duration::from_millis(350));
        if self.persist {
            // Nothing is left for a layout to come back to.
            let _ = std::fs::remove_file(crate::config::state_path_for(self.machine.as_deref()));
            self.persist = false;
        }
        cx.quit();
    }

    // ---- the palette -------------------------------------------------------

    fn on_toggle_palette(&mut self, _: &TogglePalette, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_palette(window, cx);
    }

    fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
            return;
        }
        let entries = self.palette_entries(cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::new(entries, theme, window, cx));
        self.show_palette(palette, window, cx);
        self.look_for_agents(cx);
    }

    /// Puts a palette in front, and hears what is picked in it.
    fn show_palette(&mut self, palette: Entity<Palette>, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_events = Some(cx.subscribe_in(
            &palette,
            window,
            |this, _, event: &PaletteEvent, window, cx| match event {
                PaletteEvent::Dismiss => this.close_palette(window, cx),
                PaletteEvent::Run { choice, alternate, other } => {
                    let (choice, alternate, other) = (choice.clone(), *alternate, *other);
                    this.close_palette(window, cx);
                    this.run_choice(choice, alternate, other, window, cx);
                }
            },
        ));
        self.palette = Some(palette);
        // Two things asking for the keyboard at once is one too many.
        self.mark_menu = None;
        cx.notify();
    }

    // ---- the commands that were run before -------------------------------

    /// Opens the list of the commands that were run in the shell before; the
    /// key that opens it closes it again.
    fn open_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_history = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_history());
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if was_history {
            return;
        }
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        if let Some(name) = self.machine.clone() {
            // Another computer's: it is asked, and the list fills in when it has answered.
            let known = self.config.machines.iter().find(|known| known.name == name).cloned();
            let waiting = format!("Reading the commands from {name}\u{2026}");
            let palette = cx.new(|cx| Palette::history(&[], waiting, mono, theme, window, cx));
            self.show_palette(palette.clone(), window, cx);
            let Some(known) = known else {
                palette.update(cx, |palette, cx| {
                    palette.fill_history(&[], format!("{name} is not among the computers of the settings."), cx);
                });
                return;
            };
            self.remote_history = Some(cx.spawn_in(window, async move |_, cx| {
                let outcome = cx
                    .background_executor()
                    .spawn(async move { history::of_machine(&known) })
                    .await;
                let (commands, nothing) = match outcome {
                    Ok((_, commands)) if !commands.is_empty() => (commands, String::new()),
                    Ok((shell, _)) => (
                        Vec::new(),
                        match history::Kind::of(&shell) {
                            Some(kind) => format!("{name} has kept no command of {} so far.", kind.name()),
                            None => format!("The commands are read from zsh, bash and fish. {name} has {}.", {
                                if shell.is_empty() { "none that can be told" } else { shell.as_str() }
                            }),
                        },
                    ),
                    Err(problem) => (Vec::new(), problem),
                };
                palette.update(cx, |palette, cx| palette.fill_history(&commands, nothing, cx));
            }));
            return;
        }
        let (commands, nothing) = self.past_commands(cx);
        let palette = cx.new(|cx| Palette::history(&commands, nothing, mono, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The commands of the shell of the pane in front, on this Mac, the latest
    /// first, and, when there are none, what to say about it.
    fn past_commands(&self, cx: &gpui_kit::App) -> (Vec<String>, String) {
        // The program in front, when it is a shell; else the one that was
        // started, which is what the pane goes back to.
        let in_front = self
            .focused_pane()
            .and_then(|pane| pane.terminal.read(cx).process.clone())
            .filter(|process| is_shell(process));
        let name = in_front.unwrap_or_else(crate::pty::shell_name);
        let Some(kind) = history::Kind::of(&name) else {
            return (
                Vec::new(),
                format!("The commands are read from zsh, bash and fish. {name} keeps them in its own way."),
            );
        };
        let env = history::Env::current();
        let Some((path, origin)) = history::locate(kind, &env, &self.config.terminal.history_file) else {
            return (Vec::new(), format!("There is no home folder to look for the commands of {} in.", kind.name()));
        };
        let shown = history::shown(&path, &env);
        match history::load(kind, &path) {
            Ok(commands) if !commands.is_empty() => (commands, String::new()),
            Ok(_) => (Vec::new(), format!("There is nothing in {shown} yet.")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                Vec::new(),
                match origin {
                    history::Origin::Named => format!("{shown}, which the settings give for the commands, is not there."),
                    history::Origin::Startup(from) => format!(
                        "{} says the commands are in {shown}, and it is not there yet.",
                        history::shown(&from, &env)
                    ),
                    history::Origin::Usual => {
                        format!("There is no {shown} yet: {} has not kept a command so far.", kind.name())
                    }
                },
            ),
            Err(error) => (Vec::new(), format!("{shown} could not be read: {error}")),
        }
    }

    /// Puts a command that was run before on the command line of the pane in
    /// front, in place of what was typed there, and runs it only if asked.
    fn put_on_line(&mut self, command: &str, run: bool, cx: &mut Context<Self>) {
        let Some(pane) = self.focused_pane() else {
            return;
        };
        // Whatever else is in front (an agent, an editor) is no command line.
        let at_prompt = pane.terminal.read(cx).process.as_deref().is_none_or(is_shell);
        let terminal = pane.terminal.clone();
        terminal.update(cx, |terminal, _| {
            if at_prompt {
                // Ctrl-U: a shell clears the line, as it would to be given
                // another.
                terminal.input(&b"\x15"[..]);
            }
            terminal.paste(command);
            if run {
                terminal.input(&b"\r"[..]);
            }
        });
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        self.palette_events = None;
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The tabs, by the names they have, as rows to go to. A tab whose agent
    /// asks something of the user, or has failed, comes first and says what it
    /// asks: the list is the inbox too, with the tabs after it in their order.
    fn tab_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let agents = self.agents(cx);
        let tints = self.tab_tints();
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
        // (asks, where its project first has a tab, the row)
        let mut rows: Vec<(bool, usize, Entry)> = Vec::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            let Some(pane) = self.panes.get(&tab.focused) else {
                continue;
            };
            let terminal = pane.terminal.read(cx);
            let heading = tab.name.clone().unwrap_or_else(|| terminal.heading());
            // With projects to tell apart, a tab says which it is in, and where in it.
            let tint = tints.get(index).copied().flatten();
            let folder = match (tint, roots[index]) {
                (Some(_), Some(root)) => {
                    let name = projects::name_of(root);
                    let inside = terminal
                        .cwd
                        .as_deref()
                        .and_then(|cwd| cwd.strip_prefix(root).ok())
                        .filter(|rest| !rest.as_os_str().is_empty());
                    Some(match inside {
                        Some(rest) => format!("{name} \u{b7} {}", rest.display()),
                        None => name,
                    })
                }
                _ => terminal.short_dir(),
            };
            let badges = self.badges(&tab.root.leaves(), &agents);
            // What is asked of the user, then what failed, then what is at work.
            let wants = badges
                .iter()
                .find(|badge| matches!(badge.look, rail::Look::Waiting))
                .or_else(|| badges.iter().find(|badge| matches!(badge.look, rail::Look::Error)));
            let working = badges.iter().find(|badge| matches!(badge.look, rail::Look::Working));
            let detail = match (wants, working) {
                (Some(badge), _) => Some(badge.said.clone()),
                (None, Some(badge)) => Some(match &folder {
                    Some(folder) => format!("{} \u{b7} {folder}", badge.said),
                    None => badge.said.clone(),
                }),
                (None, None) => folder,
            };
            let mut entry = Entry::tab(index, &heading, detail.as_deref());
            if wants.is_some() {
                entry = entry.asking();
            } else if let Some(tint) = tint {
                entry = entry.tinted(mark::TINTS[tint].1);
            }
            // The tabs of a project are listed together, where its first tab is.
            let first = roots[index].map_or(index, |root| roots.iter().position(|other| *other == Some(root)).unwrap_or(index));
            rows.push((wants.is_some(), first, entry));
        }
        // A stable sort: those that ask come first, then the projects one after the
        // other, and the tabs of each keep their order.
        rows.sort_by_key(|(asks, first, _)| (!asks, *first));
        rows.into_iter().map(|(_, _, entry)| entry).collect()
    }

    /// The list of all the tabs, for when the bar has no room to show them all.
    fn open_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_tabs = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_tabs());
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if was_tabs {
            return;
        }
        let entries = self.tab_entries(cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::tabs(entries, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// What the palette lists: the agents that can be started, then what the
    /// window can do, then the tabs, to go to one by name.
    fn palette_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let mut entries: Vec<Entry> = agents::available(&self.candidates, &self.found)
            .iter()
            .map(Entry::agent)
            .collect();
        // The agent in this pane, when it has both forms: the other one is a choice away.
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused)
            && let Some(switch) = self.switch_of(id, cx)
        {
            entries.push(Entry::switch(switch.product.name(), switch.from.other() == Form::Chat));
        }
        entries.extend(Command::ALL.iter().map(|command| Entry::command(*command)));
        // What runs in this pane, when it is not known to be an agent: it may
        // be told to be one.
        if let Some(program) = self
            .tabs
            .get(self.active)
            .and_then(|tab| self.unknown_program(tab.focused, cx))
        {
            entries.push(Entry::teach(&program));
        }
        let machines = self.machines.read(cx);
        for (ix, chip) in machines.chips.iter().enumerate() {
            if ix != machines.active {
                entries.push(Entry::machine(&chip.name, chip.host.as_deref(), true));
            }
        }
        for known in machines.unopened() {
            entries.push(Entry::machine(&known.name, Some(&known.host), false));
        }
        entries.extend(Setup::ALL.iter().map(|setup| Entry::setup(*setup)));
        for rig in self.config.rigs.iter().filter(|rig| !rig.seats.is_empty()) {
            entries.push(Entry::rig(&rig.name, rig.seats.len(), false));
            let prefix = format!("{}/", rig.name.to_lowercase());
            let up = self.tabs.iter().any(|tab| {
                tab.name
                    .as_deref()
                    .is_some_and(|name| name.to_lowercase().starts_with(&prefix))
            });
            if up {
                entries.push(Entry::rig(&rig.name, rig.seats.len(), true));
            }
        }
        if self.tabs.len() > 1 {
            entries.extend(self.tab_entries(cx));
        }
        // The projects, to be found by name; they are below the rest while
        // nothing is typed. One that a tab of the same name is in is that tab.
        let named: HashSet<String> = entries
            .iter()
            .filter(|entry| matches!(entry.choice, Choice::Tab(_)))
            .map(|entry| entry.title.to_lowercase())
            .collect();
        entries.extend(
            self.project_entries(cx)
                .into_iter()
                .filter(|(entry, open)| !(*open && named.contains(&entry.title.to_lowercase())))
                .map(|(entry, _)| entry),
        );
        entries
    }

    /// Asks the user's shell which agents are installed, once. The files in
    /// the usual places were checked at the start; this catches what only a
    /// login shell knows about (version managers, profile scripts).
    fn look_for_agents(&mut self, cx: &mut Context<Self>) {
        if self.scanned {
            return;
        }
        self.scanned = true;
        let binaries: Vec<String> = self
            .candidates
            .iter()
            .flat_map(|agent| agent.programs().into_iter().map(str::to_string).collect::<Vec<_>>())
            .collect();
        self._scan = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { agents::ask_login_shell(&binaries) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let before = this.found.len();
                this.found.extend(found);
                if this.found.len() != before {
                    this.refresh_palette(cx);
                }
            });
        }));
    }

    fn refresh_palette(&mut self, cx: &mut Context<Self>) {
        if let Some(palette) = self.palette.clone() {
            let entries = self.palette_entries(cx);
            palette.update(cx, |palette, cx| palette.set_entries(entries, cx));
        }
    }

    fn run_choice(&mut self, choice: Choice, alternate: bool, other: bool, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            Choice::Command(command) => self.run_command(command, window, cx),
            // The other form of an agent that has two, when that is asked for and there is one.
            Choice::Agent(agent) => {
                let agent = if other { agent.other_form().unwrap_or(agent) } else { agent };
                self.launch_agent(&agent, alternate, window, cx)
            }
            Choice::Tab(index) => self.select_tab_at(index, window, cx),
            Choice::Machine(name) => cx.emit(WorkspaceEvent::OpenMachine(name)),
            Choice::Rig { name, down } => self.run_rig(name, down, cx),
            Choice::Teach(program) => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.teach(&program, id, cx);
                }
            }
            Choice::Switch { .. } => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.switch_form(id, window, cx);
                }
            }
            Choice::History(command) => self.put_on_line(&command, alternate, cx),
            Choice::Project(root) => self.open_project(root, alternate, window, cx),
            Choice::Setup(setup) => {
                // Cursio's own command, in a tab of its own: what it says, and
                // what it changed in the settings of the agents, is there to
                // be read and scrolled back.
                let cwd = self.current_directory(cx);
                self.open_tab(cwd, Some(format!("{}\r", setup.command())), window, cx);
            }
        }
    }

    /// Starts or ends a rig the way a person would from a terminal: by the
    /// command line that does it. What it starts comes up as tabs, and in the
    /// rail, through the session server; what goes wrong is told.
    fn run_rig(&mut self, name: String, down: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let ran = cx
                .background_executor()
                .spawn(async move {
                    let exe = std::env::current_exe()?;
                    std::process::Command::new(exe)
                        .args(["rig", if down { "down" } else { "up" }, &name])
                        .stdin(std::process::Stdio::null())
                        .output()
                })
                .await;
            let problem = match ran {
                Ok(output) if output.status.success() => {
                    // Seats that did not start say so on the way, with a good
                    // exit status only when every one did.
                    None
                }
                Ok(output) => {
                    let said = String::from_utf8_lossy(&output.stderr);
                    let said: Vec<&str> = said.lines().filter(|line| !line.trim().is_empty()).take(3).collect();
                    Some(if said.is_empty() { "the rig did not start".to_string() } else { said.join("\n") })
                }
                Err(error) => Some(error.to_string()),
            };
            if let Some(problem) = problem {
                let _ = this.update(cx, |_, cx| cx.emit(WorkspaceEvent::Tell(problem)));
            }
        })
        .detach();
    }

    /// Starts an agent where the user is: in a tab of its own, or beside the
    /// current pane. The command is typed into the new shell, so it runs
    /// with the PATH of an ordinary terminal, and the pane stays a shell when
    /// the agent ends.
    fn launch_agent(&mut self, agent: &Agent, beside: bool, window: &mut Window, cx: &mut Context<Self>) {
        let input = format!("{}\r", agent.command);
        if beside && !self.tabs.is_empty() {
            self.split_with(Axis::Columns, Some(input), window, cx);
        } else {
            let cwd = self.current_directory(cx);
            self.open_tab(cwd, Some(input), window, cx);
        }
    }

    // ---- dividers --------------------------------------------------------

    fn drag_divider(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            return;
        }
        let along = match drag.axis {
            Axis::Columns => event.position.x,
            Axis::Rows => event.position.y,
        };
        let ratio = layout::ratio_for(drag.parent, drag.axis, GAP, f32::from(along));
        let path = drag.path.clone();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.root.set_ratio(&path, ratio);
            cx.notify();
        }
    }
}

// ---- drawing -------------------------------------------------------------

pub(crate) fn glyph(path: &'static str, size: f32, color: Hsla) -> gpui_kit::Svg {
    svg().path(path).size(px(size)).flex_none().text_color(color)
}

/// What a pane is told by when no picture was chosen for it: the logo of the
/// program in it, when that is one that is known, else its letters (one, when
/// discs lie over one another), and the prompt for a pane that is no agent.
fn own_face(agent: Option<&rail::Agent>, one_letter: bool) -> widgets::Face {
    match agent {
        Some(agent) => match agent.logo() {
            Some(path) => widgets::Face::Logo(path),
            None if one_letter => widgets::Face::Initials(agent.monogram().chars().take(1).collect()),
            None => widgets::Face::Initials(agent.monogram()),
        },
        None => widgets::Face::Glyph(assets::PROMPT),
    }
}

/// The shadow of a disc of a tab on the disc that is behind it, to the right.
fn deck_shadow(theme: Theme) -> Vec<BoxShadow> {
    let dark = theme.appearance == Appearance::Dark;
    vec![BoxShadow {
        color: gpui_kit::black().opacity(if dark { 0.55 } else { 0.28 }),
        offset: point(px(1.5), px(0.0)),
        blur_radius: px(3.0),
        spread_radius: px(0.0),
        inset: false,
    }]
}

pub(crate) fn soft_shadow(color: Hsla, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color,
        offset: point(px(0.0), px(2.0)),
        blur_radius: px(blur),
        spread_radius: px(0.0),
        inset: false,
    }]
}

pub(crate) use crate::widgets::round_button;

impl Workspace {
    /// One chip for the tabs of a project that is folded: its name and colour, how many tabs it stands
    /// for, and how many of their panes ask something of the user. A click puts the tabs back.
    fn folded_chip(
        &self,
        root: &Path,
        members: &[usize],
        tint: Option<usize>,
        cell: Option<f32>,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let colour: Hsla = tint.map_or(theme.text_dim, |ix| gpui_kit::rgb(mark::TINTS[ix].1).into());
        let named = projects::name_of(root);
        let (label, _) = tabs::label_of(&named);
        let first = members.first().copied().unwrap_or(0);
        let id = self.tabs.get(first).map_or(0, |tab| tab.id);
        let wants = |pane: &PaneId| {
            self.panes.get(pane).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
        };
        let asking: usize = members
            .iter()
            .filter_map(|ix| self.tabs.get(*ix))
            .map(|tab| tab.root.leaves().iter().filter(|pane| wants(pane)).count())
            .sum();
        let names: Vec<String> = members.iter().map(|ix| self.tab_label(*ix, cx).0).collect();
        let tip = if asking > 0 { format!("{} tabs, {asking} ask something of you", members.len()) } else { names.join(", ") };
        let root = root.to_path_buf();
        let join = root.clone();
        let chip = div()
            .id(("tab-folded", id))
            .h(px(28.0))
            .pl(px(9.0))
            .pr(px(8.0))
            .max_w(px(220.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .rounded(px(widgets::RADIUS))
            .cursor_pointer()
            .border_1()
            .border_color(colour.opacity(if asking > 0 { 0.7 } else { 0.32 }))
            .bg(colour.opacity(0.14))
            .hover(|style| style.bg(colour.opacity(0.26)))
            .active(|style| style.bg(colour.opacity(0.36)))
            .when_some(cell, |this, cell| this.w(px(cell)).min_w(px(cell)).max_w(px(cell)))
            .flex_none()
            .tooltip(widgets::tip_with(format!("Unfold {named}"), tip, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.unfold_project(&root, cx);
            }))
            // A tab carried here joins the project, pinned to it.
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(colour.opacity(0.34)).border_color(colour))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.drop_tab_on_project(carried.id, &join, cx);
            }))
            .child(div().size(px(6.0)).flex_none().rounded_full().bg(colour))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(colour)
                    .child(SharedString::from(label)),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(16.0))
                    .min_w(px(16.0))
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(colour.opacity(0.18))
                    .text_size(px(10.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(colour)
                    .child(SharedString::from(members.len().to_string())),
            )
            .when(asking > 0, |this| {
                this.child(
                    div()
                        .flex_none()
                        .h(px(16.0))
                        .min_w(px(16.0))
                        .px(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme.waiting.opacity(0.22))
                        .text_size(px(10.5))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.warn)
                        .child(SharedString::from(asking.to_string())),
                )
            })
            .child(glyph(assets::CHEVRON_RIGHT, 9.0, colour.opacity(0.8)));
        probe::named(chip, move || format!("tab-folded-{first}")).into_any_element()
    }

    fn render_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;

        let host = machines::chips(&self.machines, theme, cx);
        let agents = self.agents(cx);
        // The tabs of one project share a colour. And when there are more of
        // them than the strip shows, they are of one width, so that it shows
        // whole tabs, and not a piece of one at its edge.
        let tints = self.tab_tints();
        let room = self.strip_room();
        // What the strip has: the tabs, and a chip for each project whose tabs are folded.
        let items = self.strip_items();
        let cell = tabs::cell_width(room, items.len());
        // The first tab of each run of a project says which it is, if all of them
        // fit with that said: with more tabs than room, their colour is all they have.
        let labels: Vec<Option<(String, f32)>> = {
            // By what the strip has: a chip that stands for folded tabs has its project's name in it.
            let roots: Vec<Option<&Path>> = items
                .iter()
                .map(|item| match item {
                    tabs::Item::Tab(ix) => self.tabs.get(*ix).and_then(|tab| self.tab_group(tab)),
                    tabs::Item::Folded { root, .. } => Some(root.as_path()),
                })
                .collect();
            let starts = tabs::label_starts(&roots);
            let mut said: Vec<Option<(String, f32)>> = vec![None; self.tabs.len()];
            for ((item, start), root) in items.iter().zip(&starts).zip(&roots) {
                if let (tabs::Item::Tab(ix), true, Some(root)) = (item, *start, root)
                    && tints.get(*ix).copied().flatten().is_some()
                {
                    said[*ix] = Some(tabs::label_of(&projects::name_of(root)));
                }
            }
            let needed = items.len() as f32 * tabs::MIN_WIDTH
                + items.len().saturating_sub(1) as f32 * tabs::GAP
                + said.iter().flatten().map(|(_, width)| *width).sum::<f32>()
                + items.iter().filter(|item| matches!(item, tabs::Item::Folded { .. })).count() as f32 * 40.0;
            if cell.is_none() && room >= needed { said } else { vec![None; self.tabs.len()] }
        };

        let tabs = items.iter().map(|item| {
            let ix = match item {
                tabs::Item::Tab(ix) => *ix,
                tabs::Item::Folded { root, tabs: members } => {
                    return self.folded_chip(root, members, tints.get(members[0]).copied().flatten(), cell, cx);
                }
            };
            let tab = &self.tabs[ix];
            let active = ix == self.active;
            let (name, folder) = self.tab_label(ix, cx);
            let field = self
                .renaming
                .as_ref()
                .filter(|renaming| renaming.tab == tab.id)
                .map(|renaming| renaming.field.clone());
            let renaming = field.is_some();
            let carried = DraggedTab {
                id: tab.id,
                from: ix,
                label: SharedString::from(name.clone()),
            };
            let leaves = tab.root.leaves();
            // Each pane has a disc, which says what it is and how it is. The pane
            // that is in front of the tab has the one in front, and the others lie
            // behind it, a little of each showing, as cards in a hand do.
            let mut badges = self.badges(&leaves, &agents);
            badges.sort_by_key(|badge| badge.pane != tab.focused);
            // An agent that says nothing is as its screen shows it.
            let seen_of = |id: &PaneId| self.panes.get(id).and_then(|pane| pane.seen);
            let wants = |id: &PaneId| {
                self.panes.get(id).is_some_and(|pane| pane.attention) || seen_of(id) == Some(Seen::Asking)
            };
            // How many of its panes want the user: more than one is told.
            let asking = leaves.iter().filter(|id| wants(id)).count();
            let group = SharedString::from(format!("tab-{}", tab.id));
            let discs = !badges.is_empty();
            // The discs of the panes, the first in front of the rest; with more than
            // three, how many more there are.
            let stack = discs.then(|| {
                const DISC: f32 = 20.0;
                // How much of a disc shows from behind the one in front of it.
                const PEEK: f32 = 8.0;
                let shown = badges.len().min(3);
                let more = badges.len() - shown;
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .w(px(DISC + PEEK * (shown - 1) as f32))
                            .h(px(DISC))
                            // The one at the back is painted first.
                            .children(badges.into_iter().take(3).enumerate().rev().map(|(n, badge)| {
                                let pane = badge.pane;
                                let said = badge.said.clone();
                                let ring = match badge.look {
                                    rail::Look::Working => Some(theme.accent),
                                    rail::Look::Waiting => Some(theme.waiting),
                                    rail::Look::Error => Some(theme.danger),
                                    _ => None,
                                };
                                probe::named(
                                    div()
                                        .id(("tab-disc", tab.id * 4 + n as u64))
                                        .absolute()
                                        .top_0()
                                        .left(px(PEEK * n as f32))
                                        .flex()
                                        .cursor_pointer()
                                        .tooltip(widgets::tip_of(said, Some("Click to go to it, right click to mark it"), theme))
                                        // A click on a disc is a click on that pane: it comes to the front.
                                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.select_tab_at(ix, window, cx);
                                            this.focus_pane(pane, window, cx);
                                        }))
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                                cx.stop_propagation();
                                                this.open_mark_menu(pane, f32::from(event.position.x), window, cx);
                                            }),
                                        )
                                        .child(
                                            widgets::disc(DISC, badge.tint, badge.face, ring, theme)
                                                // What is in front throws a little shadow on what is behind it.
                                                .when(n + 1 < shown, |disc| disc.shadow(deck_shadow(theme))),
                                        ),
                                    move || format!("tab-disc-{ix}-{n}"),
                                )
                            })),
                    )
                    .when(more > 0, |this| {
                        this.child(
                            div()
                                .flex_none()
                                .text_size(px(10.5))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(theme.text_faint)
                                .child(SharedString::from(format!("+{more}"))),
                        )
                    })
            });
            let chip = div()
                .id(("tab", tab.id))
                .group(group.clone())
                .relative()
                .h(px(28.0))
                .pl(px(if discs { 6.0 } else { 11.0 }))
                .pr(px(5.0))
                // When there are more tabs than fit, they all give way a little, down
                // to a width at which a name can still be read; past that the strip scrolls,
                // by whole tabs (`cell`).
                .min_w(px(if renaming {
                    200.0
                } else {
                    tabs::MIN_WIDTH + labels[ix].as_ref().map_or(0.0, |(_, width)| *width)
                }))
                .max_w(px(if renaming { 260.0 } else if discs && leaves.len() > 2 { 224.0 } else { 200.0 }))
                .flex_shrink(1.0)
                .when_some(cell.filter(|_| !renaming), |this, cell| {
                    this.w(px(cell)).min_w(px(cell)).max_w(px(cell)).flex_none()
                })
                .flex()
                .items_center()
                .gap(px(7.0))
                .rounded(px(widgets::RADIUS))
                .cursor_pointer()
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .when(active, |this| {
                    this.bg(theme.pill_active)
                        .border_color(theme.pill_active_border)
                })
                .when(!active, |this| this.hover(|style| style.bg(theme.pill_hover)).active(|style| style.bg(theme.pill_active)))
                .when(!renaming, |this| {
                    this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        if event.click_count() >= 2 {
                            this.start_rename(ix, window, cx);
                        } else {
                            this.select_tab_at(ix, window, cx);
                        }
                    }))
                    .on_drag(carried, move |carried, _, _, cx| {
                        cx.new(|_| TabGhost::new(carried.label.clone(), theme))
                    })
                })
                // Where a carried tab would land.
                .drag_over::<DraggedTab>(move |style, carried, _, _| {
                    if carried.from == ix {
                        style
                    } else {
                        style.bg(theme.pill_hover).border_color(theme.accent)
                    }
                })
                .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                    cx.stop_propagation();
                    this.drop_tab_on(carried.id, ix, cx);
                }))
                // A right click marks the pane that is in front in it.
                .when(!renaming, |this| {
                    this.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            if let Some(pane) = this.tabs.get(ix).map(|tab| tab.focused) {
                                this.open_mark_menu(pane, f32::from(event.position.x), window, cx);
                            }
                        }),
                    )
                })
                .when_some(labels[ix].clone().zip(tints.get(ix).copied().flatten()), |this, ((label, _), tint)| {
                    let colour: Hsla = gpui_kit::rgb(mark::TINTS[tint].1).into();
                    let root = self.tab_root_at(ix);
                    let named = projects::name_of(root.as_deref().unwrap_or(Path::new("")));
                    // The name of the project, which is also what folds its tabs into one chip.
                    this.child(probe::named(
                        widgets::pill(
                            ("tab-fold", tab.id),
                            18.0,
                            widgets::Colours {
                                fill: colour.opacity(0.16),
                                text: colour,
                                hover: colour.opacity(0.3),
                                press: colour.opacity(0.42),
                            },
                        )
                            .pl(px(7.0))
                            .pr(px(5.0))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .tooltip(widgets::tip_of(format!("Fold {named}"), Some("Its tabs become one chip: click that to unfold"), theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                if let Some(root) = root.as_deref() {
                                    this.fold_project(root, window, cx);
                                }
                            }))
                            .child(div().size(px(5.0)).flex_none().rounded_full().bg(colour))
                            .child(SharedString::from(label))
                            .child(glyph(assets::CHEVRON_DOWN, 8.0, colour.opacity(0.75))),
                        move || format!("tab-fold-{ix}"),
                    ))
                })
                .when_some(stack, |this, stack| this.child(stack))
                // A tab that was pinned to a project says so, and a click on it lets it go.
                .when_some(tab.pinned.as_deref().map(projects::name_of), |this, pinned_to| {
                    let colour: Hsla = tints
                        .get(ix)
                        .copied()
                        .flatten()
                        .map_or(theme.text_dim, |tint| gpui_kit::rgb(mark::TINTS[tint].1).into());
                    let id = tab.id;
                    this.child(probe::named(
                        widgets::pill(
                            ("tab-pin", id),
                            16.0,
                            widgets::Colours {
                                fill: gpui_kit::transparent_black(),
                                text: colour,
                                hover: colour.opacity(0.24),
                                press: colour.opacity(0.34),
                            },
                        )
                            .size(px(16.0))
                            .justify_center()
                            .tooltip(widgets::tip_of(
                                format!("Pinned to {pinned_to}"),
                                Some("It stays among that project's tabs. A click lets it go"),
                                theme,
                            ))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.set_pin(id, None, cx);
                            }))
                            .child(glyph(assets::PIN, 10.0, colour)),
                        move || format!("tab-pin-{ix}"),
                    ))
                })
                .child(match field {
                    Some(field) => div()
                        .flex_1()
                        .min_w_0()
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            match event.keystroke.key.as_str() {
                                "enter" => {
                                    cx.stop_propagation();
                                    this.finish_rename(true, true, window, cx);
                                }
                                "escape" => {
                                    cx.stop_propagation();
                                    this.finish_rename(false, true, window, cx);
                                }
                                _ => {}
                            }
                        }))
                        .child(field)
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_baseline()
                        .gap(px(6.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(12.5))
                        .child(
                            div()
                                .min_w_0()
                                .flex_shrink(1.0)
                                .overflow_hidden()
                                .text_ellipsis()
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(if active { theme.text } else { theme.text_dim })
                                .child(SharedString::from(name)),
                        )
                        .when_some(folder, |this, folder| {
                            this.child(
                                div()
                                    .min_w_0()
                                    .flex_shrink(2.0)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .text_size(px(11.5))
                                    .text_color(theme.text_faint)
                                    .child(SharedString::from(folder)),
                            )
                        })
                        .into_any_element(),
                })
                .when(asking > 1 && !renaming, |this| {
                    this.child(
                        div()
                            .flex_none()
                            .h(px(16.0))
                            .min_w(px(16.0))
                            .px(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.waiting.opacity(0.18))
                            .text_size(px(11.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.warn)
                            .child(SharedString::from(asking.to_string())),
                    )
                })
                .when(!renaming, |this| this.child(
                    div()
                        .id(("tab-close", tab.id))
                        .size(px(18.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .opacity(0.0)
                        .when(active, |this| this.opacity(0.7))
                        .group_hover(group, |style| style.opacity(0.9))
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.close_tab_at(ix, window, cx);
                        }))
                        .child(glyph(assets::CLOSE, 10.0, theme.text_dim)),
                ))
                // The colour of its project, as a line under the tab.
                .when_some(tints.get(ix).copied().flatten(), |this, tint| {
                    let colour: Hsla = gpui_kit::rgb(mark::TINTS[tint].1).into();
                    this.child(
                        div()
                            .absolute()
                            .left(px(10.0))
                            .right(px(10.0))
                            .bottom(px(2.0))
                            .h(px(2.0))
                            .rounded_full()
                            .bg(colour.opacity(if active { 0.95 } else { 0.6 })),
                    )
                });
            let chip = probe::named(chip, move || format!("tab-{ix}"));
            if widgets::moves() && self.arrived == Some(tab.id) {
                chip.with_animation(("tab-arrives", tab.id), Animation::new(widgets::ARRIVAL), |chip, done| {
                    chip.opacity(widgets::settle(done))
                })
                .into_any_element()
            } else {
                chip.into_any_element()
            }
        });

        // More tabs than the strip shows: a way to all of them, by name.
        let hidden = self.tab_scroll.max_offset().x > px(2.0);
        let count = self.tabs.len();

        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(BAR_HEIGHT))
            .pl(px(BAR_LEFT))
            .pr(px(14.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            // The window has no title bar of its own to drag it by, so the
            // empty parts of this one do the job.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(BAR_LEFT - 8.0))
                    .h_full()
                    .on_mouse_down(MouseButton::Left, drag_window),
            )
            .child(host)
            .child(div().w(px(1.0)).h(px(16.0)).flex_none().bg(theme.card_border))
            .child(
                div()
                    .id("tab-strip")
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .overflow_x_scroll()
                    .track_scroll(&self.tab_scroll)
                    .children(tabs),
            )
            .when(hidden, |this| {
                this.child(probe::named(
                    div()
                        .id("tabs-all")
                        .h(px(28.0))
                        .px(px(8.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .rounded(px(widgets::RADIUS))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .tooltip(widgets::tip("All tabs", Some("Go to a tab by its name"), None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx)))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text_dim)
                                .child(SharedString::from(count.to_string())),
                        )
                        .child(glyph(assets::CHEVRON_DOWN, 11.0, theme.text_faint)),
                    || "tabs-all".to_string(),
                ))
            })
            .child(probe::named(
                round_button("new-tab", assets::PLUS, theme, 28.0)
                    .tooltip(widgets::tip("New tab", None, Some("\u{2318}T".to_string()), theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        let cwd = this.current_directory(cx);
                        this.open_tab(cwd, None, window, cx);
                    }))
                    // Dropped past the last tab, a tab goes to the end.
                    .drag_over::<DraggedTab>(move |style, _, _, _| {
                        style.bg(theme.pill_hover)
                    })
                    .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                        let last = this.tabs.len().saturating_sub(1);
                        this.move_tab(carried.id, last, cx);
                    })),
                || "new-tab".to_string(),
            ))
            .child({
                let spare = self.spare.clone();
                div()
                    .flex_1()
                    .h_full()
                    .on_mouse_down(MouseButton::Left, drag_window)
                    // Takes no room: it is how wide the free space is.
                    .child(
                        canvas(move |bounds, _, _| spare.set(f32::from(bounds.size.width)), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
            })
            // With the files beside the panes, the project is told there, in the card.
            .when(!self.files.open, |this| this.child(self.render_project_chip(cx)))
            .child(probe::named(
                round_button("files", assets::FILES, theme, 28.0)
                    .selected(self.files.open)
                    .tooltip(widgets::tip(
                        "Files",
                        Some("The files of the project, beside the panes"),
                        Some("\u{2318}B".to_string()),
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
                || "files".to_string(),
            ))
            .child(probe::named(
                round_button("palette", assets::COMMAND, theme, 28.0)
                    .tooltip(widgets::tip(
                        "Commands",
                        Some("All that Cursio does, by name"),
                        Some("\u{2318}P".to_string()),
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_palette(window, cx);
                    })),
                || "palette".to_string(),
            ))
            .child(probe::named(
                round_button("point-screen", assets::SCAN, theme, 28.0)
                    // On another computer the picture could not be read there.
                    .when(self.machine.is_some(), |this| this.opacity(0.45))
                    .tooltip(widgets::tip(
                        "Show the agent the screen",
                        Some(if self.machine.is_some() {
                            "Not for a computer over ssh: the picture is a file of this Mac"
                        } else {
                            "Frame a part of the screen: the agent in this pane gets a picture of it"
                        }),
                        self.config
                            .region
                            .enabled
                            .then(|| crate::settings_ui::describe_key(true, &self.config.region.key)),
                        theme,
                    ))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::PointAtScreen))),
                || "point-screen".to_string(),
            ))
            .child(
                probe::named(
                    round_button("rail-menu", assets::RAIL, theme, 28.0)
                        .selected(self.rail_menu)
                        .tooltip(widgets::tip(
                            "Agent rail",
                            Some("The strip at the edge of the screen that tells how the agents are"),
                            None,
                            theme,
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_rail_menu(cx))),
                    || "rail-menu".to_string(),
                ),
            )
            .child(probe::named(
                round_button("settings", assets::SETTINGS, theme, 28.0)
                    .tooltip(widgets::tip(
                        "Settings",
                        Some("Shortcuts, agents, computers, the look; a click on it again puts it away"),
                        Some("\u{2318},".to_string()),
                        theme,
                    ))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::Settings))),
                || "settings".to_string(),
            ))
    }

    /// The project a tab is in: that of the pane in front of it, or else of
    /// any pane it has.
    fn tab_project(&self, tab: &Tab) -> Option<&Found> {
        let of = |id: &PaneId| self.panes.get(id).and_then(|pane| pane.project.as_ref());
        of(&tab.focused).or_else(|| tab.root.leaves().iter().find_map(of))
    }

    /// The folder of the project a tab is grouped under: the one it was pinned to, or else the one it is in.
    fn tab_group<'a>(&'a self, tab: &'a Tab) -> Option<&'a Path> {
        tabs::group_of(tab.pinned.as_deref(), self.tab_project(tab).map(|found| found.root.as_path()))
    }

    /// The folder of the project the tab at `ix` is grouped under, when it is in one.
    fn tab_root_at(&self, ix: usize) -> Option<PathBuf> {
        let tab = self.tabs.get(ix)?;
        self.tab_group(tab).map(Path::to_path_buf)
    }

    /// Whether the tab at `ix` is folded away: its project is folded, and it is not the one in front.
    fn tab_folded(&self, ix: usize) -> bool {
        ix != self.active && self.tab_root_at(ix).is_some_and(|root| self.folded.contains(&root))
    }

    /// What the strip shows: each tab, or one chip for the tabs of a folded project that stand together.
    fn strip_items(&self) -> Vec<tabs::Item> {
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
        tabs::strip_items(&roots, self.active, |root| self.folded.contains(root))
    }

    /// Brings the chip of the tab at `ix` into view in the strip (the chip that stands for it, if it is folded).
    fn scroll_to_tab(&self, ix: usize) {
        let slot = tabs::slot_of(&self.strip_items(), ix).unwrap_or(ix);
        self.tab_scroll.scroll_to_item(slot);
    }

    /// Folds the tabs of a project into one chip. The tab in front goes to another project's tab first,
    /// the next one on, or else the one before: the keyboard is never in a tab that is folded away.
    /// Whether it was done; when there is no tab of another project to stay at, it says so.
    fn fold_project(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let of_it = |this: &Self, ix: usize| this.tab_root_at(ix).as_deref() == Some(root);
        if !(0..self.tabs.len()).any(|ix| of_it(self, ix)) {
            return false;
        }
        if self.tabs.iter().enumerate().all(|(ix, _)| of_it(self, ix)) {
            self.say_here("Nothing to fold it into: all the tabs are of this project".to_string(), true, cx);
            return false;
        }
        if of_it(self, self.active) {
            let after = (self.active + 1..self.tabs.len()).find(|ix| !of_it(self, *ix));
            let before = (0..self.active).rev().find(|ix| !of_it(self, *ix));
            if let Some(ix) = after.or(before) {
                self.select_tab_at(ix, window, cx);
            }
        }
        self.folded.insert(root.to_path_buf());
        self.touch(cx);
        cx.notify();
        true
    }

    /// Puts the tabs of a folded project back in the strip.
    fn unfold_project(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.folded.remove(root) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// Folds the project of the tab in front.
    fn fold_front_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.tab_root_at(self.active) {
            Some(root) => {
                self.fold_project(&root, window, cx);
            }
            None => self.say_here("This tab is not in a project: there is nothing to fold it with".to_string(), true, cx),
        }
    }

    /// Every project's tabs back in the strip.
    fn unfold_all(&mut self, cx: &mut Context<Self>) {
        if !self.folded.is_empty() {
            self.folded.clear();
            self.touch(cx);
            cx.notify();
        }
    }

    /// The room the tabs have, as the last frame found it: what the strip is, and
    /// the free space after it.
    fn strip_room(&self) -> f32 {
        f32::from(self.tab_scroll.bounds().size.width) + self.spare.get()
    }

    /// The colour (an index into `mark::TINTS`) of the project each tab is in.
    /// There is none while one project or none is open: a colour that tells
    /// nothing is left out.
    fn tab_tints(&self) -> Vec<Option<usize>> {
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
        let mut distinct: Vec<&Path> = roots.iter().flatten().copied().collect();
        distinct.sort();
        distinct.dedup();
        if distinct.len() < 2 {
            return vec![None; roots.len()];
        }
        let tints = tabs::project_tints(&distinct);
        roots.iter().map(|root| root.and_then(|root| tints.get(root).copied())).collect()
    }

    /// The project that the pane in front is in, when it is in one.
    fn bar_project(&self) -> Option<Found> {
        self.tabs
            .get(self.active)
            .and_then(|tab| self.panes.get(&tab.focused))
            .and_then(|pane| pane.project.clone())
    }

    /// The project the pane in front is in, in the bar: its name and its branch.
    /// A click on it lists the projects (what ⌘O does), so that the way to
    /// another project is on the screen, and not only under a key.
    fn render_project_chip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let found = self.bar_project();
        let known = found.is_some();
        // The colour the project has among the tabs, when they show colours.
        let tint: Option<Hsla> = self
            .tab_tints()
            .get(self.active)
            .copied()
            .flatten()
            .map(|ix| gpui_kit::rgb(mark::TINTS[ix].1).into());
        let (name, branch) = match found {
            Some(found) => (projects::name_of(&found.root), found.branch),
            None => ("Projects".to_string(), None),
        };
        probe::named(
            div()
                .id("projects-chip")
                .h(px(28.0))
                .pl(px(9.0))
                .pr(px(10.0))
                .max_w(px(240.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded(px(widgets::RADIUS))
                .cursor_pointer()
                .hover(|style| style.bg(theme.pill_hover))
                .active(|style| style.bg(theme.pill_active))
                .tooltip(widgets::tip(
                    "Projects",
                    Some("Go to another project, or open one in a new tab"),
                    Some("\u{2318}O".to_string()),
                    theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                .child(glyph(assets::FOLDER, 13.0, tint.unwrap_or(if known { theme.text_dim } else { theme.text_faint })))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(if known { theme.text } else { theme.text_dim })
                        .child(SharedString::from(name)),
                )
                .when_some(branch, |this, branch| {
                    this.child(
                        div()
                            .min_w_0()
                            .max_w(px(110.0))
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(branch)),
                    )
                }),
            || "projects-chip".to_string(),
        )
    }

    /// The menu of the rail, under its button in the bar: whether it is there,
    /// on which edge, and a way to put it back in the middle of the edge. A
    /// click anywhere else closes it.
    fn render_rail_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let info = self.rail_info;
        // The word and what changes it on one line, and under them, in a line of
        // its own so that nothing is pushed out of the card, what it means.
        let row = |label: &'static str, hint: Option<&'static str>, control: gpui_kit::AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(label),
                        )
                        .child(control),
                )
                .children(hint.map(|hint| {
                    div().text_size(px(11.0)).line_height(px(15.0)).text_color(theme.text_faint).child(hint)
                }))
        };
        let shows = [("Smart", RailShow::Auto), ("Always", RailShow::Always), ("Off", RailShow::Never)];
        let show = widgets::segments().bg(theme.chip).children(shows.into_iter().enumerate().map(
            |(ix, (label, value))| {
                probe::named(
                    widgets::segment(("rail-show", ix), label, info.show == value, theme).on_click(cx.listener(
                        move |_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::RailPick(Pick::RailShow(value))),
                    )),
                    move || format!("rail-show-{}", label.to_lowercase()),
                )
            },
        ));
        let sides = [("Left", RailSide::Left), ("Right", RailSide::Right)];
        let side = widgets::segments().bg(theme.chip).children(sides.into_iter().enumerate().map(
            |(ix, (label, value))| {
                probe::named(
                    widgets::segment(("rail-side", ix), label, info.side == value, theme).on_click(cx.listener(
                        move |_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::RailPick(Pick::RailSide(value))),
                    )),
                    move || format!("rail-side-{}", label.to_lowercase()),
                )
            },
        ));
        let middle = probe::named(
            widgets::button("rail-middle", "Middle", widgets::Kind::Secondary, theme)
                .when(!info.moved, |this| this.opacity(0.45).cursor_default())
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    if info.moved {
                        cx.emit(WorkspaceEvent::RailMiddle);
                    }
                })),
            || "rail-middle".to_string(),
        );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            // Anywhere else closes it, the button that opened it too: the
            // click is the backdrop's, and does not go on to open it again.
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.rail_menu = false;
                    cx.notify();
                }),
            )
            .child(widgets::arrive(
                widgets::card(theme)
                    .absolute()
                    .top(px(BAR_HEIGHT - 6.0))
                    .right(px(12.0))
                    .w(px(318.0))
                    .p(px(14.0))
                    .gap(px(12.0))
                    // What is inside is not "anywhere else".
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("Agent rail"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(px(16.0))
                                    .text_color(theme.text_dim)
                                    .child("A notch at the edge of the screen with a mark for each agent. Point at it to open it."),
                            ),
                    )
                    .child(row(
                        "Show",
                        Some("Smart shows it while Cursio is not in front. Always shows it with Cursio in front too."),
                        show.into_any_element(),
                    ))
                    .child(row("Edge", None, side.into_any_element()))
                    .child(row("Position", Some("Drag it along the edge, or to the other one."), middle.into_any_element())),
                "rail-menu-card",
            ))
    }

    /// The menu to mark a pane with, under the bar: a colour and a picture to
    /// tell its agent by. Until one is chosen each is what it is without a
    /// mark: the colour of the kind, and the initials. A click anywhere else
    /// closes it.
    fn render_mark_menu(&self, menu: &MarkMenu, window_width: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        const WIDTH: f32 = 280.0;
        let theme = self.theme;
        let id = menu.pane;
        let mark = self.panes.get(&id)?.mark;
        let agents = self.agents(cx);
        let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), id));
        let title = agent.map_or_else(|| "This pane".to_string(), |agent| agent.title().to_string());
        let kind = agent.map_or("shell".to_string(), |agent| agent.name.clone());
        // What it is told by without a picture of its own choosing.
        let own = own_face(agent, false);
        let tint = mark.tint_rgb().unwrap_or_else(|| mark::auto_rgb(&kind));
        let preview = widgets::disc(
            34.0,
            tint,
            match mark.glyph_path() {
                Some(path) => widgets::Face::Glyph(path),
                None => own.clone(),
            },
            None,
            theme,
        );

        // What a row is about, and what it is now.
        let label = |what: &'static str, now: String| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(what))
                .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(now)))
        };

        let swatches = mark::TINTS.iter().enumerate().map(|(ix, (name, rgb))| {
            let chosen = mark.tint == Some(ix);
            let colour: Hsla = gpui_kit::rgb(*rgb).into();
            probe::named(
                div()
                    .id(("mark-tint", ix))
                    .size(px(26.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .border_2()
                    .border_color(if chosen { theme.text } else { gpui_kit::transparent_black() })
                    .when(!chosen, |this| this.hover(|style| style.border_color(theme.text_faint)))
                    .child(div().size(px(16.0)).rounded_full().bg(colour))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let now = this.panes.get(&id).map(|pane| pane.mark).unwrap_or_default();
                        // The colour that is chosen, chosen again, is the kind's own.
                        let tint = if now.tint == Some(ix) { None } else { Some(ix) };
                        this.set_mark(id, now.with_tint(tint), cx);
                    })),
                move || format!("mark-tint-{name}"),
            )
            .into_any_element()
        });

        let faces = std::iter::once(None).chain((0..mark::GLYPHS.len()).map(Some)).map(|choice: Option<usize>| {
            let chosen = mark.glyph == choice;
            let name = choice.map_or("own", |ix| mark::GLYPHS[ix].0);
            probe::named(
                div()
                    .id(("mark-glyph", choice.map_or(0, |ix| ix + 1)))
                    .size(px(26.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(widgets::RADIUS - 1.0))
                    .cursor_pointer()
                    .border_1()
                    .when(chosen, |this| this.bg(theme.pill_active).border_color(theme.accent))
                    .when(!chosen, |this| this.border_color(gpui_kit::transparent_black()).hover(|style| style.bg(theme.pill_hover)).active(|style| style.bg(theme.pill_active)))
                    .child(match choice {
                        Some(ix) => glyph(mark::GLYPHS[ix].1, 15.0, if chosen { theme.text } else { theme.text_dim }).into_any_element(),
                        // Its own: the logo of the program, when it has one.
                        None => match &own {
                            widgets::Face::Logo(path) => glyph(path, 15.0, if chosen { theme.text } else { theme.text_dim }).into_any_element(),
                            _ => div()
                                .text_size(px(11.0))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .text_color(if chosen { theme.text } else { theme.text_dim })
                                .child("Aa")
                                .into_any_element(),
                        },
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let now = this.panes.get(&id).map(|pane| pane.mark).unwrap_or_default();
                        this.set_mark(id, now.with_glyph(choice), cx);
                    })),
                move || format!("mark-glyph-{name}"),
            )
            .into_any_element()
        });

        let reset = probe::named(
            widgets::button("mark-reset", "Reset", widgets::Kind::Quiet, theme)
                .when(mark.is_empty(), |this| this.opacity(0.4).cursor_default())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.set_mark(id, Mark::default(), cx);
                })),
            || "mark-reset".to_string(),
        );

        let left = (menu.at - 24.0).clamp(8.0, (window_width - WIDTH - 8.0).max(8.0));
        let close = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_mark_menu(window, cx));
        let close_again = cx.listener(|this, _: &MouseDownEvent, window, cx| this.close_mark_menu(window, cx));
        Some(
            div()
                .id("mark-menu")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&self.mark_focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close_mark_menu(window, cx);
                    }
                }))
                // Anywhere else closes it.
                .on_mouse_down(MouseButton::Left, close)
                .on_mouse_down(MouseButton::Right, close_again)
                .child(widgets::arrive(
                    widgets::card(theme)
                        .absolute()
                        .top(px(BAR_HEIGHT - 6.0))
                        .left(px(left))
                        .w(px(WIDTH))
                        .p(px(14.0))
                        .gap(px(12.0))
                        // What is inside is not "anywhere else".
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(preview)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(13.5))
                                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child(SharedString::from(title)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .line_height(px(16.0))
                                                .text_color(theme.text_dim)
                                                .child("How it is told apart in the tabs and the rail."),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(label(
                                    "Colour",
                                    mark.tint.and_then(|ix| mark::TINTS.get(ix)).map_or("its kind's own".to_string(), |(name, _)| (*name).to_string()),
                                ))
                                .child(div().flex().items_center().justify_between().children(swatches)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(label(
                                    "Picture",
                                    mark.glyph.and_then(|ix| mark::GLYPHS.get(ix)).map_or(
                                        match (&own, agent.is_some()) {
                                            (widgets::Face::Logo(_), _) => "its logo",
                                            (_, true) => "its initials",
                                            _ => "the prompt",
                                        }
                                        .to_string(),
                                        |(name, _)| (*name).to_string(),
                                    ),
                                ))
                                .child(div().flex().flex_wrap().gap(px(4.0)).children(faces)),
                        )
                        .child(div().flex().items_center().justify_end().child(reset)),
                    "mark-menu-card",
                ))
                .into_any_element(),
        )
    }

    fn render_pane(
        &self,
        id: PaneId,
        rect: Rect,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let pane = &self.panes[&id];
        let shows_chat = pane.shows_chat();
        let has_chat = pane.chat.is_some();
        // The form it would be switched to, when the agent in the pane has both.
        let switch_to = self.form_to_switch_to(id, cx);
        let (heading, dir, exited, lost, reconnecting, status, process) = {
            let terminal = pane.terminal.read(cx);
            (
                terminal.heading(),
                terminal.short_dir(),
                terminal.exited,
                terminal.lost,
                terminal.reconnecting,
                terminal.status.clone(),
                terminal.process.clone(),
            )
        };
        // An agent that does not say how it is, and why.
        let silence = self
            .silence_of(process.as_deref(), status.is_some(), pane.seen.is_some())
            .filter(|_| exited.is_none() && !lost);
        // What an agent in the pane says of itself: a word, in a colour.
        let said = match &status {
            Some(status) if status.state == AgentState::Working && pane.seen == Some(Seen::Asking) => {
                Some(("waiting", theme.warn))
            }
            Some(status) => Some(match status.state {
                AgentState::Working => ("working", theme.accent),
                AgentState::Waiting => ("waiting", theme.warn),
                AgentState::Done => ("done", theme.text_dim),
                AgentState::Error => ("failed", theme.danger),
            }),
            // One that says nothing is as its screen shows it.
            None => match pane.seen {
                Some(Seen::Working) => Some(("working", theme.accent)),
                Some(Seen::Asking) => Some(("waiting", theme.warn)),
                None => None,
            },
        };
        let said_message = status.as_ref().and_then(|status| status.message.clone());
        // The branch of the project it is in.
        let branch = pane.project.as_ref().and_then(|project| project.branch.clone()).filter(|_| exited.is_none() && !lost);
        // The helpers it has at work (its subagents).
        let helpers = status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count());
        // A program that looks like an agent, and is not known to be one.
        let suggestion = self.suggestion(id).filter(|_| exited.is_none() && !lost);
        let group = SharedString::from(format!("pane-{id}"));
        let multiple = self.layout.panes.len() > 1;

        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.0))
            .opacity(0.0)
            .group_hover(group.clone(), |style| style.opacity(1.0))
            .child(probe::named(
                round_button(("pane-split-right", id), assets::SPLIT_RIGHT, theme, 22.0)
                    .tooltip(widgets::tip("Split right", None, Some("\u{2318}D".to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.focus_pane(id, window, cx);
                        this.split(Axis::Columns, window, cx);
                    })),
                move || format!("pane-split-right-{id}"),
            ))
            .child(probe::named(
                round_button(("pane-split-down", id), assets::SPLIT_DOWN, theme, 22.0)
                    .tooltip(widgets::tip("Split down", None, Some("\u{21e7}\u{2318}D".to_string()), theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.focus_pane(id, window, cx);
                        this.split(Axis::Rows, window, cx);
                    })),
                move || format!("pane-split-down-{id}"),
            ))
            .child(
                round_button(("pane-close", id), assets::CLOSE, theme, 22.0).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.close_pane_by_id(id, window, cx);
                    },
                )),
            );

        let header = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .pl(px(14.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.focus_pane(id, window, cx);
                }),
            )
            .child(
                div()
                    .size(px(7.0))
                    .flex_none()
                    .rounded_full()
                    .bg(if exited.is_some() || lost {
                        theme.danger
                    } else if let Some((_, color)) = said {
                        color
                    } else if focused && multiple {
                        theme.accent
                    } else {
                        theme.text_faint
                    }),
            )
            .child(
                div()
                    .min_w_0()
                    .max_w(px(320.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if focused { theme.text } else { theme.text_dim })
                    .child(SharedString::from(heading)),
            )
            // A conversation that the agent tells is shown in its own way; its screen is the other choice. An agent
            // that has both forms (Claude Code, Codex, omp) is in either at any time: the other one is put in the
            // place of this one, and goes on from the session.
            .when(has_chat || switch_to.is_some(), |this| {
                this.child(
                    div().flex_none().child(
                        TabBar::new(("pane-view", id))
                            .segmented()
                            .with_size(Size::XSmall)
                            .selected_index(if shows_chat { 0 } else { 1 })
                            .on_click(cx.listener(move |this, ix: &usize, window, cx| {
                                let want = if *ix == 0 { Form::Chat } else { Form::Terminal };
                                match this.form_to_switch_to(id, cx) {
                                    Some(to) if to == want => this.switch_form(id, window, cx),
                                    Some(_) => {}
                                    None => this.show_chat(id, want == Form::Chat, window, cx),
                                }
                            }))
                            .child(probe::named(ViewTab::new().label("Chat"), move || format!("pane-chat-{id}")))
                            .child(probe::named(ViewTab::new().label("Terminal"), move || format!("pane-screen-{id}"))),
                    ),
                )
            })
            .when_some(branch, |this, branch| {
                this.child(probe::named(
                    div()
                        .flex_none()
                        .max_w(px(120.0))
                        .truncate()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(theme.chip)
                        .text_size(px(11.0))
                        .text_color(theme.text_dim)
                        .child(SharedString::from(branch)),
                    move || format!("pane-branch-{id}"),
                ))
            })
            .when_some(said.filter(|_| exited.is_none() && !lost), |this, (word, color)| {
                this.child(
                    div()
                        .flex_none()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(color.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(color)
                        .child(word),
                )
            })
            .when(helpers > 0 && exited.is_none() && !lost, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(theme.accent.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.accent)
                        .child(SharedString::from(format!(
                            "{helpers} subagent{}",
                            if helpers == 1 { "" } else { "s" }
                        ))),
                )
            })
            .when_some(silence, |this, silence| {
                let which = silence.agent();
                this.child(
                    div()
                        .id(("pane-silent", id))
                        .flex_none()
                        .h(px(20.0))
                        .pl(px(8.0))
                        .pr(px(3.0))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .rounded_full()
                        .bg(theme.warn.opacity(0.14))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.warn)
                        .child(match silence {
                            rail::Silence::SetUp(_) => "Can\u{2019}t see its state",
                            rail::Silence::Restart(_) => "Restart it to see its state",
                        })
                        .when(matches!(silence, rail::Silence::SetUp(_)), |this| {
                            this.child(
                                widgets::pill(
                                    ("pane-set-up", id),
                                    15.0,
                                    widgets::Colours {
                                        fill: theme.warn,
                                        text: theme.on_fill,
                                        hover: theme.warn.opacity(0.85),
                                        press: theme.warn.opacity(0.7),
                                    },
                                )
                                    .px(px(7.0))
                                    .text_size(px(11.0))
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .child(SharedString::from(format!("Set up {}", which.title())))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.set_up_pane(id, cx);
                                    })),
                            )
                        }),
                )
            })
            .when_some(suggestion, |this, program| {
                let track = program.clone();
                this.child(
                    div()
                        .id(("pane-looks", id))
                        .flex_none()
                        .h(px(20.0))
                        .pl(px(8.0))
                        .pr(px(3.0))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .rounded_full()
                        .bg(theme.accent.opacity(0.12))
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(theme.accent)
                        .child("Looks like an agent")
                        .child(
                            widgets::pill(
                                ("pane-track", id),
                                15.0,
                                widgets::Colours {
                                    fill: theme.accent,
                                    text: theme.on_fill,
                                    hover: theme.accent.opacity(0.85),
                                    press: theme.accent.opacity(0.7),
                                },
                            )
                                .px(px(7.0))
                                .text_size(px(11.0))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .child("Track")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.teach(&track, id, cx);
                                })),
                        )
                        .child(
                            round_button(("pane-not-agent", id), assets::CLOSE, theme, 17.0).on_click(
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.not_an_agent(&program, cx);
                                }),
                            ),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.0))
                    .text_color(if said_message.is_some() && exited.is_none() && !lost {
                        theme.text_dim
                    } else {
                        theme.text_faint
                    })
                    .child(SharedString::from(match (exited, dir) {
                        _ if lost => "the session server went away".to_string(),
                        _ if reconnecting => "reconnecting to the session server…".to_string(),
                        (Some(code), _) => format!("exited with code {code}"),
                        // What the agent says matters more than where it is.
                        (None, _) if said_message.is_some() => said_message.clone().unwrap_or_default(),
                        (None, Some(dir)) => dir,
                        (None, None) => String::new(),
                    })),
            )
            .child(controls);

        div()
            .id(("pane", id))
            .group(group)
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .bg(theme.card)
            .border_1()
            .border_color(if focused && multiple {
                theme.card_focus_border
            } else {
                theme.card_border
            })
            .shadow(soft_shadow(theme.card_shadow, 18.0))
            .when_some(pane.flash, |this, flash| {
                let glow = div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(CARD_RADIUS))
                    .border_2()
                    .border_color(theme.accent)
                    .bg(theme.accent.opacity(0.07));
                if cx.reduce_motion() {
                    // A flash that moves is no use to someone who asked for
                    // less of that: it stays, still, for as long as it lasts.
                    this.child(glow.opacity(0.7))
                } else {
                    this.child(glow.with_animation(
                        ("bell", flash),
                        Animation::new(FLASH).with_easing(|delta| 1.0 - delta * delta),
                        |glow, delta| glow.opacity(delta.clamp(0.0, 1.0)),
                    ))
                }
            })
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .px(px(12.0))
                    .pb(px(10.0))
                    .when(!shows_chat, |this| this.child(pane.view.clone()))
                    .when_some(pane.chat.clone().filter(|_| shows_chat), |this, chat| this.child(chat))
                    // Outside the terminal's own view, so that its keys (paste,
                    // select all) are not the find field's.
                    .children(pane.view.read(cx).find.clone().filter(|_| !shows_chat))
                    .when_some(pane.note.as_ref(), |this, note| {
                        this.child(pane_note(note, theme, cx.reduce_motion()))
                    }),
            )
    }

    /// The files of the project, a card at the left of the window.
    fn render_files(&self, rect: Rect, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let tree = self.files.tree.as_ref();
        let name = match (&self.machine, tree) {
            (_, Some(tree)) => tree
                .root()
                .file_name()
                .map_or_else(|| "/".to_string(), |name| name.to_string_lossy().into_owned()),
            (Some(machine), None) => machine.clone(),
            (None, None) => "Files".to_string(),
        };
        let branch = tree.and_then(|tree| tree.branch()).map(str::to_string);
        let searching = !self.files_query(cx).is_empty();
        // What has changed in the project: a count that is clicked to see only those.
        let changed = tree.map_or(0, |tree| tree.changed());
        let only = self.files.changed_only && changed > 0;
        let changes_chip = (changed > 0 && self.files.card.view == card::View::Files).then(|| {
            probe::named(
                widgets::pill(
                    "files-changes",
                    22.0,
                    widgets::Colours {
                        fill: if only { theme.warn.opacity(0.16) } else { theme.chip },
                        text: if only { theme.text } else { theme.text_dim },
                        hover: if only { theme.warn.opacity(0.26) } else { theme.pill_hover },
                        press: if only { theme.warn.opacity(0.34) } else { theme.pill_active },
                    },
                )
                    .px(px(8.0))
                    .border_1()
                    .border_color(if only { theme.warn.opacity(0.45) } else { gpui_kit::transparent_black() })
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .child(div().size(px(6.0)).rounded_full().bg(theme.warn))
                    .child(SharedString::from(changed.to_string()))
                    .tooltip(widgets::tip(
                        "Changed since the last commit",
                        Some(if only { "Click to see all the files again" } else { "Click to see only these files" }),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.files.changed_only = !this.files.changed_only;
                        cx.notify();
                    })),
                || "files-changes".to_string(),
            )
        });
        // The name of the project is where the others are gone to from.
        let switchable = self.machine.is_none() || self.far.is_some();
        let header = div()
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .pl(px(8.0))
            .pr(px(8.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(probe::named(
                div()
                    .id("files-project")
                    .min_w_0()
                    .h(px(24.0))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .rounded(px(widgets::RADIUS))
                    .when(switchable, |this| {
                        this.cursor_pointer()
                            .hover(|style| style.bg(theme.chip))
                            .active(|style| style.bg(theme.pill_active))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                    })
                    .child(glyph(assets::FOLDER, 13.0, theme.text_dim))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(name)),
                    )
                    .when_some(branch, |this, branch| {
                        this.child(
                            div()
                                .flex_none()
                                .max_w(px(92.0))
                                .truncate()
                                .px(px(7.0))
                                .py(px(1.0))
                                .rounded_full()
                                .bg(theme.chip)
                                .text_size(px(11.0))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(branch)),
                        )
                    })
                    .when(switchable, |this| this.child(glyph(assets::CHEVRON_DOWN, 11.0, theme.text_faint))),
                || "files-project".to_string(),
            ))
            .child(div().flex_1())
            .children(changes_chip)
            .child(probe::named(
                round_button("files-close", assets::CLOSE, theme, 22.0)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
                || "files-close".to_string(),
            ));
        let said = |text: String| {
            div()
                .px(px(14.0))
                .py(px(6.0))
                .text_size(px(12.0))
                .text_color(theme.text_faint)
                .child(SharedString::from(text))
                .into_any_element()
        };
        // Where a file is looked for by a few letters of its name.
        let search = (tree.is_some() && self.files.card.view == card::View::Files).then(|| {
            let field = self.files.search.clone();
            let focused = field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window));
            probe::named(
                div()
                    .id("files-search")
                    .mx(px(10.0))
                    .mb(px(6.0))
                    .h(px(28.0))
                    .px(px(9.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .rounded(px(widgets::RADIUS))
                    .bg(theme.chip)
                    .border_1()
                    .border_color(if focused { theme.accent } else { gpui_kit::transparent_black() })
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            this.find_file(window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(glyph(assets::SEARCH, 13.0, theme.text_dim))
                    .child(match field {
                        Some(field) => div()
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                this.search_key(event, window, cx);
                            }))
                            .child(field)
                            .into_any_element(),
                        None => div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .text_color(theme.text_faint)
                            .child("Find a file")
                            .into_any_element(),
                    })
                    .when(searching, |row| {
                        row.child(probe::named(
                            round_button("files-search-clear", assets::CLOSE, theme, 18.0)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.end_search(window, cx))),
                            || "files-search-clear".to_string(),
                        ))
                    }),
                || "files-search".to_string(),
            )
        });
        // On another computer, the computer is the first thing the foot of the card says.
        let machine_said = self.machine.clone();
        let footer = move |text: &'static str| {
            div()
                .flex_none()
                .px(px(14.0))
                .py(px(8.0))
                .border_t_1()
                .border_color(theme.card_border)
                .text_size(px(11.0))
                .text_color(theme.text_faint)
                .child(SharedString::from(match &machine_said {
                    Some(machine) => format!("{machine} \u{b7} {text}"),
                    None => text.to_string(),
                }))
        };
        // What went wrong in reaching the other computer, in a few lines.
        let trouble = self.files.trouble.as_ref().map(|trouble| {
            let lines: Vec<&str> = trouble.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
            let head = lines.iter().take(3).copied().collect::<Vec<_>>().join(" ");
            div()
                .mx(px(10.0))
                .mb(px(6.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(widgets::RADIUS))
                .bg(theme.warn.opacity(0.10))
                .border_1()
                .border_color(theme.warn.opacity(0.35))
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .child(SharedString::from(head))
        });
        let body = match tree {
            _ if self.files.card.view == card::View::Sessions => self.card_sessions(cx),
            _ if self.files.card.view == card::View::Changes => self.card_changes(cx),
            None => match (&self.machine, &self.files.trouble) {
                (Some(machine), None) if self.far.is_some() => said(format!("Looking at {machine}\u{2026}")),
                (Some(machine), None) => said(format!("{machine} is not in the config any more.")),
                (Some(_), Some(_)) => div().flex_1().min_h_0().children(trouble).into_any_element(),
                (None, _) => said("There is no folder to show.".to_string()),
            },
            Some(tree) if searching => {
                let list = match &self.files.index {
                    Some(index) if index.root == tree.root() => {
                        if self.files.found.is_empty() {
                            said("No file goes with that.".to_string())
                        } else {
                            let mut list = div()
                                .id("files-found")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .track_scroll(&self.files.results)
                                .px(px(6.0))
                                .pb(px(8.0))
                                .flex()
                                .flex_col();
                            for (ix, at) in self.files.found.iter().enumerate() {
                                if let Some(relative) = index.files.get(*at) {
                                    list = list.child(self.found_row(ix, relative, tree.root(), cx));
                                }
                            }
                            widgets::scrolling(list, &self.files.results).into_any_element()
                        }
                    }
                    _ => said("Reading the files\u{2026}".to_string()),
                };
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(footer("\u{21b5} puts it in the prompt \u{b7} esc back"))
                    .into_any_element()
            }
            Some(tree) => match self.files.list.clone() {
                Some(list) if self.files.list_rows > 0 => {
                    let this = cx.entity();
                    let shown = files_list::Shown {
                        theme,
                        root: tree.root().to_path_buf(),
                        listed: only,
                        looks: self.files.looks.clone(),
                        clicked: Rc::new({
                            let this = this.clone();
                            move |path, window, cx| {
                                let path = path.to_path_buf();
                                this.update(cx, |this, cx| this.file_clicked(&path, false, window, cx));
                            }
                        }),
                        menu: Rc::new(move |path, dir, at, window, cx| {
                            this.update(cx, |this, cx| this.open_files_menu(path, dir, at, window, cx));
                        }),
                    };
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .children(trouble)
                        .child(div().flex_1().min_h_0().px(px(6.0)).pb(px(8.0)).child(files_list::view(&list, shown, cx)))
                        .child(footer("Click a file to put its name in the prompt"))
                        .into_any_element()
                }
                _ => said("Nothing in this folder.".to_string()),
            },
        };
        div()
            .id("files")
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .bg(theme.card)
            .border_1()
            .border_color(theme.card_border)
            .shadow(soft_shadow(theme.card_shadow, 18.0))
            .child(header)
            .child(self.card_switch(cx))
            .children(search)
            .child(body)
    }

    /// The edge of the card of the files, which is taken to make it wider or
    /// narrower, and clicked twice to give it its width back.
    fn render_files_edge(&self, rect: Rect, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let resizing = self.files.resizing;
        let group = SharedString::from("files-edge");
        probe::named(
            div()
                .id("files-edge")
                .group(group.clone())
                .absolute()
                .left(px(rect.x + rect.w - 5.0))
                .top(px(rect.y))
                .w(px(10.0))
                .h(px(rect.h))
                .flex()
                .items_center()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        if event.click_count >= 2 {
                            this.files.width = None;
                            this.files.resizing = false;
                            this.touch(cx);
                        } else {
                            this.files.resizing = true;
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .w(px(3.0))
                        .h(px(44.0))
                        .rounded_full()
                        .bg(if resizing { theme.text_faint } else { gpui_kit::transparent_black() })
                        .group_hover(group, |style| style.bg(theme.text_faint)),
                ),
            || "files-edge".to_string(),
        )
    }

    /// One line of what was found for what was typed: the name of the file,
    /// and the folders it is in.
    fn found_row(&self, index: usize, relative: &str, root: &Path, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (folders, name) = relative.rsplit_once('/').unwrap_or(("", relative));
        let (clicked, menu) = (root.join(relative), root.join(relative));
        let line = div()
            .id(("found", index))
            .w_full()
            .h(px(24.0))
            .flex_none()
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .rounded(px(7.0))
            .cursor_pointer()
            .when(index == self.files.pick, |this| this.bg(theme.row_selected))
            .hover(|style| style.bg(theme.pill_hover))
            .active(|style| style.bg(theme.pill_active))
            .child(glyph(assets::FILE, 14.0, theme.text_faint))
            .child(
                div()
                    .flex_none()
                    .max_w(px(150.0))
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .child(SharedString::from(name.to_string())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(folders.to_string())),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.found_clicked(&clicked, window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_files_menu(menu.clone(), false, event.position, window, cx);
                }),
            );
        probe::named(line, || format!("files-found-{}", probe::slug(relative, || index.to_string()))).into_any_element()
    }

    /// The menu of a pane: what the right button brings up in it.
    fn render_pane_menu(&self, menu: &PaneMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_pane_menu(window, cx));
        });
        widgets::popup_layer("pane-menu", &menu.popup, menu.at, away)
    }

    /// The menu of a file or a folder of the files.
    fn render_files_menu(&self, menu: &FilesMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_files_menu(window, cx));
        });
        widgets::popup_layer("files-menu", &menu.popup, menu.at, away)
    }

    /// The list of agents that something is to be sent to one of: each with its
    /// disc, its name, and where it is, with the first lit for the keyboard.
    fn render_pick(&self, pick: &AgentPick, window_size: (f32, f32), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let height = widgets::menu_height(pick.choices.len(), 0) + 26.0;
        let mut rows: Vec<gpui_kit::AnyElement> = vec![div()
            .px(px(10.0))
            .pt(px(4.0))
            .pb(px(6.0))
            .text_size(px(11.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(theme.text_faint)
            .child(pick.send.question())
            .into_any_element()];
        for (ix, choice) in pick.choices.iter().enumerate() {
            let ring = match choice.look {
                rail::Look::Working => Some(theme.accent),
                rail::Look::Waiting => Some(theme.waiting),
                rail::Look::Error => Some(theme.danger),
                _ => None,
            };
            let hint = match (&choice.place, ix < 9) {
                (Some(place), true) => format!("{place}  \u{b7}  {}", ix + 1),
                (Some(place), false) => place.clone(),
                (None, true) => (ix + 1).to_string(),
                (None, false) => String::new(),
            };
            rows.push(
                probe::named(
                    widgets::menu_row(
                        ("pick-item", ix),
                        choice.name.clone(),
                        Some(hint.into()),
                        Some(widgets::disc(20.0, choice.tint, choice.face.clone(), ring, theme).into_any_element()),
                        true,
                        pick.cursor == ix,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.pick_do(ix, window, cx);
                    })),
                    move || format!("pick-{ix}"),
                )
                .into_any_element(),
            );
        }
        let this = cx.entity();
        let dismiss: widgets::MenuDismiss = Rc::new({
            let this = this.clone();
            move |window, cx| this.update(cx, |this, cx| this.close_pick(window, cx))
        });
        let keys: widgets::MenuKeys =
            Rc::new(move |event, window, cx| this.update(cx, |this, cx| this.pick_key(event, window, cx)));
        widgets::menu_overlay("pick", &self.pick_focus, pick.at, window_size, 280.0, height, rows, Some(keys), dismiss, theme)
    }

    fn render_divider(
        &self,
        index: usize,
        divider: &Divider,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let rect = divider.rect;
        let group = SharedString::from(format!("divider-{index}"));
        let axis = divider.axis;
        let path = divider.path.clone();
        let parent = divider.parent;
        let handle = div()
            .rounded_full()
            .bg(gpui_kit::transparent_black())
            .group_hover(group.clone(), |style| style.bg(theme.text_faint));
        let handle = match axis {
            Axis::Columns => handle.w(px(3.0)).h(px(44.0)),
            Axis::Rows => handle.h(px(3.0)).w(px(44.0)),
        };
        div()
            .id(("divider", index))
            .group(group)
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .items_center()
            .justify_center()
            .when(axis == Axis::Columns, |this| this.cursor_col_resize())
            .when(axis == Axis::Rows, |this| this.cursor_row_resize())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.drag = Some(Drag {
                        path: path.clone(),
                        axis,
                        parent,
                    });
                    cx.notify();
                }),
            )
            .child(handle)
    }
}

pub(crate) fn drag_window(event: &MouseDownEvent, window: &mut Window, _: &mut gpui_kit::App) {
    if event.click_count >= 2 {
        window.titlebar_double_click();
    } else {
        window.start_window_move();
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The last pane closing quits the app, but a frame may still be asked
        // for before that happens.
        if self.tabs.is_empty() {
            return div().size_full();
        }
        // The strip of tabs is laid out by the room the last frame found for it, and
        // that room changes with what is laid out (the button that lists the tabs
        // is there or not, and its number is wider): when it did, once more.
        let seen = (
            self.strip_room(),
            self.strip_items().len(),
            self.tab_scroll.max_offset().x > px(2.0),
        );
        if (seen.0 - self.strip_seen.0).abs() > 0.5 || seen.1 != self.strip_seen.1 || seen.2 != self.strip_seen.2 {
            self.strip_seen = seen;
            self.strip_settling = true;
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        } else if self.strip_settling {
            // What is laid out and the room agree now: the strip is put on a whole tab,
            // and the one in front is in view.
            self.strip_settling = false;
            if let Some(cell) = tabs::cell_width(seen.0, seen.1) {
                let step = cell + tabs::GAP;
                let at = -f32::from(self.tab_scroll.offset().x);
                let snapped = ((at / step).round() * step).clamp(0.0, f32::from(self.tab_scroll.max_offset().x));
                self.tab_scroll.set_offset(point(px(-snapped), px(0.0)));
            }
            self.scroll_to_tab(self.active);
        }
        // The tab in front is where the keyboard is: its project is not folded away, however it came to be in front.
        if let Some(root) = self.tab_root_at(self.active)
            && self.folded.remove(&root)
        {
            self.touch(cx);
        }
        // The tab being named may have gone away since.
        if self
            .renaming
            .as_ref()
            .is_some_and(|renaming| !self.tabs.iter().any(|tab| tab.id == renaming.tab))
        {
            self.renaming = None;
        }
        // Clicking anywhere else takes the keyboard from the name, and that
        // ends the renaming. (Asked here rather than of a focus event, which
        // a window that is not the active one is not sent.)
        if self
            .renaming
            .as_ref()
            .is_some_and(|renaming| !renaming.field.read(cx).focus.is_focused(window))
        {
            self.finish_rename(true, false, window, cx);
        }
        // The same for the name of a session that is being typed in the card.
        self.naming_left(window, cx);
        // The pane being marked may have gone away since.
        if self.mark_menu.as_ref().is_some_and(|menu| !self.panes.contains_key(&menu.pane)) {
            self.mark_menu = None;
        }
        // The keyboard does not stay in a menu that is not there any more.
        if self.mark_menu.is_none() && self.mark_focus.is_focused(window) {
            self.focus_current(window, cx);
        }
        if self.files_menu.is_none() && self.files_menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        // The pane that was asked of may have gone away since.
        if self.pane_menu.as_ref().is_some_and(|menu| !self.panes.contains_key(&menu.pane)) {
            self.pane_menu = None;
        }
        if self.pane_menu.is_none() && self.pane_menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        // The agents that were to be picked from may have gone away since.
        if let Some(pick) = self.pick.as_mut() {
            pick.choices.retain(|choice| self.panes.contains_key(&choice.pane));
            pick.cursor = pick.cursor.min(pick.choices.len().saturating_sub(1));
            if pick.choices.is_empty() {
                self.pick = None;
            }
        }
        if self.pick.is_none() && self.pick_focus.is_focused(window) {
            self.focus_current(window, cx);
        }
        if !self.card_peeking() && self.peek_focus.is_focused(window) {
            self.focus_current(window, cx);
        }
        self.card_keep_keyboard(window, cx);
        let viewport = window.viewport_size();
        // The lines of the files that were there are not, perhaps.
        probe::forget_named("file-");
        probe::forget_named("files-");
        probe::forget_named("card-");
        probe::forget_named("session-");
        probe::forget_named("change-");
        probe::forget_named("peek-");
        probe::forget_named("review-");
        probe::forget_named("pane-menu-");
        probe::forget_named("pick-");
        probe::forget_named("pane-branch-");
        probe::forget_named("pane-split-");
        probe::forget_named("projects-");
        probe::forget_named("tabs-");
        probe::forget_named("tab-fold");
        probe::forget_tabs();
        self.follow_files(cx);
        self.follow_projects(cx);
        // The files take the left of the window, and the panes what is left of it.
        let files_width = self.files_width(f32::from(viewport.width));
        let beside = if self.files.open { files_width + GAP } else { 0.0 };
        let area = Rect::new(
            INSET + beside,
            BAR_HEIGHT,
            (f32::from(viewport.width) - 2.0 * INSET - beside).max(0.0),
            (f32::from(viewport.height) - BAR_HEIGHT - INSET).max(0.0),
        );
        if self.sync_focus(window, cx) {
            self.touch(cx);
        }
        self.report_attention(cx);
        self.layout = self.tabs[self.active].root.layout(area, GAP);
        let focused = self.tabs[self.active].focused;
        let layout = self.layout.clone();

        let mut root = div()
            .size_full()
            .relative()
            .key_context("Workspace")
            .on_action(cx.listener(Self::on_new_tab))
            .on_action(cx.listener(Self::on_close_tab))
            .on_action(cx.listener(Self::on_rename_tab))
            .on_action(cx.listener(Self::on_close_pane))
            .on_action(cx.listener(Self::on_split_right))
            .on_action(cx.listener(Self::on_split_down))
            .on_action(cx.listener(Self::on_next_attention))
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_previous_tab))
            .on_action(cx.listener(Self::on_select_tab))
            .on_action(cx.listener(Self::on_next_pane))
            .on_action(cx.listener(Self::on_previous_pane))
            .on_action(cx.listener(|this, _: &FocusPaneLeft, window, cx| {
                this.move_focus(Direction::Left, window, cx)
            }))
            .on_action(cx.listener(|this, _: &FocusPaneRight, window, cx| {
                this.move_focus(Direction::Right, window, cx)
            }))
            .on_action(cx.listener(|this, _: &FocusPaneUp, window, cx| {
                this.move_focus(Direction::Up, window, cx)
            }))
            .on_action(cx.listener(|this, _: &FocusPaneDown, window, cx| {
                this.move_focus(Direction::Down, window, cx)
            }))
            .on_action(cx.listener(Self::on_equalize))
            .on_action(cx.listener(Self::on_toggle_appearance))
            .on_action(cx.listener(Self::on_bigger))
            .on_action(cx.listener(Self::on_smaller))
            .on_action(cx.listener(Self::on_reset_size))
            .on_action(cx.listener(Self::on_minimize))
            .on_action(cx.listener(Self::on_zoom))
            .on_action(cx.listener(Self::on_toggle_palette))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(cx.listener(Self::on_open_welcome))
            .on_action(cx.listener(Self::on_open_find))
            .on_action(cx.listener(Self::on_find_next))
            .on_action(cx.listener(Self::on_find_previous))
            .on_action(cx.listener(Self::on_open_history))
            .on_action(cx.listener(Self::on_ask_agent))
            .on_action(cx.listener(Self::on_toggle_files))
            .on_action(cx.listener(Self::on_find_file))
            .on_action(cx.listener(Self::on_open_projects))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.drag_divider(event, cx);
                this.drag_files(event, f32::from(window.viewport_size().width), cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drag.take().is_some() {
                        this.touch(cx);
                        cx.notify();
                    }
                    if std::mem::take(&mut this.files.resizing) {
                        this.touch(cx);
                        cx.notify();
                    }
                }),
            )
            .child(self.render_bar(cx));
        if self.files.open {
            let rect = Rect::new(
                INSET,
                BAR_HEIGHT,
                files_width,
                (f32::from(viewport.height) - BAR_HEIGHT - INSET).max(0.0),
            );
            root = root.child(self.render_files(rect, window, cx));
            root = root.child(self.render_files_edge(rect, cx));
        }
        for (id, rect) in layout.panes {
            root = root.child(self.render_pane(id, rect, id == focused, cx));
        }
        for (index, divider) in layout.dividers.iter().enumerate() {
            root = root.child(self.render_divider(index, divider, cx));
        }
        // A change that is looked at is over the panes.
        if self.card_peeking() {
            root = root.child(self.render_peek(area, cx));
        }
        if self.rail_menu {
            root = root.child(self.render_rail_menu(cx));
        }
        if let Some(menu) = &self.mark_menu
            && let Some(card) = self.render_mark_menu(menu, f32::from(viewport.width), cx)
        {
            root = root.child(card);
        }
        if let Some(menu) = &self.files_menu {
            root = root.child(self.render_files_menu(menu, cx));
        }
        if let Some(pick) = &self.pick {
            root = root.child(self.render_pick(pick, (f32::from(viewport.width), f32::from(viewport.height)), cx));
        }
        if let Some(menu) = &self.pane_menu {
            root = root.child(self.render_pane_menu(menu, cx));
        }
        if let Some(palette) = &self.palette {
            root = root.child(palette.clone());
        }
        root
    }
}

/// Where the first shell starts: the directory the app was run from, or home
/// when that is the root, as it is when launched from Finder.
fn start_directory() -> Option<PathBuf> {
    let current = std::env::current_dir().ok();
    match current {
        Some(dir) if dir != std::path::Path::new("/") => Some(dir),
        _ => std::env::var_os("HOME").map(PathBuf::from).or(current),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the menu of a pane has: the name each line is known by, and whether it can be done now.
    fn pane_lines(selected: bool, ask: &Who) -> Vec<(&'static str, bool)> {
        Workspace::pane_menu_items(selected, ask).into_iter().map(|(_, key, _, _, enabled)| (key, enabled)).collect()
    }

    #[test]
    fn the_menu_of_a_pane_has_what_can_be_done_with_what_is_selected() {
        // Nothing is selected: there is nothing to copy, and the ask is there as what it will be, not for now.
        assert_eq!(pane_lines(false, &Who::Nobody), [("paste", true), ("ask", false), ("select-all", true), ("clear", true)]);
        // Something is, and an agent could be asked: Copy is there, and so is the ask, which can be done.
        assert_eq!(
            pane_lines(true, &Who::One("Claude Code".into())),
            [("copy", true), ("paste", true), ("ask", true), ("select-all", true), ("clear", true)]
        );
        // With several agents, one is picked from a list, and the line says so.
        let several = Workspace::pane_menu_items(true, &Who::Many);
        assert_eq!(several[2].0, "Ask an agent about this\u{2026}");
        assert_eq!(several[2].3, PaneDo::AskWhich);
        // Something selected and nobody to ask: the line is there, and cannot be taken.
        assert_eq!(pane_lines(true, &Who::Nobody)[2], ("ask", false));
    }

    #[test]
    fn the_menu_of_a_file_is_for_the_computer_it_is_on() {
        let keys = |dir: bool, far: bool, changed: bool, agent: &Who| -> Vec<String> {
            Workspace::files_menu_items(dir, far, changed, agent).into_iter().map(|(_, key, _)| key).collect()
        };
        // A folder on another computer has no Finder in its menu; one on this Mac has.
        assert_eq!(keys(true, true, false, &Who::Nobody), ["mention", "tab", "copy", "copy-relative"]);
        assert_eq!(keys(true, false, false, &Who::Nobody), ["mention", "tab", "show", "copy", "copy-relative"]);
        // A file that git says changed can be shown as it changed; a folder cannot.
        assert!(keys(false, true, true, &Who::Nobody).contains(&"diff".to_string()));
        assert!(!keys(true, false, true, &Who::Nobody).contains(&"diff".to_string()));
        // An agent that is not in front is another place its name can go.
        assert_eq!(keys(true, true, false, &Who::Many)[1], "mention-agent");
    }
}
