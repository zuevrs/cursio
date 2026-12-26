//! Navigation only. A receipt can open the current controls, never submit a request.
use super::run_history::current;
use super::*;
use std::rc::Rc;
use crate::assistant_memory::history::Row;
use crate::assistant_memory::source::{Way, way_of};
use crate::assistant_triggers::record::TriggerId;
use crate::workspace::assistant_notes::{Card, View as NotesView};

impl Workspace {
    pub(in crate::workspace) fn history_rule(&self, card: &Card, row: &Row, at: usize, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let id = TriggerId::parse(row.trigger.as_deref()?)?;
        row.wake.as_ref()?;
        let owner = card.id.clone();
        let wake = card.wakes.iter().find(|wake| wake.status.id == id && wake.status.assistant == owner)?;
        let revision = wake.status.revision;
        let seen = row.clone();
        Some(self.notes_button(format!("assistant-notes-history-rule-{at}"), tr!("View Automation"), widgets::Kind::Quiet, cx, move |this, window, cx| {
            let Some(card) = this.assistants.notes.card.as_ref() else { return };
            if card.id != owner || card.view != NotesView::History || this.machine.is_some() {
                return;
            }
            this.wake_look(&owner);
            let engine = this.assistants.notes.wake.clone();
            let base = this.assistants.store.read();
            let moment = this.notes_now();
            let mut wakes = engine.inspect(&owner, moment);
            let found = wakes.iter().position(|wake| wake.status.assistant == owner && wake.status.id == id && wake.status.revision == revision);
            if let Some(index) = found
                && current(&seen, &engine.rows(&owner)).is_some()
                && let Some(rule) = engine.original(&id)
                && rule.id == id && rule.assistant == owner && rule.revision == revision
                && base.get(&owner).is_some_and(|one| one.is_active() && one.allowed.iter().any(|place| place.project == rule.project))
                && let Some(card) = this.assistants.notes.card.as_mut()
            {
                wakes[..=index].rotate_right(1);
                card.wakes = wakes;
                card.base = Rc::new(base);
                card.expanded_wake = Some(id.clone());
                card.inspected_rule = Some(rule);
                card.fault = None;
                this.notes_pick_view(NotesView::Background, window, cx);
            } else {
                this.history_unavailable(cx);
            }
        }))
    }

    pub(in crate::workspace) fn history_result(&mut self, owner: &AssistantId, seen: &Row, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        if &card.id != owner || card.view != NotesView::History || self.machine.is_some() {
            return;
        }
        let rows = self.assistants.notes.wake.rows(owner);
        let base = self.assistants.store.read();
        if base.get(owner).is_some_and(|one| one.is_active())
            && let Some(row) = current(seen, &rows)
            && row.source == seen.source
            && let Some(source) = &row.source
            && let Way::Open { agent, session, message } = way_of(&base, owner, Some(source), "")
        {
            self.notes_open_place(source.task.clone(), agent, session, message, window, cx);
        } else {
            self.history_unavailable(cx);
        }
    }

    fn history_unavailable(&mut self, cx: &mut Context<Self>) {
        let now = self.notes_now();
        let wake = self.assistants.notes.wake.clone();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.history = wake.rows(&card.id);
            card.wakes = wake.inspect(&card.id, now);
            card.base = Rc::new(self.assistants.store.read());
            card.expanded_wake = None;
            card.inspected_rule = None;
            card.fault = Some(tr!("This record changed or is unavailable. Review the refreshed history.").to_string());
        }
        cx.notify();
    }
}
