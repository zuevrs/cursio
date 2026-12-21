//! `cursio uninstall`: the way back, in one command. It does what `docs/INSTALL.md` section 8 asks a person to do by hand, in the order the page gives, and says
//! what it leaves, with the size of each folder and the line that takes it away.
//!
//! The order is the page's: the agents come first (the link that gives an agent the `cursio` skill points into the state folder, so a link is left dangling if
//! that goes before it), then what Cursio put in a shell, the link of the command, Open at login, and last the session server, because ending it ends the panes,
//! and a command that was typed in one of them would be cut off before it had done the rest. Each step is a verb that exists (`hooks uninstall`, `library uninstall
//! cursio`, `mcp uninstall`, `completions uninstall`) or the same code that a button of Settings runs, so there is one way back for each thing and this only puts them
//! in a row. A step that cannot be done says why (`io_words` words) and the next still runs.
//!
//! It never deletes the app, the folders of Cursio's settings and state, or a person's projects. What stays is `PLACES`, ONE table: this command prints its rows
//! that stay, section 8 of `docs/INSTALL.md` is held to its `says` and `way_words`, and `agent_files_tests::removal_leaves_tests` reads it to see that every place a
//! home really has left over is a row, and that the page says the row. A new place that Cursio writes to is a row here, and then the page says it.
//!
//! The link of the command is taken only where it is this install's (`Owned`): a link that goes to another install of Cursio is left where it is, and says so as the last
//! line of its step, and what stands at the name is read again at the press and at a second try, so a command that another install put there after the sheet was shown is
//! never taken, and a step that is retried looks at the disk again, so it takes only what is still there and is this install's.
//!
//! Everything that reaches beyond the files of the home (the session server, the login item, zsh, the verbs that edit the agents' files) goes through `Outside`, so a
//! test gives a stand-in that records what it was asked and no test ends a real server, turns a real login item off or edits a real agent's file.

use crate::command_link::first_run::{self, Marker};
use crate::command_link::owned::{Owned, left_words};
use crate::command_link::{self, Disk, Entry, Gathered, RealDisk};
use crate::vendors::VendorId;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[cfg(all(test, unix))]
mod ahead_tests;
#[cfg(test)]
mod own_tests;
#[cfg(test)]
mod retry_tests;
#[cfg(test)]
mod stays_tests;
#[cfg(test)]
mod steps_tests;
#[cfg(test)]
mod real_host_tests;
#[cfg(test)]
mod window_steps_tests;
// What the last button of the sheet of a PC does with the program that is left: the uninstaller of Setup, or the folder to the Recycle Bin once the program has ended (`settings_ui/leave.rs`).
#[cfg(any(feature = "gui", test))]
pub mod pc;

pub const USAGE: &str = "usage: cursio uninstall [--dry-run] [--yes]
       the way back, in one command: takes Cursio out of your agents (its hooks, the
       cursio skill link, its tools on their lists, Claude Code's status line), takes
       out the completions that `completions install` wrote, removes the cursio
       command link, turns Open at login off and ends the session server and the
       programs in its panes; then says what stays, with the size of each folder and
       the line that takes it away. It asks once before it begins
       --dry-run says what each step would do and what stays, and changes nothing
       --yes does not ask (for a script)
       It does not delete the app, the folders of Cursio's settings and state, or your
       projects: you take the app out by hand. A step that cannot be done says why
       and the next one still runs
";

// ---- the table: what Cursio writes to, and what happens to it ------------------------------------------------------------------------

/// What is left of a place once this command has run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// The command takes it away, or turns it off. It is a row so that the page says that it does, and the command that does.
    Taken,
    /// The command names it, and leaves it.
    Stays,
}

/// Where a thing that stays can be measured.
#[derive(Clone, Copy)]
pub enum Place {
    /// In many places, on another computer, or kept by the system: named and never measured.
    Spread,
    /// A folder of Cursio's own that the command can measure, found from the host's folders. None where there is no such folder here, and a folder that is not
    /// there is not listed.
    Folder(fn(&Host) -> Option<PathBuf>),
    /// The app that runs this command, measured as a folder.
    App,
}

/// One place that Cursio writes to. `key`, `says` and `way_words` are what the test that holds the page to this table reads, so the program does not carry them.
pub struct Row {
    /// A short name. The test that holds the page to this table names its leftovers by it.
    #[cfg(test)]
    pub key: &'static str,
    /// Pieces of text that section 8 of `docs/INSTALL.md` must hold to say this row (a path, a name, a sentence), compared without regard to case.
    #[cfg(test)]
    pub says: &'static [&'static str],
    /// What it is, for the line that names it.
    pub what: &'static str,
    /// Pieces of text that the page must hold to give the way that takes the place away: the command that does, or the flags that make it take everything.
    /// None where there is no command.
    #[cfg(test)]
    pub way_words: &'static [&'static str],
    /// What is printed under a thing that stays, after `To take it away:`. A folder that is measured gets the line that removes it instead, and the app the one
    /// of `app_away`.
    pub how: &'static str,
    pub after: After,
    pub place: Place,
    /// Whether the row is a Mac's only (the system keeps it, or the page that says it is the Mac's).
    pub on_a_mac_only: bool,
}

const fn row(key: &'static str, after: After, place: Place, what: &'static str, says: &'static [&'static str]) -> Row {
    #[cfg(not(test))]
    let _ = (key, says);
    Row {
        #[cfg(test)]
        key,
        #[cfg(test)]
        says,
        what,
        #[cfg(test)]
        way_words: &[],
        how: "",
        after,
        place,
        on_a_mac_only: false,
    }
}

fn settings_folder(host: &Host) -> Option<PathBuf> {
    Some(host.settings.clone())
}

fn state_folder(host: &Host) -> Option<PathBuf> {
    Some(host.data.clone())
}

fn panes_folder(host: &Host) -> Option<PathBuf> {
    host.pane_bin.clone()
}

fn pictures_folder(host: &Host) -> Option<PathBuf> {
    host.pictures.clone()
}

/// Every place that Cursio writes to outside the folder of the app, in the order that the page and the command say them. The first three are Cursio's own folders; the
/// rest were written because a person let Cursio set up an agent, install completions, draw on the screen or run a Task.
pub const PLACES: &[Row] = &[
    row("settings", After::Stays, Place::Folder(settings_folder), tr_const!("Your settings and plugins"), &["~/.config/cursio"]),
    row(
        "state",
        After::Stays,
        Place::Folder(state_folder),
        tr_const!("Cursio's state and logs (the adapters, and the scratch folder of each Thread that began with no project)"),
        &["~/Library/Application Support/Cursio"],
    ),
    row("panes", After::Stays, Place::Folder(panes_folder), tr_const!("The link that Cursio's own panes use for the cursio command"), &["~/.cursio/bin"]),
    Row {
        how: "delete the ones you do not want; the one that `hooks uninstall` leaves is your own file as it was before Cursio first changed it (of a file that Cursio made itself, which was none before, it is the file as it stood just before its hooks were taken out, with the hooks in it)",
        ..row(
            "backups",
            After::Stays,
            Place::Spread,
            tr_const!("Copies of agent files: beside each agent file that Cursio changed, NAME.cursio-backup keeps it as it was before Cursio changed it"),
            &[".cursio-backup"],
        )
    },
    Row {
        #[cfg(test)]
        way_words: &["cursio completions uninstall"],
        ..row(
            "completions",
            After::Taken,
            Place::Spread,
            "The completions that `cursio completions install` wrote",
            &[
                "~/.zsh/completions",
                "~/.local/share/bash-completion/completions/cursio",
                "~/.config/fish/completions/cursio.fish",
                "~/.zshrc",
                "~/.bash_profile",
            ],
        )
    },
    Row {
        #[cfg(test)]
        way_words: &["cursio mcp uninstall"],
        ..row("tools", After::Taken, Place::Spread, "Cursio's tools on an agent's list", &["Cursio's tools on an agent's list"])
    },
    Row {
        #[cfg(test)]
        way_words: &["cursio hooks uninstall claude --usage"],
        ..row("status-line", After::Taken, Place::Spread, "Claude Code's status line", &["Claude Code's status line"])
    },
    Row {
        how: "omp and Codex go on reading what is there, so edit those by hand to what you want",
        ..row(
            "agent-keys",
            After::Stays,
            Place::Spread,
            tr_const!("Keys in agents' own settings that you set through Cursio: the model roles of omp (config.yml in ~/.omp/agent) and four keys of Codex's ~/.codex/config.toml"),
            &["omp's `config.yml`", "~/.codex/config.toml"],
        )
    },
    Row {
        #[cfg(test)]
        way_words: &["--keep 0 --days 0"],
        how: "in each project, run: cursio checkpoint prune --keep 0 --days 0",
        ..row(
            "checkpoints",
            After::Stays,
            Place::Spread,
            tr_const!("Checkpoints in your projects: commits under refs/cursio/checkpoints/ in each project's own .git"),
            &["refs/cursio/checkpoints/"],
        )
    },
    Row {
        #[cfg(test)]
        way_words: &["cursio worktree archive"],
        how: "in each project, run: cursio worktree archive TASK",
        ..row(
            "worktrees",
            After::Stays,
            Place::Spread,
            tr_const!("The Worktrees of your Tasks (the folder PROJECT-worktrees/TASK next to a project) and their cursio/TASK branches"),
            &["<project>-worktrees/<task>", "`cursio/<task>`"],
        )
    },
    Row {
        how: "delete ~/.cursio/bin on that computer (a Windows PC keeps its builds in %LOCALAPPDATA%\\Programs\\Cursio)",
        ..row(
            "far-builds",
            After::Stays,
            Place::Spread,
            tr_const!("Builds on each Computer that you gave one with Install Cursio (Settings, Computers)"),
            &["**Install Cursio**"],
        )
    },
    row("pictures", After::Stays, Place::Folder(pictures_folder), tr_const!("Pictures from Point at the screen"), &["~/Library/Caches/Cursio/points"]),
    Row {
        on_a_mac_only: true,
        ..row("login-item", After::Taken, Place::Spread, "Open Cursio at login", &["Open Cursio at login"])
    },
    Row {
        on_a_mac_only: true,
        how: "they go by themselves after ninety days; nothing takes them out sooner",
        ..row(
            "spotlight",
            After::Stays,
            Place::Spread,
            tr_const!("Spotlight's names of your newest Threads (up to 300, with the agent and the project)"),
            &["Spotlight"],
        )
    },
    Row {
        on_a_mac_only: true,
        #[cfg(test)]
        way_words: &["tccutil reset All dev.cursio.terminal"],
        how: "run `tccutil reset All dev.cursio.terminal` in Terminal, or take each one out in System Settings, Privacy & Security",
        ..row("privacy", After::Stays, Place::Spread, tr_const!("What macOS keeps of your Privacy answers, under the name of the app"), &["Privacy & Security"])
    },
    Row {
        on_a_mac_only: true,
        how: "press Clear browsing data in the Browser settings of a Browser pane before you delete the app, or delete ~/Library/WebKit/dev.cursio.terminal/WebsiteDataStore by hand",
        ..row(
            "browser",
            After::Stays,
            Place::Spread,
            tr_const!("The logins and cookies of the pages you opened in Cursio's own Browser, which macOS keeps under the name of the app"),
            &["~/Library/WebKit/dev.cursio.terminal/WebsiteDataStore", "Clear browsing data"],
        )
    },
    // Its line is `app_away()`: a Mac drags the app to the Trash and a PC deletes the folder of the program, so the words are not in the table.
    row("app", After::Stays, Place::App, tr_const!("The app"), &["drag Cursio from Applications"]),
];

/// How the app is taken away by hand. The command never does it: the app is what runs the command.
#[cfg(target_os = "macos")]
fn app_away() -> &'static str {
    "quit Cursio with Quit and End All Panes and drag it from Applications to the Trash by hand"
}

/// A PC has no Trash to drag the app to. A copy that Windows Setup put in place is taken out under Settings, Apps, by the uninstaller that Setup left beside the builds (`pc::Leaving::Setup`), which
/// takes away what Setup wrote besides the folder (the entry of Apps, the Start menu, the menu of Explorer, the PATH): deleting the folder alone would leave those pointing at nothing. A copy that was
/// unpacked from a zip has no uninstaller, and its folder is the whole of it.
#[cfg(windows)]
fn app_away() -> &'static str {
    "quit Cursio with Quit and End All Panes and take it out under Settings, Apps (Windows Setup left an uninstaller there); a copy that was unpacked from a zip has none, and its folder is deleted by hand"
}

#[cfg(not(any(target_os = "macos", windows)))]
fn app_away() -> &'static str {
    "quit Cursio with Quit and End All Panes and delete the folder of the program by hand"
}

// ---- where it is run -----------------------------------------------------------------------------------------------------------------

/// The folders and the disk that a run looks at. `Host::real` is this computer; a test gives a home of its own and a disk that looks nowhere else.
pub struct Host {
    /// The program of this app (when a link to it can last), the folders of the PATH, and the home folder.
    pub gathered: Gathered,
    /// The disk that the link of the command is looked for on and taken from.
    pub disk: Box<dyn Disk>,
    /// Cursio's state folder.
    pub data: PathBuf,
    /// Cursio's settings folder: where the standard place is, whatever `CURSIO_CONFIG` says of the one file.
    pub settings: PathBuf,
    /// The folder of the link that Cursio's own panes use for the command.
    pub pane_bin: Option<PathBuf>,
    /// The folder of the pictures from Point at the screen.
    pub pictures: Option<PathBuf>,
    /// The `.app` folder that this program runs from, on a Mac.
    pub app: Option<PathBuf>,
}

impl Host {
    pub fn home(&self) -> &Path {
        &self.gathered.home
    }

    /// This computer.
    pub fn real() -> Host {
        let gathered = Gathered::of_this_app().with_own_path();
        let home = gathered.home.clone();
        let app = std::env::current_exe().ok().and_then(|exe| exe.ancestors().find(|folder| folder.extension().is_some_and(|ext| ext == "app")).map(Path::to_path_buf));
        let cursio_home = std::env::var_os("CURSIO_HOME");
        let (data, pictures_home) = persons_folders(cursio_home.clone(), crate::config::data_dir(), in_a_safe_start(), persons_home(), persons_data_dir);
        Host {
            gathered,
            disk: Box::new(RealDisk),
            data,
            settings: crate::os_paths::config_dir().join("cursio"),
            // The folder of the panes' own link is the one that is on the PATH of this pane, whichever home it was given: the step of the link leaves it alone by that (`link_path`).
            pane_bin: command_link::panes::bin_in(cursio_home.as_deref(), Some(&home)),
            pictures: Self::pictures_here(pictures_home),
            app,
        }
    }

    #[cfg(feature = "gui")]
    fn pictures_here(cursio_home: Option<std::ffi::OsString>) -> Option<PathBuf> {
        Some(crate::region::directory_in(cursio_home))
    }

    /// The headless build draws nothing on a screen, so it has no pictures.
    #[cfg(not(feature = "gui"))]
    fn pictures_here(_cursio_home: Option<std::ffi::OsString>) -> Option<PathBuf> {
        None
    }
}

/// The state folder, and the home that the pictures are found from, as a card of what stays names them. They are what the environment says (`CURSIO_HOME`, and `config::data_dir`, which it moves), except in a
/// safe start (`recovery::safe`): its window and the panes of it have `CURSIO_HOME` at an empty folder of their own under the temporary folder, which goes with the window. A command typed in one of those panes
/// would name that folder as the state that stays, with the line that deletes it, and say nothing of the person's history, layout and drafts, which stay where a Cursio of theirs keeps them: in the home that
/// the safe start was told of (`persons_home`: the `CURSIO_HOME` of the Cursio that it was started from) and, where it was told of none, in the usual folder (`usual`).
fn persons_folders(
    cursio_home: Option<std::ffi::OsString>,
    data: PathBuf,
    safe: bool,
    persons_home: Option<std::ffi::OsString>,
    usual: impl FnOnce() -> PathBuf,
) -> (PathBuf, Option<std::ffi::OsString>) {
    match (safe, persons_home) {
        (true, Some(home)) => (PathBuf::from(&home), Some(home)),
        (true, None) => (usual(), None),
        // Anywhere else it is what the environment says: a home that a program that is not in a safe start happens to be told of is not the person's.
        (false, _) => (data, cursio_home),
    }
}

/// Whether this program is the window of a safe start or runs in a pane of it. A build with no window has no safe start.
#[cfg(feature = "gui")]
fn in_a_safe_start() -> bool {
    crate::recovery::in_a_safe_start()
}

#[cfg(not(feature = "gui"))]
fn in_a_safe_start() -> bool {
    false
}

/// The `CURSIO_HOME` of the person's own Cursio that this safe start was told of, if it is one and was told of one.
#[cfg(feature = "gui")]
fn persons_home() -> Option<std::ffi::OsString> {
    crate::recovery::persons_home()
}

#[cfg(not(feature = "gui"))]
fn persons_home() -> Option<std::ffi::OsString> {
    None
}

/// The folder that a Cursio of the person's has for its state when it has no `CURSIO_HOME` of its own: where `config::data_dir` goes when `CURSIO_HOME` says nothing (`Places::keeps_apart` takes it to be the person's own).
#[cfg(not(test))]
fn persons_data_dir() -> PathBuf {
    crate::os_paths::data_dir()
}

/// A test has no person's folder, and `os_paths::data_dir` is not there for it: none that a test builds asks it (`persons_folders` is given the folder by the test).
#[cfg(test)]
fn persons_data_dir() -> PathBuf {
    crate::config::data_dir()
}

/// How the session server stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Server {
    NotRunning,
    /// Something is at its socket that does not answer as the server does: what it is.
    Troubled(String),
    Running { panes: usize },
}

/// How the login item (Open Cursio at login) stands. A build with no window (a computer that only serves sessions) has none and can only say so; the other
/// words are read from the Settings switch's own code, which that build does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    #[cfg(any(feature = "gui", test))]
    On,
    #[cfg(any(feature = "gui", test))]
    Off,
    /// Registered, and macOS waits for the person to allow it in System Settings.
    #[cfg(any(feature = "gui", test))]
    WaitingForApproval,
    /// The system does not say: a Mac, for a Cursio that is not run from an app in Applications; a PC, where Windows would not say what is there, or for a Cursio that runs from the folder of a build and
    /// has no launcher beside it to tell an entry of its own by (`login_cannot_be_told`).
    #[cfg(any(feature = "gui", test))]
    CannotTell,
    /// There is a login item, and it starts something else than this install: another install of Cursio on the same PC, or an entry that this one cannot read as its own. It is not this
    /// install's to take away, so a Remove of this one leaves it.
    #[cfg(any(feature = "gui", test))]
    Another,
    /// This build or this system has no login item.
    NotHere,
}

/// What a run needs beyond the files of the home. `Real` is this computer.
pub trait Outside {
    /// The folders of zsh's `fpath`, where the script of zsh's completions may be (slow: zsh is asked, as `completions install` asks it).
    fn zsh_folders(&self) -> Vec<PathBuf>;
    /// A verb of the command line that has its own way back, with the words after `cursio`: `["hooks", "uninstall", "--dry-run"]`. The exit code.
    fn verb(&self, words: &[String]) -> i32;
    fn server(&self) -> Server;
    /// Tells the server to end, and so the programs in its panes.
    fn end_server(&self) -> Result<(), String>;
    /// Whether this program runs in a pane of the server, which an end of the server would end with it.
    fn in_a_pane(&self) -> bool;
    /// Whether this program is the window of a safe start or runs in a pane of it. That window keeps to an empty folder of its own, which has no session server, so the server of the person's own
    /// Cursio is not where this program looks for one: the step of the server leaves it to the person and does not say that none runs. A stand-in that is not asked is in none.
    fn in_a_safe_start(&self) -> bool {
        false
    }
    fn login_item(&self) -> Login;
    /// Switches the login item off, and says how it stands then.
    fn login_item_off(&self) -> Result<Login, String>;
    /// What each agent has of Cursio's now. Only a window asks (see `Runner`): it plans a take-out from this and reads from it which agents are out afterwards. The command line has
    /// the verbs say it, so a stand-in that is only for the command has nothing to give.
    fn agents_have(&self) -> Vec<Has> {
        Vec::new()
    }
    /// Step `at` (one of the first four) for the agents of `plan` that have something it takes, as a window does it: agent by agent, and what went wrong with an agent in its own
    /// words. `None` where the one who is asked has no hands of its own for it: the step is then the verb of the command line, which says only how it ended.
    fn agents_step(&self, _at: usize, _plan: &[Has]) -> Option<Vec<Trouble>> {
        None
    }
}

/// Runs the verb that `words` name, in this process: what `Real::verb` does, and what a test's stand-in does when it is to change the files of its own home.
pub fn run_verb(words: &[String]) -> i32 {
    let Some((verb, rest)) = words.split_first() else {
        return 2;
    };
    match (verb.as_str(), rest.split_first()) {
        ("hooks", Some((word, args))) if word == "uninstall" => crate::install::command("uninstall", args),
        ("library", Some(_)) => crate::library_cmd::command(rest),
        ("mcp", Some((word, args))) if word == "uninstall" => crate::mcp_setup::change(true, args),
        _ => 2,
    }
}

/// This computer.
pub struct Real;

impl Outside for Real {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        crate::completions::ask_zsh_fpath()
    }

    fn verb(&self, words: &[String]) -> i32 {
        run_verb(words)
    }

    fn server(&self) -> Server {
        use crate::server_cmd::{Standing, standing};
        match standing() {
            Standing::NotRunning => Server::NotRunning,
            Standing::Troubled(why) => Server::Troubled(why),
            Standing::Running(facts) => Server::Running { panes: facts.panes },
        }
    }

    fn end_server(&self) -> Result<(), String> {
        crate::server::ask(crate::wire::Request::Shutdown).map(|_| ()).map_err(|error| crate::control::server_words(&error))
    }

    fn in_a_pane(&self) -> bool {
        ["CURSIO_PANE", "CURSIO_SOCK"].iter().any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
    }

    fn in_a_safe_start(&self) -> bool {
        in_a_safe_start()
    }

    #[cfg(feature = "gui")]
    fn login_item(&self) -> Login {
        // Only a Mac and a PC have the entry that the switch in Settings writes.
        if !cfg!(any(target_os = "macos", windows)) {
            return Login::NotHere;
        }
        login_of(crate::settings_ui::login_item::status_now())
    }

    #[cfg(not(feature = "gui"))]
    fn login_item(&self) -> Login {
        Login::NotHere
    }

    #[cfg(feature = "gui")]
    fn login_item_off(&self) -> Result<Login, String> {
        if !cfg!(any(target_os = "macos", windows)) {
            return Ok(Login::NotHere);
        }
        crate::settings_ui::login_item::switch_off().map(login_of)
    }

    #[cfg(not(feature = "gui"))]
    fn login_item_off(&self) -> Result<Login, String> {
        Ok(Login::NotHere)
    }
}

#[cfg(feature = "gui")]
fn login_of(whose: crate::settings_ui::login_item::Whose) -> Login {
    use crate::settings_ui::login_item::{LoginItemStatus as Status, Whose};
    match whose {
        Whose::Another => Login::Another,
        Whose::This(Status::Enabled) => Login::On,
        Whose::This(Status::NotRegistered) => Login::Off,
        Whose::This(Status::RequiresApproval) => Login::WaitingForApproval,
        Whose::This(Status::NotFound | Status::Failed) => Login::CannotTell,
    }
}

// ---- the steps -----------------------------------------------------------------------------------------------------------------------

/// What a step came to when it did not fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    Done,
    /// There was nothing of Cursio's to take out.
    Nothing,
    /// Left for the person to do, said in the lines of the step.
    Skipped,
}

type Go = fn(&Ctx, bool, &mut dyn Write) -> Result<Told, String>;

#[derive(Clone, Copy)]
struct Step {
    title: &'static str,
    /// What runs, said beside the title.
    how: &'static str,
    go: Go,
}

/// What the steps look at.
struct Ctx<'a> {
    host: &'a Host,
    outside: &'a dyn Outside,
    /// The folders of zsh's `fpath`, asked once.
    fpath: &'a [PathBuf],
}

fn words(line: &[&str], dry: bool) -> Vec<String> {
    line.iter().map(|word| word.to_string()).chain(dry.then(|| "--dry-run".to_string())).collect()
}

/// A step that is a verb: what it says is printed by the verb, and its exit code is whether it was done.
fn by_verb(ctx: &Ctx, line: &[&str], dry: bool) -> Result<Told, String> {
    match ctx.outside.verb(&words(line, dry)) {
        0 => Ok(Told::Done),
        code => Err(format!("it ended with {code}; what it said is above")),
    }
}

fn the_hooks(ctx: &Ctx, dry: bool, _out: &mut dyn Write) -> Result<Told, String> {
    by_verb(ctx, &["hooks", "uninstall"], dry)
}

fn the_skill_link(ctx: &Ctx, dry: bool, _out: &mut dyn Write) -> Result<Told, String> {
    by_verb(ctx, &["library", "uninstall", "cursio"], dry)
}

fn the_tools(ctx: &Ctx, dry: bool, _out: &mut dyn Write) -> Result<Told, String> {
    by_verb(ctx, &["mcp", "uninstall"], dry)
}

fn the_status_line(ctx: &Ctx, dry: bool, _out: &mut dyn Write) -> Result<Told, String> {
    by_verb(ctx, &["hooks", "uninstall", "claude", "--usage"], dry)
}

fn the_completions(ctx: &Ctx, dry: bool, out: &mut dyn Write) -> Result<Told, String> {
    use crate::completions::uninstall::{Ask, SHELLS, run};
    let outcome = run(&Ask { shells: &SHELLS, named: false, folder: None, dry, summary: false }, ctx.host.home(), ctx.fpath, out);
    if !outcome.failed.is_empty() {
        return Err(outcome.failed.join("; "));
    }
    Ok(if outcome.taken == 0 { Told::Nothing } else { Told::Done })
}

/// A disk that looks at the real one and changes nothing, for the plan: the link is found as it is and `remove` says which it would take.
struct Looking<'a>(&'a dyn Disk);

impl Disk for Looking<'_> {
    fn entry(&self, dir: &Path) -> Entry {
        self.0.entry(dir)
    }

    fn writable(&self, dir: &Path) -> bool {
        self.0.writable(dir)
    }

    fn link(&self, _to: &Path, _at: &Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }

    fn unlink(&self, _at: &Path) -> std::io::Result<()> {
        Ok(())
    }

    fn make_dir(&self, _dir: &Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }

    fn mine(&self, dir: &Path) -> bool {
        self.0.mine(dir)
    }
}

/// The folders of the PATH that the step of the link looks in. A command that is run in a pane has the folder of the panes' own link on its PATH. That link is a row of `PLACES` that stays, and the
/// page says that this command touches none of those, so the folder is not looked in.
fn link_path(host: &Host) -> Option<Vec<PathBuf>> {
    host.gathered.path.as_ref().map(|dirs| dirs.iter().filter(|dir| Some(*dir) != host.pane_bin.as_ref()).cloned().collect())
}

fn the_command_link(ctx: &Ctx, dry: bool, out: &mut dyn Write) -> Result<Told, String> {
    if cfg!(windows) {
        let _ = writeln!(out, "Windows has no link of Cursio's: the launcher cursio.cmd is in the folder of the program, which goes when the program is taken away.");
        return Ok(Told::Nothing);
    }
    take_the_links(ctx, dry, out)
}

/// The step of the link on a system that has one: it takes away the links that go to this install, and says of each link that it left why it did. A link that went to this install when the plan was read and goes to another
/// when this runs is left, and a second try after a failure takes the links that are this install's then, which are the ones that failed and none that another install has made since.
fn take_the_links(ctx: &Ctx, dry: bool, out: &mut dyn Write) -> Result<Told, String> {
    let gathered = &ctx.host.gathered;
    let path = link_path(ctx.host);
    let know = command_link::Know { binary: gathered.binary.as_deref(), path: path.as_deref(), home: &gathered.home };
    let looking = Looking(&*ctx.host.disk);
    let disk: &dyn Disk = if dry { &looking } else { &*ctx.host.disk };
    let owned = Owned::new(disk, gathered.binary.as_deref());
    let done = command_link::remove_some(&know, &owned);
    let left = owned.into_left();
    let say_what_was_left = |out: &mut dyn Write| {
        for one in &left {
            let _ = writeln!(out, "{}", left_words(one, ctx.host.home()));
        }
    };
    let gone = match done {
        Ok(gone) => gone,
        Err(refused) => {
            // The person asked for the link to go and part of it went: Cursio does not make it again by itself at its next start, as after a Remove of Settings that took every one.
            if !dry && refused.taken > 0 {
                first_run::write(&ctx.host.data, Marker::Removed);
            }
            say_what_was_left(out);
            return Err(refused.words);
        }
    };
    if gone.is_empty() && left.is_empty() {
        let _ = writeln!(out, "There is no link of Cursio's to take away.");
        return Ok(Told::Nothing);
    }
    for link in &gone {
        let _ = writeln!(out, "{} the link {}", if dry { "Would take away" } else { "Took away" }, command_link::shown(link, Some(ctx.host.home())));
    }
    if !dry && !gone.is_empty() {
        // What Settings does when Remove is pressed: Cursio does not make the link again by itself at its next start.
        first_run::write(&ctx.host.data, Marker::Removed);
    }
    // What was left is the last line: it is the one that a window shows of a step that was left to the person.
    say_what_was_left(out);
    Ok(if left.is_empty() { Told::Done } else { Told::Skipped })
}

/// Where a person switches Open Cursio at login off on a Mac when the command could not.
#[cfg(any(feature = "gui", test))]
const SWITCH_OFF_ON_A_MAC: &str = "switch it off in System Settings, General, Login Items";

/// Where a person switches Open Cursio at login off when the command could not.
#[cfg(any(feature = "gui", test))]
const SWITCH_OFF_BY_HAND: &str = if cfg!(windows) { "switch it off in Cursio's Settings, General" } else { SWITCH_OFF_ON_A_MAC };

/// What is said of a login item that starts something else than this install: a Remove of this install leaves it, so it is said in the words of what stands and not of what would be done, and
/// the same line serves the plan and the run. The switch of Settings turns off whatever the item starts, so the person who wants it off has the same way as for one that could not be read.
#[cfg(any(feature = "gui", test))]
fn login_is_anothers() -> String {
    format!("Open Cursio at login starts something other than this install of Cursio (another install, perhaps), so it is left as it is. If you want it off, {SWITCH_OFF_BY_HAND}.")
}

/// What is said of a login item that cannot be read, in the words of the system that is `windows` or is not, so that one test says both. A Mac says nothing of a Cursio that does not run from an app in
/// Applications. A PC may be refused when the entry is read, and a Cursio that runs from the folder of a build has no launcher beside it to tell an entry of its own by: the switch in its own Settings stands
/// off for it, so a person is not sent there but to the list that Windows keeps of what starts when they sign in, which shows the entry whichever install wrote it.
#[cfg(any(feature = "gui", test))]
fn login_cannot_be_told(windows: bool) -> String {
    let (why, off) = if windows {
        ("Windows did not say what starts when you sign in, or this copy of Cursio runs from the folder of a build and has no entry of its own", "switch it off in Windows Settings, under Apps, Startup")
    } else {
        ("a Mac says nothing of a Cursio that does not run from an app in Applications", SWITCH_OFF_ON_A_MAC)
    };
    format!("Cursio cannot tell whether Open Cursio at login is on here ({why}). If it is, {off}.")
}

fn the_login_item(ctx: &Ctx, dry: bool, out: &mut dyn Write) -> Result<Told, String> {
    #[cfg(not(any(feature = "gui", test)))]
    let _ = dry;
    match ctx.outside.login_item() {
        Login::NotHere => {
            let _ = writeln!(out, "This build has no login item.");
            Ok(Told::Nothing)
        }
        #[cfg(any(feature = "gui", test))]
        Login::Another => {
            let _ = writeln!(out, "{}", login_is_anothers());
            Ok(Told::Skipped)
        }
        #[cfg(any(feature = "gui", test))]
        Login::Off => {
            let _ = writeln!(out, "Open Cursio at login is off already.");
            Ok(Told::Nothing)
        }
        #[cfg(any(feature = "gui", test))]
        Login::CannotTell => {
            let _ = writeln!(out, "{}", login_cannot_be_told(cfg!(windows)));
            Ok(Told::Skipped)
        }
        #[cfg(any(feature = "gui", test))]
        Login::On | Login::WaitingForApproval if dry => {
            let _ = writeln!(out, "Open Cursio at login is on: it would be switched off.");
            Ok(Told::Done)
        }
        #[cfg(any(feature = "gui", test))]
        Login::On | Login::WaitingForApproval => match ctx.outside.login_item_off()? {
            Login::Off => {
                let _ = writeln!(out, "Switched Open Cursio at login off.");
                Ok(Told::Done)
            }
            // It was this install's when the step looked, and it was read again at the moment of taking: another install wrote it in between, so it is left.
            Login::Another => {
                let _ = writeln!(out, "{}", login_is_anothers());
                Ok(Told::Skipped)
            }
            _ => Err(format!("it is still on; {SWITCH_OFF_BY_HAND}")),
        },
    }
}

/// What is said where the server is not asked for because this is a safe start: its folder has none, and one that the person opened the usual way keeps its socket in their own folder, which this program does not
/// open. The line is the plan's and the run's, and the window shows it under the step as it shows the other lines that leave a step to the person.
const SERVER_IN_A_SAFE_START: &str = "This Cursio was started without plugins or your saved tabs. It keeps to a folder of its own and has no session server, so the server of a Cursio that you opened the usual way \
     was not looked for. If one is open, quit it with Quit and End All Panes, or run `cursio --kill-server` in a terminal that is not in Cursio.";

fn the_server(ctx: &Ctx, dry: bool, out: &mut dyn Write) -> Result<Told, String> {
    if ctx.outside.in_a_safe_start() {
        let _ = writeln!(out, "{SERVER_IN_A_SAFE_START}");
        return Ok(Told::Skipped);
    }
    match ctx.outside.server() {
        Server::NotRunning => {
            let _ = writeln!(out, "No session server runs here.");
            Ok(Told::Nothing)
        }
        Server::Troubled(why) => Err(crate::server_cmd::troubled_words(&why)),
        Server::Running { panes } if ctx.outside.in_a_pane() => {
            let _ = writeln!(
                out,
                "The session server runs with {panes} panes and this command runs in one of them: ending it here would cut this command off. \
                 Quit Cursio with Quit and End All Panes, or run `cursio --kill-server` in a terminal that is not one of its panes."
            );
            Ok(Told::Skipped)
        }
        Server::Running { panes } if dry => {
            let _ = writeln!(out, "The session server runs with {panes} panes: it would be told to end, and so would the programs in them.");
            Ok(Told::Done)
        }
        Server::Running { .. } => {
            ctx.outside.end_server()?;
            let _ = writeln!(out, "The session server was told to end, and the programs in its panes with it.");
            Ok(Told::Done)
        }
    }
}

/// The steps, in the order of section 8 of `docs/INSTALL.md`.
const STEPS: &[Step] = &[
    Step { title: tr_const!("Take Cursio's status out of your agents"), how: "cursio hooks uninstall", go: the_hooks },
    Step { title: tr_const!("Take the cursio skill link out of your agents"), how: "cursio library uninstall cursio", go: the_skill_link },
    Step { title: tr_const!("Take Cursio's tools off your agents' lists"), how: "cursio mcp uninstall", go: the_tools },
    Step { title: tr_const!("Give Claude Code its own status line back"), how: "cursio hooks uninstall claude --usage", go: the_status_line },
    Step { title: tr_const!("Take out the shell completions that Cursio wrote"), how: "cursio completions uninstall", go: the_completions },
    Step { title: tr_const!("Take away the cursio command link"), how: "the link that Settings, Terminal, Command line, Remove takes away", go: the_command_link },
    Step { title: tr_const!("Switch Open Cursio at login off"), how: "Settings, General", go: the_login_item },
    Step { title: tr_const!("End the session server and the programs in its panes"), how: "cursio --kill-server", go: the_server },
];

/// Goes through `steps`, each as a plan (`dry`: what it would do) or for real. The next step runs whatever the one before it did. How many could not be done.
fn go_through(ctx: &Ctx, steps: &[Step], dry: bool, out: &mut dyn Write) -> usize {
    let mut failed = 0;
    for (at, step) in steps.iter().enumerate() {
        let _ = writeln!(out, "{}. {} ({})", at + 1, step.title, step.how);
        match (step.go)(ctx, dry, out) {
            Ok(Told::Done) if !dry => {
                let _ = writeln!(out, "   done");
            }
            Ok(Told::Nothing) => {
                let _ = writeln!(out, "   nothing to do");
            }
            Ok(Told::Skipped) => {
                let _ = writeln!(out, "   left to you, as said above");
            }
            Ok(Told::Done) => {}
            Err(why) => {
                let _ = writeln!(out, "   not done: {why}");
                failed += 1;
            }
        }
    }
    failed
}

// ---- the steps, for a window ---------------------------------------------------------------------------------------------------------
//
// Settings has two doors to this command: `Take Cursio out of all my agents` (Agents) runs the first four steps and `Remove Cursio from this Mac…` (About) runs all of them. Each
// is a sheet that says what it will do, ticks the steps as they run and says what came of each, so it needs what the command prints as things it can read: the steps one at a
// time, what went wrong with which agent, and what stays. It runs the SAME `STEPS` through the same `Outside`, so a test gives a stand-in and no test ends a real server or edits
// a real agent's file.

/// How many of the steps are about the agents: the first four (hooks, skill link, tools, status line). The door of Settings, Agents runs these and no more.
pub const AGENT_STEPS: usize = 4;

/// The step of the completions, the first that is not about the agents: the only one that asks zsh where its folders are.
const COMPLETIONS_AT: usize = AGENT_STEPS;

/// The steps after the completions, by their place in `STEPS`: the link of the command, the login item and the session server. A window says what each would do under its title (`ahead`).
pub const LINK_AT: usize = AGENT_STEPS + 1;
pub const LOGIN_AT: usize = AGENT_STEPS + 2;
pub const SERVER_AT: usize = AGENT_STEPS + 3;

/// What one agent has of Cursio's, as each of the first four steps takes it out: its hooks (for pi and OpenCode, their extension), the `cursio` skill link, Cursio's tools on its list,
/// and, for Claude Code, Cursio's status line. A window reads it before a take-out, to say which agents change and what comes out of each, and after it, to say which are out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Has {
    pub agent: VendorId,
    pub hooks: bool,
    pub skill: bool,
    pub tools: bool,
    pub status_line: bool,
}

impl Has {
    /// Whether step `at` (0 to 3, the order of `STEPS`) has something of Cursio's to take out of this agent.
    pub fn at(&self, at: usize) -> bool {
        match at {
            0 => self.hooks,
            1 => self.skill,
            2 => self.tools,
            3 => self.status_line,
            _ => false,
        }
    }

    /// Whether any of the four steps has.
    pub fn any(&self) -> bool {
        (0..AGENT_STEPS).any(|at| self.at(at))
    }
}

/// What went wrong with one agent in a step, as a cause that a person can read (`io_words`), with the agent's name in front where the code behind the step says it so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub agent: VendorId,
    pub text: String,
}

/// How a step ended, as a window ticks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    Done,
    /// There was nothing of Cursio's to take out.
    Nothing,
    /// Left for the person to do: the lines of the step say how.
    Skipped,
    /// It could not be done, and why.
    Failed(String),
}

/// What one step did: how it ended, what went wrong with which agent (the four steps about the agents, where the one asked has hands of its own for them), and the lines the step
/// said by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub came: Came,
    pub trouble: Vec<Trouble>,
    pub lines: Vec<String>,
}

/// The titles of the steps, in the order they run.
pub fn titles() -> Vec<&'static str> {
    STEPS.iter().map(|step| step.title).collect()
}

/// The steps of the list for a window: each is run by itself, so that the window can tick it when it ends and say what came of it before the next begins. It is made where the
/// steps run (not on the window's thread): the step of the completions asks zsh, which is slow.
pub struct Runner<'a> {
    host: &'a Host,
    outside: &'a dyn Outside,
    /// The folders of zsh's `fpath`, asked once, and only by the step that reads them.
    fpath: std::cell::OnceCell<Vec<PathBuf>>,
}

impl<'a> Runner<'a> {
    pub fn new(host: &'a Host, outside: &'a dyn Outside) -> Runner<'a> {
        Runner { host, outside, fpath: std::cell::OnceCell::new() }
    }

    /// Does step `at` for real. `plan` is the agents that have something of Cursio's (`Outside::agents_have`), which the four steps about the agents are for; the others read none.
    /// The next step runs whatever this one did, and a step that cannot be done says why in its `came`.
    pub fn step(&self, at: usize, plan: &[Has]) -> Ran {
        let Some(step) = STEPS.get(at) else {
            return Ran { came: Came::Failed(format!("there is no step {}", at + 1)), trouble: Vec::new(), lines: Vec::new() };
        };
        if at < AGENT_STEPS
            && let Some(trouble) = self.outside.agents_step(at, plan)
        {
            let came = match trouble.first() {
                Some(first) => Came::Failed(first.text.clone()),
                None if plan.iter().any(|has| has.at(at)) => Came::Done,
                None => Came::Nothing,
            };
            return Ran { came, trouble, lines: Vec::new() };
        }
        let fpath: &[PathBuf] = if at == COMPLETIONS_AT { self.fpath.get_or_init(|| self.outside.zsh_folders()) } else { &[] };
        ran_of(step.go, &Ctx { host: self.host, outside: self.outside, fpath })
    }
}

/// Runs `go` for real, once, and says how it ended as a window ticks it, with the lines it said.
fn ran_of(go: Go, ctx: &Ctx) -> Ran {
    let mut out = Vec::new();
    let came = match go(ctx, false, &mut out) {
        Ok(Told::Done) => Came::Done,
        Ok(Told::Nothing) => Came::Nothing,
        Ok(Told::Skipped) => Came::Skipped,
        Err(why) => Came::Failed(why),
    };
    Ran { came, trouble: Vec::new(), lines: String::from_utf8_lossy(&out).lines().map(str::to_string).collect() }
}

/// What a second try is for, from how the steps ended (`ticks`, in order) and what the agents have now (`now`, read again before the try): each step that could not be done, and for the four about
/// the agents, the agents it is to be done for again. Those are the agents that the step said it could not take something out of and that still have it. An agent that was taken out meanwhile, by
/// hand or from another window, is not asked for again; one that the step did take out is not asked for the same step again, whatever it has by now; and one that was not in what the person
/// confirmed is not in the try at all. A step that has no agents (the link, the login item, the session server) comes with none, and looks at what is there when it runs.
pub fn omitted(ticks: &[Ran], now: &[Has]) -> Vec<(usize, Vec<Has>)> {
    let failed = ticks.iter().enumerate().filter(|(_, ran)| matches!(ran.came, Came::Failed(_)));
    failed.map(|(at, ran)| (at, now.iter().filter(|has| has.at(at) && ran.trouble.iter().any(|one| one.agent == has.agent)).copied().collect())).collect()
}

// ---- what the rest of the steps would do ----------------------------------------------------------------------------------------------

/// What the steps after the agents would do on this computer, read with nothing changed, for a window to say before the press: the same facts that `--dry-run` prints as lines, but as facts,
/// because a window says them in the person's language. The step of the completions is not here: it asks zsh where its folders are, and a plan that asked it for a line would be slow and,
/// without the answer, would say too little; the title of the step says what it takes out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ahead {
    /// The lines under the step of the link: the links of the command that would be taken away, as a person is shown a path, and then, for each link that would be left, why, in the words that the step ends with after the
    /// press, so that the sheet says before the press what it says after.
    pub links: Vec<String>,
    pub login: Login,
    pub server: Server,
    /// Whether this program runs in a pane of the server, in which case the step leaves the server to the person.
    pub in_a_pane: bool,
}

/// What the link, the login item and the server steps would do. Nothing is changed: the link is looked for on a disk that takes nothing away (`Looking`).
pub fn ahead(host: &Host, outside: &dyn Outside) -> Ahead {
    let gathered = &host.gathered;
    let links = if cfg!(windows) {
        Vec::new()
    } else {
        let path = link_path(host);
        let know = command_link::Know { binary: gathered.binary.as_deref(), path: path.as_deref(), home: &gathered.home };
        // The links of this install only, as the press then reads them: a link that another install keeps its command in is not said to go, and is said to stay, in the words that the step ends with.
        let looking = Looking(&*host.disk);
        let owned = Owned::new(&looking, gathered.binary.as_deref());
        let mut lines: Vec<String> = command_link::remove_some(&know, &owned).unwrap_or_default().iter().map(|link| command_link::shown(link, Some(host.home()))).collect();
        lines.extend(owned.into_left().iter().map(|one| left_words(one, host.home())));
        lines
    };
    Ahead { links, login: outside.login_item(), server: outside.server(), in_a_pane: outside.in_a_pane() }
}

// ---- what stays ----------------------------------------------------------------------------------------------------------------------

/// How much a folder holds. A walk stops after this many entries, so that a folder of a million small files does not hold the command for minutes.
const MOST_ENTRIES: usize = 250_000;

/// The size of a folder: the bytes of its files, links not followed, and whether that is all of it (false where the walk stopped after `most` entries and there was more, or where a folder
/// or a file in it is there and could not be read: what is behind it was not seen, and a size that left it out would say less than is there). A folder that is not there holds nothing.
fn measure(folder: &Path, most: usize) -> (u64, bool) {
    use std::io::ErrorKind::NotFound;
    let (mut bytes, mut seen, mut whole) = (0u64, 0usize, true);
    let mut todo = vec![folder.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == NotFound => continue,
            Err(_) => {
                whole = false;
                continue;
            }
        };
        for entry in entries {
            let Ok(entry) = entry else {
                whole = false;
                continue;
            };
            seen += 1;
            if seen > most {
                return (bytes, false);
            }
            let meta = match entry.metadata() {
                Ok(meta) => meta,
                // A file that went between the listing and the question is not there.
                Err(error) if error.kind() == NotFound => continue,
                Err(_) => {
                    whole = false;
                    continue;
                }
            };
            if meta.is_dir() {
                todo.push(entry.path());
            } else {
                bytes += meta.len();
            }
        }
    }
    (bytes, whole)
}

/// What `measure` found as a size said beside a name. `size_words` is the ladder of `figures` that Storage reads the same bytes by: the window's own, or the English one for the line that the
/// command prints. In English as the command prints it: a walk that did not see all of it says `at least`, as Storage does of a folder that it did not read to its end, and one that saw
/// nothing of it (the folder cannot be read) says `unknown`, and not a size of nothing.
fn size_said(measured: (u64, bool), size_words: fn(u64) -> String) -> String {
    match measured {
        (bytes, true) => size_words(bytes),
        (0, false) => "unknown".to_string(),
        (bytes, false) => format!("at least {}", size_words(bytes)),
    }
}

/// `size_said` in the words of the window.
fn size_said_in_window(measured: (u64, bool), size_words: fn(u64) -> String) -> String {
    match measured {
        (bytes, true) => size_words(bytes),
        (0, false) => tr!("unknown").to_string(),
        (bytes, false) => tr_f!("at least {sum}", sum = size_words(bytes)),
    }
}

/// The line that takes a folder away, for the shell of this system.
fn take_folder_away(folder: &Path) -> String {
    take_folder_away_in(cfg!(windows), folder)
}

/// `take_folder_away` for the shell of a Windows or of a Unix, so that a test on either asks for both. `-LiteralPath` and not `-Path`: PowerShell reads `[`, `]` and `*` in a `-Path` as a
/// pattern, and a folder called `[old]` is not found by its own name (the same line as `Set-Location -LiteralPath` of `os_shell`).
fn take_folder_away_in(windows: bool, folder: &Path) -> String {
    let path = folder.display().to_string();
    if windows {
        format!("Remove-Item -Recurse -Force -LiteralPath {}", crate::completions::powershell_quoted(&path))
    } else {
        format!("rm -r {}", crate::completions::single_quoted(&path))
    }
}

/// One place that stays, as a window shows it: what it is, and for a folder where it is and how much it holds, and the line that takes it away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stays {
    /// What it is, as `PLACES` says it (a text of the window: `tr!` gives it in the person's language).
    pub what: &'static str,
    /// Where it is, as a person is shown a path, for a place that is a folder or the app.
    pub shown: Option<String>,
    /// How much it holds, for a place that was measured.
    pub size: Option<String>,
    /// The line that takes it away.
    pub away: String,
}

impl Stays {
    /// The line that names it, in English, as the command prints it.
    fn title(&self) -> String {
        match (&self.shown, &self.size) {
            (Some(shown), Some(size)) => format!("{}: {shown} ({size})", self.what),
            _ => self.what.to_string(),
        }
    }
}

/// Each row of `PLACES` that stays, in the order of the table: a folder with its size and the line that removes it, and the rest with how to take it away by hand. It reads the disk
/// (a walk of each folder that stops after `MOST_ENTRIES`), so a window asks it off its own thread.
pub fn stays(host: &Host) -> Vec<Stays> {
    stays_in(host, |bytes| crate::figures::size_words(bytes), true)
}

/// `stays` with the sizes said by `size_words`: in the words of the window for its sheet (`window`), in English for the command.
fn stays_in(host: &Host, size_words: fn(u64) -> String, window: bool) -> Vec<Stays> {
    let sized = |folder: &Path| {
        let measured = measure(folder, MOST_ENTRIES);
        if window { size_said_in_window(measured, size_words) } else { size_said(measured, size_words) }
    };
    let mut places = Vec::new();
    for row in PLACES.iter().filter(|row| row.after == After::Stays && (!row.on_a_mac_only || cfg!(target_os = "macos"))) {
        let shown = |folder: &Path| command_link::shown(folder, Some(host.home()));
        let place = match row.place {
            Place::Spread => Stays { what: row.what, shown: None, size: None, away: row.how.to_string() },
            Place::Folder(of) => {
                let Some(folder) = of(host).filter(|folder| folder.is_dir()) else { continue };
                Stays { what: row.what, shown: Some(shown(&folder)), size: Some(sized(&folder)), away: take_folder_away(&folder) }
            }
            Place::App => match host.app.as_deref().filter(|app| app.is_dir()) {
                Some(app) => Stays { what: row.what, shown: Some(shown(app)), size: Some(sized(app)), away: app_away().to_string() },
                None => Stays { what: row.what, shown: None, size: None, away: app_away().to_string() },
            },
        };
        places.push(place);
    }
    places
}

/// Says what stays: each row of `PLACES` that stays, a folder with its size and the line that removes it, and the rest with how to take it away by hand.
fn say_what_stays(host: &Host, out: &mut dyn Write) {
    let _ = writeln!(out, "\nWhat stays. This command touches none of it:");
    for place in stays_in(host, |bytes| crate::figures::size_words_in_english(bytes), false) {
        let _ = writeln!(out, "  {}", place.title());
        let _ = writeln!(out, "      To take it away: {}", place.away);
    }
}

// ---- the command ---------------------------------------------------------------------------------------------------------------------

/// What was asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub dry: bool,
    pub yes: bool,
}

/// What a window starts when the last button of its sheet is to move the folder of the program to the Recycle Bin once the window has ended (`pc::recycle_after`): not a way for a
/// person, so it is no line of `USAGE`. Where there is no window to start it (the session server alone) there is no such door.
#[cfg(any(feature = "gui", test))]
fn as_the_helper_of_a_window(args: &[String]) -> Option<i32> {
    args.split_first().filter(|(word, _)| *word == pc::RECYCLE_AFTER).map(|(_, rest)| pc::recycle_after(rest))
}

#[cfg(not(any(feature = "gui", test)))]
fn as_the_helper_of_a_window(_args: &[String]) -> Option<i32> {
    None
}

/// `cursio uninstall [--dry-run] [--yes]`.
pub fn command(args: &[String]) -> i32 {
    if let Some(code) = as_the_helper_of_a_window(args) {
        return code;
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{USAGE}");
        return 0;
    }
    let mut options = Options::default();
    for arg in args {
        match arg.as_str() {
            "--dry-run" => options.dry = true,
            "--yes" | "-y" => options.yes = true,
            other => {
                eprintln!("cursio: uninstall: {other}?\n{USAGE}");
                return 2;
            }
        }
    }
    let stdin = std::io::stdin();
    run(&Host::real(), &Real, options, &mut stdin.lock(), &mut std::io::stdout())
}

/// Does it, or says it: the plan (unless `--yes`), the one question, the steps, and what stays. 0 when every step was done or had nothing to do, 1 when one could not
/// be done (the others were), 2 for no.
pub fn run(host: &Host, outside: &dyn Outside, options: Options, input: &mut dyn BufRead, out: &mut dyn Write) -> i32 {
    run_steps(STEPS, host, outside, options, input, out)
}

/// `run` for the steps that are given: a test that does not want a step that reads the environment (the completions look where `XDG_DATA_HOME` says) leaves it out.
fn run_steps(steps: &[Step], host: &Host, outside: &dyn Outside, options: Options, input: &mut dyn BufRead, out: &mut dyn Write) -> i32 {
    let fpath = outside.zsh_folders();
    let ctx = Ctx { host, outside, fpath: &fpath };
    if options.dry || !options.yes {
        let _ = writeln!(out, "cursio uninstall would take Cursio out in this order, and change nothing now:");
        go_through(&ctx, steps, true, out);
    }
    if options.dry {
        say_what_stays(host, out);
        let _ = writeln!(out, "\nNothing was changed: this was a dry run.");
        return 0;
    }
    if !options.yes {
        let _ = write!(out, "\nGo on? [y/N] ");
        let _ = out.flush();
        let said = crate::os_fs::read_piped_line(input).unwrap_or_default();
        if !matches!(said.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            let _ = writeln!(out, "Nothing was changed.");
            return 2;
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "Taking Cursio out, in this order:");
    let failed = go_through(&ctx, steps, false, out);
    if failed == 0 {
        let _ = writeln!(out, "\nEvery step is done.");
    } else {
        let _ = writeln!(out, "\n{failed} of {} steps could not be done; each says why above, and the others were done.", steps.len());
    }
    say_what_stays(host, out);
    i32::from(failed > 0)
}
