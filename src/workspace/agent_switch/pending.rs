use std::path::PathBuf;

/// Files created for a single selection. Until replacement succeeds the
/// background job owns them, including when its window disappears.
pub(super) struct BriefFiles {
    pub(super) whole: Option<PathBuf>,
    pub(super) delta: Option<PathBuf>,
}

impl BriefFiles {
    pub(super) fn new(whole: Option<PathBuf>, delta: Option<PathBuf>) -> Self {
        Self { whole, delta }
    }

    pub(super) fn commit(mut self) {
        self.whole = None;
        self.delta = None;
    }
}

impl Drop for BriefFiles {
    fn drop(&mut self) {
        for path in [self.whole.take(), self.delta.take()].into_iter().flatten() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Consume the selection before attempting replacement. A cancelled request
/// must not probe the folder or report errors over the next selection.
pub(super) fn may_install(selected: bool, folder_ready: impl FnOnce() -> bool) -> bool {
    selected && folder_ready()
}

/// The transcript and launch settings used by the background handoff. Consume
/// this check once, on the window thread, before installing a transport.
pub(super) struct Pending<S> {
    pub(super) source: S,
    pub(super) context: Vec<String>,
}

impl<S: PartialEq> Pending<S> {
    pub(super) fn accepts(self, source: S, current: impl FnOnce() -> Option<Vec<String>>) -> bool {
        self.source == source && current().is_some_and(|context| context == self.context)
    }
}

/// The first unsent composer message has a provisional transcript row.
/// Keep the original row indices for authorship and return visits.
pub(super) fn sent_history(rows: &[crate::chat::Item], early: Option<usize>) -> Vec<crate::chat::Item> {
    let mut items = rows.to_vec();
    if let Some(at) = early
        && let Some(crate::chat::Item::User { queued, .. }) = items.get_mut(at)
    {
        *queued = true;
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_cleans_only_the_uninstalled_trip_and_retry_keeps_its_files() {
        let dir = std::env::temp_dir().join(format!("switch-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir(&dir).unwrap();
        let create = |name| {
            let path = dir.join(name);
            std::fs::File::create_new(&path).unwrap();
            path
        };
        let interrupted = BriefFiles::new(Some(create("brief")), Some(create("delta")));
        let retry = BriefFiles::new(Some(create("retry")), None);
        drop(interrupted);
        assert!(!dir.join("brief").exists());
        assert!(!dir.join("delta").exists());
        retry.commit();
        std::fs::remove_file(dir.join("retry")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn late_reply_or_replaced_terminal_invalidates_even_an_idle_thread() {
        let start = || Pending { source: (7, 42, "alpha"), context: vec![] };
        for source in [(7, 43, "alpha"), (8, 42, "alpha"), (7, 42, "beta")] {
            assert!(!start().accepts(source, || panic!("the old selection no longer applies")));
        }
    }

    #[test]
    fn held_words_and_files_have_only_one_owner() {
        use crate::chat::Item;
        let rows = [Item::User { text: "draft".into(), queued: false, files: vec!["a.png".into()] }, Item::Said("late".into())];
        let history = sent_history(&rows, Some(0));
        assert!(matches!(&history[0], Item::User { queued: true, .. }));
        assert_eq!(history[1], rows[1]);
        assert_eq!(sent_history(&rows, None), rows);
    }

    #[test]
    fn changing_the_destination_requires_a_new_choice() {
        let start = || Pending { source: 1, context: vec!["beta".into(), "model1".into(), "account1".into()] };
        assert!(!start().accepts(1, || None));
        for change in ["alpha", "model2", "account2"].into_iter().enumerate() {
            let mut context = start().context;
            context[change.0] = change.1.into();
            assert!(!start().accepts(1, || Some(context)));
        }
        assert!(start().accepts(1, || Some(start().context)));
    }
}
