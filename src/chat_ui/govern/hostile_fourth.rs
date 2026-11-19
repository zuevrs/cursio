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
