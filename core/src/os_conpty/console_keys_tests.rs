//! The side of a Thread that is a program on a pseudo-console (t3 and t4 of `build218`): the console made raw by `ttyio::Raw`, its width, the keys read with
//! `ttyio::Keys` and the one `Decoder` that a Unix terminal's bytes are read by, and a frame of the window, written the way the server writes it
//! (`server::write_pane`, which carries it as keys, see `frames`), arriving whole as the `Key::Chat` that `cursio acp` is told the window's words by. The program that
//! reads is this test program itself, started again as its own stand-in (`CURSIO_STAND_IN_KEYS`): it does what `cursio acp` does with its terminal, and tells each key it
//! read on a line of its own.

use super::win::{spawn, Process, WinPtyHandle};
use super::win_tests::{ended_within, environment, patience, plain};
use crate::chat::{self, Input};
use std::ffi::c_void;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const STAND_IN: &str = "CURSIO_STAND_IN_KEYS";
const READS_KEYS: &str = "reads_keys";
const STAND_IN_TEST: &str = "the_program_that_reads_keys_as_a_thread_does_is_this_test_program_started_again_and_does_nothing_otherwise";
/// The start of the sum of the units of a frame (FNV-1a over 16-bit units).
const BASIS: u64 = 0xcbf2_9ce4_8422_2325;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
}

/// The mode of the console's keys and of its screen, as this program has them now.
fn modes() -> (u32, u32) {
    let (mut keys, mut screen) = (0_u32, 0_u32);
    // SAFETY: asks about the console that this program is started on, and writes one number each to the pointers that it is given.
    unsafe {
        GetConsoleMode(GetStdHandle(0xFFFF_FFF6), &mut keys);
        GetConsoleMode(GetStdHandle(0xFFFF_FFF5), &mut screen);
    }
    (keys, screen)
}

fn fold(sum: u64, unit: u16) -> u64 {
    (sum ^ u64::from(unit)).wrapping_mul(0x0000_0100_0000_01b3)
}

/// How many units a text has and what they add up to, as the stand-in tells it of a frame.
fn tally(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    format!("{} {:016x}", units.len(), units.iter().fold(BASIS, |sum, &unit| fold(sum, unit)))
}

/// The program on the other side. Started as itself it does what `cursio acp` does with its terminal: makes the console raw (`ttyio::Raw`), says READY with what
/// it found (whether the two ends are a console, how wide it is, and the modes of the console before, and while it is raw), reads keys with the decoder, and says each
/// one as `KEY` and how `Key` writes it. A frame of the window is not written out (it is long): it is `CHAT` with how many units its JSON has and what they add up to.
/// It ends at Ctrl-D, puts the console back, and says `DONE` with the modes then.
#[test]
fn the_program_that_reads_keys_as_a_thread_does_is_this_test_program_started_again_and_does_nothing_otherwise() {
    if std::env::var_os(STAND_IN).as_deref() != Some(std::ffi::OsStr::new(READS_KEYS)) {
        return;
    }
    use crate::ttyio::{self, Decoder, Heard, Key, Keys};
    let before = modes();
    let tty = (ttyio::is_tty(0), ttyio::is_tty(1));
    let raw = ttyio::Raw::on(0);
    let during = modes();
    print!(
        "\r\nREADY tty={},{} raw={} columns={} before={:x},{:x} during={:x},{:x}\r\n",
        tty.0,
        tty.1,
        raw.is_some(),
        ttyio::columns(1),
        before.0,
        before.1,
        during.0,
        during.1
    );
    print!("GO\r\n");
    let mut keys = Keys::on(0);
    let mut decoder = Decoder::default();
    'reading: loop {
        let said = match keys.wait(Duration::from_millis(if decoder.waiting() { 40 } else { 100 })) {
            Heard::Quiet => decoder.quiet(),
            Heard::Typed(bytes) => decoder.feed(&bytes),
            Heard::Gone => break,
        };
        for key in said {
            match &key {
                Key::Chat(json) => print!("CHAT {}\r\n", tally(json)),
                other => print!("KEY {other:?}\r\n"),
            }
            if key == Key::Ctrl('d') {
                break 'reading;
            }
        }
    }
    drop(raw);
    let after = modes();
    print!("DONE after={:x},{:x}\r\n", after.0, after.1);
}

/// What the stand-in has said so far, kept between reads: a read of the screen that is told to look for one thing must not lose what it read besides.
struct Told {
    handle: WinPtyHandle,
    all: Vec<u8>,
}

impl Told {
    /// The text of the screen so far, once it satisfies `done`; or, when the screen ended or the patience ran out, what came instead is the failure of the test.
    fn until(&mut self, what: &str, done: impl Fn(&str) -> bool) -> String {
        let deadline = Instant::now() + patience();
        let mut buffer = [0_u8; 4096];
        loop {
            let text = plain(&self.all);
            if done(&text) {
                return text;
            }
            assert!(Instant::now() < deadline, "the stand-in did not say {what}: {:?}", tail(&text));
            match self.handle.read_timeout(&mut buffer, 100) {
                Some(0) => panic!("the screen of the stand-in ended before it said {what}: {:?}", tail(&text)),
                Some(count) => self.all.extend_from_slice(&buffer[..count]),
                None => {}
            }
        }
    }
}

/// The end of what was said, for a failure: a screen that said a megabyte is not all shown.
fn tail(text: &str) -> String {
    let start = text.char_indices().rev().nth(1500).map_or(0, |(at, _)| at);
    text[start..].to_string()
}

/// The writer of the pane as the server starts it: what is sent is written by `server::write_pane`, so that a frame goes the way it goes in a window.
struct Pane {
    queue: mpsc::Sender<Vec<u8>>,
}

impl Pane {
    fn start(handle: &WinPtyHandle) -> Pane {
        let (queue, bytes) = mpsc::channel();
        let console = handle.try_clone().expect("a second handle to the console");
        std::thread::spawn(move || crate::server::write_pane(console, bytes));
        Pane { queue }
    }

    fn write(&self, bytes: impl Into<Vec<u8>>) {
        self.queue.send(bytes.into()).expect("the writer of the pane is there");
    }
}

fn say(text: &str, files: &[&str]) -> (String, String) {
    let input = Input::Say { text: text.to_string(), files: files.iter().map(|file| file.to_string()).collect() };
    let json = serde_json::to_string(&input).expect("what the window says is JSON");
    (chat::input_command(&input), json)
}

fn stand_in() -> (Process, Told) {
    let program = std::env::current_exe().expect("this program has a path").to_string_lossy().into_owned();
    let module = module_path!().split_once("::").map_or("", |(_, path)| path);
    let mut environment = environment();
    environment.push((STAND_IN.into(), READS_KEYS.into()));
    let arguments: Vec<String> = ["--exact", &format!("{module}::{STAND_IN_TEST}"), "--nocapture", "--test-threads", "1"].iter().map(|word| word.to_string()).collect();
    let (process, handle) = spawn(&program, &arguments, None, &environment, 100, 30).expect("a console and the stand-in on it");
    (process, Told { handle, all: Vec::new() })
}

/// The position of `line` in `text` after `from`: its place, so that what was said in order is shown to be in order.
fn at(text: &str, line: &str, from: usize) -> usize {
    match text[from..].find(line) {
        Some(found) => from + found,
        None => panic!("{line:?} was not said after {from}: {:?}", tail(text)),
    }
}

#[test]
fn a_console_is_made_raw_for_the_keys_and_back_and_what_a_thread_is_told_arrives_as_the_keys_and_the_frames_that_it_is_given() {
    let (mut process, mut heard) = stand_in();
    let ready = heard.until("READY", |text| text.contains("\nGO"));
    let line = ready.lines().find(|line| line.starts_with("READY")).unwrap_or_else(|| panic!("no READY line in {:?}", tail(&ready)));
    assert!(line.contains("tty=true,true raw=true columns=100"), "a console on both ends, made raw, 100 columns wide: {line}");
    let numbers = |name: &str| -> (u32, u32) {
        let digits = line.split(&format!("{name}=")).nth(1).and_then(|rest| rest.split_whitespace().next()).expect("the modes are said");
        let (keys, screen) = digits.split_once(',').expect("keys and screen");
        (u32::from_str_radix(keys, 16).unwrap(), u32::from_str_radix(screen, 16).unwrap())
    };
    let (before, during) = (numbers("before"), numbers("during"));
    assert_eq!(during.0 & 0x0001, 0, "Control-C is a key, not an event: {line}");
    assert_eq!(during.0 & 0x0006, 0, "no line at a time and no echo: {line}");
    assert_ne!(during.0 & 0x0200, 0, "the keys are asked for as VT: {line}");
    assert_eq!(during.1 & 0x0007, 0x0007, "the screen is processed, wraps and takes escapes: {line}");
    assert_eq!(during.1 & 0x0008, 0, "a newline goes back to the first column: {line}");

    let pane = Pane::start(&heard.handle);
    // Letters, Return, Control-C and Escape alone: each is the key it is. Control-C does not end the program (the console is raw), and a lone Escape is told from the
    // start of an arrow by its being alone for a moment.
    pane.write("ab\r\x03");
    pane.write("\x1b");
    let text = heard.until("the first keys", |text| text.contains("KEY Esc"));
    let mut place = 0;
    for key in ["KEY Char('a')", "KEY Char('b')", "KEY Enter", "KEY Ctrl('c')", "KEY Esc"] {
        place = at(&text, key, place);
    }
    assert!(process.try_wait().expect("the program can be asked").is_none(), "Control-C was a key, and the program is still there");
    // An arrow, Alt and a letter, Delete, and letters that are not ASCII (an emoji is two units of 16 bits that the console gives as two records): as a Unix terminal sends them.
    pane.write("\x1b[A\x1bb\x1b[3~\u{43f}\u{440}\u{1F600}");
    let text = heard.until("the arrow and the letters", |text| text.contains("KEY Char('\u{1F600}')"));
    let mut place = 0;
    for key in ["KEY Up", "KEY Alt('b')", "KEY Delete", "KEY Char('\u{43f}')", "KEY Char('\u{440}')", "KEY Char('\u{1F600}')"] {
        place = at(&text, key, place);
    }

    // The frame of a window, as `chat::input_command` makes it and `write_pane` writes it: whole, with the letters that need care in it.
    let (frame, json) = say("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} ; \"quoted\" \\ \u{1F600}\r\nline two \u{7} \u{1b} end", &["C:\\Users\\me\\a b.txt"]);
    assert!(frame.starts_with("\x1b]7701;") && frame.ends_with('\x07'));
    pane.write(frame.as_str());
    let chat_line = format!("CHAT {}", tally(&json));
    let text = heard.until("the frame", |text| text.contains(&chat_line));
    at(&text, &chat_line, 0);
    // A frame between two letters in one write, and a second frame at once after it: each arrives, in order, and the letters are what they were.
    let (cancel, cancel_json) = (chat::input_command(&Input::Cancel), serde_json::to_string(&Input::Cancel).unwrap());
    pane.write([b"x".as_slice(), cancel.as_bytes(), b"y", cancel.as_bytes()].concat());
    let cancelled = format!("CHAT {}", tally(&cancel_json));
    let text = heard.until("the second pair of frames", |text| text.matches(&cancelled).count() >= 2 && text.contains("KEY Char('y')"));
    let mut place = at(&text, "KEY Char('x')", at(&text, &chat_line, 0));
    place = at(&text, &cancelled, place);
    place = at(&text, "KEY Char('y')", place);
    at(&text, &cancelled, place);
    // The most that a window says is a frame as well (`chat::too_long_to_say` turns away what is longer): 100,000 letters of text.
    let long_text = "word ".repeat(20_000);
    let (long, long_json) = say(&long_text, &[]);
    assert!(!chat::too_long_to_say(&Input::Say { text: long_text.clone(), files: Vec::new() }), "a frame of the size that is tried is one that a window sends");
    pane.write(long.as_str());
    let long_line = format!("CHAT {}", tally(&long_json));
    let text = heard.until("the long frame", |text| text.contains(&long_line));
    at(&text, &long_line, 0);

    // Ctrl-D ends it: the console is put back as it was.
    pane.write("\x04");
    let text = heard.until("DONE", |text| text.contains("DONE after="));
    let done = text.lines().find(|line| line.starts_with("DONE")).unwrap_or_else(|| panic!("no DONE line in {:?}", tail(&text)));
    assert_eq!(done.trim(), format!("DONE after={:x},{:x}", before.0, before.1), "the console is as it was before it was made raw: {done}");
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some(), "the program ends");
}
