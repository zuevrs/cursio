//! `cursio server status | start | stop | logs` run against a server of a private home, as Windows runs one, and the command line that this and the other test
//! files of the verbs run a verb by.
//!
//! A test has no `cursio` to run, so the command line is THIS test program started again with `--exact` and told by its environment which words to run
//! (`CURSIO_TEST_CLI`, the words as a JSON list): the child calls the function that `main` calls for the verb, and what it writes on its standard output and
//! error, and the number it ends with, are what a person's terminal gets. Its standard output holds what the test harness says first (the name of the test) and
//! last, and what the verb wrote is between two marks. The server is this test program too, started again as the server (`CURSIO_TEST_VERBS_SERVER`), in a home of
//! its own, with the profile and the temporary folders pointed into it, and it is ended when the test ends, however it ends.
//!
//! The one thing that a test cannot do as the command line does is to start the server by `start_daemon`: that starts `current_exe --daemon`, and the program
//! that these tests are is no server when it is given that. `server start` is run with the starter of this file in its place, which starts the same child as the
//! other tests of this file do, detached, with what it says going to the log of the data folder, where the real one writes it.

use super::*;
use crate::testkit::scratch::Scratch;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};

/// Set in the child that is to be the server.
const CHILD: &str = "CURSIO_TEST_VERBS_SERVER";
const CHILD_TEST: &str = "server::verbs_tests::a_child_is_the_session_server_when_the_test_that_started_it_asks";

/// What a child that is this test program says and does when `CURSIO_TEST_VERBS_SERVER` is set: it says what console it has (a console program that was started
/// detached has none), and is the session server until it ends. A server that finds another there ends at once, and so does this. It does nothing in a plain run of
/// the tests.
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
    run_daemon().expect("the server to run");
    println!("\nENDED: there was a server already");
}

/// A server that a test started: ended, and waited for, when this is dropped, so that a test that fails leaves no program behind it.
pub(super) struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The data folder of the servers that are started in `home`, the key file in it, and the file of the server's number.
pub(super) fn places(home: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let data = home.join("data");
    (data.clone(), data.join("server.json"), data.join("server.pid"))
}

/// Starts the server with the flags that `start_daemon` starts it with (`os_process::detached`: no console, a group of its own, nothing to read from), with what it
/// says going to `home\NAME`, over the data folder of `places`, the config file that is given (the schedules that it has are the server's to keep) and the shell that
/// its panes start (`SHELL`, which the person's environment may have set to any, and which is not the test's to inherit).
pub(super) fn start_server_with(home: &Path, log: &str, config: &Path, shell: Option<&Path>) -> Started {
    let said = std::fs::File::create(home.join(log)).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"]).env(CHILD, "1");
    private(&mut command, home)
        .current_dir(home)
        .env("CURSIO_CONFIG", config)
        .stdin(Stdio::null())
        .stdout(Stdio::from(said.try_clone().unwrap()))
        .stderr(Stdio::from(said));
    if let Some(shell) = shell {
        command.env("SHELL", shell);
    }
    crate::os_process::detached(&mut command);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    Started(crate::catalogue::spawn_until(&mut command, until).expect("this test program starts again"))
}

/// What the command line is told by the server whose key file is at `key_file` when it asks `cursio --list`: how many panes there are, or none when nothing answers.
pub(super) fn status(key_file: &Path) -> Option<usize> {
    match ask_at(key_file, Request::List, Duration::from_secs(2)) {
        Ok(Some(Reply::Panes(panes))) => Some(panes.len()),
        _ => None,
    }
}

/// Polls `look` until it gives something, for `limit` (more on a slow machine), and says what was waited for when it does not.
pub(super) fn within<T>(limit: Duration, what: &str, mut look: impl FnMut() -> Option<T>) -> T {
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

/// A client that stays connected to the server at `key_file` until it is dropped. A server with no pane, no schedule and no client ends itself after five seconds
/// (`run_daemon`), and a test that a busy PC slows by that much between its steps would find the server gone: a test that wants the server to be there holds one,
/// and one that wants it to end does not.
fn held(key_file: &Path) -> UnixStream {
    let mut stream = UnixStream::connect(key_file).expect("the server to be reached");
    stream.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })).expect("the greeting to be sent");
    // A client counts from the moment that the server has welcomed it.
    wire::read_raw(&mut BufReader::new(stream.try_clone().expect("the connection to be shared"))).expect("the welcome");
    stream
}

/// A shell of Windows, by the folder that every Windows has it in: which shell the panes of a server start is the test's to say, and neither the PATH's nor the
/// environment's of the PC that it runs on.
pub(super) fn system_shell(name: &str) -> PathBuf {
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32");
    match name {
        "cmd" => system.join("cmd.exe"),
        _ => system.join("WindowsPowerShell").join("v1.0").join("powershell.exe"),
    }
}

/// Set in the child that is to be the command line: the words it runs, as a JSON list.
const CLI: &str = "CURSIO_TEST_CLI";
/// Set in a child whose `server start` is to start the server by the starter of this file.
const STARTS: &str = "CURSIO_TEST_CLI_STARTS";
const CLI_TEST: &str = "server::verbs_tests::a_child_is_the_command_line_when_the_test_that_started_it_asks";
/// The two marks between which a verb's own words are in the standard output of the child.
const BEGIN: &str = "@@BEGIN\n";
const END: &str = "@@END ";

/// What a child that is this test program says and does when `CURSIO_TEST_CLI` is set: it runs the verb, and says the number that the verb ended with. It does
/// nothing in a plain run of the tests.
#[test]
fn a_child_is_the_command_line_when_the_test_that_started_it_asks() {
    let Some(words) = std::env::var_os(CLI) else { return };
    let words: Vec<String> = serde_json::from_str(&words.to_string_lossy()).expect("the words of the command");
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    print!("\n{BEGIN}");
    let code = run_words(&words);
    println!("{END}{code}");
}

/// What `main` does with the words of a verb: the function it calls, and the number that it exits with.
fn run_words(words: &[String]) -> i32 {
    let (verb, rest) = words.split_first().expect("a verb");
    let starts = std::env::var(STARTS).unwrap_or_default();
    match verb.as_str() {
        "server" if rest == ["start"] && starts == "1" => crate::server_cmd::start_with(starter),
        // A start that cannot be made, and one that is made and that nothing comes of.
        "server" if rest == ["start"] && starts == "fails" => crate::server_cmd::start_with(|| Err(std::io::ErrorKind::PermissionDenied.into())),
        "server" if rest == ["start"] && starts == "never" => crate::server_cmd::start_within(|| Ok(()), Duration::from_secs(1)),
        "server" => crate::server_cmd::command(rest),
        "--kill-server" => crate::server_cmd::stop(),
        "hook" => crate::hooks::hook_command(rest),
        "status" => crate::hooks::status_command(rest),
        "schedule" => crate::schedule_cmd::command(rest),
        other => crate::control::run(other, rest).unwrap_or(2),
    }
}

/// What `start_daemon` does, with the program that is started changed (see the top of the file): the data folder and the log are made as it makes them, the
/// child is the server of the other tests of this module, and it is not waited for, nor held, as the real one is not.
fn starter() -> std::io::Result<()> {
    make_data_dir(&config::data_dir())?;
    std::fs::create_dir_all(config::logs_dir())?;
    let log = std::fs::OpenOptions::new().create(true).append(true).open(config::log_path())?;
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env_remove(CLI)
        .env_remove(STARTS)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    crate::os_process::spawn_detached(&mut command).map(drop)
}

/// What a command line said and ended with.
#[derive(Debug)]
pub(super) struct Said {
    pub(super) code: i32,
    pub(super) out: String,
    pub(super) err: String,
}

/// The world of a test: its data folder, its profile and its temporary folders are in `home`, and it is in no pane of any server.
pub(super) fn private<'a>(command: &'a mut Command, home: &Path) -> &'a mut Command {
    command
        .env("CURSIO_HOME", places(home).0)
        .env("CURSIO_CONFIG", home.join("no-config.toml"))
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("TEMP", home)
        .env("TMP", home)
        .env_remove("CURSIO_SOCK")
        .env_remove("CURSIO_PANE")
        .env_remove("CURSIO_BIN")
        .env_remove("CURSIO_SCRIPT")
}

/// A command line that runs. What it writes is read while it runs (`hears`), and all of it when it has ended (`finish`).
pub(super) struct Cli {
    child: Started,
    heard: Receiver<(bool, Vec<u8>)>,
    out: Vec<u8>,
    err: Vec<u8>,
}

impl Cli {
    /// Starts `cursio WORDS` in the world of `home`, with `stdin` for its standard input (none: nothing to read) and `env` added to its environment.
    pub(super) fn start(home: &Path, words: &[&str], stdin: Option<&[u8]>, env: &[(&str, &str)]) -> Cli {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", CLI_TEST, "--nocapture", "--test-threads=1"]);
        // In the home, so that what a pane of a shell writes where it is (PowerShell keeps a cache in the folder that it is in when it is told no profile folder) stays there.
        private(&mut command, home).current_dir(home).env(CLI, serde_json::to_string(words).unwrap());
        for (name, value) in env {
            command.env(name, value);
        }
        command.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let mut child = crate::catalogue::spawn_until(&mut command, until).expect("this test program starts again");
        if let (Some(bytes), Some(mut pipe)) = (stdin, child.stdin.take()) {
            // A command that does not read what it is given has ended by the time that this fails, and says so by how it ended.
            let _ = pipe.write_all(bytes);
        }
        let (send, heard) = std::sync::mpsc::channel();
        let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        for (is_err, mut pipe) in [(false, Box::new(out) as Box<dyn std::io::Read + Send>), (true, Box::new(err))] {
            let send = send.clone();
            std::thread::spawn(move || {
                let mut buffer = [0u8; 4096];
                while let Ok(count) = pipe.read(&mut buffer) {
                    if count == 0 || send.send((is_err, buffer[..count].to_vec())).is_err() {
                        break;
                    }
                }
            });
        }
        Cli { child: Started(child), heard, out: Vec::new(), err: Vec::new() }
    }

    fn take(&mut self, (is_err, chunk): (bool, Vec<u8>)) {
        if is_err {
            self.err.extend(chunk);
        } else {
            self.out.extend(chunk);
        }
    }

    /// What the verb has written to its standard output so far.
    pub(super) fn so_far(&self) -> String {
        let all = String::from_utf8_lossy(&self.out).into_owned();
        let Some(at) = all.find(BEGIN) else { return String::new() };
        let after = &all[at + BEGIN.len()..];
        after.rfind(END).map_or(after, |end| &after[..end]).to_string()
    }

    /// Takes what the command writes for `wait` more.
    pub(super) fn pump(&mut self, wait: Duration) {
        let until = Instant::now() + wait;
        while let Ok(chunk) = self.heard.recv_timeout(until.saturating_duration_since(Instant::now())) {
            self.take(chunk);
        }
    }

    /// Waits until what the verb has written (to its standard error where `on_error`) holds `needle`.
    pub(super) fn hears(&mut self, on_error: bool, needle: &str, limit: Duration) {
        let until = Instant::now() + crate::testkit::slack_for(limit);
        loop {
            let said = if on_error { String::from_utf8_lossy(&self.err).into_owned() } else { self.so_far() };
            if said.contains(needle) {
                return;
            }
            match self.heard.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(chunk) => self.take(chunk),
                Err(_) => panic!(
                    "waited {limit:?} for {needle:?}; the command wrote {:?} and {:?}",
                    self.so_far(),
                    String::from_utf8_lossy(&self.err)
                ),
            }
        }
    }

    /// Waits for the command to end, and gives what it wrote and the number it ended with.
    pub(super) fn finish(mut self, limit: Duration) -> Said {
        let status = within(limit, "the command to end", || self.child.0.try_wait().unwrap());
        // What it wrote is read to the end: the pipes close when the command, and what it started, have ended. A pipe that stays open is a program that holds it.
        loop {
            match self.heard.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))) {
                Ok(chunk) => self.take(chunk),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => panic!("the pipes of the command were open 10 s after it ended: a program that it started holds them"),
            }
        }
        let all = String::from_utf8_lossy(&self.out).into_owned();
        let err = String::from_utf8_lossy(&self.err).into_owned();
        let Some(begin) = all.find(BEGIN) else { panic!("the command did not run the verb ({status:?}):\n{all}\n{err}") };
        let after = &all[begin + BEGIN.len()..];
        match after.rfind(END) {
            Some(end) => {
                let code = after[end + END.len()..].lines().next().unwrap_or("").trim().parse().unwrap_or(-1);
                Said { code, out: after[..end].to_string(), err }
            }
            // The verb ended the program itself: all that it wrote is what it wrote, and the number is the program's.
            None => Said { code: status.code().unwrap_or(-1), out: after.to_string(), err },
        }
    }
}

/// `cursio WORDS` in the world of `home`, run to its end.
pub(super) fn cursio(home: &Path, words: &[&str]) -> Said {
    Cli::start(home, words, None, &[]).finish(Duration::from_secs(60))
}

/// A client that stays connected to the server at `key_file` until it is dropped, if one answers (`held` for a server that may not be there yet).
pub(super) fn try_held(key_file: &Path) -> Option<UnixStream> {
    let mut stream = UnixStream::connect(key_file).ok()?;
    stream.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false })).ok()?;
    wire::read_raw(&mut BufReader::new(stream.try_clone().ok()?)).ok()?;
    Some(stream)
}

/// Ends the server of `key_file` when it is dropped, as `Started` does for a child that a test holds: a server that a verb started has no handle to hold.
struct Ends {
    key_file: PathBuf,
    pid_file: PathBuf,
}

impl Drop for Ends {
    fn drop(&mut self) {
        let number = std::fs::read_to_string(&self.pid_file).ok().and_then(|text| text.trim().parse::<crate::os_process::Pid>().ok());
        let _ = ask_at(&self.key_file, Request::Shutdown, Duration::from_secs(5));
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(15));
        while self.pid_file.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        // A server that has not taken its file away has not ended: it is the one that this test started, whose number its file says.
        if let Some(number) = number.filter(|_| self.pid_file.exists()) {
            let _ = crate::os_process::kill_hard(number);
        }
    }
}

fn read(file: &Path) -> Vec<u8> {
    std::fs::read(file).unwrap_or_default()
}

const NO_SERVER: &str = "cursio: no session server is running (open Cursio, or start a pane with `cursio spawn`)\n";

/// Starts the server of `home`, whose panes start `cmd`, and waits until it answers; a client is held, so that it stays however slow the PC is.
pub(super) fn server_of(home: &Path) -> (Started, PathBuf, UnixStream) {
    server_with(home, "cmd")
}

/// The same for a server whose panes start `shell` (`cmd`, or `powershell` for the one that Windows has).
pub(super) fn server_with(home: &Path, shell: &str) -> (Started, PathBuf, UnixStream) {
    let (_, key_file, _) = places(home);
    let server = start_server_with(home, "first.log", &home.join("no-config.toml"), Some(&system_shell(shell)));
    within(Duration::from_secs(60), "the server to answer", || status(&key_file));
    let client = held(&key_file);
    (server, key_file, client)
}

#[test]
fn server_status_is_one_line_that_says_whether_a_server_runs_and_its_program_its_port_since_when_and_how_many_panes_and_never_its_key() {
    let scratch = Scratch::new("verbs-status");
    let home = scratch.create();

    // None runs: the answer is on the standard output, in the words that every verb has for it, and the exit is 1.
    let said = cursio(home, &["server", "status"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (1, NO_SERVER, ""), "{said:?}");

    let (server, key_file, _client) = server_of(home);
    let said = cursio(home, &["server", "status"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert_eq!(said.out.lines().count(), 1, "one line: {said:?}");
    let line = said.out.trim_end();
    // The program is the server's, and the port is the one that its key file says.
    let key: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&key_file).unwrap()).unwrap();
    let (program, port) = (server.0.id(), key["port"].as_u64().expect("the port in the key file"));
    let head = format!("cursio: the session server is running (program {program}, port {port}, since ");
    assert!(line.starts_with(&head) && line.ends_with(", no panes)"), "{line}");
    // Since the moment that the key file was written, as a person reads a moment: `Wed 2026-11-18 14:02 +03:00`.
    let written = std::fs::metadata(&key_file).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let since = &line[head.len()..line.len() - ", no panes)".len()];
    assert_eq!(since, crate::zone::Zone::local().show(written as i64));
    let words: Vec<&str> = since.split(' ').collect();
    assert_eq!(words.len(), 4, "{since}");
    assert!(words[0].len() == 3 && words[0].chars().all(|ch| ch.is_ascii_alphabetic()), "the day of the week: {since}");
    assert!(words[1].len() == 10 && words[1].matches('-').count() == 2, "the date: {since}");
    assert!(words[2].len() == 5 && words[2].as_bytes()[2] == b':', "the time: {since}");
    assert!(words[3].len() == 6 && matches!(words[3].as_bytes()[0], b'+' | b'-') && words[3].as_bytes()[3] == b':', "the offset: {since}");
    // What a person is told is never the secret that the file holds.
    let secret = key["key"].as_str().expect("the key in the key file");
    assert!(secret.len() >= 32 && !said.out.contains(secret) && !said.err.contains(secret), "the key is in what was said");

    // A pane is counted, in the singular.
    let pane = cursio(home, &["spawn"]);
    assert_eq!(pane.code, 0, "{pane:?}");
    assert!(pane.out.trim().parse::<u32>().is_ok(), "the number of the pane: {pane:?}");
    let said = cursio(home, &["server", "status"]);
    assert!(said.out.trim_end().ends_with(", 1 pane)"), "{said:?}");
}

#[test]
fn server_start_says_that_a_server_runs_already_and_starts_none_more() {
    let scratch = Scratch::new("verbs-start-running");
    let home = scratch.create();
    let (server, key_file, _client) = server_of(home);
    let (_, _, pid_file) = places(home);
    let (key_before, pid_before) = (read(&key_file), read(&pid_file));

    let said = cursio(home, &["server", "start"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let head = format!("cursio: the session server is already running (program {}, port ", server.0.id());
    assert!(said.out.starts_with(&head) && said.out.trim_end().ends_with(", no panes)") && said.out.lines().count() == 1, "{said:?}");
    // It started nothing: the files are the first server's still, and it answers.
    assert_eq!((read(&key_file), read(&pid_file)), (key_before, pid_before));
    assert_eq!(status(&key_file), Some(0));
}

#[test]
fn server_start_starts_a_server_when_none_runs_and_says_how_it_came_and_what_it_keeps() {
    let scratch = Scratch::new("verbs-start");
    let home = scratch.create();
    let (_, key_file, pid_file) = places(home);
    let mut cli = Cli::start(home, &["server", "start"], None, &[(STARTS, "1")]);
    // Ends the server that the verb starts, however this test ends (it has no handle to hold).
    let _ends = Ends { key_file: key_file.clone(), pid_file };
    // A client holds it up from the moment that it answers: a server with no pane, no schedule and no client ends itself.
    let _client = within(Duration::from_secs(60), "the server that the verb starts to answer", || try_held(&key_file));
    cli.hears(false, "ends by itself", Duration::from_secs(60));
    let said = cli.finish(Duration::from_secs(60));

    let key: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&key_file).unwrap()).unwrap();
    let (program, port) = (key["pid"].as_u64().unwrap(), key["port"].as_u64().unwrap());
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let head = format!("cursio: the session server was started (program {program}, port {port}, since ");
    let (first, second) = said.out.split_once('\n').expect("two lines");
    assert!(first.starts_with(&head) && first.ends_with(", no panes)"), "{said:?}");
    assert_eq!(second, "with no pane, window or schedule to keep, it ends by itself a few seconds after\n");
    // The verb has ended and the server is running: it is not a child of the verb that goes when the verb does.
    assert!(crate::os_process::is_alive(crate::os_process::Pid::try_from(program).unwrap()), "the server is gone with the verb that started it");
    assert_eq!(status(&key_file), Some(0));
    // What it said as it began is in the log that `server logs` writes.
    let logs = cursio(home, &["server", "logs"]);
    assert_eq!(logs.code, 0, "{logs:?}");
    assert!(logs.out.contains("CONSOLE window=false programs=0"), "{logs:?}");
}

#[test]
fn server_start_says_why_when_no_server_comes_of_it() {
    let scratch = Scratch::new("verbs-start-fails");
    let home = scratch.create();
    // A start that cannot be made is said at once, with the cause in the words of `io_words`.
    let fails = Cli::start(home, &["server", "start"], None, &[(STARTS, "fails")]).finish(Duration::from_secs(60));
    assert_eq!((fails.code, fails.out.as_str()), (1, ""), "{fails:?}");
    assert_eq!(fails.err, "cursio: the session server did not start: permission was denied\n");
    // A start that is made and that no server answers for is waited for, and then said, with where to look.
    let never = Cli::start(home, &["server", "start"], None, &[(STARTS, "never")]).finish(Duration::from_secs(60));
    assert_eq!((never.code, never.out.as_str()), (1, ""), "{never:?}");
    assert_eq!(never.err, "cursio: the session server did not come up within 1 second (`cursio server logs` says what it wrote)\n");
}

#[test]
fn server_stop_and_the_old_word_end_the_server_in_the_same_words_and_say_the_same_where_none_runs() {
    let scratch = Scratch::new("verbs-stop");
    let home = scratch.create();
    let (_, _, pid_file) = places(home);
    let both: [&[&str]; 2] = [&["server", "stop"], &["--kill-server"]];

    // None runs: both say it in the words that every verb has for it, on the standard error, and end with 1.
    for words in both {
        let said = cursio(home, words);
        assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (1, "", NO_SERVER), "{words:?}: {said:?}");
    }
    // One runs: both end it, and say it in the same words, and nothing of it is left.
    for words in both {
        let (mut server, key_file, _client) = server_of(home);
        let said = cursio(home, words);
        assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "cursio: the session server was told to end\n", ""), "{words:?}: {said:?}");
        assert!(ended(&mut server).success(), "{words:?}: the server ended itself");
        assert!(!key_file.exists() && !pid_file.exists(), "{words:?}: what says that a server is there is taken away");
    }
}

/// `server line 0001` to `server line NNNN`, seventeen bytes each: a log is far longer than the end of it that is kept to find the place again.
fn log_lines(from: usize, to: usize) -> String {
    (from..=to).map(|number| format!("server line {number:04}\n")).collect()
}

/// Where the server of `home` writes what it says (`config::log_path`).
fn log_file(home: &Path) -> PathBuf {
    places(home).0.join("logs").join("server.log")
}

#[test]
fn server_logs_writes_the_last_forty_lines_or_as_many_as_asked_and_says_why_when_it_cannot() {
    let scratch = Scratch::new("verbs-logs");
    let home = scratch.create();
    let log = log_file(home);

    // No log yet: where it looked, and why it found nothing, which is not a failure of the system.
    let said = cursio(home, &["server", "logs"]);
    assert_eq!((said.code, said.out.as_str()), (1, ""), "{said:?}");
    assert_eq!(said.err, format!("cursio: cannot read {}: it is not there (the session server has not run here yet)\n", log.display()));

    // A log with nothing in it: the server has said nothing yet, and that is said, on the error stream, so that what is on the standard output is still only the log.
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "").unwrap();
    let said = cursio(home, &["server", "logs"]);
    assert_eq!((said.code, said.out.as_str()), (0, ""), "{said:?}");
    assert_eq!(said.err, format!("cursio: the log of the session server is empty: it has written nothing yet ({})\n", log.display()));

    std::fs::write(&log, log_lines(1, 100)).unwrap();
    let asked: [(&[&str], String); 5] = [
        (&["server", "logs"], log_lines(61, 100)),
        (&["server", "logs", "-n", "3"], log_lines(98, 100)),
        (&["server", "logs", "--lines", "2"], log_lines(99, 100)),
        (&["server", "logs", "-n", "0"], String::new()),
        (&["server", "logs", "-n", "500"], log_lines(1, 100)),
    ];
    for (words, expected) in asked {
        let said = cursio(home, words);
        assert_eq!((said.code, said.out, said.err.as_str()), (0, expected, ""), "{words:?}");
    }

    // What something else wrote there: lines that Windows ended, and a byte that is no text, are shown as they are, the byte as the sign for it.
    std::fs::write(&log, b"ok\r\nbad \xff byte\r\n").unwrap();
    let said = cursio(home, &["server", "logs"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "ok\r\nbad \u{fffd} byte\r\n", ""));

    // A folder where the log is: said as what it is, in the words of `io_words`, with no number of the system.
    std::fs::remove_file(&log).unwrap();
    std::fs::create_dir(&log).unwrap();
    let said = cursio(home, &["server", "logs"]);
    assert_eq!((said.code, said.out.as_str()), (1, ""), "{said:?}");
    assert_eq!(said.err, format!("cursio: cannot read {}: it is a folder, not a file\n", log.display()));
    assert!(!said.err.contains("os error"), "{said:?}");

    // Misuse is 2, with what was wrong.
    let misuse: [&[&str]; 3] = [&["server", "logs", "-n", "many"], &["server", "logs", "extra"], &["server", "logs", "--tail"]];
    for words in misuse {
        let said = cursio(home, words);
        assert_eq!((said.code, said.out.as_str()), (2, ""), "{words:?}: {said:?}");
        assert!(said.err.starts_with("cursio: server logs: "), "{words:?}: {said:?}");
    }
}

#[test]
fn server_logs_follow_goes_on_writing_what_is_added_and_after_a_cut_does_not_write_again_what_it_wrote() {
    let scratch = Scratch::new("verbs-follow");
    let home = scratch.create();
    let log = log_file(home);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, log_lines(1, 200)).unwrap();

    let mut cli = Cli::start(home, &["server", "logs", "-n", "2", "--follow"], None, &[]);
    cli.hears(false, &log_lines(199, 200), Duration::from_secs(60));
    assert_eq!(cli.so_far(), log_lines(199, 200), "the last two lines, and no more");

    let add = |text: &str| {
        let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    };
    add(&log_lines(201, 201));
    cli.hears(false, &log_lines(201, 201), Duration::from_secs(30));
    // The log is cut to its last lines, as `log_tidy` cuts it when a server starts (lines 1 to 100 go), and the server goes on writing: 202 and 203 are new.
    std::fs::write(&log, log_lines(101, 203)).unwrap();
    cli.hears(false, &log_lines(202, 203), Duration::from_secs(30));
    add(&log_lines(204, 204));
    cli.hears(false, &log_lines(204, 204), Duration::from_secs(30));
    // After a few more looks nothing has been written twice, and nothing is out of its order: 199 to 204, once each.
    cli.pump(Duration::from_millis(1200));
    assert_eq!(cli.so_far(), log_lines(199, 204));
}

#[test]
fn server_logs_follow_says_that_the_log_is_empty_and_then_writes_what_comes() {
    let scratch = Scratch::new("verbs-follow-empty");
    let home = scratch.create();
    let log = log_file(home);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "").unwrap();

    let mut cli = Cli::start(home, &["server", "logs", "--follow"], None, &[]);
    cli.hears(true, "the log of the session server is empty: it has written nothing yet", Duration::from_secs(60));
    std::fs::write(&log, "first\n").unwrap();
    cli.hears(false, "first\n", Duration::from_secs(30));
    cli.pump(Duration::from_millis(800));
    assert_eq!(cli.so_far(), "first\n");
}

#[test]
fn server_logs_follow_waits_for_a_log_that_is_not_there_yet_and_writes_it_from_its_first_line() {
    let scratch = Scratch::new("verbs-follow-late");
    let home = scratch.create();
    let log = log_file(home);

    let mut cli = Cli::start(home, &["server", "logs", "--follow"], None, &[]);
    cli.hears(true, &format!("there is no log yet at {}", log.display()), Duration::from_secs(60));
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    std::fs::write(&log, "first\nsecond\n").unwrap();
    cli.hears(false, "first\nsecond\n", Duration::from_secs(30));
    cli.pump(Duration::from_millis(800));
    assert_eq!(cli.so_far(), "first\nsecond\n");
}
