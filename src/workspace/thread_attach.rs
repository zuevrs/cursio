//! A Thread that has no project goes on in a project that is there already (`Continue in project…` of its tab's menu).
//!
//! A person who has been talking to an agent in a Thread of no project (its folder is the private one that the window made for it, `thread_scratch`) picks a project from the list, and the
//! conversation goes on there: the agent is in the project's folder, has what was said, and works on what the person writes next in the project. Nothing is sent by itself, no file is moved
//! or copied (what the agent wrote before stays where it wrote it, and the rows that name those files go on naming them), and the folder of the Thread is never the place that is chosen.
//!
//! The same session goes on in another folder only where the agent's card says that it does (`SessionFacts::in_another_folder`). The agent that does not is told so before anything is
//! changed. Where it does, the new program is made and begun apart from the pane (`make_pane_terminal`), in the folder that was chosen, asked for the session of the Thread, and the Thread
//! is not touched while it comes up. Only when it has said that it is up, in that session, in that folder, and has told what was said before, the new program takes the place of the old one
//! in the pane (`commit`): the old one is the Thread until that moment, and goes on being it where anything fails (`Refusal`).
//!
//! What stands at the top is arithmetic with its own tests: what a Thread has to be like (`Standing`), what the folder that was chosen has to be like (`Looked`), what the new program has
//! to say (`proof`), and the words of each refusal. The window's part is `impl Workspace` under it.

use super::*;
use crate::chat;
use crate::thread_scratch as scratch;
use crate::vendors::session_facts::InAnotherFolder;
use crate::vendors::session_picks::Kind;
use std::sync::atomic::{AtomicU64, Ordering};

/// How long the program that goes on in the project is waited for before the Thread is left as it was: as a switch of agent waits for its first message (`handoff::UP_WITHIN`).
const UP_WITHIN: Duration = Duration::from_secs(90);

/// How often the new program is looked at while it comes up: a look is a few reads of memory, and it is made only while a move is under way.
const LOOK: Duration = Duration::from_millis(50);

/// Which move it is, so that a late answer of an earlier one is not taken for this one's.
static ATTEMPTS: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
thread_local! {
    /// How many looks this thread's window has made at a program that comes up, so that a test says that none is made once a move is over.
    pub(super) static LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Why a Thread does not go on in a project. Each of these is said in words (`Refusal::words`) and leaves the Thread as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// The Thread runs on another Computer: a project of this one is no place for it.
    OtherComputer,
    /// It is in a project already: `Move to project…` is for grouping.
    HasProject,
    /// Nothing was said in it yet: a Thread in the project is what is wanted.
    NothingSaid,
    /// The program of the Thread ended.
    Ended,
    /// The agent is not up, so what it would go on from is not known.
    NotUp,
    /// The agent has not said which conversation this is.
    NoSession,
    /// The agent's card says that it files a conversation under the folder it began in.
    FiledByFolder,
    /// Nothing says that the agent can go on in another folder: it was not checked, or no card knows it.
    NotChecked,
    /// A turn is going on.
    AtWork,
    /// The agent waits for an answer.
    Asking,
    /// Messages wait for the agent, or options wait to be asked for.
    Waiting,
    /// The pane is being switched to another form or agent.
    Changing,
    /// Something changed while the project was being chosen or the new program came up.
    Changed,
    /// The folder that was chosen is not there any more.
    TargetGone,
    /// What was chosen is not a folder.
    NotAFolder,
    /// The Thread works in that folder already.
    SameFolder,
    /// The folder is one of the private folders of Threads of no project.
    ScratchTarget,
    /// The program did not open the conversation (it ended, or has no way back to it).
    NotOpened,
    /// Session identifiers are local to the account that owns them.
    OtherAccount,
    /// The program began another conversation than the Thread's.
    OtherSession,
    /// The program is in another folder than the one that was asked for.
    OtherFolder,
    /// The program opened the conversation and did not tell what was said in it.
    NotShown,
    /// The program did not come up in time.
    TooSlow,
    /// The link to the program broke.
    LostLink,
    /// The Thread was begun by a return to an agent that it had, which holds its rows apart: they are not told again, so they cannot be told in another folder.
    WentBack,
}

impl Refusal {
    /// The words that say it, for the Thread of the agent `agent` and the project `project` (as the list calls it).
    pub(super) fn words(self, agent: &str, project: &str) -> String {
        match self {
            Refusal::OtherComputer => tr!("A Thread on another computer cannot go on in a project of this one").to_string(),
            Refusal::HasProject => tr!("This Thread is in a project already").to_string(),
            Refusal::NothingSaid => tr!("Nothing was said in this Thread yet: begin a Thread in the project instead").to_string(),
            Refusal::Ended => tr!("This Thread has ended: resume it first, then choose a project").to_string(),
            Refusal::NotUp => tr!("The agent is not up yet: choose a project when it is").to_string(),
            Refusal::NoSession => tr_f!("{agent} has not said which session this Thread is, so it cannot go on in a project: nothing was changed", agent = agent),
            Refusal::FiledByFolder => tr_f!("{agent} keeps a session with the folder it began in, so this Thread cannot go on in a project: nothing was changed", agent = agent),
            Refusal::NotChecked => tr_f!("Cursio has not checked that {agent} can go on in another folder: nothing was changed", agent = agent),
            Refusal::AtWork => tr!("Stop the agent first, then choose a project").to_string(),
            Refusal::Asking => tr!("Answer the agent first, then choose a project").to_string(),
            Refusal::Waiting => tr!("Messages wait for the agent: let them go first, then choose a project").to_string(),
            Refusal::Changing => tr!("The Thread is changing: choose a project in a moment").to_string(),
            Refusal::Changed => tr!("The Thread changed while the project was opened: nothing was moved").to_string(),
            Refusal::TargetGone => tr_f!("{shown} is not there any more.", shown = project),
            Refusal::NotAFolder => tr_f!("{project} is not a folder", project = project),
            Refusal::SameFolder => tr!("This Thread works in that folder already").to_string(),
            Refusal::ScratchTarget => tr!("That folder belongs to a Thread of no project: choose a project").to_string(),
            Refusal::NotOpened => tr_f!("{agent} did not open the session in {project}: the Thread stays where it was", agent = agent, project = project),
            Refusal::OtherAccount => tr!("It is on another account now").to_string(),
            Refusal::OtherSession => tr_f!("{agent} began another session in {project}: the Thread stays where it was", agent = agent, project = project),
            Refusal::OtherFolder => tr_f!("{agent} started in another folder than {project}: the Thread stays where it was", agent = agent, project = project),
            Refusal::NotShown => tr_f!("{agent} did not show what was said before in {project}: the Thread stays where it was", agent = agent, project = project),
            Refusal::TooSlow => tr_f!("{agent} did not come up in {project} in time: the Thread stays where it was", agent = agent, project = project),
            Refusal::LostLink => tr!("The link to the agent broke: the Thread stays where it was").to_string(),
            Refusal::WentBack => tr!("This Thread went back to an earlier agent, which keeps its rows apart: it cannot go on in a project").to_string(),
        }
    }
}

/// What the window reads of a Thread to say whether it can go on in a project. It is read once to begin, and again at every look while the move is under way and once more where the new
/// program takes the place of the old one (`still`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    pub pane: PaneId,
    pub tab: u64,
    /// The name the agent gives itself, for the words of a refusal.
    pub who: String,
    pub account: Option<String>,
    /// The window is this Mac's.
    pub here: bool,
    /// The folder of the Thread is one that was made for it and is no project.
    pub projectless: bool,
    /// Something was said in it.
    pub said: bool,
    /// The program of the Thread ended.
    pub ended: bool,
    /// The agent is up (or asleep and wakes at the next message), and says its session.
    pub up: bool,
    pub session: Option<String>,
    /// The folder the agent works in, as it said it.
    pub folder: Option<PathBuf>,
    /// What the agent's card says of a session in another folder; none where no card knows the agent.
    pub way: Option<InAnotherFolder>,
    /// The line that began the Thread, as it was typed, keeps its rows apart (`--held`); the line kept for later starts cannot say it (`keeps_rows_apart`).
    pub held_apart: bool,
    pub at_work: bool,
    pub asking: bool,
    /// Messages wait, in the agent's queue or the field's strip, or options are being asked for.
    pub waiting: bool,
    /// The pane is on its way to another form or agent.
    pub changing: bool,
    /// How many rows the conversation has, and how many of them are messages of the person's.
    pub rows: usize,
    pub users: usize,
}

/// What a Thread was like when its move began: any change of it is a reason not to go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    pub pane: PaneId,
    pub tab: u64,
    pub session: String,
    pub account: Option<String>,
    pub folder: PathBuf,
    pub rows: usize,
    pub users: usize,
}

/// What the card of the Thread's agent says of a session in another folder. The agent is the one that the command named, as the view of the session has it (`Said::agent`); the name that the
/// Thread shows is read only where nothing was said yet. A Thread whose entry the person called by a name of their own is the same agent, and is judged as its card says.
pub(super) fn folder_way_of(log: &chat::ChatLog) -> Option<InAnotherFolder> {
    crate::vendors::by_key(&log.said_now().agent).map(|card| card.spec().session.in_another_folder)
}

/// Codex is the agent whose sessions can follow a Thread to a project. A managed run
/// can use the default login (empty name), distinct from an unmanaged command.
fn watched_account(log: &chat::ChatLog) -> Option<String> {
    (log.watches_accounts() && log.said_now().agent == "codex").then(|| log.account_told().unwrap_or_default().to_owned())
}

impl Standing {
    /// Whether the Thread can go on in a project, or why not. The order is the order of what a person can mend: where it is, whether the agent can, and last what the Thread is doing.
    pub(super) fn judge(&self) -> Result<Stamp, Refusal> {
        if !self.here {
            return Err(Refusal::OtherComputer);
        }
        if !self.projectless {
            return Err(Refusal::HasProject);
        }
        if self.ended {
            return Err(Refusal::Ended);
        }
        if !self.said {
            return Err(Refusal::NothingSaid);
        }
        match self.way {
            Some(InAnotherFolder::Follows) => {}
            Some(InAnotherFolder::FiledByFolder) => return Err(Refusal::FiledByFolder),
            Some(InAnotherFolder::Unchecked) | None => return Err(Refusal::NotChecked),
        }
        if self.held_apart {
            return Err(Refusal::WentBack);
        }
        if !self.up {
            return Err(Refusal::NotUp);
        }
        let (Some(session), Some(folder)) = (self.session.clone(), self.folder.clone()) else { return Err(Refusal::NoSession) };
        if self.asking {
            return Err(Refusal::Asking);
        }
        if self.at_work {
            return Err(Refusal::AtWork);
        }
        if self.waiting {
            return Err(Refusal::Waiting);
        }
        if self.changing {
            return Err(Refusal::Changing);
        }
        Ok(Stamp { pane: self.pane, tab: self.tab, account: self.account.clone(), session, folder, rows: self.rows, users: self.users })
    }

    /// Whether the Thread is still what `stamp` says: the same pane in the same tab, in the same session and folder, with the same rows, and nothing that would keep it from going.
    pub(super) fn still(&self, stamp: &Stamp) -> Result<(), Refusal> {
        if self.pane != stamp.pane || self.tab != stamp.tab {
            return Err(Refusal::Changed);
        }
        if self.judge()? == *stamp { Ok(()) } else { Err(Refusal::Changed) }
    }
}

/// What a look at the folder that was chosen found. It is made off the window's thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Looked {
    Gone,
    NotAFolder,
    /// A folder, as the disk spells it, whether it is the one the Thread works in and whether it is one of the folders made for Threads of no project.
    Folder { place: PathBuf, same: bool, scratch: bool },
}

/// Looks at the folder `picked` for a Thread that works in `from`, where the folders of the Threads of no project are under `scratch_root`. A pick that is no whole path is no folder that anyone chose: the
/// system reads it as a place of this program (the folder it is in; on Windows also the folder it has on a drive (`C:`) and the root of its drive (`\`)), so it is turned away before the disk is asked.
pub(super) fn look_at_target(picked: &Path, from: &Path, scratch_root: &Path) -> Looked {
    if !picked.is_absolute() {
        return Looked::NotAFolder;
    }
    let Ok(place) = crate::os_fs::canonical(picked) else { return Looked::Gone };
    if !place.is_dir() {
        return Looked::NotAFolder;
    }
    let same = crate::os_fs::canonical(from).is_ok_and(|from| from == place) || projects::same_folder(from, &place);
    let scratch = crate::os_fs::canonical(scratch_root).map_or_else(|_| place.starts_with(scratch_root), |root| place.starts_with(root));
    Looked::Folder { place, same, scratch }
}

/// The folder the Thread goes on in, or why none: a folder that is there, that is not the one it works in and that is no folder of a Thread of no project.
pub(super) fn target_of(looked: Looked) -> Result<PathBuf, Refusal> {
    match looked {
        Looked::Gone => Err(Refusal::TargetGone),
        Looked::NotAFolder => Err(Refusal::NotAFolder),
        Looked::Folder { same: true, .. } => Err(Refusal::SameFolder),
        Looked::Folder { scratch: true, .. } => Err(Refusal::ScratchTarget),
        Looked::Folder { place, .. } => Ok(place),
    }
}

/// What the new program has told, as a look at it reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Told {
    pub lost: bool,
    pub over: bool,
    pub ready: bool,
    pub other_account: bool,
    pub session: Option<String>,
    pub folder: Option<String>,
    /// How many messages of the person's it told as said before.
    pub users: usize,
}

/// What a look at the new program decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Proof {
    /// It is not up yet.
    Wait,
    /// It is up in the session and tells what was said, in a folder that is to be compared with the one that was chosen: that is asked of the disk (the folder the program said, as it said it).
    Look(String),
    /// It is up in the session that was asked for, in the folder that was chosen, and tells what was said: the Thread can go on in it.
    Done,
    /// It is not the conversation in the folder: the Thread stays as it was.
    Refuse(Refusal),
}

/// What the new program has to say before it takes the place of the old one. Only a program that is up in the session that was asked for, in the folder that was chosen, and has told what was said
/// before proves it: the pane having moved, the folder's name being the one chosen or the session having been resumed do not (a program may be asked for a session and begin another one, or be
/// started in a folder that is not the one it works in). `same` is the answer of the disk about the folder that the program said when its spelling is not the chosen one, once asked.
pub(super) fn proof(asked: &str, place: &Path, stamp_users: usize, told: &Told, same: Option<bool>, waited: Duration) -> Proof {
    if told.lost {
        return Proof::Refuse(Refusal::LostLink);
    }
    if told.over {
        return Proof::Refuse(Refusal::NotOpened);
    }
    if !told.ready {
        return if waited >= UP_WITHIN { Proof::Refuse(Refusal::TooSlow) } else { Proof::Wait };
    }
    if told.other_account {
        return Proof::Refuse(Refusal::OtherAccount);
    }
    if told.session.as_deref() != Some(asked) {
        return Proof::Refuse(Refusal::OtherSession);
    }
    let Some(folder) = told.folder.as_deref().filter(|folder| !folder.is_empty()) else { return Proof::Refuse(Refusal::OtherFolder) };
    if Path::new(folder) != place {
        // A folder that the program says on a share or a device that was not chosen is not asked of the disk: to read it is to go to the network (`os_fs::is_far_from`), and it is no place that was chosen.
        if crate::os_fs::is_far_from(Path::new(folder), Some(place)) {
            return Proof::Refuse(Refusal::OtherFolder);
        }
        match same {
            None => return Proof::Look(folder.to_string()),
            Some(false) => return Proof::Refuse(Refusal::OtherFolder),
            Some(true) => {}
        }
    }
    if told.users < stamp_users {
        return Proof::Refuse(Refusal::NotShown);
    }
    Proof::Done
}

/// The line that asks the agent to go on in the session `session`, from the line the Thread was begun with: its name stays, and the words that were true of the folder it was begun in do not (`--tools`
/// is what the settings say for the folder that is chosen, as for any new Thread there; `--side` is an option that was asked at that start; `--unspoken` says nothing was said in a session). None where
/// the line has no place for the session, or no agent to name.
pub(super) fn line_for_project(chat_command: Option<&str>, who: &str, session: &str) -> Option<String> {
    // What an earlier start asked of the session or gave the Thread (`--resume`, `--fork`, `--add-dir`, a warm adapter) is no part of what the Thread IS (`fresh_chat_command`).
    let fresh = match chat_command {
        Some(line) => Some(crate::agents::fresh_chat_command(line)?),
        None => None,
    };
    let resumed = super::carry_on::resume_in_place_line(fresh.as_deref(), who, Some(session))?;
    let at = resumed.find(" -- ")?;
    let mut head = resumed[..at].to_string();
    for (flag, takes_word) in [(" --tools ", true), (" --side ", true), (" --unspoken", false)] {
        while let Some(pos) = head.find(flag) {
            let after = pos + flag.len();
            let end = if takes_word { head[after..].find(' ').map_or(head.len(), |space| after + space) } else { after };
            // A flag that only looks like one (`--unspoken-later`) is left where it stands.
            if !takes_word && !head[after..].is_empty() && !head[after..].starts_with(' ') {
                break;
            }
            head.replace_range(pos..end, "");
        }
    }
    Some(format!("{head}{}", &resumed[at..]))
}

/// Whether the line that BEGAN a Thread keeps its rows apart: it was begun by a return to an agent the Thread had (`return_trip::line_back`), and the window holds every row of the session that the
/// agent goes back to. Ask it of the line as it was typed (`Terminal::initial_command`) and never of the one kept for later starts (`Terminal::chat_command`): that one has the hold taken out
/// (`fresh_chat_command`), so that no new start is given it, and it says nothing of how this Thread began. Only the words before the first ` -- ` are Cursio's; those after it are the agent's.
pub(super) fn keeps_rows_apart(begun_with: Option<&str>) -> bool {
    begun_with.is_some_and(|line| line.split(" -- ").next().is_some_and(|head| head.split_whitespace().any(|word| word == "--held")))
}

/// What a pane keeps while a move is under way for it.
pub(super) struct Attaching {
    /// Which move it is.
    pub token: u64,
    /// The program that is coming up in it, once it is made, with the number the server knows it by: it is no pane of the window, and the old one is the Thread, until it takes its place.
    pub candidate: Option<(PaneId, Entity<Terminal>)>,
    /// The project that was picked for it, as the page gave it: a pick of the same one again is the move that is under way, and a pick of another takes its place.
    pub picked: PathBuf,
}

/// The new program, made and begun apart from the panes of the window.
#[derive(Clone)]
struct Prepared {
    id: PaneId,
    terminal: Entity<Terminal>,
    place: PathBuf,
    /// What the project is called in the words of a refusal.
    shown: String,
}

/// What one look at the move decides.
enum Step {
    Wait,
    /// The folder the program said is asked of the disk before the next look.
    Look(String),
    Over,
}

impl Workspace {
    /// What the window reads of the Thread in the tab `tab`: None where the tab is gone or holds no Thread.
    pub(super) fn thread_standing(&self, tab: u64, cx: &gpui_kit::App) -> Option<Standing> {
        let found = self.tabs.iter().find(|candidate| candidate.id == tab)?;
        let pane = found.focused;
        let held = self.panes.get(&pane)?;
        if held.page {
            return None;
        }
        let terminal = held.terminal.read(cx);
        let log = terminal.chat()?;
        let way = folder_way_of(log);
        let strip = held.chat.as_ref().is_some_and(|chat| !chat.read(cx).held_words().is_empty());
        Some(Standing {
            pane,
            tab,
            who: log.who.clone(),
            account: watched_account(log),
            here: self.machine.is_none(),
            projectless: self.scratch_folder_of_tab(found, cx).is_some(),
            said: super::agent_switch::said_something(log),
            ended: log.over,
            up: (log.ready || log.asleep) && !log.over && !terminal.lost && !terminal.reconnecting,
            session: log.session.clone().filter(|session| !session.trim().is_empty()),
            folder: self.folder_of_pane(pane, cx),
            way,
            held_apart: keeps_rows_apart(terminal.initial_command()),
            at_work: log.working.is_some(),
            asking: log.asked().is_some(),
            waiting: log.items.queued_users() > 0 || strip || terminal.picks_wait || terminal.pointer_waits,
            changing: held.switching.is_some() || held.given_up.is_some(),
            rows: log.items.len(),
            users: log.items.iter().filter(|item| matches!(item, chat::Item::User { queued: false, .. })).count(),
        })
    }

    /// Whether the menu of the tab `tab` offers `Continue in project…`: a Thread of this Mac that has no project and has been spoken in. What it can be done with is told when the line is chosen, in
    /// words, and not by the line being missing.
    pub(super) fn can_continue_in_a_project(&self, tab: u64, cx: &gpui_kit::App) -> bool {
        self.thread_standing(tab, cx).is_some_and(|standing| standing.here && standing.projectless && standing.said && !standing.ended)
    }

    /// `Continue in project…` was chosen for the tab `tab` (its menu, or the palette's line): the Thread is judged, and a Thread that cannot go on says why in words, before anything opens or is
    /// changed. A Thread that can is shown the projects it could go on in, also while a move is under way for it: a person who picked the wrong project meanwhile has this page to say so, and
    /// the pick that comes last is the move (`continue_in_project`).
    pub(super) fn begin_continue_in_project(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(standing) = self.thread_standing(tab, cx) else { return };
        if let Err(why) = standing.judge() {
            self.say_why(standing.pane, why.words(&standing.who, ""), true, cx);
            return;
        }
        self.open_continue_page(tab, window, cx);
    }

    /// The page of the projects the Thread of `tab` could go on in: the list of the projects of this Mac that `Go to a project` shows, whose rows continue the Thread and open no tab.
    fn open_continue_page(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let home = crate::procinfo::home();
        let scratch_root = scratch::root();
        let entries: Vec<Entry> = self
            .known_projects()
            .iter()
            .filter(|root| !root.starts_with(&scratch_root))
            .map(|root| Entry::continue_in_project(tab, root, &self.config.project_label(root), home.as_deref()))
            .collect();
        let theme = self.theme;
        let words = tr_f!("Continue {tab} in a project", tab = self.tab_named(tab, cx));
        let nothing = tr!("No project yet").to_string();
        let palette = cx.new(|cx| {
            let mut page = Palette::continue_in_project(entries, nothing, theme, window, cx);
            page.say_placeholder(words, window, cx);
            page
        });
        self.show_palette(palette, window, cx);
    }

    /// A project was picked for the Thread of `tab`: it goes on in `picked`. The Thread is judged again (a page that stood open while the Thread did something is no reason to move it), the
    /// folder is looked at off the window's thread, and the program that goes on is begun apart and waited for. Nothing of the Thread is touched until it has proved itself (`commit`).
    pub(super) fn continue_in_project(&mut self, tab: u64, picked: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(standing) = self.thread_standing(tab, cx) else { return };
        let (pane, who) = (standing.pane, standing.who.clone());
        let shown = projects::shown(&picked, crate::procinfo::home().as_deref());
        let stamp = match standing.judge() {
            Ok(stamp) => stamp,
            Err(why) => {
                self.say_why(pane, why.words(&who, &shown), true, cx);
                return;
            }
        };
        // The project that is opening is the one that was picked again: it is no second move, and nothing is begun.
        if self.panes.get(&pane).and_then(|held| held.attaching.as_ref()).is_some_and(|under_way| under_way.picked == picked) {
            self.say_opening(pane, &shown, cx);
            return;
        }
        // Another project was picked while the program for the first comes up: a Thread goes on in one project, and the person's last word is the one they mean. The first move is given up
        // and its program is ended; the one that is waited for from here on is this pick's, and the old Thread is the Thread until that one has proved itself (a late word of the first
        // program finds its move gone, `attempt_is`).
        if let Some(under_way) = self.panes.get_mut(&pane).and_then(|held| held.attaching.take())
            && let Some((_, candidate)) = under_way.candidate
        {
            candidate.update(cx, |terminal, _| terminal.close());
        }
        let token = ATTEMPTS.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some(held) = self.panes.get_mut(&pane) {
            held.attaching = Some(Attaching { token, candidate: None, picked: picked.clone() });
        }
        self.say_opening(pane, &shown, cx);
        let from = stamp.folder.clone();
        let looking = picked.clone();
        let account = stamp.account.clone().map(|name| (crate::accounts::accounts_dir(), name));
        cx.spawn_in(window, async move |this, cx| {
            let scratch_root = scratch::root();
            let looked = cx.background_executor().spawn(async move {
                let place = target_of(look_at_target(&looking, &from, &scratch_root))?;
                // Check the actual project binding before passing even a session id to the new program.
                let mut selected = None;
                if let Some((base, name)) = account {
                    let same = if name.is_empty() {
                        crate::accounts::codex_profile_matches(&base, Some(&place), None)
                    } else {
                        selected = crate::accounts::active_env_for_in(&base, crate::sessions::Product::Codex, Some(&place), 0).map(|(_, dir)| dir);
                        selected.as_deref().is_some_and(|dir| crate::vendors::session_actions::Said::account_name(dir) == name)
                    };
                    if !same {
                        return Err(Refusal::OtherAccount);
                    }
                }
                Ok((place, selected))
            }).await;
            let prepared = this.update(cx, |this, cx| this.prepare_continuation(pane, token, &stamp, looked, &shown, cx));
            let prepared = match prepared {
                Ok(Ok(prepared)) => prepared,
                Ok(Err(why)) => {
                    this.update(cx, |this, cx| this.give_up_continuation(pane, token, None, &shown, why, cx)).ok();
                    return;
                }
                Err(_) => return,
            };
            let began = crate::widgets::now();
            let mut same: Option<bool> = None;
            loop {
                let step = this.update_in(cx, |this, window, cx| this.look_at_continuation(pane, token, &stamp, &prepared, same, crate::widgets::now().saturating_duration_since(began), window, cx));
                match step {
                    Ok(Step::Wait) => cx.background_executor().timer(LOOK).await,
                    Ok(Step::Look(told)) => {
                        let place = prepared.place.clone();
                        same = Some(cx.background_executor().spawn(async move { same_place(&told, &place) }).await);
                    }
                    Ok(Step::Over) => return,
                    // The window is gone: the program that was begun for it is ended, so that no conversation is left running with nothing to show it.
                    Err(_) => {
                        prepared.terminal.update(cx, |terminal, _| terminal.close());
                        return;
                    }
                }
            }
        })
        .detach();
    }

    /// What the pane says while the program for the project comes up: words that only tell, with no mark (a tick would say that it was done). They stay for as long as the move can go on and not for the
    /// few seconds of a word of this kind: a program that is slow to open the session is waited for up to `UP_WITHIN`, and the person who looks at the Thread meanwhile has to see that it is on its way, and
    /// to which project. They go with the move, whichever way it ends: the Thread that takes the place of the old one is a pane of its own, and where the move is given up the words that say why take their place.
    fn say_opening(&mut self, pane: PaneId, project: &str, cx: &mut Context<Self>) {
        let words = tr_f!("Opening this Thread in {project}\u{2026}", project = project);
        self.say_note(pane, words, false, UP_WITHIN + TROUBLED, true, cx);
        if let Some(note) = self.panes.get_mut(&pane).and_then(|held| held.note.as_mut()) {
            note.plain = true;
        }
    }

    /// Makes the new program, in the folder that was chosen and asked for the session of the Thread, apart from the panes of the window.
    fn prepare_continuation(&mut self, pane: PaneId, token: u64, stamp: &Stamp, looked: Result<(PathBuf, Option<PathBuf>), Refusal>, shown: &str, cx: &mut Context<Self>) -> Result<Prepared, Refusal> {
        if !self.attempt_is(pane, token) {
            return Err(Refusal::Changed);
        }
        self.thread_standing(stamp.tab, cx).ok_or(Refusal::Changed)?.still(stamp)?;
        let (place, selected) = looked?;
        let source = self.panes.get(&pane).ok_or(Refusal::Changed)?.terminal.clone();
        let (line, above, title, visits, dims, who, profile) = {
            let terminal = source.read(cx);
            let who = terminal.chat().map(|log| log.who.clone()).unwrap_or_default();
            let line = line_for_project(terminal.chat_command(), &who, &stamp.session).ok_or(Refusal::NotOpened)?;
            let profile = terminal.chat().and_then(|log| log.account_told()).unwrap_or_default().to_owned();
            (line, terminal.held_above(), terminal.title.clone(), terminal.visits().clone(), terminal.dimensions(), who, profile)
        };
        if !super::return_trip::can_go_back(&line, &who) {
            return Err(Refusal::NotOpened);
        }
        // What the agent last said the Thread's access was is kept for the session under the folder that the Thread works in. The program that is begun in the project looks for it under that folder and
        // judges what the agent comes up with by it, as it does for a session that it goes back to: the access is not carried by the picks (`commit_continuation`), and the project may word it otherwise.
        let kept = crate::acp::carry_access(&crate::config::data_dir(), &stamp.folder, &place, &stamp.session, &who, &profile, selected.as_deref());
        if !kept && !crate::vendors::session_actions::Said::full_account_name(&profile) {
            return Err(Refusal::NotOpened);
        }
        let (id, terminal, _, _) = self.make_pane_terminal(Some(place.clone()), Some(format!("{line}\r")), None, cx);
        terminal.update(cx, |terminal, _| {
            terminal.copy_dimensions(dims);
            // What stands above the session (the rows of agents that were in the Thread before) is the Thread's own, and is told before the session is, as a restart tells it.
            if let Some(above) = above {
                terminal.holds_above(above);
            }
            terminal.carries_title(title);
            terminal.carries_visits(visits);
            terminal.resumes(stamp.session.clone());
        });
        if let Some(attaching) = self.panes.get_mut(&pane).and_then(|held| held.attaching.as_mut()) {
            attaching.candidate = Some((id, terminal.clone()));
        }
        Ok(Prepared { id, terminal, place, shown: shown.to_string() })
    }

    /// Whether the move with this token is the one that the pane is in.
    fn attempt_is(&self, pane: PaneId, token: u64) -> bool {
        self.panes.get(&pane).and_then(|held| held.attaching.as_ref()).is_some_and(|attaching| attaching.token == token)
    }

    /// One look at the move: whether the Thread is still what it was, and what the new program has told.
    #[allow(clippy::too_many_arguments)]
    fn look_at_continuation(
        &mut self,
        pane: PaneId,
        token: u64,
        stamp: &Stamp,
        prepared: &Prepared,
        same: Option<bool>,
        waited: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Step {
        #[cfg(test)]
        LOOKS.with(|looks| looks.set(looks.get() + 1));
        if !self.attempt_is(pane, token) {
            prepared.terminal.update(cx, |terminal, _| terminal.close());
            return Step::Over;
        }
        let kept = self.thread_standing(stamp.tab, cx).ok_or(Refusal::Changed).and_then(|standing| standing.still(stamp));
        if let Err(why) = kept {
            self.give_up_continuation(pane, token, Some(prepared), &prepared.shown, why, cx);
            return Step::Over;
        }
        let told = {
            let terminal = prepared.terminal.read(cx);
            let mut told = Told { lost: terminal.lost || terminal.reconnecting, ..Told::default() };
            if let Some(log) = terminal.chat() {
                told.over = log.over;
                told.ready = log.ready;
                // The selected account could have changed since the background lookup.
                told.other_account = watched_account(log) != stamp.account;
                told.session = log.session.clone();
                told.folder = Some(untidied(&log.cwd, crate::procinfo::home().as_deref()));
                told.users = log.items.iter().filter(|item| matches!(item, chat::Item::User { queued: false, .. })).count();
            } else {
                told.over = terminal.exited.is_some();
            }
            told
        };
        match proof(&stamp.session, &prepared.place, stamp.users, &told, same, waited) {
            Proof::Wait => Step::Wait,
            Proof::Look(folder) => Step::Look(folder),
            Proof::Refuse(why) => {
                self.give_up_continuation(pane, token, Some(prepared), &prepared.shown, why, cx);
                Step::Over
            }
            Proof::Done => {
                self.commit_continuation(pane, token, prepared, window, cx);
                Step::Over
            }
        }
    }

    /// The move did not go on: the new program is ended and forgotten, the Thread is as it was (its draft, session and folder were not touched), and the pane says why.
    fn give_up_continuation(&mut self, pane: PaneId, token: u64, prepared: Option<&Prepared>, shown: &str, why: Refusal, cx: &mut Context<Self>) {
        if let Some(prepared) = prepared {
            prepared.terminal.update(cx, |terminal, _| terminal.close());
        }
        if !self.attempt_is(pane, token) {
            return;
        }
        let candidate = self.panes.get_mut(&pane).and_then(|held| held.attaching.take()).and_then(|attaching| attaching.candidate);
        if let Some((_, candidate)) = candidate.filter(|_| prepared.is_none()) {
            candidate.update(cx, |terminal, _| terminal.close());
        }
        let who = self.standing_of_pane(pane, cx).map(|standing| standing.who).unwrap_or_default();
        self.say_why(pane, why.words(&who, shown), true, cx);
    }

    /// The agent's name as the Thread of `pane` says it, for the words of a refusal.
    fn standing_of_pane(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Standing> {
        let tab = self.tabs.iter().find(|tab| tab.focused == pane)?.id;
        self.thread_standing(tab, cx)
    }

    /// The new program has proved itself: it takes the place of the old one in the pane, in one step. The old program is the Thread until this line, and is ended in it (`swap_in_pane`); what
    /// the person had in the field, what they had picked and where they were reading go on with the Thread, and the next message they send is the first that the agent works on in the project.
    fn commit_continuation(&mut self, pane: PaneId, token: u64, prepared: &Prepared, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, pane)) else {
            self.give_up_continuation(pane, token, Some(prepared), &prepared.shown, Refusal::Changed, cx);
            return;
        };
        let (mark, given_name, own_name, old_chat) = match self.panes.get(&pane) {
            Some(old) => (old.mark.clone(), old.given_name.clone(), old.own_name.clone(), old.chat.clone()),
            None => return,
        };
        let earlier = self.folder_of_pane(pane, cx);
        let session = prepared.terminal.read(cx).chat().and_then(|log| log.session.clone());
        // What is read of the old Thread is read before it is let go of: the field, the picks of its person and the place it is read at.
        let carry = old_chat.as_ref().map(|chat| chat.read(cx).carry_over(cx));
        let picks: Vec<chat::Setting> = self.inheritance_of(pane, cx).settings.into_iter().filter(|setting| !Kind::Mode.is(setting)).collect();
        if let (Some(chat), Some(session)) = (old_chat.as_ref(), session.as_deref()) {
            let place = chat.read(cx).reading_place(cx);
            crate::chat_ui::reading_place::keep_for(session, place, self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat()));
        }
        let old_parent = self.session.parent_pane(pane);
        let children: Vec<PaneId> = self.panes.keys().copied().filter(|&child| child != pane && self.session.parent_pane(child) == Some(pane)).collect();
        super::panes::forget_pane_hud(&self.hud_key(pane));
        self.idle_pane_gone(pane);
        self.look_for_sign_in(pane, cx);
        if let Some(chat) = &old_chat {
            chat.read(cx).draft_save_now(cx);
        }
        self.panes.remove(&pane);
        let new = self.add_pane(prepared.id, prepared.terminal.clone(), window, cx);
        if let Some(created) = self.panes.get_mut(&new) {
            created.mark = mark;
            created.given_name = given_name;
            created.own_name = own_name;
        }
        self.swap_in_pane(pane, new, ix, old_parent, children, window, cx);
        // The Thread is grouped where its folder is now: a grouping that the person gave it for another project does not hold it there (the same project's stays).
        if let Some(tab) = self.tabs.get_mut(ix)
            && tab.kept_with.as_deref().is_some_and(|kept| kept != prepared.place.as_path())
        {
            tab.kept_with = None;
        }
        if self.projects.recents.touch(&prepared.place) {
            self.touch(cx);
        }
        self.projects.at = None;
        let note = match earlier.as_deref().and_then(scratch::display_name) {
            Some(earlier) => tr_f!("Now working in {project}. Files from before stay in {earlier}.", project = prepared.shown, earlier = earlier),
            None => tr_f!("Now working in {project}. Files from before stay where they were.", project = prepared.shown),
        };
        prepared.terminal.update(cx, |terminal, cx| terminal.chat_put(chat::Item::Note { text: note, bad: false }, cx));
        self.chat_changed(new, window, cx);
        if let (Some(chat), Some(carry)) = (self.panes.get(&new).and_then(|held| held.chat.clone()), carry) {
            chat.update(cx, |chat, cx| chat.restore_after_restart(carry, None, window, cx));
        }
        if let Some(chat) = &old_chat {
            chat.read(cx).draft_forget(cx);
        }
        self.carry_options_into(new, picks, window, cx);
        cx.notify();
    }
}

/// The folder that a program tells, as a path: a program writes the home folder as `~` (`tidy_home` of the engine), which no place turns back into a folder by itself.
fn untidied(told: &str, home: Option<&Path>) -> String {
    let full = match told {
        "~" => home.map(Path::to_path_buf),
        shortened if shortened.starts_with("~/") || shortened.starts_with("~\\") => projects::expand_root(shortened, home),
        _ => None,
    };
    full.map_or_else(|| told.to_string(), |full| full.to_string_lossy().into_owned())
}

/// Whether the folder that a program said (`told`, as it spelt it) is the folder `place`: asked of the disk, off the window's thread.
fn same_place(told: &str, place: &Path) -> bool {
    let told = Path::new(told);
    crate::os_fs::canonical(told).is_ok_and(|told| told == place) || projects::same_folder(told, place)
}

// A Thread that went back to an agent that was in it is not moved to a project: what the window reads of the line it was begun with.
#[cfg(all(test, feature = "offscreen"))]
mod return_tests;
// What the window reads of the folder that was chosen and of the folder that the new program says, on the disk of this system (the spellings a folder has, the picks that are no folder).
#[cfg(test)]
#[path = "thread_attach_path_tests.rs"]
mod path_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;

    fn standing() -> Standing {
        Standing {
            pane: 7,
            tab: 3,
            who: "Codex".into(),
            account: None,
            here: true,
            projectless: true,
            said: true,
            ended: false,
            up: true,
            session: Some("sess-1".into()),
            folder: Some(PathBuf::from("/data/scratch/2026-12-15-0455-a1b2c3")),
            way: Some(InAnotherFolder::Follows),
            held_apart: false,
            at_work: false,
            asking: false,
            waiting: false,
            changing: false,
            rows: 12,
            users: 4,
        }
    }

    fn up_in(session: &str, folder: &str, users: usize) -> Told {
        Told { ready: true, session: Some(session.into()), folder: Some(folder.into()), users, ..Told::default() }
    }

    #[test]
    fn an_idle_thread_of_no_project_whose_agent_goes_on_in_another_folder_can_go() {
        let stamp = standing().judge().expect("it can");
        assert_eq!((stamp.pane, stamp.tab, stamp.session.as_str(), stamp.rows, stamp.users), (7, 3, "sess-1", 12, 4));
    }

    #[test]
    fn each_thing_that_a_thread_lacks_is_the_reason_that_it_is_refused() {
        let cases: Vec<(fn(&mut Standing), Refusal)> = vec![
            (|s| s.here = false, Refusal::OtherComputer),
            (|s| s.projectless = false, Refusal::HasProject),
            (|s| s.ended = true, Refusal::Ended),
            (|s| s.said = false, Refusal::NothingSaid),
            (|s| s.way = Some(InAnotherFolder::FiledByFolder), Refusal::FiledByFolder),
            (|s| s.way = Some(InAnotherFolder::Unchecked), Refusal::NotChecked),
            (|s| s.way = None, Refusal::NotChecked),
            (|s| s.held_apart = true, Refusal::WentBack),
            (|s| s.up = false, Refusal::NotUp),
            (|s| s.session = None, Refusal::NoSession),
            (|s| s.folder = None, Refusal::NoSession),
            (|s| s.asking = true, Refusal::Asking),
            (|s| s.at_work = true, Refusal::AtWork),
            (|s| s.waiting = true, Refusal::Waiting),
            (|s| s.changing = true, Refusal::Changing),
        ];
        for (change, why) in cases {
            let mut standing = standing();
            change(&mut standing);
            assert_eq!(standing.judge(), Err(why));
        }
    }

    /// MENDED to the new fact whenever a card is checked: what each family's card says of a session in another folder, and what that makes of its Thread.
    #[test]
    fn only_an_agent_that_was_checked_to_go_on_in_another_folder_is_let_go_and_each_other_family_is_refused_by_name() {
        let mut let_go = Vec::new();
        let mut by_folder = 0;
        for &product in Product::all() {
            let way = product.spec().session.in_another_folder;
            let mut standing = standing();
            standing.way = Some(way);
            match (way, standing.judge()) {
                (InAnotherFolder::Follows, Ok(_)) => let_go.push(product.key()),
                (InAnotherFolder::FiledByFolder, Err(Refusal::FiledByFolder)) => by_folder += 1,
                (InAnotherFolder::Unchecked, Err(Refusal::NotChecked)) => {}
                (way, other) => panic!("{}: {way:?} came out as {other:?}", product.key()),
            }
        }
        assert_eq!(let_go, ["codex"], "the one family whose bridge was read to hand the folder to the session it resumes");
        assert!(by_folder >= 5, "claude, dsh, gemini, omp and pi file a session by the folder it began in: {by_folder}");
    }

    #[test]
    fn the_agent_of_a_thread_is_the_one_its_command_named_and_a_name_that_the_person_gave_it_changes_nothing() {
        use crate::vendors::session_actions::{Route, Said};
        for &product in Product::all() {
            let card = product.spec();
            let mut log = chat::ChatLog { who: "My agent of the week".into(), ..chat::ChatLog::default() };
            assert_eq!(folder_way_of(&log), None, "{}: nothing names the agent yet", card.key);
            log.apply(chat::Event::Declared { said: Said::starting(1, card.key, Route::Acp) });
            assert_eq!(folder_way_of(&log), Some(card.session.in_another_folder), "{}: the command named it", card.key);
            // Before anything is said the name that the Thread shows is all there is, and it is read as it always was.
            let shown = chat::ChatLog { who: card.display_name.into(), ..chat::ChatLog::default() };
            assert_eq!(folder_way_of(&shown), Some(card.session.in_another_folder), "{}", card.key);
        }
    }

    #[test]
    fn where_the_agent_cannot_go_is_said_before_what_the_thread_is_doing() {
        let mut standing = standing();
        standing.way = Some(InAnotherFolder::FiledByFolder);
        standing.at_work = true;
        assert_eq!(standing.judge(), Err(Refusal::FiledByFolder), "stopping the agent would not help");
    }

    #[test]
    fn a_thread_that_changed_is_no_longer_the_one_that_was_asked_to_move() {
        let stamp = standing().judge().unwrap();
        assert_eq!(standing().still(&stamp), Ok(()));
        let changes: Vec<fn(&mut Standing)> = vec![
            |s| s.rows += 1,
            |s| s.account = Some("other".into()),
            |s| s.users += 1,
            |s| s.session = Some("sess-2".into()),
            |s| s.folder = Some(PathBuf::from("/elsewhere")),
            |s| s.pane = 8,
            |s| s.tab = 4,
        ];
        for change in changes {
            let mut standing = standing();
            change(&mut standing);
            assert_eq!(standing.still(&stamp), Err(Refusal::Changed));
        }
        // A thread that became busy says what it is busy with: the person can mend that.
        let mut busy = standing();
        busy.at_work = true;
        assert_eq!(busy.still(&stamp), Err(Refusal::AtWork));
        let mut waiting = standing();
        waiting.waiting = true;
        assert_eq!(waiting.still(&stamp), Err(Refusal::Waiting));
    }

    #[test]
    fn a_folder_that_is_gone_is_the_same_one_or_is_a_thread_s_own_is_no_place_to_go_on_in() {
        let place = PathBuf::from("/work/app");
        assert_eq!(target_of(Looked::Gone), Err(Refusal::TargetGone));
        assert_eq!(target_of(Looked::NotAFolder), Err(Refusal::NotAFolder));
        assert_eq!(target_of(Looked::Folder { place: place.clone(), same: true, scratch: false }), Err(Refusal::SameFolder));
        assert_eq!(target_of(Looked::Folder { place: place.clone(), same: false, scratch: true }), Err(Refusal::ScratchTarget));
        assert_eq!(target_of(Looked::Folder { place: place.clone(), same: false, scratch: false }), Ok(place));
    }

    #[test]
    fn the_program_is_waited_for_until_it_is_up_and_then_it_has_to_prove_the_session_the_folder_and_the_rows() {
        let place = Path::new("/work/app");
        let soon = Duration::from_secs(1);
        let ask = |told: &Told, same: Option<bool>, waited: Duration| proof("sess-1", place, 4, told, same, waited);
        assert_eq!(ask(&Told::default(), None, soon), Proof::Wait);
        assert_eq!(ask(&Told::default(), None, UP_WITHIN), Proof::Refuse(Refusal::TooSlow));
        assert_eq!(ask(&Told { lost: true, ..Told::default() }, None, soon), Proof::Refuse(Refusal::LostLink));
        assert_eq!(ask(&Told { over: true, ..Told::default() }, None, soon), Proof::Refuse(Refusal::NotOpened));
        assert_eq!(ask(&up_in("sess-1", "/work/app", 4), None, soon), Proof::Done);
        let other = Told { other_account: true, ..up_in("sess-1", "/work/app", 4) };
        assert_eq!(ask(&other, None, soon), Proof::Refuse(Refusal::OtherAccount));
        assert_eq!(ask(&up_in("sess-1", "/work/app", 5), None, soon), Proof::Done, "more than was said is not less");
        assert_eq!(ask(&up_in("sess-2", "/work/app", 4), None, soon), Proof::Refuse(Refusal::OtherSession), "a new session is no continuation");
        assert_eq!(ask(&up_in("sess-1", "/work/app", 0), None, soon), Proof::Refuse(Refusal::NotShown), "an empty Thread is no continuation");
        assert_eq!(ask(&up_in("sess-1", "/work/other", 4), Some(false), soon), Proof::Refuse(Refusal::OtherFolder));
        assert_eq!(ask(&Told { ready: true, session: Some("sess-1".into()), users: 4, ..Told::default() }, None, soon), Proof::Refuse(Refusal::OtherFolder));
    }

    #[test]
    fn a_folder_that_is_spelt_otherwise_is_asked_of_the_disk_and_proves_the_move_only_when_it_is_the_same() {
        let place = Path::new("/private/work/app");
        let told = up_in("sess-1", "/work/app", 4);
        assert_eq!(proof("sess-1", place, 4, &told, None, Duration::ZERO), Proof::Look("/work/app".into()));
        assert_eq!(proof("sess-1", place, 4, &told, Some(true), Duration::ZERO), Proof::Done);
        assert_eq!(proof("sess-1", place, 4, &told, Some(false), Duration::ZERO), Proof::Refuse(Refusal::OtherFolder));
    }

    #[test]
    fn the_line_names_the_session_and_leaves_out_what_was_true_of_the_old_folder() {
        let line = r#""$CURSIO_BIN" acp --name "Codex" --tools all --side mode=plan --unspoken -- npx adapter"#;
        let moved = line_for_project(Some(line), "Codex", "sess-1").unwrap();
        assert_eq!(moved, r#""$CURSIO_BIN" acp --name "Codex" --resume sess-1 -- npx adapter"#);
        assert_eq!(line_for_project(Some(line), "Codex", "bad id!"), None, "an id that cannot be typed is no session");
        assert_eq!(line_for_project(Some("claude"), "Codex", "sess-1"), None, "a line with no place for the session");
        let plain = r#""$CURSIO_BIN" acp --name "Codex" -- npx adapter"#;
        assert_eq!(line_for_project(Some(plain), "Codex", "sess-1").unwrap(), r#""$CURSIO_BIN" acp --name "Codex" --resume sess-1 -- npx adapter"#);
        // Nothing of an add-dir or an earlier resume stays: the folders of the old Thread are no grant for the project.
        let had = r#""$CURSIO_BIN" acp --tools all --add-dir /extra --resume old -- npx adapter"#;
        let moved = line_for_project(Some(had), "Codex", "sess-1").unwrap();
        assert!(!moved.contains("--add-dir") && !moved.contains("--tools"), "{moved}");
        assert!(moved.contains("--resume sess-1") && !moved.contains("--resume old"), "{moved}");
    }

    #[test]
    fn a_folder_that_a_program_tells_with_the_home_as_a_tilde_is_the_folder_it_names() {
        let home = Path::new("/Users/me");
        // As a path: a Windows writes the names one at a time with a separator of its own (`\`), so the words are not what is compared.
        assert_eq!(PathBuf::from(untidied("~/code/app", Some(home))), Path::new("/Users/me").join("code").join("app"));
        assert_eq!(untidied("~", Some(home)), "/Users/me");
        assert_eq!(untidied("/work/app", Some(home)), "/work/app", "a whole path stays as it is");
        assert_eq!(untidied("~other/app", Some(home)), "~other/app", "another person's home is no folder of this one");
        assert_eq!(untidied("~/code/app", None), "~/code/app", "with no home it is left as told, and the disk will not know it");
        // The proof reads it as the window does: the project that was chosen under the home is the folder that the program told.
        let place = Path::new("/Users/me").join("code/app");
        let told = Told { folder: Some(untidied("~/code/app", Some(home))), ..up_in("sess-1", "/elsewhere", 4) };
        assert_eq!(proof("sess-1", &place, 4, &told, None, Duration::ZERO), Proof::Done);
    }

    #[test]
    fn a_thread_begun_by_a_return_to_an_earlier_agent_keeps_its_rows_apart() {
        assert!(keeps_rows_apart(Some(r#""$CURSIO_BIN" acp --name "Claude Code" --held -- npx adapter"#)));
        assert!(!keeps_rows_apart(Some(r#""$CURSIO_BIN" acp --name "Claude Code" -- npx adapter --held"#)), "words after the `--` are the agent's");
        assert!(!keeps_rows_apart(None));
    }

    /// The line of a Thread as the window keeps it for its later starts.
    const KEPT: &str = r#""$CURSIO_BIN" acp --name "Claude Code" --tools all -- npx adapter"#;

    /// The line that a return to the session `sess-2` of an agent that was in the Thread is typed with: what `return_trip::line_back` makes, and the return that a pane is typed its line with.
    fn typed_to_go_back() -> String {
        format!("{}\r", super::super::return_trip::line_back(KEPT, "Claude Code", "sess-2").expect("a line that goes back"))
    }

    #[test]
    fn the_line_a_return_was_typed_with_says_that_the_rows_are_held_and_the_line_kept_for_later_starts_cannot() {
        let typed = typed_to_go_back();
        assert!(typed.contains("--resume sess-2") && typed.split_whitespace().any(|word| word == "--held"), "{typed}");
        assert!(keeps_rows_apart(Some(&typed)));
        // `Terminal::spawn` keeps `fresh_chat_command` of what was typed for the starts that come later: no new start is given the hold or the session, and it says nothing of how this Thread began.
        let kept = crate::agents::fresh_chat_command(&typed).expect("a line of Cursio's");
        assert_eq!(kept, KEPT);
        assert!(!keeps_rows_apart(Some(&kept)));
    }

    #[test]
    fn only_the_words_of_cursio_before_the_first_separator_can_hold_the_rows_apart() {
        for line in [
            // Begun new, begun again in a session with no hold on it (`Resume thread`, a restart), and as a fork.
            r#""$CURSIO_BIN" acp --name "Claude Code" --tools all -- npx adapter"#,
            r#""$CURSIO_BIN" acp --name "Claude Code" --tools all --resume sess-2 -- npx adapter"#,
            r#""$CURSIO_BIN" acp --name "Claude Code" --fork sess-2 --fork-point 3 -- npx adapter"#,
            // The word that stands after the first separator is the agent's own, whatever stands before it.
            r#""$CURSIO_BIN" acp --name "Claude Code" --resume sess-2 -- npx adapter --held"#,
            r#""$CURSIO_BIN" acp --name "Claude Code" -- npx adapter -- --held"#,
            // A word that only begins or ends as the hold does.
            r#""$CURSIO_BIN" acp --name "Claude Code" --held-over -- npx adapter"#,
            r#""$CURSIO_BIN" acp --name "Claude Code" --unheld -- npx adapter"#,
        ] {
            assert!(!keeps_rows_apart(Some(line)), "{line}");
        }
        for line in [
            r#""$CURSIO_BIN" acp --name "Claude Code" --held -- npx adapter"#,
            r#""$CURSIO_BIN" acp --held --name "Claude Code" --resume sess-2 -- npx adapter --held"#,
            "CURSIO_X=1 \"$CURSIO_BIN\" acp --name omp --resume sess-2 --held -- omp acp\r",
        ] {
            assert!(keeps_rows_apart(Some(line)), "{line:?}");
        }
    }

    #[test]
    fn a_new_start_for_a_thread_that_went_back_is_given_neither_the_hold_nor_the_old_session() {
        let typed = typed_to_go_back();
        let kept = crate::agents::fresh_chat_command(&typed).expect("a line of Cursio's");
        // The move to a project is begun from the line that the pane keeps, and asks for the session that the Thread is in: the agent tells its rows, so there is no hold on it.
        let moved = line_for_project(Some(&kept), "Claude Code", "sess-3").expect("a line for the project");
        assert_eq!(moved, r#""$CURSIO_BIN" acp --name "Claude Code" --resume sess-3 -- npx adapter"#);
        assert!(!keeps_rows_apart(Some(&moved)));
        // From the line as it was typed it is the same one: the hold goes with the session of that start.
        assert_eq!(line_for_project(Some(&typed), "Claude Code", "sess-3"), Some(moved));
        // So is the line that `Resume thread` types.
        let resumed = super::super::carry_on::resume_in_place_line(Some(&kept), "Claude Code", Some("sess-2")).expect("a line that resumes");
        assert!(resumed.contains("--resume sess-2") && !resumed.contains("--held"), "{resumed}");
    }

    #[test]
    fn every_refusal_says_something_and_names_the_agent_and_the_project_where_it_is_about_them() {
        let all = [
            Refusal::OtherComputer, Refusal::HasProject, Refusal::NothingSaid, Refusal::Ended, Refusal::NotUp, Refusal::NoSession, Refusal::FiledByFolder, Refusal::NotChecked,
            Refusal::AtWork, Refusal::Asking, Refusal::Waiting, Refusal::Changing, Refusal::Changed, Refusal::TargetGone, Refusal::NotAFolder, Refusal::SameFolder,
            Refusal::ScratchTarget, Refusal::NotOpened, Refusal::OtherSession, Refusal::OtherFolder, Refusal::NotShown, Refusal::TooSlow, Refusal::LostLink,
            Refusal::WentBack, Refusal::OtherAccount,
        ];
        for why in all {
            assert!(!why.words("Codex", "~/app").trim().is_empty(), "{why:?}");
        }
        for why in [Refusal::NotOpened, Refusal::OtherSession, Refusal::OtherFolder, Refusal::NotShown, Refusal::TooSlow] {
            let words = why.words("Codex", "~/app");
            assert!(words.contains("Codex") && words.contains("~/app"), "{words}");
        }
        for why in [Refusal::NoSession, Refusal::FiledByFolder, Refusal::NotChecked] {
            assert!(why.words("Codex", "").contains("Codex"), "{why:?}");
        }
    }
}
