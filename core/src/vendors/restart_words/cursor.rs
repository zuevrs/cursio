//! The start words of Cursor Agent and what a restart makes of each, as its own `--help` words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, v, w};

pub const WORDS: &[Word] = &[
    w("--api-key", One, Power),
    w("-H", One, Power),
    w("--header", One, Power),
    w("-e", One, Power),
    w("--endpoint", One, Power),
    w("-p", Nothing, Neutral),
    w("--print", Nothing, Neutral),
    w("--output-format", One, Neutral),
    w("--stream-partial-output", Nothing, Neutral),
    v("--mode", One, "plan", Holds),
    v("--mode", One, "ask", Holds),
    w("--plan", Nothing, Holds),
    w("--resume", Optional, Session),
    w("--continue", Nothing, Session),
    w("--model", One, Neutral),
    w("-f", Nothing, Power),
    w("--force", Nothing, Power),
    w("--yolo", Nothing, Power),
    w("--auto-review", Nothing, Power),
    v("--sandbox", One, "enabled", Holds),
    v("--sandbox", One, "disabled", Power),
    w("--approve-mcps", Nothing, Power),
    w("--trust", Nothing, Power),
    w("--workspace", One, Neutral),
    w("--add-dir", One, Neutral),
    w("--plugin-dir", One, Power),
    w("-w", Optional, First),
    w("--worktree", Optional, First),
    w("--worktree-base", One, First),
    w("--skip-worktree-setup", Nothing, First),
];
