//! Where a tab goes and what a page says of its going (rows 12 to 17 of the plan for the Windows page).
//!
//! GOING SOMEWHERE (row 12). The window tells a tab to go to an address, back, forward, to load again or to stop (`Go`), and the page does it with the five calls that the web view has for it (`Browse`: the
//! system's own is the web view of the page, a test's writes what it is asked). An address is gone to only where it is a page of the web (`allowed_page`, the rule that the Mac's page has for the same
//! words): a page is never told to go to a file of the computer, to a script or to a program, whoever asks, and the page stays as it is when it is asked to. The address is the one that is typed, with no space
//! round it.
//!
//! WHERE A PAGE IS TAKEN (row 13). Every navigation that a page starts is asked first (`Going::starting`, which the handlers of `watch` ask): the page itself may go to the web and to `about:blank`, a frame also to the
//! documents that a page makes (`about:srcdoc`, `data:`, `blob:`), and anything else is cancelled (`model::navigation`, the rule that the Mac's page has for the same words). The person is told of a page that was
//! not taken somewhere (`Refusal::Address`), and not of a frame. The one exception is the page's own blank page: the system names a page that is made from a string by a `data:` document, and says so at each
//! start of it (the first, and each time the tab goes back or forward to it or loads it again: measured), so a tab says that it asks for it (`asks_for_blank`), and the first `data:` page of HTML that starts after is
//! the blank one, which is followed from then on at the address that the system gave it. A blank page that is cancelled leaves `about:blank` for good, and a `GoBack` to it then does nothing (measured).
//!
//! A WINDOW THAT A PAGE ASKS FOR (row 14). A page that asks for a window (a link with a target, `window.open`) is given none: the request is always answered as handled, so that the system opens no window of its own,
//! and a tab of the window is opened at the address where a person asked for the window and the address is a page of the web (`new_window`). A page that opens windows by itself, with no gesture of a person,
//! gets no tab (the system leaves it to the program to stop those; the Mac's web view does not give them), and nor does an address that is no page of the web (`window.open('mailto:...')`, `window.open()`).
//! The person is told of the first (`Refusal::Popup`) and of a press that asked for an address that leaves the web (`Refusal::Address`), not of a blank window (`window_refusal`).
//!
//! A DOWNLOAD (row 15). A file that a page asks to save (a link that names the file, a server that says `attachment`) is refused, and so is one that the web view cannot show: the system turns that answer into a download
//! too (measured: an archive or `application/octet-stream` with no word of saving from the server arrives as a download, ~10 ms after the navigation ends with status 9). The one handler of `watch` cancels it and the
//! person is told that it was not kept (`download`, the Mac's `judge`): `Refusal::Download` with the name that the system gave the file (it reads `Content-Disposition` and the end of the address itself, and makes a
//! name of its own when there is none), or `Refusal::Unshowable` for a file that has no name and that no server asked to save. The folder that the system would have saved in is the person's: only the name at the end
//! of the path is ever read.
//!
//! A PAGE THAT DOES NOT LOAD (row 16). The end of a navigation of the page itself says whether it went well and, when it did not, a status of the system (`failure`). A page that did not load is told to the window as
//! `Change::Failed` in short words for its status (a table: the status says what, in no more than a line). The page that says it to the person is the system's own, which the web view keeps showing (it is in
//! the person's language and in the colours of the system), and none is drawn here. What did not fail: a navigation that was stopped, one that a handler cancelled and one that became a download leave the page that
//! was there (the system calls the first and the last `connection aborted` and the second `operation cancelled`: measured), and a page that a server answered with an error status (404, 500: the server's own page
//! is shown) is a page that loaded, as it is on the Mac.
//!
//! A PROCESS THAT ENDS (row 17). The system says which process of the runtime ended, by its kind (`process`: the ten kinds that the header names). The process that draws a page, or one that draws a frame of it
//! (`Process::Render`), is the Mac's `terminated`: the runtime puts a page of its own that says so where the page was, the page is brought back at once (`come_back`: to the address where it was, by a request for that address and not
//! by a reload, which a form that was sent could be sent again by; the blank page is loaded again), and the window is told (`Event::Crashed`). The browser process
//! (`Process::Browser`) ends every page of the environment at once, and the environment with them: the pages are made again in a new one, each tab at the address where its page was (`Going::address`, the address that the
//! system said last: it follows a page that did not load, and it does not follow a download or a cancel: measured; a page that has gone back to its blank page is at none, and one that was made again and has said nothing
//! yet leaves the tab where it was), which the tabs do when the window next places them (`Tabs::mend`). An address that the page was told to go to and has not reached (`Going::sent_to`: typed over its blank page and sent, or
//! the one that the page was opened at) is where the page is bound for until it says that it is at an address, the person stops it, or goes back or forward: a page that is at no address (nothing said yet, or its blank page)
//! is taken to it when its process ends, and its tab comes back at it when the browser process does (`Going::address`, `Going::whereabouts`), and not at its blank page or by a reload of it, which would lose what was sent. A
//! page that said an address it is at, and was sent to another that it has not reached, is bound for that other only while the navigation to it is on its way (`Reading::on_its_way`): the person is waiting for it, and what the page
//! said is the document that is being left. Once that navigation has ended with no document, what the page said is where it is again. An address that was stopped or that no page may be gone to is not one that a page is taken
//! to, and a navigation that a link or a script started over the one that was asked for is not told from it. Neither is done for ever
//! (`Mends`: three times in a minute): a page whose process ends a fourth time within the minute is left as it is, and a browser that ends a fourth time is not made again, which is the end of the web view
//! (`Event::Down`). A page that does not answer and the other processes (the helpers, the graphics process, a plug-in) are left to the system, which goes on by itself, or whose page is only busy.

use super::super::Go;
use super::super::model::{Navigation, Place, Refusal, allowed_page, navigation};
pub(super) use super::super::model::window_refusal;
use super::read::Reading;
use super::web::its;
use std::cell::RefCell;
use std::time::{Duration, Instant};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_WEB_ERROR_STATUS, COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT, COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT, COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID, COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED, COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED, COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET, COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED, COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE,
    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED, COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED, COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED, COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE,
    COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT, COREWEBVIEW2_WEB_ERROR_STATUS_UNEXPECTED_ERROR, COREWEBVIEW2_WEB_ERROR_STATUS_VALID_AUTHENTICATION_CREDENTIALS_REQUIRED,
    COREWEBVIEW2_WEB_ERROR_STATUS_VALID_PROXY_AUTHENTICATION_REQUIRED, ICoreWebView2,
};
use windows::core::{HSTRING, PCWSTR};

/// The method of the web view's DevTools protocol that loads the page again, and the one setting of it that a hard reload is: every file of the page is asked of the server, whatever the
/// page kept of it.
const HARD_RELOAD: &str = "Page.reload";
const HARD_RELOAD_WITH: &str = r#"{"ignoreCache":true}"#;

/// The six things that a page does to go somewhere. A call that the page refuses comes back as its words.
pub(super) trait Browse {
    fn navigate(&self, url: &str) -> Result<(), String>;
    fn back(&self) -> Result<(), String>;
    fn forward(&self) -> Result<(), String>;
    fn reload(&self) -> Result<(), String>;
    fn hard_reload(&self) -> Result<(), String>;
    fn stop(&self) -> Result<(), String>;
}

impl Browse for ICoreWebView2 {
    fn navigate(&self, url: &str) -> Result<(), String> {
        let text = HSTRING::from(url);
        // SAFETY: a call on an interface that is alive, from the thread that made it; the text is NUL-ended and outlives the call, which copies it.
        unsafe { self.Navigate(PCWSTR(text.as_ptr())) }.map_err(its("Navigate"))
    }

    fn back(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.GoBack() }.map_err(its("GoBack"))
    }

    fn forward(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.GoForward() }.map_err(its("GoForward"))
    }

    fn reload(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.Reload() }.map_err(its("Reload"))
    }

    fn hard_reload(&self) -> Result<(), String> {
        // `Reload` keeps the cache and the web view has no call of its own that skips it, so the page is asked through the DevTools protocol, which the web view answers with no DevTools window open. The answer
        // comes later, on the thread that made the call; where it is an error the page is loaded again as `reload` does it, the nearest thing that is left.
        let page = self.clone();
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |ended, _result| {
            if ended.is_err() {
                // SAFETY: as above, on the thread that the answer comes on, which is the one that made the page.
                let _ = unsafe { page.Reload() };
            }
            Ok(())
        }));
        let (method, parameters) = (HSTRING::from(HARD_RELOAD), HSTRING::from(HARD_RELOAD_WITH));
        // SAFETY: as above; both texts are NUL-ended and outlive the call, which copies them, and the handler is a live object that the call takes its own reference to.
        unsafe { self.CallDevToolsProtocolMethod(PCWSTR(method.as_ptr()), PCWSTR(parameters.as_ptr()), &handler) }.map_err(its("CallDevToolsProtocolMethod"))
    }

    fn stop(&self) -> Result<(), String> {
        // SAFETY: as above.
        unsafe { self.Stop() }.map_err(its("Stop"))
    }
}

/// A tab is told to go: the page does it, or does nothing where the address is not one that a page may go to. An address that the page took is the one that it is bound for (`Going::sent_to`) until it says that it is at an
/// address; a stop of the page, and a step back or forward that it took, take that away: the person asked for another page than the one that was on its way. A call that the page refuses changes nothing of what it is bound for.
pub(super) fn go(page: &dyn Browse, going: &RefCell<Going>, to: &Go) -> Result<(), String> {
    match to {
        Go::Url(url) if allowed_page(url) => {
            page.navigate(url.trim())?;
            going.borrow_mut().sent_to(url);
            Ok(())
        }
        Go::Url(_) => Ok(()),
        Go::Back => {
            page.back()?;
            going.borrow_mut().no_longer_bound();
            Ok(())
        }
        Go::Forward => {
            page.forward()?;
            going.borrow_mut().no_longer_bound();
            Ok(())
        }
        Go::Reload => page.reload(),
        Go::HardReload => page.hard_reload(),
        Go::Stop => {
            page.stop()?;
            going.borrow_mut().no_longer_bound();
            Ok(())
        }
    }
}

/// A page whose process ended is brought back to where it was. A page that was at an address, or was bound for one that it had not reached (`Going::address`), is told to go to that address, a request for it and for nothing
/// else: a reload is the request that the page's last document was made by, so for a page that a form that was sent had made it may send the form again (what the system does there is not measured), and a request that was
/// asked for once must not be made a second time by no one's asking. A page that was at no address and was sent to none (its own blank page, which no request made) is loaded again, which asks nothing of the web.
pub(super) fn come_back(page: &dyn Browse, address: Option<&str>) -> Result<(), String> {
    match address {
        Some(address) => page.navigate(address),
        None => page.reload(),
    }
}

/// What a page is told of a navigation that it is about to start.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Told {
    /// The navigation is not made.
    pub(super) cancel: bool,
    /// What the person is told of it, where a person is told.
    pub(super) say: Option<Refusal>,
}

/// What the system has said of where a page is, the last time that it said it (`Going::is_at`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Whereabouts {
    /// Nothing yet: no document that is a place for a page has committed in the page since it was made. A page is here from when it is made, the first time or again in place of one that ended, until what it loads has
    /// committed, and the tab is where it was last opened or sent meanwhile (`Tab::lose`). A page that is at its blank page, and was told to go to an address that has not committed, is here as well (`Going::whereabouts`):
    /// what it says of where it is is the document that it is leaving.
    #[default]
    Unsaid,
    /// The tab's own blank page, as the system said it (`about:blank`, or the `data:` document that it names the page by): a page that is here is at no place that it could be taken to again, whatever it was at before.
    Blank,
    /// An address that a page may be taken to (`allowed_page`), with no space round it.
    Address(String),
}

/// What a page remembers of where it was taken, from one event to the next.
#[derive(Debug, Default)]
pub(super) struct Going {
    /// The tab asked for its blank page, and the start of it has not come yet.
    blank_asked: bool,
    /// The address under which the system names the blank page, once it has said it.
    blank: Option<String>,
    /// Where the page is, as the system last said it (`is_at`): the address that a page that is made again is taken to.
    at: Whereabouts,
    /// The address that the page was last told to go to (`sent_to`) and that no document of the web has said it is at since: where the page is bound for, which is where a page that is at no address is taken if its process
    /// ends before that (`address`) and where its tab comes back if its browser process does (`whereabouts`). A page that says it is at an address (`is_at`), a stop of the page and a step back or forward (`no_longer_bound`)
    /// take it away. The blank page does not: the system says it at the start of a tab, and a tab that is sent from it may hear that after it was sent. A navigation that ends with no document (a download that is
    /// refused) leaves it: a page that is at no address is taken there again, and it ends the same way, and a page that said an address it is at is taken there only while the navigation is on its way (`whereabouts`).
    sent: Option<String>,
    /// The times that the page was loaded again after its process ended (`may_reload`).
    reloads: Mends,
    /// What the window was told of the page, and what the events say of it that the page does not (row 18, `read`).
    reading: Reading,
}

impl Going {
    /// What the page tells the window of itself (`read`).
    pub(super) fn reading(&mut self) -> &mut Reading {
        &mut self.reading
    }

    /// The system says that the page is at `uri` now (the address in its own form). An address that a page may go to is kept. The tab's own blank page (`about:blank`, or the `data:` document that the system names it by
    /// once the tab asked for it) is kept as that: a page that went back to it is at no place that it could be taken to again, though it was at one before, and taking it to that place would show a page that the person
    /// left. Any other document that is not of the web (the system's own page of an error) says nothing of where the page is, and what was said before stands.
    pub(super) fn is_at(&mut self, uri: &str) {
        if allowed_page(uri) {
            self.at = Whereabouts::Address(uri.trim().to_string());
            self.sent = None;
        } else if uri == "about:blank" || self.blank.as_deref() == Some(uri) {
            self.at = Whereabouts::Blank;
        }
    }

    /// The page was told to go to `url`, an address that a page may go to, and it did not refuse (`go`): it is bound for it, in place of the one that it was bound for before, until it says that it is at an address.
    pub(super) fn sent_to(&mut self, url: &str) {
        self.sent = Some(url.trim().to_string());
    }

    /// The page was stopped, or took a step back or forward: whatever it was told to go to is not what the person is waiting for now.
    pub(super) fn no_longer_bound(&mut self) {
        self.sent = None;
    }

    /// What the system has said of where the page is, and, where it has said no place that a page could be taken to again (nothing yet, or the blank page that the page is leaving), the address that the page was sent to and
    /// has not reached: what a page that is made again in its place is taken to (`Tab::lose`). What the page said of an address that it is at wins over what it was sent to, as it does for the tab, unless a navigation of the
    /// page is on its way (`Reading::on_its_way`) after it was sent: the page is shown at the address that it is leaving, and the person is waiting for the one that it was sent to. That navigation is the one that was asked for,
    /// unless a link or a script started another over it, which the system does not tell apart; one that ended with no document, or that was stopped, is no navigation on its way.
    pub(super) fn whereabouts(&self) -> Whereabouts {
        match (&self.at, &self.sent) {
            (Whereabouts::Unsaid | Whereabouts::Blank, Some(sent)) => Whereabouts::Address(sent.clone()),
            (Whereabouts::Address(_), Some(sent)) if self.reading.on_its_way() => Whereabouts::Address(sent.clone()),
            _ => self.at.clone(),
        }
    }

    /// Where a page whose process ended is taken (`come_back`): the address that it is at, where that is a place that a page may be taken to, and else the one that it was sent to and has not reached; and the one that it was
    /// sent to when the navigation to it is on its way, over the address that it is at. Nothing where it is at its blank page, or has said nothing, and was sent nowhere.
    pub(super) fn address(&self) -> Option<String> {
        match self.whereabouts() {
            Whereabouts::Address(at) => Some(at),
            Whereabouts::Unsaid | Whereabouts::Blank => None,
        }
    }

    /// Whether the page may be loaded again at `now`, after the process that draws it ended: it may where it has not been loaded again too often lately (`Mends`), and the time is then counted.
    pub(super) fn may_reload(&mut self, now: Instant) -> bool {
        self.reloads.allow(now)
    }

    /// The tab is about to ask for its blank page (`Load::Blank`).
    pub(super) fn asks_for_blank(&mut self) {
        self.blank_asked = true;
    }

    /// The system refused the call that asked for the blank page: no start of it will come.
    pub(super) fn blank_not_asked(&mut self) {
        self.blank_asked = false;
    }

    /// What is done with a navigation of `place` to `uri`, as the system names it (the address in its own form). What a page is told of one that is not followed is the Mac's own rule: nobody is told of a frame, or of
    /// an address that is nothing.
    pub(super) fn starting(&mut self, place: Place, uri: &str) -> Told {
        if place == Place::Main && self.is_the_blank_page(uri) {
            return Told { cancel: false, say: None };
        }
        match navigation(uri, place) {
            Navigation::Allow => Told { cancel: false, say: None },
            Navigation::Cancel | Navigation::NewTab(_) => Told { cancel: true, say: (place != Place::Frame && !uri.is_empty() && uri != "about:blank").then_some(Refusal::Address) },
        }
    }

    /// Whether `uri` is the blank page that the tab asked for: the one the system has named already, or the first page of HTML made from a string that starts after the ask (which is then the one that it has named).
    fn is_the_blank_page(&mut self, uri: &str) -> bool {
        if self.blank.as_deref() == Some(uri) {
            return true;
        }
        if self.blank_asked && uri.starts_with("data:text/html") {
            self.blank_asked = false;
            self.blank = Some(uri.to_string());
            return true;
        }
        false
    }
}

/// The address of the tab that a request for a window opens, if it opens one: the window was asked for by a person (`by_a_person`: a click or a key, as the system says it) and the address is a page of the web.
pub(super) fn new_window(uri: &str, by_a_person: bool) -> Option<String> {
    if !by_a_person {
        return None;
    }
    match navigation(uri, Place::NewWindow) {
        Navigation::NewTab(url) => Some(url),
        Navigation::Allow | Navigation::Cancel => None,
    }
}

/// What the person is told of a download that was refused: `disposition` is what the server said of how the file is kept (`Content-Disposition`, nothing when it said none) and `path` is where the system would
/// have saved it (the person's folder, which is not read, and the name of the file at its end).
pub(super) fn download(disposition: &str, path: &str) -> Refusal {
    let attached = disposition.trim_start().get(..10).is_some_and(|word| word.eq_ignore_ascii_case("attachment"));
    let name = crate::graphemes::head(path.rsplit(['\\', '/']).next().unwrap_or_default().trim(), 80).to_string();
    // A file that the server says to save, or one that has a name, is a download; one that has neither is a kind of file that the web view cannot show (the Mac's `judge` says the same).
    if attached || !name.is_empty() { Refusal::Download(name) } else { Refusal::Unshowable }
}

/// What a navigation of the page itself that ended says to the window: the words of why the page did not load, or nothing where it loaded or where nothing failed. `status` is the system's own number for the
/// error (`COREWEBVIEW2_WEB_ERROR_STATUS`), `http` the status of the server's answer (0 where there was none).
pub(super) fn failure(success: bool, status: i32, http: u16) -> Option<String> {
    let status = COREWEBVIEW2_WEB_ERROR_STATUS(status);
    if success || http >= 400 || status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED || status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
        return None;
    }
    // The statuses are the system's own (WebView2.h, `COREWEBVIEW2_WEB_ERROR_STATUS`); one that is not here, and `UNKNOWN`, which is what a refused connection says (measured), get the plain words.
    let words = match status {
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT => tr!("The site's certificate is for another name"),
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED => tr!("The site's certificate has expired"),
        COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS => tr!("The certificate that was sent to the site has errors"),
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED => tr!("The site's certificate was revoked"),
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => tr!("The site's certificate is not valid"),
        COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE => tr!("The server could not be reached"),
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => tr!("The server took too long to answer"),
        COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE => tr!("The server's answer could not be understood"),
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => tr!("The connection was reset"),
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => tr!("The computer is not connected to a network"),
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT => tr!("The connection to the server could not be made"),
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => tr!("The server's name could not be found"),
        COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED => tr!("The page sent the browser to an address that could not be followed"),
        COREWEBVIEW2_WEB_ERROR_STATUS_UNEXPECTED_ERROR => tr!("The page stopped on an error that the system does not name"),
        COREWEBVIEW2_WEB_ERROR_STATUS_VALID_AUTHENTICATION_CREDENTIALS_REQUIRED => tr!("The server asks for a sign-in that was not given"),
        COREWEBVIEW2_WEB_ERROR_STATUS_VALID_PROXY_AUTHENTICATION_REQUIRED => tr!("The proxy asks for a sign-in that was not given"),
        _ => return Some(unnamed_failure()),
    };
    Some(words.to_string())
}

/// The plain words for a page that did not load, for a status that has none of its own (a refused connection says `UNKNOWN`), and for the system's page of an error before its status is known (`read`).
pub(super) fn unnamed_failure() -> String {
    tr!("The page could not be loaded").to_string()
}

/// Which of the runtime's processes ended, as far as a page is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Process {
    /// The process that draws the page, or one that draws a frame of it: the runtime makes another by itself and puts its own page that says so where the page was, and the page is loaded again.
    Render,
    /// The browser process, which every page of the environment is made through: every page ends with it and the environment is no more, so the environment is made again and every tab is given a page again.
    Browser,
    /// Any other (a helper of the runtime, the graphics process, a plug-in), or a page that does not answer: the runtime goes on by itself or the page is only busy, and nothing is done.
    Other,
}

/// What the end of a process asks for, by its kind (`COREWEBVIEW2_PROCESS_FAILED_KIND`: the header gives the ten kinds and what each is named for, and what is done for each is measured and written above).
pub(super) fn process(kind: i32) -> Process {
    match COREWEBVIEW2_PROCESS_FAILED_KIND(kind) {
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Process::Browser,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED => Process::Render,
        _ => Process::Other,
    }
}

/// How often a thing may be mended before it is left as it is: at most `most` times within `within`. A page whose process ends each time that it is loaded is not loaded again for ever, and a runtime whose browser
/// process ends each time that it is started is not started again for ever.
#[derive(Debug)]
pub(super) struct Mends {
    most: usize,
    within: Duration,
    /// When the mends that were let be done happened, the oldest first.
    at: Vec<Instant>,
}

impl Mends {
    pub(super) fn new(most: usize, within: Duration) -> Mends {
        Mends { most, within, at: Vec::new() }
    }

    /// Whether a mend at `now` may be done: it may where fewer than `most` were done in the last `within`, and it is counted then. One that may not be done is not counted, so the time that passes is what lets the next one be done.
    pub(super) fn allow(&mut self, now: Instant) -> bool {
        self.at.retain(|then| now.saturating_duration_since(*then) < self.within);
        if self.at.len() >= self.most {
            return false;
        }
        self.at.push(now);
        true
    }
}

impl Default for Mends {
    /// A page is loaded again three times in a minute, and then it is left as it is.
    fn default() -> Mends {
        Mends::new(3, Duration::from_secs(60))
    }
}

#[cfg(test)]
mod tests {
    use super::super::read::Face;
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A page that writes what it is asked, and refuses where it is told to, as a web view that is closing does.
    #[derive(Default)]
    struct Calls {
        log: RefCell<Vec<String>>,
        refuses: Cell<bool>,
    }

    impl Calls {
        fn said(&self, line: String) -> Result<(), String> {
            self.log.borrow_mut().push(line);
            if self.refuses.get() { Err("the web view is closing".to_string()) } else { Ok(()) }
        }

        fn lines(&self) -> Vec<String> {
            self.log.borrow_mut().drain(..).collect()
        }
    }

    impl Browse for Calls {
        fn navigate(&self, url: &str) -> Result<(), String> {
            self.said(format!("navigate {url}"))
        }

        fn back(&self) -> Result<(), String> {
            self.said("back".to_string())
        }

        fn forward(&self) -> Result<(), String> {
            self.said("forward".to_string())
        }

        fn reload(&self) -> Result<(), String> {
            self.said("reload".to_string())
        }

        fn hard_reload(&self) -> Result<(), String> {
            self.said("reload with no cache".to_string())
        }

        fn stop(&self) -> Result<(), String> {
            self.said("stop".to_string())
        }
    }

    /// `go` for a page that has been nowhere: what it asks of the page is all that these tests look at.
    fn go_new(page: &Calls, to: &Go) -> Result<(), String> {
        go(page, &RefCell::new(Going::default()), to)
    }

    #[test]
    fn each_word_of_go_is_one_call_of_the_page() {
        let page = Calls::default();
        for (to, call) in [
            (Go::Url("https://example.com/a?b=c#d".to_string()), "navigate https://example.com/a?b=c#d"),
            (Go::Back, "back"),
            (Go::Forward, "forward"),
            (Go::Reload, "reload"),
            // Mended to the new fact: the web view's hard reload is its own call, which skips the cache, and no longer the plain reload.
            (Go::HardReload, "reload with no cache"),
            (Go::Stop, "stop"),
        ] {
            assert_eq!(go_new(&page, &to), Ok(()), "{to:?}");
            assert_eq!(page.lines(), [call], "{to:?}");
        }
    }

    #[test]
    fn the_address_that_a_page_goes_to_is_the_one_typed_with_no_space_round_it() {
        let page = Calls::default();
        assert_eq!(go_new(&page, &Go::Url("  http://example.com/x  ".to_string())), Ok(()));
        assert_eq!(page.lines(), ["navigate http://example.com/x"]);
    }

    #[test]
    fn an_address_that_is_no_page_of_the_web_is_not_gone_to_and_is_no_failure() {
        let page = Calls::default();
        for none in ["", "   ", "about:blank", "file:///C:/Windows/win.ini", "javascript:alert(1)", "data:text/html,<b>x</b>", "https://user@elsewhere.example/", "ftp://example.com/", "edge://settings", "example.com"] {
            assert_eq!(go_new(&page, &Go::Url(none.to_string())), Ok(()), "{none:?}: the page stays as it is");
        }
        assert!(page.lines().is_empty(), "no call was made for an address that a page may not go to");
    }

    #[test]
    fn a_call_that_the_page_refuses_is_its_words_and_no_other_call_is_made() {
        let page = Calls::default();
        page.refuses.set(true);
        for to in [Go::Url("https://example.com/".to_string()), Go::Back, Go::Forward, Go::Reload, Go::HardReload, Go::Stop] {
            assert_eq!(go_new(&page, &to), Err("the web view is closing".to_string()), "{to:?}");
            assert_eq!(page.lines().len(), 1, "{to:?}: one call");
        }
    }

    /// An address that a person typed and sent.
    const TYPED: &str = "https://typed.example/a?b=c";

    /// Where a page whose process ends is taken (`Going::address`), and where its tab comes back when its browser process ends (`Going::whereabouts`).
    fn bound_for(going: &RefCell<Going>) -> (Option<String>, Whereabouts) {
        (going.borrow().address(), going.borrow().whereabouts())
    }

    #[test]
    fn an_address_that_a_page_was_sent_to_from_its_blank_page_is_where_it_is_bound_for_until_it_says_that_it_is_at_an_address() {
        let (page, going) = (Calls::default(), RefCell::new(Going::default()));
        // A page that says nothing yet is bound for the address that it is sent to, with no space round it.
        assert_eq!(go(&page, &going, &Go::Url(format!("  {TYPED}  "))), Ok(()));
        assert_eq!(page.lines(), [format!("navigate {TYPED}")]);
        assert_eq!(bound_for(&going), (Some(TYPED.to_string()), Whereabouts::Address(TYPED.to_string())), "a page that has said nothing");
        // A tab's blank page, which the system says at the start of a tab and may say after an address was sent, is not where the page is bound for.
        going.borrow_mut().is_at("about:blank");
        assert_eq!(bound_for(&going), (Some(TYPED.to_string()), Whereabouts::Address(TYPED.to_string())), "a page that is at its blank page and was sent to an address that has not committed");
        // The last address that the page was sent to is the one that it is bound for.
        assert_eq!(go(&page, &going, &Go::Url("https://after.example/".to_string())), Ok(()));
        assert_eq!(going.borrow().address().as_deref(), Some("https://after.example/"));
        // A document of the web that says where it is takes the page's own say over what it was sent to; the blank page that is said again later does not take the address that it was sent to back.
        going.borrow_mut().is_at("https://after.example/");
        going.borrow_mut().is_at("about:blank");
        assert_eq!(bound_for(&going), (None, Whereabouts::Blank), "the page reached its address and went back to its blank page: it is bound for nothing");
    }

    #[test]
    fn what_a_page_said_that_it_is_at_wins_over_what_it_was_sent_to_after() {
        let (page, going) = (Calls::default(), RefCell::new(Going::default()));
        going.borrow_mut().is_at("https://reached.example/");
        assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()));
        assert_eq!(bound_for(&going), (Some("https://reached.example/".to_string()), Whereabouts::Address("https://reached.example/".to_string())), "an address that has not committed is not where the page is");
        going.borrow_mut().is_at(TYPED);
        assert_eq!(bound_for(&going), (Some(TYPED.to_string()), Whereabouts::Address(TYPED.to_string())), "and the page is at it once it says so");
    }

    /// An address that the page said it is at before it was sent to `TYPED`.
    const SAID: &str = "https://reached.example/";

    /// The system starts navigation `id` of the page itself, to `to`: it is on its way until it ends (`Reading::starting`). What the window is told of it is not what these tests look at.
    fn starts(going: &RefCell<Going>, id: u64, to: &str) {
        let _ = going.borrow_mut().reading().starting(&Face::at(SAID, "", false, false), id, to, false);
    }

    /// Navigation `id` of the page ends with no document and no failure: a navigation that was stopped, replaced or turned into a download (`Reading::ended`).
    fn ends(going: &RefCell<Going>, id: u64) {
        let _ = going.borrow_mut().reading().ended(&Face::at(SAID, "", false, false), id, None);
    }

    #[test]
    fn a_page_that_said_where_it_is_is_bound_for_the_address_it_was_sent_to_while_the_navigation_to_it_is_on_its_way_and_not_once_it_ended_with_no_document() {
        let (page, going) = (Calls::default(), RefCell::new(Going::default()));
        let (said, sent) = ((Some(SAID.to_string()), Whereabouts::Address(SAID.to_string())), (Some(TYPED.to_string()), Whereabouts::Address(TYPED.to_string())));
        going.borrow_mut().is_at(SAID);
        assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()));
        assert_eq!(bound_for(&going), said, "sent, and the system has not said that it starts the navigation: the page is where it said");
        starts(&going, 2, TYPED);
        assert_eq!(bound_for(&going), sent, "the navigation is on its way: the person is waiting for the address that was sent, and what the page said is the document that it is leaving");
        ends(&going, 2);
        assert_eq!(bound_for(&going), said, "it ended with no document (a download that was refused): the page is where it said");
        // Sent again, and this time it commits: the page says that it is at the address, and is bound for it whether or not the navigation has ended.
        assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()));
        starts(&going, 3, TYPED);
        assert_eq!(bound_for(&going), sent);
        going.borrow_mut().is_at(TYPED);
        assert_eq!(bound_for(&going), sent, "the page said that it is at the address");
        ends(&going, 3);
        assert_eq!(bound_for(&going), sent, "and it still is when the navigation has ended");
    }

    #[test]
    fn a_navigation_that_is_on_its_way_and_that_the_person_stopped_or_left_by_a_step_is_not_what_the_page_is_bound_for() {
        for (to, what) in [(Go::Stop, "stopped"), (Go::Back, "stepped back"), (Go::Forward, "stepped forward")] {
            let (page, going) = (Calls::default(), RefCell::new(Going::default()));
            going.borrow_mut().is_at(SAID);
            assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()), "{what}");
            starts(&going, 2, TYPED);
            assert_eq!(going.borrow().address().as_deref(), Some(TYPED), "{what}: on its way");
            assert_eq!(go(&page, &going, &to), Ok(()), "{what}");
            // The end of the navigation that was stopped comes after the stop, and the page is not bound for what the person gave up while it has not come.
            assert_eq!(bound_for(&going), (Some(SAID.to_string()), Whereabouts::Address(SAID.to_string())), "a navigation that was {what} is not what the page is bound for");
        }
    }

    #[test]
    fn a_page_that_is_at_no_address_is_bound_for_the_address_it_was_sent_to_whether_or_not_the_navigation_to_it_is_on_its_way() {
        for says in [None, Some("about:blank")] {
            let (page, going) = (Calls::default(), RefCell::new(Going::default()));
            if let Some(at) = says {
                going.borrow_mut().is_at(at);
            }
            let sent = (Some(TYPED.to_string()), Whereabouts::Address(TYPED.to_string()));
            assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()), "{says:?}");
            assert_eq!(bound_for(&going), sent, "{says:?}: sent");
            starts(&going, 2, TYPED);
            assert_eq!(bound_for(&going), sent, "{says:?}: on its way");
            ends(&going, 2);
            assert_eq!(bound_for(&going), sent, "{says:?}: ended with no document, which a page at no address is taken to again");
        }
    }

    #[test]
    fn a_page_that_was_stopped_or_took_a_step_back_or_forward_is_bound_for_nothing_that_it_was_sent_to_and_a_reload_leaves_it() {
        for (to, what) in [(Go::Stop, "stopped"), (Go::Back, "stepped back"), (Go::Forward, "stepped forward")] {
            let (page, going) = (Calls::default(), RefCell::new(Going::default()));
            going.borrow_mut().is_at("about:blank");
            assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()), "{what}");
            assert_eq!(go(&page, &going, &to), Ok(()), "{what}");
            assert_eq!(bound_for(&going), (None, Whereabouts::Blank), "a page that was {what} is bound for nothing: the blank page is where it is");
        }
        let (page, going) = (Calls::default(), RefCell::new(Going::default()));
        assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()));
        for to in [Go::Reload, Go::HardReload] {
            assert_eq!(go(&page, &going, &to), Ok(()), "{to:?}");
            assert_eq!(going.borrow().address().as_deref(), Some(TYPED), "{to:?}: asking for the page again is asking for what it was sent to");
        }
    }

    #[test]
    fn an_address_that_the_page_did_not_take_or_that_no_page_may_be_gone_to_is_not_what_the_page_is_bound_for() {
        let (page, going) = (Calls::default(), RefCell::new(Going::default()));
        going.borrow_mut().is_at("about:blank");
        for none in ["", "   ", "about:blank", "file:///C:/Windows/win.ini", "javascript:alert(1)", "https://user@elsewhere.example/", "ftp://example.com/", "example.com"] {
            assert_eq!(go(&page, &going, &Go::Url(none.to_string())), Ok(()), "{none:?}");
        }
        assert_eq!(bound_for(&going), (None, Whereabouts::Blank), "an address that no page may be gone to is not gone to");
        assert_eq!(go(&page, &going, &Go::Url(TYPED.to_string())), Ok(()));
        page.refuses.set(true);
        assert_eq!(go(&page, &going, &Go::Url("https://refused.example/".to_string())), Err("the web view is closing".to_string()));
        assert_eq!(going.borrow().address().as_deref(), Some(TYPED), "an address that the page refused is not where it is bound for, and the one that it took before is still");
        for refused in [Go::Back, Go::Forward, Go::Stop] {
            assert!(go(&page, &going, &refused).is_err(), "{refused:?}");
        }
        assert_eq!(going.borrow().address().as_deref(), Some(TYPED), "a step or a stop that the page refused did not happen, and the address is still where the page is bound for");
    }

    const FOLLOWED: Told = Told { cancel: false, say: None };
    const STOPPED_AND_TOLD: Told = Told { cancel: true, say: Some(Refusal::Address) };
    const STOPPED_QUIETLY: Told = Told { cancel: true, say: None };

    /// The address that the system gave the blank page in the measured run (the start of it, which is all that matters here).
    const OWN: &str = "data:text/html;charset=utf-8;base64,PCFkb2N0eXBlIGh0bWw+PG1ldGEgY2hhcnNldD11dGYtOD48bWV0YSBuYW1l";

    #[test]
    fn a_page_goes_to_the_web_and_to_a_blank_page_and_a_frame_also_to_the_documents_that_a_page_makes() {
        let mut going = Going::default();
        for uri in ["https://example.com/", "http://127.0.0.1:8080/a?b=c#d", "HTTPS://Example.COM/", "about:blank"] {
            assert_eq!(going.starting(Place::Main, uri), FOLLOWED, "{uri}");
        }
        for uri in ["https://example.com/embed", "about:blank", "about:srcdoc", "data:text/html,x", "blob:https://example.com/3f1c-9a"] {
            assert_eq!(going.starting(Place::Frame, uri), FOLLOWED, "{uri}");
        }
    }

    #[test]
    fn a_page_is_not_taken_to_a_file_a_script_a_program_or_a_host_that_is_dressed_up_and_the_person_is_told() {
        let mut going = Going::default();
        for uri in [
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "mailto:a@b.c",
            "ms-settings:display",
            "edge://version/",
            "view-source:https://example.com/",
            "https://example.com@elsewhere.test/",
            "data:text/html,<b>x</b>",
            "blob:https://example.com/3f1c-9a",
            "ftp://example.com/x",
        ] {
            assert_eq!(going.starting(Place::Main, uri), STOPPED_AND_TOLD, "{uri}");
        }
    }

    #[test]
    fn a_frame_that_goes_where_it_may_not_is_stopped_and_nobody_is_told() {
        let mut going = Going::default();
        for uri in ["file:///C:/Windows/win.ini", "javascript:alert(1)", "mailto:a@b.c", "ms-settings:display", "edge://version/", "https://example.com@elsewhere.test/", "ftp://example.com/x"] {
            assert_eq!(going.starting(Place::Frame, uri), STOPPED_QUIETLY, "{uri}");
        }
    }

    #[test]
    fn an_address_that_is_empty_is_stopped_and_nobody_is_told() {
        let mut going = Going::default();
        assert_eq!(going.starting(Place::Main, ""), STOPPED_QUIETLY);
        assert_eq!(going.starting(Place::Frame, ""), STOPPED_QUIETLY);
    }

    #[test]
    fn the_blank_page_that_a_tab_asked_for_is_followed_each_time_the_system_starts_it_and_no_other_document_is() {
        let mut going = Going::default();
        assert_eq!(going.starting(Place::Main, OWN), STOPPED_AND_TOLD, "no blank page was asked for: a page of HTML that a page made is not followed");
        going.asks_for_blank();
        assert_eq!(going.starting(Place::Main, OWN), FOLLOWED, "the blank page that was asked for");
        for what in ["back", "forward", "load again"] {
            assert_eq!(going.starting(Place::Main, OWN), FOLLOWED, "{what}: the system starts it again at the same address");
        }
        assert_eq!(going.starting(Place::Main, "data:text/html;charset=utf-8;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg=="), STOPPED_AND_TOLD, "another document is not the blank page");
        assert_eq!(going.starting(Place::Main, "https://example.com/"), FOLLOWED, "and the web is as before");
    }

    #[test]
    fn the_ask_for_the_blank_page_is_for_one_start_of_a_page_of_html_and_a_refused_ask_is_forgotten() {
        let mut going = Going::default();
        going.asks_for_blank();
        assert_eq!(going.starting(Place::Main, "data:image/svg+xml;base64,PHN2Zz48L3N2Zz4="), STOPPED_AND_TOLD, "it is a page of HTML that the tab asked for");
        assert_eq!(going.starting(Place::Frame, OWN), FOLLOWED, "a frame has its documents whoever asked");
        assert_eq!(going.starting(Place::Main, OWN), FOLLOWED, "the blank page: the first of its kind");
        assert_eq!(going.starting(Place::Main, "data:text/html;charset=utf-8;base64,PGI+eDwvYj4="), STOPPED_AND_TOLD, "the ask was used up by the first");

        let mut refused = Going::default();
        refused.asks_for_blank();
        refused.blank_not_asked();
        assert_eq!(refused.starting(Place::Main, OWN), STOPPED_AND_TOLD, "the call was refused, so no start of it comes and none is followed");
    }

    #[test]
    fn a_window_that_a_person_asked_for_at_an_address_of_the_web_is_a_tab_at_that_address() {
        for (uri, tab) in [("https://example.com/a?b=c#d", "https://example.com/a?b=c#d"), ("http://127.0.0.1:8080/pop", "http://127.0.0.1:8080/pop"), ("  https://example.com/x  ", "https://example.com/x"), ("HTTPS://Example.COM/", "HTTPS://Example.COM/")] {
            assert_eq!(new_window(uri, true), Some(tab.to_string()), "{uri:?}");
        }
    }

    #[test]
    fn a_window_that_a_page_opens_by_itself_is_no_tab_whatever_the_address() {
        for uri in ["https://example.com/", "http://127.0.0.1:8080/auto", "mailto:a@b.c", "about:blank"] {
            assert_eq!(new_window(uri, false), None, "{uri}");
        }
    }

    #[test]
    fn a_window_at_an_address_that_is_no_page_of_the_web_is_no_tab_even_when_a_person_asked() {
        for uri in ["", "about:blank", "mailto:a@b.c", "javascript:alert(1)", "file:///C:/Windows/win.ini", "data:text/html,x", "blob:https://example.com/9", "ms-settings:display", "https://example.com@elsewhere.test/", "https://exa mple.com/"] {
            assert_eq!(new_window(uri, true), None, "{uri:?}");
        }
    }

    #[test]
    fn a_start_of_a_frame_does_not_use_up_the_ask_for_the_blank_page() {
        let mut going = Going::default();
        going.asks_for_blank();
        assert_eq!(going.starting(Place::Frame, "data:text/html,x"), FOLLOWED, "a frame follows its data documents anyway");
        assert_eq!(going.starting(Place::Main, OWN), FOLLOWED, "the blank page is still the tab's to start");
        assert_eq!(going.starting(Place::Main, OWN), FOLLOWED, "and it is followed again at the address that it was given");
    }

    const SAVED_IN: &str = r"C:\Users\someone\Downloads";

    fn kept_as(name: &str) -> String {
        format!(r"{SAVED_IN}\{name}")
    }

    #[test]
    fn a_download_that_the_server_says_to_save_is_told_with_the_name_that_the_system_gives_the_file() {
        assert_eq!(download("attachment; filename=\"r p.txt\"", &kept_as("r p.txt")), Refusal::Download("r p.txt".to_string()));
        assert_eq!(download("Attachment", "C:/Users/someone/Downloads/att2.txt"), Refusal::Download("att2.txt".to_string()), "either slash ends a folder, and the word is read in any case");
        assert_eq!(download("  attachment; filename*=UTF-8''%D1%84.txt", &kept_as("\u{444}.txt")), Refusal::Download("\u{444}.txt".to_string()), "the name is the system's, decoded");
    }

    #[test]
    fn a_file_that_the_view_cannot_show_is_told_with_its_name_though_no_server_asked_to_save_it() {
        assert_eq!(download("", &kept_as("dl.zip")), Refusal::Download("dl.zip".to_string()));
        assert_eq!(download("inline", &kept_as("bin")), Refusal::Download("bin".to_string()));
    }

    #[test]
    fn a_download_that_the_server_says_to_save_and_that_has_no_name_is_told_without_one() {
        assert_eq!(download("attachment", ""), Refusal::Download(String::new()));
        assert_eq!(download("attachment; filename=", &format!(r"{SAVED_IN}\")), Refusal::Download(String::new()));
    }

    #[test]
    fn a_file_with_no_name_that_no_server_asked_to_save_is_a_file_that_cannot_be_shown() {
        for (disposition, path) in [("", String::new()), ("", "   ".to_string()), ("", format!(r"{SAVED_IN}\")), ("inline", String::new()), ("inline; filename=\"x.zip\"", String::new()), ("attach", String::new())] {
            assert_eq!(download(disposition, &path), Refusal::Unshowable, "{disposition:?} {path:?}");
        }
    }

    #[test]
    fn the_folder_that_the_system_would_save_in_is_the_persons_and_is_not_in_what_is_told() {
        for path in [kept_as("r p.txt"), "/home/someone/Downloads/r p.txt".to_string(), r"\\server\share\someone\r p.txt".to_string()] {
            assert_eq!(download("attachment", &path), Refusal::Download("r p.txt".to_string()), "{path}");
        }
    }

    #[test]
    fn a_name_is_cut_at_eighty_characters() {
        let long = format!("{}.bin", "n".repeat(200));
        assert_eq!(download("attachment", &kept_as(&long)), Refusal::Download("n".repeat(80)));
        let exact = "m".repeat(80);
        assert_eq!(download("attachment", &kept_as(&exact)), Refusal::Download(exact.clone()));
    }

    const UNKNOWN: i32 = 0;
    const ABORTED: i32 = 9;
    const CANCELLED: i32 = 14;
    const GENERIC: &str = "The page could not be loaded";

    #[test]
    fn a_page_that_loaded_says_nothing() {
        assert_eq!(failure(true, UNKNOWN, 200), None);
        assert_eq!(failure(true, UNKNOWN, 0), None, "a page with no answer of a server: a `data:` page, the blank page");
        assert_eq!(failure(true, 13, 0), None, "the flag is what says it, whatever the status holds");
    }

    #[test]
    fn a_navigation_that_was_stopped_cancelled_or_turned_into_a_download_failed_in_nothing() {
        assert_eq!(failure(false, ABORTED, 0), None, "a stop, and a download that the web view took out of the navigation (both measured)");
        assert_eq!(failure(false, CANCELLED, 0), None, "a start that a handler cancelled (measured)");
    }

    #[test]
    fn a_page_that_a_server_answered_with_an_error_status_is_a_page_that_loaded() {
        for http in [400, 401, 403, 404, 410, 418, 500, 502, 503, 599] {
            assert_eq!(failure(false, UNKNOWN, http), None, "{http}: the server's own page is shown, as the Mac's page shows it");
        }
        assert_eq!(failure(false, UNKNOWN, 399), Some(GENERIC.to_string()), "a status below 400 is no error page of a server");
    }

    #[test]
    fn a_page_that_did_not_load_says_why_in_the_words_of_its_status() {
        for (status, words) in [
            (1, "The site's certificate is for another name"),
            (2, "The site's certificate has expired"),
            (3, "The certificate that was sent to the site has errors"),
            (4, "The site's certificate was revoked"),
            (5, "The site's certificate is not valid"),
            (6, "The server could not be reached"),
            (7, "The server took too long to answer"),
            (8, "The server's answer could not be understood"),
            (10, "The connection was reset"),
            (11, "The computer is not connected to a network"),
            (12, "The connection to the server could not be made"),
            (13, "The server's name could not be found"),
            (15, "The page sent the browser to an address that could not be followed"),
            (16, "The page stopped on an error that the system does not name"),
            (17, "The server asks for a sign-in that was not given"),
            (18, "The proxy asks for a sign-in that was not given"),
        ] {
            assert_eq!(failure(false, status, 0).as_deref(), Some(words), "status {status}");
        }
    }

    #[test]
    fn a_status_that_the_table_does_not_have_is_a_page_that_did_not_load_all_the_same() {
        for status in [UNKNOWN, 19, 100, -1, i32::MAX, i32::MIN] {
            assert_eq!(failure(false, status, 0), Some(GENERIC.to_string()), "status {status}: a refused connection says no more than this (measured)");
        }
    }

    #[test]
    fn each_status_that_is_a_failure_has_words_of_its_own() {
        let mut said: Vec<String> = (1..=18).filter(|status| *status != ABORTED && *status != CANCELLED).map(|status| failure(false, status, 0).expect("words")).collect();
        let all = said.len();
        said.sort();
        said.dedup();
        assert_eq!(said.len(), all, "{said:?}");
        assert!(said.iter().all(|words| !words.is_empty() && words.chars().count() <= 70 && !words.ends_with('.')), "short words, with no full stop: {said:?}");
    }

    #[test]
    fn the_process_that_draws_a_page_or_a_frame_of_it_is_loaded_again_and_the_browser_process_is_the_end_of_every_page() {
        assert_eq!(process(1), Process::Render, "RENDER_PROCESS_EXITED");
        assert_eq!(process(3), Process::Render, "FRAME_RENDER_PROCESS_EXITED");
        assert_eq!(process(0), Process::Browser, "BROWSER_PROCESS_EXITED");
    }

    #[test]
    fn a_process_that_the_runtime_mends_by_itself_or_a_page_that_is_only_busy_is_left_alone() {
        for (kind, name) in [(2, "RENDER_PROCESS_UNRESPONSIVE"), (4, "UTILITY"), (5, "SANDBOX_HELPER"), (6, "GPU"), (7, "PPAPI_PLUGIN"), (8, "PPAPI_BROKER"), (9, "UNKNOWN")] {
            assert_eq!(process(kind), Process::Other, "{name}");
        }
        for kind in [-1, 10, 11, 100, i32::MAX, i32::MIN] {
            assert_eq!(process(kind), Process::Other, "kind {kind}: one that the table does not have asks for nothing");
        }
    }

    /// A moment that a test can move: `start` and so many seconds after it.
    fn at(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn a_thing_is_mended_three_times_in_a_minute_and_then_left_as_it_is_until_the_minute_has_passed() {
        let (start, mut mends) = (Instant::now(), Mends::default());
        assert!(mends.allow(at(start, 0)) && mends.allow(at(start, 1)) && mends.allow(at(start, 2)), "three times at once is the most");
        assert!(!mends.allow(at(start, 3)), "a fourth in the same minute is left as it is");
        assert!(!mends.allow(at(start, 59)), "and a fifth, to the last second of the minute of the first");
        assert!(mends.allow(at(start, 60)), "the first of the three is a minute old: one may be done, and it is counted");
        assert!(!mends.allow(at(start, 60)), "but not two");
        assert!(mends.allow(at(start, 62)), "the second is a minute old at 61, and the third at 62");
    }

    #[test]
    fn a_mend_that_was_left_undone_is_not_counted_so_a_thing_that_is_left_for_a_long_time_is_mended_again() {
        let (start, mut mends) = (Instant::now(), Mends::new(1, Duration::from_secs(10)));
        assert!(mends.allow(at(start, 0)));
        for second in 1..10 {
            assert!(!mends.allow(at(start, second)), "second {second}: asked and left undone, as often as it is asked");
        }
        assert!(mends.allow(at(start, 10)), "the ones that were left undone did not move the time that the first was done at");
    }

    #[test]
    fn a_mend_that_is_asked_for_before_the_last_one_is_not_a_reason_to_fail() {
        let (start, mut mends) = (Instant::now(), Mends::new(1, Duration::from_secs(10)));
        assert!(mends.allow(at(start, 5)));
        assert!(!mends.allow(at(start, 0)), "a clock that went back is not asked to count: the one done at 5 is still within the ten seconds");
    }

    #[test]
    fn a_page_is_where_the_system_says_and_only_a_place_that_a_page_may_be_taken_to_is_kept() {
        let mut going = Going::default();
        assert_eq!(going.address(), None, "a page that has not been anywhere");
        assert_eq!(going.whereabouts(), Whereabouts::Unsaid);
        going.is_at("https://example.com/a?b=c#d");
        assert_eq!(going.address().as_deref(), Some("https://example.com/a?b=c#d"));
        // Mended to the new fact: `about:blank` is no longer in this list. A page that went there is at its blank page and not at the address that it left (`a_page_that_went_back_to_its_blank_page_is_no_longer_at_the_address_that_it_left`).
        for elsewhere in ["data:text/html;charset=utf-8;base64,PCFkb2N0eXBlIGh0bWw+", "chrome-error://chromewebdata/", "file:///C:/Windows/win.ini", "javascript:alert(1)", "", "https://user@elsewhere.example/"] {
            going.is_at(elsewhere);
            assert_eq!(going.address().as_deref(), Some("https://example.com/a?b=c#d"), "{elsewhere:?} is no place to take the page to again");
        }
        going.is_at("  http://example.org/next  ");
        assert_eq!(going.address().as_deref(), Some("http://example.org/next"), "the address with no space round it, as a tab goes to one");
    }

    #[test]
    fn a_page_that_went_back_to_its_blank_page_is_no_longer_at_the_address_that_it_left() {
        let mut going = Going::default();
        going.is_at("https://example.com/a");
        going.is_at("about:blank");
        assert_eq!(going.whereabouts(), Whereabouts::Blank);
        assert_eq!(going.address(), None, "a page that is brought back is not taken to the page that the person left");
        going.is_at("chrome-error://chromewebdata/");
        assert_eq!(going.whereabouts(), Whereabouts::Blank, "a document that is no place for a page says nothing, and the blank page is where the page still is");
        going.is_at("https://example.com/b");
        assert_eq!(going.address().as_deref(), Some("https://example.com/b"), "a page that goes on from its blank page is at the new address");

        // The blank page that the tab asked for is named by a `data:` document at each start of it (`OWN`), and the system may say that for its address as well.
        let mut asked = Going::default();
        asked.is_at("https://example.com/c");
        asked.asks_for_blank();
        assert_eq!(asked.starting(Place::Main, OWN), FOLLOWED);
        asked.is_at("data:text/html;charset=utf-8;base64,PGI+eDwvYj4=");
        assert_eq!(asked.address().as_deref(), Some("https://example.com/c"), "a document of HTML that is not the blank page of the tab is no place and says nothing");
        asked.is_at(OWN);
        assert_eq!((asked.whereabouts(), asked.address()), (Whereabouts::Blank, None));
    }

    #[test]
    fn a_page_that_ended_is_brought_back_by_a_request_for_the_address_that_it_was_at_and_not_by_a_reload() {
        let page = Calls::default();
        assert_eq!(come_back(&page, Some("https://example.com/a?b=c#d")), Ok(()));
        assert_eq!(page.lines(), ["navigate https://example.com/a?b=c#d"], "a request for the address, and not the request that the page's last document was made by");
        assert_eq!(come_back(&page, None), Ok(()));
        assert_eq!(page.lines(), ["reload"], "a page that was at no address, its blank page, is loaded again");
    }

    #[test]
    fn a_page_that_cannot_be_brought_back_says_why_and_is_asked_one_thing() {
        let page = Calls::default();
        page.refuses.set(true);
        assert_eq!(come_back(&page, Some("https://example.com/")), Err("the web view is closing".to_string()));
        assert_eq!(page.lines(), ["navigate https://example.com/"], "a refused request for the address is not followed by a reload");
        assert_eq!(come_back(&page, None), Err("the web view is closing".to_string()));
        assert_eq!(page.lines(), ["reload"]);
    }

    #[test]
    fn a_page_is_loaded_again_by_its_own_count_of_the_times_and_a_page_that_is_new_has_none() {
        let start = Instant::now();
        let (mut one, mut other) = (Going::default(), Going::default());
        assert!(one.may_reload(at(start, 0)) && one.may_reload(at(start, 1)) && one.may_reload(at(start, 2)));
        assert!(!one.may_reload(at(start, 3)));
        assert!(other.may_reload(at(start, 3)), "the count is the page's own: another page that ended is loaded again");
    }
}

// What a hard reload tells the web view's protocol.
#[cfg(test)]
#[path = "nav_hard_reload_tests.rs"]
mod hard_reload_tests;
