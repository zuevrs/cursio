//! The card of a row of the list stands beside the list (`beside_card.rs`, b1706): level with the row, at the list's edge, over no row of it, kept while the pointer is on it, and as slow to
//! come and to go as GPUI's tooltip was. The windows are GPUI's test platform with stand-in panes; what is asked is what was drawn, by the names that a script knows (`side-tab-N`,
//! `tab-card-N`). Where the card stands is read as where it stands in relation to the rows, never as a number of points.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{arrived, click};
use super::tab_list_rows_tests::{agent, set};
use super::tab_menu_card_tests::{center_of, move_to, render_frame};
use super::*;
use crate::config::TabsLayout;
use crate::probe;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with three tabs that each have a card (a program with a port), the list at `side`.
fn open(cx: &mut TestAppContext, side: TabsSide) -> Scene {
    let (guard, handle, workspace) = super::popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.tabs_side = side;
        for (id, name) in [(11, "alpha-tab"), (12, "beta-tab"), (13, "gamma-tab")] {
            tab_of(&mut ws, &[id], name, window, cx);
            ws.panes[&id].terminal.update(cx, |terminal, _| {
                terminal.process = Some("claude".to_string());
                terminal.ports = vec![3000];
            });
        }
        ws
    });
    render_frame(handle, cx);
    crate::widgets::advance_clock(Duration::from_millis(600));
    render_frame(handle, cx);
    (guard, handle, workspace)
}

/// Time passes, and what waited for it has happened. A card that came up in the frame drawn here has arrived (`popover_kit::arrived`) when this returns, so that the boxes read after it are where it stands.
pub(super) fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    crate::widgets::advance_clock(Duration::from_millis(millis));
    cx.run_until_parked();
    render_frame(handle, cx);
    crate::widgets::advance_clock(Duration::from_millis(600));
    render_frame(handle, cx);
}

/// Whether the card starts beside its own row: its top is not above the row's top (a point of rounding) and is above the row's bottom.
fn beside_row(card: (f32, f32, f32, f32), row: (f32, f32, f32, f32)) -> bool {
    card.1 >= row.1 - 1.0 && card.1 < row.1 + row.3
}

/// The pointer comes onto the row `name` and rests there for `millis`.
pub(super) fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, millis: u64) {
    move_to(handle, center_of(name), cx);
    pass(cx, handle, millis);
}

fn bounds(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", probe::all()));
    (x, y, w, h)
}

fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

pub(super) fn card_up(name: &str) -> bool {
    probe::drawn_of(name).is_some()
}

#[gpui_kit::test]
fn the_card_of_a_row_stands_at_the_right_of_a_list_at_the_left_level_with_its_row_and_over_no_row_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, TabsSide::Left);
    rest_on(cx, handle, "side-tab-1", 600);
    let (card, row) = (bounds("tab-card-1"), bounds("side-tab-1"));
    for name in ["side-tab-0", "side-tab-1", "side-tab-2"] {
        assert!(!overlaps(card, bounds(name)), "the card {card:?} covers the row {name} {:?}", bounds(name));
        assert!(card.0 >= bounds(name).0 + bounds(name).2, "the card {card:?} is not at the right of the row {name} {:?}", bounds(name));
    }
    assert!(beside_row(card, row), "the card {card:?} does not start beside its own row {row:?}");
}

#[gpui_kit::test]
fn the_card_of_a_row_stands_at_the_left_of_a_list_at_the_right(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, TabsSide::Right);
    rest_on(cx, handle, "side-tab-1", 600);
    let (card, row) = (bounds("tab-card-1"), bounds("side-tab-1"));
    for name in ["side-tab-0", "side-tab-1", "side-tab-2"] {
        assert!(!overlaps(card, bounds(name)), "the card {card:?} covers the row {name} {:?}", bounds(name));
        assert!(card.0 + card.2 <= bounds(name).0, "the card {card:?} is not at the left of the row {name} {:?}", bounds(name));
    }
    assert!(beside_row(card, row), "the card {card:?} does not start beside its own row {row:?}");
}

#[gpui_kit::test]
fn the_pointer_must_rest_half_a_second_on_a_row_for_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, TabsSide::Left);
    move_to(handle, center_of("side-tab-1"), cx);
    pass(cx, handle, 400);
    assert!(!card_up("tab-card-1"), "a pointer that has rested for 400 ms opens no card");
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.beside.up_of()), None);
    pass(cx, handle, 200);
    assert!(card_up("tab-card-1"), "and 600 ms is a rest");
}

#[gpui_kit::test]
fn a_card_stays_while_the_pointer_is_on_it_and_goes_half_a_second_after_the_pointer_is_on_neither_it_nor_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, TabsSide::Left);
    rest_on(cx, handle, "side-tab-1", 600);
    let card = bounds("tab-card-1");
    move_to(handle, center_of("tab-card-1"), cx);
    pass(cx, handle, 900);
    assert!(card_up("tab-card-1"), "the pointer went from the row onto the card, which is the way to what is in it: it stays for as long as the pointer is there");
    move_to(handle, gpui_kit::point(gpui_kit::px(card.0 + card.2 + 100.0), gpui_kit::px(card.1 + card.3 + 100.0)), cx);
    pass(cx, handle, 400);
    assert!(card_up("tab-card-1"), "the pointer has been away for 400 ms: the card is still up");
    pass(cx, handle, 200);
    assert!(!card_up("tab-card-1"), "and for 600 ms: it is gone");
}

#[gpui_kit::test]
fn the_pointer_that_goes_back_to_the_row_before_the_end_keeps_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, TabsSide::Left);
    rest_on(cx, handle, "side-tab-1", 600);
    let card = bounds("tab-card-1");
    move_to(handle, gpui_kit::point(gpui_kit::px(card.0 + card.2 + 100.0), gpui_kit::px(card.1 + card.3 + 100.0)), cx);
    pass(cx, handle, 300);
    move_to(handle, center_of("side-tab-1"), cx);
    pass(cx, handle, 900);
    assert!(card_up("tab-card-1"), "the pointer came back to the row inside the half second: the card was not put away");
}

#[gpui_kit::test]
fn another_row_rested_on_brings_its_own_card_in_its_own_place_and_the_first_one_goes(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, TabsSide::Left);
    rest_on(cx, handle, "side-tab-0", 600);
    let first = bounds("tab-card-0");
    rest_on(cx, handle, "side-tab-2", 600);
    assert!(card_up("tab-card-2") && !card_up("tab-card-0"), "the card of the third row is up and the card of the first is not");
    let (third, row) = (bounds("tab-card-2"), bounds("side-tab-2"));
    assert!(third.1 > first.1, "the card of a row further down stands further down: {first:?} {third:?}");
    assert!(beside_row(third, row), "and starts beside its own row {row:?}: {third:?}");
}

#[gpui_kit::test]
fn a_menu_of_the_tabs_puts_the_card_away_in_its_frame_and_the_card_does_not_come_back_until_the_pointer_moves_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, TabsSide::Left);
    rest_on(cx, handle, "side-tab-1", 600);
    assert!(card_up("tab-card-1"));
    let id = cx.update(|cx| workspace.read(cx).tabs[1].id);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_tab_menu(id, gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(120.0)), window, cx))).unwrap();
    render_frame(handle, cx);
    assert!(!card_up("tab-card-1"), "the menu opened and the card is gone in the same frame");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_menu(window, cx))).unwrap();
    pass(cx, handle, 900);
    assert!(!card_up("tab-card-1"), "the menu was closed with the pointer where it was: no card comes up without a move");
    move_to(handle, center_of("side-tab-1"), cx);
    pass(cx, handle, 600);
    assert!(card_up("tab-card-1"), "a move of the pointer on the row asks for it again");
}

#[gpui_kit::test]
fn a_card_whose_row_is_no_longer_there_is_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, TabsSide::Left);
    rest_on(cx, handle, "side-tab-2", 600);
    assert!(card_up("tab-card-2"));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_tab_at(2, window, cx))).unwrap();
    render_frame(handle, cx);
    assert!(!card_up("tab-card-2"), "the tab is closed: its card does not stay");
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.beside.up_of()), None, "and the window keeps nothing of it");
}

#[gpui_kit::test]
fn a_card_is_let_go_when_the_list_is_scrolled_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, TabsSide::Left);
    rest_on(cx, handle, "side-tab-1", 600);
    assert!(card_up("tab-card-1"));
    cx.update_window(handle, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-12.0)));
            cx.notify();
        })
    })
    .unwrap();
    render_frame(handle, cx);
    assert!(!card_up("tab-card-1"), "the list moved under the card, which stood beside a row that is not where it was");
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.beside.up_of()), None, "and the window keeps nothing of it");
}

#[gpui_kit::test]
fn a_row_of_the_card_of_the_eye_has_no_list_to_stand_beside_and_keeps_its_card_at_the_pointer(cx: &mut TestAppContext) {
    let guard = probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, workspace) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                crate::app::bind_keys(cx);
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Horizontal;
                for (id, name) in [(21, "a shell"), (22, "works")] {
                    tab_of(&mut ws, &[id], name, window, cx);
                }
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    set(cx, &workspace, 22, agent(AgentState::Working, Some("Reading src/lib.rs")));
    pass(cx, handle, 600);
    click(cx, handle, "bar-activity", "bar-activity");
    arrived(cx, handle, "activity-card");
    rest_on(cx, handle, "side-tab-1", 700);
    assert_eq!(cx.update(|cx| workspace.read(cx).sidebar.beside.up_of()), None, "a row of the card of the eye does not ask the list for a card");
    assert!(card_up("tab-card-1"), "its card is the tooltip that it always was");
    drop(guard);
}
