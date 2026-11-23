//! What a call of a plugin comes to when it did not work, in the words of the plugin protocol: a code from the small set that a program is told (`plugin_proto::ERR_*`)
//! and a sentence for the person who reads the log. A plugin of Luau code is answered in the same words as one that is a program, so that what one learns about a
//! refusal holds for the other, and the failures of the VM (`Failure`) are mapped here, in one place that has no `_` arm: a new failure of the VM is a build error
//! until it is given its word.

use std::fmt;

use crate::plugin_proto::{ERR_BAD_PARAMS, ERR_CAP_REACHED};
#[cfg(test)]
use crate::plugin_proto::{ERR_REFUSED, ERR_TIMEOUT, ERR_UNKNOWN_METHOD};
use crate::tsp::panel::Refused;

#[cfg(test)]
use super::Failure;

/// A code of the protocol and the words that go with it. The text of a Lua error that the host raised is `Display`: `code: words`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub code: String,
    pub words: String,
}

impl Told {
    pub fn new(code: &str, words: impl Into<String>) -> Told {
        Told { code: code.to_string(), words: words.into() }
    }
}

impl fmt::Display for Told {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}: {}", self.code, self.words)
    }
}

/// The refusal that the host's door gave (`(code, message)`, as `HostBackend::handle_call` and the engine word it), kept as it was said.
pub fn of_door((code, words): (String, String)) -> Told {
    Told { code, words }
}

/// What a VM that did not give a value comes to. A script that ran past its deadline is `timeout`, as a program that did not answer is; a VM that ran out of memory has
/// reached a cap; a function the plugin does not have is an unknown method; a value that could not cross is bad parameters. The rest is `refused`: the host had no answer
/// to give (the script failed, the folder could not be used, a call is already running, the VM is gone). The supervisor words a failure with it (`runner`).
#[cfg(test)]
pub fn of_failure(failure: &Failure) -> Told {
    let code = match failure {
        Failure::Deadline => ERR_TIMEOUT,
        Failure::Memory => ERR_CAP_REACHED,
        Failure::Missing(_) => ERR_UNKNOWN_METHOD,
        Failure::Data(_) => ERR_BAD_PARAMS,
        Failure::Script(_) | Failure::Files(_) | Failure::Busy | Failure::Gone => ERR_REFUSED,
    };
    Told::new(code, failure.to_string())
}

/// A document that a panel did not take: over the budget is a cap that was reached, anything else is bad parameters, in the words that the engine gives a program.
pub fn of_refused(refused: &Refused) -> Told {
    let code = match refused {
        Refused::Budget(_) => ERR_CAP_REACHED,
        Refused::Bad(_) => ERR_BAD_PARAMS,
    };
    Told::new(code, refused.message())
}
