use super::*;

pub(super) fn path_for(tie: &Of) -> PathBuf {
    maintenance::path_of(&tie.assistant)
}

// Book revisions include deliveries and other assistants. The saved version
// is only a cache key. Authorisation always uses the complete, current record.
pub(super) fn version<'a>(rows: impl IntoIterator<Item = &'a Decision>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut stamp = std::collections::hash_map::DefaultHasher::new();
    for one in rows.into_iter().filter(|one| one.is_accepted() || offered(one)) {
        (one.is_accepted(), one.id.as_str(), one.revision, one.made, one.changed, one.required, pinned(one), &one.text).hash(&mut stamp);
        crate::assistant_memory::book::review_policy::marked(one).hash(&mut stamp);
        crate::assistant_memory::book::review_policy::reviewed_at(one, u64::MAX).hash(&mut stamp);
        match &one.reach {
            Reach::Project => None,
            Reach::Agent { agent } => Some(agent),
        }.hash(&mut stamp);
    }
    stamp.finish()
}

impl Preferences {
    pub(super) fn asleep(&self, one: &Decision, now: u64) -> bool {
        later::sleeping(&self.delays, one.project.as_str(), &receipt(one), one.made, now)
    }

    pub(super) fn defer(&self, path: &Path, one: &Decision, now: u64) -> Result<(), ()> {
        let project = one.project.as_str();
        let mut next = self.clone();
        next.delays.entry(project.to_owned()).or_default().insert(receipt(one), (one.made, now));
        next.scans.remove(project);
        self.replace(path, &next)
    }

    pub(super) fn record(&mut self, at: &Anchor, book: &Book, now: u64, rows: &[Candidate]) {
        later::collect(&mut self.delays, at.project().as_str(), now);
        let count = rows.iter().filter(|row| row.due).count() + book.of(at.assistant(), at.project())
            .filter(|one| offered(one) && !self.asleep(one, now)).count();
        self.scans.insert(at.project().as_str().to_owned(), (now, version(book.of(at.assistant(), at.project())), count));
    }

    pub(super) fn scan(&self, path: &Path, at: &Anchor, book: &Book, now: u64) -> Result<bool, ()> {
        let owner = at.assistant().as_str();
        let Some(period) = crate::assistants::holder::Activation::read(owner) else { return Ok(false) };
        if !readable(book) {
            return Ok(false);
        }
        if !self.pending(at.project().as_str(), now, version(book.of(at.assistant(), at.project()))) {
            return Ok(false);
        }
        let mut next = self.clone();
        next.record(at, book, now, &candidates(book, at, self, now));
        if !period.holds(owner) {
            return Ok(false);
        }
        self.replace(path, &next)?;
        Ok(true)
    }

    pub(super) fn summary(&self, project: &str, now: u64) -> String {
        let Some(&(time, _, count)) = self.scans.get(project) else {
            return tr!("No review yet").to_string();
        };
        let when = crate::elapsed::ago(now.saturating_sub(time));
        tr_f!("Last review {when} · To review {count}", when = when, count = count)
    }
}

impl Workspace {
    pub(in crate::workspace) fn start_reviews(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |workspace, cx| workspace.catch_up_reviews(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(std::time::Duration::from_secs(60)).await;
            }
        }).detach();
    }

    pub(in crate::workspace) fn catch_up_reviews(&self, cx: &mut Context<Self>) {
        if self.machine.is_some() { return }
        let Some(turn) = sweep::Turn::begin() else { return };
        let store = self.assistants.store.clone();
        let memory = self.assistants.notes.memory.clone();
        let now = self.notes_now().max(0) as u64;
        cx.spawn(async move |this, cx| {
            let stamps = (store.stamp(), memory.stamp());
            let updates = cx.background_executor().spawn(async move {
                sweep::sweep(&store, &memory, now)
            }).await;
            let _ = this.update(cx, |workspace, cx| {
                if workspace.machine.is_some() { return }
                let awake = workspace.notes_now().max(0) as u64;
                if awake < now || awake - now >= 60 {
                    drop(turn);
                    workspace.catch_up_reviews(cx);
                    return;
                }
                if stamps != (workspace.assistants.store.stamp(), workspace.assistants.notes.memory.stamp()) {
                    return;
                }
                for (path, old, mut new, owner) in updates {
                    // Switching availability does not change either store stamp.
                    if !crate::assistant_availability::current(owner.as_str(), now) {
                        continue;
                    }
                    // A preview owns its schedule until closed. Other Projects
                    // can catch up even when this assistant's card is open.
                    let open = workspace.review.as_mut().filter(|card| card.path == path);
                    if let Some(card) = open.as_ref() {
                        new.preserve_scan(&old, card.tie.project.as_str());
                    }
                    if new != old && old.replace(&path, &new).is_ok() {
                        if let Some(card) = open.filter(|card| card.prefs == old) {
                            card.prefs = new;
                        }
                        workspace.assistants.pages.borrow_mut().clear();
                        cx.notify();
                    }
                }
            });
        }).detach();
    }

    pub(in crate::workspace) fn daily_review(&self, pane: PaneId, cx: &gpui_kit::App) {
        if self.machine.is_some() || self.review.is_some() { return }
        let Some(tie) = self.space_tie(pane, cx) else { return };
        self.assistants.pages.borrow_mut().clear();
        let Some(_turn) = sweep::Turn::begin() else { return };
        let path = path_for(&tie);
        let Ok(prefs) = Preferences::read(&path) else { return };
        if !prefs.setting(tie.project.as_str()).0 { return }
        let owners = self.assistants_seen();
        let Some(owner) = owners.snapshot.get(&tie.assistant) else { return };
        if !owner.allows_background() {
            return;
        }
        let Some((at, _, _)) = self.review_anchor(pane, &tie, cx) else { return };
        let book = self.assistants.notes.memory.inspect();
        // The badge reads the fresh settings on the next page build.
        let _ = prefs.scan(&path, &at, &book, self.notes_now().max(0) as u64);
    }

    pub(in crate::workspace) fn review_front(&self, cx: &gpui_kit::App) {
        if let Some(tab) = self.tabs.get(self.active) {
            self.daily_review(tab.focused, cx);
        }
    }

    pub(in crate::workspace) fn review_badge(&self, tie: &Of, book: &Book) -> (String, Option<String>) {
        if self.machine.is_some() { return (String::new(), None) }
        let Ok(mut prefs) = Preferences::read(&path_for(tie)) else {
            return (tr!("Review unavailable").to_string(), None);
        };
        let project = tie.project.as_str();
        let now = self.notes_now().max(0) as u64;
        let snapshot = self.assistants.store.inspect();
        let Some(owner) = snapshot.get(&tie.assistant) else { return (String::new(), None) };
        if !owner.allows_background() {
            return (String::new(), None);
        }
        let Ok(at) = Anchor::check(&snapshot, &tie.assistant, &tie.project) else {
            return (String::new(), None);
        };
        if !readable(book) {
            return (tr!("Review unavailable").to_string(), None);
        }
        let current = version(book.of(at.assistant(), at.project()));
        let last = prefs.scans.get(project).map(|&(time, rev, _)| (time, rev));
        if prefs.pending(project, now, current) {
            return (tr!("Review pending").to_string(), None);
        }
        if last.is_some_and(|(_, rev)| rev == current) {
            // An age threshold can pass before the next scheduled check.
            // Refresh the visible total and hint together, without advancing
            // the saved schedule or running a disabled check.
            let preview = if prefs.setting(project).0 {
                let rows = candidates(book, &at, &prefs, now);
                let mut offers = book.of(at.assistant(), at.project()).filter(|one| offered(one) && !prefs.asleep(one, now))
                    .collect::<Vec<_>>();
                offers.sort_by_key(|one| (!prefs.stale_offer(one, now), one.changed.max(one.made)));
                let mut offers = offers.into_iter();
                let offer = offers.next();
                let mut due = rows.iter().filter(|row| row.due);
                let first = due.next();
                let count = usize::from(first.is_some()) + due.count() + usize::from(offer.is_some()) + offers.count();
                if let Some(scan) = prefs.scans.get_mut(project) {
                    scan.2 = count;
                }
                first.map(|row| format!("{} · {}", view::reason(row), row.note.text))
                    .or_else(|| offer.map(|one| format!("{} · {}", if prefs.stale_offer(one, now) { tr!("Stale proposal") } else { tr!("Proposal") }, one.text)))
            } else { None };
            return (prefs.summary(project, now), preview);
        }
        (String::new(), None)
    }
}
