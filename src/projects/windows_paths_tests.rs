//! A folder to look for projects in is named from the home folder (`~/Projects`, `~\Projects` on Windows) or from the root of a disk
//! (`/work`, `D:\Code`): on Windows the second kind was dropped for not starting with `/` (build179 t1).

use super::*;

#[test]
#[cfg(windows)]
fn a_root_of_a_disk_and_the_home_folder_are_named_the_way_windows_writes_them() {
    let home = Path::new(r"C:\Users\me");
    assert_eq!(expand_root(r"D:\Code", Some(home)), Some(PathBuf::from(r"D:\Code")));
    assert_eq!(expand_root("D:/Code", Some(home)), Some(PathBuf::from("D:/Code")));
    assert_eq!(expand_root(r"\\host\share\code", Some(home)), Some(PathBuf::from(r"\\host\share\code")));
    assert_eq!(expand_root(r"~\Projects", Some(home)), Some(home.join("Projects")));
    assert_eq!(expand_root("~/Projects", Some(home)), Some(home.join("Projects")));
    assert_eq!(expand_root(r"~\Projects", None), None, "no home folder, no place");
    assert_eq!(expand_root(r"code\x", Some(home)), None, "a name from nowhere is no folder");
    assert_eq!(expand_root("code/x", Some(home)), None);
}

#[test]
fn a_folder_below_the_home_folder_is_named_with_one_kind_of_separator_and_said_with_slashes() {
    let home = Path::new(if cfg!(windows) { r"C:\Users\me" } else { "/home/me" });
    // `Path` equality does not see the difference of `\` and `/`, the text of the path does.
    let named = expand_root("~/code/app", Some(home)).unwrap().to_string_lossy().into_owned();
    assert_eq!(named, home.join("code").join("app").to_string_lossy());
    assert_eq!(shown(&home.join("code").join("app"), Some(home)), "~/code/app");
    assert_eq!(shown(home, Some(home)), "~");
}

#[test]
#[cfg(unix)]
fn a_drive_or_a_backslash_makes_no_root_on_a_unix() {
    let home = Path::new("/home/me");
    assert_eq!(expand_root(r"D:\Code", Some(home)), None);
    assert_eq!(expand_root(r"~\Projects", Some(home)), None);
    assert_eq!(expand_root("~/Projects", Some(home)), Some(home.join("Projects")));
    assert_eq!(expand_root("/work", Some(home)), Some(PathBuf::from("/work")));
}
