//! Undo on the sheet for drawing, on a PC (`marking_key`): Control and Z take the last stroke back, as they take back a word in a field. The Windows key is the system's own and no person
//! holds it to ask for an Undo (the system keeps Win and Z for its own layouts), so a sheet that read it for the Z took nothing back from the keyboard of a PC; a Mac's Command and Z stay as they were.

use super::*;
use crate::keymap::windows::as_a_pc;

#[gpui_kit::test]
fn control_and_z_take_the_last_stroke_back_on_a_pc_and_the_windows_key_with_z_takes_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("mark-undo-pc.png", 1600, 1000);
    let (_guard, handle, view) = marking_window(cx, picture_of(&path), (800.0, 500.0));
    let (x, y) = middle_of_area(cx, handle);
    stroke(cx, handle, (x, y), (x + 60.0, y), (x + 60.0, y + 40.0));
    stroke(cx, handle, (x - 50.0, y - 30.0), (x - 80.0, y - 30.0), (x - 90.0, y - 10.0));
    assert_eq!(marks_of(cx, &view), 2, "two strokes are laid");
    // What is not Undo takes nothing back: the Windows key with Z, Shift (Redo) and Alt with Control and Z, and Z alone.
    for chord in ["cmd-z", "ctrl-shift-z", "ctrl-alt-z", "z"] {
        as_a_pc(|| key(cx, handle, chord));
        assert_eq!(marks_of(cx, &view), 2, "{chord} is not Undo on a PC: {:?}", said(cx, &view));
    }
    as_a_pc(|| key(cx, handle, "ctrl-z"));
    assert_eq!(marks_of(cx, &view), 1, "Control and Z take the last stroke back: {:?}", said(cx, &view));
    as_a_pc(|| key(cx, handle, "ctrl-z"));
    assert_eq!(marks_of(cx, &view), 0, "and the one before it");
    as_a_pc(|| key(cx, handle, "ctrl-z"));
    assert_eq!(marks_of(cx, &view), 0, "with none left it takes nothing and does not fail");
}
