//! `way_to`: the program that a door runs for a name that a file or a setting gave (fix114 q1). A bare name is a way from the root that `find`
//! found in the places handed in, or nothing; it is never left bare for the system to look up.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

#[cfg(unix)]
#[test]
fn a_bare_name_is_the_way_to_the_first_place_that_has_it() {
    let scratch = Scratch::new("way-to-found");
    let (first, second) = (scratch.path().join("first"), scratch.path().join("second"));
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    stage::executable(&second.join("tool"), "#!/bin/sh\n");
    assert_eq!(way_to("tool", &[first.clone(), second.clone()]), Some(second.join("tool")));
    stage::executable(&first.join("tool"), "#!/bin/sh\n");
    assert_eq!(way_to("tool", &[first.clone(), second]), Some(first.join("tool")), "the first of the places wins");
}

#[test]
fn a_bare_name_that_no_place_has_is_no_program() {
    let scratch = Scratch::new("way-to-none");
    let folder = scratch.create().to_path_buf();
    assert_eq!(way_to("tool", std::slice::from_ref(&folder)), None);
    assert_eq!(way_to("tool", &[]), None);
    assert_eq!(way_to("", &[folder]), None, "an empty name is not one");
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_named_from_the_root_is_no_place() {
    let scratch = Scratch::new("way-to-relative");
    let folder = scratch.create();
    stage::executable(&folder.join("tool"), "#!/bin/sh\n");
    // `.` and `bin` are the folder that the child happens to start in: the program stood there, and a relative place is never searched.
    assert_eq!(way_to("tool", &[PathBuf::from("."), PathBuf::from("bin"), PathBuf::new()]), None);
}

#[test]
fn a_name_with_a_slash_is_run_as_it_says() {
    assert_eq!(way_to("/opt/homebrew/bin/codex", &[]), Some(PathBuf::from("/opt/homebrew/bin/codex")));
    assert_eq!(way_to("tools/server", &[]), Some(PathBuf::from("tools/server")), "a way of the person's own, as it says");
}
