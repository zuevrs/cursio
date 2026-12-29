//! The pseudo-console on a real Windows: a console is made, a program is started on it, and what the program prints, what it is typed, how big it
//! thinks its screen is, and how it ends are looked at. The program is `cmd.exe`, which every Windows has; what it says is in the words of the
//! person's language (a Russian Windows says its own for `mode con`), so the tests look for digits and for what they sent themselves.
//! Every wait has a limit and the limit is a failure with the text that came: a console that never gives its end fails a test and does not hold it.

use super::win::{assign_to_job, make_job, probe, spawn, Process, WinPtyHandle, KILLED};
use crate::testkit::slack_for;
use std::ffi::{c_void, OsString};
use std::io::{Read, Write};
use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::process::Stdio;
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Generous on purpose: a console host that starts under a laptop's anti-virus is slow, and a test that gives up early says nothing.
pub(super) fn patience() -> Duration {
    slack_for(Duration::from_secs(30))
}

/// Held by a test while it makes a console whose screen it then reads to the end, and by `leak_tests` while it starts the copy of this program that does its work. A program that
/// Rust starts takes with it every handle that can be inherited at the moment it is made, and for as long as the system makes a console the ends of that console's pipes are such
/// handles: the copy that took them holds them for as long as it lives, a minute and more, and the screen of that console, which ends when the last holder lets go, ends only then
/// (PowerShell on a console did not end its screen within the patience in the runs of this module that had the leak test in them, and did in the runs that had not).
pub(super) static MAKING_A_CONSOLE: Mutex<()> = Mutex::new(());

pub(super) fn cmd_exe() -> String {
    let root = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir")).unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&root).join("System32").join("cmd.exe").to_string_lossy().into_owned()
}

pub(super) fn environment() -> Vec<(OsString, OsString)> {
    std::env::vars_os().collect()
}

/// `environment`, with `PROMPT` set to `$G` in the test's own copy of it, for a test that types at the prompt of `cmd /k` and reads what comes back (b1924). The prompt of whoever runs
/// the test (`$P$G`, or a laptop's own: the name of the machine, the folder) is as wide as the folder is long, and where the keys that the test types begin near the edge of the
/// screen (80 columns) the console wraps the line in the middle of them, so what the program was typed is not on the screen as it was typed, or the answer is not read: the test
/// failed from one folder and not from another. The prompt of one letter is the same wherever the test runs, and the person's own variable is left as it is.
pub(super) fn environment_with_a_plain_prompt() -> Vec<(OsString, OsString)> {
    let mut environment: Vec<(OsString, OsString)> = environment().into_iter().filter(|(name, _)| !name.to_string_lossy().eq_ignore_ascii_case("PROMPT")).collect();
    environment.push(("PROMPT".into(), "$G".into()));
    environment
}

pub(super) fn start_with(environment: &[(OsString, OsString)], arguments: &[&str], cwd: Option<&Path>, cols: u16, rows: u16) -> (Process, WinPtyHandle) {
    let arguments: Vec<String> = arguments.iter().map(|word| word.to_string()).collect();
    // The console is made while no copy of this program is being started (`MAKING_A_CONSOLE`): a copy would hold the end of its pipes, and the screen would not end.
    let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
    spawn(&cmd_exe(), &arguments, cwd, environment, cols, rows).expect("a console and a program on it")
}

pub(super) fn start(arguments: &[&str]) -> (Process, WinPtyHandle) {
    start_with(&environment(), arguments, None, 80, 24)
}

/// What a screen printed, without the sequences that draw it: the text, as a person would see it.
pub(super) fn plain(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut seen = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter != '\u{1b}' {
            seen.push(letter);
            continue;
        }
        match letters.next() {
            Some('[') => {
                for next in letters.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&next) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(next) = letters.next() {
                    if next == '\u{7}' {
                        break;
                    }
                    if next == '\u{1b}' {
                        letters.next();
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    seen
}

/// Everything that the screen gives until it ends, read on a thread of its own, so that a screen that never ends fails the test and does not hold it.
pub(super) fn read_to_the_end(handle: &WinPtyHandle) -> Option<Vec<u8>> {
    let mut reader = handle.try_clone().unwrap();
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => all.extend_from_slice(&buffer[..count]),
            }
        }
        let _ = send.send(all);
    });
    receive.recv_timeout(patience()).ok()
}

/// Reads until what has come (as text) satisfies `done`: the text if it does, and the text that came instead if the screen ended or the patience ran out.
pub(super) fn read_until(handle: &WinPtyHandle, mut done: impl FnMut(&str) -> bool) -> Result<String, String> {
    let deadline = Instant::now() + patience();
    let mut all = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let text = plain(&all);
        if done(&text) {
            return Ok(text);
        }
        if Instant::now() >= deadline {
            return Err(text);
        }
        match handle.read_timeout(&mut buffer, 100) {
            Some(0) => return Err(text),
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None => {}
        }
    }
}

/// Takes what is on the screen now and drops it: what a shell drew before the test said anything.
pub(super) fn forget_what_is_there(handle: &WinPtyHandle) {
    let mut buffer = [0u8; 4096];
    while let Some(count) = handle.read_timeout(&mut buffer, 300) {
        if count == 0 {
            break;
        }
    }
}

pub(super) fn numbers(text: &str) -> Vec<u32> {
    text.split(|letter: char| !letter.is_ascii_digit()).filter_map(|digits| digits.parse().ok()).collect()
}

/// The exit status of the program if it is over within `limit` (the time that a quiet machine needs; `slack_for` makes it longer on a busy one).
pub(super) fn ended_within(process: &mut Process, limit: Duration) -> Option<std::process::ExitStatus> {
    let limit = slack_for(limit);
    let started = Instant::now();
    loop {
        if let Some(status) = process.try_wait().expect("the program can be asked") {
            return Some(status);
        }
        if started.elapsed() >= limit {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(super) fn send(handle: &WinPtyHandle, text: &str) {
    let mut handle = handle;
    handle.write_all(text.as_bytes()).expect("the keys go in");
}

#[test]
fn a_console_can_be_made_here() {
    assert_eq!(probe(), Ok(()));
}

#[test]
fn what_a_program_prints_is_read_to_the_end_of_the_screen() {
    let (mut process, handle) = start(&["/c", "echo", "conpty-works-123"]);
    let seen = read_to_the_end(&handle).expect("the screen of a program that has ended does end");
    let text = plain(&seen);
    assert!(text.contains("conpty-works-123"), "{text:?}");
    let status = process.wait().unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(process.try_wait().unwrap().and_then(|status| status.code()), Some(0));
}

#[test]
fn a_program_that_ends_is_told_with_its_exit_code() {
    let (mut process, handle) = start(&["/c", "exit", "7"]);
    let status = process.wait().unwrap();
    assert_eq!(status.code(), Some(7));
    assert!(read_to_the_end(&handle).is_some(), "the screen of the program that ended did not end");
    let (mut other, other_handle) = start(&["/c", "exit", "0"]);
    assert_eq!(other.wait().unwrap().code(), Some(0));
    assert!(read_to_the_end(&other_handle).is_some());
}

#[test]
fn a_program_that_still_runs_has_no_exit_code_yet() {
    let (mut process, handle) = start(&["/q", "/k"]);
    assert!(process.try_wait().unwrap().is_none());
    handle.kill();
    let status = ended_within(&mut process, Duration::from_secs(10)).expect("a program that was ended is gone");
    assert_eq!(status.code(), Some(KILLED as i32));
}

#[test]
fn the_screen_of_a_program_that_ends_ends_without_the_console_being_closed_by_anyone_else() {
    // Nothing closes the console here but the watcher that the console has for its program: the screen must still reach its end.
    let (mut process, handle) = start(&["/c", "echo", "bye-bye"]);
    assert!(ended_within(&mut process, Duration::from_secs(20)).is_some());
    let started = Instant::now();
    let seen = read_to_the_end(&handle).expect("the screen did not end after the program did");
    assert!(plain(&seen).contains("bye-bye"));
    assert!(started.elapsed() < slack_for(Duration::from_secs(30)));
}

#[test]
fn keys_that_are_typed_reach_the_program_and_what_it_answers_comes_back() {
    let (mut process, handle) = start_with(&environment_with_a_plain_prompt(), &["/q", "/k"], None, 80, 24);
    handle.wait_for_output(Duration::from_secs(20));
    forget_what_is_there(&handle);
    send(&handle, "set /a 6*7\r\n");
    // The program types "6*7"; only the answer has 42 in it.
    let text = read_until(&handle, |text| numbers(text).contains(&42)).unwrap_or_else(|text| panic!("no answer came: {text:?}"));
    assert!(text.contains("6*7"), "{text:?}");
    handle.kill();
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some());
}

#[test]
fn a_resize_reaches_the_program_on_the_console() {
    let (mut process, handle) = start_with(&environment_with_a_plain_prompt(), &["/q", "/k"], None, 90, 30);
    handle.wait_for_output(Duration::from_secs(20));
    forget_what_is_there(&handle);
    // Sizes that nothing else prints: the number of lines, the number of columns.
    handle.resize(133, 47).unwrap();
    send(&handle, "mode con\r\n");
    let text = read_until(&handle, |text| {
        let found = numbers(text);
        found.contains(&47) && found.contains(&133)
    })
    .unwrap_or_else(|text| panic!("the program was not told the new size: {text:?}"));
    assert!(!numbers(&text).contains(&90) || numbers(&text).contains(&133), "{text:?}");
    handle.kill();
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some());
}

#[test]
fn a_console_that_is_resized_to_nothing_or_too_much_is_kept_in_range() {
    let (mut process, handle) = start(&["/q", "/k"]);
    handle.resize(0, 0).unwrap();
    handle.resize(u16::MAX, u16::MAX).unwrap();
    handle.resize(80, 24).unwrap();
    handle.kill();
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some());
}

#[test]
fn closing_a_console_while_the_program_still_prints_returns_within_two_seconds() {
    // A program that prints as fast as it can, and nobody reads: before Windows 11 24H2 the closing of such a console does not come back.
    let (mut process, handle) = start(&["/c", "for /l %i in (1,1,100000000) do @echo spam-spam-spam-spam-spam-spam-spam-spam-spam-%i"]);
    std::thread::sleep(Duration::from_millis(1500));
    let began = Instant::now();
    handle.close();
    assert!(began.elapsed() < slack_for(Duration::from_secs(2)), "closing took {:?}", began.elapsed());
    handle.kill();
    let began = Instant::now();
    drop(handle);
    assert!(began.elapsed() < slack_for(Duration::from_secs(2)), "letting go took {:?}", began.elapsed());
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some(), "the program that printed is still there");
}

#[test]
fn closing_the_console_of_a_shell_at_its_prompt_ends_the_shell_or_leaves_it_to_the_kill_that_follows() {
    let (mut process, handle) = start(&["/q", "/k"]);
    handle.wait_for_output(Duration::from_secs(20));
    let began = Instant::now();
    handle.close();
    assert!(began.elapsed() < slack_for(Duration::from_secs(2)), "closing took {:?}", began.elapsed());
    // What the server does: gives the program a moment to go, and then ends it.
    if ended_within(&mut process, Duration::from_secs(2)).is_none() {
        handle.kill();
    }
    let status = ended_within(&mut process, Duration::from_secs(10)).expect("a shell that was hung up and ended is gone");
    assert!(status.code().is_some());
}

#[test]
fn letting_go_of_the_last_handle_ends_the_program() {
    let (mut process, handle) = start(&["/q", "/k"]);
    let second = handle.try_clone().unwrap();
    drop(handle);
    assert!(ended_within(&mut process, Duration::from_millis(500)).is_none(), "a program ended while a handle to its pane was still held");
    drop(second);
    assert!(ended_within(&mut process, Duration::from_secs(10)).is_some(), "the program outlived its pane");
}

#[test]
fn the_program_starts_in_the_folder_it_was_given_even_with_spaces_and_letters_that_are_not_ascii() {
    let scratch = crate::testkit::scratch::Scratch::new("conpty folder");
    let folder = scratch.create().join("папка с пробелом");
    std::fs::create_dir_all(&folder).unwrap();
    let (mut process, handle) = start_with(&environment(), &["/c", "cd"], Some(&folder), 200, 24);
    let seen = read_to_the_end(&handle).expect("the screen ends");
    let text = plain(&seen);
    assert!(text.contains("папка с пробелом"), "{text:?}");
    assert_eq!(process.wait().unwrap().code(), Some(0));
}

#[test]
fn the_program_has_exactly_the_environment_it_was_given() {
    let mut given: Vec<(OsString, OsString)> = ["SystemRoot", "ComSpec", "PATH", "PATHEXT"]
        .iter()
        .filter_map(|name| std::env::var_os(name).map(|value| (OsString::from(name), value)))
        .collect();
    given.push((OsString::from("CURSIO_PROBE"), OsString::from("found it, with a space")));
    given.push((OsString::from("EMPTY_ONE"), OsString::new()));
    let (mut process, handle) = start_with(&given, &["/c", "echo [%USERNAME%][%CURSIO_PROBE%][%TEMP%]"], None, 200, 24);
    let seen = read_to_the_end(&handle).expect("the screen ends");
    let text = plain(&seen);
    // A variable that was not given is not expanded (cmd leaves its name), and the one that was given is.
    assert!(text.contains("[%USERNAME%][found it, with a space][%TEMP%]"), "{text:?}");
    assert_eq!(process.wait().unwrap().code(), Some(0));
}

#[test]
fn a_program_is_given_letters_that_are_not_ascii_in_its_arguments() {
    let (mut process, handle) = start_with(&environment(), &["/c", "echo", "привет мир"], None, 200, 24);
    let seen = read_to_the_end(&handle).expect("the screen ends");
    let text = plain(&seen);
    assert!(text.contains("привет мир"), "{text:?}");
    assert_eq!(process.wait().unwrap().code(), Some(0));
}

#[test]
fn a_program_that_is_not_there_fails_to_start_with_the_kind_of_error_that_says_so() {
    let error = match spawn("C:\\no\\such\\place\\program.exe", &[], None, &environment(), 80, 24) {
        Ok(_) => panic!("a program that is not there was started"),
        Err(error) => error,
    };
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{error}");
    let words = crate::io_words::why(&error);
    assert!(!words.is_empty() && !words.contains("os error"), "{words}");
}

#[test]
fn a_handle_with_no_console_behind_it_reads_nothing_takes_every_key_and_says_so_when_resized() {
    let none = WinPtyHandle::none();
    let mut buffer = [0u8; 8];
    let mut reading = &none;
    assert_eq!(reading.read(&mut buffer).unwrap(), 0);
    assert_eq!(none.read_timeout(&mut buffer, 10), Some(0));
    send(&none, "ls\r");
    assert_eq!(none.resize(80, 24).unwrap_err().kind(), std::io::ErrorKind::NotConnected);
    none.close();
    none.kill();
    none.wait_for_output(Duration::from_secs(30));
}

/// A program of the system's own, by its whole path: what a test starts must not depend on what the machine has in its `PATH`.
pub(super) fn system_program(name: &str) -> String {
    let root = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir")).unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&root).join("System32").join(name).to_string_lossy().into_owned()
}

/// `PROCESSENTRY32W`: what a snapshot of the programs says of each one.
#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    id: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    exe: [u16; 260],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
    fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
    fn OpenProcess(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
}

/// The programs that a program has started (their numbers and names), out of a snapshot of every program there is: what a tree of programs is
/// looked at by, without asking the job that is being tested.
pub(super) fn children_of(parent: u32) -> Vec<(u32, String)> {
    const SNAPSHOT_OF_PROGRAMS: u32 = 2;
    // SAFETY: no arguments but the flag.
    let snapshot = unsafe { CreateToolhelp32Snapshot(SNAPSHOT_OF_PROGRAMS, 0) };
    if snapshot.is_null() || snapshot as isize == -1 {
        return Vec::new();
    }
    // SAFETY: the handle was just made and nothing else owns it.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    // SAFETY: all-zero is a valid `ProcessEntry`, and `size` is set as the call needs.
    let mut entry: ProcessEntry = unsafe { std::mem::zeroed() };
    entry.size = std::mem::size_of::<ProcessEntry>() as u32;
    let mut found = Vec::new();
    // SAFETY: the snapshot is open and `entry` is the size that it says.
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } != 0;
    while more {
        if entry.parent == parent {
            let length = entry.exe.iter().position(|&unit| unit == 0).unwrap_or(entry.exe.len());
            found.push((entry.id, String::from_utf16_lossy(&entry.exe[..length])));
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } != 0;
    }
    found
}

/// The number of the program that `parent` started and that has this name, once it has had time to start it.
pub(super) fn wait_for_a_child(parent: u32, name: &str) -> Option<u32> {
    let deadline = Instant::now() + slack_for(Duration::from_secs(20));
    loop {
        if let Some((id, _)) = children_of(parent).into_iter().find(|(_, have)| have.eq_ignore_ascii_case(name)) {
            return Some(id);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether a program is still running: it can be opened and has not ended (one that has ended can still be opened while someone holds it).
pub(super) fn is_running(id: u32) -> bool {
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;
    // SAFETY: a number and the rights that are asked for.
    let handle = unsafe { OpenProcess(SYNCHRONIZE | QUERY_LIMITED_INFORMATION, 0, id) };
    if handle.is_null() {
        return false;
    }
    // SAFETY: the handle was just opened and nothing else owns it.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    // SAFETY: open for the call.
    unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) == WAIT_TIMEOUT }
}

/// Whether the program is gone within `limit` (the time that a quiet machine needs; `slack_for` makes it longer on a busy one).
pub(super) fn gone_within(id: u32, limit: Duration) -> bool {
    let limit = slack_for(limit);
    let started = Instant::now();
    loop {
        if !is_running(id) {
            return true;
        }
        if started.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A program that does not end by itself for half a minute and prints nothing, started by `cmd.exe` and so a program of its own: the tree.
const SLOW_PROGRAM: &str = "ping -n 30 127.0.0.1 >nul";

/// `cmd /c ping ...`: the program of the pane and, under it, the one that it started (its number).
fn start_a_tree() -> (Process, WinPtyHandle, u32) {
    let (process, handle) = start(&["/c", SLOW_PROGRAM]);
    let grandchild = wait_for_a_child(process.id(), "ping.exe").expect("the program started one of its own");
    assert!(is_running(grandchild), "what the program started is not running to begin with");
    (process, handle, grandchild)
}

#[test]
fn a_kill_ends_the_program_of_the_pane_and_the_one_that_it_started_within_three_seconds() {
    let (mut process, handle, grandchild) = start_a_tree();
    let began = Instant::now();
    handle.kill();
    let status = ended_within(&mut process, Duration::from_secs(3)).expect("the program of the pane is still there");
    assert_eq!(status.code(), Some(KILLED as i32));
    assert!(gone_within(grandchild, Duration::from_secs(3).saturating_sub(began.elapsed())), "what the program started is still there");
}

#[test]
fn closing_a_pane_the_way_the_server_does_ends_both_within_three_seconds() {
    let (mut process, handle, grandchild) = start_a_tree();
    // The three seconds of a quiet machine, made longer on a busy one like every wait of this file. What is left of them after the first wait is taken from this, and not from the
    // three seconds as they are: that wait is made longer by `slack_for` too, so a bound that was not left no time at all for what the program started once it had used its whole wait.
    let bound = slack_for(Duration::from_secs(3));
    let began = Instant::now();
    // What the server does for a pane that is closed: hangs it up, gives the programs a moment to go, and ends what is left.
    handle.close();
    if ended_within(&mut process, Duration::from_secs(1)).is_none() {
        handle.kill();
    }
    assert!(ended_within(&mut process, bound.saturating_sub(began.elapsed())).is_some(), "the program of the pane is still there");
    assert!(gone_within(grandchild, bound.saturating_sub(began.elapsed())), "what the program started is still there");
    assert!(began.elapsed() < bound, "it took {:?}", began.elapsed());
}

#[test]
fn letting_go_of_a_pane_ends_the_program_and_the_one_that_it_started() {
    let (mut process, handle, grandchild) = start_a_tree();
    let began = Instant::now();
    drop(handle);
    assert!(ended_within(&mut process, Duration::from_secs(3)).is_some(), "the program of the pane outlived it");
    assert!(gone_within(grandchild, Duration::from_secs(3).saturating_sub(began.elapsed())), "what the program started outlived the pane");
}

#[test]
fn a_program_in_a_job_is_ended_when_the_last_handle_of_the_job_is_closed() {
    // No console is involved: the job alone, with the limit that it is made with, must end the program.
    let mut child = std::process::Command::new(system_program("ping.exe"))
        .args(["-n", "30", "127.0.0.1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("a program of the system's");
    let job = make_job().expect("a job can be made");
    let own = child.as_handle().try_clone_to_owned().expect("a second handle to the program");
    assign_to_job(&job, &own).expect("the program goes in the job");
    assert!(child.try_wait().unwrap().is_none(), "the program ended on its own");
    let began = Instant::now();
    drop(job);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(began.elapsed() < slack_for(Duration::from_secs(3)), "the program is still there after its job was closed");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_ne!(status.code(), None, "the program has no exit code");
}

#[test]
fn byte_three_on_the_input_is_a_control_c_that_ends_what_runs_in_the_console_and_is_not_a_kill() {
    let (mut process, handle, grandchild) = start_a_tree();
    // A key that comes before the program has joined the console is lost, as a person's would be: it is typed again until the program is gone.
    let began = Instant::now();
    let status = loop {
        send(&handle, "\u{3}");
        if let Some(status) = ended_within(&mut process, Duration::from_millis(400)) {
            break status;
        }
        assert!(began.elapsed() < slack_for(Duration::from_secs(15)), "byte 3 did not end the program of the pane");
    };
    assert_ne!(status.code(), Some(KILLED as i32), "the program was killed and not interrupted");
    assert!(gone_within(grandchild, Duration::from_secs(10)), "byte 3 did not end what the program started");
    drop(handle);
}