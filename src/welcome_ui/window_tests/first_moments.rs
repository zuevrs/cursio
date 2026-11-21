//! The first moments of the card, in GPUI's test context: it comes in as every sheet does (clear to whole in a hundred milliseconds). The motion clock is the test's where a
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
