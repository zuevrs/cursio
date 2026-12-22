//! The connections of a Computer besides its session: the file connection (`far`, what the Files panel and the cards ask) and the port forwards (`forward`). Each is an ssh of its own that is
//! looked after by its own module (a connection that does not answer after a sleep, a pause that grows, a login that waits for a person), so that one of them failing leaves the others as they
//! are. This is only what the window says to them when something that concerns them happens: the session of the same Computer is up again, which a person may have seen to by signing in, or
//! the Computer was let go of.

use super::*;

impl Workspace {
    /// The session of this Computer is up again: a file connection that was given up on, or waits out its while, and the forwards that were given up on or wait out a pause, are tried once now,
    /// each by itself. What is up is left as it is and what is being made is not made twice, so a Computer whose session was the only thing that broke has nothing else done to it. The one thing
    /// asked of a file connection that is up is whether it still answers (`Far::look_after_return`): the break that took the session may have left it half open, and the Files would show the
    /// old rows and wait out their patience on it instead of making a new one.
    pub(super) fn channels_after_link(&mut self) {
        if let Some(far) = &self.far {
            far.try_again();
            far.look_after_return();
        }
        if let Some(name) = &self.machine {
            crate::forward::retry_machine(name);
        }
    }

    /// The person has signed in to this Computer by hand: the command typed in the Terminal tab for it ended (`WorkspaceEvent::SetUpEnded`, which the window of This Mac tells only while the file still has the
    /// host and port that the line was typed for). What waited for them is tried once now, each by itself, as when its session comes up (`channels_after_link`): the file connection that was refused, with
    /// the Files panel asking at once if it shows the trouble, and the forwards that gave up or wait out a pause. What is up is left as it is. The Thread's session is not asked to reconnect and nothing that
    /// was sent is sent again, so a Computer whose files alone were refused has only those tried. The one session that is asked is a session that gave up for a login (`Condition::Stuck`), which waits for a
    /// person and which this sign-in is: it tries once, as its banner's `Try again` does. One that is up, or is being mended by itself, is not touched, and what was typed while it was veiled is never sent.
    pub(crate) fn computer_signed_in(&mut self, cx: &mut Context<Self>) {
        if matches!(self.session.condition(), crate::session::Condition::Stuck { .. }) {
            self.session.reconnect_now();
        }
        self.channels_after_link();
        if self.files.trouble.is_some() {
            self.files_again(cx);
        }
    }

    /// The forward of this Computer that listens on `local` here, when it gave up for a login that a person has to make (`State::asks_a_login`) and the file has the line to type for it
    /// (`has_setup_line`): its port there, and what ssh said. The Browser and the Computers page offer a sign-in beside such a forward and beside no other: one that is being made or waits out a
    /// pause is trying by itself, and one that gave up for another reason (a port here that is taken, a key that changed) is not mended by a sign-in.
    pub(super) fn forward_asking_a_login(&self, local: u16) -> Option<(u16, String)> {
        let name = self.machine.as_deref().filter(|name| self.has_setup_line(name))?;
        crate::forward::active_for_machine(name)
            .into_iter()
            .find(|(port, _, state)| *port == local && state.asks_a_login())
            .map(|(_, remote, state)| (remote, state.why().unwrap_or_default().to_string()))
    }

    /// The forward whose refused login is why the page at `url` did not load, as its port here, its port there and what ssh said: the address is a port here that a forward of this Computer holds
    /// (`forward::browser_url`) and that forward waits for a person to sign in. An address that did not load for any other reason, and a forward that is up or trying by itself, is not this.
    pub(super) fn forward_refused_for(&self, url: &str) -> Option<(u16, u16, String)> {
        let (local, _) = crate::forward::remote_port_in_url(url)?;
        let (remote, said) = self.forward_asking_a_login(local)?;
        Some((local, remote, said))
    }

    /// `Set up in a Terminal tab` beside the forward that listens on `local` here and goes to `remote` there, which was refused a login: what the row of the heading's menu asks for the Computer
    /// (`MachinesEvent`), for this one forward. The shell types the line into a Terminal tab of This Mac and leaves the Return to the person, and the end of that command asks this forward to try now
    /// and nothing else (`Workspace::open_set_up_tab_for`, `forward::retry_after_sign_in`): nothing is asked of the Computer's session, its files or its other forwards, and nothing that was sent is
    /// sent again.
    pub(super) fn forward_sign_in(&mut self, local: u16, remote: u16, cx: &mut Context<Self>) {
        let Some(name) = self.machine.clone() else { return };
        self.machines.update(cx, |machines, cx| {
            if let Some(ix) = machines.position(&name) {
                machines.set_up_forward(ix, local, remote, cx);
            }
        });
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

    /// A file connection that the test made (a far end in the test's process that counts its dials) in place of the window's own, and the trouble that the Files panel shows of it: what the tests of
    /// the shell use to have the files of an open Computer refused while its session is up. Nothing is asked of the connection.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn use_files_for_test(&mut self, far: Arc<Far>, trouble: Option<String>) {
        self.far = Some(far);
        self.files.trouble = trouble;
    }

    /// Whether the block that the Files panel shows for the trouble that it has offers to sign in by hand: the question that `files_view` asks of the same trouble.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn files_offer_sign_in_for_test(&self) -> bool {
        self.files.trouble.as_deref().is_some_and(|trouble| self.files_ask_a_login(trouble))
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "computer_channels_tests.rs"]
mod computer_channels_tests;
