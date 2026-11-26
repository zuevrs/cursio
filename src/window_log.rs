//! The window's own log, `window.log` in Cursio's data folder (`build137`, t5, b841), in its `logs` folder on Windows (`config::logs_dir`).
//!
//! A window that went black, or ended with no word, left nothing to read: the session server keeps the panes, the logs of `logging.rs` go to
//! standard error and only with `CURSIO_LOG`, and the window's own end was told to nobody. So the window writes one line for each thing that
//! happened to it: that it started (version, build, system, the number of its process), that it ended as it should, that a thread of it panicked (where, and the first
//! words), that the Mac went to sleep and woke, that a window that was shown drew no frame after a wake, a display change or a change to visible
//! and was nudged (`frame_watch`, b945), and, at the next start, that the run before it never said that it ended. `cursio doctor` says where the
//! file is.
//!
//! What it never holds: a prompt, a secret, the environment, the path of a person's file. The words of a panic are the program's own, and
//! they may quote what it was working on, so only the first line is kept, what stands between quotes, backticks or brackets is left out, so
//! is each word that is a path, an address, a setting or a long token, control characters become spaces, and the whole is cut to a bound at
//! a whole letter (`graphemes`). The place of a panic is the last three parts of the path of the source file, never a folder of the person.
//!
//! The file is at most `MOST` bytes. Before a line that would take it past that, the older half goes, from the start of a line, written by
//! `atomic_file::write` (whole or not at all, and through a link: a person who keeps the file as a link into another folder keeps the link).
//! A line that cannot be written is let go, and nothing here panics: a log never stops the window, and the panic hook runs while a thread is
//! already panicking, where a second panic ends the process.

use crate::atomic_file;
use std::cell::Cell;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The name of the file in the data folder.
pub const FILE: &str = "window.log";

/// The most bytes the file holds: 256 KB.
pub(crate) const MOST: usize = 256 * 1024;

/// The most bytes of the words of one line; a line is the time, two spaces, these and a line end.
const WORDS_MOST: usize = 480;

/// A word of this many letters or more is not told: a key or a token has that shape and a word of the program's own does not.
const TOKEN_LETTERS: usize = 20;

/// Where the window's log is.
pub fn path() -> PathBuf {
    crate::config::logs_dir().join(FILE)
}

// ---- what is written ----------------------------------------------------------------------------------------------------------------

/// The time as a line has it, in UTC and to the second: `2026-11-05 01:10:12Z`.
pub(crate) fn stamp(unix: i64) -> String {
    let (days, secs) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
    let (year, month, day) = crate::zone::civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// What a word of a panic's own words says of a person: a path, an address, a setting that holds a value, a name of the environment, or a long
/// token. Such a word is told as the mark, never as it is.
fn is_private(word: &str) -> bool {
    word.contains(['/', '\\', '=', '@']) || word.starts_with(['~', '$']) || word.chars().count() >= TOKEN_LETTERS || has_extension(word)
}

/// A word that ends in a dot and a short extension that has a letter in it (`taxes.pdf`, `main.rs,`): the end of a file's name whose start was a
/// word of its own, as a name with a space in it breaks into words. A number (`0.1.0`, `alpha.2`) and the end of a sentence are not one.
fn has_extension(word: &str) -> bool {
    let bare = word.trim_matches(|ch: char| !ch.is_alphanumeric());
    bare.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && (1..=5).contains(&ext.len()) && ext.chars().all(|ch| ch.is_ascii_alphanumeric()) && ext.chars().any(|ch| ch.is_ascii_alphabetic())
    })
}

/// The words of a line, made safe to keep: the first line only, what stands between quotes, backticks or brackets left out (`\u{2026}` in its
/// place), words that are private left out, control characters and runs of spaces made one space, and the whole cut to `most` bytes at a whole
/// letter, with `\u{2026}` where it was cut.
pub(crate) fn clean(words: &str, most: usize) -> String {
    let first = words.lines().next().unwrap_or_default();
    let mut kept = String::with_capacity(first.len().min(most + 8));
    let mut closer: Option<char> = None;
    let mut before: Option<char> = None;
    for ch in first.chars() {
        if let Some(close) = closer {
            if ch == close {
                closer = None;
                kept.push('\u{2026}');
            }
            before = Some(ch);
            continue;
        }
        match ch {
            '"' | '`' => closer = Some(ch),
            // A single quote after a letter is an apostrophe (`window's`), not the start of a quotation.
            '\'' if !before.is_some_and(char::is_alphanumeric) => closer = Some('\''),
            '[' => closer = Some(']'),
            '{' => closer = Some('}'),
            ch if ch.is_control() => kept.push(' '),
            ch => kept.push(ch),
        }
        before = Some(ch);
    }
    // A quotation that was never closed: the rest of the line was inside it.
    if closer.is_some() {
        kept.push('\u{2026}');
    }
    let told: Vec<&str> = kept.split_whitespace().map(|word| if is_private(word) { "\u{2026}" } else { word }).collect();
    tidy(&told.join(" "), most)
}

/// Words made fit to be ONE line of the file: the first line only, control characters and runs of spaces made one space, the whole cut to `most`
/// bytes at a whole letter with `\u{2026}` where it was cut. It leaves every word as it is: the words that a person's own text may be in go through
/// `clean` first, by whoever builds the line (`panic_line`), and the others (a fixed sentence, the version) are the window's own.
pub(crate) fn tidy(words: &str, most: usize) -> String {
    let first = words.lines().next().unwrap_or_default();
    let spaced: String = first.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let told = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = crate::graphemes::head_bytes(&told, most);
    if cut.len() < told.len() { format!("{cut}\u{2026}") } else { told }
}

/// The last parts of a source file's path (`src/workspace/limit_resume.rs`, or `gpui-0.3.9/src/window.rs` for a library): where a panic was, and
/// no folder of the person's, the home of whoever built it, or the registry's name.
pub(crate) fn place_of(file: &str, count: usize) -> String {
    let parts: Vec<&str> = file.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    parts[parts.len().saturating_sub(count)..].join("/")
}

/// The line for one thing that happened, to be added to the file: the time, two spaces, the words made one line, a line end.
pub(crate) fn line_of(unix: i64, words: &str) -> String {
    format!("{}  {}\n", stamp(unix), tidy(words, WORDS_MOST))
}

/// The newer half of the file stays: from the first line that starts in the last `most / 2` bytes. The file is not read whole (it may be
/// whatever a person pointed the link at), and it is replaced whole by `atomic_file::write`.
fn keep_newer_half(path: &Path, most: usize) -> std::io::Result<()> {
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let keep = (most / 2) as u64;
    let skip = len.saturating_sub(keep);
    file.seek(SeekFrom::Start(skip))?;
    let mut bytes = Vec::new();
    file.take(keep).read_to_end(&mut bytes)?;
    // What was cut at the front is the end of a line: it goes with it.
    let start = if skip > 0 { bytes.iter().position(|byte| *byte == b'\n').map_or(bytes.len(), |at| at + 1) } else { 0 };
    atomic_file::write(path, &bytes[start..], atomic_file::PRIVATE)
}

/// The end of the file at `path` as text, from the start of a line: at most `most` bytes of it, all of a file that holds no more, and none where it is not there or is no text. The
/// file is not read whole (it may be whatever a person pointed the link at), as `keep_newer_half` has it.
fn tail_text(path: &Path, most: usize) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let skip = file.metadata().ok()?.len().saturating_sub(most as u64);
    file.seek(SeekFrom::Start(skip)).ok()?;
    let mut bytes = Vec::new();
    file.take(most as u64).read_to_end(&mut bytes).ok()?;
    // What was cut at the front is the end of a line: it goes with it.
    let start = if skip > 0 { bytes.iter().position(|byte| *byte == b'\n').map_or(bytes.len(), |at| at + 1) } else { 0 };
    String::from_utf8(bytes.split_off(start)).ok()
}

/// Adds a whole line to the file at `path`: the older half goes first where the line would take it past `MOST`. The file is made for the person
/// alone where it is not there, and a link is followed.
pub(crate) fn add(path: &Path, line: &str) -> std::io::Result<()> {
    add_within(path, line, MOST)
}

/// `add` for a file that may hold `most` bytes. The two debug logs that a person switches on with a variable (`CURSIO_SCROLL_LOG`, `CURSIO_LOG`) are
/// written by the same rule, at the pace of the pointer, and each had no end while its variable stayed set (`b1609`). The size is looked at at the
/// moment of each write, as for the window's own log, and a line that is longer than a quarter of the bound is cut at a whole letter, its line end
/// kept, so that the older half going always leaves room for it and the file is within `most` after every line.
pub(crate) fn add_within(path: &Path, line: &str, most: usize) -> std::io::Result<()> {
    // On Windows the log is in a folder of its own (config::logs_dir) that the first line makes; elsewhere the folder is the data folder, as it was.
    if cfg!(windows) && let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let room = most / 4;
    let cut;
    let line = if line.len() > room {
        cut = format!("{}\n", crate::graphemes::head_bytes(line.trim_end_matches('\n'), room.saturating_sub(1)));
        cut.as_str()
    } else {
        line
    };
    let have = std::fs::metadata(path).map_or(0, |meta| meta.len());
    if have.saturating_add(line.len() as u64) > most as u64 {
        keep_newer_half(path, most)?;
    }
    let mut file = atomic_file::append_private(path)?;
    file.write_all(line.as_bytes())
}

/// What the run before this one left: whether its last word was that it started, which is what a run that was killed, lost its power or crashed
/// leaves, since a run that ends as it should says so. A file with neither word says nothing.
///
/// A start whose process is still there is no run that never ended: a second window that is opened on the same folder starts while the first one runs
/// (b1077), and the last word of the log is the first one's start. Each start says the number of its process (`start_words`); one from before that was
/// said has no number to ask after, and is what it always was. A number that has gone to another program since is told as a process that is there, which
/// is as far as a number goes.
pub(crate) fn last_run_never_ended(log: &str) -> bool {
    log.lines().rev().find_map(|line| {
        let words = line.split_once("  ").map_or(line, |(_, words)| words);
        if words.starts_with(START) {
            Some(!process_of(words).is_some_and(crate::os_process::is_alive))
        } else if words.starts_with(END) {
            Some(false)
        } else {
            None
        }
    })
    .unwrap_or(false)
}

/// The first words of the line that says a run began, and of the one that says it ended.
const START: &str = "started: ";
const END: &str = "ended as it should";

/// The number of the process that wrote a line that says a run began: the last words of it are `pid N`, none in a line from before that was said.
fn process_of(words: &str) -> Option<crate::os_process::Pid> {
    words.rsplit_once(", pid ")?.1.trim().parse().ok()
}

/// The macOS version as the system says it, `15.1`, with no program started for it (the window is a good place to start a program, but a
/// log that is written while the window is going down is not).
#[cfg(target_os = "macos")]
fn system_version() -> Option<String> {
    let name = c"kern.osproductversion";
    let mut size: libc::size_t = 0;
    // SAFETY: `name` is a C string that ends with a zero; a null buffer asks only for the size, which is written to `size`.
    let asked = unsafe { libc::sysctlbyname(name.as_ptr(), std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) };
    if asked != 0 || size == 0 || size > 64 {
        return None;
    }
    let mut bytes = vec![0u8; size];
    // SAFETY: `bytes` has `size` bytes, which is what the system said it would write at most, and `size` is where it says how many it wrote.
    let read = unsafe { libc::sysctlbyname(name.as_ptr(), bytes.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0) };
    if read != 0 {
        return None;
    }
    bytes.truncate(size);
    while bytes.last() == Some(&0) {
        bytes.pop();
    }
    String::from_utf8(bytes).ok().filter(|text| !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit() || ch == '.'))
}

#[cfg(not(target_os = "macos"))]
fn system_version() -> Option<String> {
    None
}

/// What the first line says of the run: the version, the build, the system and the number of its process, no more. The number is what a later start asks
/// after, to tell a run that is still going from one that never ended (`last_run_never_ended`).
pub(crate) fn start_words(version: &str, build: &str, system: Option<&str>, pid: u32) -> String {
    // The build is a short hash and, for a tree with changes, a short hash of them (`build.rs`); one that a person set in `CURSIO_BUILD` may be
    // anything, and is cut short of what `clean` takes for a token.
    let build = crate::graphemes::head(build, 18);
    let system = system.map_or_else(|| std::env::consts::OS.to_string(), |version| format!("macOS {version}"));
    format!("{START}cursio {version}, build {build}, {system}, {}, pid {pid}", std::env::consts::ARCH)
}

// ---- the window ---------------------------------------------------------------------------------------------------------------------

/// Where the panic hook writes: set once, in a place that may panic, so that the hook, which may not, only reads it.
static WRITES_TO: OnceLock<PathBuf> = OnceLock::new();

thread_local! {
    /// Whether this thread is inside a call whose panic the caller catches and looks for (`catch_quietly`): the hook leaves such a panic alone.
    static EXPECTED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `call` as `std::panic::catch_unwind` does and says its panic the same way, as the `Err`. The hook of the window (`start`) says nothing of a panic that comes in it: it is one
/// that the caller looks for and takes (`controls::stop_here` asks GPUI for a frame that a window's first draw has not made, and GPUI has no way to ask whether it has, but to panic),
/// not a crash, so it has no line in the log and no crash file (`crash_file`), which a person who sees one would take for a crash and send. Any panic outside such a call is told as before.
#[cfg(feature = "gui")]
pub fn catch_quietly<R>(call: impl FnOnce() -> R + std::panic::UnwindSafe) -> std::thread::Result<R> {
    let outside = EXPECTED.replace(true);
    let result = std::panic::catch_unwind(call);
    EXPECTED.set(outside);
    result
}

pub(crate) fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// One thing that happened to the window, written now. A line that cannot be written is let go.
pub fn note(words: &str) {
    #[cfg(feature = "gui")]
    crate::diag_live::events::record(crate::diag_live::events::Kind::Window, words);
    let path = WRITES_TO.get().cloned().unwrap_or_else(path);
    let _ = add(&path, &line_of(unix_now(), words));
}

/// What the hook says of a panic, from the facts of it: the place (the last parts of the source file's path, the line and the column), which
/// thread it was in (the main one or another, never its name), and the first words, which may quote what the program was working on and so go
/// through `clean`.
pub(crate) fn panic_line(at: Option<(&str, u32, u32)>, main: bool, said: Option<&str>) -> String {
    let place = at.map_or_else(|| "no place".to_string(), |(file, line, column)| format!("{}:{line}:{column}", place_of(file, 3)));
    let on = if main { "the main thread" } else { "a thread" };
    format!("panic in {on} at {place}: {}", clean(said.unwrap_or("no words"), 200))
}

fn panic_words(info: &std::panic::PanicHookInfo<'_>) -> String {
    let said = info.payload().downcast_ref::<&str>().map(|words| (*words).to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned());
    let at = info.location().map(|at| (at.file(), at.line(), at.column()));
    panic_line(at, std::thread::current().name() == Some("main"), said.as_deref())
}

/// The window begins: the log says so (and that the run before it never said that it ended, where that is so), and a panic of any thread is
/// written before the program's own report of it goes on to say what it said before.
pub fn start() {
    let path = WRITES_TO.get_or_init(path).clone();
    if tail_text(&path, MOST).is_some_and(|log| last_run_never_ended(&log)) {
        note("the run before this one did not say that it ended: it was killed, lost its power or crashed");
    }
    note(&start_words(env!("CARGO_PKG_VERSION"), crate::BUILD, system_version().as_deref(), std::process::id()));
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // A panic that a caller catches and looks for (`catch_quietly`) is no crash: the window says nothing of it, here or in a file.
        if EXPECTED.get() {
            return;
        }
        let words = panic_words(info);
        note(&words);
        // Windows: one file for the crash, beside the log (`crash_file`).
        crate::crash_file::keep(&words);
        before(info);
    }));
}

/// The window ends as it should.
pub fn ended() {
    note(END);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    const NOW: i64 = 1_793_841_012;

    fn log_in(scratch: &Scratch) -> PathBuf {
        scratch.create().join(FILE)
    }

    fn lines_of(path: &Path) -> Vec<String> {
        std::fs::read_to_string(path).unwrap().lines().map(str::to_string).collect()
    }

    #[test]
    fn a_line_is_a_time_in_utc_two_spaces_and_the_words() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00Z");
        assert_eq!(stamp(NOW), "2026-11-05 01:10:12Z");
        assert_eq!(line_of(NOW, "ended as it should"), "2026-11-05 01:10:12Z  ended as it should\n");
        // A time before 1970 (a clock that is wrong) is a date and not a panic.
        assert!(stamp(-1).starts_with("1969-12-31 23:59:59"));
    }

    #[test]
    fn the_words_of_a_panic_lose_what_it_quoted_and_each_word_that_is_a_path_an_address_a_setting_or_a_token() {
        let said: [(&str, &[&str]); 6] = [
            ("called `Result::unwrap()` on an `Err` value: Os { code: 2, kind: NotFound, message: \"No such file or directory\" }", &["No such file", "code", "kind"]),
            ("byte index 5 is not a char boundary; it is inside '\u{e9}' (bytes 4..6) of `my secret prompt`", &["secret", "prompt", "\u{e9}"]),
            ("cannot open /Users/anna/Documents/taxes 2026.pdf for reading", &["/Users", "anna", "Documents"]),
            ("the key sk-live-0123456789abcdefghijkl was refused for anna@example.com with token=abc", &["sk-live", "anna@", "token=abc"]),
            ("the value of $HOME and ~/notes and C:\\Users\\anna\\x are gone", &["$HOME", "~/notes", "anna"]),
            ("a list [\"one secret\", \"two secret\"] of them", &["secret"]),
        ];
        for (words, gone) in said {
            let told = clean(words, 480);
            for word in gone {
                assert!(!told.contains(word), "`{word}` is told in {told:?}");
            }
            assert!(!told.is_empty() && !told.contains('\n'), "{told:?}");
        }
        // What is the program's own stays, so the line can be read.
        assert_eq!(clean("index out of bounds: the len is 3 but the index is 5", 480), "index out of bounds: the len is 3 but the index is 5");
        assert_eq!(clean("cannot read Terminal while it is already being updated", 480), "cannot read Terminal while it is already being updated");
        assert_eq!(clean("the window's pane is gone", 480), "the window's pane is gone", "an apostrophe is not a quotation");
        // A quotation that never ends takes the rest of its line, and a line after the first is not told at all.
        assert_eq!(clean("it said \"never closed and goes on", 480), "it said \u{2026}");
        assert_eq!(clean("first line\nsecond line with a secret", 480), "first line");
    }

    #[test]
    fn a_hostile_line_is_cut_at_a_whole_letter_and_never_holds_a_control_character_or_a_second_line() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        // The family stands across the place where the line is cut: all of it goes, never a part of it.
        let across = format!("{}ww{family} tail", "wwww ".repeat(94));
        assert!(across.find(family).unwrap() < WORDS_MOST && across.find(family).unwrap() + family.len() > WORDS_MOST, "the family does stand across the bound");
        let line = line_of(NOW, &across);
        assert!(line.len() <= WORDS_MOST + 40, "{} bytes", line.len());
        assert!(line.ends_with("ww\u{2026}\n") && !line.contains('\u{200d}') && !line.contains('\u{1f468}'), "{line:?}");
        // Five thousand letters of emoji and accents, with a line end and a control character in them: one line, valid, bound.
        let hostile = "\u{e9}\u{1f600}\u{200d}\u{1f525}\r\t\u{7} x".repeat(1_000);
        let line = line_of(NOW, &hostile);
        assert!(line.len() <= WORDS_MOST + 40 && line.matches('\n').count() == 1 && line.ends_with('\n'), "{} bytes", line.len());
        assert!(!line.chars().any(|ch| ch.is_control() && ch != '\n'), "{line:?}");
        let five_thousand: String = "\u{1f600} ".repeat(2_500);
        let line = line_of(NOW, &five_thousand);
        assert!(line.len() <= WORDS_MOST + 40, "{} bytes", line.len());
        assert_eq!(std::str::from_utf8(line.as_bytes()).unwrap(), line);
        assert_eq!(line_of(NOW, ""), "2026-11-05 01:10:12Z  \n", "no words is a line of the time, not a panic");
    }

    #[test]
    fn the_line_of_a_panic_keeps_its_place_and_loses_what_the_program_was_working_on() {
        let said = "called `Option::unwrap()` on a `None` value for /Users/anna/secret.txt of anna@example.com";
        let words = panic_line(Some(("/Users/anna/.cargo/registry/src/index-1/gpui-0.3.9/src/window.rs", 10, 5)), false, Some(said));
        // The line of the file is the words as they are made: the place has slashes, and is not told as a path.
        let line = line_of(NOW, &words);
        assert!(line.contains("panic in a thread at gpui-0.3.9/src/window.rs:10:5: called"), "{line}");
        for gone in ["anna", "secret", "Users", "None"] {
            assert!(!line.contains(gone), "`{gone}` is in {line:?}");
        }
        assert!(panic_line(None, true, None).starts_with("panic in the main thread at no place: no words"));
        assert!(panic_line(Some(("src/a.rs", 1, 2)), true, Some("boom")).ends_with("at src/a.rs:1:2: boom"));
    }

    #[test]
    fn the_place_of_a_panic_is_the_last_parts_of_the_source_path_and_no_folder_of_a_person() {
        assert_eq!(place_of("src/workspace/limit_resume.rs", 3), "src/workspace/limit_resume.rs");
        assert_eq!(place_of("/Users/anna/.cargo/registry/src/index.crates.io-1949/gpui-0.3.9/src/window.rs", 3), "gpui-0.3.9/src/window.rs");
        assert_eq!(place_of("main.rs", 3), "main.rs");
        assert_eq!(place_of("", 3), "");
        assert_eq!(place_of("C:\\build\\anna\\src\\app.rs", 2), "src/app.rs");
    }

    #[test]
    fn the_file_never_goes_past_256_kb_and_the_older_half_is_what_goes_from_the_start_of_a_line() {
        let scratch = Scratch::new("window-log-bound");
        let path = log_in(&scratch);
        let mut longest = 0;
        for n in 0..6_000 {
            let line = line_of(NOW + n, &format!("line {n:05} {}", "x".repeat(60)));
            add(&path, &line).unwrap();
            longest = longest.max(std::fs::metadata(&path).unwrap().len());
            assert!(std::fs::metadata(&path).unwrap().len() <= MOST as u64, "after line {n}");
        }
        assert!(longest > MOST as u64 / 2, "it was let to fill before it was cut: {longest}");
        let lines = lines_of(&path);
        assert!(lines.last().unwrap().contains("line 05999"), "the newest line is the last");
        assert!(!lines.iter().any(|line| line.contains("line 00000")), "the oldest is gone");
        // Every line that is left is a whole line, and they follow one another with no gap.
        let numbers: Vec<usize> = lines.iter().map(|line| line.split("line ").nth(1).unwrap()[..5].parse().unwrap()).collect();
        assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1), "no line is missing between the first that is left and the last");
        assert!(numbers.len() > 1_000, "about half of what it holds is kept: {}", numbers.len());
    }

    #[test]
    fn a_file_that_is_already_bigger_than_the_bound_is_cut_to_half_of_it_without_being_read_whole() {
        let scratch = Scratch::new("window-log-huge");
        let path = log_in(&scratch);
        // 3 MB of lines that someone else wrote.
        let big: String = (0..30_000).map(|n| format!("old line {n:06} {}\n", "y".repeat(80))).collect();
        std::fs::write(&path, &big).unwrap();
        add(&path, &line_of(NOW, "the new one")).unwrap();
        let after = std::fs::metadata(&path).unwrap().len();
        assert!(after <= MOST as u64, "{after}");
        let lines = lines_of(&path);
        assert!(lines.first().unwrap().starts_with("old line "), "from the start of a line: {:?}", lines.first());
        assert!(lines.last().unwrap().ends_with("the new one"), "{:?}", lines.last());
    }

    #[cfg(unix)]
    #[test]
    fn a_log_that_a_person_keeps_as_a_link_stays_a_link_when_it_is_cut() {
        let scratch = Scratch::new("window-log-link");
        let folder = scratch.create().to_path_buf();
        let target = folder.join("kept-elsewhere.log");
        let path = folder.join(FILE);
        crate::os_fs::symlink(&target, &path).unwrap();
        for n in 0..5_000 {
            add(&path, &line_of(NOW + n, &format!("line {n:05} {}", "x".repeat(80)))).unwrap();
        }
        assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink(), "the link is still a link");
        assert_eq!(std::fs::read_link(&path).unwrap(), target);
        let kept = std::fs::metadata(&target).unwrap().len();
        assert!(kept > 0 && kept <= MOST as u64, "what the link leads to holds the log, and within the bound: {kept}");
        assert!(std::fs::read_to_string(&target).unwrap().contains("line 04999"));
    }

    #[test]
    fn a_log_that_cannot_be_written_is_an_error_to_let_go_and_never_a_panic() {
        let scratch = Scratch::new("window-log-refused");
        let folder = scratch.create().to_path_buf();
        // A folder where the file should be, and a folder that is a file.
        std::fs::create_dir(folder.join(FILE)).unwrap();
        assert!(add(&folder.join(FILE), "a line\n").is_err());
        std::fs::write(folder.join("a-file"), "x").unwrap();
        assert!(add(&folder.join("a-file").join(FILE), "a line\n").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_made_for_the_person_alone() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt as _;
        let scratch = Scratch::new("window-log-mode");
        let path = log_in(&scratch);
        add(&path, &line_of(NOW, "x")).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }

    /// A process number that no program has: past the limits of macOS, Linux and Windows, and the largest that a `Pid` holds.
    const GONE: u32 = i32::MAX as u32;

    #[test]
    fn a_start_whose_process_is_still_there_is_a_second_window_and_not_a_run_that_never_ended() {
        // A second window is opened on the folder of the first, which runs: the last word of the log is a start, and the process that wrote it is there (this one).
        let alive = line_of(NOW, &start_words("0.1.0", "abc123", Some("15.1"), std::process::id()));
        assert!(alive.trim_end().ends_with(&format!(", pid {}", std::process::id())), "the start says the number of its process: {alive}");
        assert!(!last_run_never_ended(&alive), "the process that wrote the start is there: nothing was lost");
        // The same start, from a process that is gone, and a run that said nothing of ending: that is the run that was lost.
        let gone = line_of(NOW, &start_words("0.1.0", "abc123", Some("15.1"), GONE));
        assert!(last_run_never_ended(&gone), "its process is gone and it never said that it ended");
        // A start from before the number was written has none to ask after.
        assert!(last_run_never_ended("2026-11-05 01:10:12Z  started: cursio 0.1.0, build abc123, macOS 15.1, aarch64\n"));
    }

    #[test]
    fn a_run_that_never_said_that_it_ended_is_told_at_the_next_start_and_one_that_did_is_not() {
        let started = line_of(NOW, &start_words("0.1.0", "abc123", Some("15.1"), GONE));
        let ended = line_of(NOW + 60, END);
        let panicked = line_of(NOW + 30, "panic in a thread at src/x.rs:1:1: boom");
        assert!(last_run_never_ended(&started));
        assert!(last_run_never_ended(&format!("{started}{panicked}")), "a panic of a thread is not the end of the window");
        assert!(!last_run_never_ended(&format!("{started}{ended}")));
        assert!(last_run_never_ended(&format!("{started}{ended}{started}")), "the run after an end is the one that did not end");
        assert!(!last_run_never_ended(""), "no log is no run before");
        assert!(!last_run_never_ended("something nobody wrote\n"));
    }

    #[test]
    fn the_first_line_says_the_version_the_build_and_the_system_and_nothing_of_the_person() {
        let said = start_words("0.1.0-alpha.2", "4499a1b9", Some("15.1"), 4242);
        assert!(said.starts_with("started: cursio 0.1.0-alpha.2, build 4499a1b9, macOS 15.1, "), "{said}");
        assert!(said.ends_with(", pid 4242"), "the number of the process is the last of the words: {said}");
        assert!(start_words("1", "2", None, 3).contains(std::env::consts::OS));
        // A build that a person set is cut, so that the line still says it, and not dropped as a token.
        let long = line_of(NOW, &start_words("0.1.0", &"b".repeat(60), None, 3));
        assert!(long.contains(&format!("build {},", "b".repeat(18))), "{long}");
        // The build that `build.rs` makes (nine letters, a plus and seven more) is whole.
        assert!(line_of(NOW, &start_words("0.1.0", "9883b9b2f+1a2b3c4", None, 3)).contains("build 9883b9b2f+1a2b3c4,"));
        #[cfg(target_os = "macos")]
        {
            let version = system_version().expect("macOS says its version");
            assert!(version.split('.').count() >= 2 && version.chars().all(|ch| ch.is_ascii_digit() || ch == '.'), "{version}");
        }
    }
}

#[cfg(test)]
mod within_tests;

#[cfg(test)]
mod tail_tests;
