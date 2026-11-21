//! What a page tells while it is used: the handlers of its events, which the system calls back (rows 13 to 17 of the plan for the Windows page).
//!
//! A handler turns what the system said into plain values, asks the rule that is written for it (`nav` for where a page is taken, what a window or a download is), does the one thing that the system lets it do about it
//! (cancel a navigation, handle a request for a window, refuse a download, and so on for the rows that follow) and tells the window what the window has to hear (`wire::tell`). What a handler is given is the system's own object (the arguments of the event), which belongs to the thread and
//! is never kept: the rule sees values, and the calls that the handler makes on the arguments are behind a small trait for each (`Start`, `Asked`, `Saving`), so that what a handler does with a decision is a test with a stand-in. The
//! handlers of a page are added when the page is made, before anything is loaded in it (`Watching::add`), and taken away when it is let go of (`Watching::stop`).
//!
//! The files that make handlers do not name the window at all, and a test reads them for it (`wire`).

use super::super::model::{Change, Place, TabId};
use super::super::{Event, Events};
use super::nav::{self, Going, Told};
use super::web::its;
use super::wire;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_ERROR_STATUS, ICoreWebView2, ICoreWebView2DownloadStartingEventArgs, ICoreWebView2DownloadStartingEventHandler, ICoreWebView2NavigationCompletedEventArgs,
    ICoreWebView2NavigationCompletedEventArgs2, ICoreWebView2NavigationCompletedEventHandler, ICoreWebView2NavigationStartingEventArgs, ICoreWebView2NavigationStartingEventHandler,
    ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2NewWindowRequestedEventHandler, ICoreWebView2_4,
};
use webview2_com::{DownloadStartingEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler, take_pwstr};
use windows::core::{BOOL, Interface, PWSTR};

/// The start of a navigation, as a handler is given it: the address that it is to, and the one thing that the handler can do about it.
pub(super) trait Start {
    /// The address, in the system's own form.
    fn uri(&self) -> Result<String, String>;
    /// The navigation is not made.
    fn cancel(&self) -> Result<(), String>;
}

impl Start for ICoreWebView2NavigationStartingEventArgs {
    fn uri(&self) -> Result<String, String> {
        let mut text = PWSTR::null();
        // SAFETY: the arguments are a live object of the event that is being handled, on this thread; the call writes a text that is the caller's to free, which `take_pwstr` does.
        unsafe { self.Uri(&mut text) }.map_err(its("the address of a navigation"))?;
        Ok(take_pwstr(text))
    }

    fn cancel(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.SetCancel(true) }.map_err(its("SetCancel"))
    }
}

/// What a handler does with the start of a navigation of `place` in the page of `tab`: it asks the rule, cancels what is not followed, and says what the window is to hear. An address that cannot be read is not
/// followed (a page that cannot be vetted goes nowhere), and a navigation that is not followed and cannot be cancelled is the end of the web view: the page cannot be held to what the plan says it may do.
fn on_start(args: &dyn Start, place: Place, tab: TabId, going: &RefCell<Going>) -> Option<Event> {
    let told = match args.uri() {
        Ok(uri) => going.borrow_mut().starting(place, &uri),
        Err(why) => {
            log::warn!("the address of a navigation in tab {tab} could not be read, so it is not followed: {why}");
            Told { cancel: true, say: None }
        }
    };
    let cancelled = if told.cancel { args.cancel() } else { Ok(()) };
    match (cancelled, told.say) {
        (Err(why), _) => Some(Event::Down { why: format!("a navigation in tab {tab} that is not followed could not be cancelled: {why}") }),
        (Ok(()), Some(what)) => Some(Event::Refused { tab, what }),
        (Ok(()), None) => None,
    }
}

/// The handler of the starts of the navigations of `place`: the page itself (`NavigationStarting`) or its frames (`FrameNavigationStarting`, which the system gives the same arguments).
fn start_handler(place: Place, tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> ICoreWebView2NavigationStartingEventHandler {
    let (handler_events, going) = (events.clone(), going.clone());
    NavigationStartingEventHandler::create(Box::new(move |_page, args| wire::tell(&handler_events, || on_start(&args?, place, tab, &going))))
}

/// A request of a page for a window of its own, as a handler is given it: the address, whether a person asked, and the one thing that the handler can do about it.
pub(super) trait Asked {
    /// The address that the window is to open at, in the system's own form.
    fn uri(&self) -> Result<String, String>;
    /// Whether a person asked for the window (a click or a key, as the system says it). A flag that cannot be read says no.
    fn by_a_person(&self) -> bool;
    /// The request is the program's to answer: the system opens no window of its own for it.
    fn handle(&self) -> Result<(), String>;
}

impl Asked for ICoreWebView2NewWindowRequestedEventArgs {
    fn uri(&self) -> Result<String, String> {
        let mut text = PWSTR::null();
        // SAFETY: the arguments are a live object of the event that is being handled, on this thread; the call writes a text that is the caller's to free, which `take_pwstr` does.
        unsafe { self.Uri(&mut text) }.map_err(its("the address of a window that a page asked for"))?;
        Ok(take_pwstr(text))
    }

    fn by_a_person(&self) -> bool {
        let mut yes = BOOL(0);
        // SAFETY: as above.
        unsafe { self.IsUserInitiated(&mut yes) }.is_ok() && yes.as_bool()
    }

    fn handle(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.SetHandled(true) }.map_err(its("SetHandled"))
    }
}

/// What a handler does with a request of the page of `tab` for a window: it answers it as handled first, whatever comes of it (a window that the system opens by itself is one that the program cannot hold, so one that cannot be
/// handled is the end of the web view), and then tells the window to open a tab where the plan says so (`nav::new_window`).
fn on_window(args: &dyn Asked, tab: TabId) -> Option<Event> {
    if let Err(why) = args.handle() {
        return Some(Event::Down { why: format!("a window that a page of tab {tab} asked for could not be handled: {why}") });
    }
    let uri = match args.uri() {
        Ok(uri) => uri,
        Err(why) => {
            log::warn!("the address of a window that a page of tab {tab} asked for could not be read, so none is opened: {why}");
            return None;
        }
    };
    nav::new_window(&uri, args.by_a_person()).map(|url| Event::NewTab { from: tab, url })
}

/// The handler of the requests of a page for a window of its own.
fn window_handler(tab: TabId, events: &Arc<Events>) -> ICoreWebView2NewWindowRequestedEventHandler {
    let handler_events = events.clone();
    NewWindowRequestedEventHandler::create(Box::new(move |_page, args| wire::tell(&handler_events, || on_window(&args?, tab))))
}

/// A download that is about to start, as a handler is given it: what it says of itself, and the one thing that the handler can do about it.
pub(super) trait Saving {
    /// What the server said of how the file is kept (`Content-Disposition`); nothing when it said none, or when the system cannot say.
    fn disposition(&self) -> String;
    /// Where the system would save the file, in its own form: the person's folder, and at the end of it the name that the system gave the file. Nothing when the system cannot say.
    fn path(&self) -> String;
    /// The download is not made: it is cancelled, and no download window of the system's own opens for it.
    fn refuse(&self) -> Result<(), String>;
}

/// What a handler does with a download that the page of `tab` is starting: it refuses it, whatever it is (a file is never kept here), and tells the window what was refused (`nav::download`). A download that cannot be
/// refused is the end of the web view: the system would keep a file in the person's folder.
fn on_download(args: &dyn Saving, tab: TabId) -> Option<Event> {
    // What the person is told is read first: the system's object may say less once the download is cancelled.
    let what = nav::download(&args.disposition(), &args.path());
    match args.refuse() {
        Ok(()) => Some(Event::Refused { tab, what }),
        Err(why) => Some(Event::Down { why: format!("a download that a page of tab {tab} started could not be refused: {why}") }),
    }
}

impl Saving for ICoreWebView2DownloadStartingEventArgs {
    fn disposition(&self) -> String {
        // SAFETY: the arguments are a live object of the event that is being handled, on this thread; each call that gives a text writes one that is the caller's to free, which `take_pwstr` does.
        let operation = unsafe { self.DownloadOperation() };
        let mut text = PWSTR::null();
        match operation.and_then(|operation| unsafe { operation.ContentDisposition(&mut text) }) {
            Ok(()) => take_pwstr(text),
            Err(why) => {
                log::debug!("what the server said of how a download is kept could not be read: {}", super::runtime::words(&why));
                String::new()
            }
        }
    }

    fn path(&self) -> String {
        let mut text = PWSTR::null();
        // SAFETY: as above.
        match unsafe { self.ResultFilePath(&mut text) } {
            Ok(()) => take_pwstr(text),
            Err(why) => {
                log::debug!("where a download would be saved could not be read: {}", super::runtime::words(&why));
                String::new()
            }
        }
    }

    fn refuse(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.SetCancel(true) }.map_err(its("SetCancel"))?;
        // SAFETY: as above.
        unsafe { self.SetHandled(true) }.map_err(its("SetHandled"))
    }
}

/// The handler of the downloads that a page starts.
fn download_handler(tab: TabId, events: &Arc<Events>) -> ICoreWebView2DownloadStartingEventHandler {
    let handler_events = events.clone();
    DownloadStartingEventHandler::create(Box::new(move |_page, args| wire::tell(&handler_events, || on_download(&args?, tab))))
}

/// How a navigation of the page itself ended, as a handler is given it. A value that cannot be read is the one that says nothing went wrong: a page is not told as a failure for what the system did not say.
pub(super) trait Ended {
    /// Whether the page loaded.
    fn success(&self) -> bool;
    /// The system's number for what went wrong (`COREWEBVIEW2_WEB_ERROR_STATUS`).
    fn status(&self) -> i32;
    /// The status of the server's answer; 0 where there was none, or where the system cannot say.
    fn http(&self) -> u16;
}

/// What a handler does with the end of a navigation of the page of `tab`: a page that did not load is told to the window as a failure, in the words that `nav::failure` has for it.
fn on_completed(args: &dyn Ended, tab: TabId) -> Option<Event> {
    nav::failure(args.success(), args.status(), args.http()).map(|why| Event::Page { tab, change: Change::Failed(why) })
}

impl Ended for ICoreWebView2NavigationCompletedEventArgs {
    fn success(&self) -> bool {
        let mut yes = BOOL(0);
        // SAFETY: the arguments are a live object of the event that is being handled, on this thread.
        match unsafe { self.IsSuccess(&mut yes) } {
            Ok(()) => yes.as_bool(),
            Err(_) => true,
        }
    }

    fn status(&self) -> i32 {
        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS(0);
        // SAFETY: as above.
        match unsafe { self.WebErrorStatus(&mut status) } {
            Ok(()) => status.0,
            Err(_) => 0,
        }
    }

    fn http(&self) -> u16 {
        // The answer of the server is told by a later interface of the arguments, which a runtime that is old may not have: it then says none.
        let Ok(more) = self.cast::<ICoreWebView2NavigationCompletedEventArgs2>() else { return 0 };
        let mut code = 0i32;
        // SAFETY: as above.
        match unsafe { more.HttpStatusCode(&mut code) } {
            Ok(()) => u16::try_from(code).unwrap_or(0),
            Err(_) => 0,
        }
    }
}

/// The handler of the ends of the navigations of the page itself.
fn completed_handler(tab: TabId, events: &Arc<Events>) -> ICoreWebView2NavigationCompletedEventHandler {
    let handler_events = events.clone();
    NavigationCompletedEventHandler::create(Box::new(move |_page, args| wire::tell(&handler_events, || on_completed(&args?, tab))))
}

/// The handlers that a page has, with what it takes to take them away. Only what the plan has written so far is here.
pub(super) struct Watching {
    view: ICoreWebView2,
    /// The numbers that the system gave each handler when it was added (`remove_X` takes them away); none for one that was not added.
    starting: Cell<Option<i64>>,
    frame_starting: Cell<Option<i64>>,
    completed: Cell<Option<i64>>,
    new_window: Cell<Option<i64>>,
    download: Cell<Option<i64>>,
}

impl Watching {
    /// Adds the handlers of the page of `tab`, which is `view`. A page that cannot be given all of them is a page that cannot be held to what it may do: none stays, and the page is not used.
    pub(super) fn add(view: &ICoreWebView2, tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> Result<Watching, String> {
        let watching = Watching { view: view.clone(), starting: Cell::new(None), frame_starting: Cell::new(None), completed: Cell::new(None), new_window: Cell::new(None), download: Cell::new(None) };
        match watching.add_all(tab, events, going) {
            Ok(()) => Ok(watching),
            Err(why) => {
                watching.stop();
                Err(why)
            }
        }
    }

    fn add_all(&self, tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> Result<(), String> {
        let mut token = 0i64;
        // SAFETY: calls on a view that is alive, from the thread that made it; each handler is a live object that the call takes its own reference to.
        unsafe { self.view.add_NavigationStarting(&start_handler(Place::Main, tab, events, going), &mut token) }.map_err(its("add_NavigationStarting"))?;
        self.starting.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_FrameNavigationStarting(&start_handler(Place::Frame, tab, events, going), &mut token) }.map_err(its("add_FrameNavigationStarting"))?;
        self.frame_starting.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_NavigationCompleted(&completed_handler(tab, events), &mut token) }.map_err(its("add_NavigationCompleted"))?;
        self.completed.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_NewWindowRequested(&window_handler(tab, events), &mut token) }.map_err(its("add_NewWindowRequested"))?;
        self.new_window.set(Some(token));
        let downloads: ICoreWebView2_4 = self.view.cast().map_err(its("the page's interface of downloads"))?;
        // SAFETY: as above.
        unsafe { downloads.add_DownloadStarting(&download_handler(tab, events), &mut token) }.map_err(its("add_DownloadStarting"))?;
        self.download.set(Some(token));
        Ok(())
    }

    /// Takes the handlers away: what the page says after this is not heard. A handler that the system will not take away (the page is gone already) is no matter.
    pub(super) fn stop(&self) {
        // SAFETY: calls on a view that is alive or ended, from the thread that made it; an ended one answers with an error, which is written down and no more.
        if let Some(token) = self.starting.take() {
            note("NavigationStarting", unsafe { self.view.remove_NavigationStarting(token) });
        }
        if let Some(token) = self.frame_starting.take() {
            note("FrameNavigationStarting", unsafe { self.view.remove_FrameNavigationStarting(token) });
        }
        if let Some(token) = self.completed.take() {
            note("NavigationCompleted", unsafe { self.view.remove_NavigationCompleted(token) });
        }
        if let Some(token) = self.new_window.take() {
            note("NewWindowRequested", unsafe { self.view.remove_NewWindowRequested(token) });
        }
        if let (Some(token), Ok(downloads)) = (self.download.take(), self.view.cast::<ICoreWebView2_4>()) {
            note("DownloadStarting", unsafe { downloads.remove_DownloadStarting(token) });
        }
    }
}

/// Writes down a handler that was not taken away.
fn note(what: &str, result: windows::core::Result<()>) {
    if let Err(why) = result {
        log::debug!("the handler of {what} was not taken away: {}", super::runtime::words(&why));
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::model::{Change, Refusal};
    use super::*;

    /// The start of a navigation that writes whether it was cancelled, and refuses to read or to cancel where it is told to.
    struct Attempt {
        uri: Result<String, String>,
        refuses_cancel: bool,
        cancelled: Cell<bool>,
    }

    impl Attempt {
        fn to(uri: &str) -> Attempt {
            Attempt { uri: Ok(uri.to_string()), refuses_cancel: false, cancelled: Cell::new(false) }
        }
    }

    impl Start for Attempt {
        fn uri(&self) -> Result<String, String> {
            self.uri.clone()
        }

        fn cancel(&self) -> Result<(), String> {
            self.cancelled.set(true);
            if self.refuses_cancel { Err("the navigation is past cancelling".to_string()) } else { Ok(()) }
        }
    }

    fn heard(args: &Attempt, place: Place, going: &RefCell<Going>) -> Option<Event> {
        on_start(args, place, 4, going)
    }

    #[test]
    fn a_start_that_a_page_may_make_is_left_alone_and_the_window_hears_nothing() {
        let going = RefCell::new(Going::default());
        for (place, uri) in [(Place::Main, "https://example.com/a?b=c"), (Place::Main, "about:blank"), (Place::Frame, "https://example.com/embed"), (Place::Frame, "data:text/html,x"), (Place::Frame, "blob:https://example.com/9")] {
            let args = Attempt::to(uri);
            assert_eq!(heard(&args, place, &going), None, "{uri}");
            assert!(!args.cancelled.get(), "{uri}: followed");
        }
    }

    #[test]
    fn a_start_that_leaves_the_web_is_cancelled_and_the_window_is_told_what_was_refused() {
        let going = RefCell::new(Going::default());
        for uri in ["file:///C:/Windows/win.ini", "mailto:a@b.c", "javascript:alert(1)", "ms-settings:display", "https://example.com@elsewhere.test/"] {
            let args = Attempt::to(uri);
            assert_eq!(heard(&args, Place::Main, &going), Some(Event::Refused { tab: 4, what: Refusal::Address }), "{uri}");
            assert!(args.cancelled.get(), "{uri}: cancelled");
        }
    }

    #[test]
    fn a_frame_that_is_stopped_is_cancelled_and_the_window_is_not_told() {
        let going = RefCell::new(Going::default());
        let args = Attempt::to("file:///C:/Windows/win.ini");
        assert_eq!(heard(&args, Place::Frame, &going), None);
        assert!(args.cancelled.get());
    }

    #[test]
    fn an_address_that_cannot_be_read_is_not_followed_and_the_window_is_not_told() {
        let going = RefCell::new(Going::default());
        let args = Attempt { uri: Err("the system gave no text".to_string()), refuses_cancel: false, cancelled: Cell::new(false) };
        assert_eq!(heard(&args, Place::Main, &going), None);
        assert!(args.cancelled.get(), "a page that cannot be vetted goes nowhere");
    }

    #[test]
    fn a_navigation_that_is_not_followed_and_cannot_be_cancelled_is_the_end_of_the_web_view() {
        let going = RefCell::new(Going::default());
        let args = Attempt { uri: Ok("file:///C:/Windows/win.ini".to_string()), refuses_cancel: true, cancelled: Cell::new(false) };
        match heard(&args, Place::Main, &going) {
            Some(Event::Down { why }) => assert!(why.contains("tab 4") && why.contains("could not be cancelled") && why.contains("past cancelling"), "{why}"),
            other => panic!("the page cannot be held, which the window is told as the end of the web view: {other:?}"),
        }
    }

    /// A request for a window that writes whether it was handled, and refuses to be read or to be handled where it is told to.
    struct Request {
        uri: Result<String, String>,
        person: bool,
        refuses: bool,
        handled: Cell<bool>,
    }

    impl Request {
        fn to(uri: &str, person: bool) -> Request {
            Request { uri: Ok(uri.to_string()), person, refuses: false, handled: Cell::new(false) }
        }
    }

    impl Asked for Request {
        fn uri(&self) -> Result<String, String> {
            self.uri.clone()
        }

        fn by_a_person(&self) -> bool {
            self.person
        }

        fn handle(&self) -> Result<(), String> {
            self.handled.set(true);
            if self.refuses { Err("the request is past handling".to_string()) } else { Ok(()) }
        }
    }

    #[test]
    fn a_window_that_a_person_asked_for_is_handled_and_the_window_is_told_to_open_a_tab() {
        let request = Request::to("https://example.com/pop?a=b", true);
        assert_eq!(on_window(&request, 4), Some(Event::NewTab { from: 4, url: "https://example.com/pop?a=b".to_string() }));
        assert!(request.handled.get(), "the system opens no window of its own");
    }

    #[test]
    fn a_window_that_a_page_opens_by_itself_is_handled_and_is_no_tab() {
        let request = Request::to("https://example.com/auto", false);
        assert_eq!(on_window(&request, 4), None);
        assert!(request.handled.get());
    }

    #[test]
    fn a_window_at_an_address_that_is_no_page_of_the_web_is_handled_and_is_no_tab() {
        for uri in ["mailto:a@b.c", "about:blank", "javascript:alert(1)", "file:///C:/Windows/win.ini"] {
            let request = Request::to(uri, true);
            assert_eq!(on_window(&request, 4), None, "{uri}");
            assert!(request.handled.get(), "{uri}");
        }
    }

    #[test]
    fn an_address_that_cannot_be_read_is_handled_and_is_no_tab() {
        let request = Request { uri: Err("the system gave no text".to_string()), person: true, refuses: false, handled: Cell::new(false) };
        assert_eq!(on_window(&request, 4), None);
        assert!(request.handled.get());
    }

    #[test]
    fn a_window_that_cannot_be_handled_is_the_end_of_the_web_view() {
        let request = Request { uri: Ok("https://example.com/pop".to_string()), person: true, refuses: true, handled: Cell::new(false) };
        match on_window(&request, 4) {
            Some(Event::Down { why }) => assert!(why.contains("tab 4") && why.contains("could not be handled") && why.contains("past handling"), "{why}"),
            other => panic!("a window that the system opens by itself cannot be held, which the window is told as the end of the web view: {other:?}"),
        }
    }

    /// A download that writes what it was asked in the order that it was asked, and refuses to be refused where it is told to.
    struct Offer {
        disposition: String,
        path: String,
        refuses: bool,
        asked: RefCell<Vec<&'static str>>,
    }

    impl Offer {
        fn of(disposition: &str, path: &str) -> Offer {
            Offer { disposition: disposition.to_string(), path: path.to_string(), refuses: false, asked: RefCell::new(Vec::new()) }
        }
    }

    impl Saving for Offer {
        fn disposition(&self) -> String {
            self.asked.borrow_mut().push("disposition");
            self.disposition.clone()
        }

        fn path(&self) -> String {
            self.asked.borrow_mut().push("path");
            self.path.clone()
        }

        fn refuse(&self) -> Result<(), String> {
            self.asked.borrow_mut().push("refuse");
            if self.refuses { Err("the download is past refusing".to_string()) } else { Ok(()) }
        }
    }

    #[test]
    fn a_download_is_refused_and_the_window_is_told_what_was_not_kept() {
        let offer = Offer::of("attachment; filename=\"r p.txt\"", r"C:\Users\someone\Downloads\r p.txt");
        assert_eq!(on_download(&offer, 4), Some(Event::Refused { tab: 4, what: Refusal::Download("r p.txt".to_string()) }));
        assert!(offer.asked.borrow().contains(&"refuse"), "the system keeps no file");
    }

    #[test]
    fn a_file_that_the_page_could_not_show_is_refused_with_its_name() {
        let offer = Offer::of("", r"C:\Users\someone\Downloads\dl.zip");
        assert_eq!(on_download(&offer, 4), Some(Event::Refused { tab: 4, what: Refusal::Download("dl.zip".to_string()) }));
    }

    #[test]
    fn a_file_with_no_name_that_no_server_asked_to_save_is_refused_and_told_as_one_that_cannot_be_shown() {
        let offer = Offer::of("", "");
        assert_eq!(on_download(&offer, 4), Some(Event::Refused { tab: 4, what: Refusal::Unshowable }));
        assert!(offer.asked.borrow().contains(&"refuse"));
    }

    #[test]
    fn what_the_person_is_told_is_read_before_the_download_is_refused() {
        let offer = Offer::of("attachment", r"C:\Users\someone\Downloads\r p.txt");
        let _ = on_download(&offer, 4);
        assert_eq!(offer.asked.borrow().last(), Some(&"refuse"), "the system's object may say less once it is cancelled: {:?}", offer.asked.borrow());
    }

    #[test]
    fn a_download_that_cannot_be_refused_is_the_end_of_the_web_view() {
        let offer = Offer { refuses: true, ..Offer::of("attachment", r"C:\Users\someone\Downloads\r p.txt") };
        match on_download(&offer, 4) {
            Some(Event::Down { why }) => assert!(why.contains("tab 4") && why.contains("could not be refused") && why.contains("past refusing"), "{why}"),
            other => panic!("a file would be kept in the person's folder, which the window is told as the end of the web view: {other:?}"),
        }
    }

    /// The end of a navigation, with the three things that a handler reads of it.
    struct Finish {
        success: bool,
        status: i32,
        http: u16,
    }

    impl Ended for Finish {
        fn success(&self) -> bool {
            self.success
        }

        fn status(&self) -> i32 {
            self.status
        }

        fn http(&self) -> u16 {
            self.http
        }
    }

    #[test]
    fn a_page_that_did_not_load_is_told_to_the_window_as_a_failure_in_the_words_of_its_status() {
        let finish = Finish { success: false, status: 13, http: 0 };
        assert_eq!(on_completed(&finish, 4), Some(Event::Page { tab: 4, change: Change::Failed("The server's name could not be found".to_string()) }));
        let refused = Finish { success: false, status: 0, http: 0 };
        assert_eq!(on_completed(&refused, 9), Some(Event::Page { tab: 9, change: Change::Failed("The page could not be loaded".to_string()) }));
    }

    #[test]
    fn a_page_that_loaded_or_was_stopped_or_was_answered_by_a_server_with_an_error_is_not_told_as_a_failure() {
        for (success, status, http) in [(true, 0, 200), (true, 0, 0), (false, 9, 0), (false, 14, 0), (false, 0, 404), (false, 0, 500)] {
            assert_eq!(on_completed(&Finish { success, status, http }, 4), None, "success {success}, status {status}, http {http}");
        }
    }

    #[test]
    fn the_blank_page_that_the_tab_asked_for_is_followed_and_goes_through_the_handler_as_any_start_does() {
        let going = RefCell::new(Going::default());
        going.borrow_mut().asks_for_blank();
        let own = "data:text/html;charset=utf-8;base64,PCFkb2N0eXBlIGh0bWw+";
        for _ in 0..2 {
            let args = Attempt::to(own);
            assert_eq!(heard(&args, Place::Main, &going), None);
            assert!(!args.cancelled.get());
        }
        let other = Attempt::to("data:text/html;charset=utf-8;base64,PGI+eDwvYj4=");
        assert!(matches!(heard(&other, Place::Main, &going), Some(Event::Refused { .. })));
        assert!(other.cancelled.get());
    }
}
