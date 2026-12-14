//! The law of a menu that opens from a control: it stays inside the window whatever is long (the lines, the list of what there is), and what does not fit in the window scrolls inside the menu,
//! with the keyboard keeping the lit line in view. Every kind below is opened as a hand opens it (a press at a place of the window), in the smallest window people use and in a big one, with
//! the press at each edge; what the window drew is read back as boxes and nothing of how it looks (a size, a colour, a word, a gap) is pinned. The window is GPUI's test platform and no
//! program or agent runs.

use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::page_pickers::Picker;
use crate::workspace::popover_kit::{arrived, click_at, spots, window};
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The windows of the law: the smallest that people use, and a big one.
pub(super) const WINDOWS: [(f32, f32); 2] = [(560.0, 420.0), (1_440.0, 900.0)];

/// How far from an edge of the window the press that asks for a menu lands: the control that asks stands at the edge.
const NEAR: f32 = 6.0;

/// A pane of the first tab, whose menu is the one that a head's dots ask for.
pub(super) const HEAD: PaneId = 81;

/// The places a press lands for a control at each edge of a window: its name, and the point.
pub(super) fn edges(width: f32, height: f32) -> [(&'static str, f32, f32); 4] {
    [("top", width / 2.0, NEAR), ("bottom", width / 2.0, height - NEAR), ("left", NEAR, height / 2.0), ("right", width - NEAR, height / 2.0)]
}

/// What asks for a menu: the workspace, the place of the press, the window.
type Ask = fn(&mut Workspace, gpui_kit::Point<gpui_kit::Pixels>, &mut Window, &mut Context<Workspace>);

/// One kind of menu: its name for the person who reads a failure, the name that its layer is drawn by, and what asks for it.
struct Kind {
    name: &'static str,
    layer: &'static str,
    ask: Ask,
}

/// The kinds whose own openers a window can call with nothing but tabs in it.
fn kinds() -> Vec<Kind> {
    fn kind(name: &'static str, layer: &'static str, ask: Ask) -> Kind {
        Kind { name, layer, ask }
    }
    vec![
        kind("menu of a pane", "pane-menu", |ws, at, window, cx| ws.open_head_menu(HEAD, at, window, cx)),
        kind("Move to list", "pane-menu", |ws, at, window, cx| ws.open_move_list(HEAD, at, window, cx)),
        kind("menu of a tab", "tab-menu", |ws, at, window, cx| {
            let tab = ws.tabs[0].id;
            ws.open_tab_menu(tab, at, window, cx)
        }),
        kind("closed tabs", "closed-menu", |ws, at, window, cx| ws.open_closed_menu(at, window, cx)),
        kind("eye of the list", "eye-menu", |ws, at, window, cx| ws.open_eye_menu(at, window, cx)),
        kind("menu of the bar", "bar-menu", |ws, at, window, cx| ws.open_more_menu(at, window, cx)),
        kind("menu of a file", "files-menu", |ws, at, window, cx| ws.open_files_menu(PathBuf::from("/tmp/law/src/main.rs"), false, at, window, cx)),
        kind("menu of a section", "section-menu", |ws, at, window, cx| ws.open_section_menu("Law".to_string(), at, window, cx)),
        kind("menu of a project", "project-menu", |ws, at, window, cx| ws.open_project_menu(PathBuf::from("/tmp/law"), at, window, cx)),
        kind("folders under the chip", "chat-new-folder-menu", |ws, at, window, cx| ws.open_picker(None, Picker::Folder, at, window, cx)),
        kind("places under the chip", "chat-new-where-menu", |ws, at, window, cx| ws.open_picker(None, Picker::Place, at, window, cx)),
    ]
}

/// A window of the first tab (two panes, the first is `HEAD`) and `others` more tabs of one pane each, so that the list of places to move a pane to has that many lines.
pub(super) fn open_window(cx: &mut TestAppContext, others: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[HEAD, HEAD + 1], "main", window, cx);
        for ix in 0..others {
            tab_of(&mut ws, &[1_000 + ix as PaneId], &format!("tab {ix}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// The window is made `width` by `height` points.
pub(super) fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Every menu of the window is put away, as a click beside it does.
pub(super) fn put_away(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            ws.close_pane_menu(window, cx);
            ws.close_tab_menu(window, cx);
            ws.close_files_menu(window, cx);
            ws.close_pick(window, cx);
            ws.close_recent_agents(window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the window drew for the layer of a menu once it has arrived: its box as its left and top edge, its width and its height. None where no such menu is drawn.
pub(super) fn drawn_box(cx: &mut TestAppContext, handle: AnyWindowHandle, layer: &str) -> Option<[f32; 4]> {
    arrived(cx, handle, layer);
    spots(cx, handle, layer).get(layer).copied()
}

/// How far a box is outside a window of `width` by `height`, as its worst overshoot at any edge. Zero (or a fraction of a point) where it is inside.
pub(super) fn outside_by(rect: [f32; 4], width: f32, height: f32) -> f32 {
    let [left, top, wide, high] = rect;
    (-left).max(-top).max(left + wide - width).max(top + high - height).max(0.0)
}

fn press_of(kind: &Kind, cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, at: (f32, f32)) -> Option<[f32; 4]> {
    put_away(cx, handle, workspace);
    let place = gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1));
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| (kind.ask)(ws, place, window, cx))).expect("the window is open");
    cx.run_until_parked();
    drawn_box(cx, handle, kind.layer)
}

#[gpui_kit::test]
fn a_menu_of_each_kind_stands_inside_the_window_at_each_edge_in_a_small_window_and_a_big_one(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx, 30);
    let mut broken = Vec::new();
    for (width, height) in WINDOWS {
        resize(cx, handle, width, height);
        for kind in kinds() {
            for (edge, x, y) in edges(width, height) {
                match press_of(&kind, cx, handle, &workspace, (x, y)) {
                    None => broken.push(format!("{} in {width} by {height}, asked from the {edge}: nothing is drawn", kind.name)),
                    Some(rect) => {
                        let over = outside_by(rect, width, height);
                        if over > 0.5 {
                            broken.push(format!("{} in {width} by {height}, asked from the {edge}: its box {rect:?} is {over:.0} points outside the window", kind.name));
                        }
                    }
                }
            }
        }
    }
    put_away(cx, handle, &workspace);
    assert!(broken.is_empty(), "a menu that opens from a control stands inside its window; these do not:\n{}", broken.join("\n"));
}

#[gpui_kit::test]
fn a_menu_of_each_kind_goes_away_on_escape_and_on_a_press_outside_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_window(cx, 30);
    let mut broken = Vec::new();
    for (width, height) in WINDOWS {
        resize(cx, handle, width, height);
        for kind in kinds() {
            let (_, x, y) = edges(width, height)[0];
            if press_of(&kind, cx, handle, &workspace, (x, y)).is_none() {
                broken.push(format!("{} in {width} by {height}: nothing is drawn to put away", kind.name));
                continue;
            }
            cx.simulate_keystrokes(handle, "escape");
            cx.run_until_parked();
            if drawn_box(cx, handle, kind.layer).is_some() {
                broken.push(format!("{} in {width} by {height}: Escape leaves it drawn", kind.name));
            }
            let Some(rect) = press_of(&kind, cx, handle, &workspace, (x, y)) else { continue };
            // A point of the window that is not in the menu: the foot's corner, or the head's where the menu is there.
            let [left, top, wide, high] = rect;
            let beside = [(width - 3.0, height - 3.0), (3.0, 3.0), (width - 3.0, 3.0), (3.0, height - 3.0)]
                .into_iter()
                .find(|(px, py)| *px < left || *px > left + wide || *py < top || *py > top + high);
            let Some((px, py)) = beside else { continue };
            click_at(cx, handle, px, py);
            if drawn_box(cx, handle, kind.layer).is_some() {
                broken.push(format!("{} in {width} by {height}: a press at {px:.0},{py:.0}, outside its box {rect:?}, leaves it drawn", kind.name));
            }
        }
    }
    put_away(cx, handle, &workspace);
    assert!(broken.is_empty(), "a menu goes away on Escape and on a press outside it; these do not:\n{}", broken.join("\n"));
}

#[gpui_kit::test]
fn the_list_of_places_to_move_a_pane_to_stays_inside_the_window_with_three_tabs_with_thirty_and_with_a_hundred_and_fifty(cx: &mut TestAppContext) {
    let mut broken = Vec::new();
    for others in [3_usize, 30, 150] {
        let (_guard, handle, workspace) = open_window(cx, others);
        for (width, height) in WINDOWS {
            resize(cx, handle, width, height);
            let kind = Kind { name: "Move to list", layer: "pane-menu", ask: |ws, at, window, cx| ws.open_move_list(HEAD, at, window, cx) };
            for (edge, x, y) in edges(width, height) {
                match press_of(&kind, cx, handle, &workspace, (x, y)) {
                    None => broken.push(format!("{others} tabs, {width} by {height}, from the {edge}: nothing is drawn")),
                    Some(rect) => {
                        let over = outside_by(rect, width, height);
                        if over > 0.5 {
                            broken.push(format!("{others} tabs, {width} by {height}, from the {edge}: box {rect:?} is {over:.0} points outside"));
                        }
                    }
                }
            }
        }
        put_away(cx, handle, &workspace);
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    assert!(broken.is_empty(), "the list of places stays inside the window whatever the number of tabs; these do not:\n{}", broken.join("\n"));
}
