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
