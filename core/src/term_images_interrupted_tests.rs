//! Where the string of a picture ends, for the scanner of pictures (`ApcParser`) and for the emulator, when the string is interrupted. A string of an APC (the picture of Kitty) ends at `ESC \` only: a `BEL`
//! in it is a part of it, for the emulator, which keeps what follows in the string. A string of an OSC (the picture of iTerm2) ends at `BEL` or at `ESC \`. Both end at a `CAN`, a `SUB` and at any `ESC`
//! that is not the one of their end, which begins a sequence of its own. If the scanner took a `BEL` for the end of a string of an APC, it would say that a picture was over where the emulator still is
//! in it, and a picture that no `ESC \` ended would be placed, with the cursor moved past it, while the text after it is the data of the string for the emulator. Each test writes out the bytes of its
//! own stream, reads them whole and again cut at each byte and a byte at a time, and compares the scanner with the emulator that reads the same bytes alone.

use super::{ApcParser, ApcState, ImageStore, MAX_APC_PAYLOAD, encode_uncompressed_png};
use crate::osc::Taps;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// The beginning of the string of a picture of Kitty and of one of iTerm2, with a few letters of data.
const KITTY: &[u8] = b"\x1b_Ga=T,f=100,i=1;AAAA";
const ITERM: &[u8] = b"\x1b]1337;File=inline=1:AAAA";

/// What can come in the string of a picture, by its name and its bytes: none of them is the end of a string of an APC but `ESC \`.
const INTERRUPTIONS: [(&str, &[u8]); 8] = [
    ("a BEL", b"\x07"),
    ("a CAN", b"\x18"),
    ("a SUB", b"\x1a"),
    ("a sequence that sets a colour", b"\x1b[31m"),
    ("a reverse index", b"\x1bM"),
    ("the beginning of another APC", b"\x1b_Gi=2;"),
    ("an OSC that a BEL ends", b"\x1b]0;t\x07"),
    ("ST", b"\x1b\\"),
];

struct Size(usize, usize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}

fn new_term() -> Term<VoidListener> {
    Term::new(Config { scrolling_history: 100, ..Config::default() }, &Size(40, 8), VoidListener)
}

/// The rows of the history and of the screen that have letters on them, oldest first.
fn rows_of(term: &Term<VoidListener>) -> Vec<String> {
    let grid = term.grid();
    (grid.topmost_line().0..=grid.bottommost_line().0)
        .map(|line| (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string())
        .filter(|row| !row.is_empty())
        .collect()
}

/// The emulator that reads the bytes alone, with no scanner of pictures before it: the rows that it leaves.
fn alone(bytes: &[u8]) -> Vec<String> {
    let (mut term, mut parser) = (new_term(), Processor::<StdSyncHandler>::new());
    parser.advance(&mut term, bytes);
    rows_of(&term)
}

/// The scanner of pictures and the emulator after it, as the window feeds them.
struct Screen {
    term: Term<VoidListener>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    apc: ApcParser,
    images: ImageStore,
}

impl Screen {
    fn new() -> Screen {
        Screen { term: new_term(), parser: Processor::new(), taps: Taps::default(), apc: ApcParser::default(), images: ImageStore::new() }
    }

    fn read(&mut self, bytes: &[u8]) {
        self.apc.advance(&mut self.parser, &mut self.term, &mut self.taps, &mut self.images, bytes);
    }

    /// Whether the scanner is in the middle of a string, or of the beginning of one.
    fn inside(&self) -> bool {
        !matches!(self.apc.state, ApcState::Ground)
    }

    fn rows(&self) -> Vec<String> {
        rows_of(&self.term)
    }
}

/// The reads that a stream is given in, by their names: whole, in two reads cut at each byte, and a byte at a time.
fn reads_of(stream: &[u8]) -> Vec<(String, Vec<&[u8]>)> {
    let mut all = vec![("whole".to_string(), vec![stream])];
    for at in 1..stream.len() {
        all.push((format!("cut at {at}"), vec![&stream[..at], &stream[at..]]));
    }
    all.push(("a byte at a time".to_string(), stream.chunks(1).collect()));
    all
}

fn none_of(problems: &[String]) {
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

/// The letters of a picture of one pixel, as the data of a string.
fn picture() -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let png = encode_uncompressed_png(1, 1, 6, &[255, 0, 0, 255]).expect("a picture of one pixel");
    let mut text = String::new();
    for chunk in png.chunks(3) {
        let bits = chunk.iter().enumerate().fold(0_u32, |bits, (at, byte)| bits | (u32::from(*byte) << (16 - 8 * at)));
        for at in 0..4 {
            text.push(if at <= chunk.len() { char::from(LETTERS[((bits >> (18 - 6 * at)) & 63) as usize]) } else { '=' });
        }
    }
    text
}

#[test]
fn the_scanner_is_in_a_string_where_the_emulator_is_in_it_whatever_interrupted_the_string_and_wherever_the_reads_end() {
    let mut problems = Vec::new();
    for (kind, head) in [("kitty", KITTY), ("iterm", ITERM)] {
        for (name, interruption) in INTERRUPTIONS {
            let stream = [head, interruption].concat();
            // What is printed after the string is shown by the emulator where the string is over, and is a part of the string where it is not.
            let in_it = !alone(&[stream.as_slice(), b"\r\nPROBE"].concat()).iter().any(|row| row.contains("PROBE"));
            for (how, reads) in reads_of(&stream) {
                let mut screen = Screen::new();
                for read in reads {
                    screen.read(read);
                }
                if screen.inside() != in_it {
                    problems.push(format!("{kind} picture, {name}, {how}: the emulator is {} the string, the scanner is {}", if in_it { "in" } else { "out of" }, if screen.inside() { "in it" } else { "out of it" }));
                }
            }
        }
    }
    none_of(&problems);
}

#[test]
fn what_follows_an_interrupted_picture_and_the_end_of_its_string_is_shown_as_the_emulator_alone_shows_it_wherever_the_reads_end() {
    let mut problems = Vec::new();
    for (kind, head) in [("kitty", KITTY), ("iterm", ITERM)] {
        for (name, interruption) in INTERRUPTIONS {
            // As it is, and in a synchronized update, which the emulator holds back until its end.
            for update in [false, true] {
                let body = [b"before\r\n".as_slice(), head, interruption, b"\x1b\\\r\nafter text\r\n"].concat();
                let stream = if update { [b"\x1b[?2026h".as_slice(), &body, b"\x1b[?2026l"].concat() } else { body };
                let name = format!("{kind} picture, {name}{}", if update { ", in an update" } else { "" });
                let want = alone(&stream);
                if want.last().map(String::as_str) != Some("after text") {
                    problems.push(format!("{name}: the emulator alone does not show the text after the end of the string: {want:?}"));
                }
                for (how, reads) in reads_of(&stream) {
                    let mut screen = Screen::new();
                    for read in reads {
                        screen.read(read);
                    }
                    if screen.rows() != want {
                        problems.push(format!("{name}, {how}: the rows are {:?}, the emulator alone shows {want:?}", screen.rows()));
                    }
                    if screen.inside() || screen.apc.buffered_len() != 0 {
                        problems.push(format!("{name}, {how}: the scanner is still in a string, or holds {} bytes", screen.apc.buffered_len()));
                    }
                }
            }
        }
    }
    none_of(&problems);
}

#[test]
fn a_normal_picture_is_taken_where_its_own_end_ends_it_and_a_bel_ends_the_picture_of_iterm2_and_not_the_one_of_kitty() {
    let (data, mut problems) = (picture(), Vec::new());
    let kitty = format!("\x1b_Ga=T,f=100,i=1;{data}");
    let iterm = format!("\x1b]1337;File=inline=1:{data}");
    // The name, the stream, the pictures that it leaves, and the rows (a Kitty string that a BEL does not end has the text after the BEL in it, and what it holds is not a picture).
    let streams: [(&str, String, usize, &[&str]); 5] = [
        ("a Kitty picture that ST ends", format!("before\r\n{kitty}\x1b\\\r\nafter text\r\n"), 1, &["before", "after text"]),
        ("an iTerm2 picture that ST ends", format!("before\r\n{iterm}\x1b\\\r\nafter text\r\n"), 1, &["before", "after text"]),
        ("an iTerm2 picture that BEL ends", format!("before\r\n{iterm}\x07\r\nafter text\r\n"), 1, &["before", "after text"]),
        ("a Kitty picture that BEL interrupts and ST ends", format!("before\r\n{kitty}\x07\r\nlost\r\n\x1b\\\r\nafter text\r\n"), 0, &["before", "after text"]),
        ("a Kitty picture, a BEL, and no end", format!("before\r\n{kitty}\x07\r\nlost\r\n"), 0, &["before"]),
    ];
    for (name, stream, pictures, rows) in streams {
        let want = alone(stream.as_bytes());
        if want != rows {
            problems.push(format!("{name}: the emulator alone shows {want:?}, not {rows:?}"));
        }
        for (how, reads) in reads_of(stream.as_bytes()) {
            let mut screen = Screen::new();
            for read in reads {
                screen.read(read);
            }
            if screen.rows() != want || screen.images.len() != pictures {
                problems.push(format!("{name}, {how}: the rows are {:?} and {} pictures were taken, not {want:?} and {pictures}", screen.rows(), screen.images.len()));
            }
        }
    }
    none_of(&problems);
}

#[test]
fn a_picture_that_the_stream_cut_short_ends_with_the_string_that_comes_next_and_what_follows_is_taken_again_when_the_stream_is_read_again() {
    let (data, mut problems) = (picture(), Vec::new());
    // The first read ends in the middle of a string, and nothing ends it until the next read begins with `ESC \` (the picture is whole then); then a second picture and the text after it.
    let first = format!("before\r\n\x1b_Ga=T,f=100,i=1;{data}");
    let next = format!("\x1b\\\r\nafter text\r\n\x1b_Ga=T,f=100,i=2;{data}\x1b\\\r\nlast\r\n");
    let whole = [first.as_bytes(), next.as_bytes()].concat();
    let want = alone(&whole);
    for (how, reads) in reads_of(&whole) {
        let mut screen = Screen::new();
        for read in &reads {
            screen.read(read);
        }
        // The stream read again, into a screen that has read it once and is out of every string, and into a new one.
        let mut again = Screen::new();
        for read in &reads {
            again.read(read);
        }
        again.read(whole.as_slice());
        if screen.rows() != want || screen.images.len() != 2 || screen.inside() || screen.apc.buffered_len() != 0 {
            problems.push(format!("{how}: the rows are {:?} ({} pictures, in a string: {}), the emulator alone shows {want:?} and two pictures are taken", screen.rows(), screen.images.len(), screen.inside()));
        }
        if again.rows() != alone(&[whole.as_slice(), whole.as_slice()].concat()) || again.images.len() != 2 || again.inside() {
            problems.push(format!("{how}: read again, the rows are {:?} and {} pictures were taken, in a string: {}", again.rows(), again.images.len(), again.inside()));
        }
    }
    none_of(&problems);
}

#[test]
fn a_string_longer_than_the_bound_is_left_where_the_emulator_leaves_it_wherever_the_reads_end() {
    let mut problems = Vec::new();
    for (kind, head) in [("kitty", KITTY), ("iterm", ITERM)] {
        for end in [b"\x07".as_slice(), b"\x1b\\"] {
            let cut = [b"before\r\n".as_slice(), head, &vec![b'A'; MAX_APC_PAYLOAD + 16], end].concat();
            let stream = [cut.as_slice(), b"\r\nafter text\r\n\x1b\\\r\nlater\r\n"].concat();
            let want = alone(&stream);
            let in_it = !alone(&[cut.as_slice(), b"\r\nPROBE"].concat()).iter().any(|row| row.contains("PROBE"));
            for read_size in [stream.len(), 64 * 1024, 7_919] {
                // Where the string was left that is too long: in it for the emulator after a BEL in a string of an APC, and out of it after any other end.
                let mut left = Screen::new();
                for read in cut.chunks(read_size) {
                    left.read(read);
                }
                if left.inside() != in_it {
                    problems.push(format!("{kind} picture, ended by {end:?}, reads of {read_size}: the emulator is {} the string, the scanner is {}", if in_it { "in" } else { "out of" }, if left.inside() { "in it" } else { "out of it" }));
                }
                let mut screen = Screen::new();
                for read in stream.chunks(read_size) {
                    screen.read(read);
                }
                if screen.rows() != want || screen.inside() || screen.apc.buffered_len() != 0 || !screen.images.is_empty() {
                    problems.push(format!("{kind} picture, ended by {end:?}, reads of {read_size}: the rows are {:?}, not {want:?} (in a string: {}, {} bytes held, {} pictures)", screen.rows(), screen.inside(), screen.apc.buffered_len(), screen.images.len()));
                }
            }
        }
    }
    none_of(&problems);
}
