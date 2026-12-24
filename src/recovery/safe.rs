//! The start without plugins and without the saved tabs (`recovery`): one launch of this same program on a data folder of its own, empty, under the temporary folder, with the plugins off
//! (`CURSIO_SAFE`) and the window holding its own programs (`CURSIO_PERSIST=0`). Nothing of the person's is read for it and nothing is written over: not the layout, not the scrollback and drafts
//! that are kept by the number of a pane (a pane of this window is number one, as the server's own is), not the history of an agent. The settings of the person (their own folder) are read as
//! always and are not rewritten by what this start does but by the person's own choices in its Settings.
//!
//! The folder goes with the window. A window that is killed leaves it, and the next start of Cursio takes away every such folder that is a day old or more (`sweep_in`): only a folder whose name has
//! the shape that this makes, and nothing that a link names, is ever removed.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The beginning of the name of the folder of a safe start, under the temporary folder.
const PREFIX: &str = "cursio-safe-";

/// How old a folder of a safe start must be before another start takes it away: a safe start that was killed leaves its folder, and one that goes on is never a day old.
const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);

/// The variable that tells a window that it is a safe start, and the word it says.
pub(crate) const MARK: &str = "CURSIO_RECOVERY";
pub(crate) const SAFE: &str = "safe";

/// The variable that tells a safe start which folder the person's own Cursio keeps its state in, when that one had a `CURSIO_HOME` of its own. The window of a safe start has `CURSIO_HOME` at its empty
/// folder, so a command typed in a pane of it (`cursio uninstall`) could not otherwise tell the folder of the person's state from the usual one. It is not set when the person had no home of their own (the
/// usual folder is theirs then), and it is never the folder of a safe start.
pub(crate) const PERSONS_HOME: &str = "CURSIO_PERSONS_HOME";

/// The folder of the safe start of the process `process` at the time `unix`, under `base`.
pub(crate) fn scratch_in(base: &Path, process: u32, unix: u64) -> PathBuf {
    base.join(format!("{PREFIX}{process}-{unix}"))
}

/// Whether `name` is the name of a folder that `scratch_in` makes: the prefix, the number of a process, a dash and a time, and nothing else. The only folders that are ever taken away.
pub(crate) fn is_scratch_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(PREFIX) else { return false };
    let mut parts = rest.split('-');
    let (Some(process), Some(time), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    let number = |text: &str| !text.is_empty() && text.len() <= 20 && text.bytes().all(|byte| byte.is_ascii_digit());
    number(process) && number(time)
}

/// What the program of the safe start is given besides the environment it has: its own data folder, no plugins, no layout and no server of the person's, and the word that makes the window say so.
pub(crate) fn environment(scratch: &Path) -> Vec<(&'static str, OsString)> {
    vec![
        ("CURSIO_HOME", scratch.as_os_str().to_os_string()),
        ("CURSIO_SAFE", OsString::from("1")),
        ("CURSIO_PERSIST", OsString::from("0")),
        (MARK, OsString::from(SAFE)),
    ]
}

/// Makes the folder of this start under `base`, for this person alone. Where the person has been shown the welcome it is told so in the new folder, which has none of their files, so that the first start
/// of a stranger is not shown to them.
pub(crate) fn prepare(base: &Path, process: u32, unix: u64, welcomed: bool) -> std::io::Result<PathBuf> {
    // A restart can reuse the process number in the same second. Never adopt a folder
    // that may still hold drafts from another start, even if it belongs to this user.
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    let mut stamp = unix;
    let scratch = loop {
        let dir = scratch_in(base, process, stamp);
        match builder.create(&dir) {
            Ok(()) => break dir,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && stamp < unix.saturating_add(16) => stamp += 1,
            Err(error) => return Err(error),
        }
    };
    if welcomed {
        crate::welcome::mark_seen_in(&scratch);
    }
    Ok(scratch)
}

/// Takes away the folders of safe starts under `base` that are `STALE_AFTER` old or older at `now`. A link is not followed, and nothing whose name is not the shape of `scratch_in` is looked at.
/// What cannot be removed is let go: the next start looks again. How many went.
pub(crate) fn sweep_in(base: &Path, now: SystemTime) -> usize {
    let Ok(entries) = std::fs::read_dir(base) else { return 0 };
    let mut gone = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_scratch_name(&name) {
            continue;
        }
        // `DirEntry::metadata` does not follow a link: a link that is named so is no folder of ours.
        let old = entry.metadata().ok().filter(|meta| meta.is_dir()).and_then(|meta| meta.modified().ok()).is_some_and(|at| now.duration_since(at).is_ok_and(|age| age >= STALE_AFTER));
        if old && std::fs::remove_dir_all(entry.path()).is_ok() {
            gone += 1;
        }
    }
    gone
}

/// Starts the safe start: this program again, in the place of this process where the system can do that (a Unix), or as a new process where it cannot (Windows, where this one ends after it).
/// Where the new program starts, this does not come back on a Unix; the words are what went wrong, and nothing was started then.
pub(crate) fn start() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| crate::io_words::why(&error))?;
    let persons_home = persons_home_to_hand_on(std::env::var_os("CURSIO_HOME"), std::env::var_os(PERSONS_HOME), here());
    let run_with_home = |command: &mut std::process::Command| run(hand_on(command, persons_home.as_deref()));
    start_in(&exe, &crate::os_paths::temp_dir(), std::process::id(), SystemTime::now(), crate::welcome::seen(), &run_with_home)
}

/// The home of the person's own Cursio that a safe start started from this program is to be told of: this program's own `CURSIO_HOME` (`own`) when it is not in a safe start, the one that it was told of
/// (`told`) when it is, because its own is then the folder of that safe start and never the person's. None when there is none, or when it is empty.
fn persons_home_to_hand_on(own: Option<OsString>, told: Option<OsString>, in_a_safe_start: bool) -> Option<OsString> {
    (if in_a_safe_start { told } else { own }).filter(|home| !home.is_empty())
}

/// Tells the program that is made ready of the person's home (`PERSONS_HOME`), or takes the word of one away from it where there is none, so that a safe start started from a safe start does not go on with the
/// first one's.
fn hand_on<'a>(command: &'a mut std::process::Command, persons_home: Option<&OsStr>) -> &'a mut std::process::Command {
    match persons_home {
        Some(home) => command.env(PERSONS_HOME, home),
        None => command.env_remove(PERSONS_HOME),
    }
}

/// `start` for the program, the temporary folder, the process, the time and the welcome that the caller gives, and its own way of starting the program (`run` is the real one): a test's writes down the
/// command that it is given and starts nothing.
pub(crate) fn start_in(
    exe: &Path,
    base: &Path,
    process: u32,
    now: SystemTime,
    welcomed: bool,
    run: &dyn Fn(&mut std::process::Command) -> std::io::Result<()>,
) -> Result<(), String> {
    sweep_in(base, now);
    let unix = now.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let scratch = prepare(base, process, unix, welcomed).map_err(|error| crate::io_words::why(&error))?;
    let started = run(&mut plan(exe, &scratch));
    if started.is_err() {
        let _ = std::fs::remove_dir_all(&scratch);
    }
    started.map_err(|error| crate::io_words::not_started("Cursio", &error))
}

/// The program of the safe start, made ready and not started: the program that is asked for (the build that runs now, by its own file and never through the small program beside the builds, which would
/// start whatever `current` names), the environment of `environment` and none of the offer's, and nothing else: no word on its line, so that no name of a folder is ever spliced into one.
pub(crate) fn plan(exe: &Path, scratch: &Path) -> std::process::Command {
    let mut command = crate::os_exec::command(exe);
    command.stdin(std::process::Stdio::null());
    // The offer's own line is not for the program that comes after it.
    command.env_remove(super::choice::VAR);
    for (name, value) in environment(scratch) {
        command.env(name, value);
    }
    command
}

/// Where this process can be replaced by the new program (a Unix) it is, and the new one is the same process; on Windows the program is started beside this one.
#[cfg(unix)]
fn run(command: &mut std::process::Command) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt as _;
    Err(command.exec())
}

#[cfg(windows)]
fn run(command: &mut std::process::Command) -> std::io::Result<()> {
    command.spawn().map(drop)
}

/// What the window of a safe start says once, as a line: it started without the plugins and without the saved tabs, and quitting brings them back. None for any other window.
pub(crate) fn notice() -> Option<&'static str> {
    (std::env::var(MARK).as_deref() == Ok(SAFE)).then(|| tr!("Started without plugins or your saved tabs. Quit and open Cursio again to get them back."))
}

/// Whether `dir` is the folder of a safe start under `temp`: a folder directly in it whose name has the shape that `scratch_in` makes.
pub(crate) fn is_scratch_of(dir: &Path, temp: &Path) -> bool {
    dir.parent() == Some(temp) && dir.file_name().and_then(|name| name.to_str()).is_some_and(is_scratch_name)
}

/// Whether this program is the window of a safe start, or runs in a pane of it (a pane's program has the environment of its window): the window was told so (`notice`) and the data folder that it has
/// is one that `scratch_in` makes under the temporary folder. Both are asked, as `remove_own` asks them, so that a program that has the word and a folder of the person's own, or a folder that is only named
/// like one, is not taken for it. A command typed in such a pane reads its folders from the environment, which is that of the empty folder of the window and not the person's: it asks this to know.
pub(crate) fn here() -> bool {
    is_here(notice().is_some(), &crate::config::data_dir(), &crate::os_paths::temp_dir())
}

/// `here` for what the environment says, given: whether the window was told, the data folder that it has, and the temporary folder.
fn is_here(told: bool, data: &Path, temp: &Path) -> bool {
    told && is_scratch_of(data, temp)
}

/// The `CURSIO_HOME` of the person's own Cursio that this safe start was told of (`PERSONS_HOME`), for a program that is in a safe start (`here`) that was told of one. None for any other program, whatever
/// it has of that variable, and for a person who had no home of their own: their state is in the usual folder then.
pub(crate) fn persons_home() -> Option<OsString> {
    persons_home_told(here(), std::env::var_os(PERSONS_HOME))
}

/// `persons_home` for what the environment says, given: whether the program is in a safe start, and the home that it was told of.
fn persons_home_told(in_a_safe_start: bool, told: Option<OsString>) -> Option<OsString> {
    told.filter(|home| in_a_safe_start && !home.is_empty())
}

/// The window of the safe start ends: its folder goes with it. Nothing else is ever removed here.
pub(crate) fn remove_own() {
    if notice().is_none() {
        return;
    }
    let dir = crate::config::data_dir();
    if is_scratch_of(&dir, &crate::os_paths::temp_dir()) {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn the_folder_of_a_safe_start_has_a_name_that_only_it_has() {
        let dir = scratch_in(Path::new("/tmp"), 4242, 1_797_552_543);
        let name = dir.file_name().unwrap().to_str().unwrap();
        assert!(is_scratch_name(name), "{name}");
        for other in ["cursio-safe-", "cursio-safe-4242", "cursio-safe-4242-", "cursio-safe--9", "cursio-safe-4a-9", "cursio-safe-1-2-3", "cursio-4242-9", "Documents", "cursio-safe-1-2.bak", ""] {
            assert!(!is_scratch_name(other), "{other:?} is no folder of a safe start");
        }
        assert!(!is_scratch_name(&format!("cursio-safe-{}-1", "9".repeat(30))), "no number is longer than a time");
    }

    #[test]
    fn the_safe_start_has_no_plugins_no_layout_no_server_of_the_persons_and_a_folder_of_its_own() {
        let scratch = Path::new("/tmp/cursio-safe-1-2");
        let env = environment(scratch);
        let get = |name: &str| env.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string_lossy().into_owned());
        assert_eq!(get("CURSIO_HOME").as_deref(), Some("/tmp/cursio-safe-1-2"));
        assert_eq!(get("CURSIO_SAFE").as_deref(), Some("1"), "plugins are off");
        assert_eq!(get("CURSIO_PERSIST").as_deref(), Some("0"), "no layout is read or written, and the programs stay with this window");
        assert_eq!(get(MARK).as_deref(), Some(SAFE));
        assert_eq!(env.len(), 4);
    }

    #[test]
    fn the_folder_is_made_for_this_person_and_a_welcome_that_was_seen_is_not_shown_again() {
        let base = Scratch::new("safe-prepare");
        base.create();
        let with = prepare(base.path(), 7, 9, true).expect("made");
        assert!(with.is_dir());
        assert!(with.join("welcomed").is_file(), "the person has been welcomed, and the new folder says so");
        let without = prepare(base.path(), 8, 9, false).expect("made");
        assert!(!without.join("welcomed").exists(), "a person who was never welcomed is welcomed in it");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&with).unwrap().permissions().mode() & 0o077, 0, "no one else may enter it");
        }
    }

    #[test]
    fn a_failed_safe_start_cannot_remove_an_existing_folder_with_the_same_name() {
        let base = Scratch::new("safe-collision");
        base.create();
        let now = SystemTime::now();
        let unix = now.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
        let first = prepare(base.path(), 42, unix, false).unwrap();
        let draft = first.join("draft");
        std::fs::write(&draft, "unfinished").unwrap();
        let called = std::cell::Cell::new(false);
        let refuse = |_: &mut std::process::Command| {
            called.set(true);
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        };
        start_in(Path::new("unused"), base.path(), 42, now, false, &refuse).expect_err("launch refused");
        assert!(called.get(), "a fresh folder lets the second start proceed");
        assert_eq!(std::fs::read_to_string(draft).as_deref().ok(), Some("unfinished"));
        assert_eq!(std::fs::read_dir(base.path()).unwrap().count(), 1, "only the failed start was cleaned up");
    }

    #[test]
    fn a_folder_that_is_a_day_old_goes_and_nothing_else_does() {
        let base = Scratch::new("safe-sweep");
        base.create();
        let old = base.path().join("cursio-safe-1-100");
        let young = base.path().join("cursio-safe-2-200");
        let other = base.path().join("Documents");
        let almost = base.path().join("cursio-safe-3-300.bak");
        for dir in [&old, &young, &other, &almost] {
            std::fs::create_dir_all(dir.join("inside")).unwrap();
        }
        // Everything was made now; the sweep that runs a day and a minute later takes the folders of safe starts only.
        let later = SystemTime::now() + STALE_AFTER + Duration::from_secs(60);
        assert_eq!(sweep_in(base.path(), later), 2, "the old and the young alike: both are a day old then");
        assert!(!old.exists() && !young.exists());
        assert!(other.exists() && almost.exists(), "what is no safe start's is left alone");
        // A sweep at the time of the folder takes none.
        let again = base.path().join("cursio-safe-4-400");
        std::fs::create_dir_all(&again).unwrap();
        assert_eq!(sweep_in(base.path(), SystemTime::now()), 0);
        assert!(again.exists());
        assert_eq!(sweep_in(&base.path().join("not-there"), later), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_named_like_a_safe_start_is_not_followed() {
        let base = Scratch::new("safe-link");
        base.create();
        let target = base.path().join("precious");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("file"), "kept").unwrap();
        std::os::unix::fs::symlink(&target, base.path().join("cursio-safe-5-500")).unwrap();
        let later = SystemTime::now() + STALE_AFTER + Duration::from_secs(60);
        assert_eq!(sweep_in(base.path(), later), 0);
        assert!(target.join("file").exists(), "the folder that the link names is not touched");
    }

    #[test]
    fn a_window_ends_only_the_folder_that_is_a_safe_start_in_the_temporary_folder() {
        let temp = Path::new("/var/tmp");
        assert!(is_scratch_of(Path::new("/var/tmp/cursio-safe-1-2"), temp));
        assert!(!is_scratch_of(Path::new("/var/tmp/other/cursio-safe-1-2"), temp), "not directly in it");
        assert!(!is_scratch_of(Path::new("/var/tmp/Documents"), temp));
        assert!(!is_scratch_of(Path::new("/home/me/.local/share/cursio"), temp), "the person's own data folder is never one");
        assert!(!is_scratch_of(Path::new("/var/tmp"), temp));
    }

    #[test]
    fn only_a_window_that_was_told_so_says_it_is_a_safe_start() {
        // The test process was not started by the offer: it has no word of it.
        assert_eq!(notice(), None);
        assert!(!here(), "and no program of this test is one that runs in a pane of it");
    }

    #[test]
    fn a_program_is_in_a_safe_start_by_the_word_and_by_a_data_folder_of_the_shape_of_one_and_by_neither_alone() {
        let temp = Path::new("/var/tmp");
        let scratch = scratch_in(temp, 4242, 1_797_552_543);
        assert!(is_here(true, &scratch, temp));
        assert!(!is_here(false, &scratch, temp), "a folder of that name is no word of a safe start");
        assert!(!is_here(true, Path::new("/home/me/.local/state/cursio"), temp), "the word with the person's own folder is not it: there is no scratch to take for theirs");
        assert!(!is_here(true, &Path::new("/elsewhere").join(scratch.file_name().unwrap()), temp), "nor is a folder of that name that is not under the temporary folder");
    }

    #[test]
    fn what_a_safe_start_gives_its_programs_is_what_a_program_in_its_pane_reads_to_know_that_it_is_in_one() {
        let temp = Path::new("/var/tmp");
        let env = environment(&scratch_in(temp, 7, 9));
        let told = env.iter().any(|(name, value)| *name == MARK && value == SAFE);
        let data = env.iter().find(|(name, _)| *name == "CURSIO_HOME").map(|(_, value)| PathBuf::from(value)).expect("a safe start has a data folder of its own");
        assert!(is_here(told, &data, temp), "the word and the folder that the safe start gives are the ones that `here` reads");
    }

    #[test]
    fn a_safe_start_is_told_of_the_home_the_person_has_and_never_of_the_folder_of_a_safe_start() {
        let some = |text: &str| Some(OsString::from(text));
        // Started from a window of the usual kind: its own home, when it has one.
        assert_eq!(persons_home_to_hand_on(some("/data/ann"), None, false), some("/data/ann"));
        assert_eq!(persons_home_to_hand_on(None, None, false), None, "a person who has no home of their own is told of none: the usual folder is theirs");
        assert_eq!(persons_home_to_hand_on(some(""), None, false), None, "an empty home is none");
        // Started from a safe start: its own home is the folder of that one, and what it was told of is the person's.
        assert_eq!(persons_home_to_hand_on(some("/tmp/cursio-safe-1-2"), some("/data/ann"), true), some("/data/ann"));
        assert_eq!(persons_home_to_hand_on(some("/tmp/cursio-safe-1-2"), None, true), None, "the folder of the first safe start is never handed on for the person's");
        // What a program that is not in a safe start has of that variable is not the person's home.
        assert_eq!(persons_home_to_hand_on(None, some("/data/other"), false), None);
    }

    #[test]
    fn a_program_in_a_safe_start_has_the_home_that_it_was_told_of_and_no_other_program_has_one() {
        let some = |text: &str| Some(OsString::from(text));
        assert_eq!(persons_home_told(true, some("/data/ann")), some("/data/ann"));
        assert_eq!(persons_home_told(false, some("/data/ann")), None, "a program that is not in a safe start has no home of a person's to take, whatever the variable says");
        assert_eq!(persons_home_told(true, None), None);
        assert_eq!(persons_home_told(true, some("")), None);
        // The test process was not started by the offer, and has no word of it.
        assert_eq!(persons_home(), None);
    }

    #[test]
    fn the_home_that_a_safe_start_is_told_of_is_the_one_that_a_program_in_its_pane_reads() {
        let temp = Path::new("/var/tmp");
        let mut command = plan(Path::new("cursio"), &scratch_in(temp, 7, 9));
        hand_on(&mut command, Some(OsStr::new("/data/ann")));
        let env = |command: &std::process::Command, name: &str| command.get_envs().find(|(key, _)| *key == name).map(|(_, value)| value.map(OsStr::to_os_string));
        // What a program in the pane has is what its window was given: the environment of the safe start, and the home that it was told of.
        let told = env(&command, MARK) == Some(Some(OsString::from(SAFE)));
        let data = PathBuf::from(env(&command, "CURSIO_HOME").flatten().expect("a safe start has a data folder of its own"));
        assert_eq!(env(&command, PERSONS_HOME), Some(Some(OsString::from("/data/ann"))));
        assert_eq!(persons_home_told(is_here(told, &data, temp), env(&command, PERSONS_HOME).flatten()), Some(OsString::from("/data/ann")));
        // Where the program that starts it has no home to tell of, the word is taken away and not left to be inherited from it.
        hand_on(&mut command, None);
        assert_eq!(env(&command, PERSONS_HOME), Some(None));
    }
}
