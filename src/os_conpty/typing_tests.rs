//! What a person types and pastes into a pane reaches its program whole, and a program that never reads holds up nobody (t6 of `build178`). The pane's
//! own writes are one thread (`server::write_pane`), which takes what the window typed from a queue and writes it into the console's input pipe, so that
//! the window's own thread only ever hands bytes to the queue (`Pane::write`); these tests run that thread on a real console and look at what stands
//! behind it. Two programs read for them that no Windows has: this test program, started again as its own stand-in (`CURSIO_STAND_IN_TYPING`), one that
//! reads text as 16-bit units (as a program that does not use the OEM code page does) and tells how many it read, what they add up to and which were
//! first and last, and one that never reads at all. The shells are `cmd.exe` and `powershell.exe`, which say what they were typed; `more` reads lines.

use super::screen::Screen;
use super::win::{spawn, Process, WinPtyHandle};
use super::win_tests::{cmd_exe, ended_within, environment, patience, plain, read_until, system_program};
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::ffi::{c_void, OsString};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const STAND_IN: &str = "CURSIO_STAND_IN_TYPING";
const READS_TEXT: &str = "reads_text";
const READS_NOTHING: &str = "reads_nothing";
const STAND_IN_TEST: &str = "the_programs_that_read_text_or_nothing_are_this_test_program_started_again_and_do_nothing_otherwise";
/// What the text that is read ends with: the unit 0x1d, which no text of these tests has.
const END: u16 = 0x1d;
/// The start of the sum of the units (FNV-1a over 16-bit units).
const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// What a program that is ended by Ctrl-C (or by its console going) exits with: `STATUS_CONTROL_C_EXIT`.
const CONTROL_C_EXIT: i32 = 0xC000_013A_u32 as i32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn SetConsoleMode(handle: *mut c_void, mode: u32) -> i32;
    fn ReadConsoleW(input: *mut c_void, buffer: *mut u16, count: u32, read: *mut u32, control: *mut c_void) -> i32;
}

fn fold(sum: u64, unit: u16) -> u64 {
    (sum ^ u64::from(unit)).wrapping_mul(0x0000_0100_0000_01b3)
}

fn hex_of<'a>(units: impl Iterator<Item = &'a u16>) -> String {
    units.map(|unit| format!("{unit:04x}")).collect::<Vec<_>>().join(".")
}

/// The two programs on the other side, which are this test program started again. `reads_text` asks the console for VT input and for nothing else (no
/// line, no echo, no Ctrl-C of the console), says READY, reads units until it reads the unit 0x1d, and says `DONE` with how many it read, their sum,
/// and its first four and last four. `reads_nothing` says READY and then does not read for two minutes, with the console as it was given (Ctrl-C ends it).
#[test]
fn the_programs_that_read_text_or_nothing_are_this_test_program_started_again_and_do_nothing_otherwise() {
    let role = std::env::var(STAND_IN).unwrap_or_default();
    if role == READS_NOTHING {
        print!("READY\r\n");
        std::thread::sleep(Duration::from_secs(120));
    }
    if role != READS_TEXT {
        return;
    }
    const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6;
    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;
    // SAFETY: calls of the console API on the handle of this program's own input, and reads into a buffer that has the length that it is told.
    unsafe {
        let input = GetStdHandle(STD_INPUT_HANDLE);
        SetConsoleMode(input, ENABLE_VIRTUAL_TERMINAL_INPUT);
        print!("READY\r\n");
        let (mut units, mut sum) = (0u64, BASIS);
        let (mut first, mut last): (Vec<u16>, std::collections::VecDeque<u16>) = (Vec::new(), Default::default());
        let mut buffer = [0u16; 8192];
        'reading: loop {
            let mut read = 0u32;
            if ReadConsoleW(input, buffer.as_mut_ptr(), buffer.len() as u32, &mut read, std::ptr::null_mut()) == 0 || read == 0 {
                break;
            }
            for &unit in &buffer[..read as usize] {
                if unit == END {
                    break 'reading;
                }
                units += 1;
                sum = fold(sum, unit);
                if first.len() < 4 {
                    first.push(unit);
                }
                if last.len() == 4 {
                    last.pop_front();
                }
                last.push_back(unit);
            }
        }
        print!("DONE {units} {sum:016x} {} {}\r\n", hex_of(first.iter()), hex_of(last.iter()));
    }
}

/// What a program that read `text` has to say of it.
fn done_for(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let sum = units.iter().fold(BASIS, |sum, &unit| fold(sum, unit));
    let first: Vec<u16> = units.iter().copied().take(4).collect();
    let last: Vec<u16> = units[units.len().saturating_sub(4)..].to_vec();
    format!("DONE {} {sum:016x} {} {}", units.len(), hex_of(first.iter()), hex_of(last.iter()))
}

fn stand_in(role: &str) -> (Process, WinPtyHandle) {
    let program = std::env::current_exe().expect("this program has a path").to_string_lossy().into_owned();
    let module = module_path!().split_once("::").map_or("", |(_, path)| path);
    let mut environment = environment();
    environment.push((STAND_IN.into(), role.into()));
    let arguments: Vec<String> = ["--exact", &format!("{module}::{STAND_IN_TEST}"), "--nocapture", "--test-threads", "1"].iter().map(|word| word.to_string()).collect();
    let (process, handle) = spawn(&program, &arguments, None, &environment, 120, 30).expect("a console and the stand-in on it");
    read_until(&handle, |text| text.contains("READY")).unwrap_or_else(|text| panic!("the stand-in did not come up: {text:?}"));
    (process, handle)
}

/// The writer of a pane, as the server starts it (`server::write_pane`): a queue that the window's side hands bytes to, and the thread that takes them
/// from it and writes them into the console.
struct PaneWriter {
    queue: mpsc::Sender<Vec<u8>>,
    thread: std::thread::JoinHandle<()>,
}

impl PaneWriter {
    fn start(handle: &WinPtyHandle) -> PaneWriter {
        let (queue, bytes) = mpsc::channel();
        let console = handle.try_clone().expect("a second handle to the console");
        let thread = std::thread::spawn(move || crate::server::write_pane(console, bytes));
        PaneWriter { queue, thread }
    }

    /// What `Pane::write` does on the window's side: hands the bytes over. How long that took.
    fn write(&self, bytes: Vec<u8>) -> Duration {
        let began = Instant::now();
        self.queue.send(bytes).expect("the writer of the pane is there");
        began.elapsed()
    }

    /// Whether the writer is over within `limit` of there being nothing more to give it.
    fn ends_within(self, limit: Duration) -> bool {
        drop(self.queue);
        let until = Instant::now() + slack_for(limit);
        while !self.thread.is_finished() {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }
}

/// What the stand-in says when it is done reading: its line, or what came instead when the screen ended or the time ran out.
fn read_done(handle: &WinPtyHandle) -> String {
    let deadline = Instant::now() + slack_for(Duration::from_secs(120));
    let mut all = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let text = plain(&all);
        if let Some(line) = text.lines().find(|line| line.starts_with("DONE ")) {
            return line.trim().to_string();
        }
        if Instant::now() >= deadline {
            return format!("nothing in time, only {text:?}");
        }
        match handle.read_timeout(&mut buffer, 100) {
            Some(0) => return format!("the screen ended, with only {text:?}"),
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None => {}
        }
    }
}

// "Привет" and the two names of a person on a Russian Windows, who has a Cyrillic folder of her own and a Cyrillic name in her environment.
const HELLO: &str = "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}";
const IVAN: &str = "\u{418}\u{432}\u{430}\u{43d} \u{417}\u{443}\u{435}\u{432}";
const PETR: &str = "\u{41f}\u{451}\u{442}\u{440} \u{401}\u{436}\u{438}\u{43a}\u{43e}\u{432}";
const GRINNING: &str = "\u{1F600}";
/// A person at a laptop and a computer: the emoji of two that are joined by a zero-width joiner, which is one picture.
const TECHNOLOGIST: &str = "\u{1F9D1}\u{200D}\u{1F4BB}";
const JAPANESE: &str = "\u{65e5}\u{672c}\u{8a9e}";

/// A paste of a little more than a megabyte: lines of ASCII, Cyrillic, an emoji, Japanese, ended with the carriage return that a paste is written with.
fn paste_of_a_megabyte() -> String {
    let mut text = String::new();
    let mut at = 0;
    while text.len() < 1 << 20 {
        text.push_str(&format!("line {at}: {HELLO} {GRINNING} {JAPANESE} the quick brown fox\r"));
        at += 1;
    }
    text
}

#[test]
fn what_the_writer_of_a_pane_writes_of_a_long_line_of_the_ends_of_a_line_of_unicode_and_of_a_megabyte_reaches_a_program_whole() {
    let cases: Vec<(&str, String)> = vec![
        ("a line of a hundred thousand letters", "x".repeat(100_000)),
        ("a carriage return and a line feed, a line feed, a carriage return", "first line\r\nsecond line\nthird line\rfourth".to_string()),
        ("Cyrillic, a path with it, an emoji, two joined, a combining accent, Japanese", format!("{IVAN} C:\\Users\\{IVAN}\\{HELLO} {GRINNING} {TECHNOLOGIST} e\u{301} {JAPANESE}")),
        ("a paste of a megabyte", paste_of_a_megabyte()),
    ];
    let mut wrong = Vec::new();
    for (name, text) in cases {
        let (process, handle) = stand_in(READS_TEXT);
        let pane = PaneWriter::start(&handle);
        let mut bytes = text.clone().into_bytes();
        bytes.push(END as u8);
        let handed = pane.write(bytes);
        let said = read_done(&handle);
        let (wanted, wrote) = (done_for(&text), pane.ends_within(Duration::from_secs(10)));
        if said != wanted || !wrote || handed >= Duration::from_secs(1) {
            wrong.push(format!("{name}: the program says {said:?}, not {wanted:?}; the writer is over: {wrote}; the window's side waited {handed:?}"));
        }
        handle.kill();
        let mut process = process;
        let _ = ended_within(&mut process, Duration::from_secs(10));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_first_key_after_a_new_size_of_the_console_is_written_behind_a_key_that_the_program_reads_nothing_of_and_after_the_console_had_time_to_take_the_size() {
    let (process, handle) = stand_in(READS_TEXT);
    let pane = PaneWriter::start(&handle);
    // What `resize` queues as it gives the console a size, and the key that is typed at once.
    let began = Instant::now();
    pane.write(super::frames::SIZE_TAKEN.to_vec());
    pane.write(vec![b'x', END as u8]);
    let said = read_done(&handle);
    let waited = began.elapsed();
    let wrote = pane.ends_within(Duration::from_secs(10));
    handle.kill();
    let mut process = process;
    let _ = ended_within(&mut process, Duration::from_secs(10));
    assert_eq!(said, done_for("x"), "the program read the one letter and nothing of the key before it");
    assert!(waited >= super::frames::SIZE_SETTLES, "the letter was read {waited:?} after the size, with the console not given {:?} to take it", super::frames::SIZE_SETTLES);
    assert!(wrote, "the writer of the pane is over");
}

/// A shell on a console of 100 columns, what it drew kept as the screen that a pane makes of it, and the keys of the person typed through the writer of
/// the pane.
struct Typed {
    process: Process,
    handle: WinPtyHandle,
    pane: Option<PaneWriter>,
    screen: Screen,
}

impl Typed {
    /// `cwd` is a folder of the test's own: PowerShell writes a cache of its modules to the folder it began in when it does not find the person's profile.
    fn start(program: &str, arguments: &[&str], cwd: &Path, environment: &[(OsString, OsString)]) -> Typed {
        let arguments: Vec<String> = arguments.iter().map(|word| word.to_string()).collect();
        let (process, handle) = spawn(program, &arguments, Some(cwd), environment, 100, 30).expect("a console and a program on it");
        handle.wait_for_output(Duration::from_secs(30));
        let pane = Some(PaneWriter::start(&handle));
        let mut shell = Typed { process, handle, pane, screen: Screen::new(100, 30, 5000) };
        shell.quiet(500);
        // A shell that is slow to come up (PowerShell 5.1 on a machine that scans what it starts) is quiet for seconds before it draws its prompt, and the half second of
        // quiet above is not the prompt: what is typed is looked for on the screen only once the shell has drawn something.
        let until = Instant::now() + patience();
        while shell.screen.text().trim().is_empty() && Instant::now() < until {
            shell.quiet(500);
        }
        shell
    }

    /// Takes what the program draws until it has been quiet for `ms`.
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

    /// Types `text` into the pane, as a window does, and gives the program a moment to answer.
    fn type_in(&mut self, text: &str, ms: i32) {
        self.pane.as_ref().expect("the pane is not ended").write(text.as_bytes().to_vec());
        self.quiet(ms);
    }

    /// Types `text`, and takes what the program draws until the screen says what is wanted of it (`done`) or the patience is over. A shell that is slow to
    /// run a line (PowerShell 5.1 builds the cache of its modules when it finds none, and a line that is typed meanwhile waits for it) is waited for, and
    /// not given up on after a quiet half second.
    fn type_until(&mut self, text: &str, done: impl Fn(&Typed) -> bool) {
        self.pane.as_ref().expect("the pane is not ended").write(text.as_bytes().to_vec());
        let until = Instant::now() + patience();
        loop {
            self.quiet(300);
            if done(self) || Instant::now() >= until {
                break;
            }
        }
    }

    /// Everything on the screen and in its history with no blank in it, so that what a row of 100 columns cut in two, and the empty cell that follows a wide
    /// letter, are not in the way.
    fn compact(&self) -> String {
        self.screen.text().chars().filter(|letter| !letter.is_whitespace()).collect()
    }

    fn end(mut self) {
        self.handle.kill();
        let _ = ended_within(&mut self.process, Duration::from_secs(10));
        if let Some(pane) = self.pane.take() {
            let _ = pane.ends_within(Duration::from_secs(10));
        }
    }
}

fn without_blanks(text: &str) -> String {
    text.chars().filter(|letter| !letter.is_whitespace()).collect()
}

fn the_shells() -> [(&'static str, String, Vec<&'static str>); 2] {
    [
        ("cmd", cmd_exe(), vec!["/d", "/q", "/k"]),
        ("PowerShell", system_program("WindowsPowerShell\\v1.0\\powershell.exe"), vec!["-NoLogo", "-NoProfile"]),
    ]
}

#[test]
fn a_cyrillic_name_an_emoji_and_japanese_typed_into_cmd_and_powershell_are_said_back_whole_in_a_cyrillic_folder_with_a_cyrillic_variable() {
    let base = Scratch::new("typing-unicode");
    let folder = base.create().join(IVAN);
    std::fs::create_dir_all(&folder).expect("a folder named in Cyrillic");
    let mut environment = environment();
    environment.push(("CURSIO_TYPED_NAME".into(), PETR.into()));
    let said = format!("{HELLO} {IVAN} {GRINNING} {JAPANESE}");
    let mut wrong = Vec::new();
    for (name, program, arguments) in the_shells() {
        let mut shell = Typed::start(&program, &arguments, &folder, &environment);
        let (wanted, petr) = (without_blanks(&said), without_blanks(PETR));
        shell.type_until(&format!("echo \"{said}\"\r"), |shell| shell.compact().matches(&wanted).count() >= 2);
        shell.type_until(if name == "cmd" { "echo %CURSIO_TYPED_NAME%\r" } else { "echo $env:CURSIO_TYPED_NAME\r" }, |shell| shell.compact().contains(&petr));
        let screen = shell.compact();
        let (folder_said, said_back, variable) =
            (screen.contains(&without_blanks(IVAN)), screen.matches(&wanted).count(), screen.matches(&without_blanks(PETR)).count());
        if !folder_said || said_back < 2 || variable < 1 {
            wrong.push(format!("{name}: its folder is on its screen: {folder_said}; the line it was typed was seen {said_back} times (twice, as typed and as said); its variable {variable} times; the screen:\n{}", shell.screen.text()));
        }
        shell.end();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_long_line_typed_into_cmd_and_into_powershell_is_said_back_whole() {
    let base = Scratch::new("typing-long");
    let folder = base.create();
    // cmd holds a line of 8191 letters, and a longer one is its own refusal. PowerShell's line editor draws the line again at every letter, and one that is
    // taller than the screen (30 rows of 100) it draws over and over with the copies left in the history: 2000 letters are the most that it says whole.
    for (name, program, arguments) in the_shells() {
        let length = if name == "cmd" { 8000 } else { 2000 };
        let mut shell = Typed::start(&program, &arguments, folder, &environment());
        let before = shell.screen.text().matches('q').count();
        // Until the line is on the screen twice, and not for a quiet moment: a shell on a busy PC is silent for seconds between drawing what was typed and running it.
        shell.type_until(&format!("echo {}\r", "q".repeat(length)), |shell| shell.screen.text().matches('q').count().saturating_sub(before) >= 2 * length);
        let after = shell.screen.text().matches('q').count();
        assert_eq!(after - before, 2 * length, "{name}: the line of {length} letters is on the screen as it was typed and as it was said");
        shell.end();
    }
}

#[test]
fn more_reads_the_lines_that_a_pane_types_to_the_end_mark_and_says_them_again() {
    let base = Scratch::new("typing-more");
    let mut shell = Typed::start(&cmd_exe(), &["/d", "/c", "more"], base.create(), &environment());
    let rows = |shell: &Typed, line: &str| shell.screen.text().lines().filter(|row| row.trim() == line).count();
    // Until both lines are on the screen twice, and not for a quiet moment: `more` on a busy PC says what was typed seconds after it was typed. Then the quiet moment, in which a third copy would show.
    shell.type_until("first line\rsecond line\r", |shell| rows(shell, "first line") >= 2 && rows(shell, "second line") >= 2);
    shell.quiet(800);
    assert_eq!((rows(&shell, "first line"), rows(&shell, "second line")), (2, 2), "typed, and said again by `more`:\n{}", shell.screen.text());
    shell.type_in("\u{1a}\r", 500);
    let status = ended_within(&mut shell.process, Duration::from_secs(10)).expect("the end mark ends `more`");
    assert_eq!(status.code(), Some(0), "{}", shell.screen.text());
    shell.end();
}

#[test]
fn a_program_that_never_reads_holds_up_the_writer_of_its_pane_and_no_other_thread_and_closing_the_pane_lets_the_writer_go() {
    let (mut process, handle) = stand_in(READS_NOTHING);
    let pane = PaneWriter::start(&handle);
    // 64 MB, in pieces of 1 MB: a console takes about a megabyte a second of it, and keeps what no program reads, without a bound.
    let slowest = (0..64).map(|_| pane.write(vec![b'a'; 1 << 20])).max().expect("64 pieces");
    assert!(slowest < Duration::from_secs(1), "handing a piece to the writer of the pane waited for the program: {slowest:?}");
    std::thread::sleep(Duration::from_millis(500));
    assert!(!pane.thread.is_finished(), "the writer should be held by 64 MB that the program does not read");
    // What a window does to a pane meanwhile: a new size, and the end of it. Neither waits for the writer.
    let began = Instant::now();
    handle.resize(100, 31).expect("a console that is written to can be given another size");
    assert!(began.elapsed() < slack_for(Duration::from_secs(1)), "a new size waited for the writer: {:?}", began.elapsed());
    let began = Instant::now();
    handle.close();
    assert!(began.elapsed() < slack_for(Duration::from_secs(1)), "the end of the pane waited for the writer: {:?}", began.elapsed());
    assert!(pane.ends_within(Duration::from_secs(10)), "the writer was not let go of by the end of the pane");
    handle.kill();
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some(), "the program is still there after its pane");
}

#[test]
fn a_control_c_written_behind_a_paste_that_the_program_never_read_still_ends_the_program() {
    let (mut process, handle) = stand_in(READS_NOTHING);
    let pane = PaneWriter::start(&handle);
    // The console takes the megabyte in about a second, and the key is taken in its turn after it.
    pane.write(vec![b'a'; 1 << 20]);
    pane.write(vec![3]);
    let status = ended_within(&mut process, Duration::from_secs(30)).expect("the key that was written behind the paste did not reach the program");
    assert_eq!(status.code(), Some(CONTROL_C_EXIT), "the program ended, but not by Ctrl-C");
    handle.kill();
    assert!(pane.ends_within(Duration::from_secs(10)));
}

// A text of many lines that reaches the pane in pieces, cut inside a letter as well as between lines.
#[path = "typing_fragments_tests.rs"]
mod fragments;
