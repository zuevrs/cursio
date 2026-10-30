//! A sequence that the program cancels before it ends (b442; T3 Code #25193, where an escape sequence cut off by CAN or SUB left the
//! terminal without its history). The emulator is `alacritty_terminal` 0.26.0 on `vte` 0.15.0; Cursio's own reading of the stream
//! (`osc::advance`) stands in front of it. Each case fills a pane with rows that scroll into its history, feeds a sequence that is
//! cancelled (in one read, and in two), and asks for the same three things: the history is as it was, the text that follows the cancel is
//! printed as text, and what the sequence would have done was not done. A control case first, so that the cases mean something: the
//! same sequences, whole, do what they are for.

use crate::osc::{self, Taps};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term, TermMode};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::sync::{Arc, Mutex};

const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

struct Size;

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        6
    }
    fn screen_lines(&self) -> usize {
        6
    }
    fn columns(&self) -> usize {
        30
    }
}

/// What the emulator told whoever listens: a title, a write to the clipboard, a reply.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<String>>>);

impl EventListener for Heard {
    fn send_event(&self, event: PtyEvent) {
        if matches!(event, PtyEvent::Title(_) | PtyEvent::ResetTitle | PtyEvent::ClipboardStore(..) | PtyEvent::PtyWrite(_)) {
            self.0.lock().unwrap().push(format!("{event:?}"));
        }
    }
}

/// A pane of 30 columns and 6 rows, as the window and the server keep one, that has printed `rows` numbered rows.
struct Pane {
    term: Term<Heard>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    heard: Heard,
}

impl Pane {
    fn with_rows(rows: usize) -> Pane {
        let heard = Heard::default();
        let mut pane = Pane {
            term: Term::new(osc::emulator(1000, Osc52::OnlyCopy), &Size, heard.clone()),
            parser: Processor::new(),
            taps: Taps::default(),
            heard,
        };
        let numbered: String = (1..=rows).map(|n| format!("row {n}\r\n")).collect();
        pane.feed(numbered.as_bytes());
        pane
    }

    fn feed(&mut self, bytes: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, Some(&self.heard), bytes);
    }

    fn history(&self) -> usize {
        self.term.grid().history_size()
    }

    fn row(&self, line: i32) -> String {
        let grid = self.term.grid();
        (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
    }

    /// Every row, from the oldest of the history to the last of the screen.
    fn text(&self) -> String {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0).map(|line| self.row(line)).collect::<Vec<_>>().join("\n")
    }

    /// What was told to a window or a server, taken.
    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.0.lock().unwrap())
    }
}

/// The ways that a program is cut off in the middle of a sequence: what it had written of one, and the byte that ends it (the last), and
/// what the emulator tells a window of it. Nothing, but for the two strings that `vte` 0.15.0 ends at CAN and at SUB as it ends them at BEL,
/// and acts on what it holds (xterm throws them away): the title is set to the words that were written, and the clipboard is written with
/// the payload that was written. That is the crate's own way, and is pinned as it is today, so that a version that mends it breaks the pin
/// on purpose (the rule of `term_hostile_stream_tests`); a mark of a prompt or a frame of a chat is not acted on, for Cursio reads those itself.
fn cut_sequences() -> Vec<(String, Vec<u8>, Option<&'static str>)> {
    let starts: [(&str, &[u8], Option<&str>); 9] = [
        ("a colour with its parameters begun", b"\x1b[31;", None),
        ("the erase of the history begun", b"\x1b[3", None),
        ("the erase of the screen begun", b"\x1b[2", None),
        ("a private mode of the alternate screen begun", b"\x1b[?1049", None),
        ("a cursor move begun", b"\x1b[1;1", None),
        ("a title begun", b"\x1b]0;a title", Some("Title(a title)")),
        ("a mark of a prompt begun", b"\x1b]133;A", None),
        ("a write to the clipboard begun", b"\x1b]52;c;aGVsbG8=", Some("ClipboardStore(Clipboard, hello)")),
        ("a frame of a chat begun", b"\x1b]7700;{\"a\":1", None),
    ];
    let mut cases = Vec::new();
    for (name, start, acts) in starts {
        for (end, byte) in [("CAN", CAN), ("SUB", SUB)] {
            let mut bytes = start.to_vec();
            bytes.push(byte);
            cases.push((format!("{name}, cut by {end}"), bytes, acts));
        }
    }
    cases
}

#[test]
fn the_sequences_that_are_cut_off_do_what_they_are_for_when_they_are_whole() {
    // The control: without it a pane that keeps its history would prove nothing.
    let mut pane = Pane::with_rows(30);
    assert!(pane.history() >= 24, "rows that scrolled off are in the history: {}", pane.history());
    pane.feed(b"\x1b[3J");
    assert_eq!(pane.history(), 0, "the erase of the history, whole, erases it");
    let mut pane = Pane::with_rows(30);
    pane.feed(b"\x1b[2J");
    assert!(pane.history() >= 24, "the erase of the screen leaves the history");
    let mut pane = Pane::with_rows(30);
    pane.feed(b"\x1b[?1049h");
    assert!(pane.term.mode().contains(TermMode::ALT_SCREEN), "the alternate screen, whole, is entered");
    let mut pane = Pane::with_rows(3);
    pane.feed(b"\x1b]0;a title\x07\x1b]52;c;aGVsbG8=\x07");
    let told = pane.told();
    assert!(told.iter().any(|event| event.contains("Title")) && told.iter().any(|event| event.contains("ClipboardStore")), "a title and a clipboard write, whole, are told: {told:?}");
}

#[test]
fn a_sequence_that_the_program_cuts_off_keeps_the_history_and_prints_what_follows_as_text() {
    for (how, cut, acts) in cut_sequences() {
        let mut pane = Pane::with_rows(30);
        let (history, before) = (pane.history(), pane.text());
        pane.feed(&cut);
        pane.feed(b"after\r\n");
        assert!(pane.history() >= history, "{how}: the history was {history} rows and is {}", pane.history());
        let text = pane.text();
        assert!(text.contains("after"), "{how}: what follows is printed: {text:?}");
        for row in before.lines().filter(|row| row.starts_with("row ")) {
            assert!(text.lines().any(|line| line == row), "{how}: {row:?} is gone from {text:?}");
        }
        // What was begun is not done by a character that came later.
        assert!(!pane.term.mode().contains(TermMode::ALT_SCREEN), "{how}: the alternate screen was entered");
        assert_eq!(pane.told(), acts.map(str::to_string).into_iter().collect::<Vec<_>>(), "{how}: what the emulator made of what was cut off");
    }
}

#[test]
fn a_sequence_that_is_cut_off_in_one_read_and_ended_in_the_next_is_cancelled_all_the_same() {
    for (how, cut, acts) in cut_sequences() {
        let mut pane = Pane::with_rows(30);
        let history = pane.history();
        let (head, tail) = cut.split_at(cut.len() - 1);
        pane.feed(head);
        pane.feed(tail);
        pane.feed(b"J after\r\n");
        assert!(pane.history() >= history, "{how}: the history was {history} rows and is {}", pane.history());
        assert!(pane.text().lines().any(|line| line == "J after"), "{how}: {:?}", pane.text());
        assert_eq!(pane.told(), acts.map(str::to_string).into_iter().collect::<Vec<_>>(), "{how}: what the emulator made of what was cut off");
    }
}

#[test]
fn a_cut_off_erase_of_the_history_is_no_erase_and_its_last_letter_is_a_letter() {
    for byte in [CAN, SUB] {
        let mut pane = Pane::with_rows(30);
        let history = pane.history();
        pane.feed(&[0x1b, b'[', b'3', byte, b'J']);
        assert!(pane.history() >= history, "cut by {byte:#x}: {} rows left of {history}", pane.history());
        assert!(pane.text().contains('J'), "{:?}", pane.text());
        // The erase that is meant afterwards still works: a cancel leaves nothing open.
        pane.feed(b"\x1b[3J");
        assert_eq!(pane.history(), 0, "cut by {byte:#x}: the next erase is whole");
    }
}
