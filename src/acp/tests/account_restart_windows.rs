//! The agent is begun again when the account in use is not the one it was begun with, with a real program of ours on the other side, on Windows (`account_restart` has these
//! tests for a Unix, with a stand-in written in shell, which only a Unix has).
//!
//! The stand-in is a copy of this test program under the name of an adapter of Claude (`accounts::product_for_command` reads the product from the name). It is started with the
//! words that run one test of this file and a word that asks it to speak (`SPEAK`); in a plain run that test does nothing. Where it speaks it is the adapter of `account_restart`:
//! it answers `initialize`, opens a session of its own (named by its process number) for each `session/new`, and says to each prompt the account folder that its environment has,
//! or the error that a rate limit gives for words that hold `ratelimit`. Never a real agent, and never the person's own accounts folder: each test makes its own.

use super::*;
use crate::accounts;
use crate::sessions::Product;
use crate::testkit::scratch::Scratch;
use std::io::{BufRead, Write};
use std::sync::Arc;

/// A time to give the store: it keeps names, and no test here reads it back.
const NOW: i64 = 1_760_000_000;

/// What the Thread says where the account changed, whole: a window shows these words as they are.
const SWITCHED_TO_WORK: &str = "Switched to the account work. The agent starts a new session here: it does not remember the turns above.";

/// The word that asks the copy of this program to speak as an adapter.
const SPEAK: &str = "stand-in-adapter";

/// The name of the test that is run again as the stand-in, as the harness knows it: the path of this module without the name of the crate.
fn the_adapter() -> String {
    let module = module_path!();
    let module = module.split_once("::").map_or(module, |(_, rest)| rest);
    format!("{module}::a_copy_of_this_program_speaks_as_an_adapter_when_it_is_asked_to_and_not_in_a_plain_run")
}

/// Two accounts of Claude in a folder of the test's own, `alpha` in use and `work` made; the stand-ins are put in the same folder.
struct Profiles {
    // The folder goes when this does.
    _scratch: Scratch,
    folder: PathBuf,
    base: PathBuf,
}

impl Profiles {
    fn new(name: &str) -> Profiles {
        let scratch = Scratch::new(name);
        let folder = scratch.create().to_path_buf();
        let base = folder.join("accounts");
        accounts::add_in(&base, Product::Claude, "alpha", NOW).unwrap();
        accounts::add_in(&base, Product::Claude, "work", NOW).unwrap();
        Profiles { _scratch: scratch, folder, base }
    }

    /// The folder of an account, which is what the agent is given in its environment.
    fn dir(&self, name: &str) -> PathBuf {
        accounts::profile_dir_in(&self.base, Product::Claude, name)
    }

    /// What `Switch account` does to the store.
    fn switch_to(&self, name: &str) {
        accounts::use_profile_in(&self.base, Product::Claude, name, NOW).unwrap();
    }

    /// The folder of the account that the store says is in use.
    fn in_use(&self) -> PathBuf {
        accounts::active_env_in(&self.base, Product::Claude, NOW).expect("an account is in use").1
    }
}

/// The rows of a Thread that are words (the person's, the agent's, a note), each with who said it, in full: `ChatLog::describe` cuts a long line.
fn rows_of(log: &chat::ChatLog) -> Vec<String> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued, .. } => Some(format!("user{}: {text}", if *queued { " (queued)" } else { "" })),
            chat::Item::Said(text) => Some(format!("said: {text}")),
            chat::Item::Note { text, bad } => Some(format!("note{}: {text}", if *bad { " (bad)" } else { "" })),
            _ => None,
        })
        .collect()
}

/// This test program under the name of an adapter of Claude, in `folder`: a link to it where the disk allows one, else a copy. The system looks at a program the first time it
/// is run, which takes a moment of its own (a copy of this program is a big file): it is paid here, with a plain run that says nothing, and not by the first answer.
fn stand_in_exe(folder: &Path, name: &str) -> PathBuf {
    let target = folder.join(format!("{name}.exe"));
    let this = std::env::current_exe().expect("the test program");
    if std::fs::hard_link(&this, &target).is_err() {
        std::fs::copy(&this, &target).expect("a copy of the test program");
    }
    let name = the_adapter();
    let plain = std::process::Command::new(&target).args(["--exact", name.as_str(), "--test-threads=1"]).stdin(std::process::Stdio::null()).output().expect("the stand-in is run");
    let said = String::from_utf8_lossy(&plain.stdout).into_owned();
    assert!(plain.status.success() && said.contains("1 passed"), "a plain run of the stand-in is a run of the one test that it is, and the test passes: {said}");
    target
}

/// What the copy of this program does when it is started with `SPEAK` among its words: it speaks as the adapter that `account_restart` has in shell, until its input ends.
#[test]
fn a_copy_of_this_program_speaks_as_an_adapter_when_it_is_asked_to_and_not_in_a_plain_run() {
    if !std::env::args().any(|word| word == SPEAK) {
        return;
    }
    let account = std::env::var("CLAUDE_CONFIG_DIR").unwrap_or_default();
    let mut out = std::io::stdout().lock();
    // The harness has printed the name of this test, without a line end, before it runs: the line is ended, so that each message is a line of its own.
    let _ = writeln!(out);
    let mut say = |message: Value| {
        let _ = writeln!(out, "{message}");
        let _ = out.flush();
    };
    let (mut opened, mut session) = (0, String::new());
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        let id = message["id"].clone();
        match message["method"].as_str() {
            Some("initialize") => say(json!({"jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": 1,
                "agentInfo": {"name": "stand-in", "title": "Stand-in"},
                "agentCapabilities": {},
                "authMethods": [],
            }})),
            Some("session/new") => {
                opened += 1;
                session = format!("sess-{}-{opened}", std::process::id());
                say(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": session}}));
            }
            Some("session/prompt") if line.contains("ratelimit") => {
                say(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "rate_limit_error: 5-hour limit reached"}}));
            }
            Some("session/prompt") => {
                let words = format!("config dir: {account} session: {session}");
                say(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": words},
                }}}));
                say(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
            }
            _ => {}
        }
    }
}

/// The engine and a real program on the other side of it, as `cli::run` has them: what the engine says goes to the program, what the program says goes to the engine, and
/// `Out::Restart` runs the program again with `cli::restart_agent`.
struct Live {
    engine: Engine,
    agent: Option<cli::Agent>,
    tx: mpsc::Sender<Ev>,
    rx: mpsc::Receiver<Ev>,
    backlog: Arc<cli::Backlog>,
    command: Vec<String>,
    cwd: PathBuf,
    accounts: PathBuf,
    began: Instant,
    chat: Vec<chat::Event>,
    exit: Option<i32>,
    /// How long each run of the program again took, from the ask to the program being there.
    restarts: Vec<Duration>,
}

impl Live {
    /// The program that runs.
    fn agent(&self) -> &cli::Agent {
        self.agent.as_ref().expect("the stand-in runs")
    }

    fn new(profiles: &Profiles, program: &Path) -> Live {
        let command = vec![program.display().to_string(), "--exact".into(), the_adapter(), "--nocapture".into(), "--test-threads=1".into(), SPEAK.into()];
        let cwd = std::env::temp_dir();
        let (tx, rx) = mpsc::channel::<Ev>();
        let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
        let own = |_: &str| false;
        let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &profiles.base, own: &own, direct: false };
        let agent = cli::start_agent_in(&start, &tx, &backlog).expect("the stand-in runs");
        let mut engine = Engine::new(Options { command: command.clone(), cwd: cwd.clone(), ..chatty() });
        let product = cli::account_product(&command, &own).expect("the stand-in is named for Claude");
        engine.watch_account(profiles.base.clone(), product, agent.account.clone());
        let mut live = Live {
            engine,
            agent: Some(agent),
            tx,
            rx,
            backlog,
            command,
            cwd,
            accounts: profiles.base.clone(),
            began: Instant::now(),
            chat: Vec::new(),
            exit: None,
            restarts: Vec::new(),
        };
        live.feed(Ev::Start);
        live.until("the agent to be ready", |live| live.ups() == 1);
        live
    }

    /// Gives the engine what happened, does what it says, and when it asks for the program to be run again runs it and tells how it went.
    fn feed(&mut self, ev: Ev) {
        let mut outs = self.engine.on(ev, self.began.elapsed());
        loop {
            let mut restart = false;
            for out in outs.drain(..) {
                match out {
                    Out::Agent(line) => cli::say(&self.agent().to, line, &self.tx),
                    Out::Chat(event) => self.chat.push(event),
                    Out::Exit(code) => self.exit = Some(code),
                    Out::Restart => restart = true,
                    Out::Screen(_) | Out::Told(_) | Out::Login { .. } | Out::Sleep | Out::Wake { .. } | Out::Stop(_) | Out::TurnBegins | Out::EndCommands | Out::Answer { .. } => {}
                }
            }
            if !restart {
                return;
            }
            let own = |_: &str| false;
            let start = cli::Start { command: &self.command, cwd: &self.cwd, omp_rpc: false, accounts: &self.accounts, own: &own, direct: false };
            let asked = Instant::now();
            let told = cli::restart_agent(&mut self.agent, &start, &self.tx, &self.rx, &self.backlog);
            self.restarts.push(asked.elapsed());
            outs = self.engine.on(told, self.began.elapsed());
        }
    }

    /// Hears the program until `done`, as the loop of `cli::run` does. A program of this kind that has to be looked at by the system before it runs is given the more time.
    fn until(&mut self, what: &str, done: impl Fn(&Live) -> bool) {
        let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
        while !done(self) {
            assert!(Instant::now() < deadline, "gave up waiting for {what}; the Thread is\n{:#?}", self.log().describe());
            if let Ok(ev) = self.rx.recv_timeout(crate::testkit::slack_for(Duration::from_millis(25))) {
                self.backlog.taken(&ev);
                self.feed(ev);
            }
        }
    }

    fn say(&mut self, text: &str) {
        let input = chat::Input::Say { text: text.into(), files: Vec::new() };
        self.feed(Ev::Key(Key::Chat(serde_json::to_string(&input).expect("JSON"))));
    }

    /// How many times the Thread was told that an agent is up.
    fn ups(&self) -> usize {
        self.chat.iter().filter(|event| matches!(event, chat::Event::Hello { ready: true, .. })).count()
    }

    fn log(&self) -> chat::ChatLog {
        let mut log = chat::ChatLog::default();
        for event in &self.chat {
            log.apply(event.clone());
        }
        log
    }

    /// What the stand-in said to each prompt: the account folder of its environment, and the session it said it in.
    fn answers(&self) -> Vec<(String, String)> {
        self.log()
            .items
            .iter()
            .filter_map(|item| {
                let chat::Item::Said(said) = item else { return None };
                let (folder, session) = said.strip_prefix("config dir: ")?.split_once(" session: ")?;
                Some((folder.to_string(), session.to_string()))
            })
            .collect()
    }

    fn rows(&self) -> Vec<String> {
        rows_of(&self.log())
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        // The program that runs is let go of, as `cli::run` does when a Thread sleeps: its group is ended, so that no copy of this test program is left running.
        if let Some(agent) = self.agent.take() {
            agent.retire();
        }
    }
}

/// Whether anyone of the group of the process with this number is still there.
fn is_there(pid: i32) -> bool {
    crate::os_process::is_group_alive(pid)
}

#[test]
fn a_program_that_runs_is_begun_again_on_the_account_in_use_and_its_environment_names_the_new_folder() {
    let profiles = Profiles::new("acct-live-win");
    let program = stand_in_exe(&profiles.folder, "fake_claude_acp_live");
    let mut live = Live::new(&profiles, &program);
    let first = live.agent().pid;
    live.say("first");
    live.until("the first answer", |live| live.answers().len() == 1);
    assert_eq!(live.answers(), [(profiles.dir("alpha").display().to_string(), format!("sess-{first}-1"))], "it was begun on the account that was in use");
    // Switch account: the store says `work`, and the words are said again.
    profiles.switch_to("work");
    let pressed = Instant::now();
    live.say("second");
    live.until("the answer on the new account", |live| live.answers().len() == 2);
    let cost = pressed.elapsed();
    let second = live.agent().pid;
    assert_ne!(second, first, "the program was begun again");
    assert_eq!(
        live.answers()[1],
        (profiles.dir("work").display().to_string(), format!("sess-{second}-1")),
        "the new process has the new folder in its environment, and a session of its own"
    );
    assert_eq!(live.restarts.len(), 1);
    eprintln!(
        "restart cost (stand-in, Windows): {cost:?} from the words said again to the first word of the new session, of which {:?} to run the program again",
        live.restarts[0]
    );
    // The old process is let go of, and a turn after that stays on the new one.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while is_there(first) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!is_there(first), "the old agent is not left running");
    live.say("third");
    live.until("the third answer", |live| live.answers().len() == 3);
    assert_eq!(live.answers()[2], (profiles.dir("work").display().to_string(), format!("sess-{second}-1")));
    assert_eq!((live.restarts.len(), live.agent().pid), (1, second), "no second restart");
    let (rows, words) = (live.rows(), format!("note: {SWITCHED_TO_WORK}"));
    assert_eq!(rows.iter().filter(|row| **row == words).count(), 1, "the note is said once: {rows:?}");
    let at = |text: &str| rows.iter().position(|row| row == text).unwrap_or_else(|| panic!("no row `{text}` in {rows:?}"));
    assert!(at("user: first") < at(&words) && at(&words) < at("user: second"), "in its place: {rows:?}");
}

#[test]
fn a_rotation_that_a_failed_turn_made_is_read_by_the_next_turn_of_a_program_that_runs() {
    let profiles = Profiles::new("acct-live-win-rotation");
    accounts::set_auto_rotate_in(&profiles.base, Some(Product::Claude), true).unwrap();
    let program = stand_in_exe(&profiles.folder, "fake_claude_acp_rotation");
    let mut live = Live::new(&profiles, &program);
    live.say("ratelimit please");
    live.until("the failed turn to end", |live| live.log().describe().iter().any(|row| row.starts_with("footer failed")));
    assert_eq!(profiles.in_use(), profiles.dir("work"), "the engine rotated the store at the end of the turn");
    assert!(live.restarts.is_empty(), "and begins nothing before a turn does");
    live.say("again");
    live.until("the answer on the account the rotation chose", |live| live.answers().len() == 1);
    assert_eq!(live.answers()[0].0, profiles.dir("work").display().to_string());
    assert_eq!(live.restarts.len(), 1);
}

#[test]
fn a_program_that_cannot_be_run_again_is_an_error_row_and_the_turn_does_not_go_to_the_old_one() {
    let profiles = Profiles::new("acct-live-win-gone");
    let program = stand_in_exe(&profiles.folder, "fake_claude_acp_gone");
    let mut live = Live::new(&profiles, &program);
    live.say("first");
    live.until("the first answer", |live| live.answers().len() == 1);
    // The program is gone, so that it cannot be run again; the one that runs goes on running. (A system does not let a program that runs be deleted, so the harness is told
    // the place of a program that was never there: it is named for Claude all the same, so that what is asked for is the account of Claude.)
    live.command[0] = profiles.folder.join("fake_claude_acp_missing.exe").display().to_string();
    profiles.switch_to("work");
    live.say("second");
    live.until("the end of the Thread", |live| live.exit.is_some());
    assert_eq!(live.exit, Some(1));
    let rows = live.rows();
    let errors: Vec<&String> = rows.iter().filter(|row| row.starts_with("note (bad)")).collect();
    assert_eq!(errors.len(), 1, "{rows:?}");
    assert!(
        errors[0].starts_with("note (bad): switching to the account work failed: cannot run ") && errors[0].ends_with(": it is not there"),
        "in the words of `io_words`, lower case and no full stop: {}",
        errors[0]
    );
    assert_eq!(live.answers().len(), 1, "the second turn did not go to the old account in its place");
}
