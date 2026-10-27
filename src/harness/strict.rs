//! A wait that gave up, told to whoever runs the script (`CURSIO_SCRIPT_STRICT`, `CURSIO_SCRIPT_WAITS_LOG`; b169).
//!
//! A `wait_for` that runs out of time says so in one line on the app's stderr and the script goes on. Where that stderr is a file that
//! nobody reads (and in the e2e suite it is), the give-up is not seen at all: the steps that follow read what was never there and a
//! picture is taken of the wrong thing, or nothing breaks and each run is only slower by the whole wait (`golden_chat_newline` waited
//! 65 s for the end of an answer that the report cuts at 90 characters, in every run since r79, and its one red was that wait). Two
//! switches, set by whoever RUNS a script and never by a script or a person:
//!
//! - `CURSIO_SCRIPT_STRICT=1` ends the run at the first wait that gives up, or that could not be read, with a line that says which, and
//!   an exit code of 3, so that a runner (`lanes`) sees a red where there was a quiet slow green. Empty or `0` is off, as it was.
//! - `CURSIO_SCRIPT_WAITS_LOG=FILE` adds one line to FILE for each wait that gave up (what a census of the suite reads), whatever the
//!   first switch says: the script, the report, the time given and the time waited in milliseconds, and the text.
//!
//! Nothing here runs for a script whose waits are found, so a run that does not set them is the run it was.

use super::Wait;
use std::io::Write as _;
use std::time::Duration;

/// The exit code of a run that a strict wait ended: not 0 (it is red) and not 1 or 2 (what a panic and a usage error say).
pub(super) const ENDED_BY_A_WAIT: i32 = 3;

/// Whether `CURSIO_SCRIPT_STRICT` is on: anything but empty or `0`.
pub(super) fn is_strict() -> bool {
    is_on(std::env::var("CURSIO_SCRIPT_STRICT").ok().as_deref())
}

fn is_on(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|value| !value.is_empty() && value != "0")
}

/// The line of a census for a wait that gave up: tab-separated, so that the text (which may have spaces) is the last column and a
/// tab or a new line in it is a space.
pub(super) fn census_line(script: &str, wait: &Wait, waited: Duration) -> String {
    let flat = |text: &str| text.replace(['\t', '\r', '\n'], " ");
    format!("{}\t{}\t{}\t{}\t{}\n", flat(script), wait.kind, wait.limit.as_millis(), waited.as_millis(), flat(&wait.text))
}

/// Adds `wait` to the census file, if one is named. A file that cannot be written is not a reason to stop a script.
pub(super) fn note_give_up(script: &str, wait: &Wait, waited: Duration) {
    let Some(path) = std::env::var_os("CURSIO_SCRIPT_WAITS_LOG").filter(|path| !path.is_empty()) else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(census_line(script, wait, waited).as_bytes());
    }
}

/// What a strict run says as it ends, on one line that carries `cursio:` (the ui-kit's `shot` shows the lines that do) and `FAIL`
/// (what the e2e scripts look for).
pub(super) fn ending(script: &str, why: &str) -> String {
    format!("cursio: FAIL - {script}: ended at its first wait_for that did not end by its words ({why}); CURSIO_SCRIPT_STRICT is on")
}

/// Ends the run: a strict script that has given up on a wait does not go on to read what is not there.
pub(super) fn end_the_run(script: &str, why: &str) -> ! {
    eprintln!("{}", ending(script, why));
    std::process::exit(ENDED_BY_A_WAIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(text: &str) -> Wait {
        Wait { kind: "chat".into(), limit: Duration::from_millis(30_000), text: text.into() }
    }

    #[test]
    fn strict_is_on_for_a_word_and_off_for_nothing_empty_or_zero() {
        assert!(!is_on(None));
        assert!(!is_on(Some("")));
        assert!(!is_on(Some("  ")));
        assert!(!is_on(Some("0")));
        assert!(is_on(Some("1")));
        assert!(is_on(Some("yes")));
        assert!(is_on(Some(" 1 ")));
    }

    #[test]
    fn a_give_up_is_one_line_of_five_columns_with_the_text_last_and_whole() {
        let line = census_line("scenes/golden_chat_newline.txt", &wait("said: The end."), Duration::from_millis(30_012));
        assert_eq!(line, "scenes/golden_chat_newline.txt\tchat\t30000\t30012\tsaid: The end.\n");
        assert_eq!(line.matches('\n').count(), 1);
        // A tab or a break in the text or in the name of the script does not make a column or a line more.
        let line = census_line("a\tb", &wait("two\nlines\tand a tab"), Duration::ZERO);
        assert_eq!(line.matches('\t').count(), 4, "{line:?}");
        assert_eq!(line.matches('\n').count(), 1, "{line:?}");
        assert!(line.ends_with("two lines and a tab\n"), "{line:?}");
    }

    #[test]
    fn the_end_of_a_strict_run_says_what_it_was_and_is_a_line_the_shot_tool_shows() {
        let said = ending("x.txt", "chat gave up after 30000 ms: \"The end.\"");
        assert!(said.starts_with("cursio: FAIL - x.txt: "), "{said}");
        assert!(said.contains("\"The end.\"") && said.contains("CURSIO_SCRIPT_STRICT"), "{said}");
        assert!(!said.contains('\n'), "one line: {said}");
        assert_ne!(ENDED_BY_A_WAIT, 0);
    }
}
