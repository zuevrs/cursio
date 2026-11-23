//! The Run button of a block of shell (`chat_ui::run_block`): which fences have it, and the lines that a press types into a new Terminal tab.

use crate::chat_ui::run_block::{is_shell, typed_command, typed_lines, MOST_BYTES};

#[test]
fn only_the_fences_of_a_shell_have_run_and_a_session_or_another_language_has_not() {
    for lang in ["sh", "bash", "zsh", "shell", "ksh", "SH", "Bash", "bash title=\"build\"", "{.bash}", "sh,ignore"] {
        assert!(is_shell(lang), "{lang:?} is a shell");
    }
    // A `console` block is a session (what was typed and what it printed), a fish or PowerShell line is not for the login shell, and a block with no language says nothing of what it is.
    for lang in ["", "rust", "python", "console", "shellsession", "text", "diff", "json", "mermaid", "powershell", "fish"] {
        assert!(!is_shell(lang), "{lang:?} is not a command to run");
    }
}

#[test]
fn a_press_types_each_line_of_the_block_ended_by_return_and_leaves_the_rest_as_it_was_written() {
    assert_eq!(typed_lines("cargo test").as_deref(), Some("cargo test\r"));
    assert_eq!(typed_lines("ls\necho all done\n").as_deref(), Some("ls\recho all done\r"));
    // Blank lines at the ends and the spaces at the ends of the lines go; the blank lines inside and the comments stay (a here-document needs them).
    assert_eq!(typed_lines("\n\n# build it\ncargo build   \n\ncargo test\n\n").as_deref(), Some("# build it\rcargo build\r\rcargo test\r"));
    assert_eq!(typed_lines("a\r\nb\r\n").as_deref(), Some("a\rb\r"), "the lines of a block that came with CRLF end once");
    assert_eq!(typed_lines("cat <<EOF\n  hello\nEOF").as_deref(), Some("cat <<EOF\r  hello\rEOF\r"), "the spaces at the start of a line are a part of it");
}

#[test]
fn the_prompt_that_every_command_has_is_taken_off_and_a_block_that_mixes_is_left_as_it_was() {
    assert_eq!(typed_lines("$ npm install\n$ npm test").as_deref(), Some("npm install\rnpm test\r"));
    assert_eq!(typed_lines("# set up\n$ npm install\n\n$ npm test\n").as_deref(), Some("# set up\rnpm install\r\rnpm test\r"));
    // One line has none, so none is taken off: the `$` of the other may be a part of what it says.
    assert_eq!(typed_lines("$ npm install\nnpm test").as_deref(), Some("$ npm install\rnpm test\r"));
    assert_eq!(typed_lines("echo $HOME").as_deref(), Some("echo $HOME\r"), "a variable is no prompt");
}

#[test]
fn a_block_with_nothing_to_run_or_too_much_types_nothing() {
    for code in ["", "\n\n", "   \n  ", "# only a comment", "# one\n\n# two\n"] {
        assert_eq!(typed_lines(code), None, "{code:?} has nothing to run");
    }
    let long = format!("echo {}", "x".repeat(MOST_BYTES));
    assert_eq!(typed_lines(&long), None, "more than {MOST_BYTES} bytes is for reading, not for one press");
    let edge = format!("echo {}", "x".repeat(MOST_BYTES - 5));
    assert_eq!(edge.len(), MOST_BYTES);
    assert!(typed_lines(&edge).is_some(), "the last block that is typed");
}

/// Hostile text: a key that no one saw typed is not put into a person's shell by a block of words.
#[test]
fn a_block_that_holds_a_key_or_a_mark_that_hides_what_it_says_types_nothing() {
    // The arrow that walks the history, Control-D that ends the shell, Control-C, the bell, the backspace that eats what was shown, a NUL, a Return in the middle of a line, and a
    // Tab, which the shell takes as a request for a completion and not as a tab.
    for code in ["ls\x1b[A", "echo hi\x04", "sleep 9\x03", "a\x07b", "rm x\x08\x08", "ls\0", "ls\rrm -rf x", "cat <<-EOF\n\thello\nEOF"] {
        assert_eq!(typed_lines(code), None, "{code:?} holds a control character");
    }
    // The marks that turn the order of the letters round, and the ones that have no width: what is drawn is not what would be typed.
    for code in ["echo \u{202e}tset\u{202c}", "echo a\u{200b}b", "echo \u{2066}x\u{2069}", "\u{feff}ls"] {
        assert_eq!(typed_lines(code), None, "{code:?} hides what it says");
    }
}

#[test]
fn a_command_that_is_opened_in_a_terminal_pane_is_typed_as_one_line_with_no_return() {
    assert_eq!(typed_command("cargo test --lib").as_deref(), Some("cargo test --lib"));
    assert_eq!(typed_command("  git status --short  \n").as_deref(), Some("git status --short"), "the spaces at its ends go");
    assert_eq!(typed_command("$ npm test").as_deref(), Some("npm test"), "a prompt that every line has is taken off, as for a block");
    assert_eq!(typed_command("echo $HOME").as_deref(), Some("echo $HOME"));
}

#[test]
fn a_command_of_more_lines_than_one_or_with_nothing_to_run_or_a_hidden_key_is_not_typed() {
    for command in ["ls\necho done", "cat <<EOF\nhi\nEOF", "", "   ", "# a comment", "ls \u{1b}[A", "echo a\u{4}", "echo \u{202e}hidden", "a\rb"] {
        assert_eq!(typed_command(command), None, "{command:?}");
    }
    assert_eq!(typed_command(&format!("echo {}", "x".repeat(MOST_BYTES))), None, "too long for one press");
}
