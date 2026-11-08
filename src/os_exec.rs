//! Finding a program, and starting one the way Cursio starts its own helpers.
//!
//! What the machine decides and the code must not: where a program of a given name is (a PATH is cut at `:` on a Unix and at `;` on
//! Windows, a program is its name or its name with one of the endings that machine runs, and a file can be run by its exec bit or by its
//! ending), and how a helper that Cursio starts for itself (git, the GitHub CLI, a login shell asked for its PATH, an adapter's installer)
//! is cut off from us: a session or a group of its own on a Unix, no console window and a group of its own on Windows. On a Mac and on
//! Linux every answer is what the callers did where they stood; on Windows it is the same question asked of the machine that is there.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

// ---- where a program is

/// The program that shows a text file on a Windows machine and runs nothing: Notepad, which every Windows has and which needs no file type set up
/// for `config.toml` (the Mac asks `open -t` for the same thing, and a Linux has `xdg-open`; `config::open_settings` picks).
pub fn text_editor() -> PathBuf {
    PathBuf::from("notepad.exe")
}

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
#[cfg(any(windows, test))]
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

/// Where a program is, in the folders of a PATH-like value (`split_search_path`, and the ones named from the root only).
pub fn find_program(name: &str, path_var: &OsStr) -> Option<PathBuf> {
    find_in(name, &split_search_path(path_var))
}

/// The program that an agent's command line starts, with no quotes round it: its first word that is no `NAME=value` (`agents::binary_of`). On Windows
/// a word that opens a double quote that it does not close is a way with a space in it (`"C:\Program Files\nodejs\agent.cmd" --flag`: the line was cut
/// at the space), and the program is what is between that quote and the next; a Unix reads a word as it always did.
#[cfg(any(feature = "gui", test))]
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
#[cfg(any(feature = "gui", test))]
pub fn way_is_no_program(way: &str) -> bool {
    !program_names(way).iter().any(|file| crate::os_fs::is_executable(Path::new(file)))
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

/// Starts the program as the leader of a process group of its own, which is ended whole with `kill_group`: `process_group(0)` on a Unix;
/// on Windows a group of its own and no window, as `quiet` asks.
pub fn own_group(command: &mut Command) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0)
    }
    #[cfg(windows)]
    {
        quiet(command)
    }
}

/// Starts the program as the leader of a session and a group of its own, with the signal mask unblocked: it has no terminal of ours to
/// disturb or to ask a person on, and all it starts can be ended with it. On Windows a group of its own and no window, as `quiet` asks.
pub fn own_session(command: &mut Command) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // SAFETY: only `setsid` and the signal mask, which are async-signal-safe, are touched between fork and exec.
        unsafe {
            command.pre_exec(|| {
                crate::pty::unblock_signals();
                libc::setsid();
                Ok(())
            });
        }
        command
    }
    #[cfg(windows)]
    {
        quiet(command)
    }
}

/// Ends the program that leads the group `pid` names (`own_group`, `own_session`), and everything that it started. On a Unix it is a
/// `SIGKILL` to the group, and the program must not have been waited for yet, so that its number is not another's. On Windows the system's
/// own `taskkill` ends the program and what it started (`/T`), whatever they say (`/F`): the standard library has neither a signal to a
/// group nor a job object.
pub fn kill_group(pid: i32) {
    #[cfg(unix)]
    {
        // SAFETY: a signal to the group that `pid` leads; it is not waited for yet, so its number is not another's.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        let _ = taskkill(pid, true);
    }
}

/// Ends the one program that `pid` names, and says whether the system let it: asked to (`SIGTERM`), or at once (`SIGKILL`, which it cannot
/// ignore) when `force` is set, on a Unix. A Windows has no polite word for a program with no window of its own, so there both are `taskkill /F`,
/// which ends that program and none that it started. The error is the system's own words.
pub fn end_program(pid: u32, force: bool) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let signal = if force { libc::SIGKILL } else { libc::SIGTERM };
        // SAFETY: the caller has found `pid` among the live descendants of a pane's shell a moment ago.
        let rc = unsafe { libc::kill(pid as libc::pid_t, signal) };
        if rc == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
    }
    #[cfg(windows)]
    {
        let _ = force;
        taskkill(pid as i32, false)
    }
}

/// The system's own `taskkill`, by its whole path, for one program and, with `tree`, what it started: it ends them whatever they say (`/F`).
#[cfg(windows)]
fn taskkill(pid: i32, tree: bool) -> std::io::Result<()> {
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut ender = command(system.join("System32").join("taskkill.exe"));
    ender.args(["/PID", &pid.to_string()]);
    if tree {
        ender.arg("/T");
    }
    ender.arg("/F").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    if ender.status()?.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("the system would not end it"))
    }
}

/// Asks the program `pid` names to end, as `SIGTERM` does on a Unix, so that it can tidy up, and says whether it could be asked. A Windows
/// has no such word for a program with no window of its own (a Ctrl+C event needs system calls that the standard library does not wrap),
/// so there it says no and the caller goes on to `kill_group` at once.
pub fn ask_to_end(pid: i32) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: a signal to the program that was just started, which is not yet waited for, so its number is its own.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        true
    }
    #[cfg(windows)]
    {
        let _ = pid;
        false
    }
}

/// The number of the signal that ended a program, if one did. A program of Windows is never ended by one, so there it is none.
pub fn signal_of(status: &ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        std::os::unix::process::ExitStatusExt::signal(status)
    }
    #[cfg(windows)]
    {
        let _ = status;
        None
    }
}

/// What `gitops::drain` reads a program's pipe through. A pipe on a Unix has a file descriptor, which `drain` puts in the mode where a read never
/// waits; on Windows the standard library cannot do that to a pipe, so any reader will do there and `Unblocked` is made of it.
#[cfg(unix)]
pub trait Pipe: std::io::Read + std::os::fd::AsRawFd + Send + 'static {}
#[cfg(unix)]
impl<T: std::io::Read + std::os::fd::AsRawFd + Send + 'static> Pipe for T {}
/// What `gitops::drain` reads a program's pipe through (see the Unix one).
#[cfg(windows)]
pub trait Pipe: std::io::Read + Send + 'static {}
#[cfg(windows)]
impl<T: std::io::Read + Send + 'static> Pipe for T {}

/// A reader that waits, read as if it did not: a thread reads `source` as its words come, and a read of this one takes what has come, says
/// `WouldBlock` where nothing has, and says `Ok(0)` once the source is at its end (or has failed, after the failure was given once). It is how
/// a pipe is drained on a Windows, where a read of a pipe cannot be made not to wait the way a Unix makes a descriptor.
#[cfg(any(windows, test))]
pub struct Unblocked {
    chunks: std::sync::mpsc::Receiver<std::io::Result<Vec<u8>>>,
    chunk: Vec<u8>,
    at: usize,
}

#[cfg(any(windows, test))]
impl Unblocked {
    pub fn new(mut source: impl std::io::Read + Send + 'static) -> Unblocked {
        let (sender, chunks) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().spawn(move || {
            let mut bytes = [0u8; 8 * 1024];
            loop {
                match source.read(&mut bytes) {
                    Ok(0) => break,
                    Ok(count) => {
                        if sender.send(Ok(bytes[..count].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        let _ = sender.send(Err(error));
                        break;
                    }
                }
            }
        });
        Unblocked { chunks, chunk: Vec::new(), at: 0 }
    }
}

#[cfg(any(windows, test))]
impl std::io::Read for Unblocked {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.chunk.len() {
            match self.chunks.try_recv() {
                Ok(Ok(chunk)) => {
                    self.chunk = chunk;
                    self.at = 0;
                }
                Ok(Err(error)) => return Err(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return Err(std::io::ErrorKind::WouldBlock.into()),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Ok(0),
            }
        }
        let count = into.len().min(self.chunk.len() - self.at);
        into[..count].copy_from_slice(&self.chunk[self.at..self.at + count]);
        self.at += count;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::time::{Duration, Instant};

    /// A reader that gives each part after its own wait, as a pipe does, and then fails with `error` if one is given, or ends.
    struct Parts {
        parts: std::collections::VecDeque<(Duration, Vec<u8>)>,
        error: Option<std::io::ErrorKind>,
    }

    impl std::io::Read for Parts {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            let Some((wait, mut part)) = self.parts.pop_front() else {
                return match self.error.take() {
                    Some(kind) => Err(kind.into()),
                    None => Ok(0),
                };
            };
            std::thread::sleep(wait);
            let count = into.len().min(part.len());
            into[..count].copy_from_slice(&part[..count]);
            if count < part.len() {
                part.drain(..count);
                self.parts.push_front((Duration::ZERO, part));
            }
            Ok(count)
        }
    }

    fn parts(list: &[(u64, &str)], error: Option<std::io::ErrorKind>) -> Parts {
        Parts { parts: list.iter().map(|(ms, text)| (Duration::from_millis(*ms), text.as_bytes().to_vec())).collect(), error }
    }

    /// Reads `reader` as `Buffer::drain_ready` does, with a buffer of `size`, until it says the end or fails, and counts the refusals to wait.
    /// A reader that is still going after ten seconds is told as a failure of kind `TimedOut`, which no test here expects.
    fn read_all(reader: &mut Unblocked, size: usize) -> (Vec<u8>, usize, Option<std::io::ErrorKind>) {
        use std::io::Read as _;
        let (mut got, mut would_block) = (Vec::new(), 0);
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let mut bytes = vec![0u8; size];
        while Instant::now() < until {
            match reader.read(&mut bytes) {
                Ok(0) => return (got, would_block, None),
                Ok(count) => got.extend_from_slice(&bytes[..count]),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    would_block += 1;
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(error) => return (got, would_block, Some(error.kind())),
            }
        }
        (got, would_block, Some(std::io::ErrorKind::TimedOut))
    }

    #[test]
    fn a_reader_that_waits_is_read_without_waiting_and_gives_all_of_it_in_order() {
        let mut reader = Unblocked::new(parts(&[(0, "ab"), (60, "cde"), (0, "f")], None));
        let (got, would_block, failed) = read_all(&mut reader, 4);
        assert_eq!(String::from_utf8(got).unwrap(), "abcdef", "every byte, in the order it came, through a buffer smaller than a part");
        assert!(would_block > 0, "while the source waited a read said so and did not wait with it");
        assert_eq!(failed, None);
        use std::io::Read as _;
        assert_eq!(reader.read(&mut [0u8; 4]).unwrap(), 0, "at its end it goes on saying so");
        assert_eq!(reader.read(&mut [0u8; 4]).unwrap(), 0);
    }

    #[test]
    fn a_read_that_has_nothing_to_give_yet_comes_back_at_once() {
        use std::io::Read as _;
        let mut reader = Unblocked::new(parts(&[(400, "late")], None));
        let begun = Instant::now();
        let error = reader.read(&mut [0u8; 8]).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
        assert!(begun.elapsed() < crate::testkit::slack_below(Duration::from_millis(300), Duration::from_millis(400)), "it did not wait for the source");
    }

    #[test]
    fn a_failure_of_the_source_is_told_once_after_what_came_before_it_and_then_it_is_the_end() {
        let mut reader = Unblocked::new(parts(&[(0, "xy")], Some(std::io::ErrorKind::BrokenPipe)));
        let (got, _, failed) = read_all(&mut reader, 16);
        assert_eq!(got, b"xy");
        assert_eq!(failed, Some(std::io::ErrorKind::BrokenPipe));
        let (more, _, failed) = read_all(&mut reader, 16);
        assert!(more.is_empty() && failed.is_none(), "after the failure it is at its end");
    }

    #[test]
    fn a_source_with_nothing_in_it_is_at_its_end() {
        let mut reader = Unblocked::new(std::io::empty());
        let (got, _, failed) = read_all(&mut reader, 8);
        assert!(got.is_empty() && failed.is_none());
    }

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_string()).collect()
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
    fn a_helper_that_is_the_leader_of_its_group_is_ended_whole_and_says_it_was_a_signal_that_ended_it() {
        use std::os::unix::process::ExitStatusExt as _;
        let mut command = Command::new("/bin/sleep");
        command.arg("30").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        let mut child = own_group(&mut command).spawn().expect("a sleep to start");
        let pid = child.id() as i32;
        // SAFETY: asks for a number and gives nothing away.
        assert_eq!(unsafe { libc::getpgid(pid) }, pid, "it leads a group of its own");
        kill_group(pid);
        let status = child.wait().unwrap();
        assert_eq!(signal_of(&status), Some(libc::SIGKILL));
        assert_eq!(status.signal(), Some(libc::SIGKILL));
        let done = Command::new("/bin/sh").arg("-c").arg("exit 3").status().unwrap();
        assert_eq!((signal_of(&done), done.code()), (None, Some(3)));
    }

    #[cfg(unix)]
    #[test]
    fn a_helper_that_is_the_leader_of_a_session_has_no_terminal_of_ours() {
        let mut command = Command::new("/bin/sleep");
        command.arg("30").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        let mut child = own_session(&mut command).spawn().expect("a sleep to start");
        let pid = child.id() as i32;
        // SAFETY: asks for numbers and gives nothing away.
        let (session, group) = unsafe { (libc::getsid(pid), libc::getpgid(pid)) };
        kill_group(pid);
        let _ = child.wait();
        assert_eq!((session, group), (pid, pid), "it is the leader of a session and of a group, both its own");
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

    #[cfg(windows)]
    #[test]
    fn a_helper_is_ended_whole_by_its_number_on_windows() {
        let mut command = Command::new(crate::os_shell::default_shell());
        command.args(["-NoProfile", "-Command", "Start-Sleep -Seconds 60"]).stdin(std::process::Stdio::null());
        let mut child = own_group(&mut command).spawn().expect("a shell to start");
        kill_group(child.id() as i32);
        let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(20));
        while child.try_wait().unwrap().is_none() {
            assert!(std::time::Instant::now() < until, "it was not ended");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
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
        let ways: [(&str, fn(&Path) -> Command); 6] = [
            ("command", |exe| command(exe)),
            ("quiet", |exe| {
                let mut started = Command::new(exe);
                quiet(&mut started);
                started
            }),
            ("own_group", |exe| {
                let mut started = Command::new(exe);
                own_group(&mut started);
                started
            }),
            ("own_session", |exe| {
                let mut started = Command::new(exe);
                own_session(&mut started);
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
        // What the six are not to be: a child that is started with nothing asked either shares the console of this program or opens a window
        // of its own, so the line that says it differs from theirs whatever the console of this test is.
        assert_ne!(console_of(Command::new(&exe)), own, "the way to tell a console with no window from the others does not tell");
    }
}
