//! The crash file of a Windows run (`build183`, t7): ONE file for a crash, in the logs folder beside `window.log` (`config::logs_dir`, which is
//! `%LOCALAPPDATA%\cursio\logs` there), with the version, the build, the system, the time and the first words of the panic, and no path of the
//! person's.
//!
//! The panic is the line that `window_log` writes for it (`panic_line`): its place is the last three parts of the source file's path, and its
//! words went through `clean`, which leaves out what stands between quotes, backticks or brackets and each word that is a path, an address, a
//! setting or a long token. The first panic of a run writes the file and no later one does (the log has a line for each of those), so that a
//! crash that panics again on its way down is still one file. Only Windows writes it; the writing is plain and is read by a test on any system.
//! Nothing here panics: it runs in the hook of a thread that is already panicking, where a second panic ends the process.

use crate::{atomic_file, window_log};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether this run has written its crash file.
static KEPT: AtomicBool = AtomicBool::new(false);

/// The most bytes of the panic's words in the file: what `window_log` keeps of a panic, and no more.
const WORDS_MOST: usize = 480;

/// What the file says: that it is a crash, the version, the build and the system, the time, and the panic as a line, one to a line.
pub(crate) fn text(version: &str, build: &str, unix: i64, panic_words: &str) -> String {
    format!(
        "Cursio crashed.\nversion: {version}\nbuild: {build}\nsystem: {} {}\nwhen: {}\n{}\n\nThis file holds the version and the first words of the panic, with every path, quotation and long word left out. Send it with a word of what you were doing.\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        window_log::stamp(unix),
        window_log::tidy(panic_words, WORDS_MOST),
    )
}

/// The name of the file for a crash at this time: `crash-2026-11-05-011012-4242.txt`. The number of the process keeps two runs that crash in the
/// same second apart.
pub(crate) fn file_name(unix: i64, process: u32) -> String {
    let stamp = window_log::stamp(unix);
    let (date, time) = stamp.split_once(' ').unwrap_or(("", &stamp));
    let time: String = time.chars().filter(char::is_ascii_digit).collect();
    format!("crash-{date}-{time}-{process}.txt")
}

/// How many crash files stay in the logs folder, the newest. A crash file is 4 KB at most and a person who sends one sends the last, so the folder is no place to keep them all: a
/// program that crashes every time that it starts (from the login item, at every sign-in) would fill it for as long as it is left.
const FILES_MOST: usize = 20;

/// Whether `name` is one that `file_name` makes: `crash-` and the date, the time and the number of a process, each of its own width of digits, and `.txt`.
fn is_crash_name(name: &str) -> bool {
    let Some(stamp) = name.strip_prefix("crash-").and_then(|rest| rest.strip_suffix(".txt")) else { return false };
    let widths = [4, 2, 2, 6];
    let mut parts = stamp.splitn(5, '-');
    let digits = |part: Option<&str>, width: Option<usize>| part.is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) && width.is_none_or(|width| part.len() == width));
    widths.iter().all(|&width| digits(parts.next(), Some(width))) && digits(parts.next(), None)
}

/// Takes away the crash files of `dir` beyond the newest `FILES_MOST`, but never `keep`, the file of the crash that is being written. Only a name that `is_crash_name` says is looked at, and
/// it must be a file (a folder with that name stays, like everything else that is no crash file of this program). The time is in the name, so the names sort as the crashes do. A file that
/// cannot be taken away stays, and nothing here fails or panics: it runs in the hook of a thread that is already panicking. What comes back is how many went.
fn cut_old(dir: &Path, keep: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut found: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            (is_crash_name(&name) && entry.file_type().is_ok_and(|kind| kind.is_file())).then(|| (name, entry.path()))
        })
        .collect();
    found.sort();
    let beyond = found.len().saturating_sub(FILES_MOST);
    found.into_iter().take(beyond).filter(|(_, path)| path != keep && std::fs::remove_file(path).is_ok()).count()
}

/// Writes the file of one crash into `dir`, which is made if it is not there, whole or not at all (`atomic_file::write`), and says where. The older files beyond the newest
/// `FILES_MOST` are taken away once this one is on the disk.
pub(crate) fn write_in(dir: &Path, unix: i64, process: u32, version: &str, build: &str, panic_words: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(file_name(unix, process));
    atomic_file::write(&path, text(version, build, unix, panic_words).as_bytes(), atomic_file::PRIVATE)?;
    cut_old(dir, &path);
    Ok(path)
}

/// The first call with this `kept` writes the file and says where; each later one writes nothing. A file that could not be written is let go
/// (and the next panic does not try again: one try for a crash).
pub(crate) fn keep_once(kept: &AtomicBool, dir: &Path, panic_words: &str, unix: i64, process: u32, version: &str, build: &str) -> Option<PathBuf> {
    if kept.swap(true, Ordering::SeqCst) {
        return None;
    }
    write_in(dir, unix, process, version, build, panic_words).ok()
}

/// The hook's call, with the words that it wrote to the log for the panic: on Windows, the first panic of the run writes the crash file.
pub fn keep(panic_words: &str) {
    if !cfg!(windows) {
        return;
    }
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    let build = crate::graphemes::head(crate::build_stamp::build(), 18);
    keep_once(&KEPT, &crate::config::logs_dir(), panic_words, unix, std::process::id(), env!("CARGO_PKG_VERSION"), build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::home::ThrowawayHome;

    /// 2026-11-05 01:10:12Z, the time that the tests of `window_log` use.
    const NOW: i64 = 1_793_841_012;

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_crash_writes_one_file_in_logs_with_the_version_and_the_panic_and_no_path_of_the_person() {
        let home = ThrowawayHome::new("crash-file-home");
        // The data folder of a person whose profile is the throw-away home: `cursio` in `%LOCALAPPDATA%`, and the logs below it.
        let data = home.path().join("AppData").join("Local").join("cursio");
        let logs = crate::config::logs_dir_in(&data, true);
        assert_eq!(logs, data.join("logs"));
        // A panic in a library, whose words quote a file of the person's, and whose source is in the folder of the registry under the account.
        let source = r"C:\Users\anna\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\gpui-0.3.9\src\window.rs";
        let said = format!("cannot open {}\\notes\\plan.txt for reading: access denied", home.path().display());
        let words = window_log::panic_line(Some((source, 41, 9)), true, Some(&said));
        let kept = AtomicBool::new(false);
        let file = keep_once(&kept, &logs, &words, NOW, 4242, "0.1.0-alpha.2", "abc1234+def5678").expect("the first panic writes the file");
        assert_eq!(names(&logs), ["crash-2026-11-05-011012-4242.txt"], "the folder was made, and holds the one file");
        assert_eq!(file, logs.join("crash-2026-11-05-011012-4242.txt"));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("Cursio crashed.\nversion: 0.1.0-alpha.2\nbuild: abc1234+def5678\nsystem: "), "{text}");
        assert!(text.contains("\nwhen: 2026-11-05 01:10:12Z\npanic in the main thread at gpui-0.3.9/src/window.rs:41:9: "), "{text}");
        // What the program said of its own stays, so that the file can be read.
        assert!(text.contains("cannot open") && text.contains("for reading: access denied"), "{text}");
        // And nothing of the person's: not the throw-away home, not the account, not the folders of the registry, not the file it named.
        for private in [&*home.path().to_string_lossy(), "anna", "Users", "registry", ".cargo", "notes", "plan.txt"] {
            assert!(!text.contains(private), "`{private}` is in\n{text}");
        }
        // The panics that follow in the same run write nothing: a crash is ONE file.
        assert_eq!(keep_once(&kept, &logs, &words, NOW + 1, 4242, "0.1.0-alpha.2", "abc1234"), None);
        assert_eq!(keep_once(&kept, &logs, &words, NOW + 2, 4243, "0.1.0-alpha.2", "abc1234"), None);
        assert_eq!(names(&logs), ["crash-2026-11-05-011012-4242.txt"]);
    }

    #[test]
    fn the_name_of_the_file_is_the_time_and_the_process_and_the_words_are_one_line() {
        assert_eq!(file_name(NOW, 7), "crash-2026-11-05-011012-7.txt");
        assert_eq!(file_name(0, 1), "crash-1970-01-01-000000-1.txt");
        // A panic's words of more than one line, or with a control character in them, are one line in the file.
        let text = text("1.2.3", "abc", NOW, "panic in a thread at a/b/c.rs:1:2: first\nsecond\u{7} line");
        assert!(text.contains("\npanic in a thread at a/b/c.rs:1:2: first\n"), "{text}");
        assert!(!text.contains("second"), "{text}");
    }

    #[test]
    fn the_folder_keeps_the_newest_crash_files_and_takes_the_older_ones_away_and_nothing_that_is_no_crash_file() {
        let home = ThrowawayHome::new("crash-file-cut");
        let logs = home.path().join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        // What is not a crash file of this program stays, however old it looks: the log, a note, names of another shape, and a folder that has the name of one.
        let others = ["window.log", "crash-notes.txt", "crash-2026-11-05-011012.txt", "crash-2026-11-05-011012-7.txt.bak", "crash-26-11-05-011012-7.txt", "crash-2020-01-01-000000-x.txt"];
        for other in others {
            std::fs::write(logs.join(other), "x").unwrap();
        }
        std::fs::create_dir(logs.join("crash-2020-01-01-000000-1.txt")).unwrap();
        // A program that crashes every time it starts: forty crashes, a second apart.
        for second in 0..40_i64 {
            write_in(&logs, NOW + second, 100 + second as u32, "0.1.0-alpha.2", "abc1234", "panic in the main thread at a/b.rs:1:2: words").unwrap();
        }
        let crashes: Vec<String> = names(&logs).into_iter().filter(|name| is_crash_name(name) && logs.join(name).is_file()).collect();
        let newest: Vec<String> = (40 - FILES_MOST as i64..40).map(|second| file_name(NOW + second, 100 + second as u32)).collect();
        assert_eq!(crashes, newest, "the newest {FILES_MOST} stay and the {} before them are gone", 40 - FILES_MOST);
        for other in others {
            assert!(logs.join(other).is_file(), "{other} is no crash file of this program and was taken away");
        }
        assert!(logs.join("crash-2020-01-01-000000-1.txt").is_dir(), "a folder is not taken away");
        // The file of the crash that is being written stays whatever its time says: a clock that was put back gives it a name that sorts before all the others.
        let early = write_in(&logs, NOW - 400 * 86_400, 5, "0.1.0-alpha.2", "abc1234", "panic in the main thread at a/b.rs:1:2: words").unwrap();
        assert!(early.is_file(), "the file that was just written is the one that a person is sent to");
    }

    #[test]
    fn the_names_that_file_name_makes_are_the_ones_that_are_crash_files() {
        for (unix, process) in [(NOW, 7), (0, 1), (NOW, 4_000_000_000), (253_402_300_799, 0)] {
            assert!(is_crash_name(&file_name(unix, process)), "{}", file_name(unix, process));
        }
        for name in ["", "crash-.txt", "crash-2026-11-05-011012-7.txt ", "Crash-2026-11-05-011012-7.txt", "crash-2026-11-05-011012-7-8.txt", "crash-2026-11-5-011012-7.txt", "crash-2026-11-05-0110-7.txt"] {
            assert!(!is_crash_name(name), "{name:?}");
        }
    }

    #[test]
    fn the_logs_are_in_a_folder_of_their_own_on_windows_and_in_the_data_folder_where_they_always_were() {
        let data = Path::new("data");
        assert_eq!(crate::config::logs_dir_in(data, true), data.join("logs"));
        assert_eq!(crate::config::logs_dir_in(data, false), data, "a Mac and Linux keep them beside state.json");
        assert_eq!(crate::config::logs_dir(), crate::config::logs_dir_in(&crate::config::data_dir(), cfg!(windows)));
        assert_eq!(crate::config::log_path(), crate::config::logs_dir().join("server.log"));
        assert_eq!(window_log::path(), crate::config::logs_dir().join(window_log::FILE));
    }

    /// The hook's own call writes in the real folder of the logs, which here is a folder of the test's own (`data_dir` of a test is one), and
    /// only on Windows: the first panic writes the file, and the log's first line makes the folder.
    #[cfg(windows)]
    #[test]
    fn on_windows_the_first_line_of_the_log_makes_the_logs_folder_and_the_crash_file_goes_beside_it() {
        let home = ThrowawayHome::new("crash-file-logs");
        let logs = home.path().join("AppData").join("Local").join("cursio").join("logs");
        assert!(!logs.exists());
        window_log::add(&logs.join(window_log::FILE), &window_log::line_of(NOW, "started: cursio 0.1.0-alpha.2")).expect("the folder is made by the first line");
        write_in(&logs, NOW, 99, "0.1.0-alpha.2", "abc1234", "panic in the main thread at a/b.rs:1:2: words").unwrap();
        assert_eq!(names(&logs), ["crash-2026-11-05-011012-99.txt", "window.log"]);
    }
}
