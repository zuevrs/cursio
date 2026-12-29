//! What a folder is on its disk, whatever it is called (`identity`): one number for every name that leads to the folder (a junction, a `..`, a trailing backslash, the other case of its name, the short name that Windows
//! keeps for a long one), another for any other folder, and none where there is no folder. Where the disk gave no number two names of one folder were two projects in the saved list.

use super::*;
use crate::testkit::scratch::Scratch;

/// A junction `link` that leads to the folder `real`, made as a person makes one at a prompt (it needs no right that an ordinary account lacks).
#[cfg(windows)]
fn junction(link: &Path, real: &Path) {
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(real).output().expect("the system's own command is started");
    assert!(made.status.success(), "the junction was not made: {} {}", String::from_utf8_lossy(&made.stdout), String::from_utf8_lossy(&made.stderr));
}

/// The short name (`LONGFO~1`) that the system keeps for the folder, or the long one where the volume keeps none.
#[cfg(windows)]
fn short_name(path: &Path) -> PathBuf {
    use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetShortPathNameW(long: *const u16, short: *mut u16, size: u32) -> u32;
    }
    let long: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut short = vec![0_u16; 1024];
    // SAFETY: `long` ends with a zero and lives through the call, and `short` has the room that is said.
    let length = unsafe { GetShortPathNameW(long.as_ptr(), short.as_mut_ptr(), short.len() as u32) } as usize;
    if length == 0 || length > short.len() {
        return path.to_path_buf();
    }
    PathBuf::from(std::ffi::OsString::from_wide(&short[..length]))
}

#[cfg(windows)]
#[test]
fn two_names_of_one_folder_have_one_identity_and_two_folders_have_two() {
    let scratch = Scratch::new("identity");
    let root = scratch.create();
    let real = root.join("A Folder With A Long Name");
    let other = root.join("Another Folder");
    std::fs::create_dir_all(&real).expect("a folder");
    std::fs::create_dir_all(&other).expect("another");
    let link = root.join("by-junction");
    junction(&link, &real);
    let own = identity(&real).expect("a folder on a disk has a number that the disk gives it");
    assert_eq!(identity(&link), Some(own), "a junction is the folder that it leads to");
    assert_eq!(identity(&root.join("a folder with a long name")), Some(own), "the other case of the name");
    assert_eq!(identity(&root.join("A FOLDER WITH A LONG NAME")), Some(own), "and another");
    let mut backslash = real.clone().into_os_string();
    backslash.push("\\");
    assert_eq!(identity(Path::new(&backslash)), Some(own), "a trailing backslash");
    assert_eq!(identity(&real.join("..").join("A Folder With A Long Name")), Some(own), "a `..`");
    assert_eq!(identity(&short_name(&real)), Some(own), "the short name that the system keeps");
    assert_ne!(identity(&other), Some(own), "another folder has another number");
    assert_ne!(identity(root), Some(own), "so has the folder above");
    assert_eq!(identity(&root.join("not here")), None, "no folder, no number");
}

#[cfg(windows)]
#[test]
fn a_file_has_no_identity_as_a_folder_and_a_junction_to_nothing_has_none() {
    let scratch = Scratch::new("identity-files");
    let root = scratch.create();
    std::fs::write(root.join("file.txt"), "text").expect("a file");
    assert_eq!(identity(&root.join("file.txt")), None, "only a folder is told by its number: a file is not a project");
    let gone = root.join("gone");
    std::fs::create_dir(&gone).expect("a folder");
    let link = root.join("dangling");
    junction(&link, &gone);
    std::fs::remove_dir(&gone).expect("the folder is taken away and the junction is left");
    assert_eq!(identity(&link), None, "a junction that leads nowhere is no folder");
}
