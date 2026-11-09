//! The layout file (`state.json`), when the person keeps their dotfiles in a repository and the file is a link into it: it is a link after
//! the layout is saved or read, and the file that it points at has the layout. A layout that cannot be read is copied, and is not
//! moved with the link.

use super::*;
use crate::atomic_file::kit;

#[cfg(unix)]
fn layout(server_id: u64) -> State {
    State { server_id, ..State::default() }
}

#[cfg(unix)]
#[test]
fn a_link_at_the_layout_file_stays_a_link_and_the_file_it_points_at_has_the_layout() {
    let dir = kit::folder("state-links");
    let path = dir.join("state.json");
    let before = serde_json::to_vec_pretty(&layout(7)).unwrap();
    let mut times = 0;
    kit::links_stay_links(&path, &before, || {
        times += 1;
        let _ = layout(90 + times).save_to(&path);
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_layout_that_is_read_through_a_link_is_marked_as_being_restored_where_the_link_points() {
    let dir = kit::folder("state-links-load");
    let path = dir.join("state.json");
    let theirs = dir.join("dotfiles").join("state.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::fs::write(&theirs, serde_json::to_vec_pretty(&layout(5)).unwrap()).unwrap();
    crate::os_fs::symlink(&theirs, &path).unwrap();
    let read = State::load_from(&path);
    assert_eq!(read.server_id, 5);
    assert!(std::fs::read_link(&path).is_ok_and(|to| to == theirs), "the link was replaced by a file");
    assert!(std::fs::read_to_string(&theirs).unwrap().contains("\"restoring\": 1"), "the mark is written where the link points");
    // The save that ends the restore clears the mark in the same file.
    layout(5).save_to(&path).unwrap();
    assert!(std::fs::read_link(&path).is_ok_and(|to| to == theirs));
    assert!(!std::fs::read_to_string(&theirs).unwrap().contains("restoring"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_layout_that_cannot_be_read_is_copied_beside_the_link_and_the_link_stays_where_it_is() {
    let dir = kit::folder("state-links-bad");
    let path = dir.join("state.json");
    let theirs = dir.join("dotfiles").join("state.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::fs::write(&theirs, "this is not a layout").unwrap();
    crate::os_fs::symlink(&theirs, &path).unwrap();
    let read = State::load_from(&path);
    assert!(read.tabs.is_empty(), "nothing is made of a file that is not a layout");
    assert!(std::fs::read_link(&path).is_ok_and(|to| to == theirs), "the link was moved aside with the file");
    assert_eq!(std::fs::read_to_string(dir.join("state.json.bad")).unwrap(), "this is not a layout", "what could not be read is kept");
    layout(3).save_to(&path).unwrap();
    assert!(std::fs::read_link(&path).is_ok_and(|to| to == theirs));
    assert_eq!(State::load_from(&path).server_id, 3, "the next save is written where the link points");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_layout_that_cannot_be_read_and_is_not_a_link_is_moved_aside_as_it_was() {
    let dir = kit::folder("state-bad-plain");
    let path = dir.join("state.json");
    std::fs::write(&path, "this is not a layout").unwrap();
    assert!(State::load_from(&path).tabs.is_empty());
    assert!(!path.exists(), "a file that is not a link is moved");
    assert_eq!(std::fs::read_to_string(dir.join("state.json.bad")).unwrap(), "this is not a layout");
    let _ = std::fs::remove_dir_all(&dir);
}
