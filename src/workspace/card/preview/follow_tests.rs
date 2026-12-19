//! The file that is open in the viewer is the file as it is now (`preview_follow`, `b225`), in a window of GPUI's test platform over a real folder: what
//! an agent or an editor writes to it comes into view without opening it again, a file that is taken away says so in the words of a file that cannot be
//! read, and the lines that were picked stay while the file still has them. A file that was not written to is not read again, and nothing is read for
//! every frame. What is true of a picture that is open is in `picture_follow_tests`.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;
use std::time::{Duration, SystemTime};

/// A folder of the test's own that goes when the test does.
pub(super) struct Folder(pub(super) PathBuf);

impl Folder {
    pub(super) fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("cursio-preview-follow-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    pub(super) fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The file written, and dated `second` seconds into a day long ago, so that two writes in one test never have the one time.
pub(super) fn write(path: &Path, text: impl AsRef<[u8]>, second: u64) {
    fs::write(path, text).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + second)).unwrap();
}

/// A picture that GPUI decodes, `width` by `height` pixels, written to `path` and dated as `write` dates a file.
pub(super) fn write_picture(path: &Path, width: u32, height: u32, second: u64) {
    image::RgbaImage::from_fn(width, height, |x, y| image::Rgba([(x * 40) as u8, (y * 40) as u8, 90, 255])).save_with_format(path, image::ImageFormat::Png).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + second)).unwrap();
}

pub(super) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab and a tree of `root`, no panel open.
pub(super) fn open(cx: &mut TestAppContext, root: &Path) -> Opened {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        ws.files.tree = Some(crate::files::Tree::far(root));
        ws
    });
    cx.run_until_parked();
    (guard, handle, view)
}

/// The file opened in the viewer, and read.
pub(super) fn show(cx: &mut TestAppContext, opened: &Opened, path: &Path) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.preview_open(path, window, cx))).unwrap();
    cx.run_until_parked();
}

/// Two frames, and what they ask for out of the way of the window.
pub(super) fn frames(cx: &mut TestAppContext, opened: &Opened) {
    let (_, handle, _) = opened;
    cx.update_window(*handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Time goes by: the clock of the window and the one of the timers.
pub(super) fn later(cx: &mut TestAppContext, secs: u64) {
    crate::widgets::advance_clock(Duration::from_secs(secs));
    cx.executor().advance_clock(Duration::from_secs(secs));
}

/// What the viewer shows of the file, as words: its lines, or what it says in their place.
pub(super) fn said(cx: &mut TestAppContext, opened: &Opened) -> String {
    opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().map(Preview::file) {
        Some(Shown::Text { rows, .. }) => rows.iter().map(|row| row.text.to_string()).collect::<Vec<_>>().join("\n"),
        Some(Shown::Said(why)) => format!("said: {why}"),
        Some(Shown::Reading) => "reading".to_string(),
        Some(Shown::Image) => "image".to_string(),
        Some(_) => "something else".to_string(),
        None => "nothing is open".to_string(),
    })
}

#[gpui_kit::test]
fn a_file_that_is_written_while_it_is_open_comes_into_view_with_the_frames(cx: &mut TestAppContext) {
    let folder = Folder::new("frames");
    let path = folder.file("a.txt");
    write(&path, "one\ntwo\n", 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    assert_eq!(said(cx, &opened), "one\ntwo");

    write(&path, "one\nTWO\nthree\n", 2);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "one\nTWO\nthree", "the file is read again, and what is shown is what is in it now");
}

#[gpui_kit::test]
fn a_folder_that_was_heard_to_change_reads_the_file_at_once_and_does_not_wait_for_the_time(cx: &mut TestAppContext) {
    let folder = Folder::new("heard");
    let path = folder.file("a.txt");
    write(&path, "before\n", 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    assert_eq!(said(cx, &opened), "before");

    write(&path, "after it was written\n", 2);
    let (_, handle, view) = &opened;
    cx.update_window(*handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            // What the watch of the folder does, and then what git says after it.
            ws.files.open = true;
            ws.files.card.woke();
            ws.card_catch_up(cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(said(cx, &opened), "after it was written", "no time went by, and the file is what is in it now");
}

#[gpui_kit::test]
fn a_file_that_was_not_written_to_is_not_read_again(cx: &mut TestAppContext) {
    let folder = Folder::new("quiet");
    let path = folder.file("a.txt");
    write(&path, "as it is\n", 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    // A mark in the place of what was read: a read that happened would take it away.
    opened.2.update(cx, |ws, _| ws.files.card.preview.as_mut().unwrap().set_file(Shown::Said("mark".to_string())));
    for _ in 0..4 {
        later(cx, 3);
        frames(cx, &opened);
    }
    assert_eq!(said(cx, &opened), "said: mark", "the file has the size and the time it had, so it is not read again, however long it is looked at");

    write(&path, "as it is now\n", 2);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "as it is now", "and the first write after that is read");
}

#[gpui_kit::test]
fn a_file_that_is_taken_away_says_so_and_one_that_comes_back_is_read(cx: &mut TestAppContext) {
    let folder = Folder::new("gone");
    let path = folder.file("a.txt");
    write(&path, "here\n", 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    assert_eq!(said(cx, &opened), "here");

    fs::remove_file(&path).unwrap();
    later(cx, 3);
    frames(cx, &opened);
    let gone = said(cx, &opened);
    assert!(gone.starts_with("said: It cannot be read"), "the words of a file that cannot be read: {gone}");

    write(&path, "back\n", 3);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "back");
}

#[gpui_kit::test]
fn the_lines_that_were_picked_stay_while_the_file_still_has_them(cx: &mut TestAppContext) {
    let folder = Folder::new("picked");
    let path = folder.file("a.txt");
    write(&path, "1\n2\n3\n4\n5\n", 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    let picked = |cx: &mut TestAppContext| opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.picked));
    opened.2.update(cx, |ws, _| ws.files.card.preview.as_mut().unwrap().picked = Picked::click(None, 4, false));
    assert_eq!(picked(cx).map(|picked| picked.range()), Some(LineRange { first: 4, last: 4 }));

    write(&path, "1\n2\n3\n4\n5\n6\n7\n", 2);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "1\n2\n3\n4\n5\n6\n7");
    assert_eq!(picked(cx).map(|picked| picked.range()), Some(LineRange { first: 4, last: 4 }), "line 4 is still there, and is still the one that is picked");

    write(&path, "1\n2\n", 3);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "1\n2");
    assert!(picked(cx).is_none(), "the file has no line 4 now, so there is nothing picked");
}

// Mended to the new fact: the file of this test is a picture that begins as one does, written twice. A text named `a.png` is the card of a file that is not a picture (`picture_card_tests`), and a
// picture that is written to is asked what it is again (`picture_follow_tests`).
#[gpui_kit::test]
fn a_picture_is_left_as_it_is(cx: &mut TestAppContext) {
    let folder = Folder::new("picture");
    let path = folder.file("a.png");
    write_picture(&path, 6, 4, 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    assert_eq!(said(cx, &opened), "image");
    write_picture(&path, 9, 5, 2);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "image", "a picture is drawn from its file by the window, and is not read as text");
}
