//! The order of the projects in the list of the vertical tabs (`project_order`): the list is one heading for each project, and the order they stand in is by hand (the order of their first tab, which a
//! drag of a heading changes: it always was) unless the file says `recent` (the project that was worked in last first) or `created` (the newest folder first). The order is what the list draws and what
//! the keys walk; it moves no tab and closes none. The windows are GPUI's test platform and nothing is saved anywhere; the panes are stand-ins, each in the folder of its project
//! (`strip_scope_tests::open_knowing` makes them).

use super::strip_scope_tests::{Places, Scene, open_knowing, settle, with};
use super::*;
use crate::config::{Config, TabsLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseMoveEvent, PlatformInput, TestAppContext};

/// Three projects that each have tabs, as `list_project_chip_tests::three` has them: `alpha` has the places 0 and 2, `beta` 1 and 4, `elsewhere` 3.
fn three(cx: &mut TestAppContext, places: &Places) -> Scene {
    open_knowing(cx, 1000.0, TabsLayout::Vertical, places, &[places.alpha.clone(), places.beta.clone(), places.elsewhere.clone()])
}

/// The window's config as the file `words` says it, with the layout and the folders of the scene kept, which are the test's (the scan of the window would read the folders of the machine otherwise).
fn ordered(ws: &mut Workspace, words: &str) {
    let mut config = Config::parse(words).unwrap_or_else(|error| panic!("{words:?} is a file: {error}"));
    config.tabs = ws.config.tabs;
    config.project_roots = ws.config.project_roots.clone();
    ws.config = config;
}

/// The places of the tabs as the list lists them, top to bottom, which is how the keys count them.
fn listed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Vec<usize> {
    cx.update_window(handle, |_, window, cx| view.read(cx).listed_tabs(window, cx)).expect("the window is open").expect("the list shows the tabs")
}

/// The projects stand by hand, the order of their first tab, where the file says nothing or says `hand`; with `recent` the project that was worked in last is the first, each with its own tabs as they stand.
#[gpui_kit::test]
fn the_projects_stand_by_hand_and_a_file_that_says_recent_puts_the_project_worked_in_last_first(cx: &mut TestAppContext) {
    let places = Places::new("order-recent");
    let (_guard, handle, view) = three(cx, &places);
    assert_eq!(listed(cx, handle, &view), [0, 2, 1, 4, 3], "a file that says nothing: the projects stand in the order of their first tab");

    // The person was last in `elsewhere`, in `beta` before it and in `alpha` the longest ago (`projects::Recents`). The tab in front is the one of `elsewhere`, so that what the window notes of the
    // folder in front (it is the latest of all) leaves the list of the latest as it is.
    with(cx, handle, &view, |ws, _, cx| {
        ws.projects.recents = projects::Recents::new(&[places.elsewhere.clone(), places.beta.clone(), places.alpha.clone()]);
        ws.active = 3;
        ordered(ws, "project_order = \"hand\"");
        cx.notify();
    });
    settle(cx);
    assert_eq!(listed(cx, handle, &view), [0, 2, 1, 4, 3], "`hand` is the order of the tabs, whatever was worked in lately");

    with(cx, handle, &view, |ws, _, cx| {
        ordered(ws, "project_order = \"recent\"");
        cx.notify();
    });
    settle(cx);
    assert_eq!(listed(cx, handle, &view), [3, 1, 4, 0, 2], "`recent`: `elsewhere`, then `beta`, then `alpha`, and the tabs of a project as they stand");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 5, "no tab was moved or closed");
}

/// Two frames are drawn: the rows of the list are where the window has them, as the pointer will find them.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer is at (`x`, `y`) of the window with no button down, and two frames are drawn: the first tells the window of the news, the second is the one that has it.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let _ = window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The order that `created` asks for is by the time that each project's folder was made, the newest first, and a project whose time is not known comes after those that are. The times are said by the test (the memo that the
/// window keeps of what it asked the folders), so that no disk and no clock is in it.
#[gpui_kit::test]
fn the_projects_stand_by_the_time_their_folders_were_made_where_the_file_says_created_and_one_that_is_not_known_comes_after(cx: &mut TestAppContext) {
    let places = Places::new("order-created");
    let (_guard, handle, view) = three(cx, &places);
    let day = |n: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(n * 86_400);
    // `beta` is the newest folder, `alpha` an older one, and the system does not say when `elsewhere` was made.
    with(cx, handle, &view, |ws, _, cx| {
        ws.projects.created = [(places.alpha.clone(), Some(day(10))), (places.beta.clone(), Some(day(20))), (places.elsewhere.clone(), None)].into_iter().collect();
        ordered(ws, "project_order = \"created\"");
        cx.notify();
    });
    settle(cx);
    assert_eq!(listed(cx, handle, &view), [1, 4, 0, 2, 3], "`created`: `beta`, made last, then `alpha`, and `elsewhere`, whose time is not known, after them");
    // A project made later than the others goes first: it is the order of the times, and not of the names or of the tabs.
    with(cx, handle, &view, |ws, _, cx| {
        ws.projects.created.insert(places.alpha.clone(), Some(day(30)));
        cx.notify();
    });
    settle(cx);
    assert_eq!(listed(cx, handle, &view), [0, 2, 1, 4, 3], "`alpha` is the newest now");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 5, "no tab was moved or closed");
}

/// A folder the window has no time of is asked once, out of the way of the window, and only where the file says `created`: no other order looks at the disk. What was asked is kept, and a folder is not asked again.
#[gpui_kit::test]
fn the_folders_are_asked_for_their_times_once_and_only_where_the_file_says_created(cx: &mut TestAppContext) {
    let places = Places::new("order-times");
    let (_guard, handle, view) = three(cx, &places);
    let kept = |cx: &mut TestAppContext| -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = cx.update(|cx| view.read(cx).projects.created.keys().cloned().collect());
        roots.sort();
        roots
    };
    for words in ["", "project_order = \"hand\"", "project_order = \"recent\""] {
        with(cx, handle, &view, |ws, _, cx| {
            ordered(ws, words);
            ws.follow_projects(cx);
        });
        settle(cx);
        assert!(kept(cx).is_empty(), "`{words}` asks no folder for its time");
    }
    with(cx, handle, &view, |ws, _, cx| {
        ordered(ws, "project_order = \"created\"");
        ws.follow_projects(cx);
    });
    settle(cx);
    let mut asked = vec![places.alpha.clone(), places.beta.clone(), places.elsewhere.clone()];
    asked.sort();
    assert_eq!(kept(cx), asked, "each folder that a pane is a project of is asked, once");
    assert!(cx.update(|cx| view.read(cx).projects.times.is_none()), "and nothing is left being asked");
    // What was kept is not asked for again: a time that is said stays the time.
    let said = std::time::UNIX_EPOCH + std::time::Duration::from_secs(86_400);
    with(cx, handle, &view, |ws, _, cx| {
        ws.projects.created.insert(places.alpha.clone(), Some(said));
        ws.follow_projects(cx);
    });
    settle(cx);
    assert_eq!(cx.update(|cx| view.read(cx).projects.created[&places.alpha]), Some(said), "a folder that was asked is not asked again");
}

/// The menu of the projects chip lists the projects as the list stands them.
#[gpui_kit::test]
fn the_menu_of_the_projects_chip_lists_the_projects_in_the_order_of_the_list(cx: &mut TestAppContext) {
    let places = Places::new("order-menu");
    let (_guard, handle, view) = three(cx, &places);
    let menu = |cx: &mut TestAppContext| -> Vec<String> { cx.update(|cx| view.read(cx).scope_facts(cx).listed.iter().map(|project| project.name.clone()).collect()) };
    assert_eq!(menu(cx), ["alpha", "beta", "elsewhere"], "by hand: the order of the tabs");
    with(cx, handle, &view, |ws, _, cx| {
        ws.projects.recents = projects::Recents::new(&[places.elsewhere.clone(), places.beta.clone(), places.alpha.clone()]);
        ws.active = 3;
        ordered(ws, "project_order = \"recent\"");
        cx.notify();
    });
    settle(cx);
    assert_eq!(menu(cx), ["elsewhere", "beta", "alpha"], "`recent`: the menu has the projects as the list has them");
    assert_eq!(listed(cx, handle, &view), [3, 1, 4, 0, 2], "and the list is the one that it was");
}

/// The pointer on the list holds the order that the list had when it came, as it holds the rows (`hold_still`): a project that was worked in meanwhile does not move under the pointer, and the list settles in the first frame
/// after the pointer left.
#[gpui_kit::test]
fn the_projects_keep_their_places_while_the_pointer_is_on_the_list_and_settle_when_it_leaves(cx: &mut TestAppContext) {
    let places = Places::new("order-hold");
    let (_guard, handle, view) = three(cx, &places);
    // The person worked in `alpha` last, in `beta` before that, and in `elsewhere` the longest ago; the tab in front is one of `alpha`.
    with(cx, handle, &view, |ws, _, cx| {
        ws.projects.recents = projects::Recents::new(&[places.alpha.clone(), places.beta.clone(), places.elsewhere.clone()]);
        ws.active = 0;
        ordered(ws, "project_order = \"recent\"");
        cx.notify();
    });
    settle(cx);
    frames(cx, handle);
    assert_eq!(listed(cx, handle, &view), [0, 2, 1, 4, 3], "alpha, beta, elsewhere");

    // The pointer comes onto the row of the tab of `elsewhere`: nothing moves because it came.
    let at = crate::probe::centre("side-tab-3").expect("the row is drawn");
    point_at(cx, handle, at);
    assert_eq!(listed(cx, handle, &view), [0, 2, 1, 4, 3], "coming onto the list moves nothing");
    // The person is in `elsewhere` now (a click on its tab would have made it the latest). Under the pointer the projects stay where they stood.
    with(cx, handle, &view, |ws, _, cx| {
        ws.projects.recents = projects::Recents::new(&[places.elsewhere.clone(), places.alpha.clone(), places.beta.clone()]);
        ws.active = 3;
        cx.notify();
    });
    settle(cx);
    assert_eq!(listed(cx, handle, &view), [0, 2, 1, 4, 3], "the list keeps its order while the pointer is on it");
    // The pointer leaves for the panes: the first frame after it puts the projects in the order that they have now.
    point_at(cx, handle, (900.0, 600.0));
    assert_eq!(listed(cx, handle, &view), [3, 0, 2, 1, 4], "the list settles when the pointer leaves");
    assert_eq!(cx.update(|cx| view.read(cx).tabs.len()), 5, "no tab was moved or closed");
}
