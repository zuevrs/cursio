//! The copy of an open folder at the top of the Files tree (b5188), pressed: the folder is shut and the list comes back to the folder's own row, and not to the place where it stood, which shows rows that were
//! never near it once the rows under the copy are gone. The window is GPUI's test platform: the list is scrolled as a turn of the wheel does it, by the offset of its scroll handle, and the copy is
//! pressed where the frame drew it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, size};
use std::sync::atomic::{AtomicU64, Ordering};

/// A folder of its own with `big` in it, sixty files long, and forty files after it: `big` is the first row, and the rows are more than a panel of 700 points shows.
fn project() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("cursio-files-fold-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("big")).unwrap();
    for n in 0..60 {
        std::fs::write(dir.join("big").join(format!("f{n:02}.rs")), "x\n").unwrap();
    }
    for n in 0..40 {
        std::fs::write(dir.join(format!("g{n:02}.txt")), "x\n").unwrap();
    }
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

/// The window is drawn until it stands still.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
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

/// How far the list is scrolled: zero at the top, less than zero below it.
fn offset(cx: &mut TestAppContext, view: &Entity<Workspace>) -> f32 {
    view.read_with(cx, |ws, cx| {
        let list = ws.files.list.as_ref().expect("the list of the files is made");
        f32::from(list.read(cx).scroll_handle().0.borrow().base_handle.offset().y)
    })
}

#[gpui_kit::test]
fn the_press_of_the_copy_of_a_folder_at_the_top_shuts_it_and_brings_the_list_back_to_the_row_of_the_folder(cx: &mut TestAppContext) {
    let dir = project();
    let place = dir.clone();
    let (_guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        ws.panes[&1].terminal.update(cx, |terminal, _| terminal.cwd = Some(place.clone()));
        ws.files.open = true;
        ws.focus_current(window, cx);
        ws
    });
    frames(cx, handle);
    view.update(cx, |ws, cx| {
        ws.files.tree.as_mut().expect("the tree of the folder is made").toggle(&dir.join("big"));
        ws.sync_files_list(cx);
    });
    frames(cx, handle);
    // Twenty rows down, in the files of `big`: the folder is above the top of the list, and its copy sticks there.
    let pitch = f32::from(crate::scale::px(crate::files_list::row_height()));
    view.read_with(cx, |ws, cx| {
        let list = ws.files.list.as_ref().expect("the list of the files is made");
        list.read(cx).scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-20.0 * pitch)));
    });
    frames(cx, handle);
    assert!(offset(cx, &view) < -10.0 * pitch, "the list is down in the rows of `big`");
    click(cx, handle, "files-sticky-", "files-sticky-big");
    frames(cx, handle);
    view.read_with(cx, |ws, _| assert!(!ws.files.tree.as_ref().expect("the tree").is_open(&dir.join("big")), "the press of the copy shut the folder"));
    let at = offset(cx, &view);
    assert!(at > -1.0, "the list is at the row of the folder, which is the first: {at} (it was twenty rows down)");
    let picked = view.read_with(cx, |ws, cx| ws.files.list.as_ref().expect("the list of the files is made").read(cx).selected_index());
    assert_eq!(picked, Some(0), "the row of the folder is picked, as a press of the row itself picks it");
    let _ = std::fs::remove_dir_all(&dir);
}
