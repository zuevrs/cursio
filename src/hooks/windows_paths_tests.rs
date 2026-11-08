//! The path of a file that an agent's hook names is shown from the folder the agent works in: on Windows the names of the path have `\`
//! between them, and a path below the folder is told as such.

use super::*;

#[test]
fn a_path_below_the_folder_of_the_work_is_shown_without_the_folder() {
    assert_eq!(relative("/work/app/src/a.rs", Some("/work/app")), "src/a.rs");
    assert_eq!(relative("/work/app/src/a.rs", Some("/work/app/")), "src/a.rs");
    // A folder with the same beginning is another folder, and the folder itself is not a path below it.
    assert_eq!(relative("/work/application/a.rs", Some("/work/app")), "/work/application/a.rs");
    assert_eq!(relative("/work/app", Some("/work/app")), "/work/app");
    assert_eq!(relative("/elsewhere/a.rs", None), "/elsewhere/a.rs");
}

#[test]
#[cfg(windows)]
fn a_windows_path_below_the_folder_of_the_work_is_shown_without_the_folder() {
    assert_eq!(relative(r"C:\work\app\src\a.rs", Some(r"C:\work\app")), r"src\a.rs");
    assert_eq!(relative(r"C:\work\app\src\a.rs", Some(r"C:\work\app\")), r"src\a.rs");
    assert_eq!(relative(r"C:\work\application\a.rs", Some(r"C:\work\app")), r"C:\work\application\a.rs");
    assert_eq!(relative(r"C:\work\app", Some(r"C:\work\app")), r"C:\work\app");
}
