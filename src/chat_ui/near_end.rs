//! A reader who is a few points from the end of the Thread is at its end for a row that he opens or shuts (b447, bb's #6253). The list stops
//! following at the first turn of the wheel upward, and it takes the end back only where it is drawn within a point of it (or, once his hand has
//! been still for a moment, within `RETAKE` points: `MessageScrollerState::relatch`): a row that is shut
//! in the last screen leaves the reader a little short of the end, with the list not following, and the answer that goes on grows below the bottom
//! of the list while the Thread stays where the last word was. A reader as near as that took the end back by hand before; now the press on the row
//! does it, as it is for one who followed the end all the time.
//!
//! Where the reader is, is read from the rows as the last frame drew them (`Spans::end_gap`), so that nothing here asks the list: how far below the
//! bottom of the list the last row ends, less the room that the rest leaves in a tall pane (`rest`: it is room, and the reader is as far from the end as
//! the room is not). The first turn of the wheel takes the line of the agent at work (`live_line::ROOM`) with it, and a reader is near the end if what is
//! left is `NEAR` points. What the page holds (`Page::owns_the_end`) is the page's, and a reader who is further up is where he is.

use super::*;

/// How far from the end a reader may be to be near it: bb's number for it, 25 points, over the room that the line of the agent at work keeps under the
/// last row, which the first turn of the wheel takes away before it takes a point of the rows.
const NEAR: f32 = 25.0 + live_line::ROOM;

/// What the Thread keeps under its last row while a turn is at work, besides the room of the rest: what the list keeps anyway (`END`) and the line of
/// the agent at work (`live_line::ROOM`). A reader has no more than that under the row where he is at the end.
const ROOM_UNDER: f32 = END + live_line::ROOM;

/// Whether a reader whose last row ends `gap` points below the bottom of the list (less than nothing where the room under the row is in view,
/// `Spans::end_gap`) is near the end, where `room` of what is under the row is the room of the rest. Half a point is allowed over what is kept
/// under the row, for the places that the rows are drawn at.
pub(super) fn is_near(gap: f32, room: f32) -> bool {
    (-ROOM_UNDER - 0.5..=NEAR).contains(&(gap + room))
}

impl ChatView {
    /// Whether the reader is near the end without the list following it (see `is_near`). None of it where the list follows its end (there is
    /// nothing to take back), where a page owns the end, or before the rows are drawn.
    pub(super) fn near_the_end(&self, cx: &App) -> bool {
        if self.list.read(cx).is_following_tail() || self.rest.page.owns_the_end() {
            return false;
        }
        let room = self.rest.marks.room_to();
        last_drawn(&self.slots).and_then(|last| self.spans.borrow().end_gap(last)).is_some_and(|gap| is_near(gap, room))
    }

    /// A row has been opened or shut by a press: the reader who was near the end (`near`, asked before the row changed) is taken to it, and
    /// follows it from here on, as the list does for one who never left it.
    pub(super) fn keep_the_end(&mut self, near: bool, cx: &mut Context<Self>) {
        if near {
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reader_is_near_the_end_when_the_last_row_ends_within_25_points_of_the_bottom_over_what_the_line_keeps_or_in_the_room_that_the_thread_keeps() {
        assert!(is_near(0.0, 0.0), "the end of the last row is at the bottom of the list");
        assert!(is_near(25.0, 0.0), "25 points below it");
        assert!(is_near(NEAR, 0.0), "25 points over the room of the line, which the wheel takes first");
        assert!(!is_near(NEAR + 0.5, 0.0), "more than that is up in the Thread");
        assert!(is_near(-ROOM_UNDER, 0.0), "what the Thread keeps under the last row at work, with nothing more");
        assert!(!is_near(-(ROOM_UNDER + 4.0), 0.0), "more than that in view is room that nothing in the Thread explains");
        assert!(!is_near(-300.0, 0.0), "nor is a last row that ends a screen above the bottom");
    }

    #[test]
    fn the_room_of_the_rest_in_a_tall_pane_is_room_and_not_the_distance_from_the_end() {
        assert!(is_near(-250.0, 250.0), "250 points of room under the last row, all of it the rest's, is no distance");
        assert!(is_near(-250.0 - ROOM_UNDER, 250.0), "with what the Thread keeps besides it");
        assert!(is_near(-249.5, 277.5), "a turn of the wheel of 12 points in a pane of 820, as it was measured: 28 points of what is under the row are not the room");
        assert!(!is_near(-50.0, 277.5), "a reader who is 200 points up in the room of a tall pane is up in the Thread");
        assert!(is_near(-250.0 + NEAR, 250.0), "near in it");
        assert!(!is_near(-250.0 + NEAR + 1.0, 250.0));
    }

    #[test]
    fn what_the_thread_keeps_under_its_last_row_is_what_a_pane_that_is_not_tall_has_at_work() {
        // MENDED to the new fact (b2492, his A987a): the line keeps its own room under the last row (`live_line::ROOM`, Cursor's pitch under the batch line). MENDED again (b2254): the list's own
        // room is `END`, which stands clear of the strip of facts, and no longer 24; the pin names the two parts and not their sum, which was 60. The sum of NEAR (61 over the 36 of the line) is no
        // longer pinned: it is a size of the window, and it moved with the pitch of the line (38).
        assert_eq!(ROOM_UNDER, END + live_line::ROOM, "the list's own and the line's, as a Thread at work at rest has them");
    }
}
