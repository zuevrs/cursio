//! The well of a command's output at rest (b2031 with b2034, the study `research105a`, R03): a box that is a whole number of lines tall, so that no line is
//! cut in half, with the last line faded into the ground of the well and the count of the lines that are left quiet under it. The arithmetic is in
//! `tests/well_lines.rs`; the windows that these tests draw are the ones of `well_rule.rs`.

use super::well_rule::{CALL, drawn_at, lines, opened, rules_of};
use super::*;

#[gpui_kit::test]
fn a_well_of_more_than_nine_lines_is_a_whole_number_of_lines_tall_at_rest_at_every_width_and_the_count_stands_under_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = opened(cx, lines(30));
    for width in [300.0f32, 700.0, 1200.0] {
        let boxes = drawn_at(cx, handle, &view, width);
        let well_box = boxes[&format!("chat-tool-out-{CALL}")];
        let held = (well_box.3 - S2) / well::line();
        assert!((held - 9.0).abs() < 0.12, "the well holds nine whole lines at {width} points, no tenth and no half of one: {well_box:?} is {held} lines");
        assert!(well_box.3 < 200.0, "it is lower than the 200 points that cut a line in half: {well_box:?}");
        let count = boxes[&format!("chat-tool-all-{CALL}")];
        assert!(count.1 >= well_box.1 + well_box.3 - 1.5, "the count of the lines that are left stands under the well at {width}: {count:?} under {well_box:?}");
        let fade = boxes[&format!("chat-well-fade-{CALL}")];
        assert!(fade.1 >= well_box.1 + well_box.3 - well::line() - 1.0 && fade.1 + fade.3 <= well_box.1 + well_box.3 + 1.0, "the fade is over the last line only at {width}: {fade:?} on {well_box:?}");
        assert_eq!(rules_of(&boxes).len(), 1, "and the rule is one at {width}: {:?}", rules_of(&boxes));
    }
}

#[gpui_kit::test]
fn a_well_of_nine_lines_or_fewer_is_as_tall_as_its_lines_and_has_no_fade(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = opened(cx, lines(9));
    let boxes = drawn_at(cx, handle, &view, 860.0);
    let well_box = boxes[&format!("chat-tool-out-{CALL}")];
    assert!((well_box.3 - (2.0 * S2 + 9.0 * well::line())).abs() <= 1.5, "nine lines stand whole with the room over and under them: {well_box:?}");
    assert!(!boxes.contains_key(&format!("chat-well-fade-{CALL}")), "nothing lies under its edge, so nothing fades: {:?}", boxes.keys().filter(|name| name.starts_with("chat-well")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_fade_is_on_a_solid_window_and_goes_at_the_end_of_the_well_and_a_see_through_window_ends_on_the_whole_line_with_no_gradient(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = opened(cx, lines(30));
    let fade = format!("chat-well-fade-{CALL}");
    let at_rest = drawn_at(cx, handle, &view, 860.0);
    assert!(at_rest.contains_key(&fade), "a solid window fades the last line into the ground of the well");

    // Scrolled to its end, the last line of the well is its last line, and there is nothing to fade into.
    let most = cx.update(|cx| view.read(cx).nested.handle(CALL).max_offset().y);
    assert!(f32::from(most) > 100.0, "the well holds more than it shows: {most:?}");
    cx.update(|cx| view.read(cx).nested.handle(CALL).set_offset(gpui_kit::point(px(0.0), -most)));
    let at_the_end = drawn_at(cx, handle, &view, 860.0);
    assert!(!at_the_end.contains_key(&fade), "at its end the well has no fade");
    cx.update(|cx| view.read(cx).nested.handle(CALL).set_offset(gpui_kit::point(px(0.0), px(0.0))));
    assert!(drawn_at(cx, handle, &view, 860.0).contains_key(&fade), "and it comes back where lines lie under the edge");

    // A see-through window draws no gradient, and still ends on the whole line.
    view.update(cx, |view, cx| {
        view.theme = view.theme.glassy();
        cx.notify();
    });
    let glassy = drawn_at(cx, handle, &view, 860.0);
    assert!(!glassy.contains_key(&fade), "a see-through window ends on the whole line and draws no gradient");
    let well_box = glassy[&format!("chat-tool-out-{CALL}")];
    assert!(((well_box.3 - S2) / well::line() - 9.0).abs() < 0.12, "and it is still nine whole lines: {well_box:?}");
}
