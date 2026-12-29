//! A pane against programs that misbehave in the ways that a terminal meets on a Windows: one that prints a great deal and ends while the reader is held up, a flood of two
//! hundred megabytes, a window that is pulled about while a program prints, a line of megabytes, and text in the code pages of a Russian Windows (866, 1251, 65001). The
//! program on the other side is this test program started again (`CURSIO_STAND_IN_MISBEHAVES`), as `matrix_tests` and `keys_tests` do it, on a console of its own; what reads
//! the console is what the server reads it with (`WinPtyHandle`, the queue behind it) and the grid that a pane makes of it (`Screen`, which is `osc::advance` and the
//! `os_pty` repairs), so that what is asserted is what a pane would show and hold. Nothing here starts a real agent: the only programs are this one and the shell of Windows.

use super::screen::Screen;
use super::win::{spawn, Process, WinPtyHandle};
use super::win_tests::{ended_within, environment, plain, read_to_the_end, MAKING_A_CONSOLE};
use alacritty_terminal::grid::Dimensions;
use std::ffi::c_void;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

const STAND_IN: &str = "CURSIO_STAND_IN_MISBEHAVES";
const STAND_IN_TEST: &str = "the_program_that_misbehaves_is_this_test_program_started_again_and_does_nothing_otherwise";

/// What the stand-in says when it has said all it was asked to.
const THE_END: &str = "THE-END";

/// How long a size stands still before a pane that has `smooth_resize` on tells its program (`resize_settle::QUIET`, which is in the shape of the window only and so is not named here).
const SIZE_STOOD_STILL: Duration = Duration::from_millis(120);

/// The text that the code pages are tried with: Cyrillic, the letters that 866 and 1251 have in other places (`Ё`, `ё`), a dot and a name of a file.
const RUSSIAN: &str = "Привет, мир. Ёжик в тумане: Файл.txt";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn SetConsoleOutputCP(code_page: u32) -> i32;
    fn WriteFile(handle: *mut c_void, buffer: *const u8, count: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
    fn WideCharToMultiByte(code_page: u32, flags: u32, wide: *const u16, wide_len: i32, narrow: *mut u8, narrow_len: i32, default_char: *const u8, used_default: *mut i32) -> i32;
}

/// What this program holds of memory now (its working set, in bytes), as the system says it (`procinfo::program_usage`, which a pane's row uses too).
fn memory() -> usize {
    crate::procinfo::program_usage(std::process::id()).map_or(0, |(held, _)| held as usize)
}

/// Says that a test runs again in a program of its own (`CURSIO_HUNT_ALONE`): the tests of a crate run side by side in one program, and what the others hold (a lint that reads every
/// file, a window) is in the working set that `memory` reads, which is not what a pane holds. Where the test is begun by the crate's run this runs it again as the one test of a new
/// program, says whether that passed (it fails the test if it did not, with what it said), and gives false: the caller returns. In that program it gives true and the test goes on.
fn alone(test: &str) -> bool {
    const ALONE: &str = "CURSIO_HUNT_ALONE";
    if std::env::var_os(ALONE).is_some() {
        return true;
    }
    let program = std::env::current_exe().expect("this program has a path");
    let module = module_path!().split_once("::").map_or("", |(_, path)| path);
    // The copy is started while no console is being made (`MAKING_A_CONSOLE`): it would take the ends of that console's pipes with it and hold them for the minute that it runs, and
    // the screen of that console would not end. The lock is let go of as soon as it has started.
    let copy = {
        let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
        std::process::Command::new(program)
            .env(ALONE, "1")
            .args(["--exact", &format!("{module}::{test}"), "--nocapture", "--test-threads", "1"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("this program is started again")
    };
    let output = copy.wait_with_output().expect("the copy of this program ends");
    let said = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    println!("{said}");
    assert!(output.status.success() && said.contains("test result: ok. 1 passed"), "the test, run in a program of its own, did not pass:\n{said}");
    false
}

/// Writes bytes on the program's own screen as they are (`WriteFile`: what the console makes of them depends on its output code page), a piece at a time.
fn put(bytes: &[u8]) {
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
    // SAFETY: the standard output of this program, which is the console that it was made for.
    let out = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    let mut rest = bytes;
    while !rest.is_empty() {
        let piece = rest.len().min(32 << 10);
        let mut written = 0u32;
        // SAFETY: a buffer that is `piece` bytes long, and an out-pointer.
        let done = unsafe { WriteFile(out, rest.as_ptr(), piece as u32, &mut written, std::ptr::null_mut()) };
        if done == 0 || written == 0 {
            return;
        }
        rest = &rest[written as usize..];
    }
}

/// `text` as the bytes that `code_page` has for it.
fn encoded(text: &str, code_page: u32) -> Vec<u8> {
    if code_page == 65001 {
        return text.as_bytes().to_vec();
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the first call only asks how long the answer is; the second is given a buffer of that length.
    unsafe {
        let length = WideCharToMultiByte(code_page, 0, wide.as_ptr(), wide.len() as i32, std::ptr::null_mut(), 0, std::ptr::null(), std::ptr::null_mut());
        let mut narrow = vec![0u8; length.max(0) as usize];
        WideCharToMultiByte(code_page, 0, wide.as_ptr(), wide.len() as i32, narrow.as_mut_ptr(), length, std::ptr::null(), std::ptr::null_mut());
        narrow
    }
}

/// The program on the other side. Started as itself (`stand_in`) it does what `CURSIO_STAND_IN_MISBEHAVES` says and ends, and does nothing otherwise:
///
/// - `burst:MB:LINE:CODE` prints MB mebibytes of numbered lines (`L000000001 xxxx`, LINE bytes each, with their line end), then `THE-END`, and ends with CODE at once;
/// - `long:MB` prints MB mebibytes of one letter with no line end, then a line end, `THE-END`, and ends;
/// - `codepage:N` sets the output code page of its console to N, prints `RUSSIAN` as the bytes that N has for it, then `THE-END`;
/// - `numbers:COUNT:MS` clears its screen, says `HEADER`, prints `LINE 001` and on for COUNT lines, MS milliseconds apart, and says `DONE`.
#[test]
fn the_program_that_misbehaves_is_this_test_program_started_again_and_does_nothing_otherwise() {
    let Ok(which) = std::env::var(STAND_IN) else { return };
    let words: Vec<&str> = which.split(':').collect();
    match words[0] {
        "burst" => {
            let (megabytes, line, code): (usize, usize, i32) = (words[1].parse().expect("MB"), words[2].parse().expect("LINE"), words[3].parse().expect("CODE"));
            let total = megabytes << 20;
            let (mut sent, mut number) = (0usize, 0u64);
            let mut chunk = Vec::with_capacity((1 << 20) + line);
            while sent < total {
                chunk.clear();
                while chunk.len() < (1 << 20) && sent + chunk.len() < total {
                    number += 1;
                    let head = format!("L{number:09} ");
                    chunk.extend_from_slice(head.as_bytes());
                    chunk.resize(chunk.len() + line.saturating_sub(head.len() + 2), b'x');
                    chunk.extend_from_slice(b"\r\n");
                }
                sent += chunk.len();
                put(&chunk);
            }
            put(format!("{THE_END}\r\n").as_bytes());
            std::process::exit(code);
        }
        "long" => {
            let megabytes: usize = words[1].parse().expect("MB");
            let piece = vec![b'x'; 1 << 20];
            for _ in 0..megabytes {
                put(&piece);
            }
            put(format!("\r\n{THE_END}\r\n").as_bytes());
            std::process::exit(0);
        }
        "numbers" => {
            let (count, pace): (u32, u64) = (words[1].parse().expect("COUNT"), words[2].parse().expect("PACE"));
            // The screen is cleared and has a first row of its own, as the screen of a shell has: the first row of what a console paints again is a row to look for.
            put(b"\x1b[2J\x1b[HHEADER\r\n");
            for number in 1..=count {
                put(format!("LINE {number:03}\r\n").as_bytes());
                std::thread::sleep(Duration::from_millis(pace));
            }
            put(b"DONE\r\n");
            std::process::exit(0);
        }
        "codepage" => {
            let code_page: u32 = words[1].parse().expect("a code page");
            // SAFETY: the call changes the output code page of this program's own console.
            unsafe { SetConsoleOutputCP(code_page) };
            put(b"BEGIN\r\n");
            put(&encoded(RUSSIAN, code_page));
            put(format!("\r\n{THE_END}\r\n").as_bytes());
            std::process::exit(0);
        }
        other => panic!("the stand-in does not know {other:?}"),
    }
}

fn stand_in(which: &str, columns: u16, rows: u16) -> (Process, WinPtyHandle) {
    let program = std::env::current_exe().expect("this program has a path").to_string_lossy().into_owned();
    let module = module_path!().split_once("::").map_or("", |(_, path)| path);
    let mut environment = environment();
    environment.push((STAND_IN.into(), which.into()));
    let arguments: Vec<String> = ["--exact", &format!("{module}::{STAND_IN_TEST}"), "--nocapture", "--test-threads", "1"].iter().map(|word| word.to_string()).collect();
    // The console is made while no copy of this program is being started (`MAKING_A_CONSOLE`): a copy would hold the end of its pipes, and the screen would not end.
    let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
    spawn(&program, &arguments, None, &environment, columns, rows).expect("a console and the program that misbehaves on it")
}

/// The numbers of the lines `L000000042 xxx` that are in `text` (the text of a screen as it was said, with the sequences that draw it left out), in the order that they stand.
fn line_numbers(text: &str) -> Vec<u64> {
    let bytes = text.as_bytes();
    let (mut found, mut at) = (Vec::new(), 0);
    while at + 10 <= bytes.len() {
        if bytes[at] == b'L' && bytes[at + 1..at + 10].iter().all(u8::is_ascii_digit) {
            found.push(text[at + 1..at + 10].parse().unwrap_or(0));
            at += 10;
        } else {
            at += 1;
        }
    }
    found
}

/// A program that prints a great deal and ends at once, read by a reader that is slower than the program while it prints and is held up for `held` after it has ended (the server
/// is, now and then: a pane that is locked for a save of its history, a machine that is busy, a pane that is read at the slow pace of a tab that was closed). The console is
/// closed behind the program when its output has been quiet for a moment (`settle`), whoever reads. Gives what the screen said in all, and the exit code of the program.
fn burst_with_a_reader_held_up(megabytes: usize, held: Duration) -> (Vec<u8>, Option<i32>) {
    let (mut process, handle) = stand_in(&format!("burst:{megabytes}:100:7"), 120, 30);
    let (mut all, mut buffer) = (Vec::new(), vec![0u8; 64 << 10]);
    let deadline = Instant::now() + Duration::from_secs(300);
    let status = loop {
        assert!(Instant::now() < deadline, "the program did not end: {} bytes were read", all.len());
        if let Some(status) = process.try_wait().expect("the program can be asked") {
            break status;
        }
        match handle.read_timeout(&mut buffer, 20) {
            Some(0) => panic!("the screen ended before the program did"),
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None => {}
        }
        // Slower than the program, so that the queue behind the pipe is full when the program ends.
        std::thread::sleep(Duration::from_millis(8));
    };
    let ended = Instant::now();
    let read_before_the_hold = all.len();
    // The reader is held up here, as the program ended: nobody reads, and the console is closed behind the program when its queue has not moved for a moment.
    std::thread::sleep(held);
    // Everything that the console has left, until it says that the screen is over.
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        assert!(Instant::now() < end, "the screen did not end after the program did: {} bytes, the last words {:?}", all.len(), plain(&all[all.len().saturating_sub(300)..]));
        match handle.read_timeout(&mut buffer, 200) {
            Some(0) => break,
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None => {}
        }
    }
    println!("read {read_before_the_hold} bytes before the hold and {} after it, in {:?}", all.len() - read_before_the_hold, ended.elapsed());
    handle.kill();
    (all, status.code())
}

#[test]
fn the_last_line_of_a_program_that_printed_a_great_deal_and_ended_is_read_by_a_reader_that_was_held_up_after_it_ended() {
    let (all, code) = burst_with_a_reader_held_up(24, Duration::from_millis(1500));
    let text = plain(&all);
    let numbers = line_numbers(&text);
    println!("{} numbers were said, the last of them {:?}; THE-END is there: {}", numbers.len(), numbers.last(), text.contains(THE_END));
    assert_eq!(code, Some(7));
    let last_words: String = text.chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
    assert!(text.contains(THE_END), "the end of what the program said did not come: its last words are {last_words:?}");
}

#[test]
fn a_program_that_prints_a_few_lines_and_ends_at_once_is_read_to_its_last_line_with_its_code() {
    let (mut process, handle) = stand_in("burst:0:0:3", 80, 24);
    let all = read_to_the_end(&handle).expect("the screen of a program that ended is over");
    assert!(plain(&all).contains(THE_END), "{:?}", plain(&all));
    assert_eq!(ended_within(&mut process, Duration::from_secs(10)).and_then(|status| status.code()), Some(3));
}

/// Reads what a console says into a screen as the server does, until it ends or `limit` passes, and tells how much was read and the most that the memory of this program was seen
/// to grow (looked at every sixteen megabytes that came, and at the end).
fn read_into(handle: &WinPtyHandle, screen: &mut Screen, limit: Duration) -> (u64, usize, bool) {
    let working_before = memory();
    let (mut bytes, mut buffer) = (0u64, vec![0u8; 128 << 10]);
    let end = Instant::now() + limit;
    let mut peak = 0usize;
    let mut over = false;
    while Instant::now() < end {
        match handle.read_timeout(&mut buffer, 200) {
            Some(0) => {
                over = true;
                break;
            }
            Some(count) => {
                bytes += count as u64;
                screen.feed(&buffer[..count]);
                if bytes % (1 << 24) < count as u64 {
                    peak = peak.max(memory().saturating_sub(working_before));
                }
            }
            None => {}
        }
    }
    (bytes, peak.max(memory().saturating_sub(working_before)), over)
}

#[test]
fn a_flood_of_two_hundred_megabytes_is_read_through_with_the_memory_of_a_pane_kept_to_its_history() {
    if !alone("a_flood_of_two_hundred_megabytes_is_read_through_with_the_memory_of_a_pane_kept_to_its_history") {
        return;
    }
    let (mut process, handle) = stand_in("burst:200:100:0", 100, 30);
    let mut screen = Screen::new(100, 30, 5000);
    let began = Instant::now();
    let (bytes, grew, over) = read_into(&handle, &mut screen, Duration::from_secs(900));
    println!("the console said {} MiB in {:?}; the memory of this program grew by at most {} MiB; the history holds {} lines", bytes >> 20, began.elapsed(), grew >> 20, screen.term.grid().history_size());
    assert!(over, "the screen of the program did not end");
    assert!(ended_within(&mut process, Duration::from_secs(30)).is_some_and(|status| status.code() == Some(0)));
    assert!(screen.text().contains(THE_END), "the end of the flood is not on the screen:\n{}", screen.text());
    assert!(grew < 256 << 20, "the memory grew by {} MiB over a flood of 200 MiB", grew >> 20);
    assert!(screen.term.grid().history_size() <= 5000);
}

#[test]
fn a_line_of_fifty_megabytes_is_read_with_the_memory_of_a_pane_kept_to_its_history_and_the_line_after_it_is_there() {
    if !alone("a_line_of_fifty_megabytes_is_read_with_the_memory_of_a_pane_kept_to_its_history_and_the_line_after_it_is_there") {
        return;
    }
    let (mut process, handle) = stand_in("long:50", 100, 30);
    let mut screen = Screen::new(100, 30, 5000);
    let (bytes, grew, over) = read_into(&handle, &mut screen, Duration::from_secs(600));
    println!("the console said {} MiB; the memory of this program grew by at most {} MiB", bytes >> 20, grew >> 20);
    assert!(over, "the screen of the program did not end");
    assert!(ended_within(&mut process, Duration::from_secs(30)).is_some());
    assert!(screen.text().contains(THE_END), "the line after the long one is not on the screen");
    assert!(grew < 256 << 20, "the memory grew by {} MiB over a line of 50 MiB", grew >> 20);
}

#[test]
fn text_in_the_code_pages_of_a_russian_windows_comes_to_the_grid_as_letters() {
    for code_page in [866, 1251, 65001] {
        let (mut process, handle) = stand_in(&format!("codepage:{code_page}"), 100, 30);
        let all = read_to_the_end(&handle).expect("the screen of a program that ended is over");
        let mut screen = Screen::new(100, 30, 100);
        screen.feed(&all);
        assert!(screen.text().contains(RUSSIAN), "code page {code_page}: the grid has {:?} of {:?}", screen.text(), RUSSIAN);
        assert!(ended_within(&mut process, Duration::from_secs(10)).is_some());
    }
}

/// The sizes of a drag of an edge of a window from `from` to `to` in `steps` frames (a size that comes twice running is one: the program is told a size that it does not have).
fn drag(from: (u16, u16), to: (u16, u16), steps: i32) -> Vec<(u16, u16)> {
    let at = |from: u16, to: u16, step: i32| (i32::from(from) + (i32::from(to) - i32::from(from)) * step / steps) as u16;
    let mut sizes: Vec<(u16, u16)> = (1..=steps).map(|step| (at(from.0, to.0, step), at(from.1, to.1, step))).collect();
    sizes.dedup();
    sizes
}

/// What a pane showed after it was pulled about while a program printed numbered lines.
struct Pulled {
    missing: Vec<u32>,
    twice: Vec<u32>,
    in_order: bool,
    /// The size of the grid at the end, and the last size that it was given.
    grid: (usize, usize),
    last: (u16, u16),
    /// What happened, in order, with the time since the first line: each size the grid and the console were given, and what the console said.
    story: Vec<String>,
}

/// A program that prints `count` numbered lines (`LINE 001`), `pace` milliseconds apart, on a console of 80 by 24, while the pane is given `sizes`, one each `gap`
/// milliseconds beginning a little after the first line (a drag of the edge of a window). The grid is given each size first and the console after, as the server does.
/// With `once` the console is given only the last size, a little after the last of them (what a pane does with the setting `smooth_resize` on, which is off unless the file
/// says on); the grid follows every size either way. With `header` the program clears its screen and says `HEADER` in the first row, as a shell with a banner has one; without it
/// the first row of the screen is empty (the program is the test program of `matrix_tests`, whose first line is the empty one of the test harness).
fn printed_while_pulled(count: u32, pace: u64, sizes: &[(u16, u16)], gap: u64, once: bool, header: bool) -> Pulled {
    let (mut process, handle) = if header {
        stand_in(&format!("numbers:{count}:{pace}"), 80, 24)
    } else {
        super::matrix_tests::stand_in(&format!("lines:{count}:{pace}"), 80, 24)
    };
    let mut screen = Screen::new(80, 24, 5000);
    let (mut buffer, mut all, mut story) = ([0u8; 4096], Vec::new(), Vec::new());
    let deadline = Instant::now() + Duration::from_secs(120);
    let (mut began, mut next, mut told, mut stood) = (None, 0usize, false, Instant::now());
    loop {
        assert!(Instant::now() < deadline, "the lines did not end: {:?}", screen.text());
        while let Some(at) = began
            && next < sizes.len()
            && Instant::now().duration_since(at) >= Duration::from_millis(150 + gap * next as u64)
        {
            let (columns, rows) = sizes[next];
            story.push(format!("{:>5} ms: the grid {columns}x{rows}", at.elapsed().as_millis()));
            screen.resize(columns as usize, rows as usize);
            if !once {
                story.push(format!("{:>5} ms: the console {columns}x{rows}", at.elapsed().as_millis()));
                handle.resize(columns, rows).expect("the console is given its size");
            }
            next += 1;
            stood = Instant::now();
        }
        if let Some(at) = began
            && once
            && !told
            && next == sizes.len()
            && stood.elapsed() >= SIZE_STOOD_STILL
            && let Some(&(columns, rows)) = sizes.last()
        {
            story.push(format!("{:>5} ms: the console {columns}x{rows}", at.elapsed().as_millis()));
            handle.resize(columns, rows).expect("the console is given its size");
            told = true;
        }
        match handle.read_timeout(&mut buffer, 10) {
            Some(0) => break,
            Some(got) => {
                all.extend_from_slice(&buffer[..got]);
                if let Some(at) = began {
                    story.push(format!("{:>5} ms: said {:?}", at.elapsed().as_millis(), String::from_utf8_lossy(&buffer[..got])));
                }
                screen.feed(&buffer[..got]);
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
    while let Some(got) = handle.read_timeout(&mut quiet, 400) {
        if got == 0 {
            break;
        }
        story.push(format!("    late: said {:?}", String::from_utf8_lossy(&quiet[..got])));
        screen.feed(&quiet[..got]);
    }
    handle.kill();
    let _ = ended_within(&mut process, Duration::from_secs(10));
    let found: Vec<u32> = screen.text().lines().filter_map(|row| row.trim().strip_prefix("LINE ").and_then(|number| number.trim().parse().ok())).collect();
    story.push(format!("the numbers on the screen and in the history, from the oldest: {found:?}"));
    Pulled {
        missing: (1..=count).filter(|number| !found.contains(number)).collect(),
        twice: (1..=count).filter(|number| found.iter().filter(|have| *have == number).count() > 1).collect(),
        in_order: found.windows(2).all(|pair| pair[0] < pair[1]),
        grid: (screen.term.columns(), screen.term.screen_lines()),
        // Where no size was given the pane has the one it began with.
        last: sizes.get(next.wrapping_sub(1)).copied().unwrap_or((80, 24)),
        story,
    }
}

/// A drag that is tried: what it is, the sizes, the milliseconds between two of them, how the lines come (how many, how far apart in milliseconds), whether the console is
/// given every size or only the last, and whether the first row of the screen is a row of the program's own.
struct Drag {
    what: &'static str,
    sizes: Vec<(u16, u16)>,
    gap: u64,
    count: u32,
    pace: u64,
    once: bool,
    header: bool,
}

fn drags() -> Vec<Drag> {
    let taller: Vec<(u16, u16)> = [drag((80, 24), (80, 40), 16), drag((80, 40), (80, 16), 24)].concat();
    let corner: Vec<(u16, u16)> = [drag((80, 24), (110, 36), 30), drag((110, 36), (70, 20), 40)].concat();
    let jumps: Vec<(u16, u16)> = [(100, 30), (60, 20), (120, 40), (80, 24), (90, 26), (70, 22)].iter().copied().cycle().take(100).collect();
    let with = |what, sizes: &Vec<(u16, u16)>, gap, count, pace, once, header| Drag { what, sizes: sizes.clone(), gap, count, pace, once, header };
    vec![
        with("a drag taller and back, lines 20 ms apart", &taller, 16, 150, 20, false, true),
        with("a drag taller and back, lines 20 ms apart, an empty first row", &taller, 16, 150, 20, false, false),
        with("a drag taller and back, lines 20 ms apart, the console told the last size only", &taller, 16, 150, 20, true, true),
        with("a drag by the corner, lines 20 ms apart", &corner, 16, 150, 20, false, true),
        with("a drag by the corner, lines 20 ms apart, the console told the last size only", &corner, 16, 150, 20, true, true),
        with("a hundred sizes far apart, lines 3 ms apart", &jumps, 10, 600, 3, false, true),
        with("a hundred sizes far apart, lines 3 ms apart, the console told the last size only", &jumps, 10, 600, 3, true, true),
    ]
}

/// Measures what a drag of a window does to a pane that prints numbered lines: no line is lost in any of the runs (a number that was missing would be told), a line that is on
/// the screen twice is told, and the grid ends at the last size it was given. Where the console is given every size of a drag (which is what a pane does unless the file says
/// `smooth_resize = true`) lines are shown twice in about half of the runs of a drag in height, and in every run of a hundred sizes far apart; where it is given only the last
/// size, in none of them, and that is asserted. With `CURSIO_HUNT_STORIES` set to a folder, what happened in each run that showed a line twice is written there (the sizes the grid and the
/// console were given, and what the console said, with the time of each).
#[test]
fn a_pane_pulled_to_many_sizes_while_numbers_are_printed_is_measured_for_the_lines_it_loses_and_shows_twice() {
    let mut told = Vec::new();
    for (index, Drag { what, sizes, gap, count, pace, once, header }) in drags().into_iter().enumerate() {
        for run in 1..=5 {
            let shown = printed_while_pulled(count, pace, &sizes, gap, once, header);
            let line = format!(
                "{what}, run {run}: {} sizes, missing {} {:?}, twice {} {:?}, in order {}, grid {:?}, last size {:?}",
                sizes.len(),
                shown.missing.len(),
                shown.missing.iter().take(8).collect::<Vec<_>>(),
                shown.twice.len(),
                shown.twice.iter().take(8).collect::<Vec<_>>(),
                shown.in_order,
                shown.grid,
                shown.last
            );
            println!("{line}");
            if !shown.twice.is_empty()
                && let Some(folder) = std::env::var_os("CURSIO_HUNT_STORIES")
            {
                let _ = std::fs::write(std::path::Path::new(&folder).join(format!("story_{index}_{run}.txt")), shown.story.join("\n"));
            }
            if shown.grid != (shown.last.0 as usize, shown.last.1 as usize) {
                told.push(format!("the grid is not at the last size it was given: {line}"));
            }
            if once && !shown.twice.is_empty() {
                told.push(format!("a console that was given the last size only has shown lines twice: {line}"));
            }
        }
    }
    assert!(told.is_empty(), "{told:#?}");
}
