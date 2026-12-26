//! The message that waits for its moment, in a file, so that a window that ends does not take it with it (`send_later`).
//!
//! It is the sibling of the file of the messages that may not have arrived (`sends_kept`) and is read the same way: one file for each Thread, named by the checksum of a key that the Thread's draft
//! is kept by (`chat-session:` and `chat-pane:`), so that no character of a path or a session reaches the file system, and the same file under every key of the Thread. It holds the person's words,
//! so it is private to them (0600, as a draft is). It holds names, times and the sizes and times of files: never a token, the environment, the content of a file or anything of an account but the
//! name of its folder. Nothing is said by reading the file: the message is looked at again by the window (`send_later::verdict`), and a message that was found overdue is held.
//!
//! A restart gives the panes their numbers again, so the file of a pane's key is moved with its pane (`carry`): the files change their names, whole or not at all, and none is written again. A Thread takes only
//! what was set in the conversation that it names, whatever key it finds it under (`ChatView::later_adopt`).
//!
//! The claim is what keeps two windows that hold the same message from saying it twice: the one that makes the file of the message's name first (`claim`) says it, and the other finds it taken.
//! The file stays until the message is dealt with (`release`), so a window that ends after the claim and before the hand-over leaves a claim that nobody can take again.

use crate::send_later::Later;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// The version of the file's shape.
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Stored {
    v: u32,
    later: Vec<Later>,
}

/// Where the files of the messages are, under the state folder.
pub fn folder(state: &Path) -> PathBuf {
    state.join("later")
}

/// The file of one Thread's message: named by the checksum of its key (`sends_kept::path` does the same).
pub fn path(state: &Path, key: &str) -> PathBuf {
    folder(state).join(format!("{:016x}.later.json", crate::scrollsave::checksum(key.as_bytes())))
}

/// Writes the message under each of `keys`, or lets the files go where there is none. The write does not wait for the disk (`atomic_file::write_quick`): it is made on the window's own thread at
/// every change of the message.
pub fn write_in(state: &Path, keys: &[String], later: Option<&Later>) -> std::io::Result<()> {
    let Some(later) = later else {
        clear_in(state, keys);
        return Ok(());
    };
    let bytes = serde_json::to_vec(&Stored { v: VERSION, later: vec![later.clone()] }).map_err(std::io::Error::other)?;
    let mut last = Ok(());
    for key in keys.iter().filter(|key| !key.is_empty()) {
        let target = path(state, key);
        let fresh = !target.exists();
        match crate::atomic_file::write_quick(&target, &bytes, crate::atomic_file::PRIVATE) {
            Ok(()) if fresh => sweep(state),
            Ok(()) => {}
            Err(error) => last = Err(error),
        }
    }
    last
}

/// The messages of the first of `keys` that has some. A file that cannot be read is kept aside (`NAME.bad`) before the next write takes its place, as every table of Cursio's is.
pub fn read_in(state: &Path, keys: &[String]) -> Vec<Later> {
    for key in keys.iter().filter(|key| !key.is_empty()) {
        let target = path(state, key);
        let Ok(bytes) = fs::read(&target) else { continue };
        if bytes.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Stored>(&bytes) {
            Ok(stored) if !stored.later.is_empty() => return stored.later,
            Ok(_) => {}
            Err(_) => crate::atomic_file::keep_what_cannot_be_read::<Stored>(&target),
        }
    }
    Vec::new()
}

/// Lets the files of `keys` go.
pub fn clear_in(state: &Path, keys: &[String]) {
    for key in keys.iter().filter(|key| !key.is_empty()) {
        let _ = fs::remove_file(path(state, key));
    }
}

/// The messages that a restart left under the keys that the panes had go to the keys that the panes have now, ALL AT ONCE (`ChatView::carry_drafts_of_a_restart`): `moved` is each old key with the key of the pane
/// that was made from it. The new server numbers the panes again from the start, so the key of one pane is very often the key that another had, and two panes may have changed places.
///
/// The files are MOVED by name and never written again: no copy of a person's words is made anywhere, not for a moment, and no file is ever half there. Every file that is to move, and every file that stands where one
/// is to be put, is first set aside under a name of its own (`NAME.PID-N.moving`) and then each is put under its new name. A step that the system refuses is taken back, and so are the ones before it, in the order
/// that they were made, and the carry says so: the folder is as it was, and the same carry asked again does what it was asked, once. What stands under a new key is the message of the pane that came from the old one, or
/// nothing (the number that a pane that is gone left a message under is nobody's message), and the file of a key that no pane has now is let go of with the move. Two panes given one number, one pane given two, or a folder where
/// a file should be refuse the carry before anything is moved. Where the system refuses the steps that take the carry back as well, the files are left whole under the names that they were set aside by, and the Thread
/// that names a conversation still finds its message under the key of its session, which no number moves (`sweep` lets the pieces go once they are old).
///
/// A carry that went through is not made again: what stood under a key was moved on, and the same words asked a second time would move it once more.
#[cfg(test)]
pub fn carry(state: &Path, moved: &[(String, String)]) -> std::io::Result<()> {
    carry_by(state, moved, |from, to| crate::os_fs::rename_over_quick(from, to))
}

/// `carry` with the rename that moves a file given, so that a test can have the system refuse any step of it, a step that takes the carry back included.
#[cfg(test)]
fn carry_by(state: &Path, moved: &[(String, String)], rename: impl FnMut(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    // Each pair once, and no key in two places on either side: where two panes are given one number, or one pane two, nobody can say whose a file is.
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for (old, new) in moved.iter().filter(|(old, new)| !old.is_empty() && !new.is_empty()) {
        if pairs.contains(&(old.as_str(), new.as_str())) {
            continue;
        }
        if pairs.iter().any(|&(was, now)| was == old.as_str() || now == new.as_str()) {
            return Err(Error::new(ErrorKind::InvalidInput, "two panes are given one number, or one pane two"));
        }
        pairs.push((old.as_str(), new.as_str()));
    }
    // A pane that kept its number moves nothing.
    pairs.retain(|(old, new)| old != new);
    let files = pairs.into_iter().map(|(old, new)| (path(state, old), path(state, new))).collect::<Vec<_>>();
    carry_files(&files, &[], rename)
}

/// A restart has to roll the composer, uncertain sends and timers back together.
/// Retired slots have no incoming file but must participate in the same rollback.
pub(crate) fn carry_files(
    pairs: &[(PathBuf, PathBuf)],
    retired: &[PathBuf],
    mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let mut origins = std::collections::BTreeSet::new();
    let mut destinations = std::collections::BTreeSet::new();
    for (from, to) in pairs {
        if !origins.insert(from) || !destinations.insert(to) {
            return Err(Error::from(ErrorKind::InvalidInput));
        }
    }
    let mut files = std::collections::BTreeSet::new();
    files.extend(origins.iter().copied());
    files.extend(destinations);
    files.extend(retired);
    // What stands in the way is found before any file moves: a folder where a file should be refuses the whole carry.
    let mut present: Vec<PathBuf> = Vec::new();
    for file in files {
        match fs::symlink_metadata(&file) {
            Ok(meta) if meta.is_symlink() => return Err(Error::from(ErrorKind::InvalidData)),
            Ok(meta) if meta.is_dir() => return Err(Error::new(ErrorKind::IsADirectory, "a folder stands where the file of a message should be")),
            Ok(_) => present.push(file.clone()),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    let (mut aside, mut placed) = (Vec::new(), Vec::new());
    if let Err(error) = set_aside_and_put(pairs, &present, &mut aside, &mut placed, &mut rename) {
        take_back(&placed, &aside, &mut rename);
        return Err(error);
    }
    // What is still set aside is the file of a number that now holds another message, or none: it is let go of. A piece that cannot be is old soon enough for `sweep`.
    for (here, there) in &aside {
        if !origins.contains(here) {
            let _ = fs::remove_file(there);
        }
    }
    Ok(())
}

/// The two steps of a carry. Every file in `present` is set aside under a name of its own, so that every number that is to be given a file is free; then the file of each `pairs` old key is put under its new one.
/// What was done is told as it is done, `aside` as (where it stood, where it is) and `placed` as (where it was set aside, where it stands), so that a step that fails can be taken back (`take_back`).
fn set_aside_and_put(
    pairs: &[(PathBuf, PathBuf)],
    present: &[PathBuf],
    aside: &mut Vec<(PathBuf, PathBuf)>,
    placed: &mut Vec<(PathBuf, PathBuf)>,
    rename: &mut impl FnMut(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for here in present {
        let there = aside_of(here);
        rename(here, &there)?;
        // The piece is as old as the move, as the file that a write makes is, so that the sweep of a window that is at work in the same folder does not take it for one that nobody has touched for weeks.
        let _ = touch(&there);
        aside.push((here.clone(), there));
    }
    for (from, to) in pairs {
        let Some((_, there)) = aside.iter().find(|(here, _)| here == from) else { continue };
        if fs::symlink_metadata(to).is_ok() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a file stands where a message is to be put"));
        }
        rename(there, to)?;
        placed.push((there.clone(), to.clone()));
    }
    Ok(())
}

/// A carry that stopped is taken back in the order that it was made: what was put is picked up, and what was set aside is put where it stood, never over a file that has come to stand there. A step that is
/// refused again is passed over, so that what is left is whole under a name of its own and not under the name of another's file.
fn take_back(placed: &[(PathBuf, PathBuf)], aside: &[(PathBuf, PathBuf)], rename: &mut impl FnMut(&Path, &Path) -> std::io::Result<()>) {
    for (there, to) in placed.iter().rev() {
        let _ = rename(to, there);
    }
    for (here, there) in aside.iter().rev() {
        if matches!(fs::symlink_metadata(here), Err(error) if error.kind() == std::io::ErrorKind::NotFound) {
            let _ = rename(there, here);
        }
    }
}

/// The name that a file is set aside under while a carry is at work: its own, with the program and a count, so that no other carry, of this program or of another, meets it.
fn aside_of(file: &Path) -> PathBuf {
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{}.moving", std::process::id(), MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    file.with_file_name(name)
}

/// The file is told to have been touched now, which changes none of what it holds.
fn touch(file: &Path) -> std::io::Result<()> {
    fs::OpenOptions::new().write(true).open(file)?.set_modified(std::time::SystemTime::now())
}

/// What a press for the right to say a message found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// It is this window's to say.
    Won,
    /// Another window, or an earlier run that ended on the way, has it.
    Lost,
}

fn claim_path(state: &Path, id: &str) -> PathBuf {
    folder(state).join(format!("{}.claim", id.replace(['/', '\\', '.'], "_")))
}

/// Takes the right to say the message `id`: the file of its name is made, and only one maker of it wins. A disk that cannot be written to cannot hold another window's claim either, so a claim
/// that cannot be made for that reason is won: a message is not lost for a disk's fault.
pub fn claim(state: &Path, id: &str) -> Claim {
    let target = claim_path(state, id);
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match fs::OpenOptions::new().write(true).create_new(true).open(&target) {
        Ok(_) => Claim::Won,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Claim::Lost,
        Err(_) => Claim::Won,
    }
}

/// Lets the claim of the message `id` go: it was dealt with.
pub fn release(state: &Path, id: &str) {
    let _ = fs::remove_file(claim_path(state, id));
}

/// The files that nothing has touched for as long as a draft is kept go, with the pieces that a write that was cut short left (`.part`), the ones that a carry that was cut short left (`.moving`) and the claims
/// of messages that nobody dealt with. A file is looked at when a new one is made, which is when the folder grows.
pub fn sweep(state: &Path) {
    let Ok(entries) = fs::read_dir(folder(state)) else { return };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let file = entry.path();
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else { continue };
        let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else { continue };
        let age = now.duration_since(modified).unwrap_or_default();
        let old = ((name.ends_with(".later.json") || name.ends_with(".claim")) && age > crate::scrollsave::MAX_AGE)
            || ((name.ends_with(".part") || name.ends_with(".moving")) && age > std::time::Duration::from_secs(60));
        if old {
            let _ = fs::remove_file(&file);
        }
    }
}

#[cfg(test)]
#[path = "later_kept_tests.rs"]
mod tests;
