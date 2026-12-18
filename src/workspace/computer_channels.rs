//! The connections of a Computer besides its session: the file connection (`far`, what the Files panel and the cards ask) and the port forwards (`forward`). Each is an ssh of its own that is
//! looked after by its own module (a connection that does not answer after a sleep, a pause that grows, a login that waits for a person), so that one of them failing leaves the others as they
//! are. This is only what the window says to them when something that concerns them happens: the session of the same Computer is up again, which a person may have seen to by signing in, or
//! the Computer was let go of.

use super::*;

impl Workspace {
    /// The session of this Computer is up again: a file connection that was given up on, or waits out its while, and the forwards that were given up on or wait out a pause, are tried once now,
    /// each by itself. What is up is left as it is and what is being made is not made twice, so a Computer whose session was the only thing that broke has nothing else done to it.
    pub(super) fn channels_after_link(&mut self) {
        if let Some(far) = &self.far {
            far.try_again();
        }
        if let Some(name) = &self.machine {
            crate::forward::retry_machine(name);
        }
    }

    /// The Computer was let go of: its file connection is not dialled again, not even for a question that a thread of the window asks a moment later.
    pub(super) fn channels_let_go(&mut self) {
        if let Some(far) = &self.far {
            far.close();
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "computer_channels_tests.rs"]
mod computer_channels_tests;
