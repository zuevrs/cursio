//! The client's terminal (ACP `terminal/create`, `terminal/output`, `terminal/wait_for_exit`, `terminal/kill` and `terminal/release`): an agent that
//! wants a command run asks this program to run it, and asks how it goes, instead of running it itself. It is a SPIKE (fix188 t3, b764): the card
//! fact `client_terminal` is false for every real agent, and the only thing that tells an agent `"terminal": true` is `cursio acp --client-terminal`
//! with a stand-in on the other end (`Engine::serves_terminals`). An agent that was not told is answered as it always was: this client does not do that.
//!
//! WHAT IT DOES. The command is a child of this program in a process group of its own, in the Thread's folder (or the absolute one that the request
//! names). It is not a pane: nothing of it is drawn and no key of the person reaches it. What it prints (its standard output and its standard error
//! together, in the order that they come) is kept as the TAIL of at most `outputByteLimit` bytes, cut at a character boundary, and `truncated` says
//! that some of the front was let go of. The agent's `wait_for_exit` is held until the command ends, and is answered by the engine's own event
//! (`Ev::TerminalExited`) or, where there is no channel for it, by the next tick. A command ends with the Thread: when the program ends by itself
//! (`Terminals::drop`), when it ends by a signal (`end_all_from_signal`, called by the handler of `cli`), when the agent is gone (`gone`), and when
//! this program is killed outright (b798, `fix195`: nothing of it runs after SIGKILL, so each command is held to it by a holder of its own that ends the
//! group when the pipe it reads is closed, `os_process::guard_group`).
//!
//! WHAT `command` IS. The name of a program, with its words in `args`, is run as that program. A `command` that has a blank in it and no `args` at all is a LINE OF
//! SHELL SOURCE (`echo hi && pwd`), which is how Devin is said to word the commands it asks a client to run (its page, and T3 Code's reading of it: a real run has not
//! shown it yet), and a shell reads it (`source_command`); a way that is a file as a whole (a blank in the name of its folder) is still a program.
//!
//! WHAT IT REFUSES. A terminal that is not there (never made, or released) is a JSON-RPC error of bad parameters, at once and never a wait; a
//! `wait_for_exit` that is held when its terminal is released is answered by that error too. At most `MOST_TERMINALS` stand at once.
//!
//! WHAT IT DOES NOT. It asks nobody: the agent asks for its permissions by `session/request_permission` as it did, and a client that runs the command
//! is outside the agent's own sandbox, which is why a card does not say true yet. It draws nothing: a tool call whose content is
//! `{"type":"terminal","terminalId":...}` is a row with its title and its state and no lines (`transcript::details_of` has no arm for it), which the
//! report of the spike says and the test `a_tool_call_that_shows_a_terminal_is_a_row_and_nothing_breaks` pins. What a command leaves running in its
//! group after its own program has ended (a server that it began in the background) is not held to this program any more: the holder stands down
//! with the leader, as the group was left before.

use super::*;
use crate::os_process::{self, Pid};
use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// How many bytes of what a command printed are kept when the agent names no limit.
pub(super) const DEFAULT_LIMIT: usize = 1 << 20;
/// The most that is kept whatever the agent asks for: the tail of a command is held in memory.
pub(super) const MOST_LIMIT: usize = 16 << 20;
/// How many terminals a Thread has at once. An agent that makes more without releasing is told so, and the commands that run are the ones it has.
pub(super) const MOST_TERMINALS: usize = 16;
/// How much more than the limit is held before the front is let go of, so that a command that prints a lot is not copied at every read.
const SLACK: usize = 64 << 10;
/// How long a command that was asked to end (`terminal/kill`, `terminal/release`) is given before it is killed outright.
const GRACE: Duration = Duration::from_secs(2);
/// How long what a command printed last is waited for once the command itself is over: a program that it left running holds the pipe open, and is
/// not waited for longer than this.
const LAST_WORDS: Duration = Duration::from_millis(300);
/// The code of JSON-RPC's "invalid params": a terminal that is not there, a request that lacks what it needs.
const BAD_PARAMS: i64 = -32602;

/// The groups of the commands that run, for the one place that cannot hold the engine: the handler of a signal that ends the program. A slot holds
/// the number of a group, or 0. They are the whole process's, so a test never calls `end_all_from_signal`.
static GROUPS: [AtomicI32; MOST_TERMINALS] = [const { AtomicI32::new(0) }; MOST_TERMINALS];

/// Ends every command that this program runs, from the handler of a signal that ends the program (`cli::ended_by`): each is a group of its own, which
/// nothing else would end. It takes no lock and allocates nothing, as the other calls of that handler.
#[cfg(unix)]
pub(in crate::acp) fn end_all_from_signal() {
    for slot in &GROUPS {
        let group = slot.load(Ordering::Acquire);
        if group > 0 {
            let _ = os_process::kill_hard_group(group);
        }
    }
}

/// How a command ended: its code, or the signal that ended it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Exit {
    code: Option<u32>,
    signal: Option<i32>,
}

impl Exit {
    /// The words of the protocol: `exitCode` and `signal`, the one that is not so null.
    fn json(self) -> Value {
        json!({"exitCode": self.code, "signal": self.signal.map(signal_name)})
    }
}

/// What a signal is called, for the few that end a command; any other is `SIG` and its number.
fn signal_name(number: i32) -> String {
    match number {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        6 => "SIGABRT",
        9 => "SIGKILL",
        13 => "SIGPIPE",
        14 => "SIGALRM",
        15 => "SIGTERM",
        other => return format!("SIG{other}"),
    }
    .to_string()
}

/// What a command and the threads that read it hold in common.
#[derive(Default)]
struct Shared {
    /// The tail of what it printed.
    bytes: Vec<u8>,
    /// Some of the front of it was let go of.
    cut: bool,
    /// How many of the two readers have not come to the end of their pipe.
    readers: usize,
    /// How it ended, once it has and what it printed last was taken.
    exit: Option<Exit>,
}

fn held(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Keeps `bytes` as the end of what a command printed: the front is let go of once more than twice the limit is held, so a command that prints a lot is
/// not copied at every read.
fn keep(now: &mut Shared, bytes: &[u8], limit: usize) {
    now.bytes.extend_from_slice(bytes);
    if now.bytes.len() > limit.saturating_mul(2).max(limit + SLACK) {
        let front = now.bytes.len() - limit;
        now.bytes.drain(..front);
        now.cut = true;
    }
}

/// The text of what a command printed, as much as the limit allows, and whether any was left out. The cut never lands inside a character: what a
/// character would have lost of its front is dropped whole, and a character that is not whole yet at the end of what is read (the command is still
/// printing) waits for its last bytes. A line that is not UTF-8 is read in the OEM code page of the computer, where it has one (`cli::line_text`): that is
/// what a program of Windows prints on a console.
fn text_of(now: &Shared, limit: usize) -> (String, bool) {
    let mut start = now.bytes.len().saturating_sub(limit);
    if start > 0 || now.cut {
        while start < now.bytes.len() && now.bytes[start] & 0xC0 == 0x80 {
            start += 1;
        }
    }
    let tail = &now.bytes[start..];
    let text = match std::str::from_utf8(tail) {
        Ok(text) => text.to_string(),
        Err(error) if error.error_len().is_none() && now.exit.is_none() => String::from_utf8_lossy(&tail[..error.valid_up_to()]).into_owned(),
        // Nothing but a letter cut at the very end is wrong here (the command has ended): it is one replacement character.
        Err(error) if error.error_len().is_none() => String::from_utf8_lossy(tail).into_owned(),
        Err(_) => {
            let page = crate::acp::cli::oem_page();
            tail.split_inclusive(|byte| *byte == b'\n').map(|line| crate::acp::cli::line_text(line, page)).collect()
        }
    };
    (text, now.cut || start > 0)
}

/// How many bytes at the end of `bytes` are the front of a UTF-8 character whose last bytes have not come yet: 0 to 3. A byte that can begin no
/// character, and a front that no byte could finish, are not waited for.
fn unfinished(bytes: &[u8]) -> usize {
    // A character is four bytes at most, so the first of one that is not whole is among the last three bytes.
    for back in 1..=bytes.len().min(3) {
        let byte = bytes[bytes.len() - back];
        if byte & 0xC0 == 0x80 {
            continue;
        }
        let length = match byte {
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => 1,
        };
        return if length > back { back } else { 0 };
    }
    0
}

/// Reads one pipe to its end into what the command printed. The front of a character that a read ends in the middle of is held back until the read
/// that brings its rest, because the other pipe's reader may add its bytes in between and a character that was split by them is two broken ones;
/// if the pipe ends before the rest comes, the front goes in as it is.
fn read_pipe(mut pipe: impl Read, shared: Arc<Mutex<Shared>>, limit: usize) {
    // What is held back (three bytes at most) stands at the start of the chunk, and the next read goes in after it.
    let mut chunk = [0_u8; 8192 + 3];
    let mut held_back = 0;
    loop {
        match pipe.read(&mut chunk[held_back..]) {
            Ok(0) => break,
            Ok(got) => {
                let total = held_back + got;
                let whole = total - unfinished(&chunk[..total]);
                if whole > 0 {
                    keep(&mut held(&shared), &chunk[..whole], limit);
                }
                chunk.copy_within(whole..total, 0);
                held_back = total - whole;
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    let mut now = held(&shared);
    if held_back > 0 {
        keep(&mut now, &chunk[..held_back], limit);
    }
    now.readers = now.readers.saturating_sub(1);
}

/// Waits for the command to end, and says so: what it printed last is waited for a moment (not for a program that it left holding the pipe), then the
/// way it ended is kept, its place in the table of groups is let go of, the holder of its group stands down (the leader is over: what it left running
/// is as it was left) and the engine is woken. The holder is let go of BEFORE the end is told, so that a group that has nobody left in it is gone once
/// the agent has been told that the command is over.
fn watch(
    mut child: Child,
    shared: Arc<Mutex<Shared>>,
    slot: Option<usize>,
    wake: Option<std::sync::mpsc::Sender<Ev>>,
    guard: Option<os_process::GroupGuard>,
) {
    let status = child.wait();
    let until = Instant::now() + LAST_WORDS;
    while Instant::now() < until && held(&shared).readers > 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
    let exit = match &status {
        // The code of a program of Windows is 32 bits, and Rust gives the ones past 0x7FFFFFFF as a negative number (a crash is 0xC0000005): they are told
        // as the unsigned number that the protocol's `exitCode` is, and not as none, which says that a signal ended it. A Unix has no code below 0.
        Ok(status) => Exit { code: status.code().map(|code| code as u32), signal: os_process::signal_of(status) },
        Err(_) => Exit { code: None, signal: None },
    };
    if let Some(slot) = slot {
        GROUPS[slot].store(0, Ordering::Release);
    }
    if let Some(guard) = guard {
        guard.stand_down();
    }
    held(&shared).exit = Some(exit);
    if let Some(wake) = wake {
        let _ = wake.send(Ev::TerminalExited);
    }
}

/// Asks a command's group to end, and kills it outright if it has not by itself within `GRACE` and has still not been seen to end. A group is only
/// signalled again while its leader has not been taken (`Shared::exit`), so that the number is never one that the system has given to another.
fn end_gently(group: Pid, shared: Arc<Mutex<Shared>>) {
    let _ = os_process::terminate_group(group);
    let _ = std::thread::Builder::new().name("terminal-grace".into()).spawn(move || {
        std::thread::sleep(GRACE);
        if held(&shared).exit.is_none() {
            let _ = os_process::kill_hard_group(group);
        }
    });
}

/// Whether the `command` of a `terminal/create` is a line of shell source and no name of a program: it has a blank in it and the request has no `args`. A request that
/// gives `args` is a program with its words, and a way that is a file as a whole (`/Applications/My Tool/run`: a blank in the name of a folder) is that program, as it was.
fn is_source(command: &str, args: &[&str], folder: &Path) -> bool {
    args.is_empty() && command.contains(char::is_whitespace) && !folder.join(command).is_file()
}

/// The shell that reads a line of source: the person's own where it is one that reads POSIX source the way an agent writes it, else the plain shell (`/bin/sh`); on
/// Windows the shell of a pane, which `os_shell` hands a line in its own words.
fn source_shell(own: PathBuf) -> PathBuf {
    let reads_posix = own.file_stem().and_then(|name| name.to_str()).is_some_and(|name| matches!(name, "sh" | "bash" | "zsh" | "dash" | "ksh" | "ash"));
    if cfg!(windows) || reads_posix { own } else { crate::os_shell::plain_shell() }
}

/// The command that has a shell read `line`: no profile is read and nothing is asked of a person (`os_shell::command_args`), and the line is given as the shell wants it said.
fn source_command(line: &str) -> std::process::Command {
    let shell = source_shell(crate::os_shell::default_shell());
    let mut run = crate::os_exec::command(&shell);
    run.args(crate::os_shell::command_args(&shell));
    crate::os_shell::push_line(&mut run, &shell, &crate::limits::spelt_for(&shell, line));
    run
}

/// One command that the agent asked to have run.
struct Terminal {
    shared: Arc<Mutex<Shared>>,
    group: Pid,
    limit: usize,
}

/// What a Thread holds of the commands it runs for its agent.
#[derive(Default)]
pub(super) struct Terminals {
    next: u64,
    items: HashMap<String, Terminal>,
    /// The calls of `terminal/wait_for_exit` that wait for the end of a command: the id of the agent's request, and the terminal it is for.
    waiting: Vec<(Value, String)>,
}

impl Terminals {
    /// Whether the clock has something to do here: a `wait_for_exit` that is held is answered at the first tick after its command is over.
    pub(super) fn counts_time(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// The terminal that a request names, or the words of why there is none.
    fn find(&self, params: &Value) -> Result<(String, &Terminal), String> {
        let name = text(params, "terminalId").ok_or("terminalId: a terminal's id is needed")?;
        match self.items.get(name) {
            Some(terminal) => Ok((name.to_string(), terminal)),
            None => Err(format!("terminalId: there is no terminal {name:?} (it was never made, or it was released)")),
        }
    }

    /// Kills every command that is still running, without a wait: the Thread is over, or the agent that asked for them is gone.
    pub(super) fn end_all(&mut self) {
        for terminal in self.items.values() {
            if held(&terminal.shared).exit.is_none() {
                let _ = os_process::kill_hard_group(terminal.group);
            }
        }
    }

    /// The groups of the commands that have not ended, for the tests that look for what is left behind.
    #[cfg(any(test, test_support))]
    pub(super) fn groups(&self) -> Vec<Pid> {
        self.items.values().filter(|terminal| held(&terminal.shared).exit.is_none()).map(|terminal| terminal.group).collect()
    }
}

impl Drop for Terminals {
    fn drop(&mut self) {
        self.end_all();
    }
}

impl Engine {
    /// Whether this Thread tells its agent that it runs commands for it: its card says so, or the program was begun with `--client-terminal`.
    pub(super) fn serves_terminals(&self) -> bool {
        self.opts.client_terminal || self.vendor().is_some_and(|card| card.client_terminal)
    }

    /// One of the agent's five requests about a terminal. A Thread that did not say that it runs commands answers them as it answers any method it does
    /// not have, and runs nothing.
    pub(super) fn terminal_request(&mut self, id: Value, method: &str, params: &Value, out: &mut Vec<Out>) {
        if !self.serves_terminals() {
            out.push(Out::Agent(refuse(&id, NO_SUCH_METHOD, &format!("{method}: this client does not do that"))));
            return;
        }
        let answer = match method {
            "terminal/create" => self.terminal_create(params),
            "terminal/output" => self.terminal_output(params),
            "terminal/wait_for_exit" => return self.terminal_wait(id, params, out),
            "terminal/kill" => self.terminal_kill(params),
            _ => self.terminal_release(params, out),
        };
        out.push(Out::Agent(match answer {
            Ok(result) => reply(&id, result),
            Err((code, words)) => refuse(&id, code, &words),
        }));
    }

    fn terminal_create(&mut self, params: &Value) -> Result<Value, (i64, String)> {
        let bad = |words: &str| (BAD_PARAMS, words.to_string());
        let command = text(params, "command").filter(|command| !command.trim().is_empty()).ok_or_else(|| bad("command: a program to run is needed"))?;
        let args: Vec<&str> = match params.get("args") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(list)) => list.iter().map(|arg| arg.as_str().ok_or_else(|| bad("args: each is a string"))).collect::<Result<_, _>>()?,
            Some(_) => return Err(bad("args: a list of strings")),
        };
        let mut variables: Vec<(&str, &str)> = Vec::new();
        match params.get("env") {
            None | Some(Value::Null) => {}
            Some(Value::Array(list)) => {
                for entry in list {
                    let (Some(name), Some(value)) = (text(entry, "name"), text(entry, "value")) else {
                        return Err(bad("env: each is a name and a value"));
                    };
                    if name.is_empty() || name.contains('=') || name.contains('\0') || value.contains('\0') {
                        return Err(bad("env: a name is not empty and has no `=`, and neither has a NUL"));
                    }
                    variables.push((name, value));
                }
            }
            Some(_) => return Err(bad("env: a list of names and values")),
        }
        let folder = match params.get("cwd") {
            None | Some(Value::Null) => self.opts.cwd.clone(),
            Some(Value::String(dir)) if Path::new(dir).is_absolute() => PathBuf::from(dir),
            Some(_) => return Err(bad("cwd: an absolute path")),
        };
        let limit = match params.get("outputByteLimit") {
            None | Some(Value::Null) => DEFAULT_LIMIT,
            Some(number) => usize::try_from(number.as_u64().ok_or_else(|| bad("outputByteLimit: a number of bytes"))?).unwrap_or(MOST_LIMIT).min(MOST_LIMIT),
        };
        if self.terminals.items.len() >= MOST_TERMINALS {
            return Err((INTERNAL_ERROR, format!("{MOST_TERMINALS} terminals are open: release one before making another")));
        }
        let mut run = if is_source(command, &args, &folder) {
            source_command(command)
        } else {
            let mut run = crate::os_exec::command(command);
            run.args(&args);
            run
        };
        run.current_dir(&folder).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // The key of this pane is the Thread's own: a command that a model chose is not to read it from the environment.
        run.env_remove(chat::PANE_VARIABLE);
        for (name, value) in variables {
            run.env(name, value);
        }
        os_process::own_group(&mut run);
        let mut child = crate::catalogue::spawn_until(&mut run, Instant::now() + Duration::from_millis(500))
            .map_err(|error| (INTERNAL_ERROR, format!("could not run {command}: {}", crate::io_words::why(&error))))?;
        self.terminals.next += 1;
        let id = format!("term-{}", self.terminals.next);
        let group = Pid::try_from(child.id()).unwrap_or(0);
        let slot = GROUPS.iter().position(|slot| slot.compare_exchange(0, group, Ordering::AcqRel, Ordering::Acquire).is_ok());
        let shared = Arc::new(Mutex::new(Shared { readers: 2, ..Shared::default() }));
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        for pipe in [stdout.map(|pipe| Box::new(pipe) as Box<dyn Read + Send>), stderr.map(|pipe| Box::new(pipe) as Box<dyn Read + Send>)] {
            match pipe {
                Some(pipe) => {
                    let shared = shared.clone();
                    let _ = std::thread::Builder::new().name("terminal-read".into()).spawn(move || read_pipe(pipe, shared, limit));
                }
                None => held(&shared).readers -= 1,
            }
        }
        // Held to this program: a command that this program is killed under (SIGKILL, which nothing of it answers) is ended by its holder and not left
        // running. A group that cannot be held (nobody is left in it already, or the holder did not start) is left as it was before.
        let guard = os_process::guard_group(group).ok();
        let (shared_for_watch, wake) = (shared.clone(), self.events.clone());
        let _ = std::thread::Builder::new().name("terminal-wait".into()).spawn(move || watch(child, shared_for_watch, slot, wake, guard));
        self.terminals.items.insert(id.clone(), Terminal { shared, group, limit });
        Ok(json!({"terminalId": id}))
    }

    fn terminal_output(&self, params: &Value) -> Result<Value, (i64, String)> {
        let (_, terminal) = self.terminals.find(params).map_err(|words| (BAD_PARAMS, words))?;
        let now = held(&terminal.shared);
        let (output, truncated) = text_of(&now, terminal.limit);
        let mut said = json!({"output": output, "truncated": truncated});
        if let Some(exit) = now.exit {
            said["exitStatus"] = exit.json();
        }
        Ok(said)
    }

    /// `terminal/wait_for_exit`: answered at once when the command is over, and held when it is not.
    fn terminal_wait(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        match self.terminals.find(params).map(|(name, terminal)| (name, held(&terminal.shared).exit)) {
            Err(words) => out.push(Out::Agent(refuse(&id, BAD_PARAMS, &words))),
            Ok((_, Some(exit))) => out.push(Out::Agent(reply(&id, exit.json()))),
            Ok((name, None)) => self.terminals.waiting.push((id, name)),
        }
    }

    fn terminal_kill(&self, params: &Value) -> Result<Value, (i64, String)> {
        let (_, terminal) = self.terminals.find(params).map_err(|words| (BAD_PARAMS, words))?;
        if held(&terminal.shared).exit.is_none() {
            end_gently(terminal.group, terminal.shared.clone());
        }
        Ok(json!({}))
    }

    /// `terminal/release`: the command is killed if it is still running, the terminal is gone, and a `wait_for_exit` that was held for it is answered
    /// with the words that it was released.
    fn terminal_release(&mut self, params: &Value, out: &mut Vec<Out>) -> Result<Value, (i64, String)> {
        let (name, _) = self.terminals.find(params).map_err(|words| (BAD_PARAMS, words))?;
        if let Some(terminal) = self.terminals.items.remove(&name)
            && held(&terminal.shared).exit.is_none()
        {
            end_gently(terminal.group, terminal.shared.clone());
        }
        let waiting = std::mem::take(&mut self.terminals.waiting);
        for (id, of) in waiting {
            if of == name {
                out.push(Out::Agent(refuse(&id, BAD_PARAMS, &format!("terminalId: the terminal {name:?} was released while it was waited for"))));
            } else {
                self.terminals.waiting.push((id, of));
            }
        }
        Ok(json!({}))
    }

    /// Answers the `wait_for_exit` calls whose command is over. It is called when the watcher says so (`Ev::TerminalExited`) and at each tick.
    pub(super) fn answer_terminal_waiters(&mut self, out: &mut Vec<Out>) {
        if self.terminals.waiting.is_empty() {
            return;
        }
        let waiting = std::mem::take(&mut self.terminals.waiting);
        for (id, name) in waiting {
            let exit = self.terminals.items.get(&name).and_then(|terminal| held(&terminal.shared).exit);
            match exit {
                Some(exit) => out.push(Out::Agent(reply(&id, exit.json()))),
                None => self.terminals.waiting.push((id, name)),
            }
        }
    }

    /// The agent is gone, and so is what it could still ask of the commands that it had: they end, and nothing waits for them.
    pub(super) fn end_terminals(&mut self) {
        self.terminals.end_all();
        self.terminals.waiting.clear();
    }
}

#[cfg(any(test, test_support))]
impl Engine {
    /// The groups of the commands that have not ended, for the tests that look for what is left behind.
    pub(in crate::acp) fn terminal_groups(&self) -> Vec<Pid> {
        self.terminals.groups()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(parts: &[&[u8]], limit: usize) -> Shared {
        let mut now = Shared::default();
        for part in parts {
            keep(&mut now, part, limit);
        }
        now
    }

    #[test]
    fn what_fits_is_kept_whole_and_is_not_called_cut() {
        let now = kept(&[b"hello ", b"world\n"], 100);
        assert_eq!(text_of(&now, 100), ("hello world\n".to_string(), false));
    }

    #[test]
    fn what_does_not_fit_keeps_the_end_and_says_it_was_cut() {
        let now = kept(&[b"0123456789abcdef"], 10);
        assert_eq!(text_of(&now, 10), ("6789abcdef".to_string(), true));
        let nothing = kept(&[b"abc"], 0);
        assert_eq!(text_of(&nothing, 0), (String::new(), true), "a limit of nothing keeps nothing, and says that some was left out");
    }

    #[test]
    fn a_cut_never_begins_inside_a_letter() {
        // Ten letters of two bytes: the last five bytes begin on the second byte of a letter, so that letter goes, and what is left is four bytes.
        let letters = "\u{e9}".repeat(10);
        let now = kept(&[letters.as_bytes()], 5);
        assert_eq!(text_of(&now, 5), ("\u{e9}\u{e9}".to_string(), true));
        // Three bytes of a letter of three: the cut would keep two of them, which is no letter at all.
        let euro = "\u{20ac}".repeat(4);
        let now = kept(&[euro.as_bytes()], 5);
        assert_eq!(text_of(&now, 5), ("\u{20ac}".to_string(), true));
    }

    #[test]
    fn a_letter_that_is_not_whole_yet_waits_for_its_last_byte_while_the_command_runs_and_is_told_as_it_is_once_it_ended() {
        let mut now = kept(&[b"ab", &[0xC3]], 100);
        assert_eq!(text_of(&now, 100), ("ab".to_string(), false), "the first byte of a letter waits");
        keep(&mut now, &[0xA9], 100);
        assert_eq!(text_of(&now, 100), ("ab\u{e9}".to_string(), false));
        let mut broken = kept(&[b"ab", &[0xC3]], 100);
        broken.exit = Some(Exit { code: Some(0), signal: None });
        assert_eq!(text_of(&broken, 100), ("ab\u{fffd}".to_string(), false), "a command that ended is told as it is");
    }

    /// A pipe that hands over its parts one to a read. Before every part but the first the OTHER pipe prints a bar into the same buffer, which is
    /// what happens when the two readers take turns in the middle of a letter.
    struct Turns {
        parts: Vec<&'static [u8]>,
        next: usize,
        other: Arc<Mutex<Shared>>,
    }

    impl Read for Turns {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let Some(part) = self.parts.get(self.next) else { return Ok(0) };
            if self.next > 0 {
                keep(&mut held(&self.other), b"|", 100);
            }
            self.next += 1;
            buf[..part.len()].copy_from_slice(part);
            Ok(part.len())
        }
    }

    #[test]
    fn a_letter_cut_between_two_reads_of_a_pipe_is_whole_when_the_other_pipes_bytes_came_between() {
        let cases: [(Vec<&'static [u8]>, &str); 5] = [
            (vec![b"<\xC3", b"\xA9>"], "<|\u{e9}>"),
            (vec![b"<\xE2\x82", b"\xAC>"], "<|\u{20ac}>"),
            (vec![b"<\xE2", b"\x82\xAC>"], "<|\u{20ac}>"),
            (vec![b"<\xF0\x9F\x98", b"\x80>"], "<|\u{1f600}>"),
            // Three reads for one letter: its first bytes wait for the rest, whatever the other pipe prints at each turn.
            (vec![b"<\xF0", b"\x9F", b"\x98\x80>"], "<||\u{1f600}>"),
        ];
        for (parts, said) in cases {
            let shared = Arc::new(Mutex::new(Shared { readers: 1, ..Shared::default() }));
            read_pipe(Turns { parts, next: 0, other: shared.clone() }, shared.clone(), 100);
            let now = held(&shared);
            assert_eq!(text_of(&now, 100), (said.to_string(), false));
            assert_eq!(now.readers, 0);
        }
    }

    #[test]
    fn a_letter_that_never_gets_its_rest_goes_in_as_it_is_when_its_pipe_ends() {
        let shared = Arc::new(Mutex::new(Shared { readers: 1, ..Shared::default() }));
        // The first two bytes of a letter of three, and the pipe is closed.
        read_pipe(&[b'a', 0xE2, 0x82][..], shared.clone(), 100);
        assert_eq!(held(&shared).bytes, vec![b'a', 0xE2, 0x82]);
    }

    #[test]
    fn only_the_front_of_a_letter_that_could_still_be_finished_is_held_back() {
        let table: [(&[u8], usize); 17] = [
            (b"", 0),
            (b"abc", 0),
            // The front of a letter of two, three and four bytes: all of it that came is held.
            (b"ab\xC3", 1),
            (b"ab\xE2", 1),
            (b"ab\xE2\x82", 2),
            (b"ab\xF0", 1),
            (b"ab\xF0\x9F", 2),
            (b"ab\xF0\x9F\x98", 3),
            // A letter that is whole, in each length.
            ("\u{e9}".as_bytes(), 0),
            ("\u{20ac}".as_bytes(), 0),
            ("\u{1f600}".as_bytes(), 0),
            // Bytes that no letter could be finished from: the front of a letter that a plain byte follows, stray continuation bytes, bytes that begin none.
            (b"\xE2A", 0),
            (b"\x80\x80\x80\x80", 0),
            (b"\xC0", 0),
            (b"\xC1\xBF", 0),
            (b"\xF5", 0),
            (b"\xFF", 0),
        ];
        for (bytes, held_back) in table {
            assert_eq!(unfinished(bytes), held_back, "{bytes:?}");
        }
    }

    #[test]
    fn a_command_that_prints_a_great_deal_is_held_within_a_bound_and_its_end_is_what_is_kept() {
        let mut now = Shared::default();
        let limit = 1000;
        // 12,000 lines of seven bytes are more than the limit and its slack, so the front is let go of more than once.
        for round in 0..12_000_u32 {
            keep(&mut now, format!("{round:06}\n").as_bytes(), limit);
            assert!(now.bytes.len() <= (limit * 2).max(limit + SLACK) + 7, "{} bytes held after {round}", now.bytes.len());
        }
        assert!(now.cut, "some of the front was let go of");
        let (text, cut) = text_of(&now, limit);
        assert!(cut && text.len() <= limit && text.ends_with("011999\n"), "{text:?}");
    }

    /// The sentence of a Russian Windows, and the bytes of the OEM code page 866 that a program of Windows prints it in on a console.
    const RUSSIAN: &str = "Системе не удается найти указанный путь.";
    const IN_866: &[u8] = b"\x91\xa8\xe1\xe2\xa5\xac\xa5 \xad\xa5 \xe3\xa4\xa0\xa5\xe2\xe1\xef \xad\xa0\xa9\xe2\xa8 \xe3\xaa\xa0\xa7\xa0\xad\xad\xeb\xa9 \xaf\xe3\xe2\xec.";

    #[test]
    fn a_line_that_is_not_utf8_is_read_in_the_code_page_of_the_computer_and_a_line_that_is_utf8_is_as_it_was_said() {
        let now = kept(&[IN_866, b"\r\n", RUSSIAN.as_bytes(), b"\n"], 1000);
        let (text, cut) = text_of(&now, 1000);
        assert!(!cut);
        let page = crate::acp::cli::oem_page();
        if page == Some(866) {
            assert_eq!(text, format!("{RUSSIAN}\r\n{RUSSIAN}\n"));
        }
        if page.is_none() {
            // Where there is no such page (not Windows) what is not UTF-8 is a replacement character, as it was.
            assert_eq!(text, format!("{}\r\n{RUSSIAN}\n", String::from_utf8_lossy(IN_866)));
        } else {
            assert!(!text.contains('\u{fffd}'), "letters that UTF-8 has no place for came out as replacement characters: {text:?}");
        }
    }

    #[test]
    fn a_command_with_a_blank_and_no_args_is_a_line_of_source_and_any_other_is_a_program() {
        let folder = crate::testkit::scratch::Scratch::new("source-or-program");
        folder.create();
        std::fs::write(folder.path().join("my tool"), "").expect("a file with a blank in its name");
        let whole = folder.path().join("my tool").to_string_lossy().into_owned();
        let table: [(&str, &[&str], bool); 9] = [
            ("echo hi && pwd", &[], true),
            ("ls\t-l", &[], true),
            ("cd a\nls", &[], true),
            ("echo", &[], false),
            ("sh", &["-c", "echo hi && pwd"], false),
            ("echo hi && pwd", &["more"], false),
            // A way that is a file as a whole is a program, whether it is said whole or from the folder of the command.
            ("my tool", &[], false),
            (&whole, &[], false),
            ("my tools", &[], true),
        ];
        for (command, args, source) in table {
            assert_eq!(is_source(command, args, folder.path()), source, "{command:?} {args:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_persons_own_shell_reads_a_line_when_it_reads_posix_and_the_plain_shell_reads_it_when_it_does_not() {
        for own in ["/bin/zsh", "/opt/homebrew/bin/bash", "/bin/sh", "/usr/bin/dash", "/bin/ksh"] {
            assert_eq!(source_shell(PathBuf::from(own)), PathBuf::from(own), "{own}");
        }
        for own in ["/opt/homebrew/bin/fish", "/usr/local/bin/nu", "/usr/sbin/nologin", "/bin/tcsh"] {
            assert_eq!(source_shell(PathBuf::from(own)), PathBuf::from("/bin/sh"), "{own}");
        }
    }

    /// On Windows no shell is swapped for another: the shell of the pane reads the line, whatever its name is, because each one is handed a line in its own words (`os_shell::push_line`).
    #[cfg(windows)]
    #[test]
    fn on_windows_the_shell_of_the_pane_reads_a_line_whatever_it_is_called() {
        for own in [r"C:\Windows\System32\cmd.exe", r"C:\Program Files\PowerShell\7\pwsh.exe", r"C:\Program Files\Git\bin\bash.exe", r"C:\Tools\fish.exe", r"C:\Tools\nu.exe"] {
            assert_eq!(source_shell(PathBuf::from(own)), PathBuf::from(own), "{own}");
        }
    }

    #[test]
    fn signals_are_named_and_the_others_are_numbered() {
        assert_eq!((signal_name(9).as_str(), signal_name(15).as_str(), signal_name(31).as_str()), ("SIGKILL", "SIGTERM", "SIG31"));
        assert_eq!(Exit { code: None, signal: Some(15) }.json(), json!({"exitCode": null, "signal": "SIGTERM"}));
        assert_eq!(Exit { code: Some(3), signal: None }.json(), json!({"exitCode": 3, "signal": null}));
    }
}
