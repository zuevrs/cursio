//! The project's chip of the bar is drawn where there is a project to name (`build130_tab_list_one_list`, group 7, his A556 «projects хз зачем в шапке»): a pane
//! in no project used to make it the word `Projects`, which names nothing and sat in every window's head. Now the chip is there for a pane that is in a
//! project, with its name and its branch, and a pane that is in none has no chip. The doors to the projects stay: the search (⌘O) and `Go to project`
//! of the palette, the View menu's `Go to a Project…`, and a line `Projects` of the bar's one menu, which every button that is not drawn has.
//! The windows are GPUI's test platform and nothing is saved anywhere.
//! Mended by `build297_sessions_in_the_list` (his A857, rule 8): with the tabs in the list the heading of each project is the way to it, so the bar has no chip at all, and no line
//! of the one menu for it; the strip kept the chip as it was. Mended again by `build311_horizontal_project_chip` (his A912a, rule 8): the strip's one chip is the scope's (`strip_scope.rs`),
//! so a bar that has the strip has no second chip for the project of the pane in front; the old chip stays in the bar whose list is away (here: a list that hides itself).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::spots;
use super::*;
use crate::config::TabsLayout;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use crate::testkit::steps::{settle_clock as settle};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window 1000 points wide with two tabs, the tabs in the list or in the strip as `layout` says. The panes are in no project.
fn open(cx: &mut TestAppContext, layout: TabsLayout) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                for n in 0..2 {
                    tab_of(&mut ws, &[100 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    settle(cx);
    (guard, handle, view)
}

/// The boxes of the bar with the pane in front in this project, or in none. The window reads the folder of each pane in the background and the
/// folder of a stand-in pane is no project, so whenever the executor has run the pane is put back out of it: the project is given AFTER
/// the executor has run, and the frames are drawn with nothing run between (the way `project_colour_tests::in_its_project` does).
fn boxes_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, root: Option<&str>) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    put_in_project(cx, workspace, root);
    spots(cx, handle, "")
}

/// The pane in front is in this project, on the branch `main`, or in none.
fn put_in_project(cx: &mut TestAppContext, workspace: &Entity<Workspace>, root: Option<&str>) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let front = ws.tabs[ws.active].focused;
            ws.panes.get_mut(&front).expect("the pane in front").project = root.map(|root| projects::Found::new(PathBuf::from(root), Some("main".to_string())));
            cx.notify();
        })
    });
}

/// Whether the bar's one menu has a line for the button of this name: a button that is not drawn has its line there.
fn menu_has_a_line_for(cx: &mut TestAppContext, workspace: &Entity<Workspace>, button: &'static str) -> bool {
    cx.update(|cx| workspace.read(cx).bar_away.borrow().contains(&button))
}

/// The line of `describe` that says what the chip is, which a script reads: `none` where no chip is drawn.
fn chip_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).describe(cx).lines().find(|line| line.starts_with("bar: projects chip:")).unwrap_or("").to_string())
}

/// What the bar does with the old chip as the pane in front goes into a project and out of it again, in a window whose list hides itself (the bar is drawn, without a strip).
fn the_chip_follows_the_project(cx: &mut TestAppContext) {
    let layout = TabsLayout::Vertical;
    // Mended to the new fact (his A1156a and A1163a, rule 8): a list that hides is one row now at BOTH edges of a Mac's window and has no bar, so the bar that this reads is the one a hiding list still
    // has in a window of Windows, whose bar is its caption; what the bar does with the chip is the same.
    let _windows = crate::caption::pretend_windows();
    let (_guard, handle, workspace) = open(cx, layout);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.config.tabs_hide = crate::config::TabsHide::Auto;
            cx.notify();
        })
    });
    let none = boxes_in(cx, handle, &workspace, None);
    assert!(!none.contains_key("projects-chip"), "{layout:?}: a pane in no project has no chip: {:?}", none.keys().collect::<Vec<_>>());
    assert_eq!(chip_line(cx, &workspace), "bar: projects chip: none", "{layout:?}: and the describe does not name a chip that is not drawn");
    let search = "palette";
    assert!(none.contains_key(search), "{layout:?}: the rest of the bar is drawn, and the search where it stands: {:?}", none.keys().collect::<Vec<_>>());
    assert!(menu_has_a_line_for(cx, &workspace, "projects-chip"), "{layout:?}: the way to the projects stays, as a line of the one menu");
    let named = boxes_in(cx, handle, &workspace, Some("/work/alpha"));
    assert!(named.contains_key("projects-chip"), "{layout:?}: a pane in a project has the chip: {:?}", named.keys().collect::<Vec<_>>());
    assert_eq!(chip_line(cx, &workspace), "bar: projects chip: alpha on main", "{layout:?}: and the describe says its name and its branch");
    assert!(!menu_has_a_line_for(cx, &workspace, "projects-chip"), "{layout:?}: and the chip is no line of the menu");
    assert!(!boxes_in(cx, handle, &workspace, None).contains_key("projects-chip"), "{layout:?}: the chip goes when the pane leaves the project");
}

/// With the tabs in the list the bar has no chip for a pane that is in a project either, and the one menu has no line for the way to the projects: the list is that way
/// (`build297_sessions_in_the_list`). MENDED (`build_vertical_list_project_chip`, his A983a, rule 8): the way is the chip in the second row of the list's head (`strip-scope-chip`,
/// `list_project_chip_tests`) and no longer the headings of its projects; the old chip of the bar is still not drawn.
#[gpui_kit::test]
fn with_the_tabs_in_the_list_the_bar_has_no_chip_for_any_pane_and_the_menu_no_line_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, TabsLayout::Vertical);
    for root in [None, Some("/work/alpha")] {
        let seen = boxes_in(cx, handle, &workspace, root);
        assert!(!seen.contains_key("projects-chip"), "{root:?}: the list's own chip is the way to the projects, the bar's old chip is not drawn: {:?}", seen.keys().collect::<Vec<_>>());
        assert_eq!(chip_line(cx, &workspace), "bar: projects chip: none", "{root:?}: and the describe names no chip");
        assert!(!menu_has_a_line_for(cx, &workspace, "projects-chip"), "{root:?}: and the one menu has no line for the way to the projects");
        assert!(seen.contains_key("side-search"), "{root:?}: the search is the list's head's: {:?}", seen.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_pane_in_no_project_has_no_chip_and_a_pane_in_one_has_it_with_a_list_that_hides_itself(cx: &mut TestAppContext) {
    the_chip_follows_the_project(cx);
}

/// `build311_horizontal_project_chip` (his A912a): with the tabs along the top the bar has ONE chip, the strip's (`strip-scope-chip`), for a pane in a project and for a pane in none; the
/// old chip that named the project of the pane in front is not drawn, the describe says `none` for it, and the one menu has no line for it (the scope chip is the project's door).
#[gpui_kit::test]
fn with_the_tabs_in_the_strip_the_scope_chip_is_the_one_chip_and_the_old_project_chip_is_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, TabsLayout::Horizontal);
    for root in [None, Some("/work/alpha")] {
        let seen = boxes_in(cx, handle, &workspace, root);
        assert!(seen.contains_key("strip-scope-chip"), "{root:?}: the strip's chip is drawn: {:?}", seen.keys().collect::<Vec<_>>());
        assert!(!seen.contains_key("projects-chip"), "{root:?}: and no second chip for the project of the pane in front: {:?}", seen.keys().collect::<Vec<_>>());
        assert_eq!(chip_line(cx, &workspace), "bar: projects chip: none", "{root:?}: the describe names no chip that is not drawn");
        assert!(!menu_has_a_line_for(cx, &workspace, "projects-chip"), "{root:?}: and the one menu has no line for the old chip");
        assert!(seen.contains_key("palette"), "{root:?}: the rest of the bar is drawn, and the search where it stands: {:?}", seen.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn the_search_and_the_palette_still_go_to_a_project_from_a_pane_that_is_in_none(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = open(cx, TabsLayout::Vertical);
    let offered = cx.update(|cx| workspace.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::Projects)));
    assert!(offered, "`Go to project` is in the palette with no chip in the bar");
}
