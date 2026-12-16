//! What `cursio screen` keeps (t3 of the outbound audit): the title of a window and the labels of what is in it, and the log of what an agent did
//! on the screen, each for the person alone (the tree whole as well).

#[cfg(unix)]
use super::tree::{TreeRef, TreeSnapshot};
#[cfg(unix)]
use super::tree::{load_snapshot, save_snapshot};
#[cfg(unix)]
use super::{log_path, note};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
fn snapshot(window_id: u32, title: &str) -> TreeSnapshot {
    TreeSnapshot {
        window_id,
        pid: 1,
        app: "Notes".to_string(),
        title: title.to_string(),
        depth: 2,
        refs: vec![TreeRef { index: 1, path: vec![0], role: "AXButton".to_string(), label: "Send".to_string(), frame: Some((1.0, 2.0, 3.0, 4.0)), can_press: true }],
    }
}

#[cfg(unix)]
#[test]
fn the_tree_of_a_window_is_kept_for_the_person_alone_and_is_read_back_whole() {
    let made = snapshot(987_654, "A title that the person does not share");
    save_snapshot(&made).unwrap();
    save_snapshot(&snapshot(987_655, "another window")).unwrap();
    let path = crate::config::data_dir().join("screen-tree.json");
    let mode = std::fs::metadata(&path).expect("it is kept").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "what a window shows is not for the other accounts of the machine");
    assert_eq!(load_snapshot(Some(987_654)), Some(made), "and what was kept is read back whole, the older window's too");
}

#[cfg(unix)]
#[test]
fn the_log_of_what_an_agent_did_on_the_screen_is_kept_for_the_person_alone() {
    note("press [3] in a window of Notes");
    let mode = std::fs::metadata(log_path()).expect("it is kept").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "it says which app an agent worked in, and what it did there");
    assert!(std::fs::read_to_string(log_path()).unwrap().contains("press [3] in a window of Notes"));
}
