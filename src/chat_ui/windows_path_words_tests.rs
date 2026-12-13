//! What a path is in the words of a Thread when the system writes one with a drive and backslashes: the object of a row (`rich::object_of`), the files that the field offers from what
//! a call said (`cards::derive_suggestions`), what a command line says of itself (`chat_tools::says_little_or_much`) and where `Always allow` is given for an edit
//! (`govern::category`). Each has the cases of a Mac beside it, so that a `/` path, an address and a `file:line` stay as they were. A Unix reads a `\` as a letter of a name, so
//! what a Windows path does there is the answer that it always gave. The turn that a review reads from its rows is tested with its file (`reviewer/gather_tests.rs`).

use super::cards::derive_suggestions;
use super::govern::category;
use super::rich::{Object, object_of};
use crate::chat::{self, Detail};
use crate::chat_tools::says_little_or_much;
use std::path::{Path, PathBuf};

fn path_with(path: &str, note: &str) -> Object {
    Object::Path { path: path.to_string(), note: note.to_string() }
}

// ---- the object of a row ----------------------------------------------------------------------------------------------------------

/// A title whose first word has a `\` in it, or a drive, is a path on Windows although it has no `/` and may have no extension; the rest of the title is said quietly after it.
#[test]
fn a_title_that_begins_with_a_path_of_windows_is_a_path_where_the_system_writes_one_so() {
    for (said, want) in [
        (r".\scripts\gen --fast", path_with(r".\scripts\gen", "--fast")),
        (r"..\tools\gen (lines 1-40)", path_with(r"..\tools\gen", "(lines 1-40)")),
        (r"C:\work\bin\run (lines 1-40)", path_with(r"C:\work\bin\run", "(lines 1-40)")),
        (r"\\host\share\bin\run -v", path_with(r"\\host\share\bin\run", "-v")),
    ] {
        if cfg!(windows) {
            assert_eq!(object_of(said, None), want, "{said}");
        } else {
            // A Unix has no such place: the `\` is a letter of a name, and these are words.
            assert_eq!(object_of(said, None), Object::Words(said.to_string()), "{said}");
        }
    }
}

/// A path that the title gives with its folders is said as the agent wrote it, whichever separator it has; the file of the call stands in for a bare name only.
#[test]
fn a_path_that_the_title_gives_with_folders_is_kept_as_it_was_written_and_a_bare_name_is_the_calls_own_file() {
    let (head, whole) = if cfg!(windows) { (r"src\bin\run", r"C:\work\src\bin\run") } else { ("src/bin/run", "/work/src/bin/run") };
    assert_eq!(object_of(head, Some(whole)), path_with(head, ""));
    assert_eq!(object_of(&format!("{head} -v"), Some(whole)), path_with(head, "-v"));
    assert_eq!(object_of("main.rs:42", Some(whole)), path_with(whole, ""));
}

/// The Mac's cases, which no system changes: a `/` path, a `file:line`, an address and a sentence.
#[test]
fn what_a_title_says_with_slashes_with_a_place_in_a_file_or_as_an_address_is_the_object_that_it_was() {
    assert_eq!(object_of("src/main.rs (lines 1-40)", None), path_with("src/main.rs", "(lines 1-40)"));
    assert_eq!(object_of("src/main.rs:42", Some("/w/src/main.rs")), path_with("src/main.rs:42", ""));
    assert_eq!(object_of("main.rs:42", Some("/w/src/main.rs")), path_with("/w/src/main.rs", ""));
    assert_eq!(object_of("https://example.com/a/b docs", None), Object::Words("https://example.com/a/b docs".to_string()));
    assert_eq!(object_of("Starting first omp agent", None), Object::Words("Starting first omp agent".to_string()));
}

// ---- the files that the field offers ------------------------------------------------------------------------------------------------

/// A Thread of `cwd` with one call of `kind` whose title is `title` and that has no detail of its own: what it says of its file is in the words of its row.
fn called_by_title(cwd: &Path, kind: &str, title: &str) -> chat::ChatLog {
    let mut log = chat::ChatLog { cwd: cwd.to_string_lossy().into_owned(), ..Default::default() };
    log.apply(chat::Event::ToolBegan { id: "t1".into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None });
    log.apply(chat::Event::ToolEnded { id: "t1".into(), title: title.into(), ok: true, details: Vec::new(), stopped: false });
    log
}

/// The first word of the row is the file, and the words of a row end at a space: a folder with a space in its name cannot say a file there, which is not what is asked here.
fn is_said_in_one_word(path: &Path) -> bool {
    !path.to_string_lossy().contains(char::is_whitespace)
}

/// The project of a Thread, made one step inside a folder of the test's own. The disk is asked whether the project is a folder under the folder that holds it (`stuck_disk::looked_in`: the paths of
/// one mount are one place, and a question that is out for a place turns the next one away at once), so a project straight under the shared temporary folder is asked under the same place by every test
/// of this file that runs at the same moment, and the one that asks second finds no folder and offers no file. Inside a folder of its own, each test asks a place that no other test asks.
fn project_of(name: &str) -> PathBuf {
    let project = crate::testkit::scratch::fresh(name).join("project");
    std::fs::create_dir_all(&project).unwrap();
    project
}

/// A file named by its drive, with the place in it that follows (`C:\work\a.rs:12`), is the file: the colon of the drive is not the colon of a place.
#[test]
fn a_file_that_a_row_names_with_its_drive_and_a_place_in_it_is_offered() {
    let folder = project_of("suggest-drive");
    let file = folder.join("kept.rs");
    std::fs::write(&file, "pub fn kept() {}\n").unwrap();
    if is_said_in_one_word(&file) {
        let whole = file.to_string_lossy().into_owned();
        for title in [format!("Read {whole}:12"), format!("Read {whole}:12:3"), format!("Read {whole}")] {
            let (files, _) = derive_suggestions(&called_by_title(&folder, "read", &title));
            assert_eq!(files, std::slice::from_ref(&whole), "{title}");
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// A name with folders but no dot (`bin\run`) is a path of the system it is written on, and is offered where it is a file; a bare name with no dot is not asked for.
#[test]
fn a_file_with_no_extension_that_a_row_names_with_its_folders_is_offered_and_one_with_none_is_not() {
    let folder = project_of("suggest-bare");
    std::fs::create_dir_all(folder.join("bin")).unwrap();
    std::fs::write(folder.join("bin").join("run"), "run\n").unwrap();
    std::fs::write(folder.join("Makefile"), "all:\n").unwrap();
    let in_folders = format!("bin{}run", std::path::MAIN_SEPARATOR);
    let (files, _) = derive_suggestions(&called_by_title(&folder, "read", &format!("Read {in_folders}")));
    assert_eq!(files, [in_folders], "the name of a file with folders in it is a path");
    let (files, _) = derive_suggestions(&called_by_title(&folder, "read", "Read Makefile"));
    assert!(files.is_empty(), "a bare name with no dot is not told from a word: {files:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The Mac's cases: a `/` path with a place in it, as it was.
#[test]
fn a_file_that_a_row_names_with_slashes_and_a_place_in_it_is_offered_as_it_was() {
    let folder = project_of("suggest-slashes");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("src").join("kept.rs"), "pub fn kept() {}\n").unwrap();
    let (files, _) = derive_suggestions(&called_by_title(&folder, "read", "Read src/kept.rs:12"));
    assert_eq!(files, ["src/kept.rs"]);
    let _ = std::fs::remove_dir_all(&folder);
}

// ---- what a command line says of itself -----------------------------------------------------------------------------------------------

/// A command run by its path, or by the program that reads a script or a piece of text, says nothing of what it is for. A Windows names such a program with its ending and in any case.
#[test]
fn a_command_of_a_program_of_windows_says_little_by_its_path_or_its_runner() {
    for command in [
        r"C:\tools\build.exe --release",
        r".\run.ps1",
        r"..\bin\gen",
        "powershell.exe -c Get-ChildItem",
        "PowerShell -NoProfile -c ls",
        "pwsh.exe -c ls",
        "python3.12.exe x.py",
    ] {
        // A Unix has none of them: `.exe` is part of the name there, and a `\` is a letter of it.
        assert_eq!(says_little_or_much(command), cfg!(windows), "{command}");
    }
}

/// The Mac's cases: a path with `/`, the runners by name, and the commands that say what they do.
#[test]
fn a_command_that_says_what_it_does_is_said_and_one_that_says_little_is_not_on_any_system() {
    for command in ["/usr/bin/python3 x.py", "python3 x.py", "bash run.sh", "node -e 'x'", "./run.sh"] {
        assert!(says_little_or_much(command), "{command}");
    }
    for command in ["cargo build", "git status", "npm test", "cargo.exe build"] {
        assert!(!says_little_or_much(command), "{command}");
    }
}

// ---- where `Always allow` is given for an edit ----------------------------------------------------------------------------------------

fn change_of(path: &str) -> Vec<Detail> {
    vec![Detail::File(path.into()), Detail::Added("x".into())]
}

/// A file of the project is inside it whichever way its path is spelt: `/` for `\`, the other case of a name or of the drive, `\\?\` in front, a separator of each kind in one path. A Unix
/// has what it always had: a `/` between the names, doubled or after a `.`, and a path from the folder.
#[test]
fn always_allow_for_edits_is_offered_for_a_file_in_the_project_in_whatever_spelling_its_path_comes() {
    let (cwd, inside): (&str, [&str; 5]) = if cfg!(windows) {
        (r"C:\work\app", [r"c:\work\app\src\a.rs", "C:/work/app/src/a.rs", r"C:\WORK\App\src\a.rs", r"\\?\C:\work\app\src\a.rs", r"C:\work\app/src\a.rs"])
    } else {
        ("/work/app", ["/work/app/src/a.rs", "/work/app//src/a.rs", "/work/app/./src/a.rs", "src/a.rs", "src/./a.rs"])
    };
    for file in inside {
        assert_eq!(category("edit", "Edit a file", &change_of(file), &[], cwd).as_deref(), Some("edit"), "{file} is in the project {cwd}");
    }
}

/// And it is not given for what is not in the project, in any spelling: another folder, a `..` that leaves it (also where the folder is spelt in another way), another drive, a folder whose name
/// only begins as the project's, a share, and the home folder.
#[test]
fn always_allow_for_edits_is_not_offered_for_a_file_outside_the_project_in_any_spelling() {
    let (cwd, outside): (&str, [&str; 5]) = if cfg!(windows) {
        (r"C:\work\app", [r"C:\work\other\src\a.rs", "c:/work/app/../other/a.rs", r"D:\work\app\src\a.rs", r"C:\work\apple\src\a.rs", r"\\server\share\work\app\src\a.rs"])
    } else {
        ("/work/app", ["/work/other/a.rs", "/work/app/../other/a.rs", "/work/apple/a.rs", "/opt/tool/a.rs", "~/a.rs"])
    };
    for file in outside {
        assert_eq!(category("edit", "Edit a file", &change_of(file), &[], cwd), None, "{file} is not in the project {cwd}");
        assert_eq!(category("edit", "Edit a file", &[], &change_of(file), cwd), None, "{file}, as the row of the tool says it");
    }
    // One file out of the project among files in it is enough to ask.
    let inside = if cfg!(windows) { r"C:\work\app\src\a.rs" } else { "/work/app/src/a.rs" };
    let mixed = [Detail::File(inside.into()), Detail::File(outside[0].into())];
    assert_eq!(category("edit", "Edit files", &mixed, &[], cwd), None);
}
