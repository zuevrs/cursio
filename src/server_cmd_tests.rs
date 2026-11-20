//! The parts of `cursio server` that need no server and no program: what each word is told, what is left of the log after it was cut, and what the usage
//! text says of it. The words against a server that runs are `server_verbs_tests.rs` (they start one, which only Windows has a test for).

use super::*;
use crate::testkit::scratch::Scratch;

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("text")
}

fn append(path: &Path, more: &str) {
    let mut file = std::fs::OpenOptions::new().append(true).create(true).open(path).expect("the log to be opened");
    file.write_all(more.as_bytes()).expect("the log to be written");
}

#[test]
fn the_last_lines_of_a_log_are_those_and_the_end_of_its_last_line_is_not_a_line_of_its_own() {
    let log = b"one\ntwo\nthree\nfour\n";
    assert_eq!(text(last_lines(log, 2)), "three\nfour\n");
    assert_eq!(text(last_lines(log, 1)), "four\n");
    assert_eq!(text(last_lines(log, 4)), "one\ntwo\nthree\nfour\n");
    assert_eq!(text(last_lines(log, 99)), "one\ntwo\nthree\nfour\n", "more than there are is all of them");
    assert_eq!(text(last_lines(log, 0)), "");
    assert_eq!(text(last_lines(b"", 3)), "");
    // A last line that was not ended yet (the server is in the middle of writing it) is a line.
    assert_eq!(text(last_lines(b"one\ntwo\nthr", 2)), "two\nthr");
    // A line that Windows ended keeps both of its end bytes, and an empty line is a line.
    assert_eq!(text(last_lines(b"one\r\ntwo\r\n", 1)), "two\r\n");
    assert_eq!(text(last_lines(b"a\n\n\nb\n", 2)), "\nb\n");
}

#[test]
fn the_end_of_what_was_shown_is_kept_to_its_last_bytes_only() {
    assert_eq!(kept_mark(b"ab", b"cd"), b"abcd");
    let long = vec![b'x'; MARK + 100];
    assert_eq!(kept_mark(b"", &long).len(), MARK);
    let kept = kept_mark(&vec![b'a'; MARK], b"zz");
    assert_eq!(kept.len(), MARK);
    assert!(kept.starts_with(b"a") && kept.ends_with(b"azz"), "the oldest bytes go and the newest stay");
}

#[test]
fn the_place_in_a_cut_log_is_found_by_the_end_of_what_was_shown() {
    // The log was cut to its last lines (`log_tidy`): `three` and `four` are in it still, and `five` came after.
    let now = b"three\nfour\nfive\n";
    let shown = b"three\nfour\n";
    assert_eq!(text(&now[resume_after(shown, now)..]), "five\n");
    // Found twice: after the last of them.
    assert_eq!(text(&b"x\nx\ny\n"[resume_after(b"x\n", b"x\nx\ny\n")..]), "y\n");
    // Found at the very end: nothing is new.
    assert_eq!(resume_after(b"four\n", b"three\nfour\n"), b"three\nfour\n".len());
    // Not found, so the log is another one and all of it is new; and nothing shown yet is the same.
    assert_eq!(resume_after(b"zzz\n", now), 0);
    assert_eq!(resume_after(b"", now), 0);
    // What was shown is longer than the log is now: all is new.
    assert_eq!(resume_after(b"a longer text than the log is", b"short"), 0);
}

#[test]
fn what_is_said_of_a_server_that_runs_is_its_program_its_port_since_when_and_its_panes() {
    let all = Facts { panes: 3, program: Some(4321), port: Some(51234), since: Some("Wed 2026-11-18 14:02 +03:00".to_string()) };
    assert_eq!(running_words(&all), "program 4321, port 51234, since Wed 2026-11-18 14:02 +03:00, 3 panes");
    // What a Unix has no word for is left out and nothing else moves.
    let unix = Facts { panes: 1, program: None, port: None, since: Some("Wed 2026-11-18 14:02 +03:00".to_string()) };
    assert_eq!(running_words(&unix), "since Wed 2026-11-18 14:02 +03:00, 1 pane");
    assert_eq!(running_words(&Facts { panes: 0, program: None, port: None, since: None }), "no panes");
}

#[test]
fn a_socket_that_does_not_answer_as_a_server_is_said_in_the_servers_words() {
    assert_eq!(troubled_words("it did not greet back"), "the session server: it did not greet back");
    assert_eq!(troubled_words("the session server speaks another language"), "the session server speaks another language");
}

#[test]
fn status_start_and_stop_take_no_word_and_no_option() {
    assert_eq!(takes_nothing("status", &[]), Ok(()));
    let word = takes_nothing("start", &["now".to_string()]).unwrap_err();
    assert!(word.contains("server start") && word.contains("now"), "{word}");
    let option = takes_nothing("stop", &["--force".to_string()]).unwrap_err();
    assert!(option.contains("server stop") && option.contains("--force"), "{option}");
}

#[test]
fn a_word_that_server_does_not_have_and_a_missing_word_are_a_misuse_and_exit_2() {
    assert_eq!(command(&[]), 2);
    assert_eq!(command(&["frobnicate".to_string()]), 2);
    assert_eq!(command(&["status".to_string(), "now".to_string()]), 2);
    assert_eq!(command(&["stop".to_string(), "--force".to_string()]), 2);
    for logs in [&["logs", "extra"][..], &["logs", "-n", "many"], &["logs", "--lines", "-1"], &["logs", "--tail"], &["logs", "-n"]] {
        let words: Vec<String> = logs.iter().map(|word| word.to_string()).collect();
        assert_eq!(command(&words), 2, "{logs:?}");
    }
}

#[test]
fn the_usage_text_and_the_help_of_the_verb_name_its_words_and_options() {
    let help = crate::verb_help("server").expect("`cursio server --help` has the lines of the usage text for it");
    for word in ["status", "start", "stop", "logs", "-n N", "--lines N", "--follow", "Ctrl+C"] {
        assert!(help.contains(word), "no `{word}` in:\n{help}");
    }
    assert!(help.lines().next().is_some_and(|line| line.starts_with("       cursio server status|start|stop|logs")), "{help}");
    // The old word says where the new one is, and the completions offer all of them after the verb.
    assert!(crate::help().contains("cursio --kill-server   end the session server and everything it runs (`cursio server stop` is the same)"));
    let verb = crate::completions::VERBS.iter().find(|verb| verb.name == "server").expect("`server` is in the completions");
    assert_eq!(verb.then, ["status", "start", "stop", "logs"]);
    assert_eq!(verb.flags, ["-n", "--lines", "--follow", "--help"]);
}

#[test]
fn the_end_of_a_log_that_is_longer_than_the_window_is_read_without_reading_all_of_it() {
    let scratch = Scratch::new("server-cmd-window");
    let path = scratch.create().join("server.log");
    let mut log = String::new();
    for number in 1..=200_000 {
        log.push_str(&format!("line {number}\n"));
    }
    assert!(log.len() as u64 > 1_500_000, "the log is longer than the window that is read: {}", log.len());
    std::fs::write(&path, &log).unwrap();
    let (shown, follow) = read_end(&path, 3).expect("the end of the log");
    assert_eq!(text(&shown), "line 199998\nline 199999\nline 200000\n");
    assert_eq!(follow.at, log.len() as u64, "what is added after it is read from the end of the file");
    // More lines than a window has are the window's lines, and the first of them is a whole line.
    let (many, _) = read_end(&path, usize::MAX).expect("the end of the log");
    assert!(many.len() as u64 <= WINDOW && text(&many).starts_with("line "), "{}", &text(&many)[..20]);
    assert!(text(&many).ends_with("line 200000\n"));
}

/// The lines `line 0001` to `line 0200`, ten bytes each: a log is far longer than the end of it that is kept to find the place again.
fn lines(from: usize, to: usize) -> String {
    (from..=to).map(|number| format!("line {number:04}\n")).collect()
}

#[test]
fn a_log_that_is_followed_gives_what_is_added_once_and_after_a_cut_only_what_was_not_shown() {
    let scratch = Scratch::new("server-cmd-follow");
    let path = scratch.create().join("server.log");
    std::fs::write(&path, lines(1, 200)).unwrap();
    let (shown, mut follow) = read_end(&path, 2).unwrap();
    assert_eq!(text(&shown), lines(199, 200));
    assert_eq!(follow.look(&path).unwrap(), b"", "nothing was added");

    append(&path, &lines(201, 201));
    assert_eq!(text(&follow.look(&path).unwrap()), lines(201, 201));
    assert_eq!(follow.look(&path).unwrap(), b"", "what was given is not given again");
    // A line that is half written is given as it is, and the rest of it when it comes.
    append(&path, "line 02");
    assert_eq!(text(&follow.look(&path).unwrap()), "line 02");
    append(&path, "02\n");
    assert_eq!(text(&follow.look(&path).unwrap()), "02\n");

    // The log is cut to its last lines (`log_tidy`) and the server goes on writing: what was shown is not shown again.
    std::fs::write(&path, lines(101, 203)).unwrap();
    assert_eq!(text(&follow.look(&path).unwrap()), lines(203, 203));
    assert_eq!(follow.look(&path).unwrap(), b"", "and the next look finds nothing");
    // The same where the cut file has grown to be as long as the log was before the look: the end of what was shown is not where it was.
    std::fs::write(&path, lines(150, 260)).unwrap();
    assert_eq!(text(&follow.look(&path).unwrap()), lines(204, 260));

    // Another log in its place: all of it is new. The log is not there for a while: an error to look again after, and what comes is read from where it was.
    std::fs::write(&path, "x\n").unwrap();
    assert_eq!(text(&follow.look(&path).unwrap()), "x\n");
    std::fs::remove_file(&path).unwrap();
    assert_eq!(follow.look(&path).unwrap_err().kind(), std::io::ErrorKind::NotFound);
    std::fs::write(&path, "x\ny\n").unwrap();
    assert_eq!(text(&follow.look(&path).unwrap()), "y\n");
}

#[test]
fn a_log_that_is_not_there_yet_is_followed_from_its_first_line() {
    let scratch = Scratch::new("server-cmd-follow-late");
    let path = scratch.create().join("server.log");
    assert_eq!(read_end(&path, 5).err().map(|error| error.kind()), Some(std::io::ErrorKind::NotFound));
    let mut follow = Follow { at: 0, mark: Vec::new() };
    assert_eq!(follow.look(&path).unwrap_err().kind(), std::io::ErrorKind::NotFound);
    std::fs::write(&path, "first\nsecond\n").unwrap();
    assert_eq!(text(&follow.look(&path).unwrap()), "first\nsecond\n");
}

// ---- the second pass (`night_cli_contract`): a socket that is refused, and `server logs --follow` and a reader that has gone ----

/// A socket that the system will not let the command line use (a key file that cannot be read, a connection that security software refuses) is told as `ps` tells
/// it (`control::server_words`), in the words of `io_words`: `server status` and `cursio doctor` said the sentence of the system, in the language of the person's own
/// system and with its number (`Отказано в доступе. (os error 5)`).
#[test]
fn a_socket_that_the_system_will_not_let_through_is_told_in_words_with_no_number_of_the_system() {
    // Access denied, and a connection that was not answered in time (`WSAETIMEDOUT`).
    let (denied, timed_out) = if cfg!(windows) { (5, 10060) } else { (libc::EACCES, libc::ETIMEDOUT) };
    for (number, words) in [(denied, "permission was denied"), (timed_out, "it took too long")] {
        let Probe::Troubled(told) = server::troubled(&std::io::Error::from_raw_os_error(number)) else {
            panic!("a socket that was refused is a trouble");
        };
        assert_eq!(told, words);
        assert_eq!(troubled_words(&told), format!("the session server: {words}"));
    }
}

/// A socket that is taken and closed before the server has said welcome (it has no room for one more connection to wait, or it is ending) is a server that hung up, which is
/// what `server status` and `cursio doctor` say of it, and not `failed to fill whole buffer`, which is `read_exact`'s.
#[test]
fn a_socket_that_was_closed_before_the_server_said_welcome_is_told_as_a_hang_up() {
    let error = crate::wire::read_raw(&mut std::io::empty()).err().expect("a line with nothing on it has no frame");
    let Probe::Troubled(told) = server::troubled(&error) else {
        panic!("a socket that was closed is a trouble");
    };
    assert_eq!(told, "it hung up before it said welcome");
    assert_eq!(troubled_words(&told), "the session server: it hung up before it said welcome");
    // An end of file that has words of its own (a frame that stopped half way) is told in them: it is no hang-up before welcome.
    let own = std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "a frame that stopped");
    let Probe::Troubled(other) = server::troubled(&own) else {
        panic!("an end of file with its own words is a trouble");
    };
    assert_eq!(other, crate::io_words::why(&own));
    assert_ne!(other, "it hung up before it said welcome");
}

/// Set in the child that follows the log.
const FOLLOWER: &str = "CURSIO_TEST_LOG_FOLLOWER";
const FOLLOWER_TEST: &str = "server_cmd::tests::a_child_follows_the_log_when_the_test_that_started_it_asks";

/// What a child that is this test program does when the test that started it says so (`FOLLOWER`): it is `cursio server logs --follow` over the data folder that
/// `CURSIO_HOME` names, with the standard output that it was given. It does nothing in a plain run of the tests.
#[test]
fn a_child_follows_the_log_when_the_test_that_started_it_asks() {
    if std::env::var_os(FOLLOWER).is_none() {
        return;
    }
    std::process::exit(logs(&["--follow".to_string()]));
}

/// A child that is ended, and waited for, when this is dropped, so that a test that fails leaves no program behind it.
struct Held(std::process::Child);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `cursio server logs --follow | head -1`: the reader takes a line and goes. The log is followed for as long as the program runs, and a write that fails (the pipe
/// is closed) was thrown away, so the program went on looking at the log for ever and the pipeline of the shell that ran it never ended (Git Bash is where an
/// agent on Windows types such a line). Every other verb that writes ends as a command of a shell does (`closed_pipe`), and this one ends at its first write that
/// meets the closed pipe.
#[test]
fn a_followed_log_ends_when_what_reads_it_has_gone() {
    use std::io::BufRead as _;
    use std::process::{Command, Stdio};
    let scratch = Scratch::new("server-cmd-follow-gone");
    let home = scratch.create().to_path_buf();
    let log = crate::config::logs_dir_in(&home, cfg!(windows)).join("server.log");
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "first\nsecond\n").unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", FOLLOWER_TEST, "--nocapture", "--test-threads=1"]).env(FOLLOWER, "1").env("CURSIO_HOME", &home).env_remove("CURSIO_SOCK");
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = Held(command.spawn().expect("this test program starts again"));
    // The follower says the end of the log first, and so is known to be following it.
    let mut reader = std::io::BufReader::new(child.0.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0, "the follower ended before it said the log");
        if line.trim_end() == "second" {
            break;
        }
    }
    // The reader goes. The server writes to its log, and the follower has a line to say that nobody hears.
    drop(reader);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        append(&log, "and more\n");
        if child.0.try_wait().unwrap().is_some() {
            break;
        }
        assert!(Instant::now() < until, "the follower still ran 20 seconds after what reads it had gone");
        std::thread::sleep(Duration::from_millis(100));
    }
}
