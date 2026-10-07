//! Reaching another computer.
//!
//! ssh is asked to run `cursio --stdio` there, which joins its input and output
//! to the session server of that computer. What ssh says and hears is made
//! into a socket here, so that a remote machine is reached the way the
//! session server of this one is: by a connection that can be made again when
//! it breaks. Nothing but ssh is needed between the two, and ssh does the
//! logging in, with whatever keys, agent and settings the user has for it.

use crate::config::MachineConfig;
#[cfg(feature = "gui")]
use crate::session::Connector;
use crate::stdio;
use std::io::{self, BufRead as _, BufReader, Read};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt as _;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a machine may take to say it is there, counting the login and
/// the start of the session server on the other side.
const CONNECT: Duration = Duration::from_secs(25);
/// How much of what ssh complained about is kept, to be shown.
const KEEP: usize = 4000;
/// How long to wait for the end of what ssh had to say, once it is gone.
const LAST_WORDS: Duration = Duration::from_millis(500);
/// How much a login may print before the line that matters.
const BANNER: usize = 256 * 1024;

/// The program that speaks ssh: `ssh`, or what `CURSIO_SSH` says (tests use a
/// stand-in for it).
fn program() -> String {
    std::env::var("CURSIO_SSH")
        .ok()
        .filter(|program| !program.trim().is_empty())
        .unwrap_or_else(|| "ssh".to_string())
}

/// Text made safe to be one word of a POSIX shell.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What the other computer is told to run. It is a small `sh` script in
/// quotes, so that it means the same whatever login shell is there (fish and
/// csh included), and it adds to the PATH the places such tools are put in:
/// the PATH of a command run over ssh is bare.
pub fn remote_command(command: Option<&str>) -> String {
    remote_script(command, " --stdio")
}

/// Cursio on the other computer, run with these words (each of them one word
/// there, whatever is in it).
pub fn remote_command_with(command: Option<&str>, args: &[String]) -> String {
    let words: String = args.iter().map(|arg| format!(" {}", quote(arg))).collect();
    remote_script(command, &words)
}

fn remote_script(command: Option<&str>, words: &str) -> String {
    let cursio = command
        .map(str::trim)
        .filter(|command| !command.is_empty())
        .unwrap_or("cursio");
    let script = format!(
        "PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:$HOME/bin:/opt/homebrew/bin:/usr/local/bin:$PATH\"; \
         export PATH; exec {cursio}{words}"
    );
    format!("sh -c {}", quote(&script))
}

/// The arguments for ssh. The user's own come first: for an option given
/// twice, ssh keeps the first.
pub fn ssh_args(machine: &MachineConfig) -> Vec<String> {
    ssh_args_to_run(machine, remote_command(machine.command.as_deref()))
}

/// The arguments for ssh to run Cursio there with `args`.
pub fn exec_args(machine: &MachineConfig, args: &[String]) -> Vec<String> {
    ssh_args_to_run(machine, remote_command_with(machine.command.as_deref(), args))
}

fn ssh_args_to_run(machine: &MachineConfig, remote: String) -> Vec<String> {
    let mut args = machine.ssh_args.clone();
    for option in [
        // Nobody is there to type a password or to say yes to a new host:
        // that is for a terminal, once.
        "BatchMode=yes",
        "ConnectTimeout=10",
        // A network that drops without a word is noticed, and the window
        // starts looking for the machine again.
        "ServerAliveInterval=15",
        "ServerAliveCountMax=3",
        // What matters is in the error; the chatter is not.
        "LogLevel=ERROR",
    ] {
        args.push("-o".to_string());
        args.push(option.to_string());
    }
    // No terminal: the connection carries bytes of a protocol.
    args.push("-T".to_string());
    args.push("--".to_string());
    args.push(machine.host.clone());
    args.push(remote);
    args
}

/// What went wrong, as it should be put to the user: what ssh said, and, for
/// the things that go wrong most, what to do about it.
pub fn explain(said: &str, host: &str) -> String {
    let lines: Vec<&str> = said
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let tail = lines.len().saturating_sub(8);
    let mut text = lines[tail..].join("\n");
    if text.is_empty() {
        text = format!("{host} closed the connection without saying why");
    }
    let lower = said.to_lowercase();
    let hint = if lower.contains("permission denied") || lower.contains("too many authentication") {
        Some(format!(
            "Cursio logs in without asking for anything. Set up a key for {host} (ssh-copy-id), \
             or an agent that has it, and try `ssh {host}` in a terminal once."
        ))
    } else if lower.contains("host key verification failed")
        || lower.contains("host key") && lower.contains("changed")
    {
        Some(format!(
            "ssh does not trust {host} yet. Connect to it from a terminal once, and say yes."
        ))
    } else if lower.contains("command not found")
        || lower.contains("not found") && lower.contains("cursio")
        || lower.contains("no such file") && lower.contains("cursio")
    {
        Some(
            "Cursio is not installed on that computer, or is not where it is looked for. \
             Install it there, or give its place as `command` in the config."
                .to_string(),
        )
    } else if lower.contains("could not resolve") || lower.contains("name or service not known") {
        Some(format!("The name {host} is not known. Check it, and the network."))
    } else if lower.contains("timed out") || lower.contains("connection refused") || lower.contains("no route") {
        Some(format!("{host} cannot be reached. Is it on, and is the network up?"))
    } else {
        None
    };
    match hint {
        Some(hint) => format!("{text}\n\n{hint}"),
        None => text,
    }
}

/// One connection to the session server of a machine, for a command line
/// that works its panes.
pub fn connect_machine(machine: &MachineConfig) -> io::Result<UnixStream> {
    connect_with(&program(), machine, CONNECT)
}

/// How a command that was run on another computer ended.
#[derive(Debug)]
pub struct Executed {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Runs Cursio on another computer with `args`. With `inherit` its output is
/// this program's own, and what is typed goes to it; without, it is returned.
/// A connection that could not be made is an error with what to do about it,
/// not a command that failed.
pub fn exec(machine: &MachineConfig, args: &[String], inherit: bool) -> io::Result<Executed> {
    exec_with(&program(), machine, args, inherit)
}

fn exec_with(program: &str, machine: &MachineConfig, args: &[String], inherit: bool) -> io::Result<Executed> {
    let mut command = Command::new(program);
    command
        .args(exec_args(machine, args))
        .stdin(if inherit { Stdio::inherit() } else { Stdio::null() })
        .stdout(if inherit { Stdio::inherit() } else { Stdio::piped() })
        .stderr(Stdio::piped());
    // SAFETY: the closure only makes async-signal-safe calls, as it must
    // between fork and exec.
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|error| io::Error::new(error.kind(), format!("cannot run {program}: {error}")))?;
    let stderr = child.stderr.take();
    let said = std::thread::Builder::new().name("ssh errors".into()).spawn(move || {
        let mut text = String::new();
        if let Some(mut stderr) = stderr {
            let mut bytes = Vec::new();
            let _ = stderr.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    })?;
    let mut stdout = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        stdout = String::from_utf8_lossy(&bytes).into_owned();
    }
    let status = child.wait()?;
    let stderr = said.join().unwrap_or_default();
    // ssh itself ends with 255 when it could not do what it was asked.
    let code = status.code().unwrap_or(255);
    if code == 255 && !stderr.trim().is_empty() {
        return Err(io::Error::other(explain(&stderr, &machine.host)));
    }
    Ok(Executed { code, stdout, stderr })
}

/// How to reach a machine, as many times as it takes: every call makes a new
/// ssh connection.
#[cfg(feature = "gui")]
pub fn connector(machine: &MachineConfig) -> Connector {
    let machine = machine.clone();
    Arc::new(move || connect_with(&program(), &machine, CONNECT))
}

/// Starts ssh, waits for the far end to say it is ready, and returns the
/// socket that is joined to it.
fn connect_with(program: &str, machine: &MachineConfig, timeout: Duration) -> io::Result<UnixStream> {
    let mut command = Command::new(program);
    command
        .args(ssh_args(machine))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // This may be a thread of the system's pool, which blocks signals; ssh
    // must be one that can be asked to end.
    // SAFETY: the closure only makes async-signal-safe calls, as it must
    // between fork and exec.
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|error| io::Error::new(error.kind(), format!("cannot run {program}: {error}")))?;
    let (Some(stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        return Err(io::Error::other("ssh gave no way to talk to it"));
    };

    // What ssh complains about is kept for the error. The sender is dropped
    // when the listening ends, which is how it is told.
    let said = Arc::new(Mutex::new(String::new()));
    let (listening_over, listened) = mpsc::channel::<()>();
    {
        let said = said.clone();
        std::thread::Builder::new()
            .name("ssh errors".into())
            .spawn(move || {
                let _listening_over = listening_over;
                let mut stderr = stderr;
                let mut chunk = [0_u8; 1024];
                while let Ok(read) = stderr.read(&mut chunk) {
                    if read == 0 {
                        break;
                    }
                    let mut said = said.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    if said.len() < KEEP {
                        said.push_str(&String::from_utf8_lossy(&chunk[..read]));
                    }
                }
            })?;
    }

    // The far end's first line that says it is ready; what comes before it is
    // the login's own talk.
    let (found, ready) = mpsc::channel();
    std::thread::Builder::new()
        .name("ssh waits".into())
        .spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = Vec::new();
            let mut skipped = 0;
            loop {
                line.clear();
                match reader.read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        if stdio::is_ready_line(&String::from_utf8_lossy(&line)) {
                            let _ = found.send(reader);
                            return;
                        }
                        skipped += read;
                        if skipped > BANNER {
                            break;
                        }
                    }
                }
            }
            // `found` is dropped without a word: it did not come.
        })?;

    match ready.recv_timeout(timeout) {
        Ok(reader) => {
            let (window, far) = UnixStream::pair()?;
            stdio::bridge(far, reader, stdin);
            // Whoever is left of the connection is waited for, so that none
            // is left as a ghost.
            std::thread::Builder::new()
                .name("ssh reaper".into())
                .spawn(move || {
                    let _ = child.wait();
                })?;
            Ok(window)
        }
        Err(failure) => {
            let timed_out = matches!(failure, RecvTimeoutError::Timeout);
            // An ssh that is giving up is let to finish what it has to say.
            reap(&mut child, if timed_out { Duration::ZERO } else { Duration::from_millis(500) });
            // The last of what ssh said is in by the time its pipe closes. Not
            // for long, though: something ssh started (a proxy, a helper) may
            // hold the pipe open after ssh itself is gone.
            let _ = listened.recv_timeout(LAST_WORDS);
            let said = said.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
            let mut message = explain(&said, &machine.host);
            if timed_out && said.trim().is_empty() {
                message = format!(
                    "{} did not answer within {} seconds",
                    machine.host,
                    timeout.as_secs()
                );
            }
            Err(io::Error::other(message))
        }
    }
}

/// Waits for a process that is ending, and ends it if it does not.
fn reap(child: &mut Child, grace: Duration) {
    let started = std::time::Instant::now();
    while started.elapsed() < grace {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::os::unix::fs::PermissionsExt as _;

    fn machine() -> MachineConfig {
        MachineConfig {
            name: "devbox".into(),
            host: "me@devbox.example.com".into(),
            command: None,
            ssh_args: Vec::new(),
        }
    }

    /// A program that stands in for ssh, removed when the test is done.
    struct Fake(std::path::PathBuf);

    impl Fake {
        fn new(name: &str, script: &str) -> Fake {
            let dir = std::env::temp_dir().join(format!("cursio-remote-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            Fake(path)
        }

        fn program(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            if let Some(dir) = self.0.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }

    #[test]
    fn text_is_quoted_for_a_shell() {
        assert_eq!(quote("plain"), "'plain'");
        assert_eq!(quote("it's"), r"'it'\''s'");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn the_far_end_is_started_the_same_way_whatever_its_login_shell() {
        let command = remote_command(None);
        assert!(command.starts_with("sh -c '"));
        assert!(command.ends_with("exec cursio --stdio'"));
        assert!(command.contains("$HOME/.cargo/bin"));
        // A place given in the config is used as it is.
        let command = remote_command(Some("~/bin/cursio"));
        assert!(command.ends_with("exec ~/bin/cursio --stdio'"));
        // Quotes in it cannot end the script early.
        let command = remote_command(Some("/opt/it's/cursio"));
        assert!(command.contains(r"/opt/it'\''s/cursio"));
        assert_eq!(remote_command(Some("  ")), remote_command(None));
    }

    #[test]
    fn what_is_run_there_is_one_word_for_each_word_whatever_is_in_it() {
        // The far end's login shell runs `sh -c` of the script, as it is run
        // here, with `printf` for Cursio: it says what it was given, a line each.
        let args: Vec<String> = ["send", "it's \"fine\"", "$HOME; echo pwned", "a  b", "", "`id`"]
            .iter()
            .map(|word| word.to_string())
            .collect();
        let command = remote_command_with(Some("printf '%s\\n'"), &args);
        let out = Command::new("sh").arg("-c").arg(&command).output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        let lines: Vec<&str> = said.split('\n').collect();
        assert_eq!(&lines[..args.len()], &args.iter().map(String::as_str).collect::<Vec<_>>()[..], "{said:?}");
    }

    /// A stand-in for ssh that runs what it is told to run, here.
    fn here() -> Fake {
        Fake::new("ssh-here", "for last; do :; done; exec sh -c \"$last\"")
    }

    fn running(command: &str) -> MachineConfig {
        MachineConfig { command: Some(command.into()), ..machine() }
    }

    #[test]
    fn a_command_run_on_a_machine_says_what_it_printed_and_how_it_ended() {
        let fake = here();
        let done = exec_with(
            fake.program(),
            &running("sh -c 'echo \"ran: $1 $2\"; echo oops >&2; exit 3' --"),
            &["ps".to_string(), "two words".to_string()],
            false,
        )
        .unwrap();
        assert_eq!(done.code, 3);
        assert_eq!(done.stdout, "ran: ps two words\n");
        assert_eq!(done.stderr, "oops\n");
    }

    #[test]
    fn a_connection_that_failed_is_an_error_with_what_to_do_not_a_command_that_failed() {
        let fake = Fake::new("ssh-no", "echo 'me@devbox: Permission denied (publickey).' >&2; exit 255");
        let error = exec_with(fake.program(), &machine(), &["ps".to_string()], false).unwrap_err();
        assert!(error.to_string().contains("ssh-copy-id"), "{error}");
        // A command of its own that ends with a code is one that ran.
        let fake = here();
        let done = exec_with(fake.program(), &running("sh -c 'exit 1' --"), &["x".to_string()], false).unwrap();
        assert_eq!(done.code, 1);
    }

    #[test]
    fn ssh_is_asked_for_a_connection_that_cannot_stop_to_ask() {
        let mut machine = machine();
        machine.ssh_args = vec!["-p".into(), "2222".into()];
        let args = ssh_args(&machine);
        assert_eq!(&args[..2], ["-p", "2222"]);
        assert!(args.windows(2).any(|pair| pair == ["-o", "BatchMode=yes"]));
        assert!(args.contains(&"-T".to_string()));
        // The host is a host even when it looks like an option.
        let at = args.iter().position(|arg| arg == "--").unwrap();
        assert_eq!(args[at + 1], "me@devbox.example.com");
        assert_eq!(args.len(), at + 3);
    }

    #[test]
    fn what_went_wrong_comes_with_what_to_do() {
        let text = explain("me@devbox: Permission denied (publickey).\n", "devbox");
        assert!(text.contains("Permission denied"));
        assert!(text.contains("ssh-copy-id"));
        let text = explain("sh: 1: exec: cursio: not found\n", "devbox");
        assert!(text.contains("not installed"));
        let text = explain("Host key verification failed.\n", "devbox");
        assert!(text.contains("once"));
        let text = explain("ssh: Could not resolve hostname nope: Name or service not known\n", "nope");
        assert!(text.contains("not known"));
        let text = explain("ssh: connect to host x port 22: Connection refused\n", "x");
        assert!(text.contains("cannot be reached"));
        assert_eq!(explain("something else\n", "x"), "something else");
        assert!(explain("", "x").contains("without saying why"));
        // Only the end of a long complaint is shown.
        let long: String = (0..30).map(|n| format!("line {n}\n")).collect();
        let text = explain(&long, "x");
        assert!(text.contains("line 29"));
        assert!(!text.contains("line 5\n"));
    }

    #[test]
    fn a_login_banner_is_skipped_and_the_connection_works() {
        let fake = Fake::new(
            "ssh-banner",
            "echo 'Welcome to a machine'; echo 'Last login: yesterday'; echo 'cursio-stdio-ready 1'; exec cat",
        );
        let mut socket = connect_with(fake.program(), &machine(), Duration::from_secs(10)).unwrap();
        socket.write_all(b"ping").unwrap();
        let mut back = [0_u8; 4];
        socket.read_exact(&mut back).unwrap();
        assert_eq!(&back, b"ping");
        // Bytes right behind the ready line are part of the conversation.
        drop(socket);
    }

    #[test]
    fn bytes_that_follow_the_ready_line_at_once_are_not_lost() {
        let fake = Fake::new(
            "ssh-eager",
            "printf 'noise\\ncursio-stdio-ready 1\\nHELLO'; sleep 1",
        );
        let mut socket = connect_with(fake.program(), &machine(), Duration::from_secs(10)).unwrap();
        let mut back = [0_u8; 5];
        socket.read_exact(&mut back).unwrap();
        assert_eq!(&back, b"HELLO");
    }

    #[test]
    fn a_refusal_is_reported_in_ssh_s_own_words() {
        let fake = Fake::new(
            "ssh-refuses",
            "echo 'me@devbox: Permission denied (publickey).' >&2; exit 255",
        );
        let error = connect_with(fake.program(), &machine(), Duration::from_secs(10)).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("Permission denied (publickey)"), "{text}");
        assert!(text.contains("ssh-copy-id"), "{text}");
    }

    #[test]
    fn a_machine_that_never_answers_is_given_up_on() {
        let fake = Fake::new("ssh-silent", "sleep 30");
        let started = std::time::Instant::now();
        let error = connect_with(fake.program(), &machine(), Duration::from_secs(1)).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(error.to_string().contains("did not answer"), "{error}");
    }

    #[test]
    fn a_program_that_is_not_there_is_said_so() {
        let error =
            connect_with("/nonexistent/ssh", &machine(), Duration::from_secs(1)).unwrap_err();
        assert!(error.to_string().contains("cannot run"), "{error}");
    }

    #[test]
    fn a_login_that_prints_forever_is_not_waited_for() {
        let fake = Fake::new("ssh-chatty", "yes 'blah blah blah blah blah blah'");
        let error = connect_with(fake.program(), &machine(), Duration::from_secs(10)).unwrap_err();
        assert!(!error.to_string().is_empty());
    }
}
