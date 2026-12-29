use super::*;
use crate::config::NewTabOpens;
use crate::far::Told;
use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedSender;
use std::sync::Weak;

mod asks;
#[cfg(test)]
mod window_tests;

/// The folders under a person's home that code is usually kept in: looked at for projects when none was named.
const USUAL_FOLDERS: [&str; 6] = ["Projects", "Developer", "Code", "repos", "src", "work"];

/// What a Computer's window has asked about the folders of its panes and is still waiting for (`asks.rs`), where the answers come in (`tell`), and the Computer they were asked of.
#[derive(Default)]
pub(super) struct FarPass {
    asks: asks::FarAsks,
    tell: Option<UnboundedSender<asks::Arrived<Told>>>,
    of: Option<Weak<Far>>,
}

impl FarPass {
    /// Whether the questions that are out went to this Computer.
    fn is_of(&self, far: &Arc<Far>) -> bool {
        self.of.as_ref().is_some_and(|of| Weak::ptr_eq(of, &Arc::downgrade(far)))
    }
}

/// What a Computer said of a folder, as the window keeps it.
struct FolderSaid {
    project: Option<Found>,
    home: Option<String>,
}

/// The project that a far end's answer names: the main root with the copy it works in, when the folder is in a linked Worktree copy. Telling a copy may look at a disk of this
/// Mac (`infer_copy_root`), so it is done away from the window's thread, as it was when the whole pass was.
fn settled(told: Told) -> FolderSaid {
    let Told { root, branch, home, project_copy, .. } = told;
    let project = root.map(|root| {
        let root_path = PathBuf::from(&root);
        let copy = project_copy.map(PathBuf::from);
        if copy.is_some() {
            Found::with_copy(root_path, branch, copy)
        } else if let Some((main_root, copy_root)) = projects::infer_copy_root(&root_path) {
            Found::with_copy(main_root, branch, Some(copy_root))
        } else {
            Found::new(root_path, branch)
        }
    });
    FolderSaid { project, home }
}

impl Workspace {
    // ---- projects ------------------------------------------------------------

    /// Learns which project each pane is in, and which branch it is on, and
    /// keeps the latest of the projects. The folders are looked at out of the
    /// way of the window, now and then and when what runs in a pane changed.
    /// Called with every frame; it does something only when it is due.
    pub(super) fn follow_projects(&mut self, cx: &mut Context<Self>) {
        self.keep_facts(cx);
        // What a machine over there has is looked at there.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.projects.scanned_at.is_none_or(|at| at.elapsed() >= SCANNED_EVERY) {
            self.scan_projects(cx);
        }
        // The times of the folders, for the order `created` (`project_order`): asked once for each, out of the way of the window.
        self.read_project_times(cx);
        if self.projects.watch.is_none() {
            self.projects.watch = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(PROJECTS_EVERY).await;
                    if this.update(cx, |this, cx| this.follow_projects(cx)).is_err() {
                        break;
                    }
                }
            }));
        }
        // This Mac's folders are looked at in one pass, which a new look waits for. A Computer's are asked one by one and each answer is taken as it comes, so a look may
        // begin while questions of an earlier one are still out (`FarPass`).
        if self.far.is_none() && self.projects.reading.is_some() {
            return;
        }
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        let at = self.front_folder(cx);
        let missing_project = self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            // A pane of a Computer's window that is in no project is looked for until its folder has been asked about since the pane began, and not at every frame after that: a
            // folder that is in no project, or does not answer, is asked again by the clock (`PROJECTS_EVERY`), and no other folder is asked again for it.
            let asked = |cwd: &Path| self.far.is_some() && self.projects.far_pass.asks.asked_since(&far::text_of(cwd), pane.started);
            pane.project.is_none() && terminal.exited.is_none() && terminal.cwd.as_deref().is_some_and(|cwd| !asked(cwd))
        });
        let due = missing_project || self.projects.at.is_none_or(|at| at.elapsed() >= PROJECTS_EVERY);
        if at == self.projects.front && !due {
            return;
        }
        // A look that was asked for (a folder changed under a pane) and not only due.
        let demanded = self.projects.at.is_none();
        self.projects.front = at;
        self.projects.at = Some(Instant::now());
        let asked: Vec<(PaneId, PathBuf)> = self
            .panes
            .iter()
            .filter_map(|(id, pane)| {
                let terminal = pane.terminal.read(cx);
                terminal.cwd.clone().filter(|_| terminal.exited.is_none()).map(|cwd| (*id, cwd))
            })
            .collect();
        if let Some(far) = self.far.clone() {
            self.ask_far(&far, asked, front, demanded, cx);
            return;
        }
        let home = crate::procinfo::home();
        let known_roots: Vec<PathBuf> = self.projects.recents.list().to_vec();
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() && self.far.is_none() {
            let found = asked
                .into_iter()
                .map(|(id, cwd)| (id, projects::find_among(&cwd, &known_roots, home.as_deref())))
                .collect::<Vec<_>>();
            self.note_projects(found, front, cx);
            return;
        }
        self.projects.reading = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    // Two hundred panes are in a few dozen folders: each folder is looked at once, not once for each pane. A folder that does not answer is left alone, with its pane as it was, and holds none of the others.
                    projects::find_each(asked, &known_roots, home.as_deref(), crate::stuck_disk::PATIENCE_ASKED)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.projects.reading = None;
                this.note_projects(found, front, cx);
                // Frames that came while the folders were being looked at did
                // nothing; if what they would have looked at is different
                // now, one more is asked for.
                if this.projects.at.is_none() || this.front_folder(cx) != this.projects.front {
                    cx.notify();
                }
            });
        }));
    }

    /// Look up the same pane whose branch is shown by the tab, in front first as in tab_facts_of. The folder requested is its working directory, not the root of the project.
    pub(super) fn branch_refreshing(&self, ix: usize, cx: &gpui_kit::App) -> bool {
        let pass = &self.projects.far_pass;
        if self.projects.reading.is_none() || !self.far.as_ref().is_some_and(|far| pass.is_of(far)) {
            return false;
        }
        let Some(tab) = self.tabs.get(ix) else { return false };
        let others = self.float.panes(tab).into_iter().filter(|id| *id != tab.focused);
        let mut panes = std::iter::once(tab.focused).chain(others).filter_map(|id| self.panes.get(&id));
        let Some(pane) = panes.find(|pane| pane.project.as_ref().is_some_and(|project| project.branch.is_some())) else { return false };
        let terminal = pane.terminal.read(cx);
        terminal.exited.is_none() && terminal.cwd.as_deref().is_some_and(|cwd| pass.asks.slow(&far::text_of(cwd)))
    }

    /// A look at the folders of the panes of a Computer's window. Each folder is asked once, however many panes are in it, and each answer is put on its panes as it comes
    /// (`far_arrived`): a branch is ready when its own folder has answered, not when the slowest has. A pane whose folder has not answered keeps the project it had, and
    /// the window is waiting for folders (`reading`, which the strip and the tabs already read) until every question is over. See `asks.rs`.
    fn ask_far(&mut self, far: &Arc<Far>, asked: Vec<(PaneId, PathBuf)>, front: Option<PaneId>, demanded: bool, cx: &mut Context<Self>) {
        let mut asked = asked;
        asked.sort_by_key(|(id, _)| *id);
        let front_dir = front.and_then(|front| asked.iter().find(|(id, _)| *id == front)).map(|(_, cwd)| far::text_of(cwd));
        let wanted = asks::distinct(asked.iter().map(|(_, cwd)| far::text_of(cwd)));
        let pass = &mut self.projects.far_pass;
        // Questions that went to a Computer that was changed since, or that nothing listens for any more, are let go of: what comes for them is nobody's.
        if self.projects.reading.is_none() || !pass.is_of(far) {
            pass.asks.forget_all();
            pass.tell = None;
            pass.of = Some(Arc::downgrade(far));
            self.projects.reading = None;
        }
        let plan = pass.asks.look(front_dir.as_deref(), &wanted, asks::MOST_OUT);
        // A folder that has a question out is not asked again. A look that was asked for is made for it, and for it alone, when its question is over (`far_arrived`): the folders that
        // were not out have just been asked, and asking them again for each answer would keep a Computer busy for as long as one folder does not answer.
        if plan.busy && demanded {
            pass.asks.owe_busy(&wanted, &plan.ask);
        }
        if plan.ask.is_empty() {
            return;
        }
        let tell = match self.projects.far_pass.tell.clone() {
            Some(tell) => tell,
            None => self.listen(cx),
        };
        asks::ask_folders(far, plan.ask, move |arrived| {
            let _ = tell.unbounded_send(arrived);
        });
    }

    /// Starts taking in what the Computer says of folders, one answer at a time, until no question is out. The answers come into the returned channel from the
    /// connection's thread; what each says is turned into a project away from the window's thread, as a pass of this Mac's folders does it.
    fn listen(&mut self, cx: &mut Context<Self>) -> UnboundedSender<asks::Arrived<Told>> {
        let (tell, mut told) = futures::channel::mpsc::unbounded::<asks::Arrived<Told>>();
        self.projects.far_pass.tell = Some(tell.clone());
        self.projects.reading = Some(cx.spawn(async move |this, cx| {
            while let Some(arrived) = told.next().await {
                let arrived = cx.background_executor().spawn(async move { arrived.map(settled) }).await;
                if !this.update(cx, |this, cx| this.far_arrived(arrived, cx)).unwrap_or(false) {
                    break;
                }
            }
        }));
        tell
    }

    /// What a Computer said of one folder, taken in. The panes that are in that folder now are given its project, or told they are in none; an answer that is no longer
    /// waited for, or a question that ended with no answer, changes no pane. Whether the window is still waiting for folders is the answer.
    fn far_arrived(&mut self, arrived: asks::Arrived<FolderSaid>, cx: &mut Context<Self>) -> bool {
        let Some(far) = self.far.clone().filter(|far| self.projects.far_pass.is_of(far)) else {
            // The Computer was changed since these questions were asked: nothing that the old one says counts, and the next look asks the new one.
            self.projects.far_pass.asks.forget_all();
            self.projects.far_pass.tell = None;
            self.projects.reading = None;
            self.projects.at = None;
            cx.notify();
            return false;
        };
        let dir = arrived.dir.clone();
        // Clear a slow folder's mark even if its branch did not change or the read failed.
        if self.projects.far_pass.asks.slow(&dir) {
            cx.notify();
        }
        if let asks::Taken::Said(said) = self.projects.far_pass.asks.take_in(arrived) {
            if let Some(home) = said.home {
                self.projects.far_home = Some(PathBuf::from(home));
            }
            let front = self.tabs.get(self.active).map(|tab| tab.focused);
            let there = asks::panes_in(
                &dir,
                self.panes.iter().map(|(id, pane)| {
                    let terminal = pane.terminal.read(cx);
                    (*id, terminal.exited.is_some(), terminal.cwd.as_deref().map(far::text_of))
                }),
            );
            let found = there.into_iter().map(|id| (id, said.project.clone())).collect::<Vec<_>>();
            self.note_projects(found, front, cx);
        }
        // The folders that waited for room are asked now that there is some: the same look going on, not a new one.
        if let Some(tell) = self.projects.far_pass.tell.clone() {
            let ask = self.projects.far_pass.asks.top_up(asks::MOST_OUT);
            asks::ask_folders(&far, ask, move |arrived| {
                let _ = tell.unbounded_send(arrived);
            });
        }
        let waiting = self.projects.far_pass.asks.waiting();
        if !waiting {
            self.projects.reading = None;
            self.projects.far_pass.tell = None;
        }
        // Frames that came while questions were out did nothing; if what they would have looked at is different now, one more is asked for.
        if self.projects.at.is_none() || self.front_folder(cx) != self.projects.front {
            cx.notify();
        }
        waiting
    }

    /// Looks for the projects in the folders that the config names (the
    /// projects that are known before they were worked in), out of the way of
    /// the window. What a computer over there has is not looked for from here.
    pub(super) fn scan_projects(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.projects.scanning.is_some() {
            return;
        }
        let home = crate::procinfo::home();
        let roots: Vec<PathBuf> =
            self.config.project_roots.iter().filter_map(|named| projects::expand_root(named, home.as_deref())).collect();
        // With no folder named, the usual folders for code under the home are looked at, those that are there: which of them are is asked of the disk by the thread that scans, and not by this one, since a home on
        // a share that is slow is one whose folders are slow to answer.
        let usual = roots.is_empty() && std::env::var_os("CURSIO_SCRIPT").is_none() && home.is_some();
        self.projects.scanned_at = Some(Instant::now());
        if roots.is_empty() && !usual {
            self.projects.scanned.clear();
            return;
        }
        self.projects.scanning = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let mut roots = roots;
                    if usual && let Some(home_dir) = home.as_deref() {
                        roots.extend(USUAL_FOLDERS.iter().map(|candidate| home_dir.join(candidate)).filter(|dir| dir.is_dir()));
                    }
                    projects::scan(&roots, home.as_deref())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.projects.scanning = None;
                this.projects.scanned_at = Some(Instant::now());
                if this.projects.scanned != found {
                    this.projects.scanned = found;
                    cx.notify();
                }
            });
        }));
    }

    /// When the folders of the projects were made, for the order `created` (`project_order`): asked once for each folder that a pane is a project of and that was not asked yet, out of the way of the window, and kept (a
    /// folder that the system does not say a time of is kept as not known, and is not asked again). Nothing is asked for another order, or of a computer over there: its folders are not looked at from here.
    pub(super) fn read_project_times(&mut self, cx: &mut Context<Self>) {
        if self.config.project_order != crate::config::ProjectOrder::Created || self.machine.is_some() || self.projects.times.is_some() {
            return;
        }
        let mut missing: Vec<PathBuf> = Vec::new();
        for found in self.panes.values().filter_map(|pane| pane.project.as_ref()) {
            if !self.projects.created.contains_key(&found.root) && !missing.contains(&found.root) {
                missing.push(found.root.clone());
            }
        }
        if missing.is_empty() {
            return;
        }
        self.projects.times = Some(cx.spawn(async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async move {
                    missing
                        .into_iter()
                        .map(|root| {
                            let at = std::fs::metadata(&root).and_then(|meta| meta.created()).ok();
                            (root, at)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.projects.times = None;
                this.projects.created.extend(made);
                cx.notify();
            });
        }));
    }

    /// Where each of the projects stands in the order that the settings ask for (`project_order`), as a number to sort by, the smallest first, for the folders `roots` (a rank for each, in the same order). `hand` gives every
    /// folder the same rank: the order the list has is what stands. `recent` is the place in the projects that were worked in lately (the one worked in last is `0`) and `created` is how many of the folders are newer than the
    /// folder (the newest is `0`). A folder that has no place (it is not among the recents yet, or the system does not say when it was made) ranks last, and what ranks alike keeps the order it had.
    pub(super) fn project_ranks(&self, roots: &[&Path]) -> Vec<u8> {
        const LAST: u8 = u8::MAX;
        let most = usize::from(LAST) - 1;
        match self.config.project_order {
            crate::config::ProjectOrder::Hand => vec![0; roots.len()],
            crate::config::ProjectOrder::Recent => {
                let recents = self.projects.recents.list();
                roots
                    .iter()
                    .map(|root| recents.iter().position(|seen| crate::os_fs::same_place(seen, root)).map_or(LAST, |place| place.min(most) as u8))
                    .collect()
            }
            crate::config::ProjectOrder::Created => {
                let made: Vec<Option<std::time::SystemTime>> = roots.iter().map(|root| self.projects.created.get(*root).copied().flatten()).collect();
                made.iter()
                    .map(|at| match at {
                        Some(at) => made.iter().flatten().filter(|other| *other > at).count().min(most) as u8,
                        None => LAST,
                    })
                    .collect()
            }
        }
    }

    /// What holds the place of a project's heading while the pointer is on the list (`hold_still`): a key that no row has (a row's is the place of a computer and the number of its tab, and no window has `usize::MAX`
    /// computers), made of the folder.
    pub(super) fn heading_key(root: &Path) -> (usize, u64) {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        root.hash(&mut hasher);
        (usize::MAX, hasher.finish())
    }

    /// The home folder of the disk that this window's folders are on: this Mac's, or the one that the Computer of a Computer's window told.
    pub(super) fn home_here(&self) -> Option<PathBuf> {
        if self.machine.is_none() { crate::procinfo::home() } else { self.projects.far_home.clone() }
    }

    /// What each of `roots` is called where a list names them: what the window calls the project (`Config::project_label`), and after it where it is when another of the roots is called the
    /// same (`projects::tell_apart`), so that a row of the list is never one that a person cannot tell from another.
    pub(super) fn names_told_apart<'a>(&self, roots: impl IntoIterator<Item = &'a Path>) -> std::collections::HashMap<&'a Path, String> {
        let mut once: Vec<&'a Path> = Vec::new();
        for root in roots {
            if !once.contains(&root) {
                once.push(root);
            }
        }
        let labels: Vec<String> = once.iter().map(|root| self.config.project_label(root)).collect();
        let named: Vec<projects::Named<'_>> = once.iter().zip(&labels).map(|(root, label)| projects::Named { label, root, computer: None }).collect();
        let told = projects::tell_apart(&named, self.home_here().as_deref());
        once.iter().copied().zip(labels).zip(told).map(|((root, label), place)| (root, projects::with_place(&label, place.as_deref()))).collect()
    }

    /// The folder of the pane in front.
    pub(super) fn front_folder(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        let tab = self.tabs.get(self.active)?;
        self.panes.get(&tab.focused)?.terminal.read(cx).cwd.clone()
    }

    /// What was found of the projects of the panes: shown in their headers,
    /// the one in front made the latest, the others known.
    fn note_projects(&mut self, found: Vec<(PaneId, Option<Found>)>, front: Option<PaneId>, cx: &mut Context<Self>) {
        let mut changed = false;
        let mut kept = false;
        for (id, project) in found {
            let Some(pane) = self.panes.get_mut(&id) else {
                continue;
            };
            if pane.project != project {
                pane.project = project.clone();
                changed = true;
            }
            let Some(project) = project else {
                continue;
            };
            kept |= if Some(id) == front {
                self.projects.recents.touch(&project.root)
            } else {
                self.projects.recents.know(&project.root)
            };
        }
        if kept {
            self.touch(cx);
        }
        if changed {
            cx.notify();
        }
    }

    /// The projects that were worked in lately, the latest first, as the
    /// palette lists them, and whether a tab is in each. What is not there
    /// any more is left out.
    pub(super) fn project_entries(&self, cx: &gpui_kit::App) -> Vec<(Entry, bool)> {
        // What a machine over there has is known by what it told: its folders are not looked at from here.
        if self.machine.is_some() {
            if self.far.is_none() {
                return Vec::new();
            }
            let home = self.projects.far_home.clone();
            return self
                .projects
                .recents
                .list()
                .iter()
                .map(|root| {
                    let open = self.tab_in(root, cx).is_some();
                    // The branch, and what kind it is, are known of a project that a pane is in.
                    let found = self.panes.values().find_map(|pane| pane.project.as_ref().filter(|found| found.root == *root));
                    let branch = found.and_then(|found| found.branch.clone());
                    let kind = found.map_or(projects::Kind::Git, |found| found.kind);
                    // A folder over there is not one of this Mac, whose tables name the projects: it is its own name.
                    (Entry::project(root, &projects::name_of(root), branch.as_deref(), kind, home.as_deref(), open), open)
                })
                .collect();
        }
        let home = crate::procinfo::home();
        // What was worked in lately comes first (repositories and the folders that were opened, which have no branch to say); then what
        // was found in the folders that are named, by name. A folder that is gone is left out, saying nothing. What each says of itself is asked of its
        // disk away from the window's thread and waited for a blink (`project_rows`).
        let order = self.tab_stands(cx);
        self.listed_projects()
            .into_iter()
            .map(|root| {
                let row = project_rows::row_of(&root, &order, crate::stuck_disk::patience());
                let open = row.open.is_some();
                (Entry::project(&root, &self.config.project_label(&root), row.branch.as_deref(), row.kind, home.as_deref(), open), open)
            })
            .collect()
    }

    /// The projects of this Mac that the window lists, in the order of `project_entries`: what the fold `Your projects` of the settings lets a person give a name and a logo to. A
    /// Computer's folders are not ones whose tables this Mac has, so a window of one lists none.
    pub(crate) fn known_projects(&self) -> Vec<PathBuf> {
        if self.machine.is_some() {
            return Vec::new();
        }
        self.listed_projects()
    }

    /// The projects of this Mac that are listed: what was worked in lately and what was found (`projects::listed`), less the ones that were taken out of the list (`removed` in the
    /// table of the project, which Settings, Projects writes). Taking one out forgets nothing and deletes nothing: the list leaves it out, and putting it back lists it where it was.
    pub(super) fn listed_projects(&self) -> Vec<PathBuf> {
        projects::listed_with(&self.seen_notes, self.projects.recents.list(), &self.projects.scanned, |root| !self.config.project_removed(root))
    }

    /// Opens the list of the projects; the key that opens it closes it again.
    pub(super) fn open_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_projects = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_projects());
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if was_projects {
            return;
        }
        let nothing = match &self.machine {
            Some(machine) if self.far.is_none() => tr_f!("{machine} is not in the settings file any more.", machine = machine),
            Some(machine) => tr_f!("No project of {machine} yet: open a pane in a folder with a git repository.", machine = machine),
            None => tr!("No project yet").to_string(),
        };
        let mut entries: Vec<Entry> = self.project_entries(cx).into_iter().map(|(entry, _)| entry).collect();
        // The way to a folder that is not in the list is its first row, kept there while nothing is typed and found by typing "open";
        // a list with no project in it has the same words as a button (`with_way`). The dialog is this Mac's: a computer's list has none.
        let local = self.machine.is_none();
        if local && !entries.is_empty() {
            entries.insert(0, Entry::command(Command::OpenFolder));
        }
        let theme = self.theme;
        let palette = cx.new(|cx| {
            let palette = Palette::projects(entries, nothing, theme, window, cx);
            if local {
                palette.with_way(
                    "palette-open-folder",
                    tr!(projects::OPEN_FOLDER),
                    tr!(projects::WHAT_A_PROJECT_IS),
                    Choice::Command(Command::OpenFolder),
                )
            } else {
                palette
            }
        });
        self.show_palette(palette, window, cx);
    }

    /// Goes to a project: to the tab that is in it, when there is one and a
    /// tab of its own was not asked for, else to a new tab in it.
    pub(super) fn open_project(&mut self, root: PathBuf, new_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_none() {
            let there = folder_asked(&root);
            let shown = projects::shown(&root, crate::procinfo::home().as_deref());
            match there {
                // A folder that does not answer is not forgotten: it may be a share that comes back.
                None => {
                    cx.emit(WorkspaceEvent::Tell(tr_f!("{shown} is not answering.", shown = shown)));
                    return;
                }
                Some(false) => {
                    if self.projects.recents.forget(&root) {
                        self.touch(cx);
                    }
                    cx.emit(WorkspaceEvent::Tell(tr_f!("{shown} is not there any more.", shown = shown)));
                    return;
                }
                Some(true) => {}
            }
        }
        if self.projects.recents.touch(&root) {
            self.touch(cx);
        }
        if !new_tab && let Some(ix) = self.tab_in(&root, cx) {
            self.select_tab_at(ix, window, cx);
            return;
        }
        self.open_tab(Some(root), None, window, cx);
    }

    /// Open Folder...: the system's dialog for a folder (this Mac's: the window of another computer has no use for it), and what it
    /// answers goes to `open_folder_chosen`.
    pub fn open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr!("Open").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.open_folder_chosen(path, window, cx));
            }
        })
        .detach();
    }

    /// A folder was chosen to be opened: a new tab in it, and the folder is remembered as a project. This is the one place that the
    /// answer of the dialog goes to, and where the tests of the window and a script's `answer_paths` come. The project is the repository
    /// the folder is in, or else the folder itself, and it is put first in the projects that were worked in lately, which is where it is
    /// kept from one start to the next. The home folder and the root of the disk are no project: a tab opens there and nothing is
    /// remembered. A folder that is not there, or is not one, or cannot be read says so in one line and opens nothing.
    pub(super) fn open_folder_chosen(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open_folder_as(path, NewTabOpens::Terminal, window, cx);
    }

    /// `open_folder_chosen` with the kind of tab that the folder opens in: a plain shell as Open Folder makes, or a Thread in the folder where
    /// it takes the place of a first tab that was one (`start_in_folder`).
    fn open_folder_as(&mut self, path: PathBuf, kind: NewTabOpens, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let home = crate::procinfo::home();
        if let Some(trouble) = folder_trouble(&path) {
            cx.emit(WorkspaceEvent::Tell(format!("{} {trouble}.", projects::shown(&path, home.as_deref()))));
            return;
        }
        self.remember_started_in(&path, cx);
        match kind {
            NewTabOpens::Terminal => self.open_tab(Some(path), None, window, cx),
            NewTabOpens::Thread => {
                self.open_thread_tab_in(Some(path), true, window, cx);
            }
        }
    }

    /// The first run's page of folders ended with Start: the folder is opened as a tab as a chosen folder is (`open_folder_chosen`), and
    /// the first tab goes with it if it is still what opening Cursio made and nothing was done in it (`untouched_first_tab`): the plain
    /// Terminal in the home folder, or the empty Thread that a window makes where a new tab is a Thread. The folder's tab is of the kind that
    /// went, so a person who began in a Thread goes on in one. A tab that was used stays, and so does the first tab when the folder could not
    /// be opened (that is said in one line, as Open Folder says it): a person is never left with no tab.
    pub fn start_in_folder(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.untouched_first_tab(cx).map(|kind| (kind, self.tabs[0].id));
        let before = self.tabs.len();
        self.open_folder_as(path, first.map_or(NewTabOpens::Terminal, |(kind, _)| kind), window, cx);
        if let Some((_, id)) = first
            && self.tabs.len() > before
            && let Some(ix) = self.tabs.iter().position(|tab| tab.id == id)
        {
            self.close_tab_for_good(ix, window, cx);
        }
    }

    /// The first run ended on an agent that was chosen, with the folder that the person picked or with none: that agent's Thread opens, in that folder or where a new Thread opens, with its field
    /// ready and nothing sent. Only the agent that was chosen starts: the one that a New Thread would take (the profile that the settings name, the one used last, the first that is ready) is
    /// no stand-in for it, and a Terminal is none either. An agent that cannot be started here (its program is gone since the card chose it, or it has no Thread) is told in one line and
    /// nothing is opened; so is a folder that is not there any more (the card asked that too, while the person could still choose another). The first tab goes with the Thread if it is still
    /// what opening Cursio made and nothing was done in it (`untouched_first_tab`): a tab that was used stays, and so does every other pane.
    pub fn start_first_thread(&mut self, agent: crate::welcome::Agent, folder: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let name = agent.title();
        let merged = crate::catalogue::merged(&self.config);
        // The built-in entry before an agent of your own that is called by the same agent's name: it is the one that the program the person said (`[agent_program]`) is the program of, and the one
        // that the first screen showed (`firstrun::rows`).
        let entry = merged.entries.iter().filter(|entry| crate::vendors::by_name(&entry.name) == Some(agent.id())).min_by_key(|entry| entry.own).cloned();
        let Some(entry) = entry.filter(|entry| entry.kind == crate::catalogue::Kind::Acp) else {
            self.say_here_error(tr_f!("{name} has no Thread here", name = name), cx);
            return;
        };
        if !self.standing_here(&entry).can_start() {
            self.say_here_error(tr_f!("{name} is not installed here", name = name), cx);
            return;
        }
        if let Some(path) = &folder {
            if let Some(trouble) = folder_trouble(path) {
                let shown = projects::shown(path, crate::procinfo::home().as_deref());
                cx.emit(WorkspaceEvent::Tell(format!("{shown} {trouble}.")));
                return;
            }
            self.remember_started_in(path, cx);
        }
        let first = self.untouched_first_tab(cx).map(|_| self.tabs[0].id);
        let before = self.tabs.len();
        let line = entry.start_line_with_starts(&self.config);
        let pane = self.start_thread_tab(folder, &entry, line, window, cx);
        if let Some(id) = first
            && pane.is_some()
            && self.tabs.len() > before
            && let Some(ix) = self.tabs.iter().position(|tab| tab.id == id)
        {
            self.close_tab_for_good(ix, window, cx);
        }
    }

    /// What is wrong with a folder that the first run's page of folders is asked to start in, in words that go after its name; none when it can be opened. The page asks it while the person can
    /// still choose another folder (`folder_trouble`, which a tab that is opened in a folder asks once the card has gone).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn folder_trouble_of(path: &Path) -> Option<&'static str> {
        folder_trouble(path)
    }

    /// `folder_trouble_of` as the kind of trouble it is: the page tells a folder that is gone, which it takes off, from one that the system keeps closed or that is slow to answer, which the person may
    /// still let in and which is kept where the person put it.
    pub fn folder_trouble_kind_of(path: &Path) -> Option<FolderTrouble> {
        folder_trouble_kind(path)
    }

    /// What the window's one tab is, when it is the tab that opening Cursio makes and nothing was done in it: one pane in the home folder, and
    /// either a Terminal (a shell, or nothing yet, and no command run in it: the shell says so when it can, `marks`) or a Thread (nothing said
    /// in it and nothing written in its field; an agent's own screen is neither). None for a tab that was used, and on another computer.
    fn untouched_first_tab(&self, cx: &gpui_kit::App) -> Option<NewTabOpens> {
        let [tab] = self.tabs.as_slice() else { return None };
        let leaves = self.float.panes(tab);
        let [leaf] = leaves.as_slice() else { return None };
        let pane = self.panes.get(leaf)?;
        let terminal = pane.terminal.read(cx);
        if self.machine.is_some() || terminal.is_tsp_active() || terminal.exited.is_some() || terminal.lost {
            return None;
        }
        let home = crate::procinfo::home();
        // The folder that a Thread with no project was given (`scratch_threads`) is where the first tab stands as well: it is the home folder's stand-in.
        let scratch = |cwd: &Path| crate::thread_scratch::folder_of(&crate::thread_scratch::root(), cwd).is_some();
        if home.is_none() || terminal.cwd.as_deref().is_some_and(|cwd| Some(cwd) != home.as_deref() && !scratch(cwd)) {
            return None;
        }
        if let Some(log) = terminal.chat() {
            // The program of a Thread's pane is its agent's adapter, not a shell: what makes the Thread used is what was said and written.
            let blank = log.items.is_empty() && pane.chat.as_ref().is_some_and(|chat| !chat.read(cx).has_draft(cx));
            return blank.then_some(NewTabOpens::Thread);
        }
        if terminal.process.as_deref().is_some_and(|name| !crate::procinfo::is_shell(name)) {
            return None;
        }
        (!crate::marks::marks(&terminal.term.lock()).iter().any(crate::marks::Mark::is_executed)).then_some(NewTabOpens::Terminal)
    }

    /// A folder that a tab is started in on purpose (Open Folder..., a task) is a project from now on, kept with the ones that were
    /// worked in, and so it stays one after a restart. A repository is one already, and the home folder and the root of the disk never
    /// are. What a computer has is its own: nothing is remembered of it here.
    pub(super) fn remember_started_in(&mut self, dir: &Path, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let Some(found) = projects::find_in_time(dir, Some(dir), crate::procinfo::home().as_deref()) else { return };
        // A folder that is opened on purpose is a project that is listed: one that was taken out of the list is put back by it (the shell writes the key out of the file).
        if self.config.project_removed(&found.root) {
            let key = self.config.project_table_key(&found.root).map_or_else(|| found.root.to_string_lossy().into_owned(), str::to_string);
            cx.emit(WorkspaceEvent::Setting(Pick::ProjectRemoved(key, false)));
        }
        if self.projects.recents.touch(&found.root) {
            self.files.following = None;
            self.touch(cx);
        }
    }
}

/// Whether `dir` is a folder, as a click that goes back to it asks (a tab brought back, a session gone on with, a Thread handed to another agent): on a thread of the disk's own and waited for a moment
/// (`stuck_disk::PATIENCE_ASKED`), so that a folder on a mount that never answers is a folder that is not answering and not a window that stands still. None when it did not answer: it is not known to be gone.
pub(super) fn folder_asked(dir: &Path) -> Option<bool> {
    let asked = dir.to_path_buf();
    crate::stuck_disk::within(dir, crate::stuck_disk::PATIENCE_ASKED, move || asked.is_dir())
}

/// What a click is told when the folder it goes back to cannot be gone to: that it is not there any more, or that it is not answering. None when the folder is there.
pub(super) fn folder_cannot_be_gone_to(dir: &Path) -> Option<String> {
    let there = folder_asked(dir);
    if there == Some(true) {
        return None;
    }
    let shown = projects::shown(dir, crate::procinfo::home().as_deref());
    Some(match there {
        Some(_) => tr_f!("{shown} is not there any more.", shown = shown),
        None => tr_f!("{shown} is not answering.", shown = shown),
    })
}

/// What is wrong with a folder that was asked to be opened: the words that go after its name, and whether the folder may be fine later with nothing done to it but the person's own say-so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderTrouble {
    /// It is not there (any more).
    Gone,
    /// It is there and is no folder.
    NotAFolder,
    /// It is there and this program is not let read it: what a Mac says of a folder until the person allows it in Privacy & Security.
    Closed,
    /// It is there and cannot be read for another reason (a path that runs through a file, a loop of links, a disk that fails): nothing the person allows changes that.
    Unreadable,
    /// It did not answer in time: a system prompt that waits for the person, or a mount that is asleep.
    Silent,
}

impl FolderTrouble {
    /// The words that go after the folder's name.
    pub fn words(self) -> &'static str {
        match self {
            FolderTrouble::Gone => tr!("is not there any more"),
            FolderTrouble::NotAFolder => tr!("is not a folder"),
            FolderTrouble::Closed | FolderTrouble::Unreadable => tr!("cannot be read"),
            FolderTrouble::Silent => tr!("is not answering"),
        }
    }

    /// Whether the folder is still the one the person meant and may be taken after the person has let it be read or it has answered. A folder that is gone or is no folder is not: nothing the person does
    /// to the system brings it back, so it is no use to keep it where it stands.
    pub fn may_pass(self) -> bool {
        matches!(self, FolderTrouble::Closed | FolderTrouble::Silent)
    }
}

/// What is wrong with a folder that was asked to be opened, in words that go after its name; none when it can be opened.
pub(super) fn folder_trouble(path: &Path) -> Option<&'static str> {
    folder_trouble_by(path, |dir| trouble_of(dir).map(FolderTrouble::words))
}

/// `folder_trouble`, with how the folder is asked: it is asked on a thread of its own and waited for a moment, so that a folder on a mount that never answers is one that is not answering, and not a
/// window that stands still (`stuck_disk`).
pub(super) fn folder_trouble_by(path: &Path, ask: impl FnOnce(&Path) -> Option<&'static str> + std::marker::Send + 'static) -> Option<&'static str> {
    asked_within(path, ask, FolderTrouble::Silent.words())
}

/// `folder_trouble` as the kind of trouble it is, for a page that must tell a folder that is gone from one that may be let in.
pub(super) fn folder_trouble_kind(path: &Path) -> Option<FolderTrouble> {
    asked_within(path, trouble_of, FolderTrouble::Silent)
}

/// What `ask` says of the folder, within the moment that a person's own press waits for a disk: the folder that has not answered by then is `silent`.
fn asked_within<T: std::marker::Send + 'static>(path: &Path, ask: impl FnOnce(&Path) -> Option<T> + std::marker::Send + 'static, silent: T) -> Option<T> {
    let asked = path.to_path_buf();
    crate::stuck_disk::within(path, crate::stuck_disk::PATIENCE_ASKED, move || ask(&asked)).unwrap_or(Some(silent))
}

fn trouble_of(path: &Path) -> Option<FolderTrouble> {
    match std::fs::metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(FolderTrouble::Gone),
        Err(error) => Some(refused_by(&error)),
        Ok(meta) if !meta.is_dir() => Some(FolderTrouble::NotAFolder),
        Ok(_) => std::fs::read_dir(path).err().map(|error| refused_by(&error)),
    }
}

/// A folder that is there and cannot be looked at: it is closed to this program (the person may open it) or it is not readable at all.
fn refused_by(error: &std::io::Error) -> FolderTrouble {
    if error.kind() == std::io::ErrorKind::PermissionDenied { FolderTrouble::Closed } else { FolderTrouble::Unreadable }
}
