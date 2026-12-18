//! Lines picked out of what separates two commits and added to the line of the agent: the words say the two commits (whole hashes, in the order the change goes), the file, and the
//! numbers of the lines on the side they belong to (a line that was taken out is a line of the first commit, one that was put in is a line of the second, one that stands is both's),
//! and the draft that was typed before stays, with nothing sent. The pieces of the words are plain values; the window test goes through ⌘L with the real keys bound, over a folder of its
//! own with real git, where the folder has a change that neither commit has.

use super::add_key_tests::{Folder, Scene, frame, press, scene, told};
use super::kit::{selection_between, selection_for_agent};
use super::*;
use gpui_kit::TestAppContext;
use std::fs;
use std::process::Command;

const FROM: &str = "0123456789abcdef0123456789abcdef01234567";
const TO: &str = "89abcdef0123456789abcdef0123456789abcdef";

/// What git says of `f.txt` between a commit with ten lines and one that changes line 5 and takes line 8 out: one piece, three lines of context on each side.
fn two_commits_apart() -> diff::Diff {
    diff::parse(
        "diff --git a/f.txt b/f.txt\n--- a/f.txt\n+++ b/f.txt\n@@ -2,9 +2,8 @@\n line 2\n line 3\n line 4\n-line 5\n+changed 5\n line 6\n line 7\n-line 8\n line 9\n line 10\n",
    )
}

#[test]
fn the_words_name_both_commits_the_file_and_the_lines_of_each_side_that_were_picked() {
    let shown = two_commits_apart();
    // The line that was taken out is a line of the first commit and the line that was put in is a line of the second: line 5 of each.
    let told = selection_between("f.txt", None, &shown, &[(0, 3), (0, 4)], FROM, TO);
    assert!(told.contains(&format!("git diff {FROM} {TO}")), "both commits whole, in the order the change goes: {told}");
    assert!(told.contains("`f.txt`"), "{told}");
    assert!(told.contains(&format!("Before, in {FROM}: line 5\n")) && told.contains(&format!("After, in {TO}: line 5\n")), "{told}");
    assert!(told.contains("-line 5\n") && told.contains("+changed 5\n"), "the lines are in the block with their signs: {told}");

    // A run of lines is a range, and the two sides count on their own: lines 5 to 8 of the first commit, 5 to 7 of the second.
    let told = selection_between("f.txt", None, &shown, &[(0, 3), (0, 4), (0, 5), (0, 6), (0, 7)], FROM, TO);
    assert!(told.contains(&format!("Before, in {FROM}: lines 5-8\n")) && told.contains(&format!("After, in {TO}: lines 5-7\n")), "{told}");

    // A line that stands has a number in each commit, and the numbers differ after a line was taken out above it.
    let told = selection_between("f.txt", None, &shown, &[(0, 8)], FROM, TO);
    assert!(told.contains(&format!("Before, in {FROM}: line 9\n")) && told.contains(&format!("After, in {TO}: line 8\n")), "{told}");

    // Lines that are apart are listed apart, and a side with none picked is not said.
    let told = selection_between("f.txt", None, &shown, &[(0, 3), (0, 7)], FROM, TO);
    assert!(told.contains(&format!("Before, in {FROM}: lines 5, 8\n")), "{told}");
    assert!(!told.contains("After, in"), "nothing was put in among the lines: {told}");
}

#[test]
fn the_words_for_one_commit_and_the_words_for_a_comparison_differ_and_the_first_are_as_they_were() {
    let shown = two_commits_apart();
    let one = selection_for_agent("f.txt", &shown, &[(0, 3), (0, 4)]);
    assert!(one.starts_with("This part of a change in `f.txt` (git diff):\n"), "{one}");
    assert!(!one.contains("Before, in") && !one.contains(FROM), "a change of the working tree says no commit: {one}");
    let two = selection_between("f.txt", None, &shown, &[(0, 3), (0, 4)], FROM, TO);
    assert!(two.contains(&format!("git diff {FROM} {TO}")) && !two.starts_with("This part of a change in `f.txt` (git diff):"), "{two}");
}

#[test]
fn a_file_that_was_renamed_is_told_with_the_path_it_had_in_the_first_commit() {
    let shown = two_commits_apart();
    let lines = [(0, 3), (0, 4)];
    // The first commit has the file at its old path: the numbers of that side are lines of it, and an agent that is told only the new path would look for them where they are not.
    let told = selection_between("new/f.txt", Some("old/f.txt"), &shown, &lines, FROM, TO);
    let side = |commit: &str| told.lines().find(|line| line.contains(commit) && line.contains("line 5")).unwrap_or_default().to_string();
    assert!(side(FROM).contains("old/f.txt"), "the first side says where the file stood: {told}");
    assert!(!side(TO).contains("old/f.txt") && told.lines().next().unwrap_or_default().contains("new/f.txt"), "the second side and the head are the new path's: {told}");

    // A file that stayed where it was says no other path, and neither does one whose old path is not known.
    let alone = selection_between("f.txt", None, &shown, &lines, FROM, TO);
    assert_eq!(alone.matches("f.txt").count(), 1, "the path is said once: {alone}");
    assert_eq!(selection_between("f.txt", Some("f.txt"), &shown, &lines, FROM, TO), alone, "the same path as before is no rename");
}

#[test]
fn only_the_lines_that_went_are_numbered_where_a_long_selection_is_cut() {
    let mut text = String::from("diff --git a/big.txt b/big.txt\n--- a/big.txt\n+++ b/big.txt\n@@ -1,500 +1,500 @@\n");
    for n in 1..=500 {
        text.push_str(&format!("-old {n}\n+new {n}\n"));
    }
    // 500 pairs are 1000 lines; the file is read as written, and the first 400 lines are what an agent is given.
    let shown = diff::parse(&text);
    let all: Vec<(usize, usize)> = (0..shown.hunks[0].lines.len()).map(|at| (0, at)).collect();
    let told = selection_between("big.txt", None, &shown, &all, FROM, TO);
    assert!(told.contains("more lines"), "what is past the cut is said as a number: {}", &told[told.len().saturating_sub(200)..]);
    assert!(told.contains(&format!("Before, in {FROM}: lines 1-200\n")) && told.contains(&format!("After, in {TO}: lines 1-200\n")), "the numbers are those of the 400 lines that went: {}", &told[..400.min(told.len())]);
}

/// Git for the test's own setup, as nobody in particular and with no hooks of whoever runs the tests.
fn git(dir: &Path, args: &[&str]) -> String {
    let said = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(said.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8_lossy(&said.stdout).trim().to_string()
}

/// A project of two commits on `main`: `f.txt` of ten lines, then the same with line 5 changed and line 8 gone. The file has a third text in the folder, which neither commit has.
fn project(name: &str) -> (Folder, String, String) {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join(format!("cursio-peek-compare-add-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let folder = Folder(dir.clone());
    git(&dir, &["init", "-q", "-b", "main"]);
    let text = |edited: bool| -> String {
        (1..=10).filter(|n| !(edited && *n == 8)).map(|n| if edited && n == 5 { "changed 5\n".to_string() } else { format!("line {n}\n") }).collect()
    };
    fs::write(dir.join("f.txt"), text(false)).unwrap();
    git(&dir, &["add", "f.txt"]);
    git(&dir, &["commit", "-q", "-m", "Start"]);
    let first = git(&dir, &["rev-parse", "HEAD"]);
    fs::write(dir.join("f.txt"), text(true)).unwrap();
    git(&dir, &["commit", "-q", "-am", "Change two lines"]);
    let second = git(&dir, &["rev-parse", "HEAD"]);
    fs::write(dir.join("f.txt"), "only in the folder\n").unwrap();
    (folder, first, second)
}

/// The file of the comparison is looked at, as a press on its row in the page of the comparison does it, and frames until it is read.
fn open_between(cx: &mut TestAppContext, scene: &Scene, folder: &Path, from: &str, to: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| ws.card_peek_compare(folder, from, to, "f.txt", gitops::Kind::Modified, window, cx))
    })
    .expect("the window is open");
    for _ in 0..16 {
        frame(cx, scene);
        if cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().is_some_and(|peek| matches!(peek.state, Looked::Shown(_)))) {
            return;
        }
    }
    panic!("what separates the two commits in the file was not read");
}

/// How many things the Thread has in it: a message that was sent would be one more.
fn items_of(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.workspace.read_with(cx, |ws, cx| ws.panes[&1].terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

#[gpui_kit::test]
fn command_l_adds_the_lines_of_a_comparison_to_the_draft_after_what_was_typed_and_sends_nothing(cx: &mut TestAppContext) {
    let (folder, first, second) = project("add");
    let scene = scene(cx, &folder.0);
    // The person has begun a message; the lines come after it.
    let chat = cx.update(|cx| scene.workspace.read(cx).panes[&1].chat.clone()).expect("a Thread");
    scene.handle.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("why was this changed?", window, cx))).expect("the window is open");
    let sent_before = items_of(cx, &scene);
    open_between(cx, &scene, &folder.0, &first, &second);
    assert_eq!(
        cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().and_then(|peek| peek.compare.clone())),
        Some((first.clone(), second.clone())),
        "the card is of the comparison, in the order that was asked"
    );
    // The lines from the one that was taken out at 5 to the one at 8: both sides have lines in them.
    scene.workspace.update(cx, |ws, _| {
        let peek = ws.files.card.peek.as_mut().expect("a change is looked at");
        let Looked::Shown(shown) = &peek.state else { panic!("the change is shown") };
        let at = |text: &str, side: diff::Side| shown.hunks[0].lines.iter().position(|line| line.text == text && line.side == side).expect("the line is in the piece");
        let (top, bottom) = (at("line 5", diff::Side::Removed), at("line 8", diff::Side::Removed));
        peek.draw.pick = Some(pick::Pick::at((0, top)).to((0, bottom)));
    });
    press(cx, &scene, "cmd-l");

    let said = told(cx, &scene);
    assert!(said.starts_with("why was this changed?"), "what was typed stays, and the lines come after it: {said:?}");
    assert!(said.contains(&format!("git diff {first} {second}")), "both commits, whole and in order: {said:?}");
    assert!(said.contains("`f.txt`") && said.contains(&format!("Before, in {first}: lines 5-8")) && said.contains(&format!("After, in {second}: lines 5-7")), "{said:?}");
    assert!(said.contains("-line 5") && said.contains("+changed 5") && said.contains("-line 8"), "{said:?}");
    assert!(!said.contains("only in the folder"), "nothing of the folder's file is told: {said:?}");
    assert_eq!(items_of(cx, &scene), sent_before, "the lines were added to the draft and not sent");
}
