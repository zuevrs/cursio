//! A project whose lines end with CR LF. The setting that the Git for Windows installer makes is `core.autocrlf=true`: the index keeps LF and the folder has CR LF; a project that was
//! made on Windows without it keeps CR LF in the index as well, and git then says its diff with a carriage return at the end of every line. How a line comes out in the three places
//! that read a file of either kind, in a clone that is made here and a file that is edited after its commit:
//! * Changes: the counts of the list, the lines of the diff that the peek draws, and a file that git does not know yet, each line with the number it has;
//! * the preview of a file: what is read of it, and how many lines it has;
//! * the editor: a file is opened at a line by its number (`editor::launch_args`, `--goto FILE:LINE`), and an editor counts the lines of a CR LF file as `str::lines` does, so the
//!   number that a line has in Changes is the place of that line among the lines of the file.

use crate::diff::{self, Count, Side};
use crate::disk::{self, Mark, Seen};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A folder of the test's own, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-crlf-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    crate::os_fs::canonical(&dir).unwrap_or(dir)
}

/// The git of the person who runs the tests, with nothing of theirs read: a home of its own, and no configuration but the clone's. `None` where there is no git.
fn git(dir: &Path, args: &[&str]) -> Option<std::process::Output> {
    let program = disk::git()?;
    Command::new(program)
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
        .env("GIT_CONFIG_SYSTEM", crate::os_paths::null_device())
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .ok()
}

/// The lines of the file as it was committed: `line 1` to `line 8`.
fn committed() -> Vec<String> {
    (1..=8).map(|number| format!("line {number}")).collect()
}

/// The lines of the file after the person's edit: the second changed, the fifth taken out, one put after the last.
fn edited() -> Vec<String> {
    let mut lines = committed();
    lines[1] = "LINE 2".to_string();
    lines.remove(4);
    lines.push("line 9".to_string());
    lines
}

/// The lines as a Windows editor writes them: each ends with a carriage return and a line feed.
fn crlf(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\r\n")).collect()
}

/// A clone with `core.autocrlf` as asked, whose `crlf.txt` was committed with CR LF line ends (`git add` makes them LF in the index where `autocrlf` is on, and keeps them where it
/// is off), then edited with CR LF line ends, and a `new.txt` beside it that git does not know yet. `None`, with the reason said, where there is no git or a place refuses it its
/// folders.
fn project(name: &str, autocrlf: bool) -> Option<PathBuf> {
    disk::git()?;
    let dir = folder(name);
    let init = git(&dir, &["init", "-q", "-b", "main"])?;
    if !init.status.success() {
        let said = String::from_utf8_lossy(&init.stderr).into_owned();
        // The sandbox of an agent protects the hooks folder of a clone: that is not what this test is about.
        assert!(said.contains("Operation not permitted"), "git init: {said}");
        println!("SKIPPED: {name}: git is refused its folders here (Operation not permitted)");
        return None;
    }
    let run = |args: &[&str]| {
        let said = git(&dir, args).expect("git runs");
        assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    };
    run(&["config", "core.autocrlf", if autocrlf { "true" } else { "false" }]);
    fs::write(dir.join("crlf.txt"), crlf(&committed())).unwrap();
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "first"]);
    fs::write(dir.join("crlf.txt"), crlf(&edited())).unwrap();
    fs::write(dir.join("new.txt"), crlf(&["n1", "n2", "n3"].map(String::from))).unwrap();
    Some(dir)
}

#[test]
fn a_file_with_cr_lf_line_ends_comes_out_in_changes_the_preview_and_at_the_editor_as_the_lines_it_has_with_autocrlf_on_and_off() {
    for (name, autocrlf) in [("on", true), ("off", false)] {
        let Some(dir) = project(name, autocrlf) else { return };
        let how = format!("core.autocrlf={autocrlf}");
        let now = edited();
        let before = committed();

        // Changes, the list: the file that was edited, and the one that is new, with the counts of what was put in and taken out.
        let changes = disk::status(&dir).unwrap();
        let paths: Vec<&str> = changes.iter().map(|change| change.path.as_str()).collect();
        assert_eq!(paths, ["crlf.txt", "new.txt"], "{how}");
        assert!(changes[0].mark == Mark::Modified && changes[1].mark == Mark::Untracked, "{how}: the file was edited, the other is new");
        let counts = disk::counts(&dir, &changes);
        assert_eq!(counts["crlf.txt"], Count { added: 2, removed: 2, binary: false }, "{how}: two lines were put in and two taken out, a line end is not a change");
        assert_eq!(counts["new.txt"], Count { added: 3, removed: 0, binary: false }, "{how}: a file that is new is as many lines as it has");

        // Changes, the diff of the edited file: the lines are the lines of the file, with no carriage return left, each where it is.
        let Seen::Diff { text } = disk::seen(&dir, "crlf.txt", Mark::Modified) else { panic!("{how}: git knows the file, so it says a diff") };
        if !autocrlf {
            assert!(text.contains('\r'), "{how}: git keeps the carriage returns of the lines that it compares, which is what this test is about: {text:?}");
        }
        let parsed = diff::parse(&text);
        assert_eq!(parsed.counts(), (2, 2), "{how}: the diff says what the list says: {text:?}");
        assert_eq!(parsed.hunks.len(), 1, "{how}: the edits are near each other, so they are one piece");
        let mut context = 0;
        for line in parsed.hunks.iter().flat_map(|hunk| &hunk.lines) {
            assert!(!line.text.contains('\r'), "{how}: a line of the diff has its carriage return: {line:?}");
            if matches!(line.side, Side::Added | Side::Context) {
                let place = line.new.expect("a line that is in the file has a number there");
                assert_eq!(now.get(place - 1), Some(&line.text), "{how}: {line:?} is not line {place} of the file");
            }
            if matches!(line.side, Side::Removed | Side::Context) {
                let place = line.old.expect("a line that was in the file has a number there");
                assert_eq!(before.get(place - 1), Some(&line.text), "{how}: {line:?} was not line {place} of the file");
            }
            context += usize::from(line.side == Side::Context);
        }
        assert_eq!(context, 6, "{how}: the lines that did not change are said once each, and none of them twice");

        // Changes, a file that git does not know yet: all of it put in, line by line.
        let Seen::New { text } = disk::seen(&dir, "new.txt", Mark::Untracked) else { panic!("{how}: git does not know the file, so it is read as it is") };
        let all = diff::all_added(&text, diff::MOST_NEW);
        let put: Vec<&str> = all.hunks[0].lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(put, ["n1", "n2", "n3"], "{how}");
        assert_eq!(all.hunks[0].head, "@@ -0,0 +1,3 @@ new file", "{how}");
        assert_eq!(all.hunks[0].lines.iter().map(|line| line.new).collect::<Vec<_>>(), [Some(1), Some(2), Some(3)], "{how}");

        // The preview: the file is read as it is, with its line ends, and has the lines that it has.
        let glance = disk::glance(&dir, "crlf.txt", disk::GLANCE_BYTES, disk::GLANCE_LINES).unwrap();
        let read = glance.text.as_deref().expect("a text file is read as text");
        assert!(read.contains("\r\n"), "{how}: the file is read as it is");
        assert_eq!(glance.lines, now.len(), "{how}: the preview counts the lines that the file has");
        assert_eq!(read.lines().collect::<Vec<_>>(), now.iter().map(String::as_str).collect::<Vec<_>>(), "{how}: the rows of the preview are made of these lines");

        // The editor: a line that Changes picks (the second, which was changed, and the last, which was put in) is the line of the file that the editor goes to.
        for (picked, number) in [("LINE 2", 2), ("line 9", 8)] {
            let line = parsed.hunks.iter().flat_map(|hunk| &hunk.lines).find(|line| line.side == Side::Added && line.text == picked).expect("the line is in the diff");
            assert_eq!(line.new, Some(number), "{how}: {picked}");
            assert_eq!(now[number - 1], picked, "{how}: and it is that line of the file");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
