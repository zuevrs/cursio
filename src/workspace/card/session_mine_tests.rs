//! The groups that a person makes in the Sessions list, through the real input path: a group made from the menu of a row and named in its head, a session
//! moved into a group that is there and out of it, a row let go over a head, and what the menu of a head does (Rename, Ungroup all, a place up or down).
//! The file the groups are kept in is tested with its code (`session_marks`); these say that the window does what the file says.

use super::session_archive_tests::{described, line_of, panel, point_at, settle};
use super::session_grouping_tests::four;
use super::session_keys_tests::press_key;
use super::*;
use crate::workspace::popover_kit::{click, drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// The marks of the windows of a test, in a file of its own while it lives. A group is one list for the whole file and not a mark for each session under a key of its
/// own, and the window tests of the process share one file that every window reads: a group made in the shared file is a head in the list of every other test.
struct OwnMarks(std::path::PathBuf);

impl OwnMarks {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("cursio-marks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        session_marks::use_file_in_tests(Some(dir.join(session_marks::FILE)));
        OwnMarks(dir)
    }
}

impl Drop for OwnMarks {
    fn drop(&mut self) {
        session_marks::use_file_in_tests(None);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The menu of the row at `ix` opened with the pointer on it and a press of its dots.
fn open_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, ix: usize) -> Vec<String> {
    point_at(cx, handle, &format!("session-earlier-{ix}"));
    click(cx, handle, "session-", &format!("session-menu-{ix}"));
    cx.executor().run_until_parked();
    drawn(cx, handle, "session-menu-")
}

/// What is typed in the field that a name is written in, and Return.
fn name_it(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.naming_field_here().expect("a field is open for the name");
        field.update(cx, |field, cx| field.preset(text, window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    press_key(cx, handle, "enter");
    settle(cx, handle);
}

/// A group of the person's called `name`, made from the menu of the row at `ix`: the session of that row is in it.
fn make_group(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, ix: usize, name: &str) {
    open_menu(cx, handle, ix);
    click(cx, handle, "session-menu-", "session-menu-move-new");
    settle(cx, handle);
    name_it(cx, handle, view, name);
}

#[gpui_kit::test]
fn a_group_made_from_the_menu_of_a_row_holds_that_session_and_its_head_has_the_name_that_was_typed(cx: &mut TestAppContext) {
    let _marks = OwnMarks::new("mine-new");
    let (_guard, handle, view) = panel(cx, 244.0, four("mine-new"));
    settle(cx, handle);
    assert!(drawn(cx, handle, "session-group-head-").is_empty(), "no group, no head");
    let lines = open_menu(cx, handle, 1);
    assert!(lines.iter().any(|name| name == "session-menu-move-new"), "the menu offers a new group: {lines:?}");
    assert!(!lines.iter().any(|name| name == "session-menu-move-out"), "no group is there to take the row out of: {lines:?}");
    click(cx, handle, "session-menu-", "session-menu-move-new");
    settle(cx, handle);
    // The head is there with the field of its name, and the session is under it.
    assert!(!drawn(cx, handle, "session-naming-field").is_empty(), "the name is typed in the head");
    name_it(cx, handle, &view, "Parser work");
    let out = described(cx, &view);
    assert!(out.contains("\"Parser work\" 1 rows, open"), "{out}");
    assert!(line_of(&out, "Write the changelog").contains("group \"Parser work\""), "the session of the row is in it: {out}");
    // Every row is under a head once there is one: the group of the person's, and the rest under their own.
    assert_eq!(drawn(cx, handle, "session-group-head-"), ["session-group-head-0", "session-group-head-1"]);
    assert!(out.contains("sessions group 1: rest \"Ungrouped\" 3 rows, open"), "{out}");
}

#[gpui_kit::test]
fn a_session_moves_into_a_group_that_is_there_and_out_of_it_with_the_lines_of_its_menu(cx: &mut TestAppContext) {
    let _marks = OwnMarks::new("mine-move");
    let (_guard, handle, view) = panel(cx, 244.0, four("mine-move"));
    settle(cx, handle);
    make_group(cx, handle, &view, 1, "Parser work");
    // The group stands first, and its session is the first row: the row of another session is the third one drawn.
    let lines = open_menu(cx, handle, 2);
    assert!(lines.iter().any(|name| name == "session-menu-move-0") && lines.iter().any(|name| name == "session-menu-move-new"), "the group and a new one: {lines:?}");
    assert!(!lines.iter().any(|name| name == "session-menu-move-out"), "this session is in none: {lines:?}");
    click(cx, handle, "session-menu-", "session-menu-move-0");
    settle(cx, handle);
    let out = described(cx, &view);
    assert!(out.contains("\"Parser work\" 2 rows, open"), "{out}");
    assert!(out.contains("sessions group 1: rest \"Ungrouped\" 2 rows, open"), "{out}");

    // A session of the group can be taken out of it: its menu says so, and the group is left with one.
    let lines = open_menu(cx, handle, 0);
    assert!(lines.iter().any(|name| name == "session-menu-move-out"), "a member can leave: {lines:?}");
    click(cx, handle, "session-menu-", "session-menu-move-out");
    settle(cx, handle);
    let out = described(cx, &view);
    assert!(out.contains("\"Parser work\" 1 rows, open") && out.contains("sessions group 1: rest \"Ungrouped\" 3 rows, open"), "{out}");
}

#[gpui_kit::test]
fn the_menu_of_a_head_renames_the_group_and_ungroup_all_gives_its_sessions_back_to_the_list(cx: &mut TestAppContext) {
    let _marks = OwnMarks::new("mine-menu");
    let (_guard, handle, view) = panel(cx, 244.0, four("mine-menu"));
    settle(cx, handle);
    make_group(cx, handle, &view, 0, "Parser work");
    click(cx, handle, "session-group-head-", "session-group-menu-0");
    let lines = drawn(cx, handle, "session-group-do-");
    assert_eq!(lines, ["session-group-do-down", "session-group-do-rename", "session-group-do-ungroup", "session-group-do-up"], "what a group of the person's can do");
    click(cx, handle, "session-group-do-", "session-group-do-rename");
    settle(cx, handle);
    name_it(cx, handle, &view, "Cache work");
    let out = described(cx, &view);
    assert!(out.contains("\"Cache work\" 1 rows, open"), "{out}");

    click(cx, handle, "session-group-head-", "session-group-menu-0");
    click(cx, handle, "session-group-do-", "session-group-do-ungroup");
    settle(cx, handle);
    let out = described(cx, &view);
    assert!(drawn(cx, handle, "session-group-head-").is_empty(), "no group is left, so no head: {out}");
    assert!(!out.contains("group \"") && !out.contains("sessions group"), "{out}");
    assert_eq!(drawn(cx, handle, "session-earlier-").len(), 4, "all four rows are in the list again");
}

/// The pointer goes to a place with the button down (or without), and a frame is drawn there.
fn pointer(cx: &mut TestAppContext, handle: AnyWindowHandle, input: gpui_kit::PlatformInput) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(input, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn middle(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> (f32, f32) {
    let all = spots(cx, handle, prefix);
    let [x, y, w, h] = *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()));
    (x + w / 2.0, y + h / 2.0)
}

#[gpui_kit::test]
fn a_row_let_go_over_the_head_of_a_group_joins_it(cx: &mut TestAppContext) {
    let _marks = OwnMarks::new("mine-drop");
    let (_guard, handle, view) = panel(cx, 244.0, four("mine-drop"));
    settle(cx, handle);
    make_group(cx, handle, &view, 1, "Parser work");
    // The third row drawn is "Add the cache": it is taken and carried to the head of the group.
    let from = middle(cx, handle, "session-earlier-", "session-earlier-2");
    let at = |(x, y): (f32, f32)| gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(from), modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
    pointer(cx, handle, gpui_kit::PlatformInput::MouseDown(down));
    for step in [(6.0, 6.0), (9.0, 9.0)] {
        let moved = gpui_kit::MouseMoveEvent { position: at((from.0 + step.0, from.1 + step.1)), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: gpui_kit::Modifiers::none() };
        pointer(cx, handle, gpui_kit::PlatformInput::MouseMove(moved));
    }
    let head = middle(cx, handle, "session-group-head-", "session-group-head-0");
    let moved = gpui_kit::MouseMoveEvent { position: at(head), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: gpui_kit::Modifiers::none() };
    pointer(cx, handle, gpui_kit::PlatformInput::MouseMove(moved));
    let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at(head), modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    pointer(cx, handle, gpui_kit::PlatformInput::MouseUp(up));
    cx.run_until_parked();
    settle(cx, handle);
    let out = described(cx, &view);
    assert!(out.contains("\"Parser work\" 2 rows, open"), "{out}");
    assert!(line_of(&out, "Add the cache").contains("group \"Parser work\""), "the row that was let go is in the group: {out}");
}
