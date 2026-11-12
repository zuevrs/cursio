//! The browser of the agents on Windows: where a Chromium is (the folders its installers use, the names that a folder of the PATH has it by, and the
//! registry's `App Paths`), asked in the order that is told here and never anywhere else; and how it is started with the pipe that the host talks to it on.
//!
//! A Unix gives the browser its pipe as the descriptors 3 and 4. Windows has no such numbers to give: a Chromium there is told the numbers of two HANDLES that
//! it inherits (`--remote-debugging-pipe --remote-debugging-io-pipes=READ,WRITE`), and the host's own ends of the two pipes are the ones that no program inherits.
//! The browser is started in a job that ends everything of it with the host, however the host ends, as a Unix host cleans up after a browser that was left.
//!
//! What can be told on any system (the order, the way the registry's words become a path, the words of the command line) is plain functions of what they are
//! given, so that a test on a Mac holds them; only what asks Windows (`Places::here`, the registry, the handles, the job) is Windows'. The registry is only
//! read, and no key of it is written.

use std::ffi::OsStr;
#[cfg(windows)]
use std::fs::File;
#[cfg(windows)]
use std::os::windows::io::{AsRawHandle as _, OwnedHandle};
#[cfg(any(windows, test))]
use std::path::Path;
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Child;
#[cfg(any(windows, test))]
use std::process::{Command, Stdio};
#[cfg(windows)]
use std::sync::Mutex;

/// The Chromium browsers that a Windows has, in the order that the agents' browser is looked for: Chrome, Edge, Brave, Chromium, Vivaldi. Each is where its installer
/// puts it below a folder of programs, one name at a time. Edge is on every Windows 10 and 11, so a computer that has no other has a browser.
const PROGRAMS: [&[&str]; 5] = [
    &["Google", "Chrome", "Application", "chrome.exe"],
    &["Microsoft", "Edge", "Application", "msedge.exe"],
    &["BraveSoftware", "Brave-Browser", "Application", "brave.exe"],
    &["Chromium", "Application", "chrome.exe"],
    &["Vivaldi", "Application", "vivaldi.exe"],
];

/// What a folder of the PATH may have a browser by (a portable or a package manager's install puts one there), in the same order. A program of Windows is
/// found by its name with the ending: `chrome` is no file.
const NAMES: [&str; 5] = ["chrome.exe", "msedge.exe", "brave.exe", "chromium.exe", "vivaldi.exe"];

/// What a Windows has to say of where a browser is, found out (`Places::here`) before it is put in order (`candidates`), so that the order is a plain function.
#[derive(Debug, Default)]
pub(super) struct Places {
    /// `%ProgramFiles%` (every user), `%ProgramFiles(x86)%` (a 32-bit program) and `%LocalAppData%` (one person's install), in this order, those that the system has.
    pub folders: Vec<PathBuf>,
    /// The programs that `App Paths` of `chrome.exe` and of `msedge.exe` name, for an install that is in none of the folders above (another drive, a portable copy
    /// that registered itself).
    pub registered: Vec<PathBuf>,
}

/// Where a browser may be on Windows, in the order it is looked for: each program, Chrome first, in each of the folders of programs; then the names that the
/// folders of the PATH have; then what the registry names.
pub(super) fn candidates(places: &Places, path: Option<&OsStr>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for parts in PROGRAMS {
        for folder in &places.folders {
            paths.push(parts.iter().fold(folder.clone(), |at, part| at.join(part)));
        }
    }
    if let Some(path) = path {
        for name in NAMES {
            for dir in crate::agents::path_dirs(path) {
                paths.push(dir.join(name));
            }
        }
    }
    paths.extend(places.registered.iter().cloned());
    paths
}

/// A program as `App Paths` says it: the registry keeps text, and some installers wrap the path in quotes. None for a value with nothing in it.
#[cfg(any(windows, test))]
pub(super) fn registered_path(said: &str) -> Option<PathBuf> {
    let said = said.trim().trim_matches('"').trim();
    (!said.is_empty()).then(|| PathBuf::from(said))
}

#[cfg(windows)]
impl Places {
    /// What this Windows has: the three folders, by the variables that name them (a folder that no variable names is not made up), and what the registry says of
    /// Chrome and of Edge. Each place is there once.
    pub(super) fn here() -> Places {
        let mut places = Places::default();
        for name in ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"] {
            let Some(folder) = std::env::var_os(name).filter(|folder| !folder.is_empty()).map(PathBuf::from) else { continue };
            if !places.folders.contains(&folder) {
                places.folders.push(folder);
            }
        }
        for program in ["chrome.exe", "msedge.exe"] {
            for path in registered(program) {
                if !places.registered.contains(&path) {
                    places.registered.push(path);
                }
            }
        }
        places
    }
}

/// What `App Paths` names for `program` (`chrome.exe`), in every place that it is read (for every user as a 64-bit and as a 32-bit program sees it, and for the
/// person), each path once. Nothing for a program that the registry does not know.
#[cfg(windows)]
pub(super) fn registered(program: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for (hive, view) in registry::READ {
        let Some(path) = registry::app_path(hive, program, view).as_deref().and_then(registered_path) else { continue };
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

// ---- starting the browser on its pipe ---------------------------------------------------

/// The two flags that hand a browser its DevTools pipe on Windows: the numbers (in decimal) of the two handles that it inherits, the one that it reads what it
/// is asked on and the one that it writes what it says to, in that order.
#[cfg(any(windows, test))]
pub(super) fn pipe_flags(read: usize, write: usize) -> [String; 2] {
    ["--remote-debugging-pipe".to_string(), format!("--remote-debugging-io-pipes={read},{write}")]
}

/// The command that runs `browser` for the agents, before it is given its pipe (`start_with_pipes`): the profile folder `dir` that is its own, what every system
/// tells it (`super::FLAGS`), no window of its own when it is not `headed` (`--headless=new` has none to show: nothing of it is on the screen or in the taskbar)
/// and its own when it is, and nothing to read or write on the standard handles. None of the flags that are for a Mac or a Linux (the keychain, the password
/// store, the sandbox of a container) is among them.
#[cfg(any(windows, test))]
pub(super) fn command_for(browser: &Path, dir: &Path, headed: bool) -> Command {
    let mut command = crate::os_exec::command(browser);
    command.arg(format!("--user-data-dir={}", dir.display())).args(super::FLAGS);
    if !headed {
        command.arg("--headless=new");
    }
    command.arg("about:blank").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// What the host has of a browser that it started: the browser, and its own two ends of the pipe that they talk on.
#[cfg(windows)]
pub(super) struct Started {
    pub child: Child,
    /// Where the host writes what it asks of the browser.
    pub to: File,
    /// Where the host reads what the browser says.
    pub from: File,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetHandleInformation(handle: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
    #[cfg(test)]
    fn GetHandleInformation(handle: *mut std::ffi::c_void, flags: *mut u32) -> i32;
}

/// `HANDLE_FLAG_INHERIT`: a program that is started with the handles of this one has this handle too.
#[cfg(windows)]
const INHERIT: u32 = 0x1;

/// Made one at a time: the browser's ends are inheritable from the moment they are made so until they are closed here, which is after the browser was started, and
/// a program that is started in those moments inherits them too (`CreateProcess` hands on every handle that is inheritable). The host starts nothing else then;
/// this keeps two starts of a browser by one program out of each other's way, which is what a test program does.
#[cfg(windows)]
static INHERITING: Mutex<()> = Mutex::new(());

/// Makes the handle inheritable, or not.
#[cfg(windows)]
fn set_inheritable(handle: &impl std::os::windows::io::AsRawHandle, inheritable: bool) -> std::io::Result<()> {
    // SAFETY: one flag of a handle that is open (the caller has it) is changed; nothing is closed or moved.
    if unsafe { SetHandleInformation(handle.as_raw_handle(), INHERIT, if inheritable { INHERIT } else { 0 }) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// Whether a program that is started with the handles of this one has `handle` too.
#[cfg(all(windows, test))]
pub(super) fn is_inheritable(handle: &impl std::os::windows::io::AsRawHandle) -> std::io::Result<bool> {
    let mut flags = 0_u32;
    // SAFETY: `flags` can be written, and the handle, which the caller has open, is only asked about.
    if unsafe { GetHandleInformation(handle.as_raw_handle(), &mut flags) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(flags & INHERIT != 0)
}

/// Starts the program of `command` with a pipe in each direction, handed to it by the flags of `pipe_flags`. The pipes that `std::io::pipe` makes are not inherited by
/// any program; the two ends that are the browser's are made inheritable, the browser is started (detached: no console, and none of the standard handles of this program, so
/// that a command that started the host does not wait for the browser to end: `spawn_detached`), and the browser's ends are closed here. What is left is the host's own
/// two ends, which no program has but the host: a browser that ends is then seen to end (what is read from it is at its end) and a host that ends is seen to end by the
/// browser (what it reads is at its end), which is how a Chromium on a pipe knows when to stop.
#[cfg(windows)]
pub(super) fn start_with_pipes(command: &mut Command) -> std::io::Result<Started> {
    let (asked_reads, asked_writes) = std::io::pipe()?;
    let (said_reads, said_writes) = std::io::pipe()?;
    // The ends that are the browser's: it reads what it is asked, and writes what it says.
    let (browser_reads, browser_writes) = (OwnedHandle::from(asked_reads), OwnedHandle::from(said_writes));
    let _alone = INHERITING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    set_inheritable(&browser_reads, true)?;
    set_inheritable(&browser_writes, true)?;
    command.args(pipe_flags(browser_reads.as_raw_handle() as usize, browser_writes.as_raw_handle() as usize));
    let started = crate::os_process::spawn_detached(command);
    // The browser has its own copies now, or it was not started: either way these are not to stay open here.
    drop((browser_reads, browser_writes));
    let child = started?;
    Ok(Started { child, to: File::from(OwnedHandle::from(asked_writes)), from: File::from(OwnedHandle::from(said_reads)) })
}

/// What ends the browser with the host: a job that has the browser and everything that it starts (`guard_group`), which the system ends when the host is gone, however
/// it went, an end by `TerminateProcess` included. None where there is nothing to hold (the browser is gone already: it handed what it was told to a browser that was
/// running on the same profile, and ended) or the system would not; the host goes on without one, as everything that holds a group does.
#[cfg(windows)]
pub(super) fn hold(child: &Child) -> Option<crate::os_process::GroupGuard> {
    crate::os_process::guard_group(child.id() as crate::os_process::Pid).ok()
}

/// The one key of the registry that says where a program that Windows knows by its name is: `App Paths`. It is read and never written.
#[cfg(windows)]
mod registry {
    use std::ffi::c_void;

    /// `HKEY_CURRENT_USER` and `HKEY_LOCAL_MACHINE`, the predefined keys (the constants are sign-extended 32-bit numbers).
    const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    /// `RRF_RT_REG_SZ` and `RRF_RT_REG_EXPAND_SZ`: only a value that is text is read, and one that names a variable (`%ProgramFiles%\...`) comes back with it told.
    const TEXT: u32 = 0x2 | 0x4;
    /// `RRF_SUBKEY_WOW6464KEY` and `RRF_SUBKEY_WOW6432KEY`: the key as a 64-bit program sees it and as a 32-bit one does (a 64-bit Windows keeps both).
    const VIEW_64: u32 = 0x0001_0000;
    const VIEW_32: u32 = 0x0002_0000;
    /// The longest value that is read, in bytes: a path is nowhere near it.
    const MOST: u32 = 64 * 1024;

    /// Where `App Paths` is read: for every user in the two views, and for the person.
    pub(super) const READ: [(isize, u32); 3] = [(LOCAL_MACHINE, VIEW_64), (LOCAL_MACHINE, VIEW_32), (CURRENT_USER, 0)];

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The value that `App Paths\PROGRAM` has in `hive` as the `view` sees it: the path of the program. None where there is no such key or value, or the system said
    /// no for any other reason.
    pub(super) fn app_path(hive: isize, program: &str, view: u32) -> Option<String> {
        let sub_key = wide(&format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{program}"));
        let flags = TEXT | view;
        let mut size = 0_u32;
        // SAFETY: the name is NUL-ended and outlives the call; no value name is given (null), which asks for the key's own value; with no buffer the call only says
        // in `size` how many bytes the value has; the type is not asked for; nothing is written to the registry.
        let said = unsafe { RegGetValueW(hive, sub_key.as_ptr(), std::ptr::null(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) };
        if said != 0 || !(2..=MOST).contains(&size) {
            return None;
        }
        let mut text = vec![0_u16; (size as usize).div_ceil(2)];
        // SAFETY: as above, and `text` has room for the `size` bytes that the call said, which is what it is given.
        let said = unsafe { RegGetValueW(hive, sub_key.as_ptr(), std::ptr::null(), flags, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut size) };
        if said != 0 {
            return None;
        }
        // What is read ends with a NUL that is no part of the path; a value that the key changed between the two calls is cut where its text ends.
        let words = (size as usize / 2).min(text.len());
        let end = text[..words].iter().position(|unit| *unit == 0).unwrap_or(words);
        Some(String::from_utf16_lossy(&text[..end]))
    }
}
