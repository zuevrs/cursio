//! What the bar of the Quick Entry does with a paste (`chat_ui::bar_paste`, whose cases are `chat_ui/tests/bar_paste.rs`): a picture that cannot go with the message is said in the bar's one line and nothing else
//! happens. The words and the files that were on the bar are as they were, the picture is neither a chip nor a file on the disk, the field does not paste after the bar (a second paste would be a double), and
//! nothing is sent. The ordinary pastes (words, a small picture, files that were copied) are as they were. The clipboard of the test is the process's own: no picture of a person is read.

use super::*;
use crate::testkit::chords;
use crate::testkit::scratch::{Made, fresh};
use crate::testkit::steps::press_keys;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, ClipboardEntry, ClipboardItem, ExternalPaths, TestAppContext};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// A bar in a window that has the keyboard, with the words `draft` in its field and `file` on it, and everything that it tells the shell, in order.
fn open(cx: &mut TestAppContext, file: &Path) -> (AnyWindowHandle, Entity<QuickEntryView>, Rc<RefCell<Vec<QuickEvent>>>) {
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    // The field takes the keyboard once the window has been made.
    cx.run_until_parked();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &QuickEvent, _| log.borrow_mut().push(event.clone())).detach();
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_text("draft", window, cx);
            view.add_files(&[file.to_path_buf()], window, cx);
        });
    })
    .expect("the window is open");
    (handle, view, heard)
}

/// What the bar holds and says now: its words, the names of the files on it, and its line.
fn state(cx: &mut TestAppContext, view: &Entity<QuickEntryView>) -> (String, Vec<String>, Option<String>) {
    cx.update(|cx| {
        let bar = view.read(cx);
        (bar.text(cx), bar.chips.iter().map(Chip::name).collect(), bar.note.clone())
    })
}

/// `entries` are put on the clipboard and the system's paste is pressed.
fn paste(cx: &mut TestAppContext, handle: AnyWindowHandle, entries: Vec<ClipboardEntry>) {
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem { entries }));
    press_keys(cx, handle, &chords::secondary("v"));
}

fn file_in(dir: &Path, name: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, b"x").unwrap();
    path
}

#[gpui_kit::test]
fn a_picture_over_the_most_is_said_in_the_bars_line_and_the_words_and_the_file_are_as_they_were(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let dir = fresh("quick-paste-heavy");
    let (handle, view, heard) = open(cx, &file_in(&dir, "notes.txt"));
    let before = state(cx, &view);
    assert_eq!(before, ("draft".to_string(), vec!["notes.txt".to_string()], None), "the bar starts with its words and its file, and says nothing");
    // A size that no other picture of a test has, so that a file of it in the folder of pasted pictures is this paste's. Zeroes that nothing touches: the bytes are not a picture, and are not read.
    let size = crate::chat::MOST_FILE + 7;
    paste(cx, handle, vec![ClipboardEntry::Image(gpui_kit::Image { format: gpui_kit::ImageFormat::Png, bytes: vec![0; size as usize], id: 0 })]);
    let after = state(cx, &view);
    assert!(after.2.is_some(), "the paste says why nothing came of it");
    assert_eq!((after.0, after.1), (before.0, before.1), "the words and the file are as they were: nothing cleared, nothing pasted a second time, and the picture is no chip");
    assert!(heard.borrow().is_empty(), "nothing was sent, closed or asked for: {:?}", heard.borrow());
    let written = std::fs::read_dir(crate::kept_pictures::pasted_dir()).into_iter().flatten().flatten().any(|entry| entry.metadata().is_ok_and(|meta| meta.len() == size));
    assert!(!written, "nothing was written to the disk for a picture that was going to be refused");
}

#[gpui_kit::test]
fn the_pastes_that_are_not_refused_are_as_they_were_words_once_a_small_picture_a_chip_and_files_that_were_copied_over_their_names(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut made = Made::default();
    let dir = fresh("quick-paste-ordinary");
    let (handle, view, heard) = open(cx, &file_in(&dir, "notes.txt"));
    // Words are the field's: pasted once, and no chip is made of them.
    paste(cx, handle, vec![ClipboardEntry::from(" more".to_string())]);
    assert_eq!(state(cx, &view), ("draft more".to_string(), vec!["notes.txt".to_string()], None));
    // A small picture is a file on the bar, and the words are not touched.
    let mut bytes = b"\x89PNG a small picture of this test ".to_vec();
    bytes.extend_from_slice(std::process::id().to_string().as_bytes());
    paste(cx, handle, vec![ClipboardEntry::Image(gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes.clone()))]);
    let (words, names, note) = state(cx, &view);
    assert_eq!((words.as_str(), names.len(), note), ("draft more", 2, None), "a picture is one more file on the bar");
    let kept = cx.update(|cx| view.read(cx).chips.iter().last().map(|chip| chip.path.clone())).expect("a chip");
    made.add(&kept);
    assert_eq!(std::fs::read(&kept).unwrap(), bytes, "and its file holds the bytes that were copied");
    // Files that were copied are chips, and their names that the file manager leaves beside them as words are not pasted as well.
    let second = file_in(&dir, "second.txt");
    paste(cx, handle, vec![ClipboardEntry::ExternalPaths(ExternalPaths(vec![second].into())), ClipboardEntry::from("second.txt".to_string())]);
    let (words, names, note) = state(cx, &view);
    assert_eq!((words.as_str(), names.len(), note), ("draft more", 3, None), "the file is a chip and its name is not a second paste");
    assert!(names.contains(&"second.txt".to_string()));
    assert!(heard.borrow().is_empty(), "no paste sent or closed anything: {:?}", heard.borrow());
}
