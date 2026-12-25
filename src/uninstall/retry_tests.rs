//! Tests only: what a take-out that is cut off half way, or changed under its hands, leaves behind, and what a second try is for (`omitted`). The machine is in memory (`Sim`: what each agent has of
//! Cursio's, which of its parts refuse to go, whether the session server and the login item are on, and every ask in the order it came) and the steps run through `Runner`, the one that the sheets of
//! Settings use. Where the link of the command is looked at (the tests for a Unix only, as the link is), the disk is a throwaway home of the test's own with links made in it, and one that refuses what the
//! test says. No test takes a real thing away, ends a real server, runs an agent's program or touches a project of a person: what a person has is files of the test, which every run is shown to leave as
//! they were.
//!
//! The step of the completions reads the environment (where `XDG_DATA_HOME` says the scripts are), so the runs here leave it out and tick it as one with nothing to do, as `steps_tests` leaves it out.

use super::*;
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[cfg(unix)]
use super::steps_tests::{Inside, world};
#[cfg(unix)]
use std::collections::BTreeMap;
#[cfg(unix)]
use std::rc::Rc;

/// A disk that finds nothing and changes nothing, for the runs of the four steps about the agents: they never look at it.
struct Nowhere;

impl Disk for Nowhere {
    fn entry(&self, _dir: &Path) -> Entry {
        Entry::Nothing
    }

    fn writable(&self, _dir: &Path) -> bool {
        false
    }

    fn link(&self, _to: &Path, _at: &Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }

    fn unlink(&self, _at: &Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }

    fn make_dir(&self, _dir: &Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }

    fn mine(&self, _dir: &Path) -> bool {
        false
    }
}

fn nowhere() -> Host {
    Host {
        gathered: Gathered { binary: None, path: Some(Vec::new()), home: PathBuf::from("/nowhere/home") },
        disk: Box::new(Nowhere),
        data: PathBuf::from("/nowhere/data"),
        settings: PathBuf::from("/nowhere/settings"),
        pane_bin: None,
        pictures: None,
        app: None,
    }
}

fn has(agent: VendorId, hooks: bool, skill: bool, tools: bool, status_line: bool) -> Has {
    Has { agent, hooks, skill, tools, status_line }
}

/// A machine in memory, with the hands that a window has for the four steps about the agents: a part that is asked for goes out of its agent unless it is among the ones that refuse (a file that is shut, a
/// list that cannot be edited), and then the step says so for that agent. What was asked for is kept, step and agent, in order. The power can go out at an ask (`cut_after`): the step is cut off there.
struct Sim {
    agents: RefCell<Vec<Has>>,
    shut: RefCell<Vec<(usize, VendorId)>>,
    cut_after: Cell<Option<usize>>,
    asked: RefCell<Vec<(usize, VendorId)>>,
    /// What the login item and the session server were told, in order.
    events: RefCell<Vec<String>>,
    server_up: Cell<bool>,
    login_on: Cell<bool>,
}

impl Sim {
    fn new(agents: &[Has]) -> Sim {
        Sim {
            agents: RefCell::new(agents.to_vec()),
            shut: RefCell::new(Vec::new()),
            cut_after: Cell::new(None),
            asked: RefCell::new(Vec::new()),
            events: RefCell::new(Vec::new()),
            server_up: Cell::new(true),
            login_on: Cell::new(true),
        }
    }

    /// The part that step `at` takes out of `agent` refuses to go.
    fn refuses(&self, at: usize, agent: VendorId) {
        self.shut.borrow_mut().push((at, agent));
    }

    /// The person mends what was shut.
    fn mends(&self) {
        self.shut.borrow_mut().clear();
    }

    /// An agent has parts of Cursio's that it did not have: a new agent, or a new part of one that is there.
    fn gains(&self, new: Has) {
        let mut agents = self.agents.borrow_mut();
        match agents.iter_mut().find(|has| has.agent == new.agent) {
            Some(has) => {
                has.hooks |= new.hooks;
                has.skill |= new.skill;
                has.tools |= new.tools;
                has.status_line |= new.status_line;
            }
            None => agents.push(new),
        }
    }

    /// The person takes everything of Cursio's out of an agent by hand.
    fn by_hand(&self, agent: VendorId) {
        self.agents.borrow_mut().retain(|has| has.agent != agent);
    }

    fn asked(&self) -> Vec<(usize, VendorId)> {
        self.asked.borrow().clone()
    }

    #[cfg(unix)]
    fn events(&self) -> Vec<String> {
        self.events.borrow().clone()
    }

    /// What an agent has of Cursio's now, even when that is nothing.
    fn has(&self, agent: VendorId) -> Option<Has> {
        self.agents.borrow().iter().find(|has| has.agent == agent).copied()
    }
}

impl Outside for Sim {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn verb(&self, words: &[String]) -> i32 {
        panic!("a sheet never runs a step as the command line does: {words:?}")
    }

    fn server(&self) -> Server {
        if self.server_up.get() { Server::Running { panes: 3 } } else { Server::NotRunning }
    }

    fn end_server(&self) -> Result<(), String> {
        self.events.borrow_mut().push("end server".to_string());
        self.server_up.set(false);
        Ok(())
    }

    fn in_a_pane(&self) -> bool {
        false
    }

    fn login_item(&self) -> Login {
        if self.login_on.get() { Login::On } else { Login::Off }
    }

    fn login_item_off(&self) -> Result<Login, String> {
        self.events.borrow_mut().push("login item off".to_string());
        self.login_on.set(false);
        Ok(Login::Off)
    }

    fn agents_have(&self) -> Vec<Has> {
        self.agents.borrow().iter().copied().filter(Has::any).collect()
    }

    fn agents_step(&self, at: usize, plan: &[Has]) -> Option<Vec<Trouble>> {
        let mut trouble = Vec::new();
        for whom in plan.iter().filter(|has| has.at(at)) {
            if self.cut_after.get() == Some(self.asked.borrow().len()) {
                panic!("the power went out");
            }
            self.asked.borrow_mut().push((at, whom.agent));
            if self.shut.borrow().contains(&(at, whom.agent)) {
                trouble.push(Trouble { agent: whom.agent, text: format!("{:?}: its file is shut", whom.agent) });
                continue;
            }
            // What is taken out is whatever the agent has of that part, as a real take-out does: the plan only says whom to ask.
            if let Some(has) = self.agents.borrow_mut().iter_mut().find(|has| has.agent == whom.agent) {
                match at {
                    0 => has.hooks = false,
                    1 => has.skill = false,
                    2 => has.tools = false,
                    _ => has.status_line = false,
                }
            }
        }
        Some(trouble)
    }
}

/// What a sheet does at its press: each step in order up to `upto` (4 for the sheet of the agents, 8 for the sheet of the Mac), each for the agents of `plan`, as a job of its own. The step of the
/// completions is ticked as one with nothing to do, which keeps each tick at the place of its step.
fn run(host: &Host, sim: &Sim, plan: &[Has], upto: usize) -> Vec<Ran> {
    let runner = Runner::new(host, sim);
    (0..upto).map(|at| if at == COMPLETIONS_AT { Ran { came: Came::Nothing, trouble: Vec::new(), lines: Vec::new() } } else { runner.step(at, plan) }).collect()
}

/// What the press of `Try again` does: what the agents have is read again, and each step that could not be done is run once more for the agents that `omitted` names, its new outcome standing where the
/// old one stood. What was run, by step and agent.
fn try_again(host: &Host, sim: &Sim, ticks: &mut [Ran]) -> Vec<(usize, Vec<VendorId>)> {
    let runner = Runner::new(host, sim);
    let mut tried = Vec::new();
    for (at, plan) in omitted(ticks, &sim.agents_have()) {
        tried.push((at, plan.iter().map(|has| has.agent).collect()));
        ticks[at] = runner.step(at, &plan);
    }
    tried
}

fn failed_at(ticks: &[Ran]) -> Vec<usize> {
    ticks.iter().enumerate().filter(|(_, ran)| matches!(ran.came, Came::Failed(_))).map(|(at, _)| at).collect()
}

// ---- who a second try is for ---------------------------------------------------------------------------------------------------------

#[test]
fn a_try_again_asks_for_the_steps_that_failed_and_only_the_agents_that_could_not_be_taken_out() {
    let plan = [has(VendorId::Claude, true, true, true, true), has(VendorId::Codex, true, false, true, false), has(VendorId::Cursor, true, false, false, false)];
    let sim = Sim::new(&plan);
    for (at, agent) in [(0, VendorId::Codex), (0, VendorId::Cursor), (2, VendorId::Codex)] {
        sim.refuses(at, agent);
    }
    let host = nowhere();
    let mut ticks = run(&host, &sim, &plan, AGENT_STEPS);
    assert_eq!(failed_at(&ticks), [0, 2], "{ticks:?}");
    assert_eq!(ticks[0].trouble.iter().map(|one| one.agent).collect::<Vec<_>>(), [VendorId::Codex, VendorId::Cursor]);
    assert_eq!(sim.has(VendorId::Claude).map(|has| has.any()), Some(false), "Claude Code is out of everything");
    let first = sim.asked();
    assert_eq!(
        first,
        [
            (0, VendorId::Claude),
            (0, VendorId::Codex),
            (0, VendorId::Cursor),
            (1, VendorId::Claude),
            (2, VendorId::Claude),
            (2, VendorId::Codex),
            (3, VendorId::Claude)
        ],
        "every part that the plan named was asked for once"
    );
    // The person mends the files and presses Try again.
    sim.mends();
    let tried = try_again(&host, &sim, &mut ticks);
    assert_eq!(tried, [(0, vec![VendorId::Codex, VendorId::Cursor]), (2, vec![VendorId::Codex])], "the two steps that failed, each for the agents it said it could not take Cursio out of");
    assert_eq!(
        sim.asked()[first.len()..],
        [(0, VendorId::Codex), (0, VendorId::Cursor), (2, VendorId::Codex)],
        "Claude Code is out and is not asked again, and the steps that were done do not run again"
    );
    assert!(ticks.iter().all(|ran| ran.came == Came::Done), "{ticks:?}");
    assert!(sim.agents_have().is_empty());
}

#[test]
fn an_agent_that_was_taken_out_meanwhile_is_not_asked_for_again_and_its_step_ends_with_nothing_to_do() {
    let plan = [has(VendorId::Claude, true, false, false, false), has(VendorId::Codex, true, false, false, false)];
    let sim = Sim::new(&plan);
    sim.refuses(0, VendorId::Codex);
    let host = nowhere();
    let mut ticks = run(&host, &sim, &plan, AGENT_STEPS);
    assert_eq!(failed_at(&ticks), [0]);
    let first = sim.asked();
    // The person takes Cursio out of Codex by hand while the sheet waits.
    sim.by_hand(VendorId::Codex);
    let tried = try_again(&host, &sim, &mut ticks);
    assert_eq!(tried, [(0, Vec::new())], "the step is tried, for nobody");
    assert_eq!(ticks[0].came, Came::Nothing);
    assert!(ticks[0].trouble.is_empty());
    assert_eq!(sim.asked(), first, "nothing was asked a second time");
}

#[test]
fn what_gained_something_of_cursios_after_the_plan_was_confirmed_is_left_alone_by_a_try_again() {
    let plan = [has(VendorId::Claude, true, false, true, false), has(VendorId::Codex, false, false, true, false)];
    let sim = Sim::new(&plan);
    sim.refuses(2, VendorId::Codex);
    let host = nowhere();
    let mut ticks = run(&host, &sim, &plan, AGENT_STEPS);
    assert_eq!(failed_at(&ticks), [2]);
    let first = sim.asked();
    // While the sheet waits: an agent that was never in the plan gets Cursio's hooks and tools, Claude Code gets its tools again (a part that the step had taken out of it), Codex gets hooks (a part
    // that no step failed at), and the list that was refused is mended.
    let gemini = has(VendorId::Gemini, true, false, true, false);
    sim.gains(gemini);
    sim.gains(has(VendorId::Claude, false, false, true, false));
    sim.gains(has(VendorId::Codex, true, false, false, false));
    sim.mends();
    let now = sim.agents_have();
    assert!(now.contains(&gemini) && now.iter().any(|one| one.agent == VendorId::Claude && one.tools), "all of it is there when the try is made: {now:?}");
    let tried = try_again(&host, &sim, &mut ticks);
    assert_eq!(tried, [(2, vec![VendorId::Codex])], "only the step that failed, only for the agent that it failed for");
    assert_eq!(sim.asked()[first.len()..], [(2, VendorId::Codex)]);
    assert_eq!(sim.has(VendorId::Gemini), Some(gemini), "an agent that the person was never shown is not touched");
    assert_eq!(sim.has(VendorId::Claude).map(|has| has.tools), Some(true), "a step that was done for an agent is not run for it again");
    assert_eq!(sim.has(VendorId::Codex), Some(has(VendorId::Codex, true, false, false, false)), "the list that failed is out, and a part that no step failed at is left");
    assert_eq!(ticks[2].came, Came::Done);
}

// ---- a take-out that is cut off -----------------------------------------------------------------------------------------------------

#[test]
fn a_take_out_that_is_cut_off_in_the_middle_of_a_step_is_finished_by_the_next_one_and_nothing_is_asked_twice() {
    let plan = [has(VendorId::Claude, true, true, true, true), has(VendorId::Codex, true, true, true, false), has(VendorId::Cursor, true, false, false, false)];
    let sim = Sim::new(&plan);
    let host = nowhere();
    // The power goes out at the third ask: the hooks of Claude Code and of Codex are out, those of Cursor Agent are what the cut came at.
    sim.cut_after.set(Some(2));
    let cut = catch_unwind(AssertUnwindSafe(|| run(&host, &sim, &plan, AGENT_STEPS)));
    assert!(cut.is_err(), "the cut came");
    assert_eq!(sim.asked(), [(0, VendorId::Claude), (0, VendorId::Codex)]);
    assert_eq!(sim.has(VendorId::Claude).map(|has| has.hooks), Some(false));
    assert_eq!(sim.has(VendorId::Codex).map(|has| has.hooks), Some(false));
    assert_eq!(sim.has(VendorId::Cursor).map(|has| has.hooks), Some(true), "what the cut came before is as it was");
    // The sheet is gone. The next one reads what is there and runs every step from the first.
    sim.cut_after.set(None);
    let left = sim.agents_have();
    assert_eq!(left.len(), 3, "every agent still has something: {left:?}");
    let ticks = run(&host, &sim, &left, AGENT_STEPS);
    assert!(ticks.iter().all(|ran| ran.came == Came::Done), "{ticks:?}");
    let asked = sim.asked();
    for pair in [
        (0, VendorId::Claude),
        (0, VendorId::Codex),
        (0, VendorId::Cursor),
        (1, VendorId::Claude),
        (1, VendorId::Codex),
        (2, VendorId::Claude),
        (2, VendorId::Codex),
        (3, VendorId::Claude),
    ] {
        assert_eq!(asked.iter().filter(|one| **one == pair).count(), 1, "{pair:?} was asked for once, in the cut run or the one after it: {asked:?}");
    }
    assert_eq!(asked.len(), 8, "and nothing else was asked: {asked:?}");
    assert!(sim.agents_have().is_empty());
}

// ---- the sheet of the Mac: the link, the login item and the server ------------------------------------------------------------------

#[cfg(unix)]
fn still_there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// The home of `world`, but for the links that it will not take away (a folder that is not the person's to write in), and every take-away that it was asked for, in order. Both lists are held by the
/// test as well, to mend what is refused and to read what was asked.
#[cfg(unix)]
struct Shut {
    inside: Inside,
    refused: Paths,
    tried: Paths,
}

/// A list of places that the test and its disk both hold (a named type, so that clippy's `type_complexity` has nothing to say).
#[cfg(unix)]
type Paths = Rc<RefCell<Vec<PathBuf>>>;

#[cfg(unix)]
impl Disk for Shut {
    fn entry(&self, dir: &Path) -> Entry {
        self.inside.entry(dir)
    }

    fn writable(&self, dir: &Path) -> bool {
        self.inside.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> std::io::Result<()> {
        self.inside.link(to, at)
    }

    fn unlink(&self, at: &Path) -> std::io::Result<()> {
        self.tried.borrow_mut().push(at.to_path_buf());
        if self.refused.borrow().contains(&at.to_path_buf()) { Err(std::io::ErrorKind::PermissionDenied.into()) } else { self.inside.unlink(at) }
    }

    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        self.inside.make_dir(dir)
    }

    fn mine(&self, dir: &Path) -> bool {
        self.inside.mine(dir)
    }
}

/// A second link of Cursio's, in `~/bin`, which the disk will not take away, beside the one in `~/.local/bin` that `world` made. Returns that second link, the links that are refused and what was asked
/// of the disk.
#[cfg(unix)]
fn with_a_second_link_that_is_refused(host: &mut Host) -> (PathBuf, Paths, Paths) {
    let second = host.home().join("bin").join("cursio");
    std::fs::create_dir_all(second.parent().unwrap()).unwrap();
    crate::os_fs::symlink(host.gathered.binary.as_ref().expect("the program of the app"), &second).unwrap();
    host.gathered.path = Some(vec![host.home().join(".local").join("bin"), host.home().join("bin")]);
    let (refused, tried) = (Rc::new(RefCell::new(vec![second.clone()])), Rc::new(RefCell::new(Vec::new())));
    host.disk = Box::new(Shut { inside: Inside(host.home().to_path_buf()), refused: refused.clone(), tried: tried.clone() });
    (second, refused, tried)
}

#[cfg(unix)]
#[test]
fn a_link_that_was_refused_is_tried_again_alone_and_the_link_that_went_is_not_asked_for_again() {
    let (_scratch, mut host, first_link) = world("retry-link");
    let (second, refused, tried) = with_a_second_link_that_is_refused(&mut host);
    let sim = Sim::new(&[]);
    let mut ticks = run(&host, &sim, &[], STEPS.len());
    assert_eq!(failed_at(&ticks), [LINK_AT], "{ticks:?}");
    assert!(!still_there(&first_link) && still_there(&second), "one link went and the refused one is as it was");
    assert_eq!(*tried.borrow(), [first_link.clone(), second.clone()]);
    assert_eq!(first_run::read(&host.data), Some(Marker::Removed), "one link went, so Cursio does not make it again by itself");
    assert_eq!(sim.events(), ["login item off", "end server"], "the steps after the link ran whatever the link did");
    // The person mends the folder and presses Try again.
    refused.borrow_mut().clear();
    let tried_again = omitted(&ticks, &sim.agents_have());
    assert_eq!(tried_again, [(LINK_AT, Vec::new())], "the link, which looks at what is there when it runs");
    ticks[LINK_AT] = Runner::new(&host, &sim).step(LINK_AT, &[]);
    assert_eq!(ticks[LINK_AT].came, Came::Done, "{:?}", ticks[LINK_AT]);
    assert!(!still_there(&second));
    assert_eq!(*tried.borrow(), [first_link, second.clone(), second], "the link that had gone was not asked for again; the refused one was asked for twice");
    assert_eq!(sim.events(), ["login item off", "end server"], "the login item and the server were not touched a second time");
    assert_eq!(first_run::read(&host.data), Some(Marker::Removed));
}

#[cfg(unix)]
#[test]
fn a_run_of_the_mac_that_ends_after_the_link_is_finished_by_the_next_without_doing_a_step_twice() {
    let (_scratch, host, link) = world("retry-cut");
    let plan = [has(VendorId::Claude, true, false, true, false), has(VendorId::Codex, false, false, true, false)];
    let sim = Sim::new(&plan);
    sim.refuses(2, VendorId::Codex);
    // The first sheet is put away after the link of the command: the login item and the server were not reached, and Codex's list was refused.
    let ticks = run(&host, &sim, &plan, LINK_AT + 1);
    assert_eq!(failed_at(&ticks), [2], "{ticks:?}");
    assert!(!still_there(&link) && sim.events().is_empty(), "the link went, and the steps after it were not reached: {:?}", sim.events());
    let first = sim.asked();
    // The next sheet is opened once the person has mended the list: what the agents have is read again, and every step runs from the first.
    sim.mends();
    let left = sim.agents_have();
    assert_eq!(left, [has(VendorId::Codex, false, false, true, false)], "only what is left is in the plan");
    let ticks = run(&host, &sim, &left, STEPS.len());
    let came: Vec<&Came> = ticks.iter().map(|ran| &ran.came).collect();
    assert_eq!(
        came,
        [&Came::Nothing, &Came::Nothing, &Came::Done, &Came::Nothing, &Came::Nothing, &Came::Nothing, &Came::Done, &Came::Done],
        "what was done has nothing to do; the list of Codex, the login item and the server are done"
    );
    assert_eq!(sim.asked()[first.len()..], [(2, VendorId::Codex)], "only the list that was refused was asked for again");
    assert_eq!(sim.events(), ["login item off", "end server"], "each once, over both sheets");
}

#[cfg(unix)]
#[test]
fn retry_leaves_a_link_to_an_install_that_cannot_be_checked() {
    let (_scratch, mut host, first) = world("retry-unreadable");
    let (second, refused, tried) = with_a_second_link_that_is_refused(&mut host);
    let sim = Sim::new(&[]);
    let mut ticks = run(&host, &sim, &[], STEPS.len());
    assert_eq!(failed_at(&ticks), [LINK_AT]);
    assert!(!still_there(&first) && still_there(&second));

    // The failed link now belongs to a different copy. A loop makes the target unreadable even for a test
    // running with permission to read every file. An unreadable target is not proof that the app is gone.
    let other = host.home().join("Applications/Cursio Beta.app/Contents/MacOS/cursio");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    crate::os_fs::symlink(&other, &other).unwrap();
    std::fs::remove_file(&second).unwrap();
    crate::os_fs::symlink(&other, &second).unwrap();
    refused.borrow_mut().clear();
    assert_eq!(try_again(&host, &sim, &mut ticks), [(LINK_AT, Vec::new())]);
    assert_eq!(ticks[LINK_AT].came, Came::Skipped, "{:?}", ticks[LINK_AT]);
    assert!(!ticks[LINK_AT].lines.is_empty());
    assert_eq!(std::fs::read_link(&second).unwrap(), other);
    assert_eq!(*tried.borrow(), [first, second]);
    assert_eq!(sim.events(), ["login item off", "end server"]);
    assert!(try_again(&host, &sim, &mut ticks).is_empty());
}

#[cfg(unix)]
#[test]
fn a_link_that_became_somebody_elses_before_the_try_is_left_where_it_is() {
    for becomes in ["a link to another program", "a plain file"] {
        let (_scratch, mut host, _first_link) = world("retry-changed");
        let (second, refused, tried) = with_a_second_link_that_is_refused(&mut host);
        let sim = Sim::new(&[]);
        let ticks = run(&host, &sim, &[], STEPS.len());
        assert_eq!(failed_at(&ticks), [LINK_AT], "{becomes}: {ticks:?}");
        let asked = tried.borrow().len();
        // Before the try the person puts the refused link away and something that is not Cursio's stands in its place.
        std::fs::remove_file(&second).unwrap();
        if becomes == "a plain file" {
            std::fs::write(&second, "#!/bin/sh\nexit 0\n").unwrap();
        } else {
            let other = host.home().join("tools").join("other");
            std::fs::create_dir_all(other.parent().unwrap()).unwrap();
            crate::testkit::stage::executable(&other, "#!/bin/sh\nexit 0\n");
            crate::os_fs::symlink(&other, &second).unwrap();
        }
        refused.borrow_mut().clear();
        let before = std::fs::read_link(&second).ok();
        let ran = Runner::new(&host, &sim).step(LINK_AT, &[]);
        assert_eq!(ran.came, Came::Nothing, "{becomes}: nothing of Cursio's is left to take away: {ran:?}");
        assert_eq!(tried.borrow().len(), asked, "{becomes}: the disk was not even asked to take it away");
        assert!(still_there(&second) && std::fs::read_link(&second).ok() == before, "{becomes}: what stands there now is left as it is");
    }
}

// ---- what stays: the size said before and the size after, and what the person has --------------------------------------------------

/// Every path under `root`, with what it holds: a file's text, a link's target, a folder by its name.
#[cfg(unix)]
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap_or(&path).display().to_string();
            match std::fs::symlink_metadata(&path) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    out.insert(name, format!("link to {}", std::fs::read_link(&path).map(|to| to.display().to_string()).unwrap_or_default()));
                }
                Ok(meta) if meta.is_dir() => {
                    out.insert(name, "folder".to_string());
                    walk(&path, root, out);
                }
                Ok(_) => {
                    out.insert(name, format!("file: {}", std::fs::read_to_string(&path).unwrap_or_default()));
                }
                Err(_) => {}
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[cfg(unix)]
#[test]
fn the_size_said_before_the_press_is_the_size_after_the_steps_but_for_the_one_mark_that_a_removal_writes_and_nothing_of_a_person_changes() {
    let (scratch, host, link) = world("retry-sizes");
    // What a person has, in files of the test: a project with its history, a checkpoint and the Worktree of a Task, the settings and a plugin of Cursio, a history of Threads in its state folder and a picture.
    let theirs = [
        ("projects/app/src/main.rs", "fn main() {}\n".to_string()),
        ("projects/app/.git/HEAD", "ref: refs/heads/main\n".to_string()),
        ("projects/app/.git/refs/cursio/checkpoints/t1", "0123456789abcdef0123456789abcdef01234567\n".to_string()),
        ("projects/app-worktrees/task/notes.txt", "work in progress\n".to_string()),
        ("home/.config/cursio/config.toml", "theme = \"dark\"\n".to_string()),
        ("home/.config/cursio/plugins/one/plugin.lua", "return {}\n".to_string()),
        ("home/.claude/settings.json.cursio-backup", "{}\n".to_string()),
        ("data/history/threads.jsonl", "x".repeat(5000)),
        ("home/pictures/point.png", "p".repeat(300)),
    ];
    for (name, text) in &theirs {
        let path = scratch.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
    }
    let sim = Sim::new(&[has(VendorId::Claude, true, true, true, true), has(VendorId::Codex, true, false, true, false)]);
    let folders = |host: &Host| [host.settings.clone(), host.data.clone(), host.pictures.clone().unwrap(), host.app.clone().unwrap()];
    let bytes = |host: &Host| folders(host).iter().map(|folder| measure(folder, MOST_ENTRIES)).collect::<Vec<_>>();
    let (card_before, bytes_before, files_before) = (stays(&host), bytes(&host), snapshot(&scratch));
    assert!(bytes_before.iter().all(|(_, whole)| *whole) && bytes_before[1].0 >= 5000, "{bytes_before:?}");
    // The steps run, as the sheet of the Mac runs them.
    let plan = sim.agents_have();
    let ticks = run(&host, &sim, &plan, STEPS.len());
    assert!(ticks.iter().all(|ran| !matches!(ran.came, Came::Failed(_))), "{ticks:?}");
    assert!(!still_there(&link), "the link went");
    let (card_after, bytes_after, files_after) = (stays(&host), bytes(&host), snapshot(&scratch));
    // What the card said would stay, to the byte: the folders that stay hold what they held, and the state folder holds one small file more, the mark that Cursio does not make the link again.
    let mark = first_run::file(&host.data);
    assert_eq!(first_run::read(&host.data), Some(Marker::Removed));
    let mark_bytes = std::fs::metadata(&mark).unwrap().len();
    let estimated: u64 = bytes_before.iter().map(|(bytes, _)| bytes).sum();
    let completed: u64 = bytes_after.iter().map(|(bytes, _)| bytes).sum();
    assert_eq!(completed, estimated + mark_bytes, "{bytes_before:?} then {bytes_after:?}");
    assert_eq!(bytes_after.iter().map(|(_, whole)| *whole).collect::<Vec<_>>(), bytes_before.iter().map(|(_, whole)| *whole).collect::<Vec<_>>());
    assert_eq!(card_before.len(), card_after.len());
    let state = Some(command_link::shown(&host.data, Some(host.home())));
    for (was, is) in card_before.iter().zip(&card_after) {
        assert_eq!((was.what, &was.shown, &was.away), (is.what, &is.shown, &is.away), "the same rows, in the same places, with the same way to take them away");
        if was.shown != state {
            assert_eq!(was.size, is.size, "{}: what the card said before the press is what it says after the steps", was.what);
        }
    }
    // Of everything on the disk of the test, the link went and the mark came, and not one file of the person's changed, went or was added to.
    let relative = |path: &Path| path.strip_prefix(&*scratch).unwrap().display().to_string();
    let changed: Vec<&String> = files_before.keys().filter(|name| files_after.get(*name) != files_before.get(*name)).collect();
    let added: Vec<&String> = files_after.keys().filter(|name| !files_before.contains_key(*name)).collect();
    assert_eq!(changed, [&relative(&link)]);
    assert_eq!(added, [&relative(&mark)]);
    for (name, text) in &theirs {
        assert_eq!(files_after.get(*name), Some(&format!("file: {text}")), "{name} is the person's and was left as it was");
    }
}

#[test]
fn what_the_steps_take_is_only_cursios_own_and_every_place_of_a_project_or_a_person_is_a_row_that_stays() {
    let taken: Vec<&str> = PLACES.iter().filter(|row| row.after == After::Taken).map(|row| row.key).collect();
    assert_eq!(taken, ["completions", "tools", "status-line", "login-item"], "a place that a step takes away is Cursio's own: a new one is a decision, and it is said here");
    for key in ["settings", "state", "backups", "agent-keys", "checkpoints", "worktrees", "far-builds", "pictures", "app"] {
        let row = PLACES.iter().find(|row| row.key == key).unwrap_or_else(|| panic!("`{key}` is not a row"));
        assert_eq!(row.after, After::Stays, "{key} is the person's and stays");
    }
    for key in ["checkpoints", "worktrees"] {
        let row = PLACES.iter().find(|row| row.key == key).unwrap();
        assert!(matches!(row.place, Place::Spread), "the projects of a person are named, and never looked into or measured: {key}");
    }
}
