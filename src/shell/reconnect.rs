//! What a reconnect (`Shell::reconnect_machine`) keeps of the computer that it lets go of. The window of the computer is made again, and its session with it, but the port forwards are connections
//! of their own (`workspace::computer_channels`): the ones that are up stay as they are, so that the port that a page of the Browser or a program here is using goes on listening and none is made twice,
//! and the ones that were cut try again once the computer is back (`Shell::connected`). The layout of its tabs, which is where its Threads are, is saved as the window lets go and is what the new window is made from.
//!
//! What was kept is the same computer's and no other's. A name that the file gives to another host since (a hand edited it, or `Remove` and `Add` gave it away while the window still held the old
//! one) is not the computer that was open: its forwards would go on to the old host, and the tabs of the old host name Threads that do not run on the new one. Neither is carried over.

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
            (Some(held), Some(now)) if !same_computer(held, now) => Again::Another,
            _ => Again::Same,
        }
    }
}

/// Whether two entries of the file reach the same computer: the same host, the same program there and the same options for ssh. What it is called and whether it is watched say nothing of where it is.
fn same_computer(a: &MachineConfig, b: &MachineConfig) -> bool {
    a.host.trim() == b.host.trim() && a.command == b.command && a.ssh_args == b.ssh_args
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
    fn another_host_a_program_or_an_option_that_has_the_name_now_is_another_computer() {
        let held = entry("box", "me@one.example.org");
        assert_eq!(Again::of(Some(&held), Some(&entry("box", "me@two.example.org"))), Again::Another);
        let other_program = MachineConfig { command: Some("/opt/cursio".to_string()), ..held.clone() };
        assert_eq!(Again::of(Some(&held), Some(&other_program)), Again::Another, "Cursio is somewhere else there");
        let other_port = MachineConfig { ssh_args: vec!["-p".to_string(), "2222".to_string()], ..held.clone() };
        assert_eq!(Again::of(Some(&held), Some(&other_port)), Again::Another, "ssh goes to another port");
    }

    #[test]
    fn a_name_that_the_file_has_lost_keeps_nothing_and_a_window_with_no_entry_of_its_own_takes_the_file_as_it_is() {
        let held = entry("box", "me@one.example.org");
        assert_eq!(Again::of(Some(&held), None), Again::Gone);
        assert_eq!(Again::of(None, None), Again::Gone);
        assert_eq!(Again::of(None, Some(&held)), Again::Same, "a stand-in of a test has no entry of its own to differ from");
    }
}
