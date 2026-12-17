//! The scene of the tests of the life of a tab (`tab_life_tests.rs`, `tab_switch_tests.rs`): a window of the test platform whose pages are a host that keeps what it was asked and a view for each
//! tab that is open. A view is held while its tab is open and let go of when the tab is closed, so that what is still alive can be counted from outside, as the system's web views are: a page that
//! lived on after its tab would be a page that nobody can see and nobody can close. Nothing starts a web view; every word that a page says of itself is said by the test, as the system says it.
use super::*;
use crate::browser::native::model::{Change, TabId};
use crate::browser::native::{Go, Host};
use crate::config::BrowserView;
use crate::palette::Command;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, Pixels, TestAppContext};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Weak;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Rc<Record>);

/// The shell that stands in the window behind the Browser.
const SHELL: PaneId = 7800;

/// What a tab's page is in the system: a view that holds the page.
pub(super) struct View;

/// One thing that the host was asked.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Call {
    Open(TabId, String),
    Select(TabId),
    Close(TabId),
    Go(TabId, Go),
    Find(TabId, String),
    Script(TabId, String),
    /// A record of the page's requests was put in (the script) or taken off (none).
    Record(TabId, Option<String>),
}

impl Call {
    /// The tab that the call was about.
    fn tab(&self) -> TabId {
        match self {
            Call::Open(tab, _) | Call::Select(tab) | Call::Close(tab) | Call::Go(tab, _) | Call::Find(tab, _) | Call::Script(tab, _) | Call::Record(tab, _) => *tab,
        }
    }
}

/// What the host was asked and what it holds.
#[derive(Default)]
pub(super) struct Record {
    /// Everything it was asked, in the order that it was asked.
    pub(super) calls: RefCell<Vec<Call>>,
    /// The views of the tabs that are open.
    views: RefCell<BTreeMap<TabId, Rc<View>>>,
    /// Every view that was made, weakly: one that is alive is one that the host still holds.
    made: RefCell<Vec<(TabId, Weak<View>)>>,
    /// The tab that the host shows: the one that was selected last, and none once that tab was closed.
    pub(super) shown: Cell<Option<TabId>>,
    /// The next `open` is refused, as the system refuses a page that it cannot make.
    pub(super) refuse: Cell<bool>,
    /// The host ended: nothing of the window holds it any more.
    ended: Cell<bool>,
    /// What the host can see of the requests of a page (`Host::sees`): nothing, until a test says.
    pub(super) sees: Cell<crate::browser::native::capture::Sees>,
    /// The next script for a record is refused, as a view that cannot take one refuses it.
    pub(super) refuse_record: Cell<bool>,
}

impl Record {
    /// Whether the host ended, and with it every view that it held.
    pub(super) fn ended(&self) -> bool {
        self.ended.get()
    }

    /// The tabs whose view is alive, in the order that they were opened.
    pub(super) fn alive(&self) -> Vec<TabId> {
        self.made.borrow().iter().filter(|(_, view)| view.strong_count() > 0).map(|(tab, _)| *tab).collect()
    }

    /// The tabs that a view was made for, in the order that they were opened.
    pub(super) fn opened(&self) -> Vec<TabId> {
        self.made.borrow().iter().map(|(tab, _)| *tab).collect()
    }

    /// How many calls there were so far: a test says what came after this point.
    pub(super) fn mark(&self) -> usize {
        self.calls.borrow().len()
    }

    /// The calls that came after `mark`.
    pub(super) fn since(&self, mark: usize) -> Vec<Call> {
        self.calls.borrow()[mark..].to_vec()
    }

    /// What the host was asked of one tab, in order.
    pub(super) fn of(&self, tab: TabId) -> Vec<Call> {
        self.calls.borrow().iter().filter(|call| call.tab() == tab).cloned().collect()
    }

    /// What one tab's page was told to run, in order.
    pub(super) fn scripts_of(&self, tab: TabId) -> Vec<String> {
        self.of(tab).into_iter().filter_map(|call| if let Call::Script(_, source) = call { Some(source) } else { None }).collect()
    }

    /// What one tab's page was asked of a record of its requests, in order: a script is a record put in, none is one taken off.
    pub(super) fn records_of(&self, tab: TabId) -> Vec<Option<String>> {
        self.of(tab).into_iter().filter_map(|call| if let Call::Record(_, script) = call { Some(script) } else { None }).collect()
    }

    /// What one tab's page was asked to look for, in order: an empty text is the end of a search.
    pub(super) fn finds_of(&self, tab: TabId) -> Vec<String> {
        self.of(tab).into_iter().filter_map(|call| if let Call::Find(_, text) = call { Some(text) } else { None }).collect()
    }
}

pub(super) struct Lifeline(pub(super) Rc<Record>);

impl Host for Lifeline {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, tab: TabId, url: &str) -> Result<(), String> {
        self.0.calls.borrow_mut().push(Call::Open(tab, url.to_string()));
        if self.0.refuse.replace(false) {
            return Err("the system could not make a page".to_string());
        }
        let view = Rc::new(View);
        self.0.made.borrow_mut().push((tab, Rc::downgrade(&view)));
        self.0.views.borrow_mut().insert(tab, view);
        Ok(())
    }
    fn select(&self, tab: TabId) {
        self.0.calls.borrow_mut().push(Call::Select(tab));
        self.0.shown.set(Some(tab));
    }
    fn close(&self, tab: TabId) {
        self.0.calls.borrow_mut().push(Call::Close(tab));
        self.0.views.borrow_mut().remove(&tab);
        if self.0.shown.get() == Some(tab) {
            self.0.shown.set(None);
        }
    }
    fn go(&self, tab: TabId, to: Go) {
        self.0.calls.borrow_mut().push(Call::Go(tab, to));
    }
    fn zoom(&self, _tab: TabId, _zoom: f64) {}
    fn find(&self, tab: TabId, text: &str, _backwards: bool) {
        self.0.calls.borrow_mut().push(Call::Find(tab, text.to_string()));
    }
    fn script(&self, tab: TabId, source: &str) {
        self.0.calls.borrow_mut().push(Call::Script(tab, source.to_string()));
    }
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, _on: bool) {}
    fn has_focus(&self) -> bool {
        false
    }
    fn clear_data(&self) {}
    fn sees(&self) -> crate::browser::native::capture::Sees {
        self.0.sees.get()
    }
    fn record(&self, tab: TabId, script: Option<&str>) -> bool {
        self.0.calls.borrow_mut().push(Call::Record(tab, script.map(str::to_string)));
        script.is_none() || !self.0.refuse_record.replace(false)
    }
}

impl Drop for Lifeline {
    /// The system takes its views away as the host ends.
    fn drop(&mut self) {
        self.0.views.borrow_mut().clear();
        self.0.ended.set(true);
    }
}

/// A window with a Browser tab in front (and a shell behind it), the file asking for native pages, the host above as the pages, and the first tab's page at an address of its own.
pub(super) fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.browser_view = Some(BrowserView::Native);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    // The browser is being reached, as in the first moments of a window that wants it: nothing looks for the person's browser or starts one.
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_pages_restored(None)));
    let host = Rc::new(Record::default());
    handle
        .update(cx, |_, window, cx| {
            ws.update(cx, |ws, cx| {
                ws.native_stand_in(Rc::new(Lifeline(host.clone())), window, cx);
                ws.browser_edit_address(window, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    (guard, handle, ws, host)
}

/// The tab of the person's pages that is in front.
pub(super) fn front(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> TabId {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().expect("the person's pages are made").current)
}

/// The tabs of the person's pages, in the order of the strip.
pub(super) fn tab_ids(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<TabId> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.tabs.iter().map(|tab| tab.id).collect()).unwrap_or_default())
}

/// What a tab's page is, as the window keeps it.
pub(super) fn page_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId) -> PageState {
    cx.update(|cx| {
        let native = ws.read(cx).browser.native.as_ref().expect("the person's pages are made");
        native.tabs.iter().find(|entry| entry.id == tab).map(|entry| entry.page.clone()).unwrap_or_else(|| panic!("tab {tab} is not open"))
    })
}

/// What the pane says of the page in front (`Browser::at`): its address, its title and whether it loads.
pub(super) fn at(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> (String, String, bool) {
    cx.update(|cx| {
        let at = &ws.read(cx).browser.at;
        (at.url.clone(), at.title.clone(), at.loading)
    })
}

/// The addresses in the history of the pages, newest first.
pub(super) fn visits(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| native.visited.list("", 100).into_iter().map(|visit| visit.url.clone()).collect()).unwrap_or_default())
}

/// A tab's page says something of itself, as the system's web view tells it.
pub(super) fn say(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, change: Change) {
    cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
}

/// A search in a tab's page ended, as the system's web view tells it.
pub(super) fn found(cx: &mut TestAppContext, ws: &Entity<Workspace>, tab: TabId, found: bool) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.native_found_said(tab, found)));
}

/// A new tab at `url` (blank for none) is opened, as a plus or a page that asked for a window does it: the number of the tab that is in front afterwards.
pub(super) fn open_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, url: Option<&str>) -> TabId {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_tab(url.map(str::to_string), window, cx))).expect("the window is open");
    cx.run_until_parked();
    front(cx, ws)
}

/// The tab's chip is pressed.
pub(super) fn select_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, tab: TabId) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_select_tab(tab, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The tab's cross is pressed.
pub(super) fn close_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, tab: TabId) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_close_tab(tab, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The window and the host agree on the pages: the same tabs, each once, the one in front among them, and the page that the host shows is that one.
pub(super) fn agree(cx: &mut TestAppContext, ws: &Entity<Workspace>, host: &Record, what: &str) {
    let ids = tab_ids(cx, ws);
    let current = front(cx, ws);
    let mut once = ids.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), ids.len(), "{what}: a tab is in the window once: {ids:?}");
    assert!(ids.contains(&current), "{what}: the tab in front ({current}) is one of the open tabs {ids:?}");
    let mut alive = host.alive();
    alive.sort_unstable();
    assert_eq!(alive, once, "{what}: the host holds a view for each open tab and for no other");
    assert_eq!(host.shown.get(), Some(current), "{what}: the page that the host shows is the tab in front");
}
