//! The record of the way back to the latest (`chat_ui/pill_flips.rs`, `fix392`): what the watch tells of the frames, what a flip writes, and that the file never
//! holds more than the newest `KEPT` lines. No window here; `ChatView::pill_in_this_frame` is what asks the watch in a window.

use crate::chat_ui::pill_flips::{Flip, KEPT, Watch, keep_in};
use crate::testkit::scratch::Scratch;

fn flip(ms: u64) -> Flip {
    Flip { ms, raw: true, frames: 212, offered: false, end_known: false, viewport: 618.0, content: 2400.5, following: false, distance: 96.3, hand_ms: 40 }
}

#[test]
fn the_watch_tells_a_flip_with_the_frames_the_old_word_held_and_nothing_in_the_frames_between() {
    let watch = Watch::default();
    assert_eq!(watch.frame(false), None, "the first frame has no word before it: nothing flipped");
    assert_eq!(watch.frame(false), None);
    assert_eq!(watch.frame(false), None);
    assert_eq!(watch.frame(true), Some(3), "the word that held for three frames is not the word now");
    assert_eq!(watch.frame(false), Some(1), "a word that held for ONE frame: the blink of a row that came and was not drawn yet");
    assert_eq!(watch.frame(false), None);
    assert_eq!(watch.frame(true), Some(2));
    assert_eq!(watch.frame(true), None);
    assert_eq!(watch.frame(true), None);
    assert_eq!(watch.frame(false), Some(3), "three frames in a row of the word that the page would have offered the way back in");
}

#[test]
fn a_flip_makes_one_line_of_numbers_and_answers_and_the_file_never_holds_more_than_the_newest_400() {
    let home = Scratch::new("pill_flips");
    let file = home.join("pill-flips.jsonl");
    keep_in(&file, &flip(7)).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 1, "a flip makes a line");
    // Mended to the new fact: the line has ten fields. It had eleven (the last two said how far the end of the list was below its box and how long ago a hand of the reader moved it,
    // so that a flip is read off the record as the reader's or the window's), and `owns_end`, which was false in every line, is no longer written; a line that has it still reads.
    assert_eq!(
        text,
        "{\"ms\":7,\"raw\":true,\"frames\":212,\"offered\":false,\"end_known\":false,\"viewport\":618.0,\"content\":2400.5,\"following\":false,\"distance\":96.3,\"hand_ms\":40}\n",
        "the ten fields, in this order"
    );
    assert_eq!(serde_json::from_str::<Flip>(text.trim()).unwrap(), flip(7), "and the line reads back as it was written");
    assert!(!text.contains('/'), "no path in a line: {text}");
    for ms in 8..(KEPT as u64 + 50) {
        keep_in(&file, &flip(ms)).unwrap();
    }
    let kept: Vec<Flip> = std::fs::read_to_string(&file).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(kept.len(), KEPT, "the file holds the newest {KEPT} and no more");
    assert_eq!(kept.first().unwrap().ms, 50, "the oldest fifty are gone");
    assert_eq!(kept.last().unwrap().ms, KEPT as u64 + 49, "and the newest is the last line");
}

#[test]
fn a_line_that_an_older_window_wrote_with_six_fields_still_reads_and_is_kept_as_it_was() {
    let home = Scratch::new("pill_flips_old");
    home.create();
    let file = home.join("pill-flips.jsonl");
    let old = "{\"ms\":5,\"raw\":true,\"frames\":3,\"offered\":true,\"owns_end\":false,\"end_known\":true}";
    std::fs::write(&file, format!("{old}\n")).unwrap();
    let read = serde_json::from_str::<Flip>(old).unwrap();
    assert_eq!((read.viewport, read.content, read.following), (0.0, 0.0, false), "the three fields that it has not are nought and false");
    assert_eq!((read.distance, read.hand_ms), (0.0, -1), "and so are the two that came after them: nought, and no hand");
    keep_in(&file, &flip(6)).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().next(), Some(old), "the line that was in the file stays as it is");
    assert_eq!(text.lines().count(), 2);
}

#[test]
fn a_line_that_a_window_wrote_with_nine_fields_reads_with_no_distance_and_no_hand_and_is_kept_as_it_was() {
    let home = Scratch::new("pill_flips_nine");
    home.create();
    let file = home.join("pill-flips.jsonl");
    let nine = "{\"ms\":5,\"raw\":true,\"frames\":3,\"offered\":true,\"owns_end\":true,\"end_known\":false,\"viewport\":590.0,\"content\":1771.0,\"following\":false}";
    std::fs::write(&file, format!("{nine}\n")).unwrap();
    let read = serde_json::from_str::<Flip>(nine).unwrap();
    assert_eq!((read.distance, read.hand_ms), (0.0, -1), "the two fields that it has not: nought, and no hand");
    assert_eq!((read.viewport, read.content, read.following), (590.0, 1771.0, false), "and the three that it has are read as they were written");
    keep_in(&file, &flip(6)).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().next(), Some(nine), "the line that was in the file stays as it is");
    assert_eq!(text.lines().count(), 2);
}
