//! The server turning into another build in place (`server_swap`), with real programs in its panes, on a real socket, in a folder of the test's own.
//!
//! A turn puts a program over the running server, so it cannot be made inside the process of a test: the server is THIS test program started again as the session server (`CURSIO_SWAP_TEST_SERVER`), in a home of its own,
//! and its panes run `sh` that count (`trap "" HUP TERM; i=0; while :; do echo $i; ...`), which ignore the signals that would end them, so that a pane that survives a turn does so because the server kept it and not because
//! nothing ended it. The "new build" is a small script that says what a build says to `--resume-formats` and, asked to take a server over, starts this test program again as the server that reads the file of the old one. A window
//! is the wire by hand: it greets, says that it wants to be told of a turn, asks for one and reads what the server says, as the window of Cursio does (`session.rs`; the part that is the window's own, keeping what is typed and
//! asking again, is `session_turn_tests.rs`). Each test is a server of its own and they run one after the other: the counters start a program a hundred times a second.
//!
//! Every program that these tests start is a child of the servers that they start, and is ended with a signal from the test when it ends, whatever way it ends (`Standalone::drop`).

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::io::BufReader;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};

/// Set in the child that is to be the server.
const CHILD: &str = "CURSIO_SWAP_TEST_SERVER";
const CHILD_TEST: &str = "server::swap::real_tests::a_child_is_the_session_server_when_the_test_that_started_it_asks";

/// What a child that is this test program is, when `CURSIO_SWAP_TEST_SERVER` is set: the session server, or (when the words it was started with end in the name of the file that a turn hands over) the server that takes over
/// from one. It does nothing in a plain run of the tests.
#[test]
fn a_child_is_the_session_server_when_the_test_that_started_it_asks() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let ran = match std::env::args().find(|word| word.ends_with(state::FILE)) {
        Some(file) => crate::server::run_daemon_resumed(Path::new(&file)),
        None => crate::server::run_daemon(),
    };
    if let Err(error) = ran {
        eprintln!("cursio: the server of the test ended: {error}");
        std::process::exit(3);
    }
}

/// A pane that counts, for ever, and cannot be ended by a hang-up or a request to end.
const COUNTER: &str = "trap \"\" HUP TERM; i=0; while :; do echo $i; i=$((i+1)); sleep 0.01; done";

/// One turn at a time across these tests: a counter starts a program a hundred times a second.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Polls `look` until it gives something, for `limit` (more on a slow machine), and says what was waited for when it does not.
fn within<T>(limit: Duration, what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + slack_for(limit);
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < until, "waited {limit:?} for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// The processes that have `parent` as their parent: the numbers only, and nothing of what they run.
fn children_of(parent: u32) -> Vec<u32> {
    let Ok(listed) = Command::new("ps").args(["-ax", "-o", "pid=,ppid="]).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid: u32 = words.next()?.parse().ok()?;
            let of: u32 = words.next()?.parse().ok()?;
            (of == parent).then_some(pid)
        })
        .collect()
}

fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

/// A session server that a test started: this test program, in a home of its own. Ended with every program it started when this is dropped, so that a test that fails leaves nothing behind it.
struct Standalone {
    child: Child,
    dir: Scratch,
    socket: PathBuf,
}

impl Standalone {
    /// Starts the server, with `extra` in its environment, and waits until it answers.
    fn start(name: &str, extra: &[(&str, &str)]) -> Standalone {
        let dir = Scratch::for_socket_in(&std::env::temp_dir(), name, "cursio.sock");
        dir.create();
        std::fs::create_dir_all(dir.path().join("home")).unwrap();
        let said = std::fs::File::create(dir.path().join("server.log")).unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", CHILD_TEST, "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .env("CURSIO_HOME", dir.path())
            .env("CURSIO_CONFIG", dir.path().join("config.toml"))
            .env("HOME", dir.path().join("home"))
            .env_remove("CURSIO_SCRIPT")
            .env_remove("CURSIO_PANE")
            .stdin(Stdio::null())
            .stdout(Stdio::from(said.try_clone().unwrap()))
            .stderr(Stdio::from(said));
        for (key, value) in extra {
            command.env(key, value);
        }
        let child = command.spawn().expect("this test program starts again as the server");
        let socket = dir.path().join("cursio.sock");
        let server = Standalone { child, dir, socket };
        within(Duration::from_secs(20), "the server to answer", || Window::join(&server.socket).ok().map(Window::close));
        server
    }

    fn join(&self) -> Window {
        Window::join(&self.socket).expect("the server answers")
    }

    /// What the server wrote to its log.
    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("server.log")).unwrap_or_default()
    }

    /// The handover file that a turn writes, which must be gone whenever a turn is over.
    fn file(&self) -> PathBuf {
        self.dir.path().join(state::FILE)
    }

    /// Waits for the server to have taken over `times` times from another build of itself.
    fn wait_for_takeover(&self, times: usize) {
        within(Duration::from_secs(30), "the new build to take the server over", || (self.log().matches("the server took over from build").count() >= times).then_some(()));
    }

    /// The panes as the server lists them, by their numbers.
    fn panes(&self) -> Vec<wire::PaneInfo> {
        match crate::server::ask_at(&self.socket, Request::List, slack_for(Duration::from_secs(10))) {
            Ok(Some(Reply::Panes(mut panes))) => {
                panes.sort_by_key(|pane| pane.id);
                panes
            }
            other => panic!("the list of panes: {:?}", other.map(|reply| reply.is_some())),
        }
    }

    /// What is on a pane's screen and in its history.
    fn text_of(&self, pane: u32) -> String {
        let mut window = self.join();
        window.send(&Request::Read { pane, lines: 100_000, marked: false });
        let text = window
            .until(Duration::from_secs(10), |frame| match frame {
                wire::Outgoing::Reply(Reply::Text { pane: of, text }) if *of == pane => Some(text.clone()),
                _ => None,
            })
            .expect("the text of the pane");
        window.close();
        text
    }

    /// The numbers that a counter pane has printed so far, in the order that they are in its history.
    fn counted(&self, pane: u32) -> Vec<u64> {
        numbers(&self.text_of(pane))
    }

    /// A program that says what a build says to `--resume-formats` and takes a server over by starting this test program as the server that reads the file.
    fn build_that_says(&self, name: &str, format: u32, wire: u32, version: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        let exe = std::env::current_exe().unwrap();
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--resume-formats) echo '{{\"format\":{format},\"wire\":{wire},\"version\":\"{version}\",\"build\":\"a build of the test\"}}'; exit 0 ;;\n\
             --daemon) [ \"$2\" = --resume ] || exit 9; exec '{exe}' --exact '{CHILD_TEST}' --nocapture --test-threads=1 \"$3\" ;;\nesac\nexit 8\n",
            exe = exe.display()
        );
        {
            let mut file = std::fs::File::create(&path).unwrap();
            file.write_all(script.as_bytes()).unwrap();
            file.sync_all().unwrap();
        }
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// The build that a server of this one turns into.
    fn new_build(&self) -> PathBuf {
        self.build_that_says("cursio-new", FORMAT, wire::VERSION, env!("CARGO_PKG_VERSION"))
    }
}

impl Drop for Standalone {
    fn drop(&mut self) {
        // The programs of the panes first, while the server is still their parent: they ignore the signals that end a program, and nothing else would end them.
        for pid in children_of(self.child.id()) {
            // SAFETY: the process is a program that this test's own server started in a pane, and it is ended with the signal that cannot be ignored.
            unsafe {
                libc::kill(pid as i32, libc::SIGKILL);
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A window as the wire says it: greeted, with what it hears read by a thread of its own. It is what a window of Cursio does of the connection, without the rest of the window.
struct Window {
    out: UnixStream,
    frames: Receiver<wire::Outgoing>,
    server_id: u64,
    pid: u32,
}

impl Window {
    fn join(socket: &Path) -> std::io::Result<Window> {
        let stream = UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(slack_for(Duration::from_secs(10))))?;
        let mut out = stream.try_clone()?;
        out.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false }))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let (server_id, pid) = loop {
            match wire::read_raw(&mut reader)?.into_outgoing()? {
                wire::Outgoing::Reply(Reply::Welcome { server_id, pid, reads, .. }) => {
                    assert!(reads.iter().any(|word| word == wire::READS_UPGRADE), "the server says that it turns: {reads:?}");
                    break (server_id, pid);
                }
                wire::Outgoing::Reply(Reply::Error { message, .. }) => return Err(std::io::Error::other(message)),
                _ => continue,
            }
        };
        stream.set_read_timeout(None)?;
        let (tx, frames) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(raw) = wire::read_raw(&mut reader) {
                let Ok(frame) = raw.into_outgoing() else { break };
                if tx.send(frame).is_err() {
                    break;
                }
            }
        });
        Ok(Window { out, frames, server_id, pid })
    }

    fn send(&mut self, request: &Request) {
        self.out.write_all(&wire::control(request)).expect("the request is said");
    }

    /// Says what a window of the new build says: that it wants to be told of a turn, and asks for one into `binary`.
    fn ask(&mut self, binary: &Path) {
        self.send(&Request::UpgradeNews);
        self.send(&Request::Upgrade { binary: binary.to_string_lossy().into_owned() });
    }

    /// Reads what the server says until `pick` takes a frame, for `limit` (more on a slow machine).
    fn until<T>(&self, limit: Duration, mut pick: impl FnMut(&wire::Outgoing) -> Option<T>) -> Option<T> {
        let until = Instant::now() + slack_for(limit);
        loop {
            let left = until.checked_duration_since(Instant::now())?;
            match self.frames.recv_timeout(left) {
                Ok(frame) => {
                    if let Some(found) = pick(&frame) {
                        return Some(found);
                    }
                }
                Err(_) => return None,
            }
        }
    }

    /// What the server says of a turn: the next word of it.
    fn swap_news(&self, limit: Duration) -> Option<SwapNews> {
        self.until(limit, |frame| match frame {
            wire::Outgoing::Reply(Reply::Swap(news)) => Some(news.clone()),
            _ => None,
        })
    }

    /// Whether the connection ends within `limit`: the server that is put over by another program ends every one it has.
    fn ends_within(&self, limit: Duration) -> bool {
        let until = Instant::now() + slack_for(limit);
        loop {
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                return false;
            };
            match self.frames.recv_timeout(left) {
                Err(RecvTimeoutError::Disconnected) => return true,
                Err(RecvTimeoutError::Timeout) => return false,
                Ok(_) => {}
            }
        }
    }

    /// Hangs up, as a window that is closed does.
    fn close(self) {
        let _ = self.out.shutdown(std::net::Shutdown::Both);
    }

    /// Starts a pane that runs `script`, as a window starts one.
    fn spawn(&mut self, pane: u32, script: &str, cols: u16, rows: u16) {
        self.send(&Request::Spawn(wire::Spawn {
            pane,
            cols,
            rows,
            cell_w: 8,
            cell_h: 16,
            cwd: Some(std::env::temp_dir().to_string_lossy().into_owned()),
            input: None,
            scrollback: 10_000,
            history_at_once: false,
            shell_integration: false,
            tsp: false,
            revive: None,
            parent_pane: None,
            program: Some(vec!["/bin/sh".to_string(), "-c".to_string(), script.to_string()]),
        }));
    }

    fn attach(&mut self, pane: u32) {
        self.send(&Request::Attach { pane, cols: 0, rows: 0, cell_w: 0, cell_h: 0 });
    }
}

/// A window of the server again after a turn: the server is looked for as a window looks for it, until it is there.
fn rejoin(server: &Standalone) -> Window {
    within(Duration::from_secs(20), "the window to find the server again", || Window::join(&server.socket).ok())
}

/// The whole numbers on the lines of a text, in order.
fn numbers(text: &str) -> Vec<u64> {
    text.lines().filter_map(|line| line.trim().parse().ok()).collect()
}

/// That a counter's lines are one run with no number missing and none twice, and how many there are. The last may be one that was being written as the screen was read.
fn one_run(numbers: &[u64], what: &str) -> usize {
    assert!(numbers.len() >= 2, "{what}: nothing was counted: {numbers:?}");
    for pair in numbers[..numbers.len() - 1].windows(2) {
        assert_eq!(pair[1], pair[0] + 1, "{what}: {} comes after {}: a number was lost or said twice", pair[1], pair[0]);
    }
    numbers.len()
}

/// Starts `count` counters in `window` and waits until each has counted `up_to`.
fn start_counters(server: &Standalone, window: &mut Window, count: u32, up_to: u64) {
    for pane in 1..=count {
        let (cols, rows) = if pane == 2 { (100, 30) } else { (80, 24) };
        window.spawn(pane, COUNTER, cols, rows);
    }
    within(Duration::from_secs(20), "the panes to be there", || (server.panes().len() == count as usize).then_some(()));
    for pane in 1..=count {
        within(Duration::from_secs(30), "a counter to count", || server.counted(pane).last().is_some_and(|last| *last >= up_to).then_some(()));
    }
}

/// What a pane of the list is, as far as a turn must keep it.
fn kept_of(info: &wire::PaneInfo) -> (u32, u32, u16, u16, usize, Option<String>, Option<String>) {
    (info.id, info.pid, info.cols, info.rows, info.scrollback, info.cwd.clone(), info.title.clone())
}

/// That each counter has the history it had (but for the last number, which was being written), goes on from where it was, and has counted on since: its program is the same one, and nothing of its output is lost or said twice.
fn counters_went_on(server: &Standalone, before: &[(u32, Vec<u64>)], what: &str) {
    for (pane, was) in before {
        let was_run = one_run(was, &format!("{what}: pane {pane} before"));
        let grown = within(Duration::from_secs(20), "the counter to count on", || {
            let now = server.counted(*pane);
            (now.len() > was_run + 20).then_some(now)
        });
        one_run(&grown, &format!("{what}: pane {pane} after"));
        assert_eq!(grown[..was_run - 1], was[..was_run - 1], "{what}: pane {pane} has the history that it had");
    }
}

#[test]
fn three_counters_go_on_through_two_turns_with_their_programs_their_screens_and_their_sizes() {
    let _one = one_at_a_time();
    let mut server = Standalone::start("swap-three", &[]);
    let mut window = server.join();
    let (server_id, server_pid) = (window.server_id, window.pid);
    assert_eq!(server_pid, server.child.id());
    start_counters(&server, &mut window, 3, 30);
    let listed = server.panes();
    assert_eq!(listed.len(), 3);
    assert_eq!((listed[1].cols, listed[1].rows), (100, 30), "one of the panes is of another size than the rest");
    let before: Vec<(u32, Vec<u64>)> = (1..=3).map(|pane| (pane, server.counted(pane))).collect();

    for turn in 1..=2 {
        window.ask(&server.new_build());
        assert_eq!(window.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins), "turn {turn}: the server says that it begins");
        let begun = Instant::now();
        assert!(window.ends_within(Duration::from_secs(20)), "turn {turn}: the connection ends when the program is put over the server");
        server.wait_for_takeover(turn);
        window = rejoin(&server);
        let found_again = begun.elapsed();
        eprintln!("turn {turn}: the server was found again {found_again:?} after it said that it begins");
        assert!(found_again < slack_for(Duration::from_secs(10)), "turn {turn}: found again after {found_again:?}");
        assert_eq!((window.server_id, window.pid), (server_id, server_pid), "turn {turn}: the same server, by its number and its process");
        assert_eq!(server.child.id(), window.pid);
        assert!(!server.file().exists(), "turn {turn}: the file that was handed over is taken away");

        let now = server.panes();
        assert_eq!(now.iter().map(kept_of).collect::<Vec<_>>(), listed.iter().map(kept_of).collect::<Vec<_>>(), "turn {turn}: every pane is what it was: the same program, size, folder and title");
        assert!(now.iter().all(|pane| pane.exited.is_none() && alive(pane.pid)), "turn {turn}: no program ended");
        let log = server.log();
        assert!(log.contains("with 3 panes"), "{log}");
        counters_went_on(&server, &before, &format!("turn {turn}"));
    }

    // What the person asks of the server after an update still works: End all panes ends the server and every program in a pane, though the server is a program that took over and the programs are ones that it did not start.
    let pids: Vec<u32> = server.panes().iter().map(|pane| pane.pid).collect();
    window.send(&Request::Shutdown);
    within(Duration::from_secs(40), "the server to end when it is asked to", || server.child.try_wait().ok().flatten());
    within(Duration::from_secs(20), "the programs of the panes to end", || pids.iter().all(|pid| !alive(*pid)).then_some(()));
}

#[test]
fn a_turn_that_cannot_run_the_new_program_leaves_the_server_serving_and_loses_no_pane() {
    let _one = one_at_a_time();
    let server = Standalone::start("swap-exec-fails", &[("CURSIO_SWAP_TEST_EXEC_FAILS", "1")]);
    let mut window = server.join();
    start_counters(&server, &mut window, 2, 30);
    let listed = server.panes();
    let before: Vec<(u32, Vec<u64>)> = (1..=2).map(|pane| (pane, server.counted(pane))).collect();

    for round in 1..=2 {
        window.ask(&server.new_build());
        assert_eq!(window.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins), "round {round}");
        match window.swap_news(Duration::from_secs(20)) {
            Some(SwapNews::Off(why)) => assert!(why.contains("could not be run"), "round {round}: {why}"),
            other => panic!("round {round}: the server says why it did not turn: {other:?}"),
        }
        // It serves on the same connection, as it was: nothing ended, nothing was handed over.
        window.send(&Request::List);
        let panes = window
            .until(Duration::from_secs(10), |frame| match frame {
                wire::Outgoing::Reply(Reply::Panes(panes)) => Some(panes.clone()),
                _ => None,
            })
            .expect("the server answers after a turn that did not happen");
        assert_eq!(panes.iter().map(kept_of).collect::<Vec<_>>(), listed.iter().map(kept_of).collect::<Vec<_>>(), "round {round}");
        assert!(!server.file().exists(), "round {round}: the file of the turn that did not happen is taken away");
    }
    assert!(server.log().contains("did not turn into the new build"));
    assert!(!server.log().contains("the server took over"));
    counters_went_on(&server, &before, "after the turns that did not happen");
}

#[test]
fn a_program_that_cannot_be_put_over_the_server_is_refused_before_anything_is_touched() {
    let _one = one_at_a_time();
    let server = Standalone::start("swap-refused", &[]);
    let mut window = server.join();
    start_counters(&server, &mut window, 1, 30);
    let listed = server.panes();
    let before = vec![(1, server.counted(1))];
    window.send(&Request::UpgradeNews);

    let other_layout = server.build_that_says("other-layout", FORMAT + 1, wire::VERSION, env!("CARGO_PKG_VERSION"));
    let other_wire = server.build_that_says("other-wire", FORMAT, wire::VERSION + 1, env!("CARGO_PKG_VERSION"));
    let older = server.build_that_says("older", FORMAT, wire::VERSION, "0.0.1");
    let refused: Vec<(String, &str)> = vec![
        ("cursio".to_string(), "not whole"),
        ("/nowhere/cursio".to_string(), "cannot be looked at"),
        ("/bin/ls".to_string(), "does not know how to take over"),
        (other_layout.to_string_lossy().into_owned(), "layout"),
        (other_wire.to_string_lossy().into_owned(), "speaks version"),
        (older.to_string_lossy().into_owned(), "older than this server"),
    ];
    for (binary, said) in refused {
        window.send(&Request::Upgrade { binary: binary.clone() });
        match window.swap_news(Duration::from_secs(20)) {
            Some(SwapNews::Off(why)) => assert!(why.contains(said), "{binary}: {why}"),
            other => panic!("{binary}: a refusal was told, and no turn begins: {other:?}"),
        }
    }
    // Nothing was begun, so nothing was held: the server is the one it was, and so is every pane.
    assert!(server.log().matches("did not turn into the new build").count() >= 6);
    assert!(!server.log().contains("the server took over"));
    assert_eq!(server.panes().iter().map(kept_of).collect::<Vec<_>>(), listed.iter().map(kept_of).collect::<Vec<_>>());
    counters_went_on(&server, &before, "after the refusals");
}

#[test]
fn two_windows_that_look_at_one_pane_both_find_it_again_and_are_both_told() {
    let _one = one_at_a_time();
    let server = Standalone::start("swap-two-windows", &[]);
    let mut first = server.join();
    start_counters(&server, &mut first, 1, 30);
    let mut second = server.join();
    first.attach(1);
    second.attach(1);
    second.send(&Request::UpgradeNews);
    assert!(
        second.until(Duration::from_secs(10), |frame| matches!(frame, wire::Outgoing::Snapshot { pane: 1, .. } | wire::Outgoing::Output { pane: 1, .. }).then_some(())).is_some(),
        "the second window is shown the pane"
    );
    let before = vec![(1, server.counted(1))];

    first.ask(&server.new_build());
    assert_eq!(first.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins));
    assert_eq!(second.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins), "a window that said that it wants to be told is told, though it did not ask");
    assert!(first.ends_within(Duration::from_secs(20)) && second.ends_within(Duration::from_secs(20)), "both connections end");
    server.wait_for_takeover(1);

    let mut first = rejoin(&server);
    let mut second = rejoin(&server);
    assert_eq!(first.server_id, second.server_id);
    first.attach(1);
    second.attach(1);
    for (name, window) in [("first", &first), ("second", &second)] {
        let shown = window.until(Duration::from_secs(10), |frame| match frame {
            wire::Outgoing::Snapshot { pane: 1, .. } | wire::Outgoing::Output { pane: 1, .. } => Some(()),
            _ => None,
        });
        assert!(shown.is_some(), "the {name} window is shown the pane again");
    }
    counters_went_on(&server, &before, "two windows");
}

#[test]
fn a_program_that_ends_while_the_server_turns_is_told_to_the_windows_with_how_it_ended() {
    let _one = one_at_a_time();
    let server = Standalone::start("swap-ends", &[]);
    let mut window = server.join();
    // Programs that end a little after they start, so that some end before the server says that it begins, some while it waits for the windows, some when it is still and some as the program is put over it.
    let delays = ["0.05", "0.2", "0.35", "0.5", "0.65", "0.9"];
    for (at, delay) in delays.iter().enumerate() {
        window.spawn(at as u32 + 1, &format!("sleep {delay}; exit {}", 11 + at), 80, 24);
    }
    window.spawn(9, COUNTER, 80, 24);
    within(Duration::from_secs(20), "the panes to be there", || (server.panes().len() == 7).then_some(()));
    window.ask(&server.new_build());
    assert_eq!(window.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins));
    assert!(window.ends_within(Duration::from_secs(20)));
    server.wait_for_takeover(1);
    let window = rejoin(&server);
    for (at, _) in delays.iter().enumerate() {
        let pane = at as u32 + 1;
        let code = within(Duration::from_secs(20), "a program that ended to be told as ended", || server.panes().iter().find(|info| info.id == pane).and_then(|info| info.exited));
        assert_eq!(code, 11 + at as i32, "pane {pane} ended with its own number, whichever side of the turn it ended on");
    }
    let panes = server.panes();
    assert_eq!(panes.len(), 7, "no pane is lost and none is made twice");
    assert!(panes.iter().find(|info| info.id == 9).is_some_and(|info| info.exited.is_none() && alive(info.pid)), "the counter goes on");
    drop(window);
}

#[test]
fn a_window_that_closes_while_the_server_turns_does_not_stop_it() {
    let _one = one_at_a_time();
    let server = Standalone::start("swap-closes", &[]);
    let mut asker = server.join();
    start_counters(&server, &mut asker, 1, 30);
    let mut closer = server.join();
    closer.send(&Request::UpgradeNews);
    closer.attach(1);
    let before = vec![(1, server.counted(1))];

    asker.ask(&server.new_build());
    assert_eq!(closer.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins));
    // It hangs up in the middle of it, with what it said last unread.
    closer.close();
    assert_eq!(asker.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins));
    assert!(asker.ends_within(Duration::from_secs(20)));
    server.wait_for_takeover(1);
    let window = rejoin(&server);
    assert_eq!(window.pid, server.child.id());
    counters_went_on(&server, &before, "a window closed");
    // And a window that asks while another's turn is going on is told that it begins, and is found by the server again as any other.
    drop(window);
}

#[test]
fn a_second_ask_while_a_turn_is_going_on_is_told_that_it_begins_and_makes_no_second_turn() {
    let _one = one_at_a_time();
    let server = Standalone::start("swap-two-asks", &[]);
    let mut first = server.join();
    start_counters(&server, &mut first, 1, 30);
    let mut second = server.join();
    let before = vec![(1, server.counted(1))];
    let binary = server.new_build();
    first.ask(&binary);
    second.ask(&binary);
    assert_eq!(first.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins));
    assert_eq!(second.swap_news(Duration::from_secs(10)), Some(SwapNews::Begins));
    assert!(first.ends_within(Duration::from_secs(20)) && second.ends_within(Duration::from_secs(20)));
    server.wait_for_takeover(1);
    let again = rejoin(&server);
    assert_eq!(server.log().matches("the server took over from build").count(), 1, "one turn, though it was asked for twice");
    counters_went_on(&server, &before, "two asks");
    drop(again);
}
