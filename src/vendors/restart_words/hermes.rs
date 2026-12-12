//! The start words of Hermes Agent and what a restart makes of each, as what its card records of its start line words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, w};

pub const WORDS: &[Word] = &[
    w("--yolo", Nothing, Power),
    w("--accept-hooks", Nothing, Power),
    w("-m", One, Neutral),
    w("--model", One, Neutral),
    w("--provider", One, Neutral),
    w("--reasoning", One, Neutral),
    w("-t", One, Power),
    w("--toolsets", One, Power),
    w("-r", One, Session),
    w("--resume", One, Session),
    w("--continue", Optional, Session),
    w("--worktree", Nothing, First),
    w("--tui", Nothing, Neutral),
    w("--cli", Nothing, Neutral),
    w("--native", Nothing, Neutral),
    w("-z", One, First),
    w("--oneshot", One, First),
];
