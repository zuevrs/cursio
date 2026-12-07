//! What the card `Server log` of the About page keeps of the server's log (`about_server_log.rs`): the last lines whole and the oldest first, a key or a token taken out, nothing said of a
//! log that is not there yet, the words for one that cannot be read, and a line cut at the end of a whole cluster. The logic only: the card's look is not pinned.

use crate::settings_ui::about_server_log::{drawn_line, read_log};
use crate::testkit::scratch::Scratch;

#[test]
fn the_card_keeps_the_last_lines_of_the_log_whole_with_the_oldest_first() {
    let dir = Scratch::new("server_log_card_last_lines");
    let path = dir.create().join("server.log");
    let text: String = (1..=300).map(|n| format!("line {n}\n")).collect();
    std::fs::write(&path, text).unwrap();
    let log = read_log(&path, "");
    assert!(log.open && log.failed.is_none() && !log.copied);
    assert_eq!(log.lines.len(), 200, "no more than `Copy` takes");
    assert_eq!(log.lines.first().map(String::as_str), Some("line 101"));
    assert_eq!(log.lines.last().map(String::as_str), Some("line 300"), "the newest line is the last");
}

#[test]
fn a_key_in_the_log_is_taken_out_before_the_card_shows_it_or_copies_it() {
    let dir = Scratch::new("server_log_card_secret");
    let path = dir.create().join("server.log");
    std::fs::write(&path, "started\nAuthorization: Bearer abcdefgh12345678\nlistening\n").unwrap();
    let log = read_log(&path, "");
    assert_eq!(log.lines.len(), 3, "every line is still there");
    assert!(!log.lines.join("\n").contains("abcdefgh12345678"), "{:?}", log.lines);
    assert_eq!((log.lines[0].as_str(), log.lines[2].as_str()), ("started", "listening"), "the lines around it are as they were");
}

#[test]
fn a_log_that_is_not_there_yet_is_a_server_that_wrote_nothing_and_no_fault() {
    let dir = Scratch::new("server_log_card_absent");
    let log = read_log(&dir.create().join("server.log"), "");
    assert!(log.open, "the card is open and says there is nothing");
    assert!(log.lines.is_empty() && log.failed.is_none(), "{log:?}");
}

#[test]
fn a_log_that_cannot_be_read_has_words_and_no_lines() {
    let dir = Scratch::new("server_log_card_unreadable");
    // A folder where the log should be: it can be named but not read as a file.
    let path = dir.create().join("server.log");
    std::fs::create_dir_all(&path).unwrap();
    let log = read_log(&path, "");
    assert!(log.open && log.lines.is_empty(), "{log:?}");
    assert!(log.failed.is_some(), "a failure is told, not shown as an empty log");
}

#[test]
fn a_long_line_is_cut_at_a_whole_cluster_and_marked_and_a_short_one_is_left_alone() {
    assert_eq!(drawn_line("listening on a socket"), "listening on a socket");
    // `e` and its accent are one letter: a cut that fell between them would leave a bare `e` where the person's text has an `\u{e9}`.
    let long = format!("a{}", "e\u{301}".repeat(400));
    let drawn = drawn_line(&long);
    assert!(drawn.ends_with('\u{2026}'), "the cut is marked");
    assert!(drawn.trim_end_matches('\u{2026}').ends_with('\u{301}'), "the cut is at the end of a whole letter");
    assert!(drawn.len() < long.len());
}
