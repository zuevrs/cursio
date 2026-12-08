//! The title and the sentences of the card are wrapped as `text-wrap: balance` wraps them (`balance`), which asks for the room that each is given before it is laid out. The room
//! is worked out from the window's width (`box_room`, `title_room`), so that it has to be the room that the layout really gives: a room that is a few points too small would
//! balance a paragraph for a width that it does not have to keep to, and break a line that would have fitted.

use super::*;

/// How far a room that the layout gives may be from the one that is worked out for it: the layout puts the edges of the card, the title and the button on whole points, and a card that
/// is 0.94 of a window is not a whole number of them, so a room is a point or two off whichever way it is rounded (a title of 312 was laid out where 310.8 was worked out).
const ROUNDING: f32 = 2.01;

/// The agents of a card that has the box of the switch with its sentence in it: one is ready, one is not on this Mac.
fn serving() -> Vec<Row> {
    vec![ready(Agent::Claude), away(Agent::Codex)]
}

#[gpui_kit::test]
fn the_room_that_the_sentence_and_the_title_are_balanced_for_is_the_room_that_the_layout_gives_them(cx: &mut TestAppContext) {
    // The window of the roomy card, the short one, one narrower than the card, and one narrow and short.
    for size in [WIDE, LOW, (420.0, 700.0), (360.0, 500.0)] {
        let (_guard, handle, _view) = welcome_window(cx, serving(), None, size);
        let spots = spots(cx, handle);
        let short = size.1 < SHORT;
        // The row of the switch fills the box from side to side, as the sentence under it is let: its width is the room of the sentence.
        let [_, _, row, _] = spots["welcome-switch-words"];
        assert!((row - box_room(size.0, short)).abs() < ROUNDING, "the sentence has {row} in a window of {size:?}, and is balanced for {}", box_room(size.0, short));
        // The head gives the title what is left of it before Skip and the gap in front of it: that is the room of the title. The spot of a button is its label's, which has 14 points of the button at each side.
        let [title_x, _, title, _] = spots["welcome-title"];
        let [skip_x, _, _, _] = spots["welcome-close"];
        let room = skip_x - 14.0 - TITLE_GAP - title_x;
        let worked = cx.update_window(handle, |_, window, _| title_room(window)).expect("the window is open");
        // Never less than the layout gives (a title that fits would break), and not much more (the balance would not hold): `title_room` leaves a point off each side of the button on purpose.
        assert!(worked >= room - 0.51 && worked <= room + 8.0, "the title has {room} in a window of {size:?}, and is balanced for {worked}");
        // What is balanced is never wider than its room.
        let [_, _, sentence, _] = spots["welcome-sentence"];
        assert!(sentence <= row + 0.51 && title <= room + 0.51, "{sentence} in {row}, {title} in {room}");
    }
}

#[gpui_kit::test]
fn the_room_that_the_line_in_the_foot_is_balanced_for_is_never_less_than_the_room_that_the_layout_gives_it(cx: &mut TestAppContext) {
    // No agent here: the line that says Cursio asks for the newest versions is in the foot beside Continue, in the roomy window and in the short one, and in Russian where Continue is longer.
    for russian in [false, true] {
        for size in [WIDE, LOW] {
            let _speaking = russian.then(|| crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru));
            let (_guard, handle, _view) = welcome_window(cx, vec![away(Agent::Claude), away(Agent::Codex)], None, size);
            let spots = spots(cx, handle);
            let [line_x, _, line, high] = spots["welcome-update-line"];
            let [next_x, _, next, _] = spots["welcome-next"];
            // The line has the foot from its own left edge to the gap in front of Continue. The spot of a button is its label's, which has 14 points of the button at each side (as for Skip above).
            let room = next_x - 14.0 - FOOT_GAP - line_x;
            let worked = cx.update_window(handle, |_, window, _| foot_room(window)).expect("the window is open");
            // Never less than the layout gives (a line that fits would break), and not much more (the balance would not hold).
            assert!(worked >= room - 0.51, "the line is balanced for {worked} and has {room}, Continue is {next} wide ({size:?}, russian {russian})");
            assert!(worked <= room + 8.0, "the line is balanced for {worked} and has {room}, Continue is {next} wide ({size:?}, russian {russian})");
            if high > 1.5 * FOOT_LEADING {
                assert!(line < room - 1.0, "a line of more than one line is set narrower than its room: {line} in {room} ({size:?}, russian {russian})");
            }
        }
    }
}

#[gpui_kit::test]
fn a_sentence_that_takes_more_than_one_line_is_set_narrower_than_its_room(cx: &mut TestAppContext) {
    // The test platform sets every letter as wide as 0.6 of the type, so the one sentence takes three lines in the roomy card.
    let (_guard, handle, _view) = welcome_window(cx, serving(), None, WIDE);
    let spots = spots(cx, handle);
    let [_, _, row, _] = spots["welcome-switch-words"];
    let [_, _, sentence, high] = spots["welcome-sentence"];
    assert!(high > 2.0 * 16.0, "the sentence is more than one line: {high} high");
    assert!(sentence < row - 1.0, "its lines are balanced, so the box of the words is narrower than the room: {sentence} in {row}");
}
