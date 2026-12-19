//! Where a tab comes back when the browser process of the runtime ends before its page has said where it is (`Tab::lose`, `Tabs::mend`). The pages that a layout kept are made a moment before the browser process can end,
//! and a page that is made again has loaded nothing yet, so neither has said an address: the tab is where it was last opened or sent, and what a page said wins over what it was asked.

use super::*;

/// What the pages did, in order, in one log.
type Log = Rc<RefCell<Vec<String>>>;

fn new_log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn lines(log: &Log) -> Vec<String> {
    log.borrow_mut().drain(..).collect()
}

/// A page that writes what it is asked in the log, and says where it is only where the test gives it an address (a document that committed in it).
struct Page {
    name: &'static str,
    log: Log,
    at: RefCell<Option<String>>,
}

impl Page {
    fn said(&self, line: String) -> Result<(), String> {
        self.log.borrow_mut().push(format!("{} {line}", self.name));
        Ok(())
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

    fn load(&self, load: &Load) -> Result<(), String> {
        self.said(format!("load {load:?}"))
    }

    fn ask(&self, ask: &Ask) -> Result<(), String> {
        self.said(format!("ask {ask:?}"))
    }

    fn inspect(&self) -> Result<(), String> {
        self.said("inspect".to_string())
    }

    fn clear_data(&self, _done: Done) -> Result<(), String> {
        self.said("clear_data".to_string())
    }

    /// Nothing where the test gave the page no address, its blank page where it is a document that no page is taken to, and the address where it is one.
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
    Rc::new(Page { name, log: log.clone(), at: RefCell::new(None) })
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
