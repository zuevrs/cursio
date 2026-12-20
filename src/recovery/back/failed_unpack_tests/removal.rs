//! What the take-out of Cursio (`uninstall`) is shown and does on the computer of `failed_unpack_tests` once its update never came to a window and the way back was taken from the offer: the profile of
//! the person (the state folder with its history, its layout and its drafts, and the settings with a plugin) and the folder of the install, which still holds the build that failed and the folder of a try
//! that was cut off. The card and the steps are the program's own (`ahead`, `stays`, `Runner`, `omitted`, `pc::leaving`), read from files that the test made.
//!
//! What stands in for the rest: the login item and the session server are in memory (`Machine`), the disk that a link of the command is looked for on is one that panics (a PC has no such link), the
//! processes are the table of the test, and the steps about the agents and the completions are ticked as ones with nothing to do (`retry_tests` and `completions::uninstall` have them). Nothing here
//! draws the sheet, starts the uninstaller of Setup, moves a folder to the Recycle Bin, reads a Run value or asks a real server.

use super::*;
use crate::command_link::{Disk, Entry, Gathered};
use crate::uninstall::pc::{self, Leaving};
use crate::uninstall::{self, Ahead, Came, Host, Login, Outside, Ran, Runner, Server};

/// What the server says when it is asked to end and does not answer.
const NO_ANSWER: &str = "the server did not answer";

/// The bytes that the files below `folder` hold: what a card says the folder holds.
fn bytes_in(folder: &Path) -> u64 {
    snapshot(folder).values().flatten().map(|bytes| bytes.len() as u64).sum()
}

/// The disk that a link of the command is looked for on. A PC has no such link, so a run that asks this disk anything has gone where it does not belong.
struct NoLink;

impl Disk for NoLink {
    fn entry(&self, dir: &Path) -> Entry {
        panic!("a PC looked for a link of the command in {}", dir.display())
    }

    fn writable(&self, dir: &Path) -> bool {
        panic!("a PC asked whether a link of the command can be made in {}", dir.display())
    }

    fn link(&self, to: &Path, at: &Path) -> std::io::Result<()> {
        panic!("a PC made a link of the command at {} to {}", at.display(), to.display())
    }

    fn unlink(&self, at: &Path) -> std::io::Result<()> {
        panic!("a PC took away a link of the command at {}", at.display())
    }

    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        panic!("a PC made the folder {} for a link of the command", dir.display())
    }

    fn mine(&self, dir: &Path) -> bool {
        panic!("a PC asked whose the folder {} is, for a link of the command", dir.display())
    }
}

/// What a take-out reaches beyond the files: the login item and the session server, in memory, and what each was asked to do, in order. No verb of the command line is run and no agent is asked.
struct Machine {
    login_on: Cell<bool>,
    /// The value of the login item starts the launcher of a second install, not of this one: it is on, and it is not this install's to take away.
    login_is_another: Cell<bool>,
    /// A second install writes its launcher over the value right after the next look at it.
    another_writes_after_look: Cell<bool>,
    server_up: Cell<bool>,
    server_will_not_end: Cell<bool>,
    asked: RefCell<Vec<&'static str>>,
}

impl Machine {
    /// A person who has the login item on and a session server up with two panes.
    fn new() -> Machine {
        Machine {
            login_on: Cell::new(true),
            login_is_another: Cell::new(false),
            another_writes_after_look: Cell::new(false),
            server_up: Cell::new(true),
            server_will_not_end: Cell::new(false),
            asked: RefCell::new(Vec::new()),
        }
    }
}

impl Outside for Machine {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn verb(&self, words: &[String]) -> i32 {
        panic!("a verb of the command line was run: {words:?}")
    }

    fn server(&self) -> Server {
        if self.server_up.get() { Server::Running { panes: 2 } } else { Server::NotRunning }
    }

    fn end_server(&self) -> Result<(), String> {
        self.asked.borrow_mut().push("end the server");
        if self.server_will_not_end.get() {
            return Err(NO_ANSWER.to_string());
        }
        self.server_up.set(false);
        Ok(())
    }

    fn in_a_pane(&self) -> bool {
        false
    }

    fn login_item(&self) -> Login {
        let seen = if self.login_is_another.get() {
            Login::Another
        } else if self.login_on.get() {
            Login::On
        } else {
            Login::Off
        };
        if self.another_writes_after_look.take() {
            self.login_is_another.set(true);
            self.login_on.set(true);
        }
        seen
    }

    /// Switches the login item off as the program does: while it is this install's, and in no other case.
    fn login_item_off(&self) -> Result<Login, String> {
        self.asked.borrow_mut().push("switch the login item off");
        if self.login_is_another.get() {
            return Ok(Login::Another);
        }
        self.login_on.set(false);
        Ok(Login::Off)
    }
}

/// A computer whose update never came to a window, after the way back that the offer gave. The install is where a person who has read the words moved it. The zip was unpacked beside the build that ran,
/// that build was chosen and its window never came: the second start hung while a third window was opened beside it, and the offer was made once the hung one had ended, late. The way back was taken,
/// so that the build before is current again and works, and the build that failed is the one before it. The folder of a later try that was cut off is still beside the builds.
fn recovered(name: &str) -> (World, Install) {
    let w = world(name);
    let programs = Programs::default();
    let moved = w.base.join(ODD);
    crate::os_fs::rename_over(w.install.root(), &moved).unwrap();
    let install = Install::at(&moved);
    put_beside(&install, NEW, &w.zip).expect("the zip is unpacked beside the build that runs");
    check(&install, NEW, 7, |_| Ok(Said { version: NEW.to_string(), wire: 7 })).expect("the build answers for itself");
    switch(&install, NEW).unwrap();
    update_tried::mark_at(&w.tried(), NEW);
    let cut_off = moved.join(format!("{}0.1.0-alpha.15", win_install::STAGE)).join("0.1.0-alpha.15");
    std::fs::create_dir_all(&cut_off).unwrap();
    std::fs::write(cut_off.join("cursio.exe.part"), b"half of a program").unwrap();

    assert!(matches!(start(&w, &programs, NEW, 201, at(1_000)), Begin::Normal));
    programs.end(201);
    assert!(matches!(start(&w, &programs, NEW, 202, at(6_000)), Begin::Normal));
    assert!(matches!(start(&w, &programs, NEW, 203, at(8_000)), Begin::Normal), "a window beside one that is there is no start, and no way out is offered for it");
    programs.end(203);
    programs.end(202);
    assert!(matches!(start(&w, &programs, NEW, 204, at(9_000)), Begin::Offer(Offer { failed: launch_record::FAILED_STARTS })), "the third start is offered the way out");

    let back = find_folders(&install, &install.exe(NEW).unwrap(), &facts_of(NEW), &ask).expect("a way back to the build before");
    let no_app = |_: &Path| -> Result<(), String> { panic!("a Windows opens no app") };
    let starts_nothing = |_: &Install| -> Result<(), String> { Ok(()) };
    go_recorded(&back, &no_app, &starts_nothing, &w.launches()).expect("gone back");
    assert_eq!(both(&install), named(OLD, NEW));
    assert!(matches!(start(&w, &programs, OLD, 301, at(12_000)), Begin::Normal));
    launch_record::healthy_at(&w.launches(), OLD);
    update_tried::reached_at(&w.tried(), OLD);
    (w, install)
}

/// The computer as a take-out sees it. The profile is the one of the fixture, with a settings folder that holds a file of the person's and a plugin; what a take-out reaches beyond the files is in memory.
fn host_of(w: &World, install: &Install) -> Host {
    let profile = w.base.join("Users").join(ODD);
    let settings = profile.join("AppData").join("Roaming").join("settings of Cursio");
    std::fs::create_dir_all(settings.join("plugins").join("one")).unwrap();
    std::fs::write(settings.join("config.toml"), b"theme = \"light\"\n").unwrap();
    std::fs::write(settings.join("plugins").join("one").join("plugin.lua"), b"return {}\n").unwrap();
    Host {
        gathered: Gathered { binary: install.exe(OLD), path: Some(Vec::new()), home: profile },
        disk: Box::new(NoLink),
        data: w.data.clone(),
        settings,
        pane_bin: None,
        pictures: None,
        app: None,
    }
}

#[test]
fn the_card_after_a_way_back_says_what_is_on_and_what_stays_to_the_byte_and_the_install_goes_whole_and_nothing_is_written() {
    let (w, install) = recovered("removal-card");
    let host = host_of(&w, &install);
    let machine = Machine::new();
    let files = snapshot(&w.base);

    // What the sheet says is on: a PC has no link of the command, and the login item and a server of two panes would be ended.
    assert_eq!(uninstall::ahead(&host, &machine), Ahead { links: Vec::new(), login: Login::On, server: Server::Running { panes: 2 }, in_a_pane: false });

    // What stays: the settings and the state (its history, its layout and its drafts), each with what the folder holds to the byte, and a line that takes away that folder and no other.
    let card = uninstall::stays(&host);
    for (key, folder) in [("settings", &host.settings), ("state", &host.data)] {
        let what = uninstall::PLACES.iter().find(|row| row.key == key).expect("the row is in the table").what;
        let place = card.iter().find(|place| place.what == what).unwrap_or_else(|| panic!("{key} is not on the card: {card:?}"));
        assert_eq!(place.size, Some(crate::figures::size_words(bytes_in(folder))), "{key}: the size that the card says is what the folder holds");
        // The line names the folder as PowerShell reads a word in quotes (a quote in the name of a folder is written twice).
        let quoted = crate::completions::powershell_quoted(&folder.display().to_string());
        assert!(place.away.contains(&quoted), "{key}: {}", place.away);
    }
    let there = install.root().display().to_string();
    assert!(card.iter().all(|place| !place.away.contains(&there)), "the install goes with the take-out and is no row that stays: {card:?}");

    // The folder of the install holds what an install holds: the builds (the one that failed too), the pointers, the small program and the folder of a try that was cut off. It goes whole.
    let entries = pc::entries_in(install.root());
    assert_eq!(pc::leaving(Some(install.root()), &entries), Leaving::Folder(install.root().to_path_buf()), "{entries:?}");

    assert_eq!(snapshot(&w.base), files, "looking at what a take-out would do writes nothing");
}

#[test]
fn the_steps_read_the_login_item_and_the_server_again_when_they_run_and_a_try_again_is_for_the_step_that_failed_alone() {
    let (w, install) = recovered("removal-steps");
    let host = host_of(&w, &install);
    let machine = Machine::new();
    let (card, files) = (uninstall::stays(&host), snapshot(&w.base));

    // The sheet said that the login item was on and that the server was up. Before the press the person switched the login item off in Settings, and the server will not answer when it is asked to end.
    assert_eq!((machine.login_item(), machine.server()), (Login::On, Server::Running { panes: 2 }));
    machine.login_on.set(false);
    machine.server_will_not_end.set(true);
    let runner = Runner::new(&host, &machine);
    // The steps about the agents and the completions are ticked as ones with nothing to do, so that each tick stands at the place that its step has in a sheet.
    let nothing = Ran { came: Came::Nothing, trouble: Vec::new(), lines: Vec::new() };
    let mut ticks = vec![nothing; uninstall::LINK_AT];
    ticks.extend((uninstall::LINK_AT..uninstall::titles().len()).map(|at| runner.step(at, &[])));
    assert_eq!(ticks.len(), uninstall::titles().len());
    assert_eq!(ticks[uninstall::LINK_AT].came, Came::Nothing, "a PC has no link of the command to take away");
    assert_eq!(ticks[uninstall::LOGIN_AT].came, Came::Nothing, "the login item is read again when the step runs: it is off, and nothing is switched off");
    assert_eq!(ticks[uninstall::SERVER_AT].came, Came::Failed(NO_ANSWER.to_string()));
    assert_eq!(*machine.asked.borrow(), ["end the server"], "the server was asked to end once, and the login item was not asked to switch");
    assert_eq!(snapshot(&w.base), files, "no step of a PC writes a file of the profile or of the install");
    assert_eq!(uninstall::stays(&host), card, "the card says the same after the steps as before the press");

    // The try again is for the step that failed, and for it alone. The server still does not answer: the same step fails with the same words, and nothing else is asked.
    assert_eq!(uninstall::omitted(&ticks, &machine.agents_have()), [(uninstall::SERVER_AT, Vec::new())]);
    ticks[uninstall::SERVER_AT] = runner.step(uninstall::SERVER_AT, &[]);
    assert_eq!(ticks[uninstall::SERVER_AT].came, Came::Failed(NO_ANSWER.to_string()));
    assert_eq!(uninstall::omitted(&ticks, &machine.agents_have()), [(uninstall::SERVER_AT, Vec::new())]);

    // The server ends late, by itself, after the press had given up on it: the next try finds none to end and asks nothing.
    machine.server_up.set(false);
    ticks[uninstall::SERVER_AT] = runner.step(uninstall::SERVER_AT, &[]);
    assert_eq!(ticks[uninstall::SERVER_AT].came, Came::Nothing);
    assert!(uninstall::omitted(&ticks, &machine.agents_have()).is_empty());
    assert_eq!(*machine.asked.borrow(), ["end the server", "end the server"], "a server that had ended was not asked to end again");
    assert_eq!(snapshot(&w.base), files, "the tries wrote nothing either");
}

#[test]
fn a_login_item_that_a_second_install_took_over_after_the_card_was_read_is_left_and_the_rest_of_the_take_out_goes_on() {
    let (w, install) = recovered("removal-login-of-a-second-install");
    let host = host_of(&w, &install);
    let machine = Machine::new();
    let (card, files) = (uninstall::stays(&host), snapshot(&w.base));

    // The card says that the login item is on: it starts this install. Then the person turns Open Cursio at login on in a second install of Cursio, whose switch writes its own launcher over the value.
    assert_eq!(uninstall::ahead(&host, &machine).login, Login::On);
    machine.another_writes_after_look.set(true);
    let runner = Runner::new(&host, &machine);
    let mut ticks = vec![Ran { came: Came::Nothing, trouble: Vec::new(), lines: Vec::new() }; uninstall::LINK_AT];
    ticks.extend((uninstall::LINK_AT..uninstall::titles().len()).map(|at| runner.step(at, &[])));

    // The step looked and it was this install's. The switch-off read it again and it was the second install's, so it took nothing: the value is where the second install put it, and on.
    assert_eq!(ticks[uninstall::LOGIN_AT].came, Came::Skipped, "{:?}", ticks[uninstall::LOGIN_AT]);
    assert!(ticks[uninstall::LOGIN_AT].lines.last().is_some_and(|line| line.contains("left as it is")), "{:?}", ticks[uninstall::LOGIN_AT].lines);
    assert_eq!((machine.login_item(), machine.login_on.get()), (Login::Another, true), "the login item of the second install is still on");
    // The rest of the take-out went on, and a step that was left to the person is not one that failed, so there is nothing to try again.
    assert_eq!(ticks[uninstall::SERVER_AT].came, Came::Done);
    assert_eq!(*machine.asked.borrow(), ["switch the login item off", "end the server"]);
    assert!(uninstall::omitted(&ticks, &machine.agents_have()).is_empty());
    assert_eq!(snapshot(&w.base), files, "no step of a PC writes a file of the profile or of the install");
    assert_eq!(uninstall::stays(&host), card, "the card says the same after the steps as before the press");
    // A sheet that is made again does not say that this login item is on for this install to take away.
    assert_eq!(uninstall::ahead(&host, &machine).login, Login::Another);
}
