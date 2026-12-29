//! Whether the folder of an earlier Thread is the project's (`in_project`): the second look that keeps another project's Thread out of a reading. It goes by the words of the two paths
//! first, and a path that climbs out of the project (`app/../other`) has the words of the project at its front and is not in it; a Windows disk does not tell `App` from `app`.

use super::*;
use crate::testkit::scratch;
use std::path::PathBuf;

/// A project `app` and a folder `other` beside it, both there, with `app/src` in the project.
fn two_folders(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch::fresh(name);
    let (app, other) = (dir.join("app"), dir.join("other"));
    std::fs::create_dir_all(app.join("src").join("deep")).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    (app, other)
}

#[test]
fn a_folder_that_climbs_out_of_the_project_is_not_in_it_for_all_that_it_begins_with_its_words() {
    let (app, other) = two_folders("threads-in-project-up");
    let climbing = app.join("..").join("other");
    assert!(!in_project(&climbing, &app), "{} is the folder of another project", climbing.display());
    // Climbing out and back in is in it, and so is what is under it.
    assert!(in_project(&app.join("src").join("..").join("src").join("deep"), &app));
    assert!(in_project(&app, &app));
    assert!(in_project(&app.join("src"), &app));
    // Another folder is not, whether it is beside the project, above it, or a longer name that begins as the project's does.
    assert!(!in_project(&other, &app));
    assert!(!in_project(app.parent().unwrap(), &app));
    let longer = app.with_file_name("app2");
    std::fs::create_dir_all(&longer).unwrap();
    assert!(!in_project(&longer, &app));
}

/// A folder that is gone (the Worktree of a Thread that was archived) has only its words to be told by, and the words of a Windows path are not told apart by their case or by which
/// way their separators lean. A Unix tells `App` from `app`.
#[test]
fn a_folder_that_is_gone_is_told_by_its_words_as_the_system_tells_them_apart() {
    let (app, _) = two_folders("threads-in-project-words");
    let gone = app.join("src").join("Gone");
    let shouted = PathBuf::from(gone.to_string_lossy().to_uppercase());
    assert!(in_project(&gone, &app));
    assert_eq!(in_project(&shouted, &app), cfg!(windows), "{}: the case of a Windows path is not told, and a Unix path's is", shouted.display());
    if cfg!(windows) {
        let slashed = PathBuf::from(gone.to_string_lossy().replace('\\', "/"));
        assert!(in_project(&slashed, &app), "{}", slashed.display());
        assert!(!in_project(&PathBuf::from(format!("{}2", app.display())), &app), "a longer name is no folder of the project, in any case");
    }
}
