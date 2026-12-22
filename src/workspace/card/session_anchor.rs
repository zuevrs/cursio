//! Keeping a list of sessions that is scrolled down where the person left it when rows land above the view or move there: a read that found newer sessions, what the agents told, the marks that
//! another window made. The rows that the last frame drew first are held with how far down the section each stood; when something has landed since, the list is turned by what the first of
//! them that is still listed has moved (`earlier_section`), so the rows in view stay where they were, under a pointer that rests as well.

/// How many of the rows that were drawn first are held: the first may be gone (archived) and the next one holds the place then.
pub(super) const HELD: usize = 3;

/// A list that is scrolled less than this, in design points, is at its top: what lands there is meant to be seen, and the list stays at its top.
pub(super) const AWAY: f32 = 8.0;

/// The rows that the last frame drew first, by their sessions, each with how far down the section it stood (design points), and how many times something had landed in the list by then.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Held {
    arrivals: u64,
    rows: Vec<(String, f32)>,
}

impl Held {
    /// Holds what the last frame drew first. Nothing is written while it is what is held already, so a frame that is drawn again costs no more than the comparison.
    pub(super) fn keep(&mut self, arrivals: u64, rows: &[(&str, f32)]) {
        let same = self.arrivals == arrivals
            && self.rows.len() == rows.len()
            && self.rows.iter().zip(rows).all(|((held, at), (now, there))| held.as_str() == *now && (at - there).abs() < 0.5);
        if !same {
            self.arrivals = arrivals;
            self.rows = rows.iter().map(|(key, at)| (key.to_string(), *at)).collect();
        }
    }

    /// By how much the list is to be turned, down being more, for the rows in view to stay where they were: what the first held row that is still listed has moved, where `now` says how far down
    /// the section a session stands now. `None` when nothing has landed since the rows were held (the person's own scrolling is no change), when none of them is listed any more, or when
    /// they have not moved.
    pub(super) fn turn(&self, arrivals: u64, now: impl Fn(&str) -> Option<f32>) -> Option<f32> {
        if self.arrivals == arrivals {
            return None;
        }
        self.rows.iter().find_map(|(key, was)| now(key).map(|at| at - was)).filter(|turn| turn.abs() >= 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(arrivals: u64, rows: &[(&str, f32)]) -> Held {
        let mut held = Held::default();
        held.keep(arrivals, rows);
        held
    }

    /// Where the sessions of a list stand now.
    fn standing<'a>(places: &'a [(&'a str, f32)]) -> impl Fn(&str) -> Option<f32> + 'a {
        move |key| places.iter().find(|(name, _)| *name == key).map(|(_, at)| *at)
    }

    #[test]
    fn rows_that_land_above_turn_the_list_by_what_the_first_held_row_moved() {
        let held = held(1, &[("a", 100.0), ("b", 140.0)]);
        assert_eq!(held.turn(2, standing(&[("a", 220.0), ("b", 260.0)])), Some(120.0), "three rows of forty came in above them");
    }

    #[test]
    fn rows_that_land_below_or_a_list_that_is_the_same_turn_nothing() {
        let held = held(1, &[("a", 100.0), ("b", 140.0)]);
        assert_eq!(held.turn(2, standing(&[("a", 100.0), ("b", 140.0)])), None, "the rows are where they were");
        assert_eq!(held.turn(2, standing(&[("a", 100.2), ("b", 140.2)])), None, "a move of less than half a point is not a move");
    }

    #[test]
    fn the_person_scrolling_is_no_change_of_the_list() {
        let held = held(3, &[("a", 100.0)]);
        assert_eq!(held.turn(3, standing(&[("a", 400.0)])), None, "nothing landed since the rows were held, wherever they stand");
    }

    #[test]
    fn the_next_held_row_holds_the_place_when_the_first_is_gone() {
        let held = held(1, &[("a", 100.0), ("b", 140.0), ("c", 180.0)]);
        assert_eq!(held.turn(2, standing(&[("b", 100.0), ("c", 140.0)])), Some(-40.0), "the first is archived: the second moved up by one row");
    }

    #[test]
    fn no_held_row_that_is_listed_any_more_leaves_the_list_where_it_is() {
        let held = held(1, &[("a", 100.0), ("b", 140.0)]);
        assert_eq!(held.turn(2, standing(&[("x", 100.0)])), None);
        assert_eq!(Held::default().turn(2, standing(&[("a", 100.0)])), None, "no frame was drawn yet");
    }

    #[test]
    fn a_frame_that_is_drawn_again_leaves_what_is_held_alone_and_another_one_replaces_it() {
        let mut held = held(1, &[("a", 100.0), ("b", 140.0)]);
        let before = format!("{held:?}");
        held.keep(1, &[("a", 100.2), ("b", 140.0)]);
        assert_eq!(format!("{held:?}"), before, "the same rows in the same places");
        held.keep(1, &[("b", 140.0), ("c", 180.0)]);
        assert_eq!(held.turn(2, standing(&[("b", 240.0)])), Some(100.0), "the list was scrolled by a row and the rows drawn first are others now");
        held.keep(2, &[("b", 240.0)]);
        assert_eq!(held.turn(2, standing(&[("b", 240.0)])), None, "what was held at the arrival is held for the next one");
    }
}
