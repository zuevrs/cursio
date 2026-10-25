//! What Cursio's own reading of a terminal's stream does when the program that prints it means harm, or is a file that somebody
//! `cat`s: bytes made at random, valid sequences with hostile parameters at every size, the same sequence a hundred thousand times,
//! a hundred thousand marks and then a resize, a clear and a trim, marks that a program forged, a title, the clipboard.
//!
//! The terminal model is fed straight (`osc::advance`, as the window and the server both do), with no pty and no window. Each case
//! asks four things of it: it did not panic, it did not take longer than a bound of thread CPU time, what it keeps stayed small, and
//! the pane is sane afterwards (a mark is on a row that is there, a block is made of rows that are there, and the next ordinary line
//! prints once what is open has been cancelled). The generator is `testkit::mutate`, which prints its seed and the input that failed.
//!
//! What the emulator underneath (`alacritty_terminal`, `vte`) does with a stream is not Cursio's to mend: where it goes wrong, the
//! test pins what it does today and says so over the line, so that a new version of it that mends it breaks the pin on purpose.

use crate::cmdblocks::{Blocks, Rows};
use crate::marks;
use crate::osc::{self, Taps};
use crate::testkit::mutate::{self, INPUTS, Rng};
use alacritty_terminal::event::{Event as PtyEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SEED: u64 = 0x7e51_0001;
const BEL: &[u8] = b"\x07";
const ST: &[u8] = b"\x1b\\";
const CAN: &[u8] = b"\x18";

struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

/// What the emulator says to whoever listens: the window, or the server.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<PtyEvent>>>);

impl EventListener for Said {
    fn send_event(&self, event: PtyEvent) {
        self.0.lock().unwrap().push(event);
    }
}

/// A pane as the window and the server both keep one: the emulator, the parser that feeds it and the scanner of what the emulator
/// does not act on (marks, the folder, the version), all given the bytes through `osc::advance`.
struct Pane {
    term: Term<Said>,
    parser: Processor<StdSyncHandler>,
    taps: Taps,
    said: Said,
}

impl Pane {
    fn new(columns: usize, lines: usize, scrollback: usize, osc52: Osc52) -> Pane {
        let said = Said::default();
        let term = Term::new(osc::emulator(scrollback, osc52), &Size { columns, lines }, said.clone());
        let mut taps = Taps::default();
        // The same time on every run: a mark carries it.
        taps.now = Some(1_000);
        Pane { term, parser: Processor::new(), taps, said }
    }

    fn feed(&mut self, bytes: &[u8]) {
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, Some(&self.said), bytes);
    }

    /// What the owner does when a synchronized update that does not end has been held for 150 ms.
    fn settle(&mut self) {
        for _ in 0..8 {
            if self.parser.sync_bytes_count() == 0 {
                return;
            }
            self.parser.stop_sync(&mut self.term);
        }
    }

    fn row(&self, line: i32) -> String {
        let grid = self.term.grid();
        (0..grid.columns()).map(|column| grid[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string()
    }

    /// Every row from the oldest the history has to the last on the screen.
    fn text(&self) -> String {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0).map(|line| self.row(line)).collect::<Vec<_>>().join("\n")
    }

    /// The link on each cell of the rows, as its id and its address.
    fn links(&self) -> Vec<Option<(String, String)>> {
        let grid = self.term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0)
            .flat_map(|line| (0..grid.columns()).map(move |column| (line, column)))
            .map(|(line, column)| grid[Line(line)][Column(column)].hyperlink().map(|link| (link.id().to_string(), link.uri().to_string())))
            .collect()
    }

    /// What the emulator told, taken: the events a window or a server acts on.
    fn told(&self) -> Vec<PtyEvent> {
        std::mem::take(&mut *self.said.0.lock().unwrap())
    }

    /// What the emulator told that a window or a server acts on, as text to compare.
    fn told_text(&self) -> Vec<String> {
        self.told()
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    PtyEvent::Title(_) | PtyEvent::ResetTitle | PtyEvent::PtyWrite(_) | PtyEvent::ClipboardStore(..) | PtyEvent::Bell
                )
            })
            .map(|event| format!("{event:?}"))
            .collect()
    }
}

/// What must hold of any pane, whatever it was given.
fn assert_sane(pane: &Pane, how: &str) {
    let grid = pane.term.grid();
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    for mark in marks::marks(&pane.term) {
        assert!(top <= mark.line && mark.line <= bottom, "{how}: a mark on {:?} when the rows are {top:?} to {bottom:?}", mark.line);
    }
    assert!(pane.taps.finished.len() <= 16, "{how}: {} finished commands are kept", pane.taps.finished.len());
    if let Some(cwd) = &pane.taps.cwd {
        assert!(cwd.len() <= 65_536 && !cwd.chars().any(char::is_control), "{how}: a folder of {} bytes with a control character in it", cwd.len());
    }
    let blocks = Blocks::of(&pane.term);
    let mut last: Option<(Line, Line)> = None;
    for row in top.0..=bottom.0 {
        let Some(block) = blocks.block_at(Line(row)) else { continue };
        let (begins, ends) = (block.prompt_line, block.end_line());
        assert!(top <= begins && begins <= block.command_line, "{how}: a block begins at {begins:?}, its command is at {:?}, rows from {top:?}", block.command_line);
        assert!(block.command_line <= block.command_end && block.command_end <= bottom, "{how}: a command ends at {:?}", block.command_end);
        if let Some((first, end)) = block.output_range {
            assert!(block.command_end < first && first <= end && end <= bottom, "{how}: output {first:?} to {end:?}");
        }
        assert!(begins <= Line(row) && Line(row) <= ends, "{how}: block_at({row}) is a block of {begins:?} to {ends:?}");
        match last {
            Some((_, before)) if before >= begins && last != Some((begins, ends)) => panic!("{how}: blocks overlap at {begins:?}"),
            _ => last = Some((begins, ends)),
        }
    }
}

/// A person with a pane that has hung cancels what is open and resets it: after that, an ordinary line has to print.
fn assert_prints_again(pane: &mut Pane, how: &str) {
    pane.settle();
    pane.feed(b"\x18\x1b\\\x18");
    pane.settle();
    pane.feed(b"\x1bc");
    pane.settle();
    pane.feed(b"READY");
    pane.settle();
    assert!(pane.row(0).starts_with("READY"), "{how}: the next ordinary line did not print, the first row is {:?}", pane.row(0));
}

/// Whether the bytes end in the first part of a letter of more than one byte (a lead byte and some of the bytes that follow it, and not
/// all of them).
fn ends_in_part_of_a_letter(bytes: &[u8]) -> bool {
    let tail = &bytes[bytes.len().saturating_sub(3)..];
    tail.iter().rposition(|&byte| byte >= 0xC0).is_some_and(|at| {
        let have = tail.len() - at;
        let want = match tail[at] {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            _ => 4,
        };
        have < want && tail[at + 1..].iter().all(|byte| (0x80..0xC0).contains(byte))
    })
}

/// A stream cut into the pieces a pipe might make of it gives the pane what the whole of it does.
fn assert_same_in_pieces(input: &[u8], rng: &mut Rng) {
    // A chat frame (`OSC 7700`) is taken out of the stream only when it arrives whole, and what is taken out of the middle of
    // another sequence is then not the same text: nothing that makes one says that it is in a pane.
    if input.windows(4).any(|window| window == b"7700") {
        return;
    }
    let (mut whole, mut cut) = (Pane::new(40, 8, 50, Osc52::CopyPaste), Pane::new(40, 8, 50, Osc52::CopyPaste));
    whole.feed(input);
    whole.settle();
    // No cut is made where a letter is half given: `vte` 0.15 drops the characters after one that is finished in the next read (the pin
    // `a_letter_that_two_reads_share_costs_the_character_after_it`), which is its own and no fact about Cursio's reading.
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for piece in mutate::pieces(rng, input) {
        match parts.last_mut() {
            Some(last) if ends_in_part_of_a_letter(last) => last.extend_from_slice(piece),
            _ => parts.push(piece.to_vec()),
        }
    }
    for part in &parts {
        cut.feed(part);
    }
    cut.settle();
    assert_eq!(whole.text(), cut.text(), "the rows depend on where the stream was cut");
    assert_eq!(marks::marks(&whole.term), marks::marks(&cut.term), "the marks depend on where the stream was cut");
    assert_eq!(whole.taps.cwd, cut.taps.cwd, "the folder depends on where the stream was cut");
    assert_eq!(whole.taps.started, cut.taps.started);
    assert_eq!(whole.taps.finished, cut.taps.finished);
    assert_eq!(whole.told_text(), cut.told_text(), "what the emulator tells depends on where the stream was cut");
}

/// Operating system commands that Cursio acts on or that carry text it keeps, each with hostile parameters.
fn corpus() -> Vec<Vec<u8>> {
    let mut corpus: Vec<Vec<u8>> = [
        // An ordinary session as a shell with integration prints it.
        &b"\x1b]133;A;cursio\x07~/proj main\r\n$ \x1b]133;B;cursio\x07ls\r\n\x1b]133;C;cursio\x07a.txt\r\n\x1b]133;D;0;cursio\x07"[..],
        b"\x1b]133;A\x1b\\> \x1b]133;B\x1b\\x\r\n\x1b]133;C\x1b\\\x1b]133;D;2\x1b\\",
        b"\x1b]133;D;99999999999999999999999\x07\x1b]133;D;-1\x07\x1b]133;D;;;;\x07\x1b]133;D;1;2;3\x07\x1b]133;D\x07\x1b]133;\x07\x1b]133\x07",
        b"\x1b]133;A;k=s\x07\x1b]133;A;k=c\x07\x1b]133;B\x07\x1b]133;B;cursio\x07\x1b]133;C;cursio\x07\x1b]133;A;cursio\x07",
        b"\x1b]7;file://localhost/Users/me/a%20b\x07\x1b]7;file:///%2e%2e/%2e%2e/etc\x1b\\\x1b]7;file://host.example/x\x07\x1b]7;file:///a%00b\x07",
        b"\x1b]7;file:///%\x07\x1b]7;file:///%4\x07\x1b]7;file:///%zz\x07\x1b]7;file://\x07\x1b]7;\x07\x1b]7;file:///\xff\xfe\x07",
        b"\x1b]7770;{\"type\":\"task_start\",\"id\":\"t\",\"title\":\"x\"}\x07\x1b]7770;{\x07\x1b]7770;\x07",
        b"\x1b]7771;{\"line\":\"cd \",\"candidates\":[{\"word\":\"src/\",\"dir\":true}]}\x07\x1b_cursio;complete;line=a\nb\t\x1b\\",
        b"\x1b]0;a title\x07\x1b]2;two\nlines\x07\x1b]0;\x07\x1b]0;a;b;c;d;e;f;g;h;i;j;k;l;m;n;o;p;q;r;s;t\x07\x1b[22t\x1b[23t\x1b[22;1t",
        "\x1b]0;\u{202e}reversed\u{200b}\u{2028}\u{85}\u{7f}\x07".as_bytes(),
        b"\x1b]8;;https://example.com/a b\x1b\\link\x1b]8;;\x1b\\\x1b]8;id=a:id=b:x;file:///etc/passwd\x1b\\x\x1b]8;;\x1b\\",
        b"\x1b]8;id=up65535,c65535,s18446744073709551615,e18446744073709551615,x-2147483648,w%00%ZZ%;cursio-mark:prompt\x1b\\x\r\n",
        b"\x1b]8;id=up1,w/a%20b;cursio-mark:prompt\x1b\\p\r\n\x1b]8;id=up0,c3;cursio-mark:prompt\x1b\\q\r\n\x1b]8;;\x1b\\",
        b"\x1b]52;c;aGk=\x07\x1b]52;c;!!!!\x07\x1b]52;c;?\x07\x1b]52;;aGk=\x1b\\\x1b]52;pc0;//4=\x07\x1b]52;c;A\x07\x1b]52;c;\x07",
        b"\x1b]9;note\x07\x1b]777;notify;t;b\x07\x1b]99;i=1:p=body;x\x1b\\\x1b]1337;File=inline=1:AAAA\x07\x1b]9;4;3;50\x07",
        b"\x1b]4;1;rgb:ff/00/00;?;2;?\x07\x1b]10;?\x07\x1b]11;rgb:zz/zz/zz\x07\x1b]104\x07\x1b]112\x07\x1b]7700;{\"x\":1}\x07",
        b"\x1b[>q\x1b[>0q\x1b[c\x1b[>c\x1b[6n\x1b[14t\x1b[18t\x1b[?2026h\x1b[?2026l\x1b[?2026h",
        b"\x1bP$qm\x1b\\\x1bPq#0;2;0;0;0#0!1000~-\x1b\\\x1b_Gf=24,s=1,v=1;AAAA\x1b\\\x1b^pm\x1b\\\x1bXsos\x1b\\",
        b"\x1b[?1049h\x1b]133;A\x07$ \x1b]133;B\x07x\r\n\x1b[?1049l\x1b[3J\x1b[2J\x1bc\x1b[!p\x1b[1;1r\x1b[999;999H",
        // Numbers that do not fit what they are for, and counts as large as a parameter may be.
        b"\x1b[99999999999999999999;99999999999999999999H\x1b[4294967296;4294967296r\x1b[18446744073709551616A\x1b[?99999999999999999999h",
        b"a\x1b[65535b\x1b[65535S\x1b[65535T\x1b[65535L\x1b[65535M\x1b[65535X\x1b[65535@\x1b[65535P\x1b[8;99999;99999t\x1b[?1049h\x1b[?1049l",
        b"\x1b[0;0;0m\x1b[38;2;999;999;999m\x1b[38;5;999m\x1b[48;2;;;m\x1b[38:2::1:2:3m\x1b[58;2;1;2;3m\x1b[4:9m\x1b[>4;2m\x1b[=5u\x1b[?u",
    ]
    .iter()
    .map(|bytes| bytes.to_vec())
    .collect();
    // Bytes made at random, of the sizes of a read from a pty.
    let mut rng = Rng::new(SEED);
    for len in [1, 7, 64, 500, 2000] {
        corpus.push((0..len).map(|_| rng.word() as u8).collect());
    }
    corpus
}

#[test]
fn random_and_mutated_streams_neither_panic_nor_hang_nor_leave_a_pane_that_does_not_print() {
    let corpus = corpus();
    let mut rng = Rng::new(SEED ^ 0x55);
    let given = mutate::run("osc::advance", &corpus, INPUTS, SEED, |input| {
        let mut pane = Pane::new(40, 8, 50, Osc52::CopyPaste);
        pane.feed(input);
        pane.settle();
        assert_sane(&pane, "whole");
        assert_prints_again(&mut pane, "whole");
        assert_same_in_pieces(input, &mut rng);
    });
    assert!(given >= INPUTS);
}

#[test]
fn the_window_reading_of_the_same_streams_is_as_safe_as_the_servers() {
    // The window's emulator does not let a program ask for the clipboard, and nobody answers for it (`replies` is `None`).
    let corpus = corpus();
    mutate::run("osc::advance (window)", &corpus, INPUTS / 4, SEED ^ 0x77, |input| {
        let mut pane = Pane::new(80, 24, 200, Osc52::OnlyCopy);
        osc::advance(&mut pane.parser, &mut pane.term, &mut pane.taps, None, input);
        pane.settle();
        assert_sane(&pane, "window");
        assert_prints_again(&mut pane, "window");
        assert!(
            pane.told().iter().all(|event| !matches!(event, PtyEvent::ClipboardLoad(..))),
            "the window's emulator let a program ask for the clipboard"
        );
    });
}

/// The heads of the operating system commands that Cursio reads, and of others a program may say, after `ESC ]`.
const HEADS: &[&str] = &[
    "133;A;", "133;B;", "133;C;", "133;D;", "133;D;0;", "133;A;k=s;", "133;", "133", "7;file://localhost/", "7;file:///", "7;", "7770;",
    "7771;", "7700;", "0;", "1;", "2;", "4;1;", "10;", "11;", "104;", "112;", "8;;", "8;id=", "8;id=a;https://h/", "52;c;", "52;;",
    "52;pc0;", "9;", "777;notify;t;", "99;", "1337;File=", "633;", "9;4;",
];

/// What else opens a string or a list of parameters that goes on until something ends it, and what a program fills it with.
const OPENERS: &[(&str, u8)] = &[("\x1bP", b'a'), ("\x1b_", b'a'), ("\x1b^", b'a'), ("\x1bX", b'a'), ("\x1b[", b'1'), ("\x1b[?", b';'), ("\x1b[>", b'1')];

/// What a program may send at the sizes that matter to a limit: nothing, one byte, a size of a u16, one over, and ten megabytes.
const SIZES: [usize; 5] = [0, 1, 65_535, 65_536, 10 * 1024 * 1024];

#[test]
fn every_operating_system_command_is_survived_at_every_size_and_every_ending() {
    let big = vec![b'a'; 10 * 1024 * 1024];
    let endings: [(&str, &[u8]); 4] = [("BEL", BEL), ("ST", ST), ("CAN", CAN), ("nothing", b"")];
    let mut cases = 0;
    for head in HEADS {
        for size in SIZES {
            for (name, end) in endings {
                // Ten megabytes are given with the two endings that differ most: one that ends and one that never does.
                if size == SIZES[4] && !matches!(name, "BEL" | "nothing") {
                    continue;
                }
                let what = format!("ESC ] {head} + {size} bytes + {name}");
                let mut bytes = b"\x1b]".to_vec();
                bytes.extend(head.as_bytes());
                bytes.extend(&big[..size]);
                bytes.extend(end);
                bytes.extend(b"\r\nafter\r\n");
                let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
                mutate::within(&what, 2, || pane.feed(&bytes));
                assert_sane(&pane, &what);
                // What is kept of a command is a fixed amount: nothing that Cursio reads is kept for ever.
                assert!(pane.taps.finished.len() <= 1 && pane.taps.completions.len() <= 1 && pane.taps.tsp_events.len() <= 1, "{what}");
                assert_prints_again(&mut pane, &what);
                cases += 1;
            }
        }
    }
    for (opener, filler) in OPENERS {
        let filled = vec![*filler; 10 * 1024 * 1024];
        for size in SIZES {
            for (name, end) in endings {
                if size == SIZES[4] && !matches!(name, "ST" | "nothing") {
                    continue;
                }
                let what = format!("{opener:?} + {size} bytes of {:?} + {name}", *filler as char);
                let mut bytes = opener.as_bytes().to_vec();
                bytes.extend(&filled[..size]);
                bytes.extend(end);
                bytes.extend(b"\r\nafter\r\n");
                let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
                mutate::within(&what, 2, || pane.feed(&bytes));
                assert_sane(&pane, &what);
                assert_prints_again(&mut pane, &what);
                cases += 1;
            }
        }
    }
    assert!(cases > 600, "{cases}");
}

#[test]
fn a_command_that_never_ends_swallows_the_text_after_it_and_a_cancel_gives_the_pane_back() {
    // As in every terminal, text after an operating system command that has no end is part of the command; what Cursio must not do is
    // keep it, or let it stop the pane for good.
    let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
    let mut stream = b"\x1b]133;A;cursio\x07$ \x1b]133;B;cursio\x07x\r\n\x1b]0;".to_vec();
    stream.extend(std::iter::repeat_n(b'z', 3 * 1024 * 1024));
    stream.extend(b"\r\nthis line is part of the title\r\n");
    mutate::within("3 MB of a title that never ends", 2, || pane.feed(&stream));
    assert!(!pane.text().contains("this line"), "the text after a command with no end was drawn");
    assert_eq!(marks::marks(&pane.term).len(), 1);
    pane.feed(b"\x18after the cancel\r\n");
    assert!(pane.text().contains("after the cancel"), "{:?}", pane.text());
}

#[test]
fn a_hundred_thousand_of_one_sequence_cost_what_they_are_worth_and_keep_little() {
    let units: &[(&str, &str)] = &[
        ("an escape", "\x1b"),
        ("an operating system command that is opened", "\x1b]"),
        ("a control sequence that is opened", "\x1b["),
        ("a device control string that is opened", "\x1bP"),
        ("an application command that is opened", "\x1b_"),
        ("opened over and over and ended once: OSC 0", "\x1b]0;"),
        ("opened over and over: OSC 133 ; A", "\x1b]133;A;"),
        ("a prompt that begins", "\x1b]133;A\x07"),
        ("a prompt that ends", "\x1b]133;B\x07"),
        ("a command that begins", "\x1b]133;C\x07"),
        ("a command that ends", "\x1b]133;D;1\x07"),
        ("a command that ends with a number that is too large", "\x1b]133;D;999999999999999999999\x07"),
        ("a folder", "\x1b]7;file:///a\x07"),
        ("a title", "\x1b]0;t\x07"),
        ("a title and its push", "\x1b]0;t\x07\x1b[22t"),
        ("a pop of the title", "\x1b[23t"),
        ("a link that opens", "\x1b]8;;http://a/\x1b\\"),
        ("a mark that is forged", "\x1b]8;id=up65535;cursio-mark:prompt\x1b\\x\r\n"),
        ("the clipboard", "\x1b]52;c;aGk=\x07"),
        ("a read of the clipboard", "\x1b]52;c;?\x07"),
        ("the version", "\x1b[>q"),
        ("a synchronized update", "\x1b[?2026h"),
        ("a synchronized update that ends", "\x1b[?2026h\x1b[?2026l"),
        ("a completion", "\x1b_cursio;complete;line=a\nb\t\x1b\\"),
        ("a Tern Surface event", "\x1b]7770;{\"type\":\"task_start\",\"id\":\"t\",\"title\":\"x\"}\x07"),
        ("a chat frame", "\x1b]7700;{\"x\":1}\x07"),
        ("a notification", "\x1b]9;note\x07"),
    ];
    for (what, unit) in units {
        let bytes = unit.repeat(100_000);
        let mut pane = Pane::new(80, 24, 1_000, Osc52::CopyPaste);
        mutate::within(&format!("100,000 times {what}"), 3, || pane.feed(bytes.as_bytes()));
        assert_sane(&pane, what);
        // What is kept for whoever asks is a few, whatever the number said.
        assert!(pane.taps.finished.len() <= 16 && pane.taps.completions.len() <= 16, "{what}");
        assert!(pane.taps.tsp_events.len() < 20_000, "{what}: {} surface events are kept", pane.taps.tsp_events.len());
        assert_prints_again(&mut pane, what);
    }
}

#[test]
fn the_surface_events_of_a_read_are_all_kept_and_those_of_a_flood_are_not_kept_for_ever() {
    // The window takes the events after each read (`Session::feed`); the server never does, so a pane that printed them without end
    // would hold every one for as long as it lives. A read of the server's is 128 KiB, so the events of one read are kept whole.
    let event = b"\x1b]7770;{\"type\":\"task_start\",\"id\":\"t\",\"title\":\"x\"}\x07";
    let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
    pane.feed(event);
    assert_eq!(pane.taps.tsp_events.len(), 1, "the event is not one that the scanner knows");
    pane.taps.tsp_events.clear();
    let per_read = 128 * 1024 / event.len();
    pane.feed(&event.repeat(per_read));
    assert_eq!(pane.taps.tsp_events.len(), per_read, "the events of one read were not all kept");
    pane.taps.tsp_events.clear();
    let flood = event.repeat(100_000);
    mutate::within("100,000 surface events that nobody takes", 3, || pane.feed(&flood));
    assert!(pane.taps.tsp_events.len() < 100_000 / 4, "{} of 100,000 surface events are held", pane.taps.tsp_events.len());
    assert_sane(&pane, "after a flood of surface events");
    assert_prints_again(&mut pane, "after a flood of surface events");
}

#[test]
fn a_sequence_opened_a_hundred_thousand_times_deep_is_ended_by_one_cancel() {
    for opener in ["\x1b]0;", "\x1b]133;A;", "\x1bP", "\x1b_", "\x1b[1;", "\x1b]8;;", "\x1b]52;c;"] {
        let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
        let mut bytes = opener.repeat(100_000).into_bytes();
        bytes.extend(b"\x07\x18\x1b\\");
        mutate::within(&format!("{opener:?} 100,000 deep"), 3, || pane.feed(&bytes));
        assert_sane(&pane, opener);
        assert_prints_again(&mut pane, opener);
    }
}

/// The text of one prompt of one line, and the command: a hundred thousand of these are a hundred thousand rows with a mark each.
fn one_prompt(number: usize) -> String {
    format!("\x1b]133;A\x07$ \x1b]133;B\x07c{number}\r\n\x1b]133;C\x07\x1b]133;D;{}\x07", number % 3)
}

#[test]
fn a_hundred_thousand_marks_survive_a_resize_a_clear_and_a_trim_of_the_history() {
    const MARKS: usize = 100_000;
    let mut pane = Pane::new(20, 10, MARKS + 1_000, Osc52::OnlyCopy);
    let stream: String = (0..MARKS).map(one_prompt).collect();
    mutate::within("100,000 prompts", 4, || pane.feed(stream.as_bytes()));
    assert_eq!(marks::marks(&pane.term).len(), MARKS, "a mark for each prompt");
    mutate::within("the blocks of 100,000 prompts", 2, || assert_sane(&pane, "100,000 marks"));

    // A narrower window: the rows are made again, and a mark goes with the text it is on.
    mutate::within("a resize to 7 columns", 3, || pane.term.resize(Size { columns: 7, lines: 10 }));
    assert_sane(&pane, "narrower");
    assert!(marks::marks(&pane.term).len() <= MARKS * 2);
    // A wider one joins them again.
    mutate::within("a resize to 300 columns", 3, || pane.term.resize(Size { columns: 300, lines: 10 }));
    assert_sane(&pane, "wider");
    // A different height moves rows between the screen and the history.
    pane.term.resize(Size { columns: 300, lines: 3 });
    assert_sane(&pane, "shorter");
    pane.term.resize(Size { columns: 20, lines: 50 });
    assert_sane(&pane, "taller");

    // The history is cut short: the marks that were in it go, and the others are still where their text is.
    pane.term.set_options(osc::emulator(100, Osc52::OnlyCopy));
    assert_sane(&pane, "trimmed");
    assert!(marks::marks(&pane.term).len() <= 100 + 50 + 1, "{} marks after the trim", marks::marks(&pane.term).len());
    // And with more prompts after it, the marks go on being made at the right rows.
    pane.feed((0..500).map(one_prompt).collect::<String>().as_bytes());
    assert_sane(&pane, "more prompts after the trim");

    // A clear of the history, and then of the screen.
    pane.feed(b"\x1b[3J");
    assert_sane(&pane, "history cleared");
    pane.feed(b"\x1b[2J\x1b[H");
    assert_sane(&pane, "screen cleared");
    assert_prints_again(&mut pane, "after the clear");
}

#[test]
fn prompts_of_many_lines_and_the_marks_of_a_screen_of_its_own_are_in_the_rows_that_are_there() {
    // A prompt that begins 65,535 lines above where it ends (the counter is a u16 that stops there), and 70,000 lines of one.
    let mut pane = Pane::new(30, 10, 100, Osc52::OnlyCopy);
    let mut stream = b"\x1b]133;A\x07".to_vec();
    stream.extend(b"\n".repeat(70_000));
    stream.extend(b"$ \x1b]133;B\x07x\r\n\x1b]133;C\x07\x1b]133;D;0\x07");
    mutate::within("a prompt of 70,000 lines", 2, || pane.feed(&stream));
    assert_sane(&pane, "a prompt of 70,000 lines");
    let found = marks::marks(&pane.term);
    assert!(found.iter().all(|mark| mark.up == u16::MAX), "{:?}", found.iter().map(|mark| mark.up).collect::<Vec<_>>());
    // Marks said on the screen of its own are not made, and what was said before it is kept for when it is left.
    pane.feed(b"\x1b[?1049h\x1b]133;A\x07$ \x1b]133;B\x07\x1b]133;C\x07\x1b]133;D;5\x07\x1b[?1049l");
    assert_sane(&pane, "after a screen of its own");
    assert_eq!(marks::marks(&pane.term).len(), found.len());
}

/// The rows of a terminal that has no text and are all one line (or none), that count the questions put to them and say, by a panic,
/// when a question is asked more times than a work that is bounded by the rows would ask.
struct Counted {
    rows: i32,
    wrapped: bool,
    asked: Cell<u64>,
    budget: u64,
}

impl Counted {
    fn ask(&self) {
        self.asked.set(self.asked.get() + 1);
        assert!(self.asked.get() <= self.budget, "{} questions about {} rows were not enough: the work is not bounded by the rows", self.budget, self.rows);
    }
}

impl Rows for Counted {
    fn wraps(&self, _line: Line) -> bool {
        self.ask();
        self.wrapped
    }
    fn blank_from(&self, _line: Line, _column: usize) -> bool {
        self.ask();
        true
    }
    fn bottom(&self) -> Line {
        Line(self.rows - 1)
    }
    fn top(&self) -> Line {
        Line(0)
    }
}

fn forged(line: i32, up: u16) -> marks::Mark {
    let mut mark = marks::Mark::new(Line(line));
    mark.up = up;
    mark
}

#[test]
fn marks_that_say_they_began_far_above_do_not_make_the_blocks_walk_the_rows_again_for_each() {
    // A program prints marks of its own (a link of the kind that marks are, one for each row) that all say `up65535`: the walk of each
    // from its row to where it says the prompt began must not be a walk of all the rows above, for each of a hundred thousand.
    const ROWS: i32 = 100_000;
    for wrapped in [false, true] {
        let found: Vec<marks::Mark> = (0..ROWS).map(|line| forged(line, u16::MAX)).collect();
        let rows = Counted { rows: ROWS, wrapped, asked: Cell::new(0), budget: 40 * ROWS as u64 };
        mutate::within("blocks of 100,000 forged marks", 2, || Blocks::build(&rows, &found));
    }
}

#[test]
fn a_line_without_an_end_under_a_forged_mark_does_not_make_each_row_walk_to_the_top() {
    // `ESC ] 8 ; id=up0 ; cursio-mark:prompt ST`, then a line with no end: every row it wraps onto has a mark in its first cell,
    // and every row says it is the continuation of the one above.
    let mut pane = Pane::new(20, 10, 30_000, Osc52::OnlyCopy);
    let mut stream = b"\x1b]8;id=up0;cursio-mark:prompt\x1b\\".to_vec();
    stream.extend(std::iter::repeat_n(b'x', 400 * 1024));
    pane.feed(&stream);
    let marked = marks::marks(&pane.term).len();
    assert!(marked > 15_000, "{marked} rows carry the mark");
    // The blocks of all the rows (what a key press asks), then what a frame asks: the marks on the rows in view and a few below.
    let started = mutate::thread_cpu_time();
    assert_sane(&pane, "a line that is all marks");
    let (top, bottom) = (pane.term.grid().bottommost_line().0 - 9, pane.term.grid().bottommost_line().0);
    for _ in 0..500 {
        let _ = crate::cmdblocks::ticks(&pane.term, Line(top), Line(bottom));
    }
    let took = mutate::thread_cpu_time().saturating_sub(started);
    eprintln!("the blocks of {marked} marks on one line and 500 frames of ticks: {took:?} of CPU");
    assert!(took < Duration::from_secs(2), "the blocks and the ticks of a line that is all marks took {took:?} of CPU time: each row walks to the top of the line");
}

#[test]
fn a_mark_that_no_shell_could_have_written_is_not_read() {
    // A real mark is a few dozen bytes and a folder of at most 400 bytes; one of a megabyte is a program's, and is read for each of the
    // rows it is on in every frame.
    let mut pane = Pane::new(40, 6, 100, Osc52::OnlyCopy);
    let long = "a".repeat(1024 * 1024);
    pane.feed(format!("\x1b]8;id=up0,w{long};cursio-mark:prompt\x1b\\x\r\ny\r\n\x1b]8;;\x1b\\").as_bytes());
    assert_eq!(marks::marks(&pane.term).len(), 0, "a mark with an id of a megabyte was read");
    // And the longest one that the code itself writes is still read: every part at its largest, and a folder of 399 bytes that is all
    // percent-encoded (three bytes of the id for each).
    let folder = "\u{e9}".repeat(199);
    let mut writer = Pane::new(40, 6, 100, Osc52::OnlyCopy);
    writer.taps.now = Some(u64::MAX);
    writer.feed(format!("\x1b]7;file:///{}\x07\x1b]133;A\x07", "%C3%A9".repeat(199)).as_bytes());
    writer.feed(&b"\n".repeat(65_535));
    writer.feed(b"$ \x1b]133;B\x07\x1b]133;C\x07\x1b]133;D;-2147483648\x07");
    let found = marks::marks(&writer.term);
    assert_eq!(found.len(), 1, "{found:?}");
    let longest = &found[0];
    assert_eq!((longest.up, longest.started, longest.ended, longest.exit), (u16::MAX, Some(u64::MAX), Some(u64::MAX), Some(i32::MIN)));
    assert_eq!(longest.cwd.as_deref(), Some(format!("/{folder}").as_str()));
    // The same, as the server's picture of the screen sends it to a window.
    let picture = crate::snapshot::snapshot(&mut writer.term, None);
    let mut window = Pane::new(40, 6, 100, Osc52::OnlyCopy);
    window.feed(&picture);
    assert_eq!(marks::marks(&window.term), found);
}

#[test]
fn forged_marks_with_every_hostile_part_are_read_and_used_without_a_panic() {
    let ids: Vec<String> = vec![
        "up65535,c65535,s18446744073709551615,e18446744073709551615,x-2147483648,w%00%ZZ%".into(),
        "up99999999999999999999,c99999999999999999999,s99999999999999999999999,e-1,x99999999999,w".into(),
        "up,c,s,e,x,w".into(),
        ",,,,,,,".into(),
        "up1,up2,up3,c1,c2,s1,s1,e1,e1,x1,x1,w/a,w/b".into(),
        "e0,s18446744073709551615".into(),
        "w%".into(),
        "w%4".into(),
        "w%zz%e9%ff%fe".into(),
        "\u{202e}up1\u{200b},w\u{2028}".into(),
        "w".to_string() + &"%41".repeat(300),
    ];
    for id in &ids {
        for (columns, rows) in [(40, 6), (1, 1), (2, 3)] {
            let mut pane = Pane::new(columns, rows, 50, Osc52::OnlyCopy);
            let mut stream = Vec::new();
            for line in 0..30 {
                stream.extend(format!("\x1b]8;id={id};cursio-mark:prompt\x1b\\row {line}\x1b]8;;\x1b\\\r\n").as_bytes());
            }
            pane.feed(&stream);
            assert_sane(&pane, id);
            // Every way that a mark is used: the blocks, what each says, the ticks of a frame.
            let blocks = Blocks::of(&pane.term);
            let last = pane.term.last_column();
            for row in pane.term.grid().topmost_line().0..=pane.term.grid().bottommost_line().0 {
                if let Some(block) = blocks.block_at(Line(row)) {
                    let _ = (block.command_text(&pane.term), block.output_text(&pane.term), block.lens(&pane.term));
                    let _ = (block.package_error(&pane.term, Some("/x")), block.diagnostic_for_agent(&pane.term, None));
                    let _ = (block.transient_prompt(&pane.term, None), block.command_selection(last), block.output_selection(last));
                }
            }
            let top = pane.term.grid().topmost_line();
            let bottom = pane.term.grid().bottommost_line();
            let _ = crate::cmdblocks::ticks(&pane.term, top, bottom);
            let _ = marks::prompt_ranges(&pane.term);
            let _ = (blocks.previous_prompt(bottom), blocks.next_prompt(top), blocks.last_with_output());
            // A mark that has a duration of more than anyone has lived says so in words, and does not panic saying it.
            for mark in marks::marks(&pane.term) {
                let _ = crate::cmdblocks::strip_words(crate::cmdblocks::Status::Done, mark.exit, mark.duration());
            }
        }
    }
}

#[test]
fn the_picture_of_a_screen_that_a_program_made_hostile_is_a_picture_that_is_safe_to_play_again() {
    // The server keeps the screen as sequences that draw it again, and a window that attaches plays them. What a program put in the
    // cells (links with strange ids and addresses, a title with control characters in it) must come back as the same cells, and never
    // as a sequence of its own.
    let mut pane = Pane::new(40, 8, 50, Osc52::CopyPaste);
    pane.feed(b"\x1b]8;id=a;https://h/\x7f\xc2\x9c;x\x1b\\link\x1b]8;;\x1b\\ \x1b]8;;http://u/a;b;c:d\x1b\\semi\x1b]8;;\x1b\\\r\n");
    pane.feed("\x1b]0;\u{202e}a\u{85}b\u{7f}c\u{2028}d\x07".as_bytes());
    let title = pane.told().into_iter().find_map(|event| if let PtyEvent::Title(title) = event { Some(title) } else { None });
    let picture = crate::snapshot::snapshot(&mut pane.term, title.as_deref());
    // The only escapes in the picture are the ones that the snapshot writes itself, and none is in the title.
    let text = String::from_utf8_lossy(&picture).into_owned();
    let at = text.rfind("\x1b]2;").expect("a title in the picture");
    let said = text[at + 4..].split("\x1b\\").next().unwrap_or_default();
    assert!(!said.chars().any(char::is_control), "{said:?}");
    let mut window = Pane::new(40, 8, 50, Osc52::OnlyCopy);
    window.feed(&picture);
    assert_eq!(window.text(), pane.text());
    assert_eq!(window.links(), pane.links(), "the links are not the same cells");
    assert_sane(&window, "a picture played again");
}

#[test]
fn the_text_of_a_file_address_that_a_shell_says_is_a_folder_only_when_it_is_one_here() {
    let this = osc::this_mac();
    let long_host = format!("file://{}/x", "h".repeat(70_000));
    let cases: Vec<(String, Option<&str>)> = vec![
        ("file:///a%00b".into(), None),
        ("file:///a%0ab".into(), None),
        ("file:///a%1bb".into(), None),
        ("file:///%7f".into(), None),
        ("file:///%c2%85".into(), None),
        ("file:///%ff".into(), None),
        ("file:///%".into(), None),
        ("file:///%4".into(), None),
        ("file:///%zz".into(), None),
        ("file://".into(), None),
        ("file:///".into(), Some("/")),
        ("file:///%2e%2e/%2e%2e/etc/passwd".into(), Some("/../../etc/passwd")),
        ("file://localhost/a%20b".into(), Some("/a b")),
        ("FILE://LOCALHOST/up".into(), Some("/up")),
        ("file://other.example/x".into(), None),
        ("file://user@host/x".into(), None),
        ("http://localhost/x".into(), None),
        (long_host, None),
        (format!("file://{this}/mine"), Some("/mine")),
    ];
    for (uri, expected) in cases {
        assert_eq!(osc::file_path(uri.as_bytes()).as_deref(), expected, "{:?}", uri.chars().take(60).collect::<String>());
    }
    // A path that is not UTF-8 in its raw bytes, and one that is only after it is decoded, are no folder.
    assert_eq!(osc::file_path(b"file:///a\xffb"), None);
    assert_eq!(osc::file_path(b"file://\xff/b"), None);
    let mut ten_megabytes = b"file:///".to_vec();
    ten_megabytes.extend(vec![b'a'; 10 * 1024 * 1024]);
    mutate::within("a folder of 10 MB", 1, || assert_eq!(osc::file_path(&ten_megabytes).map(|path| path.len()), Some(10 * 1024 * 1024 + 1)));
    // A folder that arrives in a command is kept only to the size of a command; one past that is not heard, and what follows it is.
    let mut taps = Taps::default();
    let mut stream = b"\x1b]7;file:///".to_vec();
    stream.extend(vec![b'a'; 70_000]);
    stream.extend(b"\x07\x1b]7;file:///after\x07");
    taps.hear(&stream);
    assert_eq!(taps.cwd, None, "the folder is only said by advance");
}

#[test]
fn what_a_program_says_of_the_clipboard_is_written_never_read_and_never_longer_than_it_is() {
    // Writes: valid is heard, and what is not valid base64, or not text once decoded, is dropped with no word.
    for bad in ["!!!!", "A", "AA=", "====", "//4=", "aGk", "a G k =", "\u{e9}\u{e9}", "AAAA\u{0}AAAA", ""] {
        let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
        pane.feed(format!("\x1b]52;c;{bad}\x07").as_bytes());
        let stored: Vec<String> = pane
            .told()
            .into_iter()
            .filter_map(|event| if let PtyEvent::ClipboardStore(_, text) = event { Some(text) } else { None })
            .collect();
        assert!(stored.iter().all(|text| text.len() <= 8), "{bad:?}: {stored:?}");
        assert_prints_again(&mut pane, bad);
    }
    // A write of ten megabytes of text is heard whole: the window decides what it does with it (`clipboard_write`).
    let big = "QUFB".repeat(2_500_000);
    let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
    mutate::within("10 MB on the clipboard", 1, || pane.feed(format!("\x1b]52;c;{big}\x07").as_bytes()));
    let stored = pane.told().into_iter().find_map(|event| if let PtyEvent::ClipboardStore(_, text) = event { Some(text.len()) } else { None });
    assert_eq!(stored, Some(7_500_000));
    // Reads: the window's emulator does not let any of them through, and the server's answers each with an empty clipboard.
    for selection in ["c", "p", "s", "0", "7", "cp", "pc0", "", "x", "\u{e9}"] {
        let ask = format!("\x1b]52;{selection};?\x07");
        let mut window = Pane::new(80, 24, 100, Osc52::OnlyCopy);
        window.feed(ask.as_bytes());
        assert!(window.told().iter().all(|event| !matches!(event, PtyEvent::ClipboardLoad(..))), "the window let {ask:?} through");
        let mut server = Pane::new(80, 24, 100, Osc52::CopyPaste);
        server.feed(ask.as_bytes());
        for event in server.told() {
            if let PtyEvent::ClipboardLoad(_, answer) = event {
                let reply = answer("");
                assert!(reply.starts_with("\x1b]52;") && reply.matches(';').count() == 2 && reply.ends_with(['\x07', '\\']), "{ask:?}: {reply:?}");
                let after = reply.rsplit(';').next().unwrap_or_default().trim_end_matches(['\x07', '\x1b', '\\']);
                assert_eq!(after, "", "{ask:?} was answered with something");
            }
        }
    }
}

#[test]
fn the_kitty_keyboard_stack_panics_the_emulator_on_the_push_after_it_is_full_when_no_title_was_pushed() {
    // alacritty_terminal 0.26.0, `Term::push_keyboard_mode`: when the 4096 places of the stack are taken it drops the oldest with
    // `self.title_stack.remove(0)`, which is the stack of TITLES (a copy of the line above it), and panics when that is empty. Cursio
    // turns the protocol on (`osc::emulator`: `kitty_keyboard`), so `CSI > 1 u` four thousand and ninety seven times (20 KB) stops the
    // thread that reads the pane. This pins what the emulator does today. When a new version of it mends this, the pin fails on purpose:
    // mend it to what is true then, and take the item out of the report's "For him".
    let at_the_limit = "\x1b[>1u".repeat(4096);
    let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
    pane.feed(at_the_limit.as_bytes());
    assert_prints_again(&mut pane, "4096 pushes of the keyboard mode");

    let one_more = "\x1b[>1u".repeat(4097);
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
        pane.feed(one_more.as_bytes());
    }));
    assert!(outcome.is_err(), "alacritty_terminal does not panic on the 4097th push of the keyboard mode any more: mend this pin");

    // With a title pushed for each push over the limit, the stack that it wrongly drops from has something to drop, and the pushes go on:
    // that is the one condition (one title is dropped by the first push over the limit, and the next one panics).
    let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
    pane.feed("\x1b[22t".repeat(1000).as_bytes());
    pane.feed("\x1b[>1u".repeat(5000).as_bytes());
    assert_prints_again(&mut pane, "5000 pushes of the keyboard mode after a thousand titles were pushed");
    let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
    pane.feed(b"\x1b[22t");
    let one_title = catch_unwind(AssertUnwindSafe(|| pane.feed("\x1b[>1u".repeat(4098).as_bytes())));
    assert!(one_title.is_err(), "a single title lasts for one push over the limit");
}

#[test]
fn the_stack_of_titles_holds_at_most_4096_and_a_copy_of_the_title_for_each() {
    // alacritty_terminal 0.26.0 bounds the stack of titles by how many, not by how large: each `CSI 22 t` copies the title as it is
    // now, so what it holds is 4096 times the title. A title is as long as the command that sets it (the parser keeps a string of any
    // length until it ends), so a title of a megabyte is four gigabytes. This is shown at a size that a test can afford.
    let title = "t".repeat(8 * 1024);
    let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
    pane.feed(format!("\x1b]0;{title}\x07").as_bytes());
    pane.feed("\x1b[22t".repeat(5000).as_bytes());
    pane.told();
    pane.feed("\x1b[23t".repeat(5000).as_bytes());
    let popped: Vec<usize> = pane
        .told()
        .into_iter()
        .filter_map(|event| match event {
            PtyEvent::Title(text) => Some(text.len()),
            _ => None,
        })
        .collect();
    assert_eq!(popped.len(), 4096, "the stack holds 4096 titles");
    assert!(popped.iter().all(|&len| len == title.len()), "a whole copy for each");
}

#[test]
fn a_letter_that_two_reads_share_costs_the_character_after_it() {
    // vte 0.15.0, `Parser::advance_partial_utf8` (src/lib.rs, the `Err` arm with `valid_bytes > 0`): the first read ends after the first
    // byte of `£`, the second begins with the rest of it, then `-`, then the first byte of `€`. The parser copies up to three bytes after
    // the held one, finishes `£`, and then steps over every byte that was valid in what it copied (`return valid_bytes - old_bytes`)
    // and not over the one that finished the letter (`c.len_utf8() - old_bytes`, as the arm for a buffer that is all valid does). So the
    // `-` is never drawn. A pty gives a program's output in reads that end wherever they end. This pins what the parser does today; when a
    // new version of it mends this, the pin fails on purpose: mend it to what is true then, and take the item out of "For him".
    let mut whole = Pane::new(40, 4, 10, Osc52::OnlyCopy);
    whole.feed("a£-€b".as_bytes());
    assert_eq!(whole.row(0), "a£-€b");
    let mut shared = Pane::new(40, 4, 10, Osc52::OnlyCopy);
    shared.feed(b"a\xc2");
    shared.feed(b"\xa3-\xe2\x82\xacb");
    assert_eq!(shared.row(0), "a£€b", "vte draws the `-` now: mend this pin");
    // With the cut anywhere else, or with the byte after the letter not the start of another one, nothing is lost.
    for cut in 0.."a£-€b".len() {
        if cut == 2 {
            continue;
        }
        let mut other = Pane::new(40, 4, 10, Osc52::OnlyCopy);
        other.feed(&"a£-€b".as_bytes()[..cut]);
        other.feed(&"a£-€b".as_bytes()[cut..]);
        assert_eq!(other.row(0), "a£-€b", "cut at byte {cut}");
    }
}

#[test]
fn a_flood_of_questions_is_answered_one_for_one_and_in_order() {
    // The version of the terminal is asked for before a program reads its device attributes, so it is answered in the order of the
    // questions; a program that asks a hundred thousand times is answered that many times, each answer the same and short.
    let reply = osc::version_reply();
    let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
    let mut stream = Vec::new();
    for n in 0..100_000 {
        stream.extend(if n % 2 == 0 { &b"\x1b[>q"[..] } else { &b"\x1b[>0q"[..] });
    }
    mutate::within("100,000 questions", 2, || pane.feed(&stream));
    let answers: Vec<String> = pane
        .told()
        .into_iter()
        .filter_map(|event| if let PtyEvent::PtyWrite(text) = event { Some(text) } else { None })
        .collect();
    assert_eq!(answers.len(), 100_000);
    assert!(answers.iter().all(|answer| *answer == reply));
    assert!(reply.len() < 200, "{} bytes of answer for 4 bytes of question", reply.len());
}

#[test]
fn the_byte_after_an_escape_that_ends_a_command_is_read_as_the_byte_after_any_escape() {
    // `ESC ] 0 ; x ESC [ > q`: the emulator ends the title at the escape and reads what follows as the question for the version.
    // The scanner of the stream took the `[` for the end of the command and let the question go unanswered, and `ESC ] 7 ; ...` that
    // came right after a command that an escape ended was not heard either.
    let questions = [
        ("a command ended by an escape", &b"\x1b]0;x\x1b[>q"[..]),
        ("an application command ended by an escape", b"\x1b_Gx\x1b[>q"),
        ("a device control string ended by an escape", b"\x1bP1$r\x1b[>q\x1b\\"),
        ("a command ended by two escapes", b"\x1b]0;x\x1b\x1b[>q"),
        ("a command ended by an escape and a backslash", b"\x1b]0;x\x1b\\\x1b[>q"),
    ];
    for (what, stream) in questions {
        let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
        pane.feed(stream);
        let answers = pane.told().iter().filter(|event| matches!(event, PtyEvent::PtyWrite(_))).count();
        assert_eq!(answers, 1, "{what}: the question was answered {answers} times");
    }
    let mut pane = Pane::new(80, 24, 100, Osc52::CopyPaste);
    pane.feed(b"\x1b]0;x\x1b]7;file:///work\x07");
    assert_eq!(pane.taps.cwd.as_deref(), Some("/work"), "a command that follows one that an escape ended was not heard");
}

#[test]
fn what_is_read_off_a_screen_that_a_program_drew_is_a_line_that_fits_the_place_it_is_read_from() {
    // The grey rest of a command is chosen from what is on the screen between where the line began and the cursor, and is drawn after it:
    // read at every place that a line could be said to have begun on a screen that a hostile stream made.
    use crate::suggest::{self, Typing};
    use crate::typeahead::{Hint, Why};
    use alacritty_terminal::index::Point;
    let corpus = corpus();
    mutate::run("suggest", &corpus, INPUTS / 10, SEED ^ 0x99, |input| {
        let mut pane = Pane::new(40, 8, 20, Osc52::OnlyCopy);
        pane.feed(input);
        pane.settle();
        let grid = pane.term.grid();
        let (top, bottom, columns) = (grid.topmost_line().0, grid.bottommost_line().0, grid.columns());
        for line in top..=bottom {
            for column in 0..=columns {
                let start = Point::new(Line(line), Column(column));
                if let Some((cursor, typed)) = suggest::typed_at(&pane.term, Typing::From(start)) {
                    assert!(cursor.line == start.line && cursor.column >= start.column && typed.chars().count() <= columns, "{typed:?}");
                }
                let hint = |_: &str| Some(Hint { rest: "z".repeat(500), why: Why::History });
                if let Some(said) = suggest::suggest(&pane.term, Typing::From(start), hint) {
                    let drawn: usize = said.text.chars().map(suggest::width).sum();
                    assert!(said.limit <= columns && said.at.column.0 + drawn < said.limit.max(1), "{said:?} on {columns} columns");
                }
            }
        }
    });
}

#[test]
fn a_repeat_of_the_last_character_is_eight_bytes_for_sixty_five_thousand_cells_and_nothing_in_cursio_adds_to_it() {
    // vte 0.15, `CSI Ps b`: the count is a u16 and the emulator draws that many characters, so eight bytes cost 65,535 writes of a cell,
    // which no one caps. It is the emulator's, and a thousand of them are measured here (a hundred thousand are 800 KB of input) so that
    // the report can say what it costs; the bound is only a hang. What Cursio adds to it (the scanner of the stream) is by the byte.
    let mut pane = Pane::new(80, 24, 1_000, Osc52::OnlyCopy);
    let bytes = "a\x1b[65535b".repeat(1_000);
    let started = mutate::thread_cpu_time();
    mutate::within("1,000 repeats of 65,535 characters", 30, || pane.feed(bytes.as_bytes()));
    let took = mutate::thread_cpu_time().saturating_sub(started);
    eprintln!("REP: {} bytes of input drew {} characters in {took:?} of CPU", bytes.len(), 1_000 * 65_536);
    assert_sane(&pane, "after the repeats");
    assert_prints_again(&mut pane, "after the repeats");
}

#[test]
fn a_flood_of_command_events_walks_the_history_for_the_first_of_each_prompt_and_again_for_each_change_of_screen() {
    // `marks::last_mark` goes up from the cursor to the first mark, to the top of the history when there is none. `osc::advance` makes
    // that walk for the first start and the first end after a prompt only (`Marking`), so a run of `OSC 133 ; C` and `D` costs by the
    // byte (20,000 of them over 20,000 rows were measured at a few milliseconds). A program that goes to the alternate screen and back
    // arms it again (`same_screen`, on purpose: the marks of the other screen are other rows), so each way back is one walk for 32 bytes.
    // The second half measures that, so that the report can say what a history of 100,000 rows makes of it; the bound is only a hang.
    let mut pane = Pane::new(80, 24, 20_000, Osc52::OnlyCopy);
    pane.feed(&b"plain row\r\n".repeat(20_000));
    assert_eq!(marks::marks(&pane.term).len(), 0);

    let run = b"\x1b]133;C\x07\x1b]133;D;0\x07".repeat(10_000);
    let started = mutate::thread_cpu_time();
    mutate::within("20,000 command events over 20,000 rows with no mark", 1, || pane.feed(&run));
    let flood = mutate::thread_cpu_time().saturating_sub(started);

    let cycles = 500;
    let back_and_forth = b"\x1b[?1049h\x1b]133;C\x07\x1b[?1049l\x1b]133;C\x07".repeat(cycles);
    let started = mutate::thread_cpu_time();
    mutate::within("500 walks, one for each way back from the alternate screen", 20, || pane.feed(&back_and_forth));
    let walks = mutate::thread_cpu_time().saturating_sub(started);
    eprintln!(
        "COMMAND EVENTS: 20,000 events with no prompt over 20,000 rows: {flood:?} of CPU; {cycles} ways back from the alternate screen \
         ({} bytes), a walk of 20,000 rows for each: {walks:?}",
        back_and_forth.len()
    );
    assert_eq!(marks::marks(&pane.term).len(), 0, "an event with no prompt made a mark");
    assert_sane(&pane, "after a flood of command events with no mark");
    assert_prints_again(&mut pane, "after a flood of command events with no mark");
}

#[test]
fn a_synchronized_update_that_never_ends_holds_two_megabytes_and_lets_go_of_the_rest() {
    let mut pane = Pane::new(80, 24, 100, Osc52::OnlyCopy);
    pane.feed(b"\x1b[?2026h");
    let line = b"held row\r\n".repeat(1024);
    mutate::within("20 MB under a held update", 3, || {
        for _ in 0..2_000 {
            pane.feed(&line);
        }
    });
    // Nothing that was given later is lost: it is drawn when the hold is let go of, and what was over the limit was drawn as it came.
    pane.settle();
    assert!(pane.text().contains("held row"));
    assert_sane(&pane, "after a hold that did not end");
    assert_prints_again(&mut pane, "after a hold that did not end");
}
