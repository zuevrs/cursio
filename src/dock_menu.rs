//! The menu on the app's icon (b2579): the Dock menu of a Mac and the Jump List of Windows, with New Thread and New Terminal, the agents that wait for the person, the agents at work and the
//! projects that were worked in lately. What stands in it is made here from what the window knows, as lines that mean the same on both systems; the one call that gives them to the system
//! (`give`) is where the two differ. A line is the whole of what it does (`Act`, written into the action that the system gives back), so a menu that was drawn a while ago still does
//! what it said, and the shell does it (`Shell::dock_picked`).

use crate::actions::{DockHeading, DockPick};
use crate::rail::{self, Look};
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::MenuItem;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The most agents that wait that the menu lists: a person with more has the rail and the jump key for them.
pub const MOST_WAITING: usize = 6;

/// The most agents at work that the menu lists, in a group below those that wait: a person with more has the rail and the Board for them.
pub const MOST_WORKING: usize = 6;

/// The most projects that the menu lists.
pub const MOST_PROJECTS: usize = 8;

/// The most characters of a line of the menu: the system cuts a longer one at its own place, and a tab that is named by a sentence would take the width of the screen.
const MOST_WORDS: usize = 60;

/// What a line of the menu does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// A new Thread, as the menu's New Thread does it.
    NewThread,
    /// A new Terminal, as the menu's New Terminal does it.
    NewTerminal,
    /// A project of the recent ones, opened as `cursio PATH` opens it.
    Project(PathBuf),
    /// An agent that waits or is at work: its pane, on its computer (`None` for this Mac), is gone to.
    Agent { machine: Option<String>, pane: u32 },
}

/// The words that tell what a line does when it is pressed: the first word of what `Act::word` writes. They are the program's own and never shown.
const THREAD: &str = "thread";
const TERMINAL: &str = "terminal";
const PROJECT: &str = "project";
const AGENT: &str = "agent";

impl Act {
    /// The act as one word that the action of a line carries, so that it is read back as it was written: a path and the tag of a pane are written as their own readers write them.
    pub fn word(&self) -> String {
        match self {
            Act::NewThread => THREAD.to_string(),
            Act::NewTerminal => TERMINAL.to_string(),
            Act::Project(path) => format!("{PROJECT} {}", crate::open_door::encode(path)),
            Act::Agent { machine, pane } => format!("{AGENT} {}", crate::notify::tag(machine.as_deref(), *pane)),
        }
    }

    /// The act that `word` wrote; none for a word that is not one of ours.
    pub fn read(word: &str) -> Option<Act> {
        match word.trim() {
            THREAD => Some(Act::NewThread),
            TERMINAL => Some(Act::NewTerminal),
            other => {
                let (kind, rest) = other.split_once(' ')?;
                match kind {
                    PROJECT => crate::open_door::decode(rest).map(Act::Project),
                    AGENT => crate::notify::untag(rest).map(|(machine, pane)| Act::Agent { machine, pane }),
                    _ => None,
                }
            }
        }
    }
}

/// One line of the menu, in the order it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// A line that does something.
    Entry { words: String, act: Act },
    /// A line that only names the ones under it: the system draws it dim and nothing hears it.
    Heading(String),
    Separator,
}

/// What the menu says, from the agents the rail lists, the projects of the recent list (the latest first) and the home folder, which a project's place is said from where two have one name.
/// New Thread and New Terminal are always there; the agents that wait for the person come next and those at work after them, each group under its own heading (the tabs that need the person or
/// work, as the Board lists them; only those that are in a pane of a window, on this computer or another: an agent that was not started in Cursio has no pane to go to, and a computer that
/// cannot be reached has no agent that anyone knows to wait or to work), and the projects last, each by what the person calls it where the window draws it (`label`: `Config::project_label`,
/// the name and the logo that it was given, or its folder's name where it was given none).
pub fn lines(agents: &[rail::Agent], projects: &[PathBuf], home: Option<&Path>, label: &dyn Fn(&Path) -> String) -> Vec<Line> {
    let mut lines = vec![
        Line::Entry { words: tr!("New Thread").to_string(), act: Act::NewThread },
        Line::Entry { words: tr!("New Terminal").to_string(), act: Act::NewTerminal },
    ];
    for (look, most) in [(Look::Waiting, MOST_WAITING), (Look::Working, MOST_WORKING)] {
        let group: Vec<&rail::Agent> =
            agents.iter().filter(|agent| agent.look == look && agent.gone.is_none() && agent.outside.is_none()).take(most).collect();
        if group.is_empty() {
            continue;
        }
        lines.push(Line::Separator);
        lines.push(Line::Heading(look.word().to_string()));
        for agent in group {
            lines.push(Line::Entry {
                words: crate::graphemes::middle(&agent_words(agent), MOST_WORDS),
                act: Act::Agent { machine: agent.machine().map(str::to_string), pane: agent.key.1 },
            });
        }
    }
    let shown: Vec<&PathBuf> = projects.iter().take(MOST_PROJECTS).collect();
    if !shown.is_empty() {
        lines.push(Line::Separator);
        lines.push(Line::Heading(tr!("Recent Projects").to_string()));
        for root in &shown {
            // A name that two of the listed projects have is told apart by where each is.
            let twin = shown.iter().filter(|other| label(other.as_path()) == label(root.as_path())).count() > 1;
            let words = if twin { place_of(root, home) } else { label(root.as_path()) };
            lines.push(Line::Entry { words: crate::graphemes::middle(&words, MOST_WORDS), act: Act::Project((*root).clone()) });
        }
    }
    lines
}

/// Where a project is, said from the home folder and from the text of the path alone: the menu is made on the window's own thread each time the rail changes, and a folder on a disk that has gone away must not stop it
/// (`projects::shown` asks the disk).
fn place_of(root: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| root.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => crate::os_paths::tilde_form(rest),
        None => crate::os_fs::said(root),
    }
}

/// What an agent that waits or works is called in the menu: what it is (or its seat), where it works and on which computer, as `jump_words` names it on the pill.
fn agent_words(agent: &rail::Agent) -> String {
    let place = crate::tabs::non_empty(agent.place.as_deref()).map(|place| format!(" {}", tr_f!("in {place}", place = rail::folder_words(place)))).unwrap_or_default();
    let machine = agent.machine().map(|machine| format!(" {}", tr_f!("on {machine}", machine = machine))).unwrap_or_default();
    format!("{}{place}{machine}", agent.title())
}

/// The lines that start something, as the Jump List of Windows has them: a task is started by its number (`--dock-action N`), which is its place among them, so the number is the same
/// for the program that asks and for the one that answers. The projects are not tasks: the Jump List keeps its own list of places.
pub fn tasks(lines: &[Line]) -> Vec<&Act> {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Entry { act, .. } if !matches!(act, Act::Project(_)) => Some(act),
            _ => None,
        })
        .collect()
}

/// The act that task number `n` is: of the menu that was given last when there is one, and where there is none (a start that was made by a task of a Jump List that an earlier run
/// left, before this run has given its own) only of the two that are always the first, for a number past them was an agent that may be gone, or another one that took its place.
pub fn task_at(lines: &[Line], n: usize) -> Option<Act> {
    if lines.is_empty() {
        return match n {
            0 => Some(Act::NewThread),
            1 => Some(Act::NewTerminal),
            _ => None,
        };
    }
    tasks(lines).get(n).map(|act| (*act).clone())
}

/// The lines as the Dock draws them.
pub fn dock_items(lines: &[Line]) -> Vec<MenuItem> {
    lines
        .iter()
        .map(|line| match line {
            Line::Entry { words, act } => MenuItem::action(words.clone(), DockPick(act.word())),
            Line::Heading(words) => MenuItem::action(words.clone(), DockHeading),
            Line::Separator => MenuItem::separator(),
        })
        .collect()
}

/// The tasks of the Jump List, as items that the system lists in order, and its places, the projects.
pub fn jump_parts(lines: &[Line]) -> (Vec<MenuItem>, Vec<PathBuf>) {
    let tasks = lines
        .iter()
        .filter_map(|line| match line {
            Line::Entry { words, act } if !matches!(act, Act::Project(_)) => Some(MenuItem::action(words.clone(), DockPick(act.word()))),
            _ => None,
        })
        .collect();
    let places = lines
        .iter()
        .filter_map(|line| match line {
            Line::Entry { act: Act::Project(path), .. } => Some(path.clone()),
            _ => None,
        })
        .collect();
    (tasks, places)
}

/// What was given to the system last, so that a menu that has not changed is not given again (each time one is given the system keeps the actions of its lines for good).
#[derive(Default)]
pub struct Kept {
    lines: Vec<Line>,
}

impl Kept {
    /// Keeps `lines` as what the system has now, and says whether they differ from what it had.
    pub fn changed(&mut self, lines: Vec<Line>) -> bool {
        if self.lines == lines {
            return false;
        }
        self.lines = lines;
        true
    }

    /// What the system was given last.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
}

/// Gives the lines to the system: to a Mac as its Dock menu, to Windows as its Jump List (tasks and places). Windows takes a task through a program of its own that it starts with the
/// task's number, and this one is answered over the door (`open_door::Asked::Dock`).
pub fn give(lines: &[Line], cx: &mut gpui_kit::App) {
    if cfg!(windows) {
        let (tasks, places) = jump_parts(lines);
        cx.update_jump_list(tasks, places.into_iter().map(|place| std::iter::once(place).collect()).collect()).detach();
    } else {
        cx.set_dock_menu(dock_items(lines));
    }
}

/// The number that a task of the Jump List started the program with (`--dock-action N`), from the words after it. None for anything that is not one number.
pub fn task_number(args: &[String]) -> Option<usize> {
    match args {
        [number] => number.parse().ok(),
        _ => None,
    }
}

struct Pressed {
    to_the_window: Option<UnboundedSender<Act>>,
    waiting: Vec<Act>,
}

static PRESSED: Mutex<Pressed> = Mutex::new(Pressed { to_the_window: None, waiting: Vec::new() });

fn pressed_lines() -> std::sync::MutexGuard<'static, Pressed> {
    PRESSED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The window begins to listen for what is pressed in the menu: what was pressed before is given to it now, in order.
pub fn listen(to_the_window: UnboundedSender<Act>) {
    let mut queue = pressed_lines();
    for act in queue.waiting.drain(..) {
        let _ = to_the_window.unbounded_send(act);
    }
    queue.to_the_window = Some(to_the_window);
}

/// A line was pressed. The system tells the program of it with no window in front to take it, so it goes to the window's task (`listen`), or waits for one: a task of the Jump List that
/// started this very run is pressed before the window is there.
pub fn pressed(act: Act) {
    let mut queue = pressed_lines();
    match &queue.to_the_window {
        Some(window) => {
            let _ = window.unbounded_send(act);
        }
        None => queue.waiting.push(act),
    }
}

/// A task of the Jump List asked for by its number (`--dock-action N`): put to the window that runs here (`open_door::Asked::Dock`), whose word that it was done ends the start. With none to
/// ask, or one that does not do it, the task is kept for the window of this start (`task_at` of no menu: only New Thread and New Terminal), which does it once it is there, and the program goes
/// on to start. Whether the window did it.
pub fn asked_of_the_window(args: &[String]) -> bool {
    match asked_at(&crate::open_door::door_path(), args) {
        Ok(()) => true,
        Err(kept) => {
            if let Some(act) = kept {
                pressed(act);
            }
            false
        }
    }
}

/// `asked_of_the_window` at the door of `door`: done when the window there says it did it, and otherwise what is to be done once the window of this start is there (none for what is not a task
/// of the menu).
fn asked_at(door: &Path, args: &[String]) -> Result<(), Option<Act>> {
    let Some(number) = task_number(args) else { return Err(None) };
    let question = crate::open_door::question(&crate::open_door::Asked::Dock(number));
    if let crate::open_door::Door::Answered(text) = crate::open_door::ask_at(door, &question)
        && crate::open_door::Said::read(&text) == crate::open_door::Said::Opened
    {
        return Ok(());
    }
    Err(task_at(&[], number))
}

#[cfg(test)]
mod tests;
