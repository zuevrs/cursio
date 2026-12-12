//! The start words of Antigravity and what a restart makes of each, as its own `--help` (1.5) words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, v, w};

pub const WORDS: &[Word] = &[
    w("--dangerously-skip-permissions", Nothing, Power),
    v("--mode", One, "accept-edits", Power),
    v("--mode", One, "auto", Power),
    v("--mode", One, "plan", Holds),
    w("--sandbox", Nothing, Holds),
    w("--model", One, Neutral),
    w("--effort", One, Neutral),
    w("-c", Nothing, Session),
    w("--continue", Nothing, Session),
    w("--conversation", One, Session),
    w("-p", One, First),
    w("--print", One, First),
    w("-i", One, First),
    w("--prompt-interactive", One, First),
    w("--settings", One, Neutral),
    w("--add-dir", One, Neutral),
    w("--project", One, Neutral),
    w("--output-format", One, Neutral),
    w("--input-format", One, Neutral),
];
