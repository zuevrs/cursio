//! The palette's `Open SSH config file` (b3581) does one thing: it asks for the file of ssh to be opened, through the door that the button of Settings, Computers uses. A window of GPUI's test
//! platform; the file is never opened (a test of the door counts the asks).

use super::*;
use crate::palette::Command;
use crate::workspace::sidebar_hide_tests::run;
use crate::workspace::tab_list_rows_tests::open;
use gpui_kit::TestAppContext;

// A number that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const PANE: PaneId = 9991;

#[gpui_kit::test]
fn the_palette_command_opens_the_file_of_ssh_through_the_one_door(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[(PANE, "mine")], false);
    let before = crate::ssh_agent::opened_in_test();
    run(cx, handle, &view, Command::OpenSshConfig);
    assert_eq!(crate::ssh_agent::opened_in_test(), before + 1, "one press, one opening");
}
