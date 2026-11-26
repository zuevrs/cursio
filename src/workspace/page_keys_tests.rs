//! The keys of the window after the panel beside the panes has been used with the mouse (`b568`). `build100_g3` found that `Cmd-T` did
//! nothing after an edge drag and a click on `Changes`, until a pane was clicked: the keyboard stood on a part of the panel that the next frame
//! no longer drew, and a window whose keyboard is on a handle that nothing draws has no path for it, so every key of the window is dead. A window
//! that is in front gives the keyboard back to the pane in front when it has been nowhere for two frames in a row (`keys_kept`), and a window that
//! is behind is not looked after (it has no keyboard to lose): a script that does not say `active yes` meets the second, a person the first. These
//! tests are the person's: the window is told that it is in front (`notify::pretend_active`) and some frames go by, as they do between a click and
//! the next key. The windows are GPUI's test platform and the session is closed; every move is a click, a key or a drag through the real input path.

use super::door_tests::{quiet_workspace, tab_of};
use super::model_walk_tests::saved_tab;
use super::panel_keys_tests::setup_changes;
use super::popover_kit::{click, spots, window};
use super::*;
use crate::config::{NodeState, PanelState};
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, point, px, size};
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

fn folder(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("cursio-page-keys-{tag}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("a.txt"), "a\n").unwrap();
    fs::write(dir.join("src/a.rs"), "pub fn a() {}\n").unwrap();
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

struct Scene {
    _guard: probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// Frames go by, as they do between a click and the next key of a person: the net under the keyboard looks at it once for each.
fn frames(cx: &mut TestAppContext, scene: &Scene, count: usize) {
    for _ in 0..count {
        cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        cx.run_until_parked();
    }
}

/// The window of 1200 by 700 points drawn until it stands still.
fn settle(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| {
        window.resize(size(px(1200.0), px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().advance_clock(Duration::from_millis(400));
    crate::widgets::advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window with one tab, made by hand, and the panel at the right open.
fn scene(cx: &mut TestAppContext, dir: &Path) -> Scene {
    let at = dir.to_path_buf();
    crate::notify::pretend_active(Some(true));
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.panes[&1].terminal.update(cx, |terminal, _| terminal.cwd = Some(at.clone()));
        ws.files.following = Some(at.clone());
        setup_changes(&mut ws, &at);
        ws.files.open = true;
        ws.focus_current(window, cx);
        ws
    });
    let scene = Scene { _guard: guard, handle, view };
    settle(cx, &scene);
    scene
}

/// The same window, but its tab comes from a saved layout of a server that is gone (the window after a restart of the machine): the
/// panes are made again, and the keyboard is given to the one that was in front, as `restore` does.
fn restored_scene(cx: &mut TestAppContext, dir: &Path) -> Scene {
    let at = dir.to_path_buf();
    let mut tab = saved_tab(NodeState::Leaf { pane: 30, cwd: Some(at.display().to_string()) }, 30);
    tab.name = Some("restored".to_string());
    tab.panel = Some(PanelState { width: Some(380.0), ratio: None, page: None });
    let state = State { server_id: 999_999, active: 0, tabs: vec![tab], files: true, ..State::default() };
    crate::notify::pretend_active(Some(true));
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        let pane = ws.tabs[0].root.leaves()[0];
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(at.clone()));
        ws.files.following = Some(at.clone());
        setup_changes(&mut ws, &at);
        ws.files.open = true;
        ws.focus_current(window, cx);
        ws
    });
    let scene = Scene { _guard: guard, handle, view };
    settle(cx, &scene);
    scene
}

fn tabs(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.view.read_with(cx, |ws, _| ws.tabs.len())
}

/// The edge of the panel is taken and moved `by` points (to the left is wider), with the pointer.
fn drag_edge(cx: &mut TestAppContext, scene: &Scene, by: f32) {
    spots(cx, scene.handle, "files-");
    let (x, y) = probe::centre("files-edge").unwrap_or_else(|| panic!("the edge of the panel is drawn; seen:\n{}", probe::all()));
    cx.update_window(scene.handle, |_, window, cx| window.drag(point(px(x), px(y)), point(px(x + by), px(y)), cx)).expect("the window is open");
    cx.run_until_parked();
    // The panel eases to its new width for about 200 ms of the clock: what is clicked next is where it stands then, not where it was on the way.
    settle(cx, scene);
}

/// A key is pressed as a person presses it and the frame that follows is drawn.
fn press(cx: &mut TestAppContext, scene: &Scene, keys: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The stop of the Tab key that has the keyboard, if one does.
fn stop(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    cx.update_window(scene.handle, |_, window, _| controls::stop_here(window)).expect("the window is open")
}

/// What the keyboard's path through the window holds: empty when the keyboard is on a handle that is not in the frame.
fn path(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update_window(scene.handle, |_, window, _| window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" "))
        .expect("the window is open")
}

/// `Cmd-T` opens a tab, and says where the keyboard was if it did not.
fn new_tab_opens(cx: &mut TestAppContext, scene: &Scene, when: &str) {
    frames(cx, scene, 6);
    let before = tabs(cx, scene);
    press(cx, scene, "cmd-t");
    let (stop, path) = (stop(cx, scene), path(cx, scene));
    assert_eq!(tabs(cx, scene), before + 1, "Cmd-T opens a tab {when}; the keyboard was on {stop:?}, its path [{path}]");
}

#[gpui_kit::test]
fn cmd_t_opens_a_tab_after_an_edge_drag_and_a_click_on_changes(cx: &mut TestAppContext) {
    let dir = folder("edge-changes");
    let scene = scene(cx, &dir);
    drag_edge(cx, &scene, -90.0);
    click(cx, scene.handle, "card-", "card-changes");
    assert_eq!(scene.view.read_with(cx, |ws, _| ws.files.card.view), card::View::Changes, "the click turned the page");
    new_tab_opens(cx, &scene, "after an edge drag and a click on Changes");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn cmd_t_opens_a_tab_after_the_keyboard_was_in_the_files_and_the_page_was_turned(cx: &mut TestAppContext) {
    let dir = folder("tree-changes");
    let scene = scene(cx, &dir);
    press(cx, &scene, "cmd-alt-f");
    assert_eq!(stop(cx, &scene).as_deref(), Some("files-tree"), "the keyboard is in the files");
    click(cx, scene.handle, "card-", "card-changes");
    assert_eq!(scene.view.read_with(cx, |ws, _| ws.files.card.view), card::View::Changes, "the click turned the page");
    new_tab_opens(cx, &scene, "after the page that had the keyboard was turned");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn cmd_t_opens_a_tab_in_a_window_that_was_restored_and_after_its_panel_was_used(cx: &mut TestAppContext) {
    let dir = folder("restored");
    let scene = restored_scene(cx, &dir);
    new_tab_opens(cx, &scene, "in a restored window, before anything was clicked");
    // And the same moves as in the window that was made by hand.
    press(cx, &scene, "cmd-alt-f");
    drag_edge(cx, &scene, -60.0);
    click(cx, scene.handle, "card-", "card-changes");
    new_tab_opens(cx, &scene, "in a restored window, after its panel was used");
    let _ = fs::remove_dir_all(&dir);
}
