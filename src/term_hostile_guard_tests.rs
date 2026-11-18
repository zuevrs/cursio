//! The guard that holds a title or a write to the clipboard back until it ends (`osc/guard.rs`), against the emulator that it stands in front of.
//!
//! The guard's own tests cut seven streams at every place. This one gives it what it was not shown: streams made at random of the pieces that bring a string to
//! an end or to a cancel (BEL, `ESC \`, CAN, SUB, the `ESC` of what follows, the bytes 0x9C and 0x9D that an emulator of UTF-8 takes for text), cut at random, and asks
//! that the emulator hears and shows what it would have heard and shown with no guard but a cancelled title or clipboard write, which is gone. And it gives it a
//! string that comes a few bytes at a time, which a program may write and a pipe may hand on as it comes.

use crate::osc::{self, Taps};
use crate::testkit::alloc::asked_by;
use crate::testkit::mutate::{self, Rng};
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::sync::{Arc, Mutex};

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

/// What the emulator said outside its grid, in words and in order.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<Vec<String>>>);

impl Heard {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().expect("a listener that was not poisoned"))
    }
}

impl EventListener for Heard {
    fn send_event(&self, event: Event) {
        self.0.lock().expect("a listener that was not poisoned").push(format!("{event:?}"));
    }
}

const ROWS: usize = 6;

fn emulator(heard: &Heard) -> Term<Heard> {
    // Reads of the clipboard are allowed here, so that a question about it is something that the emulator says and a drop of it can be seen.
    Term::new(osc::emulator(100, Osc52::CopyPaste), &Size(40, ROWS), heard.clone())
}

fn rows(term: &Term<Heard>) -> Vec<String> {
    let grid = term.grid();
    (0..ROWS as i32).map(|line| (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()).collect()
}

/// What the emulator says and shows when it is given the stream with no guard, a byte at a time so that each thing it says is known by the byte that made it.
fn plain(stream: &[u8]) -> (Vec<(usize, String)>, Vec<String>) {
    let heard = Heard::default();
    let mut term = emulator(&heard);
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut said = Vec::new();
    for (at, byte) in stream.iter().enumerate() {
        parser.advance(&mut term, &[*byte]);
        said.extend(heard.take().into_iter().map(|event| (at, event)));
    }
    (said, rows(&term))
}

/// What it says and shows when the stream comes through the guard (`osc::advance`), in the pieces that are given.
fn guarded(pieces: &[&[u8]]) -> (Vec<String>, Vec<String>) {
    let heard = Heard::default();
    let mut term = emulator(&heard);
    let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
    for piece in pieces {
        osc::advance(&mut parser, &mut term, &mut taps, None, piece);
    }
    (heard.take(), rows(&term))
}

/// What the guard is for: a title or a write to the clipboard that the program cancelled.
fn is_a_title_or_the_clipboard(said: &str) -> bool {
    ["Title(", "ResetTitle", "ClipboardStore(", "ClipboardLoad("].iter().any(|word| said.starts_with(word))
}

const PARTS: &[&[u8]] = &[
    b"\x1b", b"\x1b", b"\x1b", b"]", b"]", b"\\", b"[", b"0", b"2", b"5", b"8", b";", b";", b"a", b"title", b"?", b"aGk=", b"\x07", b"\x07", b"\x18", b"\x18", b"\x1a",
    b"\r\n", "é".as_bytes(), b"\x9c", b"\x9d", b"\x1b]", b"\x1b]0;", b"\x1b]0;", b"\x1b]2;", b"\x1b]52;c;", b"\x1b]52;p;", b"\x1b]52;c;?", b"\x1b]8;;", b"\x1b[1m", b"\x1b\\",
    b"\x1b_", b"\x1bP", b"\x00", b"\x7f", b"x\ty",
];

/// `bytes` in one to five pieces, which may be empty, cut where a pipe may cut them but not inside a letter. The emulator draws what follows a letter that two reads
/// share without the byte after it (pinned in `term_hostile_stream_tests`, and open while `vte` is 0.15.0): a cut inside a letter would find that in every run,
/// and not what this is about.
fn cut_at_letters<'a>(rng: &mut Rng, bytes: &'a [u8]) -> Vec<&'a [u8]> {
    let mut cuts: Vec<usize> = (0..rng.below(5)).map(|_| rng.below(bytes.len() + 1)).collect();
    for cut in &mut cuts {
        while *cut < bytes.len() && (0x80..=0xbf).contains(&bytes[*cut]) {
            *cut += 1;
        }
    }
    cuts.sort_unstable();
    let (mut pieces, mut from) = (Vec::new(), 0);
    for cut in cuts {
        pieces.push(&bytes[from..cut]);
        from = cut;
    }
    pieces.push(&bytes[from..]);
    pieces
}

fn a_stream(rng: &mut Rng) -> Vec<u8> {
    let mut stream = Vec::new();
    for _ in 0..1 + rng.below(40) {
        stream.extend_from_slice(PARTS[rng.below(PARTS.len())]);
    }
    stream
}

#[test]
fn what_the_emulator_hears_through_the_guard_is_what_it_hears_without_it_but_for_a_title_or_a_clipboard_write_that_was_cancelled() {
    const SEED: u64 = 0x7e51_2001;
    let mut rng = Rng::new(SEED);
    let (mut cancelled, mut said_at_all) = (0, 0);
    for number in 0..mutate::INPUTS {
        let mut stream = a_stream(&mut rng);
        // Both are given the same end, a string terminator and a letter, so that what the guard still holds back when a stream is cut (the `ESC` that ends one string
        // and begins the next is given with the next, for whether a string begins is told by the byte after it) is told before the two are compared.
        stream.extend_from_slice(b"\x1b\\Z");
        let (said, shown) = plain(&stream);
        let want: Vec<String> = said
            .into_iter()
            .filter(|(at, event)| {
                let dropped = matches!(stream[*at], 0x18 | 0x1a) && is_a_title_or_the_clipboard(event);
                cancelled += usize::from(dropped);
                !dropped
            })
            .map(|(_, event)| event)
            .collect();
        said_at_all += want.len();
        let ones: Vec<&[u8]> = stream.chunks(1).collect();
        for (how, pieces) in [("whole", vec![stream.as_slice()]), ("cut", cut_at_letters(&mut rng, &stream)), ("a byte at a time", ones)] {
            let (heard, shows) = guarded(&pieces);
            let cut = pieces.iter().map(|piece| mutate::show(piece)).collect::<Vec<_>>().join(" | ");
            assert_eq!(heard, want, "seed {SEED:#x}, stream {number} {how}: what the emulator said of {cut}");
            assert_eq!(shows, shown, "seed {SEED:#x}, stream {number} {how}: what the emulator showed of {}", mutate::show(&stream));
        }
    }
    // The generator reaches what it is for: strings that were cancelled, and things said that were not.
    assert!(cancelled > 500, "only {cancelled} of the strings were cancelled titles or clipboard writes");
    assert!(said_at_all > 5_000, "only {said_at_all} things were said outside the grid");
}

#[test]
fn a_title_or_a_clipboard_write_that_comes_in_small_pieces_is_not_copied_again_for_each_of_them() {
    // The guard holds a string of these kinds from its first byte to its end (a megabyte at the most). A program that writes one a few bytes at a time, and a pipe that
    // hands it on as it comes, make a piece of the stream for each write: if what is held is joined to each piece and looked through again, a string of N bytes in pieces of
    // P bytes is copied N / P times, which is N squared over P. What was asked of the allocator is counted, for it is the same on every machine and a clock is not.
    const LEN: usize = 256 * 1024;
    for (name, head) in [("a title", &b"\x1b]0;"[..]), ("a write to the clipboard", b"\x1b]52;c;")] {
        let mut stream = head.to_vec();
        stream.resize(LEN, b'A');
        stream.push(0x07);
        stream.extend_from_slice(b"after\r\n");
        for size in [4096_usize, 64, 1] {
            // A byte at a time is the extreme that a pipe can reach: the string is a fifth of the work that the others are, so it is not asked for all of it.
            let part = if size == 1 { &stream[..LEN / 16] } else { &stream[..] };
            let heard = Heard::default();
            let mut term = emulator(&heard);
            let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
            let ((), asked) = asked_by(|| {
                for piece in part.chunks(size) {
                    osc::advance(&mut parser, &mut term, &mut taps, None, piece);
                }
            });
            println!("{name} in pieces of {size}: {} bytes were asked of the allocator for {} bytes of the string", asked, part.len());
            // The string is held in a `Vec` that doubles and handed on to the emulator's, which doubles: eleven times the string is what a linear cost is. Joined and read again
            // for each piece it was forty-three times in pieces of 4,096, and two thousand times in pieces of 64.
            assert!(asked < 16 * part.len() as u64, "{name} in pieces of {size}: {asked} bytes were asked of the allocator for {} bytes of the string", part.len());
        }
    }
}
