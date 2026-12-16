//! The banner that `cursio notify` asks for, as a window says it (`build109`, t5, `workspace::attention::banner_told`). The session server counts
//! and cuts the words (`notify_verb`, and its own tests) and tells every window that has tabs; the window that HAS the pane says it by the rules of
//! every banner of a pane (`attend`): a dot on the tab while the pane is not looked at, and the system's banner while the window is away, with the
//! tab's name over the words and a click that goes to the tab. A window that has not the pane does nothing, so of two windows only the owner shows
//! it; a banner of no pane is said by the system under the same switches whether or not the window is in front. Nothing here is drawn or started:
//! the window is only told what the server tells it, and "away" is `notify::pretend_active(Some(false))`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::notify::Kind;
use crate::session::News;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// The tab in front, and behind it the tab named `build`.
const FRONT: PaneId = 41;
const BEHIND: PaneId = 42;
/// A pane of some other window of the same server: this window has none of that number.
const ELSEWHERE: PaneId = 77;

/// What the window said to the system, in order: the pane (0 for none), the kind, the title and the words.
type Told = Rc<RefCell<Vec<(PaneId, Kind, String, String)>>>;

/// The window is said to be away (or in front) for as long as this lives.
struct Standing;

impl Standing {
    fn away(away: bool) -> Standing {
        crate::notify::pretend_active(Some(!away));
        Standing
    }
}

impl Drop for Standing {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

fn scene(cx: &mut TestAppContext, away: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Told, Standing) {
    let standing = Standing::away(away);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FRONT], "work", window, cx);
        tab_of(&mut ws, &[BEHIND], "build", window, cx);
        ws.active = 0;
        ws
    });
    let told: Told = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Notify(note) = event {
                log.borrow_mut().push((note.pane, note.kind, note.title.clone(), note.body.clone()));
            }
        })
        .detach();
    });
    (guard, handle, workspace, told, standing)
}

/// The server tells the window that a program asked for a banner (`Reply::Banner`, as the session hands it on).
fn banner(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: Option<u32>, title: Option<&str>, text: &str) {
    let news = News::Banner { pane, title: title.map(str::to_string), text: text.to_string(), noted: false };
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_news(news, window, cx))).unwrap();
    cx.run_until_parked();
}

fn marked(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].attention)
}

#[gpui_kit::test]
fn a_banner_of_a_pane_of_this_window_is_said_with_the_tabs_name_and_marks_the_tab_while_the_window_is_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx, true);
    banner(cx, handle, &workspace, Some(BEHIND), None, "tests are green");
    // Mended to the new fact: the banner begins with the project and then the tab's name (the stand-in pane's folder is its project), and the words are under them.
    let told = told.borrow();
    assert_eq!(told.len(), 1, "the system is told once: {told:?}");
    let (pane, kind, title, body) = &told[0];
    assert_eq!((*pane, *kind, body.as_str()), (BEHIND, Kind::Told, "tests are green"));
    assert_eq!(title.split(" \u{b7} ").collect::<Vec<_>>().len(), 2, "the project and then the tab: {title}");
    assert!(title.ends_with(" \u{b7} build"), "the tab ends it: {title}");
    assert!(marked(cx, &workspace, BEHIND), "the tab that asked is marked");
    assert!(!marked(cx, &workspace, FRONT), "and no other");
}

#[gpui_kit::test]
fn the_title_that_the_caller_gave_is_the_first_of_the_words_and_the_tab_is_the_title_of_the_banner(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx, true);
    banner(cx, handle, &workspace, Some(BEHIND), Some("Deploy"), "staging is up");
    // Mended to the new fact: the title is where the pane is (its project and then its tab) and the caller's title is the first of the words under it.
    let told = told.borrow();
    assert_eq!(told.len(), 1, "{told:?}");
    let (pane, kind, title, body) = &told[0];
    assert_eq!((*pane, *kind, body.as_str()), (BEHIND, Kind::Told, "Deploy \u{b7} staging is up"));
    assert!(title.ends_with(" \u{b7} build"), "{title}");
}

#[gpui_kit::test]
fn a_window_that_is_in_front_marks_the_tab_that_is_not_in_view_and_tells_the_system_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _front) = scene(cx, false);
    banner(cx, handle, &workspace, Some(BEHIND), None, "tests are green");
    assert!(told.borrow().is_empty(), "every banner is told to the system only while the window is away: {:?}", told.borrow());
    assert!(marked(cx, &workspace, BEHIND), "the dot on the tab is how a window in front says it");
}

#[gpui_kit::test]
fn a_window_that_has_not_the_pane_says_nothing_so_of_two_windows_only_the_owner_shows_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx, true);
    banner(cx, handle, &workspace, Some(ELSEWHERE), None, "tests are green");
    assert!(told.borrow().is_empty(), "no pane of this window is that one: {:?}", told.borrow());
    assert!(!marked(cx, &workspace, FRONT) && !marked(cx, &workspace, BEHIND), "and no tab is marked");
}

#[gpui_kit::test]
fn a_banner_of_no_pane_is_said_by_the_system_whether_or_not_the_window_is_in_front(cx: &mut TestAppContext) {
    for away in [true, false] {
        let (_guard, handle, workspace, told, _standing) = scene(cx, away);
        banner(cx, handle, &workspace, None, Some("Backup"), "the copy is done");
        banner(cx, handle, &workspace, None, None, "and the check");
        assert_eq!(
            *told.borrow(),
            [(0, Kind::Told, "Backup".to_string(), "the copy is done".to_string()), (0, Kind::Told, "Cursio".to_string(), "and the check".to_string())],
            "no tab owns it, so nothing in the window would show it: away is {away}"
        );
        assert!(!marked(cx, &workspace, FRONT) && !marked(cx, &workspace, BEHIND));
    }
}

#[gpui_kit::test]
fn the_switches_of_the_person_hold(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx, true);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.notifications.programs = false));
    banner(cx, handle, &workspace, Some(BEHIND), None, "one");
    banner(cx, handle, &workspace, None, None, "two");
    assert!(told.borrow().is_empty(), "the switch for what programs say is off: {:?}", told.borrow());
    assert!(marked(cx, &workspace, BEHIND), "the dot on the tab is not a banner and stays");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.notifications.programs = true));
    banner(cx, handle, &workspace, Some(BEHIND), None, "three");
    assert_eq!(told.borrow().len(), 1, "with the switch on again the banner is said");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.notifications.enabled = false));
    banner(cx, handle, &workspace, Some(BEHIND), None, "four");
    banner(cx, handle, &workspace, None, None, "five");
    assert_eq!(told.borrow().len(), 1, "with banners off altogether none is said");
}

#[gpui_kit::test]
fn the_words_that_came_are_said_as_they_are_and_never_read_as_markup(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, told, _away) = scene(cx, true);
    let words = "**bold** <b>x</b> [link](http://a.b) `code` # head \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} \u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    banner(cx, handle, &workspace, Some(BEHIND), None, words);
    assert_eq!(told.borrow().iter().map(|(_, _, _, body)| body.as_str()).collect::<Vec<_>>(), [words], "the window adds nothing and takes nothing out");
}
