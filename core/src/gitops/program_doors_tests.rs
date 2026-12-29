//! `gh` is looked for in the folders named from the root only (`fix102_security_inbound`, s7).

#[cfg(unix)]
use super::gh::find_program;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

#[cfg(unix)]
#[test]
fn a_gh_in_a_folder_that_is_not_named_from_the_root_is_not_the_gh_that_runs() {
    let scratch = Scratch::new("gh-relative");
    let folder = scratch.create().to_path_buf();
    let _ = crate::testkit::stage::executable(&folder.join("gh"), "#!/bin/sh\nexit 0\n");
    let near = crate::testkit::relative_way::from_here(&folder);
    assert!(near.join("gh").is_file(), "the way {near:?} must reach the stand-in");
    let (near_text, folder_text) = (near.display().to_string(), folder.display().to_string());
    assert_eq!(find_program("gh", &format!("{near_text}::."), &[]), None, "a relative entry of the path was searched");
    assert_eq!(find_program("gh", "", &[near_text]), None, "a relative place that was given was searched");
    // Named from the root, the folder is a place, in the path and among the places alike.
    assert_eq!(find_program("gh", &folder_text, &[]), Some(folder.join("gh")));
    assert_eq!(find_program("gh", "", &[folder_text]), Some(folder.join("gh")));
}
