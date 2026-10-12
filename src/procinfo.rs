//! What is running in a pane: the program in the foreground of its pty and
//! the folder it is in. Used to name tabs.
//!
//! macOS asks the system's process API; elsewhere the answer is in `/proc`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn is_shell(name: &str) -> bool {
    let name = name.trim_start_matches('-');
    matches!(
        name,
        "zsh" | "bash" | "fish" | "sh" | "dash" | "ksh" | "tcsh" | "csh" | "nu" | "xonsh" | "elvish" | "login"
    )
}

/// What the user would call a program: the command as it was typed, rather
/// than the executable's file name, which for `claude` is a version number
/// and for `codex` is `node`.
fn command_name(pid: libc::pid_t, fallback: &str) -> String {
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
    pid: libc::pid_t,
    /// What the system calls the program: it is another when the process runs another program.
    comm: String,
    name: String,
    at: Option<Instant>,
}

impl Looked {
    /// The name of the program `pid` runs, which `read` finds out only when it is not what was looked at last, or
    /// the last look is old.
    fn name_of(&mut self, pid: libc::pid_t, comm: &str, now: Instant, read: impl FnOnce() -> String) -> String {
        let fresh = self.at.is_some_and(|at| now.saturating_duration_since(at) < NAME_FRESH);
        if self.pid != pid || self.comm != comm || !fresh {
            *self = Looked { pid, comm: comm.to_string(), name: read(), at: Some(now) };
        }
        self.name.clone()
    }
}

pub fn friendly_name(args: &[String], fallback: &str) -> String {
    fn base(text: &str) -> &str {
        let text = text.trim_start_matches('-');
        text.rsplit('/').next().unwrap_or(text)
    }
    let Some(first) = args.first().map(|arg| base(arg)).filter(|name| !name.is_empty()) else {
        return fallback.to_string();
    };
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
                // Code given on the command line has no name of its own.
                "-c" | "-e" | "-p" | "--eval" | "--print" => break,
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
#[cfg(not(target_os = "macos"))]
pub fn process_args(pid: libc::pid_t) -> Option<Vec<String>> {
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
pub fn process_args(pid: libc::pid_t) -> Option<Vec<String>> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    // SAFETY: the first call only asks for the size; the second fills a
    // buffer of that size. Both fail cleanly for a process that is gone.
    unsafe {
        if libc::sysctl(mib.as_mut_ptr(), 3, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0
            || size < 8
        {
            return None;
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
            return None;
        }
        buffer.truncate(size);
        parse_args(&buffer)
    }
}

/// Layout: argc, the executable's path, padding NULs, then argc arguments.
#[cfg(any(target_os = "macos", test))]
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
pub fn foreground_group(master_fd: i32) -> Option<i32> {
    // SAFETY: a plain system call on a descriptor the caller keeps open; a
    // stale descriptor just makes it fail.
    let group = unsafe { libc::tcgetpgrp(master_fd) };
    (group > 0).then_some(group)
}

/// The name and working directory of the pty's foreground process. `last` is what the look before this one found of
/// the same pty (see `Looked`).
#[cfg(not(target_os = "macos"))]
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
    let cwd = std::fs::read_link(format!("/proc/{pid}/cwd"))
        .ok()
        .filter(|path| !path.as_os_str().is_empty());
    Some((name, cwd))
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

        let mut info: libc::proc_vnodepathinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_vnodepathinfo>() as i32;
        let got = libc::proc_pidinfo(
            pid,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            (&raw mut info).cast(),
            size,
        );
        let cwd = (got == size)
            .then(|| {
                let bytes: Vec<u8> = info
                    .pvi_cdir
                    .vip_path
                    .iter()
                    .flatten()
                    .map(|&c| c as u8)
                    .take_while(|&c| c != 0)
                    .collect();
                PathBuf::from(String::from_utf8_lossy(&bytes).into_owned())
            })
            .filter(|path| !path.as_os_str().is_empty());
        Some((name, cwd))
    }
}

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
    fn process_arguments_are_read_from_the_buffer() {
        let mut buffer = 3_i32.to_ne_bytes().to_vec();
        buffer.extend_from_slice(b"/bin/echo\0\0\0echo\0a\0b\0HOME=/\0");
        assert_eq!(parse_args(&buffer).unwrap(), args(&["echo", "a", "b"]));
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

    #[test]
    fn the_foreground_process_of_this_process_can_be_read() {
        let args = process_args(std::process::id() as libc::pid_t).unwrap();
        assert!(!args.is_empty());
    }
}
