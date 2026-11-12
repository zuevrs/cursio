//! The browser of the agents on Windows: where a Chromium is (the folders its installers use, the names that a folder of the PATH has it by, and the
//! registry's `App Paths`), asked in the order that is told here and never anywhere else.
//!
//! What can be told on any system (the order, the way the registry's words become a path) is plain functions of what they are given, so that a test on
//! a Mac holds them; only what asks Windows (`Places::here`, the registry) is Windows'. The registry is only read, and no key of it is written.

use std::ffi::OsStr;
use std::path::PathBuf;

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
        if said != 0 || size < 2 || size > MOST {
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
