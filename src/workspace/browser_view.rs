//! The browser panel: the page that an agent drives with `cursio browser`, shown live in the panel at the right (a third view
//! beside the files and the changes), and driven by the person's own mouse and keyboard too. It is one browser: what the person
//! does goes to the page the agent works on, through the host's view stream (`browser::stream`): the page comes in as pictures
//! (Chromium's screencast), the mouse and the keys go back as the browser's own input events, scaled from the panel to the page.
//! There is no web view in the window, and nothing of a page runs in Cursio's process.

use super::*;
use crate::browser::stream::{self, Header, Link, Ring, Strike, TabInfo, Typing};
use crate::browser::{self, Cmd};
use crate::chat_ui::{ElementShot, PickedElement};
use crate::config::BrowserPanel;
use crate::controls::{FieldState, Phase, Room, StateBlock, Way, Why, state_block};
use crate::design::{self, Surface as _, Tone};
use futures::StreamExt as _;
use gpui_kit::{ImageSource, MouseUpEvent, ObjectFit, RenderImage, ScrollDelta, ScrollEvent, StyledImage as _, img};
use std::collections::VecDeque;
use std::sync::{Mutex, mpsc};
use std::time::SystemTime;

mod annotating;
mod area;
mod pane;
#[cfg(test)]
mod pc_keys_tests;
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
mod pane_tests;
use area::Pick;
pub(super) use pane::{BrowserSeat, NAME as BROWSER_NAME};

/// How good the pictures are (JPEG quality): a page is read at this, and a frame is a few tens of kilobytes.
const QUALITY: u8 = 82;
const NAV_HEIGHT: f32 = 34.0;
const WINDOW_BAR_HEIGHT: f32 = 36.0;
const TABS_HEIGHT: f32 = 26.0;
const STATUS_HEIGHT: f32 = 24.0;
/// How often a pointer that moves over the page, with no button down, is told to it.
const MOVE_EVERY: Duration = Duration::from_millis(16);
/// How long the size of the panel rests before the page's window is made that size.
const RESIZE_AFTER: Duration = Duration::from_millis(250);
/// How often the panel looks whether an agent has opened a page.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long what the browser refused is said in the foot of the panel.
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

/// What "No browser to show" says under its sentence, in view: what to install, or that a browser that is there can be chosen. The card looks again
/// by itself (`looks_again`), so there is no button to try again.
const NO_BROWSER_LINE: &str = "Install Google Chrome, Chromium, Brave or Edge, or choose one that is installed";

/// The other way out of "No browser to show", for a person who has a browser that is not looked for: a second quiet line under the first.
const NO_BROWSER_NAMED: &str = "Or name one with CURSIO_BROWSER=/path/to/it";

/// What a browser that was chosen in the settings and is not there says under its path: the choice can be taken out, and Cursio looks by itself.
const NO_BROWSER_CHOSEN: &str = "Or take the choice out, and Cursio finds a browser by itself";

/// The same for one that `CURSIO_BROWSER` names: the variable is the person's, so the line says where to change it.
const NO_BROWSER_VARIABLE: &str = "CURSIO_BROWSER names it: change that, or choose another browser here";

/// Whether a card that says there is no browser is to look for one again: it is when the browser stands another way than it showed, which is
/// the person's doing (a browser installed, chosen or taken out) or none's. A card that has a browser, or is looking, is left to its own state.
fn looks_again(conn: &Conn, now: &browser::Standing) -> bool {
    matches!(conn, Conn::NoBrowser(shown) if shown != now)
}

/// What the browser says when its process ended or closed its connection: it is the line under "The browser stopped".
const BROWSER_STOPPED: &str = "The browser process ended or closed its connection";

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
    /// The keyboard goes back to the terminal (`⌘.`, `Ctrl+.`).
    ToTerminal,
    /// The keyboard goes to the address (`⌘L`, `Ctrl+L`).
    Address,
    Reload,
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

/// The keys that give the keyboard back to the terminal, as the button that says so tells them: `⌘.`, and on a PC `Ctrl+.`.
fn terminal_keys() -> &'static str {
    crate::keymap::live::chord_or("\u{2318}.", "ctrl-.")
}

/// How the panel stands with the browser.
enum Conn {
    /// Nothing is shown: the panel is shut, or shows another view.
    Off,
    /// The browser is being looked for, started or reached (`Browser::starting` is the task that does it).
    Starting,
    /// It is not running: a page can be opened from the panel (which starts it), and so can an agent.
    Idle,
    /// It was running and stopped or lost its connection while the card was open.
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

/// Where the page is and what it is called.
#[derive(Default)]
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

/// What the browser panel keeps.
pub(super) struct Browser {
    /// Where the keyboard is while the page has it.
    pub(super) focus: FocusHandle,
    /// The place an address is typed in, made the first time it is wanted.
    field: Option<Entity<Field>>,
    conn: Conn,
    starting: Option<Task<()>>,
    picture: Option<Picture>,
    tabs: Vec<TabInfo>,
    at: At,
    agent: AgentSeen,
    /// What the browser refused or could not do, for a few seconds.
    said: Option<(String, Instant)>,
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
    resizing: Option<Task<()>>,
    /// An address that was typed while the browser was not running: it is opened as soon as it is.
    pending: Option<String>,
    /// When an agent last opened a page, as the last look saw it.
    seen_open: Option<SystemTime>,
    /// Whether the browser has been used or shown in this window (until then its tab in the switch stays out of the way).
    pub(super) used: bool,
    /// Whether the browser is opened as a full terminal-sized pane card over the workspace pane area.
    pub(super) window_open: bool,
    /// Which workspace tabs (`Tab.id`) have the browser card open, and which tab was active on the last sync.
    pub(super) open_tabs: HashSet<u64>,
    active_tab: Option<u64>,
    /// Whether the next click on `browser-page` inspects the DOM element under the cursor for the active agent.
    pub(super) inspect_mode: bool,
    /// The bounding box and selector of the DOM element currently under the cursor while `inspect_mode` is active.
    pub(super) inspect_hover: Option<stream::InspectBox>,
    /// The Area button: whether the next drag over `browser-page` picks a part of the picture for the active agent, and the
    /// rectangle while it is dragged.
    pick: Pick,
    /// The Annotate button: whether the viewer is a picker of elements, the outline under the pointer, and the numbered outlines of what was picked.
    annotate: annotating::Annotating,
    /// The cursor shape reported by the page under the pointer (`"default"`, `"pointer"`, `"text"`, ...).
    cursor: String,
    /// The page's recent JS runtime exceptions and console errors (bounded to the last 20).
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
}

impl Browser {
    pub(super) fn new(cx: &mut Context<Workspace>) -> Browser {
        Browser {
            focus: cx.focus_handle(),
            field: None,
            conn: Conn::Off,
            starting: None,
            picture: None,
            tabs: Vec::new(),
            at: At::default(),
            agent: AgentSeen::default(),
            said: None,
            area: Rc::default(),
            keys: Cell::new(false),
            held: 0,
            last_point: (0.0, 0.0),
            moved_at: None,
            asked: (0, 0),
            wanted: (0, 0),
            resizing: None,
            pending: None,
            seen_open: None,
            used: false,
            window_open: false,
            open_tabs: HashSet::new(),
            active_tab: None,
            inspect_mode: false,
            inspect_hover: None,
            pick: Pick::Off,
            annotate: annotating::Annotating::default(),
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
    if place.is_empty() { "New tab".to_string() } else { place }
}

/// How plain what the agent did is drawn when it was `age` ago: fully at first, then fading to `LINE_LEAST`.
fn line_opacity(age: Duration) -> f32 {
    (1.0 - age.as_secs_f32() / LINE_FADES.as_secs_f32()).clamp(LINE_LEAST, 1.0)
}

/// A port of a remote computer that can be opened in the Browser panel through an SSH local port forward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RemoteBrowserPort {
    pub remote: u16,
    pub local: Option<u16>,
    pub state: Option<crate::forward::State>,
    pub label: Option<String>,
}

/// Gathers the remote ports available for 1-click `Open in Browser Panel`: listening ports in the remote panes,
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

/// Resolves an address typed or clicked for the Browser panel: on a remote computer, loopback and bare port URLs
/// ensure an SSH `-L` forward is running and route to `http://127.0.0.1:local_port/...`.
pub(super) fn resolve_browser_address(
    machine: Option<&crate::config::MachineConfig>,
    forwards: &[crate::config::ForwardConfig],
    typed: &str,
) -> Result<String, String> {
    let routed = crate::forward::route_browser_url(machine, forwards, typed)?;
    stream::typed_address(&routed)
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

/// Formats the page's recent console errors and JS exceptions into a message suitable for an agent.
pub(super) fn format_console_errors_for_agent(url: &str, title: &str, errors: &[String]) -> Option<String> {
    if errors.is_empty() {
        return None;
    }
    let start = errors.len().saturating_sub(browser::viewer::MAX_ERRORS);
    let kept = &errors[start..];
    let count = kept.len();
    let noun = if count == 1 { "1 error" } else { &format!("{count} errors") };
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

/// What an address that is asked for does, by how the browser stands. A page asked for in the first moments of the card (while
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

/// Whether the browser's pictures are wanted: while its window is open. Otherwise nothing is asked for: the view is let go of,
/// the browser stops its screencast and spends nothing on a page that nobody looks at, and the view that is opened when it is
/// wanted again is sent a picture at once (the browser photographs a page that paints nothing within a moment of the view's start).
pub(super) fn browser_wanted_when(window_open: bool) -> bool {
    window_open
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
            .rounded(px(design::R_CONTROL))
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
            theme.text_faint,
            ("Open a page first", "Then Inspect picks an element for the agent"),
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
/// notices begin with `Added ` (`is_info_notice` reads that), the way the one name of the act (`Add to prompt`) does.
const ELEMENT_ADDED: &str = "Added the element to the prompt";
const AREA_ADDED: &str = "Added the area screenshot to the prompt";
/// What is said when the prompt of a Thread cannot take the element as a chip: it already has all the files that go along with a message.
/// Its words are on the clipboard, as the others' are, and the Thread says how many files are the most.
const ELEMENT_NO_ROOM: &str = "No room for the element in the prompt";

/// What the browser hands to an agent: words as they are (the console errors, a part of the page), or an element that was picked on a
/// page, which a Thread takes as a chip (and its picture as another) and a Terminal takes as the words.
#[derive(Clone)]
enum Handed {
    Words(String),
    Element(PickedElement),
}

impl Handed {
    /// The words as they go on the clipboard and into a Terminal.
    fn text(&self) -> String {
        match self {
            Handed::Words(text) => text.clone(),
            Handed::Element(element) => element.text(),
        }
    }
}

/// The notice for the console errors that were put on the prompt of an agent: how many of them there are.
fn errors_added(count: usize) -> String {
    if count == 1 { "Added 1 console error to the prompt".to_string() } else { format!("Added {count} console errors to the prompt") }
}

/// The title and the line of the tip of the Inspect button and of the Area button: what they do ends on a prompt, and sends nothing.
const INSPECT_HELP: (&str, &str) = ("Inspect element for agent", "Click an element to add it to the prompt");
const AREA_HELP: (&str, &str) = ("Add part of the page to the prompt", "Drag over the page to add that part to the prompt");

/// Whether a line said in the foot is information (what to do next, what was added) and not a refusal: it is not drawn as a trouble.
fn is_info_notice(text: &str) -> bool {
    [
        "Click any element",
        "Hover to highlight",
        "Inspect",
        "Added ",
        "No agent ",
        "Open a page first",
        "Drag over the page",
        "Cutting out",
    ]
    .iter()
    .any(|begin| text.starts_with(begin))
}

impl Workspace {
    // ---- keeping the view -------------------------------------------------

    /// Whether the browser is shown now: in the full-pane card (`window_open`), or in a pane of the Browser kind that the tab in front draws (`browser_holder`). On a remote
    /// computer, the card shows this Mac's `cursio browser` viewing forwarded ports (`http://127.0.0.1:local_port`).
    pub(super) fn browser_wanted(&self) -> bool {
        if let Some(machine) = self.machine.as_deref()
            && matches!(self.browser.conn, Conn::Off)
            && self.browser.pending.is_none()
            && collect_remote_browser_ports(machine, &[], &self.config.forwards).is_empty()
        {
            return false;
        }
        browser_wanted_when(self.browser.window_open || self.browser_holder().is_some())
    }

    /// Toggles the full terminal-sized browser card over the workspace pane area.
    pub(super) fn toggle_browser_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browser.window_open {
            self.close_browser_window(window, cx);
        } else {
            self.open_browser_window(window, cx);
        }
    }

    /// Opens the browser as a full terminal-sized card over the workspace pane area.
    pub(super) fn open_browser_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bring_up_browser_window(true, window, cx);
    }

    /// Opens the browser's window, and gives the page the keyboard only when `keyboard` says so: a page that an agent opened is
    /// shown without taking what the person is typing.
    fn bring_up_browser_window(&mut self, keyboard: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.used = true;
        // A tab that draws a pane of the Browser shows the browser there: the card is not opened over its own pane (the page would be drawn twice, with one keyboard).
        if let Some(pane) = self.browser_holder() {
            if keyboard {
                self.focus_pane(pane, window, cx);
            }
            return;
        }
        self.browser.window_open = true;
        if let Some(tab) = self.tabs.get(self.active) {
            self.browser.open_tabs.insert(tab.id);
        }
        self.browser_follow(cx);
        if keyboard {
            let focus = self.browser.focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Closes the full terminal-sized browser card.
    pub(super) fn close_browser_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.browser.window_open {
            return;
        }
        let had_focus = self.browser_has_keyboard(window) || self.browser_address_has_keyboard(window, cx);
        self.browser.window_open = false;
        if let Some(tab) = self.tabs.get(self.active) {
            self.browser.open_tabs.remove(&tab.id);
        }
        self.browser.inspect_mode = false;
        self.browser.inspect_hover = None;
        self.browser.pick = Pick::Off;
        self.browser.annotate.end();
        self.browser_follow(cx);
        if had_focus {
            self.focus_current(window, cx);
        }
        cx.notify();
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
            self.browser_say("Hover to highlight an element, pick one to add it to the prompt".to_string(), cx);
        } else {
            self.browser.said = None;
            cx.notify();
        }
    }

    /// Whether there is a page to pick from: the view is open (or reconnecting), and it is not the blank page.
    fn browser_page_ready(&self) -> bool {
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
            self.browser_say("Open a page first, then click Area to pick a part of it".to_string(), cx);
            return;
        }
        self.browser.inspect_mode = false;
        self.browser.inspect_hover = None;
        self.browser.annotate.end();
        self.browser.pick = Pick::Armed;
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        self.browser_say("Drag over the page to pick the part to add to the prompt".to_string(), cx);
    }

    /// The Area button is let go of, and the rectangle with it.
    fn browser_area_cancel(&mut self, cx: &mut Context<Self>) {
        self.browser.pick = Pick::Off;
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
        let Some(image) = self.browser.picture.as_ref().map(|picture| picture.image.clone()) else {
            self.browser.pick = Pick::Off;
            return;
        };
        let size = image.size(0);
        let pixels = (u32::try_from(size.width.0).unwrap_or(0), u32::try_from(size.height.0).unwrap_or(0));
        let Some(crop) = area::pixels_of(rect, (width, height), pixels) else {
            self.browser.pick = Pick::Armed;
            self.browser_say("That part is too small: drag over a larger part of the page".to_string(), cx);
            return;
        };
        self.browser.pick = Pick::Off;
        let (url, title, errors) = (self.browser.at.url.clone(), self.browser.at.title.clone(), self.browser.errors.clone());
        self.browser_say("Cutting out the part of the page\u{2026}".to_string(), cx);
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move { area::keep(&image, crop) }).await;
            let _ = this.update(cx, |this, cx| match made {
                // It goes the way the other things of the browser go to the agent: by the window's own task, which has the window.
                Ok((path, size)) => {
                    let text = area::report(&path, size, &url, &title, &errors);
                    this.browser_deliver_to_agent(text, AREA_ADDED, None, cx);
                }
                Err(error) => this.browser_say(format!("The picture was not kept: {error}"), cx),
            });
        })
        .detach();
    }

    /// Adds the collected console errors and JS exceptions to the prompt of the active agent in the current tab (nothing is sent).
    pub(super) fn browser_send_errors_to_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let (leaves, focused) = self
            .tabs
            .get(self.active)
            .map(|tab| (self.float.panes(tab), tab.focused))
            .unwrap_or_else(|| (Vec::new(), 1));
        let agents: Vec<(PaneId, String, bool)> = self
            .agents(cx)
            .into_iter()
            .map(|a| {
                let is_chat = self.panes.get(&a.key.1).is_some_and(|p| p.shows_chat());
                (a.key.1, a.name, is_chat)
            })
            .collect();
        let targets = browser_target_agents(focused, &leaves, &agents);
        for (pane_id, agent_name) in &targets {
            if let Some(held) = self.panes.get(pane_id)
                && held.shows_chat()
                && let Some(chat) = held.chat.clone()
                && let Some(window) = window
            {
                let pane_id = *pane_id;
                let was_open = self.browser.window_open;
                self.reveal(pane_id, window, cx);
                if was_open {
                    self.browser.window_open = true;
                    if let Some(tab) = self.tabs.get(self.active) {
                        self.browser.open_tabs.insert(tab.id);
                        self.browser.active_tab = Some(tab.id);
                    }
                }
                let added = chat.update(cx, |chat, cx| match &handed {
                    Handed::Words(text) => {
                        chat.add_text(text, window, cx);
                        true
                    }
                    Handed::Element(element) => chat.add_element(element, window, cx),
                });
                let delivered = format!("{} ({agent_name})", if added { notice } else { ELEMENT_NO_ROOM });
                browser::viewer::cursio_log(format!(
                    "browser_deliver: target=chat pane={} agent={:?} notice={:?}",
                    pane_id, agent_name, delivered
                ));
                self.browser_say(delivered.clone(), cx);
                self.say_for(pane_id, format!("{delivered} (copied to clipboard)"), false, SAID_FOR, cx);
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
                    self.browser_say(refused.clone(), cx);
                    self.say_for(pane_id, refused, true, SAID_FOR, cx);
                    return;
                }
                let pasted = format!("{text}\n");
                held.terminal.update(cx, |terminal, _| terminal.paste(&pasted));
                if let Some(window) = window {
                    let was_open = self.browser.window_open;
                    self.reveal(pane_id, window, cx);
                    if was_open {
                        self.browser.window_open = true;
                        if let Some(tab) = self.tabs.get(self.active) {
                            self.browser.open_tabs.insert(tab.id);
                            self.browser.active_tab = Some(tab.id);
                        }
                    }
                }
                let delivered = format!("{notice} ({agent_name})");
                browser::viewer::cursio_log(format!(
                    "browser_deliver: target=terminal pane={} agent={:?} notice={:?}",
                    pane_id, agent_name, delivered
                ));
                self.browser_say(delivered.clone(), cx);
                self.say_for(pane_id, format!("{delivered} (copied to clipboard)"), false, SAID_FOR, cx);
                return;
            }
        }
        let no_agent = format!("No agent open \u{2014} copied to clipboard (paste with {})", crate::keymap::live::chord_or("\u{2318}V", "ctrl-v"));
        browser::viewer::cursio_log(format!("browser_deliver: target=clipboard (no agent) len={}", text.len()));
        self.browser_say(no_agent.clone(), cx);
        self.say_here(no_agent, false, cx);
    }

    /// Opens a view of the browser while its card shows it, and lets go of it when it does not: a browser nobody watches is
    /// not sent a picture. Called with every frame; it does something only when something is different.
    pub(super) fn browser_follow(&mut self, cx: &mut Context<Self>) {
        let current_tab = self.tabs.get(self.active).map(|tab| tab.id);
        if current_tab != self.browser.active_tab {
            self.browser.active_tab = current_tab;
            if let Some(id) = current_tab {
                self.browser.window_open = self.browser.open_tabs.contains(&id);
            }
        } else if let Some(id) = current_tab {
            if self.browser.window_open {
                self.browser.open_tabs.insert(id);
            } else {
                self.browser.open_tabs.remove(&id);
            }
        }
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

    /// Listening and forwarded ports on the remote computer that can be opened in the Browser panel with one click.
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

    /// Listening TCP ports in local terminal panes that can be opened in the Browser card with one click.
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
        let (_, _, width, height) = self.browser.area.get();
        let viewport = if width < 50.0 || height < 50.0 { (900, 640) } else { stream::viewport_for((width, height)) };
        self.browser.asked = viewport;
        self.browser.wanted = viewport;
        self.browser.conn = Conn::Starting;
        self.browser.starting = Some(cx.spawn(async move |this, cx| {
            let reached = cx.background_executor().spawn(async move { reach(start, viewport) }).await;
            let _ = this.update(cx, |this, cx| this.browser_reached(reached, cx));
        }));
        cx.notify();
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
                // A page was asked for while the browser was being looked for (a link of the chat opens the card and the page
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
                if let Some(old) = self.browser.picture.replace(picture) {
                    cx.drop_image(old.image, None);
                }
                self.browser.at = merge_frame_at(&self.browser.at, At { tab, url, title, loading });
                self.annotate_followed(cx);
                self.browser_send(Cmd::ViewFrameAck { seq });
            }
            Event::Header(header) => match header {
                Header::Tabs { tabs } => self.browser.tabs = tabs,
                Header::State { tab, url, title, loading } => {
                    self.browser.at = merge_frame_at(&self.browser.at, At { tab, url, title, loading });
                    self.annotate_followed(cx);
                }
                Header::Agent { busy, lines, ring, taken_over } => self.browser_agent_said(busy, lines, ring, taken_over, cx),
                Header::Said { ok, text } => {
                    if !ok {
                        self.browser.at.loading = false;
                        self.browser_say(text, cx);
                    }
                }
                Header::Copied { text } => {
                    if !text.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                }
                Header::Inspected { summary, rect, name, url } => {
                    self.browser.inspect_hover = None;
                    let crop_job = rect.and_then(|box_info| {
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
                                this.browser_deliver_element(PickedElement { words: summary, name, url, picture }, ELEMENT_ADDED, None, cx);
                            });
                        })
                        .detach();
                    } else {
                        self.browser_deliver_element(PickedElement { words: summary, name, url, picture: None }, ELEMENT_ADDED, None, cx);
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
            None => self.browser_say("A file with that name cannot be given to a page".to_string(), cx),
        }
    }

    /// Says something in the foot of the panel, for a few seconds.
    fn browser_say(&mut self, text: String, cx: &mut Context<Self>) {
        self.browser.said = Some((text, Instant::now()));
        self.browser.said_clock = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAID_FOR + Duration::from_millis(100)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
        cx.notify();
    }

    /// Sends what the person did to the browser, when there is one.
    pub(super) fn browser_send(&self, cmd: Cmd) {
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
        let want = stream::viewport_for((width, height));
        if want != self.browser.wanted {
            self.browser.wanted = want;
            self.browser.resizing = None;
        }
        if want != self.browser.asked {
            if !self.edge_is_dragged() {
                self.browser.resizing = None;
                self.browser.asked = want;
                self.browser_send(Cmd::ViewResize { width: want.0, height: want.1 });
            } else if self.browser.resizing.is_none() {
                self.browser.resizing = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(RESIZE_AFTER).await;
                    let _ = this.update(cx, |this, cx| {
                        this.browser.resizing = None;
                        if this.browser.wanted != this.browser.asked {
                            let (width, height) = this.browser.wanted;
                            this.browser.asked = this.browser.wanted;
                            this.browser_send(Cmd::ViewResize { width, height });
                        }
                        cx.notify();
                    });
                }));
            }
        }
    }

    // ---- showing the panel by itself ---------------------------------------

    /// Looks, now and then, whether an agent has opened a page, and shows the browser when it has (`browser_panel = auto`).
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
    /// `cursio browser open`) brings the browser up, if it is not up. It does not move the keyboard, and it does not take a view
    /// that the person is on (the files, the changes) away.
    fn browser_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A card that says there is no browser looks again: one may have been installed, or chosen in the settings, since.
        if self.machine.is_none() && matches!(self.browser.conn, Conn::NoBrowser(_)) && self.browser_wanted() && looks_again(&self.browser.conn, &browser::standing()) {
            self.browser_begin(false, cx);
        }
        let seen = browser::opened_at(browser::DEFAULT_PROFILE);
        let fresh = seen.is_some() && seen != self.browser.seen_open;
        self.browser.seen_open = seen;
        if !fresh || self.machine.is_some() {
            return;
        }
        self.browser.used = true;
        if self.browser_wanted() {
            // The card is there, and waited for a page.
            if matches!(self.browser.conn, Conn::Idle | Conn::Disconnected | Conn::Failed(_)) {
                self.browser_begin(false, cx);
            }
            return;
        }
        if self.config.browser_panel == BrowserPanel::Auto && !self.browser.window_open {
            self.bring_up_browser_window(false, window, cx);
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

    // ---- the address --------------------------------------------------------

    /// The place an address is typed in, made the first time it is wanted.
    fn browser_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Field> {
        if let Some(field) = &self.browser.field {
            return field.clone();
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new("Type an address", theme, 12.5, window, cx));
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
                Some(PageKey::ToTerminal) => self.focus_current(window, cx),
                Some(PageKey::Reload) => self.browser_send(Cmd::Reload),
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
                self.browser_go(&typed, window, cx);
            }
            "escape" => {
                let focus = self.browser.focus.clone();
                window.focus(&focus, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A localhost preview pill of the chat was clicked: the page opens in the browser's own card over the panes, as the Browser
    /// button of the bar opens it. The panel at the right is not touched: it keeps the files and the changes.
    pub(super) fn browser_open_from_chat(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        self.browser_open_url(&url, window, cx);
        self.touch(cx);
    }

    /// An address was typed and Enter pressed: a page is opened, or the reason it is not is said.
    fn browser_go(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        let machine = self.machine.as_deref().and_then(|name| self.config.machine(name));
        match resolve_browser_address(machine, &self.config.forwards, typed) {
            Err(why) => self.browser_say(why, cx),
            Ok(url) => self.browser_navigate_url(url, window, cx),
        }
    }

    /// Navigates the Browser panel to `url`, starting the browser when it is idle or failed.
    fn browser_navigate_url(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = &self.browser.field {
            field.update(cx, |field, cx| field.preset(&url, window, cx));
        }
        match address_meets(&self.browser.conn) {
            Meets::Send => {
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
        // The page it opens is what the person looks at, and types in.
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// 1-click `Open in Browser Panel` action: ensures an SSH local port forward (`-L local_port:127.0.0.1:remote_port`)
    /// is active for `remote_port` on a remote workspace and opens `http://127.0.0.1:local_port` inside the Browser.
    pub(super) fn browser_open_remote_port(&mut self, remote_port: u16, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.used = true;
        if !self.browser.window_open {
            self.open_browser_window(window, cx);
        }
        let url = match self.machine.as_deref() {
            Some(name) => match self.config.machine(name) {
                Some(machine) => crate::forward::local_url_for_remote_port(machine, remote_port, &self.config.forwards),
                None => Err(format!("{name} is not in the config any more.")),
            },
            None => Ok(crate::forward::browser_url(remote_port)),
        };
        match url {
            Ok(url) => self.browser_navigate_url(url, window, cx),
            Err(why) => self.browser_say(why, cx),
        }
    }

    /// Opens `raw_url` in the built-in Browser, auto-forwarding any remote `localhost:PORT` URL.
    pub(super) fn browser_open_url(&mut self, raw_url: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.used = true;
        if !self.browser.window_open {
            self.open_browser_window(window, cx);
        }
        self.browser_go(raw_url, window, cx);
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
        browser::viewer::cursio_log(format!("inspect_pick_key: enter at ({x:.1}, {y:.1})"));
        self.browser_send(Cmd::InspectAt { x, y });
        self.browser_say("Inspecting element\u{2026}".to_string(), cx);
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
            browser::viewer::cursio_log(format!("inspect_pick_click: ({x:.1}, {y:.1})"));
            self.browser_send(Cmd::InspectAt { x, y });
            self.browser_say("Inspecting element\u{2026}".to_string(), cx);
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
                Some(PageKey::ToTerminal) => self.focus_current(window, cx),
                Some(PageKey::Address) => self.browser_edit_address(window, cx),
                Some(PageKey::Reload) => self.browser_send(Cmd::Reload),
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

    /// Text as an input method would type it (the scripted runs' `type`): into the address bar when the keyboard is there, or
    /// into the page. It is false when the keyboard is in neither.
    pub(super) fn browser_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(field) = self.browser.field.clone()
            && field.read(cx).focus.is_focused(window)
        {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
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

    /// Renders the browser as a full terminal-sized pane card over the workspace pane area `area` (`self.browser.window_open`).
    pub(super) fn render_browser_window(&self, area: Rect, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        self.browser.keys.set(self.browser.focus.is_focused(window));
        let live = matches!(self.browser.conn, Conn::Live(_));
        let header = div()
            .flex_none()
            .h(px(WINDOW_BAR_HEIGHT))
            .px(px(12.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(glyph(assets::GLOBE, controls::ICON, theme.text_dim))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child("Browser"),
                    ),
            )
            .child(div().flex_1().min_w_0().child(self.browser_address(live, NAV_HEIGHT, true, true, window, cx)))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(probe::named(
                        controls::icon_button("browser-window-close", assets::CLOSE, theme)
                            .tooltip(widgets::tip("Close browser window", None, Some("Esc".to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.close_browser_window(window, cx);
                            })),
                        || "browser-window-close".to_string(),
                    )),
            );
        let body = self.browser_body(area.w, false, window, cx);
        let pane_focus = self
            .focused_pane()
            .filter(|_| !self.browser_has_keyboard(window) && !self.browser_address_has_keyboard(window, cx))
            .map(|pane| pane.focus_handle(cx));
        let mut card = div()
            .id("browser-window")
            .absolute()
            .left(px(area.x))
            .top(px(area.y))
            .w(px(area.w))
            .h(px(area.h))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(CARD_RADIUS))
            // A pane's own tone, and solid: nothing of the panes under it reads through the page.
            .tone(&theme, Tone::Raised)
            // What is under the window is not for the pointer: not to be hovered, scrolled or pressed through the page. Except while an edge is
            // being dragged: the drag listens in the window's root, which an occluding card would hide the pointer from as it crosses.
            .when(!self.edge_is_dragged(), |this| this.occlude())
            .text_color(theme.text)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.browser_card_key(event, false, window, cx)));
        if let Some(focus) = pane_focus {
            card = card.track_focus(&focus);
        } else if !live {
            card = card.track_focus(&self.browser.focus);
        }
        probe::named(card.child(header).child(body), || "browser-window".to_string()).into_any_element()
    }

    /// What stands under the head of the browser, in its card and in its pane (`in_pane`): the page with its strip of pages and the line of what the agent does, or the
    /// block that says why there is none, and the line at the foot. `width` is the room it has.
    pub(super) fn browser_body(&self, width: f32, in_pane: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The window is a page of its own, not a row of a list: the block takes the room that is left under the head and
        // above the line of how things stand, and has its words in the middle of it.
        let block = |phase: Phase, title: String| state_block(phase, Room::Page, title, &theme);
        let page = |block: controls::StateBlock| div().flex_1().min_h_0().flex().flex_col().child(block);
        // A failure of the browser always has the line that says why under its sentence, and the button that asks again.
        let again = |start: bool, cx: &mut Context<Self>| {
            Way::retry("browser-try-again", cx.listener(move |this, _: &ClickEvent, _, cx| this.browser_begin(start, cx)))
        };
        let mono = SharedString::from(self.config.font.family.clone());
        let driving = self.browser.agent.busy
            || self.browser.agent.lines.last().is_some_and(|(_, at)| at.elapsed() < DRIVING_FOR);
        match &self.browser.conn {
            Conn::NoBrowser(standing) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(page(self.no_browser_block(standing, cx)))
                .child(self.browser_status(width, in_pane, window, cx))
                .into_any_element(),
            Conn::Failed(why) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.browser_remote_ports_bar(cx))
                .children(self.browser_local_ports_bar(cx))
                .child(page(
                    StateBlock::failed(Room::Page, "The browser did not open", Why::said(why, mono), again(true, cx), &theme)
                        .named("state-browser-failed"),
                ))
                .child(self.browser_status(width, in_pane, window, cx))
                .into_any_element(),
            Conn::Disconnected => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.browser_remote_ports_bar(cx))
                .children(self.browser_local_ports_bar(cx))
                .child(page(
                    StateBlock::failed(Room::Page, "The browser stopped", Why::plain(BROWSER_STOPPED), again(true, cx), &theme)
                        .named("state-browser-stopped"),
                ))
                .child(self.browser_status(width, in_pane, window, cx))
                .into_any_element(),
            Conn::Starting => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(page(block(Phase::Loading, "Looking for the browser\u{2026}".to_string())))
                .child(self.browser_status(width, in_pane, window, cx))
                .into_any_element(),
            Conn::Off | Conn::Idle => {
                let has_local_port = !self.browser_local_ports(cx).is_empty();
                let how = if self.machine.is_some() {
                    "Type an address above, or localhost:PORT to forward it"
                } else if has_local_port {
                    "Type an address or click a port above"
                } else {
                    "Type an address above, or let an agent open one"
                };
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .children(self.browser_remote_ports_bar(cx))
                    .children(self.browser_local_ports_bar(cx))
                    .child(page(block(Phase::Empty, "Open a page".to_string()).icon(assets::GLOBE).hint(how).named("state-browser-idle")))
                    .child(self.browser_status(width, in_pane, window, cx))
                    .into_any_element()
            }
            Conn::Live(_) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.browser_remote_ports_bar(cx))
                .child(self.browser_tabs(cx))
                .child(self.browser_page(cx))
                .children(self.browser_agent(driving, cx))
                .child(self.browser_status(width, in_pane, window, cx))
                .into_any_element(),
        }
    }

    /// A key that comes up to the browser's card or to its pane (`in_pane`), from the page or the address that has the keyboard, or from the pane under the card
    /// that has it: Enter picks the element that is looked at, Esc ends a pick (and a card that has no page gives way: a pane stays), and the keys of the page that
    /// are the window's go where they go. What a card is typed on while the keyboard is in the pane under it is the pane's own.
    fn browser_card_key(&mut self, event: &KeyDownEvent, in_pane: bool, window: &mut Window, cx: &mut Context<Self>) {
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
            } else if !in_pane && !matches!(self.browser.conn, Conn::Live(_)) {
                self.close_browser_window(window, cx);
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
                    return;
                }
                Some(PageKey::ToTerminal) => {
                    self.focus_current(window, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }
        if !in_pane
            && !self.browser_has_keyboard(window)
            && !self.browser_address_has_keyboard(window, cx)
            && let Some(pane) = self.focused_pane()
            && !pane.shows_chat()
        {
            let view = pane.view.clone();
            view.update(cx, |view, cx| view.key_down(event, window, cx));
            cx.stop_propagation();
        }
    }

    /// 1-click `Open in Browser Panel` strip for remote dev server ports and configured forwards.
    fn browser_remote_ports_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let ports = self.browser_remote_ports(cx);
        if ports.is_empty() {
            return None;
        }
        let theme = self.theme;
        let first_remote = ports[0].remote;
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
                    controls::chip("browser-open-in-panel", format!("Open in Browser Panel (:{first_remote})"), theme)
                        .bright(true)
                        .tooltip(widgets::tip(
                            "Open in Browser Panel",
                            Some("Opens the remote port here"),
                            None,
                            theme,
                        ))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.browser_open_remote_port(first_remote, window, cx);
                        })),
                    || "browser-open-in-panel".to_string(),
                ))
                .children(ports.into_iter().map(|entry| {
                    let remote = entry.remote;
                    let listening = matches!(entry.state, Some(crate::forward::State::Listening));
                    let text = match (&entry.label, entry.local) {
                        (Some(label), Some(local)) if local != remote => format!(":{remote} \u{2192} :{local} ({label})"),
                        (Some(label), _) => format!(":{remote} ({label})"),
                        (None, Some(local)) if local != remote => format!(":{remote} \u{2192} :{local}"),
                        (None, _) => format!(":{remote}"),
                    };
                    let tip_detail = match entry.local {
                        Some(local) => format!("http://127.0.0.1:{local} \u{2190} 127.0.0.1:{remote}"),
                        None => format!("Forwards 127.0.0.1:{remote} over SSH and opens it here"),
                    };
                    // What listens is lit with the accent, and what does not is dim: the chip says no more than the port.
                    let chip = controls::chip(("browser-open-port", remote as usize), text, theme);
                    probe::named(
                        // accent: transient — the port chip while it listens
                        (if listening { chip.tint(theme.accent) } else { chip })
                            .tooltip(widgets::tip_with("Open in Browser Panel".to_string(), tip_detail, theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.browser_open_remote_port(remote, window, cx);
                            })),
                        move || format!("browser-open-port-{remote}"),
                    )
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
                    controls::chip("browser-open-local-port", format!("Open localhost:{first_port}"), theme)
                        .bright(true)
                        .tooltip(widgets::tip("Open local dev server", None, None, theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.browser_open_url(&format!("http://localhost:{first_port}"), window, cx);
                        })),
                    || "browser-open-local-port".to_string(),
                ))
                .children(ports.into_iter().map(|port| {
                    probe::named(
                        controls::chip(("browser-open-port", port as usize), format!(":{port}"), theme)
                            .tooltip(widgets::tip_with("Open in Browser".to_string(), format!("http://localhost:{port}"), theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.browser_open_url(&format!("http://localhost:{port}"), window, cx);
                            })),
                        move || format!("browser-open-port-{port}"),
                    )
                })),
        )
    }

    /// The bar: back, forward, reload (or stop), and the address, then (`tools`) the buttons that read the page for an agent and the one that opens it outside. It is `height`
    /// high: the card's 34, or the head's where the bar is the head of a pane. The address is typed in the bar where `typing` (the one field is in one place: a bar that is not
    /// the one that draws the page, in a tab that has two panes of the Browser, only says it).
    fn browser_address(&self, live: bool, height: f32, tools: bool, typing: bool, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let loading = live && self.browser.at.loading;
        let editing = typing && self.browser.field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window));
        let address = shown_address(&self.browser.at.url);
        let reload = if loading {
            probe::named(
                controls::icon_button("browser-reload", assets::CLOSE, theme)
                    .tooltip(widgets::tip("Stop loading", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.browser_send(Cmd::InputStop))),
                || "browser-reload".to_string(),
            )
        } else {
            probe::named(
                controls::icon_button("browser-reload", assets::RELOAD, theme)
                    .tooltip(widgets::tip("Reload", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.browser_send(Cmd::Reload))),
                || "browser-reload".to_string(),
            )
        };
        div()
            .flex_none()
            .h(px(height))
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(probe::named(
                controls::icon_button("browser-back", assets::ARROW_LEFT, theme)
                    .tooltip(widgets::tip("Back", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.browser_send(Cmd::Back))),
                || "browser-back".to_string(),
            ))
            .child(probe::named(
                controls::icon_button("browser-forward", assets::ARROW_RIGHT, theme)
                    .tooltip(widgets::tip("Forward", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.browser_send(Cmd::Forward))),
                || "browser-forward".to_string(),
            ))
            .child(reload)
            .child(div().w(px(4.0)))
            .child(probe::named(
                // The one well of the bar: sunken, and the ring only while the address is being typed.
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
                    .child(glyph(assets::GLOBE, controls::ICON, theme.text_dim))
                    .child(match (&self.browser.field, editing) {
                        (Some(field), true) => div()
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.browser_address_key(event, window, cx)))
                            .child(field.clone())
                            .into_any_element(),
                        _ => div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(if address.is_empty() { theme.text_faint } else { theme.text })
                            .child(SharedString::from(if address.is_empty() { "Type an address".to_string() } else { address }))
                            .into_any_element(),
                    }),
                || "browser-url".to_string(),
            ))
            .when(tools, |bar| {
                bar.child(div().w(px(4.0)))
                    .child(self.browser_annotate_button(cx))
                    .child(self.browser_mode_button(
                        "browser-inspect",
                        assets::SCAN,
                        inspect_state(
                            &self.browser.conn,
                            &self.browser.at,
                            self.browser.pending.as_deref(),
                            self.browser.inspect_mode,
                        ),
                        INSPECT_HELP,
                        |this, window, cx| this.toggle_browser_inspect(window, cx),
                        cx,
                    ))
                    .child(self.browser_mode_button(
                        "browser-area-shot",
                        assets::MAXIMIZE,
                        if self.browser.pick.is_on() { InspectState::On } else { InspectState::Ready },
                        AREA_HELP,
                        |this, window, cx| this.toggle_browser_area(window, cx),
                        cx,
                    ))
                    // The way out when a page asks for what this browser has not (a passkey, a security key, a saved password): the block cannot see that a page
                    // asked and was refused (`t3` of `build97_p3_threads_browser_computers`), so the way to the person's own browser is on every page that has an address.
                    .children(external_page(&self.browser.at.url).map(|_| {
                        probe::named(
                            controls::icon_button("browser-open-outside", assets::OPEN, theme)
                                .tooltip(widgets::tip("Open this page in your browser", Some("Where your passkeys, security keys and saved passwords work"), None, theme))
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.browser_open_page_outside(cx))),
                            || "browser-open-outside".to_string(),
                        )
                    }))
            })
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
                .rounded(px(design::R_CONTROL))
                .tone(&theme, Tone::Floating)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .text_size(px(12.0))
                .text_color(theme.text)
                .child(div().flex_1().min_w_0().child("Passkeys and security keys do not work in this block"))
                .child(probe::named(
                    controls::chip("browser-passkey-open", "Open in your browser", theme)
                        .bright(true)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.browser_open_page_outside(cx))),
                    || "browser-passkey-open".to_string(),
                ))
                .child(probe::named(
                    controls::icon_button("browser-passkey-dismiss", assets::CLOSE, theme)
                        .tooltip(widgets::tip("Dismiss", None, None, theme))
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
                    .rounded(px(controls::RADIUS))
                    .cursor_pointer()
                    .hover_tone(&theme, Tone::Raised)
                    .pressed_tone(&theme, Tone::Raised)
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
    #[cfg(unix)]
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
    /// new one.
    fn browser_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .flex_none()
            .h(px(TABS_HEIGHT))
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .overflow_hidden()
            .children(self.browser.tabs.iter().map(|tab| {
                let n = tab.n;
                let current = tab.current;
                probe::named(
                    div()
                        .id(("browser-tab", n))
                        .flex_none()
                        .h(px(22.0))
                        .min_w(px(48.0))
                        .max_w(px(140.0))
                        .pl(px(9.0))
                        .pr(px(3.0))
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .rounded(px(design::R_SMALL))
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .text_color(if current { theme.text } else { theme.text_dim })
                        // The one that is shown has the tone of a choice that is made; the others take a tone when pointed at.
                        .when(current, |tab| tab.selected_tone(&theme, Tone::Raised))
                        .when(!current, |tab| tab.hover_tone(&theme, Tone::Raised))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, _| this.browser_send(Cmd::Tab { index: n })))
                        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(tab_label(tab))))
                        .child(probe::named(
                            controls::small_button(("browser-tab-close", n), assets::CLOSE, theme).on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    this.browser_send(Cmd::CloseTab { index: Some(n) });
                                    cx.stop_propagation();
                                },
                            )),
                            move || format!("browser-tab-close-{n}"),
                        )),
                    move || format!("browser-tab-{n}"),
                )
            }))
            .child(probe::named(
                controls::icon_button("browser-newtab", assets::PLUS, theme)
                    .tooltip(widgets::tip("New tab", None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.browser_send(Cmd::NewTab { url: None });
                        this.browser_edit_address(window, cx);
                    })),
                || "browser-newtab".to_string(),
            ))
    }

    /// The page: its latest picture, kept whole in the place and the middle of it, with the ring where the agent clicked. It is a
    /// well, so that what is not covered by the picture is a tone and not a line; that the agent is driving is said by the strip
    /// under it. Everything the mouse and the keyboard do here goes to the page.
    fn browser_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let area = self.browser.area.clone();
        let this = cx.weak_entity();
        let blank = !self.browser.at.loading && (self.browser.at.url.is_empty() || self.browser.at.url == "about:blank");
        let (viewport, shot) = match &self.browser.picture {
            Some(picture) => (Some((picture.vw, picture.vh)), (!blank).then(|| picture.image.clone())),
            None => (None, None),
        };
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
                .rounded_full()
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
                                .rounded(px(crate::design::R_SMALL))
                                .border_2()
                                // accent: transient — the box under the pointer in inspect mode (edge)
                                .border_color(theme.accent)
                                // accent: transient — the box under the pointer in inspect mode (fill)
                                .bg(theme.accent.opacity(0.20))
                                .child(
                                    div()
                                        .size_full()
                                        .rounded(px(crate::design::R_SMALL))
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
                                .rounded(px(crate::design::R_SMALL))
                                .border_1()
                                .border_color(theme.on_fill.opacity(0.35))
                                // accent: transient — the label on the inspect box over the browser page
                                .bg(theme.accent)
                                .text_size(px(10.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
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
                .tone(&theme, Tone::Sunken)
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
                // The back and forward buttons of a mouse do what the toolbar's arrows do.
                .on_mouse_down(
                    MouseButton::Navigate(gpui_kit::NavigationDirection::Back),
                    cx.listener(|this, event: &MouseDownEvent, _, _| this.browser_navigate(event.button)),
                )
                .on_mouse_down(
                    MouseButton::Navigate(gpui_kit::NavigationDirection::Forward),
                    cx.listener(|this, event: &MouseDownEvent, _, _| this.browser_navigate(event.button)),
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
                .when(self.browser.picture.is_none() || blank, |page| {
                    if blank {
                        page.child(
                            div().size_full().flex().flex_col().child(
                                state_block(Phase::Empty, Room::Page, "Open a page", &theme)
                                    .icon(assets::GLOBE)
                                    .hint("Type an address above, or let an agent open one"),
                            ),
                        )
                    } else {
                        page.child(
                            div().size_full().flex().flex_col().child(
                                state_block(Phase::Loading, Room::Page, "Loading the page\u{2026}", &theme),
                            ),
                        )
                    }
                })
                .when(self.browser.inspect_mode, |page| {
                    page.child(browser_banner(
                        "browser-inspect-banner",
                        "Click an element to add it to the prompt (Esc cancels)",
                        &theme,
                    ))
                })
                .when(self.browser.annotate.is_on(), |page| page.child(self.browser_annotate_hint()))
                .when(self.browser.pick.is_on(), |page| {
                    page.child(browser_banner(
                        "browser-area-banner",
                        "Drag over the page to add that part to the prompt (Esc cancels)",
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
    fn browser_agent(&self, driving: bool, cx: &mut Context<Self>) -> Option<impl IntoElement> {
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
                    .rounded(px(design::R_SMALL))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .text_color(theme.text_dim)
                    .hover_tone(&theme, Tone::Raised)
                    .tooltip(widgets::tip(
                        "Take over browser control",
                        Some("Pauses the agent's browser actions while you use the page"),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.browser_take_over(cx);
                    }))
                    .child("Take over"),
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
                    .rounded(px(design::R_SMALL))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .selected_tone(&theme, Tone::Raised)
                    .hover_tone(&theme, Tone::Raised)
                    .tooltip(widgets::tip(
                        "Hand control back to the agent",
                        Some("Lets the agent drive the browser again"),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.browser_hand_back(window, cx);
                    }))
                    .child("Hand back"),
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
                        "You have control".into(),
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
                        let dot = if driving && last {
                            widgets::breathing(widgets::dot(theme.working(), 6.0), "browser-driving")
                        } else {
                            widgets::dot(theme.text_faint, 6.0).into_any_element()
                        };
                        line(
                            dot,
                            theme.text_dim,
                            SharedString::from(text.clone()),
                            Some(*at),
                            last.then(take_over_btn),
                        )
                    }))
                    .when(lines.is_empty(), |strip| {
                        let dot = if driving {
                            widgets::breathing(widgets::dot(theme.working(), 6.0), "browser-driving")
                        } else {
                            widgets::dot(theme.text_faint, 6.0).into_any_element()
                        };
                        strip.child(line(dot, theme.text_dim, "The agent is driving".into(), None, Some(take_over_btn())))
                    }),
                || "browser-agent".to_string(),
            ))
        }
    }

    /// The line at the foot: how the page stands (or what the browser refused), and the way back to the terminal (which a pane of the Browser, `in_pane`, has none of:
    /// the keyboard is in it, and leaves it as it leaves any pane).
    fn browser_status(&self, width: f32, in_pane: bool, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let said = self.browser.said.as_ref().filter(|(_, at)| at.elapsed() < SAID_FOR).map(|(text, _)| text.clone());
        let at = &self.browser.at;
        let title = at.title.trim();
        let standing = match (&said, at.loading) {
            (Some(text), _) => text.clone(),
            (None, true) if title.is_empty() => "Loading\u{2026}".to_string(),
            (None, true) => format!("Loading\u{2026} {title}"),
            (None, false) if title.is_empty() => shown_address(&at.url),
            (None, false) => title.to_string(),
        };
        let kept = self.browser.focus.is_focused(window);
        let error_count = self.browser.errors.len();
        let error_label = if error_count == 1 {
            "1 error".to_string()
        } else {
            format!("{error_count} errors")
        };
        let is_info_notice = said.as_deref().is_some_and(is_info_notice);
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
                    .text_color(if said.is_some() {
                        if is_info_notice { theme.text_dim } else { theme.danger }
                    } else {
                        theme.text_faint
                    })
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
                        .rounded(px(design::R_SMALL))
                        .cursor_pointer()
                        // The red is in the words and the dot, not in a tile behind them.
                        .text_color(theme.danger)
                        .hover_tone(&theme, Tone::Raised)
                        .tooltip(widgets::tip(
                            "Add console errors to the prompt",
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
            .when(!in_pane, |row| {
                row.child(probe::named(
                    div()
                        .id("browser-terminal")
                        .flex_none()
                        .h(px(18.0))
                        .px(px(6.0))
                        .flex()
                        .items_center()
                        .rounded(px(design::R_SMALL))
                        .cursor_pointer()
                        .text_color(if kept { theme.text_dim } else { theme.text_faint })
                        .hover_tone(&theme, Tone::Raised)
                        .tooltip(widgets::tip("Back to the terminal", None, Some(terminal_keys().to_string()), theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.focus_current(window, cx);
                            cx.notify();
                        }))
                        .child(SharedString::from(if width >= 300.0 {
                            format!("Return to the terminal  {}", terminal_keys())
                        } else {
                            format!("Terminal  {}", terminal_keys())
                        })),
                    || "browser-terminal".to_string(),
                ))
            })
    }

    // ---- no browser ------------------------------------------------------------

    /// What the card says where there is no browser to show, by how the browser stands, and the buttons that go with it (the ones of the card in
    /// Settings, so that a person who meets it here has the way out here): a browser that was not found is installed or chosen, one that was chosen
    /// and is not there is chosen again or given up, and where the browser cannot run yet there is the sentence and nothing to press.
    fn no_browser_block(&self, standing: &browser::Standing, cx: &mut Context<Self>) -> StateBlock {
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let choose = cx.listener(|this, _: &ClickEvent, _, cx| this.browser_choose(cx));
        match standing {
            browser::Standing::NotOnThisSystemYet => {
                state_block(Phase::Empty, Room::Page, "The Browser is not on Windows yet", &theme)
                    .icon(assets::GLOBE)
                    .hint("It comes in a later build")
                    .named("state-browser-nobrowser")
            }
            browser::Standing::ChosenMissing { path } => {
                let block = StateBlock::failed(
                    Room::Page,
                    "The browser you chose is not there",
                    Why::said(&browser::place_of(path), mono),
                    Way::new("browser-choose", "Choose a browser\u{2026}", choose),
                    &theme,
                );
                // A choice that is the config's own can be taken out here; one that `CURSIO_BROWSER` names is the variable's, and the line says so.
                let block = match self.config.browser_path.is_some() {
                    true => block
                        .also("browser-use-found", "Use the one Cursio finds", cx.listener(|this, _: &ClickEvent, _, cx| this.browser_write_path(String::new(), cx)))
                        .hint(NO_BROWSER_CHOSEN),
                    false => block.hint(NO_BROWSER_VARIABLE),
                };
                block.named("state-browser-nobrowser")
            }
            _ => StateBlock::failed(
                Room::Page,
                "No browser to show",
                Why::plain(NO_BROWSER_LINE),
                Way::new("browser-install", "Install Chrome", cx.listener(|_, _: &ClickEvent, _, cx| crate::links::open(browser::CHROME_PAGE, cx))),
                &theme,
            )
            .also("browser-choose", "Choose a browser\u{2026}", choose)
            .hint(NO_BROWSER_NAMED)
            .named("state-browser-nobrowser"),
        }
    }

    /// `Choose a browser…`: the system's file picker (a script answers it with `answer_paths`) for a program or, on a Mac, an app, written as the key
    /// `browser_path`.
    fn browser_choose(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose".into()) });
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

    /// What the panel shows, in words, for the harness.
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
        if browser.window_open {
            out.push_str("browser window: open\n");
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
    fn the_browser_window_is_solid_in_every_look_and_its_words_are_read_on_it() {
        use crate::theme::{contrast, over, schemes};
        for scheme in schemes::all() {
            for theme in [Theme::from_scheme(scheme), Theme::from_scheme(scheme).glassy()] {
                let fill = design::fill(&theme, Tone::Raised);
                assert_eq!(fill.a, 1.0, "{}: what is under the window shows through it", scheme.name);
                for (what, ink) in [("words", theme.text), ("quiet words", theme.text_dim)] {
                    let seen = contrast(over(ink, fill), fill);
                    assert!(seen >= 4.5, "{}: the {what} of the window are {seen} to 1 on its fill (glass: {})", scheme.name, theme.glass);
                }
            }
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
    fn the_browsers_pictures_are_asked_for_only_while_something_shows_them() {
        assert!(!browser_wanted_when(false));
        assert!(browser_wanted_when(true));
    }

    #[test]
    fn a_page_asked_for_while_the_browser_is_being_reached_is_kept_and_not_lost() {
        assert_eq!(address_meets(&Conn::Starting), Meets::Keep, "a link of the chat opens the card and the page together");
        assert_eq!(address_meets(&Conn::Off), Meets::KeepAndStart);
        assert_eq!(address_meets(&Conn::Idle), Meets::KeepAndStart);
        assert_eq!(address_meets(&Conn::Disconnected), Meets::KeepAndStart);
        assert_eq!(address_meets(&Conn::Failed("refused".to_string())), Meets::KeepAndStart);
        // Mended to the new fact (build259): the state carries how the browser stands.
        assert_eq!(address_meets(&Conn::NoBrowser(browser::Standing::NotFound)), Meets::Nothing);
    }

    #[test]
    fn what_is_said_in_the_foot_is_told_from_a_refusal() {
        for info in [
            "Click any element on the page to inspect it for the agent",
            "Hover to highlight an element, pick one to add it to the prompt",
            "Inspecting element\u{2026}",
            "Added 2 console errors to the prompt",
            "Open a page first, then click Area to pick a part of it",
            "Drag over the page to pick the part to add to the prompt",
            "Cutting out the part of the page\u{2026}",
            "Added the area screenshot to the prompt",
            "Added the element to the prompt (Claude Code)",
        ] {
            assert!(is_info_notice(info), "{info}");
        }
        for trouble in ["That part is too small: drag over a larger part of the page", "The picture was not kept: no room", "not understood: x"] {
            assert!(!is_info_notice(trouble), "{trouble}");
        }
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
            assert!(!says_sent(&said) && is_info_notice(&said), "{said}");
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

    #[cfg(unix)]
    fn stand_in_live() -> Conn {
        let (out_stream, _in_stream) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
        let (tx, _rx) = mpsc::channel();
        Conn::Live(Live {
            link: Arc::new(Link::new(out_stream)),
            out: tx,
            queued: Arc::new(Mutex::new(VecDeque::new())),
            _reading: Task::ready(()),
        })
    }

    #[cfg(unix)]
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
        #[cfg(unix)]
        use gpui_kit::{AnyWindowHandle, Entity};

        #[cfg(unix)]
        fn browser_window(
            cx: &mut TestAppContext,
            conn: Conn,
            at: At,
        ) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
            kit::window(cx, |_, cx| {
                let config = Config::default();
                let scheme = crate::theme::schemes::default_for(Appearance::Dark);
                let look = look::Look::new(scheme, false);
                let theme = look.dress(scheme);
                let session = Session::connect(false).expect("an embedded session");
                let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
                let mut browser = Browser::new(cx);
                browser.conn = conn;
                browser.at = at;
                browser.used = true;
                browser.window_open = true;
                browser.open_tabs.insert(1);
                browser.active_tab = Some(1);
                Workspace {
                    theme,
                    tabs: vec![Tab {
                        id: 1,
                        name: None,
                        pinned: false,
                        kept_with: None,
                        root: Node::Leaf(1),
                        focused: 1,
                        zoomed: None,
                    }],
                    active: 0,
                    panes: HashMap::new(),
                    next_tab: 2,
                    session,
                    config,
                    default_font_size: 13.0,
                    font_size: 13.0,
                    machine: None,
                    machines,
                    far: None,
                    history: history::Cache::new(history::Place::Nowhere),
                    in_front: true,
                    extras: Extras {
                        machines: Vec::new(),
                        machine: None,
                        style: Default::default(),
                        fullscreen: None,
                        rail_side: Default::default(),
                        rail_at: None,
                        rail_sort: crate::rail::SortMode::from_saved(None),
                    },
                    reported_attention: 0,
                    layout: Layout::default(),
                    surface: std::cell::Cell::new(crate::workspace::one_surface::Surface::GROUND),
                    drag: None,
                    tab_scroll: ScrollHandle::new(),
                    folded: HashSet::new(),
                    locked: HashSet::new(),
                    strip_seen: (0.0, 0, false),
                    strip_settling: false,
                    strip_pass: Default::default(),
                    strip_expanded: false,
                    arrived: None,
                    closed: Vec::new(),
                    closing_pinned: Default::default(),
                    closing_project: Default::default(),
                    leaving: Vec::new(),
                    spare: Rc::default(),
                    strip_folded: Default::default(),
                    strip_listed: Default::default(),
                    full_screen: Default::default(),
                    bar_away: Default::default(),
                    chip_width: Rc::default(),
                    files: FilesPanel::default(),
                    browser,
                    sidebar: sidebar::SidebarState::new(None, false),
                    projects: Projects::default(),
                    facts: Default::default(),
                    files_menu: None,
                    files_menu_focus: None,
                    pane_menu: None,
                    pane_menu_focus: None,
                    menu_return_focus: None,
                    pick: None,
                    pick_focus: cx.focus_handle(),
                    adopting: None,
                    ask_hints: 0,
                    peek_focus: cx.focus_handle(),
                    screen_first: false,
                    switching: Default::default(),
                    persist: false,
                    appearance_chosen: false,
                    look,
                    save_task: None,
                    last_saved: String::new(),
                    window_state: None,
                    renaming: None,
                    flashes: 0,
                    notes: 0,
                    not_agents: HashSet::new(),
                    mark_menu: None,
                    mark_focus: cx.focus_handle(),
                    standings: HashMap::new(),
                    looking_there: None,
                    asked: Vec::new(),
                    queue_view: HashMap::new(),
                    last_find: String::new(),
                    overview: None,
                    gallery: false,
                    palette: None,
                    palette_events: None,
                    goto: goto::Goto::new(&[]),
                    task: None,
                    candidates: Vec::new(),
                    found: HashSet::new(),
                    scanned: true,
                    _scan: None,
                    _quiet: None,
                    _news: None,
                    elsewhere: elsewhere::Elsewhere::default(),
                    runs: schedules::Runs::default(),
                    remote_history: None,
                    schedules_open: None,
                    carrying: None,
                    drop_look: Default::default(),
                    tab_gap: None,
                    parked_panes: Vec::new(),
                    park: Default::default(),
                    float: Default::default(),
                    empty_focus: cx.focus_handle(),
                    keys: Default::default(),
                    _subscriptions: Vec::new(),
                    plugins: Vec::new(),
                    plugin_state: super::plugins::State::default(),
                    pending_carry_on: HashMap::new(),
                    tab_pill: super::pill::Pills::default(),
                    notices: super::notice::Notices::default(),
                    notices_list: Default::default(),
                    last_window_title: String::new(),
                    update: super::update_notice::Notice::default(),
                    secure_on: false,
                    limit_waits: Default::default(),
                    muted: Default::default(),
                    idle: super::asleep_watch::Idle::default(),
                    warm: super::warm_watch::Warm::default(),
                    awake: super::awake::Awake::default(),
                    chosen: Default::default(),
                    colours: super::project_colour::Colours::default(),
                    viewer: None,
                    nav: Default::default(),
                    areas: Default::default(),
                    build: Default::default(),
                    even: Default::default(),
                    fades: Default::default(),
                    focus_edge: Default::default(),
                    pointer: Default::default(),
                    foot_menus: Default::default(),
                    start_kept: Default::default(),
                    empty_page: None,
                    pending_pages: HashSet::new(),
                    open_repo: Default::default(),
                    auto_clean: Default::default(),
                    key_run: Default::default(),
                    isolation: Default::default(),
                    last_editor: None,
                }
            })
        }

        #[cfg(unix)]
        #[gpui_kit::test]
        fn without_a_page_inspect_is_dim_with_its_own_tip_and_clicking_it_only_focuses_the_address_bar(cx: &mut TestAppContext) {
            for (conn, at) in [
                (Conn::Idle, At::default()),
                (stand_in_live(), At { tab: 1, url: "about:blank".into(), title: String::new(), loading: false }),
            ] {
                let (_guard, handle, view) = browser_window(cx, conn, at);
                kit::spots(cx, handle, "browser-");
                let (state, colour, help) = cx.update(|cx| {
                    let ws = view.read(cx);
                    assert_eq!(ws.browser_inspect_look().1, ws.theme.text_faint);
                    ws.browser_inspect_look()
                });
                assert_eq!(state, InspectState::NeedsPage);
                let _ = colour;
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

        #[cfg(unix)]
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

        #[cfg(unix)]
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
                    assert!(is_info_notice(&foot), "{what}: {foot}");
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

        #[cfg(unix)]
        #[gpui_kit::test]
        fn inspect_mode_supports_return_to_pick_escape_to_cancel_and_no_agent_clipboard_fallback(cx: &mut TestAppContext) {
            let page = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
            let (out_stream, in_stream) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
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

            // Deliver with no agent open: copies to clipboard, keeps Browser card open, and shows the clear notice.
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    ws.browser_deliver_to_agent(
                        "Browser element on \"App\" (http://127.0.0.1:3000/):\nSelector: button#save.primary".into(),
                        ELEMENT_ADDED,
                        Some(window),
                        cx,
                    );
                    assert!(ws.browser.window_open, "Browser card must stay open");
                    let said = ws.browser.said.as_ref().map(|(s, _)| s.as_str()).unwrap_or("");
                    assert_eq!(said, "No agent open \u{2014} copied to clipboard (paste with \u{2318}V)");
                });
            })
            .expect("window open");
        }

        #[cfg(unix)]
        #[gpui_kit::test]
        fn take_over_and_hand_back_buttons_switch_the_strip_and_send_commands_to_the_host(cx: &mut TestAppContext) {
            let page = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
            let (out_stream, in_stream) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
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
