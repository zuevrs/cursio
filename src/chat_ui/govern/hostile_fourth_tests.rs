//! What "Always allow" covers when the agent writes the paths of its calls as an agent of Windows does (the fourth pass of the hostile-agent audit).
//! The rules of `category` are told in paths with `/` between the names, and an agent that runs on Windows says `\`.

use super::*;

fn change_of(path: &str) -> Vec<Detail> {
    vec![Detail::File(path.into()), Detail::Added("x".into())]
}

/// The folder of the Thread as `folder_of` gives it: a path of the disk, of the system the test runs on.
fn folder() -> &'static str {
    if cfg!(windows) { r"C:\work\app" } else { "/work/app" }
}

/// What a Thread is asked about every time (`PRIVATE`) holds three marks with a `/` in them: the folder of git, with the hooks that it runs by itself, the workflows of CI, and `/etc/`. A name
/// of those that an agent of Windows writes has a `\` where the mark has the `/`, and was no mark: an edit of `.git\hooks\pre-commit` was covered by the "Always allow" that an edit of
/// `src\a.rs` had been given, and the hook ran at the next commit. A Unix that is told of such a path (the agent is on another computer) asks about it as well, and a file of its own that
/// has a `\` in its name is only asked about more often.
#[test]
fn a_hook_a_workflow_and_the_folder_of_git_are_private_when_their_names_are_parted_by_backslashes() {
    for path in [
        r".git\hooks\pre-commit",
        r".git\config",
        r".GIT\Hooks\Pre-Commit",
        r".github\workflows\ci.yml",
        r".github\workflows",
        r"sub\.git\hooks\post-merge",
        ".git\\hooks/pre-commit",
        r"\etc\hosts",
    ] {
        // The title says nothing of the file, so that it is the file that is judged.
        assert_eq!(category("edit", "Edit a file", &change_of(path), &[], folder()), None, "an edit of {path} is asked about every time");
        assert_eq!(category("edit", "Edit a file", &[], &change_of(path), folder()), None, "an edit of {path}, as the row of the tool says it");
        assert_eq!(category("read", &format!("Read {path}"), &[], &[], folder()), None, "a read of {path}");
    }
    // What stays covered: the files of the project, however their names are parted.
    for path in [r"src\a.rs", "src/a.rs", r"src\ui\gitlike\a.rs", r"docs\workflows.md", r"src\github\a.rs", r"notes\.gitattributes"] {
        assert_eq!(category("edit", "Edit a file", &change_of(path), &[], folder()).as_deref(), Some("edit"), "{path}");
    }
}

/// A path of Windows with no drive that begins with `\` is on the disk that the project is on, from the root of it, and one that has a drive and no `\` after it (`D:a.docx`) is in the folder that
/// the drive is in, which is the root of it for a program that did not go to another: neither is below the project, and `is_rooted` (a drive with its `\`, a share, a `/`) saw neither, so an
/// edit of `\Users\me\Documents\a.docx` was covered by the "Always allow" of an edit of `src\a.rs`. A Unix has a `\` and a `:` in a name as in any other letter: both are files in the folder.
#[test]
fn a_path_from_the_root_of_a_disk_or_from_the_folder_of_a_drive_is_outside_the_project_on_windows() {
    for path in [r"\Users\me\Documents\a.docx", r"\a.txt", "D:a.docx", "d:a.docx", "C:a.docx", "C:", r"/\a.txt", r"\\server\share\a.txt", r"\\?\C:\a.txt", r"\\.\pipe\a"] {
        let covered = category("edit", "Edit a file", &change_of(path), &[], folder());
        // Each of these is a name in the project for a Unix, so what a Unix does is the whole of the difference.
        let unix = !cfg!(windows) && !path.starts_with('/');
        assert_eq!(covered.is_some(), unix, "an edit of {path}: {covered:?}");
    }
    // The way from the project's own folder, with the folder in front or not, is inside on both.
    let whole = if cfg!(windows) { r"C:\work\app\src\a.rs" } else { "/work/app/src/a.rs" };
    for path in [whole, r"src\a.rs", "src/a.rs", "a.rs"] {
        assert_eq!(category("edit", "Edit a file", &change_of(path), &[], folder()).as_deref(), Some("edit"), "{path}");
    }
}
