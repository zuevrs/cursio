//! The start words of Gemini CLI and what a restart makes of each, as its own `--help` (0.68) words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, v, w};

pub const WORDS: &[Word] = &[
    w("-d", Nothing, Neutral),
    w("--debug", Nothing, Neutral),
    w("-m", One, Neutral),
    w("--model", One, Neutral),
    w("-p", One, First),
    w("--prompt", One, First),
    w("-i", One, First),
    w("--prompt-interactive", One, First),
    w("--skip-trust", Nothing, Power),
    w("-w", Optional, First),
    w("--worktree", Optional, First),
    w("-s", Nothing, Holds),
    w("--sandbox", Nothing, Holds),
    w("-y", Nothing, Power),
    w("--yolo", Nothing, Power),
    v("--approval-mode", One, "yolo", Power),
    v("--approval-mode", One, "auto_edit", Power),
    v("--approval-mode", One, "plan", Holds),
    v("--approval-mode", One, "default", Holds),
    w("--policy", Many, Power),
    w("--admin-policy", Many, Power),
    w("--allowed-mcp-server-names", Many, Power),
    w("--allowed-tools", Many, Power),
    w("-e", Many, Power),
    w("--extensions", Many, Power),
    w("-r", Optional, Session),
    w("--resume", Optional, Session),
    w("--session-file", One, Session),
    w("--session-id", One, Session),
    w("--include-directories", Many, Neutral),
    w("--screen-reader", Nothing, Neutral),
    w("-o", One, Neutral),
    w("--output-format", One, Neutral),
    w("--raw-output", Nothing, Power),
    w("--accept-raw-output-risk", Nothing, Power),
];
