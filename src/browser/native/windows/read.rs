//! What a page is, as the window is told of it (row 18 of the plan for the Windows page): its address, its title, whether it is loading, whether it can go back and forward, and whether it did not load.
//!
//! The Mac's page reads these from its web view after each thing that happens and tells what differs from what it told last (`read`). The web view of Windows says them with events (`SourceChanged`,
//! `DocumentTitleChanged`, `HistoryChanged`, `NavigationStarting`, `ContentLoading`, `NavigationCompleted`), and has no flag for a load that is on its way and none for a page that did not load, so a page of Windows
//! does what the Mac's does with what these events say (measured with a real runtime, 157.0.4341.60):
//!
//! - The address, the title and the two flags of the history are read from the page at each event that says one of them changed, at the commit of a document and at the end of a navigation (for a change that came with no
//!   event of its own), and what differs from what the window was told is told, in that order. The first reading tells all three, whatever they are: a page that is made again in place of one that ended must not leave
//!   the window with the flags of the old one.
//! - The blank page has no title. The system names it `about:blank` and its title by its address, which a tab would then show on its chip in place of `New tab`.
//! - A load is a navigation of the page itself that is followed, from its start to its end, by the system's number for it (`NavigationId`): the end of another is no end of this one. Each navigation that starts ends with an
//!   event, also one that is stopped, one that another replaces (which ends before the other starts) and one that is cancelled (which is not followed here, and so is no load). A change of a fragment and a
//!   `history.pushState` are no navigation: they start and end nothing, and the address and the title change with no load. A document that commits for a number that was not seen to start is a page that loads.
//! - A page that does not load is a page of the runtime's own, which it commits as the document and which says so (`ContentLoading`, `IsErrorPage`) before its title is set and before the end of the navigation says why.
//!   The window is told that the page failed at that commit, in the plain words, so that the title of an error page comes to a page that has failed (the window keeps a page in its history when its title comes and the
//!   page has not failed), and again, in the words for the status, when the navigation ends.
//! - The error page tries again by itself: a second after it was shown, and then every few seconds. That is a start that no person asked for, to the address that the page is at, and it ends with `connection aborted`
//!   while the server is down. It is no load that the window is told of, and the page stays failed; a try that does load commits a document that is no error page, which is a page that loads. A navigation that ends with no
//!   failure over an error page (one that was stopped, or replaced) leaves the page failed, for the error page is still what is shown.
//! - The window marks a page as loading when it asks for an address, and a fragment of the page that is shown starts no navigation to end it, so a page at rest whose address changed is told as not loading, once (the
//!   events of its title and its history, which come after, tell what changed and no more).
//!
//! This file does not name the window (`wire`): what it says is `Change`s, which `watch` puts in events.

use super::super::model::{Change, PageState};
use super::nav;
use super::watch::Where;
use super::web::its;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use webview2_com::take_pwstr;
use windows::core::{BOOL, PWSTR};

/// What the system calls the blank page of a tab, and the title that it gives it by its address.
const BLANK: &str = "about:blank";

/// What a page says of itself when it is asked, besides where it is (`Where`).
pub(super) trait Says: Where {
    /// The title of the page's document, in the system's own form.
    fn title(&self) -> Result<String, String>;
    /// Whether the page can go back, and whether it can go forward.
    fn history(&self) -> Result<(bool, bool), String>;
}

impl Says for ICoreWebView2 {
    fn title(&self) -> Result<String, String> {
        let mut text = PWSTR::null();
        // SAFETY: a call on an interface that is alive, from the thread that made it; the call writes a text that is the caller's to free, which `take_pwstr` does.
        unsafe { self.DocumentTitle(&mut text) }.map_err(its("DocumentTitle"))?;
        Ok(take_pwstr(text))
    }

    fn history(&self) -> Result<(bool, bool), String> {
        let (mut back, mut forward) = (BOOL(0), BOOL(0));
        // SAFETY: as above.
        unsafe { self.CanGoBack(&mut back) }.map_err(its("CanGoBack"))?;
        // SAFETY: as above.
        unsafe { self.CanGoForward(&mut forward) }.map_err(its("CanGoForward"))?;
        Ok((back.as_bool(), forward.as_bool()))
    }
}

/// A page that is not there: it says nothing, so nothing of it is told. A handler that the system calls with no page still does what it can do without one: it cancels what is not followed, and tells how a load ended.
pub(super) struct Nowhere;

impl Where for Nowhere {
    fn source(&self) -> Result<String, String> {
        Err("there is no page".to_string())
    }
}

impl Says for Nowhere {
    fn title(&self) -> Result<String, String> {
        Err("there is no page".to_string())
    }

    fn history(&self) -> Result<(bool, bool), String> {
        Err("there is no page".to_string())
    }
}

/// The page that a handler was given, or no page.
pub(super) fn or_nowhere(page: &Option<ICoreWebView2>) -> &dyn Says {
    match page {
        Some(page) => page,
        None => &Nowhere,
    }
}

/// What a page said of itself at one moment. A fact that could not be read is not there, and is not told.
struct Seen {
    url: Option<String>,
    title: Option<String>,
    history: Option<(bool, bool)>,
}

/// Asks the page for what it says of itself, the blank page having no title.
fn look(page: &dyn Says) -> Seen {
    let url = page.source().inspect_err(|why| log::debug!("where the page is could not be read: {why}")).ok();
    let title = page.title().inspect_err(|why| log::debug!("the title of the page could not be read: {why}")).ok().map(|title| if url.as_deref() == Some(BLANK) { String::new() } else { title });
    let history = page.history().inspect_err(|why| log::debug!("what the page can go back and forward to could not be read: {why}")).ok();
    Seen { url, title, history }
}

/// What the window was told of a page, and what the events say of it that the page itself does not: the load that is on its way, and the page of an error that is shown.
#[derive(Debug, Default)]
pub(super) struct Reading {
    /// What the window holds of the page by what it was told: each change that is told is applied to it as the window applies it, so that what is told next is judged against what the window will hold.
    told: PageState,
    /// The address, the title and the history were told once.
    read_once: bool,
    /// The navigation of the page itself that is on its way, by the system's number for it.
    going: Option<u64>,
    /// The page that is shown is the system's own page of an error, and the words of why it did not load.
    error: Option<String>,
}

impl Reading {
    /// A navigation of the page itself that is followed starts, as `id`, to `uri`, and `by_a_person` says whether a person asked for it (the system calls what the program asks for so as well). The window is told that
    /// the page loads, except for the system's own try again of its page of an error, which nobody asked for and which goes to the address that the page is at.
    pub(super) fn starting(&mut self, page: &dyn Says, id: u64, uri: &str, by_a_person: bool) -> Vec<Change> {
        if !by_a_person && self.error.is_some() && page.source().is_ok_and(|at| at == uri) {
            return Vec::new();
        }
        self.going = Some(id);
        let mut told = Vec::new();
        self.loads(&mut told);
        told
    }

    /// Whether a navigation of the page itself is on its way: one that was followed (`starting`) and has not ended (`ended`). A page that is brought back while it is (`Going::whereabouts`) is brought to where it was going.
    pub(super) fn on_its_way(&self) -> bool {
        self.going.is_some()
    }

    /// The page committed a document, which is the system's page of an error where `error_page` says so, as navigation `id`. A page of an error is told as failed now, before its title comes.
    pub(super) fn committed(&mut self, page: &dyn Says, id: u64, error_page: bool) -> Vec<Change> {
        let (seen, first) = (look(page), self.first_reading());
        let mut told = Vec::new();
        self.going = Some(id);
        self.address(&mut told, &seen, first);
        if error_page {
            // The words for the status come with the end of the navigation; until then the words that the window holds stay (no worse words than the plain ones are ever put in their place).
            let words = self.told.failed.clone().unwrap_or_else(nav::unnamed_failure);
            self.error = Some(words.clone());
            self.fails(&mut told, words);
        } else {
            self.error = None;
            self.loads(&mut told);
        }
        self.title(&mut told, &seen, first);
        self.history(&mut told, &seen, first);
        told
    }

    /// The page says that its address, its title or its history changed. A page that no navigation is on its way for is at rest, which the window may not hold (it marks a page as loading when it asks, and a change of
    /// a fragment or a pushed address is a change of the address with no navigation to end): so a page at rest whose address changed here is told as not loading, and what the window holds as loading is let go.
    pub(super) fn changed(&mut self, page: &dyn Says) -> Vec<Change> {
        let (seen, first) = (look(page), self.first_reading());
        let mut told = Vec::new();
        self.address(&mut told, &seen, first);
        self.title(&mut told, &seen, first);
        self.history(&mut told, &seen, first);
        let moved = told.iter().any(|change| matches!(change, Change::Url(_)));
        if self.going.is_none() && (moved || self.told.loading) {
            self.put(&mut told, Change::Loading(false));
        }
        told
    }

    /// Navigation `id` of the page ended, with the words of why the page did not load where it did not (`nav::failure`). The end of a navigation that another has replaced says nothing of the page's load. What is
    /// shown is the system's page of an error where one was committed and nothing came after it, so a navigation that ended with no failure over it (it was stopped, or replaced) leaves the page failed.
    pub(super) fn ended(&mut self, page: &dyn Says, id: u64, failure: Option<String>) -> Vec<Change> {
        if self.going.is_some_and(|going| going != id) {
            return Vec::new();
        }
        self.going = None;
        let (seen, first) = (look(page), self.first_reading());
        let mut told = Vec::new();
        self.address(&mut told, &seen, first);
        let failed = match failure {
            Some(words) => {
                if self.error.is_some() {
                    self.error = Some(words.clone());
                }
                Some(words)
            }
            None => self.error.clone(),
        };
        if let Some(words) = &failed {
            self.fails(&mut told, words.clone());
        }
        self.title(&mut told, &seen, first);
        self.history(&mut told, &seen, first);
        if failed.is_none() {
            self.stops(&mut told);
        }
        told
    }

    /// Tells a change, and applies it to what the window holds.
    fn put(&mut self, told: &mut Vec<Change>, change: Change) {
        self.told.apply(change.clone());
        told.push(change);
    }

    /// Whether this is the first reading, which tells all three facts.
    fn first_reading(&mut self) -> bool {
        !std::mem::replace(&mut self.read_once, true)
    }

    fn loads(&mut self, told: &mut Vec<Change>) {
        if !self.told.loading {
            self.put(told, Change::Loading(true));
        }
    }

    fn stops(&mut self, told: &mut Vec<Change>) {
        if self.told.loading {
            self.put(told, Change::Loading(false));
        }
    }

    fn fails(&mut self, told: &mut Vec<Change>, words: String) {
        if self.told.failed.as_ref() != Some(&words) {
            self.put(told, Change::Failed(words));
        }
    }

    fn address(&mut self, told: &mut Vec<Change>, seen: &Seen, first: bool) {
        if let Some(url) = &seen.url
            && (first || *url != self.told.url)
        {
            self.put(told, Change::Url(url.clone()));
        }
    }

    /// The title is judged as the window keeps it (without the characters that turn a line round), or one that has them would be told again at each event.
    fn title(&mut self, told: &mut Vec<Change>, seen: &Seen, first: bool) {
        if let Some(title) = &seen.title
            && (first || crate::wire::without_turning(title) != self.told.title)
        {
            self.put(told, Change::Title(title.clone()));
        }
    }

    fn history(&mut self, told: &mut Vec<Change>, seen: &Seen, first: bool) {
        if let Some((back, forward)) = seen.history
            && (first || back != self.told.can_back || forward != self.told.can_forward)
        {
            self.put(told, Change::History { back, forward });
        }
    }
}

/// A page that says what it is told to, for the tests of this file and of `watch`.
#[cfg(test)]
pub(super) struct Face {
    facts: std::cell::RefCell<(String, String, bool, bool)>,
    unreadable: std::cell::Cell<bool>,
}

#[cfg(test)]
impl Face {
    pub(super) fn at(url: &str, title: &str, back: bool, forward: bool) -> Face {
        Face { facts: std::cell::RefCell::new((url.to_string(), title.to_string(), back, forward)), unreadable: std::cell::Cell::new(false) }
    }

    pub(super) fn show(&self, url: &str, title: &str, back: bool, forward: bool) {
        *self.facts.borrow_mut() = (url.to_string(), title.to_string(), back, forward);
    }

    pub(super) fn cannot_say(&self) {
        self.unreadable.set(true);
    }

    fn said<T>(&self, fact: impl FnOnce(&(String, String, bool, bool)) -> T) -> Result<T, String> {
        if self.unreadable.get() { Err("the system gave nothing".to_string()) } else { Ok(fact(&self.facts.borrow())) }
    }
}

#[cfg(test)]
impl Where for Face {
    fn source(&self) -> Result<String, String> {
        self.said(|facts| facts.0.clone())
    }
}

#[cfg(test)]
impl Says for Face {
    fn title(&self) -> Result<String, String> {
        self.said(|facts| facts.1.clone())
    }

    fn history(&self) -> Result<(bool, bool), String> {
        self.said(|facts| (facts.2, facts.3))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::model::allowed_page;
    use super::*;

    const A: &str = "https://a.test/";
    const B: &str = "https://b.test/";
    const GONE: &str = "https://gone.invalid/";

    /// The window as it keeps a page that is told things (`native_page_said`): what the changes make of the page, and the visits that it writes (when a title comes or a load ends, and the page has not failed).
    struct Window {
        page: PageState,
        visits: Vec<(String, String)>,
    }

    impl Window {
        fn hears(&mut self, changes: &[Change]) {
            for change in changes {
                let writes = matches!(change, Change::Title(_) | Change::Loading(false));
                self.page.apply(change.clone());
                if writes && self.page.failed.is_none() && allowed_page(&self.page.url) {
                    let visit = (self.page.url.clone(), self.page.title.clone());
                    if self.visits.last() != Some(&visit) {
                        self.visits.push(visit);
                    }
                }
            }
        }
    }

    /// A page, what it says, and the window that hears of it: each call is one event of the system, and gives what the window was told of it.
    struct Session {
        face: Face,
        reading: Reading,
        window: Window,
    }

    impl Session {
        /// A page that has said nothing yet, and says this.
        fn fresh(url: &str, title: &str, back: bool, forward: bool) -> Session {
            Session { face: Face::at(url, title, back, forward), reading: Reading::default(), window: Window { page: PageState::default(), visits: Vec::new() } }
        }

        /// A page at rest that the window has been told all about.
        fn at_rest(url: &str, title: &str, back: bool, forward: bool) -> Session {
            let mut session = Session::fresh(url, title, back, forward);
            let _ = session.changed();
            session.window.visits.clear();
            session
        }

        fn say(&mut self, told: Vec<Change>) -> Vec<Change> {
            self.window.hears(&told);
            told
        }

        fn start(&mut self, id: u64, uri: &str, by_a_person: bool) -> Vec<Change> {
            let told = self.reading.starting(&self.face, id, uri, by_a_person);
            self.say(told)
        }

        fn commit(&mut self, id: u64, error_page: bool) -> Vec<Change> {
            let told = self.reading.committed(&self.face, id, error_page);
            self.say(told)
        }

        fn changed(&mut self) -> Vec<Change> {
            let told = self.reading.changed(&self.face);
            self.say(told)
        }

        fn end(&mut self, id: u64, success: bool, status: i32, http: u16) -> Vec<Change> {
            let told = self.reading.ended(&self.face, id, nav::failure(success, status, http));
            self.say(told)
        }

        fn loaded(&mut self, id: u64) -> Vec<Change> {
            self.end(id, true, 0, 0)
        }

        /// What the system says of a navigation that was stopped, or that another replaced.
        fn aborted(&mut self, id: u64) -> Vec<Change> {
            self.end(id, false, 9, 0)
        }
    }

    fn url(text: &str) -> Change {
        Change::Url(text.to_string())
    }

    fn title(text: &str) -> Change {
        Change::Title(text.to_string())
    }

    fn history(back: bool, forward: bool) -> Change {
        Change::History { back, forward }
    }

    fn failed(words: &str) -> Change {
        Change::Failed(words.to_string())
    }

    const UNNAMED: &str = "The page could not be loaded";
    const NAME_NOT_FOUND: &str = "The server's name could not be found";

    /// A page of the web that is shown, and then fails to load as the system's page of an error (`ContentLoading` says so before the title comes, the end says why), on a session that is at rest on `A`.
    fn failed_at_gone() -> Session {
        let mut session = Session::at_rest(A, "A", true, false);
        assert_eq!(session.start(18, GONE, true), [Change::Loading(true)]);
        session.face.show(GONE, "A", true, false);
        assert_eq!(session.changed(), [url(GONE)]);
        assert_eq!(session.commit(18, true), [failed(UNNAMED)]);
        session.face.show(GONE, "gone.invalid", true, false);
        assert_eq!(session.changed(), [title("gone.invalid")]);
        assert_eq!(session.end(18, false, 13, 0), [failed(NAME_NOT_FOUND)]);
        session
    }

    #[test]
    fn a_page_that_starts_to_load_is_told_to_load_and_when_the_load_ends_it_is_told_that_it_stopped() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(3, B, true), [Change::Loading(true)]);
        session.face.show(B, "A", true, false);
        assert_eq!(session.changed(), [url(B), history(true, false)]);
        assert_eq!(session.commit(3, false), []);
        session.face.show(B, "B", true, false);
        assert_eq!(session.changed(), [title("B")]);
        assert_eq!(session.loaded(3), [Change::Loading(false)]);
        let page = &session.window.page;
        assert_eq!((page.url.as_str(), page.title.as_str(), page.loading, page.can_back, page.can_forward, page.failed.as_deref()), (B, "B", false, true, false, None));
        assert_eq!(session.window.visits, [(B.to_string(), "B".to_string())]);
    }

    #[test]
    fn the_address_the_title_and_the_history_are_told_when_they_change_and_not_when_they_do_not() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(3, A, true), [Change::Loading(true)]);
        assert_eq!(session.changed(), [], "nothing differs from what the window was told");
        session.face.show(A, "A", true, false);
        assert_eq!(session.changed(), [history(true, false)]);
        session.face.show(A, "A", true, true);
        assert_eq!(session.changed(), [history(true, true)]);
        session.face.show("https://a.test/next", "Next", true, true);
        assert_eq!(session.changed(), [url("https://a.test/next"), title("Next")], "the address comes before the title");
        assert_eq!(session.changed(), []);
    }

    #[test]
    fn the_first_reading_tells_all_three_whatever_they_are_so_that_a_page_made_again_leaves_nothing_of_the_old_one() {
        let mut session = Session::fresh("about:blank", "", false, false);
        assert_eq!(session.changed(), [url("about:blank"), title(""), history(false, false), Change::Loading(false)]);
        let mut session = Session::fresh(A, "A", true, false);
        session.window.page.can_back = false;
        session.window.page.can_forward = true;
        assert_eq!(session.start(2, A, true), [Change::Loading(true)]);
        assert_eq!(session.changed(), [url(A), title("A"), history(true, false)]);
        assert!(!session.window.page.can_forward, "the flags of the page that ended are not left to the one that is made again");
    }

    #[test]
    fn the_blank_page_has_no_title_of_its_own_and_a_tab_shows_new_tab_on_its_chip() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(5, "data:text/html;charset=utf-8;base64,PCFkb2N0eXBlIGh0bWw+", false), [Change::Loading(true)]);
        session.face.show("about:blank", "A", true, false);
        assert_eq!(session.changed(), [url("about:blank"), title(""), history(true, false)], "the title of the page that was there is not the blank page's");
        session.face.show("about:blank", "about:blank", true, false);
        assert_eq!(session.changed(), [], "the system names the blank page's title by its address, and the page has none");
        assert_eq!(session.loaded(5), [Change::Loading(false)]);
        assert_eq!(session.window.page.title, "");
        assert!(session.window.visits.is_empty(), "the blank page is no visit");
    }

    #[test]
    fn a_page_that_has_no_title_of_its_own_keeps_the_one_that_the_system_gives_it_by_its_address() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(4, "https://c.test/notitle", true), [Change::Loading(true)]);
        session.face.show("https://c.test/notitle", "c.test/notitle", true, false);
        assert_eq!(session.changed(), [url("https://c.test/notitle"), title("c.test/notitle"), history(true, false)]);
    }

    #[test]
    fn a_change_of_a_fragment_or_a_pushed_address_changes_the_address_and_the_title_and_loads_nothing() {
        let mut session = Session::at_rest(A, "A", false, false);
        session.face.show("https://a.test/#x", "A", false, false);
        assert_eq!(session.changed(), [url("https://a.test/#x"), Change::Loading(false)]);
        session.face.show("https://a.test/pushed", "A pushed", true, false);
        assert_eq!(session.changed(), [url("https://a.test/pushed"), title("A pushed"), history(true, false), Change::Loading(false)]);
        assert!(!session.window.page.loading);
    }

    #[test]
    fn a_page_at_rest_whose_address_changed_is_told_as_not_loading_once_so_that_the_mark_the_window_made_when_it_asked_for_a_fragment_goes() {
        let mut session = Session::at_rest(A, "A", false, false);
        session.window.page.loading = true;
        session.face.show("https://a.test/#y", "A", false, false);
        assert_eq!(session.changed(), [url("https://a.test/#y"), Change::Loading(false)]);
        assert!(!session.window.page.loading);
        // The events of the history and of the title that come after the address say what changed in them, and no more.
        assert_eq!(session.changed(), [], "nothing changed");
        session.face.show("https://a.test/#y", "A, a fragment of it", true, false);
        assert_eq!(session.changed(), [title("A, a fragment of it"), history(true, false)], "a page at rest is not told again as not loading when its address is the same");
    }

    #[test]
    fn a_page_that_did_not_load_is_told_as_failed_before_its_title_comes_and_is_never_a_visit() {
        let session = failed_at_gone();
        let page = &session.window.page;
        assert_eq!((page.url.as_str(), page.title.as_str(), page.loading, page.failed.as_deref()), (GONE, "gone.invalid", false, Some(NAME_NOT_FOUND)));
        assert!(session.window.visits.is_empty(), "a page that failed is not kept in the history: {:?}", session.window.visits);
    }

    #[test]
    fn the_system_trying_its_page_of_an_error_again_is_no_load_and_leaves_the_page_failed() {
        let mut session = failed_at_gone();
        assert_eq!(session.start(19, GONE, false), [], "a start that nobody asked for, to the address that the page is at");
        assert_eq!(session.aborted(19), []);
        assert_eq!(session.window.page.failed.as_deref(), Some(NAME_NOT_FOUND));
        assert!(!session.window.page.loading);
        assert!(session.window.visits.is_empty());
    }

    #[test]
    fn a_start_that_a_person_asked_for_at_the_address_of_a_page_of_an_error_is_a_load() {
        let mut session = failed_at_gone();
        assert_eq!(session.start(19, GONE, true), [Change::Loading(true)]);
        assert_eq!(session.window.page.failed, None, "a page that starts to load has not failed yet");
    }

    #[test]
    fn a_try_again_that_loads_is_a_page_that_loads_and_the_failure_goes() {
        let mut session = failed_at_gone();
        assert_eq!(session.start(21, GONE, false), []);
        assert_eq!(session.commit(21, false), [Change::Loading(true)]);
        assert_eq!(session.window.page.failed, None);
        session.face.show(GONE, "Back again", true, false);
        assert_eq!(session.changed(), [title("Back again")]);
        assert_eq!(session.loaded(21), [Change::Loading(false)]);
        assert_eq!(session.window.visits, [(GONE.to_string(), "Back again".to_string())], "the page loaded, and is kept");
    }

    #[test]
    fn a_navigation_that_is_stopped_over_a_page_of_an_error_leaves_the_page_failed_for_that_is_what_is_shown() {
        let mut session = failed_at_gone();
        assert_eq!(session.start(22, "https://slow.test/", true), [Change::Loading(true)]);
        assert_eq!(session.aborted(22), [failed(NAME_NOT_FOUND)]);
        assert_eq!(session.window.page.failed.as_deref(), Some(NAME_NOT_FOUND));
        assert!(!session.window.page.loading);
    }

    #[test]
    fn a_navigation_that_is_stopped_over_a_page_that_was_fine_leaves_it_so() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(7, "https://slow.test/", true), [Change::Loading(true)]);
        assert_eq!(session.aborted(7), [Change::Loading(false)]);
        assert_eq!(session.window.page.failed, None);
    }

    #[test]
    fn the_end_of_a_navigation_that_another_replaced_is_no_end_of_the_load_in_either_order() {
        let mut session = Session::at_rest(A, "A", false, false);
        // What the system does: the end of the first comes before the start of the second.
        assert_eq!(session.start(13, "https://slow.test/", true), [Change::Loading(true)]);
        assert_eq!(session.aborted(13), [Change::Loading(false)]);
        assert_eq!(session.start(14, B, true), [Change::Loading(true)]);
        assert_eq!(session.loaded(14), [Change::Loading(false)]);
        // The other order, which nothing says cannot be: the end of the first comes after the start of the second.
        assert_eq!(session.start(15, "https://slow.test/", true), [Change::Loading(true)]);
        assert_eq!(session.start(16, B, true), []);
        assert_eq!(session.aborted(15), [], "the page is still loading what the second asked for");
        assert!(session.window.page.loading);
        assert_eq!(session.loaded(16), [Change::Loading(false)]);
    }

    #[test]
    fn a_failure_that_comes_after_another_navigation_started_is_not_the_failure_of_the_page() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(30, GONE, true), [Change::Loading(true)]);
        assert_eq!(session.start(31, B, true), []);
        assert_eq!(session.end(30, false, 13, 0), [], "the first one failed late: the second is what the page is loading");
        assert_eq!(session.window.page.failed, None);
        assert_eq!(session.loaded(31), [Change::Loading(false)]);
    }

    #[test]
    fn the_end_of_a_navigation_that_was_cancelled_and_never_followed_changes_nothing_of_a_page_that_loads() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(23, B, true), [Change::Loading(true)]);
        assert_eq!(session.end(24, false, 14, 0), [], "the page that was told to go to a program's address stays where it was");
        assert!(session.window.page.loading);
    }

    #[test]
    fn a_document_that_commits_for_a_navigation_that_was_not_seen_to_start_is_a_page_that_loads() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.commit(9, false), [Change::Loading(true)]);
        assert_eq!(session.loaded(9), [Change::Loading(false)]);
    }

    #[test]
    fn a_redirect_starts_one_load_and_not_two() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(20, "https://r.test/", true), [Change::Loading(true)]);
        assert_eq!(session.start(20, B, true), []);
        assert_eq!(session.loaded(20), [Change::Loading(false)]);
    }

    #[test]
    fn a_page_that_a_server_answered_with_an_error_is_a_page_that_loaded_and_is_kept() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(21, "https://c.test/err500", true), [Change::Loading(true)]);
        session.face.show("https://c.test/err500", "A", true, false);
        assert_eq!(session.changed(), [url("https://c.test/err500"), history(true, false)]);
        assert_eq!(session.commit(21, false), []);
        session.face.show("https://c.test/err500", "server error", true, false);
        assert_eq!(session.changed(), [title("server error")]);
        assert_eq!(session.end(21, false, 0, 500), [Change::Loading(false)]);
        assert_eq!(session.window.visits, [("https://c.test/err500".to_string(), "server error".to_string())]);
    }

    #[test]
    fn what_the_page_cannot_say_is_not_told_and_the_rest_still_is() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(3, B, true), [Change::Loading(true)]);
        session.face.show(B, "B", true, false);
        session.face.cannot_say();
        assert_eq!(session.changed(), [], "no fact, no change");
        assert_eq!(session.loaded(3), [Change::Loading(false)], "the load still ends");
    }

    #[test]
    fn a_title_with_a_character_that_turns_the_line_round_is_told_once_and_the_window_keeps_it_without() {
        let mut session = Session::at_rest(A, "A", false, false);
        assert_eq!(session.start(3, A, true), [Change::Loading(true)]);
        session.face.show(A, "ab\u{202e}cd", false, false);
        assert_eq!(session.changed(), [title("ab\u{202e}cd")]);
        assert_eq!(session.window.page.title, "abcd");
        assert_eq!(session.changed(), [], "what the window holds is judged as the window keeps it");
    }

    #[test]
    fn a_page_of_an_error_that_is_loaded_again_by_a_person_fails_again_in_the_words_of_the_new_status() {
        let mut session = failed_at_gone();
        assert_eq!(session.start(25, GONE, true), [Change::Loading(true)]);
        assert_eq!(session.commit(25, true), [failed(UNNAMED)]);
        assert_eq!(session.end(25, false, 6, 0), [failed("The server could not be reached")]);
    }

    #[test]
    fn the_session_that_was_measured_comes_out_as_the_mac_says_it() {
        // /ok from the blank page, a fragment, a page that pushes a state and a title, back, a refused connection, its tries, and the server coming up (WebView2 157.0.4341.60, in this order).
        let mut session = Session::fresh("about:blank", "", false, false);
        assert_eq!(session.start(2, "data:text/html;charset=utf-8;base64,PCFkb2N0eXBl", false), [Change::Loading(true)]);
        assert_eq!(session.commit(2, false), [url("about:blank"), title(""), history(false, false)]);
        assert_eq!(session.loaded(2), [Change::Loading(false)]);
        session.face.show("http://h.test/ok", "", true, false);
        assert_eq!(session.start(3, "http://h.test/ok", true), [Change::Loading(true)]);
        assert_eq!(session.changed(), [url("http://h.test/ok"), history(true, false)]);
        assert_eq!(session.commit(3, false), []);
        session.face.show("http://h.test/ok", "/ok", true, false);
        assert_eq!(session.changed(), [title("/ok")]);
        assert_eq!(session.loaded(3), [Change::Loading(false)]);
        session.face.show("http://h.test/ok#x", "/ok", true, false);
        assert_eq!(session.changed(), [url("http://h.test/ok#x"), Change::Loading(false)]);
        session.face.show("http://127.0.0.1:1/x", "/ok", true, false);
        assert_eq!(session.start(16, "http://127.0.0.1:1/x", true), [Change::Loading(true)]);
        assert_eq!(session.changed(), [url("http://127.0.0.1:1/x")]);
        assert_eq!(session.commit(16, true), [failed(UNNAMED)]);
        session.face.show("http://127.0.0.1:1/x", "127.0.0.1", true, false);
        assert_eq!(session.changed(), [title("127.0.0.1")]);
        assert_eq!(session.end(16, false, 0, 0), [], "the status that a refused connection says is the plain words, which the page was told already");
        assert_eq!(session.start(17, "http://127.0.0.1:1/x", false), []);
        assert_eq!(session.aborted(17), []);
        assert_eq!(session.start(18, "http://127.0.0.1:1/x", false), []);
        assert_eq!(session.commit(18, false), [Change::Loading(true)]);
        session.face.show("http://127.0.0.1:1/x", "/x", true, false);
        assert_eq!(session.changed(), [title("/x")]);
        assert_eq!(session.loaded(18), [Change::Loading(false)]);
        let page = &session.window.page;
        assert_eq!((page.url.as_str(), page.title.as_str(), page.loading, page.failed.as_deref()), ("http://127.0.0.1:1/x", "/x", false, None));
        assert_eq!(session.window.visits, [("http://h.test/ok".to_string(), "/ok".to_string()), ("http://h.test/ok#x".to_string(), "/ok".to_string()), ("http://127.0.0.1:1/x".to_string(), "/x".to_string())]);
    }
}
