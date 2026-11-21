//! The tip of the path in the head of a change (`head_path_tip`): the whole path, and only where the head shows less of it, the rule that the rows of
//! the Changes list (`ship_view::path_tip`) and the Files tree keep for a name that they cut.

use super::{fit_path, head_path_tip};

/// What the head makes of a path in `most` letters, and the tip it would have.
fn tip(path: &str, most: usize) -> Option<String> {
    let (folders, name) = fit_path(path, most);
    head_path_tip(path, (folders.as_str(), name.as_str()))
}

#[test]
fn a_path_that_is_shown_whole_has_no_tip() {
    assert_eq!(tip("src/workspace/peek.rs", 60), None);
    assert_eq!(tip("Cargo.toml", 40), None, "a file at the root has no folders to cut");
    assert_eq!(tip("assets/icons/", 40), None, "the slash of a folder is part of its name and is no cut");
}

#[test]
fn a_path_that_was_cut_has_the_whole_of_it_for_a_tip() {
    let path = "src/workspace/card/preview/at_revision.rs";
    assert_eq!(tip(path, 30).as_deref(), Some(path), "the first folders gave way to an ellipsis");
    assert_eq!(tip(path, 16).as_deref(), Some(path), "no folder fits beside the name");
    let long = "a_very_long_name_of_a_file_that_is_cut.rs";
    assert_eq!(tip(long, 14).as_deref(), Some(long), "the name itself was cut, and it has no folder to say so");
}

#[test]
fn the_tip_of_a_folder_has_no_closing_slash() {
    assert_eq!(tip("build/output/generated/", 12).as_deref(), Some("build/output/generated"));
}
