//! The words typed in the Sessions panel look through every project, as the one search does (the sessions of a project that is not in front were found there already): while words are typed
//! the sessions of every folder are read in the background, and the ones that the words find in other projects join the rows of the project in front, each saying which project it was in.
//! Nothing is read while nothing is typed, and the list of the project is what the panel is of the moment the words are taken back.

use super::*;

/// The sessions of every folder as they were last read for words that were typed: the project that the panel was of, and when.
pub(super) struct Wide {
    /// The number of the read, which the rows are kept by as `Earlier::id` is: a read that brought other sessions makes the rows again.
    pub(super) id: u64,
    pub(super) root: PathBuf,
    pub(super) list: Vec<sessions::Past>,
    pub(super) at: Instant,
}

/// The sessions of `wide` that the list of the project does not have (the same agent and the same id), and that are not at work in a pane: the ones of the other projects, which the
/// words are looked for in as well. The list of the project keeps its own order and these come after it; the list is sorted by time when the rows are made.
pub(super) fn beyond<'a>(own: &[sessions::Past], wide: &'a [sessions::Past], at_work: &[&str]) -> Vec<&'a sessions::Past> {
    wide.iter()
        .filter(|past| !past.id.is_empty() && !at_work.contains(&past.id.as_str()))
        .filter(|past| !own.iter().any(|one| one.product == past.product && one.id == past.id))
        .collect()
}

impl Workspace {
    /// Whether the words typed in the panel look through every project and not only the one in front: where the list is of this computer's folders. The list of All folders is of the projects'
    /// folders and what Cursio began until the rest of an agent is asked for (`sessions::scope`), so words look through the others' folders themselves. The list of another computer is of its
    /// project, and the past rows of the list of tabs have a block for each project of their own (`past_blocks`).
    pub(super) fn session_search_is_wide(&self, cx: &gpui_kit::App) -> bool {
        self.machine.is_none() && !self.sessions_are_rows() && !self.session_filter(cx).text.trim().is_empty()
    }

    /// What was read of every folder, while the words typed look through them and it was read for the project that the panel is of.
    pub(super) fn wide_sessions(&self, root: &Path, cx: &gpui_kit::App) -> Option<&Wide> {
        self.files.card.wide.as_ref().filter(|wide| wide.root == root).filter(|_| self.session_search_is_wide(cx))
    }

    /// Has the sessions of every folder read while words are typed that look through them, unless what was read is not older than `EARLIER_FOR`: out of the way of the window, and never two reads at
    /// once. What was read stays when the words are taken back, for the next time, and is not looked through then (`wide_sessions`). Not in a test, which puts the list there by hand.
    pub(super) fn card_read_wide(&mut self, root: &Path, cx: &mut Context<Self>) {
        if cfg!(test) || self.files.card.wide_reading.is_some() || !self.session_search_is_wide(cx) {
            return;
        }
        if self.files.card.wide.as_ref().is_some_and(|wide| wide.root == root && wide.at.elapsed() < EARLIER_FOR) {
            return;
        }
        let root = root.to_path_buf();
        self.files.card.wide_reading = Some(cx.spawn(async move |this, cx| {
            let asked = root.clone();
            let read = cx.background_executor().spawn(async move { earlier_in(None, &asked, true) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.wide_reading = None;
                // A read that fails leaves the list of the project as it is: it stands for a list of nothing until it is due again, and is not asked for at every frame.
                let list = read.map(|(list, _)| list).unwrap_or_default();
                let id = NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                this.files.card.wide = Some(Wide { id, root, list, at: Instant::now() });
                cx.notify();
            });
        }));
    }

    /// Whether a session was in no folder of the project of the list: the words that look through every project found it, and its row says which project it was in.
    pub(super) fn session_of_another(&self, cwd: &Path) -> bool {
        let kept = self.files.card.sessions_cache.borrow();
        kept.as_ref().is_some_and(|cached| cached.wide_id.is_some() && !cached.copy_names.holds(cwd))
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl Card {
    /// The sessions of every folder, set by hand as a read of the disk brings them: the words typed look through them.
    pub(super) fn set_test_wide(&mut self, root: PathBuf, list: Vec<sessions::Past>) {
        self.wide_reading = None;
        self.wide = Some(Wide { id: NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed), root, list, at: Instant::now() + Duration::from_secs(3600) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn past(product: sessions::Product, id: &str, cwd: &str) -> sessions::Past {
        sessions::Past {
            product,
            id: id.into(),
            title: format!("Session {id}"),
            cwd: PathBuf::from(cwd),
            at: UNIX_EPOCH + Duration::from_secs(1_000),
            file: None,
            named: false,
            archived: false,
        }
    }

    fn claude(id: &str, cwd: &str) -> sessions::Past {
        past(sessions::Product::Claude, id, cwd)
    }

    fn codex(id: &str, cwd: &str) -> sessions::Past {
        past(sessions::Product::Codex, id, cwd)
    }

    #[test]
    fn what_the_words_find_beyond_the_project_is_what_its_own_list_does_not_have() {
        let own = vec![claude("own-1", "/work/app"), claude("own-2", "/work/app")];
        let wide = vec![
            claude("own-1", "/work/app"),
            claude("api-1", "/work/api"),
            claude("api-2", "/work/api"),
            // Another agent's session that has the id of one of the project's is another session.
            codex("own-2", "/work/docs"),
            // A session that no id was read for cannot be told from another.
            claude("", "/work/api"),
        ];
        let rows = beyond(&own, &wide, &["api-2"]);
        let told: Vec<(&str, &str)> = rows.iter().map(|past| (past.id.as_str(), past.cwd.to_str().unwrap_or_default())).collect();
        assert_eq!(told, [("api-1", "/work/api"), ("own-2", "/work/docs")], "the one that is at work, the project's own and the one with no id are left out");
    }

    #[test]
    fn nothing_is_beyond_a_list_that_has_every_session_already() {
        let own = vec![claude("own-1", "/work/app"), codex("own-2", "/work/app")];
        assert!(beyond(&own, &own.clone(), &[]).is_empty());
        assert!(beyond(&own, &[], &[]).is_empty());
    }
}
