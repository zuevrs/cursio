//! The box that holds what the user said, as plain data and plain functions, so that it is tested without a window (`chat_ui::user_row`
//! draws it): when his words are too long to be shown whole, the room that the corner of the box (the time, Copy and the arrow back)
//! takes from the last line of the words, whether the corner is there for good, and which of the open boxes a turn that was taken back
//! lets go of.

use super::{PROSE, PROSE_LINE, S4, STRIP};
use crate::chat::Item;
use std::collections::HashSet;

/// How many lines of his words the box shows while it is cut: three and a half, as Cursor's does. The half line, faded into the box,
/// is what says that there is more.
pub(super) const CUT_LINES: f32 = 3.5;

/// How high his words are while the box is cut: 68 points.
pub(super) const CUT_HEIGHT: f32 = PROSE * PROSE_LINE * CUT_LINES;

/// How high the fade is, in the words, above the place where they are cut. The box's own padding below it is the same tone, whole.
pub(super) const FADE: f32 = 24.0;

/// The room that the box leaves at its left, so that it is as wide as the column but for this. It is the column's own margin (`S4`: each
/// row of the list is set in by it) once on each side, 32 points, which is also the least that Cursor keeps (`max(32px, ...)`). The box
/// stands at the right edge, so all of the room is at its left, and a pane that is narrow loses nothing more than this.
pub(super) const INSET: f32 = 2.0 * S4;

/// How wide the corner of the box is, at the most: the time of day (`META` words, 40 points with the room round them) and three round
/// buttons of `STRIP` with the 2 points between them (`chat_msgs::actions` gives his message three while the agent is idle: Copy, Quote,
/// and the arrow back). The words keep this much clear at the end of their last line. It is one number for every state, so that the
/// words do not wrap again when the agent begins its turn and the arrow goes.
pub(super) const CORNER_ROOM: f32 = 40.0 + 3.0 * STRIP + 2.0 * 2.0;

/// The most characters of the prose that a line of the box holds, in the widest column there is: `COLUMN` less the inset and the box's
/// padding of `S3` on each side is 724 points, and the narrowest characters of the prose font (an `i`, a `t`, a space) are 5.2 points at
/// 13. See `user_fold`.
const LINE_CHARS: usize = 140;

/// What the corner's room is spent in at the end of the words: an em space is as wide as the type is high, in any font that has it, and
/// the library wraps a line between one such character and the next (it breaks a line before any character that is no letter and no
/// space), so the run is not held together. See `with_corner_room`.
const EM_SPACE: char = '\u{2003}';

/// How many lines his words take, at the least: each line that he ended by hand is one, and a line of more than `LINE_CHARS` characters
/// takes as many as it needs.
fn lines_at_least(words: &str) -> usize {
    words.trim_end().lines().map(|line| line.chars().count().div_ceil(LINE_CHARS).max(1)).sum()
}

/// Whether his words are too long to be shown whole: more than three and a half lines (`CUT_LINES`), so that the box is cut and a press
/// on it opens it.
///
/// A rule of the words alone, and not a measure of the text as it is laid out, on purpose. The list builds a row before it knows how wide
/// the column is, and what is decided here changes what is drawn (the cut, the fade, what a press does), so it has to be the same in every
/// pane. It is made never to say "long" of words that the widest column shows in fewer than four lines (`LINE_CHARS` is the most that such
/// a line holds), so a box is never faded that has nothing under its fade. The words that a narrow pane wraps into more lines than are
/// counted here are not cut there: they are shown whole, as every message of his was before.
pub(super) fn user_fold(words: &str) -> bool {
    lines_at_least(words) as f32 > CUT_LINES
}

/// His words, set so that the last line of them leaves the room that the corner of the box needs at the bottom right, where the time,
/// Copy and the arrow stand over it. There is no way in the library to float a box into the end of a line, so the words end in a run of
/// em spaces as wide as the corner: where the last line has that much room left, the run is on it; where it has not, the run wraps to a
/// line of its own, which is where the corner then stands, clear of the words. Trailing blank lines are let go: the corner has the last line.
pub(super) fn with_corner_room(words: &str) -> String {
    let mut set = words.trim_end().to_string();
    set.extend(std::iter::repeat_n(EM_SPACE, (CORNER_ROOM / PROSE).ceil() as usize));
    set
}

/// The name by which the open state of the box at `ix` is kept among what the user opened (`ChatView::toggle`), and by which a script
/// knows its press target.
pub(super) fn key(ix: usize) -> String {
    format!("user-{ix}")
}

/// Whether the message at `ix` is the one that began the last turn that is over: the last thing that the user said (a message that waits
/// is not yet said) is it, and a footer ends the turn that follows. The corner of its box is there for good, as the buttons under the last
/// answer are, where the corner of the others shows when the pointer is on them.
pub(super) fn begins_last_turn(items: &[Item], ix: usize) -> bool {
    items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })) == Some(ix)
        && items[ix + 1..].iter().any(|item| matches!(item, Item::Footer { .. }))
}

/// A conversation that was taken back to `keep` items lets go of the boxes that were open after it: the places are the next messages'.
pub(super) fn forget_from(opened: &mut HashSet<String>, keep: usize) {
    opened.retain(|opened| !opened.strip_prefix("user-").and_then(|at| at.parse::<usize>().ok()).is_some_and(|at| at >= keep));
}

#[cfg(test)]
mod tests {
    use super::super::{COLUMN, S2};
    use super::*;
    use crate::chat::How;

    fn lines(count: usize) -> String {
        (1..=count).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn words_are_cut_when_they_take_more_than_three_and_a_half_lines() {
        assert!(!user_fold(""));
        assert!(!user_fold("fix the build"));
        assert!(!user_fold(&lines(3)), "three lines are shown whole");
        assert!(user_fold(&lines(4)), "a fourth line is more than the half line that the cut leaves");
        assert!(user_fold(&lines(40)));
        // Blank lines are lines too, and the ones at the end are not: they are let go.
        assert!(user_fold("a\n\n\nb"));
        assert!(!user_fold("a\nb\nc\n\n\n"));
        assert!(!user_fold("a\nb\nc\n   \n"));
    }

    #[test]
    fn a_line_longer_than_a_line_of_the_widest_column_counts_as_the_lines_it_needs() {
        let line = |chars: usize| "word ".repeat(chars / 5 + 1).chars().take(chars).collect::<String>();
        assert!(!user_fold(&line(LINE_CHARS)), "one full line is one line");
        assert!(!user_fold(&line(LINE_CHARS * 3)), "three full lines are three");
        assert!(user_fold(&line(LINE_CHARS * 3 + 1)), "a character past the third is a fourth");
        assert!(user_fold(&format!("{}\nand then\nthis", line(LINE_CHARS * 2 + 1))), "a hard line break is a line of its own");
    }

    #[test]
    fn what_is_counted_is_characters_and_not_bytes() {
        // 140 characters of 3 bytes each are one line of the box; counted by bytes they would be three.
        assert!(!user_fold(&"\u{3042}".repeat(LINE_CHARS)));
        assert!(!user_fold("\u{1F600}\n\u{1F600}\n\u{1F600}"));
    }

    #[test]
    fn the_cut_is_three_and_a_half_lines_of_the_prose_which_is_68_points() {
        assert_eq!(CUT_LINES, 3.5);
        assert!((CUT_HEIGHT - 68.25).abs() < 1e-4, "{CUT_HEIGHT}");
        assert!(FADE < CUT_HEIGHT && FADE > PROSE * PROSE_LINE, "the fade takes most of the last line and not the lines above it");
    }

    #[test]
    fn the_inset_is_the_margin_of_the_column_on_both_sides_and_what_is_left_holds_the_words() {
        assert_eq!(INSET, 32.0);
        assert_eq!(INSET, 2.0 * S4, "the column's own padding, once on each side");
        // The narrowest pane that is looked at is 360 points; its column is 360 less the margin on each side, and the box is that less the inset.
        let box_at_360 = 360.0 - 2.0 * S4 - INSET;
        assert!(box_at_360 > CORNER_ROOM + 2.0 * S2, "a box of {box_at_360} points holds its corner and some words");
        assert!(COLUMN - INSET > box_at_360);
    }

    #[test]
    fn the_last_line_leaves_the_room_of_the_corner_and_nothing_else_changes() {
        let set = with_corner_room("fix the build");
        let room = set.chars().rev().take_while(|c| *c == EM_SPACE).count();
        assert_eq!(set.trim_end_matches(EM_SPACE), "fix the build");
        assert!(room as f32 * PROSE >= CORNER_ROOM, "{room} em spaces are {} points; the corner needs {CORNER_ROOM}", room as f32 * PROSE);
        assert!((room as f32 - 1.0) * PROSE < CORNER_ROOM, "and not a space more than it takes");
        // Blank lines at the end are let go so that the corner is on the last line of words, and the lines inside are kept as they are.
        assert_eq!(with_corner_room("a\n\nb\n\n\n"), with_corner_room("a\n\nb"));
        assert!(with_corner_room("a\n\nb").starts_with("a\n\nb"));
        assert_eq!(with_corner_room("").trim_end_matches(EM_SPACE), "");
    }

    #[test]
    fn the_corner_is_wide_enough_for_the_time_and_the_longest_list_of_buttons_that_a_message_of_his_has() {
        use crate::chat_msgs::{Action, Now, actions};
        let his = Item::User { text: "hi".into(), queued: false, files: Vec::new() };
        let most = [Now { open: true, busy: false, can_fork: false }, Now { open: true, busy: false, can_fork: true }]
            .into_iter()
            .map(|now| actions(&his, false, now).len())
            .max()
            .unwrap();
        let wanted = 40.0 + most as f32 * STRIP + (most as f32 - 1.0) * 2.0;
        assert!(CORNER_ROOM >= wanted, "the corner needs {wanted} for {most} buttons and the time, and is given {CORNER_ROOM}");
    }

    #[test]
    fn the_corner_is_there_for_good_only_on_the_message_that_began_the_last_turn_that_is_over() {
        let said = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
        let waits = |text: &str| Item::User { text: text.into(), queued: true, files: Vec::new() };
        let footer = || Item::Footer { how: How::Fine, words: "done".into(), secs: 1 };
        let items = vec![said("one"), Item::Said("a".into()), footer(), said("two"), Item::Said("b".into()), footer()];
        assert!(!begins_last_turn(&items, 0), "an older turn: the corner shows when it is pointed at");
        assert!(begins_last_turn(&items, 3));
        assert!(!begins_last_turn(&items, 1), "an answer is no message of his");
        // A turn that goes on has no footer yet: nothing is for good while the agent works.
        let going = vec![said("one"), Item::Said("a".into()), footer(), said("two"), Item::Said("b".into())];
        assert!(!begins_last_turn(&going, 3));
        // A message that waits is not yet said: the last turn is still the one before it.
        let waiting = vec![said("one"), Item::Said("a".into()), footer(), waits("later")];
        assert!(begins_last_turn(&waiting, 0));
        assert!(!begins_last_turn(&waiting, 3));
        assert!(!begins_last_turn(&[], 0));
    }

    #[test]
    fn a_conversation_taken_back_lets_go_of_the_boxes_that_were_open_after_the_place_it_went_back_to() {
        let mut opened: HashSet<String> = ["user-0", "user-4", "user-12", "thought-7", "fold-3"].into_iter().map(String::from).collect();
        forget_from(&mut opened, 4);
        let mut left: Vec<_> = opened.into_iter().collect();
        left.sort();
        assert_eq!(left, ["fold-3", "thought-7", "user-0"], "the boxes from 4 on are gone; what is not a box is not touched");
        assert_eq!(key(12), "user-12");
    }
}
