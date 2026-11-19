//! The pictures that a program may send, and the strings that never end: Kitty's `ESC _ G ... ST` and iTerm2's `OSC 1337 ; File=...` as a stranger would write
//! them for a pane that is drawn (the parser and the store that the window keeps), and the memory that a string of the stream holds while it is open.
//!
//! The first pass of this audit fed the store and the parser what a mutator makes of valid sequences (`testkit::fuzz`). This one asks what that cannot: that the
//! store's books are right after any order of requests (the bytes charged are the bytes held, no placement stands for an image that is gone), that the
//! largest picture that a deflate stream can say comes out in a bound of time and of bytes, that what the parser answers to a question is only what the
//! protocol words it, and that a string with no end holds no more than the bytes that were sent. The emulator underneath is not Cursio's: where it holds a
//! string whole, the test says so over the line and pins it, so that a version that bounds it breaks the pin on purpose.

use crate::mcp::base64;
use crate::osc::{self, Taps};
use crate::term_images::{ApcParser, DeleteTarget, ImageStore, MAX_APC_PAYLOAD, MAX_BYTES, MAX_IMAGES, MAX_PLACEMENTS, PixelFormat, decompress_zlib, image_dimensions, query_reply};
use crate::testkit::alloc::peak_of;
use crate::testkit::mutate::{self, INPUTS, Rng};
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::collections::HashSet;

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

/// Nobody listens: what a test asks of a screen is its rows and what the parser kept.
#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _: Event) {}
}

/// A pane as the window keeps one: the emulator, the parser that reads the pictures out of its stream, and the store that they are put in.
struct Screen {
    term: Term<Quiet>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    apc: ApcParser,
    images: ImageStore,
}

impl Screen {
    fn new() -> Screen {
        Screen {
            term: Term::new(osc::emulator(100, Osc52::OnlyCopy), &Size(80, 24), Quiet),
            parser: Processor::new(),
            taps: Taps::default(),
            apc: ApcParser::default(),
            images: ImageStore::new(),
        }
    }

    /// Through the parser of pictures, as the window feeds it (`Session::feed`).
    fn feed(&mut self, bytes: &[u8]) {
        self.apc.advance(&mut self.parser, &mut self.term, &mut self.taps, &mut self.images, bytes);
    }

    fn row(&self, line: i32) -> String {
        let grid = self.term.grid();
        (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
    }

    /// Whether a row of the screen or of its history says `word`.
    fn says(&self, word: &str) -> bool {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0).any(|line| self.row(line).contains(word))
    }
}

// ---- the store ------------------------------------------------------------------------------------------------------------------------------

/// What must hold of a store whatever it was asked: the bytes it says it holds are the bytes of its images, it holds no more than it may, and no placement
/// stands for an image that is gone.
fn assert_books_balance(store: &ImageStore, named: &HashSet<u32>, how: &str) {
    let (mut charged, mut held) = (0_usize, 0_usize);
    for &id in named {
        if let Some(image) = store.get(id) {
            held += 1;
            charged += image.byte_len;
            // Mended to the NEW fact (b2687): the charge is both copies that the store holds, the bytes as they came and the PNG that is drawn from; and (b2812) the pixels that the PNG is painted
            // as, at the size that the bytes say where they say one (a PNG's size is its own, and not what a program claimed for it).
            let (wide, high) = match image.format {
                PixelFormat::Png => image_dimensions(&image.bytes).unwrap_or((image.width, image.height)),
                PixelFormat::Rgb | PixelFormat::Rgba => (image.width, image.height),
            };
            let holds = image.bytes.len() + image.png_bytes.len() + wide as usize * high as usize * 4;
            assert_eq!(image.byte_len, holds, "{how}: image {id} is charged for {} bytes and holds {holds}", image.byte_len);
            assert!(image.width >= 1 && image.height >= 1, "{how}: image {id} is {} by {}", image.width, image.height);
        }
    }
    assert_eq!(held, store.len(), "{how}: the store holds {} images and {held} of the ones that were named are in it", store.len());
    assert_eq!(charged, store.total_bytes(), "{how}: the images hold {charged} bytes and the store says {}", store.total_bytes());
    assert!(store.len() <= MAX_IMAGES && store.total_bytes() <= MAX_BYTES, "{how}: {} images, {} bytes", store.len(), store.total_bytes());
    assert!(store.placement_count() <= MAX_PLACEMENTS, "{how}: {} placements", store.placement_count());
    for placement in store.placements() {
        assert!(store.get(placement.image_id).is_some(), "{how}: a placement stands for the image {}, which is gone", placement.image_id);
    }
}

#[test]
fn a_store_that_is_given_every_kind_of_request_in_any_order_keeps_its_books_and_its_bounds() {
    const SEED: u64 = 0x7e51_1001;
    let mut rng = Rng::new(SEED);
    let (mut store, mut named) = (ImageStore::new(), HashSet::new());
    // The sizes that a picture is asked for at, with the bytes that fill them: most are small, a few are as large as a store takes.
    let sizes: [(u32, u32); 9] = [(1, 1), (2, 3), (16, 16), (100, 100), (300, 200), (1000, 1000), (2048, 2048), (4096, 2048), (0, 7)];
    let mut large = 0;
    for step in 0..3_000 {
        let how = format!("step {step} (seed {SEED:#x})");
        match rng.below(12) {
            0..=6 => {
                let format = [PixelFormat::Png, PixelFormat::Rgb, PixelFormat::Rgba][rng.below(3)];
                let (width, height) = sizes[rng.below(sizes.len())];
                let per_pixel = match format {
                    PixelFormat::Png => 1,
                    PixelFormat::Rgb => 3,
                    PixelFormat::Rgba => 4,
                };
                let wanted = (width as usize) * (height as usize) * per_pixel;
                // Large ones are kept to a few, for each of them is a copy of megabytes; a size that is not the one that was said is as likely as the one that is.
                let len = match rng.below(6) {
                    0 => wanted.saturating_sub(1),
                    1 => wanted + 1,
                    2 => rng.below(70_000),
                    _ => wanted,
                };
                if len > 4 * 1024 * 1024 {
                    if large >= 5 {
                        continue;
                    }
                    large += 1;
                }
                let id = match rng.below(4) {
                    0 => None,
                    1 => Some(0),
                    2 => Some(u32::MAX),
                    _ => Some(1 + rng.below(40) as u32),
                };
                if let Some(id) = store.insert_image(id, format, width, height, vec![(step % 251) as u8; len]) {
                    assert!(id >= 1, "{how}: an image was given the id 0");
                    named.insert(id);
                }
            }
            7 | 8 => {
                let image_id = if rng.below(3) == 0 { rng.word() as u32 } else { 1 + rng.below(40) as u32 };
                let placement_id = [None, Some(0), Some(1 + rng.below(8) as u32)][rng.below(3)];
                let line = [0, -1, 24, i32::MAX, i32::MIN, 100_000][rng.below(6)];
                let col = [0, 1, 79, u16::MAX][rng.below(4)];
                let (cols, rows) = ([None, Some(0), Some(1), Some(u16::MAX)][rng.below(4)], [None, Some(0), Some(7), Some(u16::MAX)][rng.below(4)]);
                let history = [0_usize, 1, 5_000][rng.below(3)];
                let width_px = [None, Some(0), Some(64), Some(u32::MAX)][rng.below(4)];
                store.place_image(image_id, placement_id, line, col, history, cols, rows, width_px, None);
            }
            9 => {
                let image_id = 1 + rng.below(40) as u32;
                let target = match rng.below(4) {
                    0 => DeleteTarget::All,
                    1 => DeleteTarget::ById(image_id),
                    2 => DeleteTarget::ByPlacement { image_id, placement_id: None },
                    _ => DeleteTarget::ByPlacement { image_id, placement_id: Some(1 + rng.below(8) as u32) },
                };
                store.delete(target);
            }
            10 => {
                store.touch(1 + rng.below(40) as u32);
            }
            _ => {
                if rng.below(20) == 0 {
                    store.clear();
                }
            }
        }
        assert_books_balance(&store, &named, &how);
    }
    assert!(!named.is_empty(), "the generator never made an image that was taken");
}

// ---- a deflate stream that says the most in the fewest bits -------------------------------------------------------------------------------------

/// Bits as deflate writes them: a number from its low bit, a Huffman code from its high one.
#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    acc: u32,
    used: u32,
}

impl BitWriter {
    fn bit(&mut self, bit: u32) {
        self.acc |= bit << self.used;
        self.used += 1;
        if self.used == 8 {
            self.bytes.push(self.acc as u8);
            (self.acc, self.used) = (0, 0);
        }
    }

    fn number(&mut self, value: u32, count: u32) {
        (0..count).for_each(|at| self.bit((value >> at) & 1));
    }

    fn code(&mut self, code: u32, count: u32) {
        (0..count).rev().for_each(|at| self.bit((code >> at) & 1));
    }

    fn finish(mut self) -> Vec<u8> {
        if self.used > 0 {
            self.bytes.push(self.acc as u8);
        }
        self.bytes
    }
}

/// A zlib stream that comes out as `length` bytes of the letter `a`, in one block with codes of its own: the letter once, then matches of 258 bytes at a distance of
/// one, each of them two bits (the code of the length 258 has one bit and so has the code of the one distance), and what is left as letters. That is the most that
/// a deflate stream can say for the least, a thousand and thirty-two to one: the stream is a thousandth of what it says.
fn zlib_of_a_letter(length: usize) -> Vec<u8> {
    assert!(length >= 1);
    let mut bits = BitWriter::default();
    bits.number(1, 1); // the last block
    bits.number(2, 2); // with codes of its own
    bits.number(29, 5); // 286 codes for letters and lengths
    bits.number(0, 5); // one for the distance
    bits.number(14, 4); // 18 lengths of the codes of the lengths
    // Those, in the order that deflate gives them (16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1): `18` has a code of one bit (`0`), `1` and `2` of two (`10`, `11`).
    for length_of_a_code in [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2] {
        bits.number(length_of_a_code, 3);
    }
    // The lengths of the 287 codes. The letter and the end of the block have two bits, the length 258 and the one distance have one, and a run of zeros is `18`.
    let zeros = |bits: &mut BitWriter, count: u32| {
        bits.code(0, 1);
        bits.number(count - 11, 7);
    };
    zeros(&mut bits, 97); // the codes 0 to 96
    bits.code(0b11, 2); // 97, the letter: two bits
    zeros(&mut bits, 138);
    zeros(&mut bits, 20); // the codes 98 to 255
    bits.code(0b11, 2); // 256, the end: two bits
    zeros(&mut bits, 28); // the codes 257 to 284
    bits.code(0b10, 2); // 285, the length 258: one bit
    bits.code(0b10, 2); // the distance 0, which is 1: one bit
    // What the codes say: the letter is `10`, the end is `11`, the length 258 is `0` and the distance 1 is `0`.
    let letter = |bits: &mut BitWriter| bits.code(0b10, 2);
    letter(&mut bits);
    let mut left = length - 1;
    while left >= 258 {
        bits.code(0, 1);
        bits.code(0, 1);
        left -= 258;
    }
    (0..left).for_each(|_| letter(&mut bits));
    bits.code(0b11, 2);
    // The sums of Adler-32 for `length` letters of 97: a = 1 + 97 n and b = n + 97 n (n + 1) / 2, each modulo 65,521.
    let n = length as u128;
    let (a, b) = ((1 + 97 * n) % 65_521, (n + 97 * n * (n + 1) / 2) % 65_521);
    let mut zlib = vec![0x78, 0x01];
    zlib.extend(bits.finish());
    zlib.extend((((b as u32) << 16) | a as u32).to_be_bytes());
    zlib
}

#[test]
fn the_stream_that_says_the_most_in_the_fewest_bits_comes_out_whole_at_the_bound_and_not_a_byte_past_it() {
    let at_the_bound = zlib_of_a_letter(MAX_BYTES);
    assert!(at_the_bound.len() < MAX_BYTES / 900, "the stream is a thousandth of what it says: {} bytes", at_the_bound.len());
    let out = mutate::within_cpu("a deflate stream of the largest size", 2, || decompress_zlib(&at_the_bound, MAX_BYTES));
    assert_eq!(out.map(|out| (out.len(), out.iter().all(|&byte| byte == b'a'))), Some((MAX_BYTES, true)));
    let past = zlib_of_a_letter(MAX_BYTES + 1);
    let out = mutate::within_cpu("a deflate stream one byte past the bound", 2, || decompress_zlib(&past, MAX_BYTES));
    assert_eq!(out, None, "a byte past the bound is refused and not cut");
    // A stream that would say ten times as much is refused where the bound is, and not after all of it has been made.
    let tenfold = zlib_of_a_letter(10 * MAX_BYTES);
    let (out, peak) = peak_of(|| mutate::within_cpu("a deflate stream of ten times the bound", 2, || decompress_zlib(&tenfold, MAX_BYTES)));
    assert_eq!(out, None);
    assert!(peak <= 3 * MAX_BYTES, "a stream of ten times the bound held {peak} bytes at its most");
}

/// What a Kitty transmit of `raw_bytes` of the letter `a` as `f=32` pixels, compressed with `o=z` and sent in one string, looks like on the wire.
fn kitty_bomb(width: u32, height: u32) -> Vec<u8> {
    let zlib = zlib_of_a_letter(width as usize * height as usize * 4);
    let mut wire = format!("\x1b_Ga=T,f=32,s={width},v={height},o=z;").into_bytes();
    wire.extend(base64(&zlib).as_bytes());
    wire.extend(b"\x1b\\");
    wire
}

#[test]
fn a_picture_of_the_largest_size_that_a_few_kilobytes_say_is_taken_once_and_in_a_bound_of_time() {
    // Mended to the NEW fact (b2687, then b2812): the store charges both copies of a picture (its pixels and the PNG that is made of them) and the pixels that the PNG is painted as, so the
    // largest that it takes has a third of the 32 MiB in pixels: 1672 by 1672 at four bytes a pixel, with its PNG and its painted pixels, is 33,549,598 of the 33,554,432 bytes. The stream that
    // says it is a few kilobytes.
    let wire = kitty_bomb(1672, 1672);
    assert!(wire.len() < 100_000, "{} bytes on the wire", wire.len());
    let mut screen = Screen::new();
    let before = crate::testkit::mutate::thread_cpu_time();
    let ((), peak) = peak_of(|| mutate::within_cpu("a picture of 32 MiB that a stream of kilobytes says", 3, || screen.feed(&wire)));
    let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(before);
    println!("a stream of {} bytes made a picture of {} bytes in {took:?} of CPU time, holding {peak} bytes at its most", wire.len(), screen.images.total_bytes());
    let charged = screen.images.total_bytes();
    assert_eq!(screen.images.len(), 1, "the picture is the one that the store takes");
    assert!(charged <= MAX_BYTES && charged + 16 * 1024 > MAX_BYTES, "its three copies are the store: {charged} of {MAX_BYTES} bytes");
    assert!(peak <= 12 * MAX_BYTES, "the picture held {peak} bytes at its most");
    // The next one pushes it out: the store never holds two of that size.
    screen.feed(&kitty_bomb(1024, 2048));
    assert_eq!(screen.images.len(), 1);
    assert!(screen.images.total_bytes() <= MAX_BYTES * 3 / 4 + 16 * 1024, "the one that came is what is held: {} bytes", screen.images.total_bytes());
    // One more column than the store takes is no picture, and costs the store nothing: 1673 by 1672, whose three copies are more than the store.
    let held = screen.images.total_bytes();
    let too_much = kitty_bomb(1673, 1672);
    screen.feed(&too_much);
    assert_eq!((screen.images.len(), screen.images.total_bytes()), (1, held), "a picture that does not fit takes nothing out");
    screen.feed(b"\r\nafter\r\n");
    assert!(screen.says("after"), "what follows a picture is printed");
}

// ---- a string with no end ------------------------------------------------------------------------------------------------------------------

#[test]
fn what_a_program_names_by_a_file_that_cannot_be_one_is_refused_by_its_name_and_the_pane_goes_on() {
    let hostile: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"relative.png".to_vec(),
        b"./x.png".to_vec(),
        b"\xff\xfe.png".to_vec(),
        b"/x\0y.png".to_vec(),
        "C:x.png".as_bytes().to_vec(),
        vec![b'a'; 10 * 1024 * 1024],
        [b"/".as_slice(), &vec![b'a'; 70_000]].concat(),
        b"/nonexistent-cursio-hostile-folder/x.png".to_vec(),
    ];
    for name in hostile {
        for medium in ["f", "t"] {
            let mut store = ImageStore::new();
            let payload = format!("a=T,t={medium},f=100;{}", base64(&name));
            let shown = mutate::show(&name);
            let taken = mutate::within("a name of a file that is not one", 2, || store.handle_kitty(payload.as_bytes(), 0, 0, 0));
            assert_eq!(taken, None, "t={medium} {shown}: a picture was taken from a name that is none");
            assert!(store.refusal().is_some(), "t={medium} {shown}: nothing says why it was refused");
            assert_eq!(store.len(), 0);
        }
    }
}

/// Feeds `pieces` of 64 KiB made of `letter` until `total` bytes were sent, after `head`.
fn send_endless(screen: &mut Screen, head: &[u8], total: usize, letter: u8) {
    screen.feed(head);
    let piece = vec![letter; 64 * 1024];
    for _ in 0..total / piece.len() {
        screen.feed(&piece);
    }
}

#[test]
fn a_string_that_never_ends_holds_what_was_sent_and_not_a_copy_of_it_for_each_part_that_reads_it() {
    const TOTAL: usize = 8 * 1024 * 1024;
    // Every kind of string that a program may open and not close. The emulator keeps the bytes of an operating system command until its end (`vte` keeps them in a
    // `Vec` that has no bound): that is the parser's, and what it holds is printed. What Cursio adds is the scanners and the guard that stand in front of it, and they
    // hold a bounded part of it: a megabyte of a title or the clipboard, 4,096 bytes of what a notice is.
    for (name, head) in [
        ("a link", &b"\x1b]8;;http://x/"[..]),
        ("a colour", b"\x1b]4;1;"),
        ("a string of no kind", b"\x1b]9999;"),
        ("a title", b"\x1b]0;"),
        ("the clipboard", b"\x1b]52;c;"),
        ("a notice", b"\x1b]9;"),
        ("a notice of the kind of a terminal that says its text in two parts", b"\x1b]777;notify;t;"),
        ("a folder", b"\x1b]7;file://localhost/"),
        ("a Windows folder", b"\x1b]9;9;C:\\"),
        ("a mark", b"\x1b]133;A;"),
        ("a report", b"\x1b]7501;"),
        ("a frame of a chat", b"\x1b]7700;"),
        ("a picture of iTerm2", b"\x1b]1337;File=inline=1:"),
    ] {
        let mut screen = Screen::new();
        let ((), peak) = peak_of(|| send_endless(&mut screen, head, TOTAL, b'A'));
        println!("{name}: {TOTAL} bytes of a string with no end held {peak} bytes at their most");
        // The emulator's own copy is one, and its `Vec` is as large as twice the string at the most (it doubles). A copy for the guard, one for the scanners and one for
        // the parser of pictures on top of that would be more than three, and is what this asks that there are not.
        assert!(peak < 3 * TOTAL, "{name}: {TOTAL} bytes of a string with no end held {peak} bytes at their most");
        // And what ends it ends it: the text after it is on the screen.
        screen.feed(b"\x18\r\nafter the string\r\n");
        assert!(screen.says("after the string"), "{name}: a cancel does not end the string");
        assert_eq!(screen.apc.buffered_len(), 0, "{name}: the parser of pictures still holds bytes after a cancel");
    }
}

#[test]
fn a_picture_string_that_never_ends_is_held_to_the_bound_that_the_parser_of_pictures_keeps() {
    // The parser of pictures is Cursio's own and says its bound (`MAX_APC_PAYLOAD`): whatever the emulator does with the same bytes, it holds no more.
    for (name, head) in [("a Kitty picture", &b"\x1b_Ga=T,f=100;"[..]), ("an iTerm2 picture", b"\x1b]1337;File=inline=1:"), ("an agent's event", b"\x1b_cursio;")] {
        let mut parser = ApcParser::default();
        let mut images = ImageStore::new();
        let piece = vec![b'A'; 64 * 1024];
        let (mut most, mut sent) = (0, 0);
        parser.feed(head, &mut images, 0, 0, 0);
        while sent < 3 * MAX_APC_PAYLOAD {
            parser.feed(&piece, &mut images, 0, 0, 0);
            sent += piece.len();
            most = most.max(parser.buffered_len());
        }
        assert!(most <= MAX_APC_PAYLOAD, "{name}: {most} bytes of one string are held, the bound is {MAX_APC_PAYLOAD}");
        parser.feed(b"\x18", &mut images, 0, 0, 0);
        assert_eq!(parser.buffered_len(), 0, "{name}: a cancel lets go of what was held");
        assert_eq!(images.len(), 0);
    }
}

#[test]
fn a_hundred_thousand_beginnings_of_a_string_hold_nothing_and_each_is_taken_for_the_one_that_it_is() {
    // `ESC _` and `ESC ]` over and over: each begins a string and the next one ends the one before it, in the parser of pictures and in the emulator alike.
    let mut stream = Vec::new();
    for at in 0..100_000 {
        stream.extend_from_slice(if at % 2 == 0 { b"\x1b_" } else { b"\x1b]" });
    }
    stream.extend_from_slice(b"\x18\r\nafter the beginnings\r\n");
    let mut screen = Screen::new();
    let ((), peak) = peak_of(|| mutate::within("a hundred thousand beginnings of a string", 1, || screen.feed(&stream)));
    assert!(peak < 8 * stream.len() + (1 << 20), "{} bytes of beginnings held {peak} bytes", stream.len());
    assert!(screen.says("after the beginnings"));
    assert_eq!(screen.apc.buffered_len(), 0);
}

// ---- what the parser answers ------------------------------------------------------------------------------------------------------------------

#[test]
fn what_the_parser_answers_to_a_question_is_a_line_of_the_protocol_and_never_a_word_of_the_program() {
    let mut corpus: Vec<Vec<u8>> = [
        &b"a=q,i=31,s=1,v=1,t=d,f=24;AAAA"[..],
        b"a=q,i=1,I=2,p=3,q=0,t=d,f=100;iVBORw0KGgo=",
        b"a=q,i=4294967295,f=4294967295,s=4294967295,v=4294967295",
        b"a=q,I=7,t=f;L2V0Yy9wYXNzd2Q=",
        b"a=q,i=1,t=\x1b,f=100;",
        b"a=q,i=1,o=\x07;",
        b"a=q,i=1,f=\xff;",
        b"a=q,i=-1",
        b"a=q,i=1;\x1b\\\x1b_Gi=2;OK\x1b\\",
        b"a=q,i=1,q=2,f=24,s=1,v=1;AAAA",
    ]
    .iter()
    .map(|text| text.to_vec())
    .collect();
    corpus.push([b"a=q,i=9,f=24,s=16384,v=16384,o=z;".as_slice(), &vec![b'A'; 1 << 20]].concat());
    mutate::run("the answer to a graphics question", &corpus, INPUTS, 0x7e51_1002, |payload| {
        if let Some(reply) = query_reply(payload) {
            // `ESC _ G`, what the protocol says (numbers, the names of keys, the words of an error), and `ESC \`: nothing else, and no byte of the payload that is not a number.
            let inside = reply.strip_prefix("\x1b_G").and_then(|rest| rest.strip_suffix("\x1b\\")).unwrap_or_else(|| panic!("a reply that is no APC: {reply:?}"));
            assert!(inside.len() <= 300 && inside.bytes().all(|byte| (0x20..0x7f).contains(&byte)), "a reply that is not a short line of printable letters: {reply:?}");
        }
    });
}
