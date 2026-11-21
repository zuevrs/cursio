//! The tabs of the page: one web view for each, and what a tab is while its web view is made (row 10 of the plan for the Windows page).
//!
//! A TAB'S PAGE IS MADE LATER. `Host::open` is synchronous and has no window, and the system makes a page asynchronously: it takes the request and calls a handler back with the page, from the message loop of
//! the thread that asked (measured with a real runtime: the page of a tab came 1192 ms after the call returned, and no browser process exists before one is asked for). So a tab is a small state machine
//! (`Tab`): `Creating` from `open` until its page comes, `Ready` when it has, `Failed` when the system could not make it, and `Closed` when it was let go of. What is asked of a tab that is `Creating` waits in its
//! queue (`Queue`) and is done as the page comes: the page is hidden first (a page that is made for a tab that is not in front must not be seen), then it loads what the tab was opened with, then the rest is
//! done in the order it was asked. A page that comes for a tab that was closed meanwhile is closed at once. A page that could not be made is the end of the web view (`Event::Down`: the window keeps its pictures
//! from then on), because the window answers a tab that is gone by opening a blank one, and that would be asked for again for ever.
//!
//! WHAT A QUEUE KEEPS is what is of use to a page that has no history and no document yet: the address that was asked for last (it is what the page loads when it is made: of two addresses asked for before the
//! first was loaded, the second is the one that the person meant), the zoom asked for last, the search asked for last (a search for nothing takes marks away, and a new page has none) and every script, in order.
//! Back, forward, reload and stop are no use to a page that has loaded nothing, and are dropped. Which tab is in front is not in a queue: it is the placing's own (`Placing::select`).
//!
//! A PAGE STANDS ON A SURFACE OF ITS OWN (row 11 of the plan, plan A: one surface for each tab). A page that is made is given a surface of the window's composition when the window next asks for the pages to be
//! placed (`Tabs::place`: the window is there then, and a surface can only be made with it), and joins the placing (`place`), which shows the page of the tab in front and hides the others. A surface cannot be taken
//! out of the window's composition, so the surface that a closed tab leaves is used again by the next page before another is made. A tab that is let go of is released in this order: its page is hidden (the keyboard
//! is given back to the window first, if the page is shown: `Stood::show`), its surface is emptied, its page is closed, and its surface is kept for the next tab.
//!
//! THE KEYBOARD (row 21 of the plan; the rule and what the system keeps are in `keys`). The pane asks `Tabs::holder` every frame and `Tabs::focus` when who has the keyboard is not who it wants to have it: the page
//! in front takes it when it is shown, and the window has it back in every other case, so that it is never left with nobody.

use super::super::model::{TabId, allowed_page};
use super::super::{Event, Go, Holder};
use super::keys::Keys;
use super::layer;
use super::mouse::{Card, Drag, Message, Pointed};
use super::place::{Leaf, Placing};
use super::state::{Clearing, Done};
use gpui_kit::{Bounds, Pixels, PlatformSurfaceAttachment};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::IUnknown;

/// What a tab's page loads when it is made.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Load {
    /// A page of no address, of the colour of the system's own, so that a new tab is not a white block in a dark window.
    Blank,
    /// An address that a page may go to.
    Url(String),
}

impl Load {
    /// What a tab that is opened at `url` loads: the address, where it is one that a page may go to (`allowed_page`), and the blank page for none, and for one that it may not go to.
    pub(super) fn of(url: &str) -> Load {
        let url = url.trim();
        if allowed_page(url) { Load::Url(url.to_string()) } else { Load::Blank }
    }
}

/// What a tab is asked to do besides being opened and being selected.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Ask {
    /// Go somewhere.
    Go(Go),
    /// The page's zoom, 1.0 for what it is.
    Zoom(f64),
    /// Look for `text` in the page and mark it; an empty text takes the marks away.
    Find { text: String, backwards: bool },
    /// Run `source` in the world of the pick.
    Script(String),
}

/// What waits for a page that is not made yet: what it loads when it is made (`Load`), and the asks that come after, in order (see the top of the file for what is kept).
#[derive(Debug, PartialEq)]
struct Queue {
    load: Load,
    asks: Vec<Ask>,
}

impl Queue {
    /// Something is asked of the page that is not there.
    fn push(&mut self, ask: Ask) {
        match &ask {
            // An address that a page may not go to is not gone to, whenever it is asked for: the page stays as it is, which is the address before it.
            Ask::Go(Go::Url(url)) => {
                if allowed_page(url) {
                    self.load = Load::Url(url.trim().to_string());
                }
            }
            Ask::Go(_) => {}
            Ask::Zoom(_) => {
                self.asks.retain(|asked| !matches!(asked, Ask::Zoom(_)));
                self.asks.push(ask);
            }
            Ask::Find { text, .. } => {
                let marks_away = text.is_empty();
                self.asks.retain(|asked| !matches!(asked, Ask::Find { .. }));
                if !marks_away {
                    self.asks.push(ask);
                }
            }
            Ask::Script(_) => self.asks.push(ask),
        }
    }
}

/// A tab's page, once it is made: what the tab asks of it. The system's own is `web::Web`; a test's is a stand-in that writes what it is asked. A call that the page refuses comes back as its words, which the tab
/// writes to the log before it goes on. The mouse is what a page is sent besides (`Pointed`).
pub(super) trait Made: Pointed {
    /// The page stands at `left`, `top` of the window's client area (the card's corner, in device pixels) and is `width` by `height` of them, drawn at `scale` (1.25 on a screen of 125 percent).
    fn fit(&self, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Result<(), String>;
    /// The window has moved on the screen: the page does not read the window's place again, and is told it.
    fn moved(&self) -> Result<(), String>;
    /// The page is shown, or hidden.
    fn show(&self, shown: bool) -> Result<(), String>;
    /// The page is hung on `visual`, which is its surface's own: what it draws is drawn there.
    fn root(&self, visual: &IUnknown) -> Result<(), String>;
    /// The keyboard goes into the page: a window of its own has it, and the keys of the person are the page's.
    fn focus(&self) -> Result<(), String>;
    /// The page loads this.
    fn load(&self, load: &Load) -> Result<(), String>;
    /// The page does what it is asked (`Ask`).
    fn ask(&self, ask: &Ask) -> Result<(), String>;
    /// What the pages kept (the store is the profile that all of them share) is cleared; `done` is called when that has ended, and never when this call is refused.
    fn clear_data(&self, done: Done) -> Result<(), String>;
    /// The page is let go of: its web view ends and the system's objects of it are let go of.
    fn close(&self);
}

/// What the tabs get from the system when they ask for a page: it comes (or does not) to what is given here, inside the call or later from the message loop of the thread, and what the answer is says is what
/// the window is told.
pub(super) type Then = Box<dyn FnOnce(Result<Rc<dyn Made>, String>) -> Option<Event>>;

/// The surface of the window's composition that a page stands on: the layer's own (`layer::Surface`), or a test's.
pub(super) trait Hold {
    /// The surface, or None when the window no longer has it.
    fn attachment(&self) -> Option<&dyn PlatformSurfaceAttachment>;
}

impl Hold for layer::Surface {
    fn attachment(&self) -> Option<&dyn PlatformSurfaceAttachment> {
        layer::Surface::attachment(self)
    }
}

/// A tab's page on its surface, as the placing sees it (`Leaf`). The keyboard rule is here: a page that is shown may hold the keyboard (a click or a key moved it into a window of the page's), and a page that is hidden
/// while it holds it leaves the window with no keyboard at all (the Mac's fault of 2026-11-18), so a page that is shown gives the keyboard back before it is hidden. A page that is not shown holds nothing and
/// is never asked: a page of the background that is hidden again, or let go of, must not take the keyboard from the page in front.
struct Stood {
    surface: Rc<dyn Hold>,
    page: Rc<dyn Made>,
    keys: Rc<dyn Keys>,
    /// Whether the page was last shown.
    shown: Cell<bool>,
}

impl Leaf for Stood {
    fn surface(&self) -> Option<&dyn PlatformSurfaceAttachment> {
        self.surface.attachment()
    }

    fn fit(&self, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Result<(), String> {
        self.page.fit(left, top, width, height, scale)
    }

    fn moved(&self) -> Result<(), String> {
        self.page.moved()
    }

    fn show(&self, shown: bool) -> Result<(), String> {
        if self.shown.replace(shown) && !shown {
            self.keys.give_back();
        }
        self.page.show(shown)
    }

    fn root(&self, visual: &IUnknown) -> Result<(), String> {
        self.page.root(visual)
    }

    fn focus(&self) -> Result<(), String> {
        self.page.focus()
    }
}

impl Pointed for Stood {
    fn mouse(&self, message: Message) -> Result<(), String> {
        self.page.mouse(message)
    }

    fn cursor(&self) -> u32 {
        self.page.cursor()
    }

    fn drag(&self, step: Drag<'_>) -> Result<u32, String> {
        self.page.drag(step)
    }
}

/// What the tabs ask of the system: a page for the tab `tab` (which the page labels what it tells with). The request is taken (the answer is `then`'s, and a request that is refused is answered to it as a failure,
/// so that a tab has one way of knowing).
pub(super) trait System {
    fn make(&self, tab: TabId, then: Then);
}

/// Where a tab is in its life.
enum State {
    /// Opened, and the page is not there: nothing of the system's is held, and what is asked waits.
    Creating(Queue),
    /// The page is made.
    Ready(Rc<dyn Made>),
    /// The system could not make the page.
    Failed,
    /// The tab was let go of.
    Closed,
}

/// One tab of the person's pages.
pub(super) struct Tab {
    id: TabId,
    state: RefCell<State>,
}

impl Tab {
    /// A tab that is `Creating`, and loads `load` when its page comes.
    pub(super) fn new(id: TabId, load: Load) -> Rc<Tab> {
        Rc::new(Tab { id, state: RefCell::new(State::Creating(Queue { load, asks: Vec::new() })) })
    }

    /// Whether the page is made, and the tab is not let go of.
    #[cfg(test)]
    pub(super) fn is_ready(&self) -> bool {
        matches!(&*self.state.borrow(), State::Ready(_))
    }

    /// The page, where it is made. The state is not borrowed while the page is asked anything: a page that answers by calling into the tab must not find it locked.
    fn page(&self) -> Option<Rc<dyn Made>> {
        match &*self.state.borrow() {
            State::Ready(page) => Some(page.clone()),
            _ => None,
        }
    }

    /// Writes down a call that the page refused. Nothing else is done: a page that cannot be asked one thing is asked the next.
    fn note(&self, what: &str, result: Result<(), String>) {
        if let Err(why) = result {
            log::warn!("the page of tab {} could not be {what}: {why}", self.id);
        }
    }

    /// Something is asked of the tab: done at once where the page is made, kept where it is being made, and nothing where the tab is gone.
    pub(super) fn ask(&self, ask: Ask) {
        if let State::Creating(queue) = &mut *self.state.borrow_mut() {
            queue.push(ask);
            return;
        }
        if let Some(page) = self.page() {
            self.note("asked", page.ask(&ask));
        }
    }

    /// The system answered the request for the tab's page. What the window is to hear of it: that the page is made (it lays the pages out again), or that the web view cannot go on; nothing for a tab that was
    /// let go of.
    pub(super) fn made(&self, outcome: Result<Rc<dyn Made>, String>) -> Option<Event> {
        let before = std::mem::replace(&mut *self.state.borrow_mut(), State::Closed);
        match (before, outcome) {
            (State::Creating(queue), Ok(page)) => {
                // Hidden first: the page is not in front until the placing shows it, and a page that loads must not be seen before.
                self.note("hidden", page.show(false));
                self.note("loaded", page.load(&queue.load));
                for ask in &queue.asks {
                    self.note("asked", page.ask(ask));
                }
                *self.state.borrow_mut() = State::Ready(page);
                Some(Event::Made { tab: self.id })
            }
            (State::Creating(_), Err(why)) => {
                *self.state.borrow_mut() = State::Failed;
                Some(Event::Down { why: format!("the page of tab {} was not made: {why}", self.id) })
            }
            (State::Closed, Ok(page)) => {
                page.close();
                None
            }
            (State::Closed, Err(why)) => {
                log::info!("the page of tab {}, which was let go of, was not made: {why}", self.id);
                None
            }
            // An answer that comes twice (the system does not do it) changes nothing, and a page that comes a second time is let go of.
            (kept @ (State::Ready(_) | State::Failed), outcome) => {
                *self.state.borrow_mut() = kept;
                if let Ok(page) = outcome {
                    page.close();
                }
                None
            }
        }
    }

    /// The tab is let go of: its page is closed, and one that is not made yet is closed when it comes (`made`).
    pub(super) fn close(&self) {
        let before = std::mem::replace(&mut *self.state.borrow_mut(), State::Closed);
        if let State::Ready(page) = before {
            page.close();
        }
    }
}

/// A tab that is open.
struct Entry {
    id: TabId,
    tab: Rc<Tab>,
    /// The surface that its page stands on, once the page is made and has joined the placing.
    surface: Option<Rc<dyn Hold>>,
}

/// The tabs of a window: the open ones, the system that makes their pages, and the placing that shows the page of the tab in front.
pub(super) struct Tabs {
    system: Rc<dyn System>,
    keys: Rc<dyn Keys>,
    placing: Rc<Placing>,
    list: RefCell<Vec<Entry>>,
    /// The surfaces that no page stands on: those made ahead and those that closed tabs left, all of them empty.
    spare: RefCell<Vec<Rc<dyn Hold>>>,
    /// Set when a surface could not be made: no more are tried for, and the window has been told once.
    given_up: Cell<bool>,
    /// Where the clearing of what the pages kept is.
    clearing: Clearing,
    /// The tab whose page the clearing that runs was asked through: when that tab is let go of, no end comes from its page.
    clearing_via: Cell<Option<TabId>>,
    /// What the page in front last refused when it was asked for the keyboard: written to the log once, and again only when the words are others, because the pane asks every frame.
    refused: RefCell<Option<String>>,
}

impl Tabs {
    /// No tab is open. `spare` are the surfaces that were made ahead (a tab is opened where there is no window, and a surface can only be made with one), and `keys` is where the keyboard of the window is told of:
    /// who has it, and how it is given back to the window.
    pub(super) fn new(system: Rc<dyn System>, keys: Rc<dyn Keys>, spare: Vec<Rc<dyn Hold>>) -> Tabs {
        Tabs { system, keys, placing: Placing::new(Vec::new()), list: RefCell::new(Vec::new()), spare: RefCell::new(spare), given_up: Cell::new(false), clearing: Clearing::new(), clearing_via: Cell::new(None), refused: RefCell::new(None) }
    }

    /// Who has the keyboard of the window now.
    pub(super) fn holder(&self) -> Holder {
        self.keys.holder()
    }

    /// The keyboard goes into the page in front (`on`), or comes back to the window. The pane asks it when who has the keyboard is not who it wants to have it, and the answer is the same asked again.
    /// Into the page: where the page in front is shown (a page that is not has no window that hears), the window is the one that the person types into and the page has not got the keyboard already. Where the page
    /// cannot take it (none is shown, or the web view refuses) the window has it, never nobody. Back to the window: `Keys::give_back`, which leaves it where it is if the window has it, or is not the active one.
    pub(super) fn focus(&self, on: bool) {
        if !on {
            self.keys.give_back();
            return;
        }
        if !self.keys.active() || self.keys.holder() == Holder::Page {
            return;
        }
        match self.placing.in_front().map(|leaf| leaf.focus()) {
            Some(Ok(())) => *self.refused.borrow_mut() = None,
            Some(Err(why)) => {
                self.refusal(why);
                self.keys.give_back();
            }
            None => self.keys.give_back(),
        }
    }

    /// The page in front refused the keyboard: its words are written down, unless they were the last that were.
    fn refusal(&self, why: String) {
        let mut last = self.refused.borrow_mut();
        if last.as_ref() != Some(&why) {
            log::warn!("the page in front did not take the keyboard: {why}");
            *last = Some(why);
        }
    }

    fn tab(&self, id: TabId) -> Option<Rc<Tab>> {
        self.list.borrow().iter().find(|entry| entry.id == id).map(|entry| entry.tab.clone())
    }

    /// A tab is opened at `url` (blank for none): its page is asked of the system, and comes later, or at once if the system has it ready.
    pub(super) fn open(&self, id: TabId, url: &str) -> Result<(), String> {
        if self.tab(id).is_some() {
            return Err(format!("tab {id} is open already"));
        }
        let tab = Tab::new(id, Load::of(url));
        self.list.borrow_mut().push(Entry { id, tab: tab.clone(), surface: None });
        // The entry is there before the system is asked: the answer may come inside the call.
        self.system.make(id, Box::new(move |outcome| tab.made(outcome)));
        Ok(())
    }

    /// Something is asked of a tab.
    pub(super) fn ask(&self, id: TabId, ask: Ask) {
        if let Some(tab) = self.tab(id) {
            tab.ask(ask);
        }
    }

    /// This tab's page is the one in front from the next frame on.
    pub(super) fn select(&self, id: TabId) {
        self.placing.select(id);
    }

    /// Whether this tab is the one that was selected (`select`).
    pub(super) fn is_front(&self, id: TabId) -> bool {
        self.placing.is_front(id)
    }

    /// Where the window stands on the screen now (the screen point of its client origin, none where it could not say): the next `place` tells the pages that stand where it is, if it is not where they were told (`Placing::window_at`).
    pub(super) fn window_at(&self, corner: Option<(i32, i32)>) {
        self.placing.window_at(corner);
    }

    /// The page in front, if it is shown now, and where its card stands: what the mouse is forwarded to (`Mouse::aim`, asked after the frame that placed the pages). None while no page is shown.
    pub(super) fn front(&self) -> Option<(Rc<dyn Pointed>, Card)> {
        self.placing.front_card().map(|(leaf, card)| (leaf as Rc<dyn Pointed>, card))
    }

    /// The pages are placed in the card (`bounds`, in the window's points, none for no card) at the window's `scale`: every page that is made and has no surface yet is given one first (a spare one, else the one that
    /// `make` makes, which is asked for with the window), then the placing shows the page of the tab in front and hides the others. A surface that `make` could not make is the error, the first time: the pages
    /// that have none stay hidden, and none is tried for again.
    pub(super) fn place(&self, scale: f32, bounds: Option<Bounds<Pixels>>, make: &mut dyn FnMut() -> Result<Rc<dyn Hold>, String>) -> Result<(), String> {
        let told = if self.given_up.get() { Ok(()) } else { self.stand(make) };
        self.placing.place(scale, bounds);
        told
    }

    /// Gives a surface to each page that is made and has none, and hands the page to the placing.
    fn stand(&self, make: &mut dyn FnMut() -> Result<Rc<dyn Hold>, String>) -> Result<(), String> {
        let waiting: Vec<(TabId, Rc<dyn Made>)> = self.list.borrow().iter().filter(|entry| entry.surface.is_none()).filter_map(|entry| entry.tab.page().map(|page| (entry.id, page))).collect();
        for (id, page) in waiting {
            let spare = self.spare.borrow_mut().pop();
            let surface = match spare {
                Some(surface) => surface,
                None => match make() {
                    Ok(surface) => surface,
                    Err(why) => {
                        self.given_up.set(true);
                        return Err(format!("no surface for the page of tab {id}: {why}"));
                    }
                },
            };
            if let Some(entry) = self.list.borrow_mut().iter_mut().find(|entry| entry.id == id) {
                entry.surface = Some(surface.clone());
            }
            self.placing.adopt(id, Rc::new(Stood { surface, page, keys: self.keys.clone(), shown: Cell::new(false) }));
        }
        Ok(())
    }

    /// A tab is let go of, in this order: its page is hidden (it gives the keyboard back first if it is shown) and its surface is emptied, both by the placing; its page is closed; its surface is kept for the next tab.
    /// What the window is to hear, if anything: that a clearing that this tab's page was running will not end (`clearing_after`).
    pub(super) fn close(&self, id: TabId) -> Option<Event> {
        let gone = {
            let mut list = self.list.borrow_mut();
            list.iter().position(|entry| entry.id == id).map(|at| list.remove(at))
        };
        let entry = gone?;
        self.placing.release(id);
        entry.tab.close();
        if let Some(surface) = entry.surface {
            self.spare.borrow_mut().push(surface);
        }
        self.clearing_after(id)
    }

    /// The first tab whose page is made, and its page.
    fn made_page(&self) -> Option<(TabId, Rc<dyn Made>)> {
        self.list.borrow().iter().find_map(|entry| entry.tab.page().map(|page| (entry.id, page)))
    }

    /// What the pages kept is cleared. The store is one for all the tabs and is reached through the profile of a page, so the first tab whose page is made is asked, whichever it is; where there is none the error
    /// says so (a page is made some time after its tab is opened). A clearing that runs already is the one that tells the window, and a second is no more than that one. The window hears how it ended, from the
    /// system (`Event::Cleared`, `Event::NotCleared`); an error here is the end, and nothing is left running.
    pub(super) fn clear_data(&self) -> Result<(), String> {
        let Some(done) = self.clearing.begin() else { return Ok(()) };
        let Some((id, page)) = self.made_page() else {
            self.clearing.refused();
            return Err("no page is made yet, and what the pages kept is cleared through a page".to_string());
        };
        let asked = page.clear_data(done);
        match &asked {
            Ok(()) => self.clearing_via.set(Some(id)),
            Err(_) => self.clearing.refused(),
        }
        asked
    }

    /// The tab `gone` was let go of. If the clearing that runs was asked through its page, no end will come from that page (measured with a real runtime: none came in 12 s after the page was closed, and the call
    /// does not refuse), and the person would wait for ever and be refused a second clearing as no more than the first. So it is asked again through another page that is made, and the end of the first ask is not
    /// heard (`Clearing::again`); where there is none, or the next page refuses, the window is told that it is not known that what the pages kept is gone (`Clearing::lost`).
    fn clearing_after(&self, gone: TabId) -> Option<Event> {
        if self.clearing_via.get() != Some(gone) {
            return None;
        }
        self.clearing_via.set(None);
        if !self.clearing.is_running() {
            return None;
        }
        let Some((id, page)) = self.made_page() else {
            return self.clearing.lost("the page that was clearing what the pages kept was closed before it answered, and no other page is made to ask again through");
        };
        match page.clear_data(self.clearing.again()) {
            Ok(()) => {
                self.clearing_via.set(Some(id));
                None
            }
            Err(why) => self.clearing.lost(&format!("the page that was clearing what the pages kept was closed before it answered, and the next page refused: {why}")),
        }
    }

    /// Every tab is let go of, and every surface is left empty: the window is leaving nothing of the person's behind. A clearing that runs is not asked again through the next page (`clearing_after`) and is not told:
    /// the window is going.
    pub(super) fn close_all(&self) {
        self.clearing_via.set(None);
        let ids: Vec<TabId> = self.list.borrow().iter().map(|entry| entry.id).collect();
        for id in ids {
            let _ = self.close(id);
        }
        for surface in self.spare.borrow().iter() {
            if let Some(attachment) = surface.attachment() {
                layer::take_away(attachment);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::keys::{self, Facts};
    use super::super::mouse::{self, Mouse, Wheel};
    use super::super::stand_in;
    use super::*;
    use gpui_kit::{CursorStyle, PlatformInput};

    /// What the pages did, in order, in one log.
    type Log = Rc<RefCell<Vec<String>>>;

    fn new_log() -> Log {
        Rc::new(RefCell::new(Vec::new()))
    }

    fn lines(log: &Log) -> Vec<String> {
        log.borrow_mut().drain(..).collect()
    }

    /// A page that writes what it is asked in the log, and refuses where it is told to, as a web view that is closing does.
    struct Page {
        name: &'static str,
        log: Log,
        refuses: Cell<bool>,
        /// What the page was given to call when the clearing of what the pages kept has ended.
        done: RefCell<Option<Done>>,
        /// The keyboard that the page takes and loses, for a test that looks at where it is (`two_seated`).
        seat: RefCell<Option<Rc<Seat>>>,
    }

    impl Page {
        fn said(&self, line: String) -> Result<(), String> {
            self.log.borrow_mut().push(format!("{} {line}", self.name));
            if self.refuses.get() { Err("the web view is closing".to_string()) } else { Ok(()) }
        }

        /// The page is hidden or closed: where it had the keyboard, nobody has it.
        fn lose_the_keyboard(&self) {
            if let Some(seat) = &*self.seat.borrow() {
                seat.lose(self.name);
            }
        }
    }

    impl Made for Page {
        fn fit(&self, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Result<(), String> {
            self.said(format!("fit {left},{top} {width}x{height} at {scale}"))
        }

        fn moved(&self) -> Result<(), String> {
            self.said("moved".to_string())
        }

        fn show(&self, shown: bool) -> Result<(), String> {
            if !shown {
                self.lose_the_keyboard();
            }
            self.said(format!("show {shown}"))
        }

        fn root(&self, _visual: &IUnknown) -> Result<(), String> {
            self.said("root".to_string())
        }

        fn focus(&self) -> Result<(), String> {
            self.said("focus".to_string())?;
            if let Some(seat) = &*self.seat.borrow() {
                if seat.minimized.get() {
                    return Err("MoveFocus: the parameter is incorrect".to_string());
                }
                seat.spot.set(Spot::Page(self.name));
            }
            Ok(())
        }

        fn load(&self, load: &Load) -> Result<(), String> {
            self.said(format!("load {load:?}"))
        }

        fn ask(&self, ask: &Ask) -> Result<(), String> {
            self.said(format!("ask {ask:?}"))
        }

        fn clear_data(&self, done: Done) -> Result<(), String> {
            self.said("clear_data".to_string())?;
            *self.done.borrow_mut() = Some(done);
            Ok(())
        }

        fn close(&self) {
            self.lose_the_keyboard();
            let _ = self.said("close".to_string());
        }
    }

    impl Pointed for Page {
        fn mouse(&self, message: Message) -> Result<(), String> {
            self.said(format!("mouse {} {:#x} {} {},{}", message.kind, message.keys, message.data, message.at.0, message.at.1))
        }

        /// The cursor that each page asks for is told by its name: `p1` asks for the hand, `p2` for the text beam, and the others for nothing.
        fn cursor(&self) -> u32 {
            match self.name {
                "p1" => 32649,
                "p2" => 32513,
                _ => 0,
            }
        }
    }

    fn page(name: &'static str, log: &Log) -> Rc<Page> {
        Rc::new(Page { name, log: log.clone(), refuses: Cell::new(false), done: RefCell::new(None), seat: RefCell::new(None) })
    }

    fn came(page: &Rc<Page>) -> Result<Rc<dyn Made>, String> {
        Ok(page.clone() as Rc<dyn Made>)
    }

    /// The system as a test makes it: it takes each request and keeps what it has to answer to, so that the test says when a page comes and which.
    #[derive(Default)]
    struct Ground {
        asked: RefCell<Vec<Option<Then>>>,
    }

    impl System for Ground {
        fn make(&self, _tab: TabId, then: Then) {
            self.asked.borrow_mut().push(Some(then));
        }
    }

    impl Ground {
        fn count(&self) -> usize {
            self.asked.borrow().len()
        }

        /// The system answers the `which`-th request (from 0), and what the tab says to the window is returned.
        fn answer(&self, which: usize, outcome: Result<Rc<dyn Made>, String>) -> Option<Event> {
            let then = self.asked.borrow_mut()[which].take().expect("a request is answered once");
            then(outcome)
        }
    }

    /// A system that has the page ready the moment that it is asked, as one whose environment has come and which answers inside the call.
    struct Quick(Rc<Page>);

    impl System for Quick {
        fn make(&self, _tab: TabId, then: Then) {
            let _ = then(came(&self.0));
        }
    }

    /// The window and a page's window, as the numbers that `keys::Facts` is made of.
    const WINDOW: isize = 1;
    const PAGE: isize = 2;

    /// Where the keyboard is, as the system keeps it: in one place.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Spot {
        /// The window has it.
        Window,
        /// The window of this page has it, and the page is shown: a letter reaches the page.
        Page(&'static str),
        /// No window has it: a letter reaches nothing.
        Nobody,
    }

    /// The system's keyboard as a test has it. It answers as the system does (`keys::System`), and it does the worst that a system may: a page that is hidden or closed while it has the keyboard leaves it with
    /// NOBODY (the Mac's fault of 2026-11-18). What keeps the keyboard from being lost is then the window's own doing, and not the system's kindness.
    struct Seat {
        spot: Cell<Spot>,
        /// Whether the window is the active one of its thread.
        active: Cell<bool>,
        /// Whether the window is minimized: the system keeps no focus window for it then, and the calls that give the keyboard to a window fail (measured: E_INVALIDARG).
        minimized: Cell<bool>,
    }

    impl Seat {
        fn new() -> Rc<Seat> {
            Rc::new(Seat { spot: Cell::new(Spot::Window), active: Cell::new(true), minimized: Cell::new(false) })
        }

        fn spot(&self) -> Spot {
            self.spot.get()
        }

        /// The page `name` is hidden or closed: if it had the keyboard, nobody has it.
        fn lose(&self, name: &'static str) {
            if self.spot.get() == Spot::Page(name) {
                self.spot.set(Spot::Nobody);
            }
        }
    }

    impl keys::System for Seat {
        fn facts(&self, _window: isize) -> Facts {
            let (focus, inside) = match self.spot.get() {
                Spot::Window => (Some(WINDOW), false),
                Spot::Page(_) => (Some(PAGE), true),
                Spot::Nobody => (None, false),
            };
            Facts { focus, inside, visible: true, active: self.active.get().then_some(WINDOW), minimized: self.minimized.get() }
        }

        fn set_focus(&self, _window: isize) -> Result<(), String> {
            if self.minimized.get() {
                return Err("SetFocus: the parameter is incorrect".to_string());
            }
            self.spot.set(Spot::Window);
            Ok(())
        }
    }

    /// The window's keyboard as the tabs have it in a test: the rule of `keys` over a `Seat`, and a line in the log each time that the window is asked to give the keyboard back, among what the pages are asked, so that the
    /// order is seen.
    struct Seated {
        seat: Rc<Seat>,
        log: Log,
    }

    impl Keys for Seated {
        fn holder(&self) -> Holder {
            keys::holder_in(&*self.seat, WINDOW)
        }

        fn active(&self) -> bool {
            keys::types_into(WINDOW, keys::System::facts(&*self.seat, WINDOW))
        }

        fn give_back(&self) {
            self.log.borrow_mut().push("keys give_back".to_string());
            let _ = keys::give_back_in(&*self.seat, WINDOW);
        }
    }

    /// The keyboard of a window that is active and has it, with a seat of its own that the test does not look at.
    fn seated(log: &Log) -> Rc<dyn Keys> {
        Rc::new(Seated { seat: Seat::new(), log: log.clone() })
    }

    /// A surface that has no part of the window's composition behind it: the placing then asks the page and nothing else.
    struct Pad;

    impl Hold for Pad {
        fn attachment(&self) -> Option<&dyn PlatformSurfaceAttachment> {
            None
        }
    }

    fn pads(count: usize) -> Vec<Rc<dyn Hold>> {
        (0..count).map(|_| Rc::new(Pad) as Rc<dyn Hold>).collect()
    }

    fn tabs_with(ground: &Rc<Ground>, log: &Log, spare: Vec<Rc<dyn Hold>>) -> Tabs {
        let system: Rc<dyn System> = ground.clone();
        Tabs::new(system, seated(log), spare)
    }

    fn tabs_over(ground: &Rc<Ground>) -> Tabs {
        tabs_with(ground, &new_log(), Vec::new())
    }

    /// The card of the pictures, 560 by 400 points at 40, 40.
    fn standard() -> Option<Bounds<Pixels>> {
        Some(Bounds { origin: gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(40.0)), size: gpui_kit::size(gpui_kit::px(560.0), gpui_kit::px(400.0)) })
    }

    /// A way to make a surface that counts the surfaces made, and refuses where it is told to, as the window's composition does when it cannot.
    struct Maker {
        made: Cell<usize>,
        refuses: Cell<bool>,
    }

    impl Maker {
        fn new() -> Maker {
            Maker { made: Cell::new(0), refuses: Cell::new(false) }
        }

        fn make(&self) -> Result<Rc<dyn Hold>, String> {
            if self.refuses.get() {
                return Err("the window's composition said no".to_string());
            }
            self.made.set(self.made.get() + 1);
            Ok(Rc::new(Pad))
        }
    }

    #[test]
    fn what_a_tab_opened_at_an_address_loads_is_the_address_where_a_page_may_go_there_and_else_a_blank_page() {
        assert_eq!(Load::of("https://example.com/a?b=c"), Load::Url("https://example.com/a?b=c".to_string()));
        assert_eq!(Load::of("  http://example.com  "), Load::Url("http://example.com".to_string()), "the address is the one that is typed, with no spaces round it");
        for none in ["", "   ", "about:blank", "file:///C:/Windows/win.ini", "javascript:alert(1)", "data:text/html,<b>x</b>", "https://user@elsewhere.example/", "ftp://example.com/"] {
            assert_eq!(Load::of(none), Load::Blank, "{none:?}");
        }
    }

    #[test]
    fn a_tab_asks_the_system_for_a_page_once_and_waits_for_it_with_nothing_of_the_systems_held() {
        let ground = Rc::new(Ground::default());
        let tabs = tabs_over(&ground);
        tabs.open(1, "https://example.com/").expect("opened");
        assert_eq!(ground.count(), 1, "the page is asked of the system when the tab is opened, and once");
        let tab = tabs.tab(1).expect("the tab is open");
        assert!(!tab.is_ready(), "the page comes later");
        assert!(matches!(&*tab.state.borrow(), State::Creating(queue) if queue.load == Load::Url("https://example.com/".to_string())));
        assert_eq!(tabs.open(1, ""), Err("tab 1 is open already".to_string()), "a tab is opened once");
        assert_eq!(ground.count(), 1);
    }

    #[test]
    fn the_page_comes_hidden_and_loads_what_the_tab_was_opened_with_and_the_window_is_told() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        tabs.open(1, "https://example.com/").expect("opened");
        tabs.open(2, "").expect("opened");
        let (first, second) = (page("p1", &log), page("p2", &log));
        // The pages come in the other order than the tabs were opened in: each goes to its own tab.
        assert_eq!(ground.answer(1, came(&second)), Some(Event::Made { tab: 2 }), "the window is told that the page is made, so that it lays the pages out again");
        assert_eq!(lines(&log), ["p2 show false", "p2 load Blank"], "hidden before it loads, and a tab with no address loads the blank page");
        assert_eq!(ground.answer(0, came(&first)), Some(Event::Made { tab: 1 }));
        assert_eq!(lines(&log), ["p1 show false", "p1 load Url(\"https://example.com/\")"]);
        assert!(tabs.tab(1).is_some_and(|tab| tab.is_ready()) && tabs.tab(2).is_some_and(|tab| tab.is_ready()));
    }

    #[test]
    fn a_system_that_answers_inside_the_call_has_the_tab_ready_when_open_returns() {
        let log = new_log();
        let first = page("p1", &log);
        let tabs = Tabs::new(Rc::new(Quick(first)), seated(&log), Vec::new());
        tabs.open(1, "https://example.com/").expect("opened");
        assert!(tabs.tab(1).is_some_and(|tab| tab.is_ready()), "the entry is there before the system is asked, so an answer inside the call finds the tab");
        assert_eq!(lines(&log), ["p1 show false", "p1 load Url(\"https://example.com/\")"]);
    }

    #[test]
    fn what_is_asked_while_the_page_is_made_waits_and_is_done_in_order_once_it_is() {
        let log = new_log();
        let tab = Tab::new(1, Load::Blank);
        let find = |text: &str, backwards: bool| Ask::Find { text: text.to_string(), backwards };
        for ask in [
            Ask::Zoom(1.5),
            Ask::Script("a()".to_string()),
            find("x", false),
            Ask::Go(Go::Url("https://one.example/".to_string())),
            Ask::Zoom(2.0),
            Ask::Script("b()".to_string()),
            Ask::Go(Go::Url("https://two.example/".to_string())),
            Ask::Go(Go::Back),
            Ask::Go(Go::Forward),
            Ask::Go(Go::Reload),
            Ask::Go(Go::Stop),
            find("y", true),
            Ask::Go(Go::Url("javascript:alert(1)".to_string())),
        ] {
            tab.ask(ask);
        }
        assert!(lines(&log).is_empty(), "nothing is asked of a page that is not there");
        let told = tab.made(came(&page("p1", &log)));
        assert_eq!(told, Some(Event::Made { tab: 1 }));
        assert_eq!(
            lines(&log),
            [
                "p1 show false",
                "p1 load Url(\"https://two.example/\")",
                "p1 ask Script(\"a()\")",
                "p1 ask Zoom(2.0)",
                "p1 ask Script(\"b()\")",
                "p1 ask Find { text: \"y\", backwards: true }",
            ],
            "the last address, the last zoom and the last search, and every script, in the order asked; a page with no history is not sent back, forward, to reload or to stop; an address that a page may not go to is not gone to"
        );
    }

    #[test]
    fn a_search_for_nothing_takes_the_earlier_search_away_and_adds_none() {
        let log = new_log();
        let tab = Tab::new(1, Load::Blank);
        tab.ask(Ask::Find { text: "x".to_string(), backwards: false });
        tab.ask(Ask::Find { text: String::new(), backwards: false });
        tab.made(came(&page("p1", &log)));
        assert_eq!(lines(&log), ["p1 show false", "p1 load Blank"], "a new page has no marks to take away");
    }

    #[test]
    fn what_is_asked_of_a_page_that_is_made_is_done_at_once_and_a_refusal_is_no_end_of_it() {
        let log = new_log();
        let first = page("p1", &log);
        let tab = Tab::new(1, Load::Blank);
        tab.made(came(&first));
        lines(&log);
        tab.ask(Ask::Zoom(1.25));
        assert_eq!(lines(&log), ["p1 ask Zoom(1.25)"]);
        first.refuses.set(true);
        tab.ask(Ask::Script("c()".to_string()));
        first.refuses.set(false);
        tab.ask(Ask::Zoom(1.0));
        assert_eq!(lines(&log), ["p1 ask Script(\"c()\")", "p1 ask Zoom(1.0)"], "a call that the page refused is written to the log and the next call is made");
    }

    #[test]
    fn a_page_that_could_not_be_made_ends_the_web_view_and_the_tab_asks_nothing_more() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        tabs.open(1, "https://example.com/").expect("opened");
        let told = ground.answer(0, Err("the system said 0x8007139f".to_string())).expect("the window is told");
        match told {
            Event::Down { why } => assert!(why.contains("tab 1") && why.contains("0x8007139f"), "{why}"),
            other => panic!("the end of the web view is told, not {other:?}"),
        }
        let tab = tabs.tab(1).expect("the tab is still in the list: the window ends the pages");
        assert!(!tab.is_ready() && matches!(&*tab.state.borrow(), State::Failed));
        tabs.ask(1, Ask::Zoom(2.0));
        tabs.close(1);
        assert!(lines(&log).is_empty(), "a tab with no page has nothing to ask or to let go of");
        assert!(tabs.tab(1).is_none());
    }

    #[test]
    fn a_page_that_comes_for_a_tab_that_was_closed_is_closed_at_once_and_told_to_nobody() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        tabs.open(1, "https://example.com/").expect("opened");
        tabs.close(1);
        assert!(lines(&log).is_empty());
        assert_eq!(ground.answer(0, came(&page("p1", &log))), None, "nobody is waiting for it");
        assert_eq!(lines(&log), ["p1 close"], "it is not shown, not loaded and not kept: it is let go of");
        tabs.open(2, "").expect("opened");
        tabs.close(2);
        assert_eq!(ground.answer(1, Err("not made".to_string())), None, "a page that is not made for a tab that is gone is told to nobody either");
    }

    #[test]
    fn a_second_answer_changes_nothing_and_the_page_that_comes_again_is_let_go_of() {
        let log = new_log();
        let tab = Tab::new(1, Load::Blank);
        tab.made(came(&page("p1", &log)));
        lines(&log);
        assert_eq!(tab.made(came(&page("p2", &log))), None);
        assert_eq!(lines(&log), ["p2 close"]);
        assert!(tab.is_ready());
        let failed = Tab::new(2, Load::Blank);
        failed.made(Err("no".to_string()));
        assert_eq!(failed.made(came(&page("p3", &log))), None);
        assert_eq!(lines(&log), ["p3 close"]);
    }

    #[test]
    fn a_tab_that_is_let_go_of_closes_its_page_once_and_every_tab_goes_with_the_window() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        for id in 1..=3 {
            tabs.open(id, "").expect("opened");
        }
        ground.answer(0, came(&page("p1", &log)));
        ground.answer(1, came(&page("p2", &log)));
        lines(&log);
        tabs.close(1);
        assert_eq!(lines(&log), ["p1 close"]);
        tabs.close(1);
        assert!(lines(&log).is_empty(), "a tab is let go of once");
        tabs.close_all();
        assert_eq!(lines(&log), ["p2 close"], "every page that is made is closed, and a tab that is being made is closed when its page comes");
        assert_eq!(ground.answer(2, came(&page("p3", &log))), None);
        assert_eq!(lines(&log), ["p3 close"]);
        assert!(tabs.list.borrow().is_empty());
    }

    #[test]
    fn what_the_pages_kept_is_cleared_through_the_first_page_that_is_made_and_the_window_hears_how_it_ended() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        let why = tabs.clear_data().expect_err("no tab is open, so there is no page to ask");
        assert!(why.contains("no page is made yet"), "{why}");
        tabs.open(1, "").expect("opened");
        tabs.open(2, "").expect("opened");
        assert!(tabs.clear_data().is_err(), "a page that is being made cannot be asked: the clearing is not left waiting for it");
        let second = page("p2", &log);
        ground.answer(1, came(&second));
        lines(&log);
        assert_eq!(tabs.clear_data(), Ok(()), "the store is one for every tab, so the page of the second tab does as well as the first's");
        assert_eq!(lines(&log), ["p2 clear_data"]);
        assert_eq!(tabs.clear_data(), Ok(()), "a clearing that runs tells the window by itself: asking again is no second call");
        assert!(lines(&log).is_empty());
        let done = second.done.take().expect("the page was given the call to make when it has ended");
        assert_eq!(done(Ok(())), Some(Event::Cleared), "what the window hears when the system says that it is done");
        assert_eq!(tabs.clear_data(), Ok(()), "another may be asked for once the first has ended");
        assert_eq!(lines(&log), ["p2 clear_data"]);
        let done = second.done.take().expect("given again");
        assert_eq!(done(Err("the system said 0x80004005".to_string())), Some(Event::NotCleared { why: "the system said 0x80004005".to_string() }));
    }

    #[test]
    fn a_clearing_that_the_page_refuses_is_an_error_at_once_and_the_next_is_not_kept_waiting() {
        let log = new_log();
        let first = page("p1", &log);
        let tabs = Tabs::new(Rc::new(Quick(first.clone())), seated(&log), Vec::new());
        tabs.open(1, "").expect("opened");
        lines(&log);
        first.refuses.set(true);
        let why = tabs.clear_data().expect_err("the web view is closing");
        assert!(why.contains("closing"), "{why}");
        assert!(first.done.borrow().is_none(), "no end is waited for");
        first.refuses.set(false);
        assert_eq!(tabs.clear_data(), Ok(()), "a call that was refused leaves no clearing running");
    }

    /// Two tabs open, their pages made (and hidden): `p1` and `p2`, and the log cleared.
    fn two_pages(log: &Log) -> (Tabs, Rc<Ground>, Rc<Page>, Rc<Page>) {
        let ground = Rc::new(Ground::default());
        let tabs = tabs_with(&ground, log, Vec::new());
        tabs.open(1, "").expect("opened");
        tabs.open(2, "").expect("opened");
        let (first, second) = (page("p1", log), page("p2", log));
        ground.answer(0, came(&first));
        ground.answer(1, came(&second));
        lines(log);
        (tabs, ground, first, second)
    }

    #[test]
    fn a_clearing_whose_page_is_let_go_of_before_it_answers_is_asked_again_through_another_page_and_the_window_hears_once() {
        let log = new_log();
        let (tabs, _ground, first, second) = two_pages(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        assert_eq!(lines(&log), ["p1 clear_data"], "the first page that is made is asked");
        let old = first.done.take().expect("p1 was given the call to make when it ends");
        assert_eq!(tabs.close(1), None, "another page is made: the clearing is asked again through it, and the window hears nothing yet");
        assert_eq!(lines(&log), ["p1 close", "p2 clear_data"], "the first page is let go of, and then the second is asked");
        assert_eq!(tabs.clear_data(), Ok(()), "the clearing that runs is the one that tells the window: a second is no more than it");
        assert!(lines(&log).is_empty());
        assert_eq!(old(Ok(())), None, "the end of the page that was let go of is not heard, if it comes: it would be a second end");
        let new = second.done.take().expect("p2 was given the call to make when it ends");
        assert_eq!(new(Ok(())), Some(Event::Cleared), "the window hears once, from the second page");
        assert_eq!(tabs.clear_data(), Ok(()), "another clearing may be asked for");
        assert_eq!(lines(&log), ["p2 clear_data"], "through the first page that is made, which is p2 now that p1 is gone");
    }

    #[test]
    fn a_clearing_whose_only_page_is_let_go_of_is_told_as_not_cleared_and_the_next_is_not_kept_waiting() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        let first = page("p1", &log);
        tabs.open(1, "").expect("opened");
        ground.answer(0, came(&first));
        lines(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        let old = first.done.take().expect("p1 was given the call to make when it ends");
        match tabs.close(1) {
            Some(Event::NotCleared { why }) => assert!(why.contains("no other page"), "{why}"),
            other => panic!("the window hears that it is not known to be gone, not {other:?}"),
        }
        assert_eq!(old(Ok(())), None, "an end that comes after all is not heard: the window was told");
        tabs.open(2, "").expect("opened");
        let second = page("p2", &log);
        ground.answer(1, came(&second));
        assert_eq!(tabs.clear_data(), Ok(()), "the next clearing is asked for, not kept waiting for the one that was lost");
        assert_eq!(lines(&log), ["p1 clear_data", "p1 close", "p2 show false", "p2 load Blank", "p2 clear_data"]);
        let done = second.done.take().expect("p2 was given the call");
        assert_eq!(done(Ok(())), Some(Event::Cleared));
    }

    #[test]
    fn a_page_that_refuses_the_clearing_that_is_asked_again_is_told_as_not_cleared() {
        let log = new_log();
        let (tabs, _ground, _first, second) = two_pages(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        second.refuses.set(true);
        match tabs.close(1) {
            Some(Event::NotCleared { why }) => assert!(why.contains("refused") && why.contains("closing"), "{why}"),
            other => panic!("the window hears that it is not known to be gone, not {other:?}"),
        }
        second.refuses.set(false);
        assert_eq!(tabs.clear_data(), Ok(()), "a clearing that was lost leaves none running");
    }

    #[test]
    fn a_tab_that_the_clearing_was_not_asked_through_is_let_go_of_and_the_clearing_runs_on() {
        let log = new_log();
        let (tabs, _ground, first, _second) = two_pages(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        lines(&log);
        assert_eq!(tabs.close(2), None);
        assert_eq!(lines(&log), ["p2 close"], "nothing is asked again: the page that clears is still there");
        let done = first.done.take().expect("p1 was given the call to make when it ends");
        assert_eq!(done(Ok(())), Some(Event::Cleared));
    }

    #[test]
    fn a_window_that_leaves_does_not_ask_the_next_page_to_go_on_with_a_clearing() {
        let log = new_log();
        let (tabs, _ground, _first, _second) = two_pages(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        lines(&log);
        tabs.close_all();
        assert_eq!(lines(&log), ["p1 close", "p2 close"], "the pages are let go of, and none is asked to clear in the middle of it");
    }

    #[test]
    fn a_tab_that_is_let_go_of_after_its_clearing_ended_asks_nothing_and_tells_nothing() {
        let log = new_log();
        let (tabs, _ground, first, _second) = two_pages(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        let done = first.done.take().expect("p1 was given the call to make when it ends");
        assert_eq!(done(Ok(())), Some(Event::Cleared));
        lines(&log);
        assert_eq!(tabs.close(1), None, "the clearing ended: there is nothing to ask again");
        assert_eq!(lines(&log), ["p1 close"]);
        assert_eq!(tabs.close(1), None, "a tab is let go of once");
    }

    /// Two tabs open, both pages made (and hidden), tab 1 in front, `spare` surfaces ahead; what the pages were asked so far is gone from the log.
    fn two_made(log: &Log, spare: usize) -> (Tabs, Rc<Ground>) {
        let ground = Rc::new(Ground::default());
        let tabs = tabs_with(&ground, log, pads(spare));
        tabs.open(1, "").expect("opened");
        tabs.open(2, "").expect("opened");
        tabs.select(1);
        ground.answer(0, came(&page("p1", log)));
        ground.answer(1, came(&page("p2", log)));
        lines(log);
        (tabs, ground)
    }

    #[test]
    fn a_page_stands_on_a_surface_when_the_tabs_are_placed_and_only_the_page_of_the_tab_in_front_is_shown() {
        let (log, ground, maker) = (new_log(), Rc::new(Ground::default()), Maker::new());
        let tabs = tabs_with(&ground, &log, pads(1));
        tabs.open(1, "").expect("opened");
        tabs.open(2, "").expect("opened");
        tabs.select(1);
        assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()));
        assert!(lines(&log).is_empty() && maker.made.get() == 0, "no page is made yet: nothing stands, and no surface is made for it");
        ground.answer(0, came(&page("p1", &log)));
        ground.answer(1, came(&page("p2", &log)));
        lines(&log);
        assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()));
        assert_eq!(maker.made.get(), 1, "the surface that was made ahead is the first page's, and the second page's is made");
        assert_eq!(lines(&log), ["p1 fit 40,40 560x400 at 1", "p1 show true", "p2 show false"], "the page of the tab in front is fitted to the card and shown, and the other is hidden");
        assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()));
        assert_eq!(maker.made.get(), 1, "a page has its surface once");
        assert!(lines(&log).is_empty(), "a frame that changes nothing asks the pages nothing");
    }

    /// A move of the pointer to the window's pixel (`x`, `y`) at 125 percent, as the window's composition hands it to a surface (the points are the pixels divided by the scale).
    #[test]
    fn the_window_says_where_it_is_and_the_page_that_stands_is_told_once() {
        let log = new_log();
        let (tabs, _ground) = two_made(&log, 2);
        let maker = Maker::new();
        let mut make = || maker.make();
        tabs.window_at(Some((125, 115)));
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert_eq!(lines(&log), ["p1 fit 40,40 560x400 at 1", "p1 moved", "p1 show true", "p2 show false"], "the page in front is told where it stands and where the window is, and the other, which is hidden, is told nothing");
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert!(lines(&log).is_empty(), "the window did not move");
        tabs.window_at(Some((169, 158)));
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert_eq!(lines(&log), ["p1 moved"], "the window moved: the page is told, and nothing else is asked");
    }
    fn moved_to(x: i32, y: i32) -> PlatformInput {
        let at = |pixels: i32| gpui_kit::px(pixels as f32 / 1.25);
        PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(at(x), at(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::default() })
    }

    #[test]
    fn the_page_in_front_is_what_the_mouse_is_forwarded_to_and_it_follows_the_tab_in_front() {
        let log = new_log();
        let (tabs, _ground) = two_made(&log, 2);
        let maker = Maker::new();
        let mut make = || maker.make();
        assert!(tabs.is_front(1) && !tabs.is_front(2), "tab 1 was selected");
        assert!(tabs.front().is_none(), "no frame has placed the pages, so none is shown");
        tabs.place(1.25, standard(), &mut make).expect("placed");
        lines(&log);
        let (events, _woken) = stand_in::listening();
        let mouse = Mouse::new(events);
        mouse.aim(tabs.front());
        // The card's corner is the window's pixel 50, 50 at 125 percent: the pixel 75, 75 is the page's own 25, 25.
        assert_eq!(mouse.cursor(), None, "the pointer has not come to the page");
        mouse.input(&moved_to(75, 75), &Wheel::system);
        assert_eq!(lines(&log), ["p1 mouse 512 0x0 0 25,25"], "the page of the tab in front is sent the move");
        assert_eq!(mouse.cursor(), Some(CursorStyle::PointingHand), "the cursor is asked of the page in front, which asks for the hand");
        tabs.select(2);
        tabs.place(1.25, standard(), &mut make).expect("placed");
        mouse.aim(tabs.front());
        assert_eq!(lines(&log), ["keys give_back", "p1 show false", "p2 fit 50,50 700x500 at 1.25", "p2 show true", "p1 mouse 675 0x0 0 0,0"], "the page that is no longer in front is told that the pointer has left it");
        assert_eq!(mouse.cursor(), None, "the pointer is over no page until the next move");
        mouse.input(&moved_to(75, 75), &Wheel::system);
        assert_eq!(lines(&log), ["p2 mouse 512 0x0 0 25,25"], "the next move is the other page's");
        assert_eq!(mouse.cursor(), Some(CursorStyle::IBeam), "and so is the cursor: the other page asks for the text beam");
        tabs.place(1.25, None, &mut make).expect("placed");
        mouse.aim(tabs.front());
        assert_eq!(lines(&log), ["keys give_back", "p2 show false", "p2 mouse 675 0x0 0 0,0"], "no card, no page that is shown: the mouse has nothing to go to");
        assert_eq!(mouse.cursor(), None, "and no cursor to show");
        assert_eq!(mouse.input(&moved_to(75, 75), &Wheel::system), mouse::unhandled(), "and the window keeps the event");
        assert!(lines(&log).is_empty());
    }

    #[test]
    fn a_tab_that_is_let_go_of_while_the_mouse_is_aimed_at_its_page_ends_the_aim_with_the_next_frame() {
        let log = new_log();
        let (tabs, _ground) = two_made(&log, 2);
        let maker = Maker::new();
        let mut make = || maker.make();
        tabs.place(1.25, standard(), &mut make).expect("placed");
        let (events, _woken) = stand_in::listening();
        let mouse = Mouse::new(events);
        mouse.aim(tabs.front());
        mouse.input(&moved_to(75, 75), &Wheel::system);
        lines(&log);
        tabs.close(1);
        assert!(tabs.front().is_none(), "the page of the tab that was let go of is not in front");
        lines(&log);
        mouse.aim(tabs.front());
        assert_eq!(lines(&log), ["p1 mouse 675 0x0 0 0,0"], "it was still the mouse's, and is told the pointer has left it");
    }

    #[test]
    fn a_page_that_is_shown_gives_the_keyboard_back_before_it_is_hidden_and_a_page_that_is_not_shown_never_does() {
        let log = new_log();
        let (tabs, _ground) = two_made(&log, 2);
        let maker = Maker::new();
        let mut make = || maker.make();
        tabs.place(1.0, standard(), &mut make).expect("placed");
        lines(&log);
        tabs.select(2);
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert_eq!(lines(&log), ["keys give_back", "p1 show false", "p2 fit 40,40 560x400 at 1", "p2 show true"], "the tab in front changes: the page that was shown gives the keyboard back, then it is hidden");
        tabs.place(1.0, None, &mut make).expect("placed");
        assert_eq!(lines(&log), ["keys give_back", "p2 show false"], "no card: the page that was shown gives it back, and the one that was not holds none");
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert_eq!(lines(&log), ["p2 show true"], "a page that is brought back is not asked for anything");
        tabs.select(1);
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert_eq!(lines(&log), ["p1 show true", "keys give_back", "p2 show false"]);
    }

    #[test]
    fn a_tab_that_is_let_go_of_is_released_in_order_and_its_surface_is_used_again() {
        let log = new_log();
        let (tabs, ground) = two_made(&log, 0);
        let maker = Maker::new();
        let mut make = || maker.make();
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert_eq!(maker.made.get(), 2, "no surface was ahead: one is made for each page");
        lines(&log);
        tabs.close(1);
        assert_eq!(lines(&log), ["keys give_back", "p1 show false", "p1 close"], "the keyboard is given back first, the page is hidden, and only then is it closed");
        assert_eq!(tabs.spare.borrow().len(), 1, "its surface is kept for the next tab");
        tabs.open(3, "").expect("opened");
        ground.answer(2, came(&page("p3", &log)));
        tabs.place(1.0, standard(), &mut make).expect("placed");
        assert_eq!(maker.made.get(), 2, "the next page stands on the surface that tab 1 left, and none is made");
        assert!(tabs.spare.borrow().is_empty());
        lines(&log);
        tabs.close(2);
        assert_eq!(lines(&log), ["p2 close"], "a page that was never in front holds no keyboard and is not asked to give it back");
        tabs.close(2);
        assert!(lines(&log).is_empty(), "a tab is let go of once");
        assert_eq!(tabs.spare.borrow().len(), 1);
    }

    #[test]
    fn a_tab_whose_page_is_not_made_yet_is_let_go_of_with_nothing_to_hide_and_its_page_is_closed_when_it_comes() {
        let (log, ground, maker) = (new_log(), Rc::new(Ground::default()), Maker::new());
        let tabs = tabs_with(&ground, &log, pads(1));
        tabs.open(1, "").expect("opened");
        tabs.select(1);
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        tabs.close(1);
        assert_eq!(tabs.spare.borrow().len(), 1, "no surface was given to a tab with no page, so the one ahead is still there");
        assert_eq!(ground.answer(0, came(&page("p1", &log))), None);
        assert_eq!(lines(&log), ["p1 close"], "the page that comes for a tab that is gone is never shown: it is closed");
    }

    #[test]
    fn a_surface_that_cannot_be_made_is_told_once_and_the_pages_stay_hidden() {
        let log = new_log();
        let (tabs, _ground) = two_made(&log, 0);
        let maker = Maker::new();
        maker.refuses.set(true);
        let why = tabs.place(1.0, standard(), &mut || maker.make()).expect_err("no surface for the first page");
        assert!(why.contains("tab 1") && why.contains("said no"), "{why}");
        assert!(lines(&log).is_empty(), "no page stands, so no page is shown (nor hidden: it was hidden when it was made)");
        assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()), "the window is told once, and no more surfaces are tried for");
        maker.refuses.set(false);
        assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()));
        assert_eq!(maker.made.get(), 0);
    }

    /// Two tabs open, both pages made, tab 1 in front, and the keyboard the window's own, on a seat that the test can see; what the pages were asked so far is gone from the log.
    fn two_seated(log: &Log) -> (Tabs, Rc<Seat>, Rc<Page>, Rc<Page>) {
        let (ground, seat) = (Rc::new(Ground::default()), Seat::new());
        let system: Rc<dyn System> = ground.clone();
        let tabs = Tabs::new(system, Rc::new(Seated { seat: seat.clone(), log: log.clone() }), pads(2));
        tabs.open(1, "").expect("opened");
        tabs.open(2, "").expect("opened");
        tabs.select(1);
        let (first, second) = (page("p1", log), page("p2", log));
        for page in [&first, &second] {
            *page.seat.borrow_mut() = Some(seat.clone());
        }
        ground.answer(0, came(&first));
        ground.answer(1, came(&second));
        lines(log);
        (tabs, seat, first, second)
    }

    /// One frame of the pane: who has the keyboard is asked, and the tabs are told when it is not who is wanted to have it (`native_reconcile`).
    fn frame(tabs: &Tabs, want: bool) {
        match (want, tabs.holder()) {
            (true, Holder::Page) | (false, Holder::Window) => {}
            (on, _) => tabs.focus(on),
        }
    }

    #[test]
    fn the_page_in_front_takes_the_keyboard_when_it_is_wanted_and_the_window_has_it_back_when_it_is_not() {
        let log = new_log();
        let (tabs, seat, _first, _second) = two_seated(&log);
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        lines(&log);
        assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window), "the window has the keyboard until a page is asked to take it");
        frame(&tabs, true);
        assert_eq!(lines(&log), ["p1 focus"], "the page in front is asked, and no other");
        assert_eq!((tabs.holder(), seat.spot()), (Holder::Page, Spot::Page("p1")));
        frame(&tabs, true);
        assert!(lines(&log).is_empty(), "a page that has the keyboard is not asked again");
        frame(&tabs, false);
        assert_eq!(lines(&log), ["keys give_back"]);
        assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window));
        frame(&tabs, false);
        assert!(lines(&log).is_empty(), "a window that has it is not given it");
    }

    #[test]
    fn a_keyboard_that_no_page_can_take_stays_with_the_window_and_is_never_left_with_nobody() {
        let log = new_log();
        let (tabs, seat, first, _second) = two_seated(&log);
        let maker = Maker::new();
        seat.spot.set(Spot::Nobody);
        frame(&tabs, true);
        assert_eq!(lines(&log), ["keys give_back"], "no page is shown yet: none is asked for the keyboard, and the window has it");
        assert_eq!(seat.spot(), Spot::Window);
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        lines(&log);
        tabs.select(2);
        seat.spot.set(Spot::Nobody);
        frame(&tabs, true);
        assert_eq!(lines(&log), ["keys give_back"], "tab 2 is in front and its page is not shown yet: it is not asked, and p1 is not asked either");
        assert_eq!(seat.spot(), Spot::Window);
        tabs.select(1);
        first.refuses.set(true);
        seat.spot.set(Spot::Nobody);
        frame(&tabs, true);
        assert_eq!(lines(&log), ["p1 focus", "keys give_back"], "the web view refuses: the window has the keyboard instead");
        assert_eq!(seat.spot(), Spot::Window);
        assert_eq!(tabs.refused.borrow().as_deref(), Some("the web view is closing"), "what it said is kept, so that it is written once");
        first.refuses.set(false);
        frame(&tabs, true);
        assert_eq!(lines(&log), ["p1 focus"], "asked again in the next frame, as it is still wanted");
        assert_eq!(seat.spot(), Spot::Page("p1"));
        assert!(tabs.refused.borrow().is_none(), "and what was refused is forgotten once the page has taken it");
    }

    #[test]
    fn a_window_that_is_not_the_active_one_is_not_given_the_keyboard_and_nothing_is_taken_for_it() {
        let log = new_log();
        let (tabs, seat, _first, _second) = two_seated(&log);
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        frame(&tabs, true);
        assert_eq!(seat.spot(), Spot::Page("p1"));
        lines(&log);
        // The person goes to another program: the system takes the focus window away, and the window is not the active one.
        seat.active.set(false);
        seat.spot.set(Spot::Nobody);
        assert_eq!(tabs.holder(), Holder::Window, "there is no keyboard here to lose");
        frame(&tabs, true);
        frame(&tabs, false);
        assert!(lines(&log).is_empty(), "nothing is asked of a page and nothing is given back while the person types elsewhere");
        tabs.focus(true);
        assert!(lines(&log).is_empty(), "the pane may ask all the same, and the answer is no");
        tabs.focus(false);
        assert_eq!((lines(&log), seat.spot()), (vec!["keys give_back".to_string()], Spot::Nobody), "giving back is asked and does nothing for a window that is not the active one");
        // The person comes back: the system gives the window its own keyboard, and the page, which is still wanted, takes it again.
        seat.active.set(true);
        seat.spot.set(Spot::Window);
        frame(&tabs, true);
        assert_eq!((lines(&log), seat.spot()), (vec!["p1 focus".to_string()], Spot::Page("p1")));
    }

    #[test]
    fn a_window_that_is_minimized_is_asked_for_nothing_and_asks_nothing_until_it_is_restored() {
        let log = new_log();
        let (tabs, seat, _first, _second) = two_seated(&log);
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        frame(&tabs, true);
        lines(&log);
        // Measured: a minimized window stays the "active" one and has no focus window, which looks like nobody; a call that gives the keyboard is refused (E_INVALIDARG), in the page and in the window.
        seat.minimized.set(true);
        seat.spot.set(Spot::Nobody);
        assert_eq!(tabs.holder(), Holder::Window, "nothing can be typed into a minimized window, so there is no keyboard to repair");
        frame(&tabs, true);
        frame(&tabs, false);
        tabs.focus(true);
        assert!(lines(&log).is_empty(), "the system refuses what would be asked, in every frame, and none is asked");
        assert!(tabs.refused.borrow().is_none(), "so nothing was refused, and nothing is written");
        // It is restored: the system gives the window its own keyboard, and the page, which is still wanted, takes it again.
        seat.minimized.set(false);
        seat.spot.set(Spot::Window);
        frame(&tabs, true);
        assert_eq!((lines(&log), seat.spot()), (vec!["p1 focus".to_string()], Spot::Page("p1")));
    }

    #[test]
    fn a_page_that_is_hidden_or_let_go_of_while_it_has_the_keyboard_leaves_it_with_the_window_and_not_with_nobody() {
        for how in ["another tab is in front", "no card", "its tab is closed", "the window ends"] {
            let log = new_log();
            let (tabs, seat, _first, _second) = two_seated(&log);
            let maker = Maker::new();
            let mut make = || maker.make();
            tabs.place(1.0, standard(), &mut make).expect("placed");
            frame(&tabs, true);
            assert_eq!(seat.spot(), Spot::Page("p1"), "{how}");
            match how {
                "another tab is in front" => {
                    tabs.select(2);
                    tabs.place(1.0, standard(), &mut make).expect("placed");
                }
                "no card" => tabs.place(1.0, None, &mut make).expect("placed"),
                "its tab is closed" => {
                    tabs.close(1);
                }
                _ => tabs.close_all(),
            }
            assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window), "{how}: the system leaves the keyboard with nobody, so the window took it before the page went");
        }
    }

    #[test]
    fn a_keyboard_that_fell_to_nobody_is_put_right_by_the_next_frame_whether_the_page_is_wanted_or_not() {
        for want in [false, true] {
            let log = new_log();
            let (tabs, seat, _first, _second) = two_seated(&log);
            let maker = Maker::new();
            tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
            lines(&log);
            seat.spot.set(Spot::Nobody);
            assert_eq!(tabs.holder(), Holder::Nobody, "a letter reaches nothing");
            frame(&tabs, want);
            let (ends, asked) = if want { (Spot::Page("p1"), "p1 focus") } else { (Spot::Window, "keys give_back") };
            assert_eq!((seat.spot(), lines(&log)), (ends, vec![asked.to_string()]), "want {want}");
            frame(&tabs, want);
            assert!(lines(&log).is_empty(), "want {want}: the next frame finds nothing to put right");
        }
    }

    #[test]
    fn a_keyboard_in_a_page_that_is_not_wanted_to_have_it_is_taken_back() {
        let log = new_log();
        let (tabs, seat, _first, _second) = two_seated(&log);
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        frame(&tabs, true);
        lines(&log);
        // The person clicked a field of the window (the pane's own focus left the page), or the page took the keyboard by itself.
        frame(&tabs, false);
        assert_eq!((seat.spot(), lines(&log)), (Spot::Window, vec!["keys give_back".to_string()]));
    }

    #[test]
    fn every_tab_goes_with_the_window_in_the_same_order_and_no_page_is_left_shown() {
        let log = new_log();
        let (tabs, _ground) = two_made(&log, 2);
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        lines(&log);
        tabs.close_all();
        assert_eq!(lines(&log), ["keys give_back", "p1 show false", "p1 close", "p2 close"]);
        assert!(tabs.list.borrow().is_empty());
        assert_eq!(tabs.spare.borrow().len(), 2, "both surfaces are kept, empty");
    }
}
