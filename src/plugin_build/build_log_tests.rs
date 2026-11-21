//! The log of a build (`build.log`) is written as Cursio's own files are (`atomic_file`), as the status beside it is (`status_tests`): whole or not
//! at all, on the disk when the write returns, and through a link at its path.

use super::*;
use crate::atomic_file::kit;

/// A build that prints a line and ends well, on any system: the shell that the system has, asked to say it.
fn prints(text: &str) -> Vec<String> {
    let (shell, flag) = if cfg!(windows) { ("cmd", "/c") } else { ("sh", "-c") };
    vec![shell.to_string(), flag.to_string(), format!("echo {text}")]
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn the_log_of_a_build_waits_for_the_disk_as_the_status_beside_it_does_and_leaves_no_piece_of_a_write() {
    let root = kit::folder("plugin-build-log");
    let (plugin_dir, data) = (root.join("plugin"), root.join("data"));
    fs::create_dir_all(&plugin_dir).unwrap();
    let before = kit::synced_here();
    let outcome = build_plugin_dir("demo", &plugin_dir, &data, Some(&prints("built")), None, &Budgets::default()).expect("the build ran");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stdout_summary);
    assert_eq!(kit::synced_here() - before, 2, "the log and the status are each on the disk when their write returns");
    assert!(fs::read_to_string(&outcome.log_path).unwrap().contains("built"));
    assert_eq!(names_in(&plugin_data_dir(&data, "demo")), ["build.json", "build.log"], "no piece of a write is left beside them");
    let _ = fs::remove_dir_all(&root);
}

/// A person who keeps the log of a build in a place of their own has a link at its path: the write goes where the link leads, and the link stays one.
#[cfg(unix)]
#[test]
fn a_link_at_the_place_of_the_log_of_a_build_is_followed_and_stays_a_link() {
    let root = kit::folder("plugin-build-log-link");
    let (plugin_dir, data) = (root.join("plugin"), root.join("data"));
    fs::create_dir_all(&plugin_dir).unwrap();
    let kept = root.join("kept.log");
    let log = build_log_path(&data, "demo");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&kept, &log).unwrap();

    let outcome = build_plugin_dir("demo", &plugin_dir, &data, Some(&prints("built")), None, &Budgets::default()).expect("the build ran");
    assert_eq!(outcome.exit_code, 0, "{}", outcome.stdout_summary);
    assert!(fs::symlink_metadata(&log).unwrap().file_type().is_symlink(), "the link is still a link");
    assert!(fs::read_to_string(&kept).unwrap().contains("built"), "the log is where the link leads");
    let _ = fs::remove_dir_all(&root);
}
