//! Tests only: the steps of `cursio uninstall` as a window runs them, one at a time (`Runner`): which steps are about the agents, that a window with hands of its own for them is asked
//! for each in its turn and no verb of the command line runs, that one with none runs the verbs, how a step ends (done, nothing to do, left to the person, not done) and what it said.
//! Everything that reaches beyond a test's own values is a stand-in that records what it was asked: no test ends a real server, switches a real login item off or edits a real
//! agent's file. The step of the completions and the step of the link read a disk, so they are run by `steps_tests` on a home of its own and not here.

use super::*;
use std::cell::RefCell;

/// A disk that finds nothing and changes nothing: the steps that these tests run never look at it.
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

fn host() -> Host {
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

/// What a window answers for the steps about the agents, or nothing of its own (`own_hands` false: the steps are the verbs of the command line then), and how the rest stands.
struct Stand {
    events: RefCell<Vec<String>>,
    own_hands: bool,
    /// What the steps about the agents say went wrong: the step it is said at, and what.
    trouble: Vec<(usize, Trouble)>,
    /// The exit code of every verb that is run.
    code: i32,
    server: Server,
    in_a_pane: bool,
}

impl Stand {
    fn new(own_hands: bool) -> Stand {
        Stand { events: RefCell::new(Vec::new()), own_hands, trouble: Vec::new(), code: 0, server: Server::NotRunning, in_a_pane: false }
    }

    fn events(&self) -> Vec<String> {
        self.events.borrow().clone()
    }
}

impl Outside for Stand {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        self.events.borrow_mut().push("zsh asked".to_string());
        Vec::new()
    }

    fn verb(&self, words: &[String]) -> i32 {
        self.events.borrow_mut().push(format!("verb {}", words.join(" ")));
        self.code
    }

    fn server(&self) -> Server {
        self.server.clone()
    }

    fn end_server(&self) -> Result<(), String> {
        self.events.borrow_mut().push("end server".to_string());
        Ok(())
    }

    fn in_a_pane(&self) -> bool {
        self.in_a_pane
    }

    fn login_item(&self) -> Login {
        Login::NotHere
    }

    fn login_item_off(&self) -> Result<Login, String> {
        Ok(Login::NotHere)
    }

    fn agents_step(&self, at: usize, plan: &[Has]) -> Option<Vec<Trouble>> {
        if !self.own_hands {
            return None;
        }
        self.events.borrow_mut().push(format!("agents step {at} for {}", plan.iter().filter(|has| has.at(at)).count()));
        Some(self.trouble.iter().filter(|(step, _)| *step == at).map(|(_, trouble)| trouble.clone()).collect())
    }
}

fn has(agent: VendorId, hooks: bool, skill: bool, tools: bool, status_line: bool) -> Has {
    Has { agent, hooks, skill, tools, status_line }
}

/// The step that runs this line of the command, by its place in the list.
fn step_of(how: &str) -> usize {
    STEPS.iter().position(|step| step.how == how).unwrap_or_else(|| panic!("no step runs `{how}`"))
}

#[test]
fn the_first_four_steps_are_the_ones_about_the_agents_and_the_completions_are_the_first_that_is_not() {
    let how: Vec<&str> = STEPS.iter().map(|step| step.how).collect();
    assert_eq!(
        how[..AGENT_STEPS],
        ["cursio hooks uninstall", "cursio library uninstall cursio", "cursio mcp uninstall", "cursio hooks uninstall claude --usage"],
        "the hooks, the skill link, the tools and Claude Code's status line, in the order of section 8 of the install guide"
    );
    assert_eq!(how[AGENT_STEPS], "cursio completions uninstall", "the first step that is not about the agents");
    assert_eq!(titles().len(), STEPS.len());
    assert!(titles().iter().all(|title| !title.is_empty()));
}

#[test]
fn what_an_agent_has_is_read_by_the_step_that_takes_it_out_and_an_agent_with_nothing_has_none() {
    let all = has(VendorId::Claude, true, true, true, true);
    assert!((0..AGENT_STEPS).all(|at| all.at(at)) && all.any());
    let none = has(VendorId::Codex, false, false, false, false);
    assert!((0..AGENT_STEPS).all(|at| !none.at(at)) && !none.any());
    let tools_only = has(VendorId::Cursor, false, false, true, false);
    assert_eq!((0..AGENT_STEPS).filter(|at| tools_only.at(*at)).collect::<Vec<_>>(), [step_of("cursio mcp uninstall")]);
    assert!(!all.at(AGENT_STEPS), "a step that is not about the agents has nothing to take out of one");
}

#[test]
fn a_window_that_has_hands_for_the_agents_is_asked_for_each_step_in_its_turn_and_no_verb_of_the_command_line_runs() {
    let stand = Stand::new(true);
    let host = host();
    let runner = Runner::new(&host, &stand);
    let plan = [has(VendorId::Claude, true, false, false, false), has(VendorId::Codex, false, true, true, false)];
    for at in 0..AGENT_STEPS {
        runner.step(at, &plan);
    }
    assert_eq!(stand.events(), ["agents step 0 for 1", "agents step 1 for 1", "agents step 2 for 1", "agents step 3 for 0"]);
}

#[test]
fn a_step_ends_done_where_an_agent_had_something_and_with_nothing_to_do_where_none_had_and_not_done_with_the_first_cause() {
    let mut stand = Stand::new(true);
    let host = host();
    let plan = [has(VendorId::Claude, true, false, false, false), has(VendorId::Codex, true, false, false, false)];
    // Hooks of two agents, nothing wrong: done, with no trouble to tell.
    let ran = Runner::new(&host, &stand).step(0, &plan);
    assert_eq!((&ran.came, ran.trouble.len()), (&Came::Done, 0));
    // The skill link, which none of them has: nothing to do.
    assert_eq!(Runner::new(&host, &stand).step(1, &plan).came, Came::Nothing);
    // Two causes, one for each agent, in the hooks: the step is not done, with the first cause, and both are kept for the agents they belong to.
    stand.trouble = vec![
        (0, Trouble { agent: VendorId::Claude, text: "Claude Code: its settings are not JSON".to_string() }),
        (0, Trouble { agent: VendorId::Codex, text: "Codex: its file cannot be written".to_string() }),
    ];
    let ran = Runner::new(&host, &stand).step(0, &plan);
    assert_eq!(ran.came, Came::Failed("Claude Code: its settings are not JSON".to_string()));
    assert_eq!(ran.trouble.iter().map(|one| one.agent).collect::<Vec<_>>(), [VendorId::Claude, VendorId::Codex]);
}

#[test]
fn a_stand_in_with_no_hands_of_its_own_runs_the_steps_about_the_agents_as_the_verbs_of_the_command_line() {
    let stand = Stand::new(false);
    let host = host();
    let runner = Runner::new(&host, &stand);
    for at in 0..AGENT_STEPS {
        assert_eq!(runner.step(at, &[]).came, Came::Done, "step {at}");
    }
    assert_eq!(
        stand.events(),
        ["verb hooks uninstall", "verb library uninstall cursio", "verb mcp uninstall", "verb hooks uninstall claude --usage"],
        "the command line's own way, which a window that has no hands of its own falls back to"
    );
    // A verb that ends with a code is a step that was not done, and says so.
    let mut failing = Stand::new(false);
    failing.code = 3;
    let ran = Runner::new(&host, &failing).step(0, &[]);
    assert!(matches!(ran.came, Came::Failed(ref why) if why.contains('3')), "{ran:?}");
}

#[test]
fn the_steps_after_the_agents_do_not_ask_the_window_for_the_agents() {
    let stand = Stand::new(true);
    let host = host();
    let runner = Runner::new(&host, &stand);
    // The login item of a build that has none, and a session server that does not run: nothing to do, and nothing of the agents asked.
    assert_eq!(runner.step(step_of("Settings, General"), &[]).came, Came::Nothing);
    assert_eq!(runner.step(step_of("cursio --kill-server"), &[]).came, Came::Nothing);
    assert!(stand.events().iter().all(|event| !event.starts_with("agents step")), "{:?}", stand.events());
}

#[test]
fn the_session_server_is_ended_by_the_last_step_only_where_this_program_is_not_in_one_of_its_panes() {
    let at = step_of("cursio --kill-server");
    let host = host();
    let mut stand = Stand::new(true);
    stand.server = Server::Running { panes: 3 };
    let ran = Runner::new(&host, &stand).step(at, &[]);
    assert_eq!(ran.came, Came::Done, "{ran:?}");
    assert_eq!(stand.events(), ["end server"]);
    // A program that runs in one of the panes would be cut off by it: it is left to the person, and the line says what to do instead.
    let mut inside = Stand::new(true);
    inside.server = Server::Running { panes: 3 };
    inside.in_a_pane = true;
    let ran = Runner::new(&host, &inside).step(at, &[]);
    assert_eq!(ran.came, Came::Skipped, "{ran:?}");
    assert!(inside.events().is_empty(), "nothing was ended");
    assert!(!ran.lines.is_empty() && ran.lines.iter().all(|line| !line.trim().is_empty()), "the step says what the person is to do: {:?}", ran.lines);
}

#[test]
fn a_step_that_is_not_there_is_not_done_and_nothing_panics() {
    let stand = Stand::new(true);
    let host = host();
    let ran = Runner::new(&host, &stand).step(STEPS.len(), &[]);
    assert!(matches!(ran.came, Came::Failed(_)), "{ran:?}");
    assert!(ran.trouble.is_empty() && ran.lines.is_empty());
    assert!(stand.events().is_empty());
}
