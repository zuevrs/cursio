//! Taking Cursio out, from Settings: two sheets, one for each door of `cursio uninstall` (`uninstall.rs`).
//!
//! `Take Cursio out of agents` (the row `Remove from agents`: Settings, Agents, the last row of More) runs the first four steps of the command for every agent that has something of Cursio's: its hooks, the
//! `cursio` skill link, Cursio's tools on its list and Claude Code's own status line given back. `Remove Cursio from this Mac…` (the row `Remove from Mac`: Settings, About) runs all eight, then says what stays
//! and ends with one button that moves the app to the Trash and quits. Each sheet says, before it begins, which agents change and what comes out of each; ticks each step as it ends;
//! and says after it, for each agent, that it is out or why not.
//!
//! On a PC the second sheet is `Remove Cursio from this PC…`, the same steps on the same sheet, and its one button does what `uninstall::pc` reads from how this copy came: it quits and starts
//! the uninstaller that Setup left, or quits and has the folder of an unpacked zip moved to the Recycle Bin once the program has ended, or, where the folder holds more than Cursio's own
//! files, shows it in Explorer and moves nothing. A line over the button says which of them it is, before it is pressed, and the data folder that stays has a button of its own to show it.
//!
//! There is one way to do each thing, so the sheets build nothing of their own: the steps are the command's `STEPS` (`uninstall::Runner`), and the four about the agents are done by the
//! parts of the Agents page that the button `Take Cursio out of it` uses (`agents_page::take_out_skill` and `take_out_hooks`), by `mcp_setup::change_one` (the verb `mcp uninstall`) and by
//! `install::usage_change` (the verb `hooks uninstall claude --usage`), agent by agent, so that a failure is told for the agent it belongs to. A test gives the sheet a `Machine` of its
//! own: no test ends a real server, switches a real login item off, moves a real app or edits a real agent's file.
//!
//! A window that keeps its data apart from the person's own (a trial window, `Places::keeps_apart`) refuses both: it leaves the folders of the agents and this Mac as they are.

use super::agents_page::{self, Places, bring_in};
use super::*;
use crate::design::card as anatomy;
use crate::library::State as Skill;
use crate::mac_install::standing;
use crate::uninstall::{self, AGENT_STEPS, Ahead, Came, Has, Host, Outside, Ran, Runner, Stays, Trouble};
use crate::vendors::VendorId;
use crate::welcome::Standing as Hooks;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(test)]
pub(in crate::settings_ui) mod stand_in_tests;
#[cfg(test)]
mod leave_logic_tests;
#[cfg(test)]
mod pc_words_tests;

/// The title of the row at the foot of More on the Agents page, what is said under it and the words that find it. The name of a row is few words (`calm.rs`), so the row says how far it goes in
/// three, and the sheet that it opens says it in full (`AGENTS_SHEET`, the words of the palette's command): the older names of the row are found by the words of `rows.tsv`.
pub(super) const AGENTS_TITLE: &str = tr_const!("Remove from agents");
pub(super) const AGENTS_SHEET: &str = tr_const!("Take Cursio out of agents");
pub(super) const AGENTS_ABOUT: &str = tr_const!("Removes its status, skill and tools from each agent. It asks first.");
pub(super) const AGENTS_WORDS: &str = "take out remove uninstall all every agents hooks skill link tools mcp status line claude undo set up cursio";

/// The same for the row at the foot of the first card of About.
pub(super) const MAC_TITLE: &str = tr_const!("Remove from Mac");
pub(super) const MAC_SHEET: &str = tr_const!("Remove Cursio from this Mac");
pub(super) const MAC_ABOUT: &str = tr_const!("Out of your agents, panes ended, app to the Trash; it asks first");
pub(super) const MAC_WORDS: &str = "remove uninstall delete erase trash app quit cursio mac agents hooks login item server panes completions command link";

/// The same on a PC, which has no Trash and is no Mac: the line under the row, and the words that find it there.
const PC_ABOUT: &str = tr_const!("Out of your agents, off this PC, panes ended, the app taken away; it asks first");
const PC_WORDS: &str = "remove uninstall delete erase recycle bin uninstaller setup folder explorer app quit cursio pc windows agents hooks login item server panes completions command link";

/// How wide a sheet is. It is as wide as the other sheets of the settings (the question of an Archive Task is 400).
const SHEET_WIDTH: f32 = 440.0;

// ---- what each agent has, and what comes of it ----------------------------------------------------------------------------------------

/// How each agent that has something of Cursio's stands after the steps: out, or why not (`why`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Verdict {
    pub agent: VendorId,
    pub why: Option<String>,
}

/// What an agent still has, in words: the parts of Cursio's that the take-out left in it.
fn parts_of(has: &Has) -> Vec<&'static str> {
    let mut parts = Vec::new();
    if has.hooks {
        parts.push(tr!("status"));
    }
    if has.skill {
        parts.push(tr!("skill"));
    }
    if has.tools {
        parts.push(tr!("tools"));
    }
    if has.status_line {
        parts.push(tr!("status line"));
    }
    parts
}

/// What comes out of an agent, a line for each part: the place of the hooks and of the skill link, in the words that the sheet that brings Cursio in says them by, and the words alone for the
/// tools on its list and the status line of Claude Code, which stand in no place of their own.
fn lines_of(places: &Places, has: &Has) -> Vec<String> {
    let agent = welcome::Agent::from(has.agent);
    let mut lines = Vec::new();
    if has.hooks {
        lines.push(bring_in::hooks_part(places, agent).line());
    }
    if has.skill {
        lines.push(bring_in::skill_part(places, agent).line());
    }
    if has.tools {
        lines.push(tr!("tools").to_string());
    }
    if has.status_line {
        lines.push(tr!("status line").to_string());
    }
    lines
}

/// What is left of an agent that the steps did not say a cause for: it still has these.
fn what_is_left(has: &Has) -> String {
    tr_f!("it still has {what}", what = parts_of(has).join(", "))
}

/// How each agent that had something of Cursio's before the steps stands after them. `trouble` is what the steps said went wrong with an agent, the first line of an agent being its
/// reason; an agent that has nothing now is out whatever was said, and one that still has something with no cause said is told by what is left in it.
pub(super) fn verdicts(before: &[Has], after: &[Has], trouble: &[Trouble]) -> Vec<Verdict> {
    before
        .iter()
        .map(|had| {
            let left = after.iter().find(|has| has.agent == had.agent);
            let said = trouble.iter().find(|one| one.agent == had.agent).map(|one| one.text.clone());
            let why = left.map(|left| said.unwrap_or_else(|| what_is_left(left)));
            Verdict { agent: had.agent, why }
        })
        .collect()
}

/// A line of the take-out without the agent's name in front of it: the sheet names the agent over the line, and the lines that the steps say begin with the name too (`Codex: ...`).
pub(super) fn without_name<'a>(text: &'a str, title: &str) -> &'a str {
    text.strip_prefix(title).and_then(|rest| rest.strip_prefix(": ")).unwrap_or(text)
}

/// What the app's own button does at the end of the sheet of the Mac, from where the app stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Last {
    /// The app is in Applications: the button moves it to the Trash and quits.
    Trash(PathBuf),
    /// The app is somewhere else (a disk image, the Downloads folder, a place a download is run from): nothing here moves it, so the button shows it in Finder and says where it is.
    Show(PathBuf),
    /// This program is not an app at all (a build that was run from a folder).
    NoApp,
    /// A PC, and this copy came with Setup: the button quits and starts the uninstaller that Setup left (the path of its file), which asks once more.
    Uninstaller(PathBuf),
    /// A PC, and this copy was unpacked from a zip into a folder that holds nothing else: the button quits, and the folder goes to the Recycle Bin once the program has ended.
    Recycle(PathBuf),
}

/// Whether the sheets speak as a PC does: the program on Windows, and a test that says so, either by drawing the pages as Windows draws them or by running as a PC (`as_a_pc`). The two sheets
/// are one piece of code for both systems, and a test reads each in its words.
pub(super) fn on_a_pc() -> bool {
    crate::os_words::windows_keys() || super::mac_only::windows_here()
}

/// The line under the row of this sheet in About, and the words that find it, for the system that the window is on.
pub(super) fn mac_row() -> (&'static str, &'static str) {
    if on_a_pc() { (PC_ABOUT, PC_WORDS) } else { (MAC_ABOUT, MAC_WORDS) }
}

/// The title of the row in About that takes Cursio off this computer: `Remove from Mac`, or `Remove from PC` on a PC. The name of a row is few words (`calm.rs`), so the sheet that the row opens
/// says it in full (`Which::Mac.title()`).
pub(super) fn mac_title() -> &'static str {
    if on_a_pc() { tr!("Remove from PC") } else { tr!(MAC_TITLE) }
}

/// What the one button at the end of the sheet of a PC does, from what `uninstall::pc` made of the folder that the program runs from.
pub(super) fn last_on_a_pc(leaving: uninstall::pc::Leaving) -> Last {
    match leaving {
        uninstall::pc::Leaving::Setup(uninstaller) => Last::Uninstaller(uninstaller),
        uninstall::pc::Leaving::Folder(folder) => Last::Recycle(folder),
        uninstall::pc::Leaving::Shared(folder) => Last::Show(folder),
        uninstall::pc::Leaving::Nothing => Last::NoApp,
    }
}

/// Where the app stands, for the one button at the end of the sheet of the Mac: `/Applications` and the Applications folder of the person's own home are where it is moved from.
pub(super) fn last_of(app: Option<&Path>, home: &Path) -> Last {
    let Some(app) = app else { return Last::NoApp };
    let in_applications = app.parent().is_some_and(|folder| folder == Path::new("/Applications") || folder == home.join("Applications"));
    if in_applications { Last::Trash(app.to_path_buf()) } else { Last::Show(app.to_path_buf()) }
}

/// What the Mac's sheet reads when the steps have ended: what stays, where the app stands (on a PC: how this copy came), the data folder, and the app as it is then.
struct More {
    stays: Vec<Stays>,
    last: Last,
    data: PathBuf,
    /// The app that the last button would move, as it is read now (`app_is_the_one_seen` asks again at the press).
    seen: Option<standing::Bundle>,
}

/// What each agent has after the steps (the verdicts are read from it), and for the Mac what stays and where the app stands. It reads the disk, so it is run away from the window's thread.
fn closing(machine: Arc<dyn Machine>, places: Places, which: Which, pc: bool) -> (Vec<Has>, Option<More>) {
    let after = machine.outside(places).agents_have();
    let host = machine.host();
    let more = (which == Which::Mac).then(|| {
        let last = if pc { last_on_a_pc(machine.install()) } else { last_of(host.app.as_deref(), host.home()) };
        let seen = match &last {
            Last::Trash(app) => Some(standing::read(app)),
            _ => None,
        };
        More { stays: uninstall::stays(&host), last, data: host.data.clone(), seen }
    });
    (after, more)
}

/// Whether the app at `app` is still the one that was read (`seen`): the same folder on the disk, not a link and not another kind of thing, with the identifier and the version it had. `Ok(false)` where
/// nothing stands there any more. A place that holds another app now, a link, or an app that cannot be told from the one that was looked at is left as it is, and the words say so.
fn app_is_the_one_seen(app: &Path, seen: Option<&standing::Bundle>) -> Result<bool, String> {
    let left = || tr!("another app stands in its place now, so it was left where it is").to_string();
    let meta = match std::fs::symlink_metadata(app) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(crate::io_words::why(&error)),
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(left());
    }
    let now = standing::read(app);
    match seen {
        Some(seen) if now.file == seen.file && now.identifier == seen.identifier && now.version == seen.version => Ok(true),
        _ => Err(left()),
    }
}

// ---- the seams ----------------------------------------------------------------------------------------------------------------------

/// What the steps about the agents ask of the agents' own lists and of Claude Code's settings: the two things that are read and changed through programs and files that the page has no
/// parts for. A test gives its own, so that it never runs an agent's program or edits the settings of a real Claude Code.
pub(super) trait Tools: Send + Sync {
    /// Whether Cursio's tools are on this agent's list.
    fn on_list(&self, agent: crate::mcp_setup::Agent) -> bool;
    /// Takes them off its list, as `cursio mcp uninstall AGENT` does: what was said, and what went wrong.
    fn take_off(&self, agent: crate::mcp_setup::Agent) -> Vec<crate::mcp_setup::Line>;
    /// Whether Claude Code's status line is Cursio's.
    fn status_line_is_ours(&self) -> bool;
    /// Gives Claude Code its own status line back, as `cursio hooks uninstall claude --usage` does: what was said, and what went wrong.
    fn status_line_back(&self) -> (Vec<String>, Option<String>);
}

/// This computer's own lists and settings.
struct RealTools;

impl Tools for RealTools {
    fn on_list(&self, agent: crate::mcp_setup::Agent) -> bool {
        matches!(crate::mcp_setup::listed(agent), crate::mcp_setup::Listed::Yes { .. })
    }

    fn take_off(&self, agent: crate::mcp_setup::Agent) -> Vec<crate::mcp_setup::Line> {
        // `change_one` leaves an agent whose program is not here alone and calls that no failure (the command line asks for every agent at once); the sheet is asked about this
        // one, and tools that are still on its list are no good news, so it says why they are.
        if crate::mcp_setup::program_of_card(agent.id()).is_none() {
            return vec![crate::mcp_setup::Line::failed(tr_f!("{title}: its program is not installed here, so its list was left alone", title = agent.title()))];
        }
        match std::env::current_exe() {
            Ok(exe) => crate::mcp_setup::change_one(agent, true, false, true, &[], &exe),
            Err(error) => vec![crate::mcp_setup::Line::failed(format!("{}: {}", agent.title(), crate::io_words::cannot("find", "cursio", &error)))],
        }
    }

    fn status_line_is_ours(&self) -> bool {
        crate::install::usage_on()
    }

    fn status_line_back(&self) -> (Vec<String>, Option<String>) {
        crate::install::usage_change("uninstall")
    }
}

/// What the steps of the command run through when a window runs them: the four about the agents are done here, agent by agent and through the parts of the page, and the rest by `rest`
/// (this computer's, or a test's stand-in).
pub(super) struct WindowOutside {
    places: Places,
    tools: Box<dyn Tools>,
    rest: Box<dyn Outside>,
}

/// Whether `why` is what the card of `agent` answers with where Cursio does not set its hooks up on this system (`hermes_hooks::refusal_on`), and not the trouble of a file that is there.
fn is_the_refusal(agent: VendorId, why: &str) -> bool {
    agent == VendorId::Hermes && crate::vendors::hermes_hooks::refusal_on(cfg!(windows)) == Some(why)
}

impl WindowOutside {
    pub(super) fn new(places: Places, tools: Box<dyn Tools>, rest: Box<dyn Outside>) -> WindowOutside {
        WindowOutside { places, tools, rest }
    }

    /// What one agent has of Cursio's now, read from its files as the page reads them. Hooks whose file cannot be read count as there: the take-out then says why it could not.
    fn has_of(&self, agent: welcome::Agent) -> Has {
        let look = self.places.look(agent);
        let hooks = match &look.hooks {
            // A card whose hooks Cursio does not set up on this system answers with the words that say why (Hermes on a PC): nothing of Cursio's is in it, and no step is to fail on it.
            Some(Hooks::Trouble(why)) => !is_the_refusal(agent.id(), why),
            Some(Hooks::Done | Hooks::Some(..) | Hooks::Untrusted | Hooks::Old) => true,
            _ => false,
        };
        let skill = look.skill == Some(Skill::Installed);
        let tools = crate::mcp_setup::Agent::try_from(agent.id()).is_ok_and(|listed| self.tools.on_list(listed));
        let status_line = agent.id() == VendorId::Claude && self.tools.status_line_is_ours();
        Has { agent: agent.id(), hooks, skill, tools, status_line }
    }
}

impl Outside for WindowOutside {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        self.rest.zsh_folders()
    }

    fn verb(&self, words: &[String]) -> i32 {
        self.rest.verb(words)
    }

    fn server(&self) -> uninstall::Server {
        self.rest.server()
    }

    fn end_server(&self) -> Result<(), String> {
        self.rest.end_server()
    }

    fn in_a_pane(&self) -> bool {
        self.rest.in_a_pane()
    }

    fn login_item(&self) -> uninstall::Login {
        self.rest.login_item()
    }

    fn login_item_off(&self) -> Result<uninstall::Login, String> {
        self.rest.login_item_off()
    }

    fn agents_have(&self) -> Vec<Has> {
        welcome::Agent::all().iter().copied().map(|agent| self.has_of(agent)).filter(Has::any).collect()
    }

    fn agents_step(&self, at: usize, plan: &[Has]) -> Option<Vec<Trouble>> {
        let mut trouble = Vec::new();
        for has in plan.iter().filter(|has| has.at(at)) {
            let agent = welcome::Agent::from(has.agent);
            let lines: Vec<String> = match at {
                0 => agents_page::take_out_hooks(&self.places, agent),
                1 => agents_page::take_out_skill(&self.places, agent),
                2 => match crate::mcp_setup::Agent::try_from(has.agent) {
                    Ok(listed) => self.tools.take_off(listed).into_iter().filter(|line| line.bad).map(|line| line.text).collect(),
                    Err(()) => Vec::new(),
                },
                3 => self.tools.status_line_back().1.into_iter().map(|problem| format!("{}: {problem}", agent.title())).collect(),
                _ => Vec::new(),
            };
            trouble.extend(lines.into_iter().map(|text| Trouble { agent: has.agent, text }));
        }
        Some(trouble)
    }
}

/// What the sheets run on: the folders and the disk of the steps, what they run through, and the two things the last button of the Mac's sheet does with the app. This computer's is
/// `ThisMac`; a test gives its own (`SettingsView::leave_machine`).
pub(super) trait Machine: Send + Sync {
    /// What the steps run through, for the files of `places`: made where the steps run, off the window's thread.
    fn outside(&self, places: Places) -> Box<dyn Outside>;
    /// The folders and the disk of the steps.
    fn host(&self) -> Host;
    /// Moves the app to the Trash, and says why in a few words when it could not.
    fn trash(&self, app: &Path) -> Result<(), String>;
    /// Shows a file or a folder in Finder, or in Explorer on a PC.
    fn show(&self, path: &Path);
    /// What the one button of the sheet of a PC does, from how the program that runs came (`uninstall::pc::leaving`).
    fn install(&self) -> uninstall::pc::Leaving;
    /// Starts the uninstaller that Setup left (the path of its file), and says why in a few words when it could not.
    fn start_uninstaller(&self, uninstaller: &Path) -> Result<(), String>;
    /// Starts the helper that moves a folder to the Recycle Bin once this program has ended, and says why in a few words when it could not.
    fn recycle_after_quit(&self, folder: &Path) -> Result<(), String>;
}

/// This Mac.
struct ThisMac;

impl Machine for ThisMac {
    fn outside(&self, places: Places) -> Box<dyn Outside> {
        Box::new(WindowOutside::new(places, Box::new(RealTools), Box::new(uninstall::Real)))
    }

    fn host(&self) -> Host {
        Host::real()
    }

    #[cfg(target_os = "macos")]
    fn trash(&self, app: &Path) -> Result<(), String> {
        crate::macos::trash_item(app)
    }

    #[cfg(not(target_os = "macos"))]
    fn trash(&self, _app: &Path) -> Result<(), String> {
        Err(tr!("only a Mac has the Trash that this uses").to_string())
    }

    fn show(&self, path: &Path) {
        crate::files::open(path, crate::files::Open::Show);
    }

    fn install(&self) -> uninstall::pc::Leaving {
        let root = std::env::current_exe().ok().and_then(|exe| uninstall::pc::install_root(&exe));
        let entries = root.as_deref().map(uninstall::pc::entries_in).unwrap_or_default();
        uninstall::pc::leaving(root.as_deref(), &entries)
    }

    fn start_uninstaller(&self, uninstaller: &Path) -> Result<(), String> {
        uninstall::pc::start_uninstaller(uninstaller)
    }

    fn recycle_after_quit(&self, folder: &Path) -> Result<(), String> {
        uninstall::pc::recycle_after_quit(folder)
    }
}

// ---- what a sheet is -----------------------------------------------------------------------------------------------------------------

/// Which of the two doors a sheet was opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    /// Settings, Agents: `Take Cursio out of agents`, the first four steps.
    Agents,
    /// Settings, About: `Remove Cursio from this Mac…` (`this PC` on a PC), every step.
    Mac,
}

impl Which {
    /// How many of the steps this door runs.
    fn steps(self) -> usize {
        match self {
            Which::Agents => AGENT_STEPS,
            Which::Mac => uninstall::titles().len(),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Which::Agents => tr!(AGENTS_SHEET),
            Which::Mac if on_a_pc() => tr!("Remove Cursio from this PC"),
            Which::Mac => tr!(MAC_SHEET),
        }
    }
}

/// How far a sheet has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// What each agent has is being read, off the window's thread.
    Reading,
    /// The sheet says what it will do and waits for the press.
    Asking,
    /// The steps run, one at a time; the one that runs is `ticks.len()`.
    Running,
    /// Every step ended.
    Done,
    /// The window keeps its data apart: the sheet says that it leaves everything as it is.
    Refused,
}

/// One open sheet.
pub(super) struct Sheet {
    which: Which,
    focus: FocusHandle,
    stage: Stage,
    /// What each agent had when the sheet read it, before any step ran.
    plan: Vec<Has>,
    /// What comes out of each of those agents, a line for each part with the place of it where it has one, read when the sheet read the agents (the files are not asked at every frame).
    lines: Vec<(VendorId, Vec<String>)>,
    /// How each step ended, in order.
    ticks: Vec<Ran>,
    /// How each agent that had something stands after the steps.
    verdicts: Vec<Verdict>,
    /// What stays on this Mac (the sheet of the Mac): read when the sheet opens, so that it says what remains before the press, and read again after the steps.
    stays: Option<Vec<Stays>>,
    /// What the last button of the Mac's sheet does, once the steps are done.
    last: Option<Last>,
    /// What the steps after the agents would do here (the sheet of the Mac), read when the sheet opened and said under their titles before the press.
    ahead: Option<Ahead>,
    /// The app as it was when the steps ended, for the press of the last button to ask again: the move to the Trash is the one change of the sheet that comes some time after it was read.
    app_seen: Option<standing::Bundle>,
    /// The step that is being tried again, while the sheet runs the steps that could not be done.
    again: Option<usize>,
    /// The folder of Cursio's data, which stays, for the button that shows it (the sheet of a PC).
    data: Option<PathBuf>,
    /// Whether the sheet speaks as a PC does: asked once, when it opens, on the window's thread (a test's pretence of a PC does not cross to the jobs that read what is left).
    on_a_pc: bool,
    /// What stopped the move to the Trash, or the start of what takes the app away on a PC, in a few words.
    last_failed: Option<String>,
    /// Whether the app is being moved to the Trash now (on a PC: whether what takes it away is being started).
    leaving: bool,
    /// The job that reads, runs or moves; dropped with the sheet.
    task: Option<Task<()>>,
}

impl Sheet {
    fn new(which: Which, focus: FocusHandle) -> Sheet {
        Sheet {
            which,
            focus,
            stage: Stage::Reading,
            plan: Vec::new(),
            lines: Vec::new(),
            ticks: Vec::new(),
            verdicts: Vec::new(),
            stays: None,
            last: None,
            ahead: None,
            app_seen: None,
            again: None,
            data: None,
            on_a_pc: on_a_pc(),
            last_failed: None,
            leaving: false,
            task: None,
        }
    }

    /// Whether a press of Escape or on the ground puts the sheet away: not while the steps run or the app is being moved, for a step that is cut off half way leaves what it was doing.
    fn can_close(&self) -> bool {
        self.stage != Stage::Running && !self.leaving
    }

    /// How many steps could not be done.
    fn failed(&self) -> usize {
        self.ticks.iter().filter(|ran| matches!(ran.came, Came::Failed(_))).count()
    }
}

/// What the window keeps of the sheets.
#[derive(Default)]
pub(super) struct Leave {
    sheet: Option<Sheet>,
    /// A test's machine. Where there is none the steps are this Mac's.
    machine: Option<Arc<dyn Machine>>,
}

impl Leave {
    /// Whether a sheet is open.
    pub(super) fn is_open(&self) -> bool {
        self.sheet.is_some()
    }

    fn machine(&self) -> Arc<dyn Machine> {
        self.machine.clone().unwrap_or_else(|| Arc::new(ThisMac))
    }
}

// ---- the rows and what a press does ----------------------------------------------------------------------------------------------

impl SettingsView {
    /// The row at the foot of More on the Agents page: its button opens the sheet.
    pub(super) fn leave_agents_row(&self, cx: &mut Context<Self>) -> Item {
        let open = named(
            widgets::button("leave-agents-open", tr!("Take out\u{2026}"), Kind::Quiet, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.leave_open(Which::Agents, window, cx))),
            || "leave-agents-open".to_string(),
        );
        self.calm_row(calm::Row::new(AGENTS_TITLE).hint(AGENTS_ABOUT).words(AGENTS_WORDS), open)
    }

    /// The row behind `More` on About: the way out of the app, which is what is done with all the rest.
    pub(super) fn leave_mac_row(&self, cx: &mut Context<Self>) -> Item {
        let open = named(
            controls::destructive_button("leave-mac-open", tr!("Remove\u{2026}"), false, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.leave_open(Which::Mac, window, cx))),
            || "leave-mac-open".to_string(),
        );
        let (about, words) = mac_row();
        self.calm_told(mac_title(), Some((tr!(about).to_string(), self.theme.text_dim)), words, open)
    }

    /// The palette's `Take Cursio out of my agents`: the page of the agents, and the sheet that says what comes out of each agent before anything does.
    pub fn show_leave_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        self.leave_open(Which::Agents, window, cx);
    }

    /// A test's machine for the sheets: what the steps run through, and what the last button does with the app.
    #[cfg(test)]
    pub(super) fn leave_machine(&mut self, machine: Arc<dyn Machine>) {
        self.leave.machine = Some(machine);
    }

    /// Opens a sheet and reads, off this thread, what each agent has of Cursio's and, for the Mac, what will stay (none of it depends on the steps). A window that keeps its data apart gets the
    /// sheet that says it does nothing.
    fn leave_open(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave.sheet.is_some() || self.bring_in.is_open() {
            return;
        }
        let places = self.setup_places();
        // A test that opens a sheet gives the window a home of its own first: the sheet reads the folders of the agents and, once pressed, takes things out of them.
        #[cfg(test)]
        assert!(places.is_throwaway() || places.keeps_apart(), "a test that opens the sheet that takes Cursio out gives the page a home of its own (`Places::under`)");
        let focus = cx.focus_handle();
        let mut sheet = Sheet::new(which, focus.clone());
        if places.keeps_apart() {
            sheet.stage = Stage::Refused;
        } else {
            let machine = self.leave.machine();
            sheet.task = Some(cx.spawn(async move |this, cx| {
                let (have, stays, ahead) = cx
                    .background_executor()
                    .spawn(async move {
                        let outside = machine.outside(places);
                        let have = outside.agents_have();
                        let (stays, ahead) = if which == Which::Mac {
                            let host = machine.host();
                            (Some(uninstall::stays(&host)), Some(uninstall::ahead(&host, &*outside)))
                        } else {
                            (None, None)
                        };
                        (have, stays, ahead)
                    })
                    .await;
                let _ = this.update(cx, |this, cx| this.leave_read(have, stays, ahead, cx));
            }));
        }
        self.leave.sheet = Some(sheet);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What each agent has, what stays and what the steps after the agents would do was read: the sheet says it and waits.
    fn leave_read(&mut self, have: Vec<Has>, stays: Option<Vec<Stays>>, ahead: Option<Ahead>, cx: &mut Context<Self>) {
        let places = self.setup_places();
        let Some(sheet) = self.leave.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Reading) else { return };
        sheet.lines = have.iter().map(|has| (has.agent, lines_of(&places, has))).collect();
        sheet.plan = have;
        sheet.stays = stays;
        sheet.ahead = ahead;
        sheet.stage = Stage::Asking;
        sheet.task = None;
        cx.notify();
    }

    /// The press that begins: every step in order, each as a job of its own so that the sheet ticks it when it ends and says what came of it before the next begins. A page that is
    /// changing the files of an agent right now is waited for by the person (the press is not heard), so that two jobs never write one file.
    fn leave_start(&mut self, cx: &mut Context<Self>) {
        if self.setup_files_going() {
            return;
        }
        let places = self.setup_places();
        let machine = self.leave.machine();
        let Some(sheet) = self.leave.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Asking && (sheet.which == Which::Mac || !sheet.plan.is_empty())) else { return };
        let (which, plan, pc) = (sheet.which, sheet.plan.clone(), sheet.on_a_pc);
        sheet.stage = Stage::Running;
        sheet.ticks.clear();
        let total = which.steps();
        sheet.task = Some(cx.spawn(async move |this, cx| {
            for at in 0..total {
                let ran = cx
                    .background_executor()
                    .spawn({
                        let (machine, plan, places) = (machine.clone(), plan.clone(), places.clone());
                        async move {
                            let (host, outside) = (machine.host(), machine.outside(places));
                            Runner::new(&host, &*outside).step(at, &plan)
                        }
                    })
                    .await;
                if this.update(cx, |this, cx| this.leave_stepped(ran, cx)).is_err() {
                    return;
                }
            }
            let (after, more) = cx.background_executor().spawn(async move { closing(machine, places, which, pc) }).await;
            let _ = this.update(cx, |this, cx| this.leave_finished(after, more, cx));
        }));
        cx.notify();
    }

    /// The press of `Try again`: the steps that could not be done are run once more, and only those, and each of the four about the agents only for the agents it said it could not take something
    /// out of (`uninstall::omitted`). What each agent has is read again first, so that an agent that was taken out meanwhile (by hand, from another window) is not asked for again, and one that
    /// has something of Cursio's now that the sheet never showed is left alone; a step that was done is never run twice, and a step that was left to the person stays theirs. A page that is
    /// changing the files of an agent right now is waited for, as at the first press.
    fn leave_retry(&mut self, cx: &mut Context<Self>) {
        if self.setup_files_going() {
            return;
        }
        let places = self.setup_places();
        let machine = self.leave.machine();
        let Some(sheet) = self.leave.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Done && !sheet.leaving && sheet.failed() > 0) else { return };
        let (ticks, which, pc) = (sheet.ticks.clone(), sheet.which, sheet.on_a_pc);
        sheet.stage = Stage::Running;
        sheet.last_failed = None;
        sheet.task = Some(cx.spawn(async move |this, cx| {
            let now = cx
                .background_executor()
                .spawn({
                    let (machine, places) = (machine.clone(), places.clone());
                    async move { machine.outside(places).agents_have() }
                })
                .await;
            for (at, plan) in uninstall::omitted(&ticks, &now) {
                if this.update(cx, |this, cx| this.leave_trying(Some(at), None, cx)).is_err() {
                    return;
                }
                let ran = cx
                    .background_executor()
                    .spawn({
                        let (machine, places) = (machine.clone(), places.clone());
                        async move {
                            let (host, outside) = (machine.host(), machine.outside(places));
                            Runner::new(&host, &*outside).step(at, &plan)
                        }
                    })
                    .await;
                if this.update(cx, |this, cx| this.leave_trying(None, Some((at, ran)), cx)).is_err() {
                    return;
                }
            }
            let (after, more) = cx.background_executor().spawn(async move { closing(machine, places, which, pc) }).await;
            let _ = this.update(cx, |this, cx| this.leave_finished(after, more, cx));
        }));
        cx.notify();
    }

    /// A step that could not be done is tried again (`begins`), or ended again (`ended`, its place and what came of it): the new outcome stands where the old one stood.
    fn leave_trying(&mut self, begins: Option<usize>, ended: Option<(usize, Ran)>, cx: &mut Context<Self>) {
        if let Some(sheet) = self.leave.sheet.as_mut() {
            sheet.again = begins;
            if let Some((at, ran)) = ended
                && let Some(old) = sheet.ticks.get_mut(at)
            {
                *old = ran;
            }
        }
        cx.notify();
    }

    /// A step ended: it is ticked.
    fn leave_stepped(&mut self, ran: Ran, cx: &mut Context<Self>) {
        if let Some(sheet) = self.leave.sheet.as_mut() {
            sheet.ticks.push(ran);
        }
        cx.notify();
    }

    /// Every step ended and what is left was read: each agent is out or says why not.
    fn leave_finished(&mut self, after: Vec<Has>, more: Option<More>, cx: &mut Context<Self>) {
        let Some(sheet) = self.leave.sheet.as_mut() else { return };
        let trouble: Vec<Trouble> = sheet.ticks.iter().flat_map(|ran| ran.trouble.iter().cloned()).collect();
        sheet.verdicts = verdicts(&sheet.plan, &after, &trouble);
        if let Some(More { stays, last, data, seen }) = more {
            sheet.stays = Some(stays);
            sheet.last = Some(last);
            sheet.data = Some(data);
            sheet.app_seen = seen;
        }
        sheet.stage = Stage::Done;
        sheet.task = None;
        // The rows of the Agents page say how each agent stands from its files: they are read again.
        self.catalogue_ask_health(cx);
        cx.notify();
    }

    /// The one button at the end of the Mac's sheet: the app is moved to the Trash and the window quits; or the app is shown in Finder where nothing here may move it; or, for a program
    /// that is no app, the sheet is put away. On a PC it is the uninstaller that Setup left, started as the window quits, or the helper that moves the folder to the Recycle Bin once the
    /// program has ended; the same quit follows each, and a start that failed says why and offers to show the folder.
    fn leave_finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let machine = self.leave.machine();
        let Some(sheet) = self.leave.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Done && !sheet.leaving) else { return };
        match sheet.last.clone() {
            Some(Last::Trash(app)) => {
                sheet.leaving = true;
                let seen = sheet.app_seen.clone();
                sheet.task = Some(cx.spawn(async move |this, cx| {
                    let moved = cx
                        .background_executor()
                        .spawn({
                            let app = app.clone();
                            // The steps ended some time ago and the person read the card since: what stands at the app's place is asked again, and only the app that was looked at is moved.
                            async move {
                                match app_is_the_one_seen(&app, seen.as_ref()) {
                                    Ok(true) => machine.trash(&app),
                                    // It went meanwhile: what the button was for is done, and the window quits as it does after a move.
                                    Ok(false) => Ok(()),
                                    Err(why) => Err(why),
                                }
                            }
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| this.leave_moved(moved, app, cx));
                }));
            }
            Some(Last::Uninstaller(uninstaller)) => {
                sheet.leaving = true;
                sheet.task = Some(cx.spawn(async move |this, cx| {
                    let started = cx
                        .background_executor()
                        .spawn({
                            let uninstaller = uninstaller.clone();
                            async move { machine.start_uninstaller(&uninstaller) }
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| this.leave_moved(started, uninstaller, cx));
                }));
            }
            Some(Last::Recycle(folder)) => {
                sheet.leaving = true;
                sheet.task = Some(cx.spawn(async move |this, cx| {
                    let started = cx
                        .background_executor()
                        .spawn({
                            let folder = folder.clone();
                            async move { machine.recycle_after_quit(&folder) }
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| this.leave_moved(started, folder, cx));
                }));
            }
            Some(Last::Show(app)) => machine.show(&app),
            Some(Last::NoApp) | None => self.leave_close(window, cx),
        }
        cx.notify();
    }

    /// The move to the Trash ended (on a PC: the uninstaller or the helper that moves the folder was started): the window quits and ends the panes by the one function that does it
    /// (`SettingsEvent::QuitAndEnd`), or the sheet says why it could not and offers to show what it would have taken away, in Finder or in Explorer. `app` is the app, the uninstaller's file or the folder.
    fn leave_moved(&mut self, moved: Result<(), String>, app: PathBuf, cx: &mut Context<Self>) {
        let Some(sheet) = self.leave.sheet.as_mut() else { return };
        sheet.leaving = false;
        sheet.task = None;
        match moved {
            Ok(()) => cx.emit(SettingsEvent::QuitAndEnd),
            Err(why) => {
                sheet.last_failed = Some(why);
                sheet.last = Some(Last::Show(app));
            }
        }
        cx.notify();
    }

    /// The sheet is put away, and the keyboard goes back to the page.
    fn leave_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave.sheet.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// Escape, or a press on the ground round the card: puts the sheet away where it may be put away.
    fn leave_dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave.sheet.as_ref().is_some_and(Sheet::can_close) {
            self.leave_close(window, cx);
        }
    }

    /// Every key while a sheet is open is the sheet's: Escape puts it away, and the page behind hears none of the others. Whether a key was the sheet's.
    pub(super) fn leave_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.leave.sheet.is_none() {
            return false;
        }
        if event.keystroke.key == "escape" {
            self.leave_dismiss(window, cx);
        }
        true
    }

    /// What the window says of an open sheet, for the scripts: which, how far, what each agent has, how each step ended and what became of each agent.
    pub(super) fn leave_describe(&self) -> String {
        let Some(sheet) = self.leave.sheet.as_ref() else { return String::new() };
        // The words of the dump are the names of what the sheet holds, in lower case (`agents`, `asking`, `done`), so that a script and a test read one name for one thing.
        let mut out = format!("  leave sheet: {:?}, {:?}\n", sheet.which, sheet.stage).to_lowercase();
        for has in &sheet.plan {
            out.push_str(&format!("    has {}: {}\n", has.agent.spec().key, parts_of(has).join(", ")));
        }
        for (at, ran) in sheet.ticks.iter().enumerate() {
            let word = format!("{:?}", mark_of(&ran.came)).to_lowercase();
            let came = match &ran.came {
                Came::Failed(why) => format!("{word}: {why}"),
                _ => word,
            };
            out.push_str(&format!("    step {}: {came}\n", at + 1));
        }
        for verdict in &sheet.verdicts {
            let key = verdict.agent.spec().key;
            match &verdict.why {
                None => out.push_str(&format!("    {key}: out\n")),
                Some(why) => out.push_str(&format!("    {key}: not out: {why}\n")),
            }
        }
        if let Some(stays) = &sheet.stays {
            out.push_str(&format!("    stays: {} places\n", stays.len()));
            // A size is said as the card says it, so that a script reads `unknown` where the card does.
            for (at, place) in stays.iter().enumerate() {
                out.push_str(&format!("    stays {}: {}\n", at + 1, stays_line(place)));
            }
        }
        // What the steps after the agents would do, as the card says it under their titles before the press.
        if let (Some(ahead), Stage::Asking) = (&sheet.ahead, sheet.stage) {
            for at in [uninstall::LINK_AT, uninstall::LOGIN_AT, uninstall::SERVER_AT] {
                let lines = ahead_lines(ahead, at);
                if !lines.is_empty() {
                    out.push_str(&format!("    ahead {}: {}\n", at + 1, lines.join("; ")));
                }
            }
        }
        if sheet.stage == Stage::Done && sheet.failed() > 0 {
            out.push_str(&format!("    retry: {} failed\n", sheet.failed()));
        }
        if let Some(why) = &sheet.last_failed {
            out.push_str(&format!("    {} failed: {why}\n", if sheet.on_a_pc { "start" } else { "trash" }));
        }
        // The sentence that opens the card where the system changes it, as the card says it.
        if let Some(lead) = lead_says(sheet.which, sheet.stage, sheet.on_a_pc) {
            out.push_str(&format!("    lead: {lead}\n"));
        }
        match &sheet.last {
            Some(Last::Trash(app)) => out.push_str(&format!("    last: move {} to the Trash\n", app.display())),
            // A sheet that was opened as a PC's reads each place in Explorer's name, where the Mac's reads it in Finder's.
            Some(Last::Show(app)) if sheet.on_a_pc => out.push_str(&format!("    last: show {} in Explorer\n", app.display())),
            Some(Last::Show(app)) => out.push_str(&format!("    last: show {} in Finder\n", app.display())),
            Some(Last::NoApp) => out.push_str("    last: no app\n"),
            Some(Last::Uninstaller(uninstaller)) => out.push_str(&format!("    last: start the uninstaller {}\n", uninstaller.display())),
            Some(Last::Recycle(folder)) => out.push_str(&format!("    last: move {} to the Recycle Bin after quitting\n", folder.display())),
            None => {}
        }
        // The card draws the folder that stays only on a PC (`leave_body`), and the dump says what the card says.
        if let Some(data) = sheet.data.as_deref().filter(|_| sheet.on_a_pc) {
            out.push_str(&format!("    data: {}\n", data.display()));
        }
        // What the card says over its one button and on it, once the steps are done: the same lines that are drawn (`last_says`), so that a script reads which way the button goes.
        if sheet.which == Which::Mac && sheet.stage == Stage::Done {
            let (said, label) = last_says(sheet.last.as_ref(), sheet.last_failed.is_some(), sheet.leaving, sheet.on_a_pc);
            out.push_str(&format!("    over the button: {said}\n    button: {label}\n"));
        }
        out
    }
}

// ---- what is drawn ----------------------------------------------------------------------------------------------------------------

/// The sentence that opens a card where the system changes it: while the sheet reads what is there, when a window that keeps its data apart refuses, and when the sheet of the Mac or of a PC
/// asks before it begins. `None` where the card opens with what its agents say (the sheet of the agents asks in its own words, and `Running` and `Done` say what has happened). The refusal
/// is one sentence that `os_words::system_words` says for the system that the window is on, so a test reads a PC's of it as a PC (`as_a_pc`); the other two are written whole for each system and `pc` chooses.
fn lead_says(which: Which, stage: Stage, pc: bool) -> Option<&'static str> {
    Some(match (which, stage, pc) {
        (Which::Agents, Stage::Reading, _) => tr!("Looking at what your agents have of Cursio's\u{2026}"),
        (Which::Mac, Stage::Reading, true) => tr!("Looking at what Cursio has set up on this PC\u{2026}"),
        (Which::Mac, Stage::Reading, false) => tr!("Looking at what Cursio has set up on this Mac\u{2026}"),
        (_, Stage::Refused, _) => {
            tr!(crate::os_words::system_words(tr_const!("This window keeps its data in a folder of its own, so it leaves the folders of your agents and this Mac as they are. Nothing is taken out here.")))
        }
        (Which::Mac, Stage::Asking, true) => {
            tr!("This takes Cursio out of your agents and off this PC, step by step. It ends the session server and every program in every pane, so save what you are doing first. Your settings and projects stay.")
        }
        (Which::Mac, Stage::Asking, false) => {
            tr!("This takes Cursio out of your agents and off this Mac, step by step. It ends the session server and every program in every pane, so save what you are doing first. Your settings and projects stay.")
        }
        _ => return None,
    })
}

/// What the head of the agents' sheet says when it is done: that Cursio is out of every agent, or out of how many of them while the rest are told below.
fn out_words(out: usize, all: usize) -> String {
    if out == all {
        tr_n!(all, "Cursio is out of {n} agent.", "Cursio is out of all {n} agents.")
    } else {
        tr_n!(all, "Cursio is out of {out} of the {n} agent; the rest are below.", "Cursio is out of {out} of the {n} agents; the rest are below.", out = out)
    }
}

/// What stands over the one button at the foot of the sheet of the Mac or of a PC, and what the button says, from what the button does (`last`), whether the act before it failed (`failed`),
/// whether it is being done now (`leaving`) and which system the sheet speaks for (`pc`). The line says, before the button is pressed, which of its ways this copy has: the app to the Trash,
/// the uninstaller that Setup left, or the folder of an unpacked zip to the Recycle Bin; and what is left to the person where nothing here may move it.
fn last_says(last: Option<&Last>, failed: bool, leaving: bool, pc: bool) -> (String, &'static str) {
    match last {
        Some(Last::Trash(_)) => (
            tr!("Cursio is still open. The button below moves it to the Trash and quits.").to_string(),
            if leaving { tr!("Moving Cursio to the Trash\u{2026}") } else { tr!("Move Cursio to the Trash and quit") },
        ),
        Some(Last::Uninstaller(_)) => (
            tr!("Cursio is still open. It came with Setup, so the button below quits it and starts the uninstaller that Setup left. That asks once more, then takes away the program, its Start menu entry and what Setup added to your PATH.").to_string(),
            if leaving { tr!("Starting the uninstaller\u{2026}") } else { tr!("Quit and start the uninstaller") },
        ),
        Some(Last::Recycle(folder)) => (
            tr_f!(
                "Cursio is still open. It was unpacked from a zip, so the button below quits it and then moves its folder to the Recycle Bin, from where you can put it back: {folder}",
                folder = folder.display().to_string()
            ),
            if leaving { tr!("Quitting Cursio\u{2026}") } else { tr!("Quit and move Cursio to the Recycle Bin") },
        ),
        // After a move that failed the app does stand in Applications: the cause is said above, and what is left is to do it by hand. The same holds for what a PC could not start.
        Some(Last::Show(place)) => {
            let said = match (failed, pc) {
                (true, true) => tr!("Show it in Explorer and take it away from there yourself.").to_string(),
                (true, false) => tr!("Show it in Finder and drag it to the Trash yourself.").to_string(),
                (false, true) => tr_f!(
                    "Cursio runs from {folder}, which holds more than Cursio's own files, so it will not move that folder. Show it in Explorer and delete Cursio's version folders and the files beside them.",
                    folder = place.display().to_string()
                ),
                (false, false) => {
                    let folder = place.parent().map(|folder| folder.display().to_string()).unwrap_or_default();
                    tr_f!("Cursio runs from {folder}, not from Applications, so it cannot move itself to the Trash. Show it in Finder and drag it there.", folder = folder)
                }
            };
            (said, if pc { tr!("Show in Explorer") } else { tr!("Show in Finder") })
        }
        Some(Last::NoApp) | None => {
            let said = if pc {
                tr!("This copy of Cursio does not run from an install, so there is nothing for this button to take away. Delete the folder it runs from by hand.")
            } else {
                tr!("This copy of Cursio is not an app that can be moved to the Trash from here. Delete the folder it runs from by hand.")
            };
            (said.to_string(), tr!("Close"))
        }
    }
}

/// What the button beside the data folder of a PC says. It is not the label of the last button of a copy that cannot be moved from here (`Show in Explorer`), so that two buttons of one
/// sheet never read alike and a person sees which folder each of them shows.
fn data_button() -> &'static str {
    tr!("Show the data folder")
}

/// How a step stands in the list of the sheet (the sheet that brings Cursio in marks its agents the same way).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// Not begun.
    Todo,
    /// Running now.
    Now,
    Done,
    /// There was nothing of Cursio's to take out.
    Nothing,
    /// Left for the person to do.
    Left,
    Failed,
}

fn mark_of(came: &Came) -> Mark {
    match came {
        Came::Done => Mark::Done,
        Came::Nothing => Mark::Nothing,
        Came::Skipped => Mark::Left,
        Came::Failed(_) => Mark::Failed,
    }
}

/// What is said under a step that ended, and in which ink: why it failed, or what was left to the person. A step that had nothing to take out says nothing: its row is fainter, and
/// eight lines of "nothing to take out" under the eight steps of a Mac that has none of Cursio's were the loudest thing on the sheet.
fn told_of(ran: &Ran, theme: &Theme) -> Option<(String, Hsla)> {
    match &ran.came {
        Came::Done | Came::Nothing => None,
        Came::Skipped => ran.lines.last().cloned().map(|line| (line, theme.warn)),
        Came::Failed(why) => Some((why.clone(), theme.danger)),
    }
}

/// What step `at` would do here, as lines under its title before the press: the links of the command that it would take away, a login item that is on, the panes of a server that it would end. Nothing
/// for a step that has nothing to do here, and nothing for the step of the completions (which asks zsh, and is said by its title) or the steps about the agents (the agents below say them).
fn ahead_lines(ahead: &Ahead, at: usize) -> Vec<String> {
    use uninstall::{LINK_AT, LOGIN_AT, Login, SERVER_AT, Server};
    if at == LINK_AT {
        ahead.links.clone()
    } else if at == LOGIN_AT {
        match ahead.login {
            Login::On | Login::WaitingForApproval => vec![tr!("On now").to_string()],
            // A login item that is another install's is not on for this one to take away: the sheet does not say it is on, and the step says after the press that it was left.
            Login::Off | Login::CannotTell | Login::Another | Login::NotHere => Vec::new(),
        }
    } else if at == SERVER_AT {
        match &ahead.server {
            Server::Running { panes } if !ahead.in_a_pane => vec![tr_n!(*panes, "{n} pane", "{n} panes")],
            Server::Running { .. } | Server::NotRunning | Server::Troubled(_) => Vec::new(),
        }
    } else {
        Vec::new()
    }
}

/// What the line of a place that stays says: what it is, where it is and how much it holds, where the place was measured.
fn stays_line(place: &Stays) -> String {
    let what = tr!(place.what);
    match (&place.shown, &place.size) {
        (Some(shown), Some(size)) => format!("{what}: {shown} ({size})"),
        (Some(shown), None) => format!("{what}: {shown}"),
        _ => what.to_string(),
    }
}

impl SettingsView {
    /// A button of a sheet, named for the tests and scripts that press it.
    fn leave_button(
        &self,
        id: &'static str,
        label: &'static str,
        kind: Kind,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        named(
            widgets::button(id, label, kind, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
            || id.to_string(),
        )
        .into_any_element()
    }

    /// The main button of a sheet: filled with the colour of danger, the way a confirm step of an act that cannot be taken back is (`controls::destructive_button`).
    fn leave_main(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        named(
            controls::destructive_button(id, label, true, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
            || id.to_string(),
        )
        .into_any_element()
    }

    /// A step's mark: a round badge, filled by how it ended.
    pub(super) fn leave_badge(&self, mark: Mark) -> Div {
        let theme = self.theme;
        let badge = div().size(px(20.0)).flex_none().flex().items_center().justify_center().shaped(Form::Round);
        match mark {
            Mark::Done => badge.bg(theme.ok).child(glyph(assets::CHECK, controls::ICON_SMALL, theme.on_fill)),
            Mark::Left => badge.bg(theme.waiting).child(glyph(assets::ALERT, controls::ICON_SMALL, theme.on_fill)),
            Mark::Failed => badge.bg(theme.danger).child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.on_fill)),
            Mark::Now => badge.bg(design::primary(&theme).fill),
            Mark::Nothing => badge.tone(&theme, Tone::Sunken).child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text_faint)),
            // A small faint dot, the mark of a step that waits: a sunken disc the size of the others was a black blot in the dark look and a pale one in the light, and said nothing.
            Mark::Todo => badge.child(widgets::dot(theme.text_faint, 6.0)),
        }
    }

    /// The steps of the sheet in the order they run, each with its mark and, once it ended, what came of it.
    fn leave_steps(&self, sheet: &Sheet) -> Div {
        let theme = self.theme;
        let rows: Vec<AnyElement> = uninstall::titles()
            .into_iter()
            .take(sheet.which.steps())
            .enumerate()
            .map(|(at, title)| {
                let (mark, told) = match sheet.ticks.get(at) {
                    Some(_) if sheet.again == Some(at) => (Mark::Now, None),
                    Some(ran) => (mark_of(&ran.came), told_of(ran, &theme)),
                    None if sheet.stage == Stage::Running && at == sheet.ticks.len() => (Mark::Now, None),
                    None => (Mark::Todo, None),
                };
                // Before the press the steps after the agents say what each would do here: a link, a login item that is on, a server with panes. None for a step that has nothing to do.
                let ahead: Vec<String> = match (&sheet.ahead, sheet.stage) {
                    (Some(ahead), Stage::Asking) => ahead_lines(ahead, at),
                    _ => Vec::new(),
                };
                let ink = match mark {
                    Mark::Todo => theme.text_faint,
                    Mark::Now => theme.text,
                    Mark::Done => theme.text_dim,
                    Mark::Nothing => theme.text_faint,
                    Mark::Left => theme.warn,
                    Mark::Failed => theme.danger,
                };
                let words = div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(anatomy::sub(ink).child(SharedString::from(tr!(title))))
                    .children(ahead.into_iter().map(|line| anatomy::sub(theme.text_faint).child(SharedString::from(line))))
                    .children(told.map(|(text, ink)| anatomy::sub(ink).child(SharedString::from(text))));
                named(div().flex().items_start().gap(px(controls::SM)).child(self.leave_badge(mark)).child(words), move || format!("leave-step-{}", at + 1)).into_any_element()
            })
            .collect();
        div().flex().flex_col().gap(px(anatomy::ROW_GAP)).children(rows)
    }

    /// The agents that will change, each with what comes out of it: its name over a line for each part, with the place of it where it has one, a fact of the card.
    fn leave_facts(&self, sheet: &Sheet) -> Vec<AnyElement> {
        let theme = self.theme;
        sheet
            .plan
            .iter()
            .map(|has| {
                let title = welcome::Agent::from(has.agent).title();
                let lines = match sheet.lines.iter().find(|(agent, _)| *agent == has.agent) {
                    Some((_, lines)) => lines.clone(),
                    None => parts_of(has).into_iter().map(str::to_string).collect(),
                };
                let words = div().flex().flex_col().children(lines.into_iter().map(|line| anatomy::sub(theme.text_dim).child(SharedString::from(line))));
                named(anatomy::fact(anatomy::label(&theme, title), words), || format!("leave-agent-{}", has.agent.spec().key)).into_any_element()
            })
            .collect()
    }

    /// What became of each agent, by name: out, or why not. Only the agents that are not out when `only_trouble` is set (the sheet of the Mac says the rest in its steps).
    fn leave_verdicts(&self, sheet: &Sheet, only_trouble: bool) -> Vec<AnyElement> {
        let theme = self.theme;
        sheet
            .verdicts
            .iter()
            .filter(|verdict| !only_trouble || verdict.why.is_some())
            .map(|verdict| {
                let title = welcome::Agent::from(verdict.agent).title();
                let (text, ink) = match &verdict.why {
                    None => (tr!("Cursio is out").to_string(), theme.ok),
                    Some(why) => (tr_f!("not out: {why}", why = without_name(why, title)), theme.danger),
                };
                named(
                    anatomy::fact(anatomy::label(&theme, title), anatomy::sub(ink).child(SharedString::from(text))),
                    || format!("leave-verdict-{}", verdict.agent.spec().key),
                )
                .into_any_element()
            })
            .collect()
    }

    /// What stays on this Mac after the steps, as the command says it: a place to a line, with its size.
    fn leave_stays(&self, stays: &[Stays]) -> Div {
        let theme = self.theme;
        let lines = stays.iter().enumerate().map(|(at, place)| {
            named(anatomy::sub(theme.text_dim).child(SharedString::from(stays_line(place))), move || format!("leave-stays-{}", at + 1)).into_any_element()
        });
        div().flex().flex_col().gap(px(anatomy::ROW_GAP)).child(anatomy::label(&theme, tr!("What stays"))).children(lines)
    }

    /// What stays on a PC beside the settings, said in one line with the whole path: the folder of Cursio's data, and that the projects are not in it. Its button shows the folder in Explorer,
    /// for a person who wants to take it away by hand (nothing here does).
    fn leave_data(&self, data: &Path, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let folder = data.to_path_buf();
        let said = tr_f!("Cursio keeps its data in {folder}. Your projects stay where they are.", folder = folder.display().to_string());
        let show = self.leave_button("leave-show-data", data_button(), Kind::Quiet, cx, move |this, _, _| this.leave.machine().show(&folder));
        div().flex().flex_col().items_start().gap(px(controls::SM)).child(anatomy::sub(theme.text_dim).child(SharedString::from(said))).child(show)
    }

    /// The card of the sheet: its head, what it says and shows, and its foot.
    fn leave_body(&self, sheet: &Sheet, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let agents = sheet.which == Which::Agents;
        let pc = sheet.on_a_pc;
        let say = |ink: Hsla, text: &str| anatomy::sub(ink).child(SharedString::from(text.to_string()));
        let mut subs: Vec<Div> = Vec::new();
        let mut middle: Vec<AnyElement> = Vec::new();
        let mut buttons: Vec<AnyElement> = Vec::new();
        let close = |this: &Self, label: &'static str, cx: &mut Context<Self>| this.leave_button("leave-close", label, Kind::Secondary, cx, |this, window, cx| this.leave_close(window, cx));
        match sheet.stage {
            Stage::Reading => {
                subs.extend(lead_says(sheet.which, sheet.stage, pc).map(|words| say(theme.text_dim, words)));
                buttons.push(self.leave_button("leave-cancel", tr!("Cancel"), Kind::Quiet, cx, |this, window, cx| this.leave_close(window, cx)));
            }
            Stage::Refused => {
                subs.extend(lead_says(sheet.which, sheet.stage, pc).map(|words| say(theme.text_dim, words)));
                buttons.push(close(self, tr!("Close"), cx));
            }
            Stage::Asking => {
                let nothing = sheet.plan.is_empty();
                if agents {
                    subs.push(if nothing {
                        say(theme.text_dim, tr!("None of your agents has anything of Cursio's."))
                    } else {
                        say(theme.text_dim, tr!("Each agent below has something of Cursio's. It comes out of each of them; what is your own in their folders stays."))
                    });
                } else {
                    subs.extend(lead_says(sheet.which, sheet.stage, pc).map(|words| say(theme.text_dim, words)));
                    middle.push(self.leave_steps(sheet).into_any_element());
                    // The line over the agents stands over them, after the steps: in the head it would be read over the steps.
                    middle.push(if nothing { say(theme.text_dim, tr!("None of your agents has anything of Cursio's.")) } else { say(theme.text_dim, tr!("These agents change:")) }.into_any_element());
                }
                middle.extend(self.leave_facts(sheet));
                // What remains is said before the press, from the places as they are now: the places that the steps leave alone, with what each holds.
                if let Some(stays) = &sheet.stays {
                    middle.push(self.leave_stays(stays).into_any_element());
                }
                if agents && nothing {
                    buttons.push(close(self, tr!("Close"), cx));
                } else {
                    buttons.push(self.leave_button("leave-cancel", tr!("Cancel"), Kind::Quiet, cx, |this, window, cx| this.leave_close(window, cx)));
                    let go = if agents { tr!("Take Cursio out") } else { tr!("Remove Cursio") };
                    // What the agents' sheet takes out is put back from each agent's page (Set up), so its button is the plain main one; the Mac's ends the panes and cannot be undone, so it is red.
                    buttons.push(if agents {
                        self.leave_button("leave-go", go, Kind::Primary, cx, |this, _, cx| this.leave_start(cx))
                    } else {
                        self.leave_main("leave-go", go, cx, |this, _, cx| this.leave_start(cx))
                    });
                }
            }
            Stage::Running => {
                subs.push(say(theme.text_dim, if agents { tr!("Taking Cursio out\u{2026}") } else { tr!("Removing Cursio\u{2026}") }));
                middle.push(self.leave_steps(sheet).into_any_element());
            }
            Stage::Done if agents => {
                let out = sheet.verdicts.iter().filter(|verdict| verdict.why.is_none()).count();
                let all = sheet.verdicts.len();
                subs.push(say(if out == all { theme.ok } else { theme.danger }, &out_words(out, all)));
                middle.extend(self.leave_verdicts(sheet, false));
                buttons.push(close(self, tr!("Done"), cx));
                // A step that could not be done is tried again alone: the ones that were done are not run twice.
                if sheet.failed() > 0 {
                    buttons.push(self.leave_button("leave-retry", tr!("Try again"), Kind::Primary, cx, |this, _, cx| this.leave_retry(cx)));
                }
            }
            Stage::Done => {
                let failed = sheet.failed();
                subs.push(if failed == 0 {
                    say(theme.ok, tr!("Every step is done."))
                } else {
                    say(theme.danger, &tr_n!(failed, "{n} step could not be done.", "{n} steps could not be done."))
                });
                // What the one button at the foot does, and why it is no longer the move after a move that failed, is said in the head: under the list of what stays, which is long, it was
                // out of sight, and the button changed its words with no reason to be seen.
                if let Some(why) = &sheet.last_failed {
                    let said = if pc { tr_f!("Cursio could not be taken away: {why}", why = why) } else { tr_f!("Cursio could not be moved to the Trash: {why}", why = why) };
                    subs.push(say(theme.danger, &said));
                }
                // The line over the one button and the button's words come from one place (`last_says`), so that what a test reads in the dump is what the card says. The line says, before the
                // button is pressed, which of its ways this copy has.
                let (said, label) = last_says(sheet.last.as_ref(), sheet.last_failed.is_some(), sheet.leaving, pc);
                subs.push(say(theme.text_dim, &said));
                match &sheet.last {
                    Some(Last::Trash(_) | Last::Uninstaller(_) | Last::Recycle(_)) => {
                        buttons.push(self.leave_main("leave-finish", label, cx, |this, window, cx| this.leave_finish(window, cx)));
                    }
                    Some(Last::Show(_)) => {
                        buttons.push(self.leave_button("leave-finish", label, Kind::Secondary, cx, |this, window, cx| this.leave_finish(window, cx)));
                    }
                    Some(Last::NoApp) | None => buttons.push(close(self, label, cx)),
                }
                if sheet.failed() > 0 {
                    buttons.insert(0, self.leave_button("leave-retry", tr!("Try again"), Kind::Secondary, cx, |this, _, cx| this.leave_retry(cx)));
                }
                // On a PC the data folder is said first: it is what a person who is leaving wants to know, and under the eight steps it was out of sight in the least window while the button was not.
                if let Some(data) = sheet.data.as_deref().filter(|_| pc) {
                    middle.push(self.leave_data(data, cx).into_any_element());
                }
                middle.push(self.leave_steps(sheet).into_any_element());
                middle.extend(self.leave_verdicts(sheet, true));
                if let Some(stays) = &sheet.stays {
                    middle.push(self.leave_stays(stays).into_any_element());
                }
            }
        }
        // The head and the foot keep their places and the middle scrolls: in the least window the settings are made at (`MIN_HEIGHT`) the steps, the agents and the places that stay
        // are taller than the card, and a foot that is cut off is a button nobody can press.
        anatomy::sheet_frame(&theme)
            .min_h_0()
            .gap(px(controls::MD))
            .p(px(anatomy::SHEET_PAD))
            .child(anatomy::head(&theme, sheet.which.title(), subs).flex_none())
            .children((!middle.is_empty()).then(|| {
                named(
                    div().id("leave-scroll").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(anatomy::GAP)).children(middle),
                    || "leave-scroll".to_string(),
                )
            }))
            .children((!buttons.is_empty()).then(|| anatomy::foot(buttons).flex_none()))
    }

    /// The open sheet over the whole window, on the scrim that takes the press and the keyboard: the card, which the keys of the window do not reach (`leave_key`).
    pub(super) fn leave_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.leave.sheet.as_ref()?;
        let theme = self.theme;
        let body = self.leave_body(sheet, cx);
        Some(
            named(
                div()
                    .id("leave-sheet")
                    // The sheet holds Tab (`focus_trap`): its stops go round, and the stops of the page behind it, which nobody can see, are never reached.
                    .focus_trap("leave-trap", &sheet.focus)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .flex()
                    .justify_center()
                    .items_center()
                    .bg(theme.scrim)
                    // A press beside the card puts it away where it may be (not while a step runs). `prevent_default`: the root of the sheet tracks a focus handle (`focus_trap`), and GPUI
                    // gives the focus to such an element after its listeners have run, so the keyboard that `leave_close` puts back into the page would go into the handle of the sheet that
                    // is gone (the question of a task says the same). The press goes no further: the window under the sheet takes the keyboard back at every press.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.leave_dismiss(window, cx);
                        }),
                    )
                    .child(widgets::arrive(
                        div()
                            .w(px(SHEET_WIDTH))
                            .max_w(gpui_kit::relative(0.94))
                            .max_h(gpui_kit::relative(0.94))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .child(body),
                        "leave-card",
                    )),
                || "leave-sheet".to_string(),
            )
            .into_any_element(),
        )
    }
}
