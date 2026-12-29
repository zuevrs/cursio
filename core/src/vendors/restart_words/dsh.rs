//! The start words of dsh and what a restart makes of each, as its own `--help` words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, w};

pub const WORDS: &[Word] = &[
    w("--profile", One, Neutral),
    w("--patch", One, Power),
    w("--from-default-profile", One, First),
];
