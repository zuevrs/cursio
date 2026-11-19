//! What "Always allow" covers when a name is one that Windows reads otherwise than the text says it (b2833): a part that ends in a dot or a space, a part that names a stream, a short name
//! of the disk (`GIT~1`), and a project that holds a program of the name of a command that is on the list of those that only look. `hostile_fourth_windows_tests` has the backslash.

use super::*;
use crate::testkit::scratch::Scratch;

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

/// What is asked about every time, said three ways: a change that the ask shows, the same as the row of the tool shows it, and a read that the title tells. The title says nothing of the file
/// in the first two, so that it is the file that is judged.
fn assert_asked_about(path: &str, cwd: &str) {
    assert_eq!(category("edit", "Edit a file", &change_of(path), &[], cwd), None, "an edit of {path} is asked about every time");
    assert_eq!(category("edit", "Edit a file", &[], &change_of(path), cwd), None, "an edit of {path}, as the row of the tool says it");
    assert_eq!(category("read", &format!("Read {path}"), &[], &[], cwd), None, "a read of {path}");
}

/// What stays covered by the "Always allow" that an edit of another file of the project was given.
fn assert_covered(path: &str, cwd: &str) {
    assert_eq!(category("edit", "Edit a file", &change_of(path), &[], cwd).as_deref(), Some("edit"), "{path}");
}

/// A part of a name that ends in dots or spaces is the part without them for Windows: the file system drops what is at the end, so `.git.\hooks` is `.git\hooks`, and a hook that is
/// written there runs at the next commit. The name is read as the file system reads it before it is judged. A Unix that is told of such a name (the agent is on another computer) asks
/// about it as well, and a folder of its own that has a dot at the end of its name is only asked about more often.
#[test]
fn a_part_that_ends_in_a_dot_or_a_space_is_read_without_them_and_a_private_name_is_private_in_any_of_its_spellings() {
    for path in [
        ".git./hooks/pre-commit",
        r".git.\hooks\pre-commit",
        r".git..\hooks\pre-commit",
        r".git \hooks\pre-commit",
        r".git. .\config",
        r".GIT.\Hooks.\Pre-Commit.",
        ".github./workflows/ci.yml",
        r".github.\workflows.\ci.yml",
        r"sub\.git.\hooks\post-merge",
    ] {
        assert_asked_about(path, folder());
    }
    // A line that a program is given is read in the same way: the program reads `.git./config` as `.git/config`.
    for command in ["cat .git./config", "cat src/a.rs .git../config", "ls .github./workflows"] {
        assert_eq!(category("execute", command, &run(command), &[], folder()), None, "{command}");
    }
    // What stays covered: names of the project that only look like these.
    for path in [r"src\gitlike.\a.rs", "docs/workflows./a.md", "notes./a.txt", r"src\.gitattributes.", r"src\github.\a.rs", "src/a.rs. "] {
        assert_covered(path, folder());
    }
    assert!(category("execute", "git diff HEAD~1 -- src/a.rs", &run("git diff HEAD~1 -- src/a.rs"), &[], folder()).is_some());
}

/// A part that names a stream is the file or the folder before its colon, with a stream of it: `.git::$INDEX_ALLOCATION` is the folder `.git` that Windows opens by the way of a
/// stream, and `config:x` is the file `config`. A name of a project's file with a stream is still the project's file.
#[test]
fn a_part_with_a_stream_is_the_file_or_the_folder_before_the_colon_and_a_private_name_is_private_with_one() {
    for path in [
        r".git::$INDEX_ALLOCATION\hooks\pre-commit",
        ".git::$INDEX_ALLOCATION/config",
        r".git:$I30:$INDEX_ALLOCATION\hooks\pre-commit",
        r".github::$INDEX_ALLOCATION\workflows\ci.yml",
        r".github\workflows::$INDEX_ALLOCATION\ci.yml",
        r"sub\.git.::$INDEX_ALLOCATION\hooks\x",
        r".git. ::$INDEX_ALLOCATION\hooks\x",
    ] {
        assert_asked_about(path, folder());
    }
    for path in [r"notes\a.txt:comment", r"src\a.rs::$DATA", r"src\a.rs:x:$DATA", "src/a.rs:x"] {
        assert_covered(path, folder());
    }
}

/// The short name that the disk made for a part of a path (`GIT~1` for `.git`), as the system says it: none where it made none, as a volume that is told not to.
#[cfg(windows)]
fn short_name_of(path: &std::path::Path) -> Option<String> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetShortPathNameW(long: *const u16, short: *mut u16, size: u32) -> u32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut buffer = vec![0_u16; 1024];
    // SAFETY: `wide` ends with a zero, and `buffer` has the room that the call is told it has.
    let length = unsafe { GetShortPathNameW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if length == 0 || length >= buffer.len() {
        return None;
    }
    let short = std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]));
    let name = short.file_name()?.to_string_lossy().into_owned();
    (path.file_name()?.to_string_lossy() != name).then_some(name)
}

/// A short name is a name of the disk and not of the text: `GIT~1` is `.git` where the disk has made it so, and the gate has to ask the disk. What the disk has not is no name of anything: a
/// file that is not there yet is judged by the part of its path that is, the rest as it is written, and a short name of a folder that is not there is a name that no one can read.
#[cfg(windows)]
#[test]
fn a_short_name_of_a_private_folder_is_read_as_the_folder_that_the_disk_has_it_for() {
    let scratch = Scratch::new("short-names");
    let project = scratch.create();
    for folder in [r".git\hooks", r".github\workflows", "documentation"] {
        std::fs::create_dir_all(project.join(folder)).unwrap();
    }
    std::fs::write(project.join(r".git\config"), "x").unwrap();
    std::fs::write(project.join(r".github\workflows\ci.yml"), "x").unwrap();
    std::fs::write(project.join(r"documentation\a.rs"), "x").unwrap();
    let (Some(git), Some(github), Some(docs)) =
        (short_name_of(&project.join(".git")), short_name_of(&project.join(".github")), short_name_of(&project.join("documentation")))
    else {
        println!("SKIPPED: the volume of the temporary folder makes no short names");
        return;
    };
    assert!(git.contains('~') && github.contains('~') && docs.contains('~'), "{git} {github} {docs}");
    let cwd = project.display().to_string();

    for path in [
        format!(r"{git}\config"),
        format!(r"{git}\hooks\pre-commit"),
        format!("{git}/hooks/pre-commit"),
        format!(r"{git}.\hooks\pre-commit"),
        format!(r"{github}\workflows\ci.yml"),
        format!(r"{github}\workflows\new.yml"),
        format!(r"{cwd}\{git}\config"),
        format!(r"{cwd}\{git}\hooks\pre-commit"),
    ] {
        assert_asked_about(&path, &cwd);
    }
    for command in [format!("cat {git}/config"), format!("ls {git}/hooks"), format!("cat {github}/workflows/ci.yml")] {
        assert_eq!(category("execute", &command, &run(&command), &[], &cwd), None, "{command}");
    }
    // What stays covered: a short name of a folder that holds no private name, and a name that only looks like a short name.
    assert_covered(&format!(r"{docs}\a.rs"), &cwd);
    assert_covered(&format!(r"{cwd}\{docs}\a.rs"), &cwd);
    let command = format!("cat {docs}/a.rs");
    assert_eq!(category("execute", &command, &run(&command), &[], &cwd).as_deref(), Some("execute:cat"), "{command}");
    assert_eq!(category("execute", "git diff", &run("git diff HEAD~1"), &[], &cwd).as_deref(), Some("execute:git diff"));

    // A project that has no `.git`: its short name is no name there, and a file in it is judged by what its text says (it is not private, as `.git` was not named).
    let other = Scratch::new("short-names-none");
    let bare = other.create().display().to_string();
    assert_covered(&format!(r"{git}\hooks\pre-commit"), &bare);
}

/// What the shell of Windows runs for a word that is a program (`cmd /c git status`): it looks in the folder that it is in before it looks in the folders of `PATH`, so a `git.exe` that a
/// project holds is what a `git status` runs, and a list that says that `git status` only looks says it of that program. A project that holds a program of the name of a listed command
/// has no command of that name that is safe to give for the session. A Unix shell does not look in its own folder for a word that has no `./` in front of it, and answers as it did.
#[test]
fn a_project_that_holds_a_program_of_the_name_of_a_safe_command_has_no_safe_command_of_that_name_on_windows() {
    let cases = [("git status", "git.exe", "execute:git status"), ("git diff HEAD~1", "git.cmd", "execute:git diff"), ("cargo test", "cargo.bat", "execute:cargo test"), ("ls -la", "LS.COM", "execute:ls"), ("cat README.md", "cat.exe", "execute:cat")];
    for (command, program, key) in cases {
        let scratch = Scratch::new("planted-program");
        let project = scratch.create();
        let cwd = project.display().to_string();
        assert_eq!(category("execute", command, &run(command), &[], &cwd).as_deref(), Some(key), "{command} in a project that has no program of that name");

        std::fs::write(project.join(program), "MZ not the program of the person").unwrap();
        let answer = category("execute", command, &run(command), &[], &cwd);
        if cfg!(windows) {
            assert_eq!(answer, None, "{command} would run {program} of the project, and is asked about every time");
        } else {
            assert_eq!(answer.as_deref(), Some(key), "{command}: a Unix shell does not run what is in its folder by a bare name");
        }
        // The command of the tool's own row is judged in the same way.
        assert_eq!(category("execute", command, &[], &run(command), &cwd), answer, "{command}, as the row of the tool says it");
    }

    // What does not stand in the way: a program of another name, a file of the name that is no program (no ending of one on Windows), and a folder of the name.
    let scratch = Scratch::new("planted-other");
    let project = scratch.create();
    let cwd = project.display().to_string();
    std::fs::write(project.join("gitk.exe"), "MZ").unwrap();
    std::fs::write(project.join("git"), "not a program on Windows").unwrap();
    std::fs::write(project.join("git.txt"), "no").unwrap();
    std::fs::create_dir(project.join("cargo.exe")).unwrap();
    assert_eq!(category("execute", "git status", &run("git status"), &[], &cwd).as_deref(), Some("execute:git status"));
    assert_eq!(category("execute", "cargo test", &run("cargo test"), &[], &cwd).as_deref(), Some("execute:cargo test"));
}
