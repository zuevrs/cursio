//! The words of a Thread's folder become the folder of the disk, or nothing (`fix186` t5, b760): `govern::folder_of` for the places of `govern` that compare a file's
//! path with the folder of the Thread. The windows that use it are `window_tests/govern_folder.rs`.

use super::super::govern;

#[test]
fn the_words_of_a_folder_become_the_folder_of_the_disk_or_nothing() {
    let home = std::path::Path::new("/Users/me");
    // What is below the home is joined with the separator of the system (`\` on Windows), and the words of the test are told with `/`.
    let of = |said: &str| crate::os_paths::with_slashes(&govern::folder_in(said, Some(home))).into_owned();
    assert_eq!(of("~"), "/Users/me");
    assert_eq!(of("~/Projects/x"), "/Users/me/Projects/x");
    assert_eq!(of("  ~/Projects/x "), "/Users/me/Projects/x");
    assert_eq!(of("/srv/app"), "/srv/app", "a whole path is itself");
    assert_eq!(of(""), "");
    assert_eq!(of("~2/x"), "", "another person's folder that was worded as a tilde is no folder here");
    assert_eq!(of("proj/x"), "", "a path that is not whole is none");
    assert_eq!(govern::folder_in("~/Projects/x", None), "", "no home, no folder: nothing is then said to be inside the project");
    assert_eq!(govern::folder_in("/srv/app", None), "/srv/app");
}

#[test]
fn a_file_that_is_not_under_the_folder_is_a_stray_and_the_answer_comes() {
    // A whole path that is not under the folder of the Thread has an empty first piece (`/etc/hosts`: `""`, `etc`, `hosts`). `names_folder(text, "")` found the empty text at the
    // same place for ever, and the window stood in it (`fix186` t5, found by the test of the banner in `window_tests/govern_folder.rs`).
    let plan = vec!["Fix the parser".to_string()];
    for folder in ["/Users/me/proj", "", "/elsewhere"] {
        assert_eq!(govern::drift(&plan, &["/etc/hosts"], folder), vec!["/etc/hosts".to_string()], "{folder:?}");
    }
    // What the plan names is no stray, however the path of the file begins.
    let plan = vec!["Edit /etc/hosts".to_string()];
    assert!(govern::drift(&plan, &["/etc/hosts"], "/Users/me/proj").is_empty());
}
