//! The person's own web page, without a window and without a native handle: what the page is, where it may go, which keys are its and which are the window's, and how its
//! store is named. Everything the system's web view needs to decide is decided here, so that another system's view (a Windows one) is written against the same rules and nothing
//! of them lives in `macos.rs`.

use crate::config::BrowserView;
#[cfg(any(target_os = "macos", test))]
use sha2::{Digest, Sha256};
#[cfg(any(target_os = "macos", test))]
use std::path::Path;

/// A tab of the native page. The window numbers them as it opens them and never gives a number twice in a run.
pub type TabId = u32;

/// What the window uses of `browser_view`: the key says it, and where it does not (or says `native` where the system cannot), the answer is `mirror`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// The window can put a native view between its own content and its overlays (`Window::enable_window_composition`).
    pub composition: bool,
    /// The system keeps a web view's logins in a store that is named and stays between runs (`WKWebsiteDataStore dataStoreForIdentifier:`, macOS 14).
    pub persistent_store: bool,
}

/// What a window shows its browser with, by what the file says and what the system can do. This is the one place that decides it. `native` is wanted by the file, or by
/// `DEFAULT_VIEW` where the file says nothing, and is given only where both things above are there: a system that cannot keep a login between runs shows the pictures, as the
/// pane did before.
pub fn resolve(said: Option<BrowserView>, caps: Caps) -> BrowserView {
    let wanted = said.unwrap_or(DEFAULT_VIEW);
    if wanted == BrowserView::Native && caps.composition && caps.persistent_store { BrowserView::Native } else { BrowserView::Mirror }
}

/// What `browser_view` is where the file does not say: the system's own web view, wherever the system can show it (`resolve`). The pictures (`mirror`) are the way back that a file
/// can still ask for, and what a system that cannot show the page keeps.
pub const DEFAULT_VIEW: BrowserView = BrowserView::Native;

/// What a page is and says of itself: the address, the title, whether it is loading, whether it can go back and forward, why it did not load, and how far it is zoomed.
#[derive(Clone, Debug, PartialEq)]
pub struct PageState {
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub failed: Option<String>,
    pub zoom: f64,
}

impl Default for PageState {
    fn default() -> Self {
        PageState { url: String::new(), title: String::new(), loading: false, can_back: false, can_forward: false, failed: None, zoom: 1.0 }
    }
}

impl PageState {
    /// What the page calls itself, where it is a page: its title, and nothing for an address that did not load. The title that is left from the page before is not the name of a load that
    /// failed (the card in its place says `Can't reach` and the address), so a tab, a chip and the foot take the address that was asked for where they find no title. It is asked by the
    /// window's pane, which is in every build of the app, so it stands under no condition of a system's web view.
    pub fn own_title(&self) -> &str {
        if self.failed.is_some() { "" } else { self.title.as_str() }
    }
}

/// One thing a page said about itself: where it is, what it is called, that it loads or stopped, which way it can go in its history, and that it could not be loaded.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Url(String),
    Title(String),
    Loading(bool),
    History { back: bool, forward: bool },
    /// The page could not be loaded: what the system said.
    Failed(String),
}

#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
impl PageState {
    /// Takes a change in. A page that starts loading has not failed (yet), and one that is told to a new address forgets the failure of the old.
    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Url(url) => {
                if url != self.url {
                    self.failed = None;
                }
                self.url = url;
            }
            // A page's own words, as the title of a program is: without the characters that turn a line round (`wire::without_turning`).
            Change::Title(title) => self.title = crate::wire::without_turning(&title).into_owned(),
            Change::Loading(loading) => {
                if loading {
                    self.failed = None;
                }
                self.loading = loading;
            }
            Change::History { back, forward } => {
                self.can_back = back;
                self.can_forward = forward;
            }
            Change::Failed(why) => {
                self.loading = false;
                self.failed = Some(why);
            }
        }
    }
}

/// Where a navigation of a page is asked for.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The page itself.
    Main,
    /// A frame inside it.
    Frame,
    /// A new window: a link with `target=_blank`, `window.open`.
    NewWindow,
}

/// What the page is told to do with a navigation.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Navigation {
    Allow,
    /// Not followed: the address is of a kind that leaves the page or the web.
    Cancel,
    /// A new browser tab of the window is opened at the address.
    NewTab(String),
}

/// Whether `address` is a page of the web the person may be taken to: `http` or `https`, with a host, with no space or control character in it and no `user@` before the
/// host (a page that dresses a host up as another: `https://example.com@elsewhere/`). It is the rule of `external_page` of the window, said once for the native page.
pub fn allowed_page(address: &str) -> bool {
    let address = address.trim();
    let Some(rest) = after_web_scheme(address) else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !address.chars().any(|ch| ch.is_whitespace() || ch.is_control()) && !authority.contains('@') && !authority.is_empty() && !authority.starts_with(':')
}

/// What follows `http://` or `https://` at the start of `address`, however the scheme's letters are cased (a scheme is the same in either case).
fn after_web_scheme(address: &str) -> Option<&str> {
    ["https://", "http://"].into_iter().find_map(|scheme| {
        let head = address.get(..scheme.len())?;
        head.eq_ignore_ascii_case(scheme).then(|| &address[scheme.len()..])
    })
}

/// The documents a frame has of its own, besides the web: they are made by the page and leave nothing.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
fn frame_document(address: &str) -> bool {
    let address = address.trim();
    ["about:blank", "about:srcdoc"].contains(&address) || address.starts_with("data:") || address.starts_with("blob:")
}

/// What a navigation to `address` is. The page itself goes to the web and to `about:blank` and nowhere else (never to a file of the computer, a script, a program of the system);
/// a frame also to the documents a page makes; a new window is a new tab at an address of the web, and nothing when it is not one.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub fn navigation(address: &str, place: Place) -> Navigation {
    match place {
        Place::Main if allowed_page(address) || address.trim() == "about:blank" => Navigation::Allow,
        Place::Frame if allowed_page(address) || frame_document(address) => Navigation::Allow,
        Place::NewWindow if allowed_page(address) => Navigation::NewTab(address.trim().to_string()),
        _ => Navigation::Cancel,
    }
}

/// What a person is told of a window that a page asked for and that opens no tab: that the page opened it by itself, with no press of theirs behind it (only a system that tells the program of those asks),
/// or that a press asked for an address that is no page of the web (`navigation`'s words for a link that leaves it). A blank window is not told of: pages ask for one to fill in themselves.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
pub fn window_refusal(address: &str, by_a_person: bool) -> Option<Refusal> {
    if !by_a_person {
        return Some(Refusal::Popup);
    }
    let blank = address.trim().is_empty() || address.trim() == "about:blank";
    match navigation(address, Place::NewWindow) {
        Navigation::NewTab(_) => None,
        Navigation::Allow | Navigation::Cancel => (!blank).then_some(Refusal::Address),
    }
}

/// Why a thing was not done for a page, which the window says in a line. Only a system's web view makes one (`Event::Refused`): the Mac's, and the one of Windows in the build that has it.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A download, of the file with this name (empty when the page did not say).
    Download(String),
    /// A link to a kind of address that the page is not taken to.
    Address,
    /// A file that the web view cannot show and would hand over as a download.
    Unshowable,
    /// A window that the page opened by itself, with no press of the person behind it.
    Popup,
}

/// Whether the foot of the window tells that the page of `tab` stopped and was loaded again (`Event::Crashed`): it does where that is the person's page in front (`front`, none where the agent's page is in view instead), and for no other. A
/// page in another tab is brought back with no word, since the foot speaks of the page in view and the person finds the other one loaded when its tab comes to the front, and a tab that is closed has no page to speak of.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), test))]
pub fn crash_is_told(tab: TabId, front: Option<TabId>) -> bool {
    front == Some(tab)
}

/// The steps the page zooms by, as a browser has them.
pub const ZOOM_STEPS: [f64; 13] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

/// The zoom one step from `now`: the next larger (`by` above 0) or smaller (below 0) of `ZOOM_STEPS`, and 1.0 for 0. A level between two steps goes to the one beyond it.
pub fn step_zoom(now: f64, by: i32) -> f64 {
    if by == 0 {
        return 1.0;
    }
    let now = if now.is_finite() { now } else { 1.0 };
    let steps = &ZOOM_STEPS;
    if by > 0 {
        steps.iter().copied().find(|step| *step > now + 0.001).unwrap_or(steps[steps.len() - 1])
    } else {
        steps.iter().rev().copied().find(|step| *step < now - 0.001).unwrap_or(steps[0])
    }
}

/// A zoom as the percent the menu says: `1.1` is `110`.
pub fn percent(zoom: f64) -> u32 {
    (zoom * 100.0).round().clamp(0.0, 1000.0) as u32
}

/// How far a page is zoomed when it opens, from the key `browser_zoom` (in percent): `100` is the page as it is. A number past the ends of the steps is held to them, as the file's
/// own is when it is read (`Config::settled`), so that a page is never given a zoom that its own keys cannot reach.
pub fn opening_zoom(percent: u32) -> f64 {
    f64::from(percent.clamp(crate::config::BROWSER_ZOOM_LEAST, crate::config::BROWSER_ZOOM_MOST)) / 100.0
}

/// A zoom as the first line of the `...` menu and the line in the foot say it: `Zoom 110%`.
pub fn zoom_words(zoom: f64) -> String {
    tr_f!("Zoom {percent}%", percent = percent(zoom))
}

/// What a browser does that the window has a way to ask for: the keys and the menu say the same words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Address,
    Reload,
    /// Reload with Shift: the page again from the server, with no cache.
    HardReload,
    Back,
    Forward,
    ToTerminal,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Find,
}

/// A key as the keyboard of the system gave it, without the window's types: `secondary` is Command on a Mac and Control on a PC.
#[derive(Clone, Copy, Debug)]
pub struct Chord<'a> {
    pub key: &'a str,
    pub secondary: bool,
    /// Control held on top of the secondary modifier (always false on a PC, where Control is the secondary one).
    pub ctrl: bool,
    /// Option (Alt) held on top of it.
    pub alt: bool,
    pub shift: bool,
}

/// A key that the web view of Windows saw before the page did, and that the window keeps (one of its chords), in plain words: the key as the toolkit names it (`t`, `tab`, `f6`, and the sign that a key
/// types with Shift spent on it) and the modifiers held. It has no text of its own on purpose: a chord is no typing, so one that nothing binds is never typed into a field.
#[cfg(all(windows, feature = "native-browser"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stroke {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Whose a key is while the native page has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// The page's, and the system's editing commands (copy, paste, select all, undo): nothing is done in the window, and the key goes on to the web view.
    Page,
    /// The window's own (the tabs, the palette, the panes): the key is left to the window's keymap, which the web view does not see.
    Window,
    /// The browser's: the window does what the word says.
    Browser(Act),
}

/// Whose `chord` is. Only a key with the secondary modifier can be the window's or the browser's: a bare key, with Shift, Option or Control, is typed in the page. Of those with
/// the modifier (and no Option or Control as well) the page keeps what a text field and the system's menu have (copy, cut, paste, select all, undo, the arrows, delete), the browser takes what a browser's keys are
/// (the address, reload, back and forward where the system says them so, zoom, find, back to the pane before), and every other is the window's.
pub fn route(chord: &Chord, pc: bool) -> Route {
    if !chord.secondary {
        return Route::Page;
    }
    // Option or Control on top of the secondary modifier makes it another chord (Control-Command-F is the system's full screen, Option-Command-T opens a Terminal): the browser's
    // keys are the plain ones, and what is more than plain is the window's.
    if chord.alt || chord.ctrl {
        return Route::Window;
    }
    match chord.key {
        "." => Route::Browser(Act::ToTerminal),
        "l" => Route::Browser(Act::Address),
        "r" if chord.shift => Route::Browser(Act::HardReload),
        "r" => Route::Browser(Act::Reload),
        "[" if !pc => Route::Browser(Act::Back),
        "]" if !pc => Route::Browser(Act::Forward),
        "f" if !chord.shift => Route::Browser(Act::Find),
        "=" | "+" => Route::Browser(Act::ZoomIn),
        "-" | "_" => Route::Browser(Act::ZoomOut),
        "0" => Route::Browser(Act::ZoomReset),
        "c" | "x" | "v" | "a" | "z" | "left" | "right" | "up" | "down" | "backspace" | "delete" => Route::Page,
        "y" if pc => Route::Page,
        _ => Route::Window,
    }
}

/// The identifier of the store that the person's pages keep their logins in. It is made of the folder that Cursio keeps its data in, so that a copy of Cursio that has a data folder
/// of its own (a trial window, a test) has a store of its own and shares no login with another, and the same folder gives the same store at every start, which is what keeps a login.
/// A number of 16 bytes, with the bits that make it a UUID of version 8 and the variant of RFC 4122: `WKWebsiteDataStore` is given a UUID.
#[cfg(any(target_os = "macos", test))]
pub fn store_identifier(root: &Path) -> [u8; 16] {
    let mut hash = Sha256::new();
    hash.update(b"cursio-person-web-store-v1\0");
    hash.update(root.to_string_lossy().as_bytes());
    let digest = hash.finalize();
    let mut id = [0u8; 16];
    id.copy_from_slice(&digest[..16]);
    id[6] = (id[6] & 0x0f) | 0x80;
    id[8] = (id[8] & 0x3f) | 0x80;
    id
}

/// The identifier as a UUID is written: eight, four, four, four and twelve hexadecimal digits.
#[cfg(any(target_os = "macos", test))]
pub fn uuid_text(id: [u8; 16]) -> String {
    let hex: String = id.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}
