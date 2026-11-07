//! What the chips under a skill or a server say (`P2-6`): what a press does or that it was done, with the agent's name, and "not
//! found" only for an agent whose program is missing, which has no chip and is named once by the note under the list.

use super::*;

#[test]
fn a_chip_says_what_a_press_does_in_each_state_that_has_a_chip() {
    for (agent, has, words) in [
        (Who::Claude, Has::Not, "Give to Claude Code"),
        (Who::Codex, Has::Installed, "Given to Codex"),
        (Who::Cursor, Has::Different("a file of its own is there".to_string()), "Changed in Cursor Agent"),
    ] {
        assert_eq!(chip_words(agent, &has), words);
        // The word that scripts read (`library skill NAME: claude not installed`) is the library's and stays; the chip's is not it.
        assert!(!words.to_lowercase().contains("installed"), "{words}");
    }
}
