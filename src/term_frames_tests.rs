//! What a stream leaves on a pane, wherever the reads of the pipe end, where the stream holds a synchronized update, a letter that is cut or malformed, a picture longer than its bound, a resize,
//! a cancel or the painting that a console of Windows makes after a resize. A pipe gives what it holds when it is read, and that is not where a letter, a sequence, an update or a painting ends:
//! the same bytes reach the parsers as one read or as many. The parsers that the window and the server both run (`osc::advance`, and in front of the emulator the guard of titles, the letters that a read
//! ends in the middle of, the painting of a console that a read ends in the middle of, and the synchronized updates of the emulator; the scanner of pictures where the stream has one) must leave the
//! same pane whatever the cuts. Each test writes out the bytes of its own stream (nothing is read from a program, a file or the clock), reads it once whole, and again in every way that a few cuts
//! allow (`alike`), and asks that each pane be the one that the whole read made: all of its rows and history, the look of each cell, the cursor, the modes and what the emulator told (`Pane::picture`).
//! Then the test says what the whole read must show, so that "the same wherever it is cut" is never "the same and wrong": no letter of the text is lost. The time of an update that has no end is
//! given by the test (`Then::Timer`, which is what `Sink::expire_sync` and the server do), so no test waits for a clock.

use crate::os_pty;
use crate::term_images::{ApcParser, ImageStore, MAX_APC_PAYLOAD};
use crate::term_stream_replay_tests::Pane;
use crate::testkit::alloc::peak_of;
use crate::testkit::mutate::{self, Rng};

/// The beginning and the end of a synchronized update.
const BSU: &str = "\x1b[?2026h";
const ESU: &str = "\x1b[?2026l";
const SEED: u64 = 0x2026_1218;

/// What happens after a part of a stream was read.
#[derive(Clone, Copy)]
enum Then {
    Nothing,
    /// The time of an update that has no end is over: whoever holds the parser ends the update (`stop_sync`), as the window and the server do.
    Timer,
    /// The pane is given another size (columns, rows), as the window and the server give it.
    Resize(usize, usize),
}

/// A part of a stream, and what happens after it was read.
struct Part {
    bytes: Vec<u8>,
    then: Then,
    /// Whether the cuts are made in it: a part that only sets the stage is read whole.
    cut: bool,
}

fn part(bytes: impl AsRef<[u8]>, then: Then) -> Part {
    Part { bytes: bytes.as_ref().to_vec(), then, cut: true }
}

fn stage(bytes: impl AsRef<[u8]>, then: Then) -> Part {
    Part { bytes: bytes.as_ref().to_vec(), then, cut: false }
}

/// The time of an update is over, if one is open.
fn timer(pane: &mut Pane) {
    if pane.parser.sync_timeout().sync_timeout().is_some() {
        pane.parser.stop_sync(&mut pane.term);
    }
}

/// Where the reads of a part end: the reads that it gives for the number of the part and its bytes.
type Cut<'a> = dyn FnMut(usize, &[u8]) -> Vec<Vec<u8>> + 'a;

/// The pane that `parts` make when each is read as `cut` says. A console is resized after the bytes of the part before it were read, and the time of an update that is still open is over at the end.
fn run(columns: usize, lines: usize, parts: &[Part], cut: &mut Cut<'_>) -> Pane {
    let mut pane = Pane::new(columns, lines, 100);
    for (number, part) in parts.iter().enumerate() {
        for read in cut(number, &part.bytes).iter().filter(|read| !read.is_empty()) {
            pane.read(read);
        }
        match part.then {
            Then::Nothing => {}
            Then::Timer => timer(&mut pane),
            Then::Resize(columns, rows) => os_pty::resize_grid(&mut pane.term, columns, rows),
        }
    }
    for _ in 0..4 {
        timer(&mut pane);
    }
    pane
}

/// Where two pictures of a pane first differ, if they do.
fn differs(want: &str, got: &str) -> Option<String> {
    (want != got).then(|| {
        let at = want.lines().zip(got.lines()).position(|(a, b)| a != b).unwrap_or(want.lines().count().min(got.lines().count()));
        format!("the whole read made {:?} where this made {:?}", want.lines().nth(at), got.lines().nth(at))
    })
}

/// The pane that the whole read makes, and what each other way of reading the stream makes differently from it: two reads cut at each byte of each part, three reads that are cut within a few bytes of each
/// other (a sequence of eight bytes is in three pieces), a byte at a time, and reads that a seed cuts at random.
fn alike(columns: usize, lines: usize, parts: &[Part]) -> (Pane, Vec<String>) {
    let whole = run(columns, lines, parts, &mut |_, bytes| vec![bytes.to_vec()]);
    let want = whole.picture();
    let mut found = Vec::new();
    for (number, part) in parts.iter().enumerate().filter(|(_, part)| part.cut) {
        let len = part.bytes.len();
        for at in 0..=len {
            let got = run(columns, lines, parts, &mut |n, bytes| if n == number { vec![bytes[..at].to_vec(), bytes[at..].to_vec()] } else { vec![bytes.to_vec()] }).picture();
            found.extend(differs(&want, &got).map(|why| format!("part {number} in two reads, cut at {at}: {why}")));
            for second in at + 1..=(at + 9).min(len) {
                let got = run(columns, lines, parts, &mut |n, bytes| {
                    if n == number { vec![bytes[..at].to_vec(), bytes[at..second].to_vec(), bytes[second..].to_vec()] } else { vec![bytes.to_vec()] }
                })
                .picture();
                found.extend(differs(&want, &got).map(|why| format!("part {number} in three reads, cut at {at} and {second}: {why}")));
            }
        }
    }
    let got = run(columns, lines, parts, &mut |_, bytes| bytes.chunks(1).map(<[u8]>::to_vec).collect()).picture();
    found.extend(differs(&want, &got).map(|why| format!("a byte at a time: {why}")));
    let mut rng = Rng::new(SEED ^ want.len() as u64);
    for round in 0..40 {
        let got = run(columns, lines, parts, &mut |_, bytes| mutate::pieces(&mut rng, bytes).into_iter().map(<[u8]>::to_vec).collect()).picture();
        found.extend(differs(&want, &got).map(|why| format!("random cuts, round {round}: {why}")));
    }
    let more = found.len().saturating_sub(5);
    found.truncate(5);
    if more > 0 {
        found.push(format!("and {more} more ways of reading it differ"));
    }
    (whole, found)
}

/// The rows of the history and of the screen that have letters on them, oldest first, as the pane shows them (a letter with its marks).
fn rows(pane: &Pane) -> Vec<String> {
    pane.text().lines().filter(|row| !row.is_empty()).map(str::to_string).collect()
}

fn texts(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| row.to_string()).collect()
}

/// `alike`, and the rows of the whole read set against `want` where there is something that they must be; each problem says what it was found in.
fn judge(name: &str, columns: usize, lines: usize, parts: &[Part], want: Option<Vec<String>>) -> (Pane, Vec<String>) {
    let (pane, mut problems) = alike(columns, lines, parts);
    if let Some(want) = want {
        let got = rows(&pane);
        if got != want {
            problems.push(format!("the rows of the whole read are {got:?}, not {want:?}"));
        }
    }
    (pane, problems.into_iter().map(|problem| format!("{name}: {problem}")).collect())
}

fn none_of(problems: &[String]) {
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

// ---- letters that a synchronized update does not take -------------------------------------------------------------------------------------

#[test]
fn a_letter_is_whole_wherever_the_reads_end_around_a_synchronized_update() {
    let mut problems = Vec::new();
    // Two bytes, three, four, a letter of two cells, a letter with an accent of its own, an emoji with a variation selector, two emoji that a joiner makes one.
    for letter in ["\u{e9}", "\u{20ac}", "\u{1F600}", "\u{44f}", "e\u{301}", "\u{65e5}", "\u{2764}\u{fe0f}", "\u{1F468}\u{200d}\u{1F4BB}"] {
        let stream = format!("x{letter}{BSU}{letter}{letter}{ESU}{letter}{BSU}{letter}\r\n{ESU}{letter}z\r\nend");
        let want = vec![format!("x{}", letter.repeat(5)), format!("{letter}z"), "end".to_string()];
        problems.extend(judge(&format!("the letter {letter:?}"), 40, 6, &[part(stream, Then::Nothing)], Some(want)).1);
    }
    none_of(&problems);
}

/// Bytes that are no letter, the name of what they are, and the letter that is one all the same where there is such a letter in them.
const TAILS: [(&str, &[u8], &str); 14] = [
    ("a euro that is cut", b"\xe2\x82", ""),
    ("an emoji that is cut", b"\xf0\x9f\x98", ""),
    ("a lead of two bytes alone", b"\xc3", ""),
    ("a continuation alone", b"\x80", ""),
    ("two continuations", b"\x80\xbf", ""),
    ("a NUL that is overlong", b"\xc0\x80", ""),
    ("a letter of three bytes that is overlong", b"\xe0\x80\x80", ""),
    ("a surrogate", b"\xed\xa0\x80", ""),
    ("a letter beyond Unicode", b"\xf4\x90\x80\x80", ""),
    ("a lead that no letter has", b"\xf5", ""),
    ("a byte that is no part of a letter", b"\xff", ""),
    ("a euro that is cut by a lead", b"\xe2\x82\xc3", ""),
    ("a euro that is cut by a whole letter", b"\xe2\x82\xc3\xa9", "\u{e9}"),
    ("two leads", b"\xc3\xc3", ""),
];

#[test]
fn bytes_that_are_no_letter_by_a_synchronized_update_leave_the_letters_around_them_wherever_the_reads_end() {
    let mut problems = Vec::new();
    for (name, tail, valid) in TAILS {
        let shapes: [(&str, Vec<u8>, Vec<String>); 6] = [
            ("before the end of an update", [format!("x{BSU}a").as_bytes(), tail, format!("{ESU}b\r\nend").as_bytes()].concat(), vec![format!("xa{valid}b"), "end".to_string()]),
            ("before the beginning of an update", [b"x".as_slice(), tail, format!("{BSU}a{ESU}b\r\nend").as_bytes()].concat(), vec![format!("x{valid}ab"), "end".to_string()]),
            ("among the letters of an update", [format!("{BSU}a").as_bytes(), tail, format!("b{ESU}\r\nend").as_bytes()].concat(), vec![format!("a{valid}b"), "end".to_string()]),
            ("at the end of the stream", [format!("x{BSU}a{ESU}").as_bytes(), tail].concat(), vec![format!("xa{valid}")]),
            ("at the beginning of an update", [format!("x{BSU}").as_bytes(), tail, format!("a{ESU}\r\nend").as_bytes()].concat(), vec![format!("x{valid}a"), "end".to_string()]),
            ("right before the end of an update", [format!("x{BSU}a").as_bytes(), tail, format!("{ESU}\r\nend").as_bytes()].concat(), vec![format!("xa{valid}"), "end".to_string()]),
        ];
        for (shape, stream, want) in shapes {
            // Where a piece is malformed the emulator shows a replacement for it; what is asked is that the letters around it, and the letter that is one, are there.
            let (pane, found) = judge(&format!("{name}, {shape}"), 30, 6, &[part(stream, Then::Nothing)], None);
            problems.extend(found);
            let shown: Vec<String> = rows(&pane).iter().map(|row| row.replace('\u{fffd}', "")).collect();
            if shown != want {
                problems.push(format!("{name}, {shape}: the rows without the replacements are {shown:?}, not {want:?}"));
            }
        }
    }
    none_of(&problems);
}

// ---- the painting that a console makes after a resize ------------------------------------------------------------------------------------

/// The rows `line {n} x{mark}` for the lines `from` to `to`.
fn lines(from: usize, to: usize, mark: &str) -> Vec<String> {
    (from..=to).map(|n| format!("line {n} x{mark}")).collect()
}

/// What a console of Windows paints: the cursor hidden, `ESC [ H`, each of the `height` rows (the ones that have no letters empty) cleared to its end, and the cursor put back, in the row after the
/// last that has letters, and shown.
fn painting(rows: &[String], height: usize) -> String {
    let mut bytes = String::from("\x1b[?25l\x1b[H");
    for row in 0..height {
        if row > 0 {
            bytes.push_str("\r\n");
        }
        bytes.push_str(rows.get(row).map_or("", String::as_str));
        bytes.push_str("\x1b[K");
    }
    bytes.push_str(&format!("\x1b[{};1H\x1b[?25h", rows.len() + 1));
    bytes
}

/// A pane of six rows that printed twenty lines and was given nine rows: the lines 16 to 20 are on its screen, and 1 to 15 are above it. A console that has read the new size paints the rows it
/// has from the top, and a line more has scrolled off its top by then (the program printed while the console had its old size), so it paints from the line 17: the line 16 is in the history
/// of the grid only if it was put there before the painting wrote over it (`os_pty::mend`).
fn twenty_lines(mark: &str) -> Part {
    let mut text = String::new();
    for line in lines(1, 20, mark) {
        text.push_str(&line);
        text.push_str("\r\n");
    }
    stage(text, Then::Resize(20, 9))
}

#[test]
fn the_lines_that_scroll_off_a_console_while_it_reads_its_size_are_kept_when_it_paints_once_more_and_once_more() {
    let mut problems = Vec::new();
    let first = painting(&lines(17, 20, ""), 9);
    // The same painting, and one after a line more was printed.
    let later = painting(&lines(18, 21, ""), 9);
    let scenarios: [(&str, Vec<Part>, usize); 5] = [
        ("a painting", vec![twenty_lines(""), part(&first, Then::Nothing)], 20),
        ("the same painting twice", vec![twenty_lines(""), part(&first, Then::Nothing), part(&first, Then::Nothing)], 20),
        ("a painting and one of a line later", vec![twenty_lines(""), part(&first, Then::Nothing), part(later, Then::Nothing)], 21),
        ("a painting after an update that ran out", vec![twenty_lines(""), part(format!("{BSU}\x1b[9;1Hstatus"), Then::Timer), part(&first, Then::Nothing)], 20),
        (
            "a painting, an update that ran out, and the painting again",
            vec![twenty_lines(""), part(&first, Then::Nothing), part(format!("{BSU}one"), Then::Timer), part(&first, Then::Nothing)],
            20,
        ),
    ];
    for (name, parts, count) in scenarios {
        problems.extend(judge(name, 20, 6, &parts, Some(lines(1, count, ""))).1);
    }
    none_of(&problems);
}

#[test]
fn a_painting_that_an_update_holds_is_the_same_wherever_the_reads_end() {
    // A painting inside an update is not met among the rows of the grid (what it writes over has not been written yet), so what it leaves is not asked: only that it is what one read leaves.
    let mut problems = Vec::new();
    let first = painting(&lines(17, 20, ""), 9);
    let rows_of_it = &first["\x1b[?25l\x1b[H".len()..];
    let scenarios: [(&str, Vec<Part>); 5] = [
        ("a painting inside an update", vec![twenty_lines(""), part(format!("{BSU}{first}{ESU}"), Then::Nothing)]),
        ("an update that has no end over a painting", vec![twenty_lines(""), part(format!("{BSU}{first}"), Then::Timer)]),
        ("an update that begins between the hidden cursor and the first row", vec![twenty_lines(""), part(format!("\x1b[?25l{BSU}\x1b[H{rows_of_it}"), Then::Timer)]),
        ("an update that ends inside a painting", vec![twenty_lines(""), part(format!("{BSU}\x1b[9;1Hstatus{ESU}{first}"), Then::Nothing)]),
        ("an update that begins in a painting", vec![twenty_lines(""), part(format!("{first}{BSU}\x1b[9;1Hstatus"), Then::Timer), part(&first, Then::Nothing)]),
    ];
    for (name, parts) in scenarios {
        problems.extend(judge(name, 20, 6, &parts, None).1);
    }
    none_of(&problems);
}

#[test]
fn a_painting_is_met_among_the_rows_of_the_grid_when_a_letter_has_a_mark_that_the_grid_keeps_with_it() {
    let mut problems = Vec::new();
    // A letter with an accent of its own, a variation selector and a joiner are kept with the letter before them (`zerowidth`), and the painting says them in its text; a letter of two cells and one that is
    // a single character are the rows that were always met.
    for (name, mark) in [
        ("no mark", ""),
        ("an accent of its own", "\u{301}"),
        ("a variation selector", "\u{fe0f}"),
        ("a joiner", "\u{200d}"),
        ("a letter of two cells", "\u{65e5}"),
        ("a letter with its accent in it", "\u{e9}"),
    ] {
        let parts = [twenty_lines(mark), part(painting(&lines(17, 20, mark), 9), Then::Nothing)];
        problems.extend(judge(&format!("rows with {name}"), 20, 6, &parts, Some(lines(1, 20, mark))).1);
    }
    none_of(&problems);
}

// ---- a resize and a cancel in the middle of what is not complete -----------------------------------------------------------------------

/// A stream, the rows that it leaves (none where they are not asked), and what the emulator told: words that must be in the picture of the pane and words that must not.
struct Case {
    name: &'static str,
    parts: Vec<Part>,
    rows: Option<Vec<&'static str>>,
    told: Vec<&'static str>,
    not_told: Vec<&'static str>,
}

#[test]
fn a_resize_or_a_cancel_ends_what_is_complete_and_leaves_what_is_not_wherever_the_reads_end() {
    let big = Then::Resize(24, 8);
    let cases = [
        Case { name: "a letter across a resize", parts: vec![part(b"ab\xe2\x82", big), part(b"\xacc\r\nz", Then::Nothing)], rows: Some(vec!["ab\u{20ac}c", "z"]), told: vec![], not_told: vec![] },
        Case {
            name: "an update across a resize",
            parts: vec![part(format!("x{BSU}held"), big), part(format!(" more{ESU}\r\nend"), Then::Nothing)],
            rows: Some(vec!["xheld more", "end"]),
            told: vec![],
            not_told: vec![],
        },
        Case {
            name: "an update that ran out, and then a resize",
            parts: vec![part(format!("x{BSU}held"), Then::Timer), stage("", big), part("\r\nend", Then::Nothing)],
            rows: Some(vec!["xheld", "end"]),
            told: vec![],
            not_told: vec![],
        },
        Case { name: "a title across a resize", parts: vec![part(b"a\x1b]0;tit", big), part(b"le\x07b", Then::Nothing)], rows: Some(vec!["ab"]), told: vec!["title"], not_told: vec![] },
        Case { name: "a title that a cancel ends", parts: vec![part(b"a\x1b]0;tit", big), part(b"le\x18b", Then::Nothing)], rows: Some(vec!["ab"]), told: vec![], not_told: vec!["Title(", "tit"] },
        Case { name: "a cancel after a title that ended", parts: vec![part(b"a\x1b]0;done\x07", big), part(b"\x18b", Then::Nothing)], rows: Some(vec!["ab"]), told: vec!["done"], not_told: vec![] },
        Case {
            name: "a cancel that ends only the string that it is in",
            parts: vec![part(b"\x1b]0;first\x07\x1b]0;second", big), part(b"\x18b", Then::Nothing)],
            rows: Some(vec!["b"]),
            told: vec!["first"],
            not_told: vec!["second"],
        },
        Case { name: "a cancel in a sequence across a resize", parts: vec![part(b"a\x1b[3", big), part(b"\x18b\r\nc", Then::Nothing)], rows: Some(vec!["ab", "c"]), told: vec![], not_told: vec![] },
        Case {
            name: "a cancel in an update across a resize",
            parts: vec![part(format!("a{BSU}x\x1b[3"), big), part(format!("\x18y{ESU}b"), Then::Nothing)],
            rows: Some(vec!["axyb"]),
            told: vec![],
            not_told: vec![],
        },
        Case { name: "a picture across a resize", parts: vec![part(b"a\x1b_Ga=T,f=100;AAAA", big), part(b"AAAA\x1b\\b", Then::Nothing)], rows: Some(vec!["ab"]), told: vec![], not_told: vec![] },
        // What the emulator draws for a substitute is its own: the pane must be the same wherever the reads end.
        Case { name: "a substitute in a string across a resize", parts: vec![part(b"a\x1b]8;;http://x", big), part(b"\x1ab\r\nc", Then::Nothing)], rows: None, told: vec![], not_told: vec![] },
    ];
    let mut problems = Vec::new();
    for case in cases {
        let (pane, found) = judge(case.name, 20, 6, &case.parts, case.rows.as_deref().map(texts));
        problems.extend(found);
        let picture = pane.picture();
        for word in case.told {
            if !picture.contains(word) {
                problems.push(format!("{}: the emulator did not tell {word:?}\n{picture}", case.name));
            }
        }
        for word in case.not_told {
            if picture.contains(word) {
                problems.push(format!("{}: the emulator told {word:?}\n{picture}", case.name));
            }
        }
    }
    none_of(&problems);
}

// ---- a picture that is longer than its bound ---------------------------------------------------------------------------------------------

/// A picture of Kitty (`ESC _ G`) or of iTerm2 (`ESC ] 1337`) whose data is `size` letters, ended by `end`.
fn escape_of(kind: &str, size: usize, end: &[u8]) -> Vec<u8> {
    let mut bytes = if kind == "kitty" { b"\x1b_Ga=T,f=100,i=1;".to_vec() } else { b"\x1b]1337;File=inline=1:".to_vec() };
    bytes.extend(std::iter::repeat_n(b'A', size));
    bytes.extend_from_slice(end);
    bytes
}

/// How the string of a picture can end, by the name of the end and its bytes. The scanner of pictures ends a string at `BEL` as well as at `ESC \`, but the emulator ends an APC string (the picture
/// of Kitty) at `ESC \` only: a `BEL` is a part of it, and the text after it is still inside the string for the emulator, whatever the reads. That is not what is asked here, where the end of a picture
/// is an end for both; an OSC string (the picture of iTerm2) ends at either.
fn ends_of(kind: &str) -> Vec<(&'static str, &'static [u8])> {
    let mut ends = vec![("ST", &b"\x1b\\"[..])];
    if kind != "kitty" {
        ends.push(("BEL", &b"\x07"[..]));
    }
    ends
}

/// What the scanner of pictures and the emulator leave of `reads`, as the window feeds them, the time of an update being over at the end, and the most that was held at once.
fn read_pictures(reads: &[&[u8]]) -> (Pane, ApcParser, ImageStore, usize) {
    let mut pane = Pane::new(60, 8, 50);
    let mut apc = ApcParser::default();
    let mut images = ImageStore::new();
    let ((), peak) = peak_of(|| {
        for read in reads {
            apc.advance(&mut pane.parser, &mut pane.term, &mut pane.taps, &mut images, read);
        }
        timer(&mut pane);
    });
    (pane, apc, images, peak)
}

#[test]
fn a_picture_longer_than_the_bound_is_left_out_and_the_text_after_it_is_shown_wherever_the_reads_end() {
    let mut problems = Vec::new();
    for kind in ["kitty", "iterm"] {
        for size in [64 * 1024 + 5, (1 << 20) + 30, MAX_APC_PAYLOAD + 100] {
            for (end_name, end) in ends_of(kind) {
                for update in [false, true] {
                    let mut stream = b"before\r\n".to_vec();
                    if update {
                        stream.extend_from_slice(BSU.as_bytes());
                    }
                    stream.extend_from_slice(&escape_of(kind, size, end));
                    if update {
                        stream.extend_from_slice(ESU.as_bytes());
                    }
                    stream.extend_from_slice(b"\r\nafter text\r\n");
                    let name = format!("a {kind} picture of {size} letters ended by {end_name}{}", if update { ", in an update" } else { "" });
                    // One read, the reads of the window (64 KiB), reads of a round size and of a size that is none, and, where it is not long, reads of a few thousand bytes.
                    let mut sizes = vec![stream.len(), 64 * 1024, 100_000, 7_919];
                    if size > (1 << 20) + 30 {
                        sizes.pop();
                    }
                    let mut first: Option<String> = None;
                    for read_size in sizes {
                        let reads: Vec<&[u8]> = stream.chunks(read_size).collect();
                        let (pane, apc, images, peak) = read_pictures(&reads);
                        let here = format!("{name}, reads of {read_size}");
                        if rows(&pane) != ["before", "after text"] {
                            problems.push(format!("{here}: the rows are {:?}", rows(&pane)));
                        }
                        if apc.buffered_len() != 0 {
                            problems.push(format!("{here}: the scanner of pictures still holds {} bytes", apc.buffered_len()));
                        }
                        if !pane.taps.pending().is_empty() {
                            problems.push(format!("{here}: the scanner of strings still holds {} bytes", pane.taps.pending().len()));
                        }
                        if size > MAX_APC_PAYLOAD && !images.is_empty() {
                            problems.push(format!("{here}: a picture longer than the bound was taken"));
                        }
                        // The emulator keeps the string that it is given, and a read that holds it whole is copied a few times on its way to it (an update holds back to two megabytes of bytes): a copy of the
                        // string for each read that gave a part of it would be more than that.
                        if peak > 6 * stream.len() + (2 << 20) {
                            problems.push(format!("{here}: {peak} bytes were held at once, for a stream of {}", stream.len()));
                        }
                        let picture = pane.picture();
                        let want = first.get_or_insert_with(|| picture.clone());
                        if *want != picture {
                            problems.push(format!("{here}: {}", differs(want, &picture).unwrap_or_default()));
                        }
                    }
                }
            }
        }
    }
    none_of(&problems);
}

#[test]
fn the_end_of_a_picture_is_met_wherever_the_reads_cut_it() {
    let mut problems = Vec::new();
    for kind in ["kitty", "iterm"] {
        for (end_name, end) in ends_of(kind) {
            for size in [1000, MAX_APC_PAYLOAD - 20, MAX_APC_PAYLOAD + 20] {
                let mut stream = b"before\r\n".to_vec();
                stream.extend_from_slice(&escape_of(kind, size, end));
                stream.extend_from_slice(b"\r\nafter text\r\n");
                let ends = stream.len() - b"\r\nafter text\r\n".len();
                // Before the end, and inside it where it is two bytes (a read that ends with the escape of the end and one that begins with the backslash).
                for cut in [ends - end.len(), ends - 1] {
                    let (pane, apc, _, _) = read_pictures(&[&stream[..cut], &stream[cut..]]);
                    let here = format!("a {kind} picture of {size} letters ended by {end_name}, cut at {cut} of {}", stream.len());
                    if rows(&pane) != ["before", "after text"] {
                        problems.push(format!("{here}: the rows are {:?}", rows(&pane)));
                    }
                    if apc.buffered_len() != 0 {
                        problems.push(format!("{here}: the scanner of pictures still holds {} bytes", apc.buffered_len()));
                    }
                }
            }
        }
    }
    none_of(&problems);
}

// ---- streams that a seed makes -------------------------------------------------------------------------------------------------------------

#[test]
fn streams_that_a_seed_makes_of_letters_updates_titles_and_cancels_are_the_same_wherever_the_reads_end() {
    let pieces = [
        "text ", "\u{e9}", "\u{20ac}", "\u{1F600}", "e\u{301}", "\u{65e5}", "\r\n", BSU, ESU, "\x1b]0;a title\x07", "\x1b]2;one\x1b\\", "\x1b]0;torn\x18", "\x1b[31m", "\x1b[0m", "\x1b[2;3Hx", "\x08", "\t",
    ];
    let mut rng = Rng::new(SEED);
    let mut problems = Vec::new();
    for round in 0..12 {
        let stream: String = (0..8 + rng.below(8)).map(|_| pieces[rng.below(pieces.len())]).collect();
        let (_, found) = alike(30, 6, &[part(&stream, Then::Timer)]);
        problems.extend(found.into_iter().map(|problem| format!("round {round}, {}: {problem}", mutate::show(stream.as_bytes()))));
    }
    none_of(&problems);
}
