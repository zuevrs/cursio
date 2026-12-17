//! `/shell LINE`: the command is asked of the agent in words, and the agent runs it in its own terminal by its own leave (b3392). The window runs nothing
//! itself, so the agent's permission for a command is asked as for any other, and a helper never gets more power than its Manager has.
//!
//! A message that begins with `!` and a command (`!ls`) is the same: the screens of Claude Code and of Codex run such a line at once, and the Thread asks the agent to run it
//! as `/shell` does (`run_bang`).

use super::*;
use crate::chat_offer::{Builtin, Said, Talk};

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

/// The command that a message asks for when it begins with `!`, as the agent's own screen takes it: what follows the `!`, when that begins with something that is not a blank and not
/// another `!`. `! ls` is a sentence with a mark in front of it, and `!!` is somebody's emphasis (a shell's `!!` repeats the line before it, which an agent's terminal has none of).
pub(super) fn bang_line(text: &str) -> Option<&str> {
    let line = text.strip_prefix('!')?;
    let first = line.chars().next()?;
    (!first.is_whitespace() && first != '!').then_some(line.trim())
}

/// Whether `text` is a command as it stands: one line that begins with `!` and a command (`bang_line`), or with a slash and a name (`/model fast`, as `chat_offer::slash_name` reads it).
/// Such a line is run, or told to the agent, as it was typed, so no mark, link or list is written into it by the bar or by a key: a star that a mark would add is another command.
pub(super) fn typed_command(text: &str) -> bool {
    let line = text.trim();
    !line.contains('\n') && (bang_line(line).is_some() || crate::chat_offer::slash_name(line).is_some())
}

impl ChatView {
    /// Enter on a message that begins with `!` and a command: where `/shell` is the window's, it is `/shell` with that command (`run_shell`), so the agent runs it in its terminal by its own
    /// leave and the answer is a row of a command. The window runs nothing itself. omp runs such a line itself, and an agent whose screen has a `/shell` of its own, or a line of several lines,
    /// takes the words as they were typed. Whether the message was taken.
    pub(super) fn run_bang(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(line) = bang_line(text) else { return false };
        if self.is_omp_thread(cx) {
            return false;
        }
        let Some(talk) = self.talk(cx) else { return false };
        let skills = self.mentions.skills.clone().unwrap_or_default();
        match chat_offer::said(&talk, &skills, &format!("/{} {line}", Builtin::Shell.names()[0])) {
            Said::Own(Builtin::Shell, words) => {
                self.run_shell(&words, text, &talk, window, cx);
                true
            }
            _ => false,
        }
    }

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
            self.quiet(tr!("The agent is at work: wait or stop it first"), cx);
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
    fn a_message_is_a_command_when_it_begins_with_a_bang_and_something_that_is_not_a_blank_or_another_bang() {
        assert_eq!(bang_line("!ls"), Some("ls"));
        assert_eq!(bang_line("!ls -la | wc -l"), Some("ls -la | wc -l"));
        assert_eq!(bang_line("!important thing"), Some("important thing"), "the screen of the agent takes this one for a command too");
        assert_eq!(bang_line("!git status  "), Some("git status"), "the blanks at the end are not part of it");
        for words in ["", "!", "! ls", "!\tls", "!!", "!!ls", "wow! ls", " !ls", "ls!", "/!ls", "Hello!"] {
            assert_eq!(bang_line(words), None, "{words:?} is words");
        }
    }

    #[test]
    fn a_line_is_a_command_as_it_stands_when_it_is_one_line_of_a_bang_or_of_a_slash_and_a_name() {
        for line in ["!ls -la *.md", "!git log --oneline | head", "  !ls  ", "/model fast", "/review src/*.rs and **this**", "/compact", "\t/new\n", "!important thing"] {
            assert!(typed_command(line), "{line:?} is a command");
        }
        for words in [
            "", "!", "! ls", "!!", "wow! ls", "Hello!", "/", "/ ls", "/usr/bin/ls is missing", "//comment", "ls -la", "a **bold** word", "- item", "> quote",
            // A message of several lines is words for the agent, whatever its first line looks like (`bang_line.rs`).
            "!ls\nand then more", "/review\nthe branch",
        ] {
            assert!(!typed_command(words), "{words:?} is words");
        }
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
