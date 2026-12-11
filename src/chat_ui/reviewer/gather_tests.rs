//! What the window reads of a turn for its brief: from the rows, and from the turn's own checkpoint, and no file that
//! the turn left alone.

use super::brief::{Turn, review_brief};
use super::gather::{kept_turn, read_kept, turn_of_rows};
use crate::chat::{Detail, How, Item, Tool, ToolState};
use std::path::{Path, PathBuf};

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

fn edit(path: &str, lines: Vec<Detail>) -> Item {
    let mut details = vec![Detail::File(path.into())];
    details.extend(lines);
    Item::Tool(Tool { id: path.into(), title: format!("Edit {path}"), kind: "edit".into(), state: ToolState::Done, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// A throwaway project: a git folder with files that were there before the turn, and a `.env` that the turn will never touch.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-review-brief-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
    std::fs::write(dir.join("src/lib.rs"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(dir.join("README.md"), "read me\n").unwrap();
    std::fs::write(dir.join("kept.txt"), "kept\n").unwrap();
    std::fs::write(dir.join(".env"), "API_KEY=from-the-env-file-0123456789\n").unwrap();
    dir
}

fn kept_of(dir: &Path, scope: &str) -> crate::chat_checkpoint::Turn {
    crate::chat_checkpoint::Turn { root: dir.to_path_buf(), scope: scope.into(), n: 1 }
}

#[test]
fn the_brief_of_a_kept_turn_has_its_own_files_and_diff_and_no_file_that_the_turn_left_alone() {
    let dir = project("kept");
    let scope = "chat-review-brief";
    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    // The turn edits one file, with a line that looks like a key, and makes another. README.md, kept.txt and .env are not touched.
    std::fs::write(dir.join("src/lib.rs"), "one\nTWO\nthree\nAPI_KEY=sk-test-0123456789abcdef\n").unwrap();
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/new.md"), "new\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let (files, diff) = read_kept(&kept_of(&dir, scope)).unwrap();
    assert_eq!(files, ["docs/new.md", "src/lib.rs"]);
    let brief = review_brief(&Turn { request: "make it say TWO".into(), answer: "Done.".into(), files, diff });
    assert!(brief.contains("diff --git a/src/lib.rs b/src/lib.rs") && brief.contains("-two\n+TWO\n"), "the checkpoint's own diff is in it:\n{brief}");
    assert!(brief.contains("+API_KEY=sk-test-0123456789abcdef\n"), "a line that looks like a key is sent as it is");
    for left_alone in ["README.md", "kept.txt", ".env", "from-the-env-file", "read me"] {
        assert!(!brief.contains(left_alone), "{left_alone:?} is no part of the turn, and the brief says nothing of it:\n{brief}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_turn_whose_checkpoints_are_gone_says_so_and_a_turn_that_was_never_kept_has_none() {
    let dir = project("gone");
    assert_eq!(read_kept(&kept_of(&dir, "no-such-scope")).unwrap_err(), "the checkpoint of this turn is gone");
    let rows = vec![user("fix it"), footer(), Item::Checkpoint { turn: 1, scope: "s".into(), root: dir.to_string_lossy().into_owned(), files: 2 }];
    let kept = kept_turn(&rows, 1).expect("the row under the footer names the checkpoints");
    assert_eq!((kept.scope.as_str(), kept.n, kept.root.as_path()), ("s", 1, dir.as_path()));
    // No row, or a row of a turn that changed no file, or an end that is no footer (a turn told again from a session): none.
    assert!(kept_turn(&rows[..2], 1).is_none());
    let none_changed = vec![user("hi"), footer(), Item::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files: 0 }];
    assert!(kept_turn(&none_changed, 1).is_none());
    assert!(kept_turn(&rows, 0).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_turn_with_no_checkpoint_is_read_from_its_rows_and_only_from_its_own_turn() {
    let cwd = "/work/proj";
    let rows = vec![
        user("first: fix the lexer"),
        edit("/work/proj/src/lexer.rs", vec![Detail::Same("fn lex() {".into()), Detail::Removed("    a();".into()), Detail::Added("    b();".into()), Detail::Skip(12), Detail::Added("    c();".into())]),
        Item::Said("Fixed the lexer.".into()),
        footer(),
        user("second: touch the parser"),
        edit("src/parser.rs", vec![Detail::Added("fn parse() {}".into())]),
        Item::Said("Added a parser.".into()),
        Item::Said("And it is tested.".into()),
        footer(),
    ];
    let first = turn_of_rows(&rows, 3, cwd);
    assert_eq!(first.request, "first: fix the lexer");
    assert_eq!(first.answer, "Fixed the lexer.");
    assert_eq!(first.files, ["src/lexer.rs"], "a path under the folder of the Thread is told from the top of the project");
    assert_eq!(
        first.diff,
        "diff --git a/src/lexer.rs b/src/lexer.rs\n--- a/src/lexer.rs\n+++ b/src/lexer.rs\n fn lex() {\n-    a();\n+    b();\n@@ 12 lines that did not change are left out @@\n+    c();\n"
    );
    let second = turn_of_rows(&rows, 8, cwd);
    assert_eq!(second.request, "second: touch the parser");
    assert_eq!(second.answer, "Added a parser.\n\nAnd it is tested.", "the messages of the turn, joined");
    assert_eq!(second.files, ["src/parser.rs"], "the file of the turn before is not this turn's");
    assert!(!second.diff.contains("lexer"));
    // A turn that was told again from a session ends at its last row, and is read the same way.
    assert_eq!(turn_of_rows(&rows[..3], 2, cwd).files, ["src/lexer.rs"]);
}

/// The paths of a turn that the system spells in more than one way are told from the folder of the Thread whichever way the agent wrote the two (`/` for `\`, the other case of a name, a drive
/// in a small letter), one outside the folder is told whole, and a header names a file with `/` as git does: `a/src/lexer.rs`, and never `a/src\lexer.rs` or `a/C:\...`. A Unix has its own cases: two `/`
/// between two names, and a path outside that begins with `/`, which has no `a/` and no `b/`.
#[test]
fn a_turn_of_paths_that_windows_spells_in_other_ways_is_told_from_its_folder_and_headed_with_slashes() {
    let (cwd, first, second, outside, files) = if cfg!(windows) {
        (r"C:\work\proj", r"C:\work\proj\src\lexer.rs", "c:/WORK/proj/src/parser.rs", r"D:\other\notes.md", [r"src\lexer.rs", "src/parser.rs", r"D:\other\notes.md"])
    } else {
        ("/work/proj", "/work/proj/src/lexer.rs", "/work/proj//src/parser.rs", "/opt/other/notes.md", ["src/lexer.rs", "src/parser.rs", "/opt/other/notes.md"])
    };
    let rows = vec![
        user("fix it"),
        edit(first, vec![Detail::Added("one".into())]),
        edit(second, vec![Detail::Added("two".into())]),
        edit(outside, vec![Detail::Added("three".into())]),
        footer(),
    ];
    let turn = turn_of_rows(&rows, 4, cwd);
    assert_eq!(turn.files, files);
    let headed = |name: &str, added: &str| format!("diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n+{added}\n");
    let whole = if cfg!(windows) { "D:/other/notes.md" } else { "/opt/other/notes.md" };
    assert_eq!(turn.diff, format!("{}{}--- {whole}\n+++ {whole}\n+three\n", headed("src/lexer.rs", "one"), headed("src/parser.rs", "two")));
}

/// A file whose line ends alone changed is in the brief by its name; its diff has no line to show, and it does not say that a part of the change was lost, for none was.
#[test]
fn a_file_whose_line_ends_alone_changed_is_named_and_no_part_of_its_change_is_said_to_be_lost() {
    let rows = vec![user("tidy the file"), edit("/work/proj/src/a.rs", vec![Detail::ends_only()]), footer()];
    let turn = turn_of_rows(&rows, 2, "/work/proj");
    assert_eq!(turn.files, ["src/a.rs"]);
    assert!(!turn.diff.contains("not kept"), "{}", turn.diff);
}
