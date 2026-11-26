//! What an agent's commands run in, and ending them with its Thread. Some agents run a shell command in a session and a process group of its own, on a
//! pseudo-terminal that they hold (Cursor Agent does): the shell that is started leads a group that is not the agent's, so ending the agent's group, which is
//! all that was ended when a Thread was let go of, when its program ended and when a signal ended it, left the command and what it had started running, with nobody
//! to say so. Such a command is a descendant of the agent by the number of the program that started it for as long as the agent is there, so the tree is read
//! first (`procinfo::child_tree`, as the list of what an agent left running reads it) and the groups under it that are not the agent's own are ended with it:
//! asked to end, and killed when they ignore it.
//!
//! WHAT IS ENDED: a group whose leader is itself under the agent, once, whatever its members are; a program that stands in a group whose leader is not under the
//! agent, by its own number alone. WHAT IS NOT: the agent's own group (it has its own end), the group of this program (it is the pane's, which the pane ends), the
//! system's (0 and 1), and a program that has detached itself (a daemon: once the program that started it is gone it is nobody's descendant, so no look finds it,
//! which is what starting it that way was for). A number is taken to be the program that was seen only while that program began when it did: one that has been given
//! to another program since is not signalled.
//!
//! The handler of a signal cannot read a tree (it may not allocate or take a lock), so `keep` leaves the last look in `KEPT` for it, as `client_terminal` leaves
//! the groups of its own commands, and a thread of `cli` refreshes it. The handler uses it only while the agent that it was made for is the one that runs.

use crate::os_process::{self, Pid};
use crate::procinfo;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::sync::atomic::{AtomicI32, Ordering};

/// How many targets the handler of a signal is left: a look that found more leaves the nearest ones.
#[cfg(unix)]
const MOST_KEPT: usize = 32;

/// The last look at the agent's commands, for the handler of a signal: the number of a group as a negative number, of a program as a positive one, and 0 for a
/// slot with nothing in it. They are the whole process's, so a test never calls the `_from_signal` functions in its own process.
#[cfg(unix)]
static KEPT: [AtomicI32; MOST_KEPT] = [const { AtomicI32::new(0) }; MOST_KEPT];

/// The agent that `KEPT` was looked up under, or 0: a look that was made for an agent that has been let go of since is not the handler's to use.
#[cfg(unix)]
static KEPT_FOR: AtomicI32 = AtomicI32::new(0);

/// A program under the agent, as one look found it: its number, the group it is in, and when it began (whole seconds since 1970).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::acp) struct Seen {
    pub(in crate::acp) pid: Pid,
    pub(in crate::acp) group: Pid,
    pub(in crate::acp) began: u64,
}

/// What is ended of a tree: a group whose leader is itself under the agent, or a program that stands in a group whose leader is not. `began` is when the leader or
/// the program began, which says that its number still names it (a number is given to another program once the one that had it is gone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Group { leader: Pid, began: u64 },
    One { pid: Pid, began: u64 },
}

impl Target {
    /// Whether the number still names what was seen. The leader of a group may have ended and left its group running (what a command started and did not wait
    /// for): its number is the group's for as long as one of the group is left, and is given to no other program.
    fn is_there(self) -> bool {
        match self {
            Target::Group { leader, began } => match procinfo::started_secs(leader) {
                Some(now) => now == began,
                None => os_process::is_group_alive(leader),
            },
            Target::One { pid, began } => procinfo::started_secs(pid) == Some(began),
        }
    }
}

/// What is to be ended of `seen`, the programs under an agent nearest first: each group whose leader is among them once, and each program that stands in a group
/// whose leader is not by its own number. The groups in `never` (the agent's own, this program's own) and the system's are left out with everything in them.
pub(in crate::acp) fn plan(seen: &[Seen], never: &[Pid]) -> Vec<Target> {
    let mut targets = Vec::new();
    for program in seen {
        if program.group <= 1 || never.contains(&program.group) {
            continue;
        }
        let target = match seen.iter().find(|leader| leader.pid == program.group) {
            Some(leader) => Target::Group { leader: leader.pid, began: leader.began },
            None => Target::One { pid: program.pid, began: program.began },
        };
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
    targets
}

/// The group that this program is in: a pane's, which is ended the way that a pane is and never from here. It is asked the way that the groups under the agent are, so
/// where a program is in no group that a number names (`procinfo::group_of` says so on Windows) it is 0, and there is nothing found to leave it out of.
fn this_programs_group() -> Pid {
    Pid::try_from(std::process::id()).ok().and_then(procinfo::group_of).unwrap_or(0)
}

/// What runs under `root` that is to be ended with it, as the system lists it now. Nothing is signalled here: the tree has to be read while `root` is there, for
/// what it started is nobody's child once it is gone, and what is found is asked (`ask`) and ended (`end`) after.
pub(crate) fn look(root: Pid) -> Vec<Target> {
    let seen: Vec<Seen> = procinfo::child_tree(root)
        .into_iter()
        .filter_map(|pid| {
            let pid = Pid::try_from(pid).ok()?;
            Some(Seen { pid, group: procinfo::group_of(pid)?, began: procinfo::started_secs(pid)? })
        })
        .collect();
    plan(&seen, &[root, this_programs_group()])
}

/// Asks what was found to end, as the agent's own group is asked (`SIGTERM`): every program of a group, or a program alone. What is no longer what was seen is left.
pub(crate) fn ask(targets: &[Target]) {
    for target in targets.iter().filter(|target| target.is_there()) {
        let _ = match *target {
            Target::Group { leader, .. } => os_process::terminate_group(leader),
            Target::One { pid, .. } => os_process::terminate(pid),
        };
    }
}

/// Ends what was found with no asking (`SIGKILL`), under the same condition as `ask`.
pub(crate) fn end(targets: &[Target]) {
    for target in targets.iter().filter(|target| target.is_there()) {
        let _ = match *target {
            Target::Group { leader, .. } => os_process::kill_hard_group(leader),
            Target::One { pid, .. } => os_process::kill_hard(pid),
        };
    }
}

/// Asks what was found to end, gives it `grace` to, and ends what is still there: for a program that is on its way out, which has nobody to ask again.
pub(crate) fn end_gently(targets: &[Target], grace: Duration) {
    ask(targets);
    end_by(targets, Instant::now() + grace);
}

/// Waits until `until` for what was found to be gone by itself, and ends what is still there: for the program that hung up on a pane, whose own end asks them
/// (`cli::ended_by`) and takes the time that it takes, which one that ends sooner than `until` is not cut short by.
pub(crate) fn end_by(targets: &[Target], until: Instant) {
    while Instant::now() < until && targets.iter().any(|target| target.is_there()) {
        std::thread::sleep(Duration::from_millis(20));
    }
    end(targets);
}

/// How long the handler of a signal gives the commands that it has asked to end before it kills what is left of them, counted on the clock from the moment that it asked.
#[cfg(unix)]
const GIVEN_NS: u64 = 1_000_000_000;

/// One wait of the handler between two looks at what it asked to end.
#[cfg(unix)]
const LOOK_NS: libc::c_long = 10_000_000;

/// The monotonic clock in nanoseconds: `clock_gettime` is async-signal-safe.
#[cfg(unix)]
fn now_ns() -> u64 {
    let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime writes the one timespec that it is given, and the clock that it is asked for is one that every system has.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
    (now.tv_sec as u64).saturating_mul(1_000_000_000).saturating_add(now.tv_nsec as u64)
}

/// Leaves `targets` for the handler of a signal as the look made for `agent` (0 for none: what was left is taken away). A look that is for another agent than the
/// one before it takes the list away from the handler first (`KEPT_FOR` is 0 while it is written), so that the handler never takes the groups of one agent for
/// another's; one for the same agent is written over the last, so that a handler that comes in the middle of it has a list that is a moment old and never an empty one.
#[cfg(unix)]
pub(in crate::acp) fn keep(agent: Pid, targets: &[Target]) {
    if KEPT_FOR.load(Ordering::Acquire) != agent {
        KEPT_FOR.store(0, Ordering::Release);
    }
    for (at, slot) in KEPT.iter().enumerate() {
        let number = match targets.get(at) {
            Some(Target::Group { leader, .. }) => -*leader,
            Some(Target::One { pid, .. }) => *pid,
            None => 0,
        };
        slot.store(number, Ordering::Release);
    }
    KEPT_FOR.store(agent, Ordering::Release);
}

/// Calls `act` with each number that the last look kept for `agent` and whether it is a group's, and says whether it answered yes for any. It takes no lock and
/// allocates nothing, so a handler of a signal may call it.
#[cfg(unix)]
fn each_kept(agent: Pid, act: impl Fn(Pid, bool) -> bool) -> bool {
    if agent <= 0 || KEPT_FOR.load(Ordering::Acquire) != agent {
        return false;
    }
    let mut any = false;
    for slot in &KEPT {
        let number = slot.load(Ordering::Acquire);
        if number != 0 && act(number.abs(), number < 0) {
            any = true;
        }
    }
    any
}

/// Asks what the last look kept for `agent` to end, from the handler of a signal that ends the program (`cli::ended_by`): as `ask`, but with no look at whether the
/// number still names what was seen, which takes a system call that is not for a handler, and a list that is at most a moment old. It says when it asked, for
/// `end_from_signal`, and 0 when there was nothing to ask.
#[cfg(unix)]
pub(in crate::acp) fn ask_from_signal(agent: Pid) -> u64 {
    let asked = each_kept(agent, |number, group| {
        let _ = if group { os_process::terminate_group(number) } else { os_process::terminate(number) };
        true
    });
    if asked { now_ns().max(1) } else { 0 }
}

/// Ends what the last look kept for `agent` and is still there when the time given since `asked_at` (what `ask_from_signal` said) has gone by, from the handler of a signal.
/// The time is counted from when they were asked and not from when this is called, so that what is asked at the start of the handler and ended at its end has as long
/// as the agent's own group is given, and the handler is no longer than the longer of the two.
#[cfg(unix)]
pub(in crate::acp) fn end_from_signal(agent: Pid, asked_at: u64) {
    if asked_at == 0 {
        return;
    }
    let until = asked_at.saturating_add(GIVEN_NS);
    while now_ns() < until && left_from_signal(agent) {
        let tick = libc::timespec { tv_sec: 0, tv_nsec: LOOK_NS };
        // SAFETY: nanosleep is async-signal-safe, and it may be given no place for the time that was left when a signal broke it off.
        unsafe { libc::nanosleep(&tick, std::ptr::null_mut()) };
    }
    each_kept(agent, |number, group| {
        if alive(number, group) {
            let _ = if group { os_process::kill_hard_group(number) } else { os_process::kill_hard(number) };
        }
        false
    });
}

/// Whether any of what the last look kept for `agent` is still there, from the handler of a signal.
#[cfg(unix)]
fn left_from_signal(agent: Pid) -> bool {
    each_kept(agent, alive)
}

/// Whether the group `number` (when `group`) or the program `number` has a program in it.
#[cfg(unix)]
fn alive(number: Pid, group: bool) -> bool {
    if group { os_process::is_group_alive(number) } else { os_process::is_alive(number) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(pid: Pid, group: Pid) -> Seen {
        Seen { pid, group, began: 1000 + pid as u64 }
    }

    #[test]
    fn a_group_whose_leader_is_under_the_agent_is_one_target_whatever_stands_in_it() {
        // The shell of a command leads its own group (10) and the program that it runs stands in it (11, 12).
        let found = [seen(10, 10), seen(11, 10), seen(12, 10)];
        assert_eq!(plan(&found, &[5, 2]), [Target::Group { leader: 10, began: 1010 }]);
    }

    #[test]
    fn two_commands_in_groups_of_their_own_are_two_targets_nearest_first() {
        let found = [seen(20, 20), seen(30, 30), seen(21, 20), seen(31, 30)];
        assert_eq!(plan(&found, &[5, 2]), [Target::Group { leader: 20, began: 1020 }, Target::Group { leader: 30, began: 1030 }]);
    }

    #[test]
    fn the_agents_own_group_and_the_groups_of_this_program_and_of_the_system_are_never_targets() {
        // 5 is the agent (its group is its number), 2 is the group of this program, and a program that says it is in group 1 or 0 is the system's.
        let found = [seen(6, 5), seen(7, 5), seen(8, 2), seen(9, 1), seen(10, 0)];
        assert!(plan(&found, &[5, 2]).is_empty());
    }

    #[test]
    fn a_program_in_a_group_whose_leader_is_not_under_the_agent_is_ended_by_its_number_and_not_its_group() {
        // The leader of group 40 is not among what was seen: it is another program's (or is gone), and only the programs of the agent that stand in it are ended.
        let found = [seen(41, 40), seen(42, 40)];
        assert_eq!(plan(&found, &[5, 2]), [Target::One { pid: 41, began: 1041 }, Target::One { pid: 42, began: 1042 }]);
    }

    #[test]
    fn a_leader_that_is_met_after_a_program_of_its_group_still_makes_the_group_one_target() {
        // The list is nearest first, and a program of a group may be nearer than its leader.
        let found = [seen(51, 50), seen(50, 50)];
        assert_eq!(plan(&found, &[5, 2]), [Target::Group { leader: 50, began: 1050 }]);
    }

    #[cfg(unix)]
    fn within(what: &str, mut ready: impl FnMut() -> bool) {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while !ready() {
            assert!(Instant::now() < until, "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A `sleep` that a test ends whatever happens to it, in a group of its own when `own_group` says so.
    #[cfg(unix)]
    struct Sleeper(std::process::Child);

    #[cfg(unix)]
    impl Sleeper {
        fn start(seconds: &str, own_group: bool) -> Sleeper {
            use std::os::unix::process::CommandExt;
            let mut command = std::process::Command::new("sleep");
            command.arg(seconds).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            if own_group {
                command.process_group(0);
            }
            Sleeper(command.spawn().expect("sleep starts"))
        }

        fn pid(&self) -> Pid {
            self.0.id() as Pid
        }

        fn ended(&mut self) -> bool {
            self.0.try_wait().expect("it can be waited for").is_some()
        }
    }

    #[cfg(unix)]
    impl Drop for Sleeper {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_number_that_another_program_has_than_the_one_that_was_seen_is_not_signalled_and_the_one_that_was_seen_is() {
        let mut program = Sleeper::start("607", false);
        let began = procinfo::started_secs(program.pid()).expect("the program is there");
        // A look that saw another program under this number: it began a minute before this one did.
        let other = Target::One { pid: program.pid(), began: began - 60 };
        ask(&[other]);
        end(&[other]);
        std::thread::sleep(Duration::from_millis(200));
        assert!(!program.ended(), "the program was signalled by a number that was another program's when it was seen");
        ask(&[Target::One { pid: program.pid(), began }]);
        within("the program that was seen was not asked to end", || program.ended());
    }

    #[cfg(unix)]
    #[test]
    fn a_group_whose_leader_began_at_another_time_is_not_signalled_and_the_one_that_was_seen_is() {
        let mut leader = Sleeper::start("608", true);
        let began = procinfo::started_secs(leader.pid()).expect("the leader is there");
        end(&[Target::Group { leader: leader.pid(), began: began + 60 }]);
        std::thread::sleep(Duration::from_millis(200));
        assert!(!leader.ended(), "the group was ended by a number that was another program's when it was seen");
        end(&[Target::Group { leader: leader.pid(), began }]);
        within("the group that was seen was not ended", || leader.ended());
    }

    /// The group of a shell that has ended and left a program running in it, ended whatever happens to the test.
    #[cfg(unix)]
    struct LeftGroup(Pid);

    #[cfg(unix)]
    impl Drop for LeftGroup {
        fn drop(&mut self) {
            let _ = os_process::kill_hard_group(self.0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_group_that_its_leader_has_left_running_is_still_the_group_that_was_seen() {
        use std::os::unix::process::CommandExt;
        // A shell that leads a group of its own, starts a program in it and ends: the number of the group is the group's for as long as one of it is left.
        let mut shell = std::process::Command::new("sh");
        shell
            .args(["-c", "sleep 609 >/dev/null 2>&1 </dev/null & echo $!"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .process_group(0);
        let mut shell = shell.spawn().expect("sh starts");
        let leader = shell.id() as Pid;
        let _left = LeftGroup(leader);
        let began = procinfo::started_secs(leader).expect("the leader is there");
        let mut said = String::new();
        std::io::Read::read_to_string(shell.stdout.as_mut().expect("its output is piped"), &mut said).expect("it says the number of what it started");
        shell.wait().expect("the leader ends");
        assert!(procinfo::started_secs(leader).is_none(), "the leader is gone");
        assert!(os_process::is_group_alive(leader), "and its group is not");
        ask(&[Target::Group { leader, began }]);
        within("the program that the leader left was not asked to end", || !os_process::is_group_alive(leader));
    }

    #[cfg(unix)]
    #[test]
    fn what_is_left_at_the_time_given_is_ended_then_and_not_before() {
        let mut leader = Sleeper::start("610", true);
        let target = Target::Group { leader: leader.pid(), began: procinfo::started_secs(leader.pid()).expect("the leader is there") };
        let began = Instant::now();
        end_by(&[target], began + Duration::from_millis(400));
        assert!(began.elapsed() >= Duration::from_millis(400), "it was ended before the time given: {:?}", began.elapsed());
        within("what was left at the time given was not ended", || leader.ended());
    }

    #[cfg(unix)]
    #[test]
    fn what_has_ended_by_itself_is_not_waited_for_to_the_time_given() {
        let mut leader = Sleeper::start("611", true);
        let target = Target::Group { leader: leader.pid(), began: procinfo::started_secs(leader.pid()).expect("the leader is there") };
        ask(&[target]);
        within("the program that was asked to end did not", || leader.ended());
        let began = Instant::now();
        end_by(&[target], began + Duration::from_secs(30));
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "what was gone was waited for: {:?}", began.elapsed());
    }
}
