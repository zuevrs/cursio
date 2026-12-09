//! Which window a step of a script is for while the settings window is open (`route`): the settings are a window of their own, and the scripts that were written for the card that they used to be
//! still have to land where their author meant.
//!
//! A `ctl` goes to the window that drew the control and puts the hand there; a place goes to the first window; a key and the picture that `render` takes go where the hand is, and to the
//! settings window while the hand has not been anywhere since that window opened; `inwindow` beats all of them.

use super::route;

/// The number of the settings window in these tests.
const SETTINGS: u64 = 7;

#[test]
fn a_press_on_a_named_control_goes_to_the_window_that_drew_it_and_the_hand_goes_with_it() {
    assert_eq!(route("ctl", None, None, SETTINGS, Some(SETTINGS), false), (true, Some(true)), "a control of the settings window");
    assert_eq!(route("ctl", None, Some((SETTINGS, true)), SETTINGS, Some(1), false), (false, Some(false)), "a control of the first window takes the hand back");
    assert_eq!(route("ctlinto", None, None, SETTINGS, None, false), (false, Some(false)), "a control that nobody drew is the first window's: the step says so itself");
    assert_eq!(route("ctl", Some(true), None, SETTINGS, Some(1), false), (true, Some(true)), "pinned to the settings window");
    assert_eq!(route("ctl", Some(false), None, SETTINGS, Some(SETTINGS), false), (true, Some(true)), "a control is found where it is drawn, whatever `inwindow main` says");
}

#[test]
fn a_place_is_a_place_of_the_first_window_unless_the_script_pinned_the_settings_window() {
    for place in ["click", "tap", "rclick", "dclick", "drag", "hold", "scroll", "scrollpx", "hover"] {
        assert_eq!(route(place, None, Some((SETTINGS, true)), SETTINGS, None, false), (false, Some(false)), "{place}: the first window, and the hand goes there");
        assert_eq!(route(place, Some(true), None, SETTINGS, None, false), (true, Some(true)), "{place}: pinned to the settings window");
    }
}

#[test]
fn a_key_and_a_picture_go_where_the_hand_is_and_to_the_settings_window_before_it_has_been_anywhere() {
    for step in ["key", "press", "type", "mods", "render"] {
        assert_eq!(route(step, None, None, SETTINGS, None, false), (true, None), "{step}: the settings window opens with the keyboard in it");
        assert_eq!(route(step, None, Some((SETTINGS, true)), SETTINGS, None, false), (true, None), "{step}: the hand is in the settings window");
        assert_eq!(route(step, None, Some((SETTINGS, false)), SETTINGS, None, false), (false, None), "{step}: the hand is in the first window");
        assert_eq!(route(step, None, Some((SETTINGS - 1, false)), SETTINGS, None, false), (true, None), "{step}: a hand that was in front of an older settings window is not in this one");
        assert_eq!(route(step, Some(false), Some((SETTINGS, true)), SETTINGS, None, false), (false, None), "{step}: `inwindow main` beats the hand");
        assert_eq!(route(step, Some(true), Some((SETTINGS, false)), SETTINGS, None, false), (true, None), "{step}: `inwindow settings` beats the hand");
    }
}

#[test]
fn a_key_or_a_picture_does_not_move_the_hand_and_the_other_steps_are_the_first_windows() {
    assert_eq!(route("render", None, Some((SETTINGS, false)), SETTINGS, None, false).1, None, "a picture leaves the hand where it was");
    assert_eq!(route("resize", None, None, SETTINGS, None, true), (true, None), "`resize settings W H` is the settings window");
    assert_eq!(route("resize", None, None, SETTINGS, None, false), (false, None), "`resize W H` is the first window");
    for step in ["wait", "frame", "dump", "describe", "settingsshot", "controls"] {
        assert_eq!(route(step, None, Some((SETTINGS, true)), SETTINGS, None, false), (false, None), "{step}: the first window, which draws the frame the step begins with");
        assert_eq!(route(step, Some(true), None, SETTINGS, None, false), (true, None), "{step}: `inwindow settings` pins it");
    }
}

#[test]
fn a_hold_and_a_focus_go_to_the_window_that_drew_the_control_and_the_release_goes_where_the_hand_is() {
    for step in ["ctlhold", "ctlfocus"] {
        assert_eq!(route(step, None, None, SETTINGS, Some(SETTINGS), false), (true, Some(true)), "{step}: a control of the settings window");
        assert_eq!(route(step, None, Some((SETTINGS, true)), SETTINGS, Some(1), false), (false, Some(false)), "{step}: a control of the first window takes the hand back");
    }
    // `ctlup` that names a control goes where the control is drawn, as `ctl` does ...
    assert_eq!(route("ctlup", None, None, SETTINGS, Some(SETTINGS), false), (true, Some(true)));
    // ... and one that names none lets go in the window where the hand is, as a key goes there: the press that `ctlhold` kept down went down in that window.
    assert_eq!(route("ctlup", None, Some((SETTINGS, true)), SETTINGS, None, false), (true, None));
    assert_eq!(route("ctlup", None, Some((SETTINGS, false)), SETTINGS, None, false), (false, None));
}
