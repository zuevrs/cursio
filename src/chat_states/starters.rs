//! When the starters under the field of an empty Thread have the room to stand.
//!
//! They hang from the foot of the block that the field is in and take no room of their own (`chat_ui::newroom`), so that the field does not move when they come or go.
//! That is also why a pane that is low runs them past its foot: nothing under the field scrolls, and what is cut by the card was a chip that could not be pressed. They
//! give way as the grid of agents did before them: where the room under the block (as much as there is over it) is less than they need, with the air that the last of them
//! keeps from the foot, they are not drawn, and the field, the row over it and the pane stay as they were. They come back, whole, as soon as the pane has the room.
//!
//! What they need is worked out from the chips and not from what was drawn the last time, so that a pane that gives them no room is not asked what they would have taken:
//! each chip is as wide as its words set in the window's own font, and the chips wrap in the line that the column leaves them.

use super::{S1, S2, S3};
use crate::scale::px;
use gpui_kit::{SharedString, Window};

/// How tall a chip is: one hit.
pub(crate) const CHIP_H: f32 = crate::controls::HIT;
/// The air that the last chip keeps from the pane's foot, as the field keeps the same from it when it stands at the foot (`chat_ui` gives the composer `S2` under it).
pub(crate) const AIR_UNDER: f32 = S2;

/// What the pane tells the starters of the room it has, in points of the design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// How much room there is under the block of the field, down to the foot of the pane.
    pub under: f32,
    /// How wide the line is that the chips wrap in: the column that the field stands in, less what it keeps at each side.
    pub line: f32,
}

/// The size that the words of a chip are drawn at: the button sets it itself, as three quarters of the window's rem (`text_xs`), whatever `text_size` the chip says.
pub(crate) const LABEL: f32 = 12.0;
/// What a chip keeps at each side of its words (`starter_chip`'s `px`).
pub(crate) const PAD: f32 = S3;

/// How wide a chip is, in points of the design: its words set in the window's own font at the size the button draws them in, rounded up to a whole point as the layout takes a
/// line of text, and the room that the chip keeps at each side of them.
pub(crate) fn chip_width(window: &Window, label: &str) -> f32 {
    let run = window.text_style().to_run(label.len());
    let words = f32::from(window.text_system().shape_line(SharedString::from(label.to_string()), px(LABEL), &[run], None).width).ceil() / crate::scale::factor();
    2.0 * PAD + words
}

/// How many lines `widths` (the chips, in the order they are drawn) take in a line `line` wide when they wrap with `S2` between them and between the lines. A chip that is
/// wider than the line is cut to it (the chip has `max_w_full`), so it is a line of its own and no wider. None are no lines.
pub(crate) fn lines(line: f32, widths: &[f32]) -> usize {
    let (mut lines, mut used) = (0, 0.0f32);
    for width in widths {
        let width = width.min(line.max(0.0));
        if lines > 0 && used + S2 + width <= line {
            used += S2 + width;
        } else {
            lines += 1;
            used = width;
        }
    }
    lines
}

/// How much room `lines` lines of chips need under the block: the point that the hang is set from the block's foot, the lines with the gap between them, and the air under the
/// last of them.
pub(crate) fn need(lines: usize) -> f32 {
    if lines == 0 {
        return 0.0;
    }
    S1 + lines as f32 * CHIP_H + (lines - 1) as f32 * S2 + AIR_UNDER
}

/// Whether the chips of these `widths` stand in `room`. A pane that has not measured its room yet (the first frame) gives them theirs: they would be drawn there as they always
/// were, and the next frame says whether they stay.
pub(crate) fn stand(room: Option<Room>, widths: &[f32]) -> bool {
    let Some(room) = room else { return true };
    // A hair of slack: the room is read from a box that is laid out on whole points and a chip that fits to the point is not asked to go.
    room.under + 0.5 >= need(lines(room.line, widths))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTHS: [f32; 3] = [140.0, 190.0, 110.0];

    #[test]
    fn the_chips_wrap_the_way_a_row_that_wraps_does() {
        // All three in one line need their widths and two gaps.
        assert_eq!(lines(WIDTHS.iter().sum::<f32>() + 2.0 * S2, &WIDTHS), 1);
        // A point less and the last one goes to the next line.
        assert_eq!(lines(WIDTHS.iter().sum::<f32>() + 2.0 * S2 - 1.0, &WIDTHS), 2);
        // The first two fit together, and the third does not.
        assert_eq!(lines(140.0 + S2 + 190.0, &WIDTHS), 2);
        // None fit together: each is a line.
        assert_eq!(lines(150.0, &[140.0, 190.0, 110.0]), 3);
        // A chip wider than the line is cut to it, and it is one line.
        assert_eq!(lines(100.0, &[140.0]), 1);
        assert_eq!(lines(100.0, &[]), 0);
        // A line that has no width at all is a line for each chip, never a division by it.
        assert_eq!(lines(0.0, &WIDTHS), 3);
        assert_eq!(lines(-5.0, &WIDTHS), 3);
    }

    #[test]
    fn what_they_need_is_the_lines_with_their_gaps_and_the_air_at_both_ends() {
        assert_eq!(need(0), 0.0);
        assert_eq!(need(1), S1 + CHIP_H + AIR_UNDER);
        assert_eq!(need(3), S1 + 3.0 * CHIP_H + 2.0 * S2 + AIR_UNDER);
        // Each line costs a chip and a gap more.
        assert_eq!(need(2) - need(1), CHIP_H + S2);
    }

    #[test]
    fn they_stand_where_the_room_holds_them_and_where_it_is_not_known_yet() {
        let line = 600.0;
        // One line of them: 4 + 24 + 8.
        assert!(stand(Some(Room { under: need(1), line }), &WIDTHS));
        assert!(stand(Some(Room { under: need(1) - 0.4, line }), &WIDTHS), "a hair of slack is given");
        assert!(!stand(Some(Room { under: need(1) - 1.0, line }), &WIDTHS));
        // The same room is not enough for them when the line is narrower and they wrap into two.
        assert!(!stand(Some(Room { under: need(1), line: 400.0 }), &WIDTHS));
        assert!(stand(Some(Room { under: need(2), line: 400.0 }), &WIDTHS));
        // No room at all: none of them.
        assert!(!stand(Some(Room { under: 0.0, line }), &WIDTHS));
        // Before a frame has measured the pane they are drawn.
        assert!(stand(None, &WIDTHS));
        // An agent with no starters has nothing to give way.
        assert!(stand(Some(Room { under: 0.0, line }), &[]));
    }

    #[test]
    fn a_pane_that_grows_never_takes_them_back_and_one_that_narrows_never_gives_them_more_room() {
        // Room only ever helps: for every line, a taller pane keeps what a lower one keeps.
        for line in [120.0, 200.0, 320.0, 480.0, 640.0, 900.0] {
            let mut stood = false;
            for under in 0..400 {
                let now = stand(Some(Room { under: under as f32, line }), &WIDTHS);
                assert!(now || !stood, "{line} wide: they stood at {} and are gone at {under}", under - 1);
                stood |= now;
            }
            assert!(stood, "{line} wide: some room holds them");
        }
        // A wider line never needs more than a narrower one.
        for under in [30.0, 40.0, 60.0, 80.0, 100.0] {
            let mut stood = false;
            for line in 100..1000 {
                let now = stand(Some(Room { under, line: line as f32 }), &WIDTHS);
                assert!(now || !stood, "{under} of room: they stood in {} and are gone in {line}", line - 1);
                stood |= now;
            }
        }
    }
}

/// The room of the empty Thread as GPUI's test context draws it, with the room that the pane gives the starters told by hand (`chat_ui/window_tests/new_room_starters.rs` walks the
/// whole Thread through its sizes).
#[cfg(test)]
mod window_tests {
    use super::*;
    use crate::chat_states::window_tests::{room, spots};
    use crate::chat_states::{NOT_SENT_RECONNECTING, States};
    use gpui_kit::{Entity, TestAppContext};

    const CHIPS: [&str; 3] = ["chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests"];

    /// What the pane tells the states: the room under the block (none: not measured yet) and what could not be sent.
    fn tell(cx: &mut TestAppContext, states: &Entity<States>, room: Option<Room>, trouble: Option<&'static str>) {
        cx.update(|cx| {
            states.update(cx, |states, cx| {
                states.set_starters_room(room);
                states.trouble = trouble;
                cx.notify();
            })
        });
    }

    fn drawn(cx: &mut TestAppContext, room: &crate::chat_states::window_tests::Room) -> (usize, bool) {
        let seen = spots(cx, room.handle);
        (CHIPS.iter().filter(|name| seen.contains_key(**name)).count(), seen.contains_key("chat-state-trouble"))
    }

    #[gpui_kit::test]
    fn a_pane_with_no_room_for_the_chips_draws_none_and_still_says_what_could_not_be_sent(cx: &mut TestAppContext) {
        let room = room(cx, true, "/w", Vec::new());
        let roomy = Some(Room { under: need(1) + 20.0, line: 800.0 });
        let hardly = Some(Room { under: need(1) - 1.0, line: 800.0 });
        // The room for them, and the room before any frame has measured it: all three, and nothing said of a failure that did not happen.
        tell(cx, &room.states, roomy, None);
        assert_eq!(drawn(cx, &room), (3, false));
        tell(cx, &room.states, None, None);
        assert_eq!(drawn(cx, &room), (3, false), "a pane that is not measured yet draws them as it always did");
        // Less than they need under the block: none, and the room is empty (nothing hangs).
        tell(cx, &room.states, hardly, None);
        assert_eq!(drawn(cx, &room), (0, false));
        // A press that could not be sent says so where the chips were, with or without them.
        tell(cx, &room.states, hardly, Some(NOT_SENT_RECONNECTING));
        assert_eq!(drawn(cx, &room), (0, true), "the line is not the chips' to take away");
        tell(cx, &room.states, roomy, Some(NOT_SENT_RECONNECTING));
        assert_eq!(drawn(cx, &room), (3, true));
        // The pane grows back: they are whole again.
        tell(cx, &room.states, roomy, None);
        assert_eq!(drawn(cx, &room), (3, false));
    }

    #[gpui_kit::test]
    fn the_chips_that_wrap_in_a_narrow_line_ask_for_the_room_of_every_line(cx: &mut TestAppContext) {
        let room = room(cx, true, "/w", Vec::new());
        // In a line that holds them side by side the room for one line is enough, and in one that holds them one under the other it is not.
        tell(cx, &room.states, Some(Room { under: need(1), line: 900.0 }), None);
        assert_eq!(drawn(cx, &room).0, 3);
        tell(cx, &room.states, Some(Room { under: need(1), line: 150.0 }), None);
        assert_eq!(drawn(cx, &room).0, 0, "three lines of chips do not stand in the room of one");
        tell(cx, &room.states, Some(Room { under: need(3), line: 150.0 }), None);
        assert_eq!(drawn(cx, &room).0, 3);
    }
}
