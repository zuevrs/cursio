//! What `cursio plugin` prints of words that a plugin, a program that it started or the server of a remote update wrote: the output of `plugin run`,
//! the summary of a build, the report of an install and the error of `plugin update --all`. A terminal obeys what such words carry (a sequence that
//! writes to the clipboard or clears the screen, a bell, a backspace, a carriage return that draws over the line, a mark that turns the text round),
//! so none of it gets there; the layout of the rest (the line ends and the tabs) is as it was written.

use super::*;

/// What a hostile program writes: a write to the clipboard (OSC 52), a clear of the screen, a bell, a backspace, a carriage return that draws over
/// what came before it, the one-byte form of a control sequence (U+009B), a mark that turns the text round and one that takes no room, between
/// words, a tab and a line end that are to stay.
const HOSTILE: &str = "ok\x1b]52;c;aGFjaw==\x07 \x1b[2J\x07\x08x\ryz\u{9b}31m\u{202e}rtl\u{200b}\tkept\r\nlast";

/// Whether a terminal that is shown `text` has nothing to obey in it: no control but the line end and the tab, and no mark that turns the text round
/// or takes no room.
fn is_fit(text: &str) -> bool {
    text.chars().all(|ch| ch == '\n' || ch == '\t' || (!ch.is_control() && !crate::graphemes::is_unseen(ch)))
}

/// The words of `HOSTILE` that are not the terminal's to obey, with the tab and the line end between them as they were written, and nothing of what the sequences
/// said (the payload of the write to the clipboard, what a clear of the screen is made of): a sequence goes whole, and is not left as a few letters.
fn keeps_the_words_and_the_layout(text: &str) -> bool {
    text.starts_with("ok") && text.contains("rtl\tkept\nlast") && ["aGFjaw", "52;c", "[2J", "31m"].iter().all(|piece| !text.contains(*piece))
}

#[test]
fn the_output_of_a_remote_run_is_fit_for_a_terminal() {
    let (to_stderr, to_stdout) = run_texts(HOSTILE, None);
    assert!(is_fit(&to_stdout), "stdout: {to_stdout:?}");
    assert!(keeps_the_words_and_the_layout(&to_stdout), "stdout: {to_stdout:?}");
    assert_eq!(to_stderr, "", "nothing was said on standard error");
}

#[test]
fn the_errors_of_a_remote_run_are_fit_for_a_terminal() {
    let (to_stderr, to_stdout) = run_texts("fine\n", Some(HOSTILE));
    assert!(is_fit(&to_stderr), "stderr: {to_stderr:?}");
    assert!(keeps_the_words_and_the_layout(&to_stderr), "stderr: {to_stderr:?}");
    assert_eq!(to_stdout, "fine\n", "what a plugin printed that is plain is as it was");
}

#[test]
fn the_summary_of_a_build_is_fit_for_a_terminal() {
    let outcome = crate::plugin_build::BuildOutcome {
        exit_code: 1,
        timed_out: false,
        status: BuildStatus::default(),
        stdout_summary: format!("{HOSTILE}\nbuild log: x\n"),
        log_path: std::path::PathBuf::new(),
    };
    let text = build_text(&outcome);
    assert!(is_fit(&text), "{text:?}");
    assert!(keeps_the_words_and_the_layout(&text) && text.ends_with("build log: x\n"), "{text:?}");
}

#[test]
fn the_report_of_an_install_is_fit_for_a_terminal() {
    let text = install_text(&format!("Installed {HOSTILE}\n"));
    assert!(is_fit(&text), "{text:?}");
    assert!(text.starts_with("Installed ok") && text.contains("rtl\tkept\nlast"), "{text:?}");
}

#[test]
fn the_error_of_an_update_of_all_is_fit_for_a_terminal() {
    // The id is a folder's name, and the error is what git or a remote said.
    let line = update_failure("de\x1b[2Jmo", HOSTILE);
    assert!(is_fit(&line), "{line:?}");
    assert!(line.starts_with("cursio: de") && line.contains("mo: ok"), "{line:?}");
    assert!(line.contains("rtl\tkept\nlast"), "{line:?}");
}

#[test]
fn plain_words_are_printed_as_they_are_and_a_log_that_was_written_on_windows_loses_its_carriage_returns() {
    assert_eq!(run_texts("a\tb\nc\n", Some("e1\ne2")), ("e1\ne2\n".to_string(), "a\tb\nc\n".to_string()), "a line end is added where there is none");
    assert_eq!(run_texts("one\r\ntwo\r\n", None).1, "one\ntwo\n", "a carriage return that is part of a line end is part of it");
    assert_eq!(run_texts("", Some("")), (String::new(), String::new()), "nothing is nothing");
    assert_eq!(install_text("Installed demo: 1 command (ping)\n"), "Installed demo: 1 command (ping)\n");
    assert_eq!(update_failure("demo", "git failed: no route to the host"), "cursio: demo: git failed: no route to the host");
}
