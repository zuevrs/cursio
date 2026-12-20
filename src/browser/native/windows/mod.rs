//! The person's pages on Windows: the system's own web view (WebView2) in the pane, standing in the layer that the window's own composition gives (GPUI Fast, DirectComposition). It does what `Host`
//! says, as `macos.rs` does, against the same rules (`model`), and this file only delegates: each part of the work is in the file that is named for it. `layer` is the container that the pages
//! stand in and `place` is where they stand in it; `runtime` is the web view's runtime that the pages need; `wire` is the one door of every handler that the system calls back (what a handler may do:
//! put an event in the window's queue); `state` is what the pages keep (so far the person's store: one folder and one set of options); `tabs` is the tabs and what a tab is while its page is made, and `web` is the
//! system's own web view of a tab and the calls that make it; `keys` is who has the keyboard and how it goes between the window and the page in front, and `chords` is which keys the window keeps from the page while the page
//! has it (the browser's own keys and the window's chords: the web view shows each key to the host first, `web` follows them); `mouse` is
//! what the person's hand does (the buttons, the wheel and the pointer) and how it is sent to the page in front, since a page gets none of it by itself, and `cursor` is the table that turns the cursor that a page
//! asks for into one that the window can draw; `text` is what typing needs of the host (the keys that are an input method's, and where the page stands in its window, which the input method's windows are put by),
//! and `drops` is what is dragged into a page (the window's own drop target takes every drag that comes over the window, so a drop target of ours stands in front of it and gives the page the drags that are over it); `nav` is where a page is taken (the calls that take it, and the rule of where it may go) and `watch` is what a page tells while it is used (the handlers of its
//! events), and `read` is what the window is told of the page itself (its address, its title, whether it loads and which way it can go, and why it did not load), told when it differs from what the window was told; `find` is what the page decides of a search in it (a new search or the next match, what ends one, and whether anything was found, which the window is told); `door` is what the window's door tells of the keyboard (who has it, as the system says, and what the pages' controllers say); and `pick` is what runs in a page's world of its own (the script that picks an element for the agent) and how what that says comes back; `record` is what a person's request for the record of a failed attempt puts in the
//! page (the script that the shared capture makes, in the page's own world, and the handler that hears it) and takes out again.
//!
//! What is made so far is the layer and the placing of the pages in it: the page of the tab in front is hung on its surface, put in the pane's card and fitted to it at the window's scale, and
//! every other page is hidden and its surface left empty; a page is hung again when the window's composition has rebuilt its surface after the graphics device was lost. A tab's page is made, hidden, some
//! time after the tab is opened, and loads the address or a blank page; the tab waits for it and what is asked of the tab meanwhile waits too (`tabs`). Each page stands on a surface of its own, given to it when
//! the window next places the pages (the surface of a tab that is let go of is used again). The keyboard is the page in front's where the pane wants it there and the window's everywhere else, and it is never
//! left with nobody: a page gives it back before it is hidden, and the pane asks who has it in every frame (`keys`). The mouse of the window's surfaces goes to the page in front, which the window tells where its card
//! stands in every frame it places the pages (`mouse`), and a press on it tells the window that the page has the keyboard (`Event::Pressed`). The cursor over the page is the page's, as far as the window
//! can draw it (`Host::cursor`, asked by the pane's paint; `Event::Cursor` has the window draw again when it changes). A page stands in its window where the card is, and is told when the window moves on the
//! screen, so that the input method's windows and the page's menus stand where the person is typing and pointing (`text`). A drag of files, a link or some text that comes into the window from another program and
//! is over the page is given to the page, and the page stays where it stands while such a drag is in the window (`Host::dragged_in`, asked by the pane). A page is taken where a person asks and only where the
//! web is, and what it tells of a window, a download, its address, title, loading and history, a page that did not load and a process that ended is heard (`nav`, `watch`, `read`): the pages of a browser process that ended are made again, each at the address
//! where it was, by the tabs when the window next places them. A page is zoomed in the window's steps and has its inspector (`web`), and a word that the window looks for in it is found by the runtime, which says whether it was (`find`). It is chosen by nothing
//! yet: `caps()` looks for the web view's runtime (`runtime`: it is a system with none that keeps the pictures for good) and, where the runtime is there, still says that the system cannot keep a
//! person's logins between runs (`SHOWN`), so `resolve` gives the pictures, as it does where no web view is made at all.
//!
//! A screen reader finds a page through the runtime, not through the window's own tree: while a page is shown the runtime keeps a window of its own over the page's rectangle (it stands where `SetBounds` puts the card),
//! and the whole page (the document, its headings, links, buttons and fields) is that window's tree for UI Automation, which a client finds from the desktop, beside the program's window and not under it, and finds empty while
//! the page is hidden. The provider that the composition controller gives (`ICoreWebView2CompositionController2::AutomationProvider`) is a fragment root with no children and no embedded roots in this hosting, so it is not
//! hung on the window's tree, where it would stand holding nothing; that is what a client outside the program found of the runtime 158.0.4370.33 in a window of its own. The window's own tree names the card that the page stands
//! in (`Web page: ` and the title: `native_pane.rs`). What Narrator says of the page has not been heard.

mod chords;
mod cursor;
mod door;
mod drops;
mod find;
mod keys;
mod layer;
mod mouse;
mod nav;
mod pick;
mod place;
mod read;
mod record;
mod runtime;
mod state;
#[cfg(test)]
mod stand_in;
mod tabs;
mod text;
mod watch;
mod web;
mod wire;

use super::model::{Caps, TabId};
use super::{Event, Events, Go, Holder, Host, KeyFacts, capture};
use gpui_kit::{Bounds, CursorStyle, Pixels, Window};
use keys::Keys;
use mouse::Mouse;
use tabs::{Ask, Hold, Tabs};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

/// Whether the pages are let in at all. They are made behind this line, and nobody is shown one until a person has looked at the page in a real window; the flip is its own small change, made after that look, and
/// this line is all it changes.
const SHOWN: bool = false;

/// What this system can do for a native page: it has the layer of the window's composition to stand in (`layer`), and the web view's runtime to keep the person's logins in its folder (`runtime`, which
/// is read once), and the pages are let in (`SHOWN`).
pub fn caps() -> Caps {
    caps_of(layer::composition(), runtime::found().is_some(), SHOWN)
}

/// `caps` from what it is made of. A system with no runtime keeps no logins, so it is given the pictures, and the pages are never made there.
fn caps_of(composition: bool, runtime: bool, shown: bool) -> Caps {
    Caps { composition, persistent_store: runtime && shown }
}

/// The pages of a window on Windows: the tabs, whose pages are made in the runtime and each stands on a surface of the window's composition that the tabs give it.
pub struct Page {
    /// Where the window is told what the pages say that has no tab of its own (that a surface could not be made, what happened to the clearing of what they kept).
    events: Arc<Events>,
    /// What the window's composition forwards of the mouse to the surfaces: it goes to the page in front, which is told in every frame that places the pages (`Host::place`).
    mouse: Rc<Mouse>,
    /// The tabs, and what they ask the system for: the runtime is asked for with the page, so that it is there by the time that a tab is opened (the system gives it inside that call or some time after, and a tab
    /// that is opened before waits for it). A tab is opened where there is no window, and a surface can only be made with one (the window's composition is borrowed from it), so the first tab's surface is made
    /// ahead, with the page, and the others are made when the window places the pages.
    tabs: Tabs,
    /// The window's own handle (`HWND`), as the number that it is: where it stands on the screen is asked of it in every frame that places the pages (`text::window_corner`).
    window: isize,
    /// The drop target that stands in front of the window's own, so that a drag from outside that comes over the page is given to the page (`drops`); none where the window has no target of its own to stand in front of.
    hook: Option<drops::Hook>,
}

impl Page {
    /// A host in `window`, whose pages keep what they hold in a folder of `root` (the person's own folder of the browser) and tell the window what happens to them in `events`. Takes the window into
    /// composition, makes the layer and asks the system for the environment that the pages are made in; any of the three can fail, and the window then keeps its pictures.
    pub fn new(window: &Window, events: &Arc<Events>, root: &Path) -> Result<Page, String> {
        if !caps().persistent_store {
            return Err("this system cannot keep the person's logins between runs here yet".to_string());
        }
        let handle = hwnd_of(window)?;
        // The layer comes first among the things that are made: a window that cannot make one leaves nothing of the person's behind. Its surfaces are given the mouse.
        let mouse = Mouse::new(events.clone());
        let (spare, _visual) = layer::Surface::new(window, &mouse)?;
        // The person's store and the options of the environment on it are `state`'s: one folder and one set of options for every window.
        let store = state::store(root);
        let runtime = runtime::start(&state::environment(&store), events)?;
        // The environment is made again, if the runtime's browser process ends, in the same way as the first: the same folder and the same options.
        let remake = {
            let events = events.clone();
            Box::new(move || runtime::start(&state::environment(&store), &events))
        };
        let tabs = Tabs::new(Rc::new(web::Live::new(runtime, handle, events.clone(), remake)), Rc::new(keys::Owner(handle)), vec![Rc::new(spare) as Rc<dyn Hold>]);
        // A window with no drop target of its own is a window that takes no drags, and its page is made all the same: it takes no drops.
        let hook = match drops::Hook::install(handle, &mouse) {
            Ok(hook) => Some(hook),
            Err(why) => {
                log::warn!("the page takes no drops: {why}");
                None
            }
        };
        Ok(Page { events: events.clone(), mouse, tabs, window: handle, hook })
    }
}

/// What the system says of the keyboard of the program's window, for the door's `focus json` (`door`). It is asked on the window's main thread, where the door answers: the focus window that the system names is
/// the calling thread's own.
pub fn keyboard_facts() -> Option<KeyFacts> {
    Some(door::now())
}

/// The window's own handle (`HWND`) as the number that it is: the pages are made for it. A window that cannot say has no page.
fn hwnd_of(window: &Window) -> Result<isize, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => Ok(handle.hwnd.get()),
        _ => Err("the window has no handle that the web view can be made for".to_string()),
    }
}

/// Who has the keyboard of `window`, asked of the system, for a window that has no pages to ask (`browser::native::holder_of`). `Window` while the pages are not let in (`SHOWN`): no page was made, so nothing is
/// asked and nothing is given back.
pub fn holder_of(window: &Window) -> Holder {
    match hwnd_of(window) {
        Ok(handle) if SHOWN => keys::holder_in(&keys::Win32, handle),
        _ => Holder::Window,
    }
}

/// The keyboard of `window` goes to the window itself, if a page's window or nobody has it, and the window is the one that the person types into (`browser::native::give_back`). Nothing while the pages are not let in.
pub fn give_back(window: &Window) {
    if let Ok(handle) = hwnd_of(window)
        && SHOWN
    {
        keys::Owner(handle).give_back();
    }
}

impl Drop for Page {
    /// A page that is let go of leaves nothing of the person's in the window: every page is hidden and closed, and every surface is emptied. The tabs go before the runtime that made their pages does. The mouse lets go
    /// of its page first, so that what it is told of leaving is told to a page that is still there; the window's own drop target is given back before that, so that no drag is given to a page that is closing.
    fn drop(&mut self) {
        self.hook = None;
        self.mouse.aim(None);
        self.tabs.close_all();
    }
}

impl Host for Page {
    /// The pages are placed in the card, in every frame that draws it: a page that is made and has no surface is given one here, because the window is at hand (a surface can only be made with it), and the pages of a
    /// browser process that ended are made again here (`Tabs::mend`). A surface that cannot be made, and a browser process that cannot be made again, are the end of the web view (`Event::Down`, told once): the pages that
    /// have none could never be shown. What the mend found lost is told to the window as well (`Tabs::news`). Where the page in front stands now is where the mouse is forwarded to: it is told after the pages are
    /// placed, in every frame, so that it follows a card that moves, a page that is shown or hidden and a tab that comes to the front. Where the window stands on the screen is read first, in every frame, so that the
    /// pages that stand are told when it is not where they were told (`text`).
    fn place(&self, window: &mut Window, bounds: Option<Bounds<Pixels>>) {
        let scale = window.scale_factor();
        self.tabs.window_at(text::window_corner(self.window));
        let told = self.tabs.place(scale, bounds, &mut || layer::Surface::new(window, &self.mouse).map(|(surface, _visual)| Rc::new(surface) as Rc<dyn Hold>));
        for event in self.tabs.news() {
            self.events.push(event);
        }
        self.mouse.aim(self.tabs.front());
        self.mouse.window_hovered(window.is_window_hovered());
        if let Err(why) = told {
            self.events.push(Event::Down { why });
        }
    }

    fn open(&self, tab: TabId, url: &str) -> Result<(), String> {
        self.tabs.open(tab, url)
    }

    fn select(&self, tab: TabId) {
        self.tabs.select(tab);
    }

    /// A tab is let go of (`Tabs::close`); the window hears, where a clearing that its page was running will not end. The mouse lets go of the page first where it is the one in front.
    fn close(&self, tab: TabId) {
        if self.tabs.is_front(tab) {
            self.mouse.aim(None);
        }
        if let Some(event) = self.tabs.close(tab) {
            self.events.push(event);
        }
    }

    fn go(&self, tab: TabId, to: Go) {
        self.tabs.ask(tab, Ask::Go(to));
    }

    fn zoom(&self, tab: TabId, zoom: f64) {
        self.tabs.ask(tab, Ask::Zoom(zoom));
    }

    fn find(&self, tab: TabId, text: &str, backwards: bool) {
        self.tabs.ask(tab, Ask::Find { text: text.to_string(), backwards });
    }

    fn script(&self, tab: TabId, source: &str) {
        self.tabs.ask(tab, Ask::Script(source.to_string()));
    }

    /// The inspector of the tab's page is opened, in a window that the runtime makes; false where the tab has no page yet or the runtime refuses (the window says so).
    fn inspect(&self, tab: TabId) -> bool {
        self.tabs.inspect(tab)
    }

    /// The keyboard goes into the page in front, or comes back to the window (`Tabs::focus`).
    fn focus(&self, on: bool) {
        self.tabs.focus(on);
    }

    fn has_focus(&self) -> bool {
        self.tabs.holder() == Holder::Page
    }

    /// Who has the keyboard, asked of the system: nobody is told apart from the window (a window of a page that is hidden, or no window at all, while the window is the active one).
    fn holder(&self) -> Holder {
        self.tabs.holder()
    }

    /// The cursor that the page in front asks for while the pointer is over it, as far as the window can draw it; none elsewhere (`Mouse::cursor`).
    fn cursor(&self) -> Option<CursorStyle> {
        self.mouse.cursor()
    }

    /// Whether a drag from outside the window is in it now (`drops::Hook::is_in`).
    fn dragged_in(&self) -> bool {
        self.hook.as_ref().is_some_and(drops::Hook::is_in)
    }

    /// What the pages kept is cleared (`Tabs::clear_data`): the window hears how it ended, from the system's handler, or at once where the call is not made (no page yet, or the system refused it), or from `close`
    /// where the tab whose page was clearing is let go of and no other page can go on with it.
    fn clear_data(&self) {
        if let Err(why) = self.tabs.clear_data() {
            self.events.push(Event::NotCleared { why });
        }
    }

    /// The pages can show the window what they request: the record's script is put in the page of a tab, in the page's own world (`record`).
    fn sees(&self) -> capture::Sees {
        capture::Sees::Scripts
    }

    /// The record's script is put in the tab's page, or taken out of it (`Tabs::record`): false where the tab's page is not made (nothing is kept for it to do later) or the web view refuses.
    fn record(&self, tab: TabId, script: Option<&str>) -> bool {
        self.tabs.record(tab, script)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::native::model::resolve;
    use crate::config::BrowserView;

    #[test]
    fn the_layer_is_there_where_the_setting_leaves_it_and_the_page_stays_the_pictures() {
        if std::env::var_os("GPUI_DISABLE_DIRECT_COMPOSITION").is_none() {
            assert!(caps().composition, "a build with the layers in the window says it can");
        }
        assert!(!caps().persistent_store, "nothing keeps a person's logins on this system yet");
        assert_eq!(resolve(None, caps()), BrowserView::Mirror, "the default view is the system's own, and it is not given where the store is not there");
        assert_eq!(resolve(Some(BrowserView::Native), caps()), BrowserView::Mirror);
    }

    #[test]
    fn the_door_is_told_of_no_window_to_ask_in_a_test_and_the_system_says_that_a_program_with_no_window_has_none_of_the_keyboard() {
        // The gate: a test is no window that the system can be asked about, whatever the desktop has in front.
        assert_eq!(crate::browser::native::keyboard_facts(), None, "a test has no window of its own: `focus json` says that there is none to ask");
        // The Windows answer itself, asked of a program that has no window: nothing of it is in front and nothing of it has the keyboard.
        let facts = keyboard_facts().expect("the system is asked");
        assert!(!facts.app_active && !facts.key_window && !facts.in_page, "{facts:?}");
        assert_eq!((facts.window.as_str(), facts.first_responder.as_str()), ("none", "none"));
    }

    #[test]
    fn a_system_with_no_runtime_gets_the_pictures_and_one_with_it_gets_the_page_only_when_the_pages_are_let_in() {
        let none = caps_of(true, false, true);
        assert!(!none.persistent_store, "no runtime, no store");
        assert_eq!(resolve(None, none), BrowserView::Mirror);
        assert_eq!(resolve(Some(BrowserView::Native), none), BrowserView::Mirror, "also where the person asked for the page");
        let there = caps_of(true, true, true);
        assert!(there.persistent_store);
        assert_eq!(resolve(None, there), BrowserView::Native);
        assert_eq!(resolve(Some(BrowserView::Mirror), there), BrowserView::Mirror, "what a person chose stays");
        assert!(!caps_of(true, true, false).persistent_store, "a system that has everything is not given the pages before they are let in");
        assert_eq!(resolve(None, caps_of(false, true, true)), BrowserView::Mirror, "and a window with no layer has no page either");
    }
}
