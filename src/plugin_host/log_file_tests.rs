//! The log that a plugin's process leaves in `log.txt`: read as the text that it can be, and cut to its bound at the edge of a whole line, or of
//! a whole letter where one line is longer than what stays. The program that wrote it is the plugin's, and a plugin is not trusted with the
//! file that a person looks into to see why it stopped.

use super::*;
use crate::testkit::scratch::Scratch;

fn data_folder(name: &str) -> Scratch {
    let data = Scratch::new(name);
    data.create();
    data
}

#[test]
fn a_log_with_a_byte_that_is_not_text_is_read_for_the_rest_of_it() {
    let data = data_folder("plugin-log-bytes");
    let path = plugin_log_path(&data, "demo");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // One byte of a program that writes in the code page of its console, between lines of text.
    std::fs::write(&path, b"first line\nsecond \xFF line\nlast line\n").unwrap();

    let read = read_plugin_log(&data, "demo", 50);
    assert!(read.contains("first line") && read.contains("last line"), "the rest of the log is read: {read:?}");
    assert!(read.contains("second") && read.contains('\u{FFFD}'), "the byte is a mark where it stood: {read:?}");
    assert_eq!(read_plugin_log(&data, "demo", 1), "last line\n", "the last lines are asked for as before");
    assert!(read_plugin_log(&data, "demo", 0).contains('\u{FFFD}'), "and so is the whole log");
}

#[test]
fn a_line_that_is_longer_than_the_log_keeps_its_end_from_a_whole_letter() {
    let data = data_folder("plugin-log-long");
    append_plugin_log(&data, "demo", "an old line");
    // One line of families of emoji (a cluster of five chars and 18 bytes) that is more than the bound by itself: no line end is in what can be kept
    // of it, and a cut at a byte falls inside a family.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    append_plugin_log(&data, "demo", &family.repeat(MAX_LOG_BYTES / family.len() + 100));

    let bytes = std::fs::read(plugin_log_path(&data, "demo")).unwrap();
    let kept = String::from_utf8(bytes).expect("the log is text still: no letter of it is torn");
    assert!(kept.len() <= MAX_LOG_BYTES * 3 / 4, "it is cut to what is kept when the bound is passed: {} bytes", kept.len());
    assert!(kept.starts_with('\u{1F468}') && kept.ends_with("\u{1F467}\n"), "the end of the newest line is what stays, from the first whole family");
    assert_eq!(kept.trim_end().chars().count() % 5, 0, "no family is torn in two");
}

#[test]
fn a_log_that_is_over_its_bound_keeps_the_whole_lines_that_end_it() {
    let data = data_folder("plugin-log-lines");
    let path = plugin_log_path(&data, "demo");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let line = |n: usize| format!("line {n:05} {}\n", "x".repeat(90));
    let old: String = (0..2800).map(line).collect();
    assert!(old.len() > MAX_LOG_BYTES, "the log is already over its bound");
    std::fs::write(&path, &old).unwrap();

    append_plugin_log(&data, "demo", "newest line");
    let kept = std::fs::read_to_string(&path).unwrap();
    assert!(kept.len() <= MAX_LOG_BYTES * 3 / 4, "{} bytes", kept.len());
    assert!(kept.ends_with(&format!("{}newest line\n", line(2799))), "the last lines are the newest, whole");
    assert!(kept.starts_with("line ") && kept.lines().all(|each| each == "newest line" || each.len() == line(0).len() - 1), "every line that stays is whole");
}
