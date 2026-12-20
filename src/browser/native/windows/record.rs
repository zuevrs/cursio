//! The record of the failed requests of a page, on the Windows page (`Host::record`): the script of the record (`capture::shim`) is put in the page's own world, and what it says reaches the window through the one channel that the
//! system's web view gives a page to speak to its host (`window.chrome.webview.postMessage`). What the script keeps and never keeps is `capture`'s, and what the window does with it is the window's: the Mac's host puts the same script in
//! the same way, and this file is where the system's own web view is asked to do it.
//!
//! NOTHING UNTIL THE PERSON ASKS. A page has no record, no handler of its messages and no script of ours until `start`, and each of them is gone again where the record ends (`stop`) or the page is let go of (`close`): a page that
//! posts to the host where no record asks for it is heard by nobody.
//!
//! THREE THINGS, IN AND OUT TOGETHER. The handler of what the page posts (`WebMessageReceived`) is added first, so that the script is never heard by nobody; then the script is registered for the documents that the page loads from now on
//! (`AddScriptToExecuteOnDocumentCreated`: the page's own world, at the start of every document, and of every frame of it, which is why the script leaves a frame that is not the top one alone); then the script is run in the
//! document that is there (`ExecuteScript`: the page that the person is looking at is the one that a record is asked for). A call that is refused takes back the ones that were made, and says which it was. The end is the same in the other
//! direction: the handler goes first, then the script, then the document that is there is told to stop (`capture::UNSHIM`: it puts back what it wrapped and talks no more).
//!
//! THE ID COMES LATER. The registration of a script is answered from the message loop, with the id that takes it away. A record that ends before the answer takes the script away when the answer comes (each record has a number of its own,
//! and an answer that is for one that is gone finds none in place), and an answer that is a failure is a record that is not in the pages to come: it is let go of, and the window is told (`Event::RecordLost`).
//!
//! THE PAGE'S OWN WORLD HEARS ANYONE. The web view has no call for a world of its own for these (`pick` has the protocol for that, and the record cannot use it: a request is wrapped where the page's own scripts make it), so a script of the
//! page can post what the record's script posts. What is heard is therefore bounded here (only a message that is a string, no longer than a message of the record can be, and no more of them than a record ever hears) and the window
//! reads every message as a stranger's (`capture::decode`: the record's word, the kinds, the sizes). A message is labelled with the tab whose page it came from and with no other.
//!
//! NO REPLAY. A record is in the page that it was put in, and in no other: where the page is made again (the browser process of the web view ended) the new page has none, and nothing here puts one in (`tabs`).
//!
//! WHAT HAS NO WINDOW IN IT. As for the pick, the files that make handlers do not name the window (`wire`), and the page's web view is behind `Scripts`, so that the order of the calls, what is heard and what is left unsaid are tests with a
//! stand-in that writes what it is asked.

use super::super::capture;
use super::super::model::TabId;
use super::super::{Event, Events};
use super::runtime;
use super::wire;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use webview2_com::{AddScriptToExecuteOnDocumentCreatedCompletedHandler, ExecuteScriptCompletedHandler, WebMessageReceivedEventHandler, take_pwstr};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// The most messages that one record passes on to the window. The script says at most 1,200 in a document and the record ends by itself at 500 requests, so a page that says more than this is talking for itself: the rest are
/// dropped, and the page's say is told in the log once.
const MOST_HEARD: usize = 4096;

/// What the record asks of the page's web view: the handler of what the page posts, the script for the documents to come, and the script for the document that is there. The system's own is `Wv2Scripts`; a test's is a stand-in
/// that writes what it is asked.
pub(super) trait Scripts {
    /// `source` is registered to run in the page's own world at the start of every document that the page loads from now on. `done` is called once, later or inside the call, with the id that the web view gave the script
    /// (what takes it away) or the words of why it was not kept, and what it answers is what the window is told. It is never called for a call that is refused at once, and not after the page is let go of.
    fn add(&self, source: &str, done: Added) -> Result<(), String>;
    /// The script that was given `id` is taken away: the documents that the page loads from now on do not have it.
    fn remove(&self, id: &str) -> Result<(), String>;
    /// `source` is run in the document that the page shows now, in the page's own world. How it ends is the log's.
    fn run(&self, source: &str) -> Result<(), String>;
    /// Listens to what the page's scripts post: `heard` is called with each message that is a string, each time that one comes, and what it answers is what the window is told. The answer here is what stops the listening.
    fn listen(&self, heard: Heard) -> Result<Unlisten, String>;
}

/// What the registration of a script is answered to: the id, or the words of why there is none, and what the window is to be told of it.
pub(super) type Added = Box<dyn FnOnce(Result<String, String>) -> Option<Event>>;

/// What a message of the page is heard by: its text, and the answer is what the window is to hear of it, if anything.
pub(super) type Heard = Box<dyn FnMut(&str) -> Option<Event>>;

/// What stops a listening.
pub(super) type Unlisten = Box<dyn FnOnce()>;

/// The record of one page: the script that it is asked to put in, and what that says.
pub(super) struct Record {
    shared: Rc<Shared>,
}

/// What the record's callbacks share. A callback holds it weakly, so that a page that is let go of is freed whatever the system still holds of the handlers that it was given.
struct Shared {
    /// The tab whose page this is: what the page says is labelled with it.
    tab: TabId,
    scripts: Box<dyn Scripts>,
    state: RefCell<State>,
}

#[derive(Default)]
struct State {
    /// The record that is in place, if one is.
    in_place: Option<InPlace>,
    /// How many records were begun in this page: each has the number that it was begun as, so that what is told by one that ended is nobody's.
    begun: u64,
    /// Whether the page was let go of: nothing is asked of it, said or heard after it.
    closed: bool,
}

/// A record that is in place.
struct InPlace {
    number: u64,
    /// The id that the web view gave the script for the documents to come: none until the registration is answered.
    id: Option<String>,
    /// What stops the listening to the page's messages.
    unlisten: Unlisten,
    /// How many messages the page said to this record that were of a size to be heard, whether they were passed on or not.
    said: usize,
}

impl Record {
    /// The record of the page of `tab`, whose web view is `scripts`. Nothing is asked of the page until `start`.
    pub(super) fn new(tab: TabId, scripts: Box<dyn Scripts>) -> Record {
        Record { shared: Rc::new(Shared { tab, scripts, state: RefCell::new(State::default()) }) }
    }

    /// A record is put in the page with `source`, the script that `capture::shim` makes: one that is in the page goes first, whichever way this goes, and a page has one. Where a call of the three is refused none is left in the
    /// page, and the words say which call it was.
    pub(super) fn start(&self, source: &str) -> Result<(), String> {
        if source.is_empty() {
            return Err("the record has no script to put in".to_string());
        }
        if self.shared.state.borrow().closed {
            return Err("the page was let go of".to_string());
        }
        self.shared.end(true);
        let number = {
            let mut state = self.shared.state.borrow_mut();
            state.begun += 1;
            state.begun
        };
        let weak = Rc::downgrade(&self.shared);
        let unlisten = self.shared.scripts.listen(Box::new(move |said| weak.upgrade()?.heard(number, said)))?;
        // The record is in place before the script is asked for: the system may answer inside the call.
        self.shared.state.borrow_mut().in_place = Some(InPlace { number, id: None, unlisten, said: 0 });
        let weak = Rc::downgrade(&self.shared);
        // A web view that answers inside the call with a failure has ended the record already (`added`): the document is not given a script that nobody is listening to.
        let put = self
            .shared
            .scripts
            .add(source, Box::new(move |outcome| weak.upgrade()?.added(number, outcome)))
            .and_then(|()| if self.shared.in_place_as(number) { self.shared.scripts.run(source) } else { Ok(()) });
        if let Err(why) = put {
            // Nothing was put in the document that is there, so it is not told to stop.
            self.shared.end(false);
            return Err(why);
        }
        Ok(())
    }

    /// The record is taken away, if one is in place: it is no more heard, its script is no more in the pages to come, and the page that is there is told to stop. Said where none is in place, it is no harm.
    pub(super) fn stop(&self) {
        self.shared.end(true);
    }

    /// Whether a record is in place now.
    pub(super) fn in_place(&self) -> bool {
        self.shared.state.borrow().in_place.is_some()
    }

    /// The page is let go of: the handler goes, and nothing is asked of the page, said or heard after it (the web view that is closing takes its scripts with it). Said twice, it is done once.
    pub(super) fn close(&self) {
        let record = {
            let mut state = self.shared.state.borrow_mut();
            state.closed = true;
            state.in_place.take()
        };
        if let Some(record) = record {
            (record.unlisten)();
        }
    }
}

impl Shared {
    /// The record that is in place is taken away, if there is one (whether there was). The handler goes first: nothing is heard from here on. Then the script of the documents to come, by its id (a script whose id has not come is taken
    /// away when it does: `added`), then the document that is there is told to stop where `stop_the_page` says so (a record that never got into the page has no document to tell).
    fn end(&self, stop_the_page: bool) -> bool {
        let Some(record) = self.state.borrow_mut().in_place.take() else { return false };
        (record.unlisten)();
        if let Some(id) = &record.id {
            self.take_away(id);
        }
        if stop_the_page && let Err(why) = self.scripts.run(capture::UNSHIM) {
            log::debug!("the page of tab {} was not told to stop recording: {why}", self.tab);
        }
        true
    }

    /// Whether the record that was begun as `number` is the one in place.
    fn in_place_as(&self, number: u64) -> bool {
        self.state.borrow().in_place.as_ref().is_some_and(|record| record.number == number)
    }

    fn take_away(&self, id: &str) {
        if let Err(why) = self.scripts.remove(id) {
            log::warn!("the record's script of tab {} was not taken away: {why}", self.tab);
        }
    }

    /// The registration of the script of record `number` was answered. What the state says is read first and nothing is asked of the web view while it is borrowed.
    fn added(&self, number: u64, outcome: Result<String, String>) -> Option<Event> {
        enum Then {
            Nothing,
            TakeAway(String),
            Lost,
        }
        let then = {
            let mut state = self.state.borrow_mut();
            if state.closed {
                Then::Nothing
            } else {
                match (state.in_place.as_mut().filter(|record| record.number == number), outcome) {
                    (Some(record), Ok(id)) => {
                        record.id = Some(id);
                        Then::Nothing
                    }
                    // The record that asked for it ended before the answer came: the script is not wanted, and is taken away now.
                    (None, Ok(id)) => Then::TakeAway(id),
                    (Some(_), Err(why)) => {
                        log::warn!("the record's script of tab {} was not kept for the documents to come: {why}", self.tab);
                        Then::Lost
                    }
                    (None, Err(_)) => Then::Nothing,
                }
            }
        };
        match then {
            Then::Nothing => None,
            Then::TakeAway(id) => {
                self.take_away(&id);
                None
            }
            Then::Lost => {
                self.end(true);
                Some(Event::RecordLost { tab: self.tab })
            }
        }
    }

    /// The page posted a string while record `number` was in place: what the window is told is that string, labelled with the tab, if it is of a size that a message of the record can be and the page has not said more than a
    /// record hears. A message that comes to a record that ended, or to a page that was let go of, is nobody's.
    fn heard(&self, number: u64, said: &str) -> Option<Event> {
        let mut state = self.state.borrow_mut();
        if state.closed {
            return None;
        }
        let record = state.in_place.as_mut().filter(|record| record.number == number)?;
        if said.len() > capture::MOST_MESSAGE {
            log::debug!("a message of the record was dropped: it weighs {} bytes", said.len());
            return None;
        }
        record.said = record.said.saturating_add(1);
        if record.said > MOST_HEARD {
            if record.said == MOST_HEARD + 1 {
                log::warn!("the page of tab {} says more to the record than a record hears: the rest is dropped", self.tab);
            }
            return None;
        }
        Some(Event::Script { tab: self.tab, json: said.to_string() })
    }
}

/// The page's web view as `Scripts`: its own calls for the scripts of a page and the event of the messages that it posts. A handler that the system calls back only hands what it was told to the record (`wire::tell`).
pub(super) struct Wv2Scripts {
    view: ICoreWebView2,
    /// Where what a callback of this page has to say is put (`wire::tell`).
    events: Arc<Events>,
}

impl Wv2Scripts {
    pub(super) fn new(view: ICoreWebView2, events: Arc<Events>) -> Wv2Scripts {
        Wv2Scripts { view, events }
    }
}

impl Scripts for Wv2Scripts {
    fn add(&self, source: &str, done: Added) -> Result<(), String> {
        let source = HSTRING::from(source);
        let waiting = Rc::new(RefCell::new(Some(done)));
        let events = self.events.clone();
        let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |outcome, id| {
            wire::tell(&events, || {
                let done = waiting.borrow_mut().take()?;
                done(outcome.map(|()| id).map_err(|why| runtime::words(&why)))
            })
        }));
        // SAFETY: a call on an interface that is alive, from the thread that made it; the text is NUL-ended and outlives the call, which copies it, and the handler is a live object that the call takes its own reference to.
        unsafe { self.view.AddScriptToExecuteOnDocumentCreated(PCWSTR(source.as_ptr()), &handler) }.map_err(|why| format!("AddScriptToExecuteOnDocumentCreated: {}", runtime::words(&why)))
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        let id = HSTRING::from(id);
        // SAFETY: as above, without the handler.
        unsafe { self.view.RemoveScriptToExecuteOnDocumentCreated(PCWSTR(id.as_ptr())) }.map_err(|why| format!("RemoveScriptToExecuteOnDocumentCreated: {}", runtime::words(&why)))
    }

    fn run(&self, source: &str) -> Result<(), String> {
        let source = HSTRING::from(source);
        let events = self.events.clone();
        let handler = ExecuteScriptCompletedHandler::create(Box::new(move |outcome, _result| {
            wire::tell(&events, || {
                if let Err(why) = outcome {
                    log::debug!("a script of the record did not run in the document: {}", runtime::words(&why));
                }
                None
            })
        }));
        // SAFETY: as above.
        unsafe { self.view.ExecuteScript(PCWSTR(source.as_ptr()), &handler) }.map_err(|why| format!("ExecuteScript: {}", runtime::words(&why)))
    }

    fn listen(&self, mut heard: Heard) -> Result<Unlisten, String> {
        let events = self.events.clone();
        let handler = WebMessageReceivedEventHandler::create(Box::new(move |_sender, arguments| {
            wire::tell(&events, || {
                let mut text = PWSTR::null();
                // SAFETY: the arguments are a live object of this event, and the call writes a text that is the caller's to free, which `take_pwstr` does. A message that is not a string (an object, a number) is refused by the call, and
                // leaves no text to free.
                unsafe { arguments?.TryGetWebMessageAsString(&mut text) }.ok()?;
                heard(&take_pwstr(text))
            })
        }));
        let mut token = 0_i64;
        // SAFETY: as above; the handler is a live object that the call takes its own reference to, and the registration is written to a place that is this function's.
        unsafe { self.view.add_WebMessageReceived(&handler, &mut token) }.map_err(|why| format!("add_WebMessageReceived: {}", runtime::words(&why)))?;
        let view = self.view.clone();
        Ok(Box::new(move || {
            // SAFETY: a call on an interface that is alive, from the thread that made it; the registration is a number.
            if let Err(why) = unsafe { view.remove_WebMessageReceived(token) } {
                log::warn!("the record's listening could not be let go of: {}", runtime::words(&why));
            }
        }))
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
