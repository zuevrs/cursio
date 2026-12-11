//! A folder to look for projects in is kept when it is named from the home folder or from the root of a disk, in the way the system writes a
//! place: `D:\Code` and `~\Projects` on Windows were dropped from the config for not starting with `/` or `~/` (build179 t1).

use super::*;
use crate::atomic_file::kit;

#[test]
#[cfg(windows)]
fn the_folders_for_projects_that_start_at_a_drive_or_at_the_home_folder_are_kept_on_windows() {
    let dir = kit::folder("windows-roots");
    let path = dir.join("config.toml");
    std::fs::write(&path, r"project_roots = ['D:\Code', 'D:/work/', '~\Projects', '~/code', 'src\x', 'rel/x', 'D:\Code']").unwrap();
    let (config, problem) = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(problem, None);
    assert_eq!(config.project_roots, [r"D:\Code", "D:/work", r"~\Projects", "~/code"], "a name from nowhere and a second `D:\\Code` are left out");
}

#[test]
fn the_root_of_a_whole_disk_is_left_out_of_the_folders_for_projects_and_the_log_says_so() {
    let said = whole_disk_said("/").expect("`/` is a whole disk and is dropped: it has to be told");
    assert!(said.contains("project_roots") && said.contains('/'), "the line names the key and what was in it: {said}");
    assert!(whole_disk_said("//").is_some(), "a root written with more than one separator is the same disk");
    // A folder that is kept, and what is dropped for another reason, is no word about a disk.
    for other in ["/work", "/work/", "~/code", "~/", "~", "rel/x", "src", ""] {
        assert_eq!(whole_disk_said(other), None, "{other:?} is no whole disk");
    }
    let dir = kit::folder("whole-disk-root");
    let path = dir.join("config.toml");
    std::fs::write(&path, "project_roots = ['/', '/work', '~/code']").unwrap();
    let (config, problem) = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(problem, None);
    assert_eq!(config.project_roots, ["/work", "~/code"], "the disk is left out and the folders of it are kept");
}

#[test]
#[cfg(windows)]
fn the_root_of_a_drive_on_windows_is_a_whole_disk_too() {
    for drive in [r"D:\", "D:/", r"c:\"] {
        let said = whole_disk_said(drive).unwrap_or_else(|| panic!("{drive} is a whole disk"));
        assert!(said.contains(drive), "the line says what was in the file: {said}");
    }
    for folder in [r"D:\Code", "D:/work/", r"\\host\share", r"\\host\share\"] {
        assert_eq!(whole_disk_said(folder), None, "{folder} is a folder");
    }
}

#[test]
#[cfg(unix)]
fn the_folders_for_projects_that_start_at_a_drive_are_dropped_on_a_unix() {
    let dir = kit::folder("unix-roots");
    let path = dir.join("config.toml");
    std::fs::write(&path, r"project_roots = ['D:\Code', '~\Projects', '/work/', '~/code']").unwrap();
    let (config, problem) = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(problem, None);
    assert_eq!(config.project_roots, ["/work", "~/code"]);
}
