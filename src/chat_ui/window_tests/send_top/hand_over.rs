//! The end of an answer that outgrows the room under a sent message is handed to the follow, and the list goes to the end in that very frame (`page::Page::take_hand_over`). It was
//! taken up by the whole of the way at once: what the end had gone over the line that the follow keeps it from the foot by, and the line that the work of the turn keeps under the row
//! (38 points in a recorded run, the owner's A1254c, «дергается, скачет»). The rows now stand where they stood in that frame and come to their place over the time of the room's move
//! (`ChatView::rows_stand_on`, `rest::Room::drawn`). Read at every look of a clock that goes 16 ms between two frames, as the window draws them.

use super::*;

/// One frame after 16 ms of both clocks, as `moment_passes` draws a step of its own.
fn look(seen: &Seen, cx: &mut TestAppContext) {
    let moment = Duration::from_millis(16);
    cx.executor().advance_clock(moment);
    crate::widgets::advance_clock(moment);
    seen.frames(cx, 1);
}

/// The ends of the answer at every look from the first words, while the agent says a few words every fourth look (as a model does) until the list follows the end, and for `after`
/// looks more; and the number of the look at which the list was found to follow the end.
fn ends_of_a_streamed_answer(seen: &Seen, answer: usize, after: usize, cx: &mut TestAppContext) -> (Vec<f32>, Option<usize>) {
    let mut ends = vec![seen.bottom_of(answer, cx)];
    let mut handed = None;
    let mut said = 0;
    while said < 120 && (handed.is_none() || ends.len() < handed.unwrap_or(0) + after) {
        if handed.is_none() && ends.len() % 4 == 0 {
            seen.hears(&[Event::Said { text: "word ".repeat(12), fresh: false }], cx);
            said += 1;
        }
        look(seen, cx);
        ends.push(seen.bottom_of(answer, cx));
        if handed.is_none() && seen.follows(cx) {
            handed = Some(ends.len() - 1);
        }
    }
    (ends, handed)
}

#[gpui_kit::test]
fn the_end_of_an_answer_that_outgrows_the_room_does_not_jump_when_the_list_goes_to_follow_it(cx: &mut TestAppContext) {
    let seen = window_of(cx, 700.0, 16);
    let message = seen.sends("Please do the next thing", cx);
    let answer = message + 1;
    seen.says(12, true, cx);
    let (ends, handed) = ends_of_a_streamed_answer(&seen, answer, 24, cx);
    let at = handed.expect("the answer outgrew the room and the list followed its end");
    // In the frame that gives the end to the follow the end of the answer stays where it was: it does not go up (it never goes down, the list is put to the end under it).
    let jump = ends[at - 1] - ends[at];
    assert!(jump <= 8.0, "the end of the answer went {jump} points up in the frame that gave it to the follow: {:?}", &ends[at - 3..=at + 3]);
    // And it comes to its place over a few frames (300 ms, `rest::HAND_OVER`), no frame taking more than a quarter of the way (the first takes about a twelfth of it).
    let way: f32 = ends[at..].windows(2).map(|pair| (pair[0] - pair[1]).max(0.0)).sum();
    let steepest = ends[at - 1..].windows(2).map(|pair| pair[0] - pair[1]).fold(0.0_f32, f32::max);
    assert!(way >= 20.0, "the end rose by the line that the work keeps under the row and what it had gone over: {way} points: {:?}", &ends[at - 1..]);
    assert!(steepest <= way * 0.25, "the steepest frame took {steepest} of the {way} points of the way: {:?}", &ends[at - 1..]);
    seen.moment_passes(400, cx);
    assert!(seen.below(cx).is_some_and(|below| below <= 0.5), "the end is in sight when the move is over: {:?}", seen.below(cx));
    assert!(seen.follows(cx) && !seen.holds(cx), "and the list follows it, with no page that holds");
}
