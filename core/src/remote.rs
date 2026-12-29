//! Reaching another computer.
//!
//! ssh is asked to run `cursio --stdio` there, which joins its input and output
//! to the session server of that computer. What ssh says and hears is made
//! into a socket here, so that a remote machine is reached the way the
//! session server of this one is: by a connection that can be made again when
//! it breaks. Nothing but ssh is needed between the two, and ssh does the
//! logging in, with whatever keys, agent and settings the user has for it.

use crate::config::MachineConfig;
use crate::stdio;
use std::io::{self, BufReader, Read};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
// Where the standard library has no Unix socket the same name is the loopback socket with a key (`os_socket`).
#[cfg(windows)]
use crate::os_socket::Stream as UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How a window gets a connection to a server (`session` says the name again: a window keeps its servers by it).
pub type Connector = Arc<dyn Fn() -> io::Result<UnixStream> + Send + Sync>;

/// How long a machine may take to say it is there, counting the login and
/// the start of the session server on the other side.
const CONNECT: Duration = Duration::from_secs(25);
/// How much of what ssh complained about is kept, to be shown.
const KEEP: usize = 4000;
/// How long to wait for the end of what ssh had to say, once it is gone.
const LAST_WORDS: Duration = Duration::from_millis(500);
/// How many lines of a login's own talk (a motd, `Last login`, an `echo` in a dotfile) are skipped before the line that says Cursio is there,
/// and how many bytes of it. A person's login prints a handful of lines, a long motd forty; a login that prints more than a screen is one
/// that does not stop (a loop, `yes`, a `tail -f` in `~/.zshenv`), and no waiting ends it, so the connection is ended at the bound and the
/// person is told why at once (`TALKING_LOGIN`), and not after the 25 seconds that a silent computer is given. The bytes bound is for the
/// lines that are long and few: with a bound of lines alone, 64 lines of a megabyte each would be held; with bytes alone, a login that
/// prints a million empty lines would be read for as long as it takes. It was 256 KiB and no lines until `fix129` (c7).
const GREETING_LINES: usize = 64;
const GREETING_BYTES: usize = 64 * 1024;
/// A stop flag that is never set: for what nobody gives up on.
static NEVER: AtomicBool = AtomicBool::new(false);

/// The program that speaks ssh: the `ssh` that the first folder of the PATH named from the root has (`agents::on_path`: a relative entry
/// is no place, and `Command::new("ssh")` would look there, in the folder of a project), or what `CURSIO_SSH` says (tests use a stand-in
/// for it).
pub fn program() -> String {
    program_found_by(crate::agents::on_path)
}

/// `program` for the thread that draws the window: the `ssh` of the folders that answered in a moment (`agents::on_path_within`), where a plain look in a folder or a home on a share that is
/// gone would hold the window for half a minute. Where no folder that answered has it the name stays bare, as it does where no folder has it, and starting it fails in the words that it always did.
pub fn program_within() -> String {
    program_found_by(crate::agents::on_path_within)
}

fn program_found_by(on_path: fn(&str) -> PathBuf) -> String {
    #[cfg(any(test, test_support))]
    if let Some(program) = PROGRAM_IN_TEST.with(|program| program.borrow().clone()) {
        return program;
    }
    std::env::var("CURSIO_SSH")
        .ok()
        .filter(|program| !program.trim().is_empty())
        .unwrap_or_else(|| on_path("ssh").to_string_lossy().into_owned())
}

#[cfg(any(test, test_support))]
thread_local! {
    /// The program a test stands in for ssh with, on the thread of the test: the environment is the whole process's, and tests run side
    /// by side, so `CURSIO_SSH` cannot be set by one of them.
    static PROGRAM_IN_TEST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The ssh for a thread that is started now, found by that thread as `program()` finds it (a look at the folders of the PATH may take long, and is not made on the thread that starts it). In a
/// test it is the stand-in of the thread that calls this (`program_in_test`), which another thread would not see.
pub fn program_for_thread() -> impl FnOnce() -> String + Send + 'static {
    #[cfg(any(test, test_support))]
    let stand_in = PROGRAM_IN_TEST.with(|program| program.borrow().clone());
    move || {
        #[cfg(any(test, test_support))]
        if let Some(program) = stand_in {
            return program;
        }
        program()
    }
}

/// Makes `program()` say `program` on this thread until the guard is dropped (a pass or a panic alike).
#[cfg(any(test, test_support))]
pub fn program_in_test(program: &str) -> ProgramInTest {
    PROGRAM_IN_TEST.with(|stands| *stands.borrow_mut() = Some(program.to_string()));
    ProgramInTest
}

#[cfg(any(test, test_support))]
pub struct ProgramInTest;

#[cfg(any(test, test_support))]
impl Drop for ProgramInTest {
    fn drop(&mut self) {
        PROGRAM_IN_TEST.with(|stands| *stands.borrow_mut() = None);
    }
}

/// Text made safe to be one word of a POSIX shell.
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What the other computer is told to run. It is a small `sh` script in
/// quotes, so that it means the same whatever login shell is there (fish and
/// csh included), and it adds to the PATH the places such tools are put in:
/// the PATH of a command run over ssh is bare.
pub fn remote_command(command: Option<&str>) -> String {
    match windows_command(command) {
        Some(command) => crate::remote_windows::start(command, &["--stdio".to_string()]),
        None => remote_script(command, " --stdio"),
    }
}

/// Cursio on the other computer, run with these words (each of them one word
/// there, whatever is in it).
pub fn remote_command_with(command: Option<&str>, args: &[String]) -> String {
    if let Some(command) = windows_command(command) {
        return crate::remote_windows::start(command, args);
    }
    let words: String = args.iter().map(|arg| format!(" {}", quote(arg))).collect();
    remote_script(command, &words)
}

/// The `command` of a Computer that is a Windows one: a program as Windows writes one (`cursio.exe`, `C:\...\cursio.cmd`). Such a computer has no `sh`
/// (the ssh of Windows gives what it is sent to `cmd`), so it is started in PowerShell (`remote_windows`), and not as the other computers are.
fn windows_command(command: Option<&str>) -> Option<&str> {
    command.map(str::trim).filter(|command| crate::remote_windows::is_windows_command(command))
}

/// What ssh is given to run `script` on the other computer: a script for a Windows computer (it begins with `remote_windows::MARK`) as the line of
/// `powershell` that carries it, any other as the argument of `sh -c`.
fn remote_line(script: &str) -> String {
    if script.starts_with(crate::remote_windows::MARK) {
        crate::remote_windows::encoded(script)
    } else {
        format!("sh -c {}", quote(script))
    }
}

fn remote_script(command: Option<&str>, words: &str) -> String {
    // A place that the config gives is run as it is. Without one, the build that an update made current (see
    // `remote_update`) is run when there is one, and otherwise `cursio` is looked for on the PATH, as it always was.
    let start = match command.map(str::trim).filter(|command| !command.is_empty()) {
        Some(command) => format!("exec {command}{words}"),
        None => format!("c=\"$HOME/{}\"; [ -x \"$c\" ] || c=cursio; exec \"$c\"{words}", crate::remote_update::CURRENT),
    };
    let script = format!(
        "PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:$HOME/bin:/opt/homebrew/bin:/usr/local/bin:$PATH\"; \
         export PATH; {start}"
    );
    format!("sh -c {}", quote(&script))
}

/// The arguments for ssh. The user's own come first: for an option given
/// twice, ssh keeps the first.
pub fn ssh_args(machine: &MachineConfig) -> Vec<String> {
    ssh_args_to_run(machine, remote_command(machine.command.as_deref()))
}

/// `ssh_args` for the connection of a window, which may ask the person what ssh asks (`ssh_ask`).
fn ssh_args_asking(machine: &MachineConfig) -> Vec<String> {
    ssh_args_with(machine, remote_command(machine.command.as_deref()), cfg!(windows), true)
}

/// The arguments for ssh to run Cursio there with `args`.
pub fn exec_args(machine: &MachineConfig, args: &[String]) -> Vec<String> {
    ssh_args_to_run(machine, remote_command_with(machine.command.as_deref(), args))
}

/// A relative path made safe for `cursio git` and `git`: a name that begins with `-` is written `./-…` so neither
/// `gitops::clean` nor `git` can read it as an option, even alongside `--`.
pub fn safe_git_path(path: &str) -> String {
    if path.starts_with('-') {
        format!("./{path}")
    } else {
        path.to_string()
    }
}

/// Whether `branch` is a safe git branch name (not empty, not beginning with `-`, and free of ref syntax that git
/// or `gh` rejects or reads as an option).
pub fn safe_git_branch(branch: &str) -> Option<&str> {
    let trimmed = branch.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.starts_with('/')
        || trimmed.ends_with('/')
        || trimmed.ends_with('.')
        || trimmed.ends_with(".lock")
        || trimmed.contains("..")
        || trimmed.contains("@{")
        || trimmed.contains("//")
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace() || matches!(ch, '~' | '^' | ':' | '?' | '*' | '[' | '\\'))
    {
        None
    } else {
        Some(trimmed)
    }
}

/// The arguments for `gitops::answer` on a project at `root`, with `--root` guarded against leading dashes.
pub fn gitops_local_args(root: &Path, words: &[String]) -> Vec<String> {
    let root = root.to_string_lossy();
    let mut args = Vec::with_capacity(words.len() + 3);
    if root.starts_with('-') || root == "--" {
        args.push(format!("--root={root}"));
    } else {
        args.push("--root".to_string());
        args.push(root.into_owned());
    }
    args.push("--json".to_string());
    args.extend(words.iter().cloned());
    args
}

/// The arguments given to `cursio` on another computer to run a `gitops` command in `root`.
pub fn gitops_args(root: &Path, words: &[String]) -> Vec<String> {
    let mut all = Vec::with_capacity(words.len() + 4);
    all.push("git".to_string());
    all.extend(gitops_local_args(root, words));
    all
}

/// The remote shell command that runs `cursio git --root <root> --json ...` on `machine`, with every argument
/// single-quoted for POSIX `sh`.
pub fn gitops_remote_command(machine: &MachineConfig, root: &Path, words: &[String]) -> String {
    remote_command_with(machine.command.as_deref(), &gitops_args(root, words))
}

/// The full `ssh` argument list (including batch options and `--` before the host) that runs a `gitops` command on `machine`.
pub fn gitops_ssh_args(machine: &MachineConfig, root: &Path, words: &[String]) -> Vec<String> {
    ssh_args_to_run(machine, gitops_remote_command(machine, root, words))
}

/// Runs `cursio git --root <root> --json ...` on `machine` over ssh without a terminal.
pub fn exec_gitops(machine: &MachineConfig, root: &Path, words: &[String]) -> io::Result<Executed> {
    exec_gitops_with(&program(), machine, root, words)
}

pub fn exec_gitops_with(program: &str, machine: &MachineConfig, root: &Path, words: &[String]) -> io::Result<Executed> {
    let _ = gitops_ssh_args(machine, root, words);
    exec_with(program, machine, &gitops_args(root, words), false)
}

fn ssh_args_to_run(machine: &MachineConfig, remote: String) -> Vec<String> {
    ssh_args_for(machine, remote, cfg!(windows))
}

/// What the ssh of Windows is told besides what every ssh is. `ssh -G` of `ssh.exe` (OpenSSH_for_Windows_9.5p2, looked at on a laptop) reads the
/// `ControlMaster auto` and the `ControlPath ~/.ssh/cm-%r@%h:%p` of a config that was copied from a Mac or a Linux, and means them: it says
/// `controlmaster auto`, and a path in which `%r` is the account's own name, `DOMAIN\name` on a PC of a domain, which is no name for a file.
/// Cursio runs one command, or holds one conversation of its protocol, to a connection (a forward says the same, `forward::args`), so it
/// shares none: with these two the same `ssh -G` says `controlmaster false` and no `controlpath`. They come after the `ssh_args` of the
/// Computer, as the others do, so that what a person says there wins (`ssh -G` with `ControlMaster=auto` and then `=no` says `auto`: it
/// keeps the first of an option given twice). The other systems keep what they always did.
fn windows_options(windows: bool) -> &'static [&'static str] {
    if windows { &["ControlMaster=no", "ControlPath=none"] } else { &[] }
}

/// `ssh_args_to_run` for the ssh of Windows (`windows`) or of another system.
fn ssh_args_for(machine: &MachineConfig, remote: String, windows: bool) -> Vec<String> {
    ssh_args_with(machine, remote, windows, false)
}

/// `ssh_args_for` for a connection that ssh may ask something of (`asking`): the window answers for the person (`ssh_ask`), so ssh is not told to
/// ask nothing. Like the others the option follows the Computer's own `ssh_args`, where a `BatchMode=yes` still wins.
fn ssh_args_with(machine: &MachineConfig, remote: String, windows: bool, asking: bool) -> Vec<String> {
    let mut args = machine.ssh_args.clone();
    for option in [
        // Nobody is there to type a password or to say yes to a new host:
        // that is for a terminal, once, or for the window, where it can ask.
        if asking { "BatchMode=no" } else { "BatchMode=yes" },
        "ConnectTimeout=10",
        // A network that drops without a word is noticed, and the window
        // starts looking for the machine again.
        "ServerAliveInterval=15",
        "ServerAliveCountMax=3",
        // What matters is in the error; the chatter is not.
        "LogLevel=ERROR",
        // A `LocalForward` or `RemoteForward` in the person's ssh config for this host would open its port again for every connection that
        // Cursio makes (one for each command, one for the session), and the second finds the port taken. The forwards that a person wants
        // are the window's own (`forward.rs`, which does not say this, or it would clear its own `-L`). It follows the person's own
        // options, as the others do, so a `-o ClearAllForwardings=no` there still wins.
        "ClearAllForwardings=yes",
        // A `RemoteCommand` in the person's ssh config for this host (a tmux that it attaches on every login, with `RequestTTY yes` beside it) makes ssh refuse
        // a command that is given on its line as well (`Cannot execute command-line and remote command.`), and each connection that Cursio makes for its work
        // carries one. `none` is ssh's own way to say that the config has none. It follows the person's own options, as the others do.
        "RemoteCommand=none",
    ] {
        args.push("-o".to_string());
        args.push(option.to_string());
    }
    for option in windows_options(windows) {
        args.push("-o".to_string());
        args.push((*option).to_string());
    }
    // No terminal: the connection carries bytes of a protocol.
    args.push("-T".to_string());
    args.push("--".to_string());
    args.push(machine.host.clone());
    args.push(remote);
    args
}

/// What is said when Cursio is not where it is looked for on the other
/// computer: the settings know it by these words, and offer to put it there.
pub const NOT_THERE: &str = "Cursio is not installed on that computer, or is not where it is looked for.";

/// The one line that a computer's row says when Cursio is not on it. It is short on purpose: the row has the width of the card and
/// this is the sentence that carries the way on, and a longer one (`NOT_THERE` and what to do) was cut in the middle of its last
/// words at the edge of the card (`P2-12`). The words of the config (`command`) are in `Needs::hint`, for the command line.
pub const NOT_ON_THE_COMPUTER: &str = tr_const!("Cursio is not on that computer. Install it, or tell Cursio where it is.");

/// What is said when ssh asked a question and it was put away or left: what happened and the one thing to do. A Computer's row says it as its line, and `Needs::hint` has it for
/// the banner over a pane, the popover of a heading and the command line. It says nothing of a key: a person who only pressed Cancel has nothing to add.
pub const NOT_ANSWERED: &str = tr_const!("The question from ssh was not answered. Try again to answer it.");

/// What is said when a computer prints text as a login begins and never gets to the line that says Cursio is there: Cursio cannot tell
/// that text from its own conversation, so it will not talk through it, and what mends it is in the person's own files there.
pub const TALKING_LOGIN: &str =
    "that computer prints text when a login begins (a line in ~/.zshenv or ~/.zprofile): Cursio cannot talk through it";

/// Whether what went wrong in reaching a machine is that Cursio is not there.
pub fn is_missing(problem: &str) -> bool {
    problem.contains(NOT_THERE)
}

/// A line that ssh prints about itself and that is no failure: it added the computer's key to the list of those it knows
/// (`Warning: Permanently added 'H' (ED25519) to the list of known hosts.`, which a first login says although the login goes on). What is
/// said of a failure leaves it out, so that nobody is told that this was what went wrong.
fn is_ssh_noise(line: &str) -> bool {
    line.trim_start().starts_with("Warning: Permanently added")
}

/// The lines that a far end said, without the ones that are ssh's own noise and without the empty ones.
fn spoken(said: &str) -> impl Iterator<Item = &str> {
    said.lines().map(str::trim).filter(|line| !line.is_empty() && !is_ssh_noise(line))
}

/// Whether a far command that ended with `code` and printed `said` on its error output was ended by the far SHELL, because the program it
/// was to run (the Cursio of the Computer: its `command`, the build that an update made current, or `cursio` on the PATH) is not there:
/// 127 is "not found" and 126 is "cannot execute", and either may say nothing at all (a shell that does not word it, or one whose words
/// went nowhere). The words are read too, and not the code alone: a program may end with 126 or 127 for a reason of its own (`permission
/// denied for X` is that and says nothing of where Cursio is), and the commands that can be asked of another Computer never end with
/// either on their own.
pub fn cursio_is_not_there(code: i32, said: &str) -> bool {
    if !matches!(code, 126 | 127) {
        return false;
    }
    let mut heard = spoken(said).peekable();
    if heard.peek().is_none() {
        return true;
    }
    heard.any(|line| {
        let lower = line.to_lowercase();
        lower.contains("no such file") || lower.contains("not found") || lower.contains("cannot execute")
    })
}

/// What a person is told when `cursio_is_not_there`: the sentence that Settings knows (`NOT_THERE`), what the far shell said of it
/// and with which exit (the first line of its words, cut where a whole cluster ends, or that it said nothing), and the way to mend it,
/// worded for the Computer: its `command` is the place that is looked at when it has one, and `cursio machine update NAME` puts Cursio
/// where it is looked for when it has none (and for a Computer that has a `command` it does not: see `remote_update`).
pub fn not_there_words(machine: &MachineConfig, code: i32, said: &str) -> String {
    // The name, the place and the command are the config's text, and what the far shell said is a stranger's: each is a line of words here, as `one_line` makes it.
    let (name, host) = (one_line(&machine.name), one_line(&machine.host));
    let heard = match spoken(said).map(one_line).find(|line| !line.trim().is_empty()) {
        Some(line) => format!(" and said: {}", crate::graphemes::head(line.trim(), 200)),
        None => " and said nothing".to_string(),
    };
    let mend = match machine.command.as_deref().map(str::trim).filter(|command| !command.is_empty()) {
        Some(command) => format!(
            "Its `command` is `{}`: correct it in Settings, Computers, or take it out and put Cursio there with \
             `cursio machine update {name}`.",
            one_line(command)
        ),
        None => format!("Put it there with `cursio machine update {name}`, or give its place as the `command` of the Computer in Settings, Computers."),
    };
    format!("{NOT_THERE}\n{host} ended with exit {code}{heard}\n{mend}")
}

/// Whether this can be given to ssh as the place to go to: `user@host`, or a
/// name from `~/.ssh/config`. Not a word that has spaces in it, and not one
/// that ssh would read as an option.
pub fn is_place(host: &str) -> bool {
    !host.is_empty() && !host.starts_with('-') && !host.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// What goes wrong in reaching a computer that no number of tries mends: a person has to do something first. A window
/// that tries on only repeats the refusal (and a computer that is refused again and again may shut its door for longer),
/// so it says what is wrong, once, and waits to be told to try again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// ssh does not know the key that the computer offers: it was never trusted, or it is not the one that was.
    HostKey { changed: bool },
    /// No key is taken, and no password or passphrase was accepted: where ssh can be asked (`ssh_ask`, OpenSSH 8.4 or later, on Windows too) it asked in the window and what was
    /// answered did not open the login; an older ssh is never asked, and a try of it that fails says so. A question that ssh put to the person and that was not answered is
    /// `Unanswered`, whatever ssh says after it.
    Login,
    /// Cursio is not on the computer, or not where it is looked for.
    Cursio,
    /// The session server that runs there was made by a Cursio that speaks another version of the wire.
    Build,
    /// ssh asked the person something in the window (a passphrase, a password, a yes) and the question was put away with Cancel, or nobody answered it in the time that answers are
    /// given. Nothing is known to be wrong with the key or the computer: asking again is the cure.
    Unanswered,
}

/// The lines that ssh says of itself while it goes on or of a file of its own, and that say nothing of a login or of Cursio, whatever
/// words they end with (`Could not chdir to home directory /Users/x: Permission denied` is a login that was let in with a home folder
/// it cannot enter, and a key file that is not there is named in `no such identity: ...: No such file or directory`: neither is a refused
/// login or a Cursio that is missing, as the words alone would say).
fn is_ssh_own_line(line: &str) -> bool {
    let lower = line.trim_start().to_lowercase();
    lower.starts_with("could not chdir to home directory")
        || lower.starts_with("no such identity")
        || lower.starts_with("load key ")
        || lower.starts_with("control socket connect(")
        || lower.starts_with("warning: identity file")
}

/// What a complaint says is wrong, when it is one of the things that a person has to see to. The words of ssh, of the far
/// end and of this program's own explanation of them (`explain`) all give the same answer. A question of ssh that was put away or left
/// is told by this program's own words (`UNANSWERED`, `CANCELLED`), which come before the refusal that ssh says after it: the words of
/// ssh alone cannot tell a Cancel from a key that is wrong.
pub fn needs_of(said: &str) -> Option<Needs> {
    let failures: Vec<&str> = said.lines().filter(|line| !is_ssh_own_line(line)).collect();
    let lower = failures.join("\n").to_lowercase();
    if lower.contains("speaks version") {
        Some(Needs::Build)
    } else if lower.contains("host identification has changed")
        || lower.contains("offending") && lower.contains("known_hosts")
        || lower.contains("host key") && lower.contains("has changed")
    {
        Some(Needs::HostKey { changed: true })
    } else if lower.contains("host key verification failed") {
        Some(Needs::HostKey { changed: false })
    } else if lower.contains(UNANSWERED) || lower.contains(CANCELLED) {
        Some(Needs::Unanswered)
    } else if lower.contains("permission denied") || lower.contains("too many authentication") {
        Some(Needs::Login)
    } else if lower.contains("command not found")
        || lower.contains("not found") && lower.contains("cursio")
        || lower.contains("no such file") && lower.contains("cursio")
        // A Windows computer that is asked in `sh` (it has no `command`, which is what says that it is one): there is no `sh` there.
        || crate::remote_windows::lacks_sh(&lower)
    {
        Some(Needs::Cursio)
    } else {
        None
    }
}

/// What a person is to do about a login that is refused, at a PC of `windows` or at another. The ssh of Windows differs in three things that
/// were looked at on a laptop (OpenSSH_for_Windows_9.5p2, read only): there is no `ssh-copy-id` there (`Get-Command` finds `ssh-keygen`, `ssh-add`
/// and `scp`, and no more); its agent is the service `ssh-agent`, which is `Disabled` until an administrator turns it on, so `ssh-add` has
/// nothing to talk to (ssh then asks for the passphrase of a key itself, in the window of Cursio where its version can: `ssh_ask`); and, with no `user@` in front of the
/// name and no `User` line, it signs in as the account itself, which `ssh -G` says is `DOMAIN\name` on a PC of a domain (a name that no Mac
/// has). What is said for the other systems is what it always was, and the Windows words come after it.
fn login_hint(host: &str, windows: bool) -> String {
    let said = format!(
        "No key is taken, and no password or passphrase was accepted. Set up a key for {host} (ssh-copy-id), \
         have the agent hold it (ssh-add), or name the key in the `Host` entry of ~/.ssh/config (`IdentityFile`), \
         and try `ssh {host}` in a terminal once."
    );
    if !windows {
        return said;
    }
    let account = if host.contains('@') {
        ""
    } else {
        " With no `user@` in front of the name and no `User` line in the `Host` entry, ssh signs in as your Windows account (`DOMAIN\\name`), \
         which is not a name on most other computers."
    };
    format!(
        "{said} On Windows ssh has no `ssh-copy-id`: `ssh-keygen -t ed25519` makes the key, and the line of its `.pub` file goes into \
         `~/.ssh/authorized_keys` on {host}. The ssh agent of Windows is a service that is off until an administrator turns it on \
         (`Set-Service ssh-agent -StartupType Manual`, then `Start-Service ssh-agent`); while it is off, ssh asks for the passphrase of a key \
         in the window of Cursio each time it connects (OpenSSH 8.4 or later; an older one asks in a terminal only).{account}"
    )
}

impl Needs {
    /// What a person is to do, in words.
    pub fn hint(self, host: &str) -> String {
        let bare = host.rsplit('@').next().unwrap_or(host);
        match self {
            Needs::Login => login_hint(host, cfg!(windows)),
            Needs::HostKey { changed: false } => {
                format!("ssh does not trust {host} yet. Connect to it from a terminal once, and say yes.")
            }
            Needs::HostKey { changed: true } => format!(
                "The key that {host} offers is not the one ssh has on record for it. If that is not what you expect \
                 (a computer that was set up again, a new address), find out first; then `ssh-keygen -R {bare}`, \
                 and connect from a terminal once to trust the new key."
            ),
            Needs::Cursio => format!("{NOT_THERE} Install it, or give its place as `command` in the config."),
            Needs::Build => format!(
                "The session server on {host} was made by another Cursio than this one. Put this one there \
                 (Settings, Computers, Update Cursio), and end the old server with `ssh {host} cursio --kill-server`: \
                 the programs it runs end with it."
            ),
            Needs::Unanswered => tr!(NOT_ANSWERED).to_string(),
        }
    }

    /// Whether what is wrong is mended by logging in once by hand, in a terminal, where ssh may ask: a login that is refused (a password, or the passphrase of a key that no
    /// agent holds, neither of which `BatchMode` ever asks for) and a host key that was never trusted (ssh asks for a yes). A key that changed is not one: a yes typed
    /// there would trust a key that someone may have put in the old one's place, so that one is looked into first (`hint`). A question that was not answered is not one either:
    /// the window asks it again itself.
    pub fn asks_by_hand(self) -> bool {
        matches!(self, Needs::Login | Needs::HostKey { changed: false })
    }

    /// Two or three words for a chip.
    pub fn short(self) -> &'static str {
        match self {
            Needs::Login => "needs a login",
            Needs::HostKey { changed: false } => "unknown host key",
            Needs::HostKey { changed: true } => "host key changed",
            Needs::Cursio => "no Cursio there",
            Needs::Build => "other build there",
            Needs::Unanswered => "needs an answer",
        }
    }

    /// The same words as `short`, as a chip says them: with a capital and in the window's language (`short` stays what a log, a pin and the
    /// comparison of two states hold). The words of a heading have room for about as many letters as `Other build there` (`sidebar::WORDS_MOST`).
    pub fn title(self) -> &'static str {
        match self {
            Needs::Login => tr!("Needs a login"),
            Needs::HostKey { changed: false } => tr!("Unknown host key"),
            Needs::HostKey { changed: true } => tr!("Host key changed"),
            Needs::Cursio => tr!("No Cursio there"),
            Needs::Build => tr!("Other build there"),
            Needs::Unanswered => tr!("Needs an answer"),
        }
    }

    /// Every need, so that what is kept as its `short` (a link, a chip) is read back as the need (`of_short`).
    pub const ALL: [Needs; 6] =
        [Needs::Login, Needs::HostKey { changed: false }, Needs::HostKey { changed: true }, Needs::Cursio, Needs::Build, Needs::Unanswered];

    /// The need whose `short` these words are: what a log, a state and the card of a Computer that is far away hold of it.
    pub fn of_short(short: &str) -> Option<Needs> {
        Needs::ALL.into_iter().find(|needs| needs.short() == short)
    }
}

/// The line that logs in to a Computer once by hand, to be typed into a terminal: `ssh`, the options that the Computer's own entry gives it, and its place. It has none of
/// what `ssh_args_for` adds for a connection that nobody is at (`BatchMode`, `-T`, a command to run), so ssh is left to ask what it needs, and what it learns from the
/// answers (the host's key that is trusted from now on, the key that an agent now holds) is what the next try of Cursio finds. A place that ssh would read as an option, or
/// that has a space in it, has no line (`is_place`).
pub fn setup_line(machine: &MachineConfig) -> Option<String> {
    if !is_place(&machine.host) {
        return None;
    }
    let words = machine.ssh_args.iter().map(String::as_str).chain([machine.host.as_str()]).map(shell_word);
    Some(std::iter::once("ssh".to_string()).chain(words).collect::<Vec<_>>().join(" "))
}

/// A word of a line for a person's shell: as it is when it is made of letters, digits and the marks that no shell reads, and in single quotes when it is not (a word that
/// begins with `=` is quoted too: zsh reads it as the place of a program).
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty() && !word.starts_with('=') && word.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c));
    if plain { word.to_string() } else { quote(word) }
}

/// What a computer that is reached says of its version: the same as the computer that the window is on, which is `this Mac` on a Mac and in a test of the window, and `this PC` on Windows.
pub fn same_version_line() -> String {
    format!("Same version as {}", crate::os_words::system_words("this Mac"))
}

/// The chip label, the one-sentence status line, and any expandable advice for a computer row in Settings.
///
/// While a computer is not reached, a refused login or a host key problem says one plain sentence and puts the longer
/// advice behind `Show how`.
pub fn row_state(needs: Option<Needs>, reached: bool, asked: bool, host: &str) -> (&'static str, Option<String>, Option<String>) {
    if reached {
        return ("Ready", Some(same_version_line()), None);
    }
    if !asked {
        return ("Not asked yet", None, None);
    }
    let bare = host.rsplit('@').next().unwrap_or(host);
    match needs {
        Some(Needs::Login) => (
            "Needs a login",
            Some(tr_f!("Add your key to {host}", host = host)),
            Some(Needs::Login.hint(host)),
        ),
        // The line says what is the matter; what stands behind `Show how` adds to it and does not say it again (`Needs::hint` is the whole of it, for the places that have no line).
        Some(Needs::HostKey { changed: true }) => (
            "Host key changed",
            Some(tr_f!("The key of {bare} is not the one on record. Someone may be between you and it.", bare = bare)),
            Some(format!(
                "If the computer was set up again or has a new address: `ssh-keygen -R {bare}`, then connect from a terminal once to trust the new key. If not, find out why first."
            )),
        ),
        Some(Needs::HostKey { changed: false }) => (
            "Unknown host key",
            Some(tr_f!("Connect to {host} in a terminal once to trust its key.", host = host)),
            Some("ssh asks once whether to trust it: say yes.".to_string()),
        ),
        Some(Needs::Cursio) => ("Cursio is not there yet", Some(tr!(NOT_ON_THE_COMPUTER).to_string()), None),
        Some(Needs::Build) => (
            "Other build there",
            Some(tr_f!("The session server on {host} was made by another Cursio than this one.", host = host)),
            Some(Needs::Build.hint(host)),
        ),
        // The line says all of it (what happened, and to try again): there is no longer advice behind it.
        Some(Needs::Unanswered) => ("Needs an answer", Some(tr!(NOT_ANSWERED).to_string()), None),
        None => (
            "Cannot be reached",
            Some(tr_f!("{host} cannot be reached. Is it on, and is the network up?", host = host)),
            None,
        ),
    }
}

/// What went wrong, as it should be put to the user: what ssh said (the last of it, without the program's own `ssh: ` in front of a line
/// and without its note that it added the computer's key to its list, which is no failure), and, for the things that go wrong most, what
/// to do about it, in a paragraph of its own. The window shows the first paragraph as the detail and the command line shows both.
///
/// Each of the words that `advice` gives was tried against what OpenSSH 9 really prints (`computers_tests::ssh_words`), because the
/// stand-ins that the first tests used said what their author thought ssh says: `ssh: connect to host H port 22: Connection refused`
/// was the one line that ever met the old words, and a refused connection to a Mac got "Is it on, and is the network up?" and no mention
/// of the one switch that is usually off.
pub fn explain(said: &str, host: &str) -> String {
    let said = without_octal_escapes(said);
    let said = said.as_str();
    let heard: Vec<&str> = spoken(said).collect();
    let tail = heard.len().saturating_sub(8);
    let mut text = heard[tail..].iter().map(|line| line.strip_prefix("ssh: ").unwrap_or(line)).collect::<Vec<_>>().join("\n");
    let silent = text.is_empty();
    if silent {
        text = format!("{host} closed the connection without saying why");
    }
    // An ssh that ended with no word at all has no cause to name, but it still has a way back: what ends a connection at the other end is the same whether ssh says so or not.
    let told = match advice(said, host, cfg!(windows)).or_else(|| silent.then(|| closed_advice(host))) {
        Some(advice) => format!("{text}\n\n{advice}"),
        None => text,
    };
    without_marks(&told)
}

/// A text that a far end had a say in, as a window shows it and a terminal is given it: an escape sequence in it (one that sets the title of a terminal or clears its screen) is left out
/// whole (`escapes`), so is a mark that turns the text round (`wire::without_turning`), any other control character (a bell, a return that writes over the line) is a space, and the line ends stay.
pub fn without_marks(text: &str) -> String {
    crate::wire::without_turning(&crate::escapes::without_escapes(text)).chars().map(|ch| if ch.is_control() && ch != '\n' { ' ' } else { ch }).collect()
}

/// The name of a Computer, its place or its command (the config's text, which can be anything: the page of Settings takes a name with an escape in it as it takes any other), or the words of a
/// far end, as a line of words says them. What a terminal reads as a command and a mark that turns the line round are taken out and a return or a bell is a space (`without_marks`), and a line end is a
/// space too, so that the words stay the one line that they stand in (`cursio: NAME: ...`). Every line of this program that says a Computer by its name says it with this one.
pub fn one_line(text: &str) -> String {
    without_marks(text).replace('\n', " ")
}

/// What ssh and a far end printed on the error output, as text: as it is where it is UTF-8, and where it is not, in the code page of this computer's console, which is what a
/// program of Windows prints in (866 on a Russian one, where UTF-8 reads it as replacement characters). Where there is no such page the bytes that are no text are `\u{fffd}`.
fn far_text(bytes: &[u8]) -> String {
    crate::acp::program_text(bytes)
}

/// ssh's own lines write a letter outside ASCII (in the name of a computer, in a path: `Identity file C:\\Users\\\320\237\321\200...`) as a backslash and three octal digits for each
/// byte of its UTF-8, and a backslash of its own twice. The bytes that make letters are put back as the letters. A doubled backslash stays as it is (so `\\320` is a backslash and a
/// number, as ssh said it), and so do the digits that are not the bytes of a letter: ssh wrote them, and that is all that is known of them.
fn without_octal_escapes(said: &str) -> String {
    if !said.contains('\\') {
        return said.to_string();
    }
    let bytes = said.as_bytes();
    let mut text = String::with_capacity(said.len());
    let mut at = 0;
    while at < bytes.len() {
        let Some(next) = said[at..].find('\\') else {
            text.push_str(&said[at..]);
            break;
        };
        text.push_str(&said[at..at + next]);
        at += next;
        if bytes.get(at + 1) == Some(&b'\\') {
            text.push_str("\\\\");
            at += 2;
            continue;
        }
        let mut run = Vec::new();
        while let Some(byte) = octal_byte_at(bytes, at + run.len() * 4) {
            run.push(byte);
        }
        let whole = match std::str::from_utf8(&run) {
            Ok(_) => run.len(),
            Err(error) => error.valid_up_to(),
        };
        match std::str::from_utf8(&run[..whole]) {
            Ok(letters) if whole > 0 => {
                text.push_str(letters);
                at += whole * 4;
            }
            _ => {
                text.push('\\');
                at += 1;
            }
        }
    }
    text
}

/// The byte that `\ooo` at `at` is, when it is one of 128 or more (`\200` to `\377`): what a letter outside ASCII is made of.
fn octal_byte_at(bytes: &[u8], at: usize) -> Option<u8> {
    let [b'\\', high @ (b'2' | b'3'), middle @ b'0'..=b'7', low @ b'0'..=b'7'] = bytes.get(at..at + 4)? else {
        return None;
    };
    Some((high - b'0') * 64 + (middle - b'0') * 8 + (low - b'0'))
}

/// What a person is to do about what ssh said, for the things that go wrong most. A paragraph says the Computer first and never begins
/// with ssh's own `ssh:`; it says what is wrong in plain words and then what to do, and it never tells anyone to turn a check of ssh off
/// (a changed host key is for the person to find out about). `None` for what is not known: ssh's own words are all there is to give. `windows` says that the ssh that was run is the
/// one of Windows, where a file has an access list and no mode: what is told of a file of ssh's that others can reach is then said in the words of that (`own_file_advice`).
fn advice(said: &str, host: &str, windows: bool) -> Option<String> {
    if let Some(needs) = needs_of(said) {
        let hint = needs.hint(host);
        let lower = said.to_lowercase();
        return Some(match needs {
            Needs::Login if lower.contains("too many authentication") => format!(
                "{host} stopped the login because ssh offered it too many keys. Name the one key that works in the `Host` entry of \
                 ~/.ssh/config (`IdentityFile`, with `IdentitiesOnly yes`), or take the other keys out of the agent (`ssh-add -D`, \
                 then `ssh-add` that one)."
            ),
            Needs::HostKey { changed: true } => match old_key_line(said) {
                Some(place) => format!("{hint} The old key is on {place}."),
                None => hint,
            },
            _ => hint,
        });
    }
    own_file_advice(said, host, windows).or_else(|| way_advice(said, host)).or_else(|| home_advice(said, host))
}

/// What ssh says of a file of its own is told by the line itself, never by a word anywhere in the text (a key may be called `timed out`
/// and a host may be called `refused`), so it is tried before the words of the way to the computer.
///
/// ssh's shared connections (`ControlMaster`, whose `ControlPath` is a socket in `/tmp` or the like) stay Unix-only: the OpenSSH of Windows
/// makes none, and Cursio makes none of its own, so the line about a `ControlPath` is only ever said of a Unix computer.
///
/// A file that ssh does not trust for who can reach it is mended by `chmod 600` where the file has a mode, and on Windows (`windows`), where `chmod` is no command and a file has an owner and
/// an access list, by the list: only its owner may be on it (SYSTEM and the Administrators may be too), which `icacls` makes so.
fn own_file_advice(said: &str, host: &str, windows: bool) -> Option<String> {
    let lines: Vec<String> = said.lines().map(|line| line.trim().to_lowercase()).collect();
    let starts = |begins: &[&str]| lines.iter().any(|line| begins.iter().any(|begin| line.starts_with(begin)));
    let has = |words: &[&str]| lines.iter().any(|line| words.iter().any(|word| line.contains(word)));
    const ICACLS: &str = "`icacls FILE /inheritance:r` takes the access that the file inherits away, and `icacls FILE /grant:r YOU:F` gives it to you \
                          (FILE is the file named above, YOU is your Windows account name)";
    Some(if has(&["bad owner or permissions"]) {
        let mend = if windows {
            format!("Windows ssh wants the file to be yours, and open to you alone (SYSTEM and the Administrators may have it too): {ICACLS}.")
        } else {
            "`chmod 600` the file, and keep it yours alone.".to_string()
        };
        format!(
            "{host} cannot be reached, because ssh does not trust a file of its settings that it names above: its owner or its \
             permissions are wrong. {mend}"
        )
    } else if has(&["bad configuration option", "unsupported option"]) {
        format!(
            "{host} cannot be reached, because ssh cannot read its own settings: the line named above has an option that ssh does not \
             know. Mend that line in ~/.ssh/config (or in the `ssh_args` of the Computer)."
        )
    } else if starts(&["no such identity", "warning: identity file"]) {
        format!(
            "{host} needs a key that ssh cannot find: the file named above is not there. Take its `IdentityFile` line out of the `Host` \
             entry in ~/.ssh/config, or put the key back (`-i` in the `ssh_args` of the Computer does the same)."
        )
    } else if starts(&["load key "]) {
        let reach = if windows {
            format!("is open to someone else besides you (Windows ssh wants it to be yours alone: {ICACLS})")
        } else {
            "can be read only by someone else (`chmod 600` it)".to_string()
        };
        format!(
            "The key that ssh was to use for {host} cannot be read: the file named above is damaged, is not a private key, is of a \
             format that this ssh is too old for, or {reach}. Use the other file of the pair, \
             the one without `.pub`, or make the key again with `ssh-keygen`."
        )
    } else if lines.iter().any(|line| line.starts_with("control socket connect(")) {
        format!(
            "{host} cannot be reached through the shared connection that `ControlPath` names above: it is not there. Take the \
             `ControlPath` lines out of the `Host` entry in ~/.ssh/config, or make the folder where the `ControlPath` file is meant to be."
        )
    } else {
        return None;
    })
}

/// The ssh diagnostics for a connection that broke while in use. As in way_advice, match the lower-case line.
pub fn connection_broke(lower: &str) -> bool {
    lower.contains("broken pipe") || lower.contains("not responding")
}

/// What is wrong with the way to the computer, by the words that ssh says of it. They are tried in the order of what ssh does: a forward
/// that is told to open only fails after a login, a name must be known before a connection is made, and a refused connection says more
/// than a late one.
fn way_advice(said: &str, host: &str) -> Option<String> {
    let bare = host.rsplit('@').next().unwrap_or(host);
    let lower = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    Some(if has(&["open failed"]) {
        format!(
            "{host} was reached, but a forward that ssh was told to open (a `ProxyJump`, `ProxyCommand` or `LocalForward` of the `Host` \
             entry) found nothing to connect to at its other end. Is the computer behind it on, and is its port right?"
        )
    } else if has(&["could not resolve", "name or service not known", "nodename nor servname", "temporary failure in name resolution"]) {
        format!("The name {bare} is not known. Check it (the `Host` name in ~/.ssh/config, or a mistake in typing it), and the network.")
    } else if has(&["connection refused"]) {
        format!(
            "{host} cannot be reached: it refused the connection, so nothing there is listening for ssh. Is it on? On a Mac, turn on \
             Remote Login (System Settings, General, Sharing); on another system, start its ssh server. And is the port right (`-p` in \
             the `ssh_args` of the Computer)?"
        )
    } else if has(&["banner exchange"]) {
        format!(
            "{host} took the connection but did not say hello in time, so ssh gave up. It is busy, or something between holds the \
             connection: try again in a minute."
        )
    } else if has(&["timed out"]) {
        no_answer_advice(host)
    } else if has(&["no route to host"]) {
        format!(
            "{host} cannot be reached: {} has no route to it. Is the network (or the VPN) up, and is the address right?",
            crate::os_words::system_words("this Mac")
        )
    } else if has(&["network is unreachable"]) {
        format!("{host} cannot be reached: the network that leads to it is not there. Connect to it (Wi-Fi, a cable, the VPN) and try again.")
    } else if has(&["host is down"]) {
        format!("{host} cannot be reached: it is down, or switched off. Is it on?")
    } else if has(&["connection closed by", "connection reset by", "closed by remote host", "kex_exchange_identification"]) {
        closed_advice(host)
    } else if connection_broke(&lower) {
        format!(
            "The connection to {host} broke while it was in use (the network changed, or the computer slept). A window connects again \
             by itself; a command is run again by hand."
        )
    } else if has(&["no matching", "unable to negotiate"]) {
        format!(
            "{host} and this ssh have no algorithm in common (what the other end offers is above). Bring ssh up to date on the older \
             side; naming the older algorithm for this one computer in its `Host` entry in ~/.ssh/config is the last way."
        )
    } else {
        return None;
    })
}

/// What to do about a computer that ends the connection: the same words whether ssh said so (`Connection closed by`) or ended with no word at all (`explain`).
fn closed_advice(host: &str) -> String {
    format!(
        "{host} closed the connection. Something there ends it (a limit on how many logins may be open, a firewall, or its \
         ssh server starting again): try again in a minute. `ssh -v {host}` in a terminal says more."
    )
}

/// What to do about a computer that did not answer: the same words whether ssh said that the connection timed out or said nothing until the time that a computer is given was up.
fn no_answer_advice(host: &str) -> String {
    format!(
        "{host} cannot be reached: it did not answer. Is it on, and is the network (or the VPN) up? A firewall that drops what it \
         does not allow looks the same."
    )
}

/// What ssh says of a login that went on, with a home folder that cannot be entered. It is told last: it is a warning, and a failure that
/// comes with it is the one to tell.
fn home_advice(said: &str, host: &str) -> Option<String> {
    said.to_lowercase().contains("could not chdir to home directory").then(|| {
        format!(
            "{host} let the login in, but its home folder cannot be entered (the folder named above): the login starts in `/` and \
             cannot find what is kept in the home. Mend the folder's owner or permissions there."
        )
    })
}

/// Where the old key of a computer is kept, when ssh says it (`Offending ECDSA key in /Users/me/.ssh/known_hosts:12`): the line of the file
/// that is the one to take out, so that nobody has to look for it.
fn old_key_line(said: &str) -> Option<String> {
    said.lines().map(str::trim).find_map(|line| {
        let (_, place) = line.strip_prefix("Offending ")?.split_once(" key in ")?;
        let (file, number) = place.rsplit_once(':')?;
        let number = number.trim();
        (!number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit())).then(|| format!("line {number} of {}", file.trim()))
    })
}

/// One connection to the session server of a machine, for a command line
/// that works its panes.
pub fn connect_machine(machine: &MachineConfig) -> io::Result<UnixStream> {
    connect_with(&program(), machine, CONNECT)
}

/// Whether a machine answers: an ssh connection to it, and Cursio there saying
/// it is ready. If not, why, as `explain` puts it.
pub fn reach(machine: &MachineConfig) -> Result<(), String> {
    connect_machine(machine).map(drop).map_err(|error| told(&error))
}

/// What a person is told of a failure to reach a computer (`connect_with`): the sentence that was made of it (`explain`), whole, to its last full stop, which `why` takes off
/// and which Settings reads (`is_missing` looks for `NOT_THERE`); and what the system said, in words, where it was the system that failed (a thread that did not start).
pub fn told(error: &io::Error) -> String {
    match error.get_ref() {
        Some(words) => words.to_string(),
        None => crate::io_words::why(error),
    }
}

/// What the card of a Computer that could not be reached shows, from what `told` made of the failure: the paragraph of advice first and then what ssh said. The card shows the top of
/// its text in a box that does not grow, and ssh's own lines can fill it (a changed host key is eight of them, from the middle of its warning), so that the advice, which is what the
/// person is to do, stood below the cut and was never in sight. A failure that has no advice is shown as it is.
pub fn card_words(told: &str) -> String {
    match told.split_once("\n\n") {
        Some((ssh, advice)) => format!("{advice}\n\n{ssh}"),
        None => told.to_string(),
    }
}

/// How the Cursio on another computer is, against this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Build {
    /// The same build: there is nothing to bring up to date.
    Same,
    /// Another one: the one that it says it is.
    Other(String),
    /// An older Cursio, which does not know to say which build it is.
    Older,
}

impl Build {
    /// What `cursio --build` there ended with and said, against `ours`. A
    /// login that prints things before the program does leaves the answer on
    /// the last line.
    pub fn of_answer(code: i32, said: &str, ours: &str) -> Build {
        let id = said.lines().map(str::trim).rfind(|line| !line.is_empty());
        match (code, id) {
            (0, Some(id)) if id == ours => Build::Same,
            (0, Some(id)) => Build::Other(crate::graphemes::head(id, 40).to_string()),
            _ => Build::Older,
        }
    }

    /// Whether this one needs to be put there: it is not the build that is there.
    pub fn is_behind(&self) -> bool {
        !matches!(self, Build::Same)
    }
}

/// Asks the Cursio on a computer which build it is. Nothing when the computer
/// cannot be asked (that is told by what else is asked of it).
pub fn build_there(machine: &MachineConfig) -> Option<Build> {
    let done = exec(machine, &["--build".to_string()], false).ok()?;
    Some(Build::of_answer(done.code, &done.stdout, crate::build_stamp::build()))
}

/// Where Cursio is put on another computer, as the shell there says it:
/// the first place the command that starts Cursio there looks in.
const THERE_DIR: &str = "$HOME/.local/bin";

/// What `uname -sm` says on a computer of this kind.
pub fn own_platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "Darwin",
        "linux" => "Linux",
        // As a Windows computer says it of itself to an update (`remote_windows::look_script`), so that a Windows window and a Windows Computer are one kind.
        "windows" => "Windows",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        // macOS says arm64 where Linux says aarch64.
        "aarch64" if cfg!(target_os = "macos") => "arm64",
        other => other,
    };
    format!("{os} {arch}")
}

/// A command for ssh (or what stands in for it): started the way the other
/// connections are.
fn ssh_command(program: &str, args: Vec<String>) -> Command {
    let mut command = crate::os_exec::command(program);
    command.args(args);
    crate::ssh_agent::apply(&mut command);
    // This may be a thread of the system's pool, which blocks signals; ssh
    // must be one that can be asked to end.
    // SAFETY: the closure only makes async-signal-safe calls, as it must
    // between fork and exec.
    #[cfg(unix)]
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            Ok(())
        });
    }
    command
}

/// The most that a small script run on the other computer may say: `uname -sm` is a line, and what a login says before it is a few.
const MOST_SMALL: usize = 64 << 10;
/// What a login may say in front of the answer that is asked of a history (see `history_with`): the answer is at most what was
/// asked for, the biggest there is (`history::THERE_TAIL`, 4 MiB), and a few lines.
const MOST_AROUND: usize = 64 << 10;
/// The most that Cursio run on the other computer (`exec`) may print on its standard output (the biggest is what `hooks look`
/// says: a few lines) and on its error output (a complaint, which `cursio` here prints whole since `fix129`): a far end that
/// prints for ever is ended at these, and is not held in memory. The end says so in words, naming the one that was passed
/// (`too_long_said`): nothing is cut without a word.
pub const MOST_EXEC_OUT: usize = 4 << 20;
pub const MOST_EXEC_ERR: usize = 1 << 20;

/// Runs a small `sh` script on the other computer, and returns what it said.
fn run_there(program: &str, machine: &MachineConfig, script: &str) -> Result<String, String> {
    run_there_bytes(program, machine, script, MOST_SMALL).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The same, for what is not text, and for at most `most` bytes of it: a far end that says more is ended, and that is the error.
fn run_there_bytes(program: &str, machine: &MachineConfig, script: &str, most: usize) -> Result<Vec<u8>, String> {
    let child = ssh_command(program, ssh_args_to_run(machine, format!("sh -c {}", quote(script))))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run {program}: {}", crate::io_words::why_not_run(program, &error)))?;
    let printed =
        print_of(child, most, MOST_EXEC_ERR, &NEVER, Some(asked())).map_err(|error| format!("cannot wait for {program}: {}", crate::io_words::why(&error)))?;
    if printed.too_long {
        return Err(too_long_said(&machine.host, &printed, most, MOST_EXEC_ERR));
    }
    if let Some(patience) = printed.late {
        return Err(late_words(&machine.host, patience));
    }
    let said = far_text(&printed.stderr);
    match printed.status.code() {
        Some(0) => Ok(printed.stdout),
        // ssh itself ends with 255 when it could not do what it was asked.
        Some(255) | None => Err(explain(&said, &machine.host)),
        Some(_) => Err(said.trim().to_string()),
    }
}

/// What is said of a far end that printed more than it may.
fn too_long_words(host: &str, most: usize) -> String {
    format!("{host} said more than {most} bytes, which no answer is: it was ended")
}

/// The same for a far end that went on past what its error output may be (`MOST_EXEC_ERR`): the limit that is named is the one that was
/// passed, and it is the error output that is named, so that what a person reads is not a number that the far end never reached.
fn too_long_err_words(host: &str, most: usize) -> String {
    format!("{host} said more than {most} bytes on its error output, which no complaint is: it was ended")
}

/// What is said of a far end that was ended for printing too much: its error output or its output, whichever went past its limit first.
fn too_long_said(host: &str, printed: &Printed, most_out: usize, most_err: usize) -> String {
    if printed.too_long_err { too_long_err_words(host, most_err) } else { too_long_words(host, most_out) }
}

/// How long a question put to the other computer may take: as long as `far` gives one.
const ASKED: Duration = Duration::from_secs(45);
/// How long Cursio run there without a terminal (`exec`) may take: it may make a worktree, which runs the project's setup (ten
/// minutes at most there) after a checkout that git is given two more for.
const RUN: Duration = Duration::from_secs(15 * 60);
/// How long putting Cursio there may take: a program of some tens of megabytes over a slow line.
const INSTALL: Duration = Duration::from_secs(10 * 60);

/// How long a question may take now.
fn asked() -> Duration {
    #[cfg(test)]
    if let Some(within) = tests::ASKED_WITHIN.with(std::cell::Cell::get) {
        return within;
    }
    ASKED
}

/// What a program that was run over ssh printed, and how it ended.
struct Printed {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    status: std::process::ExitStatus,
    /// Whether it was ended for printing more than it may (what it printed is not kept then).
    too_long: bool,
    /// Whether the one that went past its limit first was the error output (and not the output): the words say which limit it was.
    too_long_err: bool,
    /// The time it was given, when it was ended for not ending in it.
    late: Option<Duration>,
}

/// What is said of a far end that did not end in the time it was given.
fn late_words(host: &str, patience: Duration) -> String {
    format!("the other computer did not answer in {} ({host}): it was ended", crate::elapsed::span(patience.as_secs().max(1)))
}

/// Waits for the program, and for what it prints on the outputs that are piped: at most `most_out` bytes on the one and
/// `most_err` on the other (`stop` set ends it). At more than that it is ended and what it printed is let go of, so that a far end that prints for
/// ever costs a bounded buffer, and is not waited for (it would never end, and a pipe that is read is one it can go on filling).
/// And at `patience`, when there is one: `ConnectTimeout` and the keep-alive end a connection that is lost, not a program there that
/// stays connected and never ends (a disk that stopped answering, a login file that waits for a terminal). ssh is ended, which
/// closes the connection that the program there is in; it is not the leader of a group of its own, so the group is not signalled.
fn print_of(
    mut child: std::process::Child,
    most_out: usize,
    most_err: usize,
    stop: &AtomicBool,
    patience: Option<Duration>,
) -> io::Result<Printed> {
    // What a reader that met the byte past its limit sends is whether it was reading the error output.
    let (over_tx, over) = mpsc::channel::<bool>();
    let reading = |pipe: Option<Box<dyn Read + Send>>, most: usize, on_err: bool| {
        let over_tx = over_tx.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(most as u64 + 1).read_to_end(&mut bytes);
            }
            if bytes.len() > most {
                let _ = over_tx.send(on_err);
                bytes = Vec::new();
            }
            bytes
        })
    };
    let out = reading(child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>), most_out, false);
    let err = reading(child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>), most_err, true);
    drop(over_tx);
    let mut too_long = false;
    let mut too_long_err = false;
    let mut late = None;
    let deadline = patience.map(|patience| (std::time::Instant::now() + patience, patience));
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        // Whoever feeds or reads it has given up (a copy that was cancelled): it is ended, and what it said is what was said.
        if stop.load(Ordering::SeqCst) {
            let _ = child.kill();
        }
        if let Some((deadline, patience)) = deadline
            && late.is_none()
            && std::time::Instant::now() >= deadline
        {
            late = Some(patience);
            let _ = child.kill();
        }
        match over.recv_timeout(Duration::from_millis(25)) {
            Ok(on_err) => {
                if !too_long {
                    too_long_err = on_err;
                }
                too_long = true;
                let _ = child.kill();
            }
            // Nothing more can come of the readers: it is only waited for.
            Err(mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(10)),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    };
    let (stdout, stderr) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    // A reader that met the byte past the limit said so before it ended, and what it read is gone: that is too much, also when the
    // program's end was seen before the loop above heard it (a far end that ends at once, with the rest of what it printed in the pipe).
    if let Ok(on_err) = over.try_recv() {
        if !too_long {
            too_long_err = on_err;
        }
        too_long = true;
    }
    Ok(Printed { stdout, stderr, status, too_long, too_long_err, late })
}

/// The line that begins the answer, after whatever a login says.
const ANSWER: &str = "--cursio-answer--";

/// What the shell on the other computer has kept of the commands run in it: the
/// name of the shell, and the last `limit` bytes of its history file (nothing
/// when it keeps none, or none that can be read).
pub fn history_of(machine: &MachineConfig, limit: u64) -> Result<(String, Vec<u8>), String> {
    history_with(&program(), machine, limit)
}

fn history_with(program: &str, machine: &MachineConfig, limit: u64) -> Result<(String, Vec<u8>), String> {
    // Plain `sh`, so that it means the same whatever the login shell is. The
    // login shell is what `$SHELL` says, and decides which file it is.
    let script = format!(
        "shell=${{SHELL:-}}; shell=${{shell##*/}}; \
         case \"$shell\" in \
           zsh) file=\"${{ZDOTDIR:-$HOME}}/.zsh_history\" ;; \
           bash) file=\"$HOME/.bash_history\" ;; \
           fish) file=\"${{XDG_DATA_HOME:-$HOME/.local/share}}/fish/fish_history\" ;; \
           *) file= ;; \
         esac; \
         printf '%s\\n' '{ANSWER}' \"$shell\"; \
         if [ -n \"$file\" ] && [ -r \"$file\" ]; then tail -c {limit} \"$file\"; fi; true"
    );
    let most = usize::try_from(limit).unwrap_or(usize::MAX).saturating_add(MOST_AROUND);
    let bytes = run_there_bytes(program, machine, &script, most)?;
    let marker = format!("{ANSWER}\n");
    let at = bytes
        .windows(marker.len())
        .position(|window| window == marker.as_bytes())
        .ok_or_else(|| format!("{} did not answer as it should.", machine.host))?;
    let rest = &bytes[at + marker.len()..];
    let end = rest
        .iter()
        .position(|&byte| byte == b'\n')
        .ok_or_else(|| format!("{} did not answer as it should.", machine.host))?;
    let shell = String::from_utf8_lossy(&rest[..end]).trim().to_string();
    Ok((shell, rest[end + 1..].to_vec()))
}

/// What the programs made for a kind of computer are called, from what
/// `uname -sm` says on it. Only Linux has any: they are built to need nothing
/// of the system, and so run on whichever Linux is there.
pub fn kind_of(platform: &str) -> Option<&'static str> {
    let mut words = platform.split_whitespace();
    match (words.next(), words.next(), words.next()) {
        (Some("Linux"), Some("x86_64" | "amd64"), None) => Some("linux-x86_64"),
        (Some("Linux"), Some("aarch64" | "arm64"), None) => Some("linux-aarch64"),
        _ => None,
    }
}

/// Where the programs made for other kinds of computer are looked for: where
/// `CURSIO_HELPERS` says, then in the app (`Cursio.app/Contents/Resources/remote`,
/// which is where `bundle.sh` puts them), then next to this program.
pub fn helper_dirs(exe: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os("CURSIO_HELPERS").filter(|dir| !dir.is_empty()) {
        dirs.push(PathBuf::from(dir));
    }
    if let Some(here) = exe.parent() {
        dirs.push(here.join("..").join("Resources").join("remote"));
        dirs.push(here.join("remote"));
    }
    dirs
}

/// Whether `platform`, as `uname -sm` and `own_platform` say it, is Windows.
fn is_windows(platform: &str) -> bool {
    platform.split_whitespace().next().is_some_and(|os| os.eq_ignore_ascii_case("windows"))
}

/// What a window on Windows says when it is asked to put Cursio on a Linux computer and no build for that kind stands where the builds are looked for. It says what was
/// found and not what a copy carries: the builds for Linux are made with the bundle of a Mac and come in the app there, and a copy for Windows may have them beside the
/// program, where they are sent and this is not said. Without them a Windows window cannot set a Linux computer up, and the way is another kind of window or a Cursio built
/// on the computer itself. The steps of a Mac's bundle would be no help to the person it is said to, so they are not in it. `theirs` and `ours` are what `uname -sm` and
/// `own_platform` say; the door that sends something adds that nothing was sent (`remote_update::program_for`).
pub fn linux_from_windows(host: &str, theirs: &str, ours: &str) -> String {
    format!(
        "{host} is a {theirs} computer, and this is a {ours} one: this program would not run there, and no build for Linux was found beside this program. \
         A window on Windows cannot set a Linux computer up: do it from Cursio on a Mac or on a Linux computer, or build Cursio on {host} \
         (cargo build --release --no-default-features) and put it on its PATH."
    )
}

/// The program to put on a computer that says `theirs` to `uname -sm`: this
/// one, when that is the kind of computer this runs on, and otherwise the one
/// made for that kind (`cursio-linux-x86_64`, `cursio-linux-aarch64`), found
/// in one of `dirs`.
fn program_for(host: &str, theirs: &str, ours: &str, exe: &Path, dirs: &[PathBuf]) -> Result<PathBuf, String> {
    if theirs == ours {
        return Ok(exe.to_path_buf());
    }
    let Some(kind) = kind_of(theirs) else {
        return Err(format!(
            "{host} is a {theirs}, and this is a {ours}: this program would not run there. \
             Build Cursio on it (cargo build --release --no-default-features), and put it \
             on its PATH."
        ));
    };
    let name = format!("cursio-{kind}");
    dirs.iter().map(|dir| dir.join(&name)).find(|path| path.is_file()).ok_or_else(|| {
        // The steps of a Mac's bundle are no help to a person on Windows, who has no way to take them.
        if is_windows(ours) {
            return linux_from_windows(host, theirs, ours);
        }
        format!(
            "{host} is a {theirs}, and this is a {ours}: this program would not run there, \
             and the one for it is not in this copy of Cursio. ./bundle.sh puts it in, when \
             `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl` has been \
             run. Or build Cursio on {host} (cargo build --release --no-default-features), \
             and put it on its PATH."
        )
    })
}

/// Puts Cursio on the other computer, where `cursio` is looked for there
/// (`~/.local/bin`): the program that is running here, if that computer is of
/// the same kind as this one, and the one made for it (a Linux one is carried
/// in the app) if not. The program goes to a new file first, and is run
/// there; it replaces what was there only when it says it is this version.
/// Says where it is, or why not.
pub fn install(machine: &MachineConfig) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|error| format!("cannot tell which program this is: {}", crate::io_words::why(&error)))?;
    // Tests put it somewhere that is theirs.
    let dir = std::env::var("CURSIO_REMOTE_DIR").ok().filter(|dir| !dir.trim().is_empty());
    let helpers = helper_dirs(&exe);
    install_with(&program(), machine, &exe, &helpers, dir.as_deref(), env!("CURSIO_VERSION"))
}

/// What the far end's script ends with when what was copied is not the
/// program that was meant.
const NOT_THE_PROGRAM: i32 = 42;

/// What `install_with` asks of the far end first: what kind of computer it is, and in a second line whether it has `gzip`, which takes the program out
/// when it is sent compressed (`on_the_wire`). The question ends well when there is no `gzip`, and a stand-in that answers `uname -sm` alone says none.
const WHAT_IT_IS: &str = "uname -sm; if command -v gzip >/dev/null 2>&1; then echo gzip; fi";

/// What `WHAT_IT_IS` was answered: the kind of computer, as `uname -sm` words it, and whether the program may be sent compressed there (the far end has `gzip`
/// and this program can make the stream: `host::can_squeeze`).
fn kind_and_gzip(said: &str) -> (String, bool) {
    match said.trim_end().rsplit_once('\n') {
        Some((kind, "gzip")) => (kind.trim().to_string(), crate::host::can_squeeze()),
        _ => (said.trim().to_string(), false),
    }
}

/// What a program goes to the far end as: itself, or (`squeeze`) a gzip stream of it, which the far end takes out as it comes (`gzip -dc`). The
/// compression is done here, and not asked of ssh, because ssh compresses at the sixth level only and leaves it off on a connection that is shared
/// (`ControlMaster`), where a program would go as it is whatever was asked.
pub fn on_the_wire<'a>(file: impl Read + 'a, squeeze: bool) -> Box<dyn Read + 'a> {
    let file: Box<dyn Read + 'a> = Box::new(file);
    if squeeze { crate::host::squeezed(file) } else { file }
}

fn install_with(
    program: &str,
    machine: &MachineConfig,
    exe: &Path,
    helpers: &[PathBuf],
    dir: Option<&str>,
    version: &str,
) -> Result<String, String> {
    let (theirs, squeeze) = kind_and_gzip(&run_there(program, machine, WHAT_IT_IS)?);
    let sent = program_for(&machine.host, &theirs, &own_platform(), exe, helpers)?;
    let target = dir.map_or_else(|| format!("\"{THERE_DIR}\""), quote);
    let expected = format!("cursio {version}");
    // What comes in is written to a new file, as it is or (when it was sent compressed) taken out of its gzip. A stream that ends short or
    // that is not whole is `gzip`'s to say, and what was written of it is not left there.
    let receive = if squeeze {
        "gzip -dc > \"$dir/.cursio-new\" || { rm -f \"$dir/.cursio-new\"; exit 1; }"
    } else {
        "cat > \"$dir/.cursio-new\""
    };
    // The new file is run before it takes the place of the old one: a program
    // that does not run there (a half of it, one for another kind of computer)
    // must not be what is left of a Cursio that did.
    let copy = format!(
        "set -e; dir={target}; mkdir -p \"$dir\"; {receive}; \
         chmod 755 \"$dir/.cursio-new\"; \
         said=$(\"$dir/.cursio-new\" --version 2>&1 || true); \
         if [ \"$said\" != {want} ]; then rm -f \"$dir/.cursio-new\"; \
         printf '%s\\n' \"$said\" >&2; exit {NOT_THE_PROGRAM}; fi; \
         mv -f \"$dir/.cursio-new\" \"$dir/cursio\"",
        want = quote(&expected)
    );
    let mut child = ssh_command(program, ssh_args_to_run(machine, format!("sh -c {}", quote(&copy))))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run {program}: {}", crate::io_words::why_not_run(program, &error)))?;
    let mut file = std::fs::File::open(&sent).map_err(|error| format!("cannot read {}: {}", sent.display(), crate::io_words::why_at(&sent, &error)))?;
    let stdin = child.stdin.take();
    // The far end is waited for on a thread of its own while the file is copied: one that does not read it (a disk that stopped
    // answering) would hold the copy for ever, and the time it is given ends ssh, which ends the copy.
    let (copied, printed) = std::thread::scope(|scope| {
        let waiting = scope.spawn(|| print_of(child, 0, MOST_EXEC_ERR, &NEVER, Some(INSTALL)));
        // Its input is closed as the copy ends, which is how the far end is told the file is over.
        let copied = stdin.map(|mut stdin| io::copy(&mut on_the_wire(&mut file, squeeze), &mut stdin));
        (copied, waiting.join())
    });
    let printed = printed
        .unwrap_or_else(|_| Err(io::Error::other("the wait for it failed")))
        .map_err(|error| format!("cannot wait for {program}: {}", crate::io_words::why(&error)))?;
    if let Some(patience) = printed.late {
        return Err(late_words(&machine.host, patience));
    }
    let said = far_text(&printed.stderr);
    if !printed.status.success() {
        return Err(match printed.status.code() {
            Some(255) | None => explain(&said, &machine.host),
            Some(NOT_THE_PROGRAM) => format!(
                "it was copied to {}, but what runs there says {:?}, not {expected:?}: \
                 nothing was replaced",
                machine.host,
                crate::graphemes::head(said.trim(), 300)
            ),
            Some(_) => format!("{} could not take it: {}", machine.host, said.trim()),
        });
    }
    if let Some(Err(error)) = copied {
        return Err(format!("the copy to {} broke: {}", machine.host, crate::io_words::why(&error)));
    }
    Ok(format!("{}/cursio", dir.unwrap_or("~/.local/bin")))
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

/// `on_machine` with what it asks of the world given: the ssh to run, the way the config is read (and only when a Computer is named: a
/// command that names none has no use for it here) and where the words go, so that a test runs it with a stand-in for each.
///
/// The far Cursio's standard output is this program's own (`exec` hands it down), and what it said on its standard error is written
/// to `err` after it has ended, as it came: a command that fails there fails here in the same words, and its exit code is kept. Only an end
/// that was ssh's own (255, when ssh could not do its part) has no far words to give, and is told in `explain`'s.
pub fn on_machine_with(
    program: &str,
    load: &dyn Fn() -> (crate::config::Config, Option<String>),
    command: &str,
    rest: &[String],
    err: &mut dyn std::io::Write,
) -> Option<i32> {
    // A write that fails (a closed pipe) is not a reason to stop saying the rest, nor to panic as `eprintln!` would.
    let mut say = |text: &str| {
        let _ = writeln!(err, "{text}");
    };
    let (machine, words) = match crate::control::take_machine(rest) {
        Ok(taken) => taken,
        Err(message) => {
            say(&format!("cursio: {message}"));
            return Some(2);
        }
    };
    let name = machine?;
    let (config, problem) = load();
    if let Some(problem) = problem {
        say(&format!("cursio: {problem}"));
    }
    let machine = match crate::control::find_machine(&config, &name) {
        Ok(machine) => machine,
        Err(message) => {
            say(&format!("cursio: {message}"));
            return Some(2);
        }
    };
    if command == "project"
        && let Some(words) = crate::project::far_wants_a_pane(&words)
    {
        say(&format!("cursio: {words}"));
        return Some(2);
    }
    let mut args = vec![command.to_string()];
    args.extend(words);
    Some(match exec_with(program, &machine, &args, true) {
        // The far shell could not run Cursio: what it said, and where to look, in the Computer's words. The exit is the shell's own.
        Ok(done) if cursio_is_not_there(done.code, &done.stderr) => {
            let _ = writeln!(err, "cursio: {}: {}", one_line(&machine.name), not_there_words(&machine, done.code, &done.stderr));
            done.code
        }
        Ok(done) => {
            let _ = err.write_all(done.stderr.as_bytes());
            done.code
        }
        Err(error) => {
            let _ = writeln!(err, "cursio: {}: {}", one_line(&machine.name), crate::io_words::why(&error));
            1
        }
    })
}

/// `exec` with the ssh to run, which is `program()` for everyone but a test (`main::on_machine_with` passes the one its caller gives).
pub fn exec_with(program: &str, machine: &MachineConfig, args: &[String], inherit: bool) -> io::Result<Executed> {
    exec_until(program, machine, args, inherit, &NEVER)
}

/// `exec_with` that ends the connection when `stop` is set: whoever waits for the answer gave up on it (the window told the person that it did not get there), and a command
/// that is still on its way over a connection that nobody listens to must not arrive later, at whatever the agent asks by then.
pub fn exec_until(program: &str, machine: &MachineConfig, args: &[String], inherit: bool, stop: &AtomicBool) -> io::Result<Executed> {
    let mut command = Command::new(program);
    command
        .args(exec_args(machine, args))
        .stdin(if inherit { Stdio::inherit() } else { Stdio::null() })
        .stdout(if inherit { Stdio::inherit() } else { Stdio::piped() })
        .stderr(Stdio::piped());
    crate::ssh_agent::apply(&mut command);
    // With `inherit` ssh shares the console of the person who ran this (`cursio ssh`), which a window flag would cut it off from; a helper that is piped has none.
    if !inherit {
        crate::os_exec::quiet(&mut command);
    }
    // SAFETY: the closure only makes async-signal-safe calls, as it must
    // between fork and exec.
    #[cfg(unix)]
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            Ok(())
        });
    }
    let child = command
        .spawn()
        .map_err(|error| io::Error::new(error.kind(), format!("cannot run {program}: {}", crate::io_words::why_not_run(program, &error))))?;
    // At a terminal (`inherit`) a person is there to end it; without one nobody is.
    let printed = print_of(child, MOST_EXEC_OUT, MOST_EXEC_ERR, stop, (!inherit).then_some(RUN))?;
    if printed.too_long {
        return Err(io::Error::other(too_long_said(&machine.host, &printed, MOST_EXEC_OUT, MOST_EXEC_ERR)));
    }
    if let Some(patience) = printed.late {
        return Err(io::Error::other(late_words(&machine.host, patience)));
    }
    let stdout = String::from_utf8_lossy(&printed.stdout).into_owned();
    let stderr = far_text(&printed.stderr);
    // ssh itself ends with 255 when it could not do what it was asked, also when it says nothing of why: that is `explain`'s "closed the
    // connection without saying why", and not an exit with no words.
    let code = printed.status.code().unwrap_or(255);
    if code == 255 {
        return Err(io::Error::other(explain(&stderr, &machine.host)));
    }
    Ok(Executed { code, stdout, stderr })
}

/// What is asked of another computer by what puts a file there, brings one here, and keeps Cursio up to date on it: one
/// small thing, so that a test answers in the computer's place and says what it was asked. Each call is a connection of
/// its own, and runs a small `sh` script there (see `quote` for what goes in one), or a PowerShell one on a Windows
/// computer (a script that begins with `remote_windows::MARK`, which `remote_line` sends as `powershell`).
pub trait Ssh {
    /// Runs the script, and says what it printed and how it ended. An `Err` is a connection that could not be made or
    /// kept, in the words of `explain`; a script that ends with a code of its own is an `Ok`.
    fn run(&self, script: &str) -> Result<Executed, String>;
    /// The same, with all of `body` as the script's input: how a file is put there. A `body` that fails ends it.
    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String>;
    /// The same, with what the script prints written to `sink` as it comes and not kept: how a file is brought here. A
    /// `sink` that fails ends it.
    fn get(&self, script: &str, sink: &mut dyn io::Write) -> Result<Executed, String>;
}

/// ssh, with the options that every connection to that computer has, and the program that stands for it in a test.
pub struct Over {
    program: String,
    machine: MachineConfig,
}

/// Asks of this computer by ssh.
pub fn over(machine: &MachineConfig) -> Over {
    Over { program: program(), machine: machine.clone() }
}

#[cfg(any(test, test_support))]
impl Over {
    /// A stand-in for ssh, in a test.
    pub fn standing_in(program: &str, machine: &MachineConfig) -> Over {
        Over { program: program.to_string(), machine: machine.clone() }
    }
}

/// Whether the start of a program that failed with `error` is worth trying again for a moment (the program's file is held open by what wrote it, or the system has no room for one more
/// process or file just now). The number in an error is what the system says, and each system has its own: `raw_os_error` is an `errno` on a Unix and a code of Windows on Windows, and the
/// numbers of the one are other things in the other (11 is `EAGAIN` there and a program of the wrong format here), so the two are told apart where it is read.
pub fn spawn_may_clear(error: &io::Error) -> bool {
    if error.kind() == io::ErrorKind::WouldBlock {
        return true;
    }
    #[cfg(unix)]
    {
        matches!(error.raw_os_error(), Some(libc::ETXTBSY | libc::EMFILE | libc::ENFILE | libc::EAGAIN))
    }
    #[cfg(windows)]
    {
        // ERROR_TOO_MANY_OPEN_FILES, ERROR_NOT_ENOUGH_MEMORY, ERROR_SHARING_VIOLATION (the file of the program is still held by what wrote it, or by a scan of it) and
        // ERROR_NO_SYSTEM_RESOURCES.
        matches!(error.raw_os_error(), Some(4 | 8 | 32 | 1450))
    }
}

impl Over {
    fn start(&self, script: &str, pipe_in: bool) -> Result<Child, String> {
        let mut command = ssh_command(&self.program, ssh_args_to_run(&self.machine, remote_line(script)));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            command
                .stdin(if pipe_in { Stdio::piped() } else { Stdio::null() })
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            match command.spawn() {
                Ok(child) => return Ok(child),
                Err(error) if spawn_may_clear(&error) && std::time::Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => return Err(format!("cannot run {}: {}", self.program, crate::io_words::why_not_run(&self.program, &error))),
            }
        }
    }

    /// What a program that ran there printed and ended with, as the trait says it. ssh ends with 255 when it could not
    /// do what it was asked, whatever the script is.
    fn ended(&self, printed: io::Result<Printed>, most: usize) -> Result<Executed, String> {
        let printed = printed.map_err(|error| format!("cannot wait for {}: {}", self.program, crate::io_words::why(&error)))?;
        if printed.too_long {
            return Err(too_long_said(&self.machine.host, &printed, most, MOST_EXEC_ERR));
        }
        if let Some(patience) = printed.late {
            return Err(late_words(&self.machine.host, patience));
        }
        let stdout = String::from_utf8_lossy(&printed.stdout).into_owned();
        let stderr = far_text(&printed.stderr);
        match printed.status.code() {
            Some(255) | None => Err(explain(&stderr, &self.machine.host)),
            Some(code) => Ok(Executed { code, stdout, stderr }),
        }
    }
}

impl Ssh for Over {
    fn run(&self, script: &str) -> Result<Executed, String> {
        let child = self.start(script, false)?;
        let printed = print_of(child, MOST_SMALL, MOST_EXEC_ERR, &NEVER, Some(asked()));
        self.ended(printed, MOST_SMALL)
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        let mut child = self.start(script, true)?;
        let stdin = child.stdin.take();
        let stop = AtomicBool::new(false);
        let (copied, printed) = std::thread::scope(|scope| {
            // No time to end in: a file that is being moved takes as long as it takes (a cancel ends it).
            let waiting = scope.spawn(|| print_of(child, MOST_SMALL, MOST_EXEC_ERR, &stop, None));
            let copied = match stdin {
                Some(mut stdin) => io::copy(body, &mut stdin).map(drop),
                None => Ok(()),
            };
            // Its input is closed here, which is how the far end is told the file is over (or that it broke off: what came
            // short is not kept there). It is given a moment to end by itself, and ended if it does not.
            if copied.is_err() {
                let began = std::time::Instant::now();
                while !waiting.is_finished() && began.elapsed() < Duration::from_secs(10) {
                    std::thread::sleep(Duration::from_millis(10));
                }
                stop.store(true, Ordering::SeqCst);
            }
            (copied, waiting.join())
        });
        let printed = printed.unwrap_or_else(|_| Err(io::Error::other("the wait for it failed")));
        let done = self.ended(printed, MOST_SMALL);
        match copied {
            Ok(()) => done,
            // The far end went away before it had read it all: what ssh said of why, or what the script said as it
            // ended, is a better answer than a pipe that broke because of it.
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => done,
            Err(error) => Err(format!("the copy to {} broke: {}", self.machine.host, crate::io_words::why(&error))),
        }
    }

    fn get(&self, script: &str, sink: &mut dyn io::Write) -> Result<Executed, String> {
        let mut child = self.start(script, false)?;
        let stdout = child.stdout.take();
        let stop = AtomicBool::new(false);
        let (copied, printed) = std::thread::scope(|scope| {
            let waiting = scope.spawn(|| print_of(child, 0, MOST_EXEC_ERR, &stop, None));
            let copied = match stdout {
                Some(mut stdout) => io::copy(&mut stdout, sink).map(drop),
                None => Ok(()),
            };
            if copied.is_err() {
                stop.store(true, Ordering::SeqCst);
            }
            (copied, waiting.join())
        });
        let printed = printed.unwrap_or_else(|_| Err(io::Error::other("the wait for it failed")));
        let done = self.ended(printed, MOST_EXEC_OUT);
        match copied {
            Ok(()) => done,
            Err(error) => Err(format!("the copy from {} broke: {}", self.machine.host, crate::io_words::why(&error))),
        }
    }
}

/// A connection to what a machine tells of its disk (see `far`): ssh, running
/// `cursio --far` there.
pub fn dial_far(machine: &MachineConfig) -> io::Result<crate::far::Line> {
    dial_far_with(&program(), machine)
}

fn dial_far_with(program: &str, machine: &MachineConfig) -> io::Result<crate::far::Line> {
    let child = ssh_command(program, exec_args(machine, &["--far".to_string()]))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| io::Error::new(error.kind(), format!("cannot run {program}: {}", crate::io_words::why_not_run(program, &error))))?;
    crate::far::dial_ssh(child)
}

/// How to reach a machine, as many times as it takes: every call makes a new
/// ssh connection.
pub fn connector(machine: &MachineConfig) -> Connector {
    let machine = machine.clone();
    Arc::new(move || connect_with(&program(), &machine, CONNECT))
}

/// `connector` for a window that answers what ssh asks (`ssh_ask`): every try is an attempt of its own to the hub, and ssh puts its questions to the
/// window where it can (OpenSSH 8.4 and later, on Windows as on a Mac); where it cannot, the try is made as `connector` makes it, and one that fails says
/// why nothing was asked.
pub fn connector_asking(machine: &MachineConfig, hub: &crate::ssh_ask::Hub) -> Connector {
    let (machine, hub) = (machine.clone(), hub.clone());
    Arc::new(move || crate::ssh_ask::connect(&program(), &machine, CONNECT, &hub))
}

/// The same through a program of a test's own (a stand-in for ssh) and the time that the far end has to say it is ready. A test
/// that runs side by side with others cannot set `CURSIO_SSH` (it is the whole process's), and `Session::remote` asks the
/// system's `tailscale` after a failure, so the session tests of a login that is hostile come here.
#[cfg(all(any(test, test_support), feature = "gui"))]
#[cfg(unix)]
pub fn connector_through(program: &str, machine: &MachineConfig, timeout: Duration) -> Connector {
    let (program, machine) = (program.to_string(), machine.clone());
    Arc::new(move || connect_with(&program, &machine, timeout))
}

/// Starts ssh, waits for the far end to say it is ready, and returns the
/// socket that is joined to it.
pub fn connect_with(program: &str, machine: &MachineConfig, timeout: Duration) -> io::Result<UnixStream> {
    connect_inner(program, machine, timeout, None)
}

/// What a connection that ssh may ask something of takes from the one that answers for the person (`ssh_ask::Through`).
pub trait Asked {
    /// Gives ssh the program that it runs in place of a terminal, and what that program needs to find the window.
    fn ready(&self, command: &mut Command);
    /// Whether ssh waits for a person's answer now: the time that the far end is given does not run meanwhile.
    fn is_asking(&self) -> bool;
    /// The most that all the answers of the attempt may take.
    fn patience(&self) -> Duration;
    /// Whether the person said no to a question of the attempt (Cancel on its card, or letting go of the Computer): what ssh ends with then, a login that no key opens, is
    /// not a key that is wrong. An attempt that has no person to ask has none to say no.
    fn is_refused(&self) -> bool {
        false
    }
}

/// What a person is told when ssh asked and nothing answered it in all the time that is given to answers: `needs_of` reads it as a question that was not answered
/// (`Needs::Unanswered`), not as a login that is refused.
pub const UNANSWERED: &str = "nobody answered what ssh asked";

/// What a person is told when ssh asked and the person said no to the question, and ssh then ended with a login that no key opens: the cause is the Cancel, so `needs_of`
/// reads it as `Needs::Unanswered` too and not as the refusal that ssh says after it.
pub const CANCELLED: &str = "you cancelled what ssh asked";

/// What an attempt that ended for want of an answer says: `why` (`UNANSWERED` or `CANCELLED`) and the Computer, then in a paragraph of its own what to do, as `explain` words
/// everything that goes wrong, so that the popover of a heading and the command line have a sentence to show and not only the line that says what ended.
pub fn unanswered_words(why: &str, host: &str) -> String {
    explain(&format!("{why} ({host}): it was ended"), host)
}

/// The variables of ssh's questions: the first three are ssh's own, the other two are given to the ssh of a connection and to nothing else (`ssh_ask`). The socket is the
/// name that the window listens at (on Windows the file that holds the port and the key); what ssh asks and what is answered are never in the environment.
pub mod askpass_vars {
    /// The program that ssh runs in place of a terminal.
    pub const PROGRAM: &str = "SSH_ASKPASS";
    /// `force` makes ssh run it whether it has a terminal and a display or not (OpenSSH 8.4).
    pub const REQUIRE: &str = "SSH_ASKPASS_REQUIRE";
    /// What ssh says it wants with a question: `confirm`, `none`, or nothing for a secret.
    pub const PROMPT: &str = "SSH_ASKPASS_PROMPT";
    /// The socket of the window that asks: what makes the program an askpass.
    pub const SOCKET: &str = "CURSIO_ASKPASS";
    /// The attempt that ssh is making, so that a question of an attempt that has ended is not taken for one of the next.
    pub const TICKET: &str = "CURSIO_ASKPASS_TICKET";
}

/// Why the wait for the far end's ready line ended without it.
enum Missed {
    /// The connection ended.
    Ended,
    /// The time ran out.
    TimedOut,
    /// Ssh went on asking, and no one answered in the time that answers are given (`Asked::patience`).
    Unanswered,
}

/// `recv_timeout` for the far end's ready line. When a person is asked, the time does not run while ssh waits for the answer (a passphrase is typed in
/// a minute, and the connection that is waited for is given ten seconds); the answers have their own bound, so that a question that stays unanswered
/// does not hold the attempt for ever.
fn wait_for_ready<T>(ready: &mpsc::Receiver<T>, timeout: Duration, ask: Option<&dyn Asked>) -> Result<T, Missed> {
    let Some(ask) = ask else {
        return ready.recv_timeout(timeout).map_err(|failure| if matches!(failure, RecvTimeoutError::Timeout) { Missed::TimedOut } else { Missed::Ended });
    };
    let (mut left, mut asked_for) = (timeout, Duration::ZERO);
    loop {
        let started = std::time::Instant::now();
        match ready.recv_timeout(left.min(Duration::from_millis(100))) {
            Ok(found) => return Ok(found),
            Err(RecvTimeoutError::Disconnected) => return Err(Missed::Ended),
            Err(RecvTimeoutError::Timeout) => {
                let spent = started.elapsed();
                if ask.is_asking() {
                    asked_for += spent;
                    if asked_for >= ask.patience() {
                        return Err(Missed::Unanswered);
                    }
                } else {
                    left = left.saturating_sub(spent);
                    if left.is_zero() {
                        return Err(Missed::TimedOut);
                    }
                }
            }
        }
    }
}

/// `connect_with`, and for a window (`ask`): ssh is given the program that answers for the person, and told that it may ask.
pub fn connect_inner(program: &str, machine: &MachineConfig, timeout: Duration, ask: Option<&dyn Asked>) -> io::Result<UnixStream> {
    let mut command = crate::os_exec::command(program);
    command
        .args(if ask.is_some() { ssh_args_asking(machine) } else { ssh_args(machine) })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::ssh_agent::apply(&mut command);
    if let Some(ask) = ask {
        ask.ready(&mut command);
    }
    // This may be a thread of the system's pool, which blocks signals; ssh
    // must be one that can be asked to end.
    // SAFETY: the closure only makes async-signal-safe calls, as it must
    // between fork and exec.
    #[cfg(unix)]
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|error| io::Error::new(error.kind(), format!("cannot run {program}: {}", crate::io_words::why_not_run(program, &error))))?;
    let (Some(stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        return Err(io::Error::other("ssh gave no way to talk to it"));
    };

    // What ssh complains about is kept for the error. The sender is dropped
    // when the listening ends, which is how it is told.
    let said = Arc::new(Mutex::new(Vec::<u8>::new()));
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
                        said.extend_from_slice(&chunk[..read]);
                    }
                }
            })?;
    }

    // The far end's first line that says it is ready; what comes before it is the login's own talk. How much of it came is counted, so
    // that a connection that ends without the line can say that the far end talked, and was not silent.
    let talked = Arc::new(AtomicUsize::new(0));
    let (found, ready) = mpsc::channel();
    {
        let talked = talked.clone();
        std::thread::Builder::new()
            .name("ssh waits".into())
            .spawn(move || {
                let mut reader = BufReader::new(Counting { inner: stdout, seen: talked });
                let mut line = Vec::new();
                let (mut lines, mut skipped) = (0, 0);
                // No more than the bound of the login's talk, and the ready line after it, is read at all: a login that prints for ever
                // without ending a line is neither held in memory nor waited for until the time is out.
                let mut banner = (&mut reader).take(GREETING_BYTES as u64 + 1024);
                loop {
                    match crate::far::read_line_capped(&mut banner, &mut line, GREETING_BYTES) {
                        Ok(crate::far::LineRead::End | crate::far::LineRead::Long) | Err(_) => break,
                        Ok(crate::far::LineRead::Line) => {
                            let text = String::from_utf8_lossy(&line);
                            // A ready line that a login's last word is glued to is the line too (`night_computer_wire_hostile`, r122).
                            if stdio::is_ready_line(&text) || stdio::is_glued_ready_line(&text) {
                                let _ = found.send(reader);
                                return;
                            }
                            lines += 1;
                            skipped += line.len() + 1;
                            if lines > GREETING_LINES || skipped > GREETING_BYTES {
                                break;
                            }
                        }
                    }
                }
                // `found` is dropped without a word: it did not come.
            })?;
    }

    match wait_for_ready(&ready, timeout, ask) {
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
            let timed_out = matches!(failure, Missed::TimedOut | Missed::Unanswered);
            // An ssh that is giving up is let to finish what it has to say.
            reap(&mut child, if timed_out { Duration::ZERO } else { Duration::from_millis(500) });
            // The last of what ssh said is in by the time its pipe closes. Not
            // for long, though: something ssh started (a proxy, a helper) may
            // hold the pipe open after ssh itself is gone.
            let _ = listened.recv_timeout(LAST_WORDS);
            let said = far_text(&said.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
            // What ssh and the far end said on the error output is the answer when there is any (without ssh's own note that it added a
            // key to its list). With none, a far end that talked and never said the line is a login that talks, and one that said
            // nothing and was waited for is a computer that did not answer.
            let message = if matches!(failure, Missed::Unanswered) {
                unanswered_words(UNANSWERED, &machine.host)
            } else if spoken(&said).next().is_some() {
                explain(&said, &machine.host)
            } else if talked.load(Ordering::SeqCst) > 0 {
                TALKING_LOGIN.to_string()
            } else if timed_out {
                // The cause, and a way back: a silent computer is told as one that timed out (`way_advice`), not left as a sentence with nothing to do.
                format!("{} did not answer within {} seconds\n\n{}", machine.host, timeout.as_secs(), no_answer_advice(&machine.host))
            } else {
                explain(&said, &machine.host)
            };
            // The person put a question of ssh away and ssh then gave up on a login that no key opens: the Cancel is the cause, and ssh's own `Permission denied` would tell the
            // person that a key is wrong. Any other ending after a Cancel (a computer that is down, a Cursio that is not there) is told as it is.
            let message = if ask.is_some_and(|ask| ask.is_refused()) && needs_of(&message) == Some(Needs::Login) {
                unanswered_words(CANCELLED, &machine.host)
            } else {
                message
            };
            Err(io::Error::other(message))
        }
    }
}

/// A reader that counts the bytes that pass through it, for a connection that must say whether the far end talked.
struct Counting<R> {
    inner: R,
    seen: Arc<AtomicUsize>,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.seen.fetch_add(read, Ordering::SeqCst);
        Ok(read)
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
    #[cfg(unix)]
    use std::io::Write as _;

    mod hostile_cuts;
    mod told;
    mod card_words;
    mod far_words;
    mod own_files;
    mod computer_names;
    mod windows_computer;
    mod windows_ssh;
    mod windows_window;
    #[cfg(windows)]
    mod install_windows;
    #[cfg(windows)]
    mod stand_in_windows;
    #[cfg(windows)]
    mod ask_through_the_window_on_windows;
    mod forwardings;
    #[cfg(all(unix, feature = "gui"))]
    mod program_on_the_wire;
    mod remote_command;
    #[cfg(feature = "gui")]
    mod ask_through_the_window;
    #[cfg(unix)]
    mod ways_back;
    mod not_answered;

    #[test]
    fn a_computer_is_told_from_the_build_it_says_it_is() {
        // The same build: nothing to put there.
        assert_eq!(Build::of_answer(0, "9d8b40f12\n", "9d8b40f12"), Build::Same);
        assert!(!Build::Same.is_behind());
        // Another one is told by what it says; what a login printed first is not it.
        assert_eq!(Build::of_answer(0, "Last login: Tue\nWelcome\na1b2c3d45+0f0f0f0\n", "9d8b40f12"), Build::Other("a1b2c3d45+0f0f0f0".to_string()));
        assert!(Build::Other("x".into()).is_behind());
        // One that does not know the question (an older Cursio ends with an error), or says nothing, is older.
        assert_eq!(Build::of_answer(2, "", "9d8b40f12"), Build::Older);
        assert_eq!(Build::of_answer(0, "  \n", "9d8b40f12"), Build::Older);
        assert!(Build::Older.is_behind());
        // What it says is not made longer than a build is.
        assert_eq!(Build::of_answer(0, &"x".repeat(200), "9d8b40f12"), Build::Other("x".repeat(40)));
    }

    #[test]
    fn this_build_is_known_by_what_it_was_made_from() {
        // Made from a commit, or said to be what it is: never nothing.
        assert!(!env!("CURSIO_BUILD").is_empty());
        assert!(!env!("CURSIO_BUILD").contains(char::is_whitespace), "{}", env!("CURSIO_BUILD"));
    }

    /// A start that failed is tried again for a moment where the system has no room just now, and the numbers that say so are those of the system the program runs on: an `errno` of a Unix and a code
    /// of Windows are not the same numbers (11 is `EAGAIN` there, and here a program of the wrong format).
    #[test]
    fn a_start_that_failed_for_want_of_room_is_tried_again_by_the_codes_of_the_system_it_ran_on() {
        let code = |number: i32| io::Error::from_raw_os_error(number);
        assert!(spawn_may_clear(&io::Error::from(io::ErrorKind::WouldBlock)));
        if cfg!(windows) {
            // ERROR_TOO_MANY_OPEN_FILES, ERROR_NOT_ENOUGH_MEMORY, ERROR_SHARING_VIOLATION (the file of the program is still held by what wrote it, or by a scan of it), ERROR_NO_SYSTEM_RESOURCES.
            for number in [4, 8, 32, 1450] {
                assert!(spawn_may_clear(&code(number)), "Windows' code {number} says that there is no room for the moment");
            }
            // What `libc` calls EAGAIN, EMFILE, ENFILE and ETXTBSY are other errors there (a program of the wrong format, a bad length, a failed check, a disk that is not DOS's): none passes by itself.
            for number in [11, 23, 24, 26] {
                assert!(!spawn_may_clear(&code(number)), "Windows' code {number} is no sign of a crowded system");
            }
        } else {
            for number in [libc::ETXTBSY, libc::EMFILE, libc::ENFILE, libc::EAGAIN] {
                assert!(spawn_may_clear(&code(number)), "errno {number} says that there is no room for the moment");
            }
        }
        // A program that is not there, or that may not be run, is not waited for on any system.
        assert!(!spawn_may_clear(&code(if cfg!(windows) { 2 } else { libc::ENOENT })));
        assert!(!spawn_may_clear(&code(if cfg!(windows) { 5 } else { libc::EACCES })));
    }

    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;

    thread_local! {
        /// How long a question may take in a test that cannot wait for the real time (see `asked`).
        pub(super) static ASKED_WITHIN: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
    }

    fn machine() -> MachineConfig {
        MachineConfig {
            name: "devbox".into(),
            host: "me@devbox.example.com".into(),
            command: None,
            ssh_args: Vec::new(),
            watch: false,
        }
    }

    /// A program that stands in for ssh, removed when the test is done.
    #[cfg(unix)]
    struct Fake(std::path::PathBuf);

    #[cfg(unix)]
    impl Fake {
        #[cfg(unix)]
        fn new(name: &str, script: &str) -> Fake {
            let dir = std::env::temp_dir().join(format!("cursio-remote-test-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Fake(crate::testkit::stage::executable(&dir.join(name), format!("#!/bin/sh\n{script}\n")))
        }

        fn program(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    #[cfg(unix)]
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            if let Some(dir) = self.0.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_history_of_another_computer_is_what_its_shell_kept_after_whatever_a_login_says() {
        let home = std::env::temp_dir().join(format!("cursio-remote-history-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let file = home.join(".zsh_history");
        std::fs::write(&file, ": 1:0;ls -la\n: 2:0;git status\n").unwrap();
        // A login says a few things first, and then the command runs there.
        let there = |name: &str, shell: &str| {
            Fake::new(
                name,
                &format!(
                    "echo 'Welcome to the box'; echo 'Last login: yesterday' >&2; for last; do :; done; \
                     HOME='{}' ZDOTDIR= XDG_DATA_HOME= SHELL={shell} exec sh -c \"$last\"",
                    home.display()
                ),
            )
        };
        let fake = there("ssh-history-zsh", "/usr/bin/zsh");
        let (shell, bytes) = history_with(fake.program(), &machine(), 1 << 20).unwrap();
        assert_eq!(shell, "zsh");
        assert_eq!(bytes, b": 1:0;ls -la\n: 2:0;git status\n");
        // What is asked for is the end of the file.
        let (_, end) = history_with(fake.program(), &machine(), 10).unwrap();
        assert_eq!(end, b"it status\n");
        // A shell whose file is not known is told, and has no commands.
        let fake = there("ssh-history-nu", "/usr/bin/nu");
        assert_eq!(history_with(fake.program(), &machine(), 1 << 20).unwrap(), ("nu".to_string(), Vec::new()));
        // A shell that has kept nothing.
        std::fs::remove_file(&file).unwrap();
        let fake = there("ssh-history-none", "/usr/bin/zsh");
        assert_eq!(history_with(fake.program(), &machine(), 1 << 20).unwrap(), ("zsh".to_string(), Vec::new()));
        // Something that answers, but not like this, is not believed.
        let fake = Fake::new("ssh-history-odd", "echo hello");
        let error = history_with(fake.program(), &machine(), 1 << 20).unwrap_err();
        assert!(error.contains("did not answer as it should"), "{error}");
        // And ssh that cannot get in is told as it says.
        let fake = Fake::new("ssh-history-refused", "echo 'Permission denied (publickey).' >&2; exit 255");
        assert!(history_with(fake.program(), &machine(), 1 << 20).is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_far_end_that_stays_connected_and_never_answers_is_ended_at_the_time_a_question_has() {
        // What a disk that stopped answering is to ssh: the connection is well, and the program there does not end. (The stand-in
        // ends after six seconds, so that a call that waits for it is told by the clock and the test does not hang.)
        let fake = Fake::new("ssh-stays", "exec sleep 6");
        ASKED_WITHIN.with(|within| within.set(Some(Duration::from_millis(400))));
        let began = std::time::Instant::now();
        // A small script, as the stat of a file and the look at an update are, and the question that the history of a far shell is.
        let small = Over::standing_in(fake.program(), &machine()).run("ls");
        let history = history_with(fake.program(), &machine(), 1000);
        ASKED_WITHIN.with(|within| within.set(None));
        let took = began.elapsed();
        let error = small.unwrap_err();
        assert!(error.contains("the other computer did not answer in 1s"), "{error}");
        assert!(error.contains("me@devbox.example.com"), "it says which: {error}");
        let error = history.unwrap_err();
        assert!(error.contains("the other computer did not answer in 1s"), "{error}");
        assert!(took < crate::testkit::slack_below(Duration::from_secs(4), Duration::from_secs(6)), "the questions waited for the far end: {took:?}");
        // A far end that answers in time is as it was.
        let quick = Fake::new("ssh-quick", "echo fine");
        let done = Over::standing_in(quick.program(), &machine()).run("ls").unwrap();
        assert_eq!((done.code, done.stdout.as_str()), (0, "fine\n"));
    }

    /// How long a call that is to end a far end may take to come back before the test says that it holds it: a far end that stays
    /// for an hour (`stays`) is only freed by the call that ends it, so this is the time the call has to come back in at the worst,
    /// and not the time it takes (milliseconds). The system holds back the first run of each program, one at a time over the whole
    /// Mac, and a gate that starts hundreds of them at once stretches that by seconds: a bound of the order of the time a call
    /// takes (it was 20 s for the three of them) is the one that failed there.
    #[cfg(unix)]
    const ENDS_WITHIN: Duration = Duration::from_secs(120);

    /// A stand-in for ssh that says its pid in a file of the folder first, then runs `flood`, then stays an hour: nothing but the
    /// call that ends it lets it go, and the pid says afterwards whether that call did.
    #[cfg(unix)]
    fn stays(folder: &Path, name: &str, flood: &str) -> (Fake, std::path::PathBuf) {
        let pid_file = folder.join(format!("{name}.pid"));
        (Fake::new(name, &format!("echo $$ > '{}'; {flood}; exec sleep 3600", pid_file.display())), pid_file)
    }

    /// Whether the stand-in whose pid is in `pid_file` is gone, and not only ended (a call that ended it has taken it too).
    #[cfg(unix)]
    fn gone(pid_file: &Path) -> bool {
        let pid: i32 = std::fs::read_to_string(pid_file).unwrap().trim().parse().unwrap();
        unsafe { libc::kill(pid, 0) != 0 }
    }

    /// What `call` gives back, waited for at most `ENDS_WITHIN`: a call that is still holding the stand-in then is let go of
    /// (the stand-in is ended, so that the call and the test can end) and told as a failure.
    #[cfg(unix)]
    fn comes_back<T: Send>(pid_file: &Path, call: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            let (said, back) = mpsc::channel::<()>();
            let calling = scope.spawn(move || {
                let result = call();
                let _ = said.send(());
                result
            });
            if let Err(mpsc::RecvTimeoutError::Timeout) = back.recv_timeout(ENDS_WITHIN) {
                if let Ok(pid) = std::fs::read_to_string(pid_file).map(|text| text.trim().parse::<i32>().unwrap_or(0)) {
                    unsafe { libc::kill(pid, libc::SIGKILL) };
                }
                let _ = calling.join();
                panic!("the call was still waiting for a far end that stays after {ENDS_WITHIN:?}: it holds it");
            }
            calling.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    #[cfg(unix)]
    #[test]
    fn a_far_end_that_prints_more_than_an_answer_can_be_is_ended_and_not_held() {
        // Some megabytes of text, and then it stays for an hour: what waits for its end waits for that. So the test is told by the
        // calls coming back at all and by the far end being gone when they have, and never by how long they took.
        let folder = crate::testkit::scratch::fresh("remote-flood");
        let (fake, pid_file) = stays(&folder, "ssh-flood-out", "head -c 6000000 /dev/zero | tr '\\0' x");
        let error = comes_back(&pid_file, || exec_with(fake.program(), &machine(), &["ps".to_string()], false)).unwrap_err();
        assert!(error.to_string().contains("said more than"), "{error}");
        assert!(gone(&pid_file), "the far end that printed too much was left running");
        // Its error output is bounded the same way.
        let (fake, pid_file) = stays(&folder, "ssh-flood-err", "head -c 3000000 /dev/zero | tr '\\0' x >&2");
        let error = comes_back(&pid_file, || exec_with(fake.program(), &machine(), &["ps".to_string()], false)).unwrap_err();
        assert!(error.to_string().contains("said more than"), "{error}");
        assert!(gone(&pid_file), "the far end that printed too much to its error output was left running");
        // A history is asked for so many bytes: a far end that says far more than that is ended too.
        let (fake, pid_file) = stays(&folder, "ssh-flood-history", "head -c 300000 /dev/zero | tr '\\0' x");
        let error = comes_back(&pid_file, || history_with(fake.program(), &machine(), 1000)).unwrap_err();
        assert!(error.contains("said more than"), "{error}");
        assert!(gone(&pid_file), "the far end that printed too much for a history was left running");
        // What is within the bounds is as it was.
        let fake = Fake::new("ssh-not-too-much", "head -c 3000000 /dev/zero | tr '\\0' x; echo oops >&2");
        let done = exec_with(fake.program(), &machine(), &["ps".to_string()], false).unwrap();
        assert_eq!((done.code, done.stdout.len(), done.stderr.as_str()), (0, 3_000_000, "oops\n"));
    }

    /// What `print_of` makes of a stand-in for ssh that prints `printed` bytes with `yes x | head -c`, for a limit of `most`; with
    /// `ended_first` the stand-in is let to end (all of it is in the pipe) before it is waited for, as when ssh is quicker than the
    /// one who reads it.
    #[cfg(unix)]
    fn printed_by(printed: usize, most: usize, ended_first: bool) -> Printed {
        let mut child = Command::new("sh")
            .args(["-c", &format!("yes x 2>/dev/null | head -c {printed}")])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if ended_first {
            let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
            while child.try_wait().unwrap().is_none() {
                assert!(std::time::Instant::now() < until, "the stand-in did not end ({printed} bytes do not fit in a pipe?)");
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        print_of(child, most, MOST_EXEC_ERR, &NEVER, None).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn a_far_end_that_prints_a_little_more_than_the_limit_and_ends_at_once_is_told_as_too_much_and_not_as_nothing() {
        let most = 1000;
        for ended_first in [false, true] {
            // Within the limit it is what it printed, whole; past it, by one byte or by thousands, it is too much, and not kept.
            for (printed, too_long) in [(0, false), (most - 1, false), (most, false), (most + 1, true), (most + 20, true), (most + 5000, true)] {
                let done = printed_by(printed, most, ended_first);
                assert_eq!(done.too_long, too_long, "{printed} bytes of {most}, ended first: {ended_first}");
                assert_eq!(done.stdout.len(), if too_long { 0 } else { printed }, "{printed} bytes of {most}, ended first: {ended_first}");
            }
        }
        // A far end that goes on past what a pipe holds is ended and told as too much too (the reader, which has stopped, is not
        // what it waits for).
        let most = 100_000;
        for printed in [most + 1, most + 20_000, most + 300_000] {
            assert!(printed_by(printed, most, false).too_long, "{printed} bytes of {most}");
        }
        assert_eq!(printed_by(most, most, false).stdout.len(), most);
        // And as the callers see it: the error that says so, and not an empty answer.
        let fake = Fake::new("ssh-just-over", "for last; do :; done; exec sh -c \"$last\"");
        assert_eq!(run_there_bytes(fake.program(), &machine(), "printf x", 1).unwrap(), b"x");
        let error = run_there_bytes(fake.program(), &machine(), "printf xy", 1).unwrap_err();
        assert!(error.contains("said more than 1 bytes"), "{error}");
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
        assert!(command.ends_with("exec \"$c\" --stdio'"));
        assert!(command.contains("$HOME/.cargo/bin"));
        // What an update made current is run first; without one, `cursio` is looked for as it always was.
        assert!(command.contains("[ -x \"$c\" ] || c=cursio"));
        // A place given in the config is used as it is.
        let command = remote_command(Some("~/bin/cursio"));
        assert!(command.ends_with("exec ~/bin/cursio --stdio'"));
        // Quotes in it cannot end the script early.
        let command = remote_command(Some("/opt/it's/cursio"));
        assert!(command.contains(r"/opt/it'\''s/cursio"));
        assert_eq!(remote_command(Some("  ")), remote_command(None));
    }

    #[cfg(unix)]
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

    /// A stand-in for ssh that runs what it is told to run, here. Every test
    /// gives its own the name it is called by: tests that run side by side
    /// must not write over, or remove, each other's (a half-written program
    /// ends with a code that has nothing to do with what the test is for).
    #[cfg(unix)]
    fn here_called(name: &str) -> Fake {
        Fake::new(name, "for last; do :; done; exec sh -c \"$last\"")
    }

    #[cfg(unix)]
    fn running(command: &str) -> MachineConfig {
        MachineConfig { command: Some(command.into()), ..machine() }
    }

    #[cfg(unix)]
    #[test]
    fn a_command_run_on_a_machine_says_what_it_printed_and_how_it_ended() {
        let fake = here_called("ssh-here-printed");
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

    #[cfg(unix)]
    #[test]
    fn a_connection_that_failed_is_an_error_with_what_to_do_not_a_command_that_failed() {
        let fake = Fake::new("ssh-no", "echo 'me@devbox: Permission denied (publickey).' >&2; exit 255");
        let error = exec_with(fake.program(), &machine(), &["ps".to_string()], false).unwrap_err();
        assert!(error.to_string().contains("ssh-copy-id"), "{error}");
        // A command of its own that ends with a code is one that ran.
        let fake = here_called("ssh-here-ended");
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    #[cfg(unix)]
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

    #[cfg(unix)]
    #[test]
    fn a_machine_that_never_answers_is_given_up_on() {
        let fake = Fake::new("ssh-silent", "sleep 30");
        let started = std::time::Instant::now();
        let error = connect_with(fake.program(), &machine(), Duration::from_secs(1)).unwrap_err();
        assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)));
        assert!(error.to_string().contains("did not answer"), "{error}");
    }

    #[test]
    fn a_program_that_is_not_there_is_said_so() {
        let error =
            connect_with("/nonexistent/ssh", &machine(), Duration::from_secs(1)).unwrap_err();
        assert!(error.to_string().contains("cannot run"), "{error}");
        // The cause is said in words, not as the system's `No such file or directory (os error 2)`.
        assert!(error.to_string().contains("cannot run /nonexistent/ssh: it is not there"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_login_that_prints_forever_is_not_waited_for() {
        let fake = Fake::new("ssh-chatty", "yes 'blah blah blah blah blah blah'");
        let started = std::time::Instant::now();
        // Thirty seconds are given, and twenty is the most that the end may take: only the bound can end it in a moment, and a machine under
        // a load of 25 may take seconds to start the stand-in.
        let error = connect_with(fake.program(), &machine(), Duration::from_secs(30)).unwrap_err();
        // Mended to the new fact (fix129, c7): the bound of lines ends it at once, and the person is told what it is. It was only
        // that the error was not empty, and a login that prints for ever was said to have closed the connection without saying why.
        assert_eq!(error.to_string(), TALKING_LOGIN);
        assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(20), Duration::from_secs(30)), "it was waited for {:?}", started.elapsed());
    }

    #[cfg(unix)]
    #[test]
    fn a_login_that_prints_one_line_for_ever_is_given_up_on_and_not_waited_for_until_the_time_is_out() {
        // 2 MB and not one newline, and then it hangs, as a login that is stuck does. The stand-in notes when it began (a
        // redirect of the shell's own, no program to run) and prints with the shell's own `printf`: how long a machine that is
        // busy takes to run a program that is new to it (this script, `head`, `tr`) is not what is measured. What is: how long
        // the connection is held once the far end talks. The time given to it is far longer than any wait of a busy machine, so
        // that the end it comes to is the line that is too long, and not the clock.
        let began = std::env::temp_dir().join(format!("cursio-remote-test-{}-one-line-began", std::process::id()));
        let fake = Fake::new(
            "ssh-one-line",
            &format!(": > '{}'\ni=0\nwhile [ $i -lt 2000 ]; do printf '%01000d' 0; i=$((i+1)); done\nexec sleep 30", began.display()),
        );
        let error = connect_with(fake.program(), &machine(), Duration::from_secs(60)).unwrap_err();
        let talked = std::fs::metadata(&began).and_then(|meta| meta.modified()).expect("the stand-in ran").elapsed().unwrap_or_default();
        let _ = std::fs::remove_file(&began);
        assert!(talked < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30)), "it was waited for {talked:?} after the far end began: {error}");
        // Mended to the new fact (fix129, c7): it was `without saying why`, which is what a far end that talks and never says the line
        // looked like. It is told as the login that talks now; that it ended by the long line and not by the clock is the time above.
        assert_eq!(error.to_string(), TALKING_LOGIN, "it ended for another reason than the long line: {error}");
    }

    /// A folder of its own for a test of putting a program somewhere, and the
    /// program: a script that says what version it is.
    #[cfg(unix)]
    struct Place {
        root: std::path::PathBuf,
        exe: std::path::PathBuf,
    }

    #[cfg(unix)]
    impl Place {
        #[cfg(unix)]
        fn new(name: &str, says: &str) -> Place {
            let root = std::env::temp_dir().join(format!("cursio-install-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let exe = crate::testkit::stage::executable(&root.join("program"), format!("#!/bin/sh\necho '{says}'\n"));
            Place { root, exe }
        }

        fn bin(&self) -> String {
            self.root.join("far/bin").to_str().unwrap().to_string()
        }
    }

    #[cfg(unix)]
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    // A PC of Windows has no `uname`: what it says of itself is what a Windows computer says to an update (`windows_computer`).
    #[cfg(unix)]
    #[test]
    fn this_computer_is_named_as_uname_names_it() {
        let said = Command::new("uname").arg("-sm").output().unwrap();
        assert_eq!(own_platform(), String::from_utf8_lossy(&said.stdout).trim());
    }

    #[cfg(unix)]
    #[test]
    fn the_program_is_put_where_cursio_is_looked_for_and_found_to_be_the_right_one() {
        let fake = here_called("ssh-here-copy");
        let place = Place::new("copy", "cursio 9.9.9");
        let put = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap();
        assert_eq!(put, format!("{}/cursio", place.bin()));
        let there = std::path::Path::new(&place.bin()).join("cursio");
        assert_eq!(std::fs::read(&there).unwrap(), std::fs::read(&place.exe).unwrap());
        assert_ne!(std::fs::metadata(&there).unwrap().permissions().mode() & 0o111, 0, "it runs");
        assert!(!std::path::Path::new(&place.bin()).join(".cursio-new").exists(), "no half of it is left");
        // A newer one replaces it, as one file.
        let newer = Place::new("newer", "cursio 10.0.0");
        install_with(fake.program(), &machine(), &newer.exe, &[], Some(&place.bin()), "10.0.0").unwrap();
        assert_eq!(std::fs::read(&there).unwrap(), std::fs::read(&newer.exe).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn a_computer_of_another_kind_is_not_given_a_program_that_would_not_run() {
        let fake = Fake::new(
            "ssh-other",
            "for last; do :; done; case \"$last\" in *uname*) echo 'Plan9 mips';; *) exec sh -c \"$last\";; esac",
        );
        let place = Place::new("other", "cursio 9.9.9");
        let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
        assert!(error.contains("Plan9 mips"), "{error}");
        assert!(error.contains(&own_platform()), "{error}");
        assert!(!std::path::Path::new(&place.bin()).exists(), "nothing was written there");
    }

    #[cfg(unix)]
    #[test]
    fn what_was_put_there_must_say_it_is_this_version() {
        let fake = here_called("ssh-here-version");
        let place = Place::new("old", "cursio 1.0.0");
        let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
        assert!(error.contains("cursio 1.0.0") && error.contains("cursio 9.9.9"), "{error}");
        assert!(error.contains("nothing was replaced"), "{error}");
        // It does not stay there: no `cursio`, and no half-made file.
        let bin = std::path::Path::new(&place.bin()).to_path_buf();
        assert!(!bin.join("cursio").exists(), "it was not put in place");
        assert!(!bin.join(".cursio-new").exists(), "and not left beside");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_does_not_run_there_does_not_replace_the_one_that_did() {
        let fake = here_called("ssh-here-replace");
        let good = Place::new("good", "cursio 9.9.9");
        install_with(fake.program(), &machine(), &good.exe, &[], Some(&good.bin()), "9.9.9").unwrap();
        let there = std::path::Path::new(&good.bin()).join("cursio");
        let before = std::fs::read(&there).unwrap();
        // A program that will not run at all (not one that says anything).
        let broken = Place::new("broken", "cursio 9.9.9");
        std::fs::write(&broken.exe, "this is not a program\n").unwrap();
        let error = install_with(fake.program(), &machine(), &broken.exe, &[], Some(&good.bin()), "9.9.9").unwrap_err();
        assert!(error.contains("nothing was replaced"), "{error}");
        assert_eq!(std::fs::read(&there).unwrap(), before, "what ran before still is there");
        assert!(!std::path::Path::new(&good.bin()).join(".cursio-new").exists());
    }

    /// A stand-in for ssh on a computer that says `platform` to `uname -sm`,
    /// and runs the rest here.
    #[cfg(unix)]
    fn said_to_be(name: &str, platform: &str) -> Fake {
        Fake::new(
            name,
            &format!(
                "for last; do :; done; case \"$last\" in *uname*) echo '{platform}';; *) exec sh -c \"$last\";; esac"
            ),
        )
    }

    /// A kind of Linux that is not the one this runs on.
    #[cfg(unix)]
    fn another_kind() -> &'static str {
        if own_platform() == "Linux x86_64" { "Linux aarch64" } else { "Linux x86_64" }
    }

    /// A folder with a program for each kind of Linux, each saying which it is.
    #[cfg(unix)]
    fn helpers_in(place: &Place) -> std::path::PathBuf {
        let dir = place.root.join("helpers");
        std::fs::create_dir_all(&dir).unwrap();
        for kind in ["linux-x86_64", "linux-aarch64"] {
            let file = dir.join(format!("cursio-{kind}"));
            crate::testkit::stage::executable(&file, format!("#!/bin/sh\n# for {kind}\necho 'cursio 9.9.9'\n"));
        }
        dir
    }

    #[test]
    fn programs_are_made_for_the_kinds_of_linux_that_there_are() {
        for (said, kind) in [
            ("Linux x86_64", "linux-x86_64"),
            ("Linux amd64", "linux-x86_64"),
            ("Linux aarch64", "linux-aarch64"),
            ("Linux arm64", "linux-aarch64"),
            ("  Linux   aarch64 ", "linux-aarch64"),
        ] {
            assert_eq!(kind_of(said), Some(kind), "{said:?}");
        }
        for said in ["Darwin arm64", "Darwin x86_64", "FreeBSD amd64", "Linux riscv64", "Linux x86_64 extra", "Linux", ""] {
            assert_eq!(kind_of(said), None, "{said:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_program_for_a_kind_of_computer_is_the_one_made_for_it() {
        let place = Place::new("kinds", "cursio 9.9.9");
        let dir = helpers_in(&place);
        let dirs = [place.root.join("nowhere"), dir.clone()];
        let found = |theirs: &str| program_for("devbox", theirs, "Darwin arm64", &place.exe, &dirs);
        assert_eq!(found("Linux x86_64").unwrap(), dir.join("cursio-linux-x86_64"));
        assert_eq!(found("Linux arm64").unwrap(), dir.join("cursio-linux-aarch64"));
        assert_eq!(found("Linux aarch64").unwrap(), dir.join("cursio-linux-aarch64"));
        // A computer of this kind is given this program, whatever is in the folders.
        assert_eq!(program_for("devbox", "Darwin arm64", "Darwin arm64", &place.exe, &dirs).unwrap(), place.exe);
        // Kinds that have none are told to build it there.
        let error = found("Darwin x86_64").unwrap_err();
        assert!(error.contains("Darwin x86_64") && error.contains("cargo build"), "{error}");
        assert!(!is_missing(&error), "{error}");
    }

    #[test]
    fn programs_are_looked_for_in_the_app_and_next_to_the_program() {
        let dirs = helper_dirs(std::path::Path::new("/Applications/Cursio.app/Contents/MacOS/cursio"));
        assert!(dirs.contains(&std::path::PathBuf::from("/Applications/Cursio.app/Contents/MacOS/../Resources/remote")));
        assert!(dirs.contains(&std::path::PathBuf::from("/Applications/Cursio.app/Contents/MacOS/remote")));
    }

    #[cfg(unix)]
    #[test]
    fn a_linux_computer_is_given_the_program_made_for_it_and_not_this_one() {
        let platform = another_kind();
        let fake = said_to_be("ssh-linux", platform);
        let place = Place::new("linux", "cursio 9.9.9");
        let dir = helpers_in(&place);
        let put = install_with(fake.program(), &machine(), &place.exe, std::slice::from_ref(&dir), Some(&place.bin()), "9.9.9")
            .unwrap();
        assert_eq!(put, format!("{}/cursio", place.bin()));
        let there = std::path::Path::new(&place.bin()).join("cursio");
        let made_for = dir.join(format!("cursio-{}", kind_of(platform).unwrap()));
        assert_eq!(std::fs::read(&there).unwrap(), std::fs::read(&made_for).unwrap());
        assert_ne!(std::fs::read(&there).unwrap(), std::fs::read(&place.exe).unwrap());
        assert_ne!(std::fs::metadata(&there).unwrap().permissions().mode() & 0o111, 0, "it runs");
    }

    #[cfg(unix)]
    #[test]
    fn a_linux_computer_is_told_how_to_have_the_program_made_for_it_put_in() {
        let fake = said_to_be("ssh-linux-none", another_kind());
        let place = Place::new("linux-none", "cursio 9.9.9");
        let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
        assert!(error.contains(another_kind()) && error.contains("bundle.sh") && error.contains("musl"), "{error}");
        assert!(!std::path::Path::new(&place.bin()).exists(), "nothing was written there");
    }

    #[cfg(unix)]
    #[test]
    fn a_machine_that_cannot_be_reached_is_told_as_when_it_is_connected_to() {
        let fake = Fake::new("ssh-closed", "echo 'me@devbox: Permission denied (publickey).' >&2; exit 255");
        let place = Place::new("closed", "cursio 9.9.9");
        let error = install_with(fake.program(), &machine(), &place.exe, &[], Some(&place.bin()), "9.9.9").unwrap_err();
        assert!(error.contains("ssh-copy-id"), "{error}");
        assert!(!is_missing(&error), "{error}");
    }

    #[test]
    fn a_place_is_one_word_that_is_not_an_option() {
        for place in ["me@devbox", "devbox", "10.0.0.7", "me@fe80::1%en0", "mini.local", "[::1]"] {
            assert!(is_place(place), "{place}");
        }
        for not in ["", " ", "-oProxyCommand=x", "-p", "me@dev box", "dev\tbox", "dev\nbox", "a\u{7}b"] {
            assert!(!is_place(not), "{not:?}");
        }
    }

    #[test]
    fn a_far_end_without_cursio_is_the_one_that_can_be_given_it() {
        let said = explain("sh: cursio: command not found", "me@devbox");
        assert!(is_missing(&said), "{said}");
        let said = explain("me@devbox: Permission denied (publickey).", "me@devbox");
        assert!(!is_missing(&said), "{said}");
    }
    /// What ssh and the far end say when a connection fails, as a person meets it.
    const SAID_NEEDING_A_PERSON: [&str; 6] = [
        "me@box: Permission denied (publickey,password).",
        "Received disconnect from 10.0.0.7 port 22:2: Too many authentication failures",
        "Host key verification failed.",
        "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nOffending ECDSA key in /Users/me/.ssh/known_hosts:12\nHost key verification failed.",
        "zsh:1: command not found: cursio",
        "the session server speaks version 1, this window 2; run `cursio --kill-server` and start again",
    ];

    #[test]
    fn what_no_waiting_mends_is_told_from_what_is_only_late_or_far() {
        let wanted = [
            Needs::Login,
            Needs::Login,
            Needs::HostKey { changed: false },
            Needs::HostKey { changed: true },
            Needs::Cursio,
            Needs::Build,
        ];
        for (said, needs) in SAID_NEEDING_A_PERSON.iter().zip(wanted) {
            assert_eq!(needs_of(said), Some(needs), "{said}");
        }
        // A network that is away, a name that is not known, a computer that is slow or shutting its door: waiting helps.
        for said in [
            "ssh: connect to host box port 22: Connection refused",
            "ssh: Could not resolve hostname box: nodename nor servname provided, or not known",
            "ssh: connect to host box port 22: Operation timed out",
            "Connection closed by remote host",
            "kex_exchange_identification: read: Connection reset by peer",
            "me@box did not answer within 25 seconds",
            "me@box closed the connection without saying why",
            "",
        ] {
            assert_eq!(needs_of(said), None, "{said}");
        }
    }

    #[test]
    fn an_explanation_is_told_from_what_it_explains() {
        // The window asks about what ssh said and about what `explain` made of it: both give the same answer.
        for said in SAID_NEEDING_A_PERSON {
            assert_eq!(needs_of(&explain(said, "me@box")), needs_of(said), "{said}");
        }
        for said in ["ssh: connect to host box port 22: Connection refused", "Connection closed by remote host"] {
            assert_eq!(needs_of(&explain(said, "me@box")), None, "{said}");
        }
    }

    #[test]
    fn a_changed_host_key_is_not_told_to_just_say_yes_and_the_rest_say_what_to_do() {
        let changed = explain(SAID_NEEDING_A_PERSON[3], "me@box.example.org");
        assert!(changed.contains("ssh-keygen -R box.example.org"), "{changed}");
        assert!(changed.contains("find out first"), "{changed}");
        assert!(!changed.contains("say yes"), "{changed}");
        // A key that was never seen is the one to say yes to.
        assert!(explain(SAID_NEEDING_A_PERSON[2], "me@box").contains("say yes"));
        assert!(Needs::Build.hint("me@box").contains("cursio --kill-server"));
        assert!(Needs::Login.hint("me@box").contains("ssh-copy-id"));
        assert!(Needs::Cursio.hint("me@box").contains(NOT_THERE));
    }

    #[cfg(feature = "gui")]
    #[test]
    fn what_a_chip_says_of_what_is_wrong_is_two_or_three_words() {
        for needs in Needs::ALL {
            assert!((2..=3).contains(&needs.short().split(' ').count()), "{}", needs.short());
        }
    }

    #[test]
    fn row_state_names_the_chip_the_one_sentence_and_the_how_for_each_state() {
        assert_eq!(
            row_state(None, true, true, "me@good"),
            ("Ready", Some("Same version as this Mac".to_string()), None)
        );
        assert_eq!(row_state(None, false, false, "me@idle"), ("Not asked yet", None, None));

        let (chip, line, how) = row_state(Some(Needs::Login), false, true, "me@denied");
        assert_eq!(chip, "Needs a login");
        assert_eq!(line.as_deref(), Some("Add your key to me@denied"));
        assert!(how.unwrap().contains("ssh-copy-id"));

        let (chip, line, how) = row_state(Some(Needs::HostKey { changed: true }), false, true, "me@changed");
        assert_eq!(chip, "Host key changed");
        assert_eq!(
            line.as_deref(),
            Some("The key of changed is not the one on record. Someone may be between you and it.")
        );
        assert!(how.unwrap().contains("ssh-keygen -R changed"));

        let (chip, line, how) = row_state(Some(Needs::HostKey { changed: false }), false, true, "me@fresh");
        assert_eq!(chip, "Unknown host key");
        assert_eq!(line.as_deref(), Some("Connect to me@fresh in a terminal once to trust its key."));
        assert!(how.unwrap().contains("say yes"));

        let (chip, line, how) = row_state(Some(Needs::Cursio), false, true, "me@bare");
        assert_eq!(chip, "Cursio is not there yet");
        // The row says it in one short sentence; the long one (and the config's `command`) is for the command line.
        assert_eq!(line.as_deref(), Some(NOT_ON_THE_COMPUTER));
        assert!(Needs::Cursio.hint("me@bare").contains("`command`"));
        assert!(how.is_none());

        let (chip, line, how) = row_state(Some(Needs::Build), false, true, "me@old");
        assert_eq!(chip, "Other build there");
        assert!(line.unwrap().contains("another Cursio"));
        assert!(how.unwrap().contains("cursio --kill-server"));

        // A question that was not answered says so in one sentence, with the way on in it (nothing is behind a `Show how`), and none of what a login that is refused says.
        let (chip, line, how) = row_state(Some(Needs::Unanswered), false, true, "me@asked");
        let (login_chip, login_line, _) = row_state(Some(Needs::Login), false, true, "me@asked");
        assert_eq!(chip, Needs::Unanswered.title());
        assert_eq!(line.as_deref(), Some(NOT_ANSWERED));
        assert!(how.is_none());
        assert!(chip != login_chip && line != login_line);

        let (chip, line, how) = row_state(None, false, true, "me@offline");
        assert_eq!(chip, "Cannot be reached");
        assert_eq!(line.as_deref(), Some("me@offline cannot be reached. Is it on, and is the network up?"));
        assert!(how.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn remote_gitops_commands_quote_every_word_and_guard_leading_dashes_in_paths_and_branches() {
        assert_eq!(safe_git_path("src/main.rs"), "src/main.rs");
        assert_eq!(safe_git_path("-flag.rs"), "./-flag.rs");
        assert_eq!(safe_git_path("--double.rs"), "./--double.rs");
        assert_eq!(safe_git_path("./-already.rs"), "./-already.rs");

        assert_eq!(safe_git_branch("main"), Some("main"));
        assert_eq!(safe_git_branch("feature/remote-ship"), Some("feature/remote-ship"));
        for bad in ["", " ", "-f", "--upload-pack=sh", "/lead", "trail/", "trail.", "ref.lock", "a..b", "a@{1}", "a//b", "a b", "a~1", "a^2", "a:b", "a?b", "a*b", "a[b", "a\\b"] {
            assert_eq!(safe_git_branch(bad), None, "{bad:?}");
        }

        let words = vec!["stage".into(), "--".into(), safe_git_path("-odd's file.rs")];
        assert_eq!(
            gitops_local_args(Path::new("/home/me/proj's dir"), &words),
            ["--root", "/home/me/proj's dir", "--json", "stage", "--", "./-odd's file.rs"]
        );
        assert_eq!(
            gitops_local_args(Path::new("-dashed-root"), &["status".into()]),
            ["--root=-dashed-root", "--json", "status"]
        );

        let devbox = machine();
        let remote_cmd = gitops_remote_command(&devbox, Path::new("/home/me/proj's dir"), &words);
        assert!(remote_cmd.starts_with("sh -c '"), "{remote_cmd}");
        assert!(remote_cmd.contains("git") && remote_cmd.contains("--root") && remote_cmd.contains("./-odd"), "{remote_cmd}");

        let ssh = gitops_ssh_args(&devbox, Path::new("/work/repo"), &["branch-status".into()]);
        let sep = ssh.iter().position(|arg| arg == "--").expect("ssh -- separator");
        assert_eq!(ssh[sep + 1], "me@devbox.example.com");
        assert_eq!(ssh[sep + 2], gitops_remote_command(&devbox, Path::new("/work/repo"), &["branch-status".into()]));

        let fake = Fake::new("gitops-exec", "printf '%s\\n' '{\"ok\":true,\"author\":\"Ada <ada@example.com>\"}'");
        let done = exec_gitops_with(fake.program(), &devbox, Path::new("/work/repo"), &["author".into()]).unwrap();
        assert_eq!(done.code, 0);
        assert!(done.stdout.contains("\"Ada <ada@example.com>\""), "{}", done.stdout);
    }
}
