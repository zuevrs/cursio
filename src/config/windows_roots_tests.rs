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
