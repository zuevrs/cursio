//! The browser: the page that an agent drives with `cursio browser`, shown live in a pane of the Browser kind (`pane.rs`: a tab like the
//! Terminal's, or a pane beside a Thread), and driven by the person's own mouse and keyboard too. It is one browser: what the person
//! does goes to the page the agent works on, through the host's view stream (`browser::stream`): the page comes in as pictures
//! (Chromium's screencast), the mouse and the keys go back as the browser's own input events, scaled from the pane to the page.
//! There is no web view in the window, and nothing of a page runs in Cursio's process. The window has no card of its own for it: a page
//! that an agent opens, or a link of a Thread, makes a tab or a pane (`browser_look`, `browser_open_from_chat`).

use super::*;
use crate::browser::stream::{self, Header, Link, Ring, Strike, TabInfo, Typing};
use crate::browser::{self, Cmd};
use crate::chat_ui::{ElementShot, PickedElement};
use crate::config::BrowserPanel;
use crate::controls::{FieldState, Phase, Room, StateBlock, Way, Why, state_block};
use crate::design::{self, Lit, Surface as _, Tone};
use futures::StreamExt as _;
use super::menus::{LineDo, MenuLine};
use gpui_kit::{ImageSource, MouseUpEvent, ObjectFit, RenderImage, ScrollDelta, ScrollEvent, StyledImage as _, img};
use std::collections::VecDeque;
use std::sync::{Mutex, mpsc};
use std::time::SystemTime;
use crate::design::{Form, Shaped};

mod annotating;
mod area;
mod loading_bar;
mod native_pane;
// The width a page is laid out at (a phone's, a tablet's, one typed): the lines of the `...` and the card that takes a number.
mod page_width;
mod pane;
// Where a comment goes that is said while the Browser has the keyboard: the Thread that a pick of its page went, or is going, to.
mod pick_note;
mod start;
mod tab_chip;
pub(super) use pick_note::Note;
#[cfg(test)]
mod pc_keys_tests;
// What the address at rest keeps of the address, and which stretch of it is the host.
#[cfg(test)]
mod address_inks_tests;
#[cfg(all(test, feature = "offscreen"))]
mod element_tests;
#[cfg(all(test, feature = "offscreen"))]
mod navigation_tests;
#[cfg(all(test, feature = "offscreen"))]
mod field_scheme_tests;
#[cfg(all(test, feature = "offscreen"))]
mod keys_tests;
#[cfg(all(test, feature = "offscreen"))]
mod outside_tests;
#[cfg(all(test, feature = "offscreen"))]
mod chooser_tests;
#[cfg(all(test, feature = "offscreen"))]
mod no_browser_tests;
#[cfg(all(test, feature = "offscreen"))]
mod annotating_tests;
#[cfg(all(test, feature = "offscreen"))]
mod native_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_tests;
#[cfg(all(test, feature = "offscreen"))]
mod seat_tests;
// The head of a Browser pane as the head of a Thread (b2357).
#[cfg(all(test, feature = "offscreen"))]
mod head_like_thread_tests;
// The drawer of the list that hides keeps its flat fill only while a native page is drawn over the window (his A1085g).
#[cfg(all(test, feature = "offscreen"))]
mod drawer_fill_tests;
// The address of a Browser head stands still, and the one `...` has the page's lines and the pane's.
#[cfg(all(test, feature = "offscreen"))]
mod head_steady_tests;
// The three arrows of a Browser head fade in and out over 120 ms, and nothing else of the head moves.
#[cfg(all(test, feature = "offscreen"))]
mod head_fade_tests;
// What the picker's button, its line of the `...` and the foot say in each state.
#[cfg(all(test, feature = "offscreen"))]
mod annotate_states_tests;
// What is said about an element that was picked in the page: the words are a comment for the draft that holds the chip.
#[cfg(all(test, feature = "offscreen"))]
mod annotate_spoken_tests;
// The same for what Inspect and Area hand over: while it is on its way, after it came, and when the talk is cut short.
#[cfg(all(test, feature = "offscreen"))]
mod pick_note_tests;
#[cfg(all(test, feature = "offscreen"))]
mod note_reload_tests;
// A part of the agent's picture, and an element cut from it, are of the page that the picture was taken of while the address of the page is ahead of it.
#[cfg(all(test, feature = "offscreen"))]
mod area_source_tests;
#[cfg(all(test, feature = "offscreen"))]
mod unreachable_tests;
#[cfg(all(test, feature = "offscreen"))]
mod native_keyboard_tests;
#[cfg(all(test, feature = "offscreen"))]
mod web_link_tests;
// The line along the foot of the address while a page loads.
#[cfg(all(test, feature = "offscreen"))]
mod loading_bar_tests;
// `Ask agent` on the page that did not load.
#[cfg(all(test, feature = "offscreen"))]
mod failure_ask_tests;
// A page of a Computer's port that did not open because its forward was refused a login offers the sign-in for that forward alone, in the page's place and in the strip of ports.
#[cfg(all(test, feature = "offscreen"))]
mod refused_forward_tests;
// The address of the page in each text that the Browser makes for an agent: told without what only the person should hold.
#[cfg(all(test, feature = "offscreen"))]
mod handoff_address_tests;
// Shift with the reload key: the page again from the server.
#[cfg(all(test, feature = "offscreen"))]
mod hard_reload_tests;
// A line of the foot is information or a refusal as whoever says it says, in any language (b3813).
#[cfg(all(test, feature = "offscreen"))]
mod notice_kind_tests;
// The globe at the head's left is drawn at rest only where the window names its tabs, with a strip of tabs of the pane's own or without one.
#[cfg(all(test, feature = "offscreen"))]
mod tile_tests;
// The place of the page is the pane's own ground where no page is drawn, and the system's view is told it.
#[cfg(all(test, feature = "offscreen"))]
mod empty_page_tests;
// The chips of the strip of tabs inside the pane are the app's own tab.
#[cfg(all(test, feature = "offscreen"))]
mod tab_chip_tests;
// A sheet of the shell is over the window's own layer, which is drawn after the tree once the window has the person's pages.
#[cfg(all(test, feature = "offscreen"))]
mod sheet_over_pages_tests;
// A float is drawn with the window's own layer, over the person's pages, once the window has them.
#[cfg(all(test, feature = "offscreen"))]
mod float_over_pages_tests;
// A page that an agent opened before the pane was made is what the pane shows at its first draw, and the chip of the agent's browser says when the agent is at work in it.
#[cfg(all(test, feature = "offscreen"))]
mod agent_first_tests;
// What a screen reader is told of the page's place, and the gates of the native page: read from the code that says them, which is in this folder.
#[cfg(test)]
mod native_access_tests;
#[cfg(test)]
mod native_gates_tests;
// The words of the field for a line that is no page and no search: each reason the command line gives is said in the window's own words, and no other is changed.
#[cfg(test)]
mod typed_refusal_tests;
// The start page of an empty Browser: its servers, its recent pages, who they belong to, and what a press and a key do there.
#[cfg(all(test, feature = "offscreen"))]
mod start_tests;
// A note of a part of the agent's picture tells the window that the picture is of, and the width narrowed to only where the picture has it.
#[cfg(all(test, feature = "offscreen"))]
mod width_note_tests;
use area::Pick;
pub(in crate::workspace) use native_pane::PageDo;
pub(super) use pane::{BrowserSeat, NAME as BROWSER_NAME};

/// How good the pictures are (JPEG quality): a page is read at this, and a frame is a few tens of kilobytes.
const QUALITY: u8 = 82;
const TABS_HEIGHT: f32 = 26.0;
const STATUS_HEIGHT: f32 = 24.0;
/// How often a pointer that moves over the page, with no button down, is told to it.
const MOVE_EVERY: Duration = Duration::from_millis(16);
/// How long the size of the pane rests before the page's window is made that size.
const RESIZE_AFTER: Duration = Duration::from_millis(250);
/// How often the window looks whether an agent has opened a page.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long what the browser refused is said in the foot of the pane.
const SAID_FOR: Duration = Duration::from_secs(6);
/// How many addresses whose card about a passkey was dismissed are remembered.
const PASSKEY_DISMISSED: usize = 32;
/// How long after its last action an agent is taken to be driving.
const DRIVING_FOR: Duration = Duration::from_secs(4);
/// How long the ring where the agent clicked takes to fade, and how long it stays where nothing fades.
const RING_FADES: Duration = Duration::from_millis(2600);
const RING_STAYS: Duration = Duration::from_secs(10);
/// A line of what the agent did fades to this much, over `LINE_FADES`.
const LINE_LEAST: f32 = 0.35;
const LINE_FADES: Duration = Duration::from_secs(30);
/// What a line of a mouse wheel is worth in the page's pixels.
const WHEEL_LINE: f32 = 40.0;

/// What "No browser to show" says under its sentence, in view: which browsers work. The two buttons under it say what to do, and the pane looks again
/// by itself (`looks_again`), so there is no button to try again.
const NO_BROWSER_LINE: &str = tr_const!("Works with Chrome, Chromium, Brave and Edge");

/// The same for one that `CURSIO_BROWSER` names: the variable is the person's, so the line says where to change it.
const NO_BROWSER_VARIABLE: &str = tr_const!("CURSIO_BROWSER names it: change that, or choose another browser here");

/// Whether a card that says there is no browser is to look for one again: it is when the browser stands another way than it showed, which is
/// the person's doing (a browser installed, chosen or taken out) or none's. A card that has a browser, or is looking, is left to its own state.
fn looks_again(conn: &Conn, now: &browser::Standing) -> bool {
    matches!(conn, Conn::NoBrowser(shown) if shown != now)
}

/// What the browser says when its process ended or closed its connection: it is the line under "The browser stopped".
const BROWSER_STOPPED: &str = tr_const!("The browser process ended or closed its connection");

/// What the back and forward buttons of a mouse ask of the browser (the toolbar's arrows ask the same), and nothing for any other button.
fn navigation_cmd(button: MouseButton) -> Option<Cmd> {
    match button {
        MouseButton::Navigate(gpui_kit::NavigationDirection::Back) => Some(Cmd::Back),
        MouseButton::Navigate(gpui_kit::NavigationDirection::Forward) => Some(Cmd::Forward),
        _ => None,
    }
}

/// What a key with the system's secondary modifier held (Command on a Mac, Control on a PC; `keymap::windows::secondary`) is to the browser while its page or its address
/// has the keyboard: the window's own keys that the page is not given, and the ones that a text field has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PageKey {
    /// The keyboard goes back to the pane before the Browser's, the Thread or the terminal that it stands beside (`⌘.`, `Ctrl+.`; `browser_hands_back`).
    ToTerminal,
    /// The keyboard goes to the address (`⌘L`, `Ctrl+L`).
    Address,
    Reload,
    /// Reload with Shift held (`⌘⇧R`, `Ctrl+Shift+R`): the page again from the server, with nothing of it taken from the cache.
    HardReload,
    /// The page goes back or forward (`⌘[` and `⌘]` on a Mac; on a PC these are Alt with the arrows, which are the panes' moves and are asked there, `history_of`).
    Back,
    Forward,
    Paste,
    Copy,
    Cut,
    /// What a text field has: select all, undo, redo, the arrows and the backspace. The page does it with the key as it came.
    Edit,
}

/// What `key` with `held` is to the browser, for a window of a PC (`pc`) or not: none when the secondary modifier is not held, or when the key is none of the above. `layout` is
/// the keyboard in use, which says where a sign is (the full stop on a Russian keyboard arrives as `ю`; `windows::arrives_as`).
pub(super) fn page_key(pc: bool, layout: Option<&crate::keymap::layout::Layout>, key: &str, held: &gpui_kit::Modifiers) -> Option<PageKey> {
    if !crate::keymap::windows::secondary_as(pc, held) {
        return None;
    }
    if crate::keymap::windows::arrives_as(pc, layout, ".", key, held) {
        return Some(PageKey::ToTerminal);
    }
    Some(match key {
        "l" => PageKey::Address,
        "r" if held.shift => PageKey::HardReload,
        "r" => PageKey::Reload,
        "[" if !pc => PageKey::Back,
        "]" if !pc => PageKey::Forward,
        "v" => PageKey::Paste,
        "c" => PageKey::Copy,
        "x" => PageKey::Cut,
        "a" | "z" | "left" | "right" | "up" | "down" | "backspace" => PageKey::Edit,
        // Redo is Control-Y where a PC's text fields have it; a Mac's is Shift-Command-Z, which is `z` above.
        "y" if pc => PageKey::Edit,
        _ => return None,
    })
}

/// A move between the panes, as the keymap has it: to the next or the previous pane (`⌘]` and `⌘[` on a Mac), or to the pane at the right or at the left (Alt with an arrow on
/// a PC).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaneStep {
    Next,
    Previous,
    Right,
    Left,
}

/// Which way the page walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum History {
    Back,
    Forward,
}

impl History {
    pub(super) fn cmd(self) -> Cmd {
        match self {
            History::Back => Cmd::Back,
            History::Forward => Cmd::Forward,
        }
    }
}

/// The step of the page that a move between panes is, while the page or the address of the browser has the keyboard: the keys of a browser's history are the ones that the window
/// binds for it. On a Mac they are the next and the previous pane (`⌘]` and `⌘[`: the same chords as a browser's), and on a PC Alt with the right and the left arrow, as every
/// browser on Windows has them; the other moves are the panes' as they are, so a PC's next pane (`Ctrl+Shift+]`) is not a page's Forward.
pub(super) fn history_of(pc: bool, step: PaneStep) -> Option<History> {
    match (pc, step) {
        (false, PaneStep::Next) | (true, PaneStep::Right) => Some(History::Forward),
        (false, PaneStep::Previous) | (true, PaneStep::Left) => Some(History::Back),
        _ => None,
    }
}

/// How the window stands with the browser.
enum Conn {
    /// Nothing is shown: no pane of the Browser is in a tab that is in front (`browser_wanted`).
    Off,
    /// The browser is being looked for, started or reached (`Browser::starting` is the task that does it).
    Starting,
    /// It is not running: a page can be opened from a pane of the Browser (which starts it), and so can an agent.
    Idle,
    /// It was running and stopped or lost its connection while a pane of the Browser was in front.
    Disconnected,
    /// There is none to run on this computer: how the browser stands says why (none found, the one chosen is not there, not on this system yet).
    NoBrowser(browser::Standing),
    Live(Live),
    /// It could not be reached, or what it said was not understood.
    Failed(String),
}

/// A view that is open: the browser's pictures come in, what the person does goes out.
struct Live {
    link: Arc<Link>,
    /// What is to be sent, in order, by a thread of its own: the window never waits on a socket.
    out: mpsc::Sender<Cmd>,
    /// What the reader thread has decoded and not yet handed to the window, so queued frames can be dropped on close.
    queued: Arc<Mutex<VecDeque<Event>>>,
    _reading: Task<()>,
}

impl Live {
    fn send(&self, cmd: Cmd) {
        let _ = self.out.send(cmd);
    }
}

impl Drop for Live {
    /// Letting go ends the view at the browser, which stops its pictures; it does not wait for a socket that is stuck.
    fn drop(&mut self) {
        let link = self.link.clone();
        std::thread::spawn(move || link.close());
    }
}

/// A picture of the page, decoded, and what it is a picture of.
struct Picture<I = Arc<RenderImage>> {
    image: I,
    seq: u64,
    /// Its size in pixels.
    w: u32,
    h: u32,
    /// The size of the page's window in CSS pixels, which the picture shows whole: what a point of the picture is mapped to.
    vw: u32,
    vh: u32,
}

/// What comes from the thread that reads the browser.
enum Event<I = Arc<RenderImage>> {
    Frame { picture: Picture<I>, tab: usize, url: String, title: String, loading: bool },
    Header(Header),
    Gone(String),
}

/// Empties `queue`, returning the decoded images of any queued `Event::Frame` so the window can release them with `cx.drop_image`.
fn drain_queued_images<I>(queue: &mut VecDeque<Event<I>>) -> Vec<I> {
    queue
        .drain(..)
        .filter_map(|event| match event {
            Event::Frame { picture, .. } => Some(picture.image),
            _ => None,
        })
        .collect()
}

/// Whether a picture that says it is of a page window of `shown` is of the one that the browser was last asked for (`asked`, which is zero until a
/// view was opened). The browser aims at the size it is asked for within the least and the most (`stream::aim_size`) and says that of every picture, so
/// the two are compared through the same limits.
fn picture_is_of_what_was_asked(shown: (u32, u32), asked: (u32, u32)) -> bool {
    asked.0 == 0 || asked.1 == 0 || shown == stream::aim_size(asked)
}

/// The size of the page's window that a view is opened with while the panel has no place to measure yet (a pane that was only just made).
const MADE_UP_VIEWPORT: (u32, u32) = (900, 640);

/// The size a view is opened with for a panel whose place is `area` (width and height), and whether it was made up: a panel with no place has no size to ask for,
/// so the view is opened at `MADE_UP_VIEWPORT` and the panel's own is asked for as soon as it has one (`browser_size`).
fn first_viewport(area: (f32, f32)) -> ((u32, u32), bool) {
    if area.0 < 50.0 || area.1 < 50.0 { (MADE_UP_VIEWPORT, true) } else { (stream::viewport_for(area), false) }
}

/// How an address came to the Browser: typed in the bar (or taken from the rows under it), which opens it in the tab in front, or as a link from elsewhere (a Thread, a port chip, a menu), which never
/// replaces the page that the person has in front (`native_open_link`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum By {
    Typing,
    Link,
}

/// Where the page is and what it is called.
#[derive(Clone, Default)]
struct At {
    tab: usize,
    url: String,
    title: String,
    loading: bool,
}

/// What the agent is doing, as the browser last said, and when it was said.
#[derive(Default)]
struct AgentSeen {
    busy: bool,
    lines: Vec<(String, Instant)>,
    ring: Option<(Ring, Instant)>,
    taken_over: bool,
}

/// What the browser keeps: one for the window, whatever number of panes show it (`pane.rs`).
pub(super) struct Browser {
    /// Where the keyboard is while the page has it.
    pub(super) focus: FocusHandle,
    /// The place an address is typed in, made the first time it is wanted.
    field: Option<Entity<Field>>,
    conn: Conn,
    starting: Option<Task<()>>,
    picture: Option<Picture>,
    /// The page that the picture on show was taken of, as the browser said it with that picture: its tab, address and title. The state of the page (`at`) runs ahead of its picture when a page is
    /// navigated to, gone back to or brought to the front, so the two are one page only while no first picture is waited for (`area::source`).
    shown_at: Option<At>,
    tabs: Vec<TabInfo>,
    at: At,
    agent: AgentSeen,
    /// What the browser refused or could not do, or what it was asked to do and did, for a few seconds.
    said: Option<(String, Instant)>,
    /// What `said` is: information or a refusal, as whoever said it knows (`browser_say`). The foot is drawn by this and never by reading the words, which are in the window's language.
    said_kind: Notice,
    /// Where the picture's place was drawn in the last frame: left, top, width, height, in the window's points.
    area: Rc<Cell<(f32, f32, f32, f32)>>,
    /// Whether the page had the keyboard in the last frame (for the scripted runs).
    keys: Cell<bool>,
    /// The mouse buttons the page was given as pressed (the browser's bits: left 1, right 2, middle 4); a drag that leaves the
    /// panel goes on, and is let go of where the pointer comes back or the button is seen to be up.
    held: i64,
    last_point: (f64, f64),
    moved_at: Option<Instant>,
    /// The size of the page's window that the browser was last asked for, and the one the panel's size comes to.
    asked: (u32, u32),
    wanted: (u32, u32),
    /// The width that the agent's pictures are laid out at (the person's own pages keep theirs for each tab), and the card that takes one that is typed (`page_width.rs`).
    width: crate::browser::native::width::PageWidth,
    sizing: page_width::Sizing,
    /// Whether `asked` is a size that was made up because the panel had no place yet (`first_viewport`): a picture of it is not of the page's window that the panel will have, and is put away
    /// when the panel's own size is asked for (`browser_put_away_made_up`).
    made_up: bool,
    resizing: Option<Task<()>>,
    /// An address that was typed while the browser was not running: it is opened as soon as it is.
    pending: Option<String>,
    /// When an agent last opened a page, as the last look saw it.
    seen_open: Option<SystemTime>,
    /// Whether the browser has been used or shown in this window (until then its tab in the switch stays out of the way).
    pub(super) used: bool,
    /// Whether the next click on `browser-page` inspects the DOM element under the cursor for the active agent.
    pub(super) inspect_mode: bool,
    /// The bounding box and selector of the DOM element currently under the cursor while `inspect_mode` is active.
    pub(super) inspect_hover: Option<stream::InspectBox>,
    /// The Area button: whether the next drag over `browser-page` picks a part of the picture for the active agent, and the
    /// rectangle while it is dragged.
    pick: Pick,
    /// The Annotate button: whether the viewer is a picker of elements, the outline under the pointer, and the numbered outlines of what was picked.
    annotate: annotating::Annotating,
    /// What was handed to a Thread of what the page showed, and what is on its way: where a comment said with the keyboard in the Browser goes (`pick_note.rs`).
    handing: pick_note::Handing,
    /// The cursor shape reported by the page under the pointer (`"default"`, `"pointer"`, `"text"`, ...).
    cursor: String,
    /// The agent page's recent request, console and runtime errors (bounded to the last 20).
    pub(super) errors: Vec<String>,
    deliver_tx: Option<futures::channel::mpsc::UnboundedSender<(Handed, String)>>,
    _deliver_task: Option<Task<()>>,
    watch: Option<Task<()>>,
    /// Redraws for what changes with time alone: the fade of what the agent did, the end of its driving.
    clock: Option<Task<()>>,
    /// Redraws once what was said in the foot of the panel has outlived `SAID_FOR`, separate from `clock` so a notice does not
    /// cancel the 40-second fade of what the agent did.
    said_clock: Option<Task<()>>,
    /// The address of a page that the browser says asks for a passkey or a security key (the card is drawn while that page is the one shown), and
    /// the addresses whose card was dismissed (the last `PASSKEY_DISMISSED`).
    passkey: Option<String>,
    passkey_dismissed: Vec<String>,
    /// Whether the system's picker is open for a file chooser of the page: one at a time.
    picking: bool,
    /// The person's own pages as the system's web view draws them (`browser_view = "native"`), made when a pane of the Browser is first drawn; none where the pages are pictures.
    native: Option<native_pane::Native>,
    /// What the file said about `browser_view` when it was last looked at, and whether that comes to native pages on this system (`native_pane::native_follow`).
    native_seen: Option<(Option<crate::config::BrowserView>, bool)>,
    /// A native page was tried and could not be made: the pane keeps the pictures for the rest of the window's life.
    native_failed: bool,
    /// An agent opened a page while no pane had made the person's own pages yet: the draw that makes them begins on the agent's browser (`native_begin`) and takes this.
    agent_first: bool,
    /// The row of the chips of the agent's browser's tabs, where it is scrolled to.
    chips: tab_chip::Row,
    /// What the start page of an empty Browser keeps: the pages that were opened lately and the keyboard's rows (`start.rs`).
    start: start::Start,
}

impl Browser {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Browser {
        Browser {
            focus: cx.focus_handle(),
            field: None,
            conn: Conn::Off,
            starting: None,
            picture: None,
            shown_at: None,
            tabs: Vec::new(),
            at: At::default(),
            agent: AgentSeen::default(),
            said: None,
            said_kind: Notice::Trouble,
            area: Rc::default(),
            keys: Cell::new(false),
            held: 0,
            last_point: (0.0, 0.0),
            moved_at: None,
            asked: (0, 0),
            wanted: (0, 0),
            width: crate::browser::native::width::PageWidth::default(),
            sizing: page_width::Sizing::default(),
            made_up: false,
            resizing: None,
            pending: None,
            seen_open: None,
            used: false,
            inspect_mode: false,
            inspect_hover: None,
            pick: Pick::Off,
            annotate: annotating::Annotating::default(),
            handing: pick_note::Handing::default(),
            cursor: "default".to_string(),
            errors: Vec::new(),
            deliver_tx: None,
            _deliver_task: None,
            watch: None,
            clock: None,
            said_clock: None,
            passkey: None,
            passkey_dismissed: Vec::new(),
            picking: false,
            native: None,
            native_seen: None,
            native_failed: false,
            agent_first: false,
            chips: tab_chip::Row::default(),
            start: start::Start::default(),
        }
    }
}

/// An address as the bar of the panel shows it at rest: without its scheme, and nothing for a page that is blank.
fn shown_address(url: &str) -> String {
    let url = url.trim();
    if url.is_empty() || url == "about:blank" {
        return String::new();
    }
    let bare = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
    bare.trim_end_matches('/').to_string()
}

/// The address as the bar draws it at rest, and the byte range of its host, the one stretch drawn in the strong ink: the scheme before it and the port, path and query after it are faint, so the
/// host stands out of the rest. The scheme stays (a page on `http` does not pass for one on `https`, and the words are the ones that the field holds once it is typed in); a closing `/` and a blank page
/// are dropped as `shown_address` drops them. What has no `://` in it (`about:srcdoc`) or no host (`file:///a`) is all one ink: the range is the whole line.
fn address_inks(url: &str) -> (String, std::ops::Range<usize>) {
    let url = url.trim();
    if url.is_empty() || url == "about:blank" {
        return (String::new(), 0..0);
    }
    let text = url.trim_end_matches('/');
    let all = (text.to_string(), 0..text.len());
    let Some((scheme, rest)) = text.split_once("://") else { return all };
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    // What stands before an `@` of the authority is no part of who the page is, so it stays faint; what stands after the last `:` is the port when it is made of digits.
    let user = authority.rfind('@').map_or(0, |at| at + 1);
    let named = &authority[user..];
    let host = match named.rfind(':') {
        Some(colon) if !named[colon..].contains(']') && named[colon + 1..].bytes().all(|byte| byte.is_ascii_digit()) => colon,
        _ => named.len(),
    };
    if host == 0 {
        return all;
    }
    let start = scheme.len() + "://".len() + user;
    (text.to_string(), start..start + host)
}

/// The address at rest in its inks (`address_inks`): the line is drawn in the faint ink and the host is lit over it in the full ink of the bar's text. It is this way round because a highlight is laid
/// over the ink of the text it is on: a faint ink, which is not opaque, laid over a strong one would leave it as it was, and the scheme and the path would not show as quiet.
fn address_text(text: &str, host: std::ops::Range<usize>, theme: &Theme) -> gpui_kit::AnyElement {
    let lit = gpui_kit::HighlightStyle { color: Some(Hsla { a: 1.0, ..theme.text }), ..Default::default() };
    let runs = if host.is_empty() { Vec::new() } else { vec![(host, lit)] };
    gpui_kit::StyledText::new(SharedString::from(text.to_string())).with_highlights(runs).into_any_element()
}

/// The page that the block shows, as an address that may be handed to the person's own browser (`Open this page in your browser`): an `http` or `https`
/// address with a host, with no blank, no control character and no `user@` in it, and nothing else. A `file:`, `javascript:`, `data:`, `chrome:` or `about:`
/// page is never handed to the system from here, and neither is one that dresses a host up as another (`https://example.com@elsewhere/`).
fn external_page(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let clean = !url.chars().any(|ch| ch.is_whitespace() || ch.is_control()) && !authority.contains('@');
    (clean && !authority.is_empty() && !authority.starts_with(':')).then(|| url.to_string())
}

/// What a chip of a tab says: the page's title, or where it is when it has none.
fn tab_label(tab: &TabInfo) -> String {
    let title = tab.title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let place = shown_address(&tab.url);
    if place.is_empty() { tr!("New tab").to_string() } else { place }
}

/// Whether the strip of tabs is drawn under the head: where there is more than one tab to choose among, or the chip that goes to the agent's browser. One tab is the page that the head's
/// address already names, so a strip of it would say it twice, with a `×` that closes the page; and the plus that opens another stands in the head's right group instead (his A1020,
/// «в скрытом режиме достаточно адресную строку показывать»).
pub(super) fn strip_wanted(tabs: usize, agent_chip: bool) -> bool {
    tabs > 1 || agent_chip
}

/// How plain what the agent did is drawn when it was `age` ago: fully at first, then fading to `LINE_LEAST`.
fn line_opacity(age: Duration) -> f32 {
    (1.0 - age.as_secs_f32() / LINE_FADES.as_secs_f32()).clamp(LINE_LEAST, 1.0)
}

/// A port of a remote computer that can be opened in the Browser through an SSH local port forward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RemoteBrowserPort {
    pub remote: u16,
    pub local: Option<u16>,
    pub state: Option<crate::forward::State>,
    pub label: Option<String>,
}

/// Gathers the remote ports available for 1-click `Open in the Browser`: listening ports in the remote panes,
/// configured port forwards for `machine`, and active on-demand forwards.
pub(super) fn collect_remote_browser_ports(
    machine: &str,
    listening_ports: &[u16],
    forwards: &[crate::config::ForwardConfig],
) -> Vec<RemoteBrowserPort> {
    let active = crate::forward::active_for_machine(machine);
    let mut remote_ports: Vec<u16> = listening_ports.iter().copied().filter(|&port| port != 0).collect();
    for forward in forwards.iter().filter(|forward| forward.machine.trim().eq_ignore_ascii_case(machine.trim())) {
        if forward.remote != 0 && !remote_ports.contains(&forward.remote) {
            remote_ports.push(forward.remote);
        }
    }
    for (_, remote, _) in &active {
        if *remote != 0 && !remote_ports.contains(remote) {
            remote_ports.push(*remote);
        }
    }
    remote_ports.sort_unstable();
    remote_ports.dedup();
    remote_ports
        .into_iter()
        .map(|remote| {
            let active_entry = active.iter().find(|(_, r, _)| *r == remote);
            let cfg_entry = forwards
                .iter()
                .find(|forward| forward.on && forward.machine.trim().eq_ignore_ascii_case(machine.trim()) && forward.remote == remote)
                .or_else(|| {
                    forwards
                        .iter()
                        .find(|forward| forward.machine.trim().eq_ignore_ascii_case(machine.trim()) && forward.remote == remote)
                });
            let local = active_entry
                .map(|(local, _, _)| *local)
                .or_else(|| cfg_entry.map(|forward| forward.local));
            let state = active_entry
                .map(|(_, _, state)| state.clone())
                .or_else(|| local.and_then(|local| crate::forward::state(machine, local)));
            let label = cfg_entry.and_then(|forward| forward.label.clone()).filter(|label| !label.trim().is_empty());
            RemoteBrowserPort { remote, local, state, label }
        })
        .collect()
}

/// Resolves an address typed or clicked for the Browser: on a remote computer, loopback and bare port URLs
/// ensure an SSH `-L` forward is running and route to `http://127.0.0.1:local_port/...`. What is typed that is no address is searched for on
/// `engine`, the one that `browser_search` names.
pub(super) fn resolve_browser_address_in(
    machine: Option<&crate::config::MachineConfig>,
    forwards: &[crate::config::ForwardConfig],
    engine: crate::config::SearchEngine,
    typed: &str,
) -> Result<String, String> {
    let routed = crate::forward::route_browser_url(machine, forwards, typed)?;
    stream::typed_address_with(&routed, engine)
}

/// What the window says of a line that was typed and is no page and no search: the reasons of `stream::typed_address_with` are worded for a command line (which calls this window's pane
/// the panel, and says that `file` and `data` pages open, as they do there), and here they are plain sentences of the Browser. A reason that is none of those (a forward that did not
/// come up) is said as it came.
pub(super) fn typed_refusal_words(said: &str) -> String {
    if said == stream::NO_ADDRESS {
        return tr!("Type an address or words to search for").to_string();
    }
    if said == stream::FILES_REFUSED {
        return tr!("Files of this computer are not opened in the Browser: serve the folder (python3 -m http.server) and open that").to_string();
    }
    if said == stream::SCRIPT_REFUSED {
        return tr!("Only web pages (http and https) are opened in the Browser").to_string();
    }
    if said == stream::search_too_long() {
        return tr_f!("That is too long to search for: {letters} letters at most", letters = stream::SEARCH_LETTERS);
    }
    match browser::refused_scheme(said) {
        Some(scheme) => tr_f!("The Browser opens only web pages (http and https), not {scheme} links", scheme = scheme),
        None => said.to_string(),
    }
}

/// The same with the engine that nothing names, which is what a test of the address reads.
#[cfg(test)]
pub(super) fn resolve_browser_address(
    machine: Option<&crate::config::MachineConfig>,
    forwards: &[crate::config::ForwardConfig],
    typed: &str,
) -> Result<String, String> {
    resolve_browser_address_in(machine, forwards, crate::config::SearchEngine::default(), typed)
}

#[cfg(test)]
#[cfg(unix)]
pub(super) fn resolve_browser_address_with(
    program: &str,
    unit: Duration,
    machine: Option<&crate::config::MachineConfig>,
    forwards: &[crate::config::ForwardConfig],
    typed: &str,
) -> Result<String, String> {
    let routed = crate::forward::route_browser_url_with(program, unit, machine, forwards, typed)?;
    stream::typed_address(&routed)
}

/// The browser's bit of a mouse button, and its name.
fn button_of(button: MouseButton) -> Option<(i64, &'static str)> {
    match button {
        MouseButton::Left => Some((1, "left")),
        MouseButton::Right => Some((2, "right")),
        MouseButton::Middle => Some((4, "middle")),
        _ => None,
    }
}

/// How the panel got to the browser, found out away from the window.
enum Reached {
    Live(Link, crate::os_socket::Stream),
    Idle,
    NoBrowser(browser::Standing),
    Failed(String),
}

/// Finds the browser of the agents and opens a view of it. A browser that is not running is started only when `start` says so
/// (a page was asked for from the panel): looking at the panel does not start one.
fn reach(start: bool, viewport: (u32, u32)) -> Reached {
    let profile = browser::DEFAULT_PROFILE;
    if !browser::running(profile) {
        let standing = browser::standing();
        if standing.program().is_none() {
            return Reached::NoBrowser(standing);
        }
        if !start {
            return Reached::Idle;
        }
        if let Err(error) = browser::start(profile) {
            return Reached::Failed(error);
        }
    }
    match stream::connect(profile, None, viewport, QUALITY) {
        Ok((_, link, stream)) => Reached::Live(link, stream),
        Err(error) => Reached::Failed(error),
    }
}

/// Formats the agent page's recent request, console and runtime errors into a message suitable for an agent.
#[inline(never)]
pub(super) fn format_console_errors_for_agent(url: &str, title: &str, errors: &[String]) -> Option<String> {
    if errors.is_empty() {
        return None;
    }
    let start = errors.len().saturating_sub(browser::viewer::MAX_ERRORS);
    let kept = &errors[start..];
    let count = kept.len();
    let noun = if count == 1 { "1 error" } else { &format!("{count} errors") };
    // Even the page title can be the full URL when a document fails to load.
    let url = if kept.iter().any(|line| browser::viewer::is_request_error(line)) {
        browser::viewer::diagnostic_url(url).unwrap_or_default()
    } else {
        browser::annotate::safe_url(url)
    };
    let title = browser::viewer::diagnostic_text(title);
    let place = match (title.trim().is_empty(), url.trim().is_empty()) {
        (false, false) => format!(" on \"{}\" ({})", title.trim(), url.trim()),
        (true, false) => format!(" on {}", url.trim()),
        (false, true) => format!(" on \"{}\"", title.trim()),
        (true, true) => String::new(),
    };
    let mut out = format!("Browser console errors{place} ({noun}):\n");
    for (idx, err) in kept.iter().enumerate() {
        out.push_str(&format!("{}. {}\n", idx + 1, err.trim()));
    }
    Some(out.trim_end().to_string())
}

/// What an address that is asked for does, by how the browser stands. A page asked for in the first moments of a pane of the Browser (while
/// the browser is still being looked for) is kept and not lost.
#[derive(Debug, PartialEq, Eq)]
enum Meets {
    /// The view is open: it is sent to the page.
    Send,
    /// The browser is being reached: it is kept, and `browser_live` takes it to the page.
    Keep,
    /// Nothing runs: it is kept, and the browser is started for it.
    KeepAndStart,
    /// There is no browser to open it in.
    Nothing,
}

fn address_meets(conn: &Conn) -> Meets {
    match conn {
        Conn::Live(_) => Meets::Send,
        Conn::Starting => Meets::Keep,
        Conn::Off | Conn::Idle | Conn::Disconnected | Conn::Failed(_) => Meets::KeepAndStart,
        Conn::NoBrowser(_) => Meets::Nothing,
    }
}

/// Orders the agent panes across the workspace for `browser_deliver_to_agent`:
/// first chat agents in the active tab (starting from `focused`), then terminal agents in the active tab
/// (starting from `focused`), then chat agents in other tabs, then terminal agents in other tabs.
fn browser_target_agents(
    focused: PaneId,
    active_leaves: &[PaneId],
    agents: &[(PaneId, String, bool)],
) -> Vec<(PaneId, String)> {
    let at = active_leaves.iter().position(|id| *id == focused).unwrap_or(0);
    let rotated: Vec<PaneId> = if active_leaves.is_empty() {
        vec![focused]
    } else {
        (0..active_leaves.len())
            .map(|step| active_leaves[(at + step) % active_leaves.len()])
            .collect()
    };
    let mut order = Vec::new();
    for want_chat in [true, false] {
        for id in &rotated {
            if let Some((_, name, is_chat)) = agents.iter().find(|(aid, _, _)| aid == id)
                && *is_chat == want_chat
                && !order.iter().any(|(oid, _)| oid == id)
            {
                order.push((*id, name.clone()));
            }
        }
    }
    for want_chat in [true, false] {
        for (id, name, is_chat) in agents {
            if *is_chat == want_chat && !order.iter().any(|(oid, _)| oid == id) {
                order.push((*id, name.clone()));
            }
        }
    }
    order
}

#[cfg(test)]
fn browser_target_order(focused: PaneId, leaves: &[PaneId], agents: &[PaneId]) -> Vec<PaneId> {
    let at = leaves.iter().position(|id| *id == focused).unwrap_or(0);
    let rotated: Vec<PaneId> = if leaves.is_empty() {
        vec![focused]
    } else {
        (0..leaves.len()).map(|step| leaves[(at + step) % leaves.len()]).collect()
    };
    let mut order: Vec<PaneId> = rotated.iter().copied().filter(|id| agents.contains(id)).collect();
    for id in rotated {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    order
}

/// A line over the top of the page that says what the next click or drag there does.
fn browser_banner(id: &'static str, words: &'static str, theme: &Theme) -> gpui_kit::Stateful<gpui_kit::Div> {
    probe::named(
        div()
            .id(id)
            .absolute()
            .top(px(10.0))
            .left(px(12.0))
            .right(px(12.0))
            .px(px(12.0))
            .py(px(7.0))
            .shaped(Form::Control)
            .tone(theme, Tone::Floating)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .text_size(px(12.0))
            .text_color(theme.text)
            .child(words),
        move || id.to_string(),
    )
}

/// Whether there is a page to pick from (or one is being opened or reconnected): not `about:blank` unless a navigation is in flight.
fn page_ready_for_inspect(conn: &Conn, at: &At, pending: Option<&str>) -> bool {
    let blank = !at.loading
        && pending.is_none_or(|url| url.is_empty() || url == "about:blank")
        && (at.url.is_empty() || at.url == "about:blank");
    matches!(conn, Conn::Live(_) | Conn::Starting) && !blank
}

/// How the Inspect button stands in the address bar: ready to pick from a page, lit while picking, or waiting for a page to be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InspectState {
    Ready,
    On,
    NeedsPage,
}

fn inspect_state(conn: &Conn, at: &At, pending: Option<&str>, on: bool) -> InspectState {
    if !page_ready_for_inspect(conn, at, pending) {
        InspectState::NeedsPage
    } else if on {
        InspectState::On
    } else {
        InspectState::Ready
    }
}

/// The icon colour and tooltip lines (`(title, hint)`) for an address-bar mode button in `state`.
fn inspect_button_look(
    state: InspectState,
    default_help: (&'static str, &'static str),
    theme: &Theme,
) -> (Hsla, (&'static str, &'static str)) {
    match state {
        InspectState::On => (theme.text, default_help),
        InspectState::Ready => (theme.text_dim, default_help),
        InspectState::NeedsPage => (
            // The ink of the head's other tool that is off (`annotating::off_ink`): `text_faint` stood within a level of the ink at rest.
            annotating::off_ink(theme),
            (tr!("Open a page first"), tr!("Then Inspect picks an element for the agent")),
        ),
    }
}

/// Keeps a known non-blank address when an early frame or state arrives before the host's tab lookup or while a navigation is starting.
fn merge_frame_at(current: &At, incoming: At) -> At {
    let current_real = !current.url.is_empty() && current.url != "about:blank";
    if current_real && (incoming.url.is_empty() || (incoming.url == "about:blank" && current.loading)) {
        At {
            tab: incoming.tab,
            url: current.url.clone(),
            title: if incoming.title.is_empty() { current.title.clone() } else { incoming.title },
            loading: current.loading || incoming.loading,
        }
    } else {
        incoming
    }
}

/// What is said once an inspected element, a part of the page or the console errors are on the prompt of an agent (`browser_deliver_to_agent`
/// adds whose it is, and that it was copied). They are ADDED, and nothing is sent: the words wait on the line for the person's own, so the
/// notices begin with `Added `, the way the one name of the act (`Add to prompt`) does. A notice carries its own kind (`Notice`, b3813), so a translated one is no
/// longer drawn as a refusal; the callers ask for the words through `tr!` (b1898).
const ELEMENT_ADDED: &str = tr_const!("Added the element to the prompt");
const AREA_ADDED: &str = tr_const!("Added the area screenshot to the prompt");
/// What is said when the prompt of a Thread cannot take the element as a chip: it already has all the files that go along with a message.
/// Its words are on the clipboard, as the others' are, and the Thread says how many files are the most.
const ELEMENT_NO_ROOM: &str = tr_const!("No room for the element in the prompt");

/// Cutting out a picture may outlast the Thread that was in front, even if its pane is reused.
#[derive(Clone, PartialEq, Eq)]
struct AreaRecipient {
    pane: PaneId,
    terminal: gpui_kit::EntityId,
    chat: Option<gpui_kit::EntityId>,
    session: Option<String>,
    agent: String,
}

/// What the browser hands to an agent: words as they are (the console errors), a selected area, or an element that was picked on a
/// page, which a Thread takes as a chip (and its picture as another) and a Terminal takes as the words.
#[derive(Clone)]
enum Handed {
    Words(String),
    Element(PickedElement),
    Area { words: String, element: PickedElement, recipient: Option<AreaRecipient> },
}

impl Handed {
    /// The words as they go on the clipboard and into a Terminal.
    fn text(&self) -> String {
        match self {
            Handed::Words(text) | Handed::Area { words: text, .. } => text.clone(),
            Handed::Element(element) => element.text(),
        }
    }
}

/// The notice for the console errors that were put on the prompt of an agent: how many of them there are.
fn errors_added(count: usize) -> String {
    tr_n!(count, "Added {n} console error to the prompt", "Added {n} console errors to the prompt")
}

/// The title and the line of the tip of the Inspect button and of the Area button: what they do ends on a prompt, and sends nothing.
const INSPECT_HELP: (&str, &str) = (tr_const!("Inspect element for agent"), tr_const!("Click an element to add it to the prompt"));
const AREA_HELP: (&str, &str) =
    (tr_const!("Add part of the page to the prompt"), tr_const!("Drag over the page to add that part to the prompt"));

/// What a line said in the foot is: information (what to do next, what was added), drawn quietly, or a refusal, drawn as a trouble. Whoever says the line knows which it is and says it
/// with the line (`browser_say`); nothing reads the words, which are in the window's language and are not the same in any two of them (b3813).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Notice {
    Info,
    Trouble,
}

impl Notice {
    /// The ink of the line in the foot.
    fn ink(self, theme: &Theme) -> Hsla {
        match self {
            Notice::Info => theme.text_dim,
            Notice::Trouble => theme.danger,
        }
    }
}

impl Workspace {
    // ---- keeping the view -------------------------------------------------

    /// Whether the browser's pictures are wanted: while a pane of the Browser kind that the tab in front draws shows them (`browser_holder`). Otherwise nothing is asked for: the
    /// view is let go of, the browser stops its screencast and spends nothing on a page that nobody looks at, and the view that is opened when it is wanted again is sent a picture
    /// at once (the browser photographs a page that paints nothing within a moment of the view's start). On a remote computer, the pane shows this Mac's `cursio browser`
    /// viewing forwarded ports (`http://127.0.0.1:local_port`).
    pub(super) fn browser_wanted(&self) -> bool {
        if let Some(machine) = self.machine.as_deref()
            && matches!(self.browser.conn, Conn::Off)
            && self.browser.pending.is_none()
            && collect_remote_browser_ports(machine, &[], &self.config.forwards).is_empty()
        {
            return false;
        }
        // The person's own pages are drawn by the system: nothing is asked of the agent's browser for them, which is looked for again when an agent opens a page.
        // (While control of the agent's browser is the person's, the view stays, so that handing it back reaches the browser.)
        self.browser_holder().is_some() && !(self.native_person() && !self.browser.agent.taken_over)
    }

    /// Toggles DOM element inspect mode (`"browser-inspect"`).
    pub(super) fn toggle_browser_inspect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ready = self.browser_page_ready();
        log::info!(
            "toggle_browser_inspect: ready={} inspect_mode_before={} picture={} url={:?} loading={} pending={:?}",
            ready,
            self.browser.inspect_mode,
            self.browser.picture.is_some(),
            self.browser.at.url,
            self.browser.at.loading,
            self.browser.pending,
        );
        if !ready {
            self.browser.inspect_mode = false;
            self.browser.inspect_hover = None;
            browser::viewer::cursio_log(format!(
                "toggle_browser_inspect: ready=false url={:?} pending={:?}",
                self.browser.at.url, self.browser.pending
            ));
            self.browser_edit_address(window, cx);
            return;
        }
        self.browser.inspect_mode = !self.browser.inspect_mode;
        self.browser.inspect_hover = None;
        self.browser.moved_at = None;
        browser::viewer::cursio_log(format!(
            "toggle_browser_inspect: inspect_mode={} url={:?}",
            self.browser.inspect_mode, self.browser.at.url
        ));
        if self.browser.inspect_mode {
            self.browser.pick = Pick::Off;
            self.browser.annotate.end();
            let focus = self.browser.focus.clone();
            window.focus(&focus, cx);
            let (lx, ly) = self.browser.last_point;
            if lx > 0.0 || ly > 0.0 {
                self.browser_send(Cmd::InspectHover { x: lx, y: ly });
            }
            self.browser_say(tr!("Hover to highlight an element, pick one to add it to the prompt").to_string(), Notice::Info, cx);
        } else {
            self.browser.said = None;
            cx.notify();
        }
    }

    /// Whether there is a page to pick from: the view is open (or reconnecting), and it is not the blank page.
    fn browser_page_ready(&self) -> bool {
        if self.native_person() {
            return self.native_page_ready();
        }
        page_ready_for_inspect(&self.browser.conn, &self.browser.at, self.browser.pending.as_deref())
    }

    /// The Area button (`"browser-area-shot"`): the next drag over the page picks a part of it, and the picture of that part is added to
    /// the prompt of the active agent as a file, with the address of the page and its console errors. Pressed again, it lets go.
    pub(super) fn toggle_browser_area(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browser.pick.is_on() {
            self.browser_area_cancel(cx);
            return;
        }
        if !self.browser_page_ready() {
            self.browser_edit_address(window, cx);
            self.browser_say(tr!("Open a page first, then click Area to pick a part of it").to_string(), Notice::Info, cx);
            return;
        }
        self.browser.inspect_mode = false;
        self.browser.inspect_hover = None;
        self.browser.annotate.end();
        self.browser.pick = Pick::Armed;
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        self.browser_say(tr!("Drag over the page to pick the part to add to the prompt").to_string(), Notice::Info, cx);
        #[cfg(target_os = "macos")]
        if self.native_person() { self.freeze_page(cx); }
    }

    /// The Area button is let go of, and the rectangle with it.
    fn browser_area_cancel(&mut self, cx: &mut Context<Self>) {
        self.browser.pick = Pick::Off;
        self.clear_frozen_page(cx);
        self.browser.said = None;
        cx.notify();
    }

    /// Where a point of the window is in the page's place, from its top left and kept inside it.
    fn browser_place_point(&self, position: gpui_kit::Point<gpui_kit::Pixels>) -> (f32, f32) {
        let (left, top, width, height) = self.browser.area.get();
        ((f32::from(position.x) - left).clamp(0.0, width.max(0.0)), (f32::from(position.y) - top).clamp(0.0, height.max(0.0)))
    }

    /// The pointer moves over the page while a rectangle is dragged: it follows. False when none is, and the move is the page's.
    fn browser_area_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) -> bool {
        if !self.browser.pick.is_dragging() {
            return false;
        }
        let at = self.browser_place_point(event.position);
        self.browser.pick = self.browser.pick.drag(at);
        cx.notify();
        true
    }

    /// The pointer goes up where a rectangle is dragged: the part of the picture under it is cut out, kept as a PNG away from the
    /// window's thread, and added to the prompt of the agent. A part that is too small is not taken, and the button waits for another drag.
    fn browser_area_release(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if !self.browser.pick.is_dragging() {
            return;
        }
        let at = self.browser_place_point(event.position);
        self.browser.pick = self.browser.pick.drag(at);
        let Some(rect) = self.browser.pick.rect() else { return };
        let (_, _, width, height) = self.browser.area.get();
        // A page with nothing drawn keeps the picture of the page before it, which is not on show and is not what was dragged over.
        let picture = if self.native_person() { self.frozen_page() } else { self.browser.picture.as_ref() };
        let Some(image) = picture.filter(|_| !area::blank(&self.browser.at)).map(|picture| picture.image.clone()) else {
            self.browser.pick = Pick::Off;
            return;
        };
        let size = image.size(0);
        let pixels = (u32::try_from(size.width.0).unwrap_or(0), u32::try_from(size.height.0).unwrap_or(0));
        let Some(crop) = area::pixels_of(rect, (width, height), pixels) else {
            self.browser.pick = Pick::Armed;
            self.browser_say(tr!("That part is too small: drag over a larger part of the page").to_string(), Notice::Trouble, cx);
            return;
        };
        self.browser.pick = Pick::Off;
        self.browser.handing.ask();
        // The part is of the page that the picture was taken of, and not of the address that the window holds: that can be a page whose first picture has not come (the page was navigated to, gone back from,
        // or another tab came to the front), and the pixels are the page before it. The console is the held page's, so it is told only when the two are one page.
        let frozen = self.frozen_page();
        let source = area::source(if frozen.is_some() { None } else { self.browser.shown_at.as_ref() }, &self.browser.at);
        let errors = if frozen.is_none() && source.console {
            self.browser.errors.iter().filter(|line| !browser::viewer::is_request_error(line)).cloned().collect()
        } else {
            Vec::new()
        };
        let (url, title) = (source.url, source.title);
        // The window the picture is of, as the picture says it, and the width that was chosen for it where the picture is of that: what the page looked like to the person is what the agent reads the part against,
        // and a choice that the browser has not laid the page out at yet is not told with the size of a window that has another width.
        let viewed = frozen.map(|p| area::Viewed {
            size: (p.vw, p.vh),
            narrowed_to: crate::browser::native::width::narrowing_told((p.vw, p.vh), self.browser_width()),
        }).or_else(|| self.browser_viewed());
        let recipient = self.area_recipient(self.browser_deliver_targets(cx).first(), cx);
        if !area::same_destination(self.frozen_target(), &recipient) {
            self.browser_area_cancel(cx);
            return;
        }
        self.clear_frozen_page(cx);
        self.browser_say(tr!("Cutting out the part of the page\u{2026}").to_string(), Notice::Info, cx);
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move { area::keep(&image, crop) }).await;
            let _ = this.update(cx, |this, cx| match made {
                // It goes the way the other things of the browser go to the agent: by the window's own task, which has the window.
                Ok((path, size)) => {
                    let area = area::picked(path, size, &url, &title, viewed, &errors, recipient);
                    this.browser_deliver(area, tr!(AREA_ADDED), None, cx);
                }
                Err(error) => this.browser_say(tr_f!("The picture was not kept: {error}", error = error), Notice::Trouble, cx),
            });
        })
        .detach();
    }

    /// Adds the collected request, console and runtime errors to the prompt of the active agent in the current tab (nothing is sent).
    pub(super) fn browser_send_errors_to_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.native_person() {
            return;
        }
        let Some(formatted) = format_console_errors_for_agent(&self.browser.at.url, &self.browser.at.title, &self.browser.errors) else {
            return;
        };
        let notice = errors_added(self.browser.errors.len());
        self.browser_deliver_to_agent(formatted, &notice, Some(window), cx);
    }

    /// Delivers `text` (an inspected DOM element or console errors) to the active Chat or Terminal agent in the current tab
    /// (or another tab if the current tab has none), and copies it to the clipboard with a status notice in `browser.said`.
    pub(super) fn browser_deliver_to_agent(
        &mut self,
        text: String,
        notice: &str,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.browser_deliver(Handed::Words(text), notice, window, cx);
    }

    /// Delivers an element that was picked on a page the way `browser_deliver_to_agent` delivers words, except that a Thread takes it as a
    /// chip named by the element (and its picture as a chip beside it), so that its dozen lines do not fill the field: a Terminal agent is
    /// still pasted the words, and with no agent they are on the clipboard.
    pub(super) fn browser_deliver_element(
        &mut self,
        element: PickedElement,
        notice: &str,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.browser_deliver(Handed::Element(element), notice, window, cx);
    }

    fn area_recipient(&self, target: Option<&(PaneId, String)>, cx: &gpui_kit::App) -> Option<AreaRecipient> {
        let (pane, agent) = target?;
        let held = self.panes.get(pane)?;
        Some(AreaRecipient {
            pane: *pane,
            terminal: held.terminal.entity_id(),
            chat: if held.shows_chat() { Some(held.chat.as_ref()?.entity_id()) } else { None },
            session: held.terminal.read(cx).chat().and_then(|log| log.session.clone()),
            agent: agent.clone(),
        })
    }

    fn browser_deliver(&mut self, handed: Handed, notice: &str, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let text = handed.text();
        if text.trim().is_empty() {
            return;
        }
        if window.is_none()
            && let Some(tx) = &self.browser.deliver_tx
            && tx.unbounded_send((handed.clone(), notice.to_string())).is_ok()
        {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        let mut targets = self.browser_deliver_targets(cx);
        if let Handed::Area { recipient, .. } = &handed {
            targets.truncate(1);
            if !targets.is_empty() && (recipient.is_none() || self.area_recipient(targets.first(), cx) != *recipient) {
                self.browser_say(tr!("Copied").to_string(), Notice::Info, cx);
                return;
            }
        }
        for (pane_id, agent_name) in &targets {
            if let Some(held) = self.panes.get(pane_id)
                && held.shows_chat()
                && let Some(chat) = held.chat.clone()
                && let Some(window) = window
            {
                let pane_id = *pane_id;
                self.reveal(pane_id, window, cx);
                let added = chat.update(cx, |chat, cx| match &handed {
                    Handed::Words(text) => {
                        chat.add_page_words(text, window, cx);
                        true
                    }
                    Handed::Element(element) | Handed::Area { element, .. } => chat.add_element(element, window, cx),
                });
                if added {
                    // The words said about the page from now on are a comment for this Thread (`pick_note.rs`).
                    self.browser.handing.handed(pane_id, chat.entity_id());
                }
                let delivered = format!("{} ({agent_name})", if added { notice } else { tr!(ELEMENT_NO_ROOM) });
                browser::viewer::cursio_log(format!(
                    "browser_deliver: target=chat pane={} agent={:?} notice={:?}",
                    pane_id, agent_name, delivered
                ));
                self.browser_say(delivered.clone(), if added { Notice::Info } else { Notice::Trouble }, cx);
                self.say_for(pane_id, tr_f!("{delivered} (copied to clipboard)", delivered = delivered), false, SAID_FOR, cx);
                return;
            }
            if let Some(held) = self.panes.get(pane_id)
                && !held.shows_chat()
            {
                let pane_id = *pane_id;
                // Lines that the screen does not keep as one paste are typed there, each with its Enter: what is on a page (the `id` and the
                // text of an element, a line of the console) is not what the person vouches for, and it stays on the clipboard.
                if text.contains('\n') && !self.keeps_pastes(pane_id, cx) {
                    let refused = crate::ask::NOT_KEPT.to_string();
                    browser::viewer::cursio_log(format!("browser_deliver: target=terminal pane={pane_id} agent={agent_name:?} refused: no bracketed paste"));
                    self.browser_say(refused.clone(), Notice::Trouble, cx);
                    self.say_for(pane_id, refused, true, SAID_FOR, cx);
                    return;
                }
                let pasted = format!("{text}\n");
                held.terminal.update(cx, |terminal, _| terminal.paste(&pasted));
                if let Some(window) = window {
                    self.reveal(pane_id, window, cx);
                }
                let delivered = format!("{notice} ({agent_name})");
                browser::viewer::cursio_log(format!(
                    "browser_deliver: target=terminal pane={} agent={:?} notice={:?}",
                    pane_id, agent_name, delivered
                ));
                self.browser_say(delivered.clone(), Notice::Info, cx);
                self.say_for(pane_id, tr_f!("{delivered} (copied to clipboard)", delivered = delivered), false, SAID_FOR, cx);
                return;
            }
        }
        let no_agent = tr_f!("No agent open: copied to clipboard (paste with {chord})", chord = crate::keymap::live::chord_or("\u{2318}V", "ctrl-v"));
        browser::viewer::cursio_log(format!("browser_deliver: target=clipboard (no agent) len={}", text.len()));
        self.browser_say(no_agent.clone(), Notice::Info, cx);
        self.say_plain_here(no_agent, cx);
    }

    /// Opens a view of the browser while a pane of the Browser kind shows it, and lets go of it when none does: a browser nobody watches is
    /// not sent a picture. Called with every frame; it does something only when something is different.
    pub(super) fn browser_follow(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some()
            && !self.browser.used
            && self.panes.values().any(|pane| !pane.terminal.read(cx).ports.is_empty())
        {
            self.browser.used = true;
        }
        if self.browser_wanted() {
            if matches!(self.browser.conn, Conn::Off) {
                self.browser_begin(false, cx);
            }
            self.browser_size(cx);
        } else if !matches!(self.browser.conn, Conn::Off) {
            self.browser_end(cx);
        }
    }

    /// Listening and forwarded ports on the remote computer that can be opened in the Browser with one click.
    pub(super) fn browser_remote_ports(&self, cx: &gpui_kit::App) -> Vec<RemoteBrowserPort> {
        let Some(machine) = self.machine.as_deref() else {
            return Vec::new();
        };
        let mut listening: Vec<u16> = self
            .panes
            .values()
            .flat_map(|held| held.terminal.read(cx).ports.iter().copied())
            .collect();
        listening.sort_unstable();
        listening.dedup();
        collect_remote_browser_ports(machine, &listening, &self.config.forwards)
    }

    /// Listening TCP ports in local terminal panes that can be opened in the Browser with one click.
    pub(super) fn browser_local_ports(&self, cx: &gpui_kit::App) -> Vec<u16> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let mut ports = self.tab_facts(self.active, cx).ports;
        if ports.is_empty() {
            ports = self
                .panes
                .values()
                .flat_map(|held| held.terminal.read(cx).ports.iter().copied())
                .filter(|&port| port != 0)
                .collect();
            ports.sort_unstable();
            ports.dedup();
        }
        ports
    }

    /// Releases any decoded frame images waiting in the open view's queue.
    fn browser_drop_queued(&mut self, cx: &mut Context<Self>) {
        let images = match &self.browser.conn {
            Conn::Live(live) => live
                .queued
                .lock()
                .map(|mut queue| drain_queued_images(&mut queue))
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        for image in images {
            cx.drop_image(image, None);
        }
    }

    /// Lets go of the browser and of what was seen of it.
    fn browser_end(&mut self, cx: &mut Context<Self>) {
        self.browser_drop_queued(cx);
        let browser = &mut self.browser;
        browser.conn = Conn::Off;
        browser.starting = None;
        if let Some(old) = browser.picture.take() {
            cx.drop_image(old.image, None);
        }
        browser.shown_at = None;
        browser.tabs.clear();
        browser.at.loading = false;
        browser.agent = AgentSeen::default();
        browser.said = None;
        browser.inspect_mode = false;
        browser.inspect_hover = None;
        browser.pick = Pick::Off;
        browser.annotate.suspend();
        browser.cursor = "default".to_string();
        browser.errors.clear();
        browser.held = 0;
        browser.resizing = None;
        browser.pending = None;
        browser.clock = None;
        browser.said_clock = None;
    }

    /// The panel looks for the browser, opens a view of it (starting it when `start` says so), and shows what it finds.
    fn browser_begin(&mut self, start: bool, cx: &mut Context<Self>) {
        let viewport = self.browser_first_ask();
        self.browser.conn = Conn::Starting;
        self.browser.starting = Some(cx.spawn(async move |this, cx| {
            let reached = cx.background_executor().spawn(async move { reach(start, viewport) }).await;
            let _ = this.update(cx, |this, cx| this.browser_reached(reached, cx));
        }));
        cx.notify();
    }

    /// The size that a view is opened with: the panel's own, or a made-up one where the panel has no place yet (`first_viewport`). A width that was chosen is asked for after it (`browser_size`), so the first
    /// picture of a view, a retried one too, is of this window and not of the chosen width.
    fn browser_first_ask(&mut self) -> (u32, u32) {
        let (_, _, width, height) = self.browser.area.get();
        let (viewport, made_up) = first_viewport((width, height));
        self.browser.asked = viewport;
        self.browser.wanted = viewport;
        self.browser.made_up = made_up;
        viewport
    }

    /// What the looking came to.
    fn browser_reached(&mut self, reached: Reached, cx: &mut Context<Self>) {
        if !matches!(self.browser.conn, Conn::Starting) {
            return;
        }
        self.browser.starting = None;
        match reached {
            Reached::Idle => {
                self.browser.conn = Conn::Idle;
                // A page was asked for while the browser was being looked for (a link of the chat opens the pane and the page
                // at once): the browser is started for it now, and `browser_live` takes the page to it. `reach` with `start`
                // never answers Idle, so this does not go round again.
                if self.browser.pending.is_some() {
                    self.browser_begin(true, cx);
                } else {
                    self.browser.at = At::default();
                    self.browser.inspect_mode = false;
                    self.browser.inspect_hover = None;
                }
            }
            Reached::NoBrowser(standing) => {
                self.browser.conn = Conn::NoBrowser(standing);
                self.browser.at = At::default();
                self.browser.inspect_mode = false;
                self.browser.inspect_hover = None;
            }
            Reached::Failed(error) => {
                self.browser.conn = Conn::Failed(error);
                self.browser.at.loading = false;
                self.browser.inspect_mode = false;
                self.browser.inspect_hover = None;
            }
            Reached::Live(link, stream) => self.browser_live(link, stream, cx),
        }
        cx.notify();
    }

    /// A view is open: a thread reads what the browser sends (and hands each picture over decoded), another writes what the
    /// person does, and a task of the window takes the news and acknowledges each frame as it is taken.
    fn browser_live(&mut self, link: Link, stream: crate::os_socket::Stream, cx: &mut Context<Self>) {
        let link = Arc::new(link);
        let queued: Arc<Mutex<VecDeque<Event>>> = Arc::default();
        let (wake_tx, mut wake_rx) = futures::channel::mpsc::unbounded::<()>();
        let (out, queue) = mpsc::channel::<Cmd>();
        let svg = cx.svg_renderer();
        {
            let (link, queued, wake_tx) = (link.clone(), queued.clone(), wake_tx.clone());
            std::thread::spawn(move || {
                let push = |event: Event| -> bool {
                    let Ok(mut events) = queued.lock() else { return false };
                    events.push_back(event);
                    drop(events);
                    wake_tx.unbounded_send(()).is_ok()
                };
                let mut bye: Option<String> = None;
                let ended = stream::read_messages(stream, |message| match message.header {
                    Header::Frame { tab, seq, w, h, vw, vh, url, title, loading } => {
                        if wake_tx.is_closed() {
                            return false;
                        }
                        let decoded = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Jpeg, message.body).to_image_data(svg.clone());
                        match decoded {
                            Ok(image) => push(Event::Frame { picture: Picture { image, seq, w, h, vw, vh }, tab, url, title, loading }),
                            // A picture that does not decode is acknowledged here so the stream does not stall; a good one is
                            // acknowledged when the window takes it.
                            Err(_) => {
                                let _ = link.send(&Cmd::ViewFrameAck { seq });
                                true
                            }
                        }
                    }
                    Header::Bye { text } => {
                        if !text.is_empty() {
                            bye = Some(text);
                        }
                        true
                    }
                    header => push(Event::Header(header)),
                });
                let _ = push(Event::Gone(bye.or(ended).unwrap_or_default()));
            });
        }
        {
            let link = link.clone();
            std::thread::spawn(move || {
                for cmd in queue {
                    if link.send(&cmd).is_err() {
                        break;
                    }
                }
            });
        }
        let queued_for_task = queued.clone();
        let reading = cx.spawn(async move |this, cx| {
            while wake_rx.next().await.is_some() {
                loop {
                    let next = queued_for_task.lock().ok().and_then(|mut events| events.pop_front());
                    let Some(event) = next else { break };
                    if this.update(cx, |this, cx| this.browser_event(event, cx)).is_err() {
                        return;
                    }
                }
            }
        });
        let live = Live { link, out, queued, _reading: reading };
        if let Some(url) = self.browser.pending.take() {
            live.send(Cmd::Navigate { url });
        }
        self.browser.conn = Conn::Live(live);
    }

    /// Do not offer the previous page's errors while the new page's header is on its way.
    fn browser_frame_at(&mut self, at: At, cx: &mut Context<Self>) {
        if !self.native_person() && (self.browser.at.tab != at.tab || self.browser.at.url != at.url) {
            self.browser.errors.clear();
        }
        self.browser_agent_at(at, cx);
    }

    /// Something came from the browser.
    fn browser_event(&mut self, event: Event, cx: &mut Context<Self>) {
        if !matches!(self.browser.conn, Conn::Live(_)) {
            if let Event::Frame { picture, .. } = event {
                cx.drop_image(picture.image, None);
            }
            return;
        }
        match event {
            Event::Frame { picture, tab, url, title, loading } => {
                let seq = picture.seq;
                // A picture of another page window than the one the browser was last asked for was made before it took that size (a view that is
                // opened before the panel is measured is aimed at a size of its own, and the first pictures are of that): drawn, it would be the page
                // letterboxed and every point of the mouse mapped by the wrong size. The one on show stays until the browser has aimed again; the
                // address and the title ride on it all the same, and the browser is told it can go on.
                let from = At { tab, url, title, loading };
                if picture_is_of_what_was_asked((picture.vw, picture.vh), self.browser.asked) {
                    if let Some(old) = self.browser.picture.replace(picture) {
                        cx.drop_image(old.image, None);
                    }
                    // What the picture on show is of is what the browser said with it. A picture that is not taken in moves the held address, as the state does, and leaves this as it was.
                    self.browser.shown_at = Some(from.clone());
                } else {
                    cx.drop_image(picture.image, None);
                }
                self.browser_frame_at(from, cx);
                self.browser_send(Cmd::ViewFrameAck { seq });
            }
            Event::Header(header) => match header {
                Header::Tabs { tabs } => self.browser.tabs = tabs,
                Header::State { tab, url, title, loading } => self.browser_frame_at(At { tab, url, title, loading }, cx),
                Header::Agent { busy, lines, ring, taken_over } => self.browser_agent_said(busy, lines, ring, taken_over, cx),
                Header::Said { ok, text } => {
                    if !ok {
                        self.browser.at.loading = false;
                        self.browser_say(typed_refusal_words(&text), Notice::Trouble, cx);
                    }
                }
                Header::Copied { text } => {
                    if !text.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                }
                Header::Inspected { summary, rect, name, url } => {
                    self.browser.inspect_hover = None;
                    // The box is of an element of the page that the browser answered for. When the page has moved on between the click and the answer, the picture that is on show is of the page
                    // that is there now, or soon will be, and the element is not in it: the chip has its words and no picture, rather than a part of the other page. An address that is not told is
                    // not told apart.
                    let same_page = url.is_empty() || self.browser.at.url.is_empty() || self.browser.at.url == url;
                    // The picture that the box is cut from has to be of that page as well: the address runs ahead of its picture when the page is navigated to, and the box of an element of the page
                    // that answered is not a box of the picture of the page before it.
                    let same_page = same_page && area::shown_is_of(self.browser.shown_at.as_ref(), &url);
                    let crop_job = rect.filter(|_| same_page).and_then(|box_info| {
                        let picture = self.browser.picture.as_ref()?;
                        let (_, _, width, height) = self.browser.area.get();
                        let panel_rect = stream::rect_to_panel(&box_info, (width, height), (picture.vw, picture.vh))?;
                        let size = picture.image.size(0);
                        let pixels = (u32::try_from(size.width.0).unwrap_or(0), u32::try_from(size.height.0).unwrap_or(0));
                        let crop = area::pixels_of(panel_rect, (width, height), pixels)?;
                        Some((picture.image.clone(), crop))
                    });
                    if let Some((image, crop)) = crop_job {
                        cx.spawn(async move |this, cx| {
                            let made = cx.background_executor().spawn(async move { area::keep(&image, crop) }).await;
                            let _ = this.update(cx, |this, cx| {
                                let picture = made.ok().map(|(path, size)| ElementShot { path, size });
                                this.browser_deliver_element(PickedElement { words: summary, name, url, picture }, tr!(ELEMENT_ADDED), None, cx);
                            });
                        })
                        .detach();
                    } else {
                        self.browser_deliver_element(PickedElement { words: summary, name, url, picture: None }, tr!(ELEMENT_ADDED), None, cx);
                    }
                }
                Header::InspectHover { rect } => {
                    if self.browser.inspect_mode {
                        self.browser.inspect_hover = rect;
                    }
                }
                Header::Annotated { annotation, outline } => self.annotate_picked(*annotation, outline, cx),
                Header::AnnotateMiss { text } => self.annotate_missed(text, cx),
                Header::AnnotateHover { outline } => self.annotate_hovered(outline, cx),
                Header::AnnotateBoxes { rects } => self.annotate_boxes_known(rects, cx),
                Header::Errors { mut errors } => {
                    if errors.len() > browser::viewer::MAX_ERRORS {
                        let drop_count = errors.len() - browser::viewer::MAX_ERRORS;
                        errors.drain(0..drop_count);
                    }
                    self.browser.errors = errors;
                }
                Header::Cursor { shape } => {
                    self.browser.cursor = shape;
                }
                Header::Passkey { url } => {
                    if external_page(&url).is_some() && !self.browser.passkey_dismissed.contains(&url) {
                        self.browser.passkey = Some(url);
                        cx.notify();
                    }
                }
                Header::FileChooser { node, multiple } => self.browser_pick_files(node, multiple, cx),
                Header::Bye { .. } | Header::Frame { .. } => {}
            },
            Event::Gone(why) => {
                self.browser_drop_queued(cx);
                // The browser went away (stopped, or ended by itself when it had been idle): a page can be opened to start
                // it again. What is not that is a trouble, and is said.
                self.browser.conn = if why.is_empty() || why == "the browser ended" {
                    Conn::Disconnected
                } else {
                    Conn::Failed(why)
                };
                if let Some(old) = self.browser.picture.take() {
                    cx.drop_image(old.image, None);
                }
                self.browser.shown_at = None;
                self.browser.tabs.clear();
                self.browser.inspect_mode = false;
                self.browser.inspect_hover = None;
                self.browser.pick = Pick::Off;
                self.browser.annotate.forget();
                self.browser.cursor = "default".to_string();
                self.browser.errors.clear();
                self.browser.held = 0;
            }
        }
        cx.notify();
    }

    /// What the agent has done, as the browser says it: kept with the time it was said, so that it can fade.
    fn browser_agent_said(
        &mut self,
        busy: bool,
        lines: Vec<stream::AgentLine>,
        ring: Option<Ring>,
        taken_over: bool,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        let agent = &mut self.browser.agent;
        agent.busy = busy;
        agent.taken_over = taken_over;
        agent.lines = lines
            .into_iter()
            .map(|line| (line.text, now.checked_sub(Duration::from_millis(line.age_ms)).unwrap_or(now)))
            .collect();
        if let Some(ring) = ring
            && agent.ring.is_none_or(|(known, _)| known.n != ring.n)
        {
            agent.ring = Some((ring, now));
        }
        self.browser_tick(cx);
    }

    /// The person takes control of the browser (`"browser-take-over"`): the agent's acting verbs wait until control is handed back.
    pub(super) fn browser_take_over(&mut self, cx: &mut Context<Self>) {
        self.browser.agent.taken_over = true;
        self.browser_send(Cmd::TakeOver);
        cx.notify();
    }

    /// The person hands control of the browser back to the agent (`"browser-hand-back"`).
    pub(super) fn browser_hand_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.agent.taken_over = false;
        self.browser_send(Cmd::HandBack);
        if self.browser_has_keyboard(window) || self.browser_address_has_keyboard(window, cx) {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Has the panel drawn again now and then for a while, for what changes with time and nothing else. Where motion is not
    /// wanted nothing fades, so nothing is drawn for it.
    fn browser_tick(&mut self, cx: &mut Context<Self>) {
        if !widgets::moves() {
            return;
        }
        self.browser.clock = Some(cx.spawn(async move |this, cx| {
            for _ in 0..40 {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        }));
    }

    /// The page wants files and it was the person's own press that asked (the browser says so: `Header::FileChooser`): the system's picker
    /// opens, one at a time, and what it brings back, or nothing when it was cancelled, goes to the browser as the answer. The agent's tool
    /// never gets here: the browser offers a chooser to this window only for a press of the person's, and dismisses every other.
    fn browser_pick_files(&mut self, node: i64, multiple: bool, cx: &mut Context<Self>) {
        if self.browser.picking {
            return;
        }
        self.browser.picking = true;
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple, prompt: None });
        cx.spawn(async move |this, cx| {
            let chosen = asked.await;
            let _ = this.update(cx, |this, cx| {
                this.browser.picking = false;
                let paths = match chosen {
                    Ok(Ok(Some(paths))) => paths,
                    _ => Vec::new(),
                };
                this.browser_files_chosen(node, &paths, cx);
            });
        })
        .detach();
    }

    /// What the picker brought back goes to the browser, if there is one still. A name that is not text cannot be told to it: nothing goes, and
    /// the person is told.
    fn browser_files_chosen(&mut self, node: i64, paths: &[std::path::PathBuf], cx: &mut Context<Self>) {
        let texts: Option<Vec<String>> = paths.iter().map(|path| path.to_str().map(str::to_string)).collect();
        match texts {
            Some(paths) => self.browser_send(Cmd::SetFiles { node, paths }),
            None => self.browser_say(tr!("A file with that name cannot be given to a page").to_string(), Notice::Trouble, cx),
        }
    }

    /// Says something in the foot of the panel, for a few seconds: what it is (information or a refusal) goes with the words, so the foot is drawn right in any language.
    fn browser_say(&mut self, text: String, kind: Notice, cx: &mut Context<Self>) {
        self.browser.said = Some((text, Instant::now()));
        self.browser.said_kind = kind;
        self.browser.said_clock = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAID_FOR + Duration::from_millis(100)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
        cx.notify();
    }

    /// Sends what the person did to the browser, when there is one.
    pub(super) fn browser_send(&self, cmd: Cmd) {
        // The person's own pages take what is meant for the page in front; the pictures are never asked for what the person does to those.
        if self.native_send(&cmd) {
            return;
        }
        if let Conn::Live(live) = &self.browser.conn {
            live.send(cmd);
        }
    }

    /// A button of the mouse that is none of the page's three: the back and forward buttons beside the thumb do what the toolbar's two
    /// arrows do, which is the same `Cmd` through the same `browser_send`.
    fn browser_navigate(&self, button: MouseButton) {
        if let Some(cmd) = navigation_cmd(button) {
            self.browser_send(cmd);
        }
    }

    /// The page's window is made the size of the panel's place for it. While a split or dock edge is dragged,
    /// the resize waits briefly for the drag to settle; otherwise it is sent at once so mouse and inspect coordinates
    /// match the panel without a debounce gap.
    fn browser_size(&mut self, cx: &mut Context<Self>) {
        let (_, _, width, height) = self.browser.area.get();
        if width < 50.0 || height < 50.0 || !matches!(self.browser.conn, Conn::Live(_)) {
            return;
        }
        let want = crate::browser::native::width::view_size((width, height), self.browser.width);
        if want != self.browser.wanted {
            self.browser.wanted = want;
            self.browser.resizing = None;
        }
        if want != self.browser.asked {
            if !self.edge_is_dragged() {
                self.browser.resizing = None;
                self.browser.asked = want;
                self.browser_put_away_made_up(cx);
                self.browser_send(Cmd::ViewResize { width: want.0, height: want.1 });
            } else if self.browser.resizing.is_none() {
                self.browser.resizing = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(RESIZE_AFTER).await;
                    let _ = this.update(cx, |this, cx| {
                        this.browser.resizing = None;
                        if this.browser.wanted != this.browser.asked {
                            let (width, height) = this.browser.wanted;
                            this.browser.asked = this.browser.wanted;
                            this.browser_put_away_made_up(cx);
                            this.browser_send(Cmd::ViewResize { width, height });
                        }
                        cx.notify();
                    });
                }));
            }
        } else {
            // The size that was made up is the panel's own, and its pictures are of the page's window as it is.
            self.browser.made_up = false;
        }
    }

    /// The panel's own size is asked for in the place of one that was made up for it: a picture of the made-up one is not of the page's window that the panel will have (the page
    /// was laid out at a size that nothing measured), so it is put away and the pane shows its own ground until the next picture, which is of the size asked for.
    fn browser_put_away_made_up(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.browser.made_up)
            && let Some(old) = self.browser.picture.take()
        {
            cx.drop_image(old.image, None);
            self.browser.shown_at = None;
        }
    }

    // ---- making a tab by itself --------------------------------------------

    /// Looks, now and then, whether an agent has opened a page, and makes a tab of the Browser when it has (`browser_panel = auto`).
    /// Called once, when the window is made.
    pub(super) fn browser_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A page that was opened before the window was is not news.
        self.browser.seen_open = browser::opened_at(browser::DEFAULT_PROFILE);
        let (deliver_tx, mut deliver_rx) = futures::channel::mpsc::unbounded::<(Handed, String)>();
        self.browser.deliver_tx = Some(deliver_tx);
        self.browser._deliver_task = Some(cx.spawn_in(window, async move |this, cx| {
            while let Some((handed, notice)) = deliver_rx.next().await {
                if this
                    .update_in(cx, |this, window, cx| {
                        this.browser_deliver(handed, &notice, Some(window), cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
        self.browser.watch = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                if this.update_in(cx, |this, window, cx| this.browser_look(window, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// One look: a page opened since the last one (by an agent, or by a program of a pane that runs `$BROWSER`, which is
    /// `cursio browser open`) is seen to (`browser_looked`).
    fn browser_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A pane that says there is no browser looks again: one may have been installed, or chosen in the settings, since.
        if self.machine.is_none() && matches!(self.browser.conn, Conn::NoBrowser(_)) && self.browser_wanted() && looks_again(&self.browser.conn, &browser::standing()) {
            self.browser_begin(false, cx);
        }
        let seen = browser::opened_at(browser::DEFAULT_PROFILE);
        self.browser_looked(seen, window, cx);
    }

    /// What a look saw: the time of the last page that was opened. A page that is new is shown by the pane of the tab in front, which is asked to begin when it waited for a
    /// page; where no pane of the Browser is in front, it is shown by the tab of the Browser kind that the window has, which the person is told of, or by one that the window makes
    /// and puts behind the one in front (`browser_opened_by_a_program`; not with `browser_panel = manual`, which waits to be asked). It does not move the keyboard, and it does not
    /// take a view that the person is on (the files, the changes) away.
    fn browser_looked(&mut self, seen: Option<SystemTime>, window: &mut Window, cx: &mut Context<Self>) {
        let fresh = seen.is_some() && seen != self.browser.seen_open;
        self.browser.seen_open = seen;
        if !fresh || self.machine.is_some() {
            return;
        }
        self.browser.used = true;
        // With the person's own pages native, a page that an agent opens brings the pane to the agent's browser.
        self.native_agent_opened(cx);
        if self.browser_wanted() {
            // The pane is there, and waited for a page.
            if matches!(self.browser.conn, Conn::Idle | Conn::Disconnected | Conn::Failed(_)) {
                self.browser_begin(false, cx);
            }
            return;
        }
        if self.config.browser_panel == BrowserPanel::Auto {
            self.browser_opened_by_a_program(window, cx);
        }
    }

    /// Whether the page has the keyboard (the view is on and the focus is in it).
    pub(super) fn browser_has_keyboard(&self, window: &Window) -> bool {
        self.browser.focus.is_focused(window)
    }

    /// Whether the address bar has it.
    pub(super) fn browser_address_has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.browser.field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))
    }

    /// The browser is being reached, as it is in the first moments of a window that wants it: `browser_follow` leaves it alone, so a window of a test that shows the Browser does
    /// not look for the person's own browser or start one.
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::workspace) fn browser_being_reached(&mut self) {
        self.browser.conn = Conn::Starting;
    }

    // ---- the address --------------------------------------------------------

    /// The place an address is typed in, made the first time it is wanted.
    fn browser_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Field> {
        if let Some(field) = &self.browser.field {
            return field.clone();
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("Search or type an address"), theme, 12.5, window, cx));
        self.browser.field = Some(field.clone());
        field
    }

    /// The address field, once it was made, is told of a new scheme: it is kept for the life of the window (b304).
    pub(super) fn browser_dress(&self, theme: Theme, cx: &mut Context<Self>) {
        if let Some(field) = &self.browser.field {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
    }

    /// The keyboard goes to the address bar, with the page's address in it, all of it chosen.
    fn browser_edit_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.browser_field(window, cx);
        if field.read(cx).focus.is_focused(window) {
            return;
        }
        let url = if self.browser.at.url == "about:blank" { String::new() } else { self.browser.at.url.clone() };
        field.update(cx, |field, cx| field.preset(&url, window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// A key in the address bar that is not for the text: Enter opens the page, Esc gives the keyboard back.
    fn browser_address_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let layout = crate::keymap::live::layout();
        if crate::keymap::windows::secondary(&event.keystroke.modifiers) {
            match page_key(crate::keymap::windows::windows_keys(), layout.as_deref(), event.keystroke.key.as_str(), &event.keystroke.modifiers) {
                Some(PageKey::ToTerminal) => self.browser_hands_back(window, cx),
                Some(PageKey::Reload) => self.browser_send(Cmd::Reload),
                Some(PageKey::HardReload) => self.browser_send(Cmd::HardReload),
                Some(PageKey::Back) => self.browser_send(Cmd::Back),
                Some(PageKey::Forward) => self.browser_send(Cmd::Forward),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "enter" => {
                let typed = self.browser.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default();
                self.browser_go(&typed, By::Typing, window, cx);
            }
            "escape" => {
                let focus = self.browser.focus.clone();
                window.focus(&focus, cx);
            }
            // Down from a bar with nothing in it goes to the first row of the start page, where there is one.
            "down" if !event.keystroke.modifiers.modified() && self.browser_start_enter(window, cx) => {}
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A localhost preview pill of the Thread in `from` was clicked: the page opens in a pane beside that Thread when its pane has the room for both, and in a tab of the
    /// Browser kind when it has not (`open_browser_beside`). A tab that has a pane of the Browser already is where it opens. The files and the changes at the right are not touched.
    pub(super) fn browser_open_from_chat(&mut self, from: PaneId, url: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_browser_beside(from, window, cx);
        self.browser_open_url(&url, window, cx);
        self.touch(cx);
    }

    /// An address was typed and Enter pressed: a page is opened, or the reason it is not is said. Words that are no address go to the engine that
    /// `browser_search` names (Settings, Tools, Browser, `Search engine`).
    fn browser_go(&mut self, typed: &str, by: By, window: &mut Window, cx: &mut Context<Self>) {
        let machine = self.machine.as_deref().and_then(|name| self.config.machine(name));
        match resolve_browser_address_in(machine, &self.config.forwards, self.config.browser_search, typed) {
            Err(why) => self.browser_say(typed_refusal_words(&why), Notice::Trouble, cx),
            Ok(url) => self.browser_navigate_url(url, by, window, cx),
        }
    }

    /// Navigates the Browser to `url`, starting the browser when it is idle or failed. An address that was typed replaces the page in front; a link (`By::Link`) goes to the tab that shows it, or to a blank
    /// tab, or to a new one (`native_open_link`).
    fn browser_navigate_url(&mut self, url: String, by: By, window: &mut Window, cx: &mut Context<Self>) {
        // A web view that was let go of for want of memory is made again by the frame that draws the Browser, so the address waits for it among the pages that come back and is not sent to the pictures.
        if self.native_asleep_takes(&url, by) {
            cx.notify();
            return;
        }
        // The address bar is the person's: with native pages an address is opened in their own browser, whichever of the two is in front.
        if self.native_active() {
            match by {
                By::Typing => self.native_navigate(url, window, cx),
                By::Link => self.native_open_link(url, window, cx),
            }
            return;
        }
        if let Some(field) = &self.browser.field {
            field.update(cx, |field, cx| field.preset(&url, window, cx));
        }
        match address_meets(&self.browser.conn) {
            Meets::Send => {
                self.browser.errors.clear();
                self.browser.at.url = url.clone();
                self.browser.at.loading = true;
                if let Conn::Live(live) = &self.browser.conn {
                    live.send(Cmd::Navigate { url });
                }
            }
            Meets::Keep => {
                self.browser.at.url = url.clone();
                self.browser.at.loading = true;
                self.browser.pending = Some(url);
            }
            Meets::KeepAndStart => {
                self.browser.at.url = url.clone();
                self.browser.at.loading = true;
                self.browser.pending = Some(url);
                self.browser_begin(true, cx);
            }
            Meets::Nothing => return,
        }
        // What comes to this address in the pictures is a page the person opened: the start page keeps it (`browser_start_seen`).
        let asked = self.browser.at.url.clone();
        self.browser_start_asked(&asked);
        // The page it opens is what the person looks at, and types in.
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// 1-click `Open in the Browser` action: ensures an SSH local port forward (`-L local_port:127.0.0.1:remote_port`)
    /// is active for `remote_port` on a remote workspace and opens `http://127.0.0.1:local_port` inside the Browser.
    pub(super) fn browser_open_remote_port(&mut self, remote_port: u16, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.used = true;
        self.browser_in_front(window, cx);
        let url = match self.machine.as_deref() {
            Some(name) => match self.config.machine(name) {
                Some(machine) => crate::forward::local_url_for_remote_port(machine, remote_port, &self.config.forwards),
                None => Err(tr_f!("{name} is not in the settings file any more.", name = name)),
            },
            None => Ok(crate::forward::browser_url(remote_port)),
        };
        match url {
            Ok(url) => self.browser_navigate_url(url, By::Link, window, cx),
            Err(why) => self.browser_say(why, Notice::Trouble, cx),
        }
    }

    /// Opens `raw_url` in the built-in Browser, auto-forwarding any remote `localhost:PORT` URL. It is a link from elsewhere (a Thread, a menu, a port chip): the page in front is kept.
    pub(super) fn browser_open_url(&mut self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.used = true;
        self.browser_in_front(window, cx);
        self.browser_go(raw_url, By::Link, window, cx);
    }

    // ---- the mouse ------------------------------------------------------------

    /// The active CSS viewport of the page (`(vw, vh)`).
    fn browser_viewport(&self) -> Option<(u32, u32)> {
        if self.browser.asked.0 > 0 && self.browser.asked.1 > 0 && self.browser.asked == self.browser.wanted {
            Some(self.browser.asked)
        } else {
            self.browser
                .picture
                .as_ref()
                .map(|picture| (picture.vw, picture.vh))
                .or_else(|| (self.browser.asked.0 > 0 && self.browser.asked.1 > 0).then_some(self.browser.asked))
        }
    }

    /// The point of the page that is under a point of the window.
    fn browser_point(&self, position: gpui_kit::Point<gpui_kit::Pixels>, clamp: bool) -> Option<(f64, f64)> {
        let viewport = self.browser_viewport()?;
        let (left, top, width, height) = self.browser.area.get();
        stream::to_page((f32::from(position.x) - left, f32::from(position.y) - top), (width, height), viewport, clamp)
    }

    /// Picks the element currently highlighted by Inspect (or under the last pointer position) and adds it to the prompt of the agent.
    fn browser_inspect_pick_current(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((x, y)) = self
            .browser
            .inspect_hover
            .as_ref()
            .map(|hover| (hover.x + hover.width * 0.5, hover.y + hover.height * 0.5))
            .or_else(|| {
                let (lx, ly) = self.browser.last_point;
                (lx > 0.0 || ly > 0.0).then_some((lx, ly))
            })
        else {
            return false;
        };
        self.browser.inspect_mode = false;
        self.browser.inspect_hover = None;
        self.browser.handing.ask();
        browser::viewer::cursio_log(format!("inspect_pick_key: enter at ({x:.1}, {y:.1})"));
        self.browser_send(Cmd::InspectAt { x, y });
        self.browser_say(tr!("Inspecting element\u{2026}").to_string(), Notice::Info, cx);
        cx.notify();
        true
    }

    fn browser_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A click gives the page the keyboard, wherever in its place it is.
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        cx.stop_propagation();
        // The Area button was pressed: the pointer goes down where the rectangle begins, and nothing of it is the page's.
        if self.browser.pick.is_on() {
            if event.button == MouseButton::Left {
                let at = self.browser_place_point(event.position);
                self.browser.pick = self.browser.pick.press(at);
                cx.notify();
            }
            return;
        }
        // The Annotate button is on: the point is asked of the browser, and nothing of the press is the page's.
        if self.browser.annotate.is_on() {
            self.annotate_press(event, cx);
            return;
        }
        if self.browser.inspect_mode {
            let Some((x, y)) = self.browser_point(event.position, true) else { return };
            self.browser.inspect_mode = false;
            self.browser.inspect_hover = None;
            self.browser.handing.ask();
            browser::viewer::cursio_log(format!("inspect_pick_click: ({x:.1}, {y:.1})"));
            self.browser_send(Cmd::InspectAt { x, y });
            self.browser_say(tr!("Inspecting element\u{2026}").to_string(), Notice::Info, cx);
            cx.notify();
            return;
        }
        let Some((bit, name)) = button_of(event.button) else { return };
        let Some((x, y)) = self.browser_point(event.position, false) else { return };
        self.browser.held |= bit;
        self.browser.last_point = (x, y);
        self.browser_send(Cmd::InputMouse {
            kind: "pressed".into(),
            x,
            y,
            button: name.into(),
            buttons: self.browser.held,
            clicks: event.click_count.clamp(1, 3) as i64,
            modifiers: browser_modifiers(&event.modifiers),
        });
        cx.notify();
    }

    fn browser_mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if self.browser.pick.is_dragging() {
            if event.button == MouseButton::Left {
                self.browser_area_release(event, cx);
            }
            cx.stop_propagation();
            return;
        }
        let Some((bit, name)) = button_of(event.button) else { return };
        if self.browser.held & bit == 0 {
            return;
        }
        let (x, y) = self.browser_point(event.position, true).unwrap_or(self.browser.last_point);
        self.browser.held &= !bit;
        self.browser.last_point = (x, y);
        self.browser_send(Cmd::InputMouse {
            kind: "released".into(),
            x,
            y,
            button: name.into(),
            buttons: self.browser.held,
            clicks: event.click_count.clamp(1, 3) as i64,
            modifiers: browser_modifiers(&event.modifiers),
        });
        cx.stop_propagation();
    }

    /// The pointer moves over the page with no button down: the page is told, now and then.
    fn browser_hover(&mut self, event: &MouseMoveEvent) {
        if self.browser.held != 0 || !matches!(self.browser.conn, Conn::Live(_)) {
            return;
        }
        let Some((x, y)) = self.browser_point(event.position, false) else { return };
        self.browser.last_point = (x, y);
        if self.browser.inspect_mode {
            self.browser.moved_at = Some(Instant::now());
            browser::viewer::cursio_log(format!("inspect_hover: ({x:.1}, {y:.1})"));
            self.browser_send(Cmd::InspectHover { x, y });
            return;
        }
        // The picker of elements: the page is not moved over, only asked which element is under the pointer.
        if self.browser.annotate.is_on() {
            self.annotate_moved(x, y);
            return;
        }
        if self.browser.moved_at.is_some_and(|at| at.elapsed() < MOVE_EVERY) {
            return;
        }
        self.browser.moved_at = Some(Instant::now());
        self.browser_send(Cmd::InputMouse {
            kind: "moved".into(),
            x,
            y,
            button: "none".into(),
            buttons: 0,
            clicks: 0,
            modifiers: browser_modifiers(&event.modifiers),
        });
    }

    /// The pointer moves anywhere in the window while the page has a button down: the drag goes on, as far as the edge of the page
    /// when the pointer is outside it. A button that is seen to be up is let go of.
    pub(super) fn browser_drag(&mut self, event: &MouseMoveEvent) {
        if self.browser.held == 0 || !matches!(self.browser.conn, Conn::Live(_)) {
            return;
        }
        let (x, y) = self.browser_point(event.position, true).unwrap_or(self.browser.last_point);
        self.browser.last_point = (x, y);
        let modifiers = browser_modifiers(&event.modifiers);
        if event.pressed_button.is_none() {
            for (bit, name) in [(1, "left"), (2, "right"), (4, "middle")] {
                if self.browser.held & bit != 0 {
                    self.browser.held &= !bit;
                    self.browser_send(Cmd::InputMouse {
                        kind: "released".into(),
                        x,
                        y,
                        button: name.into(),
                        buttons: self.browser.held,
                        clicks: 1,
                        modifiers,
                    });
                }
            }
            return;
        }
        if self.browser.moved_at.is_some_and(|at| at.elapsed() < MOVE_EVERY / 2) {
            return;
        }
        self.browser.moved_at = Some(Instant::now());
        let name = if self.browser.held & 1 != 0 {
            "left"
        } else if self.browser.held & 2 != 0 {
            "right"
        } else {
            "middle"
        };
        self.browser_send(Cmd::InputMouse { kind: "moved".into(), x, y, button: name.into(), buttons: self.browser.held, clicks: 0, modifiers });
    }

    fn browser_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some((x, y)) = self.browser_point(event.position, false) else { return };
        // The window says how far the content is to move; the page is told how far to scroll, which is the other way.
        let (dx, dy) = match event.delta {
            ScrollDelta::Pixels(pixels) => (-f32::from(pixels.x), -f32::from(pixels.y)),
            ScrollDelta::Lines(lines) => (-lines.x * WHEEL_LINE, -lines.y * WHEEL_LINE),
        };
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.browser_send(Cmd::InputWheel { x, y, dx: f64::from(dx), dy: f64::from(dy), modifiers: browser_modifiers(&event.modifiers) });
        if self.browser.annotate.is_on() {
            self.annotate_wheeled(cx);
        }
        cx.stop_propagation();
    }

    // ---- the keyboard ---------------------------------------------------------

    /// A key while the page has the keyboard. What the window owns (⌘T, ⌘W, ⌘P, the tabs) is left to the window; ⌘. gives the
    /// keyboard back to the terminal; ⌘L goes to the address; ⌘C, ⌘X and ⌘V go through the clipboard of the window; Escape and
    /// everything else is the page's.
    pub(super) fn browser_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A blank page of the pictures with the start page on it: the arrows walk its rows and a letter begins an address, as on the person's own pages.
        if self.browser_start_wanted() && self.browser_start_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let modifiers = keystroke.modifiers;
        if self.browser.inspect_mode && key == "escape" {
            self.browser.inspect_mode = false;
            self.browser.inspect_hover = None;
            self.browser.said = None;
            browser::viewer::cursio_log("inspect_key: escape -> cancel");
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.browser.inspect_mode && key == "enter" && self.browser_inspect_pick_current(cx) {
            cx.stop_propagation();
            return;
        }
        if self.browser.pick.is_on() && key == "escape" {
            self.browser_area_cancel(cx);
            cx.stop_propagation();
            return;
        }
        if key == "escape" && self.annotate_escape(cx) {
            cx.stop_propagation();
            return;
        }
        // While the picker is on the page is given no key of the person's: it is a picker. The window's own keys (the ones with the secondary
        // modifier) are what they always are.
        if self.browser.annotate.is_on() && !crate::keymap::windows::secondary(&modifiers) {
            cx.stop_propagation();
            return;
        }
        if crate::keymap::windows::secondary(&modifiers) {
            let pc = crate::keymap::windows::windows_keys();
            let layout = crate::keymap::live::layout();
            match page_key(pc, layout.as_deref(), key, &modifiers) {
                Some(PageKey::ToTerminal) => self.browser_hands_back(window, cx),
                Some(PageKey::Address) => self.browser_edit_address(window, cx),
                Some(PageKey::Reload) => self.browser_send(Cmd::Reload),
                Some(PageKey::HardReload) => self.browser_send(Cmd::HardReload),
                Some(PageKey::Back) => self.browser_send(Cmd::Back),
                Some(PageKey::Forward) => self.browser_send(Cmd::Forward),
                Some(PageKey::Paste) => match cx.read_from_clipboard().and_then(|item| item.text()) {
                    Some(text) if !text.is_empty() => self.browser_send(Cmd::InputText { text }),
                    _ => {}
                },
                Some(which @ (PageKey::Copy | PageKey::Cut)) => self.browser_send(Cmd::InputCopy { cut: which == PageKey::Cut }),
                // What a text field has, and a page with one. The page's own editor answers a PC's Control with the key as it came; a Mac's Command is told by name
                // what to do (`stream::editing`).
                Some(PageKey::Edit) => {
                    self.browser_strike(&Strike {
                        key,
                        text: None,
                        ctrl: modifiers.control,
                        alt: modifiers.alt,
                        shift: modifiers.shift,
                        cmd: !pc,
                        repeat: event.is_held,
                    });
                }
                None => return,
            }
            cx.stop_propagation();
            return;
        }
        // Tab and Shift-Tab are the page's; Control-Tab moves between the window's tabs.
        if modifiers.control && key == "tab" {
            return;
        }
        let strike = Strike {
            key,
            text: keystroke.key_char.as_deref(),
            ctrl: modifiers.control,
            alt: modifiers.alt,
            shift: modifiers.shift,
            cmd: false,
            repeat: event.is_held,
        };
        if self.browser_strike(&strike) {
            cx.stop_propagation();
        }
    }

    /// What a key is to the page, sent. It is false when there is no page to send it to.
    fn browser_strike(&self, strike: &Strike) -> bool {
        let Conn::Live(live) = &self.browser.conn else { return false };
        match stream::typing(strike) {
            Typing::Keys(keys) => {
                for key in keys {
                    live.send(Cmd::InputKey {
                        kind: key.kind.to_string(),
                        key: key.key,
                        code: key.code,
                        vk: key.vk,
                        text: key.text,
                        modifiers: key.modifiers,
                        commands: key.commands.into_iter().map(str::to_string).collect(),
                        repeat: key.repeat,
                    });
                }
            }
            Typing::Insert(text) => live.send(Cmd::InputText { text }),
            Typing::Nothing => {}
        }
        true
    }

    /// Text as an input method would type it (the scripted runs' `type`): into the address bar or the find card's field when the keyboard
    /// is there, or into the page. It is false when the keyboard is in none of them.
    pub(super) fn browser_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(field) = self.browser.field.clone()
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
            return true;
        }
        if self.native_find_type(text, window, cx) || self.width_type(text, window, cx) {
            return true;
        }
        if !self.browser.focus.is_focused(window) {
            return false;
        }
        for ch in text.chars() {
            let one = ch.to_string();
            let named = match ch {
                '\n' | '\r' => Some("enter"),
                '\t' => Some("tab"),
                ' ' => Some("space"),
                _ => None,
            };
            let lower = ch.to_lowercase().to_string();
            self.browser_strike(&Strike {
                key: named.unwrap_or(&lower),
                text: Some(&one),
                shift: ch.is_uppercase(),
                ..Strike::default()
            });
        }
        true
    }

    // ---- drawing --------------------------------------------------------------

    /// What stands under the head of a pane of the Browser: the page with its strip of pages and the line of what the agent does, or the block that says why there is
    /// none, and the line at the foot.
    pub(super) fn browser_body(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if let Some(native) = self.native_body(cx) {
            return native;
        }
        let theme = self.theme;
        // The pane is a page of its own, not a row of a list: the block takes the room that is left under the head and
        // above the line of how things stand, and has its words in the middle of it.
        let block = |phase: Phase, title: String| state_block(phase, Room::Page, title, &theme);
        #[inline(never)]
        fn page(block: controls::StateBlock) -> gpui_kit::AnyElement {
            div().flex_1().min_h_0().flex().flex_col().child(block).into_any_element()
        }
        // The keyboard of a pane of the Browser is on the page's handle from the moment the pane is made (`make_browser`), and only the live page draws that handle. Where there is
        // no page the block that says why holds it instead: a handle that no element of the frame has leaves the path of the keyboard through the window empty, and every key of the
        // window (Cmd D, Cmd T, Cmd W) is heard by nothing until a click puts the keyboard somewhere else (`seat_tests`).
        let seat = || div().flex_1().min_h_0().flex().flex_col().track_focus(&self.browser.focus);
        // A failure of the browser always has the line that says why under its sentence, and the button that asks again.
        let again = |start: bool, cx: &mut Context<Self>| {
            Way::retry("browser-try-again", cx.listener(move |this, _: &ClickEvent, _, cx| this.browser_begin(start, cx)))
        };
        let mono = SharedString::from(self.config.font.family.clone());
        let driving = self.browser.agent.busy
            || self.browser.agent.lines.last().is_some_and(|(_, at)| at.elapsed() < DRIVING_FOR);
        match &self.browser.conn {
            Conn::NoBrowser(standing) => seat()
                .child(page(self.no_browser_block(standing, cx)))
                .child(self.browser_status(cx))
                .into_any_element(),
            Conn::Failed(why) => seat()
                .children(self.browser_remote_ports_bar(cx))
                .children(self.browser_local_ports_bar(cx))
                .child(page(
                    StateBlock::failed(Room::Page, tr!("The browser did not open"), Why::said(why, mono), again(true, cx), &theme)
                        .named("state-browser-failed"),
                ))
                .child(self.browser_status(cx))
                .into_any_element(),
            Conn::Disconnected => seat()
                .children(self.browser_remote_ports_bar(cx))
                .children(self.browser_local_ports_bar(cx))
                .child(page(
                    StateBlock::failed(Room::Page, tr!("The browser stopped"), Why::plain(tr!(BROWSER_STOPPED)), again(true, cx), &theme)
                        .named("state-browser-stopped"),
                ))
                .child(self.browser_status(cx))
                .into_any_element(),
            Conn::Starting => seat()
                .child(page(block(Phase::Loading, tr!("Looking for the browser\u{2026}").to_string())))
                .child(self.browser_status(cx))
                .into_any_element(),
            Conn::Off | Conn::Idle => {
                // Where there is a server or a page to go to, the start page stands in the room, and the strips of ports, which said the same servers, are not drawn over it.
                if let Some(start) = self.browser_start(cx) {
                    return seat()
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if this.browser_start_key(event, window, cx) {
                                cx.stop_propagation();
                            }
                        }))
                        .child(start)
                        .child(self.browser_status(cx))
                        .into_any_element();
                }
                let has_local_port = !self.browser_local_ports(cx).is_empty();
                let how = if self.machine.is_some() {
                    tr!("Type an address above, or localhost:PORT to forward it")
                } else if has_local_port {
                    tr!("Type an address or click a port above")
                } else {
                    tr!("Type an address above, or let an agent open one")
                };
                seat()
                    .children(self.browser_remote_ports_bar(cx))
                    .children(self.browser_local_ports_bar(cx))
                    // Two lines and no picture, as the empty room of a Thread says its words (b2357): the head over it has the globe already.
                    .child(page(block(Phase::Empty, tr!("Open a page").to_string()).hint(how).named("state-browser-idle")))
                    .child(self.browser_status(cx))
                    .into_any_element()
            }
            Conn::Live(_) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                // The servers of a Computer stand in the room of a blank page when it has that (`start.rs`), and are not said twice.
                .children(if self.browser_start_shows(cx) { None } else { self.browser_remote_ports_bar(cx) })
                .children(self.native_source_bar(cx))
                .children(self.browser_tabs(cx))
                .child(self.browser_page(cx))
                .children(self.browser_agent(driving, cx))
                .child(self.browser_status(cx))
                .into_any_element(),
        }
    }

    /// A key that comes up to a pane of the Browser, from the page or the address that has the keyboard: Enter picks the element that is looked at, Esc ends a pick
    /// (a pane that has no page stays: it is closed as any pane is), and the keys of the page that are the window's go where they go.
    pub(super) fn browser_pane_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if key == "enter" && self.browser.inspect_mode && !self.browser_address_has_keyboard(window, cx) && self.browser_inspect_pick_current(cx) {
            cx.stop_propagation();
            return;
        }
        if key == "escape" && !self.browser_address_has_keyboard(window, cx) {
            if self.browser.inspect_mode {
                self.browser.inspect_mode = false;
                self.browser.inspect_hover = None;
                self.browser.said = None;
                browser::viewer::cursio_log("inspect_key: escape -> cancel");
                cx.stop_propagation();
                cx.notify();
                return;
            } else if self.browser.pick.is_on() {
                self.browser_area_cancel(cx);
                cx.stop_propagation();
                return;
            } else if self.annotate_escape(cx) {
                cx.stop_propagation();
                return;
            }
        }
        if crate::keymap::windows::secondary(&event.keystroke.modifiers) && !self.browser_address_has_keyboard(window, cx) && self.browser_has_keyboard(window) {
            let layout = crate::keymap::live::layout();
            let pc = crate::keymap::windows::windows_keys();
            match page_key(pc, layout.as_deref(), event.keystroke.key.as_str(), &event.keystroke.modifiers) {
                Some(PageKey::Address) => {
                    self.browser_edit_address(window, cx);
                    cx.stop_propagation();
                }
                Some(PageKey::ToTerminal) => {
                    self.browser_hands_back(window, cx);
                    cx.stop_propagation();
                }
                _ => {}
            }
        }
    }

    /// 1-click `Open in the Browser` strip for remote dev server ports and configured forwards.
    fn browser_remote_ports_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let ports = self.browser_remote_ports(cx);
        if ports.is_empty() {
            return None;
        }
        let theme = self.theme;
        let first_remote = ports[0].remote;
        // A forward that gave up for a login that a person has to make has a sign-in beside its chip, where the file has the line to type: the same `Set up in a Terminal tab` as the Computers page's.
        let can_sign_in = self.machine.as_deref().is_some_and(|name| self.has_setup_line(name));
        Some(
            div()
                .flex_none()
                .px(px(8.0))
                .py(px(4.0))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .child(probe::named(
                    controls::chip("browser-open-in-panel", tr_f!("Open in Browser (:{first_remote})", first_remote = first_remote), theme)
                        .bright(true)
                        .tooltip(widgets::tip(
                            tr!("Open in Browser"),
                            Some(tr!("Opens the remote port here")),
                            None,
                            theme,
                        ))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.browser_open_remote_port(first_remote, window, cx);
                        })),
                    || "browser-open-in-panel".to_string(),
                ))
                .children(ports.into_iter().flat_map(|entry| {
                    let remote = entry.remote;
                    let listening = matches!(entry.state, Some(crate::forward::State::Listening));
                    let sign_in = entry.local.filter(|_| can_sign_in && entry.state.as_ref().is_some_and(crate::forward::State::asks_a_login));
                    let text = match (&entry.label, entry.local) {
                        (Some(label), Some(local)) if local != remote => format!(":{remote} \u{2192} :{local} ({label})"),
                        (Some(label), _) => format!(":{remote} ({label})"),
                        (None, Some(local)) if local != remote => format!(":{remote} \u{2192} :{local}"),
                        (None, _) => format!(":{remote}"),
                    };
                    let tip_detail = match entry.local {
                        Some(local) => format!("http://127.0.0.1:{local} \u{2190} 127.0.0.1:{remote}"),
                        None => tr_f!("Forwards 127.0.0.1:{remote} over SSH and opens it here", remote = remote),
                    };
                    // What listens is lit with the accent, and what does not is dim: the chip says no more than the port.
                    let chip = controls::chip(("browser-open-port", remote as usize), text, theme);
                    let open = probe::named(
                        // accent: transient — the port chip while it listens
                        (if listening { chip.tint(theme.accent) } else { chip })
                            .tooltip(widgets::tip_with(tr!("Open in Browser").to_string(), tip_detail, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.browser_open_remote_port(remote, window, cx);
                            })),
                        move || format!("browser-open-port-{remote}"),
                    );
                    // The sign-in is for this forward alone: the line is typed into a Terminal tab and the Return is the person's.
                    let set_up = sign_in.map(|local| {
                        probe::named(
                            controls::chip(("browser-set-up-port", remote as usize), tr!("Set up in a Terminal tab"), theme)
                                .tooltip(widgets::tip(tr!("Set up in a Terminal tab"), Some(tr!("Types the ssh line into a new Terminal tab; press Return there.")), None, theme))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.forward_sign_in(local, remote, cx))),
                            move || format!("browser-set-up-port-{remote}"),
                        )
                        .into_any_element()
                    });
                    std::iter::once(open.into_any_element()).chain(set_up)
                })),
        )
    }

    /// 1-click strip for local dev server ports listening in the workspace's terminal panes.
    fn browser_local_ports_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let ports = self.browser_local_ports(cx);
        if ports.is_empty() {
            return None;
        }
        let theme = self.theme;
        let first_port = ports[0];
        Some(
            div()
                .flex_none()
                .px(px(8.0))
                .py(px(4.0))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.0))
                .child(probe::named(
                    controls::chip("browser-open-local-port", tr_f!("Open localhost:{first_port}", first_port = first_port), theme)
                        .bright(true)
                        .tooltip(widgets::tip(tr!("Open local dev server"), None, None, theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.browser_open_url(&format!("http://localhost:{first_port}"), window, cx);
                        })),
                    || "browser-open-local-port".to_string(),
                ))
                .children(ports.into_iter().map(|port| {
                    probe::named(
                        controls::chip(("browser-open-port", port as usize), format!(":{port}"), theme)
                            .tooltip(widgets::tip_with(tr!("Open in Browser").to_string(), format!("http://localhost:{port}"), theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.browser_open_url(&format!("http://localhost:{port}"), window, cx);
                            })),
                        move || format!("browser-open-port-{port}"),
                    )
                })),
        )
    }

    /// The arrows of the bar: back, forward, and reload (stop while the page loads), in the quiet ink of the frame that the buttons of a Thread's head wear (b2357); one that has nothing to do is in the ink
    /// of the head's other tools that are off (`annotating::off_ink`), which the faintest words' ink is not: that stands as near the ink at rest as to read as ready. They are the first
    /// part of the bar, and the head draws them only with the pointer on it, while the address is typed in and while a menu of the head is open (`pane::BrowserHead`): at rest the head
    /// is the tile and the address, and the address stands where the first arrow comes.
    fn browser_arrows(&self, live: bool, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let loading = live && self.browser.at.loading;
        let can = self.arrows_can();
        let reload = if loading {
            probe::named(
                controls::icon_button("browser-reload", assets::CLOSE, theme)
                    .chrome()
                    .tooltip(widgets::tip(tr!("Stop loading"), None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.browser_send(Cmd::InputStop))),
                || "browser-reload".to_string(),
            )
        } else {
            probe::named(
                controls::icon_button("browser-reload", assets::RELOAD, theme)
                    .chrome()
                    .disabled(!can.reload)
                    .when(!can.reload, |button| button.ink(annotating::off_ink(&theme)))
                    .tooltip(widgets::tip(tr!("Reload"), None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                        if can.reload {
                            this.browser_send(Cmd::Reload);
                        }
                    })),
                || "browser-reload".to_string(),
            )
        };
        vec![
            probe::named(
                controls::icon_button("browser-back", assets::ARROW_LEFT, theme)
                    .chrome()
                    .disabled(!can.back)
                    .when(!can.back, |button| button.ink(annotating::off_ink(&theme)))
                    .tooltip(widgets::tip(tr!("Back"), None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                        if can.back {
                            this.browser_send(Cmd::Back);
                        }
                    })),
                || "browser-back".to_string(),
            )
            .into_any_element(),
            probe::named(
                controls::icon_button("browser-forward", assets::ARROW_RIGHT, theme)
                    .chrome()
                    .disabled(!can.forward)
                    .when(!can.forward, |button| button.ink(annotating::off_ink(&theme)))
                    .tooltip(widgets::tip(tr!("Forward"), None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                        if can.forward {
                            this.browser_send(Cmd::Forward);
                        }
                    })),
                || "browser-forward".to_string(),
            )
            .into_any_element(),
            reload.into_any_element(),
        ]
    }

    /// What the arrows can do for the page in front: the person's own pages say what is behind and ahead of the page, and the arrows of a pane that shows the agent's pictures stay lit
    /// as they were (`native_pane::arrows_for`).
    fn arrows_can(&self) -> native_pane::Arrows {
        native_pane::arrows_for(!self.native_person(), self.native_tab().map(|tab| &tab.page))
    }

    /// The address in the bar: a field, drawn as one at rest (the well and its edge, as every field of the window is) and with the keyed edge while it is typed in (`editing`), in the one box, so that
    /// the text stands at the same place in both and nothing moves when it takes the keyboard (b4646: a box that takes input is drawn as a box). The one field is in one place: a bar that is not the one
    /// that draws the page, in a tab that has two panes of the Browser, only says the address.
    fn browser_address(&self, editing: bool, loading: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (address, host) = address_inks(&self.browser.at.url);
        probe::named(
            controls::field_well(&theme, if editing { FieldState::Focused } else { FieldState::Rest })
                .id("browser-url")
                .flex_1()
                .min_w_0()
                .px(px(design::SM))
                .gap(px(design::SM))
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        // A click in a bar that is being typed in is the text's, to put the caret.
                        if !this.browser.field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) {
                            this.browser_edit_address(window, cx);
                            cx.stop_propagation();
                        }
                    }),
                )
                .child(match (&self.browser.field, editing) {
                    (Some(field), true) => div()
                        .flex_1()
                        .min_w_0()
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.browser_address_key(event, window, cx)))
                        .child(field.clone())
                        .into_any_element(),
                    // The words start at the left of the box at rest as they do while it is typed in, as a field's do: the box is in the middle of the head, its words are not.
                    _ => div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(theme.text_faint)
                        .child(if address.is_empty() { SharedString::from(tr!("Search or type an address")).into_any_element() } else { address_text(&address, host, &theme) })
                        .into_any_element(),
                })
                // The card of rows that typing makes hangs from the bottom edge of this box, as wide as it (`native_suggest_anchor`).
                .children(editing.then(|| self.native_suggest_anchor()))
                // While the page loads the foot of the address says so (`loading_bar`); the line takes no room and no click.
                .when(loading, |well| well.child(loading_bar::bar(&theme))),
            || "browser-url".to_string(),
        )
    }

    /// The tools of the bar, in the box that comes and goes with the head (`pane_view::with_head`): the buttons that read the page for an agent and the one that opens it outside. The
    /// page's `...` is not here: the head has ONE `...`, the pane's, which has the page's lines first (`page_menu_groups`). `head` is the group of the head's band (the empty group
    /// where the head is held open).
    fn browser_tools(&self, pane: PaneId, head: SharedString, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The person's own pages have the pick of an element and the menu; the two that read the agent's pictures (the inspector, the area) are for the pictures.
        let pictures = !self.native_person();
        // The tools come with the pointer on the head, as the parts of a Thread's head do, and stay drawn while a way of picking is on (it is what the page is doing)
        // and where the head waits for no group (a menu of the pane is open and the pointer is on that).
        let kept = head.is_empty() || self.browser.annotate.is_on() || self.browser.inspect_mode || self.browser.pick.is_on();
        let row = div()
            .id(("browser-tools", pane))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(crate::design::rhythm::BETWEEN_BUTTONS))
            .child(self.browser_annotate_button(cx))
            .children(pictures.then(|| {
                self.browser_mode_button(
                    "browser-inspect",
                    assets::SCAN,
                    inspect_state(
                        &self.browser.conn,
                        &self.browser.at,
                        self.browser.pending.as_deref(),
                        self.browser.inspect_mode,
                    ),
                    (tr!(INSPECT_HELP.0), tr!(INSPECT_HELP.1)),
                    |this, window, cx| this.toggle_browser_inspect(window, cx),
                    cx,
                )
            }))
            .children((pictures || cfg!(target_os = "macos")).then(|| {
                self.browser_mode_button(
                    "browser-area-shot",
                    assets::MAXIMIZE,
                    if self.browser.pick.is_on() { InspectState::On } else { InspectState::Ready },
                    (tr!(AREA_HELP.0), tr!(AREA_HELP.1)),
                    |this, window, cx| this.toggle_browser_area(window, cx),
                    cx,
                )
            }))
            // The way out when a page asks for what this browser has not (a passkey, a security key, a saved password): the block cannot see that a page
            // asked and was refused (`t3` of `build97_p3_threads_browser_computers`), so the way to the person's own browser is on every page that has an address.
            .children(external_page(&self.browser.at.url).filter(|_| !self.native_person()).map(|_| {
                probe::named(
                    controls::icon_button("browser-open-outside", assets::OPEN, theme)
                        .chrome()
                        .tooltip(widgets::tip(tr!("Open this page in your browser"), Some(tr!("Where your passkeys, security keys and saved passwords work")), None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.browser_open_page_outside(cx))),
                    || "browser-open-outside".to_string(),
                )
            }));
        super::pane_view::seen(super::pane_view::with_head(row, &head, kept))
    }

    /// The card over the foot of the page that says what this block cannot do and offers the person's own browser: the page asked for a passkey or a
    /// security key (the browser told the window, `Header::Passkey`). It stays while that page is the one shown, until it is dismissed.
    fn browser_passkey_card(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.browser.passkey.as_deref().filter(|url| *url == self.browser.at.url)?;
        let theme = self.theme;
        Some(probe::named(
            div()
                .id("browser-passkey-card")
                .absolute()
                .bottom(px(10.0))
                .left(px(12.0))
                .right(px(12.0))
                .px(px(12.0))
                .py(px(7.0))
                .shaped(Form::Control)
                .tone(&theme, Tone::Floating)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .text_size(px(12.0))
                .text_color(theme.text)
                .child(div().flex_1().min_w_0().child(tr!("Passkeys and security keys do not work in this block")))
                .child(probe::named(
                    controls::chip("browser-passkey-open", tr!("Open in your browser"), theme)
                        .bright(true)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.browser_open_page_outside(cx))),
                    || "browser-passkey-open".to_string(),
                ))
                .child(probe::named(
                    controls::icon_button("browser-passkey-dismiss", assets::CLOSE, theme)
                        .tooltip(widgets::tip(tr!("Dismiss"), None, None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.browser_passkey_dismiss(cx))),
                    || "browser-passkey-dismiss".to_string(),
                )),
            || "browser-passkey-card".to_string(),
        ))
    }

    /// The card is closed, and not drawn again for that page.
    fn browser_passkey_dismiss(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.browser.passkey.take() {
            self.browser.passkey_dismissed.push(url);
            if self.browser.passkey_dismissed.len() > PASSKEY_DISMISSED {
                self.browser.passkey_dismissed.remove(0);
            }
        }
        cx.notify();
    }

    /// `Open this page in your browser`: the page that the block shows goes to the person's own browser. Only an address that `external_page` takes goes (`page_doors_tests`
    /// names this door); for any other page nothing happens.
    fn browser_open_page_outside(&self, cx: &mut Context<Self>) {
        if let Some(url) = external_page(&self.browser.at.url) {
            cx.open_url(&url);
        }
    }

    /// An icon button of the address bar that switches a way of picking something on the page (Inspect, Area): lit in the tone of a
    /// choice that is made while it is on, and dim when it waits for a page. A script clicks it by `slug`.
    fn browser_mode_button(
        &self,
        slug: &'static str,
        icon: &'static str,
        state: InspectState,
        help: (&'static str, &'static str),
        click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let (colour, help) = inspect_button_look(state, help, &theme);
        let tip = widgets::tip(help.0, Some(help.1), None, theme);
        let on_click = cx.listener(move |this, _: &ClickEvent, window, cx| click(this, window, cx));
        match state {
            InspectState::Ready | InspectState::On => probe::named(
                controls::icon_button(slug, icon, theme)
                    .chrome()
                    .selected(state == InspectState::On)
                    .tooltip(tip)
                    .on_click(on_click),
                move || slug.to_string(),
            )
            .into_any_element(),
            InspectState::NeedsPage => {
                let anchor = widgets::Anchor::default();
                let mut el = div()
                    .id(slug)
                    .size(px(controls::ICON_BUTTON))
                    .flex_none()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .lit(&theme, Lit::IconButton)
                    .on_click(on_click);
                anchor.hang(el.interactivity(), tip);
                probe::named(
                    el.child(glyph(icon, controls::ICON, colour)).child(anchor.mark()),
                    move || slug.to_string(),
                )
                .into_any_element()
            }
        }
    }

    #[cfg(all(test, feature = "offscreen"))]
    fn browser_inspect_look(&self) -> (InspectState, Hsla, (&'static str, &'static str)) {
        let state = inspect_state(
            &self.browser.conn,
            &self.browser.at,
            self.browser.pending.as_deref(),
            self.browser.inspect_mode,
        );
        let (colour, help) = inspect_button_look(state, INSPECT_HELP, &self.theme);
        (state, colour, help)
    }

    /// The tabs of the browser as small chips: one is shown, a click on another shows it, its cross closes it, and the plus opens a
    /// new one. None where there is one tab and nothing else to say (`strip_wanted`): the head's address says the page, and the plus is in the head's right group.
    fn browser_tabs(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !strip_wanted(self.browser.tabs.len(), false) {
            return None;
        }
        let theme = self.theme;
        let names = tab_chip::Names { chip: "browser-tab", close: "browser-tab-close" };
        let chips = self
            .browser
            .tabs
            .iter()
            .map(|tab| {
                let n = tab.n;
                tab_chip::tab_chip(
                    names,
                    n,
                    &tab_label(tab),
                    tab.current,
                    theme,
                    cx.listener(move |this, _: &ClickEvent, _, _| this.browser_send(Cmd::Tab { index: n })),
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.browser_send(Cmd::CloseTab { index: Some(n) });
                        cx.stop_propagation();
                    }),
                )
            })
            .collect();
        let front = self.browser.tabs.iter().position(|tab| tab.current);
        Some(div()
            .flex_none()
            .h(px(tab_chip::TAB_STRIP))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .overflow_hidden()
            .child(self.browser.chips.of("browser-tabs", front, chips))
            .child(self.browser_newtab(None, cx)))
    }

    /// The plus that opens a tab of the browser and puts the keyboard in the address. It stands at the end of the strip, and where the strip is not drawn (`strip_wanted`) it stands at
    /// the front of the head's right group (`group` is the group of the head's band, which brings its picture with the pointer, as the head's own buttons come).
    fn browser_newtab(&self, group: Option<SharedString>, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let button = controls::icon_button("browser-newtab", assets::PLUS, theme)
            .tooltip(widgets::tip(tr!("New tab"), None, None, theme))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.browser_send(Cmd::NewTab { url: None });
                this.browser_edit_address(window, cx);
            }));
        probe::named(
            match group {
                Some(group) => button.chrome().shown_with(group),
                None => button,
            },
            || "browser-newtab".to_string(),
        )
    }

    /// Whether the strip of tabs is drawn under the head. The person's own pages (`native_person`) have their own tabs and the chip that goes to the agent's browser; the agent's browser
    /// has the tabs that it said.
    pub(super) fn browser_strip_drawn(&self) -> bool {
        if self.native_person() { self.native_strip_drawn() } else { strip_wanted(self.browser.tabs.len(), false) }
    }

    /// The page: its latest picture, kept whole in the place and the middle of it, with the ring where the agent clicked. While a picture
    /// is drawn the place is a well, so that what is not covered by the picture is a tone and not a line; with no picture (nothing opened
    /// yet, a page that is loading) it is the pane's own ground, as the head is, and not a darker well of another colour (his A1085a). That
    /// the agent is driving is said by the strip under it. Everything the mouse and the keyboard do here goes to the page.
    fn browser_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let blank = area::blank(&self.browser.at);
        let area = self.browser.area.clone();
        let this = cx.weak_entity();
        let (viewport, shot) = match self.frozen_page().or(self.browser.picture.as_ref()) {
            Some(picture) => (Some((picture.vw, picture.vh)), (!blank).then(|| picture.image.clone())),
            None => (None, None),
        };
        let pictured = shot.is_some();
        let ring = self.browser.agent.ring.as_ref().and_then(|(ring, at)| {
            let (_, _, width, height) = area.get();
            let (x, y) = stream::to_panel((ring.x, ring.y), (width, height), viewport?)?;
            let age = at.elapsed();
            let moves = widgets::moves();
            if (moves && age >= RING_FADES) || (!moves && age >= RING_STAYS) {
                return None;
            }
            // Where it is drawn is in the window's own points, as the place for the picture was measured.
            let disc = div()
                .absolute()
                .left(gpui_kit::px(x - 14.0))
                .top(gpui_kit::px(y - 14.0))
                .size(gpui_kit::px(28.0))
                .shaped(Form::Round)
                .border_2()
                // accent: transient — the click ripple ring edge over the browser page
                .border_color(theme.accent)
                // accent: transient — the click ripple ring fill over the browser page
                .bg(theme.accent.opacity(0.18));
            Some(widgets::eased(moves, probe::named(disc, || "browser-ring".to_string()), ("browser-ring", ring.n as usize), RING_FADES, |disc: gpui_kit::Div, done| {
                disc.opacity(1.0 - widgets::settle(done))
            }))
        });
        let inspect_overlay = if self.browser.inspect_mode {
            self.browser.inspect_hover.as_ref().and_then(|hover| {
                let viewport = self.browser_viewport()?;
                let (_, _, area_w, area_h) = self.browser.area.get();
                let (bx, by, bw, bh) = stream::rect_to_panel(hover, (area_w, area_h), viewport)?;
                let label = format!("{} \u{00b7} {:.0}\u{00d7}{:.0}", hover.selector, hover.width, hover.height);
                let label_top = if by >= 24.0 {
                    by - 22.0
                } else {
                    (by + bh + 4.0).min((area_h - 22.0).max(4.0))
                };
                Some(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .child(probe::named(
                            div()
                                .id("browser-inspect-box")
                                .absolute()
                                .left(gpui_kit::px(bx))
                                .top(gpui_kit::px(by))
                                .w(gpui_kit::px(bw))
                                .h(gpui_kit::px(bh))
                                .shaped(Form::Chip)
                                .border_2()
                                // accent: transient — the box under the pointer in inspect mode (edge)
                                .border_color(theme.accent)
                                // accent: transient — the box under the pointer in inspect mode (fill)
                                .bg(theme.accent.opacity(0.20))
                                .child(
                                    div()
                                        .size_full()
                                        .shaped(Form::Chip)
                                        .border_1()
                                        .border_color(theme.on_fill.opacity(0.75)),
                                ),
                            || "browser-inspect-box".to_string(),
                        ))
                        .child(probe::named(
                            div()
                                .id("browser-inspect-label")
                                .absolute()
                                .left(gpui_kit::px(bx.clamp(6.0, (area_w - 120.0).max(6.0))))
                                .top(gpui_kit::px(label_top))
                                .max_w(gpui_kit::px((area_w - 12.0).max(120.0)))
                                .px(px(6.0))
                                .py(px(2.0))
                                .shaped(Form::Chip)
                                .border_1()
                                .border_color(theme.on_fill.opacity(0.35))
                                // accent: transient — the label on the inspect box over the browser page
                                .bg(theme.accent)
                                .text_size(px(10.5))
                                .font_weight(crate::theme::medium())
                                .text_color(theme.on_fill)
                                .truncate()
                                .child(SharedString::from(label)),
                            || "browser-inspect-label".to_string(),
                        )),
                )
            })
        } else {
            None
        };
        let cursor = self.browser.cursor.as_str();
        probe::named(
            div()
                .id("browser-page")
                .flex_1()
                .min_h_0()
                .relative()
                .overflow_hidden()
                .when(pictured, |page| page.tone(&theme, Tone::Sunken))
                .when(self.browser.inspect_mode || self.browser.pick.is_on() || cursor == "pointer", |page| page.cursor_pointer())
                .when(!self.browser.inspect_mode && !self.browser.pick.is_on() && cursor == "text", |page| page.cursor_text())
                .when(!self.browser.inspect_mode && !self.browser.pick.is_on() && cursor == "grab", |page| page.cursor_grab())
                .when(self.browser.annotate.is_on(), |page| page.cursor_crosshair())
                .track_focus(&self.browser.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.browser_key(event, window, cx)))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, window, cx| this.browser_mouse_down(event, window, cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(|this, event: &MouseDownEvent, window, cx| this.browser_mouse_down(event, window, cx)))
                .on_mouse_down(MouseButton::Middle, cx.listener(|this, event: &MouseDownEvent, window, cx| this.browser_mouse_down(event, window, cx)))
                .on_mouse_up(MouseButton::Left, cx.listener(|this, event: &MouseUpEvent, _, cx| this.browser_mouse_up(event, cx)))
                .on_mouse_up(MouseButton::Right, cx.listener(|this, event: &MouseUpEvent, _, cx| this.browser_mouse_up(event, cx)))
                .on_mouse_up(MouseButton::Middle, cx.listener(|this, event: &MouseUpEvent, _, cx| this.browser_mouse_up(event, cx)))
                // The back and forward buttons of a mouse do what the toolbar's arrows do, over the page: the window's own Back and Forward (`nav_history.rs`) are not
                // asked too, so one press is one step of the page.
                .on_mouse_down(
                    MouseButton::Navigate(gpui_kit::NavigationDirection::Back),
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        this.browser_navigate(event.button);
                        cx.stop_propagation();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Navigate(gpui_kit::NavigationDirection::Forward),
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        this.browser_navigate(event.button);
                        cx.stop_propagation();
                    }),
                )
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    if !this.browser_area_move(event, cx) {
                        if this.browser.held != 0 {
                            this.browser_drag(event);
                        } else {
                            this.browser_hover(event);
                        }
                    }
                }))
                // A rectangle that is dragged out of the page is let go of where the pointer came out of it.
                .on_mouse_up_out(MouseButton::Left, cx.listener(|this, event: &MouseUpEvent, _, cx| this.browser_area_release(event, cx)))
                .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| this.browser_wheel(event, cx)))
                .child(
                    canvas(move |bounds, _, cx| {
                        let now = (
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        );
                        let before = area.replace(now);
                        // The page's window follows the size of its place (`browser_size`, which runs with each frame): a place
                        // that changed by itself (the agent's strip came or went, the panel was dragged) asks for one more
                        // frame, or the page would keep the size it was asked for until something else drew.
                        if (now.2 - before.2).abs() >= 1.0 || (now.3 - before.3).abs() >= 1.0 {
                            let this = this.clone();
                            cx.defer(move |cx| {
                                this.update(cx, |this, cx| {
                                    this.browser_size(cx);
                                    cx.notify();
                                })
                                .ok();
                            });
                        }
                    }, |_, _, _, _| {})
                    .absolute()
                    .size_full(),
                )
                .children(shot.map(|image| {
                    img(ImageSource::Render(image)).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Contain)
                }))
                .when(!pictured, |page| {
                    if blank {
                        page.child(self.browser_start(cx).unwrap_or_else(|| {
                            div()
                                .size_full()
                                .flex()
                                .flex_col()
                                .child(
                                    state_block(Phase::Empty, Room::Page, tr!("Open a page"), &theme)
                                        .icon(assets::GLOBE)
                                        .hint(tr!("Type an address above, or let an agent open one")),
                                )
                                .into_any_element()
                        }))
                    } else {
                        page.child(
                            div().size_full().flex().flex_col().child(
                                state_block(Phase::Loading, Room::Page, tr!("Loading the page\u{2026}"), &theme),
                            ),
                        )
                    }
                })
                .when(self.browser.inspect_mode, |page| {
                    page.child(browser_banner(
                        "browser-inspect-banner",
                        tr!("Click an element to add it to the prompt (Esc cancels)"),
                        &theme,
                    ))
                })
                .when(self.browser.annotate.is_on(), |page| page.child(self.browser_annotate_hint()))
                .when(self.browser.pick.is_on() && self.frozen_page().is_none(), |page| {
                    page.child(browser_banner(
                        "browser-area-banner",
                        tr!("Drag over the page to add that part to the prompt (Esc cancels)"),
                        &theme,
                    ))
                })
                .children(self.browser_passkey_card(cx))
                .children(self.browser.pick.rect().map(|(x, y, width, height)| {
                    // Where the rectangle is dragged: in the page's own points, as the place for the picture was measured.
                    probe::named(
                        div()
                            .id("browser-area-rect")
                            .absolute()
                            .left(gpui_kit::px(x))
                            .top(gpui_kit::px(y))
                            .w(gpui_kit::px(width))
                            .h(gpui_kit::px(height))
                            .border_1()
                            // accent: transient — the box being drawn over the browser page (edge)
                            .border_color(theme.accent)
                            // accent: transient — the box being drawn over the browser page (fill)
                            .bg(theme.accent.opacity(0.14)),
                        || "browser-area-rect".to_string(),
                    )
                }))
                .children(inspect_overlay)
                .children(self.browser_annotate_overlay(cx))
                .children(ring),
            || "browser-page".to_string(),
        )
    }

    /// What the agent did last, and who has control of the browser: one quiet line at rest, and while the agent is driving the
    /// strip grows to the three things it did last (the newest at the bottom, fading as they age), with a pulse on the newest and
    /// **Take over** (`"browser-take-over"`) at the right. While the person holds the control lease, the strip shows what the agent
    /// did (including `"waited: you have control"`) above `"You have control"` with **Hand back** (`"browser-hand-back"`).
    #[inline(never)]
    fn browser_agent(&self, driving: bool, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        #[inline(never)]
        fn driving_dot(theme: &Theme, active: bool) -> gpui_kit::AnyElement {
            if active {
                widgets::breathing(widgets::dot(theme.working(), 6.0), "browser-driving")
            } else {
                widgets::dot(theme.text_faint, 6.0).into_any_element()
            }
        }

        let theme = self.theme;
        let taken_over = self.browser.agent.taken_over;
        let driving = driving && !taken_over;
        let lines = &self.browser.agent.lines;
        let moves = widgets::moves();
        let take_over_btn = || {
            probe::named(
                div()
                    .id("browser-take-over")
                    .flex_none()
                    .px(px(6.0))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .text_color(theme.text_dim)
                    .lit(&theme, Lit::Chip)
                    .tooltip(widgets::tip(
                        tr!("Take over browser control"),
                        Some(tr!("Pauses the agent's browser actions while you use the page")),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.browser_take_over(cx);
                        this.native_took_over(window, cx);
                    }))
                    .child(tr!("Take over")),
                || "browser-take-over".to_string(),
            )
            .into_any_element()
        };
        let hand_back_btn = || {
            probe::named(
                div()
                    .id("browser-hand-back")
                    .flex_none()
                    .px(px(6.0))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .font_weight(crate::theme::medium())
                    .text_color(theme.text)
                    .selected_tone(&theme, Tone::Raised)
                    .lit(&theme, Lit::Chip)
                    .tooltip(widgets::tip(
                        tr!("Hand control back to the agent"),
                        Some(tr!("Lets the agent drive the browser again")),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.browser_hand_back(window, cx);
                    }))
                    .child(tr!("Hand back")),
                || "browser-hand-back".to_string(),
            )
            .into_any_element()
        };
        let line = |dot: gpui_kit::AnyElement, ink: Hsla, text: SharedString, at: Option<Instant>, action: Option<gpui_kit::AnyElement>| {
            div()
                .flex()
                .items_center()
                .gap(px(design::SM))
                .text_size(px(11.0))
                .text_color(ink)
                .child(dot)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .opacity(match at {
                            Some(at) if moves => line_opacity(at.elapsed()),
                            _ => 1.0,
                        })
                        .child(text),
                )
                .children(action)
        };
        if taken_over {
            let shown = lines.len().saturating_sub(2);
            Some(probe::named(
                div()
                    .id("browser-agent")
                    .flex_none()
                    .px(px(design::MD))
                    .py(px(design::XS))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .children(lines.iter().skip(shown).map(|(text, at)| {
                        line(
                            widgets::dot(theme.text_faint, 6.0).into_any_element(),
                            theme.text_dim,
                            SharedString::from(text.clone()),
                            Some(*at),
                            None,
                        )
                    }))
                    .child(line(
                        widgets::dot(theme.text_dim, 6.0).into_any_element(),
                        theme.text,
                        tr!("You have control").into(),
                        None,
                        Some(hand_back_btn()),
                    )),
                || "browser-agent".to_string(),
            ))
        } else {
            let shown = lines.len().saturating_sub(if driving { 3 } else { 1 });
            let newest = lines.len().saturating_sub(1);
            Some(probe::named(
                div()
                    .id("browser-agent")
                    .flex_none()
                    .px(px(design::MD))
                    .py(px(design::XS))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .children(lines.iter().enumerate().skip(shown).map(|(ix, (text, at))| {
                        let last = ix == newest;
                        let dot = driving_dot(&theme, driving && last);
                        line(
                            dot,
                            theme.text_dim,
                            SharedString::from(text.clone()),
                            Some(*at),
                            last.then(take_over_btn),
                        )
                    }))
                    .when(lines.is_empty(), |strip| {
                        let dot = driving_dot(&theme, driving);
                        strip.child(line(dot, theme.text_dim, tr!("The agent is driving").into(), None, Some(take_over_btn())))
                    }),
                || "browser-agent".to_string(),
            ))
        }
    }

    /// What the foot says of a notice, and what kind it is: what was said and is not older than `SAID_FOR`, and while the picker of an element is on, what to do after what it said
    /// at its start has outlived that (the page of a person's own has no pill of keys over it, so the foot is where the words stay, and they are information).
    pub(super) fn browser_foot(&self) -> Option<(String, Notice)> {
        let fresh = self.browser.said.as_ref().filter(|(_, at)| at.elapsed() < SAID_FOR).map(|(text, _)| (text.clone(), self.browser.said_kind));
        fresh.or_else(|| self.browser.annotate.is_on().then(|| (annotating::on_foot(self.annotate_thread().is_some()).to_string(), Notice::Info)))
    }

    /// The line at the foot: how the page stands (or what the browser refused), and the errors of the page.
    fn browser_status(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let foot = self.browser_foot();
        let kind = foot.as_ref().map(|(_, kind)| *kind);
        let said = foot.map(|(text, _)| text);
        let at = &self.browser.at;
        let title = at.title.trim();
        let standing = match (&said, at.loading) {
            (Some(text), _) => text.clone(),
            (None, true) if title.is_empty() => tr!("Loading\u{2026}").to_string(),
            (None, true) => tr_f!("Loading\u{2026} {title}", title = title),
            (None, false) if title.is_empty() => shown_address(&at.url),
            (None, false) => title.to_string(),
        };
        let error_count = if self.native_person() { 0 } else { self.browser.errors.len() };
        let error_label = tr_n!(error_count, "{n} error", "{n} errors");
        div()
            .flex_none()
            .h(px(STATUS_HEIGHT))
            .px(px(design::MD))
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(11.0))
            .child(probe::named(
                div()
                    .id("browser-status")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(kind.map_or(theme.text_faint, |kind| kind.ink(&theme)))
                    .child(SharedString::from(standing)),
                || "browser-status".to_string(),
            ))
            .when(error_count > 0, |row| {
                row.child(probe::named(
                    div()
                        .id("browser-errors")
                        .flex_none()
                        .h(px(18.0))
                        .px(px(6.0))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .shaped(Form::Chip)
                        .cursor_pointer()
                        // The red is in the words and the dot, not in a tile behind them.
                        .text_color(theme.danger)
                        .lit_shaped(&theme, Lit::Row)
                        .tooltip(widgets::tip(
                            tr!("Add console errors to the prompt"),
                            None,
                            None,
                            theme,
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.browser_send_errors_to_agent(window, cx);
                        }))
                        .child(widgets::dot(theme.danger, 5.0))
                        .child(SharedString::from(error_label)),
                    || "browser-errors".to_string(),
                ))
            })
    }

    // ---- no browser ------------------------------------------------------------

    /// What the card says where there is no browser to show, by how the browser stands, and the buttons that go with it (the ones of the card in
    /// Settings, so that a person who meets it here has the way out here): a browser that was not found is installed or chosen, one that was chosen
    /// and is not there is chosen again or given up, and where the browser cannot run yet there is the sentence and nothing to press.
    #[inline(never)]
    fn no_browser_block(&self, standing: &browser::Standing, cx: &mut Context<Self>) -> StateBlock {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let choose = cx.listener(|this, _: &ClickEvent, _, cx| this.browser_choose(cx));
        match standing {
            browser::Standing::NotOnThisSystemYet => {
                state_block(Phase::Empty, Room::Page, tr!("The Browser is not on Windows yet"), &theme)
                    .icon(assets::GLOBE)
                    .hint(tr!("It comes in a later build"))
                    .named("state-browser-nobrowser")
            }
            browser::Standing::ChosenMissing { path } => {
                let block = StateBlock::failed(
                    Room::Page,
                    tr!("The browser you chose is not there"),
                    Why::said(&browser::place_of(path), mono),
                    Way::new("browser-choose", tr!("Choose a browser\u{2026}"), choose),
                    &theme,
                );
                // A choice that is the config's own can be taken out here; one that `CURSIO_BROWSER` names is the variable's, and the line says so.
                let block = match self.config.browser_path.is_some() {
                    // (No line under the buttons for it: `Use the one Cursio finds` says that the choice is taken out and Cursio looks by itself, his A1013d.)
                    true => block.also("browser-use-found", tr!("Use the one Cursio finds"), cx.listener(|this, _: &ClickEvent, _, cx| this.browser_write_path(String::new(), cx))),
                    false => block.hint(tr!(NO_BROWSER_VARIABLE)),
                };
                block.named("state-browser-nobrowser")
            }
            _ => StateBlock::failed(
                Room::Page,
                tr!("No browser to show"),
                Why::plain(tr!(NO_BROWSER_LINE)),
                Way::new("browser-install", tr!("Install Chrome"), cx.listener(|_, _: &ClickEvent, _, cx| crate::links::open(browser::CHROME_PAGE, cx))),
                &theme,
            )
            .also("browser-choose", tr!("Choose a browser\u{2026}"), choose)
            .named("state-browser-nobrowser"),
        }
    }

    /// `Choose a browser…`: the system's file picker (a script answers it with `answer_paths`) for a program or, on a Mac, an app, written as the key
    /// `browser_path`.
    fn browser_choose(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr!("Choose").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.browser_write_path(path.to_string_lossy().to_string(), cx));
            }
        })
        .detach();
    }

    /// The key `browser_path` is written (an empty one takes it out), and the card looks for the browser again at once.
    fn browser_write_path(&mut self, path: String, cx: &mut Context<Self>) {
        if let Err(problem) = crate::config_edit::save(&crate::config_edit::Pick::BrowserPath(path).changes()) {
            eprintln!("cursio: {problem}");
            return;
        }
        self.browser_begin(false, cx);
    }

    // ---- for the scripted runs ---------------------------------------------

    /// What the browser shows, in words, for the harness: where it is drawn (the pane that holds the page) when it is.
    pub(super) fn browser_describe(&self, out: &mut String) {
        let browser = &self.browser;
        let remote_ports = self
            .machine
            .as_deref()
            .map(|machine| collect_remote_browser_ports(machine, &[], &self.config.forwards))
            .unwrap_or_default();
        let state = match (&self.machine, &browser.conn) {
            (Some(machine), Conn::Off | Conn::Idle) if remote_ports.is_empty() => {
                format!("the browser of {machine} is not shown yet")
            }
            (_, Conn::Off) => "off".to_string(),
            (_, Conn::Starting) => "starting".to_string(),
            (_, Conn::Idle) => "not running".to_string(),
            (_, Conn::Disconnected) => "disconnected".to_string(),
            (_, Conn::NoBrowser(standing)) => format!("no browser found: {}", standing.sentence()),
            (_, Conn::Live(_)) => "live".to_string(),
            (_, Conn::Failed(why)) => format!("failed: {}", controls::reason_line(why)),
        };
        out.push_str(&format!("browser: {state} (panel {})\n", self.config.browser_panel.word()));
        if let Some(machine) = self.machine.as_deref()
            && !remote_ports.is_empty()
        {
            let items: Vec<String> = remote_ports
                .iter()
                .map(|entry| match entry.local {
                    Some(local) => format!("{}:{local}->{}", machine, entry.remote),
                    None => format!("{}:{}", machine, entry.remote),
                })
                .collect();
            out.push_str(&format!("browser forwards: {}\n", items.join(", ")));
        }
        let (left, top, width, height) = browser.area.get();
        out.push_str(&format!("browser area: {left:.1},{top:.1} {width:.1}x{height:.1}\n"));
        self.native_describe(out);
        if let Some(picture) = &browser.picture {
            out.push_str(&format!(
                "browser frame: {}x{} of a page {}x{} (frame {}), asked {}x{}\n",
                picture.w, picture.h, picture.vw, picture.vh, picture.seq, browser.asked.0, browser.asked.1
            ));
        }
        if matches!(browser.conn, Conn::Live(_)) {
            out.push_str(&format!(
                "browser page: \"{}\" {} (tab {}{})\n",
                browser.at.title,
                browser.at.url,
                browser.at.tab,
                if browser.at.loading { ", loading" } else { "" }
            ));
            let tabs: Vec<String> = browser
                .tabs
                .iter()
                .map(|tab| format!("{} \"{}\"{}", tab.n, tab.title, if tab.current { " *" } else { "" }))
                .collect();
            out.push_str(&format!("browser tabs: {}: {}\n", tabs.len(), tabs.join(", ")));
            let driving = browser.agent.busy || browser.agent.lines.last().is_some_and(|(_, at)| at.elapsed() < DRIVING_FOR);
            let lines: Vec<&str> = browser.agent.lines.iter().map(|(text, _)| text.as_str()).collect();
            out.push_str(&format!(
                "browser agent: {}, {} lines: {}\n",
                if driving { "driving" } else { "quiet" },
                lines.len(),
                lines.join(" | ")
            ));
            if let Some((ring, _)) = &browser.agent.ring {
                out.push_str(&format!("browser ring: {:.0},{:.0} (click {})\n", ring.x, ring.y, ring.n));
            }
            if browser.agent.taken_over {
                out.push_str("browser control: You have control\n");
            }
            out.push_str(&format!("browser cursor: {}\n", browser.cursor));
            out.push_str(&format!("browser keyboard: {}\n", if browser.keys.get() { "page" } else { "elsewhere" }));
        }
        if let Some((text, at)) = &browser.said
            && at.elapsed() < SAID_FOR
        {
            out.push_str(&format!("browser said: {text}\n"));
        }
        if let Some(holder) = self.browser_holder() {
            out.push_str(&format!("browser pane: {holder}\n"));
        }
        if browser.inspect_mode {
            out.push_str("browser inspect: active\n");
            if let Some(hover) = &browser.inspect_hover {
                out.push_str(&format!(
                    "browser inspect box: {} ({:.0},{:.0} {:.0}x{:.0})\n",
                    hover.selector, hover.x, hover.y, hover.width, hover.height
                ));
            }
        }
        annotating::describe(browser, out);
        if !browser.errors.is_empty() {
            out.push_str(&format!("browser errors: {}\n", browser.errors.len()));
        }
    }
}

/// The browser's bits of the modifiers a mouse event had: Alt 1, Ctrl 2, Meta 4, Shift 8.
fn browser_modifiers(modifiers: &gpui_kit::Modifiers) -> i64 {
    i64::from(modifiers.alt) | i64::from(modifiers.control) << 1 | i64::from(modifiers.platform) << 2 | i64::from(modifiers.shift) << 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_shown_without_its_scheme_and_a_blank_page_has_none() {
        assert_eq!(shown_address("https://example.com/"), "example.com");
        assert_eq!(shown_address("http://localhost:3000/a/b?c=1"), "localhost:3000/a/b?c=1");
        assert_eq!(shown_address("about:blank"), "");
        assert_eq!(shown_address("  "), "");
        assert_eq!(shown_address("chrome://version"), "chrome://version");
    }

    #[test]
    fn a_tab_is_called_by_its_title_and_else_by_its_place() {
        let tab = |title: &str, url: &str| TabInfo { n: 1, title: title.into(), url: url.into(), current: false };
        assert_eq!(tab_label(&tab("Docs", "https://example.com")), "Docs");
        assert_eq!(tab_label(&tab(" ", "https://example.com/x")), "example.com/x");
        assert_eq!(tab_label(&tab("", "about:blank")), "New tab");
    }

    #[test]
    fn what_the_agent_did_fades_to_a_floor_and_not_below() {
        assert_eq!(line_opacity(Duration::ZERO), 1.0);
        assert!(line_opacity(Duration::from_secs(10)) < 1.0);
        assert_eq!(line_opacity(Duration::from_secs(300)), LINE_LEAST);
    }

    #[test]
    fn the_modifiers_are_the_browsers_bits() {
        let held = |alt, control, platform, shift| gpui_kit::Modifiers { alt, control, platform, shift, function: false };
        assert_eq!(browser_modifiers(&held(false, false, false, false)), 0);
        assert_eq!(browser_modifiers(&held(true, false, false, false)), 1);
        assert_eq!(browser_modifiers(&held(false, true, false, false)), 2);
        assert_eq!(browser_modifiers(&held(false, false, true, false)), 4);
        assert_eq!(browser_modifiers(&held(false, false, false, true)), 8);
        assert_eq!(browser_modifiers(&held(true, true, true, true)), 15);
    }

    #[test]
    fn the_buttons_of_the_mouse_are_the_browsers() {
        assert_eq!(button_of(MouseButton::Left), Some((1, "left")));
        assert_eq!(button_of(MouseButton::Right), Some((2, "right")));
        assert_eq!(button_of(MouseButton::Middle), Some((4, "middle")));
    }

    #[test]
    fn a_picture_of_another_page_window_than_the_one_asked_for_is_not_the_page() {
        // The first pictures of a start that was opened before the panel was measured: the browser's own size, then the panel's.
        assert!(!picture_is_of_what_was_asked((900, 640), (786, 759)));
        assert!(picture_is_of_what_was_asked((786, 759), (786, 759)));
        // The browser aims within its limits and says so, so what was asked beyond them is the limit.
        assert!(picture_is_of_what_was_asked((640, stream::AIM_MOST), (640, 9000)));
        // Nothing was asked yet: nothing is refused.
        assert!(picture_is_of_what_was_asked((900, 640), (0, 0)));
    }

    #[test]
    fn a_view_opened_before_the_panel_has_a_place_is_given_a_made_up_size_and_says_so() {
        // A pane that was only just made has no place yet: the size is made up, and what it was made for is known when the panel's own is asked for.
        assert_eq!(first_viewport((0.0, 0.0)), (MADE_UP_VIEWPORT, true));
        assert_eq!(first_viewport((49.0, 700.0)), (MADE_UP_VIEWPORT, true));
        assert_eq!(first_viewport((700.0, 49.0)), (MADE_UP_VIEWPORT, true));
        // A panel that has a place is asked for the size that its place comes to, and nothing was made up.
        assert_eq!(first_viewport((786.0, 759.0)), (stream::viewport_for((786.0, 759.0)), false));
        assert_eq!(first_viewport((50.0, 50.0)), (stream::viewport_for((50.0, 50.0)), false));
    }

    #[test]
    fn queued_frames_are_drained_so_their_images_can_be_dropped_when_the_panel_closes() {
        let frame = |image: u64, seq: u64| Event::Frame {
            picture: Picture { image, seq, w: 640, h: 400, vw: 640, vh: 400 },
            tab: 1,
            url: "https://example.com".into(),
            title: "Example".into(),
            loading: false,
        };
        let mut queue = VecDeque::from([
            frame(101, 1),
            Event::Header(Header::Tabs { tabs: Vec::new() }),
            frame(102, 2),
            Event::Gone("stopped".into()),
        ]);
        assert_eq!(drain_queued_images(&mut queue), vec![101, 102]);
        assert!(queue.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn remote_browser_ports_and_urls_route_through_ssh_local_port_forwards() {
        use crate::config::{ForwardConfig, MachineConfig};
        let forwards = vec![
            ForwardConfig {
                name: "devbox:18080".into(),
                machine: "devbox".into(),
                local: 18080,
                remote: 8080,
                label: Some("api".into()),
                on: true,
            },
            ForwardConfig {
                name: "other:9000".into(),
                machine: "other".into(),
                local: 9000,
                remote: 9000,
                label: None,
                on: true,
            },
        ];
        let ports = collect_remote_browser_ports("devbox", &[3000, 8080, 3000], &forwards);
        assert_eq!(ports.len(), 2);
        assert_eq!((ports[0].remote, ports[0].local, ports[0].label.as_deref()), (3000, None, None));
        assert_eq!((ports[1].remote, ports[1].local, ports[1].label.as_deref()), (8080, Some(18080), Some("api")));

        // Without a remote machine, local addresses and bare ports resolve directly.
        assert_eq!(resolve_browser_address(None, &forwards, "localhost:3000/app").unwrap(), "http://localhost:3000/app");
        assert_eq!(resolve_browser_address(None, &forwards, ":5173/index.html").unwrap(), "http://127.0.0.1:5173/index.html");

        // With a remote machine and a stand-in ssh, `localhost:PORT` starts the forward and resolves to 127.0.0.1.
        let dir = std::env::temp_dir().join(format!("cursio-bview-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ssh = crate::testkit::stage::executable(&dir.join("ssh"), "#!/bin/sh\nexec sleep 600\n");
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let free_local = listener.local_addr().unwrap().port();
        drop(listener);
        let machine = MachineConfig {
            name: "bview-devbox".into(),
            host: "me@devbox.example.com".into(),
            command: None,
            ssh_args: Vec::new(),
            watch: false,
        };
        let mapped = vec![ForwardConfig {
            name: format!("bview-devbox:{free_local}"),
            machine: "bview-devbox".into(),
            local: free_local,
            remote: 5173,
            label: None,
            on: false,
        }];
        let resolved = resolve_browser_address_with(
            &ssh.to_string_lossy(),
            Duration::from_millis(50),
            Some(&machine),
            &mapped,
            "localhost:5173/dashboard?tab=1",
        )
        .unwrap();
        assert_eq!(resolved, format!("http://127.0.0.1:{free_local}/dashboard?tab=1"));
        crate::forward::stop_machine("bview-devbox");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_requests_and_console_errors_share_the_prompt_without_the_page_sign_in_or_query() {
        let page = "https://user:private@example.com/app?search=private#private";
        let errors = ["HTTP 403 https://example.com/items".into(), "TypeError".into()];
        let text = format_console_errors_for_agent(page, page, &errors).unwrap();
        assert!(!text.contains("private") && !text.contains("user:"));
        assert!(text.contains("https://example.com/app"));
        for error in errors {
            assert_eq!(text.matches(&error).count(), 1);
        }
    }

    #[test]
    fn quality_is_82_and_console_errors_are_formatted_for_agent() {
        assert_eq!(QUALITY, 82);
        assert_eq!(stream::FRAME_GAP, Duration::from_millis(33));

        assert_eq!(format_console_errors_for_agent("https://example.com", "Demo", &[]), None);
        let one = format_console_errors_for_agent(
            "https://example.com/app",
            "Demo App",
            &["Uncaught TypeError: bad (https://example.com/app.js:12:4)".to_string()],
        )
        .expect("formatted");
        assert!(one.contains("Browser console errors on \"Demo App\" (https://example.com/app) (1 error):"));
        assert!(one.contains("1. Uncaught TypeError: bad (https://example.com/app.js:12:4)"));

        let many: Vec<String> = (1..=25).map(|n| format!("Error {n}")).collect();
        let bounded = format_console_errors_for_agent("https://example.com", "", &many).expect("formatted");
        assert!(bounded.contains("(20 errors):"));
        assert!(!bounded.contains("1. Error 1\n"));
        assert!(bounded.contains("1. Error 6\n"));
        assert!(bounded.contains("20. Error 25"));

        let cmd = Cmd::InspectAt { x: 128.5, y: 256.0 };
        let json = serde_json::to_string(&cmd).expect("serialize");
        let back: Cmd = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, cmd);
    }

    #[test]
    fn a_page_asked_for_while_the_browser_is_being_reached_is_kept_and_not_lost() {
        assert_eq!(address_meets(&Conn::Starting), Meets::Keep, "a link of the chat opens the pane and the page together");
        assert_eq!(address_meets(&Conn::Off), Meets::KeepAndStart);
        assert_eq!(address_meets(&Conn::Idle), Meets::KeepAndStart);
        assert_eq!(address_meets(&Conn::Disconnected), Meets::KeepAndStart);
        assert_eq!(address_meets(&Conn::Failed("refused".to_string())), Meets::KeepAndStart);
        // Mended to the new fact (build259): the state carries how the browser stands.
        assert_eq!(address_meets(&Conn::NoBrowser(browser::Standing::NotFound)), Meets::Nothing);
    }

    /// Whether the text has the word `send` or `sent` in it (a word, so that `present` is not one).
    fn says_sent(text: &str) -> bool {
        text.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|word| matches!(word, "send" | "sends" | "sending" | "sent"))
    }

    #[test]
    fn what_the_browser_puts_on_a_prompt_is_said_to_be_added_and_not_to_be_sent() {
        // The old words were `Sent to the agent`, `Area screenshot sent to the agent`, `Sent 2 console errors to the agent` and tips that
        // said `send`: nothing had left, the words waited on the line for the person's own.
        assert_eq!(ELEMENT_ADDED, "Added the element to the prompt");
        assert_eq!(AREA_ADDED, "Added the area screenshot to the prompt");
        assert_eq!(errors_added(1), "Added 1 console error to the prompt");
        assert_eq!(errors_added(3), "Added 3 console errors to the prompt");
        assert_eq!(INSPECT_HELP, ("Inspect element for agent", "Click an element to add it to the prompt"));
        assert_eq!(AREA_HELP, ("Add part of the page to the prompt", "Drag over the page to add that part to the prompt"));
        for said in [ELEMENT_ADDED, AREA_ADDED, INSPECT_HELP.0, INSPECT_HELP.1, AREA_HELP.0, AREA_HELP.1] {
            assert!(!says_sent(said), "{said}");
        }
        for said in [errors_added(1), errors_added(2)] {
            assert!(!says_sent(&said), "{said}");
        }
    }

    #[test]
    fn inspect_is_ready_when_a_page_was_just_opened_or_the_card_reopened_before_a_frame() {
        let blank_at = At { tab: 1, url: "about:blank".into(), title: String::new(), loading: false };
        let empty_at = At::default();
        let loaded_at = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
        let loading_at = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: String::new(), loading: true };

        assert!(!page_ready_for_inspect(&Conn::Idle, &loaded_at, None));
        assert!(!page_ready_for_inspect(&Conn::Off, &loaded_at, None));
        assert!(!page_ready_for_inspect(&Conn::Starting, &blank_at, None));
        assert!(!page_ready_for_inspect(&Conn::Starting, &empty_at, None));

        assert!(page_ready_for_inspect(&Conn::Starting, &loaded_at, None));
        assert!(page_ready_for_inspect(&Conn::Starting, &loading_at, None));
        assert!(page_ready_for_inspect(&Conn::Starting, &empty_at, Some("http://127.0.0.1:3000/")));

        let navigating = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: String::new(), loading: true };
        let stale_blank = At { tab: 1, url: "about:blank".into(), title: String::new(), loading: false };
        let merged = merge_frame_at(&navigating, stale_blank);
        assert_eq!(merged.url, "http://127.0.0.1:3000/");
        assert!(merged.loading);

        let initial_empty = At { tab: 1, url: String::new(), title: String::new(), loading: false };
        let merged_reopen = merge_frame_at(&loaded_at, initial_empty);
        assert_eq!(merged_reopen.url, "http://127.0.0.1:3000/");
        assert_eq!(merged_reopen.title, "App");
    }

    #[test]
    fn browser_target_order_prefers_agents_in_the_tab_before_non_agent_shells() {
        let (shell, agent1, agent2): (PaneId, PaneId, PaneId) = (1, 2, 3);
        assert_eq!(browser_target_order(shell, &[shell, agent1, agent2], &[agent1, agent2]), vec![agent1, agent2, shell]);
        assert_eq!(browser_target_order(agent2, &[shell, agent1, agent2], &[agent1, agent2]), vec![agent2, agent1, shell]);
        assert_eq!(browser_target_order(shell, &[shell, agent1], &[]), vec![shell, agent1]);

        let agents = vec![
            (2, "Terminal Agent".to_string(), false),
            (3, "Claude Code".to_string(), true),
            (4, "Other Tab Chat".to_string(), true),
        ];
        // In active tab [1, 2, 3], chat agent 3 comes before terminal agent 2, and other-tab chat 4 comes after.
        assert_eq!(
            browser_target_agents(1, &[1, 2, 3], &agents),
            vec![
                (3, "Claude Code".to_string()),
                (2, "Terminal Agent".to_string()),
                (4, "Other Tab Chat".to_string()),
            ]
        );
        // When active tab [1] has no agents at all, other-tab agents are selected (chat first).
        assert_eq!(
            browser_target_agents(1, &[1], &agents),
            vec![
                (3, "Claude Code".to_string()),
                (4, "Other Tab Chat".to_string()),
                (2, "Terminal Agent".to_string()),
            ]
        );
    }

    fn stand_in_live() -> Conn {
        let (out_stream, _in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
        let (tx, _rx) = mpsc::channel();
        Conn::Live(Live {
            link: Arc::new(Link::new(out_stream)),
            out: tx,
            queued: Arc::new(Mutex::new(VecDeque::new())),
            _reading: Task::ready(()),
        })
    }

    #[test]
    fn inspect_state_covers_idle_starting_blank_live_and_on() {
        let empty = At::default();
        let blank = At { tab: 1, url: "about:blank".into(), title: String::new(), loading: false };
        let page = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
        let live = stand_in_live();

        assert_eq!(inspect_state(&Conn::Idle, &page, None, false), InspectState::NeedsPage);
        assert_eq!(inspect_state(&Conn::Starting, &empty, Some("http://127.0.0.1:3000/"), false), InspectState::Ready);
        assert_eq!(inspect_state(&live, &blank, None, false), InspectState::NeedsPage);
        assert_eq!(inspect_state(&live, &page, None, false), InspectState::Ready);
        assert_eq!(inspect_state(&live, &page, None, true), InspectState::On);
        assert_eq!(inspect_state(&live, &blank, None, true), InspectState::NeedsPage);
    }

    #[cfg(feature = "offscreen")]
    mod windows {
        use super::*;
        use crate::workspace::popover_kit as kit;
        use gpui_kit::{AppContext as _, TestAppContext};
        use gpui_kit::{AnyWindowHandle, Entity};

        /// A window with the browser open in a pane (the one pane of the tab in front), in the state `conn` and on the page `at`.
        fn browser_window(
            cx: &mut TestAppContext,
            conn: Conn,
            at: At,
        ) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
            use crate::workspace::door_tests::{quiet_workspace, tab_of};
            kit::window(cx, |window, cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[7500], "page", window, cx);
                ws.browser.conn = conn;
                ws.browser.at = at;
                ws.make_browser(7500, window, cx);
                ws
            })
        }

        #[gpui_kit::test]
        fn without_a_page_inspect_is_dim_with_its_own_tip_and_clicking_it_only_focuses_the_address_bar(cx: &mut TestAppContext) {
            for (conn, at) in [
                (Conn::Idle, At::default()),
                (stand_in_live(), At { tab: 1, url: "about:blank".into(), title: String::new(), loading: false }),
            ] {
                let (_guard, handle, view) = browser_window(cx, conn, at);
                kit::spots(cx, handle, "browser-");
                let (state, _, help) = cx.update(|cx| view.read(cx).browser_inspect_look());
                assert_eq!(state, InspectState::NeedsPage);
                assert_eq!(help, ("Open a page first", "Then Inspect picks an element for the agent"));

                kit::click(cx, handle, "browser-", "browser-inspect");
                let (inspect_mode, has_keys, said) = cx
                    .update_window(handle, |_, window, cx| {
                        let ws = view.read(cx);
                        (
                            ws.browser.inspect_mode,
                            ws.browser_address_has_keyboard(window, cx),
                            ws.browser.said.clone(),
                        )
                    })
                    .expect("the window is open");
                assert!(!inspect_mode);
                assert!(has_keys);
                assert!(said.is_none(), "expected nothing said in the foot, got {said:?}");
            }
        }

        #[gpui_kit::test]
        fn with_a_page_clicking_inspect_turns_the_mode_on_and_lights_the_button(cx: &mut TestAppContext) {
            let page = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
            let (_guard, handle, view) = browser_window(cx, stand_in_live(), page);
            kit::spots(cx, handle, "browser-");
            cx.update(|cx| {
                let ws = view.read(cx);
                assert_eq!(
                    ws.browser_inspect_look(),
                    (
                        InspectState::Ready,
                        ws.theme.text_dim,
                        ("Inspect element for agent", "Click an element to add it to the prompt"),
                    )
                );
            });

            kit::click(cx, handle, "browser-", "browser-inspect");
            cx.update(|cx| {
                let ws = view.read(cx);
                assert!(ws.browser.inspect_mode);
                assert_eq!(
                    ws.browser_inspect_look(),
                    (
                        InspectState::On,
                        ws.theme.text,
                        ("Inspect element for agent", "Click an element to add it to the prompt"),
                    )
                );
                // What the foot says while Inspect waits for a pick: where the element will land (the old words said it is sent).
                let said = ws.browser.said.as_ref().map(|(said, _)| said.as_str());
                assert_eq!(said, Some("Hover to highlight an element, pick one to add it to the prompt"));
            });
        }

        #[gpui_kit::test]
        fn clicking_area_says_that_the_part_picked_is_added_to_the_prompt(cx: &mut TestAppContext) {
            let page = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
            let (_guard, handle, view) = browser_window(cx, stand_in_live(), page);
            kit::spots(cx, handle, "browser-");

            kit::click(cx, handle, "browser-", "browser-area-shot");
            cx.update(|cx| {
                let ws = view.read(cx);
                assert!(ws.browser.pick.is_on());
                let said = ws.browser.said.as_ref().map(|(said, _)| said.as_str());
                assert_eq!(said, Some("Drag over the page to pick the part to add to the prompt"));
            });
        }

        #[gpui_kit::test]
        fn what_the_browser_adds_to_a_thread_is_said_to_be_added_and_waits_on_its_line(cx: &mut TestAppContext) {
            use crate::workspace::door_tests::{quiet_workspace, tab_of};
            let (shell, thread): (PaneId, PaneId) = (7101, 7102);
            let (_guard, handle, view) = kit::window(cx, |window, cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[shell, thread], "one", window, cx);
                ws
            });
            // The program in the second pane tells a conversation, so the window shows a Thread there: the field the words go to.
            cx.update(|cx| {
                let terminal = view.read(cx).panes[&thread].terminal.clone();
                let told = [
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello {
                        who: "Claude".into(),
                        cwd: "/w/browser-words".into(),
                        ready: true,
                        session: Some("browser-words-7102".into()),
                    },
                ];
                terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
            });
            cx.run_until_parked();

            // The three doors, by the words their own code gives to the delivery: an element, a part of the page, the console errors.
            let said_after = |cx: &mut TestAppContext, what: &str| -> (String, String) {
                cx.update(|cx| {
                    let ws = view.read(cx);
                    let foot = ws.browser.said.as_ref().map(|(said, _)| said.clone()).unwrap_or_default();
                    let note = ws.panes[&thread].note.as_ref().map(|note| note.text.clone()).unwrap_or_default();
                    assert_eq!(ws.browser.said_kind, Notice::Info, "{what}: {foot}");
                    (foot, note)
                })
            };
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    ws.browser.at = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
                    ws.browser.errors = vec!["TypeError: x is undefined".to_string(), "Failed to load resource".to_string()];
                    ws.browser_deliver_to_agent("Browser element on \"App\":\nSelector: button#save".into(), ELEMENT_ADDED, Some(window), cx);
                });
            })
            .expect("window open");
            let (foot, note) = said_after(cx, "an element");
            assert_eq!(foot, "Added the element to the prompt (Claude)");
            assert_eq!(note, "Added the element to the prompt (Claude) (copied to clipboard)");

            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    ws.browser_deliver_to_agent("Browser area on \"App\":\nPicture: /tmp/area.png".into(), AREA_ADDED, Some(window), cx);
                });
            })
            .expect("window open");
            let (foot, note) = said_after(cx, "a part of the page");
            assert_eq!(foot, "Added the area screenshot to the prompt (Claude)");
            assert_eq!(note, "Added the area screenshot to the prompt (Claude) (copied to clipboard)");

            cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.browser_send_errors_to_agent(window, cx))).expect("window open");
            let (foot, note) = said_after(cx, "the console errors");
            assert_eq!(foot, "Added 2 console errors to the prompt (Claude)");
            assert_eq!(note, "Added 2 console errors to the prompt (Claude) (copied to clipboard)");

            // None of it left: all three wait on the line of the Thread, for the person's own words and their own press of Send.
            let line = cx.update(|cx| view.read(cx).panes[&thread].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default());
            for waiting in ["Selector: button#save", "Picture: /tmp/area.png", "Browser console errors on \"App\""] {
                assert!(line.contains(waiting), "{waiting} is not on the line: {line:?}");
            }
        }

        #[gpui_kit::test]
        fn inspect_mode_supports_return_to_pick_escape_to_cancel_and_no_agent_clipboard_fallback(cx: &mut TestAppContext) {
            let page = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
            let (out_stream, in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
            let _ = in_stream.set_nonblocking(true);
            let (tx, rx) = mpsc::channel();
            let conn = Conn::Live(Live {
                link: Arc::new(Link::new(out_stream)),
                out: tx,
                queued: Arc::new(Mutex::new(VecDeque::new())),
                _reading: Task::ready(()),
            });
            let (_guard, handle, view) = browser_window(cx, conn, page);
            kit::spots(cx, handle, "browser-");

            // Turn Inspect on, set a hovered element box, and press Enter to pick it.
            kit::click(cx, handle, "browser-", "browser-inspect");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    ws.browser.inspect_hover = Some(stream::InspectBox {
                        tag: "button".into(),
                        selector: "button#save.primary".into(),
                        x: 100.0,
                        y: 200.0,
                        width: 80.0,
                        height: 40.0,
                    });
                    assert!(ws.browser_inspect_pick_current(cx));
                    let _ = window;
                });
            })
            .expect("window open");

            let cmds: Vec<Cmd> = rx.try_iter().collect();
            assert!(
                cmds.iter().any(|c| matches!(c, Cmd::ViewResize { .. })),
                "expected immediate ViewResize, got {cmds:?}"
            );
            assert!(
                cmds.contains(&Cmd::InspectAt { x: 140.0, y: 220.0 }),
                "expected InspectAt(140, 220), got {cmds:?}"
            );

            // Turn Inspect back on, then cancel with Escape.
            kit::click(cx, handle, "browser-", "browser-inspect");
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    assert!(ws.browser.inspect_mode);
                    let esc = gpui_kit::KeyDownEvent {
                        keystroke: gpui_kit::Keystroke::parse("escape").expect("escape"),
                        is_held: false,
                        prefer_character_input: false,
                    };
                    ws.browser_key(&esc, window, cx);
                    assert!(!ws.browser.inspect_mode);
                    assert!(ws.browser.said.is_none());
                });
            })
            .expect("window open");

            // Deliver with no agent open: copies to clipboard, keeps the Browser where it is, and shows the clear notice.
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    ws.browser_deliver_to_agent(
                        "Browser element on \"App\" (http://127.0.0.1:3000/):\nSelector: button#save.primary".into(),
                        ELEMENT_ADDED,
                        Some(window),
                        cx,
                    );
                    assert!(ws.browser_shown(), "the Browser must stay shown");
                    let said = ws.browser.said.as_ref().map(|(s, _)| s.as_str()).unwrap_or("");
                    assert_eq!(said, "No agent open: copied to clipboard (paste with \u{2318}V)");
                });
            })
            .expect("window open");
        }

        #[gpui_kit::test]
        fn take_over_and_hand_back_buttons_switch_the_strip_and_send_commands_to_the_host(cx: &mut TestAppContext) {
            let page = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
            let (out_stream, in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
            let _ = in_stream.set_nonblocking(true);
            let (tx, rx) = mpsc::channel();
            let conn = Conn::Live(Live {
                link: Arc::new(Link::new(out_stream)),
                out: tx,
                queued: Arc::new(Mutex::new(VecDeque::new())),
                _reading: Task::ready(()),
            });
            let (_guard, handle, view) = browser_window(cx, conn, page);
            let spots = kit::spots(cx, handle, "browser-");
            assert!(spots.iter().any(|(name, _)| name == "browser-take-over"), "expected browser-take-over in {spots:?}");
            assert!(!spots.iter().any(|(name, _)| name == "browser-hand-back"), "unexpected browser-hand-back in {spots:?}");

            kit::click(cx, handle, "browser-", "browser-take-over");
            let spots = kit::spots(cx, handle, "browser-");
            assert!(spots.iter().any(|(name, _)| name == "browser-hand-back"), "expected browser-hand-back in {spots:?}");
            assert!(!spots.iter().any(|(name, _)| name == "browser-take-over"), "unexpected browser-take-over in {spots:?}");
            cx.update(|cx| {
                let ws = view.read(cx);
                let mut desc = String::new();
                ws.browser_describe(&mut desc);
                assert!(desc.contains("browser control: You have control"), "expected control line in {desc}");
            });

            kit::click(cx, handle, "browser-", "browser-hand-back");
            let spots = kit::spots(cx, handle, "browser-");
            assert!(spots.iter().any(|(name, _)| name == "browser-take-over"), "expected browser-take-over back in {spots:?}");
            assert!(!spots.iter().any(|(name, _)| name == "browser-hand-back"), "unexpected browser-hand-back in {spots:?}");

            let cmds: Vec<Cmd> = rx.try_iter().collect();
            assert!(cmds.contains(&Cmd::TakeOver), "expected Cmd::TakeOver in {cmds:?}");
            assert!(cmds.contains(&Cmd::HandBack), "expected Cmd::HandBack in {cmds:?}");
        }
    }
}
