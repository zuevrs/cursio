//! One rhythm in the head of a pane (`build133`, t4; the owner's «не ровно» of 2026-11-04, picture 04: a head with eight buttons whose gaps were 2 points beside a
//! bar whose gaps are 4). The head's name, tile and buttons stand on the head's centre line, the buttons of its right group are `design::rhythm::BETWEEN_BUTTONS`
//! apart. A window of GPUI's test platform with stand-in panes, read at four widths, for a Thread and for an agent's own screen, with one pane and with two.

use super::chrome_window_tests::{a_thread, hear, near, scene};
use super::popover_kit::spots;
use super::*;
use crate::chrome_buttons::{Hidden, Place};
use crate::design::rhythm;
use gpui_kit::TestAppContext;

const WIDTHS: [f32; 4] = [300.0, 410.0, 860.0, 1100.0];
const FIRST: PaneId = 91;

/// The buttons of the head's right group from the left, by the names the scripts know; `{}` is the pane's number where the name has one.
const RIGHT_GROUP: [&str; 9] =
    ["chat-find-open", "pane-zoom-{}", "pane-split-right-{}", "pane-split-down-{}", "pane-float-{}", "pane-term-{}", "pane-chat-{}", "pane-move-{}", "pane-close-{}"];

#[derive(Clone, Copy, Debug)]
enum Form {
    Thread,
    Screen,
}

/// A window `width` points wide with `panes` panes side by side, the first a Thread that has said something or the screen of an agent, and nothing hidden
/// (the window that a script drives and a test read the chrome as nothing hidden) or, with `calm`, the saved list that is the calm set.
fn head(cx: &mut TestAppContext, width: f32, panes: usize, form: Form, calm: bool) -> (crate::probe::WindowGuard, std::collections::BTreeMap<String, [f32; 4]>) {
    let ids: Vec<PaneId> = (0..panes).map(|at| FIRST + at as PaneId).collect();
    let hidden = Hidden::calm(Place::Pane);
    let hidden: Vec<&str> = hidden.written().iter().map(String::as_str).collect();
    let (guard, handle, workspace) = scene(cx, width, &ids, None, calm.then_some(&hidden[..]));
    match form {
        Form::Thread => hear(cx, handle, &workspace, FIRST, &a_thread(FIRST, "src/main.rs calls it twice.")),
        Form::Screen => {
            cx.update(|cx| {
                let screen = workspace.read(cx).panes[&FIRST].terminal.clone();
                screen.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
            });
            cx.update_window(handle, |_, window, cx| {
                use gpui_kit::test::TestWindowExt as _;
                window.render_frame(cx)
            })
            .expect("the window is open");
        }
    }
    // The boxes of a frame are known one frame late.
    spots(cx, handle, "");
    (guard, spots(cx, handle, ""))
}

fn names(id: PaneId) -> Vec<String> {
    RIGHT_GROUP.iter().map(|name| name.replace("{}", &id.to_string())).collect()
}

#[gpui_kit::test]
fn the_head_keeps_one_centre_line_for_its_tile_its_name_and_every_button_at_any_width(cx: &mut TestAppContext) {
    let mut looked_at = 0;
    for width in WIDTHS {
        for panes in [1, 2] {
            for form in [Form::Thread, Form::Screen] {
                let (_guard, boxes) = head(cx, width, panes, form, false);
                let head = *boxes.get(&format!("pane-head-{FIRST}")).unwrap_or_else(|| panic!("no head at {width}: {:?}", boxes.keys().collect::<Vec<_>>()));
                assert!(near(head[3], crate::design::pane_head().height), "at {width} the head is {} high, the style says {}", head[3], crate::design::pane_head().height);
                let centre = head[1] + head[3] / 2.0;
                let mut line = vec![format!("pane-head-tile-{FIRST}"), format!("pane-head-name-{FIRST}")];
                line.extend(names(FIRST));
                for name in line {
                    if let Some(spot) = boxes.get(&name) {
                        looked_at += 1;
                        let middle = spot[1] + spot[3] / 2.0;
                        assert!(near(middle, centre), "at {width} ({panes} panes, {form:?}) {name} stands on y {middle}, the head's centre line is {centre}");
                    }
                }
            }
        }
    }
    assert!(looked_at >= 4 * 2 * 2 * 4, "the test looked at {looked_at} boxes only");
}

#[gpui_kit::test]
fn the_buttons_of_the_heads_right_group_are_one_gap_of_the_table_apart(cx: &mut TestAppContext) {
    let mut gaps = 0;
    for width in WIDTHS {
        for panes in [1, 2] {
            for form in [Form::Thread, Form::Screen] {
                let (_guard, boxes) = head(cx, width, panes, form, false);
                let drawn: Vec<[f32; 4]> = names(FIRST).iter().filter_map(|name| boxes.get(name).copied()).collect();
                for pair in drawn.windows(2) {
                    gaps += 1;
                    let gap = pair[1][0] - (pair[0][0] + pair[0][2]);
                    assert!(near(gap, rhythm::BETWEEN_BUTTONS), "at {width} ({panes} panes, {form:?}) two buttons of the head are {gap} apart, the table says {}: {pair:?}", rhythm::BETWEEN_BUTTONS);
                }
            }
        }
    }
    assert!(gaps >= 4 * 2 * 2, "the test looked at {gaps} gaps only");
}
