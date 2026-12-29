//! The start words of Devin and what a restart makes of each, as what its card records of its start line words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, v, w};

pub const WORDS: &[Word] = &[
    v("--permission-mode", One, "auto", Holds),
    v("--permission-mode", One, "normal", Holds),
    v("--permission-mode", One, "accept-edits", Power),
    v("--permission-mode", One, "smart", Power),
    v("--permission-mode", One, "dangerous", Power),
    v("--permission-mode", One, "yolo", Power),
    v("--permission-mode", One, "bypass", Power),
    v("--permission-mode", One, "autonomous", Power),
    w("--model", One, Neutral),
    w("--prompt-file", One, First),
    w("--resume", One, Session),
    w("--continue", Nothing, Session),
];
