//! The folder of a program, written from home (`from_home`): home is told by its words as the system tells words apart. A Windows disk does not tell `Users\Me` from `users\me`, and a program that
//! was started in the other letters, or with the other slash, or with the long spelling (`\\?\C:\...`) is in the same home. A Unix tells `Me` from `me`.

use super::*;
use std::path::Path;

fn line(pane: u32, folder: &str) -> PaneLine<()> {
    PaneLine { pane, mark: (), program: Some("vim".to_string()), agent: None, folder: Some(folder.to_string()), exited: None, parent: None, called: None }
}

/// How the first of two programs that work in `path` has its folder written when `home` is the home of this computer.
fn written(home: &str, path: &str) -> Option<String> {
    programs_at(&[line(1, path), line(2, "/srv/elsewhere")], Some(Path::new(home)))[0].folder.clone()
}

#[cfg(windows)]
#[test]
fn a_folder_in_other_letters_than_home_is_written_from_home_where_the_disk_does_not_tell_the_case() {
    let home = r"C:\Users\Me";
    assert_eq!(written(home, r"C:\Users\Me\App\src").as_deref(), Some("~/App/src"), "the letters as they were: the way it always was");
    assert_eq!(written(home, r"c:\users\me\App\src").as_deref(), Some("~/App/src"), "home in other letters, and what is below it as it is written");
    assert_eq!(written(home, r"C:\USERS\ME").as_deref(), Some("~"), "home itself");
    assert_eq!(written(home, "c:/users/me/app").as_deref(), Some("~/app"), "with the other slash");
    assert_eq!(written(home, r"\\?\C:\Users\Me\app").as_deref(), Some("~/app"), "in the long spelling");
    assert_eq!(written(r"c:\users\me", r"C:\Users\Me\app").as_deref(), Some("~/app"), "and home may be the one in other letters");
    // Another folder that begins with the letters of home is not in it, in any case.
    assert_eq!(written(home, r"C:\Users\Mercury\app").as_deref(), Some(r"C:\Users\Mercury\app"));
    assert_eq!(written(home, r"c:\users\mercury").as_deref(), Some(r"c:\users\mercury"));
    assert_eq!(written(home, r"D:\Users\Me\app").as_deref(), Some(r"D:\Users\Me\app"), "nor is the same folder of another disk");
}

#[cfg(unix)]
#[test]
fn a_folder_in_other_letters_than_home_is_another_folder_where_the_disk_tells_the_case() {
    assert_eq!(written("/Users/me", "/Users/me/App/src").as_deref(), Some("~/App/src"));
    assert_eq!(written("/Users/me", "/Users/me").as_deref(), Some("~"));
    assert_eq!(written("/Users/me", "/users/me/app").as_deref(), Some("/users/me/app"), "a Unix tells `Users` from `users`");
    assert_eq!(written("/Users/me", "/Users/Me/app").as_deref(), Some("/Users/Me/app"));
}
