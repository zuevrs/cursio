//! What a change is when it is long, in a window of GPUI's test platform: a file that was renamed says what it was (b5168), a change that is cut says how much of it is left and
//! draws it when asked (b5170), a line that is wider than the body goes on in the rows under it and the body counts every one (b5173), and the lines are picked by their numbers
//! and copied (b5175). A folder of the test's own with real git; what is read is where things are and what is on the clipboard, never how big or what colour.

use super::more_tests::{Folder, Scene, frame, git, open, press, project, scene};
use super::*;
use crate::disk::Change;
use crate::workspace::popover_kit::{click, click_at, drawn, spots};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{InputEvent as _, TestAppContext};
use std::fs;

/// The change `change` over the panes, as a click in the list opens it, and frames until it is read.
fn open_change(cx: &mut TestAppContext, scene: &Scene, change: Change, scope: Option<gitops::Scope>) {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.card_peek(change, scope, window, cx))).expect("the window is open");
    for _ in 0..16 {
        frame(cx, scene);
        if cx.update(|cx| scene.workspace.read(cx).files.card.peek.as_ref().is_some_and(|peek| !matches!(peek.state, Looked::Reading))) {
            return;
        }
    }
    panic!("the change was not read");
}

/// What the harness is told of the change over the panes.
fn told(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        scene.workspace.read(cx).peek_describe(&mut out, cx);
        out
    })
}

/// What is on the clipboard.
fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

/// Where a box stands, as its left and top edge, its width and its height; the frame is drawn for it.
fn at(cx: &mut TestAppContext, scene: &Scene, name: &str) -> [f32; 4] {
    spots(cx, scene.handle, name).get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn"))
}

/// A mouse event on this point of the window, with Shift held or not.
fn pointer(cx: &mut TestAppContext, scene: &Scene, what: Pointer, (x, y): (f32, f32), shift: bool) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    let modifiers = gpui_kit::Modifiers { shift, ..Default::default() };
    cx.update_window(scene.handle, |_, window, cx| {
        let input = match what {
            Pointer::Down => gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }.to_platform_input(),
            Pointer::Drag => gpui_kit::MouseMoveEvent { position, pressed_button: Some(gpui_kit::MouseButton::Left), modifiers }.to_platform_input(),
            Pointer::Over => gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers }.to_platform_input(),
            Pointer::Up => gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1 }.to_platform_input(),
        };
        window.dispatch_event(input, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    frame(cx, scene);
}

#[derive(Clone, Copy)]
enum Pointer {
    Down,
    Drag,
    Over,
    Up,
}

/// The middle of the numbers of the line `line` of the first piece, where a press picks it.
fn numbers_of(cx: &mut TestAppContext, scene: &Scene, line: usize) -> (f32, f32) {
    let [x, y, _, height] = at(cx, scene, &format!("peek-line-0-{line}"));
    (x + 12.0, y + height / 2.0)
}

// ---- b5168: a file that was renamed ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_file_that_was_renamed_says_the_name_it_had_then_an_arrow_then_the_name_it_has(cx: &mut TestAppContext) {
    let folder = Folder::new("renamed_head");
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/old_name.txt"), "one\ntwo\nthree\nfour\nfive\n").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    fs::create_dir_all(dir.join("lib")).unwrap();
    git(dir, &["mv", "src/old_name.txt", "lib/new_name.txt"]);
    let scene = scene(cx, dir, false);
    let renamed = Change { path: "lib/new_name.txt".to_string(), mark: files::Mark::Renamed, from: Some("src/old_name.txt".to_string()) };
    open_change(cx, &scene, renamed, Some(gitops::Scope::Staged));
    assert!(told(cx, &scene).contains("peek renamed from: src/old_name.txt"), "the change knows where the file was: {}", told(cx, &scene));
    let old = at(cx, &scene, "peek-renamed-from-name-0");
    let arrow = at(cx, &scene, "peek-renamed-arrow");
    let new = at(cx, &scene, "peek-title-name-0");
    assert!(old[0] + old[2] <= arrow[0] + 0.5, "the old name is before the arrow: {old:?} {arrow:?}");
    assert!(arrow[0] + arrow[2] <= new[0] + 0.5, "and the new name after it: {arrow:?} {new:?}");
    assert!((old[1] - new[1]).abs() < 1.5, "all on one line of the head: {old:?} {new:?}");
    // The folder that it moved from is said too, since it is not the folder it is in.
    assert!(!spots(cx, scene.handle, "peek-renamed-from-rest-0").is_empty(), "a file that was moved says where it was");
    // The head holds what it has room for of the old path; the row under it holds the whole of it (name, then its folders).
    let strip = at(cx, &scene, "peek-renamed-strip");
    assert!(strip[1] > new[1], "the row of the old path is under the head: {strip:?} {new:?}");
    assert!(!spots(cx, scene.handle, "peek-renamed-strip-from-name-0").is_empty() && !spots(cx, scene.handle, "peek-renamed-strip-from-rest-0").is_empty(), "the old name and its folders are in it");

    // The same file, as a change that has no word of a rename, has nothing before its name.
    // MENDED to the new fact: a scope is read as git says the file stands in it (a rename too), so a change that has no word of a rename is opened on its own, without the scope.
    open_change(cx, &scene, Change { path: "lib/new_name.txt".to_string(), mark: files::Mark::Modified, from: None }, None);
    assert!(drawn(cx, scene.handle, "peek-renamed-").is_empty(), "no arrow where nothing was renamed: {:?}", drawn(cx, scene.handle, "peek-renamed-"));
    assert!(!told(cx, &scene).contains("renamed from"));
}

#[test]
fn a_rename_in_one_folder_names_the_old_name_alone_and_one_that_moved_says_where_it_was() {
    let same = fit_rename("src/ui/a.rs", "src/ui/b.rs", 60);
    assert_eq!(same.old, ("a.rs".to_string(), None), "the folder is the same, so it is said once, after the new name");
    assert_eq!(same.new, ("src/ui/".to_string(), "b.rs".to_string()));
    let moved = fit_rename("src/a.rs", "lib/b.rs", 60);
    assert_eq!(moved.old, ("a.rs".to_string(), Some("src/".to_string())));
    assert_eq!(moved.new, ("lib/".to_string(), "b.rs".to_string()));
    // With little room the new path is what keeps it: the old side is a third of the room at the most and the new name stays whole.
    let tight = fit_rename("a/very/long/folder/path/old_name_of_the_file.rs", "another/long/folder/path/new_name.rs", 30);
    assert!(tight.old.0.chars().count() <= 10, "the old name is cut to a third of the room: {:?}", tight.old);
    assert_eq!(tight.new.1, "new_name.rs");
    // A name alone, with no folder, and a folder that is a name of its own.
    let bare = fit_rename("a.rs", "b.rs", 40);
    assert_eq!((bare.old, bare.new), (("a.rs".to_string(), None), (String::new(), "b.rs".to_string())));
}

// ---- b5170: a change that is cut ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_new_file_that_is_cut_says_how_many_lines_are_left_and_show_the_rest_draws_them(cx: &mut TestAppContext) {
    let folder = Folder::new("rest_new");
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("keep.txt"), "x\n").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    // A new file is one piece, so the cut is inside it: there was no word of that before, the change stopped and said nothing.
    let text: String = (1..=MOST_DRAWN + 300).map(|number| format!("line {number}\n")).collect();
    fs::write(dir.join("big.txt"), text).unwrap();
    let scene = scene(cx, dir, false);
    open(cx, &scene, "big.txt", files::Mark::Untracked, None);
    press(cx, &scene, "end");
    assert_eq!(drawn(cx, scene.handle, "peek-rest"), ["peek-rest"], "the row that says so is the last of what is drawn");
    assert_eq!(drawn(cx, scene.handle, "peek-show-rest"), ["peek-show-rest"], "and it holds the way on");
    assert!(drawn(cx, scene.handle, &format!("peek-line-0-{}", MOST_DRAWN + 100)).is_empty(), "a line past the cut is not drawn");
    assert!(!told(cx, &scene).contains("peek rest"));

    click(cx, scene.handle, "peek-show-rest", "peek-show-rest");
    assert!(told(cx, &scene).contains("peek rest: drawn"));
    assert!(drawn(cx, scene.handle, "peek-rest").is_empty(), "nothing is left to say once the rest is drawn");
    press(cx, &scene, "end");
    let last = MOST_DRAWN + 299;
    assert!(!drawn(cx, scene.handle, &format!("peek-line-0-{last}")).is_empty(), "the last line of the file is drawn now");
}

#[gpui_kit::test]
fn a_modified_file_that_is_cut_inside_its_piece_ends_in_the_row_that_says_so(cx: &mut TestAppContext) {
    // Every line of eighteen hundred written over: one piece of thirty-six hundred lines, of which fifteen hundred are drawn.
    let every: Vec<usize> = (1..=1800).collect();
    let project = project("rest_modified", 1800, &every);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    press(cx, &scene, "end");
    assert_eq!(drawn(cx, scene.handle, "peek-rest"), ["peek-rest"]);
    // The track of marks along the edge is for the rows that are drawn, with the one that says so.
    let said = told(cx, &scene);
    assert!(said.contains("peek markers:"), "{said}");
    click(cx, scene.handle, "peek-show-rest", "peek-show-rest");
    press(cx, &scene, "end");
    assert!(drawn(cx, scene.handle, "peek-rest").is_empty());
    assert!(!drawn(cx, scene.handle, "peek-line-0-3599").is_empty(), "the last line of the change is drawn now");
}

// ---- b5173: a line that is wider than the body --------------------------------------------------------------------------------------------

/// A project with `f.txt` of twelve short lines, of which the sixth is written over with a line of `words` words.
fn long_line(name: &str, words: usize) -> Folder {
    let folder = Folder::new(name);
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    let short: String = (1..=12).map(|number| format!("short {number}\n")).collect();
    fs::write(dir.join("f.txt"), &short).unwrap();
    git(dir, &["add", "f.txt"]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    let long: String = (0..words).map(|number| format!("word{number} ")).collect();
    fs::write(dir.join("f.txt"), short.replace("short 6\n", &format!("{long}\n"))).unwrap();
    folder
}

/// How many rows the body counted for the line `line` of the first piece.
fn counted(cx: &mut TestAppContext, scene: &Scene, line: usize) -> usize {
    cx.update(|cx| {
        let peek = scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at");
        let rows = peek.draw.wraps.borrow().counted().first().and_then(|piece| piece.get(line)).copied();
        usize::from(rows.expect("the line was counted"))
    })
}

#[gpui_kit::test]
fn a_line_wider_than_the_body_goes_on_in_rows_under_it_and_the_rows_that_are_drawn_are_the_rows_that_were_counted(cx: &mut TestAppContext) {
    let project = long_line("wrap_unified", 220);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    // Hunk 0: three lines of context, the line that went (3), the long one that came (4), and three lines of context.
    let first = at(cx, &scene, "peek-line-0-0");
    let long = at(cx, &scene, "peek-line-0-4");
    let after = at(cx, &scene, "peek-line-0-5");
    let rows = counted(cx, &scene, 4);
    assert!(rows >= 2, "a line of two hundred and twenty words does not fit one row of the body: {rows}");
    assert_eq!(counted(cx, &scene, 0), 1, "a short line is one row");
    assert!((long[3] - first[3] * rows as f32).abs() < 1.5, "the line is as high as the rows that were counted for it: {} for {rows} rows of {}", long[3], first[3]);
    assert!((after[1] - (long[1] + long[3])).abs() < 1.5, "the line after it stands right under its last row: {} and {}", after[1], long[1] + long[3]);
}

#[gpui_kit::test]
fn a_pair_of_lines_side_by_side_is_as_high_as_the_taller_of_the_two(cx: &mut TestAppContext) {
    let project = long_line("wrap_split", 220);
    let scene = scene(cx, project.path(), true);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    let context = at(cx, &scene, "peek-line-0-0");
    // The line that went (3) is on the left and the long one that came (4) is on the right of the same row: the left half is as tall as the row is.
    let left = at(cx, &scene, "peek-line-0-3");
    let rows = counted(cx, &scene, 4);
    assert!(rows >= 2, "the line is longer than a half of the body: {rows}");
    assert!((left[3] - context[3] * rows as f32).abs() < 1.5, "the half that has little is stretched to the half that has more: {} for {rows} rows of {}", left[3], context[3]);
}

#[test]
fn a_line_that_the_rows_were_counted_for_is_counted_again_when_the_width_changes() {
    let shown = diff::parse("@@ -1 +1 @@\n+a b c d e f g h i j k l m n o p q r s t u v w x y z\n");
    let mut memo = wrap::Memo::default();
    let wide = memo.tall(80, &shown).to_vec();
    assert_eq!(wide, vec![vec![1]], "a line that fits is one row");
    let narrow = memo.tall(12, &shown).to_vec();
    assert!(narrow[0][0] > 1, "the same line in a narrow body goes on in more rows: {narrow:?}");
    memo.forget();
    let other = diff::parse("@@ -1,2 +1,2 @@\n+a\n+b\n");
    assert_eq!(memo.tall(12, &other).to_vec(), vec![vec![1, 1]], "what was counted is not kept for another change");
    // A change that is put in the place of another with no word to `forget` is told by its shape.
    let third = diff::parse("@@ -1,3 +1,3 @@\n+a\n+b\n+c\n");
    assert_eq!(memo.tall(12, &third).to_vec(), vec![vec![1, 1, 1]]);
}

#[test]
fn the_track_of_marks_counts_a_line_that_goes_on_as_the_rows_that_it_takes_and_ends_a_cut_in_one_row_more() {
    let shown = diff::parse("@@ -1,2 +1,2 @@\n+a\n b\n-c\n");
    let tall = [vec![1, 3, 2]];
    for split in [false, true] {
        let rows = row_marks_tall(&shown.hunks, split, usize::MAX, &[], &tall);
        assert_eq!(rows.len(), 1 + 1 + 3 + 2, "split {split}: the head and the rows that the three lines take");
        assert!(rows[1].added && !rows[1].removed, "split {split}: the added line is the first row after the head");
        assert!(rows[2..5].iter().all(|row| !row.added && !row.removed), "split {split}: the three rows of the context line");
        assert!(rows[5..7].iter().all(|row| row.removed), "split {split}: the two rows of the line that went");
    }
    // Cut after two lines of three: the rows of those two, and the one that says so.
    assert_eq!(row_marks_tall(&shown.hunks, false, 2, &[], &tall).len(), 1 + 1 + 3 + 1);
    // Cut at the end of the change, with nothing left: no row more.
    assert_eq!(row_marks_tall(&shown.hunks, false, 3, &[], &tall).len(), 1 + 1 + 3 + 2);
    // No count for a line is one row.
    assert_eq!(row_marks_tall(&shown.hunks, false, usize::MAX, &[], &[]).len(), 1 + 3);
}

#[test]
fn the_cut_counts_lines_in_the_split_view_as_it_does_in_the_usual_one() {
    // Two lines written over and one that stayed: three pairs of five lines.
    let shown = diff::parse("@@ -1,3 +1,3 @@\n-a\n-b\n+A\n+B\n c\n");
    let pairs = split_pairs(&shown.hunks[0].lines);
    assert_eq!(pairs.len(), 3, "the two that went are side by side with the two that came, the context line is one pair");
    assert_eq!(pairs_within(&pairs, 5), (3, 5), "all five lines fit, in three pairs");
    assert_eq!(pairs_within(&pairs, 4), (2, 4));
    assert_eq!(pairs_within(&pairs, 3), (1, 2), "a pair that would go past the budget is not drawn");
    assert_eq!(pairs_within(&pairs, 0), (0, 0));
    // The track agrees with it: the head, the two pairs that fit and the row that says there is more.
    assert_eq!(row_marks_tall(&shown.hunks, true, 4, &[], &[]).len(), 1 + 2 + 1);
    // And with every line allowed there is no such row, though the pairs are fewer than the lines: nothing is left that is not drawn.
    assert_eq!(row_marks_tall(&shown.hunks, true, 5, &[], &[]).len(), 1 + 3);
}

// ---- b5175: picking lines and copying them ---------------------------------------------------------------------------------------------

/// A project with `f.txt` of forty lines of which the tenth to the twelfth are written over, and the change of it over the panes.
fn picked_scene(cx: &mut TestAppContext, name: &str) -> (Folder, Scene) {
    let project = project(name, 40, &[10, 11, 12]);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    (project, scene)
}

#[gpui_kit::test]
fn a_press_on_the_numbers_of_a_line_picks_it_and_shift_goes_on_to_another_and_command_c_copies_what_is_picked(cx: &mut TestAppContext) {
    // The piece: lines 7 to 9 of context (0 to 2), the three that went (3 to 5), the three that came (6 to 8) and three of context (9 to 11).
    let (_project, scene) = picked_scene(cx, "pick_copy");
    assert!(!told(cx, &scene).contains("peek picked"), "nothing is picked at first");
    let first = numbers_of(cx, &scene, 3);
    pointer(cx, &scene, Pointer::Down, first, false);
    pointer(cx, &scene, Pointer::Up, first, false);
    assert!(told(cx, &scene).contains("peek picked: 1"), "the line is picked: {}", told(cx, &scene));
    assert!(!told(cx, &scene).contains("writing a comment"), "the numbers pick, they do not open the place for a comment");
    let last = numbers_of(cx, &scene, 6);
    pointer(cx, &scene, Pointer::Down, last, true);
    pointer(cx, &scene, Pointer::Up, last, true);
    assert!(told(cx, &scene).contains("peek picked: 4"), "Shift goes on to the line pressed, with the lines between: {}", told(cx, &scene));
    press(cx, &scene, "cmd-c");
    assert_eq!(clipboard(cx).as_deref(), Some("line 10\nline 11\nline 12\nchanged 10"), "their text, a line to a line");
    // Escape lets the lines go and does not put the change away.
    press(cx, &scene, "escape");
    assert!(!told(cx, &scene).contains("peek picked"));
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.peek.is_some()), "the first Escape is for the pick");
    // With nothing picked Command-C is not ours: what was on the clipboard stays.
    press(cx, &scene, "cmd-c");
    assert_eq!(clipboard(cx).as_deref(), Some("line 10\nline 11\nline 12\nchanged 10"));
}

#[gpui_kit::test]
fn moving_over_the_lines_with_the_press_down_goes_on_with_the_pick_and_letting_go_ends_it(cx: &mut TestAppContext) {
    let (_project, scene) = picked_scene(cx, "pick_drag");
    let from = numbers_of(cx, &scene, 3);
    pointer(cx, &scene, Pointer::Down, from, false);
    let to = numbers_of(cx, &scene, 5);
    pointer(cx, &scene, Pointer::Drag, to, false);
    assert!(told(cx, &scene).contains("peek picked: 3"), "the pick goes on to the line under the pointer: {}", told(cx, &scene));
    pointer(cx, &scene, Pointer::Up, to, false);
    let beyond = numbers_of(cx, &scene, 8);
    pointer(cx, &scene, Pointer::Over, beyond, false);
    pointer(cx, &scene, Pointer::Drag, beyond, false);
    assert!(told(cx, &scene).contains("peek picked: 3"), "moving over lines after the press was let go does not go on with it: {}", told(cx, &scene));
}

#[gpui_kit::test]
fn the_button_of_the_bar_copies_the_lines_that_are_picked_as_the_key_does(cx: &mut TestAppContext) {
    let (_project, scene) = picked_scene(cx, "pick_button");
    let one = numbers_of(cx, &scene, 7);
    pointer(cx, &scene, Pointer::Down, one, false);
    pointer(cx, &scene, Pointer::Up, one, false);
    click(cx, scene.handle, "peek-selection-", "peek-selection-copy");
    assert_eq!(clipboard(cx).as_deref(), Some("changed 11"));
    click(cx, scene.handle, "peek-selection-", "peek-selection-clear");
    assert!(!told(cx, &scene).contains("peek picked"), "Clear lets the lines go");
}

#[gpui_kit::test]
fn a_press_on_the_text_of_a_line_still_opens_the_place_for_a_comment(cx: &mut TestAppContext) {
    let (_project, scene) = picked_scene(cx, "pick_comment");
    let [x, y, w, h] = at(cx, &scene, "peek-line-0-4");
    click_at(cx, scene.handle, x + w * 0.6, y + h / 2.0);
    assert!(told(cx, &scene).contains("writing a comment"), "the text is for a comment: {}", told(cx, &scene));
    assert!(!told(cx, &scene).contains("peek picked"));
}

#[gpui_kit::test]
fn the_lines_that_were_picked_are_let_go_when_the_change_is_a_different_one(cx: &mut TestAppContext) {
    let (project, scene) = picked_scene(cx, "pick_forget");
    let one = numbers_of(cx, &scene, 4);
    pointer(cx, &scene, Pointer::Down, one, false);
    pointer(cx, &scene, Pointer::Up, one, false);
    assert!(told(cx, &scene).contains("peek picked: 1"));
    // The file is written over again: the lines are other lines now, and what was picked is not theirs.
    fs::write(project.path().join("f.txt"), (1..=40).map(|n| if [20, 21].contains(&n) { format!("changed {n}\n") } else { format!("line {n}\n") }).collect::<String>()).unwrap();
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.card_refresh_peek(true, cx)));
    cx.run_until_parked();
    frame(cx, &scene);
    frame(cx, &scene);
    assert!(!told(cx, &scene).contains("peek picked"), "a change that is not the same has no lines picked: {}", told(cx, &scene));
}

// ---- b5171: a submodule ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_change_of_a_submodule_is_a_card_with_the_files_inside_it_and_exit_submodule_goes_back_to_it(cx: &mut TestAppContext) {
    // A project with a submodule, which has moved on by one commit and has a file written over that is not committed.
    let origin = Folder::new("sub_origin");
    git(origin.path(), &["init", "-q", "-b", "main"]);
    fs::write(origin.path().join("inner.txt"), "a\nb\nc\n").unwrap();
    git(origin.path(), &["add", "."]);
    git(origin.path(), &["commit", "-q", "-m", "Start"]);
    let folder = Folder::new("sub_parent");
    let dir = folder.path();
    git(dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("keep.txt"), "x\n").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "Start"]);
    let origin_path = origin.path().to_str().unwrap().to_string();
    git(dir, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", &origin_path, "sub"]);
    git(dir, &["commit", "-q", "-m", "With a submodule"]);
    let inside = dir.join("sub");
    fs::write(inside.join("inner.txt"), "a\nB\nc\n").unwrap();
    git(&inside, &["commit", "-q", "-a", "-m", "Second"]);
    fs::write(inside.join("inner.txt"), "a\nB\nC\n").unwrap();

    let scene = scene(cx, dir, false);
    open(cx, &scene, "sub", files::Mark::Modified, None);
    for _ in 0..16 {
        if !drawn(cx, scene.handle, "peek-submodule-file-").is_empty() {
            break;
        }
        frame(cx, &scene);
    }
    let said = told(cx, &scene);
    assert!(said.contains("peek submodule: ") && said.contains(", dirty"), "the change is a submodule's, and what is inside it is not committed: {said}");
    assert_eq!(drawn(cx, scene.handle, "peek-submodule"), ["peek-submodule", "peek-submodule-file-0"], "the card, and one file inside it");
    assert!(drawn(cx, scene.handle, "peek-line-").is_empty(), "no two lines of hashes are drawn as the lines of a file");
    assert!(drawn(cx, scene.handle, "peek-submodule-exit").is_empty(), "the change of the project has no way out of a submodule");

    // The file inside it, as its own change, with the way back.
    click(cx, scene.handle, "peek-submodule-file-", "peek-submodule-file-0");
    for _ in 0..16 {
        if !drawn(cx, scene.handle, "peek-line-0-").is_empty() {
            break;
        }
        frame(cx, &scene);
    }
    let said = told(cx, &scene);
    assert!(said.contains("peek inside a submodule: 1 deep") && said.contains("peek: inner.txt"), "the file is the submodule's, read in its folder: {said}");
    assert!(!drawn(cx, scene.handle, "peek-line-0-").is_empty(), "its lines are drawn");
    assert_eq!(drawn(cx, scene.handle, "peek-submodule-exit"), ["peek-submodule-exit"]);
    assert!(drawn(cx, scene.handle, "peek-send-").is_empty(), "what is inside a submodule is only looked at: nothing of it is handed to an agent as a file of the project");

    // What the window does with every frame (`card_follow`; a window test does not run it by itself) put away a change that was not in the folder of the project, and the first picture of
    // the scripted window showed the file inside a submodule going at once: a file inside a submodule is the project's.
    cx.update_window(scene.handle, |_, _, cx| scene.workspace.update(cx, |ws, cx| ws.card_follow(cx))).expect("the window is open");
    frame(cx, &scene);
    let said = told(cx, &scene);
    assert!(said.contains("peek inside a submodule: 1 deep"), "the check of every frame does not put away the file inside a submodule: {said}");

    click(cx, scene.handle, "peek-submodule-exit", "peek-submodule-exit");
    for _ in 0..16 {
        if !drawn(cx, scene.handle, "peek-submodule-file-").is_empty() {
            break;
        }
        frame(cx, &scene);
    }
    let said = told(cx, &scene);
    assert!(!said.contains("inside a submodule") && said.contains("peek: sub "), "back at the card of the submodule: {said}");
    assert!(drawn(cx, scene.handle, "peek-submodule-exit").is_empty());
}
