//! The tree of the files as a Tab that is left and comes back finds it (b5193, Cursor's `getRememberedScrollTop`): its folders as open as they were and its list scrolled as far as it was. The windows are
//! GPUI's test platform: the Tabs are two folders of their own, each pane stands in one, and the list is scrolled as a turn of the wheel does it, by the offset of its scroll handle.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, window};
use super::*;
use crate::config::TabsLayout;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, size};
use std::sync::atomic::{AtomicU64, Ordering};

/// A folder of its own with `big` in it, sixty files long and the first folder, sixty more folders after it and forty files: more than a panel of 700 points shows.
fn project(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("cursio-files-memory-{tag}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("big")).unwrap();
    // A repository of its own, so that a pane in one of its folders is in this project and its tree is this one (and not the tree of that folder).
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    for n in 0..60 {
        std::fs::write(dir.join("big").join(format!("f{n:02}.rs")), "x\n").unwrap();
    }
    for n in 0..60 {
        std::fs::create_dir_all(dir.join(format!("d{n:02}"))).unwrap();
    }
    for n in 0..40 {
        std::fs::write(dir.join(format!("g{n:02}.txt")), "x\n").unwrap();
    }
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

struct Scene {
    _guard: probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with two Tabs of one pane each, the first in `first` and the second in `second`, the first in front and the panel open on its files.
fn scene(cx: &mut TestAppContext, first: &Path, second: &Path) -> Scene {
    let places = [first.to_path_buf(), second.to_path_buf()];
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        for (ix, at) in places.iter().enumerate() {
            let pane = ix as u32 + 1;
            tab_of(&mut ws, &[pane], &format!("tab {pane}"), window, cx);
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(at.clone()));
        }
        ws.files.open = true;
        ws.focus_current(window, cx);
        ws
    });
    let scene = Scene { _guard: guard, handle, view };
    frames(cx, &scene);
    scene
}

/// The window is drawn until it stands still.
fn frames(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..3 {
        cx.update_window(scene.handle, |_, window, cx| {
            window.resize(size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.executor().advance_clock(std::time::Duration::from_millis(400));
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
    }
}

/// The folder the tree of the files is of.
fn root(cx: &mut TestAppContext, scene: &Scene) -> Option<PathBuf> {
    scene.view.read_with(cx, |ws, _| ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()))
}

/// How far the list is scrolled: zero at the top, less than zero below it.
fn offset(cx: &mut TestAppContext, scene: &Scene) -> f32 {
    scene.view.read_with(cx, |ws, cx| {
        let list = ws.files.list.as_ref().expect("the list of the files is made");
        f32::from(list.read(cx).scroll_handle().0.borrow().base_handle.offset().y)
    })
}

/// The list is scrolled `down` points, as the wheel does it.
fn scroll(cx: &mut TestAppContext, scene: &Scene, down: f32) {
    scene.view.read_with(cx, |ws, cx| {
        let list = ws.files.list.as_ref().expect("the list of the files is made");
        list.read(cx).scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down)));
    });
    frames(cx, scene);
}

fn go_to_tab(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    click(cx, scene.handle, "tab-", &format!("tab-{ix}"));
    frames(cx, scene);
    assert_eq!(scene.view.read_with(cx, |ws, _| ws.active), ix, "the click on tab-{ix} brings its tab to the front");
}

#[gpui_kit::test]
fn a_tab_that_comes_back_finds_its_tree_with_its_folders_open_and_its_list_where_it_was_scrolled(cx: &mut TestAppContext) {
    let (first, second) = (project("first"), project("second"));
    let scene = scene(cx, &first, &second);
    assert_eq!(root(cx, &scene), Some(first.clone()), "the panel follows the pane in front");
    // The first Tab has `big` open and its list scrolled well down.
    scene.view.update(cx, |ws, cx| {
        ws.files.tree.as_mut().expect("the tree").toggle(&first.join("big"));
        ws.sync_files_list(cx);
    });
    frames(cx, &scene);
    scroll(cx, &scene, 900.0);
    let was = offset(cx, &scene);
    assert!(was < -800.0, "the list is down in the rows of `big`: {was}");
    // The second Tab has a tree of its own, with nothing open and its list at the top.
    go_to_tab(cx, &scene, 1);
    assert_eq!(root(cx, &scene), Some(second.clone()));
    assert!(offset(cx, &scene) > -1.0, "the other folder's list is at its top");
    scene.view.read_with(cx, |ws, _| assert!(!ws.files.tree.as_ref().expect("the tree").is_open(&second.join("big"))));
    // Back in the first: `big` is open as it was and the list is where it was left.
    go_to_tab(cx, &scene, 0);
    assert_eq!(root(cx, &scene), Some(first.clone()));
    scene.view.read_with(cx, |ws, _| assert!(ws.files.tree.as_ref().expect("the tree").is_open(&first.join("big")), "the folder that was open is open"));
    let now = offset(cx, &scene);
    assert!((now - was).abs() < 1.0, "the list is where it was left: {was} then, {now} now");
}

#[gpui_kit::test]
fn a_folder_that_was_never_left_scrolled_shows_the_folder_of_the_pane_as_it_always_did(cx: &mut TestAppContext) {
    let (first, second) = (project("never-first"), project("never-second"));
    let scene = scene(cx, &first, &second);
    // The pane of the second Tab is in the last of the sixty folders: its row is far down, and the list is taken to it the first time that Tab is in front.
    let deep = second.join("d59");
    scene.view.update(cx, |ws, cx| {
        let pane = ws.tabs[1].focused;
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(deep.clone()));
    });
    go_to_tab(cx, &scene, 1);
    scene.view.read_with(cx, |ws, _| {
        let line = ws.files.tree.as_ref().expect("the tree").line_of(&deep);
        assert!(line.is_some_and(|line| line > 50), "the row of the folder of the pane is far down: {line:?}");
    });
    let at = offset(cx, &scene);
    assert!(at < -500.0, "the list was taken down to it: {at}");
}

#[gpui_kit::test]
fn a_tab_that_comes_back_to_a_tree_that_was_made_again_has_its_list_at_the_top_and_not_where_the_other_tree_was_scrolled(cx: &mut TestAppContext) {
    let (first, second) = (project("again-first"), project("again-second"));
    let scene = scene(cx, &first, &second);
    assert_eq!(root(cx, &scene), Some(first.clone()), "the panel follows the pane in front");
    // The first Tab has `big` open and its list scrolled well down.
    scene.view.update(cx, |ws, cx| {
        ws.files.tree.as_mut().expect("the tree").toggle(&first.join("big"));
        ws.sync_files_list(cx);
    });
    frames(cx, &scene);
    scroll(cx, &scene, 900.0);
    let was = offset(cx, &scene);
    assert!(was < -800.0, "the list is down in the rows of `big`: {was}");
    go_to_tab(cx, &scene, 1);
    assert_eq!(root(cx, &scene), Some(second.clone()));
    // While the other Tab is in front the key that says whether what the ignore files leave out is listed is turned the other way: the tree that was left was made with the choice that was, and the
    // panel does not give it back (`TreeMemory::take_tree`), so the first Tab has a tree that is made again.
    scene.view.update(cx, |ws, _| ws.config.show_ignored_files = !ws.config.show_ignored_files);
    go_to_tab(cx, &scene, 0);
    assert_eq!(root(cx, &scene), Some(first.clone()));
    scene.view.read_with(cx, |ws, _| assert!(!ws.files.tree.as_ref().expect("the tree").is_open(&first.join("big")), "the tree was made again, with its folders shut"));
    // Its list is at the top: the place that was kept was of the rows of the tree that was let go of, and none of them is here.
    let now = offset(cx, &scene);
    assert!(now > -1.0, "the list of a tree that was made again is at its top, not where the other one was left: {was} then, {now} now");
}
