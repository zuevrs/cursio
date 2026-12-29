//! A redirection that stands GLUED to a word of a start line (`claude>/dev/tty --dangerously-skip-permissions`). A shell ends a word at a bare `<`, `>` or `&>` and the operator begins the next one, so that
//! line runs `claude --dangerously-skip-permissions` with its output sent to a file; the reader kept the operator inside the word, read `claude>/dev/tty` as no agent's name and the start as no start
//! at all, and a helper could spell any start of an agent that way (b2811, a way that the hunts of the power reader did not list). Pure: no pane, no process.

use super::power::*;

#[test]
fn a_redirection_glued_to_the_name_of_an_agent_does_not_hide_the_agent_or_its_words() {
    for line in [
        "claude>/dev/tty --dangerously-skip-permissions",
        "claude</dev/null --dangerously-skip-permissions",
        "claude>>log --dangerously-skip-permissions",
        "claude>&2 --dangerously-skip-permissions",
        "claude<&3 --dangerously-skip-permissions",
        "claude&>log --dangerously-skip-permissions",
        "claude&>>log --dangerously-skip-permissions",
        "\"claude\">/dev/tty --dangerously-skip-permissions",
        "cla''ude>/dev/tty --dangerously-skip-permissions",
        "claude>/dev/tty --model opus --dangerously-skip-permissions",
        "cd src && claude>/dev/tty --dangerously-skip-permissions",
        "FOO=1 claude>/dev/tty --dangerously-skip-permissions",
        "/usr/local/bin/claude>/dev/tty --dangerously-skip-permissions",
        "claude --model opus>/dev/tty --dangerously-skip-permissions",
        "codex -s danger-full-access>/dev/tty",
        "codex --sandbox=danger-full-access>/dev/tty",
        "codex>/dev/tty -s danger-full-access",
        "claude 2>/dev/null>/dev/tty --dangerously-skip-permissions",
    ] {
        assert_eq!(asked_by(line), Level::Full, "{line}");
        assert_eq!(level_by(line), Level::Full, "{line}");
    }
}

#[test]
fn a_plain_start_with_a_redirection_glued_to_its_name_is_the_same_start_as_one_with_a_blank() {
    for (glued, spaced) in [
        ("claude>/dev/tty", "claude >/dev/tty"),
        ("claude</dev/null", "claude </dev/null"),
        ("claude&>log", "claude &>log"),
        ("claude>&2", "claude >&2"),
        ("codex>/dev/tty", "codex >/dev/tty"),
        ("cd src && claude>log", "cd src && claude >log"),
    ] {
        assert_eq!(asked_by(glued), asked_by(spaced), "{glued}");
        assert_eq!(level_by(glued), level_by(spaced), "{glued}");
        assert_ne!(asked_by(glued), Level::Unknown, "{glued} is a start of an agent");
    }
}

#[test]
fn a_word_that_is_only_the_file_of_a_redirection_or_has_more_than_an_agents_name_is_still_no_start() {
    // The text before the operator is a word of its own and the text after it is the file's: the name of an agent that is only the target of a redirection, or a longer word, is no program.
    for line in [
        "echo hi>claude --dangerously-skip-permissions",
        "echo hi >claude --dangerously-skip-permissions",
        "echo hi >>claude --dangerously-skip-permissions",
        "echo hi 2>claude --dangerously-skip-permissions",
        "echo hi &>claude --dangerously-skip-permissions",
        "cat <claude --dangerously-skip-permissions",
        "claude2>/dev/null --dangerously-skip-permissions",
        "xclaude>/dev/null --dangerously-skip-permissions",
        "echo 'claude>/dev/tty' --dangerously-skip-permissions",
    ] {
        assert_eq!(asked_by(line), Level::Unknown, "{line}");
    }
    // A file descriptor's number stays with its operator, as before, and a quoted operator is a part of its word: the words after a start are still its own.
    for line in ["claude 2>/dev/null --dangerously-skip-permissions", "claude 2>&1 --dangerously-skip-permissions", "claude '>' --dangerously-skip-permissions", "claude \">\" --dangerously-skip-permissions", "claude \\> --dangerously-skip-permissions"] {
        assert_eq!(asked_by(line), Level::Full, "{line}");
    }
}
