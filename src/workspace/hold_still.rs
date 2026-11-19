//! A list that holds still while the pointer is on it (`b2855`, his A1011b).
//!
//! The list of tabs at the side (with the eye on and `Needs you` first, `eye_group`) and the rows of the agents at work in the Sessions panel are put in the one order of
//! what each of them wants of the person (`activity::rank`: what asks, then what failed, then what finished and was not seen, then what carries on). That order is right while
//! a person looks at it and wrong under their hand: a row whose agent began to ask went to the top as the pointer was on its way to the row that had been there.
//!
//! So while the pointer is on a list, the list keeps the order it had when the pointer came. What is held is the RANK of each row and not the order, so the sort is the one that
//! every frame makes and a row that is new takes its place by the rank that it has now. A row whose state changed shows it where it stands (its dot, its word, its line:
//! those are read live); it takes its new place when the pointer leaves, and the plate of the tab in front goes along with its row (`build289_vertical_list_glide`).
//!
//! The pointer is told by the list's own `on_hover` (`pointer`), which is also told when the pointer leaves the window; a list that is not drawn has no pointer on it (`away`),
//! as the strip over the heads has none when its box is not there (`head_sensor`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::Hash;

/// What a list keeps while the pointer is on it: the rank that each of its rows had when the pointer came.
pub(super) struct Hold<K> {
    /// The pointer is on the list (told by its `on_hover`).
    pointed: Cell<bool>,
    /// What each row ranked when the pointer came, for as long as it stays on the list; none while it is away.
    held: RefCell<Option<HashMap<K, u8>>>,
}

impl<K> Default for Hold<K> {
    fn default() -> Self {
        Hold { pointed: Cell::new(false), held: RefCell::new(None) }
    }
}

impl<K: Hash + Eq> Hold<K> {
    /// The pointer came onto the list or left it. True where that is news: the window draws again, which is when the ranks are taken or let go.
    pub(super) fn pointer(&self, on: bool) -> bool {
        self.pointed.replace(on) != on
    }

    /// The list is not drawn: no pointer is on it, and what it held is let go.
    pub(super) fn away(&self) {
        self.pointed.set(false);
        self.held.borrow_mut().take();
    }

    /// The list is being drawn. With the pointer on it and nothing held yet, `now` is asked for the ranks that its rows have, and they are held; with the pointer away, what was held
    /// is let go, so that this frame puts the rows in the order they are in. `now` is not asked in any other frame.
    pub(super) fn follow(&self, now: impl FnOnce() -> Vec<(K, u8)>) {
        let on = self.pointed.get();
        let holds = self.held.borrow().is_some();
        if on && !holds {
            let ranks = now().into_iter().collect();
            *self.held.borrow_mut() = Some(ranks);
        } else if !on && holds {
            self.held.borrow_mut().take();
        }
    }

    /// The rank that orders the row of `key`: the one it had when the pointer came, or `live` where the list is not held or the row was not there.
    pub(super) fn rank(&self, key: &K, live: u8) -> u8 {
        self.held.borrow().as_ref().and_then(|held| held.get(key).copied()).unwrap_or(live)
    }

    /// Whether the order is held now.
    #[cfg(test)]
    pub(super) fn holds(&self) -> bool {
        self.held.borrow().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_the_pointer_is_not_on_is_ranked_by_what_its_rows_are_now_and_nothing_is_asked() {
        let hold = Hold::<u64>::default();
        hold.follow(|| panic!("the ranks are asked for only when the pointer comes"));
        assert_eq!((hold.rank(&1, 3), hold.rank(&2, 0)), (3, 0));
        assert!(!hold.holds());
    }

    #[test]
    fn the_ranks_that_the_rows_have_when_the_pointer_comes_are_the_ones_they_keep_until_it_leaves() {
        let hold = Hold::<u64>::default();
        assert!(hold.pointer(true), "coming onto the list is news");
        assert!(!hold.pointer(true), "being on it again is none");
        // Nothing is held until a frame draws the list: the pointer's news only asks for that frame.
        assert!(!hold.holds());
        hold.follow(|| vec![(1, 3), (2, 3)]);
        assert!(hold.holds());
        // Row 2 asks now and ranks 0 live: it keeps the 3 it had. Row 3 was not there when the pointer came and ranks as it is.
        assert_eq!((hold.rank(&1, 3), hold.rank(&2, 0), hold.rank(&3, 2)), (3, 3, 2));
        // The frames after it do not take the ranks again: what was held was held at the first.
        hold.follow(|| panic!("held already"));
        assert_eq!(hold.rank(&2, 0), 3);
        // The pointer leaves: the next frame lets go, and the rows are what they are.
        assert!(hold.pointer(false), "leaving is news");
        assert_eq!(hold.rank(&2, 0), 3, "still held until the frame that lets go draws");
        hold.follow(|| panic!("nothing is asked on the way out"));
        assert!(!hold.holds());
        assert_eq!(hold.rank(&2, 0), 0);
    }

    #[test]
    fn a_list_that_is_not_drawn_has_no_pointer_on_it_and_holds_nothing() {
        let hold = Hold::<u64>::default();
        hold.pointer(true);
        hold.follow(|| vec![(1, 3)]);
        hold.away();
        assert!(!hold.holds());
        // A pointer that is on a list that comes back is told by the list again, and the answer is not left at "on".
        hold.follow(|| panic!("the pointer is not on the list that came back until it says so"));
        assert!(hold.pointer(true));
    }
}
