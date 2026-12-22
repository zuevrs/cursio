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

    /// Whether the file connection that was made for the entry `was` is not the one that the entry `is` asks for (none: the file has no such Computer). It is dialled with the host, the options of ssh and
    /// the program that is on the Computer, so a change of any of them is another connection, made when the file says it (`apply_config`). Whether the Computer is watched is none of them: the settings flip it while
    /// the window is open, and the connection that is up, or is refused and waits for a person, and the files that it showed are left as they are.
    pub(super) fn far_is_stale(was: Option<&crate::config::MachineConfig>, is: Option<&crate::config::MachineConfig>) -> bool {
        match (was, is) {
            (Some(was), Some(is)) => was.host != is.host || was.command != is.command || was.ssh_args != is.ssh_args,
            (None, None) => false,
            _ => true,
        }
    }

    /// The host that the file connection of this window asks, none where it asks no other Computer. It is what a shell that makes the window is checked by: the Files of a Computer that was reached
    /// again are asked of the host that its session and its forwards go to. Reading it dials nothing.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn far_host(&self) -> Option<String> {
        self.far.as_ref().map(|far| far.host().to_string())
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "computer_channels_tests.rs"]
mod computer_channels_tests;
