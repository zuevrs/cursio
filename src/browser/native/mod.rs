//! The page that a person reads in the Browser, drawn by the system's own web view (`browser_view = "native"`): a WebKit page on the Mac, the system's own web view on Windows. It is the person's own
//! browser inside the pane, with logins that stay (`profile`), and it is NOT the agent's: the agent drives a Chromium of its own over a pipe (`browser`), and nothing of what is
//! kept here ever goes to it. Whatever the web view reports comes back to the window as an `Event`, in a queue that the window reads when it is woken, so that no callback of the
//! system runs window code.
//!
//! Everything that is not about one system's web view is in files with no `cfg(target_os)`: `model` (what a page is, which addresses it may go to, the keys), `history`, `suggest` (the rows under the address field), `pick`, and `dialogs` (the words of a page's own
//! dialogs, for the systems that have them).
//! `macos.rs` is the one file that names WebKit, and the folder `windows/` the one that names the web view of Windows: each does what `Host` says, and neither is read by the other.

#[cfg(any(target_os = "macos", test))]
mod challenge;
#[cfg(any(target_os = "macos", test))]
mod dialogs;
// A record of the failed requests of one page, made when the person asks: what it keeps and never keeps is in the file's head.
pub mod capture;
pub mod history;
pub mod model;
pub mod pick;
pub mod recents;
pub mod suggest;
// How wide a page is laid out (a phone's width, a tablet's, one typed): the arithmetic, where no window is needed to test it.
pub mod width;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::png_of;
/// The page on Windows, in a build that has the layers in the window (the feature `native-browser`: GPUI Fast, which is the Windows build that can stand a native view in the window's
/// composition). Any other Windows build carries none of it, and its window keeps the pictures.
#[cfg(all(windows, feature = "native-browser"))]
mod windows;
/// A container of the window's composition to put a native view in (the way the Browser's own pages get theirs), for the web views of the visuals in a Thread.
#[cfg(target_os = "macos")]
pub(crate) use macos::surface::Surface;
#[cfg(test)]
mod dialogs_tests;
#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod recents_tests;
#[cfg(test)]
mod suggest_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod challenge_tests;
// What the failed-request record and the note of a picked element take out of a page's words, on either system's web view.
#[cfg(test)]
mod capture_scope_tests;

use futures::channel::mpsc::UnboundedSender;
use gpui_kit::{Bounds, Pixels, Window};
use model::{Caps, TabId};
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
use model::{Change, Refusal};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The variable that asks a scripted run for the stand-in for the person's pages (the window's native pane has it: `stand_in`): a scene sets it in its header.
#[cfg(all(feature = "offscreen", target_os = "macos"))]
pub(crate) const STAND_IN_VARIABLE: &str = "CURSIO_NATIVE_STAND_IN";

/// What a system's web view tells the window: one list for the two systems that have one, the Mac's and Windows' (in the build that has the layers), because a page says the same things on either. The variants marked
/// `cfg(windows)` are the ones that only Windows' view says: its page is drawn into the window's own composition, so the window has to hear what a view of the system's own would have done by itself (that the web view
/// cannot go on, that a page is made, the page's cursor, the keys that the window keeps from the page, a clearing that failed, a record that went with its page). A callback of the system makes one and nothing else (`macos`'s wire, `windows::wire`), which is
/// why the queue below takes them from any thread. Only a system's web view makes one (`create`), and no test of the window does: it, `Refusal` and the window's way of hearing it are there and nowhere else, so that the GUI
/// check of a system with no web view yet, its tests included, finds no `dead_code` in them (b2374). What the tests do read (`Change`, the pick's messages) is behind `any(target_os = "macos", test)`.
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
#[derive(Debug, PartialEq)]
pub enum Event {
    /// A tab's page changed in the way `Change` says: its address, its title, whether it loads, which way it can go in its history, or that it did not load.
    Page { tab: TabId, change: Change },
    /// A page asked for a window of its own (a link with a target, `window.open`): a new tab at this address. Windows tells it for a page that a person asked for and for no other.
    NewTab { from: TabId, url: String },
    /// Something was not done, and the person is told why.
    Refused { tab: TabId, what: Refusal },
    /// The mouse went down on the page: the keyboard is the page's now. On Windows the window's composition gives a press to the page and not to the card under it, so the card's own focus never hears it.
    Pressed,
    /// What the script of the pick said (see `pick::decode`): the string that its function was called with, from the world that the script runs in. Or what the script of the record said (`capture::decode`): the string
    /// that the page's script posted, from the page of this tab and of no other. The window tells which it was by the word that the message carries.
    Script { tab: TabId, json: String },
    /// A search in the page ended (on Windows also each time that the runtime counts the matches again while a search lives): whether anything was found.
    Found { tab: TabId, found: bool },
    /// The process that draws a page ended (on Windows also the browser process that every page belongs to) and the page is loaded again: the person is told so where it is the page in front, and a page in another tab is brought back
    /// with no word (`model::crash_is_told`).
    Crashed { tab: TabId },
    /// What the browser had kept (cookies, logins, caches) is gone.
    Cleared,
    /// The web view cannot go on, for the reason that `why` says (it is for the log): the window keeps the pictures from now on.
    #[cfg(windows)]
    Down { why: String },
    /// A tab's page is made, and hidden: the window lays the pages out again, which shows it if its tab is in front. A page is made some time after its tab is opened (`Host::open` does not wait for it).
    #[cfg(windows)]
    Made { tab: TabId },
    /// The cursor that the page asks for may be another: the page said so, or the pointer came to the page or left it. The window is drawn again, and asks `Host::cursor` there.
    #[cfg(windows)]
    Cursor,
    /// What the browser had kept is still there, for the reason that `why` says (it is for the log): the person is told so.
    #[cfg(windows)]
    NotCleared { why: String },
    /// A key of the window's own (one of its chords) was pressed while the page had the keyboard: the web view showed it to the host before the page and the host took it from the page, so the window runs it as it
    /// runs a key that came to it by itself.
    #[cfg(windows)]
    Chord(model::Stroke),
    /// A key of the browser's own (the address, reload, find, the size of the page, back to the Thread or the terminal) was pressed while the page had the keyboard, and was taken from the page: the window does what it says.
    #[cfg(windows)]
    Act(model::Act),
    /// The record of failed requests that was put in this tab's page (`Host::record`) is gone with the page: the page was made again after the browser process of the web view ended (it is not put in again: a new page has
    /// none), or the web view would not keep the script for the documents to come. The window ends the record that it holds for the tab as it ends one whose page was left, so that what was seen stays and a page that
    /// was not watched is never said to have made no requests.
    #[cfg(windows)]
    RecordLost { tab: TabId },
}

/// The same on a system that has no web view (`create`): no event is made there, and an enum with no variant has no value, so `Events::take` is always empty and what the window does
/// with an event is not written (`native_hear` matches nothing).
#[cfg(not(any(target_os = "macos", all(windows, feature = "native-browser"))))]
#[derive(Debug, PartialEq)]
pub enum Event {}

/// The queue of events, and the wake that tells the window to read it.
pub struct Events {
    queue: Mutex<VecDeque<Event>>,
    /// Only a system's web view puts events in the queue and wakes the window (`push`), and none is made but on the Mac and on Windows with the layers (`create`).
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
    wake: UnboundedSender<()>,
}

impl Events {
    pub fn new(wake: UnboundedSender<()>) -> Arc<Events> {
        #[cfg(not(any(target_os = "macos", all(windows, feature = "native-browser"))))]
        let _ = wake;
        Arc::new(Events {
            queue: Mutex::new(VecDeque::new()),
            #[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
            wake,
        })
    }

    /// Puts an event in the queue and wakes the window.
    #[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
    pub fn push(&self, event: Event) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.push_back(event);
        }
        let _ = self.wake.unbounded_send(());
    }

    /// Everything that came since the last time.
    pub fn take(&self) -> Vec<Event> {
        self.queue.lock().map(|mut queue| queue.drain(..).collect()).unwrap_or_default()
    }
}

/// Where a tab is told to go.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    Url(String),
    Back,
    Forward,
    Reload,
    Stop,
    /// The page again from the server, with nothing of it taken from the cache.
    HardReload,
}

/// Who has the window's keyboard, as far as the pages are concerned. A letter is typed through the window's own view (GPUI's) and reaches nothing when that view is not the first
/// responder; a chord is offered to every view of the window and needs no first responder, which is why a window that has lost its keyboard still answers Enter, the arrows and
/// its shortcuts while no letter gets in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// The window's own view, or a view that is not a page's: a letter reaches whatever the window shows.
    Window,
    /// A view of a page that is drawn: a letter reaches the page.
    Page,
    /// Nobody: the window itself has it, or a page that is hidden or taken out. A system view that has the keyboard and is hidden or taken out of the window leaves it with the
    /// window itself, and a letter typed then is heard by nothing.
    Nobody,
}

/// What the window's own input took of the mouse, as it tells a host that writes lines of its own (`Host::took`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    /// A button went down.
    Press,
    /// A button came up.
    Lift,
    /// The pointer moved.
    Move,
}

/// What the window believes of the pick and of the page, which its host is told when it changes (`Host::believes`) and which the lines of the window's log say beside what the system says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Believed {
    /// The picker is on.
    pub picking: bool,
    /// The page's script was told to pick: the picker is on and a page is drawn to pick from.
    pub script: bool,
    /// The page is drawn.
    pub drawn: bool,
    /// The pane has the focus.
    pub focused: bool,
    /// The window counts itself in front: the count that the pill of the corner asks, so that a window that counts itself away brings no pill, whatever the system says.
    pub in_front: bool,
}

impl Believed {
    /// The belief in plain words, as the lines of the window's log say it.
    pub fn words(self) -> String {
        let yes = |on: bool| if on { "yes" } else { "no" };
        format!(
            "pick {} and the page's script {}, page drawn {}, pane focused {}, the window counts itself in front {}",
            yes(self.picking),
            yes(self.script),
            yes(self.drawn),
            yes(self.focused),
            yes(self.in_front)
        )
    }
}

/// The line of the window's log for a moment of the pick, `on` or `off`, that says `said`. The words of the window's log are written here and not in the window's own files, which a person reads.
pub fn pick_line(on: bool, said: &str) -> String {
    format!("pick {}: {said}", if on { "on" } else { "off" })
}

/// What the window says of itself at such a moment.
pub fn believes_line(believed: Believed) -> String {
    format!("the window believes {}", believed.words())
}

/// What a system's web view is asked to do. One view for each tab of the person's, all in one place on the window (the page card's rectangle), one of them shown.
pub trait Host {
    /// Puts the pages in `bounds` (the window's own points) and shows them, or hides them when there is nothing to put them in. Asked once for each frame that draws the page card
    /// (from its prepaint, which is where the window's composition learns what is under a popover and what is over it).
    fn place(&self, window: &mut Window, bounds: Option<Bounds<Pixels>>);
    /// A tab's web view is made, not shown, and begins to load `url` (nothing for a blank page).
    fn open(&self, tab: TabId, url: &str) -> Result<(), String>;
    /// This tab's page is the one shown.
    fn select(&self, tab: TabId);
    /// The tab's web view is let go of.
    fn close(&self, tab: TabId);
    fn go(&self, tab: TabId, to: Go);
    /// The page's zoom, 1.0 for what it is.
    fn zoom(&self, tab: TabId, zoom: f64);
    /// Looks for `text` in the page and marks it; an empty text takes the marks away.
    fn find(&self, tab: TabId, text: &str, backwards: bool);
    /// Runs `source` in the world of the pick (the page's own scripts do not see it).
    fn script(&self, tab: TabId, source: &str);

    /// Freeze the visible page for an explicit Area selection. Only a cropped part leaves the window.
    #[cfg(target_os = "macos")]
    fn freeze(&self, _tab: TabId) -> Option<futures::channel::oneshot::Receiver<(Vec<u8>, (u32, u32))>> { None }
    /// Opens the page's inspector. False where there is none.
    fn inspect(&self, tab: TabId) -> bool;
    /// The keyboard goes to the page (`on`), or comes back to the window's own view. Coming back is done wherever the keyboard is that is not the window's own view: a page that
    /// has it, and also the window itself, which has it when a page that held it was hidden or taken out.
    fn focus(&self, on: bool);
    /// Whether the keyboard is the page's now.
    fn has_focus(&self) -> bool;
    /// Who has the keyboard now. A host that cannot tell nobody from the window's own view says what `has_focus` says.
    fn holder(&self) -> Holder {
        if self.has_focus() { Holder::Page } else { Holder::Window }
    }
    /// Takes away what the person's browser has kept: cookies, logins, caches.
    fn clear_data(&self);
    /// What the host can say of the pages and the window for the window's log, in plain words, a line for each part: who is in front, who has the keyboard, whether a sheet or a modal loop is up, where the
    /// container stands beside the place the pane gave it, what the pointer's way into the window looks like and how many presses and lifts of each button it heard. Nothing of a page: no address, no title,
    /// no text. A host that has nothing to say says none.
    fn facts(&self) -> Vec<String> {
        Vec::new()
    }
    /// What the window believed at its last frame, in plain words (whether it picks, whether the page is drawn and has the focus): a host that writes lines of its own keeps it, so that its line puts what
    /// the window believed beside what the system said. A host that writes none does nothing.
    fn believes(&self, _words: &str) {}
    /// The window's own input took a press, a lift or a move of the mouse (told for every one, in the capture phase, by a listener that stops and changes nothing): a host that writes lines of its own
    /// counts them, so that a line puts what the system sent beside what the window took. A host that writes none does nothing.
    fn took(&self, _what: Took) {}
    /// The colour of the pane's own ground, as four bytes of sRGB, asked in every frame that draws the card: what a view shows where no page is painted over it (before the first
    /// paint, and past the edge of a page that is dragged) is this and not the system's white. A page that paints its own background covers it, and the page's own canvas is the page's.
    /// A host that cannot be told does nothing.
    fn ground(&self, _rgba: [u8; 4]) {}
    /// What this host can see of the requests that a page makes, for the record that a person may ask for (`capture`). Nothing by default: a record is offered only where it can be made.
    fn sees(&self) -> capture::Sees {
        capture::Sees::Nothing
    }
    /// Puts the record's script into this tab's page (`Some`): in the page's own world, at the start of every document that the tab loads and in the one that is there, with a handler that
    /// tells the window what the script says (`Event::Script`); or takes it away again (`None`, which also makes the handler go). Whether it was done: false where the host cannot, and the
    /// window says that a record could not begin. Asked only when the person asked for a record, for the tab in front.
    fn record(&self, _tab: TabId, _script: Option<&str>) -> bool {
        false
    }
    /// The cursor that the page in front asks for, while the pointer is over it; none where it is not (or the page is none). A page that is drawn into the window's composition is not a window of its own that the system asks
    /// for a cursor, so the window shows the page's (asked in every frame that draws the card, with the paint). Only Windows has pages of that kind.
    #[cfg(all(windows, feature = "native-browser"))]
    fn cursor(&self) -> Option<gpui_kit::CursorStyle> {
        None
    }
    /// Whether a drag from outside the window (files from a folder, a link, some text) is in the window now. The window's own drop target (GPUI Fast's) is the one that the system gives such a drag to, and a page that is
    /// drawn into the window's composition is not a window that it could give it to, so the host gives the drag that is over the page to the page itself: the page must stay where it stands for as long as the drag is in
    /// the window, or there is nothing to give it to. Only Windows has pages of that kind.
    #[cfg(all(windows, feature = "native-browser"))]
    fn dragged_in(&self) -> bool {
        false
    }
}

/// Who has the keyboard of `window`, asked of the system, for a window that has no pages to ask: a page that was taken out of the window a moment ago may have left the keyboard with
/// the window itself all the same. `Window` where nothing can be asked: in a test, in a scripted run and on a system that has no such view.
pub fn holder_of(window: &Window) -> Holder {
    #[cfg(test)]
    {
        if let Some(host) = seam::host() {
            return host.holder();
        }
    }
    system_holder_of(window)
}

/// The keyboard of `window` goes to the window's own view, if nobody has it.
pub fn give_back(window: &Window) {
    #[cfg(test)]
    {
        if let Some(host) = seam::host() {
            host.focus(false);
            return;
        }
    }
    system_give_back(window);
}

/// Whether the keyboard is asked of the system: on a Mac, in the app itself, and on Windows in the build that has the pages. A test and a scripted run have no such window to ask. A condition of the value and not
/// of the build, so that the calls to the system are written in every build of those systems and nothing in `macos` or `windows` is dead where it is not asked (the dead-code guard allows no attribute for it).
#[cfg(any(target_os = "macos", all(windows, feature = "native-browser")))]
const ASKS_THE_SYSTEM: bool = cfg!(not(any(test, feature = "offscreen")));

fn system_holder_of(window: &Window) -> Holder {
    #[cfg(target_os = "macos")]
    {
        if ASKS_THE_SYSTEM {
            return macos::holder_of(window);
        }
    }
    #[cfg(all(windows, feature = "native-browser"))]
    {
        if ASKS_THE_SYSTEM {
            return windows::holder_of(window);
        }
    }
    let _ = window;
    Holder::Window
}

fn system_give_back(window: &Window) {
    #[cfg(target_os = "macos")]
    {
        if ASKS_THE_SYSTEM {
            macos::give_back(window);
        }
    }
    #[cfg(all(windows, feature = "native-browser"))]
    {
        if ASKS_THE_SYSTEM {
            windows::give_back(window);
        }
    }
    let _ = window;
}

/// What the system says of the keyboard of the app's window, for the door's `focus json` (`railstatus`): a window whose letters reach nothing can then say why. The first
/// responder is what a letter needs: `GPUIView` is where it is typed, and the class of the window itself means nobody has the keyboard. On Windows (`windows::door`) the first responder is the class of the window that
/// has the keyboard (the window's own class is where a letter is heard, and `none` is nobody), and `in_page` is what the page's controller says of the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyFacts {
    /// Whether the app is the one in front. An app that is not gets no key at all.
    pub app_active: bool,
    /// Whether one of the app's windows is the key window.
    pub key_window: bool,
    /// The class of the window that was asked: the key window, else the main one, else the first of the app's own.
    pub window: String,
    /// The class of that window's first responder, `none` when it has none.
    pub first_responder: String,
    /// Whether the first responder is a view of a page of the Browser.
    pub in_page: bool,
    /// Whether the first responder holds marked text, a character that is still being composed. Nothing for GPUI's own view: it answers through the window's update, which is in
    /// progress while the door answers, and it would say no whatever the truth is.
    pub marked_text: Option<bool>,
}

/// What the system says of the keyboard of the app's window. None in a test, in a scripted run and where there is no such window.
pub fn keyboard_facts() -> Option<KeyFacts> {
    #[cfg(target_os = "macos")]
    {
        if ASKS_THE_SYSTEM {
            return macos::keyboard_facts();
        }
    }
    #[cfg(all(windows, feature = "native-browser"))]
    {
        if ASKS_THE_SYSTEM {
            return windows::keyboard_facts();
        }
    }
    None
}

/// What this system can do for a native page, asked before anything is made.
pub fn caps() -> Caps {
    #[cfg(target_os = "macos")]
    {
        macos::caps()
    }
    #[cfg(all(windows, feature = "native-browser"))]
    {
        windows::caps()
    }
    #[cfg(not(any(target_os = "macos", all(windows, feature = "native-browser"))))]
    {
        Caps::default()
    }
}

/// The host of the person's pages in this window, or why there is none (the window then keeps the pages as pictures).
pub fn create(window: &Window, events: Arc<Events>, root: &Path) -> Result<Box<dyn Host>, String> {
    #[cfg(target_os = "macos")]
    {
        macos::Page::new(window, events, root).map(|page| Box::new(page) as Box<dyn Host>)
    }
    #[cfg(all(windows, feature = "native-browser"))]
    {
        windows::Page::new(window, &events, root).map(|page| Box::new(page) as Box<dyn Host>)
    }
    #[cfg(not(any(target_os = "macos", all(windows, feature = "native-browser"))))]
    {
        let _ = (window, events, root);
        Err("a native page is not made on this system yet".to_string())
    }
}

/// What a window test puts in the place of the system's answer about the keyboard of a window that has no pages: a host of its own, that the keyboard is asked of.
#[cfg(test)]
pub(crate) mod seam {
    use super::Host;
    use std::cell::RefCell;
    use std::rc::Rc;

    thread_local! {
        // A window is one thread, so one host for each test (a `static` of handles would be read by the test that runs next).
        static HOST: RefCell<Option<Rc<dyn Host>>> = const { RefCell::new(None) };
    }

    pub(crate) fn host() -> Option<Rc<dyn Host>> {
        HOST.with(|host| host.borrow().clone())
    }

    /// Lets go of the host when the test is over.
    pub(crate) struct Standing;

    impl Drop for Standing {
        fn drop(&mut self) {
            HOST.with(|host| *host.borrow_mut() = None);
        }
    }

    pub(crate) fn install(host: Rc<dyn Host>) -> Standing {
        HOST.with(|slot| *slot.borrow_mut() = Some(host));
        Standing
    }
}
