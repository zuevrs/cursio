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

pub(super) fn host() -> Host {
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
    /// The program is the window of a safe start or runs in a pane of it.
    safe: bool,
    /// How the login item stands when a step looks at it, and how when the step has asked for it to be switched off and the value is read again.
    login: Login,
    login_then: Login,
}

impl Stand {
    fn new(own_hands: bool) -> Stand {
        Stand {
            events: RefCell::new(Vec::new()),
            own_hands,
            trouble: Vec::new(),
            code: 0,
            server: Server::NotRunning,
            in_a_pane: false,
            safe: false,
            login: Login::NotHere,
            login_then: Login::NotHere,
        }
    }

    /// A stand-in whose login item stands as `now` for a look and as `then` once a switch-off has read the value again.
    fn with_login(now: Login, then: Login) -> Stand {
        Stand { login: now, login_then: then, ..Stand::new(true) }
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

    fn in_a_safe_start(&self) -> bool {
        self.safe
    }

    fn login_item(&self) -> Login {
        self.events.borrow_mut().push("login read".to_string());
        self.login
    }

    fn login_item_off(&self) -> Result<Login, String> {
        self.events.borrow_mut().push("login off".to_string());
        Ok(self.login_then)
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

/// What the command line says for the step `at` alone, as a plan (`dry`) or for real, and how many steps could not be done.
fn said_by(stand: &Stand, at: usize, dry: bool) -> (String, usize) {
    let host = host();
    let ctx = Ctx { host: &host, outside: stand, fpath: &[] };
    let mut out = Vec::new();
    let failed = go_through(&ctx, &STEPS[at..=at], dry, &mut out);
    (String::from_utf8(out).expect("the steps say text"), failed)
}

#[test]
fn a_login_item_that_starts_another_install_is_left_as_it_is_and_the_plan_the_run_and_the_window_say_so() {
    let at = step_of("Settings, General");
    let host = host();
    // The window: the step looks, the value is not this install's, and nothing is asked to take it away (the stand-in would have answered `Off`).
    let stand = Stand::with_login(Login::Another, Login::Off);
    assert_eq!(ahead(&host, &stand).login, Login::Another, "the sheet reads it the same way before the press");
    let ran = Runner::new(&host, &stand).step(at, &[]);
    assert_eq!(ran.came, Came::Skipped, "{ran:?}");
    assert_eq!(stand.events(), ["login read", "login read"], "it was looked at, for the sheet and for the step, and no call was made to switch it off");
    let [line] = ran.lines.as_slice() else { panic!("one line says it, and the window shows the last of them: {:?}", ran.lines) };
    assert!(line.contains("left as it is"), "{line}");
    assert!(!line.contains("would be switched off") && !line.starts_with("Switched"), "{line}");
    // The command line, as a plan and for real: the same, and no step is counted as not done.
    for dry in [true, false] {
        let stand = Stand::with_login(Login::Another, Login::Off);
        let (said, failed) = said_by(&stand, at, dry);
        assert_eq!(failed, 0, "dry {dry}: {said}");
        assert!(said.contains("left as it is"), "dry {dry}: {said}");
        assert!(!said.contains("would be switched off") && !said.contains("Switched Open Cursio at login off"), "dry {dry}: {said}");
        assert_eq!(stand.events(), ["login read"], "dry {dry}: nothing was asked to be switched off");
    }
}

#[test]
fn a_login_item_that_another_install_wrote_after_the_look_is_left_where_the_switch_off_reads_it_again() {
    let at = step_of("Settings, General");
    let host = host();
    // The step looked, and the value was this install's and on. By the time of the switch-off it is read again and it starts another install: it is left, and that is not a failure.
    let stand = Stand::with_login(Login::On, Login::Another);
    let ran = Runner::new(&host, &stand).step(at, &[]);
    assert_eq!(ran.came, Came::Skipped, "{ran:?}");
    assert_eq!(stand.events(), ["login read", "login off"], "it was looked at and asked to be switched off, and what that read again was another's");
    assert!(ran.lines.last().is_some_and(|line| line.contains("left as it is")), "{:?}", ran.lines);
    assert!(ran.lines.iter().all(|line| !line.starts_with("Switched")), "it does not say that it switched anything off: {:?}", ran.lines);
    let stand = Stand::with_login(Login::On, Login::Another);
    let (said, failed) = said_by(&stand, at, false);
    assert_eq!(failed, 0, "{said}");
    assert!(said.contains("left as it is") && !said.contains("Switched Open Cursio at login off"), "{said}");
}

#[test]
fn a_login_item_that_is_this_installs_is_switched_off_and_a_plan_says_it_would_be_and_asks_for_nothing() {
    let at = step_of("Settings, General");
    let host = host();
    for on in [Login::On, Login::WaitingForApproval] {
        let stand = Stand::with_login(on, Login::Off);
        let ran = Runner::new(&host, &stand).step(at, &[]);
        assert_eq!(ran.came, Came::Done, "{on:?}: {ran:?}");
        assert_eq!(stand.events(), ["login read", "login off"], "{on:?}");
        let plan = Stand::with_login(on, Login::Off);
        let (said, failed) = said_by(&plan, at, true);
        assert_eq!(failed, 0, "{on:?}: {said}");
        assert!(said.contains("would be switched off") && !said.contains("left as it is"), "{on:?}: {said}");
        assert_eq!(plan.events(), ["login read"], "{on:?}: a plan asks for nothing to be switched off");
    }
}

#[test]
fn a_login_item_that_cannot_be_read_is_left_and_the_line_names_the_place_of_the_system_that_runs_it() {
    // Each system's words, so that a test on either asks for both: a PC is not sent to the System Settings of a Mac, nor to a switch of Cursio's own that stands off for a copy with no launcher, and a Mac is
    // not sent to the list of Windows.
    let pc = login_cannot_be_told(true);
    assert!(pc.contains("Windows Settings, under Apps, Startup"), "{pc}");
    for of_a_mac in ["Mac", "Applications", "System Settings", "Login Items", "Cursio's Settings"] {
        assert!(!pc.contains(of_a_mac), "a PC is told of `{of_a_mac}`: {pc}");
    }
    let mac = login_cannot_be_told(false);
    assert!(mac.contains("a Mac says nothing") && mac.ends_with("switch it off in System Settings, General, Login Items."), "{mac}");
    assert!(!mac.contains("Windows"), "{mac}");
    // The step says the words of the system that runs it: as the window ticks it, and as the command line says it as a plan and for real. It is left to the person and is no failure, and nothing is
    // asked to be switched off: what cannot be read is not known to be this install's.
    let at = step_of("Settings, General");
    let here = login_cannot_be_told(cfg!(windows));
    let host = host();
    let stand = Stand::with_login(Login::CannotTell, Login::Off);
    let ran = Runner::new(&host, &stand).step(at, &[]);
    assert_eq!(ran.came, Came::Skipped, "{ran:?}");
    assert_eq!(ran.lines, [here.clone()], "{ran:?}");
    assert_eq!(stand.events(), ["login read"], "no call was made to switch it off");
    for dry in [true, false] {
        let stand = Stand::with_login(Login::CannotTell, Login::Off);
        let (said, failed) = said_by(&stand, at, dry);
        assert_eq!(failed, 0, "dry {dry}: {said}");
        assert!(said.contains(&here), "dry {dry}: {said}");
        assert_eq!(stand.events(), ["login read"], "dry {dry}: nothing was asked to be switched off");
    }
}

#[test]
fn a_safe_start_has_no_session_server_of_its_own_and_leaves_the_servers_of_the_person_to_them_without_saying_that_none_runs() {
    let at = step_of("cursio --kill-server");
    // The folder of a safe start is an empty one: whatever the stand-in says of a server there, the step does not take it for the person's own. It ends none, says what the person can do, and is no failure.
    for server in [Server::NotRunning, Server::Running { panes: 2 }] {
        for dry in [true, false] {
            let mut stand = Stand::new(true);
            stand.server = server.clone();
            stand.safe = true;
            let (said, failed) = said_by(&stand, at, dry);
            assert_eq!(failed, 0, "{server:?}, dry {dry}: {said}");
            assert!(said.contains("--kill-server"), "{server:?}, dry {dry}: it says what the person can do: {said}");
            assert!(!said.contains("No session server runs here") && !said.contains("told to end"), "{server:?}, dry {dry}: {said}");
            assert!(stand.events().is_empty(), "{server:?}, dry {dry}: no server was ended: {:?}", stand.events());
        }
    }
    // What the window shows under the step is that line, in the ink of what is left to the person.
    let host = host();
    let mut stand = Stand::new(true);
    stand.safe = true;
    let ran = Runner::new(&host, &stand).step(at, &[]);
    assert_eq!(ran.came, Came::Skipped, "{ran:?}");
    assert!(ran.lines.last().is_some_and(|line| line.contains("--kill-server")), "{:?}", ran.lines);
    // Anywhere else it is as it was: a server that runs is ended, and where none runs that is said.
    let mut usual = Stand::new(true);
    usual.server = Server::Running { panes: 2 };
    assert_eq!(Runner::new(&host, &usual).step(at, &[]).came, Came::Done);
    assert_eq!(usual.events(), ["end server"]);
    let none = Stand::new(true);
    assert_eq!(Runner::new(&host, &none).step(at, &[]).came, Came::Nothing);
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
