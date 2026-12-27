use super::*;
use crate::assistant_memory::{record::Decision, source::{self, Way}};
use crate::assistants::{reopen, snapshot::Snapshot};

/// The only data carried across a resume. A restored pane may have changed
/// sessions or lost its grant before its transcript becomes available.
pub(crate) struct Destination {
    store: crate::assistants::store::Store,
    memory: crate::assistant_memory::store::Memory,
    decision: crate::assistant_memory::id::DecisionId,
    revision: u64,
    owner: AssistantId,
    project: ProjectId,
    agent: String,
    session: String,
    prompt: String,
    reply: String,
}

impl Destination {
    fn permits(&self, snapshot: &Snapshot, folder: &std::path::Path) -> bool {
        let Some((one, binding)) = snapshot.owner_of_conversation("", &self.agent, &self.session) else { return false };
        one.id == self.owner && binding.project == self.project
            && crate::assistants::opening::readable(snapshot)
            && reopen::eligible(snapshot, &one.id, binding)
            && one.check_use("", folder).is_ok_and(|clear| clear.project == self.project)
    }

    pub(crate) fn item(&self, log: &ChatLog) -> Option<usize> {
        let snapshot = self.store.read();
        if log.session.as_deref() != Some(self.session.as_str()) || log.previewing()
            || !self.permits(&snapshot, &log.folder()?)
        {
            return None;
        }
        let book = self.memory.read();
        let one = book.get(&self.decision)?;
        if one.revision != self.revision || one.owner != self.owner || one.project != self.project
            || source::fingerprints(one) != Ok(Some((self.prompt.as_str(), self.reply.as_str())))
            || !matches!(source::way(&snapshot, one, ""), Way::Open { agent, session, .. }
                if agent == self.agent && session == self.session)
        {
            return None;
        }
        let ix = super::locate::locate(&log.items, log.history, &self.prompt, &self.reply)?;
        let author = crate::vendors::by_name(log.author_of(ix))?;
        if author.spec().key != self.agent || log.author_of(ix) != log.who { return None; }
        if super::user_source(one) {
            return super::locate::question(&log.items, ix, &self.prompt);
        }
        Some(ix)
    }
}

impl Workspace {
    fn source_unavailable(&mut self, cx: &mut Context<Self>) {
        self.notes_reload();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.fault = Some(tr!("The original reply is unavailable. Reopen Decisions and try again.").to_string());
        }
        cx.notify();
    }

    /// Recheck the rendered row on press. Keep drafts on failure.
    pub(in crate::workspace) fn return_to_decision(&mut self, shown: &Decision, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let snapshot = self.assistants.store.read();
        let book = self.assistants.notes.memory.read();
        let Some(one) = book.get(&shown.id).filter(|one| {
            one.owner == shown.owner && one.project == shown.project
                && self.machine.is_none() && card.id == one.owner && card.project() == Some(&one.project)
                && one.revision == shown.revision && one.source == shown.source && one.state == shown.state
                && source::fingerprints(one) == source::fingerprints(shown)
                && super::super::assistant_notes::anchor_of(&snapshot, &card.id, card.project()).is_ok()
        }) else { return self.source_unavailable(cx) };
        let Way::Open { agent, session, message } = source::way(&snapshot, one, "") else {
            return self.source_unavailable(cx);
        };
        let Some(from) = one.source.as_ref() else { return self.source_unavailable(cx) };
        let Ok(pair) = source::fingerprints(one) else { return self.source_unavailable(cx) };
        if from.task.is_none() && (!crate::assistants::opening::readable(&snapshot)
            || !snapshot.owner_of_conversation("", &agent, &session).is_some_and(|(owner, tie)|
                owner.id == one.owner && tie.project == one.project && reopen::eligible(&snapshot, &owner.id, tie)))
        {
            return self.source_unavailable(cx);
        }
        let Some((prompt, reply)) = pair else {
            // Decisions written before turn fingerprints keep their original link.
            if from.task.is_none() && self.assistant_holder(&session, &agent, cx).is_err() {
                return self.source_unavailable(cx);
            }
            self.notes_open_place(from.task.clone(), agent, session, message, window, cx);
            return;
        };
        if from.task.is_some() || message.is_none() {
            return self.source_unavailable(cx);
        }
        let target = Destination {
            store: self.assistants.store.clone(),
            memory: self.assistants.notes.memory.clone(),
            decision: one.id.clone(),
            revision: one.revision,
            owner: one.owner.clone(),
            project: one.project.clone(),
            agent: agent.clone(),
            session: session.clone(),
            prompt: prompt.into(),
            reply: reply.into(),
        };
        let Some(back) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let Ok(holder) = self.assistant_holder(&session, &agent, cx) else {
            return self.source_unavailable(cx);
        };
        if let Some(pane) = holder {
            let Some(chat) = self.panes.get(&pane).filter(|held| held.shows_chat()).and_then(|held| held.chat.clone()) else {
                return self.source_unavailable(cx);
            };
            let folder = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat())
                .filter(|log| log.session.as_deref() == Some(session.as_str()))
                .and_then(|log| log.folder());
            if !folder.is_some_and(|path| target.permits(&snapshot, &path))
            {
                return self.source_unavailable(cx);
            }
            self.set_notes_aside(cx);
            self.focus_current(window, cx);
            self.reveal(pane, window, cx);
            chat.update(cx, |chat, cx| chat.show_decision(target, cx));
            if back != pane {
                self.nav.quote_return = Some((back, pane));
            }
        } else {
            let Some(place) = snapshot.get(&target.owner)
                .and_then(|owner| owner.allowed.iter().find(|place| place.project == target.project))
            else { return self.source_unavailable(cx) };
            let past = crate::sessions::Product::all().iter().copied().find(|product| product.key() == agent)
                .and_then(|product| crate::sessions::past_here(product, std::path::Path::new(&place.root), &session));
            let Some(past) = past.filter(|past| past.id == session && past.product.resume_as_chat(&session).is_some()
                && target.permits(&snapshot, &past.cwd)) else { return self.source_unavailable(cx) };
            let Some(pane) = self.resume_found_pane(&past, true, false, window, cx) else {
                return self.source_unavailable(cx);
            };
            self.set_notes_aside(cx);
            self.focus_current(window, cx);
            self.goto.decision_waits(pane, target);
            self.nav.quote_return = Some((back, pane));
        }
        cx.notify();
    }
}
