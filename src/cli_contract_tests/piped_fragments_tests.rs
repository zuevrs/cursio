//! The text that `cursio send PANE -` takes from standard input when the program that pipes it writes it in pieces: a text of many lines, in UTF-8 (Cyrillic, Japanese, an emoji, a family that is
//! joined, a letter with its accent as a character of its own) and with CR LF between its lines, as a program of Windows writes it, cut where a writer cuts it: after each byte, in the middle of
//! a letter, between the CR and the LF, and the mark of UTF-8 that Windows PowerShell puts in front. What is typed is the text that was written, and a text that is cut off in the middle of a letter
//! is no text and is told so.

use crate::control::piped_text;
use std::io::{Read, Write as _};
use std::time::Duration;

/// The text, as a person writes a prompt of many lines, with a blank line and a line that has blanks at its end.
const LINES: &str = "первая строка\r\n\r\nвторая строка с эмодзи 😀 и семьёй 👨\u{200d}👩\u{200d}👧  \r\nこんにちは €5 e\u{301}\r\n";

/// What `piped_text` makes of `LINES`: the line ends at its end are not typed, the ones between lines are kept (the server types each as one Return), the blanks stay.
fn typed() -> String {
    LINES.trim_end_matches(['\r', '\n']).to_string()
}

/// A reader that gives its pieces one by one, each read the rest of its piece or less, and is then at its end.
struct Pieces(std::collections::VecDeque<Vec<u8>>);

impl Pieces {
    /// `bytes` cut before each place in `cuts` (they are in order).
    fn cut(bytes: &[u8], cuts: &[usize]) -> Pieces {
        let mut pieces = std::collections::VecDeque::new();
        let mut from = 0;
        for &at in cuts.iter().chain(std::iter::once(&bytes.len())) {
            if at > from {
                pieces.push_back(bytes[from..at].to_vec());
                from = at;
            }
        }
        Pieces(pieces)
    }
}

impl Read for Pieces {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let Some(mut piece) = self.0.pop_front() else { return Ok(0) };
        let count = into.len().min(piece.len());
        into[..count].copy_from_slice(&piece[..count]);
        if count < piece.len() {
            piece.drain(..count);
            self.0.push_front(piece);
        }
        Ok(count)
    }
}

/// The places in `text` that are in the middle of a letter, and the ones between a CR and an LF.
fn awkward_places(text: &[u8]) -> Vec<usize> {
    (1..text.len()).filter(|&at| is_inside_a_letter(text, at) || (text[at - 1] == b'\r' && text[at] == b'\n')).collect()
}

/// Whether the byte at `at` is one that follows the first of its letter.
fn is_inside_a_letter(text: &[u8], at: usize) -> bool {
    text[at] & 0xC0 == 0x80
}

/// A real pipe that the pieces are written into one after the other, with a pause between them so that each is read as it comes; it is closed after the last.
fn pipe_of(pieces: Vec<Vec<u8>>) -> std::io::PipeReader {
    let (reader, mut writer) = std::io::pipe().expect("a pipe");
    std::thread::spawn(move || {
        for piece in pieces {
            if writer.write_all(&piece).and_then(|()| writer.flush()).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    });
    reader
}

fn pieces_of(bytes: &[u8], cuts: &[usize]) -> Vec<Vec<u8>> {
    Pieces::cut(bytes, cuts).0.into_iter().collect()
}

#[test]
fn a_text_of_many_lines_that_is_cut_anywhere_is_the_text_that_was_written() {
    let bytes = LINES.as_bytes();
    for at in 0..=bytes.len() {
        assert_eq!(piped_text(Pieces::cut(bytes, &[at])), Ok(typed()), "cut at {at}");
    }
    let every_byte: Vec<usize> = (1..bytes.len()).collect();
    assert_eq!(piped_text(Pieces::cut(bytes, &every_byte)), Ok(typed()), "a byte at a time");
}

#[test]
fn a_text_that_a_pipe_gives_in_pieces_that_stop_inside_a_letter_is_the_text_that_was_written() {
    let bytes = LINES.as_bytes();
    let cuts = awkward_places(bytes);
    assert!(cuts.len() > 30, "the text has places to cut in: {}", cuts.len());
    assert_eq!(piped_text(pipe_of(pieces_of(bytes, &cuts))), Ok(typed()));
}

#[test]
fn what_is_piped_is_typed_as_the_lines_that_it_has_each_one_a_return_and_the_letters_as_they_were() {
    let text = piped_text(Pieces::cut(LINES.as_bytes(), &[7, 20, 21])).expect("text");
    assert_eq!(crate::server::said_text(&text), "первая строка\r\rвторая строка с эмодзи 😀 и семьёй 👨\u{200d}👩\u{200d}👧  \rこんにちは €5 e\u{301}");
}

#[test]
fn the_mark_that_windows_powershell_puts_in_front_is_taken_off_where_it_is_written_however_it_is_cut() {
    let marked = [&[0xEF_u8, 0xBB, 0xBF][..], LINES.as_bytes()].concat();
    let wanted = if cfg!(windows) { typed() } else { format!("\u{feff}{}", typed()) };
    for cuts in [vec![1], vec![2], vec![3], vec![1, 2], vec![1, 2, 3, 5], (1..16).collect()] {
        assert_eq!(piped_text(Pieces::cut(&marked, &cuts)), Ok(wanted.clone()), "cut after {cuts:?}");
    }
    assert_eq!(piped_text(pipe_of(pieces_of(&marked, &[1, 2, 3]))), Ok(wanted));
}

#[test]
fn a_text_that_ends_in_the_middle_of_a_letter_is_no_text_and_is_told_so_and_not_typed_as_far_as_it_went() {
    let told = Err("cannot read what was piped in: it is not text that Cursio can read".to_string());
    let bytes = LINES.as_bytes();
    for at in (1..bytes.len()).filter(|&at| is_inside_a_letter(bytes, at)) {
        assert_eq!(piped_text(&bytes[..at]), told, "ends at {at}");
        assert_eq!(piped_text(Pieces::cut(&bytes[..at], &[at / 2])), told, "in pieces, ends at {at}");
    }
    // A pipe that is closed by its writer at that place says the same.
    let at = bytes.iter().position(|&byte| byte == 0xF0).expect("a letter of four bytes") + 2;
    assert_eq!(piped_text(pipe_of(vec![bytes[..at].to_vec()])), told);
}
