//! What a tab knows about itself, collected: the branch its folder is on and how it stands, the ports its programs listen
//! on, the last thing its agent said. `facts` is what they are and how they are said; this is when to look and what to
//! keep. Nothing here has a timer of its own: it is asked with `follow_projects`, which has one already, and every look
//! that costs something (git, a process tree) is made out of the way of the window and as rarely as `facts` allows.
//!
//! Where each fact comes from, and why:
//! - the branch name is what the panes' projects already found (every 1.5 s, by reading `HEAD`); how dirty it is and how far
//!   from its remote is what `git status` says, asked here;
//! - the ports are found by the session server, which is where the shell's process ids are (a window does not have them,
//!   and one on another computer could not look at all): they arrive with the pane's `Info`;
//! - the last message is read from what the pane already holds: a chat's last answer, or what an agent in the terminal
//!   said of itself through its hooks.

use super::*;
use super::overview::Act;
use super::proc_rows::ProcRow;
// The anatomy of a card (its numbers, its frame, head, facts and foot). `card` is already a module of `workspace`, the two panels.
use crate::agent_row;
use crate::controls::card_kit;
use crate::design::card as anatomy;
use crate::facts::{self, Facts, Last};
use crate::gitops;
use std::time::{SystemTime, UNIX_EPOCH};
use crate::design::{Form, Shaped};

mod fit;

/// What a row of the card's list of programs wears at its start: the colour and the picture of the tile the pane has in its tab.
type Mark = (widgets::Tint, widgets::Face);

/// How often the folders are asked whether a look at git is due (the answer, `facts::status_due`, is nearly always no).
const ASKED_EVERY: Duration = Duration::from_millis(1000);

/// The most folders one look at git takes: what is more is for the next one.
const FOLDERS_AT_ONCE: usize = 3;

/// What tells that a folder may be in another state than the last look found: when its `HEAD` and its index were written
/// (two `stat`s, which cost nothing), and how much the agents in its panes have said. A clone only: a linked worktree keeps
/// its own `HEAD` and index elsewhere, and is looked at again by the clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stamp {
    head: Option<SystemTime>,
    index: Option<SystemTime>,
    said: u64,
}

impl Stamp {
    /// What the folder is stamped with, asked of it on a thread of its own (`stuck_disk`): none when it does not answer, and the window goes on without it.
    fn of(root: &Path, said: u64) -> Option<Stamp> {
        let git = root.join(".git");
        let (head, index) = crate::stuck_disk::within(root, crate::stuck_disk::PATIENCE, move || {
            let written = |name: &str| {
                let when = || std::fs::metadata(git.join(name)).and_then(|meta| meta.modified()).ok();
                if git.is_dir() { when() } else { None }
            };
            (written("HEAD"), written("index"))
        })?;
        Some(Stamp { head, index, said })
    }
}

/// Whether a folder may be in another state than the last look found: what git wrote (`HEAD`, the index) in any folder, and what the agents in its panes said only in a folder that a tab in front
/// is in. A tab behind is looked at again when git wrote, and else by the clock (`facts::STATUS_QUIET`): two hundred agents that are brought back each say how they are, and a `git status` for
/// every one of those words was most of the git calls of the first minute.
fn stamp_changed(seen: &Stamp, now: &Stamp, front: bool) -> bool {
    seen.head != now.head || seen.index != now.index || (front && seen.said != now.said)
}

/// What the pass that finds the folders that are due a look at git is given of one project: plain data, so that the pass is made where a folder that is slow does not hold the window.
struct Project {
    root: PathBuf,
    /// A tab in front is in it.
    front: bool,
    /// The branch its panes found it on.
    branch: Option<String>,
    /// What its agents said (`last_key`).
    said: u64,
    /// What the last look at it found: when it was made, the branch it was on, and how the folder was stamped.
    last: Option<(Instant, Option<String>, Stamp)>,
}

/// Of the projects given, the folders that are due a look at git now, each with the stamp it was asked for: where git wrote since the last look, or an agent in a tab in front said something, or the branch is
/// not the one that was looked at, or the last look is old (`facts::status_due`); the one in front first, and no more than `FOLDERS_AT_ONCE`. `stamp_of` asks a folder how it stands (`Stamp::of`): a folder that does
/// not answer is left alone this time.
fn due_folders(roots: Vec<Project>, now: Instant, mut stamp_of: impl FnMut(&Path, u64) -> Option<Stamp>) -> Vec<(PathBuf, Stamp)> {
    let mut due: Vec<(PathBuf, bool, Stamp)> = roots
        .into_iter()
        .filter_map(|Project { root, front, branch, said, last }| {
            let stamp = stamp_of(&root, said)?;
            // Another branch than the one that was looked at, what git keeps written, or an agent that said something.
            let changed = last
                .as_ref()
                .is_some_and(|(_, found, seen)| found.as_deref().is_some_and(|head| Some(head) != branch.as_deref()) || stamp_changed(seen, &stamp, front));
            facts::status_due(last.map(|(at, ..)| at), false, changed, front, now).then_some((root, front, stamp))
        })
        .collect();
    // The one in front first, and not more than a few at once.
    due.sort_by_key(|(_, front, _)| !*front);
    due.truncate(FOLDERS_AT_ONCE);
    due.into_iter().map(|(root, _, stamp)| (root, stamp)).collect()
}

/// What a look at the git folder of a project found.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    head: facts::Head,
    status: Option<facts::Status>,
    default: Option<String>,
    /// What the folder was stamped with when it was looked at.
    stamp: Stamp,
}

/// What the window keeps for the facts of its tabs.
#[derive(Default)]
pub(super) struct FactsState {
    /// What each project's folder said, and when it was asked.
    seen: HashMap<PathBuf, (Instant, Seen)>,
    asked_at: Option<Instant>,
    /// The look at git that is going on: never two at once.
    reading: Option<Task<()>>,
    /// The folders that did not answer and were said so: said once, and again only after one has answered in between.
    silent: std::collections::HashSet<PathBuf>,
    /// The folders that were said to be large (`say_large_folders`): said once for each, for as long as the window lives.
    large: std::collections::HashSet<PathBuf>,
    /// The last thing each pane's agent said.
    said: HashMap<PaneId, Said>,
    /// The last few things each pane's agent said, with when this window saw each: what a grown card of the Board lists as steps.
    steps: HashMap<PaneId, super::overview::steps::Steps>,
}

/// The last thing a pane's agent said, and the state of the pane it was read at.
#[derive(Clone)]
struct Said {
    key: u64,
    /// A number that is another when the agent took a step (`act_key`).
    act: u64,
    /// The first sentence, and who said it.
    text: Option<(String, String)>,
    /// When this window saw it change; none for what was there to begin with.
    at: Option<u64>,
}

impl FactsState {
    /// What the agent in a pane said last, as the card has it: the first sentence (cut once, by `last_text`), who said it, and when this
    /// window saw it change. The `Last` row of a tab and the sentence on each row of its programs both read it here, so which words they
    /// are is decided in one place. A pane that has said nothing has none.
    pub(super) fn last_of(&self, id: PaneId) -> Option<Last> {
        let said = self.said.get(&id)?;
        let (text, who) = said.text.as_ref()?;
        Some(Last { text: text.clone(), who: who.clone(), at: said.at })
    }
}

/// What a window has, for the card of one pane, that another window is not told by the program: the last thing the agent said and when this window saw it, its last steps, and what the
/// look at git found of the folder of the pane's project. A window that is given the pane (`Carried`) is given this with it, or its card for the pane opens with less than the window
/// the pane left had (no state, one line of programs fewer, no `Last` row) and grows as the window finds out what the other window knew.
#[derive(Clone)]
pub(super) struct Kept {
    said: Option<Said>,
    steps: Option<super::overview::steps::Steps>,
    seen: Option<(PathBuf, (Instant, Seen))>,
}

impl FactsState {
    /// What this window has of pane `id` for its card, and of the look at git of `root`, the folder of the pane's project.
    pub(super) fn kept_of(&self, id: PaneId, root: Option<&Path>) -> Kept {
        Kept {
            said: self.said.get(&id).cloned(),
            steps: self.steps.get(&id).cloned(),
            seen: root.and_then(|root| self.seen.get(root).map(|seen| (root.to_path_buf(), seen.clone()))),
        }
    }

    /// Takes what another window had of a pane (`kept_of`): what this window already has of it is not written over.
    pub(super) fn take_kept(&mut self, id: PaneId, kept: Kept) {
        let Kept { said, steps, seen } = kept;
        if let Some(said) = said {
            self.said.entry(id).or_insert(said);
        }
        if let Some(steps) = steps {
            self.steps.entry(id).or_insert(steps);
        }
        if let Some((root, seen)) = seen {
            self.seen.entry(root).or_insert(seen);
        }
    }
}

#[cfg(test)]
impl FactsState {
    /// The panes this keeps something for, by what it keeps: the walk of the window's model looks that none is a pane that is gone (the walk runs where a shell script does, a test of the window on every system).
    #[cfg(any(unix, feature = "offscreen"))]
    pub(super) fn panes_kept(&self) -> Vec<(&'static str, Vec<PaneId>)> {
        vec![("facts.said", self.said.keys().copied().collect()), ("facts.steps", self.steps.keys().copied().collect())]
    }
}

/// The name that a `HEAD` is shown by, as the panes' projects have it.
fn head_name(head: &facts::Head) -> Option<&str> {
    match head {
        facts::Head::Branch(name) | facts::Head::Detached(name) => Some(name),
        facts::Head::Unknown => None,
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// A number that is another one when what a pane's agent said may be another: what a chat was told, or how many times the
/// agent in the terminal reported.
fn last_key(terminal: &Terminal) -> u64 {
    match terminal.chat() {
        Some(log) => log.told << 1 | 1,
        None => terminal.status.as_ref().map_or(0, |status| status.serial << 1),
    }
}

/// A number that is another when the agent in a pane began or ended a step, which is not what it said: what a chat was told, or how
/// many times the agent in the terminal changed what is shown of it.
fn act_key(terminal: &Terminal) -> u64 {
    match terminal.chat() {
        Some(log) => log.told << 1 | 1,
        None => terminal.status_told() << 1,
    }
}

/// The step an agent is at or was last at, in the words every place says it with (`activity`).
fn last_act(terminal: &Terminal) -> Option<String> {
    match terminal.chat() {
        Some(log) => log.doing().act_words(),
        None => terminal.status.as_ref()?.doing.as_ref()?.act_words(),
    }
}

/// The first sentence of what a pane's agent said last, and who said it.
fn last_text(terminal: &Terminal) -> Option<(String, String)> {
    if let Some(log) = terminal.chat() {
        // Said by the agent of that row: a Thread that went on with another agent may have said nothing yet with the new one.
        let (ix, said) = log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
            crate::chat::Item::Said(text) => Some((ix, text.as_str())),
            _ => None,
        })?;
        return Some((facts::first_sentence(said)?, log.author_of(ix).to_string()));
    }
    let status = terminal.status.as_ref()?;
    Some((facts::first_sentence(status.message.as_deref()?)?, status.agent.clone().unwrap_or_default()))
}

impl Workspace {
    /// Keeps what the tabs say of themselves up to date: the last messages are read when they changed (a few comparisons
    /// of numbers, with every frame), and the folders are looked at out of the way of the window when `facts::status_due`
    /// says so. Called by `follow_projects`, so with every frame and with its timer.
    pub(super) fn keep_facts(&mut self, cx: &mut Context<Self>) {
        self.note_lasts(cx);
        self.say_large_folders(cx);
        // What a computer over there has is not looked at from here: the branch is what it said, and nothing more.
        if self.machine.is_some() || self.facts.reading.is_some() {
            return;
        }
        if self.facts.asked_at.is_some_and(|at| at.elapsed() < ASKED_EVERY) {
            return;
        }
        let now = Instant::now();
        self.facts.asked_at = Some(now);
        // Each project once: whether a tab in front is in it, the branch its panes found it on, what its agents said, and what the last look at it found.
        let mut roots: Vec<Project> = Vec::new();
        let mut index: HashMap<PathBuf, usize> = HashMap::new();
        for (ix, tab) in self.tabs.iter().enumerate() {
            for id in self.float.panes(tab) {
                let Some(pane) = self.panes.get(&id) else {
                    continue;
                };
                let Some(found) = pane.project.as_ref() else {
                    continue;
                };
                let (front, said) = (ix == self.active, last_key(pane.terminal.read(cx)));
                let worktree = found.worktree();
                match index.get(worktree) {
                    Some(&known) => {
                        roots[known].front |= front;
                        roots[known].said = roots[known].said.wrapping_add(said);
                    }
                    None => {
                        index.insert(worktree.to_path_buf(), roots.len());
                        let last = self.facts.seen.get(worktree).map(|(at, seen)| (*at, head_name(&seen.head).map(str::to_string), seen.stamp));
                        roots.push(Project { root: worktree.to_path_buf(), front, branch: found.branch.clone(), said, last });
                    }
                }
            }
        }
        self.facts.seen.retain(|root, _| index.contains_key(root));
        // A folder that does not answer is said so once, quietly, and is left alone until it does.
        for Project { root, .. } in &roots {
            if !crate::stuck_disk::not_answering(root) {
                self.facts.silent.remove(root);
            } else if self.facts.silent.insert(root.clone()) {
                let shown = projects::shown(root, crate::procinfo::home().as_deref());
                cx.emit(WorkspaceEvent::Tell(tr_f!("{shown} is not answering.", shown = shown)));
            }
        }
        // How each folder stands is asked of the folder, and which of them are due a look at git is decided from that, all out of the way of the window: a folder that is slow is waited for a moment (`stuck_disk`),
        // and the window does not stand for that moment once for each of the folders that it has.
        self.facts.reading = Some(cx.spawn(async move |this, cx| {
            let looked = cx
                .background_executor()
                .spawn(async move {
                    due_folders(roots, now, Stamp::of)
                        .into_iter()
                        .map(|(root, stamp)| {
                            let git = crate::disk::git_folder(&root);
                            let head = git.as_deref().map_or(facts::Head::Unknown, crate::disk::head_of);
                            let default = git.as_deref().and_then(|git| crate::disk::project_default(&root, git));
                            let status = crate::disk::branch_status(&root);
                            (root, Seen { head, status, default, stamp })
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.facts.reading = None;
                let mut changed = false;
                for (root, mut seen) in looked {
                    // A look that git was too slow for says nothing new: what was known of this branch stays.
                    if let Some((_, old)) = this.facts.seen.get(&root)
                        && seen.status.is_none()
                        && head_name(&old.head) == head_name(&seen.head)
                    {
                        seen.status = old.status.clone();
                    }
                    // Only what is shown asks for a new frame: that an agent said something does not.
                    changed |= this.facts.seen.get(&root).is_none_or(|(_, old)| {
                        (&old.head, &old.status, &old.default) != (&seen.head, &seen.status, &seen.default)
                    });
                    this.facts.seen.insert(root, (Instant::now(), seen));
                }
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    /// Says, once for each folder and quietly, of a folder that a walk or a reading of its names gave up before its end (`disk::with_large`) that it is large and only part of it is listed: the list that it
    /// gave is what the files, the search and the Threads' offers work with, and a person should know that it is not the whole.
    fn say_large_folders(&mut self, cx: &mut Context<Self>) {
        for root in crate::disk::with_large(std::mem::take) {
            if self.facts.large.insert(root.clone()) {
                let shown = projects::shown(&root, crate::procinfo::home().as_deref());
                // The home, and the folders that hold it, are not walked at all (`disk::too_wide_to_index`): there is no part of them that is listed.
                let words = if crate::disk::too_wide_to_index(&root, &crate::os_paths::home_dir()) {
                    tr_f!("{shown} is too wide to search whole: open a folder in it.", shown = shown)
                } else {
                    tr_f!("{shown} is large: only part of it is listed.", shown = shown)
                };
                cx.emit(WorkspaceEvent::Tell(words));
            }
        }
    }

    /// Reads what each pane's agent said last, for the panes whose agent said something since it was read.
    fn note_lasts(&mut self, cx: &mut Context<Self>) {
        let now = unix_now();
        let mut changed = false;
        let panes = &self.panes;
        self.facts.said.retain(|id, _| panes.contains_key(id));
        self.facts.steps.retain(|id, _| panes.contains_key(id));
        for (id, pane) in panes {
            let terminal = pane.terminal.read(cx);
            let (key, act) = (last_key(terminal), act_key(terminal));
            let before = self.facts.said.get(id);
            if before.is_some_and(|said| said.key == key && said.act == act) {
                continue;
            }
            let text = last_text(terminal);
            // It is dated when it changed in front of this window; what was there when the pane was first looked at is not.
            let at = match before {
                Some(before) if before.text == text => before.at,
                Some(_) if text.is_some() => Some(now),
                _ => None,
            };
            changed |= before.is_some_and(|before| before.text != text);
            // What was said since this window looked is a step; what was there to begin with has no time to say.
            if before.is_some_and(|before| before.key != key)
                && let Some((said, _)) = &text
            {
                self.facts.steps.entry(*id).or_default().note(said, Instant::now());
            }
            // A step it took is a step too, in the words of the rail (`activity`): the ring is of what it did and said.
            if before.is_some_and(|before| before.act != act)
                && let Some(step) = last_act(terminal)
            {
                self.facts.steps.entry(*id).or_default().note(&step, Instant::now());
            }
            self.facts.said.insert(*id, Said { key, act, text, at });
        }
        if changed {
            cx.notify();
        }
    }

    /// The last steps the agents of the tab at `ix` took, oldest first, from its pane in front and then its other panes: the first
    /// that has any.
    pub(super) fn tab_steps(&self, ix: usize) -> Vec<(Instant, String)> {
        let Some(tab) = self.tabs.get(ix) else {
            return Vec::new();
        };
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        ids.iter()
            .filter_map(|id| self.facts.steps.get(id))
            .find(|steps| !steps.is_empty())
            .map(|steps| steps.list().map(|(when, text)| (*when, text.to_string())).collect())
            .unwrap_or_default()
    }

    /// Who began the tab at `ix`, when a pane of it was begun by a pane that is not in it (`cursio agent start` from an agent): what that
    /// pane is called. The tab says it with a branch before its name, as the rail does for a pane that stands under another; the pane in
    /// front is asked first, and then the others. A pane that stands beside the pane that began it, in the tab of that pane (`kids_beside`),
    /// is not what the tab was begun by: the tab is the parent's own.
    pub(super) fn tab_started_by(&self, ix: usize, cx: &gpui_kit::App) -> Option<String> {
        let tab = self.tabs.get(ix)?;
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        let parent = ids.into_iter().find_map(|id| self.session.parent_pane(id).filter(|parent| *parent != id && !self.float.holds(tab, *parent)))?;
        self.panes.contains_key(&parent).then(|| self.pane_name(parent, cx))
    }

    /// The same pane as `tab_started_by` finds, as the tab it stands in and its number: what the list nests the row of the tab at `ix` under (`sidebar_nest`). None
    /// where no pane of this window's other tabs began a pane of it.
    pub(super) fn tab_parent_of(&self, ix: usize) -> Option<crate::sidebar::Parent> {
        let tab = self.tabs.get(ix)?;
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        let parent = ids.into_iter().find_map(|id| self.session.parent_pane(id).filter(|parent| *parent != id && !self.float.holds(tab, *parent)))?;
        let holder = self.tab_of_pane(parent)?;
        Some(crate::sidebar::Parent { tab: self.tabs[holder].id, pane: parent })
    }

    /// The panes that the card of the tab at `ix` lists, as `facts::programs` takes them: the panes of the tab in the order they lie,
    /// and after them every pane that those began (`cursio agent start`), which stands in a tab of its own. `agents` is how every
    /// agent stands: the caller has it, and it costs a look at all of them.
    #[cfg(test)]
    pub(super) fn program_lines(&self, ix: usize, agents: &[rail::Agent], cx: &gpui_kit::App) -> Vec<facts::PaneLine<Mark>> {
        self.program_lines_of(ix, None, agents, cx)
    }

    /// The same for the card of one pane of the tab (`only`): that pane, and after it every pane that it began.
    fn program_lines_of(&self, ix: usize, only: Option<PaneId>, agents: &[rail::Agent], cx: &gpui_kit::App) -> Vec<facts::PaneLine<Mark>> {
        let Some(tab) = self.tabs.get(ix) else {
            return Vec::new();
        };
        let own = only.map_or_else(|| self.float.panes(tab), |only| vec![only]);
        let mut ids = own.clone();
        for head in &own {
            // The session lists what a pane began by who began what, which is not the order they were begun in: a list that a person
            // reads again and again does not shuffle, so they stand by the number the pane was given, which counts up.
            let mut began: Vec<PaneId> = self
                .session
                .subtree_panes(*head)
                .into_iter()
                .skip(1)
                .filter(|began| !ids.contains(began) && self.tab_of_pane(*began).is_some())
                .collect();
            began.sort();
            ids.extend(began);
        }
        ids.into_iter().filter_map(|id| self.program_line(id, own.contains(&id), agents, cx)).collect()
    }

    /// One pane of a card's list, as the window has it. A pane of another tab that is alone in its tab, and the tab has a name, is called
    /// by that name: it is how an agent that was started with one (`--name builder`) is told everywhere.
    pub(super) fn program_line(&self, id: PaneId, here: bool, agents: &[rail::Agent], cx: &gpui_kit::App) -> Option<facts::PaneLine<Mark>> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        let badge = self.badges(&[id], agents).pop()?;
        let tile = mark::head_tile(Some(&badge), terminal.process.as_deref());
        let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), id));
        // The pane's own shell at its prompt is no program that a person started, so it is none and the row says `Terminal` (`facts::called`): the window
        // hears a fresh pane's program as the pane is seated (b950), and a row called `zsh` said what no other place of the window says. A program that
        // ended has the name it had, a shell too; where none was ever heard, the pane says what it is called. The Browser is called by its page, and the shell that is hidden
        // under it is nobody's program (`browser_view::pane`).
        let browser = pane.browser.is_some();
        let program = browser.then(|| self.browser_name()).or_else(|| {
            terminal
                .process
                .as_deref()
                .filter(|process| terminal.exited.is_some() || !is_shell(process))
                .map(|process| self.program_name(process))
                .or_else(|| terminal.exited.map(|_| self.heading_of(terminal)))
        });
        let called = (!here)
            .then(|| self.tabs.iter().find(|tab| self.float.holds(tab, id)))
            .flatten()
            .filter(|tab| self.float.panes(tab).len() == 1)
            .and_then(|tab| tabs::non_empty(tab.name.as_deref()))
            .map(str::to_string)
            // A pane that stands beside its parent shares its tab, so it keeps the name it was started with (`own_name`).
            .or_else(|| self.own_name(id).map(str::to_string));
        Some(facts::PaneLine {
            pane: id,
            mark: (tile.tint, tile.face),
            program,
            agent: agent.map(|agent| facts::AgentLine {
                name: agent.title().to_string(),
                state: badge.look.state(),
                said: self.facts.last_of(id).map(|last| last.text),
                held: Some(agent.for_secs),
                how: super::rail_agents::how_of(terminal),
            }),
            folder: terminal.cwd.as_ref().filter(|_| !browser).map(|cwd| cwd.display().to_string()),
            exited: terminal.exited.filter(|_| !browser),
            parent: self.session.parent_pane(id),
            called,
        })
    }

    /// What the tab at `ix` says of itself: from its pane in front, and then its other panes.
    pub(super) fn tab_facts(&self, ix: usize, cx: &gpui_kit::App) -> Facts {
        self.tab_facts_of(ix, None, cx)
    }

    /// The pane of the tab at `ix` that said the tab's latest words (`tab_facts_of`'s `last`), and those words: the card of a stack puts them under the name of whoever said them. With the window hiding
    /// what is private they are as the list's preview has them, with every address masked (`preview_of`), since a card is as much on a screen share as a row is.
    fn latest_reply_of(&self, ix: usize) -> Option<(PaneId, String)> {
        let tab = self.tabs.get(ix)?;
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        let (pane, last) = latest_with_pane(ids.into_iter().filter_map(|id| self.facts.last_of(id).map(|last| (id, last))))?;
        let text = if self.config.hide_private { crate::privacy::hide_emails(&last.text).into_owned() } else { last.text };
        Some((pane, text))
    }

    /// The same for the card of one pane of the tab (`only`): what that pane says of itself and nothing of its neighbours.
    fn tab_facts_of(&self, ix: usize, only: Option<PaneId>, cx: &gpui_kit::App) -> Facts {
        let Some(tab) = self.tabs.get(ix) else {
            return Facts::default();
        };
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        if let Some(only) = only {
            ids = vec![only];
        }
        let mut found = Facts::default();
        let mut ports = Vec::new();
        let mut lasts = Vec::new();
        for id in ids {
            let Some(pane) = self.panes.get(&id) else {
                continue;
            };
            if found.branch.is_none() {
                found.branch = self.pane_branch(pane);
            }
            if found.pr.is_none() {
                found.pr = self.pane_pr(pane);
            }
            // The last words of the tab are the latest of any of its panes, with the name of the one that said them (A1572): the pane in front used to have the say, so a stack whose other
            // agent answered last showed the older words of the one in front, as if they were its answer.
            lasts.extend(self.facts.last_of(id));
            ports.extend(pane.terminal.read(cx).ports.iter().copied());
        }
        found.last = latest_of(lasts);
        found.ports = facts::tidy_ports(ports);
        found
    }

    /// The branch a pane's folder is on, with what git said of it when that was the branch git was asked about.
    pub(super) fn pane_branch(&self, pane: &Pane) -> Option<facts::Branch> {
        let project = pane.project.as_ref()?;
        let name = project.branch.as_deref()?;
        match self.facts.seen.get(project.worktree()) {
            Some((_, seen)) if head_name(&seen.head) == Some(name) => {
                facts::branch_of(&seen.head, seen.status.as_ref(), seen.default.as_deref())
            }
            _ => facts::branch_of(&facts::Head::Branch(name.to_string()), None, None),
        }
    }

    /// The pull request of the branch a pane's folder is on, as the window last heard it from GitHub (`ship::branch` asks, on the clock of
    /// `gitops::watcher`, for the folders of the Threads that a row of the list stands for). Only what was heard of THIS branch of the folder,
    /// and not longer ago than the longest wait a failure brings a folder to: what was heard before that does not say what the checks are now. A
    /// branch with no pull request, and a folder that GitHub could not be asked about, say nothing.
    fn pane_pr(&self, pane: &Pane) -> Option<facts::PrFact> {
        let project = pane.project.as_ref().filter(|project| project.kind == projects::Kind::Git)?;
        let name = project.branch.as_deref()?;
        let folder = self.files.card.ship.folders.get(project.worktree())?;
        if folder.branch.as_deref() != Some(name) || !folder.at.is_some_and(|at| at.elapsed() < gitops::watcher::LONGEST) {
            return None;
        }
        match folder.pr.as_ref()? {
            Ok(Some(pr)) => Some(pr_fact(pr)),
            _ => None,
        }
    }
}

/// The last words of a tab among those of its panes, which come in the order that the pane in front leads: the latest by the time this window saw them change. Words of no known time (there when
/// the window began) are older than any with one, and of two said at the same time (or both with no time) the first keeps the say, so that without news the pane in front speaks for the tab as it did.
fn latest_of(lasts: impl IntoIterator<Item = Last>) -> Option<Last> {
    lasts.into_iter().reduce(|kept, last| if last.at > kept.at { last } else { kept })
}

/// `latest_of` with the pane that said each: the pane that said the tab's last words, by the very rule that picks the words.
fn latest_with_pane(lasts: impl IntoIterator<Item = (PaneId, Last)>) -> Option<(PaneId, Last)> {
    lasts.into_iter().reduce(|kept, said| if said.1.at > kept.1.at { said } else { kept })
}

/// The facts as the preview line of a row, or of a line under it, reads them at `now` (A1572): what `Facts::fresh` leaves of them, and while the window hides what is private (`hide_private`) the last
/// words with every address in them a mask, since a row is what a screen share shows of the list. What has nothing to change is the same facts, borrowed, so that a row that has nothing to mask costs no copy.
pub(super) fn preview_of(facts: &Facts, now: u64, hide_private: bool) -> std::borrow::Cow<'_, Facts> {
    let fresh = facts.fresh(now);
    let has_address = hide_private && fresh.last.as_ref().is_some_and(|last| matches!(crate::privacy::hide_emails(&last.text), std::borrow::Cow::Owned(_)));
    if !has_address {
        return fresh;
    }
    let mut own = fresh.into_owned();
    if let Some(last) = own.last.as_mut() {
        last.text = crate::privacy::hide_emails(&last.text).into_owned();
    }
    std::borrow::Cow::Owned(own)
}

/// What a row of the list says of a pull request: its number, whether it is a draft, merged or closed, and what its checks come to. The checks of a
/// merged or a closed one are history and are not said.
fn pr_fact(pr: &gitops::Pr) -> facts::PrFact {
    let state = match pr.state {
        gitops::PrState::Merged => facts::PrState::Merged,
        gitops::PrState::Closed => facts::PrState::Closed,
        gitops::PrState::Open if pr.draft => facts::PrState::Draft,
        gitops::PrState::Open => facts::PrState::Open,
    };
    let checks = match (state, pr.checks.summary) {
        (facts::PrState::Merged | facts::PrState::Closed, _) => facts::Checks::Absent,
        (_, gitops::Summary::Passing) => facts::Checks::Passing,
        (_, gitops::Summary::Failing(_)) => facts::Checks::Failing,
        (_, gitops::Summary::Pending(_)) => facts::Checks::Pending,
        (_, gitops::Summary::None) => facts::Checks::Absent,
        (_, gitops::Summary::Unknown) => facts::Checks::Unknown,
    };
    facts::PrFact { number: u32::try_from(pr.number).unwrap_or(u32::MAX), state, checks }
}

// ---- showing them ---------------------------------------------------------------------------------------------------

/// How many characters of a line of facts fit in a sidebar of this width, when the mark, the gaps and the margins of a row
/// are taken off. It is a guess at what the letters take: a line that is still too long is cut short by the box it is in.
pub(super) fn room_for(width: f32) -> usize {
    (((width - 84.0) / 6.0).floor().max(0.0) as usize).max(12)
}

/// The ink of the words of a fact from its tone, the one place that says it: `calm` for what is quiet, `warn` for what changed and for what
/// waits for the person, `danger` for what failed. These are words, read at 4.5 to 1, so what waits is not in `waiting`, the colour of its
/// dot (which is made to be seen at 3 to 1); `look_rules` refuses it to `text_color`.
pub(super) fn tone_ink(tone: facts::Tone, calm: gpui_kit::Hsla, theme: &Theme) -> gpui_kit::Hsla {
    crate::agent_row::tone_ink(tone, calm, theme)
}

/// A line of facts in the colours of its pieces: quiet, but for the count of what changed and a check that failed. What does
/// not fit is cut at the end, where the last message is.
pub(super) fn facts_line(pieces: Vec<facts::Piece>, theme: Theme, size: f32) -> gpui_kit::Div {
    let last = pieces.len().saturating_sub(1);
    div()
        .flex()
        .items_center()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(size))
        .line_height(px(size + 3.5))
        .text_color(theme.text_faint)
        .children(pieces.into_iter().enumerate().map(|(at, piece)| {
            let tone = tone_ink(piece.tone, theme.text_faint, &theme);
            let span = div().text_color(tone).child(SharedString::from(piece.text));
            if at == last { span.min_w_0().flex_shrink(1.0).truncate() } else { span.flex_none() }
        }))
}

/// How wide the card of a tab is (the card of a pane's processes is as wide), and so how wide the miniature in it is: the width less the
/// padding on both sides, 296.
pub(super) const WIDTH: f32 = 320.0;
const HOVER_THUMB_W: f32 = WIDTH - 2.0 * anatomy::PAD;
const HOVER_THUMB_H: f32 = 148.0;
pub(super) const HOVER_THUMB_DELAY: Duration = Duration::from_millis(350);

/// Whether a screen is worth a drawing on a card: a program that has the whole screen (the alternate one: an editor, an agent's own
/// interface) looks like itself in a miniature, and a prompt with what it printed is a few words in a box that the lines of the card
/// say better.
fn has_picture<T: alacritty_terminal::event::EventListener>(term: &alacritty_terminal::term::Term<T>) -> bool {
    term.mode().contains(alacritty_terminal::term::TermMode::ALT_SCREEN)
}

/// Whether any pane of a card's tab has a screen of its own (a chat is told in the card's words, whatever its terminal is at).
fn any_picture(panes: &[(Rect, gpui_kit::WeakEntity<Terminal>, bool)], cx: &gpui_kit::App) -> bool {
    panes.iter().any(|(_, weak, shows_chat)| {
        !shows_chat && weak.upgrade().is_some_and(|terminal| has_picture(&terminal.read(cx).term.lock()))
    })
}

/// The miniature of a tab, when it has a picture worth showing: its panes where they lie, all of them, so that the drawing is of the
/// tab and not of one of its parts.
fn build_hover_arts(
    panes: &[(Rect, gpui_kit::WeakEntity<Terminal>, bool)],
    theme: Theme,
    cx: &gpui_kit::App,
) -> Vec<super::overview::Art> {
    if !any_picture(panes, cx) {
        return Vec::new();
    }
    panes
        .iter()
        .filter_map(|(rect, weak, shows_chat)| {
            let terminal = weak.upgrade()?;
            Some(super::overview::art_from_terminal(terminal.read(cx), *shows_chat, *rect, theme))
        })
        .collect()
}

/// What shows when a tab is rested on: its name, what it does or waits for in the colour of how it stands, a row for each fact
/// that says something (the last sentence first, the ports as links to the pages that listen there), and for a program that has the
/// whole screen its live miniature.
struct FactsCard {
    label: SharedString,
    hint: Option<SharedString>,
    rows: Vec<facts::Row>,
    panes: Vec<(Rect, gpui_kit::WeakEntity<Terminal>, bool)>,
    /// A port is a link only for a tab on this Mac: on another computer, `localhost` is not where the server is.
    local: bool,
    tab: usize,
    theme: Theme,
    /// The window the card is of, for what its two buttons do.
    workspace: gpui_kit::WeakEntity<Workspace>,
    /// The tab waits for the person: the card has Open and Answer, the two buttons that a card of the Board has for that.
    asks: bool,
    /// A button was pressed and the person is on the way to the question: what the card said is over, and it goes with the pointer.
    gone: bool,
    _tick: Option<Task<()>>,
    /// The programs of the tab, a row each (`facts::programs`), in the order they are shown.
    programs: Vec<Listed>,
    /// How many programs there are besides those shown.
    more: usize,
    /// What runs in the panes of the tab, a row each (`proc_rows`), each with its pane: the same rows as the card of the pane has,
    /// with no Stop. A press on one opens the pane's card.
    procs: Vec<(PaneId, ProcRow)>,
    /// The pane that Answer goes to when it is not one of the tab's own: a pane that one of them began, which asks.
    answer: Option<PaneId>,
    /// The card of panes: a row for each pane, in the place of `programs` and `procs` (both are empty then). Empty for a tab of one pane.
    entries: Vec<PaneEntry>,
    /// The mark of the agent that speaks for the tab, which the head wears before the name: the same tile the tab has in its strip. None for a tab that has no agent.
    head_mark: Option<Mark>,
    /// How the agent that speaks for the tab stands, as the dot before the line of how it stands says it (`mark::Status::colour`): none for a tab that stands at nothing.
    head_status: Option<mark::Status>,
    /// The member of a stack that said the tab's latest words, and those words: they stand under its name in its own row, where the card said them in a `Last` row under the list. None where no
    /// member said anything, and where the words are a note about a helper (those are told as the helper's, in the row that says whose they are).
    author: Option<(PaneId, String)>,
    /// The details of a stack are shown: where each pane works and what it runs on beside its name, what it holds in memory, and the facts under the list (the branch, the changes, the ports, the
    /// pull request). A card of panes says who is in the stack, how each stands and what was said last, and keeps the rest behind a press, as the rail's card keeps it behind More.
    details: bool,
}

/// A row of the card's list of programs, and whether a press on it goes to its pane: any pane that a tab holds is a door, the pane in another tab (the
/// tab comes in front with it) and the pane of this very tab (it comes in front: the strip draws ONE tile for the tab, so the card is where the others are
/// reached, `build133` t1; the tiles that lay behind the front one used to be those doors).
struct Listed {
    row: facts::ProgramRow<Mark>,
    link: bool,
}

/// A row of the card of panes (`build147`, t4; every look's since m2 of A681): one for each pane of the tab, the pane that has the keyboard first (the order of the strip's
/// stack), every pane the tab holds and a shell at its prompt too. It is the doors of the list of programs and the rows of what runs, in one list.
#[derive(Clone)]
struct PaneEntry {
    row: facts::ProgramRow<Mark>,
    /// How the pane stands as its dot says it: what colours the word at the right (`Status::word_colour`). None for a pane that stands at nothing.
    status: Option<mark::Status>,
    /// What the pane's programs hold in memory (`18 MB`): the right column of a row that has no word, and none for a row that has one.
    memory: Option<String>,
    /// A press brings the pane in front: any pane that a tab holds is a door, the pane of another tab too (the tab comes in front with it).
    link: bool,
}

/// How many rows of what runs the card lists before it counts the rest.
const PROCS_SHOWN: usize = 4;
/// How many panes the card of a stack lists before it counts the rest: a stack is listed whole as far as a card can stand, where the list of programs stops at eight.
const MEMBERS_SHOWN: usize = 12;
/// How many lines the latest words of a stack take under the name of whoever said them.
const REPLY_LINES: usize = 2;
/// How large the mark of a row of the list of programs is (the row is `anatomy::ROW` high at the least, and taller with a sentence).
const PROGRAM_MARK: f32 = agent_row::MARK;
/// What the words of a row have in the card: its width less the card's padding, the mark and the gaps round the words (`agent_row::lines`
/// takes the age and the word away from a row that has less).
const ROOM: f32 = WIDTH - 2.0 * anatomy::PAD - PROGRAM_MARK - 16.0;
/// How large the plain glyph of a pane in the card of panes is: a point under the box of its mark, so that the picture has air round it.
const PANE_GLYPH: f32 = crate::controls::ICON;
/// What is kept free of the line under a name when its facts are fitted: the measure of a line is not the box's to the last hair, and a text that fills its box to the pixel is cut by the next frame.
const SLACK: f32 = 4.0;

/// Which piece of the hairline a row of the card's lists draws, from whether each row is one that another pane began (`ProgramRow::kid`). A row that has others under it hangs the line from under
/// its mark; each of the others draws it down through its row, and the last of them down to its middle, where the elbow turns into the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Guide {
    /// A row that others stand under: from under its mark to its foot.
    UnderMark,
    /// A row of the others with one more of them after it: all of its height.
    Through,
    /// The last of the others: down to its middle.
    Last,
}

/// The piece of the hairline that the row at `at` draws, among rows of which `kids` says whether each was begun by another: none for a row that has none under it and is none of theirs.
fn guide_of(kids: &[bool], at: usize) -> Option<Guide> {
    let under = kids.get(at + 1).copied().unwrap_or(false);
    match (kids.get(at).copied().unwrap_or(false), under) {
        (false, true) => Some(Guide::UnderMark),
        (true, true) => Some(Guide::Through),
        (true, false) => Some(Guide::Last),
        (false, false) => None,
    }
}

/// What a row of the card draws of the connector that the list's helpers hang by (`nest_rows::connector`), from the piece `guide_of` says it is: the stem under the middle of the mark of the row above, and the elbow
/// into each of the rows under it. The card's rows are as tall as their lines say, so the pieces are laid by the row's own height (halves of it), and the stem runs on over the gap to the next row, where the
/// pieces of two rows are one line. The rows stand `nest_rows::CARD_IN` in, and the ink is the card's own (`Tone::Floating`), the surface a row of it stands on. `rooted` says the helpers hang from the
/// head of the card (the first row is a helper's: the Manager is the head and its row is not repeated), whose tile the stem is the middle of; else they hang from the row above them.
fn guide_pieces(guide: Option<Guide>, rooted: bool, theme: Theme) -> Vec<gpui_kit::AnyElement> {
    let part = guide.map(|guide| match guide {
        Guide::UnderMark => nest_rows::Part::Under,
        Guide::Through => nest_rows::Part::Through,
        Guide::Last => nest_rows::Part::Last,
    });
    let lane = if rooted { nest_rows::Lane::head(anatomy::ROW_GAP) } else { nest_rows::Lane::card(PROGRAM_MARK, anatomy::ROW_GAP) };
    nest_rows::connector(part, lane, crate::design::Tone::Floating, false, theme)
}

#[cfg(test)]
thread_local! {
    /// The line under the name of each row as the frames since the last clear fitted it (tests only): what a window test measures against the box that drew it.
    static FITTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The row of a member in the card of a stack at rest: who it is and how it stands (its mark, its name, its word), and nothing of where it works or what it runs on, which are the details.
fn plain_row(row: &facts::ProgramRow<Mark>, status: Option<mark::Status>) -> agent_row::Row {
    agent_row::Row { folder: None, branch: None, how: None, beside: false, ..agent_row::Row::of_program(row, status) }
}

/// The row of an agent's panel for a program of this card, with the facts under its name fitted to the room that line has (`fit::fit`): never cut in the middle of a fact (his A949e), the
/// path gives way from its left and the model stays. `memory` is what stands at the right of a row that has no word.
fn fitted_row(row: &facts::ProgramRow<Mark>, status: Option<mark::Status>, memory: Option<&str>, window: &Window) -> agent_row::Row {
    let mut said = agent_row::Row::of_program(row, status);
    let room = place_room(&said, memory, window);
    let place = fit::fit(fit::Place { folder: said.folder.take(), branch: said.branch.take(), how: said.how.take() }, |text| {
        fit::measure(window, text, agent_row::PLACE_SIZE, false) <= room
    });
    #[cfg(test)]
    FITTED.with(|fitted| fitted.borrow_mut().push(place.joined()));
    said.folder = place.folder;
    said.branch = place.branch;
    said.how = place.how;
    said
}

/// What the place of a row has: the room of the words (`ROOM`, which already holds the gap before what stands at their right) less that piece, the state word with its age (the word
/// is measured in medium, the weight it has where it is loud) or what a program holds in memory, less the step in of a program that another one began, and less the name when the
/// place stands beside it (`Row::beside`: the card of a tab is one line for a pane).
fn place_room(said: &agent_row::Row, memory: Option<&str>, window: &Window) -> f32 {
    let lines = agent_row::lines(said, ROOM);
    let end = match lines.word {
        Some(word) => {
            let age = lines.age.map_or(0.0, |age| 5.0 + fit::measure(window, &age, agent_row::END_SIZE, false));
            fit::measure(window, &word, agent_row::END_SIZE, true) + age
        }
        None => memory.map_or(0.0, |memory| fit::measure(window, memory, agent_row::END_SIZE, false)),
    };
    let kid = if said.kid { nest_rows::CARD_IN } else { 0.0 };
    let name = if said.beside { fit::measure(window, &said.name, agent_row::NAME_SIZE, false) + agent_row::BESIDE_GAP } else { 0.0 };
    (ROOM - end - kid - name - SLACK).max(0.0)
}

impl Render for FactsCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.gone {
            return div().into_any_element();
        }
        // What is measured below (the facts of a row, fitted to the room they have) is measured in this window's own text.
        let window = &*window;
        // The card is made once, when the pointer comes to rest on the tab, and it stays while the pointer rests: the look that the window has NOW is
        // the card's, so a look chosen in that time (the palette, a key) reaches it and the card is not left in the look it was made in (b508).
        if let Ok(now) = self.workspace.read_with(&*cx, |workspace, _| workspace.theme) {
            self.theme = now;
        }
        let theme = self.theme;
        let (local, tab) = (self.local, self.tab);
        let arts = build_hover_arts(&self.panes, theme, cx);
        // What asks for the person has the two buttons the Board gives it: go to the tab, and go to the question. Pressed, they take
        // the person there and the card goes.
        let answer = self.answer;
        let buttons = self.asks.then(|| {
            let button = |act: Act, kind: widgets::Kind, name: &'static str| {
                let workspace = self.workspace.clone();
                probe::named(
                    widgets::button((name, tab), act.label(), kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.gone = true;
                        cx.notify();
                        let _ = workspace.update(cx, |workspace, cx| {
                            // The question of a pane that one of the tab's began is answered where that pane is.
                            let at = match act {
                                Act::Answer => answer.and_then(|pane| workspace.tab_of_pane(pane)).unwrap_or(tab),
                                _ => tab,
                            };
                            workspace.board_do(act, at, window, cx)
                        });
                    })),
                    move || format!("{name}-{tab}"),
                )
            };
            // The card's one foot, at its bottom right: Open, then Answer, the one that is wanted, last.
            probe::named(
                anatomy::foot([
                    button(Act::Resume, widgets::Kind::Secondary, "tab-card-open").into_any_element(),
                    button(Act::Answer, widgets::Kind::Primary, "tab-card-answer").into_any_element(),
                ]),
                move || format!("tab-card-foot-{tab}"),
            )
        });
        // How the tab stands has the whole width under the name, in its tone; each other fact is a row of its own.
        let state = self.rows.first().filter(|row| row.is_state()).cloned();
        // A card of panes keeps the calm facts behind the press of its dots (`details`); what is loud, a check that fails, is said whatever is pressed.
        let compact = !self.entries.is_empty() && !self.details;
        let is_shown = |row: &facts::Row| !row.is_state() && (!compact || matches!(row.tone, facts::Tone::Failing | facts::Tone::Waiting));
        let has_rows = self.rows.iter().any(is_shown);
        // A card of panes has a row for each pane, and a row says the pane's name, its folder and how it stands: the head would say all of it again (his A1013d, «текст портянками»).
        // It stays for what the rows cannot say, a question to answer or a failure, and for a tab that has no rows (one pane), where it is the one place that says how the tab stands.
        // The helpers of a Manager hang from the head, which is where the Manager is said once: a card with helpers has it, loud or not.
        let hangs = self.programs.first().is_some_and(|listed| listed.row.kid) || self.entries.first().is_some_and(|entry| entry.row.kid);
        let head_drawn = self.entries.is_empty() || hangs || state.as_ref().is_some_and(|row| row.tone != facts::Tone::Calm);
        let rows = self.rows.iter().filter(|row| is_shown(row)).cloned().enumerate().map(|(at, row)| {
            let tone = tone_ink(row.tone, theme.text, &theme);
            let says_itself = row.says_itself();
            // `Last`, and whose words they are and when they were said, on the label's line (the words may be cut to two lines, and the line of their author is never cut).
            let label_line = row.label_line();
            let value = if row.links.is_empty() || !local {
                div().min_w_0().line_clamp(2).text_ellipsis().text_color(tone).child(SharedString::from(row.value)).into_any_element()
            } else {
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(9.0))
                    .children(row.links.iter().map(|&port| {
                        probe::named(
                            div()
                                .id(("tab-port", usize::from(port)))
                                .cursor_pointer()
                                // accent: press — the port link of a tab, which opens it in the browser
                                .text_color(theme.accent)
                                .hover(|style| style.opacity(0.7))
                                .on_click(move |_, _, cx| cx.open_url(&format!("http://localhost:{port}")))
                                .child(SharedString::from(format!(":{port}"))),
                            move || format!("tab-port-{tab}-{port}"),
                        )
                    }))
                    .into_any_element()
            };
            // A fact is its label over its value, both from the one left edge of the card, where the name, the line of how the tab stands
            // and the marks of the programs begin too. The label stood in a column of its own at the left and the value at 88 points from
            // the edge, a place that nothing above it was at, and the two were of two sizes in one line, on two baselines; stacked, there is
            // no column to be off and no line to share.
            let label = probe::named(anatomy::label(&theme, label_line), move || format!("tab-card-label-{tab}-{at}"));
            let value = probe::named(anatomy::sub(theme.text).child(value), move || format!("tab-card-value-{tab}-{at}"));
            // `3 files changed` says what it is: a caption over it (`Changes`) said it twice, and made the foot of the card two lines for one fact.
            let fact = if says_itself { div().flex().flex_col().child(value) } else { anatomy::fact(label, value) };
            probe::named(fact, move || format!("tab-card-fact-{tab}-{at}"))
        });
        // The programs of the tab: a row for each, with the mark of its pane, its name, what its agent said last in a line of its own and the
        // folder under it, and at the right how it stands in the colour of how it stands (a program that runs has no word). What another pane
        // began is a step in and has the branch that its own tab has (`tab_started_by`); a row is a link to its pane, in this tab or in another.
        let programs = (!self.programs.is_empty()).then(|| {
            let kids: Vec<bool> = self.programs.iter().map(|listed| listed.row.kid).collect();
            let rooted = kids.first().copied().unwrap_or(false);
            let rows = self.programs.iter().enumerate().map(|(at, listed)| {
                let (row, pane) = (&listed.row, listed.row.pane);
                let (tint, face) = row.mark.clone();
                let workspace = self.workspace.clone();
                // The row is the one row of an agent's panel (`agent_row`): the name, what the agent said as the middle line (a size of the
                // folder's and one step nearer the ink, cut by the width of the words so that a long sentence never pushes the word at the right
                // out of the card), the folder and the model under it, and at the right the word and, from a minute, its age. A row is
                // `anatomy::ROW` high at the least and grows with its lines: a row with a sentence has three, and its mark and its word stay
                // in the middle of them.
                let line = agent_row::draw(
                    &fitted_row(row, None, None, window),
                    ROOM,
                    theme,
                    agent_row::Parts {
                        mark: mark::tile(PROGRAM_MARK, tint, face, None, theme, ("tab-program-mark", u64::from(pane))).into_any_element(),
                        tail: None,
                        actions: Vec::new(),
                        names: agent_row::Names {
                            word: None,
                            age: Some(format!("tab-card-program-age-{tab}-{at}")),
                            says: Some(format!("tab-card-said-{tab}-{at}")),
                            place: Some(format!("tab-card-program-place-{tab}-{at}")),
                        },
                    },
                )
                .when(row.kid, |this| this.pl(px(nest_rows::CARD_IN)))
                .children(guide_pieces(guide_of(&kids, at), rooted, theme))
                .id(("tab-program", u64::from(pane)))
                .when(listed.link, |this| {
                        controls::fade_fill(this.cursor_pointer(), controls::hover_fill(&theme)).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.gone = true;
                                cx.notify();
                                let _ = workspace.update(cx, |workspace, cx| workspace.reveal(pane, window, cx));
                            },
                        ))
                    });
                probe::named(line, move || format!("tab-card-program-{tab}-{at}"))
            });
            let more = (self.more > 0).then(|| {
                div()
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .pl(px(PROGRAM_MARK + 8.0))
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(tr_f!("+ {} more", self.more)))
            });
            probe::named(div().flex().flex_col().gap(px(anatomy::ROW_GAP)), move || format!("tab-card-programs-{tab}")).children(rows).children(more)
        });
        // What runs in the tab's panes: the same rows as the card of a pane has (the mark, the name with the folder under it), with what it
        // holds in memory at the end (a Thread's program, how long it has been there), or how it stands when it is not running, and no Stop. A press opens the card of its pane.
        let procs = (!self.procs.is_empty()).then(|| {
            let rows = self.procs.iter().take(PROCS_SHOWN).enumerate().map(|(at, (pane, row))| {
                let pane = *pane;
                let end = proc_card::tab_end(row, theme);
                let workspace = self.workspace.clone();
                let line = proc_card::row_element(row, theme, ("tab-card-proc", at), end)
                    .cursor_pointer()
                    .map(|line| controls::fade_fill(line, controls::hover_fill(&theme)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.gone = true;
                        cx.notify();
                        let _ = workspace.update(cx, |workspace, cx| {
                            if workspace.reveal(pane, window, cx) {
                                workspace.open_pane_proc_popover(pane, cx);
                            }
                        });
                    }));
                probe::named(line, move || format!("tab-card-proc-{tab}-{at}"))
            });
            let more = self.procs.len().checked_sub(PROCS_SHOWN).filter(|more| *more > 0).map(|more| {
                div()
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .pl(px(crate::design::SM))
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(tr_f!("+ {more} more", more = more)))
            });
            probe::named(div().flex().flex_col().gap(px(anatomy::ROW_GAP)), move || format!("tab-card-procs-{tab}")).children(rows).children(more)
        });
        // The card of panes (`build147`, t4; Rex's popover): a row for each pane, the pane in front first as the stack stands: Rex's plain glyph of the
        // pane (its mark with no card behind it), the name and the folder dim under it (and between them what its agent said last, when it has said something), and
        // at the right how the pane stands in the colour its dot has, or else what it holds in memory, never both. A press on a row brings its pane in front and the card goes, as a press on a row of the list of programs does.
        let pane_list = (!self.entries.is_empty()).then(|| {
            let shown = self.entries.len().min(MEMBERS_SHOWN);
            let kids: Vec<bool> = self.entries.iter().take(shown).map(|entry| entry.row.kid).collect();
            let rooted = kids.first().copied().unwrap_or(false);
            let rows = self.entries.iter().take(shown).enumerate().map(|(at, entry)| {
                let (row, pane) = (&entry.row, entry.row.pane);
                let (_, face) = row.mark.clone();
                let workspace = self.workspace.clone();
                // What it holds in memory stands at the right of a row that has no word, never beside one, and it is one of the details.
                let held = entry.memory.clone().filter(|_| row.word.is_none() && self.details);
                let memory = held.clone().map(|memory| {
                    probe::named(
                        div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(memory)),
                        move || format!("tab-card-row-memory-{tab}-{at}"),
                    )
                    .into_any_element()
                });
                // The same row as the list of programs has (`agent_row`), with Rex's plain glyph of the pane for its mark: who it is and how it stands, and under its name the latest words of the
                // stack when it said them, whatever state it stands in. Where it works and what it runs on are the details.
                let mut said = if self.details { fitted_row(row, entry.status, held.as_deref(), window) } else { plain_row(row, entry.status) };
                if let Some((_, reply)) = self.author.as_ref().filter(|(author, _)| *author == pane) {
                    said.says = Some(reply.clone());
                    said.says_lines = REPLY_LINES;
                }
                let line = agent_row::draw(
                    &said,
                    ROOM,
                    theme,
                    agent_row::Parts {
                        mark: probe::named(
                            div()
                                .w(px(PROGRAM_MARK))
                                .h(px(PROGRAM_MARK))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(widgets::plain_face(face, PANE_GLYPH, theme.text)),
                            move || format!("tab-card-row-mark-{tab}-{at}"),
                        )
                        .into_any_element(),
                        tail: memory,
                        actions: Vec::new(),
                        names: agent_row::Names {
                            word: Some(format!("tab-card-row-word-{tab}-{at}")),
                            age: Some(format!("tab-card-row-age-{tab}-{at}")),
                            says: Some(format!("tab-card-said-{tab}-{at}")),
                            place: Some(format!("tab-card-row-place-{tab}-{at}")),
                        },
                    },
                )
                .when(row.kid, |this| this.pl(px(nest_rows::CARD_IN)))
                .children(guide_pieces(guide_of(&kids, at), rooted, theme))
                .id(("tab-card-row", u64::from(pane)))
                .when(entry.link, |this| {
                        controls::fade_fill(this.cursor_pointer(), controls::hover_fill(&theme)).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.gone = true;
                                cx.notify();
                                let _ = workspace.update(cx, |workspace, cx| workspace.reveal(pane, window, cx));
                            },
                        ))
                    });
                probe::named(line, move || format!("tab-card-row-{tab}-{at}"))
            });
            let more = self.entries.len().checked_sub(shown).filter(|more| *more > 0).map(|more| {
                div()
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .pl(px(PROGRAM_MARK + 8.0))
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(tr_f!("+ {more} more", more = more)))
            });
            probe::named(div().flex().flex_col().gap(px(anatomy::ROW_GAP)), move || format!("tab-card-rows-{tab}")).children(rows).children(more)
        });
        // The press that shows the details of a stack stands at the foot of its list, the dots that the rail's card has for its own (More), and only where there is something behind it: nothing is made up.
        // The facts open under the dots, so that the dots stay where they were pressed and a second press is at the same place.
        let has_details = !self.entries.is_empty()
            && (self.entries.iter().any(|entry| entry.row.folder.is_some() || entry.row.how.is_some() || entry.memory.is_some())
                || self.rows.iter().any(|row| !row.is_state() && !matches!(row.tone, facts::Tone::Failing | facts::Tone::Waiting)));
        let dots = has_details.then(|| {
            let button = controls::icon_button(("tab-card-more", tab), crate::assets::MORE, theme).tip(tr!("More"), None).selected(self.details).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.details = !this.details;
                    cx.notify();
                },
            ));
            div().flex().justify_end().child(probe::named(button, move || format!("tab-card-more-{tab}")))
        });
        // The picture has no caption over it: what the tab says of itself is in the rows below, once.
        // It is a thumbnail, a Tile: the panes in it take the corner of a card at the top of the picture, so the frame round it has that corner too.
        let thumb = (!arts.is_empty()).then(|| {
            probe::named(
                div()
                    .relative()
                    .w(px(HOVER_THUMB_W))
                    .h(px(HOVER_THUMB_H))
                    .flex_none()
                    .shaped(Form::Tile)
                    .overflow_hidden()
                    .bg(crate::theme::to_hsla(theme.term.bg))
                    .border_1()
                    .border_color(crate::design::edge_on(&theme, crate::theme::to_hsla(theme.term.bg)))
                    .child(super::overview::hover_thumbnail(arts, theme)),
                || "tab-hover-thumb".to_string(),
            )
        });
        // The head, a row of the kit of cards: the mark of the agent that speaks for the tab (the tile the tab has in its strip), its name, and under the name how the tab stands as
        // words in the colour of how it stands with the dot that its mark has, or else what the place says of it (the folder). What asks for the person or has failed is read
        // first: it has the four lines of a question and the others two.
        let lead = match &self.head_mark {
            Some((tint, face)) => {
                card_kit::Lead::Mark(mark::tile(card_kit::TILE, *tint, face.clone(), None, theme, ("tab-card-head-mark", tab as u64)).into_any_element())
            }
            None => card_kit::Lead::Nothing,
        };
        let mut head = card_kit::Row::new(lead, self.label.clone()).lead_part("mark").parts(format!("tab-card-head-{tab}")).note_name(format!("tab-card-state-{tab}"));
        if let Some(row) = state {
            let ink = tone_ink(row.tone, widgets::tip_hint(theme), &theme);
            if row.tone != facts::Tone::Calm {
                // What asks for the person or has failed sits in a well of its colour: the reason on top, and the question or what failed under it, read whole (up to four lines, where Rex Beta's well
                // gives it two: a question is answered from this card). The well says how the tab stands, so no dot stands before it.
                let (reason, message) = facts::reason_and_message(&row.value);
                head = head.note_well(ink, SharedString::from(reason.to_string())).note(SharedString::from(message.unwrap_or_default().to_string())).note_lines(4);
            } else {
                head = head.note(SharedString::from(row.value)).note_ink(ink).note_lines(2);
                if let Some(status) = self.head_status {
                    head = match status {
                        // A tab at work: the pie of the number a program of it says with the number beside it, or the sign of the work where none says one (b3330).
                        mark::Status::Working => head.note_sign(self.work_sign(cx)),
                        other => head.note_dot(other.colour(theme)),
                    };
                }
            }
        } else if let Some(hint) = self.hint.clone() {
            head = head.note(hint).note_ink(widgets::tip_hint(theme)).note_lines(2);
        }
        // The stem of the helpers' connector begins under the tile that the head wears and runs down into the list (`nest_rows::Lane::head`).
        let stem = if hangs { nest_rows::connector(Some(nest_rows::Part::Under), nest_rows::Lane::head(anatomy::GAP), crate::design::Tone::Floating, false, theme) } else { Default::default() };
        let head = probe::named(head.build(&theme).relative().children(stem), move || format!("tab-card-head-{tab}"));
        let facts = has_rows.then(|| {
            probe::named(div().flex().flex_col().gap(px(anatomy::GAP)), move || format!("tab-card-facts-{tab}")).children(rows)
        });
        // The anatomy of a card says the rest: its corner, its tone and its one ring (no border, no shadow of our own), its padding and the
        // room between its parts, with no line between them, and the foot last.
        probe::named(
            probe::named(anatomy::frame(&theme, crate::design::Tone::Floating), || "tab-card".to_string())
                .w(px(WIDTH))
                .max_w(px(WIDTH))
                .p(px(anatomy::PAD))
                .gap(px(anatomy::GAP))
                // A press on the card is the card's: where it is held over a pane (a strip's card is), the press that a control of it does not take, the dots among them, must not
                // reach the pane beneath and bring it in front. What a row or a button does with its own press comes first, as it is above this.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .children(thumb)
                .children(head_drawn.then_some(head))
                .children(programs)
                .children(procs)
                .children(pane_list)
                .children(dots)
                .children(facts)
                .children(buttons),
            move || format!("tab-card-{tab}"),
        )
        .into_any_element()
    }
}

impl FactsCard {
    /// What stands before the line of how a tab at work stands, in the head: the pie of the number that a program of the tab says, with the number beside it, or else the sign of the work.
    /// The card is its own view and reads the window for what the tab's programs say each time it is drawn, so that the pie follows the program.
    fn work_sign(&self, cx: &gpui_kit::App) -> gpui_kit::AnyElement {
        use gpui_kit::IntoElement as _;
        let theme = self.theme;
        let (shown, in_front) = self.workspace.upgrade().map_or((None, false), |workspace| {
            let workspace = workspace.read(cx);
            (workspace.card_progress(self.tab, cx), workspace.line_up_in_front(self.tab, cx))
        });
        match shown.filter(|shown| crate::progress_bar::pie::fraction(*shown).is_some()) {
            Some(shown) => crate::progress_bar::pie::sign(shown, &theme, &format!("card-{}", self.tab)).into_any_element(),
            None => {
                use crate::work_motion::{Beat, Place, Size};
                crate::work_motion::mark(Place::Tab, Size::Row, in_front, theme.working(), Beat::Own(("tab-card-sign", self.tab as u64).into()))
            }
        }
    }
}

/// What goes under the name of a card when it has no line of how the tab stands: the hint the place gives (the folder, on the strip),
/// and not what the `Last` row says already. With a state line the hint is not wanted: the line is what the tab says under its name.
fn hint_of(hint: Option<String>, found: &Facts) -> Option<String> {
    if found.state.is_some() {
        return None;
    }
    hint.filter(|hint| !said_on_last_row(hint, found.last.as_ref())).filter(|hint| !hint.trim().is_empty())
}

/// Whether a line that would stand under the name of a tab says what the card's `Last` row already says: it is the first sentence
/// of the same message, as the line of a tab whose agent is done is. It is read as the row was made (`first_sentence`: marks and
/// blanks do not tell it apart, and the line may go on or be cut), and a line about something else (what a tab does just now,
/// the folder it is in) is not that.
fn said_on_last_row(hint: &str, last: Option<&Last>) -> bool {
    let (Some(last), Some(said)) = (last, facts::first_sentence(hint)) else {
        return false;
    };
    last.text.starts_with(&said)
}

/// The facts a card has under its head (`facts::card`), and no `Last` row when the rows of its programs say what that row would: with a
/// list of programs each agent's row has what THAT agent said (`ProgramRow::said`), and the tab's `Last` row, the sentence of the first
/// pane that has one, is one of them. A tab with no list (one program) has no row to say it, so its `Last` row stays as it was.
fn tab_card_rows(found: &Facts, programs: &[Listed], now: u64) -> Vec<facts::Row> {
    rows_without_what_a_row_says(found, programs.iter().map(|listed| &listed.row), now)
}

/// `tab_card_rows` for the card of panes (`build147`): its rows carry what each agent said, as those of the list of programs do, so the `Last` row is left out
/// in the same case.
fn pane_card_rows(found: &Facts, entries: &[PaneEntry], now: u64) -> Vec<facts::Row> {
    rows_without_what_a_row_says(found, entries.iter().map(|entry| &entry.row), now)
}

fn rows_without_what_a_row_says<'a>(found: &Facts, rows: impl IntoIterator<Item = &'a facts::ProgramRow<Mark>>, now: u64) -> Vec<facts::Row> {
    let rows: Vec<&facts::ProgramRow<Mark>> = rows.into_iter().collect();
    // The helpers the card lists: a last word of the Manager that is a note about one of them is told as that helper's.
    let family: Vec<&str> = rows.iter().filter(|row| row.kid).map(|row| row.name.as_str()).collect();
    let said_on_a_row = found.last.as_ref().is_some_and(|last| facts::rows_say(rows.iter().copied(), last));
    let card = if said_on_a_row { facts::card_with(&Facts { last: None, ..found.clone() }, now, &family) } else { facts::card_with(found, now, &family) };
    super::sidebar::git_status(card)
}

/// How a tab stands, for its card.
struct CardState {
    /// What it does or waits for, in the colour of how it stands (`facts::state_line`); none for a tab with nothing to say.
    line: Option<(String, facts::Tone)>,
    /// The pane that speaks for the tab waits for the person, or a pane that one of the tab's began does: the card then has the two
    /// buttons that go to the question.
    asks: bool,
    /// The programs of the tab (see `facts::programs`), with what is a link among them.
    programs: Vec<Listed>,
    /// The pane that asks, when it is one that a pane of the tab began and stands in a tab of its own: Answer goes to its question.
    answer: Option<PaneId>,
    /// How many programs the card does not show: it counts them in a line (`+ 3 more`).
    more: usize,
    /// What runs in the tab's panes (see `Workspace::tab_proc_rows`).
    procs: Vec<(PaneId, ProcRow)>,
    /// The rows of the card of panes (`Workspace::pane_entries`): for a tab of two panes or more.
    entries: Vec<PaneEntry>,
    /// The mark of the agent that speaks for the tab (the pane the sidebar picks), where one does: the head of the card wears it.
    mark: Option<Mark>,
    /// How that agent stands (`mark::Status::of`), for the dot of the line that says it.
    status: Option<mark::Status>,
    /// The pane whose mark the head wears: the head says it, so its own row in the lists under the head is the head over again and the card leaves it out (`facts::under_head`); its helpers hang
    /// from the head. None where the head wears no mark.
    head_pane: Option<PaneId>,
}

impl Workspace {
    /// How the tab with the id `id` stands, as its card says it: what the vertical sidebar's row of it says under its name (the
    /// pane that speaks for the tab, in the words every place has for an agent, but not cut to one line: a question is read whole
    /// here), and the last step it took for when that says no more than that it works. A pane that one of the tab's began, in a tab of
    /// its own, and asks, speaks for the tab: the line says its question in the colour of waiting, and the buttons go to it. None when
    /// the tab is gone.
    fn card_state(&self, id: u64, cx: &gpui_kit::App) -> Option<CardState> {
        self.card_state_of(id, None, cx)
    }

    /// The same for the card of one pane of the tab (`only`): how that pane stands, the programs it lists and what runs in it.
    fn card_state_of(&self, id: u64, only: Option<PaneId>, cx: &gpui_kit::App) -> Option<CardState> {
        let (ix, tab) = self.tabs.iter().enumerate().find(|(_, tab)| tab.id == id)?;
        let agents = self.agents(cx);
        let own = only.map_or_else(|| self.float.panes(tab), |only| vec![only]);
        let badges = self.badges(&own, &agents);
        let agent_of = |pane: PaneId| agents.iter().find(|agent| agent.key == (self.machine.clone(), pane));
        // The pane that speaks for the tab is the one the sidebar picks: what asks, then what failed, then what is done, then what works.
        let lead = self.lead_badge(&badges, tab.focused, |pane| agent_of(pane).is_some())?;
        let lines = self.program_lines_of(ix, only, &agents, cx);
        // A pane that one of the tab's began asks: the question is its, and so are the line and the button, also when the pane that began
        // it waits as well. The server makes a pane wait whose helper asks (and the pane is not at work), saying the helper's question in
        // its own words: it is the same question, and it is answered where it is asked.
        let asking = facts::asking_kid(&lines, &own).and_then(|line| Some((line, self.tab_of_pane(line.pane)?)));
        let (speaker, look, spoken_in) = match asking {
            Some((line, at)) => (line.pane, rail::Look::Waiting, at),
            None => (lead.pane, lead.look, ix),
        };
        // A tab with no agent has its folder where an agent's words are: that says where it is, and not how it stands.
        // Why the pane that speaks waits for the person, where the window knows: the bare `Needs you` says it (`reason.rs`).
        let reason = self.reason_of_pane(speaker).filter(|_| look == rail::Look::Waiting);
        let (said, held) = match agent_of(speaker) {
            Some(agent) => {
                let sentence = agent.say_with(look, agent.message.as_deref(), |view| view.sentence());
                let said = crate::sidebar::second_line(look, &sentence, agent.task.as_deref());
                (crate::reason::told_waiting(&said, reason, 160), Some(agent.for_secs))
            }
            // A shell that waits for a password has nothing else to say of how it stands, and it says that.
            None if reason == Some(crate::reason::Reason::Password) => (crate::reason::told(look.word(), reason, 160), None),
            None => (String::new(), None),
        };
        let step = match only {
            Some(_) => self.facts.steps.get(&speaker).and_then(|steps| steps.list().last().map(|(_, text)| text.to_string())),
            None => self.tab_steps(spoken_in).pop().map(|(_, step)| step),
        };
        let line = facts::state_line(look.state(), &said, step.as_deref(), held);
        let rows = facts::programs(&lines);
        let (shown, more) = facts::cut_programs(&rows);
        let programs: Vec<Listed> = shown
            .iter()
            .map(|row| Listed { row: row.clone(), link: self.tab_of_pane(row.pane).is_some() })
            .collect();
        let listed: Vec<PaneId> = programs.iter().map(|listed| listed.row.pane).collect();
        let procs = self.tab_proc_rows_of(ix, only, &listed, cx);
        // A password is given in the pane, to the program that reads it, and never to a button of a card: no Answer for it.
        let asks = look == rail::Look::Waiting && reason != Some(crate::reason::Reason::Password);
        let entries = if only.is_some() { Vec::new() } else { self.pane_entries(ix, &lines, &badges, cx) };
        // The row of a pane that sleeps says so in place of its `Done`, with no colour of a state, unless what it finished is still unseen: that is the news, and the row keeps its dot.
        let entries = entries
            .into_iter()
            .map(|mut entry| {
                if let Some(sleep) = mark::Sleep::unless_unseen(agent_of(entry.row.pane).and_then(rail::Agent::rests), entry.status) {
                    entry.row.word = Some(sleep.word().to_string());
                    entry.status = None;
                }
                entry
            })
            .collect::<Vec<_>>();
        // The head wears the mark of the agent that speaks for the tab (the tab's own pane, not the helper that asks), where there is one.
        let mark = agent_of(lead.pane).and_then(|_| lines.iter().find(|line| line.pane == lead.pane)).map(|line| line.mark.clone());
        // A pane that sleeps does not say `Done`, which is what an agent that is up and finished says (`Agent::rests`): the line says `Asleep`, in the quiet tone, and the dot of the line is none. A result
        // that is still unseen is said instead (`Sleep::unless_unseen`), as the row of the tab says it.
        let sleeps = |pane: PaneId| {
            let unseen = badges.iter().find(|badge| badge.pane == pane).and_then(Badge::status);
            mark::Sleep::unless_unseen(agent_of(pane).and_then(rail::Agent::rests), unseen)
        };
        let sleeping = sleeps(speaker).filter(|_| asking.is_none());
        let line = match sleeping {
            Some(sleep) => Some((sleep.word().to_string(), facts::Tone::Calm)),
            None => line,
        };
        let status = mark::Status::of(look, false).filter(|_| sleeping.is_none());
        let head_pane = mark.as_ref().map(|_| lead.pane);
        // What asks is not the tab's own pane: the line says whose it is, after the question, unless the card lists that helper under it, where its row says it with the word of its state.
        let listed_below = |asker: PaneId| {
            if entries.is_empty() { programs.iter().any(|listed| listed.row.pane == asker) } else { entries.iter().any(|entry| entry.row.pane == asker) }
        };
        let line = line.map(|(text, tone)| match asking {
            Some((asker, _)) if !listed_below(asker.pane) => (format!("{text} \u{b7} {}", facts::called(asker)), tone),
            _ => (text, tone),
        });
        Some(CardState { line, asks, programs, answer: asking.map(|(line, _)| line.pane), more, procs, entries, mark, status, head_pane })
    }

    /// The rows of the card of panes (`PaneEntry`) for the tab at `ix`, in every look and when the tab holds two panes or more: the pane that has the keyboard
    /// first and the others in the order they lie (the order of the strip's stack), then the panes those began that stand in other tabs. A pane that stands at
    /// nothing (a shell, an agent that has said nothing) has what its programs hold in memory at the right instead of a word, where the window can look at them.
    fn pane_entries(&self, ix: usize, lines: &[facts::PaneLine<Mark>], badges: &[Badge], cx: &gpui_kit::App) -> Vec<PaneEntry> {
        let Some(tab) = self.tabs.get(ix) else {
            return Vec::new();
        };
        let own = self.float.panes(tab);
        let mut lines = lines.to_vec();
        lines.sort_by_key(|line| (!own.contains(&line.pane), line.pane != tab.focused));
        let on_this_computer = self.machine.is_none();
        facts::pane_rows(&lines, &own)
            .into_iter()
            .map(|row| {
                let status = badges.iter().find(|badge| badge.pane == row.pane).and_then(Badge::status);
                let memory = (row.word.is_none() && on_this_computer)
                    .then(|| self.settled_rows(row.pane, false, cx).iter().filter(|proc| proc.runs()).map(|proc| proc.memory).sum::<u64>())
                    .filter(|bytes| *bytes > 0)
                    .map(crate::figures::size_words);
                let link = self.tab_of_pane(row.pane).is_some();
                PaneEntry { row, status, memory, link }
            })
            .collect()
    }

    /// The card of the tab at `ix`, for what shows when it is rested on, or none when the tab has nothing to say of itself.
    /// It stays when the pointer goes onto it, which is what makes a link in it something to click.
    pub(super) fn facts_card(
        &self,
        ix: usize,
        label: String,
        hint: Option<String>,
        cx: &Context<Self>,
    ) -> Option<impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static + use<>> {
        self.facts_card_of(ix, None, label, hint, cx)
    }

    /// The card of one pane of the tab at `ix` (`only`), or of the whole tab: the card is the same, and for one pane it has that pane's rows alone. A pane that has nothing to say
    /// of itself has none, as the tab in front has none (it is not told by its being in front, nor by its neighbours).
    pub(super) fn facts_card_of(
        &self,
        ix: usize,
        only: Option<PaneId>,
        label: String,
        hint: Option<String>,
        cx: &Context<Self>,
    ) -> Option<impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static + use<>> {
        let found = self.tab_facts_of(ix, only, cx);
        let inactive = only.is_none() && ix != self.active && !self.tabs.get(ix).is_some_and(|tab| tab.pinned);
        // A tab of two panes or more is a stack, and its card is the list of its panes whatever the panes say.
        let a_stack = only.is_none() && self.tabs.get(ix).is_some_and(|tab| self.float.panes(tab).len() >= 2);
        // The tab in front says nothing of itself when it has no facts, unless it has programs to list, or something runs in it. A pane's card says nothing when its facts make no row (a branch that
        // is the default one and has no changes: `facts::card_with`) and no agent runs in it to say how it stands: the head of the pane names it already, and a card of its name alone is noise (b3332).
        let bare = found.is_empty()
            || (only.is_some()
                && facts::card_with(&found, 0, &[]).is_empty()
                && !self.program_lines_of(ix, only, &self.agents(cx), cx).iter().any(|line| line.agent.is_some()));
        if bare
            && !inactive
            && !a_stack
            && facts::programs(&self.program_lines_of(ix, only, &self.agents(cx), cx)).is_empty()
            && self.tab_proc_rows_of(ix, only, &[], cx).is_empty()
        {
            return None;
        }
        // How the tab stands is asked of the window when the card opens and not at every frame: it is what the sidebar's row says of
        // it, which costs a look at every agent.
        let (workspace, id) = (cx.weak_entity(), self.tabs.get(ix)?.id);
        let panes: Vec<(Rect, gpui_kit::WeakEntity<Terminal>, bool)> = self
            .tabs
            .get(ix)
            .map(|tab| {
                let picture = Rect::new(0.0, 0.0, HOVER_THUMB_W, HOVER_THUMB_H);
                // One pane has the whole picture to itself.
                if let Some(pane) = only.and_then(|only| self.panes.get(&only)) {
                    return vec![(picture, pane.terminal.downgrade(), pane.shows_chat())];
                }
                // The panes of the split, and over them the floats, each in its corner (`build81`).
                tab.root
                    .layout_zoomed(picture, 1.0, tab.zoomed)
                    .panes
                    .into_iter()
                    .chain(self.float.miniatures(tab, picture))
                    .filter_map(|(id, rect)| {
                        let pane = self.panes.get(&id)?;
                        Some((rect, pane.terminal.downgrade(), pane.shows_chat()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (theme, local) = (self.theme, self.machine.is_none());
        let label = SharedString::from(label);
        // The member that said the tab's latest words, which its row says under its name (A stack's card only: the card of one pane has no list).
        let latest = if only.is_none() { self.latest_reply_of(ix) } else { None };
        Some(move |_: &mut Window, cx: &mut gpui_kit::App| {
            let mut found = found.clone();
            let state = workspace.read_with(&*cx, |this, cx| this.card_state_of(id, only, cx)).ok().flatten();
            let (asks, answer, more) = state.as_ref().map_or((false, None, 0), |state| (state.asks, state.answer, state.more));
            let (head_mark, head_status) = state.as_ref().map_or((None, None), |state| (state.mark.clone(), state.status));
            let head_pane = state.as_ref().and_then(|state| state.head_pane);
            let loud = state.as_ref().and_then(|state| state.line.as_ref()).is_some_and(|(_, tone)| *tone != facts::Tone::Calm);
            // The card of panes has a row for each pane and says in them what the list of programs and the rows of what runs say, so those are not drawn.
            let (line, programs, procs, entries) = match state {
                Some(state) if !state.entries.is_empty() => (state.line, Vec::new(), Vec::new(), state.entries),
                Some(state) => (state.line, state.programs, state.procs, Vec::new()),
                None => (None, Vec::new(), Vec::new(), Vec::new()),
            };
            // The head is the pane that speaks for the tab, and says it: that pane's row in the list under it would say the same twice, so it is left out and the helpers hang from the head.
            // The list of programs has the head always; the card of panes has it when a state is loud or the Manager has helpers (`FactsCard::render`).
            let family = programs.iter().any(|listed| listed.row.kid) || entries.iter().any(|entry| entry.row.kid);
            let (programs, entries) = match head_pane {
                Some(lead) if entries.is_empty() => (facts::under_head(programs, |listed| &listed.row, lead), entries),
                Some(lead) if loud || family => (programs, facts::under_head(entries, |entry| &entry.row, lead)),
                _ => (programs, entries),
            };
            found.state = line;
            // What the agent said last has a row of its own, and the line a tab gives when its agent is done is those same words:
            // the card says them once.
            let hint = hint_of(hint.clone(), &found).map(SharedString::from);
            // Whose words they are is a row of the list, when that row is drawn and the words are not a note about a helper (`Last` says those, with the helper's name); then no `Last` row says them again.
            let family: Vec<&str> = entries.iter().filter(|entry| entry.row.kid).map(|entry| entry.row.name.as_str()).collect();
            let author = latest
                .clone()
                .filter(|(_, text)| facts::helper_note(text, &family).is_none())
                .filter(|(pane, _)| entries.iter().take(MEMBERS_SHOWN).any(|entry| entry.row.pane == *pane));
            let rows = if entries.is_empty() {
                tab_card_rows(&found, &programs, unix_now())
            } else if author.is_some() {
                pane_card_rows(&Facts { last: None, ..found.clone() }, &entries, unix_now())
            } else {
                pane_card_rows(&found, &entries, unix_now())
            };
            let (label, panes) = (label.clone(), panes.clone());
            // A card with no picture has nothing that moves: it is made again only when the window asks.
            let picture = widgets::moves() && any_picture(&panes, &*cx);
            let workspace = workspace.clone();
            cx.new(|cx| {
                let tick = picture.then(|| {
                    cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor().timer(HOVER_THUMB_DELAY).await;
                            if this.update(cx, |_, cx| cx.notify()).is_err() {
                                break;
                            }
                        }
                    })
                });
                FactsCard { label, hint, rows, panes, local, tab: ix, theme, workspace, asks, gone: false, _tick: tick, programs, more, procs, answer, entries, head_mark, head_status, author, details: false }
            })
            .into()
        })
    }

    /// What each tab says of itself, one line each, for scripts: the line as the sidebar draws it at a width of 80, and then
    /// the rows of the card, then what each agent of its list said last (`Said:`, the name and the sentence, in the order of the rows),
    /// and last what runs in the tab, under the one word for it (`Processes`, `words_running`): a row each, what stands under another with a
    /// `>` before it (`facts::programs_plain`), and the count of those it leaves out.
    pub fn facts_report(&self, cx: &gpui_kit::App) -> String {
        let now = unix_now();
        (0..self.tabs.len())
            .map(|ix| {
                let mut found = self.tab_facts(ix, cx);
                let line = facts::plain(&facts::line(&found, self.config.tab_facts, 80));
                let state = self.tabs.get(ix).and_then(|tab| self.card_state(tab.id, cx));
                let (stands, listed, more) = state.map_or((None, Vec::new(), 0), |state| (state.line, state.programs, state.more));
                found.state = stands;
                let rows: Vec<facts::ProgramRow<Mark>> = listed.iter().map(|listed| listed.row.clone()).collect();
                let more = (more > 0).then(|| format!("+ {more} more"));
                let programs: Vec<String> = facts::programs_plain(&rows).into_iter().chain(more).collect();
                // What each agent said last is on its own row of the card: it is told here after the facts, in the order of the rows.
                let said: Vec<String> = rows.iter().filter_map(|row| row.said.as_ref().map(|said| format!("{} \"{said}\"", row.name))).collect();
                let mut card: Vec<String> = tab_card_rows(&found, &listed, now).into_iter().map(|row| format!("{}: {}", row.label, row.plain())).collect();
                card.extend((!said.is_empty()).then(|| format!("Said: {}", said.join(" / "))));
                card.extend(processes_part(&programs));
                format!("tab {ix}: {line} || {}\n", card.join(" | "))
            })
            .collect()
    }
}

/// The last part of a tab's line in `facts_report`: what runs in the tab, under the word that every place says it with (`Processes`), and none
/// when nothing runs. It said `Programs:`, a word of its own for what a pane's head, its menu and its card call processes.
fn processes_part(programs: &[String]) -> Option<String> {
    (!programs.is_empty()).then(|| format!("{}: {}", tr!(crate::words_running::PROCESSES.name), programs.join(" / ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Option<Last> {
        Some(Last { text: text.to_string(), who: "claude".to_string(), at: Some(100) })
    }

    #[test]
    fn the_line_under_the_name_is_left_out_when_the_last_row_says_the_same_and_kept_when_it_is_about_something_else() {
        let last = said("Нормально — жду задачу.");
        // The line of a tab whose agent is done is what the agent said, which the `Last` row has: it is told once.
        assert!(said_on_last_row("Нормально — жду задачу.", last.as_ref()));
        // The marks and the blanks of the message as it was written do not tell it apart, and nor does a line that goes on.
        assert!(said_on_last_row("**Нормально**  —  жду   задачу.", last.as_ref()));
        assert!(said_on_last_row("Нормально — жду задачу. Всё собрано.", last.as_ref()));
        // A line that was cut short of the whole sentence is still the same message.
        assert!(said_on_last_row("Нормально — жду", last.as_ref()));
        // What a tab does just now, the folder it is in, and a word of how it is, are not what was said last.
        for other in ["Reading src/main.rs", "cursio", "Needs you", "Идёт сборка."] {
            assert!(!said_on_last_row(other, last.as_ref()), "{other}");
        }
        // With nothing said last the row is not there to have said it; a blank line has nothing to say.
        assert!(!said_on_last_row("Нормально — жду задачу.", None));
        assert!(!said_on_last_row("  ", last.as_ref()));
        assert!(!said_on_last_row("", None));
    }

    #[test]
    fn a_card_with_a_state_line_has_no_hint_under_the_name_and_one_without_keeps_the_folder_unless_the_last_row_says_it() {
        let folder = || Some("alpha".to_string());
        let with = |state: Option<(String, facts::Tone)>, last| Facts { state, last, ..Facts::default() };
        let waiting = Some(("Needs you: Edit src/main.rs".to_string(), facts::Tone::Waiting));
        // The line of how the tab stands is what it says under its name: the folder (or the words a sidebar row has) would say it twice.
        assert_eq!(hint_of(folder(), &with(waiting.clone(), None)), None);
        assert_eq!(hint_of(Some("Needs you: Edit src/main.rs".to_string()), &with(waiting, None)), None);
        // A shell has no such line, and its folder is the line.
        assert_eq!(hint_of(folder(), &with(None, None)).as_deref(), Some("alpha"));
        // What the `Last` row says is not said twice, and a blank is no hint.
        assert_eq!(hint_of(Some("Done: all green.".to_string()), &with(None, said("Done: all green."))), None);
        assert_eq!(hint_of(Some("  ".to_string()), &with(None, None)), None);
        assert_eq!(hint_of(None, &with(None, None)), None);
    }

    /// A screen of 40 by 10 that the bytes were written to, as the program of a pane writes to its terminal.
    fn screen(bytes: &str) -> alacritty_terminal::term::Term<Quiet> {
        use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
        let size = crate::session::GridSize { cols: 40, rows: 10 };
        let mut term = alacritty_terminal::term::Term::new(alacritty_terminal::term::Config::default(), &size, Quiet);
        Processor::<StdSyncHandler>::new().advance(&mut term, bytes.as_bytes());
        term
    }

    struct Quiet;
    impl alacritty_terminal::event::EventListener for Quiet {}

    #[test]
    fn only_a_program_that_has_the_whole_screen_has_a_picture_on_the_card() {
        // A prompt, and what the commands before it printed, are words that the lines of the card say better.
        assert!(!has_picture(&screen("")));
        assert!(!has_picture(&screen("$ cargo test\r\n   Compiling cursio\r\n$ ")));
        // An editor or an agent's own interface moves to the screen of its own, and a miniature of that is what it looks like.
        assert!(has_picture(&screen("\x1b[?1049h\x1b[2J\x1b[Homp  working on the parser")));
        // When it ends it gives the screen back, and the prompt is words again.
        assert!(!has_picture(&screen("\x1b[?1049h\x1b[?1049l$ ")));
    }

    #[test]
    fn what_runs_in_a_tab_is_told_under_processes_in_the_report() {
        // build157, item 4: the word of the report's last part is the one the pane says, `Processes`, and no longer `Programs`.
        let runs = ["omp".to_string(), "cargo test".to_string(), "+ 2 more".to_string()];
        assert_eq!(processes_part(&runs).as_deref(), Some("Processes: omp / cargo test / + 2 more"));
        assert_eq!(processes_part(&[]), None, "a tab with nothing running has no such part");
    }

    #[test]
    fn the_card_has_a_last_row_exactly_when_something_was_said_which_is_what_lets_the_line_go() {
        let found = Facts {
            branch: Some(facts::Branch { name: "fix-login".to_string(), ..Default::default() }),
            ports: vec![3000],
            pr: None,
            last: said("Нормально — жду задачу."),
            state: None,
        };
        let rows = crate::testkit::facts::card(&found, 160);
        assert_eq!(rows.iter().map(|row| row.label).collect::<Vec<_>>(), ["Last", "Branch", "Ports"]);
        // MENDED to the new fact: the card says the words as they were said, with no quotes of ours round them (the list at the side does the same).
        assert_eq!(rows[0].plain(), "Нормально — жду задачу. (claude, 1m ago)");
        // Without a message there is no such row, and so the line under the name is the only place for what the tab says.
        let quiet = Facts { last: None, ..found };
        assert!(crate::testkit::facts::card(&quiet, 160).iter().all(|row| row.label != "Last"));
        assert!(!said_on_last_row("Нормально — жду задачу.", quiet.last.as_ref()));
    }
}

#[cfg(test)]
#[path = "tab_facts/ink_tests.rs"]
mod ink_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/look_tests.rs"]
mod look_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/card_tests.rs"]
mod card_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/said_tests.rs"]
mod said_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/author_tests.rs"]
mod author_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/reason_tests.rs"]
mod reason_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/look_follow_tests.rs"]
mod look_follow_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/card_doors_tests.rs"]
mod card_doors_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/pane_rows_tests.rs"]
mod pane_rows_tests;

#[cfg(test)]
#[path = "tab_facts/fit_unit_tests.rs"]
mod fit_unit_tests;

#[cfg(test)]
#[path = "tab_facts/guide_tests.rs"]
mod guide_tests;

#[cfg(test)]
#[path = "tab_facts/latest_tests.rs"]
mod latest_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/fit_tests.rs"]
mod fit_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/one_line_tests.rs"]
mod one_line_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/pass_tests.rs"]
mod pass_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/large_tests.rs"]
mod large_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "tab_facts/stack_card_tests.rs"]
mod stack_card_tests;
