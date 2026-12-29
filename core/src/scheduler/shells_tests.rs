//! Tests only: which program in front of a pane says that the agent of a seat has ended (`look_of`). The shells are the ones that `procinfo::is_shell` knows on the system that this
//! is, and not a list of the scheduler's own: a seat on a PC has `pwsh`, `powershell` or `cmd` in front when its agent ended, and was read as going on until the run timed out.

use super::*;
use crate::wire::pane_info_for_test;

/// A pane whose seat said nothing, with `process` in front.
fn seat(process: &str) -> PaneInfo {
    PaneInfo { process: process.into(), ..pane_info_for_test(1) }
}

#[test]
fn a_seat_that_said_nothing_is_done_with_any_shell_that_every_system_knows_in_front() {
    for shell in ["sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "nu", "xonsh", "elvish", "pwsh", "-zsh", "-bash", "-pwsh"] {
        assert_eq!(look_of(Some(&seat(shell)), SETTLE), Look::Done, "{shell}: the agent ended and the shell is in front again");
        assert_eq!(look_of(Some(&seat(shell)), SETTLE - 1), Look::Working, "{shell}: the program is still given the time to come up");
    }
}

#[test]
fn the_shells_of_windows_are_shells_there_and_programs_elsewhere() {
    for shell in ["cmd", "powershell", "PowerShell", "CMD"] {
        let expected = if cfg!(windows) { Look::Done } else { Look::Working };
        assert_eq!(look_of(Some(&seat(shell)), SETTLE), expected, "{shell}");
    }
}

#[test]
fn a_program_that_is_no_shell_in_front_is_a_seat_that_goes_on() {
    for program in ["claude", "node", "python", "cargo", "pwsh-preview", "bash2", ""] {
        assert_eq!(look_of(Some(&seat(program)), 3600), Look::Working, "{program:?}");
    }
}
