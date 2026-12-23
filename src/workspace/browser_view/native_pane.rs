//! The pane of the Browser while the person's own pages are the system's web view (`browser_view = "native"`): the tabs of those pages, the place the page is put in, the keys that are
//! the page's and the keys that are the window's, the `...` menu, the find card, the history and the settings of the browser, the pick of an element for the agent, and the way
//! between the person's browser and the agent's. What a web view is and what it was told is `crate::browser::native`; this file is the window's side of it, and the one place of the
//! window that holds a `Host`.
//!
//! TWO BROWSERS, ONE PANE. The person's pages (`Source::Person`) are drawn by the system, keep their logins between runs in a store of their own (`crate::browser::profile`), and are
//! never given to the agent. The agent's browser is the Chromium it drives with `cursio browser`, and it is still shown as pictures (`Source::Agent`, everything else of
//! `browser_view.rs`): a page that an agent opens brings the pane to it, and a chip puts the person back to their own pages. Typing an address always opens it in the person's pages.
//!
//! WHERE THE PAGE STANDS. The system's view is not an element of the window: the window's composition gives a container that is put between what the window draws and what it draws
//! over it (`Window::enable_window_composition`), and the page card's prepaint puts that container in the card's rectangle (`Host::place`). A frame that does not draw the card hides
//! it, by a canvas at the end of the window's children (`native_sentinel`). Everything the window lays over its panes (menus, sheets, the palette) is drawn in one deferred
//! layer while the page is native (`workspace.rs`, `render`), so that it stands over the page and not under it.

use super::*;
use crate::browser::native::{
    self as web,
    history::History as Visited,
    model::{self, Act, Chord, PageState, Route, TabId},
    pick as picker, Events, Go, Host,
};
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
use crate::browser::native::model::Refusal;
use crate::browser::native::recents::Scope;
use crate::browser::profile;
use crate::config::BrowserView;
use log::warn;
use crate::design::{Form, Lit, Shaped, Tone};

mod suggest;
mod pick_elsewhere;
// The system's web view let go of when the system is short of memory, and the pages opened again when the Browser is shown.
mod sleep;
#[cfg(all(test, feature = "offscreen"))]
mod sleep_tests;
// The same let-go after ten minutes of the Browser out of sight, whatever the system says.
mod rest;
#[cfg(all(test, feature = "offscreen"))]
mod rest_tests;
#[cfg(all(feature = "offscreen", target_os = "macos"))]
mod stand_in;
#[cfg(all(test, windows, feature = "native-browser"))]
mod chords_tests;
#[cfg(all(test, feature = "offscreen"))]
mod find_tests;
#[cfg(all(test, feature = "offscreen"))]
mod scene_tests;
#[cfg(all(test, feature = "offscreen"))]
mod menu_tests;
#[cfg(all(test, feature = "offscreen"))]
mod suggest_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pick_tests;
#[cfg(all(test, feature = "offscreen", target_os = "macos"))]
mod pick_leaves_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod suggest_hangs_tests;
#[cfg(all(test, feature = "offscreen"))]
mod zoom_tests;
// A new blank tab does not bring the web view in front of the window's empty page while its own blank page loads.
#[cfg(all(test, feature = "offscreen"))]
mod blank_tab_tests;
// A page that did not load is called by its address, not by the title of the page before it.
#[cfg(all(test, feature = "offscreen"))]
mod failed_name_tests;
// However many tabs a pane has, the plus and the tab in front stay inside it.
#[cfg(all(test, feature = "offscreen"))]
mod tab_row_tests;
#[cfg(all(test, feature = "offscreen"))]
mod search_tests;
// Back, Forward and Reload are lit for what the page in front can do.
#[cfg(all(test, feature = "offscreen"))]
mod arrows_tests;
// `Clear browsing data` asks before it clears.
#[cfg(all(test, feature = "offscreen"))]
mod clear_data_tests;
// A link opens in the tab that shows it, or a blank one, or a new one, and never over the page in front.
#[cfg(all(test, feature = "offscreen"))]
mod link_tab_tests;
// The find card stands over the page and takes none of its place; Previous and Next are off while they have nowhere to go.
#[cfg(all(test, feature = "offscreen"))]
mod find_card_tests;
// The menu's `Hard reload` line.
#[cfg(all(test, feature = "offscreen"))]
mod hard_reload_line_tests;
// A page that did not load says what to try, under the reason.
#[cfg(all(test, feature = "offscreen"))]
mod failed_next_step_tests;
// `Ask agent` with several pages open: the question is about the page in front as its failure stands, and its address is told without what is private.
#[cfg(all(test, feature = "offscreen"))]
mod failure_pages_tests;
// A restart keeps the person's open pages.
#[cfg(all(test, feature = "offscreen"))]
mod restart_pages_tests;
// What the pane never does whatever a page says: lose what was typed in the address, or leave a failed page with no card, no reason or no way out.
#[cfg(all(test, feature = "offscreen"))]
mod page_law_tests;
// The address that a person types while a page does not load, another page comes to the front and the web view is let go of and made again: it is no page's, and nothing asks for it but Enter.
#[cfg(all(test, feature = "offscreen"))]
mod address_draft_tests;
// What a tab of the person's pages does from its opening to its closing, against a host that keeps what it was asked and the views it holds (`life_kit_tests` is the scene).
#[cfg(all(test, feature = "offscreen"))]
mod life_kit_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_life_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_switch_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_bar_tests;
#[cfg(all(test, feature = "offscreen"))]
mod sleep_cycles_tests;
// The zoom and the width of each tab come back with its page when the web view was let go of or the window starts again.
#[cfg(all(test, feature = "offscreen"))]
mod sleep_looks_tests;
// The page in front stays the page in front when a page cannot be opened again, and a page that was refused takes nobody else's look.
#[cfg(all(test, feature = "offscreen"))]
mod sleep_refused_tests;
// A web view that ends does not take the pages that were open from the layout.
#[cfg(all(test, feature = "offscreen"))]
mod down_pages_tests;
// A page of a chosen width stands narrower in its card, and what a click, a pick or a zoom does there.
#[cfg(all(test, feature = "offscreen"))]
mod width_tests;
// The viewport that the note of a picked element gives is the width that was chosen, through a preset, a typed width, a reload and a try again.
#[cfg(all(test, feature = "offscreen", target_os = "macos"))]
mod width_note_tests;
// The note of a picked element is in the draft of its Thread once, through a reload, a late word of the page that was left, and a restart.
#[cfg(all(test, feature = "offscreen", target_os = "macos"))]
mod note_reload_tests;
// A record of the failed requests of the page in front, kept for this tab only, and what of it goes to the prompt.
mod record;
#[cfg(all(test, feature = "offscreen"))]
mod record_tests;
// One attempt of that record through another tab's page, a reload, a wider page, a redirect and a stop: the row that was chosen is all that goes to the prompt, and the width stays the tab's own.
#[cfg(all(test, feature = "offscreen"))]
mod record_scope_tests;
// A tab of a phone's width, the failed requests of its page and the question about a page that did not load, on the prompt of the Thread beside it, through a web view that is let go of, ends or is made again.
#[cfg(all(test, feature = "offscreen"))]
mod recovery_prompt_tests;

/// Whose pages the pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    /// The person's own, drawn by the system.
    Person,
    /// The agent's, as pictures of the browser it drives.
    Agent,
}

/// Whether the chip that goes to the agent's browser says that the agent is at work in it: the person's own pages are in front, the window holds a live view of the agent's browser, and the
/// browser said that a command of the agent is running. With the agent's browser in front its pictures say it, and with no live view the window knows nothing of it.
pub(super) fn agent_at_work(source: Source, conn: &Conn, busy: bool) -> bool {
    source == Source::Person && matches!(conn, Conn::Live(_)) && busy
}

/// A card that stands in the page's place while it is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sheet {
    History,
    Settings,
    /// The failed requests that a record of the page found (`record.rs`).
    Requests,
}

/// What a line of the page's group of the head's one `...` does (`page_menu_groups`; the pane's own lines are the pane menu's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum PageDo {
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Find,
    CopyLink,
    OpenOutside,
    Inspect,
    History,
    Settings,
    /// The picker of an element for the Thread (`toggle_browser_annotate`), where the head has no room for its button.
    Select,
    /// The agent's pictures only: the two ways of reading the page for an agent that the head has no room for.
    PickInspect,
    PickArea,
    /// The page asked for again from the server with nothing of it taken from the cache (`Cmd::HardReload`), the line that has the chord of the key.
    HardReload,
    /// The page laid out at a width that was chosen (`page_width.rs`): the panel's own, a phone's, a tablet's.
    Width(crate::browser::native::width::PageWidth),
    /// The card that takes a width that is typed.
    WidthCustom,
    /// A record of the page's failed requests, asked for, stopped, or looked at (`record.rs`).
    Record,
    RecordStop,
    RecordShow,
}

/// A tab of the person's pages and what its page says of itself.
pub(super) struct NativeTab {
    pub(super) id: TabId,
    pub(super) page: PageState,
    /// The tab was opened blank and still holds the blank page that the host loaded into it by itself. What the web view says of loading that page is no page on its way (`native_page_said`
    /// does not take its `Loading(true)`), so the tab stays blank for the card and the view stays put away, and a new tab is not a white block in the window while its own page loads.
    own_blank: bool,
    /// Where the person last gave this tab an address from: the Computer, the Project and the browser. The pages it comes to are kept for the start page of that Project (`browser_note_visit`);
    /// a tab that was given no address by an address action of this window (a page that opened a tab itself) has none, and nothing of it is kept.
    scope: Option<Scope>,
    /// The width that this tab's page is laid out at: the panel's own until the person chooses another (`page_width.rs`). It is the tab's and not the page's, so a reload, a new address and a zoom keep it.
    pub(super) width: crate::browser::native::width::PageWidth,
}

/// The card that looks for words in the page.
#[derive(Default)]
struct Finding {
    open: bool,
    field: Option<Entity<Field>>,
    /// What the last search found: nothing yet, something, or nothing.
    found: Option<bool>,
}

/// What the window keeps of the person's native pages.
pub(super) struct Native {
    host: Rc<dyn Host>,
    events: Arc<Events>,
    _reader: Task<()>,
    tabs: Vec<NativeTab>,
    current: TabId,
    next: TabId,
    pub(super) source: Source,
    sheet: Option<Sheet>,
    /// Whether `Clear browsing data` was pressed once and waits for the press that does it (`clear_press`): it is asked again each time the settings are opened.
    clear_asked: bool,
    /// The word of this window's picks: a message of a page that does not carry it is not one of ours.
    nonce: String,
    freezing: Option<Rc<()>>,
    frozen: Option<(Picture, Option<AreaRecipient>)>,
    visited: Visited,
    finding: Finding,
    /// Whether the page's place was drawn in the frame that is being made (`native_sentinel` hides the view when it was not).
    placed: Rc<Cell<bool>>,
    /// The agent's page as the pictures last said it, kept while the person's own pages are in front.
    agent_at: At,
    /// The numbers of the outlines that the page has: the chips that went to the prompt.
    marked: Vec<u32>,
    /// Whether the page's script is picking an element now.
    picking: bool,
    /// What the window last believed of the pick and of the page, as told to the host (`Believed::words`): told again only when it changes.
    believed: Option<web::Believed>,
    /// The rows under the address field (`native_pane/suggest.rs`).
    suggest: suggest::Suggest,
    /// The row of the tabs' chips, where it is scrolled to.
    chips: tab_chip::Row,
    /// The record of failed requests that was asked for, for one tab at most (`record.rs`).
    recording: Option<record::Recording>,
}

#[cfg(test)]
thread_local! {
    /// The lines that the window of a test wrote for its log: a test reads them here, and none of them reaches the person's own file.
    static WRITTEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// One line for the window's log (`window.log`), written as the window's other lines are. A test keeps it instead (`window_said`).
fn window_says(words: &str) {
    #[cfg(test)]
    WRITTEN.with(|written| written.borrow_mut().push(words.to_string()));
    #[cfg(not(test))]
    crate::window_log::note(words);
}

/// The lines that the window wrote for its log, in the order it wrote them, for a test.
#[cfg(all(test, target_os = "macos"))]
pub(super) fn window_said() -> Vec<String> {
    WRITTEN.with(|written| written.borrow().clone())
}

/// What a tab is called on its chip: the page's title, or where it is, or `New tab`.
fn tab_label(page: &PageState) -> String {
    let title = page.own_title().trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let place = shown_address(&page.url);
    if place.is_empty() { tr!("New tab").to_string() } else { place }
}

/// The rectangle that the web view is given inside the page's place: the place itself for the panel's width, else a rectangle of the width chosen (at the zoom that the page has) in the middle of it.
fn narrowed(place: gpui_kit::Bounds<gpui_kit::Pixels>, chosen: crate::browser::native::width::PageWidth, zoom: f64) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    if chosen == crate::browser::native::width::PageWidth::Panel {
        return place;
    }
    let frame = crate::browser::native::width::frame(f32::from(place.size.width), chosen, zoom);
    gpui_kit::Bounds { origin: gpui_kit::point(place.origin.x + px(frame.left), place.origin.y), size: gpui_kit::size(px(frame.points), place.size.height) }
}

/// What a screen reader is told of the card that the page stands in, in the window's own tree: `Web page: ` and what the tab's chip calls the page, while a page is drawn in the card, and nothing
/// where none is (a blank tab, a load that failed, the history and the settings say themselves in elements of their own). The page's own tree is not a branch of the window's: on Windows the
/// runtime keeps a window of its own over the card, and what a reader finds in the page is that window's (`windows/mod.rs`); this is the one thing the window can say of where the page is.
fn page_landmark(draws: bool, page: Option<&PageState>) -> Option<String> {
    page.filter(|_| draws).map(|page| tr_f!("Web page: {name}", name = tab_label(page)))
}

/// Whether a page has nothing to draw yet: no address, or the blank page, and no load on its way.
fn is_blank(page: &PageState) -> bool {
    !page.loading && (page.url.is_empty() || page.url == "about:blank")
}

/// What the three arrows of the head can do for the page in front: Back needs a page behind it and Forward one ahead (the web view says which, `PageState::can_back` and `can_forward`),
/// and Reload needs an address to load again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Arrows {
    pub(super) back: bool,
    pub(super) forward: bool,
    pub(super) reload: bool,
}

/// Whether two addresses are one page, for a link that is looking for the tab that shows it: the scheme and the host are not told apart by their letters' case, a default port and a bare `/` as the
/// path are no difference, and the rest (path, query, fragment) is compared as it is. Nothing is the same as nothing.
pub(super) fn same_address(a: &str, b: &str) -> bool {
    fn plain(url: &str) -> String {
        let url = url.trim();
        let Some((scheme, rest)) = url.split_once("://") else { return url.to_string() };
        let scheme = scheme.to_ascii_lowercase();
        let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let mut authority = authority.to_ascii_lowercase();
        let default = match scheme.as_str() {
            "http" => ":80",
            "https" => ":443",
            _ => "",
        };
        if !default.is_empty() && authority.ends_with(default) {
            authority.truncate(authority.len() - default.len());
        }
        format!("{scheme}://{authority}{}", if tail == "/" { "" } else { tail })
    }
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && a == b
}

/// What a link finds among the tabs (`tab_for_link`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinkTab {
    /// A tab shows this address: it comes to the front as it is.
    Show(TabId),
    /// A tab has nothing the person would lose (a blank one, or the one that did not load this very address): it comes to the front and loads the address.
    Load(TabId),
    /// No tab will do: the address is a tab of its own.
    New,
}

/// The tab for an address that a link opens (a Thread, a port chip, a menu), and never the page that the person has in front unless it is that page already: the tab that shows the address comes to the
/// front, else a blank tab takes it, else it is a new tab. The tab in front is looked at first, then the others in their order. A typed address is not this: it replaces the page in front (`native_navigate`).
fn tab_for_link(tabs: &[NativeTab], current: TabId, url: &str) -> LinkTab {
    let order = || tabs.iter().filter(|tab| tab.id == current).chain(tabs.iter().filter(|tab| tab.id != current));
    if let Some(tab) = order().find(|tab| same_address(&tab.page.url, url)) {
        return if tab.page.failed.is_some() { LinkTab::Load(tab.id) } else { LinkTab::Show(tab.id) };
    }
    order().find(|tab| is_blank(&tab.page)).map_or(LinkTab::New, |tab| LinkTab::Load(tab.id))
}

/// How far the find card stands in from the top and the right edge of the page's place, how wide and how tall it is, and the room its say takes at the right of the field (so the field does not
/// change its width when `Not found` comes).
const FIND_INSET: f32 = 12.0;
const FIND_WIDTH: f32 = 320.0;
const FIND_HEIGHT: f32 = 34.0;
const FIND_SAYS: f32 = 68.0;

/// Whether Previous and Next of the find card have anything to go to: some words are typed, and the page did not say that it has none of them.
fn find_steps(typed: bool, found: Option<bool>) -> bool {
    typed && found != Some(false)
}

/// The two steps of a press on what cannot be taken back, `asked` being whether the first was made: the first only asks and this says no, the one after it says yes and the ask is over.
fn clear_press(asked: &mut bool) -> bool {
    std::mem::replace(asked, !*asked)
}

/// The arrows for `page`, the person's page in front (none: the pane has no tab of theirs). `pictures` is a pane that shows the agent's browser, which does not say what lies behind or ahead
/// of its page, so its arrows stay lit as they were.
pub(super) fn arrows_for(pictures: bool, page: Option<&PageState>) -> Arrows {
    if pictures {
        return Arrows { back: true, forward: true, reload: true };
    }
    match page {
        Some(page) => Arrows { back: page.can_back, forward: page.can_forward, reload: !is_blank(page) },
        None => Arrows { back: false, forward: false, reload: false },
    }
}

/// The host of a page's address, with its port where it has one, as the page that did not load names it: `127.0.0.1:8939` for `http://127.0.0.1:8939/index.html`. Empty for an address
/// that has no host (`about:blank`, nothing at all).
pub(super) fn host_of(url: &str) -> String {
    let Some((_, rest)) = url.trim().split_once("://") else { return String::new() };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.rsplit_once('@').map_or(authority, |(_, host)| host).to_string()
}

/// What the page's place says when its address did not load: it names the host that could not be reached, and an address that has none is said plainly.
pub(super) fn unreachable_title(url: &str) -> String {
    let host = host_of(url);
    if host.is_empty() {
        return tr!("This page could not be opened").to_string();
    }
    tr_f!("Can't reach {host}", host = host) // words-allow: the owner's own words for this card (his A1039d): `Can't reach 127.0.0.1:8939`
}

/// What the person can try about an address that did not load, as the quiet line under the reason (the reason says what happened, this says what to do): a name that no server answers for
/// is a mistyped address or a network that is off, a server that refuses is not running (or is at another port), and one that does not answer or hangs up is down or busy. Nothing for a reason
/// that has no such remedy (a certificate, an answer that makes no sense). The reason is known by the words that both hosts make it of (`io_words` on a Mac, the table of the PC's), so that
/// it is known in every language of the window.
pub(super) fn next_step(why: &str) -> Option<&'static str> {
    use std::io::{Error, ErrorKind};
    // The Mac's reasons are in small letters (they go after a colon elsewhere) and the PC's and the stand-in's start with a capital: the first letter is none of the meaning.
    let why = capital(why);
    let said = |error: Error| crate::io_words::why(&error);
    let is = |words: &str| why == capital(words);
    if is(tr!("The server's name could not be found")) {
        return Some(tr!("Check that the address is right, or your connection to the network"));
    }
    if is(&said(Error::from(ErrorKind::ConnectionRefused))) || is(tr!("The connection to the server could not be made")) {
        return Some(tr!("The server may not be running, or not at that port"));
    }
    if is(&said(Error::from(ErrorKind::TimedOut)))
        || is(&said(Error::from(ErrorKind::ConnectionReset)))
        || is(tr!("The server took too long to answer"))
        || is(tr!("The connection was reset"))
        || is(tr!("The server could not be reached"))
    {
        return Some(tr!("The server may be down or busy. Try again in a moment"));
    }
    if is(&said(Error::from(ErrorKind::NetworkUnreachable))) || is(tr!("The computer is not connected to a network")) {
        return Some(tr!("Check your connection to the network"));
    }
    // A page that is not on https, which the Mac's web view opens only on this computer and its network: the same address with https is what may open.
    if is(tr!("The page is not on a secure connection")) {
        return Some(tr!("Try the address with https instead of http"));
    }
    None
}

/// A reason as the line under a title: the same words with a capital at the start (the words of `io_words` are lower case, for a place after a colon).
pub(super) fn capital(words: &str) -> String {
    let words = words.trim();
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// What goes to the prompt when the person asks an agent about an address that did not load, in the person's own voice: the address (cleared of what a sign-in leaves, as every address that goes
/// to an agent is) and the reason in the words of the system's failures, and the question. There is no page in it: there is none.
pub(super) fn failure_for_agent(url: &str, why: &str) -> String {
    let address = crate::browser::annotate::safe_url(url);
    let place = if host_of(&address).is_empty() { tr!("this page").to_string() } else { address };
    match why.trim() {
        "" => tr_f!("I can't open {place}. What is wrong, and how do I fix it?", place = place),
        why => tr_f!("I can't open {place}: {why}. What is wrong, and how do I fix it?", place = place, why = why),
    }
}

/// The cursor over the card of the page, said to the window in the card's paint: the page's own where the pointer is over the page in front and the page asks for one that the window can draw (`Host::cursor`),
/// and nothing otherwise, which leaves the window's own cursor.
#[cfg(all(windows, feature = "native-browser"))]
fn native_cursor(host: &dyn Host, window: &mut Window) {
    if let Some(style) = host.cursor() {
        window.set_window_cursor_style(style);
    }
}

/// Where the web view is not Windows' (the Mac's draws its own cursor in its own view), or none is made, the card says no cursor.
#[cfg(not(all(windows, feature = "native-browser")))]
fn native_cursor(_host: &dyn Host, _window: &mut Window) {}

/// Whether the page stays where it stands although something is being dragged: a drag from outside the window is the page's when it is over the card, and the page has to be there to be given it (`Host::dragged_in`).
#[cfg(all(windows, feature = "native-browser"))]
fn native_drag_is_the_page_s(host: &dyn Host) -> bool {
    host.dragged_in()
}

/// Where the web view is not Windows' (a Mac's view is a view of the window, and the system gives it a drag itself), a drag that is on makes the page stand aside.
#[cfg(not(all(windows, feature = "native-browser")))]
fn native_drag_is_the_page_s(_host: &dyn Host) -> bool {
    false
}

/// Whether the card puts the page in its place in this frame: a page is drawn, and nothing is carried over the window, or what is carried is a drag from outside that the page is to be given (`native_drag_is_the_page_s`).
fn page_stays(draws: bool, carried: bool, drag_is_the_page_s: bool) -> bool {
    draws && (!carried || drag_is_the_page_s)
}

/// A colour as four bytes of sRGB, for the system's view: opaque, so that a card which lets the desktop through gives the colour it has of its own and not a see-through one.
pub(super) fn ground_bytes(colour: Hsla) -> [u8; 4] {
    let rgb = Hsla { a: 1.0, ..colour }.to_rgb();
    let part = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    [part(rgb.r), part(rgb.g), part(rgb.b), 255]
}

/// A colour as a page's style says it.
fn css(colour: Hsla) -> String {
    let rgb = colour.to_rgb();
    let part = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    // The name of the style's function is an argument: it is no text of the window, and the format string is holes and commas.
    format!("{}({}, {}, {}, {:.2})", "rgba", part(rgb.r), part(rgb.g), part(rgb.b), rgb.a)
}

/// What a person is told of a thing that a page did not do: one set of words, so that the line is the same on both systems.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
fn refusal_words(what: Refusal) -> String {
    match what {
        Refusal::Download(name) if !name.is_empty() => tr_f!("{name} was not downloaded: downloads are not kept here", name = name),
        Refusal::Download(_) => tr!("A download was refused: downloads are not kept here").to_string(),
        Refusal::Address => tr!("That link leaves the web and was not followed").to_string(),
        Refusal::Unshowable => tr!("That file cannot be shown here and was not downloaded").to_string(),
        Refusal::Popup => tr!("A window that the page opened by itself was blocked").to_string(),
    }
}

/// What the foot says of a page that stopped and was loaded again (`Event::Crashed`), and takes back where the web view then cannot go on (`Event::Down`).
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
fn crashed_words() -> String {
    tr!("The page stopped and was loaded again").to_string()
}

/// Seconds since the epoch, as the history writes a visit.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), all(test, feature = "offscreen")))]
fn now_seconds() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0)
}

/// A word that a page cannot guess: made of the clock and the process, once for a window.
fn fresh_nonce() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|since| since.as_nanos()).unwrap_or(0));
    hasher.write_u32(std::process::id());
    format!("cp-{:016x}", hasher.finish())
}

impl Workspace {
    // ---- whether the pages are native ---------------------------------------------------------------------------------------------

    /// The window has the person's native pages, made and not let go of (`sleep.rs`, `rest.rs`): an address can be sent to them. `native_layered` is what the window's layout asks.
    pub(crate) fn native_active(&self) -> bool {
        self.browser.native.is_some()
    }

    /// The window is laid out for the person's native pages: it has them, or let them go while nobody looked and makes them again when the Browser is drawn. The shell asks it too: while it is true
    /// the window's own layer is drawn deferred, and a sheet of the shell has to be drawn over that layer. Letting the pages go does not change it, for that would change the shape of the window's
    /// whole tree and take with it what the elements keep of themselves, such as where a list was scrolled to, at a moment nobody chose. A window that could not make them, or that wants none, is
    /// laid out without.
    pub(crate) fn native_layered(&self) -> bool {
        self.browser.native.is_some() || (self.giving.pages_asleep.is_some() && !self.browser.native_failed)
    }

    /// The system's view of a page is over the window at this moment: a pane of the Browser is in front (`browser_shown`), it shows the person's own pages and not the agent's pictures, and
    /// nothing of the window's own stands in the page's place (a card, a blank page, a page that failed), which is what `native_reconcile` calls drawn. `native_active` says less: the pages are
    /// made when a Browser is first drawn and kept, so it stays true for a window in which a Browser tab was opened, whichever tab is in front, until the Browser has been out of view for ten minutes
    /// (`rest.rs`) or, with the system short of memory, a while (`sleep.rs` lets the view go, and the next draw of the Browser makes it again), and no system view is over such a window while a Thread is (the last
    /// frame's `native_sentinel` takes it out). The drawer of the list asks this one, because a layer's cut reaches everything of the window except a system view.
    pub(in crate::workspace) fn native_page_drawn(&self) -> bool {
        let Some(native) = self.browser.native.as_ref() else { return false };
        native.source == Source::Person
            && native.frozen.is_none()
            && native.sheet.is_none()
            && self.browser_shown()
            && self.native_tab().is_some_and(|tab| !is_blank(&tab.page) && tab.page.failed.is_none())
    }

    /// The pane shows the person's own pages, as the system draws them.
    pub(super) fn native_person(&self) -> bool {
        self.browser.native.as_ref().is_some_and(|native| native.source == Source::Person)
    }

    /// The tab of the person's pages that is in front.
    pub(super) fn native_tab(&self) -> Option<&NativeTab> {
        let native = self.browser.native.as_ref()?;
        native.tabs.iter().find(|tab| tab.id == native.current)
    }

    /// There is a page of the web in front that can be picked from.
    pub(super) fn native_page_ready(&self) -> bool {
        self.native_tab().is_some_and(|tab| model::allowed_page(&tab.page.url) && tab.page.failed.is_none())
    }

    /// The place of the person's page is the start page's: a tab that is blank (or none) is in front, with no card of the browser over it and no failure in it. The same line that draws the
    /// words `Open a page` in the page's place (`native_page`).
    pub(super) fn native_start_place(&self) -> bool {
        let Some(native) = self.browser.native.as_ref().filter(|native| native.source == Source::Person) else { return false };
        native.sheet.is_none() && self.native_tab().is_none_or(|tab| is_blank(&tab.page) && tab.page.failed.is_none())
    }

    /// The tab in front was just given the address `url` by the person, from where they are now: what its page says of itself from here on is seen in this Project, on this Computer, in
    /// this browser (`browser_note_visit`). A tab that does not hold that address (the tab that was asked for could not be made) is left as it was. With `noting`, the page that is in
    /// front already (a tab that a link only brought to the front) is kept as seen too.
    fn native_arm_front(&mut self, url: &str, noting: bool) {
        let scope = self.browser_scope();
        let Some(native) = self.browser.native.as_mut() else { return };
        let current = native.current;
        let Some(tab) = native.tabs.iter_mut().find(|tab| tab.id == current && same_address(&tab.page.url, url)) else { return };
        tab.scope = Some(scope.clone());
        if noting && !tab.page.loading && tab.page.failed.is_none() {
            let (url, title) = (tab.page.url.clone(), tab.page.title.clone());
            self.browser_note_visit(&scope, &url, &title);
        }
    }

    /// What the pictures of the agent's browser say of its page: it is where the window reads the page while the agent's browser is in front, and is kept aside while the
    /// person's own pages are.
    pub(super) fn browser_agent_at(&mut self, at: At, cx: &mut Context<Self>) {
        match self.browser.native.as_mut().filter(|native| native.source == Source::Person) {
            Some(native) => native.agent_at = merge_frame_at(&native.agent_at, at),
            None => {
                self.browser.at = merge_frame_at(&self.browser.at, at);
                self.annotate_followed(cx);
                self.browser_start_seen();
            }
        }
    }

    // ---- making and ending them ----------------------------------------------------------------------------------------------------

    /// Called with every frame: makes the native pages when a pane of the Browser is drawn and the file asks for them (and the system can), lets go of them when the file no
    /// longer does, and puts what the window knows into the web view: where the keyboard is, and whether an element is being picked. A window that has no pages is asked once, too,
    /// whether the keyboard fell to the window itself, as it does when a page that had it is taken out: no letter reaches anything then, while the window's chords still do.
    pub(in crate::workspace) fn native_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The picker's button says what is so (`annotate_follow_state`), for the person's pages and the agent's pictures alike.
        self.annotate_follow_state(cx);
        self.native_follow_pages(window, cx);
        if self.browser.native.is_none() && web::holder_of(window) == web::Holder::Nobody {
            web::give_back(window);
        }
        self.browser_start_follow(window, cx);
    }

    fn native_follow_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let said = self.config.browser_view;
        if self.browser.native_seen.map(|(seen, _)| seen) != Some(said) {
            // The system is asked what it can do only where the file wants native pages (where it says nothing, the default does): a window of the pictures never opens WebKit.
            let wanted = said.unwrap_or(model::DEFAULT_VIEW) == BrowserView::Native && model::resolve(said, web::caps()) == BrowserView::Native;
            // A scripted run that asks for the stand-in draws the pane of the person's pages around a host that draws none (`stand_in.rs`).
            #[cfg(all(feature = "offscreen", target_os = "macos"))]
            let wanted = wanted || stand_in::asked();
            self.browser.native_seen = Some((said, wanted));
        }
        if !self.browser.native_seen.is_some_and(|(_, wanted)| wanted) {
            if self.browser.native.is_some() {
                self.native_stop(cx);
            }
            // Pages that were let go of are not asked for again by a window that wants none, and the layout keeps none of them.
            self.giving.pages_asleep = None;
            self.giving.pages_down = None;
            self.giving.pages_unseen_since = None;
            // A window that makes no pages of its own has no draw to bring the choice of an agent's page to.
            self.browser.agent_first = false;
            return;
        }
        if self.browser.native.is_none() {
            if self.browser.native_failed || !self.browser_shown() {
                return;
            }
            self.native_start(window, cx);
        }
        self.native_reconcile(window, cx);
        self.native_record_follow(cx);
    }

    /// Makes the host and the first tab. A failure is kept and the pane keeps its pictures for the rest of the window's life.
    fn native_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.native_failed = true;
        let root = match profile::ensure() {
            Ok(root) => root,
            Err(why) => {
                warn!("the person's browser folder was not made: {}", crate::io_words::why(&why));
                return;
            }
        };
        let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
        let events = Events::new(wake);
        #[cfg(all(feature = "offscreen", target_os = "macos"))]
        let made = if stand_in::asked() { Ok(Box::new(stand_in::Pages::new(events.clone())) as Box<dyn Host>) } else { web::create(window, events.clone(), &root) };
        #[cfg(not(all(feature = "offscreen", target_os = "macos")))]
        let made = web::create(window, events.clone(), &root);
        let host: Rc<dyn Host> = match made {
            Ok(host) => Rc::from(host),
            Err(why) => {
                warn!("the native page was not made: {why}");
                return;
            }
        };
        self.native_begin(host, events, woken, Visited::load(&profile::history_file()), window, cx);
    }

    /// The window's side of a host that was made: the reader that wakes on its events, the record of the window's native pages and the first tab. A window test gives it a host of its own.
    pub(super) fn native_begin(
        &mut self,
        host: Rc<dyn Host>,
        events: Arc<Events>,
        mut woken: futures::channel::mpsc::UnboundedReceiver<()>,
        visited: Visited,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reader = cx.spawn_in(window, async move |this, cx| {
            while woken.next().await.is_some() {
                if this.update_in(cx, |this, window, cx| this.native_hears(window, cx)).is_err() {
                    break;
                }
            }
        });
        self.browser.native = Some(Native {
            host,
            events,
            _reader: reader,
            tabs: Vec::new(),
            current: 0,
            next: 1,
            source: Source::Person,
            sheet: None,
            clear_asked: false,
            nonce: fresh_nonce(),
            freezing: None,
            frozen: None,
            visited,
            finding: Finding::default(),
            placed: Rc::default(),
            agent_at: At::default(),
            marked: Vec::new(),
            picking: false,
            believed: None,
            suggest: Self::native_suggest_new(window, cx),
            chips: tab_chip::Row::default(),
            recording: None,
        });
        self.browser.native_failed = false;
        // The pages of a web view that ended are the layout's alone: a web view that is here again holds what it holds.
        self.giving.pages_down = None;
        self.native_open_tab(None, window, cx);
        // After a web view that was let go of for want of memory, its pages open again in the place of this blank tab (`sleep.rs`).
        self.native_wake_pages(window, cx);
        // A page that an agent opened before this draw is what the pane shows, with the person's own blank tab behind it and the chip that goes back to it. The frame that follows puts the
        // person's pages back where the agent's browser is not there (`native_reconcile`), so a connection that does not stand under way is begun here and not a frame late.
        if std::mem::take(&mut self.browser.agent_first) {
            self.native_agent_opened(cx);
            if !matches!(self.browser.conn, Conn::Starting | Conn::Live(_)) {
                self.browser_begin(false, cx);
            }
        }
        cx.notify();
    }

    /// The pages are let go of: the file asks for the pictures again.
    fn native_stop(&mut self, cx: &mut Context<Self>) {
        // A page that has the keyboard is taken out of the window with the host, and the system then leaves the keyboard with the window itself, where no letter reaches anything: the
        // keyboard goes back to the window's own view first.
        if let Some(native) = self.browser.native.as_ref() {
            native.host.focus(false);
        }
        self.browser.native = None;
        self.browser.annotate.suspend();
        self.browser.at = At::default();
        cx.notify();
    }

    /// A window test's way in, for a window that cannot make a system view: the pages are the test's own host, with one page that has an address (so that the pane draws it).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn native_stand_in(&mut self, host: Rc<dyn Host>, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.native_seen = Some((self.config.browser_view, true));
        let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
        self.native_begin(host, Events::new(wake), woken, Visited::default(), window, cx);
        let tab = self.browser.native.as_ref().map_or(0, |native| native.current);
        self.native_page_said(tab, model::Change::Url("https://example.com/".to_string()), cx);
    }

    /// A window test's way in for the frame that makes the pages for the first time (`native_follow`, where the system can): the test's own host, and the first tab blank, as a person
    /// finds it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn native_first_draw(&mut self, host: Rc<dyn Host>, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.native_seen = Some((self.config.browser_view, true));
        let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
        self.native_begin(host, Events::new(wake), woken, Visited::default(), window, cx);
    }

    /// The history card stands over the page, as the `...` menu's History line puts it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn native_history_over_the_page(&mut self, cx: &mut Context<Self>) {
        self.native_open_sheet(Sheet::History, cx);
    }

    /// What the window knows, put into the web view for this frame.
    fn native_reconcile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.browser.pick.is_on() || !self.browser_shown() {
            self.clear_frozen_page(cx);
        }
        self.native_suggest_follow(window, cx);
        // An agent's browser that is not there is not shown: the person's own pages are.
        if self.browser.native.as_ref().is_some_and(|native| native.source == Source::Agent)
            && matches!(self.browser.conn, Conn::Idle | Conn::NoBrowser(_) | Conn::Failed(_) | Conn::Disconnected)
        {
            self.native_show(Source::Person, cx);
            self.browser_say(tr!("The agent has no browser open").to_string(), Notice::Info, cx);
        }
        // The chips that went away from the prompt take their outlines off the page.
        self.annotate_prune(cx);
        let numbers = self.browser.annotate.numbers();
        let picking = self.browser.annotate.is_on();
        let theme = self.theme;
        let shown = self.browser_shown();
        let page_has = self.browser.focus.is_focused(window);
        let blank = self.native_tab().is_none_or(|tab| is_blank(&tab.page));
        // A page that did not load is not drawn: the window says so in its place (`native_failure`), and the picker over a page that is not there ends.
        let failed = self.native_tab().is_some_and(|tab| tab.page.failed.is_some());
        let Some(native) = self.browser.native.as_mut() else { return };
        // What a view shows where its page has not painted yet is the pane's own ground, as the place of a page that is not drawn is (`native_page`).
        native.host.ground(ground_bytes(theme.card));
        let drawn = shown && native.frozen.is_none() && native.source == Source::Person && native.sheet.is_none() && !blank && !failed;
        let want = drawn && page_has;
        // Who has the keyboard is asked, not only whether the page has it: a page that was hidden or taken out while it had the keyboard left it with the window itself, which
        // hears no letter, and that is put right whether the page is wanted or not.
        match (want, native.host.holder()) {
            (true, web::Holder::Page) | (false, web::Holder::Window) => {}
            (on, _) => native.host.focus(on),
        }
        let pick = drawn && picking;
        // What the window believes is told to the host when it changes, before anything is written with it: the host's own lines (a press outside the page) put it beside what the system says.
        let believed = web::Believed { picking, script: pick, drawn, focused: page_has, in_front: crate::notify::window_active(window) };
        if native.believed != Some(believed) {
            native.believed = Some(believed);
            native.host.believes(&believed.words());
        }
        if pick != native.picking {
            native.picking = pick;
            if pick {
                let script = picker::start_script(&native.nonce, &css(theme.pick), &css(theme.pick.opacity(0.14)), &css(theme.on_pick));
                native.host.script(native.current, &script);
            } else {
                native.host.script(native.current, picker::STOP);
            }
            // The pick's two moments are told in the window's log, each with what the window believes and what the system says (a window that took no press after a pick has its state here).
            window_says(&web::pick_line(pick, &web::believes_line(believed)));
            for fact in native.host.facts() {
                window_says(&web::pick_line(pick, &fact));
            }
        }
        if numbers != native.marked {
            native.marked = numbers.clone();
            native.host.script(native.current, &picker::keep_script(&numbers));
        }
    }

    /// What the page now in front says of itself is put where the rest of the window reads it (`Browser::at`).
    fn native_mirror_at(&mut self) {
        let Some(native) = self.browser.native.as_ref().filter(|native| native.source == Source::Person) else { return };
        let index = native.tabs.iter().position(|tab| tab.id == native.current).unwrap_or(0);
        if let Some(tab) = native.tabs.get(index) {
            self.browser.at = At { tab: index, url: tab.page.url.clone(), title: tab.page.own_title().to_string(), loading: tab.page.loading };
        }
    }

    /// The person's pages or the agent's are in front. Going to the person's puts their page back where the window reads it, and going to the agent's puts back what the
    /// pictures last said.
    fn native_show(&mut self, source: Source, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_mut() else {
            // No pane has made the person's pages yet: the choice waits for the draw that makes them (`native_begin`), so that a page that an agent opened first is what the pane shows.
            self.browser.agent_first = source == Source::Agent;
            return;
        };
        if native.source == source {
            return;
        }
        native.freezing = None;
        self.browser.pick = Pick::Off;
        if let Some((old, _)) = native.frozen.take() {
            self.browser.pick = Pick::Off;
            cx.drop_image(old.image, None);
        }
        native.source = source;
        self.browser.annotate.forget();
        match source {
            Source::Person => {
                std::mem::swap(&mut native.agent_at, &mut self.browser.at);
                self.native_mirror_at();
            }
            Source::Agent => {
                native.sheet = None;
                std::mem::swap(&mut native.agent_at, &mut self.browser.at);
            }
        }
        cx.notify();
    }

    /// The person took over the agent's browser while the pane showed its pictures: the address of that page opens in a tab of the person's own pages (their logins, their
    /// store), and the agent's actions wait as they do on the pictures until control is handed back. Nothing but the address goes from one browser to the other.
    pub(super) fn native_took_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.browser.native.as_ref().is_some_and(|native| native.source == Source::Agent) {
            return;
        }
        let url = self.browser.at.url.clone();
        if model::allowed_page(&url) {
            self.native_open_tab(Some(url), window, cx);
        } else {
            self.native_show(Source::Person, cx);
        }
    }

    /// An agent opened a page: the pane is brought to the agent's browser, which the window then looks for (`browser_follow`).
    pub(super) fn native_agent_opened(&mut self, cx: &mut Context<Self>) {
        self.native_show(Source::Agent, cx);
    }

    // ---- tabs ---------------------------------------------------------------------------------------------------------------------

    /// A new tab of the person's pages, in front, at `url` or blank.
    fn native_open_tab(&mut self, url: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.native_show(Source::Person, cx);
        // A page opens as far zoomed as the file says (`browser_zoom`). At 100 it is the page as it is, and the web view is told nothing, as it never was.
        let zoom = model::opening_zoom(self.config.browser_zoom);
        let Some(native) = self.browser.native.as_mut() else { return };
        let id = native.next;
        let target = url.unwrap_or_default();
        if let Err(why) = native.host.open(id, &target) {
            warn!("a page was not opened: {why}");
            self.browser_say(tr!("This page could not be opened").to_string(), Notice::Trouble, cx);
            return;
        }
        native.next += 1;
        native.host.select(id);
        let left = native.current;
        let mut page = PageState { url: target.clone(), loading: !target.is_empty(), ..PageState::default() };
        if (zoom - page.zoom).abs() > 0.001 {
            native.host.zoom(id, zoom);
            page.zoom = zoom;
        }
        native.tabs.push(NativeTab { id, page, own_blank: target.is_empty(), scope: None, width: Default::default() });
        native.current = id;
        native.sheet = None;
        self.native_in_front_changed(Some(left), window, cx);
    }

    /// The tab `id` is in front.
    fn native_select_tab(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.native_show(Source::Person, cx);
        let Some(native) = self.browser.native.as_mut() else { return };
        if !native.tabs.iter().any(|tab| tab.id == id) {
            return;
        }
        let changed = native.current != id;
        let left = native.current;
        native.host.select(id);
        native.current = id;
        native.sheet = None;
        if changed {
            self.native_in_front_changed(Some(left), window, cx);
        } else {
            cx.notify();
        }
    }

    /// The tab `id` is closed. The last one is replaced by a blank tab: the pane always has a page to type an address in.
    fn native_close_tab(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_mut() else { return };
        let Some(at) = native.tabs.iter().position(|tab| tab.id == id) else { return };
        native.host.close(id);
        native.tabs.remove(at);
        if native.tabs.is_empty() {
            self.native_open_tab(None, window, cx);
            return;
        }
        if native.current == id {
            let next = native.tabs[at.min(native.tabs.len() - 1)].id;
            native.host.select(next);
            native.current = next;
            // The failed requests that the sheet shows are those of the page that was closed (its record goes with it, `native_record_follow`): the page that takes its place has none of them.
            if native.sheet == Some(Sheet::Requests) {
                native.sheet = None;
            }
            self.native_in_front_changed(None, window, cx);
        } else {
            self.touch(cx);
            cx.notify();
        }
    }

    /// Another page is in front: what was picked on the one before is let go of, the search is cleared, and the page is where the window reads it. `left` is the page that was in front, where it
    /// still is (none when it was closed): what the window put into it is taken off it there (a pick that was on, the outlines of the elements picked, the marks of a search), because the window lets
    /// go of all of it here and the next frame speaks only to the page that is in front now. The page that comes to the front has none of it, and is asked nothing.
    fn native_in_front_changed(&mut self, left: Option<TabId>, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_frozen_page(cx);
        self.browser.annotate.forget();
        if let Some(native) = self.browser.native.as_mut() {
            // The last tab that is closed is replaced by a blank one, and that tab is `left` there: a page that is gone is told nothing.
            let left = left.filter(|left| native.tabs.iter().any(|tab| tab.id == *left));
            if let Some(left) = left {
                // The outlines first and the end of the pick after them, so that the page's last word is the end of the pick, as it is where there are no outlines.
                if !native.marked.is_empty() {
                    native.host.script(left, &picker::keep_script(&[]));
                }
                if native.picking {
                    native.host.script(left, picker::STOP);
                }
                // The marks of a search stand in the page that was searched, and only while the card is open (closing it takes them away): an empty text takes them off that page. What a web view
                // answers to an empty search is no answer to anything that was looked for, so the page that is in front now is not asked one.
                if native.finding.open {
                    native.host.find(left, "", false);
                }
            }
            native.picking = false;
            native.marked.clear();
            native.finding.found = None;
        }
        self.native_mirror_at();
        // A tab was opened, or closed, or another is in front: the pages that the layout keeps are others (`browser_pages_saved`).
        self.touch(cx);
        let blank = self.native_tab().is_none_or(|tab| is_blank(&tab.page));
        if blank {
            self.native_blank_address(window, cx);
        } else {
            let focus = self.browser.focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// A blank page is in front: the address bar is empty and has the keyboard. A bar that has the keyboard already was being typed in for the page that was in front before, so what stands in
    /// it is that page's and not this one's: it is emptied too (`browser_edit_address` leaves a bar that is typed in as it is, for a second press of its key), and the rows that offered
    /// words for it go with it.
    pub(super) fn native_blank_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.browser_field(window, cx);
        if !field.read(cx).focus.is_focused(window) {
            self.browser_edit_address(window, cx);
            return;
        }
        field.update(cx, |field, cx| field.preset("", window, cx));
        if let Some(native) = self.browser.native.as_mut() {
            native.suggest.put_away();
        }
    }

    // ---- going somewhere ----------------------------------------------------------------------------------------------------------

    /// An address was typed (or a link of a Thread opened): it is opened in the tab in front, or in a new one where none is. Always the person's pages: the address bar is theirs.
    pub(super) fn native_navigate(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        let asked = url.clone();
        self.native_show(Source::Person, cx);
        if let Some(field) = &self.browser.field {
            field.update(cx, |field, cx| field.preset(&url, window, cx));
        }
        let Some(native) = self.browser.native.as_mut() else { return };
        native.sheet = None;
        native.suggest.put_away();
        let current = native.current;
        match native.tabs.iter_mut().find(|tab| tab.id == current) {
            Some(tab) => {
                native.host.go(current, Go::Url(url.clone()));
                tab.own_blank = false;
                tab.page.url = url;
                tab.page.loading = true;
                tab.page.failed = None;
            }
            None => {
                self.native_open_tab(Some(url), window, cx);
                self.native_arm_front(&asked, false);
                return;
            }
        }
        self.native_arm_front(&asked, false);
        self.native_mirror_at();
        self.touch(cx);
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// An address that a link opened (a Thread, a localhost pill, a port chip, a menu) never replaces the page that the person has in front: the tab that shows the address comes to the front, else a
    /// blank tab takes it, else it is a new tab (`tab_for_link`). Always the person's pages. What is typed in the bar is `native_navigate`'s.
    pub(super) fn native_open_link(&mut self, url: String, window: &mut Window, cx: &mut Context<Self>) {
        self.native_show(Source::Person, cx);
        let Some(native) = self.browser.native.as_ref() else { return };
        match tab_for_link(&native.tabs, native.current, &url) {
            LinkTab::Show(id) => {
                self.native_select_tab(id, window, cx);
                self.native_arm_front(&url, true);
            }
            LinkTab::Load(id) => {
                self.native_select_tab(id, window, cx);
                self.native_navigate(url, window, cx);
            }
            LinkTab::New => {
                self.native_open_tab(Some(url.clone()), window, cx);
                self.native_arm_front(&url, false);
            }
        }
    }

    /// What the person did to the page with the toolbar, a key or the mouse, as `Cmd` words it for the pictures. True when the native pages took it (and so did every verb of the
    /// pictures that has no meaning for them); false when the pictures are in front and the command is theirs.
    pub(super) fn native_send(&self, cmd: &Cmd) -> bool {
        let Some(native) = self.browser.native.as_ref().filter(|native| native.source == Source::Person) else { return false };
        let Some(tab) = native.tabs.iter().find(|tab| tab.id == native.current) else { return true };
        match cmd {
            Cmd::Back => native.host.go(tab.id, Go::Back),
            Cmd::Forward => native.host.go(tab.id, Go::Forward),
            // A page that did not load is asked for again by its address: a reload of the error page would show the error.
            Cmd::Reload if tab.page.failed.is_some() => native.host.go(tab.id, Go::Url(tab.page.url.clone())),
            Cmd::Reload => native.host.go(tab.id, Go::Reload),
            // The same for a hard reload; a page that did load is asked of the server again, and one that did not has nothing in the cache to leave out.
            Cmd::HardReload if tab.page.failed.is_some() => native.host.go(tab.id, Go::Url(tab.page.url.clone())),
            Cmd::HardReload => native.host.go(tab.id, Go::HardReload),
            Cmd::InputStop => native.host.go(tab.id, Go::Stop),
            Cmd::Navigate { url } => native.host.go(tab.id, Go::Url(url.clone())),
            _ => {}
        }
        true
    }

    // ---- what the web view tells ----------------------------------------------------------------------------------------------------

    /// The web view woke the window: everything it queued is taken in.
    fn native_hears(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(events) = self.browser.native.as_ref().map(|native| native.events.clone()) else { return };
        for event in events.take() {
            self.native_hear(event, window, cx);
        }
        cx.notify();
    }

    /// The web view tells what a page says of itself (its address, its title, whether it loads, which way it can go, that it did not load), that a page asked for a window, what a page refused to do, that the mouse went
    /// down on it, how a search in a page ended, that a page stopped and was loaded again, how the clearing of what the pages kept ended, and what the script of the pick said: the same on the two systems that make a web view
    /// (the Mac's, and Windows' in the build that has it). Windows' view tells besides that a tab's page is made, that the cursor to show may be another, that a key was taken from the page (the browser's own, or a chord of the
    /// window's), that a record that was put in a page went with it (the page was made again), and that it cannot go on: then the pages are let go of, and the window keeps its pictures for the rest of its life, as it does where the host was not made. Where no web view is made (`web::create`) there is no
    /// event to hear, and no test makes one (b2374).
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
    fn native_hear(&mut self, event: web::Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            web::Event::Page { tab, change } => self.native_page_said(tab, change, cx),
            web::Event::NewTab { url, .. } => self.native_open_tab(Some(url), window, cx),
            web::Event::Refused { what, .. } => self.browser_say(refusal_words(what), Notice::Trouble, cx),
            // The keyboard is the page's now. On Windows the window's composition gives a press to the page's surface and to nothing under it, so the card that stands there never hears it (its own focus is what
            // would have said so): the window takes the focus for the card's handle here, and the next frame's `native_reconcile` sees that the page is wanted and puts the keyboard into it.
            web::Event::Pressed => {
                if self.browser.native.as_ref().is_some_and(|native| native.source == Source::Person) {
                    let focus = self.browser.focus.clone();
                    window.focus(&focus, cx);
                }
            }
            // What the script of the pick said: an element was pointed at, or Escape ended the pick.
            web::Event::Script { tab, json } => self.native_script_said(tab, &json, cx),
            web::Event::Found { tab, found } => self.native_found_said(tab, found),
            // The foot speaks of the page in view: the person's page in front that stopped is told of, and the page of another tab (or of a tab that is closed) is brought back with no word (`model::crash_is_told`).
            web::Event::Crashed { tab } => {
                let front = self.browser.native.as_ref().filter(|native| native.source == Source::Person).map(|native| native.current);
                if model::crash_is_told(tab, front) {
                    self.browser_say(crashed_words(), Notice::Info, cx);
                }
            }
            web::Event::Cleared => self.browser_say(tr!("Browsing data cleared").to_string(), Notice::Info, cx),
            // A key of the browser's own (the address, reload, find, the size of the page, back to the terminal), which the web view showed to the window before the page and which was kept from the page: the window does what it says.
            #[cfg(windows)]
            web::Event::Act(act) => self.native_act(act, window, cx),
            // A chord of the window's, kept from the page: the window runs it as it runs one that came to it by itself, through its keymap. That is done when this update is over, as the keys that are given back to the window
            // are (`keymap::listen`): a chord runs the handlers of the views, and this view is being updated now.
            // A press that runs nothing is told in the log: the page was not given the key either, so the keymap and what the table says would disagree.
            #[cfg(windows)]
            web::Event::Chord(stroke) => cx.defer_in(window, move |_, window, cx| {
                // The page held the key and the window never heard it: it is no press of a hand to the window, and no key stays down for it (`key_repeat.rs`).
                if !crate::key_repeat::synthetic(|| window.dispatch_keystroke(Self::keystroke_of(&stroke), cx)) {
                    warn!("a key that was kept from the page ran nothing in the window: {stroke:?}");
                }
            }),
            // `native_hears` draws the window again once it has heard everything, and the pages are laid out in that frame: the page that was made is shown there if its tab is in front.
            #[cfg(windows)]
            web::Event::Made { .. } => {}
            // The cursor is asked in the frame that `native_hears` draws once it has heard everything: the card's paint says it to the window (`native_cursor`).
            #[cfg(windows)]
            web::Event::Cursor => {}
            #[cfg(windows)]
            web::Event::Down { why } => {
                warn!("the native page stopped: {why}");
                // The pages it held are kept for the layout before they are let go of: the person did not close them, and the next start opens them.
                self.native_pages_went_down();
                self.native_stop(cx);
                self.browser.native_failed = true;
                // The browser process that ended told of each page, before the pages were made again, that it was loaded again, and they will not be: the foot does not keep that.
                if self.browser.said.as_ref().is_some_and(|(text, _)| *text == crashed_words()) {
                    self.browser.said = None;
                }
            }
            #[cfg(windows)]
            web::Event::NotCleared { why } => {
                warn!("what the pages kept was not cleared: {why}");
                self.browser_say(tr!("Browsing data could not be cleared").to_string(), Notice::Trouble, cx);
            }
            // The record that was put in a tab's page went with the page (it was made again after the browser process ended, or the web view would not keep the script): it ends as it does for a page that was left.
            #[cfg(windows)]
            web::Event::RecordLost { tab } => self.native_record_lost(tab, cx),
        }
    }

    #[cfg(not(any(target_os = "macos", all(windows, feature = "native-browser"))))]
    fn native_hear(&mut self, event: web::Event, _window: &mut Window, _cx: &mut Context<Self>) {
        match event {}
    }

    /// The press that the window is given for a chord that the web view showed to it first: the key and the modifiers, and no text, since a chord is no typing.
    #[cfg(all(windows, feature = "native-browser"))]
    pub(super) fn keystroke_of(stroke: &model::Stroke) -> gpui_kit::Keystroke {
        gpui_kit::Keystroke { modifiers: gpui_kit::Modifiers { control: stroke.ctrl, alt: stroke.alt, shift: stroke.shift, ..Default::default() }, key: stroke.key.clone(), key_char: None }
    }

    /// A tab's page said something of itself. The web view of either system says all of it (`native_hear`); a window test that stands in for a view says what its one page's address is.
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), all(test, feature = "offscreen")))]
    pub(super) fn native_page_said(&mut self, tab: TabId, change: model::Change, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_mut() else { return };
        let Some(entry) = native.tabs.iter_mut().find(|entry| entry.id == tab) else { return };
        // After a first load that failed the web view says its page is blank, and that would take the failed address (and the failure with it) away from the page: the address that
        // did not open stays the page's, as the field of a person who typed it keeps it, until the page is loaded again (`Loading` forgets the failure first).
        if let model::Change::Url(url) = &change
            && (url.is_empty() || url == "about:blank")
            && entry.page.failed.is_some()
            && !entry.page.url.is_empty()
            && entry.page.url != "about:blank"
        {
            return;
        }
        // The blank page that the host loads into a new tab for itself is no page on its way: the web view says it loads, and taking that would draw the view over the empty page of the window
        // (white, or the system's colour, for as long as the web view's process takes to wake). The tab is its own again when an address is typed (`native_navigate`) or the view says it is at one.
        if entry.own_blank {
            match &change {
                model::Change::Loading(true) => return,
                model::Change::Url(url) if !(url.is_empty() || url == "about:blank") => entry.own_blank = false,
                _ => {}
            }
        }
        let (title_or_end, url_changed) = match &change {
            model::Change::Title(_) | model::Change::Loading(false) => (true, false),
            model::Change::Url(url) => (false, *url != entry.page.url),
            _ => (false, false),
        };
        entry.page.apply(change);
        let (url, title, failed, loading) = (entry.page.url.clone(), entry.page.title.clone(), entry.page.failed.is_some(), entry.page.loading);
        let scope = entry.scope.clone();
        if title_or_end && !failed && native.visited.visit(&url, &title, now_seconds()) {
            let _ = native.visited.save(&profile::history_file());
        }
        let front = native.current == tab && native.source == Source::Person;
        if front {
            if url_changed || loading || failed {
                self.clear_frozen_page(cx);
            }
            self.native_mirror_at();
            if url_changed {
                self.annotate_followed(cx);
            }
        }
        // The pages that are open are in the layout (`browser_pages_saved`): a page that went to another address is a change of them.
        if url_changed {
            self.touch(cx);
        }
        // A page that the person's address action brought the tab to is kept for the start page of where that was (`start.rs`).
        if let Some(scope) = scope.filter(|_| title_or_end && !failed && !loading) {
            self.browser_note_visit(&scope, &url, &title);
        }
        cx.notify();
    }

    /// A search in a tab's page ended: whether it found anything. The card says `Not found` from it, for the page in front only: the answer of another page is let go of, as the card is cleared where a page comes
    /// to the front (`native_in_front_changed`).
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser"), all(test, feature = "offscreen")))]
    pub(super) fn native_found_said(&mut self, tab: TabId, found: bool) {
        if let Some(native) = self.browser.native.as_mut().filter(|native| native.current == tab) {
            native.finding.found = Some(found);
        }
    }

    /// The script of the pick spoke: an element was pointed at, or Escape ended the pick.
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
    fn native_script_said(&mut self, tab: TabId, json: &str, cx: &mut Context<Self>) {
        // The record of failed requests has a word of its own, and a message that carries it is not the pick's.
        if self.native_record_hears(tab, json, cx) {
            return;
        }
        let Some(native) = self.browser.native.as_ref().filter(|native| native.current == tab && native.source == Source::Person) else { return };
        match picker::decode(json, &native.nonce) {
            Some(picker::Said::End) => self.annotate_end(cx),
            // The script of a pick can say a click after the window has let go of the pick: the page was left, or the pick ended and a second click came before the script was taken off.
            // That is no pick of the page that is in front now, and it is not made into a chip with its address.
            Some(picker::Said::Picked(picked)) if self.browser.annotate.is_on() => self.native_picked(*picked, cx),
            Some(picker::Said::Picked(_)) | None => {}
        }
    }

    /// An element was pointed at: it is read as the agent's browser reads one, goes to the prompt as a chip, and keeps its outline on the page under the chip's number.
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
    fn native_picked(&mut self, picked: picker::Picked, cx: &mut Context<Self>) {
        let (url, title) = self.native_tab().map(|tab| (tab.page.url.clone(), tab.page.title.clone())).unwrap_or_default();
        match picker::read(&picked, &url, &title) {
            Err(miss) => self.browser_say(miss.words(), Notice::Info, cx),
            Ok((annotation, outline)) => {
                self.browser.annotate.asked += 1;
                if !picked.shift {
                    self.annotate_end(cx);
                }
                let before = self.browser.annotate.numbers();
                self.annotate_picked(annotation, outline, cx);
                let after = self.browser.annotate.numbers();
                if let Some(native) = self.browser.native.as_mut() {
                    for n in after.iter().filter(|n| !before.contains(n)) {
                        native.host.script(native.current, &picker::mark_script(*n));
                    }
                    native.marked = after;
                }
            }
        }
    }

    // ---- keys -----------------------------------------------------------------------------------------------------------------------

    /// A key that came up from the page's place (the system's view takes its own keys first; the window's chords and the ones the system routes through the window arrive
    /// here). What is the browser's is done; the page's and the window's go on.
    pub(super) fn native_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The blank page with the start page on it: the arrows walk its rows and a letter begins an address.
        if self.native_start_place() && self.browser_start_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        let pc = crate::keymap::windows::windows_keys();
        let held = &event.keystroke.modifiers;
        // The keymap keeps the Mac's reading of the layout and none on a PC (`live`), so a PC's is read from the system: the key at the place of the full stop is the way out on a Russian keyboard too.
        let layout = crate::keymap::live::layout().or_else(|| crate::keymap::system::read_windows().filter(|_| pc).map(std::rc::Rc::new));
        let key = if crate::keymap::windows::arrives_as(pc, layout.as_deref(), ".", event.keystroke.key.as_str(), held) { "." } else { event.keystroke.key.as_str() };
        let chord = Chord { key, secondary: crate::keymap::windows::secondary_as(pc, held), ctrl: held.control && !pc, alt: held.alt, shift: held.shift };
        if let Route::Browser(act) = model::route(&chord, pc) {
            self.native_act(act, window, cx);
            cx.stop_propagation();
        }
    }

    /// Does what a browser key or a line of the menu says.
    fn native_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Address => self.browser_edit_address(window, cx),
            Act::Reload => self.browser_send(Cmd::Reload),
            Act::HardReload => self.browser_send(Cmd::HardReload),
            Act::Back => self.browser_send(Cmd::Back),
            Act::Forward => self.browser_send(Cmd::Forward),
            Act::ToTerminal => self.browser_hands_back(window, cx),
            Act::ZoomIn => self.native_zoom(1, cx),
            Act::ZoomOut => self.native_zoom(-1, cx),
            Act::ZoomReset => self.native_zoom(0, cx),
            Act::Find => self.native_open_find(window, cx),
        }
    }

    /// A command of the window that the native page takes while it has the keyboard: find, and the size of what is read. False where the command is the window's.
    pub(in crate::workspace) fn native_command(&mut self, command: &Command, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.native_person() || !self.browser_shown() || !(self.browser_has_keyboard(window) || self.native_find_has_keyboard(window, cx)) {
            return false;
        }
        match command {
            Command::Find => self.native_act(Act::Find, window, cx),
            Command::FindNext => self.native_find_step(false, cx),
            Command::FindPrevious => self.native_find_step(true, cx),
            Command::Bigger => self.native_act(Act::ZoomIn, window, cx),
            Command::Smaller => self.native_act(Act::ZoomOut, window, cx),
            Command::ActualSize => self.native_act(Act::ZoomReset, window, cx),
            _ => return false,
        }
        true
    }

    /// The page is made larger (`by` above 0), smaller (below 0), or what a page opens at (0: `Actual size`, which is the page as it is until `browser_zoom` says another).
    fn native_zoom(&mut self, by: i32, cx: &mut Context<Self>) {
        let opening = model::opening_zoom(self.config.browser_zoom);
        let Some(native) = self.browser.native.as_mut() else { return };
        let current = native.current;
        let Some(tab) = native.tabs.iter_mut().find(|tab| tab.id == current) else { return };
        let zoom = if by == 0 { opening } else { model::step_zoom(tab.page.zoom, by) };
        tab.page.zoom = zoom;
        native.host.zoom(current, zoom);
        // The zoom is the tab's look, which the layout keeps with its address (`browser_pages_saved`).
        self.touch(cx);
        self.browser_say(model::zoom_words(zoom), Notice::Info, cx);
    }

    /// The tab in front is laid out at the width that was chosen. False where there is no tab or the width was its own already.
    pub(super) fn native_set_width(&mut self, chosen: crate::browser::native::width::PageWidth) -> bool {
        let Some(native) = self.browser.native.as_mut() else { return false };
        let current = native.current;
        let Some(tab) = native.tabs.iter_mut().find(|tab| tab.id == current) else { return false };
        tab.width = chosen;
        true
    }

    /// What the first line of the `...` menu says: how far the page in front is zoomed.
    fn native_zoom_head(&self) -> String {
        model::zoom_words(self.native_tab().map_or(1.0, |tab| tab.page.zoom))
    }

    // ---- find in the page --------------------------------------------------------------------------------------------------------

    /// Whether the find card's field has the keyboard.
    fn native_find_has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.browser.native.as_ref().and_then(|native| native.finding.field.as_ref()).is_some_and(|field| field.read(cx).focus.is_focused(window))
    }

    /// Words typed as an input method types them, while the find card's field has the keyboard: true when it took them.
    pub(super) fn native_find_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.browser.native.as_ref().and_then(|native| native.finding.field.clone()) else { return false };
        if !field.read(cx).focus.is_focused(window) {
            return false;
        }
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        true
    }

    /// The find card opens, and the keyboard goes to its field with what was looked for last chosen.
    fn native_open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let Some(native) = self.browser.native.as_mut() else { return };
        native.finding.open = true;
        let field = match native.finding.field.clone() {
            Some(field) => field,
            None => {
                let field = cx.new(|cx| Field::new(tr!("Find in page"), theme, 12.5, window, cx));
                cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| this.native_find_changed(cx)).detach();
                native.finding.field = Some(field.clone());
                field
            }
        };
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// The words in the card changed: the page is searched as they are typed.
    fn native_find_changed(&mut self, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_mut() else { return };
        let text = native.finding.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default();
        native.finding.found = None;
        native.host.find(native.current, &text, false);
        cx.notify();
    }

    /// The next hit, or the one before.
    fn native_find_step(&mut self, backwards: bool, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_mut() else { return };
        let text = native.finding.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default();
        if !text.is_empty() {
            native.host.find(native.current, &text, backwards);
        }
    }

    /// The card closes, the marks leave the page and the keyboard goes back to it.
    fn native_close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(native) = self.browser.native.as_mut() {
            native.finding.open = false;
            native.finding.found = None;
            native.host.find(native.current, "", false);
        }
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// A key in the find card: Enter goes to the next hit (Shift: the one before), Escape closes it.
    fn native_find_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "enter" => self.native_find_step(event.keystroke.modifiers.shift, cx),
            "escape" => self.native_close_find(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    // ---- the page's lines of the `...` menu ------------------------------------------------------------------------------------------

    /// The page's lines for the head's one `...`, which has them first, then a rule, then the pane's own (`menus::browser_menu_lines`, so every way into the menu has the same
    /// lines: the button, the right button on the head, the keyboard). The person's own pages have the size of the text, Find, the link, the system's inspector, the history and
    /// the settings, and the pick of an element for the Thread; the agent's pictures have the three tools that a head with no room for them puts here (the pick, the inspector and the
    /// area that read the page for an agent, and the way out to the person's own browser). The keys are the ones the window binds for the commands that the page takes over, in the
    /// words the key map says them in.
    pub(in crate::workspace) fn page_menu_groups(&self) -> Vec<Vec<MenuLine>> {
        let line = |what: PageDo, key: &str, label: &str, enabled: bool, keys: Option<&'static str>| MenuLine {
            enabled,
            ..MenuLine::new(label, key, keys.unwrap_or(""), LineDo::Page(what))
        };
        if !self.native_person() {
            let page = self.browser_page_ready();
            let why = |line: MenuLine| MenuLine { why_not: (!line.enabled).then_some(tr!("Open a page first")), ..line };
            return vec![
                vec![
                    self.annotate_menu_line(),
                    why(line(PageDo::PickInspect, "page-inspect-agent", tr!("Inspect element for agent"), page, None)),
                    why(line(PageDo::PickArea, "page-area", tr!("Add part of the page to the prompt"), page, None)),
                    why(line(PageDo::OpenOutside, "page-open-outside", tr!("Open this page in your browser"), external_page(&self.browser.at.url).is_some(), None)),
                ],
                self.width_lines(),
            ];
        }
        let zoom = self.native_tab().map_or(1.0, |tab| tab.page.zoom);
        let opening = model::opening_zoom(self.config.browser_zoom);
        let page = self.native_page_ready();
        vec![
            vec![
                // The first line says how far the page is zoomed now, as the heading of the lines that follow: it is no line to press.
                line(PageDo::ZoomReset, "page-zoom-head", &self.native_zoom_head(), false, None),
                line(PageDo::ZoomIn, "page-zoom-in", tr!("Zoom in"), page, crate::keymap::live::keys_or("bigger-text", "⌘+")),
                line(PageDo::ZoomOut, "page-zoom-out", tr!("Zoom out"), page, crate::keymap::live::keys_or("smaller-text", "⌘−")),
                line(PageDo::ZoomReset, "page-zoom-reset", tr!("Actual size"), page && (zoom - opening).abs() > 0.001, crate::keymap::live::keys_or("actual-text-size", "⌘0")),
            ],
            self.width_lines(),
            vec![
                self.annotate_menu_line(),
                line(PageDo::Find, "page-find", tr!("Find in page"), page, crate::keymap::live::keys_or("find", "⌘F")),
                line(PageDo::HardReload, "page-hard-reload", tr!("Hard reload"), self.arrows_can().reload, crate::keymap::live::keys_or("hard-reload", "⇧⌘R")),
                line(PageDo::CopyLink, "page-copy-link", tr!("Copy link"), page, None),
                line(PageDo::OpenOutside, "page-open-outside", tr!("Open in your browser"), page, None),
                line(PageDo::Inspect, "page-inspect", tr!("Inspect page"), page, None),
            ],
            self.record_lines(),
            vec![line(PageDo::History, "page-history", tr!("History"), true, None), line(PageDo::Settings, "page-settings", tr!("Browser settings"), true, None)],
        ]
    }

    /// What stands over the panes for the person's pages: the card that finds words, and the rows under the address field. (The `...` menu is the pane's menu now and has its layer with the others.)
    pub(in crate::workspace) fn native_menu_layer(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        // The card of a typed width is the pictures' too, so it stands where the pages are none.
        let width = self.width_card_layer(cx);
        if self.browser.native.is_none() {
            return width.into_iter().collect();
        }
        self.native_find_layer(cx).into_iter().chain(width).chain(self.native_suggest_layer(cx)).collect()
    }

    /// Does what a page line of the head's `...` says. The pane menu is closed already (`line_do`).
    pub(in crate::workspace) fn page_menu_do(&mut self, what: PageDo, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
        match what {
            PageDo::ZoomIn => self.native_zoom(1, cx),
            PageDo::ZoomOut => self.native_zoom(-1, cx),
            PageDo::ZoomReset => self.native_zoom(0, cx),
            PageDo::Find => self.native_open_find(window, cx),
            PageDo::CopyLink => {
                if let Some(url) = self.native_tab().map(|tab| tab.page.url.clone()).filter(|url| model::allowed_page(url)) {
                    cx.write_to_clipboard(ClipboardItem::new_string(url));
                    self.browser_say(tr!("Link copied").to_string(), Notice::Info, cx);
                }
            }
            PageDo::OpenOutside => self.browser_open_page_outside(cx),
            PageDo::Inspect => {
                let opened = self.browser.native.as_ref().is_some_and(|native| native.host.inspect(native.current));
                if !opened {
                    self.browser_say(tr!("This page cannot be inspected here").to_string(), Notice::Info, cx);
                }
            }
            PageDo::History => self.native_open_sheet(Sheet::History, cx),
            PageDo::Settings => self.native_open_sheet(Sheet::Settings, cx),
            PageDo::Select => self.toggle_browser_annotate(window, cx),
            PageDo::PickInspect => self.toggle_browser_inspect(window, cx),
            PageDo::PickArea => self.toggle_browser_area(window, cx),
            PageDo::HardReload => self.browser_send(Cmd::HardReload),
            PageDo::Width(chosen) => self.browser_choose_width(chosen, cx),
            PageDo::WidthCustom => self.width_open_card(window, cx),
            PageDo::Record => self.native_record_arm(cx),
            PageDo::RecordStop => self.native_record_stop(crate::browser::native::capture::Stop::Stopped, cx),
            PageDo::RecordShow => self.native_open_sheet(Sheet::Requests, cx),
        }
        cx.notify();
    }

    fn native_open_sheet(&mut self, sheet: Sheet, cx: &mut Context<Self>) {
        if let Some(native) = self.browser.native.as_mut() {
            native.sheet = Some(sheet);
            native.clear_asked = false;
        }
        cx.notify();
    }

    fn native_close_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(native) = self.browser.native.as_mut() {
            native.sheet = None;
            native.clear_asked = false;
        }
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// A press on `Clear browsing data`. What it takes away is not given back (the logins, the cookies, the pages seen), so the first press only asks, the button then says what the next one does,
    /// and the second clears.
    fn native_clear_pressed(&mut self, cx: &mut Context<Self>) {
        let Some(native) = self.browser.native.as_mut() else { return };
        if clear_press(&mut native.clear_asked) {
            self.native_clear_data(cx);
        } else {
            cx.notify();
        }
    }

    /// What the browser kept of the person (logins, cookies, caches, and the pages seen) is taken away.
    pub(super) fn native_clear_data(&mut self, cx: &mut Context<Self>) {
        // The pages that the start page kept in memory are part of what was seen.
        self.browser.start.recents.clear();
        let Some(native) = self.browser.native.as_mut() else { return };
        native.host.clear_data();
        if native.visited.clear() {
            let _ = native.visited.save(&profile::history_file());
        }
        cx.notify();
    }

    // ---- what is drawn --------------------------------------------------------------------------------------------------------------

    /// The pane while the person's own pages are in front: their tabs, the page's place and the line at the foot. None while the agent's browser is.
    pub(super) fn frozen_page(&self) -> Option<&Picture> {
        self.browser.native.as_ref()?.frozen.as_ref().map(|(picture, _)| picture)
    }

    pub(super) fn frozen_target(&self) -> Option<&Option<AreaRecipient>> {
        self.browser.native.as_ref()?.frozen.as_ref().map(|(_, target)| target)
    }

    pub(super) fn clear_frozen_page(&mut self, cx: &mut Context<Self>) {
        if let Some(native) = self.browser.native.as_mut() {
            if native.freezing.take().is_some() { self.browser.pick = Pick::Off; }
            if let Some((picture, _)) = native.frozen.take() {
                self.browser.pick = Pick::Off;
                cx.drop_image(picture.image, None);
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn freeze_page(&mut self, cx: &mut Context<Self>) {
        let target = self.area_recipient(self.browser_deliver_targets(cx).first(), cx);
        let Some(native) = self.browser.native.as_mut() else { return };
        let Some(snapshot) = native.host.freeze(native.current) else {
            self.browser_area_cancel(cx);
            self.browser_say(tr!("The picture was not kept").to_string(), Notice::Trouble, cx);
            return;
        };
        let id = Rc::new(());
        native.freezing = Some(id.clone());
        let tab = native.current;
        cx.spawn(async move |this, cx| {
            let received = snapshot.await.ok();
            let picture = cx.background_executor().spawn(async move {
                let (png, (vw, vh)) = received?;
                let mut pixels = image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok()?.into_rgba8();
                let (w, h) = pixels.dimensions();
                for pixel in pixels.pixels_mut() { pixel.0.swap(0, 2); }
                let image = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
                Some(Picture { image, seq: 0, w, h, vw, vh })
            }).await;
            let _ = this.update(cx, |ws, cx| {
                if !ws.browser_shown() || !ws.browser.pick.is_on() || !ws.native_person() { return }
                let Some(native) = ws.browser.native.as_mut() else { return };
                if native.current != tab || !native.freezing.as_ref().is_some_and(|held| Rc::ptr_eq(held, &id)) { return }
                native.freezing = None;
                if let Some(picture) = picture {
                    native.frozen = Some((picture, target));
                    cx.notify();
                } else {
                    ws.browser_area_cancel(cx);
                    ws.browser_say(tr!("The picture was not kept").to_string(), Notice::Trouble, cx);
                }
            });
        }).detach();
    }

    pub(super) fn native_body(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.native_person() {
            return None;
        }
        Some(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.native_taken_strip(cx))
                .children(self.native_tabs(cx))
                .child(if self.frozen_page().is_some() { self.browser_page(cx).into_any_element() } else { self.native_page(cx).into_any_element() })
                .child(self.browser_status(cx))
                .into_any_element(),
        )
    }

    /// The chips of the person's tabs, the plus, and the chip that goes to the agent's browser where it has one. None where there is one tab and no such chip (`strip_wanted`): the head's
    /// address says the page, and the plus is in the head's right group (`native_newtab`). The chips are a row that scrolls where they do not fit, and the plus and the agent's chip stand
    /// after it, so that neither is ever pushed out of the pane (`tab_chip::Row`).
    fn native_tabs(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let theme = self.theme;
        let (chips, current): (Vec<(TabId, String)>, TabId) = match self.browser.native.as_ref() {
            Some(native) => (native.tabs.iter().map(|tab| (tab.id, tab_label(&tab.page))).collect(), native.current),
            None => (Vec::new(), 0),
        };
        if !self.native_strip_drawn() {
            return None;
        }
        let names = tab_chip::Names { chip: "native-tab", close: "native-tab-close" };
        let front = chips.iter().position(|(id, _)| *id == current);
        let chips = chips
            .into_iter()
            .map(|(id, label)| {
                tab_chip::tab_chip(
                    names,
                    id as usize,
                    &label,
                    id == current,
                    theme,
                    cx.listener(move |this, _: &ClickEvent, window, cx| this.native_select_tab(id, window, cx)),
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.native_close_tab(id, window, cx);
                        cx.stop_propagation();
                    }),
                )
            })
            .collect();
        let row = self.browser.native.as_ref()?.chips.of("native-tabs", front, chips);
        Some(div()
            .flex_none()
            .h(px(tab_chip::TAB_STRIP))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .overflow_hidden()
            .child(row)
            .child(self.native_newtab(None, cx))
            .child(div().flex_1())
            .children(self.native_agent_chip(cx)))
    }

    /// The plus that opens a tab of the person's own pages: at the end of the strip, and where the strip is not drawn at the front of the head's right group (`group` is the group of the
    /// head's band, which brings its picture with the pointer, as the head's own buttons come).
    pub(super) fn native_newtab(&self, group: Option<SharedString>, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let button = controls::icon_button("native-newtab", assets::PLUS, theme)
            .tooltip(widgets::tip(tr!("New tab"), None, None, theme))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.native_open_tab(None, window, cx)));
        probe::named(
            match group {
                Some(group) => button.chrome().shown_with(group),
                None => button,
            },
            || "native-newtab".to_string(),
        )
    }

    /// Whether the strip of the person's tabs is drawn under the head (`strip_wanted`): more than one tab, or the chip that goes to the agent's browser.
    pub(super) fn native_strip_drawn(&self) -> bool {
        self.browser.native.as_ref().is_some_and(|native| strip_wanted(native.tabs.len(), self.native_agent_here()))
    }

    /// Whether an agent has a browser that can be looked at: it is showing, or a page was opened in it.
    fn native_agent_here(&self) -> bool {
        matches!(self.browser.conn, Conn::Live(_)) || self.browser.seen_open.is_some()
    }

    /// The chip that brings the pane to the agent's browser. While the agent is at work in it and the person's pages are in front, a dot of the colour of an agent at work stands before the
    /// words (`agent_at_work`), so that a person on their own pages sees that something goes on behind the chip. It stands still: the work of an agent is told by one thing that moves.
    fn native_agent_chip(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.native_agent_here() {
            return None;
        }
        let theme = self.theme;
        let source = if self.native_person() { Source::Person } else { Source::Agent };
        let at_work = agent_at_work(source, &self.browser.conn, self.browser.agent.busy);
        Some(probe::named(
            div()
                .id("native-source-agent")
                .flex_none()
                .h(px(tab_chip::TAB_CHIP))
                .px(px(controls::MD))
                .flex()
                .items_center()
                .gap(px(design::XS))
                .shaped(Form::Press)
                .text_size(px(12.0))
                .cursor_pointer()
                .text_color(theme.text_dim)
                .lit_shaped(&theme, Lit::Chip)
                .tooltip(widgets::tip(tr!("The browser an agent drives"), None, None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.native_show(Source::Agent, cx)))
                .children(at_work.then(|| probe::named(widgets::dot(theme.working(), 6.0), || "native-source-agent-dot".to_string())))
                .child(SharedString::from(tr!("Agent's browser"))),
            || "native-source-agent".to_string(),
        ).into_any_element())
    }

    /// While control of the agent's browser is the person's and the pane shows their own pages: one row that says the agent waits, and hands control back.
    fn native_taken_strip(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.browser.agent.taken_over {
            return None;
        }
        let theme = self.theme;
        Some(
            div()
                .flex_none()
                .h(px(TABS_HEIGHT))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(tr!("The agent's browser is waiting for you"))))
                .child(probe::named(
                    div()
                        .id("native-hand-back")
                        .flex_none()
                        .h(px(22.0))
                        .px(px(8.0))
                        .flex()
                        .items_center()
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .text_color(theme.text)
                        .lit(&theme, Lit::Chip)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.browser_hand_back(window, cx);
                            this.native_show(Source::Agent, cx);
                        }))
                        .child(SharedString::from(tr!("Hand back"))),
                    || "native-hand-back".to_string(),
                ))
                .into_any_element(),
        )
    }

    /// While the agent's browser is in front, the row that says so and goes back to the person's own pages.
    pub(super) fn native_source_bar(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if !self.native_active() || self.native_person() {
            return None;
        }
        let theme = self.theme;
        Some(
            div()
                .flex_none()
                .h(px(TABS_HEIGHT))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(probe::named(
                    div()
                        .id("native-source-person")
                        .flex_none()
                        .h(px(22.0))
                        .px(px(9.0))
                        .flex()
                        .items_center()
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .text_color(theme.text_dim)
                        .lit(&theme, Lit::Chip)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.native_show(Source::Person, cx);
                            let focus = this.browser.focus.clone();
                            window.focus(&focus, cx);
                        }))
                        .child(SharedString::from(tr!("Your browser"))),
                    || "native-source-person".to_string(),
                ))
                .child(
                    div()
                        .flex_none()
                        .h(px(22.0))
                        .px(px(9.0))
                        .flex()
                        .items_center()
                        .shaped(Form::Chip)
                        .text_size(px(11.5))
                        .text_color(theme.text)
                        .selected_tone(&theme, Tone::Raised)
                        .child(SharedString::from(tr!("Agent's browser"))),
                )
                .into_any_element(),
        )
    }

    /// The card that finds words in the page, while it is open: a floating card at the top right of the page's place, a step in from its edges, drawn with what the window lays over its panes
    /// (`native_menu_layer`) so that it stands over the system's view and the page does not move for it. The search mark, the field, what the search said, Previous, Next and Close; Previous and Next are
    /// off while there is nothing typed and while the page has nothing for it. None while it is closed and while no pane of the Browser is in front.
    fn native_find_layer(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let native = self.browser.native.as_ref().filter(|native| native.finding.open && native.source == Source::Person)?;
        let field = native.finding.field.clone()?;
        let (left, top, wide, _) = self.browser.area.get();
        if !self.browser_shown() || wide < 1.0 {
            return None;
        }
        let theme = self.theme;
        let steps = find_steps(!field.read(cx).text().is_empty(), native.finding.found);
        let width = (wide - 2.0 * FIND_INSET).min(FIND_WIDTH);
        let said = div()
            .flex_none()
            .min_w(px(FIND_SAYS))
            .flex()
            .justify_end()
            .text_size(px(12.0))
            .text_color(theme.warn)
            .children((native.finding.found == Some(false)).then(|| SharedString::from(tr!("Not found"))));
        let step = |id: &'static str, icon: &'static str, label: &'static str, backwards: bool, cx: &mut Context<Self>| {
            probe::named(
                controls::icon_button(id, icon, theme)
                    .disabled(!steps)
                    .tooltip(widgets::tip(label, None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if steps {
                            this.native_find_step(backwards, cx);
                        }
                    })),
                move || id.to_string(),
            )
        };
        let card = div()
            .w(px(width))
            .h(px(FIND_HEIGHT))
            .pl(px(10.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .shaped(Form::Control)
            .tone(&theme, Tone::Floating)
            .edge(&theme, Tone::Floating)
            // What is inside is not "anywhere else", and the page under the card is not pressed through it.
            .occlude()
            .child(svg().path(assets::SEARCH).size(px(controls::ICON)).flex_none().text_color(theme.text_faint))
            .child(probe::named(
                div()
                    .id("native-find")
                    .flex_1()
                    .min_w_0()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.native_find_key(event, window, cx)))
                    .child(field),
                || "native-find".to_string(),
            ))
            .child(said)
            .child(step("native-find-prev", assets::CHEVRON_UP, tr!("Previous"), true, cx))
            .child(step("native-find-next", assets::CHEVRON_DOWN, tr!("Next"), false, cx))
            .child(probe::named(
                controls::icon_button("native-find-close", assets::CLOSE, theme)
                    .tooltip(widgets::tip(tr!("Close"), None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.native_close_find(window, cx))),
                || "native-find-close".to_string(),
            ));
        Some(div().absolute().top(px(top + FIND_INSET)).left(px(left + wide - FIND_INSET - width)).child(popover_kit::arrive(card, "native-find-card")).into_any_element())
    }

    /// The page's place. The system's view is put in it by the canvas (`Host::place`); a page with nothing to draw says so, and a card (history, settings) stands where the page
    /// would. The place has no fill of its own: where no page is drawn (a tab that is empty, a load that failed, a card) it is the pane's own ground, the one the head stands on, and
    /// not a darker well of another colour (his A1085a: «браузер некрасиво выглядит», the black page under a grey head). A page that is drawn covers it with its own pixels.
    fn native_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let Some(native) = self.browser.native.as_ref() else { return div().into_any_element() };
        let (host, placed, area) = (native.host.clone(), native.placed.clone(), self.browser.area.clone());
        let shown = host.clone();
        let blank = self.native_tab().is_none_or(|tab| is_blank(&tab.page));
        let sheet = native.sheet;
        // What did not load is said in the page's place with the address that was asked for and why (a first load that failed leaves the web view with a blank page, so the window is
        // the one that knows what the person typed).
        let failure = self.native_tab().and_then(|tab| tab.page.failed.clone().map(|why| (tab.page.url.clone(), why)));
        let draws = !blank && sheet.is_none() && failure.is_none();
        let landmark = page_landmark(draws, self.native_tab().map(|tab| &tab.page));
        // The page of a chosen width stands in the middle of its place, as wide as that width is at the zoom the page has; the place is the card's and the rest of it is the pane's ground (`page_width.rs`).
        let (chosen, zoom) = self.native_tab().map_or((crate::browser::native::width::PageWidth::Panel, 1.0), |tab| (tab.width, tab.page.zoom));
        probe::named(
            div()
                .id("browser-page")
                .flex_1()
                .min_h_0()
                .relative()
                .overflow_hidden()
                .track_focus(&self.browser.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.native_key(event, window, cx)))
                .when_some(landmark, |card, name| card.role(gpui_kit::Role::Group).aria_label(SharedString::from(name)))
                .child(
                    canvas(
                        move |bounds, window, cx| {
                            area.set((f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)));
                            // While a pane or a tab is carried the page stands aside: the drop places are drawn in the window and the pointer is the window's. A drag of files from outside the window that is in the window is the
                            // page's where it is over the card, so the page stays (Windows only: `native_drag_is_the_page_s`).
                            if page_stays(draws, cx.has_active_drag(), native_drag_is_the_page_s(host.as_ref())) {
                                host.place(window, Some(narrowed(bounds, chosen, zoom)));
                                placed.set(true);
                            }
                        },
                        // The pointer over the page shows the page's cursor (the page that is in front is the one that `place` told the mouse of): the style is said in the paint, where the window takes it.
                        move |_, _, window, _| {
                            if draws {
                                native_cursor(shown.as_ref(), window);
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
                .when(blank && sheet.is_none() && failure.is_none(), |page| {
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
                })
                .when_some(failure.filter(|_| sheet.is_none()), |page, (url, why)| page.child(self.native_failure(&url, &why, cx)))
                .children(sheet.map(|sheet| self.native_sheet(sheet, cx))),
            || "browser-page".to_string(),
        )
        .into_any_element()
    }

    /// The page's place when its address did not load: `Can't reach 127.0.0.1:8939`, the reason in the words of the system's failures (`io_words`: the connection was refused, it took too
    /// long; the table of the host: the server's name could not be found) as one line under it, `Try again`, which asks for the same address (a reload of a page that never was would do nothing: `native_send`), and `Ask agent`, which puts the
    /// question of what is wrong on the prompt of an agent.
    fn native_failure(&self, url: &str, why: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let reload = |this: &mut Self, cx: &mut Context<Self>| {
            this.browser_send(Cmd::Reload);
            cx.notify();
        };
        // The address is a port here that a forward of this Computer holds, and that forward gave up for a login that only a person at a terminal can make: that is why nothing answers, and a second try
        // cannot help before the sign-in is done. The sign-in is what the block offers, with what ssh said as the reason, and `Try again` (which asks for the same address) is the second way, for after it.
        // `Ask agent` is not offered: no agent can sign a person in to their Computer.
        if let Some((local, remote, said)) = self.forward_refused_for(url) {
            let mono = SharedString::from(self.config.font.family.clone());
            let sign_in = Way::new("native-set-up", tr!("Set up in a Terminal tab"), cx.listener(move |this, _: &ClickEvent, _, cx| this.forward_sign_in(local, remote, cx)));
            let block = StateBlock::failed(Room::Page, unreachable_title(url), Why::said(&said, mono), sign_in, &theme).also(
                "native-try-again",
                tr!(controls::RETRY),
                cx.listener(move |this, _: &ClickEvent, _, cx| reload(this, cx)),
            );
            return div().size_full().flex().flex_col().child(block.named("state-native-failed")).into_any_element();
        }
        let again = Way::retry("native-try-again", cx.listener(move |this, _: &ClickEvent, _, cx| reload(this, cx)));
        // The second way out: the question is made now, from what the page says, and goes to the prompt of an agent as the other things the browser adds to it do (nothing is sent).
        let question = failure_for_agent(url, why);
        let ask = cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.browser_deliver_to_agent(question.clone(), tr!(annotating::FAILURE_ADDED), Some(window), cx);
        });
        // A failure that was told with no words (a stand-in's, or a host that had none) still says that the page did not load.
        let why = if why.trim().is_empty() { tr!("The page could not be loaded") } else { why };
        let block = StateBlock::failed(Room::Page, unreachable_title(url), Why::plain(capital(why)), again, &theme);
        let block = match next_step(why) {
            Some(step) => block.hint(step),
            None => block,
        };
        div().size_full().flex().flex_col().child(block.also("native-ask-agent", tr!("Ask agent"), ask).named("state-native-failed")).into_any_element()
    }

    /// The history of the pages seen, or the settings of the browser, in the page's place.
    fn native_sheet(&self, sheet: Sheet, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let asked = self.browser.native.as_ref().is_some_and(|native| native.clear_asked);
        let visited: Vec<(String, String)> = match (sheet, self.browser.native.as_ref()) {
            (Sheet::History, Some(native)) => {
                native.visited.list("", 200).into_iter().map(|visit| (visit.url.clone(), if visit.title.is_empty() { shown_address(&visit.url) } else { visit.title.clone() })).collect()
            }
            _ => Vec::new(),
        };
        let title = match sheet {
            Sheet::History => tr!("History"),
            Sheet::Settings => tr!("Browser settings"),
            Sheet::Requests => tr!("Failed requests"),
        };
        let head = div()
            .flex_none()
            .h(px(36.0))
            .px(px(design::MD))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(div().flex_1().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(title)))
            .child(probe::named(
                controls::icon_button("native-sheet-close", assets::CLOSE, theme)
                    .tooltip(widgets::tip(tr!("Close"), None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.native_close_sheet(window, cx))),
                || "native-sheet-close".to_string(),
            ));
        let body = match sheet {
            Sheet::History => {
                let empty = visited.is_empty();
                div()
                    .id("native-history")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(design::SM))
                    .flex()
                    .flex_col()
                    .children(visited.into_iter().enumerate().map(|(n, (url, label))| {
                        let go = url.clone();
                        probe::named(
                            div()
                                .id(("native-visit", n))
                                .flex_none()
                                .h(px(28.0))
                                .px(px(design::SM))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .cursor_pointer()
                                .lit(&theme, Lit::Menu)
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.native_navigate(go.clone(), window, cx)))
                                .child(div().flex_none().max_w(px(280.0)).truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(label)))
                                .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(shown_address(&url)))),
                            move || format!("native-visit-{n}"),
                        )
                    }))
                    .children(empty.then(|| div().px(px(design::SM)).py(px(design::SM)).text_size(px(12.5)).text_color(theme.text_faint).child(SharedString::from(tr!("Nothing yet")))))
                    .into_any_element()
            }
            Sheet::Settings => div()
                .id("native-settings")
                .flex_1()
                .min_h_0()
                .px(px(design::MD))
                .flex()
                .flex_col()
                .gap(px(design::SM))
                .child(div().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(tr!(
                    "Logins are kept between runs, in a store that only this app reads. An agent’s browser never sees it."
                ))))
                // The probe is the button alone (the box is as wide as the button, not as the card), so that a script that clicks it lands on it.
                .child(probe::named(
                    div().flex_none().flex().self_start().child(
                        controls::destructive_button("native-clear-data", if asked { tr!("Sure? Clear it") } else { tr!("Clear browsing data") }, asked, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.native_clear_pressed(cx))),
                    ),
                    || "native-clear-data".to_string(),
                ))
                .into_any_element(),
            Sheet::Requests => self.record_body(cx),
        };
        // It stands on the page's place, which is the pane's own ground: no fill of its own, so the card is one surface with the head over it.
        probe::named(div().absolute().top_0().left_0().size_full().flex().flex_col().child(head).child(body), || "native-sheet".to_string())
        .into_any_element()
    }

    /// The last child of the window: it hides the system's view in a frame that did not draw the page's place (the card is not there: another tab is in front, the pane is
    /// closed, a sheet covers it). None where the pages are pictures.
    pub(in crate::workspace) fn native_sentinel(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let native = self.browser.native.as_ref()?;
        let (host, placed) = (native.host.clone(), native.placed.clone());
        let ears = native.host.clone();
        let this = cx.weak_entity();
        Some(
            canvas(
                move |_, window, _| {
                    if !placed.replace(false) {
                        host.place(window, None);
                    }
                },
                // What the window's own input takes of the mouse is told to the host, for the lines of the log that put it beside what the system sent. The listeners stop nothing and change nothing.
                move |_bounds, _, window, _| {
                    // The last thing the panes' layer paints, so a test can tell what the window lays over the pages (`probe::painted_over`) from what lies under them.
                    #[cfg(feature = "offscreen")]
                    crate::probe::note("native-sentinel", _bounds);
                    let host = ears.clone();
                    window.on_mouse_event(move |_: &gpui_kit::MouseDownEvent, phase, _, _| {
                        if phase.capture() {
                            host.took(web::Took::Press);
                        }
                    });
                    let host = ears.clone();
                    window.on_mouse_event(move |_: &gpui_kit::MouseUpEvent, phase, _, _| {
                        if phase.capture() {
                            host.took(web::Took::Lift);
                        }
                    });
                    let host = ears.clone();
                    window.on_mouse_event(move |_: &gpui_kit::MouseMoveEvent, phase, _, _| {
                        if phase.capture() {
                            host.took(web::Took::Move);
                        }
                    });
                    // A lift of the left button that comes to the window while a pick is on ends the pick unless it is on the page (`pick_elsewhere.rs`). The window is asked in the capture phase, before any
                    // control has the lift, and the end is decided after them, so the pick button and this one never fight over the state.
                    window.on_mouse_event(move |event: &gpui_kit::MouseUpEvent, phase, window, cx| {
                        if phase.capture() && event.button == gpui_kit::MouseButton::Left {
                            let at = event.position;
                            let _ = this.update(cx, |ws, cx| {
                                if ws.browser.annotate.is_on() {
                                    cx.defer_in(window, move |ws, _, cx| ws.native_pick_lifted(at, cx));
                                }
                            });
                        }
                    });
                },
            )
            .absolute()
            .w(gpui_kit::px(0.0))
            .h(gpui_kit::px(0.0))
            .into_any_element(),
        )
    }

    /// What the native pages say, for a scripted run.
    pub(super) fn native_describe(&self, out: &mut String) {
        let Some(native) = self.browser.native.as_ref() else { return };
        out.push_str(&format!(
            "  native: {}, {} tabs, front {}{}{}\n",
            if native.source == Source::Person { "person" } else { "agent" },
            native.tabs.len(),
            native.current,
            if native.finding.open { " finding" } else { "" },
            match native.sheet {
                Some(Sheet::History) => " history",
                Some(Sheet::Settings) => " settings",
                Some(Sheet::Requests) => " requests",
                None => "",
            },
        ));
        // Where the front page stands and who has the keyboard, so that a script can wait for a page to load and see where a press went.
        if let Some(tab) = self.native_tab() {
            out.push_str(&format!("  native page: {} | {} | loading {} | failed {}\n", tab.page.url, tab.page.title, tab.page.loading, tab.page.failed.is_some()));
        }
        out.push_str(&format!("  native keyboard: {:?}, picking {}\n", native.host.holder(), native.picking));
        self.width_describe(out);
        self.record_describe(out);
        // The card of rows under the address field, while there is one: a frame that nothing else changed lists no controls, so a script reads the card here.
        if let Some((rows, lit)) = self.native_card() {
            out.push_str(&format!("  native card: {rows} rows, lit {lit}\n"));
        }
        // The line that the foot says, while it says one (the words of a pick that had no Thread to go to, a refused download).
        if let Some((said, _)) = self.browser.said.as_ref() {
            out.push_str(&format!("  native said: {said}\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_is_called_by_its_title_then_its_place_then_new_tab() {
        let mut page = PageState::default();
        assert_eq!(tab_label(&page), "New tab");
        page.url = "https://example.com/docs/".to_string();
        assert_eq!(tab_label(&page), "example.com/docs");
        page.title = "  Docs  ".to_string();
        assert_eq!(tab_label(&page), "Docs");
    }

    #[test]
    fn the_card_is_named_for_the_page_that_is_drawn_in_it_and_for_nothing_else() {
        let mut page = PageState { url: "https://example.com/docs/".to_string(), ..PageState::default() };
        assert_eq!(page_landmark(true, Some(&page)).as_deref(), Some("Web page: example.com/docs"));
        page.title = "  Docs  ".to_string();
        assert_eq!(page_landmark(true, Some(&page)).as_deref(), Some("Web page: Docs"), "the page is called what its tab's chip calls it");
        assert_eq!(page_landmark(false, Some(&page)), None, "a card that draws no page (a blank tab, a failed load, the history) is named for none");
        assert_eq!(page_landmark(true, None), None, "and a window with no tab has none");
    }

    #[test]
    fn a_page_with_no_address_and_no_load_has_nothing_to_draw() {
        let mut page = PageState::default();
        assert!(is_blank(&page));
        page.url = "about:blank".to_string();
        assert!(is_blank(&page));
        page.loading = true;
        assert!(!is_blank(&page));
        page.loading = false;
        page.url = "https://example.com/".to_string();
        assert!(!is_blank(&page));
    }

    #[test]
    fn a_colour_is_said_as_a_page_reads_it() {
        assert_eq!(css(gpui_kit::hsla(0.0, 0.0, 1.0, 1.0)), "rgba(255, 255, 255, 1.00)");
        assert_eq!(css(gpui_kit::hsla(0.0, 0.0, 0.0, 0.5)), "rgba(0, 0, 0, 0.50)");
    }

    #[test]
    fn the_word_of_a_window_is_not_the_word_of_the_next_one() {
        let (one, two) = (fresh_nonce(), fresh_nonce());
        assert!(one.starts_with("cp-") && one.len() >= 19, "{one}");
        assert_ne!(one, two);
    }

    #[test]
    fn a_page_stands_aside_for_what_is_carried_unless_it_is_a_drag_from_outside_that_the_page_is_given() {
        assert!(page_stays(true, false, false), "nothing is carried");
        assert!(!page_stays(true, true, false), "a pane or a tab is carried: the drop places are the window's, and the page stands aside");
        assert!(page_stays(true, true, true), "a drag from outside is in the window and the page is given what is over it: the page stays");
        assert!(page_stays(true, false, true), "and a drag that is the page's while the window carries nothing is no reason to take it away");
        assert!(!page_stays(false, false, false) && !page_stays(false, true, true), "a page that is not drawn is not placed, whatever is carried");
    }

    /// A host that has a drag from outside in it, or has none, and says nothing else.
    #[cfg(all(windows, feature = "native-browser"))]
    struct Dragged(bool);

    #[cfg(all(windows, feature = "native-browser"))]
    impl Host for Dragged {
        fn place(&self, _window: &mut Window, _bounds: Option<gpui_kit::Bounds<gpui_kit::Pixels>>) {}
        fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
            Ok(())
        }
        fn select(&self, _tab: TabId) {}
        fn close(&self, _tab: TabId) {}
        fn go(&self, _tab: TabId, _to: Go) {}
        fn zoom(&self, _tab: TabId, _zoom: f64) {}
        fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}
        fn script(&self, _tab: TabId, _source: &str) {}
        fn inspect(&self, _tab: TabId) -> bool {
            false
        }
        fn focus(&self, _on: bool) {}
        fn has_focus(&self) -> bool {
            false
        }
        fn clear_data(&self) {}
        fn dragged_in(&self) -> bool {
            self.0
        }
    }

    #[test]
    #[cfg(all(windows, feature = "native-browser"))]
    fn the_pane_asks_the_host_whether_a_drag_from_outside_is_in_the_window() {
        assert!(native_drag_is_the_page_s(&Dragged(true)));
        assert!(!native_drag_is_the_page_s(&Dragged(false)));
    }
}
