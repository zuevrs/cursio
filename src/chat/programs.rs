//! Which programs of a Thread are the agent's own machinery by the NAMES that omp gives its servers (b2652, his A1009).
//!
//! The engine tells what a command left (`Event::Running`) and what began when no command ran (`Event::OwnRunning`, b2648) by WHEN each process began. A server that omp
//! starts the first time a tool wants it can begin while a command of the same turn is still going, and then it stands among the programs that the command left, where
//! a person could think to stop it. omp says which servers it mounted (`xd://: mounted mcp__node_repl_js, ...`, `mounts.rs`): a program of the Thread whose name is one
//! of them is that agent's machinery, and the window moves it to the agent's own. The other agents say no such names, and nothing moves for them.
//!
//! The two lists are kept as the engine told them (`Heard`), and the lists that the window reads (`ChatLog::running`, `ChatLog::own_running`) are made from them again
//! whenever one of the three changes, so that a name said after the programs and programs said after the name come to the same.

use super::mounts;
use crate::running::{self, Left};
use std::collections::BTreeSet;

/// What a window was told of a Thread's programs, and of the servers that omp mounted for it.
#[derive(Default)]
pub(crate) struct Heard {
    /// What a command left, as the engine told it.
    left: Vec<Left>,
    /// What began when no command ran, as the engine told it.
    own: Vec<Left>,
    /// The names of omp's servers, in the form that `plain` makes of a name.
    servers: BTreeSet<String>,
}

/// A name as it is compared with a server's: lower case, and an underscore for a dash, as omp writes the names of its tools (`context7-mcp` is `context7_mcp` there).
fn plain(name: &str) -> String {
    name.to_lowercase().replace('-', "_")
}

impl Heard {
    /// Whether the program of a row is one of the servers: the whole of the first word of its name, which is what it was started as (`node_repl`, and
    /// `node_repl --stdio`). A name that only holds a server's, or begins with it, is some other program's, and a program is never taken for a server on a guess.
    fn is_a_server(&self, row: &Left) -> bool {
        let Some(name) = running::label(row) else { return false };
        name.split_whitespace().next().is_some_and(|first| self.servers.contains(&plain(first)))
    }

    /// The two lists as the window reads them: what a command left without the servers, and the agent's own with them, each program once and in the order it was told.
    fn sorted(&self) -> (Vec<Left>, Vec<Left>) {
        let (moved, left): (Vec<Left>, Vec<Left>) = self.left.iter().cloned().partition(|row| self.is_a_server(row));
        let mut told = BTreeSet::new();
        let own = self.own.iter().cloned().chain(moved).filter(|row| told.insert((row.pid, row.since))).collect();
        (left, own)
    }
}

impl super::ChatLog {
    /// The programs that a command left, as the engine told them.
    pub(super) fn hear_running(&mut self, items: Vec<Left>) {
        self.programs.left = items;
        self.sort_programs();
    }

    /// The agent's own, as the engine told them.
    pub(super) fn hear_own_running(&mut self, items: Vec<Left>) {
        self.programs.own = items;
        self.sort_programs();
    }

    /// The tools that omp said its servers mounted: the servers' names are what its machinery is called, wherever the programs are listed. The window keeps the words
    /// of the fact as a notice (`Terminal::hear_chat` hands them over, `chat::asides`) and never gives them to the log, so this is the log's one way to them.
    pub(crate) fn hear_servers(&mut self, tools: &[String]) {
        let tools: Vec<&str> = tools.iter().map(String::as_str).collect();
        let before = self.programs.servers.len();
        self.programs.servers.extend(mounts::servers_of(&tools).into_iter().map(|(server, _)| plain(&server)));
        if self.programs.servers.len() != before {
            self.sort_programs();
        }
    }

    fn sort_programs(&mut self) {
        let (left, own) = self.programs.sorted();
        self.running = left;
        self.own_running = own;
    }
}
