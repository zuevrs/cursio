//! What is running in a pane: the program in the foreground of its pty and
//! the folder it is in. Used to name tabs.
//!
//! macOS asks the system's process API; elsewhere the answer is in `/proc`.

use crate::os_process::Pid;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub fn home() -> Option<PathBuf> {
    #[cfg(any(test, test_support))]
    if let Some(pinned) = TEST_HOME.with(|slot| slot.borrow().clone()) {
        return Some(pinned);
    }
    home_from(crate::os_paths::home_var())
}

/// `home` with what the environment says given. A Unix says what `HOME` says, none where it is not set. A Windows account that has no
/// `USERPROFILE` is given what `os_paths::home_dir` gives (the folder that the logon set, else one that no one can write in), so that the
/// folders of the agents and of Cursio's hooks are not made as a bare `.claude` in whatever folder the program was started in, and the
/// sessions that are listed are not none for want of a home.
pub fn home_from(var: Option<std::ffi::OsString>) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        Some(crate::config::home_of(var))
    }
    #[cfg(not(windows))]
    {
        var.map(PathBuf::from)
    }
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// What `home()` says on this test thread while a `HomePin` is held (none: the `HOME` of the process, as anywhere that is not a test).
    static TEST_HOME: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Holds `home()` of ONE test thread at a folder, and puts back what it said before when it is dropped, also when the test panics.
#[cfg(any(test, test_support))]
pub struct HomePin {
    prev: Option<PathBuf>,
}

#[cfg(any(test, test_support))]
impl Drop for HomePin {
    fn drop(&mut self) {
        let prev = self.prev.take();
        TEST_HOME.with(|slot| *slot.borrow_mut() = prev);
    }
}

#[cfg(all(any(test, test_support), windows))]
std::thread_local! {
    /// How many lists of the programs that run this test thread has had of the system (`windows_list::processes`).
    static LISTS_TAKEN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many lists of the programs that run the calling thread has had of the system so far: what a test of the watch of the panes counts, on the thread that runs it.
#[cfg(all(any(test, test_support), windows))]
pub fn lists_taken_on_this_thread() -> usize {
    LISTS_TAKEN.with(std::cell::Cell::get)
}

/// Whether a `HomePin` is held on this test thread: a window test that took a home of its own before it opened its window keeps it (`probe::lock_window`).
#[cfg(any(test, test_support))]
pub fn home_is_pinned_in_test() -> bool {
    TEST_HOME.with(|slot| slot.borrow().is_some())
}

/// Pins `home()` on this test thread to `folder`. The `HOME` of the process is one for every test that runs at the same time (and a test that
/// changes it changes it for them too), so a test that needs a home of its own takes this and not `set_var` (b644: the palette's list of projects
/// was read from the folders of whoever ran the test).
#[cfg(any(test, test_support))]
pub fn pin_home_in_test(folder: PathBuf) -> HomePin {
    let prev = TEST_HOME.with(|slot| slot.borrow_mut().replace(folder));
    HomePin { prev }
}

/// Whether the name of a program is a shell's. `pwsh` (PowerShell 7) is one on every system, as `bash` is (b2690): people run it on a Mac and a Linux too, and a line typed into it that names an
/// agent is a start as much as one typed into `zsh`. `cmd` and `powershell` are Windows' own, and the names of those, in any case, are shells only there.
pub fn is_shell(name: &str) -> bool {
    let name = name.trim_start_matches('-');
    matches!(
        name,
        "zsh" | "bash" | "fish" | "sh" | "dash" | "ksh" | "tcsh" | "csh" | "nu" | "xonsh" | "elvish" | "login" | "pwsh"
    ) || (cfg!(windows) && ["cmd", "powershell", "pwsh"].iter().any(|shell| name.eq_ignore_ascii_case(shell)))
}

/// What the user would call a program: the command as it was typed, rather
/// than the executable's file name, which for `claude` is a version number
/// and for `codex` is `node`.
#[cfg(unix)]
fn command_name(pid: Pid, fallback: &str) -> String {
    let Some(args) = process_args(pid) else {
        return fallback.to_string();
    };
    friendly_name(&args, fallback)
}

/// How long the name of a program is trusted before its arguments are read again, in case it retitled itself.
const NAME_FRESH: Duration = Duration::from_secs(5);

/// What the last look at the foreground of a pty found. The name a program goes by comes from its arguments (on a
/// Mac the system copies all of its environment along with them), they are the same for as long as the program
/// runs, and a server looks at each of its panes several times a second: reading them again only for another
/// program is what keeps two dozen panes from costing a tenth of a core.
#[derive(Default)]
pub struct Looked {
    pid: Pid,
    /// What the system calls the program: it is another when the process runs another program.
    comm: String,
    name: String,
    at: Option<Instant>,
}

impl Looked {
    /// The name of the program `pid` runs, which `read` finds out only when it is not what was looked at last, or
    /// the last look is old.
    fn name_of(&mut self, pid: Pid, comm: &str, now: Instant, read: impl FnOnce() -> String) -> String {
        let fresh = self.at.is_some_and(|at| now.saturating_duration_since(at) < NAME_FRESH);
        if self.pid != pid || self.comm != comm || !fresh {
            *self = Looked { pid, comm: comm.to_string(), name: read(), at: Some(now) };
        }
        self.name.clone()
    }
}

/// The last part of a path, without the dash that a login shell's name begins with.
fn base(text: &str) -> &str {
    let text = text.trim_start_matches('-');
    crate::os_paths::last_part(text)
}

/// A program that only passes a command through (`sudo kubectl get pods`): what a person means by the pane is the command, so the name,
/// the picture of the tab and the row of the pane's programs are the command's (b542). The table knows what each takes before the
/// command, because `sudo -u postgres psql` is `psql` and not `postgres`; where the words hold an option that it does not know, where
/// the command begins cannot be told, and the pane goes on being called by the wrapper, as it was.
struct Wrapper {
    name: &'static str,
    /// The short options that stand alone, as letters (`-n`, and `-nE` together).
    alone: &'static str,
    /// The short options that take a value, as letters: the next word (`-u root`) or the rest of the same word (`-uroot`).
    valued: &'static str,
    /// The long options that stand alone, and the ones that take a value (`--user root` or `--user=root`).
    long_alone: &'static [&'static str],
    long_valued: &'static [&'static str],
    /// Whether `NAME=value` words may stand between its options and the command (`env FOO=1 make`).
    settings: bool,
}

/// The wrappers, by what each man page says. `mark::programs::WRAPPERS` names the same nine for a name that was typed as a whole line.
const WRAPPERS: &[Wrapper] = &[
    Wrapper {
        name: "sudo",
        // `-h` is the help, or a host after `-l`: not told apart here, so it is not known.
        alone: "AbBEeHiKklnPSsVv",
        valued: "CDgpRrTtUu",
        long_alone: &[
            "askpass", "background", "bell", "edit", "help", "login", "non-interactive", "preserve-env", "preserve-groups",
            "remove-timestamp", "reset-timestamp", "set-home", "shell", "stdin", "validate", "version", "list",
        ],
        long_valued: &["chdir", "chroot", "close-from", "command-timeout", "group", "host", "other-user", "prompt", "role", "type", "user"],
        settings: true,
    },
    Wrapper { name: "doas", alone: "Lns", valued: "Cu", long_alone: &[], long_valued: &[], settings: false },
    // `-S` hands over a whole command line as one word: where it begins is not told here.
    Wrapper {
        name: "env",
        alone: "0iv",
        valued: "CPu",
        long_alone: &["ignore-environment", "null", "debug"],
        long_valued: &["chdir", "unset"],
        settings: true,
    },
    // `nice -10 make` and `nice -n 10 make`: the digits are an option of their own.
    Wrapper { name: "nice", alone: "0123456789", valued: "n", long_alone: &[], long_valued: &["adjustment"], settings: false },
    Wrapper { name: "nohup", alone: "", valued: "", long_alone: &[], long_valued: &[], settings: false },
    Wrapper { name: "caffeinate", alone: "dimsu", valued: "tw", long_alone: &[], long_valued: &[], settings: false },
    Wrapper {
        name: "time",
        alone: "alhpvq",
        valued: "fo",
        long_alone: &["append", "verbose", "portability", "quiet"],
        long_valued: &["format", "output"],
        settings: false,
    },
    // `command -v` only asks where a program is, and is not known: nothing runs.
    Wrapper { name: "command", alone: "p", valued: "", long_alone: &[], long_valued: &[], settings: false },
    Wrapper { name: "exec", alone: "cl", valued: "a", long_alone: &[], long_valued: &[], settings: false },
];

/// How many wrappers one in front of the other are looked through (`sudo env FOO=1 nice make`); a line of more is called by the one it stopped at.
const WRAPPERS_DEEP: usize = 8;

/// A `NAME=value` word that stands before a command.
fn is_setting(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_'))
}

/// The words after a wrapper's own name, from the command it runs on. `None` when an option stands in front of the command that the wrapper's
/// row does not know (a value that is taken for the command would name the pane wrongly); the empty list when no command follows
/// (`sudo -i`, `sudo -v`).
fn command_after<'a>(wrapper: &Wrapper, words: &'a [String]) -> Option<&'a [String]> {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        at += 1;
        if word == "--" {
            return Some(words.get(at..).unwrap_or_default());
        }
        if let Some(long) = word.strip_prefix("--") {
            let (name, joined) = long.split_once('=').map_or((long, false), |(name, _)| (name, true));
            if wrapper.long_valued.contains(&name) {
                // `--user root` takes the next word; `--user=root` has its value in the same one.
                at += usize::from(!joined);
            } else if !wrapper.long_alone.contains(&name) {
                return None;
            }
        } else if let Some(short) = word.strip_prefix('-') {
            // A lone dash is no option and no command.
            if short.is_empty() {
                return None;
            }
            let mut letters = short.chars();
            while let Some(letter) = letters.next() {
                if wrapper.valued.contains(letter) {
                    // The rest of the word is the value; at the end of the word the next word is.
                    at += usize::from(letters.as_str().is_empty());
                    break;
                }
                if !wrapper.alone.contains(letter) {
                    return None;
                }
            }
        } else if !(wrapper.settings && is_setting(word)) {
            return Some(&words[at - 1..]);
        }
    }
    Some(&[])
}

/// What a line of arguments runs when the wrappers at its front are taken off, as far as they can be told (see `Wrapper`). With nothing after a
/// wrapper, or an option of it that is not known, the line stays as it is.
fn through_wrappers(args: &[String]) -> &[String] {
    let mut rest = args;
    for _ in 0..WRAPPERS_DEEP {
        let Some(wrapper) = rest.first().and_then(|word| WRAPPERS.iter().find(|wrapper| wrapper.name == base(word))) else { break };
        match command_after(wrapper, &rest[1..]) {
            Some(command) if !command.is_empty() => rest = command,
            _ => break,
        }
    }
    rest
}

/// The name a person calls the program that `args` started by: the command as it was typed, the script that an interpreter runs, and the command
/// that a wrapper in front passes through (`sudo kubectl get pods` is `kubectl`); `fallback` when the arguments say nothing.
pub fn friendly_name(args: &[String], fallback: &str) -> String {
    let args = through_wrappers(args);
    let Some(first) = args.first().map(|arg| base(arg)).filter(|name| !name.is_empty()) else {
        return fallback.to_string();
    };
    // A Cursio that a Mac Computer runs through its link, `~/.cursio/bin/current`, is that link in its arguments (`current_exe` does not follow
    // it there), and the last part of the path is a name that says nothing: it is Cursio, as `cursio` is where the file has that name. The
    // places that are given only this name (`control::is_thread_program`) cannot ask the path again, so it is told here, while there is one.
    if first == "current" && crate::remote_update::is_cursio_path(args[0].trim_start_matches('-')) {
        return "cursio".to_string();
    }
    // The Python that comes with the command line tools is `Python`.
    let lowered = first.to_ascii_lowercase();
    let interpreter = matches!(
        lowered.as_str(),
        "node" | "nodejs" | "bun" | "deno" | "ruby" | "perl" | "java" | "npx" | "uv"
    ) || lowered.starts_with("python");
    if interpreter {
        // `node /usr/local/bin/codex --flag`: the script is the name.
        let mut rest = args.iter().skip(1);
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                // Code given on the command line has no name of its own, unless a card knows the launcher it comes from (Hermes Agent's: `vendors::named_by_inline_code`).
                "-c" | "-e" | "-p" | "--eval" | "--print" => {
                    if let Some(name) = rest.next().and_then(|code| crate::vendors::named_by_inline_code(code)) {
                        return name.to_string();
                    }
                    break;
                }
                "-m" => {
                    if let Some(module) = rest.next().filter(|module| !module.is_empty()) {
                        return module.clone();
                    }
                    break;
                }
                flag if flag.starts_with('-') => {}
                script => {
                    let script = base(script);
                    if !script.is_empty() {
                        return script.to_string();
                    }
                }
            }
        }
    }
    first.to_string()
}

/// The arguments a process was started with (`/proc/<pid>/cmdline`).
#[cfg(all(unix, not(target_os = "macos")))]
pub fn process_args(pid: Pid) -> Option<Vec<String>> {
    let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let mut args: Vec<String> = raw
        .split(|byte| *byte == 0)
        .map(|arg| String::from_utf8_lossy(arg).into_owned())
        .collect();
    // The last argument ends with a NUL too.
    if args.last().is_some_and(String::is_empty) {
        args.pop();
    }
    (!args.is_empty()).then_some(args)
}

/// The arguments a process was started with (`KERN_PROCARGS2`).
#[cfg(target_os = "macos")]
pub fn process_args(pid: Pid) -> Option<Vec<String>> {
    read_args_again(|| args_buffer(pid))
}

/// The arguments of another process are read on Windows from its process block (`NtQueryInformationProcess`, M4); until then they cannot be told,
/// which is `None`, and a program is named by what the system calls it.
#[cfg(windows)]
pub fn process_args(pid: Pid) -> Option<Vec<String>> {
    let _ = pid;
    None
}

/// The number of every program that runs on this computer, as the system lists them (those of other people are listed too; what is asked of one is refused for them).
#[cfg(target_os = "macos")]
pub fn all_pids() -> Vec<i32> {
    // SAFETY: a call with no buffer only says how many programs there are.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    // Room for a few that start while the list is read.
    let mut pids = vec![0i32; count as usize + 64];
    // SAFETY: the buffer is as large as the size that is passed with it.
    let filled = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * std::mem::size_of::<i32>()) as i32) };
    pids.truncate(filled.max(0) as usize);
    pids.retain(|pid| *pid > 0);
    pids
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn all_pids() -> Vec<i32> {
    let Ok(listing) = std::fs::read_dir("/proc") else { return Vec::new() };
    listing.filter_map(Result::ok).filter_map(|entry| entry.file_name().to_str()?.parse::<i32>().ok()).filter(|pid| *pid > 0).collect()
}

/// How many times the arguments of a process are read when the kernel refuses for a moment.
#[cfg(any(target_os = "macos", any(test, test_support)))]
#[cfg(unix)]
const ARGS_TRIES: usize = 3;

/// The kernel answers `EIO` (and now and then `EAGAIN`) to a read of the arguments of a process whose memory it is copying at that moment, as a
/// `fork` in another thread of that process does: a program that reads its own arguments while another of its threads forks was refused once in
/// about twenty thousand reads (`the_foreground_process_of_this_process_can_be_read`, once in twenty runs of the unit tests, beside tests that
/// start programs), and the next read is answered. So a read that was refused for that is made again, a few times; any other refusal (`EINVAL`:
/// the process is gone) is the answer at once.
#[cfg(any(target_os = "macos", any(test, test_support)))]
#[cfg(unix)]
fn read_args_again(mut read: impl FnMut() -> Result<Vec<u8>, i32>) -> Option<Vec<String>> {
    for _ in 0..ARGS_TRIES {
        match read() {
            Ok(buffer) => return parse_args(&buffer),
            Err(code) if code == libc::EIO || code == libc::EAGAIN || code == libc::EINTR => std::thread::yield_now(),
            Err(_) => return None,
        }
    }
    None
}

/// What `KERN_PROCARGS2` gives for a process, or the `errno` of the call that was refused (`EINVAL` for an answer too short to be arguments).
#[cfg(target_os = "macos")]
fn args_buffer(pid: Pid) -> Result<Vec<u8>, i32> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    let refused = || std::io::Error::last_os_error().raw_os_error().unwrap_or(libc::EINVAL);
    // SAFETY: the first call only asks for the size; the second fills a
    // buffer of that size. Both fail cleanly for a process that is gone.
    unsafe {
        if libc::sysctl(mib.as_mut_ptr(), 3, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0 {
            return Err(refused());
        }
        if size < 8 {
            return Err(libc::EINVAL);
        }
        let mut buffer = vec![0_u8; size];
        if libc::sysctl(
            mib.as_mut_ptr(),
            3,
            buffer.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        ) != 0
        {
            return Err(refused());
        }
        buffer.truncate(size);
        Ok(buffer)
    }
}

/// Layout: argc, the executable's path, padding NULs, then argc arguments.
#[cfg(any(target_os = "macos", any(test, test_support)))]
pub fn parse_args(buffer: &[u8]) -> Option<Vec<String>> {
    let argc = i32::from_ne_bytes(buffer.get(..4)?.try_into().ok()?);
    let mut at = 4;
    while at < buffer.len() && buffer[at] != 0 {
        at += 1;
    }
    while at < buffer.len() && buffer[at] == 0 {
        at += 1;
    }
    let mut args = Vec::new();
    for _ in 0..argc.max(0) {
        let start = at;
        while at < buffer.len() && buffer[at] != 0 {
            at += 1;
        }
        args.push(String::from_utf8_lossy(&buffer[start..at]).into_owned());
        at += 1;
        if at > buffer.len() {
            break;
        }
    }
    Some(args)
}

/// The process group in the foreground of the pty: that of the shell when
/// nothing else is running in it.
#[cfg(unix)]
pub fn foreground_group(master_fd: i32) -> Option<i32> {
    // SAFETY: a plain system call on a descriptor the caller keeps open; a
    // stale descriptor just makes it fail.
    let group = unsafe { libc::tcgetpgrp(master_fd) };
    (group > 0).then_some(group)
}

/// A Windows console has no foreground group: the program in front is the deepest one under the pane's program (`front_of`), which is that program
/// itself while it has none, and what the caller hands in for a descriptor is its number (a pane has no descriptor there, `server::terminal_fd`).
/// `None` for a number that no program has.
#[cfg(windows)]
pub fn foreground_group(shell: i32) -> Option<i32> {
    let rows = windows_list::processes();
    let front = front_of(u32::try_from(shell).ok()?, &rows, windows_list::started)?;
    i32::try_from(front.pid).ok()
}

/// The folder that the process `pid` works in, as the system tells it: none for a process that is gone or is not ours, and for a number that no process
/// has (`fix181_agents_by_hand`, t5: the server asks it of a pane's shell while an agent is in front, and `foreground` of the program in front).
#[cfg(target_os = "macos")]
pub fn cwd_of(pid: i32) -> Option<PathBuf> {
    if pid <= 0 {
        return None;
    }
    // SAFETY: a zero-initialised `proc_vnodepathinfo` passed with its exact size to `libproc`; a process that is gone makes the call fail.
    unsafe {
        let mut info: libc::proc_vnodepathinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_vnodepathinfo>() as i32;
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, (&raw mut info).cast(), size);
        (got == size)
            .then(|| {
                let bytes: Vec<u8> = info.pvi_cdir.vip_path.iter().flatten().map(|&c| c as u8).take_while(|&c| c != 0).collect();
                PathBuf::from(String::from_utf8_lossy(&bytes).into_owned())
            })
            .filter(|path| !path.as_os_str().is_empty())
    }
}

/// The folder that the process `pid` works in (`/proc/<pid>/cwd`): none for a process that is gone or is not ours, and for a number that no process has.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn cwd_of(pid: i32) -> Option<PathBuf> {
    if pid <= 0 {
        return None;
    }
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok().filter(|path| !path.as_os_str().is_empty())
}

/// The folder that the process `pid` works in, as the block of the process says it (`windows_cwd`): none for a process that is gone or that this one may not read.
#[cfg(windows)]
pub fn cwd_of(pid: i32) -> Option<PathBuf> {
    windows_cwd::of(u32::try_from(pid).ok()?)
}

/// The command line of every program that runs and that this one may read, as the block of each says it (`windows_cwd::command_line_of`: one text for each, as Windows keeps them). It is
/// the Windows way to ask what a Unix asks with `process_args` for each program, and `adapters_prune` reads the folders of the adapters out of it. None where the list of programs cannot be
/// had, and where this program's own line cannot be read: its own is always there to be read, so a block that gives none is not laid out as it is read here, and no other line of it can
/// be trusted to say that a program does NOT run from a folder.
#[cfg(windows)]
pub fn command_lines() -> Option<Vec<String>> {
    let rows = windows_list::processes();
    let own = std::process::id();
    if !rows.iter().any(|row| row.pid == own) || windows_cwd::command_line_of(own).is_none() {
        return None;
    }
    Some(rows.iter().filter_map(|row| windows_cwd::command_line_of(row.pid)).collect())
}

/// Where the folder and the command line of a program of Windows are read from.
#[cfg(windows)]
mod windows_cwd;

/// The name and working directory of the pty's foreground process. `last` is what the look before this one found of
/// the same pty (see `Looked`).
#[cfg(all(unix, not(target_os = "macos")))]
pub fn foreground(master_fd: i32, last: &mut Looked) -> Option<(String, Option<PathBuf>)> {
    // SAFETY: a plain system call on a descriptor the caller keeps open; a
    // stale descriptor just makes it fail.
    let pid = unsafe { libc::tcgetpgrp(master_fd) };
    if pid <= 0 {
        return None;
    }
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let comm = comm.trim_end();
    let name = last.name_of(pid, comm, Instant::now(), || command_name(pid, comm));
    Some((name, cwd_of(pid)))
}

/// The name and working directory of the pty's foreground process. `last` is what the look before this one found of
/// the same pty (see `Looked`).
#[cfg(target_os = "macos")]
pub fn foreground(master_fd: i32, last: &mut Looked) -> Option<(String, Option<PathBuf>)> {
    // SAFETY: plain system calls on a descriptor the caller keeps open; a
    // stale descriptor just makes them fail.
    unsafe {
        let pid = libc::tcgetpgrp(master_fd);
        if pid <= 0 {
            return None;
        }

        let mut name = [0_u8; 256];
        let len = libc::proc_name(pid, name.as_mut_ptr().cast(), name.len() as u32);
        if len <= 0 {
            return None;
        }
        let comm = String::from_utf8_lossy(&name[..len as usize]).into_owned();
        let name = last.name_of(pid, &comm, Instant::now(), || command_name(pid, &comm));
        Some((name, cwd_of(pid)))
    }
}

/// What runs in front of a Windows pane: the deepest program under the pane's own (`front_of`), by the name of its file with no `.exe`
/// (`program_name`), which a tab and the rail say. The folder is not told here (a shell says its own, `marks`, and the one that says none is asked
/// for its folder by the server, `cwd_of`). `shell` is the number of the pane's program, in the place of the descriptor of a Unix; `None` for a number that no program has.
/// Only the tests ask it alone: the server asks through `Listed::front`.
#[cfg(all(windows, any(test, test_support)))]
pub fn foreground(shell: i32, last: &mut Looked) -> Option<(String, Option<PathBuf>)> {
    let rows = windows_list::processes();
    let front = front_of(u32::try_from(shell).ok()?, &rows, windows_list::started)?;
    let name = last.name_of(Pid::try_from(front.pid).ok()?, &front.exe, Instant::now(), || program_name(&front.exe));
    Some((name, None))
}

/// What one look at the program in front of a pane finds (`Listed::front`).
pub struct Front {
    /// The name of the program, as `foreground` tells it.
    pub name: String,
    /// Its folder, where the look tells one (a Windows does not: a shell says its own).
    pub cwd: Option<PathBuf>,
    /// The one number that tells the program in front from the next one that takes its place, where the same look finds it: a Windows takes it out of the list that the look read, and asking again would read the
    /// list again. It is the pane's own program while nothing else runs under it, and otherwise the command that the pane's own program started and the program in front runs under (`job_of`; the program in front
    /// itself changes with what the command starts and ends below it). A Unix says `None` here and asks its terminal when it wants the group (`foreground_group`), which is one system call.
    pub group: Option<i32>,
}

/// The list of the programs that run, taken once for a tick of the watch of the panes (`server::watch_panes`) and used by the look at every pane in that tick. A Windows has no
/// terminal to ask which program is in front: each look reads the list of every program on the computer, which is milliseconds of the processor on a computer that runs three
/// hundred programs and more on one that runs more, and a look at each of ten panes, twice, at every tick, was twenty of those a tick for panes that did nothing. A Unix asks its
/// terminal, and what this holds there is nothing.
///
/// The same goes for a look at a tree of programs (`running::scan`, what an agent left running): a Windows says what a program started, who started it and what it is only by that
/// list, so a walk down a tree of seven programs, and then two questions for each program found, read the list of every program on the computer seven times and fourteen more. One
/// look takes one `Listed` and asks it all. A Unix asks the system for each, and the questions are the same. A test counts the places that read the list at all
/// (`list_once_tests::READS_THE_LIST`), so that a new one is asked whether it reads for a whole look or for each item of one.
#[derive(Default)]
pub struct Listed {
    #[cfg(any(windows, any(test, test_support)))]
    rows: Option<Vec<Row>>,
}

impl Listed {
    /// What `foreground` finds in front of the pane whose program is `shell`, and the group in front with it, from the list of this tick (read now if no look of the tick has read it).
    #[cfg(windows)]
    pub fn front(&mut self, shell: i32, last: &mut Looked) -> Option<Front> {
        self.front_in(windows_list::processes, windows_list::started, shell, last)
    }

    /// What `foreground` finds in front of the pane whose terminal is `master_fd`.
    #[cfg(unix)]
    pub fn front(&mut self, master_fd: i32, last: &mut Looked) -> Option<Front> {
        let (name, cwd) = foreground(master_fd, last)?;
        Some(Front { name, cwd, group: None })
    }

    /// The look of a Windows, over the way the list is read (`take`, called at most once for this value) and the way a program's start is told, so that a test says both.
    #[cfg(any(windows, any(test, test_support)))]
    fn front_in(&mut self, take: impl FnOnce() -> Vec<Row>, started: impl Fn(u32) -> Option<u64>, shell: i32, last: &mut Looked) -> Option<Front> {
        let root = u32::try_from(shell).ok()?;
        let rows: &[Row] = self.rows.get_or_insert_with(take);
        let front = front_of(root, rows, started)?;
        let name = last.name_of(Pid::try_from(front.pid).ok()?, &front.exe, Instant::now(), || program_name(&front.exe));
        Some(Front { name, cwd: None, group: i32::try_from(job_of(root, rows, front)).ok() })
    }

    /// The programs under `root` (`child_tree`), asked of this list: it is read now if nothing has read it, and is not read again for the next question.
    pub fn child_tree(&mut self, root: Pid) -> Vec<u32> {
        if root <= 0 {
            return Vec::new();
        }
        self.tree(root).into_iter().skip(1).filter_map(|pid| u32::try_from(pid).ok()).collect()
    }

    /// The program that started `pid` (`parent_of`), asked of this list.
    pub fn parent_of(&mut self, pid: Pid) -> Option<Pid> {
        #[cfg(windows)]
        {
            self.parent_in(windows_list::processes, windows_list::started, pid)
        }
        #[cfg(unix)]
        {
            parent_of(pid)
        }
    }

    /// What the program `pid` is called (`comm_of`), asked of this list.
    pub fn comm_of(&mut self, pid: Pid) -> Option<String> {
        #[cfg(windows)]
        {
            self.comm_in(windows_list::processes, pid)
        }
        #[cfg(unix)]
        {
            comm_of(pid)
        }
    }

    /// The programs of the group `group` (`group_members`), asked of this list where a console host is to be told from a program. A group that nobody holds takes no list.
    pub fn group_members(&mut self, group: Pid) -> Vec<Pid> {
        #[cfg(windows)]
        {
            if group <= 0 {
                return Vec::new();
            }
            let members = crate::os_process::held_group_members(group);
            self.group_in(windows_list::processes, members)
        }
        #[cfg(unix)]
        {
            group_members(group)
        }
    }

    /// `root` and what runs under it, nearest first (`tree_of`): a Windows walks it in this list, a Unix asks the system for the children of each program.
    fn tree(&mut self, root: Pid) -> Vec<Pid> {
        #[cfg(windows)]
        {
            self.tree_in(windows_list::processes, root)
        }
        #[cfg(unix)]
        {
            tree_of(root, children_of)
        }
    }

    /// `tree` over the way the list is read (`take`, called at most once for this value), so that a test says it.
    #[cfg(any(windows, any(test, test_support)))]
    fn tree_in(&mut self, take: impl FnOnce() -> Vec<Row>, root: Pid) -> Vec<Pid> {
        let rows: &[Row] = self.rows.get_or_insert_with(take);
        tree_of(root, |pid| children_in(rows, pid))
    }

    /// The program that started `pid`, as the list says it: none for a number that is in no list. A number is given to another program when one ends, so a parent that began AFTER
    /// its child is not the program that started it (its number was taken since): none then. Where the time of either cannot be asked (a program of another user), the list is
    /// believed. Over the way the list is read and the way a program's start is told (`started`).
    #[cfg(any(windows, any(test, test_support)))]
    fn parent_in(&mut self, take: impl FnOnce() -> Vec<Row>, started: impl Fn(u32) -> Option<u64>, pid: Pid) -> Option<Pid> {
        let pid = u32::try_from(pid).ok().filter(|pid| *pid > 0)?;
        let parent = self.rows.get_or_insert_with(take).iter().find(|row| row.pid == pid)?.parent;
        if parent == 0 || parent == pid {
            return None;
        }
        if let (Some(child_began), Some(parent_began)) = (started(pid), started(parent))
            && parent_began > child_began
        {
            return None;
        }
        Pid::try_from(parent).ok()
    }

    /// What the list calls the program `pid` runs, as a person says it (`program_name`): none for a number that is in no list.
    #[cfg(any(windows, any(test, test_support)))]
    fn comm_in(&mut self, take: impl FnOnce() -> Vec<Row>, pid: Pid) -> Option<String> {
        let pid = u32::try_from(pid).ok().filter(|pid| *pid > 0)?;
        self.rows.get_or_insert_with(take).iter().find(|row| row.pid == pid).map(|row| program_name(&row.exe))
    }

    /// The programs among `members` (what the job that holds a group has) that are no console host, which the system started beside a program and nobody runs. No members
    /// take no list.
    #[cfg(any(windows, any(test, test_support)))]
    fn group_in(&mut self, take: impl FnOnce() -> Vec<Row>, members: Vec<Pid>) -> Vec<Pid> {
        if members.is_empty() {
            return members;
        }
        let rows: &[Row] = self.rows.get_or_insert_with(take);
        let is_host = |pid: u32| rows.iter().any(|row| row.pid == pid && is_console_host(&row.exe));
        members.into_iter().filter(|member| u32::try_from(*member).is_ok_and(|pid| !is_host(pid))).take(TREE_MOST).collect()
    }
}

/// What a program started, as the list `rows` says it: the programs whose parent it is.
#[cfg(any(windows, any(test, test_support)))]
fn children_in(rows: &[Row], pid: Pid) -> Vec<Pid> {
    let Ok(parent) = u32::try_from(pid) else { return Vec::new() };
    rows.iter().filter(|row| row.parent == parent && row.pid != parent).filter_map(|row| Pid::try_from(row.pid).ok()).collect()
}

/// One program of the list that Windows gives of the programs that run: its number, the number of the program that started it, and the name of
/// its file.
#[cfg(any(windows, any(test, test_support)))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    pid: u32,
    parent: u32,
    exe: String,
}

/// A console host, which a program that a pane runs may have beside it and which nobody runs: it is no program in front.
#[cfg(any(windows, any(test, test_support)))]
fn is_console_host(exe: &str) -> bool {
    exe.eq_ignore_ascii_case("conhost.exe") || exe.eq_ignore_ascii_case("OpenConsole.exe")
}

/// Cursio's own program, by the name of its file (`cursio.exe`, a path or not).
#[cfg(any(windows, any(test, test_support)))]
fn is_cursio(exe: &str) -> bool {
    program_name(exe).eq_ignore_ascii_case("cursio")
}

/// The program in front of a pane whose own program is `root`: the deepest of what runs under it (`TREE_DEEP` generations at most, a console host
/// not counted), `root` itself where nothing does, and of two that are as deep the one that began first (`started` says when, in the system's own
/// count; one that cannot be told is the last). A console has no foreground to ask for: a program that runs under a pane and is not at its end
/// (what a tool of an agent started for a moment) is told of while it runs. What `cursio` starts is not looked under: it is a Thread's agent and what the
/// agent runs, and on a Unix none of it is in front of the pane, for the agent has a group of its own and the foreground is the group of `cursio`. A pane
/// that is said to have a shell in front while a Thread runs a command in one is a pane whose Thread is said to have ended. `None` where `root` is not in the list, and for 0, which is
/// the number of the system's idle process (the programs that the system starts are under it) and of a pane that has no program.
#[cfg(any(windows, any(test, test_support)))]
fn front_of(root: u32, rows: &[Row], started: impl Fn(u32) -> Option<u64>) -> Option<&Row> {
    if root == 0 {
        return None;
    }
    let mut deepest = vec![rows.iter().find(|row| row.pid == root)?];
    let mut seen = vec![root];
    for _ in 0..TREE_DEEP {
        let mut next: Vec<&Row> = Vec::new();
        for above in deepest.iter().filter(|above| !is_cursio(&above.exe)) {
            for row in rows.iter().filter(|row| row.parent == above.pid && !is_console_host(&row.exe)) {
                if seen.len() < TREE_MOST && !seen.contains(&row.pid) {
                    seen.push(row.pid);
                    next.push(row);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        deepest = next;
    }
    if deepest.len() == 1 {
        return deepest.pop();
    }
    deepest.into_iter().min_by_key(|row| (started(row.pid).unwrap_or(u64::MAX), row.pid))
}

/// The command that the pane's own program (`root`) was given, which `front`, the program in front of the pane, is or runs under: the program of the first generation under `root` that `front` comes down from. A
/// Windows console has no group to tell a command by, and the program in front is the deepest one, which is another each time what the command runs below it begins or ends (a build starts and ends compilers all the
/// while, and of two that are as deep the one that began first is in front); the command is the same program for as long as it runs. `root` itself where nothing runs under it, and `front` where the way up from it
/// does not reach `root` within the generations that `front_of` looks at (a list that changed between two reads).
#[cfg(any(windows, any(test, test_support)))]
fn job_of(root: u32, rows: &[Row], front: &Row) -> u32 {
    let mut at = front;
    for _ in 0..=TREE_DEEP {
        if at.pid == root || at.parent == root {
            return at.pid;
        }
        let Some(up) = rows.iter().find(|row| row.pid == at.parent) else { break };
        at = up;
    }
    front.pid
}

/// What a tab and the rail call a program of Windows: the name of its file, with no folder in front (a path says it with either slash) and no
/// ending that makes it a program (`ping.exe` is `ping`; `.com`, `.cmd` and `.bat` go the same way), the letters as the file has them, except that a
/// name that is all capitals (the system lists its own programs so, `PING.EXE`) is told as a person types it, in small ones.
#[cfg(any(windows, any(test, test_support)))]
pub fn program_name(exe: &str) -> String {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    let name = [".exe", ".com", ".cmd", ".bat"]
        .iter()
        .find_map(|ending| {
            let at = file.len().checked_sub(ending.len()).filter(|at| *at > 0)?;
            file.get(at..).filter(|tail| tail.eq_ignore_ascii_case(ending)).map(|_| &file[..at])
        })
        .unwrap_or(file);
    if name.chars().any(char::is_uppercase) && !name.chars().any(char::is_lowercase) { name.to_lowercase() } else { name.to_string() }
}

/// Every program that runs, as the system lists them at this moment: its number, the number of the program that started it, and its name as a person calls it
/// (`program_name`). A hook that runs outside a pane looks for its agent among the programs above it in this list (`outside::processes`).
#[cfg(windows)]
pub fn program_list() -> Vec<(u32, u32, String)> {
    windows_list::processes().into_iter().map(|row| (row.pid, row.parent, program_name(&row.exe))).collect()
}

/// What the program `pid` holds in memory (bytes) and the processor time it has used (milliseconds), by what Windows says of it now; none for one that is gone or that this one may
/// not ask. The numbers of a pane's list of programs (`project::pane_process_stats`).
#[cfg(windows)]
pub fn program_usage(pid: u32) -> Option<(u64, u64)> {
    windows_list::usage(pid)
}

/// What Windows is asked of the programs, by what `kernel32` declares: a snapshot of the list of them (`CreateToolhelp32Snapshot`), and when one began.
#[cfg(windows)]
mod windows_list {
    use super::Row;
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    /// `TH32CS_SNAPPROCESS`: the snapshot is of the programs.
    const SNAPSHOT_OF_PROGRAMS: u32 = 0x2;
    /// `PROCESS_QUERY_LIMITED_INFORMATION`: the right to ask when a program began, which a program of another user gives too.
    const QUERY_LIMITED: u32 = 0x0000_1000;

    /// `PROCESSENTRY32W`.
    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        id: u32,
        heap: usize,
        module: u32,
        threads: u32,
        parent: u32,
        priority: i32,
        flags: u32,
        exe: [u16; 260],
    }

    /// `FILETIME`.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Time {
        low: u32,
        high: u32,
    }

    /// `PROCESS_MEMORY_COUNTERS`: what a program holds in memory, which `K32GetProcessMemoryInfo` fills in.
    #[repr(C)]
    struct Counters {
        size: u32,
        faults: u32,
        peak_working_set: usize,
        working_set: usize,
        peak_paged_pool: usize,
        paged_pool: usize,
        peak_non_paged_pool: usize,
        non_paged_pool: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut Entry) -> i32;
        fn OpenProcess(access: u32, inherit: i32, id: u32) -> *mut c_void;
        fn GetProcessTimes(process: *mut c_void, created: *mut Time, ended: *mut Time, kernel: *mut Time, user: *mut Time) -> i32;
        fn GetSystemTimeAsFileTime(time: *mut Time);
        fn K32GetProcessMemoryInfo(process: *mut c_void, counters: *mut Counters, size: u32) -> i32;
    }

    /// What the program `pid` holds in memory (its working set, in bytes) and the processor time it has used (user and kernel, in milliseconds), as the system says it now: none
    /// for a program that is gone or that this one may not ask. What one of the two cannot be told is 0 and the other is still told.
    pub fn usage(pid: u32) -> Option<(u64, u64)> {
        if pid == 0 {
            return None;
        }
        // SAFETY: a number and the least right that can be asked for.
        let handle = unsafe { OpenProcess(QUERY_LIMITED, 0, pid) };
        if handle.is_null() {
            return None;
        }
        // SAFETY: the handle was just opened and nothing else owns it.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        // SAFETY: all-zero is a valid `Counters`.
        let mut counters: Counters = unsafe { std::mem::zeroed() };
        counters.size = std::mem::size_of::<Counters>() as u32;
        // SAFETY: the handle is open for the call and `counters` has the size that it says.
        let held = unsafe { K32GetProcessMemoryInfo(handle.as_raw_handle(), &mut counters, counters.size) } != 0;
        let (mut created, mut ended, mut kernel, mut user) = (Time::default(), Time::default(), Time::default(), Time::default());
        // SAFETY: the handle is open for the call and the four times are values of ours.
        let timed = unsafe { GetProcessTimes(handle.as_raw_handle(), &mut created, &mut ended, &mut kernel, &mut user) } != 0;
        if !held && !timed {
            return None;
        }
        let ticks = |time: Time| (u64::from(time.high) << 32) | u64::from(time.low);
        Some((if held { counters.working_set as u64 } else { 0 }, if timed { (ticks(kernel) + ticks(user)) / 10_000 } else { 0 }))
    }

    /// What the system's clock says now, in the ticks that `started` gives (100 ns since 1601-01-01), which is the clock that says when a program began.
    pub fn now() -> u64 {
        let mut time = Time::default();
        // SAFETY: a value of ours that the call writes.
        unsafe { GetSystemTimeAsFileTime(&mut time) };
        (u64::from(time.high) << 32) | u64::from(time.low)
    }

    /// Every program that runs, as the system lists them now: none where the list cannot be had.
    pub fn processes() -> Vec<Row> {
        #[cfg(any(test, test_support))]
        super::LISTS_TAKEN.with(|taken| taken.set(taken.get() + 1));
        // SAFETY: a flag and a zero, which asks for the list of every program.
        let snapshot = unsafe { CreateToolhelp32Snapshot(SNAPSHOT_OF_PROGRAMS, 0) };
        if snapshot.is_null() || snapshot as isize == -1 {
            return Vec::new();
        }
        // SAFETY: the handle was just made and nothing else owns it, so it is closed when this goes.
        let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
        // SAFETY: all-zero is a valid `Entry`.
        let mut entry: Entry = unsafe { std::mem::zeroed() };
        entry.size = std::mem::size_of::<Entry>() as u32;
        let mut rows = Vec::new();
        // SAFETY: the snapshot is open for the call and `entry` has the size that it says.
        let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } != 0;
        while more {
            let length = entry.exe.iter().position(|&unit| unit == 0).unwrap_or(entry.exe.len());
            rows.push(Row { pid: entry.id, parent: entry.parent, exe: String::from_utf16_lossy(&entry.exe[..length]) });
            // SAFETY: as above.
            more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } != 0;
        }
        rows
    }

    /// When the program `pid` began, as the system counts it (ticks of 100 ns): none for one that is gone or that this one may not ask.
    pub fn started(pid: u32) -> Option<u64> {
        // SAFETY: a number and the least right that can be asked for.
        let handle = unsafe { OpenProcess(QUERY_LIMITED, 0, pid) };
        if handle.is_null() {
            return None;
        }
        // SAFETY: the handle was just opened and nothing else owns it.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        began(handle.as_raw_handle())
    }

    /// When the program that `handle` is open on began, in the ticks of `started`: none where the system will not say. The handle is the caller's, open for the call.
    pub fn began(handle: *mut c_void) -> Option<u64> {
        let (mut created, mut ended, mut kernel, mut user) = (Time::default(), Time::default(), Time::default(), Time::default());
        // SAFETY: the handle is open for the call and the four times are values of ours.
        let told = unsafe { GetProcessTimes(handle, &mut created, &mut ended, &mut kernel, &mut user) };
        (told != 0).then(|| (u64::from(created.high) << 32) | u64::from(created.low))
    }
}

/// When the program that `handle` (open with the right to ask after it, and open for the call) is open on began, in the ticks of 100 ns that `windows_list::started`
/// gives by number. A number can be given to another program the moment after it is looked at, and a handle cannot: what is told of the one is told of the
/// program that the handle is open on.
#[cfg(windows)]
pub fn began_by_handle(handle: std::os::windows::io::RawHandle) -> Option<u64> {
    windows_list::began(handle)
}

// ---- what runs under a program, for the list of what an agent left running (`running`) -------------------------------------

/// What the system says of the process `pid` that the lists of `running` need: the process that started it, and when it began. A process that has ended and that its parent has not yet taken is
/// left out, as one that is gone: the system tells such a one only when it is asked for it (`bsd_info_of`).
#[cfg(target_os = "macos")]
fn bsd_info(pid: Pid) -> Option<libc::proc_bsdinfo> {
    bsd_info_of(pid, false)
}

/// `bsd_info`, and with `held` a process that has ended and is listed still, as its parent has not taken its end: `proc_pidinfo` tells such a one only when its third argument is 1, and
/// otherwise answers as it does for a number that is nobody's.
#[cfg(target_os = "macos")]
fn bsd_info_of(pid: Pid, held: bool) -> Option<libc::proc_bsdinfo> {
    if pid <= 0 {
        return None;
    }
    // SAFETY: a zero-initialised `proc_bsdinfo` passed with its exact size to `libproc`; a process that is gone makes the call fail.
    unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, u64::from(held), (&raw mut info).cast(), size);
        (got == size).then_some(info)
    }
}

/// The process that started `pid`, as the system says it now: none for a process that is gone or is not ours to ask after.
#[cfg(target_os = "macos")]
pub fn parent_of(pid: Pid) -> Option<Pid> {
    bsd_info(pid).map(|info| info.pbi_ppid as Pid)
}

/// The process group that the process `pid` is in, as the system says it now: the number of the process that leads it. None for a process that is gone or is not
/// ours to ask after. The groups of what runs under an agent tell its own commands from the agent's own group (`acp::engine::command_groups`).
#[cfg(target_os = "macos")]
pub fn group_of(pid: Pid) -> Option<Pid> {
    bsd_info(pid).map(|info| info.pbi_pgid as Pid)
}

/// When the process `pid` began, in whole seconds since 1970: none for a process that is gone. With its number it names a process, since a number
/// is given to another program when one ends.
#[cfg(target_os = "macos")]
pub fn started_secs(pid: Pid) -> Option<u64> {
    bsd_info(pid).map(|info| info.pbi_start_tvsec)
}

/// When the process `pid` began, to the finest tick that the system keeps it in, as a number that is good for one thing: with the process's number it tells the process from every other that is
/// given that number later (a number is handed out again when a process ends, and a Windows does it within moments). It is a time in no unit that anything may show or set beside a clock (a Mac
/// counts microseconds since 1970), and it is only ever compared with the same number of the same process. None for a process that is gone or that this one may not ask after. The system's own
/// record is read and nothing of what the program was started with.
#[cfg(target_os = "macos")]
pub fn began_exactly(pid: Pid) -> Option<u64> {
    bsd_info(pid).map(|info| info.pbi_start_tvsec.saturating_mul(1_000_000).saturating_add(info.pbi_start_tvusec))
}

/// Whether the process `pid` has ended and its parent has not yet taken its end: it is listed still and runs nothing, so a look at whether a program was
/// ended does not wait for it (`SZOMB` of `<sys/proc.h>` is 5).
#[cfg(target_os = "macos")]
pub fn is_zombie(pid: Pid) -> bool {
    bsd_info_of(pid, true).is_some_and(|info| info.pbi_status == 5)
}

/// What the system calls the program that the process `pid` runs (`zsh`, `sleep`, `node`): the name of the program and never its command line,
/// which can hold what a person typed. None for a process that is gone or is not ours to ask after.
#[cfg(target_os = "macos")]
pub fn comm_of(pid: Pid) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    let mut name = [0_u8; 256];
    // SAFETY: a plain system call with a buffer of the size that is said; a process that is gone makes it answer with 0 or less.
    let len = unsafe { libc::proc_name(pid, name.as_mut_ptr().cast(), name.len() as u32) };
    (len > 0).then(|| String::from_utf8_lossy(&name[..(len as usize).min(name.len())]).into_owned())
}

/// The terminal that the process `pid` has as its controlling one: the number of the device that the system knows it by (`e_tdev`), the same for the programs
/// that share a terminal and another for one that runs on a pty of its own. None for a process that has none (the system says `NODEV`, all ones: a program that
/// began a session of its own, as an agent does for the command it runs), for a process that is gone and for one that is not ours to ask after. Only the number
/// is read, never the name of the terminal.
#[cfg(target_os = "macos")]
pub fn tty_of(pid: Pid) -> Option<u64> {
    bsd_info(pid).map(|info| info.e_tdev).filter(|device| *device != u32::MAX).map(u64::from)
}

/// The fields of `/proc/<pid>/stat` after the name of the program: its state, its parent, its group, its session ... The name sits in brackets
/// and may hold spaces and brackets itself, so what follows the last bracket is what is read.
#[cfg(all(unix, not(target_os = "macos")))]
fn stat_fields(pid: Pid) -> Option<Vec<String>> {
    if pid <= 0 {
        return None;
    }
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    Some(text.rsplit_once(')')?.1.split_whitespace().map(str::to_string).collect())
}

/// The process that started `pid` (`/proc/<pid>/stat`, the fourth field): none for a process that is gone.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn parent_of(pid: Pid) -> Option<Pid> {
    stat_fields(pid)?.get(1)?.parse().ok()
}

/// The process group that `pid` is in (`/proc/<pid>/stat`, the fifth field): none for a process that is gone.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn group_of(pid: Pid) -> Option<Pid> {
    stat_fields(pid)?.get(2)?.parse().ok()
}

/// When the process `pid` began, in whole seconds since 1970: the system started at `btime` of `/proc/stat` and the process began `starttime`
/// ticks after that (the twenty-second field of its `stat`).
#[cfg(all(unix, not(target_os = "macos")))]
pub fn started_secs(pid: Pid) -> Option<u64> {
    let ticks: u64 = stat_fields(pid)?.get(19)?.parse().ok()?;
    let boot: u64 = std::fs::read_to_string("/proc/stat").ok()?.lines().find_map(|line| line.strip_prefix("btime ")?.trim().parse().ok())?;
    // SAFETY: `sysconf` only reads a constant of the system.
    let per_second = u64::try_from(unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).ok().filter(|per| *per > 0)?;
    Some(boot + ticks / per_second)
}

/// When the process `pid` began, as the number of ticks after the system started that `/proc/<pid>/stat` keeps (the twenty-second field), for the one use that the other systems' `began_exactly`
/// have: telling the process from every other that is given its number later. Not the date that `started_secs` works out from it: that one is taken from the time the system started, which a
/// clock that is put right moves, and a process must not become another because the clock was set. None for a process that is gone. Nothing of what the program was started with is read.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn began_exactly(pid: Pid) -> Option<u64> {
    stat_fields(pid)?.get(19)?.parse().ok()
}

/// Whether the process `pid` has ended and its parent has not yet taken its end (the state `Z` in `/proc/<pid>/stat`): it is listed still and runs
/// nothing, so a look at whether a program was ended does not wait for it.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn is_zombie(pid: Pid) -> bool {
    stat_fields(pid).is_some_and(|fields| fields.first().map(String::as_str) == Some("Z"))
}

/// What the system calls the program that the process `pid` runs (`/proc/<pid>/comm`: `zsh`, `sleep`, `node`): the name of the program and never its
/// command line, which can hold what a person typed. None for a process that is gone or is not ours to ask after.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn comm_of(pid: Pid) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    let text = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let name = text.trim_end();
    (!name.is_empty()).then(|| name.to_string())
}

/// The terminal that the process `pid` has as its controlling one (`tty_nr`, the fifth field of `/proc/<pid>/stat` after the name): the number of the device,
/// the same for the programs that share a terminal and another for one that runs on a pty of its own. None for a process that has none (0: a program that began a
/// session of its own, as an agent does for the command it runs), for a process that is gone and for one that is not ours to ask after. Only the number is read,
/// never the name of the terminal.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn tty_of(pid: Pid) -> Option<u64> {
    // The kernel writes it as a signed number, which a device with a very high minor makes negative: it is the same device, so it is read as the bits it is.
    let device: i64 = stat_fields(pid)?.get(4)?.parse().ok()?;
    (device != 0).then_some(u64::from(device as u32))
}

/// The program that started `pid`, as the system's list of programs says it (`windows_list::processes`): none for a number that is in no list. A number is given to another program
/// when one ends, so a parent that began AFTER its child is not the program that started it (its number was taken since): none then. Where the time of either cannot be asked
/// (a program of another user), the list is believed. A look that asks this of several programs takes the list once (`Listed::parent_of`), and only the tests ask it alone.
#[cfg(all(windows, any(test, test_support)))]
pub fn parent_of(pid: Pid) -> Option<Pid> {
    Listed::default().parent_of(pid)
}

/// When the process `pid` began, in whole seconds since 1970, as the system counts it (`GetProcessTimes`, which `windows_list::started` asks): none for a
/// process that is gone, for one that this program may not ask and for a number that is no process. With its number it names a process, as it does on a Unix,
/// since a number is given to another program when one ends. A program that has ended and is still held open by the one that started it has a time all the
/// same (`is_zombie` says so).
#[cfg(windows)]
pub fn started_secs(pid: Pid) -> Option<u64> {
    if pid <= 0 {
        return None;
    }
    windows_list::started(pid as u32).map(seconds_since_1970)
}

/// When the process `pid` began, in the ticks of 100 ns that Windows counts: what tells a program from another that was given its number within the
/// same second, which `started_secs` cannot.
#[cfg(windows)]
pub fn started_ticks(pid: Pid) -> Option<u64> {
    u32::try_from(pid).ok().filter(|pid| *pid > 0).and_then(windows_list::started)
}

/// When the process `pid` began, to the tick of 100 ns that Windows keeps (`started_ticks`), as a number that is good for one thing: with the process's number it tells the process from every
/// other that is given that number later, which a Windows does within moments. It is compared only with the same number of the same process. None for a process that is gone and for one that
/// this program may not ask after (what runs with more rights than this does). Nothing of what the program was started with is read.
#[cfg(windows)]
pub fn began_exactly(pid: Pid) -> Option<u64> {
    started_ticks(pid)
}

/// When the process `pid` began, as the time since 1970 to the tick that Windows keeps (`started_ticks`), so that it can be set beside the time of a file (`std::fs::Metadata::modified`): none where `started_secs` has none, and
/// for a time before 1970.
#[cfg(windows)]
pub fn started_time(pid: Pid) -> Option<std::time::Duration> {
    started_ticks(pid).and_then(since_1970)
}

/// The seconds between the dates that Windows and the other systems count from: 1601-01-01 and 1970-01-01.
#[cfg(any(windows, any(test, test_support)))]
const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;

/// A time as Windows gives it (a `FILETIME`: ticks of 100 ns since 1601-01-01) in whole seconds since 1970-01-01, which is what the other systems say; a time
/// before 1970 is 0.
#[cfg(any(windows, any(test, test_support)))]
fn seconds_since_1970(ticks: u64) -> u64 {
    (ticks / 10_000_000).saturating_sub(SECONDS_FROM_1601_TO_1970)
}

/// A time as Windows gives it (a `FILETIME`: ticks of 100 ns since 1601-01-01) as the time since 1970-01-01 that every other system counts, to the tick; none for a time before 1970.
#[cfg(any(windows, any(test, test_support)))]
fn since_1970(ticks: u64) -> Option<std::time::Duration> {
    let seconds = (ticks / 10_000_000).checked_sub(SECONDS_FROM_1601_TO_1970)?;
    Some(std::time::Duration::new(seconds, (ticks % 10_000_000) as u32 * 100))
}

/// Whether the process `pid` has ended and is still there to be asked after: a program that ended is in the system's list for as long as the one that started
/// it holds it open, and says that it has ended (its exit code is no longer `STILL_ACTIVE`). It runs nothing, so a look at whether a program was ended does not
/// wait for it.
#[cfg(windows)]
pub fn is_zombie(pid: Pid) -> bool {
    started_secs(pid).is_some() && crate::os_process::seen(pid) == Some(false)
}

/// What the system calls the program that the process `pid` runs, as a person says it (`program_name`: `cmd`, `ping`, `node`): the name of its file and never its
/// command line, which can hold what a person typed. None for a process that is not in the system's list, and for a number that is no process. A look that asks this of several
/// programs takes the list once (`Listed::comm_of`).
#[cfg(windows)]
pub fn comm_of(pid: Pid) -> Option<String> {
    Listed::default().comm_of(pid)
}

/// A Windows console is no terminal that one program has and another has not: none for every program, so nothing there is told apart by its terminal
/// (`acp::engine::tree`) and what is ended there is what it was.
#[cfg(windows)]
pub fn tty_of(pid: Pid) -> Option<u64> {
    let _ = pid;
    None
}

/// A Windows program is in no process group that a number names (what holds a group together there is a job, which the one that made it holds), so none is told.
#[cfg(windows)]
pub fn group_of(pid: Pid) -> Option<Pid> {
    let _ = pid;
    None
}

/// The processes that are in the process group `group`, the leader's own number among them while it is there. A job whose parent ended is
/// not under anything that `child_tree` can walk, and stays in the group that it began in.
#[cfg(target_os = "macos")]
pub fn group_members(group: Pid) -> Vec<Pid> {
    if group <= 0 {
        return Vec::new();
    }
    let mut found = [0 as Pid; 256];
    // SAFETY: the buffer is as large as the size says; the call writes no more than that, and answers with how many processes it wrote
    // (the number of pids, as `proc_listchildpids` does). A group that has no process has none.
    let count = unsafe { libc::proc_listpgrppids(group, found.as_mut_ptr().cast(), std::mem::size_of_val(&found) as libc::c_int) };
    if count <= 0 {
        return Vec::new();
    }
    found[..(count as usize).min(found.len())].iter().copied().filter(|member| *member > 0).collect()
}

/// The processes that are in the process group `group` (the fifth field of each `/proc/<pid>/stat`).
#[cfg(all(unix, not(target_os = "macos")))]
pub fn group_members(group: Pid) -> Vec<Pid> {
    if group <= 0 {
        return Vec::new();
    }
    let Ok(listing) = std::fs::read_dir("/proc") else { return Vec::new() };
    listing
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().to_str()?.parse::<Pid>().ok())
        .filter(|pid| stat_fields(*pid).and_then(|fields| fields.get(2)?.parse::<Pid>().ok()) == Some(group))
        .take(TREE_MOST)
        .collect()
}

/// The programs of the group `group` on Windows, which has no number of a group to ask after: the job that holds the group (`os_process::guard_group`) has them, the leader's own
/// number among them while it runs, and a program whose parent has ended stays in it, as it stays in its group on a Unix, where no look at the parents reaches it. A group that nobody
/// holds has none listed: what runs under its leader is found by the parents (`child_tree`). A console host that the system started beside a program is no program of the group.
/// A look that asks more of the same list takes it once (`Listed::group_members`), and only the tests ask it alone.
#[cfg(all(windows, any(test, test_support)))]
pub fn group_members(group: Pid) -> Vec<Pid> {
    Listed::default().group_members(group)
}

/// The file that the process `pid` prints to (its standard output), when that is a file: `npm run dev > dev.log`. A pipe, a socket and a
/// terminal are not, and a program that prints to the agent through a pipe has none.
#[cfg(target_os = "macos")]
pub fn output_file(pid: Pid) -> Option<PathBuf> {
    if pid <= 0 {
        return None;
    }
    // `struct proc_fileinfo` of `sys/proc_info.h`, which `libc` does not have, and the `vnode_fdinfowithpath` that holds it and the path.
    #[repr(C)]
    struct FileInfo {
        open_flags: u32,
        status: u32,
        offset: i64,
        kind: i32,
        guard_flags: u32,
    }
    #[repr(C)]
    struct FdVnodePath {
        file: FileInfo,
        vnode: libc::vnode_info_path,
    }
    const PROC_PIDFDVNODEPATHINFO: libc::c_int = 2;
    // SAFETY: a zero-initialised record passed with its exact size to `libproc`; a process that is gone, or a descriptor that is not a file,
    // makes the call fail.
    unsafe {
        let mut info: FdVnodePath = std::mem::zeroed();
        let size = std::mem::size_of::<FdVnodePath>() as i32;
        let got = libc::proc_pidfdinfo(pid, 1, PROC_PIDFDVNODEPATHINFO, (&raw mut info).cast(), size);
        if got != size {
            return None;
        }
        let bytes: Vec<u8> = info.vnode.vip_path.iter().flatten().map(|&c| c as u8).take_while(|&c| c != 0).collect();
        let path = PathBuf::from(String::from_utf8_lossy(&bytes).into_owned());
        path.is_file().then_some(path)
    }
}

/// The file that the process `pid` prints to (`/proc/<pid>/fd/1`), when that is a file.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn output_file(pid: Pid) -> Option<PathBuf> {
    if pid <= 0 {
        return None;
    }
    std::fs::read_link(format!("/proc/{pid}/fd/1")).ok().filter(|path| path.is_absolute() && path.is_file())
}

/// A Windows console has no descriptors to ask after here (M4): none.
#[cfg(windows)]
pub fn output_file(pid: Pid) -> Option<PathBuf> {
    let _ = pid;
    None
}

// ---- the ports of a pane -----------------------------------------------------------------------------------------------

/// How many processes of one pane's tree are looked through: a shell, its jobs, and what they started.
const TREE_MOST: usize = 64;
/// How many generations down from the shell: the program, what it started, what that started.
const TREE_DEEP: usize = 4;

/// `root` and what runs under it, nearest first, as far as `children` tells (it says which processes a process started).
/// A tree is bounded by `TREE_MOST` processes and `TREE_DEEP` generations, and a process is never met twice.
fn tree_of(root: Pid, children: impl Fn(Pid) -> Vec<Pid>) -> Vec<Pid> {
    let mut seen = vec![root];
    let mut generation = vec![root];
    for _ in 0..TREE_DEEP {
        let mut next = Vec::new();
        for pid in &generation {
            for child in children(*pid) {
                if seen.len() < TREE_MOST && !seen.contains(&child) {
                    seen.push(child);
                    next.push(child);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        generation = next;
    }
    seen
}

/// How many programs are looked through when what runs under a program is to be ended whole (`descendants_in`): far more than a person is shown
/// of a pane (`TREE_MOST`), and still a bound, so that a list that is made of a ring or of a program that starts itself is not walked for ever.
#[cfg(any(windows, any(test, test_support)))]
const WHOLE_TREE_MOST: usize = 4096;

/// Every program of the list `rows` that runs under `root`, as far down as there are programs and `root` itself not among them, nearest first. What
/// is told of each is the program that started it, which the system keeps after that one has ended: what a program started goes on under its number,
/// and is found by it, so a program that is gone and left some behind has them under it still. A number is given to another program once the one
/// that had it has ended, and a program that says it was started by a number that is another program's now began before that program (`started`
/// says when each began): it is not under it. `child_tree` is what a person is shown of a tree (four generations); this is what is ended of one.
#[cfg(any(windows, any(test, test_support)))]
fn descendants_in(root: u32, rows: &[Row], started: impl Fn(u32) -> Option<u64>) -> Vec<u32> {
    let mut found = vec![root];
    let mut at = 0;
    while at < found.len() && found.len() < WHOLE_TREE_MOST {
        let above = found[at];
        let began = started(above);
        for row in rows.iter().filter(|row| row.parent == above && row.pid != above) {
            let given_again = matches!((started(row.pid), began), (Some(child), Some(parent)) if child < parent);
            if !given_again && !found.contains(&row.pid) {
                found.push(row.pid);
            }
        }
        at += 1;
    }
    found.remove(0);
    found
}

/// What `started` says of a program, except that one that began at or after `asked_at` is said to have begun at the first moment, which is what `descendants_in`
/// takes for a program that was given its number again. A list names the programs that were there when it was asked for, so a number in it that belongs to a
/// program that began later is another one's: the one that had the number ended after the list was had, and the number went on to a new program. `root` is the
/// number that the caller names, and is what it says.
#[cfg(any(windows, any(test, test_support)))]
fn began_before(asked_at: u64, root: u32, started: impl Fn(u32) -> Option<u64>) -> impl Fn(u32) -> Option<u64> {
    move |pid| started(pid).map(|ticks| if pid != root && ticks >= asked_at { 0 } else { ticks })
}

/// Every program that runs under the program `root`, as the system lists them now (`descendants_in`), each with the tick at which it began (`windows_list::started`),
/// which is what makes a number one program's: what ends a program by its number opens it and asks (`began_by_handle`) whether it is the one that was listed. A
/// program that began at or after the moment the list was asked for is not in what is given (`began_before`): it may be one that has the number of a program that
/// was in the list, and one that is under `root` and began so late is found by the next look. A program that this one may not ask after is not in it either.
#[cfg(windows)]
pub fn descendants(root: u32) -> Vec<(u32, u64)> {
    let asked_at = windows_list::now();
    let rows = windows_list::processes();
    let began = began_before(asked_at, root, windows_list::started);
    descendants_in(root, &rows, &began).into_iter().filter_map(|pid| began(pid).filter(|ticks| *ticks > 0).map(|ticks| (pid, ticks))).collect()
}

/// The descendant process IDs running under `root` (excluding `root` itself), nearest first. A Windows reads the list of the programs once for the walk
/// (`Listed::child_tree`, which a look that asks more takes for its own).
pub fn child_tree(root: Pid) -> Vec<u32> {
    Listed::default().child_tree(root)
}

/// How many of the processes that one process started the system lists at a time (`children_of`): a list as long as this may have been cut, and
/// what a caller that must not miss one (`acp::engine::tree`) does with a list that long is not to trust it. Linux lists them all.
#[cfg(unix)]
pub const CHILDREN_LISTED_AT_MOST: usize = if cfg!(target_os = "macos") { 128 } else { usize::MAX };

/// The processes that `pid` started and that are running.
#[cfg(target_os = "macos")]
pub fn children_of(pid: Pid) -> Vec<Pid> {
    let mut found = [0 as Pid; CHILDREN_LISTED_AT_MOST];
    // SAFETY: the buffer is as large as the size says; the call writes no more than that, and answers with how many
    // processes it wrote (the number of pids, not of bytes). A process that is gone has none.
    let count = unsafe { libc::proc_listchildpids(pid, found.as_mut_ptr().cast(), std::mem::size_of_val(&found) as libc::c_int) };
    if count <= 0 {
        return Vec::new();
    }
    found[..(count as usize).min(found.len())].iter().copied().filter(|child| *child > 0).collect()
}

/// `PROC_PIDFDSOCKETINFO` of `<sys/proc_info.h>`, which the `libc` crate does not have: what is known of a socket a process holds.
#[cfg(target_os = "macos")]
const PROC_PIDFDSOCKETINFO: libc::c_int = 3;

/// The ports that `pid` has a TCP socket waiting on.
#[cfg(target_os = "macos")]
fn listening_of(pid: Pid) -> Vec<u16> {
    let size = std::mem::size_of::<libc::proc_fdinfo>();
    // SAFETY: plain system calls on a process id, with buffers of the size that is said; a process that is gone, or is
    // not ours to look at, makes them answer with 0 or less, and nothing is read then.
    unsafe {
        let wanted = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0);
        if wanted <= 0 {
            return Vec::new();
        }
        // A few more than it said: some are opened between the two calls.
        let room = wanted as usize / size + 16;
        let mut files: Vec<libc::proc_fdinfo> = vec![std::mem::zeroed(); room];
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, files.as_mut_ptr().cast(), (room * size) as libc::c_int);
        if got <= 0 {
            return Vec::new();
        }
        files.truncate(got as usize / size);
        let mut ports = Vec::new();
        // Larger than the answer is (792 bytes), so that a system that says a little more is not refused.
        let mut info = vec![0_u8; 1024];
        for file in files.iter().filter(|file| file.proc_fdtype == libc::PROX_FDTYPE_SOCKET as u32) {
            let said = libc::proc_pidfdinfo(pid, file.proc_fd, PROC_PIDFDSOCKETINFO, info.as_mut_ptr().cast(), info.len() as libc::c_int);
            if said > 0 {
                ports.extend(crate::facts::listening_port(&info[..said as usize]));
            }
        }
        ports
    }
}

/// The TCP ports that the programs of a pane listen on: the sockets that wait to be connected to, of `root` (the shell
/// the pane started) and of everything under it, so that a dev server that a job of the shell started is found. Sorted,
/// each once. What cannot be read (a process that ended as it was looked at, one of another user) is left out.
#[cfg(target_os = "macos")]
pub fn listening_ports(root: Pid) -> Vec<u16> {
    crate::facts::tidy_ports(tree_of(root, children_of).into_iter().flat_map(listening_of))
}

/// The processes that `pid` started and that are running (`/proc/PID/task/TID/children`).
#[cfg(all(unix, not(target_os = "macos")))]
pub fn children_of(pid: Pid) -> Vec<Pid> {
    let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else { return Vec::new() };
    let mut found = Vec::new();
    for task in tasks.flatten() {
        let Ok(text) = std::fs::read_to_string(task.path().join("children")) else { continue };
        found.extend(text.split_whitespace().filter_map(|word| word.parse::<Pid>().ok()));
    }
    found
}

/// The same on Linux: the listening sockets are in a table by their inode, and a process names the sockets it holds by it.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn listening_ports(root: Pid) -> Vec<u16> {
    let mut table = Vec::new();
    for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(text) = std::fs::read_to_string(file) {
            table.extend(crate::facts::parse_proc_net_tcp(&text));
        }
    }
    if table.is_empty() {
        return Vec::new();
    }
    let mut ports = Vec::new();
    for pid in tree_of(root, children_of) {
        let Ok(files) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { continue };
        for file in files.flatten() {
            let Ok(link) = std::fs::read_link(file.path()) else { continue };
            if let Some(inode) = crate::facts::socket_inode(&link.to_string_lossy()) {
                ports.extend(table.iter().filter(|(_, held)| *held == inode).map(|(port, _)| *port));
            }
        }
    }
    crate::facts::tidy_ports(ports)
}

/// The ports that a Windows pane's programs listen on: the TCP sockets that wait to be connected to (`GetExtendedTcpTable`, which says for each the program that holds it), of `root` and of
/// everything under it, so that a dev server that a job of the shell started is found. Sorted, each once. A pane showed no port at all here before `build263b`.
#[cfg(windows)]
pub fn listening_ports(root: Pid) -> Vec<u16> {
    if root <= 0 {
        return Vec::new();
    }
    let tree = Listed::default().tree(root);
    let mut listeners = listeners_v4(&windows_ports::table(windows_ports::AF_INET));
    listeners.extend(listeners_v6(&windows_ports::table(windows_ports::AF_INET6)));
    crate::facts::tidy_ports(ports_held_by(&listeners, &tree))
}

/// What `GetExtendedTcpTable` is asked, by what `iphlpapi` declares, as `windows_list` asks `kernel32`: nothing is linked but the system's own library, and no crate is added.
#[cfg(windows)]
mod windows_ports {
    use std::ffi::c_void;

    /// `AF_INET` and `AF_INET6`: the family of the table that is asked for.
    pub const AF_INET: u32 = 2;
    pub const AF_INET6: u32 = 23;
    /// `TCP_TABLE_OWNER_PID_LISTENER`: the sockets that wait to be connected to, each with the number of the program that holds it.
    const LISTENERS: u32 = 3;
    /// `ERROR_INSUFFICIENT_BUFFER`: the table is longer than the room that was given, and the size says how much it needs.
    const TOO_SHORT: u32 = 122;

    #[link(name = "iphlpapi")]
    unsafe extern "system" {
        fn GetExtendedTcpTable(table: *mut c_void, size: *mut u32, order: i32, family: u32, class: u32, reserved: u32) -> u32;
    }

    /// The table of the listening sockets of a family, as the system gives it (`listeners_v4`, `listeners_v6` read it); nothing where it cannot be had. A table may have grown between
    /// the question of its size and the answer, which is asked again, a few times.
    pub fn table(family: u32) -> Vec<u8> {
        let mut room = 0_u32;
        for _ in 0..4 {
            let mut buffer = vec![0_u8; room as usize];
            let mut size = room;
            let table = if buffer.is_empty() { std::ptr::null_mut() } else { buffer.as_mut_ptr().cast() };
            // SAFETY: `table` is null for a size of nothing, which asks how long the table is, and else a buffer of `size` bytes that the call fills in and keeps no pointer to.
            let told = unsafe { GetExtendedTcpTable(table, &mut size, 0, family, LISTENERS, 0) };
            match told {
                0 => {
                    buffer.truncate(size as usize);
                    return buffer;
                }
                TOO_SHORT => room = size.saturating_add(4096),
                _ => return Vec::new(),
            }
        }
        Vec::new()
    }
}

/// The listening sockets of a table of IPv4 (`MIB_TCPTABLE_OWNER_PID`: a count, and rows of six numbers of four bytes: state, address, port, the address and the port that it is
/// connected to, and the program that holds it), as the port and the number of the program. The port is in the low two bytes of its number, the first of them the high half of it.
#[cfg(any(windows, any(test, test_support)))]
fn listeners_v4(table: &[u8]) -> Vec<(u16, u32)> {
    listeners_in(table, 24, 8, 20)
}

/// The same for IPv6 (`MIB_TCP6TABLE_OWNER_PID`: rows of 56 bytes: the address of 16, its scope, the port, the address of 16 that it is connected to, its scope and port, the state and the program).
#[cfg(any(windows, any(test, test_support)))]
fn listeners_v6(table: &[u8]) -> Vec<(u16, u32)> {
    listeners_in(table, 56, 20, 52)
}

/// The rows of a table that a count of four bytes begins: each `row` bytes long, with the port at `port_at` and the program at `owner_at` in it. A count that is more than the table
/// holds says no more than what is there.
#[cfg(any(windows, any(test, test_support)))]
fn listeners_in(table: &[u8], row: usize, port_at: usize, owner_at: usize) -> Vec<(u16, u32)> {
    let word = |at: usize| table.get(at..at + 4).map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
    let Some(count) = word(0) else { return Vec::new() };
    (0..count as usize)
        .map_while(|index| {
            let from = 4 + index.checked_mul(row)?;
            let port = word(from.checked_add(port_at)?)?;
            Some((u16::from_be((port & 0xffff) as u16), word(from.checked_add(owner_at)?)?))
        })
        .collect()
}

/// The ports of the listeners that a program of `tree` holds.
#[cfg(any(windows, any(test, test_support)))]
fn ports_held_by(listeners: &[(u16, u32)], tree: &[Pid]) -> Vec<u16> {
    listeners
        .iter()
        .filter(|(_, owner)| tree.iter().any(|pid| u32::try_from(*pid).is_ok_and(|pid| pid == *owner)))
        .map(|(port, _)| *port)
        .collect()
}

/// Resident memory in bytes (`RSS`) of `root` and its descendant processes.
pub fn process_rss_bytes(root: Pid) -> Option<u64> {
    if root <= 0 {
        return None;
    }
    let pids = Listed::default().tree(root);
    let mut total = 0_u64;
    let mut any = false;
    for pid in pids {
        if let Some(rss) = single_process_rss_bytes(pid) {
            total = total.saturating_add(rss);
            any = true;
        }
    }
    any.then_some(total)
}

#[cfg(target_os = "macos")]
fn single_process_rss_bytes(pid: Pid) -> Option<u64> {
    // SAFETY: `proc_pidinfo` with `PROC_PIDTASKINFO` writes into a zeroed `proc_taskinfo` of exact size.
    unsafe {
        let mut info: libc::proc_taskinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        let got = libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKINFO,
            0,
            (&raw mut info).cast(),
            size,
        );
        (got == size).then_some(info.pti_resident_size)
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn single_process_rss_bytes(pid: Pid) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb.saturating_mul(1024));
        }
    }
    None
}

/// The memory of a Windows process is what it holds in the machine now (its working set, `GetProcessMemoryInfo`): none for one that is gone or that this one may not ask.
#[cfg(windows)]
fn single_process_rss_bytes(pid: Pid) -> Option<u64> {
    windows_list::usage(u32::try_from(pid).ok().filter(|pid| *pid > 0)?).map(|(held, _)| held)
}

#[cfg(test)]
mod home_pin_tests;
#[cfg(test)]
mod windows_look_tests;
#[cfg(test)]
mod list_once_tests;
#[cfg(test)]
mod parent_tests;
#[cfg(test)]
mod group_tests;
#[cfg(all(test, windows))]
mod chain_tests;
#[cfg(all(test, unix))]
mod held_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn names_are_what_was_typed() {
        assert_eq!(friendly_name(&args(&["claude"]), "2.1.289"), "claude");
        assert_eq!(friendly_name(&args(&["-zsh"]), "zsh"), "zsh");
        assert_eq!(friendly_name(&args(&["/usr/bin/vim", "a.rs"]), "vim"), "vim");
        assert_eq!(
            friendly_name(&args(&["node", "/opt/homebrew/bin/codex", "--model", "x"]), "node"),
            "codex"
        );
        assert_eq!(
            friendly_name(&args(&["python3", "-u", "/tmp/probe.py", "mouse"]), "python3"),
            "probe.py"
        );
        assert_eq!(
            friendly_name(&args(&["python3", "-m", "http.server", "8000"]), "python3"),
            "http.server"
        );
        assert_eq!(
            friendly_name(&args(&["python3", "-c", "import time; time.sleep(9)"]), "Python"),
            "python3"
        );
        assert_eq!(
            friendly_name(
                &args(&[
                    "/Library/Developer/CommandLineTools/Library/Frameworks/Python3.framework/Versions/3.9/Resources/Python.app/Contents/MacOS/Python",
                    "/tmp/agents/claude",
                    "20",
                ]),
                "Python"
            ),
            "claude"
        );
        assert_eq!(friendly_name(&args(&["node"]), "node"), "node");
        assert_eq!(friendly_name(&[], "x"), "x");
    }

    #[test]
    fn a_wrapper_that_only_passes_a_command_through_is_called_by_the_command() {
        // b542: the pane of `sudo kubectl get pods` was called `sudo`, and the tab drew no picture for it.
        for (line, want) in [
            (&["sudo", "kubectl", "get", "pods"][..], "kubectl"),
            (&["/usr/bin/sudo", "kubectl"], "kubectl"),
            // The wrapper's own options, and the ones that take a value (the value is no command).
            (&["sudo", "-E", "make"], "make"),
            (&["sudo", "-u", "postgres", "psql"], "psql"),
            (&["sudo", "-upostgres", "psql"], "psql"),
            (&["sudo", "-nEu", "root", "tmux"], "tmux"),
            (&["sudo", "--user", "root", "--preserve-env", "tmux"], "tmux"),
            (&["sudo", "--user=root", "--chdir=/tmp", "tmux"], "tmux"),
            (&["sudo", "--", "make"], "make"),
            (&["sudo", "FOO=1", "BAR=2", "make"], "make"),
            (&["doas", "-u", "root", "htop"], "htop"),
            (&["env", "FOO=1", "BAR=2", "make"], "make"),
            (&["env", "-i", "-u", "HOME", "FOO=1", "make"], "make"),
            (&["nice", "-n", "10", "cargo", "build"], "cargo"),
            (&["nice", "-10", "make"], "make"),
            (&["nohup", "sleep", "9"], "sleep"),
            (&["caffeinate", "-i", "claude"], "claude"),
            (&["caffeinate", "-dimsu", "-t", "3600", "claude"], "claude"),
            (&["/usr/bin/time", "-p", "-o", "/tmp/t", "cargo", "test"], "cargo"),
            // A wrapper in front of a wrapper, and in front of an interpreter that runs a script: the name is still the script's.
            (&["sudo", "env", "FOO=1", "nice", "-n", "5", "make"], "make"),
            (&["sudo", "-E", "node", "/opt/homebrew/bin/codex", "--model", "x"], "codex"),
            (&["env", "python3", "-u", "/tmp/probe.py"], "probe.py"),
            (&["sudo", "sudo", "kubectl"], "kubectl"),
        ] {
            assert_eq!(friendly_name(&args(line), "sudo"), want, "{line:?}");
        }
    }

    #[test]
    fn a_wrapper_with_nothing_after_it_or_an_option_that_is_not_known_is_called_by_itself_as_it_was() {
        for (line, want) in [
            // Nothing runs after it: a shell of its own (`sudo -i`), a password asked, or the list of what is allowed.
            (&["sudo"][..], "sudo"),
            (&["sudo", "-i"], "sudo"),
            (&["sudo", "-v"], "sudo"),
            (&["sudo", "-u", "root"], "sudo"),
            (&["sudo", "-u"], "sudo"),
            (&["env"], "env"),
            (&["env", "FOO=1"], "env"),
            (&["caffeinate"], "caffeinate"),
            (&["sudo", "--"], "sudo"),
            // An option that its row does not hold: where the command begins is not told, and the value must not be taken for it.
            (&["sudo", "--strange", "root", "kubectl"], "sudo"),
            (&["sudo", "-Z", "kubectl"], "sudo"),
            (&["sudo", "-"], "sudo"),
            (&["env", "-S", "FOO=1 make"], "env"),
            (&["command", "-v", "kubectl"], "command"),
            // A word that is only like a wrapper's name, and a wrapper that is not at the front, are no wrappers.
            (&["sudoku", "kubectl"], "sudoku"),
            (&["make", "sudo", "kubectl"], "make"),
            (&["kubectl", "-n", "sudo"], "kubectl"),
            // `watch` runs a command over and over, and what is on the screen is `watch`'s: it is no wrapper.
            (&["watch", "-n", "2", "kubectl", "get", "pods"], "watch"),
        ] {
            assert_eq!(friendly_name(&args(line), "sudo"), want, "{line:?}");
        }
        // A line of wrappers that goes on for ever is called by the wrapper the look stopped at, and costs no more than a bound.
        let many: Vec<String> = std::iter::repeat_n("sudo".to_string(), 500).chain(["kubectl".to_string()]).collect();
        assert_eq!(friendly_name(&many, "x"), "sudo");
        // The system's name is for a line that says nothing at all.
        assert_eq!(friendly_name(&[], "sudo"), "sudo");
        assert_eq!(friendly_name(&args(&[""]), "sudo"), "sudo");
    }

    #[test]
    fn a_program_that_a_mac_computer_ran_through_its_link_is_called_cursio_and_one_that_is_only_called_current_is_called_so() {
        // `current_exe` says the link `~/.cursio/bin/current` on a Mac that a Computer's Cursio was run through (Linux says the file it
        // points at), the server gives its panes `CURSIO_BIN` as that path, and the arguments of a pane's `cursio acp` begin with it. The
        // last part of that path, `current`, is not what the person ran: it is Cursio, as it is `cursio` where it is a file of that name (b129).
        // (The system's own name for such a process is the file's, `cursio-<build>`: measured on Darwin 25.5, and it is only the fall back here.)
        let thread = ["acp", "--name", "omp", "--", "omp", "acp"];
        for program in ["/Users/me/.cursio/bin/current", "/home/me/.cursio/bin/current", ".cursio/bin/current"] {
            let run: Vec<&str> = std::iter::once(program).chain(thread).collect();
            assert_eq!(friendly_name(&args(&run), "cursio-9d8b40f1"), "cursio", "{program}");
        }
        // Where the name is already Cursio's, it is as it was: the file of a build (Linux) and the bare name.
        for (program, name) in [("/home/me/.cursio/bin/cursio-9d8b40f12", "cursio-9d8b40f12"), ("/Applications/Cursio.app/Contents/MacOS/cursio", "cursio")] {
            let run: Vec<&str> = std::iter::once(program).chain(thread).collect();
            assert_eq!(friendly_name(&args(&run), "?"), name, "{program}");
        }
        // A program that is only called `current` is called so: nothing tells it from the link but the folder it is in.
        for program in [
            "current",
            "./current",
            "/usr/local/bin/current",
            "/Users/me/.cursio/current",
            "/Users/me/cursio/bin/current",
            "/Users/me/x.cursio/bin/current",
        ] {
            let run: Vec<&str> = std::iter::once(program).chain(thread).collect();
            assert_eq!(friendly_name(&args(&run), "?"), "current", "{program}");
        }
        assert_eq!(friendly_name(&args(&["/Users/me/.cursio/bin/current/x"]), "?"), "x");
    }

    #[test]
    fn process_arguments_are_read_from_the_buffer() {
        let mut buffer = 3_i32.to_ne_bytes().to_vec();
        buffer.extend_from_slice(b"/bin/echo\0\0\0echo\0a\0b\0HOME=/\0");
        assert_eq!(parse_args(&buffer).unwrap(), args(&["echo", "a", "b"]));
    }

    #[cfg(unix)]
    #[test]
    fn a_read_of_arguments_that_the_kernel_refuses_for_a_moment_is_made_again_and_one_it_refuses_for_good_is_not() {
        let mut buffer = 1_i32.to_ne_bytes().to_vec();
        buffer.extend_from_slice(b"/bin/echo\0\0\0echo\0HOME=/\0");
        // EIO twice and then the arguments: what the kernel said once in twenty thousand reads while another thread of the process forked.
        let mut reads = 0;
        let found = read_args_again(|| {
            reads += 1;
            if reads < ARGS_TRIES { Err(libc::EIO) } else { Ok(buffer.clone()) }
        });
        assert_eq!((found, reads), (Some(args(&["echo"])), ARGS_TRIES));
        // The process is gone (EINVAL): that is the answer, and it is asked for once.
        let mut reads = 0;
        assert_eq!(read_args_again(|| { reads += 1; Err(libc::EINVAL) }), None);
        assert_eq!(reads, 1);
        // A refusal that does not end is given up on after a few reads and not waited out.
        let mut reads = 0;
        assert_eq!(read_args_again(|| { reads += 1; Err(libc::EAGAIN) }), None);
        assert_eq!(reads, ARGS_TRIES);
    }

    #[test]
    fn the_arguments_of_a_program_are_read_again_only_for_another_one_or_after_a_while() {
        let (mut looked, start) = (Looked::default(), Instant::now());
        let mut reads = 0;
        let mut name = |looked: &mut Looked, pid, comm: &str, after: u64| {
            looked.name_of(pid, comm, start + Duration::from_secs(after), || {
                reads += 1;
                format!("{comm}-{reads}")
            })
        };
        assert_eq!(name(&mut looked, 10, "zsh", 0), "zsh-1");
        // The same program a moment later: the name from before, and no read.
        assert_eq!(name(&mut looked, 10, "zsh", 1), "zsh-1");
        assert_eq!(name(&mut looked, 10, "zsh", 4), "zsh-1");
        // Another process, or the same process running another program: read.
        assert_eq!(name(&mut looked, 11, "zsh", 4), "zsh-2");
        assert_eq!(name(&mut looked, 11, "vim", 4), "vim-3");
        // A program that retitled itself is found out in the end.
        assert_eq!(name(&mut looked, 11, "vim", 9), "vim-4");
        assert_eq!(name(&mut looked, 11, "vim", 10), "vim-4");
        assert_eq!(reads, 4);
    }

    #[cfg_attr(windows, ignore = "the foreground process of a process is not read on Windows")]
    #[test]
    fn the_foreground_process_of_this_process_can_be_read() {
        let args = process_args(std::process::id() as Pid).unwrap();
        assert_eq!(args.first(), std::env::args().next().as_ref(), "the first word of the arguments is the name that the program was started with");
    }

    /// The terminal of a process is a number that says only whether two programs share one: the test process has the same one (or none, where it runs with no
    /// terminal) each time it is asked, and a number that no process has has none. Nothing on Windows has one.
    #[test]
    fn the_terminal_of_this_process_is_read_without_a_fault_and_is_the_same_each_time_and_a_number_that_is_no_process_has_none() {
        let own = Pid::try_from(std::process::id()).unwrap();
        let (first, second) = (tty_of(own), tty_of(own));
        assert_eq!(first, second, "a process keeps its terminal between two looks");
        assert!(!cfg!(windows) || first.is_none(), "a Windows console is no terminal: {first:?}");
        for nobody in [0, -1, 0x7fff_fff0] {
            assert_eq!(tty_of(nobody), None, "{nobody}");
        }
    }

    #[test]
    fn a_tree_of_processes_is_nearest_first_bounded_and_has_no_process_twice() {
        use std::collections::HashMap;
        let kids: HashMap<Pid, Vec<Pid>> =
            HashMap::from([(1, vec![2, 3]), (2, vec![4]), (3, vec![5, 2]), (4, vec![6]), (6, vec![7]), (7, vec![8])]);
        let children = |pid| kids.get(&pid).cloned().unwrap_or_default();
        // 2 is a child of 3 too, and is listed once; 8 is five generations down, which is too deep.
        assert_eq!(tree_of(1, children), vec![1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(tree_of(5, children), vec![5]);
        // A process that is its own child, and a tree that is wide, do not go on for ever.
        assert_eq!(tree_of(9, |pid| if pid == 9 { vec![9, 10] } else { vec![] }), vec![9, 10]);
        let wide = tree_of(1, |pid| if pid == 1 { (2..500).collect() } else { vec![] });
        assert_eq!(wide.len(), TREE_MOST);
    }

    #[test]
    fn a_port_this_process_listens_on_is_found_and_one_that_it_does_not_is_not() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ports = listening_ports(std::process::id() as Pid);
        assert!(ports.contains(&port), "{port} is not among {ports:?}");
        // A socket that is connected, and not waiting, is no port to open: the client end of this one is not listed.
        let client = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let after = listening_ports(std::process::id() as Pid);
        assert!(!after.contains(&client.local_addr().unwrap().port()), "{after:?}");
        drop(listener);
        // A program that another test started while the socket was open holds a copy of it until it has been run (the tree of this
        // process is looked at, and the tests start programs all the time), so it is waited for, a few seconds at most.
        let gone = (0..500).any(|_| {
            let held = listening_ports(std::process::id() as Pid).contains(&port);
            if held {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            !held
        });
        assert!(gone, "a port that was let go of is gone");
        // A process that does not exist has none.
        assert!(listening_ports(0x7fff_fff0).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_port_a_child_of_the_pane_listens_on_is_the_panes() {
        // A shell that starts a program that listens, as a dev server does: `nc -l` (or `perl`'s `IO::Socket::INET` where `nc`
        // is not), on a port found first. `python3 -m http.server` calls `getfqdn()` inside `server_bind()` before `listen()`,
        // which on macOS 15 with Homebrew Python 3.14 hangs or stalls in reverse DNS while holding the bound (non-listening) socket.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let cmd = format!(
            "perl -MIO::Socket::INET -e '$s=IO::Socket::INET->new(LocalAddr=>\"127.0.0.1\",LocalPort=>{free},Proto=>\"tcp\",Listen=>5,ReuseAddr=>1) or exit 1; sleep 30' >/dev/null 2>&1 & wait"
        );
        let Ok(mut shell) = std::process::Command::new("sh")
            .args(["-c", &cmd])
            .stdin(std::process::Stdio::null())
            .spawn()
        else {
            return;
        };
        let root = shell.id() as Pid;
        let found = (0..100).any(|_| {
            if listening_ports(root).contains(&free) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(40));
            false
        });
        let kids = children_of(root);
        let started = !kids.is_empty();
        for kid in kids {
            let _ = crate::os_process::kill_hard(kid);
        }
        let _ = shell.kill();
        let _ = shell.wait();
        // A Windows build reads no ports until M4 (`listening_ports` says none there), but since t5 of `build178` it finds the programs that a shell
        // started: one that listens is among them and is not found, so a Windows build owes the second half of this no more than it did.
        assert!(found || !started || cfg!(windows), "a program under the shell listens on {free} and is not found");
    }

    /// What a Windows build says of what it cannot read until M4 (the arguments, the memory, the ports) is what each system says of a descriptor that is no
    /// terminal and a number that is no process: nothing. The server then leaves a pane as it was, so a tab goes on being named by its shell. The program in
    /// front of a pane is read since t5 of `build178` (the number of the pane's program stands where a Unix has a descriptor), and what that number is not
    /// the number of is still nothing, as is a descriptor.
    #[test]
    fn what_cannot_be_looked_at_is_told_of_as_nothing_so_a_tab_keeps_the_name_of_its_shell() {
        let nobody: Pid = 0x7fff_fff0;
        let mut looked = Looked::default();
        assert_eq!(foreground(-1, &mut looked), None);
        assert_eq!(foreground_group(-1), None);
        assert_eq!(process_args(nobody), None);
        assert!(child_tree(nobody).is_empty() && child_tree(0).is_empty());
        assert_eq!(process_rss_bytes(nobody), None);
        assert!(listening_ports(nobody).is_empty());
    }

    fn row(pid: u32, parent: u32, exe: &str) -> Row {
        Row { pid, parent, exe: exe.to_string() }
    }

    #[test]
    fn the_program_in_front_of_a_pane_of_windows_is_the_deepest_under_its_own_and_of_two_the_one_that_began_first() {
        let rows = [
            row(10, 1, "cmd.exe"),
            row(11, 10, "conhost.exe"),
            row(12, 10, "cmd.exe"),
            row(13, 12, "node.exe"),
            row(14, 13, "git.exe"),
            row(15, 13, "rg.exe"),
            row(20, 2, "explorer.exe"),
        ];
        let pid = |row: Option<&Row>| row.map(|row| row.pid);
        let first_is_15 = |id: u32| Some(if id == 15 { 100 } else { 200 });
        let first_is_14 = |id: u32| Some(if id == 14 { 100 } else { 200 });
        let nobody_known = |_: u32| None;
        assert_eq!(pid(front_of(10, &rows, first_is_15)), Some(15), "git and rg are as deep, and rg began first");
        assert_eq!(pid(front_of(10, &rows, first_is_14)), Some(14));
        assert_eq!(pid(front_of(10, &rows, nobody_known)), Some(14), "a start that cannot be told is the last, and of two of those the lower number");
        assert_eq!(pid(front_of(10, &rows, |id| if id == 15 { None } else { Some(5) })), Some(14));
        assert_eq!(pid(front_of(12, &rows, first_is_15)), Some(15), "from the program that a launcher started, the same");
        assert_eq!(pid(front_of(20, &rows, first_is_15)), Some(20), "a program with nothing under it is in front of its own pane");
        assert_eq!(pid(front_of(11, &rows, first_is_15)), Some(11), "and a console host that is asked about is that, and nothing under it");
        assert_eq!(pid(front_of(99, &rows, first_is_15)), None, "a program that is not in the list has no pane");
        // A console host beside a program is no program in front, and a program that is its own parent, or one of a ring, does not go on for ever.
        assert_eq!(pid(front_of(10, &[row(10, 1, "cmd.exe"), row(11, 10, "OpenConsole.exe")], first_is_15)), Some(10));
        assert_eq!(pid(front_of(30, &[row(30, 30, "a.exe"), row(31, 30, "b.exe"), row(30, 31, "a.exe")], first_is_15)), Some(31));
        // As deep as is looked: the fourth generation under the program, and no more.
        let chain: Vec<Row> = (0..10).map(|at| row(100 + at, if at == 0 { 1 } else { 99 + at }, "x.exe")).collect();
        assert_eq!(pid(front_of(100, &chain, first_is_15)), Some(104));
    }

    #[test]
    fn the_command_of_a_pane_of_windows_is_the_first_generation_under_its_program_that_the_program_in_front_comes_down_from() {
        let rows = [
            row(10, 1, "cmd.exe"),
            row(11, 10, "conhost.exe"),
            row(12, 10, "cargo.exe"),
            row(13, 12, "rustc.exe"),
            row(14, 13, "link.exe"),
            row(20, 10, "node.exe"),
            row(21, 20, "git.exe"),
            row(30, 2, "explorer.exe"),
        ];
        let job = |root: u32, front: u32| job_of(root, &rows, rows.iter().find(|row| row.pid == front).expect("a program of the list"));
        assert_eq!(job(10, 14), 12, "the linker is below the compiler, which is below the command");
        assert_eq!(job(10, 13), 12, "and the compiler is below the command");
        assert_eq!(job(10, 12), 12, "a command with nothing below it is its own");
        assert_eq!(job(10, 21), 20, "another command of the same shell has a number of its own");
        assert_eq!(job(10, 10), 10, "nothing runs under the program of the pane: it is its own");
        assert_eq!(job(12, 14), 13, "from the program that a launcher started, the same");
        // The way up does not reach the pane's program (a list that changed between two reads): the program in front stands for itself.
        assert_eq!(job(10, 30), 30);
        // Nor does a way that goes round in a ring go on for ever.
        let ring = [row(40, 41, "a.exe"), row(41, 40, "b.exe")];
        assert_eq!(job_of(10, &ring, &ring[0]), 40);
    }

    /// A pane that has no program (a pane of the server's own tests, which no program runs in) has the number 0, which the system gives to its idle process, and the
    /// programs that the system starts are listed under it: none of them is in front of such a pane (a test pane was told it ran `Secure System`).
    #[test]
    fn a_pane_that_has_no_program_has_no_program_in_front_though_the_system_lists_programs_under_the_number_0() {
        let rows = [row(0, 0, "System Idle Process"), row(4, 0, "System"), row(116, 4, "Secure System"), row(300, 4, "smss.exe")];
        assert!(front_of(0, &rows, |_| None).is_none());
        assert!(front_of(4, &rows, |_| None).is_some(), "the numbers of the system's programs are asked as any other");
    }

    #[test]
    fn what_cursio_starts_is_not_in_front_of_the_pane_as_on_a_unix_where_its_agent_has_a_group_of_its_own() {
        // A Thread: the shell of the pane, `cursio acp` that it runs, the agent that `cursio` starts (a stand-in is a PowerShell), and a command that the agent runs.
        let rows = [
            row(40, 1, "powershell.exe"),
            row(41, 40, "conhost.exe"),
            row(42, 40, r"C:\tools\cursio.exe"),
            row(43, 42, "powershell.exe"),
            row(44, 43, "ping.exe"),
            row(50, 1, "pwsh.exe"),
            row(51, 50, "Cursio.EXE"),
            row(52, 51, "node.exe"),
            row(53, 52, "cmd.exe"),
            row(60, 1, "cmd.exe"),
            row(61, 60, "node.exe"),
            row(62, 61, "cmd.exe"),
        ];
        let pid = |row: Option<&Row>| row.map(|row| row.pid);
        let never_known = |_: u32| None;
        assert_eq!(pid(front_of(40, &rows, never_known)), Some(42), "cursio is in front while its agent and the command of the agent run");
        assert_eq!(pid(front_of(50, &rows, never_known)), Some(51), "whatever the case of its name");
        assert_eq!(pid(front_of(42, &rows, never_known)), Some(42), "a pane that was started with cursio as its program has it in front");
        assert_eq!(pid(front_of(43, &rows, never_known)), Some(44), "from the agent, what it runs is in front, as it is for any program");
        // What is not cursio is looked under as before: a shell that runs node that runs a shell has the last in front.
        assert_eq!(pid(front_of(60, &rows, never_known)), Some(62));
        // A program that has `cursio` in its name is not it.
        assert!(is_cursio("cursio.exe") && is_cursio(r"C:\a b\CURSIO.EXE") && !is_cursio("cursio-launch.exe") && !is_cursio("cursiod.exe") && !is_cursio("node.exe"));
        // Beside a sibling that is deeper, cursio is not what is in front: the deepest still wins.
        let beside = [row(70, 1, "cmd.exe"), row(71, 70, "cursio.exe"), row(72, 71, "powershell.exe"), row(73, 70, "node.exe"), row(74, 73, "git.exe")];
        assert_eq!(pid(front_of(70, &beside, never_known)), Some(74));
    }

    #[test]
    fn what_runs_under_a_program_is_all_of_it_however_deep_and_nothing_that_a_number_given_again_only_seems_to_start() {
        let rows = [
            row(10, 1, "node.exe"),
            row(11, 10, "cmd.exe"),
            row(12, 10, "git.exe"),
            row(13, 11, "npm.exe"),
            row(14, 13, "node.exe"),
            row(20, 2, "explorer.exe"),
            // Under a program that is gone (number 50): what it left running.
            row(51, 50, "ping.exe"),
            row(52, 51, "ping.exe"),
        ];
        let never_known = |_: u32| None;
        assert_eq!(descendants_in(10, &rows, never_known), [11, 12, 13, 14], "nearest first, and not the program itself");
        assert_eq!(descendants_in(50, &rows, never_known), [51, 52], "a program that is gone has what it started under its number still");
        assert!(descendants_in(20, &rows, never_known).is_empty() && descendants_in(99, &rows, never_known).is_empty());
        // As deep as there are programs: twenty generations, where a person is shown four of them.
        let chain: Vec<Row> = (0..20).map(|at| row(100 + at, if at == 0 { 1 } else { 99 + at }, "x.exe")).collect();
        assert_eq!(descendants_in(100, &chain, never_known), (101..120).collect::<Vec<u32>>());
        // A program that is its own parent, and a ring, are met once.
        assert_eq!(descendants_in(30, &[row(30, 30, "a.exe"), row(31, 30, "b.exe"), row(30, 31, "a.exe")], never_known), [31]);
        // Program 12 says that 10 started it and began before 10 did: the number 10 was given to another program after it, and 12 is not under that one.
        let began = |id: u32| Some(if id == 12 { 5 } else { 100 + u64::from(id) });
        assert_eq!(descendants_in(10, &rows, began), [11, 13, 14], "a program that began before the one it says started it is not under it");
        // A start that cannot be told does not take a program out of the tree: an end that spares one is worse than one that is asked of one too many.
        assert_eq!(descendants_in(10, &rows, |id| (id != 12).then_some(1)), [11, 12, 13, 14]);
    }

    #[test]
    fn a_program_that_began_after_the_list_was_asked_for_is_not_the_one_that_the_list_names() {
        let rows = [row(10, 1, "node.exe"), row(11, 10, "cmd.exe"), row(12, 10, "git.exe"), row(13, 11, "npm.exe"), row(14, 12, "node.exe")];
        // The list was asked for at 1000. Program 12 says that 10 started it and has the start of one that began at 1500: the number 12 was given to a new program
        // after the list was had, and 14, which the list says 12 started, goes with the one that ended and is not told of here.
        let began = |id: u32| Some(match id {
            10 => 900,
            11 => 910,
            12 => 1500,
            13 => 920,
            _ => 930,
        });
        let before = began_before(1000, 10, began);
        assert_eq!(descendants_in(10, &rows, &before), [11, 13], "a program that began after the list was asked for is not under anyone");
        assert_eq!((before(12), before(11), before(10)), (Some(0), Some(910), Some(900)));
        // At the very moment of the ask is after it, and a start that cannot be told is no reason to leave a program out.
        assert_eq!(began_before(910, 10, began)(11), Some(0));
        assert_eq!(began_before(1000, 10, |_| None)(11), None);
        // The program that the caller names is what it is, even when it began a moment before the list was asked for.
        assert_eq!(began_before(900, 10, began)(10), Some(900));
    }

    #[test]
    fn a_program_of_windows_is_called_by_the_name_of_its_file_without_the_ending_that_makes_it_a_program() {
        for (file, name) in [
            ("ping.exe", "ping"),
            ("PING.EXE", "ping"),
            ("NOTEPAD.EXE", "notepad"),
            ("Code.exe", "Code"),
            ("WindowsTerminal.exe", "WindowsTerminal"),
            ("7Z.EXE", "7z"),
            ("7z.exe", "7z"),
            (r"C:\Windows\System32\cmd.exe", "cmd"),
            ("C:/tools/agent.cmd", "agent"),
            ("npm.cmd", "npm"),
            ("build.bat", "build"),
            ("edit.com", "edit"),
            ("node", "node"),
            (".exe", ".exe"),
            ("a.exe.txt", "a.exe.txt"),
            ("python3.12.exe", "python3.12"),
            ("\u{411}\u{43b}\u{43e}\u{43a}\u{43d}\u{43e}\u{442}.exe", "\u{411}\u{43b}\u{43e}\u{43a}\u{43d}\u{43e}\u{442}"),
            ("\u{411}\u{41b}\u{41e}\u{41a}\u{41d}\u{41e}\u{422}.EXE", "\u{431}\u{43b}\u{43e}\u{43a}\u{43d}\u{43e}\u{442}"),
            ("", ""),
        ] {
            assert_eq!(program_name(file), name, "{file}");
        }
    }

    #[test]
    fn the_shells_of_windows_are_shells_there_and_names_like_any_other_elsewhere() {
        for name in ["cmd", "powershell", "CMD", "PowerShell"] {
            assert_eq!(is_shell(name), cfg!(windows), "{name}");
        }
        // Mended to the NEW fact (b2690): `pwsh` (PowerShell 7) is a program that people run on a Mac and a Linux too, and where it is run it is a shell as `bash` is, so it is one everywhere;
        // `PWSH` is a name like any other where the file system tells the case apart.
        for name in ["pwsh", "-pwsh"] {
            assert!(is_shell(name), "{name}");
        }
        assert_eq!(is_shell("PWSH"), cfg!(windows));
        assert!(is_shell("bash") && is_shell("-zsh") && !is_shell("ping") && !is_shell("cmder") && !is_shell(""));
    }

    #[test]
    fn a_time_of_windows_is_told_in_the_seconds_since_1970_that_every_other_system_counts() {
        // 1970-01-01 is 116,444,736,000,000,000 ticks of 100 ns after 1601-01-01; a tick short of a second more is still the same second.
        for (ticks, secs) in [
            (116_444_736_000_000_000_u64, 0),
            (116_444_736_009_999_999, 0),
            (116_444_736_010_000_000, 1),
            (131_000_000_000_000_000, 1_455_526_400),
            (0, 0),
            (116_444_735_999_999_999, 0),
            (u64::MAX, u64::MAX / 10_000_000 - SECONDS_FROM_1601_TO_1970),
        ] {
            assert_eq!(seconds_since_1970(ticks), secs, "{ticks}");
        }
    }

    #[test]
    fn a_time_of_windows_is_told_to_the_tick_in_the_time_since_1970_and_a_time_before_it_is_none() {
        use std::time::Duration;
        for (ticks, since) in [
            (116_444_736_000_000_000_u64, Some(Duration::ZERO)),
            (116_444_736_000_000_001, Some(Duration::from_nanos(100))),
            (116_444_736_009_999_999, Some(Duration::new(0, 999_999_900))),
            (116_444_736_010_000_000, Some(Duration::from_secs(1))),
            (131_000_000_003_000_000, Some(Duration::new(1_455_526_400, 300_000_000))),
            (116_444_735_999_999_999, None),
            (0, None),
            // The last tick that a `FILETIME` can say: the seconds are the whole ones of `seconds_since_1970` and the tick is what is left of the second.
            (u64::MAX, Some(Duration::new(u64::MAX / 10_000_000 - SECONDS_FROM_1601_TO_1970, 955_161_500))),
        ] {
            assert_eq!(since_1970(ticks), since, "{ticks}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn this_program_began_at_a_tick_that_is_its_second_and_is_not_to_come() {
        let own = Pid::try_from(std::process::id()).unwrap();
        let time = started_time(own).expect("this program has a time");
        assert_eq!(Some(time.as_secs()), started_secs(own), "the time is the second that `started_secs` says, and the tick is a part of it");
        assert_eq!(started_time(own), Some(time), "asked again, it is the same tick");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        assert!(time <= now, "began {time:?}, now {now:?}: a program does not begin after the clock of the system");
        assert_eq!(started_time(0x7fff_fff0), None, "a number that is no program has no time");
    }

    /// A program that stays for a minute, a program of the system's that is not a shell and does nothing else.
    #[cfg(windows)]
    fn ping() -> std::process::Child {
        use std::process::{Command, Stdio};
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        Command::new(format!(r"{system}\System32\PING.EXE"))
            .args(["-n", "60", "127.0.0.1"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("ping starts")
    }

    #[cfg(windows)]
    #[test]
    fn a_program_that_runs_has_the_second_it_began_and_the_name_of_its_file_and_one_that_ended_is_a_zombie_that_is_still_held() {
        let own = Pid::try_from(std::process::id()).unwrap();
        let began = started_secs(own).expect("this program has a time");
        assert_eq!(started_ticks(own).map(seconds_since_1970), Some(began), "the second is the tick, told in seconds since 1970");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert!(began > 1_700_000_000 && began <= now, "began {began}, now {now}: a second since 1970 that is after 2023 and not to come, by the clock of the system");
        assert!(comm_of(own).is_some_and(|name| !name.is_empty() && !name.to_lowercase().ends_with(".exe")), "{:?}", comm_of(own));
        assert!(!is_zombie(own), "this program runs");

        let mut child = ping();
        let pid = Pid::try_from(child.id()).unwrap();
        assert_eq!(comm_of(pid).as_deref(), Some("ping"), "the file's name, as a person says it, and no command line");
        let first = started_secs(pid).expect("it runs, so it has a time");
        // The upper bound is the clock after the start, and not the clock from before it plus five seconds as it was: a machine that is busy with a thousand tests can take longer than that to start
        // a program, and a time that is yet to come is one that is after the clock at the moment it was read.
        let after = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert!(first >= began && first <= after + 1, "first {first}, began {began}, after {after}");
        assert!(!is_zombie(pid));

        child.kill().unwrap();
        child.wait().unwrap();
        // The child is still held here: the system still lists it, with its time, and says that it has ended.
        assert_eq!(started_secs(pid), Some(first), "the same second as when it ran");
        assert!(is_zombie(pid), "it ended and is held, which is what a zombie is");
    }

    #[cfg(windows)]
    #[test]
    fn a_number_that_is_no_program_has_no_time_no_name_and_is_not_a_zombie() {
        for number in [0, -1, -4242, 0x7fff_fff0] {
            assert_eq!((started_secs(number), comm_of(number), is_zombie(number)), (None, None, false), "{number}");
        }
    }
}
