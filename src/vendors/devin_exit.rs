//! How Devin words the end of a command that ran in the background and printed nothing (3000.14, `captures/devin-3000.14-background-sleep-and-read-shell`): two blocks of text, `Exited with code 0
//! and no output` and, after a line break, `Exit code: 0`. Both are Devin's way of telling its model that the command is over and that it printed nothing, so the row says no output, and the code where
//! it is not zero. What Devin says of a command that did print is on no recording, so any other block is left as it was said.

use super::CommandResult;

/// The code that a block says, where the block is exactly one of the two words of such an end.
fn code_of(words: &str) -> Option<i32> {
    let code = match words.strip_prefix("Exited with code ") {
        Some(rest) => rest.strip_suffix(" and no output")?,
        None => words.strip_prefix("\nExit code: ")?,
    };
    code.parse().ok()
}

/// What one block of the end of a quiet command of Devin says (`VendorAcpQuirks::command_result`): nothing was printed, and the command ended with the code that the block gives.
pub(super) fn result(words: &str) -> Option<CommandResult> {
    code_of(words).map(|code| CommandResult { printed: String::new(), exit: Some(code) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet(code: i32) -> Option<CommandResult> {
        Some(CommandResult { printed: String::new(), exit: Some(code) })
    }

    #[test]
    fn the_two_blocks_that_end_a_quiet_command_of_the_real_program_say_no_output_and_its_code() {
        assert_eq!(result("Exited with code 0 and no output"), quiet(0));
        assert_eq!(result("\nExit code: 0"), quiet(0));
        assert_eq!(result("Exited with code 2 and no output"), quiet(2));
        assert_eq!(result("\nExit code: 2"), quiet(2));
    }

    #[test]
    fn words_that_are_not_exactly_one_of_them_are_left_as_they_were_said() {
        for words in [
            "Exit code: 0",
            "\nExit code: 0\n",
            "\nExit code: x",
            "\nExit code: ",
            "Exited with code x and no output",
            "Exited with code 0",
            "Exited with code 0 and no output\n",
            "done",
            "",
        ] {
            assert_eq!(result(words), None, "{words:?}");
        }
    }
}
