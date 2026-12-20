//! What a page tells while it is used: the handlers of its events, which the system calls back (rows 13 to 18 of the plan for the Windows page).
//!
//! A handler turns what the system said into plain values, asks the rule that is written for it (`nav` for where a page is taken, what a window, a download, a page that did not load or a process that ended is), does the
//! one thing that the system lets it do about it (cancel a navigation, handle a request for a window, refuse a download, load a page again) and tells the window what the window has to hear (`wire::tell`). What a
//! handler is given is the system's own object (the arguments of the event), which belongs to the thread and is never kept: the rule sees values, and the calls that the handler makes on the arguments are behind a small
//! trait for each (`Start`, `Asked`, `Saving`, `Ended`, `Died`, `Where`), so that what a handler does with a decision is a test with a stand-in. The handlers of a page are added when the page is made, before anything is
//! loaded in it (`Watching::add`), and taken away when it is let go of (`Watching::stop`).
//!
//! TWO HANDLERS KEEP SOMETHING (rows 16 and 17). The handler of a change of the page's address keeps where the page is (`Going::is_at`: it is where a page that is made again in its place is taken to). The handler of a process that
//! ended loads the page again with the page that the system calls it with (it holds no web view of its own, so that no page holds itself), or, for the browser process, sets the flag (`lost`) that every page of the
//! environment shares and that the tabs' system reads to know that the environment is gone.
//!
//! WHAT A PAGE IS (row 18). The same handlers tell the window what the page is: the address, the title, whether the page loads, whether it can go back and forward, and whether it did not load. The rule is in
//! `read` (what the events say, and what the page says of itself when they come); the handlers only give it the system's arguments, and put what it says in events (`said`). A start that is followed tells that the
//! page loads, the commit of a document (`ContentLoading`) tells that a page of an error was shown, and the end of a navigation tells that the load ended or why the page did not load; a change of the address, the
//! title or the history is read from the page. More than one event may come of one thing that the system said (`wire::tell_all`).
//!
//! The files that make handlers do not name the window at all, and a test reads them for it (`wire`).

use super::super::model::{Change, Place, TabId};
use super::super::{Event, Events};
use super::nav::{self, Browse, Going, Process, Told};
use super::read::{Says, or_nowhere};
use super::web::its;
use super::wire;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_REASON, COREWEBVIEW2_WEB_ERROR_STATUS, ICoreWebView2, ICoreWebView2ContentLoadingEventArgs, ICoreWebView2ContentLoadingEventHandler,
    ICoreWebView2DocumentTitleChangedEventHandler, ICoreWebView2DownloadStartingEventArgs, ICoreWebView2DownloadStartingEventHandler, ICoreWebView2HistoryChangedEventHandler,
    ICoreWebView2NavigationCompletedEventArgs, ICoreWebView2NavigationCompletedEventArgs2, ICoreWebView2NavigationCompletedEventHandler, ICoreWebView2NavigationStartingEventArgs,
    ICoreWebView2NavigationStartingEventHandler, ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2NewWindowRequestedEventHandler, ICoreWebView2ProcessFailedEventArgs, ICoreWebView2ProcessFailedEventArgs2,
    ICoreWebView2ProcessFailedEventHandler, ICoreWebView2SourceChangedEventHandler, ICoreWebView2_4,
};
use webview2_com::{
    ContentLoadingEventHandler, DocumentTitleChangedEventHandler, DownloadStartingEventHandler, HistoryChangedEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, SourceChangedEventHandler, take_pwstr,
};
use windows::core::{BOOL, Interface, PWSTR};

/// What a page said of itself, as the events that the window hears: one for each change.
fn said(tab: TabId, changes: Vec<Change>) -> Vec<Event> {
    changes.into_iter().map(|change| Event::Page { tab, change }).collect()
}

/// The start of a navigation, as a handler is given it: the address that it is to, who asked for it, and the one thing that the handler can do about it.
pub(super) trait Start {
    /// The address, in the system's own form.
    fn uri(&self) -> Result<String, String>;
    /// The system's number for the navigation: the same at each start of a redirect, at the commit of its document and at its end. A number that cannot be read is 0, which no navigation has.
    fn id(&self) -> u64;
    /// Whether a person asked for it. The system says so of what the program asks for as well (an address, a back, a forward), and not of what a page does by itself, nor of the system's own try again of its page of an
    /// error (`read`). A flag that cannot be read says no.
    fn by_a_person(&self) -> bool;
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

    fn id(&self) -> u64 {
        let mut id = 0u64;
        // SAFETY: as above.
        match unsafe { self.NavigationId(&mut id) } {
            Ok(()) => id,
            Err(_) => 0,
        }
    }

    fn by_a_person(&self) -> bool {
        let mut yes = BOOL(0);
        // SAFETY: as above.
        unsafe { self.IsUserInitiated(&mut yes) }.is_ok() && yes.as_bool()
    }

    fn cancel(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.SetCancel(true) }.map_err(its("SetCancel"))
    }
}

/// What a handler does with the start of a navigation of `place` in the page of `tab`: it asks the rule, cancels what is not followed, and says what the window is to hear. An address that cannot be read is not
/// followed (a page that cannot be vetted goes nowhere), and a navigation that is not followed and cannot be cancelled is the end of the web view: the page cannot be held to what the plan says it may do. A navigation
/// of the page itself that is followed is a load of the page (`read`); one of a frame, or one that is not followed, is none.
fn on_start(args: &dyn Start, page: &dyn Says, place: Place, tab: TabId, going: &RefCell<Going>) -> Vec<Event> {
    let (uri, told) = match args.uri() {
        Ok(uri) => {
            let told = going.borrow_mut().starting(place, &uri);
            (uri, told)
        }
        Err(why) => {
            log::warn!("the address of a navigation in tab {tab} could not be read, so it is not followed: {why}");
            (String::new(), Told { cancel: true, say: None })
        }
    };
    let followed = !told.cancel;
    let cancelled = if told.cancel { args.cancel() } else { Ok(()) };
    match (cancelled, told.say) {
        (Err(why), _) => vec![Event::Down { why: format!("a navigation in tab {tab} that is not followed could not be cancelled: {why}") }],
        (Ok(()), Some(what)) => vec![Event::Refused { tab, what }],
        (Ok(()), None) if followed && place == Place::Main => said(tab, going.borrow_mut().reading().starting(page, args.id(), &uri, args.by_a_person())),
        (Ok(()), None) => Vec::new(),
    }
}

/// The handler of the starts of the navigations of `place`: the page itself (`NavigationStarting`) or its frames (`FrameNavigationStarting`, which the system gives the same arguments).
fn start_handler(place: Place, tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> ICoreWebView2NavigationStartingEventHandler {
    let (handler_events, going) = (events.clone(), going.clone());
    NavigationStartingEventHandler::create(Box::new(move |page, args| {
        wire::tell_all(&handler_events, || match &args {
            Some(args) => on_start(args, or_nowhere(&page), place, tab, &going),
            None => Vec::new(),
        })
    }))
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
/// handled is the end of the web view), and then tells the window to open a tab where the plan says so (`nav::new_window`), or why none is opened where a person is to be told (`nav::window_refusal`).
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
    let by_a_person = args.by_a_person();
    match nav::new_window(&uri, by_a_person) {
        Some(url) => Some(Event::NewTab { from: tab, url }),
        None => nav::window_refusal(&uri, by_a_person).map(|what| Event::Refused { tab, what }),
    }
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
    /// The system's number for the navigation (`Start::id`).
    fn id(&self) -> u64;
    /// Whether the page loaded.
    fn success(&self) -> bool;
    /// The system's number for what went wrong (`COREWEBVIEW2_WEB_ERROR_STATUS`).
    fn status(&self) -> i32;
    /// The status of the server's answer; 0 where there was none, or where the system cannot say.
    fn http(&self) -> u16;
}

/// What a handler does with the end of a navigation of the page of `tab`: a page that did not load is told to the window as a failure, in the words that `nav::failure` has for it, and a page that does not load any
/// more is told so (`read`).
fn on_completed(args: &dyn Ended, page: &dyn Says, tab: TabId, going: &RefCell<Going>) -> Vec<Event> {
    let failure = nav::failure(args.success(), args.status(), args.http());
    said(tab, going.borrow_mut().reading().ended(page, args.id(), failure))
}

impl Ended for ICoreWebView2NavigationCompletedEventArgs {
    fn id(&self) -> u64 {
        let mut id = 0u64;
        // SAFETY: the arguments are a live object of the event that is being handled, on this thread.
        match unsafe { self.NavigationId(&mut id) } {
            Ok(()) => id,
            Err(_) => 0,
        }
    }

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
fn completed_handler(tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> ICoreWebView2NavigationCompletedEventHandler {
    let (handler_events, going) = (events.clone(), going.clone());
    NavigationCompletedEventHandler::create(Box::new(move |page, args| {
        wire::tell_all(&handler_events, || match &args {
            Some(args) => on_completed(args, or_nowhere(&page), tab, &going),
            None => Vec::new(),
        })
    }))
}

/// A document that the page committed, as a handler is given it.
pub(super) trait Committed {
    /// The system's number for the navigation that the document is of (`Start::id`).
    fn id(&self) -> u64;
    /// Whether the document is the system's own page of an error. A flag that cannot be read says no.
    fn error_page(&self) -> bool;
}

impl Committed for ICoreWebView2ContentLoadingEventArgs {
    fn id(&self) -> u64 {
        let mut id = 0u64;
        // SAFETY: the arguments are a live object of the event that is being handled, on this thread.
        match unsafe { self.NavigationId(&mut id) } {
            Ok(()) => id,
            Err(_) => 0,
        }
    }

    fn error_page(&self) -> bool {
        let mut yes = BOOL(0);
        // SAFETY: as above.
        unsafe { self.IsErrorPage(&mut yes) }.is_ok() && yes.as_bool()
    }
}

/// What a handler does with the commit of a document of the page of `tab`: a page of an error is told as failed before its title comes, and any other document is a page that loads (`read`).
fn on_commit(args: &dyn Committed, page: &dyn Says, tab: TabId, going: &RefCell<Going>) -> Vec<Event> {
    said(tab, going.borrow_mut().reading().committed(page, args.id(), args.error_page()))
}

/// The handler of the documents that the page commits (`ContentLoading`).
fn commit_handler(tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> ICoreWebView2ContentLoadingEventHandler {
    let (handler_events, going) = (events.clone(), going.clone());
    ContentLoadingEventHandler::create(Box::new(move |page, args| {
        wire::tell_all(&handler_events, || match &args {
            Some(args) => on_commit(args, or_nowhere(&page), tab, &going),
            None => Vec::new(),
        })
    }))
}

/// What a handler does when the page of `tab` says that its address, its title or its history changed: what differs from what the window was told is told (`read`).
fn on_changed(page: &dyn Says, tab: TabId, going: &RefCell<Going>) -> Vec<Event> {
    said(tab, going.borrow_mut().reading().changed(page))
}

/// The handler of the changes of the page's title.
fn title_handler(tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> ICoreWebView2DocumentTitleChangedEventHandler {
    let (handler_events, going) = (events.clone(), going.clone());
    DocumentTitleChangedEventHandler::create(Box::new(move |page, _args| wire::tell_all(&handler_events, || on_changed(or_nowhere(&page), tab, &going))))
}

/// The handler of the changes of the page's history (what it can go back and forward to).
fn history_handler(tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> ICoreWebView2HistoryChangedEventHandler {
    let (handler_events, going) = (events.clone(), going.clone());
    HistoryChangedEventHandler::create(Box::new(move |page, _args| wire::tell_all(&handler_events, || on_changed(or_nowhere(&page), tab, &going))))
}

/// A process of the runtime that ended, as a handler is given it.
pub(super) trait Died {
    /// The kind of the process (`COREWEBVIEW2_PROCESS_FAILED_KIND`, as its number). A kind that cannot be read is an error, and nothing is known to be done for it.
    fn kind(&self) -> Result<i32, String>;
    /// What the system says of how the process ended, for the log: the reason and the exit code, where the arguments have them.
    fn how(&self) -> String;
}

impl Died for ICoreWebView2ProcessFailedEventArgs {
    fn kind(&self) -> Result<i32, String> {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
        // SAFETY: the arguments are a live object of the event that is being handled, on this thread.
        unsafe { self.ProcessFailedKind(&mut kind) }.map_err(its("ProcessFailedKind"))?;
        Ok(kind.0)
    }

    fn how(&self) -> String {
        // The reason and the exit code are told by a later interface of the arguments, which a runtime that is old may not have.
        let Ok(more) = self.cast::<ICoreWebView2ProcessFailedEventArgs2>() else { return "the system says no more".to_string() };
        let (mut reason, mut code) = (COREWEBVIEW2_PROCESS_FAILED_REASON(0), 0i32);
        // SAFETY: as above.
        let (reason, code) = unsafe { (more.Reason(&mut reason).map(|()| reason.0), more.ExitCode(&mut code).map(|()| code)) };
        format!("reason {}, exit code {}", reason.map_or_else(|_| "unknown".to_string(), |number| number.to_string()), code.map_or_else(|_| "unknown".to_string(), |number| format!("{number:#x}")))
    }
}

/// What a handler does with the end of a process of the runtime that the page of `tab` has (`nav::process` says what each kind asks for), `page` being the page itself and `now` the time. The process that draws
/// the page ended: the page is brought back to the address that it was at, or the one that it was sent to and had not reached, where it had said none or where the navigation to it was on its way (`Going::address`), and the window is told so (`Event::Crashed`, which the Mac's page says as well; `nav::come_back` says how, and why it is not a reload); a page
/// that has been brought back too often lately is left as it is, on the system's own page that says that it stopped (`Going::may_reload`), and the window is not told that a page was brought back when it was not. Only the
/// page of this tab is asked anything, and only this page's own count is used: another tab's page is a page of its own. The browser process ended: every page of the environment ended with it, which `lost` is set for (the
/// tabs make the environment again, and a page for each tab, the next time that they place their pages), and the window is told. Any other process is written down and no more.
fn on_died(args: &dyn Died, tab: TabId, going: &RefCell<Going>, lost: &Cell<bool>, now: Instant, page: &dyn Browse) -> Option<Event> {
    let kind = match args.kind() {
        Ok(kind) => kind,
        Err(why) => {
            log::warn!("a process of the runtime ended in the page of tab {tab}, and its kind could not be read, so the page is left as it is: {why}");
            return None;
        }
    };
    match nav::process(kind) {
        Process::Render => {
            if !going.borrow_mut().may_reload(now) {
                log::warn!("the process that draws the page of tab {tab} ended again and again (kind {kind}, {}), so the page is left as it is", args.how());
                return None;
            }
            let at = going.borrow().address();
            match nav::come_back(page, at.as_deref()) {
                Ok(()) => {
                    log::warn!("the process that draws the page of tab {tab} ended (kind {kind}, {}), and the page is loaded again", args.how());
                    Some(Event::Crashed { tab })
                }
                Err(why) => {
                    log::warn!("the process that draws the page of tab {tab} ended (kind {kind}, {}), and the page could not be loaded again: {why}", args.how());
                    None
                }
            }
        }
        Process::Browser => {
            log::warn!("the browser process of the runtime ended, as the page of tab {tab} says ({}): the pages are made again", args.how());
            lost.set(true);
            Some(Event::Crashed { tab })
        }
        Process::Other => {
            log::info!("a process of the runtime ended in the page of tab {tab} (kind {kind}, {}), and nothing is done", args.how());
            None
        }
    }
}

/// The handler of the processes of the runtime that end, which brings back the page that the system calls it with.
fn died_handler(tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>, lost: &Rc<Cell<bool>>) -> ICoreWebView2ProcessFailedEventHandler {
    let (handler_events, going, lost) = (events.clone(), going.clone(), lost.clone());
    ProcessFailedEventHandler::create(Box::new(move |page, args| wire::tell(&handler_events, || on_died(&args?, tab, &going, &lost, Instant::now(), &page?))))
}

/// Where a page is, as a handler asks the page itself.
pub(super) trait Where {
    /// The address of the page's document, in the system's own form.
    fn source(&self) -> Result<String, String>;
}

impl Where for ICoreWebView2 {
    fn source(&self) -> Result<String, String> {
        let mut text = PWSTR::null();
        // SAFETY: a call on an interface that is alive, from the thread that made it; the call writes a text that is the caller's to free, which `take_pwstr` does.
        unsafe { self.Source(&mut text) }.map_err(its("Source"))?;
        Ok(take_pwstr(text))
    }
}

/// What a handler does when the system says that the address of the page of `tab` changed: where the page is is kept (`Going::is_at`), for a page that has to be made again where this one was. What the window is
/// told of the change is `on_changed`'s.
fn on_source(page: &dyn Where, tab: TabId, going: &RefCell<Going>) {
    match page.source() {
        Ok(uri) => going.borrow_mut().is_at(&uri),
        Err(why) => log::debug!("where the page of tab {tab} is could not be read: {why}"),
    }
}

/// The handler of the changes of the address of the page.
fn source_handler(tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>) -> ICoreWebView2SourceChangedEventHandler {
    let (handler_events, going) = (events.clone(), going.clone());
    SourceChangedEventHandler::create(Box::new(move |page, _args| {
        wire::tell_all(&handler_events, || {
            if let Some(page) = &page {
                on_source(page, tab, &going);
            }
            on_changed(or_nowhere(&page), tab, &going)
        })
    }))
}

/// The handlers that a page has, with what it takes to take them away.
pub(super) struct Watching {
    view: ICoreWebView2,
    /// The numbers that the system gave each handler when it was added (`remove_X` takes them away); none for one that was not added.
    starting: Cell<Option<i64>>,
    frame_starting: Cell<Option<i64>>,
    completed: Cell<Option<i64>>,
    new_window: Cell<Option<i64>>,
    download: Cell<Option<i64>>,
    source: Cell<Option<i64>>,
    died: Cell<Option<i64>>,
    content: Cell<Option<i64>>,
    title: Cell<Option<i64>>,
    history: Cell<Option<i64>>,
}

impl Watching {
    /// Adds the handlers of the page of `tab`, which is `view`. `lost` is set when the browser process of the runtime ends (`on_died`). A page that cannot be given all of them is a page that cannot be held to what it may do:
    /// none stays, and the page is not used.
    pub(super) fn add(view: &ICoreWebView2, tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>, lost: &Rc<Cell<bool>>) -> Result<Watching, String> {
        let watching = Watching {
            view: view.clone(),
            starting: Cell::new(None),
            frame_starting: Cell::new(None),
            completed: Cell::new(None),
            new_window: Cell::new(None),
            download: Cell::new(None),
            source: Cell::new(None),
            died: Cell::new(None),
            content: Cell::new(None),
            title: Cell::new(None),
            history: Cell::new(None),
        };
        match watching.add_all(tab, events, going, lost) {
            Ok(()) => Ok(watching),
            Err(why) => {
                watching.stop();
                Err(why)
            }
        }
    }

    fn add_all(&self, tab: TabId, events: &Arc<Events>, going: &Rc<RefCell<Going>>, lost: &Rc<Cell<bool>>) -> Result<(), String> {
        let mut token = 0i64;
        // SAFETY: calls on a view that is alive, from the thread that made it; each handler is a live object that the call takes its own reference to.
        unsafe { self.view.add_NavigationStarting(&start_handler(Place::Main, tab, events, going), &mut token) }.map_err(its("add_NavigationStarting"))?;
        self.starting.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_FrameNavigationStarting(&start_handler(Place::Frame, tab, events, going), &mut token) }.map_err(its("add_FrameNavigationStarting"))?;
        self.frame_starting.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_NavigationCompleted(&completed_handler(tab, events, going), &mut token) }.map_err(its("add_NavigationCompleted"))?;
        self.completed.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_NewWindowRequested(&window_handler(tab, events), &mut token) }.map_err(its("add_NewWindowRequested"))?;
        self.new_window.set(Some(token));
        let downloads: ICoreWebView2_4 = self.view.cast().map_err(its("the page's interface of downloads"))?;
        // SAFETY: as above.
        unsafe { downloads.add_DownloadStarting(&download_handler(tab, events), &mut token) }.map_err(its("add_DownloadStarting"))?;
        self.download.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_SourceChanged(&source_handler(tab, events, going), &mut token) }.map_err(its("add_SourceChanged"))?;
        self.source.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_ProcessFailed(&died_handler(tab, events, going, lost), &mut token) }.map_err(its("add_ProcessFailed"))?;
        self.died.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_ContentLoading(&commit_handler(tab, events, going), &mut token) }.map_err(its("add_ContentLoading"))?;
        self.content.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_DocumentTitleChanged(&title_handler(tab, events, going), &mut token) }.map_err(its("add_DocumentTitleChanged"))?;
        self.title.set(Some(token));
        // SAFETY: as above.
        unsafe { self.view.add_HistoryChanged(&history_handler(tab, events, going), &mut token) }.map_err(its("add_HistoryChanged"))?;
        self.history.set(Some(token));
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
        if let Some(token) = self.source.take() {
            note("SourceChanged", unsafe { self.view.remove_SourceChanged(token) });
        }
        if let Some(token) = self.died.take() {
            note("ProcessFailed", unsafe { self.view.remove_ProcessFailed(token) });
        }
        if let Some(token) = self.content.take() {
            note("ContentLoading", unsafe { self.view.remove_ContentLoading(token) });
        }
        if let Some(token) = self.title.take() {
            note("DocumentTitleChanged", unsafe { self.view.remove_DocumentTitleChanged(token) });
        }
        if let Some(token) = self.history.take() {
            note("HistoryChanged", unsafe { self.view.remove_HistoryChanged(token) });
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
    use super::super::super::Go;
    use super::super::super::model::{Change, Refusal};
    use super::super::read::Face;
    use super::*;

    /// The start of a navigation that writes whether it was cancelled, and refuses to read or to cancel where it is told to.
    struct Attempt {
        uri: Result<String, String>,
        refuses_cancel: bool,
        cancelled: Cell<bool>,
        id: u64,
        person: bool,
    }

    impl Attempt {
        fn to(uri: &str) -> Attempt {
            Attempt { uri: Ok(uri.to_string()), refuses_cancel: false, cancelled: Cell::new(false), id: 1, person: true }
        }
    }

    impl Start for Attempt {
        fn uri(&self) -> Result<String, String> {
            self.uri.clone()
        }

        fn id(&self) -> u64 {
            self.id
        }

        fn by_a_person(&self) -> bool {
            self.person
        }

        fn cancel(&self) -> Result<(), String> {
            self.cancelled.set(true);
            if self.refuses_cancel { Err("the navigation is past cancelling".to_string()) } else { Ok(()) }
        }
    }

    /// What the window hears of the start of a navigation in the page of tab 4, which says where it is by `page`.
    fn heard_on(args: &Attempt, page: &Face, place: Place, going: &RefCell<Going>) -> Vec<Event> {
        on_start(args, page, place, 4, going)
    }

    fn heard(args: &Attempt, place: Place, going: &RefCell<Going>) -> Vec<Event> {
        heard_on(args, &Face::at("https://example.com/", "Example", false, false), place, going)
    }

    /// What the window hears of a page of tab `tab` that says these things of itself.
    fn page(tab: u32, changes: Vec<Change>) -> Vec<Event> {
        changes.into_iter().map(|change| Event::Page { tab, change }).collect()
    }

    /// A page at rest that the window was told all about: what the reading of it has seen is not told again.
    fn at_rest() -> (RefCell<Going>, Face) {
        let (going, face) = (RefCell::new(Going::default()), Face::at("https://example.com/", "Example", false, false));
        let _ = going.borrow_mut().reading().changed(&face);
        (going, face)
    }

    #[test]
    fn a_start_that_a_page_may_make_is_left_alone_and_the_window_hears_only_that_the_page_loads() {
        for (place, uri, loads) in [
            (Place::Main, "https://example.com/a?b=c", true),
            (Place::Main, "about:blank", true),
            (Place::Frame, "https://example.com/embed", false),
            (Place::Frame, "data:text/html,x", false),
            (Place::Frame, "blob:https://example.com/9", false),
        ] {
            let going = RefCell::new(Going::default());
            let args = Attempt::to(uri);
            let told = if loads { page(4, vec![Change::Loading(true)]) } else { Vec::new() };
            assert_eq!(heard(&args, place, &going), told, "{uri}");
            assert!(!args.cancelled.get(), "{uri}: followed");
        }
    }

    #[test]
    fn a_start_that_leaves_the_web_is_cancelled_and_the_window_is_told_what_was_refused_and_that_no_page_loads() {
        let going = RefCell::new(Going::default());
        for uri in ["file:///C:/Windows/win.ini", "mailto:a@b.c", "javascript:alert(1)", "ms-settings:display", "https://example.com@elsewhere.test/"] {
            let args = Attempt::to(uri);
            assert_eq!(heard(&args, Place::Main, &going), vec![Event::Refused { tab: 4, what: Refusal::Address }], "{uri}");
            assert!(args.cancelled.get(), "{uri}: cancelled");
        }
    }

    #[test]
    fn a_frame_that_is_stopped_is_cancelled_and_the_window_is_not_told() {
        let going = RefCell::new(Going::default());
        let args = Attempt::to("file:///C:/Windows/win.ini");
        assert_eq!(heard(&args, Place::Frame, &going), Vec::new());
        assert!(args.cancelled.get());
    }

    #[test]
    fn an_address_that_cannot_be_read_is_not_followed_and_the_window_is_not_told() {
        let going = RefCell::new(Going::default());
        let args = Attempt { uri: Err("the system gave no text".to_string()), ..Attempt::to("") };
        assert_eq!(heard(&args, Place::Main, &going), Vec::new());
        assert!(args.cancelled.get(), "a page that cannot be vetted goes nowhere");
    }

    #[test]
    fn a_navigation_that_is_not_followed_and_cannot_be_cancelled_is_the_end_of_the_web_view() {
        let going = RefCell::new(Going::default());
        let args = Attempt { refuses_cancel: true, ..Attempt::to("file:///C:/Windows/win.ini") };
        match heard(&args, Place::Main, &going).as_slice() {
            [Event::Down { why }] => assert!(why.contains("tab 4") && why.contains("could not be cancelled") && why.contains("past cancelling"), "{why}"),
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

    // Mended to the NEW fact: a window that a page opens by itself used to be dropped with no word (`None`); the window is now told why none opened.
    #[test]
    fn a_window_that_a_page_opens_by_itself_is_handled_and_is_no_tab_and_the_window_is_told_why() {
        let request = Request::to("https://example.com/auto", false);
        assert_eq!(on_window(&request, 4), Some(Event::Refused { tab: 4, what: Refusal::Popup }));
        assert!(request.handled.get());
    }

    // Mended to the NEW fact: an address that leaves the web, asked for by a press, used to be dropped with no word; it says what a link that leaves the web says. A blank window stays quiet.
    #[test]
    fn a_window_at_an_address_that_is_no_page_of_the_web_is_handled_and_is_no_tab_and_a_press_is_told_why() {
        for uri in ["mailto:a@b.c", "javascript:alert(1)", "file:///C:/Windows/win.ini"] {
            let request = Request::to(uri, true);
            assert_eq!(on_window(&request, 4), Some(Event::Refused { tab: 4, what: Refusal::Address }), "{uri}");
            assert!(request.handled.get(), "{uri}");
        }
        for uri in ["about:blank", ""] {
            let request = Request::to(uri, true);
            assert_eq!(on_window(&request, 4), None, "{uri:?}");
            assert!(request.handled.get(), "{uri:?}");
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

    /// The end of a navigation (number 1, as `Attempt` starts them), with the three things that a handler reads of it.
    struct Finish {
        success: bool,
        status: i32,
        http: u16,
        id: u64,
    }

    impl Finish {
        fn of(success: bool, status: i32, http: u16) -> Finish {
            Finish { success, status, http, id: 1 }
        }
    }

    impl Ended for Finish {
        fn id(&self) -> u64 {
            self.id
        }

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
        let (going, face) = at_rest();
        assert_eq!(on_completed(&Finish::of(false, 13, 0), &face, 4, &going), page(4, vec![Change::Failed("The server's name could not be found".to_string())]));
        let (going, face) = at_rest();
        assert_eq!(on_completed(&Finish::of(false, 0, 0), &face, 9, &going), page(9, vec![Change::Failed("The page could not be loaded".to_string())]));
    }

    #[test]
    fn a_page_that_loaded_or_was_stopped_or_was_answered_by_a_server_with_an_error_is_not_told_as_a_failure() {
        for (success, status, http) in [(true, 0, 200), (true, 0, 0), (false, 9, 0), (false, 14, 0), (false, 0, 404), (false, 0, 500)] {
            let (going, face) = at_rest();
            assert_eq!(on_completed(&Finish::of(success, status, http), &face, 4, &going), Vec::new(), "success {success}, status {status}, http {http}");
        }
    }

    #[test]
    fn the_blank_page_that_the_tab_asked_for_is_followed_and_goes_through_the_handler_as_any_start_does() {
        let going = RefCell::new(Going::default());
        going.borrow_mut().asks_for_blank();
        let own = "data:text/html;charset=utf-8;base64,PCFkb2N0eXBlIGh0bWw+";
        for told in [page(4, vec![Change::Loading(true)]), Vec::new()] {
            let args = Attempt::to(own);
            assert_eq!(heard(&args, Place::Main, &going), told, "the page loads, and is told to once");
            assert!(!args.cancelled.get());
        }
        let other = Attempt::to("data:text/html;charset=utf-8;base64,PGI+eDwvYj4=");
        assert!(matches!(heard(&other, Place::Main, &going).as_slice(), [Event::Refused { .. }]));
        assert!(other.cancelled.get());
    }

    #[test]
    fn a_navigation_that_is_followed_tells_the_window_that_the_page_loads_and_its_end_that_it_stopped() {
        let (going, face) = at_rest();
        assert_eq!(heard_on(&Attempt::to("https://example.com/b"), &face, Place::Main, &going), page(4, vec![Change::Loading(true)]));
        assert_eq!(on_completed(&Finish::of(true, 0, 200), &face, 4, &going), page(4, vec![Change::Loading(false)]));
    }

    #[test]
    fn a_navigation_that_the_handler_cancelled_is_no_load_and_its_end_says_nothing_of_the_page() {
        let (going, face) = at_rest();
        assert_eq!(heard_on(&Attempt::to("mailto:a@b.c"), &face, Place::Main, &going), vec![Event::Refused { tab: 4, what: Refusal::Address }]);
        assert_eq!(on_completed(&Finish::of(false, 14, 0), &face, 4, &going), Vec::new(), "the end of a navigation that was cancelled says `operation cancelled`");
    }

    /// The commit of a document, with its number and whether it is the system's page of an error.
    struct Commit {
        id: u64,
        error: bool,
    }

    impl Committed for Commit {
        fn id(&self) -> u64 {
            self.id
        }

        fn error_page(&self) -> bool {
            self.error
        }
    }

    #[test]
    fn a_page_of_an_error_is_told_as_failed_when_it_commits_and_the_systems_own_try_again_is_no_load() {
        let (going, face) = at_rest();
        let gone = "https://gone.invalid/";
        assert_eq!(heard_on(&Attempt::to(gone), &face, Place::Main, &going), page(4, vec![Change::Loading(true)]));
        face.show(gone, "Example", false, false);
        assert_eq!(on_commit(&Commit { id: 1, error: true }, &face, 4, &going), page(4, vec![Change::Url(gone.to_string()), Change::Failed("The page could not be loaded".to_string())]));
        assert_eq!(on_completed(&Finish::of(false, 13, 0), &face, 4, &going), page(4, vec![Change::Failed("The server's name could not be found".to_string())]));
        // A second later the system loads the page of the error again, with no word of a person, at the address that the page is at, and ends it as `connection aborted`.
        let again = Attempt { person: false, id: 2, ..Attempt::to(gone) };
        assert_eq!(heard_on(&again, &face, Place::Main, &going), Vec::new());
        assert_eq!(on_completed(&Finish { id: 2, ..Finish::of(false, 9, 0) }, &face, 4, &going), Vec::new());
    }

    #[test]
    fn what_the_page_says_of_itself_is_told_as_it_changes_in_the_order_address_title_history() {
        let (going, face) = at_rest();
        assert_eq!(heard_on(&Attempt::to("https://example.com/b"), &face, Place::Main, &going), page(4, vec![Change::Loading(true)]));
        face.show("https://example.com/b", "B", true, false);
        assert_eq!(on_changed(&face, 4, &going), page(4, vec![Change::Url("https://example.com/b".to_string()), Change::Title("B".to_string()), Change::History { back: true, forward: false }]));
        assert_eq!(on_changed(&face, 4, &going), Vec::new(), "what the window was told is not told again");
    }

    #[test]
    fn a_handler_that_is_given_no_page_still_cancels_and_still_tells_how_a_load_ended() {
        let going = RefCell::new(Going::default());
        let args = Attempt::to("mailto:a@b.c");
        assert_eq!(on_start(&args, or_nowhere(&None), Place::Main, 4, &going), vec![Event::Refused { tab: 4, what: Refusal::Address }]);
        assert!(args.cancelled.get());
        assert_eq!(on_completed(&Finish::of(false, 13, 0), or_nowhere(&None), 4, &going), page(4, vec![Change::Failed("The server's name could not be found".to_string())]));
        assert_eq!(on_changed(or_nowhere(&None), 4, &going), Vec::new(), "a page that says nothing has no address, title or history to tell");
    }

    /// A process that ended, with the kind that the system gave (or the reason that it could not be read).
    struct Death(Result<i32, String>);

    impl Died for Death {
        fn kind(&self) -> Result<i32, String> {
            self.0.clone()
        }

        fn how(&self) -> String {
            "reason 3, exit code 0x80000003".to_string()
        }
    }

    /// The page as a handler brings it back: it counts the reloads, writes down the addresses that it is told to go to, refuses both where it is told to, and writes down any other call that it is asked.
    #[derive(Default)]
    struct Pane {
        reloads: Cell<u32>,
        refuses: bool,
        /// The addresses that the page was told to go to, in order.
        went: RefCell<Vec<String>>,
        other: RefCell<Vec<&'static str>>,
    }

    impl Browse for Pane {
        fn navigate(&self, url: &str) -> Result<(), String> {
            self.went.borrow_mut().push(url.to_string());
            self.other.borrow_mut().push("navigate");
            if self.refuses { Err("the page is past going anywhere".to_string()) } else { Ok(()) }
        }

        fn back(&self) -> Result<(), String> {
            self.other.borrow_mut().push("back");
            Ok(())
        }

        fn forward(&self) -> Result<(), String> {
            self.other.borrow_mut().push("forward");
            Ok(())
        }

        fn reload(&self) -> Result<(), String> {
            self.reloads.set(self.reloads.get() + 1);
            if self.refuses { Err("the page is past loading again".to_string()) } else { Ok(()) }
        }

        fn hard_reload(&self) -> Result<(), String> {
            self.other.borrow_mut().push("hard reload");
            Ok(())
        }

        fn stop(&self) -> Result<(), String> {
            self.other.borrow_mut().push("stop");
            Ok(())
        }
    }

    /// What the window hears when a process of kind `kind` ended in the page of tab 4 at `now`.
    fn died(kind: i32, going: &RefCell<Going>, lost: &Cell<bool>, now: Instant, pane: &Pane) -> Option<Event> {
        on_died(&Death(Ok(kind)), 4, going, lost, now, pane)
    }

    fn seconds_after(start: Instant, seconds: u64) -> Instant {
        start + std::time::Duration::from_secs(seconds)
    }

    #[test]
    fn a_page_whose_process_ended_is_loaded_again_and_the_window_is_told() {
        for kind in [1, 3] {
            let (going, lost, pane) = (RefCell::new(Going::default()), Cell::new(false), Pane::default());
            assert_eq!(died(kind, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }), "kind {kind}");
            assert_eq!(pane.reloads.get(), 1, "kind {kind}: the page is loaded again");
            assert!(!lost.get(), "kind {kind}: the browser is still there");
            assert!(pane.other.borrow().is_empty(), "kind {kind}: nothing else is asked of the page: {:?}", pane.other.borrow());
        }
    }

    #[test]
    fn the_end_of_the_browser_process_loads_nothing_marks_the_environment_as_lost_and_the_window_is_told() {
        let (going, lost, pane) = (RefCell::new(Going::default()), Cell::new(false), Pane::default());
        assert_eq!(died(0, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }));
        assert!(lost.get(), "the tabs are to make the environment again");
        assert_eq!(pane.reloads.get(), 0, "a page that is gone with its browser is not asked anything");
        assert!(pane.other.borrow().is_empty());
    }

    #[test]
    fn a_process_that_the_runtime_mends_by_itself_or_a_page_that_is_only_busy_is_written_down_and_no_more() {
        for kind in [2, 4, 5, 6, 7, 8, 9, 10, -1] {
            let (going, lost, pane) = (RefCell::new(Going::default()), Cell::new(false), Pane::default());
            assert_eq!(died(kind, &going, &lost, Instant::now(), &pane), None, "kind {kind}");
            assert_eq!(pane.reloads.get(), 0, "kind {kind}");
            assert!(!lost.get(), "kind {kind}");
            assert!(pane.other.borrow().is_empty(), "kind {kind}");
        }
    }

    #[test]
    fn a_page_whose_process_ends_again_and_again_is_loaded_again_three_times_in_a_minute_and_then_left_on_the_systems_own_page() {
        let (start, going, lost, pane) = (Instant::now(), RefCell::new(Going::default()), Cell::new(false), Pane::default());
        for second in [0, 1, 2] {
            assert_eq!(died(1, &going, &lost, seconds_after(start, second), &pane), Some(Event::Crashed { tab: 4 }), "second {second}");
        }
        assert_eq!(died(1, &going, &lost, seconds_after(start, 3), &pane), None, "the fourth in a minute is left as it is, and the window is not told that the page was loaded again when it was not");
        assert_eq!(pane.reloads.get(), 3);
        assert_eq!(died(1, &going, &lost, seconds_after(start, 61), &pane), Some(Event::Crashed { tab: 4 }), "a page that is left for a while is loaded again");
        assert_eq!(pane.reloads.get(), 4);
    }

    #[test]
    fn the_end_of_the_browser_process_is_not_counted_against_the_page_that_is_loaded_again() {
        let (start, going, lost, pane) = (Instant::now(), RefCell::new(Going::default()), Cell::new(false), Pane::default());
        for second in 0..5 {
            assert_eq!(died(0, &going, &lost, seconds_after(start, second), &pane), Some(Event::Crashed { tab: 4 }), "every page of the environment says that the browser ended");
        }
        assert_eq!(died(1, &going, &lost, seconds_after(start, 5), &pane), Some(Event::Crashed { tab: 4 }));
        assert_eq!(pane.reloads.get(), 1);
    }

    #[test]
    fn a_reload_that_the_page_refuses_is_written_down_and_the_window_is_not_told_that_the_page_was_loaded_again() {
        let (going, lost, pane) = (RefCell::new(Going::default()), Cell::new(false), Pane { refuses: true, ..Pane::default() });
        assert_eq!(died(1, &going, &lost, Instant::now(), &pane), None);
        assert_eq!(pane.reloads.get(), 1, "it was asked");
        assert!(!lost.get());
    }

    #[test]
    fn a_kind_that_cannot_be_read_leaves_the_page_as_it_is() {
        let (going, lost, pane) = (RefCell::new(Going::default()), Cell::new(false), Pane::default());
        assert_eq!(on_died(&Death(Err("the system gave no kind".to_string())), 4, &going, &lost, Instant::now(), &pane), None);
        assert_eq!(pane.reloads.get(), 0);
        assert!(!lost.get());
    }

    /// A page that says where it is, or why it cannot.
    struct Here(Result<String, String>);

    impl Where for Here {
        fn source(&self) -> Result<String, String> {
            self.0.clone()
        }
    }

    #[test]
    fn where_the_page_is_comes_from_the_system_and_what_it_says_that_is_no_place_for_a_page_changes_nothing() {
        let going = RefCell::new(Going::default());
        on_source(&Here(Ok("https://example.com/a#b".to_string())), 4, &going);
        assert_eq!(going.borrow().address().as_deref(), Some("https://example.com/a#b"));
        on_source(&Here(Ok("data:text/html;charset=utf-8;base64,PCFkb2N0eXBlIGh0bWw+".to_string())), 4, &going);
        on_source(&Here(Err("the system gave no text".to_string())), 4, &going);
        assert_eq!(going.borrow().address().as_deref(), Some("https://example.com/a#b"), "an address that cannot be read and a document that is not of the web leave the place where it was");
        // Mended to the new fact: the blank page is no longer one of those that leave the place where it was. A page that went back to it is at no address, and a page that is brought back is not taken to the one that it left.
        on_source(&Here(Ok("about:blank".to_string())), 4, &going);
        assert_eq!(going.borrow().address(), None, "the page went back to its blank page");
        on_source(&Here(Ok("https://example.com/c".to_string())), 4, &going);
        assert_eq!(going.borrow().address().as_deref(), Some("https://example.com/c"));
    }

    /// A page whose last say of where it is was `at`, as the handlers of its notifications leave it (`on_source`).
    fn standing_at(at: &str) -> RefCell<Going> {
        let going = RefCell::new(Going::default());
        on_source(&Here(Ok(at.to_string())), 4, &going);
        going
    }

    #[test]
    fn a_page_that_was_at_an_address_is_brought_back_to_it_by_a_request_for_it_and_never_by_a_reload() {
        for kind in [1, 3] {
            let (going, lost, pane) = (standing_at("https://example.com/a?b=c#d"), Cell::new(false), Pane::default());
            assert_eq!(died(kind, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }), "kind {kind}");
            assert_eq!(*pane.went.borrow(), ["https://example.com/a?b=c#d"], "kind {kind}: the page is taken to the address that it was at");
            assert_eq!(pane.reloads.get(), 0, "kind {kind}: a reload asks again for what the page's last document was made by, and a form that was sent is not sent again by no one's asking");
            assert!(!lost.get(), "kind {kind}: the browser is still there");
            assert_eq!(going.borrow().address().as_deref(), Some("https://example.com/a?b=c#d"), "kind {kind}: the page is still where it was");
        }
    }

    #[test]
    fn a_page_that_had_gone_back_to_its_blank_page_is_loaded_again_and_not_taken_to_the_address_that_it_left() {
        let going = standing_at("https://example.com/left");
        on_source(&Here(Ok("about:blank".to_string())), 4, &going);
        let (lost, pane) = (Cell::new(false), Pane::default());
        assert_eq!(died(1, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }));
        assert_eq!((pane.reloads.get(), pane.went.borrow().len()), (1, 0), "the blank page is loaded again, which asks nothing of the web");
    }

    #[test]
    fn a_page_that_cannot_be_taken_back_to_its_address_is_written_down_and_not_reloaded_instead_nor_told_as_brought_back() {
        let going = standing_at("https://example.com/a");
        let (lost, pane) = (Cell::new(false), Pane { refuses: true, ..Pane::default() });
        assert_eq!(died(1, &going, &lost, Instant::now(), &pane), None);
        assert_eq!((pane.went.borrow().len(), pane.reloads.get()), (1, 0), "the request for the address was asked once, and no reload was tried in its place");
        assert!(!lost.get());
    }

    #[test]
    fn a_page_at_an_address_whose_process_ends_again_and_again_is_taken_there_three_times_in_a_minute_and_then_left() {
        let (start, going, lost, pane) = (Instant::now(), standing_at("https://example.com/loop"), Cell::new(false), Pane::default());
        for second in [0, 1, 2] {
            assert_eq!(died(1, &going, &lost, seconds_after(start, second), &pane), Some(Event::Crashed { tab: 4 }), "second {second}");
        }
        assert_eq!(died(3, &going, &lost, seconds_after(start, 3), &pane), None, "a fourth in a minute, of either kind, is left as it is: the count is the page's, not the kind's");
        assert_eq!((pane.went.borrow().len(), pane.reloads.get()), (3, 0), "no fourth request, and no retry in another form");
        assert_eq!(died(1, &going, &lost, seconds_after(start, 61), &pane), Some(Event::Crashed { tab: 4 }), "the person's page is brought back again after a while");
        assert_eq!(pane.went.borrow().len(), 4);
    }

    const TYPED: &str = "https://typed.example/a?b=c";

    /// A page whose last say of where it is was `says` (none where it said nothing), and that was told to go to `TYPED` after, as a tab does it (`nav::go`): a page that the person typed an address in.
    fn sent_over(says: Option<&str>) -> RefCell<Going> {
        let going = RefCell::new(Going::default());
        if let Some(at) = says {
            on_source(&Here(Ok(at.to_string())), 4, &going);
        }
        going.borrow_mut().sent_to(TYPED);
        going
    }

    #[test]
    fn a_page_that_was_sent_to_an_address_before_it_said_that_it_is_at_one_is_taken_to_that_address_and_not_reloaded() {
        for (kind, says) in [(1, None), (3, None), (1, Some("about:blank")), (3, Some("about:blank"))] {
            let (going, lost, pane) = (sent_over(says), Cell::new(false), Pane::default());
            for end in 1..=2 {
                assert_eq!(died(kind, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }), "kind {kind}, said {says:?}, end {end}");
                assert_eq!(pane.went.borrow().len(), end, "kind {kind}, said {says:?}: the page is taken to the address that it was sent to, again at each end until it says that it is at one");
            }
            assert_eq!(*pane.went.borrow(), [TYPED, TYPED], "kind {kind}, said {says:?}");
            assert_eq!(pane.reloads.get(), 0, "kind {kind}, said {says:?}: neither the blank page that the page left nor a document that nothing made is loaded again, which would lose the address");
            assert!(!lost.get(), "kind {kind}, said {says:?}: the browser is still there");
        }
    }

    #[test]
    fn a_page_that_said_that_it_is_at_an_address_is_taken_there_and_not_to_the_one_that_it_was_sent_to_after() {
        let (going, lost, pane) = (standing_at("https://reached.example/1"), Cell::new(false), Pane::default());
        going.borrow_mut().sent_to(TYPED);
        assert_eq!(died(1, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }));
        assert_eq!(*pane.went.borrow(), ["https://reached.example/1"], "what the page said wins over what it was sent to");
        on_source(&Here(Ok(TYPED.to_string())), 4, &going);
        assert_eq!(died(1, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }));
        assert_eq!(*pane.went.borrow(), ["https://reached.example/1", TYPED], "and the page is taken to the address that was sent once it says that it is at it");
        assert_eq!(pane.reloads.get(), 0);
    }

    #[test]
    fn a_page_that_was_stopped_after_it_was_sent_to_an_address_is_loaded_again_and_not_taken_to_it() {
        let (going, lost, pane) = (sent_over(Some("about:blank")), Cell::new(false), Pane::default());
        going.borrow_mut().no_longer_bound();
        assert_eq!(died(1, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }));
        assert_eq!((pane.went.borrow().len(), pane.reloads.get()), (0, 1), "the blank page is loaded again, and what the person stopped is not gone to");
    }

    /// An address that a page said it is at.
    const SAID: &str = "https://reached.example/1";

    /// A page of tab 4 that said where it is by the events of its first navigation (the start, the change of its address, the commit of its document, the end), and that a person then typed `TYPED` over: the tab sent it
    /// there (`nav::go`), and the system started that navigation (number 2), which has not committed. What the page was asked until now is forgotten.
    fn typed_over() -> (RefCell<Going>, Face, Pane) {
        let (going, face, pane) = (RefCell::new(Going::default()), Face::at(SAID, "Said", false, false), Pane::default());
        assert_eq!(heard_on(&Attempt::to(SAID), &face, Place::Main, &going), page(4, vec![Change::Loading(true)]));
        on_source(&face, 4, &going);
        let _ = on_commit(&Commit { id: 1, error: false }, &face, 4, &going);
        let _ = on_completed(&Finish::of(true, 0, 200), &face, 4, &going);
        assert_eq!(nav::go(&pane, &going, &Go::Url(TYPED.to_string())), Ok(()));
        pane.went.borrow_mut().clear();
        pane.other.borrow_mut().clear();
        assert_eq!(heard_on(&Attempt { id: 2, ..Attempt::to(TYPED) }, &face, Place::Main, &going), page(4, vec![Change::Loading(true)]));
        (going, face, pane)
    }

    #[test]
    fn a_page_whose_process_ends_while_an_address_that_was_typed_over_it_is_on_its_way_is_taken_to_that_address_and_not_back_to_the_one_that_it_said() {
        for kind in [1, 3] {
            let ((going, face, pane), lost) = (typed_over(), Cell::new(false));
            assert_eq!(died(kind, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }), "kind {kind}");
            assert_eq!(*pane.went.borrow(), [TYPED], "kind {kind}: the page is taken to the address that the person is waiting for, by a request for it");
            assert_eq!((pane.reloads.get(), pane.other.borrow().len()), (0, 1), "kind {kind}: not reloaded, and nothing else asked of it: the request is the call");
            assert!(!lost.get(), "kind {kind}: the browser is still there");
            // The system ends the navigation that the request replaced and starts the request, which commits: the page then says that it is at the address, and the next end takes it there as well.
            let _ = on_completed(&Finish { id: 2, ..Finish::of(false, 9, 0) }, &face, 4, &going);
            assert_eq!(heard_on(&Attempt { id: 3, ..Attempt::to(TYPED) }, &face, Place::Main, &going), page(4, vec![Change::Loading(true)]), "kind {kind}");
            face.show(TYPED, "Typed", true, false);
            on_source(&face, 4, &going);
            let _ = on_commit(&Commit { id: 3, error: false }, &face, 4, &going);
            let _ = on_completed(&Finish { id: 3, ..Finish::of(true, 0, 200) }, &face, 4, &going);
            assert_eq!(died(kind, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }), "kind {kind}");
            assert_eq!(*pane.went.borrow(), [TYPED, TYPED], "kind {kind}: the page that said that it is at the address is taken to it");
        }
    }

    #[test]
    fn an_address_that_was_typed_over_a_page_is_not_where_it_is_taken_once_its_navigation_ended_with_no_document_or_the_person_stopped_it() {
        for kind in [1, 3] {
            for how in ["ended with no document", "stopped"] {
                let ((going, face, pane), lost) = (typed_over(), Cell::new(false));
                if how == "stopped" {
                    assert_eq!(nav::go(&pane, &going, &Go::Stop), Ok(()), "kind {kind}");
                }
                // A stop is followed by the end of the navigation that was stopped, as `connection aborted`; a download that is refused ends its navigation the same way.
                let _ = on_completed(&Finish { id: 2, ..Finish::of(false, 9, 0) }, &face, 4, &going);
                assert_eq!(died(kind, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }), "kind {kind}, {how}");
                assert_eq!(*pane.went.borrow(), [SAID], "kind {kind}, {how}: what the page said is where it is taken");
                assert_eq!(pane.reloads.get(), 0, "kind {kind}, {how}");
            }
        }
    }

    #[test]
    fn the_end_of_the_browser_process_while_an_address_that_was_typed_over_a_page_is_on_its_way_asks_the_page_nothing_and_leaves_that_address_to_the_tab() {
        let ((going, _face, pane), lost) = (typed_over(), Cell::new(false));
        assert_eq!(died(0, &going, &lost, Instant::now(), &pane), Some(Event::Crashed { tab: 4 }));
        assert!(lost.get(), "the tabs are to make the environment again");
        assert_eq!((pane.went.borrow().len(), pane.reloads.get(), pane.other.borrow().len()), (0, 0, 0), "a page that is gone with its browser is asked nothing");
        assert_eq!(going.borrow().whereabouts(), nav::Whereabouts::Address(TYPED.to_string()), "the tab comes back at the address that was on its way, and not at the one that the page left");
    }

    #[test]
    fn a_page_whose_process_ends_again_and_again_while_its_address_is_on_its_way_is_taken_to_it_three_times_in_a_minute_and_then_left() {
        let (start, (going, face, pane), lost) = (Instant::now(), typed_over(), Cell::new(false));
        for (round, second) in [0u64, 1, 2].into_iter().enumerate() {
            assert_eq!(died(1, &going, &lost, seconds_after(start, second), &pane), Some(Event::Crashed { tab: 4 }), "second {second}");
            // The request is a navigation of its own that starts at once, and the one that it replaced ends before it does (what the system does).
            let (old, new) = (2 + round as u64, 3 + round as u64);
            let _ = on_completed(&Finish { id: old, ..Finish::of(false, 9, 0) }, &face, 4, &going);
            assert_eq!(heard_on(&Attempt { id: new, ..Attempt::to(TYPED) }, &face, Place::Main, &going), page(4, vec![Change::Loading(true)]), "second {second}");
        }
        assert_eq!(died(1, &going, &lost, seconds_after(start, 3), &pane), None, "a fourth in a minute is left as it is, and the window is not told that the page was brought back when it was not");
        assert_eq!((pane.went.borrow().len(), pane.reloads.get()), (3, 0), "three requests for the address, no fourth, and no reload in its place");
        assert_eq!(died(1, &going, &lost, seconds_after(start, 61), &pane), Some(Event::Crashed { tab: 4 }), "the page is brought back again after a while");
        assert_eq!(*pane.went.borrow(), [TYPED, TYPED, TYPED, TYPED]);
    }

    /// What the handlers of two tabs keep, and the one flag that their environment has: tab 1 is in front and tab 2 is behind, and each page is at an address of its own.
    struct Two {
        front: RefCell<Going>,
        behind: RefCell<Going>,
        front_pane: Pane,
        behind_pane: Pane,
        lost: Cell<bool>,
    }

    impl Two {
        fn new() -> Two {
            Two { front: standing_at("https://front.example/1"), behind: standing_at("https://behind.example/1"), front_pane: Pane::default(), behind_pane: Pane::default(), lost: Cell::new(false) }
        }

        /// A process of `kind` ends in the page in front (tab 1) at `now`: what the window hears.
        fn ends_in_front(&self, kind: i32, now: Instant) -> Option<Event> {
            on_died(&Death(Ok(kind)), 1, &self.front, &self.lost, now, &self.front_pane)
        }

        /// A process of `kind` ends in the page behind (tab 2) at `now`: what the window hears.
        fn ends_behind(&self, kind: i32, now: Instant) -> Option<Event> {
            on_died(&Death(Ok(kind)), 2, &self.behind, &self.lost, now, &self.behind_pane)
        }
    }

    /// How often a page was asked anything: the addresses it was told to go to, the reloads, and any other call.
    fn asked_of(pane: &Pane) -> (usize, u32, usize) {
        (pane.went.borrow().len(), pane.reloads.get(), pane.other.borrow().len())
    }

    #[test]
    fn the_process_of_one_of_two_pages_that_ends_brings_back_that_page_to_its_own_address_and_asks_the_other_nothing() {
        let (two, start) = (Two::new(), Instant::now());
        // The page in front goes on to another address; the page behind stays where it was.
        on_source(&Here(Ok("https://front.example/2".to_string())), 1, &two.front);
        assert_eq!(two.ends_behind(1, start), Some(Event::Crashed { tab: 2 }));
        assert_eq!(*two.behind_pane.went.borrow(), ["https://behind.example/1"]);
        assert_eq!(asked_of(&two.front_pane), (0, 0, 0), "the page in front was asked nothing");
        assert_eq!(two.ends_in_front(3, start), Some(Event::Crashed { tab: 1 }));
        assert_eq!(*two.front_pane.went.borrow(), ["https://front.example/2"], "the page in front is brought back to the address that it is at now, and not to the one of the page behind");
        assert_eq!(asked_of(&two.behind_pane), (1, 0, 1), "and the page behind is not asked again");
        assert!(!two.lost.get(), "no end of the process of a page is the end of the browser: the environment is not made again for it");
    }

    #[test]
    fn a_page_whose_process_ends_again_and_again_is_left_alone_and_the_page_of_the_other_tab_is_still_brought_back() {
        let (two, start) = (Two::new(), Instant::now());
        for second in [0, 1, 2] {
            assert_eq!(two.ends_behind(1, seconds_after(start, second)), Some(Event::Crashed { tab: 2 }), "second {second}");
        }
        assert_eq!(two.ends_behind(1, seconds_after(start, 3)), None, "a fourth time in a minute is left as it is");
        assert_eq!(two.ends_in_front(1, seconds_after(start, 3)), Some(Event::Crashed { tab: 1 }), "the other page has a count of its own: it is brought back");
        assert_eq!((asked_of(&two.behind_pane), asked_of(&two.front_pane)), ((3, 0, 3), (1, 0, 1)), "three requests for the address behind and one in front, and nobody was reloaded");
        assert!(!two.lost.get());
    }

    #[test]
    fn the_end_of_the_browser_process_is_said_by_every_page_asks_none_of_them_anything_and_marks_the_one_environment_as_lost() {
        let (two, start) = (Two::new(), Instant::now());
        assert_eq!(two.ends_behind(0, start), Some(Event::Crashed { tab: 2 }));
        assert!(two.lost.get(), "the tabs are to make the environment again");
        assert_eq!(two.ends_in_front(0, start), Some(Event::Crashed { tab: 1 }));
        assert_eq!((asked_of(&two.front_pane), asked_of(&two.behind_pane)), ((0, 0, 0), (0, 0, 0)), "a page that is gone with its browser is not asked anything: the tabs make it again where it was (`Tabs::mend`)");
        assert_eq!(two.front.borrow().address().as_deref(), Some("https://front.example/1"), "what each page was at is kept in its own state, for the tabs to read");
        assert_eq!(two.behind.borrow().address().as_deref(), Some("https://behind.example/1"));
    }
}
