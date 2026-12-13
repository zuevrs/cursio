//! Where the first shell of a window starts (`start_directory`): the folder that the window was run from, unless that is the root of a disk, which is where a launcher starts a program that was not given a folder, and then the home
//! of the person. A program that a Mac's launcher starts is in `/`; a Windows window may be run from `C:\` or `D:\` as well, and every root of a disk is refused, not only the one that has a Unix's spelling.

use super::start_directory_given;
use std::path::PathBuf;

fn given(current: &str, home: &str) -> Option<PathBuf> {
    start_directory_given(Some(PathBuf::from(current)), Some(PathBuf::from(home)))
}

#[test]
fn a_folder_is_where_the_first_shell_starts_and_the_slash_is_not_and_home_is_taken_where_there_is_nothing_better() {
    let home = if cfg!(windows) { "C:\\Users\\someone" } else { "/home/someone" };
    let work = std::env::temp_dir();
    assert_eq!(start_directory_given(Some(work.clone()), Some(PathBuf::from(home))), Some(work), "the folder that the window was run from");
    assert_eq!(given("/", home), Some(PathBuf::from(home)), "the root, as a launcher starts a program that it gave no folder: home is taken");
    assert_eq!(start_directory_given(Some(PathBuf::from("/")), None), Some(PathBuf::from("/")), "no home to take: what there is stays, as it always did");
    assert_eq!(start_directory_given(None, Some(PathBuf::from(home))), Some(PathBuf::from(home)), "no folder to run from: home");
    assert_eq!(start_directory_given(None, None), None);
}

#[cfg(windows)]
#[test]
fn the_root_of_every_disk_is_refused_and_a_folder_below_it_is_not() {
    let home = "C:\\Users\\someone";
    for root in ["C:\\", "D:\\", "c:\\", "C:/", "\\\\?\\C:\\", "\\\\?\\D:\\"] {
        assert_eq!(given(root, home), Some(PathBuf::from(home)), "{root} is the root of a disk, and the home folder is taken");
    }
    for folder in ["C:\\Users", "D:\\work\\project", "\\\\?\\D:\\work", "C:\\Users\\someone"] {
        assert_eq!(given(folder, "C:\\home"), Some(PathBuf::from(folder)), "{folder} is a folder to start in");
    }
}
