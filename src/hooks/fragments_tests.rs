//! Tests only: what a hook is told on standard input when the program that writes it cuts it where it likes. An agent that writes its report from Node or Python writes the pieces that its buffer ends
//! in, a letter of two or four bytes cut in the middle as often as not (Cyrillic, an emoji), and a program of Windows ends its lines with CR LF. A pipe gives what is there when it is read, so the text
//! has to come out of the pieces whole: the same multiline report of UTF-8 cut at every place, given a byte at a time, and written into a real pipe in pieces that stop inside a letter and between
//! the CR and the LF, from a reader that gives the pieces and from the pipe.

use super::*;
use std::collections::VecDeque;
use std::io::Write as _;
use std::time::Duration;

/// A reader that gives its pieces one by one (each read is the rest of the piece that it is at, or less), and is then at its end.
struct Pieces(VecDeque<Vec<u8>>);

impl Pieces {
    /// `bytes` cut after each place in `cuts` (the places of the cuts are bytes that were written, in order).
    fn cut(bytes: &[u8], cuts: &[usize]) -> Pieces {
        let mut pieces = VecDeque::new();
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

impl std::io::Read for Pieces {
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

/// What an agent tells a hook: JSON over many lines with CR LF at their ends, and a letter of each width in it (one, two, three and four bytes), a family of emoji that are joined, and a letter that has
/// its accent as a character of its own. The value, and the text.
fn report() -> (Value, String) {
    let value = serde_json::json!({
        "hook_event_name": "UserPromptSubmit",
        "session_id": "s-1",
        "cwd": r"C:\Users\Иван\проект",
        "prompt": "Привет, мир\nвторая строка 😀 и семья 👨\u{200d}👩\u{200d}👧\nこんにちは €5 e\u{301}",
    });
    let text = serde_json::to_string_pretty(&value).expect("a report").replace('\n', "\r\n") + "\r\n";
    (value, text)
}

/// The places in `text` that are in the middle of a letter, and the ones between a CR and an LF: where a writer that cuts as it likes can cut.
fn awkward_places(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    (1..bytes.len()).filter(|&at| !text.is_char_boundary(at) || (bytes[at - 1] == b'\r' && bytes[at] == b'\n')).collect()
}

/// A real pipe that the pieces are written into one after the other with a pause between them (so that each is read as it is), and that is closed after the last.
fn pipe_of(pieces: Vec<Vec<u8>>, pause: Duration) -> std::io::PipeReader {
    let (reader, mut writer) = std::io::pipe().expect("a pipe");
    std::thread::spawn(move || {
        for piece in pieces {
            if writer.write_all(&piece).and_then(|()| writer.flush()).is_err() {
                return;
            }
            std::thread::sleep(pause);
        }
    });
    reader
}

fn cut_into_pieces(bytes: &[u8], cuts: &[usize]) -> Vec<Vec<u8>> {
    Pieces::cut(bytes, cuts).0.into_iter().collect()
}

/// How long the first byte is waited for: a thread of the hook has to be running to read it, which a busy machine takes its time over.
fn first_byte_wait() -> Duration {
    crate::testkit::slack_for(Duration::from_millis(500))
}

#[test]
fn a_report_that_is_cut_in_two_anywhere_comes_out_as_it_was_written_and_is_the_same_json() {
    let (value, text) = report();
    assert!(!awkward_places(&text).is_empty() && text.contains("\r\n"));
    for at in 0..=text.len() {
        let got = read_report(Pieces::cut(text.as_bytes(), &[at]));
        assert_eq!(got, text, "cut at {at}");
        assert_eq!(serde_json::from_str::<Value>(&got).ok(), Some(value.clone()), "cut at {at}");
    }
}

#[test]
fn a_report_that_is_given_a_byte_at_a_time_comes_out_whole_whether_the_hook_waits_for_its_first_byte_or_not() {
    let (_, text) = report();
    let every_byte: Vec<usize> = (1..text.len()).collect();
    assert_eq!(read_report(Pieces::cut(text.as_bytes(), &every_byte)), text);
    assert_eq!(report_when_it_comes(Pieces::cut(text.as_bytes(), &every_byte), first_byte_wait()).as_deref(), Some(text.as_str()));
    // The first byte and the rest: the first byte is read alone (`report_when_it_comes`), and a letter that it begins is finished by what comes after.
    for at in awkward_places(&text) {
        assert_eq!(report_when_it_comes(Pieces::cut(text.as_bytes(), &[at]), first_byte_wait()).as_deref(), Some(text.as_str()), "cut at {at}");
    }
}

#[test]
fn a_report_written_into_a_real_pipe_in_pieces_that_stop_inside_a_letter_and_between_cr_and_lf_comes_out_whole() {
    let (value, text) = report();
    let cuts = awkward_places(&text);
    assert!(cuts.len() > 40, "the report has places to cut in: {}", cuts.len());
    let pause = Duration::from_millis(3);
    let got = read_report(pipe_of(cut_into_pieces(text.as_bytes(), &cuts), pause));
    assert_eq!(got, text);
    assert_eq!(serde_json::from_str::<Value>(&got).ok(), Some(value));
    // Waiting for the first byte first, as the hook of Windows does: that byte is read alone, and the rest is read as the pieces come.
    let got = report_when_it_comes(pipe_of(cut_into_pieces(text.as_bytes(), &cuts), pause), first_byte_wait());
    assert_eq!(got.as_deref(), Some(text.as_str()));
    // And the whole of it in one write, with the cuts of the pipe's own.
    assert_eq!(read_report(pipe_of(vec![text.clone().into_bytes()], pause)), text);
}

#[test]
fn the_mark_of_a_file_of_utf_8_is_taken_off_where_windows_writes_it_whatever_the_pieces_it_comes_in() {
    let (_, text) = report();
    let marked = [&[0xEF_u8, 0xBB, 0xBF][..], text.as_bytes()].concat();
    // Windows takes the mark off, which is no JSON; a Unix keeps every byte.
    let wanted = if cfg!(windows) { text.clone() } else { format!("\u{feff}{text}") };
    for cuts in [vec![1], vec![2], vec![3], vec![1, 2], vec![1, 2, 3], vec![2, 4], (1..12).collect()] {
        assert_eq!(read_report(Pieces::cut(&marked, &cuts)), wanted, "cut after {cuts:?}");
    }
    assert_eq!(read_report(pipe_of(cut_into_pieces(&marked, &[1, 2]), Duration::from_millis(5))), wanted);
}

#[test]
fn a_report_that_the_limit_cuts_in_the_middle_of_a_letter_ends_with_one_replacement_letter_and_loses_nothing_before_it() {
    let limit = 1 << 20;
    // The emoji stands across the limit: two of its four bytes are inside it.
    let long = format!("{}😀tail", "a".repeat(limit - 2));
    let wanted = format!("{}\u{fffd}", "a".repeat(limit - 2));
    for cuts in [vec![], vec![limit - 1], vec![limit - 2, limit], vec![8192, 8193, limit - 3, limit + 1], (1..40).map(|n| n * 25_000).collect()] {
        assert_eq!(read_report(Pieces::cut(long.as_bytes(), &cuts)), wanted, "cut after {:?}", cuts.iter().take(6).collect::<Vec<_>>());
    }
    // A letter that the limit does not cut is kept whole.
    let fits = format!("{}😀", "a".repeat(limit - 4));
    assert_eq!(read_report(Pieces::cut(fits.as_bytes(), &[limit - 3, limit - 1])), fits);
}
