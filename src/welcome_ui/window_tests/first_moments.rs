//! The first moments of the card, in GPUI's test context: it comes in as every sheet does (clear to whole in a hundred milliseconds), the cross says what it
//! does when it is rested on, and the line that says the programs are being asked has the ring that turns while they are. The motion clock is the test's where a
//! test is about motion (`step_clock_in_test`): it moves by what the test says and by nothing else.

use super::*;

/// How clear the mark `name` was last drawn: the product of the arrivals it is inside.
fn clear_of(name: &str) -> f32 {
    let (_, _, _, _, opacity, _, _) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    opacity
}

/// Moves the motion clock by `ms` and draws what is on the screen again.
fn after(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_card_comes_in_clear_to_whole_in_a_hundred_milliseconds_as_every_sheet_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _guard = lock_window();
    let (handle, _view) = open_welcome_window_coming_in(cx, vec![ready(Agent::Claude)], None, WIDE);
    drawn(cx, handle);
    let first = clear_of("welcome-next");
    after(cx, handle, 25);
    let quarter = clear_of("welcome-next");
    after(cx, handle, 125);
    let whole = clear_of("welcome-next");
    assert!(first < 0.05, "the card is clear the moment it opens: {first}");
    assert!(quarter > first + 0.2 && quarter < 0.999, "a quarter of the way in time it is part of the way in sight: {quarter}");
    assert!(whole > 0.999, "after the hundred milliseconds it is whole: {whole}");
}

/// The pointer is put over the middle of `name` as a hand puts it, and left to rest: what the control says of itself comes after a moment. The names that
/// the next frame draws.
fn rest_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> Vec<String> {
    let (x, y) = centre_of(cx, handle, name);
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    let time = Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_cross_has_a_tip_and_the_pointer_at_rest_on_it_is_told_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = welcome_window(cx, vec![ready(Agent::Claude)], None, WIDE);
    let before = drawn(cx, handle);
    assert!(before.iter().any(|name| name == "welcome-close") && !before.iter().any(|name| name == "tooltip"), "{before:?}");
    let resting = rest_on(cx, handle, "welcome-close");
    assert!(resting.iter().any(|name| name == "tooltip"), "a pointer at rest on the cross is told what it does: {resting:?}");
}

#[gpui_kit::test]
fn while_the_programs_are_asked_the_line_has_the_ring_that_turns_and_it_is_gone_when_they_have_answered(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), signed_out(Agent::Codex)], None, WIDE);
    assert!(!is_drawn(cx, handle, "welcome-looking-spin"), "nothing is being asked yet");
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.asking = true;
            cx.notify();
        })
    });
    assert!(is_drawn(cx, handle, "welcome-looking-spin"), "the programs are being asked, and the line says so with the ring that turns");
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Done, cx)));
    assert!(!is_drawn(cx, handle, "welcome-looking-spin"), "they have answered: the line and its ring are gone");
}
