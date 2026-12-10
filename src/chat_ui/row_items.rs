//! The items that the rows in sight are made of, kept from one frame to the next.
//!
//! The list asks for every row in sight at every frame, a scroll's or a pointer's, and a row is made from its own item, which was copied out of the log for it each time: the details and
//! the output of a call are lists of strings, so a Thread of calls paid for hundreds of small copies and frees in each frame that changed nothing. The rows of a log say when they
//! change (what `Rows::memo` keeps is let go of at the first change of them), so a copy is kept for as long as they say nothing, and the rows in sight are made from the same ones.

use crate::chat::{ChatLog, Item};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// The name under which the rows of a log keep the token that says they are as they were (`Rows::memo`).
const EPOCH: &str = "row_items";

/// The most copies kept: more than the rows that a pane shows at once, and what a long scroll comes to past that is let go of, so that a Thread the window does not draw holds a few
/// screens of rows at most.
const MOST: usize = 96;

/// The copies of the items that the rows in sight were made from, and the token of the rows that they were copied from.
#[derive(Default)]
pub(super) struct RowItems {
    epoch: Option<Arc<()>>,
    held: HashMap<usize, Rc<Item>>,
}

impl RowItems {
    /// The item at `ix`, as the row of it is made from it: the copy that was made for the last frame while nothing has changed the rows of `log` since, and a new one when something did.
    pub(super) fn item_of(&mut self, log: &ChatLog, ix: usize) -> Option<Rc<Item>> {
        // The token is new at the first change of the rows, and the copies stand for the rows that the token was made for: while the token is held here no other can have its address.
        let epoch: Arc<()> = log.items.memo(EPOCH, |_| Arc::new(()));
        if !self.epoch.as_ref().is_some_and(|held| Arc::ptr_eq(held, &epoch)) {
            self.held.clear();
            self.epoch = Some(epoch);
        }
        if let Some(item) = self.held.get(&ix) {
            return Some(item.clone());
        }
        let item = Rc::new(log.items.get(ix)?.clone());
        if self.held.len() >= MOST {
            self.held.clear();
        }
        self.held.insert(ix, item.clone());
        Some(item)
    }

    /// How many copies are held, for a test.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.held.len()
    }
}
