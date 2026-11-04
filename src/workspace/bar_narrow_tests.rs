use super::*;

/// The widths at which the bar's right side gives a part up, in a window with the tabs along the top at 1x: the traffic lights' room
/// (88), the sessions' toggle (36), the layout button (36, in a window of 480 and up: `layout_button_drawn`), the list of tabs (48), the
/// plus (36) and the gap beyond the free space (8) stand to the left, so the room is the window less 252 (less 216 under 480, where the
/// button is not drawn). They are the widths at which the buttons, laid out as the bar lays them, end 12 points from the edge (the
/// control dumps of the 300, 360 and 440 windows say so, and those have no layout button). The numbers are written out so that a move of
/// a threshold is a change of this test.
///
/// Mended to the new fact when the layout button came (`tab_layout_button`, the owner's lift of 2026-10-24): the strip has 32 points less,
/// so the project's chip, which stayed down to a window of 490, now goes under 522, and at 520, where the owner looked at the strip, it is
/// not there (the real least window, 560, keeps it). The new task, the door and the files' button go at the widths they went at.
/// Mended again by `fix99_bar_split_buttons_out` (his answer of 2026-10-27, the form `split_buttons`): the two buttons to split that `t1` of
/// `build65` had put before the search are out of the bar, so their 56 points are the strip's again and every threshold is the one it was
/// before them (with them the project's chip went under 578, and the least window, 560, had none).
/// Mended a third time by `build133` t3 (rule 8: the new fact, never a loosened one): every button of the bar is 28 points (`design::rhythm::CONTROL`)
/// and not 24, so each of the four buttons at the left takes 4 more and the right side takes 20 more; the project's chip, which went under 522,
/// goes under 548 (the least window, 560, keeps it), the new task and the door go under 408 (they went under 380) and the files' button under
/// 328 (it went under 308).
#[test]
fn the_bar_gives_up_the_project_then_the_new_task_and_the_door_then_the_files_as_the_window_narrows() {
    let room = |window: f32| {
        let layout_button = if layout_button_drawn(window) { 36.0 } else { 0.0 };
        window - (88.0 + 36.0 + layout_button + 48.0 + 36.0 + 8.0)
    };
    // From 548 up, every window the app opens (560 is the least) and the ones just under: nothing is given up.
    for window in [900.0, 640.0, 560.0, 548.0] {
        assert_eq!(bar_keeps(room(window)), Keeps { project: true, tasks: true, files: true }, "{window}");
    }
    // Under 548 the project's chip goes (the pane's head and the Sessions panel say it); the rest stays down to 408. Under 480 the
    // layout button is not drawn, and the room it took is back, which is why 479 has more room than 480.
    assert_eq!(bar_keeps(room(547.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(520.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(490.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(489.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(480.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(room(479.0), 479.0 - 216.0);
    assert_eq!(room(480.0), 480.0 - 252.0);
    assert_eq!(bar_keeps(room(440.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(408.0)), Keeps { project: false, tasks: true, files: true });
    // 407 to 328: a new task and the door go too; the search, the files' button and the menu stay.
    assert_eq!(bar_keeps(room(407.0)), Keeps { project: false, tasks: false, files: true });
    assert_eq!(bar_keeps(room(328.0)), Keeps { project: false, tasks: false, files: true });
    // Under 328: the files' button goes; the search and the one menu are never taken away.
    assert_eq!(bar_keeps(room(327.0)), Keeps { project: false, tasks: false, files: false });
    assert_eq!(bar_keeps(room(200.0)), Keeps { project: false, tasks: false, files: false });
    assert_eq!(bar_keeps(-100.0), Keeps { project: false, tasks: false, files: false });
}

/// What a part of the right side takes, as the bar lays it out, written out in points: a button is 28 (`design::rhythm::CONTROL`; it was 24 until
/// `build133` t3), the gaps are 4 inside a group and 12 between the two, the bar's margin is 12.
#[test]
fn what_each_part_of_the_right_side_needs_is_the_width_its_buttons_and_gaps_take() {
    assert_eq!(KEEPS_TAIL, 28.0 + 12.0 + 28.0 + 12.0);
    assert_eq!(KEEPS_FILES, 28.0 + 4.0);
    assert_eq!(KEEPS_TASKS, 2.0 * (28.0 + 4.0) + 16.0);
    // The project's chip in the bar of the owner's own example (`alpha main`) is 94 with its gap of 8: the room is for a little more.
    const { assert!(KEEPS_PROJECT >= 94.0 + controls::SM) };
    // The bar in the vertical sidebar has the sidebar's column to the left of it and no strip: its room is what is left of the window
    // after the column, the bar's left margin (16) and the one gap beyond the free space (8). At the least window the column is drawn in
    // (480) its right side keeps the buttons, and in the real least window (560) it keeps the project too: no window the app opens
    // loses anything to this rule.
    let vertical_room = |window: f32| window - crate::sidebar::width(window, true, None) - controls::LG - controls::SM;
    assert!(bar_keeps(vertical_room(480.0)).tasks && !bar_keeps(vertical_room(480.0)).project);
    assert!(bar_keeps(vertical_room(560.0)).project, "{}", vertical_room(560.0));
    assert_eq!(vertical_room(560.0), 296.0);
}
