//! The key `W` over a change, in a window of GPUI's test platform (b3641): the lines of a piece that differ only in the whitespace at their ends are not drawn, the lines that
//! are stand as unchanged, a line under the first says how many are hidden, and the key shows them again. A folder of the test's own with real git, the change over the panes.

use super::more_tests::{Folder, git, open, press, scene};
use super::*;
use crate::workspace::popover_kit::drawn;
use gpui_kit::TestAppContext;

/// A project with `f.txt` of eight lines, of which two are indented after the commit and a third has a letter changed, and nothing is staged: one piece of eleven lines,
/// of which 1 and 2 (taken out) and 3 and 4 (put in) are the indent, and 7 and 8 are the letter.
fn indented_and_changed(name: &str) -> Folder {
    let folder = Folder::new(name);
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    let body = |number: usize, indent: &str, tail: &str| format!("{indent}let x{number} = {number}{tail};\n");
    let before: String = (1..=8).map(|number| body(number, "", "")).collect();
    std::fs::write(dir.join("f.txt"), before).unwrap();
    git(dir, &["add", "f.txt"]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    let after: String = (1..=8).map(|number| match number {
        2 | 3 => body(number, "    ", ""),
        6 => body(number, "", "0"),
        _ => body(number, "", ""),
    })
    .collect();
    std::fs::write(dir.join("f.txt"), after).unwrap();
    folder
}

fn lines_drawn(cx: &mut TestAppContext, scene: &super::more_tests::Scene) -> Vec<String> {
    drawn(cx, scene.handle, "peek-line-")
}

#[gpui_kit::test]
fn w_hides_the_lines_that_differ_in_whitespace_only_and_shows_them_again(cx: &mut TestAppContext) {
    let folder = indented_and_changed("trim_unified");
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    let whole = lines_drawn(cx, &scene);
    assert_eq!(whole.len(), 11, "git's lines: {whole:?}");
    assert!(drawn(cx, scene.handle, "peek-trim-hidden").is_empty(), "nothing is hidden at first");
    press(cx, &scene, "w");
    let now = lines_drawn(cx, &scene);
    assert_eq!(now.len(), 9, "the two lines that were are not drawn: {now:?}");
    assert!(!now.contains(&"peek-line-0-1".to_string()) && !now.contains(&"peek-line-0-2".to_string()), "{now:?}");
    assert!(now.contains(&"peek-line-0-3".to_string()) && now.contains(&"peek-line-0-4".to_string()), "the lines that are stay, as unchanged: {now:?}");
    assert!(now.contains(&"peek-line-0-7".to_string()) && now.contains(&"peek-line-0-8".to_string()), "the letter that changed is still a change: {now:?}");
    assert_eq!(drawn(cx, scene.handle, "peek-trim-hidden"), ["peek-trim-hidden"], "and a line says that some are hidden");
    press(cx, &scene, "w");
    assert_eq!(lines_drawn(cx, &scene), whole, "W again shows every line git gave");
    assert!(drawn(cx, scene.handle, "peek-trim-hidden").is_empty());
}

#[gpui_kit::test]
fn the_side_by_side_view_has_no_cell_where_the_line_that_was_is_hidden(cx: &mut TestAppContext) {
    let folder = indented_and_changed("trim_split");
    let scene = scene(cx, folder.path(), true);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    let whole = lines_drawn(cx, &scene);
    assert!(whole.contains(&"peek-line-0-1".to_string()) && !whole.contains(&"peek-line-0-3".to_string()), "a row has the line that was on its left: {whole:?}");
    press(cx, &scene, "w");
    let now = lines_drawn(cx, &scene);
    assert!(!now.contains(&"peek-line-0-1".to_string()) && now.contains(&"peek-line-0-3".to_string()), "the row has only the line that is: {now:?}");
    assert!(now.contains(&"peek-line-0-7".to_string()), "the letter that changed has its two sides: {now:?}");
    press(cx, &scene, "w");
    assert_eq!(lines_drawn(cx, &scene), whole);
}

#[gpui_kit::test]
fn the_choice_stays_for_the_next_change_that_is_looked_at(cx: &mut TestAppContext) {
    let folder = indented_and_changed("trim_stays");
    let scene = scene(cx, folder.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    press(cx, &scene, "w");
    press(cx, &scene, "escape");
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(lines_drawn(cx, &scene).len(), 9, "the change that is opened next has them hidden too");
}
