//! The start words of pi and what a restart makes of each, as its own `--help` words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, w};

pub const WORDS: &[Word] = &[
    w("--provider", One, Neutral),
    w("--model", One, Neutral),
    w("--api-key", One, Power),
    w("--system-prompt", One, Neutral),
    w("--append-system-prompt", One, Neutral),
    w("-p", Nothing, Neutral),
    w("--print", Nothing, Neutral),
    w("-c", Nothing, Session),
    w("--continue", Nothing, Session),
    w("-r", Nothing, Session),
    w("--resume", Nothing, Session),
    w("--session", One, Session),
    w("--fork", One, Session),
    w("--session-dir", One, Neutral),
    w("--no-session", Nothing, Neutral),
    w("--models", One, Neutral),
    w("--no-tools", Nothing, Holds),
    w("-nt", Nothing, Holds),
    w("--no-builtin-tools", Nothing, Holds),
    w("-nbt", Nothing, Holds),
    w("--tools", One, Holds),
    w("-t", One, Holds),
    w("--thinking", One, Neutral),
    w("--extension", One, Power),
    w("-e", One, Power),
    w("--no-extensions", Nothing, Holds),
    w("-ne", Nothing, Holds),
    w("--skill", One, Neutral),
    w("--no-skills", Nothing, Holds),
    w("-ns", Nothing, Holds),
    w("--prompt-template", One, Neutral),
    w("--no-prompt-templates", Nothing, Neutral),
    w("-np", Nothing, Neutral),
    w("--theme", One, Neutral),
    w("--no-themes", Nothing, Neutral),
    w("--no-context-files", Nothing, Neutral),
    w("-nc", Nothing, Neutral),
    w("--verbose", Nothing, Neutral),
    w("--offline", Nothing, Holds),
    w("--agent-dir", One, Neutral),
];
