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
use crate::design::{self, Surface as _, Tone};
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
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::{Disableable as _, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, ElementId, Entity, EventEmitter, HighlightStyle, StyledText,
    FocusHandle, Focusable, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Task,
    Window, div, point,
};
use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

mod computers;
pub use computers::Computing;
mod checkpoints_page;
mod library_page;
pub(crate) mod plugins_get;
pub(crate) mod plugins_page;
mod schedules;
mod schedule_form;
mod browser_card;
pub(crate) mod agents_page;
mod catalogue_page;
mod rail_page;
pub(crate) mod teach_page;
pub(crate) mod presets;
mod terminal_page;
mod editor_row;
pub(crate) mod login_item;
mod keys;
mod page_words;
mod result_cards;
mod roots;
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "settings_ui/window_tests/perf.rs"]
mod perf_window_tests;

/// What the bar's popover of the automations asks `SettingsView::show_schedules` for when it wants the empty form and not the form of a
/// template (whose place in `schedule_form::TEMPLATES` is what it is asked for otherwise).
pub const NEW_FORM: usize = usize::MAX;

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
    /// Something is to be done to a plugin, or a plugin asked for: the window does it (the chat of New plugin... puts the settings away).
    Plugin(plugins_page::PluginDo),
    /// A folder is to be chosen and opened as a project (Open folder... of the Projects page), and the settings put away to let the tab be seen.
    OpenFolder,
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
/// Under this height of the window, a strip of pages is two lines and not three or four: the pages are one row that scrolls and
/// the way to the file is beside the search, so that the page keeps most of the height (the smallest window is 560 x 360).
const COMPACT: f32 = 500.0;
/// How high that strip is: the search row, the row of pages, and the room round and between them.
const COMPACT_STRIP: f32 = 76.0;

/// How the card sits in a window of this size, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    /// The pages are a strip over the page, and not a list beside it.
    narrow: bool,
    /// The strip is of two lines, the room over the card is less and the head of the page is lower.
    compact: bool,
    /// The height of the card, the room over it, and the height of the head of the page.
    card: f32,
    top: f32,
    head: f32,
}

/// The card for a window of `width` x `height` points. It is most of the window, and in a low and narrow one (the strip of
/// pages would take two thirds of it) it is all of the window but a margin.
fn card_shape(width: f32, height: f32) -> Shape {
    let narrow = width < NARROW;
    let compact = narrow && height < COMPACT;
    let top = if compact { 12.0 } else { (height * 0.06).max(24.0) };
    let card = if compact { (height - 2.0 * top).min(680.0) } else { (height * 0.88).min(680.0) };
    Shape { narrow, compact, card, top, head: if compact { 40.0 } else { 56.0 } }
}
/// How wide the first of two fields of a form is: the name of what is added.
const FORM_NAME: f32 = 160.0;
/// The step of the line height.
const LINE_STEP: f32 = 0.05;

/// The families the field of fallbacks starts with: what the config names, or what Cursio asks for when it names none.
fn fallback_names(font: &config::FontConfig) -> Vec<String> {
    font.fallback.clone().unwrap_or_else(|| crate::termfont::DEFAULT_FALLBACKS.iter().map(|name| name.to_string()).collect())
}

/// SF Mono, where the list has it, goes to the front: it is the family of the system's own Terminal. A list is only made of what
/// the Mac has, so this offers nothing that it lacks.
fn sf_mono_first(names: &mut Vec<String>) {
    if let Some(at) = names.iter().position(|name| name.eq_ignore_ascii_case(config::SF_MONO)) {
        let sf_mono = names.remove(at);
        names.insert(0, sf_mono);
    }
}

/// The fonts that are offered for the panes: the ones of this list that are
/// installed (a few that programmers use), at most four, and the one that is
/// set whatever it is, so that what is in use can be seen and kept.
fn fonts_to_choose(set: &str, installed: &[String]) -> Vec<(SharedString, String)> {
    // SF Mono is first: it is the family of the system's own Terminal, and, as every one of these, it is only offered where the Mac has it.
    const KNOWN: [&str; 10] = [
        "SF Mono",
        "Menlo",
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
    Plugins,
    /// The rail that shows the agents at an edge of the window: it had a section of the Agents page, and has a page of its own.
    Rail,
}

impl Page {
    /// All of them, in the order the list shows them: the pages of a group are side by side (see `group`).
    const ALL: [Page; 13] = [
        Page::Appearance,
        Page::Notifications,
        Page::Shortcuts,
        Page::Dictation,
        Page::Projects,
        Page::Terminal,
        Page::Agents,
        Page::Rail,
        Page::Library,
        Page::Tools,
        Page::Computers,
        Page::Schedules,
        Page::Plugins,
    ];

    /// The group a page is listed in: the pages of a group are side by side, and the list leaves room between one group and the
    /// next. (The group has no word of its own: the name of a page says what it is, and the room says which belong together.)
    fn group(self) -> &'static str {
        match self {
            Page::Appearance | Page::Notifications | Page::Shortcuts | Page::Dictation => "Personal",
            Page::Projects | Page::Terminal => "Work",
            Page::Agents | Page::Rail | Page::Library => "Agents",
            Page::Tools | Page::Computers => "Integrations",
            Page::Schedules | Page::Plugins => "Automation",
        }
    }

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
            Page::Schedules => "Automations",
            Page::Plugins => "Plugins",
            Page::Rail => "Rail",
        }
    }

    /// The name that tests and scripts know it by: its title, except that the page of the automations keeps the name it had when it was
    /// called Schedules (the dump says `page: schedules` and the controls are `page-schedules`).
    fn name(self) -> String {
        match self {
            Page::Schedules => "schedules".to_string(),
            _ => self.title().to_lowercase(),
        }
    }
}

/// One thing on a page, which a search looks through.
// dead-allow: the words of a block or card are read only by searchable in tests
#[allow(dead_code)]
enum Item {
    /// A word over what follows, inside a page.
    Heading(&'static str),
    /// A setting: what it is, what it does, and the control that changes it.
    Row(Row),
    /// Something that is more than a row: a list that grows, a form. `label` is what a search lists it as.
    Block { label: &'static str, words: &'static str, body: AnyElement },
    /// A line about what is wrong.
    Trouble(SharedString),
    /// What the heading before it is about, in a quiet line under the heading. (Not looked through by a search.)
    About(&'static str),
    /// Settings that are seldom wanted, behind a line of their own that opens them.
    Advanced(Advanced),
    /// The rows after this are a card of their own, with no word over it: a thing that is on its own (an action, not a setting).
    Break,
    /// A row that points to a setting on another page, in the place the setting was (`SettingsView::pointer`). It is laid out as a row
    /// and not looked through by a search: the setting is found where it is.
    Pointer(Row),
    /// A block that is a card itself (the three of the Library): it stands as a group of rows does, 16 from the card over it, and
    /// is not wrapped in a second box. `label` is what a search lists it as.
    Card { label: &'static str, words: &'static str, body: AnyElement },
}

/// What a press does that is not the press on a control itself: the row of a switch hears the press on its words as a press on the switch.
type Flip = Rc<dyn Fn(&ClickEvent, &mut Window, &mut gpui_kit::App)>;

// dead-allow: the words of a row are read only by searchable in tests
#[allow(dead_code)]
struct Row {
    title: &'static str,
    detail: Option<(SharedString, Hsla)>,
    /// More words that find it, which it does not say (a row that declares none is found by its label and what it says).
    words: &'static str,
    control: AnyElement,
    /// Whether the control is taller than a line (a picture to choose by), so that the row is as tall as it and the words are
    /// centred on it.
    tall: bool,
    /// What a press on the row's words does when its control is a switch: it puts the switch at its other end (`Switched`).
    flip: Option<Flip>,
}

/// How big the library's switch is drawn, in points.
const SWITCH: (f32, f32) = (36.0, 20.0);

/// A switch of the settings: drawn `SWITCH` and found in a box of `HIT` points high (`controls::hit_box`), whose press is the switch's own,
/// and with what puts it at its other end, which the row it is the control of makes the press on its words (`SettingsView::row_told`).
/// It is the element of the switch to whatever takes it as one.
struct Switched {
    el: Stateful<Div>,
    flip: Flip,
}

impl IntoElement for Switched {
    type Element = Stateful<Div>;

    fn into_element(self) -> Self::Element {
        self.el
    }
}

/// Settings that are seldom wanted: they sit behind one line of their own so that the page stays short, and the line opens
/// them. A search looks through them as if nothing were hidden, and going to one of what it found opens the group it is in.
// dead-allow: the id of a group is read only by searchable in tests
#[allow(dead_code)]
struct Advanced {
    /// What the group is known by to the scripts (`settings-advanced-{id}`) and in `SettingsView::expanded_advanced`.
    id: &'static str,
    /// Whether the group is open now, which the line says with its chevron.
    open: bool,
    /// The line that opens and closes it.
    header: AnyElement,
    /// What is in it: rows and blocks.
    items: Vec<Item>,
}

/// What the search is given of a page: the title, what it says, the words that find it, and the group of advanced settings it
/// is hidden in (none for what is on the page itself). A group is looked into, so that nothing in it is missed.
#[cfg(test)]
fn searchable(items: &[Item], group: Option<&'static str>, into: &mut Vec<(&'static str, String, &'static str, Option<&'static str>)>) {
    for item in items {
        match item {
            Item::Row(row) => {
                into.push((row.title, row.detail.as_ref().map(|(detail, _)| detail.to_string()).unwrap_or_default(), row.words, group))
            }
            Item::Block { label, words, .. } | Item::Card { label, words, .. } => into.push((*label, String::new(), *words, group)),
            Item::Advanced(inner) => searchable(&inner.items, Some(inner.id), into),
            Item::Heading(_) | Item::Trouble(_) | Item::About(_) | Item::Break | Item::Pointer(_) => {}
        }
    }
}

/// The names of the groups of advanced settings: the Terminal page's (where the shell keeps its history) and the Agents page's
/// (the programs that are followed, and the ones the palette starts).
const ADVANCED_TERMINAL: &str = "terminal";
const ADVANCED_AGENTS: &str = "agents";

/// The groups of a page that hold something that was set, as the config says it: they are open whenever the page is opened, so
/// that what a person chose is never behind a line they have to find.
fn advanced_set(page: Page, config: &Config) -> Vec<&'static str> {
    match page {
        Page::Terminal if !config.terminal.history_file.trim().is_empty() => vec![ADVANCED_TERMINAL],
        Page::Agents if !config.agent_programs.is_empty() || !config.agents.is_empty() => vec![ADVANCED_AGENTS],
        _ => Vec::new(),
    }
}

/// Opens a group of advanced settings that is shut, and shuts one that is open; whether it is open now.
fn flip_advanced(open: &mut HashSet<&'static str>, id: &'static str) -> bool {
    if open.remove(id) {
        false
    } else {
        open.insert(id);
        true
    }
}

/// What the last thing laid out on a page was, which says how much room the next one has over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Laid {
    Nothing,
    /// A word over a group of rows: the rows are close under it.
    Heading,
    /// A group of rows, or a block that stands as one.
    Card,
}

/// The room over a thing on a page, from what is over it: none at the top, a little under a heading, and a step of the scale
/// between one card and the next (a wide one before a heading, which starts another section). The cards have a line of their own
/// (`controls::settings_card`), but it is room that tells a section from the one that follows.
fn room_over(before: Laid, next: Laid) -> f32 {
    match (before, next) {
        (Laid::Nothing, _) => 0.0,
        (Laid::Heading, _) => controls::XS,
        (Laid::Card, Laid::Heading) => controls::XL,
        (Laid::Card, _) => controls::LG,
    }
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
        config::ToolsSet::Panes => "Run agents in panes and use Cursio’s own browser",
        config::ToolsSet::Look => "The same, but only to look",
        config::ToolsSet::Screen => "Both, plus the screen, mouse and keyboard; macOS asks first",
    }
}

/// How far the steps of reaching a computer have come: a mark and a few words
/// for each. What went wrong is not said here but in the strip under the computer's line.
struct Steps {
    marks: [Mark; 3],
    words: [&'static str; 3],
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
    /// The group of advanced settings it is in, which is opened when it is gone to.
    group: Option<&'static str>,
    /// The card it stands in, when it was found by something else than its title and the title is a bare word (`result_cards`).
    card: Option<&'static str>,
}

/// The row that a search took the person to, lit for a moment so that it is seen among the others.
struct Flash {
    page: Page,
    title: &'static str,
    epoch: usize,
    /// How many times the page was scrolled to it already: twice, and the person's own scrolling is let be after. A scroll goes by
    /// where the page stands in the window, which a page that is drawn for the first time does not know: the second is the right one.
    scrolled: std::cell::Cell<u8>,
}

/// How many frames in a row the page is scrolled to the row that a search went to.
const SCROLLS: u8 = 2;

/// How long the row that was gone to stays lit.
const FLASH: std::time::Duration = std::time::Duration::from_millis(1800);

/// The page that was open last, kept for the next time the settings are opened (and, in a file, the next time Cursio is).
#[cfg(not(test))]
static LAST_PAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
std::thread_local! {
    static LAST_PAGE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn last_page_idx() -> usize {
    #[cfg(not(test))]
    {
        LAST_PAGE.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        LAST_PAGE.with(std::cell::Cell::get)
    }
}

pub(crate) fn set_last_page_idx(idx: usize) {
    #[cfg(not(test))]
    LAST_PAGE.store(idx, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    LAST_PAGE.with(|slot| slot.set(idx));
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// What the controls built for a page would pick, as the window test of the rule "a setting has one control" reads them: a switch says
    /// what it picks on and off, a row of choices one pick for each, a stepper its two. (A key or a field of text is not here: those the
    /// test knows by their titles.)
    static BUILT: std::cell::RefCell<Vec<Pick>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A control was built that picks this (`BUILT`).
#[cfg(all(test, feature = "offscreen"))]
fn built(pick: Pick) {
    BUILT.with(|built| built.borrow_mut().push(pick));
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
    /// The Browser section of the Tools page.
    browser: browser_card::Extras,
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
    /// What the list of pages (at the left, in a window that is wide enough for it) is scrolled by: it scrolls when the window is too
    /// low for all of it, and is taken to the page that is open (P3-17 of the third audit).
    pages_scroll: ScrollHandle,
    /// Set when the page that is open has changed (and when the window is new): the next frame brings it into view in the list.
    pages_follow: std::cell::Cell<bool>,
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
    /// What macOS (`SMAppService.mainApp`, or the test seam) says about opening Cursio at login.
    login_item: login_item::LoginItemStatus,
    /// The rows that the search showed in the last frame, in the order they were shown, and the one the keyboard is on.
    results_shown: Vec<(Page, &'static str, Option<&'static str>)>,
    cursor: usize,
    /// How many rows each page has of what is searched for, as the list of pages tells it.
    counts: [usize; Page::ALL.len()],
    /// The row that was gone to, while it is lit, and the place it was laid out at (to scroll to it once).
    flash: Option<Flash>,
    flash_epoch: usize,
    flash_at: std::cell::Cell<Option<usize>>,
    _flash_task: Option<Task<()>>,
    /// The groups of advanced settings that are open, by their ids: the line of each opens and closes it, a page that holds
    /// something that was set opens its group, and going to what a search found in a group opens it.
    expanded_advanced: HashSet<&'static str>,
    /// The Library page: what the library holds, its form, and the change that is being looked at.
    library: library_page::LibraryPage,
    /// The Plugins page: what the window last said of the plugins, which cards are open, and the card that asks before one is turned on.
    plugins: plugins_page::PluginsPage,
    /// The Chat agents list of the Agents page: how each agent stands, and the form of one of your own.
    catalogue: catalogue_page::CataloguePage,
    /// The Set up switches of the list of agents: where a change goes, what is being changed, and what the last one said.
    setup: agents_page::SetUp,
    /// The stops of the Tab key that Cursio draws itself, and where the keyboard is (`keys.rs`).
    stops: keys::Stops,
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
        let machine_host = cx.new(|cx| Field::new(page_words::MACHINE_HOST_HINT, theme, 13.0, window, cx));
        let search = cx.new(|cx| Field::new("Search", theme, 13.0, window, cx));
        let library = library_page::LibraryPage::new(theme, window, cx);
        let catalogue = catalogue_page::CataloguePage::new(config, theme, window, cx);
        let search_changes = cx.subscribe(&search, |this, _, _: &FieldEvent, cx| {
            // What was typed is a new search: the keyboard is on its best row again.
            this.cursor = 0;
            cx.notify();
        });
        let computers = computers::Extras::new(theme, window, cx);
        let schedules = schedules::Extras::new(theme, window, cx);
        let initial_page = Page::ALL[last_page_idx().min(Page::ALL.len() - 1)];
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
            schedules,
            browser: browser_card::Extras::new(),
            machine_note: None,
            standing: HashMap::new(),
            builds: HashMap::new(),
            connecting: None,
            ssh_hosts: crate::machines::ssh_hosts_kept(),
            agents_there: None,
            there: HashMap::new(),
            there_said: HashMap::new(),
            there_busy: None,
            page: initial_page,
            search,
            _search_changes: search_changes,
            scroll: ScrollHandle::new(),
            pages_scroll: ScrollHandle::new(),
            pages_follow: std::cell::Cell::new(true),
            recording: None,
            refused: None,
            trouble: Vec::new(),
            access: speech::access(),
            tools: if initial_page == Page::Tools { read_tools() } else { Vec::new() },
            tools_busy: None,
            tools_said: Vec::new(),
            claude_limits: initial_page == Page::Tools && crate::install::usage_on(),
            limits_busy: false,
            limits_said: None,
            login_item: login_item::current_status(),
            results_shown: Vec::new(),
            cursor: 0,
            counts: [0; Page::ALL.len()],
            flash: None,
            flash_epoch: 0,
            flash_at: std::cell::Cell::new(None),
            _flash_task: None,
            expanded_advanced: HashSet::new(),
            library,
            catalogue,
            setup: Default::default(),
            plugins: Default::default(),
            stops: Default::default(),
        };
        window.focus(&view.focus, cx);
        let mut view = view;
        view.open_what_is_set(view.page);
        if view.page == Page::Schedules {
            view.look_at_schedules(cx);
        }
        // The page of the agents may be the one that opens first: its list is read, and what a sign-in left is asked again.
        if view.page == Page::Agents {
            view.catalogue_open(cx);
        }
        if view.page == Page::Computers {
            view.sync_meters_polling(cx);
        }
        if view.page == Page::Library {
            view.library_refresh(cx);
        }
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
        let before = advanced_set(self.page, &self.config);
        self.config = config.clone();
        for group in advanced_set(self.page, &self.config) {
            if !before.contains(&group) {
                self.expanded_advanced.insert(group);
            }
        }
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
    /// where ssh goes to one that is to be added.
    pub fn show_machines(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Computers, window, cx);
        self.connecting = None;
        let focus = self.machine_host.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The page of the tools that agents are given.
    pub fn show_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Tools, window, cx);
        cx.notify();
    }

    /// The page of the schedules (the bar's popover goes here for what it cannot do): with the empty form open (`NEW_FORM`), or the form
    /// of a template when one is named, by its place in `schedule_form::TEMPLATES`.
    pub fn show_schedules(&mut self, template: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Schedules, window, cx);
        match template {
            Some(NEW_FORM) => self.schedule_new(window, cx),
            Some(ix) => self.schedule_from_template(ix, window, cx),
            None => {}
        }
        cx.notify();
    }

    /// Opens a page, and puts what was searched for away.
    fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        self.page = page;
        self.pages_follow.set(true);
        set_last_page_idx(Page::ALL.iter().position(|known| *known == page).unwrap_or(0));
        if page == Page::Appearance {
            self.login_item = login_item::current_status();
        }
        if page == Page::Projects {
            self.root_note = None;
            self.look_in_roots(cx);
        }
        if page == Page::Agents {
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
        self.sync_meters_polling(cx);
        self.open_what_is_set(page);
        self.search.update(cx, |field, cx| field.clear(window, cx));
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }

    /// What a person set is not left behind a line they have to find: the groups of advanced settings of this page that hold
    /// something are open when the page is.
    fn open_what_is_set(&mut self, page: Page) {
        self.expanded_advanced.extend(advanced_set(page, &self.config));
    }

    /// The line of a group of advanced settings was clicked. What was typed in a group that is shut is not on the screen any
    /// more, so the keyboard goes back to the window.
    fn toggle_advanced(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if !flip_advanced(&mut self.expanded_advanced, id) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Settings that are seldom wanted, behind a line that opens them: it says what is in the group, and has the chevron that
    /// shows whether it is open. `id` is its name to the scripts, as `settings-advanced-{id}`.
    fn advanced(&self, id: &'static str, about: &'static str, items: Vec<Item>, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let open = self.expanded_advanced.contains(id);
        let header = named(
            div()
                .id(SharedString::from(format!("settings-advanced-{id}")))
                .relative()
                .w_full()
                .flex_none()
                .min_h(px(crate::scale::row_height(crate::scale::Row::Setting)))
                .px(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Setting)))
                .flex()
                .items_center()
                .gap(px(controls::XL))
                .rounded(px(controls::RADIUS_CARD))
                .cursor_pointer()
                .hover_tone(&theme, Tone::Card)
                .pressed_tone(&theme, Tone::Card)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.toggle_advanced(id, window, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(controls::SETTING_TITLE))
                                .line_height(px(TITLE_LINE))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child("Advanced"),
                        )
                        .child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(about)),
                )
                .child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_dim)),
            move || format!("settings-advanced-{id}"),
        );
        Item::Advanced(Advanced { id, open, header: header.into_any_element(), items })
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
                &self.fallback,
                &self.root_field,
                &self.search,
            ] {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            for field in self.computers.all_fields() {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            for field in self.library.fields() {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            for field in self.catalogue.fields() {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            for field in self.schedules.form.fields() {
                field.update(cx, |field, cx| field.set_theme(theme, cx));
            }
            cx.notify();
        }
    }

    /// Types into the field of the programs, as an input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A field is typed in where it is seen: its group is open.
        self.expanded_advanced.insert(ADVANCED_AGENTS);
        cx.notify();
        self.program.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Types into the fields of the palette's programs: the name, or what
    /// starts it.
    pub fn type_agent(&mut self, command: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.expanded_advanced.insert(ADVANCED_AGENTS);
        cx.notify();
        let field = if command { &self.agent_command } else { &self.agent_name };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Types into the fields of another computer: its name, or where ssh goes.
    pub fn type_machine(&mut self, host: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = if host { &self.machine_host } else { &self.machine_name };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        // A name that is typed is a name that is shown: the field is behind `Name it` until something is in it.
        if !host && !text.is_empty() {
            self.computers.name_open = true;
            cx.notify();
        }
    }

    /// Types into the field of the history file.
    pub fn type_history(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.expanded_advanced.insert(ADVANCED_TERMINAL);
        cx.notify();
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
            // words-allow: The dump of the settings window that scripts read (describe): its lines are names, and "machines:" is the name a script looks for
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
            + &self.describe_terminal_marks()
            + &self.describe_quick_entry()
            + &self.describe_computers()
            + &self.library_describe(cx)
            + &self.plugins_describe(cx)
            + &self.describe_schedules(cx)
            + &self.describe_browser()
            + &self.catalogue_describe(cx)
            + &self.teach_describe()
            + &self.agents_describe()
            + &self.editor_describe()
            + &self.login_item_describe()
            + &self.describe_keyboard()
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

    /// What the rows of a pane's marks say, for tests: what its shell is made to say, what the pane makes of it, what a program may put
    /// on the clipboard, whether a command that ends says how, and whether agents are carried on after a restart (one setting, and
    /// the one control for it is on the Agents page).
    fn describe_terminal_marks(&self) -> String {
        let (config, terminal) = (&self.config, &self.config.terminal);
        let word = |on: bool| if on { "on" } else { "off" };
        format!(
            "  pane marks: shell says where commands are {}, marks {}, folds prompts {}, programs copy {}; command end says how {}; carry on agents {}\n",
            word(terminal.shell_integration),
            word(terminal.command_blocks),
            word(terminal.transient_prompts),
            word(config.clipboard_osc52 == config::ClipboardOsc52::Write),
            word(terminal.notify_commands),
            word(config.resume_agents()),
        )
    }

    /// What the bar's two settings say, for tests: its key and what a click on the menu bar icon opens.
    fn describe_quick_entry(&self) -> String {
        let click = match self.config.menubar_click {
            config::MenubarClick::Bar => "bar",
            config::MenubarClick::Menu => "menu",
        };
        format!(
            "  quick entry: key {}, click {click}\n",
            describe_key(!self.config.quick_entry.key.trim().is_empty(), &self.config.quick_entry.key)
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
        if let Some(lines) = self.describe_computer_lines() {
            out.push_str(&format!("  computer lines: {lines}\n"));
        }
        if let Some((name, steps)) =
            self.connecting.as_deref().and_then(|name| Some((name, self.progress(name)?)))
        {
            let marks: Vec<String> = steps.marks.iter().map(|mark| format!("{mark:?}").to_lowercase()).collect();
            out.push_str(&format!("  connecting: {name}, steps {}\n", marks.join(" ")));
        }
        out.push_str(&format!("  scrollback: {}\n", self.config.terminal.scrollback));
        out.push_str(&format!("  interface: {}%, {}\n", self.config.ui_scale.0, self.config.density.word()));
        out.push_str(&format!("  tabs layout: {:?}\n", self.config.tabs));
        if !self.expanded_advanced.is_empty() {
            let mut open: Vec<&str> = self.expanded_advanced.iter().copied().collect();
            open.sort_unstable();
            out.push_str(&format!("  advanced open: {}\n", open.join(", ")));
        }
        if !self.results_shown.is_empty() {
            let shown: Vec<String> =
                self.results_shown.iter().map(|(page, title, _)| format!("{}/{title}", page.name())).collect();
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
        if self.page == Page::Projects {
            out.push_str(&format!("  projects: {} [button: {}]\n", projects::WHAT_A_PROJECT_IS, projects::OPEN_FOLDER));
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

    /// What another shortcut that is set already is, when it is this one: by the name its row has.
    fn used_by(&self, which: Shortcut, spec: &str) -> Option<&'static str> {
        let asked = hotkey::parse(spec).ok()?;
        let config = &self.config;
        [
            (Shortcut::Window, config.hotkey.enabled, &config.hotkey.key),
            (Shortcut::Dictation, config.voice.enabled, &config.voice.key),
            (Shortcut::Agents, !config.rail.key.trim().is_empty(), &config.rail.key),
            (Shortcut::Region, config.region.enabled, &config.region.key),
            (Shortcut::NextWaiting, !config.next_waiting.trim().is_empty(), &config.next_waiting),
            (Shortcut::QuickEntry, !config.quick_entry.key.trim().is_empty(), &config.quick_entry.key),
        ]
        .into_iter()
        .find(|(other, on, key)| *other != which && *on && hotkey::parse(key).ok() == Some(asked))
        .map(|(other, ..)| shortcut_name(other))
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

    /// Adds what is typed in the fields to the other computers, and asks the computer at once whether it answers. Where ssh goes is
    /// the one thing that is needed: a name that was not given is made from it (`computers::machine_to_add`).
    fn add_machine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.machine_name.read(cx).text().trim().to_string();
        let host = self.machine_host.read(cx).text().trim().to_string();
        if typed.is_empty() && host.is_empty() {
            return;
        }
        let (name, host) = match computers::machine_to_add(&typed, &host, &self.config.machines) {
            Ok(one) => one,
            Err(refused) => {
                if refused.name_made {
                    self.computers.name_open = true;
                }
                self.machine_note = Some(refused.note);
                cx.notify();
                return;
            }
        };
        self.machine_note = None;
        self.computers.name_open = false;
        for field in [&self.machine_name, &self.machine_host] {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        window.focus(&self.focus, cx);
        self.pick(Pick::AddMachine { name: name.clone(), host: host.clone() }, cx);
        self.connecting = Some(name.clone());
        self.reach(MachineConfig { name, host, command: None, ssh_args: Vec::new(), watch: false }, None, cx);
    }

    /// A name of the ssh config was pointed at: it is where ssh goes, and the name of the computer is made from it.
    fn suggest_machine(&mut self, alias: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.machine_name.update(cx, |field, cx| field.clear(window, cx));
        self.machine_host.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(alias, window, cx);
        });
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
                    if this.page == Page::Computers {
                        this.poll_meters_once(cx);
                    }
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
        let in_schedule = self.schedule_has_keyboard(window, cx);
        let in_field = in_program || in_name || in_command || in_machine || in_host || in_search || in_history || in_root || in_fallback
            || in_library
            || in_catalogue
            || in_schedule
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
                } else if escape_defocuses_field(in_history, in_fallback) {
                    window.focus(&self.focus, cx);
                } else if in_library && self.library_escape(window, cx) {
                    // The field of the library's form was emptied.
                } else if in_schedule {
                    // The field of the schedule's form was emptied, or the form was put away: not the settings.
                    self.schedule_escape(window, cx);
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
            "enter" if in_schedule => {
                self.schedule_submit(window, cx);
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
            "tab" if in_schedule => {
                self.schedule_tab(held.shift, window, cx);
                cx.stop_propagation();
            }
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
            // The pages, one after the other, with the arrows, while the window itself has the keyboard: a control that has it
            // (a switch, a row of choices) is not turned away from its page by them.
            "down" | "up" if bare && !in_field && self.focus.is_focused(window) && self.search.read(cx).text().is_empty() => {
                let at = Page::ALL.iter().position(|page| *page == self.page).unwrap_or(0);
                if let Some(to) = keys::page_key(event.keystroke.key.as_str(), at, Page::ALL.len(), event.is_held) {
                    self.go(Page::ALL[to], window, cx);
                }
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

    fn switch(&self, id: &'static str, on: bool, pick: fn(bool) -> Pick, cx: &mut Context<Self>) -> Switched {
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
    ) -> Switched {
        #[cfg(all(test, feature = "offscreen"))]
        {
            built(pick(true));
            built(pick(false));
        }
        self.switched(id.into(), name, on, move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.pick(pick(now), cx), cx)
    }

    /// The switch of Claude Code's limits: not a setting of Cursio's (it is not in the config), so it has its own
    /// listener instead of a `Pick`.
    fn limits_switch(&self, cx: &mut Context<Self>) -> Switched {
        let on = self.claude_limits;
        self.switched("claude-limits".into(), "claude-limits".to_string(), on, |this: &mut Self, now: bool, cx: &mut Context<Self>| this.change_limits(now, cx), cx)
    }

    /// The library's switch in its box: it glides to its other end by itself, takes the keyboard (Tab to it, Space flips it) and
    /// shows where the keyboard is. The box round it is a place of ours that holds the keyboard when the switch does (it is not a stop
    /// itself), so that a script can be told who has it. The box is `HIT` high, which the switch is not, so a press on its points above
    /// and below the switch flips it too; a press on the switch is the library's and is not heard a second time by the box or by the
    /// row. `change` is told what the switch is to be.
    fn switched(
        &self,
        id: ElementId,
        name: String,
        on: bool,
        change: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Switched {
        let stop = self.stop(&name, cx);
        let change = Rc::new(change);
        let flip: Flip = {
            let change = change.clone();
            Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                change(this, !on, cx);
            }))
        };
        let own = cx.listener(move |this, flipped: &bool, _, cx| {
            cx.stop_propagation();
            change(this, *flipped, cx);
        });
        let around = flip.clone();
        let el = named(
            // A flex box, so that the mark of its name (which is out of the flow) is at its start, and not after the switch.
            controls::hit_box(id.clone(), SWITCH)
                .track_focus(&stop)
                .cursor_pointer()
                .on_click(move |event: &ClickEvent, window, cx| around(event, window, cx))
                .child(Switch::new((id, "switch")).checked(on).on_click(own)),
            move || name.clone(),
        );
        Switched { el, flip }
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
        #[cfg(all(test, feature = "offscreen"))]
        values.iter().for_each(|value| built(pick(value.clone())));
        let tabs = options.into_iter().enumerate().map(|(ix, (label, _))| {
            let slug = probe::slug(&label, || ix.to_string());
            let name = move || format!("{id}-{slug}");
            if id == "font" {
                Tab::new().label(label).child(named(div().absolute().top(px(-3.0)).left_0().w_full().h(px(controls::HIT)), name))
            } else {
                named(Tab::new().label(label), name)
            }
        });
        // One stop of the Tab key for the whole row: the arrows choose inside it.
        let keyed = values.clone();
        let bar = TabBar::new(id)
            .segmented()
            .with_size(Size::Small)
            .when_some(chosen, |bar, chosen| bar.selected_index(chosen))
            .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                if let Some(value) = values.get(*ix) {
                    this.pick(pick(value.clone()), cx);
                }
            }))
            .children(tabs);
        div().flex_none().child(self.stop_of(
            id,
            controls::RADIUS_CARD,
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen.unwrap_or(0), keyed.len(), event.is_held) else {
                    return false;
                };
                if let Some(value) = keyed.get(to).filter(|_| Some(to) != chosen) {
                    this.pick(pick(value.clone()), cx);
                }
                true
            },
            bar,
            cx,
        ))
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
        #[cfg(all(test, feature = "offscreen"))]
        down.iter().chain(up.iter()).for_each(|pick| built(pick.clone()));
        let theme = self.theme;
        let button = |which: usize, icon: &'static str, pick: Option<Pick>, cx: &mut Context<Self>| {
            named(
                controls::icon_button((id, which), icon, theme).on(Tone::Card)
                    .disabled(pick.is_none())
                    .when_some(pick, |button, pick| {
                        button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))
                    }),
                move || format!("{id}-{}", if which == 0 { "down" } else { "up" }),
            )
        };
        // One stop of the Tab key for the whole stepper: the arrows go up and down inside it.
        let (down_key, up_key) = (down.clone(), up.clone());
        let inner = div()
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
            .child(button(1, assets::PLUS, up, cx));
        div().flex_none().child(self.stop_of(
            id,
            controls::RADIUS_CARD,
            move |this, event, _, cx| {
                let Some(goes_up) = keys::step_key(event.keystroke.key.as_str()) else { return false };
                if let Some(pick) = if goes_up { up_key.clone() } else { down_key.clone() } {
                    this.pick(pick, cx);
                }
                true
            },
            inner,
            cx,
        ))
    }

    /// A setting: its name, what it does in words that can be read, and the control that changes it. The words are there only
    /// where the name is not enough: pass none (`""`) and the row is one line (a search still finds it by `words`).
    fn row(&self, title: &'static str, detail: &'static str, words: &'static str, control: impl IntoElement + 'static) -> Item {
        let told = (!detail.is_empty()).then(|| (SharedString::from(detail), self.theme.text_dim));
        self.row_told(title, told, words, control)
    }

    /// A row whose words under the title may be of another colour, and not
    /// known beforehand.
    fn row_told(
        &self,
        title: &'static str,
        detail: Option<(SharedString, Hsla)>,
        words: &'static str,
        control: impl IntoElement + 'static,
    ) -> Item {
        // A switch is told by its type: its row is pressed anywhere to flip it, as the row of a checkbox is.
        let flip = (&control as &dyn Any).downcast_ref::<Switched>().map(|switched| switched.flip.clone());
        Item::Row(Row { title, detail, words, control: control.into_any_element(), tall: false, flip })
    }

    /// A row whose control is taller than a line: cards with a picture on each. Its words are in the middle of it.
    fn row_tall(&self, title: &'static str, detail: &'static str, words: &'static str, control: impl IntoElement + 'static) -> Item {
        let told = (!detail.is_empty()).then(|| (SharedString::from(detail), self.theme.text_dim));
        match self.row_told(title, told, words, control) {
            Item::Row(row) => Item::Row(Row { tall: true, ..row }),
            other => other,
        }
    }

    /// The wash that says which row a search went to: the tone of what is pressed on the page, which fades away where motion is
    /// wanted and stays while the row is lit where it is not. `bleed` is how far it goes beyond what it is behind, and `radius`
    /// how round its corners are.
    fn wash(&self, bleed: f32, radius: f32) -> AnyElement {
        let epoch = self.flash.as_ref().map_or(self.flash_epoch, |flash| flash.epoch);
        let tone = design::pressed(&self.theme, Tone::Raised);
        let wash = div().absolute().top(px(-bleed)).bottom(px(-bleed)).left(px(-bleed)).right(px(-bleed)).rounded(px(radius)).bg(tone);
        widgets::eased(widgets::moves(), wash, ("settings-flash", epoch), FLASH, move |wash: Div, done| {
            wash.bg(design::fade(tone, widgets::Motion::clear(done, FLASH, widgets::Motion::FAST, widgets::Motion::SLOW)))
        })
        .into_any_element()
    }

    /// Whether the search went to this row or block a moment ago, so that it is lit (and the page is scrolled to what holds it,
    /// once: `at` is where that is laid out).
    fn lit_at(&self, title: &'static str, at: usize) -> bool {
        if self.library_bring(title, at) {
            return false;
        }
        let Some(flash) = self.flash.as_ref().filter(|flash| flash.page == self.page && flash.title == title) else { return false };
        if flash.scrolled.get() < SCROLLS {
            self.flash_at.set(Some(at));
        }
        true
    }

    /// One setting, laid out as a row of its group: its name and what it does at the left, its control at the right.
    fn row_line(&self, row: Row, lit: bool) -> AnyElement {
        let theme = self.theme;
        // With words under the title the control stands on the title's line, whatever the words come to;
        // with none, or when the control is a tall one, it is the middle of the row.
        let told = row.detail.is_some() && !row.tall;
        let (title, flip) = (row.title, row.flip.clone());
        let line = div()
            .w_full()
            .flex_none()
            .relative()
            .when(lit, |line| line.child(self.wash(0.0, controls::RADIUS_CARD)))
            .min_h(px(crate::scale::row_height(crate::scale::Row::Setting)))
            .px(px(controls::MD))
            .py(px(if row.tall { controls::MD } else { crate::scale::row_pad(crate::scale::Row::Setting) }))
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
                    .child(named(
                        div()
                            .text_size(px(controls::SETTING_TITLE))
                            .line_height(px(TITLE_LINE))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(row.title),
                        // The title's own box, for the scripts that read what a page's type comes to: `settings-row-NAME`.
                        || format!("settings-row-{}", probe::slug(row.title, || "row".to_string())),
                    ))
                    .when_some(row.detail, |column, (detail, color)| {
                        column.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(detail))
                    }),
            )
            .child(div().flex_none().flex().items_center().when(told, |control| control.h(px(TITLE_LINE))).child(row.control));
        // The row of a switch is the switch's to the last point: a press on the words flips it too, and the pointer says so.
        match flip {
            Some(flip) => line
                .id(SharedString::from(format!("settings-row-{title}")))
                .cursor_pointer()
                .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
                .into_any_element(),
            None => line.into_any_element(),
        }
    }

    /// The rows of a group, in the order they are said, with nothing between one and the next but the room a row has of its own.
    /// `lit_in` is where the page is to be scrolled to if the search went to one of them.
    fn fill_card(&self, card: Div, items: Vec<Item>, lit_in: usize) -> Div {
        let mut card = card;
        for item in items {
            let piece = match item {
                Item::Row(row) => {
                    let lit = self.lit_at(row.title, lit_in);
                    self.row_line(row, lit).into_any_element()
                }
                Item::Pointer(row) => self.row_line(row, false).into_any_element(),
                // A form or a list inside a group has the room of a row over it and under it. Its wells and its words are laid
                // out as the rows' are: a well's edge is where a lit row's is, and the words in it are where a row's words are.
                Item::Block { label, body, .. } => {
                    let lit = self.lit_at(label, lit_in);
                    div()
                        .w_full()
                        .flex_none()
                        .relative()
                        .py(px(controls::MD))
                        .when(lit, |block| block.child(self.wash(0.0, controls::RADIUS_CARD)))
                        .child(body)
                        .into_any_element()
                }
                _ => continue,
            };
            card = card.child(piece);
        }
        card
    }

    /// What is on a page, as it is laid out: the rows that follow one another are one group and a card (`controls::settings_card`),
    /// a heading is a word over the group that follows it, and a block stands as it is made (a block that is a card, a list or a
    /// form is not wrapped in a second one), while a group of advanced settings is a card of its own. Between one thing and the
    /// next there is the room `room_over` gives.
    fn lay_out(&self, items: Vec<Item>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut laid: Vec<AnyElement> = Vec::new();
        let mut last = Laid::Nothing;
        // How many cards of rows the page has so far: each is known to the scripts as `settings-card-N`.
        let mut cards = 0;
        // The rows of the group that is being filled.
        let mut rows: Vec<Item> = Vec::new();
        let mut items = items.into_iter().peekable();
        loop {
            let next = items.next();
            // A group is closed by whatever is not a row: it is laid out when it is known to be whole.
            if !matches!(next, Some(Item::Row(_) | Item::Pointer(_))) && !rows.is_empty() {
                let at = laid.len();
                let card = controls::settings_card(&theme).mt(px(room_over(last, Laid::Card)));
                let card = self.fill_card(card, std::mem::take(&mut rows), at);
                laid.push(named(card, || format!("settings-card-{cards}")).into_any_element());
                cards += 1;
                last = Laid::Card;
            }
            let Some(item) = next else { break };
            match item {
                Item::Row(_) | Item::Pointer(_) => rows.push(item),
                // The card that was being filled is closed already, and the next row opens one.
                Item::Break => {}
                Item::Heading(title) => {
                    let about = match items.peek() {
                        Some(Item::About(about)) => {
                            let about = *about;
                            items.next();
                            about
                        }
                        _ => "",
                    };
                    laid.push(
                        controls::settings_section_header(title, about, &theme).mt(px(room_over(last, Laid::Heading))).into_any_element(),
                    );
                    last = Laid::Heading;
                }
                // A line about a heading that there is none before: it is read as a block of words.
                Item::About(about) => {
                    laid.push(self.lead(about).mt(px(room_over(last, Laid::Card))).into_any_element());
                    last = Laid::Card;
                }
                Item::Block { label, body, .. } => {
                    // A block has a word over it of its own, so it is a section: the room of a heading, unless a heading is
                    // what it follows.
                    let lit = self.lit_at(label, laid.len());
                    laid.push(
                        div()
                            .w_full()
                            .flex_none()
                            .relative()
                            .mt(px(room_over(last, if last == Laid::Card { Laid::Heading } else { Laid::Card })))
                            .when(lit, |block| block.child(self.wash(controls::SM, controls::RADIUS_CARD)))
                            .child(body)
                            .into_any_element(),
                    );
                    last = Laid::Card;
                }
                // A block that is a card itself: the room of a card over it, and what a search lit is lit round the card's own corners.
                Item::Card { label, body, .. } => {
                    let lit = self.lit_at(label, laid.len());
                    laid.push(
                        div()
                            .w_full()
                            .flex_none()
                            .relative()
                            .mt(px(room_over(last, Laid::Card)))
                            .when(lit, |block| block.child(self.wash(controls::SM, controls::RADIUS_SHEET + controls::SM)))
                            .child(body)
                            .into_any_element(),
                    );
                    last = Laid::Card;
                }
                Item::Trouble(line) => {
                    laid.push(
                        div()
                            .flex_none()
                            .mt(px(controls::SM))
                            .text_size(px(12.0))
                            .text_color(theme.danger)
                            .child(line)
                            .into_any_element(),
                    );
                    last = Laid::Card;
                }
                Item::Advanced(group) => {
                    let at = laid.len();
                    let card = controls::settings_card(&theme).mt(px(room_over(last, Laid::Card))).child(group.header);
                    let card = if group.open {
                        card.child(self.fill_card(div().w_full().flex().flex_col(), group.items, at))
                    } else {
                        card
                    };
                    laid.push(named(card, || format!("settings-card-{cards}")).into_any_element());
                    cards += 1;
                    last = Laid::Card;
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
        let state = if refused {
            controls::FieldState::Refused
        } else if focused {
            controls::FieldState::Focused
        } else {
            controls::FieldState::Rest
        };
        named(
            controls::field_well(&theme, state)
                .id(id)
                .relative()
                .min_w_0()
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
            .px(px(controls::MD))
            .text_size(px(12.0))
            .text_color(self.theme.danger)
            .when_some(note, |row, note| row.child(note))
    }

    /// A word over a section of a page: the same over a group of rows and over a form.
    fn caption(&self, title: impl AsRef<str>) -> Div {
        div()
            .flex_none()
            .px(px(controls::MD))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(self.theme.text)
            .child(SharedString::from(title.as_ref().to_string()))
    }

    /// What a section is for, in words that are read once.
    fn lead(&self, about: &'static str) -> Div {
        div().flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(about)
    }

    /// What a block says of itself, over its form: the word over it, and what it is for.
    fn block_title(&self, title: &'static str, about: &'static str) -> Div {
        controls::settings_section_header(title, about, &self.theme)
    }

    /// What was added, as a list: one group and a card, the rows one under the other with the room a row has of its own. The
    /// lists of computers, of folders, of programs and of agents are all this.
    fn list_card(&self, rows: Vec<Div>) -> Div {
        controls::settings_card(&self.theme).children(rows)
    }

    /// One line of such a list: room to read it, and what can be done with it at the right. Its corners are round for the wash
    /// of a search that went to it.
    fn list_row(&self) -> Div {
        div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(controls::MD))
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .rounded(px(controls::RADIUS_CARD))
            .flex()
            .items_center()
            .gap(px(controls::MD))
    }

    /// A row of a list that opens under itself when it is pressed: the room of `list_row`, with the press given to the whole height
    /// of the line (`press_area`) and not to the words in it. What is beside the press (a switch, a button) is a second child of the
    /// row and does not open it.
    fn list_row_to_press(&self) -> Div {
        div()
            .flex_none()
            .min_h(px(crate::scale::row_height(crate::scale::Row::Listed)))
            .px(px(controls::MD))
            .rounded(px(controls::RADIUS_CARD))
            .flex()
            .items_stretch()
            .gap(px(controls::MD))
    }

    /// The part of such a row that is pressed: the words of the line, centred on it, with the room over and under them that a list
    /// row has.
    fn press_area(&self) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .cursor_pointer()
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
                (format!("Not found on {}", controls::Host::ThisMac.in_a_sentence()), theme.text_faint, None, false)
            } else {
                match &entry.standing {
                    Has::Absent => ("Has none of them".to_string(), theme.text_dim, Some("Give"), false),
                    Has::Current(serve) if *serve == words => {
                        (format!("Has them: it can {}", wanted.can()), theme.ok, None, true)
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
                    widgets::button(("tools-give", ix), label, Kind::Secondary, theme)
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
                .child(widgets::disc(28.0, crate::mark::auto_rgb(agent.title()), face, None, theme))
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
                    .tone(&theme, Tone::Sunken)
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .child(SharedString::from(program.clone()))
                    .child(named(
                        controls::icon_button(("forget-agent", ix), assets::CLOSE, theme).on(Tone::Card).on_click(cx.listener(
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
                "Programs Cursio follows as agents, besides those it knows",
            ))
            .when(!listed.is_empty(), |column| column.child(div().flex().flex_wrap().gap(px(6.0)).children(chips)))
            .child(div().flex().items_center().gap(px(8.0)).child(field).child(named(
                widgets::button("add-program", "Add", if ready { Kind::Primary } else { Kind::Secondary }, theme)
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_program(window, cx))),
                || "add-program".to_string(),
            )))
            .child(self.note_under_field(self.bad_name.then(|| {
                SharedString::from("That is not the name of a program: letters, digits and - _ . + only.")
            })))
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
                        controls::icon_button(("forget-palette", ix), assets::CLOSE, theme).on(Tone::Card).on_click(cx.listener(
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
                "Started from the palette in a new tab",
            ))
            .when(!listed.is_empty(), |column| column.child(self.list_card(listed)))
            .child(div().flex().items_center().gap(px(8.0)).child(name).child(command).child(named(
                widgets::button("add-agent", "Add", if ready { Kind::Primary } else { Kind::Secondary }, theme)
                    .disabled(!ready)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_agent(window, cx))),
                || "add-agent".to_string(),
            )))
            .child(self.note_under_field(self.agent_note.clone().map(SharedString::from)))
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
            Shortcut::QuickEntry => (config.quick_entry.key.as_str(), !config.quick_entry.key.trim().is_empty(), 5),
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
        // The key box and its cross are stops of the Tab key, in the order they are drawn: Enter or Space on the box begins recording the
        // key, as a click does (Esc then leaves it as it is, `record_key`), and on the cross turns the key off.
        let well = named(
            controls::key_well(("shortcut", id), &theme, recording, on, valid, shown)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.record(which, window, cx))),
            move || format!("shortcut-{id}"),
        );
        let well = self.stop_of(
            &format!("shortcut-{id}"),
            controls::RADIUS_CARD,
            move |this, event, window, cx| {
                if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    return false;
                }
                this.record(which, window, cx);
                true
            },
            well,
            cx,
        );
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(well)
            .child(if on && !recording && which != Shortcut::Dictation {
                let cross = named(
                    controls::icon_button(("shortcut-off", id), assets::CLOSE, theme).on(Tone::Card).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.pick(Pick::Shortcut(which, None), cx),
                    )),
                    move || format!("shortcut-off-{id}"),
                );
                self.stop_of(
                    &format!("shortcut-off-{id}"),
                    controls::RADIUS,
                    move |this, event, _, cx| {
                        if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            return false;
                        }
                        this.pick(Pick::Shortcut(which, None), cx);
                        true
                    },
                    cross,
                    cx,
                )
                .into_any_element()
            } else {
                // The room of the button is kept where there is none, so that every key well ends at one edge.
                div().w(px(controls::ICON_BUTTON)).h(px(controls::ICON_BUTTON)).flex_none().into_any_element()
            })
    }

    /// A line that says a setting is set on another page, and takes you there: the title the setting has, where it is, and a
    /// quiet button. A search does not list it: the setting is found where it is.
    fn pointer(
        &self,
        title: &'static str,
        about: &'static str,
        id: &'static str,
        label: &'static str,
        page: Page,
        cx: &mut Context<Self>,
    ) -> Item {
        let link = named(
            widgets::button(id, label, Kind::Quiet, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.go(page, window, cx);
                window.focus(&this.focus, cx);
            })),
            move || id.to_string(),
        );
        let Item::Row(row) = self.row(title, about, "", link) else { unreachable!("a row is a row") };
        Item::Pointer(row)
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
    fn shortcut_detail(&self, which: Shortcut, does: &'static str) -> Option<(SharedString, Hsla)> {
        if self.recording == Some(which) {
            return Some(match &self.refused {
                Some(why) => (SharedString::from(why.clone()), self.theme.danger),
                None => (
                    SharedString::from(
                        "Press the keys you want. Esc leaves it as it is, Backspace turns it off".to_string(),
                    ),
                    self.theme.text,
                ),
            });
        }
        // A row whose title says it all has no words under it, until its key is being recorded.
        (!does.is_empty()).then(|| (SharedString::from(does), self.theme.text_dim))
    }

    // ---- the pages ------------------------------------------------------------

    /// What is on a page.
    fn items(&self, page: Page, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        match page {
            Page::Appearance => self.appearance_items(cx),
            Page::Terminal => self.terminal_items(window, cx),
            // The editor is below the folders: what a script clicks among them has not moved.
            Page::Projects => {
                let mut items = vec![Item::Block {
                    label: "Project folders",
                    words: "projects folders roots where code repos repositories git look find known directory list palette workspace workspaces open folder choose browse",
                    body: self.roots_block(window, cx).into_any_element(),
                }];
                items.extend(self.editor_items(cx));
                items
            }
            Page::Shortcuts => self.shortcut_items(cx),
            Page::Dictation => self.dictation_items(cx),
            Page::Notifications => self.notification_items(cx),
            Page::Agents => self.agent_items(window, cx),
            Page::Tools => self.tool_items(cx),
            Page::Computers => self.computers_items(window, cx),
            Page::Library => self.library_items(window, cx),
            Page::Schedules => self.schedule_items(window, cx),
            Page::Plugins => self.plugins_items(window, cx),
            Page::Rail => self.rail_items(cx),
        }
    }

    // ---- where projects are looked for ----------------------------------------

    /// Looks for the projects that are in the folders the config names, out of
    /// the way of the window, to say how many there are, and which.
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
        let home = roots::home();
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
        let home = roots::home();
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
                        controls::icon_button(("forget-root", ix), assets::CLOSE, theme).on(Tone::Card)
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
                    roots::suggestion(("root-suggest", ix), SharedString::from(roots::suggestion_words(&shown)), theme).on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.add_root_named(take.clone(), window, cx),
                    )),
                    move || format!("root-suggest-{ix}"),
                )
                .into_any_element()
            })
            .collect();

        let found = roots_found_line(self.roots_found.as_deref(), !self.config.project_roots.is_empty());
        let field = self.text_box("root-field", &self.root_field, false, window, cx).flex_1();
        let ready = !self.root_field.read(cx).text().trim().is_empty();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            // What a project is, in one line, and the way to open a folder that is not one yet (the dialog of the window asks for it).
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .child(div().flex_1().min_w_0().text_size(px(12.5)).text_color(theme.text_dim).child(projects::WHAT_A_PROJECT_IS))
                    .child(named(
                        widgets::button("open-folder", projects::OPEN_FOLDER, Kind::Secondary, theme)
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenFolder))),
                        || "open-folder".to_string(),
                    )),
            )
            .child(self.block_title(
                "Folders to look in",
                "Folders named here are searched for projects too (\u{2318}O)",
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
                column.child(
                    div().flex_none().px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text)),
                )
            })
            .when(!suggestions.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().ml(px(controls::MD)).mr(px(4.0)).text_size(px(12.0)).text_color(theme.text_dim).child(roots::SUGGESTED))
                        .children(suggestions),
                )
            })
            .child(div().flex().items_center().gap(px(8.0)).child(field).child(named(
                // Pressed with nothing typed it says what a folder looks like, so it is quiet until there is one and not off.
                widgets::button("add-root", "Add", if ready { Kind::Primary } else { Kind::Secondary }, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_root(window, cx))),
                || "add-root".to_string(),
            )))
            .child(self.note_under_field(self.root_note.clone().map(SharedString::from)))
    }

    /// The rows of pointing at the screen: the key, and talking after it.
    fn region_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![self.row_told(
            shortcut_name(Shortcut::Region),
            self.shortcut_detail(Shortcut::Region, "Draw a frame; the picture goes to the agent"),
            "hotkey global region screenshot picture capture frame",
            self.shortcut(Shortcut::Region, cx),
        )];
        if self.config.region.enabled {
            items.push(self.row(
                "Talk after the picture",
                "",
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
        // What a person comes to this page for is first: what agents may do in Cursio, the switch for its own threads, and which
        // agents have it. (Showing an agent something and the limits follow, and a script that scrolls to the end of the page
        // finds them where they were counted from the end.)
        let mut items = vec![
            Item::Heading("Give agents tools"),
            Item::About(
                "What an agent may do in Cursio",
            ),
            self.row_told(
                "What they can do",
                Some((SharedString::from(tools_about(config.tools.set)), self.theme.text_dim)),
                "mcp tools panes browser screen look read only computer use mouse keyboard",
                tools_set,
            ),
            self.row(
                mcp_setup::TOOLS_FOR_THREADS,
                page_words::TOOLS_FOR_THREADS_ABOUT,
                page_words::TOOLS_FOR_THREADS_WORDS,
                self.switch_for(
                    "chat-tools",
                    "chat-tools".to_string(),
                    config.chat_tools() != config::ChatTools::None,
                    {
                        let level = config::ChatTools::of(config.tools.set);
                        move |on| Pick::ChatTools(if on { level } else { config::ChatTools::None })
                    },
                    cx,
                ),
            ),
            Item::Block {
                label: page_words::AGENTS_WITH_THE_TOOLS,
                words: page_words::AGENTS_WITH_THE_TOOLS_WORDS,
                // The words over the card are drawn: without them "Has none of them" and "Give" point at nothing.
                body: div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(controls::SM))
                    .child(self.block_title(page_words::AGENTS_WITH_THE_TOOLS, ""))
                    .child(self.tools_agents(cx))
                    // What goes with the list is a note under it, and not a heading over nothing (P3-15 of the third audit).
                    .child(named(
                        div()
                            .px(px(controls::MD))
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(self.theme.text_dim)
                            .child(page_words::TOOLS_FOUND_AT_START),
                        || "tools-restart-note".to_string(),
                    ))
                    .into_any_element(),
            },
            Item::Heading("Show an agent something"),
        ];
        // The key for pointing at the screen, and talking after the frame, are set where the shortcuts are.
        items.push(self.pointer(
            shortcut_name(Shortcut::Region),
            "Its key, and talking after the frame, are set on the Shortcuts page",
            "link-point-at-the-screen",
            "Open Shortcuts",
            Page::Shortcuts,
            cx,
        ));
        items.push(self.row(
            "Try it now",
            "",
            "point screen frame picture region screenshot show agent button",
            named(
                widgets::button("region-now", "Point at the screen", Kind::Secondary, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::PointAtScreen))),
                || "region-now".to_string(),
            ),
        ));
        // (Above the rest of the page, which a script that scrolls to the end and clicks where a row is drawn counts on
        // staying where it is.)
        items.extend(self.browser_items(cx));
        items.extend(vec![
            Item::Heading("Limits"),
            self.row_told(
                "Show Claude Code's limits",
                Some(match &self.limits_said {
                    Some(problem) => (SharedString::from(problem.clone()), self.theme.danger),
                    None => (
                        SharedString::from(
                            "Shows the 5-hour and weekly limits. Off puts your own status line back",
                        ),
                        self.theme.text_dim,
                    ),
                }),
                "claude code limits usage 5 hour weekly week status line statusline show",
                self.limits_switch(cx),
            ),
        ]);
        items
    }

    fn shortcut_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![
            self.row_told(
                shortcut_name(Shortcut::Window),
                self.shortcut_detail(Shortcut::Window, "Works from any app. Press it again to hide Cursio"),
                "hotkey global summon window",
                self.shortcut(Shortcut::Window, cx),
            ),
            self.row_told(
                shortcut_name(Shortcut::QuickEntry),
                self.shortcut_detail(Shortcut::QuickEntry, "A field over every window: words, a file or a picture to an agent"),
                "hotkey global quick entry bar prompt field send agent",
                self.shortcut(Shortcut::QuickEntry, cx),
            ),
            self.row(
                "Click on the menu bar icon",
                "Opens the Quick Entry bar, or the menu. A right click always opens the menu, and Option shows or hides the window",
                "menu bar icon click left right quick entry bar menu status item",
                self.segments(
                    "menubar-click",
                    &[("Quick Entry", config::MenubarClick::Bar), ("Menu", config::MenubarClick::Menu)],
                    self.config.menubar_click,
                    Pick::MenubarClick,
                    cx,
                ),
            ),
            self.row_told(
                shortcut_name(Shortcut::Agents),
                self.shortcut_detail(Shortcut::Agents, "Opens the agent that waits most"),
                "hotkey global rail inbox card waiting",
                self.shortcut(Shortcut::Agents, cx),
            ),
        ];
        items.extend(self.region_items(cx));
        // The key of dictation is set where dictation is (it is one setting, on one page): here is the way to it.
        items.push(self.pointer(
            shortcut_name(Shortcut::Dictation),
            "Set on the Dictation page",
            "link-dictation-key",
            "Open Dictation",
            Page::Dictation,
            cx,
        ));
        items.push(self.row_told(
            shortcut_name(Shortcut::NextWaiting),
            self.shortcut_detail(Shortcut::NextWaiting, "Press again for the next"),
            "hotkey global rail jump next waiting agent asks finished failed longest cycle",
            self.shortcut(Shortcut::NextWaiting, cx),
        ));
        let theme = self.theme;
        let key_badge = |name: &'static str, keys: &'static str| {
            named(
                div()
                    .flex_none()
                    .h(px(22.0))
                    .px(px(controls::SM))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .tone(&theme, Tone::Sunken)
                    .text_size(px(11.5))
                    .text_color(theme.text)
                    .child(keys),
                move || name.to_string(),
            )
        };
        items.push(Item::Heading("In the window"));
        items.push(self.row(
            "Command palette",
            "Commands, tabs, files and projects",
            "command palette search goto cmd p cmd k thread",
            key_badge("shortcut-panel-command-palette", "\u{2318}P / \u{21e7}\u{2318}P"),
        ));
        items.push(self.row(
            "Clear terminal screen",
            "Clears the screen and scrollback in a Terminal pane (\u{2318}K opens the palette in a Thread)",
            "clear screen terminal scrollback cmd k",
            key_badge("shortcut-panel-clear-screen", "\u{2318}K"),
        ));
        items.extend([
            Item::Heading("Panels and menus"),
            self.row(
                "Sessions panel",
                "Opens Sessions and focuses its list; Esc returns to the pane",
                "panel sessions focus list keyboard shortcut cmd alt option s",
                key_badge("shortcut-panel-sessions", "\u{2325}\u{2318}S"),
            ),
            self.row(
                "Files tree",
                "Opens Files and focuses its tree; \u{2318}B shows or hides the panel",
                "panel files tree explorer focus keyboard shortcut cmd alt option f",
                key_badge("shortcut-panel-files", "\u{2325}\u{2318}F"),
            ),
            self.row(
                "Changes list",
                "Opens Changes and focuses its list; Esc returns to the pane",
                "panel changes diff git modified focus keyboard shortcut cmd alt option c",
                key_badge("shortcut-panel-changes", "\u{2325}\u{2318}C"),
            ),
            self.row(
                "Context menu",
                "Opens the right-click menu of the focused tab, pane, row or message",
                "context menu right click keyboard shortcut shift f10 menu key",
                key_badge("shortcut-panel-context-menu", "\u{21e7}F10"),
            ),
        ]);
        items.extend(self.trouble.iter().map(|line| Item::Trouble(SharedString::from(line.clone()))));
        items
    }

    fn dictation_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let dictation = self.switch("dictation", voice.enabled, Pick::Dictation, cx);
        let mut items = vec![self.row(
            "Dictation",
            "Hold the key, speak, let go: the words are typed in the pane",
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
                shortcut_name(Shortcut::Dictation),
                self.shortcut_detail(Shortcut::Dictation, ""),
                "hotkey global voice talk microphone speech",
                self.shortcut(Shortcut::Dictation, cx),
            ));
            // What macOS says is told when it is not yes.
            items.extend(self.access_row(cx));
            items.extend([
                self.row(
                    "The key works as",
                    "",
                    "hold toggle push to talk",
                    voice_mode,
                ),
                self.row(
                    "Press Return after the words",
                    page_words::SENDS_AT_ONCE,
                    "enter send submit",
                    voice_send,
                ),
                self.row(
                    "Recognize on this Mac",
                    "Your voice stays here if the language is installed",
                    "offline privacy on device",
                    voice_device,
                ),
                self.row(
                    "Language",
                    "Another language is set in config.toml by its code, like de-DE",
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
            self.row("Banners", "Everything below, while you are elsewhere", "notifications alerts banner", notifications),
            self.row(
                "Dock badge",
                "Agents waiting",
                "badge dock icon count number red asks waiting not in front",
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
            // How a command that ends is told is this page's: the time it has to run (above) and what the banner adds (here). The Terminal
            // page points here, and has no control of its own for either.
            let told_how = self.switch("notify-commands", self.config.terminal.notify_commands, Pick::NotifyCommands, cx);
            items.extend([
                self.row("Bell", "A program’s bell, while you are elsewhere", "beep sound", told_bell),
                self.row(
                    "Messages from programs",
                    "A program’s own notices, while you are elsewhere",
                    "osc escape sequence",
                    told_programs,
                ),
                self.row("When a command ends", "Tells you if it ran this long", "finished long running command", told_finished),
                self.row(
                    "Say how it ended",
                    "Adds the exit code, in shells that say where commands are",
                    "notify notification tell exit status code failed failure worked command banner shell marks terminal background",
                    told_how,
                ),
                self.row(
                    "An agent that goes quiet",
                    "Done or waiting, after this long",
                    "idle waiting silent",
                    told_quiet,
                ),
            ]);
        }
        items
    }

    fn agent_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        // The one list of agents, and the form of one of your own.
        let mut items = self.catalogue_items(window, cx);
        // What agents are told at the start of a session, and how far they may go in starting agents of their own.
        items.extend(self.teach_items(cx));
        items.extend(self.checkpoint_items(cx));
        // What a Thread shows of the agent: its own choice, beside the one for Undo above it. (Whether an agent thinks, and how deeply,
        // is the agent's own: this is only whether the Thread has a row for what it thought.)
        let show_thoughts = self.switch("settings-show-thoughts", config.show_thoughts(), Pick::ShowThoughts, cx);
        items.push(Item::Heading("In a Thread"));
        items.push(self.row(
            "Show thinking",
            "The agent's thoughts, folded in a line. Off: they are not shown.",
            "thinking thoughts thought reasoning think fold folded hide hidden show shown",
            show_thoughts,
        ));
        let resume_agents = self.switch("resume-agents", config.resume_agents(), Pick::ResumeAgents, cx);
        items.push(Item::Heading("After a restart"));
        items.push(self.row(
            "Carry on agents after a restart",
            "Starts each agent back in its session when Cursio reopens",
            "resume restore restart session carry on continue reboot crash last",
            resume_agents,
        ));
        // What few people need, at the end: which programs are followed, and which the palette starts.
        let lists = vec![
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
        ];
        items.push(self.advanced(ADVANCED_AGENTS, "Programs to follow, and the ones the palette starts", lists, cx));
        items
    }

    /// The searchable entries of a page (`(title, detail, words, group)`) without building any widget tree or control.
    pub(super) fn searchable_of(&self, page: Page) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let shortcut_detail =
            |which: Shortcut, does: &'static str| self.shortcut_detail(which, does).map(|(text, _)| text.to_string()).unwrap_or_default();
        match page {
            Page::Appearance => vec![
                ("Theme", "Auto follows your Mac".to_string(), "dark light colours appearance auto system mode follows when Cursio opens", None),
                (
                    "Color scheme",
                    String::new(),
                    "theme colour color scheme palette solarized gruvbox nord dracula tokyo catppuccin one dark rose pine everforest kanagawa ayu swatches enter keeps it previews each as you move",
                    None,
                ),
                (
                    "Translucent window",
                    if crate::theme::glass_supported() { String::new() } else { "Blurs the desktop behind the window".to_string() },
                    "glass blur transparent translucent frosted vibrancy desktop see through contrast text",
                    None,
                ),
                ("Tabs", String::new(), "vertical horizontal sidebar side top strip list agents layout where every tab says how its agent is", None),
                (
                    "Interface size",
                    String::new(),
                    "ui scale zoom interface size bigger smaller chrome magnify percent display retina text of the panes has its own size",
                    None,
                ),
                ("Density", String::new(), "density compact comfortable tight rows spacing dense roomy lists sessions files changes tabs palette", None),
                (
                    "Agent icons",
                    String::new(),
                    "agent icons logo marks plain brand colour color disc tile multicolour quiet calm a colour or picture chosen for a tab",
                    None,
                ),
                ("Menu bar icon", "\u{2325}-click shows or hides the window".to_string(), "tray status bar menu list", None),
                (
                    "Open Cursio at login",
                    self.login_item_row().detail.to_string(),
                    login_item::LOGIN_ITEM_WORDS,
                    None,
                ),
                (
                    "Tab details",
                    String::new(),
                    "tab details facts branch git dirty files changed ports localhost server last message agent said sidebar overview card",
                    None,
                ),
                (
                    "Import from another terminal",
                    String::new(),
                    "import migrate move bring ghostty wezterm iterm iterm2 alacritty terminal.app settings colours colors theme another terminal scrollback option key config is copied first",
                    None,
                ),
            ],
            Page::Notifications => {
                let mut entries = vec![
                    ("Banners", "Everything below, while you are elsewhere".to_string(), "notifications alerts banner", None),
                    ("Dock badge", "Agents waiting".to_string(), "badge dock icon count number red asks waiting not in front", None),
                ];
                if self.config.notifications.enabled {
                    entries.extend([
                        ("Bell", "A program\u{2019}s bell, while you are elsewhere".to_string(), "beep sound", None),
                        (
                            "Messages from programs",
                            "A program\u{2019}s own notices, while you are elsewhere".to_string(),
                            "osc escape sequence",
                            None,
                        ),
                        ("When a command ends", "Tells you if it ran this long".to_string(), "finished long running command", None),
                        (
                            "Say how it ended",
                            "Adds the exit code, in shells that say where commands are".to_string(),
                            "notify notification tell exit status code failed failure worked command banner shell marks terminal background",
                            None,
                        ),
                        ("An agent that goes quiet", "Done or waiting, after this long".to_string(), "idle waiting silent", None),
                    ]);
                }
                entries
            }
            Page::Shortcuts => {
                let mut entries = vec![
                    (
                        shortcut_name(Shortcut::Window),
                        shortcut_detail(Shortcut::Window, "Works from any app. Press it again to hide Cursio"),
                        "hotkey global summon window",
                        None,
                    ),
                    (
                        shortcut_name(Shortcut::QuickEntry),
                        shortcut_detail(Shortcut::QuickEntry, "A field over every window: words, a file or a picture to an agent"),
                        "hotkey global quick entry bar prompt field send agent",
                        None,
                    ),
                    (
                        "Click on the menu bar icon",
                        "Opens the Quick Entry bar, or the menu. A right click always opens the menu, and Option shows or hides the window".to_string(),
                        "menu bar icon click left right quick entry bar menu status item",
                        None,
                    ),
                    (
                        shortcut_name(Shortcut::Agents),
                        shortcut_detail(Shortcut::Agents, "Opens the agent that waits most"),
                        "hotkey global rail inbox card waiting",
                        None,
                    ),
                    (
                        shortcut_name(Shortcut::Region),
                        shortcut_detail(Shortcut::Region, "Draw a frame; the picture goes to the agent"),
                        "hotkey global region screenshot picture capture frame",
                        None,
                    ),
                ];
                if self.config.region.enabled {
                    entries.push(("Talk after the picture", String::new(), "voice microphone region screenshot", None));
                }
                entries.push((
                    shortcut_name(Shortcut::NextWaiting),
                    shortcut_detail(Shortcut::NextWaiting, "Press again for the next"),
                    "hotkey global rail jump next waiting agent asks finished failed longest cycle",
                    None,
                ));
                entries.push((
                    "Command palette",
                    "Commands, tabs, files and projects".to_string(),
                    "command palette search goto cmd p cmd k thread",
                    None,
                ));
                entries.push((
                    "Clear terminal screen",
                    "Clears the screen and scrollback in a Terminal pane (\u{2318}K opens the palette in a Thread)".to_string(),
                    "clear screen terminal scrollback cmd k",
                    None,
                ));
                entries.extend([
                    (
                        "Sessions panel",
                        "Opens Sessions and focuses its list; Esc returns to the pane".to_string(),
                        "panel sessions focus list keyboard shortcut cmd alt option s",
                        None,
                    ),
                    (
                        "Files tree",
                        "Opens Files and focuses its tree; \u{2318}B shows or hides the panel".to_string(),
                        "panel files tree explorer focus keyboard shortcut cmd alt option f",
                        None,
                    ),
                    (
                        "Changes list",
                        "Opens Changes and focuses its list; Esc returns to the pane".to_string(),
                        "panel changes diff git modified focus keyboard shortcut cmd alt option c",
                        None,
                    ),
                    (
                        "Context menu",
                        "Opens the right-click menu of the focused tab, pane, row or message".to_string(),
                        "context menu right click keyboard shortcut shift f10 menu key",
                        None,
                    ),
                ]);
                entries
            }
            Page::Dictation => {
                let mut entries = vec![(
                    "Dictation",
                    "Hold the key, speak, let go: the words are typed in the pane".to_string(),
                    "voice talk microphone speech",
                    None,
                )];
                if self.config.voice.enabled {
                    entries.push((
                        shortcut_name(Shortcut::Dictation),
                        shortcut_detail(Shortcut::Dictation, ""),
                        "hotkey global voice talk microphone speech",
                        None,
                    ));
                    match &self.access {
                        Access::Ready => {}
                        Access::Undecided => entries.push((
                            "Microphone and speech",
                            "macOS has not been asked yet: it asks the first time you dictate, or now".to_string(),
                            "permission allow access",
                            None,
                        )),
                        Access::Refused(why) => {
                            entries.push(("Microphone and speech", why.clone(), "permission denied access", None));
                        }
                    }
                    entries.extend([
                        ("The key works as", String::new(), "hold toggle push to talk", None),
                        ("Press Return after the words", page_words::SENDS_AT_ONCE.to_string(), "enter send submit", None),
                        (
                            "Recognize on this Mac",
                            "Your voice stays here if the language is installed".to_string(),
                            "offline privacy on device",
                            None,
                        ),
                        ("Language", "Another language is set in config.toml by its code, like de-DE".to_string(), "speech english russian", None),
                    ]);
                }
                entries
            }
            Page::Projects => {
                let editor_detail = if crate::editor::found().is_empty() { editor_row::NO_EDITOR.to_string() } else { String::new() };
                vec![
                    (
                        "Project folders",
                        String::new(),
                        "projects folders roots where code repos repositories git look find known directory list palette workspace workspaces open folder choose browse",
                        None,
                    ),
                    (
                        "Editor",
                        editor_detail,
                        "editor open in cursor zed vs code vscode ide folder file project ssh remote computer",
                        None,
                    ),
                ]
            }
            Page::Terminal => vec![
                (
                    "Copy on select",
                    "Copies selected text to the clipboard when you let go of the mouse".to_string(),
                    "clipboard mouse selected text is copied as soon as you let go",
                    None,
                ),
                (
                    "Ask before pasting several lines",
                    "Confirms multi-line pastes when bracketed paste is off".to_string(),
                    "paste confirm multiline multiple lines warning bracketed paste shell safety",
                    None,
                ),
                (
                    "Make hard-to-read colours readable",
                    "Lifts text that blends into its background".to_string(),
                    "contrast readable illegible dim dark colour color floor minimum contrast",
                    None,
                ),
                (
                    "Let programs copy to the clipboard",
                    "tmux and vim over ssh copy to this Mac, only while you are in their pane".to_string(),
                    "clipboard osc 52 paste copy program programs tmux vim ssh remote write off allow escape sequence",
                    None,
                ),
                ("Option as Meta", "Option sends Escape before the key, as shells expect".to_string(), "alt escape keyboard shells expect", None),
                ("Visual bell", String::new(), "flash beep sound the pane flashes when a program rings the bell", None),
                (
                    "Scrollback lines",
                    "From the next start".to_string(),
                    "history lines buffer scroll back memory output each pane keeps more lines use more memory",
                    None,
                ),
                (
                    "Show the rest of a command",
                    "\u{2192} takes it, \u{2325}\u{2192} one word".to_string(),
                    "suggest autosuggest complete history inline grey continue warp fish",
                    None,
                ),
                (
                    "Tab menu",
                    "Tab at a prompt lists completions".to_string(),
                    "tab complete completion menu list flags subcommands options folders warp zsh fish arrows enter escape",
                    None,
                ),
                ("Save each command at once", "zsh, in new panes".to_string(), "history zsh inc_append_history write save file", None),
                (
                    "Let shells say where commands are",
                    "Marks and jumping between prompts need it; applies to new panes".to_string(),
                    "shell integration prompts commands start end zsh bash fish startup file osc 133 cmd up down jump between prompts running shell keeps",
                    None,
                ),
                (
                    "Mark each command",
                    "A tick in the margin shows how it ended; Copy and more on hover".to_string(),
                    "command blocks marks margin tick strip each command exit status copy command copy output select output fix with agent rerun gutter",
                    None,
                ),
                (
                    "Fold old prompts",
                    "A prompt of several lines shrinks to one once its command has run".to_string(),
                    "transient prompts fold collapse compact old prompt one line multi line starship powerlevel10k pure history header",
                    None,
                ),
                ("History file", String::new(), "history file histfile path commands where zsh bash fish", Some(ADVANCED_TERMINAL)),
                (
                    "Family",
                    String::new(),
                    "font family typeface monospace menlo monaco mono jetbrains fira courier terminal every pane",
                    None,
                ),
                ("Size", String::new(), "font size zoom bigger smaller terminal text what every pane uses", None),
                (
                    "Line height",
                    "1.00 is the default; box lines still join".to_string(),
                    "font line height spacing leading gap rows terminal one line to the next",
                    None,
                ),
                (
                    "Ligatures",
                    "Joins -> => != where the font has them".to_string(),
                    "font ligatures ligature arrows programming code calt terminal forms jetbrains mono fira code cascadia never across a change of colour nor at the cursor",
                    None,
                ),
                (
                    "Weight",
                    "A family without that weight is drawn regular".to_string(),
                    "font weight light medium regular thin heavy terminal",
                    None,
                ),
                (
                    "Fallback fonts",
                    String::new(),
                    "font fallback symbols nerd powerline icons emoji missing glyph tofu terminal",
                    None,
                ),
                ("Font preview", String::new(), "font preview sample terminal", None),
                (
                    "Keep each pane\u{2019}s history on disk",
                    "Restores the last 5,000 lines after a restart; off deletes them".to_string(),
                    "scrollback history save disk persist restore restart crash lines private colours folder only you can read",
                    None,
                ),
            ],
            Page::Agents => {
                let orchestration = &self.config.orchestration;
                let limits = crate::checkpoint::Limits::from_config(&self.config);
                let (files, size, one) = crate::chat_checkpoint::limit_words(&limits);
                vec![
                    (
                        catalogue_page::AGENT_LIST,
                        String::new(),
                        "agents list catalogue set up setup your my about hooks hook skill skills teach teaching taught cursio library welcome first run thread threads terminal opens as enter default start new check sign in login install homepage claude codex gemini cursor opencode omp pi grok goose",
                        None,
                    ),
                    (
                        "Add a thread agent",
                        String::new(),
                        "catalogue add own custom thread chat agent acp command program arguments environment variable name",
                        None,
                    ),
                    (
                        "Note at the start of a session",
                        "Tells the agent where it is and what it can do. The skill stays when this is off".to_string(),
                        "tell agents hint session start cursio",
                        None,
                    ),
                    (
                        "Agents may start agents",
                        teach_page::caps_words(orchestration.enabled, orchestration.max_depth, orchestration.max_children),
                        "teach orchestration subagents spawn start agents allow cap limit off on",
                        None,
                    ),
                    ("Levels down", "One is an agent and the agents it started".to_string(), "teach orchestration depth levels nested grandchildren cap limit", None),
                    ("Agents each", "How many an agent may have started at once".to_string(), "teach orchestration children each at once cap limit", None),
                    (
                        "Let agents bring a tab to the front",
                        teach_page::focus_words(self.config.agents_may_focus).to_string(),
                        "teach tab tabs focus front go note move allow agents bring may_focus",
                        None,
                    ),
                    (
                        "Keep a checkpoint at each turn",
                        checkpoints_page::CHECKPOINTS_ABOUT.to_string(),
                        "checkpoint checkpoints undo turn snapshot git back restore revert thread chat",
                        None,
                    ),
                    (
                        "Checkpoint limits",
                        checkpoints_page::limits_words(&files, &size, &one),
                        "checkpoint limits files megabytes mib size too big large",
                        None,
                    ),
                    (
                        "Show thinking",
                        "The agent's thoughts, folded in a line. Off: they are not shown.".to_string(),
                        "thinking thoughts thought reasoning think fold folded hide hidden show shown",
                        None,
                    ),
                    (
                        "Carry on agents after a restart",
                        "Starts each agent back in its session when Cursio reopens".to_string(),
                        "resume restore restart session carry on continue reboot crash last",
                        None,
                    ),
                    ("Programs to follow", String::new(), "programs agents follow track names custom", Some(ADVANCED_AGENTS)),
                    ("Agents in the palette", String::new(), "palette command start launch agents custom", Some(ADVANCED_AGENTS)),
                ]
            }
            Page::Rail => vec![
                (
                    "Show",
                    "Smart shows it only while Cursio is behind".to_string(),
                    "rail edge pill strip notch smart auto always never off point at it to open it in front too",
                    None,
                ),
                ("Side", "Which edge of the window the rail sits on".to_string(), "rail left right edge drag move across", None),
                (
                    "Position",
                    "Drag the rail along its edge, or put it back in the middle".to_string(),
                    "rail middle center drag move reset along the edge to the other one",
                    None,
                ),
                ("Take an answer back for", "Esc takes a picked answer back".to_string(), "undo esc", None),
                (
                    "Show agents started outside Cursio",
                    "In iTerm or an editor\u{2019}s terminal, once set up".to_string(),
                    "outside elsewhere iterm cursor vscode terminal ssh under the others with the app they run in",
                    None,
                ),
            ],
            Page::Library => self.library_searchable(),
            Page::Tools => {
                let bdesc = self.describe_browser();
                let found_detail = if bdesc.contains(" | found none | used none | ") {
                    "No Chromium browser was found: install Chrome, Brave, Edge or Chromium, or name one in CURSIO_BROWSER".to_string()
                } else {
                    "Agents use the highlighted browser".to_string()
                };
                let reset_detail = if let Some((_, rest)) = bdesc.split_once(" | said ") {
                    let raw = rest.trim_end().trim_end_matches(" (wrong)");
                    serde_json::from_str::<String>(raw).unwrap_or_default()
                } else if bdesc.contains(" | reset asked once") {
                    "Press again to sign the agents' browser out of everything".to_string()
                } else {
                    "Signs the agents\u{2019} browser out of everything".to_string()
                };
                let limits_detail = match &self.limits_said {
                    Some(problem) => problem.clone(),
                    None => "Shows the 5-hour and weekly limits. Off puts your own status line back".to_string(),
                };
                vec![
                    (
                        "What they can do",
                        tools_about(self.config.tools.set).to_string(),
                        "mcp tools panes browser screen look read only computer use mouse keyboard",
                        None,
                    ),
                    (
                        mcp_setup::TOOLS_FOR_THREADS,
                        page_words::TOOLS_FOR_THREADS_ABOUT.to_string(),
                        page_words::TOOLS_FOR_THREADS_WORDS,
                        None,
                    ),
                    (page_words::AGENTS_WITH_THE_TOOLS, String::new(), page_words::AGENTS_WITH_THE_TOOLS_WORDS, None),
                    ("Try it now", String::new(), "point screen frame picture region screenshot show agent button", None),
                    (
                        "Open browser panel",
                        "Auto opens it when an agent opens a page".to_string(),
                        "browser panel auto manual open show agent page web chromium",
                        None,
                    ),
                    (
                        "Browsers found",
                        found_detail,
                        "browser browsers found chrome chromium brave edge arc vivaldi detected installed",
                        None,
                    ),
                    (
                        "Browser profile",
                        reset_detail,
                        "browser reset profile cookies logins sign out clear forget cache stop",
                        None,
                    ),
                    (
                        "Show Claude Code's limits",
                        limits_detail,
                        "claude code limits usage 5 hour weekly week status line statusline show",
                        None,
                    ),
                ]
            }
            Page::Computers => {
                let words = page_words::COMPUTERS_WORDS;
                vec![("Your computers", String::new(), words, None), ("Add a computer", String::new(), words, None)]
            }
            Page::Schedules => self.schedules_searchable(),
            Page::Plugins => {
                if !self.plugins.known {
                    return vec![(
                        "Plugins",
                        String::new(),
                        "plugins plugin small programs commands chips tabs extensions older server app quit end sessions",
                        None,
                    )];
                }
                let mut entries = vec![(
                    "Plugins",
                    String::new(),
                    "plugins plugin small programs commands chips tabs extensions new write agent reload all folder",
                    None,
                )];
                if self.plugins.asking.as_ref().is_some_and(|asking| self.plugins.list.iter().any(|plugin| &plugin.id == asking)) {
                    entries.push(("Turn on a plugin", String::new(), "plugins turn on enable trust approve code runs account", None));
                }
                if self.plugins.list.is_empty() {
                    entries.push(("No plugins yet", String::new(), "plugins none empty folder config cursio plugins new", None));
                } else {
                    entries.push((
                        "Installed plugins",
                        String::new(),
                        "plugins installed running off failed needs approval invalid safe mode reload logs switch settings update rollback",
                        None,
                    ));
                }
                entries.push((
                    "Get plugins",
                    String::new(),
                    "plugins get install url github repository folder catalog check updates outdated",
                    None,
                ));
                entries
            }
        }
    }

    /// The rows of every page that go with what is typed, grouped under the pages, the page of the best row first and the best
    /// first in each. A row that two pages have is told once. A block (a list, a form) is looked for by what it is called.
    fn found_rows(&self, query: &str) -> Vec<Found> {
        struct Known {
            page: Page,
            title: &'static str,
            detail: String,
            words: &'static str,
            group: Option<&'static str>,
        }
        let mut known: Vec<Known> = Vec::new();
        for page in Page::ALL {
            for (title, detail, words, group) in self.searchable_of(page) {
                if !known.iter().any(|other| other.title == title) {
                    known.push(Known { page, title, detail, words, group });
                }
            }
        }
        let entries: Vec<settings_search::Entry> = known
            .iter()
            .map(|one| settings_search::Entry { page: one.page.title(), label: one.title, detail: &one.detail, keywords: one.words })
            .collect();
        let found: Vec<Found> = settings_search::rank(query, &entries)
            .into_iter()
            .map(|hit| {
                let one = &known[hit.index];
                Found {
                    page: one.page,
                    title: one.title,
                    detail: SharedString::from(one.detail.clone()),
                    card: if hit.marks.is_empty() { result_cards::card_of(one.page, one.title) } else { None },
                    marks: hit.marks,
                    group: one.group,
                }
            })
            .collect();
        // Under the names of the pages, the page of the best hit first and the best first within each: what a person looks for is
        // under the first name, and not under whichever page stands highest in the list.
        let ranked = settings_search::best_page_first(found, |hit| hit.page);
        // A page that is called what was typed (from three letters) comes before all of them: "terminal" is the Terminal page, and
        // then the rows of other pages that say the word (P3-12 of the third audit).
        let typed = query.trim().to_lowercase();
        let called = (typed.chars().count() >= 3)
            .then(|| Page::ALL.into_iter().find(|page| page.title().to_lowercase().starts_with(&typed)))
            .flatten();
        match called {
            Some(called) => {
                let (named, rest): (Vec<Found>, Vec<Found>) = ranked.into_iter().partition(|hit| hit.page == called);
                named.into_iter().chain(rest).collect()
            }
            None => ranked,
        }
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
                        .flex()
                        .items_center()
                        .gap(px(controls::SM))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .line_height(px(TITLE_LINE))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text)
                                .child(StyledText::new(SharedString::from(title)).with_highlights(marks)),
                        )
                        // A bare word that was found through its card says which card: the other "Size" is not this one.
                        .when_some(hit.card, |title_line, card| {
                            title_line.child(named(
                                div().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_faint).child(card),
                                move || format!("settings-result-{n}-card"),
                            ))
                        }),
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
        let Some(&(page, title, group)) = self.results_shown.get(at) else { return };
        // What was typed, before the page puts the search away: it says whether the row that holds the hit is to be open.
        let typed = self.search.read(cx).text().to_lowercase();
        self.go(page, window, cx);
        self.open_the_computer_behind(page, title, &typed);
        // What was found in a group of advanced settings is shown there, so the group is open.
        self.expanded_advanced.extend(group);
        window.focus(&self.focus, cx);
        self.flash_epoch = self.flash_epoch.wrapping_add(1);
        let epoch = self.flash_epoch;
        self.flash = Some(Flash { page, title, epoch, scrolled: std::cell::Cell::new(0) });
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

    /// The side of the card: what is looked for, the pages, and the file. It stands on the Ground, and the page that is open is
    /// lit on it; a group of pages is told from the next by room, not by a word. When the window is narrow it is a strip over
    /// the page instead, with the pages as chips that wrap.
    fn sidebar(&self, shape: Shape, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let searching = !self.search.read(cx).text().is_empty();
        let focused = self.search.read(cx).focus.is_focused(window);
        let focus = self.search.read(cx).focus.clone();
        // The card is a sheet that nothing shows through, whatever the window is: the Ground here is the whole of its colour.
        let ground = Hsla { a: 1.0, ..design::fill(&theme, Tone::Ground) };
        let state = if focused { controls::FieldState::Focused } else { controls::FieldState::Rest };
        let search = named(
            controls::field_well(&theme, state)
                .id("search")
                .flex_none()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_dim))
                .child(div().flex_1().min_w_0().child(self.search.clone()))
                .when(searching, |row| {
                    row.child(named(
                        controls::small_button("search-clear", assets::CLOSE, theme).on(Tone::Sunken).on_click(cx.listener(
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
        let open_config = self.config_link("open-config", Tone::Ground, cx);
        // The pages are one stop of the Tab key, whichever way they are laid out: the arrows go from one to the next inside it,
        // and the ring is on the page that is lit while the keyboard is there.
        let group = self.stop("pages", cx);
        let group_ring = self.ringed(&group);
        if shape.narrow {
            let chips = Page::ALL.iter().enumerate().map(|(ix, page)| {
                let page = *page;
                let lit = page == self.page && !searching;
                div()
                    .relative()
                    .flex_none()
                    .child(named(
                        controls::chip(
                            ("page-chip", ix),
                            if searching { format!("{} {}", page.title(), self.counts[ix]) } else { page.title().to_string() },
                            theme,
                        )
                        .on(Tone::Ground)
                        .selected(lit)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.go(page, window, cx);
                            window.focus(&this.focus, cx);
                        })),
                        move || format!("page-{}", page.name()),
                    ))
                    .when(group_ring && lit, |chip| chip.child(keys::ring_over(&theme, controls::RADIUS)))
            });
            // In a low window the strip is two lines: the search with the way to the file beside it, and the pages in one row
            // that scrolls (a wheel or a trackpad moves it; the page that is open is brought into view).
            if shape.compact {
                return div()
                    .w_full()
                    .h(px(COMPACT_STRIP))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(controls::SM))
                    .p(px(controls::SM))
                    .rounded_t(px(controls::RADIUS_BIG))
                    .bg(ground)
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(controls::SM))
                            .child(search.flex_1().min_w_0())
                            .child(open_config),
                    )
                    .child(
                        div()
                            .id("settings-chips")
                            .w_full()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(controls::XS))
                            .overflow_x_scroll()
                            .track_scroll(&self.stops.chips)
                            .track_focus(&group.tab_stop(true))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.pages_key(event, window, cx)))
                            .children(chips),
                    );
            }
            return div()
                .w_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .p(px(controls::MD))
                .rounded_t(px(controls::RADIUS_BIG))
                .bg(ground)
                .child(search)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(controls::XS))
                        .track_focus(&group.tab_stop(true))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.pages_key(event, window, cx)))
                        .children(chips),
                )
                // Under the pages and not among them: it opens a file, and in the row of the pages it was read as one more page.
                .child(div().flex_none().flex().child(open_config));
        }
        if self.pages_follow.replace(false) {
            self.pages_scroll.scroll_to_item(page_child_index(self.page));
        }
        // A page is a row of its own: the one that is open is lit as a row of a list is, the one that is pointed at a little less.
        // While a search runs each says how many of its settings were found, and a page with none is the faintest.
        let pages = Page::ALL.into_iter().enumerate().flat_map(|(ix, page)| {
            let active = page == self.page && !searching;
            let count = self.counts[ix];
            let none = searching && count == 0;
            let room = (ix > 0 && Page::ALL[ix - 1].group() != page.group())
                .then(|| div().h(px(controls::SM)).flex_none().into_any_element());
            let line = named(
                div()
                    .id(("page-item", ix))
                    .relative()
                    .w_full()
                    .h(px(32.0))
                    .flex_none()
                    .px(px(controls::MD))
                    .flex()
                    .items_center()
                    .rounded(px(controls::RADIUS_CARD))
                    .cursor_pointer()
                    .text_size(px(13.0))
                    .text_color(if active {
                        theme.text
                    } else if none {
                        theme.text_faint
                    } else {
                        theme.text_dim
                    })
                    .when(active, |row| row.selected_tone(&theme, Tone::Ground))
                    .when(!active, |row| row.hover_tone(&theme, Tone::Ground).pressed_tone(&theme, Tone::Ground))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.go(page, window, cx);
                        window.focus(&this.focus, cx);
                    }))
                    .child(page.title())
                    .when(group_ring && active, |row| row.child(keys::ring_over(&theme, controls::RADIUS_CARD)))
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
                                .text_color(if count > 0 { theme.text_dim } else { theme.text_faint })
                                .child(SharedString::from(count.to_string())),
                        )
                    }),
                move || format!("page-{}", page.name()),
            )
            .into_any_element();
            room.into_iter().chain(std::iter::once(line))
        });
        div()
            .w(px(SIDEBAR))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .p(px(controls::MD))
            .rounded_l(px(controls::RADIUS_BIG))
            .bg(ground)
            .child(search)
            .child(div().h(px(controls::XS)).flex_none())
            // They scroll when the window is too low for them, so that the file below them is never pushed out; the one that is open is
            // brought into view when it changes, and the bar says that there are more.
            .child(
                widgets::scrolling(
                    div()
                        .id("settings-pages")
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap(px(controls::XS))
                        .overflow_y_scroll()
                        .track_scroll(&self.pages_scroll)
                        .track_focus(&group.tab_stop(true))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.pages_key(event, window, cx)))
                        .children(pages),
                    &self.pages_scroll,
                )
                .child(page_list_fades(self.pages_scroll.clone(), ground)),
            )
            .child(open_config)
    }
}


/// Whether there is more of the list of pages above and below what it shows, from where it stands: how far it was taken up (an offset is
/// never above 0) and how far it can go.
fn page_list_edges(offset: f32, most: f32) -> (bool, bool) {
    let at = -offset;
    (at > 1.0, most - at > 1.0)
}

/// Fades over the top and the foot of the list of pages where it goes on, from nothing to the sidebar's own colour, so that the last row
/// that fits is seen to go on and not to end there (P3-17 of the third audit: a low window's list hid six pages with no sign). They are
/// painted after the list is laid out, in the frame that laid it out: what a view reads of a scroll when it is built is the last frame's.
fn page_list_fades(scroll: ScrollHandle, ground: Hsla) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (above, below) = page_list_edges(f32::from(scroll.offset().y), f32::from(scroll.max_offset().y));
            let clear = Hsla { a: 0.0, ..ground };
            let band = gpui_kit::size(bounds.size.width, px(PAGE_LIST_FADE).min(bounds.size.height));
            let fade = |from: Hsla, to: Hsla| {
                gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0))
            };
            if above {
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(bounds.origin, band), fade(ground, clear)));
            }
            if below {
                let origin = gpui_kit::point(bounds.origin.x, bounds.bottom() - band.height);
                window.paint_quad(gpui_kit::fill(gpui_kit::Bounds::new(origin, band), fade(clear, ground)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// How tall the fade at the edge of the list of pages is: a little under one row, so that the row it cuts still reads.
const PAGE_LIST_FADE: f32 = 24.0;

/// Where a page is among the children of the list of pages: its place, and one more for each group before it, which has a gap of its own
/// over its first page.
fn page_child_index(page: Page) -> usize {
    let at = Page::ALL.iter().position(|known| *known == page).unwrap_or(0);
    at + (1..=at).filter(|&ix| Page::ALL[ix - 1].group() != Page::ALL[ix].group()).count()
}

/// What a shortcut is called: the title of its row, and what the message says when another shortcut has its keys. One list, so
/// that the two never differ.
fn shortcut_name(which: Shortcut) -> &'static str {
    match which {
        Shortcut::Window => "Show Cursio",
        Shortcut::Dictation => "Dictation key",
        Shortcut::Agents => "Answer agents",
        Shortcut::Region => "Point at the screen",
        Shortcut::NextWaiting => "Next agent that waits",
        Shortcut::QuickEntry => "Quick Entry",
    }
}

/// A number of seconds, or that it is off.
fn seconds_shown(seconds: u64) -> String {
    if seconds == 0 { "Off".to_string() } else { crate::elapsed::took_secs(seconds) }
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
        self.note_keyboard(window, cx);
        let viewport = crate::scale::viewport(window);
        let shape = card_shape(f32::from(viewport.width), f32::from(viewport.height));
        if self.page == Page::Terminal {
            self.look_for_monospace(cx);
        }

        self.plugins_prepare(window, cx);
        let query = self.search.read(cx).text().trim().to_string();
        let searching = !query.is_empty();
        let found = if searching { self.found_rows(&query) } else { Vec::new() };
        self.results_shown = found.iter().map(|hit| (hit.page, hit.title, hit.group)).collect();
        self.cursor = self.cursor.min(found.len().saturating_sub(1));
        self.counts = Page::ALL.map(|page| found.iter().filter(|hit| hit.page == page).count());
        let items = if searching { Vec::new() } else { self.items(self.page, window, cx) };
        let none_found = searching && found.is_empty();
        // The head says which page this is, and while a search runs how much it found: nothing more. (What was looked for is in
        // the field, and a search that found nothing says so below, where the results would be.)
        let (title, about) = if searching {
            let about = if found.is_empty() { String::new() } else { format!("{} found", found.len()) };
            ("Search", about)
        } else {
            (self.page.title(), String::new())
        };
        // The sheet is not see-through, whatever the window is: the page is the whole of its Raised.
        let raised = Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) };

        let narrow = shape.narrow;
        let sidebar = self.sidebar(shape, window, cx);
        if shape.compact {
            // The row of pages scrolls: the one that is open is brought into view when it changes, and asked for once more in the frame after
            // the row first stands (a window that came down to this size with a late page open: the first request is spent for nothing).
            let at = Page::ALL.iter().position(|page| *page == self.page);
            let frames = self.stops.chips_frames.get();
            self.stops.chips_frames.set(frames.saturating_add(1));
            if self.stops.chips_at.get() != at || frames < 2 {
                if let Some(ix) = at {
                    self.stops.chips.scroll_to_item(ix);
                }
                self.stops.chips_at.set(at);
            }
        } else {
            self.stops.chips_frames.set(0);
        }
        // The name of the body is on what holds the scroller and not on the scroller: a probe is a child that fills its parent, and
        // inside a scroller it made every page 36 points taller than the window (the padding above and below) in a scripted run.
        let body = div()
            .id("settings-body")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(controls::XL))
            .pt(px(controls::MD))
            .pb(px(controls::XL))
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
            });

        if let Some(at) = self.flash_at.take() {
            self.scroll.scroll_to_top_of_item(at);
            if let Some(flash) = &self.flash {
                flash.scrolled.set(flash.scrolled.get() + 1);
                // The next frame scrolls once more, now that the window knows where the page stands.
                if flash.scrolled.get() < SCROLLS {
                    cx.notify();
                }
            }
        }

        // Tab walks the controls of the settings, round from the last to the first, and never the ones of the window behind.
        div()
            .id("settings")
            .focus_trap("settings-trap", &self.focus)
            .key_context("Settings")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(shape.top))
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
            // The top strip moves or zooms the window instead of closing the sheet.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(28.0))
                    .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        crate::workspace::drag_window(event, window, cx);
                    }),
            )
            .child(widgets::arrive(
                widgets::card(theme)
                    .rounded(px(controls::RADIUS_BIG))
                    .flex_row()
                    .when(narrow, |card| card.flex_col())
                    .w(px(WIDTH))
                    .max_w(gpui_kit::relative(0.94))
                    .h(px(shape.card))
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
                            .when(!narrow, |column| column.h_full().rounded_r(px(controls::RADIUS_BIG)))
                            .when(narrow, |column| column.rounded_b(px(controls::RADIUS_BIG)))
                            .flex()
                            .flex_col()
                            .bg(raised)
                            .child(
                                div()
                                    .h(px(shape.head))
                                    .flex_none()
                                    .pl(px(controls::XL + controls::MD))
                                    .pr(px(controls::MD))
                                    .flex()
                                    .items_center()
                                    .gap(px(controls::SM))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .gap(px(controls::SM))
                                            .child(
                                                div()
                                                    .flex_none()
                                                    .text_size(px(18.0))
                                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                                    .text_color(theme.text)
                                                    .child(title),
                                            )
                                            .when(!about.is_empty(), |head| {
                                                head.child(
                                                    div()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .text_size(px(12.5))
                                                        .text_color(theme.text_dim)
                                                        .child(SharedString::from(about)),
                                                )
                                            }),
                                    )
                                    .child(named(
                                        controls::icon_button("settings-close", assets::CLOSE, theme)
                                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::Close))),
                                        || "settings-close".to_string(),
                                    )),
                            )
                            .child(named(widgets::scrolling(body, &self.scroll), || "settings-body".to_string()))
                            .when_some(self.problem.clone(), |column, problem| {
                                // What went wrong takes the red of a refused field, as a strip at the foot of the page.
                                column.child(
                                    div()
                                        .flex_none()
                                        .mx(px(controls::XL))
                                        .mb(px(controls::MD))
                                        .px(px(controls::MD))
                                        .py(px(controls::SM))
                                        .max_h(px(90.0))
                                        .overflow_hidden()
                                        .rounded(px(controls::RADIUS_CARD))
                                        .bg(design::refused(&theme))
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

/// What the scan of the folders named in the settings found, in a line: a few names, and how many more. `None` when no folder is
/// named, and `Looking...` while the scan has not answered. The scan finds git repositories only: a folder that was opened is a
/// project too, but it is not found by looking, and so the line never says what a project is.
fn roots_found_line(found: Option<&[std::path::PathBuf]>, any_named: bool) -> Option<String> {
    match (found, any_named) {
        (_, false) => None,
        (None, true) => Some("Looking\u{2026}".to_string()),
        (Some([]), true) => Some("No git repository found in these folders".to_string()),
        (Some(found), true) => {
            let names: Vec<String> = found.iter().take(8).map(|project| projects::name_of(project)).collect();
            let more = found.len().saturating_sub(names.len());
            let mut text = format!("Found {}: {}", found.len(), names.join(", "));
            if more > 0 {
                text.push_str(&format!(" and {more} more"));
            }
            Some(text)
        }
    }
}

/// Whether pressing Escape in Settings should first release keyboard focus from a value field (`history_file` or `fallback`)
/// while keeping its text, before a second Escape closes the Settings window.
fn escape_defocuses_field(in_history: bool, in_fallback: bool) -> bool {
    in_history || in_fallback
}

#[cfg(test)]
mod tests;
