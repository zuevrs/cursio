//! What runs under the agent's program, looked at when a turn begins and again when a Stop of that turn is over, and what is ended then (`build230`,
//! items 1 and 2 of the order that a Stop ends the command it started).
//!
//! The engine never touches the system, so it does not call this: it says `Out::TurnBegins` and the program of the pane (`acp/cli.rs`) takes the
//! `snapshot`; later it says `Out::EndCommands` and the program asks `new_since` which processes the turn added, and `end_new_since` ends the commands
//! among them and what those started: asked to end (SIGTERM on a Unix), and killed 3 s later (SIGKILL; `TerminateProcess` on Windows, `END_TIMES`).
//! Never a process of the snapshot, never one outside the tree.
//!
//! A command of the turn is a shell, or a program that an agent runs with no shell above it (Codex starts a single program as it is). What tells that program
//! from a helper that the agent started for itself is its terminal: a command runs on none or on a pty of its own, and a helper keeps the terminal of the process
//! that started it. So a new process on a terminal that is not its parent's is a command too (`New::other_tty`). A Windows console is no terminal that one
//! program has and another has not, so nothing there is told apart so and what a Windows look ends is what it was.
//!
//! Only NUMBERS (the number of a terminal too), SECONDS and the NAME of a program (`zsh`, `sleep`, `node`) are read, kept or compared. A command line holds what a
//! person typed (a key, a token, a path), so it is never read here, never kept and never printed; the name of a program is what the system calls the file that runs.
//!
//! A process is named by its number AND the second it began: a number is given to another program once the first ends, so a process of the snapshot
//! is the same one only if both are the same. The walk is bounded (`MOST`, `DEEP`, and the system's own cut of a long list of children): a snapshot
//! that was cut is one that cannot say what was NOT there, so nothing is called new from it, and a stop that cannot tell ends nothing.
//!
//! What runs under a program is asked of the system its own way: a Unix is asked for the children of each process (`procinfo::children_of`), and Windows
//! is given the list of every program that runs, once for a whole walk (`procinfo::program_list`), in which each program says which one started it.
//! The numbers, the seconds and the names are the same on both, and so is everything below the walk.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// A process, named so that it is the same one only if both parts are: its number and the second it began.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::acp) struct Proc {
    pub pid: i32,
    pub began: u64,
}

/// Everything that ran under the agent's program at one moment: the agent's own process, and what it had started, near and far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::acp) struct Snapshot {
    /// The agent's own program, as it was named then.
    root: Proc,
    /// What ran under it.
    under: BTreeSet<Proc>,
    /// The walk met a bound, so what is not listed may have been there all the time.
    cut: bool,
}

impl Snapshot {
    /// The agent's own program: what a later look must find to be looking at the same agent.
    #[cfg(any(test, test_support))]
    pub(in crate::acp) fn root(&self) -> Proc {
        self.root
    }

    /// How many processes were under the agent.
    #[cfg(any(test, test_support))]
    pub(in crate::acp) fn len(&self) -> usize {
        self.under.len()
    }
}

/// A process that is under the agent now and was not when the snapshot was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::acp) struct New {
    pub proc: Proc,
    /// The process that started it: the agent's own program, or another process of its tree.
    pub parent: i32,
    /// Its program is a shell of the ones that a command runs in (`ENDED_SHELLS`).
    pub shell: bool,
    /// It is on a terminal that is not its parent's: on none while its parent is on one (a session of its own), or on a pty of its own, which is how an agent
    /// runs a command. A helper that the agent started for itself keeps its parent's terminal, and two that are on none are the same. Not said of a process
    /// or a parent that could not be read: a look that cannot tell does not call a helper a command.
    pub other_tty: bool,
}

/// How many processes one walk looks through: far more than a person is shown of a pane (`procinfo::child_tree`), and still a bound, so that a tree
/// that is made of a ring, or of a program that starts itself, is not walked for ever.
const MOST: usize = 4096;

/// How many generations one walk goes down.
const DEEP: usize = 64;

/// The programs that a command of an agent is run in. A program of another name is not a shell, whatever it does. (`bash` and `sh` are the shells of Git for
/// Windows too, which some agents run their commands in there.)
const ENDED_SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "fish"];

/// The programs that a command of an agent is run in on Windows besides those: the command interpreter and the two PowerShells.
#[cfg(windows)]
const ENDED_SHELLS_OF_WINDOWS: [&str; 3] = ["cmd", "powershell", "pwsh"];

/// Whether the name of a program is one of the shells that a command is run in (a login shell's name may begin with a dash). Windows does not tell the case
/// of the name of a file apart (`PowerShell.exe` and `powershell.exe` are the one file), so a name there is compared as that.
fn is_command_shell(name: &str) -> bool {
    let name = name.trim_start_matches('-');
    #[cfg(windows)]
    {
        ENDED_SHELLS.iter().chain(&ENDED_SHELLS_OF_WINDOWS).any(|shell| shell.eq_ignore_ascii_case(name))
    }
    #[cfg(not(windows))]
    {
        ENDED_SHELLS.contains(&name)
    }
}

/// What a walk asks of the system. A test gives it a tree of its own.
pub(in crate::acp) trait System {
    /// The processes that `pid` started and that run now, and whether that list may have been cut short by the system.
    fn children(&self, pid: i32) -> (Vec<i32>, bool);
    /// The second the process began, none for a process that is gone.
    fn began(&self, pid: i32) -> Option<u64>;
    /// The name of the program that the process runs, none for a process that is gone.
    fn comm(&self, pid: i32) -> Option<String>;
    /// The terminal that the process has as its own (`procinfo::tty_of`), a number to be compared with another's: none for a process that has none, as the
    /// command of an agent has, and for one that is gone.
    fn tty(&self, pid: i32) -> Option<u64>;
}

/// The system that this computer is, as it is at the moment of the look.
#[cfg(unix)]
struct Here;

#[cfg(unix)]
impl Here {
    fn now() -> Here {
        Here
    }
}

#[cfg(unix)]
impl System for Here {
    fn children(&self, pid: i32) -> (Vec<i32>, bool) {
        let children = crate::procinfo::children_of(pid);
        // `==` and not `>=`: off the Mac the cap is `usize::MAX`, which clippy denies as the right side of `>=` (`absurd_extreme_comparisons`),
        // and the list never holds more than the cap, so the two read the same where it is a real number.
        let cut = children.len() == crate::procinfo::CHILDREN_LISTED_AT_MOST;
        (children, cut)
    }

    fn began(&self, pid: i32) -> Option<u64> {
        crate::procinfo::started_secs(pid)
    }

    fn comm(&self, pid: i32) -> Option<String> {
        crate::procinfo::comm_of(pid)
    }

    fn tty(&self, pid: i32) -> Option<u64> {
        crate::procinfo::tty_of(pid)
    }
}

/// The system that this computer is, as it is at the moment of the look: Windows is not asked for the children of one program at a time, it gives the list of
/// every program that runs, and that list is taken ONCE for a whole look, so that a walk reads one moment (and takes a few milliseconds, as it is made on the
/// engine's own thread when a turn begins).
#[cfg(windows)]
struct Here {
    /// Each program that ran when the list was taken: its number, the number of the program that started it, and its name as a person says it.
    listed: Vec<(u32, u32, String)>,
}

#[cfg(windows)]
impl Here {
    fn now() -> Here {
        Here { listed: crate::procinfo::program_list() }
    }
}

#[cfg(windows)]
impl System for Here {
    /// The programs that the list says `pid` started. A program that has ended is listed under the number of the one that started it for as long as the system
    /// keeps it, which the walk answers by when each began. A list that could not be had is empty, and says that it may be cut: it cannot say what was not there.
    fn children(&self, pid: i32) -> (Vec<i32>, bool) {
        let Ok(parent) = u32::try_from(pid) else { return (Vec::new(), true) };
        let children =
            self.listed.iter().filter(|(child, above, _)| *above == parent && *child != parent).filter_map(|(child, ..)| i32::try_from(*child).ok()).collect();
        (children, self.listed.is_empty())
    }

    fn began(&self, pid: i32) -> Option<u64> {
        crate::procinfo::started_secs(pid)
    }

    /// The name from the list of this look (every program that a walk met is in it). A program that is not in it began after the list was taken, and is asked
    /// of the system now, as a Unix is asked for every one.
    fn comm(&self, pid: i32) -> Option<String> {
        let number = u32::try_from(pid).ok()?;
        match self.listed.iter().find(|(listed, ..)| *listed == number) {
            Some((_, _, name)) => Some(name.clone()),
            None => crate::procinfo::comm_of(pid),
        }
    }

    /// A Windows console is no terminal that one program has and another has not: none for every program (`procinfo::tty_of`).
    fn tty(&self, pid: i32) -> Option<u64> {
        crate::procinfo::tty_of(pid)
    }
}

/// What a walk found: the root, each process under it with the process that started it (nearest first), and whether a bound cut it short.
struct Walked {
    root: Proc,
    found: Vec<(Proc, i32)>,
    cut: bool,
}

/// Walks the tree under `root` as `system` tells it: none when the process is gone. A process is met once, and one that says it was started by a
/// process that began AFTER it is not taken (its number was given to another program between two questions).
fn walk(system: &impl System, root: i32) -> Option<Walked> {
    if root <= 0 {
        return None;
    }
    let root = Proc { pid: root, began: system.began(root)? };
    let mut seen = BTreeSet::from([root.pid]);
    let mut found: Vec<(Proc, i32)> = Vec::new();
    let mut generation = vec![root];
    let mut cut = false;
    for depth in 0..DEEP {
        let mut next = Vec::new();
        for parent in &generation {
            let (children, listed_short) = system.children(parent.pid);
            cut |= listed_short;
            for pid in children {
                if pid <= 0 || seen.contains(&pid) {
                    continue;
                }
                let Some(began) = system.began(pid) else { continue };
                if began < parent.began {
                    continue;
                }
                if found.len() >= MOST {
                    cut = true;
                    continue;
                }
                seen.insert(pid);
                let proc = Proc { pid, began };
                found.push((proc, parent.pid));
                next.push(proc);
            }
        }
        if next.is_empty() {
            break;
        }
        if depth + 1 == DEEP {
            cut = true;
        }
        generation = next;
    }
    Some(Walked { root, found, cut })
}

/// The snapshot of what runs under `root` by `system`: none when `root` is gone.
pub(in crate::acp) fn snapshot_in(system: &impl System, root: i32) -> Option<Snapshot> {
    let walked = walk(system, root)?;
    Some(Snapshot { root: walked.root, under: walked.found.into_iter().map(|(proc, _)| proc).collect(), cut: walked.cut })
}

/// What is under the agent now that the snapshot did not have, by `system`, nearest first. Nothing when the agent's own program is not the one that
/// was seen (it ended, or its number went to another program), when the snapshot was cut, or when this look was: a stop that cannot say which
/// processes are new says none.
pub(in crate::acp) fn new_in(system: &impl System, snapshot: &Snapshot) -> Vec<New> {
    if snapshot.cut {
        return Vec::new();
    }
    let Some(now) = walk(system, snapshot.root.pid) else { return Vec::new() };
    if now.root != snapshot.root || now.cut {
        return Vec::new();
    }
    now.found
        .into_iter()
        .filter(|(proc, _)| !snapshot.under.contains(proc))
        .map(|(proc, parent)| {
            let name = system.comm(proc.pid);
            // A name is what says that a process is still there: a process, or its parent, that went since the walk has no terminal to compare, and is not called a command for it.
            let other_tty = name.is_some() && system.comm(parent).is_some() && system.tty(proc.pid) != system.tty(parent);
            New { proc, parent, shell: name.as_deref().is_some_and(is_command_shell), other_tty }
        })
        .collect()
}

/// Records what runs under the agent's program `pid`. An error where this cannot be done: a process that is gone (`NotFound`).
pub(in crate::acp) fn snapshot(pid: i32) -> std::io::Result<Snapshot> {
    snapshot_in(&Here::now(), pid).ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
}

/// What is under the agent now that `snapshot` did not have (`new_in`).
pub(in crate::acp) fn new_since(snapshot: &Snapshot) -> Vec<New> {
    new_in(&Here::now(), snapshot)
}

// ---- the end

/// What the end waits between its two signals.
#[derive(Clone, Copy, Debug)]
pub(in crate::acp) struct Times {
    /// How long a process that was asked to end is given before it is killed.
    pub kill_after: Duration,
}

/// The times of a Stop: asked to end, and killed 3 s later if it is still there.
pub(in crate::acp) const END_TIMES: Times = Times { kill_after: Duration::from_secs(3) };

/// How often the end looks at whether what it asked to end is gone.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// What a Stop of the person's ends of what is `new`: each command of the turn, which is a shell or a program on a terminal that is not its parent's (an
/// agent that runs a single program, with no shell above it), and each process that has one of these above it (what that started). A new process that has
/// no command above it (a helper that the turn started for itself, such as a server of the agent's tools, which keeps the terminal it was given) is left to
/// go on, whatever else is new.
pub(in crate::acp) fn to_end(new: &[New]) -> Vec<Proc> {
    let by_pid: BTreeMap<i32, &New> = new.iter().map(|new| (new.proc.pid, new)).collect();
    new.iter().filter(|each| is_under_a_command(each, &by_pid)).map(|each| each.proc).collect()
}

/// Whether the process is a command of the turn (a shell, or on a terminal that is not its parent's), or has one above it among the new processes.
fn is_under_a_command(each: &New, by_pid: &BTreeMap<i32, &New>) -> bool {
    let mut at = Some(each);
    // The tree is no ring (a process is met once, `walk`), and the bound says that without trusting it.
    for _ in 0..=by_pid.len() {
        let Some(here) = at else { return false };
        if here.shell || here.other_tty {
            return true;
        }
        at = by_pid.get(&here.parent).copied();
    }
    false
}

/// Whether the process is still the one that was seen and still runs: the same number, and it began the same second (a number given to another program
/// is not it), and it has not ended with its end still to be taken by its parent (a Unix zombie; on Windows a program that ended and is held open by the one
/// that started it).
fn is_there(proc: &Proc) -> bool {
    crate::procinfo::started_secs(proc.pid) == Some(proc.began) && !crate::procinfo::is_zombie(proc.pid)
}

/// Asks each of `procs` to end (`hard` kills it), the processes that are not the ones that were seen being left alone (`running::end`). A signal that
/// cannot be sent is the end of nothing here: the process is looked at again before the kill.
fn signal(procs: &[Proc], hard: bool) {
    for proc in procs {
        let _ = crate::running::end(&crate::running::Do { pid: proc.pid, started: proc.began, hard, also: Vec::new() });
    }
}

/// The end of what the turn started: every NEW process that is a command (a shell, or a program on a terminal that is not its parent's), and all that is
/// under such a command, is asked to end at once (SIGTERM), and what is still there `times.kill_after` later is killed (SIGKILL), with what the commands
/// of the turn started in the meantime (a loop's next round).
/// Nothing that was under the agent when `before` was made, and nothing outside the agent's tree, is touched; a record that is cut, or of an agent that
/// is gone, ends nothing. It waits, so it is run from a thread of its own. Returns how many processes it asked to end.
pub(in crate::acp) fn end_new_since(before: &Snapshot, times: Times) -> usize {
    let asked = to_end(&new_since(before));
    if asked.is_empty() {
        return 0;
    }
    signal(&asked, false);
    let until = Instant::now() + times.kill_after;
    while Instant::now() < until && asked.iter().any(is_there) {
        std::thread::sleep(LOOK_EVERY);
    }
    let mut left: Vec<Proc> = asked.iter().filter(|proc| is_there(proc)).copied().collect();
    for proc in to_end(&new_since(before)) {
        if !left.contains(&proc) {
            left.push(proc);
        }
    }
    signal(&left, true);
    asked.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A tree of programs that a test makes up: each process with the one that started it, the second it began and its name.
    #[derive(Default)]
    struct Made {
        rows: BTreeMap<i32, (i32, u64, &'static str)>,
        /// A process whose list of children is said to be cut short.
        short: BTreeSet<i32>,
        /// The terminal of each process that is on one: a process that is not here is on none.
        ttys: BTreeMap<i32, u64>,
        /// A process that the walk met and that is gone by the time its name is asked.
        gone: BTreeSet<i32>,
    }

    impl Made {
        fn with(rows: &[(i32, i32, u64, &'static str)]) -> Made {
            Made { rows: rows.iter().map(|&(pid, parent, began, name)| (pid, (parent, began, name))).collect(), ..Made::default() }
        }

        /// The processes `pids` are on the terminal `tty`.
        fn on(mut self, tty: u64, pids: &[i32]) -> Made {
            self.ttys.extend(pids.iter().map(|&pid| (pid, tty)));
            self
        }
    }

    impl System for Made {
        fn children(&self, pid: i32) -> (Vec<i32>, bool) {
            let mut kids: Vec<i32> = self.rows.iter().filter(|(_, (parent, _, _))| *parent == pid).map(|(child, _)| *child).collect();
            kids.sort_unstable();
            (kids, self.short.contains(&pid))
        }

        fn began(&self, pid: i32) -> Option<u64> {
            self.rows.get(&pid).map(|(_, began, _)| *began)
        }

        fn comm(&self, pid: i32) -> Option<String> {
            if self.gone.contains(&pid) {
                return None;
            }
            self.rows.get(&pid).map(|(_, _, name)| name.to_string())
        }

        fn tty(&self, pid: i32) -> Option<u64> {
            self.ttys.get(&pid).copied()
        }
    }

    /// The numbers of what a Stop of the person's ends, of what is under the agent in `made` and was not when `taken` was made.
    fn ended_by_a_stop(made: &Made, taken: &Snapshot) -> Vec<i32> {
        to_end(&new_in(made, taken)).iter().map(|proc| proc.pid).collect()
    }

    #[test]
    fn what_a_walk_meets_is_a_process_once_nearest_first_and_a_number_that_was_given_again_is_not_under_its_parent() {
        // 10 is the agent; 11 a helper; 12 a shell of the turn; 13 what the shell started; 14 says it was started by 12 but began before it did (its number
        // was given to another program); 15 started by 13.
        let made = Made::with(&[(10, 1, 100, "node"), (11, 10, 100, "mcp"), (12, 10, 105, "zsh"), (13, 12, 106, "sleep"), (14, 12, 90, "sleep"), (15, 13, 107, "cat")]);
        let walked = walk(&made, 10).expect("the agent is there");
        assert_eq!(walked.root, Proc { pid: 10, began: 100 });
        assert_eq!(walked.found.iter().map(|(proc, parent)| (proc.pid, *parent)).collect::<Vec<_>>(), [(11, 10), (12, 10), (13, 12), (15, 13)]);
        assert!(!walked.cut);
        assert!(walk(&made, 99).is_none(), "a process that is not there has no tree");
        assert!(walk(&made, 0).is_none() && walk(&made, -1).is_none(), "a number that is no process (zero is the caller's own group to kill) is refused");
    }

    #[test]
    fn a_list_that_the_system_cut_short_or_a_bound_that_was_met_says_that_the_walk_was_cut() {
        let mut made = Made::with(&[(10, 1, 100, "node"), (11, 10, 100, "zsh")]);
        made.short.insert(10);
        assert!(walk(&made, 10).expect("there").cut, "a list that may be short is not trusted");
        // A chain of processes deeper than DEEP is cut at DEEP.
        let rows: Vec<(i32, i32, u64, &'static str)> = (0..DEEP as i32 + 5).map(|n| (10 + n, if n == 0 { 1 } else { 9 + n }, 100, "sh")).collect();
        assert!(walk(&Made::with(&rows), 10).expect("there").cut, "a tree that goes deeper than the bound is cut");
    }

    #[test]
    fn a_snapshot_that_was_cut_or_of_another_agent_calls_nothing_new() {
        let before = Made::with(&[(10, 1, 100, "node"), (11, 10, 100, "mcp")]);
        let taken = snapshot_in(&before, 10).expect("the agent is there");
        assert_eq!((taken.root(), taken.len()), (Proc { pid: 10, began: 100 }, 1));
        let after = Made::with(&[(10, 1, 100, "node"), (11, 10, 100, "mcp"), (12, 10, 130, "zsh"), (13, 12, 131, "sleep")]);
        let new: Vec<(i32, i32, bool)> = new_in(&after, &taken).iter().map(|n| (n.proc.pid, n.parent, n.shell)).collect();
        assert_eq!(new, [(12, 10, true), (13, 12, false)], "the helper that was there is not new; a shell and what it started are");
        // The agent's number was given to another program: this is not the agent that was seen.
        let other = Made::with(&[(10, 1, 500, "node"), (12, 10, 501, "zsh")]);
        assert!(new_in(&other, &taken).is_empty());
        // The agent is gone.
        assert!(new_in(&Made::default(), &taken).is_empty());
        // A snapshot that was cut cannot say what was not there.
        let mut cut = taken.clone();
        cut.cut = true;
        assert!(new_in(&after, &cut).is_empty());
    }

    #[test]
    fn what_a_stop_ends_is_each_shell_of_the_turn_and_all_under_it_and_not_a_helper_that_is_no_shell() {
        // 10 is the agent and 11 its helper from before the turn. The turn started a shell (12) with a `sleep` (13) and what the `sleep` started (14);
        // a helper of its own (15, no shell) with a program (16) that it started; and a shell (17) that this helper started, with a `sleep` (18).
        let before = Made::with(&[(10, 1, 100, "node"), (11, 10, 100, "mcp")]);
        let taken = snapshot_in(&before, 10).expect("the agent is there");
        let after = Made::with(&[
            (10, 1, 100, "node"),
            (11, 10, 100, "mcp"),
            (12, 10, 130, "zsh"),
            (13, 12, 131, "sleep"),
            (14, 13, 131, "cat"),
            (15, 10, 132, "node"),
            (16, 15, 133, "git"),
            (17, 15, 134, "bash"),
            (18, 17, 135, "sleep"),
        ]);
        let ended: Vec<i32> = to_end(&new_in(&after, &taken)).iter().map(|proc| proc.pid).collect();
        assert_eq!(ended, [12, 13, 17, 14, 18], "the shells of the turn and all that is under them, a generation at a time; not the helper, its git, or the helper of before");
        assert!(to_end(&[]).is_empty());
    }

    /// Codex 0.167 runs a command that is one program, with no shell above it (`python3 script.py`), so nothing under its adapter was a shell and a Stop ended
    /// nothing (seen live: the command ran on 15 s after it). The tree, by names: `node` (the adapter) > `cursio` > `codex` > { `codex-code-mode-host`, `Python` }.
    /// The helper is on the terminal of `codex`, as a helper that an agent starts for itself is, and the command has none (a session of its own).
    #[test]
    fn a_command_with_no_shell_above_it_is_ended_because_its_terminal_is_not_its_parents_and_a_helper_on_its_parents_terminal_stays() {
        const PANE: u64 = 0x0400_0011;
        const OWN_PTY: u64 = 0x0400_0022;
        // 10 is the adapter, 11 `cursio` and 12 `codex`: on the pane's terminal and there before the turn, with a `Python` (17) that the agent had run and that has none.
        let before = [(10, 1, 100, "node"), (11, 10, 100, "cursio"), (12, 11, 100, "codex"), (17, 12, 100, "Python")];
        let taken = snapshot_in(&Made::with(&before).on(PANE, &[10, 11, 12]), 10).expect("the agent is there");
        // The turn started the helper (13, the terminal of its parent) with what that started (16, the same), and the command (14, none) with what that started (15, none).
        let rows = [before[0], before[1], before[2], before[3], (13, 12, 130, "codex-code-mode-host"), (14, 12, 131, "Python"), (15, 14, 132, "sleep"), (16, 13, 133, "git")];
        let after = || Made::with(&rows).on(PANE, &[10, 11, 12, 13, 16]);
        assert_eq!(ended_by_a_stop(&after(), &taken), [14, 15], "the command and what it started; not the helper, what it started, or the `Python` of before the turn");

        // A command on a pty of its own is on another terminal than its parent's too, and what it started has that pty and goes with it.
        assert_eq!(ended_by_a_stop(&after().on(OWN_PTY, &[14, 15]), &taken), [14, 15], "a pty of its own");
        // Where the agent has no terminal itself (a launcher with none), a pty of its own is still another, and the helper on none, as its parent is, stays.
        assert_eq!(ended_by_a_stop(&Made::with(&rows).on(OWN_PTY, &[14, 15]), &taken), [14, 15], "the agent on none");
        // Nobody on a terminal (every program of a Windows console is on none): no program is told apart by it, and one with no shell above it is a helper.
        assert!(ended_by_a_stop(&Made::with(&rows), &taken).is_empty(), "no terminal anywhere");

        // The old cases stand. A shell above the command: it and what it started are ended whatever their terminal, and the helper still stays.
        let mut shell_rows = rows;
        shell_rows[5] = (14, 12, 131, "zsh");
        assert_eq!(ended_by_a_stop(&Made::with(&shell_rows).on(PANE, &[10, 11, 12, 13, 14, 15, 16]), &taken), [14, 15], "a shell above");
        // A look that was cut ends nothing: a snapshot that was cut, and a list of children that the system cut short.
        let mut cut = taken.clone();
        cut.cut = true;
        assert!(ended_by_a_stop(&after(), &cut).is_empty(), "a snapshot that was cut");
        let mut short = after();
        short.short.insert(12);
        assert!(ended_by_a_stop(&short, &taken).is_empty(), "a walk that was cut");
        // A process that is gone when its name is asked, or whose parent is, has no terminal to compare: a look that cannot read it calls nothing a command.
        for gone in [14, 12] {
            let mut made = after();
            made.gone.insert(gone);
            assert!(ended_by_a_stop(&made, &taken).is_empty(), "{gone} is gone");
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn only_the_programs_that_run_a_command_are_shells() {
        for name in ["sh", "bash", "zsh", "dash", "fish", "-zsh", "-bash"] {
            assert!(is_command_shell(name), "{name}");
        }
        for name in ["", "node", "login", "ksh", "python3", "sleep", "claude", "codex", "zshrc", "bashful", "Bash"] {
            assert!(!is_command_shell(name), "{name}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn only_the_programs_that_run_a_command_are_shells_and_the_name_of_a_file_has_no_case_on_windows() {
        for name in ["sh", "bash", "zsh", "dash", "fish", "-zsh", "-bash", "cmd", "powershell", "pwsh", "CMD", "PowerShell", "Bash", "PWSH", "-pwsh"] {
            assert!(is_command_shell(name), "{name}");
        }
        for name in ["", "node", "login", "ksh", "python3", "ping", "claude", "codex", "zshrc", "bashful", "cmdkey", "cmder", "powershell_ise", "pwsh7", "conhost"] {
            assert!(!is_command_shell(name), "{name}");
        }
    }

    /// The list of the programs that this computer runs is read once for a walk, and the walk of a real tree finds it as the system has it: a shell (the root), the
    /// shell that it started and the `ping` under that, each met once, nearest first, with the name that a person says and the second it began.
    #[cfg(windows)]
    #[test]
    fn a_real_tree_is_walked_by_the_list_of_the_programs_nearest_first_with_the_names_a_person_says() {
        use crate::os_process::{kill_hard_group, own_group};
        use std::process::{Command, Stdio};
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "cmd /d /c ping -n 30 127.0.0.1 > nul"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut shell = own_group(&mut command).spawn().expect("cmd starts");
        let root = shell.id() as i32;
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
        let walked = loop {
            let here = Here::now();
            let walked = walk(&here, root).expect("the shell is there");
            let named = |name: &str| walked.found.iter().any(|(proc, _)| here.comm(proc.pid).as_deref() == Some(name));
            if (named("cmd") && named("ping")) || Instant::now() > until {
                break (here, walked);
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let (here, walked) = walked;
        let named = |name: &str| walked.found.iter().find(|(proc, _)| here.comm(proc.pid).as_deref() == Some(name)).copied();
        let inner = named("cmd");
        let ping = named("ping");
        let snapshot = snapshot_in(&here, root).map(|snapshot| (snapshot.root(), snapshot.len()));
        let ended = kill_hard_group(root);
        let _ = shell.kill();
        let _ = shell.wait();

        let (inner, ping) = (inner.expect("the shell under the shell is found"), ping.expect("the ping under it is found"));
        assert_eq!(walked.root.pid, root);
        assert_eq!((inner.1, ping.1), (root, inner.0.pid), "each is under the one that started it");
        assert!(walked.found.iter().position(|(proc, _)| *proc == inner.0) < walked.found.iter().position(|(proc, _)| *proc == ping.0), "nearest first");
        assert!(!walked.cut, "a list that was had is not cut");
        assert_eq!(here.comm(root).as_deref(), Some("cmd"));
        assert!(inner.0.began >= walked.root.began && ping.0.began >= inner.0.began, "a program began no earlier than the one that started it");
        assert_eq!(snapshot.map(|(taken, under)| (taken, under >= 2)), Some((walked.root, true)));
        assert!(ended.is_ok(), "{ended:?}");
        // A number that is no program: nothing to walk, and no name.
        assert!(walk(&here, 0x7fff_fffc).is_none() && here.comm(0x7fff_fffc).is_none() && here.comm(-1).is_none());
        assert_eq!(here.children(-1), (Vec::new(), true), "a number that is no program's cannot be listed");
    }

    /// A program that began after the list of a look was taken is not in it, and its name is asked of the system now.
    #[cfg(windows)]
    #[test]
    fn a_program_that_began_after_the_list_was_taken_is_named_by_asking_the_system_now() {
        use std::process::{Command, Stdio};
        let here = Here::now();
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "ping -n 30 127.0.0.1 > nul"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut later = crate::os_process::own_group(&mut command).spawn().expect("cmd starts");
        let number = later.id() as i32;
        let named = here.comm(number);
        let listed = here.listed.iter().any(|(listed, ..)| *listed == number as u32);
        let _ = crate::os_process::kill_hard_group(number);
        let _ = later.kill();
        let _ = later.wait();
        assert!(!listed, "the program began after the list was taken");
        assert_eq!(named.as_deref(), Some("cmd"));
    }
}
