//! What a Thread gives back of its screenshots once the reader has stopped, and what it does not. The pictures that the last frame painted (the rows in view and the ones round them) are kept; the ones
//! that it did not are let go of once the list has been still for `picture_watch::STILL`, and not before. A reader who turns back within the quiet finds every picture as he left it, and one who
//! waited longer finds the file read again, as it is by then. The pictures are small, for what is read here is which are held and which are not, and the weight of a screenshot is measured in
//! `pictures_idle_memory`.

use super::pictures_idle_memory::{SMALL, open_screens, read_up_to_the_top, screenshots_in, turn_of};
use super::scroll_scan::{Opened, Wheel};
use super::*;
use crate::chat_ui::picture_watch::STILL;
use crate::picture_cache::{decoded_of, held_figures};
use gpui_kit::RenderImage;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The turns of the Thread, a screenshot in each.
const TURNS: usize = 30;

/// The most rows that the Thread can have, which the thumbnails are looked for among.
const ROWS: usize = TURNS * 6;

/// A Thread of screenshots with a folder of their own, at its end.
fn thread(cx: &mut TestAppContext, folder: &str) -> (Opened, Vec<PathBuf>) {
    let paths = screenshots_in(crate::testkit::scratch::fresh(folder), SMALL, TURNS);
    (open_screens(cx, &paths), paths)
}

/// The rows whose thumbnail the last frame painted. Each thumbnail is a control of a name of its own, and the window forgets the names of the rows at the start of every frame, so these are the
/// rows that the frame laid out and painted: the ones in view and the ones round them.
fn rows_painted() -> Vec<usize> {
    (0..ROWS).filter(|row| crate::probe::drawn_of(&format!("user-file-{}", row * 100)).is_some()).collect()
}

/// How the rows of the Thread number its turns, read once with the Thread at its end, where the last turns are painted: the turns are as many rows apart as the first two painted are, and the last
/// turn is the last row painted.
#[derive(Clone, Copy)]
struct Numbering {
    last: usize,
    apart: usize,
}

impl Numbering {
    fn read() -> Numbering {
        let rows = rows_painted();
        assert!(rows.len() >= 2, "two turns at least are painted at the end of the Thread: {rows:?}");
        let apart = rows[1] - rows[0];
        assert!(rows.windows(2).all(|pair| pair[1] - pair[0] == apart), "every turn has as many rows as the next: {rows:?}");
        Numbering { last: rows[rows.len() - 1], apart }
    }

    /// The turns whose screenshot the last frame painted.
    fn painted(self) -> BTreeSet<usize> {
        rows_painted().into_iter().map(|row| TURNS - 1 - (self.last - row) / self.apart).collect()
    }
}

/// The turns whose screenshot the cache holds now.
fn turns_held(cx: &mut TestAppContext) -> BTreeSet<usize> {
    cx.update(|cx| held_figures(cx).files.iter().map(|path| turn_of(path)).collect())
}

/// The decoded pictures that the cache holds now, by turn.
fn pictures_held(cx: &mut TestAppContext) -> BTreeMap<usize, Arc<RenderImage>> {
    let files = cx.update(|cx| held_figures(cx).files);
    files.iter().filter_map(|path| cx.update(|cx| decoded_of(cx, path)).map(|image| (turn_of(path), image))).collect()
}

#[gpui_kit::test]
fn the_screenshots_far_from_the_reader_go_once_the_list_has_been_still_and_the_ones_round_him_stay(cx: &mut TestAppContext) {
    let (opened, _files) = thread(cx, "far-thread-still");
    let turns = Numbering::read();
    read_up_to_the_top(&opened, cx, 240.0, 2, |_| {});
    opened.settle(cx, 300);
    let near = turns.painted();
    let seen = pictures_held(cx);
    let held: BTreeSet<usize> = seen.keys().copied().collect();
    assert!(!near.is_empty() && near.is_subset(&held) && held.len() > near.len(), "the Thread holds what its frame paints and what it left behind: held {held:?}, painted {near:?}");

    let given_before = crate::testkit::memory::given_back();
    // The list has been still for about two seconds: the reader who turns back now finds all of it.
    opened.pass(cx, Duration::from_secs(2));
    assert_eq!(turns_held(cx), held, "nothing goes before the quiet is over");
    opened.pass(cx, Duration::from_secs(2));
    assert_eq!(turns_held(cx), near, "once it is, what the last frame painted is held and nothing else");
    assert_eq!(crate::testkit::memory::given_back(), given_before + 1, "what went is asked back of the allocator, once");

    // What stays is the very picture that was held, not read again; what went is freed: nothing but this test holds its pixels.
    let kept = pictures_held(cx);
    for (turn, image) in &seen {
        if near.contains(turn) {
            assert!(kept.get(turn).is_some_and(|now| Arc::ptr_eq(now, image)), "turn {turn} is in view or near it and is the picture that was held");
        } else {
            assert_eq!(Arc::strong_count(image), 1, "turn {turn} is far from the reader: its pixels are freed");
        }
    }
    // The next frame paints the same rows, with no wait for a picture: they are all ready.
    opened.draw(cx);
    assert_eq!(turns.painted(), near);
    assert!(near.iter().all(|turn| pictures_held(cx).contains_key(turn)), "every picture that is painted is held and read");
}

#[gpui_kit::test]
fn a_reader_who_turns_back_in_the_quiet_finds_every_picture_as_he_left_it_and_one_who_waited_finds_the_file_read_again(cx: &mut TestAppContext) {
    let (opened, files) = thread(cx, "far-thread-turn-back");
    let turns = Numbering::read();
    read_up_to_the_top(&opened, cx, 240.0, 2, |_| {});
    let at_the_top = pictures_held(cx);

    // The reader stops, and turns back before the list has been still for `STILL`: down by the same hand, two frames to a move.
    opened.pass(cx, STILL - Duration::from_millis(1500));
    for _ in 0..20 {
        opened.wheel(cx, Wheel::Pixels(-240.0));
        opened.frame(cx);
        opened.frame(cx);
        let now = pictures_held(cx);
        for turn in turns.painted() {
            if let Some(then) = at_the_top.get(&turn) {
                assert!(now.get(&turn).is_some_and(|image| Arc::ptr_eq(image, then)), "turn {turn} was held when the reader turned back, and every frame since has drawn that picture");
            }
        }
    }

    // He stops again, far from the top, and the quiet is over: the turn at the top is far from him now.
    opened.settle(cx, 300);
    let near = turns.painted();
    let old = *at_the_top.keys().find(|turn| !near.contains(*turn)).expect("a turn that was held at the top is not painted now");
    opened.pass(cx, STILL + Duration::from_secs(1));
    assert!(!turns_held(cx).contains(&old), "turn {old} is let go of");
    assert_eq!(turns_held(cx), near, "and so is every other that the last frame did not paint");

    // The file of that turn is another picture now (a screenshot that was taken again under the same name), and when the reader comes back to it that is the picture that is drawn.
    let file = files[old].clone();
    image::RgbaImage::from_pixel(640, 400, image::Rgba([40, 200, 40, 255])).save_with_format(&file, image::ImageFormat::Png).expect("the picture is written again");
    for _ in 0..200 {
        if turns.painted().contains(&old) {
            break;
        }
        opened.wheel(cx, Wheel::Pixels(240.0));
        opened.frame(cx);
        opened.frame(cx);
    }
    assert!(turns.painted().contains(&old), "the reader is back at turn {old}");
    opened.settle(cx, 300);
    let again = pictures_held(cx);
    let image = again.get(&old).expect("the picture of the turn is held again and read");
    assert!(!at_the_top[&old].as_bytes(0).is_some_and(|then| image.as_bytes(0) == Some(then)), "it is not the picture that was let go of");
    assert_eq!(image.as_bytes(0).map(|bytes| bytes[..4].to_vec()), Some(vec![40, 200, 40, 255]), "it is the file as it is now");
}

#[gpui_kit::test]
fn at_the_systems_word_the_screenshots_that_no_frame_paints_go_while_the_list_moves_and_every_file_stays(cx: &mut TestAppContext) {
    let (opened, files) = thread(cx, "far-thread-pressure");
    let turns = Numbering::read();
    read_up_to_the_top(&opened, cx, 240.0, 2, |_| {});
    let near = turns.painted();
    let held = turns_held(cx);
    assert!(held.len() > near.len(), "the reader has left pictures behind: held {held:?}, painted {near:?}");
    let seen = pictures_held(cx);

    // The first word of trouble: the pictures that the last frame did not paint go at once, though the list has only just stopped.
    let gone = cx.update_window(opened.handle, |_, window, cx| crate::picture_cache::let_go_of_far(None, Some(window), cx)).expect("the window is open");
    assert_eq!(gone, held.len() - near.len());
    assert_eq!(turns_held(cx), near, "the rows in view and round them keep their pictures");

    // The last word: the Thread is the one that drew last, so what it has in view stays too, however long the window has rested.
    opened.pass(cx, Duration::from_secs(60));
    let gone = cx.update_window(opened.handle, |_, window, cx| crate::picture_cache::let_go_of_idle(window, cx)).expect("the window is open");
    assert_eq!(gone, 0, "nothing of what is on the screen is taken");
    let kept = pictures_held(cx);
    assert!(near.iter().all(|turn| kept.get(turn).zip(seen.get(turn)).is_some_and(|(now, then)| Arc::ptr_eq(now, then))), "and it is the very pictures that were drawn");
    for file in &files {
        assert!(std::fs::metadata(file).is_ok_and(|meta| meta.len() > 0), "{} is where it was", file.display());
    }
}
