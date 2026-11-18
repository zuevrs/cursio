//! The standalone server as Windows runs it (build182 t1): it is started with no console and in a process group of its own
//! (`os_process::spawn_detached`, which `start_daemon` uses), one at a time for a folder, it answers what the command line asks (`cursio --list` is
//! `Request::List`, `cursio --kill-server` is `Request::Shutdown`), and whatever ends it, the next one is not misled by what it left. The command that
//! starts it keeps nothing of the pipe of the shell that ran it (fix351): `x=$(cursio ...)` is over when the command is, not when the server is. A program that is elevated starts it with
//! a reduced copy of its token instead (`os_token`, b2447), and the server that is started so is the same server, with a token that is not elevated.
//!
//! The server that these start is THIS test program, started again with `--exact` and told by its environment what to be (`CURSIO_TEST_SERVER`),
//! as the console test of `os_exec` does: a test has no `cursio` to start, and what the child runs is `run_daemon` itself. Its data folder is the
//! test's own (`CURSIO_HOME`) and the profile and the temporary folders are pointed into it too, so that nothing of the person's is read or written,
//! and the child is ended (and waited for) when the test ends, however it ends.

use super::claim::{Claim, claim_within};
use super::*;
use crate::testkit::scratch::Scratch;
use std::io::BufRead as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};

/// Set in the child that is to be the server.
const CHILD: &str = "CURSIO_TEST_SERVER";
const CHILD_TEST: &str = "server::windows_tests::a_child_is_the_session_server_when_the_test_that_started_it_asks";

/// What a child that is this test program says and does when `CURSIO_TEST_SERVER` is set: it says what console it has (a console program that
/// was started detached has none), and is the session server until it ends. A server that finds another there ends at once, and so does this.
/// It does nothing in a plain run of the tests.
#[test]
fn a_child_is_the_session_server_when_the_test_that_started_it_asks() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleWindow() -> isize;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    let mut list = [0u32; 64];
    // SAFETY: both calls only read the state of the console of this program, and the list has the room that it is told it has.
    let (window, programs) = unsafe { (GetConsoleWindow(), GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32)) };
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!("\nCONSOLE window={} programs={programs}", window != 0);
    // What token it was started with: the test that starts it with a reduced one reads this.
    println!("TOKEN {}", crate::os_token::win_tests::token_report());
    run_daemon().expect("the server to run");
    println!("\nENDED: there was a server already");
}

/// A server that a test started: ended, and waited for, when this is dropped, so that a test that fails leaves no program behind it.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The data folder of the servers that are started in `home`, the key file in it, and the file of the server's number.
fn places(home: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let data = home.join("data");
    (data.clone(), data.join("server.json"), data.join("server.pid"))
}

/// Starts the server with the flags that `start_daemon` starts it with (`os_process::detached`: no console, a group of its own, nothing to read from), with what it says
/// going to `home\NAME`, over the data folder of `places` and a profile that is `home` itself.
fn start_server(home: &Path, log: &str) -> Started {
    start_server_with(home, log, &home.join("no-config.toml"), None)
}

/// The same over the config file that is given (the schedules that it has are the server's to keep: `run_daemon` starts them), and with the shell
/// that its panes start where one is given (`SHELL`, which the person's environment may have set to any, and which is not the test's to inherit).
fn start_server_with(home: &Path, log: &str, config: &Path, shell: Option<&Path>) -> Started {
    let said = std::fs::File::create(home.join(log)).unwrap();
    let mut command = server_command(home, config, shell);
    command.stdin(Stdio::null()).stdout(Stdio::from(said.try_clone().unwrap())).stderr(Stdio::from(said));
    crate::os_process::detached(&mut command);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    Started(crate::catalogue::spawn_until(&mut command, until).expect("this test program starts again"))
}

/// The command that makes this test program the server of `home`: the child test, told what to be, over the data folder of `places`, a profile that is `home` itself, and the config file and
/// the shell that are given. What its standard handles are, and the flags that it starts with, are for the caller to say.
fn server_command(home: &Path, config: &Path, shell: Option<&Path>) -> Command {
    child_command(home, config, shell, CHILD_TEST, CHILD)
}

/// The command that makes this test program the child that the test `test` is, told so by the variable `mark`, in the world of `server_command`.
fn child_command(home: &Path, config: &Path, shell: Option<&Path>, test: &str, mark: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(mark, "1")
        .env("CURSIO_HOME", places(home).0)
        .env("CURSIO_CONFIG", config)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("TEMP", home)
        .env("TMP", home)
        .env_remove("CURSIO_SOCK");
    if let Some(shell) = shell {
        command.env("SHELL", shell);
    }
    command
}

/// What the command line is told by the server whose key file is at `key_file` when it asks `cursio --list`: how many panes there are, or none
/// when nothing answers.
fn status(key_file: &Path) -> Option<usize> {
    match ask_at(key_file, Request::List, Duration::from_secs(2)) {
        Ok(Some(Reply::Panes(panes))) => Some(panes.len()),
        _ => None,
    }
}

/// Polls `look` until it gives something, for `limit` (more on a slow machine), and says what was waited for when it does not.
fn within<T>(limit: Duration, what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + crate::testkit::slack_for(limit);
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < until, "waited {limit:?} for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// How `server` ended, waiting for it to.
fn ended(server: &mut Started) -> ExitStatus {
    within(Duration::from_secs(30), "the server to end", || server.0.try_wait().unwrap())
}

/// A client that stays connected to the server at `key_file` until it is dropped. A server with no pane, no schedule and no client ends itself after
/// five seconds (`run_daemon`), and a test that a busy PC slows by that much between its steps would find the server gone: a test that wants the server
/// to be there holds one, and one that wants it to end does not.
fn held(key_file: &Path) -> UnixStream {
    let mut stream = UnixStream::connect(key_file).expect("the server to be reached");
    stream.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })).expect("the greeting to be sent");
    // A client counts from the moment that the server has welcomed it.
    wire::read_raw(&mut BufReader::new(stream.try_clone().expect("the connection to be shared"))).expect("the welcome");
    stream
}

#[test]
fn a_server_that_is_started_detached_answers_the_command_line_and_ends_when_told_leaving_no_file_and_no_program() {
    let scratch = Scratch::new("server-detached");
    let home = scratch.create();
    let (_, key_file, pid_file) = places(home);
    let mut first = start_server(home, "first.log");
    assert_eq!(within(Duration::from_secs(60), "the server to answer", || status(&key_file)), 0, "no panes in a server that was just started");
    let _client = held(&key_file);

    // It says whose it is, in the two files that `cursio doctor` and a forced stop read.
    let (number, said) = (first.0.id(), std::fs::read_to_string(&key_file).unwrap());
    assert_eq!(std::fs::read_to_string(&pid_file).unwrap().trim(), number.to_string(), "the pid file names the server");
    let said: serde_json::Value = serde_json::from_str(&said).expect("the key file is whole");
    assert_eq!(said["pid"].as_u64(), Some(u64::from(number)), "and so does the key file");
    // And it has no console at all: closing the one it was started from would not reach it.
    let log = std::fs::read_to_string(home.join("first.log")).unwrap();
    assert!(log.contains("CONSOLE window=false programs=0"), "a server that is started detached has no console: {log}");

    // `cursio --kill-server`: the server ends the process, and takes away what says that it is there.
    ask_at(&key_file, Request::Shutdown, Duration::from_secs(10)).expect("the server to be told");
    assert!(ended(&mut first).success(), "the server ended itself");
    assert!(!key_file.exists(), "the key file of a server that has ended is gone");
    assert!(!pid_file.exists(), "and so is the file that names its number: it names a program that is not there");
    assert!(status(&key_file).is_none(), "nothing answers");
}

#[test]
fn a_second_server_that_comes_while_one_runs_ends_at_once_and_takes_nothing_from_it() {
    let scratch = Scratch::new("server-second");
    let home = scratch.create();
    let (_, key_file, pid_file) = places(home);
    let mut first = start_server(home, "first.log");
    within(Duration::from_secs(60), "the server to answer", || status(&key_file));
    // The first stays up while the second comes, however long a busy PC takes to start it (else the first ends for want of a client, and the second is the server).
    let _client = held(&key_file);
    let (key_before, pid_before) = (std::fs::read(&key_file).unwrap(), std::fs::read(&pid_file).unwrap());

    let mut second = start_server(home, "second.log");
    assert!(ended(&mut second).success(), "a server that finds one there has nothing to do and ends without an error");
    let log = std::fs::read_to_string(home.join("second.log")).unwrap();
    assert!(log.contains("a session server already has") && log.contains("ENDED"), "{log}");
    assert_eq!(std::fs::read(&key_file).unwrap(), key_before, "the key file is the first one's still");
    assert_eq!(std::fs::read(&pid_file).unwrap(), pid_before, "and so is the file of its number");
    assert_eq!(status(&key_file), Some(0), "the first answers");

    ask_at(&key_file, Request::Shutdown, Duration::from_secs(10)).expect("the server to be told");
    assert!(ended(&mut first).success());
    assert!(!key_file.exists() && !pid_file.exists());
}

#[test]
fn what_a_killed_server_left_is_cleared_by_the_next_one_though_a_program_that_is_no_server_holds_its_port() {
    let scratch = Scratch::new("server-killed");
    let data = scratch.create();
    let (key_file, pid_file) = (data.join("server.json"), data.join("server.pid"));
    // What a server that was killed leaves behind: its key file and its number, and by now a program that is not a server has the port, which
    // takes a connection and the key and answers nothing. The number is a live one as well, as a number is that the system has given out again.
    let held = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).expect("a port on this machine");
    let port = held.local_addr().unwrap().port();
    let number = std::process::id();
    std::fs::write(&key_file, format!(r#"{{"layout":1,"port":{port},"key":"{}","pid":{number}}}"#, "cd".repeat(32))).unwrap();
    std::fs::write(&pid_file, number.to_string()).unwrap();
    assert!(UnixStream::connect(&key_file).is_ok(), "the program that has the port is taken for a server by a connection");

    // Nobody holds the turn: no server is alive, and the next one takes the folder and does not take that program for the server.
    let Ok(Claim::Mine { listener, _turn }) = claim_within(&key_file, Duration::from_millis(200)) else {
        panic!("the folder was not this server's: a program that is no server was taken for one");
    };
    assert!(!pid_file.exists(), "the number of the server that was killed is taken away with its key file");
    let text = std::fs::read_to_string(&key_file).unwrap();
    assert!(!text.contains(&format!("\"port\":{port},")), "the key file is this server's now: {text}");
    listener.set_nonblocking(true).unwrap();
    let stream = UnixStream::connect(&key_file).expect("this server answers at the name");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
    let reached = loop {
        match listener.accept() {
            Ok(_) => break true,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until => std::thread::sleep(Duration::from_millis(2)),
            Err(_) => break false,
        }
    };
    drop(stream);
    assert!(reached, "the connection that the name leads to is this server's, not the program's");
}

/// The words of a moment (`at 2026-11-06 09:00`) that was `ago` seconds ago, on the clock of UTC.
fn moment_words(ago: i64) -> String {
    let at = crate::zone::civil_of_local(crate::scheduler::unix_now() - ago);
    format!("at {:04}-{:02}-{:02} {:02}:{:02}", at.year, at.month, at.day, at.hour, at.minute)
}

/// How many lines a file has, none where there is no file.
fn lines_of(file: &Path) -> usize {
    std::fs::read_to_string(file).map_or(0, |text| text.lines().count())
}

/// What the server at `key_file` says of its panes, for the message of a test that fails over one: the program in front of each, and how it ended.
fn panes_told(key_file: &Path) -> String {
    let Ok(Some(Reply::Panes(panes))) = ask_at(key_file, Request::List, Duration::from_secs(2)) else {
        return "the server does not answer".to_string();
    };
    let one = |pane: &crate::wire::PaneInfo| format!("pane {} process {:?} exited {:?} status {:?}", pane.id, pane.process, pane.exited, pane.status);
    panes.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// The program that a run starts in these tests: a command file of the test's own (which Windows runs by its name in each shell that it has), that
/// says it ran, a line at a time, in `NAME.log` beside it, and ends with `code`.
fn standin(home: &Path, name: &str, code: u8) -> PathBuf {
    let file = home.join(format!("{name}.cmd"));
    std::fs::write(&file, format!("@echo off\r\necho ran>>\"%~dp0{name}.log\"\r\nexit /b {code}\r\n")).unwrap();
    file
}

/// A shell of Windows, by the folder that every Windows has it in: which shell the panes of a server start is the test's to say, and neither the
/// PATH's nor the environment's of the PC that it runs on.
fn system_shell(name: &str) -> PathBuf {
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32");
    match name {
        "cmd" => system.join("cmd.exe"),
        _ => system.join("WindowsPowerShell").join("v1.0").join("powershell.exe"),
    }
}

/// The schedules of the config are kept by the server that Windows runs (build182 t7), whichever shell its panes start: a moment that came while
/// nothing ran is made up once, in a pane of the server, and its run goes into the history whole, with the code that its program ended with; a moment
/// too long past is only told, and runs nothing; the entries are told done in the config; and a start of the server after that makes nothing again.
/// The server is the child of the test, in a home of its own, and the programs that the runs start are command files of the test's own.
fn catch_up_in(label: &str, shell: &Path) {
    use crate::runs::{Run, Status};
    let scratch = Scratch::new(label);
    let home = scratch.create();
    let (data, key_file, _) = places(home);
    let (config, history) = (home.join("config.toml"), data.join("schedule-history.jsonl"));
    // Two moments came while the server was off, inside the twelve hours that are made up (the program of one of them fails), and a third two days ago.
    let entry = |name: &str, code: u8, ago: i64| {
        let (when, program) = (moment_words(ago), standin(home, name, code));
        format!("[[schedule]]\nname = \"{name}\"\nwhen = \"{when}\"\ntz = \"UTC\"\ncommand = '{}'\nproject = '{}'\n", program.display(), home.display())
    };
    let text = [entry("nightly", 0, 30 * 60), entry("broken", 3, 20 * 60), entry("missed", 0, 2 * 86_400)].join("\n");
    let parsed = config::Config::parse(&text).unwrap();
    assert!(parsed.schedules.problems.is_empty(), "{:?}", parsed.schedules.problems);
    std::fs::write(&config, &text).unwrap();

    let mut first = start_server_with(home, "first.log", &config, Some(shell));
    let log = || std::fs::read_to_string(home.join("first.log")).unwrap_or_default();
    // All three are over: the two that were made up ran in a pane each (and the pane ended with its program), the third was told.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(120));
    let seen = loop {
        let runs = crate::runs::load(&history);
        if runs.len() == 3 && runs.iter().all(|run| run.status.over()) {
            break runs;
        }
        assert!(Instant::now() < until, "the runs were not over: {runs:?}\n{}\n{}", log(), panes_told(&key_file));
        std::thread::sleep(Duration::from_millis(100));
    };
    let find = |name: &str| seen.iter().find(|run| run.schedule == name).unwrap_or_else(|| panic!("no run of {name}: {seen:?}"));
    let (nightly, broken, missed) = (find("nightly"), find("broken"), find("missed"));
    for run in [nightly, broken] {
        assert_eq!(run.why, "catch-up", "{run:?}");
        assert!(run.finished.is_some_and(|end| end >= run.started), "{run:?}");
        assert_eq!(run.seats.iter().map(|seat| seat.name.clone()).collect::<Vec<_>>(), [format!("{}-{}/run", run.schedule, run.id)], "{run:?}");
    }
    assert_eq!((nightly.status, nightly.note.as_deref()), (Status::Done, None), "{nightly:?}\n{}", log());
    let words = format!("broken-{}/run ended with code 3", broken.id);
    assert_eq!((broken.status, broken.note.as_deref()), (Status::Failed, Some(words.as_str())), "{broken:?}\n{}", log());
    assert_eq!((missed.status, missed.why.as_str(), missed.seats.len()), (Status::Skipped, "catch-up", 0), "{missed:?}");
    assert!(missed.note.as_deref().is_some_and(|note| note.contains("while the computer or Cursio's background server was off")), "{missed:?}");

    // With all told, nothing is left to keep: the server ends itself.
    let status = ended(&mut first);
    assert!(status.success(), "the server did not end itself: {status:?}\n{}", log());
    assert!(!key_file.exists(), "the key file of a server that has ended is gone");
    // The history is whole: each line reads back as a run, the last has its end of line, and what happened to a run is more than its last word.
    let written = std::fs::read_to_string(&history).unwrap();
    assert!(written.ends_with('\n'), "the last line of the history is cut: {written:?}");
    assert!(written.lines().all(|line| serde_json::from_str::<Run>(line).is_ok()), "a line of the history does not read: {written}");
    assert!(written.lines().count() >= 5, "two lines for each run that began and ended, one for the one that was told: {written}");
    let ran = |name: &str| lines_of(&home.join(format!("{name}.log")));
    assert_eq!((ran("nightly"), ran("broken"), ran("missed")), (1, 1, 0), "each program ran once, and the moment that was only told ran none");
    // The entries are told done, by the config's own writer: the file is whole, and says what it said but for that.
    let after = std::fs::read_to_string(&config).unwrap();
    let reread = config::Config::parse(&after).unwrap();
    assert!(reread.schedules.problems.is_empty(), "{:?}\n{after}", reread.schedules.problems);
    assert!(reread.schedules.list.len() == 3 && reread.schedules.list.iter().all(|schedule| schedule.is_done()), "{after}");
    let whens = |config: &config::Config| config.schedules.list.iter().map(|schedule| schedule.when.clone()).collect::<Vec<_>>();
    assert_eq!(whens(&reread), whens(&parsed), "the entries say what they said");

    // A start of the server after that makes nothing again and writes nothing to the history: it has nothing to keep, and ends.
    let before = std::fs::read(&history).unwrap();
    let mut second = start_server_with(home, "second.log", &config, Some(shell));
    assert!(ended(&mut second).success(), "{}", std::fs::read_to_string(home.join("second.log")).unwrap_or_default());
    assert_eq!(std::fs::read(&history).unwrap(), before, "the history is as it was");
    assert_eq!((ran("nightly"), ran("broken"), ran("missed")), (1, 1, 0), "nothing ran again");
}

#[test]
fn a_moment_that_came_while_the_server_was_off_is_made_up_once_in_a_powershell_pane_and_its_run_is_written_whole() {
    catch_up_in("server-catch-up-powershell", &system_shell("powershell"));
}

#[test]
fn a_moment_that_came_while_the_server_was_off_is_made_up_once_in_a_cmd_pane_and_its_run_is_written_whole() {
    catch_up_in("server-catch-up-cmd", &system_shell("cmd"));
}

// What the command that starts the server leaves of the pipe that ran it (fix351). A shell reads what a command says through a pipe (`x=$(cursio plugin
// enable ...)`, and the tool of an agent that runs a command does the same), and it reads until the last copy of the write end of the pipe is closed. The
// command's own copies go when it ends, and the server that it started to stay must have none. The test is three programs, each this test program started
// again with `CURSIO_TEST_PIPE` to say which: the `shell` makes a pipe and times how long after the end of the command the pipe is at its end; the `command`
// starts the program that `stays` by the call that `start_daemon` starts the server by, says its number and ends; the one that stays waits to be told to end.

/// Which of the three a child that is this test program is (`shell`, `command` or `stays`), and the folder that the three share.
const PIPE: &str = "CURSIO_TEST_PIPE";
const PIPE_HOME: &str = "CURSIO_TEST_PIPE_HOME";
const PIPE_TEST: &str = "server::windows_tests::a_child_is_the_shell_the_command_or_the_program_that_stays_when_the_test_that_started_it_asks";

/// This test program again, to be the part `part` of the pipe test.
fn part_of_the_pipe_test(part: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", PIPE_TEST, "--nocapture", "--test-threads=1"]).env(PIPE, part);
    command
}

/// What a child that is this test program says and does when `CURSIO_TEST_PIPE` is set. It does nothing in a plain run of the tests.
#[test]
fn a_child_is_the_shell_the_command_or_the_program_that_stays_when_the_test_that_started_it_asks() {
    let Some(part) = std::env::var_os(PIPE) else { return };
    let home = PathBuf::from(std::env::var_os(PIPE_HOME).expect("the folder of the pipe test"));
    match part.to_str() {
        Some("shell") => the_shell(&home),
        Some("command") => the_command(&home),
        Some("stays") => the_program_that_stays(&home),
        other => panic!("there is no part of the pipe test called {other:?}"),
    }
}

/// The shell: it makes a pipe, runs the command with the write end as the standard output and error of the command (which a shell does for `$(...)`) and
/// keeps no copy of it, waits for the command to end, and then for the end of the pipe, for two seconds. It tells what it saw, tells the program that stays
/// to end (it would wait for a minute) and waits for it to be gone, so that the folder can be taken away.
fn the_shell(home: &Path) {
    let (reader, writer) = std::io::pipe().expect("a pipe");
    let mut command = part_of_the_pipe_test("command");
    command.stdin(Stdio::null()).stdout(writer.try_clone().expect("the pipe is shared")).stderr(writer);
    let mut running = command.spawn().expect("the command starts");
    // What this program made for the command goes with the `Command`: the holders of the write end are the command and what it starts.
    drop(command);
    let (heard, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            if heard.send(Some(line)).is_err() {
                return;
            }
        }
        let _ = heard.send(None);
    });
    let command_ended = running.wait().expect("the command to be waited for");
    let from = Instant::now();
    let limit = crate::testkit::slack_for(Duration::from_secs(2));
    let mut said = Vec::new();
    let pipe_ended_after = loop {
        match lines.recv_timeout(limit.saturating_sub(from.elapsed())) {
            Ok(Some(line)) => said.push(line),
            Ok(None) => break Some(from.elapsed()),
            Err(_) => break None,
        }
    };
    let stays: Option<crate::os_process::Pid> = said.iter().find_map(|line| line.strip_prefix("STAYS ")?.trim().parse().ok());
    let alive = stays.map(crate::os_process::is_alive);
    std::fs::write(home.join("end"), "").expect("the program that stays to be told to end");
    let seconds = |time: Option<Duration>| time.map_or_else(|| "never".to_string(), |time| format!("{:.3}", time.as_secs_f64()));
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!("\nREPORT command_ok={} pipe_ended_after={} limit={:.3} stays_alive={alive:?}", command_ended.success(), seconds(pipe_ended_after), limit.as_secs_f64());
    for line in &said {
        println!("HEARD {line}");
    }
    if let Some(number) = stays {
        within(Duration::from_secs(10), "the program that stays to end", || (!crate::os_process::is_alive(number)).then_some(()));
    }
}

/// The command: what `cursio plugin enable` is to the shell that ran it. It starts the program that stays by `os_process::spawn_detached`, which is how
/// `start_daemon` starts the server, with nothing to read from and a log for its output as the server has, says its number, and ends.
fn the_command(home: &Path) {
    let log = std::fs::File::create(home.join("stays.log")).expect("the log of the program that stays");
    let mut command = part_of_the_pipe_test("stays");
    command.stdin(Stdio::null()).stdout(Stdio::from(log.try_clone().expect("the log is shared"))).stderr(Stdio::from(log));
    // Only its number is kept, and it is not waited for: it is to stay after this program has ended.
    let stays = crate::os_process::spawn_detached(&mut command).map(|child| child.id()).expect("the program that stays starts");
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!("\nSTAYS {stays}");
    println!("OUTPUT_INHERITABLE {}", output_is_inheritable());
}

/// The program that stays, as the server does: it waits for the file `end` in the folder of the test, for a minute at the most.
fn the_program_that_stays(home: &Path) {
    let until = Instant::now() + Duration::from_secs(60);
    while !home.join("end").exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether the standard output of this program can be inherited by a program that it starts (`HANDLE_FLAG_INHERIT`): a shell makes it so for the command.
fn output_is_inheritable() -> bool {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetHandleInformation(object: *mut c_void, flags: *mut u32) -> i32;
    }
    let mut flags = 0u32;
    // SAFETY: both calls only read: the standard output is asked for, and what the system knows of it is written to `flags`, which has the room.
    let known = unsafe { GetHandleInformation(GetStdHandle(-11i32 as u32), &mut flags) } != 0;
    known && flags & 1 != 0
}

#[test]
fn a_command_that_starts_a_program_to_stay_leaves_the_pipe_that_ran_it_open_no_longer_than_it_runs() {
    let scratch = Scratch::new("server-pipe");
    let home = scratch.create();
    let log = std::fs::File::create(home.join("shell.log")).unwrap();
    let mut command = part_of_the_pipe_test("shell");
    command.env(PIPE_HOME, home).stdin(Stdio::null()).stdout(Stdio::from(log.try_clone().unwrap())).stderr(Stdio::from(log));
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    let mut shell = Started(crate::catalogue::spawn_until(&mut command, until).expect("this test program starts again"));
    let status = within(Duration::from_secs(60), "the shell to end", || shell.0.try_wait().unwrap());
    let told = std::fs::read_to_string(home.join("shell.log")).unwrap_or_default();
    let Some(report) = told.lines().find(|line| line.starts_with("REPORT ")) else {
        panic!("the shell ended with {status:?} and did not say what it saw of the pipe:\n{told}");
    };
    // What the shell saw, for a run that is looked at (`--nocapture`), and the seconds that the pipe took to its end after the command's.
    println!("{report}");
    let field = |name: &str| report.split_whitespace().find_map(|word| word.strip_prefix(name)?.strip_prefix('=')).unwrap_or_default();
    assert_eq!(field("command_ok"), "true", "the command of the test did not end well:\n{told}");
    assert_eq!(field("stays_alive"), "Some(true)", "the program that the command started to stay was gone when the pipe was looked at, which shows nothing:\n{told}");
    let (ended, limit) = (field("pipe_ended_after"), field("limit"));
    assert!(
        ended != "never",
        "the pipe of the shell was not at its end {limit} s after the command that ran had ended, and the program that the command started to stay is alive: \
         it holds the write end that the command had as its standard output, and the shell reads until the last holder lets go\n{told}"
    );
    assert!(told.contains("HEARD OUTPUT_INHERITABLE true"), "the standard output of the command is put back as it was once the program is started:\n{told}");
}

/// A server that a test started with a reduced token (`os_token::spawn_reduced`): ended when this is dropped, so that a test that fails leaves no program behind it.
struct StartedReduced(crate::os_token::Spawned);

impl Drop for StartedReduced {
    fn drop(&mut self) {
        let _ = crate::os_process::kill_hard(self.0.id() as i32);
    }
}

/// Starts the server as a program that is elevated starts it (`start_detached`, for a reduced token), with what it says going to `home\NAME`.
fn start_reduced_server(home: &Path, log: &str) -> StartedReduced {
    let said = std::fs::File::create(home.join(log)).unwrap();
    let command = server_command(home, &home.join("no-config.toml"), None);
    StartedReduced(crate::os_token::spawn_reduced(&command, &said).expect("the server is started with a reduced token"))
}

/// Waits for the program with this number to have ended.
fn has_ended(number: u32) {
    within(Duration::from_secs(30), "the server to end", || (crate::os_process::seen(number as i32) == Some(false)).then_some(()));
}

#[test]
fn a_server_that_is_started_with_a_reduced_token_is_the_server_all_the_same_and_says_that_it_is_not_elevated() {
    let scratch = Scratch::new("server-reduced");
    let home = scratch.create();
    let (_, key_file, pid_file) = places(home);
    println!("parent {}", crate::os_token::win_tests::token_report());
    let server = start_reduced_server(home, "reduced.log");
    assert_eq!(within(Duration::from_secs(60), "the server to answer", || status(&key_file)), 0, "no panes in a server that was just started");
    let _client = held(&key_file);

    // It is the server that it is when it is started the other way: it says whose it is in the two files that `cursio doctor` and a forced stop read, and it has no console.
    let number = server.0.id();
    assert_eq!(std::fs::read_to_string(&pid_file).unwrap().trim(), number.to_string(), "the pid file names the server");
    let said: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&key_file).unwrap()).expect("the key file is whole");
    assert_eq!(said["pid"].as_u64(), Some(u64::from(number)), "and so does the key file");
    let log = std::fs::read_to_string(home.join("reduced.log")).unwrap();
    assert!(log.contains("CONSOLE window=false programs=0"), "a server that is started detached has no console, with a reduced token too: {log}");
    // And its token is the reduced one, whatever the program that started it had.
    let token = log.lines().find(|line| line.starts_with("TOKEN ")).unwrap_or_else(|| panic!("the server said what its token is: {log}"));
    assert!(token.contains("elevated=false"), "the token of the server is not elevated: {token}");
    assert!(token.contains("owner_is_person=true"), "and what it makes is the person's: {token}");
    // A window that finds it reads that from the number in the pid file, and a server that is not elevated is not one that `connect` ends.
    assert!(!crate::os_token::server_is_elevated(&pid_file).expect("the level of the server is read from the number in its pid file"), "a program of the person reads that the token of the server is not elevated");

    ask_at(&key_file, Request::Shutdown, Duration::from_secs(10)).expect("the server to be told");
    has_ended(number);
    assert!(!key_file.exists() && !pid_file.exists(), "it took away what says that it is there");
}

#[test]
fn a_program_of_the_person_can_end_a_server_that_runs_with_a_reduced_token_by_its_number() {
    let scratch = Scratch::new("server-reduced-ended");
    let home = scratch.create();
    let (_, key_file, _) = places(home);
    let server = start_reduced_server(home, "reduced.log");
    within(Duration::from_secs(60), "the server to answer", || status(&key_file));
    let number = server.0.id();
    // A forced stop (`cursio doctor` reads the number) opens the server by its number, which its access list lets the person do.
    crate::os_process::kill_hard(number as i32).expect("the person's program ends the server by its number");
    has_ended(number);
}

/// The greeting that a window says to a server and the welcome that it is given: what a connection to a server that answers is.
fn welcomed(stream: &mut UnixStream) {
    stream.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })).expect("the greeting to be sent");
    wire::read_raw(&mut BufReader::new(stream.try_clone().expect("the connection to be shared"))).expect("the welcome");
}

#[test]
fn a_window_that_finds_a_server_that_is_elevated_when_it_is_not_ends_it_and_uses_the_one_that_it_starts_in_its_place() {
    // What the window reads of the tokens is given here, so that this holds in the account of a person who is not an administrator: the server that runs is told to be elevated.
    let scratch = Scratch::new("server-elevated-ended");
    let home = scratch.create();
    let (_, key_file, pid_file) = places(home);
    let mut old = start_server(home, "old.log");
    assert_eq!(within(Duration::from_secs(60), "the server to answer", || status(&key_file)), 0, "no panes in a server that was just started");
    let _client = held(&key_file);
    let old_number = old.0.id();
    assert_eq!(std::fs::read_to_string(&pid_file).unwrap().trim(), old_number.to_string());

    let started = std::cell::RefCell::new(None);
    let start = || {
        *started.borrow_mut() = Some(start_server(home, "new.log"));
        Ok(())
    };
    let mut stream = connect_with(&key_file, || Ok(true), || Ok(false), start, Duration::from_secs(30)).expect("the window is given a server");
    let mut new = started.into_inner().expect("a server was started: the one that is elevated was not used as it was");

    assert!(ended(&mut old).success(), "the server that is elevated ended itself when it was asked to");
    assert_ne!(new.0.id(), old_number, "the window is given another server");
    assert_eq!(within(Duration::from_secs(60), "the new server to answer", || status(&key_file)), 0, "which answers at the same key file");
    assert_eq!(std::fs::read_to_string(&pid_file).unwrap().trim(), new.0.id().to_string(), "and is the one that the pid file names");
    welcomed(&mut stream);

    ask_at(&key_file, Request::Shutdown, Duration::from_secs(10)).expect("the new server to be told");
    assert!(ended(&mut new).success());
    assert!(!key_file.exists() && !pid_file.exists(), "it took away what says that it is there");
}

#[test]
fn a_window_uses_the_server_that_it_finds_as_it_is_in_every_case_but_the_one_where_that_is_elevated_and_it_is_not() {
    let scratch = Scratch::new("server-reused");
    let home = scratch.create();
    let (_, key_file, pid_file) = places(home);
    let mut server = start_server(home, "server.log");
    assert_eq!(within(Duration::from_secs(60), "the server to answer", || status(&key_file)), 0, "no panes in a server that was just started");
    let _client = held(&key_file);
    let number = server.0.id();

    // No, yes and none that could be had, for the server and for the window: nine cases, and the server is ended in one.
    let answers: [fn() -> std::io::Result<bool>; 3] = [|| Ok(false), || Ok(true), || Err(std::io::Error::other("the system gave no answer"))];
    for (said_of_server, server_is_elevated) in answers.into_iter().enumerate() {
        for (said_of_window, this_program_is_elevated) in answers.into_iter().enumerate() {
            if (said_of_server, said_of_window) == (1, 0) {
                continue;
            }
            let start = || -> std::io::Result<()> { panic!("a server is started though one runs (server {said_of_server}, window {said_of_window})") };
            let mut stream = connect_with(&key_file, server_is_elevated, this_program_is_elevated, start, Duration::from_secs(5)).expect("the server that runs is used");
            welcomed(&mut stream);
            assert!(server.0.try_wait().unwrap().is_none(), "the server was not ended (server {said_of_server}, window {said_of_window})");
            assert_eq!(std::fs::read_to_string(&pid_file).unwrap().trim(), number.to_string(), "and is the one that the window found");
        }
    }
    ask_at(&key_file, Request::Shutdown, Duration::from_secs(10)).expect("the server to be told");
    assert!(ended(&mut server).success());
}

#[test]
fn a_server_that_is_elevated_and_does_not_end_when_asked_is_an_error_that_says_what_to_do_and_no_server_is_started_beside_it() {
    let scratch = Scratch::new("server-elevated-stays");
    let home = scratch.create();
    let key_file = home.join("stays.json");
    // A stand-in that is the server for as long as it is held: the connections are taken in, nobody reads them, and nothing is ever answered.
    let _server = UnixListener::bind(&key_file).expect("a stand-in for a server");
    let started = std::cell::Cell::new(false);
    let start = || {
        started.set(true);
        Ok(())
    };
    let began = Instant::now();
    let error = connect_with(&key_file, || Ok(true), || Ok(false), start, Duration::from_millis(300)).expect_err("a server that does not end is an error");
    assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
    let said = error.to_string();
    assert!(said.contains("terminal that is run as an administrator") && said.contains("--kill-server"), "it says what a person does: {said}");
    assert!(!started.get(), "no server is started beside the one that is still there");
    assert!(key_file.exists(), "and what says that it is there is left");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the time that it waited is the one that it was given, not the ten seconds of a server that answers");
}

/// Set in the child that is to be a window.
const WINDOW: &str = "CURSIO_TEST_WINDOW";
const WINDOW_TEST: &str = "server::windows_tests::a_child_is_the_window_when_the_test_that_started_it_asks";

/// What a child that is this test program says and does when `CURSIO_TEST_WINDOW` is set: it is a window that connects to the server of its folder as `connect` does (the token of the
/// server that it finds is read from the pid file, its own from this program, and a server that is elevated when it is not is ended), with this test program started as the server where
/// `connect` would start `cursio --daemon`. It says what it read and what it did. It does nothing in a plain run of the tests.
#[test]
fn a_child_is_the_window_when_the_test_that_started_it_asks() {
    if std::env::var_os(WINDOW).is_none() {
        return;
    }
    let home = PathBuf::from(std::env::var_os("HOME").expect("the folder of the test"));
    let (_, _, pid_file) = places(&home);
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!("\nWINDOW token {}", crate::os_token::win_tests::token_report());
    println!(
        "WINDOW reads server={:?} this_program={:?}",
        crate::os_token::server_is_elevated(&pid_file).map_err(|error| error.kind()),
        crate::os_token::is_elevated().map_err(|error| error.kind()),
    );
    let found = connect_starting(|| {
        println!("WINDOW starts a server");
        // Not ended with this program: the server that it starts is the one that the window uses.
        std::mem::forget(start_server(&home, "new.log"));
        Ok(())
    });
    match found {
        Ok(stream) => {
            println!("WINDOW connected");
            drop(stream);
        }
        Err(error) => println!("WINDOW failed {:?}: {error}", error.kind()),
    }
}

/// The number that the pid file of the server names.
fn number_of_server(pid_file: &Path) -> u32 {
    std::fs::read_to_string(pid_file).unwrap().trim().parse().expect("the pid file names a number")
}

#[test]
fn a_window_that_is_not_elevated_uses_the_server_that_it_finds_when_that_is_not_either_and_ends_it_and_starts_its_own_when_it_is() {
    // The server that runs was started as this program is: by hand from this terminal, or by a program older than b2447 that did not reduce the token of an elevated one, so its token is
    // elevated when this program's is. The window is a program with a reduced token, as the window of a person who starts it from an ordinary terminal is, whatever this program is.
    //
    // From a terminal that is not run as an administrator this shows that a window reads the token of a server that is not elevated, through the real calls, and uses it. From one that is,
    // it is the proof that a program that is not elevated is let read the token of one that is, and ends it: it says what it read, and can only be run from there.
    let scratch = Scratch::new("server-window");
    let home = scratch.create();
    let (_, key_file, pid_file) = places(home);
    let elevated = crate::os_token::is_elevated().expect("whether this program is elevated");
    println!("parent elevated={elevated}");
    let mut old = start_server(home, "old.log");
    within(Duration::from_secs(60), "the server to answer", || status(&key_file));
    let _client = held(&key_file);
    let old_number = old.0.id();

    let said = std::fs::File::create(home.join("window.log")).unwrap();
    let command = child_command(home, &home.join("no-config.toml"), None, WINDOW_TEST, WINDOW);
    let window = StartedReduced(crate::os_token::spawn_reduced(&command, &said).expect("the window is started with a reduced token"));
    within(Duration::from_secs(120), "the window to end", || (crate::os_process::seen(window.0.id() as i32) == Some(false)).then_some(()));
    let log = std::fs::read_to_string(home.join("window.log")).unwrap();
    let said = |start: &str| log.lines().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("the window said `{start}`:\n{log}")).to_string();
    assert!(said("WINDOW token").contains("elevated=false"), "the window is not elevated: {log}");
    let reads = said("WINDOW reads");
    // What a window that is not elevated could read of the token of the server: with `--nocapture` this is the line that a run from an administrator terminal is read by.
    println!("{reads}");
    assert!(reads.contains("this_program=Ok(false)"), "the window reads its own token: {reads}");

    if elevated {
        assert!(reads.contains("server=Ok(true)"), "a program that is not elevated is let read that the server is: {reads}");
        assert!(log.contains("WINDOW starts a server") && log.contains("WINDOW connected"), "the server that is elevated was ended and another started:\n{log}");
        assert!(ended(&mut old).success(), "the server that was elevated ended itself when it was asked to");
        let new_number = number_of_server(&pid_file);
        assert_ne!(new_number, old_number, "the window uses another server");
        assert!(!crate::os_token::is_elevated_program(new_number).expect("the token of the new server is read"), "and it is not elevated");
        ask_at(&key_file, Request::Shutdown, Duration::from_secs(10)).expect("the new server to be told");
        has_ended(new_number);
    } else {
        assert!(reads.contains("server=Ok(false)"), "the window reads that a server that is not elevated is not: {reads}");
        assert!(!log.contains("WINDOW starts a server") && log.contains("WINDOW connected"), "the server that is not elevated was used as it was:\n{log}");
        assert!(old.0.try_wait().unwrap().is_none(), "it was not ended");
        assert_eq!(number_of_server(&pid_file), old_number, "and is the one that the pid file names");
        ask_at(&key_file, Request::Shutdown, Duration::from_secs(10)).expect("the server to be told");
        assert!(ended(&mut old).success());
    }
}
