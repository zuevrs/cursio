//! A letter of more than one byte that two reads of a program's output share (b2685). A pty hands a program's output on in reads that end wherever they end, so a letter of two to four
//! bytes is often cut in two. `vte` 0.15.0 keeps the first part of such a letter itself, and when the next read finishes it and holds, in the first four bytes that it copies, another
//! whole letter and the beginning of a third, it steps over the bytes of all of them but the first (`Parser::advance_partial_utf8`: it returns `valid_bytes - old_bytes` where the arm for a buffer
//! that is all valid returns `c.len_utf8() - old_bytes`), so the `-` of `£-€` was never drawn where the cut was in `£`. `osc::advance` now keeps the first part of a letter itself
//! (at most three bytes) and hands the emulator a letter only whole, so the emulator has no start to keep. The streams of `term_hostile_stream_tests` and `term_hostile_guard_tests` are cut anywhere
//! now; these are the cases of the letters themselves, every cut of each.

use crate::osc::{self, Taps};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Size;

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        4
    }
    fn screen_lines(&self) -> usize {
        4
    }
    fn columns(&self) -> usize {
        40
    }
}

#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _: PtyEvent) {}
}

/// The first row of a terminal that was given `pieces`, one after the other, as a pipe may have cut them. A letter that is two cells wide is one letter of the row: the cell beside it
/// that the terminal keeps for it is no letter.
fn row_of(pieces: &[&[u8]]) -> String {
    let mut term = Term::new(osc::emulator(10, Osc52::OnlyCopy), &Size, Quiet);
    let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
    for piece in pieces {
        osc::advance(&mut parser, &mut term, &mut taps, None, piece);
    }
    let grid = term.grid();
    let spacers = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
    (0..40).map(|column| &grid[Line(0)][Column(column)]).filter(|cell| !cell.flags.intersects(spacers)).map(|cell| cell.c).collect::<String>().trim_end().to_string()
}

/// Every way to cut `bytes` into two pieces and into three (a piece may be empty), and what the terminal draws of each.
fn every_cut(bytes: &[u8]) -> Vec<(Vec<usize>, String)> {
    let mut all = Vec::new();
    for first in 0..=bytes.len() {
        all.push((vec![first], row_of(&[&bytes[..first], &bytes[first..]])));
        for second in first..=bytes.len() {
            all.push((vec![first, second], row_of(&[&bytes[..first], &bytes[first..second], &bytes[second..]])));
        }
    }
    all
}

#[test]
fn a_letter_that_two_reads_share_costs_nothing_wherever_the_cut_is() {
    // Letters of two, three and four bytes, side by side, and one after another with ASCII between them (what `vte` stepped over was the byte after the one that finished the letter).
    for text in ["a£-€b", "£-€", "€-😀x", "😀£€😀", "é-é-é-é", "a£b€c😀d", "日本語-日本語", "££-€€-😀😀"] {
        let whole = row_of(&[text.as_bytes()]);
        assert_eq!(whole, text, "the whole of it is drawn");
        for (cuts, row) in every_cut(text.as_bytes()) {
            assert_eq!(row, text, "{text:?} cut at {cuts:?}");
        }
    }
}

#[test]
fn what_is_no_letter_is_drawn_as_it_was_wherever_the_cut_is() {
    // A lead byte with no continuation, a stray continuation, a letter that is overlong, a surrogate, a letter that is cut short by one that begins, and bytes that are no letter at all: the
    // terminal draws what it draws of the whole, and a cut in the middle of them changes none of it.
    let streams: [&[u8]; 9] = [
        b"a\xe2\x82b",
        b"a\xc2-b",
        b"a\xa3\xa3-b",
        b"a\xe0\x80\x80-b",
        b"a\xed\xa0\x80-b",
        b"a\xf0\x9f\x98-\xf0\x9f\x98\x80b",
        b"a\xe2\x82\xe2\x82\xac-b",
        b"a\xf8\x88\x80\x80\x80-b",
        b"\xff\xfe\xc0\xc1-b",
    ];
    for stream in streams {
        let whole = row_of(&[stream]);
        for (cuts, row) in every_cut(stream) {
            assert_eq!(row, whole, "{} cut at {cuts:?}", crate::testkit::mutate::show(stream));
        }
    }
}

#[test]
fn the_first_part_of_a_letter_waits_for_the_rest_of_it_and_is_drawn_when_it_comes() {
    // A program that stops in the middle of a letter has not drawn it, and draws it when it goes on.
    assert_eq!(row_of(&[b"caf\xc3"]), "caf");
    assert_eq!(row_of(&[b"caf\xc3", b"\xa9 ok"]), "caf\u{e9} ok");
    assert_eq!(row_of(&[b"x\xf0", b"\x9f", b"\x98", b"\x80y"]), "x\u{1f600}y");
    // And what follows the letter that two reads shared is drawn: the `-` that was lost.
    assert_eq!(row_of(&[b"a\xc2", b"\xa3-\xe2\x82\xacb"]), "a\u{a3}-\u{20ac}b");
}

#[test]
fn a_run_of_lead_bytes_is_a_replacement_for_each_of_them_wherever_the_cut_is() {
    // A lead byte with no continuation is held until the next byte says whether it is one (at most three bytes are ever kept, so there is nothing for a program to fill), and a run of them
    // is a replacement for each.
    let mut stream = vec![0xe2_u8; 30];
    stream.push(b'z');
    let want = format!("{}z", "\u{fffd}".repeat(30));
    assert_eq!(row_of(&[&stream]), want);
    for (cuts, row) in every_cut(&stream) {
        assert_eq!(row, want, "cut at {cuts:?}");
    }
}
