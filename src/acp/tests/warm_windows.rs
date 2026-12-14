//! A warm adapter on Windows (`acp/warm.rs`; `warm.rs` of this folder is the same on a Unix, where the holder listens on a Unix socket, and here it listens on the loopback socket of
//! `os_socket`, whose key is in a file of the person's own folder): the adapter of an agent that was started and asked `initialize` before a Thread wanted it, held, and taken by
//! the Thread that starts as that one would. What is proved here is what only a Windows can show: that the holder and the Thread find one another by the file and the loopback,
//! that the adapter and the program that holds it start with no window of a console, that the adapter goes with its holder however the holder ends (told by an adapter that does
//! not read its input, so that the end of its input is not what ended it), that a holder ends with its window, and that the key file of a window that was killed is not trusted.
//!
//! Every adapter is this test program again, run for ONE test (`the_stand_in_adapter`, as `start_windows.rs` and `adapter_job.rs` do it): none is a real agent. What takes a real
//! agent (its real answer time, a real login) is not shown here. A process is started for each, so time is the real clock, with the slack that `testkit::slack_for` gives under load.

use super::*;
use crate::acp::warm::{self, Hold, code};
use crate::os_process::{self, Pid};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

/// What the stand-in answers to `initialize`: the one answer that a Thread goes on with.
const ANSWER: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}"#;

/// The test that is run again as the stand-in adapter, and the word that makes it one.
const THE_ADAPTER: &str = "acp::tests::warm_windows::the_stand_in_adapter";
const SPEAKS: &str = "stand-in-adapter-speaks";

/// The test that is the program that is killed, and the variable that says where it works.
const THE_HOLDER: &str = "acp::tests::warm_windows::the_holder_that_is_killed";
const KILLED: &str = "CURSIO_TEST_WARM_HOLDER_KILLED";

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// The stand-in adapter, when it is asked to be one by `SPEAKS` among the words of its command line (a plain run of the test does nothing). It notes in the file of `log=` its own
/// number, whether it has a console window, and each line that it is given; reads the first line, takes `after=` milliseconds to answer it, and answers it; and then keeps every
/// line, for as long as its input is open. `once=FILE` makes it answer the first time only (it makes the file), and say nothing for far longer than a test waits when the file is
/// there: so a Thread that was given an adapter of its own, where it was to take the held one, hears no answer. `deaf=1` makes it stop reading its input after the answer, so that
/// only the system's ending of it, and not the end of its input, can make it end. `probe=1` makes it note its number and its window and end, as a program that only says how it was started.
#[test]
fn the_stand_in_adapter() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleWindow() -> isize;
    }
    let words: Vec<String> = std::env::args().collect();
    let Some(at) = words.iter().position(|word| word == SPEAKS) else { return };
    let setting = |name: &str| words[at + 1..].iter().find_map(|word| word.strip_prefix(name)?.strip_prefix('=')).map(str::to_string);
    let log = setting("log").map(PathBuf::from);
    let note = |line: String| {
        use std::io::Write as _;
        if let Some(log) = &log {
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(log).expect("the log opens");
            writeln!(file, "{line}").expect("the log is written");
        }
    };
    // SAFETY: only asks the system for the console window of this program.
    let window = unsafe { GetConsoleWindow() } != 0;
    note(format!("PID {}", std::process::id()));
    note(format!("WINDOW {window}"));
    if setting("probe").is_some() {
        return;
    }
    let mut first = String::new();
    if std::io::stdin().read_line(&mut first).unwrap_or(0) == 0 {
        std::process::exit(1);
    }
    note(format!("LINE {}", first.trim_end()));
    let after = Duration::from_millis(setting("after").and_then(|ms| ms.parse().ok()).unwrap_or(0));
    let wait = match setting("once") {
        Some(marker) if Path::new(&marker).exists() => Duration::from_secs(300),
        Some(marker) => {
            let _ = std::fs::write(marker, b"started");
            after
        }
        None => after,
    };
    std::thread::sleep(wait);
    // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!("\n{ANSWER}");
    if setting("deaf").is_some() {
        std::thread::sleep(Duration::from_secs(300));
        return;
    }
    let mut line = String::new();
    loop {
        line.clear();
        match std::io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => note(format!("LINE {}", line.trim_end())),
        }
    }
    note("ENDED".to_string());
}

/// The command of a stand-in adapter that notes what happens to it in `log`, takes `after` milliseconds to answer, and is told more by `settings` (`once=FILE`, `deaf=1`).
fn adapter(log: &Path, after: u64, settings: &[String]) -> Vec<String> {
    let this = std::env::current_exe().expect("the test program");
    let mut command: Vec<String> = [this.to_string_lossy().as_ref(), "--exact", THE_ADAPTER, "--nocapture", "--test-threads=1", SPEAKS].map(str::to_string).to_vec();
    command.push(format!("log={}", log.display()));
    command.push(format!("after={after}"));
    command.extend(settings.iter().cloned());
    command
}

/// The options of a Thread of the stand-in `command`, as a pane that is a person's makes them.
fn options_for(command: Vec<String>) -> Options {
    Options { command, cwd: std::env::temp_dir(), interactive: true, chat: true, name: Some("Stand-in".to_string()), ..options(true) }
}

/// What the Thread says first to this agent: the line that a started engine says, and the holder was asked for.
fn first_line(options: &Options) -> String {
    crate::acp::engine::first_request(&options.command, options.name.as_deref(), options.omp_rpc, options.interactive, options.client_terminal)
}

/// The recipe of the start of `options`, as the holder and the Thread make it.
fn recipe_of(options: &Options) -> u64 {
    let start = cli::Start { command: &options.command, cwd: &options.cwd, omp_rpc: false, accounts: &crate::accounts::accounts_dir(), own: &|name| std::env::var_os(name).is_some(), direct: true };
    warm::recipe_of(&cli::agent_command(&start).cmd)
}

/// A folder of this test's own, made.
fn folder(test: &str) -> PathBuf {
    let folder = crate::testkit::scratch::fresh(test);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// Waits until `ready` says so, looking every 10 ms; a test that waits for what never comes fails with `what`.
fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The lines that the stand-in noted in `log`.
fn noted(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log).unwrap_or_default().lines().map(str::to_string).collect()
}

/// The numbers of the adapters that were started, one for each start, in the order of their starts.
fn started_in(log: &Path) -> Vec<Pid> {
    noted(log).iter().filter_map(|line| line.strip_prefix("PID ")?.parse().ok()).collect()
}

/// A holder that runs on a thread of the test.
struct Holder {
    socket: PathBuf,
    let_go: Option<mpsc::Sender<()>>,
    thread: std::thread::JoinHandle<i32>,
}

/// Starts a holder of the adapter that `options` names, as the program `cursio acp --warm` does, but on a thread of this test, with its socket in a folder of the test's own.
fn hold(options: Options) -> Holder {
    let (let_go, asked) = mpsc::channel();
    let mut holder = hold_until(options, asked);
    holder.let_go = Some(let_go);
    holder
}

/// `hold`, that is let go of by what `asked` says, and by nothing else (the window of a holder says it when it is gone).
fn hold_until(options: Options, asked: mpsc::Receiver<()>) -> Holder {
    let name = format!("t{}-{}.sock", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let socket = warm::socket_in(&folder("warm-windows-holders"), &name);
    let hold = Hold { options, socket: socket.clone() };
    let thread = std::thread::spawn(move || warm::hold_with(hold, asked, false));
    Holder { socket, let_go: None, thread }
}

impl Holder {
    /// Waits until the adapter has answered and can be taken (its key file is there and the door takes a hand), and says how long that took; None where the holder ended without.
    fn ready(&self) -> Option<Duration> {
        let began = Instant::now();
        let until = began + crate::testkit::slack_for(Duration::from_secs(30));
        loop {
            // The file is there from the moment the door is bound, and the door listens a moment after that. A hand that is let in and has nothing to say is let go of by the holder
            // (`read_hello`), which goes on waiting, so one connection of this test's own, shut at once, is how it is known that the door listens.
            if self.socket.exists() && crate::os_socket::connect_quickly(&self.socket).is_ok() {
                return Some(began.elapsed());
            }
            if self.thread.is_finished() {
                return None;
            }
            assert!(Instant::now() < until, "the holder neither answered nor ended");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The window lets go of it, and what the holder ended with.
    fn let_go(mut self) -> i32 {
        if let Some(let_go) = self.let_go.take() {
            let _ = let_go.send(());
        }
        self.joined()
    }

    /// What the holder ended with, where it ends without being asked to (its Thread left, its window is gone).
    fn ended_with(self) -> i32 {
        self.joined()
    }

    /// The holder's end, waited for as long as an end may take, with the slack of a loaded machine: a holder that does not end is a failure that says so.
    fn joined(self) -> i32 {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while !self.thread.is_finished() {
            assert!(Instant::now() < until, "the holder did not end");
            std::thread::sleep(Duration::from_millis(10));
        }
        self.thread.join().expect("the holder ended by itself")
    }
}

/// What the Thread's side of a start makes of an agent: every event the engine is given until the agent ends or `within` passes, as lines of words, and how long the answer
/// to the first line took.
struct Run {
    events: Vec<String>,
    answered_after: Option<Duration>,
}

/// Starts the Thread's agent as `cli::start_agent_in` does, with the offer to take the adapter held at `socket` when there is one, and waits for the answer to its first line.
/// The input is closed then, as the engine's letting go of the agent closes it, and what is left is heard to the end.
fn run_thread(options: &Options, socket: Option<&Path>) -> Run {
    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    if let Some(socket) = socket {
        warm::offer(socket.to_path_buf());
        warm::arm(options);
    }
    let accounts = crate::accounts::accounts_dir();
    let start = cli::Start { command: &options.command, cwd: &options.cwd, omp_rpc: false, accounts: &accounts, own: &|name| std::env::var_os(name).is_some(), direct: true };
    let agent = cli::start_agent_in(&start, &tx, &backlog).expect("the stand-in starts");
    let began = Instant::now();
    let within = crate::testkit::slack_for(Duration::from_secs(30));
    let mut events = Vec::new();
    let mut answered_after = None;
    agent.to.send(first_line(options)).expect("the stand-in is read");
    let mut open = true;
    loop {
        match rx.recv_timeout(within) {
            Ok(Ev::Gone(code)) => {
                events.push(format!("gone {code:?}"));
                open = false;
                break;
            }
            Ok(event) => {
                let answers = matches!(&event, Ev::Agent(Message::Response { id, .. }) if *id == json!(1));
                events.push(format!("{event:?}"));
                if answers {
                    answered_after = Some(began.elapsed());
                    break;
                }
            }
            Err(_) => panic!("the agent said nothing in {within:?}: {events:?}"),
        }
    }
    let cli::Agent { to, .. } = agent;
    drop(to);
    // An agent that has ended already has nothing more to say.
    if open {
        loop {
            match rx.recv_timeout(within) {
                Ok(Ev::Gone(code)) => {
                    events.push(format!("gone {code:?}"));
                    break;
                }
                Ok(event) => events.push(format!("{event:?}")),
                Err(_) => panic!("the agent did not end in {within:?}: {events:?}"),
            }
        }
    }
    Run { events, answered_after }
}

// ---- what a held adapter is, and what taking it saves

/// The point of it all, on Windows: an adapter that takes 0.8 s to answer `initialize` has paid that while the screen was quiet, and the Thread that takes it has the answer without
/// starting an adapter of its own, through the key file and the loopback. The stand-in answers the first time that it is started and says nothing when it is started again, which is
/// what a Thread that did not take the held one would hear: an answer that the Thread hears is the held adapter's. Only one adapter was started, and it is gone with the Thread.
#[test]
fn a_thread_that_takes_a_held_adapter_hears_the_answer_where_a_start_of_its_own_would_hear_none() {
    let dir = folder("warm-windows-take");
    let (log, started) = (dir.join("log"), dir.join("started"));
    let once = format!("once={}", started.display());
    let options = options_for(adapter(&log, 800, std::slice::from_ref(&once)));
    let holder = hold(options_for(adapter(&log, 800, std::slice::from_ref(&once))));
    let paid = holder.ready().expect("the adapter answered");
    assert!(paid >= Duration::from_millis(750), "the stand-in takes 0.8 s: the holder was ready after {paid:?}");
    assert_eq!(noted(&log).iter().filter(|line| line.starts_with("LINE ")).collect::<Vec<_>>(), [&format!("LINE {}", first_line(&options))], "what the adapter was given while it was held");

    let run = run_thread(&options, Some(&holder.socket));
    assert!(run.answered_after.is_some(), "the answer came, and a second start of the adapter would not have given it: {:?}", run.events);
    assert_eq!(holder.ended_with(), code::TAKER_LEFT, "the Thread left, and the holder with it");
    let numbers = started_in(&log);
    assert_eq!(numbers.len(), 1, "one adapter was started, the holder's, and the Thread's own start was not made: {:?}", noted(&log));
    until("the adapter was still running after the Thread that had it left", || !os_process::exists(numbers[0]));
}

/// A Thread whose start is not the one the holder was started for is refused, and starts cold, and the adapter that was held is ended with the holder. Three ways of being another:
/// the folder it works in (the recipe), the first line it would say, and the recipe that a program of another kind makes.
#[test]
fn a_thread_that_would_start_the_agent_another_way_is_refused_and_starts_cold() {
    // The folder.
    let dir = folder("warm-windows-refused");
    let log = dir.join("log");
    let holder = hold(options_for(adapter(&log, 0, &[])));
    holder.ready().expect("the adapter answered");
    let mut other = options_for(adapter(&log, 0, &[]));
    other.cwd = dir.clone();
    let run = run_thread(&other, Some(&holder.socket));
    assert_eq!(holder.ended_with(), code::STALE, "the holder was told that the Thread would start another way");
    assert!(run.answered_after.is_some(), "the Thread started the adapter itself and heard it: {:?}", run.events);
    assert_eq!(started_in(&log).len(), 2, "the holder's adapter, and the Thread's own: {:?}", noted(&log));

    // The first line, and the recipe, said straight to the door.
    let options = options_for(adapter(&log, 0, &[]));
    let recipe = recipe_of(&options);
    for (what, line, recipe) in [
        ("another first line", r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":2}}"#.to_string(), recipe),
        ("another recipe", first_line(&options), recipe.wrapping_add(1)),
    ] {
        let holder = hold(options_for(adapter(&log, 0, &[])));
        holder.ready().expect("the adapter answered");
        let socket = holder.socket.clone();
        assert!(warm::take_from(&socket, &line, recipe).is_err(), "{what} was given the adapter");
        assert_eq!(holder.ended_with(), code::STALE, "{what}");
        assert!(!socket.exists(), "{what}: the key file of an ended holder is gone");
    }
}

/// A holder that the window lets go of ends its adapter and takes its key file away: nothing is left of it. The adapter does not read its input, so its end is not the end of
/// its input but what the holder made of it (`end_adapter`).
#[test]
fn a_holder_that_is_let_go_of_ends_an_adapter_that_does_not_listen_and_leaves_no_key_file() {
    let dir = folder("warm-windows-let-go");
    let log = dir.join("log");
    let holder = hold(options_for(adapter(&log, 0, &["deaf=1".to_string()])));
    holder.ready().expect("the adapter answered");
    let socket = holder.socket.clone();
    let numbers = started_in(&log);
    assert_eq!(numbers.len(), 1);
    assert!(os_process::is_group_alive(numbers[0]), "the adapter runs while it is held");
    assert_eq!(holder.let_go(), code::LET_GO);
    assert!(!socket.exists(), "the key file of a holder that is gone is gone");
    until("the adapter that the holder let go of is still running", || !os_process::is_group_alive(numbers[0]));
}

/// A holder whose window is gone ends with it, and the adapter with the holder: the window is watched by the handle of its program, which says that it ended where a number
/// is never changed on Windows (`ParentWatch`), and what is held in the meantime is not let go of.
#[test]
fn a_holder_whose_window_is_gone_lets_go_of_its_adapter_and_ends() {
    let dir = folder("warm-windows-window");
    let log = dir.join("log");
    // The window is a program that waits for a line that nobody says, until it is ended.
    let mut window = Command::new(std::env::current_exe().expect("the test program"))
        .args(["--exact", THE_ADAPTER, "--nocapture", "--test-threads=1", SPEAKS])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("a program to be the window");
    let watch = os_process::ParentWatch::of_program(window.id());
    assert!(!watch.is_gone(), "a window that runs is not gone");
    let holder = hold_until(options_for(adapter(&log, 0, &["deaf=1".to_string()])), warm::watch_window(watch));
    holder.ready().expect("the adapter answered");
    std::thread::sleep(Duration::from_millis(800));
    assert!(!holder.thread.is_finished(), "a holder whose window is there stays held");
    let numbers = started_in(&log);
    assert_eq!(numbers.len(), 1);
    assert!(os_process::is_group_alive(numbers[0]));

    window.kill().expect("the window is ended");
    let _ = window.wait();
    let began = Instant::now();
    assert_eq!(holder.ended_with(), code::LET_GO, "the holder was let go of by the end of its window");
    println!("the holder ended {:?} after its window", began.elapsed());
    until("the adapter was still running after its holder ended", || !os_process::is_group_alive(numbers[0]));
}

/// The program that is killed: a holder, as the program `cursio acp --warm` makes one, and the adapter that it holds. Run as a test of its own it does nothing; the test below
/// starts this binary again for it, with `KILLED` set to the folder that it works in. It says that it holds by making the file `up`, and waits for as long as the test that started
/// it takes to kill it.
#[test]
fn the_holder_that_is_killed() {
    let Some(dir) = std::env::var_os(KILLED).map(PathBuf::from) else { return };
    let log = dir.join("log");
    let (let_go, asked) = mpsc::channel();
    let hold = Hold { options: options_for(adapter(&log, 0, &["deaf=1".to_string()])), socket: warm::socket_in(&dir, "killed.sock") };
    let socket = hold.socket.clone();
    let holder = std::thread::spawn(move || warm::hold_with(hold, asked, false));
    until("the adapter was held", || socket.exists());
    let part = dir.join("up.part");
    std::fs::write(&part, b"up").expect("the file is written");
    std::fs::rename(&part, dir.join("up")).expect("and put in its place");
    std::thread::sleep(Duration::from_secs(120));
    drop((let_go, holder));
}

/// The program that is killed, and what it leaves, ended whatever happens to the test.
struct Victim {
    program: std::process::Child,
    adapter: Pid,
}

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
        if self.adapter > 0 {
            let _ = os_process::kill_hard_group(self.adapter);
        }
    }
}

/// A holder whose program is killed outright (`TerminateProcess`, which nothing of it answers) leaves no adapter: the adapter's group is in a job that the holder holds, and the system
/// ends every program of a job when the last handle of it is closed, which is when the holder is gone, however it went. This is a holder that ends without the signals that a Unix has
/// for it, and the window that crashed, and the holder that was killed with it, leave nothing of the agent.
#[test]
fn nothing_of_a_held_adapter_is_left_after_the_holder_is_killed_outright() {
    let dir = folder("warm-windows-killed");
    let mut command = Command::new(std::env::current_exe().expect("the test program"));
    command
        .args(["--exact", THE_HOLDER, "--nocapture", "--test-threads=1"])
        .env(KILLED, &dir)
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(dir.join("said")).expect("a file for what it says"))
        .stderr(Stdio::null());
    let program = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(5))).expect("this test program starts again");
    let mut victim = Victim { program, adapter: 0 };
    until("the program that is to be killed has not held an adapter", || {
        if let Ok(Some(ended)) = victim.program.try_wait() {
            panic!("the program that is to be killed ended by itself ({ended:?}): {}", std::fs::read_to_string(dir.join("said")).unwrap_or_default());
        }
        dir.join("up").exists()
    });
    let numbers = started_in(&dir.join("log"));
    assert_eq!(numbers.len(), 1, "one adapter is held");
    victim.adapter = numbers[0];
    assert!(os_process::is_group_alive(victim.adapter), "the adapter runs");

    victim.program.kill().expect("it is killed");
    let ended = victim.program.wait().expect("and waited for");
    assert_eq!(ended.code(), Some(1), "it was ended by `TerminateProcess` and did not end by itself: {ended:?}");
    until("the adapter was still running after the program that held it was killed outright", || !os_process::is_group_alive(victim.adapter));
    // It is gone, and its number is nobody's.
    victim.adapter = 0;
}

// ---- no window of a console

/// The adapter is started with a console that has no window (the stand-in says it of itself), and so is the program that holds it: `login_command` asks the system for no window and for
/// a group of its own, and runs the program itself, where a Unix runs the person's login shell, which a Windows has none of.
#[test]
fn the_adapter_and_the_program_that_holds_it_start_with_no_console_window() {
    let dir = folder("warm-windows-console");
    // The adapter, started by the holder as a Thread's would be.
    let held = dir.join("held");
    let holder = hold(options_for(adapter(&held, 0, &[])));
    holder.ready().expect("the adapter answered");
    assert!(noted(&held).iter().any(|line| line == "WINDOW false"), "the adapter had a window of a console: {:?}", noted(&held));
    holder.let_go();

    // The program that holds it, started by the window as `warm_watch` starts it.
    let probe = dir.join("probe");
    let program = std::env::current_exe().expect("the test program");
    let args: Vec<String> = ["--exact", THE_ADAPTER, "--nocapture", "--test-threads=1", SPEAKS, &format!("log={}", probe.display()), "probe=1"].map(str::to_string).to_vec();
    let mut command = warm::login_command(&program, &args, &dir).expect("a program to start");
    assert_eq!(command.get_program(), program.as_os_str(), "no shell stands between the window and the holder");
    assert_eq!(command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect::<Vec<_>>(), args, "its words are as they were given");
    assert_eq!(command.get_current_dir(), Some(dir.as_path()));
    let mut child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(5))).expect("it starts");
    let ended = child.wait().expect("and ends");
    assert!(ended.success(), "{ended:?}");
    assert!(noted(&probe).iter().any(|line| line == "WINDOW false"), "the program that holds the adapter had a window of a console: {:?}", noted(&probe));
}

// ---- a key file that is not to be trusted

/// The key file of a window that was killed stays where it was made, in the person's folder, and names a port that the system may have given to another program since. It is not
/// trusted: the program that wrote it is asked after first, and one that is gone is what a port that nobody listens at is, at once, without the key being said to whoever has the port
/// now; the count of the holders takes the file away; and a Thread that was offered it starts cold and hears the same as one that was offered none.
#[test]
fn the_key_file_of_a_holder_that_was_killed_is_not_trusted_and_the_thread_starts_cold() {
    let dir = folder("warm-windows-stale");
    // A number that no program has: the one of a program that ended.
    let gone = i32::MAX as u32 - 3;
    assert_eq!(os_process::seen(gone as Pid), Some(false), "nothing runs under the number that the test took for a program that is gone");
    let socket = warm::socket_in(&dir, &format!("claude-{gone}.sock"));
    // A stranger holds the port that the file names, as a program that was given it since would.
    let stranger = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).expect("a port");
    stranger.set_nonblocking(true).expect("a listener that does not wait");
    crate::os_socket::loopback::leave_a_key_file_of_a_program_that_is_gone(&socket, gone, &stranger).expect("a key file");

    let began = Instant::now();
    let options = options_for(adapter(&dir.join("log"), 0, &[]));
    let refused = warm::take_from(&socket, &first_line(&options), recipe_of(&options));
    assert!(refused.is_err(), "the key file of a program that is gone was trusted");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(1500)), "it took {:?} to be told so", began.elapsed());
    assert_eq!(stranger.accept().map(|_| ()).map_err(|error| error.kind()), Err(std::io::ErrorKind::WouldBlock), "the key was said to whoever has the port now");

    let cold = run_thread(&options, Some(&socket));
    assert!(cold.answered_after.is_some(), "the Thread started the adapter itself: {:?}", cold.events);
    assert_eq!(started_in(&dir.join("log")).len(), 1, "the one that the Thread started");
    assert_eq!(warm::held_in(&dir), Vec::<(String, u32)>::new(), "a key file of a program that is gone is not a holder");
    assert!(!socket.exists(), "and it is taken away by the count");
}

/// The holders that are there are counted from their key files (`cursio doctor`), and a key file whose holder is gone is taken away by the count: this program's own is a holder
/// that runs, and a name that is none of a holder's is left alone.
#[test]
fn the_held_adapters_are_counted_from_their_key_files_and_one_with_no_holder_is_taken_away() {
    let dir = folder("warm-windows-count");
    let mine = std::process::id();
    std::fs::write(dir.join(format!("claude-{mine}.sock")), b"{}").expect("a file");
    std::fs::write(dir.join("opencode-2147483644.sock"), b"{}").expect("a file");
    std::fs::write(dir.join("not-a-key-file.txt"), b"").expect("a file");
    assert_eq!(warm::held_in(&dir), [("claude".to_string(), mine)]);
    assert!(!dir.join("opencode-2147483644.sock").exists(), "a key file whose program is gone was left");
    assert!(dir.join("not-a-key-file.txt").exists(), "a file that is no key file was taken away");
}

/// Where a holder listens on Windows: a folder of the person's own in the data folder, made where it is not there, and named by the agent and the number of the holder's program.
#[test]
fn a_holder_listens_in_the_folder_of_the_person_and_is_named_by_its_agent_and_its_program() {
    let socket = warm::socket_for("claude", 4242);
    assert_eq!(socket, crate::config::data_dir().join("warm").join("claude-4242.sock"));
    assert!(socket.parent().expect("a folder").is_dir(), "the folder was made");
    assert_eq!(socket.parent(), Some(warm::warm_folder().as_path()));
}
