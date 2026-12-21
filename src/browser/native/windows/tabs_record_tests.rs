//! What the tabs do with the record that a person asked for (`Tabs::record`, `Tab::record`, `Tab::lose`, `Tabs::mend`): it is put in the page of the tab that is asked and in no other; it is not kept for a page that is not
//! made (the person asked about the page that is there, and a page that comes later is not it); and where the browser process ends, the page that had it is made again WITHOUT it and the window is told once, for the tab that
//! had it and for no other, that it went (`Event::RecordLost`).

use super::*;

/// What the pages did, in order, in one log.
type Log = Rc<RefCell<Vec<String>>>;

fn new_log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn lines(log: &Log) -> Vec<String> {
    log.borrow_mut().drain(..).collect()
}

/// A page that writes what it is asked in the log (but for the calls that are no business of these tests), and keeps whether a record is put in it, as the system's page does (`Web::record`).
struct Page {
    name: &'static str,
    log: Log,
    recording: Cell<bool>,
    /// Set to have the record refused, as a web view that is closing refuses it.
    refuses: Cell<bool>,
}

impl Page {
    fn said(&self, line: String) -> Result<(), String> {
        self.log.borrow_mut().push(format!("{} {line}", self.name));
        Ok(())
    }
}

impl Made for Page {
    fn fit(&self, _left: i32, _top: i32, _width: i32, _height: i32, _scale: f64) -> Result<(), String> {
        Ok(())
    }

    fn moved(&self) -> Result<(), String> {
        Ok(())
    }

    fn show(&self, shown: bool) -> Result<(), String> {
        self.said(format!("show {shown}"))
    }

    fn root(&self, _visual: &IUnknown) -> Result<(), String> {
        Ok(())
    }

    fn focus(&self) -> Result<(), String> {
        Ok(())
    }

    fn load(&self, load: &Load) -> Result<(), String> {
        self.said(format!("load {load:?}"))
    }

    fn ask(&self, ask: &Ask) -> Result<(), String> {
        self.said(format!("ask {ask:?}"))
    }

    fn inspect(&self) -> Result<(), String> {
        Ok(())
    }

    fn clear_data(&self, _done: Done) -> Result<(), String> {
        Ok(())
    }

    fn address(&self) -> Whereabouts {
        Whereabouts::Unsaid
    }

    fn close(&self) {
        let _ = self.said("close".to_string());
    }

    fn record(&self, script: Option<&str>) -> Result<(), String> {
        if self.refuses.get() {
            return Err("the web view refused the record".to_string());
        }
        self.recording.set(script.is_some());
        self.said(format!("record {script:?}"))
    }

    fn recording(&self) -> bool {
        self.recording.get()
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
    Rc::new(Page { name, log: log.clone(), recording: Cell::new(false), refuses: Cell::new(false) })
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

/// The pages are placed, as the window does in every frame that draws the card (which is where the pages of a browser process that ended are made again).
fn placed(tabs: &Tabs) -> Result<(), String> {
    tabs.place(1.0, standard(), &mut || Err("no surface is needed".to_string()))
}

/// Tabs 1, 2 and 3 at their addresses, each with the page that the system gave it, placed once, and the log emptied: what the person has open when the record is asked for.
fn three_pages() -> (Log, Rc<Ground>, Tabs, [Rc<Page>; 3]) {
    let (log, ground) = (new_log(), Rc::new(Ground::default()));
    let tabs = Tabs::new(ground.clone() as Rc<dyn System>, Rc::new(Seat), pads(3));
    let pages = ["p1", "p2", "p3"].map(|name| page(name, &log));
    for (tab, at) in [(1, "https://one.example/"), (2, "https://two.example/"), (3, "https://three.example/")] {
        tabs.open(tab, at).expect("opened");
    }
    for (which, page) in pages.iter().enumerate() {
        assert!(ground.answer(which, came(page)).is_some(), "{}", page.name);
    }
    assert_eq!(placed(&tabs), Ok(()));
    lines(&log);
    (log, ground, tabs, pages)
}

#[test]
fn a_record_is_put_in_the_page_of_the_tab_that_is_asked_and_in_no_other_and_taken_out_of_it_again() {
    let (log, _ground, tabs, [one, two, three]) = three_pages();
    assert!(tabs.record(2, Some("SCRIPT")), "the page of the tab that is asked takes it");
    assert_eq!(lines(&log), ["p2 record Some(\"SCRIPT\")"], "and no other page is asked");
    assert!(two.recording.get() && !one.recording.get() && !three.recording.get());
    // The record of another tab is its own: the first page has one, and the second's is not touched by it.
    assert!(tabs.record(1, Some("SCRIPT")));
    assert_eq!(lines(&log), ["p1 record Some(\"SCRIPT\")"]);
    assert!(two.recording.get() && one.recording.get(), "each page has its own");
    assert!(tabs.record(2, None), "it is taken out of the page that has it");
    assert_eq!(lines(&log), ["p2 record None"]);
    assert!(!two.recording.get() && one.recording.get(), "and out of that page only");
}

#[test]
fn a_record_is_not_put_in_a_page_that_is_not_made_and_none_waits_for_the_page_that_comes() {
    let (log, ground) = (new_log(), Rc::new(Ground::default()));
    let tabs = Tabs::new(ground.clone() as Rc<dyn System>, Rc::new(Seat), pads(3));
    for (tab, at) in [(1, "https://one.example/"), (2, "https://two.example/"), (3, "https://three.example/")] {
        tabs.open(tab, at).expect("opened");
    }
    assert!(!tabs.record(1, Some("SCRIPT")), "a page that is being made is not asked, and nothing is kept for it");
    assert!(!tabs.record(9, Some("SCRIPT")), "a tab that is not open has no page");
    assert!(ground.answer(1, Err("no page".to_string())).is_some(), "a page that was not made is the end of the web view");
    assert!(!tabs.record(2, Some("SCRIPT")), "and a tab that has none is not asked");
    tabs.close(3);
    assert!(!tabs.record(3, Some("SCRIPT")), "nor is a tab that was let go of");
    // The page that comes for the tab that was asked about while it was being made is given what the tab was opened with, and nothing of the record.
    let first = page("p1", &log);
    assert!(ground.answer(0, came(&first)).is_some());
    assert_eq!(lines(&log), ["p1 show false", "p1 load Url(\"https://one.example/\")"], "a record that was asked for a page that was not there is no ask of the page that comes");
    assert!(!first.recording.get());
    assert!(tabs.record(1, Some("SCRIPT")), "the page that is there now is asked, when the person asks again");
    assert_eq!(lines(&log), ["p1 record Some(\"SCRIPT\")"]);
}

#[test]
fn a_page_that_refuses_the_record_is_told_as_no_and_keeps_none() {
    let (log, _ground, tabs, [one, ..]) = three_pages();
    one.refuses.set(true);
    assert!(!tabs.record(1, Some("SCRIPT")), "a refusal is no record");
    assert!(!tabs.record(1, None), "and neither is the refusal of the end told as done");
    assert!(!one.recording.get());
    assert!(lines(&log).is_empty(), "the refusing page did nothing: {:?}", lines(&log));
    one.refuses.set(false);
    assert!(tabs.record(1, Some("SCRIPT")));
    assert!(one.recording.get());
}

#[test]
fn a_record_goes_with_the_page_that_the_browser_process_took_and_the_page_that_is_made_again_has_none_and_the_window_is_told_once() {
    let (log, ground, tabs, [_, two, three]) = three_pages();
    assert!(tabs.record(2, Some("SCRIPT")));
    // A record that the person ended (the third tab's) is gone already: nothing is told of it.
    assert!(tabs.record(3, Some("SCRIPT")));
    assert!(tabs.record(3, None));
    assert!(two.recording.get() && !three.recording.get());
    lines(&log);
    assert!(tabs.news().is_empty(), "nothing is told while nothing ended");
    ground.ended.set(true);
    assert_eq!(placed(&tabs), Ok(()));
    assert_eq!(tabs.news(), [Event::RecordLost { tab: 2 }], "the window is told of the one record that was in a page, and of no other");
    assert!(tabs.news().is_empty(), "and it is told once");
    // The pages are made again, at the addresses that they were at, and none of them is given a record.
    lines(&log);
    assert_eq!(ground.tabs.borrow()[3..].to_vec(), [1, 2, 3], "a page is asked for again for each tab");
    let again = ["n1", "n2", "n3"].map(|name| page(name, &log));
    for (which, page) in again.iter().enumerate() {
        assert!(ground.answer(3 + which, came(page)).is_some(), "{}", page.name);
    }
    let made = lines(&log);
    assert!(made.iter().all(|line| !line.contains("record")), "the page that is made again is not given the record: {made:?}");
    assert!(made.contains(&"n2 load Url(\"https://two.example/\")".to_string()), "it is where the tab was: {made:?}");
    assert!(again.iter().all(|page| !page.recording.get()));
    // The window ends the record of the tab as it does for a page that was left, which asks the new page to take out what it does not have: that is no harm.
    assert!(tabs.record(2, None));
    assert_eq!(lines(&log), ["n2 record None"]);
    // Another end, with no record in any page, tells nothing.
    ground.ended.set(true);
    assert_eq!(placed(&tabs), Ok(()));
    assert!(tabs.news().is_empty(), "the pages that were made again had no record to lose");
}

#[test]
fn a_record_that_is_asked_for_again_while_the_page_is_made_again_is_refused_and_is_put_once_in_the_page_that_comes_and_its_end_is_told_once_more() {
    let (log, ground, tabs, _pages) = three_pages();
    assert!(tabs.record(2, Some("SCRIPT")));
    ground.ended.set(true);
    assert_eq!(placed(&tabs), Ok(()));
    assert_eq!(tabs.news(), [Event::RecordLost { tab: 2 }]);
    lines(&log);
    // The window asks again while the pages are being made: no page is there, so no page is asked and nothing is kept for the one that comes.
    assert!(!tabs.record(2, Some("SCRIPT")), "a page that is being made again is no page to record in");
    assert!(lines(&log).is_empty(), "and no page was asked");
    let again = ["n1", "n2", "n3"].map(|name| page(name, &log));
    for (which, page) in again.iter().enumerate() {
        assert!(ground.answer(3 + which, came(page)).is_some(), "{}", page.name);
    }
    let made = lines(&log);
    assert!(made.iter().all(|line| !line.contains("record")), "the refusal left nothing for the pages that came: {made:?}");
    assert!(again.iter().all(|page| !page.recording.get()));
    assert!(tabs.news().is_empty(), "and the window is told of no loss that did not happen");
    // Asked once more, with the page there, it is put in that page once and in no other.
    assert!(tabs.record(2, Some("SCRIPT")));
    assert_eq!(lines(&log), ["n2 record Some(\"SCRIPT\")"]);
    assert!(again[1].recording.get() && !again[0].recording.get() && !again[2].recording.get());
    // The browser process ends again: the record that was put in is the one that is lost, and the window is told of it once more.
    ground.ended.set(true);
    assert_eq!(placed(&tabs), Ok(()));
    assert_eq!(tabs.news(), [Event::RecordLost { tab: 2 }]);
    assert!(tabs.news().is_empty());
}

#[test]
fn a_tab_that_waits_for_its_page_when_the_browser_process_ends_and_a_tab_that_was_let_go_of_have_no_record_to_lose() {
    let (log, ground) = (new_log(), Rc::new(Ground::default()));
    let tabs = Tabs::new(ground.clone() as Rc<dyn System>, Rc::new(Seat), pads(2));
    tabs.open(1, "https://one.example/").expect("opened");
    tabs.open(2, "https://two.example/").expect("opened");
    let second = page("p2", &log);
    assert!(ground.answer(1, came(&second)).is_some());
    assert!(tabs.record(2, Some("SCRIPT")));
    tabs.close(2);
    ground.ended.set(true);
    assert_eq!(placed(&tabs), Ok(()));
    assert!(tabs.news().is_empty(), "the first tab never had a page, and the second let go of its page with its record");
}
