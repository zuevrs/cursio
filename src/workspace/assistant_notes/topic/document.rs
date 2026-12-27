use super::super::*;
use super::{Index, preview::Preview};

impl Workspace {
    pub(super) fn current_topic<'a>(&self, card: &'a Card, name: &str) -> Option<Vec<(usize, &'a Decision)>> {
        let project = card.project()?;
        let snapshot = self.assistants.store.inspect();
        if snapshot.revision() != card.base.revision() || anchor_of(&snapshot, &card.id, Some(project)).is_err()
            || Index::load(&card.id).ok()? != card.topics.index || !matches!(card.book.found(), Found::Read | Found::Nothing)
        {
            return None;
        }
        let latest = self.assistants.notes.memory.inspect();
        if !matches!(latest.found(), Found::Read | Found::Nothing) || latest.revision() != card.book.revision()
            || !latest.of(&card.id, project).eq(card.book.of(&card.id, project))
        {
            return None;
        }
        card.topics.index.document(name, &card.id, project, card.shown(), |one| (&one.owner, &one.project, &one.id))
    }
}

pub(super) use crate::assistant_memory::topic_files::topic_markdown;
use crate::assistant_memory::{file, topic_files::{Document, Snapshot as DiskSnapshot}};

pub(super) struct Disk {
    pub(super) file: Rc<Document>,
    pub(super) snapshot: DiskSnapshot,
    base: u64,
    revision: u64,
    index: Index,
}

impl Disk {
    fn matches(&self, card: &Card, name: &str, rows: &[(usize, &Decision)]) -> bool {
        self.base == card.base.revision() && self.revision == card.book.revision() && self.index == card.topics.index
            && card.project().and_then(|project| Document::projection(&file::place(), &card.id, project, name, rows))
                .as_ref() == Some(self.file.as_ref())
    }

    pub(super) fn active(self: &Rc<Self>, card: &Card) -> bool {
        card.view == View::Decisions && card.edit.is_none() && card.can_review_topic() && card.topics.panel.is_none()
            && card.removing.is_none() && card.choosing.is_none() && card.topics.disk.as_ref().is_some_and(|now| Rc::ptr_eq(now, self))
    }
}

#[derive(PartialEq)]
pub(in super::super) struct Review {
    file: Option<Rc<Document>>,
    index: Index,
    owner: AssistantId,
    project: ProjectId,
    base: u64,
    revision: u64,
    id: DecisionId,
    seen: u64,
    pub(super) words: String,
}

impl Workspace {
    /// Resolve scope and current membership under the same folder turn used by
    /// the index and Memory. Never materialize from an old click or a render.
    pub(in super::super) fn open_markdown(&mut self, reset: bool) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(name) = card.topics.document.as_deref() else { return };
        let Some(project) = card.project() else { return };
        if card.view != View::Decisions { return; }
        let path = file::place();
        let turn = crate::install::hold_for(&path, std::time::Duration::from_millis(100), |_| {});
        let mut disk = None;
        let opened = if turn.gave_up() {
            Some(Err(std::io::ErrorKind::WouldBlock.into()))
        } else {
            self.current_topic(card, name).and_then(|rows| Document::projection(&path, &card.id, project, name, &rows)).map(|file| {
                let seen = card.topics.disk.as_ref().filter(|old| *old.file == file && old.base == card.base.revision()
                    && old.revision == card.book.revision() && old.index == card.topics.index);
                let result = if reset {
                    seen.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidData))
                        .and_then(|old| file.open(Some(&old.snapshot)))
                } else {
                    file.open(None)
                };
                match result {
                    Ok(()) => Ok(Rc::new(file)),
                    Err(error) => {
                        if let Ok(snapshot) = file.inspect() {
                            disk = Some(Rc::new(Disk { file: Rc::new(file), snapshot, base: card.base.revision(),
                                revision: card.book.revision(), index: card.topics.index.clone() }));
                        }
                        Err(error)
                    }
                }
            })
        };
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.topics.stop_watch();
            card.topics.preview = None;
            card.topics.conflict = false;
            card.topics.disk = disk;
            card.topics.file = opened;
            card.topics.review = None;
        }
    }

    pub(super) fn review_disk_edits(&mut self, disk: &Rc<Disk>, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(name) = card.topics.document.as_deref() else { return };
        if !disk.active(card) || card.topics.preview.is_some() { return; }
        let Some(edits) = disk.snapshot.edits.as_deref() else { return };
        let preview = self.current_topic(card, name)
            .filter(|rows| disk.matches(card, name, rows))
            .and_then(|rows| Preview::begin(disk, edits, rows.len()))
            .filter(|_| disk.file.inspect().is_ok_and(|latest| latest == disk.snapshot));
        let Some(preview) = preview else {
            self.disk_conflict(cx);
            return;
        };
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.topics.preview = Some(preview);
            card.topics.conflict = false;
            cx.notify();
        }
    }

    pub(super) fn confirm_disk_edits(&mut self, preview: &Rc<Preview<Disk>>, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(name) = card.topics.document.as_deref() else { return };
        let Some(project) = card.project().cloned() else { return };
        let reviewed = &preview.source;
        if !reviewed.active(card) || !preview.active(card.topics.preview.as_ref(), card.topics.disk.as_ref()) {
            return;
        }
        let Some(rows) = self.current_topic(card, name).filter(|rows| reviewed.matches(card, name, rows)) else {
            self.disk_conflict(cx);
            return;
        };
        if !reviewed.file.inspect().is_ok_and(|latest| latest == reviewed.snapshot) {
            self.disk_conflict(cx);
            return;
        }
        let owner = card.id.clone();
        let topic = name.to_owned();
        let originals = rows.into_iter().map(|(_, row)| row.clone()).collect::<Vec<_>>();
        let store = self.assistants.store.clone();
        let applied = self.notes_change(|book, now, _, who, place| {
            let snapshot = store.inspect();
            let at = anchor_of(&snapshot, who, place)?;
            let stale = || Fault::Text(tr!("Memory changed. Check the topics and Project access, then try again.").into());
            let rows = originals.iter().enumerate().collect::<Vec<_>>();
            if who != &owner || place != Some(&project) || snapshot.revision() != reviewed.base
                || book.revision() != reviewed.revision || Index::load(who).ok().as_ref() != Some(&reviewed.index)
                || Document::projection(&file::place(), who, &project, &topic, &rows).as_ref() != Some(reviewed.file.as_ref())
            {
                return Err(stale());
            }
            reviewed.snapshot.apply(&reviewed.file, &originals, book, &at, now, stale)
        }, cx);
        if applied.is_err() && self.assistants.notes.card.as_ref().is_some_and(|card| {
            card.id == owner && card.project() == Some(&project) && card.topics.document.as_ref() == Some(&topic)
        }) {
            self.disk_conflict(cx);
        }
    }

    pub(in super::super) fn document_words(&self, card: &Card, id: &DecisionId) -> Option<String> {
        let name = card.topics.document.as_deref()?;
        let rows = self.current_topic(card, name)?;
        let index = rows.iter().position(|(_, one)| &one.id == id)?;
        let file = card.topics.file.as_ref()?.as_ref().ok()?;
        let text = file.block(index).ok()?;
        (text == rows[index].1.text).then_some(text)
    }

    /// The first Save (including Return) freezes the normalized replacement.
    /// The second press has to see exactly the same document, row and words.
    pub(in super::super) fn save_document_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(edit) = &card.edit else { return };
        let Some(name) = card.topics.document.as_deref() else { return };
        let Some(project) = card.project() else { return };
        let file = match &card.topics.file {
            Some(Ok(file)) if edit.file.as_ref().is_some_and(|start| Rc::ptr_eq(start, file))
                && file.verify().is_ok() => Some(file.clone()),
            None if edit.file.is_none() => None,
            _ => {
                self.keep_topic_draft(window, cx);
                self.disk_conflict(cx);
                return;
            }
        };
        let Some(rows) = self.current_topic(card, name) else {
            self.keep_topic_draft(window, cx);
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.topics.review = None;
                card.fault = Some(tr!("Memory changed. Check the topics and Project access, then try again.").into());
            }
            cx.notify();
            return;
        };
        let Some((_, row)) = rows.iter().find(|(_, one)| one.id == edit.id && one.revision == edit.seen) else {
            self.keep_topic_draft(window, cx);
            return;
        };
        let words = match crate::assistant_memory::words::clean(edit.field.read(cx).text()) {
            Ok(words) => words,
            Err(error) => {
                if let Some(card) = self.assistants.notes.card.as_mut() {
                    card.fault = Some(fault_words(&error));
                    card.topics.review = None;
                }
                cx.notify();
                return;
            }
        };
        let review = Review {
            file, index: card.topics.index.clone(), owner: card.id.clone(), project: project.clone(),
            base: card.base.revision(), revision: card.book.revision(), id: edit.id.clone(), seen: edit.seen, words,
        };
        if review.file.is_none() && topic_markdown(name, &rows).is_some() {
            self.open_markdown(false);
            cx.notify();
            return;
        }
        if review.words == row.text {
            self.notes_end_edit(window, cx);
            return;
        }
        if card.topics.review.as_deref() != Some(&review) {
            if let Some(card) = self.assistants.notes.card.as_mut() {
                card.topics.review = Some(Rc::new(review));
                card.fault = None;
                window.focus(&card.focus, cx);
            }
            cx.notify();
            return;
        }
        let store = self.assistants.store.clone();
        let original = (*row).clone();
        let made = self.notes_change(|book, now, _, who, place| {
            let snapshot = store.inspect();
            let at = anchor_of(&snapshot, who, place)?;
            if who != &review.owner || place != Some(&review.project) || snapshot.revision() != review.base
                || book.revision() != review.revision || Index::load(who).ok().as_ref() != Some(&review.index)
                || book.get(&review.id) != Some(&original) || review.file.as_ref().is_some_and(|file| file.verify().is_err())
            {
                return Err(Fault::Text(tr!("Memory changed. Check the topics and Project access, then try again.").into()));
            }
            book.edit(&at, &review.id, review.seen, &review.words, now)
        }, cx);
        if made.is_ok() {
            self.notes_end_edit(window, cx);
        } else if self.assistants.notes.card.as_ref().is_some_and(|card| {
            card.id == review.owner && card.project() == Some(&review.project)
                && (matches!(card.topics.file, Some(Err(_))) || card.book.get(&review.id) != Some(&original))
        }) {
            self.keep_topic_draft(window, cx);
        }
    }
}
