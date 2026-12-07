//! The three dots in the head of a change (`menu_button`): the menu of the file, the one a row of the Changes list has on its right button, for an overlay
//! that has the room. The room is pinned on numbers (the head must never hold more than the overlay is wide, so that the way to close is not pushed out of
//! it), and the dots in a window of GPUI's test platform: a folder of the test's own with real git, the change in the panel, the dots pressed as the
//! mouse presses them.

use super::more_tests::{open, press_on, project, scene};
use super::*;
use crate::workspace::popover_kit::drawn;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

#[test]
fn the_three_dots_come_from_700_points_and_only_for_a_change_that_is_shown() {
    assert!(!Parts::of(699.0, true, false, false).menu);
    assert!(Parts::of(700.0, true, false, false).menu);
    assert!(Parts::of(1600.0, true, true, true).menu);
    assert!(!Parts::of(1600.0, false, true, true).menu, "no change shown, no file to make a menu for");
    assert!(!Parts::of(320.0, true, true, false).menu);
}

#[test]
fn the_dots_take_their_room_from_the_path_and_from_nothing_else() {
    let counts = diff::Count { added: 12, removed: 3, binary: false };
    let bare = Parts { toggle: true, steps: true, ..Parts::default() };
    let with = Parts { menu: true, ..bare };
    assert_eq!(head_taken(Some(&counts), with) - head_taken(Some(&counts), bare), MENU_ROOM);
    assert!(path_room(900.0, Some(&counts), with) < path_room(900.0, Some(&counts), bare));
}

#[test]
fn the_head_with_the_dots_still_holds_the_way_to_close_at_every_width_around_where_they_come() {
    // Everything that can be in the head at the widest it can be, with the counts of a big change: the least that the path has, and the rest, fit in
    // the width at every point from before the dots to well after them.
    let counts = diff::Count { added: 1_234, removed: 5_678, binary: false };
    let least = 6.0 * TITLE * 0.6;
    for width in 600..=800 {
        let width = width as f32;
        let parts = Parts::of(width, true, true, head_room(width).hint);
        assert!(head_taken(Some(&counts), parts) + least <= width, "{width}: {parts:?}");
    }
}

#[gpui_kit::test]
fn the_dots_are_in_the_head_of_a_change_that_has_the_room_and_open_the_menu_of_the_file(cx: &mut TestAppContext) {
    let project = project("menu", 200, &[50]);
    let scene = scene(cx, project.path(), false);
    // A window wide enough for the change to have 700 points: the panel is half of the room (992 of 2000 points) and the list takes 260 of it, so the change beside it is 731 wide.
    cx.update_window(scene.handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(2000.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(drawn(cx, scene.handle, "peek-menu"), ["peek-menu"]);
    assert!(!cx.update(|cx| scene.workspace.read(cx).files_menu.is_some()), "no menu is open before the dots are pressed");
    press_on(cx, &scene, "peek-menu", "peek-menu");
    assert!(cx.update(|cx| scene.workspace.read(cx).files_menu.is_some()), "the menu of the file is open");
}
