//! A port of another computer, made a port of this one.
//!
//! One `ssh -N -L 127.0.0.1:A:127.0.0.1:B host` for each forward, a child that this program owns: it is started when
//! the computer is opened, ended when the computer is let go of, and made again, after a pause, when it ends by itself
//! (a network that dropped, a computer that restarted). Nothing but numbers that were checked (the two ports, and the port
//! ssh goes to when the computer has one of its own) and the host goes into what ssh is given: the label and the rest of
//! a forward in the config, and the other options of the computer, never reach a command line.
//!
//! The state of every forward is kept here, where the window that shows it (the settings) and the one that makes it
//! (the computer's workspace) both can ask. It is told by looking, not by being told: a forward is listening when its
//! port here is taken (by the ssh that was started for it), which costs the program on the other side nothing.

use crate::config::{ForwardConfig, MachineConfig};
use crate::remote;
use crate::server::threads;
use std::io::Read as _;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The least port that a person can listen on without more rights: a forward to a lower port here is refused.
pub const LEAST_LOCAL: u16 = 1024;
/// How often a forward that was started is looked at.
const LOOK: Duration = Duration::from_millis(60);
/// The pause before the first try again; each next one is twice as long, up to 30 times this.
const UNIT: Duration = Duration::from_secs(1);
/// How much of what ssh complained about is kept.
const KEEP: usize = 2000;

/// A number that is a port: 1 to 65535.
pub fn port(number: u32) -> Option<u16> {
    u16::try_from(number).ok().filter(|port| *port != 0)
}

/// The ports a person typed: `3000` (the same port on both sides) or `3000:8080` (this Mac's, then the other's).
pub fn parse_ports(text: &str) -> Result<(u16, u16), String> {
    let one = |word: &str| -> Result<u16, String> {
        let word = word.trim();
        if word.is_empty() || !word.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("{word:?} is not a port: a port is a number from 1 to 65535"));
        }
        word.parse::<u32>().ok().and_then(port).ok_or_else(|| format!("{word} is not a port: a port is a number from 1 to 65535"))
    };
    let (local, remote) = match text.trim().split_once(':') {
        Some((local, remote)) => (one(local)?, one(remote)?),
        None => {
            let same = one(text)?;
            (same, same)
        }
    };
    if local < LEAST_LOCAL {
        return Err(format!("Port {local} here is one that only the administrator may listen on: use {LEAST_LOCAL} or more (as 8080:{remote})."));
    }
    Ok((local, remote))
}

/// Whether a port of this Mac can be listened on: it is bound and let go, and nothing answers on it (a program that
/// listens on every address does not stop a bind to one of them on a Mac). Why not, in words.
pub fn local_free(port: u16) -> Result<(), String> {
    let in_use = || format!("Port {port} is in use on {}: choose another, or end what listens on it.", crate::os_words::system_words("this Mac"));
    if port < LEAST_LOCAL {
        return Err(format!("Port {port} is one that only the administrator may listen on: use {LEAST_LOCAL} or more."));
    }
    match TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
        Ok(listener) => drop(listener),
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => return Err(in_use()),
        Err(error) => return Err(cannot_listen(port, &error)),
    }
    if TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_millis(200)).is_ok() {
        return Err(in_use());
    }
    // `localhost` is both loopbacks, and a browser meets the IPv6 one first: a program of this Mac that serves on `[::1]` only (a dev server of Node says `localhost`) would be what the person
    // reaches at `localhost:PORT`, and the forward that ssh binds on the IPv4 one would never be asked. A Mac with no IPv6 loopback has nothing there to meet.
    match TcpListener::bind((Ipv6Addr::LOCALHOST, port)) {
        Ok(listener) => drop(listener),
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => return Err(in_use()),
        Err(_) => {}
    }
    if TcpStream::connect_timeout(&SocketAddr::from((Ipv6Addr::LOCALHOST, port)), Duration::from_millis(200)).is_ok() {
        return Err(in_use());
    }
    Ok(())
}

/// Why a port cannot be listened on when it is not that something else listens on it, in the words of the other lines of the window and with the one
/// thing to do: the system's own sentence is in its own language and ends in a number, and Windows keeps whole ranges of ports for itself.
fn cannot_listen(port: u16, error: &std::io::Error) -> String {
    format!("Port {port} cannot be listened on here: {}. Choose another.", crate::io_words::why(error))
}

/// Whether something has the port: what ssh does once it listens. It looks by binding, so for an instant the port is held
/// by this program itself: `supervise` allows for ssh meeting that.
fn taken(port: u16) -> bool {
    matches!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)), Err(error) if error.kind() == std::io::ErrorKind::AddrInUse)
}

/// The port out of the options that the person gave ssh for a computer (`-p 2222`, or `-p2222`), when one is a number that
/// is a port: of all they say it is the one thing that goes on to a forward, so that no free text of the config reaches
/// its command line. What else a computer needs (a key, a jump host) belongs in ssh's own config for its host.
fn ssh_port(options: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    let mut words = options.iter();
    while let Some(word) = words.next() {
        let number = if word == "-p" { words.next().map(String::as_str) } else { word.strip_prefix("-p") };
        if let Some(number) = number.filter(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())).and_then(|number| number.parse::<u32>().ok()).and_then(port) {
            found = vec!["-p".to_string(), number.to_string()];
        }
    }
    found
}

/// The arguments for ssh. The port of that computer comes first, if it has one of its own; then what makes it a forward
/// and nothing else (it must end if the port cannot be had, and be its own connection, not a request to one that ssh
/// keeps for reuse, which could not be ended by ending this one); then the host, after `--`.
pub fn args(machine: &MachineConfig, local: u16, remote: u16) -> Vec<String> {
    let mut args = ssh_port(&machine.ssh_args);
    for option in [
        "BatchMode=yes",
        "ConnectTimeout=10",
        "ServerAliveInterval=15",
        "ServerAliveCountMax=3",
        "ExitOnForwardFailure=yes",
        "ControlMaster=no",
        "ControlPath=none",
        "LogLevel=ERROR",
    ] {
        args.push("-o".to_string());
        args.push(option.to_string());
    }
    for word in ["-N", "-T", "-L"] {
        args.push(word.to_string());
    }
    args.push(format!("127.0.0.1:{local}:127.0.0.1:{remote}"));
    args.push("--".to_string());
    args.push(machine.host.clone());
    args
}

/// Where a browser goes to see what is at the other end.
pub fn link(local: u16) -> String {
    format!("http://localhost:{local}")
}

/// Where the built-in Browser dock panel opens a forwarded local port.
#[cfg(any(feature = "gui", test))]
pub fn browser_url(local: u16) -> String {
    format!("http://127.0.0.1:{local}")
}

/// How a forward stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// ssh was started, and does not hold the port yet.
    Starting,
    /// The port here is held by ssh.
    Listening,
    /// It ended by itself, and is started again after a pause: what was said.
    Lost(String),
    /// It cannot be made, and trying again would only say the same: why. It is made again when it is asked for.
    Failed(String),
    /// It was ended (by the person, or with the computer).
    Ended,
}

impl State {
    /// A word for it.
    pub fn word(&self) -> &'static str {
        match self {
            State::Starting => "starting",
            State::Listening => "listening",
            State::Lost(_) => "lost, trying again",
            State::Failed(_) => "failed",
            State::Ended => "ended",
        }
    }

    /// What was said of why, when something was.
    pub fn why(&self) -> Option<&str> {
        match self {
            State::Lost(why) | State::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// It gave up for a login that only a person at a terminal can make (a password, the passphrase of a key that no agent holds, a host's key that was never trusted: `Needs::asks_by_hand`)
    /// and waits for that. A forward that is being made, one that waits out a pause (it asks again by itself) and one that gave up for another reason (a port here that is taken, a key that
    /// changed) is not one: a sign-in does not mend those, so they are not offered one.
    #[cfg(any(feature = "gui", test))]
    pub fn asks_a_login(&self) -> bool {
        matches!(self, State::Failed(said) if remote::needs_of(said).is_some_and(remote::Needs::asks_by_hand))
    }
}

// A computer name may be reused for another ssh destination while its tabs are open.
#[derive(PartialEq, Eq)]
struct Destination(String, Vec<String>);

impl Destination {
    fn of(machine: &MachineConfig) -> Self {
        Self(machine.host.trim().to_owned(), ssh_port(&machine.ssh_args))
    }
}

/// One forward that is being made: what stops it, what wakes it, and how it stands.
struct Run {
    destination: Option<Destination>,
    machine: String,
    local: u16,
    remote: u16,
    /// Started on demand for the Browser panel rather than from a saved `ForwardConfig`.
    auto: bool,
    state: Mutex<State>,
    stop: AtomicBool,
    /// Whether it was asked to try again now.
    rung: Mutex<bool>,
    bell: Condvar,
}

impl Run {
    fn set(&self, state: State) {
        *self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = state;
    }

    fn state(&self) -> State {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn end(&self) {
        self.stop.store(true, Ordering::SeqCst);
        // `wait` looks at `stop` and goes to sleep on the bell with the lock of `rung` in its hand, which the sleep gives up. A bell that is rung without that lock can be rung in between the
        // look and the sleep, when nobody is at it, and is not heard: the wait then wakes by itself, up to a second later. Under the lock the bell is rung before the look or after the sleep began.
        let _rung = self.rung.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        self.bell.notify_all();
    }

    fn ring(&self) {
        *self.rung.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        self.bell.notify_all();
    }

    /// Waits for as long as `pause` (for ever, when it is none) unless it is asked to try now, or the computer slept while it waited (the pause was
    /// made for a network that is gone, and the clock that it is counted on stands still in a sleep). False when it was ended.
    fn wait(&self, pause: Option<Duration>) -> bool {
        let mut clocks = crate::slept::Watch::new();
        self.wait_while(pause, Duration::from_secs(1), &mut || clocks.woke())
    }

    /// `wait` with how the sleep is told as a function of its own (a test has none to give) and the longest sleep between two looks. A forward that
    /// waits for a person (no `pause`) is not woken by a sleep: what it waits for is not the network.
    fn wait_while(&self, pause: Option<Duration>, most: Duration, woke: &mut dyn FnMut() -> bool) -> bool {
        let deadline = pause.map(|pause| Instant::now() + pause);
        let mut rung = self.rung.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            if self.stopped() {
                return false;
            }
            if std::mem::take(&mut *rung) {
                return true;
            }
            let left = deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
            if left == Some(Duration::ZERO) || deadline.is_some() && woke() {
                return true;
            }
            let slice = left.map_or(most, |left| left.min(most));
            rung = self.bell.wait_timeout(rung, slice).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
    }
}

/// The pause after the `failures`th time in a row: 1, 2, 4 ... 30 units.
fn pause(failures: u32, unit: Duration) -> Duration {
    unit * (1u32 << failures.saturating_sub(1).min(5)).min(30)
}

/// The last of what ssh said, for a line.
fn last_said(said: &str) -> String {
    let line = said.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or("ssh ended without saying why");
    crate::graphemes::head(line, 200).to_string()
}

fn supervise(run: &Run, program: &str, machine: &MachineConfig, unit: Duration) {
    let mut failures = 0u32;
    // Set when ssh said "in use" for a port that nothing had a moment later (below): the start that follows is the one more
    // try, and its own "in use" is a failure. It holds for that one start only, so every other start is given one try more.
    let mut blipped = false;
    loop {
        let retried = std::mem::take(&mut blipped);
        if run.stopped() {
            break;
        }
        // A port here that is taken is for a person to see to: asking again at once would be told the same.
        if let Err(why) = free_soon(run) {
            run.set(State::Failed(why));
            if !run.wait(None) {
                break;
            }
            continue;
        }
        run.set(State::Starting);
        let mut command = crate::os_exec::command(program);
        command.args(args(machine, run.local, run.remote)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        crate::ssh_agent::apply(&mut command);
        // On a Unix ssh leads a group of its own, which the guard below ends with it.
        #[cfg(unix)]
        crate::os_process::own_group(&mut command);
        let mut child = match spawn_run(run, &mut command) {
            Ok(child) => child,
            Err(error) if crate::catalogue::spawn_is_transient(&error) => {
                failures += 1;
                run.set(State::Lost(format!("cannot run {program}: {}", crate::io_words::why_not_run(program, &error))));
                if !run.wait(Some(pause(failures, unit))) {
                    break;
                }
                continue;
            }
            Err(error) => {
                run.set(State::Failed(format!("cannot run {program}: {}", crate::io_words::why_not_run(program, &error))));
                if !run.wait(None) {
                    break;
                }
                continue;
            }
        };
        // ssh is held (`os_process::guard_group`), as the programs of an agent are: in a job on Windows and by a holder in its group on a Unix. What it started (a `ProxyCommand` that jumps through another computer)
        // is ended with it when this try is over, and all of it with this program, however this program went (the system closes the job of a program that crashed or was killed, and the pipe of a holder). Where
        // it cannot be held the forward goes on without.
        let job = crate::os_process::guard_group(child.id() as crate::os_process::Pid).ok();
        let said = Arc::new(Mutex::new(String::new()));
        let (done, drained) = mpsc::channel::<()>();
        if let Some(mut stderr) = child.stderr.take() {
            let said = said.clone();
            std::thread::spawn(move || {
                let mut chunk = [0_u8; 512];
                while let Ok(read) = stderr.read(&mut chunk) {
                    if read == 0 {
                        break;
                    }
                    let mut said = said.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    if said.len() < KEEP {
                        said.push_str(&String::from_utf8_lossy(&chunk[..read]));
                    }
                }
                let _ = done.send(());
            });
        }
        let began = Instant::now();
        let mut listened = false;
        loop {
            if run.stopped() {
                reap(&mut child);
                // What ssh started is ended before the forward says that it has ended: a quit goes on when it has.
                drop(job);
                run.set(State::Ended);
                return;
            }
            match child.try_wait() {
                Ok(None) => {}
                // It ended, or cannot be asked about: either way it is not there.
                Ok(Some(_)) | Err(_) => break,
            }
            if !listened && taken(run.local) {
                listened = true;
                run.set(State::Listening);
            }
            std::thread::sleep(LOOK);
        }
        // ssh has ended: what it started is ended now, and not after the pause that follows.
        drop(job);
        // Wait for the stderr reader thread to finish reading the exited child's pipe: on a quiet
        // machine EOF arrives immediately, while under heavy load (>100) the freshly spawned reader
        // thread can take over 500 ms to be scheduled, which would leave `said` empty and cause
        // `supervise` to mistake "address already in use" for "ssh ended without saying why".
        let _ = drained.recv_timeout(Duration::from_secs(10));
        let said = said.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
        let lower = said.to_lowercase();
        if remote::needs_of(&said).is_some() {
            run.set(State::Failed(remote::explain(&said, &machine.host)));
            if !run.wait(None) {
                break;
            }
        } else if lower.contains("address already in use") || lower.contains("cannot listen") || lower.contains("forwarding failed") {
            let free = local_free(run.local);
            // This program holds the port for an instant each time it looks at it (`taken` every `LOOK`, `local_free`), and ssh may
            // bind it just then. When nothing has the port now it was that: ask ssh once more after a pause, with no word of it
            // (the forward is not `Lost`, no connection dropped). A second "in use" with the port free, or any while it is taken,
            // is for a person to see to.
            if free.is_ok() && !retried {
                blipped = true;
                run.set(State::Starting);
                if !run.wait(Some(unit)) {
                    break;
                }
                continue;
            }
            run.set(State::Failed(format!("{} {}", free.err().unwrap_or_else(|| format!("Port {} could not be listened on.", run.local)), last_said(&said))));
            if !run.wait(None) {
                break;
            }
        } else {
            // It was up for a good while: the next loss is a new one.
            if listened && began.elapsed() > Duration::from_secs(10) {
                failures = 0;
            }
            failures += 1;
            run.set(State::Lost(last_said(&said)));
            if !run.wait(Some(pause(failures, unit))) {
                break;
            }
        }
    }
    run.set(State::Ended);
}

/// Starts `command`, waiting out brief OS contention (`ETXTBSY` while a concurrent `fork` still holds a write descriptor,
/// `EMFILE`/`ENFILE`/`EAGAIN`/`ENOMEM`/`EINTR` under burst load) unless the forward is stopped.
fn spawn_run(run: &Run, command: &mut Command) -> std::io::Result<Child> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match command.spawn() {
            Ok(child) => return Ok(child),
            Err(error) if crate::catalogue::spawn_is_transient(&error) && !run.stopped() && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => return Err(error),
        }
    }
}

/// Whether the port here can be had, after a moment for the ssh of a forward that was just ended or changed to let go of
/// it (the new one is started while the old one is on its way out). Bounded by wall time rather than a count of sleeps so
/// a busy scheduler cannot stretch 20 short naps into ten seconds.
fn free_soon(run: &Run) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut answer = local_free(run.local);
    while answer.is_err() && !run.stopped() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
        answer = local_free(run.local);
    }
    answer
}

/// Ends a child and waits for it, so that none is left as a ghost.
fn reap(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn runs() -> &'static Mutex<Vec<Arc<Run>>> {
    static RUNS: OnceLock<Mutex<Vec<Arc<Run>>>> = OnceLock::new();
    RUNS.get_or_init(|| Mutex::new(Vec::new()))
}

fn same(machine: &str, other: &str) -> bool {
    machine.trim().eq_ignore_ascii_case(other.trim())
}

/// The forwards that the file writes and that a person closed from the palette: `(computer, port here)`. They stay closed until the program starts again, which the syncs that any change of a
/// setting (and every opening of a computer) makes would not leave them: `sync_with` does not make them again.
fn closed() -> &'static Mutex<Vec<(String, u16)>> {
    static CLOSED: OnceLock<Mutex<Vec<(String, u16)>>> = OnceLock::new();
    CLOSED.get_or_init(|| Mutex::new(Vec::new()))
}

/// Whether the file writes a forward of `machine` from `local` here to `remote` there and has it on: the program starts it again at its next start, whoever began the one that is open
/// now. A mapping that is off in the file starts nothing, and a forward made on demand through it (a page of the Browser) is not saved by it.
#[cfg(any(feature = "gui", test))]
fn written(forwards: &[ForwardConfig], machine: &str, local: u16, remote: u16) -> bool {
    forwards.iter().any(|forward| forward.on && same(&forward.machine, machine) && forward.local == local && forward.remote == remote)
}

/// The ports of `machine` that a sync leaves closed: what was closed from the palette and is still on in the file. What is turned off there, or no longer written, is let go of, so that turning it
/// on again makes it.
fn held_closed(machine: &str, wanted: &[&ForwardConfig]) -> Vec<u16> {
    let mut closed = closed().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    closed.retain(|(name, local)| !same(name, machine) || wanted.iter().any(|forward| forward.local == *local));
    closed.iter().filter(|(name, _)| same(name, machine)).map(|(_, local)| *local).collect()
}

/// Makes the forwards of a computer be the ones that are on: those that are on and not running are started, those that
/// are running and are off or not written any more are ended, and one whose port there was changed is made again. A
/// forward that failed stays as it is until `retry`.
pub fn sync(machine: &MachineConfig, forwards: &[ForwardConfig]) {
    // The window asks this when a computer opens. The program that makes a tunnel is looked for only where a forward is to be made, and then in a moment at the most
    // (`remote::program_within`): a plain look in a folder of the PATH that does not answer would hold the thread that draws the window for half a minute.
    let wants_one = forwards.iter().any(|forward| forward.on && same(&forward.machine, &machine.name));
    let program = if wants_one { remote::program_within() } else { String::new() };
    sync_with(&program, UNIT, machine, forwards);
}

fn retire_previous_host(runs: &[Arc<Run>], machine: &MachineConfig) {
    let target = Destination::of(machine);
    for run in runs.iter().filter(|run| same(&run.machine, &machine.name) && !run.stopped()) {
        if run.destination.as_ref().is_some_and(|old| old != &target) {
            run.end();
        }
    }
}

/// Ends the forwards of `machine` that were made for another host or port than it has now, and makes none: for a computer that is not open, whose forwards are left as they are while a person signs
/// in (`Shell::sync_forwards`) but not when the file has given its name to another host, which is not where they go.
#[cfg(any(feature = "gui", test))]
pub fn retire_previous(machine: &MachineConfig) {
    let runs = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    retire_previous_host(&runs, machine);
}

/// Whether two entries of the file reach the same host at the same port, which is all that a forward goes by (`Destination`): what a computer is called, whether it is watched, where Cursio is on it and
/// the other options of ssh (a key, a jump host) say nothing of which computer it is.
#[cfg(any(feature = "gui", test))]
pub(crate) fn same_destination(a: &MachineConfig, b: &MachineConfig) -> bool {
    Destination::of(a) == Destination::of(b)
}

fn sync_with(program: &str, unit: Duration, machine: &MachineConfig, forwards: &[ForwardConfig]) {
    let wanted: Vec<&ForwardConfig> = forwards.iter().filter(|forward| forward.on && same(&forward.machine, &machine.name)).collect();
    let mut runs = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    retire_previous_host(&runs, machine);
    for run in runs.iter().filter(|run| same(&run.machine, &machine.name) && !run.stopped()) {
        let matched = wanted.iter().any(|forward| forward.local == run.local && forward.remote == run.remote);
        let conflict = wanted.iter().any(|forward| forward.local == run.local && forward.remote != run.remote);
        if (!run.auto && !matched) || conflict {
            run.end();
        }
    }
    // What is ended is not kept: it has nothing more to say.
    runs.retain(|run| !(run.stopped() && run.state() == State::Ended));
    let held = held_closed(&machine.name, &wanted);
    for forward in wanted {
        if held.contains(&forward.local) || runs.iter().any(|run| same(&run.machine, &machine.name) && run.local == forward.local && !run.stopped()) {
            continue;
        }
        let run = Arc::new(Run {
            destination: Some(Destination::of(machine)),
            machine: machine.name.trim().to_string(),
            local: forward.local,
            remote: forward.remote,
            auto: false,
            state: Mutex::new(State::Starting),
            stop: AtomicBool::new(false),
            rung: Mutex::new(false),
            bell: Condvar::new(),
        });
        runs.push(run.clone());
        supervise_on_a_thread(&mut runs, &run, program, machine, unit);
    }
}

/// Starts the thread that sees to `run`, which is in `runs` already. A run that no thread sees to would say `Starting` for ever and keep a new one from being made for its port, so a thread
/// that cannot be made takes it back out.
fn supervise_on_a_thread(runs: &mut Vec<Arc<Run>>, run: &Arc<Run>, program: &str, machine: &MachineConfig, unit: Duration) {
    let (program, machine, supervised) = (program.to_string(), machine.clone(), run.clone());
    let started = threads::named(format!("forward {}", run.local)).spawn(move || supervise(&supervised, &program, &machine, unit));
    if started.is_err() {
        runs.retain(|other| !Arc::ptr_eq(other, run));
    }
}

/// The local port already mapped or configured for `remote` on `machine`.
#[cfg(any(feature = "gui", test))]
pub fn local_port_for_remote(machine: &str, remote: u16, forwards: &[ForwardConfig]) -> Option<u16> {
    if let Some(local) = runs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .find(|run| same(&run.machine, machine) && run.remote == remote && !run.stopped())
        .map(|run| run.local)
    {
        return Some(local);
    }
    forwards
        .iter()
        .find(|forward| forward.on && same(&forward.machine, machine) && forward.remote == remote && forward.local >= LEAST_LOCAL)
        .or_else(|| {
            forwards
                .iter()
                .find(|forward| same(&forward.machine, machine) && forward.remote == remote && forward.local >= LEAST_LOCAL)
        })
        .map(|forward| forward.local)
}

/// Chooses a local port on `127.0.0.1` for forwarding `remote` from `machine`: reuses an active or configured
/// mapping when available, else uses `remote` itself when `>= 1024` and free, else binds an ephemeral port.
#[cfg(any(feature = "gui", test))]
pub fn choose_local_port(machine: &str, remote: u16, forwards: &[ForwardConfig]) -> Result<u16, String> {
    if remote == 0 {
        return Err("0 is not a port: a port is a number from 1 to 65535".to_string());
    }
    if let Some(active) = runs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .find(|run| same(&run.machine, machine) && run.remote == remote && !run.stopped())
        .map(|run| run.local)
    {
        return Ok(active);
    }
    if let Some(configured) = local_port_for_remote(machine, remote, forwards)
        && local_free(configured).is_ok()
    {
        return Ok(configured);
    }
    if remote >= LEAST_LOCAL && local_free(remote).is_ok() {
        return Ok(remote);
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|error| format!("cannot choose a free local port on 127.0.0.1: {}", crate::io_words::why(&error)))?;
    let chosen = listener
        .local_addr()
        .map_err(|error| format!("cannot read local port: {}", crate::io_words::why(&error)))?
        .port();
    Ok(chosen)
}

/// Ensures an SSH local port forward (`-L 127.0.0.1:local:127.0.0.1:remote`) is running for `remote` on `machine`,
/// and returns the local port on `127.0.0.1`. It is asked by the press that opens a port in the Browser, on the thread that draws the window, so the program that makes the tunnel is looked for in a moment
/// at the most (`remote::program_within`).
#[cfg(any(feature = "gui", test))]
pub fn ensure_remote_port(machine: &MachineConfig, remote: u16, forwards: &[ForwardConfig]) -> Result<u16, String> {
    ensure_remote_port_with(&remote::program_within(), UNIT, machine, remote, forwards)
}

#[cfg(any(feature = "gui", test))]
pub fn ensure_remote_port_with(
    program: &str,
    unit: Duration,
    machine: &MachineConfig,
    remote: u16,
    forwards: &[ForwardConfig],
) -> Result<u16, String> {
    if remote == 0 {
        return Err("0 is not a port: a port is a number from 1 to 65535".to_string());
    }
    {
        let mut runs = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        retire_previous_host(&runs, machine);
        runs.retain(|run| !(run.stopped() && run.state() == State::Ended));
        if let Some(existing) = runs
            .iter()
            .find(|run| same(&run.machine, &machine.name) && run.remote == remote && !run.stopped())
        {
            if matches!(existing.state(), State::Failed(_)) {
                existing.ring();
            }
            return Ok(existing.local);
        }
    }
    let local = choose_local_port(&machine.name, remote, forwards)?;
    let configured = forwards
        .iter()
        .any(|forward| forward.on && same(&forward.machine, &machine.name) && forward.local == local && forward.remote == remote);
    let mut runs = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    retire_previous_host(&runs, machine);
    if let Some(existing) = runs
        .iter()
        .find(|run| same(&run.machine, &machine.name) && (run.remote == remote || run.local == local) && !run.stopped())
    {
        if matches!(existing.state(), State::Failed(_)) {
            existing.ring();
        }
        return Ok(existing.local);
    }
    let run = Arc::new(Run {
        destination: Some(Destination::of(machine)),
        machine: machine.name.trim().to_string(),
        local,
        remote,
        auto: !configured,
        state: Mutex::new(State::Starting),
        stop: AtomicBool::new(false),
        rung: Mutex::new(false),
        bell: Condvar::new(),
    });
    runs.push(run.clone());
    supervise_on_a_thread(&mut runs, &run, program, machine, unit);
    Ok(local)
}

/// Ensures an SSH local port forward (`-L 127.0.0.1:local_port:127.0.0.1:remote_port`) is active for `remote` on
/// `machine`, and returns the `http://127.0.0.1:local_port` URL for the built-in Browser dock panel.
#[cfg(any(feature = "gui", test))]
pub fn local_url_for_remote_port(
    machine: &MachineConfig,
    remote: u16,
    forwards: &[ForwardConfig],
) -> Result<String, String> {
    let local = ensure_remote_port(machine, remote, forwards)?;
    Ok(browser_url(local))
}

#[cfg(any(feature = "gui", test))]
pub fn local_url_for_remote_port_with(
    program: &str,
    unit: Duration,
    machine: &MachineConfig,
    remote: u16,
    forwards: &[ForwardConfig],
) -> Result<String, String> {
    let local = ensure_remote_port_with(program, unit, machine, remote, forwards)?;
    Ok(browser_url(local))
}

/// All active (`!stopped`) forwards for `machine` as `(local_port, remote_port, state)`.
#[cfg(any(feature = "gui", test))]
pub fn active_for_machine(machine: &str) -> Vec<(u16, u16, State)> {
    let mut list: Vec<(u16, u16, State)> = runs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .filter(|run| same(&run.machine, machine) && !run.stopped())
        .map(|run| (run.local, run.remote, run.state()))
        .collect();
    list.sort_by_key(|(local, remote, _)| (*remote, *local));
    list
}

/// Extracts `(port, path_and_query_suffix)` when `input` names a loopback or bare port URL
/// (`:3000`, `3000/app`, `localhost:5173/x`, `http://localhost:8080/y`, `http://127.0.0.1:3000`, `http://0.0.0.0:3000`, `http://[::1]:3000`).
#[cfg(any(feature = "gui", test))]
pub fn remote_port_in_url(input: &str) -> Option<(u16, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_scheme = if let Some(rest) = trimmed.strip_prefix("http://") {
        rest
    } else if trimmed.contains("://") {
        return None;
    } else {
        trimmed
    };
    let split_at = without_scheme.find(['/', '?', '#']).unwrap_or(without_scheme.len());
    let (authority, suffix) = (&without_scheme[..split_at], &without_scheme[split_at..]);
    let port_str = if let Some(port_str) = authority.strip_prefix(':') {
        port_str
    } else if authority.chars().all(|ch| ch.is_ascii_digit()) {
        authority
    } else if let Some((host, port_str)) = authority.rsplit_once(':') {
        if matches!(host.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "0.0.0.0" | "[::1]") {
            port_str
        } else {
            return None;
        }
    } else {
        return None;
    };
    let port_num = port_str.parse::<u32>().ok().and_then(port)?;
    Some( (port_num, suffix.to_string()) )
}

/// Routes a URL or port typed/clicked in the Browser panel. On a remote workspace (`machine.is_some()`), loopback or
/// bare port inputs automatically ensure an SSH `-L` tunnel is active and rewrite the target to `http://127.0.0.1:local_port/...`.
#[cfg(any(feature = "gui", test))]
pub fn route_browser_url(
    machine: Option<&MachineConfig>,
    forwards: &[ForwardConfig],
    input: &str,
) -> Result<String, String> {
    // Typed at every Enter of the address field: the program that makes a tunnel is looked for only where a tunnel may be made (a computer, and a port in what was typed), and then in a moment
    // at the most (`remote::program_within`), never in the folders of a PATH with a plain look that a share that is gone would hold for half a minute.
    let tunnel_may_be_made = machine.is_some() && remote_port_in_url(input.trim()).is_some();
    let program = if tunnel_may_be_made { remote::program_within() } else { String::new() };
    route_browser_url_with(&program, UNIT, machine, forwards, input)
}

#[cfg(any(feature = "gui", test))]
pub fn route_browser_url_with(
    program: &str,
    unit: Duration,
    machine: Option<&MachineConfig>,
    forwards: &[ForwardConfig],
    input: &str,
) -> Result<String, String> {
    let trimmed = input.trim();
    if let Some((port_num, suffix)) = remote_port_in_url(trimmed) {
        if let Some(machine) = machine {
            let remote_port = forwards
                .iter()
                .find(|forward| same(&forward.machine, &machine.name) && forward.local == port_num)
                .map(|forward| forward.remote)
                .or_else(|| {
                    runs()
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .iter()
                        .find(|run| same(&run.machine, &machine.name) && run.local == port_num && !run.stopped())
                        .map(|run| run.remote)
                })
                .unwrap_or(port_num);
            let base = local_url_for_remote_port_with(program, unit, machine, remote_port, forwards)?;
            return Ok(format!("{base}{suffix}"));
        }
        let authority = &trimmed[..trimmed.find(['/', '?', '#']).unwrap_or(trimmed.len())];
        if authority.starts_with(':') || authority.chars().all(|ch| ch.is_ascii_digit()) {
            return Ok(format!("{}{suffix}", browser_url(port_num)));
        }
    }
    Ok(trimmed.to_string())
}

/// Ends the forwards of a computer: it is let go of.
pub fn stop_machine(machine: &str) {
    for run in runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().filter(|run| same(&run.machine, machine)) {
        run.end();
    }
}

/// One forward that is open, as the lists of the palette show it.
#[cfg(any(feature = "gui", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The port here, and the one there.
    pub local: u16,
    pub remote: u16,
    pub state: State,
    /// Written in the file, so that it comes back when the program starts again; not only made on demand, for an address of the Browser.
    pub by_name: bool,
}

/// The forwards of `machine` that are open, the lowest port there first. `forwards` is what the file writes: a forward that was made on demand and has been written since is by name from then on.
#[cfg(any(feature = "gui", test))]
pub fn lines(machine: &str, forwards: &[ForwardConfig]) -> Vec<Line> {
    let mut list: Vec<Line> = runs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .filter(|run| same(&run.machine, machine) && !run.stopped())
        .map(|run| Line { local: run.local, remote: run.remote, state: run.state(), by_name: !run.auto || written(forwards, machine, run.local, run.remote) })
        .collect();
    list.sort_by_key(|line| (line.remote, line.local));
    list
}

/// The ones of `lines` that were made on demand and are not written: what `Keep a port forward` can write.
#[cfg(any(feature = "gui", test))]
pub fn to_keep(machine: &str, forwards: &[ForwardConfig]) -> Vec<Line> {
    lines(machine, forwards).into_iter().filter(|line| !line.by_name).collect()
}

/// Closes the one forward of `machine` that listens on `local` here, and no other, and gives its line (none: there was none open). One that the file writes is held closed: the syncs that a change
/// of any setting makes do not make it again, and it comes back when the program starts again.
#[cfg(any(feature = "gui", test))]
pub fn stop_one(machine: &str, local: u16, forwards: &[ForwardConfig]) -> Option<Line> {
    let run = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().find(|run| same(&run.machine, machine) && run.local == local && !run.stopped()).cloned()?;
    Some(close(&run, machine, forwards))
}

/// Closes every forward of `machine` that is open, as `stop_one` closes one, and gives their lines.
#[cfg(any(feature = "gui", test))]
pub fn stop_each(machine: &str, forwards: &[ForwardConfig]) -> Vec<Line> {
    let open: Vec<Arc<Run>> = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().filter(|run| same(&run.machine, machine) && !run.stopped()).cloned().collect();
    open.iter().map(|run| close(run, machine, forwards)).collect()
}

#[cfg(any(feature = "gui", test))]
fn close(run: &Run, machine: &str, forwards: &[ForwardConfig]) -> Line {
    let by_name = !run.auto || written(forwards, machine, run.local, run.remote);
    if by_name {
        let mut closed = closed().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !closed.iter().any(|(name, local)| same(name, machine) && *local == run.local) {
            closed.push((machine.trim().to_string(), run.local));
        }
    }
    let line = Line { local: run.local, remote: run.remote, state: run.state(), by_name };
    run.end();
    line
}

/// Whether a forward that the file writes was closed from the palette and is held closed until the program starts again: what its line in the settings says.
#[cfg(any(feature = "gui", test))]
pub fn is_closed(machine: &str, local: u16) -> bool {
    closed().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().any(|(name, port)| same(name, machine) && *port == local)
}

/// Everything of `machine` that a test put into the lists, taken out again, so that no other test of the process sees it.
#[cfg(test)]
fn forget(machine: &str) {
    runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|run| !same(&run.machine, machine));
    closed().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|(name, _)| !same(name, machine));
}

/// A forward that is open and that nothing supervises, for the tests of a window that lists forwards and closes them: no ssh runs and no port is taken. It is let go of when it is dropped.
#[cfg(test)]
pub(crate) struct StandIn {
    machine: String,
}

#[cfg(test)]
impl StandIn {
    /// Listening on `local` here for `remote` there; `auto` is a forward made on demand, and not one of the file.
    pub(crate) fn open(machine: &str, local: u16, remote: u16, auto: bool) -> StandIn {
        StandIn::standing(machine, local, remote, auto, State::Listening)
    }

    /// The same, in the state that a test needs a forward to be in (`Lost`, `Failed`).
    pub(crate) fn standing(machine: &str, local: u16, remote: u16, auto: bool, state: State) -> StandIn {
        StandIn::put(None, machine, local, remote, auto, state)
    }

    /// The same, made for the entry `machine` of the file as a sync of it makes a forward: it goes to that host and port, and a later sync of the same name at another host or port ends it
    /// (`retire_previous_host`). The ones above go to no host in particular, so that a test that has no use for one is not made to name it.
    pub(crate) fn made_for(machine: &MachineConfig, local: u16, remote: u16, auto: bool, state: State) -> StandIn {
        StandIn::put(Some(Destination::of(machine)), &machine.name, local, remote, auto, state)
    }

    fn put(destination: Option<Destination>, machine: &str, local: u16, remote: u16, auto: bool, state: State) -> StandIn {
        let run = Arc::new(Run {
            destination,
            machine: machine.to_string(),
            local,
            remote,
            auto,
            state: Mutex::new(state),
            stop: AtomicBool::new(false),
            rung: Mutex::new(false),
            bell: Condvar::new(),
        });
        runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(run);
        StandIn { machine: machine.to_string() }
    }
}

#[cfg(test)]
impl Drop for StandIn {
    fn drop(&mut self) {
        forget(&self.machine);
    }
}

/// How long the program waits at its end for the forwards to let go of their ssh (`stop_all`): a supervisor looks every `LOOK`, so this is far more than it takes.
const LET_GO_WITHIN: Duration = Duration::from_millis(1500);

/// Ends every forward there is: the program is quitting, and an ssh that is left would hold its port for nobody. It comes back when each ssh was ended and waited
/// for (`State::Ended` is said after `reap`) or after `LET_GO_WITHIN`: the program ends with the call, and what is not ended by then outlives it.
pub fn stop_all() {
    let all = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    end_and_wait(&all, LET_GO_WITHIN);
}

/// Asks each of `list` to end, and waits until each says that it has, or until `within` is over.
fn end_and_wait(list: &[Arc<Run>], within: Duration) {
    for run in list {
        run.end();
    }
    let until = Instant::now() + within;
    while list.iter().any(|run| run.state() != State::Ended) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Asks the forwards of a computer that gave up, or that wait out a pause, to try again now: the computer was opened again, its Try again was
/// pressed, or its session is up again, which a person may have seen to by signing in. A forward that is up or being made is not touched (what
/// is up is not made twice), and one that was ended is not made.
pub fn retry_machine(machine: &str) {
    for run in runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter() {
        if same(&run.machine, machine) && !run.stopped() && matches!(run.state(), State::Failed(_) | State::Lost(_)) {
            run.ring();
        }
    }
}

/// How a forward stands, when it is being made (or was, and is not forgotten).
pub fn state(machine: &str, local: u16) -> Option<State> {
    runs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .find(|run| same(&run.machine, machine) && run.local == local && !run.stopped())
        .map(|run| run.state())
}

/// Asks a forward that failed to try again now.
pub fn retry(machine: &str, local: u16) {
    for run in runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter() {
        if same(&run.machine, machine) && run.local == local && !run.stopped() {
            run.ring();
        }
    }
}

/// The command of a sign-in that was begun for ONE forward of `machine` (the one that listens on `local` here and goes to `remote` there) has ended: asks that forward to try now, and no other.
/// It is asked only if what the sign-in was for is still so: the forward is still there with those two ports, still goes to the host that the sign-in went to (a forward made for another host or
/// ssh port under the same name is not where the person signed in), and still waits for a login (`State::asks_a_login`). The person can have changed any of that while they were in the
/// terminal (closed the forward, made it for another port, let it be retired for another host), and then nothing is rung: a bell rung at a forward that is not waiting for a login would stay
/// set and cut the next pause that forward waits short. True when the forward was asked.
#[cfg(any(feature = "gui", test))]
pub fn retry_after_sign_in(machine: &MachineConfig, local: u16, remote: u16) -> bool {
    let list = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(run) = list.iter().find(|run| same(&run.machine, &machine.name) && run.local == local && run.remote == remote && !run.stopped()) else { return false };
    if run.destination.as_ref().is_some_and(|went| *went != Destination::of(machine)) || !run.state().asks_a_login() {
        return false;
    }
    run.ring();
    true
}

/// One line for each forward that is being made, for a test that reads what runs.
#[cfg(test)]
pub fn describe(machine: &str) -> String {
    let mut lines: Vec<(u16, String)> = runs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .filter(|run| same(&run.machine, machine) && !run.stopped())
        .map(|run| {
            let state = run.state();
            (run.local, format!("{} -> {}: {}{}", run.local, run.remote, state.word(), state.why().map(|why| format!(" ({why})")).unwrap_or_default()))
        })
        .collect();
    lines.sort();
    lines.into_iter().map(|(_, line)| line).collect::<Vec<_>>().join("; ")
}

/// Whether the forward of `machine` that listens on `local` here was asked to try again now and has not gone to do it yet (`retry_machine`, `retry`), for a test of what a window asks of the forwards
/// of its Computer.
#[cfg(test)]
pub(crate) fn was_asked_to_try_again(machine: &str, local: u16) -> bool {
    let list = runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    list.iter()
        .find(|run| same(&run.machine, machine) && run.local == local && !run.stopped())
        .is_some_and(|run| *run.rung.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

#[cfg(test)]
mod cannot_listen_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod stop_all_tests;
#[cfg(test)]
mod close_one_tests;
#[cfg(test)]
mod end_tests;
#[cfg(test)]
mod wake_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod destination_tests;
#[cfg(test)]
mod sign_in_tests;
#[cfg(all(test, windows))]
mod job_tests;
#[cfg(all(test, unix))]
mod unix_job_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn devbox() -> MachineConfig {
        MachineConfig { name: "devbox".into(), host: "devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
    }

    #[test]
    fn the_forward_that_the_window_makes_keeps_its_own_l_and_is_not_told_to_clear_it() {
        let args = crate::forward::args(&devbox(), 4000, 3000);
        assert!(args.iter().any(|arg| arg == "-L"), "{args:?}");
        assert!(!args.iter().any(|arg| arg.contains("ClearAllForwardings")), "{args:?}");
    }

    #[test]
    fn the_forward_that_the_window_makes_runs_no_command_and_is_not_told_anything_of_one() {
        let args = crate::forward::args(&devbox(), 4000, 3000);
        assert!(args.iter().any(|arg| arg == "-N"), "{args:?}");
        assert!(!args.iter().any(|arg| arg.contains("RemoteCommand")), "{args:?}");
    }

    #[cfg(windows)]
    mod on_windows;

    fn machine(name: &str) -> MachineConfig {
        MachineConfig { name: name.into(), host: "me@devbox.example.com".into(), command: None, ssh_args: Vec::new(), watch: false }
    }

    fn forward(machine: &str, local: u16, remote: u16, on: bool) -> ForwardConfig {
        ForwardConfig { name: format!("{machine}:{local}"), machine: machine.into(), local, remote, label: Some("a label; rm -rf /".into()), on }
    }

    /// A port of this Mac that is free now, chosen from a range (`12000..30000`) below the kernel's ephemeral client range
    /// (`32768+` on Linux, `49152+` on macOS) and never handed out twice in the same test process, so parallel tests whose
    /// stand-in `ssh` never binds the port cannot be given each other's port or a `connect_timeout` source port.
    fn free_port() -> u16 {
        use std::sync::atomic::AtomicU16;
        static NEXT: AtomicU16 = AtomicU16::new(0);
        loop {
            let offset = NEXT.fetch_add(1, Ordering::Relaxed);
            let seed = (std::process::id() as u16).wrapping_mul(37);
            let port = 12_000 + (seed.wrapping_add(offset) % 18_000);
            if local_free(port).is_ok() {
                return port;
            }
        }
    }

    /// A stand-in for ssh, in a folder of its own. It writes how many times it was started to `count`.
    /// Staged by `testkit::stage`, so a concurrent `fork` never sees a half-written script.
    struct Standin {
        dir: std::path::PathBuf,
        program: String,
    }

    impl Standin {
        #[cfg(unix)]
        fn new(name: &str, body: &str) -> Standin {
            let dir = std::env::temp_dir().join(format!("cursio-forward-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let script = format!("#!/bin/sh\necho \"$@\" > '{d}/args'\necho \"$$\" > '{d}/pid'\necho x >> '{d}/count'\n{body}\n", d = dir.display());
            let program = crate::testkit::stage::executable(&dir.join("ssh"), script);
            Standin { program: program.to_string_lossy().into_owned(), dir }
        }

        fn started(&self) -> usize {
            std::fs::read_to_string(self.dir.join("count")).map(|text| text.lines().count()).unwrap_or(0)
        }

        fn pid(&self) -> i32 {
            std::fs::read_to_string(self.dir.join("pid")).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
        }
    }

    impl Drop for Standin {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    impl Standin {
        /// `Standin::new` for a test of both systems: on a Unix the script `body`, and on Windows the program of `on_windows` that does what the word `windows` says (`hold`, `fail:WORDS`, `blip:WORDS`).
        fn for_both(name: &str, body: &str, windows: &str) -> Standin {
            #[cfg(unix)]
            {
                let _ = windows;
                Standin::new(name, body)
            }
            #[cfg(windows)]
            {
                let _ = body;
                on_windows::standin(name, windows)
            }
        }
    }

    /// Waits for something to be so; the 30 s ceiling leaves headroom for a busy test machine while a quiet one finishes in milliseconds.
    fn until(what: &str, mut so: impl FnMut() -> bool) {
        let began = Instant::now();
        while !so() {
            assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "waited for {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[cfg(unix)]
    fn alive(pid: i32) -> bool {
        // SAFETY: signal 0 only asks whether the process is there.
        pid > 0 && unsafe { libc::kill(pid, 0) } == 0
    }

    #[cfg(windows)]
    fn alive(pid: i32) -> bool {
        pid > 0 && crate::os_process::is_alive(pid)
    }

    #[test]
    fn what_a_person_types_for_a_forward_is_one_port_or_two_and_the_one_here_is_not_a_low_one() {
        assert_eq!(parse_ports("3000"), Ok((3000, 3000)));
        assert_eq!(parse_ports(" 8080:80 "), Ok((8080, 80)));
        assert_eq!(parse_ports("3000:3000"), Ok((3000, 3000)));
        for not in ["", " ", "0", "65536", "-1", "3000:", ":80", "3000:0", "3e3", "http://x", "3000;ls", "3000 4000", "1:2:3", "٣٠٠٠"] {
            assert!(parse_ports(not).is_err(), "{not:?}");
        }
        // A port that only the administrator may listen on is refused here, where it is a port of this Mac.
        let error = parse_ports("80").unwrap_err();
        assert!(error.contains("administrator") && error.contains("8080:80"), "{error}");
        assert_eq!(parse_ports("8080:80"), Ok((8080, 80)));
        assert_eq!((port(0), port(1), port(65535), port(65536)), (None, Some(1), Some(65535), None));
    }

    #[test]
    fn a_port_here_is_free_until_something_holds_it_and_is_told_so() {
        let port = free_port();
        assert_eq!(local_free(port), Ok(()));
        let held = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
        let error = local_free(port).unwrap_err();
        assert!(error.contains(&port.to_string()) && error.contains("in use"), "{error}");
        assert!(taken(port));
        drop(held);
        assert_eq!(local_free(port), Ok(()));
        assert!(!taken(port));
        assert!(local_free(80).unwrap_err().contains("administrator"));
    }

    #[test]
    fn a_port_that_this_mac_serves_on_the_ipv6_loopback_is_not_free_for_a_forward() {
        // A machine with no IPv6 loopback has nothing to hold there, and nothing to test.
        let Ok(held) = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)) else { return };
        let port = held.local_addr().unwrap().port();
        let error = local_free(port).unwrap_err();
        assert!(error.contains(&port.to_string()) && error.contains("in use"), "{error}");
        drop(held);
        assert_eq!(local_free(port), Ok(()));
    }

    #[test]
    fn what_ssh_is_given_is_two_numbers_and_the_host_and_never_what_the_config_says_of_the_forward() {
        let mut devbox = machine("devbox");
        let args = args(&devbox, 3000, 8080);
        assert_eq!(
            args.join(" "),
            "-o BatchMode=yes -o ConnectTimeout=10 -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -o ExitOnForwardFailure=yes \
             -o ControlMaster=no -o ControlPath=none -o LogLevel=ERROR -N -T -L 127.0.0.1:3000:127.0.0.1:8080 -- me@devbox.example.com"
        );
        // The port the person gave for that computer comes first and the host last; nothing else of their options goes on.
        devbox.ssh_args = vec!["-o".into(), "ProxyCommand=evil".into(), "-i".into(), "key".into(), "-p".into(), "2222".into()];
        let args = super::args(&devbox, 3000, 3000);
        assert_eq!(&args[..2], ["-p", "2222"]);
        assert!(!args.iter().any(|word| word.contains("evil") || word == "-i" || word == "key"), "{args:?}");
        devbox.ssh_args = vec!["-p2222".into(), "-p".into(), "not a number".into()];
        assert_eq!(&super::args(&devbox, 3000, 3000)[..2], ["-p", "2222"]);
        devbox.ssh_args = vec!["-p".into(), "70000".into()];
        assert_eq!(super::args(&devbox, 3000, 3000)[0], "-o");
        assert_eq!(args.last().map(String::as_str), Some("me@devbox.example.com"));
        assert_eq!(args[args.len() - 2], "--");
        // The only words that come from a forward are the two numbers, in one argument.
        assert_eq!(args.iter().filter(|word| word.contains("3000")).count(), 1);
        assert_eq!(link(3000), "http://localhost:3000");
    }

    #[test]
    fn a_forward_is_listening_when_its_port_is_held_and_ends_with_the_computer() {
        let standin = Standin::for_both("listen", "exec sleep 600", "hold");
        let (local, name) = (free_port(), "fwd-listen");
        sync_with(&standin.program, UNIT, &machine(name), &[forward(name, local, 8080, true)]);
        until("it to start", || standin.started() == 1);
        assert_eq!(state(name, local), Some(State::Starting));
        // What ssh would have done: it holds the port. The forward looks at the port now and then by binding it for a moment (`taken`), and a bind of the
        // test's at that moment is refused: it is made again until the look is over.
        let held = {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
            loop {
                match TcpListener::bind((Ipv4Addr::LOCALHOST, local)) {
                    Err(error) if error.kind() == std::io::ErrorKind::AddrInUse && Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
                    other => break other.unwrap(),
                }
            }
        };
        until("it to be listening", || state(name, local) == Some(State::Listening));
        assert!(describe(name).contains(&format!("{local} -> 8080: listening")), "{}", describe(name));
        let said = std::fs::read_to_string(standin.dir.join("args")).unwrap();
        assert!(said.contains(&format!("-L 127.0.0.1:{local}:127.0.0.1:8080 -- me@devbox.example.com")), "{said}");
        assert!(!said.contains("rm -rf"), "the label of the forward is not for ssh: {said}");
        let pid = standin.pid();
        assert!(alive(pid));
        // The computer is let go of: the forward ends, and ssh with it.
        stop_machine(name);
        until("ssh to be gone", || !alive(pid));
        assert_eq!(state(name, local), None);
        drop(held);
    }

    #[test]
    fn a_port_that_is_taken_fails_once_and_is_made_when_it_is_asked_for_again() {
        let standin = Standin::for_both("taken", "echo 'bind [127.0.0.1]:1: Address already in use' >&2; exit 255", "fail:bind [127.0.0.1]:1: Address already in use");
        let (local, name) = (free_port(), "fwd-taken");
        // Something holds the port: ssh is not even started.
        let held = TcpListener::bind((Ipv4Addr::LOCALHOST, local)).unwrap();
        sync_with(&standin.program, Duration::from_millis(10), &machine(name), &[forward(name, local, local, true)]);
        until("it to fail", || matches!(state(name, local), Some(State::Failed(_))));
        let why = state(name, local).unwrap().why().unwrap().to_string();
        assert!(why.contains("in use") && why.contains(&local.to_string()), "{why}");
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(standin.started(), 0, "it does not try what it knows will say no");
        // The port is let go of, and the person asks again.
        drop(held);
        retry(name, local);
        // It says the port is in use although nothing has it now (the stand-in always does): that may be a blip, so it is started
        // once more after a pause, says it again, and is failed, and not tried a third time.
        until("it to fail again", || standin.started() == 2 && matches!(state(name, local), Some(State::Failed(_))));
        std::thread::sleep(Duration::from_millis(250));
        // MENDED (fix247): was 1: one more try after a blip, then Failed
        assert_eq!(standin.started(), 2);
        stop_machine(name);
    }

    #[test]
    fn a_forward_that_meets_a_blip_of_a_port_in_use_is_started_once_more_and_listens() {
        // ssh is told the port is in use although nothing has it: its bind came just as this program looked at the port by
        // binding it for an instant (`taken`, every `LOOK`). The stand-in says so the first time it is started (it counts its starts
        // in `count`, with builtins only) and holds on the second; the test is the one that holds the port, as in the test above.
        let standin = Standin::for_both(
            "blip",
            "n=0; while read -r line; do n=$((n+1)); done < \"${0%/*}/count\"\n\
             [ \"$n\" -ge 2 ] || { echo 'bind [127.0.0.1]:1: Address already in use' >&2; exit 255; }\n\
             exec sleep 600",
            "blip:bind [127.0.0.1]:1: Address already in use",
        );
        let (local, name) = (free_port(), "fwd-blip");
        sync_with(&standin.program, Duration::from_millis(10), &machine(name), &[forward(name, local, local, true)]);
        // On the way to the second start it is neither `Lost` (a connection that dropped) nor `Failed` (what a person must see to).
        until("ssh to be started once more", || {
            let now = state(name, local);
            assert!(!matches!(now, Some(State::Lost(_) | State::Failed(_))), "{now:?}");
            standin.started() >= 2
        });
        let held = {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
            loop {
                match TcpListener::bind((Ipv4Addr::LOCALHOST, local)) {
                    Err(error) if error.kind() == std::io::ErrorKind::AddrInUse && Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
                    other => break other.unwrap(),
                }
            }
        };
        until("it to be listening", || state(name, local) == Some(State::Listening));
        assert_eq!(standin.started(), 2);
        stop_machine(name);
        drop(held);
    }

    #[test]
    fn a_login_that_is_refused_is_failed_with_what_to_do_and_not_asked_again_and_again() {
        let standin = Standin::for_both("login", "echo 'me@devbox: Permission denied (publickey).' >&2; exit 255", "fail:me@devbox: Permission denied (publickey).");
        let (local, name) = (free_port(), "fwd-login");
        sync_with(&standin.program, Duration::from_millis(10), &machine(name), &[forward(name, local, local, true)]);
        until("it to fail", || matches!(state(name, local), Some(State::Failed(_))));
        assert!(state(name, local).unwrap().why().unwrap().contains("ssh-copy-id"));
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(standin.started(), 1);
        stop_machine(name);
    }

    #[test]
    fn a_forward_whose_ssh_ends_by_itself_is_made_again_after_a_pause_that_grows() {
        let standin = Standin::for_both("lost", "echo 'Connection reset by peer' >&2; exit 255", "fail:Connection reset by peer");
        let (local, name) = (free_port(), "fwd-lost");
        sync_with(&standin.program, Duration::from_millis(15), &machine(name), &[forward(name, local, local, true)]);
        until("three tries", || standin.started() >= 3);
        let state = state(name, local).unwrap();
        assert!(matches!(&state, State::Lost(why) if why.contains("Connection reset")) || state == State::Starting, "{state:?}");
        stop_machine(name);
        until("it to end", || super::state(name, local).is_none());
        let after = standin.started();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(standin.started(), after, "none is started once it is ended");
        assert_eq!((pause(1, UNIT), pause(2, UNIT), pause(3, UNIT), pause(6, UNIT), pause(40, UNIT)), (UNIT, UNIT * 2, UNIT * 4, UNIT * 30, UNIT * 30));
    }

    #[test]
    fn changing_a_host_or_ssh_port_retires_saved_and_browser_forwards_under_the_same_name() {
        let standin = Standin::for_both("destination", "exec sleep 600", "hold");
        let name = "fwd-destination";
        let mut target = machine(name);
        let port = free_port();
        let wanted = [forward(name, port, 8080, true)];
        sync_with(&standin.program, UNIT, &target, &wanted);
        until("the saved forward", || standin.started() == 1);
        let current = || runs().lock().unwrap_or_else(|p| p.into_inner()).iter()
            .find(|r| same(&r.machine, name) && !r.stopped()).cloned().unwrap();
        let saved = current();
        target.watch = !target.watch;
        sync_with(&standin.program, UNIT, &target, &wanted);
        assert!(!saved.stopped());
        target.host = "other.example.com".into();
        sync_with(&standin.program, UNIT, &target, &wanted);
        assert!(saved.stopped());
        let next = current();
        target.ssh_args = vec!["-p2222".into()];
        ensure_remote_port_with(&standin.program, UNIT, &target, 8080, &[]).unwrap();
        assert!(next.stopped());
        let browser = current();
        target.host = "third.example.com".into();
        ensure_remote_port_with(&standin.program, UNIT, &target, 8080, &[]).unwrap();
        assert!(browser.stopped());
        stop_machine(name);
    }

    #[test]
    fn the_forwards_that_are_on_are_the_ones_that_run_and_a_change_is_taken_up() {
        let standin = Standin::for_both("sync", "exec sleep 600", "hold");
        let name = "fwd-sync";
        let fast = Duration::from_millis(20);
        let (a, b, c) = (free_port(), free_port(), free_port());
        let devbox = machine(name);
        let all = vec![forward(name, a, a, true), forward(name, b, b, false), forward("another", c, c, true)];
        sync_with(&standin.program, fast, &devbox, &all);
        until("the one that is on", || standin.started() == 1);
        assert!(state(name, a).is_some());
        assert_eq!(state(name, b), None, "a forward that is off is not made");
        assert_eq!(state(name, c), None, "nor is that of another computer");
        // Asked again with the same, it is not made twice.
        sync_with(&standin.program, fast, &devbox, &all);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(standin.started(), 1);
        // The other is switched on and the first is taken out of the file.
        let now = vec![forward(name, b, b, true)];
        sync_with(&standin.program, fast, &devbox, &now);
        until("the first to end and the other to start", || state(name, a).is_none() && standin.started() == 2);
        assert!(state(name, b).is_some());
        // Its port there is changed: it is made again with the new one.
        sync_with(&standin.program, fast, &devbox, &[forward(name, b, 9999, true)]);
        until("it to be made again", || standin.started() == 3);
        assert!(std::fs::read_to_string(standin.dir.join("args")).unwrap().contains(&format!("127.0.0.1:{b}:127.0.0.1:9999")));
        stop_machine(name);
        until("none to run", || describe(name).is_empty());
    }

    #[test]
    fn remote_port_maps_to_a_local_browser_url_and_starts_an_ssh_forward_on_demand() {
        let standin = Standin::for_both("auto-browser", "exec sleep 600", "hold");
        let name = "fwd-auto-browser";
        let fast = Duration::from_millis(20);
        let devbox = machine(name);
        let configured_local = free_port();
        let forwards = vec![forward(name, configured_local, 3000, false)];

        // A configured mapping (even if off) is used when its local port is free, and started on demand.
        let url = local_url_for_remote_port_with(&standin.program, fast, &devbox, 3000, &forwards).unwrap();
        assert_eq!(url, format!("http://127.0.0.1:{configured_local}"));
        until("the on-demand forward to start", || standin.started() == 1);
        let said = std::fs::read_to_string(standin.dir.join("args")).unwrap();
        assert!(said.contains(&format!("-L 127.0.0.1:{configured_local}:127.0.0.1:3000 -- me@devbox.example.com")), "{said}");

        // Asking again for the same remote port reuses the running tunnel without starting a second ssh.
        let url_again = local_url_for_remote_port_with(&standin.program, fast, &devbox, 3000, &forwards).unwrap();
        assert_eq!(url_again, url);
        assert_eq!(standin.started(), 1);

        // `sync_with` does not tear down an on-demand Browser panel tunnel when syncing config forwards.
        sync_with(&standin.program, fast, &devbox, &forwards);
        assert!(state(name, configured_local).is_some());

        // Routing loopback and bare-port URLs for the Browser panel rewrites them to the forwarded 127.0.0.1 URL.
        assert_eq!(
            route_browser_url_with(&standin.program, UNIT, Some(&devbox), &forwards, "http://localhost:3000/app?x=1#top").unwrap(),
            format!("http://127.0.0.1:{configured_local}/app?x=1#top")
        );
        assert_eq!(
            route_browser_url_with(&standin.program, UNIT, Some(&devbox), &forwards, ":3000/health").unwrap(),
            format!("http://127.0.0.1:{configured_local}/health")
        );
        assert_eq!(
            route_browser_url_with(&standin.program, UNIT, Some(&devbox), &forwards, &format!("127.0.0.1:{configured_local}/ready")).unwrap(),
            format!("http://127.0.0.1:{configured_local}/ready")
        );
        assert_eq!(
            route_browser_url_with(&standin.program, UNIT, Some(&devbox), &forwards, "https://cursor.com/docs").unwrap(),
            "https://cursor.com/docs"
        );

        stop_machine(name);
        until("none to run", || describe(name).is_empty());
    }

    // Stays on Unix: what is tested is the `ETXTBSY` that a program gets while a write descriptor is open on it, which only a Unix says; a Windows refuses with a sharing violation, and that is a failure of another kind.
    #[cfg(unix)]
    #[test]
    fn a_forward_whose_ssh_is_briefly_busy_at_the_start_waits_it_out_and_runs() {
        let standin = Standin::new("busy", "exec sleep 600");
        let (local, name) = (free_port(), "fwd-busy");
        // An open write descriptor on the executable makes `spawn` fail with `ETXTBSY` until the holder closes it,
        // just as a concurrent `fork` in another thread does before its `exec`.
        let busy = std::fs::OpenOptions::new().write(true).open(&standin.program).unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            drop(busy);
        });
        sync_with(&standin.program, UNIT, &machine(name), &[forward(name, local, local, true)]);
        until("ssh to start once the write descriptor closes", || standin.started() == 1);
        release.join().unwrap();
        stop_machine(name);
        until("it to end", || state(name, local).is_none());
    }
}
