//! The unfinished end of what a program printed (`pane_tail`). The first tests are the places that `Tail` has to name, for what the emulator was given; the next are what is pending of a
//! terminal that was given a stream (`Taps::pending`: that, and what the guard holds back); the last are the ones that matter: a window that is given the pane as a picture and then the
//! bytes of `pending` and the pieces after, is where a window that had every piece is, in a stream of every kind of sequence, cut at every byte. What is held to is `osc::advance` itself:
//! the guard that holds back a string and the last `ESC` of a piece, the part of a letter that is kept for the next piece, and the emulator (`vte` 0.15.0 under `alacritty_terminal`),
//! with `osc::Taps` new at a picture as a window's is (`Sink::restore`).

use crate::osc::{self, Taps};
use crate::pane_tail::Tail;
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

/// What is pending after `pieces`, given to a `Tail` one after the other.
fn pending_after(pieces: &[&[u8]]) -> Vec<u8> {
    let mut tail = Tail::default();
    for piece in pieces {
        tail.feed(piece);
    }
    tail.pending()
}

#[test]
fn text_that_ends_whole_leaves_nothing_pending() {
    assert!(pending_after(&[b"plain text\r\n"]).is_empty());
    assert!(pending_after(&["\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}".as_bytes()]).is_empty());
    assert!(pending_after(&[b"\x1b[31mred\x1b[0m", b"\x1b]8;;https://example.invalid/\x1b\\link\x1b]8;;\x1b\\"]).is_empty());
    assert!(pending_after(&[]).is_empty());
    assert!(pending_after(&[b"", b""]).is_empty());
}

#[test]
fn a_letter_that_a_piece_ends_in_is_pending_until_the_next_piece_ends_it() {
    // A letter of two bytes, of three and of four, cut after each of the bytes that are not the last.
    for letter in ["\u{438}", "\u{65e5}", "\u{1f600}"] {
        let bytes = letter.as_bytes();
        for cut in 1..bytes.len() {
            assert_eq!(pending_after(&[b"text ", &bytes[..cut]]), &bytes[..cut], "{letter:?} cut after {cut}");
            assert!(pending_after(&[b"text ", &bytes[..cut], &bytes[cut..]]).is_empty(), "{letter:?} finished after {cut}");
        }
    }
    // The first byte of the next letter after the end of one is pending alone.
    let two = "\u{438}\u{438}".as_bytes();
    assert_eq!(pending_after(&[&two[..3]]), &two[2..3]);
    // Text before the letter is not looked at, and a letter that is in the middle of it is whole.
    assert_eq!(pending_after(&["abc \u{438}\u{65e5} def \u{1f600}".as_bytes(), &"\u{438}".as_bytes()[..1]]), &"\u{438}".as_bytes()[..1]);
}

#[test]
fn a_letter_that_is_not_finished_is_given_up_where_the_next_byte_is_none_of_it() {
    let half = &"\u{65e5}".as_bytes()[..2];
    assert!(pending_after(&[half, b"a"]).is_empty());
    assert_eq!(pending_after(&[half, b"\x1b[3"]), b"\x1b[3");
    // A byte that no letter begins with, and one that only ends one, are no part of a letter.
    assert!(pending_after(&[b"\xff\x80\xc0\xf5"]).is_empty());
}

#[test]
fn a_control_sequence_that_a_piece_ends_in_is_pending_from_its_escape() {
    assert_eq!(pending_after(&[b"text \x1b"]), b"\x1b");
    assert_eq!(pending_after(&[b"text \x1b["]), b"\x1b[");
    assert_eq!(pending_after(&[b"text \x1b[3"]), b"\x1b[3");
    assert_eq!(pending_after(&[b"text \x1b[38;5;12"]), b"\x1b[38;5;12");
    assert_eq!(pending_after(&[b"text \x1b[?25"]), b"\x1b[?25");
    assert_eq!(pending_after(&[b"text \x1b[1 "]), b"\x1b[1 ");
    assert!(pending_after(&[b"text \x1b[3", b"1m"]).is_empty());
    assert!(pending_after(&[b"text \x1b", b"[", b"3", b"1", b"m", b"x"]).is_empty());
    // The first of two sequences that run together ended, and the second did not.
    assert_eq!(pending_after(&[b"\x1b[31m\x1b[1;"]), b"\x1b[1;");
}

#[test]
fn an_escape_sequence_that_is_not_a_control_sequence_is_pending_by_its_own_end() {
    assert_eq!(pending_after(&[b"\x1b("]), b"\x1b(");
    assert!(pending_after(&[b"\x1b(0"]).is_empty());
    assert!(pending_after(&[b"\x1b7", b"\x1bM", b"\x1b="]).is_empty());
    // Where one escape comes after another, the parser is in the second.
    assert_eq!(pending_after(&[b"\x1b\x1b[4"]), b"\x1b[4");
}

#[test]
fn a_string_is_pending_until_its_own_end() {
    assert_eq!(pending_after(&[b"\x1b]8;;https://example.invalid/pa"]), b"\x1b]8;;https://example.invalid/pa");
    assert!(pending_after(&[b"\x1b]8;;https://example.invalid/pa", b"th\x07"]).is_empty());
    // The end of an `OSC` that is two bytes: after the first the parser is in the escape that is the second.
    assert_eq!(pending_after(&[b"\x1b]0;title\x1b"]), b"\x1b");
    assert!(pending_after(&[b"\x1b]0;title\x1b", b"\\"]).is_empty());
    // A `BEL` ends an `OSC` and no other string.
    assert_eq!(pending_after(&[b"\x1bPq1;2\x07x"]), b"\x1bPq1;2\x07x");
    assert_eq!(pending_after(&[b"\x1b_Gi=1;abc\x07x"]), b"\x1b_Gi=1;abc\x07x");
    assert!(pending_after(&[b"\x1bPq1;2\x07x\x1b\\"]).is_empty());
    assert!(pending_after(&[b"\x1b_Gi=1;abc\x1b\\"]).is_empty());
    assert!(pending_after(&[b"\x1bXsos\x1b\\", b"\x1b^pm\x1b\\"]).is_empty());
}

#[test]
fn a_cancel_ends_what_it_comes_in() {
    assert!(pending_after(&[b"\x1b[3\x18 text"]).is_empty());
    assert!(pending_after(&[b"\x1b[3\x1a"]).is_empty());
    assert!(pending_after(&[b"\x1b]0;title\x18"]).is_empty());
    assert!(pending_after(&[b"\x1bP1$qm\x1a"]).is_empty());
    assert!(pending_after(&[b"\x1b_Gabc\x18"]).is_empty());
}

#[test]
fn a_control_that_comes_in_the_middle_of_a_sequence_is_not_part_of_it() {
    // It is done where it comes (a line feed there is a line feed), so it is in the picture, and sent again it would be done twice.
    assert_eq!(pending_after(&[b"\x1b[3\n1"]), b"\x1b[31");
    assert_eq!(pending_after(&[b"\x1b\r("]), b"\x1b(");
    // In a string the same byte is data (a `DCS`, an `APC`) or is let go of (an `OSC`): the data are kept.
    assert_eq!(pending_after(&[b"\x1bPq1\n2"]), b"\x1bPq1\n2");
    assert_eq!(pending_after(&[b"\x1b_Gab\ncd"]), b"\x1b_Gab\ncd");
}

#[test]
fn a_sequence_longer_than_what_is_kept_has_nothing_pending_until_it_ends() {
    let mut tail = Tail::default();
    tail.feed(b"\x1b]52;c;");
    assert_eq!(tail.pending(), b"\x1b]52;c;");
    for _ in 0..200 {
        tail.feed(&[b'A'; 4096]);
    }
    assert_eq!(tail.pending().len(), b"\x1b]52;c;".len() + 200 * 4096, "a string of 800 KiB is kept whole, as the guard holds it");
    for _ in 0..100 {
        tail.feed(&[b'A'; 4096]);
    }
    assert!(tail.pending().is_empty(), "a string of more than a megabyte is not kept");
    tail.feed(b"\x07");
    tail.feed(b"\xd0");
    assert_eq!(tail.pending(), b"\xd0", "what comes after its end is kept again");
    tail.feed(b"\xb8\x1b[3");
    assert_eq!(tail.pending(), b"\x1b[3");
}

#[test]
fn the_pieces_that_a_stream_is_cut_in_do_not_change_what_is_pending() {
    let stream: &[u8] = b"a\x1b[31;1mb\x1b]8;;https://example.invalid/x\x1b\\\xd0\xbf\xd1\x80\xe6\x97\xa5\xf0\x9f\x98\x80\x1b(0q\x1bP1$qm\x1b\\\x1b[?2";
    let whole = pending_after(&[stream]);
    assert_eq!(whole, b"\x1b[?2");
    for at in 0..=stream.len() {
        assert_eq!(pending_after(&[&stream[..at], &stream[at..]]), whole, "cut at {at}");
    }
}

// ---- held to the terminal --------------------------------------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _: PtyEvent) {}
}

struct Size;

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        8
    }
    fn screen_lines(&self) -> usize {
        4
    }
    fn columns(&self) -> usize {
        12
    }
}

/// A terminal that is given what a program printed in pieces, as the server's is: the emulator and its parser, and `osc::Taps`, which hold back the start of what a piece left unfinished
/// and (`pending`) say what it was.
struct Terminal {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
}

impl Terminal {
    fn new() -> Terminal {
        Terminal { term: Term::new(osc::emulator(6, Osc52::OnlyCopy), &Size, Quiet), parser: Processor::new(), taps: Taps::default() }
    }

    fn feed(&mut self, piece: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, piece);
    }

    /// What a window that is shown the pane now is sent after its picture.
    fn pending(&self) -> Vec<u8> {
        self.taps.pending()
    }

    /// What a window has at a picture: the screen as it is, and a parser and `Taps` that are at the start of everything (`Sink::restore`).
    fn pictured(&mut self) {
        self.parser = Processor::new();
        self.taps = Taps::default();
    }

    /// Everything that the terminal shows and that the pieces after a picture can change: each cell, the pen, the cursor and the modes.
    fn state(&self) -> String {
        let grid = self.term.grid();
        let mut out = String::new();
        for line in grid.topmost_line().0..=grid.bottommost_line().0 {
            for column in 0..grid.columns() {
                let cell = &grid[Line(line)][Column(column)];
                out.push_str(&format!("{:?} {:?} {:?} {:?} {:?} {:?};", cell.c, cell.fg, cell.bg, cell.flags, cell.hyperlink().map(|link| link.uri().to_string()), cell.zerowidth()));
            }
            out.push('\n');
        }
        let pen = &grid.cursor.template;
        out.push_str(&format!("{:?} {:?} {:?} {:?} {:?} {:?}", grid.cursor.point, pen.fg, pen.bg, pen.flags, pen.hyperlink().map(|link| link.uri().to_string()), self.term.mode()));
        out
    }
}

/// What is pending of a terminal that was given `pieces`, one after the other.
fn terminal_pending(pieces: &[&[u8]]) -> Vec<u8> {
    let mut terminal = Terminal::new();
    for piece in pieces {
        terminal.feed(piece);
    }
    terminal.pending()
}

#[test]
fn what_the_guard_holds_back_is_pending_after_what_the_emulator_was_given() {
    // A string that has not ended is held whole, from its `ESC ]`, and what comes before it was given.
    assert_eq!(terminal_pending(&[b"text \x1b]8;;https://exa"]), b"\x1b]8;;https://exa");
    assert_eq!(terminal_pending(&[b"\x1b]8;;https://exa", b"mple.invalid/x"]), b"\x1b]8;;https://example.invalid/x");
    // The `ESC` that a read ends in is held back, and the string that it ends was given to the emulator without its end: the whole of it is pending, and the `ESC`.
    assert_eq!(terminal_pending(&[b"a \x1b]8;;https://example.invalid/x\x1b"]), b"\x1b]8;;https://example.invalid/x\x1b");
    assert_eq!(terminal_pending(&[b"\x1b]8;;https://exa", b"mple.invalid/x\x1b"]), b"\x1b]8;;https://example.invalid/x\x1b");
    assert_eq!(terminal_pending(&[b"\x1b]0;title\x1b"]), b"\x1b]0;title\x1b");
    // A string that the beginning of another ends is open in the emulator while the other is held.
    assert_eq!(terminal_pending(&[b"\x1b]8;;text\x1b]0;ti"]), b"\x1b]8;;text\x1b]0;ti");
    assert_eq!(terminal_pending(&[b"\x1b[3\x1b"]), b"\x1b[3\x1b");
    assert_eq!(terminal_pending(&[b"\xe6\x97\x1b"]), b"\xe6\x97\x1b");
    assert_eq!(terminal_pending(&[b"text\x1b"]), b"\x1b");
    assert_eq!(terminal_pending(&[b"\x1b", b"\x1b"]), b"\x1b\x1b");
    // The next piece gives the `ESC` to the emulator, and what it ends is ended.
    assert!(terminal_pending(&[b"\x1b]0;title\x1b", b"\\"]).is_empty());
    assert_eq!(terminal_pending(&[b"\x1b]0;title\x1b", b"[3"]), b"\x1b[3");
    assert!(terminal_pending(&[b"\x1b]8;;https://example.invalid/x\x07"]).is_empty());
    // A title that is cancelled is thrown away by the guard, and nothing of it is pending.
    assert!(terminal_pending(&[b"a\x1b]0;title\x18b"]).is_empty());
    assert!(terminal_pending(&[b"\x1b]0;ti", b"tle\x18"]).is_empty());
    // A piece with nothing in it gives it nothing.
    assert_eq!(terminal_pending(&[b"\x1b", b""]), b"\x1b");
}

#[test]
fn the_pieces_that_a_stream_is_cut_in_do_not_change_what_a_terminal_says_is_pending() {
    for stream in [
        &b"a\x1b[31;1mb\x1b]8;;https://example.invalid/x\x1b\\link\x1b]8;;\x1b\\\xd0\xbf\xd1\x80\xe6\x97\xa5\xf0\x9f\x98\x80\x1b(0q\x1bP1$qm\x1b\\\x1b[?2"[..],
        b"a\x1b[31;1mb\x1b]8;;https://example.invalid/x\x1b",
        b"\x1b]8;;text\r\n\x1b]0;cancelled\x18\x1b]8;;https://example.invalid/y\x1b\\\xe6\x97",
        b"\x1b]52;c;aGk=\x07 \x1b]0;title\x1b",
    ] {
        let whole = terminal_pending(&[stream]);
        for at in 0..=stream.len() {
            assert_eq!(terminal_pending(&[&stream[..at], &stream[at..]]), whole, "{stream:?} cut at {at}");
        }
    }
}

/// What a stream is made of: every kind of sequence that the parser tells apart, whole and in part, strings that end and strings that are cancelled, and letters of each length and bytes
/// that are none. No part is the start of a letter that is left unfinished: text that is not UTF-8 in that way is cut by the parser at the end of a piece where a whole stream is not, and
/// no byte of `Tail` can say so.
const PARTS: &[&[u8]] = &[
    b"plain ",
    b"text\r\n",
    b"\n",
    b"\r",
    b"\x08",
    b"\t",
    b"\x07",
    b"\x1b[31m",
    b"\x1b[0m",
    b"\x1b[1;4m",
    b"\x1b[22m",
    b"\x1b[38;5;123m",
    b"\x1b[38;2;1;2;3m",
    b"\x1b[48:2::9:8:7m",
    b"\x1b[H",
    b"\x1b[3;7H",
    b"\x1b[2K",
    b"\x1b[A",
    b"\x1b[3B",
    b"\x1b[?25l",
    b"\x1b[?25h",
    b"\x1b[?7l",
    b"\x1b[?7h",
    b"\x1b[?1049h",
    b"\x1b[?1049l",
    b"\x1b[1 q",
    b"\x1b[1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30;31;32;33m",
    b"\x1b]8;;https://example.invalid/a\x1b\\",
    b"\x1b]8;id=1;https://example.invalid/b\x07",
    b"\x1b]8;;\x1b\\",
    b"\x1b]8;;https://example.invalid/c\x18",
    b"\x1b]0;a title\x07",
    b"\x1b]2;another\x1b\\",
    b"\x1b]0;cancelled\x18",
    b"\x1b]52;c;aGk=\x07",
    b"\x1b]52;c;aGk=\x1a",
    b"\x1b]7;file:///tmp\x07",
    b"\x1b(0",
    b"\x1b(B",
    b"\x1b7",
    b"\x1b8",
    b"\x1bM",
    b"\x1bD",
    b"\x1bE",
    b"\x1b=",
    b"\x1b>",
    b"\x1bc",
    b"\x1bP1$qm\x1b\\",
    b"\x1bPq#0;2;0;0;0\x1b\\",
    b"\x1b_Gi=1;AAAA\x1b\\",
    b"\x1b^pm\x1b\\",
    b"\x1bXsos\x1b\\",
    "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}".as_bytes(),
    "\u{65e5}\u{672c}\u{8a9e}".as_bytes(),
    "\u{1f600}".as_bytes(),
    "\u{e9}".as_bytes(),
    "e\u{301}".as_bytes(),
    b"\x18",
    b"\x1a",
    b"\x1b",
    b"\x1b[",
    b"\x1b[3",
    b"\x1b[?",
    b"\x1b]",
    b"\x1b]8;;",
    b"\x1bP",
    b"\x1bP1",
    b"\x1b_",
    b"\x1b(",
    b"\xff",
    b"\x80",
    b"\x9c",
];

/// What follows a stream that is cut at its very end: a piece that ends whatever is open, in each of the ways that there are, so that a window that lacks the start of it shows it.
const ENDS: &[&[u8]] = &[b"\x07 ok", b"\x1b\\ ok", b"m ok", b"H ok", b" ok", b"\x18 ok", b"\xa5 ok", b"\x1b[0m ok"];

/// A stream of `count` parts chosen by `seed` (a small generator of its own: no crate for random numbers is a dependency).
fn stream_of(seed: u64, count: usize) -> Vec<u8> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut out = Vec::new();
    for _ in 0..count {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let pick = (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % PARTS.len();
        out.extend_from_slice(PARTS[pick]);
    }
    out
}

/// The first of the cells (and the pen, the cursor and the modes after them) that two states do not hold alike, said in words.
fn difference(got: &str, want: &str) -> String {
    let mut got_cells = got.split([';', '\n']);
    let mut want_cells = want.split([';', '\n']);
    let mut at = 0;
    loop {
        match (got_cells.next(), want_cells.next()) {
            (Some(a), Some(b)) if a == b => at += 1,
            (a, b) => return format!("the first difference is at cell {at} ({} cells in a row of 12): the window has {a:?}, the other has {b:?}", at % 12),
        }
    }
}

/// What a terminal that was given the whole of `stream` and `end` shows.
fn whole_of(stream: &[u8], end: &[u8]) -> String {
    let mut terminal = Terminal::new();
    terminal.feed(stream);
    terminal.feed(end);
    terminal.state()
}

/// What a window that was shown the pane at `cut` shows after the rest of the stream and `end`, given `after_picture` by the server after the picture (`None`: the bytes that are pending,
/// which is what the server sends); and what was pending.
fn window_after(stream: &[u8], cut: usize, end: &[u8], after_picture: Option<&[u8]>) -> (String, Vec<u8>) {
    let mut window = Terminal::new();
    window.feed(&stream[..cut]);
    let pending = window.pending();
    window.pictured();
    window.feed(after_picture.unwrap_or(&pending));
    window.feed(&stream[cut..]);
    window.feed(end);
    (window.state(), pending)
}

#[test]
fn a_window_that_is_shown_the_pane_at_any_byte_of_any_stream_ends_where_one_that_had_every_piece_does() {
    let (mut cuts, mut cut_in_the_middle, mut broken_without_it) = (0_usize, 0_usize, 0_usize);
    for seed in 0..60_u64 {
        let stream = stream_of(seed, 6 + (seed % 25) as usize);
        let end = ENDS[seed as usize % ENDS.len()];
        let want = whole_of(&stream, end);
        for cut in 0..=stream.len() {
            let (got, pending) = window_after(&stream, cut, end, None);
            assert!(got == want, "seed {seed}: the picture after {cut} of {} bytes of {stream:?} and {end:?}, pending {pending:?}\n{}", stream.len(), difference(&got, &want));
            cuts += 1;
            if !pending.is_empty() {
                cut_in_the_middle += 1;
                // The test can tell: what is not sent is missed by some of the windows that are shown the pane in the middle of a sequence.
                if window_after(&stream, cut, end, Some(&[])).0 != want {
                    broken_without_it += 1;
                }
            }
        }
    }
    assert!(cuts > 6_000, "{cuts} cuts");
    assert!(cut_in_the_middle > 4_000, "{cut_in_the_middle} of them in the middle of a letter or a sequence");
    assert!(broken_without_it > 3_000, "{broken_without_it} of them draw otherwise when the pending bytes are not sent");
}

#[test]
fn a_link_that_a_piece_ends_in_the_escape_of_its_end_is_made_in_the_window_too() {
    // `ESC ] 8 ; ; link ESC` and then `\`: the terminal that had the first piece has not had the `ESC`, the guard holds it, so the link is not made yet and is made where the `\` comes.
    // What a window needs is the string and the `ESC`, not the `ESC` alone.
    let stream = b"top \x1b]8;;https://example.invalid/x\x1b\\link\x1b]8;;\x1b\\ end";
    let end = b"";
    let want = whole_of(stream, end);
    assert!(want.contains("\"https://example.invalid/x\""), "the stream makes a link");
    let after_escape = stream.iter().position(|&byte| byte == b'\\').unwrap();
    let (got, pending) = window_after(stream, after_escape, end, None);
    assert_eq!(pending, b"\x1b]8;;https://example.invalid/x\x1b");
    assert!(got == want, "{}", difference(&got, &want));
    assert!(window_after(stream, after_escape, end, Some(b"\x1b")).0 != want, "the `ESC` alone leaves the window without the link");
    for cut in 0..=stream.len() {
        let (got, pending) = window_after(stream, cut, end, None);
        assert!(got == want, "cut at {cut}, pending {pending:?}\n{}", difference(&got, &want));
    }
}

#[test]
fn a_link_that_the_beginning_of_a_string_ends_is_made_in_the_window_too() {
    // `ESC ] 8 ; ; text`, and the `ESC ]` of a title that is cancelled: the link is ended by the `ESC` that the guard holds, and the title is thrown away with its `CAN`, so the window is
    // shown the link by the string that it is sent, and not by the title that never comes.
    let stream = b"top \x1b]8;;text\r\n\x1b]0;cancelled\x18m ok";
    let end = b"";
    let want = whole_of(stream, end);
    assert!(want.contains("\"text\""), "the stream makes a link");
    let after_beginning = stream.windows(4).position(|window| window == b"\r\n\x1b]").unwrap() + 4;
    let (got, pending) = window_after(stream, after_beginning, end, None);
    assert_eq!(pending, b"\x1b]8;;text\r\n\x1b]");
    assert!(got == want, "{}", difference(&got, &want));
    assert!(window_after(stream, after_beginning, end, Some(b"\x1b]")).0 != want, "what the guard holds is not enough: the string that it ends is open in the emulator");
    for cut in 0..=stream.len() {
        let (got, pending) = window_after(stream, cut, end, None);
        assert!(got == want, "cut at {cut}, pending {pending:?}\n{}", difference(&got, &want));
    }
}
