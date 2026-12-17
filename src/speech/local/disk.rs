//! How much room a volume has, asked before a big download and never after it has failed for want of room.

use std::path::Path;

/// The bytes that a program of this person's may still write on the volume that holds `path`, or none when the system does not say. The place need not be there yet: the nearest folder above it
/// that is stands for it (a download is about to make the folder). A quota is not counted as room.
pub fn free_bytes(path: &Path) -> Option<u64> {
    let mut place = path;
    loop {
        if place.exists() {
            return free_in(place);
        }
        match place.parent() {
            // A place by a relative name stands in the folder that the program runs in.
            Some(parent) if parent.as_os_str().is_empty() => return free_in(Path::new(".")),
            Some(parent) => place = parent,
            None => return None,
        }
    }
}

/// `statvfs`: the blocks that are free for a program that is not the system's, times the size of a block.
#[cfg(unix)]
fn free_in(place: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt as _;
    let c_path = CString::new(place.as_os_str().as_bytes()).ok()?;
    let mut vfs: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` is a valid NUL-terminated path and `vfs` points to writable `statvfs` storage.
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut vfs) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    Some((vfs.f_bavail as u64).saturating_mul(vfs.f_frsize as u64))
}

/// `GetDiskFreeSpaceExW`, declared here by hand as `loadmeter` declares the rest of what it takes of Windows: its first number is the room of the person who asks, which a quota cuts down.
#[cfg(windows)]
fn free_in(place: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt as _;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(directory: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    }

    let wide: Vec<u16> = place.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut available, mut total, mut free) = (0u64, 0u64, 0u64);
    // SAFETY: `wide` ends in a NUL and lives for the call; the three numbers are writable.
    let told = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free) };
    (told != 0).then_some(available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn a_folder_that_is_there_has_room_that_is_told() {
        let scratch = Scratch::new("disk-there");
        let free = free_bytes(scratch.create());
        assert!(free.is_some_and(|bytes| bytes > 0), "{free:?}");
    }

    #[test]
    fn a_place_that_is_not_made_yet_is_asked_by_the_folder_above_it() {
        let scratch = Scratch::new("disk-above");
        let there = free_bytes(scratch.create());
        let below = free_bytes(&scratch.path().join("speech").join("models").join("one"));
        assert!(below.is_some(), "the folder above stands for it");
        assert!(there.is_some());
    }

    #[test]
    fn a_relative_place_is_asked_by_the_folder_the_program_runs_in_and_no_place_says_nothing() {
        assert!(free_bytes(&Path::new("no-such-folder-for-speech-room").join("below")).is_some());
        assert_eq!(free_bytes(Path::new("")), None);
    }
}
