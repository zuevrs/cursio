//! The gallery of the pictures of a Thread (Shift-Command-'): the key opens a sheet over the window that lists the pictures of the Thread that has the keyboard, the newest first;
//! the same key puts it away; Return on the tile that the keys are on, or a press on a tile, shows that picture in the viewer with the gallery still under it, and Escape in the viewer
//! comes back to the gallery. A pane that is no Thread has no pictures to list and says so. The window is GPUI's test platform with the app's own keys, the Thread is told what an
//! agent tells, and the pictures are files that the test makes; nothing is fetched and no agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use crate::palette::Command;
use crate::testkit::scratch::Scratch;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

const PANE: PaneId = 1;
const KEY: &str = "cmd-shift-'";

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    // Two frames: the window makes the Thread of a pane that has just been told one in the first, and draws it in the second.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A real PNG that is `side` pixels square, in the folder of the test. Pictures of different sides tell one from another in the viewer's own words.
fn png(dir: &Path, side: u32) -> PathBuf {
    let pixels: Vec<u8> = (0..side * side).flat_map(|at| [(at % 256) as u8, 90, 200, 255]).collect();
    let path = dir.join(format!("shot-{side}.png"));
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(side, side, 6, &pixels).unwrap()).unwrap();
    path
}

/// A window with one tab of one pane, with the app's own keys. With `thread` the pane has become a Thread in which a person sent these pictures one after another; without, it is a
/// plain shell. The keyboard is in the pane.
fn open(cx: &mut TestAppContext, thread: Option<&[PathBuf]>) -> Opened {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "gallery", window, cx);
        ws.active = 0;
        ws
    });
    settle(cx, handle);
    if let Some(pictures) = thread {
        let mut told = vec![
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("gallery".into()) },
        ];
        for (at, path) in pictures.iter().enumerate() {
            told.push(crate::chat::Event::User { text: format!("picture {at}"), queued: false, files: vec![path.display().to_string()] });
            told.push(crate::chat::Event::Said { text: format!("seen {at}"), fresh: true });
        }
        told.push(crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&PANE].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        });
        settle(cx, handle);
    }
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_pane(PANE, window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

fn described(cx: &mut TestAppContext, opened: &Opened) -> String {
    cx.update(|cx| opened.2.read(cx).describe(cx))
}

fn keyboard_in_the_pane(cx: &mut TestAppContext, opened: &Opened) -> bool {
    cx.update_window(opened.1, |_, window, cx| opened.2.read(cx).panes[&PANE].focus_handle(cx).is_focused(window)).expect("the window is open")
}

#[gpui_kit::test]
fn the_key_opens_the_gallery_of_the_thread_with_the_keyboard_and_the_same_key_puts_it_away(cx: &mut TestAppContext) {
    let scratch = Scratch::new("gallery-key");
    let pictures: Vec<PathBuf> = [4, 6, 8].iter().map(|side| png(scratch.create(), *side)).collect();
    let opened = open(cx, Some(&pictures));
    assert!(!described(cx, &opened).contains("picture gallery"), "nothing is open to begin with");

    press(cx, opened.1, KEY);
    let said = described(cx, &opened);
    assert!(said.contains("picture gallery: 3 pictures, lit 0\n"), "the sheet lists the three pictures of the Thread, the keys on the first: {said}");
    let names = drawn(cx, opened.1, "gallery");
    for wanted in ["gallery", "gallery-title", "gallery-close", "gallery-tile-0", "gallery-tile-1", "gallery-tile-2"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}: {names:?}");
    }
    assert!(!names.iter().any(|name| name == "gallery-tile-3"), "one tile for each picture and no more: {names:?}");
    assert!(!keyboard_in_the_pane(cx, &opened), "the sheet has the keyboard while it is open");

    press(cx, opened.1, KEY);
    assert!(!described(cx, &opened).contains("picture gallery"), "the key that opened it puts it away");
    assert!(keyboard_in_the_pane(cx, &opened), "and the keyboard goes back to the pane");
}

#[gpui_kit::test]
fn return_on_a_tile_and_a_press_on_one_show_the_picture_with_the_gallery_under_it_and_escape_comes_back(cx: &mut TestAppContext) {
    let scratch = Scratch::new("gallery-view");
    // The newest first: the tiles are 8 pixels, 6 and 4 across.
    let pictures: Vec<PathBuf> = [4, 6, 8].iter().map(|side| png(scratch.create(), *side)).collect();
    let opened = open(cx, Some(&pictures));
    press(cx, opened.1, KEY);

    press(cx, opened.1, "right");
    assert!(described(cx, &opened).contains("picture gallery: 3 pictures, lit 1\n"), "the arrow moves the keys to the next tile");
    press(cx, opened.1, "enter");
    let said = described(cx, &opened);
    assert!(said.contains("picture viewer: 6 x 6"), "Return shows the picture that the keys are on: {said}");
    assert!(said.contains("picture gallery: 3 pictures, lit 1\n"), "and the gallery stays under it: {said}");

    press(cx, opened.1, "escape");
    let said = described(cx, &opened);
    assert!(!said.contains("picture viewer") && said.contains("picture gallery: 3 pictures, lit 1\n"), "Escape in the viewer comes back to the gallery, where it was: {said}");

    // A press on the last tile shows the oldest picture.
    click(cx, opened.1, "gallery", "gallery-tile-2");
    settle(cx, opened.1);
    let said = described(cx, &opened);
    assert!(said.contains("picture viewer: 4 x 4") && said.contains("lit 2\n"), "a press on a tile shows that picture: {said}");

    press(cx, opened.1, "escape");
    press(cx, opened.1, "escape");
    assert!(!described(cx, &opened).contains("picture "), "a second Escape puts the gallery away");
    assert!(keyboard_in_the_pane(cx, &opened), "and the keyboard is back where it was");
}

#[gpui_kit::test]
fn only_the_rows_in_view_are_built_and_the_keys_bring_the_row_of_the_tile_they_are_on_into_view(cx: &mut TestAppContext) {
    let scratch = Scratch::new("gallery-rows");
    // Sixty pictures, the newest first: the tile 0 is the one that was sent last.
    let pictures: Vec<PathBuf> = (2..62).map(|side| png(scratch.create(), side)).collect();
    let opened = open(cx, Some(&pictures));
    press(cx, opened.1, KEY);
    let tiles = |cx: &mut TestAppContext| -> Vec<usize> { drawn(cx, opened.1, "gallery-tile-").iter().filter_map(|name| name.strip_prefix("gallery-tile-")?.parse().ok()).collect() };
    assert!(described(cx, &opened).contains("picture gallery: 60 pictures, lit 0\n"), "{}", described(cx, &opened));

    let at_the_top = tiles(cx);
    assert!(at_the_top.contains(&0), "the first tile is in view: {at_the_top:?}");
    assert!(at_the_top.len() < 60 && !at_the_top.contains(&59), "only the rows in view are built, not the sixty tiles: {at_the_top:?}");

    press(cx, opened.1, "end");
    let at_the_end = tiles(cx);
    assert!(described(cx, &opened).contains("lit 59\n"), "{}", described(cx, &opened));
    assert!(at_the_end.contains(&59), "the keys on the last tile bring its row into view: {at_the_end:?}");
    assert!(at_the_end.len() < 60 && !at_the_end.contains(&0), "and the rows that went out of view are not built: {at_the_end:?}");

    press(cx, opened.1, "home");
    assert!(tiles(cx).contains(&0), "and Home brings the first row back: {:?}", tiles(cx));
}

#[gpui_kit::test]
fn a_thread_with_no_picture_has_a_gallery_that_says_so_and_a_pane_that_is_no_thread_says_it_has_none(cx: &mut TestAppContext) {
    let opened = open(cx, Some(&[]));
    press(cx, opened.1, KEY);
    assert!(described(cx, &opened).contains("picture gallery: 0 pictures"), "{}", described(cx, &opened));
    assert!(drawn(cx, opened.1, "gallery").iter().any(|name| name == "gallery-empty"), "the sheet says that the Thread has no picture yet");
    press(cx, opened.1, "escape");
    assert!(!described(cx, &opened).contains("picture gallery"));
    // One window at a time holds the registry of the controls: the first is let go of before the second is made.
    drop(opened);

    let shell = open(cx, None);
    press(cx, shell.1, KEY);
    assert!(!described(cx, &shell).contains("picture gallery"), "a shell has no pictures to list");
    let note = shell.2.read_with(cx, |ws, _| ws.panes[&PANE].note.as_ref().map(|note| note.text.clone()));
    assert!(note.as_deref().is_some_and(|note| note.contains("Thread")), "the corner of the pane says what the key is for: {note:?}");
}

#[gpui_kit::test]
fn the_palette_offers_the_gallery_where_the_pane_in_front_is_a_thread_and_only_there(cx: &mut TestAppContext) {
    let listed = |cx: &mut TestAppContext, opened: &Opened| opened.2.read_with(cx, |ws, cx| ws.palette_entries(cx).iter().any(|entry| entry.choice == crate::palette::Choice::Command(Command::OpenGallery)));
    let shell = open(cx, None);
    assert!(!listed(cx, &shell), "a shell has no pictures to show");
    drop(shell);
    let thread = open(cx, Some(&[]));
    assert!(listed(cx, &thread), "a Thread has them, or says it has none");
    assert_eq!(Command::OpenGallery.key_id(), Some("open-gallery"));
    assert_eq!(Command::OpenGallery.shortcut(), Some("\u{21e7}\u{2318}'"));
}

#[gpui_kit::test]
fn the_tiles_of_the_gallery_and_the_thumbnails_under_it_hold_their_pictures_at_the_size_of_their_boxes_and_not_of_their_files(cx: &mut TestAppContext) {
    let scratch = Scratch::new("gallery-fitted");
    // Pictures of 800 pixels across: far more than a tile of 168 points or a thumbnail of the Thread has room for.
    let pictures: Vec<PathBuf> = [800, 801, 802].iter().map(|side| png(scratch.create(), *side)).collect();
    let opened = open(cx, Some(&pictures));
    press(cx, opened.1, KEY);
    assert!(described(cx, &opened).contains("picture gallery: 3 pictures"), "the sheet lists the three pictures: {}", described(cx, &opened));
    // Each picture is read, shrunk by the background and drawn again: a few frames of the window say all of it.
    for _ in 0..3 {
        settle(cx, opened.1);
    }
    let held = cx.update(|cx| crate::picture_cache::held_figures(cx));
    let whole = crate::picture_cache::held_weight(800 * 800 * 4);
    assert!(held.files.len() >= pictures.len(), "the pictures that the sheet and the Thread draw are held: {:?}", held.files);
    assert!(held.counted * 2 < pictures.len() * whole, "{} bytes are held for {} pictures that would hold {whole} each if they were held whole", held.counted, pictures.len());
}
