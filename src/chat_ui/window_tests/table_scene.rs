//! The scene of a recording in which the content of the Thread jumped and blinked: an agent at work, the reader a little above the end (the way back to the latest is up), an answer with a
//! table of three columns and eleven rows said a few words at a time and a paragraph after it, the line of the work beating, the chip of the files of the turn over the field, and the pointer
//! resting over the table. The scene is drawn a frame at a time, as a screen of 60 Hz draws it, and read by the detector (`flash_frames`).
//!
//! One input is changed at a time, so that a run says which of them makes the detector say a row jumped, blinked or was laid out twice: the pointer over the table and lower, the paragraph after
//! the table, the last row of the table, the chip. The cache notice is no input: it is not drawn while the agent works (`ChatView::cache_strip`). The line of his message pinned at the top is
//! not one to choose either, it is there or not by where the reader is, and each run says in how many frames it was.
//!
//! The detector reads where the rows were laid out and how clear they were. It does not see what was painted of them (a row that stands where it stood and is cut at the foot, or whole), which is
//! why the foot has its own tests (`thread_foot`). What these pin is the part that is logic: the rows stand in the same places whether the pointer is over them or not.

use super::follow_and_line::began;
use super::no_flash_scenes::{PANE, Stage};
use super::scroll_scan::finished;
use super::*;
use crate::chat::Detail;
use crate::chat_ui::flash_frames::{Frame, find, row_key};
use std::collections::BTreeMap;

/// How many rows the table has under its heading line.
const ROWS: usize = 11;

/// Where the pointer rests while the observed frames go by, as the share of the list's height from its top: over the middle of the table, lower, and at the foot of the list.
const SPOTS: [f32; 3] = [0.45, 0.80, 0.93];

/// What an input does in the observed frames. Each is one thing of the recording.
#[derive(Clone, Copy, Debug)]
struct Inputs {
    /// The pointer rests over the table, then lower, then at the foot of the list.
    pointer: bool,
    /// The paragraph after the table comes, a few words at a time.
    paragraph: bool,
    /// The last row of the table comes in the observed frames and not before them.
    last_row: bool,
    /// Two edits of the turn were told, so that the chip of the files stands over the field.
    chip: bool,
}

const NOTHING: Inputs = Inputs { pointer: false, paragraph: false, last_row: false, chip: false };

/// The heading line of the table and the line under it.
const HEAD: &str = "| Folder | Size | What fills it |\n|--------|------|---------------|\n";

/// The rows `from` to `to` of the table, a line each.
fn rows(from: usize, to: usize) -> String {
    let fills = ["builds that were never cleaned", "logs of every run", "downloads kept for a second look", "models that were fetched once"];
    (from..to).map(|n| format!("| ~/.cache/tool{n} | {}.{} GB | {} |\n", 1 + n % 7, n % 10, fills[n % 4])).collect()
}

/// The paragraph after the table, in the three parts in which the observed frames bring it. The first begins with the blank line that ends the table.
const PARAGRAPH: [&str; 3] = [
    "\nThe largest of them is the cache of the build tool, which fills again every day ",
    "and so is worth cleaning on a schedule and not by hand once in a while, because a cache that is cleaned by hand ",
    "is cleaned the day the disk is full and never before it.\n",
];

/// An edit that the agent made, told as it began and as it ended: the files of the turn are counted from these.
fn edit(stage: &mut Stage, cx: &mut TestAppContext, id: &str, path: &str) {
    let title = format!("Edit {path}");
    stage.tell(cx, &[began(id, &title, "edit")]);
    stage.frames(cx, 3);
    stage.tell(cx, &[Event::ToolEnded { id: id.into(), title, ok: true, details: vec![Detail::File(path.into()), Detail::Added("let kept = true;".into())], stopped: false }]);
    stage.frames(cx, 4);
}

/// The Thread of the recording, up to the frame from which it is observed: what is told, the table as far as `inputs` says it came, and the reader a little up from the end. The number is
/// the first observed frame.
fn scene(cx: &mut TestAppContext, inputs: Inputs) -> (Stage, usize) {
    let mut stage = Stage::open(cx, finished(3), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Which folders eat my disk?", false);
    stage.frames(cx, 8);
    stage.tell(cx, &[Event::Working { doing: None, secs: 0 }]);
    stage.frames(cx, 10);
    if inputs.chip {
        edit(&mut stage, cx, "e1", "src/cache.rs");
        edit(&mut stage, cx, "e2", "src/disk.rs");
    }
    let answer = format!("I looked at the folders that grow fastest.\n\n{HEAD}{}", rows(0, ROWS - usize::from(inputs.last_row)));
    stage.stream(cx, &answer, 71, true);
    stage.frames(cx, 12);
    for _ in 0..3 {
        stage.wheel(cx, 50.0);
    }
    stage.frames(cx, 12);
    let from = stage.rec.frames.len();
    for (part, spot) in SPOTS.into_iter().enumerate() {
        if inputs.pointer {
            let (x, y, w, h, ..) = crate::probe::drawn_of("chat-transcript").expect("the list was drawn");
            stage.point(cx, (x + w / 2.0, y + h * spot));
        }
        let mut said = String::new();
        if part == 0 && inputs.last_row {
            said.push_str(&rows(ROWS - 1, ROWS));
        }
        if inputs.paragraph {
            said.push_str(PARAGRAPH[part]);
        }
        if !said.is_empty() {
            stage.stream(cx, &said, 72 + part as u64, false);
        }
        // Every part ends in frames of its own, said or not, so that each run has as many frames to read as the others.
        stage.frames(cx, 25);
    }
    (stage, from)
}

/// What the detector says of the observed frames, by kind, and in how many of them the line of his message was pinned at the top.
fn said(stage: &Stage, from: usize) -> String {
    let frames = &stage.rec.frames[from..];
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let found = find(frames);
    for one in &found {
        *counts.entry(one.kind.word()).or_default() += 1;
    }
    let pinned = frames.iter().filter(|frame| frame.places.contains_key("chat-sticky-prompt")).count();
    let up = frames.iter().filter(|frame| frame.places.contains_key("chat-latest")).count();
    let first: Vec<String> = found.iter().take(6).map(|one| format!("frame {} {} of {}: {}", one.frame, one.kind.word(), one.element, one.why)).collect();
    format!("{} frames, the way back up in {up}, the pinned line in {pinned}, findings {counts:?}\n{}", frames.len(), first.join("\n"))
}

/// One run, said in the words of the table in `cause`: the detector counts for one input alone.
fn measure(cx: &mut TestAppContext, name: &str, inputs: Inputs) {
    let (stage, from) = scene(cx, inputs);
    let frames = stage.rec.frames.len() - from;
    eprintln!("table scene, {name} ({inputs:?}): {}", said(&stage, from));
    assert!(frames >= 60, "{name}: the scene drew {frames} frames, to be read it needs 60");
}

#[gpui_kit::test]
fn the_table_scene_with_no_input_of_the_recording_says_what_it_shows(cx: &mut TestAppContext) {
    measure(cx, "nothing", NOTHING);
}

#[gpui_kit::test]
fn the_table_scene_with_the_pointer_over_the_table_says_what_it_shows(cx: &mut TestAppContext) {
    measure(cx, "the pointer", Inputs { pointer: true, ..NOTHING });
}

#[gpui_kit::test]
fn the_table_scene_with_the_paragraph_after_the_table_says_what_it_shows(cx: &mut TestAppContext) {
    measure(cx, "the paragraph", Inputs { paragraph: true, ..NOTHING });
}

#[gpui_kit::test]
fn the_table_scene_with_the_last_row_of_the_table_coming_says_what_it_shows(cx: &mut TestAppContext) {
    measure(cx, "the last row", Inputs { last_row: true, ..NOTHING });
}

#[gpui_kit::test]
fn the_table_scene_with_the_chip_of_the_files_says_what_it_shows(cx: &mut TestAppContext) {
    measure(cx, "the chip", Inputs { chip: true, ..NOTHING });
}

/// The places of the rows of a frame, and the height of the list's content: what the pointer must not change.
fn rows_of(frame: &Frame) -> (Vec<(String, [f32; 4])>, Option<f32>) {
    let rows = frame.places.iter().filter(|(name, _)| row_key(name).is_some()).map(|(name, place)| (name.clone(), [place.x, place.y, place.w, place.h])).collect();
    (rows, frame.list.map(|list| list.content))
}

/// Where two frames put the rows differently, as a line for a message; none where they stand in the same places.
fn differ(before: &Frame, after: &Frame) -> Option<String> {
    let (was, now) = (rows_of(before), rows_of(after));
    if was.0.len() != now.0.len() {
        return Some(format!("{} rows were laid out, then {}", was.0.len(), now.0.len()));
    }
    for ((name, a), (_, b)) in was.0.iter().zip(&now.0) {
        if a.iter().zip(b).any(|(a, b)| (a - b).abs() > 0.25) {
            return Some(format!("{name} stood at {a:?} and now stands at {b:?}"));
        }
    }
    match was.1.zip(now.1) {
        Some((a, b)) if (a - b).abs() > 0.25 => Some(format!("the content of the list was {a} points and is {b}")),
        _ => None,
    }
}

#[gpui_kit::test]
fn the_rows_of_a_thread_at_rest_stand_in_the_same_places_wherever_the_pointer_is_over_them(cx: &mut TestAppContext) {
    let (mut stage, _) = scene(cx, Inputs { paragraph: true, chip: true, ..NOTHING });
    // What was said has been said, and the answer that was paced has come to its end: nothing is told from here on, the frames that follow are the same words.
    stage.frames(cx, 300);
    let (x, y, w, h, ..) = crate::probe::drawn_of("chat-transcript").expect("the list was drawn");
    let rest = stage.rec.frames.last().cloned().expect("frames were drawn");
    assert!(rest.places.keys().any(|name| row_key(name).is_some()), "the rows of the Thread were drawn");
    // The same words in two frames in a row are the same places: if they are not, the pointer is not what this finds.
    stage.frames(cx, 1);
    if let Some(moved) = differ(&rest, stage.rec.frames.last().expect("frames were drawn")) {
        panic!("with the same words and the pointer away the rows moved between two frames: {moved}");
    }
    for spot in SPOTS.into_iter().chain([0.05, 0.98]) {
        stage.point(cx, (x + w / 2.0, y + h * spot));
        stage.frames(cx, 4);
        let now = stage.rec.frames.last().expect("frames were drawn");
        if let Some(moved) = differ(&rest, now) {
            panic!("with the pointer at {spot} of the list's height the rows were not where they stood with the pointer away: {moved}");
        }
    }
    // Away again, at the corner of the window: the rows are where they began.
    stage.point(cx, (2.0, 2.0));
    stage.frames(cx, 4);
    let now = stage.rec.frames.last().expect("frames were drawn");
    if let Some(moved) = differ(&rest, now) {
        panic!("with the pointer away again the rows were not where they began: {moved}");
    }
}
