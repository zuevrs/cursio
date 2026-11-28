//! Where the list of offers stands: at the word that is being completed (his A1149c, as Cursor's typeahead does: its menu is anchored to the box of the typed `@` and its left edge is the `@`'s;
//! it moves left where it would pass the right edge). Before this the list stood at the field's left edge over the whole card, so a `@` typed on the fourth line of a long message had its list
//! far from the letter that asked for it. The list stands OVER the line, as it always stood (and as Cursor's does in a Thread at the foot of its window, where nothing is under the field): the
//! field of an empty Thread comes down for the room that the list needs over it (`newroom`), and a list that stood under the line in the middle of the pane would be moved over it in the
//! middle of that move. It goes under the line only where the head of the pane leaves it no room over.
//!
//! A word on the first line of the field is not placed from the letter's top: the list stands over the card, in the frame of the card's own layout (`view_offers.rs`), as it always stood, so that it
//! goes with a field that glides (the letter's place is what the frame before drew, and a field that moves forty points in a frame would leave the list behind); only its left edge is the word's, and
//! that is said in the window's points, as the rule below gives it, and not as a distance from the card's edge (the text of the card of one row stands after the `+`, not a fixed way in from it). The
//! rule below is for a word on a later line, and for the left edge and the width of all of them.
//!
//! This is the rule only, in real points of the window (what `range_to_bounds` of the field says and what the pane drew); the window's part is `view_offers.rs`.

/// The word that is completed, as the field drew it: the left edge of its first letter and the top and bottom of its line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct Typed {
    pub left: f32,
    pub top: f32,
    pub bottom: f32,
    /// Whether the word is on the first line of the field: the list then stands over the card (`view_offers.rs`), and not over the letter.
    pub first_line: bool,
}

/// Where the list goes: its left edge, its width, the edge that it hangs from (its bottom where it stands over the line, its top where it stands under it) and which of the two it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::chat_ui) struct Place {
    pub left: f32,
    pub width: f32,
    pub edge: f32,
    pub below: bool,
}

/// The place of a list `size` (width, height) for the word `typed`, in a pane that reaches from `pane.0` to `pane.1` across and between the heights `reach.0` (the top of the Thread's list: the list
/// does not stand over the head of the pane) and `reach.1` (the foot of the window). `gap` is the room between the list and the line, `margin` the room it keeps from the edges.
pub(in crate::chat_ui) fn place(typed: Typed, size: (f32, f32), pane: (f32, f32), reach: (f32, f32), gap: f32, margin: f32) -> Place {
    let room = (pane.1 - pane.0 - 2.0 * margin).max(0.0);
    let width = size.0.min(room);
    // The left edge is the word's, and moves left where the list would pass the pane's right edge.
    let most = (pane.1 - margin - width).max(pane.0 + margin);
    let left = typed.left.clamp(pane.0 + margin, most);
    let over = typed.top - reach.0;
    let under_top = typed.bottom + gap;
    let under = reach.1 - margin - under_top;
    // Over the line wherever the head of the pane leaves room for the list (the field of an empty Thread is brought down to where its list has that room and no more, so a list that has just
    // the room fits); under it only where it does not, and the window has more room under the line than there is over it.
    if over < size.1 && (under >= size.1 || under > over) {
        return Place { left, width, edge: under_top, below: true };
    }
    // `gap` over the line, and lower with less of it where the head leaves less than the list and the gap together; where it fits nowhere it hangs from the gap and reaches over the head.
    let hang = typed.top - gap;
    let edge = if over >= size.1 { hang.max(reach.0 + size.1) } else { hang };
    Place { left, width, edge, below: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANE: (f32, f32) = (200.0, 1000.0);

    fn word(left: f32, top: f32) -> Typed {
        Typed { left, top, bottom: top + 22.0, first_line: false }
    }

    #[test]
    fn the_list_stands_at_the_left_edge_of_the_word_and_over_its_line_whether_or_not_the_window_has_room_under_it() {
        let low = place(word(420.0, 600.0), (300.0, 200.0), PANE, (0.0, 700.0), 8.0, 8.0);
        assert_eq!(low, Place { left: 420.0, width: 300.0, edge: 592.0, below: false });
        let roomy = place(word(420.0, 300.0), (300.0, 200.0), PANE, (0.0, 900.0), 8.0, 8.0);
        assert_eq!(roomy, Place { left: 420.0, width: 300.0, edge: 292.0, below: false }, "room under the line does not take the list from over it, where the field of an empty Thread has brought it");
    }

    #[test]
    fn a_word_near_the_right_edge_moves_the_list_left_and_one_near_the_left_edge_keeps_its_margin() {
        let near_right = place(word(950.0, 600.0), (300.0, 200.0), PANE, (0.0, 900.0), 8.0, 8.0);
        assert_eq!(near_right.left, 1000.0 - 8.0 - 300.0, "it ends a margin inside the pane");
        let near_left = place(word(190.0, 600.0), (300.0, 200.0), PANE, (0.0, 900.0), 8.0, 8.0);
        assert_eq!(near_left.left, 208.0, "and begins a margin inside it");
    }

    #[test]
    fn a_pane_narrower_than_the_list_gives_it_the_pane_less_the_margins() {
        let place = place(word(260.0, 600.0), (300.0, 200.0), (200.0, 420.0), (0.0, 900.0), 8.0, 8.0);
        assert_eq!((place.left, place.width), (208.0, 204.0));
    }

    #[test]
    fn a_list_that_has_just_the_room_the_head_leaves_stands_as_low_as_it_must_and_not_over_the_head() {
        // A list of 280 under a head at 0 and over a line at 287 has 7 points to spare of the gap: its foot is at 280, a point lower than the gap puts it, and its top is the head's.
        let tight = place(word(420.0, 287.0), (300.0, 280.0), PANE, (0.0, 520.0), 8.0, 8.0);
        assert_eq!(tight, Place { left: 420.0, width: 300.0, edge: 280.0, below: false });
        let roomier = place(word(420.0, 290.0), (300.0, 280.0), PANE, (0.0, 520.0), 8.0, 8.0);
        assert_eq!(roomier.edge, 282.0, "with the room it keeps the whole gap: its foot is the gap over the line");
    }

    #[test]
    fn where_the_head_leaves_no_room_over_the_line_the_list_goes_under_it_and_where_neither_has_it_the_larger_room_is_taken() {
        let near_the_head = place(word(420.0, 120.0), (300.0, 200.0), PANE, (0.0, 900.0), 8.0, 8.0);
        assert_eq!(near_the_head, Place { left: 420.0, width: 300.0, edge: 150.0, below: true }, "a line near the head, with room under it: under it");
        let both_short = place(word(420.0, 120.0), (300.0, 200.0), PANE, (0.0, 300.0), 8.0, 8.0);
        assert!(both_short.below, "neither has the room and the room under the line is the larger: under it");
        let tight = place(word(420.0, 200.0), (300.0, 200.0), PANE, (0.0, 300.0), 8.0, 8.0);
        assert!(!tight.below, "a list that has the room over the line with none to spare stays over it, where it stood before");
    }

    #[test]
    fn the_list_does_not_stand_over_the_head_of_the_pane_where_it_fits_under_it() {
        // The pane's list begins at 100: a line at 250 has 150 over it from the head (less than the list) and 12 under it (the window ends at 300), so the list is where the room is larger.
        let low = place(word(420.0, 250.0), (300.0, 200.0), PANE, (100.0, 300.0), 8.0, 8.0);
        assert!(!low.below, "the room over the line is the larger one, though not enough: over it");
        let roomy = place(word(420.0, 400.0), (300.0, 200.0), PANE, (100.0, 500.0), 8.0, 8.0);
        assert!(!roomy.below && roomy.edge - 200.0 >= 100.0, "room enough between the head and the line: over it, and under the head of the pane");
    }
}
