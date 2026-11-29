//! A tab dropped on the heading of a project in the list at the side (b4266, his ask: «move a tab to another group»): it joins that project after its last tab, with the heading lit
//! while the pointer is over it, as it is for a project that is carried. The tabs that are chosen go together. A heading that a drop would change nothing on is not lit, and the
//! chip of the folded tabs of a project, which has been a place to drop on since `build96`, lands the same. Real pointer events, in windows of GPUI's test platform with stand-in
//! panes (tab N, counting from 1, holds the pane numbered N); the numbers of where tabs land are `tabs/join_tests.rs`.

use super::move_tab_tests::{heading_middle, headings, listed, open, row, row_at};
use super::popover_kit as kit;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
use crate::testkit::steps::{drag_to, press_at, release_at, settle};

/// What the tabs are kept with, by place: the number of the project (`/tmp/move-project-N` is the folder `open` gives the tab), or none.
pub(super) fn kept(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Option<String>> {
    cx.update(|cx| {
        view.read(cx).tabs.iter().map(|tab| tab.kept_with.as_ref().and_then(|root| root.file_name()).map(|name| name.to_string_lossy().replace("move-project-", ""))).collect()
    })
}

fn at(point: gpui_kit::Point<gpui_kit::Pixels>) -> (f32, f32) {
    (f32::from(point.x), f32::from(point.y))
}

/// The pointer goes from `from` to `to` in a few steps with the button held, and the window draws between them.
fn glide(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, from: (f32, f32), to: (f32, f32)) {
    for step in 1..=6 {
        let share = step as f32 / 6.0;
        drag_to(cx, handle, (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share));
    }
}

/// The tabs at `places` are chosen together, none other (the tab in front is in the choice once it is toggled, so the front is one of them).
pub(super) fn choose(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, places: &[usize]) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            for place in places {
                ws.choose_tab(*place, false, window, cx);
            }
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.update(|cx| assert_eq!(view.read(cx).chosen.ids().len(), places.len(), "exactly those tabs are chosen"));
}

// Projects 0, 1, 0, 1: the list shows the tabs 1 and 3 of project 0 (panes 1, 3), then the tabs 2 and 4 of project 1 (panes 2, 4).
const TWO: [usize; 4] = [0, 1, 0, 1];

#[gpui_kit::test]
fn a_tab_let_go_on_the_heading_of_another_project_joins_it_after_its_last_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &TWO, 2, true);
    assert_eq!(headings(cx, handle).len(), 2, "the list has a heading for each project");
    // Pane 1 is the first row of the first project: it is taken to the heading of the second project, the one that stands under it.
    let (start, over) = (at(row_at(cx, handle, 0, 0.5)), at(heading_middle(cx, handle, 1)));
    cx.update_window(handle, |_, window, cx| window.drag(gpui_kit::point(gpui_kit::px(start.0), gpui_kit::px(start.1)), gpui_kit::point(gpui_kit::px(over.0), gpui_kit::px(over.1)), cx)).expect("the window is open");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![2, 3, 4, 1], "pane 1 stands after the last tab of the project it joined");
    assert_eq!(kept(cx, &view), vec![Some("1".into()), Some("0".into()), Some("1".into()), Some("1".into())], "and is kept with it");
    assert_eq!(listed(cx, handle, &view), vec![2, 4, 1, 3], "the list shows it in that project now, under the two that were there");
}

#[gpui_kit::test]
fn the_heading_is_lit_while_a_tab_is_carried_over_it_and_is_not_over_the_heading_of_its_own_project(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &TWO, 2, true);
    let before = row(cx, &view);
    let (start, own, other) = (at(row_at(cx, handle, 0, 0.5)), at(heading_middle(cx, handle, 0)), at(heading_middle(cx, handle, 1)));
    press_at(cx, handle, start);
    glide(cx, handle, start, own);
    assert!(kit::drawn(cx, handle, "side-project-lit-").is_empty(), "the heading of the project the tab is in is no place for it: nothing is lit");
    glide(cx, handle, own, other);
    assert_eq!(kit::drawn(cx, handle, "side-project-lit-"), vec!["side-project-lit-1".to_string()], "the heading of the other project, which a drop would join, is lit");
    glide(cx, handle, other, own);
    assert!(kit::drawn(cx, handle, "side-project-lit-").is_empty(), "and goes dark when the pointer leaves it");
    release_at(cx, handle, own);
    settle(cx, handle);
    assert_eq!(row(cx, &view), before, "let go over the heading of its own project the tab changes nothing");
    assert_eq!(kept(cx, &view), vec![Some("0".into()), Some("1".into()), Some("0".into()), Some("1".into())]);
    assert!(kit::drawn(cx, handle, "side-project-lit-").is_empty(), "nothing is lit once it is let go");
}

#[gpui_kit::test]
fn the_pill_says_where_the_tab_goes_while_a_heading_is_lit_and_says_nothing_under_a_heading_that_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &TWO, 2, true);
    let (start, own, other) = (at(row_at(cx, handle, 0, 0.5)), at(heading_middle(cx, handle, 0)), at(heading_middle(cx, handle, 1)));
    let said = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).sidebar.says.borrow().words.clone().map(|words| words.to_string()));
    press_at(cx, handle, start);
    glide(cx, handle, start, own);
    assert_eq!(said(cx), None, "over the heading of its own project nothing is lit and the pill has only the name");
    glide(cx, handle, own, other);
    assert!(said(cx).is_some_and(|words| words.contains("move-project-1")), "over a lit heading the pill names the project the tab would go to, as `Move here` speaks over rows");
    glide(cx, handle, other, own);
    assert_eq!(said(cx), None, "and says nothing once the light is gone");
    release_at(cx, handle, own);
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_tabs_that_are_chosen_with_it_join_together_in_the_order_they_had(cx: &mut TestAppContext) {
    // Projects 0, 1, 2, 1: tabs 0 and 2 are chosen (the tab in front is the first). Pane 1 is carried to the heading of project 1, and both join it after its last tab.
    let (_guard, handle, view, _clock) = open(cx, &[0, 1, 2, 1], 0, true);
    choose(cx, handle, &view, &[0, 2]);
    let (start, over) = (at(row_at(cx, handle, 0, 0.5)), at(heading_middle(cx, handle, 1)));
    press_at(cx, handle, start);
    glide(cx, handle, start, over);
    assert_eq!(kit::drawn(cx, handle, "side-project-lit-"), vec!["side-project-lit-1".to_string()], "the heading is lit for the block");
    release_at(cx, handle, over);
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![2, 4, 1, 3], "both stand after the last tab of project 1, pane 1 before pane 3");
    assert_eq!(kept(cx, &view), vec![Some("1".into()); 4], "and are kept with it");
    cx.update(|cx| assert_eq!(view.read(cx).chosen.ids().len(), 2, "the choice stays"));
}

#[gpui_kit::test]
fn the_heading_of_a_project_takes_what_the_chip_of_its_folded_tabs_takes_and_no_more(cx: &mut TestAppContext) {
    // The chip and the heading ask one function, so a tab that is let go on either lands the same: after the last tab of the project, kept with it.
    let (_guard, handle, view, _clock) = open(cx, &TWO, 2, true);
    let (root, own) = (std::path::PathBuf::from("/tmp/move-project-1"), std::path::PathBuf::from("/tmp/move-project-0"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let id = ws.tabs[0].id;
            assert!(ws.can_join_project(id, &root), "a tab of the other project could join it");
            assert!(!ws.can_join_project(id, &own), "and has nothing to do on its own project's heading");
            ws.drop_tab_on_project(id, &root, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(row(cx, &view), vec![2, 3, 4, 1]);
}
