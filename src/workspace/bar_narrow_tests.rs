use super::*;

/// The widths at which the bar's right side gives a part up, in a window with the tabs along the top at 1x: the traffic lights' room
/// (88), the sessions' toggle (32), the layout button (32, in a window of 480 and up: `layout_button_drawn`), the list of tabs (48), the
/// plus (32) and the gap beyond the free space (8) stand to the left, so the room is the window less 240 (less 208 under 480, where the
/// button is not drawn). They are the widths at which the buttons, laid out as the bar lays them, end 12 points from the edge (the
/// control dumps of the 300, 360 and 440 windows say so, and those have no layout button). The numbers are written out so that a move of
/// a threshold is a change of this test.
///
/// Mended to the new fact when the layout button came (`tab_layout_button`, the owner's lift of 2026-10-24): the strip had 32 points less,
/// so the project's chip, which stayed down to a window of 490, went under 522. Mended again when the two split buttons came (`t1`,
/// `build65`): they take 56 points more before the chip, so the chip now goes under 578, and the least window the app opens (560) no longer
/// has it (the pane's head and the Sessions panel say the project); the buttons go next, under 436 (and are not drawn under 480 at all,
/// where the layout button is not), then the new task, the door and the files' button at the widths they went at.
#[test]
fn the_bar_gives_up_the_project_then_the_split_buttons_then_the_new_task_and_the_door_then_the_files_as_the_window_narrows() {
    let room = |window: f32| {
        let layout_button = if layout_button_drawn(window) { 32.0 } else { 0.0 };
        window - (88.0 + 32.0 + layout_button + 48.0 + 32.0 + 8.0)
    };
    // From 578 up, nothing is given up.
    for window in [900.0, 640.0, 600.0, 578.0] {
        assert_eq!(bar_keeps(room(window)), Keeps { project: true, splits: true, tasks: true, files: true }, "{window}");
    }
    // Under 578 the project's chip goes, and with it from the least window (560) the first thing the bar gave up; the rest stays down to 436.
    // Under 480 the layout button is not drawn, and the room it took is back, which is why 479 has more room than 480.
    let no_project = Keeps { project: false, splits: true, tasks: true, files: true };
    for window in [577.0, 560.0, 522.0, 521.0, 520.0, 490.0, 489.0, 480.0, 479.0, 440.0, 436.0] {
        assert_eq!(bar_keeps(room(window)), no_project, "{window}");
    }
    assert_eq!(room(479.0), 479.0 - 208.0);
    assert_eq!(room(480.0), 480.0 - 240.0);
    // 435 to 380: the two buttons go too; a new task and the door, the files' button and the menu stay (where the window is under 480 the
    // buttons were not drawn anyway).
    assert_eq!(bar_keeps(room(435.0)), Keeps { project: false, splits: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(380.0)), Keeps { project: false, splits: false, tasks: true, files: true });
    // 379 to 308: a new task and the door go too; the search, the files' button and the menu stay.
    assert_eq!(bar_keeps(room(379.0)), Keeps { project: false, splits: false, tasks: false, files: true });
    assert_eq!(bar_keeps(room(308.0)), Keeps { project: false, splits: false, tasks: false, files: true });
    // Under 308: the files' button goes; the search and the one menu are never taken away.
    assert_eq!(bar_keeps(room(307.0)), Keeps { project: false, splits: false, tasks: false, files: false });
    assert_eq!(bar_keeps(room(200.0)), Keeps { project: false, splits: false, tasks: false, files: false });
    assert_eq!(bar_keeps(-100.0), Keeps { project: false, splits: false, tasks: false, files: false });
}

/// What a part of the right side takes, as the bar lays it out, written out in points: a button is 24, the gaps are 4 inside a group and
/// 12 between the two, the bar's margin is 12.
#[test]
fn what_each_part_of_the_right_side_needs_is_the_width_its_buttons_and_gaps_take() {
    assert_eq!(KEEPS_TAIL, 24.0 + 12.0 + 24.0 + 12.0);
    assert_eq!(KEEPS_FILES, 24.0 + 4.0);
    assert_eq!(KEEPS_TASKS, 2.0 * (24.0 + 4.0) + 16.0);
    // The two split buttons: each a button of 24 and the gap of 4 that stands after it, in the group with the search.
    assert_eq!(KEEPS_SPLITS, 2.0 * (24.0 + 4.0));
    // The project's chip in the bar of the owner's own example (`alpha main`) is 94 with its gap of 8: the room is for a little more.
    const { assert!(KEEPS_PROJECT >= 94.0 + controls::SM) };
    // The bar in the vertical sidebar has the sidebar's column to the left of it and no strip: its room is what is left of the window
    // after the column, the bar's left margin (16) and the one gap beyond the free space (8). At the least window the column is drawn in
    // (480) its right side keeps the buttons, and in the real least window (560) it keeps the two split buttons and no longer the
    // project's chip, as the strip does (the Sessions panel at the head of which the project is told is drawn there too).
    let vertical_room = |window: f32| window - crate::sidebar::width(window, true, None) - controls::LG - controls::SM;
    assert!(bar_keeps(vertical_room(480.0)).tasks && !bar_keeps(vertical_room(480.0)).project);
    assert!(bar_keeps(vertical_room(560.0)).splits && !bar_keeps(vertical_room(560.0)).project, "{}", vertical_room(560.0));
    assert_eq!(vertical_room(560.0), 296.0);
}
