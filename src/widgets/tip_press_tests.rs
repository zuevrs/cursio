//! A press on a control takes its tooltip away, and one that was on its way when the press came is not drawn after it. GPUI takes back a tooltip that is up when the button goes down, but not
//! one that waits for its time, so a hand that rests on a control for a moment and presses it was followed by the card that says what the control is. Two controls are tried: a plain
//! element whose tooltip waits for GPUI's own delay, and the round button (`RoundButton::tooltip`), which waits nothing and has the tip's own delay. What is read is whether the card is drawn,
//! which is what a person sees, with the pointer where it was when the press was made.

use super::*;
use crate::assets;
use crate::probe;
use crate::testkit::steps::{point_at, press_at, release_at, settle};
use crate::theme::{Appearance, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};

/// Two controls side by side, each with a tooltip.
struct Two;

impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::new(Appearance::Dark);
        let plain = probe::named(div().id("tip-plain").w(px(60.0)).h(px(28.0)).tooltip(tip("Plain", None, None, theme)), || "tip-plain".to_string());
        let round = probe::named(
            div().w(px(28.0)).h(px(28.0)).child(round_button("tip-round", assets::CLOSE, theme, 28.0).tooltip(tip("Round", None, None, theme))),
            || "tip-round".to_string(),
        );
        div().size_full().flex().items_start().gap(px(80.0)).p(px(60.0)).child(plain).child(round)
    }
}

fn window(cx: &mut TestAppContext) -> (probe::WindowGuard, AnyWindowHandle) {
    let guard = probe::lock_window();
    assert!(moves(), "the test binary wants motion");
    let handle = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Two)).expect("a window").0
        });
    settle(cx, handle);
    (guard, handle)
}

/// Whether the card is in sight in a frame that is drawn now. The table of what is drawn is swept first, as the window of the workspace sweeps it each time it draws: a card that
/// the frame does not paint is not in sight, whatever an earlier frame left in the table.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    probe::forget_named("tooltip");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    probe::drawn_of("tooltip").is_some()
}

#[gpui_kit::test]
fn a_tooltip_that_is_up_goes_when_the_control_is_pressed_and_does_not_come_back_while_the_pointer_rests(cx: &mut TestAppContext) {
    let (_guard, handle) = window(cx);
    let mut faults = Vec::new();
    for name in ["tip-plain", "tip-round"] {
        let at = probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; seen:\n{}", probe::all()));
        point_at(cx, handle, (0.0, 0.0));
        settle(cx, handle);
        assert!(!drawn(cx, handle), "{name}: no card with the pointer away");
        point_at(cx, handle, at);
        settle(cx, handle);
        assert!(drawn(cx, handle), "{name}: the pointer rests on the control and its card is up");
        press_at(cx, handle, at);
        // The press takes the card back at the next frame, and the pointer stays where it is while the clock runs.
        settle(cx, handle);
        if drawn(cx, handle) {
            faults.push(format!("{name}: the card did not go with the press"));
        }
        release_at(cx, handle, at);
        settle(cx, handle);
        if drawn(cx, handle) {
            faults.push(format!("{name}: the card came back while the pointer rested where it was pressed"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[gpui_kit::test]
fn a_tooltip_that_was_on_its_way_when_the_control_was_pressed_is_not_drawn_after_the_press(cx: &mut TestAppContext) {
    let (_guard, handle) = window(cx);
    let mut faults = Vec::new();
    for name in ["tip-plain", "tip-round"] {
        let at = probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; seen:\n{}", probe::all()));
        point_at(cx, handle, (0.0, 0.0));
        settle(cx, handle);
        // The pointer comes and the press follows at once, before any card was due.
        point_at(cx, handle, at);
        press_at(cx, handle, at);
        release_at(cx, handle, at);
        assert!(!drawn(cx, handle), "{name}: nothing was due yet");
        settle(cx, handle);
        if drawn(cx, handle) {
            faults.push(format!("{name}: the card that was on its way came after the press, over a control that was used"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The place of a press stays while the pointer does not move (so that a control that was used has no card), and a window that is closed with the pointer where its last press was has none left
/// to move: the table would keep a place for it for as long as the app runs.
#[gpui_kit::test]
fn a_window_that_closes_takes_the_place_of_its_last_press_with_it(cx: &mut TestAppContext) {
    let (_guard, handle) = window(cx);
    let id = handle.window_id();
    let at = probe::centre("tip-plain").unwrap_or_else(|| panic!("tip-plain is not drawn; seen:\n{}", probe::all()));
    point_at(cx, handle, at);
    press_at(cx, handle, at);
    release_at(cx, handle, at);
    settle(cx, handle);
    assert!(cx.update(|cx| press_watch::holds(id, cx)), "the press is written down while the pointer rests where it was made");
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    assert!(!cx.update(|cx| press_watch::holds(id, cx)), "the window is closed, and the place of its press is not kept");
}

#[gpui_kit::test]
fn a_tooltip_comes_again_for_a_pointer_that_has_moved_and_rested_after_a_press(cx: &mut TestAppContext) {
    let (_guard, handle) = window(cx);
    let at = probe::centre("tip-plain").unwrap_or_else(|| panic!("tip-plain is not drawn; seen:\n{}", probe::all()));
    point_at(cx, handle, (0.0, 0.0));
    settle(cx, handle);
    point_at(cx, handle, at);
    press_at(cx, handle, at);
    release_at(cx, handle, at);
    settle(cx, handle);
    // Off the control and back, as a hand does that has used it and comes to it again.
    point_at(cx, handle, (0.0, 0.0));
    settle(cx, handle);
    point_at(cx, handle, at);
    settle(cx, handle);
    assert!(drawn(cx, handle), "the card of a control that was used comes when the pointer has been away and rests on it again");
}
