//! The start words of OpenCode and what a restart makes of each, as its own `--help` words them (`restart_words`).
//!
//! A flag that is not here is one that nothing says the meaning of, and `Rule::Safe` does not keep it. Where a flag has rows for some of its values and none for any value, a value
//! that no row names is the same: a word that widens.

use super::{Class::*, Takes::*, Word, w};

pub const WORDS: &[Word] = &[
    w("--print-logs", Nothing, Neutral),
    w("--log-level", One, Neutral),
    w("--pure", Nothing, Holds),
    w("--port", One, Power),
    w("--hostname", One, Power),
    w("--mdns", Nothing, Power),
    w("--mdns-domain", One, Power),
    w("--cors", Many, Power),
    w("-m", One, Neutral),
    w("--model", One, Neutral),
    w("-c", Nothing, Session),
    w("--continue", Nothing, Session),
    w("-s", One, Session),
    w("--session", One, Session),
    w("--fork", Nothing, Session),
    w("--prompt", One, First),
    w("--agent", One, Power),
    w("--auto", Nothing, Power),
    w("--mini", Nothing, Neutral),
    w("--no-replay", Nothing, Neutral),
    w("--replay-limit", One, Neutral),
];
