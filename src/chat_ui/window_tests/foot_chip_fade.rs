//! The chips of the strip over the field come and go with the pointer as every other lit row of the window does (`controls::fade_hover`): the wash of a chip comes up over the
//! pointer's arrival, goes down over its leaving and ends on the very colour that the recipe gives (`foot_chips::chip_wash`), where it was laid whole in the first frame under the pointer.
//! The motion clock is moved by hand, so what a frame shows is what the time since the pointer came says.

use super::composer_axis::drawn_in;
use super::files_chip_ink::read_one_file;
use super::mentions_and_drafts::a_project;
use super::*;
use crate::chat_ui::foot_chips::chip_wash;
use crate::widgets::advance_clock;
use std::time::Duration;

type At = (f32, f32, f32, f32);

/// The fills of the last frame that lie over exactly `chip`'s box (to a point), in the colour each was painted in: the wash of a chip is one, and a chip at rest has none.
fn over(window: &Window, chip: At) -> Vec<gpui_kit::Rgba> {
    let scale = window.scale_factor();
    let points = |at: gpui_kit::ScaledPixels| f64::from(at) as f32 / scale;
    window
        .painted_quads()
        .into_iter()
        .filter(|quad| {
            let at = (points(quad.bounds.origin.x), points(quad.bounds.origin.y), points(quad.bounds.size.width), points(quad.bounds.size.height));
            (at.0 - chip.0).abs() <= 1.0 && (at.1 - chip.1).abs() <= 1.0 && (at.2 - chip.2).abs() <= 1.0 && (at.3 - chip.3).abs() <= 1.0
        })
        .filter_map(|quad| quad.background.as_solid().map(|fill| fill.to_rgb()))
        .collect()
}

/// The pointer put on this point of the window, with no frame drawn for it.
fn pointer_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
}

/// One frame, drawn `millis` of the motion clock after the last.
fn frame_after(window: &mut Window, cx: &mut App, millis: u64) {
    advance_clock(Duration::from_millis(millis));
    window.render_frame(cx);
}

#[gpui_kit::test]
fn the_wash_of_a_chip_comes_up_over_the_pointers_arrival_goes_down_over_its_leaving_and_ends_on_the_recipes_colour(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let dir = a_project("foot-chip-fade");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_one_file(&dir));
    assert!(crate::widgets::moves(), "the test binary wants motion");
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_theme(theme, cx));
        pointer_to(window, cx, 2.0, 2.0);
        let seen = drawn_in(window, cx, 900.0);
        let chip = *seen.get("chat-foot-chip-files").unwrap_or_else(|| panic!("the chip `Files 1` is not drawn: {:?}", seen.keys().filter(|name| name.starts_with("chat-foot")).collect::<Vec<_>>()));
        let whole = chip_wash(&theme, false).to_rgb();
        assert!(over(window, chip).is_empty(), "at rest the chip is no box: {:?}", over(window, chip));

        pointer_to(window, cx, chip.0 + chip.2 / 2.0, chip.1 + chip.3 / 2.0);
        window.render_frame(cx);
        frame_after(window, cx, 20);
        let early = over(window, chip);
        assert_eq!(early.len(), 1, "a wash is on its way up a little after the pointer came: {early:?}");
        assert!(early[0].a > 0.0 && early[0].a < whole.a, "and it is not yet whole: {:?} of {whole:?}", early[0]);
        assert_eq!((early[0].r, early[0].g, early[0].b), (whole.r, whole.g, whole.b), "in the recipe's colour, laid thinner");
        frame_after(window, cx, 600);
        let end = over(window, chip);
        assert_eq!(end, vec![whole], "it ends on the colour that the recipe gives");

        pointer_to(window, cx, 2.0, 2.0);
        window.render_frame(cx);
        frame_after(window, cx, 20);
        let leaving = over(window, chip);
        assert_eq!(leaving.len(), 1, "the wash is on its way down a little after the pointer left: {leaving:?}");
        assert!(leaving[0].a > 0.0 && leaving[0].a < whole.a, "and it is neither whole nor gone: {:?} of {whole:?}", leaving[0]);
        frame_after(window, cx, 600);
        assert!(over(window, chip).is_empty(), "and at the end of its time it is not laid at all: {:?}", over(window, chip));
    })
    .unwrap();
}
