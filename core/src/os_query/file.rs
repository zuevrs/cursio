//! What a file or a folder is on its disk, whatever it is called.

use super::{FileTime, Handle};
use std::os::windows::io::AsRawHandle as _;
use std::path::Path;

/// `BY_HANDLE_FILE_INFORMATION`: what a file is on its volume, among other things.
#[repr(C)]
#[derive(Default)]
struct FileInformation {
    attributes: u32,
    created: FileTime,
    accessed: FileTime,
    written: FileTime,
    volume_serial: u32,
    size_high: u32,
    size_low: u32,
    links: u32,
    index_high: u32,
    index_low: u32,
}

const _: () = assert!(std::mem::size_of::<FileInformation>() == 52);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandle(file: Handle, information: *mut FileInformation) -> i32;
}

/// `FILE_FLAG_BACKUP_SEMANTICS`: the flag that lets a folder be opened as a file is.
const BACKUP_SEMANTICS: u32 = 0x0200_0000;

/// What a folder or a file is on its disk, whatever it is called: the serial number of its volume and its number on it, which are the same through a junction, a link, a `..`, a trailing backslash and the other case of
/// a name. A folder is opened for it as a file is (`FILE_FLAG_BACKUP_SEMANTICS`) and with no right to read or write it, so that nothing that holds it open is in the way. None where it is not there or the volume
/// gives no number (one that says all zeros has none to tell two files apart by).
pub fn file_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let opened = std::fs::OpenOptions::new().access_mode(0).custom_flags(BACKUP_SEMANTICS).open(path).ok()?;
    held_identity(&opened)
}

/// What a file that is open is on its disk: the two numbers that `file_identity` gives for a name that leads to it, so that a name can be asked whether it still leads to the file that is held. None where the
/// volume gives no number.
pub fn held_identity(opened: &std::fs::File) -> Option<(u64, u64)> {
    let mut information = FileInformation::default();
    // SAFETY: the file is open for the call, and `information` is memory of ours of the size that the system says.
    let told = unsafe { GetFileInformationByHandle(opened.as_raw_handle(), &mut information) };
    if told == 0 {
        return None;
    }
    let index = (u64::from(information.index_high) << 32) | u64::from(information.index_low);
    (information.volume_serial != 0 || index != 0).then_some((u64::from(information.volume_serial), index))
}
