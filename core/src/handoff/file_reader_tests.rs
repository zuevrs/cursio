//! The line that gives an agent a long first message from a file is written for the shell that reads it (`b913`, seen by `fix201`: it was one line for the
//! shells that read `"$(...)"`, so fish before 3.4 and csh were given a line they cannot read, and a shell with no such line was given one all the same).

use super::*;
use crate::testkit::scratch::Scratch;

const FILE: &str = "/data/briefs/x.md";

/// The line for `shell` that starts `command` with the text of `FILE`, none where the shell has no reader or the agent takes no first message.
fn line(shell: &str, command: &str) -> Option<String> {
    file_reader_of(shell).and_then(|reader| start_line_from_file(command, Path::new(FILE), reader))
}

#[test]
fn a_shell_is_known_by_its_own_name_and_not_by_its_folder_or_the_dash_of_a_login() {
    for name in ["sh", "bash", "zsh", "dash", "ksh", "ash", "/bin/zsh", "/opt/homebrew/bin/bash", "-zsh", "-bash", " zsh "] {
        assert_eq!(file_reader_of(name), Some(FileReader::Posix), "{name:?}");
    }
    for name in ["fish", "/opt/homebrew/bin/fish", "/usr/bin/fish", "-fish"] {
        assert_eq!(file_reader_of(name), Some(FileReader::Fish), "{name:?}");
    }
    for name in ["csh", "tcsh", "/bin/csh", "/bin/tcsh", "-tcsh"] {
        assert_eq!(file_reader_of(name), Some(FileReader::Csh), "{name:?}");
    }
    // No line reads a file in these, and a name that is not known is not guessed at: the text is typed whole, as a short one is.
    for name in ["nu", "/opt/homebrew/bin/nu", "xonsh", "elvish", "pwsh", "cmd", "rc", "zsh-like", "fishy", "", "   ", "/"] {
        assert_eq!(file_reader_of(name), None, "{name:?}");
    }
}

#[test]
fn the_shells_that_read_a_dollar_line_get_the_line_of_fix201() {
    for shell in ["sh", "bash", "zsh", "dash", "ksh"] {
        assert_eq!(line(shell, "claude").as_deref(), Some("claude \"$(cat /data/briefs/x.md; rm -f /data/briefs/x.md)\""), "{shell}");
        assert_eq!(line(shell, "opencode").as_deref(), Some("opencode --prompt \"$(cat /data/briefs/x.md; rm -f /data/briefs/x.md)\""), "{shell}");
    }
}

#[test]
fn fish_gets_its_own_substitution_which_no_version_reads_wrong() {
    // Before 3.4 fish has no `$(...)`: in double quotes it is plain text and the agent would be given the words of the line as its first message. Its own
    // `(...)` is read by every version, and cuts what is printed into a word for each line, so `string join` puts the lines back as the one word.
    let fish = line("fish", "claude").expect("a line");
    assert_eq!(fish, "claude (string join \\n (cat /data/briefs/x.md; rm -f /data/briefs/x.md))");
    assert!(!fish.contains("$("), "{fish}");
    assert_eq!(
        line("/opt/homebrew/bin/fish", "gemini").as_deref(),
        Some("gemini -i (string join \\n (cat /data/briefs/x.md; rm -f /data/briefs/x.md))"),
        "the flag stands before the word, as it does for the other shells"
    );
    // A name that needs quoting is quoted for fish as it is for every shell (`'` ends and `\'` is a quote outside them, in fish too).
    let odd = start_line_from_file("opencode", Path::new("/a b/it's.md"), FileReader::Fish);
    assert_eq!(odd.as_deref(), Some("opencode --prompt (string join \\n (cat '/a b/it'\\''s.md'; rm -f '/a b/it'\\''s.md'))"));
}

#[test]
fn csh_and_tcsh_get_backquotes_and_only_for_a_text_of_one_line() {
    // Neither has `$(...)`: csh answers "Illegal variable name" and the agent is not started, and the file stays.
    let csh = line("tcsh", "claude").expect("a line");
    assert_eq!(csh, "claude \"`cat /data/briefs/x.md; rm -f /data/briefs/x.md`\"");
    assert!(!csh.contains("$("), "{csh}");
    assert_eq!(line("csh", "codex").as_deref(), Some("codex \"`cat /data/briefs/x.md; rm -f /data/briefs/x.md`\""));
    // Inside double quotes the backquotes still cut the output into a word for each line, so a text with a line break would be several words.
    assert!(reads_from_file("tcsh", "the words of a task, one line"));
    assert!(!reads_from_file("tcsh", "two\nlines"));
    assert!(!reads_from_file("csh", "two\r\nlines"));
    assert!(reads_from_file("zsh", "two\nlines") && reads_from_file("fish", "two\nlines"), "the others take any text");
    assert!(!reads_from_file("nu", "one line") && !reads_from_file("", "one line"));
}

#[test]
fn a_person_is_told_when_a_long_text_is_typed_whole_because_of_their_shell_and_never_for_another_reason() {
    let long = MOST_TYPED_LINE + 1;
    // A shell with no line for it, a text too long to be typed: told. A line that is short is no news, whatever the shell.
    assert!(went_whole_for_the_shell(long, "nu", "words") && went_whole_for_the_shell(long, "", "words"));
    assert!(went_whole_for_the_shell(long, "tcsh", "two\nlines"), "csh has no line for a text of two lines");
    assert!(!went_whole_for_the_shell(MOST_TYPED_LINE, "nu", "words"), "a line that can be typed is typed");
    // A shell that has a line is not the reason when the line is long all the same (the file could not be written): that is not told as the shell's.
    assert!(!went_whole_for_the_shell(long, "zsh", "words") && !went_whole_for_the_shell(long, "fish", "two\nlines") && !went_whole_for_the_shell(long, "tcsh", "words"));
    assert_eq!(
        typed_whole_words("/opt/homebrew/bin/nu", "claude"),
        "nu cannot read a long text from a file, so the text is typed in whole: if claude does not start, the line was too long for nu"
    );
    assert!(typed_whole_words("-tcsh", "Codex").starts_with("tcsh cannot read a long text from a file"));
    assert!(typed_whole_words("", "Codex").starts_with("The shell cannot read"), "a shell with no name is not given a made-up one");
}

#[test]
fn a_long_text_goes_by_a_file_only_to_a_shell_that_has_a_line_to_read_it_with() {
    let home = Scratch::new("first_message_shells");
    let typed = format!("claude '{}'", "x".repeat(2 * MOST_TYPED_LINE));
    let one_line = "all the words of a task, one line";
    let which = |shell: &str, text: &str, name: &str| {
        let dir = home.path().join(name);
        let line = typed_or_from_file("claude", typed.clone(), text, "new task", &dir, 1, shell);
        let kept: Vec<PathBuf> = std::fs::read_dir(&dir).map(|rows| rows.flatten().map(|row| row.path()).collect()).unwrap_or_default();
        (line, kept)
    };
    for (shell, opens) in [("zsh", "claude \"$(cat "), ("fish", "claude (string join \\n (cat "), ("tcsh", "claude \"`cat ")] {
        let (line, kept) = which(shell, one_line, shell);
        assert!(line.starts_with(opens), "{shell}: {line}");
        assert!(line.len() < MOST_TYPED_LINE, "{shell}: a short line: {} bytes", line.len());
        assert_eq!(kept.len(), 1, "{shell}: {kept:?}");
        assert_eq!(std::fs::read_to_string(&kept[0]).unwrap(), one_line, "{shell}: the text, not the line that was too long");
    }
    // The shells that have no line are typed the text whole, as a short one is, and nothing is written for them: no line would read the file and remove it.
    for shell in ["nu", "xonsh", "pwsh", "", "an-unknown-shell"] {
        let (line, kept) = which(shell, one_line, &format!("none-{shell}"));
        assert_eq!(line, typed, "{shell:?}");
        assert!(kept.is_empty(), "{shell:?}: {kept:?}");
        assert!(!home.path().join(format!("none-{shell}")).exists(), "{shell:?}: not even the folder");
    }
    // csh takes one line: a text with a line break in it is typed whole, with no file.
    let (line, kept) = which("tcsh", "two\nlines", "tcsh-two-lines");
    assert_eq!((line.as_str(), kept.is_empty()), (typed.as_str(), true));
    // And a text that is short is typed as it is, whatever the shell.
    for shell in ["zsh", "fish", "tcsh", "nu"] {
        assert_eq!(typed_or_from_file("claude", "claude 'hi'".to_string(), "hi", "new task", &home.path().join("short"), 1, shell), "claude 'hi'", "{shell}");
    }
    assert!(!home.path().join("short").exists());
}
