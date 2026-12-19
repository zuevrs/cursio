//! `cursio --help` as a person on Windows reads it (`build208_win_words_and_dead_rows`, w5). The text is written once, as a Mac says it, and is a Mac's and
//! Linux's byte for byte (`help_as` in `main.rs`); this makes the one of Windows from it:
//!
//! - the verbs that Windows refuses (`doctor::windows::NOT_YET`, the list that `cursio doctor` tells what does not work there yet by, and that `main` refuses
//!   the verbs from) are not offered: each entry that names one, and the lines under it, is left out;
//! - the few phrases that name the Mac are said as a Windows PC says them (`PHRASES`);
//! - the last paragraph names the key of the settings of Windows and the file that this program makes (`config::config_path`), not a path that is typed in
//!   a string.

use crate::doctor::windows::NOT_YET;

/// Whether the help is Windows': in the program on Windows. A test reads the Mac's help whatever system runs it (`help_as` takes the system as a value), as
/// the words of the window do (`os_words::windows_words`, which a build with no window has not).
pub(crate) fn here() -> bool {
    cfg!(windows) && !cfg!(test)
}

/// Whether the verb `verb` is run on the system that `windows` says: every verb is on a Mac and on Linux, and on Windows every one that `doctor::windows::NOT_YET` does not refuse (`main` leaves with 3 for
/// those). What is offered of a verb (its words in the scripts of the shells, its row of `cursio actions`, the tools of `cursio mcp` that run it) is held to this, so that no list offers what `main` refuses.
/// The system is a value for the reason that `here` gives.
pub(crate) fn runs(verb: &str, windows: bool) -> bool {
    !windows || !NOT_YET.iter().any(|row| row.verb == Some(verb))
}

/// The phrases of the usage that name the Mac, each with the one that stands for it on Windows. A phrase is found once in the Mac's text, and not at all in
/// Windows': a test holds each to that, so that a word of the usage that changes does not leave a phrase here that nothing says.
pub(crate) const PHRASES: &[(&str, &str)] = &[
    // `cursio open`: the window it opens the folder in is the one of the computer it is typed on.
    ("of this Mac", "of this computer"),
    // `cursio import`: the key of another terminal that it brings along is the Alt key where the person is on Windows (Settings says `Alt as Meta`).
    ("Option key", "Alt key"),
];

/// The verb that a line of the usage is the first line of an entry for, read as `usage_of` reads it: `       cursio screen windows|shot|...` is `screen`.
pub(crate) fn verb_named(line: &str) -> Option<&str> {
    line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("cursio ")).and_then(|named| named.split_whitespace().next())
}

/// The usage without the entries of the verbs that Windows refuses. An entry is the line that names a verb and the lines under it, up to the next entry or
/// the next empty line (`usage_of` cuts one the same way).
fn without_refused(usage: &str) -> String {
    let refused: Vec<&str> = NOT_YET.iter().filter_map(|row| row.verb).collect();
    let mut kept = String::with_capacity(usage.len());
    let mut leaving = false;
    for line in usage.split_inclusive('\n') {
        if let Some(verb) = verb_named(line) {
            leaving = refused.contains(&verb);
        } else if line.trim().is_empty() {
            leaving = false;
        }
        if !leaving {
            kept.push_str(line);
        }
    }
    kept
}

/// The last paragraph for Windows: what the Mac's says before its sentence about the settings is kept, and the sentence names the key of Windows and the
/// file `settings` (the place that `config::config_path_text` says).
fn tail_for(tail: &str, settings: &str) -> String {
    let before = tail.split_once("Settings: ").map_or(tail, |(before, _)| before);
    format!("{before}Settings: Ctrl+, in the window, or\n{settings}\n")
}

/// `cursio --help` for Windows. `usage` is everything the Mac's says but its last paragraph, `tail` is that paragraph, and `settings` is the file of the
/// settings as this program makes its place.
pub(crate) fn text(usage: &str, tail: &str, settings: &str) -> String {
    let mut text = without_refused(usage);
    for (mac, windows) in PHRASES {
        text = text.replace(mac, windows);
    }
    text.push_str(&tail_for(tail, settings));
    text
}
