//! Keys, a focus report and a paste as ConPTY takes them (t4 of `build178`): the bytes a pane writes for a key (`control::key_bytes`, the table that
//! `cursio keys` and the `[keys]` entries type from), what a program that asked the console for VT input reads of them, what `cmd.exe` and
//! PowerShell make of them as the edit of their line, and what the console says of itself at its start (`ESC [ ? 9001 h`, the win32 input mode)
//! and that the pane does not answer it. No Windows program prints the bytes it was typed, so the program that reads is this test program itself,
//! started again as its own stand-in (`CURSIO_STAND_IN`): it asks for VT input and tells each read as hex on a line of its own.

use super::screen::Screen;
use super::win::{spawn, Process, WinPtyHandle};
use super::win_tests::{cmd_exe, ended_within, environment, patience, plain, read_until, start, system_program};
use crate::control::key_bytes;
use crate::testkit::scratch::Scratch;
use alacritty_terminal::term::TermMode;
use std::ffi::c_void;
use std::io::Write;
use std::time::{Duration, Instant};

const STAND_IN: &str = "CURSIO_STAND_IN";
const READS_VT: &str = "reads_vt_input";
const STAND_IN_TEST: &str = "the_program_that_tells_what_it_reads_is_this_test_program_started_again_and_does_nothing_otherwise";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    fn SetConsoleCP(code_page: u32) -> i32;
    fn ReadFile(handle: *mut c_void, buffer: *mut u8, count: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
}

/// The program on the other side. Started as itself (`stand_in`) it asks the console for VT input and nothing else (no line, no echo, no Ctrl-C of the
/// console: the byte 3 is read as a byte), says READY, and tells every read as `GOT` and the hex of its bytes until it reads the byte 0x1d.
#[test]
fn the_program_that_tells_what_it_reads_is_this_test_program_started_again_and_does_nothing_otherwise() {
    if std::env::var_os(STAND_IN).as_deref() != Some(std::ffi::OsStr::new(READS_VT)) {
        return;
    }
    const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6;
    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;
    // SAFETY: calls of the console API on the handle of this program's own input, and reads into a buffer that has the length that it is told.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        SetConsoleCP(65001);
        SetConsoleMode(input, ENABLE_VIRTUAL_TERMINAL_INPUT);
        print!("READY\r\n");
        let mut buffer = [0u8; 4096];
        loop {
            let mut count = 0u32;
            if ReadFile(input, buffer.as_mut_ptr(), buffer.len() as u32, &mut count, std::ptr::null_mut()) == 0 || count == 0 {
                break;
            }
            let bytes = &buffer[..count as usize];
            print!("GOT {}\r\n", hex(bytes));
            if bytes.contains(&0x1d) {
                break;
            }
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes of every read that the stand-in told of in `output`: whole lines only, the one that is still being written is not there yet.
fn told(output: &[u8]) -> Vec<u8> {
    let text = plain(output);
    let mut lines: Vec<&str> = text.split('\n').collect();
    lines.pop();
    lines
        .iter()
        .filter_map(|line| line.trim().strip_prefix("GOT "))
        .flat_map(|digits| (0..digits.len() / 2).map(move |at| u8::from_str_radix(&digits[at * 2..at * 2 + 2], 16).unwrap_or(0)))
        .collect()
}

fn stand_in() -> (Process, WinPtyHandle) {
    let program = std::env::current_exe().expect("this program has a path").to_string_lossy().into_owned();
    let module = module_path!().split_once("::").map_or("", |(_, path)| path);
    let mut environment = environment();
    environment.push((STAND_IN.into(), READS_VT.into()));
    let arguments: Vec<String> = ["--exact", &format!("{module}::{STAND_IN_TEST}"), "--nocapture", "--test-threads", "1"].iter().map(|word| word.to_string()).collect();
    let (process, handle) = spawn(&program, &arguments, None, &environment, 100, 30).expect("a console and the stand-in on it");
    read_until(&handle, |text| text.contains("READY")).unwrap_or_else(|text| panic!("the stand-in did not come up: {text:?}"));
    (process, handle)
}

/// What the stand-in read of `bytes` once they were written: the bytes of every read it told of, until it was quiet for a moment after the first.
fn read_after(handle: &WinPtyHandle, bytes: &[u8]) -> Vec<u8> {
    let mut writer = handle;
    writer.write_all(bytes).expect("the keys go in");
    let deadline = Instant::now() + patience();
    let mut all = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let heard = !told(&all).is_empty();
        match handle.read_timeout(&mut buffer, if heard { 300 } else { 100 }) {
            Some(0) => break,
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None if heard => break,
            None => {}
        }
        assert!(Instant::now() < deadline, "the stand-in read nothing of {bytes:?}: {:?}", plain(&all));
    }
    told(&all)
}

fn finish(mut process: Process, handle: WinPtyHandle) {
    let mut writer = &handle;
    let _ = writer.write_all(&[0x1d]);
    if ended_within(&mut process, Duration::from_secs(5)).is_none() {
        handle.kill();
        assert!(ended_within(&mut process, Duration::from_secs(10)).is_some());
    }
}

/// A key by its name in `cursio keys`, the bytes that the pane writes for it, and the bytes that a program that asked the console for VT input reads
/// (the console parses what the pane writes into keys and writes them out again as VT to such a program: these are all one).
const KEYS: &[(&str, &str)] = &[
    ("enter", "0d"),
    ("tab", "09"),
    ("shift-tab", "1b5b5a"),
    ("backspace", "7f"),
    ("esc", "1b"),
    ("delete", "1b5b337e"),
    ("insert", "1b5b327e"),
    ("up", "1b5b41"),
    ("down", "1b5b42"),
    ("right", "1b5b43"),
    ("left", "1b5b44"),
    ("home", "1b5b48"),
    ("end", "1b5b46"),
    ("pageup", "1b5b357e"),
    ("pagedown", "1b5b367e"),
    ("f1", "1b4f50"),
    ("f4", "1b4f53"),
    ("f5", "1b5b31357e"),
    ("f12", "1b5b32347e"),
    ("ctrl-a", "01"),
    ("ctrl-c", "03"),
    ("ctrl-d", "04"),
    ("ctrl-space", "00"),
    ("alt-b", "1b62"),
    ("alt-x", "1b78"),
    ("alt-enter", "1b0d"),
    ("alt-up", "1b5b313b3341"),
    ("alt-left", "1b62"),
];

/// What else a pane writes, as hex, and what such a program reads of it: the keys that the window's own encoder (`keys::legacy`) makes with Control and
/// Shift held; the report of focus that a pane writes when it gains or loses it (the console asked for it, `?1004`), which is no key and is read as
/// nothing; the brackets of a paste, which a program that asked for them (`?2004`) is meant to read, and does; and a key as the win32 input mode writes
/// it, which the console takes though nothing asked it to: the pane writes two of them, the Shift key, after a new size, and it could write more.
const AS_WRITTEN: &[(&str, &str, &str)] = &[
    ("ctrl-backspace", "08", "08"),
    ("ctrl-left", "1b5b313b3544", "1b5b313b3544"),
    ("shift-up", "1b5b313b3241", "1b5b313b3241"),
    ("ctrl-delete", "1b5b333b357e", "1b5b333b357e"),
    ("focus in, then x", "1b5b4978", "78"),
    ("focus out, then x", "1b5b4f78", "78"),
    ("a paste of hi in brackets, then x", "1b5b3230307e68691b5b3230317e78", "1b5b3230307e68691b5b3230317e78"),
    ("a paste of two lines in brackets, then x", "1b5b3230307e610d621b5b3230317e78", "1b5b3230307e610d621b5b3230317e78"),
    ("a in the win32 input mode, down and up, then x", "1b5b36353b33303b39373b313b303b315f1b5b36353b33303b39373b303b303b315f78", "6178"),
    // What a pane writes after a new size (`frames::SIZE_TAKEN`): the Shift key, which is no letter and is read as nothing.
    ("the Shift key in the win32 input mode, down and up, then x", "1b5b31363b34323b303b313b31363b315f1b5b31363b34323b303b303b303b315f78", "78"),
];

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).map(|at| u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).expect("hex")).collect()
}

#[test]
fn what_a_program_that_asked_for_vt_input_reads_of_the_keys_the_pane_types_of_a_paste_and_of_a_report_of_focus() {
    let (process, handle) = stand_in();
    let mut wrong = Vec::new();
    for &(name, read) in KEYS {
        let bytes = key_bytes(name, false).unwrap_or_else(|| panic!("{name} is not a key"));
        let got = read_after(&handle, &bytes);
        if hex(&bytes) != read || hex(&got) != read {
            wrong.push(format!("{name}: the pane writes {}, the program reads {}, both should be {read}", hex(&bytes), hex(&got)));
        }
    }
    for &(name, written, read) in AS_WRITTEN {
        let got = hex(&read_after(&handle, &unhex(written)));
        if got != read {
            wrong.push(format!("{name}: written {written}, the program reads {got}, not {read}"));
        }
    }
    finish(process, handle);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A shell on a console, and what it drew, kept as the screen that a pane makes of it.
struct Shell {
    process: Process,
    handle: WinPtyHandle,
    screen: Screen,
}

impl Shell {
    /// `cwd` is a folder of the test's own: PowerShell writes a cache of its modules to the folder it began in when it does not find the one of the
    /// person's profile, and the folder that the tests run in is the repository.
    fn start(program: &str, arguments: &[&str], cwd: &std::path::Path) -> Shell {
        let arguments: Vec<String> = arguments.iter().map(|word| word.to_string()).collect();
        let (process, handle) = spawn(program, &arguments, Some(cwd), &environment(), 100, 30).expect("a console and a shell on it");
        handle.wait_for_output(Duration::from_secs(30));
        let mut shell = Shell { process, handle, screen: Screen::new(100, 30, 200) };
        shell.settle_at_prompt();
        shell
    }

    /// Takes what the shell draws until a row of the screen ends with the mark of a prompt (`>`: `cmd` and PowerShell both end theirs with it) and the shell has been quiet for a moment
    /// after it, or until the patience ran out. A shell that is slow to start (PowerShell on a machine that is busy needs seconds) is waited for by what it shows, and not by a silence
    /// of some hundred milliseconds that its loading can outlast: the keys that were typed before its line editor read them were edited by another one.
    fn settle_at_prompt(&mut self) {
        let deadline = Instant::now() + patience();
        while Instant::now() < deadline && !self.screen.text().lines().any(|row| row.trim_end().ends_with('>')) {
            self.quiet(100);
        }
        self.quiet(400);
    }

    /// Takes what the shell draws once a key was written: the first of it, for as long as `first_within` (a shell that is slow to take a key, as one on a busy machine is, is not left
    /// behind by a silence that is only its slowness: the next key would reach it with this one, and an Escape that comes with the letter after it is Alt and that letter), and then until it has
    /// been quiet for `ms`.
    fn settle(&mut self, first_within: Duration, ms: i32) {
        let mut buffer = [0u8; 4096];
        let deadline = Instant::now() + first_within;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match self.handle.read_timeout(&mut buffer, left.as_millis().clamp(1, 1000) as i32) {
                Some(0) => return,
                Some(count) => {
                    self.screen.feed(&buffer[..count]);
                    break;
                }
                None => {}
            }
        }
        self.quiet(ms);
    }

    /// Takes what the shell draws until it has been quiet for `ms`.
    fn quiet(&mut self, ms: i32) {
        let mut buffer = [0u8; 4096];
        let deadline = Instant::now() + patience();
        while Instant::now() < deadline {
            match self.handle.read_timeout(&mut buffer, ms) {
                Some(0) | None => break,
                Some(count) => self.screen.feed(&buffer[..count]),
            }
        }
    }

    /// One key: written alone, and given a moment, as a person's is (an Escape that comes with the letter after it is Alt and that letter).
    fn press(&mut self, key: &Key) {
        let bytes = match key {
            Key::Text(text) => text.as_bytes().to_vec(),
            Key::Press(name) => key_bytes(name, false).unwrap_or_else(|| panic!("{name} is not a key")),
            Key::Raw(bytes) => bytes.to_vec(),
        };
        let mut writer = &self.handle;
        writer.write_all(&bytes).expect("the keys go in");
        // A key that edits the line is answered by a redraw, and is waited for; what a window writes that is no key (a report of focus, the brackets of a paste) draws nothing.
        match key {
            Key::Raw(_) => self.quiet(150),
            Key::Text(_) | Key::Press(_) => self.settle(crate::testkit::slack_for(Duration::from_millis(600)), 150),
        }
    }

    /// How many rows of the screen say just `word`, once it was said `at_least` times or the patience ran out, and a moment after.
    fn rows_saying(&mut self, word: &str, at_least: usize) -> usize {
        let count = |shell: &Shell| shell.screen.text().lines().filter(|row| row.trim() == word).count();
        let deadline = Instant::now() + patience();
        while count(self) < at_least && Instant::now() < deadline {
            self.quiet(100);
        }
        self.quiet(300);
        count(self)
    }

    fn end(mut self) {
        self.handle.kill();
        let _ = ended_within(&mut self.process, Duration::from_secs(10));
    }
}

enum Key {
    Text(&'static str),
    Press(&'static str),
    Raw(&'static [u8]),
}
use Key::{Press, Raw, Text};

/// Keys that edit a line, and the word that the line prints when it is run: how many rows say it, and a word that no row may say. The last two are
/// what a window writes that is no key: a report of focus, and a paste in brackets (a shell that did not ask for them takes neither as text).
const EDITS: &[(&[Key], &str, usize, &str)] = &[
    (&[Text("echo abc"), Press("left"), Press("backspace"), Press("enter")], "ac", 1, ""),
    (&[Text("echo abcd"), Press("left"), Press("left"), Press("delete"), Press("enter")], "abd", 1, ""),
    (&[Text("xecho eh"), Press("home"), Press("delete"), Press("enter")], "eh", 1, ""),
    (&[Text("echo fg"), Press("home"), Press("end"), Text("h"), Press("enter")], "fgh", 1, ""),
    (&[Text("echo zzz"), Press("esc"), Text("echo yy"), Press("enter")], "yy", 1, "zzz"),
    (&[Text("echo abcd"), Raw(b"\x08"), Text("x"), Press("enter")], "x", 1, "abcdx"),
    (&[Text("echo hist"), Press("enter"), Press("up"), Press("enter")], "hist", 2, ""),
    (&[Text("echo f"), Raw(b"\x1b[I"), Raw(b"\x1b[O"), Text("x"), Press("enter")], "fx", 1, ""),
    (&[Raw(b"\x1b[200~"), Text("echo pq"), Raw(b"\x1b[201~"), Press("enter")], "pq", 1, ""),
];

#[test]
fn the_keys_the_pane_types_edit_the_line_of_a_cmd_and_of_a_powershell_and_a_report_of_focus_or_the_brackets_of_a_paste_are_not_text() {
    let powershell = system_program("WindowsPowerShell\\v1.0\\powershell.exe");
    let shells: [(&str, String, &[&str]); 2] = [("cmd", cmd_exe(), &["/d", "/q", "/k"]), ("powershell", powershell, &["-NoLogo", "-NoProfile"])];
    let scratch = Scratch::new("keys-edit-the-line");
    let mut wrong = Vec::new();
    for (name, program, arguments) in shells {
        let mut shell = Shell::start(&program, arguments, scratch.create());
        for (keys, word, times, never) in EDITS {
            for key in *keys {
                shell.press(key);
            }
            let got = shell.rows_saying(word, *times);
            let refused = !never.is_empty() && shell.rows_saying(never, 0) > 0;
            if got != *times || refused {
                wrong.push(format!("{name}: {word}: {got} rows, want {times}; {never:?} seen: {refused}"));
            }
        }
        if !wrong.is_empty() {
            eprintln!("{name} drew:\n{}", shell.screen.text());
        }
        shell.end();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_console_asks_at_its_start_for_the_win32_input_mode_and_for_focus_and_the_pane_takes_the_second_and_answers_neither() {
    let (mut process, handle) = start(&["/d", "/q", "/k"]);
    let mut all = Vec::new();
    let mut buffer = [0u8; 4096];
    let deadline = Instant::now() + patience();
    while Instant::now() < deadline {
        match handle.read_timeout(&mut buffer, 400) {
            Some(0) => break,
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None if !all.is_empty() => break,
            None => {}
        }
    }
    let text = String::from_utf8_lossy(&all).into_owned();
    assert!(text.contains("\u{1b}[?9001h"), "the console did not ask for the win32 input mode: {text:?}");
    assert!(text.contains("\u{1b}[?1004h"), "the console did not ask for the reports of focus: {text:?}");
    let mut screen = Screen::new(100, 30, 100);
    screen.feed(&all);
    assert!(screen.term.mode().contains(TermMode::FOCUS_IN_OUT), "the pane does not take the reports of focus it was asked for");
    assert_eq!(screen.said(), Vec::<String>::new(), "the pane answered the console on its own: keys go on as VT, which the console takes");
    handle.kill();
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some());
}
