//! The system's web view of a tab: the calls that make a page, and the page itself once it is made. Nothing else of the Windows page names a web view's own objects but `runtime` (the environment), `pick` (the page's protocol of the
//! browser's tools), this file, `nav` (the calls that take a page somewhere, which it makes on this file's view) and `watch` (the handlers of what the page tells, which it adds to this file's view), and what they hand to the rest is
//! behind `Made` and `System` (`tabs`), so that what a tab does is a test with stand-ins.
//!
//! A page is a composition controller: the page is drawn into a visual that the window's composition gives (`layer`), and it is a controller of the browser that is made for a parent window (the system still asks
//! for an `HWND`, the window's own, although nothing of the page is drawn in it). The handler that the system calls back with it only turns what it was given into the answer that `tabs` waits for (`wire::tell`),
//! and keeps the objects in the page that it makes, never in the window.
//!
//! THE ENVIRONMENT IS MADE AGAIN WHERE ITS BROWSER PROCESS ENDS (row 17). The browser process ends every page of its environment and the environment itself, and every call on them is refused from then on (measured). A page says
//! it (`watch`), `Live` keeps what it said (`ended`), and `restart` makes the environment again in the way that the first was made, on the same folder and with the same options (a second environment on the folder with
//! other options is refused: `state`), which is what the window gave it to do (`remake`) and what the tabs ask for when they place their pages (`tabs`).

use super::super::model::TabId;
use super::super::{Event, Events, Go};
use super::chords::{self, Chords, Held, Press, Verdict};
use super::door;
use super::drops;
use super::find::{self, Looking, Search, Seeking};
use super::mouse::{Drag, Message, Pointed};
use super::nav::{self, Going, Whereabouts};
use super::pick::{Pick, Wv2};
use super::record::{Record, Wv2Scripts};
use super::runtime::{self, Runtime};
use super::state::Done;
use super::tabs::{Ask, Load, Made, System, Then};
use super::text;
use super::watch::Watching;
use super::wire;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_MOUSE_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_PHYSICAL_KEY_STATUS, ICoreWebView2, ICoreWebView2_2, ICoreWebView2_13, ICoreWebView2_28, ICoreWebView2AcceleratorKeyPressedEventArgs, ICoreWebView2CompositionController, ICoreWebView2CompositionController3,
    ICoreWebView2Controller, ICoreWebView2Controller3, ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler, ICoreWebView2Environment, ICoreWebView2Environment3, ICoreWebView2Environment15, ICoreWebView2Find, ICoreWebView2FindOptions, ICoreWebView2Profile2, ICoreWebView2Settings,
};
use webview2_com::{AcceleratorKeyPressedEventHandler, ClearBrowsingDataCompletedHandler, CreateCoreWebView2CompositionControllerCompletedHandler, CursorChangedEventHandler, FindMatchCountChangedEventHandler, FindStartCompletedHandler, FocusChangedEventHandler};
use windows::Win32::Foundation::{HWND, POINT};
use windows::core::{HSTRING, IUnknown, Interface, PCWSTR};

/// A page that has nothing to show yet: a page of the colour of the system's own, so that a new tab is not a white block in a dark window (the same words as the Mac's blank page).
pub(super) const BLANK: &str = "<!doctype html><meta charset=utf-8><meta name=color-scheme content=\"light dark\"><body style=\"background:Canvas\"></body>";

/// The zoom that the runtime is asked for when the window asks for `asked`. The runtime refuses 0 (`E_INVALIDARG`) and takes a factor out of 0.25 to 5 into that range a moment after it said yes (measured, 157.0.4341.60), so
/// the page is asked for what it will be: the Mac's `setPageZoom:` is given the same bounds. A number that is not one is the page as it is.
fn zoom_factor(asked: f64) -> f64 {
    if asked.is_finite() { asked.clamp(0.25, 5.0) } else { 1.0 }
}

/// The settings of a page that the tuning of it touches, so that what it does is a test with a stand-in.
pub(super) trait Tuning {
    /// The runtime's own ways of zooming a page (the wheel with the control key, the control key with the plus and minus keys, a pinch) are on, or off.
    fn zoom_control(&self, on: bool) -> Result<(), String>;
}

impl Tuning for ICoreWebView2Settings {
    fn zoom_control(&self, on: bool) -> Result<(), String> {
        // SAFETY: a call on an interface that is alive, from the thread that made it.
        unsafe { self.SetIsZoomControlEnabled(on) }.map_err(its("SetIsZoomControlEnabled"))
    }
}

/// What a page is told about the way that it is used, once, before anything is loaded in it. The window zooms it, in the steps that it has (`Ask::Zoom`), and says in the menu and the foot what the zoom is, so the runtime's
/// own ways of zooming are off: a page that one of them had zoomed would be at a zoom that the window does not say (measured: the zoom that the window asks for is the page's with them off, at each step of the window's
/// and at both ends). The user agent and the colour scheme are not touched: the runtime's own words say what a site of Windows is written for, and its scheme follows the system's.
fn tune(settings: &dyn Tuning) -> Result<(), String> {
    settings.zoom_control(false)
}

impl Looking for ICoreWebView2FindOptions {
    fn term(&self, text: &str) -> Result<(), String> {
        let text = HSTRING::from(text);
        // SAFETY: a call on an interface that is alive, from the thread that made it; the text is NUL-ended and outlives the call, which copies it.
        unsafe { self.SetFindTerm(PCWSTR(text.as_ptr())) }.map_err(its("SetFindTerm"))
    }

    fn case_matters(&self, on: bool) -> Result<(), String> {
        // SAFETY: as above, without the text.
        unsafe { self.SetIsCaseSensitive(on) }.map_err(its("SetIsCaseSensitive"))
    }

    fn whole_words_only(&self, on: bool) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.SetShouldMatchWord(on) }.map_err(its("SetShouldMatchWord"))
    }

    fn marks_every_match(&self, on: bool) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.SetShouldHighlightAllMatches(on) }.map_err(its("SetShouldHighlightAllMatches"))
    }

    fn own_bar(&self, shown: bool) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.SetSuppressDefaultFindDialog(!shown) }.map_err(its("SetSuppressDefaultFindDialog"))
    }
}

/// The runtime's find of a page (`find`): made at the first word that the window looks for, so that a page that is never searched has none, with the handler that tells how many matches there are.
struct Finder {
    find: ICoreWebView2Find,
    /// What makes the options of a search.
    environment: ICoreWebView2Environment15,
    /// The registration of the handler of the count, taken away when the page is let go of (`forget`).
    counting: i64,
    events: Arc<Events>,
    tab: TabId,
}

impl Finder {
    /// The find of `view`. Its count of matches is what the window is told (`Seeking::counted`): the runtime says it after each ask of a search, and when a new document ended the search. A runtime that has no find (it is
    /// an interface of its own, which a runtime older than the first that had it does not answer for) is told in words.
    fn make(view: &ICoreWebView2, tab: TabId, events: &Arc<Events>, seeking: &Rc<Seeking>) -> Result<Finder, String> {
        let view28: ICoreWebView2_28 = view.cast().map_err(its("the runtime's find of a page"))?;
        let view2: ICoreWebView2_2 = view.cast().map_err(its("the page's environment"))?;
        // SAFETY: calls on interfaces that are alive, from the thread that made them.
        let (find, environment) = unsafe { (view28.Find().map_err(its("Find"))?, view2.Environment().map_err(its("Environment"))?) };
        let environment: ICoreWebView2Environment15 = environment.cast().map_err(its("the runtime's options of a search"))?;
        let (told, seeking) = (events.clone(), seeking.clone());
        let handler = FindMatchCountChangedEventHandler::create(Box::new(move |sender, _| {
            wire::tell(&told, || {
                let mut count = 0;
                // SAFETY: a call on the runtime's own object, which the handler was given.
                unsafe { sender?.MatchCount(&mut count) }.ok()?;
                seeking.counted(count).map(|found| Event::Found { tab, found })
            })
        }));
        let mut counting = 0;
        // SAFETY: the handler is a live object that the call takes its own reference to; the registration is taken away in `forget`.
        unsafe { find.add_MatchCountChanged(&handler, &mut counting) }.map_err(its("add_MatchCountChanged"))?;
        Ok(Finder { find, environment, counting, events: events.clone(), tab })
    }

    /// The handler of the count is taken away: what the page says while it is let go of is not heard.
    fn forget(&self) {
        // SAFETY: a call on an interface that is alive, from the thread that made it.
        if let Err(why) = unsafe { self.find.remove_MatchCountChanged(self.counting) } {
            log::warn!("the count of the matches of tab {} was not let go of: {}", self.tab, runtime::words(&why));
        }
    }
}

impl Search for Finder {
    fn start(&self, term: &str) -> Result<(), String> {
        // SAFETY: a call on an interface that is alive, from the thread that made it.
        let options = unsafe { self.environment.CreateFindOptions() }.map_err(its("CreateFindOptions"))?;
        find::look(&options, term)?;
        let (told, tab) = (self.events.clone(), self.tab);
        // The runtime answers a start that it took with the count of the matches, which is `Finder::make`'s handler's to tell; one that it did not take is told here.
        let handler = FindStartCompletedHandler::create(Box::new(move |started| {
            wire::tell(&told, || {
                let why = started.err()?;
                log::warn!("the search in tab {tab} did not start: {}", runtime::words(&why));
                Some(Event::Found { tab, found: false })
            })
        }));
        // SAFETY: as above; the handler is a live object that the call takes its own reference to.
        unsafe { self.find.Start(&options, &handler) }.map_err(its("Start"))
    }

    fn next(&self) -> Result<(), String> {
        // SAFETY: a call on an interface that is alive, from the thread that made it.
        unsafe { self.find.FindNext() }.map_err(its("FindNext"))
    }

    fn previous(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.find.FindPrevious() }.map_err(its("FindPrevious"))
    }

    fn stop(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.find.Stop() }.map_err(its("Stop"))
    }
}

/// The controller's own word on the keyboard, kept for the door (`door`): the runtime has no call that says whether a controller has the keyboard, and tells when it takes it (`GotFocus`) and when it gives it up
/// (`LostFocus`). The handlers only write the flag (`door::held`), which a handler of the system may do as it can fail at nothing.
pub(super) struct Holding {
    controller: ICoreWebView2Controller,
    /// The window that the controller was made for, which is what the door's facts are asked by.
    window: isize,
    tab: TabId,
    /// The registrations of the two handlers, taken away when the page is let go of (`forget`).
    got: i64,
    lost: i64,
}

impl Holding {
    pub(super) fn make(controller: &ICoreWebView2Controller, tab: TabId) -> Result<Holding, String> {
        let mut parent = HWND::default();
        // SAFETY: calls on a controller that is alive, from the thread that made it.
        unsafe { controller.ParentWindow(&mut parent) }.map_err(its("ParentWindow"))?;
        let window = parent.0 as isize;
        let says = |has: bool| {
            FocusChangedEventHandler::create(Box::new(move |_, _| {
                door::held(window, tab, has);
                Ok(())
            }))
        };
        let (mut got, mut lost) = (0, 0);
        // SAFETY: each handler is a live object that the call takes its own reference to; the registrations are taken away in `forget`.
        unsafe { controller.add_GotFocus(&says(true), &mut got) }.map_err(its("add_GotFocus"))?;
        // SAFETY: as above.
        if let Err(why) = unsafe { controller.add_LostFocus(&says(false), &mut lost) } {
            // SAFETY: as above.
            let _ = unsafe { controller.remove_GotFocus(got) };
            return Err(its("add_LostFocus")(why));
        }
        Ok(Holding { controller: controller.clone(), window, tab, got, lost })
    }

    /// The handlers are taken away and the flag is down: what the page says while it is let go of is not heard, and a page that is gone has no keyboard.
    pub(super) fn forget(&self) {
        // SAFETY: calls on a controller that is alive, from the thread that made it.
        if let Err(why) = unsafe { self.controller.remove_GotFocus(self.got) }.and_then(|()| unsafe { self.controller.remove_LostFocus(self.lost) }) {
            log::warn!("the keyboard of tab {} was not let go of: {}", self.tab, runtime::words(&why));
        }
        door::held(self.window, self.tab, false);
    }
}

impl Drop for Holding {
    /// A page that is dropped with no `forget` (the browser process ended and took it) does not leave a flag that says it has the keyboard.
    fn drop(&mut self) {
        door::held(self.window, self.tab, false);
    }
}

/// The words of a refused call, with the name of the call.
pub(super) fn its(what: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |why| format!("{what}: {}", runtime::words(&why))
}

/// The system, as the tabs ask it for a page: the runtime's environment (which comes when it comes), and the window that the pages are made for.
pub(super) struct Live {
    /// The runtime that the pages are made in now: it is replaced when it is made again (`restart`).
    runtime: RefCell<Runtime>,
    /// The window's own handle (`HWND`), as the number that it is.
    window: isize,
    events: Arc<Events>,
    /// How the runtime is made again: the way that the window made the first (`restart`).
    remake: Box<dyn Fn() -> Result<Runtime, String>>,
    /// Set by a page when the browser process of its environment ended (`watch::on_died`): the pages and the environment are gone. Each environment has a flag of its own (`flag`), so that a page of one that ended, whose
    /// notice comes after the environment was made again, is not taken for the end of the new one.
    lost: RefCell<Rc<Cell<bool>>>,
}

impl Live {
    pub(super) fn new(runtime: Runtime, window: isize, events: Arc<Events>, remake: Box<dyn Fn() -> Result<Runtime, String>>) -> Live {
        Live { runtime: RefCell::new(runtime), window, events, remake, lost: RefCell::new(Rc::new(Cell::new(false))) }
    }

    /// The flag that a page that is asked for now is given: the one that the pages of the environment that there is set.
    fn flag(&self) -> Rc<Cell<bool>> {
        self.lost.borrow().clone()
    }
}

impl System for Live {
    /// The request waits for the environment if it has not come, and is made when it does (`Runtime::when_ready`: inside the system's handler of the environment).
    fn make(&self, tab: TabId, then: Then) {
        let (window, events, lost) = (self.window, self.events.clone(), self.flag());
        // The runtime is let go of by the borrow before it is asked: a request that the environment answers at once may ask for another.
        let runtime = self.runtime.borrow().clone();
        runtime.when_ready(move |environment| ask_for_a_page(environment, window, tab, &events, &lost, then));
    }

    fn ended(&self) -> bool {
        self.lost.borrow().get()
    }

    /// The environment is made again as the first was, on the same folder and with the same options (`state`), and it replaces the one whose browser process ended; the system gives it later (`Runtime`). The pages that were made in the
    /// old one have been let go of by the tabs, one by one, so nothing is left that holds it. The new environment has a flag of its own: what is told to the old one is no news of it. Where it cannot be made, the old one and its
    /// flag stay as they are.
    fn restart(&self) -> Result<(), String> {
        let runtime = (self.remake)()?;
        *self.runtime.borrow_mut() = runtime;
        *self.lost.borrow_mut() = Rc::new(Cell::new(false));
        Ok(())
    }
}

/// Asks the environment for a composition controller for `window`, for the page of `tab`. The answer is `then`'s, whichever way it comes (`ask_with`). `lost` is what the page sets when the browser process ends.
fn ask_for_a_page(environment: &ICoreWebView2Environment, window: isize, tab: TabId, events: &Arc<Events>, lost: &Rc<Cell<bool>>, then: Then) {
    match environment.cast::<ICoreWebView2Environment3>() {
        // SAFETY: the window is this program's own and stands for as long as its pages do; the handler is a live object that the call takes its own reference to, and the system calls it back on this thread.
        Ok(environment3) => ask_with(events, tab, lost, then, |handler| unsafe { environment3.CreateCoreWebView2CompositionController(HWND(window as *mut _), handler) }),
        Err(why) => {
            let words = format!("the runtime cannot make a page that is drawn into a visual: {}", runtime::words(&why));
            let _ = wire::tell(events, || then(Err(words)));
        }
    }
}

/// Makes the handler that the system is to call back with the page of `tab`, and gives it to `call`, which is the call to the system. The answer is `then`'s, whichever way it comes: through the handler that the
/// system calls, or here, where the system refuses the request (it calls no handler for a request that it refused).
fn ask_with(events: &Arc<Events>, tab: TabId, lost: &Rc<Cell<bool>>, then: Then, call: impl FnOnce(&ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler) -> windows::core::Result<()>) {
    let waiting = Rc::new(RefCell::new(Some(then)));
    let (handler_waiting, handler_events, handler_lost) = (waiting.clone(), events.clone(), lost.clone());
    let handler = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |made, controller| {
        wire::tell(&handler_events, || {
            let then = handler_waiting.borrow_mut().take()?;
            then(match (made, controller) {
                (Ok(()), Some(composition)) => Web::dress(composition, tab, handler_events.clone(), &handler_lost).map(|web| Rc::new(web) as Rc<dyn Made>),
                (Ok(()), None) => Err("the system made a page and gave none".to_string()),
                (Err(why), _) => Err(format!("the system did not make the page: {}", runtime::words(&why))),
            })
        })
    }));
    if let Err(why) = call(&handler) {
        let words = format!("the page was not asked for: {}", runtime::words(&why));
        let _ = wire::tell(events, || {
            let then = waiting.borrow_mut().take()?;
            then(Err(words))
        });
    }
}

/// A page that is made: the objects of its controller, which are the system's own.
pub(super) struct Web {
    /// The page's composition controller: what is drawn goes to the visual that it is hung on.
    composition: ICoreWebView2CompositionController,
    controller: ICoreWebView2Controller,
    /// The composition controller's third version, which has the calls of a drag (`drops`): none where the runtime is older than those calls (the page then takes no drops, and is a page all the same).
    drags: Option<ICoreWebView2CompositionController3>,
    /// The controller's scale and its own detection of it.
    scaled: ICoreWebView2Controller3,
    view: ICoreWebView2,
    /// Where what a callback of this page has to say is put (`wire::tell`).
    events: Arc<Events>,
    /// What the page remembers of where it was taken: the handlers of `watch` and the calls that load a page share it.
    going: Rc<RefCell<Going>>,
    /// The handlers of what the page tells (`watch`).
    watching: Watching,
    /// The number of the cursor that the page asks for now, which the handler of its changes of cursor keeps (`follow_cursor`): 0 until the page has asked for one.
    cursor: Rc<Cell<u32>>,
    /// The registration of that handler, until it is taken back when the page is closed; none where the system refused it (the page then shows no cursor of its own: the window's is the one that is seen over it).
    following: Cell<Option<i64>>,
    /// The registration of the handler of the page's keys (`follow_keys`), until it is taken back when the page is closed; none where the system refused it (the window's chords then work where the keyboard is the window's,
    /// and not while the page has it).
    keying: Cell<Option<i64>>,
    tab: TabId,
    /// What the page remembers of its search (`find`), which the handler of the runtime's count shares.
    seeking: Rc<Seeking>,
    /// The runtime's find of the page: none until the first word that the window looks for.
    finder: RefCell<Option<Rc<Finder>>>,
    /// What the controller says of the keyboard, for the door: none where the runtime would not take the handlers (the facts then say the page does not have it).
    holding: Option<Holding>,
    /// The scripts that run in the page's world of its own (the pick), and what that world says.
    pick: Pick,
    /// The record's script, in the page's own world, and what it says: nothing is put in the page until the person asks for a record (`Made::record`).
    record: Record,
}

impl Web {
    /// The window looks for `text` in the page (`find` decides whether that is a new search, or goes on from the last). The runtime's find is made at the first word, so a page that is told to take the marks away before it
    /// has been searched has none to ask. A search that cannot be made finds nothing, which the window is told (its strip says so), and the words of why come back for the log.
    fn look(&self, text: &str, backwards: bool) -> Result<(), String> {
        let kept = self.finder.borrow().clone();
        let finder = match kept {
            Some(finder) => Ok(Some(finder)),
            None if text.is_empty() => Ok(None),
            None => Finder::make(&self.view, self.tab, &self.events, &self.seeking).map(|made| {
                let finder = Rc::new(made);
                *self.finder.borrow_mut() = Some(finder.clone());
                Some(finder)
            }),
        };
        let asked = finder.and_then(|finder| match finder {
            Some(finder) => self.seeking.ask(finder.as_ref(), text, backwards),
            None => Ok(()),
        });
        if asked.is_err() && !text.is_empty() {
            let _ = wire::tell(&self.events, || Some(Event::Found { tab: self.tab, found: false }));
        }
        asked
    }

    /// The page of `tab` that the system gave. It is told that the scale is the window's (it is not left to find it from the screen: the surface and the page can never disagree), it is given its handlers before
    /// anything is loaded in it, and its changes of cursor and its keys are followed. A page that cannot be made ready is closed.
    fn dress(composition: ICoreWebView2CompositionController, tab: TabId, events: Arc<Events>, lost: &Rc<Cell<bool>>) -> Result<Web, String> {
        let controller: ICoreWebView2Controller = composition.cast().map_err(its("the page's controller"))?;
        let drags = match composition.cast::<ICoreWebView2CompositionController3>() {
            Ok(drags) => Some(drags),
            Err(why) => {
                log::warn!("the page takes no drops: {}", runtime::words(&why));
                None
            }
        };
        let going = Rc::new(RefCell::new(Going::default()));
        match Self::ready(&controller, tab, &events, &going, lost) {
            Ok((scaled, view, watching)) => {
                let cursor = Rc::new(Cell::new(0));
                let following = match follow_cursor(&composition, &cursor, &events) {
                    Ok(token) => Some(token),
                    Err(why) => {
                        // A page whose cursor cannot be followed is a page all the same: it is clicked and scrolled, and the window's own cursor is what is shown over it.
                        log::warn!("the page's cursor is not followed: {why}");
                        None
                    }
                };
                let keying = match follow_keys(&controller, &events, chords::held_now) {
                    Ok(token) => Some(token),
                    Err(why) => {
                        // A page whose keys cannot be followed is a page all the same: it is typed in, and the window's chords work where the keyboard is the window's, and not while the page has it.
                        log::warn!("the page's keys are not followed: {why}");
                        None
                    }
                };
                // The door's flag of the keyboard is no reason to go without the page.
                let holding = Holding::make(&controller, tab).map_err(|why| log::warn!("the keyboard of the page of tab {tab} is not followed: {why}")).ok();
                let pick = Pick::new(tab, Box::new(Wv2::new(view.clone(), events.clone())));
                let record = Record::new(tab, Box::new(Wv2Scripts::new(view.clone(), events.clone())));
                Ok(Web { composition, controller, drags, scaled, view, events, going, watching, tab, seeking: Rc::new(Seeking::default()), finder: RefCell::new(None), holding, cursor, following: Cell::new(following), keying: Cell::new(keying), pick, record })
            }
            Err(why) => {
                // SAFETY: the controller is a live object, and this thread made it.
                let _ = unsafe { controller.Close() };
                Err(why)
            }
        }
    }

    fn ready(controller: &ICoreWebView2Controller, tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>, lost: &Rc<Cell<bool>>) -> Result<(ICoreWebView2Controller3, ICoreWebView2, Watching), String> {
        let scaled: ICoreWebView2Controller3 = controller.cast().map_err(its("the page's scale"))?;
        // SAFETY: calls on interfaces that are alive, from the thread that made them.
        let view = unsafe {
            scaled.SetShouldDetectMonitorScaleChanges(false).map_err(its("SetShouldDetectMonitorScaleChanges"))?;
            controller.CoreWebView2().map_err(its("CoreWebView2"))?
        };
        // A setting that the runtime refuses leaves the page as the runtime has it, which is no reason to go without the page.
        // SAFETY: as above.
        if let Err(why) = unsafe { view.Settings() }.map_err(its("Settings")).and_then(|settings| tune(&settings)) {
            log::warn!("the page of tab {tab} was not tuned: {why}");
        }
        let watching = Watching::add(&view, tab, events, going, lost)?;
        Ok((scaled, view, watching))
    }
}

impl Made for Web {
    fn fit(&self, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Result<(), String> {
        // SAFETY: a call on an interface that is alive, from the thread that made it. The scale is set first, so that the size is taken in the scale that the page is drawn at.
        unsafe { self.scaled.SetRasterizationScale(scale) }.map_err(its("SetRasterizationScale"))?;
        // The page stands where the card is, from the card's corner: the input method's windows and the page's menus are put by it (`text`).
        text::stand(&self.controller, left, top, width, height)
    }

    fn moved(&self) -> Result<(), String> {
        text::moved(&self.controller)
    }

    fn show(&self, shown: bool) -> Result<(), String> {
        // SAFETY: a call on an interface that is alive, from the thread that made it.
        unsafe { self.controller.SetIsVisible(shown) }.map_err(its("SetIsVisible"))
    }

    fn root(&self, visual: &IUnknown) -> Result<(), String> {
        // SAFETY: as above; the visual is the surface's own, which stands for as long as the window's composition does.
        unsafe { self.composition.SetRootVisualTarget(visual) }.map_err(its("SetRootVisualTarget"))
    }

    fn focus(&self) -> Result<(), String> {
        // SAFETY: as above. The reason is PROGRAMMATIC, which is the window's own wish: `NEXT` and `PREVIOUS` are the Tab key's, and move the keyboard to the first or the last control of the page.
        unsafe { self.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) }.map_err(its("MoveFocus"))
    }

    fn address(&self) -> Whereabouts {
        self.going.borrow().whereabouts()
    }

    fn load(&self, load: &Load) -> Result<(), String> {
        match load {
            // The address is gone to as a later one that the tab is asked for is (`nav::go`), which is also what writes down that the page is bound for it until it says that it is at an address.
            Load::Url(url) => nav::go(&self.view, &self.going, &Go::Url(url.clone())),
            Load::Blank => {
                let text = HSTRING::from(BLANK);
                // The system names this page by a `data:` document and starts it as it starts any, so the handler of the starts must know that this one is the tab's own (`Going::asks_for_blank`).
                self.going.borrow_mut().asks_for_blank();
                // SAFETY: a call on an interface that is alive, from the thread that made it; the text is NUL-ended and outlives the call, which copies it.
                let loaded = unsafe { self.view.NavigateToString(PCWSTR(text.as_ptr())) }.map_err(its("NavigateToString"));
                if loaded.is_err() {
                    self.going.borrow_mut().blank_not_asked();
                }
                loaded
            }
        }
    }

    fn ask(&self, ask: &Ask) -> Result<(), String> {
        // Where a tab goes is `nav`'s, and what it looks for is `look`'s. What runs in it is the pick's: the script waits its turn there (`pick`), and how it ends is the log's. The zoom stays through a navigation (measured), so it is asked once.
        match ask {
            Ask::Go(to) => nav::go(&self.view, &self.going, to),
            // SAFETY: a call on an interface that is alive, from the thread that made it.
            Ask::Zoom(zoom) => unsafe { self.controller.SetZoomFactor(zoom_factor(*zoom)) }.map_err(its("SetZoomFactor")),
            Ask::Find { text, backwards } => self.look(text, *backwards),
            Ask::Script(source) => {
                self.pick.run(source);
                Ok(())
            }
        }
    }

    fn inspect(&self) -> Result<(), String> {
        // SAFETY: as above. The runtime makes a window of its own for the inspector, which is the person's to close.
        unsafe { self.view.OpenDevToolsWindow() }.map_err(its("OpenDevToolsWindow"))
    }

    /// The record's script is put in the page, or taken out of it: the one that is in is taken out first (`Record::start`).
    fn record(&self, script: Option<&str>) -> Result<(), String> {
        match script {
            Some(source) => self.record.start(source),
            None => {
                self.record.stop();
                Ok(())
            }
        }
    }

    fn recording(&self) -> bool {
        self.record.in_place()
    }

    fn clear_data(&self, done: Done) -> Result<(), String> {
        // The profile is the person's one, which every page of the environment shares; it is reached through a page (`ICoreWebView2_13`).
        let view: ICoreWebView2_13 = self.view.cast().map_err(its("the page's profile"))?;
        // SAFETY: calls on interfaces that are alive, from the thread that made them.
        let profile = unsafe { view.Profile() }.map_err(its("Profile"))?;
        let profile: ICoreWebView2Profile2 = profile.cast().map_err(its("the profile's clearing of what it kept"))?;
        let waiting = Rc::new(RefCell::new(Some(done)));
        let (handler_waiting, events) = (waiting.clone(), self.events.clone());
        let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |ended| {
            wire::tell(&events, || {
                let done = handler_waiting.borrow_mut().take()?;
                done(ended.map_err(|why| format!("the system did not clear what the pages kept: {}", runtime::words(&why))))
            })
        }));
        // SAFETY: as above; the handler is a live object that the call takes its own reference to.
        unsafe { profile.ClearBrowsingDataAll(&handler) }.map_err(its("ClearBrowsingDataAll"))
    }

    fn close(&self) {
        // The handlers are taken away first: what the page says while it closes is not heard.
        self.watching.stop();
        self.pick.close();
        self.record.close();
        if let Some(token) = self.following.take() {
            unfollow_cursor(&self.composition, token);
        }
        if let Some(token) = self.keying.take() {
            unfollow_keys(&self.controller, token);
        }
        if let Some(finder) = self.finder.borrow_mut().take() {
            finder.forget();
        }
        if let Some(holding) = &self.holding {
            holding.forget();
        }
        // SAFETY: as above. After this the controller answers every call with an error, and the objects are let go of with the page.
        if let Err(why) = unsafe { self.controller.Close() } {
            log::warn!("the page could not be closed: {}", runtime::words(&why));
        }
    }
}

impl Pointed for Web {
    fn mouse(&self, message: Message) -> Result<(), String> {
        send(&self.composition, message)
    }

    fn cursor(&self) -> u32 {
        self.cursor.get()
    }

    fn drag(&self, step: Drag<'_>) -> Result<u32, String> {
        drops::to_the_page(self.drags.as_ref(), step)
    }
}

/// The number of the cursor that the page asks for now: the system's own (`IDC_*`: the arrow is 32512, the text beam 32513, the hand 32649), or 0 where the page asks for a cursor of its own image, which the system
/// does not give out as a number.
fn cursor_id(composition: &ICoreWebView2CompositionController) -> Result<u32, String> {
    let mut id = 0_u32;
    // SAFETY: a call on an interface that is alive, from the thread that made it; the number is written to a place that is this function's.
    unsafe { composition.SystemCursorId(&mut id) }.map_err(its("SystemCursorId"))?;
    Ok(id)
}

/// Has the page's changes of cursor told: the page raises its event when the cursor that it asks for is another than it was (it does so only for a page that is sent the moves and the leave of the pointer, which
/// `mouse` does), and the handler reads the number of the new one at once, keeps it in `asked` and tells the window to draw again (`Event::Cursor`), where `Pointed::cursor` is asked. A number that cannot be read
/// leaves the one that was kept and says nothing. The answer is the registration, which `unfollow_cursor` takes back.
fn follow_cursor(composition: &ICoreWebView2CompositionController, asked: &Rc<Cell<u32>>, events: &Arc<Events>) -> Result<i64, String> {
    let (asked, events) = (asked.clone(), events.clone());
    // The page that changed its cursor is the handler's sender, so that the handler holds no reference to the page that holds it.
    let handler = CursorChangedEventHandler::create(Box::new(move |sender, _arguments| {
        wire::tell(&events, || match cursor_id(sender.as_ref()?) {
            Ok(id) => {
                asked.set(id);
                Some(Event::Cursor)
            }
            Err(why) => {
                log::warn!("the cursor that the page asks for was not read: {why}");
                None
            }
        })
    }));
    let mut token = 0_i64;
    // SAFETY: a call on an interface that is alive, from the thread that made it; the handler is a live object that the call takes its own reference to, and the registration is written to a place that is this function's.
    unsafe { composition.add_CursorChanged(&handler, &mut token) }.map_err(its("add_CursorChanged"))?;
    Ok(token)
}

/// Takes back the registration that `follow_cursor` gave. A refusal is told in the log and nothing else: the page is being closed.
fn unfollow_cursor(composition: &ICoreWebView2CompositionController, token: i64) {
    // SAFETY: a call on an interface that is alive, from the thread that made it; the registration is a number.
    if let Err(why) = unsafe { composition.remove_CursorChanged(token) } {
        log::warn!("the page's cursor could not be let go of: {}", runtime::words(&why));
    }
}

/// The key that the web view is handling, as plain numbers (`chords::Press`): none where the system cannot say one of them, and then the page has the key. `held` is given what the system says of the Alt key for this very
/// event, and answers the modifiers that are held.
fn read_press(arguments: &ICoreWebView2AcceleratorKeyPressedEventArgs, held: &impl Fn(bool) -> Held) -> Option<Press> {
    let (mut kind, mut vkey, mut status) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0_u32, COREWEBVIEW2_PHYSICAL_KEY_STATUS::default());
    // SAFETY: calls on an interface that is alive, from the thread that made it; each answer is written to a place that is this function's.
    unsafe {
        arguments.KeyEventKind(&mut kind).ok()?;
        arguments.VirtualKey(&mut vkey).ok()?;
        arguments.PhysicalKeyStatus(&mut status).ok()?;
    }
    Some(Press {
        vkey: u16::try_from(vkey).ok()?,
        scan: status.ScanCode,
        extended: status.IsExtendedKey.as_bool(),
        held: held(status.IsMenuKeyDown.as_bool()),
        // A key that is pressed with Alt is a system key (the kind that the system's own menu is opened by), and is one of the two kinds that go down.
        down: kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
        repeat: status.WasKeyDown.as_bool(),
    })
}

/// Has the page's keys told before the page has them (`AcceleratorKeyPressed`): the handler reads each key into numbers and judges whose it is (`chords`), and a key that is the window's or the browser's is marked handled, which
/// keeps it from the page, and is told to the window (`Event::Act`, `Event::Chord`; a key that comes up is marked and told nothing). A key that is the page's is left alone, and so is one that cannot be read or that the system will
/// not let be marked: the page has it, and the window is told nothing. The answer is the registration, which `unfollow_keys` takes back.
fn follow_keys(controller: &ICoreWebView2Controller, events: &Arc<Events>, held: impl Fn(bool) -> Held + 'static) -> Result<i64, String> {
    let events = events.clone();
    let mut taken = Chords::default();
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, arguments| {
        wire::tell(&events, || {
            let arguments = arguments.as_ref()?;
            let press = read_press(arguments, &held)?;
            let Verdict::Taken(event) = taken.judge(&press) else { return None };
            // SAFETY: a call on an interface that is alive, from the thread that made it.
            match unsafe { arguments.SetHandled(true) } {
                Ok(()) => event,
                Err(why) => {
                    log::warn!("a key of the page was not taken from it: {}", runtime::words(&why));
                    None
                }
            }
        })
    }));
    let mut token = 0_i64;
    // SAFETY: a call on an interface that is alive, from the thread that made it; the handler is a live object that the call takes its own reference to, and the registration is written to a place that is this function's.
    unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut token) }.map_err(its("add_AcceleratorKeyPressed"))?;
    Ok(token)
}

/// Takes back the registration that `follow_keys` gave. A refusal is told in the log and nothing else: the page is being closed.
fn unfollow_keys(controller: &ICoreWebView2Controller, token: i64) {
    // SAFETY: a call on an interface that is alive, from the thread that made it; the registration is a number.
    if let Err(why) = unsafe { controller.remove_AcceleratorKeyPressed(token) } {
        log::warn!("the page's keys could not be let go of: {}", runtime::words(&why));
    }
}

/// One message of the mouse is sent to the page through its composition controller: the page draws into a visual and has no window of its own that the system's mouse could reach, so what the person's hand does is
/// sent to it. The kinds are the numbers of the messages of Windows and the keys are their `MK_` bits (`mouse` says which), and the point is in the page's own pixels.
fn send(composition: &ICoreWebView2CompositionController, message: Message) -> Result<(), String> {
    let (kind, keys) = (COREWEBVIEW2_MOUSE_EVENT_KIND(message.kind), COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(message.keys as i32));
    // SAFETY: a call on an interface that is alive, from the thread that made it; the arguments are numbers, and the point is passed by value.
    unsafe { composition.SendMouseInput(kind, keys, message.data, POINT { x: message.at.0, y: message.at.1 }) }.map_err(its("SendMouseInput"))
}

#[cfg(test)]
mod tests {
    use super::super::super::model::ZOOM_STEPS;
    use super::super::stand_in;
    use super::*;
    use crate::browser::native::model::{Act, Stroke};
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::S_OK;
    use windows::core::HRESULT;

    /// What the tab was told by the system, in words: the page, or why there is none.
    type Heard = Rc<RefCell<Vec<Result<(), String>>>>;

    /// A `Then` that writes what it is answered in `heard`, and tells the window that it was.
    fn then_into(heard: &Heard) -> Then {
        let heard = heard.clone();
        Box::new(move |outcome| {
            heard.borrow_mut().push(outcome.map(|_| ()));
            Some(Event::Made { tab: 7 })
        })
    }

    /// `ask_with` over a system that takes the request and keeps the handler that it was given to call back.
    fn asked(events: &Arc<Events>, heard: &Heard) -> ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler {
        let kept = RefCell::new(None);
        ask_with(events, 7, &Rc::new(Cell::new(false)), then_into(heard), |handler| {
            *kept.borrow_mut() = Some(handler.clone());
            Ok(())
        });
        kept.into_inner().expect("the system was given a handler")
    }

    #[test]
    fn a_request_that_the_system_took_is_no_news_until_the_page_comes_and_a_failure_is_told_once() {
        let (events, mut woken) = stand_in::listening();
        let heard = Heard::default();
        let handler = asked(&events, &heard);
        assert!(heard.borrow().is_empty() && events.take().is_empty() && woken.try_recv().is_err(), "a request that was taken is no news");
        // SAFETY: the handler is a live object; this is the call that the system makes when the page is not made.
        let answered = unsafe { handler.Invoke(HRESULT(0x8007_139F_u32 as i32), None::<&ICoreWebView2CompositionController>) };
        assert!(answered.is_ok(), "what the handler answers is no failure of the system's call");
        let why = heard.borrow()[0].clone().expect_err("no page");
        assert!(why.contains("the system did not make the page") && why.contains("0x8007139f"), "{why}");
        assert_eq!(events.take(), [Event::Made { tab: 7 }], "what the tab says of the answer is what the window is told");
        assert!(woken.try_recv().is_ok(), "and it is woken");
        // SAFETY: as above.
        assert!(unsafe { handler.Invoke(S_OK, None::<&ICoreWebView2CompositionController>) }.is_ok());
        assert_eq!(heard.borrow().len(), 1, "an answer that comes a second time is answered to the system and to nobody else");
        assert!(events.take().is_empty());
    }

    #[test]
    fn no_failure_and_no_page_is_a_failure_in_words() {
        let (events, _woken) = stand_in::listening();
        let heard = Heard::default();
        let handler = asked(&events, &heard);
        // SAFETY: as above.
        assert!(unsafe { handler.Invoke(S_OK, None::<&ICoreWebView2CompositionController>) }.is_ok());
        assert_eq!(heard.borrow()[0], Err("the system made a page and gave none".to_string()));
    }

    #[test]
    fn a_request_that_the_system_refuses_is_answered_at_once_and_the_handler_has_nothing_left_to_say() {
        let (events, mut woken) = stand_in::listening();
        let heard = Heard::default();
        let kept = RefCell::new(None);
        ask_with(&events, 7, &Rc::new(Cell::new(false)), then_into(&heard), |handler| {
            *kept.borrow_mut() = Some(handler.clone());
            Err(windows::core::Error::from(HRESULT(0x8007_0057_u32 as i32)))
        });
        let why = heard.borrow()[0].clone().expect_err("refused");
        assert!(why.contains("the page was not asked for") && why.contains("0x80070057"), "{why}");
        assert_eq!(events.take().len(), 1);
        assert!(woken.try_recv().is_ok());
        let handler = kept.into_inner().expect("the system was given a handler");
        // SAFETY: as above.
        assert!(unsafe { handler.Invoke(HRESULT(0x8007_0057_u32 as i32), None::<&ICoreWebView2CompositionController>) }.is_ok());
        assert_eq!(heard.borrow().len(), 1, "a tab is answered once");
    }

    #[test]
    fn a_runtime_that_cannot_make_a_page_in_a_visual_answers_the_tab_at_once_with_a_failure() {
        let (environment, _released) = stand_in::environment("157.0.4341.60");
        let (events, _woken) = stand_in::listening();
        let heard = Heard::default();
        ask_for_a_page(&environment, 0, 7, &events, &Rc::new(Cell::new(false)), then_into(&heard));
        let why = heard.borrow()[0].clone().expect_err("no page");
        assert!(why.contains("cannot make a page that is drawn into a visual"), "{why}");
        assert_eq!(events.take().len(), 1, "the window is told what the tab says");
    }

    #[test]
    fn a_tab_that_panics_when_it_is_answered_is_the_end_of_the_web_view_and_never_reaches_the_system() {
        let (events, _woken) = stand_in::listening();
        let handler = {
            let kept = RefCell::new(None);
            ask_with(&events, 7, &Rc::new(Cell::new(false)), Box::new(|_| panic!("a tab that cannot take its page")), |handler| {
                *kept.borrow_mut() = Some(handler.clone());
                Ok(())
            });
            kept.into_inner().expect("the system was given a handler")
        };
        // SAFETY: as above.
        let answered = unsafe { handler.Invoke(S_OK, None::<&ICoreWebView2CompositionController>) };
        assert!(answered.is_ok(), "a panic does not cross into the system");
        match events.take().as_slice() {
            [Event::Down { why }] => assert!(why.contains("panicked") && why.contains("a tab that cannot take its page"), "{why}"),
            other => panic!("the end of the web view is told once: {other:?}"),
        }
    }

    /// A live system over a runtime that never gives its environment, and a way to make the runtime again that counts how often it is used (and says no where it is told to).
    fn live_with(made_again: &Rc<Cell<u32>>, refuses: bool) -> (Live, Runtime) {
        let (events, _woken) = stand_in::listening();
        let (counted, first) = (made_again.clone(), Runtime::waiting());
        let remake: Box<dyn Fn() -> Result<Runtime, String>> = Box::new(move || {
            counted.set(counted.get() + 1);
            if refuses { Err("the system said 0x80070057".to_string()) } else { Ok(Runtime::waiting()) }
        });
        (Live::new(first.clone(), 0, events, remake), first)
    }

    #[test]
    fn a_system_whose_browser_process_ended_is_made_again_in_a_new_environment_and_asks_that_one() {
        let made_again = Rc::new(Cell::new(0));
        let (live, first) = live_with(&made_again, false);
        assert!(!live.ended(), "nothing has ended");
        live.make(1, Box::new(|_| None));
        assert_eq!(first.pending(), 1, "a request waits for the environment of the runtime that was made first");
        live.flag().set(true);
        assert!(live.ended(), "a page said that the browser process ended");
        assert_eq!(live.restart(), Ok(()));
        assert!(!live.ended(), "the environment is a new one, whose browser process has not ended");
        assert_eq!(made_again.get(), 1);
        live.make(2, Box::new(|_| None));
        assert_eq!(first.pending(), 1, "the old environment is asked for nothing more");
        assert_eq!(live.runtime.borrow().pending(), 1, "the request waits for the new one");
    }

    #[test]
    fn an_environment_that_cannot_be_made_again_leaves_the_old_one_and_what_was_lost_as_they_were() {
        let made_again = Rc::new(Cell::new(0));
        let (live, first) = live_with(&made_again, true);
        let lost = live.flag();
        lost.set(true);
        assert_eq!(live.restart(), Err("the system said 0x80070057".to_string()));
        assert!(live.ended(), "the browser process is still gone");
        assert!(Rc::ptr_eq(&lost, &live.flag()), "and the pages that are asked for tell to the flag of the environment that is still there");
        live.make(1, Box::new(|_| None));
        assert_eq!(first.pending(), 1, "no new environment was put in place of the old");
        assert_eq!(made_again.get(), 1);
    }

    #[test]
    fn a_death_that_a_page_of_the_old_environment_tells_after_the_environment_was_made_again_is_not_the_new_ones() {
        let made_again = Rc::new(Cell::new(0));
        let (live, _first) = live_with(&made_again, false);
        let old = live.flag();
        assert!(Rc::ptr_eq(&old, &live.flag()), "the pages of one environment tell their deaths to one flag");
        old.set(true);
        assert!(live.ended(), "a page of the first environment said that its browser process ended");
        assert_eq!(live.restart(), Ok(()));
        assert!(!live.ended(), "the environment is a new one, whose browser process has not ended");
        assert!(!Rc::ptr_eq(&old, &live.flag()), "the pages that are asked of it tell to a flag of its own");
        // Every page of the environment that ended says so, each in a message of its own, and one that was on its way when the pages were let go of may still come: it is the old environment's.
        old.set(true);
        assert!(!live.ended(), "what a page of the old environment says is nothing of the new one, which is not made a third time for it");
        live.flag().set(true);
        assert!(live.ended(), "a page of the new environment that says it is heard");
        assert_eq!(live.restart(), Ok(()));
        assert_eq!(made_again.get(), 2, "once for each end of an environment, and no more");
        assert!(!live.ended());
    }

    #[test]
    fn a_message_of_the_mouse_reaches_the_controller_with_its_kind_keys_data_and_point_each_in_its_place() {
        let (composition, seen) = stand_in::composition();
        send(&composition, Message { kind: 522, keys: 0x4 | 0x8, data: (-120_i32) as u32, at: (-5, 300) }).expect("the controller takes it");
        send(&composition, Message { kind: 513, keys: 0x1, data: 0, at: (75, 50) }).expect("the controller takes it");
        send(&composition, Message { kind: 523, keys: 0x20, data: 1, at: (0, 0) }).expect("the controller takes it");
        assert_eq!(*seen.mouse.lock().expect("the stand-in's list"), [(522, 0xc, 0xFFFF_FF88, -5, 300), (513, 0x1, 0, 75, 50), (523, 0x20, 1, 0, 0)], "kind, keys, data, x, y: a wheel with Shift and Control, a press of the left button, the Back button");
    }

    #[test]
    fn a_controller_that_refuses_the_mouse_says_so_in_words_with_the_name_of_the_call() {
        let (composition, seen) = stand_in::composition();
        seen.refuses.store(true, Ordering::Relaxed);
        let why = send(&composition, Message { kind: 512, keys: 0, data: 0, at: (1, 1) }).expect_err("refused");
        assert!(why.starts_with("SendMouseInput: "), "{why}");
        assert_eq!(seen.mouse.lock().expect("the stand-in's list").len(), 1, "the call was made");
    }

    /// A page's controller that is followed for its cursor, the number that the handler keeps, and the window's queue with the wakes it is given.
    fn followed() -> (ICoreWebView2CompositionController, Rc<stand_in::Controlled>, Rc<Cell<u32>>, Arc<Events>, i64) {
        let (composition, seen) = stand_in::composition();
        // The wakes are read by no one here (the queue ignores a window that is gone): the test of the wakes makes its own.
        let (events, _woken) = stand_in::listening();
        let asked = Rc::new(Cell::new(0));
        let token = follow_cursor(&composition, &asked, &events).expect("the controller takes the handler");
        (composition, seen, asked, events, token)
    }

    #[test]
    fn the_handler_of_the_cursor_is_registered_with_the_controller_and_taken_back_with_the_registration_that_it_was_given() {
        let (composition, seen, asked, events, token) = followed();
        assert_eq!(token, stand_in::FIRST_REGISTRATION, "the registration is the number that the system answered");
        assert_eq!(seen.listener.borrow().as_ref().map(|(held, _)| *held), Some(token), "the controller holds the handler under it");
        assert_eq!(asked.get(), 0, "no cursor is asked for until the page changes it");
        unfollow_cursor(&composition, token);
        assert_eq!(*seen.taken_back.lock().expect("the stand-in's list"), [token], "that registration, and no other, was taken back");
        assert!(seen.listener.borrow().is_none(), "and the controller holds the handler no more");
        assert!(seen.ask_for(&composition, 32649).is_none(), "the page's next change is raised to nobody");
        assert_eq!((asked.get(), events.take()), (0, Vec::new()), "and the window hears of none");
    }

    #[test]
    fn a_change_of_cursor_is_read_at_once_kept_and_told_to_the_window_each_time() {
        let (composition, seen, asked, events, _token) = followed();
        // The hand, the text beam, a cursor of the page's own image (the system gives no number for it), the arrow again.
        for id in [32649, 32513, 0, 32512] {
            let answered = seen.ask_for(&composition, id).expect("the handler is registered, so it is called");
            assert!(answered.is_ok(), "what the handler answers is no failure of the system's own call");
            assert_eq!(asked.get(), id, "the number that the controller says now is the one that is kept");
            assert_eq!(events.take(), [Event::Cursor], "one event for each change");
        }
    }

    #[test]
    fn a_change_that_wakes_the_window_is_one_wake_and_one_that_cannot_be_read_is_none() {
        let (composition, seen) = stand_in::composition();
        let (events, mut woken) = stand_in::listening();
        let asked = Rc::new(Cell::new(0));
        follow_cursor(&composition, &asked, &events).expect("the controller takes the handler");
        assert!(woken.try_recv().is_err(), "following wakes nobody");
        seen.ask_for(&composition, 32649);
        assert!(woken.try_recv().is_ok(), "the window is woken to draw again");
        assert!(woken.try_recv().is_err(), "once");
        assert_eq!(events.take(), [Event::Cursor]);
        seen.cursor_unreadable.store(true, Ordering::Relaxed);
        let answered = seen.ask_for(&composition, 32513).expect("the handler is called");
        assert!(answered.is_ok(), "the system is answered that all is well, whatever the handler could read");
        assert_eq!(asked.get(), 32649, "the cursor that was kept stays");
        assert_eq!(events.take(), [], "the window is told nothing");
        assert!(woken.try_recv().is_err(), "and is not woken");
    }

    #[test]
    fn a_change_that_names_no_page_is_nothing_to_read() {
        let (_composition, seen, asked, events, _token) = followed();
        let handler = seen.listener.borrow().as_ref().map(|(_, handler)| handler.clone()).expect("the handler is registered");
        seen.cursor.store(32649, Ordering::Relaxed);
        // SAFETY: the handler is a live object; this is the call that the system makes, with no sender.
        let answered = unsafe { handler.Invoke(None::<&ICoreWebView2CompositionController>, None::<&windows::core::IUnknown>) };
        assert!(answered.is_ok());
        assert_eq!((asked.get(), events.take()), (0, Vec::new()), "no controller was named, so none was read, and the window is told nothing");
    }

    #[test]
    fn a_controller_that_refuses_the_handler_says_so_in_words_with_the_name_of_the_call_and_keeps_none() {
        let (composition, seen) = stand_in::composition();
        let (events, _woken) = stand_in::listening();
        seen.listening_refused.store(true, Ordering::Relaxed);
        let why = follow_cursor(&composition, &Rc::new(Cell::new(0)), &events).expect_err("refused");
        assert!(why.starts_with("add_CursorChanged: "), "{why}");
        assert!(seen.listener.borrow().is_none(), "no handler was kept");
    }

    #[test]
    fn a_registration_that_the_controller_does_not_know_is_refused_and_does_not_take_back_the_one_that_it_has() {
        let (composition, seen, _asked, _events, token) = followed();
        unfollow_cursor(&composition, token + 1);
        assert_eq!(*seen.taken_back.lock().expect("the stand-in's list"), [token + 1], "the call was made, with the number that it was given");
        assert!(seen.listener.borrow().is_some(), "and the registration that the controller has is the one that stands");
    }

    #[test]
    fn the_number_of_the_cursor_is_what_the_controller_says_and_a_controller_that_cannot_say_it_is_told_in_words() {
        let (composition, seen) = stand_in::composition();
        seen.cursor.store(32649, Ordering::Relaxed);
        assert_eq!(cursor_id(&composition), Ok(32649));
        seen.cursor_unreadable.store(true, Ordering::Relaxed);
        let why = cursor_id(&composition).expect_err("unreadable");
        assert!(why.starts_with("SystemCursorId: "), "{why}");
    }

    /// A page's controller that is followed for its keys: what it was told, the modifiers that the handler is to read as held (a test sets them) and the answer that it was given for the Alt key of the last event, and the
    /// window's queue with the wakes it is given.
    struct Keyed {
        controller: ICoreWebView2Controller,
        seen: Rc<stand_in::Keyed>,
        held: Rc<Cell<Held>>,
        menu: Rc<Cell<Option<bool>>>,
        events: Arc<Events>,
        woken: futures::channel::mpsc::UnboundedReceiver<()>,
        token: i64,
    }

    fn keyed() -> Keyed {
        let (controller, seen) = stand_in::controller();
        let (events, woken) = stand_in::listening();
        let (held, menu) = (Rc::new(Cell::new(Held::default())), Rc::new(Cell::new(None)));
        let reads = (held.clone(), menu.clone());
        let token = follow_keys(&controller, &events, move |menu_down| {
            reads.1.set(Some(menu_down));
            reads.0.get()
        })
        .expect("the controller takes the handler");
        Keyed { controller, seen, held, menu, events, woken, token }
    }

    impl Keyed {
        /// The system raises the key that `key` says, with the modifiers `held`; whether the handler kept it from the page, and what the window was told.
        fn press(&self, key: stand_in::Pressed, held: Held) -> (bool, Vec<Event>) {
            self.held.set(held);
            let key = Rc::new(key);
            let arguments = stand_in::key_args(&key);
            let answered = self.seen.raise(&self.controller, &arguments).expect("the handler is registered, so it is called");
            assert!(answered.is_ok(), "what the handler answers is no failure of the system's own call");
            (key.handled.get(), self.events.take())
        }
    }

    fn key(kind: i32, vkey: u32) -> stand_in::Pressed {
        stand_in::Pressed { kind, vkey, ..Default::default() }
    }

    const CTRL_SHIFT: Held = Held { ctrl: true, shift: true, alt: false, win: false };
    const CTRL: Held = Held { ctrl: true, shift: false, alt: false, win: false };

    #[test]
    fn the_handler_of_the_keys_is_registered_with_the_controller_and_taken_back_with_the_registration_that_it_was_given() {
        let keyed = keyed();
        assert_eq!(keyed.token, stand_in::FIRST_REGISTRATION, "the registration is the number that the system answered");
        assert_eq!(keyed.seen.listener.borrow().as_ref().map(|(held, _)| *held), Some(keyed.token), "the controller holds the handler under it");
        unfollow_keys(&keyed.controller, keyed.token);
        assert_eq!(*keyed.seen.taken_back.lock().expect("the stand-in's list"), [keyed.token], "that registration, and no other, was taken back");
        assert!(keyed.seen.listener.borrow().is_none(), "and the controller holds the handler no more");
        let pressed = Rc::new(key(0, 0x54));
        assert!(keyed.seen.raise(&keyed.controller, &stand_in::key_args(&pressed)).is_none(), "the page's next key is raised to nobody");
        assert!(!pressed.handled.get() && keyed.events.take().is_empty());
    }

    #[test]
    fn a_chord_of_the_window_is_kept_from_the_page_and_told_and_so_is_its_release_but_that_is_told_to_nobody() {
        let mut keyed = keyed();
        let (kept, told) = keyed.press(key(0, 0x54), CTRL_SHIFT);
        assert!(kept, "the page is not given the key");
        assert_eq!(told, [Event::Chord(Stroke { key: "t".to_string(), ctrl: true, alt: false, shift: true })], "the window is told the chord, as it is named for its keymap");
        assert!(keyed.woken.try_recv().is_ok(), "and is woken to run it");
        let (kept, told) = keyed.press(key(1, 0x54), CTRL_SHIFT);
        assert!(kept && told.is_empty(), "the page does not hear the key come up either, and the window has nothing to run for it");
        assert!(keyed.woken.try_recv().is_err(), "once");
    }

    #[test]
    fn a_key_of_the_page_is_left_to_it_and_the_window_is_told_nothing() {
        let mut keyed = keyed();
        // A letter, copy, a site's own shortcut (Ctrl+K), Escape, a letter that comes up, and a modifier by itself.
        for (pressed, held) in [(key(0, 0x41), Held::default()), (key(0, 0x43), CTRL), (key(0, 0x4B), CTRL), (key(0, 0x1B), Held::default()), (key(1, 0x41), Held::default()), (key(0, 0x10), CTRL_SHIFT)] {
            let (kept, told) = keyed.press(pressed, held);
            assert!(!kept && told.is_empty(), "{held:?}");
        }
        assert!(keyed.woken.try_recv().is_err(), "the window is not woken for what is typed in a page");
    }

    #[test]
    fn a_key_of_the_browser_is_kept_from_the_page_and_told_as_what_the_browser_does_and_a_held_one_is_done_once() {
        let keyed = keyed();
        assert_eq!(keyed.press(key(0, 0x4C), CTRL), (true, vec![Event::Act(Act::Address)]));
        assert_eq!(keyed.press(key(0, 0x52), CTRL), (true, vec![Event::Act(Act::Reload)]));
        let held = stand_in::Pressed { was_down: true, ..key(0, 0x52) };
        assert_eq!(keyed.press(held, CTRL), (true, Vec::new()), "a key that is held is a repeat: kept from the page, and reload is not done again");
        assert_eq!(keyed.press(key(1, 0x52), CTRL), (true, Vec::new()));
    }

    #[test]
    fn a_key_pressed_with_alt_is_a_system_key_and_the_handler_is_told_that_the_alt_key_is_down_for_it() {
        let keyed = keyed();
        let alt_left = stand_in::Pressed { menu: true, ..key(2, 0x25) };
        // The held state of the keyboard that the test gives has no Alt in it: the Alt key of the event itself is what the handler asks it with.
        assert_eq!(keyed.press(alt_left, Held { alt: true, ..Held::default() }), (true, vec![Event::Chord(Stroke { key: "left".to_string(), ctrl: false, alt: true, shift: false })]));
        assert_eq!(keyed.menu.get(), Some(true));
        assert_eq!(keyed.press(key(0, 0x25), Held::default()), (false, Vec::new()), "an arrow by itself is the page's");
        assert_eq!(keyed.menu.get(), Some(false));
    }

    #[test]
    fn a_key_that_the_system_will_not_let_be_marked_is_the_pages_and_the_window_is_told_nothing_of_it() {
        let keyed = keyed();
        let refused = stand_in::Pressed { refuses: true, ..key(0, 0x54) };
        let refused = Rc::new(refused);
        let arguments = stand_in::key_args(&refused);
        keyed.held.set(CTRL_SHIFT);
        let answered = keyed.seen.raise(&keyed.controller, &arguments).expect("the handler is called");
        assert!(answered.is_ok(), "the system is answered that all is well");
        assert_eq!((refused.marked.get(), refused.handled.get()), (1, false), "the handler asked, and the key was not marked");
        assert!(keyed.events.take().is_empty(), "the page has the key, so the window must not run it as well");
    }

    #[test]
    fn a_key_that_cannot_be_read_is_the_pages_and_so_is_a_call_with_no_arguments() {
        let keyed = keyed();
        let unreadable = Rc::new(stand_in::Pressed { unreadable: true, ..key(0, 0x54) });
        keyed.held.set(CTRL_SHIFT);
        let answered = keyed.seen.raise(&keyed.controller, &stand_in::key_args(&unreadable)).expect("the handler is called");
        assert!(answered.is_ok());
        assert_eq!((unreadable.marked.get(), unreadable.handled.get(), keyed.events.take().len()), (0, false, 0));
        let handler = keyed.seen.listener.borrow().as_ref().map(|(_, handler)| handler.clone()).expect("the handler is registered");
        // SAFETY: the handler is a live object; this is the call that the system makes, with no sender and no arguments.
        let answered = unsafe { handler.Invoke(None::<&ICoreWebView2Controller>, None::<&ICoreWebView2AcceleratorKeyPressedEventArgs>) };
        assert!(answered.is_ok());
        assert!(keyed.events.take().is_empty());
    }

    #[test]
    fn a_controller_that_refuses_the_handler_of_the_keys_says_so_in_words_with_the_name_of_the_call_and_keeps_none() {
        let (controller, seen) = stand_in::controller();
        let (events, _woken) = stand_in::listening();
        seen.listening_refused.store(true, Ordering::Relaxed);
        let why = follow_keys(&controller, &events, |_| Held::default()).expect_err("refused");
        assert!(why.starts_with("add_AcceleratorKeyPressed: "), "{why}");
        assert!(seen.listener.borrow().is_none(), "no handler was kept");
    }

    #[test]
    fn a_registration_of_the_keys_that_the_controller_does_not_know_is_refused_and_does_not_take_back_the_one_that_it_has() {
        let keyed = keyed();
        unfollow_keys(&keyed.controller, keyed.token + 1);
        assert_eq!(*keyed.seen.taken_back.lock().expect("the stand-in's list"), [keyed.token + 1], "the call was made, with the number that it was given");
        assert!(keyed.seen.listener.borrow().is_some(), "and the registration that the controller has is the one that stands");
    }

    #[test]
    fn the_blank_page_is_the_one_that_the_mac_shows() {
        // The words are the same as `macos.rs`'s, so that a new tab looks the same on both: a page of the colour of the system's own, in the light and in the dark, and no script in it.
        let mac = include_str!("../macos.rs");
        let line = mac.lines().find(|line| line.starts_with("const BLANK: &str = ")).expect("the Mac's file says what its blank page is");
        assert!(line.contains(&format!("{BLANK:?}")), "{line}");
        assert!(!BLANK.contains("<script"), "{BLANK}");
    }

    #[test]
    fn a_zoom_is_asked_of_the_runtime_as_it_takes_it() {
        // Measured with the runtime (157.0.4341.60): it refuses 0 (`E_INVALIDARG`), and a 0.1 that it said yes to was 0.25 a moment after, as a 10 was 5. The Mac's `setPageZoom:` is given the same bounds.
        for step in ZOOM_STEPS {
            assert_eq!(zoom_factor(step), step, "a step of the window's is asked as it is");
        }
        assert_eq!([zoom_factor(0.0), zoom_factor(-2.0), zoom_factor(0.1), zoom_factor(10.0), zoom_factor(5.0), zoom_factor(0.25)], [0.25, 0.25, 0.25, 5.0, 5.0, 0.25]);
        assert_eq!([zoom_factor(f64::NAN), zoom_factor(f64::INFINITY), zoom_factor(f64::NEG_INFINITY)], [1.0, 1.0, 1.0], "a number that is not one leaves the page as it is");
    }

    /// The settings of a page, which write what they are asked and refuse where they are told to.
    #[derive(Default)]
    struct Knobs {
        said: RefCell<Vec<String>>,
        refuses: Cell<bool>,
    }

    impl Tuning for Knobs {
        fn zoom_control(&self, on: bool) -> Result<(), String> {
            self.said.borrow_mut().push(format!("zoom_control {on}"));
            if self.refuses.get() { Err("the settings are gone".to_string()) } else { Ok(()) }
        }
    }

    #[test]
    fn the_runtimes_own_ways_of_zooming_are_off_so_that_a_page_is_zoomed_by_the_window_alone() {
        let knobs = Knobs::default();
        assert_eq!(tune(&knobs), Ok(()));
        assert_eq!(knobs.said.borrow().as_slice(), ["zoom_control false"], "the wheel with the control key and the keys of the runtime would zoom a page that the window then says is at another zoom");
        knobs.refuses.set(true);
        let why = tune(&knobs).expect_err("a refused setting is told in words");
        assert!(why.contains("the settings are gone"), "{why}");
    }

    #[test]
    fn the_page_keeps_the_runtimes_own_user_agent_and_colour_scheme() {
        // The Mac's web view says that it is Safari's (`SAFARI`), which has no twin on Windows: a site of Windows is written for the runtime's own words (Edge's, on Chrome's: measured), and the runtime's colour scheme
        // follows the system's, as the blank page's `Canvas` follows it in turn (measured: white in a light system, near black in a dark one). Nothing of this folder sets either.
        let (set_agent, set_scheme) = (["Set", "UserAgent"].concat(), ["Set", "PreferredColorScheme"].concat());
        for (name, text) in [
            ("web.rs", include_str!("web.rs")),
            ("watch.rs", include_str!("watch.rs")),
            ("nav.rs", include_str!("nav.rs")),
            ("read.rs", include_str!("read.rs")),
            ("tabs.rs", include_str!("tabs.rs")),
            ("runtime.rs", include_str!("runtime.rs")),
            ("state.rs", include_str!("state.rs")),
            ("mod.rs", include_str!("mod.rs")),
        ] {
            let code = text.split("\n#[cfg(test)]\nmod tests").next().unwrap_or_default();
            assert!(!code.contains(&set_agent) && !code.contains("ApplicationNameForUserAgent") && !code.contains("--user-agent"), "{name} sets a user agent");
            assert!(!code.contains(&set_scheme), "{name} sets a colour scheme");
        }
    }
}
