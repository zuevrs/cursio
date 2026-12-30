//! What an assistant is told with the first message of a conversation: who it is, and what its person decided for it in the place it works in (`chat_ui::standing`).
//!
//! The decisions that a person said yes to for one assistant in one Project are made into the bounded words of `assistant_memory::context` for the Thread that asks, and for it alone: the assistant of its
//! tie, the Project, the agent and the Computer of its tie, so that another assistant's words, the words of another Project of the same assistant, a decision that is for another agent, and anything that was
//! taken back, put away or not yet said yes to are never in them. The window asks at each frame until the first words are said, and what it answers is made again from the decisions as they are NOW,
//! so that a rule removed after the person pressed Return and before the agent was up is not told (`chat_ui::standing_latch`).
//!
//! Once a message has really taken the words, the decisions in them are marked as told to the conversation of the tie (`Memory::given`), so that a conversation that is gone back to is told what was added
//! or changed since and never the same words again, and a card that takes a decision away can say how many conversations were told it. A Thread that waits for its tie when its first words go marks
//! nothing, and tells them again with the first words after it is opened again. Nothing here is a permission: the words say so, and no grant is read or made from them.

use super::assistants::Of;
use super::*;
use crate::assistant_memory::book::Book;
use crate::assistant_memory::context::{Context as Words, ThreadProfile, Use, live_thread};
use crate::assistants::id::{AssistantId, BindingId};
use crate::assistants::soul;
use std::time::SystemTime;

/// The decisions as this window last read them, and what their file looked like then; and the persona of the assistant whose Thread last
/// read `SOUL.md`, with the stamp the file had then.
#[derive(Default)]
pub(super) struct Seen {
    stamp: Option<(SystemTime, u64)>,
    book: Option<Rc<Book>>,
    soul: Option<(AssistantId, Option<soul::Stamp>, String)>,
}

/// What the Thread of an assistant is told with its first words.
pub(super) struct Made {
    /// The note, as it is put in front of the person's words.
    pub(super) note: String,
    pub(super) profile: (ThreadProfile, String),
    /// What it told of the decisions, to be marked as told once a message has taken it: none where it told none.
    pub(super) told: Option<Told>,
}

/// The decisions that a note told, and whose work they were made for.
#[derive(Clone)]
pub(super) struct Told {
    of: Of,
    words: Words,
}

impl Of {
    /// What the decisions are asked for: this work, for the conversation `key`. Words that are made before the conversation is known ask for the key none, and are marked for the one that it is.
    fn using<'a>(&'a self, key: &'a str) -> Use<'a> {
        Use { assistant: &self.assistant, project: &self.project, host: &self.host, agent: &self.agent, account: &self.account, key, binding: self.binding.as_ref() }
    }
}

impl Workspace {
    /// What the assistant whose Thread `pane` is is told with the first message that the person says in it: the note of its name and its role as they are now, so that two assistants of one agent and one
    /// model with two roles are not told the same, and the decisions that its person said yes to for it in the Project that the Thread works in, which the conversation was not told yet. None for every
    /// other Thread, which is told nothing, and in a window of another Computer, which has no assistants.
    pub(super) fn standing_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Made> {
        if self.machine.is_some() || !self.panes.contains_key(&pane) {
            return None;
        }
        let snapshot = self.assistants.store.read();
        self.make_standing(pane, &snapshot, || Rc::new(self.assistants.notes.memory.read()), true, cx)
    }

    /// Rendering can reuse the file stamps. Dispatch always reopens both files,
    /// including after a same-size edit or a restored timestamp.
    pub(super) fn standing_preview(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Made> {
        if self.machine.is_some() {
            return None;
        }
        let look = self.assistants_seen();
        self.make_standing(pane, &look.snapshot, || self.decisions_seen(), false, cx)
    }

    /// Reopening a saved session only supports the default login. An already
    /// running named login can prove both its account and its live binding.
    fn standing_recipient(&self, pane: PaneId, snapshot: &crate::assistants::snapshot::Snapshot, cx: &gpui_kit::App) -> Option<Of> {
        if self.machine.is_some() { return None }
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        let account = terminal.chat().and_then(|log| log.account_told()).unwrap_or_default();
        if account.is_empty() {
            return self.tie_of_pane(pane, snapshot, cx);
        }
        let log = terminal.chat()?;
        if self.assistant_waits_for_tie(pane) || log.awaiting_declaration || !log.watches_accounts() { return None }
        let who = live_thread(snapshot, terminal.session()?, &log.folder()?, Self::assistant_provider(terminal)?, account)?;
        Some(Of { assistant: who.assistant.clone(), project: who.project.clone(), host: who.host.into(),
            agent: who.agent.into(), account: who.account.into(), binding: who.binding.cloned() })
    }

    fn make_standing(&self, pane: PaneId, snapshot: &crate::assistants::snapshot::Snapshot, book: impl FnOnce() -> Rc<Book>, fresh: bool, cx: &gpui_kit::App) -> Option<Made> {
        let of = self.standing_recipient(pane, snapshot, cx)?;
        let one = snapshot.get(&of.assistant)?;
        let key = of.binding.as_ref().map_or("", BindingId::as_str);
        let (role, rules) = crate::assistants::persona_save::reviewed_fields(one).unwrap_or_default();
        let words = book().thread_context(snapshot, &of.using(key), &self.delegate.stores.tasks.read(), rules);
        if words.held_back.is_some() { return None }
        let soul = self.soul_for(&self.assistants.store, one, fresh);
        let note = crate::acp::standing_note_with_soul(&one.name, role, rules, &soul, &words.text);
        let soul_key = crate::sha256::hex(soul.as_bytes());
        let profile = (ThreadProfile {
            recipient: profile_key([of.assistant.as_str(), of.project.as_str(), &of.host, &of.agent, &of.account]),
            binding: of.binding.as_ref().map(|id| id.as_str().to_owned()),
            generation: words.generation,
            role: profile_key([&one.name, role, &soul_key]),
            rules: crate::graphemes::on_one_line(&rules.split_whitespace().collect::<Vec<_>>().join(" ")).into_owned(),
            revision: words.delivery_revision(),
        }, words.text.clone());
        let told = words.has_delivery().then(|| Told { of, words });
        Some(Made { note, profile, told })
    }

    /// The persona of `one` from `SOUL.md`, read again only when its stamp changed. Dispatch (`fresh`) reopens the file even when the
    /// stamp is the same, as it does the decisions.
    fn soul_for(&self, store: &crate::assistants::store::Store, one: &crate::assistants::record::Assistant, fresh: bool) -> String {
        let stamp = soul::stamp_for(store, one);
        let mut seen = self.assistants.told.borrow_mut();
        if !fresh
            && let Some((id, at, text)) = &seen.soul
            && id == &one.id && at == &stamp
        {
            return text.clone();
        }
        let text = soul::read_for(store, one).unwrap_or_default();
        seen.soul = Some((one.id.clone(), stamp, text.clone()));
        text
    }

    /// A message took the note of the Thread `pane`, with the decisions in `told`: they are marked as told to the conversation that the Thread is of now (`Memory::given`). A Thread that does not hold a
    /// conversation of the assistant yet, or is not the work that the words were made for any more (another assistant, Project or agent), marks nothing: what was not marked is told at the next first
    /// message, and it is never marked as told to work that did not get it.
    pub(super) fn standing_sent(&self, pane: PaneId, told: &Told, cx: &gpui_kit::App) {
        let snapshot = self.assistants.store.read();
        let Some(now) = self.standing_recipient(pane, &snapshot, cx) else { return };
        let Some(binding) = now.binding.as_ref() else { return };
        // The pane can already hold a new conversation of the same assistant. Only a note made before
        // the first binding was known may acquire one here, and only for the same account and Computer.
        if now.assistant != told.of.assistant || now.project != told.of.project || now.agent != told.of.agent
            || now.host != told.of.host || now.account != told.of.account || told.of.binding.as_ref().is_some_and(|old| old != binding)
        {
            return;
        }
        if self.assistants.notes.memory.given(&now.using(binding.as_str()), &told.words).is_ok() {
            self.assistants.forget_decisions();
        }
    }

    /// The decisions as the file holds them, read again only where it is not as it was (this window or another wrote it): the Thread asks at each frame until its first words are said.
    fn decisions_seen(&self) -> Rc<Book> {
        let memory = &self.assistants.notes.memory;
        let stamp = memory.stamp();
        let mut seen = self.assistants.told.borrow_mut();
        if let Some(book) = seen.book.as_ref().filter(|_| stamp.is_some() && seen.stamp == stamp) {
            return book.clone();
        }
        let book = Rc::new(memory.read());
        seen.stamp = stamp;
        seen.book = Some(book.clone());
        book
    }
}

// Bind delivery to the recipient and the saved personality. Activity, grants and
// decision receipts can advance the record revision without changing this key.
fn profile_key<const N: usize>(parts: [&str; N]) -> String {
    let mut bytes = Vec::new();
    for part in parts {
        bytes.extend_from_slice(&part.len().to_le_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    crate::sha256::hex(&bytes)
}

/// Only the context selected for this binding, in delivery order. Keep the
/// recipient and revisions even when two reviews have identical visible text.
#[derive(PartialEq, Eq)]
pub(super) struct Reviewed {
    recipient: Of,
    words: Words,
    pub(super) sources: String,
}

impl std::ops::Deref for Reviewed {
    type Target = str;

    fn deref(&self) -> &str {
        &self.words.text
    }
}

impl Of {
    pub(super) fn review(&self, snapshot: &crate::assistants::snapshot::Snapshot, book: &Book) -> Option<Reviewed> {
        use crate::assistant_memory::source::{Way, way};
        use super::assistant_proposal::provenance::public_title;

        let key = self.binding.as_ref().map_or("", BindingId::as_str);
        let words = book.context(snapshot, &self.using(key));
        if words.held_back.is_some() || book.found().forbids_writing().is_some() {
            return None;
        }
        let mut sources = Vec::new();
        for (index, item) in words.items.iter().enumerate() {
            let one = book.get(&item.decision)?;
            if one.owner != self.assistant || one.project != self.project || one.revision != item.revision {
                return None;
            }
            let origin = match way(snapshot, one, &self.host) {
                Way::Nowhere => tr!("Written here").to_string(),
                Way::Open { message, .. } => {
                    let title = one.source.as_ref().and_then(|source| public_title(&source.title)).unwrap_or(tr!("a Thread"));
                    let mut label = tr_f!("From {title}", title = title);
                    if let Some(number) = message {
                        label.push_str(&format!(" #{number}"));
                    }
                    label
                }
                Way::Earlier(_) | Way::Elsewhere { .. } | Way::NotYours => tr!("a Thread").to_string(),
            };
            let policy = if one.required { tr!("Required") } else { tr!("Optional") };
            let reach = match &one.reach {
                crate::assistant_memory::record::Reach::Project => tr!("All agents in this Project").to_string(),
                crate::assistant_memory::record::Reach::Agent { agent } => tr_f!("Only for {agent}", agent = agent),
            };
            sources.push(format!("{}. {policy} · {origin} · {reach}", index + 1));
        }
        Some(Reviewed { recipient: self.clone(), words, sources: sources.join("\n") })
    }
}

#[cfg(test)]
#[path = "assistant_told_tests/review.rs"]
mod review_tests;
