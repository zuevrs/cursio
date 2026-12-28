//! Mirror live ACP cards into the task record. The card remains the sole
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

    #[cfg(any(test, feature = "gui"))]
    fn recorded(&self, asks: &[crate::assistant_tasks::record::Asked]) -> bool {
        use crate::assistant_tasks::{ask::Question, record::AskState};

        let card = Question { request: &self.request, text: &self.words, kind: self.kind, until: None };
        asks.iter().any(|ask| ask.state == AskState::Open && card.matches(ask))
    }
}

/// A missing snapshot after reattachment is different from an observed empty
/// card. Only advance the observation after the task file accepted the change.
#[derive(Clone, Debug, Default)]
pub(super) struct Watch {
    saved: Option<Vec<Pending>>,
    writing: bool,
    replaying: bool,
}

impl Watch {
    /// Replaying a quiet transcript proves neither receipt nor withdrawal.
    /// Wait for a live card or progress in the resumed turn.
    pub fn reattached(waiting: bool) -> Self {
        Self { replaying: waiting, ..Self::default() }
    }

    /// The dock shows the last unanswered row. Earlier cards can still be
    /// waiting behind it. Cache the bounded set until the transcript changes.
    #[cfg(feature = "gui")]
    pub fn capture(&mut self, log: &crate::chat::ChatLog, progressed: bool) -> Option<Vec<Pending>> {
        if self.writing {
            return None;
        }
        let cards = if log.asked().is_some() {
            log.items.memo("delegate-pending-cards", |rows| Self::pending(rows.iter().rev().filter_map(|row| match row {
                crate::chat::Item::Ask(ask) => Some(ask.as_ref()),
                _ => None,
            })))
        } else {
            Vec::new()
        };
        self.snapshot(cards, !log.over && (log.ready || log.working.is_some()), progressed)
    }

    fn pending<'a>(front_first: impl Iterator<Item = &'a Ask>) -> Vec<Pending> {
        // Providers can reuse an id after reconnect. An older transcript
        // row cannot shadow the newest card, even if that card just closed.
        let mut seen = std::collections::HashSet::new();
        front_first.filter(|ask| seen.insert(ask.id) && ask.answer.is_none() && !ask.shape.later)
            .take(crate::assistant_tasks::ask::MOST_ASKS)
            .map(Pending::from_card)
            .collect()
    }

    fn snapshot(&mut self, current: Vec<Pending>, ready: bool, progressed: bool) -> Option<Vec<Pending>> {
        if self.replaying && !progressed && current.is_empty() {
            return None;
        }
        self.replaying = false;
        if self.writing || (current.is_empty() && !ready) || self.saved.as_ref() == Some(&current) {
            return None;
        }
        self.writing = true;
        Some(current)
    }

    pub fn writing(&self) -> bool {
        self.writing
    }

    pub fn started() -> Self {
        Self { saved: Some(Vec::new()), ..Self::default() }
    }

    pub fn complete(&mut self, current: Vec<Pending>, written: bool) {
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
    fn closing_the_visible_card_reveals_the_previous_one_even_after_a_failed_write() {
        let earlier = card(257, Card::Question);
        let mut active = card(72, Card::Permission);
        let mut watch = Watch::started();
        let both = Watch::pending([&active, &earlier].into_iter());
        let writing = watch.snapshot(both, true, true).unwrap();
        assert_eq!(writing[0].kind, AskKind::Access);
        assert_eq!(writing[1].kind, AskKind::Question);
        active.answer = Some(crate::chat::Answer { label: None, ok: false });
        let remaining = Watch::pending([&active, &earlier].into_iter());
        assert!(watch.snapshot(remaining.clone(), true, true).is_none());
        watch.complete(writing, false);
        assert_eq!(watch.snapshot(remaining.clone(), true, true), Some(vec![Pending::from_card(&earlier)]));
        watch.complete(remaining.clone(), true);
        assert!(watch.snapshot(remaining, true, true).is_none());
    }

    #[test]
    fn a_reused_number_cannot_turn_an_approval_into_a_text_route() {
        let mut watch = Watch::started();
        let mut ask = card(37, Card::Question);
        let first = watch.snapshot(Watch::pending([&ask].into_iter()), false, true).unwrap();
        assert_eq!(first[0].kind, AskKind::Question);
        watch.complete(first, true);
        ask.what = Card::Permission;
        let access = watch.snapshot(Watch::pending([&ask].into_iter()), false, true).unwrap();
        assert_eq!(access[0].kind, AskKind::Access);
        watch.complete(access, true);
        assert!(watch.snapshot(vec![], false, true).is_none());
        assert_eq!(watch.snapshot(vec![], true, true), Some(vec![]));
        watch.complete(vec![], true);
        assert!(watch.snapshot(Watch::pending([&ask].into_iter()), true, true).is_some());
    }

    #[test]
    fn a_live_replacement_waits_for_its_own_record_and_loses_it_on_cancellation() {
        use crate::assistant_tasks::record::{AskState, Asked};
        let mut card = card(711, Card::Question);
        let pending = Pending::from_card(&card);
        let mut row = Asked {
            request: pending.request.clone(), seq: 2, text: pending.words.clone(), at: 6,
            until: None, state: AskState::Open, kind: pending.kind,
        };
        let matches = |live: &Ask, saved: &Asked| Pending::from_card(live).recorded(std::slice::from_ref(saved));
        assert!(matches(&card, &row));
        card.what = Card::Permission;
        assert!(!matches(&card, &row));
        row.kind = AskKind::Access;
        assert!(matches(&card, &row));
        card.title.push_str(" (revised)");
        assert!(!matches(&card, &row));
        row.text = Pending::from_card(&card).words;
        row.state = AskState::Withdrawn { at: 8 };
        assert!(!matches(&card, &row));
    }

    #[test]
    fn replay_cannot_resurrect_an_older_text_route_under_a_reused_permission_number() {
        let old = card(943, Card::Question);
        let mut next = card(old.id, Card::Permission);
        let other = card(127, Card::Question);
        let read = |latest: &Ask| Watch::pending([latest, &other, &old].into_iter());
        let mut watch = Watch::reattached(true);
        let queue = read(&next);
        assert_eq!(queue, vec![Pending::from_card(&next), Pending::from_card(&other)]);
        let first = watch.snapshot(queue.clone(), true, false).unwrap();
        watch.complete(first, false);
        assert_eq!(watch.snapshot(read(&next), true, false), Some(queue.clone()));
        watch.complete(queue, true);
        next.answer = Some(crate::chat::Answer { label: None, ok: false });
        assert_eq!(watch.snapshot(read(&next), true, true), Some(vec![Pending::from_card(&other)]));
    }

    #[test]
    fn private_and_deferred_cards_do_not_publish_their_words() {
        let mut ask = card(84, Card::Question);
        ask.shape.secret = true;
        let private = Pending::from_card(&ask);
        assert!(private.words.is_empty());
        assert_eq!(private.kind, AskKind::Access);
        ask.shape.later = true;
        assert!(Watch::started().snapshot(Watch::pending([&ask].into_iter()), true, true).is_none());
    }

    #[test]
    fn reopening_and_retry_do_not_consume_a_card_before_commit() {
        let mut watch = Watch::default();
        assert_eq!(watch.snapshot(vec![], false, true), None);
        assert_eq!(watch.snapshot(vec![], true, true), Some(vec![]));
        assert_eq!(watch.snapshot(vec![], true, true), None);
        watch.complete(vec![], false);
        assert_eq!(watch.snapshot(vec![], true, true), Some(vec![]));
        watch.complete(vec![], true);
        assert_eq!(watch.snapshot(vec![], true, true), None);
    }

    #[test]
    fn idle_replay_cannot_retire_a_question_before_the_worker_returns() {
        let prompt = card(613, Card::Question);
        let mut before = Watch::started();
        let held = before.snapshot(Watch::pending([&prompt].into_iter()), true, true).unwrap();
        before.complete(held.clone(), true);

        let mut restart = Watch::reattached(true);
        assert!(restart.snapshot(vec![], true, false).is_none());
        assert_eq!(restart.snapshot(Watch::pending([&prompt].into_iter()), true, false), Some(held.clone()));
        restart.complete(held, true);
        assert!(restart.snapshot(Watch::pending([&prompt].into_iter()), true, true).is_none());
        assert_eq!(restart.snapshot(vec![], true, true), Some(vec![]));
        restart.complete(vec![], true);
        assert!(restart.snapshot(vec![], true, true).is_none());

        // The reply landed before the crash but the book still held the card.
        let mut after = Watch::reattached(true);
        assert_eq!(after.snapshot(vec![], true, true), Some(vec![]));
        after.complete(vec![], true);
        assert!(after.snapshot(vec![], true, true).is_none());
    }

    #[test]
    fn cancellation_during_an_uncertain_write_rechecks_the_book() {
        let mut watch = Watch::started();
        let card = card(811, Card::Plan);
        let write = watch.snapshot(Watch::pending([&card].into_iter()), true, true).unwrap();
        assert!(watch.writing());
        assert_eq!(watch.snapshot(vec![], true, true), None);
        watch.complete(write, false);
        assert_eq!(watch.snapshot(vec![], true, true), Some(vec![]));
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
        // Replay can leave two panes with the same native id. Use the same
        // live project and unique caller checks as delivery and follow-up.
        let (owner, binding) = people.sole_holder_of(&task.caller.thread)?;
        if !crate::assistant_tasks::recover::supervised_by(task, &owner.id, binding) {
            return None;
        }
        self.task_recipient(people, task, cx)
    }

    /// The session tree outlives a binding. Recheck a press against the
    /// records even when the roster was drawn only a moment ago.
    pub(in crate::workspace) fn family_route(&self, parent: PaneId, child: PaneId, press: bool, cx: &gpui_kit::App) -> bool {
        if !self.is_a_task_thread(child) {
            return true;
        }
        if press {
            return self.family_target(parent, child, true, cx);
        }
        let _ = self.delegation_of(parent, cx);
        self.delegate.seen.borrow().families.get(&child) == Some(&parent)
    }

    // Stopping still requires the original family, but remains available
    // after the grant to continue has been revoked.
    pub(super) fn family_target(&self, parent: PaneId, child: PaneId, opening: bool, cx: &gpui_kit::App) -> bool {
        let Some(terminal) = self.panes.get(&child).map(|pane| pane.terminal.read(cx)) else { return false };
        let Some((session, agent)) = terminal.session().zip(Self::assistant_provider(terminal)) else { return false };
        let tasks = self.delegate.stores.tasks.read();
        let Some(task) = tasks.child_of_thread("", agent, session) else { return false };
        // The live dock can change ahead of the background write. A
        // click in that interval must not inherit the previous grant.
        let waiting = terminal.chat().is_some_and(|log| log.asked().is_some());
        if opening && waiting && task.phase != super::Phase::NeedsAnswer {
            return false;
        }
        self.delegate_pane_of(session, agent, cx) == Some(child)
            && self.task_worker_session(task) == Some(session)
            && self.delegate_may_read(&task.id)
            && (task.phase != super::Phase::NeedsAnswer || (self.question_worker(task, child, opening, cx)
                && (!opening || self.question_folder(task).is_some())))
            && self.question_parent(task, &self.delegate.stores.people.read(), cx) == Some(parent)
    }
}

/// An explicit model must still be the one serving this card. An agent
/// default is resolved inside the session, without a caller-side override.
fn same_worker(expected: (&str, &str, Option<&str>), live: (&str, &str, Option<&str>)) -> bool {
    let (agent, session, model) = expected;
    !agent.is_empty() && !session.is_empty() && agent == live.0 && session == live.1
        && model.is_none_or(|id| !id.is_empty() && live.2 == Some(id))
}

#[cfg(test)]
mod route_tests {
    use super::same_worker;

    #[test]
    fn only_the_recorded_worker_can_continue_the_pending_request() {
        let job = ("compute", "east-45", Some("tools/long"));
        assert!(same_worker(job, job));
        for other in [
            ("speech", "east-45", Some("tools/long")),
            ("compute", "east-54", Some("tools/long")),
            ("compute", "east-45", Some("short")),
            ("compute", "east-45", None),
        ] {
            assert!(!same_worker(job, other));
        }
        let default = ("compute", "east-45", None);
        assert!(same_worker(default, job));
        assert!(!same_worker(default, ("speech", "east-45", None)));
    }
}

/// Resume uses the same confinement and model selection as the approved start.
#[cfg(feature = "gui")]
pub(super) fn worker_line(agent: &str, model: Option<&str>, access: super::Access, line: String) -> Result<String, String> {
    use super::{Access, Cards};
    let card = crate::vendors::by_key(agent).ok_or_else(|| tr_f!("{agent} is not an agent that Cursio knows", agent = agent))?;
    let mode = Cards::mode_for(agent, access)?.id;
    let start = crate::agents::StartLine::Thread(line);
    let line = match crate::profiles::line_with(start, card, model, None, Some(mode)) {
        // Keep the exact mode on the line for the power check. Only a task that was approved for editing may use the adapter's other preset id.
        Ok((line, true)) if access == Access::Edit && card.spec().acp_quirks.task_edit_alias(mode).is_some() => {
            line.replacen(" -- ", " --task-edit -- ", 1)
        }
        Ok((line, _)) => line,
        Err(why) => return Err(why),
    };
    Ok(line)
}

#[cfg(feature = "gui")]
impl Workspace {
    pub(super) fn question_worker(&self, task: &crate::assistant_tasks::record::Operation, pane: PaneId, opening: bool, cx: &gpui_kit::App) -> bool {
        let Some(child) = &task.child else { return false };
        let Some(terminal) = self.panes.get(&pane).map(|pane| pane.terminal.read(cx)) else { return false };
        let Some((agent, session)) = Self::assistant_provider(terminal).zip(terminal.session()) else { return false };
        let Some(log) = terminal.chat() else { return false };
        let model = super::super::assistant_toolbox::worker::reported_model(terminal);
        let target = (task.executor.agent.as_str(), child.native.as_str(), task.executor.model.as_deref());
        same_worker(target, (agent, session, model)) && !log.over
            && (!opening || log.asked().is_none_or(|ask| Pending::from_card(ask).recorded(&task.asks)))
            && terminal.assistant_worker.as_ref().is_none_or(|id| id == &task.id)
            && log.folder().is_some_and(|cwd| super::super::assistant_toolbox::worker::location(task, &cwd))
    }

    // The family row and the task page can both reveal an approval.
    // A live pane is not proof that the original grant still applies.
    fn question_folder(&self, task: &crate::assistant_tasks::record::Operation) -> Option<std::path::PathBuf> {
        use crate::assistant_grants::authority::Covering;
        use super::{Cards, Dispatcher, Idle};

        self.recheck_executor(&task.owner, &task.executor).ok()?;
        let stores = &self.delegate.stores;
        let cover = Covering { grants: &stores.grants, people: &stores.people };
        let dispatcher = Dispatcher::new(&stores.tasks, &stores.people, &Idle, &Idle, &self.delegate.run).granting(&cover).metered(&Idle);
        let folder = dispatcher.question_folder(task, &self.delegate_where(&task.owner).here()).ok()?;
        let grants = stores.grants.read();
        let grant = grants.grant_for(&task.id).ok()?;
        if crate::assistant_grants::guard::bound(grant, task, &stores.people.read(), &Cards).is_err() {
            return None;
        }
        if !super::super::assistant_toolbox::worker::current(task, &stores.people.read()) {
            return None;
        }
        Some(folder)
    }

    /// Only the live ACP request accepts input. A restored title never
    /// becomes a prompt or an approval, even when the provider reuses ids.
    pub(in crate::workspace) fn open_task_question(
        &mut self,
        parent: PaneId,
        task: &crate::assistant_tasks::record::Operation,
        helper: Option<PaneId>,
        window: &mut super::Window,
        cx: &mut super::Context<Self>,
    ) -> bool {
        if self.question_parent(task, &self.delegate.stores.people.read(), cx) != Some(parent) {
            return false;
        }
        let Some(folder) = self.question_folder(task) else { return false };
        if let Some(helper) = helper {
            if self.assistant_task_destination(task, false, cx) != Some(helper) || !self.question_worker(task, helper, true, cx) {
                return false;
            }
            let terminal = &self.panes[&helper].terminal;
            terminal.update(cx, |terminal, _| terminal.assistant_worker = Some(task.id.clone()));
            self.task_jump(helper, window, cx);
            return true;
        }

        let Some(session) = self.task_worker_session(task) else { return false };
        let agent = &task.executor.agent;
        if self.assistant_holder(session, agent, cx) != Ok(None) || !self.single_local_session(session, false, cx) {
            return false;
        }
        let Some(past) = self.assistant_session_row(agent, session) else { return false };
        if past.archived || past.cwd != folder || self.thread_marks(agent, session, Some(past.at)).1 {
            return false;
        }
        let Some(entry) = self.assistant_entry(agent) else { return false };
        let Some(resume) = entry.resume_line(session) else { return false };
        let Ok(line) = worker_line(agent, task.executor.model.as_deref(), task.access, resume) else { return false };
        let Ok((line, _)) = super::super::assistant_toolbox::worker::prepare(task.owner.as_str(), line) else { return false };
        let past = past.clone();
        let Some(opened) = self.resume_found_with(&past, Some(line), true, false, window, cx) else { return false };
        self.panes[&opened].terminal.update(cx, |terminal, _| terminal.assistant_worker = Some(task.id.clone()));
        self.session.note_parent_pane(opened, parent);
        self.delegate.forget();
        true
    }
}
