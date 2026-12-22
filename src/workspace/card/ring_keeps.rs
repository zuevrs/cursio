//! The ring of the keys on the Sessions list stays on the session it is on while the list changes under it. The first rows, the whole list and what the agents told come one after another and
//! put sessions above the ring: a ring that stood on the number of its row would be on another session by the time Return is pressed, and Return would open that one. A stop is told by what it is,
//! a session by its key (an agent and an id, so that two sessions of one title are two stops) and a line at the foot by what it does, and the ring goes where its stop stands now.

use super::*;

/// The stop that the ring was on before a list landed: what it is called, and the number it had in the walk of the keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RingWas {
    name: String,
    at: usize,
}

/// Where the ring stands once the list has landed: the number that its stop has now. A stop that is still at its number keeps the ring, and one that is gone leaves the ring at its number, on whatever
/// stands there (the next row, as when a row is put away; the keys hold a number that is too far to the stops there are).
pub(super) fn ring_place(was: &RingWas, stops: &[String]) -> usize {
    if stops.get(was.at) == Some(&was.name) {
        return was.at;
    }
    stops.iter().position(|name| *name == was.name).unwrap_or(was.at)
}

impl Workspace {
    /// The stops of the walk of the keys by their names, in the order they are walked: the earlier sessions by their keys, then the lines at the foot of the list (`sessions_list_key`). The agents at
    /// work are no stops of the list (`running_shown`).
    fn ring_stops(&self, root: &Path, cx: &mut Context<Self>) -> Vec<String> {
        let rows = self.shown_earlier_rows(root, cx);
        let foot = self.sessions_tail(root, cx);
        rows.into_iter().map(|(item, _)| item.key).chain(foot.iter().map(|stop| format!("{stop:?}"))).collect()
    }

    /// The stop that the ring is on before a list lands, when the keys have been used on the rows and a stop is there to be on.
    pub(super) fn ring_was(&self, cx: &mut Context<Self>) -> Option<RingWas> {
        if !self.files.card.ring_engaged {
            return None;
        }
        let root = self.sessions_root()?;
        let at = self.files.card.session_pick;
        let name = self.ring_stops(&root, cx).into_iter().nth(at)?;
        Some(RingWas { name, at })
    }

    /// A list landed: the ring is on the stop that it was on, wherever that stands now.
    pub(super) fn ring_stays(&mut self, was: Option<RingWas>, cx: &mut Context<Self>) {
        let Some(was) = was else { return };
        let Some(root) = self.sessions_root() else { return };
        let stops = self.ring_stops(&root, cx);
        self.files.card.session_pick = ring_place(&was, &stops);
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_tail::Tail;
    use super::*;

    fn stops(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn was(name: &str, at: usize) -> RingWas {
        RingWas { name: name.to_string(), at }
    }

    #[test]
    fn the_ring_stays_on_its_session_when_sessions_land_above_it() {
        assert_eq!(ring_place(&was("b", 1), &stops(&["new", "a", "b", "c"])), 2);
        assert_eq!(ring_place(&was("b", 1), &stops(&["x", "y", "a", "b", "c"])), 3);
    }

    #[test]
    fn the_ring_follows_its_session_up_as_well_as_down() {
        assert_eq!(ring_place(&was("c", 2), &stops(&["c", "a", "b"])), 0, "a session that was pinned stands first");
        assert_eq!(ring_place(&was("c", 3), &stops(&["a", "c", "d"])), 1, "and one that rows were taken from above");
    }

    #[test]
    fn a_ring_whose_session_has_not_moved_stays_where_it_is() {
        assert_eq!(ring_place(&was("b", 1), &stops(&["a", "b", "c"])), 1);
        assert_eq!(ring_place(&was("a", 0), &stops(&["a"])), 0);
    }

    #[test]
    fn a_ring_whose_session_is_gone_stays_at_its_number() {
        assert_eq!(ring_place(&was("b", 1), &stops(&["a", "c"])), 1, "the next row has it, as when a row is put away");
        assert_eq!(ring_place(&was("c", 2), &stops(&["a", "b"])), 2, "a number past the stops is left to the keys, which hold it to the stops there are");
        assert_eq!(ring_place(&was("a", 0), &[]), 0);
    }

    #[test]
    fn a_ring_on_a_line_at_the_foot_stays_on_that_line_when_the_rows_above_it_grow() {
        let more = format!("{:?}", Tail::More);
        assert_eq!(ring_place(&was(&more, 3), &stops(&["a", "b", "c", "d", "e", more.as_str()])), 5);
        assert_ne!(format!("{:?}", Tail::More), format!("{:?}", Tail::Untitled), "the lines at the foot are told apart");
    }

    #[test]
    fn a_session_is_told_by_its_key_and_not_by_its_title() {
        let (one, other) = (crate::sessions::name_key(crate::sessions::Product::Claude, "one"), crate::sessions::name_key(crate::sessions::Product::Claude, "other"));
        assert_ne!(one, other);
        assert_eq!(ring_place(&was(&other, 1), &stops(&[one.as_str(), other.as_str()])), 1, "two sessions of one title are two stops, and the ring is on the one it was on");
        assert_eq!(ring_place(&was(&other, 0), &stops(&[one.as_str(), other.as_str()])), 1);
    }
}
