//! The world that `drive` places new work in when it is for real: the person's settings, this Computer's disk and session server, another Computer's far end, and a start that is made by a
//! command of Cursio's own (`cursio agent start`), so that the caps, the power of the Manager, the Worktree and the idempotence key of a start are the ones that every other start has.
//!
//! Nothing here asks an agent anything: whether a program is installed is a look at the path, the account is a name in Cursio's own store, and the models are the ones that a Thread of this Computer
//! heard from the agent on that account lately (`models_said`). Where no Thread has said them they are not listed (`AgentFacts::models` is none, and a start that names a model is held back from every
//! other Computer, as `judge` says): a list is never read from the agent, from another Computer or from what a window keeps by the agent alone.

use super::drive::{Ask, Computers, Sent, Told};
use super::facts::{AgentFacts, Doing, Facts, Folder, Need, Project, Seen, Standing, Worker, agents_by_folder};
use super::judge::Allowance;
use super::ledger::{Order, Sending, Store};
use crate::config::Config;
use crate::wire::{AgentState, PaneInfo};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long another Computer is given to say how it stands before it counts as not reached.
const ASK_WITHIN: Duration = Duration::from_secs(8);

/// How long a start is given. A start that is not answered by then is one whose answer was lost: the Computer may have made it, and it is held for the person (`ACK_WAIT` is longer than this).
pub(super) const SEND_WITHIN: Duration = Duration::from_secs(90);

/// How long what a command said is waited for after the command has ended: a program that it left behind may hold the pipe.
const GRACE: Duration = Duration::from_millis(300);

/// The most that is kept of what a command says.
const MOST_SAID: usize = 64 * 1024;

/// The most project folders that one Computer is asked about at once.
const MOST_FOLDERS: usize = 16;

/// The Computers that the person allowed new work to go to: the entries of `[[orchestration.computer]]` that have a name, the first of each name however it is written in capitals: the settings find
/// one machine for them, so a second entry for it is not a second Computer with a limit of its own.
pub fn allowances(config: &Config) -> Vec<Allowance> {
    let mut seen: Vec<Allowance> = Vec::new();
    for entry in &config.orchestration.computers {
        let name = entry.name.trim();
        if name.is_empty() || seen.iter().any(|known| known.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        seen.push(Allowance { name: name.to_string(), workers: entry.workers, folders: entry.folders.iter().map(|folder| folder.trim().to_string()).filter(|folder| !folder.is_empty()).collect() });
    }
    seen
}

/// What `path` is, as a project: the commit its history begins with, the commit it stands at, and whether files in it differ from that commit.
pub fn seen_of(path: &Path) -> Seen {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Seen::NotRepo,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Seen::Missing,
        Err(error) => return Seen::Unreadable { why: crate::io_words::why(&error) },
    }
    // What git said is git's own error, which says itself in the person's words.
    let head = match crate::gitops::head_oid(path) {
        Ok(head) => head,
        Err(crate::gitops::Error::NotARepo) => return Seen::NotRepo,
        Err(failed) => return Seen::Unreadable { why: failed.to_string() },
    };
    let first = match crate::gitops::first_commit(path) {
        Ok(first) => first,
        Err(failed) => return Seen::Unreadable { why: failed.to_string() },
    };
    match crate::gitops::status(path) {
        Ok(status) => Seen::Repo { first, head, dirty: !status.is_clean() || status.more > 0 },
        Err(failed) => Seen::Unreadable { why: failed.to_string() },
    }
}

/// The program of a start by its name: the first word without the folder it is in. One word is the command line itself (`agents::command_line`, and it is what a Manager's tool gives:
/// `codex --model x`), so its program is the first word of that line that is no assignment (`agents::binary_of`), and not the whole line, which no Computer has as a program.
pub fn program_of(words: &[String]) -> String {
    let first = match words {
        [line] => crate::agents::binary_of(line),
        _ => words.first().map(String::as_str),
    };
    first.map(|word| crate::os_paths::last_part(word.trim()).trim_end_matches(".exe").to_string()).unwrap_or_default()
}

/// The account that `agent` runs on in `folder`, by its name; none for an agent with no account of Cursio's (it uses its own login).
pub fn account_here(agent: &str, folder: Option<&Path>) -> Option<String> {
    let product = crate::accounts::product_named(agent)?;
    let (_, dir) = crate::accounts::active_env_for(product, folder)?;
    dir.file_name().map(|name| name.to_string_lossy().into_owned())
}

/// Whether the account `account` of `agent` has nothing left for now.
fn spent_here(agent: &str, account: Option<&str>) -> bool {
    let (Some(product), Some(account)) = (crate::accounts::product_named(agent), account) else { return false };
    let now = crate::limits::now();
    crate::accounts::list(Some(product)).iter().any(|profile| profile.profile == account && profile.status.is_exhausted(now))
}

/// Whether the program `agent` is on this Computer: on the path, or where the login shell finds it (a version manager adds its programs only there, and that is asked once for as long as this runs).
fn installed_here(agent: &str) -> bool {
    crate::agents::installed(&[agent], &crate::agents::search_dirs()).contains(agent) || crate::asked::Place::here().found.contains(agent)
}

/// What this Computer says of `agent`: installed or not (`found` says), the account it would use in `folder`, whether that account is spent, and the models that a Thread of this Computer said, within the
/// last day at `now`, that the agent offers on that account (`models_said`, kept under `home`). A combination that no Thread has run lately says none, and a list that is not said is not a yes (`judge`).
pub(super) fn agent_facts_in(agent: &str, folder: Option<&Path>, found: &dyn Fn(&str) -> bool, home: &Path, now: i64) -> AgentFacts {
    let found = found(agent);
    let account = if found { account_here(agent, folder) } else { None };
    let spent = found && spent_here(agent, account.as_deref());
    let models = if found { crate::models_said::offered_in(home, agent, account.as_deref(), now) } else { None };
    AgentFacts { found, account, spent, models }
}

/// What this Computer says to `far::Question::Fit`: the Threads at work and what it lets work, each folder as it is, and the agent as it is in each folder that holds a project. The panes are the session
/// server's to say.
pub fn fit_here(folders: &[String], agent: &str) -> Facts {
    let config = Config::load().0;
    let folders: Vec<Folder> = folders.iter().take(MOST_FOLDERS).map(|path| Folder { path: path.clone(), seen: seen_of(Path::new(path)) }).collect();
    // A folder of its own may have an account of its own, and the worker begins in the folder that is chosen, which is not known here: each folder that holds a project says the account, the limit and the
    // models that it has, and the one that is chosen is judged by its own (`judge`).
    let (home, now) = (crate::config::data_dir(), crate::limits::now());
    let found = !agent.is_empty() && installed_here(agent);
    let in_folder = |folder: Option<&Path>| agent_facts_in(agent, folder, &|_| found, &home, now);
    let (first, by_folder) = if agent.is_empty() {
        (None, Vec::new())
    } else {
        let (first, by_folder) = agents_by_folder(&folders, &in_folder);
        (Some(first), by_folder)
    };
    Facts {
        at: 0,
        down: None,
        working: crate::acp::places::held_here(),
        limit: Some(config.max_working_threads().unwrap_or(0)),
        agent: first,
        folders,
        panes: None,
        server: None,
        workers: None,
        agent_in_folders: by_folder,
    }
}

/// What a Manager's call asks of the Computers: the agent, the model, the account and the project it works in, as this Computer has them now.
pub fn need_of(order: &Order) -> Need {
    let folder = Path::new(&order.folder);
    let agent = program_of(&order.words);
    let project = match seen_of(folder) {
        Seen::Repo { first, head, dirty } => {
            let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            Some(Project { name, first, head, dirty })
        }
        _ => None,
    };
    let account = account_here(&agent, Some(folder));
    Need { agent, model: order.model.clone(), account, project }
}

/// How the panes in `asked` stand among `panes`: a pane that is not there is gone, and so is no entry.
pub fn standing_among(panes: &[PaneInfo], asked: &[u32]) -> Vec<(u32, Standing)> {
    asked
        .iter()
        .filter_map(|number| {
            let info = panes.iter().find(|info| info.id == *number)?;
            let ended = info.exited.is_some() || matches!(info.status.as_ref().map(|status| status.state), Some(AgentState::Done | AgentState::Error));
            Some((*number, if ended { Standing::Over } else { Standing::AtWork }))
        })
        .collect()
}

/// What a pane said, in one line: the first with something in it, with the secrets taken out, and cut at a whole character.
fn one_line(said: &str) -> String {
    let redacted = crate::report::redact(said.trim());
    let line = redacted.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    crate::graphemes::head(line, 200).to_string()
}

/// The pane that is the Manager `manager` now. A Manager whose pane was replaced (its agent was restarted or switched in the same place) is the pane that took its place
/// (`PaneInfo::replaced`), and what its workers say goes there, to the Thread that the person is looking at; the number alone would say that the Manager is gone.
pub fn manager_pane(panes: &[PaneInfo], manager: u32) -> Option<&PaneInfo> {
    let successor = panes.iter().filter(|pane| pane.replaced.contains(&manager)).max_by_key(|pane| (pane.replaced.len(), pane.id));
    successor.or_else(|| panes.iter().find(|pane| pane.id == manager))
}

/// Which of `managers` have no pane among `panes` any more (`manager_pane`). A server that lists no pane at all (its panes may not be back yet) does not say that a Manager is gone.
pub fn closed_among(panes: &[PaneInfo], managers: &[u32]) -> Vec<u32> {
    if panes.is_empty() {
        return Vec::new();
    }
    managers.iter().copied().filter(|manager| manager_pane(panes, *manager).is_none()).collect()
}

/// Whether the program in front of a pane is not a shell. The mark of a Manager is the person's and stays when its agent ends and the shell comes back, so it is no proof of an agent by itself (what a
/// program says of how it stands goes with the program, and a Thread says when it is over).
fn program_in_front(pane: &PaneInfo) -> bool {
    let program = crate::os_paths::last_part(pane.process.split_whitespace().next().unwrap_or(""));
    !program.is_empty() && !crate::procinfo::is_shell(program)
}

/// Which pane a line may be typed into for the Manager `manager` of this Computer, who handed work out: the pane that is that Manager now (`manager_pane`), when it is an agent's (a Thread, a pane
/// whose program has said how it stands, or one marked as a Manager with a program in front that is no shell). What is typed into a shell runs there, so a pane that is none of these is never told:
/// the end of the telling (`Told::Gone`), or, for a pane that is marked as a Manager and whose agent has ended, a refusal, since the agent may be started in it again.
pub fn may_be_told(panes: &[PaneInfo], manager: u32) -> Result<u32, Told> {
    let Some(pane) = manager_pane(panes, manager) else { return Err(Told::Gone("the Manager's pane is gone".to_string())) };
    if pane.thread || pane.status.is_some() || (pane.manager && program_in_front(pane)) {
        return Ok(pane.id);
    }
    if pane.manager {
        return Err(Told::Refused("the Manager's pane is at its shell, and what is typed into a shell runs".to_string()));
    }
    Err(Told::Gone("the Manager's pane is no agent's, and what is typed into a shell runs".to_string()))
}

/// What is told to the Manager `manager` over the conversation `line` with this Computer's session server (`World::tell`): to the pane that is the Manager now, and to a pane that is no agent's, never.
/// A Thread keeps a line that comes while its turn goes on in its own queue, where the person sees it wait (`Queued`) until the turn that takes it begins, so it is told at once. A program on a screen is
/// typed into only when it is idle and its person is not typing, and the server holds the line until then. `run` is the run of the session server that the Manager asked in, where that is known
/// (`Computers::tell`): the conversation says which server it is with, and the line is typed over this very conversation, so that a server that was started again since is found here and never typed into.
pub fn tell_over(line: &mut crate::server::Line, manager: u32, run: Option<u64>, text: &str) -> Told {
    if let Some(gone) = Told::of_another_run(run, line.server_id()) {
        return gone;
    }
    let panes = match crate::control::panes_of(line) {
        Ok(panes) => panes,
        Err(why) => return Told::Refused(why),
    };
    let pane = match may_be_told(&panes, manager) {
        Ok(pane) => pane,
        Err(not) => return not,
    };
    let thread = panes.iter().any(|info| info.id == pane && info.thread);
    match crate::control::tell_manager(line, pane, text, !thread) {
        Ok(()) => Told::Delivered,
        Err(why) => Told::Refused(why),
    }
}

/// How the panes in `asked` are among `panes`, for what a Manager is told of a worker there (`relay`): a pane that is not there is gone, and so is no entry.
pub fn workers_among(panes: &[PaneInfo], asked: &[u32]) -> Vec<Worker> {
    asked
        .iter()
        .filter_map(|number| {
            let info = panes.iter().find(|info| info.id == *number)?;
            let status = info.status.as_ref();
            let doing = status.map(|status| match status.state {
                AgentState::Working => Doing::Working,
                AgentState::Waiting => Doing::Asking,
                AgentState::Done => Doing::Finished,
                AgentState::Error => Doing::Failed,
            });
            let said = status.and_then(|status| status.message.as_deref()).map(one_line).filter(|said| !said.is_empty());
            Some(Worker { pane: *number, pid: info.pid, doing, serial: status.map_or(0, |status| status.serial), said, ended: info.exited })
        })
        .collect()
}

/// The run of this Computer's session server and its panes, from one conversation, so that the panes are of that run: none where it cannot be asked.
fn session_here() -> Option<(u64, Vec<PaneInfo>)> {
    let mut line = crate::control::connect_to(None, false).ok()?;
    let panes = crate::control::panes_of(&mut line).ok()?;
    Some((line.server_id(), panes))
}

/// The panes of this Computer's session server, or none where it cannot be asked.
fn panes_here() -> Option<Vec<PaneInfo>> {
    session_here().map(|(_, panes)| panes)
}

/// The run of this Computer's session server that is there now (`Computers::session_run`): none where it cannot be asked.
pub fn session_run_here() -> Option<u64> {
    crate::control::connect_to(None, false).ok().map(|line| line.server_id())
}

/// The words that a start is made with: `cursio agent start` as the Manager asked for it, with the key that the assignment has and the Computer and the folder it was given. The notice of the end of
/// the work (`--notify`) goes only to a start on this Computer: another Computer's server has no pane of the Manager's to wake, and is given none. What such a worker asks and how it ends come back
/// to the Manager by the Computer that handed the work out looking at the worker's pane over the link that placed it (`relay`), which gives that Computer no right and no way back.
pub fn start_args(sending: &Sending) -> Vec<String> {
    let order = &sending.order;
    let mut args: Vec<String> = ["agent", "start", "--json", "--idem"].iter().map(|word| word.to_string()).collect();
    args.push(sending.id.clone());
    if let Some(name) = &sending.computer {
        args.extend(["--machine".to_string(), name.clone()]);
    }
    if let Some(name) = &order.name {
        args.extend(["--name".to_string(), name.clone()]);
    }
    let folder = sending.folder.as_deref().unwrap_or(&order.folder);
    if !folder.is_empty() {
        args.extend(["--cwd".to_string(), folder.to_string()]);
    }
    if let Some(model) = &order.model {
        args.extend(["--model".to_string(), model.clone()]);
    }
    if let Some(prompt) = &order.prompt {
        args.extend(["--prompt".to_string(), prompt.clone()]);
    }
    if let (None, Some(notify)) = (&sending.computer, &order.notify) {
        args.extend(["--notify".to_string(), notify.clone()]);
    }
    if order.same_folder {
        args.push("--same-folder".to_string());
    }
    if order.terminal {
        args.push("--terminal".to_string());
    }
    args.push("--".to_string());
    args.extend(order.words.iter().cloned());
    args
}

/// What a command said, as far as it was kept.
struct Reader {
    said: Arc<Mutex<Vec<u8>>>,
    done: Arc<AtomicBool>,
}

impl Reader {
    fn of(stream: Option<impl Read + Send + 'static>) -> Reader {
        let said = Arc::new(Mutex::new(Vec::new()));
        let done = Arc::new(AtomicBool::new(stream.is_none()));
        if let Some(mut stream) = stream {
            let (said, done) = (said.clone(), done.clone());
            std::thread::spawn(move || {
                let mut buffer = [0u8; 4096];
                loop {
                    match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(count) => {
                            let mut kept = said.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                            let room = MOST_SAID.saturating_sub(kept.len());
                            kept.extend_from_slice(&buffer[..count.min(room)]);
                        }
                    }
                }
                done.store(true, Ordering::SeqCst);
            });
        }
        Reader { said, done }
    }

    /// What was said, after the stream ended or `GRACE` more.
    fn take(&self) -> String {
        let until = Instant::now() + GRACE;
        while !self.done.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        String::from_utf8_lossy(&self.said.lock().unwrap_or_else(std::sync::PoisonError::into_inner)).into_owned()
    }
}

/// How a command ended.
pub(super) enum Ran {
    /// It could not be run at all (why).
    NotStarted(String),
    /// It did not end in time and was ended.
    TimedOut,
    /// It ended with this code (none: a signal), saying `out` and `err`.
    Ended { code: Option<i32>, out: String, err: String },
}

/// Runs `command` with nothing to read and a group of its own, and ends it when it takes longer than `within`.
pub(super) fn run_child(mut command: Command, within: Duration) -> Ran {
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::os_process::own_group(&mut command);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return Ran::NotStarted(crate::io_words::why(&error)),
    };
    let pid = child.id() as crate::os_process::Pid;
    let (out, err) = (Reader::of(child.stdout.take()), Reader::of(child.stderr.take()));
    let ends = Instant::now() + within;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < ends => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = crate::os_process::kill_hard_group(pid);
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    match status {
        None => Ran::TimedOut,
        Some(status) => Ran::Ended { code: status.code(), out: out.take(), err: err.take() },
    }
}

/// The pane that `cursio agent start --json` says it made.
fn pane_said(out: &str) -> Option<u32> {
    out.lines().map(str::trim).filter(|line| !line.is_empty()).find_map(|line| {
        // A bare number is valid JSON too, and says no `pane` there: it is read as the number it is.
        let said = serde_json::from_str::<serde_json::Value>(line).ok().and_then(|value| value.get("pane").and_then(serde_json::Value::as_u64));
        said.and_then(|pane| u32::try_from(pane).ok()).or_else(|| line.parse::<u32>().ok())
    })
}

/// The first line of what a command said on its error stream, without the name of the program that `cursio` puts before it.
fn first_line(err: &str) -> String {
    let line = err.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    crate::graphemes::head(line.strip_prefix("cursio: ").unwrap_or(line), 300).to_string()
}

/// What a start came to, from how its command ended. Only an answer that says nothing was started is a refusal: a command that was ended for taking too long, that fell, or that ended with a
/// fault of its own may have made the start before it did, and that is `Lost`, which is held for the person and never made again.
pub(super) fn sent_from(ran: Ran) -> Sent {
    match ran {
        Ran::NotStarted(why) => Sent::Refused(format!("cursio could not be run to make the start: {why}")),
        Ran::TimedOut => Sent::Lost(format!("the start was given {} seconds and did not end", SEND_WITHIN.as_secs())),
        Ran::Ended { code: Some(0), out, err } => match pane_said(&out) {
            Some(pane) => Sent::Pane(pane),
            None => Sent::Lost(format!("the start ended well but said no pane: {}", first_line(&err))),
        },
        Ran::Ended { code: Some(code), err, .. } if code == crate::control::EXIT_REFUSED => Sent::Refused(first_line(&err)),
        Ran::Ended { code, err, .. } => Sent::Lost(match code {
            Some(code) => format!("the start ended with {code}: {}", first_line(&err)),
            None => "the start was ended by a signal".to_string(),
        }),
    }
}

/// How another Computer is reached.
pub trait Link: Send + Sync {
    /// Asks the far end of `computer` a question, and says why there is no answer when there is none.
    fn ask(&self, computer: &str, question: crate::far::Question) -> Result<crate::far::Told, String>;
    /// The panes of the session server of `computer`; none where it cannot be asked.
    fn panes(&self, computer: &str) -> Option<Vec<PaneInfo>>;
    /// The panes of the session server of `computer` and the run of that server that listed them (`Welcome::server_id`), from one connection; none where it cannot be asked. A link that cannot say the
    /// run says none for it, and a worker is not followed over it (`relay`).
    fn sight(&self, computer: &str) -> Option<(Option<u64>, Vec<PaneInfo>)> {
        self.panes(computer).map(|panes| (None, panes))
    }
}

/// The Computers of `[[machine]]`, reached the way every command of Cursio reaches them.
struct Ssh;

impl Link for Ssh {
    fn ask(&self, computer: &str, question: crate::far::Question) -> Result<crate::far::Told, String> {
        let config = Config::load().0;
        let Some(machine) = config.machine(computer) else {
            return Err("it is not among your Computers (a [[machine]] of config.toml)".to_string());
        };
        crate::far::Far::new(machine).ask_within(question, ASK_WITHIN)
    }

    fn panes(&self, computer: &str) -> Option<Vec<PaneInfo>> {
        let config = Config::load().0;
        let machine = config.machine(computer)?;
        crate::control::connect_to(Some(machine), false).and_then(|mut line| crate::control::panes_of(&mut line)).ok()
    }

    fn sight(&self, computer: &str) -> Option<(Option<u64>, Vec<PaneInfo>)> {
        let config = Config::load().0;
        let machine = config.machine(computer)?;
        let mut line = crate::control::connect_to(Some(machine), false).ok()?;
        let panes = crate::control::panes_of(&mut line).ok()?;
        // A server that did not say its run says 0: it is not confirmed.
        Some((Some(line.server_id()).filter(|run| *run != 0), panes))
    }
}

/// The world as it is: the settings file, this Computer's disk and server, the far end of another, and the ledger of this Computer.
pub struct World {
    /// The Cursio that makes starts.
    program: PathBuf,
    store: Store,
    link: Box<dyn Link>,
}

impl World {
    /// The world of this program, with the ledger of this Computer.
    pub fn this() -> Result<World, String> {
        let program = std::env::current_exe().map_err(|error| format!("cannot find the program that is running: {}", crate::io_words::why(&error)))?;
        Ok(World { program, store: Store::here(), link: Box::new(Ssh) })
    }

    /// A world that makes its starts with `program`, keeps its ledger in `store` and reaches other Computers by `link`: how a test says it, with stand-ins for all three.
    #[cfg(test)]
    pub fn with(program: PathBuf, store: Store, link: Box<dyn Link>) -> World {
        World { program, store, link }
    }

    fn another(&self, name: &str, ask: &Ask<'_>) -> Facts {
        let question = crate::far::Question::Fit { dirs: ask.folders.to_vec(), agent: ask.agent.to_string() };
        let told = match self.link.ask(name, question) {
            Ok(told) => told,
            Err(why) => return Facts::down(why, 0),
        };
        let Some(mut facts) = told.fit else {
            return Facts::down(told.error.map_or_else(|| "it did not say".to_string(), |why| format!("it does not know this question yet ({why}): it needs a newer Cursio")), 0);
        };
        if !ask.panes.is_empty() {
            match self.link.sight(name) {
                Some((run, panes)) => {
                    facts.panes = Some(standing_among(&panes, ask.panes));
                    // What is told of a worker is told over a link that said which run of the session server answered, and over no other.
                    facts.server = run;
                    facts.workers = run.map(|_| workers_among(&panes, ask.panes));
                }
                None => facts.panes = None,
            }
        }
        facts
    }
}

impl Computers for World {
    fn allowed(&self) -> Vec<Allowance> {
        allowances(&Config::load().0)
    }

    fn cap(&self) -> u32 {
        Config::load().0.orchestration.max_children
    }

    fn closed(&self, managers: &[u32]) -> Vec<u32> {
        // A server that cannot be asked does not say that a Manager is gone.
        panes_here().map_or_else(Vec::new, |panes| closed_among(&panes, managers))
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        if manager == 0 {
            return 0;
        }
        let config = Config::load().0;
        // A server that cannot be asked cannot say how many are at work, and not knowing is not room.
        let Some((run, panes)) = session_here() else { return config.orchestration.max_children };
        let relations = crate::control::relations_of(&panes, &config);
        // What the ledger holds for this Manager of the run that the server is in: the panes that a Manager of the same number started in an earlier run are not listed any more, and are not this one's.
        let held = self.store.read().map(|ledger| ledger.local_panes_of(manager, Some(run))).unwrap_or_default();
        crate::server::working_children_of(&relations, manager).into_iter().filter(|pane| !held.contains(pane)).count() as u32
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        match computer {
            Some(name) => self.another(name, ask),
            None => {
                let mut facts = fit_here(ask.folders, ask.agent);
                if !ask.panes.is_empty()
                    && let Some((run, panes)) = session_here()
                {
                    // The panes and the run come from one conversation, so that what is said of a number is known to be said of that run (`Ledger::reap`). A server that did not say its run says 0.
                    facts.server = Some(run).filter(|run| *run != 0);
                    facts.panes = Some(standing_among(&panes, ask.panes));
                }
                facts
            }
        }
    }

    fn send(&self, sending: &Sending) -> Sent {
        let mut command = crate::os_exec::command(&self.program);
        command.args(start_args(sending));
        // The Manager is the pane the start is made for: its caps and its power are the ones that judge it, as for any other start.
        if sending.manager == 0 {
            command.env_remove("CURSIO_PANE");
        } else {
            command.env("CURSIO_PANE", sending.manager.to_string());
        }
        sent_from(run_child(command, SEND_WITHIN))
    }

    fn tell(&self, manager: u32, run: Option<u64>, text: &str) -> Told {
        match crate::control::connect_to(None, false) {
            Ok(mut line) => tell_over(&mut line, manager, run, text),
            Err(why) => Told::Refused(why),
        }
    }

    fn session_run(&self) -> Option<u64> {
        session_run_here()
    }
}

