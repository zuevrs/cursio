//! The past sessions of the projects of the list that are not in front (his A1234b: a project that was not in front showed one tab and nothing else, and showed everything once it was
//! gone to). The list draws the same under the tabs of every project, so what the others show is read for them, out of the way of the window and one project at a time, from the same
//! files and from what the agents said the last time (`earlier_in`, `heard_in`: the reads of the project in front), and is believed for `GLIMPSE_FOR`. A project that has not been
//! read yet shows no session row, and never a wrong count.

use super::past_rows::PastBlock;
use super::session_rows::{Item, SessionsCache, arrange_with_sleep};
use super::*;

/// How long what was read of another project's sessions is believed: the rows of a project that is not in front change no faster than a person moves between projects.
const GLIMPSE_FOR: Duration = Duration::from_secs(300);

/// What was read of the past sessions of one project that is not in front, and the rows last made of it.
pub(super) struct Glimpse {
    /// Changes with every read: the rows made of an older one are made again.
    id: u64,
    at: Instant,
    list: Vec<sessions::Past>,
    /// The read stopped at its bound with more behind it (`session_rows::read_cap`): the block says so, as the project in front's does.
    cut: bool,
    /// The project as an agent may say where it was, and what the agents that keep no file said they had in it the last time.
    roots: Vec<PathBuf>,
    caches: Vec<asked::Cache>,
    /// The agents that were asked: one set up since is a reason to read again.
    of: Vec<String>,
    copy_names: std::rc::Rc<projects::CopyNames>,
    /// The rows as they were last made, and what they were made of.
    built: std::cell::RefCell<Option<SessionsCache>>,
}

/// The sessions of the project at `root` as the files and the agents' kept answers have them: the reads of the project in front, for another.
fn read_one(root: &Path, askers: &[asked::Asker]) -> (Vec<sessions::Past>, bool, Vec<PathBuf>, Vec<asked::Cache>) {
    let (list, cut) = earlier_in(None, root, false).unwrap_or_default();
    let (roots, caches) = heard_in(root, askers, None);
    (list, cut, roots, caches)
}

/// Which of `roots` is read next: the first that has not been read, or was read longer ago than `GLIMPSE_FOR` (`read_at` says when, for the ones that were).
fn due(roots: &[PathBuf], read_at: impl Fn(&Path) -> Option<Duration>) -> Option<&PathBuf> {
    roots.iter().find(|root| read_at(root).is_none_or(|ago| ago >= GLIMPSE_FOR))
}

impl Workspace {
    /// The projects that the list has tabs of and that are not in front, in the order of the tabs, other than the ones whose headings are folded (the list draws no session of those).
    /// A pinned tab is in no project's group.
    fn glimpse_roots(&self, front: Option<&Path>) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = Vec::new();
        for tab in self.tabs.iter().filter(|tab| !tab.pinned) {
            let Some(root) = self.tab_group(tab) else { continue };
            if Some(root) != front && !self.folded.contains(root) && !roots.iter().any(|seen| seen == root) {
                roots.push(root.to_path_buf());
            }
        }
        roots
    }

    /// Has the sessions of the other projects of the list read, out of the way of the window, one project at a time (`earlier_follow` calls it with every frame; it does something only when
    /// a reading is due). They are read as the project in front's are, by the files and by what the agents said the last time, and nobody is asked. A computer's list is of its own project
    /// alone, and a list of all folders has no project to read for.
    pub(super) fn glimpse_follow(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.session_all() || self.files.card.glimpsing.is_some() {
            return;
        }
        // A test names what a project has (`set_test_glimpse`) and reads nothing from the agents' folders of the machine it runs on.
        if cfg!(test) {
            return;
        }
        let roots = self.glimpse_roots(self.earlier_root().as_deref());
        // What was read of a project that has no tab in the list any more is let go.
        self.files.card.glimpses.retain(|root, _| roots.contains(root));
        let askers = self.card_askers();
        let of: Vec<String> = askers.iter().map(|asker| asker.name.clone()).collect();
        // What was read for other agents than the ones that are asked now is no read of this list.
        let read_for_these = |root: &Path| self.files.card.glimpses.get(root).filter(|glimpse| glimpse.of == of).map(|glimpse| glimpse.at.elapsed());
        let Some(root) = due(&roots, read_for_these).cloned() else { return };
        self.files.card.glimpsing = Some(cx.spawn(async move |this, cx| {
            let asked = root.clone();
            let (list, cut, roots, caches) = cx.background_executor().spawn(async move { read_one(&asked, &askers) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.glimpsing = None;
                let id = NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let copy_names = std::rc::Rc::new(projects::CopyNames::new(&root));
                this.files.card.glimpses.insert(root, Glimpse { id, at: Instant::now(), list, cut, roots, caches, of, copy_names, built: Default::default() });
                cx.notify();
            });
        }));
    }

    /// The rows of one project that is not in front, as the project in front's are made: what the files told of, and what the agents said they had that a file did not tell of, less
    /// the sessions that are at work in a pane of this window (they are the tabs), newest first.
    fn glimpse_rows(&self, glimpse: &Glimpse, at_work: &[String]) -> Vec<Seen> {
        let mut rows: Vec<Seen> = glimpse.list.iter().filter(|past| !at_work.contains(&past.id)).cloned().map(Seen::File).collect();
        let askers = self.card_askers();
        if !askers.is_empty() {
            let known: HashSet<&str> = glimpse.list.iter().map(|past| past.id.as_str()).collect();
            let caches: Vec<asked::Cache> = glimpse.caches.iter().filter(|cache| askers.iter().any(|asker| asker.name == cache.agent)).cloned().collect();
            for said in asked::shown(&caches, &glimpse.roots, &known, session_rows::READ_PROJECT).rows {
                if !at_work.contains(&said.id) {
                    rows.push(Seen::Said(said));
                }
            }
        }
        // Stable: a file and an agent that tie have the file first.
        rows.sort_by_key(|row| std::cmp::Reverse(row.when()));
        rows
    }

    /// What `glimpse` says of the project at `root` as the rows are made of it: kept while nothing it was made of changed (what was read, the agents asked, the sessions at work, the marks,
    /// the pull requests and the words of the filter), so that a frame that changed none of them makes nothing again.
    fn glimpse_cache(&self, root: &Path, glimpse: &Glimpse, cx: &gpui_kit::App) -> SessionsCache {
        let card = &self.files.card;
        let askers: Vec<String> = self.card_askers().into_iter().map(|asker| asker.name).collect();
        let mut at_work: Vec<String> = self.sessions_at_work(cx).into_iter().map(str::to_string).collect();
        at_work.extend(self.running_ids(root, cx));
        at_work.sort();
        let filter = self.session_filter(cx);
        let (marks_version, prs_version) = (card.marks_version, card.prs.version);
        if let Some(built) = glimpse.built.borrow().as_ref()
            && built.earlier_id == glimpse.id
            && built.askers == askers
            && built.at_work == at_work
            && built.marks_version == marks_version
            && built.prs_version == prs_version
            && built.filter == filter
        {
            return built.clone();
        }
        let rows = std::rc::Rc::new(self.glimpse_rows(glimpse, &at_work));
        let items: std::rc::Rc<Vec<Item>> = std::rc::Rc::new(rows.iter().map(Item::of).map(|item| Item { pr: self.session_pr(&item.cwd), ..item }).collect());
        let home = crate::procinfo::home();
        let sleeping = self.sleeps_of(&rows, &items);
        let arranged = std::rc::Rc::new(arrange_with_sleep(&items, &card.marks, &card.notes, self.machine.as_deref(), &filter, home.as_deref(), &sleeping));
        let next = SessionsCache {
            root: root.to_path_buf(),
            all_folders: false,
            earlier_id: glimpse.id,
            wide_id: None,
            heard_id: None,
            askers,
            at_work,
            marks_version,
            prs_version,
            filter,
            rows,
            items,
            arranged,
            chips: Vec::new(),
            shown_chips: Vec::new(),
            copy_names: glimpse.copy_names.clone(),
        };
        *glimpse.built.borrow_mut() = Some(next.clone());
        next
    }

    /// The past sessions of the project at `root`, which is not in front, as this frame has them: none while they have not been read, or while the project has no row to list.
    pub(super) fn glimpse_block(&self, root: &Path, first_ix: usize, cx: &gpui_kit::App) -> Option<PastBlock> {
        let glimpse = self.files.card.glimpses.get(root)?;
        let cached = self.glimpse_cache(root, glimpse, cx);
        let cut = glimpse.cut.then(|| session_rows::read_cap(false));
        self.past_block_from(root, cached, cut, Vec::new(), false, first_ix)
    }
}

impl Card {
    /// What a test says a project that is not in front has of sessions, as a read of it would have told (`glimpse_follow` reads none while tests run).
    #[cfg(test)]
    pub(super) fn set_test_glimpse(&mut self, root: &Path, list: Vec<sessions::Past>) {
        let id = NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let glimpse = Glimpse {
            id,
            at: Instant::now(),
            list,
            cut: false,
            roots: vec![root.to_path_buf()],
            caches: Vec::new(),
            of: Vec::new(),
            copy_names: std::rc::Rc::new(projects::CopyNames::new(root)),
            built: Default::default(),
        };
        self.glimpses.insert(root.to_path_buf(), glimpse);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_project_to_read_is_the_first_that_was_never_read_or_was_read_long_ago() {
        let roots: Vec<PathBuf> = ["/p/a", "/p/b", "/p/c"].iter().map(PathBuf::from).collect();
        let long_ago = GLIMPSE_FOR + Duration::from_secs(1);
        let fresh = Duration::from_secs(5);
        let read = |known: &[(&str, Duration)]| {
            let known: Vec<(PathBuf, Duration)> = known.iter().map(|(root, ago)| (PathBuf::from(root), *ago)).collect();
            move |root: &Path| known.iter().find(|(one, _)| one == root).map(|(_, ago)| *ago)
        };
        assert_eq!(due(&roots, read(&[])), Some(&roots[0]), "nothing read: the first");
        assert_eq!(due(&roots, read(&[("/p/a", fresh)])), Some(&roots[1]), "what was read a moment ago is believed, the next is read");
        assert_eq!(due(&roots, read(&[("/p/a", fresh), ("/p/b", long_ago)])), Some(&roots[1]), "what was read long ago is read again before the one never read after it");
        assert_eq!(due(&roots, read(&[("/p/a", fresh), ("/p/b", fresh), ("/p/c", fresh)])), None, "all believed: nothing is read");
    }
}
