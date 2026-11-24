//! `/shell LINE`: the command is asked of the agent in words, and the agent runs it in its own terminal by its own leave (b3392). The window runs nothing
//! itself, so the agent's permission for a command is asked as for any other, and a helper never gets more power than its Manager has.

use super::*;
use crate::chat_offer::Talk;

/// The fence that holds `line` in a message: three backticks, or one more than the longest run of them in the line, so that a command that has
/// backticks in it does not end its own block.
fn fence_for(line: &str) -> String {
    let longest = line.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(longest.max(2) + 1)
}

/// What the agent is told for `/shell LINE`: to run the line in its terminal and show what it prints.
pub(super) fn shell_words(line: &str) -> String {
    let fence = fence_for(line);
    let opening = format!("{fence}sh");
    [tr!("Run this command in the terminal and show me what it prints:"), "", opening.as_str(), line, fence.as_str()].join("\n")
}

impl ChatView {
    /// `/shell`: the line after the name is asked of the agent in words (`shell_words`) and leaves the field as a message that was sent does. With no
    /// line there is nothing to run, and the field keeps the name with a space after it, ready for the line. A turn that is at work is not steered by
    /// it: the Thread says so, and the field keeps what it had.
    pub(super) fn run_shell(&mut self, line: &str, text: &str, talk: &Talk, window: &mut Window, cx: &mut Context<Self>) {
        let line = line.trim();
        if line.is_empty() {
            let begun = "/shell ".to_string();
            self.composer.update(cx, |input, cx| {
                input.set_value(begun.clone(), window, cx);
                input.set_cursor_position(end_of(&begun), window, cx);
            });
            self.empty = false;
            window.focus(&self.focus, cx);
            self.offer(cx);
            return;
        }
        if talk.working {
            self.quiet(tr!("The agent is at work. Wait for it, or stop it, then run the command."), cx);
            return;
        }
        if self.tell(&chat::Input::Say { text: shell_words(line), files: Vec::new() }, cx) {
            self.spent(text, window, cx);
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fence_is_one_longer_than_any_run_of_backticks_in_the_line_and_never_shorter_than_three() {
        assert_eq!(fence_for("ls -la"), "```");
        assert_eq!(fence_for(""), "```");
        assert_eq!(fence_for("echo `date`"), "```");
        assert_eq!(fence_for("echo ```x```"), "````");
        assert_eq!(fence_for("echo ````"), "`````");
    }

    #[test]
    fn the_words_ask_for_the_line_in_a_block_that_it_cannot_end() {
        let plain = shell_words("ls -la");
        assert!(plain.ends_with("\n\n```sh\nls -la\n```"), "{plain}");
        let tricky = shell_words("echo ```");
        assert!(tricky.ends_with("\n\n````sh\necho ```\n````"), "{tricky}");
        assert!(plain.find("```sh").is_some_and(|at| at > 0), "a request stands before the block: {plain}");
    }
}
