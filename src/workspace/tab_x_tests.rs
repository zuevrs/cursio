//! The x of a tab (`build96_tabs_panes_keys_moves`, t2; Tern 0.9.8): it is drawn on the tab that is pointed at AND on the tab in front, in the
//! strip and in the list, and it stands where it stood. What a script can check of a picture is where things are, so each x has a name
//! (`tab-close-N` in the strip, `side-close-N` in the list) and the tests say that the x of the tab in front is where the x of any other
//! tab is in its chip; that it is drawn at rest is the rule `bar::close_at_rest` and the pictures of the golden scenes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// Where a tab goes when another closes is motion, and the motion has a clock of its own that a test steps by hand: what a click leaves is read
/// after the clock has been moved on, never after however long the wall took.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window of 1000 x 700 with one tab for each of `panes`, the first in front, the tabs in the list when `vertical`.
fn open(cx: &mut TestAppContext, panes: &[PaneId], vertical: bool) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let panes = panes.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in &panes {
            tab_of(&mut ws, &[*id], &format!("tab {id}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = if vertical { crate::config::TabsLayout::Vertical } else { crate::config::TabsLayout::Horizontal };
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// The panes of the tabs, in the order of the row.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

/// How far the right edge of the x is inside the right edge of its tab, and the x's width and height: where an x stands in the tab it is on.
fn x_in_its_tab(boxes: &std::collections::BTreeMap<String, [f32; 4]>, tab: &str, x: &str) -> [f32; 3] {
    let (tab, x) = (boxes[tab], boxes[x]);
    [(tab[0] + tab[2]) - (x[0] + x[2]), x[2], x[3]]
}

#[test]
fn the_x_is_drawn_at_rest_on_the_tab_in_front_and_with_the_pointer_on_the_others() {
    assert!(bar::close_at_rest(true), "the tab that is open has its x");
    assert!(!bar::close_at_rest(false), "a tab that is not open has it when the pointer is on it");
}

#[gpui_kit::test]
fn every_tab_of_the_strip_has_an_x_with_a_name_and_it_closes_that_tab_and_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[1, 2, 3], false);
    let boxes = spots(cx, handle, "tab-");
    for ix in 0..3 {
        assert!(boxes.contains_key(&format!("tab-close-{ix}")), "tab {ix} has its x; the names: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    click(cx, handle, "tab-close-", "tab-close-2");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![1, 2], "the x of the last tab closed the last tab");
    click(cx, handle, "tab-close-", "tab-close-0");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![2], "the x of the tab in front closed it, and the one that was left is in front");
}

#[gpui_kit::test]
fn the_x_of_the_tab_in_front_stands_in_its_tab_where_the_x_of_another_tab_does_in_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = open(cx, &[1, 2, 3], false);
    let boxes = spots(cx, handle, "tab-");
    let front = x_in_its_tab(&boxes, "tab-0", "tab-close-0");
    let other = x_in_its_tab(&boxes, "tab-1", "tab-close-1");
    assert_eq!(front, other, "the x of the tab in front is as far in, as wide and as tall as the x of the tab behind it");
}

#[gpui_kit::test]
fn a_row_of_the_list_has_its_x_under_the_pointer_and_the_one_of_the_row_in_front_stands_where_the_others_do(cx: &mut TestAppContext) {
    use super::tab_list_rows_tests::{middle_of, point_at};
    let (_guard, handle, view, _clock) = open(cx, &[1, 2, 3], true);
    // `build130_tab_list_one_list`: no row has an x at rest, the tab in front included; the pointer builds the one of the row it is on.
    assert!(!spots(cx, handle, "side-").keys().any(|name| name.starts_with("side-close-")), "no row of the list has an x at rest");
    let mut spot = Vec::new();
    for ix in [0, 1, 2] {
        let (x, y) = middle_of(cx, handle, &format!("side-tab-{ix}"));
        point_at(cx, handle, x, y);
        let boxes = spots(cx, handle, "side-");
        assert!(boxes.contains_key(&format!("side-close-{ix}")), "row {ix} has its x under the pointer; the names: {:?}", boxes.keys().collect::<Vec<_>>());
        spot.push(x_in_its_tab(&boxes, &format!("side-tab-{ix}"), &format!("side-close-{ix}")));
    }
    assert_eq!(spot[0], spot[1], "the x of the row in front stands as the x of another row does");
    assert_eq!(spot[1], spot[2]);
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    click(cx, handle, "side-close-", "side-close-0");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![2, 3], "the x of the row in front closed it");
}

// ---- the room between the title and the x (`build129`, t2, b507) ----------------------------------------------------------------------

/// A window of 1000 x 700 with one tab for each of `names`, the first in front, the tabs along the top.
fn open_named(cx: &mut TestAppContext, names: &[&str]) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, name) in names.iter().enumerate() {
            tab_of(&mut ws, &[n as PaneId + 1], name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Horizontal;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// How far the cross of the x of tab `ix` stands from where the last letter of its title ends, in points. The x is a picture of 12 points whose cross
/// is its middle half (the strokes of the icon stand between 6 and 18 of 24), drawn in the middle of the box that the probe `tab-close-N` names.
fn gap_to_the_cross(boxes: &std::collections::BTreeMap<String, [f32; 4]>, ix: usize) -> f32 {
    let (title, x) = (boxes[&format!("tabs-title-name-{ix}")], boxes[&format!("tab-close-{ix}")]);
    (x[0] + x[2] / 2.0 - controls::ICON_SMALL / 4.0) - (title[0] + title[2])
}

#[gpui_kit::test]
fn the_cross_of_the_x_is_six_points_from_the_last_letter_of_a_title_long_or_short(cx: &mut TestAppContext) {
    let long = "A title that is far too long for any tab of the strip to hold";
    let (_guard, handle, _view, _clock) = open_named(cx, &[long, "Claude Code", "zsh", "~"]);
    // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock takes 36 points of the strip's row at the left, so the window is 36 points wider than the 1000
    // of `open_named` and the tabs have the room that this pin was measured in (a tab that is cut has its cross at its edge, and the pin is about the tabs that are not).
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1036.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let boxes = spots(cx, handle, "tab");
    let gaps: Vec<f32> = (0..4).map(|ix| gap_to_the_cross(&boxes, ix)).collect();
    // MENDED to the new fact (`pack_strip_rex_numbers_1121`, his A1044a, rule 8): the room before the stack follows the chip's height now (`mark_room_in`: 7 in the chip of 34, it was 4), so a chip that
    // is held at `tabs::MIN_WIDTH` and holds its group in the middle starts that group half a point off a whole point (the group of "zsh" and the one of "~" do), and the layout rounds the place of
    // each box to a whole point on its own (taffy's `round_layout`: the location is rounded where the size is rounded by its edges), so the x that is 6 points from the last letter in exact terms reads
    // 7 in those two. A chip that hugs its title or is cut has no group to centre and reads 6 to half a point as before; one that is centred reads 6 or 7, never less, and never the 19 or 35 of old.
    for (ix, gap) in gaps.iter().enumerate() {
        let centred = boxes[&format!("tab-{ix}")][2] <= crate::tabs::MIN_WIDTH + 0.5;
        let most = if centred { 7.0 } else { 6.5 };
        assert!((5.5..=most).contains(gap), "tab {ix}: the cross is {gap} points from the last letter, not 6 (7 where the chip centres its group) (the four: {gaps:?})");
    }
}

#[gpui_kit::test]
fn a_tab_that_is_cut_to_a_cell_keeps_its_x_at_its_edge_and_cuts_the_title_before_the_room_of_the_x(cx: &mut TestAppContext) {
    // Eighteen tabs do not fit in 1000 points: they are of one width, in cells, and every title is cut.
    let names: Vec<String> = (0..18).map(|n| format!("A long title number {n} for a cell")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (_guard, handle, _view, _clock) = open_named(cx, &names);
    let boxes = spots(cx, handle, "tab");
    let first = x_in_its_tab(&boxes, "tab-0", "tab-close-0");
    for ix in 1..4 {
        assert_eq!(x_in_its_tab(&boxes, &format!("tab-{ix}"), &format!("tab-close-{ix}")), first, "tab {ix}: the x of a cell stands in the cell where the x of the first does");
    }
    for ix in 0..4 {
        let gap = gap_to_the_cross(&boxes, ix);
        assert!(gap >= 5.5, "tab {ix}: the cross is {gap} points from the last letter of a title that is cut: the title is cut before the x");
    }
}

// ---- the tab is as wide as its title and its x need (`build129`, t2, found when the strip was looked at) ------------------------------------

/// How wide a title of the strip wants to be: the text in the size and the weight that a tab draws it in, with no room to limit it.
struct Wanted(SharedString);

impl Render for Wanted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .text_size(px(13.0))
            .whitespace_nowrap()
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .child(crate::probe::named(div().child(self.0.clone()), || "wanted-title".to_string()))
    }
}

/// The width that `text` wants as the title of a tab.
fn wanted_width(cx: &mut TestAppContext, text: &str) -> f32 {
    let text = SharedString::from(text.to_string());
    let (_guard, handle, _view) = window(cx, move |_, _| Wanted(text));
    spots(cx, handle, "wanted-")["wanted-title"][2]
}

#[gpui_kit::test]
fn a_title_that_has_room_is_not_cut_for_the_x_the_tab_is_as_wide_as_the_title_and_the_x_need(cx: &mut TestAppContext) {
    // None of these is as wide as a tab may be (200 points, of which the title has what the tile, the room of the x and the paddings leave), so each is
    // drawn whole.
    let names = ["Claude Code", "zsh", "A title of some"];
    let wanted: Vec<f32> = names.iter().map(|name| wanted_width(cx, name)).collect();
    let (_guard, handle, _view, _clock) = open_named(cx, &names);
    let boxes = spots(cx, handle, "tab");
    for (ix, want) in wanted.iter().enumerate() {
        let title = boxes[&format!("tabs-title-name-{ix}")];
        assert!(title[2] >= want - 0.5, "tab {ix}: the title is {} points wide where it wants {want}: it was cut to make room for the x", title[2]);
    }
}

#[gpui_kit::test]
fn a_muted_tab_is_as_wide_as_its_title_its_bell_and_its_x_need(cx: &mut TestAppContext) {
    // The crossed bell (`build129`, t3) stands in the row of the tab with its own room, as a pin does: it takes nothing from the title that has room.
    let names = ["Claude Code", "zsh"];
    let wanted: Vec<f32> = names.iter().map(|name| wanted_width(cx, name)).collect();
    let (_guard, handle, view, _clock) = open_named(cx, &names);
    cx.update(|cx| view.update(cx, |ws, cx| {
        let first = ws.tabs[0].id;
        ws.set_tab_muted(first, true, cx);
    }));
    let boxes = spots(cx, handle, "tab");
    assert!(boxes.contains_key("tab-mute-0"), "the muted tab wears its bell; what is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("tab-mute-1"), "the other tab has none");
    for (ix, want) in wanted.iter().enumerate() {
        let title = boxes[&format!("tabs-title-name-{ix}")];
        assert!(title[2] >= want - 0.5, "tab {ix}: the title is {} points wide where it wants {want}: it was cut", title[2]);
    }
    let (bell, title) = (boxes["tab-mute-0"], boxes["tabs-title-name-0"]);
    assert!(bell[0] + bell[2] <= title[0] + 0.5, "the bell stands before the title, not over it ({bell:?} against {title:?})");
}
