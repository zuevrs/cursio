//! MEASUREMENT: what a program on a console of this Windows can say to the terminal that reads the console, and what the terminal can say back, for the
//! sequences that today's terminal programs lean on: the kitty keyboard protocol (asking for it, turning it on, Shift+Enter), the synchronized update
//! (`?2026`), the clipboard (`OSC 52`), links (`OSC 8`), the marks of a prompt (`OSC 133`), the brackets of a paste (`?2004`), the shape of the cursor
//! (`DECSCUSR`), what a terminal is asked about itself (its attributes, its version, where the cursor is, the colour of the background), the mouse, the
//! alternate screen, and, last, a resize while a program prints.
//!
//! The console host between the program and the terminal is not a pipe. It keeps a screen of its own, draws on it what the program wrote, and tells the
//! terminal what changed: a sequence that it does not know is dropped, one that it knows may be answered by it and never reach the terminal, and one that it
//! passes on may come out written another way. So the probe is a program of its own that asks and reads: this test program itself, started again on a
//! console (as `keys_tests` does) with the number of a row of `CASES`. It writes the row's sequence, tells what its input held at once (the console answering of
//! its own accord: `EARLY`), says `ASKED`, then reads what the terminal types, with a time limit (`LATE`), and ends. The test is the terminal: it reads the raw
//! bytes that the console gives (the sequences that it passes on), types the row's answer when it hears `ASKED`, and reads back what the program says it read.
//! Each way is `works` (what was written came whole, or what was typed was read whole), `filtered` (nothing of it came) or `garbled` (something came that is not
//! what was written or typed), with the bytes. The table that the first test prints (`--nocapture`) is the one that is kept in the notes on what a terminal
//! understands, and what the test asserts is the answer on the Windows that runs it, so that a Windows that changes it fails here with the table in front
//! of whoever reads it.

use super::screen::Screen;
use super::win::{spawn, Process, WinPtyHandle};
use super::win_tests::{ended_within, environment, patience, plain, MAKING_A_CONSOLE};
use std::ffi::c_void;
use std::io::Write;
use std::sync::{mpsc, PoisonError};
use std::time::{Duration, Instant};

const STAND_IN: &str = "CURSIO_STAND_IN_ASKS";
const STAND_IN_TEST: &str = "the_program_that_asks_the_console_and_reads_what_the_terminal_types_is_this_test_program_started_again_and_does_nothing_otherwise";

const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6;
const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
const ENABLE_MOUSE_INPUT: u32 = 0x0010;
const ENABLE_EXTENDED_FLAGS: u32 = 0x0080;
const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;
/// Processed output, wrap at the end of a line, and the one that makes the console read escape sequences in what is written to it.
const SCREEN_MODE: u32 = 0x0001 | 0x0002 | 0x0004;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    fn SetConsoleCP(code_page: u32) -> i32;
    fn ReadFile(handle: *mut c_void, buffer: *mut u8, count: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
    fn ReadConsoleInputW(handle: *mut c_void, buffer: *mut InputRecord, length: u32, read: *mut u32) -> i32;
}

/// `KEY_EVENT_RECORD`.
#[repr(C)]
#[derive(Clone, Copy)]
struct KeyEvent {
    down: i32,
    repeat: u16,
    key: u16,
    scan: u16,
    unit: u16,
    state: u32,
}

/// The event of an `INPUT_RECORD`: a key's, or one of the others (mouse, size, menu, focus), which are 16 bytes as well.
#[repr(C)]
#[derive(Clone, Copy)]
union Event {
    key: KeyEvent,
    other: [u32; 4],
}

/// `INPUT_RECORD`: the kind of the record (1 is a key) and its event. Laid out as the one in `ttyio`, which declares the same call, so that the two
/// declarations of it are one to the compiler.
#[repr(C)]
#[derive(Clone, Copy)]
struct InputRecord {
    kind: u16,
    event: Event,
}

const _: () = assert!(std::mem::size_of::<InputRecord>() == 20);

/// How the program reads what is typed into its console.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reads {
    /// As bytes of VT input (`ENABLE_VIRTUAL_TERMINAL_INPUT`), which is how a program that parses escape sequences itself reads.
    Bytes,
    /// As the key records of a program written for Windows (`ReadConsoleInputW`): the key, its scan code, its character and the state of Shift, Control and Alt.
    Keys,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict {
    Works,
    Filtered,
    Garbled,
}

struct Case {
    name: &'static str,
    /// What the program writes on its screen.
    writes: &'static str,
    /// What the terminal types into the console when the program has asked: the answer of a terminal, or a key that a person pressed.
    types: &'static str,
    reader: Reads,
    /// Modes of the console's input that the program turns on besides the one its way of reading needs.
    input: u32,
    /// The sequences that came whole if what was written was passed on.
    passes: &'static [&'static str],
    /// What the program reads if what was typed came whole (what was typed, when this is `None`).
    reads_as: Option<&'static str>,
    /// What this Windows does with the row, as it was measured (the words of the table): what the terminal gets of what was written, then what the
    /// program reads of what was typed. A `-` is a way that the row does not use.
    expect: (&'static str, &'static str),
    /// What the console says to the program of its own accord, before the terminal has typed anything.
    early: Early,
    /// The key records that a program that reads them is told of what was typed, in the words of the table, joined by spaces: none at all is `""`.
    records: Option<&'static str>,
}

/// What the console tells the program at once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Early {
    Nothing,
    /// An answer of its own, whatever it says (what it says of itself changes from one build of Windows to the next).
    Something,
    Exactly(&'static str),
}

const NONE: Case = Case {
    name: "",
    writes: "",
    types: "",
    reader: Reads::Bytes,
    input: 0,
    passes: &[],
    reads_as: None,
    expect: ("-", "-"),
    early: Early::Nothing,
    records: None,
};

/// Shift and Enter pressed and let go of, as the win32 input mode writes keys: `Vk ; Sc ; Uc ; Kd ; Cs ; Rc _`. The state is 0x10 while Shift is down.
const SHIFT_ENTER_WIN32: &str = "\x1b[16;42;0;1;16;1_\x1b[13;28;13;1;16;1_\x1b[13;28;13;0;16;1_\x1b[16;42;0;0;0;1_";

/// A picture of one dot in each of the ways a program prints one: the kitty graphics protocol (an APC `G` with a PNG), the inline image of iTerm2 (an OSC 1337 with the
/// same file), and a sixel (a DCS `q` with one red column of 4 by 6 dots), and the question that the programs which print pictures ask first (is the kitty protocol here). Only
/// whether they come whole is looked at here: what a pane draws of them is `term_images`.
const KITTY_PICTURE: &str = "\x1b_Ga=T,f=100,i=7;iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==\x1b\\";
const ITERM_PICTURE: &str = "\x1b]1337;File=inline=1;width=1;height=1:iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==\x07";
const SIXEL_PICTURE: &str = "\x1bPq#0;2;100;0;0#0!4~\x1b\\";
const KITTY_QUERY: &str = "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\";

const CASES: &[Case] = &[
    // What the console says at its start and at its end, and in answer to nothing: taken off the rows that follow.
    Case { name: "nothing is written or typed", ..NONE },
    Case { name: "kitty keyboard: ask for the flags", expect: ("works", "works"), writes: "\x1b[?u", types: "\x1b[?0u", passes: &["\x1b[?u"], ..NONE },
    Case { name: "kitty keyboard: turn on, then ask", expect: ("works", "works"), writes: "\x1b[>1u\x1b[?u", types: "\x1b[?1u", passes: &["\x1b[>1u", "\x1b[?u"], ..NONE },
    Case { name: "Shift+Enter as the kitty keyboard types it", expect: ("-", "works"), types: "\x1b[13;2u", ..NONE },
    Case { name: "Shift+Enter as the kitty keyboard types it (key records)", records: Some(""), types: "\x1b[13;2u", reader: Reads::Keys, ..NONE },
    Case { name: "Shift+Enter as the win32 input mode types it", expect: ("-", "works"), types: SHIFT_ENTER_WIN32, reads_as: Some("\r"), ..NONE },
    Case { name: "Shift+Enter as the win32 input mode types it (key records)", records: Some("kd-10-2a-0000-0010 kd-0d-1c-000d-0010 ku-0d-1c-000d-0010 ku-10-2a-0000-0000"), types: SHIFT_ENTER_WIN32, reader: Reads::Keys, ..NONE },
    Case { name: "Enter typed as a carriage return (key records)", records: Some("kd-0d-1c-000d-0000 ku-0d-1c-000d-0000"), types: "\r", reader: Reads::Keys, ..NONE },
    Case { name: "synchronized update: ask for the mode", expect: ("filtered", "works"), early: Early::Exactly("\x1b[?2026;0$y"), writes: "\x1b[?2026$p", types: "\x1b[?2026;2$y", passes: &["\x1b[?2026$p"], ..NONE },
    Case { name: "synchronized update: a frame", expect: ("works", "-"), writes: "\x1b[?2026hFRAME\x1b[?2026l", passes: &["\x1b[?2026h", "\x1b[?2026l"], ..NONE },
    Case { name: "clipboard: OSC 52 write", expect: ("works", "-"), writes: "\x1b]52;c;aGVsbG8=\x07", passes: &["\x1b]52;c;aGVsbG8=\x07"], ..NONE },
    Case { name: "link: OSC 8", expect: ("works", "-"), writes: "\x1b]8;;https://example.com\x07link\x1b]8;;\x07", passes: &["\x1b]8;;https://example.com\x07", "\x1b]8;;\x07"], ..NONE },
    Case {
        name: "prompt marks: OSC 133 A, B, C, D", expect: ("works", "-"),
        writes: "\x1b]133;A\x07\x1b]133;B\x07\x1b]133;C\x07\x1b]133;D;0\x07",
        passes: &["\x1b]133;A\x07", "\x1b]133;B\x07", "\x1b]133;C\x07", "\x1b]133;D;0\x07"],
        ..NONE
    },
    Case {
        name: "bracketed paste: turn on, then a paste of two lines", expect: ("works", "works"),
        writes: "\x1b[?2004h",
        types: "\x1b[200~one\rtwo\x1b[201~",
        passes: &["\x1b[?2004h"],
        ..NONE
    },
    Case { name: "cursor shape: steady underline", expect: ("works", "-"), writes: "\x1b[4 q", passes: &["\x1b[4 q"], ..NONE },
    Case { name: "cursor shape: blinking bar", expect: ("works", "-"), writes: "\x1b[5 q", passes: &["\x1b[5 q"], ..NONE },
    Case { name: "cursor shape: steady bar", expect: ("works", "-"), writes: "\x1b[6 q", passes: &["\x1b[6 q"], ..NONE },
    Case { name: "alternate screen", expect: ("works", "-"), writes: "\x1b[?1049hALT\x1b[?1049l", passes: &["\x1b[?1049h", "\x1b[?1049l"], ..NONE },
    Case { name: "device attributes: DA1", expect: ("filtered", "works"), early: Early::Something, writes: "\x1b[c", types: "\x1b[?62;22c", passes: &["\x1b[c"], ..NONE },
    Case { name: "terminal version: XTVERSION", expect: ("works", "works"), writes: "\x1b[>q", types: "\x1bP>|probe 1\x1b\\", passes: &["\x1b[>q"], ..NONE },
    Case { name: "cursor place: ask with DSR 6", expect: ("filtered", "works"), early: Early::Something, writes: "\x1b[6n", types: "\x1b[5;7R", passes: &["\x1b[6n"], ..NONE },
    Case { name: "background colour: OSC 11 query", expect: ("filtered", "filtered"), writes: "\x1b]11;?\x07", types: "\x1b]11;rgb:0000/0000/0000\x07", passes: &["\x1b]11;?\x07"], ..NONE },
    Case {
        name: "mouse: turn on button reports in SGR form, then a click", expect: ("works", "works"),
        writes: "\x1b[?1000h\x1b[?1006h",
        types: "\x1b[<0;10;5M\x1b[<0;10;5m",
        input: ENABLE_MOUSE_INPUT | ENABLE_EXTENDED_FLAGS,
        passes: &["\x1b[?1000h", "\x1b[?1006h"],
        ..NONE
    },
    // The pictures that `icat` and `chafa` print and the question that they ask first (A875 item 4): which of them the console hands to the terminal. Measured on build 26200 with the
    // flags of `CreatePseudoConsole` at 0, and again with 8 (passthrough): the same. The console drops the APC of the kitty protocol and the DCS of a sixel, so a program that prints
    // either shows nothing in a pane, and its question never gets to the terminal that could answer it (the answer, typed, does reach the program). The OSC 1337 of iTerm2 comes whole.
    Case { name: "picture: kitty graphics, a PNG (APC G)", expect: ("filtered", "-"), writes: KITTY_PICTURE, passes: &[KITTY_PICTURE], ..NONE },
    Case { name: "picture: inline image of iTerm2 (OSC 1337)", expect: ("works", "-"), writes: ITERM_PICTURE, passes: &[ITERM_PICTURE], ..NONE },
    Case { name: "picture: sixel (DCS q)", expect: ("filtered", "-"), writes: SIXEL_PICTURE, passes: &[SIXEL_PICTURE], ..NONE },
    Case { name: "picture: kitty graphics, the query and the terminal's OK", expect: ("filtered", "works"), writes: KITTY_QUERY, types: "\x1b_Gi=31;OK\x1b\\", passes: &[KITTY_QUERY], ..NONE },
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).filter_map(|at| u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).ok()).collect()
}

/// Writes on the program's screen at once (the standard output of a program on a console is buffered until a line ends).
fn say(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
}

/// Reads what is typed into the console and sends it on a piece at a time: bytes in hex (at most 16 to a piece, so that a line of them never wraps), or a key
/// record as `k`, `d` or `u` for down or up, and its key, scan code, character and state in hex.
fn read_input(reads: Reads, input: usize, send: mpsc::Sender<String>) {
    let handle = input as *mut c_void;
    match reads {
        Reads::Bytes => {
            let mut buffer = [0u8; 4096];
            loop {
                let mut count = 0u32;
                // SAFETY: the handle is the program's own input, and the buffer is as long as it is told.
                if unsafe { ReadFile(handle, buffer.as_mut_ptr(), buffer.len() as u32, &mut count, std::ptr::null_mut()) } == 0 || count == 0 {
                    break;
                }
                for piece in buffer[..count as usize].chunks(16) {
                    if send.send(hex(piece)).is_err() {
                        return;
                    }
                }
            }
        }
        Reads::Keys => {
            // SAFETY: a record is numbers only, and zero in every one of them is a record.
            let mut records: [InputRecord; 16] = unsafe { std::mem::zeroed() };
            loop {
                let mut count = 0u32;
                // SAFETY: the handle is the program's own input, and the buffer holds as many records as it is told.
                if unsafe { ReadConsoleInputW(handle, records.as_mut_ptr(), records.len() as u32, &mut count) } == 0 {
                    break;
                }
                for record in records.iter().take(count as usize).filter(|record| record.kind == 1) {
                    // SAFETY: a record of kind 1 holds a key's event, and the other events are as long as it, so what it holds is read whole either way.
                    let key = unsafe { record.event.key };
                    let direction = if key.down != 0 { 'd' } else { 'u' };
                    let token = format!("k{direction}-{:02x}-{:02x}-{:04x}-{:04x}", key.key, key.scan, key.unit, key.state);
                    if send.send(token).is_err() {
                        return;
                    }
                }
            }
        }
    }
}

/// What comes on `receive`: until `first` has passed with nothing, or, once something has come, until `quiet` has passed with nothing more.
fn gather(receive: &mpsc::Receiver<String>, first: Duration, quiet: Duration) -> Vec<String> {
    let mut got = Vec::new();
    let mut wait = first;
    while let Ok(piece) = receive.recv_timeout(wait) {
        got.push(piece);
        wait = quiet;
    }
    got
}

/// The program that asks. Started as itself (`stand_in`) with `CURSIO_STAND_IN_ASKS` set to the number of a row of `CASES`, it makes its console read and write
/// the way a program that handles escape sequences itself does, says `READY` and the modes it found, writes what the row says, tells what it was typed at once
/// (`EARLY`), says `ASKED`, tells what it reads next, with a time limit (`LATE`), and says `DONE`. With `lines:N:MS` it prints `LINE 001` and on for N lines,
/// MS milliseconds apart, and says `DONE`: what the resize test watches.
#[test]
fn the_program_that_asks_the_console_and_reads_what_the_terminal_types_is_this_test_program_started_again_and_does_nothing_otherwise() {
    let Ok(which) = std::env::var(STAND_IN) else { return };
    if let Some(rest) = which.strip_prefix("lines:") {
        let (count, pace) = rest.split_once(':').expect("lines:N:MS");
        let (count, pace): (u32, u64) = (count.parse().expect("a count"), pace.parse().expect("a pace"));
        say("READY\r\n");
        for number in 1..=count {
            say(&format!("LINE {number:03}\r\n"));
            std::thread::sleep(Duration::from_millis(pace));
        }
        say("DONE\r\n");
        return;
    }
    let case = &CASES[which.parse::<usize>().expect("the number of a row of CASES")];
    // SAFETY: calls of the console API on the handles of this program's own console.
    let (input, output) = unsafe { (GetStdHandle(STD_INPUT_HANDLE), GetStdHandle(STD_OUTPUT_HANDLE)) };
    let reading = if case.reader == Reads::Bytes { ENABLE_VIRTUAL_TERMINAL_INPUT } else { ENABLE_EXTENDED_FLAGS };
    let mode = reading | case.input;
    let (mut found_in, mut found_out) = (0u32, 0u32);
    // SAFETY: as above, and a number to each out-pointer.
    unsafe {
        SetConsoleCP(65001);
        SetConsoleMode(input, mode);
        SetConsoleMode(output, SCREEN_MODE);
        GetConsoleMode(input, &mut found_in);
        GetConsoleMode(output, &mut found_out);
    }
    say(&format!("READY in={found_in:x} out={found_out:x}\r\n"));
    let (send, receive) = mpsc::channel();
    let (reads, handle) = (case.reader, input as usize);
    std::thread::spawn(move || read_input(reads, handle, send));
    say(case.writes);
    for piece in gather(&receive, Duration::from_millis(500), Duration::from_millis(150)) {
        say(&format!("EARLY {piece}\r\n"));
    }
    say("ASKED\r\n");
    let (first, quiet) = if case.types.is_empty() { (300, 150) } else { (1500, 250) };
    for piece in gather(&receive, Duration::from_millis(first), Duration::from_millis(quiet)) {
        say(&format!("LATE {piece}\r\n"));
    }
    say("DONE\r\n");
}

pub(super) fn stand_in(which: &str, columns: u16, rows: u16) -> (Process, WinPtyHandle) {
    let program = std::env::current_exe().expect("this program has a path").to_string_lossy().into_owned();
    let module = module_path!().split_once("::").map_or("", |(_, path)| path);
    let mut environment = environment();
    environment.push((STAND_IN.into(), which.into()));
    let arguments: Vec<String> = ["--exact", &format!("{module}::{STAND_IN_TEST}"), "--nocapture", "--test-threads", "1"].iter().map(|word| word.to_string()).collect();
    // The console is made while no copy of this program is being started (`MAKING_A_CONSOLE`): a copy would hold the end of its pipes, and the screen would not end.
    let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
    spawn(&program, &arguments, None, &environment, columns, rows).expect("a console and the program that asks on it")
}

/// Reads the console into `all` until `done` is true of what it has said as text; a failure, with what it said, if the screen ends or the patience runs out.
fn read_until_said(handle: &WinPtyHandle, all: &mut Vec<u8>, what: &str, done: impl Fn(&str) -> bool) {
    let deadline = Instant::now() + patience();
    let mut buffer = [0u8; 4096];
    while !done(&plain(all)) {
        assert!(Instant::now() < deadline, "the program did not say {what}: {:?}", plain(all));
        match handle.read_timeout(&mut buffer, 100) {
            Some(0) => panic!("the screen of the program ended before it said {what}: {:?}", plain(all)),
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None => {}
        }
    }
}

/// Reads what the console still has until its screen has ended, which is when the program is over and the console host has said its own end (`ESC[?9001l ESC[?1004l`) and
/// closed: the one state in which a row has all that the console says. It is not a time of quiet. The console's own end comes after the program has ended and its last words have
/// settled, and a quiet of 200 milliseconds that passed before it left the end out of one run of a row and let it into the next, so that the same row read filtered in one run
/// and garbled in another. A failure, with what came, if the screen has not ended when the patience runs out.
fn read_to_the_end_of_the_screen(handle: &WinPtyHandle, all: &mut Vec<u8>) {
    let deadline = Instant::now() + patience();
    let mut buffer = [0u8; 4096];
    loop {
        assert!(Instant::now() < deadline, "the screen of the program did not end: {:?}", plain(all));
        match handle.read_timeout(&mut buffer, 100) {
            Some(0) => break,
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None => {}
        }
    }
}

/// The pieces that follow `tag` in what the program said, in order: the hex or the key that it told after the tag, up to the end of the word.
fn told(text: &str, tag: &str) -> Vec<String> {
    let marker = format!("{tag} ");
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(&marker) {
        let after = &rest[at + marker.len()..];
        let word: String = after.chars().take_while(|letter| letter.is_ascii_digit() || letter.is_ascii_lowercase() || *letter == '-').collect();
        let length = word.len();
        found.push(word);
        rest = &after[length..];
    }
    found
}

/// The escape sequences in `raw`, each as the bytes it is made of, in order; the text between them is left out.
fn sequences(raw: &[u8]) -> Vec<Vec<u8>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < raw.len() {
        if raw[at] != 0x1b {
            at += 1;
            continue;
        }
        let start = at;
        at += 1;
        match raw.get(at) {
            // Parameters and intermediates, then the final byte.
            Some(b'[') => {
                at += 1;
                while at < raw.len() && !(0x40..=0x7e).contains(&raw[at]) {
                    at += 1;
                }
                at += 1;
            }
            // A string: OSC, DCS, APC, PM and SOS, which ends at BEL or at ST.
            Some(b']' | b'P' | b'_' | b'^' | b'X') => {
                at += 1;
                while at < raw.len() && raw[at] != 0x07 && !(raw[at] == 0x1b && raw.get(at + 1) == Some(&b'\\')) {
                    at += 1;
                }
                at += if raw.get(at) == Some(&0x07) { 1 } else { 2 };
            }
            // Any other: intermediates, then the final byte.
            Some(_) => {
                while at < raw.len() && (0x20..=0x2f).contains(&raw[at]) {
                    at += 1;
                }
                at += 1;
            }
            None => {}
        }
        found.push(raw[start..at.min(raw.len())].to_vec());
    }
    found
}

/// Whether a sequence says more than where to draw (a move, a colour, an erase, the cursor hidden or shown), which every screen the console paints is full of.
fn interesting(sequence: &[u8]) -> bool {
    if sequence.get(1) != Some(&b'[') {
        return true;
    }
    if matches!(sequence, b"\x1b[?25l" | b"\x1b[?25h") {
        return false;
    }
    let Some((last, parameters)) = sequence[2..].split_last() else { return true };
    parameters.iter().any(|byte| (0x3c..=0x3f).contains(byte) || (0x20..=0x2f).contains(byte)) || b"cnqtuyp~".contains(last)
}

/// The text of a sequence as it is compared: a link's `id=` that the console adds is taken off, and an end by ST is the end by BEL.
fn normalised(sequence: &[u8]) -> Vec<u8> {
    let mut text = String::from_utf8_lossy(sequence).into_owned();
    if let Some(body) = text.strip_prefix("\x1b]8;")
        && let Some((parameters, rest)) = body.split_once(';')
    {
        let kept: Vec<&str> = parameters.split(':').filter(|parameter| !parameter.starts_with("id=")).collect();
        text = format!("\x1b]8;{};{rest}", kept.join(":"));
    }
    if text.ends_with("\x1b\\") && text.starts_with("\x1b]") {
        text.truncate(text.len() - 2);
        text.push('\x07');
    }
    text.into_bytes()
}

/// The bytes with every one that cannot be seen written out, as the table shows them.
fn shown(bytes: &[u8]) -> String {
    let mut text = String::new();
    for &byte in bytes {
        match byte {
            0x1b => text.push_str("<ESC>"),
            0x07 => text.push_str("<BEL>"),
            b'\r' => text.push_str("<CR>"),
            b'\n' => text.push_str("<LF>"),
            b'\t' => text.push_str("<TAB>"),
            0x7f => text.push_str("<DEL>"),
            0x20..=0x7e => text.push(byte as char),
            other => text.push_str(&format!("<{other:02x}>")),
        }
    }
    text
}

/// What was measured for a row.
struct Measured {
    modes: String,
    /// The sequences the console passed on, as they came: the first row's are what the console says of its own accord, at its start and at its end, and `without` takes those off the rows after it.
    came: Vec<Vec<u8>>,
    /// What the program was typed at once, before the terminal typed anything.
    early: Vec<String>,
    /// What it read of what the terminal typed.
    late: Vec<String>,
}

fn run_row(number: usize) -> Measured {
    let (mut process, handle) = stand_in(&number.to_string(), 100, 30);
    let mut all = Vec::new();
    read_until_said(&handle, &mut all, "ASKED", |text| text.contains("ASKED"));
    if !CASES[number].types.is_empty() {
        let mut writer = &handle;
        writer.write_all(CASES[number].types.as_bytes()).expect("the keys go in");
    }
    read_until_said(&handle, &mut all, "DONE", |text| text.contains("DONE"));
    read_to_the_end_of_the_screen(&handle, &mut all);
    handle.kill();
    let _ = ended_within(&mut process, Duration::from_secs(10));
    let said = plain(&all);
    let modes = said.split_once("READY ").map(|(_, rest)| rest.split_whitespace().take(2).collect::<Vec<_>>().join(" ")).unwrap_or_default();
    Measured { modes, came: sequences(&all).into_iter().filter(|sequence| interesting(sequence)).collect(), early: told(&said, "EARLY"), late: told(&said, "LATE") }
}

/// Takes off `came` what the console says at its start and at its end, once for each time it says it.
fn without(mut came: Vec<Vec<u8>>, start: &[Vec<u8>]) -> Vec<Vec<u8>> {
    for sequence in start {
        if let Some(at) = came.iter().position(|have| have == sequence) {
            came.remove(at);
        }
    }
    came
}

fn bytes_of(pieces: &[String]) -> Vec<u8> {
    pieces.iter().flat_map(|piece| unhex(piece)).collect()
}

/// What the terminal got of what was written: `None` where nothing was written.
fn got_verdict(case: &Case, came: &[Vec<u8>]) -> Option<Verdict> {
    if case.passes.is_empty() {
        return None;
    }
    let normal: Vec<Vec<u8>> = came.iter().map(|sequence| normalised(sequence)).collect();
    if case.passes.iter().all(|wanted| normal.contains(&wanted.as_bytes().to_vec())) {
        Some(Verdict::Works)
    } else if came.is_empty() {
        Some(Verdict::Filtered)
    } else {
        Some(Verdict::Garbled)
    }
}

/// What the program read of what the terminal typed: `None` where nothing was typed, or where the program reads key records (told as they are).
fn read_verdict(case: &Case, late: &[String]) -> Option<Verdict> {
    if case.types.is_empty() || case.reader == Reads::Keys {
        return None;
    }
    let wanted = case.reads_as.unwrap_or(case.types).as_bytes();
    let bytes = bytes_of(late);
    Some(if bytes == wanted {
        Verdict::Works
    } else if bytes.is_empty() {
        Verdict::Filtered
    } else {
        Verdict::Garbled
    })
}

fn word(verdict: Option<Verdict>) -> &'static str {
    match verdict {
        Some(Verdict::Works) => "works",
        Some(Verdict::Filtered) => "filtered",
        Some(Verdict::Garbled) => "garbled",
        None => "-",
    }
}

/// Text in a cell of the table, as code: nothing for nothing, and a bar written so that it does not end the cell.
fn quoted(text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("`{}`", text.replace('|', "\\|")) }
}

/// What a program was told or read, for a cell: bytes written out, or the key records as they were told.
fn pieces_shown(reads: Reads, pieces: &[String]) -> String {
    match reads {
        Reads::Bytes => shown(&bytes_of(pieces)),
        Reads::Keys => pieces.join(" "),
    }
}

/// The table of the notes: a row for each case, what was written and what the terminal got of it, what was typed and what the program read of it, and what
/// the console answered of its own accord.
fn table(rows: &[(&Case, Measured)], start: &[Vec<u8>]) -> String {
    let mut text = String::from("| what | the program writes | the terminal gets | the terminal types | the program reads | the console answers at once |\n|---|---|---|---|---|---|\n");
    for (case, measured) in rows {
        let came: Vec<String> = measured.came.iter().map(|sequence| shown(sequence)).collect();
        let nothing = |words: &'static str| if came.is_empty() { words.to_string() } else { quoted(&came.join(" ")) };
        let terminal = match got_verdict(case, &measured.came) {
            Some(verdict) => format!("{}: {}", word(Some(verdict)), nothing("nothing came")),
            None if !came.is_empty() => format!("also came: {}", quoted(&came.join(" "))),
            None => String::new(),
        };
        let read_pieces = pieces_shown(case.reader, &measured.late);
        let program = match read_verdict(case, &measured.late) {
            Some(verdict) => format!("{}: {}", word(Some(verdict)), if read_pieces.is_empty() { "nothing read".to_string() } else { quoted(&read_pieces) }),
            None if case.reader == Reads::Keys && !case.types.is_empty() => format!("key records: {}", if read_pieces.is_empty() { "none".to_string() } else { quoted(&read_pieces) }),
            None => String::new(),
        };
        text.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            case.name,
            quoted(&shown(case.writes.as_bytes())),
            terminal,
            quoted(&shown(case.types.as_bytes())),
            program,
            quoted(&pieces_shown(case.reader, &measured.early))
        ));
    }
    text.push_str(&format!("\nSaid by the console at its start and at its end, in every row: {}\n", start.iter().map(|sequence| quoted(&shown(sequence))).collect::<Vec<_>>().join(" ")));
    text
}

/// The console hides the cursor while it paints its screen and shows it again when it is done, once for each paint it makes, and how many paints a row had is a matter of
/// how busy the machine is: the same row was filtered in one run and garbled, by one more pair of these, in the next. The pair is the console's own and no row writes it, so
/// a row that has it and nothing else is a row that was filtered.
#[test]
fn the_pair_that_hides_the_cursor_and_shows_it_again_is_the_consoles_own_paint_and_no_row_measures_it() {
    for sequence in [&b"\x1b[?25l"[..], b"\x1b[?25h"] {
        assert!(!interesting(sequence), "{}", shown(sequence));
    }
    // What a row does measure stays measured: other modes, the answers of the console, the keyboard's flags, the title.
    for sequence in [&b"\x1b[?2026h"[..], b"\x1b[?1049l", b"\x1b[?2026;0$y", b"\x1b[>1u", b"\x1b]0;a title\x07", b"\x1b[?2004h"] {
        assert!(interesting(sequence), "{}", shown(sequence));
    }
    assert!(CASES.iter().all(|case| case.passes.iter().all(|wanted| !wanted.contains("\x1b[?25"))), "a row that wrote the mode of the cursor would not be seen");
    let ask = CASES.iter().find(|case| case.name == "synchronized update: ask for the mode").expect("the row that asks for the mode");
    let after_a_paint: Vec<Vec<u8>> = [&b"\x1b[?25l"[..], b"\x1b[?25h"].into_iter().filter(|sequence| interesting(sequence)).map(<[u8]>::to_vec).collect();
    assert_eq!(got_verdict(ask, &after_a_paint), Some(Verdict::Filtered));
}

#[test]
fn what_a_program_writes_reaches_the_terminal_or_not_and_what_the_terminal_types_reaches_the_program_or_not_and_the_table_of_it_is_told() {
    let mut measured: Vec<Measured> = (0..CASES.len()).map(run_row).collect();
    let start = measured[0].came.clone();
    for row in measured.iter_mut().skip(1) {
        row.came = without(std::mem::take(&mut row.came), &start);
    }
    let rows: Vec<(&Case, Measured)> = CASES.iter().zip(measured).collect();
    let told = table(&rows, &start);
    println!("modes of the program's console (input, output): {}", rows[1].1.modes);
    println!("{told}");
    let mut changed = Vec::new();
    for (case, measured) in &rows {
        let (got, read) = (word(got_verdict(case, &measured.came)), word(read_verdict(case, &measured.late)));
        if (got, read) != case.expect {
            changed.push(format!("{}: the terminal gets {got} and the program reads {read}; it was {} and {}", case.name, case.expect.0, case.expect.1));
        }
        let at_once = bytes_of(&measured.early);
        match case.early {
            Early::Nothing if !measured.early.is_empty() => changed.push(format!("{}: the console answered at once with {}; it did not", case.name, shown(&at_once))),
            Early::Something if measured.early.is_empty() => changed.push(format!("{}: the console no longer answers at once; it did", case.name)),
            Early::Exactly(said) if at_once != said.as_bytes() => {
                changed.push(format!("{}: the console answered at once with {}; it said {}", case.name, shown(&at_once), shown(said.as_bytes())))
            }
            _ => {}
        }
        if let Some(records) = case.records
            && measured.late.join(" ") != records
        {
            changed.push(format!("{}: the program read the key records [{}]; it read [{records}]", case.name, measured.late.join(" ")));
        }
    }
    assert!(
        changed.is_empty(),
        "this Windows answers where the notes on what a terminal understands say that it did not (a new build of Windows changes what its console passes on):\n{}\n\n{told}",
        changed.join("\n")
    );
}

/// What the lines of a count of them that were printed came to on the screen of a pane: the numbers of the rows that say `LINE N`, from the oldest.
fn numbered(screen: &Screen) -> Vec<u32> {
    screen.text().lines().filter_map(|row| row.trim().strip_prefix("LINE ").and_then(|number| number.trim().parse().ok())).collect()
}

/// The sizes of a window that is pulled larger, smaller, larger and back, one after another with a tenth of a second between.
const SIZES: [(u16, u16); 4] = [(100, 30), (60, 20), (120, 40), (80, 24)];

/// Prints 300 numbered lines, three milliseconds apart, on a console of 80 by 24, and resizes the pane four times while it does: the grid first, then the
/// console, as the server does. Gives the numbers that are missing from what is on the screen and in the history afterwards, and the ones that are there twice.
fn resized_while_printing() -> (Vec<u32>, Vec<u32>) {
    let (mut process, handle) = stand_in("lines:300:3", 80, 24);
    let mut screen = Screen::new(80, 24, 5000);
    let mut buffer = [0u8; 4096];
    let mut all = Vec::new();
    // The lines begin when the program has said READY; the first resize comes a little after that.
    let deadline = Instant::now() + patience();
    let mut began = None;
    let mut next = 0;
    loop {
        assert!(Instant::now() < deadline, "the lines did not end: {:?}", screen.text());
        if let Some(at) = began
            && next < SIZES.len()
            && Instant::now().duration_since(at) >= Duration::from_millis(150 + 100 * next as u64)
        {
            let (columns, rows) = SIZES[next];
            screen.resize(columns as usize, rows as usize);
            handle.resize(columns, rows).expect("the console is given its size");
            next += 1;
        }
        match handle.read_timeout(&mut buffer, 20) {
            Some(0) => break,
            Some(count) => {
                all.extend_from_slice(&buffer[..count]);
                screen.feed(&buffer[..count]);
                if began.is_none() && plain(&all).contains("LINE 001") {
                    began = Some(Instant::now());
                }
                if screen.text().contains("DONE") {
                    break;
                }
            }
            None => {}
        }
    }
    // What the console paints after the program has said its last word.
    let mut quiet = [0u8; 4096];
    while let Some(count) = handle.read_timeout(&mut quiet, 400) {
        if count == 0 {
            break;
        }
        screen.feed(&quiet[..count]);
    }
    handle.kill();
    let _ = ended_within(&mut process, Duration::from_secs(10));
    let found = numbered(&screen);
    let missing = (1..=300).filter(|number| !found.contains(number)).collect();
    let twice = (1..=300).filter(|number| found.iter().filter(|have| *have == number).count() > 1).collect();
    (missing, twice)
}

/// How many runs of the resize lost a line is what the notes on the console's resize carry (`os_conpty`, the top of the file): it is told, not asserted, since
/// it is a matter of the moment at which the console takes its new size and changes from run to run. What is asserted is what no moment changes: no line is
/// ever shown twice, and a run that was resized always ends.
#[test]
fn a_pane_resized_four_times_while_a_program_prints_is_measured_for_the_lines_it_loses() {
    let runs = 10;
    let mut lost = 0;
    for run in 1..=runs {
        let (missing, twice) = resized_while_printing();
        println!("run {run}: missing {missing:?}, twice {twice:?}");
        assert!(twice.is_empty(), "run {run}: the lines {twice:?} are on the screen twice");
        if !missing.is_empty() {
            lost += 1;
        }
    }
    println!("{lost} of {runs} runs lost a line");
}
