//! Mirror the foremost ACP card into the task record. The card remains the sole
//! place that owns the pending request and knows how to submit its answer.

use crate::assistant_tasks::record::AskKind;
use crate::chat::{Ask, AskKind as Card};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pending {
    pub request: String,
    pub words: String,
    pub kind: AskKind,
}

impl Pending {
    fn from_card(ask: &Ask) -> Self {
        let private = ask.shape.secret || ask.shape.sign_in;
        let kind = match ask.what {
            Card::Question if !private => AskKind::Question,
            Card::Question | Card::Plan | Card::Permission => AskKind::Access,
        };
        Self {
            request: ask.id.to_string(),
            words: if private { String::new() } else { crate::report::redact(&ask.title) },
            kind,
        }
    }
}

/// A missing snapshot after reattachment is different from an observed empty
/// card. Only advance the observation after the task file accepted the change.
#[derive(Clone, Debug, Default)]
pub(super) struct Watch {
    saved: Option<Option<Pending>>,
    writing: bool,
}

impl Watch {
    pub fn writing(&self) -> bool {
        self.writing
    }

    pub fn started() -> Self {
        Self { saved: Some(None), writing: false }
    }

    pub fn observe(&mut self, card: Option<&Ask>, ready: bool) -> Option<Option<Pending>> {
        if self.writing || (card.is_none_or(|ask| ask.shape.later) && !ready) {
            return None;
        }
        let current = card.filter(|ask| !ask.shape.later).map(Pending::from_card);
        if self.saved.as_ref() == Some(&current) {
            return None;
        }
        self.writing = true;
        Some(current)
    }

    pub fn complete(&mut self, current: Option<Pending>, written: bool) {
        self.writing = false;
        // A failed replace can leave the outcome unknown. Reconcile even
        // when the next frame happens to match the older snapshot.
        self.saved = written.then_some(current);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: u64, what: Card) -> Ask {
        Ask { id, what, title: format!("Choose {id}"), details: vec![], offers: vec![], shape: Default::default(), answer: None }
    }

    #[test]
    fn a_reused_number_cannot_turn_an_approval_into_a_text_route() {
        let mut watch = Watch::started();
        let mut ask = card(37, Card::Question);
        let first = watch.observe(Some(&ask), false).unwrap();
        assert_eq!(first.as_ref().unwrap().kind, AskKind::Question);
        watch.complete(first, true);
        ask.what = Card::Permission;
        let access = watch.observe(Some(&ask), false).unwrap().unwrap();
        assert_eq!(access.kind, AskKind::Access);
        watch.complete(Some(access), true);
        assert!(watch.observe(None, false).is_none());
        assert_eq!(watch.observe(None, true), Some(None));
        watch.complete(None, true);
        assert!(watch.observe(Some(&ask), true).is_some());
    }

    #[test]
    fn private_and_deferred_cards_do_not_publish_their_words() {
        let mut ask = card(84, Card::Question);
        ask.shape.secret = true;
        let private = Pending::from_card(&ask);
        assert!(private.words.is_empty());
        assert_eq!(private.kind, AskKind::Access);
        ask.shape.later = true;
        assert!(Watch::started().observe(Some(&ask), true).is_none());
    }

    #[test]
    fn reopening_and_retry_do_not_consume_a_card_before_commit() {
        let mut watch = Watch::default();
        assert_eq!(watch.observe(None, false), None);
        assert_eq!(watch.observe(None, true), Some(None));
        assert_eq!(watch.observe(None, true), None);
        watch.complete(None, false);
        assert_eq!(watch.observe(None, true), Some(None));
        watch.complete(None, true);
        assert_eq!(watch.observe(None, true), None);
    }

    #[test]
    fn cancellation_during_an_uncertain_write_rechecks_the_book() {
        let mut watch = Watch::started();
        let card = card(811, Card::Plan);
        let write = watch.observe(Some(&card), true).unwrap();
        assert!(watch.writing());
        assert_eq!(watch.observe(None, true), None);
        watch.complete(write, false);
        assert_eq!(watch.observe(None, true), Some(None));
    }
}

#[cfg(feature = "gui")]
use super::{PaneId, Workspace};

#[cfg(feature = "gui")]
impl Workspace {
    pub(super) fn question_parent(
        &self,
        task: &crate::assistant_tasks::record::Operation,
        people: &crate::assistants::snapshot::Snapshot,
        cx: &gpui_kit::App,
    ) -> Option<PaneId> {
        let parent = self.delegate_parent_from(&task.caller, people, cx)?;
        let (owner, binding) = people.sole_holder_of(&task.caller.thread)?;
        (owner.id == task.owner && binding.project == task.project && binding.who.account == task.account).then_some(parent)
    }

    /// The session tree outlives a binding. Recheck a press against the
    /// records even when the roster was drawn only a moment ago.
    pub(in crate::workspace) fn family_route(&self, parent: PaneId, child: PaneId, press: bool, cx: &gpui_kit::App) -> bool {
        if !self.is_a_task_thread(child) {
            return true;
        }
        if press {
            let Some(terminal) = self.panes.get(&child).map(|pane| pane.terminal.read(cx)) else { return false };
            let Some((session, agent)) = terminal.session().zip(Self::assistant_provider(terminal)) else { return false };
            let tasks = self.delegate.stores.tasks.read();
            let Some(task) = tasks.child_of_thread("", agent, session) else { return false };
            return self.delegate_pane_of(session, agent, cx) == Some(child)
                && self.question_parent(task, &self.delegate.stores.people.read(), cx) == Some(parent);
        }
        let _ = self.delegation_of(parent, cx);
        self.delegate.seen.borrow().families.get(&child) == Some(&parent)
    }
}
