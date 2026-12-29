//! The parts of the pseudo-console that have nothing to do with Windows, run on every system: how a command line is written and an environment is
//! handed over, the queue that the screen of a pane waits in, how long the end of a program's output is waited for, and the close that never waits.

use super::*;
use crate::testkit::{slack_below, slack_for};
use std::sync::mpsc;
use std::sync::Arc;

fn quoted(argument: &str) -> String {
    let mut line = String::new();
    quote_argument(argument, &mut line);
    line
}

/// A command line read back as the C runtime of Windows reads it (the rules of `CommandLineToArgvW` for what comes after the program's own
/// name): the check that what `quote_argument` writes is what a program is given, for words that a table of expected texts would not think of.
fn read_back(line: &str) -> Vec<String> {
    let letters: Vec<char> = line.chars().collect();
    let mut words = Vec::new();
    let mut at = 0;
    loop {
        while at < letters.len() && (letters[at] == ' ' || letters[at] == '\t') {
            at += 1;
        }
        if at == letters.len() {
            return words;
        }
        let mut word = String::new();
        let mut inside = false;
        while at < letters.len() {
            match letters[at] {
                ' ' | '\t' if !inside => break,
                '\\' => {
                    let mut slashes = 0;
                    while at < letters.len() && letters[at] == '\\' {
                        slashes += 1;
                        at += 1;
                    }
                    if at < letters.len() && letters[at] == '"' {
                        word.extend(std::iter::repeat_n('\\', slashes / 2));
                        if slashes % 2 == 1 {
                            word.push('"');
                            at += 1;
                        }
                    } else {
                        word.extend(std::iter::repeat_n('\\', slashes));
                    }
                }
                '"' => {
                    inside = !inside;
                    at += 1;
                }
                other => {
                    word.push(other);
                    at += 1;
                }
            }
        }
        words.push(word);
    }
}

#[test]
fn an_argument_with_nothing_to_quote_is_written_as_it_is() {
    for plain in ["a", "--flag=value", "C:\\dir\\file.txt", "back\\slash", "\\", "\\\\", "trailing\\", "ünï", "%PATH%", "a&b|c"] {
        assert_eq!(quoted(plain), plain);
    }
}

#[test]
fn an_empty_argument_is_two_quotes_so_that_it_is_still_an_argument() {
    assert_eq!(quoted(""), "\"\"");
}

#[test]
fn an_argument_with_a_space_or_a_tab_is_quoted_whole() {
    assert_eq!(quoted("two words"), "\"two words\"");
    assert_eq!(quoted("tab\there"), "\"tab\there\"");
    assert_eq!(quoted("C:\\Program Files\\app"), "\"C:\\Program Files\\app\"");
}

#[test]
fn a_quote_in_an_argument_is_kept_by_a_backslash() {
    assert_eq!(quoted("a\"b"), "\"a\\\"b\"");
    assert_eq!(quoted("\""), "\"\\\"\"");
}

#[test]
fn the_backslashes_in_front_of_a_quote_are_doubled_and_no_others() {
    // One backslash and a quote: the backslash is doubled and the quote has its own.
    assert_eq!(quoted("x\\\"y"), "\"x\\\\\\\"y\"");
    // Two, and a quote.
    assert_eq!(quoted("a\\\\\"b"), "\"a\\\\\\\\\\\"b\"");
    // At the end of a quoted argument they are in front of the closing quote.
    assert_eq!(quoted("has space\\"), "\"has space\\\\\"");
    assert_eq!(quoted("has space\\\\"), "\"has space\\\\\\\\\"");
}

#[test]
fn every_argument_reads_back_as_the_same_word_through_the_rules_of_the_c_library() {
    let corpus = [
        "",
        "plain",
        "two words",
        "tab\there",
        "quote\"inside",
        "\"",
        "\"\"",
        "\\",
        "\\\\",
        "trailing\\",
        "trailing space \\",
        "two trailing \\\\",
        "a\\\"b",
        "a\\\\\"b",
        "a\\\\\\\"b c",
        "C:\\Program Files\\x\\",
        "say \"hi\" there",
        "'single' quotes",
        "ünï cödé",
        "новый путь",
        "%PATH% and ^caret",
        "a&b|c (d)",
        "  leading and trailing  ",
    ];
    let arguments: Vec<String> = corpus.iter().map(|word| word.to_string()).collect();
    let line = command_line("C:\\Program Files\\Git\\bin\\bash.exe", &arguments);
    let words = read_back(&line);
    assert_eq!(words[0], "C:\\Program Files\\Git\\bin\\bash.exe");
    assert_eq!(&words[1..], &arguments[..], "{line}");
    // One word at a time too, so that a failure names the word.
    for word in corpus {
        assert_eq!(read_back(&quoted(word)), vec![word.to_string()], "{word:?} was written as {}", quoted(word));
    }
}

#[test]
fn a_command_line_is_the_program_then_each_argument_quoted() {
    assert_eq!(command_line("cmd.exe", &[]), "cmd.exe");
    assert_eq!(command_line("cmd.exe", &["/c".to_string(), "echo hi".to_string()]), "cmd.exe /c \"echo hi\"");
    assert_eq!(
        command_line("C:\\Program Files\\Git\\bin\\bash.exe", &["-c".to_string(), String::new()]),
        "\"C:\\Program Files\\Git\\bin\\bash.exe\" -c \"\""
    );
}

#[test]
fn text_is_made_of_the_sixteen_bit_units_that_windows_has() {
    assert_eq!(wide(OsStr::new("a я")), "a я".encode_utf16().collect::<Vec<u16>>());
    assert_eq!(wide(OsStr::new("")), Vec::<u16>::new());
}

fn pair(name: &str, value: &str) -> (Vec<u16>, Vec<u16>) {
    (name.encode_utf16().collect(), value.encode_utf16().collect())
}

/// The entries of a block, in the order that it holds them.
fn entries(block: &[u16]) -> Vec<String> {
    block.split(|&unit| unit == 0).take_while(|part| !part.is_empty()).map(String::from_utf16_lossy).collect()
}

#[test]
fn an_environment_without_a_variable_is_two_nuls() {
    assert_eq!(environment_block(&[]), vec![0, 0]);
}

#[test]
fn an_environment_block_ends_with_a_nul_after_the_last_entry() {
    let block = environment_block(&[pair("A", "1"), pair("B", "2")]);
    assert!(block.ends_with(&[0, 0]));
    assert_eq!(entries(&block), ["A=1", "B=2"]);
    assert_eq!(block.len(), "A=1\0B=2\0\0".len());
}

#[test]
fn an_environment_block_is_sorted_by_name_without_regard_to_case() {
    let block = environment_block(&[pair("zeta", "1"), pair("Alpha", "2"), pair("beta", "3"), pair("ALPHA2", "4")]);
    assert_eq!(entries(&block), ["Alpha=2", "ALPHA2=4", "beta=3", "zeta=1"]);
}

#[test]
fn a_name_that_comes_twice_is_there_once_and_the_last_value_wins_whatever_the_case() {
    let block = environment_block(&[pair("Path", "first"), pair("OTHER", "x"), pair("PATH", "second"), pair("path", "third")]);
    let entries = entries(&block);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert!(entries.iter().any(|entry| entry.eq_ignore_ascii_case("path=third")), "{entries:?}");
    assert!(entries.contains(&"OTHER=x".to_string()), "{entries:?}");
}

#[test]
fn a_name_that_begins_with_an_equals_sign_is_a_name_and_an_empty_value_is_a_variable() {
    let block = environment_block(&[pair("=C:", "C:\\work"), pair("EMPTY", ""), pair("Z", "z")]);
    assert_eq!(entries(&block), ["=C:=C:\\work", "EMPTY=", "Z=z"]);
}

#[test]
fn names_and_values_that_are_not_ascii_come_through_whole() {
    let block = environment_block(&[pair("ПУТЬ", "значение с пробелом"), pair("ünï", "cödé")]);
    let found = entries(&block);
    assert!(found.contains(&"ПУТЬ=значение с пробелом".to_string()), "{found:?}");
    assert!(found.contains(&"ünï=cödé".to_string()), "{found:?}");
}

#[test]
fn a_console_is_never_smaller_than_a_cell_or_bigger_than_a_signed_sixteen_bit_number() {
    assert_eq!(console_size(80, 24), (80, 24));
    assert_eq!(console_size(0, 0), (1, 1));
    assert_eq!(console_size(0, 24), (1, 24));
    assert_eq!(console_size(u16::MAX, u16::MAX), (i16::MAX, i16::MAX));
    assert_eq!(console_size(32767, 32768), (32767, 32767));
}

/// Waits for `ready` for up to ten seconds, which a thread under load can need: the answer is whether it came.
fn within_ten_seconds(mut ready: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < slack_for(Duration::from_secs(10)) {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    ready()
}

#[test]
fn what_is_put_in_is_read_out_in_order_across_the_edges_of_what_was_put() {
    let output = Output::new();
    output.push(&[1, 2, 3]);
    output.push(&[4, 5]);
    output.push(&[6, 7, 8, 9]);
    let mut buffer = [0u8; 4];
    assert_eq!(output.read(&mut buffer, Some(Duration::ZERO)), Some(4));
    assert_eq!(buffer, [1, 2, 3, 4]);
    assert_eq!(output.read(&mut buffer, Some(Duration::ZERO)), Some(4));
    assert_eq!(buffer, [5, 6, 7, 8]);
    assert_eq!(output.read(&mut buffer, Some(Duration::ZERO)), Some(1));
    assert_eq!(buffer[0], 9);
    assert_eq!(output.read(&mut buffer, Some(Duration::ZERO)), None);
}

#[test]
fn a_read_into_nothing_is_zero_at_once_and_takes_nothing() {
    let output = Output::new();
    output.push(&[1]);
    assert_eq!(output.read(&mut [], None), Some(0));
    let mut buffer = [0u8; 2];
    assert_eq!(output.read(&mut buffer, Some(Duration::ZERO)), Some(1));
}

#[test]
fn a_read_that_waits_gives_up_after_its_time_and_not_before() {
    let output = Output::new();
    let mut buffer = [0u8; 8];
    let started = Instant::now();
    assert_eq!(output.read(&mut buffer, Some(Duration::from_millis(60))), None);
    assert!(started.elapsed() >= Duration::from_millis(60), "{:?}", started.elapsed());
    assert!(started.elapsed() < slack_for(Duration::from_secs(5)), "{:?}", started.elapsed());
}

#[test]
fn a_read_with_no_time_limit_is_woken_by_the_next_bytes() {
    let output = Arc::new(Output::new());
    let reader = {
        let output = Arc::clone(&output);
        std::thread::spawn(move || {
            let mut buffer = [0u8; 8];
            let count = output.read(&mut buffer, None);
            (count, buffer)
        })
    };
    std::thread::sleep(Duration::from_millis(60));
    output.push(b"hi");
    let (count, buffer) = reader.join().unwrap();
    assert_eq!(count, Some(2));
    assert_eq!(&buffer[..2], b"hi");
}

#[test]
fn a_screen_that_has_ended_is_read_to_its_last_byte_and_then_says_so_every_time() {
    let output = Output::new();
    output.push(b"last words");
    output.end();
    let mut buffer = [0u8; 64];
    assert_eq!(output.read(&mut buffer, None), Some(10));
    assert_eq!(&buffer[..10], b"last words");
    assert_eq!(output.read(&mut buffer, None), Some(0));
    assert_eq!(output.read(&mut buffer, Some(Duration::ZERO)), Some(0));
    assert!(output.seen().ended);
}

#[test]
fn the_end_of_the_screen_wakes_a_reader_that_waits() {
    let output = Arc::new(Output::new());
    let reader = {
        let output = Arc::clone(&output);
        std::thread::spawn(move || output.read(&mut [0u8; 8], None))
    };
    std::thread::sleep(Duration::from_millis(60));
    output.end();
    assert_eq!(reader.join().unwrap(), Some(0));
}

#[test]
fn a_queue_that_is_thrown_away_gives_nothing_and_takes_nothing_more() {
    let output = Output::new();
    output.push(b"never read");
    output.discard();
    let mut buffer = [0u8; 16];
    assert_eq!(output.read(&mut buffer, None), Some(0));
    output.push(b"after");
    assert_eq!(output.read(&mut buffer, Some(Duration::ZERO)), Some(0));
    // What came is still counted: the one who waits for the end of the output looks at that.
    assert_eq!(output.seen().total, "never read".len() as u64 + "after".len() as u64);
}

#[test]
fn what_has_been_seen_is_how_much_came_when_the_last_came_and_whether_it_ended() {
    let output = Output::new();
    let none = output.seen();
    assert_eq!((none.total, none.last.is_none(), none.ended), (0, true, false));
    output.push(b"abc");
    output.push(b"de");
    let some = output.seen();
    assert_eq!((some.total, some.last.is_some(), some.ended), (5, true, false));
    output.end();
    assert!(output.seen().ended);
}

/// A thread that puts more than a queue holds, in chunks of 64 KiB, and the number of bytes that it means to put.
fn overfill(output: &Arc<Output>) -> (std::thread::JoinHandle<()>, usize) {
    let chunk = vec![7u8; 64 * 1024];
    let chunks = MOST_KEPT / chunk.len() + 8;
    let output = Arc::clone(output);
    let pusher = std::thread::spawn(move || {
        for _ in 0..chunks {
            output.push(&chunk);
        }
    });
    (pusher, chunks * 64 * 1024)
}

#[test]
fn a_queue_that_is_full_holds_the_one_who_fills_it_until_a_reader_makes_room() {
    let output = Arc::new(Output::new());
    let (pusher, meant) = overfill(&output);
    assert!(within_ten_seconds(|| output.seen().total >= MOST_KEPT as u64), "the queue did not fill");
    std::thread::sleep(Duration::from_millis(200));
    assert!(!pusher.is_finished(), "the pusher went on past the most that a queue keeps");
    assert_eq!(output.seen().total, MOST_KEPT as u64);
    let mut buffer = vec![0u8; 256 * 1024];
    let mut read = 0;
    while read < meant {
        match output.read(&mut buffer, Some(Duration::from_secs(10))) {
            Some(count) if count > 0 => read += count,
            other => panic!("a read gave {other:?} after {read} of {meant} bytes"),
        }
    }
    assert!(within_ten_seconds(|| pusher.is_finished()));
    pusher.join().unwrap();
    assert_eq!(read, meant);
}

#[test]
fn throwing_a_full_queue_away_lets_the_one_who_fills_it_go() {
    let output = Arc::new(Output::new());
    let (pusher, _) = overfill(&output);
    assert!(within_ten_seconds(|| output.seen().total >= MOST_KEPT as u64), "the queue did not fill");
    std::thread::sleep(Duration::from_millis(100));
    assert!(!pusher.is_finished());
    output.discard();
    assert!(within_ten_seconds(|| pusher.is_finished()), "the pusher is still held after the queue was thrown away");
    pusher.join().unwrap();
}

#[test]
fn the_end_of_the_screen_lets_the_one_who_fills_a_full_queue_go() {
    let output = Arc::new(Output::new());
    let (pusher, _) = overfill(&output);
    assert!(within_ten_seconds(|| output.seen().total >= MOST_KEPT as u64), "the queue did not fill");
    output.end();
    assert!(within_ten_seconds(|| pusher.is_finished()), "the pusher is still held after the screen ended");
    pusher.join().unwrap();
}

/// A thread that puts a byte every 10 ms for `how_long`.
fn trickle(output: &Arc<Output>, how_long: Duration) -> std::thread::JoinHandle<()> {
    let output = Arc::clone(output);
    std::thread::spawn(move || {
        let started = Instant::now();
        while started.elapsed() < how_long {
            output.push(b".");
            std::thread::sleep(Duration::from_millis(10));
        }
    })
}

#[test]
fn settling_waits_for_the_quiet_after_the_last_of_the_output() {
    let output = Arc::new(Output::new());
    let started = Instant::now();
    let trickling = trickle(&output, Duration::from_millis(300));
    std::thread::sleep(Duration::from_millis(20));
    settle(&output, Duration::from_millis(100), Duration::from_secs(10));
    trickling.join().unwrap();
    assert!(started.elapsed() >= Duration::from_millis(300), "settled in the middle of the output: {:?}", started.elapsed());
    assert!(started.elapsed() < slack_below(Duration::from_secs(5), Duration::from_secs(10)), "{:?}", started.elapsed());
}

#[test]
fn settling_gives_up_at_the_most_when_the_output_never_stops() {
    let output = Arc::new(Output::new());
    let trickling = trickle(&output, Duration::from_millis(900));
    std::thread::sleep(Duration::from_millis(20));
    let started = Instant::now();
    settle(&output, Duration::from_millis(500), Duration::from_millis(200));
    let took = started.elapsed();
    trickling.join().unwrap();
    assert!(took >= Duration::from_millis(200), "{took:?}");
    assert!(took < slack_below(Duration::from_millis(850), Duration::from_millis(900)), "waited as long as the output went on: {took:?}");
}

#[test]
fn settling_when_nothing_ever_came_waits_for_the_quiet_alone() {
    let output = Output::new();
    let started = Instant::now();
    settle(&output, Duration::from_millis(50), Duration::from_secs(10));
    assert!(started.elapsed() >= Duration::from_millis(50), "{:?}", started.elapsed());
    assert!(started.elapsed() < slack_below(Duration::from_secs(5), Duration::from_secs(10)), "{:?}", started.elapsed());
}

#[test]
fn settling_on_a_screen_that_has_ended_does_not_wait() {
    let output = Output::ended();
    let started = Instant::now();
    settle(&output, Duration::from_secs(30), Duration::from_secs(30));
    assert!(started.elapsed() < slack_below(Duration::from_secs(5), Duration::from_secs(30)), "{:?}", started.elapsed());
}

#[test]
fn waiting_for_the_first_output_stops_at_the_limit_if_nothing_comes() {
    let output = Output::new();
    let started = Instant::now();
    wait_for_first_output(&output, Duration::from_millis(30), Duration::from_millis(120));
    assert!(started.elapsed() >= Duration::from_millis(120), "{:?}", started.elapsed());
    assert!(started.elapsed() < slack_for(Duration::from_secs(5)), "{:?}", started.elapsed());
}

#[test]
fn waiting_for_the_first_output_stops_when_it_has_come_and_been_quiet_for_a_moment() {
    let output = Arc::new(Output::new());
    let putter = {
        let output = Arc::clone(&output);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            output.push(b"$ ");
        })
    };
    let started = Instant::now();
    wait_for_first_output(&output, Duration::from_millis(60), Duration::from_secs(30));
    putter.join().unwrap();
    assert!(started.elapsed() >= Duration::from_millis(120), "stopped before the quiet: {:?}", started.elapsed());
    assert!(started.elapsed() < slack_below(Duration::from_secs(10), Duration::from_secs(30)), "waited for the limit: {:?}", started.elapsed());
    assert_eq!(output.seen().total, 2);
}

#[test]
fn waiting_for_the_first_output_on_a_screen_that_has_ended_does_not_wait() {
    let output = Output::ended();
    let started = Instant::now();
    wait_for_first_output(&output, Duration::from_secs(30), Duration::from_secs(30));
    assert!(started.elapsed() < slack_below(Duration::from_secs(5), Duration::from_secs(30)), "{:?}", started.elapsed());
}

#[test]
fn a_close_that_waits_for_ever_does_not_hold_the_one_who_asks_for_it() {
    let (release, held) = mpsc::channel::<()>();
    let (done, finished) = mpsc::channel::<&'static str>();
    let started = Instant::now();
    close_apart("test close", move || {
        let _ = held.recv();
        let _ = done.send("closed");
    });
    assert!(started.elapsed() < slack_for(Duration::from_secs(2)), "the caller waited for the close: {:?}", started.elapsed());
    assert!(finished.try_recv().is_err(), "the close has finished though it was held");
    release.send(()).unwrap();
    assert_eq!(finished.recv_timeout(slack_for(Duration::from_secs(10))), Ok("closed"));
}

#[test]
fn a_lock_that_a_dead_thread_held_is_used_all_the_same() {
    let mutex = Arc::new(Mutex::new(5));
    let held = Arc::clone(&mutex);
    let dead = std::thread::spawn(move || {
        let _guard = held.lock().unwrap();
        panic!("a thread that dies with the lock, on purpose");
    })
    .join();
    assert!(dead.is_err());
    assert!(mutex.is_poisoned());
    assert_eq!(*lock(&mutex), 5);
}

#[test]
fn the_doc_says_what_the_windows_terminal_that_was_seen_has_and_names_no_conpty_dll_that_it_has_not() {
    // b2601: the doc said that the ConPTY that Windows Terminal ships with is "a `conpty.dll` and an `OpenConsole.exe` of its own". The Windows Terminal of this PC (1.25.3131.0, the one of the
    // Store) has an `OpenConsole.exe` and an `OpenConsoleProxy.dll` in its folder and no `conpty.dll`, so there is no DLL of it that a program could load, and the doc must not say there is.
    let source = crate::testkit::tree::read("core/src/os_conpty.rs");
    let doc: Vec<&str> = source.lines().take_while(|line| line.starts_with("//!")).map(|line| line.trim_start_matches("//!")).collect();
    let doc = doc.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(!doc.contains("a `conpty.dll` and an `OpenConsole.exe` of its own"), "the doc says that Windows Terminal ships a conpty.dll, which the one that was seen does not have");
    assert!(
        doc.contains("1.25.3131.0") && doc.contains("`OpenConsole.exe`") && doc.contains("no `conpty.dll`"),
        "the doc says which Windows Terminal was looked at, and what is in its folder: an OpenConsole.exe and no conpty.dll"
    );
}
