use super::*;

/// The widths at which the bar's right side gives a part up, in a window with the tabs along the top at 1x: the traffic lights' room
/// (88), the sessions' toggle (32), the list of tabs (48) and the plus (32) stand to the left, so the room is the window less 200.
/// The numbers are written out so that a move of a threshold is a change of this test.
#[test]
fn the_bar_gives_up_the_project_then_the_new_task_and_the_door_then_the_files_as_the_window_narrows() {
    let room = |window: f32| window - (88.0 + 32.0 + 48.0 + 32.0);
    // The window of 520, where the owner looked at the strip, and every wider one: nothing is given up.
    for window in [900.0, 640.0, 560.0, 520.0, 502.0] {
        assert_eq!(bar_keeps(room(window)), Keeps { project: true, tasks: true, files: true }, "{window}");
    }
    // 500: the project's chip goes (the pane's head and the Sessions panel say it); the rest stays down to 372.
    assert_eq!(bar_keeps(room(501.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(440.0)), Keeps { project: false, tasks: true, files: true });
    assert_eq!(bar_keeps(room(372.0)), Keeps { project: false, tasks: true, files: true });
    // 371 to 300: a new task and the door go too; the search, the files' button and the menu stay.
    assert_eq!(bar_keeps(room(371.0)), Keeps { project: false, tasks: false, files: true });
    assert_eq!(bar_keeps(room(300.0)), Keeps { project: false, tasks: false, files: true });
    // Under 300: the files' button goes; the search and the one menu are never taken away.
    assert_eq!(bar_keeps(room(299.0)), Keeps { project: false, tasks: false, files: false });
    assert_eq!(bar_keeps(room(200.0)), Keeps { project: false, tasks: false, files: false });
    assert_eq!(bar_keeps(-100.0), Keeps { project: false, tasks: false, files: false });
}

/// What a part of the right side takes, as the bar lays it out, written out in points: a button is 24, the gaps are 4 inside a group and
/// 12 between the two, the bar's margin is 12.
#[test]
fn what_each_part_of_the_right_side_needs_is_the_width_its_buttons_and_gaps_take() {
    assert_eq!(KEEPS_TAIL, 24.0 + 12.0 + 24.0 + 12.0);
    assert_eq!(KEEPS_FILES, 24.0 + 4.0);
    assert_eq!(KEEPS_TASKS, 2.0 * (24.0 + 4.0) + 16.0);
    // The project's chip in the bar of the owner's own example (`alpha main`) is 94 with its gap of 8: the room is for more.
    const { assert!(KEEPS_PROJECT >= 94.0 + controls::SM) };
    // The bar in the vertical sidebar has the sidebar's column to the left of it and no strip: at the least window the column is drawn in
    // (480) its right side keeps the buttons, and in the real least window (560) it keeps the project too.
    let vertical_room = |window: f32| window - crate::sidebar::width(window, true, None) - controls::LG;
    assert!(bar_keeps(vertical_room(480.0)).tasks);
    assert!(bar_keeps(vertical_room(560.0)).project);
}
