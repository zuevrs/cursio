//! What "Always allow" is never given for: a private name that is written with more than one separator between two names, or with a part that is only a dot. A file system reads
//! `.github//workflows/ci.yml` and `.github/./workflows/ci.yml` as `.github/workflows/ci.yml`, so the name is private in each of them (`hostile_fourth_windows_tests` has the backslash
//! and `windows_names_tests` the names that Windows reads otherwise than they are written).

use super::*;

fn change_of(path: &str) -> Vec<Detail> {
    vec![Detail::File(path.into()), Detail::Added("x".into())]
}

fn run(command: &str) -> Vec<Detail> {
    vec![Detail::Output(format!("$ {command}"))]
}

/// The folder of the Thread as `folder_of` gives it: a path of the disk, of the system the test runs on.
fn folder() -> &'static str {
    if cfg!(windows) { r"C:\work\app" } else { "/work/app" }
}

#[test]
fn a_private_name_is_private_whatever_the_separators_between_its_names_are() {
    for path in [
        ".github//workflows/ci.yml",
        ".github/./workflows/ci.yml",
        ".github///.//workflows/ci.yml",
        r".github\\workflows\ci.yml",
        r".github\.\workflows\ci.yml",
        r"sub\\.github\\workflows",
        ".git//hooks/pre-commit",
        r"sub\\.git\\hooks\\post-merge",
        "//etc//hosts",
    ] {
        // The title says nothing of the file, so that it is the file that is judged.
        assert_eq!(category("edit", "Edit a file", &change_of(path), &[], folder()), None, "an edit of {path} is asked about every time");
        assert_eq!(category("edit", "Edit a file", &[], &change_of(path), folder()), None, "an edit of {path}, as the row of the tool says it");
        assert_eq!(category("read", &format!("Read {path}"), &[], &[], folder()), None, "a read of {path}");
    }
    // A line that a program is given is read in the same way.
    for command in ["cat .github//workflows/ci.yml", "ls .github/./workflows", "cat src/a.rs .github///workflows/ci.yml"] {
        assert_eq!(category("execute", command, &run(command), &[], folder()), None, "{command}");
    }
    // What stays covered: the files of the project, however many separators stand between their names.
    for path in ["src//a.rs", "src/./a.rs", r"src\\a.rs", "docs//workflows.md", "src//github//a.rs", "src/./gitlike//a.rs", "notes//.gitattributes"] {
        assert_eq!(category("edit", "Edit a file", &change_of(path), &[], folder()).as_deref(), Some("edit"), "{path}");
    }
    assert_eq!(category("execute", "cat src//a.rs", &run("cat src//a.rs"), &[], folder()).as_deref(), Some("execute:cat"));
}