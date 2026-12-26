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
        if !self.daily || !matches!(book.found(), crate::assistant_memory::file::Found::Read | crate::assistant_memory::file::Found::Nothing) {
            return Ok(false);
        }
        let previous = self.scans.get(at.project().as_str()).map(|&(time, revision, _)| (time, revision));
        if !age::needs_scan(previous, now, book.revision()) {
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
    pub(in crate::workspace) fn daily_review(&self, pane: PaneId, cx: &gpui_kit::App) {
        if self.machine.is_some() || self.review.is_some() { return }
        let Some(tie) = self.space_tie(pane, cx) else { return };
        let path = path_for(&tie);
        let Ok(prefs) = Preferences::read(&path) else { return };
        if !prefs.daily { return }
        let owners = self.assistants_seen();
        let Some(owner) = owners.snapshot.get(&tie.assistant) else { return };
        if !owner.is_active() || owner.other.get("paused").is_some_and(|flag| flag.as_bool() != Some(false)) {
            return;
        }
        let Some((at, _, _)) = self.review_anchor(pane, &tie, cx) else { return };
        let book = self.assistants.notes.memory.read();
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
        if prefs.daily && prefs.scans.get(project).is_none_or(|&(_, rev, _)| rev != book.revision()) {
            return tr!("Review pending").to_string();
        }
        if prefs.daily || prefs.scans.contains_key(project) {
            return prefs.summary(project, self.notes_now().max(0) as u64);
        }
        String::new()
    }
}
