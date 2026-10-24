//! The whole window drawn at sizes that no screen has: nothing at all, half a point, a point, ten, and a thousand times the usual, at both
//! ends of the interface scale and of the text size. How a narrow window LOOKS is the owner's to judge (the 700 pt rule and the faults
//! at 200 to 400 points stay as they are); that it never PANICS is not: a division by the room that is left, a subtraction of more than
//! there is, a `clamp` whose least is over its most, a grid of no columns, a range that ends before it begins. The windows are GPUI's test
//! platform, which draws the real views, and the panes are stand-ins that no server knows.

use super::door_tests::{quiet_workspace, tab_of};
use super::overview::ViewMode;
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{Density, TabsLayout, UiScale};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A folder that need not exist: nothing here goes back to a session.
const ROOT: &str = "/tmp/hostile-size-tests";

/// Width and height in points. The last is a person's window, to see that the window comes whole out of the others.
const SIZES: [(f32, f32); 13] = [
    (0.0, 0.0),
    (0.5, 0.5),
    (1.0, 1.0),
    (10.0, 10.0),
    (0.0, 700.0),
    (1000.0, 0.0),
    (1.0, 10_000.0),
    (10_000.0, 1.0),
    (10_000.0, 10_000.0),
    (120.0, 90.0),
    (200.0, 200.0),
    (480.0, 300.0),
    (1280.0, 800.0),
];

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A session of Claude Code that was last at work `minutes` ago.
fn past(n: u64) -> crate::sessions::Past {
    crate::sessions::Past {
        product: crate::sessions::Product::Claude,
        id: format!("hostile-size-{n}"),
        title: format!("Session number {n} with a title that is a little long to see how it is cut"),
        cwd: PathBuf::from(ROOT),
        at: std::time::SystemTime::now() - Duration::from_secs(60 * n),
        file: None,
        named: false,
        archived: false,
    }
}

/// A window of three tabs (a row of three panes, one pane, a row of two), in the strip or in the list at the left, and the panels beside
/// the panes shut or both open with a list of sessions in the one at the left.
fn open(cx: &mut TestAppContext, layout: TabsLayout, panels: bool) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        tab_of(&mut ws, &[1, 2, 3], "main", window, cx);
        tab_of(&mut ws, &[4], "side", window, cx);
        tab_of(&mut ws, &[5, 6], "pair", window, cx);
        ws.active = 0;
        ws.config.tabs = layout;
        if panels {
            ws.files.following = ws.current_directory(cx);
            let root = PathBuf::from(ROOT);
            ws.files.tree = Some(files::Tree::far(root.clone()));
            ws.files.sessions.open = true;
            ws.files.open = true;
            ws.files.card.set_test_earlier(root, (0..40).map(past).collect());
        }
        ws
    })
}

/// The window made this size and drawn, with the time that things take to ease in let go by.
fn draw_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (width, height): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
        // The test platform keeps the size as given, so what is drawn here is the window at that size and not at some size it was held to.
        assert_eq!(window.viewport_size(), gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)), "the window is as big as it was made");
    })
    .expect("the window is open");
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Every size, one after the other, and a frame drawn at each. A panic is the failure; what the frames hold is not looked at.
fn sweep(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for size in SIZES {
        draw_at(cx, handle, size);
    }
}

/// The window has come whole out of the sizes: it draws its controls again.
fn still_draws(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    draw_at(cx, handle, (1280.0, 800.0));
    assert!(!spots(cx, handle, "").is_empty(), "the window draws controls at 1280 by 800 after the other sizes");
}

#[gpui_kit::test]
fn the_window_with_its_tabs_and_panes_draws_at_every_size(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = open(cx, TabsLayout::Horizontal, false);
    sweep(cx, handle);
    still_draws(cx, handle);
}

#[gpui_kit::test]
fn the_list_of_tabs_and_the_two_panels_draw_at_every_size(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Vertical, true);
    for shown in [card::View::Sessions, card::View::Files, card::View::Changes] {
        cx.update(|cx| view.update(cx, |ws, cx| {
            ws.files.card.view = shown;
            cx.notify();
        }));
        sweep(cx, handle);
    }
    still_draws(cx, handle);
}

#[gpui_kit::test]
fn every_way_of_seeing_all_the_tabs_draws_at_every_size(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, view) = open(cx, layout, false);
        for mode in [ViewMode::Grid, ViewMode::Board, ViewMode::List, ViewMode::Timeline] {
            cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_overview_in(mode, window, cx))).expect("the window is open");
            sweep(cx, handle);
            cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.toggle_overview(window, cx))).expect("the window is open");
        }
        still_draws(cx, handle);
    }
}

#[gpui_kit::test]
fn a_zoomed_pane_and_the_search_of_tabs_draw_at_every_size(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, false);
    cx.update(|cx| view.update(cx, |ws, cx| {
        ws.tabs[0].zoomed = Some(2);
        cx.notify();
    }));
    sweep(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_tabs(window, cx))).expect("the window is open");
    sweep(cx, handle);
    still_draws(cx, handle);
}

/// A Thread in the first pane that has what a Thread is made of, and a few things that are long.
fn a_thread_in(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    use crate::chat::Event;
    let long = "x".repeat(300);
    let events = vec![
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: ROOT.into(), ready: true, session: Some("hostile-size-thread".into()) },
        Event::User { text: format!("fix {long}"), queued: false, files: Vec::new() },
        Event::Said {
            text: format!(
                "# A heading\n\nProse with `code` and a word that has no break: {long}\n\n- one\n- two\n  - nested\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {{ println!(\"{{}}\", 1); }}\n```\n"
            ),
            fresh: true,
        },
        Event::Thought { text: "thinking about it".into() },
        Event::ToolBegan { id: "t1".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t1".into(), title: "Read src/main.rs".into(), ok: true, details: Vec::new(), stopped: false },
        Event::Said { text: "Done.".into(), fresh: true },
    ];
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_thread_draws_at_every_size_at_both_ends_of_the_interface_scale_and_of_the_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Vertical, true);
    a_thread_in(cx, &view, 1);
    for (percent, density) in [(UiScale::LEAST, Density::Compact), (UiScale::MOST, Density::Comfortable), (UiScale::WHOLE, Density::Comfortable)] {
        crate::scale::set(UiScale(percent), density);
        // The text of the panes at its smallest, then its biggest (each step is a point), then where it began.
        for command in [Command::Smaller, Command::Bigger, Command::ActualSize] {
            let steps = if command == Command::ActualSize { 1 } else { 30 };
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |ws, cx| {
                    for _ in 0..steps {
                        ws.run_command(command, window, cx);
                    }
                })
            })
            .expect("the window is open");
            for size in SIZES {
                draw_at(cx, handle, size);
            }
        }
    }
    crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
    still_draws(cx, handle);
}
