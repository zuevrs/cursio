//! The file that says what the last build of a plugin came to (`build.json`) is written as Cursio's own files are (`atomic_file`): whole or not at all, and on the disk when the
//! write returns, so that a power cut does not leave the next start an empty file where a status was.

use super::*;
use crate::atomic_file::kit;

fn status(message: &str) -> BuildStatus {
    BuildStatus { ok: true, when: Some(1_700_000_000), message: Some(message.to_string()), binary: Some("target/release/demo".to_string()), seconds: Some(2.5), ..BuildStatus::default() }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn the_status_of_a_build_waits_for_the_disk_once_for_each_write_and_leaves_no_piece_beside_it() {
    let data = kit::folder("plugin-build-status");
    let nowhere = data.join("no-such-plugin");
    let before = kit::synced_here();
    save_build_status(&data, "demo", &status("built"));
    assert_eq!(kit::synced_here() - before, 1, "the file is on the disk when the write returns");
    assert_eq!(load_build_status(&data, "demo", &nowhere, None), Some(status("built")), "and it reads back as it was written");
    // The next status takes the place of the last whole, the same way.
    save_build_status(&data, "demo", &status("built again"));
    assert_eq!(kit::synced_here() - before, 2);
    assert_eq!(load_build_status(&data, "demo", &nowhere, None), Some(status("built again")));
    assert_eq!(names_in(&plugin_data_dir(&data, "demo")), ["build.json"], "no piece of a write is left beside the file");
    let _ = fs::remove_dir_all(&data);
}
