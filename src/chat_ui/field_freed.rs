//! What the field of a Thread tells the window of the memory that it let go of. A message of a hundred thousand bytes costs the field some sixty bytes for each byte while it is there
//! (more where it was typed key by key), and all of it is freed when the message is sent and the field is emptied. The freed pages stay with the program until the allocator is asked
//! for them (`memory::give_back`), so the program looks no smaller. The field says here that it was emptied of so much, and the window, which looks at its panes every second, takes it
//! and asks for the pages a little after, as it does after a pane has gone (`workspace/memory_notice.rs`).
//!
//! The allocator takes back the blocks that are large (more than about 128 KiB each, as the text of a very long message and what the field makes of it are) and keeps the smaller ones
//! to give out again. Measured on the resident size of the program after a message was sent and the field emptied: for 400 KB it was 65 to 178 MB over where it began (the runs differ in what
//! the allocator had kept from before) and 15 MB after the call, and for 100 KB the call took back nothing (the size before it and after it were the same, 22 to 85 MB over where it began).
//! So only the emptying of a field of that size is told.

use std::cell::Cell;

/// How many bytes of words the field must have held for its emptying to be told: below it the blocks that are freed are not large ones, and the allocator's call takes back nothing.
pub(crate) const BIG: usize = 128 * 1024;

thread_local! {
    /// Whether a field that held `BIG` bytes or more was emptied since the window last looked. The window has one thread, which says it and takes it.
    static EMPTIED: Cell<bool> = const { Cell::new(false) };
}

/// The field has just been emptied of `held` bytes of words.
pub(crate) fn emptied(held: usize) {
    if held >= BIG {
        EMPTIED.with(|emptied| emptied.set(true));
    }
}

/// Whether a big field was emptied since this was last asked: the telling is taken.
pub(crate) fn take() -> bool {
    EMPTIED.with(|emptied| emptied.replace(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_field_of_a_good_many_bytes_is_told_and_each_telling_is_taken_once() {
        assert!(!take(), "nothing was told yet");
        emptied(BIG - 1);
        assert!(!take(), "a field of a few lines frees no pages worth the allocator's call");
        emptied(BIG);
        assert!(take(), "a field of the size is told");
        assert!(!take(), "and the telling is taken");
    }
}
