//! Tests only: `cursio uninstall` as a person meets it: the plan, the one question, the order of the steps, a step that cannot be done, and what each of the steps that are
//! not a verb of its own (the link of the command, the login item, the session server) says and does. Everything that reaches beyond the files of the test's home is a
//! stand-in (`Stand`) that records what it was asked, so no test ends a real server, turns a real login item off or edits a real agent's file; the verbs that edit the agents'
//! files are run for real against a home of their own by `agent_files_tests::removal_leaves_tests`. The step of the completions reads the environment (where `XDG_DATA_HOME`
//! says the scripts are), so it is left out here and run there, in a child process that has a home of its own.
//!
//! For a Unix only, but the two tests of the words at the end of the file: the home that `world` makes holds the link of the command, which points at a program staged as a script
//! (`#!/bin/sh`), and a Windows has no link of Cursio's (`the_command_link` says so and does nothing), so what these tests read is not there. What only they use goes out of a build
//! for Windows with them, and `stays_tests` does the same for the two of its tests that are given their home by `world`.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::cell::{Cell, RefCell};
#[cfg(unix)]
use std::io;

/// A disk that is the real one for the folders of the test's home and has nothing else: `command_link::remove` looks in four places, and two of them are the machine's
/// (`/usr/local/bin`, `/opt/homebrew/bin`), where a person's own link may stand.
#[cfg(unix)]
pub(super) struct Inside(pub PathBuf);

#[cfg(unix)]
impl Inside {
    fn inside(&self, path: &Path) -> bool {
        path.starts_with(&self.0)
    }
}

#[cfg(unix)]
impl Disk for Inside {
    fn entry(&self, dir: &Path) -> Entry {
        if self.inside(dir) { RealDisk.entry(dir) } else { Entry::Nothing }
    }

    fn writable(&self, dir: &Path) -> bool {
        self.inside(dir) && RealDisk.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        if self.inside(at) { RealDisk.link(to, at) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }

    fn unlink(&self, at: &Path) -> io::Result<()> {
        if self.inside(at) { RealDisk.unlink(at) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        if self.inside(dir) { RealDisk.make_dir(dir) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }

    fn mine(&self, dir: &Path) -> bool {
        self.inside(dir) && RealDisk.mine(dir)
    }
}

/// What the stand-in of the machine was asked, and what it answers.
#[cfg(unix)]
pub(super) struct Stand {
    /// What happened, in order, each with whether the link of the command was there at that moment: the order of the steps is then told by what they saw.
    pub events: RefCell<Vec<String>>,
    link: PathBuf,
    /// The verbs (their words without `--dry-run`, joined by a space) that end with a code that is not 0.
    pub fails: Vec<(&'static str, i32)>,
    pub server: Server,
    pub in_a_pane: bool,
    pub login: Cell<Login>,
    /// How the login item stands after it was switched off.
    pub login_then: Login,
    pub end_fails: Option<&'static str>,
}

#[cfg(unix)]
impl Stand {
    pub fn new(link: &Path) -> Stand {
        Stand {
            events: RefCell::new(Vec::new()),
            link: link.to_path_buf(),
            fails: Vec::new(),
            server: Server::Running { panes: 3 },
            in_a_pane: false,
            login: Cell::new(Login::On),
            login_then: Login::Off,
            end_fails: None,
        }
    }

    fn note(&self, what: &str) {
        let there = std::fs::symlink_metadata(&self.link).is_ok();
        self.events.borrow_mut().push(format!("{what} [link {}]", if there { "there" } else { "gone" }));
    }

    /// The verbs that were asked, as they were typed, in order.
    pub fn verbs(&self) -> Vec<String> {
        self.events.borrow().iter().filter_map(|event| event.strip_prefix("verb ")).map(|rest| rest.split(" [link").next().unwrap_or(rest).to_string()).collect()
    }
}

#[cfg(unix)]
impl Outside for Stand {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn verb(&self, words: &[String]) -> i32 {
        self.note(&format!("verb {}", words.join(" ")));
        let bare: Vec<&str> = words.iter().map(String::as_str).filter(|word| *word != "--dry-run").collect();
        let line = bare.join(" ");
        self.fails.iter().find(|(verb, _)| *verb == line).map_or(0, |(_, code)| *code)
    }

    fn server(&self) -> Server {
        self.server.clone()
    }

    fn end_server(&self) -> Result<(), String> {
        self.note("end server");
        match self.end_fails {
            Some(why) => Err(why.to_string()),
            None => Ok(()),
        }
    }

    fn in_a_pane(&self) -> bool {
        self.in_a_pane
    }

    fn login_item(&self) -> Login {
        self.login.get()
    }

    fn login_item_off(&self) -> Result<Login, String> {
        self.note("login item off");
        self.login.set(self.login_then);
        Ok(self.login_then)
    }
}

/// A folder of the test with a home in it, the program of an app in `Applications` (a file that is never run), the link of the command in `~/.local/bin` that points to it, and
/// the host that looks at these alone. Returns the folder (it is taken away when it is dropped), the host and the link.
#[cfg(unix)]
pub(super) fn world(name: &str) -> (Scratch, Host, PathBuf) {
    let scratch = Scratch::new(name);
    let folder = scratch.create().to_path_buf();
    let home = folder.join("home");
    let bin = home.join(".local").join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(folder.join("data")).unwrap();
    let app = folder.join("Applications").join("Cursio.app");
    let program = app.join("Contents").join("MacOS").join("cursio");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    crate::testkit::stage::executable(&program, "#!/bin/sh\nexit 0\n");
    let link = bin.join("cursio");
    crate::os_fs::symlink(&program, &link).unwrap();
    let host = Host {
        gathered: Gathered { binary: Some(program), path: Some(vec![bin]), home: home.clone() },
        disk: Box::new(Inside(home.clone())),
        data: folder.join("data"),
        settings: home.join(".config").join("cursio"),
        pane_bin: Some(home.join(".cursio").join("bin")),
        pictures: Some(home.join("pictures")),
        app: Some(app),
    };
    (scratch, host, link)
}

/// The steps without the completions, which read the environment.
#[cfg(unix)]
fn steps() -> Vec<Step> {
    STEPS.iter().copied().filter(|step| step.how != "cursio completions uninstall").collect()
}

#[cfg(unix)]
fn go(host: &Host, stand: &Stand, options: Options, input: &str) -> (i32, String) {
    let mut out = Vec::new();
    let code = run_steps(&steps(), host, stand, options, &mut input.as_bytes(), &mut out);
    (code, String::from_utf8(out).unwrap())
}

#[cfg(unix)]
const DRY: Options = Options { dry: true, yes: false };
#[cfg(unix)]
const ASK: Options = Options { dry: false, yes: false };
#[cfg(unix)]
const YES: Options = Options { dry: false, yes: true };

#[cfg(unix)]
fn still_there(link: &Path) -> bool {
    std::fs::symlink_metadata(link).is_ok()
}

// ---- the plan, the question and the order -------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_plan_has_every_step_in_the_order_of_the_page_and_changes_nothing() {
    let (_scratch, host, link) = world("uninstall-plan");
    let stand = Stand::new(&link);
    let (code, said) = go(&host, &stand, DRY, "");
    assert_eq!(code, 0, "{said}");
    let mut from = 0;
    for title in [
        // Mended to the NEW fact (b4685): the first step is titled with the window's own word, `status`, since the sheets of Settings show these titles and the glossary has no `hooks` for a person.
        "Take Cursio's status out of your agents",
        "Take the cursio skill link out of your agents",
        "Take Cursio's tools off your agents' lists",
        "Give Claude Code its own status line back",
        "Take away the cursio command link",
        "Switch Open Cursio at login off",
        "End the session server and the programs in its panes",
    ] {
        let at = said[from..].find(title).unwrap_or_else(|| panic!("`{title}` is not there, or not after the step before it:\n{said}"));
        from += at + title.len();
    }
    // The verbs are asked for their plans only, in the order of section 8, and nothing happened.
    assert_eq!(
        stand.verbs(),
        ["hooks uninstall --dry-run", "library uninstall cursio --dry-run", "mcp uninstall --dry-run", "hooks uninstall claude --usage --dry-run"]
    );
    assert!(still_there(&link), "the plan took the link away");
    assert!(!stand.events.borrow().iter().any(|event| event.starts_with("end server") || event.starts_with("login item off")), "{:?}", stand.events);
    assert_eq!(stand.login.get(), Login::On);
    for line in ["Would take away the link ~/.local/bin/cursio", "Open Cursio at login is on: it would be switched off.", "The session server runs with 3 panes: it would be told to end"] {
        assert!(said.contains(line), "`{line}` is not in\n{said}");
    }
    assert!(said.find("What stays.").unwrap() < said.find("Nothing was changed: this was a dry run.").unwrap(), "{said}");
    assert_eq!(first_run::read(&host.data), None, "a plan writes no mark");
}

#[cfg(unix)]
#[test]
fn without_yes_it_asks_once_and_anything_but_a_yes_changes_nothing() {
    for answer in ["n\n", "\n", "", "no\n", "maybe\n"] {
        let (_scratch, host, link) = world("uninstall-no");
        let stand = Stand::new(&link);
        let (code, said) = go(&host, &stand, ASK, answer);
        assert_eq!(code, 2, "{answer:?}: {said}");
        assert_eq!(said.matches("Go on? [y/N]").count(), 1, "{said}");
        assert!(said.ends_with("Nothing was changed.\n"), "{said}");
        assert!(stand.verbs().iter().all(|verb| verb.ends_with("--dry-run")), "{:?}", stand.verbs());
        assert!(still_there(&link) && stand.login.get() == Login::On, "{answer:?} changed something");
    }
}

#[cfg(unix)]
#[test]
fn a_plain_yes_goes_on_and_a_capital_one_too() {
    for answer in ["y\n", "yes\n", "Y\n", "YES\n"] {
        let (_scratch, host, link) = world("uninstall-yes-typed");
        let stand = Stand::new(&link);
        let (code, said) = go(&host, &stand, ASK, answer);
        assert_eq!(code, 0, "{answer:?}: {said}");
        assert_eq!(said.matches("Go on? [y/N]").count(), 1, "{said}");
        assert!(!still_there(&link), "{answer:?}: {said}");
    }
}

#[cfg(unix)]
#[test]
fn a_yes_runs_the_steps_for_real_and_the_agents_come_before_the_link_the_login_item_and_the_server() {
    let (_scratch, host, link) = world("uninstall-order");
    let stand = Stand::new(&link);
    let (code, said) = go(&host, &stand, ASK, "yes\n");
    assert_eq!(code, 0, "{said}");
    let events = stand.events.borrow().clone();
    // The plan asked first (every verb with --dry-run), then the steps ran: each verb saw the link still there, and the login item and the server saw it gone.
    let real: Vec<&String> = events.iter().filter(|event| !event.contains("--dry-run")).collect();
    assert_eq!(
        real,
        [
            "verb hooks uninstall [link there]",
            "verb library uninstall cursio [link there]",
            "verb mcp uninstall [link there]",
            "verb hooks uninstall claude --usage [link there]",
            "login item off [link gone]",
            "end server [link gone]",
        ]
    );
    assert!(said.contains("Every step is done."), "{said}");
    assert!(said.find("Taking Cursio out, in this order:").unwrap() < said.find("Every step is done.").unwrap());
    assert!(said.find("Every step is done.").unwrap() < said.rfind("What stays.").unwrap(), "what stays is the end: {said}");
    // What Settings does when Remove is pressed: Cursio does not make the link again by itself.
    assert_eq!(first_run::read(&host.data), Some(Marker::Removed));
}

/// A reader that is never to be read: a script that says `--yes` is never asked a thing.
#[cfg(unix)]
struct Never;

#[cfg(unix)]
impl io::Read for Never {
    fn read(&mut self, _into: &mut [u8]) -> io::Result<usize> {
        panic!("`--yes` was asked a question");
    }
}

#[cfg(unix)]
#[test]
fn yes_asks_nothing_and_shows_no_plan() {
    let (_scratch, host, link) = world("uninstall-script");
    let stand = Stand::new(&link);
    let mut out = Vec::new();
    let code = run_steps(&steps(), &host, &stand, YES, &mut io::BufReader::new(Never), &mut out);
    let said = String::from_utf8(out).unwrap();
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("Go on?") && !said.contains("would take Cursio out in this order"), "{said}");
    assert!(stand.verbs().iter().all(|verb| !verb.contains("--dry-run")), "{:?}", stand.verbs());
    assert!(!still_there(&link));
}

#[cfg(unix)]
#[test]
fn dry_run_wins_over_yes() {
    let (_scratch, host, link) = world("uninstall-dry-yes");
    let stand = Stand::new(&link);
    let (code, said) = go(&host, &stand, Options { dry: true, yes: true }, "");
    assert_eq!(code, 0, "{said}");
    assert!(still_there(&link) && stand.verbs().iter().all(|verb| verb.ends_with("--dry-run")));
}

/// A reader whose first read is the moment that the person is asked: it does what `meanwhile` says to the disk, and then it answers. A person reads the plan, and the disk is what it is when they answer.
#[cfg(unix)]
struct AnsweredAfter<'a> {
    meanwhile: Option<Box<dyn FnOnce() + 'a>>,
    answer: &'static [u8],
}

#[cfg(unix)]
impl io::Read for AnsweredAfter<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if let Some(meanwhile) = self.meanwhile.take() {
            meanwhile();
        }
        let some = self.answer.len().min(into.len());
        into[..some].copy_from_slice(&self.answer[..some]);
        self.answer = &self.answer[some..];
        Ok(some)
    }
}

#[cfg(unix)]
#[test]
fn a_link_that_became_the_persons_own_while_the_plan_was_read_is_left_where_it_is_and_the_rest_goes_on() {
    for becomes in ["a link to another program", "a file", "nothing"] {
        let (_scratch, host, link) = world("uninstall-changed-while-asked");
        let stand = Stand::new(&link);
        let stranger = host.home().join("stranger");
        let change = || {
            std::fs::remove_file(&link).unwrap();
            match becomes {
                "a link to another program" => {
                    crate::testkit::stage::executable(&stranger, "#!/bin/sh\nexit 0\n");
                    crate::os_fs::symlink(&stranger, &link).unwrap();
                }
                "a file" => std::fs::write(&link, "the person's own file").unwrap(),
                _ => {}
            }
        };
        let mut input = io::BufReader::new(AnsweredAfter { meanwhile: Some(Box::new(change)), answer: b"yes\n" });
        let mut out = Vec::new();
        let code = run_steps(&steps(), &host, &stand, ASK, &mut input, &mut out);
        let said = String::from_utf8(out).unwrap();
        assert_eq!(code, 0, "{becomes}: {said}");
        let planned = said.find("Would take away the link ~/.local/bin/cursio").unwrap_or_else(|| panic!("{becomes}: the plan did not name the link:\n{said}"));
        assert!(planned < said.find("Taking Cursio out, in this order:").unwrap(), "{becomes}: the plan comes before the steps: {said}");
        assert!(said.contains("There is no link of Cursio's to take away."), "{becomes}: the step looks at the name again and finds none of Cursio's: {said}");
        match becomes {
            "a link to another program" => assert_eq!(std::fs::read_link(&link).unwrap(), stranger, "{becomes}: the link of the person's own is as it was"),
            "a file" => assert_eq!(std::fs::read_to_string(&link).unwrap(), "the person's own file", "{becomes}: the file is as it was"),
            _ => assert!(!still_there(&link), "{becomes}: nothing was put there"),
        }
        assert_eq!(first_run::read(&host.data), None, "{becomes}: nothing was taken away, so no mark of a removal is kept");
        assert_eq!(stand.login.get(), Login::Off, "{becomes}: the steps after the link were done: {said}");
    }
}

// ---- a step that cannot be done ---------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_step_that_fails_says_why_and_every_other_step_still_runs() {
    let (_scratch, host, link) = world("uninstall-failed");
    let mut stand = Stand::new(&link);
    stand.fails = vec![("hooks uninstall", 1)];
    stand.end_fails = Some("the session server did not answer");
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("   not done: it ended with 1; what it said is above"), "{said}");
    assert!(said.contains("   not done: the session server did not answer"), "{said}");
    assert!(said.contains("2 of 7 steps could not be done; each says why above, and the others were done."), "{said}");
    // The steps after the one that failed were run, and what stays is still said.
    assert_eq!(stand.verbs(), ["hooks uninstall", "library uninstall cursio", "mcp uninstall", "hooks uninstall claude --usage"]);
    assert!(!still_there(&link) && stand.login.get() == Login::Off);
    assert!(said.contains("What stays."), "{said}");
}

#[cfg(unix)]
#[test]
fn a_link_that_goes_to_another_program_is_not_cursios_and_stays() {
    let (_scratch, host, link) = world("uninstall-stranger");
    std::fs::remove_file(&link).unwrap();
    let stranger = host.home().join("stranger");
    crate::testkit::stage::executable(&stranger, "#!/bin/sh\nexit 0\n");
    crate::os_fs::symlink(&stranger, &link).unwrap();
    let stand = Stand::new(&link);
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("There is no link of Cursio's to take away."), "{said}");
    assert!(still_there(&link), "a link that is not Cursio's was taken away");
    assert_eq!(first_run::read(&host.data), None, "nothing was removed, so no mark of a removal");
}

/// The home of `world`, but for one link that it will not take away, as a folder that is not the person's to write in refuses it.
#[cfg(unix)]
struct OneRefused {
    inside: Inside,
    refused: PathBuf,
}

#[cfg(unix)]
impl Disk for OneRefused {
    fn entry(&self, dir: &Path) -> Entry {
        self.inside.entry(dir)
    }

    fn writable(&self, dir: &Path) -> bool {
        self.inside.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        self.inside.link(to, at)
    }

    fn unlink(&self, at: &Path) -> io::Result<()> {
        if at == self.refused { Err(io::ErrorKind::PermissionDenied.into()) } else { self.inside.unlink(at) }
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        self.inside.make_dir(dir)
    }

    fn mine(&self, dir: &Path) -> bool {
        self.inside.mine(dir)
    }
}

#[cfg(unix)]
#[test]
fn a_removal_that_took_one_link_and_was_refused_the_other_still_keeps_the_mark_of_a_removal() {
    let (_scratch, mut host, link) = world("uninstall-partial");
    let second = host.home().join("bin");
    std::fs::create_dir_all(&second).unwrap();
    let program = host.gathered.binary.clone().expect("the program of the app");
    crate::os_fs::symlink(&program, second.join("cursio")).unwrap();
    host.gathered.path = Some(vec![host.home().join(".local").join("bin"), second.clone()]);
    host.disk = Box::new(OneRefused { inside: Inside(host.home().to_path_buf()), refused: second.join("cursio") });
    let stand = Stand::new(&link);
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 1, "one step could not be done whole: {said}");
    assert!(!still_there(&link) && still_there(&second.join("cursio")), "one link is taken away and the refused one is as it was");
    assert_eq!(first_run::read(&host.data), Some(Marker::Removed), "the person said Remove, and one link went: Cursio does not make it again by itself\n{said}");
}

#[cfg(unix)]
#[test]
fn a_removal_that_took_nothing_because_every_link_was_refused_keeps_no_mark() {
    let (_scratch, mut host, link) = world("uninstall-refused-all");
    host.disk = Box::new(OneRefused { inside: Inside(host.home().to_path_buf()), refused: link.clone() });
    let stand = Stand::new(&link);
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 1, "{said}");
    assert!(still_there(&link));
    assert_eq!(first_run::read(&host.data), None, "nothing was taken away, so nothing of a removal is kept");
}

#[cfg(unix)]
#[test]
fn run_from_a_pane_it_leaves_the_link_that_the_panes_use_where_it_is_as_the_list_of_what_stays_says() {
    // A pane has the folder of Cursio's own first on its PATH, with the link of the panes in it, so the PATH of a command that is run there names it. The list of what stays names the folder and the page says
    // that the command touches none of it: the link in it is not "the link that gives your terminal the cursio command".
    let (_scratch, mut host, link) = world("uninstall-panes-link");
    let panes = host.pane_bin.clone().expect("the world has the folder of the panes");
    std::fs::create_dir_all(&panes).unwrap();
    let panes_link = panes.join("cursio");
    crate::os_fs::symlink(host.gathered.binary.as_ref().unwrap(), &panes_link).unwrap();
    host.gathered.path.as_mut().unwrap().insert(0, panes);
    let stand = Stand::new(&link);
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 0, "{said}");
    assert!(!still_there(&link), "the link that the person's terminal finds is taken away: {said}");
    assert!(still_there(&panes_link), "the link that the panes use is on the list of what stays, and was taken away: {said}");
    assert!(said.contains("~/.cursio/bin"), "the folder is still told as what stays: {said}");
}

// ---- the login item and the server -------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn nothing_to_do_is_said_for_a_server_that_is_not_there_and_a_login_item_that_is_off() {
    let (_scratch, host, link) = world("uninstall-nothing");
    std::fs::remove_file(&link).unwrap();
    let mut stand = Stand::new(&link);
    stand.server = Server::NotRunning;
    stand.login.set(Login::Off);
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 0, "{said}");
    for line in ["No session server runs here.", "Open Cursio at login is off already.", "There is no link of Cursio's to take away."] {
        assert!(said.contains(line), "`{line}` is not in\n{said}");
    }
    assert_eq!(said.matches("   nothing to do").count(), 3, "{said}");
    assert!(!stand.events.borrow().iter().any(|event| event.starts_with("end server") || event.starts_with("login item off")));
}

#[cfg(unix)]
#[test]
fn a_login_item_that_macos_does_not_tell_of_is_left_to_the_person_with_the_place_to_look() {
    let (_scratch, host, link) = world("uninstall-login-unknown");
    let stand = Stand::new(&link);
    stand.login.set(Login::CannotTell);
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(&format!("{}.", super::SWITCH_OFF_BY_HAND)), "{said}");
    assert!(said.contains("   left to you, as said above"), "{said}");
    assert!(!stand.events.borrow().iter().any(|event| event.starts_with("login item off")), "a login item that cannot be told of is not asked to change");
}

#[cfg(unix)]
#[test]
fn a_login_item_that_is_waiting_for_approval_is_switched_off_like_one_that_is_on() {
    let (_scratch, host, link) = world("uninstall-login-approval");
    let stand = Stand::new(&link);
    stand.login.set(Login::WaitingForApproval);
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("Switched Open Cursio at login off."), "{said}");
    assert_eq!(stand.login.get(), Login::Off);
}

#[cfg(unix)]
#[test]
fn a_login_item_that_stays_on_is_not_done_and_says_where_to_switch_it_off() {
    let (_scratch, host, link) = world("uninstall-login-stays");
    let mut stand = Stand::new(&link);
    stand.login_then = Login::On;
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 1, "{said}");
    assert!(said.contains(&format!("   not done: it is still on; {}", super::SWITCH_OFF_BY_HAND)), "{said}");
    // The server step after it still ran.
    assert!(stand.events.borrow().iter().any(|event| event.starts_with("end server")));
}

#[cfg(unix)]
#[test]
fn in_a_pane_of_the_server_the_server_is_left_and_the_person_is_told_how_to_end_it() {
    let (_scratch, host, link) = world("uninstall-in-a-pane");
    let mut stand = Stand::new(&link);
    stand.in_a_pane = true;
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("this command runs in one of them: ending it here would cut this command off."), "{said}");
    assert!(said.contains("Quit and End All Panes, or run `cursio --kill-server` in a terminal that is not one of its panes."), "{said}");
    assert!(!stand.events.borrow().iter().any(|event| event.starts_with("end server")), "the server was ended from inside one of its panes");
    // The plan says the same, and ends nothing either.
    let (code, said) = go(&host, &stand, DRY, "");
    assert_eq!(code, 0);
    assert!(said.contains("would cut this command off"), "{said}");
}

#[cfg(unix)]
#[test]
fn a_server_that_does_not_answer_as_the_server_is_not_done_and_is_not_ended() {
    let (_scratch, host, link) = world("uninstall-troubled");
    let mut stand = Stand::new(&link);
    stand.server = Server::Troubled("something answers at its socket that is not the server".to_string());
    let (code, said) = go(&host, &stand, YES, "");
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("   not done: the session server: something answers at its socket that is not the server"), "{said}");
    assert!(!stand.events.borrow().iter().any(|event| event.starts_with("end server")));
}

// ---- the words ----------------------------------------------------------------------------------------------------------------------

#[test]
fn the_words_that_ask_for_help_or_are_wrong_end_before_anything_is_looked_at() {
    let args = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    // `--help` wins over every other word, as it does for every verb: a person who types it to read what the command does must never start it.
    for words in [&["--help"][..], &["-h"], &["--yes", "--help"], &["--dry-run", "-h"]] {
        assert_eq!(command(&args(words)), 0, "{words:?}");
    }
    for words in [&["--bogus"][..], &["now"], &["--dry-run", "extra"], &["-x"]] {
        assert_eq!(command(&args(words)), 2, "{words:?}");
    }
}

#[test]
fn the_usage_names_every_step_and_what_it_does_not_do() {
    let flat = USAGE.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
    for piece in ["--dry-run", "--yes", "asks once", "open at login", "session server", "projects", "by hand", "completions", "command link", "status line"] {
        assert!(flat.contains(piece), "the usage does not say `{piece}`:\n{USAGE}");
    }
}
