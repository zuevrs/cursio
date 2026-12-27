//! Mounted by the topic panel so private snapshots and editor state stay
//! within its visibility boundary.
use super::super::{Card, Context, DecisionId, View, Window, Workspace, anchor_of};
use super::super::super::assistant_notes_background::topic as background_topic;
use crate::assistant_memory::{file, topic_files::Document};

impl super::Topics {
    pub(in super::super) fn retry_pending(&self) -> bool {
        self.preview.is_some() || self.review.is_some() || self.conflict
    }

    pub(in super::super) fn clear_approval(&mut self) {
        self.preview = None;
        self.review = None;
    }

    pub(in super::super) fn stop_watch(&mut self) {
        self.watch = None;
        self.clear_approval();
    }

    pub(in super::super) fn invalidate_file(&mut self, reason: std::io::ErrorKind) {
        self.clear_approval();
        self.disk = None;
        self.file = Some(Err(reason.into()));
        self.conflict = true;
    }
}

impl Card {
    // A competing edit must remain recoverable while the draft is set aside.
    // The draft is never input to a disk comparison.
    pub(super) fn can_review_topic(&self) -> bool {
        self.recovery.is_none() || self.recovery_row.as_ref().is_some_and(|id| {
            self.topics.document.is_some() && self.topics.index.group(id) == self.topics.document.as_deref()
                && self.book.get(id).is_some_and(|one| one.owner == self.id && Some(&one.project) == self.project())
        })
    }
}

impl Workspace {
    pub(in super::super) fn watch_topic(&mut self, cx: &mut Context<Self>) {
        let store = self.assistants.store.clone();
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let Some(name) = card.topics.document.as_deref() else { return };
        let Some(project) = card.project() else { return };
        let Some(file) = card.topics.file.as_ref().and_then(|result| result.as_ref().ok())
            .or_else(|| card.topics.disk.as_ref().map(|disk| &disk.file)) else { return };
        let Some(rows) = card.topics.index.document(name, &card.id, project, card.shown(),
            |one| (&one.owner, &one.project, &one.id)) else { return };
        let Some(projection) = Document::projection(&file::place(), &card.id, project, name, &rows) else { return };
        if projection != **file { return; }
        let owner = card.id.clone();
        let place = project.clone();
        let base = card.base.revision();
        let allowed = move || {
            let latest = store.inspect();
            latest.revision() == base && anchor_of(&latest, &owner, Some(&place)).is_ok()
        };
        card.topics.watch = Some(background_topic::watch(projection, file, allowed, |this| {
            let card = this.assistants.notes.card.as_ref()?;
            if card.view != View::Decisions || card.topics.document.is_none() { return None; }
            if let Some(disk) = &card.topics.disk {
                return Some((&disk.file, Some(&disk.snapshot)));
            }
            Some((card.topics.file.as_ref()?.as_ref().ok()?, None))
        }, Self::invalidate_topic, cx));
    }

    pub(in super::super) fn disk_conflict(&mut self, cx: &mut Context<Self>) {
        self.invalidate_topic(std::io::ErrorKind::InvalidData, cx);
    }

    fn invalidate_topic(&mut self, reason: std::io::ErrorKind, cx: &mut Context<Self>) {
        // Leave publication to explicit Reload and retire any previous approval.
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.topics.invalidate_file(reason);
        }
        cx.notify();
    }

    // The row key can restore the editor, never a new decision or a previous approval.
    pub(super) fn keep_topic_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let Some(edit) = &card.edit else { return };
        card.recovery_row = Some(edit.id.clone());
        card.recovery = Some(edit.field.read(cx).text().to_string());
        self.notes_end_edit(window, cx);
        cx.notify();
    }

    pub(super) fn resume_topic_edit(&mut self, id: &DecisionId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        if card.recovery_row.as_ref() != Some(id) || card.edit.is_some() || card.topics.preview.is_some()
            || card.view != View::Decisions || card.topics.document.is_none() || !matches!(card.topics.file, Some(Ok(_)))
        {
            return;
        }
        if !card.book.get(id).is_some_and(|one| one.owner == card.id && Some(&one.project) == card.project() && one.is_accepted()
            && card.topics.index.group(id) == card.topics.document.as_deref())
        {
            return;
        }
        let Some(words) = card.recovery.take() else { return };
        self.notes_begin_edit(id.clone(), window, cx);
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        if let Some(edit) = &card.edit && &edit.id == id {
            edit.field.update(cx, |field, cx| field.preset(&words, window, cx));
            card.recovery_row = None;
            card.topics.review = None;
        } else {
            card.recovery = Some(words);
        }
        cx.notify();
    }
}
