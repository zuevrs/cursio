//! The room that a file takes on its disk (`disk_of`), which is what Settings counts of Cursio's own folder: where a Unix counts the blocks that the system gave the file, Windows counts the size on disk that the properties of a file say, the
//! length of the file as the system keeps it (a compressed or a sparse file takes less than its length) rounded up to the whole clusters that the volume gives. A file of ten bytes takes a cluster, a file that is nearly all hole takes
//! only what was written of it.

use super::*;
use crate::testkit::scratch::Scratch;

/// A file marked as one that may have holes, the way a program that keeps a big file of which little is written does it (`FSCTL_SET_SPARSE`).
#[cfg(windows)]
mod sparse {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle as _;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn DeviceIoControl(
            device: *mut c_void,
            code: u32,
            input: *const c_void,
            input_size: u32,
            output: *mut c_void,
            output_size: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }

    const FSCTL_SET_SPARSE: u32 = 0x0009_00C4;

    /// Whether the volume took the mark.
    pub fn mark(file: &std::fs::File) -> bool {
        let mut returned = 0_u32;
        // SAFETY: the file is open for the call, nothing is passed in or out, and `returned` is memory of ours that the call fills in.
        unsafe { DeviceIoControl(file.as_raw_handle(), FSCTL_SET_SPARSE, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut returned, std::ptr::null_mut()) != 0 }
    }
}

#[cfg(windows)]
#[test]
fn a_sparse_file_is_counted_for_the_room_it_takes_and_not_for_its_length() {
    use std::io::{Seek as _, SeekFrom, Write as _};
    const LENGTH: u64 = 256 * 1024 * 1024;
    let scratch = Scratch::new("room-sparse");
    let root = scratch.create();
    std::fs::create_dir_all(root.join("logs")).expect("a folder");
    let mut file = std::fs::File::create(root.join("logs").join("holes.bin")).expect("a file");
    if !sparse::mark(&file) {
        println!("SKIPPED: the volume of the temporary folder keeps no sparse file");
        return;
    }
    // A file as long as this that has only its last block written: the rest is a hole that takes no room.
    file.set_len(LENGTH).expect("the length is made, not written");
    file.seek(SeekFrom::Start(LENGTH - 4096)).expect("the end is looked for");
    file.write_all(&[7_u8; 4096]).expect("the end is written");
    // What is written past the end of a sparse file stays in the cache of the system and has no room on the disk (the size on disk says 0) until the lazy writer or a flush has put it there: it is put there first.
    file.sync_all().expect("the end is put on the disk");
    drop(file);
    let usage = measure(root);
    assert!(usage.total >= 4096, "what was written of it takes room: {usage:?}");
    assert!(usage.total < 8 * 1024 * 1024, "a file of {LENGTH} bytes that is nearly all hole takes what was written of it and not its length: {usage:?}");
}

#[cfg(windows)]
#[test]
fn a_small_file_is_counted_for_the_whole_clusters_that_the_disk_gives_it() {
    let scratch = Scratch::new("room-clusters");
    let root = scratch.create();
    std::fs::create_dir_all(root.join("logs")).expect("a folder");
    std::fs::write(root.join("state.json"), vec![7_u8; 10]).expect("a file of ten bytes");
    std::fs::write(root.join("logs").join("window.log"), vec![7_u8; 5000]).expect("a file of five thousand");
    let usage = measure(root);
    // A disk gives room in clusters, which are a whole number of sectors of at least 512 bytes: ten bytes and five thousand do not make a number that is a multiple of them.
    assert!(usage.total >= 1024 && usage.total.is_multiple_of(512), "the files take whole clusters, and not their lengths (5010 in all): {usage:?}");
}
