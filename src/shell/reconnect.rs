//! What a reconnect (`Shell::reconnect_machine`) keeps of the computer that it lets go of. The window of the computer is made again, and its session with it, but the port forwards are connections
//! of their own (`workspace::computer_channels`): the ones that are up stay as they are, so that the port that a page of the Browser or a program here is using goes on listening and none is made twice,
//! and the ones that were cut try again once the computer is back (`Shell::connected`). The layout of its tabs, which is where its Threads are, is saved as the window lets go and is what the new window is made from.
//!
//! What was kept is the same computer's and no other's. A name that the file gives to another host since (a hand edited it, or `Remove` and `Add` gave it away while the window still held the old
//! one) is not the computer that was open: its forwards would go on to the old host, and the tabs of the old host name Threads that do not run on the new one. Neither is carried over.
//!
//! A computer that could not be reached is tried again (`Shell::retry`) with the entry that the file has for it now, and not with the one that the window was opened with: a person who mended the host, the
//! port, the program or a key wants that tried, and the Terminal tab that logs in by hand (`Shell::set_up_machine`) goes to that host too. The same rules of what is kept apply to it.

use super::*;

/// What a reconnect finds under the name of the computer that was open, set against the computer that the window held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Again {
    /// The same computer: what it kept is its own still.
    Same,
    /// Another host has the name now: nothing that the old one kept is carried over.
    Another,
    /// The file has no computer of that name any more, so there is nothing to open: nothing is kept.
    Gone,
}

impl Again {
    /// `held` is the entry that the window connected with (none for the stand-in of a test, whose name is all there is) and `now` the entry that the file has for the name.
    fn of(held: Option<&MachineConfig>, now: Option<&MachineConfig>) -> Again {
        match (held, now) {
            (_, None) => Again::Gone,
            // The same host at the same port is the same computer, as its forwards go by it (`forward::same_destination`): what it is called, whether it is watched, where Cursio is on it and a key or a
            // jump host are what a person changes to mend a login, and the Threads and the ports that they had are still theirs.
            (Some(held), Some(now)) if !crate::forward::same_destination(held, now) => Again::Another,
            _ => Again::Same,
        }
    }
}

/// The layout that the window kept for the computer called `name` is taken away: it is the tabs of the host that had the name, and none of them is a tab of the host that has it now.
fn forget_layout(name: &str) {
    // A layout that was handed over to be written would be written after the file is gone, and come back (`Workspace::end_panes`).
    State::wait_for_saves();
    match std::fs::remove_file(crate::config::state_path_for(Some(name))) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => eprintln!("cursio: the layout of {name} could not be let go of: {}", crate::io_words::why(&error)),
    }
}

impl Shell {
    /// The half of a reconnect that lets go: the window of the computer at `ix` goes with its session, what was being sent to it is ended (and is not sent again: nothing here starts a sending), the questions that ssh put
    /// for it are not answered, and its layout is saved (`Workspace::disconnect`) for the window that is made again to be made from. The port forwards are left as they are when it is the same computer that the file lists;
    /// when another host has the name now they are ended with the layout, and when the file has no such computer any more they are ended and the layout stays for the day that it comes back.
    pub(super) fn let_go_to_reconnect(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(machine) = self.list.get(ix) else { return };
        let name = machine.name.clone();
        let again = Again::of(machine.spec.as_ref(), self.config.machines.iter().find(|spec| spec.name == name));
        self.drop_machine_keeping(ix, again == Again::Same, window, cx);
        if again == Again::Another {
            forget_layout(&name);
        }
    }

    /// The entry that the file has for the computer at `ix` now, and the one that the window holds when the file has none (it is all there is to go by then). None for the first window and for a stand-in
    /// that holds no entry.
    pub(super) fn spec_now(&self, ix: usize) -> Option<MachineConfig> {
        let machine = self.list.get(ix)?;
        let held = machine.spec.as_ref()?;
        Some(self.config.machines.iter().find(|spec| spec.name == machine.name).unwrap_or(held).clone())
    }

    /// The entry that a new try at the computer at `ix` is made with (`Shell::retry`): the one that the file has now, which the window holds from then on, so that what the heading says and what the settings
    /// are told of the end of the try (`tell_reconnect`) are of the host that was tried. When another host or port has the name now, what the computer that was held kept is not carried over to it:
    /// its forwards are ended and its layout is let go of, as a reconnect does it.
    pub(super) fn spec_to_try(&mut self, ix: usize) -> Option<MachineConfig> {
        let now = self.spec_now(ix)?;
        if let Some(held) = self.list[ix].spec.as_ref()
            && !crate::forward::same_destination(held, &now)
        {
            crate::forward::stop_machine(&now.name);
            forget_layout(&now.name);
        }
        self.list[ix].spec = Some(now.clone());
        Some(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, host: &str) -> MachineConfig {
        MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: Vec::new(), watch: false }
    }

    #[test]
    fn the_same_entry_is_the_same_computer_and_what_it_is_called_or_watched_for_says_nothing_of_where_it_is() {
        let held = entry("box", "me@one.example.org");
        assert_eq!(Again::of(Some(&held), Some(&held)), Again::Same);
        let renamed_and_watched = MachineConfig { name: "other".to_string(), watch: true, ..held.clone() };
        assert_eq!(Again::of(Some(&held), Some(&renamed_and_watched)), Again::Same, "the name and the watch are not where it is");
        let blanks = entry("box", "  me@one.example.org ");
        assert_eq!(Again::of(Some(&held), Some(&blanks)), Again::Same, "the host is the host with blanks round it, as the settings take it");
    }

    #[test]
    fn another_host_or_port_that_has_the_name_now_is_another_computer_and_a_program_or_a_key_put_right_is_not() {
        let held = entry("box", "me@one.example.org");
        assert_eq!(Again::of(Some(&held), Some(&entry("box", "me@two.example.org"))), Again::Another);
        let other_port = MachineConfig { ssh_args: vec!["-p".to_string(), "2222".to_string()], ..held.clone() };
        assert_eq!(Again::of(Some(&held), Some(&other_port)), Again::Another, "ssh goes to another port");
        // Mended to what a forward goes by (the host and the port): this once held that the program there, or any option of ssh, made another computer, and a person who put Cursio on another path or
        // added a key to get past a login lost the tabs of that computer by it.
        let other_program = MachineConfig { command: Some("/opt/cursio".to_string()), ..held.clone() };
        assert_eq!(Again::of(Some(&held), Some(&other_program)), Again::Same, "Cursio is somewhere else there, on the same computer");
        let with_a_key = MachineConfig { ssh_args: vec!["-i".to_string(), "key".to_string(), "-J".to_string(), "jump".to_string()], ..held.clone() };
        assert_eq!(Again::of(Some(&held), Some(&with_a_key)), Again::Same, "a key and a jump host are the way in, not the computer");
    }

    #[test]
    fn a_name_that_the_file_has_lost_keeps_nothing_and_a_window_with_no_entry_of_its_own_takes_the_file_as_it_is() {
        let held = entry("box", "me@one.example.org");
        assert_eq!(Again::of(Some(&held), None), Again::Gone);
        assert_eq!(Again::of(None, None), Again::Gone);
        assert_eq!(Again::of(None, Some(&held)), Again::Same, "a stand-in of a test has no entry of its own to differ from");
    }
}
