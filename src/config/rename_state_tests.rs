//! A computer that is called by another name keeps the layout it had (`rename_state_file`): the file that is named after it moves with the name.

use super::*;

fn put(name: &str, text: &str) {
    let path = state_path_for(Some(name));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
}

fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(state_path_for(Some(name))).ok()
}

#[test]
fn the_layout_of_a_computer_goes_to_the_file_of_its_new_name() {
    put("rename-state-box", "{\"tabs\":3}");
    assert!(rename_state_file("rename-state-box", "rename-state-tower").expect("the file moves"));
    assert_eq!(read("rename-state-tower").as_deref(), Some("{\"tabs\":3}"), "the new name has what the old one had");
    assert_eq!(read("rename-state-box"), None, "and the old name has nothing: it is not a second layout of the same computer");
}

#[test]
fn a_computer_that_kept_no_layout_has_nothing_to_move_and_that_is_no_error() {
    assert!(!rename_state_file("rename-state-never-open", "rename-state-other").expect("nothing to move is not a failure"));
    assert_eq!(read("rename-state-other"), None, "no file is made for a computer that had none");
}

#[test]
fn a_layout_that_the_new_name_had_is_the_one_that_is_written_over() {
    put("rename-state-old", "{\"tabs\":1}");
    put("rename-state-stale", "{\"tabs\":9}");
    assert!(rename_state_file("rename-state-old", "rename-state-stale").expect("the file moves"));
    assert_eq!(read("rename-state-stale").as_deref(), Some("{\"tabs\":1}"), "the computer that is renamed is the one whose layout stays");
    assert_eq!(read("rename-state-old"), None);
}

#[test]
fn the_same_name_moves_nothing() {
    put("rename-state-same", "{\"tabs\":2}");
    assert!(!rename_state_file("rename-state-same", "rename-state-same").expect("no move is no error"));
    assert_eq!(read("rename-state-same").as_deref(), Some("{\"tabs\":2}"), "the layout is where it was");
}
