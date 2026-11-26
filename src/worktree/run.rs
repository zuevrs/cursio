//! Run it (b1720): what a Task runs from its own Worktree, and the port it runs on. A Task is a copy of the project that an agent works in, so a person who wants to see the work
//! starts the project's dev server, its tests or its build there. Done by hand, two Tasks both start `npm run dev` on port 3000 and one of them fails. Here each Task has a port of its
//! own, the same every time (`port_for`), and everything the window starts for a Task is started with it in `PORT`, which is the name that servers read.
//!
//! What is started is not guessed. The three actions are the services of the project (`project::ProjectService`: the commands the person keeps in the config, then the scripts and
//! targets that its files declare) that have the names people give them: `dev` (or `start`, `serve`) for Run, `test` for Test and `build` for Build, the person's own first. A project
//! that has none of the three for an action is told so, and nothing is typed. The command is the one that its Services list shows, and the line that is typed in the new tab shows the
//! port, so the person sees what runs.
//!
//! This file is the facts (no window and no clock; the one look outside is `listening`, a connection to the loopback): which service an action is, which port a Task takes, the line that is typed, and what the window knows of the runs it
//! started and when the Browser may open one. The window's part is `workspace/tasks/run.rs`.

use crate::layout::PaneId;
use crate::os_shell::Typed;
use crate::project::ProjectService;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a Task runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    /// Its dev server: the one that has a port, which the Browser can open.
    Run,
    Test,
    Build,
}

impl Action {
    /// Every action, in the order the window lists them.
    pub const ALL: [Action; 3] = [Action::Run, Action::Test, Action::Build];

    /// The names of the services that are this action, in the order they are looked for: the first name that the project has wins, and a name that two sources give is the
    /// person's own (`project::merge_services` puts it first). The names are those that people give: `package.json` scripts, `Makefile` targets, `justfile` recipes, and the commands that
    /// `Cargo.toml` gives. A compose file's `up` is not one of them: two Tasks that start the same compose project meet over its containers, which `PORT` does not govern.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Action::Run => &["dev", "start", "serve", "run", "cargo run"],
            Action::Test => &["test", "cargo test"],
            Action::Build => &["build"],
        }
    }

    /// The word of the action in a name that a script clicks and in the history: `run`, `test`, `build`.
    pub fn key(self) -> &'static str {
        match self {
            Action::Run => "run",
            Action::Test => "test",
            Action::Build => "build",
        }
    }
}

/// The service that is `action` among `services`, if the project has one.
pub fn pick(services: &[ProjectService], action: Action) -> Option<&ProjectService> {
    action.names().iter().find_map(|wanted| services.iter().find(|service| service.name.trim().eq_ignore_ascii_case(wanted)))
}

/// The actions that the project has a service for, in the order of `Action::ALL`, each with its service.
pub fn offered(services: &[ProjectService]) -> Vec<(Action, &ProjectService)> {
    Action::ALL.into_iter().filter_map(|action| pick(services, action).map(|service| (action, service))).collect()
}

/// The first port that Tasks run on. The block of ports that a Task takes its own from lies below the ports that the systems hand out to the connections of programs (Linux from
/// 32768, macOS from 49152) and above the numbers that servers are known by, which is as much room as a machine has for a few dozen Tasks that do not meet.
pub const PORT_FIRST: u16 = 30_000;
/// How many ports the block has.
pub const PORT_SLOTS: u16 = 2_700;
// A block that reaches the ports that Linux hands out to programs (from 32768; macOS from 49152) would meet connections that programs make, and one that starts low would meet the
// numbers that servers are known by: a change of the two numbers that breaks this does not compile.
const _: () = assert!(PORT_FIRST > 10_000 && PORT_FIRST + PORT_SLOTS <= 32_768);

/// The place of a Task's folder in the block: the same for the same folder on every machine and in every version of Cursio (FNV-1a over the folder's own text, which is written here
/// and not taken from a hasher that may change).
pub fn slot_of(folder: &Path) -> u16 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in folder.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    (hash % u64::from(PORT_SLOTS)) as u16
}

/// The port that a Task runs on: the one its folder's place in the block names (`slot_of`), or the next one of the block that no other Task of the window has (`taken`) and nothing listens on (`busy`). None when the whole block is
/// taken, which a window never comes to.
pub fn port_for(folder: &Path, taken: &BTreeSet<u16>, busy: impl Fn(u16) -> bool) -> Option<u16> {
    let slot = slot_of(folder);
    (0..PORT_SLOTS).map(|step| PORT_FIRST + (slot + step) % PORT_SLOTS).find(|port| !taken.contains(port) && !busy(*port))
}

/// Whether something listens on `port` of this computer: a connection to it is made, at the loopback addresses (an address that has no listener refuses at once). A server that
/// listens on every address is met there too, which a try to bind the port would not say on every system.
pub fn listening(port: u16) -> bool {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
    [IpAddr::V4(Ipv4Addr::LOCALHOST), IpAddr::V6(Ipv6Addr::LOCALHOST)]
        .into_iter()
        .any(|address| TcpStream::connect_timeout(&SocketAddr::new(address, port), Duration::from_millis(100)).is_ok())
}

/// The line that is typed in the new tab to start `service` for the Task on `port`: the service's command with `PORT` set for it, in the words of the shell that the tab starts
/// (`os_shell::Typed::with_variable`: where the shell is a POSIX one, `env PORT=30412 npm run dev`, which sets it for that one program). None where the command has no spelling in
/// that shell (a control character in it), and then nothing is typed.
pub(crate) fn line(form: &dyn Typed, service: &ProjectService, port: u16) -> Option<String> {
    let command = service.command.trim();
    if command.is_empty() {
        return None;
    }
    form.with_variable("PORT", &port.to_string(), command)
}

/// The address that a run on `port` is looked at by.
pub fn address(port: u16) -> String {
    format!("http://localhost:{port}")
}

/// What the window knows of one run it started: where it is, on which port, and where the person asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The pane of the tab that the command was typed in.
    pub pane: PaneId,
    /// The pane that the person was in when they asked: the Browser opens beside it.
    pub from: PaneId,
    /// The port that the command was given in `PORT`: a Run has one, a Test and a Build have none.
    pub port: Option<u16>,
    /// The name of the service that was started.
    pub service: String,
    /// The Browser may still open the page when the run listens (a Run only, and once for each start).
    pub waiting: bool,
}

/// The runs of a window, for each Task (by its Worktree's folder) and action: one at a time, and a new start of the same action takes the place of the old.
#[derive(Debug, Default)]
pub struct Runs {
    list: Vec<(PathBuf, Action, Run)>,
}

impl Runs {
    pub fn get(&self, task: &Path, action: Action) -> Option<&Run> {
        self.list.iter().find(|(folder, kind, _)| folder == task && *kind == action).map(|(_, _, run)| run)
    }

    pub fn get_mut(&mut self, task: &Path, action: Action) -> Option<&mut Run> {
        self.list.iter_mut().find(|(folder, kind, _)| folder == task && *kind == action).map(|(_, _, run)| run)
    }

    /// Puts `run` in the place of the one of the same Task and action.
    pub fn put(&mut self, task: PathBuf, action: Action, run: Run) {
        match self.list.iter_mut().find(|(folder, kind, _)| *folder == task && *kind == action) {
            Some(held) => held.2 = run,
            None => self.list.push((task, action, run)),
        }
    }

    /// The ports of the runs of the other Tasks whose panes are still there: what a Task that starts now keeps off.
    pub fn taken_by_others(&self, task: &Path, alive: impl Fn(PaneId) -> bool) -> BTreeSet<u16> {
        self.list.iter().filter(|(folder, _, run)| folder != task && alive(run.pane)).filter_map(|(_, _, run)| run.port).collect()
    }

    /// Lets go of what is kept for panes that are gone.
    pub fn forget_gone(&mut self, alive: impl Fn(PaneId) -> bool) {
        self.list.retain(|(_, _, run)| alive(run.pane));
    }
}

/// How often the window looks at whether a started dev server listens, and for how long it waits for it: two minutes, which is what a cold build of a big project takes to come
/// up. A server that is not up by then is left alone (its tab says why), and the page is opened by hand from the Browser's list of ports.
pub const LOOK_EVERY: Duration = Duration::from_millis(500);
pub const MOST_LOOKS: u32 = 240;

/// What one look at a started dev server found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// It listens on no port yet: look again.
    Wait,
    /// It listens, on this port: the Browser opens the page, and there is nothing more to look at.
    Open(u16),
    /// Its tab is gone, or the time is over: nothing more to look at.
    Done,
}

/// The port that the page of a run is opened on, from the ports that the run's own processes listen on: the one that was asked for, and, for a server that does not read `PORT`
/// (Vite takes its port from its own options), the lowest that it does listen on. None while it listens on none.
pub fn page_port(listens_on: &[u16], asked: u16) -> Option<u16> {
    if listens_on.contains(&asked) { Some(asked) } else { listens_on.iter().copied().min() }
}

/// The look, from facts: whether the run's pane is still there, the ports that its processes listen on, the port that was asked for, and how many looks were made already.
pub fn look(pane_there: bool, listens_on: &[u16], asked: u16, looks: u32) -> Look {
    if !pane_there || looks >= MOST_LOOKS {
        return Look::Done;
    }
    page_port(listens_on, asked).map_or(Look::Wait, Look::Open)
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
