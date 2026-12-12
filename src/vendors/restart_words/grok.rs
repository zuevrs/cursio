//! The start words of Grok and what a restart makes of each, as what its card records of its start line words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, v, w};

pub const WORDS: &[Word] = &[
    w("--always-approve", Nothing, Power),
    w("--yolo", Nothing, Power),
    w("--dangerously-skip-permissions", Nothing, Power),
    v("--permission-mode", One, "bypassPermissions", Power),
    v("--permission-mode", One, "acceptEdits", Power),
    v("--permission-mode", One, "auto", Power),
    v("--permission-mode", One, "dontAsk", Power),
    v("--permission-mode", One, "plan", Holds),
    v("--permission-mode", One, "default", Holds),
    w("--no-plan", Nothing, Power),
    w("--deny", One, Holds),
    w("--allow", One, Power),
    w("--allowedTools", One, Power),
    w("--allowed-tools", One, Power),
    w("--model", One, Neutral),
    w("--no-auto-update", Nothing, Neutral),
    w("--resume", One, Session),
    w("--continue", Nothing, Session),
    w("--fork-session", Nothing, Session),
    w("--session-id", One, Session),
];
