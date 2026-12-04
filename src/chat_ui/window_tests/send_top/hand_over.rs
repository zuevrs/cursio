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
    // Mended to the new fact (the owner's A1254c, «текст поверх текста»): the page used to let go when the end came to `END` over the foot, and the follow, which keeps the room of the line
    // that says what the agent does under the row as well, took the end up by that room and by what it had gone over (`way >= 20` here), with the last lines of the answer in the strip over
    // the field until it did. It lets go where the follow puts the end (`Frame::keeps`): the end of the answer is not in that strip in any look before the one that gives it to the follow, and
    // what is left to go is what the last words went over that place, less than the room of the line.
    let (_, list_bottom) = list_box();
    assert!(ends[..at].iter().all(|end| *end <= list_bottom - END + 0.5), "the end of the answer was in the strip over the field before the follow had it ({} is the foot of the list): {:?}", list_bottom, &ends[..at]);
    // And it comes to its place over a few frames (300 ms, `rest::HAND_OVER`), no frame taking more than a quarter of the way (the first takes about a twelfth of it).
    let way: f32 = ends[at..].windows(2).map(|pair| (pair[0] - pair[1]).max(0.0)).sum();
    let steepest = ends[at - 1..].windows(2).map(|pair| pair[0] - pair[1]).fold(0.0_f32, f32::max);
    assert!(way < crate::chat_ui::live_line::ROOM, "the end rose by {way} points, the room of the line that the work keeps under the row and more: {:?}", &ends[at - 1..]);
    if way >= 8.0 {
        assert!(steepest <= way * 0.25, "the steepest frame took {steepest} of the {way} points of the way: {:?}", &ends[at - 1..]);
    }
    seen.moment_passes(400, cx);
    assert!(seen.below(cx).is_some_and(|below| below <= 0.5), "the end is in sight when the move is over: {:?}", seen.below(cx));
    assert!(seen.follows(cx) && !seen.holds(cx), "and the list follows it, with no page that holds");
}
