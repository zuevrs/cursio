use super::*;

pub(super) fn path_for(tie: &Of) -> PathBuf {
    crate::config::data_dir().join("assistant-review").join(format!("{}.json", tie.assistant.as_str()))
}

impl Preferences {
    pub(super) fn record(&mut self, at: &Anchor, book: &Book, now: u64, rows: &[Candidate]) {
        let count = rows.iter().filter(|row| row.due).count();
        self.scans.insert(at.project().as_str().to_owned(), (now, book.revision(), count));
    }

    pub(super) fn scan(&self, path: &Path, at: &Anchor, book: &Book, now: u64) -> Result<bool, ()> {
        if !matches!(book.found(), crate::assistant_memory::file::Found::Read | crate::assistant_memory::file::Found::Nothing) {
            return Ok(false);
        }
        if !self.pending(at.project().as_str(), now, book.revision()) {
            return Ok(false);
        }
        let mut next = self.clone();
        next.record(at, book, now, &candidates(book, at, self, now));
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
                let Ok(job) = this.update(cx, |workspace, _| {
                    (workspace.machine.is_none() && workspace.review.is_none()).then(|| {
                        (workspace.assistants.store.clone(), workspace.assistants.notes.memory.clone(), workspace.notes_now().max(0) as u64)
                    })
                }) else { break };
                if let Some((store, memory, now)) = job {
                    let updates = cx.background_executor().spawn(async move {
                        sweep(&store, &memory, now)
                    }).await;
                    if this.update(cx, |workspace, cx| {
                        if workspace.machine.is_some() || workspace.review.is_some() { return }
                        for (path, old, new) in updates {
                            if old.replace(&path, &new).is_ok() {
                                workspace.assistants.pages.borrow_mut().clear();
                                cx.notify();
                            }
                        }
                    }).is_err() { break }
                }
                cx.background_executor().timer(std::time::Duration::from_secs(60)).await;
            }
        }).detach();
    }

    pub(in crate::workspace) fn daily_review(&self, pane: PaneId, cx: &gpui_kit::App) {
        if self.machine.is_some() || self.review.is_some() { return }
        let Some(tie) = self.space_tie(pane, cx) else { return };
        let path = path_for(&tie);
        let Ok(prefs) = Preferences::read(&path) else { return };
        if !prefs.setting(tie.project.as_str()).0 { return }
        let owners = self.assistants_seen();
        let Some(owner) = owners.snapshot.get(&tie.assistant) else { return };
        if !owner.is_active() || owner.other.get("paused").is_some_and(|flag| flag.as_bool() != Some(false)) {
            return;
        }
        let Some((at, _, _)) = self.review_anchor(pane, &tie, cx) else { return };
        let book = self.assistants.notes.memory.inspect();
        if prefs.scan(&path, &at, &book, self.notes_now().max(0) as u64) != Ok(false) {
            self.assistants.pages.borrow_mut().clear();
        }
    }

    pub(in crate::workspace) fn review_front(&self, cx: &gpui_kit::App) {
        if let Some(tab) = self.tabs.get(self.active) {
            self.daily_review(tab.focused, cx);
        }
    }

    pub(in crate::workspace) fn review_badge(&self, tie: &Of, book: &Book) -> String {
        if self.machine.is_some() { return String::new() }
        let Ok(prefs) = Preferences::read(&path_for(tie)) else {
            return tr!("Review unavailable").to_string();
        };
        let project = tie.project.as_str();
        let now = self.notes_now().max(0) as u64;
        let daily = prefs.setting(project).0;
        let last = prefs.scans.get(project).map(|&(time, rev, _)| (time, rev));
        if prefs.pending(project, now, book.revision()) {
            return tr!("Review pending").to_string();
        }
        if daily || last.is_some_and(|(_, rev)| rev == book.revision()) {
            return prefs.summary(project, self.notes_now().max(0) as u64);
        }
        String::new()
    }
}

// One pass on restore and after each timer wake. No queued jobs survive a
// window. A competing settings write invalidates the entire pending commit.
fn sweep(store: &crate::assistants::store::Store, source: &crate::assistant_memory::store::Memory, now: u64)
    -> Vec<(PathBuf, Preferences, Preferences)>
{
    let snapshot = store.read();
    let memory = std::cell::OnceCell::new();
    let mut updates = Vec::new();
    for owner in snapshot.all() {
        if !owner.is_active() || owner.other.get("paused").is_some_and(|flag| flag.as_bool() != Some(false)) {
            continue;
        }
        let path = crate::config::data_dir().join("assistant-review").join(format!("{}.json", owner.id.as_str()));
        let Ok(prefs) = Preferences::read(&path) else { continue };
        let mut next = prefs.clone();
        for place in &owner.allowed {
            let project = place.project.as_str();
            if !prefs.setting(project).0 { continue }
            let Ok(at) = Anchor::check(&snapshot, &owner.id, &place.project) else { continue };
            let book = memory.get_or_init(|| source.inspect());
            if !matches!(book.found(), crate::assistant_memory::file::Found::Read | crate::assistant_memory::file::Found::Nothing) {
                return updates;
            }
            if prefs.pending(project, now, book.revision()) {
                next.record(&at, book, now, &candidates(book, &at, &prefs, now));
            }
        }
        if next != prefs && store.read().get(&owner.id).is_some_and(|fresh| fresh.revision == owner.revision) {
            updates.push((path, prefs, next));
        }
    }
    updates
}
