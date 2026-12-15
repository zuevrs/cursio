//! The line over the field of a Thread (`chat_ui/git_bar.rs`), from the window's side: what git says of the folder of each Thread that is
//! shown (read away from the window through `cursio git status --json`, like all of `ship`, so a project on another computer is asked
//! there), the step that this makes (`git_view_of`), and what the button of the step does. Every step is a door that already exists, and
//! this file only brings the person to it, never does a git step of its own:
//!
//! - `Commit` is the Changes panel's commit (`ship_commit`, over `Do::Commit`). The Thread's files that are not staged are staged with the
//!   panel's own `Do::Stage`, and then the box is where the person is, or, where a message is written in it already (by hand or by
//!   `Write it for me`), the commit is made. The panel shows the project of the pane in front, so a press first brings the pane to the front
//!   and the panel to its folder, and waits for the panel to have read it (`Hold`).
//! - `Push` is the panel's push: the same guards (`push_row`), the same command (`Do::Push` through `ship::ask`, here and not through
//!   `ship_run`, which is bound to the folder that the panel shows), the same words for what it did and for what went wrong (`explain`).
//! - `Create pull request` is the panel's sheet (`ship_open_sheet`), opened over the panel where there is room for it, and the chip's own
//!   second door (the line of the agent is filled, and not sent) where there is none (`branch_do`). Nothing is made but by the sheet's button.

use super::ship::{Do, Place, ask, commit_block, explain, field, place_of, push_row, pushed_note};
use super::*;
use crate::chat_ui::{GitFacts, GitStep, GitView, PullRequest, git_plan};
use crate::gitops;
use std::collections::HashMap;

/// How long what git said of a folder is trusted while a Thread of it is shown: asked again after this, and at once when a turn has ended.
const LOOK_EVERY: Duration = Duration::from_secs(30);
/// The least time between two looks at one folder, however often something says that it moved (a test does not wait for it: its clock is not
/// the wall clock's).
#[cfg(not(test))]
const LOOK_GAP: Duration = Duration::from_secs(2);
#[cfg(test)]
const LOOK_GAP: Duration = Duration::ZERO;
/// How long a press waits for the panel to show the folder of the Thread before it lets go (the panel follows the pane at the next frame).
const HOLD_FOR: Duration = Duration::from_secs(8);

/// What git said of one folder, for the line.
#[derive(Default)]
struct Looked {
    status: Option<Result<gitops::Status, gitops::Error>>,
    at: Option<Instant>,
    /// Something moved since: asked again at the next look.
    due: bool,
    reading: Option<Task<()>>,
    timer: Option<Task<()>>,
}

/// The press of `Commit` for a Thread, remembered so that the line does not ask twice for the same files: which folder, which of its files,
/// and how much the Thread had said (a new line of the Thread is a new reason to ask).
struct Handed {
    root: PathBuf,
    files: Vec<String>,
    items: usize,
}

/// A push that the line made, under way: one thing at a time, and the line says so.
struct Acting {
    root: PathBuf,
    /// It is a push (the line says `Pushing\u{2026}`), and not a `/stage` or a `/commit`.
    push: bool,
    _work: Task<()>,
}

/// What a press waits for.
#[derive(Clone)]
struct Hold {
    root: PathBuf,
    /// The files, as git lists them, that the Thread changed and the commit is to hold.
    files: Vec<String>,
    since: Instant,
    /// What was not staged was asked to be (once: a refusal is not asked again in a loop).
    staged: bool,
    /// It is the sheet of the pull request that the press is for, and not the commit: there is nothing to stage.
    sheet: bool,
}

/// What the window keeps for the lines over the fields of its Threads.
#[derive(Default)]
pub(in crate::workspace) struct Bars {
    folders: HashMap<PathBuf, Looked>,
    /// What each Thread in front was last seen to be: how many things it has and whether it works.
    marks: HashMap<PaneId, (usize, bool)>,
    handed: HashMap<PaneId, Handed>,
    hold: Option<Hold>,
    acting: Option<Acting>,
    /// What the cards of what turns did in git keep between frames (`turn_card.rs`).
    cards: turn_card::Cards,
    /// The turns that are under way, who else was at work in their folders, and the lines owed to the ones that ended with company (`company.rs`).
    company: company::Tracker,
}

/// What the agent said of the files it changed, ready to be held against what git lists: the paths that begin at the root of the project (cut
/// to what follows the root), and those that do not (the agent stood in a folder of the project and said a path from there).
pub(in crate::workspace) struct Said {
    from_root: Vec<PathBuf>,
    from_where_it_stood: Vec<PathBuf>,
}

/// Whether the branch is at another commit than the last look said (a first look moves nothing: there is no commit to leave).
fn head_moved(before: Option<&Result<gitops::Status, gitops::Error>>, now: &gitops::Status) -> bool {
    matches!(before, Some(Ok(before)) if before.branch.oid != now.branch.oid)
}

/// A path with the one link that every Mac has taken out: `/private/var` is `/var`. A project reached by another link is told by the
/// folder that the pane and the agent both see, which is the real one.
fn plain(path: &Path) -> PathBuf {
    match path.strip_prefix("/private") {
        Ok(rest) => Path::new("/").join(rest),
        Err(_) => path.to_path_buf(),
    }
}

impl Said {
    pub(in crate::workspace) fn new(root: &Path, said: &[String]) -> Said {
        let root = plain(root);
        let mut found = Said { from_root: Vec::new(), from_where_it_stood: Vec::new() };
        for path in said {
            let path = Path::new(path);
            if path.is_absolute() {
                if let Ok(rest) = plain(path).strip_prefix(&root) {
                    found.from_root.push(rest.to_path_buf());
                }
            } else {
                found.from_where_it_stood.push(path.to_path_buf());
            }
        }
        found
    }

    /// The Thread changed a file in this project, whether or not it is still not committed.
    pub(in crate::workspace) fn any(&self) -> bool {
        !self.from_root.is_empty() || !self.from_where_it_stood.is_empty()
    }

    /// Whether a file that git lists is one that the Thread changed. Git says a path from the root of the project; a folder that is all new is
    /// one entry of git's, and its path ends with `/`, so what the agent wrote in it is in it.
    pub(in crate::workspace) fn has(&self, file: &gitops::File) -> bool {
        let listed = file.path.trim_end_matches('/');
        if listed.is_empty() {
            return false;
        }
        let dir = file.path.ends_with('/');
        let inside = |path: &Path| path == Path::new(listed) || (dir && path.starts_with(listed));
        self.from_root.iter().any(|path| inside(path)) || self.from_where_it_stood.iter().any(|path| inside(path) || Path::new(listed).ends_with(path))
    }
}

impl Bars {
    /// No press waits for the panel (a test reads it).
    #[cfg(test)]
    #[cfg(unix)]
    pub(in crate::workspace) fn holds_nothing(&self) -> bool {
        self.hold.is_none()
    }
}

impl Workspace {
    /// What the line over the field of the Thread in this pane says: nothing is known (no repository, or git has not been asked yet), or git
    /// has said how the folder stands, with the step that is waited for, when there is one. `said` are the files the Thread changed.
    pub(in crate::workspace) fn git_view_of(&self, id: PaneId, said: &[String]) -> GitView {
        let Some(root) = self.branch_folder_of(id) else { return GitView::default() };
        let bars = &self.files.card.ship.bars;
        let Some(Ok(status)) = bars.folders.get(&root).and_then(|looked| looked.status.as_ref()) else { return GitView::default() };
        let said = Said::new(&root, said);
        let touched = said.any();
        let listed: Vec<String> = status.files.iter().filter(|file| said.has(file)).map(|file| file.path.clone()).collect();
        let items = bars.marks.get(&id).map_or(0, |mark| mark.0);
        let handed = bars.handed.get(&id).is_some_and(|handed| handed.root == root && handed.items == items && handed.files == listed);
        let folder = self.files.card.ship.folders.get(&root);
        let row = push_row(&status.branch);
        let facts = GitFacts {
            uncommitted: listed.len(),
            handed,
            conflicted: status.conflicted().next().is_some(),
            follows: status.branch.upstream.is_some(),
            ahead: status.branch.ahead,
            behind: status.branch.behind,
            pushable: row.block.is_none(),
            own_commits: folder.and_then(|folder| folder.graph.as_ref()).and_then(|graph| graph.as_ref().ok()).is_some_and(card::branch_view::has_own_commits),
            // GitHub not heard yet, or it said that no remote of its kind is there: a first push waits (it would have nowhere to go).
            remote: folder.and_then(|folder| folder.pr.as_ref()).is_some_and(|pr| !matches!(pr, Err(gitops::Error::NoGithubRemote))),
            pushing: bars.acting.as_ref().is_some_and(|acting| acting.push && acting.root == root),
            touched,
            pr: match folder.and_then(|folder| folder.pr.as_ref()) {
                None => PullRequest::Unasked,
                Some(Ok(None)) => PullRequest::Missing,
                Some(Ok(Some(_))) => PullRequest::Exists,
                Some(Err(_)) => PullRequest::Unusable,
            },
            target: status.branch.push_target(),
        };
        GitView { known: true, bar: git_plan(&facts) }
    }

    /// Called with every frame (by `branch_follow`): sees what the Threads in front are doing, asks git for the folders that are due, and
    /// goes on with a press that waits for the panel.
    pub(in crate::workspace) fn git_bar_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.git_bar_hold(window, cx);
        // A window test says that the polls are wanted (it must never reach a real `gh`, nor start a git that it did not ask for).
        #[cfg(test)]
        if !self.files.card.ship.branches_on {
            return;
        }
        // What is on another computer is asked of it, when it can be.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let now = Instant::now();
        let visible = self.files.card.ship.visible;
        let mut front: Vec<(PaneId, PathBuf, (usize, bool))> = Vec::new();
        if let Some(tab) = self.tabs.get(self.active) {
            for id in self.float.panes(tab) {
                let Some(pane) = self.panes.get(&id).filter(|pane| pane.chat.is_some() && pane.chat_shown) else { continue };
                let Some(project) = pane.project.as_ref().filter(|project| project.kind == projects::Kind::Git) else { continue };
                let mark = pane.terminal.read(cx).chat().map_or((0, false), |log| (log.items.len(), log.working.is_some()));
                front.push((id, project.worktree().to_path_buf(), mark));
            }
        }
        // What the panel read of its folder last (a stage, a commit or an undo of its own brings a new one): the line follows it at once.
        let ship = &mut self.files.card.ship;
        let panel = ship.read.as_ref().map(|read| (read.root.clone(), read.at, read.status.clone()));
        let bars = &mut ship.bars;
        bars.marks.retain(|id, _| front.iter().any(|(shown, _, _)| shown == id));
        bars.handed.retain(|id, _| front.iter().any(|(shown, _, _)| shown == id));
        let mut asks: Vec<PathBuf> = Vec::new();
        let mut waits: Vec<(PathBuf, Duration)> = Vec::new();
        let mut moved: Vec<PathBuf> = Vec::new();
        // The turns that were seen to begin and to end: the card of what a turn did in git is made from them (`turn_card.rs`).
        let mut began: Vec<(PaneId, PathBuf)> = Vec::new();
        let mut over: Vec<PaneId> = Vec::new();
        let mut news = false;
        for (id, root, mark) in &front {
            let before = bars.marks.insert(*id, *mark);
            let looked = bars.folders.entry(root.clone()).or_default();
            if let Some((shown, at, status)) = panel.as_ref()
                && shown == root
                && looked.at.is_none_or(|ours| *at > ours)
            {
                news |= looked.status.as_ref().and_then(|said| said.as_ref().ok()) != Some(status);
                if head_moved(looked.status.as_ref(), status) && !moved.contains(root) {
                    moved.push(root.clone());
                }
                looked.status = Some(Ok(status.clone()));
                looked.at = Some(*at);
            }
            // A turn ended, or a line came to a Thread that does not work: the files may have changed. While it works they change all the time,
            // and git is not asked after each.
            let ended = before.is_some_and(|before| before.1 && !mark.1);
            let moved = before.is_some_and(|before| before.0 != mark.0) && !mark.1;
            // Only a start that was seen counts: what HEAD stood at is read when the turn begins, and a Thread that was at work when it first came to the front has no such start.
            if before.is_some_and(|before| !before.1) && mark.1 {
                began.push((*id, root.clone()));
            }
            if ended {
                over.push(*id);
            }
            if looked.at.is_none() && looked.reading.is_none() || ended || moved {
                looked.due = true;
            }
            if !looked.due || looked.reading.is_some() || !visible || asks.contains(root) {
                continue;
            }
            match looked.at.map(|at| LOOK_GAP.saturating_sub(now.duration_since(at))) {
                Some(wait) if !wait.is_zero() => waits.push((root.clone(), wait)),
                _ => asks.push(root.clone()),
            }
        }
        for (root, wait) in waits {
            self.git_bar_arm(&root, wait, cx);
        }
        for root in asks {
            self.git_bar_look(&root, place.clone(), cx);
        }
        for root in moved {
            self.git_bar_commits_moved(&root, cx);
        }
        for (id, root) in began {
            self.git_card_began(id, root, &place, cx);
        }
        for id in over {
            self.git_card_ended(id, cx);
        }
        let shown: Vec<(PaneId, PathBuf)> = front.iter().map(|(id, root, _)| (*id, root.clone())).collect();
        self.git_card_follow(&shown, cx);
        if news {
            cx.notify();
        }
    }

    /// The branch is at another commit than it was (a commit of the panel's, a pull, an undo): the commits that the folder holds for the line
    /// (`own_commits`) are read again soon and not at the two minutes that a quiet folder is left for, or the line would say `Commit` or
    /// nothing for a while after a commit that it has just seen, and not the `Push` that is the next step.
    fn git_bar_commits_moved(&mut self, root: &Path, cx: &mut Context<Self>) {
        if let Some(folder) = self.files.card.ship.folders.get_mut(root) {
            folder.watcher.nudge();
        }
        self.branch_tick(cx);
    }

    /// Git is asked, away from the window, how the folder stands.
    fn git_bar_look(&mut self, root: &Path, place: Place, cx: &mut Context<Self>) {
        let Some(looked) = self.files.card.ship.bars.folders.get_mut(root) else { return };
        looked.due = false;
        let asked = root.to_path_buf();
        looked.reading = Some(cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let said = cx
                .background_executor()
                .spawn(async move {
                    let value = ask(&place, &at, &Do::Status)?;
                    field::<gitops::Status>(&value, "status").ok_or_else(|| gitops::Error::Failed { code: None, output: "what git said of the files could not be read".to_string() })
                })
                .await;
            let _ = this.update(cx, |this, cx| this.git_bar_looked(asked, said, cx));
        }));
    }

    /// A look came back (or what a step of the line did brought a newer one: `git_bar_told`).
    fn git_bar_looked(&mut self, root: PathBuf, said: Result<gitops::Status, gitops::Error>, cx: &mut Context<Self>) {
        let Some(looked) = self.files.card.ship.bars.folders.get_mut(&root) else { return };
        looked.reading = None;
        looked.at = Some(Instant::now());
        let news = looked.status.as_ref() != Some(&said);
        let moved = said.as_ref().is_ok_and(|status| head_moved(looked.status.as_ref(), status));
        looked.status = Some(said);
        // The folder is looked at again after a while, and the window is drawn for it then, though nothing else moves.
        let asked = root.clone();
        looked.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LOOK_EVERY).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(looked) = this.files.card.ship.bars.folders.get_mut(&asked) {
                    looked.due = true;
                }
                cx.notify();
            });
        }));
        if moved {
            self.git_bar_commits_moved(&root, cx);
        }
        if news {
            cx.notify();
        }
    }

    /// The look at a folder is due after this long (the gap between two looks has not passed yet).
    fn git_bar_arm(&mut self, root: &Path, wait: Duration, cx: &mut Context<Self>) {
        let Some(looked) = self.files.card.ship.bars.folders.get_mut(root) else { return };
        let asked = root.to_path_buf();
        looked.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(looked) = this.files.card.ship.bars.folders.get_mut(&asked) {
                    looked.due = true;
                }
                cx.notify();
            });
        }));
    }

    /// The button of the line was pressed in the Thread of this pane. The pane is the one in front from now on (the panel follows it).
    pub(in crate::workspace) fn git_bar_press(&mut self, id: PaneId, step: GitStep, window: &mut Window, cx: &mut Context<Self>) {
        self.note_focus(id, cx);
        let Some(root) = self.branch_folder_of(id) else { return };
        match step {
            GitStep::Commit => self.git_bar_commit(id, root, window, cx),
            GitStep::Push => self.git_bar_push(id, root, cx),
            GitStep::CreatePullRequest => self.git_bar_pull_request(root, window, cx),
        }
    }

    /// `Create pull request`: the sheet of the panel, over the panel brought to the folder of this Thread, or, where there is no room for the
    /// panel, what the chip does there: the line of the agent is filled with what to ask of it, and not sent. Nothing is made here.
    fn git_bar_pull_request(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // Whether the panel would be drawn is asked as if it were open, as the chip asks it (`branch_open`).
        let was = std::mem::replace(&mut self.files.open, true);
        let room = self.dock_drawn(window);
        self.files.open = was;
        if !room {
            self.branch_ask_agent(super::git_asks::Ask::PullRequest, &root, window, cx);
            return;
        }
        self.files.card.ship.bars.hold = Some(Hold { root, files: Vec::new(), since: Instant::now(), staged: true, sheet: true });
        self.files.card.changes_scope = card::ReviewScope::BranchVsBase;
        self.files.card.ship.stale = true;
        self.card_open(card::View::Changes, window, cx);
        cx.notify();
    }

    /// `Push`: the panel's own push, for this folder, whatever the panel shows. What the panel refuses is refused in its words, and what the
    /// push did, or why it did not, is said in the corner of the pane in the words that the panel says them in.
    fn git_bar_push(&mut self, id: PaneId, root: PathBuf, cx: &mut Context<Self>) {
        let bars = &self.files.card.ship.bars;
        if bars.acting.is_some() {
            return;
        }
        let Some(Ok(status)) = bars.folders.get(&root).and_then(|looked| looked.status.as_ref()) else { return };
        let row = push_row(&status.branch);
        if let Some(why) = row.block {
            self.say_note(id, why.to_string(), true, TROUBLED, true, cx);
            return;
        }
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let what = Do::Push { first: row.first };
        let asked = root.clone();
        let work = cx.spawn(async move |this, cx| {
            let (at, how) = (asked.clone(), what.clone());
            let said = cx.background_executor().spawn(async move { ask(&place, &at, &how) }).await;
            let _ = this.update(cx, |this, cx| this.git_bar_pushed(id, asked, what, said, cx));
        });
        self.files.card.ship.bars.acting = Some(Acting { root, push: true, _work: work });
        cx.notify();
    }

    /// The push came back: what it did is said as the panel says it, the folder is known as it stands now, and what the checks say is asked
    /// for what was pushed.
    fn git_bar_pushed(&mut self, id: PaneId, root: PathBuf, what: Do, said: Result<serde_json::Value, gitops::Error>, cx: &mut Context<Self>) {
        let ship = &mut self.files.card.ship;
        ship.bars.acting = None;
        match said {
            Err(error) => {
                let (words, command) = explain(&error);
                let line = match command {
                    Some(command) => format!("{words} {command}"),
                    None => words,
                };
                ship.stale = true;
                // The card of what the turn made says it itself, in the warm word of a state, where HEAD is a commit of the card: the red note would say it twice.
                if !self.git_card_rejected(id, &root, &line, cx) {
                    self.say_error_above_field(id, line, cx);
                }
            }
            Ok(value) => {
                let note = pushed_note(&value, &what);
                // The answer has how the folder stands now: the line follows it at once.
                match field::<gitops::Status>(&value, "status") {
                    Some(status) => {
                        if let Some(looked) = ship.bars.folders.get_mut(&root) {
                            looked.status = Some(Ok(status));
                            looked.at = Some(Instant::now());
                        }
                    }
                    None => {
                        if let Some(looked) = ship.bars.folders.get_mut(&root) {
                            looked.due = true;
                        }
                    }
                }
                ship.stale = true;
                // What the checks say is of what was pushed (as the panel's push does), and so is whether the branch has a pull request now.
                ship.prs.watcher.nudge();
                if let Some(folder) = ship.folders.get_mut(&root) {
                    folder.watcher.nudge();
                }
                if let Some(note) = note {
                    self.say_note(id, note, false, SETTLED, true, cx);
                }
            }
        }
        cx.notify();
    }

    /// `Commit`: the files of the Thread that git lists are put in the next commit, in the panel's own way, and the panel's commit box is
    /// where the person is. A press does not ask twice for the same files (`Handed`).
    fn git_bar_commit(&mut self, id: PaneId, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let said = self.panes.get(&id).and_then(|pane| pane.chat.as_ref()).map(|chat| chat.read(cx).changed_paths(cx)).unwrap_or_default();
        let bars = &mut self.files.card.ship.bars;
        let Some(Ok(status)) = bars.folders.get(&root).and_then(|looked| looked.status.as_ref()) else { return };
        let said = Said::new(&root, &said);
        let files: Vec<String> = status.files.iter().filter(|file| said.has(file)).map(|file| file.path.clone()).collect();
        if files.is_empty() {
            return;
        }
        let items = bars.marks.get(&id).map_or(0, |mark| mark.0);
        bars.handed.insert(id, Handed { root: root.clone(), files: files.clone(), items });
        bars.hold = Some(Hold { root, files, since: Instant::now(), staged: false, sheet: false });
        // The panel shows the commit of the folder that is in front, and what it knows of it is read again.
        self.files.card.changes_scope = card::ReviewScope::Uncommitted;
        self.files.card.ship.stale = true;
        self.card_open(card::View::Changes, window, cx);
        cx.notify();
    }

    /// Goes on with the press of `Commit` once the panel shows the folder and has read it: stages what is not staged (the panel's door), then
    /// commits where a message is written, and else takes the keyboard to the box.
    fn git_bar_hold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hold) = self.files.card.ship.bars.hold.clone() else { return };
        if hold.since.elapsed() > HOLD_FOR {
            self.files.card.ship.bars.hold = None;
            return;
        }
        let ship = &self.files.card.ship;
        let showing = self.files.open
            && self.files.card.view == card::View::Changes
            && self.files.tree.as_ref().is_some_and(|tree| tree.root() == hold.root)
            && ship.shown.as_deref() == Some(hold.root.as_path());
        let Some(read) = ship.read.as_ref().filter(|read| read.root == hold.root) else { return };
        if !showing || ship.busy.is_some() {
            return;
        }
        if hold.sheet {
            self.files.card.ship.bars.hold = None;
            self.ship_open_sheet(window, cx);
            return;
        }
        if !hold.staged {
            let loose: Vec<String> = read.status.unstaged().filter(|file| hold.files.contains(&file.path)).flat_map(|file| file.here()).collect();
            if let Some(held) = self.files.card.ship.bars.hold.as_mut() {
                held.staged = true;
            }
            if !loose.is_empty() {
                self.ship_run(Do::Stage(loose), window, cx);
                return;
            }
        }
        self.files.card.ship.bars.hold = None;
        if self.ship_blocked(cx).is_none() {
            // A message is written and something is staged: this is the commit that the panel's own button makes.
            self.ship_commit(window, cx);
        } else if let Some(message) = self.files.card.ship.message.clone() {
            message.update(cx, |message, cx| message.focus(window, cx));
        }
        cx.notify();
    }
}

mod slash;
// The card of what a turn did in git (`b2072`, N17): made from what HEAD's log says when a turn that this follow saw ends.
mod turn_card;
// `Checkout {branch}` of the line over the field that says the folder is on another branch than the Thread: the folder goes back to the Thread's branch (b3288).
mod checkout;
// Another agent at work in the folder of a turn: the line under the end of the turn that says so.
mod company;

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> gitops::File {
        gitops::File { path: path.to_string(), worktree: Some(gitops::Kind::Modified), ..gitops::File::default() }
    }

    /// A path of these fixtures as a whole path: on Windows a path with no drive is no whole path, so it has the drive of `C:` there.
    fn whole(path: &str) -> String {
        if cfg!(windows) && path.starts_with('/') { format!("C:{path}") } else { path.to_string() }
    }

    fn said(root: &str, paths: &[&str]) -> Said {
        Said::new(Path::new(&whole(root)), &paths.iter().map(|path| whole(path)).collect::<Vec<_>>())
    }

    #[test]
    fn a_path_in_full_or_from_where_the_agent_stands_is_the_file_git_lists() {
        let root = "/work/app";
        assert!(said(root, &["/work/app/src/a.rs"]).has(&file("src/a.rs")));
        assert!(said(root, &["src/a.rs"]).has(&file("src/a.rs")));
        assert!(said(root, &["a.rs"]).has(&file("src/a.rs")), "the agent stood in src");
        assert!(!said(root, &["/work/app/src/b.rs", "/work/other/src/a.rs"]).has(&file("src/a.rs")), "another file, and the same name in another project");
        assert!(!said(root, &["rs"]).has(&file("src/a.rs")), "a name is told by whole parts, not by letters");
        assert!(!said(root, &[]).has(&file("src/a.rs")), "a Thread that changed nothing owns nothing");
    }

    #[test]
    fn a_folder_that_is_all_new_is_one_file_and_what_the_agent_wrote_in_it_is_in_it() {
        let root = "/work/app";
        assert!(said(root, &["/work/app/docs/intro.md"]).has(&file("docs/")));
        assert!(!said(root, &["/work/app/docs.md"]).has(&file("docs/")));
        assert!(!said(root, &["/work/app/a.rs"]).has(&file("/")), "an empty name is no file");
    }

    #[cfg(unix)]
    #[test]
    fn a_project_reached_by_the_link_of_the_temp_folder_is_the_same_project() {
        assert!(said("/var/folders/x/app", &["/private/var/folders/x/app/src/a.rs"]).has(&file("src/a.rs")));
        assert!(said("/private/var/folders/x/app", &["/var/folders/x/app/new/b.txt"]).has(&file("new/")));
    }
}
