//! The path of a file as it is put on the line of an agent or of a shell (`files::mention`) on Windows, where a path begins with its disk and where a name is not told from the same name in
//! other letters.

use super::*;

/// A file that shares only its disk with the folder is named by its whole path: the way up to the root of the disk and down again is no nearer to the person than the path itself, and on a Unix
/// it is the whole path (`/etc/hosts` from `/work/app`). The root of a disk is two parts of a path on Windows (`C:` and the `\` after it), not one.
#[test]
fn a_file_that_shares_only_the_disk_with_the_folder_is_named_by_its_whole_path() {
    assert_eq!(mention(Path::new(r"C:\etc\hosts"), Path::new(r"C:\work\app"), true), r"@C:\etc\hosts");
    assert_eq!(mention(Path::new(r"C:\work\app\a.rs"), Path::new(r"C:\x\y\z"), true), r"@C:\work\app\a.rs");
    assert_eq!(mention(Path::new(r"\\server\share\a.rs"), Path::new(r"\\server\share\x\y"), true), r"@\\server\share\a.rs");
    // A file of another disk is named by its whole path, a file in the folder by its name, and one that is near the folder by the way up and down.
    assert_eq!(mention(Path::new(r"D:\work\app\a.rs"), Path::new(r"C:\work\app"), true), r"@D:\work\app\a.rs");
    assert_eq!(mention(Path::new(r"C:\work\app\src\a.rs"), Path::new(r"C:\work\app"), true), r"@src\a.rs");
    assert_eq!(mention(Path::new(r"C:\work\app\README.md"), Path::new(r"C:\work\app\src\ui"), true), r"@..\..\README.md");
}

/// Windows does not tell `C:\Work\App` from `c:\work\app`: the folder that a shell says it is in is written as the person typed it, and a file of the project is named by its name from it
/// whichever way either was written.
#[test]
fn a_folder_that_is_written_in_other_letters_is_the_same_folder() {
    assert_eq!(mention(Path::new(r"C:\Work\App\src\a.rs"), Path::new(r"c:\work\app"), true), r"@src\a.rs");
    assert_eq!(mention(Path::new(r"C:\Work\App\README.md"), Path::new(r"c:\WORK\app\src\ui"), true), r"@..\..\README.md");
    assert_eq!(mention(Path::new(r"\\?\C:\work\app\src\a.rs"), Path::new(r"C:\work\app"), true), r"@src\a.rs", "the `\\?\\` in front of a path is no part of its place");
}
