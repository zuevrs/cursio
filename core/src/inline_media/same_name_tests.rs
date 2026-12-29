//! Two different pictures that have the same name (`shot.png` in two folders, on two drives) in one message: typed round, moved by a selection that is typed over, taken back into the field, queued and joined, and
//! told to an agent that is a recording. Each of the two stays the file at its own path, with its own bytes, in the order that its chip stands in the words: nothing here is told by a name.
//!
//! The field and the agent are stand-ins (the field is its words and where its chips stand; the agent keeps what it was given); the functions of this module are the real ones. Nothing reads a disk: the pictures
//! are bytes in a table, and the paths are text.

use super::*;
use std::collections::HashMap;

const RED: &str = r"C:\Users\Иван Петров\Pictures\Отпуск\shot.png";
const BLUE: &str = r"D:\Общие документы\team\shot.png";
const STRAY: &str = r"E:\Архив\shot.png";

/// The bytes of a picture: the signature of a PNG and a body that no other picture of the test has.
fn bytes_of(fill: u8) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    bytes.extend([fill; 4]);
    bytes
}

/// What lies at each path.
fn disk() -> HashMap<&'static str, Vec<u8>> {
    HashMap::from([(RED, bytes_of(0x11)), (BLUE, bytes_of(0x22))])
}

fn paths(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// The field of the composer as far as pictures need it: its words, and the chips that stand in them (where, and for which file).
#[derive(Default)]
struct Field {
    text: String,
    chips: Vec<(Range<usize>, String)>,
}

impl Field {
    fn typed(&mut self, at: usize, words: &str) {
        self.replace(at..at, words);
    }

    /// `range` of the words is typed over with `words`: a chip that stood in it goes with it, one after it moves on, one before it stays.
    fn replace(&mut self, range: Range<usize>, words: &str) {
        self.text.replace_range(range.clone(), words);
        let (taken, put) = (range.len(), words.len());
        self.chips = std::mem::take(&mut self.chips)
            .into_iter()
            .filter_map(|(chip, path)| match (chip.end <= range.start, chip.start >= range.end) {
                (true, _) => Some((chip, path)),
                (_, true) => Some((chip.start - taken + put..chip.end - taken + put, path)),
                _ => None,
            })
            .collect();
    }

    /// The chip of the picture at `path` written at `at`, where its place was held.
    fn chip(&mut self, at: usize, path: &str) {
        self.text.insert_str(at, CHIP_WORDS);
        for (chip, _) in &mut self.chips {
            if chip.start >= at {
                *chip = chip.start + CHIP_WORDS.len()..chip.end + CHIP_WORDS.len();
            }
        }
        self.chips.push((at..at + CHIP_WORDS.len(), path.to_string()));
    }

    /// The chips as the words hold them, from the first to the last.
    fn places(&self) -> Vec<Place> {
        let mut places: Vec<Place> = self.chips.iter().map(|(range, path)| Place { range: range.clone(), path: path.clone() }).collect();
        places.sort_by_key(|place| place.range.start);
        places
    }

    fn said(&self, row: &[String]) -> Said {
        said(&self.text, &self.places(), row)
    }
}

/// What reached an agent, in the order that it was given: words, and a file with the bytes that lay at its path when it was read.
#[derive(Debug, PartialEq, Eq)]
enum Got {
    Words(String),
    File { path: String, bytes: Vec<u8> },
}

fn words(text: &str) -> Got {
    Got::Words(text.to_string())
}

fn file(path: &str, fill: u8) -> Got {
    Got::File { path: path.to_string(), bytes: bytes_of(fill) }
}

/// An agent that is a recording and nothing else.
struct Agent {
    disk: HashMap<&'static str, Vec<u8>>,
    got: Vec<Got>,
}

impl Agent {
    fn new() -> Agent {
        Agent { disk: disk(), got: Vec::new() }
    }

    fn read(&mut self, path: &str) {
        let bytes = self.disk.get(path).unwrap_or_else(|| panic!("no picture lies at {path}")).clone();
        self.got.push(Got::File { path: path.to_string(), bytes });
    }

    /// A message told in pieces, for an agent that keeps the order of what it is given: the words, and the file that each label names between them, then the files that no label names.
    fn says_in_order(mut self, text: &str, files: &[String]) -> Vec<Got> {
        match pieces(text, files.len()) {
            Some(parts) => {
                let mut named = vec![false; files.len()];
                for part in parts {
                    match part {
                        Piece::Words(part) => self.got.push(words(part)),
                        Piece::File(at) => {
                            named[at] = true;
                            self.read(&files[at]);
                        }
                    }
                }
                for path in files.iter().enumerate().filter(|(at, _)| !named[*at]).map(|(_, path)| path) {
                    self.read(path);
                }
            }
            None => {
                self.got.push(words(text));
                files.iter().for_each(|path| self.read(path));
            }
        }
        self.got
    }

    /// A message told whole with its files after it, for an agent that does not: the files counted from 0 in `left` do not go, and the words say so.
    fn says_whole(mut self, text: &str, files: &[String], left: &[usize]) -> Vec<Got> {
        self.got.push(words(&not_sent(text, files.len(), left)));
        for path in files.iter().enumerate().filter(|(at, _)| !left.contains(at)).map(|(_, path)| path) {
            self.read(path);
        }
        self.got
    }
}

/// Two pictures of one name placed in a field, the one that was asked for second being ready first: `Compare [Attachment]this [Attachment]now`, the row in the order they came in (blue, red).
fn two_pictures() -> (Field, Vec<String>) {
    let mut field = Field::default();
    let mut anchors = Anchors::default();
    field.typed(0, "Compare ");
    // The first picture is asked for with the caret after "Compare ", and the person goes on typing before it comes.
    let first = anchors.hold(field.text.len());
    field.typed(8, "this ");
    anchors.changed(8..8, 5);
    // The second is asked for at the end of the words, and "now" is typed after its place.
    let second = anchors.hold(field.text.len());
    field.typed(13, "now");
    anchors.changed(13..13, 3);
    // The second is ready first.
    let at = anchors.place_of(second, &field.text).expect("the place of the second is held");
    field.chip(at, BLUE);
    anchors.settle(second, at, CHIP_WORDS.len());
    let at = anchors.place_of(first, &field.text).expect("the place of the first is held");
    field.chip(at, RED);
    anchors.settle(first, at, CHIP_WORDS.len());
    assert!(anchors.is_empty());
    (field, paths(&[BLUE, RED]))
}

#[test]
fn two_pictures_of_one_name_that_are_ready_in_the_other_order_stand_where_they_were_asked_for_and_each_goes_with_its_own_bytes() {
    let (field, row) = two_pictures();
    assert_eq!(field.text, "Compare [Attachment]this [Attachment]now", "the chips are where the carets were, whichever picture was ready first");
    assert_eq!(field.places(), [Place { range: 8..20, path: RED.into() }, Place { range: 25..37, path: BLUE.into() }], "the picture that came second stands first");

    let said = field.said(&row);
    assert_eq!(said.text, "Compare [Attachment 1]this [Attachment 2]now");
    assert_eq!(said.files, paths(&[RED, BLUE]), "the files follow the order of the chips and not the order that they came in");
    assert_eq!(said.placed, 2);

    let got = Agent::new().says_in_order(&said.text, &said.files);
    assert_eq!(got, [words("Compare "), file(RED, 0x11), words("this "), file(BLUE, 0x22), words("now")], "each picture is read at its own path, where its label stands");
}

#[test]
fn a_selection_that_is_typed_over_takes_the_chip_in_it_and_that_picture_goes_after_the_placed_ones_with_its_own_bytes() {
    // Typed over a stretch of words between the two chips: both stay, where they are.
    let (mut field, row) = two_pictures();
    field.replace(20..25, "that and ");
    assert_eq!(field.text, "Compare [Attachment]that and [Attachment]now");
    let said = field.said(&row);
    assert_eq!((said.text.as_str(), said.files.clone()), ("Compare [Attachment 1]that and [Attachment 2]now", paths(&[RED, BLUE])));
    assert_eq!(
        Agent::new().says_in_order(&said.text, &said.files),
        [words("Compare "), file(RED, 0x11), words("that and "), file(BLUE, 0x22), words("now")]
    );

    // Typed over the second chip and the words round it: the second picture is a file of the row again, after the one that is placed, and keeps its bytes.
    let (mut field, row) = two_pictures();
    field.replace(20..field.text.len(), "");
    assert_eq!(field.text, "Compare [Attachment]");
    let said = field.said(&row);
    assert_eq!((said.text.as_str(), said.files.clone(), said.placed), ("Compare [Attachment 1]", paths(&[RED, BLUE]), 1));
    assert_eq!(Agent::new().says_in_order(&said.text, &said.files), [words("Compare "), file(RED, 0x11), file(BLUE, 0x22)], "no picture is dropped because its chip is");

    // Typed over the first chip and what is before it: the first is the file of the row that was there first, and the second is still placed and comes first.
    let (mut field, row) = two_pictures();
    field.replace(0..25, "Only ");
    assert_eq!(field.text, "Only [Attachment]now");
    let said = field.said(&row);
    assert_eq!((said.text.as_str(), said.files.clone(), said.placed), ("Only [Attachment 1]now", paths(&[BLUE, RED]), 1));
    assert_eq!(Agent::new().says_in_order(&said.text, &said.files), [words("Only "), file(BLUE, 0x22), words("now"), file(RED, 0x11)]);

    // Everything is typed over: the words that are left are the words, and the files go after them in the order of the row.
    let (mut field, row) = two_pictures();
    field.replace(0..field.text.len(), "ok");
    let said = field.said(&row);
    assert_eq!((said.text.as_str(), said.files.clone(), said.placed), ("ok", paths(&[BLUE, RED]), 0));
    assert_eq!(Agent::new().says_in_order(&said.text, &said.files), [words("ok"), file(BLUE, 0x22), file(RED, 0x11)]);
}

#[test]
fn a_message_that_is_taken_back_comes_back_with_both_chips_in_their_places_and_says_the_same_again() {
    let (field, row) = two_pictures();
    let said = field.said(&row);
    let back = back_to_draft(&said.text, &said.files);
    assert_eq!(back.text, field.text, "the words come back as they stood in the field, chips and all");
    assert_eq!(back.places, field.places(), "and each chip is the chip of the picture that stood there, by its path");
    let again = said_of(&back);
    assert_eq!(again, said, "said again, it says what it said");

    // Changed in the field meanwhile (the words before the second chip), and said once more: the pictures keep their places and their paths.
    let mut changed = Field { text: back.text.clone(), chips: back.places.iter().map(|place| (place.range.clone(), place.path.clone())).collect() };
    changed.replace(20..25, "versus ");
    let said = changed.said(&again.files);
    assert_eq!((said.text.as_str(), said.files.clone()), ("Compare [Attachment 1]versus [Attachment 2]now", paths(&[RED, BLUE])));
    assert_eq!(Agent::new().says_in_order(&said.text, &said.files), [words("Compare "), file(RED, 0x11), words("versus "), file(BLUE, 0x22), words("now")]);
}

/// What a draft that was taken back says when it is said again, with its files as they came back.
fn said_of(back: &Back) -> Said {
    let row: Vec<String> = back.places.iter().map(|place| place.path.clone()).collect();
    said(&back.text, &back.places, &row)
}

#[test]
fn two_queued_messages_that_each_have_a_picture_of_one_name_are_joined_and_taken_off_by_their_paths() {
    // Each message is said alone: its picture is `[Attachment 1]` in its own words.
    let (mut one, mut two) = (Field::default(), Field::default());
    one.typed(0, "Look at  first");
    one.chip(8, RED);
    two.typed(0, "and at  second");
    two.chip(7, BLUE);
    let (said_one, said_two) = (one.said(&paths(&[RED])), two.said(&paths(&[BLUE])));
    assert_eq!((said_one.text.as_str(), said_one.files.clone()), ("Look at [Attachment 1] first", paths(&[RED])));
    assert_eq!((said_two.text.as_str(), said_two.files.clone()), ("and at [Attachment 1] second", paths(&[BLUE])));

    // The queue joins them as the engine does: the words one after the other with an empty line between, the labels of the second counted on, the files of the first first.
    let text = format!("{}\n\n{}", said_one.text, shifted(&said_two.text, said_two.files.len(), said_one.files.len()));
    let files: Vec<String> = said_one.files.iter().chain(&said_two.files).cloned().collect();
    assert_eq!(text, "Look at [Attachment 1] first\n\nand at [Attachment 2] second");
    assert_eq!(files, paths(&[RED, BLUE]));
    assert_eq!(
        Agent::new().says_in_order(&text, &files),
        [words("Look at "), file(RED, 0x11), words(" first\n\nand at "), file(BLUE, 0x22), words(" second")],
        "the first picture is the first message's and the second is the second's, though both are called shot.png"
    );

    // The person takes the first picture off the combination: its label goes, the second counts as the first, and what is told is the second picture's bytes.
    let text = without_label(&text, files.len(), 0);
    let files = paths(&[BLUE]);
    assert_eq!(text, "Look at first\n\nand at [Attachment 1] second");
    assert_eq!(Agent::new().says_in_order(&text, &files), [words("Look at first\n\nand at "), file(BLUE, 0x22), words(" second")]);
}

#[test]
fn a_picture_that_does_not_go_is_said_not_to_go_and_the_picture_of_its_name_that_does_is_counted_first() {
    let (field, row) = two_pictures();
    let said = field.said(&row);
    // The first of the two (red) does not go: its label says so, and the second counts as the first picture that reached the agent.
    let left_red = Agent::new().says_whole(&said.text, &said.files, &[0]);
    assert_eq!(left_red, [words("Compare [Attachment was not sent]this [Attachment 1]now"), file(BLUE, 0x22)]);
    // The second does not go: the first is what is told, and its label stays.
    let left_blue = Agent::new().says_whole(&said.text, &said.files, &[1]);
    assert_eq!(left_blue, [words("Compare [Attachment 1]this [Attachment was not sent]now"), file(RED, 0x11)]);
    // Neither goes: the words say so twice and no file is read.
    let left_both = Agent::new().says_whole(&said.text, &said.files, &[0, 1]);
    assert_eq!(left_both, [words("Compare [Attachment was not sent]this [Attachment was not sent]now")]);
    // Both go: the words are the words.
    assert_eq!(Agent::new().says_whole(&said.text, &said.files, &[]), [words(&said.text), file(RED, 0x11), file(BLUE, 0x22)]);
}

#[test]
fn a_chip_of_a_third_picture_of_the_same_name_that_is_not_among_the_files_is_left_out_and_takes_nobodys_place() {
    let mut field = Field::default();
    field.typed(0, "a  b  c  d");
    field.chip(2, RED);
    field.chip(17, STRAY);
    field.chip(32, BLUE);
    assert_eq!(field.text, "a [Attachment] b [Attachment] c [Attachment] d");
    let said = field.said(&paths(&[BLUE, RED]));
    assert_eq!(said.text, "a [Attachment 1] b  c [Attachment 2] d", "the chip of the picture that is not there is left out of the words");
    assert_eq!(said.files, paths(&[RED, BLUE]), "and neither of the two that are there is taken for it");
    assert_eq!(
        Agent::new().says_in_order(&said.text, &said.files),
        [words("a "), file(RED, 0x11), words(" b  c "), file(BLUE, 0x22), words(" d")]
    );
}
