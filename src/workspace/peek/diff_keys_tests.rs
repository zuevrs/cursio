//! The keys of a change that is read over the panes (b3596, b3617, b3618, b3615), in a window of GPUI's test platform: a folder of the test's own with real git, the change over
//! the panes, the keys pressed through the window's own dispatch. `⌥H` is the file before this one, as `[` is, and `⌥F5` and `⌥J` are the next piece, as `n` is (the moves that
//! another editor's diff puts on Alt); the keys that scroll the change are the ones that the reference names, so a person who looks for them finds them there.

use super::more_tests::{Folder, Scene, frame, git, most_of, offset_of, open, press, project, scene};
use super::*;
use crate::disk::Change;
use gpui_kit::TestAppContext;
use std::collections::BTreeSet;

/// A project of two files, `a.txt` and `b.txt`, each written over after its commit and not staged.
fn two_files(name: &str) -> Folder {
    let folder = Folder::new(name);
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("b.txt"), "three\nfour\n").unwrap();
    git(dir, &["add", "a.txt", "b.txt"]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    std::fs::write(dir.join("a.txt"), "one\nTWO\n").unwrap();
    std::fs::write(dir.join("b.txt"), "three\nFOUR\n").unwrap();
    folder
}

/// The files that the working tree is said to have changed, none of them staged: the Changes list, whose files are the cards that `[` and `]` walk. Git is not asked: the window is given
/// what it would have read, dated an hour ahead so that it has no reason to read again.
fn changed(cx: &mut TestAppContext, scene: &Scene, paths: &[&str]) {
    let changes: Vec<Change> = paths.iter().map(|path| Change { path: path.to_string(), mark: files::Mark::Modified, from: None }).collect();
    let status_files: Vec<gitops::File> = paths
        .iter()
        .map(|path| gitops::File { path: path.to_string(), from: None, index: None, worktree: Some(gitops::Kind::Modified), conflict: None, untracked: false })
        .collect();
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            let tree = ws.files.tree.as_mut().expect("the window has a tree");
            tree.set_changes(changes.clone());
            let root = tree.root().to_path_buf();
            let branch = gitops::Branch { name: Some("main".to_string()), oid: Some("0123456789abcdef".to_string()), upstream: None, ahead: 0, behind: 0 };
            let at = std::time::Instant::now() + std::time::Duration::from_secs(3600);
            ws.files.card.ship.read = Some(crate::workspace::ship::Read { root, status: gitops::Status { branch, files: status_files, more: 0 }, branch_changes: None, at, of: changes, settled: Vec::new() });
        })
    });
}

/// The file that the change over the panes is of.
fn path_of(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().map(|peek| peek.path.clone()).unwrap_or_default())
}

#[gpui_kit::test]
fn alt_h_goes_to_the_file_before_this_one_as_the_bracket_does(cx: &mut TestAppContext) {
    let project = two_files("alt_h");
    let scene = scene(cx, project.path(), false);
    changed(cx, &scene, &["a.txt", "b.txt"]);
    open(cx, &scene, "b.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(path_of(cx, &scene), "b.txt");
    press(cx, &scene, "alt-h");
    assert_eq!(path_of(cx, &scene), "a.txt", "⌥H is the file before");
    press(cx, &scene, "alt-h");
    assert_eq!(path_of(cx, &scene), "a.txt", "and at the first of them there is none before it");
    // The other Alt chords are no keys of the change, with Shift held it is no ⌥H, and the brackets do what they did. Mended to the new fact (b3615): `⌥J` is the next
    // piece now, so `⌥K` stands for the chords that are none.
    press(cx, &scene, "alt-k");
    press(cx, &scene, "alt-shift-h");
    assert_eq!(path_of(cx, &scene), "a.txt");
    press(cx, &scene, "]");
    assert_eq!(path_of(cx, &scene), "b.txt");
    press(cx, &scene, "alt-h");
    assert_eq!(path_of(cx, &scene), "a.txt", "from the second it is back to the first");
    press(cx, &scene, "]");
    press(cx, &scene, "[");
    assert_eq!(path_of(cx, &scene), "a.txt");
}

#[gpui_kit::test]
fn alt_f5_goes_to_the_next_piece_as_n_does(cx: &mut TestAppContext) {
    // Twenty pieces, a hundred lines apart: far more than a window shows.
    let at: Vec<usize> = (50..2000).step_by(100).collect();
    let project = project("alt_f5", 2000, &at);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(offset_of(cx, &scene), 0.0, "a change is read from its top");
    press(cx, &scene, "n");
    let by_n = offset_of(cx, &scene);
    assert!(by_n < -100.0, "n goes down to the next piece: {by_n}");
    press(cx, &scene, "home");
    assert_eq!(offset_of(cx, &scene), 0.0);
    press(cx, &scene, "alt-f5");
    assert_eq!(offset_of(cx, &scene), by_n, "⌥F5 goes where n goes");
    press(cx, &scene, "alt-f5");
    assert!(offset_of(cx, &scene) < by_n - 100.0, "and on to the one after it: {}", offset_of(cx, &scene));
    // With Shift held it is no ⌥F5 of ours, and with nothing held F5 is not a key of the change.
    let now = offset_of(cx, &scene);
    press(cx, &scene, "alt-shift-f5");
    press(cx, &scene, "f5");
    assert_eq!(offset_of(cx, &scene), now);
}

#[gpui_kit::test]
fn alt_j_goes_to_the_next_piece_as_n_and_alt_f5_do(cx: &mut TestAppContext) {
    // The same twenty pieces, a hundred lines apart.
    let at: Vec<usize> = (50..2000).step_by(100).collect();
    let project = project("alt_j", 2000, &at);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(offset_of(cx, &scene), 0.0, "a change is read from its top");
    press(cx, &scene, "n");
    let by_n = offset_of(cx, &scene);
    assert!(by_n < -100.0, "n goes down to the next piece: {by_n}");
    press(cx, &scene, "home");
    assert_eq!(offset_of(cx, &scene), 0.0);
    press(cx, &scene, "alt-j");
    assert_eq!(offset_of(cx, &scene), by_n, "⌥J goes where n goes");
    press(cx, &scene, "alt-j");
    let second = offset_of(cx, &scene);
    assert!(second < by_n - 100.0, "and on to the one after it: {second}");
    // ⌥F5 goes on from where ⌥J left it: they are one walk.
    press(cx, &scene, "alt-f5");
    assert!(offset_of(cx, &scene) < second - 100.0, "⌥F5 is the next piece after the one ⌥J went to: {}", offset_of(cx, &scene));
    // With Shift held it is no ⌥J of ours, and the plain letter is a line down, as it was.
    let now = offset_of(cx, &scene);
    press(cx, &scene, "alt-shift-j");
    assert_eq!(offset_of(cx, &scene), now);
    press(cx, &scene, "home");
    press(cx, &scene, "j");
    let line = offset_of(cx, &scene);
    assert!(line < 0.0 && line > by_n, "J goes down a few lines and not to a piece: {line} against {by_n}");
}

#[gpui_kit::test]
fn the_keys_that_scroll_a_change_are_the_ones_the_reference_names(cx: &mut TestAppContext) {
    // One piece of three hundred rows: every line of the file is written over, so the body is as long as the window is short.
    let all: Vec<usize> = (1..=150).collect();
    let project = project("scroll_keys", 150, &all);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    // The body is drawn once more, so that its scroll knows how far it goes.
    frame(cx, &scene);
    frame(cx, &scene);
    let down = |cx: &mut TestAppContext| -offset_of(cx, &scene);
    let most = most_of(cx, &scene);
    assert!(most > 1000.0, "a change of 150 lines, each of them written over, scrolls a long way: {most}");
    assert_eq!(down(cx), 0.0);
    press(cx, &scene, "j");
    let line = down(cx);
    assert!(line > 0.0, "J goes down: {line}");
    press(cx, &scene, "k");
    assert_eq!(down(cx), 0.0, "K goes back up by as much");
    press(cx, &scene, "down");
    assert_eq!(down(cx), line, "↓ is J");
    press(cx, &scene, "up");
    assert_eq!(down(cx), 0.0, "↑ is K");
    press(cx, &scene, "space");
    let page = down(cx);
    assert!(page > line, "Space goes down by a page, which is more than a few lines: {page} against {line}");
    press(cx, &scene, "pagedown");
    assert_eq!(down(cx), 2.0 * page, "PageDown is Space");
    press(cx, &scene, "pageup");
    assert_eq!(down(cx), page, "PageUp goes up by a page");
    press(cx, &scene, "end");
    assert_eq!(down(cx), most, "End goes to the end");
    press(cx, &scene, "home");
    assert_eq!(down(cx), 0.0, "Home goes to the top");
}

/// The keys that the second cell of each row of a table of the reference names, apart from the words between them.
fn named_keys(section: &str) -> BTreeSet<String> {
    section
        .lines()
        .filter(|line| line.starts_with('|'))
        .filter_map(|line| line.trim().trim_matches('|').split('|').nth(1).map(str::to_string))
        .flat_map(|cell| cell.split([' ', ',']).filter(|word| !word.is_empty()).map(str::to_string).collect::<Vec<_>>())
        .collect()
}

#[test]
fn the_reference_names_every_key_that_moves_in_a_change() {
    let reference = std::fs::read_to_string(crate::testkit::tree::root().join("docs/REFERENCE.md")).expect("docs/REFERENCE.md");
    let section = reference
        .split("**In a change you are reading**")
        .nth(1)
        .and_then(|rest| rest.split("**Size and look**").next())
        .expect("the reference has the keys of a change you are reading");
    let named = named_keys(section);
    for key in ["↓", "J", "↑", "K", "Space", "PageDown", "PageUp", "Home", "End", "N", "⌥F5", "⌥J", "P", "]", "[", "⌥H", "Z", "⇧Z", "Esc"] {
        assert!(named.contains(key), "{key} is a key of a change that is read and the reference does not name it; it names {named:?}");
    }
}
