//! The head of a Browser pane is the pane head of a Thread (b2357; his A979j, «текущая выглядит чужеродно хотя это по сути как некий тред», ticked in A994): one row of the same
//! height on the same grid, the buttons of the page in the quiet ink of the frame, the address with no frame of its own until the keyboard is in it, the page's tools and the
//! buttons of every pane (split, `...`, close) drawn with the pointer on the head and not while it is somewhere else, and the page under it as plain as the empty room of a
//! Thread (two quiet lines in the middle, no picture over them). The windows are GPUI's test platform with a stand-in pane (a closed session, nothing is spawned), and the
//! browser is said to be at rest and never started: nothing here looks for the person's browser or starts one.
use super::*;
use crate::palette::Command;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ElementId, InputEvent as _, TestAppContext};
use std::sync::Arc;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The pane of the shell that the window has before the Browser is opened.
const SHELL: PaneId = 7800;

/// The buttons that every pane's head has and that a Thread's head draws with the pointer on it.
const BUTTONS: [&str; 4] = ["pane-move", "pane-close", "pane-split-right", "pane-split-down"];

/// A window 1200 points wide with one tab, a shell in it.
fn with_a_shell(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, ws) = kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    (guard, handle, ws)
}

/// Two frames are drawn, as the window draws them between a press and the next key.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A Browser pane alone in a tab of its own, in front, with the keyboard, and the browser at rest: the page says `Open a page`. The browser is first said to be being reached, so
/// that opening the tab does not look for the person's own browser or start one, and then to be at rest, which only changes what the page says.
fn idle_browser(cx: &mut TestAppContext) -> (Scene, PaneId) {
    let (guard, handle, ws) = with_a_shell(cx);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx)))
        .expect("the window is open");
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
    let pane = cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"));
    assert!(cx.update(|cx| ws.read(cx).is_browser_pane(pane)), "the pane in front is the Browser");
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.conn = Conn::Idle;
            cx.notify();
        })
    });
    frames(cx, handle);
    ((guard, handle, ws), pane)
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn (what a head draws is decided by where the pointer is).
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    frames(cx, handle);
}

/// What GPUI says of the picture of a button of a pane's head: `Some(drawn)`, or none where the button has no group to wait for.
fn picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str, pane: PaneId) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from((name, pane))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// Whether GPUI draws a part of a head that has an id of its own: not clear, not hidden, and with a box (`pane_view::seen`).
fn drawn_part(cx: &mut TestAppContext, handle: AnyWindowHandle, id: (&'static str, PaneId)) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("{id:?} is not in the window"))
}

/// Whether the last frame painted a solid fill of the place and the size of `area` (`[x, y, w, h]`, in points): the well that a field is typed in. The platform draws no picture, so
/// this is what the window was given to draw.
fn a_well_is_painted(cx: &mut TestAppContext, handle: AnyWindowHandle, area: [f32; 4]) -> bool {
    cx.update_window(handle, |_, window, _| {
        let scale = window.scale_factor();
        window.painted_quads().iter().any(|quad| {
            let (x, y) = (quad.bounds.origin.x.0 / scale, quad.bounds.origin.y.0 / scale);
            let (w, h) = (quad.bounds.size.width.0 / scale, quad.bounds.size.height.0 / scale);
            quad.background.as_solid().is_some() && (x - area[0]).abs() <= 1.0 && (y - area[1]).abs() <= 1.0 && (w - area[2]).abs() <= 1.0 && (h - area[3]).abs() <= 1.0
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_tools_and_the_buttons_of_every_pane_come_with_the_pointer_on_the_head_as_those_of_a_thread_do(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), pane) = idle_browser(cx);
    let head = kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    let (on, away) = ((head[0] + head[2] / 2.0, head[1] + head[3] / 2.0), (head[0] + head[2] / 2.0, head[1] + head[3] + 150.0));
    // The pointer is in the body of the pane, well under the head: the split buttons, the `...` and Close are there, and not drawn, as they are in the head of a Thread.
    point_at(cx, handle, away);
    for name in BUTTONS {
        assert_eq!(picture(cx, handle, name, pane), Some(false), "{name} waits for the pointer");
    }
    assert!(!drawn_part(cx, handle, ("browser-tools", pane)), "so do the tools that read the page for an agent, which stand in one box that comes and goes with the head");
    assert!(drawn_part(cx, handle, ("pane-drag", pane)), "what the head is for stays: the tile that the pane is picked up by");
    // The pointer comes onto the head: all of it is drawn, and nothing moved to make room.
    let at_rest = kit::spots(cx, handle, "browser-");
    point_at(cx, handle, on);
    for name in BUTTONS {
        assert_eq!(picture(cx, handle, name, pane), Some(true), "{name} is drawn with the pointer on the head");
    }
    assert!(drawn_part(cx, handle, ("browser-tools", pane)), "and the tools");
    let pointed = kit::spots(cx, handle, "browser-");
    for name in ["browser-back", "browser-forward", "browser-reload", "browser-url", "browser-annotate"] {
        assert_eq!(at_rest.get(name), pointed.get(name), "{name} stands where it stood");
    }
    // A pointer that goes away takes them with it again.
    point_at(cx, handle, away);
    assert_eq!(picture(cx, handle, "pane-close", pane), Some(false));
}

#[gpui_kit::test]
fn the_buttons_of_the_page_wear_the_quiet_ink_of_the_frame_and_stand_on_the_grid_of_a_head(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = idle_browser(cx);
    controls::forget_pictures();
    frames(cx, handle);
    let (told, theme) = (controls::pictures_drawn(), cx.update(|cx| ws.read(cx).theme));
    for name in ["browser-back", "browser-forward", "browser-reload"] {
        assert_eq!(told.get(name).copied(), Some((theme.chrome_rest, Some(theme.text_dim))), "{name} wears the ink that the buttons of a head wear at rest: {:?}", told.keys().collect::<Vec<_>>());
    }
    // The first button stands one gap of the head's own grid from the tile, as the name of a Thread does, and not a second gap further in.
    let tile = kit::spots(cx, handle, "pane-head-tile-")[&format!("pane-head-tile-{pane}")];
    let back = kit::spots(cx, handle, "browser-back")["browser-back"];
    let gap = back[0] - (tile[0] + tile[2]);
    let wanted = design::pane_head().gap;
    assert!((gap - wanted).abs() <= 0.5, "the room between the tile and the first button is {gap} points, the head's gap is {wanted}");
}

#[gpui_kit::test]
fn the_address_has_no_frame_at_rest_and_takes_it_while_the_keyboard_is_in_it(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = idle_browser(cx);
    let url = kit::spots(cx, handle, "browser-url")["browser-url"];
    assert!(!a_well_is_painted(cx, handle, url), "the address is quiet text in the head until it is typed in: no well is painted under it");
    kit::click(cx, handle, "browser-", "browser-url");
    frames(cx, handle);
    assert!(cx.update_window(handle, |_, window, cx| ws.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open"), "the keyboard is in the address");
    assert!(a_well_is_painted(cx, handle, url), "and the field takes its frame while it has the keyboard");
}

#[gpui_kit::test]
fn the_page_that_waits_for_an_address_says_its_two_lines_in_the_middle_with_no_picture_over_them(cx: &mut TestAppContext) {
    let ((_guard, handle, _ws), _pane) = idle_browser(cx);
    let said = kit::spots(cx, handle, "state-browser-idle");
    let (block, title, hint) = (said["state-browser-idle"], said["state-browser-idle-title"], said["state-browser-idle-hint"]);
    let (words, page) = ((title[1] + hint[1] + hint[3]) / 2.0, block[1] + block[3] / 2.0);
    assert!((words - page).abs() <= 2.0, "the two lines stand in the middle of the page as the words of a Thread's empty room do: their middle is {words}, the page's is {page}");
}

/// The split buttons of the head are the person's to hide, as those of a Thread's and a Terminal's head are (his A1013a, «надо тоже они настраивались также как и для тредов и
/// терминалов»): a list of hidden pane buttons that names `pane-split-right` takes that one out of the head and leaves `pane-split-down`, `...` and Close.
#[gpui_kit::test]
fn a_split_button_that_the_person_hid_is_not_drawn_in_the_head_of_the_browser_as_in_a_thread(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), pane) = idle_browser(cx);
    let head = kit::spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    let on = (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0);
    point_at(cx, handle, on);
    for name in ["pane-split-right", "pane-split-down"] {
        assert_eq!(picture(cx, handle, name, pane), Some(true), "{name} is drawn with the pointer on the head while the file hides nothing");
    }
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.config.pane_buttons_hidden = Some(vec!["pane-split-right".to_string()]);
            cx.notify();
        })
    });
    point_at(cx, handle, on);
    assert_eq!(picture(cx, handle, "pane-split-right", pane), None, "Split right is hidden, so it is not in the head at all");
    for name in ["pane-split-down", "pane-move", "pane-close"] {
        assert_eq!(picture(cx, handle, name, pane), Some(true), "{name} is not on the list and stays");
    }
}
