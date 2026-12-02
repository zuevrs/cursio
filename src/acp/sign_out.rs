//! Signing out of an agent over a connection of its own, with no Thread (`acp::sign_out_within`): what `Sign out` on the Accounts page asks of an agent that says it can.
//!
//! The same shape as `models_read`: `Talk` is the whole conversation as a state machine that is given what the agent says and answers with what is to be sent, no process and no clock,
//! so that it is tested with no agent; `sign_out_within` is the world around it, the program, what it says and a time that is up. The conversation: `initialize`; and, only where its
//! answer says `agentCapabilities.auth.logout`, `logout`, whose answer is the sign-out. A client must not send `logout` to an agent that did not say it can (the protocol's own words), so an
//! agent that did not is told nothing more and the answer is `NotOffered`: the window then types the agent's own line at a terminal in its place.
//!
//! The account is the folder that a variable names (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`), put in the environment of the one program that is run here and nowhere else. What the agent does with its login
//! is the agent's own: nothing here reads, copies or sends the content of a token, a keyring entry or a credentials file, and no service of the agent's vendor is called.

use super::*;
use crate::catalogue::{self, Launch};
use std::io::{BufRead, Read};

/// What asking an agent to sign out came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignedOut {
    /// The agent answered `logout`: it signed the account out, as far as it keeps the login (a key in the environment of the person's own is theirs and stays).
    Done,
    /// The agent did not say in `initialize` that it can sign out, so it was not asked.
    NotOffered,
    /// It could not be asked or would not: why, in a line.
    Failed(String),
}

/// A line of an agent's words for a sentence: control characters and blanks are breaks between words.
fn one_line(words: &str) -> String {
    words.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Whether the answer to `initialize` says that the agent can sign a person out: `agentCapabilities.auth.logout` is there and is not `null` (`{}` is the way it says yes).
pub(super) fn offers_logout(initialized: &Value) -> bool {
    initialized.get("agentCapabilities").and_then(|capabilities| capabilities.get("auth")).and_then(|auth| auth.get("logout")).is_some_and(|logout| !logout.is_null())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// `initialize` was sent (the id is that of the request), and its answer is waited for.
    Starting(u64),
    /// `logout` was sent.
    SigningOut(u64),
    Over,
}

/// The conversation of one sign-out: `begin` is the first line to send, `hear` takes what the agent says and gives what is to be sent in return.
pub(super) struct Talk {
    ids: u64,
    step: Step,
    done: Option<SignedOut>,
}

impl Talk {
    pub(super) fn new() -> Talk {
        Talk { ids: 0, step: Step::Over, done: None }
    }

    /// The first thing to say: `initialize`, which gives nothing that a person owns (no file system, no terminal) and asks for nothing.
    pub(super) fn begin(&mut self) -> String {
        self.ids += 1;
        self.step = Step::Starting(self.ids);
        request(
            self.ids,
            "initialize",
            json!({
                "protocolVersion": PROTOCOL,
                "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
                "clientInfo": {"name": "cursio", "title": "Cursio", "version": env!("CARGO_PKG_VERSION")},
            }),
        )
    }

    pub(super) fn over(&self) -> bool {
        self.step == Step::Over
    }

    /// What the agent said. A request of its own is told no: nothing here owns a file, a terminal or a permission to give.
    pub(super) fn hear(&mut self, message: Message) -> Vec<String> {
        match message {
            Message::Request { id, .. } => vec![refuse(&id, NO_SUCH_METHOD, "this client signs the account out and does nothing else")],
            Message::Notice { .. } => Vec::new(),
            Message::Response { id, result } => match (self.step, id.as_u64()) {
                (Step::Starting(want), Some(got)) if want == got => self.started(result),
                (Step::SigningOut(want), Some(got)) if want == got => self.signed_out(result),
                _ => Vec::new(),
            },
        }
    }

    fn stop(&mut self, outcome: SignedOut) -> Vec<String> {
        self.done = Some(outcome);
        self.step = Step::Over;
        Vec::new()
    }

    fn started(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        let initialized = match result {
            Ok(initialized) => initialized,
            Err(failure) => return self.stop(SignedOut::Failed(tr_f!("it would not start: {}", one_line(&failure.said())))),
        };
        if !offers_logout(&initialized) {
            return self.stop(SignedOut::NotOffered);
        }
        self.ids += 1;
        self.step = Step::SigningOut(self.ids);
        vec![request(self.ids, "logout", json!({}))]
    }

    fn signed_out(&mut self, result: Result<Value, Failure>) -> Vec<String> {
        match result {
            Ok(_) => self.stop(SignedOut::Done),
            Err(failure) => self.stop(SignedOut::Failed(one_line(&failure.said()))),
        }
    }

    /// The agent's output ended, or it ended, before the sign-out was answered; `printed` is the last thing it said of itself, where it said something.
    pub(super) fn gone(&mut self, code: Option<i32>, printed: &str) {
        if self.over() {
            return;
        }
        let said = one_line(printed);
        let words = match (code, said.is_empty()) {
            (Some(code), true) => tr_f!("the agent ended (exit code {code}) before it signed out", code = code),
            (Some(code), false) => tr_f!("the agent ended (exit code {code}) before it signed out: {said}", code = code, said = said),
            (None, true) => tr!("the agent ended before it signed out").to_string(),
            (None, false) => tr_f!("the agent ended before it signed out: {said}", said = said),
        };
        self.stop(SignedOut::Failed(words));
    }

    /// The time is up and the agent has not answered.
    pub(super) fn timed_out(&mut self, within: Duration) {
        if !self.over() {
            self.stop(SignedOut::Failed(tr_f!("the agent did not answer in {}", crate::elapsed::span(within.as_secs()))));
        }
    }

    pub(super) fn finish(self) -> SignedOut {
        self.done.unwrap_or_else(|| SignedOut::Failed(tr!("the agent did not answer").to_string()))
    }
}

// ---- the world -------------------------------------------------------------------------------

/// The agent that `command` starts (run as `launch` says) is asked to sign out the account whose folder the variable `account.0` names as `account.1`; the variable is put in the
/// environment of that one program. The program and what it started are ended when the sign-out is answered or `within` is up. Claude Code's adapter runs the `claude` it is given, as a
/// Thread's does (`own_program_env`), so that the account is signed out of the program that the person has.
pub fn sign_out_within(command: &[String], launch: &Launch, account: (&str, &Path), within: Duration) -> SignedOut {
    let own_program = cli::own_program_env(command, false, &|name| std::env::var_os(name).is_some(), &crate::agents::search_dirs());
    sign_out_with(launch, account, own_program, within)
}

/// `sign_out_within`, with the person's own program given (a test says none).
fn sign_out_with(launch: &Launch, account: (&str, &Path), own_program: Option<(&str, PathBuf)>, within: Duration) -> SignedOut {
    let deadline = Instant::now() + within;
    let mut command = crate::os_exec::command(&launch.program);
    command
        .args(&launch.args)
        .current_dir(&launch.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("TERM", "dumb")
        .env("NO_COLOR", "1")
        .env("PATH", catalogue::path_for_agents())
        .env(account.0, account.1);
    if let Some((name, program)) = own_program {
        command.env(name, program);
    }
    // A program with no terminal of its own cannot disturb ours, and its group can be ended whole.
    crate::os_process::lead_session(&mut command);
    let mut child = match catalogue::spawn_until(&mut command, deadline) {
        Ok(child) => child,
        Err(error) => return SignedOut::Failed(tr_f!("it could not be run: {}", crate::io_words::why(&error))),
    };
    let pid = child.id() as crate::os_process::Pid;
    let (Some(mut stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return SignedOut::Failed(tr!("it could not be run").to_string());
    };
    let (tx, lines) = mpsc::channel::<Option<String>>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout.take(256 * 1024)).lines() {
            let Ok(line) = line else { break };
            if tx.send(Some(line)).is_err() {
                break;
            }
        }
        let _ = tx.send(None);
    });
    let (err_tx, errors) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.take(16 * 1024).read_to_string(&mut text);
        let _ = err_tx.send(text);
    });

    let mut talk = Talk::new();
    let say = |stdin: &mut std::process::ChildStdin, line: &str| writeln!(stdin, "{line}").and_then(|()| stdin.flush());
    let printed = || errors.recv_timeout(Duration::from_millis(500)).map(|text| first_line(&text)).unwrap_or_default();
    let mut reaped = false;
    let mut cannot_write = say(&mut stdin, &talk.begin()).is_err();
    while !talk.over() {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            talk.timed_out(within);
            break;
        };
        if cannot_write {
            // It has gone, or has shut its input: what it printed is what there is to say.
            talk.gone(None, &printed());
            break;
        }
        match lines.recv_timeout(left.min(Duration::from_millis(50))) {
            Ok(Some(line)) => {
                if let Some(message) = parse(&line) {
                    for out in talk.hear(message) {
                        cannot_write = say(&mut stdin, &out).is_err();
                    }
                }
            }
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => talk.gone(None, &printed()),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if catalogue::has_exited_unreaped(pid) {
                    // It ended while nothing was asked of it. The group is ended before the program is reaped, so that `pid` cannot be another's, and what it left on the pipe is read.
                    let _ = crate::os_process::kill_hard_group(pid);
                    let code = child.wait().ok().and_then(|status| status.code());
                    reaped = true;
                    while let Ok(Some(line)) = lines.recv_timeout(Duration::from_millis(100)) {
                        if let Some(message) = parse(&line) {
                            talk.hear(message);
                        }
                    }
                    talk.gone(code, &printed());
                }
            }
        }
    }
    drop(stdin);
    if !reaped {
        // What the program started is ended with it, and what is left holding a pipe is not waited for. `child` has not been reaped, so `pid` is still the number of its group.
        let _ = crate::os_process::kill_hard_group(pid);
        let _ = child.kill();
        let _ = child.wait();
    }
    talk.finish()
}

/// The first line of what a program printed, with no control character in it.
fn first_line(text: &str) -> String {
    text.lines().map(one_line).find(|line| !line.is_empty()).map(|line| crate::graphemes::head(&line, 200).to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
