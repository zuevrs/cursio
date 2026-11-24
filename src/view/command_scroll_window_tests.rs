//! Command with End or Home over a pane: the history goes to its newest line or to its oldest, as Shift with the same keys always did and as the terminal of the Mac and
//! Cursor's `scrollToBottom` and `scrollToTop` do, and a chord with another key held as well is left alone. A window of GPUI's test platform with a pane that has history.
use super::smooth_window_tests::history;
use super::wheel_window_tests::Pane;
use super::*;
use gpui_kit::{Keystroke, Modifiers, PlatformInput, TestAppContext};

fn command() -> Modifiers {
    Modifiers { platform: true, ..Modifiers::none() }
}

impl Pane {
    /// A press goes to the pane as the window gets it from the system, and the frame that follows it is drawn.
    fn press_chord(&self, cx: &mut TestAppContext, key: &str, modifiers: Modifiers) {
        cx.update_window(self.handle, |_, window, cx| {
            let focus = self.view.read(cx).focus.clone();
            window.focus(&focus, cx);
            let keystroke = Keystroke { modifiers, key: key.to_string(), key_char: None };
            window.dispatch_event(PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false }), cx);
        })
        .expect("the window is open");
        self.draw(cx);
    }
}

#[gpui_kit::test]
fn command_end_goes_to_the_newest_line(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1301);
    pane.notches(cx, 7.0, Modifiers::none());
    assert_eq!(pane.up(cx), 7, "the pane is scrolled up into its history");
    pane.press_chord(cx, "end", command());
    assert_eq!(pane.up(cx), 0, "Command and End bring it to the newest line");
    pane.press_chord(cx, "end", command());
    assert_eq!(pane.up(cx), 0, "and at the newest line they leave it there");
}

#[gpui_kit::test]
fn command_home_goes_to_the_oldest_line(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1302);
    let oldest = history(cx, &pane);
    assert!(oldest > 100, "the pane has history to go up into: {oldest}");
    assert_eq!(pane.up(cx), 0, "and rests at its newest line");
    pane.press_chord(cx, "home", command());
    assert_eq!(pane.up(cx), oldest, "Command and Home take it to the oldest line");
    pane.press_chord(cx, "home", command());
    assert_eq!(pane.up(cx), oldest, "and at the oldest line they leave it there");
}

#[gpui_kit::test]
fn command_with_another_key_held_is_not_the_scroll(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1303);
    pane.notches(cx, 7.0, Modifiers::none());
    for (key, modifiers) in [
        ("end", Modifiers { platform: true, shift: true, ..Modifiers::none() }),
        ("home", Modifiers { platform: true, shift: true, ..Modifiers::none() }),
        ("end", Modifiers { platform: true, alt: true, ..Modifiers::none() }),
        ("home", Modifiers { platform: true, control: true, ..Modifiers::none() }),
        ("pageup", command()),
    ] {
        pane.press_chord(cx, key, modifiers);
        assert_eq!(pane.up(cx), 7, "{key} with {modifiers:?} is not a scroll of the history");
    }
}
