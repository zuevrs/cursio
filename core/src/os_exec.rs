//! Finding a program, and starting one the way Cursio starts its own helpers.
//!
//! What the machine decides and the code must not: where a program of a given name is (a PATH is cut at `:` on a Unix and at `;` on
//! Windows, a program is its name or its name with one of the endings that machine runs, and a file can be run by its exec bit or by its
//! ending), and how a helper that Cursio starts for itself (git, the GitHub CLI, a login shell asked for its PATH, an adapter's installer)
//! is started: with no console window on Windows (`command`, `quiet`). Ending a helper, a group or a session of its own is `os_process`'s.
//! On a Mac and on Linux every answer is what the callers did where they stood; on Windows it is the same question asked of the machine that is there.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// ---- where a program is

/// The program that shows a text file on a Windows machine and runs nothing: Notepad, which every Windows has and which needs no file type set up
/// for `config.toml` (the Mac asks `open -t` for the same thing, and a Linux has `xdg-open`; `config::open_settings` picks).
pub fn text_editor() -> PathBuf {
    #[cfg(all(any(test, test_support), windows))]
    {
        if let Some(stand_in) = TEXT_EDITOR.with(|held| held.borrow().clone()) {
            return stand_in;
        }
    }
    PathBuf::from("notepad.exe")
}

#[cfg(all(any(test, test_support), windows))]
thread_local! {
    /// The program that stands in for Notepad on this thread while a test runs `with_text_editor`.
    static TEXT_EDITOR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Runs `run` with `stand_in` where `text_editor` would give Notepad, on this thread: a test that opens a file as text for real starts a program that writes down what it was given, and never
/// Notepad (which keeps one window for every file it is handed, on a person's PC).
#[cfg(all(any(test, test_support), windows, feature = "gui"))]
pub fn with_text_editor<R>(stand_in: PathBuf, run: impl FnOnce() -> R) -> R {
    TEXT_EDITOR.with(|held| *held.borrow_mut() = Some(stand_in));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    TEXT_EDITOR.with(|held| *held.borrow_mut() = None);
    match result {
        Ok(result) => result,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// Whether Windows would RUN the file when it is opened as a double click does (`build228` t7): what a clone brings is not run by being shown, so the doors that open
/// a file (`files::open`) hand such a file to the text editor and never to Windows' own way. The kind is the last ending of the name; Windows takes no account of the
/// case of it, nor of the dots and spaces that a name ends in (`setup.exe.` is `setup.exe`), and a link is judged by what it leads to as well.
pub fn runs_when_opened_on_windows(path: &Path) -> bool {
    let runs = |path: &Path| {
        // The name is what follows the last separator of either kind, as Windows reads it, so that a path spelled for Windows is told the same on a system whose paths have one kind; the
        // letter and colon of a disk in front of it are no part of it (`C:` alone has none).
        let spelled = path.to_string_lossy();
        let name = spelled.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or_default();
        let name = match name.as_bytes() {
            [letter, b':', ..] if letter.is_ascii_alphabetic() => &name[2..],
            _ => name,
        };
        // A name that Windows reads as another (`setup.exe.`, `setup.exe `), and a stream of a file (`a.txt:evil.exe`, `setup.exe::$DATA`) is not told by its ending.
        let name = name.trim_end_matches(['.', ' ']);
        // The ending is the text after the last dot, all of the name for a file that is called nothing else (`.cmd`, which Windows runs as it runs `a.cmd`): `Path::extension` says none for it.
        name.contains(':') || name.rsplit_once('.').is_some_and(|(_, kind)| RUNS_WHEN_OPENED_ON_WINDOWS.iter().any(|known| kind.eq_ignore_ascii_case(known)))
    };
    if runs(path) {
        return true;
    }
    // What a link leads to is asked of the disk on a thread of its own and waited for a blink, as the window's thread asks this at each frame of a menu: a path on a mount that does not answer is no link that is known to lead
    // anywhere harmless, so it is taken to run (a file that is shown as text and not run, where it is opened), and the window is not held.
    let asked = path.to_path_buf();
    match crate::os_fs::asked_in_time("opens", path, move || crate::os_fs::canonical(&asked).ok()) {
        Some(real) => real.is_some_and(|real| runs(&real)),
        None => true,
    }
}

/// The kinds of file that Windows RUNS when it opens them as a double click does: programs and installers, scripts (the shells', the script host's, the
/// interpreters that a developer's computer has), shortcuts and links (a `.lnk` and a `.url` start what they name), packages, what the system applies
/// (a registry file, a theme, a control panel item), and a Java archive. A file that came with a clone has no mark of where it came from, so nothing asks first.
const RUNS_WHEN_OPENED_ON_WINDOWS: [&str; 49] = [
    "exe", "com", "scr", "pif", "msi", "msp", "mst", "cpl", "msc", "mmc", "inf", "reg", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lnk", "url", "appref-ms",
    "application", "gadget", "website", "xbap", "settingcontent-ms", "search-ms", "library-ms", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "diagcab", "theme", "themepack",
    "jar", "py", "pyw", "pyz", "rb", "pl", "sh", "bash",
];

/// The folders of a PATH-like value, as the system cuts it: at `:` on a Unix and at `;` on Windows (where a folder may be quoted). The one
/// place that cuts a PATH; `agents::path_dirs` keeps from it the folders named from the root, which is the only list a lookup may use.
pub fn split_search_path(var: &OsStr) -> Vec<PathBuf> {
    std::env::split_paths(var).collect()
}

/// The letter that stands between two folders of a PATH that is kept as text: a colon on a Unix, a semicolon on Windows, where the name of
/// a drive (`C:`) has a colon of its own and a PATH cut at colons would lose the drive of every folder in it.
pub fn path_separator() -> char {
    if cfg!(windows) { ';' } else { ':' }
}

/// Whether a name has a place in it, so that it is a way and not a name to look for: a slash on a Unix; a slash, a backslash or a colon
/// (`C:claude`) on Windows.
pub fn has_separator(name: &str) -> bool {
    has_separator_in(name, if cfg!(windows) { &['/', '\\', ':'] } else { &['/'] })
}

fn has_separator_in(name: &str, separators: &[char]) -> bool {
    name.contains(separators)
}

/// The file names that a program called `base` may have, in the order they are tried: on a Unix just `base`; on Windows `base` as it is
/// where it already ends in one of the extensions of `PATHEXT` (`claude.exe`), else `base` with each of them (`claude.exe`, `claude.cmd`),
/// because a file with no ending is not a program there.
pub fn program_names(base: &str) -> Vec<String> {
    #[cfg(windows)]
    {
        names_with(base, &crate::os_fs::program_extensions(std::env::var("PATHEXT").ok().as_deref()))
    }
    #[cfg(not(windows))]
    {
        vec![base.to_string()]
    }
}

/// `program_names` for a given list of extensions (each lower case with its dot).
#[cfg(any(windows, any(test, test_support)))]
fn names_with(base: &str, extensions: &[String]) -> Vec<String> {
    if extensions.is_empty() || crate::os_fs::has_program_extension(Path::new(base), extensions) {
        return vec![base.to_string()];
    }
    extensions.iter().map(|extension| format!("{base}{extension}")).collect()
}

/// The program called `name` that this one folder has, as the path to it, or none: the first of its possible file names that can be run.
pub fn program_in(dir: &Path, name: &str) -> Option<PathBuf> {
    program_names(name).into_iter().map(|file| dir.join(file)).find(|path| crate::os_fs::is_executable(path))
}

/// Where a program is, in the first of the folders that has it. A folder that is not named from the root is no place (`agents::path_dirs`
/// says why): what a caller hands in is held to it too, so that the rule does not depend on every caller having kept it. A name with a
/// place in it (`has_separator`), and an empty one, is nobody's to look for.
pub fn find_in(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() || has_separator(name) {
        return None;
    }
    dirs.iter().filter(|dir| dir.is_absolute()).find_map(|dir| program_in(dir, name))
}

/// Every copy of the program called `name` that the folders have, in the order of the folders (the first is what `find_in` says): the Agents page names each one's folder, as
/// a person who installed an agent twice has it twice. A copy is a file, so a folder that the list names twice, and two folders whose programs are links to ONE file, are
/// one copy, told by the folder that comes first. The same rules as `find_in` for what is no place and what is no name.
pub fn find_all_in(name: &str, dirs: &[PathBuf]) -> Vec<PathBuf> {
    if name.is_empty() || has_separator(name) {
        return Vec::new();
    }
    let (mut files, mut found) = (Vec::new(), Vec::new());
    for program in dirs.iter().filter(|dir| dir.is_absolute()).filter_map(|dir| program_in(dir, name)) {
        let file = std::fs::canonicalize(&program).unwrap_or_else(|_| program.clone());
        if !files.contains(&file) {
            files.push(file);
            found.push(program);
        }
    }
    found
}

/// Where a program is, in the folders of a PATH-like value (`split_search_path`, and the ones named from the root only).
pub fn find_program(name: &str, path_var: &OsStr) -> Option<PathBuf> {
    find_in(name, &split_search_path(path_var))
}

// ---- the folders of a PATH, asked together

/// How long the thread that draws the window waits, in all, for the folders of a PATH (or the folders of a few projects) to answer what is asked of each of them (`asked_of_dirs`): a folder on a
/// network share that is gone holds whoever asks it for the system's own time-out, which is half a minute and more. A folder that is well answers in microseconds, so this is a ceiling that a machine
/// whose folders are well never meets. A test is given longer: a thread that is late on a loaded machine is no folder that does not answer (`stuck_disk::patience` is the same).
pub fn dirs_within() -> Duration {
    if cfg!(any(test, test_support)) { Duration::from_secs(5) } else { Duration::from_millis(250) }
}

/// The folders that a question is out for, and when each of those questions began. A question that is out for a folder for longer than its wait is not asked again while it is out: a share that is
/// gone would hold one more thread for every question that is asked of it, for as long as it is gone, and the window asks about once a second.
fn questions_out() -> std::sync::MutexGuard<'static, std::collections::HashMap<PathBuf, Vec<Instant>>> {
    static OUT: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<PathBuf, Vec<Instant>>>> = std::sync::OnceLock::new();
    OUT.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A question that is out for a folder. It is let go when it is dropped: when the system call that it waits in returns, or the thread that asks ends in some other way.
struct Out {
    dir: PathBuf,
    begun: Instant,
}

impl Out {
    /// Begins a question for `dir`, unless an earlier one has been out for longer than `overdue` and has not come back: that one is still held by the folder, and a second would be held too.
    fn begin(dir: &Path, overdue: Duration) -> Option<Out> {
        let begun = Instant::now();
        let mut out = questions_out();
        let earlier = out.entry(dir.to_path_buf()).or_default();
        if earlier.iter().any(|at| begun.saturating_duration_since(*at) > overdue) {
            return None;
        }
        earlier.push(begun);
        Some(Out { dir: dir.to_path_buf(), begun })
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        let mut out = questions_out();
        let emptied = out.get_mut(&self.dir).is_some_and(|begun| {
            if let Some(at) = begun.iter().position(|at| *at == self.begun) {
                begun.swap_remove(at);
            }
            begun.is_empty()
        });
        if emptied {
            out.remove(&self.dir);
        }
    }
}

/// What `ask` says of each folder of `dirs`, asked of all of them at once, each on a thread of its own, and waited for until `within` is up, in all. One entry for each folder, in the order of `dirs`,
/// and none for a folder that had not answered by then: it counts as having nothing for this answer, its thread ends when the system call that it waits in returns, and nothing is kept of it (the next
/// question asks it again; one that is still out after `within` is not asked a second time, `Out`). A folder that the list names twice has the answer of the first. The folders that a window looks for
/// programs in are asked so: a share that is gone must hold the window for one wait, and not for the time-out of every `stat` that it would make there.
pub fn asked_of_dirs<T: Clone + Send + 'static>(dirs: &[PathBuf], within: Duration, ask: impl Fn(&Path) -> T + Send + Sync + 'static) -> Vec<Option<T>> {
    let until = Instant::now() + within;
    let ask = std::sync::Arc::new(ask);
    let (tell, hear) = std::sync::mpsc::channel::<(usize, Option<T>)>();
    let mut asked = 0;
    for (at, dir) in dirs.iter().enumerate() {
        if dirs[..at].contains(dir) {
            continue;
        }
        let (ask, tell, dir) = (ask.clone(), tell.clone(), dir.clone());
        let spawned = std::thread::Builder::new().name("dirs-answer".into()).spawn(move || {
            let answer = Out::begin(&dir, within).map(|_out| ask(&dir));
            let _ = tell.send((at, answer));
        });
        // A thread that could not be made is a folder that does not answer.
        asked += usize::from(spawned.is_ok());
    }
    drop(tell);
    let mut answers: Vec<Option<T>> = dirs.iter().map(|_| None).collect();
    for _ in 0..asked {
        let Some(wait) = until.checked_duration_since(Instant::now()) else { break };
        match hear.recv_timeout(wait) {
            Ok((at, answer)) => answers[at] = answer,
            Err(_) => break,
        }
    }
    // What came in while the last wait ended is there too.
    while let Ok((at, answer)) = hear.try_recv() {
        answers[at] = answer;
    }
    for at in 0..dirs.len() {
        if let Some(first) = dirs[..at].iter().position(|dir| *dir == dirs[at]) {
            answers[at] = answers[first].clone();
        }
    }
    answers
}

/// The folders of `dirs` that answered `look` (a look at the folder, whose answer is that it was made) within `within`, in their order: a folder that did not is left out, as a folder with no program in it
/// is, and the lookups of programs that go on in the others find what they always found.
pub fn dirs_that_answer(dirs: &[PathBuf], within: Duration, look: impl Fn(&Path) + Send + Sync + 'static) -> Vec<PathBuf> {
    asked_of_dirs(dirs, within, look).into_iter().zip(dirs).filter_map(|(answer, dir)| answer.map(|()| dir.clone())).collect()
}

/// The program that an agent's command line starts, with no quotes round it: its first word that is no `NAME=value` (`agents::binary_of`). On Windows
/// a word that opens a double quote that it does not close is a way with a space in it (`"C:\Program Files\nodejs\agent.cmd" --flag`: the line was cut
/// at the space), and the program is what is between that quote and the next; a Unix reads a word as it always did.
pub fn program_of(line: &str) -> Option<&str> {
    let word = crate::agents::binary_of(line)?;
    if cfg!(windows)
        && let Some(quoted) = word.strip_prefix('"')
        && !quoted.contains('"')
    {
        let from = (word.as_ptr() as usize).checked_sub(line.as_ptr() as usize)? + 1;
        if let Some((way, _)) = line.get(from..)?.split_once('"')
            && !way.is_empty()
        {
            return Some(way);
        }
    }
    Some(word.trim_matches(['"', '\'']))
}

/// Whether a way (a name with a place in it, `has_separator`) is no program: not a file that can be run, nor, where a program needs an ending
/// (`program_names`), one that the way makes with each of the endings of a program (`C:\tools\agent` is `agent.exe` or `agent.cmd`).
pub fn way_is_no_program(way: &str) -> bool {
    !program_names(way).iter().any(|file| crate::os_fs::is_executable(Path::new(file)))
}

/// A way (from the root) as the file that is run. Where programs are run by their ending (Windows), a way that has none is the first file that one of the endings makes of it and that is a program
/// (`C:\Users\Ann\AppData\Roaming\npm\codex` is `codex.cmd`: npm leaves that script beside a file with no ending, and the file with no ending is the one that `where` names first), as `way_is_no_program`
/// takes it and as a bare name is found (`program_in`). A way that is started with no ending is not run as it stands, for the system adds `.exe` to a name that has none and no other ending.
/// Any other way is as it was said: one that has its ending, one that no ending makes a program of (the start then fails in the system's words about it), and one that is not from the root, which
/// means a folder that only the program that is started knows. Nothing is asked of the disk where there is no ending to make (a Unix, and a way that ends as a program does).
pub fn way_with_ending(way: &Path) -> PathBuf {
    if !way.is_absolute() {
        return way.to_path_buf();
    }
    let said = way.to_string_lossy();
    program_names(&said).into_iter().filter(|file| **file != *said).map(PathBuf::from).find(|file| crate::os_fs::is_executable(file)).unwrap_or_else(|| way.to_path_buf())
}

// ---- how a helper is started

/// The two things Windows is asked for a program that is a helper of ours and no window of its own: no console of its own on the screen
/// (`CREATE_NO_WINDOW`), and a process group of its own (`CREATE_NEW_PROCESS_GROUP`), so that a Ctrl+C meant for us does not reach it.
#[cfg(windows)]
const BACKGROUND: u32 = 0x0800_0000 | 0x0000_0200;

/// A helper of ours, the way every one is started: `Command::new(program)` that starts no console window (`quiet`), which a Windows asks for on the
/// command and a Unix does not. A bare `Command::new(` for a helper is a fault there (`win_rules` counts them); a program that is to share the
/// console of the person who ran it (an interactive sign-in, ssh with its terminal) is the one kind that is not started so, and says why in its row.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    quiet(&mut command);
    command
}

/// Keep the system proxy, but never inherit curl configuration or debug sinks.
/// A caller validates each redirect before requesting another resource.
#[cfg(target_os = "macos")]
pub fn download_https() -> Command {
    let mut command = command("/usr/bin/curl");
    command.args([
        "-q",
        "--silent",
        "--globoff",
        "--proto",
        "=https",
        "--max-redirs",
        "0",
        "--connect-timeout",
        "15",
        "--speed-limit",
        "1024",
        "--speed-time",
        "30",
        "--user-agent",
        "Cursio",
        "--suppress-connect-headers",
    ]);
    // Do not emit TLS session keys to an inherited debugging sink.
    command.env_remove("SSLKEYLOGFILE");
    command
}

/// Starts no console window for the program. A Unix has no window to start for one, so nothing is asked there.
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(BACKGROUND)
    }
    #[cfg(not(windows))]
    {
        command
    }
}

/// Asks Windows to tell a failure of this program, and of every program that it starts (a child has the mode of its parent), to the program that asked, with an error code, and
/// not with a window of the system that waits for a click: a file that Windows will not run (`agent.exe` that holds text, a download that stopped) makes `CreateProcessW` itself
/// raise "Unsupported 16-Bit Application" for as long as nobody presses it, a drive with no disk in it asks for one, and the Thread that started the agent never says its words.
/// A Cursio that a person starts (Explorer, the Start menu, a login item) has the mode of a program that nobody set up; one that a shell starts has the shell's, which is kept: what is asked
/// here is added to it. The first thing `main` does. A Unix has no window of the system to shut.
pub fn fail_with_a_code_and_no_window() {
    #[cfg(windows)]
    {
        /// Not the system's own window for a failure of a drive or a device, which waits for an answer (`SEM_FAILCRITICALERRORS`).
        const SEM_FAILCRITICALERRORS: u32 = 0x0001;
        /// Not the window of the system for a file that cannot be opened (`SEM_NOOPENFILEERRORBOX`).
        const SEM_NOOPENFILEERRORBOX: u32 = 0x8000;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetErrorMode() -> u32;
            fn SetErrorMode(mode: u32) -> u32;
        }
        // SAFETY: `GetErrorMode` takes nothing and `SetErrorMode` takes a set of flags by value and keeps no pointer; they only read and change how this process, and the programs that it starts, are
        // told of a failure. `SetErrorMode` puts its flags in the place of the ones that are set, so what the program that started this one asked for is read first and kept.
        unsafe { SetErrorMode(GetErrorMode() | SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX) };
    }
}

#[cfg(test)]
mod ending_tests;

#[cfg(all(test, feature = "gui"))]
mod stuck_disk_tests;

#[cfg(test)]
mod error_mode_tests;

#[cfg(test)]
mod dirs_answer_tests;

pub mod kept;
pub use kept::{Kept, tell_windows};

#[cfg(test)]
mod kept_answer_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_string()).collect()
    }

    #[test]
    fn the_kinds_that_windows_runs_when_it_opens_them_are_told_by_the_ending_of_the_name_in_any_case_and_a_document_is_not_one() {
        // Programs, scripts, installers, shortcuts and what an interpreter of a developer's computer takes a double click for.
        for name in [
            "setup.exe", "SETUP.EXE", "go.bat", "go.cmd", "run.ps1", "a.vbs", "a.js", "my tool.lnk", "x.msi", "x.hta", "x.jar", "link.url", "app.appref-ms", "main.py", "run.sh",
            "setup.exe.", "setup.exe ", "invoice.pdf.exe", "a.b.cmd", "x.scr", "x.reg", "x.msix", "x.cpl", "x.wsf", "x.rb", "x.pl", "x.com",
        ] {
            assert!(runs_when_opened_on_windows(Path::new(name)), "{name} runs when Windows opens it");
        }
        for name in ["notes.txt", "README.md", "main.rs", "a.json", "pic.png", "doc.pdf", "sheet.xlsx", "noext", ".gitignore", "exe", "a.exe.txt", "a.command", "x.app", "bat", "scripts.d"] {
            assert!(!runs_when_opened_on_windows(Path::new(name)), "{name} is shown, not run");
        }
    }

    #[test]
    fn a_path_is_cut_into_its_folders_the_empty_ones_and_the_relative_ones_among_them() {
        let path = std::env::join_paths(["/usr/bin", "", ".", "bin", "/opt/x"]).unwrap();
        assert_eq!(split_search_path(&path), [PathBuf::from("/usr/bin"), PathBuf::new(), PathBuf::from("."), PathBuf::from("bin"), PathBuf::from("/opt/x")]);
    }

    #[test]
    fn a_path_that_is_kept_as_text_is_cut_by_the_letter_that_the_system_cuts_it_by() {
        assert_eq!(path_separator(), if cfg!(windows) { ';' } else { ':' });
        let text = ["/a/b", "/c d", "/e"].join(&path_separator().to_string());
        assert_eq!(split_search_path(OsStr::new(&text)), [PathBuf::from("/a/b"), PathBuf::from("/c d"), PathBuf::from("/e")]);
    }

    #[test]
    fn a_name_has_a_place_in_it_by_the_separators_of_the_machine() {
        let unix = ['/'];
        let windows = ['/', '\\', ':'];
        for (name, on_unix, on_windows) in [
            ("claude", false, false),
            ("./claude", true, true),
            ("bin/claude", true, true),
            (r"bin\claude", false, true),
            (r"C:\bin\claude.exe", false, true),
            ("C:claude", false, true),
            ("", false, false),
            ("claude.exe", false, false),
        ] {
            assert_eq!(has_separator_in(name, &unix), on_unix, "{name} on a Unix");
            assert_eq!(has_separator_in(name, &windows), on_windows, "{name} on Windows");
        }
        assert!(has_separator("a/b") && !has_separator("ab"));
    }

    #[test]
    fn a_program_has_the_names_of_the_extensions_of_pathext_where_it_has_none_of_its_own() {
        let exts = words(&[".com", ".exe", ".bat", ".cmd"]);
        assert_eq!(names_with("claude", &exts), words(&["claude.com", "claude.exe", "claude.bat", "claude.cmd"]));
        assert_eq!(names_with("claude.EXE", &exts), words(&["claude.EXE"]), "it is a program as it stands, whatever the case");
        assert_eq!(names_with("python3.12", &exts), words(&["python3.12.com", "python3.12.exe", "python3.12.bat", "python3.12.cmd"]), "a dot is not an ending");
        assert_eq!(names_with("claude", &[]), words(&["claude"]));
        assert_eq!(names_with("", &exts).len(), 4, "an empty base is for `find_in` to refuse");
    }

    #[cfg(unix)]
    #[test]
    fn a_unix_looks_for_the_name_as_it_is_and_nothing_else() {
        assert_eq!(program_names("claude"), words(&["claude"]));
        assert_eq!(program_names("node.js"), words(&["node.js"]));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_is_found_in_the_first_folder_named_from_the_root_that_has_it_and_never_by_a_name_with_a_place_in_it() {
        use crate::os_fs::PermissionsExt as _;
        let root = Scratch::new("os-exec-find");
        root.create();
        let (first, second) = (root.join("first"), root.join("second"));
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        for dir in [&first, &second] {
            std::fs::write(dir.join("tool"), "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(dir.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(first.join("plain"), "x").unwrap();
        std::fs::write(second.join("plain"), "x").unwrap();
        std::fs::set_permissions(second.join("plain"), std::fs::Permissions::from_mode(0o700)).unwrap();
        let dirs = [first.clone(), second.clone()];
        assert_eq!(find_in("tool", &dirs), Some(first.join("tool")), "the first folder wins");
        assert_eq!(find_in("plain", &dirs), Some(second.join("plain")), "a file with no exec bit is passed over");
        assert_eq!(find_in("missing", &dirs), None);
        assert_eq!(find_in("", &dirs), None);
        let top = first.parent().unwrap().to_path_buf();
        assert_eq!(find_in("first/tool", std::slice::from_ref(&top)), None, "a name with a place in it is not looked for");
        assert_eq!(find_in("tool", &[PathBuf::from("first"), PathBuf::new(), PathBuf::from(".")]), None, "a folder named from where the process stands is no place");
        assert_eq!(program_in(&second, "tool"), Some(second.join("tool")));
        assert_eq!(program_in(&second, "missing"), None);
        let path = std::env::join_paths([PathBuf::from("rel/bin"), second.clone(), first.clone()]).unwrap();
        assert_eq!(find_program("tool", &path), Some(second.join("tool")), "the relative folder of the PATH is skipped and the first absolute one wins");
        assert_eq!(find_program("tool", OsStr::new("")), None);
    }

    #[cfg(unix)]
    #[test]
    fn every_copy_of_a_program_is_found_once_in_the_order_of_the_folders_and_a_link_to_the_same_file_is_the_same_copy() {
        use crate::os_fs::PermissionsExt as _;
        let root = Scratch::new("os-exec-find-all");
        root.create();
        let (first, second, third, links) = (root.join("first"), root.join("second"), root.join("third"), root.join("links"));
        for dir in [&first, &second, &third, &links] {
            std::fs::create_dir(dir).unwrap();
        }
        for dir in [&first, &second] {
            std::fs::write(dir.join("tool"), format!("#!/bin/sh\n# {}\n", dir.display())).unwrap();
            std::fs::set_permissions(dir.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::os::unix::fs::symlink(second.join("tool"), links.join("tool")).unwrap();
        std::fs::write(third.join("tool"), "not a program").unwrap();
        // Two programs. The folder that the list names twice, the link to the second one and a file that cannot be run are no more copies, and what is no place is no place.
        let dirs = [first.clone(), PathBuf::from("rel/bin"), first.clone(), second.clone(), links.clone(), third.clone(), PathBuf::new()];
        assert_eq!(find_all_in("tool", &dirs), [first.join("tool"), second.join("tool")]);
        assert_eq!(find_all_in("tool", &dirs).first().cloned(), find_in("tool", &dirs), "the first copy is the one that `find_in` names");
        assert_eq!(find_all_in("tool", &[links.clone(), second.clone()]), [links.join("tool")], "the copy that two folders have is told by the folder that comes first");
        assert!(find_all_in("missing", &dirs).is_empty());
        assert!(find_all_in("", &dirs).is_empty());
        let top = first.parent().unwrap().to_path_buf();
        assert!(find_all_in("first/tool", std::slice::from_ref(&top)).is_empty(), "a name with a place in it is not looked for");
    }

    #[test]
    fn the_program_of_a_command_line_is_its_first_word_that_is_no_setting_with_its_quotes_taken_off() {
        assert_eq!(program_of("claude --flag"), Some("claude"));
        assert_eq!(program_of("FAKE=1 env /bin/sh"), Some("env"), "a word of the environment is not the program");
        assert_eq!(program_of(r#""claude" --flag"#), Some("claude"));
        assert_eq!(program_of("'claude' --flag"), Some("claude"));
        assert_eq!((program_of(""), program_of("A=1 B=2")), (None, None));
        // A way with a space in it, in double quotes, is whole where a Windows reads it; a Unix cuts it at the space, as it always did.
        let (spaced, cut) = (r"C:\Program Files\nodejs\agent.cmd", r"C:\Program");
        let line = format!(r#"FAKE=1 "{spaced}" --flag"#);
        assert_eq!(program_of(&line), Some(if cfg!(windows) { spaced } else { cut }));
        assert_eq!(program_of(&format!(r#""{spaced}""#)), Some(if cfg!(windows) { spaced } else { cut }), "a quote that closes at the end of the line");
        assert_eq!(program_of(r#""  --flag"#), Some(""), "a quote that does not close is no way");
        assert_eq!(program_of(r#""" --flag"#), Some(""), "nor is one that closes on nothing");
    }

    #[cfg(windows)]
    #[test]
    fn a_way_with_backslashes_a_drive_or_quotes_is_a_program_when_its_file_is_one_with_or_without_its_ending() {
        let root = Scratch::new("os-exec-ways");
        root.create();
        let spaced = root.path().join("Program Files");
        std::fs::create_dir(&spaced).unwrap();
        std::fs::write(root.path().join("agent.cmd"), "@echo off\r\n").unwrap();
        std::fs::write(spaced.join("claude.exe"), "x").unwrap();
        std::fs::write(root.path().join("notes.txt"), "x").unwrap();
        let way = |name: &str| root.path().join(name).to_string_lossy().into_owned();
        assert!(has_separator(&way("agent.cmd")), "a drive and backslashes are a place");
        assert!(!way_is_no_program(&way("agent.cmd")), "the file is there and ends as a program does");
        assert!(!way_is_no_program(&way("agent")), "the ending may be left out: the file that it makes is the program");
        assert!(way_is_no_program(&way("nothing.cmd")) && way_is_no_program(&way("nothing")));
        assert!(way_is_no_program(&way("notes.txt")), "a file that is no program is not one for being there");
        assert!(way_is_no_program(&root.path().to_string_lossy()), "a folder is none");
        // As a command line says it: in quotes with a space in the way, after a setting; and the same where the file is not there.
        let line = format!("FAKE=1 \"{}\" --flag", way("Program Files\\claude.exe"));
        assert_eq!(program_of(&line), Some(way("Program Files\\claude.exe").as_str()));
        assert!(!way_is_no_program(program_of(&line).unwrap()));
        let gone = format!("\"{}\" --flag", way("Program Files\\nothing.exe"));
        assert!(way_is_no_program(program_of(&gone).unwrap()));
    }

    /// What a child that is this test program itself says of the console it has. It says nothing unless `CURSIO_CONSOLE_PROBE` is set, which
    /// is how the test below asks it to: a plain run of the tests has nothing to report here.
    #[cfg(windows)]
    #[test]
    fn a_child_says_what_console_it_has_when_the_test_that_started_it_asks() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> isize;
            fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        }
        if std::env::var_os("CURSIO_CONSOLE_PROBE").is_none() {
            return;
        }
        let mut list = [0u32; 64];
        // SAFETY: both calls only read the state of the console of this program, and the list has the room that it is told it has.
        let (window, programs) = unsafe { (GetConsoleWindow(), GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32)) };
        // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
        println!("\nCONSOLE window={} programs={programs}", window != 0);
    }

    /// The console that a program started as `start` makes it, as that program says it: whether it has a window, and how many programs
    /// share the console. A console of its own that has no window is `window=false programs=1`.
    #[cfg(windows)]
    fn console_of(mut start: Command) -> String {
        start
            .args(["--exact", "os_exec::tests::a_child_says_what_console_it_has_when_the_test_that_started_it_asks", "--nocapture", "--test-threads=1"])
            .env("CURSIO_CONSOLE_PROBE", "1")
            .stdin(std::process::Stdio::null());
        let done = start.output().expect("the test program to start itself");
        let said = String::from_utf8_lossy(&done.stdout).into_owned();
        said.lines().find(|line| line.starts_with("CONSOLE ")).map(str::to_string).unwrap_or_else(|| format!("nothing about a console in: {said}"))
    }

    #[cfg(windows)]
    #[test]
    fn a_helper_has_a_console_of_its_own_with_no_window_however_it_is_started() {
        let own = "CONSOLE window=false programs=1";
        let exe = std::env::current_exe().unwrap();
        type Start = fn(&Path) -> Command;
        let ways: [(&str, Start); 4] = [
            ("command", |exe| command(exe)),
            ("quiet", |exe| {
                let mut started = Command::new(exe);
                quiet(&mut started);
                started
            }),
            ("os_process::own_group", |exe| {
                let mut started = Command::new(exe);
                crate::os_process::own_group(&mut started);
                started
            }),
            ("os_process::lead_session", |exe| {
                let mut started = Command::new(exe);
                crate::os_process::lead_session(&mut started);
                started
            }),
        ];
        for (name, start) in ways {
            assert_eq!(console_of(start(&exe)), own, "a helper started by `{name}` would open a console window on the screen, or share ours");
        }
        // What the four are not to be: a child that is started with nothing asked either shares the console of this program or opens a window
        // of its own, so the line that says it differs from theirs whatever the console of this test is.
        assert_ne!(console_of(Command::new(&exe)), own, "the way to tell a console with no window from the others does not tell");
    }

    /// A bare name is run from the PATH and the places of the system and from nowhere else: a program that lies in the folder that the child is to work in is the project's to read and no program of
    /// ours to run (a checkout that holds a `git.exe`, an `npm.cmd` or a `node.exe`; a command prompt would run it, which is why the lookup is Cursio's and not the system's). The child is started in the
    /// folder that holds the programs, by the name alone, with or without its ending, and nothing starts.
    #[cfg(windows)]
    #[test]
    fn a_bare_name_is_not_run_from_the_folder_that_the_child_works_in() {
        use std::process::Stdio;
        let root = Scratch::new("os-exec-planted");
        root.create();
        let project = root.join("project");
        std::fs::create_dir(&project).unwrap();
        let name = format!("cursio-planted-{}", std::process::id());
        std::fs::copy(crate::testkit::stage_windows::system_program("whoami.exe"), project.join(format!("{name}.exe"))).unwrap();
        std::fs::write(project.join(format!("{name}.cmd")), "@echo planted\r\n").unwrap();
        for program in [name.clone(), format!("{name}.exe"), format!("{name}.cmd")] {
            let started = command(&program).current_dir(&project).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            match started {
                Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{program}: {error}"),
                Ok(mut child) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("{program} was run from the folder that the child works in, by its bare name");
                }
            }
        }
    }
}
