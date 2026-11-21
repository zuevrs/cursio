//! The system's web view of a tab: the calls that make a page, and the page itself once it is made. Nothing else of the Windows page names a web view's own objects but `runtime` (the environment) and this
//! file, and what they hand to the rest is behind `Made` and `System` (`tabs`), so that what a tab does is a test with stand-ins.
//!
//! A page is a composition controller: the page is drawn into a visual that the window's composition gives (`layer`), and it is a controller of the browser that is made for a parent window (the system still asks
//! for an `HWND`, the window's own, although nothing of the page is drawn in it). The handler that the system calls back with it only turns what it was given into the answer that `tabs` waits for (`wire::tell`),
//! and keeps the objects in the page that it makes, never in the window.

use super::super::Events;
use super::mouse::{Message, Pointed};
use super::runtime::{self, Runtime};
use super::state::Done;
use super::tabs::{Ask, Load, Made, System, Then};
use super::wire;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOUSE_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, ICoreWebView2, ICoreWebView2_13, ICoreWebView2CompositionController, ICoreWebView2Controller,
    ICoreWebView2Controller3, ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler, ICoreWebView2Environment, ICoreWebView2Environment3, ICoreWebView2Profile2,
};
use webview2_com::{ClearBrowsingDataCompletedHandler, CreateCoreWebView2CompositionControllerCompletedHandler};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::core::{HSTRING, IUnknown, Interface, PCWSTR};

/// A page that has nothing to show yet: a page of the colour of the system's own, so that a new tab is not a white block in a dark window (the same words as the Mac's blank page).
pub(super) const BLANK: &str = "<!doctype html><meta charset=utf-8><meta name=color-scheme content=\"light dark\"><body style=\"background:Canvas\"></body>";

/// The words of a refused call, with the name of the call.
fn its(what: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |why| format!("{what}: {}", runtime::words(&why))
}

/// The system, as the tabs ask it for a page: the runtime's environment (which comes when it comes), and the window that the pages are made for.
pub(super) struct Live {
    runtime: Runtime,
    /// The window's own handle (`HWND`), as the number that it is.
    window: isize,
    events: Arc<Events>,
}

impl Live {
    pub(super) fn new(runtime: Runtime, window: isize, events: Arc<Events>) -> Live {
        Live { runtime, window, events }
    }
}

impl System for Live {
    /// The request waits for the environment if it has not come, and is made when it does (`Runtime::when_ready`: inside the system's handler of the environment).
    fn make(&self, then: Then) {
        let (window, events) = (self.window, self.events.clone());
        self.runtime.when_ready(move |environment| ask_for_a_page(environment, window, &events, then));
    }
}

/// Asks the environment for a composition controller for `window`. The answer is `then`'s, whichever way it comes (`ask_with`).
fn ask_for_a_page(environment: &ICoreWebView2Environment, window: isize, events: &Arc<Events>, then: Then) {
    match environment.cast::<ICoreWebView2Environment3>() {
        // SAFETY: the window is this program's own and stands for as long as its pages do; the handler is a live object that the call takes its own reference to, and the system calls it back on this thread.
        Ok(environment3) => ask_with(events, then, |handler| unsafe { environment3.CreateCoreWebView2CompositionController(HWND(window as *mut _), handler) }),
        Err(why) => {
            let words = format!("the runtime cannot make a page that is drawn into a visual: {}", runtime::words(&why));
            let _ = wire::tell(events, || then(Err(words)));
        }
    }
}

/// Makes the handler that the system is to call back with the page, and gives it to `call`, which is the call to the system. The answer is `then`'s, whichever way it comes: through the handler that the system
/// calls, or here, where the system refuses the request (it calls no handler for a request that it refused).
fn ask_with(events: &Arc<Events>, then: Then, call: impl FnOnce(&ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler) -> windows::core::Result<()>) {
    let waiting = Rc::new(RefCell::new(Some(then)));
    let (handler_waiting, handler_events) = (waiting.clone(), events.clone());
    let handler = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |made, controller| {
        wire::tell(&handler_events, || {
            let then = handler_waiting.borrow_mut().take()?;
            then(match (made, controller) {
                (Ok(()), Some(composition)) => Web::dress(composition, handler_events.clone()).map(|web| Rc::new(web) as Rc<dyn Made>),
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
    /// The controller's scale and its own detection of it.
    scaled: ICoreWebView2Controller3,
    view: ICoreWebView2,
    /// Where what a callback of this page has to say is put (`wire::tell`).
    events: Arc<Events>,
}

impl Web {
    /// The page that the system gave. It is told that the scale is the window's (it is not left to find it from the screen: the surface and the page can never disagree). A page that cannot be made ready is closed.
    fn dress(composition: ICoreWebView2CompositionController, events: Arc<Events>) -> Result<Web, String> {
        let controller: ICoreWebView2Controller = composition.cast().map_err(its("the page's controller"))?;
        match Self::ready(&controller) {
            Ok((scaled, view)) => Ok(Web { composition, controller, scaled, view, events }),
            Err(why) => {
                // SAFETY: the controller is a live object, and this thread made it.
                let _ = unsafe { controller.Close() };
                Err(why)
            }
        }
    }

    fn ready(controller: &ICoreWebView2Controller) -> Result<(ICoreWebView2Controller3, ICoreWebView2), String> {
        let scaled: ICoreWebView2Controller3 = controller.cast().map_err(its("the page's scale"))?;
        // SAFETY: calls on interfaces that are alive, from the thread that made them.
        unsafe {
            scaled.SetShouldDetectMonitorScaleChanges(false).map_err(its("SetShouldDetectMonitorScaleChanges"))?;
            let view = controller.CoreWebView2().map_err(its("CoreWebView2"))?;
            Ok((scaled, view))
        }
    }
}

impl Made for Web {
    fn fit(&self, width: i32, height: i32, scale: f64) -> Result<(), String> {
        // SAFETY: calls on interfaces that are alive, from the thread that made them. The scale is set first, so that the size is taken in the scale that the page is drawn at.
        unsafe {
            self.scaled.SetRasterizationScale(scale).map_err(its("SetRasterizationScale"))?;
            self.controller.SetBounds(RECT { left: 0, top: 0, right: width, bottom: height }).map_err(its("SetBounds"))
        }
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

    fn load(&self, load: &Load) -> Result<(), String> {
        let text = match load {
            Load::Url(url) => HSTRING::from(url.as_str()),
            Load::Blank => HSTRING::from(BLANK),
        };
        // SAFETY: as above; the text is NUL-ended and outlives the call, which copies it.
        match load {
            Load::Url(_) => unsafe { self.view.Navigate(PCWSTR(text.as_ptr())) }.map_err(its("Navigate")),
            Load::Blank => unsafe { self.view.NavigateToString(PCWSTR(text.as_ptr())) }.map_err(its("NavigateToString")),
        }
    }

    fn ask(&self, ask: &Ask) -> Result<(), String> {
        // Where a tab goes, what it zooms to, what it looks for and what runs in it are the parts of the plan that come after the tab itself (the address and its buttons, the zoom, the search, the pick).
        Err(format!(
            "{} is not done by the page of this system yet",
            match ask {
                Ask::Go(_) => "going somewhere",
                Ask::Zoom(_) => "zooming",
                Ask::Find { .. } => "searching",
                Ask::Script(_) => "running a script",
            }
        ))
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
    use super::super::super::Event;
    use super::super::stand_in;
    use super::*;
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
        ask_with(events, then_into(heard), |handler| {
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
        ask_with(&events, then_into(&heard), |handler| {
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
        ask_for_a_page(&environment, 0, &events, then_into(&heard));
        let why = heard.borrow()[0].clone().expect_err("no page");
        assert!(why.contains("cannot make a page that is drawn into a visual"), "{why}");
        assert_eq!(events.take().len(), 1, "the window is told what the tab says");
    }

    #[test]
    fn a_tab_that_panics_when_it_is_answered_is_the_end_of_the_web_view_and_never_reaches_the_system() {
        let (events, _woken) = stand_in::listening();
        let handler = {
            let kept = RefCell::new(None);
            ask_with(&events, Box::new(|_| panic!("a tab that cannot take its page")), |handler| {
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
        seen.refuses.store(true, std::sync::atomic::Ordering::Relaxed);
        let why = send(&composition, Message { kind: 512, keys: 0, data: 0, at: (1, 1) }).expect_err("refused");
        assert!(why.starts_with("SendMouseInput: "), "{why}");
        assert_eq!(seen.mouse.lock().expect("the stand-in's list").len(), 1, "the call was made");
    }

    #[test]
    fn the_blank_page_is_the_one_that_the_mac_shows() {
        // The words are the same as `macos.rs`'s, so that a new tab looks the same on both: a page of the colour of the system's own, in the light and in the dark, and no script in it.
        let mac = include_str!("../macos.rs");
        let line = mac.lines().find(|line| line.starts_with("const BLANK: &str = ")).expect("the Mac's file says what its blank page is");
        assert!(line.contains(&format!("{BLANK:?}")), "{line}");
        assert!(!BLANK.contains("<script"), "{BLANK}");
    }
}
