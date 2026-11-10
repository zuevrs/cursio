//! What runs under the agent's program, looked at when a turn begins and again when a Stop of that turn is over (`build230`, item 1 of the order
//! that a Stop ends the command it started).
//!
//! The engine never touches the system, so it does not call this: it says `Out::TurnBegins` and the program of the pane (`acp/cli.rs`) takes the
//! `snapshot`; later it says what the Stop wants and the program asks `new_since` which processes the turn added. Nothing here ends a process.
//!
//! Only NUMBERS, SECONDS and the NAME of a program (`zsh`, `sleep`, `node`) are read, kept or compared. A command line holds what a person typed (a key,
//! a token, a path), so it is never read here, never kept and never printed; the name of a program is what the system calls the file that runs.
//!
//! A process is named by its number AND the second it began: a number is given to another program once the first ends, so a process of the snapshot
//! is the same one only if both are the same. The walk is bounded (`MOST`, `DEEP`, and the system's own cut of a long list of children): a snapshot
//! that was cut is one that cannot say what was NOT there, so nothing is called new from it, and a stop that cannot tell ends nothing.
//!
//! macOS and Linux only. Windows has no list of the programs under one that is read this way yet: `snapshot` says so in the words that every place
//! of Windows that is not written yet uses (`os_pty::not_yet`), and nothing panics.

use std::collections::BTreeSet;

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
    pub(in crate::acp) fn root(&self) -> Proc {
        self.root
    }

    /// How many processes were under the agent.
    #[cfg(test)]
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
}

/// How many processes one walk looks through: far more than a person is shown of a pane (`procinfo::child_tree`), and still a bound, so that a tree
/// that is made of a ring, or of a program that starts itself, is not walked for ever.
const MOST: usize = 4096;

/// How many generations one walk goes down.
const DEEP: usize = 64;

/// The programs that a command of an agent is run in. A program of another name is not a shell, whatever it does.
const ENDED_SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "fish"];

/// Whether the name of a program is one of the shells that a command is run in (a login shell's name may begin with a dash).
fn is_command_shell(name: &str) -> bool {
    ENDED_SHELLS.contains(&name.trim_start_matches('-'))
}

/// What a walk asks of the system. A test gives it a tree of its own.
pub(in crate::acp) trait System {
    /// The processes that `pid` started and that run now, and whether that list may have been cut short by the system.
    fn children(&self, pid: i32) -> (Vec<i32>, bool);
    /// The second the process began, none for a process that is gone.
    fn began(&self, pid: i32) -> Option<u64>;
    /// The name of the program that the process runs, none for a process that is gone.
    fn comm(&self, pid: i32) -> Option<String>;
}

/// The system that this computer is.
#[cfg(unix)]
struct Here;

#[cfg(unix)]
impl System for Here {
    fn children(&self, pid: i32) -> (Vec<i32>, bool) {
        let children = crate::procinfo::children_of(pid);
        let cut = children.len() >= crate::procinfo::CHILDREN_LISTED_AT_MOST;
        (children, cut)
    }

    fn began(&self, pid: i32) -> Option<u64> {
        crate::procinfo::started_secs(pid)
    }

    fn comm(&self, pid: i32) -> Option<String> {
        crate::procinfo::comm_of(pid)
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
        .map(|(proc, parent)| New { proc, parent, shell: system.comm(proc.pid).is_some_and(|name| is_command_shell(&name)) })
        .collect()
}

/// Records what runs under the agent's program `pid`. An error where this cannot be done: a process that is gone (`NotFound`), and Windows, which
/// says that it is not there yet.
#[cfg(unix)]
pub(in crate::acp) fn snapshot(pid: i32) -> std::io::Result<Snapshot> {
    snapshot_in(&Here, pid).ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
}

/// Windows: what runs under a program is not read this way yet.
#[cfg(not(unix))]
pub(in crate::acp) fn snapshot(pid: i32) -> std::io::Result<Snapshot> {
    let _ = pid;
    Err(crate::os_pty::not_yet("looking at what runs under an agent"))
}

/// What is under the agent now that `snapshot` did not have (`new_in`).
#[cfg(unix)]
pub(in crate::acp) fn new_since(snapshot: &Snapshot) -> Vec<New> {
    new_in(&Here, snapshot)
}

/// Windows: nothing is called new, since nothing could be recorded (`snapshot`).
#[cfg(not(unix))]
pub(in crate::acp) fn new_since(snapshot: &Snapshot) -> Vec<New> {
    let _ = snapshot;
    Vec::new()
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
    }

    impl Made {
        fn with(rows: &[(i32, i32, u64, &'static str)]) -> Made {
            Made { rows: rows.iter().map(|&(pid, parent, began, name)| (pid, (parent, began, name))).collect(), short: BTreeSet::new() }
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
            self.rows.get(&pid).map(|(_, _, name)| name.to_string())
        }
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
    fn only_the_programs_that_run_a_command_are_shells() {
        for name in ["sh", "bash", "zsh", "dash", "fish", "-zsh", "-bash"] {
            assert!(is_command_shell(name), "{name}");
        }
        for name in ["", "node", "login", "ksh", "python3", "sleep", "claude", "codex", "zshrc", "bashful", "Bash"] {
            assert!(!is_command_shell(name), "{name}");
        }
    }
}
