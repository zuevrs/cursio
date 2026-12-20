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
//! WHERE THE BROWSER PROCESS ENDS (row 17 of the plan). Every page of the environment ends with it, and the environment too. The system says so (`System::ended`, from what a page tells), and nothing is done until the window next places the
//! pages (`Tabs::mend`, at the top of `place`: the window is there then, and it is the one place that every frame passes): each tab's page is let go of, the environment is made again (`System::restart`) and each tab is asked for a
//! page again, which loads the address that the old one was at (`Made::address`; a page that has said nothing yet leaves the tab where it was last opened or sent, `Tab::at`) and stands on the surface that the tab had. A tab keeps its own surface through this, because a surface tells the placing when the window's
//! composition has rebuilt it by the number of its tab. What the environment that ended answers after that is not heard (`epoch`: each answer is the answer of the environment that it was asked of). A browser that ends
//! again and again is not made again for ever (`Mends`), and one that cannot be made again is the end of the web view; the window is told once (`Event::Down`, by `place`). A clearing that was running is not answered by the system,
//! so the mend tells it as lost (`Tabs::news`). A record that a person asked for and that was put in a page (`Tabs::record`) goes with the page: the page that is made again is not given it (nothing that was asked of the old page
//! is asked of the new, and a person who asked about one page did not ask about the next), and the window is told that the record is gone (`Event::RecordLost`, by `news`), so that it ends as it does for a page that was left.
//!
//! THE KEYBOARD (row 21 of the plan; the rule and what the system keeps are in `keys`). The pane asks `Tabs::holder` every frame and `Tabs::focus` when who has the keyboard is not who it wants to have it: the page
//! in front takes it when it is shown, and the window has it back in every other case, so that it is never left with nobody.

use super::super::model::{TabId, allowed_page};
use super::super::{Event, Go, Holder};
use super::keys::Keys;
use super::layer;
use super::mouse::{Card, Drag, Message, Pointed};
use super::nav::{Mends, Whereabouts};
use super::place::{Leaf, Placing};
use super::state::{Clearing, Done};
use gpui_kit::{Bounds, Pixels, PlatformSurfaceAttachment};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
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
    /// The page's inspector is opened, in a window of its own that the system makes.
    fn inspect(&self) -> Result<(), String>;
    /// The record's script is put in the page (`Some`), or taken out of it (`None`): `Host::record`, for this page. A page that cannot keep one refuses, and so says the words.
    fn record(&self, _script: Option<&str>) -> Result<(), String> {
        Err("this page cannot record requests".to_string())
    }
    /// Whether the record's script is put in the page now (one that `record` put there and nothing has taken out): what `Tab::lose` reads before it lets the page go, to tell the window that the record went with it.
    fn recording(&self) -> bool {
        false
    }
    /// What the pages kept (the store is the profile that all of them share) is cleared; `done` is called when that has ended, and never when this call is refused.
    fn clear_data(&self, done: Done) -> Result<(), String>;
    /// Where the page is, as far as the system has said (the address of its document): what a page that is made again in its place is taken to. A page that has said nothing yet (it was made a moment ago and what it loads has
    /// not committed, or it has been nowhere that a page may be taken to) leaves the tab where it was last opened or sent (`Tab::lose`); one that went back to its blank page is at none.
    fn address(&self) -> Whereabouts;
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
    /// Whether the browser process of the runtime ended, which takes every page that was made and the environment with it: a page that is asked for now is asked of an environment that is gone.
    fn ended(&self) -> bool;
    /// The environment is made again, as it was made the first time. `ended` says no after it, and `make` asks the new environment. An error is the words of why it was not made, and `ended` says what it said.
    fn restart(&self) -> Result<(), String>;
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
    /// The zoom that the tab was asked for last. The window says what a tab is zoomed to, so a page that is made again in place of one that ended is zoomed as the tab is (`lose`): a new page is at 1.0.
    zoom: Cell<Option<f64>>,
    /// Where the tab is while its page says nothing: the address that it was opened at or last sent to (`new`, `ask`: an address that a page may go to), and, once a page of it that had said where it was is let go of (`lose`),
    /// the place that page was at. A page has said nothing until what it loads has committed, and if its environment ends before that (the pages that a layout kept are made a moment before it does, and a page that is made
    /// again has loaded nothing yet), the tab is still where it was last sent. Nothing where the tab was opened blank, or where the last page that said where it was, was at its blank page.
    at: RefCell<Option<String>>,
}

impl Tab {
    /// A tab that is `Creating`, and loads `load` when its page comes. Where that is an address, it is where the tab is until a page says another (`at`).
    pub(super) fn new(id: TabId, load: Load) -> Rc<Tab> {
        let at = match &load {
            Load::Url(url) => Some(url.clone()),
            Load::Blank => None,
        };
        Rc::new(Tab { id, state: RefCell::new(State::Creating(Queue { load, asks: Vec::new() })), zoom: Cell::new(None), at: RefCell::new(at) })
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

    /// Something is asked of the tab: done at once where the page is made, kept where it is being made, and nothing where the tab is gone. The zoom and the address that are asked are the tab's own as well (`zoom`, `at`),
    /// for a page that is made again.
    pub(super) fn ask(&self, ask: Ask) {
        if let Ask::Zoom(zoom) = &ask {
            self.zoom.set(Some(*zoom));
        }
        // An address that a page may go to is where the tab is bound for, and where it comes back if its page says nothing before the browser process ends. One that a page may not go to is not gone to (`Queue::push`, `nav::go`).
        if let Ask::Go(Go::Url(url)) = &ask
            && allowed_page(url)
        {
            *self.at.borrow_mut() = Some(url.trim().to_string());
        }
        if let State::Creating(queue) = &mut *self.state.borrow_mut() {
            queue.push(ask);
            return;
        }
        if let Some(page) = self.page() {
            self.note("asked", page.ask(&ask));
        }
    }

    /// The inspector of the tab's page is opened, where the page is made. False where it is not (a page that is being made has no inspector yet), or where the page refuses.
    pub(super) fn inspect(&self) -> bool {
        let Some(page) = self.page() else { return false };
        match page.inspect() {
            Ok(()) => true,
            Err(why) => {
                log::warn!("the inspector of the page of tab {} was not opened: {why}", self.id);
                false
            }
        }
    }

    /// The record's script is put in the tab's page (`Some`) or taken out of it (`None`), where the page is made; whether it was done. It is NOT kept for a page that is being made, whatever is asked: the record is
    /// asked for the tab in front after the person asked, for a page that is there, and what waits in a queue is done when the page comes, which may be after the person has left the page, or after another has been
    /// asked for; a page that is made later is not recorded. Where the page is not there a record is not begun (the window says so), and none is there to take out.
    pub(super) fn record(&self, script: Option<&str>) -> bool {
        let Some(page) = self.page() else { return false };
        match page.record(script) {
            Ok(()) => true,
            Err(why) => {
                log::warn!("the page of tab {} could not {} the record: {why}", self.id, if script.is_some() { "begin" } else { "end" });
                false
            }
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

    /// Whether the tab waits for its page: it is asked for, or has to be.
    fn is_creating(&self) -> bool {
        matches!(&*self.state.borrow(), State::Creating(_))
    }

    /// The page of this tab is gone with the browser process: it is let go of, and the tab waits for a page that is made again in its place, which loads the address that the page was at (the blank page where it had been
    /// nowhere that a page may be taken to, or had gone back to its blank page), is zoomed as the tab was asked to (the window says what a tab is zoomed to, and the new page is at 1.0), and is asked what the tab is asked
    /// meanwhile. What else was asked of the old page is not asked of the new. A page that says nothing of where it is (what it loads has not committed: it was made a moment ago, as the pages that a layout kept are, or again
    /// after an end) leaves the tab where it was last opened or sent (`at`): a tab that came back blank from there would be left out of the layout and shown as a page that is not there, and a browser that ends again and again
    /// does not take the tab's address away at the second end. What a page said wins over what was asked of it: one that is at an address that it reached is made again there, whatever it was sent to after, unless the
    /// navigation to that is on its way, which the page says (`Going::whereabouts`). A tab that is waiting for its page keeps what it waits with, and one that has no page, or is let go of, is left as it is. A record that was put
    /// in the page is not put in the new one (see above: the queue keeps the load and the zoom, and nothing else of what was asked); whether there was one is what is given back, for the window to be told.
    pub(super) fn lose(&self) -> bool {
        let before = std::mem::replace(&mut *self.state.borrow_mut(), State::Closed);
        match before {
            State::Ready(page) => {
                let recorded = page.recording();
                let at = match page.address() {
                    Whereabouts::Address(at) => match Load::of(&at) {
                        Load::Url(at) => Some(at),
                        Load::Blank => None,
                    },
                    Whereabouts::Blank => None,
                    Whereabouts::Unsaid => self.at.borrow().clone(),
                };
                let load = at.clone().map_or(Load::Blank, Load::Url);
                *self.at.borrow_mut() = at;
                page.close();
                let asks = self.zoom.get().map(Ask::Zoom).into_iter().collect();
                *self.state.borrow_mut() = State::Creating(Queue { load, asks });
                recorded
            }
            other => {
                *self.state.borrow_mut() = other;
                false
            }
        }
    }
}

/// A page that is made and has not joined the placing yet: the tab that it is for, the page, and the surface that the tab has kept for it, if it has one.
type Waiting = (TabId, Rc<dyn Made>, Option<Rc<dyn Hold>>);

/// A tab that is open.
struct Entry {
    id: TabId,
    tab: Rc<Tab>,
    /// The surface that its page stands on, once the page is made and has joined the placing. A tab keeps its surface when its page is made again (`Tabs::mend`): the surface tells the placing when the window's composition
    /// has rebuilt it, by the number of the tab, so a surface that went to another tab would hang the wrong page.
    surface: Option<Rc<dyn Hold>>,
    /// Whether the page that is made has joined the placing. A page that is made again has not, until the window next places the pages.
    joined: bool,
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
    /// The number of the environment that the pages are asked of: it goes up each time that the environment is made again (`mend`), so that an answer that comes from one that was let go of is told apart.
    epoch: Rc<Cell<u32>>,
    /// When the environment was made again lately: a runtime whose browser process ends each time that it is started is not started again for ever.
    remakes: RefCell<Mends>,
    /// Set when the environment could not be made again, or is not any more: the window has been told once (`place`), and nothing is tried again.
    remaking_given_up: Cell<bool>,
    /// What a mend found lost and the window is to hear (`news`).
    news: RefCell<Vec<Event>>,
}

impl Tabs {
    /// No tab is open. `spare` are the surfaces that were made ahead (a tab is opened where there is no window, and a surface can only be made with one), and `keys` is where the keyboard of the window is told of:
    /// who has it, and how it is given back to the window.
    pub(super) fn new(system: Rc<dyn System>, keys: Rc<dyn Keys>, spare: Vec<Rc<dyn Hold>>) -> Tabs {
        Tabs {
            system,
            keys,
            placing: Placing::new(Vec::new()),
            list: RefCell::new(Vec::new()),
            spare: RefCell::new(spare),
            given_up: Cell::new(false),
            clearing: Clearing::new(),
            clearing_via: Cell::new(None),
            refused: RefCell::new(None),
            epoch: Rc::new(Cell::new(0)),
            remakes: RefCell::new(Mends::new(3, Duration::from_secs(60))),
            remaking_given_up: Cell::new(false),
            news: RefCell::new(Vec::new()),
        }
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
        self.list.borrow_mut().push(Entry { id, tab: tab.clone(), surface: None, joined: false });
        // The entry is there before the system is asked: the answer may come inside the call. Where the browser process is gone the environment is gone with it, and the page is asked for when it is made again (`mend`).
        if !self.system.ended() {
            self.ask_for(tab);
        }
        Ok(())
    }

    /// The system is asked for the page of `tab`. The answer is the tab's, unless the environment that it comes from was let go of meanwhile (`mend`): a page that such an environment made is closed, and its failure is no news.
    fn ask_for(&self, tab: Rc<Tab>) {
        let (asked_in, epoch) = (self.epoch.get(), self.epoch.clone());
        self.system.make(
            tab.id,
            Box::new(move |outcome| {
                if epoch.get() == asked_in {
                    return tab.made(outcome);
                }
                match outcome {
                    Ok(page) => page.close(),
                    Err(why) => log::info!("the page of tab {}, which was asked of an environment that is gone, was not made: {why}", tab.id),
                }
                None
            }),
        );
    }

    /// The browser process of the runtime ended: every page that was made is gone with it, and so is the environment. Nothing is done until the pages are next placed (`place`), when the window is there to place them again:
    /// each tab's page is let go of and its surface kept, the environment is made again, and each tab is asked for a page that loads the address that the old one was at. A tab that was waiting for its page is asked again, of the new
    /// environment. A clearing that was running is told as lost first (`news`). A runtime that ends again and again, and one that cannot be made again, are the end of the web view (the words are the window's to be told, once).
    fn mend(&self) -> Result<(), String> {
        if self.remaking_given_up.get() || !self.system.ended() {
            return Ok(());
        }
        // A clearing that ran through the environment that ended is not answered, neither well nor ill (measured with a real runtime), and a second that is asked for is no more than the first: the window is told that it is
        // not known to be gone, whether or not the environment is made again.
        self.clearing_via.set(None);
        if let Some(event) = self.clearing.lost("the web view's browser process ended while what the pages kept was being cleared") {
            self.news.borrow_mut().push(event);
        }
        if !self.remakes.borrow_mut().allow(Instant::now()) {
            self.remaking_given_up.set(true);
            return Err("the web view's browser process ended again and again, so its pages are not made again".to_string());
        }
        let tabs: Vec<Rc<Tab>> = self.list.borrow().iter().map(|entry| entry.tab.clone()).collect();
        for tab in &tabs {
            // The page is hidden first, which gives the keyboard back to the window if the page was shown (`Stood::show`), and then it is let go of. A record that was put in it goes with it: the window is told.
            self.placing.release(tab.id);
            if tab.lose() {
                self.news.borrow_mut().push(Event::RecordLost { tab: tab.id });
            }
        }
        for entry in self.list.borrow_mut().iter_mut() {
            entry.joined = false;
        }
        // From here on, what the environment that ended answers is not heard (`ask_for`).
        self.epoch.set(self.epoch.get().wrapping_add(1));
        if let Err(why) = self.system.restart() {
            self.remaking_given_up.set(true);
            return Err(format!("the web view's environment could not be made again: {why}"));
        }
        for tab in tabs {
            if tab.is_creating() {
                self.ask_for(tab);
            }
        }
        Ok(())
    }

    /// Something is asked of a tab.
    pub(super) fn ask(&self, id: TabId, ask: Ask) {
        if let Some(tab) = self.tab(id) {
            tab.ask(ask);
        }
    }

    /// The inspector of a tab's page is opened: whether it was.
    pub(super) fn inspect(&self, id: TabId) -> bool {
        self.tab(id).is_some_and(|tab| tab.inspect())
    }

    /// The record's script is put in a tab's page, or taken out of it (`Tab::record`): whether it was. The tab's own, and no other's: a tab that is not open has no page, and one whose page is not made is not asked.
    pub(super) fn record(&self, id: TabId, script: Option<&str>) -> bool {
        self.tab(id).is_some_and(|tab| tab.record(script))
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
        // The pages of a browser process that ended are made again first, so that the pages that are asked for are placed as they come.
        let mended = self.mend();
        let told = if self.given_up.get() { Ok(()) } else { self.stand(make) };
        self.placing.place(scale, bounds);
        mended.and(told)
    }

    /// What the window is to hear that no call of its own brings: what a mend found lost. Each is told once.
    pub(super) fn news(&self) -> Vec<Event> {
        self.news.borrow_mut().drain(..).collect()
    }

    /// Gives a surface to each page that is made and has not joined the placing (a page that is made again has its tab's own surface still), and hands the page to the placing.
    fn stand(&self, make: &mut dyn FnMut() -> Result<Rc<dyn Hold>, String>) -> Result<(), String> {
        let waiting: Vec<Waiting> = self.list.borrow().iter().filter(|entry| !entry.joined).filter_map(|entry| entry.tab.page().map(|page| (entry.id, page, entry.surface.clone()))).collect();
        for (id, page, own) in waiting {
            let surface = match own.or_else(|| self.spare.borrow_mut().pop()) {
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
                entry.joined = true;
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

// Where a tab comes back when the browser process ends before its page has said where it is: the pages that a layout kept, a page that is made again, and the tabs beside them.
#[cfg(test)]
#[path = "tabs_recovery_tests.rs"]
mod recovery_tests;

// What a tab does with the record that a person asked for: the page of the tab that is asked, a page that is not made, and the page that the browser process takes with its record.
#[cfg(test)]
#[path = "tabs_record_tests.rs"]
mod record_tests;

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
        /// Where the page says it is.
        at: RefCell<Option<String>>,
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

        fn inspect(&self) -> Result<(), String> {
            self.said("inspect".to_string())
        }

        fn clear_data(&self, done: Done) -> Result<(), String> {
            self.said("clear_data".to_string())?;
            *self.done.borrow_mut() = Some(done);
            Ok(())
        }

        /// What the page says of where it is: nothing where `at` is none (the page was made a moment ago, or has been nowhere), its blank page where `at` is a document that no page is taken to (`about:blank`), and the
        /// address where it is one.
        fn address(&self) -> Whereabouts {
            match self.at.borrow().clone() {
                None => Whereabouts::Unsaid,
                Some(at) => match Load::of(&at) {
                    Load::Url(at) => Whereabouts::Address(at),
                    Load::Blank => Whereabouts::Blank,
                },
            }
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
        Rc::new(Page { name, log: log.clone(), refuses: Cell::new(false), done: RefCell::new(None), seat: RefCell::new(None), at: RefCell::new(None) })
    }

    fn came(page: &Rc<Page>) -> Result<Rc<dyn Made>, String> {
        Ok(page.clone() as Rc<dyn Made>)
    }

    /// The system as a test makes it: it takes each request and keeps what it has to answer to, so that the test says when a page comes and which.
    #[derive(Default)]
    struct Ground {
        asked: RefCell<Vec<Option<Then>>>,
        /// The tab that each request was for, in the order that they were made.
        tabs: RefCell<Vec<TabId>>,
        /// Whether the browser process of the runtime ended, as a page says it.
        ended: Cell<bool>,
        /// How often the environment was made again, and the words of why it was not (the next time) where the test says so.
        restarts: Cell<u32>,
        restart_fails: RefCell<Option<String>>,
    }

    impl System for Ground {
        fn make(&self, tab: TabId, then: Then) {
            self.tabs.borrow_mut().push(tab);
            self.asked.borrow_mut().push(Some(then));
        }

        fn ended(&self) -> bool {
            self.ended.get()
        }

        fn restart(&self) -> Result<(), String> {
            self.restarts.set(self.restarts.get() + 1);
            if let Some(why) = self.restart_fails.borrow().clone() {
                return Err(why);
            }
            self.ended.set(false);
            Ok(())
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

        fn ended(&self) -> bool {
            false
        }

        fn restart(&self) -> Result<(), String> {
            Ok(())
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
    fn the_system_is_asked_for_the_page_of_a_tab_by_the_number_of_that_tab_so_that_the_page_can_label_what_it_tells() {
        let ground = Rc::new(Ground::default());
        let tabs = tabs_over(&ground);
        tabs.open(4, "").expect("opened");
        tabs.open(9, "https://example.com/").expect("opened");
        assert_eq!(*ground.tabs.borrow(), [4, 9]);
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
    fn an_answer_that_was_asked_for_a_tab_that_is_gone_never_reaches_a_tab_that_has_its_number() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        // A window that is made again starts its numbers again at 1: a tab may be opened under the number of one that was let go of while its page was still being made.
        tabs.open(1, "https://old.example/").expect("opened");
        assert_eq!(tabs.close(1), None);
        tabs.open(1, "https://new.example/").expect("a number that was let go of is opened again");
        tabs.open(2, "").expect("opened");
        assert_eq!(tabs.close(2), None);
        tabs.open(2, "").expect("a number that was let go of is opened again");
        assert_eq!(ground.tabs.borrow().as_slice(), [1, 1, 2, 2]);
        // The page that was asked for the first tab 1 comes late, and the failure of the first tab 2 as well: each is the answer of a tab that is gone.
        assert_eq!(ground.answer(0, came(&page("old", &log))), None);
        assert_eq!(lines(&log), ["old close"], "it is let go of: not shown, not loaded, not given to the tab that has the number now");
        assert_eq!(ground.answer(2, Err("the system said 0x8007139f".to_string())), None, "and a failure that is the old tab's is no end of the web view");
        assert!(tabs.tab(1).is_some_and(|tab| tab.is_creating()) && tabs.tab(2).is_some_and(|tab| tab.is_creating()), "both tabs wait for the pages that were asked for them");
        // What was asked for them comes, and each is made as the tab was opened.
        assert_eq!(ground.answer(1, came(&page("new", &log))), Some(Event::Made { tab: 1 }));
        assert_eq!(lines(&log), ["new show false", "new load Url(\"https://new.example/\")"]);
        assert_eq!(ground.answer(3, came(&page("two", &log))), Some(Event::Made { tab: 2 }));
        assert_eq!(lines(&log), ["two show false", "two load Blank"]);
        assert!(tabs.tab(1).is_some_and(|tab| tab.is_ready()) && tabs.tab(2).is_some_and(|tab| tab.is_ready()));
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
        let (tabs, _ground, seat, first, second) = two_seated_over(log);
        (tabs, seat, first, second)
    }

    /// `two_seated` with the system as well, for a test that makes the browser process end or answers a request of its own.
    fn two_seated_over(log: &Log) -> (Tabs, Rc<Ground>, Rc<Seat>, Rc<Page>, Rc<Page>) {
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
        (tabs, ground, seat, first, second)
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
    fn a_page_that_has_the_keyboard_when_its_browser_process_ends_leaves_it_with_the_window_whether_or_not_the_environment_is_made_again() {
        for restart_fails in [false, true] {
            let log = new_log();
            let (tabs, ground, seat, _first, _second) = two_seated_over(&log);
            let maker = Maker::new();
            let mut make = || maker.make();
            tabs.place(1.0, standard(), &mut make).expect("placed");
            frame(&tabs, true);
            assert_eq!(seat.spot(), Spot::Page("p1"), "restart_fails {restart_fails}");
            if restart_fails {
                *ground.restart_fails.borrow_mut() = Some("the system said 0x80070057".to_string());
            }
            ground.ended.set(true);
            let placed = tabs.place(1.0, standard(), &mut make);
            assert_eq!(placed.is_err(), restart_fails, "restart_fails {restart_fails}: {placed:?}");
            assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window), "restart_fails {restart_fails}: the system leaves the keyboard with nobody where a page that has it goes, so the window took it first");
            // The page in front is still wanted to have it, and none is there to take it: the window keeps it in every frame, and it is never left with nobody.
            for _ in 0..2 {
                frame(&tabs, true);
                assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window), "restart_fails {restart_fails}");
            }
            if !restart_fails {
                let fresh = page("n1", &log);
                *fresh.seat.borrow_mut() = Some(seat.clone());
                assert_eq!(ground.answer(2, came(&fresh)), Some(Event::Made { tab: 1 }));
                tabs.place(1.0, standard(), &mut make).expect("placed");
                frame(&tabs, true);
                assert_eq!(seat.spot(), Spot::Page("n1"), "the page that is made again takes the keyboard where it is still wanted");
            }
            tabs.close_all();
            assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window), "restart_fails {restart_fails}: the pages go with the window");
        }
    }

    #[test]
    fn a_page_that_cannot_be_made_does_not_take_the_keyboard_from_the_page_that_has_it_and_the_end_of_the_web_view_gives_it_back() {
        let log = new_log();
        let (tabs, ground, seat, _first, _second) = two_seated_over(&log);
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        frame(&tabs, true);
        assert_eq!(seat.spot(), Spot::Page("p1"));
        tabs.open(3, "https://three.example/").expect("opened");
        let told = ground.answer(2, Err("the system said 0x8007139f".to_string()));
        assert!(matches!(told, Some(Event::Down { .. })), "{told:?}");
        assert_eq!((tabs.holder(), seat.spot()), (Holder::Page, Spot::Page("p1")), "the pages that were made go on until the window ends them");
        // What the window does with the end of the web view: the keyboard goes back to its own view first, and the pages go with the host.
        tabs.focus(false);
        assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window));
        tabs.close_all();
        assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window), "no page is left to take it, and nobody has it");
    }

    #[test]
    fn a_tab_whose_page_could_not_be_made_leaves_the_keyboard_with_the_window_in_every_frame_and_asks_no_page_for_it() {
        let log = new_log();
        let (ground, seat) = (Rc::new(Ground::default()), Seat::new());
        let system: Rc<dyn System> = ground.clone();
        let tabs = Tabs::new(system, Rc::new(Seated { seat: seat.clone(), log: log.clone() }), pads(1));
        tabs.open(1, "").expect("opened");
        tabs.select(1);
        let told = ground.answer(0, Err("the system said 0x8007139f".to_string()));
        assert!(matches!(told, Some(Event::Down { .. })), "{told:?}");
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        assert_eq!(maker.made.get(), 0, "no page is made, so none is given a surface");
        for want in [true, false, true] {
            frame(&tabs, want);
            assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window), "want {want}");
        }
        assert!(lines(&log).iter().all(|line| line.as_str() == "keys give_back"), "nothing was asked of a page: the window is only asked to keep what it has");
        tabs.close_all();
        assert_eq!((tabs.holder(), seat.spot()), (Holder::Window, Spot::Window));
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

    /// Two tabs whose pages are made (`p1` is at `https://one.example/a`, `p2` has been nowhere) and stand on surfaces of their own, tab 1 in front. Nothing that was asked of the pages so far is in the log.
    fn two_standing(log: &Log) -> (Tabs, Rc<Ground>, Rc<Page>, Rc<Page>) {
        let ground = Rc::new(Ground::default());
        let tabs = tabs_with(&ground, log, pads(2));
        tabs.open(1, "").expect("opened");
        tabs.open(2, "").expect("opened");
        tabs.select(1);
        let (first, second) = (page("p1", log), page("p2", log));
        ground.answer(0, came(&first));
        ground.answer(1, came(&second));
        *first.at.borrow_mut() = Some("https://one.example/a".to_string());
        let maker = Maker::new();
        tabs.place(1.0, standard(), &mut || maker.make()).expect("placed");
        assert_eq!(maker.made.get(), 0, "the two surfaces that were made ahead are enough");
        lines(log);
        (tabs, ground, first, second)
    }

    /// The surface of each open tab, in the order that the tabs are in.
    fn surfaces(tabs: &Tabs) -> Vec<Option<Rc<dyn Hold>>> {
        tabs.list.borrow().iter().map(|entry| entry.surface.clone()).collect()
    }

    #[test]
    fn the_pages_of_a_browser_process_that_ended_are_made_again_where_they_were_and_stand_on_the_surfaces_of_their_tabs() {
        let log = new_log();
        let (tabs, ground, _first, _second) = two_standing(&log);
        let before = surfaces(&tabs);
        let maker = Maker::new();
        // Each page of the environment says that the browser process ended: the flag is one, and so is the mending.
        for _ in 0..3 {
            ground.ended.set(true);
        }
        assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()));
        assert_eq!(ground.restarts.get(), 1, "the environment is made again, once");
        assert_eq!(lines(&log), ["keys give_back", "p1 show false", "p1 close", "p2 close"], "each page that is gone is let go of: the one that was shown gives the keyboard back and is hidden, and then both are closed");
        assert_eq!(ground.tabs.borrow().as_slice(), [1, 2, 1, 2], "a page is asked for again for each tab, in the order that the tabs are in");
        let (new_first, new_second) = (page("n1", &log), page("n2", &log));
        assert_eq!(ground.answer(2, came(&new_first)), Some(Event::Made { tab: 1 }));
        assert_eq!(ground.answer(3, came(&new_second)), Some(Event::Made { tab: 2 }));
        assert_eq!(lines(&log), ["n1 show false", "n1 load Url(\"https://one.example/a\")", "n2 show false", "n2 load Blank"], "the page of a tab loads where the old page was, and a page that was nowhere loads the blank page");
        assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()));
        assert_eq!(lines(&log), ["n1 fit 40,40 560x400 at 1", "n1 show true", "n2 show false"], "the tab in front is still the tab in front: its new page is fitted and shown, and the other is hidden");
        assert_eq!(maker.made.get(), 0, "no surface is made for a page that is made again");
        assert!(tabs.spare.borrow().is_empty());
        let after = surfaces(&tabs);
        assert!(before.iter().zip(&after).all(|(old, new)| matches!((old, new), (Some(old), Some(new)) if Rc::ptr_eq(old, new))), "each tab keeps its own surface: a surface says when it is rebuilt by the number of its tab");
        assert_eq!(ground.restarts.get(), 1, "and the pages that are made again are no reason to make the environment again");
    }

    #[test]
    fn a_tab_that_is_let_go_of_while_the_browser_process_is_gone_is_not_asked_for_again() {
        let log = new_log();
        let (tabs, ground, _first, _second) = two_standing(&log);
        ground.ended.set(true);
        tabs.close(2);
        assert_eq!(lines(&log), ["p2 close"]);
        tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())).expect("mended");
        assert_eq!(ground.tabs.borrow().as_slice(), [1, 2, 1]);
    }

    #[test]
    fn a_tab_that_waits_for_its_page_when_the_browser_process_ends_is_asked_again_and_the_answer_of_the_old_environment_is_not_heard() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_with(&ground, &log, pads(2));
        tabs.open(1, "https://one.example/").expect("opened");
        tabs.open(2, "").expect("opened");
        tabs.ask(1, Ask::Zoom(1.5));
        ground.ended.set(true);
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
        assert_eq!(ground.tabs.borrow().as_slice(), [1, 2, 1, 2], "both are asked for again of the new environment");
        assert_eq!(ground.answer(0, Err("the system said 0x8007139f".to_string())), None, "a page that the environment that ended could not make is no end of the web view");
        let stale = page("old", &log);
        assert_eq!(ground.answer(1, came(&stale)), None, "and one that it made is nobody's");
        assert_eq!(lines(&log), ["old close"], "it is let go of, not shown, not loaded, and not asked");
        assert!(tabs.tab(1).is_some_and(|tab| !tab.is_ready()) && tabs.tab(2).is_some_and(|tab| !tab.is_ready()), "both tabs wait for the new environment's pages still");
        let fresh = page("n1", &log);
        assert_eq!(ground.answer(2, came(&fresh)), Some(Event::Made { tab: 1 }));
        assert_eq!(lines(&log), ["n1 show false", "n1 load Url(\"https://one.example/\")", "n1 ask Zoom(1.5)"], "what was asked of the tab while it waited is asked of the page that comes");
    }

    #[test]
    fn a_tab_that_is_opened_while_the_browser_process_is_gone_is_asked_for_its_page_when_the_environment_is_made_again() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_with(&ground, &log, pads(1));
        ground.ended.set(true);
        tabs.open(3, "https://three.example/").expect("opened");
        assert_eq!(ground.count(), 0, "an environment that is gone is asked for nothing, and no failure of it brings the web view down");
        assert!(tabs.tab(3).is_some_and(|tab| tab.is_creating()));
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
        assert_eq!(ground.restarts.get(), 1);
        assert_eq!(ground.tabs.borrow().as_slice(), [3]);
        assert_eq!(ground.answer(0, came(&page("n3", &log))), Some(Event::Made { tab: 3 }));
        assert_eq!(lines(&log), ["n3 show false", "n3 load Url(\"https://three.example/\")"]);
    }

    #[test]
    fn an_environment_that_cannot_be_made_again_is_the_end_of_the_web_view_and_is_told_once() {
        let log = new_log();
        let (tabs, ground, _first, _second) = two_standing(&log);
        *ground.restart_fails.borrow_mut() = Some("the system said 0x80070057".to_string());
        ground.ended.set(true);
        let why = tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())).expect_err("the environment is not made again");
        assert!(why.contains("could not be made again") && why.contains("0x80070057"), "{why}");
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "the window is told once");
        assert_eq!(ground.restarts.get(), 1, "and it is not tried again");
        assert_eq!(ground.tabs.borrow().as_slice(), [1, 2], "no page is asked for of an environment that was not made");
    }

    #[test]
    fn a_browser_process_that_ends_again_and_again_is_not_made_again_for_ever() {
        let log = new_log();
        let (tabs, ground, _first, _second) = two_standing(&log);
        for round in 1..=3 {
            ground.ended.set(true);
            assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        }
        ground.ended.set(true);
        let why = tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())).expect_err("a fourth time in a minute");
        assert!(why.contains("again and again"), "{why}");
        assert_eq!(ground.restarts.get(), 3, "the fourth is not made");
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "the window is told once");
        assert_eq!(ground.restarts.get(), 3);
    }

    #[test]
    fn a_page_that_the_new_environment_cannot_make_is_the_end_of_the_web_view_and_one_that_the_old_could_not_is_not() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_with(&ground, &log, pads(1));
        tabs.open(1, "https://one.example/").expect("opened");
        ground.ended.set(true);
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
        assert_eq!(ground.tabs.borrow().as_slice(), [1, 1], "the tab is asked for again, of the new environment");
        assert_eq!(ground.answer(0, Err("the system said 0x8007139f".to_string())), None, "what the environment that ended could not make is no news");
        match ground.answer(1, Err("the system said 0x80070002".to_string())) {
            Some(Event::Down { why }) => assert!(why.contains("tab 1") && why.contains("0x80070002"), "{why}"),
            other => panic!("what the new environment cannot make is the end of the web view: {other:?}"),
        }
        assert!(matches!(&*tabs.tab(1).expect("the tab is open: the window ends the pages").state.borrow(), State::Failed));
    }

    #[test]
    fn an_environment_that_ends_before_the_pages_of_the_one_before_came_is_made_again_and_only_the_last_is_heard() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_with(&ground, &log, pads(1));
        tabs.open(1, "").expect("opened");
        for round in 1..=2 {
            ground.ended.set(true);
            assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        }
        assert_eq!(ground.restarts.get(), 2, "each end of an environment makes it again");
        assert_eq!(ground.tabs.borrow().as_slice(), [1, 1, 1], "and the tab asks of each");
        assert_eq!(ground.answer(0, came(&page("a", &log))), None);
        assert_eq!(ground.answer(1, came(&page("b", &log))), None);
        assert_eq!(lines(&log), ["a close", "b close"], "what the two environments that ended made is let go of: not shown, not loaded");
        assert!(tabs.tab(1).is_some_and(|tab| tab.is_creating()), "the tab still waits for the page of the last");
        assert_eq!(ground.answer(2, came(&page("c", &log))), Some(Event::Made { tab: 1 }));
        assert_eq!(lines(&log), ["c show false", "c load Blank"]);
    }

    #[test]
    fn a_tab_that_is_opened_after_the_environment_could_not_be_made_again_asks_for_no_page_and_nothing_is_tried_again() {
        let log = new_log();
        let (tabs, ground, _first, _second) = two_standing(&log);
        *ground.restart_fails.borrow_mut() = Some("the system said 0x80070057".to_string());
        ground.ended.set(true);
        assert!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())).is_err(), "the end of the web view is told");
        let asked = ground.count();
        // The window may open a tab before it has heard that, and ended the pages.
        tabs.open(3, "https://three.example/").expect("opened");
        assert_eq!(ground.count(), asked, "an environment that is gone is asked for nothing");
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "the window is told once");
        assert_eq!((ground.restarts.get(), ground.count()), (1, asked), "and nothing is tried again");
        assert!(tabs.tab(3).is_some_and(|tab| tab.is_creating()), "the tab waits, as the tabs whose pages were lost do");
        tabs.close_all();
        assert!(tabs.list.borrow().is_empty());
        assert_eq!(ground.count(), asked, "the pages go with the window, and nothing is asked for on the way");
    }

    #[test]
    fn a_clearing_that_runs_when_the_browser_process_ends_is_told_as_not_cleared_once_and_the_next_is_asked_through_the_new_page() {
        let log = new_log();
        let (tabs, ground, first, _second) = two_standing(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        let old = first.done.take().expect("p1 was given the call to make when it ends");
        // Measured with a real runtime: the system answers no clearing that was running when the browser process ended, neither well nor ill, and a second clearing that is asked for after is no more than the first.
        ground.ended.set(true);
        assert!(tabs.news().is_empty(), "nothing is known before the pages are placed again");
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
        match tabs.news().as_slice() {
            [Event::NotCleared { why }] => assert!(why.contains("browser process"), "{why}"),
            other => panic!("the window hears that it is not known to be gone: {other:?}"),
        }
        assert!(tabs.news().is_empty(), "and it hears it once");
        assert_eq!(old(Ok(())), None, "an end that comes after all is not heard: the window was told");
        let fresh = page("n1", &log);
        assert_eq!(ground.answer(2, came(&fresh)), Some(Event::Made { tab: 1 }));
        lines(&log);
        assert_eq!(tabs.clear_data(), Ok(()), "the next clearing is asked for, and not kept waiting for the one that was lost");
        assert_eq!(lines(&log), ["n1 clear_data"]);
        let done = fresh.done.take().expect("n1 was given the call");
        assert_eq!(done(Ok(())), Some(Event::Cleared));
    }

    #[test]
    fn a_clearing_that_runs_is_not_left_waiting_where_the_environment_is_not_made_again_and_no_clearing_is_told_where_none_ran() {
        let log = new_log();
        let (tabs, ground, first, _second) = two_standing(&log);
        assert_eq!(tabs.clear_data(), Ok(()));
        let _old = first.done.take().expect("p1 was given the call");
        *ground.restart_fails.borrow_mut() = Some("the system said 0x80070057".to_string());
        ground.ended.set(true);
        assert!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())).is_err());
        assert!(matches!(tabs.news().as_slice(), [Event::NotCleared { .. }]), "the clearing is told as lost whether or not the environment is made again");
        let quiet_log = new_log();
        let (quiet, quiet_ground, _, _) = two_standing(&quiet_log);
        quiet_ground.ended.set(true);
        assert_eq!(quiet.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
        assert!(quiet.news().is_empty(), "no clearing ran, so none is told");
    }

    #[test]
    fn a_page_that_was_somewhere_is_made_again_there_and_one_that_was_nowhere_a_page_may_go_is_made_blank() {
        let log = new_log();
        for (at, load) in [
            (Some("https://one.example/a?b=c#d"), "Url(\"https://one.example/a?b=c#d\")"),
            (None, "Blank"),
            (Some("about:blank"), "Blank"),
            (Some("file:///C:/Windows/win.ini"), "Blank"),
            (Some("chrome-error://chromewebdata/"), "Blank"),
        ] {
            let tab = Tab::new(1, Load::Blank);
            let old = page("old", &log);
            *old.at.borrow_mut() = at.map(str::to_string);
            tab.made(came(&old));
            lines(&log);
            tab.lose();
            assert_eq!(lines(&log), ["old close"], "{at:?}: the page that is gone is let go of, once");
            assert!(tab.is_creating() && !tab.is_ready(), "{at:?}");
            tab.ask(Ask::Zoom(1.25));
            tab.ask(Ask::Go(Go::Reload));
            let new = page("new", &log);
            assert_eq!(tab.made(came(&new)), Some(Event::Made { tab: 1 }));
            assert_eq!(lines(&log), ["new show false", &format!("new load {load}"), "new ask Zoom(1.25)"], "{at:?}: the page loads where the old one was; what was asked of the old one is not asked of the new");
        }
    }

    #[test]
    fn a_tab_whose_new_page_has_said_nothing_when_the_browser_process_ends_again_is_made_again_where_it_was() {
        let log = new_log();
        let tab = Tab::new(1, Load::Blank);
        let first = page("p1", &log);
        *first.at.borrow_mut() = Some("https://one.example/a#b".to_string());
        tab.made(came(&first));
        tab.lose();
        lines(&log);
        // The page that is made in its place loads the address, and has not said where it is when its environment ends again: what it loads has not committed. The tab is where its first page was, however often that happens.
        for name in ["p2", "p3", "p4"] {
            let fresh = page(name, &log);
            assert_eq!(tab.made(came(&fresh)), Some(Event::Made { tab: 1 }), "{name}");
            assert_eq!(lines(&log), [format!("{name} show false"), format!("{name} load Url(\"https://one.example/a#b\")")], "{name}: the tab is at the address that its first page was at");
            tab.lose();
            assert_eq!(lines(&log), [format!("{name} close")], "{name}");
        }
    }

    #[test]
    fn what_a_page_says_of_where_it_is_when_the_browser_process_ends_again_decides_and_the_blank_page_is_not_given_back_the_address_that_was_left() {
        let log = new_log();
        let tab = Tab::new(1, Load::Blank);
        let first = page("p1", &log);
        *first.at.borrow_mut() = Some("https://one.example/a".to_string());
        tab.made(came(&first));
        tab.lose();
        // The second page went on to another address before its environment ended again: that one is where the tab is.
        let second = page("p2", &log);
        tab.made(came(&second));
        *second.at.borrow_mut() = Some("https://one.example/b".to_string());
        tab.lose();
        let third = page("p3", &log);
        lines(&log);
        tab.made(came(&third));
        assert_eq!(lines(&log), ["p3 show false", "p3 load Url(\"https://one.example/b\")"], "what the page said last is where the tab is, and not where it was before");
        // The third went back to its blank page: the tab is made blank, and a page after that which says nothing does not take it back to a page that the person left.
        *third.at.borrow_mut() = Some("about:blank".to_string());
        tab.lose();
        for name in ["p4", "p5"] {
            lines(&log);
            let fresh = page(name, &log);
            tab.made(came(&fresh));
            assert_eq!(lines(&log), [format!("{name} show false"), format!("{name} load Blank")], "{name}");
            tab.lose();
        }
    }

    #[test]
    fn an_address_that_a_tab_was_opened_at_and_that_no_page_of_it_reached_is_where_the_tab_is() {
        let log = new_log();
        let tab = Tab::new(1, Load::Url("https://asked.example/".to_string()));
        tab.made(came(&page("p1", &log)));
        tab.lose();
        lines(&log);
        // The page that was made for the tab said nothing before its browser process ended (what it loads had not committed): the tab is where it was opened, and not a blank page that the layout would leave out. The address
        // may have been asked for once already, which is the cost of not losing the page; a browser that ends again and again is not made again for ever (`Mends`), and its pages are kept for the layout.
        tab.made(came(&page("p2", &log)));
        assert_eq!(lines(&log), ["p2 show false", "p2 load Url(\"https://asked.example/\")"]);
    }

    #[test]
    fn two_tabs_whose_browser_process_ends_twice_before_their_new_pages_say_anything_are_each_made_again_at_their_own_address_and_the_one_in_front_stays_in_front() {
        let log = new_log();
        let (tabs, ground, _first, _second) = two_standing(&log);
        let maker = Maker::new();
        for (round, (one, two)) in [("n1", "n2"), ("m1", "m2")].into_iter().enumerate() {
            ground.ended.set(true);
            assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()), "round {round}");
            lines(&log);
            let (new_one, new_two) = (page(one, &log), page(two, &log));
            assert_eq!(ground.answer(2 + 2 * round, came(&new_one)), Some(Event::Made { tab: 1 }), "round {round}");
            assert_eq!(ground.answer(3 + 2 * round, came(&new_two)), Some(Event::Made { tab: 2 }), "round {round}");
            assert_eq!(
                lines(&log),
                [format!("{one} show false"), format!("{one} load Url(\"https://one.example/a\")"), format!("{two} show false"), format!("{two} load Blank")],
                "round {round}: each tab is made again at its own address, hidden until the placing shows the one in front, and an address is never given to the other tab"
            );
            assert_eq!(tabs.place(1.0, standard(), &mut || maker.make()), Ok(()), "round {round}");
            assert_eq!(lines(&log), [format!("{one} fit 40,40 560x400 at 1"), format!("{one} show true"), format!("{two} show false")], "round {round}: the tab in front is still in front, and the tab behind stays hidden");
        }
        assert_eq!((ground.restarts.get(), maker.made.get()), (2, 0), "each end made the environment again once, and no surface was made for a page that is made again");
    }

    #[test]
    fn a_tab_that_has_no_page_or_is_let_go_of_is_left_as_it_is_and_one_that_waits_keeps_what_it_waits_with() {
        let log = new_log();
        let failed = Tab::new(1, Load::Blank);
        failed.made(Err("no".to_string()));
        failed.lose();
        assert!(matches!(&*failed.state.borrow(), State::Failed));
        let closed = Tab::new(2, Load::Blank);
        closed.close();
        closed.lose();
        assert!(matches!(&*closed.state.borrow(), State::Closed));
        let waiting = Tab::new(3, Load::Url("https://three.example/".to_string()));
        waiting.ask(Ask::Zoom(2.0));
        waiting.lose();
        assert!(waiting.is_creating());
        assert_eq!(waiting.made(came(&page("n3", &log))), Some(Event::Made { tab: 3 }));
        assert_eq!(lines(&log), ["n3 show false", "n3 load Url(\"https://three.example/\")", "n3 ask Zoom(2.0)"]);
    }

    #[test]
    fn a_page_that_is_made_again_is_zoomed_as_the_one_that_ended_was_and_one_that_was_never_zoomed_is_asked_nothing() {
        let log = new_log();
        let tab = Tab::new(1, Load::Blank);
        tab.made(came(&page("old", &log)));
        tab.ask(Ask::Zoom(1.25));
        tab.ask(Ask::Zoom(1.5));
        tab.ask(Ask::Go(Go::Reload));
        lines(&log);
        tab.lose();
        assert_eq!(tab.made(came(&page("new", &log))), Some(Event::Made { tab: 1 }));
        assert_eq!(
            lines(&log),
            ["old close", "new show false", "new load Blank", "new ask Zoom(1.5)"],
            "the window's zoom of the tab is what the new page is at, and it is the last that was asked; a reload is not asked again"
        );
        // And a second time, with no zoom asked of the page in between: it is still the zoom of the tab.
        tab.lose();
        tab.made(came(&page("newer", &log)));
        assert_eq!(lines(&log), ["new close", "newer show false", "newer load Blank", "newer ask Zoom(1.5)"]);
        let plain = Tab::new(2, Load::Blank);
        plain.made(came(&page("a", &log)));
        lines(&log);
        plain.lose();
        plain.made(came(&page("b", &log)));
        assert_eq!(lines(&log), ["a close", "b show false", "b load Blank"], "a tab that was never zoomed asks nothing of its new page");
    }

    #[test]
    fn a_tab_opens_the_inspector_of_its_page_and_one_with_no_page_or_a_page_that_refuses_cannot() {
        let (log, ground) = (new_log(), Rc::new(Ground::default()));
        let tabs = tabs_over(&ground);
        tabs.open(1, "https://example.com/").expect("opened");
        assert!(!tabs.inspect(1), "no page is made yet, so there is nothing to inspect");
        let first = page("p1", &log);
        ground.answer(0, came(&first));
        lines(&log);
        assert!(tabs.inspect(1));
        assert_eq!(lines(&log), ["p1 inspect"]);
        first.refuses.set(true);
        assert!(!tabs.inspect(1), "a page that refuses is no inspector, and the window says so");
        assert!(!tabs.inspect(9), "and a tab that is not open has none");
    }
}
