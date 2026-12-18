//! What GitHub and git say of the branch of each folder that a Thread is shown in, kept up to date while it is shown, and not only while the
//! panel at the right is open: the chip over the field needs it. One folder has one entry however many Threads are in it, and each entry
//! follows the policy of `gitops::watcher` on its own: every 15 seconds while the checks of its pull request run, every 2 minutes otherwise,
//! slower after a failure, and never while the window cannot be seen. With the tabs in the sidebar the rows say the pull request of their branch
//! (`tab_facts`), so the folders of the Threads of the tabs that are not in front are asked too, only for that and on the quiet pace
//! (`branch_wanted_by_rows`).
//!
//! The pull request is asked of GitHub as `ship_poll` asks it; while the panel is open on the same folder it is that poll that asks, and
//! what it heard is handed on here (`branch_fed`), so that a folder is never asked twice. The graph beside the base and the probe of the
//! merge are local (git only) and are read after every look at the pull request; the probe, which is the dearer one, only when the
//! commits it is about are not the ones it was made for. Everything is asked away from the window, through `cursio git --json` like all
//! of `ship`, so that a project on another computer is asked there.

use super::*;
use crate::gitops::{Graph, Pr, Probe};
use std::collections::HashMap;

/// The most folders that are asked about only for the rows of the list of tabs: a window with more tabs than this says the pull request of the first of them.
const MOST_BY_ROWS: usize = 12;

/// How many of those folders are asked about at the same time: `gh` is a program that is started for each.
const ROW_LOOKS_AT_ONCE: usize = 2;

/// What the window knows of the branch of one folder.
pub(in crate::workspace) struct Folder {
    /// The branch that this is about: another branch is another pull request, and what was said of the old one is dropped.
    pub branch: Option<String>,
    pub watcher: gitops::watcher::Watcher,
    /// What GitHub last said of the pull request, or why it could not.
    pub pr: Option<Result<Option<Pr>, gitops::Error>>,
    /// The commits beside the base, and the probe of the merge, as last read.
    pub graph: Option<Result<Graph, gitops::Error>>,
    pub probe: Option<Result<Probe, gitops::Error>>,
    /// The commits (of the graph, newest first) that the probe was made for: it is made again when they are others.
    pub probed: Vec<String>,
    /// When the last look came back.
    pub at: Option<Instant>,
    /// What the loop of the pull request (`pr_loop`) keeps of this run: switches and tries are in a file, this is the rest.
    pub looking: pr_loop::Looking,
    /// What was read of the failing checks of the pull request (their notes), by the address of each check, and the read that is under way (`notes_look`, b3396).
    pub notes: card::branch_notes::Reads,
    noting: Option<Task<()>>,
    reading: Option<Task<()>>,
    timer: Option<Task<()>>,
    armed: Option<Instant>,
    /// A change of the pull request's draft state that GitHub has not answered yet (`branch_draft`); it goes with the folder, which cancels it.
    turning: Option<Task<()>>,
    /// The commit that a person opened in the Branch view: its page stands in place of the view (`commit_view`).
    pub commit: Option<commit_view::Viewing>,
    /// The two commits that a person picked to compare, the first and the second as they were picked: their page stands in place of the view (`compare_view`).
    pub compare: Option<compare_view::Comparing>,
    /// The commit that was picked first and waits for the second.
    pub marked: Option<String>,
    /// The branch that a person picked to compare this one with, in place of the usual base: none where nothing was picked. A pull request has its own base, which wins.
    pub base: Option<String>,
    /// The ask for the branches of the project that the menu of the base is made from, while it is out.
    pub picking: Option<Task<()>>,
}

impl Folder {
    pub(in crate::workspace) fn new(branch: Option<String>) -> Folder {
        Folder {
            branch,
            watcher: gitops::watcher::Watcher::new(),
            pr: None,
            graph: None,
            probe: None,
            probed: Vec::new(),
            at: None,
            looking: pr_loop::Looking::default(),
            notes: HashMap::new(),
            noting: None,
            reading: None,
            timer: None,
            armed: None,
            turning: None,
            commit: None,
            compare: None,
            marked: None,
            base: None,
            picking: None,
        }
    }

    /// Whether the pull request is being taken out of draft or put back in it, and GitHub has not said yet.
    pub(in crate::workspace) fn changing(&self) -> bool {
        self.turning.is_some()
    }

    /// Another base to compare the branch with was picked (none: the usual one again). Says whether it is another than before. What a look that is out
    /// would bring is about the old base, so it is dropped, and the next look is at once, whatever the watcher's least wait between two asks is.
    pub(in crate::workspace) fn rebase(&mut self, base: Option<String>) -> bool {
        if self.base == base {
            return false;
        }
        self.base = base;
        self.reading = None;
        // The probe of the merge was made for the commits of the old base, whatever the new rows say.
        self.probed.clear();
        self.watcher.give_up();
        self.watcher.again();
        true
    }

    /// Whether a look is under way at a folder that only the row of a tab asks about (`branch_wanted_by_rows`).
    fn reading_for_a_row(&self) -> bool {
        self.reading.is_some() && self.watcher.is_background()
    }

    /// Takes what the panel's own poll heard of this branch's pull request, for a folder that was made AFTER that poll came back: the Branch scope
    /// was chosen when the card was already open, and a folder with no Thread in it is wanted only while that scope shows, so the poll's result had
    /// no folder to be handed to (`branch_fed`) and the next look was up to two minutes away. The Branch view of a Task whose agent runs in its
    /// own screen was empty until then, and the loop's switches stand in it (`build143`). Only the pull request is taken: the folder is still
    /// asked for its graph at once, and what it heard for itself is never replaced. Says whether it took it.
    pub(in crate::workspace) fn seed(&mut self, heard: &Result<Option<Pr>, gitops::Error>, now: Instant) -> bool {
        if self.pr.is_some() {
            return false;
        }
        self.pr = Some(heard.clone());
        self.at = Some(now);
        true
    }

    /// What to do about this folder now, for a window that can (or cannot) be seen: ask, or wait this long, or nothing.
    pub(in crate::workspace) fn step(&mut self, visible: bool, now: Instant) -> Step {
        self.watcher.set_visible(visible);
        if self.reading.is_some() {
            return Step::Nothing;
        }
        if self.watcher.due(now) {
            return Step::Ask;
        }
        match self.watcher.next_in(now) {
            Some(wait) if !wait.is_zero() => Step::Wait(wait),
            _ => Step::Nothing,
        }
    }
}

/// What a look at a folder comes to.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Step {
    /// It is due: GitHub and git are asked now.
    Ask,
    /// It is not, and the timer is set for this long.
    Wait(Duration),
    /// A look is under way, or nothing is to be asked: the window is hidden.
    Nothing,
}

/// What one look found, as it comes back from the background.
struct Said {
    /// None where the panel's poll asked GitHub (what it heard is `branch_fed`).
    pr: Option<Result<Option<Pr>, gitops::Error>>,
    graph: Result<Graph, gitops::Error>,
    /// None where the commits were the ones the probe was made for.
    probe: Option<Result<Probe, gitops::Error>>,
    probed: Vec<String>,
}

/// The commits of a graph that the probe depends on: the rows, newest first.
fn key_of(graph: &Graph) -> Vec<String> {
    graph.rows.iter().map(|row| row.commit.oid.clone()).collect()
}

/// What `cursio git graph` printed, as a graph.
fn graph_of(said: Result<Value, gitops::Error>) -> Result<Graph, gitops::Error> {
    let value = said?;
    field::<Graph>(&value, "graph").ok_or_else(|| gitops::Error::Failed { code: None, output: tr!("what git said of the commits could not be read").to_string() })
}

/// What `cursio git probe` printed, as a probe.
fn probe_of(said: Result<Value, gitops::Error>) -> Result<Probe, gitops::Error> {
    let value = said?;
    field::<Probe>(&value, "probe").ok_or_else(|| gitops::Error::Failed { code: None, output: tr!("what git said of the merge could not be read").to_string() })
}

/// Whether the window counts as seen. A scripted run (`CURSIO_SCRIPT`) always does: the harness draws its window itself and the system says
/// it is not shown (no screen to show it on), so without this the chip over the field could never be drawn by a script; the draft's focus
/// takes a scripted window as active for the same reason.
pub(in crate::workspace) fn seen(shown: bool) -> bool {
    shown || std::env::var_os("CURSIO_SCRIPT").is_some()
}

impl Workspace {
    /// The folders whose branch is wanted now, each with the branch it is on: the folder of every Thread that is shown in the tab in front
    /// (a folder once, however many Threads it holds), and the folder of the panel while the Branch view is what it shows (there may be
    /// no Thread in it). A folder that is not a git repository is not among them.
    pub(in crate::workspace) fn branch_wanted(&self) -> Vec<(PathBuf, Option<String>)> {
        let mut found: Vec<(PathBuf, Option<String>)> = Vec::new();
        if let Some(tab) = self.tabs.get(self.active) {
            for id in self.float.panes(tab) {
                let Some(pane) = self.panes.get(&id).filter(|pane| pane.chat.is_some() && pane.chat_shown) else { continue };
                let Some(project) = pane.project.as_ref().filter(|project| project.kind == projects::Kind::Git) else { continue };
                if !found.iter().any(|(root, _)| root.as_path() == project.worktree()) {
                    found.push((project.worktree().to_path_buf(), project.branch.clone()));
                }
            }
        }
        if self.files.open
            && self.files.card.view == card::View::Changes
            && self.files.card.changes_scope == card::ReviewScope::BranchVsBase
            && let Some(tree) = self.files.tree.as_ref()
            && !found.iter().any(|(root, _)| root.as_path() == tree.root())
        {
            found.push((tree.root().to_path_buf(), tree.branch().map(str::to_string)));
        }
        // A folder whose pull request the loop looks after is wanted whatever tab is in front: its checks do not wait for a look.
        for (root, folder) in &self.files.card.ship.folders {
            if folder.looking.on() && !found.iter().any(|(known, _)| known == root) {
                found.push((root.clone(), folder.branch.clone()));
            }
        }
        found
    }

    /// The folders that the rows of the list of tabs say a pull request for, which is only while the tabs are in the sidebar: the folder of every Thread
    /// of every tab (a folder once, those of the tab in front first), but not one on no branch, on a detached head or on the usual branch of its project,
    /// which has no pull request of its own to say; at most `MOST_BY_ROWS` of them, the first in the order of the tabs. They are asked of GitHub only for
    /// the row, on the quiet pace (`Watcher::set_background`); `branch_tick` leaves out those that `branch_wanted` has.
    fn branch_wanted_by_rows(&self) -> Vec<(PathBuf, Option<String>)> {
        let mut found: Vec<(PathBuf, Option<String>)> = Vec::new();
        if self.config.tabs != crate::config::TabsLayout::Vertical {
            return found;
        }
        let others = self.tabs.iter().enumerate().filter(|(at, _)| *at != self.active).map(|(_, tab)| tab);
        for tab in self.tabs.get(self.active).into_iter().chain(others) {
            for id in self.float.panes(tab) {
                let Some(pane) = self.panes.get(&id).filter(|pane| pane.chat.is_some()) else { continue };
                let Some(project) = pane.project.as_ref().filter(|project| project.kind == projects::Kind::Git) else { continue };
                // The branch is known by the name that the project found; the usual one of the project says nothing of a pull request.
                if self.pane_branch(pane).is_none_or(|branch| branch.detached || branch.is_default) {
                    continue;
                }
                if found.len() < MOST_BY_ROWS && !found.iter().any(|(root, _)| root.as_path() == project.worktree()) {
                    found.push((project.worktree().to_path_buf(), project.branch.clone()));
                }
            }
        }
        found
    }

    /// The folder that a pane's Thread is in, as `branch_wanted` keys it: none where the pane is in no git repository.
    pub(in crate::workspace) fn branch_folder_of(&self, id: PaneId) -> Option<PathBuf> {
        let project = self.panes.get(&id)?.project.as_ref().filter(|project| project.kind == projects::Kind::Git)?;
        Some(project.worktree().to_path_buf())
    }

    /// Whether the panel's own poll asks GitHub about this folder now: it does while the panel is open and shows it.
    pub(in crate::workspace) fn branch_covered(&self, root: &Path) -> bool {
        self.files.open && self.files.tree.as_ref().is_some_and(|tree| tree.root() == root) && self.files.card.ship.prs.root.as_deref() == Some(root)
    }

    /// Called with every frame: learns whether the window can be seen (and when that changes, to look again), and looks at the folders.
    pub(in crate::workspace) fn branch_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.ship.watching.is_none() {
            let this = cx.entity().downgrade();
            self.files.card.ship.watching = Some(window.observe_window_visibility(move |visibility, _, cx| {
                this.update(cx, |this, cx| this.branch_seen(seen(visibility.is_visible()), cx)).ok();
            }));
        }
        let visible = seen(window.is_visible());
        if self.files.card.ship.visible != visible {
            self.files.card.ship.visible = visible;
        }
        self.branch_tick(cx);
        // What git says of the same folders, for the line over the field of each Thread (`git_bar`), and a press of it that waits for the panel.
        self.git_bar_follow(window, cx);
        // Which panes are at work in one folder at once, for the line that says that another agent was there (`git_bar/company.rs`).
        self.company_follow(cx);
    }

    /// The window was shown or hidden: what was not asked while it was hidden is asked when it is shown.
    fn branch_seen(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.files.card.ship.visible = visible;
        if visible {
            self.branch_tick(cx);
        }
    }

    /// Looks at every folder that is wanted: asks the ones that are due, and sets a timer for the next. Does something only when something is.
    pub(in crate::workspace) fn branch_tick(&mut self, cx: &mut Context<Self>) {
        #[cfg(test)]
        if !self.files.card.ship.branches_on {
            return;
        }
        // What is on another computer is asked of it, when it can be.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let visible = self.files.card.ship.visible;
        let mut seeded = Vec::new();
        let wanted = self.branch_wanted();
        let by_rows: Vec<_> = self.branch_wanted_by_rows().into_iter().filter(|(root, _)| !wanted.iter().any(|(known, _)| known == root)).collect();
        let looked_at = wanted.len();
        // A long list of tabs is asked about a few folders at a time, not all at once: each look comes back to this and the frames call it again.
        let mut reading = self.files.card.ship.folders.values().filter(|folder| folder.reading_for_a_row()).count();
        for (at, (root, branch)) in wanted.into_iter().chain(by_rows).enumerate() {
            let covered = self.branch_covered(&root);
            let ship = &mut self.files.card.ship;
            let folder = ship.folders.entry(root.clone()).or_insert_with(|| Folder::new(branch.clone()));
            if folder.branch != branch {
                *folder = Folder::new(branch.clone());
            }
            // Nobody looks at a folder that is asked about only for the row of its tab.
            folder.watcher.set_background(at >= looked_at);
            // The panel's poll asks for this folder (`covered`) and has heard already: hand it down now, not at its next look (`Folder::seed`).
            if covered && let Some(heard) = ship.prs.last.as_ref() && folder.seed(heard, Instant::now()) {
                seeded.push(root.clone());
            }
            let for_a_row = at >= looked_at;
            match folder.step(visible, Instant::now()) {
                Step::Ask if for_a_row && reading >= ROW_LOOKS_AT_ONCE => {}
                Step::Ask => {
                    reading += usize::from(for_a_row);
                    self.branch_ask(&root, branch, place.clone(), covered, cx);
                }
                Step::Wait(wait) => self.branch_arm(&root, wait, cx),
                Step::Nothing => {}
            }
            // The room that the folder takes, if it is a Task's, once (`tasks/clear_build.rs`): measured away from the window, for the folders that are looked at.
            if at < looked_at {
                self.build_look(&root, cx);
            }
        }
        // What `branch_fed` does after it hands a pull request down: the loop reads it (its line and its switches), and the card is drawn again.
        for root in seeded {
            self.loop_look(&root, cx);
            self.notes_look(&root, cx);
            cx.notify();
        }
    }

    /// Asks GitHub (unless the panel's poll does) and git, away from the window, for one folder.
    fn branch_ask(&mut self, root: &Path, branch: Option<String>, place: Place, covered: bool, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        folder.watcher.begin(Instant::now());
        // The base of the pull request is the one to read the graph against; where there is none, the one a person picked, and else git picks the usual one.
        let base = match folder.pr.as_ref() {
            Some(Ok(Some(pr))) => Some(pr.base.clone()),
            _ => folder.base.clone(),
        };
        let probed = folder.probed.clone();
        let have_probe = folder.probe.is_some();
        let asked = root.to_path_buf();
        folder.reading = Some(cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let said = cx
                .background_executor()
                .spawn(async move {
                    let pr = (!covered).then(|| ask(&place, &at, &Do::Pr).map(|value| field::<Option<Pr>>(&value, "pr").flatten()));
                    // What GitHub says is the base when it says one; and what the panel's poll heard is the same, handed down in `base`.
                    let base = match &pr {
                        Some(Ok(Some(found))) => Some(found.base.clone()),
                        _ => base,
                    };
                    let graph = graph_of(ask(&place, &at, &Do::Graph { base }));
                    let (probe, probed) = match &graph {
                        Ok(graph) => {
                            let key = key_of(graph);
                            if have_probe && key == probed {
                                (None, key)
                            } else {
                                (Some(probe_of(ask(&place, &at, &Do::Probe { base: graph.base.clone() }))), key)
                            }
                        }
                        Err(_) => (None, Vec::new()),
                    };
                    Said { pr, graph, probe, probed }
                })
                .await;
            let _ = this.update(cx, |this, cx| this.branch_polled(asked, branch, said, cx));
        }));
    }

    /// A look came back.
    fn branch_polled(&mut self, root: PathBuf, branch: Option<String>, said: Said, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(&root).filter(|folder| folder.branch == branch) else { return };
        folder.reading = None;
        let now = Instant::now();
        let before = (folder.pr.clone(), folder.graph.clone(), folder.probe.clone());
        if let Some(pr) = said.pr {
            folder.pr = Some(pr);
        }
        folder.graph = Some(said.graph);
        match said.probe {
            Some(probe) => {
                folder.probe = Some(probe);
                folder.probed = said.probed;
            }
            // The commits are the ones the probe was made for; and a graph that could not be read has no probe that is still true.
            None if matches!(folder.graph, Some(Err(_))) => {
                folder.probe = None;
                folder.probed = Vec::new();
            }
            None => {}
        }
        let heard = folder.pr.clone().unwrap_or(Ok(None));
        folder.watcher.record(now, &heard);
        folder.at = Some(now);
        let news = before != (folder.pr.clone(), folder.graph.clone(), folder.probe.clone());
        self.branch_tick(cx);
        if news {
            cx.notify();
        }
        self.loop_look(&root, cx);
        self.notes_look(&root, cx);
    }

    /// Reads the notes of the failing checks of this folder's pull request (b3396), away from the window: one `gh api` call for each failing check that was not read yet, and for one whose read
    /// failed a while ago (`branch_notes::to_read`), the first three checks at most. Only for a folder on this computer: the Cursio on another computer has no verb for it, and the Branch view of
    /// a project there goes without the notes. What was read of a check that no longer fails is dropped.
    fn notes_look(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        let Some(Ok(Some(pr))) = folder.pr.as_ref() else { return };
        card::branch_notes::forget_stale(pr, &mut folder.notes);
        if folder.noting.is_some() {
            return;
        }
        let wanted = card::branch_notes::to_read(pr, &folder.notes, Instant::now());
        if wanted.is_empty() {
            return;
        }
        let (asked, branch) = (root.to_path_buf(), folder.branch.clone());
        folder.noting = Some(cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let read = cx
                .background_executor()
                .spawn(async move { wanted.into_iter().map(|address| (address.clone(), gitops::annotations::check_annotations(&at, &address))).collect::<Vec<_>>() })
                .await;
            let _ = this.update(cx, |this, cx| this.notes_came(asked, branch, read, cx));
        }));
    }

    /// The notes of the failing checks came back: they are kept, and the view is drawn again.
    fn notes_came(&mut self, root: PathBuf, branch: Option<String>, read: Vec<(String, Result<gitops::annotations::Annotated, gitops::Error>)>, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(&root).filter(|folder| folder.branch == branch) else { return };
        folder.noting = None;
        let now = Instant::now();
        for (address, said) in read {
            folder.notes.insert(address, card::branch_notes::Read { at: now, said });
        }
        cx.notify();
    }

    /// What stands under the line about the checks of this folder's pull request: the notes of each failing check that was read (b3396).
    pub(in crate::workspace) fn branch_notes_of(&self, root: &Path) -> Vec<card::branch_notes::Failing> {
        let Some(folder) = self.files.card.ship.folders.get(root) else { return Vec::new() };
        match folder.pr.as_ref() {
            Some(Ok(Some(pr))) => card::branch_notes::section(pr, &folder.notes),
            _ => Vec::new(),
        }
    }

    /// The panel's own poll heard of the pull request of this folder: it is what the folder knows now, and it is not asked of GitHub again for
    /// as long as the panel's poll is the one that asks.
    pub(in crate::workspace) fn branch_fed(&mut self, root: &Path, heard: &Result<Option<Pr>, gitops::Error>, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        let now = Instant::now();
        folder.watcher.record(now, heard);
        folder.at = Some(now);
        if folder.pr.as_ref() != Some(heard) {
            folder.pr = Some(heard.clone());
            // The pull request moved: the commits may have, so the graph is read again at the next look, which is now.
            folder.watcher.nudge();
            self.branch_tick(cx);
            cx.notify();
        }
        self.loop_look(root, cx);
        self.notes_look(root, cx);
    }

    /// The person looked at the branch: what is known is asked again if it is not new (the watcher never lets two asks be less than 15
    /// seconds apart, however often this is called).
    pub(in crate::workspace) fn branch_nudge(&mut self, root: &Path, cx: &mut Context<Self>) {
        if let Some(folder) = self.files.card.ship.folders.get_mut(root) {
            folder.watcher.nudge();
        }
        self.branch_tick(cx);
    }

    /// Sets the timer for the next look at a folder, when it is not due now: the window is not asked to look in between.
    fn branch_arm(&mut self, root: &Path, wait: Duration, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        let now = Instant::now();
        let due = now + wait;
        // Already waiting for about then.
        if folder.armed.is_some_and(|at| at > now && at <= due + Duration::from_millis(500)) {
            return;
        }
        folder.armed = Some(due);
        folder.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.branch_tick(cx));
        }));
    }

    /// What the Branch view is made from for a folder, as the window knows it now: what GitHub said, the graph and the probe. The pull
    /// request is the panel's own while the panel polls this folder (it is the same, handed down by `branch_fed`).
    pub(in crate::workspace) fn branch_facts_of<'a>(&'a self, root: &Path, merge_door: bool) -> Option<card::branch_view::Facts<'a>> {
        let folder = self.files.card.ship.folders.get(root)?;
        // The clock of the window: the one that a scripted run freezes, so that the ages of a picture are the same on every run.
        let now = crate::sessions::wall_now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
        Some(card::branch_view::Facts { pr: folder.pr.as_ref(), graph: folder.graph.as_ref(), probe: folder.probe.as_ref(), merge_door, now })
    }

    /// What the hover on the count of conflicts says: a title and the two sides of each place that clashes, as the probe read them from the
    /// files; none where there is nothing to tell.
    pub(in crate::workspace) fn branch_conflict_tip(&self, root: &Path) -> Option<(String, String)> {
        let folder = self.files.card.ship.folders.get(root)?;
        let Some(Ok(probe)) = folder.probe.as_ref() else { return None };
        card::branch_view::conflict_tip(probe)
    }

    /// What the chain in the foot of a Thread's card says of the pull request of its branch: none where the folder of its pane is no git repository, nothing was heard
    /// yet, or GitHub could not be asked.
    pub(in crate::workspace) fn branch_chip_of(&self, id: PaneId) -> Option<crate::chat_ui::BranchChip> {
        let folder = self.files.card.ship.folders.get(&self.branch_folder_of(id)?)?;
        card::branch_view::chip(folder.pr.as_ref(), folder.graph.as_ref())
    }

    /// The base that a person picked in the branch view of the folder that a pane's Thread is in, where one was picked (`Ship::picked_base`): the changes that the Thread's `@branch` reads are
    /// read against it, as the view reads them.
    pub(in crate::workspace) fn branch_base_of(&self, id: PaneId) -> Option<String> {
        self.files.card.ship.picked_base(&self.branch_folder_of(id)?)
    }

    /// Where the folder of a pane stands now, as the window follows it (`project_follow`, also for a pane on another Computer): the branch it is on, or the first letters of
    /// the commit where it is on none, and whether it is a linked worktree of its project. None for a pane the window does not know; a folder that is no git repository
    /// has no branch and is no worktree.
    pub(in crate::workspace) fn where_of(&self, id: PaneId) -> Option<crate::chat_ui::WhereNow> {
        let pane = self.panes.get(&id)?;
        let found = pane.project.as_ref().filter(|project| project.kind == projects::Kind::Git);
        Some(crate::chat_ui::WhereNow { branch: found.and_then(|found| found.branch.clone()), worktree: found.is_some_and(|found| found.copy.is_some()) })
    }
}

impl Workspace {
    /// The chip over the field of a Thread was pressed: the Branch view is shown in the panel at the right where that has room, and as a
    /// popover from the chip where it has not. `from` is the box the chip was drawn in.
    pub(in crate::workspace) fn branch_open(&mut self, id: PaneId, from: gpui_kit::Bounds<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.note_focus(id, cx);
        // The chip says where the branch stands: it is the view, not the page of a commit that was open before.
        self.branch_commit_forget(id);
        if let Some(root) = self.branch_folder_of(id) {
            // Looked at, so asked again if it has been a while.
            self.branch_nudge(&root, cx);
        }
        // Whether the panel would be drawn is asked as if it were open: it is what decides between the panel and the popover.
        let was = std::mem::replace(&mut self.files.open, true);
        let room = self.dock_drawn(window);
        self.files.open = was;
        let ship = &mut self.files.card.ship;
        if room {
            ship.popover = None;
            self.files.card.changes_scope = card::ReviewScope::BranchVsBase;
            self.files.card.ship.stale = true;
            self.card_open(card::View::Changes, window, cx);
        } else {
            ship.chip = false;
            ship.branch_menu = None;
            ship.popover = Some(Popover { pane: id, from });
            self.ship_ask_focus(window, cx);
            cx.notify();
        }
    }

    /// The popover is put away, and the keyboard goes back to the pane.
    pub(in crate::workspace) fn branch_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pop) = self.files.card.ship.popover.take() {
            // The page of a commit that stood in the card goes with it: the card opens as the view the next time.
            self.branch_commit_forget(pop.pane);
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The project as the asks of the agent need it, from what the window knows of the branch of this folder (nothing is asked here).
    pub(in crate::workspace) fn branch_git(&self, root: &Path) -> Option<super::git_asks::Git> {
        use super::git_asks::{Git, Pull};
        let folder = self.files.card.ship.folders.get(root)?;
        let graph = folder.graph.as_ref().and_then(|graph| graph.as_ref().ok());
        let pr = match folder.pr.as_ref() {
            Some(Ok(Some(pr))) if pr.state == gitops::PrState::Open => Some(pr),
            _ => None,
        };
        let conflicts = match folder.probe.as_ref() {
            Some(Ok(Probe::Conflicts { hunks, .. })) => *hunks,
            _ => 0,
        };
        Some(Git {
            branch: graph.and_then(|graph| graph.branch.clone()).or_else(|| pr.map(|pr| pr.head.clone())),
            base: pr.map(|pr| pr.base.clone()).or_else(|| graph.map(|graph| graph.base.clone())),
            pull: pr.map(|pr| Pull { number: pr.number, url: pr.url.clone(), conflicting: pr.mergeable == gitops::Mergeable::Conflicting }),
            conflicts,
            behind: graph.map_or(0, |graph| graph.rows.iter().filter(|row| row.lane == gitops::Lane::Base && !row.fork).count()),
            folder: Some(root.to_string_lossy().into_owned()),
            ..Git::default()
        })
    }

    /// The button at the foot of the Branch view was pressed. Each is a door that already exists: the sheet in which a pull request is
    /// made, the line of the agent (which is only FILLED, never sent), the sheet of the Board that asks once more before it merges. In the
    /// popover there is no panel for the sheet to stand over, so there `Create pull request` fills the line of the agent as well.
    pub(in crate::workspace) fn branch_do(&mut self, button: card::branch_view::Button, root: &Path, in_popover: bool, window: &mut Window, cx: &mut Context<Self>) {
        use super::git_asks::Ask;
        use card::branch_view::Button;
        // The two buttons of the draft line change the pull request where they stand: the popover stays, to show the new state.
        if let Button::MarkReady | Button::BackToDraft = button {
            return self.branch_draft(root, button == Button::BackToDraft, cx);
        }
        if in_popover {
            self.branch_close(window, cx);
        }
        match button {
            Button::CreatePullRequest if !in_popover => self.ship_open_sheet(window, cx),
            Button::CreatePullRequest => self.branch_ask_agent(Ask::PullRequest, root, window, cx),
            Button::ResolveConflicts => self.branch_ask_agent(Ask::Conflicts, root, window, cx),
            Button::Merge => self.open_merge_task(window, cx),
            Button::MarkReady | Button::BackToDraft => {}
        }
    }

    /// `Mark ready` or `Back to draft` was pressed: GitHub is asked to take the branch's pull request out of draft, or to put it back (`draft`),
    /// away from the window and through `cursio git pr ready` like every other ask, so a project on another computer is asked there. A second
    /// press while the first is out answers nothing (`Folder::changing`).
    pub(in crate::workspace) fn branch_draft(&mut self, root: &Path, draft: bool, cx: &mut Context<Self>) {
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
        let Some(folder) = self.files.card.ship.folders.get_mut(root) else { return };
        let Some(Ok(Some(pr))) = folder.pr.as_ref() else { return };
        if folder.turning.is_some() {
            return;
        }
        let (number, branch, asked) = (pr.number, folder.branch.clone(), root.to_path_buf());
        folder.turning = Some(cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let said = cx.background_executor().spawn(async move { ask(&place, &at, &Do::PrDraft { number, draft }) }).await;
            let _ = this.update(cx, |this, cx| this.branch_drafted(asked, branch, said, cx));
        }));
        cx.notify();
    }

    /// GitHub answered the change of the draft state. What it says the pull request is now is what the view shows at once; a refusal is told in
    /// the corner of the pane, in words (the pull request may have been merged on the web a moment ago). Either way GitHub is looked at again now:
    /// by the panel's poll where the panel is on this folder, and by the folder's own look where it is not.
    fn branch_drafted(&mut self, root: PathBuf, branch: Option<String>, said: Result<Value, gitops::Error>, cx: &mut Context<Self>) {
        let Some(folder) = self.files.card.ship.folders.get_mut(&root).filter(|folder| folder.branch == branch) else { return };
        folder.turning = None;
        folder.watcher.nudge();
        let refused = match said {
            Ok(value) => {
                if let Some(pr) = field::<Pr>(&value, "pr") {
                    folder.pr = Some(Ok(Some(pr)));
                }
                None
            }
            Err(error) => Some(explain(&error).0),
        };
        if let Some(words) = refused {
            self.say_here(words, true, cx);
        }
        if self.files.card.ship.prs.root.as_deref() == Some(root.as_path()) {
            self.ship_pr_changed(cx);
        }
        self.branch_tick(cx);
        cx.notify();
    }

    /// An ask of the agent about the branch of this folder: its words go on the line of the agent for the person to read and send.
    pub(in crate::workspace) fn branch_ask_agent(&mut self, ask: super::git_asks::Ask, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match self.branch_git(root) {
            Some(git) => self.ask_the_agent_of(ask, &git, window, cx),
            None => self.say_here(tr!("That ask does not fit the project as it is now.").to_string(), true, cx),
        }
    }
}

/// The folders as the window keeps them.
pub(in crate::workspace) type Folders = HashMap<PathBuf, Folder>;

#[cfg(test)]
#[path = "branch_tests.rs"]
mod tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "branch_window_tests.rs"]
mod window_tests;

#[cfg(test)]
#[path = "branch_draft_tests.rs"]
mod draft_tests;
