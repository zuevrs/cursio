//! The start words of Droid and what a restart makes of each, as what its card records of its start line words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, v, w};

pub const WORDS: &[Word] = &[
    v("--auto", One, "low", Power),
    v("--auto", One, "medium", Power),
    v("--auto", One, "high", Power),
    w("--skip-permissions-unsafe", Nothing, Power),
    w("--use-spec", Nothing, Holds),
    w("--disable-builtin-skills", Nothing, Holds),
    w("--cwd", One, Neutral),
    w("--append-system-prompt", One, Neutral),
    w("--append-system-prompt-file", One, Neutral),
    w("--settings", One, Neutral),
    w("-r", One, Session),
    w("--resume", One, Session),
    w("--fork", One, Session),
    w("--last", Nothing, Session),
];
