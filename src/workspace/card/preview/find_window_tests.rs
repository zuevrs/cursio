//! The find of a file that is read in the panel (`find.rs`, b3562), in a window of GPUI's test platform: that ⌘F opens the row under the head, that what is
//! typed is looked for in the lines and counted, that Enter and ⌘G go from place to place and bring each into view, that the keys of the file are the field's
//! while it has the keyboard, that Esc shuts the row, that a switch changes what is found, that a file that is read again is looked in again, and that a file
//! that is not text leaves the command to the pane. The keys are pressed through the window's own dispatch, with the real bindings. The files are made by the
//! test in a folder of its own and the pane is a Terminal that nothing runs in.

use super::table_tests::{Folder, Opened, ask, boxes, said};
use super::*;
use crate::palette::Command;
use crate::workspace::card::scene_tests::press;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, window};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// A window with one tab of one pane, which is in `root`, and a stand-in tree of `root`, with the real keys bound and the keyboard where a person's is. A file that is read opens the panel, and
/// the tree of a panel that is open follows the folder of the pane in front, so the pane is in the folder of the test.
fn open_with_keys(cx: &mut TestAppContext, root: &Path) -> Opened {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
        }
        ws.files.tree = Some(crate::files::Tree::far(root));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        // The file is read at the right of the tree in half the room, and its find bar wants about 300 points for its buttons and the field: 1400 points leave it 472.
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(800.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// The file at `path` asked for and drawn, with the keyboard in it.
fn read(cx: &mut TestAppContext, folder: &Folder, name: &str, text: &str) -> Opened {
    let path = folder.write(name, text);
    let opened = open_with_keys(cx, &folder.0);
    ask(cx, &opened, path);
    opened
}

/// A file of `lines` lines in which the word `needle` stands on every `every`th line, from the first.
fn with_needles(lines: usize, every: usize) -> String {
    (0..lines).map(|n| if n % every == 0 { format!("line {n} has the needle in it\n") } else { format!("line {n} is plain\n") }).collect()
}

/// Types into the field of the find, as the input method would.
fn type_in(cx: &mut TestAppContext, opened: &Opened, text: &str) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| {
        let field = view
            .read(cx)
            .files
            .card
            .preview
            .as_ref()
            .and_then(|preview| preview.finding.as_ref())
            .map(|finding| finding.field.clone())
            .expect("the find is open");
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// What the find says now: its words, how many places there are, and which is looked at. None while the row is shut.
fn finding(cx: &mut TestAppContext, opened: &Opened) -> Option<(String, usize, Option<usize>)> {
    opened.2.read_with(cx, |ws, _| {
        let finding = ws.files.card.preview.as_ref()?.finding.as_ref()?;
        Some((finding.words.clone(), finding.found.hits.len(), finding.at))
    })
}

/// The line at the top of the view.
fn top(cx: &mut TestAppContext, opened: &Opened) -> usize {
    opened.2.read_with(cx, |ws, _| {
        let preview = ws.files.card.preview.as_ref().expect("a file is open");
        let count = match preview.file() {
            Shown::Text { rows, .. } => rows.len(),
            _ => 0,
        };
        find::top_row(&preview.scroll, count)
    })
}

fn field_has_the_keyboard(cx: &mut TestAppContext, opened: &Opened) -> bool {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.read(cx).preview_find_in_field(window, cx)).unwrap()
}

#[gpui_kit::test]
fn command_f_opens_the_row_under_the_head_with_the_keyboard_in_its_field_and_what_is_typed_is_looked_for_and_counted(cx: &mut TestAppContext) {
    let folder = Folder::new("find-open");
    let opened = read(cx, &folder, "notes.txt", "one needle\ntwo\nthree needle needle\nfour\n");
    assert!(boxes(cx, &opened, "preview-find").is_empty(), "there is no row until it is asked for");
    press(cx, opened.1, "cmd-f");
    let found = boxes(cx, &opened, "preview-find");
    for name in ["preview-find", "preview-find-prev", "preview-find-next", "preview-find-close"] {
        assert!(found.contains_key(name), "{name} is drawn in the row: {:?}", found.keys().collect::<Vec<_>>());
    }
    assert!(field_has_the_keyboard(cx, &opened), "the keyboard is in the field of the row");
    assert_eq!(finding(cx, &opened), Some((String::new(), 0, None)), "nothing is asked yet");
    type_in(cx, &opened, "needle");
    assert_eq!(finding(cx, &opened), Some(("needle".to_string(), 3, Some(0))), "three places on two lines, the first looked at");
    let told = said(cx, &opened);
    assert!(told.contains("preview lines find: \"needle\" 1 of 3\n"), "{told}");
    type_in(cx, &opened, "s");
    assert_eq!(finding(cx, &opened), Some(("needles".to_string(), 0, None)));
    let told = said(cx, &opened);
    assert!(told.contains("preview lines find: \"needles\" No matches\n"), "{told}");
}

#[gpui_kit::test]
fn enter_and_the_keys_of_find_next_and_previous_go_from_place_to_place_round_the_ends_and_bring_each_into_view(cx: &mut TestAppContext) {
    let folder = Folder::new("find-step");
    // The word is on the lines 1, 101, 201 and 301 (counting from 1) of four hundred.
    let opened = read(cx, &folder, "long.txt", &with_needles(400, 100));
    press(cx, opened.1, "cmd-f");
    type_in(cx, &opened, "needle");
    assert_eq!(finding(cx, &opened), Some(("needle".to_string(), 4, Some(0))));
    assert_eq!(top(cx, &opened), 0, "the first place is in view already, so the view stays");
    let at = |cx: &mut TestAppContext| finding(cx, &opened).and_then(|found| found.2);
    press(cx, opened.1, "enter");
    assert_eq!(at(cx), Some(1));
    let seen = top(cx, &opened);
    assert!(seen > 50 && seen <= 100, "the second place, on line 101, was brought into view: the top is line {seen}");
    press(cx, opened.1, "cmd-g");
    assert_eq!(at(cx), Some(2));
    assert!(top(cx, &opened) > seen, "the third place is further down");
    press(cx, opened.1, "cmd-shift-g");
    assert_eq!(at(cx), Some(1), "the key of find previous goes back");
    press(cx, opened.1, "shift-enter");
    press(cx, opened.1, "shift-enter");
    assert_eq!(at(cx), Some(3), "before the first it is the last");
    press(cx, opened.1, "enter");
    assert_eq!(at(cx), Some(0), "after the last it is the first");
    assert!(top(cx, &opened) < 20, "and the file went back to it: the top is line {}", top(cx, &opened));
    // The keys of the window while the row is open reach the same find: the command goes to the file, and the field keeps the keyboard.
    press(cx, opened.1, "cmd-g");
    assert_eq!(at(cx), Some(1));
    assert!(field_has_the_keyboard(cx, &opened));
}

#[gpui_kit::test]
fn shift_command_g_steps_the_open_row_back_and_lists_no_folders_of_the_shell_behind_the_file(cx: &mut TestAppContext) {
    let folder = Folder::new("find-folders");
    // The word is on every fifth of forty lines: eight places. The pane behind the file is a shell at its prompt, where the key lists the folders to go to when no find is open.
    let opened = read(cx, &folder, "notes.txt", &with_needles(40, 5));
    press(cx, opened.1, "cmd-f");
    type_in(cx, &opened, "needle");
    assert_eq!(finding(cx, &opened), Some(("needle".to_string(), 8, Some(0))));
    press(cx, opened.1, "cmd-shift-g");
    assert!(opened.2.read_with(cx, |ws, _| ws.palette.is_none()), "the key is the find's while its row is open, and no list of folders opens");
    assert_eq!(finding(cx, &opened).map(|found| found.2), Some(Some(7)), "and the look went back from the first place to the last");
}

#[gpui_kit::test]
fn the_keys_of_the_file_are_the_fields_while_it_has_the_keyboard_and_escape_shuts_the_row_and_then_the_file(cx: &mut TestAppContext) {
    let folder = Folder::new("find-esc");
    let opened = read(cx, &folder, "long.txt", &with_needles(400, 100));
    press(cx, opened.1, "cmd-f");
    type_in(cx, &opened, "needle");
    // A page key in the field is not a page of the file.
    press(cx, opened.1, "pagedown");
    assert_eq!(top(cx, &opened), 0, "the field has the keyboard, so the file stays where it is");
    press(cx, opened.1, "escape");
    assert_eq!(finding(cx, &opened), None, "Esc shuts the row");
    assert!(boxes(cx, &opened, "preview-find").is_empty());
    assert!(!field_has_the_keyboard(cx, &opened));
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "the file is still there");
    // The keyboard is back in the lines: the page key scrolls them now.
    press(cx, opened.1, "pagedown");
    assert!(top(cx, &opened) > 0, "the lines have the keyboard again");
    // The next Esc puts the file away, as it did.
    press(cx, opened.1, "escape");
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()));
}

#[gpui_kit::test]
fn escape_on_the_lines_shuts_the_row_that_is_open_before_it_puts_the_file_away(cx: &mut TestAppContext) {
    let folder = Folder::new("find-esc-lines");
    let opened = read(cx, &folder, "notes.txt", "one needle\ntwo\n");
    press(cx, opened.1, "cmd-f");
    type_in(cx, &opened, "needle");
    // The keyboard goes back to the lines by a press on them (here: by the way the field gives it up).
    let (_, handle, view) = &opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| window.focus(&ws.peek_focus.clone(), cx))).unwrap();
    press(cx, opened.1, "escape");
    assert_eq!(finding(cx, &opened), None, "the row is shut first");
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "and the file stays");
}

#[gpui_kit::test]
fn a_switch_changes_what_is_found_and_the_words_that_are_no_pattern_are_said_to_be_so(cx: &mut TestAppContext) {
    let folder = Folder::new("find-switch");
    let opened = read(cx, &folder, "notes.txt", "Needle needle needles\n");
    press(cx, opened.1, "cmd-f");
    type_in(cx, &opened, "needle");
    assert_eq!(finding(cx, &opened).map(|found| found.1), Some(3));
    // Capitals count: the first word is not a place any more.
    click(cx, opened.1, "file-find", "file-find-case");
    assert_eq!(finding(cx, &opened).map(|found| found.1), Some(2));
    assert!(said(cx, &opened).contains("preview lines find: \"needle\" 1 of 2 (case)\n"), "{}", said(cx, &opened));
    // A whole word: `needles` is not it.
    click(cx, opened.1, "file-find", "file-find-word");
    assert_eq!(finding(cx, &opened).map(|found| found.1), Some(1));
    // A pattern: `needles?` says two of the three words; `(` is none.
    click(cx, opened.1, "file-find", "file-find-case");
    click(cx, opened.1, "file-find", "file-find-word");
    click(cx, opened.1, "file-find", "file-find-regex");
    type_in(cx, &opened, "s?");
    assert_eq!(finding(cx, &opened).map(|found| found.1), Some(3), "`needles?` is the three words, whole or without the s");
    let (_, handle, view) = &opened;
    cx.update_window(*handle, |_, window, cx| {
        let field = view.read(cx).files.card.preview.as_ref().and_then(|preview| preview.finding.as_ref()).map(|finding| finding.field.clone()).unwrap();
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text("(", window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(said(cx, &opened).contains("preview lines find: \"(\" Invalid pattern (pattern)\n"), "{}", said(cx, &opened));
}

#[gpui_kit::test]
fn a_file_that_is_read_again_is_looked_in_again_and_the_look_stays_where_it_stood(cx: &mut TestAppContext) {
    let folder = Folder::new("find-again");
    let opened = read(cx, &folder, "notes.txt", "needle\nplain\nneedle\nneedle\n");
    press(cx, opened.1, "cmd-f");
    type_in(cx, &opened, "needle");
    press(cx, opened.1, "enter");
    press(cx, opened.1, "enter");
    assert_eq!(finding(cx, &opened), Some(("needle".to_string(), 3, Some(2))));
    // The file is written to: a line is put in at the top. The look stays at the line it stood at (the last of four, then), which is the third of the four places now.
    let (_, handle, view) = &opened;
    cx.update_window(*handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            let preview = ws.files.card.preview.as_mut().expect("a file is open");
            let rows: Vec<Row> = ["a needle", "needle", "plain", "needle", "needle"].iter().map(|line| Row { text: (*line).into(), parts: Vec::new() }).collect();
            put_read(preview, Ok((40, Shown::Text { rows: Arc::new(rows), count: 5, cut: false, lang: None, page: None })), None, cx);
            cx.notify();
        })
    })
    .unwrap();
    assert_eq!(finding(cx, &opened), Some(("needle".to_string(), 4, Some(2))), "the look is at the same line: the third of the four places");
}

/// The command ⌘F as the window gives it: whether the find of the file took it.
fn took(cx: &mut TestAppContext, opened: &Opened) -> bool {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.preview_command(&Command::Find, window, cx))).unwrap()
}

#[gpui_kit::test]
fn a_table_and_a_page_are_not_looked_in_by_the_find_of_the_lines_and_the_text_of_a_markdown_file_is(cx: &mut TestAppContext) {
    let folder = Folder::new("find-not-text");
    let table = folder.write("fruit.csv", "name,count\napple,3\n");
    let guide = folder.write("guide.md", "# Guide\n\nwords with a needle\n");
    let opened = open_with_keys(cx, &folder.0);
    ask(cx, &opened, table);
    assert!(!took(cx, &opened), "a table has no lines to look in: the find of the lines leaves the command to what is behind it");
    assert_eq!(finding(cx, &opened), None);
    // A Markdown file opens as the text it is written in, which has them; set as a page it is the page's find that takes the command, not this one.
    ask(cx, &opened, guide);
    let (_, handle, view) = &opened;
    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.preview_flip(cx))).unwrap();
    cx.run_until_parked();
    assert!(!took(cx, &opened), "a page is drawn by its own view and has the find of its own (`page_find.rs`): the find of the lines leaves the command to it");
    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.preview_flip(cx))).unwrap();
    cx.run_until_parked();
    assert!(took(cx, &opened), "the text of the file is looked in");
    assert!(finding(cx, &opened).is_some());
}
