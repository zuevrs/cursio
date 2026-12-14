//! What the history door of the one search says while it lists nothing. The cache answers the first look at once and reads the file of the shell on a thread (`history::Past::read`), so the door
//! must not say that the shell has kept no command before that look is over: only the facts of the two states are asked here, never the words.

use super::*;

#[test]
fn the_history_door_does_not_say_that_a_shell_kept_no_command_before_its_file_was_read() {
    for shell in ["zsh", "bash", "fish", "PowerShell"] {
        let reading = history_nothing_words(shell, false);
        let none = history_nothing_words(shell, true);
        assert_ne!(reading, none, "{shell}: a file that is still being read is not a shell that has kept nothing");
        assert!(none.contains(shell), "{shell}: a shell that kept nothing is named: {none}");
        assert!(!reading.is_empty(), "{shell}: a list that is empty for a moment says why");
    }
}
