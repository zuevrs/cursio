//! The keys that make the text of the window bigger and smaller (Command and `=` or `+`, Command and `-`; the key table binds them to the window's `IncreaseFontSize` and `DecreaseFontSize`)
//! zoom the picture instead while the sheet of the viewer has the keyboard (b3606): a sheet that is open takes the action before the window does, as a quarter more or a quarter less like the
//! keys of the sheet itself, which go under the fit as far as the viewer lets a picture go. The window's own size of text is not touched while the sheet is open. No agent runs: the picture is a
//! file of this run's own.

use super::*;
use crate::actions::{DecreaseFontSize, IncreaseFontSize};

#[gpui_kit::test]
fn the_keys_of_bigger_and_smaller_text_zoom_the_picture_while_the_sheet_has_the_keyboard(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("zoom-keys.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let fit = percent_of(&said(cx, &view));
    dispatch_action(cx, handle, Box::new(IncreaseFontSize));
    settle(cx, handle);
    let more = percent_of(&said(cx, &view));
    assert!((more / fit - 1.25).abs() < 0.05, "bigger text is a quarter more, as `+` is: {fit} then {more}");
    dispatch_action(cx, handle, Box::new(IncreaseFontSize));
    settle(cx, handle);
    let most = percent_of(&said(cx, &view));
    assert!((most / more - 1.25).abs() < 0.05, "and again: {more} then {most}");
    dispatch_action(cx, handle, Box::new(DecreaseFontSize));
    dispatch_action(cx, handle, Box::new(DecreaseFontSize));
    settle(cx, handle);
    assert!(said(cx, &view).contains("fit"), "smaller text twice is back at the fit: {:?}", said(cx, &view));
    dispatch_action(cx, handle, Box::new(DecreaseFontSize));
    settle(cx, handle);
    let less = percent_of(&said(cx, &view));
    assert!((fit / less - 1.25).abs() < 0.05, "and once more is a quarter less than the fit, as `-` makes it: {fit} then {less}");
}
