//! The strip under an answer is ONE cluster at the left (R07 of the study of the Thread's feel, b2038): the buttons, and the time of the turn quiet right after the last of them,
//! where the time stood a column away at the other edge of the Thread. The names of the parts (`msg-NAME-N`, `msg-time-N`, `msg-strip-N`), the buttons' size and the place of
//! the first of them do not change. No agent runs: the Thread is told by hand.

use super::message_time::{at, boxes, pass, said, size_to, tell, user, Boxes};
use super::*;
use crate::chat::{Event, How};

/// The buttons of the strip of the answer at `ix`, by their names (`msg-NAME-N` that are not the strip, the time or the box), left to right. Only a box that lies inside the
/// strip's own is a button: the body of the answer carries a `msg-row-N` name that is as wide as the column, and it stands above the strip.
fn buttons(found: &Boxes, ix: usize) -> Vec<(String, (f32, f32, f32, f32))> {
    let tail = format!("-{ix}");
    let strip = at(found, &format!("msg-strip-{ix}"));
    let inside = |one: &(f32, f32, f32, f32)| {
        one.0 >= strip.0 - 0.5 && one.1 >= strip.1 - 0.5 && one.0 + one.2 <= strip.0 + strip.2 + 0.5 && one.1 + one.3 <= strip.1 + strip.3 + 0.5
    };
    let mut buttons: Vec<_> = found
        .iter()
        .filter(|(name, _)| name.starts_with("msg-") && name.ends_with(&tail))
        .filter(|(name, _)| !["msg-strip-", "msg-time-", "msg-box-"].iter().any(|own| name.starts_with(own)))
        .filter(|(_, one)| inside(one))
        .map(|(name, one)| (name.clone(), *one))
        .collect();
    buttons.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
    buttons
}

#[gpui_kit::test]
fn the_time_of_an_answer_stands_right_after_its_last_button_in_one_cluster_at_the_left_at_every_width(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 1_200.0, 1_700.0);
    pass(cx, handle, &view, 2_000);
    // A turn that is over: the strip stands under its answer for good.
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), said("It is fixed, and the tests pass."), Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    pass(cx, handle, &view, 1_000);
    for width in [1_200.0, 700.0, 420.0] {
        size_to(cx, handle, width, 1_700.0);
        pass(cx, handle, &view, 1_000);
        let found = boxes(cx, handle);
        let (strip, time) = (at(&found, "msg-strip-1"), at(&found, "msg-time-1"));
        let all = buttons(&found, 1);
        let (first, last) = (all.first().expect("the strip has buttons"), all.last().expect("the strip has buttons"));
        assert_eq!(first.0, "msg-copy-1", "{width}: the copy is the first of the buttons: {all:?}");
        assert!((first.1 .0 - strip.0).abs() <= 6.0, "{width}: the first button stands at the strip's left edge, as it did: {:?} in {strip:?}", first.1);
        let end_of_buttons = last.1 .0 + last.1 .2;
        assert!(time.0 >= end_of_buttons - 0.5, "{width}: the time is after the last button ({}): {time:?}", last.0);
        assert!(time.0 - end_of_buttons <= 12.0, "{width}: and right after it, one cluster with the buttons and not a column away: {} points of air", time.0 - end_of_buttons);
        assert!(time.0 + time.2 <= strip.0 + strip.2 + 0.5, "{width}: the time is inside the strip: {time:?} in {strip:?}");
        assert!(time.0 + time.2 - first.1 .0 < 260.0, "{width}: the whole cluster is no wider than its buttons and a short time: {:.0} points", time.0 + time.2 - first.1 .0);
        assert!(time.3 <= STRIP + 1.0, "{width}: the time is a line, and no pill: {time:?}");
        for (name, one) in &all {
            assert!((one.2 - STRIP).abs() <= 1.0 && (one.3 - STRIP).abs() <= 1.0, "{width}: {name} keeps its size: {one:?}");
        }
    }
}
