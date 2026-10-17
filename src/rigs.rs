//! Rigs: groups of agents that are started together and ended together. A
//! rig is written once in the config file, with a seat for each agent (what
//! it runs, where, what it is asked first), and `cursio rig up` brings the
//! whole of it up as named panes, which `cursio send`, `cursio wait` and the rest
//! then talk to by name.
//!
//! A seat can have a git worktree of its own, so that agents that work side
//! by side in one repository do not step on each other's files.

use crate::config::{self, Config, MachineConfig, RigConfig, SeatConfig};
use crate::control::{self, Args};
use crate::procinfo;
use crate::remote;
use crate::server::Line;
use crate::wire::{self, Launch, PaneInfo, Request};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a pane of a rig is called.
pub fn pane_name(rig: &str, seat: &str) -> String {
    wire::tidy_name(&format!("{rig}/{seat}")).unwrap_or_else(|| format!("{rig}/{seat}"))
}

/// The rig and the seat that a pane's name says it is (`review/builder`),
/// when the config has such a rig with such a seat: a name that only looks
/// like one is not a seat.
pub fn seat_of<'a>(rigs: &'a [RigConfig], name: &str) -> Option<(&'a str, &'a str)> {
    let name = name.trim();
    rigs.iter().find_map(|rig| {
        rig.seats
            .iter()
            .find(|seat| pane_name(&rig.name, &seat.name).eq_ignore_ascii_case(name))
            .map(|seat| (rig.name.as_str(), seat.name.as_str()))
    })
}

/// A path with the home folder written out.
pub fn expand(path: &str, home: Option<&Path>) -> String {
    let path = path.trim();
    match (path.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_string_lossy().into_owned(),
        (Some(rest), Some(home)) if rest.starts_with('/') => {
            format!("{}{rest}", home.to_string_lossy().trim_end_matches('/'))
        }
        _ => path.to_string(),
    }
}

/// What starting one seat comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub name: String,
    /// What the seat is called in its rig: the pane's name is made of it, and so is the seat's worktree.
    pub seat: String,
    pub cwd: Option<String>,
    pub run: Option<String>,
    pub prompt: Option<String>,
    pub worktree: bool,
    /// The machine it runs on; none is this computer.
    pub machine: Option<String>,
}

/// The seats of a rig as they are started: each one's folder is its own, or
/// the rig's, or where the command was run. A seat on another machine has no
/// use for where the command was run, and its `~` is that machine's: it is
/// left for it to write out.
pub fn plan(rig: &RigConfig, here: Option<&str>, home: Option<&Path>) -> Vec<Plan> {
    rig.seats
        .iter()
        .map(|seat: &SeatConfig| {
            let machine = rig.machine_of(seat).map(str::to_string);
            let there = machine.is_some();
            Plan {
                name: pane_name(&rig.name, &seat.name),
                seat: seat.name.clone(),
                cwd: seat
                    .cwd
                    .as_deref()
                    .or(rig.cwd.as_deref())
                    .or(if there { None } else { here })
                    .filter(|cwd| !cwd.trim().is_empty())
                    .map(|cwd| if there { cwd.trim().to_string() } else { expand(cwd, home) }),
                run: seat.run.clone().filter(|run| !run.trim().is_empty()),
                prompt: seat.prompt.clone().filter(|prompt| !prompt.trim().is_empty()),
                worktree: seat.worktree,
                machine,
            }
        })
        .collect()
}

/// What a machine is called to tell it from another, in a list.
fn key(machine: Option<&str>) -> String {
    machine.map(|name| name.trim().to_lowercase()).unwrap_or_default()
}

// ---- worktrees ---------------------------------------------------------------------

fn git(folder: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let said = String::from_utf8_lossy(&output.stderr);
        Err(said.lines().next().unwrap_or("git failed").trim().to_string())
    }
}

/// The folder a seat's worktree is in: next to the repository, in a folder
/// that is named after it, so that the repository is not littered.
pub fn worktree_folder(top: &Path, rig: &str, seat: &str) -> Option<PathBuf> {
    let name = top.file_name()?.to_string_lossy();
    Some(top.parent()?.join(format!("{name}.cursio")).join(format!("{rig}-{seat}")))
}

/// Makes the seat's worktree if there is not one, and says where to start in
/// it: the same place in it as `folder` is in the repository.
pub fn ensure_worktree(folder: &Path, rig: &str, seat: &str) -> Result<PathBuf, String> {
    let top = PathBuf::from(
        git(folder, &["rev-parse", "--show-toplevel"])
            .map_err(|error| format!("{} is not in a git repository ({error})", folder.display()))?,
    );
    let inside = folder
        .canonicalize()
        .ok()
        .and_then(|folder| folder.strip_prefix(&top).ok().map(Path::to_path_buf))
        .unwrap_or_default();
    let wanted = worktree_folder(&top, rig, seat).ok_or("the repository has no place to put a worktree")?;
    if !wanted.join(".git").exists() {
        let branch = format!("cursio/{rig}-{seat}");
        let path = wanted.to_string_lossy().into_owned();
        let known = git(&top, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok();
        let made = if known {
            git(&top, &["worktree", "add", &path, &branch])
        } else {
            git(&top, &["worktree", "add", "-b", &branch, &path])
        };
        made.map_err(|error| format!("cannot make a worktree for {seat}: {error}"))?;
    }
    Ok(wanted.join(inside))
}

// ---- what is printed ----------------------------------------------------------------

/// The panes of the computers a rig is on, by the name of the machine (this
/// computer's under none).
pub type Panes = Vec<(String, Vec<PaneInfo>)>;

/// The pane that is a seat, if it is up.
fn live<'a>(panes: &'a Panes, machine: Option<&str>, name: &str) -> Option<&'a PaneInfo> {
    let wanted = key(machine);
    panes
        .iter()
        .find(|(place, _)| *place == wanted)?
        .1
        .iter()
        .find(|pane| pane.exited.is_none() && pane.name.as_deref().is_some_and(|other| other.eq_ignore_ascii_case(name)))
}

/// What `cursio rig ps` shows of one rig: its seats, and the panes that are
/// them.
pub fn rig_table(rig: &RigConfig, panes: &Panes) -> String {
    let mut out = match &rig.cwd {
        Some(cwd) => format!("{}  {cwd}\n", rig.name),
        None => format!("{}\n", rig.name),
    };
    if rig.seats.is_empty() {
        out.push_str("  (no seats)\n");
    }
    let width = rig.seats.iter().map(|seat| seat.name.chars().count()).max().unwrap_or(0);
    for seat in &rig.seats {
        let name = pane_name(&rig.name, &seat.name);
        let machine = rig.machine_of(seat);
        let place = machine.map(|machine| format!("  @{machine}")).unwrap_or_default();
        let line = match live(panes, machine, &name) {
            Some(pane) => format!(
                "  {:<width$}  {:<8} {:<8} {}{place}",
                seat.name,
                pane.id,
                control::state_word(pane),
                pane.process,
            ),
            None => format!("  {:<width$}  down{place}", seat.name),
        };
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

// ---- the places the seats are in --------------------------------------------------------

/// A computer that seats are on, and the way to its session server.
struct Place {
    key: String,
    machine: Option<MachineConfig>,
    line: Result<Line, String>,
    panes: Vec<PaneInfo>,
}

/// The computers of a rig, each reached the first time it is needed.
pub struct Places<'a> {
    config: &'a Config,
    /// Whether this computer's session server is started if it is not running.
    start: bool,
    /// The socket of this computer's session server, when it is not the one `cursio` finds by itself: the server
    /// that runs a schedule talks to itself, and a test to the one it made.
    local: Option<PathBuf>,
    list: Vec<Place>,
}

impl<'a> Places<'a> {
    fn new(config: &'a Config, start: bool) -> Places<'a> {
        Places { config, start, local: None, list: Vec::new() }
    }

    /// The computers of a rig, this one's server being the one that listens at `socket`.
    pub fn at(config: &'a Config, socket: PathBuf) -> Places<'a> {
        Places { config, start: false, local: Some(socket), list: Vec::new() }
    }

    fn get(&mut self, machine: Option<&str>) -> &mut Place {
        let wanted = key(machine);
        if let Some(at) = self.list.iter().position(|place| place.key == wanted) {
            return &mut self.list[at];
        }
        let found = machine.map(|name| control::find_machine(self.config, name));
        let (machine, mut line) = match found {
            None => match &self.local {
                Some(socket) => (
                    None,
                    std::os::unix::net::UnixStream::connect(socket)
                        .and_then(Line::over)
                        .map_err(|error| format!("the session server: {error}")),
                ),
                None => (None, control::connect_to(None, self.start)),
            },
            Some(Ok(machine)) => {
                let line = control::connect_to(Some(&machine), true);
                (Some(machine), line)
            }
            Some(Err(error)) => (None, Err(error)),
        };
        let panes = line.as_mut().ok().and_then(|line| control::panes_of(line).ok()).unwrap_or_default();
        self.list.push(Place { key: wanted, machine, line, panes });
        let last = self.list.len() - 1;
        &mut self.list[last]
    }

    /// The panes of the computers that were reached.
    fn panes(&self) -> Panes {
        self.list.iter().map(|place| (place.key.clone(), place.panes.clone())).collect()
    }
}

/// The place in a seat's machine that a seat's folder is at, made a worktree
/// there: asked of Cursio on that machine, which has the repository.
fn remote_worktree(machine: &MachineConfig, rig: &str, seat: &str, cwd: &str) -> Result<String, String> {
    let args: Vec<String> = ["rig", "worktree", rig, seat, cwd].iter().map(|word| word.to_string()).collect();
    let done = remote::exec(machine, &args, false).map_err(|error| error.to_string())?;
    if done.code == 0 {
        let path = done.stdout.trim();
        return if path.is_empty() { Err("it said no folder".to_string()) } else { Ok(path.to_string()) };
    }
    let said = done.stderr.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("it failed");
    Err(said.strip_prefix("cursio: ").unwrap_or(said).to_string())
}

// ---- the commands ---------------------------------------------------------------------

/// The rig a command is about: the one named, or the only one there is.
pub fn pick<'a>(config: &'a Config, wanted: Option<&String>) -> Result<&'a RigConfig, String> {
    if config.rigs.is_empty() {
        return Err(format!(
            "there are no rigs in {} (see the [[rig]] example in it)",
            config::config_path().display()
        ));
    }
    match wanted {
        Some(name) => config
            .rigs
            .iter()
            .find(|rig| rig.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("no rig is called {name} (there are: {})", rig_names(config))),
        None if config.rigs.len() == 1 => Ok(&config.rigs[0]),
        None => Err(format!("which rig? ({})", rig_names(config))),
    }
}

fn rig_names(config: &Config) -> String {
    config.rigs.iter().map(|rig| rig.name.as_str()).collect::<Vec<_>>().join(", ")
}

/// The machines the seats of a rig are on must be ones that are set up.
fn check_machines(config: &Config, rig: &RigConfig) -> Result<(), String> {
    for seat in &rig.seats {
        if let Some(name) = rig.machine_of(seat) {
            control::find_machine(config, name)
                .map_err(|error| format!("{}: {error}", pane_name(&rig.name, &seat.name)))?;
        }
    }
    Ok(())
}

/// The machines of a rig, each once, this computer first if it has a seat.
fn machines_of(rig: &RigConfig) -> Vec<Option<String>> {
    let mut found: Vec<Option<String>> = Vec::new();
    for seat in &rig.seats {
        let machine = rig.machine_of(seat).map(str::to_string);
        if !found.iter().any(|other| key(other.as_deref()) == key(machine.as_deref())) {
            found.push(machine);
        }
    }
    found.sort_by_key(|machine| machine.is_some());
    found
}

pub fn rig(rest: &[String]) -> Result<i32, String> {
    let (verb, rest) = match rest.split_first() {
        Some((verb, rest)) => (verb.as_str(), rest),
        None => ("ps", rest),
    };
    // What a rig on another machine asks of Cursio there: it needs none of the
    // config, which is the other computer's.
    if verb == "worktree" {
        return worktree(rest);
    }
    let (config, problem) = Config::load();
    if let Some(problem) = problem {
        eprintln!("cursio: {problem}");
    }
    match verb {
        "up" => up(&config, rest),
        "down" => down(&config, rest),
        "ps" | "list" | "ls" => ps(&config, rest),
        other => Err(format!("cursio rig {other}? (up, down or ps)")),
    }
}

/// `cursio rig worktree RIG SEAT FOLDER`: the folder of the seat's worktree
/// (made if there is none) is printed. What `rig up` runs on another computer.
fn worktree(rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let [rig, seat, folder] = args.words.as_slice() else {
        return Err("cursio rig worktree RIG SEAT FOLDER".into());
    };
    let folder = expand(folder, procinfo::home().as_deref());
    let made = ensure_worktree(Path::new(&folder), rig, seat)?;
    println!("{}", made.display());
    Ok(0)
}

fn ps(config: &Config, rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let rigs: Vec<&RigConfig> = match args.words.first() {
        Some(name) => vec![pick(config, Some(name))?],
        None => config.rigs.iter().collect(),
    };
    if rigs.is_empty() {
        return Err(pick(config, None).err().unwrap_or_default());
    }
    for rig in &rigs {
        check_machines(config, rig)?;
    }
    // A server that is not running runs no seat.
    let mut places = Places::new(config, false);
    for rig in &rigs {
        for machine in machines_of(rig) {
            let place = places.get(machine.as_deref());
            if let (Err(error), Some(name)) = (&place.line, &machine) {
                eprintln!("cursio: {name}: {error}");
            }
        }
    }
    let panes = places.panes();
    for rig in rigs {
        print!("{}", rig_table(rig, &panes));
    }
    Ok(0)
}

fn up(config: &Config, rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &["--no-prompt"], &[])?;
    let rig = pick(config, args.words.first())?;
    if rig.seats.is_empty() {
        return Err(format!("{} has no seats", rig.name));
    }
    let here = std::env::current_dir().ok().map(|dir| dir.to_string_lossy().into_owned());
    let plans = plan(rig, here.as_deref(), procinfo::home().as_deref());
    check_plans(config, rig, &plans)?;
    let mut places = Places::new(config, true);
    let mut say = |line: String| println!("{line}");
    let mut warn = |line: String| eprintln!("cursio: {line}");
    let (_, asked, mut failed) = bring_up(&mut places, rig, &plans, &mut say, &mut warn);
    // Every seat is started before any is waited for: they come up together.
    if !args.flag(&["--no-prompt"]) {
        failed |= say_prompts(&mut places, asked, &mut warn);
    }
    Ok(i32::from(failed))
}

/// What must hold before anything of a rig is started: a prompt has a program to be said to, and every seat is on a
/// machine that is set up.
pub fn check_plans(config: &Config, rig: &RigConfig, plans: &[Plan]) -> Result<(), String> {
    if let Some(bad) = plans.iter().find(|plan| plan.run.is_none() && plan.prompt.is_some()) {
        return Err(format!("{} has a prompt but nothing to run (`run = \"claude\"`)", bad.name));
    }
    // Nothing is started on a machine that is not one of the config's.
    check_machines(config, rig)
}

/// A seat that is up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Up {
    pub name: String,
    pub machine: Option<String>,
    pub pane: u32,
    /// Made now, and not found up already.
    pub started: bool,
}

/// What a seat is to be asked, once its agent has come up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub name: String,
    pub machine: Option<String>,
    pub pane: u32,
    pub prompt: String,
}

/// How a seat is started: named for its rig and seat, with its program typed in, and as a child of `parent`, the pane that brings the
/// rig up (`CURSIO_PANE`). When the person marked that pane as a manager, the seats are the panes of its family: its feed tells when
/// each started, finished or asked, and the Board puts their cards under its card.
fn seat_launch(plan: &Plan, cwd: Option<String>, parent: Option<u32>) -> Launch {
    Launch { cwd, name: Some(plan.name.clone()), input: plan.run.as_ref().map(|run| format!("{run}\r")), parent_pane: parent, idem: None }
}

/// Starts the seats that are not up: a worktree when the seat has one, then the pane, named and started with its
/// program typed in. What is said goes to `say`, what went wrong to `warn`, a line each. The seats that are up, the
/// prompts still to be said (see `say_prompts`), and whether any seat failed.
pub fn bring_up(
    places: &mut Places,
    rig: &RigConfig,
    plans: &[Plan],
    say: &mut dyn FnMut(String),
    warn: &mut dyn FnMut(String),
) -> (Vec<Up>, Vec<Ask>, bool) {
    let mut failed = false;
    let mut ups = Vec::new();
    let mut asked = Vec::new();
    for plan in plans {
        let place = places.get(plan.machine.as_deref());
        let Place { machine, line, panes, .. } = place;
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                warn(format!("{}: {error}", plan.name));
                failed = true;
                continue;
            }
        };
        let on = plan.machine.as_deref().map(|name| format!(" on {name}")).unwrap_or_default();
        let up = panes.iter().find(|pane| {
            pane.exited.is_none()
                && pane.name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(&plan.name))
        });
        if let Some(pane) = up {
            say(format!("{:<24} already up (pane {}){on}", plan.name, pane.id));
            ups.push(Up { name: plan.name.clone(), machine: plan.machine.clone(), pane: pane.id, started: false });
            continue;
        }
        let cwd = match (&plan.cwd, plan.worktree) {
            (Some(cwd), true) => {
                let made = match machine {
                    Some(machine) => remote_worktree(machine, &rig.name, &plan.seat, cwd),
                    None => ensure_worktree(Path::new(cwd), &rig.name, &plan.seat).map(|path| path.to_string_lossy().into_owned()),
                };
                match made {
                    Ok(path) => Some(path),
                    Err(error) => {
                        warn(format!("{}: {error}", plan.name));
                        failed = true;
                        continue;
                    }
                }
            }
            (None, true) => {
                warn(format!("{}: a worktree needs a folder (cwd)", plan.name));
                failed = true;
                continue;
            }
            (cwd, false) => cwd.clone(),
        };
        let launched = control::launch(line, seat_launch(plan, cwd, control::current_pane()));
        match launched {
            Ok(pane) => {
                say(format!("{:<24} pane {pane}{on}  {}", plan.name, plan.run.as_deref().unwrap_or("shell")));
                ups.push(Up { name: plan.name.clone(), machine: plan.machine.clone(), pane, started: true });
                if let Some(prompt) = &plan.prompt {
                    asked.push(Ask { name: plan.name.clone(), machine: plan.machine.clone(), pane, prompt: prompt.clone() });
                }
            }
            Err(error) => {
                warn(format!("{}: {error}", plan.name));
                failed = true;
            }
        }
    }
    (ups, asked, failed)
}

/// Says each seat its prompt once its agent is up, one after the other. Whether any could not be said.
pub fn say_prompts(places: &mut Places, asked: Vec<Ask>, warn: &mut dyn FnMut(String)) -> bool {
    let mut failed = false;
    for Ask { name, machine, pane, prompt } in asked {
        let Ok(line) = &mut places.get(machine.as_deref()).line else {
            continue;
        };
        let said = control::wait_until_up(line, pane).and_then(|()| control::say(line, pane, &prompt, true));
        if let Err(error) = said {
            warn(format!("{name}: {error}"));
            failed = true;
        }
    }
    failed
}

fn down(config: &Config, rest: &[String]) -> Result<i32, String> {
    let args = Args::read(rest, &[], &[])?;
    let rig = pick(config, args.words.first())?;
    check_machines(config, rig)?;
    let prefix = format!("{}/", rig.name.to_lowercase());
    let mut places = Places::new(config, false);
    let mut ended = 0;
    let mut failed = false;
    for machine in machines_of(rig) {
        let Place { line, panes, .. } = places.get(machine.as_deref());
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                // Nothing runs on this computer when there is no server on it.
                if let Some(name) = &machine {
                    eprintln!("cursio: {name}: {error}");
                    failed = true;
                }
                continue;
            }
        };
        let ours: Vec<&PaneInfo> = panes
            .iter()
            .filter(|pane| pane.name.as_deref().is_some_and(|name| name.to_lowercase().starts_with(&prefix)))
            .collect();
        for pane in ours {
            match line.call(&Request::Close { pane: pane.id }) {
                Ok(wire::Reply::Ok) => ended += 1,
                Ok(wire::Reply::Error { message, .. }) => {
                    eprintln!("cursio: pane {}: {message}", pane.id);
                    failed = true;
                }
                Ok(_) => {}
                Err(error) => return Err(format!("the session server: {error}")),
            }
        }
    }
    if ended == 0 && !failed {
        println!("{} is not up", rig.name);
        return Ok(0);
    }
    println!("{}: ended {ended} pane{}", rig.name, if ended == 1 { "" } else { "s" });
    if rig.seats.iter().any(|seat| seat.worktree) {
        println!("the worktrees are kept (git worktree list; git worktree remove ...)");
    }
    Ok(i32::from(failed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{AgentState, PaneStatus};

    fn rig() -> RigConfig {
        let config = Config::parse(
            r#"
            [[rig]]
            name = "review"
            cwd = "~/app"
            [[rig.seat]]
            name = "builder"
            run = "claude"
            prompt = "Implement it."
            worktree = true
            [[rig.seat]]
            name = "reviewer"
            run = "codex"
            cwd = "/srv/other"
            [[rig.seat]]
            name = "shell"
            "#,
        )
        .unwrap();
        config.rigs[0].clone()
    }

    #[test]
    fn a_seat_starts_where_it_says_or_where_the_rig_does() {
        let plans = plan(&rig(), Some("/here"), Some(Path::new("/home/me")));
        assert_eq!(plans[0].name, "review/builder");
        assert_eq!(plans[0].cwd.as_deref(), Some("/home/me/app"));
        assert_eq!(plans[0].run.as_deref(), Some("claude"));
        assert_eq!(plans[0].prompt.as_deref(), Some("Implement it."));
        assert!(plans[0].worktree);
        assert_eq!(plans[1].cwd.as_deref(), Some("/srv/other"));
        assert_eq!(plans[2].run, None);

        // A rig with no folder starts where the command was run.
        let mut bare = rig();
        bare.cwd = None;
        bare.seats[0].cwd = None;
        let plans = plan(&bare, Some("/here"), None);
        assert_eq!(plans[0].cwd.as_deref(), Some("/here"));
        let plans = plan(&bare, None, None);
        assert_eq!(plans[0].cwd, None);
    }

    #[test]
    fn a_seat_is_started_as_a_child_of_the_pane_that_brings_the_rig_up_and_of_none_when_no_pane_does() {
        let plans = plan(&rig(), Some("/here"), Some(Path::new("/home/me")));
        // A manager's pane brings the rig up: its seats are its children, named and started as always.
        let launch = seat_launch(&plans[0], Some("/work/builder".to_string()), Some(7));
        assert_eq!(launch.parent_pane, Some(7));
        assert_eq!((launch.name.as_deref(), launch.cwd.as_deref()), (Some("review/builder"), Some("/work/builder")));
        assert_eq!(launch.input.as_deref(), Some("claude\r"));
        assert_eq!(launch.idem, None);
        // A seat with no program starts a shell; one brought up from no pane (a shell outside Cursio, a schedule) has no parent.
        let shell = seat_launch(&plans[2], None, None);
        assert_eq!((shell.parent_pane, shell.input), (None, None));
    }

    #[test]
    fn the_home_folder_is_written_out_only_where_it_starts_a_path() {
        let home = Some(Path::new("/home/me"));
        assert_eq!(expand("~", home), "/home/me");
        assert_eq!(expand("~/app", home), "/home/me/app");
        assert_eq!(expand(" ~/app ", home), "/home/me/app");
        assert_eq!(expand("~other/app", home), "~other/app");
        assert_eq!(expand("/a/~/b", home), "/a/~/b");
        assert_eq!(expand("~/app", None), "~/app");
        assert_eq!(expand("~/app", Some(Path::new("/home/me/"))), "/home/me/app");
    }

    #[test]
    fn a_pane_is_a_seat_only_when_the_config_has_that_rig_and_that_seat() {
        let rigs = vec![rig()];
        let name = rigs[0].name.clone();
        let seat = rigs[0].seats[0].name.clone();
        assert_eq!(seat_of(&rigs, &pane_name(&name, &seat)), Some((name.as_str(), seat.as_str())));
        // However it is written.
        assert_eq!(
            seat_of(&rigs, &format!("  {}/{} ", name.to_uppercase(), seat.to_uppercase())),
            Some((name.as_str(), seat.as_str()))
        );
        assert_eq!(seat_of(&rigs, &format!("{name}/nobody")), None);
        assert_eq!(seat_of(&rigs, &format!("other/{seat}")), None);
        assert_eq!(seat_of(&rigs, &seat), None);
        assert_eq!(seat_of(&rigs, ""), None);
        assert_eq!(seat_of(&[], "a/b"), None);
    }

    #[test]
    fn a_pane_of_a_rig_is_called_after_the_rig_and_the_seat() {
        assert_eq!(pane_name("review", "builder"), "review/builder");
        assert!(pane_name(&"r".repeat(30), &"s".repeat(30)).chars().count() <= wire::MAX_NAME);
    }

    #[test]
    fn the_rig_asked_for_is_found_or_the_only_one() {
        let config = Config::parse("[[rig]]\nname=\"a\"\n[[rig]]\nname=\"b\"").unwrap();
        assert_eq!(pick(&config, Some(&"B".to_string())).unwrap().name, "b");
        assert!(pick(&config, Some(&"c".to_string())).unwrap_err().contains("a, b"));
        assert!(pick(&config, None).unwrap_err().contains("which rig"));
        let one = Config::parse("[[rig]]\nname=\"solo\"").unwrap();
        assert_eq!(pick(&one, None).unwrap().name, "solo");
        assert!(pick(&Config::default(), None).unwrap_err().contains("no rigs"));
    }

    #[test]
    fn the_table_says_which_seats_are_up() {
        let mut builder = PaneInfo {
            id: 1 << 20,
            pid: 5,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: "claude".into(),
            cwd: None,
            title: None,
            exited: None,
            status: Some(PaneStatus {
                state: AgentState::Working,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: None,
                subagents: Vec::new(),
                session: None,
                doing: None,
            }),
            name: Some("review/builder".into()),
            ports: Vec::new(),
            parent: None,
            children: Vec::new(),
            manager: false,
            tab: None,
        };
        let text = rig_table(&rig(), &vec![(String::new(), vec![builder.clone()])]);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "review  ~/app");
        assert!(lines[1].contains("builder") && lines[1].contains("working") && lines[1].contains("claude"), "{text}");
        assert!(lines[2].ends_with("down") && lines[2].contains("reviewer"), "{text}");
        // A pane whose program has ended is not a seat that is up.
        builder.exited = Some(0);
        assert!(rig_table(&rig(), &vec![(String::new(), vec![builder])]).lines().nth(1).unwrap().ends_with("down"));
    }

    fn far() -> (Config, RigConfig) {
        let config = Config::parse(
            r#"
            [[machine]]
            name = "devbox"
            host = "me@devbox"
            [[rig]]
            name = "far"
            machine = "devbox"
            cwd = "~/app"
            [[rig.seat]]
            name = "builder"
            run = "claude"
            worktree = true
            [[rig.seat]]
            name = "home"
            machine = ""
            run = "codex"
            [[rig.seat]]
            name = "other"
            machine = "build"
            "#,
        )
        .unwrap();
        let rig = config.rigs[0].clone();
        (config, rig)
    }

    #[test]
    fn a_seat_is_on_the_rigs_machine_unless_it_says_otherwise() {
        let (_, rig) = far();
        let machines: Vec<Option<&str>> = rig.seats.iter().map(|seat| rig.machine_of(seat)).collect();
        assert_eq!(machines, [Some("devbox"), None, Some("build")]);
        let plans = plan(&rig, Some("/here"), Some(Path::new("/home/me")));
        // Its folder is the other computer's: `~` is for it to write out.
        assert_eq!(plans[0].machine.as_deref(), Some("devbox"));
        assert_eq!(plans[0].cwd.as_deref(), Some("~/app"));
        // A seat brought back to this computer has this one's.
        assert_eq!(plans[1].machine, None);
        assert_eq!(plans[1].cwd.as_deref(), Some("/home/me/app"));
        // Where the command was run means nothing on another computer.
        let mut bare = rig.clone();
        bare.cwd = None;
        let plans = plan(&bare, Some("/here"), None);
        assert_eq!(plans[0].cwd, None);
        assert_eq!(plans[1].cwd.as_deref(), Some("/here"));
    }

    #[test]
    fn a_machine_that_is_not_set_up_is_said_before_anything_is_started() {
        let (config, rig) = far();
        let error = check_machines(&config, &rig).unwrap_err();
        assert!(error.contains("far/other") && error.contains("build") && error.contains("devbox"), "{error}");
        let mut fine = rig.clone();
        fine.seats.pop();
        assert!(check_machines(&config, &fine).is_ok());
        let none = Config::parse("[[rig]]\nname = \"x\"\nmachine = \"nowhere\"\n[[rig.seat]]\nname = \"a\"").unwrap();
        let error = check_machines(&none, &none.rigs[0]).unwrap_err();
        assert!(error.contains("none is set up"), "{error}");
    }

    #[test]
    fn the_machines_of_a_rig_are_each_once_with_this_computer_first() {
        let (_, rig) = far();
        assert_eq!(
            machines_of(&rig),
            [None, Some("devbox".to_string()), Some("build".to_string())]
        );
    }

    #[test]
    fn the_table_tells_each_seat_on_its_own_machine() {
        let (_, rig) = far();
        let pane = |id: u32, name: &str, process: &str| PaneInfo {
            id,
            pid: 5,
            cols: 80,
            rows: 24,
            scrollback: 100,
            process: process.into(),
            cwd: None,
            title: None,
            exited: None,
            status: None,
            name: Some(name.into()),
            ports: Vec::new(),
            parent: None,
            children: Vec::new(),
            manager: false,
            tab: None,
        };
        // A pane of that name on this computer is not the seat on the other.
        let panes: Panes = vec![
            (String::new(), vec![pane(1 << 20, "far/builder", "claude"), pane((1 << 20) + 1, "far/home", "codex")]),
            ("devbox".to_string(), vec![pane((1 << 20) + 7, "far/builder", "claude")]),
        ];
        let text = rig_table(&rig, &panes);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[1].contains("builder") && lines[1].contains(&format!("{}", (1 << 20) + 7)) && lines[1].ends_with("@devbox"), "{text}");
        assert!(lines[2].contains("home") && lines[2].contains("codex") && !lines[2].contains('@'), "{text}");
        assert!(lines[3].ends_with("down  @build"), "{text}");
    }

    /// Whether git failed for the one reason a place can give that is not the code's: it was
    /// refused its hooks folder, which it says as `.../.git/hooks/: Operation not permitted`
    /// (the sandbox of an agent protects those). Nothing else that git says is that.
    fn hooks_refused(said: &std::process::Output) -> bool {
        let stderr = String::from_utf8_lossy(&said.stderr);
        !said.status.success() && stderr.contains(".git/hooks") && stderr.contains("Operation not permitted")
    }

    /// A repository to work in, in a folder of its own. Where the place refuses git its hooks
    /// folder there is none to make: that is said, as `SKIPPED`, and the answer is `None`, so
    /// that the test ends. A repository that fails in any other way is the test's to fail on.
    fn repository(name: &str) -> Option<PathBuf> {
        let dir = std::env::temp_dir().join(format!("cursio-rig-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let top = dir.join("app");
        std::fs::create_dir_all(top.join("web")).unwrap();
        std::fs::write(top.join("web/file.txt"), "hello").unwrap();
        let output = |args: &[&str]| {
            // Nothing of the user's git settings is read or touched.
            Command::new("git")
                .arg("-C")
                .arg(&top)
                .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "init.defaultBranch=main"])
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .output()
                .unwrap()
        };
        let run = |args: &[&str]| {
            let status = output(args);
            assert!(status.status.success(), "{args:?}: {}", String::from_utf8_lossy(&status.stderr));
        };
        let init = output(&["init", "-q"]);
        if hooks_refused(&init) {
            let test = std::thread::current();
            println!("SKIPPED: {}: git is refused its hooks folder here (Operation not permitted)", test.name().unwrap_or("a test"));
            let _ = std::fs::remove_dir_all(&dir);
            return None;
        }
        assert!(init.status.success(), "init: {}", String::from_utf8_lossy(&init.stderr));
        run(&["add", "."]);
        run(&["commit", "-q", "-m", "first"]);
        Some(top.canonicalize().unwrap())
    }

    #[test]
    fn a_seat_gets_a_worktree_beside_the_repository_and_keeps_it() {
        let Some(top) = repository("worktree") else { return };
        let start = top.join("web");
        let made = ensure_worktree(&start, "review", "builder").unwrap();
        let wanted = top.parent().unwrap().join("app.cursio/review-builder");
        // The same place in the worktree as in the repository.
        assert_eq!(made, wanted.join("web"));
        assert!(wanted.join("web/file.txt").exists());
        assert!(wanted.join(".git").exists());
        let branches = git(&top, &["branch", "--list", "cursio/review-builder"]).unwrap();
        assert!(branches.contains("cursio/review-builder"), "{branches}");

        // Again: the same folder, nothing made twice.
        assert_eq!(ensure_worktree(&start, "review", "builder").unwrap(), made);
        // A second seat has a second folder, and a branch of its own.
        let other = ensure_worktree(&top, "review", "reviewer").unwrap();
        assert_eq!(other, top.parent().unwrap().join("app.cursio/review-reviewer"));

        // The folder was removed but the branch is still there: the branch is used.
        git(&top, &["worktree", "remove", "--force", wanted.to_str().unwrap()]).unwrap();
        assert_eq!(ensure_worktree(&top, "review", "builder").unwrap(), wanted);
        assert!(wanted.join(".git").exists());

        // Not a repository: said so, not made up.
        let outside = std::env::temp_dir().join(format!("cursio-rig-outside-{}", std::process::id()));
        std::fs::create_dir_all(&outside).unwrap();
        let error = ensure_worktree(&outside, "review", "builder").unwrap_err();
        assert!(error.contains("not in a git repository"), "{error}");
        let _ = std::fs::remove_dir_all(&outside);
        let _ = std::fs::remove_dir_all(top.parent().unwrap());
    }
}
