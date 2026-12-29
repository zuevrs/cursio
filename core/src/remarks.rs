//! The remark key of a trial window, and what it leaves behind for someone to read.
//!
//! A person who tries a trial build (a Cursio that has a data folder of its own: `CURSIO_HOME` is set) sees a fault where it happens, and telling it
//! later loses the place. The chord `Cmd+Shift+Option+R` (`chord`) opens a one-line sheet that says "Remark": Return keeps the window's state beside
//! the words that were written, Escape keeps nothing. This file is what stands under the window: when the key exists at all, how a keep is named
//! and read back, and `cursio remarks`. `keeping.rs` is the writing of a keep; the window's side is `remark_ui.rs` (the sheet), `shell/remark.rs`
//! (the chord and the gathering) and `remark_picture.rs` (the window's own picture).
//!
//! A keep is a folder `NNN` in `~/.cursio-remarks/`, which is not inside `CURSIO_HOME`: the data folder of a trial goes with the trial, and a remark
//! is read after it. Its files are one for each thing that was gathered (`REMARK_FILE` and the pieces below), each written whole or not at all, in a
//! folder that is the person's alone. A piece that cannot be gathered or written is said in `remark.txt` and stops none of the others, and `remark.txt` is
//! written last, so a folder that has it is a whole keep. Nothing here reaches the network, and no key, token or environment is in a piece.

use std::io::Write;
use std::path::{Path, PathBuf};

pub mod keeping;
#[allow(unused_imports)]
pub use keeping::{Gathered, Kept, Moment, keep, log_tail};

/// The folder of the keeps, in the person's home.
pub const FOLDER: &str = ".cursio-remarks";

/// The words of the keep and its facts: what was written, when, which build, and what is not in the folder and why.
pub const REMARK_FILE: &str = "remark.txt";
/// The window as a script's `describe` step says it (`Shell::describe`).
pub const DESCRIBE_FILE: &str = "describe.txt";
/// The last lines of the window's own log (`window_log`).
pub const LOG_FILE: &str = "window_log_tail.txt";
/// The scene that is drawn behind the Thread, and the settings that make it.
pub const SCENE_FILE: &str = "scene.txt";
/// The kinds of the panes and which one has the keyboard; no content.
pub const PANES_FILE: &str = "panes.txt";
/// The window's own picture.
pub const PICTURE_FILE: &str = "window.png";

/// What `remark.txt` says where the sheet was closed with no words: the state is the point of the keep, and a keep with no words is still one.
pub const NO_WORDS: &str = "(no words)";

/// The letters of the words in a line of `cursio remarks`.
const LISTED_LETTERS: usize = 80;
/// The letters of the commit in a line of `cursio remarks`: a build that had changes that were not committed says `+` after them.
const BUILD_LETTERS: usize = 12;

const USAGE: &str = "usage: cursio remarks               the remarks that a trial window kept, newest first\n       cursio remarks show NUMBER   one remark: what was written, and the files kept with it\n";

#[cfg(all(any(test, test_support), any(feature = "gui", unix)))]
thread_local! {
    /// A test that wants its window to be a trial says so here, for its own thread alone: `CURSIO_HOME` is read by every test of the process, so no test sets it.
    pub static AS_TRIAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this process is a trial window: it has a data folder of its own, which the window reads from `CURSIO_HOME` and never sets itself
/// (`config::data_dir`). The key exists in such a window and in no other.
pub fn is_trial() -> bool {
    std::env::var_os("CURSIO_HOME").is_some() || said_by_a_test()
}

#[cfg(all(any(test, test_support), any(feature = "gui", unix)))]
fn said_by_a_test() -> bool {
    AS_TRIAL.with(std::cell::Cell::get)
}

/// What a build that is no test says: it is no trial.
#[cfg(not(any(test, test_support)))]
fn said_by_a_test() -> bool {
    false
}

/// A test build with neither a window nor Unix (a headless test build on Windows) has no hook above and so no trial: it had no function of this name and did not compile.
#[cfg(all(any(test, test_support), not(any(feature = "gui", unix))))]
fn said_by_a_test() -> bool {
    false
}

/// The chord that opens the sheet on a Mac, as GPUI writes it: Shift, Option and Command with R (nothing in the table of the window's keys has it).
pub const MAC_CHORD: &str = "alt-cmd-shift-r";
/// The same on the other systems, which have Ctrl where a Mac has Command.
pub const PC_CHORD: &str = "ctrl-alt-shift-r";

/// The chord that opens the sheet, in a window that is a trial and in none else.
pub fn chord(trial: bool) -> Option<&'static str> {
    trial.then_some(if cfg!(target_os = "macos") { MAC_CHORD } else { PC_CHORD })
}

/// Where the keeps are: `FOLDER` in the home of the person. A test never writes there: its keeps lie in the state folder of its own process.
pub fn root() -> PathBuf {
    #[cfg(any(test, test_support))]
    {
        crate::config::data_dir().join(FOLDER)
    }
    #[cfg(not(any(test, test_support)))]
    {
        crate::os_paths::home_dir().join(FOLDER)
    }
}

/// How a number is written as the name of a folder: three digits, and more only where it is past 999.
pub fn name_of(number: u64) -> String {
    format!("{number:03}")
}

/// The number that a folder's name says, and nothing for a name that `name_of` would not have made.
fn number_of(name: &str) -> Option<u64> {
    let number: u64 = name.parse().ok().filter(|_| name.bytes().all(|byte| byte.is_ascii_digit()))?;
    (name == name_of(number)).then_some(number)
}

/// The keeps in `root`, the oldest first. A folder that is not there has none. A name that is not a number, a file and a link that is named like a number
/// are not keeps and are left alone.
pub fn numbers(root: &Path) -> std::io::Result<Vec<(u64, PathBuf)>> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found: Vec<(u64, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| Some((number_of(&entry.file_name().to_string_lossy())?, entry.path())))
        .collect();
    found.sort();
    Ok(found)
}

/// The facts of a `remark.txt` that a line of the list tells.
struct Facts {
    when: String,
    words: String,
    build: String,
}

/// The facts that a `remark.txt` states; the first line of each name counts, and a fact that is not there is a blank.
fn facts_of(text: &str) -> Facts {
    let mut facts = Facts { when: String::new(), words: String::new(), build: String::new() };
    let (mut when, mut words, mut build) = (false, false, false);
    for row in text.lines() {
        match row.split_once(": ") {
            Some(("remark", value)) if !words => (facts.words, words) = (value.to_string(), true),
            Some(("when", value)) if !when => (facts.when, when) = (value.to_string(), true),
            Some(("build", value)) if !build => (facts.build, build) = (value.to_string(), true),
            _ => {}
        }
    }
    facts
}

/// The build as a line of the list says it: the first letters of the commit, and a `+` where the tree had changes that were not committed.
fn short_build(build: &str) -> String {
    let (commit, changes) = match build.split_once('+') {
        Some((commit, _)) => (commit, "+"),
        None => (build, ""),
    };
    format!("{}{changes}", crate::graphemes::head(commit, BUILD_LETTERS))
}

/// The words of a keep as the list shows them: cut at a whole letter, with a mark where.
fn listed_words(words: &str) -> String {
    let head = crate::graphemes::head(words, LISTED_LETTERS);
    if head.len() < words.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// One line for each keep, the newest first: the number, the clock, the words and the build.
pub fn list_lines(root: &Path) -> std::io::Result<Vec<String>> {
    let mut lines = Vec::new();
    for (number, folder) in numbers(root)?.into_iter().rev() {
        let line = match std::fs::read_to_string(folder.join(REMARK_FILE)) {
            Ok(text) => {
                let facts = facts_of(&text);
                format!("{}  {}  {}  {}", name_of(number), facts.when, listed_words(&facts.words), short_build(&facts.build))
            }
            // A folder without its `remark.txt` is a keep that was cut short: it is shown, and not passed over.
            Err(error) => format!("{}  ({}: {})", name_of(number), REMARK_FILE, crate::io_words::why(&error)),
        };
        lines.push(line);
    }
    Ok(lines)
}

/// What `cursio remarks show` prints for one keep: where it is, `remark.txt` as it was written, and the names of the other files.
pub fn show_text(root: &Path, number: u64) -> Result<String, String> {
    let folder = root.join(name_of(number));
    let kept = match numbers(root) {
        Ok(all) => all.iter().any(|(found, _)| *found == number),
        Err(error) => return Err(crate::io_words::why_at(root, &error)),
    };
    if !kept {
        return Err(format!("there is no remark {}", name_of(number)));
    }
    let remark = std::fs::read_to_string(folder.join(REMARK_FILE)).map_err(|error| format!("{} cannot be read: {}", REMARK_FILE, crate::io_words::why_at(&folder, &error)))?;
    let mut names: Vec<String> = match std::fs::read_dir(&folder) {
        Ok(entries) => entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name != REMARK_FILE).collect(),
        Err(error) => return Err(crate::io_words::why_at(&folder, &error)),
    };
    names.sort();
    let mut text = format!("folder: {}\n{}", folder.display(), remark);
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str("files:");
    if names.is_empty() {
        text.push_str(" none");
    }
    for name in names {
        text.push_str("\n  ");
        text.push_str(&name);
    }
    text.push('\n');
    Ok(text)
}

/// `cursio remarks [show NUMBER]`. The exit is 0 for what was read, 1 for a folder or a keep that could not be read, and 2 for words that are no command.
pub fn command(args: &[String]) -> i32 {
    run(args, &root(), &mut std::io::stdout(), &mut std::io::stderr())
}

pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match args.first().map(String::as_str) {
        None => match list_lines(root) {
            Ok(lines) if lines.is_empty() => {
                let _ = writeln!(out, "no remarks are kept in {}", root.display());
                0
            }
            Ok(lines) => {
                for line in lines {
                    let _ = writeln!(out, "{line}");
                }
                0
            }
            Err(error) => {
                let _ = writeln!(err, "cursio remarks: {}: {}", root.display(), crate::io_words::why_at(root, &error));
                1
            }
        },
        Some("-h" | "--help" | "help") => {
            let _ = write!(out, "{USAGE}");
            0
        }
        Some("show") => {
            let [_, word] = args else {
                let _ = writeln!(err, "cursio remarks: show which remark?\n{USAGE}");
                return 2;
            };
            let Some(number) = word.parse::<u64>().ok().filter(|_| word.bytes().all(|byte| byte.is_ascii_digit())) else {
                let _ = writeln!(err, "cursio remarks: `{word}` is not a number of a remark\n{USAGE}");
                return 2;
            };
            match show_text(root, number) {
                Ok(text) => {
                    let _ = write!(out, "{text}");
                    0
                }
                Err(why) => {
                    let _ = writeln!(err, "cursio remarks: {why}");
                    1
                }
            }
        }
        Some(other) => {
            let _ = writeln!(err, "cursio remarks: unknown argument `{other}`\n{USAGE}");
            2
        }
    }
}
