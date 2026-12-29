//! What an agent's commands do when its Thread is over (`engine::command_groups`). Cursor Agent runs a shell command in a session and a group of its own, on a
//! pseudo-terminal that it holds: ending the agent's group, which is all that was ended, left the command and what it had started running for ever. The agents
//! and the commands here are shell scripts of the test's own, and a command leads a session of its own (`perl -MPOSIX -e 'POSIX::setsid()'`, which every Mac and
//! every Linux has) as that shell does, with a program sleeping under it; none is a real agent and no pseudo-terminal is opened. What is proved: a command in a group
//! of its own is asked to end when its agent is let go of and killed when it ignores that, and so for a signal that ends the program, while a program that has
//! detached itself (nobody's child once its parent is gone) is left running, and so is whatever stands in the group of the program that was signalled.
//!
//! The program that is signalled is this test binary again, for ONE test (`the_program_that_is_signalled`), as in `adapter_group.rs`, and in a group of its own, so
//! that a handler that ended the group of the program would end this one and nothing of the test run. Whatever happens to a test, what it started is ended (`Victim`).

use super::*;
use crate::acp::engine::command_groups::{self, Target};
use crate::os_process::{self, Pid};
use crate::procinfo;
use crate::testkit::scratch::Scratch;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

/// Set in the program that is signalled: the folder that it works in.
const KILLED: &str = "CURSIO_TEST_COMMANDS_SIGNALLED";
/// The whole path of the test that is the program that is signalled, as the test binary is asked for it.
const THE_PROGRAM: &str = "acp::tests::agent_commands::the_program_that_is_signalled";

/// The command of a turn: a shell with a program sleeping under it, which the agent starts in a session of its own. `$1` is the folder, `$2` what its files are called,
/// and `$3` is `yes` for a command that ignores the request to end (and so does what it started) and `no` for one that ends by it and says that it heard it.
const COMMAND: &str = r#"dir=$1 name=$2
put() { printf '%s\n' "$2" > "$dir/$1.part" && mv "$dir/$1.part" "$dir/$1"; }
if [ "$3" = yes ]; then trap '' TERM HUP; else trap 'put "$name.heard" 1; exit 0' TERM; fi
sleep 603 &
put "$name.child" $!
while :; do wait; sleep 0.05; done
"#;

/// An agent whose turn has started two commands in sessions of their own, one that ends by the request and one that ignores it, and a program that left (a fork
/// whose parent ends at once, in a session of its own: nobody's child), and, when `$2` is `yes`, one that stands in the group of the program that started the agent
/// (it joins that group, as a command of the pane's own group would). It says its own number last and goes on until it is ended: it does not look at its input.
const AGENT: &str = r#"dir=$1
put() { printf '%s\n' "$2" > "$dir/$1.part" && mv "$dir/$1.part" "$dir/$1"; }
starts() { perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV' sh "$dir/command.sh" "$dir" "$1" "$2" </dev/null >/dev/null 2>&1 & put "$1.pid" $!; }
starts polite no
starts stubborn yes
perl -MPOSIX -e 'exit 0 if fork(); POSIX::setsid(); open F, ">", "$ARGV[0]/daemon.part"; print F $$, "\n"; close F; rename "$ARGV[0]/daemon.part", "$ARGV[0]/daemon.pid"; exec "sleep", "604"' "$dir" </dev/null >/dev/null 2>&1 &
if [ "$2" = yes ]; then
  perl -e 'setpgrp(0, getpgrp($ARGV[0])); exec "sleep", "605"' "$PPID" </dev/null >/dev/null 2>&1 &
  put bystander.pid $!
fi
put adapter.pid $$
echo ready
while IFS= read -r line; do :; done
while :; do sleep 0.05; done
"#;

fn slack() -> Duration {
    crate::testkit::slack_for(Duration::from_secs(10))
}

/// Waits until `ready` says so, looking every 20 ms; a test that waits for what never comes fails with `what`.
fn within(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + slack();
    while !ready() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A file in `folder`, written whole by a rename so that nothing reads half of it (a script is staged the same way: one that is started while it is still being
/// written is refused, `ETXTBSY`).
fn put(folder: &Path, name: &str, text: &str) -> PathBuf {
    let part = folder.join(format!("{name}.part"));
    std::fs::write(&part, text).expect("the file is written");
    std::fs::rename(&part, folder.join(name)).expect("and put in its place");
    folder.join(name)
}

/// The number that a stand-in said of itself in `name`.
fn number_in(folder: &Path, name: &str) -> Pid {
    std::fs::read_to_string(folder.join(name)).expect("the stand-in said it").trim().parse().expect("a number")
}

/// How long after `began` the group is gone, looking every 20 ms: none where it is there when `within` is over.
fn gone_after(group: Pid, began: Instant, within: Duration) -> Option<Duration> {
    let until = began + within;
    loop {
        if !os_process::is_group_alive(group) {
            return Some(began.elapsed());
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The agent of `AGENT` in `folder`, started as the Thread's agent is; `bystander` says whether it starts the program that joins the group of the one that started it.
fn start_the_agent(folder: &Path, bystander: bool) -> (cli::Agent, mpsc::Receiver<Ev>) {
    put(folder, "command.sh", COMMAND);
    let staged = put(folder, "agent.sh", AGENT);
    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let command = vec!["/bin/sh".to_string(), staged.display().to_string(), folder.display().to_string(), if bystander { "yes" } else { "no" }.to_string()];
    let agent = cli::start_agent(&command, folder, &tx, &backlog).expect("the stand-in starts");
    (agent, rx)
}

/// What the stand-in started, by the numbers it said, once each is where a test wants it.
struct Started {
    agent: Pid,
    polite: Pid,
    stubborn: Pid,
    daemon: Pid,
}

/// Waits for the stand-in to have started everything and for each of what it started to be as a test needs it to be: the commands and the program that left lead
/// groups of their own, the program that left is nobody's child, and the one that was to join `engine_group` stands in it.
fn started(folder: &Path, engine_group: Option<Pid>) -> Started {
    let files = ["adapter.pid", "polite.pid", "stubborn.pid", "polite.child", "stubborn.child", "daemon.pid"];
    within("the stand-in has not started what it starts", || files.iter().all(|name| folder.join(name).exists()) && (engine_group.is_none() || folder.join("bystander.pid").exists()));
    let (agent, polite, stubborn, daemon) = (number_in(folder, "adapter.pid"), number_in(folder, "polite.pid"), number_in(folder, "stubborn.pid"), number_in(folder, "daemon.pid"));
    within("each command and the program that left lead a group of their own", || {
        [polite, stubborn, daemon].iter().all(|pid| procinfo::group_of(*pid) == Some(*pid))
    });
    within("the program that left is still the child of the agent", || procinfo::parent_of(daemon).is_some_and(|parent| parent != agent));
    if let Some(group) = engine_group {
        let bystander = number_in(folder, "bystander.pid");
        within("the program that was to join the group of the engine has not", || procinfo::group_of(bystander) == Some(group));
    }
    Started { agent, polite, stubborn, daemon }
}

/// What a test started and must end whatever happens to it: programs by their numbers and groups by theirs. A test that has seen a group gone takes it out of the
/// list: its number is nobody's, and a signal to it would be to whoever is given it next.
struct Leftovers {
    programs: Vec<Pid>,
    groups: Vec<Pid>,
}

impl Drop for Leftovers {
    fn drop(&mut self) {
        for program in &self.programs {
            let _ = os_process::kill_hard(*program);
        }
        for group in &self.groups {
            let _ = os_process::kill_hard_group(*group);
        }
    }
}

/// A group of its own that the agent let go of is ended with it: the command that ends by the request hears it at once (the request is made when the agent is let
/// go of, not two seconds after), the command that ignores it is killed when the two seconds that the agent is given are over, and not before, and what has detached
/// itself is left running. What the agent started in its own group is ended as it was.
#[test]
fn the_commands_in_groups_of_their_own_are_ended_with_the_agent_that_is_let_go_of_and_a_program_that_left_is_not() {
    let folder = Scratch::new("agent-commands-retire");
    folder.create();
    let (agent, _rx) = start_the_agent(folder.path(), false);
    let up = started(folder.path(), None);
    let mut left = Leftovers { programs: vec![up.daemon], groups: vec![up.agent, up.polite, up.stubborn] };
    let began = Instant::now();
    agent.retire();
    within("the command that ends by the request did not hear it", || folder.join("polite.heard").exists());
    gone_after(up.polite, began, crate::testkit::slack_for(Duration::from_secs(3))).expect("the command that ends by the request was still running 3 s after the agent was let go of");
    let took = gone_after(up.stubborn, began, crate::testkit::slack_for(Duration::from_secs(6)))
        .expect("the command that ignores the request was still running 6 s after the agent was let go of");
    assert!(took >= Duration::from_millis(1900), "the command that ignores the request was killed before the two seconds that the agent is given were over: {took:?}");
    gone_after(up.agent, began, crate::testkit::slack_for(Duration::from_secs(3))).expect("the agent's own group was still running 3 s after the agent was let go of");
    assert!(os_process::is_alive(up.daemon), "the program that had detached itself was ended with the agent");
    // What is gone has a number that is nobody's: the drop must not signal it.
    left.groups.clear();
}

/// The program that is signalled. Run as a test of its own it does nothing; the tests below start this binary again for it, with `KILLED` set. It starts the
/// agent of `AGENT`, reads the tree under it as the thread of `cli` that keeps the look for the handler does, puts the handler of a signal in as the loop of
/// `cursio acp` does, and says what the look found (`looked`, one line for each) and that it is ready, last. Then it waits for as long as the test that started it
/// takes to signal it. What it holds is kept to the end of the function, so that nothing is let go of before it is signalled.
#[test]
fn the_program_that_is_signalled() {
    let Some(folder) = std::env::var_os(KILLED).map(PathBuf::from) else {
        return;
    };
    let (agent, _rx) = start_the_agent(&folder, true);
    // SAFETY: `getpgrp` only reads the group of the caller.
    let own = unsafe { libc::getpgrp() };
    let up = started(&folder, Some(own));
    cli::AGENT.store(agent.pid, std::sync::atomic::Ordering::Relaxed);
    let found = command_groups::look(agent.pid);
    command_groups::keep(agent.pid, &found);
    let looked: String = found
        .iter()
        .map(|target| match target {
            Target::Group { leader, .. } => format!("group {leader}\n"),
            Target::One { pid, .. } => format!("one {pid}\n"),
        })
        .collect();
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only calls what is safe in one.
        unsafe {
            libc::signal(signal, cli::ended_by as *const () as libc::sighandler_t);
        }
    }
    put(&folder, "looked", &looked);
    put(&folder, "ready", &format!("{}\n", up.agent));
    std::thread::sleep(Duration::from_secs(120));
    drop(agent);
}

/// The program that is signalled, what it started, and the folder that it worked in, whatever happens to the test.
struct Victim {
    program: Child,
    folder: Scratch,
    left: Leftovers,
}

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

/// This test binary started again for `the_program_that_is_signalled`, in a group of its own, and waited for until it has said that it is ready.
fn signalled() -> Victim {
    let folder = Scratch::new("agent-commands-signal");
    folder.create();
    let said = std::fs::File::create(folder.path().join("said")).expect("a file for what it says");
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", THE_PROGRAM, "--nocapture", "--test-threads=1"])
        .env(KILLED, folder.path())
        .env("TMPDIR", folder.path())
        .stdin(Stdio::null())
        .stdout(said.try_clone().expect("the file is shared"))
        .stderr(said)
        .process_group(0);
    let program = crate::catalogue::spawn_until(&mut command, Instant::now() + slack()).expect("this test binary starts again");
    // The group of the program is ended too, whatever stands in it: its leader is this program and the group goes on as long as one of it does.
    let group = program.id() as Pid;
    let mut victim = Victim { program, folder, left: Leftovers { programs: Vec::new(), groups: vec![group] } };
    let ready = victim.folder.path().join("ready");
    let deadline = Instant::now() + slack();
    while !ready.exists() {
        if let Ok(Some(ended)) = victim.program.try_wait() {
            let said = std::fs::read_to_string(victim.folder.path().join("said")).unwrap_or_default();
            panic!("the program that is to be signalled ended by itself ({ended:?}): {said}");
        }
        assert!(Instant::now() < deadline, "the program that is to be signalled has not made what it holds");
        std::thread::sleep(Duration::from_millis(20));
    }
    victim
}

/// A signal that ends the program ends the commands that its agent started in groups of their own (the handler is `cli::ended_by`, which cannot read a tree and takes
/// the look that the thread of `cli` kept): the command that ends by the request hears it, the one that ignores it is killed, the agent's group is gone as it was, and
/// what the program must not end is left: the program that detached itself, and the program that stands in the group of the one that was signalled (it is a descendant
/// of the agent, and its group is the pane's: the group of the pane is never ended from here).
#[test]
fn a_signal_that_ends_the_program_ends_the_commands_in_groups_of_their_own_and_leaves_what_it_must() {
    let mut victim = signalled();
    let folder = victim.folder.path().to_path_buf();
    let (polite, stubborn, daemon, bystander, agent) =
        (number_in(&folder, "polite.pid"), number_in(&folder, "stubborn.pid"), number_in(&folder, "daemon.pid"), number_in(&folder, "bystander.pid"), number_in(&folder, "adapter.pid"));
    victim.left.programs = vec![daemon, bystander];
    victim.left.groups.extend([polite, stubborn, agent]);
    // What the look found under the agent: the two commands' groups, and neither the program that left (it is nobody's child) nor the one in the program's own group.
    let mut looked: Vec<String> = std::fs::read_to_string(folder.join("looked")).expect("the program said what it found").lines().map(str::to_string).collect();
    looked.sort();
    let mut wanted = vec![format!("group {polite}"), format!("group {stubborn}")];
    wanted.sort();
    assert_eq!(looked, wanted, "what the look under the agent found");
    assert!(os_process::is_group_alive(polite) && os_process::is_group_alive(stubborn), "the commands run");
    let began = Instant::now();
    // SAFETY: a signal to the program of this test's own.
    unsafe {
        libc::kill(victim.program.id() as libc::pid_t, libc::SIGTERM);
    }
    let ended = victim.program.wait().expect("the program ends by its handler");
    assert_eq!(ended.code(), Some(128 + libc::SIGTERM), "the handler ends the program with the code of the signal: {ended:?}");
    for (what, group) in [("the command that ends by the request", polite), ("the command that ignores it", stubborn), ("the agent's own group", agent)] {
        assert!(gone_after(group, began, crate::testkit::slack_for(Duration::from_secs(3))).is_some(), "{what} was still running 3 s after the signal");
    }
    assert!(folder.join("polite.heard").exists(), "the command that ends by the request was killed and not asked: it never heard the request");
    assert!(os_process::is_alive(daemon), "the program that had detached itself was ended by the signal");
    assert!(os_process::is_alive(bystander), "the program in the group of the one that was signalled was ended with the commands");
    assert!(os_process::is_group_alive(victim.program.id() as Pid), "the group of the program that was signalled was ended");
    // What is gone has a number that is nobody's: the drop must not signal it.
    victim.left.groups.retain(|group| *group == victim.program.id() as Pid);
}
