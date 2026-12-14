//! `cursio machine list [--json] [--probe]` (build145, t7): the Computers of the config by name and kind, for a person and for the tool `machines`,
//! which is how a Manager reads the names that the `machine` argument of the other tools takes. It only reads.
//!
//! What the config knows of a Computer is its name, whether the entry names a program of its own to run there (`command`), and whether the window
//! keeps watch on it. It does not know whether the Computer is up or which agents are installed on it: that is what an ssh connection says, and what
//! the window knows of its Computers (a chip, a veil, a list of panes) lives in the window and is not on disk. So the list says names and kinds only,
//! and `--probe` asks each Computer once, all of them at the same time, for 5 seconds at most, with the one question that starts nothing there:
//! `cursio --build`, which prints a line and ends. An agent's own state on a Computer is not asked.
//!
//! Never printed: the host, the text of a `command`, an ssh option, a host key, and anything that the far end said. A Computer that does not
//! answer is told in a few fixed words (`why`), not in ssh's own.

use super::{Args, Done};
use crate::config::{Config, MachineConfig};
use serde_json::{Value, json};
use std::io::Read;
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long one Computer may take to answer a probe: the login and the one line of the program together.
pub(crate) const PROBE_PATIENCE: Duration = Duration::from_secs(5);

/// How many Computers one probe asks: a list of hundreds is not a list of Computers that a person set up, and each ask is an ssh of its own.
pub(crate) const PROBE_MOST: usize = 24;

/// The most of a name that is said: a name is a chip's label, and one that is a paragraph is no name.
const NAME_MOST: usize = 60;

/// What a far end may say that is read at all, in bytes: a line, and a login's few. The rest is let go of, never kept.
const SAID_MOST: u64 = 16 * 1024;

/// What a probe found of one Computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    /// ssh got there and the Cursio there answered.
    pub ready: bool,
    /// What is wrong, in the words of this file, when it is not ready.
    pub why: Option<String>,
}

impl Answer {
    fn ready() -> Answer {
        Answer { ready: true, why: None }
    }

    fn not(why: impl Into<String>) -> Answer {
        Answer { ready: false, why: Some(why.into()) }
    }
}

/// What kind of Computer an entry is: the usual one, where Cursio is looked for on the paths it is put in, or one whose entry names the Cursio to
/// run there.
pub(crate) fn kind_of(machine: &MachineConfig) -> &'static str {
    match machine.command.as_deref().map(str::trim) {
        Some(command) if !command.is_empty() => "program",
        _ => "ssh",
    }
}

/// A Computer's name as it is said: the marks that turn a line round are left out (they are not counted), it is cut where a whole cluster ends, and a line break or a tab in it is a space.
fn name_of(machine: &MachineConfig) -> String {
    let name = crate::wire::without_turning(&machine.name);
    crate::graphemes::head(name.trim(), NAME_MOST).chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// The list as JSON: one object for each Computer with the same keys whatever the data (`ready` and `why` are `null` while nobody asked). `answers`
/// are the probe's, in the order of the Computers.
pub(crate) fn machine_list_json(machines: &[MachineConfig], answers: Option<&[Answer]>) -> Value {
    Value::Array(
        machines
            .iter()
            .enumerate()
            .map(|(at, machine)| {
                let answer = answers.and_then(|answers| answers.get(at));
                json!({
                    "name": name_of(machine),
                    "kind": kind_of(machine),
                    "watch": machine.watch,
                    "ready": answer.map(|answer| answer.ready),
                    "why": answer.and_then(|answer| answer.why.clone()),
                })
            })
            .collect(),
    )
}

/// The list as a person reads it: a line for each Computer, and one line that says there is none.
pub(crate) fn machine_list_text(machines: &[MachineConfig], answers: Option<&[Answer]>) -> String {
    if machines.is_empty() {
        return "no Computer is set up: see [[machine]] in the config\n".to_string();
    }
    let mut out = String::new();
    for (at, machine) in machines.iter().enumerate() {
        let name = name_of(machine);
        let kind = kind_of(machine);
        match answers.and_then(|answers| answers.get(at)) {
            None => out.push_str(&format!("{name}  {kind}\n")),
            Some(Answer { ready: true, .. }) => out.push_str(&format!("{name}  {kind}  ready\n")),
            Some(Answer { why, .. }) => out.push_str(&format!("{name}  {kind}  not ready: {}\n", why.as_deref().unwrap_or("no word from it"))),
        }
    }
    out
}

/// `cursio machine list [--json] [--probe]`, with the arguments that `machine_cmd` read: the one word `list` and the two flags.
pub(super) fn list_cmd(args: &Args) -> Done {
    let (config, problem) = Config::load();
    if let Some(problem) = problem {
        eprintln!("cursio: {problem}");
    }
    let answers = args.flag(&["--probe"]).then(|| probe_all(&config.machines, PROBE_PATIENCE));
    if args.flag(&["--json"]) {
        println!("{}", serde_json::to_string_pretty(&machine_list_json(&config.machines, answers.as_deref())).unwrap_or_default());
    } else {
        print!("{}", machine_list_text(&config.machines, answers.as_deref()));
    }
    Ok(0)
}

/// Asks the Computers, all at the same time (the first `PROBE_MOST` of them; the others are told that they were not asked), and gives the answers
/// in the order of the Computers.
pub(crate) fn probe_all(machines: &[MachineConfig], patience: Duration) -> Vec<Answer> {
    probe_all_with(&crate::remote::program(), machines, patience, PROBE_MOST)
}

/// `probe_all` with the ssh to run and how many are asked (a test asks a few: a burst of new programs is what this Mac does not take).
pub(crate) fn probe_all_with(program: &str, machines: &[MachineConfig], patience: Duration, most: usize) -> Vec<Answer> {
    std::thread::scope(|scope| {
        let asked: Vec<_> = machines
            .iter()
            .take(most)
            .map(|machine| scope.spawn(move || probe_with(program, machine, patience)))
            .collect();
        let mut answers: Vec<Answer> =
            asked.into_iter().map(|one| one.join().unwrap_or_else(|_| Answer::not("the question could not be put"))).collect();
        answers.extend(machines.iter().skip(most).map(|_| Answer::not(format!("not asked: only the first {most} are"))));
        answers
    })
}

/// Asks one Computer whether it answers and has Cursio: `cursio --build` there, over ssh with no terminal, no password and no new host key
/// (the options every connection of Cursio's has), ended when `patience` is over. What it starts there is a program that prints a line and ends.
pub(crate) fn probe_with(program: &str, machine: &MachineConfig, patience: Duration) -> Answer {
    // A host that ssh would read as an option, or that has a space or a control character in it, is not given to it at all.
    if !crate::remote::is_place(&machine.host) {
        return Answer::not("its host is not a name ssh can take");
    }
    let mut command = crate::os_exec::command(program);
    command
        .args(crate::remote::exec_args(machine, &["--build".to_string()]))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // This may be a thread that blocks signals, and ssh must be one that can be asked to end (as `remote` starts it).
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // SAFETY: the closure only makes async-signal-safe calls, as it must between fork and exec.
        unsafe {
            command.pre_exec(|| {
                crate::pty::unblock_signals();
                Ok(())
            });
        }
    }
    let Ok(mut child) = command.spawn() else {
        return Answer::not("ssh could not be started");
    };
    let said = side(child.stderr.take());
    let _printed = side(child.stdout.take());
    let deadline = Instant::now() + patience;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break None,
        }
    };
    let Some(status) = status else {
        return Answer::not(format!("no answer in {} seconds", patience.as_secs().max(1)));
    };
    // What ssh said is read only for what it means, never kept or shown. A far end that holds its pipe open after it ended is not waited for.
    let said = said.recv_timeout(Duration::from_millis(300)).unwrap_or_default();
    judged(status.code(), &said)
}

/// What the end of `ssh ... cursio --build` means. 0 is a Cursio that answered. 255 is ssh itself, which says why on its error output; 126
/// and 127 are the far shell that did not find Cursio. Any other code is a Cursio that answered with a complaint of its own (an old one does not
/// know `--build`), so it is there.
pub(crate) fn judged(code: Option<i32>, said: &str) -> Answer {
    use crate::remote::{Needs, cursio_is_not_there, needs_of};
    match code {
        Some(0) => Answer::ready(),
        Some(255) | None => Answer::not(match needs_of(said) {
            Some(Needs::Login) => "ssh needs a key: no password is asked",
            Some(Needs::HostKey { changed: false }) => "ssh does not know its host key yet",
            Some(Needs::HostKey { changed: true }) => "its host key is not the one ssh has on record",
            Some(Needs::Cursio) => "Cursio is not installed there, or not where its entry looks",
            Some(Needs::Build) => "another build of Cursio runs there",
            Some(Needs::Unanswered) => "ssh asked a question that nobody answered",
            None => "ssh could not reach it",
        }),
        Some(code) if cursio_is_not_there(code, said) => Answer::not("Cursio is not installed there, or not where its entry looks"),
        Some(_) => Answer::ready(),
    }
}

/// A thread that reads at most `SAID_MOST` bytes of a pipe and says them as text, so that a far end that prints for ever fills nothing here.
fn side<R: Read + Send + 'static>(pipe: Option<R>) -> mpsc::Receiver<String> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = pipe {
            let _ = pipe.take(SAID_MOST).read_to_end(&mut bytes);
        }
        let _ = send.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    receive
}

#[cfg(test)]
mod tests;
