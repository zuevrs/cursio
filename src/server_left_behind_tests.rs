//! What a pane leaves of its programs, and of what they started, when the pane is closed, the window hangs up, the server is asked to end and the server is killed.
//!
//! The server is THIS test program started again as the session server (`CURSIO_LEFT_BEHIND_SERVER`), in a home of its own, on a real socket, and every pane runs a stand-in of the
//! test's own (`sh` and `perl`, never an agent): one that ignores the hang-up and the request to end, one that has started a program in its group, in a group of its own, in a session of its own,
//! one that prints for ever, one that reads for ever, one that ends at once with 127, and one that prints a line of a hundred megabytes. The test looks from outside, at the numbers
//! that the stand-ins wrote of themselves, and says what is there a while after (`left`): a program that is gone, one that is still running, and one that ended and was never waited for.

use super::*;
use crate::os_process::Pid;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};

/// Set in the child that is to be the server.
const CHILD: &str = "CURSIO_LEFT_BEHIND_SERVER";
const CHILD_TEST: &str = "server::left_behind_tests::a_child_is_the_session_server_when_the_test_that_started_it_asks";

/// What a child that is this test program is, when `CURSIO_LEFT_BEHIND_SERVER` is set: the session server. It does nothing in a plain run of the tests.
#[test]
fn a_child_is_the_session_server_when_the_test_that_started_it_asks() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    if let Err(error) = crate::server::run_daemon() {
        eprintln!("cursio: the server of the test ended: {error}");
        std::process::exit(3);
    }
}

/// A stand-in: what a pane runs (`@D` is the folder where it writes the numbers of its programs, one file for each) and which of those files say that it is up.
struct Shape {
    name: &'static str,
    /// The program and its words, where the pane is to run one that is no `sh -c` of `script`.
    program: &'static [&'static str],
    script: &'static str,
    /// What is typed into the pane once it is up, a line at a time (a shell that is run by hand).
    says: &'static [&'static str],
    /// The files that must be there, with a number in them, before the stand-in is up.
    up: &'static [&'static str],
}

impl Shape {
    /// A stand-in that is a script of `sh`.
    const fn script(name: &'static str, script: &'static str, up: &'static [&'static str]) -> Shape {
        Shape { name, program: &[], script, says: &[], up }
    }

    /// A shell that a person would run, to which the lines of `says` are typed.
    const fn typed(name: &'static str, says: &'static [&'static str], up: &'static [&'static str]) -> Shape {
        Shape { name, program: &["/bin/zsh", "-f", "-i"], script: "", says, up }
    }
}

/// The stand-ins. Each says its own number in `leader` and the number of what it started in `kid`.
const SHAPES: &[Shape] = &[
    // Ignores what would end it: only the kill does.
    Shape::script("ignores_hup_term", "trap '' HUP TERM INT; echo $$ > @D/leader; while :; do sleep 0.2; done", &["leader"]),
    // A program that it started, in its own group (the shell does not make groups).
    Shape::script("kid_in_group", "echo $$ > @D/leader; sleep 600 & echo $! > @D/kid; wait", &["leader", "kid"]),
    // The same, with a leader that ignores what would end it, and a kid that has inherited that.
    Shape::script("kid_in_group_ignoring", "trap '' HUP TERM INT; echo $$ > @D/leader; sleep 600 & echo $! > @D/kid; while :; do wait; done", &["leader", "kid"]),
    // A program that left the group of its leader and stayed in its session, as a job of a shell with job control is.
    Shape::script(
        "kid_in_other_group",
        "echo $$ > @D/leader; perl -e 'setpgrp(0,0); open(F, \">@D/kid\") or die; print F $$; close F; exec \"sleep\", \"600\"' & wait",
        &["leader", "kid"],
    ),
    // A program that left the session too: a daemon.
    Shape::script(
        "kid_in_other_session",
        "echo $$ > @D/leader; perl -MPOSIX -e 'fork and exit; POSIX::setsid(); open(F, \">@D/kid\") or die; print F $$; close F; exec \"sleep\", \"600\"'; wait",
        &["leader", "kid"],
    ),
    // Prints as fast as it can, for ever, with nobody reading the pane.
    Shape::script("endless_output", "echo $$ > @D/leader; while :; do echo xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx; done", &["leader"]),
    // Reads its input for ever.
    Shape::script("reads_for_ever", "echo $$ > @D/leader; exec cat", &["leader"]),
    // Ends at once, with 127, as a program that is not found does.
    Shape::script("ends_with_127", "echo $$ > @D/leader; exit 127", &["leader"]),
    // One line of a hundred megabytes, and then waits.
    Shape::script("line_of_100mb", "echo $$ > @D/leader; head -c 104857600 /dev/zero | tr '\\0' x; echo; sleep 600", &["leader"]),
    // What a person does in a shell that has job control: a job in a group of its own, in the shell's session; and a job that says it ignores the hang-up.
    Shape::typed("shell_with_a_job", &["echo $$ > @D/leader", "sleep 601 & echo $! > @D/kid"], &["leader", "kid"]),
    Shape::typed("shell_with_a_job_that_ignores_hup", &["echo $$ > @D/leader", "nohup sleep 602 > /dev/null 2>&1 & echo $! > @D/kid"], &["leader", "kid"]),
];

/// What the system says of a program that a stand-in wrote the number of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Not in the system's list any more.
    Gone,
    /// It has ended and the program that started it has not waited for it.
    Zombie,
    /// Running.
    Alive,
}

fn state_of(pid: Pid) -> State {
    if crate::procinfo::is_zombie(pid) {
        State::Zombie
    } else if crate::os_process::exists(pid) {
        State::Alive
    } else {
        State::Gone
    }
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

/// The program that a stand-in wrote the number of: the number, and the second that it began in, which says that the number is still its own when it is ended.
#[derive(Clone, Copy, Debug)]
struct Program {
    pid: Pid,
    began: Option<u64>,
}

impl Program {
    fn of(pid: Pid) -> Program {
        Program { pid, began: crate::procinfo::started_secs(pid) }
    }

    /// Whether the number still names the program that it was.
    fn is_the_same(&self) -> bool {
        crate::procinfo::started_secs(self.pid) == self.began && self.began.is_some()
    }
}

/// A session server that a test started, with the stand-ins that its panes run. Ended with every program that the stand-ins wrote down when this is dropped, so that a test that
/// fails leaves nothing behind it.
struct Run {
    server: Child,
    dir: Scratch,
    socket: PathBuf,
    /// Every program that a stand-in wrote the number of.
    known: Mutex<Vec<Program>>,
}

impl Run {
    /// Starts the server, with `extra` in its environment, and waits until it answers.
    fn start(name: &str, extra: &[(&str, &str)]) -> Run {
        let dir = Scratch::for_socket_in(&std::env::temp_dir(), name, "cursio.sock");
        dir.create();
        std::fs::create_dir_all(dir.path().join("home")).unwrap();
        Run::start_in(dir, extra)
    }

    /// The same in a folder that is there (a second server in the home of the first).
    fn start_in(dir: Scratch, extra: &[(&str, &str)]) -> Run {
        let said = std::fs::OpenOptions::new().create(true).append(true).open(dir.path().join("server.log")).unwrap();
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
        let server = command.spawn().expect("this test program starts again as the server");
        let socket = dir.path().join("cursio.sock");
        let run = Run { server, dir, socket, known: Mutex::new(Vec::new()) };
        within(Duration::from_secs(30), "the server to answer", || Window::join(&run.socket).ok().map(Window::close));
        run
    }

    fn numbers_folder(&self, shape: &str, round: usize) -> PathBuf {
        let folder = self.dir.path().join("numbers").join(format!("{shape}-{round}"));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The number that a stand-in wrote in `file` of its folder, once it has.
    fn number_in(&self, folder: &Path, file: &str) -> Option<Program> {
        let text = std::fs::read_to_string(folder.join(file)).ok()?;
        let pid: Pid = text.trim().parse().ok()?;
        let program = Program::of(pid);
        lock(&self.known).push(program);
        Some(program)
    }

    /// The panes as the server lists them.
    fn panes(&self) -> Vec<wire::PaneInfo> {
        match crate::server::ask_at(&self.socket, Request::List, slack_for(Duration::from_secs(10))) {
            Ok(Some(Reply::Panes(panes))) => panes,
            other => panic!("the list of panes: {:?}", other.map(|reply| reply.is_some())),
        }
    }

    fn server_number(&self) -> u32 {
        self.server.id()
    }

    /// Starts a pane that runs `shape` in a folder of numbers of its own, and waits until the stand-in is up: the folder and the numbers of what it wrote.
    fn start_shape(&self, window: &mut Window, pane: u32, shape: &Shape, round: usize) -> Started {
        let folder = self.numbers_folder(shape.name, round);
        let place = |text: &str| text.replace("@D", &folder.to_string_lossy());
        if shape.program.is_empty() {
            window.spawn(pane, vec!["/bin/sh".to_string(), "-c".to_string(), place(shape.script)]);
        } else {
            window.spawn(pane, shape.program.iter().map(|word| (*word).to_string()).collect());
            for line in shape.says {
                window.say(pane, &place(line));
            }
        }
        let mut programs = Vec::new();
        for file in shape.up {
            if shape.program.is_empty() {
                let program = within(Duration::from_secs(20), &format!("{} to write its {file}", shape.name), || self.number_in(&folder, file));
                programs.push(((*file).to_string(), program));
            } else {
                // A shell that is typed to is up when it has run what it was told: one that has not is said so, and is looked at for what it did write.
                let deadline = Instant::now() + slack_for(Duration::from_secs(20));
                let found = loop {
                    if let Some(program) = self.number_in(&folder, file) {
                        break Some(program);
                    }
                    if Instant::now() >= deadline {
                        break None;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                };
                match found {
                    Some(program) => programs.push(((*file).to_string(), program)),
                    None => eprintln!("NOT_UP\t{}\t{file}", shape.name),
                }
            }
        }
        Started { shape: shape.name, pane, programs }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        // What the stand-ins started, first, while the numbers are known: only a number that is still the program that wrote it is ended, and with the signal that cannot be ignored.
        for program in lock(&self.known).iter() {
            if program.is_the_same() {
                // SAFETY: the number is a stand-in of this test that is still there; its own group is ended with it.
                unsafe {
                    libc::kill(program.pid, libc::SIGKILL);
                }
            }
        }
        // Every program that runs under the server, in the panes of it that were not told of.
        for pid in crate::procinfo::child_tree(self.server.id() as Pid) {
            // SAFETY: a program that this test's own server started in a pane.
            unsafe {
                libc::kill(pid as Pid, libc::SIGKILL);
            }
        }
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

/// A stand-in that is up.
struct Started {
    shape: &'static str,
    pane: u32,
    programs: Vec<(String, Program)>,
}

impl Started {
    fn program(&self, role: &str) -> Option<Program> {
        self.programs.iter().find(|(name, _)| name == role).map(|(_, program)| *program)
    }
}

/// A window as the wire says it: greeted, with what it hears read by a thread of its own.
struct Window {
    out: UnixStream,
    frames: Receiver<wire::Outgoing>,
}

impl Window {
    fn join(socket: &Path) -> std::io::Result<Window> {
        Window::greet(socket, true)
    }

    /// A window that is greeted and then reads nothing more: one whose thread that draws is stuck, with the connection open.
    fn join_without_reading(socket: &Path) -> std::io::Result<Window> {
        Window::greet(socket, false)
    }

    fn greet(socket: &Path, reads: bool) -> std::io::Result<Window> {
        let stream = UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(slack_for(Duration::from_secs(10))))?;
        let mut out = stream.try_clone()?;
        out.write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false }))?;
        let mut reader = BufReader::new(stream.try_clone()?);
        loop {
            match wire::read_raw(&mut reader)?.into_outgoing()? {
                wire::Outgoing::Reply(Reply::Welcome { .. }) => break,
                wire::Outgoing::Reply(Reply::Error { message, .. }) => return Err(std::io::Error::other(message)),
                _ => continue,
            }
        }
        stream.set_read_timeout(None)?;
        let (tx, frames) = mpsc::channel();
        if reads {
            std::thread::spawn(move || {
                while let Ok(raw) = wire::read_raw(&mut reader) {
                    let Ok(frame) = raw.into_outgoing() else { break };
                    if tx.send(frame).is_err() {
                        break;
                    }
                }
            });
        }
        Ok(Window { out, frames })
    }

    fn send(&mut self, request: &Request) {
        self.out.write_all(&wire::control(request)).expect("the request is said");
    }

    /// Hangs up, as a window that is closed does.
    fn close(self) {
        let _ = self.out.shutdown(std::net::Shutdown::Both);
    }

    /// What a pane shows now, as text: asked for as a window asks, and waited for up to `limit`.
    fn screen_of(&mut self, pane: u32, limit: Duration) -> Option<String> {
        while self.frames.try_recv().is_ok() {}
        self.send(&Request::Read { pane, lines: 0, marked: false });
        let until = Instant::now() + limit;
        loop {
            let left = until.checked_duration_since(Instant::now())?;
            match self.frames.recv_timeout(left).ok()? {
                wire::Outgoing::Reply(Reply::Text { pane: of, text }) if of == pane => return Some(text),
                _ => continue,
            }
        }
    }

    /// Starts a pane that runs the program `words`, as a window starts one.
    fn spawn(&mut self, pane: u32, words: Vec<String>) {
        self.send(&Request::Spawn(wire::Spawn {
            pane,
            cols: 100,
            rows: 30,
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
            program: Some(words),
        }));
    }

    /// Types a line into a pane, as a person does: the line and Return.
    fn say(&mut self, pane: u32, text: &str) {
        self.send(&Request::Say { pane, text: text.to_string(), enter: true, from: None, when_idle: false, force: true });
    }
}

/// One program of a stand-in after an end was asked: its part, what the system says of it last, and how long it took to be gone (none when it was not).
type Seen = (String, State, Option<Duration>);

/// How the stand-ins are after an end was asked: for each, the state of each program that it wrote the number of, once all of them are gone or `limit` (more on a slow machine) is over,
/// and when each was first seen gone.
fn left(started: &[Started], limit: Duration) -> Vec<(&'static str, Vec<Seen>)> {
    let began = Instant::now();
    let until = began + slack_for(limit);
    let mut gone: Vec<Vec<Option<Duration>>> = started.iter().map(|one| vec![None; one.programs.len()]).collect();
    loop {
        let mut now = Vec::new();
        for (at, one) in started.iter().enumerate() {
            let mut seen = Vec::new();
            for (place, (role, program)) in one.programs.iter().enumerate() {
                let state = if program.is_the_same() { state_of(program.pid) } else { State::Gone };
                if state == State::Gone && gone[at][place].is_none() {
                    gone[at][place] = Some(began.elapsed());
                }
                seen.push((role.clone(), state, gone[at][place]));
            }
            now.push((one.shape, seen));
        }
        let all_gone = now.iter().all(|(_, seen)| seen.iter().all(|(_, state, _)| *state == State::Gone));
        if all_gone || Instant::now() >= until {
            return now;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// The lines that say what is left, one for each program of each stand-in: `LEFT action shape role state gone-after`.
fn say(action: &str, left: &[(&'static str, Vec<Seen>)]) {
    for (shape, seen) in left {
        for (role, state, gone) in seen {
            let after = gone.map_or_else(|| "-".to_string(), |took| format!("{}ms", took.as_millis()));
            eprintln!("LEFT\t{action}\t{shape}\t{role}\t{state:?}\t{after}");
        }
    }
}

/// How many programs that the server started are zombies: ended, and not waited for.
fn zombies_of(parent: u32) -> usize {
    crate::procinfo::children_of(parent as Pid).into_iter().filter(|pid| crate::procinfo::is_zombie(*pid)).count()
}

/// The folders that the numbers are in, to read from, for a count: every program that a stand-in wrote is a number.
fn all_started(run: &Run, window: &mut Window, round: usize) -> Vec<Started> {
    SHAPES.iter().enumerate().map(|(at, shape)| run.start_shape(window, 100 + at as u32 + 10 * round as u32, shape, round)).collect()
}

#[test]
fn every_stand_in_is_up_in_its_pane_and_what_the_panes_list_says_of_them() {
    let run = Run::start("left-up", &[]);
    let mut window = Window::join(&run.socket).expect("the server answers");
    let started = all_started(&run, &mut window, 0);
    let panes = run.panes();
    for one in &started {
        let listed = panes.iter().find(|info| info.id == one.pane).unwrap_or_else(|| panic!("the pane of {} is listed", one.shape));
        eprintln!("UP\t{}\tpane={}\tpid={}\tleader={:?}", one.shape, one.pane, listed.pid, one.program("leader").map(|program| program.pid));
        if shape_named(one.shape).program.is_empty() {
            assert_eq!(Some(listed.pid as Pid), one.program("leader").map(|program| program.pid), "{}: the pane's program is the stand-in's leader", one.shape);
        }
    }
    window.close();
}

#[test]
fn what_a_closed_pane_leaves_of_its_programs() {
    let run = Run::start("left-close", &[]);
    let mut window = Window::join(&run.socket).expect("the server answers");
    let started = all_started(&run, &mut window, 0);
    // The stand-in that ends at once has ended, and its pane stays until it is closed.
    let began = Instant::now();
    for one in &started {
        window.send(&Request::Close { pane: one.pane });
    }
    let after = left(&started, Duration::from_secs(20));
    eprintln!("CLOSE_TOOK\t{:?}", began.elapsed());
    say("close", &after);
    eprintln!("ZOMBIES_OF_SERVER\t{}", zombies_of(run.server_number()));
    window.close();
}

#[test]
fn what_a_server_that_is_asked_to_end_leaves_of_its_programs() {
    let mut run = Run::start("left-quit", &[]);
    let mut window = Window::join(&run.socket).expect("the server answers");
    let started = all_started(&run, &mut window, 0);
    let began = Instant::now();
    window.send(&Request::Shutdown);
    within(Duration::from_secs(30), "the server to be gone", || run.server.try_wait().ok().flatten());
    eprintln!("QUIT_SERVER_TOOK\t{:?}", began.elapsed());
    let after = left(&started, Duration::from_secs(20));
    say("quit", &after);
}

#[test]
fn what_a_server_that_is_killed_leaves_of_its_programs() {
    let mut run = Run::start("left-kill", &[]);
    let mut window = Window::join(&run.socket).expect("the server answers");
    let started = all_started(&run, &mut window, 0);
    let _ = run.server.kill();
    let _ = run.server.wait();
    let after = left(&started, Duration::from_secs(20));
    say("kill9", &after);
}

#[test]
fn what_a_window_that_goes_leaves_of_the_panes_it_made() {
    let run = Run::start("left-window", &[]);
    let mut window = Window::join(&run.socket).expect("the server answers");
    let started = all_started(&run, &mut window, 0);
    window.close();
    // The panes are the server's, not the window's: they run on, and a window that comes later finds them.
    std::thread::sleep(slack_for(Duration::from_millis(1500)));
    let still = left(&started, Duration::from_millis(100));
    say("window_gone", &still);
    let panes = run.panes();
    let listed = started.iter().filter(|one| panes.iter().any(|info| info.id == one.pane)).count();
    eprintln!("WINDOW_GONE_PANES\tlisted={listed}\tof={}", started.len());
    assert_eq!(listed, started.len(), "every pane is still the server's when its window has gone");
    // Closed by a window that came later, they are ended as they are by the one that made them.
    let mut later = Window::join(&run.socket).expect("the server answers a window that comes later");
    for one in &started {
        later.send(&Request::Close { pane: one.pane });
    }
    let after = left(&started, Duration::from_secs(10));
    say("window_gone_then_close", &after);
}

/// The memory, files, threads and programs of a server, as the system counts them from outside.
#[derive(Debug, Clone, Copy)]
struct Numbers {
    files: usize,
    threads: usize,
    /// The programs that it started and has not let go of.
    children: usize,
    /// Of those, the ones that ended and were not waited for.
    zombies: usize,
    resident_mb: u64,
}

fn numbers_of(server: u32) -> Numbers {
    let (files, threads) = crate::testkit::process_counts::counts_of(server);
    let children = crate::procinfo::children_of(server as Pid);
    let zombies = children.iter().filter(|pid| crate::procinfo::is_zombie(**pid)).count();
    Numbers { files, threads, children: children.len(), zombies, resident_mb: crate::testkit::process_counts::resident_of(server) / (1024 * 1024) }
}

fn shape_named(name: &str) -> &'static Shape {
    SHAPES.iter().find(|shape| shape.name == name).unwrap_or_else(|| panic!("a stand-in named {name}"))
}

/// The stand-ins of a round of the churn: each of them is ended by the hang-up and the kill that a close gives.
const CHURN: [&str; 4] = ["kid_in_group", "reads_for_ever", "ends_with_127", "endless_output"];

#[test]
fn a_hundred_rounds_of_panes_leave_the_server_as_it_was() {
    let run = Run::start("left-churn", &[]);
    let mut window = Window::join(&run.socket).expect("the server answers");
    let began = Instant::now();
    let mut worst = Duration::ZERO;
    let mut before = None;
    let mut exited_and_open = Numbers { files: 0, threads: 0, children: 0, zombies: 0, resident_mb: 0 };
    for round in 0..100_usize {
        let mut names: Vec<&str> = CHURN.to_vec();
        if round % 25 == 24 {
            names.push("ignores_hup_term");
        }
        if round == 40 || round == 80 {
            names.push("line_of_100mb");
        }
        let at = Instant::now();
        let started: Vec<Started> =
            names.iter().enumerate().map(|(place, name)| run.start_shape(&mut window, 1000 + 10 * round as u32 + place as u32, shape_named(name), round)).collect();
        if round == 50 {
            // The one that ended at once is a pane that has ended and is not closed: it is not a program that the server has not waited for.
            exited_and_open = numbers_of(run.server_number());
        }
        for one in &started {
            window.send(&Request::Close { pane: one.pane });
        }
        let after = left(&started, Duration::from_secs(20));
        for (shape, seen) in &after {
            for (role, state, _) in seen {
                assert_eq!(*state, State::Gone, "round {round}: the {role} of {shape} is {state:?} after its pane was closed");
            }
        }
        worst = worst.max(at.elapsed());
        if round == 4 {
            before = Some(numbers_of(run.server_number()));
        }
    }
    std::thread::sleep(slack_for(Duration::from_secs(3)));
    let before = before.expect("a count was taken in the fifth round");
    let after = numbers_of(run.server_number());
    eprintln!("CHURN\trounds=100\ttook={:?}\tworst_round={worst:?}", began.elapsed());
    eprintln!("CHURN\tbefore={before:?}");
    eprintln!("CHURN\tmid_exited_and_open={exited_and_open:?}");
    eprintln!("CHURN\tafter={after:?}");
    assert_eq!((after.children, after.zombies), (0, 0), "no program of a closed pane is left to the server, ended or not");
    assert!(after.files <= before.files + 3, "files of the server: {} before, {} after", before.files, after.files);
    assert!(after.threads <= before.threads + 10, "threads of the server: {} before, {} after", before.threads, after.threads);
    assert_eq!(exited_and_open.zombies, 0, "a pane whose program has ended leaves no program that was not waited for");
}

/// A stand-in that numbers every line that it prints, so that a test sees whether what it prints is still read.
const COUNTING: Shape = Shape::script(
    "counts_for_ever",
    "echo $$ > @D/leader; i=0; while :; do i=$((i+1)); echo \"line $i xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\"; done",
    &["leader"],
);

/// The number of the last line that a pane's screen shows, asked for by a window that is not attached to the pane.
fn count_on_screen(asker: &mut Window, pane: u32) -> Option<u64> {
    let text = asker.screen_of(pane, slack_for(Duration::from_secs(10)))?;
    text.lines().rev().find_map(|line| line.trim_start().strip_prefix("line ")?.split_whitespace().next()?.parse().ok())
}

#[test]
fn a_pane_that_prints_for_ever_to_a_window_that_does_not_read_is_read_all_the_same_and_does_not_grow_the_server() {
    let run = Run::start("left-lag", &[]);
    let mut window = Window::join(&run.socket).expect("the server answers");
    let mut stalled = Window::join_without_reading(&run.socket).expect("the server answers");
    let mut asker = Window::join(&run.socket).expect("the server answers");
    let one = run.start_shape(&mut window, 300, &COUNTING, 0);
    stalled.send(&Request::Attach { pane: one.pane, cols: 100, rows: 30, cell_w: 8, cell_h: 16 });
    let mut counted = Vec::new();
    let mut seen = Vec::new();
    for second in 0..10 {
        std::thread::sleep(Duration::from_secs(1));
        let line = count_on_screen(&mut asker, one.pane);
        let numbers = numbers_of(run.server_number());
        eprintln!("LAG\tsecond={second}\tline={line:?}\t{numbers:?}");
        counted.push(line);
        seen.push(numbers);
    }
    let joined = Instant::now();
    let later = Window::join(&run.socket).expect("a window that comes while another is stuck is answered");
    eprintln!("LAG_JOIN\t{:?}", joined.elapsed());
    later.close();
    stalled.close();
    std::thread::sleep(slack_for(Duration::from_secs(2)));
    let hung_up = numbers_of(run.server_number());
    eprintln!("LAG_AFTER_HANGUP\t{hung_up:?}\tline={:?}", count_on_screen(&mut asker, one.pane));
    window.send(&Request::Close { pane: one.pane });
    let after = left(std::slice::from_ref(&one), Duration::from_secs(10));
    say("lag_close", &after);
    let (early, late) = (counted[2].unwrap_or(0), counted[9].unwrap_or(0));
    assert!(late > early, "what the pane prints is still read while a window does not read: line {early} then {late}");
    let growth = seen[9].resident_mb.saturating_sub(seen[2].resident_mb);
    assert!(growth < 256, "the server holds {growth} MB more after seven seconds of output that a window does not read");
}
