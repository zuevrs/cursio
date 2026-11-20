//! The zip of a release, opened (build238, item 2): the program that opens it is the `tar` that the system carries, and what it may write is decided here
//! first, from its own list of the names.
//!
//! WHY `tar` and not the `zip` crate: the crate is not in `Cargo.lock`, and this program is built with no network, so it could neither be fetched nor be shown to pass
//! `cargo deny check` (the licences and the advisories); a crate that opens files that came from the internet is the one to have looked at first. Windows 10 and later
//! carry `tar.exe` (bsdtar, which reads a zip), and a Mac's `/usr/bin/tar` is the same program, so one piece of code opens the zip on both and no crate is added for
//! it. `tar` is asked by its own place (`tar_program`), never by a name: a `tar` that another program put in front of it on the PATH may be GNU's, which cannot read a zip.
//!
//! What `tar` is allowed to do is narrow, and in this order: it LISTS the names (`names_of`); the names are read (`check_names`): a path that leaves the folder
//! (`..`), an absolute one, a drive, a `\`, a stream (`:`), a name that Windows reads as a device, anything that is not plain ASCII, or a folder that is not this
//! build's refuses the WHOLE zip, and nothing has been written; only then is it opened (`extract`), into a folder of its own that nothing runs from, which holds nothing
//! but plain files and folders that the list named when it is done (`only_what_was_named`: a link in a zip is no file of a build). `tar` itself, asked to open and not
//! to keep a path as it is, refuses a `..` and an absolute path as well: that is the second wall, and this list is the first.

use super::{EXE, is_device};
use crate::io_words;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The most entries a zip of a release may name, and the longest path of one. The release has nine entries and paths of 30 letters, so these are far more than it needs
/// and far less than what a hostile zip could fill a disk's folders with.
const MOST_ENTRIES: usize = 256;
const LONGEST_PATH: usize = 200;

/// The `tar` that is asked: the system's own, by its place. On Windows that is `System32\tar.exe` below `SystemRoot`, as `files::explorer_program` has Explorer.
pub(super) fn tar_program() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join("tar.exe")
    } else {
        PathBuf::from("/usr/bin/tar")
    }
}

/// Runs `tar` with these words and gives what it wrote to its output, or in words why it did not end well (what it said of it, first line only).
fn run(words: &[&OsStr]) -> Result<Vec<u8>, String> {
    let output = crate::os_exec::command(tar_program()).args(words).stdin(Stdio::null()).output().map_err(|error| io_words::not_started("tar", &error))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(could_not_read(&output.stderr))
}

/// The sentence for a `tar` that ended with an error: the first line that it wrote to its error output, and no more than a line.
pub(super) fn could_not_read(stderr: &[u8]) -> String {
    let said = String::from_utf8_lossy(stderr);
    let said = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it ended with an error");
    // What a program said is cut between the clusters of its letters and not in one: a flag or an accent that is half there is another letter.
    format!("tar could not read the zip: {}", crate::graphemes::head(said, 160))
}

/// The names that the zip holds, as `tar` lists them: one for each entry.
pub(super) fn names_of(zip: &Path) -> Result<Vec<String>, String> {
    let listing = run(&[OsStr::new("-t"), OsStr::new("-f"), zip.as_os_str()])?;
    Ok(String::from_utf8_lossy(&listing).lines().map(|line| line.trim_end_matches('\r').to_string()).filter(|line| !line.is_empty()).collect())
}

/// A name as the sentence shows it: its first 60 letters, cut where a whole cluster ends (a flag or an accent that is half there is another letter), and then
/// escaped, so that no escape is cut in two either.
fn shown(name: &str) -> String {
    crate::graphemes::head(name, 60).escape_debug().collect()
}

/// Reads the names of a zip that is to be the build `version`: the whole zip is refused, with the name in the sentence, at the first that is not plain, or that is
/// outside the folder of this build. A file at the root of the zip (the launcher, the small program, the pointer and the words for the person: `release/windows/package.ps1`)
/// is a name and nothing more: an update never replaces them, so only the folder of the build is moved out of the folder of the try. The program of the build must be in the zip.
pub(super) fn check_names(version: &str, names: &[String]) -> Result<(), String> {
    if names.is_empty() {
        return Err("the zip holds nothing".to_string());
    }
    if names.len() > MOST_ENTRIES {
        return Err(format!("the zip names {} files, which no release does", names.len()));
    }
    let mut has_program = false;
    for name in names {
        let path = name.strip_suffix('/').unwrap_or(name);
        let plain = !path.is_empty() && name.len() <= LONGEST_PATH && name.bytes().all(|byte| (byte.is_ascii_graphic() || byte == b' ') && !b"\\:<>\"|?*".contains(&byte));
        if !plain || name.starts_with('/') {
            return Err(format!("the zip has a path that is not plain: {}", shown(name)));
        }
        let parts: Vec<&str> = path.split('/').collect();
        if parts.iter().any(|part| part.is_empty() || *part == "." || *part == ".." || part.ends_with('.') || part.ends_with(' ') || is_device(part)) {
            return Err(format!("the zip has a path that leaves its folder or that Windows reads in another way: {}", shown(name)));
        }
        match parts.as_slice() {
            [_] if !name.ends_with('/') => {}
            [folder, rest @ ..] if *folder == version => has_program |= rest == [EXE] && !name.ends_with('/'),
            _ => return Err(format!("the zip has {}, which is not in the folder of build {version}", shown(name))),
        }
    }
    if !has_program {
        return Err(format!("the zip holds no {version}/{EXE}"));
    }
    Ok(())
}

/// Opens the zip into `into`, which is empty and is the folder of this try alone. Nothing that is already there is written over.
pub(super) fn extract(zip: &Path, into: &Path) -> Result<(), String> {
    run(&[OsStr::new("-x"), OsStr::new("-k"), OsStr::new("-f"), zip.as_os_str(), OsStr::new("-C"), into.as_os_str()]).map(|_| ())
}

/// Whether what `tar` wrote into `dir` is what the list named and nothing else, and all of it plain files and plain folders: a link (or anything else that is neither) is
/// no part of a build, and a path that the list did not name (a zip whose entries are called one thing in its list and another where they are read) is the sign of a zip
/// that is not what it says. Either refuses the zip, and the folder that was written is taken away by the caller.
pub(super) fn only_what_was_named(dir: &Path, names: &[String]) -> Result<(), String> {
    let mut named = std::collections::BTreeSet::new();
    for name in names {
        let mut at = String::new();
        for part in name.strip_suffix('/').unwrap_or(name).split('/') {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(part);
            named.insert(at.clone());
        }
    }
    walk(dir, "", &named)
}

/// One folder of `only_what_was_named`: `within` is the path of `dir` from the folder that was opened, written with `/`.
fn walk(dir: &Path, within: &str, named: &std::collections::BTreeSet<String>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|error| io_words::why(&error))?.flatten() {
        let kind = entry.file_type().map_err(|error| io_words::why(&error))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let here = if within.is_empty() { name } else { format!("{within}/{name}") };
        if kind.is_symlink() || !(kind.is_file() || kind.is_dir()) {
            return Err(format!("the zip holds a link or another thing that is no file: {}", shown(&here)));
        }
        if !named.contains(&here) {
            return Err(format!("the zip wrote {}, which its list did not name", shown(&here)));
        }
        if kind.is_dir() {
            walk(&entry.path(), &here, named)?;
        }
    }
    Ok(())
}
