//! A Thread's side of an agent, run for a test from the start to the end (build226): a real stand-in process, and a real engine that is given what `cli::run` gives it.
//! `drive` returns what the engine did, line by line, so that two ways of starting the same agent can be said to be one (a held adapter that was taken, and one that was
//! started for the Thread) and so that what a Thread is told while an agent is slow can be read in the order it was told.

use super::warm::scratch;
use super::*;
use crate::acp::warm;
use std::sync::Arc;

/// How long the agent may be quiet before the run is taken as over (through `testkit::slack_for`): what the stand-ins do takes a moment, and a run that waits for what
/// the stand-in never says ends here.
const QUIET: Duration = Duration::from_millis(1500);

/// How long the program of a Thread waits for the agent before it gives the engine a tick.
const TICK: Duration = Duration::from_millis(250);

/// How a run is made.
#[derive(Default)]
pub(super) struct Drive<'a> {
    /// The holder that the Thread is told to take, if any.
    pub(super) socket: Option<&'a Path>,
    /// The program that is really started, where it is not the one the engine is told of: a stand-in that plays the part of `npx`.
    pub(super) run: Option<Vec<String>>,
    /// Whether the engine is given a tick whenever the agent has said nothing for a quarter of a second, as the program of a Thread gives it.
    pub(super) ticks: bool,
    /// Whether the engine is told that the line goes through `npx` as it was given (`Engine::starts_by_npx`).
    pub(super) by_npx: bool,
    /// Words that end the run as soon as the engine has said a line that has them in it, where waiting for the agent to be quiet would take longer than the test needs.
    pub(super) until: Option<&'a str>,
    /// How long the agent may say nothing before the run is over, where that is not the usual (a stand-in that takes seconds to answer).
    pub(super) quiet: Option<Duration>,
}

/// The command of a stand-in that is the script `body`: a shell that reads it, so that nothing is made executable (a freshly written program may not be run at once).
pub(super) fn script(test: &str, body: &str) -> Vec<String> {
    let path = scratch(test, "sh");
    std::fs::write(&path, body).expect("a script of the test's own");
    vec!["sh".to_string(), path.display().to_string()]
}

/// What a Thread does with an agent from its start to its end, as `cli::run` does it: the engine is started, every line it says to the agent is written, and every line
/// and every end that the agent gives is handed to it. What it did is the list of lines, in order.
pub(super) fn drive(options: Options, how: Drive<'_>) -> Vec<String> {
    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    if let Some(socket) = how.socket {
        warm::offer(socket.to_path_buf());
        warm::arm(&options);
    }
    let accounts = crate::accounts::accounts_dir();
    let (command, cwd) = (how.run.clone().unwrap_or_else(|| options.command.clone()), options.cwd.clone());
    let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own: &|name| std::env::var_os(name).is_some(), direct: true };
    let agent = cli::start_agent_in(&start, &tx, &backlog).expect("the stand-in starts");
    let mut engine = Engine::new(options);
    if how.by_npx {
        engine.starts_by_npx();
    }
    let quiet = crate::testkit::slack_for(how.quiet.unwrap_or(QUIET));
    let step = if how.ticks { TICK } else { quiet };
    let began = Instant::now();
    let (mut said, mut idle) = (Vec::new(), Duration::ZERO);
    let mut event = Ev::Start;
    loop {
        let ended = matches!(event, Ev::Gone(_));
        for out in engine.on(event, began.elapsed()) {
            match out {
                Out::Agent(line) => {
                    said.push(format!("to the agent: {line}"));
                    let _ = agent.to.send(line);
                }
                other => said.push(format!("{other:?}")),
            }
        }
        if ended || how.until.is_some_and(|words| said.iter().any(|line| line.contains(words))) {
            break;
        }
        event = match rx.recv_timeout(step) {
            Ok(next) => {
                idle = Duration::ZERO;
                next
            }
            Err(_) => {
                idle += step;
                // Nothing more is coming.
                if idle >= quiet {
                    break;
                }
                Ev::Tick
            }
        };
    }
    // The Thread lets go of the agent: its input is closed, and whoever held the adapter is told that the Thread has left.
    drop(agent);
    said
}
