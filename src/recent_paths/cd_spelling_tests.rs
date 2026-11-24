//! `Go to recent folder...` types the line that enters the folder in the words of the shell that a new pane starts with (`os_shell::Typed::enter`), as `Go to folder...` does.
//! The `cd` of a POSIX shell is wrong for the other two: PowerShell reads `[` and `]` in the name of a folder as a wildcard after a plain `cd` (it does not find the folder), and
//! `cmd` does not change its drive with one. A Unix types to the POSIX shell always, where the line is the `cd` that it was.

use super::*;
use crate::os_shell::typed_form;
use crate::testkit::whole;

#[test]
fn the_folder_is_entered_as_the_shell_of_a_new_pane_enters_a_folder() {
    let form = typed_form();
    for name in ["app", "my app", "old [1]", "it's", "\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}"] {
        let folder = PathBuf::from(whole(&format!("/Users/me/work/{name}")));
        let entered = form.enter(&typed(&folder, false));
        assert_eq!(cd_input(&folder), Some(format!("\u{15}{entered}\r")), "{name:?}");
    }
}
