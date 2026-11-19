//! Files that a git on Windows cannot tell are changed (b2103). Windows only: where the file system's own `ctime` is the time of the last change (a Mac, a Linux) git sees a write whatever is done to
//! the write time afterwards, and nothing here is built.
//!
//! WHAT IS WRONG. Git tells a file of the working tree from the entry of its index by the size and the times that the entry kept. The one time that is not the file's write time, `st_ctime`, is
//! the time that the file was MADE in git for Windows (it reads `ftCreationTime`), which a write does not move. A file that is written again with as many bytes and has its write time put back
//! by hand (a tool that keeps the times of what it copies, a build that sets a file to the time of its source: `utime`) is the same file to git, and the warm snapshot, which works on the index
//! of the one before it, kept the old text: the turn did not have the change, and Undo All did not put the file back.
//!
//! THE RULE (decided; the other was a hash of the words). NTFS keeps a time that does move with every write, whatever is done to the write time after it: the file's CHANGE time (`ChangeTime`,
//! which `std` has no stable call for, so it is asked of the system by hand, as `os_fs` asks it for random bytes). A file whose entry says what the file says now (the size, and the second of the
//! write time) but whose change time is later than the INDEX FILE's own time was written after the index was, and git cannot see it: its entry is taken out of the copy of the index with
//! `update-index --force-remove`, so that the `add -A` after it has no entry to go by and reads the file. (`update-index --add` is no way: it goes by the stat as `add` does, and finds the
//! entry up to date; that was the first try, and the test of this file was red with it.) Where the system has no change time (a file system that keeps none says 0) there is no suspect, and
//! the snapshot is what it was. The hash of the words of every file whose stat says that nothing happened was not taken: it reads every such file at each snapshot, and a project's files are
//! most of what a snapshot of a warm project did not read.
//!
//! WHAT IT COSTS. One open of each file of the index that is a plain file (the first look is of its size and the second of its time, which the open gives with the change time), at the most
//! `MOST_LOOKED_AT` of them: a project of more files than that is looked at no more than it was. No call to git more than before for a turn that has no such file (`warm_turn_calls_tests`),
//! and one `update-index` for the files that are suspects, which are the files that were written after the last snapshot with their time put back, and the files that a program touched
//! without a change (they are read, and found to be the same: the tree is the same).
//!
//! THE LOOK. The rule above is reached only when a tree is made. A folder whose files look as they did when a tree was made of it has that tree (`Looks`, `kept_trees`), and none of the numbers of
//! a file's stat moves with a write that puts the write time back (the `ctime` of `os_fs` is the write time here), so that the kept tree was taken for a folder with such a file in it and the rule was
//! never asked. The look has the change time of each file too, for a folder of no more files than `MOST_LOOKED_AT` (`restored_looks_tests`).
//! WHY THE LIMIT IS NOT RAISED. Measured on one PC over 46,854 files of one folder (three passes): the open that `looked_at` makes took 0.25 to 0.40 ms for each file, and the
//! `symlink_metadata` that the survey makes of each file anyway 0.27 to 0.55 ms. So the look at `MOST_LOOKED_AT` files adds 5 to 8 s to a snapshot of such a project, and a limit at the 50,000
//! files that a snapshot is made for (`MAX_FILES`) would add 12 to 20 s to every snapshot, most of it for files that nothing wrote. A project of more files than the limit is looked at no
//! more than it was, and what that leaves unseen is a file that is written again with as many bytes and has its write time put back: the snapshot does not have the new text, and the
//! undo of that turn does not put the file back. The way to a higher limit is to ask for the change times a folder at a time (`FileIdBothDirectoryInfo` carries it for every entry of a folder in
//! one call), one call for a folder in place of an open for a file; that is not done here.

use std::ffi::c_void;
use std::os::windows::io::AsRawHandle as _;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The most files of an index that are looked at. Each is opened once, and a project of more files than this is not made slower by it: it keeps what it had.
pub(super) const MOST_LOOKED_AT: usize = 20_000;

/// What an entry of the index keeps of a plain file that git goes by: its name (as git writes it, with `/`), its size and the second of its write time.
pub(super) struct Kept {
    pub(super) path: Vec<u8>,
    pub(super) size: u32,
    pub(super) seconds: u32,
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// A number of the index of version 4 (git's own: each byte after the first adds one before it is shifted), and how many bytes it took.
fn varint(bytes: &[u8]) -> Option<(usize, usize)> {
    let first = *bytes.first()?;
    let (mut value, mut used, mut byte) = ((first & 127) as usize, 1, first);
    while byte & 128 != 0 {
        byte = *bytes.get(used)?;
        used += 1;
        value = value.checked_add(1)?.checked_mul(128)?.checked_add((byte & 127) as usize)?;
    }
    Some((value, used))
}

/// The plain files of an index file (versions 2, 3 and 4): at stage 0, that git is not told to take as unchanged or to leave out of the folder, and that are no link and no folder of
/// another repository. None where the file is not an index that can be read as one, or has more entries than `MOST_LOOKED_AT`: the snapshot is then what it was.
pub(super) fn kept_of(index: &[u8]) -> Option<Vec<Kept>> {
    if index.get(..4)? != b"DIRC" {
        return None;
    }
    let version = be32(index, 4)?;
    let count = be32(index, 8)? as usize;
    if !(2..=4).contains(&version) || count > MOST_LOOKED_AT {
        return None;
    }
    // The checksum is the last twenty bytes, and what comes after the entries (the extensions) is not read.
    let end = index.len().checked_sub(20)?;
    let (mut at, mut name, mut kept) = (12usize, Vec::<u8>::new(), Vec::new());
    for _ in 0..count {
        let start = at;
        let (seconds, mode, size, flags) = (be32(index, at + 8)?, be32(index, at + 24)?, be32(index, at + 36)?, be16(index, at + 60)?);
        at += 62;
        // Version 3 and 4 have two more bytes of flags in an entry that says so.
        let extended = if version >= 3 && flags & 0x4000 != 0 {
            let more = be16(index, at)?;
            at += 2;
            more
        } else {
            0
        };
        let rest = index.get(..end)?.get(at..)?;
        if version == 4 {
            // The name is the end of the one before it, cut by as many bytes as the number says, and the rest of it, and no padding.
            let (cut, used) = varint(rest)?;
            let tail = rest.get(used..)?;
            let stop = tail.iter().position(|byte| *byte == 0)?;
            name.truncate(name.len().checked_sub(cut)?);
            name.extend_from_slice(&tail[..stop]);
            at += used + stop + 1;
        } else {
            let stop = rest.iter().position(|byte| *byte == 0)?;
            name.clear();
            name.extend_from_slice(&rest[..stop]);
            // Padded with NULs to a multiple of eight bytes, and always with one.
            at = start + ((at - start + stop + 8) & !7);
        }
        let stage = (flags >> 12) & 3;
        let (assume_unchanged, skip_worktree, intent_to_add) = (flags & 0x8000 != 0, extended & 0x4000 != 0, extended & 0x2000 != 0);
        let plain_file = mode & 0o170000 == 0o100000;
        if stage == 0 && plain_file && !assume_unchanged && !skip_worktree && !intent_to_add {
            kept.push(Kept { path: name.clone(), size, seconds });
        }
    }
    (at <= end).then_some(kept)
}

/// What the system says of a file now: its size, the second of its write time, and its change time.
pub(super) struct Looked {
    size: u32,
    seconds: u32,
    pub(super) changed: SystemTime,
}

/// `FILE_BASIC_INFO`: four times of 100 ns since 1601 and the attributes (with the four bytes that make the whole eight-aligned). The system fills all of it, and the change time is read.
#[repr(C)]
struct BasicInfo {
    _created: i64,
    _accessed: i64,
    _written: i64,
    changed: i64,
    _attributes: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandleEx(file: *mut c_void, class: i32, info: *mut c_void, size: u32) -> i32;
}

/// `FileBasicInfo`, the class of `FILE_BASIC_INFO`.
const FILE_BASIC_INFO: i32 = 0;
/// The right to read the attributes of a file: all that a look needs, so that a file that a program holds open to write (or one that nothing may read) is looked at all the same.
const READ_ATTRIBUTES: u32 = 0x0080;
/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`.
const SHARE_ALL: u32 = 0x0000_0007;
/// What lets a folder be opened, and a link be opened as itself.
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
/// The 100 ns between 1601 and 1970, where Windows counts its times from and the rest of the world counts from.
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

/// A time as the system keeps it, and none where it keeps none (a file system with no change time says 0).
fn from_ticks(ticks: i64) -> Option<SystemTime> {
    let since = u64::try_from(ticks.checked_sub(UNIX_EPOCH_TICKS)?).ok()?;
    UNIX_EPOCH.checked_add(Duration::new(since / 10_000_000, (since % 10_000_000) as u32 * 100))
}

/// The change time of an open file.
fn changed_at(file: &std::fs::File) -> Option<SystemTime> {
    let mut info = BasicInfo { _created: 0, _accessed: 0, _written: 0, changed: 0, _attributes: 0 };
    // SAFETY: `info` is as large as the class `FileBasicInfo` is and can be written, and the handle is open for as long as `file` is.
    let done = unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), FILE_BASIC_INFO, (&mut info as *mut BasicInfo).cast(), size_of::<BasicInfo>() as u32) };
    if done == 0 {
        return None;
    }
    from_ticks(info.changed)
}

/// The file at `path` as the system says it is now, from one open: none for what is not a plain file, or cannot be looked at.
pub(super) fn looked_at(path: &Path) -> Option<Looked> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let file = std::fs::OpenOptions::new().access_mode(READ_ATTRIBUTES).share_mode(SHARE_ALL).custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT).open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let written = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(Looked { size: meta.len() as u32, seconds: written.as_secs() as u32, changed: changed_at(&file)? })
}

/// The change time of the plain file at `path`, in nanoseconds since the epoch: what a write moves whatever is done to the write time after it, so the look of a folder (`Looks`) that has it
/// is not the look it had before a file was written again with as many bytes and its time put back. None for what is no plain file, cannot be looked at, or has no change time.
pub(super) fn change_nanos(path: &Path) -> Option<u128> {
    looked_at(path)?.changed.duration_since(UNIX_EPOCH).ok().map(|since| since.as_nanos())
}

/// The files of the index at `index` (a copy of the one that git goes by) that git cannot tell are changed, and are: their entry says what the file says (the size and the second of its
/// write time), and the file's change time is later than the index file's own time, so that it was written after the index was. The names are as the index has them (`/`, no quoting), and
/// none where nothing is found, the index cannot be read as one, or it has more files than `MOST_LOOKED_AT`.
pub(super) fn hidden_writes(top: &Path, index: &Path) -> Vec<Vec<u8>> {
    let (Ok(bytes), Ok(written)) = (std::fs::read(index), std::fs::metadata(index).and_then(|meta| meta.modified())) else {
        return Vec::new();
    };
    let Some(kept) = kept_of(&bytes) else {
        return Vec::new();
    };
    let mut hidden = Vec::new();
    for entry in kept {
        let Some(now) = looked_at(&top.join(crate::os_fs::os_str_from_bytes(&entry.path))) else {
            continue;
        };
        if now.size == entry.size && now.seconds == entry.seconds && now.changed > written {
            hidden.push(entry.path);
        }
    }
    hidden
}

/// Makes the index that is kept for the next snapshot as old as the one that is being made began. A file that is written while the snapshot reads the folder has a change time that is
/// before the end of it and may be after what git read, and the next snapshot would not look at it; git itself goes by the same rule for a time that is not before the index's
/// (it reads such an entry again), so an older index only makes both read more. A failure leaves the time as it is.
pub(super) fn as_old_as(index: &Path, began: SystemTime) {
    let _ = crate::os_fs::set_modified(index, began);
}
