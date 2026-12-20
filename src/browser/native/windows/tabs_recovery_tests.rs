//! Where a tab comes back when the browser process of the runtime ends before its page has said where it is (`Tab::lose`, `Tabs::mend`). The pages that a layout kept are made a moment before the browser process can end,
//! and a page that is made again has loaded nothing yet, so neither has said an address: the tab is where it was last opened or sent, and what a page said wins over what it was asked. An address that a person typed and sent
//! to a page that is at its blank page has not been said by the page either: the tab is bound for it all the same, until the page says that it is at an address, or the person stops it.

use super::super::nav::{self, Browse, Going};
use super::super::read::Face;
use super::*;

/// What the pages did, in order, in one log.
type Log = Rc<RefCell<Vec<String>>>;

fn new_log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn lines(log: &Log) -> Vec<String> {
    log.borrow_mut().drain(..).collect()
}

/// A page that writes what it is asked in the log, and says where it is only where the test gives it an address (a document that committed in it). A page that keeps where it was taken (`remembering`) keeps it as the
/// system's own page does (`Going`, which `nav::go` writes to as the page is asked for an address, or to be at one), and says where it is by that: what it says is then for the test to give (`says`).
struct Page {
    name: &'static str,
    log: Log,
    at: RefCell<Option<String>>,
    going: Option<RefCell<Going>>,
}

impl Page {
    fn said(&self, line: String) -> Result<(), String> {
        self.log.borrow_mut().push(format!("{} {line}", self.name));
        Ok(())
    }

    /// The system says that a document of `uri` committed in this page, which keeps where it was taken.
    fn says(&self, uri: &str) {
        self.going.as_ref().expect("a page that keeps where it was taken").borrow_mut().is_at(uri);
    }

    /// The system starts navigation `id` of this page, to `uri`: it is on its way until it ends (`ends`), and a document of the web that commits for it is said by `says`.
    fn starts(&self, id: u64, uri: &str) {
        let mut going = self.going.as_ref().expect("a page that keeps where it was taken").borrow_mut();
        let _ = going.reading().starting(&Face::at("about:blank", "", false, false), id, uri, false);
    }

    /// Navigation `id` of this page ends with no document and no failure: it was stopped, replaced, or turned into a download.
    fn ends(&self, id: u64) {
        let mut going = self.going.as_ref().expect("a page that keeps where it was taken").borrow_mut();
        let _ = going.reading().ended(&Face::at("about:blank", "", false, false), id, None);
    }
}

/// The calls that the system's page makes on its web view, written in the log.
impl Browse for Page {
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
        self.said("hard reload".to_string())
    }

    fn stop(&self) -> Result<(), String> {
        self.said("stop".to_string())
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
        self.said(format!("show {shown}"))
    }

    fn root(&self, _visual: &IUnknown) -> Result<(), String> {
        self.said("root".to_string())
    }

    fn focus(&self) -> Result<(), String> {
        self.said("focus".to_string())
    }

    /// An address is gone to as the system's page goes to one (`Web::load`: `nav::go`) where the page keeps where it was taken, and is written as it was asked otherwise.
    fn load(&self, load: &Load) -> Result<(), String> {
        match (&self.going, load) {
            (Some(going), Load::Url(url)) => nav::go(self, going, &Go::Url(url.clone())),
            _ => self.said(format!("load {load:?}")),
        }
    }

    /// An address, a stop and a step are asked of the web view as the system's page does it (`Web::ask`: `nav::go`) where the page keeps where it was taken, and are written as they were asked otherwise.
    fn ask(&self, ask: &Ask) -> Result<(), String> {
        match (&self.going, ask) {
            (Some(going), Ask::Go(to)) => nav::go(self, going, to),
            _ => self.said(format!("ask {ask:?}")),
        }
    }

    fn inspect(&self) -> Result<(), String> {
        self.said("inspect".to_string())
    }

    fn clear_data(&self, _done: Done) -> Result<(), String> {
        self.said("clear_data".to_string())
    }

    /// What the page keeps of where it was taken, where it keeps it. Nothing where the test gave the page no address, its blank page where it is a document that no page is taken to, and the address where it is one.
    fn address(&self) -> Whereabouts {
        if let Some(going) = &self.going {
            return going.borrow().whereabouts();
        }
        match self.at.borrow().clone() {
            None => Whereabouts::Unsaid,
            Some(at) => match Load::of(&at) {
                Load::Url(at) => Whereabouts::Address(at),
                Load::Blank => Whereabouts::Blank,
            },
        }
    }

    fn close(&self) {
        let _ = self.said("close".to_string());
    }
}

impl Pointed for Page {
    fn mouse(&self, _message: Message) -> Result<(), String> {
        Ok(())
    }

    fn cursor(&self) -> u32 {
        0
    }
}

fn page(name: &'static str, log: &Log) -> Rc<Page> {
    Rc::new(Page { name, log: log.clone(), at: RefCell::new(None), going: None })
}

/// A page that keeps where it was taken, as the system's page does, and has been nowhere.
fn remembering(name: &'static str, log: &Log) -> Rc<Page> {
    Rc::new(Page { name, log: log.clone(), at: RefCell::new(None), going: Some(RefCell::new(Going::default())) })
}

/// A page that says that a document of `at` committed in it.
fn page_at(name: &'static str, log: &Log, at: &str) -> Rc<Page> {
    let page = page(name, log);
    *page.at.borrow_mut() = Some(at.to_string());
    page
}

fn came(page: &Rc<Page>) -> Result<Rc<dyn Made>, String> {
    Ok(page.clone() as Rc<dyn Made>)
}

/// The system as the test makes it: it keeps each request and what it has to answer to, so that the test says when a page comes and which. The browser process ends where the test says so (`ended`).
#[derive(Default)]
struct Ground {
    asked: RefCell<Vec<Option<Then>>>,
    /// The tab that each request was for, in the order that they were made.
    tabs: RefCell<Vec<TabId>>,
    ended: Cell<bool>,
    restarts: Cell<u32>,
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
        self.ended.set(false);
        Ok(())
    }
}

impl Ground {
    /// The system answers the `which`-th request (from 0), and what the tab says to the window is returned.
    fn answer(&self, which: usize, outcome: Result<Rc<dyn Made>, String>) -> Option<Event> {
        let then = self.asked.borrow_mut()[which].take().expect("a request is answered once");
        then(outcome)
    }
}

/// The keyboard of a window that nobody types into: the window has it.
struct Seat;

impl Keys for Seat {
    fn holder(&self) -> Holder {
        Holder::Window
    }

    fn active(&self) -> bool {
        true
    }

    fn give_back(&self) {}
}

/// A surface that has no part of the window's composition behind it.
struct Pad;

impl Hold for Pad {
    fn attachment(&self) -> Option<&dyn PlatformSurfaceAttachment> {
        None
    }
}

fn pads(count: usize) -> Vec<Rc<dyn Hold>> {
    (0..count).map(|_| Rc::new(Pad) as Rc<dyn Hold>).collect()
}

/// The card of the pictures, 560 by 400 points at 40, 40.
fn standard() -> Option<Bounds<Pixels>> {
    Some(Bounds { origin: gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(40.0)), size: gpui_kit::size(gpui_kit::px(560.0), gpui_kit::px(400.0)) })
}

#[test]
fn tabs_that_were_opened_at_addresses_come_back_at_them_when_the_browser_process_ends_before_their_pages_say_anything() {
    let (log, ground) = (new_log(), Rc::new(Ground::default()));
    let tabs = Tabs::new(ground.clone() as Rc<dyn System>, Rc::new(Seat), pads(3));
    // The pages that a layout kept are opened in their order, the second one in front and zoomed, and a blank tab is among them.
    tabs.open(1, "https://one.example/a?b=c#d").expect("opened");
    tabs.open(2, "https://two.example/").expect("opened");
    tabs.open(3, "").expect("opened");
    tabs.select(2);
    tabs.ask(2, Ask::Zoom(1.5));
    for (which, name) in ["p1", "p2", "p3"].into_iter().enumerate() {
        assert!(ground.answer(which, came(&page(name, &log))).is_some(), "{name}");
    }
    assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
    lines(&log);
    // Nothing that they load has committed, and the browser process ends: twice, which the mends allow.
    for round in 0..2 {
        ground.ended.set(true);
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        lines(&log);
        let base = 3 * (round + 1);
        assert_eq!(ground.tabs.borrow()[base..].to_vec(), [1, 2, 3], "round {round}: a page is asked for again for each tab, in their order");
        let names = if round == 0 { ["n1", "n2", "n3"] } else { ["m1", "m2", "m3"] };
        for (which, name) in names.into_iter().enumerate() {
            assert!(ground.answer(base + which, came(&page(name, &log))).is_some(), "round {round}: {name}");
        }
        assert_eq!(
            lines(&log),
            [
                format!("{} show false", names[0]),
                format!("{} load Url(\"https://one.example/a?b=c#d\")", names[0]),
                format!("{} show false", names[1]),
                format!("{} load Url(\"https://two.example/\")", names[1]),
                format!("{} ask Zoom(1.5)", names[1]),
                format!("{} show false", names[2]),
                format!("{} load Blank", names[2]),
            ],
            "round {round}: each tab is made again at the address that it was opened at, and not at the other's, the zoom of the second is given back to its page, and the blank tab is taken nowhere"
        );
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        let placed = lines(&log);
        let shown: Vec<&String> = placed.iter().filter(|line| line.ends_with("show true")).collect();
        assert_eq!(shown, [&format!("{} show true", names[1])], "round {round}: the tab that was in front is in front, and no other page is shown: {placed:?}");
        assert!(tabs.is_front(2), "round {round}");
    }
    assert_eq!(ground.restarts.get(), 2, "each end made the environment again once");
}

#[test]
fn what_a_page_said_wins_over_what_it_was_sent_to_and_where_it_said_nothing_the_address_that_was_sent_last_is_where_the_tab_is() {
    let log = new_log();
    // Opened at one address and sent to another before anything committed: the tab is bound for the other, and a space round it is not part of it.
    let sent = Tab::new(1, Load::Url("https://opened.example/".to_string()));
    sent.made(came(&page("a1", &log)));
    sent.ask(Ask::Go(Go::Url("  https://sent.example/x  ".to_string())));
    sent.lose();
    lines(&log);
    sent.made(came(&page("a2", &log)));
    assert_eq!(lines(&log), ["a2 show false", "a2 load Url(\"https://sent.example/x\")"], "the page that said nothing leaves the tab where it was sent last");
    // Said where it was, and sent to another address that did not commit: the tab is where the page said.
    let said = Tab::new(2, Load::Url("https://opened.example/".to_string()));
    said.made(came(&page_at("b1", &log, "https://reached.example/")));
    said.ask(Ask::Go(Go::Url("https://sent.example/".to_string())));
    said.lose();
    lines(&log);
    said.made(came(&page("b2", &log)));
    assert_eq!(lines(&log), ["b2 show false", "b2 load Url(\"https://reached.example/\")"], "what the page said is where the tab is, and not the address that it never reached");
    // A tab that is sent somewhere while it waits for its page is bound for it, and comes back there if its page says nothing.
    let waiting = Tab::new(3, Load::Blank);
    waiting.ask(Ask::Go(Go::Url("https://waiting.example/".to_string())));
    waiting.made(came(&page("c1", &log)));
    waiting.lose();
    lines(&log);
    waiting.made(came(&page("c2", &log)));
    assert_eq!(lines(&log), ["c2 show false", "c2 load Url(\"https://waiting.example/\")"], "an address that was asked of a tab that had no page is where it is, though the page said nothing yet");
}

#[test]
fn an_address_that_a_page_may_not_go_to_is_never_where_a_tab_is() {
    let log = new_log();
    let tab = Tab::new(1, Load::Url("https://opened.example/".to_string()));
    tab.made(came(&page("p1", &log)));
    for refused in ["file:///C:/Windows/win.ini", "javascript:alert(1)", "https://user@elsewhere.example/", "ftp://example.com/", "about:blank", ""] {
        tab.ask(Ask::Go(Go::Url(refused.to_string())));
    }
    // The ones that are not addresses of the web are not gone to, and nothing else was asked: the tab is where it was opened.
    tab.lose();
    lines(&log);
    tab.made(came(&page("p2", &log)));
    assert_eq!(lines(&log), ["p2 show false", "p2 load Url(\"https://opened.example/\")"], "an address that a page is not taken to was not gone to, so it is not where the tab is");
    let blank = Tab::new(2, Load::Blank);
    blank.made(came(&page("q1", &log)));
    blank.ask(Ask::Go(Go::Url("file:///C:/Windows/win.ini".to_string())));
    blank.lose();
    lines(&log);
    blank.made(came(&page("q2", &log)));
    assert_eq!(lines(&log), ["q2 show false", "q2 load Blank"], "a blank tab that was sent to no address of the web is made again blank");
}

#[test]
fn a_page_that_went_back_to_its_blank_page_is_made_blank_whatever_the_tab_was_opened_at_and_stays_blank_through_the_next_end() {
    let log = new_log();
    let tab = Tab::new(1, Load::Url("https://opened.example/".to_string()));
    tab.made(came(&page_at("p1", &log, "about:blank")));
    tab.lose();
    // The blank page is where the tab is, and a page after that which says nothing does not take it back to the address that was left.
    for name in ["p2", "p3"] {
        lines(&log);
        tab.made(came(&page(name, &log)));
        assert_eq!(lines(&log), [format!("{name} show false"), format!("{name} load Blank")], "{name}");
        tab.lose();
    }
}

/// An address that a person typed and sent.
const TYPED: &str = "https://typed.example/page?q=1";

#[test]
fn an_address_that_was_typed_and_sent_before_it_committed_is_where_the_tab_in_front_comes_back_between_two_neighbours_and_with_its_zoom() {
    let (log, ground) = (new_log(), Rc::new(Ground::default()));
    let tabs = Tabs::new(ground.clone() as Rc<dyn System>, Rc::new(Seat), pads(3));
    // Three tabs in a row. The first and the last are at addresses that committed. The one between them is a blank page, in front and zoomed, that the person typed an address in and sent.
    tabs.open(1, "https://one.example/").expect("opened");
    tabs.open(2, "").expect("opened");
    tabs.open(3, "https://three.example/").expect("opened");
    tabs.select(2);
    tabs.ask(2, Ask::Zoom(1.5));
    let mut pages = ["p1", "p2", "p3"].map(|name| remembering(name, &log));
    for (which, page) in pages.iter().enumerate() {
        assert!(ground.answer(which, came(page)).is_some(), "{}", page.name);
    }
    assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
    for (page, at) in pages.iter().zip(["https://one.example/", "about:blank", "https://three.example/"]) {
        page.says(at);
    }
    lines(&log);
    tabs.ask(2, Ask::Go(Go::Url(format!("  {TYPED}  "))));
    assert_eq!(lines(&log), [format!("p2 navigate {TYPED}")], "the address is sent to the page in front and to no other");
    // The browser process ends before the address commits; again after the pages that were made in its place loaded what they were taken to and said nothing; and a third time once the typed address has committed.
    for (round, names) in [["a1", "b1", "c1"], ["a2", "b2", "c2"], ["a3", "b3", "c3"]].into_iter().enumerate() {
        ground.ended.set(true);
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        lines(&log);
        let base = 3 * (round + 1);
        assert_eq!(ground.tabs.borrow()[base..].to_vec(), [1, 2, 3], "round {round}: a page is asked for again for each tab, in their order");
        pages = names.map(|name| remembering(name, &log));
        for (which, page) in pages.iter().enumerate() {
            assert!(ground.answer(base + which, came(page)).is_some(), "round {round}: {}", page.name);
        }
        assert_eq!(
            lines(&log),
            [
                format!("{} show false", names[0]),
                format!("{} navigate https://one.example/", names[0]),
                format!("{} show false", names[1]),
                format!("{} navigate {TYPED}", names[1]),
                format!("{} ask Zoom(1.5)", names[1]),
                format!("{} show false", names[2]),
                format!("{} navigate https://three.example/", names[2]),
            ],
            "round {round}: the tab between the others comes back at the address that was typed and sent, and not blank, with its zoom; its neighbours come back at their own addresses"
        );
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        let placed = lines(&log);
        let shown: Vec<&String> = placed.iter().filter(|line| line.ends_with("show true")).collect();
        assert_eq!(shown, [&format!("{} show true", names[1])], "round {round}: the tab that was in front is in front, and no other page is shown: {placed:?}");
        assert!(tabs.is_front(2), "round {round}");
        if round == 1 {
            pages[1].says(TYPED);
        }
    }
    assert_eq!(ground.restarts.get(), 3, "each end made the environment again once");
}

#[test]
fn an_address_that_was_stopped_or_that_no_page_may_be_gone_to_is_not_where_a_tab_comes_back_and_what_the_page_said_is() {
    let log = new_log();
    // The address that was typed and sent was stopped before it committed: the blank page that it was typed over is where the tab comes back.
    let stopped = Tab::new(1, Load::Blank);
    let over = remembering("s1", &log);
    stopped.made(came(&over));
    over.says("about:blank");
    stopped.ask(Ask::Go(Go::Url(TYPED.to_string())));
    stopped.ask(Ask::Go(Go::Stop));
    stopped.lose();
    lines(&log);
    stopped.made(came(&remembering("s2", &log)));
    assert_eq!(lines(&log), ["s2 show false", "s2 load Blank"], "an address that was stopped is not sent again");
    // An address that no page may go to was never sent.
    let refused = Tab::new(2, Load::Blank);
    let over = remembering("r1", &log);
    refused.made(came(&over));
    over.says("about:blank");
    for none in ["file:///C:/Windows/win.ini", "javascript:alert(1)", "https://user@elsewhere.example/"] {
        refused.ask(Ask::Go(Go::Url(none.to_string())));
    }
    refused.lose();
    lines(&log);
    refused.made(came(&remembering("r2", &log)));
    assert_eq!(lines(&log), ["r2 show false", "r2 load Blank"], "an address that a page may not go to is not where the tab is");
    // The page said where it was before the address was typed, and the address did not commit: the tab comes back where the page was.
    let said = Tab::new(3, Load::Blank);
    let over = remembering("d1", &log);
    said.made(came(&over));
    over.says("https://reached.example/");
    said.ask(Ask::Go(Go::Url(TYPED.to_string())));
    said.lose();
    lines(&log);
    said.made(came(&remembering("d2", &log)));
    assert_eq!(lines(&log), ["d2 show false", "d2 navigate https://reached.example/"], "what the page said wins over the address that it was sent to after, while no navigation to it is on its way");
}

#[test]
fn an_address_typed_over_a_page_that_said_where_it_is_and_on_its_way_is_where_the_tab_in_front_comes_back_between_two_neighbours_and_with_its_zoom() {
    let (log, ground) = (new_log(), Rc::new(Ground::default()));
    let tabs = Tabs::new(ground.clone() as Rc<dyn System>, Rc::new(Seat), pads(3));
    // Three tabs in a row, each at an address that committed. The one between them is in front and zoomed, and the person typed another address over it and sent it: the system started the navigation to it, which has not committed.
    for (tab, at) in [(1, "https://one.example/"), (2, "https://two.example/"), (3, "https://three.example/")] {
        tabs.open(tab, at).expect("opened");
    }
    tabs.select(2);
    tabs.ask(2, Ask::Zoom(1.5));
    let mut pages = ["p1", "p2", "p3"].map(|name| remembering(name, &log));
    for (which, page) in pages.iter().enumerate() {
        assert!(ground.answer(which, came(page)).is_some(), "{}", page.name);
    }
    assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()));
    for (page, at) in pages.iter().zip(["https://one.example/", "https://two.example/", "https://three.example/"]) {
        page.says(at);
    }
    lines(&log);
    tabs.ask(2, Ask::Go(Go::Url(TYPED.to_string())));
    pages[1].starts(2, TYPED);
    assert_eq!(lines(&log), [format!("p2 navigate {TYPED}")], "the address is sent to the page in front and to no other");
    // The browser process ends while the address is on its way, and again after the pages that were made in its place loaded what they were taken to and said nothing.
    for (round, names) in [["a1", "b1", "c1"], ["a2", "b2", "c2"]].into_iter().enumerate() {
        ground.ended.set(true);
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        lines(&log);
        let base = 3 * (round + 1);
        assert_eq!(ground.tabs.borrow()[base..].to_vec(), [1, 2, 3], "round {round}: a page is asked for again for each tab, in their order");
        pages = names.map(|name| remembering(name, &log));
        for (which, page) in pages.iter().enumerate() {
            assert!(ground.answer(base + which, came(page)).is_some(), "round {round}: {}", page.name);
        }
        assert_eq!(
            lines(&log),
            [
                format!("{} show false", names[0]),
                format!("{} navigate https://one.example/", names[0]),
                format!("{} show false", names[1]),
                format!("{} navigate {TYPED}", names[1]),
                format!("{} ask Zoom(1.5)", names[1]),
                format!("{} show false", names[2]),
                format!("{} navigate https://three.example/", names[2]),
            ],
            "round {round}: the tab between the others comes back at the address that was on its way, and not at the one that its page said, with its zoom; its neighbours come back at their own addresses"
        );
        assert_eq!(tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string())), Ok(()), "round {round}");
        let placed = lines(&log);
        let shown: Vec<&String> = placed.iter().filter(|line| line.ends_with("show true")).collect();
        assert_eq!(shown, [&format!("{} show true", names[1])], "round {round}: the tab that was in front is in front, and no other page is shown: {placed:?}");
        assert!(tabs.is_front(2), "round {round}");
    }
    assert_eq!(ground.restarts.get(), 2, "each end made the environment again once");
}

#[test]
fn an_address_whose_navigation_ended_with_no_document_or_was_stopped_is_not_where_a_tab_comes_back_when_its_page_said_where_it_is() {
    let log = new_log();
    for (how, before, after) in [("ended with no document", "e1", "e2"), ("stopped", "s1", "s2")] {
        let tab = Tab::new(1, Load::Blank);
        let over = remembering(before, &log);
        tab.made(came(&over));
        over.says("https://reached.example/");
        tab.ask(Ask::Go(Go::Url(TYPED.to_string())));
        over.starts(2, TYPED);
        if how == "stopped" {
            tab.ask(Ask::Go(Go::Stop));
        }
        // The end of the navigation that was stopped, or that became a download, comes as `connection aborted`, with no document.
        over.ends(2);
        tab.lose();
        lines(&log);
        tab.made(came(&remembering(after, &log)));
        assert_eq!(lines(&log), [format!("{after} show false"), format!("{after} navigate https://reached.example/")], "{how}: what the page said is where the tab comes back");
    }
}
