//! A picture of a pane that is put in by pieces (`Sink::restore`, `FEED_PIECE`): the server's picture of a pane that has printed a great deal of Russian is more than one piece, and a piece may end in the middle of
//! a letter of two bytes. `vte` 0.15.0 drops the character that follows a letter that two calls of its parser share, when one whole character and the beginning of another letter come after it (`osc_letters_tests`: the
//! `-` of `£-€`), and in Russian that is the blank between two letters that stand alone (`я в`) or a mark between two words. What a program prints is held back at the first part of a letter by `osc::advance`; the
//! picture was given to the parser in cuts at 64 KB wherever they fell, and a window that was attached to a pane with a long history lost a blank at each cut that fell so, in the rows of the history.
//! The rows of these pictures are 26 letters with a blank after each, so that at every place where a cut can fall in a letter, a blank and the beginning of a letter follow it.

use super::*;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

/// The terminal a sink feeds.
type Shared = Arc<FairMutex<Term<Proxy>>>;

/// A sink of a pane of 80 columns and 24 rows, the terminal it feeds, and the receiver that keeps what it tells the window.
fn sink() -> (Arc<Sink>, Shared, UnboundedReceiver<Incoming>) {
    let (tx, rx) = unbounded();
    let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
    let term = Arc::new(FairMutex::new(Term::new(Config::default(), &GridSize { cols: 80, rows: 24 }, proxy.clone())));
    (Sink::new(term.clone(), proxy), term, rx)
}

/// The text of row `number`: 26 letters of the Russian alphabet, each a word of its own, with a blank between them (51 cells, 77 bytes). Each row begins one letter after the row before, so that a character that
/// is lost shows in the row that it was lost from.
fn row(number: usize) -> String {
    (0..26).map(|column| char::from_u32(0x430 + ((number + column) % 32) as u32).expect("a letter of the alphabet").to_string()).collect::<Vec<_>>().join(" ")
}

/// The text of a row of the terminal (a negative line is the history above the screen).
fn row_text(term: &Term<Proxy>, line: i32) -> String {
    (0..80).map(|column| term.grid()[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
}

/// The rows that the picture makes, oldest first, and the empty row of the screen that the last line end leaves the cursor on.
fn rows_of(term: &Term<Proxy>) -> Vec<String> {
    let grid = term.grid();
    (-(grid.history_size() as i32)..grid.screen_lines() as i32).map(|line| row_text(term, line)).collect()
}

/// A picture as the server sends one: a reset, `shift` carriage returns (they move nothing: the cursor is in the first column, and they are what moves the places where the pieces are cut), and `count` rows with a line
/// end each (79 bytes a row).
fn picture(count: usize, shift: usize) -> Vec<u8> {
    let mut bytes = b"\x1bc".to_vec();
    bytes.extend(std::iter::repeat_n(b'\r', shift));
    for number in 0..count {
        bytes.extend_from_slice(row(number).as_bytes());
        bytes.extend_from_slice(b"\r\n");
    }
    bytes
}

/// How many of the cuts that a picture is cut at, in pieces of `FEED_PIECE` wherever they fall, are in the middle of a letter that a blank and the beginning of another letter follow: the cuts at which the parser
/// drops the blank.
fn cuts_that_drop_a_blank(bytes: &[u8]) -> usize {
    (1..=bytes.len() / FEED_PIECE)
        .map(|piece| piece * FEED_PIECE)
        .filter(|&cut| cut + 2 < bytes.len() && bytes[cut] & 0xC0 == 0x80 && bytes[cut - 1] >= 0xC2 && bytes[cut + 1] == b' ' && bytes[cut + 2] >= 0xC2)
        .count()
}

/// What the terminal holds of a picture of `count` rows, against what it should hold: the rows that are not the text of their number.
fn rows_that_differ(term: &Term<Proxy>, count: usize) -> Vec<(usize, String)> {
    let rows = rows_of(term);
    assert_eq!(rows.len(), (count + 1).max(24), "the history holds every row, and the screen the last of them and the empty row that the cursor is on");
    rows.into_iter().enumerate().take(count).filter(|(number, text)| *text != row(*number)).collect()
}

#[test]
fn a_picture_that_comes_in_pieces_has_every_blank_between_its_letters_wherever_a_piece_ends() {
    // 2,600 rows are 205 KB: three cuts at 64 KB. A carriage return more at the front moves each cut by a byte, so the cuts fall on every place of a row.
    let count = 2_600;
    let mut dropping = 0;
    for shift in 0..6 {
        let bytes = picture(count, shift);
        assert!(bytes.len() > 3 * FEED_PIECE, "{} bytes", bytes.len());
        dropping += cuts_that_drop_a_blank(&bytes);
        let (sink, term, _rx) = sink();
        sink.restore_for_test(80, 24, &bytes);
        let wrong = rows_that_differ(&term.lock(), count);
        assert!(wrong.is_empty(), "shift {shift}: {} of {count} rows lost a character at a piece's end, the first is row {:?}", wrong.len(), wrong.first());
    }
    // The test can fail: at some of these cuts the parser drops the blank when it is given the cut as it falls (the pictures are the ones that a cut of `chunks(FEED_PIECE)` would have spoiled).
    assert!(dropping >= 2, "{dropping} of the cuts are in a letter that a blank follows");
}

#[test]
fn the_pieces_of_a_picture_are_all_of_it_in_order_and_each_ends_where_a_letter_does() {
    for shift in 0..6 {
        let bytes = picture(2_600, shift);
        let pieces: Vec<&[u8]> = pieces_of(&bytes).collect();
        assert_eq!(pieces.concat(), bytes, "shift {shift}: nothing lost, nothing twice");
        assert!(pieces.len() >= 4, "shift {shift}: {} pieces", pieces.len());
        for (at, piece) in pieces.iter().enumerate() {
            assert!(!piece.is_empty() && piece.len() <= FEED_PIECE, "shift {shift}: piece {at} has {} bytes", piece.len());
            if at + 1 < pieces.len() {
                assert_eq!(osc::unfinished_letter(piece), 0, "shift {shift}: piece {at} ends in the middle of a letter");
            }
        }
    }
    // A picture with nothing in it, with a piece in it and with a piece and a byte; and bytes that are all the first byte of a letter, which no cut can go back over to the beginning of one.
    assert_eq!(pieces_of(&[]).count(), 0);
    assert_eq!(pieces_of(&vec![b'a'; FEED_PIECE]).map(<[u8]>::len).collect::<Vec<_>>(), [FEED_PIECE]);
    assert_eq!(pieces_of(&vec![b'a'; FEED_PIECE + 1]).map(<[u8]>::len).collect::<Vec<_>>(), [FEED_PIECE, 1]);
    let leads = vec![0xE2_u8; 3 * FEED_PIECE + 5];
    let pieces: Vec<&[u8]> = pieces_of(&leads).collect();
    assert_eq!(pieces.concat(), leads);
    assert!(pieces.iter().all(|piece| !piece.is_empty() && piece.len() <= FEED_PIECE));
}

#[test]
fn what_a_program_prints_in_the_same_pieces_has_every_blank_too() {
    // The reading of the program's own output holds the first part of a letter itself (`osc::advance`): the same bytes, as one read that `feed` cuts into pieces of 64 KB, and as reads of a size that moves the cuts.
    let count = 2_600;
    for shift in [0, 2, 3] {
        let bytes = picture(count, shift);
        let (whole, whole_term, _rx) = sink();
        whole.feed(&bytes);
        let (cut, cut_term, _rx) = sink();
        for read in bytes.chunks(FEED_PIECE + 1) {
            cut.feed(read);
        }
        for term in [whole_term, cut_term] {
            assert!(rows_that_differ(&term.lock(), count).is_empty(), "shift {shift}");
        }
    }
}

#[test]
fn a_picture_that_is_one_piece_or_less_is_put_in_as_it_is() {
    for count in [0, 1, 30, 800] {
        let bytes = picture(count, 0);
        assert!(bytes.len() <= FEED_PIECE, "{} bytes", bytes.len());
        let (sink, term, _rx) = sink();
        sink.restore_for_test(80, 24, &bytes);
        let term = term.lock();
        for (number, text) in rows_of(&term).iter().enumerate().take(count) {
            assert_eq!(*text, row(number), "{count} rows, row {number}");
        }
    }
}
