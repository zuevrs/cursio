//! The room that a file takes on its disk, and what the disk gives at a time.

use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCompressedFileSizeW(name: *const u16, high: *mut u32) -> u32;
    fn GetVolumePathNameW(name: *const u16, volume: *mut u16, length: u32) -> i32;
    fn GetDiskFreeSpaceW(root: *const u16, sectors_in_cluster: *mut u32, bytes_in_sector: *mut u32, free_clusters: *mut u32, clusters: *mut u32) -> i32;
}

/// `INVALID_FILE_SIZE`, which `GetCompressedFileSizeW` gives for a failure and also for a size whose low half is all ones.
const INVALID_FILE_SIZE: u32 = 0xFFFF_FFFF;

/// A path as the system's wide text, ended by a zero.
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// How many bytes the file `path` takes on its disk before they are rounded up to the clusters of the volume: what a compressed or a sparse file takes, and the length of any other. None where the system does not say.
pub fn bytes_on_disk(path: &Path) -> Option<u64> {
    let name = wide(path);
    let mut high = 0_u32;
    // SAFETY: `name` ends with a zero and lives through the call, and `high` is memory of ours that the call fills in.
    let low = unsafe { GetCompressedFileSizeW(name.as_ptr(), &mut high) };
    // A size whose low half is all ones is told apart from a failure by the error that the system left, which is none for a size.
    if low == INVALID_FILE_SIZE && std::io::Error::last_os_error().raw_os_error() != Some(0) {
        return None;
    }
    Some((u64::from(high) << 32) | u64::from(low))
}

/// How many bytes the disk gives a file at a time on the volume that holds `folder`: a cluster, the sectors in it times the bytes in a sector. None where the system does not say.
pub fn cluster_of(folder: &Path) -> Option<u64> {
    let name = wide(folder);
    let mut root = vec![0_u16; 1024];
    // SAFETY: `name` ends with a zero and lives through the call, and `root` has the room that is said.
    if unsafe { GetVolumePathNameW(name.as_ptr(), root.as_mut_ptr(), root.len() as u32) } == 0 {
        return None;
    }
    let (mut sectors, mut bytes, mut free, mut clusters) = (0_u32, 0_u32, 0_u32, 0_u32);
    // SAFETY: `root` ends with a zero, as the call that filled it says, and the four numbers are memory of ours that the call fills in.
    let said = unsafe { GetDiskFreeSpaceW(root.as_ptr(), &mut sectors, &mut bytes, &mut free, &mut clusters) };
    (said != 0).then(|| u64::from(sectors) * u64::from(bytes)).filter(|cluster| *cluster > 0)
}
