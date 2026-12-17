//! `cursio .`, `cursio PATH`, `cursio open [PATH]`, a bare `cursio` typed in a shell, and `cursio -e COMMAND` (build84, c2 and c3): what
//! `code .` is for an editor, for the Cursio that runs.
//!
//! There are two ways in, and who typed the command says which one is used:
//! - A PERSON (outside any pane, or in a pane whose program is a plain shell) is answered by the WINDOW, over its door (`window.sock`,
//!   `open_door`): it comes to the front and opens the tab as it does for what a person chose in it (`Workspace::open_from_outside`), or
//!   shows the file in the viewer. When no window answers, Cursio is started as the Dock would start it, and asked again.
//! - An AGENT (`CURSIO_CALLER=agent`, or a pane that holds an agent) and anything about another Computer go to the session server, as `tab new`
//!   does: the tab opens BEHIND the front one with a note and a Go button, because an agent never takes the window by itself
//!   (`agents_may_focus`) and another computer's window is not this Mac's to bring forward.
//!
//! `-e COMMAND` always asks the server, for it is `tab new` with one command: what a start of an agent is checked against (the power of its
//! Manager, the caps of `[orchestration]`) is checked for it as for `spawn --run`, and the MCP tools do not get it. For a person it then asks
//! the window to go to the new tab, and with `--wait` it waits for the program to end and ends with its code.

use super::*;
use crate::io_words;
use crate::open_door::{self, Asked, Door, Said};
use std::path::{Component, Path, PathBuf};

/// What `cursio open --help` says.
pub(super) const OPEN_USAGE: &str = "usage: cursio [PATH]
       cursio open [PATH] [--machine NAME] [--focus]
       cursio ADDRESS [--focus]

Opens a folder as a tab in Cursio, with a Terminal in it. `cursio .` is the folder you are in, and `cursio` typed alone in a terminal does
the same. A file is shown in Cursio's viewer. Cursio is started when it is not running, and comes to the front.
With --machine NAME the folder is one of that Computer's, written in full (/home/me/app, or C:\\Users\\me\\app on a Windows one), and its tab
opens behind the front one with a note, as a tab that a program opened does.
ADDRESS is a link of Cursio's (cursio://...), handed to the window as it stands, as a link pressed in a browser or a tracker is: `cursio 'cursio://open?folder=/Users/me/app'` opens
that folder and `cursio 'cursio://prompt?text=hello'` puts words on the line of a new Thread. Quote it, for a shell reads the & and the ? of an address. A link that is refused says why, exit 2.
Run by an agent, this opens what an agent may ask for and no more: a folder (a path or `cursio://open?folder=PATH`) and a Thread that the person already has (`cursio://thread?agent=KEY&session=ID`), each as a tab
BEHIND the front one with a note and a Go button, and never the window. --focus asks for the front, which the window gives only where the person turned on agents_may_focus; the words say what came of it. A Thread that a pane holds
already is not opened twice. A file and any other link are a person's, and an agent is refused with a sentence.
";

/// What `cursio -e --help` says.
pub(super) const E_USAGE: &str = "usage: cursio -e [--wait [--timeout SECONDS] | --close] [--name NAME] COMMAND [-- ARGUMENT...]

Runs COMMAND in a new tab, in the folder you are in, and ends when the tab is open. The tab is named after the command. COMMAND alone is a
command line (`cursio -e \"npm run dev\"`); a program and its arguments are written with -- between them (`cursio -e ls -- -la`).
With --wait it waits for the program to end and ends with the code the program ended with (124 when --timeout ran out first); the program
is then run by sh, so the aliases and functions of your shell are not there.
With --close the tab ends by itself when the program ends well; a program that fails leaves the tab open, with what it printed and the code it
ended with, until you press Return. The program is run by sh too, and --close does not go with --wait (--wait ends the tab with the program,
whatever its code).
A command that starts an agent with more power than the agent that runs this command has is refused, as `cursio spawn --run` refuses it.
";

// ---- the words of the path -----------------------------------------------------------------------------------------------------------

/// Whether a word that is no verb is a path to open: it says so (`.`, `..`, a leading `/`, `~`, `./` or `../`, and on Windows `.\`, `..\`, a leading `\`
/// or a drive and a separator: `C:\`) or it is a file or a folder that is there. A word that starts with `-` is an option, and so is none.
pub fn is_path_word(word: &str) -> bool {
    is_path_word_with(word, |word| Path::new(word).exists())
}

/// Whether a word is a link of ours (`cursio://...`): the one word that the launcher of a PC hands over for a link pressed in a browser, a tracker or a notification (`release/windows/cursio.iss`), and what
/// `cursio ADDRESS` is typed with. The scheme is read in any case, as an address allows. What follows it is the window's to read (`deeplink::parse`), so `cursio://` alone is a link too and is refused there.
pub fn is_link_word(word: &str) -> bool {
    word.get(..open_door::LINK_START.len()).is_some_and(|head| head.eq_ignore_ascii_case(open_door::LINK_START))
}

fn is_path_word_with(word: &str, exists: impl Fn(&str) -> bool) -> bool {
    if word.is_empty() || word.starts_with('-') {
        return false;
    }
    word == "."
        || word == ".."
        || word.starts_with(['/', '~'])
        || word.starts_with("./")
        || word.starts_with("../")
        || (cfg!(windows) && begins_as_a_windows_path(word))
        || exists(word)
}

/// The way Windows begins a path that a person types for a folder that may not be there: `.\` or `..\`, a root (`\src`, `\\host\share`), or a letter, a colon and a
/// separator (`C:\work`, `d:/work`). A Mac has no such words: there `\` is a letter of a name, and `C:` is a name too.
fn begins_as_a_windows_path(word: &str) -> bool {
    let mut chars = word.chars();
    let on_a_drive = matches!((chars.next(), chars.next(), chars.next()), (Some(letter), Some(':'), Some('\\' | '/')) if letter.is_ascii_alphabetic());
    word.starts_with(".\\") || word.starts_with("..\\") || word.starts_with('\\') || on_a_drive
}

/// Whether `cursio` with nothing after it was typed in a shell to say "open this folder": a terminal is on its input and on its output,
/// nobody scripts the app (`CURSIO_SCRIPT`), and the program is the one of an install that can start the window: inside Cursio.app on a Mac, with the launcher beside its builds on a PC
/// (`in_an_install_with`). The Dock, Finder and `open` start the app with no terminal on it, and a build that is run from a folder of the source has nothing around it to start, so both start as they always did.
#[cfg(unix)]
pub fn typed_alone() -> bool {
    typed_alone_with(crate::ttyio::is_tty(0), crate::ttyio::is_tty(1), std::env::var_os("CURSIO_SCRIPT").is_some(), in_an_install())
}

/// The same on Windows, where the standard library says whether input and output are a console (and the terminal's own descriptors are not
/// there to ask).
#[cfg(windows)]
pub fn typed_alone() -> bool {
    use std::io::IsTerminal as _;
    typed_alone_with(std::io::stdin().is_terminal(), std::io::stdout().is_terminal(), std::env::var_os("CURSIO_SCRIPT").is_some(), in_an_install())
}

fn typed_alone_with(terminal_in: bool, terminal_out: bool, scripted: bool, in_an_install: bool) -> bool {
    terminal_in && terminal_out && !scripted && in_an_install
}

/// Whether the program that runs is in an install that can start the window (`in_an_install_with`), as `start_app` asks of it.
fn in_an_install() -> bool {
    std::env::current_exe().is_ok_and(|program| in_an_install_with(&program, cfg!(windows), &|path| path.is_file()))
}

/// Whether the copy of cursio at `program` can start the window, which is what a bare `cursio` needs of it to open a folder in one (b4313): the app that it is inside on a Mac, the launcher of the install beside
/// its builds on a PC (`way_to_start`, the way `start_app` starts it; a PC has no app, so asking for one never found any). `is_file` says whether a file is there, so that a test has no disk to look at.
fn in_an_install_with(program: &Path, pc: bool, is_file: &dyn Fn(&Path) -> bool) -> bool {
    way_to_start(program, pc, is_file).is_ok()
}

/// Where the command was typed: the folder the shell says it is in (`$PWD`) when that is still the folder this program is in, which keeps a
/// link in the way as the person wrote it, else the folder the program is in.
fn here_now() -> Option<PathBuf> {
    let physical = std::env::current_dir().ok()?;
    let logical = std::env::var_os("PWD").map(PathBuf::from).filter(|pwd| pwd.is_absolute());
    match logical {
        Some(pwd) if crate::os_fs::canonical(&pwd).ok() == crate::os_fs::canonical(&physical).ok() => Some(pwd),
        _ => Some(physical),
    }
}

/// `word` as a full path: from `here` when it is not one already, `~` and `~/` as the home folder, `.` and `..` worked out in the words
/// (a link in the way is not looked through, as a shell's `cd` does not).
fn full_path(word: &str, here: &Path, home: Option<&Path>) -> PathBuf {
    let joined = match (word.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(crate::os_paths::separators()) => {
            crate::os_paths::below(home, rest.trim_start_matches(crate::os_paths::separators()))
        }
        _ => here.join(word),
    };
    let mut path = PathBuf::new();
    for part in joined.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                path.pop();
            }
            other => path.push(other.as_os_str()),
        }
    }
    path
}

/// What a path is, for the way it is opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Folder,
    File,
}

/// What stands at `path`, or why nothing can be opened there, in the words of a line that starts with what the person typed.
fn look_at(path: &Path, typed: &str) -> Result<Kind, String> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => match std::fs::read_dir(path) {
            Ok(_) => Ok(Kind::Folder),
            Err(error) => Err(format!("{typed}: {}", io_words::why(&error))),
        },
        Ok(_) => Ok(Kind::File),
        Err(error) => Err(format!("{typed}: {}", io_words::why(&error))),
    }
}

/// The app that a program is the one of (`/Applications/Cursio.app` for `/Applications/Cursio.app/Contents/MacOS/cursio`), when it is in
/// one. A link on the PATH is followed to the program, so that the link `Install the cursio command` makes finds the app too.
fn app_around(program: &Path) -> Option<PathBuf> {
    let real = crate::os_fs::canonical(program).ok()?;
    let macos = real.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && app.extension()? == "app").then(|| app.to_path_buf())
}

// ---- the doors ------------------------------------------------------------------------------------------------------------------------

/// What the command talks to besides the server: the window, and the start of the app. A test says its own.
pub(super) trait Doors {
    /// The window's answer to one question.
    fn ask(&mut self, asked: &Asked) -> Door;
    /// Starts Cursio, when it may be started for this home.
    fn start_app(&mut self) -> Result<(), String>;
    /// Waits.
    fn pause(&mut self, how_long: Duration);
}

/// How long Cursio is given to come up after it was started, and how often it is looked at while it does.
const COMES_UP: Duration = Duration::from_secs(25);
const LOOK: Duration = Duration::from_millis(250);

/// Puts a question to the window; when none answers, starts Cursio and puts it again as soon as a window does.
fn ask_the_window(doors: &mut dyn Doors, asked: &Asked) -> Result<Said, String> {
    match doors.ask(asked) {
        Door::Answered(text) => return Ok(Said::read(&text)),
        Door::Failed(why) => return Err(why),
        Door::Nobody => {}
    }
    doors.start_app()?;
    let mut waited = Duration::ZERO;
    while waited < COMES_UP {
        doors.pause(LOOK);
        waited += LOOK;
        match doors.ask(asked) {
            Door::Answered(text) => return Ok(Said::read(&text)),
            Door::Failed(why) => return Err(why),
            Door::Nobody => {}
        }
    }
    Err("Cursio was started, but its window did not answer in time".to_string())
}

/// Asks the window to go to the tab that has `pane`. The window hears of a new tab a moment after the one who opened it, so an answer that
/// it does not have it yet is asked for again for a little while; and a window that is not there is started once. Nothing here is an error:
/// the tab is open on the server whether or not the window could be brought to it.
fn bring_forward(doors: &mut dyn Doors, pane: u32) {
    let mut started = false;
    let mut waited = Duration::ZERO;
    while waited < COMES_UP {
        match doors.ask(&Asked::Go(pane)) {
            Door::Answered(text) if Said::read(&text) != Said::NotYet => return,
            Door::Answered(_) => {}
            Door::Failed(_) => return,
            Door::Nobody if started => {}
            Door::Nobody => {
                if doors.start_app().is_err() {
                    return;
                }
                started = true;
            }
        }
        doors.pause(LOOK);
        waited += LOOK;
    }
}

/// This Mac's window and the app, as they are.
struct RealDoors;

impl Doors for RealDoors {
    fn ask(&mut self, asked: &Asked) -> Door {
        open_door::ask(&open_door::question(asked))
    }

    fn start_app(&mut self) -> Result<(), String> {
        start_cursio()
    }

    fn pause(&mut self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}

/// Starts Cursio as the Dock would. It never starts one for a home of its own (`CURSIO_HOME`): a window that is started by the system takes
/// the person's own home, and a command that is about another one would end up in the wrong window.
fn start_cursio() -> Result<(), String> {
    if std::env::var_os("CURSIO_HOME").is_some() {
        return Err("no Cursio window is open for this CURSIO_HOME, and Cursio does not start one for a home of its own".to_string());
    }
    let program = std::env::current_exe().map_err(|error| format!("cannot tell where cursio is: {}", io_words::why(&error)))?;
    match way_to_start(&program, cfg!(windows), &|path| path.is_file())? {
        Start::App(app) => open_app(&app),
        Start::Launcher(launcher) => run_launcher(&launcher),
    }
}

/// What a double-click starts (`win_install::STUB`), and the file beside it that names the build that it starts (`win_install::CURRENT`). `win_install` is the
/// window's and this command is every build's, so the two names are written here too, and a test says that they are the install's.
const LAUNCHER: &str = "cursio-launch.exe";
const POINTER: &str = "current";

/// What starts the window.
#[derive(Debug, PartialEq, Eq)]
enum Start {
    /// A Mac: the app that the program is inside, opened as the Dock opens it.
    App(PathBuf),
    /// A PC: the launcher of the install, run as a double-click on the Start menu's entry runs it.
    Launcher(PathBuf),
}

/// How the window is started from the copy of cursio at `program`, or why it cannot be, in the words of the system that this is (`pc`). `is_file` says
/// whether a file is there, so that a test has no disk to look at.
fn way_to_start(program: &Path, pc: bool, is_file: &dyn Fn(&Path) -> bool) -> Result<Start, String> {
    if pc {
        return launcher_beside(program, is_file).map(Start::Launcher).ok_or_else(|| {
            format!(
                "no Cursio window is open, and this copy of cursio ({}) is not an installed one, so it cannot start one: start Cursio from the Start menu, then run this again",
                program.display()
            )
        });
    }
    app_around(program)
        .map(Start::App)
        .ok_or_else(|| "no Cursio window is open, and this copy of cursio is not inside Cursio.app, so it cannot start one: open Cursio first".to_string())
}

/// The launcher of the install that `program` is in. The builds are folders of one folder (`<root>\<build>\cursio.exe`), and the launcher stands in that one, beside the
/// file that names the build to run: a copy that is run from the folder of the source has neither, and the launcher without the file would only say, in a box on the
/// screen, that no build is current.
fn launcher_beside(program: &Path, is_file: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let root = program.parent()?.parent()?;
    let launcher = root.join(LAUNCHER);
    (is_file(&launcher) && is_file(&root.join(POINTER))).then_some(launcher)
}

#[cfg(target_os = "macos")]
fn open_app(app: &Path) -> Result<(), String> {
    match std::process::Command::new("/usr/bin/open").arg("-a").arg(app).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(format!("macOS could not start {}", app.display())),
        Err(error) => Err(format!("cannot start {}: {}", app.display(), io_words::why(&error))),
    }
}

#[cfg(not(target_os = "macos"))]
fn open_app(app: &Path) -> Result<(), String> {
    Err(format!("no Cursio window is open, and {} cannot be started from here", app.display()))
}

/// Runs the launcher as a double-click runs it: no words after it, no console and none of this program's standard handles, and apart from this program, so
/// that a window of its own stays when the terminal that typed `cursio .` is closed.
#[cfg(windows)]
fn run_launcher(launcher: &Path) -> Result<(), String> {
    let mut command = crate::os_exec::command(launcher);
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    crate::os_process::spawn_detached(&mut command).map(drop).map_err(|error| format!("cannot start {}: {}", launcher.display(), io_words::why(&error)))
}

/// Only a PC has a launcher to run, and `way_to_start` gives one to a PC alone.
#[cfg(not(windows))]
fn run_launcher(launcher: &Path) -> Result<(), String> {
    Err(format!("no Cursio window is open, and {} cannot be run from here", launcher.display()))
}

// ---- who typed it ---------------------------------------------------------------------------------------------------------------------

/// Whether the pane `pane` is a person's: a plain shell, with no agent in it. It is `check_helper_power`'s reading of a pane, with the facts
/// that the command line has: an agent said something in it, or an agent of a card is found running under its shell (`words_of`). A pane
/// that the server does not show is an agent's whose words cannot be read, as `power_verdict_among` takes it.
fn person_in(panes: &[PaneInfo], config: &Config, pane: u32, words_of: impl Fn(&PaneInfo) -> Option<Vec<String>>) -> bool {
    let Some(info) = panes.iter().find(|info| info.id == pane) else {
        return false;
    };
    let facts = AgentFacts { said: info.status.is_some(), found: words_of(info).is_some(), ..AgentFacts::default() };
    !is_agent_pane(facts, &info.process, config)
}

/// Whether a person typed this command: no agent's tool says it runs it (`CURSIO_CALLER`), and it is outside every pane or in a plain shell's.
fn typed_by_a_person() -> bool {
    if std::env::var(CALLER_VARIABLE).as_deref() == Ok(CALLER_IS_AGENT) {
        return false;
    }
    let Some(pane) = mine() else {
        return true;
    };
    let config = Config::load().0;
    let panes = connect_to(None, false).and_then(|mut line| panes_of(&mut line)).unwrap_or_default();
    person_in(&panes, &config, pane, |info| power::agent_words_below(info.pid, Some(std::process::id())))
}

// ---- `cursio PATH` --------------------------------------------------------------------------------------------------------------------

/// `cursio open [PATH]`, and what `cursio PATH`, `cursio .` and a bare `cursio` in a shell are.
pub(super) fn open(rest: &[String]) -> Done {
    if matches!(rest, [one] if one == "--help" || one == "-h") {
        print!("{OPEN_USAGE}");
        return Ok(0);
    }
    // `--focus` is an agent's word: a person's folder or link always comes to the front, so for a person it changes nothing.
    let args = Args::read(rest, &["--focus"], &[])?;
    let focus = args.flag(&["--focus"]);
    let typed = match args.words.as_slice() {
        [] => ".".to_string(),
        [one] => one.clone(),
        _ => return Err("cursio opens one folder or file at a time (cursio open --help)".to_string()),
    };
    if is_link_word(&typed) {
        if machine().is_some() {
            return Err("a link is opened in the window of this computer: leave out --machine".to_string());
        }
        if typed_by_a_person() {
            return open_link(&typed, &mut RealDoors);
        }
        return agent_link(&typed, focus);
    }
    if machine().is_some() {
        return open_on_computer(&typed, args.words.is_empty());
    }
    let here = here_now().ok_or("cannot tell which folder this is: the folder is gone or cannot be read")?;
    let path = full_path(&typed, &here, procinfo::home().as_deref());
    let kind = look_at(&path, &typed)?;
    open_here(&path, kind, typed_by_a_person(), focus, &mut RealDoors)
}

/// Opens a path of this Mac: through the window for a person, and as a tab behind the front one for an agent. `focus` is the agent's asking for the front, which the window gives only where
/// the person allowed that (`agents_may_focus`).
fn open_here(path: &Path, kind: Kind, person: bool, focus: bool, doors: &mut dyn Doors) -> Done {
    if person {
        return answered(ask_the_window(doors, &Asked::Open(path.to_path_buf()))?);
    }
    if kind == Kind::File {
        return Err(A_FILE_IS_A_PERSONS.to_string());
    }
    open_shell_behind(&path.display().to_string(), env_pane(), focus)
}

/// Why a file is not opened for an agent: the viewer is the window's own and always takes the front, which no agent may do (`agents_may_focus` is about tabs, and a viewer is no tab), and the
/// agent has the file already.
const A_FILE_IS_A_PERSONS: &str = "a file is shown to a person, in the viewer: an agent reads files itself";

/// What a command comes to for what the window said: a folder or a file opened, shown or gone to is done; a window that does not know the tab yet is a failure of this try; a refusal is the window's words.
fn answered(said: Said) -> Done {
    match said {
        Said::Opened | Said::Shown | Said::Went | Said::Forward => Ok(0),
        Said::NotYet => Err("the window does not know that yet: try again".to_string()),
        Said::Refused(words) => Err(words),
        // Only a request to hand work over is answered so, and that is not asked of a command that opens things: it is not a thing that a window did for this one.
        Said::Offered(_) | Said::Begun(_) => Err("the window answered something else than what was asked".to_string()),
    }
}

/// A link of ours, put to the window of this Mac (`Asked::Link`), which reads it and does what a link does there; when no window answers, Cursio is started and the link is asked again. It is a person's
/// call: an agent never takes the window, so what an agent may ask of a link goes another way (`open_link_behind`). A link that the door cannot read whole is refused, never cut.
fn open_link(link: &str, doors: &mut dyn Doors) -> Done {
    if !open_door::link_fits(link) {
        return Err(LINK_TOO_LONG.to_string());
    }
    answered(ask_the_window(doors, &Asked::Link(link.to_string()))?)
}

/// What a link too long for the door is told as.
const LINK_TOO_LONG: &str = "that link is too long to be handed to the window from a command line";

// A link is read by the window's own code (`deeplink`), which the headless build does not have, so what serves a link for an agent is the window's build alone: the headless one says so (`agent_link`).

/// What the server is asked for when an agent opens something: a tab behind the front one, the sessions of the agents that this computer keeps, and the panes that it has. A test says its own.
pub(super) trait Behind {
    /// The panes that the server has, to see whether one holds a Thread already.
    fn panes(&mut self) -> Result<Vec<PaneInfo>, String>;
    /// The earlier session of the agent `product` with this id, as the sessions of this computer list it.
    fn past(&mut self, product: crate::sessions::Product, session: &str) -> Option<crate::sessions::Past>;
    /// Opens one tab with `launch` in its one pane, behind the front one; with `focus` it asks for the front too, and says what came of that.
    fn tab(&mut self, launch: Launch, caller: Option<u32>, focus: bool) -> Done;
    /// Asks for the front for a tab that is open already, and says what came of that.
    fn go(&mut self, tab: u32) -> Done;
}

/// The server and the sessions of this computer, as they are.
struct RealBehind;

impl Behind for RealBehind {
    fn panes(&mut self) -> Result<Vec<PaneInfo>, String> {
        connect(false).and_then(|mut line| panes_of(&mut line))
    }

    fn past(&mut self, product: crate::sessions::Product, session: &str) -> Option<crate::sessions::Past> {
        crate::sessions::past_here(product, Path::new("/"), session)
    }

    fn tab(&mut self, launch: Launch, caller: Option<u32>, focus: bool) -> Done {
        open_launch_behind(launch, caller, focus)
    }

    fn go(&mut self, tab: u32) -> Done {
        tab_go(&[tab.to_string()])
    }
}

/// What an agent may ask of a link: a folder to open, or a Thread that the person already has to go back to. Nothing else of what a link can do is an agent's (`read_for_an_agent`).
#[derive(Debug, PartialEq, Eq)]
enum ForAnAgent {
    Folder(String),
    Thread { agent: String, session: String },
}

/// `ForAnAgent` of what a link says, or the sentence that says why it is not an agent's. Every kind of link is named, none by a wildcard, so that a kind that is added has to be put on one side of this
/// line or the other.
fn read_for_an_agent(link: &str) -> Result<ForAnAgent, String> {
    use crate::deeplink::{self, Link};
    match deeplink::parse(link) {
        None => Err("that is not a link of Cursio's, so nothing was opened".to_string()),
        Some(Err(_)) => Err("that link is not whole or not one that Cursio takes, so nothing was opened".to_string()),
        Some(Ok(Link::Folder(folder))) => Ok(ForAnAgent::Folder(folder)),
        Some(Ok(Link::Thread { agent, session, .. })) => Ok(ForAnAgent::Thread { agent, session }),
        Some(Ok(Link::Prompt(_) | Link::Review { .. } | Link::Server { .. } | Link::Settings(_) | Link::AgentPrompt { .. } | Link::Files(_))) => {
            Err(AN_AGENT_NEVER_TAKES_THE_REST.to_string())
        }
    }
}

/// What a link that an agent opens comes to: `open_link_behind` where the program has a window to read links, and else the sentence that says it has none (it serves the window of another computer).
fn agent_link(link: &str, focus: bool) -> Done {
    if !crate::flavour::has_window() {
        return Err("this Cursio has no window of its own to read links (it serves the window of another computer), so no link was opened".to_string());
    }
    open_link_behind(link, &mut RealBehind, env_pane(), focus)
}

/// Why a link that is not a folder and not a Thread is not an agent's.
const AN_AGENT_NEVER_TAKES_THE_REST: &str =
    "a link of that kind is for a person, in the window: an agent may open a folder or a Thread that the person already has, and does not take the window";

/// A link of ours for an agent: a folder opens as `cursio open PATH` does for one, and a Thread that the person already has is gone back to, both as a tab BEHIND the front one with a note and a Go
/// button (`--focus` asks for the front, which the window gives only where `agents_may_focus` allows it). A Thread that a pane holds already is not opened twice: the pane is said, and with `--focus` its
/// tab is asked for. Every other link is refused in a sentence. The start of the agent is judged by the server like any other start of an agent (the power of the one that asked, the caps of `[orchestration]`).
fn open_link_behind(link: &str, behind: &mut dyn Behind, caller: Option<u32>, focus: bool) -> Done {
    if !open_door::link_fits(link) {
        return Err(LINK_TOO_LONG.to_string());
    }
    match read_for_an_agent(link)? {
        ForAnAgent::Folder(folder) => {
            let path = PathBuf::from(&folder);
            if !path.is_dir() {
                return Err(format!("{folder} is not there any more, so nothing was opened"));
            }
            behind.tab(Launch { cwd: Some(folder), name: None, input: None, parent_pane: remote_safe_parent(caller, machine()), idem: None }, caller, focus)
        }
        ForAnAgent::Thread { agent, session } => open_thread_behind(&agent, &session, behind, caller, focus),
    }
}

/// The pane among `panes` that has the session `session` of its agent, as the agent said it (`PaneStatus::session`): the Thread is open there already, in either form of the pane.
fn pane_that_holds(panes: &[PaneInfo], session: &str) -> Option<(u32, Option<u32>)> {
    panes.iter().find(|pane| pane.status.as_ref().and_then(|status| status.session.as_deref()) == Some(session)).map(|pane| (pane.id, pane.tab))
}

/// Goes back to a session of an agent that this computer keeps, as the window does for a link of a Thread (`Workspace::open_thread_link`): a pane that holds it is not opened again; else a tab in the folder that
/// the session was in, with the line that carries on from it typed in its shell, as a Thread where the agent has one and on the agent's own screen where it has not.
fn open_thread_behind(agent: &str, session: &str, behind: &mut dyn Behind, caller: Option<u32>, focus: bool) -> Done {
    let product = crate::sessions::Product::all().iter().copied().find(|product| product.key() == agent).ok_or_else(|| format!("{agent} is not an agent that keeps sessions, so nothing was opened"))?;
    if let Some((pane, tab)) = pane_that_holds(&behind.panes()?, session) {
        match tab {
            Some(tab) => println!("tab {tab}: pane {pane} holds that Thread already, so no second one was opened"),
            None => println!("pane {pane} holds that Thread already, so no second one was opened"),
        }
        return match tab {
            Some(tab) if focus => behind.go(tab),
            _ => Ok(0),
        };
    }
    let none = || format!("{} has no session with that number on this computer, so nothing was opened", product.name());
    let past = behind.past(product, session).ok_or_else(none)?;
    let as_chat = product.resume_as_chat(&past.id).is_some();
    let (command, _) = product.resume_pane(&past.id, as_chat, true).ok_or_else(none)?;
    let folder = past.cwd.display().to_string();
    if !past.cwd.is_dir() {
        return Err(format!("{folder} is not there any more, so the session was not gone back to"));
    }
    let launch = Launch { cwd: Some(folder), name: None, input: Some(format!("{command}\r")), parent_pane: remote_safe_parent(caller, machine()), idem: None };
    behind.tab(launch, caller, focus)
}

/// `cursio open PATH --machine NAME`: a tab in a folder of that Computer, behind the front one. The path is the other computer's, so it is
/// written in full.
fn open_on_computer(typed: &str, nothing_typed: bool) -> Done {
    let windows = machine().and_then(|machine| machine.command.as_deref()).is_some_and(crate::remote_windows::is_windows_command);
    folder_of_computer(typed, nothing_typed, windows)?;
    let caller = env_pane();
    check_machine_parent_caps(caller)?;
    open_shell_behind(typed, caller, false)
}

/// What `open_on_computer` makes of the folder that was typed: nothing where it is one of that Computer's written in full, and else the words that say what to type (as that Computer writes it).
pub(super) fn folder_of_computer(typed: &str, nothing_typed: bool, windows: bool) -> Result<(), String> {
    let example = if windows { r"C:\Users\me\app" } else { "/home/me/app" };
    if nothing_typed {
        return Err(format!("which folder? With --machine, the folder is one of that Computer's, written in full (cursio open {example} --machine NAME)"));
    }
    if !written_in_full(typed, windows) {
        return Err(format!("{typed}: with --machine the folder is one of that Computer's, so it is written in full ({example})"));
    }
    Ok(())
}

/// Whether `typed` is a folder written in full as the computer writes one: from `/` for a Unix, and for a Windows computer also a drive (`C:\x`, `C:/x`) or a share (`\\server\share`). A variable
/// (`%USERPROFILE%\x`) is not written in full: it is a place only once the computer has read it.
fn written_in_full(typed: &str, windows: bool) -> bool {
    typed.starts_with('/') || (windows && !typed.starts_with('%') && crate::remote_windows::is_dir(typed))
}

/// One tab with a shell in `folder`, opened through the server and left behind the front one, with the note and the Go button of a tab that
/// a program opened. Says the tab's number, as `tab new` does.
fn open_shell_behind(folder: &str, caller: Option<u32>, focus: bool) -> Done {
    let launch = Launch { cwd: Some(folder.to_string()), name: None, input: None, parent_pane: remote_safe_parent(caller, machine()), idem: None };
    open_launch_behind(launch, caller, focus)
}

/// One tab with the one pane `launch`, opened through the server. It is left behind the front one with the note and the Go button of a tab that a program opened; with `focus` the tab is asked for the front
/// as `tab new --focus` asks, and the words say what came of it (the window goes where `agents_may_focus` is on, and else leaves the tab and asks its person). Says the tab's number, as `tab new` does.
fn open_launch_behind(launch: Launch, caller: Option<u32>, focus: bool) -> Done {
    let mut line = super::caller::connect_for_start(caller)?;
    let spec = TabSpec { name: None, layout: None, panes: vec![launch], focus, idem: None, ratio: None };
    let (tab, _, opened) = open_tab(&mut line, spec)?;
    let panes: Vec<u32> = opened.iter().map(|info| info.id).collect();
    say_unlinked(caller, &panes);
    println!("tab {tab}: panes {}", panes.iter().map(u32::to_string).collect::<Vec<_>>().join(" "));
    if focus {
        println!("{}", front_words(tab, focus_for(Config::load().0.agents_may_focus, true)));
    }
    Ok(0)
}

// ---- `cursio -e` ----------------------------------------------------------------------------------------------------------------------

/// What is typed into the new tab's shell to run `line`. For `--wait` the shell BECOMES the program (`exec`), so that the pane ends with the
/// program and the pane's end is the program's code; it is `sh -c` that is run, in the place of the line itself, so that a name that does not
/// exist ends the pane with code 127 and does not leave a shell that nobody waits for (an interactive shell that cannot `exec` stays).
fn typed_for(line: &str, wait: bool) -> String {
    if wait {
        format!("exec sh -c {}\r", crate::agents::quoted(line))
    } else {
        format!("{line}\r")
    }
}

/// What is typed into the new tab's shell to run `line` and end the tab when the program ends well (`-e --close`). As for `--wait` the shell
/// BECOMES the program, so that the pane's end is the program's code and a pane that ends well is closed with its tab (`pane_exited`). The
/// program is a small script of `sh` that runs the line in a subshell (`eval`, so that its quotes and operators stay its own and an `exit` in it
/// ends only the subshell) and, when it failed, says how and waits for Return before it ends, so that what the program printed stays on the
/// screen to be read. A pane that ends badly is closed too once Return has been pressed. The line is IN the script, as `eval`'s word, and not an
/// argument after it: what a start line asks for is read from the typed text (`power::asked_by` takes the words of an `sh -c` script and of an
/// `eval` as lines), and a line that stood apart from the script would be a helper that a cap cannot see.
fn typed_to_close(line: &str) -> String {
    let script = format!("{CLOSE_RUN}{}{CLOSE_END}", crate::agents::quoted(line));
    format!("exec sh -c {}\r", crate::agents::quoted(&script))
}

/// What `typed_to_close` says before the line: it is run in a subshell.
const CLOSE_RUN: &str = "(eval ";

/// What it says after the line.
const CLOSE_END: &str = r#"); code=$?; if [ "$code" -ne 0 ]; then printf '\n[ended with code %s: press Return to close this tab]\n' "$code"; read -r _; fi; exit "$code""#;

/// How the program of `-e` ends the pane it runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    /// `--wait`: the pane ends with the program, and with the code that the program ended with.
    Wait,
    /// `--close`: as `Wait`, and a program that failed says how and waits for Return before the pane ends.
    Close,
}

/// What is typed into a tab whose shell reads a line as `sh` does, for `ending`: `typed_for` for `--wait`, `typed_to_close` for `--close`.
fn typed_for_sh(line: &str, ending: Ending) -> String {
    match ending {
        Ending::Wait => typed_for(line, true),
        Ending::Close => typed_to_close(line),
    }
}

/// What is typed after the line of a `cmd` tab for `--close`: `cmd` has no `$?` and no `read`, and reads `%errorlevel%` where a line is read and not where it is
/// run, so the code is written `%^errorlevel%` and `call` reads it when it runs (`call set` keeps it, for `call` itself leaves 0 in `errorlevel`, which is why
/// `if errorlevel 1` stands first). A program that failed says how, waits for Return (`set /p`) and ends the shell with its code (`call exit`); one that went
/// well ends it with its 0, by the `else`: an `& exit` after the block is read by `cmd` as a part of the `if`, and a good run is skipped past it. No space stands
/// before an `&` that follows the code, or it is part of the code.
#[cfg(any(windows, test))]
const CMD_CLOSE: &str = r#"& if errorlevel 1 (call set c=%^errorlevel%& echo.& call echo [ended with code %^c%: press Return to close this tab]& set /p "x="& call exit %^c%) else exit"#;

/// What is typed after the line of a PowerShell tab for `--close`, once `POWERSHELL_CODE` has read how the line went: the same as `CLOSE_END` says for `sh`.
#[cfg(any(windows, test))]
const POWERSHELL_CLOSE: &str =
    "if ($code -ne 0) { Write-Output ''; Write-Output ('[ended with code ' + $code + ': press Return to close this tab]'); [void](Read-Host) }; exit $code";

/// What is typed into the new tab's shell for `-e --wait` or `--close` where that shell is `shell`: for `sh` and the shells that read as it does what it always
/// was, and for `cmd` and for PowerShell a line of their own, which ends the pane with the code of the program as `exec` does for `sh` (`exit` with no code
/// keeps the one the program left in `cmd`; PowerShell is given it by `POWERSHELL_CODE`). The words of the command are spelt for the shell, as `cursio run` spells
/// them, and a control character in the line is refused, as there: the console would read it as a key.
#[cfg(any(windows, test))]
fn typed_to_end(shell: &Path, words: &[String], ending: Ending) -> Result<String, String> {
    typed_for_dialect(crate::os_shell::dialect_of(shell), words, ending)
}

/// The same for a shell that reads `dialect`, which is all that is taken of a shell here (`typed_to_end`), and all that the server can say of the one that a tab has (`opened_for_its_shell`).
#[cfg(any(windows, test))]
fn typed_for_dialect(dialect: crate::os_shell::Dialect, words: &[String], ending: Ending) -> Result<String, String> {
    use super::run_verb::{cmd_command_line, control_refused, powershell_command_line};
    use crate::os_shell::{Dialect, POWERSHELL_CODE};
    match dialect {
        Dialect::Posix => Ok(typed_for_sh(&command_line(words), ending)),
        Dialect::Cmd => {
            let line = cmd_command_line(words);
            if line.chars().any(|ch| ch.is_ascii_control()) {
                return Err(control_refused("cmd"));
            }
            Ok(match ending {
                Ending::Wait => format!("{line} & exit\r"),
                Ending::Close => format!("{line} {CMD_CLOSE}\r"),
            })
        }
        Dialect::PowerShell => {
            let line = powershell_command_line(words)?;
            if line.chars().any(|ch| ch.is_ascii_control()) {
                return Err(control_refused("PowerShell"));
            }
            Ok(match ending {
                Ending::Wait => format!("{line}; {POWERSHELL_CODE}; exit $code\r"),
                Ending::Close => format!("{line}; {POWERSHELL_CODE}; {POWERSHELL_CLOSE}\r"),
            })
        }
    }
}

/// What is typed into the new tab for `-e --wait` or `--close`. Where the tab is of this computer and this one is a Windows, it is spelt for the shell that the
/// tab starts (`pty::user_shell`); on a Mac, on Linux and for another computer's tab (`--machine`: its shell is not this one's) it is the script of `sh`, as it
/// always was.
fn typed_to_end_in_the_tab(words: &[String], ending: Ending) -> Result<String, String> {
    #[cfg(windows)]
    if machine().is_none() {
        return typed_to_end(Path::new(&crate::pty::user_shell()), words, ending);
    }
    Ok(typed_for_sh(&command_line(words), ending))
}

/// What `-e --wait` and `-e --close` ask of the session server for a tab, as `cursio run` asks it for a pane (`run_verb::Panes`).
#[cfg(any(windows, test))]
trait Tabs {
    /// Opens the tab and says its number and its panes.
    fn open(&mut self, spec: TabSpec) -> Result<(u32, Vec<PaneInfo>), String>;
    /// Closes the pane. What the server says to it does not matter: the tab is opened again.
    fn close(&mut self, pane: u32);
    /// The name of the program that the pane runs (`pwsh`, `cmd`, `bash`), where the server can say it: only on a Windows, and not of a pane that is gone.
    fn program(&mut self, pane: u32) -> Option<String>;
}

/// Opens the tab whose panes (`spec`) were typed for the dialect `guessed`, and sets it right where the server says that the program of the tab reads another, as `run_verb::started` does for the pane of a run:
/// this command and the server work out the shell of a tab each in its own environment (`SHELL` may be set in the one and not in the other), and a line of one shell typed into another runs nothing and is
/// waited for for ever. A program that the server does not name, or names and is no shell, leaves the tab as it was opened. For another dialect the tab is closed (a shell takes a moment to be ready for its first
/// line, and the server is asked at once) and opened again, once, with the line of `words` spelt for it. The server judges that tab as it judged the first: the cap on helpers reads the line typed.
#[cfg(any(windows, test))]
fn opened_for_its_shell(tabs: &mut impl Tabs, spec: TabSpec, words: &[String], ending: Ending, guessed: crate::os_shell::Dialect) -> Result<(u32, Vec<PaneInfo>), String> {
    let (tab, opened) = tabs.open(spec.clone())?;
    let Some(told) = opened.first().and_then(|first| tabs.program(first.id)).as_deref().and_then(super::run_verb::dialect_told_by).filter(|told| *told != guessed) else {
        return Ok((tab, opened));
    };
    for pane in &opened {
        tabs.close(pane.id);
    }
    let typed = typed_for_dialect(told, words, ending)?;
    let panes = spec.panes.into_iter().map(|launch| Launch { input: Some(typed.clone()), ..launch }).collect();
    tabs.open(TabSpec { panes, ..spec })
}

#[cfg(windows)]
impl Tabs for Line {
    fn open(&mut self, spec: TabSpec) -> Result<(u32, Vec<PaneInfo>), String> {
        open_tab(self, spec).map(|(tab, _, panes)| (tab, panes))
    }

    fn close(&mut self, pane: u32) {
        let _ = self.call(&Request::Close { pane });
    }

    fn program(&mut self, pane: u32) -> Option<String> {
        super::run_verb::program_of_pane(self, pane)
    }
}

/// Opens the tab of `-e`. Where this computer is a Windows and the tab is its own, a tab for `--wait` or `--close` was typed for the shell that this command takes it to have (`typed_to_end_in_the_tab`), and it is set
/// right where the server says that its program reads another dialect (`opened_for_its_shell`). Anywhere else the tab is opened as it was made.
fn open_tab_for_its_shell(line: &mut Line, spec: TabSpec, words: &[String], ending: Option<Ending>) -> Result<(u32, Vec<PaneInfo>), String> {
    #[cfg(windows)]
    if let (Some(ending), None) = (ending, machine()) {
        let guessed = crate::os_shell::dialect_of(Path::new(&crate::pty::user_shell()));
        return opened_for_its_shell(line, spec, words, ending, guessed);
    }
    let _ = (words, ending);
    open_tab(line, spec).map(|(tab, _, panes)| (tab, panes))
}

/// The name of the tab: the program (after any `NAME=value` that comes first), and the plain words that follow it, up to three. `tidy_name`
/// makes of it what a name may be.
fn tab_name_for(line: &str) -> Option<String> {
    let mut words = line.split_whitespace().skip_while(|word| word.contains('=') && !word.starts_with(['/', '.']));
    let first = words.next()?;
    let mut name = crate::os_paths::last_part(first).to_string();
    let plain = |word: &str| word.starts_with(|ch: char| ch.is_ascii_alphanumeric()) && word.chars().all(|ch| ch.is_ascii_alphanumeric() || "_-.".contains(ch));
    for word in words.take(2) {
        if !plain(word) {
            break;
        }
        name.push(' ');
        name.push_str(word);
    }
    crate::wire::tidy_name(&name)
}

/// `cursio -e [--wait [--timeout SECONDS] | --close] [--name NAME] COMMAND [-- ARGUMENT...]`: `cursio tab new --name N -- COMMAND` with the tab
/// named by the command, the front tab left for the one that a person asked for, a wait that ends with the program's own code, or a tab that
/// ends itself when the program ends well.
pub(super) fn run_in_tab(rest: &[String]) -> Done {
    if matches!(rest, [one] if one == "--help" || one == "-h") {
        print!("{E_USAGE}");
        return Ok(0);
    }
    let args = Args::read(rest, &["--wait", "--close"], &["--name", "--timeout"]).map_err(|message| {
        if message.ends_with("is not an option of this command") {
            format!("{message} (the arguments of the command go after --: cursio -e ls -- -la)")
        } else {
            message
        }
    })?;
    if args.words.iter().all(|word| word.trim().is_empty()) {
        return Err("-e wants a command to run (cursio -e COMMAND, with its arguments after --)".to_string());
    }
    let wait = args.flag(&["--wait"]);
    let close = args.flag(&["--close"]);
    if close && wait {
        return Err("--close does not go with --wait: --wait ends the tab with the program, whatever its code".to_string());
    }
    let timeout = args.seconds(&["--timeout"])?;
    if timeout.is_some() && !wait {
        return Err("--timeout goes with --wait".to_string());
    }
    let words = command_line(&args.words);
    let name = match args.option(&["--name"]) {
        Some(given) => Some(given.to_string()),
        None => tab_name_for(&words),
    };
    let caller = env_pane();
    check_machine_parent_caps(caller)?;
    let mut panes = tab_launches(vec![args.words.clone()], here(), caller, machine());
    let ending = (wait || close).then_some(if wait { Ending::Wait } else { Ending::Close });
    if let Some(ending) = ending {
        let typed = typed_to_end_in_the_tab(&args.words, ending)?;
        for pane in &mut panes {
            pane.input = Some(typed.clone());
        }
    }
    check_machine_power(caller, &panes.iter().filter_map(|pane| pane.input.as_deref()).collect::<Vec<_>>())?;
    let mut line = super::caller::connect_for_start(caller)?;
    let spec = TabSpec { name, layout: None, panes, focus: false, idem: None, ratio: None };
    let (tab, opened) = open_tab_for_its_shell(&mut line, spec, &args.words, ending)?;
    let pane_ids: Vec<u32> = opened.iter().map(|info| info.id).collect();
    let Some(&pane) = pane_ids.first() else {
        return Err(format!("the server opened tab {tab} with no pane in it"));
    };
    say_unlinked(caller, &pane_ids);
    if machine().is_none() && typed_by_a_person() {
        bring_forward(&mut RealDoors, pane);
    }
    if !wait {
        return Ok(0);
    }
    waited_for(&mut line, caller, pane, timeout)
}

/// Waits for the program in the pane to end, and says how it ended: its code, or 124 when the time ran out.
fn waited_for(line: &mut Line, caller: Option<u32>, pane: u32, timeout: Option<Duration>) -> Done {
    let wait = Wait { goal: Goal::Exit, after: 0, timeout, fall_back: false, baseline: None };
    match wait_for_from(line, caller, pane, &wait, &mut |_| {}).map_err(io)?? {
        Ended::Reached(info) => Ok(info.exited.unwrap_or(0)),
        Ended::Exited(code) => Ok(code),
        Ended::Returned => Ok(0),
        Ended::TimedOut(_) => {
            eprintln!("cursio: the program in pane {pane} is still running");
            Ok(EXIT_TIMEOUT)
        }
    }
}

#[cfg(test)]
mod tests;

// What `-e --close` types and what it does when the program ends well and when it does not (`build96_tabs_panes_keys_moves`, t11).
#[cfg(test)]
mod close_tests;

// What `-e --wait` and `-e --close` type for a tab of `cmd` or of PowerShell, and what those lines do in the real shells (the Windows way of them).
#[cfg(test)]
mod end_tests;

// `start_cursio` run for real on a PC: a copy of this program in a folder laid out as an install is, a stand-in for the launcher, and what the two say.
#[cfg(all(test, windows))]
mod start_tests;

// `cursio ADDRESS` (b2578): what is a link, and who may hand one to the window.
#[cfg(test)]
mod link_tests;
