//! A warm adapter (`build226`, `acp/warm.rs`): the adapter of an agent that was started and asked `initialize` before a Thread wanted it, held, and taken by
//! the Thread that starts as that one would. What is proved here: a Thread that takes it hears the answer to its first line at once, where a cold start waits
//! for the adapter's start; the holder says `initialize` and nothing else; the line that a Thread says first is the one the holder was started for (the
//! engine's own, `first_request`); and every way that holding goes wrong ends in the start that was there before. How such an end is told in the Thread,
//! and that the agent is left cold afterwards, is `warm_fails.rs`. The window's side is `workspace::warm_watch`.
//!
//! Every adapter here is a shell that says what an adapter says, in a folder of the test's own: none is a real agent. A process is started, so time is the real
//! clock, with the slack that `testkit::slack_for` gives under load.

use super::*;
use crate::acp::warm::{self, Hold, code};
use crate::config::ChatTools;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

/// What the stand-in answers to `initialize`: the one answer that a Thread goes on with.
pub(super) const ANSWER: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}"#;

/// How long the stand-in takes to answer `initialize`: the wait that a held adapter has already paid when a Thread comes for it.
const SLOW: &str = "1.5";

/// How long the stand-in takes that is not to answer in the time of a test: far more than the 30 s that a Thread waits for an answer.
const NEVER: &str = "100";

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// A name that nothing else made, for a file of this test's own in the temporary folder.
pub(super) fn scratch(test: &str, what: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-warm-test-{}-{}-{test}-{what}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_file(&path);
    path
}

/// The command of a stand-in adapter: it keeps the first line it is given in `log`, takes `init_after` seconds to answer it, answers it, and then runs `rest`.
pub(super) fn adapter(init_after: &str, answer: &str, log: &Path, rest: &str) -> Vec<String> {
    let script = format!(
        "IFS= read -r first || exit 1; printf '%s\\n' \"$first\" >> '{log}'; sleep {init_after}; printf '%s\\n' '{answer}'; {rest}",
        log = log.display()
    );
    vec!["sh".to_string(), "-c".to_string(), script]
}

/// What a stand-in does after its answer, as a script: keep every line it is given, for as long as its input is open.
pub(super) fn keeps(log: &Path) -> String {
    format!("while IFS= read -r line; do printf '%s\\n' \"$line\" >> '{}'; done", log.display())
}

/// The options of a Thread of the stand-in `command`, as a pane that is a person's makes them.
pub(super) fn options_for(command: Vec<String>) -> Options {
    Options { command, cwd: std::env::temp_dir(), interactive: true, chat: true, name: Some("Stand-in".to_string()), ..options(true) }
}

/// What the Thread says first to this agent: the line that a started engine says, and the holder was asked for.
pub(super) fn first_line(options: &Options) -> String {
    crate::acp::engine::first_request(&options.command, options.name.as_deref(), options.omp_rpc, options.interactive, options.client_terminal)
}

/// A holder that runs on a thread of the test.
pub(super) struct Holder {
    pub(super) socket: PathBuf,
    let_go: mpsc::Sender<()>,
    thread: std::thread::JoinHandle<i32>,
}

/// Starts a holder of the adapter that `options` names, as the program `cursio acp --warm` does, but on a thread of this test.
pub(super) fn hold(options: Options) -> Holder {
    // SAFETY: geteuid cannot fail.
    let uid = unsafe { libc::geteuid() };
    let name = format!("t{}-{}.sock", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let socket = warm::socket_in(&std::env::temp_dir(), uid, &name);
    let (let_go, asked) = mpsc::channel();
    let hold = Hold { options, socket: socket.clone() };
    let thread = std::thread::spawn(move || warm::hold_with(hold, asked, false));
    Holder { socket, let_go, thread }
}

impl Holder {
    /// Waits until the adapter has answered and can be taken (its socket is there and takes a hand), and says how long that took; None where the holder ended without.
    pub(super) fn ready(&self) -> Option<Duration> {
        let began = Instant::now();
        let until = began + crate::testkit::slack_for(Duration::from_secs(30));
        loop {
            // The file is there from the moment the socket is bound, and the door listens a moment after that: a Thread that came in between was refused (6 runs of 6,000, 30 at a
            // time, said `the connection was refused` to both of two Threads). A hand that is let in and has nothing to say is let go of by the door (`read_hello`), which goes on
            // waiting, so one connection of this test's own, shut at once, is how it is known that the door listens.
            if self.socket.exists() && std::os::unix::net::UnixStream::connect(&self.socket).is_ok() {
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
    pub(super) fn let_go(self) -> i32 {
        let _ = self.let_go.send(());
        self.joined()
    }

    /// What the holder ended with, where it ends without being asked to.
    pub(super) fn ended_with(self) -> i32 {
        self.joined()
    }

    /// The holder's end, waited for as long as an end may take, with the slack of a loaded machine: a holder that does not end is a failure that says so, and not a test that
    /// stands for ever (b2797: one stood for nine minutes, joined with no deadline).
    fn joined(self) -> i32 {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        while !self.thread.is_finished() {
            assert!(Instant::now() < until, "the holder did not end");
            std::thread::sleep(Duration::from_millis(10));
        }
        self.thread.join().expect("the holder ended by itself")
    }
}

/// What the Thread's side of a start makes of an agent: every event the engine is given until the agent ends or `within` passes, as lines of words, and how
/// long the answer to the first line took.
pub(super) struct Run {
    pub(super) events: Vec<String>,
    pub(super) answered_after: Option<Duration>,
}

/// Starts the Thread's agent as `cli::start_agent_in` does, with the offer to take the adapter held at `socket` when there is one, and says `lines` to it after
/// the first line, one at a time, each when the one before has been answered (a request is answered by the response with its number; a line with no number
/// is not waited for). The input is closed then. `Gone` ends the run.
pub(super) fn run_thread(options: &Options, socket: Option<&Path>, lines: &[&str]) -> Run {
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
    let say = |line: String, id: Option<u64>, events: &mut Vec<String>, answered_after: &mut Option<Duration>| {
        agent.to.send(line).expect("the stand-in is read");
        let Some(id) = id else { return true };
        loop {
            match rx.recv_timeout(within) {
                Ok(Ev::Gone(code)) => {
                    events.push(format!("gone {code:?}"));
                    return false;
                }
                Ok(event) => {
                    let answers = matches!(&event, Ev::Agent(Message::Response { id: got, .. }) if *got == json!(id));
                    events.push(format!("{event:?}"));
                    if answers {
                        answered_after.get_or_insert_with(|| began.elapsed());
                        return true;
                    }
                }
                Err(_) => panic!("the agent said nothing in {within:?}: {events:?}"),
            }
        }
    };
    let mut open = say(first_line(options), Some(1), &mut events, &mut answered_after);
    for line in lines {
        if !open {
            break;
        }
        let id = serde_json::from_str::<Value>(line).ok().and_then(|value| value.get("id").and_then(Value::as_u64));
        open = say((*line).to_string(), id, &mut events, &mut answered_after);
    }
    // The input is closed, as the engine's letting go of the agent closes it, and what is left is heard to the end.
    let cli::Agent { to, .. } = agent;
    drop(to);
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

// ---- the first line

/// The line that the holder says first and the Thread compares is the line that an engine says first, byte for byte, for every kind of agent that the cards
/// tell apart. A word of `initialize` that the engine learns (a capability that one card has) and `first_request` does not would make every taking stale, and
/// this is where that is seen: `first_request` and the engine's `initialize` are one function.
#[test]
fn the_first_line_a_holder_says_is_the_one_an_engine_says_first_for_each_kind_of_agent() {
    let commands: [(&[&str], Option<&str>); 5] = [
        (&["npx", "-y", "@agentclientprotocol/claude-agent-acp@0.99.0"], Some("Claude Code")),
        (&["opencode", "acp"], Some("OpenCode")),
        (&["cursor-agent", "acp"], Some("Cursor Agent")),
        (&["/opt/fake/agent", "--acp"], None),
        (&["gemini", "--experimental-acp"], Some("Gemini CLI")),
    ];
    for (command, name) in commands {
        for (interactive, client_terminal) in [(true, false), (false, false), (true, true)] {
            let make = || Options {
                command: command.iter().map(|word| word.to_string()).collect(),
                name: name.map(str::to_string),
                client_terminal,
                ..options(interactive)
            };
            let says: Vec<String> = Engine::new(make())
                .on(Ev::Start, Duration::ZERO)
                .into_iter()
                .filter_map(|out| match out {
                    Out::Agent(line) => Some(line),
                    _ => None,
                })
                .collect();
            assert_eq!(says.first().map(String::as_str), Some(first_line(&make()).as_str()), "{command:?} interactive {interactive} terminal {client_terminal}");
        }
    }
}

// ---- what a held adapter is, and what taking it saves

/// The point of it all: an adapter that takes 1.5 s to answer `initialize` has paid that while the screen was quiet, and the Thread that takes it has the answer
/// without starting an adapter of its own. The same Thread started cold waits for it. The two see the same events, so the engine goes on from the answer as it
/// always did.
///
/// That the answer came without a wait is told by what the Thread would have had to wait for, and not by a time (b2671: "under 700 ms" failed at a load of fifteen
/// to twenty, where the hand-over alone is slow, and a bound of seconds would pass a Thread that waited for the adapter's start). The holder takes only the same
/// command, so the one stand-in is slow the first time it is started, which is the holder's, and never answers when it is started again, which is what a Thread
/// that did not take the held one would do: an answer that the Thread hears is the held adapter's.
#[test]
fn a_thread_that_takes_a_held_adapter_hears_the_answer_where_a_cold_start_waits_for_the_adapter() {
    let log = scratch("quick", "log");
    let started = scratch("quick", "started");
    let once = format!("$(if [ -e '{started}' ]; then echo {NEVER}; else : > '{started}'; echo {SLOW}; fi)", started = started.display());
    let options = options_for(adapter(&once, ANSWER, &log, &keeps(&log)));
    let holder = hold(options_for(adapter(&once, ANSWER, &log, &keeps(&log))));
    let paid = holder.ready().expect("the adapter answered");
    assert!(paid >= Duration::from_millis(1400), "the stand-in takes 1.5 s: the holder was ready after {paid:?}");

    let warm = run_thread(&options, Some(&holder.socket), &[]);
    assert!(warm.answered_after.is_some(), "the answer came, and a second start of the adapter would not have given it: {:?}", warm.events);
    assert_eq!(holder.ended_with(), code::TAKER_LEFT, "the Thread left, and the holder with it");

    let own = options_for(adapter(SLOW, ANSWER, &log, &keeps(&log)));
    let cold = run_thread(&own, None, &[]);
    let slow = cold.answered_after.expect("the answer came");
    assert!(slow >= Duration::from_millis(1400), "a cold start waits for the adapter's own start: {slow:?}");
    assert_eq!(warm.events, cold.events, "the engine hears the same of a taken adapter and of a started one");
    let _ = std::fs::remove_file(&log);
    let _ = std::fs::remove_file(&started);
}

/// The holder says `initialize` and nothing else: what the stand-in was given while it was held is that one line, and it is the line a Thread says first. The
/// Thread that takes it then talks to the adapter as it always did, every line of it in the order it was said.
#[test]
fn a_held_adapter_is_asked_initialize_and_nothing_else_until_a_thread_takes_it() {
    let log = scratch("only-init", "log");
    let options = options_for(adapter("0", ANSWER, &log, &keeps(&log)));
    let holder = hold(options_for(adapter("0", ANSWER, &log, &keeps(&log))));
    holder.ready().expect("the adapter answered");
    // A held adapter is waited on for as long as a person might take to look at the screen: nothing is said to it in that time.
    std::thread::sleep(Duration::from_millis(400));
    let held = std::fs::read_to_string(&log).unwrap_or_default();
    assert_eq!(held.lines().collect::<Vec<_>>(), [first_line(&options).as_str()], "what the adapter was given while it was held");

    let next = r#"{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"s1"}}"#;
    let run = run_thread(&options, Some(&holder.socket), &[next]);
    assert!(run.answered_after.is_some());
    // Once the Thread has it, its lines reach the adapter: the first (which the adapter has had) is not said again.
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    assert_eq!(said.lines().collect::<Vec<_>>(), [first_line(&options).as_str(), next], "the adapter was given the first line once, and then the Thread's own");
    holder.ended_with();
    let _ = std::fs::remove_file(&log);
}

/// A first line that is not the one held is written as it is, and the adapter's answer to the held one is not given: the adapter answers what it is written. (The
/// offer is made from the options' own `first_request`, so this is the way that a start that says something else to its agent goes.)
#[test]
fn a_first_line_that_is_not_the_one_held_is_written_as_it_is() {
    let log = scratch("other-first", "log");
    let options = options_for(adapter("0", ANSWER, &log, &keeps(&log)));
    let holder = hold(options_for(adapter("0", ANSWER, &log, &keeps(&log))));
    holder.ready().expect("the adapter answered");

    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    warm::offer(holder.socket.clone());
    warm::arm(&options);
    let accounts = crate::accounts::accounts_dir();
    let start = cli::Start { command: &options.command, cwd: &options.cwd, omp_rpc: false, accounts: &accounts, own: &|name| std::env::var_os(name).is_some(), direct: true };
    let agent = cli::start_agent_in(&start, &tx, &backlog).expect("the stand-in starts");
    let other = r#"{"jsonrpc":"2.0","id":7,"method":"something/else","params":{}}"#;
    agent.to.send(other.to_string()).expect("read");
    std::thread::sleep(Duration::from_millis(500));
    let said = std::fs::read_to_string(&log).unwrap_or_default();
    assert_eq!(said.lines().collect::<Vec<_>>(), [first_line(&options).as_str(), other], "the line was written as it was said");
    // And what the adapter answered to the held line was not given as an answer to the Thread's.
    assert!(rx.try_iter().all(|event| !matches!(&event, Ev::Agent(Message::Response { id, .. }) if *id == json!(1))), "the held answer was given to a line that is not the one it answered");
    drop(agent);
    holder.ended_with();
    let _ = std::fs::remove_file(&log);
}

// ---- what is refused, and what is let go of

/// A Thread that would say another first line than the one the holder was started for is refused, and the adapter that was held is ended with the holder: it
/// is not one that anything may take any more.
#[test]
fn a_thread_that_would_say_another_first_line_is_refused_and_the_held_adapter_ends() {
    let log = scratch("stale-line", "log");
    let options = options_for(adapter("0", ANSWER, &log, &keeps(&log)));
    let holder = hold(options_for(adapter("0", ANSWER, &log, &keeps(&log))));
    holder.ready().expect("the adapter answered");
    let recipe = warm::recipe_of(&cli::agent_command(&cli::Start { command: &options.command, cwd: &options.cwd, omp_rpc: false, accounts: &crate::accounts::accounts_dir(), own: &|name| std::env::var_os(name).is_some(), direct: true }).cmd);
    let socket = holder.socket.clone();
    let refused = warm::take_from(&socket, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":2}}"#, recipe);
    assert!(refused.is_err(), "another first line was taken");
    assert_eq!(holder.ended_with(), code::STALE);
    assert!(!socket.exists(), "the socket of an ended holder is gone");
    let _ = std::fs::remove_file(&log);
}

/// A Thread that would start another program, in another folder or with another environment than the held adapter was started with is refused: the recipe is the
/// whole of how a spawn would have been made.
#[test]
fn a_thread_that_would_start_the_agent_another_way_is_refused_whatever_its_first_line() {
    let log = scratch("stale-recipe", "log");
    let options = options_for(adapter("0", ANSWER, &log, &keeps(&log)));
    let holder = hold(options_for(adapter("0", ANSWER, &log, &keeps(&log))));
    holder.ready().expect("the adapter answered");
    let start = cli::Start { command: &options.command, cwd: &options.cwd, omp_rpc: false, accounts: &crate::accounts::accounts_dir(), own: &|name| std::env::var_os(name).is_some(), direct: true };
    let recipe = warm::recipe_of(&cli::agent_command(&start).cmd);
    let refused = warm::take_from(&holder.socket.clone(), &first_line(&options), recipe.wrapping_add(1));
    assert!(refused.is_err(), "a start of another kind was given the adapter");
    assert_eq!(holder.ended_with(), code::STALE);
    let _ = std::fs::remove_file(&log);
}

/// What makes two starts one: the program and its arguments, the folder and the variables that Cursio decides. Where the process was started from (`PATH`, which a
/// pane's shell and a login shell run by the window make unlike, and `CURSIO_BIN`) is not part of it.
#[test]
fn the_recipe_of_a_start_ignores_where_the_process_was_started_from_and_nothing_else() {
    let make = |program: &str, folder: &str, env: &[(&str, &str)]| {
        let mut command = std::process::Command::new(program);
        command.arg("--acp").current_dir(folder);
        for (name, value) in env {
            command.env(name, value);
        }
        warm::recipe_of(&command)
    };
    let base = make("/opt/fake/agent", "/tmp", &[("A", "1")]);
    assert_eq!(base, make("/opt/fake/agent", "/tmp", &[("A", "1"), ("PATH", "/usr/bin"), ("CURSIO_BIN", "/x/cursio")]), "PATH and CURSIO_BIN say where it was started from");
    assert_ne!(base, make("/opt/fake/other", "/tmp", &[("A", "1")]), "another program");
    assert_ne!(base, make("/opt/fake/agent", "/var", &[("A", "1")]), "another folder");
    assert_ne!(base, make("/opt/fake/agent", "/tmp", &[("A", "2")]), "another value");
    assert_ne!(base, make("/opt/fake/agent", "/tmp", &[("A", "1"), ("B", "1")]), "another variable");
    assert_ne!(base, make("/opt/fake/agent", "/tmp", &[]), "a variable less");
}

/// Two Threads that come for the one adapter at once: exactly one has it. The other is told no (or finds the door shut) in no time, and starts cold.
#[test]
fn two_threads_that_come_for_one_adapter_at_once_are_not_both_given_it() {
    let log = scratch("two", "log");
    let options = options_for(adapter("0", ANSWER, &log, &keeps(&log)));
    let holder = hold(options_for(adapter("0", ANSWER, &log, &keeps(&log))));
    holder.ready().expect("the adapter answered");
    let start = cli::Start { command: &options.command, cwd: &options.cwd, omp_rpc: false, accounts: &crate::accounts::accounts_dir(), own: &|name| std::env::var_os(name).is_some(), direct: true };
    let recipe = warm::recipe_of(&cli::agent_command(&start).cmd);
    let request = first_line(&options);
    let socket = holder.socket.clone();
    let began = Instant::now();
    let tries: Vec<_> = (0..2)
        .map(|_| {
            let (socket, request) = (socket.clone(), request.clone());
            // What is taken is let go of at once, as a Thread that ends at once does.
            std::thread::spawn(move || warm::take_from(&socket, &request, recipe).map(|_| ()))
        })
        .collect();
    let got: Vec<Result<(), String>> = tries.into_iter().map(|t| t.join().expect("a try ends")).collect();
    assert_eq!(got.iter().filter(|got| got.is_ok()).count(), 1, "who got it: {got:?}");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(1500)), "the one that was refused waited {:?}", began.elapsed());
    // The one that has it leaves: the holder ends with it.
    assert_eq!(holder.ended_with(), code::TAKER_LEFT);
    let _ = std::fs::remove_file(&log);
}

/// A holder that the window lets go of ends its adapter and takes its socket away: nothing is left of it.
#[test]
fn a_holder_that_is_let_go_of_ends_its_adapter_and_leaves_no_socket() {
    let log = scratch("let-go", "log");
    let holder = hold(options_for(adapter("0", ANSWER, &log, &keeps(&log))));
    holder.ready().expect("the adapter answered");
    let socket = holder.socket.clone();
    assert_eq!(holder.let_go(), code::LET_GO);
    assert!(!socket.exists());
    let _ = std::fs::remove_file(&log);
}

/// An adapter that ends while it is held (it was killed, it crashed, its login ran out): the holder says so with its code, takes its socket away, and a Thread that
/// comes for it finds nothing and starts cold, with the events that a cold start of the same adapter gives.
#[test]
fn an_adapter_that_ended_while_it_was_held_is_never_offered_and_the_thread_starts_cold() {
    let log = scratch("died-held", "log");
    let options = options_for(adapter("0", ANSWER, &log, "exit 9"));
    let holder = hold(options_for(adapter("0", ANSWER, &log, "exit 9")));
    let socket = holder.socket.clone();
    assert_eq!(holder.ended_with(), code::DIED_HELD);
    assert!(!socket.exists());
    assert!(warm::take_from(&socket, &first_line(&options), 0).is_err(), "a socket that is gone was taken");
    let after_the_offer = run_thread(&options, Some(&socket), &[]);
    let cold = run_thread(&options, None, &[]);
    assert_eq!(after_the_offer.events, cold.events, "the offer of a holder that is gone changes nothing");
    assert!(code::cools(code::DIED_HELD));
    let _ = std::fs::remove_file(&log);
}

/// `--warm` and `--warm-take` are words of the line, and a holder takes no session, no prompt and no list: it says `initialize` and nothing else.
#[test]
fn the_warm_words_of_the_line_are_read_and_a_holder_that_is_asked_for_a_session_is_refused() {
    let args = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    crate::acp::options::parse_args(&args(&["--warm", "--", "agent"]), false, false, 80).expect("a holder");
    assert_eq!(crate::acp::options::take_parsed_warm(), Some(crate::acp::options::WarmWord::Hold));
    crate::acp::options::parse_args(&args(&["--warm-take", "/tmp/x.sock", "--", "agent"]), true, false, 80).expect("a Thread that takes");
    assert_eq!(crate::acp::options::take_parsed_warm(), Some(crate::acp::options::WarmWord::Take(PathBuf::from("/tmp/x.sock"))));
    crate::acp::options::parse_args(&args(&["--", "agent"]), true, false, 80).expect("a Thread");
    assert_eq!(crate::acp::options::take_parsed_warm(), None, "no word, no warm");
    for refused in [&["--warm", "--resume", "s1", "--", "agent"][..], &["--warm", "--prompt", "hi", "--", "agent"], &["--warm", "--once", "--", "agent"], &["--warm", "--list", "--", "agent"]] {
        assert!(crate::acp::options::parse_args(&args(refused), false, false, 80).is_err(), "{refused:?}");
    }
    assert!(crate::acp::options::parse_args(&args(&["--warm-take", "--", "agent"]), true, false, 80).is_err(), "a socket is wanted");
}

/// Which agents are never held, by the one question that the holder asks of the card and of what is installed.
#[test]
fn an_agent_that_answers_at_once_a_codex_adapter_and_an_unknown_agent_are_never_held() {
    let words = |line: &str| line.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    // Each is held back for its own reason and the reason is what is said, so a rule that held one of them for another reason would not pass.
    let why = |line: &str, omp_rpc: bool| warm::never_warm(&words(line), omp_rpc).unwrap_or_else(|| panic!("{line}: it was not held back, and it never is"));
    assert!(why("omp --mode acp", false).contains("answers at once"), "omp answers at once");
    assert!(why("/opt/fake/agent --acp", false).contains("no card names"), "no card names it");
    assert!(why("npx -y @agentclientprotocol/claude-agent-acp@0.99.0", true).contains("omp talks in a way of its own"), "omp's own protocol");
    assert!(why("npx -y @agentclientprotocol/codex-acp@1.0.0", false).contains("Codex adapter"), "a Codex adapter has a socket for each start");
}

/// Where a holder listens: a folder of this user's, that nobody else can enter, in the temporary folder; and under `/tmp` where the whole path of a socket would
/// not fit an address.
#[test]
fn a_holder_listens_in_a_folder_that_only_this_user_can_enter() {
    use std::os::unix::fs::PermissionsExt;
    // A short folder of its own: the temporary folder of a Mac is long enough to be the very case that the second half is about.
    let temp = Path::new("/tmp").join(format!("cw{}", std::process::id()));
    std::fs::create_dir_all(&temp).expect("a folder");
    let socket = warm::socket_in(&temp, 4242, "claude-1.sock");
    assert_eq!(socket, temp.join("cursio-warm-4242").join("claude-1.sock"));
    let mode = std::fs::metadata(socket.parent().expect("its folder")).expect("it was made").permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "no one else may enter it");
    let long = temp.join("x".repeat(120));
    let far = warm::socket_in(&long, 4242, "claude-1.sock");
    assert_eq!(far, Path::new("/tmp").join("cursio-warm-4242").join("claude-1.sock"), "a path that would not fit an address is given another");
    let _ = std::fs::remove_dir_all(&temp);
    let _ = std::fs::remove_dir_all("/tmp/cursio-warm-4242");
}

/// The holders that are there are counted from their sockets (`cursio doctor`), and a socket whose holder is gone is taken away by the count.
#[test]
fn the_held_adapters_are_counted_from_their_sockets_and_a_socket_with_no_holder_is_taken_away() {
    let folder = std::env::temp_dir().join(format!("cursio-warm-test-{}-count", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let mine = std::process::id();
    std::fs::write(folder.join(format!("claude-{mine}.sock")), b"").expect("a file");
    std::fs::write(folder.join("opencode-2000000000.sock"), b"").expect("a file");
    std::fs::write(folder.join("not-a-socket.txt"), b"").expect("a file");
    assert_eq!(warm::held_in(&folder), [("claude".to_string(), mine)]);
    assert!(!folder.join("opencode-2000000000.sock").exists(), "a socket whose process is gone was left");
    let _ = std::fs::remove_dir_all(&folder);
}

/// What Cursio gives an adapter has the tools of the Thread in it (`CURSIO_TOOLS`, `CURSIO_MCP_ARGS`, known once `servers_here` has run for the Thread's level), and a
/// holder runs the same step before it makes its recipe: two programs that were given the same tools make one recipe, and one that was given none makes another.
#[test]
fn a_holder_and_a_thread_that_are_given_the_same_tools_make_one_recipe_and_one_that_was_not_makes_another() {
    let command = adapter("0", ANSWER, &scratch("recipe", "log"), "true");
    let recipe_of_this_thread = |told_the_tools: bool| {
        // The tools are remembered for the thread that asked, as a program is one thread to one conversation.
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    if told_the_tools {
                        crate::acp::tools::servers_here(ChatTools::None);
                    }
                    let accounts = crate::accounts::accounts_dir();
                    let own = |name: &str| std::env::var_os(name).is_some();
                    let start = cli::Start { command: &command, cwd: Path::new("/tmp"), omp_rpc: false, accounts: &accounts, own: &own, direct: true };
                    warm::recipe_of(&cli::agent_command(&start).cmd)
                })
                .join()
                .expect("a thread of its own")
        })
    };
    assert_eq!(recipe_of_this_thread(true), recipe_of_this_thread(true), "a holder and a Thread that were told the same");
    assert_ne!(recipe_of_this_thread(true), recipe_of_this_thread(false), "one that was never told the tools starts the adapter in another way");
}

/// The holder is started by the person's login shell, as a pane's program is, so that the files that set their environment have set the adapter's too: the words it
/// is given follow the program as words of their own, its input and output are nothing, and it works in the folder it is for.
#[test]
fn a_holder_is_started_through_the_login_shell_with_the_words_it_was_given() {
    let args: Vec<String> = ["acp", "--warm", "--cwd", "/w/x", "--", "agent"].iter().map(|word| word.to_string()).collect();
    let command = warm::login_command(Path::new("/opt/cursio/cursio"), &args, Path::new("/tmp")).expect("a shell to start it by");
    assert_eq!(command.get_program(), crate::os_shell::default_shell().as_os_str());
    let line: Vec<String> = command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
    assert!(line.iter().any(|word| word == "exec \"$0\" \"$@\""), "{line:?}");
    let at = line.iter().position(|word| word == "/opt/cursio/cursio").expect("the program is a word of its own");
    assert_eq!(line[at + 1..], args[..]);
    assert_eq!(command.get_current_dir(), Some(Path::new("/tmp")));
}
