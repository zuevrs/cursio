//! Keep a short answer in the live transcript until its owner chooses it.
//! Neither completing a turn nor opening Decisions writes to memory.

use crate::assistants::request::{Choice, Request};
use crate::assistant_memory::{book::Book, words};
use crate::assistants::id::{AssistantId, ProjectId};
use crate::chat_restart::fork_at::fingerprint;
use super::assistants::Of;
use super::*;
use crate::assistant_memory::record::Source;
use crate::assistants::agent::Part;
use crate::chat::{ChatLog, Item};

#[derive(Clone, Copy)]
enum AnswerAction {
    Save,
    Propose,
    Cancel,
}

pub(super) struct Turn {
    of: Of,
    session: String,
    revision: u64,
    at: usize,
    replays: u32,
    fingerprint: String,
    pub(super) request: Request,
}

fn suggestion(reply: &str) -> Option<String> {
    let line = reply.trim();
    if line.len() > 2048 || line.contains(['\n', '\r']) || !line.starts_with(char::is_alphabetic)
        || line.split_whitespace().count() < 2 || line.contains(['`', '<', '>', '"', '“', '”', '«', '»'])
        || crate::typeahead::looks_secret(line) || crate::elicit::says_secret(line) || crate::report::redact(line) != line
    {
        return None;
    }
    words::clean(line).ok()
}

mod answer;
mod locate;
mod return_to;
pub(crate) use return_to::Destination;
pub(super) mod provenance;
use answer::completed;

impl Turn {
    fn answer(&self, log: &ChatLog) -> Option<(String, u32, String)> {
        if log.previewing() || log.over || log.working.is_some() || log.replays != self.replays || log.history > self.at
            || log.session.as_ref() != Some(&self.session)
        {
            return None;
        }
        let Item::User { text, queued: false, files } = log.items.get(self.at)? else { return None };
        if log.author_of(self.at) != log.who || !files.is_empty() || crate::chat_restart::fork_at::fingerprint(text) != self.fingerprint {
            return None;
        }
        let reply = completed(&log.items[self.at + 1..])?;
        if text.contains(reply.trim()) {
            return None;
        }
        let words = suggestion(reply)?;
        let message = log.items.iter().take(self.at + 1).filter(|row| matches!(row, Item::User { queued: false, .. })).count();
        Some((words, u32::try_from(message).ok()?, fingerprint(reply)))
    }
}

impl Workspace {
    pub(super) fn watch_assistant_reply(&mut self, pane: PaneId, at: usize, replays: u32, session: &str, fingerprint: &str, cx: &mut Context<Self>) {
        self.assistants.notes.turns.remove(&pane);
        if self.machine.is_some() {
            return;
        }
        let look = self.assistants_seen();
        let Some(of) = self.tie_of_pane(pane, &look.snapshot, cx) else { return };
        let Some(one) = look.snapshot.get(&of.assistant) else { return };
        let Some(log) = self.panes.get(&pane).and_then(|p| p.terminal.read(cx).chat()) else { return };
        if log.over || log.history > at || at > log.items.len() || log.session.as_deref() != Some(session) {
            return;
        }
        if of.binding.is_none() || !of.host.is_empty() || one.talks.agent != of.agent || log.replays != replays {
            return;
        }
        self.assistants.notes.turns.insert(pane, Turn { of, session: session.to_owned(), revision: one.revision, at, replays, fingerprint: fingerprint.to_owned(), request: Request::default() });
    }

    pub(super) fn assistant_reply(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        // A failed or interrupted turn consumes the watch too. No later event can reuse it.
        let Some(mut turn) = self.assistants.notes.turns.remove(&pane) else { return };
        if turn.request.choice().is_some() { return; }
        let Some((_, _, reply)) = self.checked_answer(pane, &turn, cx) else { return };
        turn.request.finish(reply);
        self.assistants.notes.turns.insert(pane, turn);
        cx.notify();
    }

    fn checked_answer(&self, pane: PaneId, turn: &Turn, cx: &Context<Self>) -> Option<(String, u32, String)> {
        let log = self.panes.get(&pane)?.terminal.read(cx).chat()?;
        let answer = turn.answer(log)?;
        let base = self.assistants.store.read();
        if self.machine.is_some() || self.tie_of_pane(pane, &base, cx).as_ref() != Some(&turn.of) {
            return None;
        }
        let (one, binding) = base.sole_holder_of(&turn.session)?;
        // ACP shortens the home folder to ~ in the greeting. Check the actual local folder against the current grant.
        let folder = log.folder()?;
        if binding.part != Part::Talks || one.revision != turn.revision || one.talks.agent != turn.of.agent
            || !one.check_use("", &folder).is_ok_and(|clear| clear.project == turn.of.project)
        {
            return None;
        }
        Some(answer)
    }

    pub(super) fn answer_choices(&self, id: &AssistantId, project: &ProjectId, book: &Book,
        out: &mut Vec<gpui_kit::AnyElement>, cx: &mut Context<Self>)
    {
        let mut shown = 0;
        for (&pane, turn) in &self.assistants.notes.turns {
            if &turn.of.assistant != id || &turn.of.project != project { continue; }
            let Some(choice) = turn.request.choice() else { continue };
            let Some((text, _, reply)) = self.checked_answer(pane, turn, cx) else { continue };
            let key = words::key(&text);
            if !turn.request.matches(&choice, &reply)
                || book.of(id, project).any(|one| words::key(&one.text) == key)
            {
                continue;
            }
            let cancel = choice.clone();
            let proposal = choice.clone();
            out.push(Self::notes_line(tr!("Assistant reply").to_string(), self.theme.text_dim));
            out.push(Self::notes_line(text, self.theme.text));
            out.push(div().flex().flex_wrap().gap(px(crate::design::XS))
                .child(self.notes_button(format!("assistant-answer-save-{shown}"), tr!("Save decision"), widgets::Kind::Secondary, cx,
                    move |this, _, cx| this.choose_answer(pane, &choice, true, cx)))
                .child(self.notes_button(format!("assistant-answer-propose-{shown}"), tr!("Propose for review"), widgets::Kind::Secondary, cx,
                    move |this, _, cx| this.act_on_answer(pane, &proposal, AnswerAction::Propose, cx)))
                .child(self.notes_button(format!("assistant-answer-cancel-{shown}"), tr!("Cancel"), widgets::Kind::Secondary, cx,
                    move |this, _, cx| this.choose_answer(pane, &cancel, false, cx)))
                .into_any_element());
            shown += 1;
        }
    }

    pub(super) fn choose_answer(&mut self, pane: PaneId, press: &Choice, save: bool, cx: &mut Context<Self>) {
        self.act_on_answer(pane, press, if save { AnswerAction::Save } else { AnswerAction::Cancel }, cx);
    }

    fn act_on_answer(&mut self, pane: PaneId, press: &Choice, action: AnswerAction, cx: &mut Context<Self>) {
        let Some(turn) = self.assistants.notes.turns.get(&pane) else { return };
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        if card.id != turn.of.assistant || card.project() != Some(&turn.of.project)
            || card.view != super::assistant_notes::View::Decisions
        {
            return;
        }
        let Some((text, message, reply)) = self.checked_answer(pane, turn, cx) else { return };
        if !turn.request.matches(press, &reply) { return; }
        if !matches!(action, AnswerAction::Cancel) {
            let session = turn.session.clone();
            let agent = turn.of.agent.clone();
            let revision = turn.revision;
            let project_id = turn.of.project.clone();
            let binding_id = turn.of.binding.clone();
            let prompt = turn.fingerprint.clone();
            let title = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat())
                .and_then(|log| log.title.as_deref())
                .and_then(provenance::public_title)
                .unwrap_or_default().to_owned();
            let made = self.notes_change(|book, now, snapshot, who, project| {
                let at = super::assistant_notes::anchor_of(snapshot, who, project)?;
                if !snapshot.sole_holder_of(&session).is_some_and(|(one, binding)|
                    &one.id == who && binding.project == project_id && binding_id.as_ref() == Some(&binding.id)
                    && one.revision == revision && binding.part == Part::Talks && one.talks.agent == agent)
                {
                    return Err(crate::assistant_memory::Fault::Scope(tr!("That assistant is not there any more")));
                }
                let from = Source {
                    host: String::new(), agent, thread: session, message: Some(message),
                    task: None, title: title.clone(), at: now,
                };
                use crate::assistant_memory::source;
                if matches!(action, AnswerAction::Propose) {
                    source::propose_reply(book, &at, &text, from, now, &prompt, &reply)
                } else {
                    source::save_reply(book, &at, &text, from, now, &prompt, &reply)
                }
            }, cx);
            if made.is_err() { return; }
        }
        self.assistants.notes.turns.remove(&pane);
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
