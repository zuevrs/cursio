//! The adapter's group is held to the program that started it (`research117`, b2410, PL1; row b2479): a `cursio acp` that is killed outright (SIGKILL, which
//! nothing of it answers) used to leave what its agent had started running for ever, one child where the adapter ends when its input does and two where it
//! does not. A holder that has joined the group (`os_process::guard_group_gently`) is told by the end of its pipe that the program is gone, asks the group
//! to end, waits a second, and kills what is left. What is proved here: nothing is left in each of the three states of a Thread that the study measured, an
//! adapter that needs half a second to end politely is given it, a group that is let go of (`Agent::retire`) keeps the two seconds that it is given and hears
//! nothing from its holder, and the holder of a warm adapter holds that adapter as much.
//!
//! The program that is killed is this test binary again, for ONE test (`the_program_that_is_killed`), as in `client_terminal_orphan.rs`. Every agent here is
//! a shell script of the test's own, written to a file by a rename: none is a real agent, and no pseudo-terminal is opened. Whatever happens to a test, the
//! groups that it made are ended (`Victim`), so that one that fails leaves nothing running.

use super::*;
use crate::os_process::{self, Pid};
use crate::testkit::scratch::Scratch;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

/// Set in the process that the tests below start, and the folder that it works in.
const KILLED: &str = "CURSIO_TEST_ADAPTER_KILLED";
/// What the program that is killed is holding when it is: `plain`, `turn`, `terminal`, `polite` or `warm`.
const STATE: &str = "CURSIO_TEST_ADAPTER_STATE";
/// The whole path of the test that is the program that is killed, as the test binary is asked for it.
const THE_PROGRAM: &str = "acp::tests::adapter_group::the_program_that_is_killed";

/// An agent that does not end when it is asked to (SIGTERM and SIGHUP are ignored here and by what it starts) and does not look at its input once that
/// ends: the adapter that the study's rows with two left were measured with. It starts a child that sleeps and says its own number and the child's in files;
/// a line that names a prompt makes it start a second child, the command that the turn is running.
const STUBBORN: &str = r#"dir=$1
put() { printf '%s\n' "$2" > "$dir/$1.part" && mv "$dir/$1.part" "$dir/$1"; }
trap '' TERM HUP
( exec sleep 600 ) &
put child.pid $!
put adapter.pid $$
echo ready
while IFS= read -r line; do
  case $line in
    *prompt*) ( exec sleep 601 ) & put tool.pid $! ;;
  esac
done
while :; do sleep 0.05; done
"#;

/// An agent that ends politely when it is asked to, and needs half a second to do it (it saves its own state), and then says that it has. The program that
/// started it is gone when it is asked, and so are the ends of its pipes: a shell that tells of the child that the request ended (the `sleep` it was
/// waiting for) to a pipe that nobody reads is ended by SIGPIPE before it has done anything, so what it says goes nowhere and a broken pipe is ignored.
const POLITE: &str = r#"dir=$1
put() { printf '%s\n' "$2" > "$dir/$1.part" && mv "$dir/$1.part" "$dir/$1"; }
trap 'sleep 0.5; put polite.done 1; exit 0' TERM
trap '' HUP PIPE
put adapter.pid $$
echo ready
exec 2>/dev/null
while :; do sleep 0.05; done
"#;

/// An agent that writes a line for each request to end that it meets and goes on, with a child that ignores the request: what a group is that does not
/// end by itself, and what tells a second request, which is never to come from the holder, from the first.
const COUNTING: &str = r#"dir=$1
put() { printf '%s\n' "$2" > "$dir/$1.part" && mv "$dir/$1.part" "$dir/$1"; }
trap 'echo term >> "$dir/terms"' TERM
trap '' HUP
( trap '' TERM; exec sleep 600 ) &
put child.pid $!
put adapter.pid $$
echo ready
while :; do sleep 0.05; done
"#;

/// An agent that ends when its input does and has nothing else running: the adapter of the study's rows with one left, and what a clean end of a Thread is.
const CLEAN: &str = r#"dir=$1
put() { printf '%s\n' "$2" > "$dir/$1.part" && mv "$dir/$1.part" "$dir/$1"; }
put adapter.pid $$
echo ready
while IFS= read -r line; do :; done
exit 0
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

/// A file in `folder`, written whole by a rename so that nothing reads half of it. A script is staged the same way: a program that is started while it
/// is still being written is refused (`ETXTBSY`), and one that is read by `sh` from the file is read whole.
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

/// The stand-in agent of `script` in `folder`, started as the Thread's agent is, its number and the folder's way to its files.
fn start_stand_in(folder: &Path, script: &str) -> (cli::Agent, mpsc::Receiver<Ev>) {
    let staged = put(folder, "stand-in.sh", script);
    let (tx, rx) = mpsc::channel();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let command = vec!["/bin/sh".to_string(), staged.display().to_string(), folder.display().to_string()];
    let agent = cli::start_agent(&command, folder, &tx, &backlog).expect("the stand-in starts");
    (agent, rx)
}

/// The program that is killed, the groups that it leaves and the folder that it worked in, whatever happens to the test.
struct Victim {
    program: Child,
    groups: Vec<Pid>,
    folder: Scratch,
}

impl Drop for Victim {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
        for group in &self.groups {
            let _ = os_process::kill_hard_group(*group);
        }
        // The socket of a holder that was killed is nobody's.
        if let Ok(socket) = std::fs::read_to_string(self.folder.path().join("socket")) {
            let _ = std::fs::remove_file(socket.trim());
        }
    }
}

/// This test binary started again for `the_program_that_is_killed`, holding what `state` says, and waited for until it has said that all of it is up: its
/// groups are `groups`, the adapter's first.
fn victim(state: &str) -> Victim {
    let folder = Scratch::new("adapter-group");
    folder.create();
    let said = std::fs::File::create(folder.path().join("said")).expect("a file for what it says");
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", THE_PROGRAM, "--nocapture", "--test-threads=1"])
        .env(KILLED, folder.path())
        .env(STATE, state)
        .env("TMPDIR", folder.path())
        .stdin(Stdio::null())
        .stdout(said.try_clone().expect("the file is shared"))
        .stderr(said);
    let program = crate::catalogue::spawn_until(&mut command, Instant::now() + slack()).expect("this test binary starts again");
    let mut victim = Victim { program, groups: Vec::new(), folder };
    let group_file = victim.folder.path().join("group");
    let deadline = Instant::now() + slack();
    while !group_file.exists() {
        if let Ok(Some(ended)) = victim.program.try_wait() {
            let said = std::fs::read_to_string(victim.folder.path().join("said")).unwrap_or_default();
            panic!("{state}: the program that is to be killed ended by itself ({ended:?}): {said}");
        }
        assert!(Instant::now() < deadline, "{state}: the program that is to be killed has not made what it holds");
        std::thread::sleep(Duration::from_millis(20));
    }
    victim.groups.push(number_in(victim.folder.path(), "group"));
    if state == "terminal" {
        let terminal = number_in(victim.folder.path(), "terminal.group");
        victim.groups.push(terminal);
    }
    victim
}

/// Kills the program outright, which nothing of it answers, and says when that began.
fn kill_outright(victim: &mut Victim) -> Instant {
    let began = Instant::now();
    victim.program.kill().expect("it is killed");
    let ended = victim.program.wait().expect("and waited for");
    assert_eq!(os_process::signal_of(&ended), Some(libc::SIGKILL), "{ended:?}");
    began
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

/// How long this test lets the group of a stubborn adapter stand after its program was hung up (b3083): what the longest way of the design that ends it needs, and not what the
/// quiet way takes. The program is given `PROGRAMS_END_WITHIN` to end by itself (its handler ends the group a second after the hang-up by the clock, `acp::cli::ended_by`: it
/// counted a hundred sleeps of 10 ms before, which a busy machine stretched past `PROGRAMS_END_WITHIN`, b4065) and is killed when that is over; a group that is left to the holder of a warm adapter is ended after two waits of `LET_GO_FOR` (`warm.rs`: the adapter is given that long to end by
/// itself, is asked, and is given it again before it is killed). A margin of 2 s is the machine's own time to start and to schedule, and the sum is stretched by the slack of the
/// machine, as every bound of a time is. A bound of 3 s from the hang-up is what the quiet way needs and a loaded machine does not keep to.
fn the_designs_time() -> Duration {
    crate::testkit::slack_for(crate::server::PROGRAMS_END_WITHIN + 2 * crate::acp::warm::LET_GO_FOR + Duration::from_secs(2))
}

/// The program that is killed. Run as a test of its own it does nothing; the tests below start this binary again for it, with `KILLED` set. It holds what
/// `STATE` says, and says the number of the group of its agent (and, for `terminal`, of the command's) in files, `group` last, and then waits for as long as
/// the test that started it takes to kill it. What it holds is kept to the end of the function, so that nothing is let go of before it is killed.
#[test]
fn the_program_that_is_killed() {
    let Some(folder) = std::env::var_os(KILLED).map(PathBuf::from) else {
        return;
    };
    let state = std::env::var(STATE).unwrap_or_default();
    let (mut agent, mut run, mut holder) = (None, None, None);
    if state == "warm" {
        // The program that holds an adapter ready for a Thread (`cursio acp --warm`), on a thread of this one, with an adapter that does not end when it is
        // asked to and does not look at its input.
        let log = folder.join("log");
        let rest = format!(
            "trap '' TERM HUP; ( exec sleep 600 ) & echo $$ > '{adapter}.part'; mv '{adapter}.part' '{adapter}'; while :; do sleep 0.05; done",
            adapter = folder.join("adapter.pid").display()
        );
        let held = super::warm::hold(super::warm::options_for(super::warm::adapter("0", super::warm::ANSWER, &log, &rest)));
        held.ready().expect("the adapter answered");
        within("the adapter says its number", || folder.join("adapter.pid").exists());
        put(&folder, "socket", &held.socket.display().to_string());
        holder = Some(held);
    } else {
        let script = if state == "polite" { POLITE } else { STUBBORN };
        let (started, rx) = start_stand_in(&folder, script);
        within("the stand-in is up", || folder.join("adapter.pid").exists());
        if state == "signalled" {
            // As the loop of `cursio acp` has it once its agent is up: the agent is the one that a signal ends, and a hang-up is met by `ended_by`.
            cli::AGENT.store(started.pid, std::sync::atomic::Ordering::Relaxed);
            for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
                // SAFETY: the handler only calls what is safe in one.
                unsafe {
                    libc::signal(signal, cli::ended_by as *const () as libc::sighandler_t);
                }
            }
        }
        if state == "turn" || state == "terminal" {
            started.to.send(r#"{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{}}"#.to_string()).expect("the stand-in reads");
            within("the turn has started its command", || folder.join("tool.pid").exists());
        }
        if state == "terminal" {
            // A command of the client's terminal, a group of its own that its own holder keeps (`os_process::guard_group`), as well as the agent's group.
            let mut terminal = super::client_terminal::Run::new();
            terminal.make("sh", &["-c", "sleep 602"]);
            let group = terminal.talk.engine.terminal_groups()[0];
            put(&folder, "terminal.group", &group.to_string());
            run = Some(terminal);
        }
        agent = Some((started, rx));
    }
    put(&folder, "group", &number_in(&folder, "adapter.pid").to_string());
    std::thread::sleep(Duration::from_secs(120));
    drop((agent, run, holder));
}

/// Nothing of the adapter is left after the program that started it is killed outright, in each of the three states of a Thread that the study measured
/// (b2410, `research117` rows R1 to R3: one child left where the adapter ends with its input and two where it does not, in a Thread that is quiet, one with
/// a turn at work and one that runs a command of the client's terminal). The adapter here ignores the request to end, so only the holder's kill can end
/// it: it is gone no sooner than the second that the holder waits, and a command of the client's terminal is ended by its own holder as it was.
#[test]
fn nothing_of_an_adapter_is_left_after_the_program_that_started_it_is_killed_outright_in_each_state_of_a_thread() {
    for state in ["plain", "turn", "terminal"] {
        let mut victim = victim(state);
        let adapter = victim.groups[0];
        assert!(os_process::is_group_alive(adapter), "{state}: the adapter runs");
        let began = kill_outright(&mut victim);
        let took = gone_after(adapter, began, crate::testkit::slack_for(Duration::from_secs(3)))
            .unwrap_or_else(|| panic!("{state}: the adapter's group was still running 3 s after the program that started it was killed"));
        assert!(took >= Duration::from_millis(900), "{state}: an adapter that ignores the request to end is not gone before the holder's second is over: {took:?}");
        if let Some(terminal) = victim.groups.get(1) {
            assert!(
                gone_after(*terminal, began, crate::testkit::slack_for(Duration::from_secs(3))).is_some(),
                "{state}: the command of the client's terminal was still running 3 s after the program was killed"
            );
        }
        // They are gone, and their numbers are nobody's: a guard that signals them again would signal whoever is given them next.
        victim.groups.clear();
    }
}

/// What `Server::shutdown` does to a pane whose program is a Thread (b2547, C3 of `fix472`): it hangs the program up, gives it `PROGRAMS_END_WITHIN`, and
/// kills it if it is still there. The program meets the hang-up with `ended_by`, which lets go of the holder of the adapter's group first and then asks the
/// group to end and kills what is left a second later; so a program that is killed before that second is over leaves nobody to kill what ignores the
/// request (the adapter here ignores TERM and HUP, and so does what it started). The person sees what the agent had started still running, with no pane
/// and no window to say so, and the server gone.
#[test]
fn nothing_of_a_stubborn_adapter_is_left_when_the_program_that_was_hung_up_is_given_the_servers_time_and_then_killed() {
    let mut victim = victim("signalled");
    let adapter = victim.groups[0];
    assert!(os_process::is_group_alive(adapter), "the adapter runs");
    let began = Instant::now();
    // SAFETY: a signal to the program of this test's own.
    unsafe {
        libc::kill(victim.program.id() as libc::pid_t, libc::SIGHUP);
    }
    crate::server::wait_for_programs(crate::server::PROGRAMS_END_WITHIN, || victim.program.try_wait().ok().flatten().is_some());
    // What is still there is killed outright, which nothing of it answers.
    let _ = victim.program.kill();
    let _ = victim.program.wait();
    let took = gone_after(adapter, began, the_designs_time());
    eprintln!("b2547: the adapter's group was gone {took:?} after the hang-up, the program was given {:?}", crate::server::PROGRAMS_END_WITHIN);
    assert!(
        took.is_some(),
        "the adapter's group was still running {:?} after its program was hung up and given {:?}: that is more than the design needs",
        the_designs_time(),
        crate::server::PROGRAMS_END_WITHIN
    );
    victim.groups.clear();
}

/// A group that is let go of keeps the two seconds that it is given, and its holder says nothing of its own in them (b2410, `research117` P1.41, the rows
/// N2 and N3 of the clean end): the request to end is made once, here to an agent that does not end by it and a child of it that ignores it, and what is left
/// is ended by the kill that comes 2 s after, not before. A holder that was let go of at once (dropped when `retire` returns) would ask again and kill a
/// second after, which is what the second count and the time would tell.
#[test]
fn a_retired_agent_is_given_its_two_seconds_and_its_holder_says_nothing_of_its_own() {
    let folder = Scratch::new("adapter-group-retire");
    folder.create();
    let (agent, _rx) = start_stand_in(folder.path(), COUNTING);
    let group = agent.pid;
    within("the stand-in is up", || folder.join("adapter.pid").exists() && folder.join("child.pid").exists());
    let began = Instant::now();
    agent.retire();
    let took = gone_after(group, began, crate::testkit::slack_for(Duration::from_secs(6)));
    if took.is_none() {
        let _ = os_process::kill_hard_group(group);
    }
    let took = took.expect("the group was still running 6 s after it was let go of");
    assert!(took >= Duration::from_millis(1900), "the group was ended before its two seconds were over: {took:?}");
    let asked = std::fs::read_to_string(folder.join("terms")).unwrap_or_default();
    assert_eq!(asked.lines().count(), 1, "the agent was asked to end once, by the one that let go of it: {asked:?}");
}

/// An adapter that needs half a second to end politely finishes its end when the program that started it is killed outright (b2410, `research117` rows G2
/// and M4: the holder that kills at once cuts that end, the gentle one asks and waits a second). The marker is what the adapter writes when it has saved.
#[test]
fn an_adapter_that_needs_half_a_second_to_end_politely_finishes_when_its_program_is_killed_outright() {
    let mut victim = victim("polite");
    let adapter = victim.groups[0];
    let began = kill_outright(&mut victim);
    gone_after(adapter, began, crate::testkit::slack_for(Duration::from_secs(3))).expect("the adapter's group was still running 3 s after the program was killed");
    let done = victim.folder.path().join("polite.done");
    assert!(done.exists(), "the adapter was killed before it had ended by the request, which it was given only half of the time that it needs");
    victim.groups.clear();
}

/// The holder of a warm adapter holds that adapter: when the program that holds it is killed outright (`cursio acp --warm`) nothing of it is left (b2410,
/// `research117` rows W3 and W4: one left where the adapter ends with its input and two where it does not).
#[test]
fn nothing_of_a_held_adapter_is_left_after_the_program_that_holds_it_is_killed_outright() {
    let mut victim = victim("warm");
    let adapter = victim.groups[0];
    assert!(os_process::is_group_alive(adapter), "the held adapter runs");
    let began = kill_outright(&mut victim);
    let took = gone_after(adapter, began, crate::testkit::slack_for(Duration::from_secs(3)))
        .expect("the held adapter's group was still running 3 s after the program that holds it was killed");
    assert!(took >= Duration::from_millis(900), "an adapter that ignores the request to end is not gone before the holder's second is over: {took:?}");
    victim.groups.clear();
}

/// The ordinary end of a Thread's agent (the engine lets go of it and asks the group to end, `end_group`) takes milliseconds, as it did before the group had a
/// holder: the holder is let go of when the engine's hold on the agent's input is (`SharedGuard::let_go_at_end`), before the group is asked after. One that
/// was not would be found in the group for as long as it stood, and the end would wait for the whole of what it is given for an agent that does not end
/// (b2410, `research117` P1.41: 2004 to 2006 ms and a kill for a group that was not let go of, 0 to 6 ms for one that was).
#[test]
fn the_ordinary_end_of_an_agent_that_ends_with_its_input_takes_milliseconds_and_waits_for_no_holder() {
    let folder = Scratch::new("adapter-group-clean");
    folder.create();
    let (agent, rx) = start_stand_in(folder.path(), CLEAN);
    within("the stand-in is up", || folder.join("adapter.pid").exists());
    let cli::Agent { pid, to, .. } = agent;
    let began = Instant::now();
    drop(to);
    cli::end_group(pid, &rx);
    let took = began.elapsed();
    let alive = os_process::is_group_alive(pid);
    if alive {
        let _ = os_process::kill_hard_group(pid);
    }
    assert!(!alive, "the group was still there after its end");
    assert!(
        took < crate::testkit::slack_below(Duration::from_millis(800), Duration::from_millis(2500)),
        "the end of an agent that ends with its input waited for a holder that nothing had let go of: {took:?}"
    );
}

/// The holder is a member of the agent's group, and it is not one of what the agent left running: what a person is told runs under the agent, and what keeps
/// the computer awake, is without it (`running::scan`, which reads the group's members). The holder is found by its words (`os_process::is_holder`), which
/// are those of a real holder here, so a change of the words that it is started with is caught by this.
#[test]
fn the_holder_of_an_adapters_group_is_not_listed_among_what_the_agent_left_running() {
    let folder = Scratch::new("adapter-group-listed");
    folder.create();
    let (agent, _rx) = start_stand_in(folder.path(), COUNTING);
    let group = agent.pid;
    within("the stand-in is up", || folder.join("adapter.pid").exists() && folder.join("child.pid").exists());
    let holders: Vec<Pid> = crate::procinfo::group_members(group)
        .into_iter()
        .filter(|member| crate::procinfo::process_args(*member).is_some_and(|args| os_process::is_holder(&args)))
        .collect();
    let seen: Vec<Pid> = crate::running::scan(group).into_iter().map(|seen| seen.pid).collect();
    let _ = os_process::kill_hard_group(group);
    assert_eq!(holders.len(), 1, "the group has one holder in it: {holders:?}");
    assert!(!seen.contains(&holders[0]), "the holder was listed among what the agent runs: {seen:?}");
    assert!(!seen.is_empty(), "what the agent started is listed: the sleeping child of the stand-in");
}

/// What the handler of a signal does about the holder (`os_process::stand_down_from_signal`, which `ended_by` calls first): the holder is gone when it returns,
/// and the agent was asked nothing by it and still runs, so the handler's own request to end is the one that is made, once, and its own polls find the group
/// empty when the agent has ended (b2410, `research117` P1.41: stood down in the handler as in `retire`).
#[test]
fn the_handler_of_a_signal_lets_go_of_the_holder_without_asking_the_group_to_end() {
    let folder = Scratch::new("adapter-group-signal");
    folder.create();
    let (agent, _rx) = start_stand_in(folder.path(), COUNTING);
    let group = agent.pid;
    within("the stand-in is up", || folder.join("adapter.pid").exists() && folder.join("child.pid").exists());
    let holder_in = |group: Pid| {
        crate::procinfo::group_members(group)
            .into_iter()
            .any(|member| crate::procinfo::process_args(member).is_some_and(|args| os_process::is_holder(&args)))
    };
    let before = holder_in(group);
    os_process::stand_down_from_signal(group);
    let after = holder_in(group);
    // What stands down the holder again (the end of the writing, here when the agent is dropped) finds nothing to do, and says nothing to the group.
    drop(agent);
    std::thread::sleep(Duration::from_millis(200));
    let running = os_process::is_group_alive(group);
    let asked = std::fs::read_to_string(folder.join("terms")).unwrap_or_default();
    let _ = os_process::kill_hard_group(group);
    assert!(before, "the group has a holder in it");
    assert!(!after, "the holder was still in the group after the handler let go of it");
    assert!(running, "the agent was ended by the handler's letting go of the holder");
    assert!(asked.is_empty(), "the agent was asked to end by the holder or by the letting go of it: {asked:?}");
}
