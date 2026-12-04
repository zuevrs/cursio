//! The far ends of the hostile tests of a Computer's wire (`night_computer_wire_hostile`): a stand-in for ssh that does one hostile thing
//! to the line before the far end speaks, a far end that a test writes byte by byte, and a real server of this build behind a filter that
//! does one hostile thing to what it says. Nothing here starts a real agent, a program in a pane or a person's shell: the stand-in is a
//! small script of `sh`, and the real server has no pane (a pane is a pseudo-terminal, and the tests that open one are not run here).

use super::*;
use crate::config::MachineConfig;
use alacritty_terminal::term::Config;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use std::io::Read as _;
use std::sync::atomic::AtomicUsize;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
#[cfg(unix)]
use crate::testkit::stage;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

/// The computer of every test here, as the config would name it.
pub(super) fn machine() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "me@devbox.example.com".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// What the person's window knows of a pane that the server runs.
pub(super) fn info(id: u32) -> PaneInfo {
    crate::testkit::wire::pane_info_for_test(id)
}

/// What a server of this build says first, as bytes on the wire: its number, and the panes it runs.
pub(super) fn welcome_bytes(server_id: u64, panes: Vec<PaneInfo>) -> Vec<u8> {
    wire::control(&Reply::Welcome {
        version: wire::VERSION,
        server_id,
        pid: 1,
        panes,
        chat_tokens: true,
        parent_panes: Vec::new(),
        plugins: false,
        manager: true,
        wake: None,
        park: true,
        reads: wire::reads(),
        build: None,
    })
}

/// The line that a far end says when it is ready, and what follows it: a welcome, and then nothing, with the line held open (what a
/// server that has nothing to say does). `$D` is the folder of the stand-in. The `cat` that reads what the window says is no `exec`: the
/// shell keeps its own end of the line while `cat` waits, and `exec cat >/dev/null` closes it at once, so that the window sees the far end
/// hang up the moment it has said welcome (a race that the first tests lost now and then, as one that is hurried does).
#[cfg(unix)]
pub(super) const READY_THEN_WELCOME: &str = "printf 'cursio-stdio-ready 2\\n'; cat \"$D/welcome.bin\"; cat >/dev/null; exit 0";

/// The number of this try of the stand-in, in `$n` (one for the first, a file in `$D` keeps the count): a stand-in that is not the same on
/// each try, as a computer that is mended meanwhile is not.
#[cfg(unix)]
pub(super) const TRY: &str = "n=$(cat \"$D/n\" 2>/dev/null || echo 0); n=$((n+1)); echo $n > \"$D/n\"";

/// The name of the environment switch that makes a stand-in end at once, before it does anything: the first run of a new program (see
/// `StandIn::new`), which is made only to have the system look at it.
#[cfg(unix)]
const WARM_SWITCH: &str = "CURSIO_STAND_IN_WARM";

/// The number that a script keeps in the file `path` (`TRY`), 0 where the file is not there yet. The script truncates the file and writes the
/// number a moment later, and a busy machine can fail a read for a moment too: a test that took either for "never started" counted no start at
/// all (`0 starts of the far end in 4.5 s`, in a run of the whole suite with every program started late), so the file is read again until it
/// holds a number.
pub(super) fn count_in(path: &Path) -> usize {
    let until = Instant::now() + slack_for(Duration::from_secs(1));
    loop {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                if let Ok(count) = text.trim().parse() {
                    return count;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return 0,
            Err(_) => {}
        }
        if Instant::now() >= until {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Whether the process `pid` is still there (`kill` with no signal).
#[cfg(unix)]
pub(super) fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process exists; nothing is sent.
    unsafe { libc::kill(pid, 0) == 0 }
}

/// A stand-in for ssh: a script in a folder of its own, put there whole (`stage::executable`), and what it reads there (the welcome
/// of the server it pretends to be).
#[cfg(unix)]
pub(super) struct StandIn {
    dir: Scratch,
    program: PathBuf,
}

#[cfg(unix)]
impl StandIn {
    /// The script `body`, run as `sh` runs a file, for a server that has the number `server_id` and runs `panes`. It is given the folder as
    /// `$D` and its own process number is written to `$D/pid` first (a test looks that a ghost of it is not left).
    #[cfg(unix)]
    pub(super) fn new(name: &str, server_id: u64, panes: Vec<PaneInfo>, body: &str) -> StandIn {
        let dir = Scratch::new(&format!("hostile-{name}"));
        let folder = dir.create().to_path_buf();
        std::fs::write(folder.join("welcome.bin"), welcome_bytes(server_id, panes)).expect("the welcome is written");
        let script = format!(
            "#!/bin/sh\n[ -z \"${WARM_SWITCH}\" ] || exit 0\nD='{}'\necho $$ > \"$D/pid.tmp\"; mv \"$D/pid.tmp\" \"$D/pid\"\n{body}\n",
            folder.display()
        );
        let program = stage::executable(&folder.join("ssh"), script);
        // The system looks at a program the first time it is run, one at a time over the whole Mac (0.2 s for a script, and sixteen scripts
        // started together began up to 3 s late), and that look is part of the start that a window waits for: a stand-in that is run for the
        // first time inside a call that has 2 s of patience may not have begun when the call is over, and its `pid` is not there to read. The
        // first run is made here, ending at once, so that the look is paid in the time of the test and not out of the patience of the call.
        stage::first_run_with(&program, |command| {
            command.env(WARM_SWITCH, "1");
        });
        StandIn { dir, program }
    }

    /// A stand-in for a far end that says `before` first, and is then the server (see `READY_THEN_WELCOME`).
    #[cfg(unix)]
    pub(super) fn after(name: &str, before: &str) -> StandIn {
        StandIn::new(name, 7, vec![info(7)], &format!("{before}\n{READY_THEN_WELCOME}"))
    }

    pub(super) fn program(&self) -> &str {
        self.program.to_str().expect("a path of text")
    }

    pub(super) fn folder(&self) -> &Path {
        self.dir.path()
    }

    /// How many times it was started (the file of `TRY`, read by `count_in`).
    pub(super) fn tries(&self) -> usize {
        count_in(&self.folder().join("n"))
    }

    /// The process number of its last start, if it began.
    pub(super) fn pid(&self) -> Option<i32> {
        std::fs::read_to_string(self.folder().join("pid")).ok().and_then(|text| text.trim().parse().ok())
    }

    /// A file in the stand-in's folder (a text for the script to say), as bytes.
    pub(super) fn put(&self, name: &str, bytes: impl AsRef<[u8]>) {
        std::fs::write(self.folder().join(name), bytes).expect("the file is written");
    }

    /// The way a window reaches a computer through it: ssh's own arguments, the wait for the ready line that the window gives, how long a
    /// server found has to answer the greeting, and what is looked for again and again on the pace given.
    pub(super) fn reach(&self, ready_within: Duration, greeting: Duration, pace: Pace) -> Reach {
        let connect = crate::testkit::remote::connector_through(self.program(), &machine(), ready_within);
        Reach { existing: connect.clone(), start: connect, give_up: GIVE_UP_REMOTE, greeting, pace, host: machine().host }
    }

    /// The first connection, as `Session::remote` makes it (without the system's `tailscale` that it asks after a failure).
    pub(super) fn session(&self, ready_within: Duration, pace: Pace) -> std::io::Result<Closing> {
        self.session_greeted(ready_within, GREETING_REMOTE, pace)
    }

    pub(super) fn session_greeted(&self, ready_within: Duration, greeting: Duration, pace: Pace) -> std::io::Result<Closing> {
        let reach = self.reach(ready_within, greeting, pace);
        let stream = (reach.start)()?;
        Session::over(stream, true, Some(reach)).map(Closing)
    }
}

/// A session that is closed when the test ends, a pass or a failure alike: a far one looks for its computer for ever otherwise.
pub(super) struct Closing(pub Session);

impl std::ops::Deref for Closing {
    type Target = Session;

    fn deref(&self) -> &Session {
        &self.0
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// A far end that a test writes: every connection runs `play(number, what it says, what it hears)`, after the window's hello has been
/// read. The number is the connection's, from 0.
pub(super) struct Scripted {
    pub connect: Connector,
    pub connects: Arc<AtomicUsize>,
}

type Play = dyn Fn(usize, UnixStream, BufReader<UnixStream>) + Send + Sync;

pub(super) fn scripted(play: impl Fn(usize, UnixStream, BufReader<UnixStream>) + Send + Sync + 'static) -> Scripted {
    let connects = Arc::new(AtomicUsize::new(0));
    let play: Arc<Play> = Arc::new(play);
    let connect: Connector = {
        let connects = connects.clone();
        Arc::new(move || {
            let (window, server) = UnixStream::pair()?;
            let number = connects.fetch_add(1, Ordering::SeqCst);
            let play = play.clone();
            std::thread::Builder::new().name("a scripted far end".into()).spawn(move || {
                let write = server.try_clone().expect("the far end's side twice");
                let mut read = BufReader::new(server);
                // A window's first word is its hello; what is said back is the test's.
                if wire::read_raw(&mut read).is_err() {
                    return;
                }
                play(number, write, read);
            })?;
            Ok(window)
        })
    };
    Scripted { connect, connects }
}

impl Scripted {
    /// A session on a computer across the network that is asked after when it has been quiet for `quiet` and cut when it has not answered
    /// within `answer`.
    pub(super) fn session(&self, quiet: Duration, answer: Duration) -> Closing {
        self.try_session(quiet, answer, GREETING_REMOTE).expect("a welcome was said")
    }

    pub(super) fn try_session(&self, quiet: Duration, answer: Duration, greeting: Duration) -> std::io::Result<Closing> {
        let reach = Reach {
            existing: self.connect.clone(),
            start: self.connect.clone(),
            give_up: GIVE_UP_REMOTE,
            greeting,
            pace: Pace::Far { quiet, answer },
            host: machine().host,
        };
        let stream = (self.connect)()?;
        Session::over(stream, true, Some(reach)).map(Closing)
    }
}

/// What is done to the bytes that a real server says, on their way to the window.
#[derive(Clone, Debug)]
pub(super) enum Filter {
    /// What the server says, as it says it.
    Straight,
    /// One byte at a time: a line that is a slow loris, a whole conversation of it.
    OneByte,
    /// Whatever arrives within a moment of each other is written together: several frames in one read.
    Glued,
    /// The window is hung up on after this many bytes: a line that drops in the middle of a frame.
    CutAfter(usize),
    /// About this many bytes in a second and no more, from the first byte to the last: a line that is slow and goes on, as a throttled pipe
    /// is. The valve stops it within a hundredth of a second, and what was not passed waits behind it. The speed is counted on the clock
    /// and not on the pauses of the thread that passes the bytes (`slow_piece`): a loaded machine wakes that thread late, and a line whose
    /// speed fell with the machine's would be a drip, which the window rightly cuts as a silent one (b983).
    Slow(usize),
}

/// A real server of this build with no pane, and a way to a window that goes through a `Filter` that a test can change.
pub(super) struct RealFar {
    server: Arc<crate::server::Server>,
    next: Arc<Mutex<Option<Filter>>>,
    /// While it is set, nothing that the server says is passed on, and all of it is when it is let go: a line that is silent for a while.
    pub valve: Arc<AtomicBool>,
    pub connect: Connector,
    pub connects: Arc<AtomicUsize>,
    /// How many bytes the line has carried to the window, over every connection: counted where the filter hands them to the window's end, so a byte
    /// that is held back (`valve`) or that a hostile filter cuts is not in it. A test that asks how much of what a server said got through reads
    /// this, and not the clock of a line that a loaded machine slows (b722).
    pub carried: Arc<AtomicUsize>,
    ends: Arc<Mutex<Vec<UnixStream>>>,
}

impl RealFar {
    pub(super) fn new(filter: Filter) -> RealFar {
        let server = crate::server::Server::new(false);
        let next: Arc<Mutex<Option<Filter>>> = Arc::default();
        let valve = Arc::new(AtomicBool::new(false));
        let connects = Arc::new(AtomicUsize::new(0));
        let carried = Arc::new(AtomicUsize::new(0));
        let ends: Arc<Mutex<Vec<UnixStream>>> = Arc::default();
        let connect: Connector = {
            let (server, next, valve, connects, ends, carried) = (server.clone(), next.clone(), valve.clone(), connects.clone(), ends.clone(), carried.clone());
            Arc::new(move || {
                let (window, line_window) = UnixStream::pair()?;
                let (line_server, serving) = UnixStream::pair()?;
                connects.fetch_add(1, Ordering::SeqCst);
                {
                    let mut kept = lock(&ends);
                    kept.push(line_window.try_clone()?);
                    kept.push(line_server.try_clone()?);
                }
                let served = server.clone();
                std::thread::Builder::new().name("a real server serves".into()).spawn(move || served.serve(serving))?;
                let (down_from, down_to) = (line_server.try_clone()?, line_window.try_clone()?);
                let filter = lock(&next).take().unwrap_or_else(|| filter.clone());
                let (valve, carried) = (valve.clone(), carried.clone());
                std::thread::Builder::new().name("the line, down".into()).spawn(move || pass_down(down_from, down_to, filter, valve, carried))?;
                std::thread::Builder::new().name("the line, up".into()).spawn(move || {
                    let (mut from, mut to) = (line_window, line_server);
                    let _ = std::io::copy(&mut from, &mut to);
                    let _ = to.shutdown(std::net::Shutdown::Both);
                })?;
                Ok(window)
            })
        };
        RealFar { server, next, valve, connect, connects, carried, ends }
    }

    /// The next connection alone is filtered like this; the ones after it as they were.
    pub(super) fn once(&self, filter: Filter) {
        *lock(&self.next) = Some(filter);
    }

    /// Nothing is passed from the server to the window while this is on.
    pub(super) fn silent(&self, on: bool) {
        self.valve.store(on, Ordering::SeqCst);
    }

    /// The server's own number.
    pub(super) fn server(&self) -> &Arc<crate::server::Server> {
        &self.server
    }

    /// A session on it as a computer across the network.
    pub(super) fn session(&self, quiet: Duration, answer: Duration) -> std::io::Result<Closing> {
        let reach = Reach {
            existing: self.connect.clone(),
            start: self.connect.clone(),
            give_up: GIVE_UP_REMOTE,
            greeting: GREETING_REMOTE,
            pace: Pace::Far { quiet, answer },
            host: machine().host,
        };
        let stream = (self.connect)()?;
        Session::over(stream, true, Some(reach)).map(Closing)
    }

    /// The line goes down on every connection that is open now.
    pub(super) fn hang_up(&self) {
        for end in lock(&self.ends).drain(..) {
            let _ = end.shutdown(std::net::Shutdown::Both);
        }
    }
}

impl Drop for RealFar {
    fn drop(&mut self) {
        self.valve.store(false, Ordering::SeqCst);
        self.hang_up();
    }
}

/// What the line does to what the server says, until either end is gone. What the server says is read as it comes and written when the
/// filter lets it: a moment of looking in between, so that a valve that is let go is noticed whether or not the server says more.
fn pass_down(mut from: UnixStream, mut to: UnixStream, filter: Filter, valve: Arc<AtomicBool>, carried: Arc<AtomicUsize>) {
    let mut buffer = [0_u8; 4096];
    let mut passed = 0_usize;
    let mut queue: Vec<u8> = Vec::new();
    let mut since: Option<Instant> = None;
    let _ = from.set_read_timeout(Some(Duration::from_millis(15)));
    loop {
        let idle = match from.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                since.get_or_insert_with(Instant::now);
                queue.extend_from_slice(&buffer[..read]);
                false
            }
            Err(error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => true,
            Err(_) => break,
        };
        if queue.is_empty() || valve.load(Ordering::SeqCst) {
            continue;
        }
        // What the window's end took is counted (`RealFar::carried`) once it has taken it.
        let mut hand = |bytes: &[u8]| {
            let result = to.write_all(bytes);
            if result.is_ok() {
                carried.fetch_add(bytes.len(), Ordering::SeqCst);
            }
            result
        };
        let written = match &filter {
            Filter::Straight => hand(&std::mem::take(&mut queue)),
            Filter::OneByte => std::mem::take(&mut queue).iter().try_for_each(|byte| {
                std::thread::sleep(Duration::from_micros(40));
                hand(&[*byte])
            }),
            Filter::Glued => {
                if idle || queue.len() > 64 * 1024 || since.is_some_and(|at| at.elapsed() >= Duration::from_millis(20)) {
                    since = None;
                    hand(&std::mem::take(&mut queue))
                } else {
                    Ok(())
                }
            }
            Filter::CutAfter(most) => {
                let piece: Vec<u8> = std::mem::take(&mut queue);
                let room = most.saturating_sub(passed);
                let now = &piece[..piece.len().min(room)];
                passed += now.len();
                let result = hand(now);
                if passed >= *most {
                    let _ = to.shutdown(std::net::Shutdown::Both);
                    let _ = from.shutdown(std::net::Shutdown::Both);
                    return;
                }
                result
            }
            Filter::Slow(rate) => {
                let mut result = Ok(());
                // The first piece of what is waiting is a hundredth of a second of the line, the ones after it as much as the time that really passed.
                let mut slice = (*rate / 100).max(1);
                while !queue.is_empty() && !valve.load(Ordering::SeqCst) {
                    let piece: Vec<u8> = queue.drain(..queue.len().min(slice)).collect();
                    result = hand(&piece);
                    if result.is_err() {
                        break;
                    }
                    let passed_at = Instant::now();
                    std::thread::sleep(Duration::from_millis(10));
                    slice = slow_piece(*rate, passed_at.elapsed());
                }
                result
            }
        };
        if written.is_err() {
            break;
        }
    }
    let _ = to.shutdown(std::net::Shutdown::Both);
}

/// How many bytes a line of `rate` bytes a second brings in `waited`, the time that really passed since its last piece (at least one byte, so that a
/// line that is waiting goes on). The pause that a thread asks for is no measure of it: a thread of a loaded Mac, or one that the system has put in
/// the background, is woken 150 ms after the 10 ms it asked, and a piece of a hundredth of a second every 160 ms is a drip of a sixteenth of the speed
/// (b983). Counted so, the line brings `rate` on average from its first byte to its last, whatever the machine does with its sleeps.
pub(super) fn slow_piece(rate: usize, waited: Duration) -> usize {
    usize::try_from(rate as u128 * waited.as_micros() / 1_000_000).unwrap_or(usize::MAX).max(1)
}

/// The most that a window's own thread waits for in any of its calls on a session (it asks what the link is, types, asks for something and
/// asks whether the computer answers), over `rounds` rounds of them all. Measured on the wall clock, because a wait that hangs uses no CPU.
pub(super) fn longest_call(session: &Session, rounds: usize) -> Duration {
    let mut longest = Duration::ZERO;
    let mut timed = |call: &dyn Fn()| {
        let began = Instant::now();
        call();
        longest = longest.max(began.elapsed());
    };
    for _ in 0..rounds {
        timed(&|| drop(session.condition()));
        timed(&|| { std::hint::black_box(session.is_quiet()); });
        timed(&|| { std::hint::black_box(session.round_trip()); });
        timed(&|| { std::hint::black_box(session.input(1, b"x")); });
        timed(&|| session.request(&Request::List));
        timed(&|| { std::hint::black_box(session.server_id()); });
    }
    longest
}

/// The same measured five times and the smallest taken: one long call that a loaded machine made (a thread that was not run for a
/// while) is not a call that hangs, and a call that hangs is long every time.
#[cfg(unix)]
pub(super) fn longest_call_least(session: &Session) -> Duration {
    (0..5).map(|_| longest_call(session, 50)).min().unwrap_or_default()
}

/// Waits until `done` says so, for as long as `wait`, and in the meantime makes every call that a window's own thread makes on a
/// session, over and over: whether `done` came, and the longest that any one of those calls took.
pub(super) fn watch_calls(session: &Session, wait: Duration, mut done: impl FnMut() -> bool) -> (bool, Duration) {
    let until = Instant::now() + wait;
    let mut longest = Duration::ZERO;
    loop {
        longest = longest.max(longest_call(session, 1));
        if done() {
            return (true, longest);
        }
        if Instant::now() >= until {
            return (false, longest);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A quarter of a second: a call of the window's own thread that waited this long was HELD, and not stalled. What a call can be held for is a
/// pause before a try (a far computer is looked for again after 0.75 s at the least, `pause_before`), the quiet of a line (0.6 s to 5 s in
/// these tests) or a frame that is not whole, and a call that waited for one of them waits for all of it, so a quarter of a second is a third
/// of the shortest. It is no bound for ONE run: a loaded machine stalls a call by 130 ms and more (the crowd of the gate of r123 did), and
/// `never_held` is what reads it.
pub(super) const HELD: Duration = Duration::from_millis(250);

/// How many times `never_held` makes a scenario before it believes a long call.
const TRIES: usize = 3;

/// Makes `scenario` (a whole test: the far end, the session, the calls and everything that it asserts) up to `TRIES` times and passes as soon
/// as one of them had no call of the window's own thread that waited for `held` or longer; the scenario answers with the longest call that
/// it saw. A call that the machine stalled (a thread that was not run for a while, a process that was held still) is long in ONE run, and a
/// call that waits for what a thread of the session waits for (a pause, a frame that is not whole, a lock that is kept across them) is long
/// in EVERY run, so the first quick run is the proof that nothing held it, and a scenario that is quick the first time is made once. What the
/// scenario asserts besides is asserted in each try and fails at once (`what` says where the calls were made).
pub(super) fn never_held(held: Duration, what: &str, mut scenario: impl FnMut() -> Duration) {
    let mut seen = Vec::with_capacity(TRIES);
    for _ in 0..TRIES {
        let longest = scenario();
        if longest < held {
            return;
        }
        seen.push(longest);
    }
    panic!("a call of the window's own thread waited for {seen:?} in each of {TRIES} tries {what} (a call that waits for {held:?} is held)");
}

/// When the session last heard a whole frame from its server.
pub(super) fn heard_at(session: &Session) -> Instant {
    lock(&session.shared.pulse).heard
}

/// Waits until `done` says so, for as long as `wait` stretched by the slack of the machine (a deadline that only ends a state that never comes, and
/// no pace: every caller asks for something to HAPPEN, none for it not to). Whether it did.
pub(super) fn within(wait: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + slack_for(wait);
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The links that were told, in their order.
pub(super) fn links(news: &mut UnboundedReceiver<News>) -> Vec<Condition> {
    std::iter::from_fn(|| news.try_recv().ok())
        .filter_map(|item| match item {
            News::Link(condition) => Some(condition),
            _ => None,
        })
        .collect()
}

/// A pane of the window that a session feeds: the sink, and what it is told.
pub(super) fn pane_of(session: &Session, pane: u32) -> (Arc<Sink>, UnboundedReceiver<Incoming>) {
    let (tx, rx) = unbounded();
    let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
    let term = Term::new(Config::default(), &GridSize { cols: 80, rows: 24 }, proxy.clone());
    let sink = Sink::new(Arc::new(FairMutex::new(term)), proxy);
    session.register(pane, sink.clone());
    (sink, rx)
}

/// What the pane has been told of its connection so far, in its order: `reconnecting`, `reconnected`, `lost`.
pub(super) fn told(rx: &mut UnboundedReceiver<Incoming>) -> Vec<&'static str> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|item| match item {
            Incoming::Reconnecting => Some("reconnecting"),
            Incoming::Reconnected => Some("reconnected"),
            Incoming::Lost => Some("lost"),
            _ => None,
        })
        .collect()
}

/// The text of the first rows of a pane's screen.
pub(super) fn screen_of(sink: &Sink) -> String {
    use alacritty_terminal::index::{Column, Line};
    let term = sink.term.lock();
    (0..term.screen_lines() as i32)
        .map(|line| (0..term.columns()).map(|column| term.grid()[Line(line)][Column(column)].c).collect::<String>().trim_end().to_string())
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_call_is_believed_only_when_each_of_the_three_tries_has_it() {
        let mut made = 0;
        never_held(HELD, "a quick scenario", || {
            made += 1;
            Duration::from_millis(1)
        });
        assert_eq!(made, 1, "a scenario that is quick is made once");
        let mut made = 0;
        never_held(HELD, "a stalled one", || {
            made += 1;
            if made == 1 { Duration::from_secs(2) } else { Duration::from_millis(1) }
        });
        assert_eq!(made, 2, "one stall is no hold");
        let mut made = 0;
        let held = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            never_held(HELD, "a held one", || {
                made += 1;
                HELD
            })
        }));
        assert!(held.is_err(), "a call that waits as long as `held` in every try is a call that is held");
        assert_eq!(made, 3, "three tries are made before a long call is believed");
    }
}
