//! The text of a file that is being changed (`edit.rs`) after a carry that is taken back, and the answers that come late. A carry puts the person's changes onto the file as another program wrote
//! it, and the text then stands on that file; an undo brings the person's own text back, and that text was made from the file as it was read, so a save of it is checked against that file and the other
//! program's lines are not written over. The answers of looks, comparisons and saves that were asked for before the text stood on another file are not taken for what the disk is now. The last test is
//! the whole run of it in a window with two tabs over folders of the test's own: large writes while the file is first read and while the comparison is worked out, a file that is renamed over while
//! the tab is another, the person's lines carried onto it and taken back, with the list of the files where the person left it. Nothing here reaches a network, an agent, or a file of a person's.

use super::super::at_revision_tests::{Opened, settle, with};
use super::super::edit_outside_writer_tests::{BEGAN, FIRST, ask, begin, compared, dirty, field_text, folder_with, on_disk, opened_on, press, save_key, select, selection, stage_of, theirs_text};
use super::super::follow_tests::{Folder, frames, show, write};
use super::super::*;
use super::Edit;
use crate::files_list::{Anchor, id_of, pitch};
use crate::quick_edit::{Base, Carry, Gone, Look, Saved};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, window};
use gpui_kit::component::tree::TreeItem;
use gpui_kit::TestAppContext;
use std::fs;

fn undo_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" }
}

fn redo_key() -> &'static str {
    if cfg!(target_os = "macos") { "cmd-shift-z" } else { "ctrl-y" }
}

/// What the person typed on the file as it began: an `x` before the first line.
const DRAFT: &str = "xa\nb\nc\nd\ne\n";
/// The person's change put onto the file as the other program wrote it first.
const CARRIED: &str = "xa\nb\nc\nd\ne\nf\n";

/// The edit of the file in front, if there is one.
fn edit_in_front<T>(cx: &mut TestAppContext, opened: &Opened, read: impl FnOnce(&Edit) -> T) -> Option<T> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.edit.as_ref()).map(read))
}

/// What the text stands on: the file as it was read, followed, or carried onto.
fn base_of(cx: &mut TestAppContext, opened: &Opened) -> Option<Base> {
    edit_in_front(cx, opened, |edit| edit.base.clone()).flatten()
}

/// How many times what the text stands on has been settled: an answer that was asked before is not taken after it.
fn epoch_of(cx: &mut TestAppContext, opened: &Opened) -> u64 {
    edit_in_front(cx, opened, |edit| edit.epoch).expect("a text is being changed")
}

/// The person has typed before the first line, another program has written the file, and the save that was tried was refused: the bar is up, and the text is kept.
fn conflict(cx: &mut TestAppContext, name: &str) -> (Folder, PathBuf, Opened) {
    let (folder, path) = folder_with(name, BEGAN);
    let opened = opened_on(cx, &folder, &path);
    begin(cx, &opened);
    press(cx, &opened, "x");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    write(&path, FIRST, 5);
    press(cx, &opened, save_key());
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(FIRST));
    (folder, path, opened)
}

/// `Compare`, and `Carry` for the changes that can be carried: the person's text is on the file as it is now.
fn carry(cx: &mut TestAppContext, opened: &Opened) {
    compared(cx, opened);
    click(cx, opened.1, "preview-edit-", "preview-edit-carry");
    settle(cx, opened.1);
    assert_eq!(stage_of(cx, opened), "editing", "the carry puts the text on the file as it is");
}

#[gpui_kit::test]
fn an_undo_that_takes_a_carry_back_brings_the_file_that_the_text_was_made_from_back_with_it(cx: &mut TestAppContext) {
    let (_folder, path, opened) = conflict(cx, "carry-back-undo");
    let began = base_of(cx, &opened).expect("the text stands on a file");
    assert_eq!(began.text, BEGAN);
    carry(cx, &opened);
    assert_eq!(field_text(cx, &opened).as_deref(), Some(CARRIED), "the person's change is on the file that the other program wrote");
    assert_eq!(base_of(cx, &opened).map(|base| base.text).as_deref(), Some(FIRST), "and the text stands on that file now");

    press(cx, &opened, undo_key());
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT), "the undo brings the person's own text back");
    assert_eq!(base_of(cx, &opened), Some(began), "and the file that it was made from");
    assert_eq!(stage_of(cx, &opened), "changed", "the other program's write is a conflict again");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(FIRST));
    assert!(dirty(cx, &opened));

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), FIRST, "a save writes nothing over the other program's line");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT), "and the text is where it was");
}

#[gpui_kit::test]
fn a_save_that_comes_with_the_undo_before_the_window_has_looked_is_checked_against_the_file_that_the_text_was_made_from(cx: &mut TestAppContext) {
    let (_folder, path, opened) = conflict(cx, "carry-back-race");
    carry(cx, &opened);
    // Both keys come before anything that was set going out of the way of the window has run: the disk has not been looked at again when the save is asked for.
    press(cx, &opened, &format!("{} {}", undo_key(), save_key()));
    assert_eq!(on_disk(&path), FIRST, "the save was checked against the file that the text was made from, and found the disk another");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(FIRST));
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
}

#[gpui_kit::test]
fn a_redo_of_the_carry_stands_on_the_file_that_the_carry_took_and_after_a_save_the_undo_is_plain(cx: &mut TestAppContext) {
    let (_folder, path, opened) = conflict(cx, "carry-back-redo");
    carry(cx, &opened);
    press(cx, &opened, undo_key());
    assert_eq!(stage_of(cx, &opened), "changed");

    press(cx, &opened, redo_key());
    assert_eq!(field_text(cx, &opened).as_deref(), Some(CARRIED), "the redo brings the carried text back");
    assert_eq!(base_of(cx, &opened).map(|base| base.text).as_deref(), Some(FIRST), "on the file that it was carried onto");
    assert_eq!(stage_of(cx, &opened), "editing", "the disk is that file, so there is nothing to choose");

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), CARRIED);
    // The disk holds the person's own write now: an undo after it is theirs to save, and no other program is asked about.
    press(cx, &opened, undo_key());
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert_eq!(base_of(cx, &opened).map(|base| base.text).as_deref(), Some(CARRIED), "the text stands on what the save wrote");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(dirty(cx, &opened));
}

#[gpui_kit::test]
fn an_answer_that_was_asked_before_the_text_stood_on_another_file_is_not_taken_for_what_the_disk_is(cx: &mut TestAppContext) {
    let (_folder, path, opened) = conflict(cx, "carry-back-late");
    let began = base_of(cx, &opened).expect("the text stands on a file");
    carry(cx, &opened);
    let carried_on = base_of(cx, &opened).expect("the carried text stands on a file");
    let asked_at = epoch_of(cx, &opened);

    // A look at the disk is out for the file that the carry took, and the undo comes before it has answered: it would say that the disk is the same bytes, and the revision that it brings would
    // be taken for the one of the file that the text stands on now.
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    press(cx, &opened, undo_key());
    assert_eq!(base_of(cx, &opened), Some(began.clone()), "the file that the text was made from is what it was");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert!(epoch_of(cx, &opened) > asked_at, "what the text stands on was settled again");

    // The answers of what was asked before come after it, as the ones that were asked for the file as the carry took it.
    let (revision, carried) = (carried_on.revision, carried_on.clone());
    with(cx, &opened, |ws, window, cx| {
        ws.edit_looked(&path, asked_at, Look::Same(revision), window, cx);
        ws.edit_looked(&path, asked_at, Look::Gone(Gone::Missing), window, cx);
        ws.edit_compared(&path, asked_at, Carry::new(BEGAN, DRAFT, FIRST), cx);
        ws.edit_saved(&path, CARRIED, Saved::Written(carried), asked_at, cx);
    });
    assert_eq!(base_of(cx, &opened), Some(began), "none of them is taken");
    assert_eq!(stage_of(cx, &opened), "changed", "the bar is still about the file as it is");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(FIRST));
    assert_eq!(field_text(cx, &opened).as_deref(), Some(DRAFT));
    assert!(dirty(cx, &opened));

    press(cx, &opened, save_key());
    assert_eq!(on_disk(&path), FIRST, "so a save writes nothing over what the other program wrote");
}

// ---- The run of it through two tabs ---------------------------------------------------------------------------------------------------------

/// A project of the test's own: six folders of forty files that are open in the list, and the file that is changed after them.
struct Project {
    folder: Folder,
    file: PathBuf,
    open: Vec<PathBuf>,
}

fn project(tag: &str) -> Project {
    let folder = Folder::new(tag);
    let mut open = Vec::new();
    for ix in 0..6 {
        let dir = folder.file(&format!("d{ix:02}"));
        fs::create_dir_all(&dir).unwrap();
        for file in 0..40 {
            fs::write(dir.join(format!("n{file:03}.rs")), "// code\n").unwrap();
        }
        open.push(dir);
    }
    let file = folder.file("z.txt");
    write(&file, BEGAN, 1);
    Project { folder, file, open }
}

/// A window with two tabs of one pane each: the first in the project, the second in another folder, so that the tab that is in front changes the files that the panel shows.
fn window_over(cx: &mut TestAppContext, project: &Project, elsewhere: &Path) -> Opened {
    let (root, open, elsewhere) = (project.folder.0.clone(), project.open.clone(), elsewhere.to_path_buf());
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[71], "one", window, cx);
        tab_of(&mut ws, &[72], "two", window, cx);
        ws.active = 0;
        for (id, folder) in [(71, root.clone()), (72, elsewhere)] {
            if let Some(pane) = ws.panes.get(&id) {
                pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
            }
        }
        ws.files.following = Some(root.clone());
        // The tree is made as the panel makes one, with the window's own choice of listing what the ignore files leave out: the panel gives a tree that it put away back to the tab only when the choice is the same
        // (`TreeMemory::take_tree`), and a tree that was made with the other is made again from nothing, with its folders shut and a list with no place in it.
        let mut tree = crate::files::Tree::new_with(root, ws.config.show_ignored_files);
        for dir in &open {
            tree.toggle(dir);
        }
        ws.files.tree = Some(tree);
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// The tab at `ix` comes to the front, and frames are drawn until the panel shows the files of the folder that its pane is in (the disk is asked for that folder's project out of the way of the
/// window, and a folder that does not answer in a blink is asked again by the next frame).
fn tab(cx: &mut TestAppContext, opened: &Opened, ix: usize, folder: &Path) {
    with(cx, opened, |ws, _, _| ws.active = ix);
    for _ in 0..20 {
        frames(cx, opened);
        if opened.2.read_with(cx, |ws, _| ws.files.following.as_deref() == Some(folder)) {
            return;
        }
    }
    panic!("the panel did not come to the files of {}", folder.display());
}

/// The other program wakes the window as a watcher does for what changed on the disk.
fn wake(cx: &mut TestAppContext, opened: &Opened) {
    opened.2.update(cx, |ws, cx| ws.refresh_local_in_background(cx));
    cx.run_until_parked();
    frames(cx, opened);
}

/// The five lines that every test begins with, and `more` lines after them that say `tag`.
fn long(more: usize, tag: &str) -> String {
    let mut text = String::from(BEGAN);
    for ix in 0..more {
        text.push_str(&format!("{tag} {ix}\n"));
    }
    text
}

/// The list of the files as the person left it: the place in it, how many rows the tree has, and the row at its top with where that row stood among the rows.
struct Left {
    place: Option<Anchor>,
    rows: usize,
    top: gpui_kit::SharedString,
    at: usize,
}

/// The list is scrolled to the middle of the folders, a third of a row into the row at its top, and that is how it is left.
fn left(cx: &mut TestAppContext, opened: &Opened, top: PathBuf) -> Left {
    let list = opened.2.read_with(cx, |ws, _| ws.files.list.clone().expect("the panel made its list"));
    let top = id_of(&top);
    let at = list.read_with(cx, |list, _| list.index_of(&top)).expect("the row is in the list");
    list.update(cx, |list, _| {
        list.scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-(at as f32 * pitch() + pitch() / 3.0))));
    });
    let (place, rows) = opened.2.read_with(cx, |ws, cx| (Anchor::of(ws.files.list.as_ref().expect("the list").read(cx)), ws.files.tree.as_ref().expect("the tree").rows().len()));
    assert!(place.is_some(), "the list is scrolled");
    Left { place, rows, top, at }
}

/// The list is where the person left it: the same row is at the top and as far into it, the tree has the rows that came in (`gained`), and the row at the top has gone down the list by the rows that
/// came in above it (`above`).
fn holds(cx: &mut TestAppContext, opened: &Opened, began: &Left, gained: usize, above: usize, why: &str) {
    let (place, rows) = opened.2.read_with(cx, |ws, cx| (Anchor::of(ws.files.list.as_ref().expect("the list").read(cx)), ws.files.tree.as_ref().expect("the tree").rows().len()));
    let (was, is) = (
        began.place.as_ref().expect("the list was scrolled"),
        place.as_ref().unwrap_or_else(|| panic!("the list is still scrolled ({why}): the tree has {rows} rows, it had {}", began.rows)),
    );
    assert_eq!(is.row(), was.row(), "the row at the top of the list is the same row ({why})");
    assert!((is.inside() - was.inside()).abs() < 0.01, "and as far into it as it was ({why}): {} then, {} now", was.inside(), is.inside());
    assert_eq!(rows, began.rows + gained, "the tree has the rows that came in and none that did not ({why})");
    let list = opened.2.read_with(cx, |ws, _| ws.files.list.clone().expect("the list"));
    let down = list.read_with(cx, |list, _| list.index_of(&began.top)).expect("the row at the top is still listed");
    assert_eq!(down, began.at + above, "the row at the top has gone down by the rows that came in above it, and no further ({why})");
}

#[gpui_kit::test]
fn a_draft_through_large_writes_a_rename_over_and_another_tab_is_carried_onto_the_file_and_taken_back_with_the_list_where_it_was(cx: &mut TestAppContext) {
    let project = project("carry-back-tabs");
    let elsewhere = Folder::new("carry-back-tabs-elsewhere");
    write(&elsewhere.file("b.txt"), "bee\n", 1);
    let (file, first, second, third, renamed) = (project.file.clone(), long(1500, "first"), long(1800, "second"), long(2100, "third"), long(12, "renamed"));
    let opened = window_over(cx, &project, &elsewhere.0);
    show(cx, &opened, &file);
    frames(cx, &opened);
    settle(cx, opened.1);

    // The row of the file is picked, and the list is scrolled in the folders above it.
    let list = opened.2.read_with(cx, |ws, _| ws.files.list.clone().expect("the panel made its list"));
    list.update(cx, |list, cx| list.set_selected_item(Some(&TreeItem::new(id_of(&file), "")), cx));
    let began = left(cx, &opened, project.open[3].join("n010.rs"));

    // A large write comes while the file is first read, after the read has seen it: the text that was not changed follows the disk.
    let (writer, burst) = (file.clone(), first.clone());
    crate::quick_edit::AFTER_SEEN.with(|slot| *slot.borrow_mut() = Some(Box::new(move || write(&writer, &burst, 5))));
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_here(window, cx));
    assert_eq!(stage_of(cx, &opened), "reading");
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    cx.run_until_parked();
    assert_eq!(stage_of(cx, &opened), "editing");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(first.as_str()), "the text is the file as the burst made it");
    assert!(!dirty(cx, &opened));

    // The person types and selects, and the other program writes a large text again.
    press(cx, &opened, "x");
    select(cx, &opened, 2..4);
    let draft = format!("x{first}");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(draft.as_str()));
    let draft_made_from = base_of(cx, &opened).expect("the draft stands on a file");
    assert_eq!(draft_made_from.text, first);
    write(&file, &second, 6);
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    cx.run_until_parked();
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(second.as_str()));

    // It writes once more while the comparison is being worked out: the bar is about the newest text, and the comparison that is left is not the one of the older.
    ask(cx, &opened, |ws, window, cx| ws.preview_edit_compare(window, cx));
    assert_eq!(stage_of(cx, &opened), "comparing");
    write(&file, &third, 7);
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    cx.run_until_parked();
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(third.as_str()), "the person is not left with a comparison with a file that is not there any more");
    assert_ne!(stage_of(cx, &opened), "compared");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(draft.as_str()));
    assert_eq!(selection(cx, &opened), Some(2..4));

    // The tab changes. While it is the other tab, another file is made to take the place of the one that is being changed (a rename over it), and files come in above the row at the top of the
    // list, in the folder that is not shown.
    tab(cx, &opened, 1, &elsewhere.0);
    let aside = project.folder.file("aside.tmp");
    write(&aside, &renamed, 9);
    fs::rename(&aside, &file).unwrap();
    for ix in 0..6 {
        fs::write(project.open[0].join(format!("new{ix}.rs")), "// made\n").unwrap();
    }
    ask(cx, &opened, |ws, _, cx| ws.preview_edit_look(cx));
    cx.run_until_parked();
    frames(cx, &opened);
    assert_eq!(on_disk(&file), renamed);
    assert_eq!(stage_of(cx, &opened), "changed", "the file that took the place of the text's is not what it was made from");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(renamed.as_str()), "the bar is about the file that is there now");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(draft.as_str()), "the person's text is where it was while the tab is another");
    assert_eq!(selection(cx, &opened), Some(2..4));

    // The tab comes back: the list is where it was left, with the rows that came in above the row at the top, and the text is where it was.
    tab(cx, &opened, 0, &project.folder.0);
    let folders_open = opened.2.read_with(cx, |ws, _| ws.files.tree.as_ref().is_some_and(|tree| project.open.iter().all(|dir| tree.is_open(dir))));
    assert!(folders_open, "the tree that was put away comes back as it was left, with the folders that were open in it");
    wake(cx, &opened);
    holds(cx, &opened, &began, 6, 6, "after the other tab");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(draft.as_str()));
    assert_eq!(selection(cx, &opened), Some(2..4));
    assert_eq!(base_of(cx, &opened), Some(draft_made_from.clone()), "the draft still stands on the file that it was made from");

    // The person's line is carried onto the file that took the place, and taken back: the draft is the one that was, on the file that it was made from, and a save of it writes nothing.
    carry(cx, &opened);
    let carried = format!("x{renamed}");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(carried.as_str()), "the person's line is on the file that is there");
    let carried_on = base_of(cx, &opened).expect("the carried text stands on a file");
    assert_eq!(carried_on.text, renamed);
    let asked_at = epoch_of(cx, &opened);
    press(cx, &opened, undo_key());
    assert_eq!(field_text(cx, &opened).as_deref(), Some(draft.as_str()), "the undo brings the original draft back");
    assert_eq!(base_of(cx, &opened), Some(draft_made_from.clone()), "with the file that it was made from");
    assert_eq!(stage_of(cx, &opened), "changed");
    assert_eq!(theirs_text(cx, &opened).as_deref(), Some(renamed.as_str()));

    // What was asked of the disk for the carried text comes late.
    let revision = carried_on.revision;
    with(cx, &opened, |ws, window, cx| ws.edit_looked(&file, asked_at, Look::Same(revision), window, cx));
    assert_eq!(base_of(cx, &opened), Some(draft_made_from), "an answer from before the undo is not taken");
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&file), renamed, "nothing is written over the file that took the place");
    assert_eq!(field_text(cx, &opened).as_deref(), Some(draft.as_str()));

    // The person carries again and saves: the file has the person's line and the other program's.
    carry(cx, &opened);
    assert_eq!(field_text(cx, &opened).as_deref(), Some(carried.as_str()));
    press(cx, &opened, save_key());
    assert_eq!(on_disk(&file), carried, "the save is written on what the disk holds");
    assert_eq!(stage_of(cx, &opened), "editing");
    assert!(!dirty(cx, &opened));
    frames(cx, &opened);
    holds(cx, &opened, &began, 6, 6, "after the save");
}
