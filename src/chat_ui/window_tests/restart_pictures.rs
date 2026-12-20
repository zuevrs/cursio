//! The pictures of the messages that waited in the queue of a Thread that is started again come back with them (`take_back_waiting`). Each message placed its pictures in its words with labels
//! that count the files of that message alone (`[Attachment 1]`), so two messages put into one field would have two files under one label. They come back as chips, each in its place, and what the
//! field tells the agent counts the labels from the first to the last again, with the files in the order of the words (`inline_media::said`).

use super::format_keys::field_with;
use super::*;
use crate::chat_ui::view_draft::merged_waiting;
use crate::inline_media;
use std::ops::Range;

const PNG: [u8; 4] = [0x89, b'P', b'N', b'G'];

/// A picture in a folder of this run's own. `tail` makes two pictures of one name two different files.
fn shot(dir: &Path, name: &str, tail: u8) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, [PNG[0], PNG[1], PNG[2], PNG[3], tail]).unwrap();
    path
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The chips of the field that name a file: where each stands, and the file.
fn places(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(Range<usize>, String)> {
    cx.update(|cx| view.read(cx).placed_chips(cx).into_iter().map(|place| (place.range, place.path)).collect())
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

#[gpui_kit::test]
fn two_messages_that_each_name_a_picture_come_back_with_a_chip_each_and_the_labels_count_on(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("restart-pictures");
    let (a, b, c) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2), shot(&dir, "c.png", 3));
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    // Each message names the first file of its own as `[Attachment 1]`; the second has an indent on its first line and two pictures.
    let waiting = vec![
        ("look at [Attachment 1] first".to_string(), vec![text(&a)]),
        ("  and [Attachment 1] with [Attachment 2]".to_string(), vec![text(&b), text(&c)]),
    ];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    let chip = inline_media::CHIP_WORDS;
    let raw = words_of(cx, &view);
    assert_eq!(raw, format!("look at {chip} first\n\n  and {chip} with {chip}"), "the words are as the messages were, a paragraph each, with a chip where a label stood");
    let at: Vec<usize> = raw.match_indices(chip).map(|(at, _)| at).collect();
    assert_eq!(
        places(cx, &view),
        [(at[0]..at[0] + chip.len(), text(&a)), (at[1]..at[1] + chip.len(), text(&b)), (at[2]..at[2] + chip.len(), text(&c))],
        "each picture stands where its message put it, and the indent of the second message moved its chips with it"
    );
    cx.update(|cx| {
        let view = view.read(cx);
        let said = view.said_now(&raw, cx);
        assert_eq!(said.text, "look at [Attachment 1] first\n\n  and [Attachment 2] with [Attachment 3]", "the labels count from the first picture to the last");
        assert_eq!(said.files, [text(&a), text(&b), text(&c)], "and each label names the file that stands in its place");
        assert_eq!(said.placed, 3);
        assert!(view.unplaced(cx).is_empty(), "no row draws a picture that stands in the words");
    });
}

#[gpui_kit::test]
fn the_chip_that_the_field_had_goes_on_behind_what_comes_back_and_its_file_stays_after_theirs(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("restart-pictures-field");
    let (own, a) = (shot(&dir, "own.png", 4), shot(&dir, "a.png", 1));
    let (_guard, handle, view) = field_with(cx, "Look: .", 6..6);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&own), window, cx))).unwrap();
    let chip = inline_media::CHIP_WORDS;
    assert_eq!(words_of(cx, &view), format!("Look: {chip}."), "the field holds a picture of its own");
    let waiting = vec![("before [Attachment 1]".to_string(), vec![text(&a)])];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    let raw = words_of(cx, &view);
    assert_eq!(raw, format!("before {chip}\n\nLook: {chip}."), "what waited stands in front, and what was written after it as it was");
    let at: Vec<usize> = raw.match_indices(chip).map(|(at, _)| at).collect();
    assert_eq!(places(cx, &view), [(at[0]..at[0] + chip.len(), text(&a)), (at[1]..at[1] + chip.len(), text(&own))], "the chip of the field moved on with its words");
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.attached(), [text(&own), text(&a)], "the files of the field first, then those of the messages, as they always were");
        let said = view.said_now(&raw, cx);
        assert_eq!(said.text, "before [Attachment 1]\n\nLook: [Attachment 2].");
        assert_eq!(said.files, [text(&a), text(&own)], "the labels count the pictures in the order of the words, whichever was attached first");
        assert!(view.unplaced(cx).is_empty());
    });
}

#[test]
fn the_pictures_of_waiting_messages_are_chips_at_the_places_their_words_moved_to_and_labels_that_make_no_sense_stay_words() {
    let chip = inline_media::CHIP_WORDS;
    let files = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<String>>();
    let waiting = vec![
        ("  look [Attachment 1]\n".to_string(), files(&["/w/a.png"])),
        ("   ".to_string(), files(&["/w/gone.png"])),
        // The labels go back: they are no labels of this message's two files, and its words are what they say.
        ("[Attachment 2] then [Attachment 1]".to_string(), files(&["/w/b.png", "/w/c.png"])),
        ("x [Attachment 1]".to_string(), files(&["/w/d.png"])),
    ];
    let (words, places) = merged_waiting(&waiting);
    assert_eq!(words, format!("  look {chip}\n\n[Attachment 2] then [Attachment 1]\n\nx {chip}"), "a paragraph for each message that has words, the indent of the first line kept");
    let at: Vec<usize> = words.match_indices(chip).map(|(at, _)| at).collect();
    assert_eq!(at.len(), 2);
    assert_eq!(places.iter().map(|place| (place.range.clone(), place.path.as_str())).collect::<Vec<_>>(), [(at[0]..at[0] + chip.len(), "/w/a.png"), (at[1]..at[1] + chip.len(), "/w/d.png")]);
}
