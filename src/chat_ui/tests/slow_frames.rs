//! The record of the frames that were slow while a Thread scrolled (`slow_frames`): which frame is told, what its line holds (numbers and the words of a table, never a word of the
//! Thread), how many lines the file keeps, and what a row of an answer or a call is called. What a window does with it is `window_tests/slow_frames_told.rs`.

use crate::acp::Detail;
use crate::chat_ui::code_blocks::SharedBlock;
use crate::chat_ui::scroll_jumps::Record;
use crate::chat_ui::slow_frames::{Clocks, KINDS, SLOW, Slow, Watch, answer_kind, is_diff, line_of};
use gpui_kit::ElementId;
use std::time::{Duration, Instant};

/// The clocks `ms` milliseconds after `start`, with the thread's CPU time at `cpu`.
fn at(start: Instant, ms: f64, cpu: f64) -> Clocks {
    Clocks { wall: start + Duration::from_secs_f64(ms / 1000.0), cpu }
}

/// A frame that a hand moved, which began at `start` and was asked for the rows 0 to `rows` (three of them in view), and ended `ms` milliseconds later.
fn frame(watch: &mut Watch, start: Instant, ms: f64, rows: usize, armed: bool) -> Option<Slow> {
    watch.begin(at(start, 0.0, 100.0));
    if armed {
        assert!(watch.arm(&ElementId::from("chat-list"), &(2..5), false), "a list that a hand moved arms a frame that has begun");
    }
    for row in 0..rows {
        watch.note(row);
    }
    watch.end(at(start, ms, 100.0 + ms * 0.9))
}

#[test]
fn a_frame_that_a_hand_moved_and_took_more_than_32_ms_is_told_and_a_faster_one_is_not() {
    let (mut watch, start) = (Watch::default(), Instant::now());
    let slow = frame(&mut watch, start, 41.7, 12, true).expect("a frame of 41.7 ms is slow");
    assert!((slow.wall_ms - 41.7).abs() < 0.01 && (slow.cpu_ms - 37.53).abs() < 0.01, "the wall and the CPU time of the frame: {} {}", slow.wall_ms, slow.cpu_ms);
    assert_eq!((slow.built.len(), slow.sight.clone(), slow.covered, slow.list.as_str()), (12, 2..5, false, "chat-list"));
    assert!(frame(&mut watch, start, 8.0, 12, true).is_none(), "a frame of 8 ms is not told");
    // A frame of exactly the least is not told: it is told when it takes MORE.
    watch.begin(Clocks { wall: start, cpu: 0.0 });
    assert!(watch.arm(&ElementId::from("chat-list"), &(0..1), false));
    assert!(watch.end(Clocks { wall: start + SLOW, cpu: 30.0 }).is_none());
    watch.begin(Clocks { wall: start, cpu: 0.0 });
    assert!(watch.arm(&ElementId::from("chat-list"), &(0..1), false));
    assert!(watch.end(Clocks { wall: start + SLOW + Duration::from_micros(500), cpu: 30.0 }).is_some(), "half a millisecond more is");
}

#[test]
fn a_slow_frame_that_no_hand_moved_is_not_told_and_a_frame_that_never_began_is_not_either() {
    let (mut watch, start) = (Watch::default(), Instant::now());
    assert!(frame(&mut watch, start, 90.0, 12, false).is_none(), "nothing scrolls: a slow frame of a list that stands still is not this record's");
    // A list drawn on its own (a test, a frame that no window began) has no clock to be late by.
    let mut alone = Watch::default();
    assert!(!alone.arm(&ElementId::from("chat-list"), &(0..1), false), "no frame has begun");
    assert!(alone.end(at(start, 90.0, 0.0)).is_none());
}

#[test]
fn a_frame_is_looked_at_once_and_the_next_frame_begins_with_none_of_the_rows_of_the_last() {
    let (mut watch, start) = (Watch::default(), Instant::now());
    watch.begin(at(start, 0.0, 0.0));
    assert!(watch.arm(&ElementId::from("chat-list"), &(0..3), true));
    assert!(!watch.arm(&ElementId::from("chat-side-list"), &(0..3), true), "a frame is armed by the first list that a hand moved");
    (0..9).for_each(|row| watch.note(row));
    let slow = watch.end(at(start, 50.0, 40.0)).expect("slow");
    assert!(slow.covered && slow.built.len() == 9, "a window that was covered says so, and the nine rows that the frame asked for are the line's");
    assert!(watch.end(at(start, 99.0, 0.0)).is_none(), "its end is looked at once");
    watch.begin(at(start, 100.0, 0.0));
    watch.note(4);
    assert!(watch.arm(&ElementId::from("chat-list"), &(0..3), false));
    watch.note(5);
    assert_eq!(watch.end(at(start, 150.0, 0.0)).expect("slow").built, vec![5], "the rows of the frame before are let go, and a row asked for before the frame is armed is not noted");
}

#[test]
fn a_frame_begins_with_the_wall_clock_alone_and_the_cpu_clock_is_put_back_to_where_it_began_by_the_wall_time_that_has_gone() {
    let (mut watch, start) = (Watch::default(), Instant::now());
    // `began` reads one clock; the CPU time of the beginning is not known until a list that a hand moved is drawn.
    watch.begin(Clocks { wall: start, cpu: f64::NAN });
    assert!(watch.arm(&ElementId::from("chat-list"), &(0..3), false));
    // The list is drawn 4 ms into the frame, and the thread has used 504 ms of CPU: it began at 500, the thread having run all the while.
    watch.cpu_at_begin(at(start, 4.0, 504.0));
    // A second list (or the same one drawn again) does not move it.
    watch.cpu_at_begin(at(start, 20.0, 520.0));
    let slow = watch.end(at(start, 50.0, 545.0)).expect("slow");
    assert!((slow.cpu_ms - 45.0).abs() < 1e-6, "the frame used 45 ms of CPU of its 50: {}", slow.cpu_ms);
    // A frame that was begun with its CPU time keeps it.
    watch.begin(at(start, 0.0, 100.0));
    assert!(watch.arm(&ElementId::from("chat-list"), &(0..3), false));
    watch.cpu_at_begin(at(start, 4.0, 900.0));
    assert!((watch.end(at(start, 50.0, 130.0)).expect("slow").cpu_ms - 30.0).abs() < 1e-6);
}

#[test]
fn the_line_is_numbers_and_the_words_of_the_table_and_counts_the_rows_of_each_kind() {
    let (mut watch, start) = (Watch::default(), Instant::now());
    let slow = frame(&mut watch, start, 63.27, 10, true).expect("slow");
    // Rows 0 to 3 are answers, 4 and 5 a table, 6 a block of code, 7 a message of his, and 8 a word that no table has (a row is `other` then).
    let word = |row: usize| ["answer", "answer", "answer", "answer", "table", "table", "code", "user", "an invented word", "answer"][row];
    let line = line_of(&slow, &word, 1_763_422_045_123, Some(3.456));
    let json: serde_json::Value = serde_json::from_str(&line).unwrap_or_else(|why| panic!("the line is one JSON object ({why}): {line}"));
    assert_eq!(json["t"], 1_763_422_045_123_u64);
    assert_eq!(json["list"], "chat-list");
    assert_eq!((json["wall_ms"].as_f64(), json["cpu_ms"].as_f64()), (Some(63.3), Some(56.9)), "{line}");
    assert_eq!((json["built"].as_u64(), json["sight"].as_u64()), (Some(10), Some(3)), "ten rows were asked for and three of them (2, 3 and 4) were in view: {line}");
    assert_eq!(json["rows"], serde_json::json!({ "answer": 5, "table": 2, "code": 1, "user": 1, "other": 1 }), "{line}");
    assert_eq!((json["load"].as_f64(), json["covered"].as_bool()), (Some(3.46), Some(false)), "{line}");
    // Every key that a line has, and every word in it that is a word, is the table's: nothing of what the Thread says is in it.
    let mut keys: Vec<&str> = json.as_object().expect("an object").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["built", "covered", "cpu_ms", "list", "load", "rows", "sight", "t", "wall_ms"], "{line}");
    assert!(json["rows"].as_object().expect("an object").keys().all(|kind| KINDS.contains(&kind.as_str())), "{line}");
    // Where the system does not say the load, the line does not either.
    let without = line_of(&slow, &word, 1, None);
    assert!(!without.contains("load") && serde_json::from_str::<serde_json::Value>(&without).is_ok(), "{without}");
    // A name of a list that has a quote in it cannot break the line.
    let odd = Slow { list: "a\"b\\c\n".into(), ..slow };
    assert!(serde_json::from_str::<serde_json::Value>(&line_of(&odd, &word, 1, None)).is_ok());
}

#[test]
fn the_file_never_holds_more_than_two_hundred_lines_and_the_older_half_goes_first() {
    let path = std::env::temp_dir().join(format!("cursio-slow-frames-{}.jsonl", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut record = Record::new(path.clone());
    for n in 0..450 {
        record.add_line(format!("{{\"t\":{n}}}"));
        record.flush(Instant::now(), true);
        let held = std::fs::read_to_string(&path).expect("the file is written").lines().count();
        assert!(held <= 200, "after {} lines the file holds {held}", n + 1);
    }
    let text = std::fs::read_to_string(&path).expect("the file is written");
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.len() > 100, "the older half goes and the newer half stays: {} lines", lines.len());
    assert_eq!(lines.last(), Some(&"{\"t\":449}"), "the newest line is the last");
    assert!(!lines.contains(&"{\"t\":0}"), "the oldest is gone");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_table_is_a_table_and_a_block_of_code_is_code_for_the_row_that_holds_it() {
    let table: SharedBlock = SharedBlock::Prose("| name | size |\n|---|---|\n| a | 1 |\n| b | 2 |".into());
    let bare: SharedBlock = SharedBlock::Prose("name | size\n--- | ---\na | 1".into());
    let prose: SharedBlock = SharedBlock::Prose("A line with a | in it, and another line.\n\nAnd a second paragraph about a | b | c.".into());
    let fenced: SharedBlock = SharedBlock::Prose("```\n| name | size |\n|---|---|\n| a | 1 |\n```".into());
    let code = SharedBlock::Code { lang: "rust".into(), code: "fn main() {}".into() };
    assert_eq!(answer_kind(std::slice::from_ref(&table), Some(0)), "table");
    assert_eq!(answer_kind(std::slice::from_ref(&bare), Some(0)), "table", "a table with no pipe at the start of its rows is one as well");
    assert_eq!(answer_kind(std::slice::from_ref(&prose), Some(0)), "answer", "a pipe in a sentence is no table");
    assert_eq!(answer_kind(std::slice::from_ref(&fenced), Some(0)), "answer", "the lines of a table that stand in a fence are the words of a block of code, and no table");
    assert_eq!(answer_kind(std::slice::from_ref(&code), Some(0)), "code");
    // A row that holds one block of a long answer says that block's kind; a short answer, which is one row, says the dearest of what it holds.
    let blocks = [prose.clone(), table.clone(), code.clone()];
    assert_eq!([0, 1, 2].map(|part| answer_kind(&blocks, Some(part))), ["answer", "table", "code"]);
    assert_eq!(answer_kind(&blocks, None), "table");
    assert_eq!(answer_kind(&[prose.clone(), code.clone()], None), "code");
    assert_eq!(answer_kind(&[prose.clone(), SharedBlock::Rule], None), "answer");
    let fold = SharedBlock::Fold { summary: "more".into(), open: true, body: std::sync::Arc::from(vec![code.clone()]) };
    assert_eq!(answer_kind(&[fold], None), "code", "what stands in a fold is what the row costs");
    assert_eq!(answer_kind(&[], None), "answer");
}

#[test]
fn a_call_that_put_lines_into_a_file_or_took_them_out_is_a_diff_and_what_a_command_printed_is_not() {
    assert!(is_diff(&[Detail::File("src/a.rs".into()), Detail::Same("fn a() {".into()), Detail::Removed("1".into()), Detail::Added("2".into())]));
    assert!(is_diff(&[Detail::Added("only a line put in".into())]));
    assert!(!is_diff(&[Detail::Output("line".into()), Detail::Exit(1)]));
    assert!(!is_diff(&[Detail::File("src/a.rs".into()), Detail::Same("fn a() {".into())]), "a line that is the same on both sides changed nothing");
    assert!(!is_diff(&[]));
}

#[test]
fn a_table_is_found_where_the_parser_finds_one_and_nowhere_else() {
    use crate::chat_ui::table_rows::has_table;
    assert!(has_table("| a | b |\n|---|---|\n| 1 | 2 |"));
    assert!(has_table("Before it.\n\n| a | b |\n| :-- | --: |\n| 1 | 2 |\n\nAfter it."));
    assert!(has_table("a | b\n--|--\n1 | 2"), "the outer pipes are optional");
    assert!(!has_table("a | b | c in one line, and no delimiter row under it"));
    assert!(!has_table("```\n| a | b |\n|---|---|\n```"), "a fence holds none");
    assert!(!has_table("no pipe in these words\n---\nand a rule above"));
    assert!(!has_table(""));
}
