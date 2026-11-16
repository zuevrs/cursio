//! What `cmd` means in a script on a PC: the host's secondary key, Control, for a key (`key cmd-t`) and for a held modifier (`click X Y cmd`).

use super::{held_keys, host_keys_of};
use crate::keymap::windows::as_a_pc;

#[test]
fn a_script_that_says_cmd_presses_control_on_a_pc() {
    as_a_pc(|| {
        assert_eq!(host_keys_of("cmd-t"), "ctrl-t", "the shortcut that a Mac calls Command-T is Control-T on a PC");
        assert_eq!(host_keys_of("cmd-shift-p"), "ctrl-shift-p", "the words after the first stay as they are");
        assert_eq!(host_keys_of("cmd-shift-\\"), "ctrl-shift-\\", "a key that is a sign stays itself");
        assert_eq!(host_keys_of("cmd--"), "ctrl--", "the minus key after the modifier is kept");
        assert_eq!(host_keys_of("CMD-k"), "ctrl-k", "the spelling of the modifier's case does not matter, as the kit reads it");
        assert_eq!(host_keys_of("ctrl-c"), "ctrl-c", "a script that names Control means Control");
        assert_eq!(host_keys_of("escape"), "escape", "a key with no modifier is left alone");
        assert!(held_keys("400 300 cmd").control, "a click with the secondary key held is a Control click on a PC");
        assert!(!held_keys("400 300 cmd").platform, "and the Windows key is not held");
    });
}

#[test]
fn a_script_that_says_cmd_presses_command_on_a_mac_and_in_the_windows_own_tests() {
    assert_eq!(host_keys_of("cmd-t"), "cmd-t", "the window's own tests press the Mac's keys and pin what the table says of them");
    assert!(held_keys("400 300 cmd").platform);
    assert!(!held_keys("400 300 cmd").control);
}
