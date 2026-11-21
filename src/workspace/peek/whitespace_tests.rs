//! A change that is nothing but whitespace says so over its pieces (`only_whitespace`): the lines are drawn as git has them, and a person who looks for
//! what changed is told at once that no letter of it did. The rule is pinned on lines, and the sentence in a window of GPUI's test platform (a folder of
//! the test's own with real git, the change over the panes).

use super::more_tests::{Folder, git, open, project, scene};
use super::*;
use crate::workspace::popover_kit::drawn;
use diff::{Diff, Hunk, Line, Side};
use gpui_kit::TestAppContext;
use std::fs;

/// A change of the one piece that has these lines, given as their side and their words.
fn piece(lines: &[(Side, &str)]) -> Diff {
    let lines = lines.iter().map(|(side, text)| Line { side: *side, text: text.to_string(), old: None, new: None }).collect();
    Diff { hunks: vec![Hunk { head: "@@ -1,3 +1,3 @@".to_string(), lines }], binary: false }
}

#[test]
fn a_change_of_spaces_tabs_and_line_ends_only_is_whitespace_only() {
    use Side::*;
    assert!(only_whitespace(&piece(&[(Removed, "let x = 1;"), (Added, "    let x = 1;")])), "an indent");
    assert!(only_whitespace(&piece(&[(Added, ""), (Added, "   ")])), "blank lines put in");
    assert!(only_whitespace(&piece(&[(Removed, "a"), (Removed, "b"), (Added, "a b")])), "two lines joined");
    assert!(only_whitespace(&piece(&[(Removed, "a"), (Note, "\\ No newline at end of file"), (Added, "a")])), "the end of the file gained a line end");
    assert!(only_whitespace(&piece(&[(Removed, "x\t"), (Added, "x\r")])), "a tab for a carriage return");
}

#[test]
fn a_change_of_letters_or_of_nothing_is_not() {
    use Side::*;
    assert!(!only_whitespace(&piece(&[(Removed, "let x = 1;"), (Added, "let x = 2;")])), "a letter changed");
    assert!(!only_whitespace(&piece(&[(Added, "new")])), "a line put in");
    assert!(!only_whitespace(&piece(&[(Context, "same"), (Context, "same")])), "no line put in or taken out");
    assert!(!only_whitespace(&Diff::default()), "no change");
    assert!(!only_whitespace(&Diff { binary: true, ..piece(&[(Removed, "a"), (Added, "a")]) }), "not text");
    assert!(!only_whitespace(&piece(&[(Removed, "a"), (Removed, "b"), (Added, "b"), (Added, "a")])), "the lines changed places");
}

/// A project with `f.txt` of six lines committed with each indented by `before` spaces, then written over with `after` of them, and not staged.
fn indented(name: &str, before: usize, after: usize) -> Folder {
    let folder = Folder::new(name);
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    let body = |spaces: usize| -> String { (1..=6).map(|number| format!("{}let x{number} = {number};\n", " ".repeat(spaces))).collect() };
    fs::write(dir.join("f.txt"), body(before)).unwrap();
    git(dir, &["add", "f.txt"]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    fs::write(dir.join("f.txt"), body(after)).unwrap();
    folder
}

#[gpui_kit::test]
fn a_change_that_is_only_whitespace_says_so_over_its_pieces(cx: &mut TestAppContext) {
    let folder = indented("ws_on", 2, 4);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(drawn(cx, scene.handle, "peek-only-whitespace"), ["peek-only-whitespace"]);
}

#[gpui_kit::test]
fn a_change_of_letters_says_nothing_of_whitespace(cx: &mut TestAppContext) {
    let folder = project("ws_off", 40, &[20]);
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert!(drawn(cx, scene.handle, "peek-only-whitespace").is_empty());
}
