use super::document::topic_markdown;
use crate::assistant_memory::tidy::{Action, TidyDraft};
use super::{Change, Error, Index};
use super::super::*;

pub(in super::super) enum Panel {
    Name(Option<String>, Entity<Field>, Subscription),
    Move(DecisionId, u64),
    Remove(String),
    Tidy(Rc<TidyDraft>, usize),
    Journal(Vec<String>),
}

pub(in super::super) struct Topics {
    pub(in super::super) index: Index,
    pub(in super::super) panel: Option<Panel>,
    pub(in super::super) document: Option<String>,
    pub(in super::super) file: Option<std::io::Result<Rc<crate::assistant_memory::topic_files::Document>>>,
    pub(in super::super) review: Option<Rc<super::document::Review>>,
    pub(super) preview: Option<Rc<super::preview::Preview<super::document::Disk>>>,
    pub(super) conflict: bool,
    pub(super) disk: Option<Rc<super::document::Disk>>,
    pub(super) watch: Option<gpui_kit::Task<()>>,
    failed: bool,
    problem: Option<String>,
    undo: Option<Index>,
}

impl Panel {
    pub(in super::super) fn selection(&self, shown: &Rc<TidyDraft>, index: usize, all: bool) -> Option<Vec<usize>> {
        let Self::Tidy(current, active) = self else { return None };
        let count = current.review().count();
        if !Rc::ptr_eq(current, shown) || index != *active || index >= count { return None }
        if all { (index + 1 == count).then(|| (0..count).collect()) } else { Some(vec![index]) }
    }
}

impl Topics {
    pub(in super::super) fn open(id: &AssistantId) -> Self {
        let index = Index::load(id);
        Self { watch: None, document: None, preview: None, conflict: false, disk: None, file: None, review: None, failed: index.is_err(), index: index.unwrap_or_default(), panel: None, undo: None, problem: None }
    }

    pub(in super::super) fn refresh(&mut self, id: &AssistantId) {
        self.close_move();
        if self.panel.is_none() {
            let document = self.document.take();
            *self = Self::open(id);
            self.document = document;
        }
    }

    pub(in super::super) fn close_move(&mut self) {
        if matches!(self.panel, Some(Panel::Move(..))) {
            self.close();
        }
    }

    pub(in super::super) fn close(&mut self) {
        self.panel = None;
        self.problem = None;
    }

    pub(in super::super) fn ready(&self) -> bool {
        !self.failed && self.panel.is_none() && self.document.is_none()
    }

    pub(in super::super) fn typing(&self, window: &Window, cx: &Context<Workspace>) -> bool {
        matches!(&self.panel, Some(Panel::Name(_, field, _)) if field.read(cx).focus.is_focused(window))
    }
}

impl Workspace {
    fn topic_editor(&mut self, old: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("Topic name"), theme, 13.0, window, cx));
        let typing = cx.subscribe(&field, |this, _, _: &FieldEvent, cx| {
            if let Some(card) = this.assistants.notes.card.as_mut() {
                card.topics.problem = None;
            }
            cx.notify();
        });
        if let Some(name) = &old {
            field.update(cx, |line, cx| { line.preset(name, window, cx); line.select_all(window, cx); });
        }
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        card.topics.panel = Some(Panel::Name(old, field, typing));
        cx.notify();
    }

    pub(in super::super) fn save_topic_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(Panel::Name(old, field, _)) = &card.topics.panel else { return };
        let name = field.read(cx).text().trim().to_owned();
        self.commit_topic(Change::Name(old.clone(), name), window, cx);
    }

    fn commit_topic(&mut self, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        if card.view != View::Decisions || card.project().is_none() || card.clearing.is_some() || card.edit.is_some() {
            return;
        }
        match (&change, &card.topics.panel) {
            (Change::Move(id, _), Some(Panel::Move(key, _))) if id == key => {}
            (Change::Name(old, _), Some(Panel::Name(seen, ..))) if old == seen => {}
            (Change::Restore(previous), None) if card.topics.undo.as_ref() == Some(previous) => {}
            (Change::Remove(name), Some(Panel::Remove(seen))) if name == seen => {}
            _ => return,
        }
        let removed = matches!(&change, Change::Remove(_)).then(|| card.topics.index.clone());
        let result = card.topics.index.commit(&self.assistants.notes.memory, &card.id, change, |latest| {
            // Validate against today's access and decisions under the Memory folder turn.
            let snapshot = self.assistants.store.read();
            if snapshot.revision() != card.base.revision() || anchor_of(&snapshot, &card.id, card.project()).is_err() {
                return false;
            }
            if let Some(Panel::Move(key, seen)) = &card.topics.panel {
                return latest.found().forbids_writing().is_none() && latest.get(key).is_some_and(|one| {
                    one.owner == card.id && Some(&one.project) == card.project() && one.revision == *seen
                });
            }
            true
        });
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        match result {
            Ok(()) => {
                card.topics = Topics::open(&card.id);
                card.topics.undo = removed;
                card.book = self.assistants.notes.memory.inspect();
                window.focus(&card.focus, cx);
            }
            Err(Error::Changed) => {
                card.topics.close();
                self.notes_reload();
                if let Some(card) = self.assistants.notes.card.as_mut() {
                    card.topics.problem = Some(tr!("Memory changed. Check the topics and Project access, then try again.").into());
                    window.focus(&card.focus, cx);
                }
            }
            Err(error) => {
                card.topics.problem = Some(match error {
                    Error::Duplicate => tr!("Choose a different topic name."),
                    Error::Invalid => tr!("Use 1 to 48 characters on one line."),
                    _ => tr!("Couldn’t save topics. Check storage and try again."),
                }.to_string());
            }
        }
        cx.notify();
    }

    fn review_tidy(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        let Ok(at) = anchor_of(&card.base, &card.id, card.project()) else { return };
        let days = card.review_settings.as_ref().map_or(crate::assistant_memory::book::review::DEFAULT_DAYS,
            |prefs| prefs.threshold(at.project().as_str()));
        let draft = TidyDraft::analyze(&card.book, at, card.topics.index.groups(), crate::manager_notes::now(), days);
        if draft.review().next().is_some() {
            card.topics.panel = Some(Panel::Tidy(Rc::new(draft), 0));
            card.topics.problem = None;
        } else {
            card.topics.problem = Some(tr!("No decisions need tidying.").into());
        }
        cx.notify();
    }

    fn apply_tidy_item(&mut self, draft: &Rc<TidyDraft>, index: usize, all: bool, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(selected) = card.topics.panel.as_ref().and_then(|panel| panel.selection(draft, index, all)) else { return };
        let result = self.assistants.notes.memory.apply_tidy(draft, &selected, |book| {
            let at = anchor_of(&self.assistants.store.inspect(), &card.id, card.project())?;
            let topics = Index::from_book(book, &card.id).map_err(|_| Fault::Stale { revision: book.revision() })?;
            Ok((at, topics.groups()))
        });
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.topics.close();
        }
        self.assistants.forget_decisions();
        self.notes_reload();
        self.watch_topic(cx);
        self.review_front(cx);
        self.mend_waiting_hand_offs();
        if let Err(fault) = result && let Some(card) = self.assistants.notes.card.as_mut() {
            let recovery = if matches!(fault, Fault::Disk(_)) {
                tr!("Check the memory folder for a .salvage file. Recovery may have failed.")
            } else {
                tr!("The draft was saved in a .salvage file beside your decisions. Review again before applying.")
            };
            card.fault = Some(format!("{} {recovery}", fault_words(&fault)));
        }
        cx.notify();
    }

    pub(in super::super) fn tidy_preview(&self, draft: &TidyDraft, index: usize) -> Vec<gpui_kit::AnyElement> {
        let Some((row, action)) = draft.review().nth(index) else { return Vec::new() };
        let description = match action {
            Action::RetireDuplicate(keep) => tr_f!("Retire duplicate and keep “{keep}”", keep = keep),
            Action::Move(name) => tr_f!("Move to “{topic}”", topic = name),
            Action::Stale => tr!("Flag as stale").to_string(),
            Action::Superseded(new) => tr_f!("Flag for review. A newer decision says “{new}”", new = new),
            Action::Conflict(new) => tr_f!("Flag a possible conflict with “{new}”", new = new),
        };
        vec![self.notes_words(&row.text, "assistant-notes-tidy-text".into()), Self::notes_line(description, self.theme.text_dim)]
    }

    fn topic_cancel(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.notes_button("assistant-notes-topic-cancel".into(), tr!("Cancel"), widgets::Kind::Quiet, cx, |this, window, cx| {
            if let Some(card) = this.assistants.notes.card.as_mut() {
                card.topics.close();
                window.focus(&card.focus, cx);
            }
            cx.notify();
        })
    }

    pub(in super::super) fn topic_tools(&self, card: &Card, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        use widgets::Kind;
        let mut line = div().w_full().flex().flex_wrap().items_center().gap(px(design::XS));
        if card.topics.failed {
            line = line.child(Self::notes_line(tr!("Can’t read topics. Decisions are shown without groups.").into(), self.theme.warn))
                .child(self.notes_button("assistant-notes-topic-retry".into(), tr!("Retry"), Kind::Secondary, cx, |this, _, cx| {
                    if let Some(card) = this.assistants.notes.card.as_mut() {
                        card.topics = Topics::open(&card.id);
                    }
                    cx.notify();
                }));
        } else {
            match &card.topics.panel {
                None => {
                    line = line.child(self.notes_button("assistant-notes-tidy".into(), tr!("Review tidy-up"), Kind::Secondary, cx,
                        |this, _, cx| this.review_tidy(cx)))
                        .child(self.notes_button("assistant-notes-journal".into(), tr!("Change journal"), Kind::Secondary, cx,
                            |this, window, cx| this.show_memory_journal(window, cx)));
                    if let Some(previous) = &card.topics.undo {
                        let restore = previous.clone();
                        line = line.child(self.notes_button("assistant-notes-topic-undo".into(), tr!("Undo"), Kind::Secondary, cx,
                            move |this, window, cx| this.commit_topic(Change::Restore(restore.clone()), window, cx)));
                    }
                    line = line.child(self.notes_button("assistant-notes-topic-new".into(), tr!("New topic"), Kind::Secondary, cx,
                        |this, window, cx| this.topic_editor(None, window, cx)));
                }
                Some(Panel::Name(_, field, _typing)) => {
                    line = line.child(div().flex_1().min_w_0().child(self.notes_well(field, "assistant-notes-topic-name", window, cx)))
                        .child(self.notes_button("assistant-notes-topic-save".into(), tr!("Save"), Kind::Primary, cx,
                            |this, window, cx| this.save_topic_name(window, cx)))
                        .child(self.topic_cancel(cx));
                }
                Some(Panel::Remove(name)) => {
                    let old = name.clone();
                    line = line.child(Self::notes_line(tr_f!("Remove “{topic}” across Projects? Its decisions will move to Ungrouped.", topic = name), self.theme.warn))
                        .child(self.notes_button("assistant-notes-topic-confirm".into(), tr!("Remove topic"), Kind::Primary, cx,
                            move |this, window, cx| this.commit_topic(Change::Remove(old.clone()), window, cx)))
                        .child(self.topic_cancel(cx));
                }
                Some(Panel::Journal(_)) => {
                    line = line.child(div().flex_1().min_w_0().child(self.notes_well(&card.draft, "assistant-notes-restore-text", window, cx)))
                        .child(self.notes_button("assistant-notes-restore".into(), tr!("Restore decision"), Kind::Primary, cx,
                            |this, window, cx| this.notes_save_draft(window, cx)))
                        .child(self.topic_cancel(cx));
                }
                Some(Panel::Tidy(draft, index)) => {
                    let i = *index;
                    let count = draft.review().count();
                    let shown = draft.clone();
                    line = line.child(Self::notes_line(format!("{} / {count}", i + 1), self.theme.text_dim))
                        .child(self.notes_button("assistant-notes-tidy-apply".into(), tr!("Apply"), Kind::Primary, cx,
                            move |this, _, cx| this.apply_tidy_item(&shown, i, false, cx)));
                    for (probe, label, next) in [
                        ("assistant-notes-tidy-prev", tr!("Previous"), i.checked_sub(1)),
                        ("assistant-notes-tidy-next", tr!("Next"), (i + 1 < count).then_some(i + 1)),
                    ] {
                        let Some(next) = next else { continue };
                        let shown = draft.clone();
                        line = line.child(self.notes_button(probe.into(), label, Kind::Secondary, cx, move |this, _, cx| {
                            if let Some(card) = this.assistants.notes.card.as_mut()
                                && let Some(Panel::Tidy(current, at)) = &mut card.topics.panel
                                && Rc::ptr_eq(current, &shown) && *at == i {
                                *at = next;
                                cx.notify();
                            }
                        }));
                    }
                    if count > 1 && i + 1 == count {
                        let shown = draft.clone();
                        line = line.child(self.notes_button("assistant-notes-tidy-all".into(), tr!("Apply all"), Kind::Secondary, cx,
                            move |this, _, cx| this.apply_tidy_item(&shown, i, true, cx)));
                    }
                    line = line.child(self.topic_cancel(cx));
                }
                Some(Panel::Move(..)) => line = line.child(self.topic_cancel(cx)),
            }
        }
        div().flex().flex_col().child(line).children(card.topics.problem.as_ref().map(|message| Self::notes_line(message.clone(), self.theme.warn))).into_any_element()
    }

    pub(in super::super) fn topic_heading(&self, card: &Card, name: Option<&str>, at: usize, count: usize, manage: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let label = format!("{} · {count}", name.unwrap_or(tr!("Ungrouped")));
        let mut line = div().flex().items_center().gap(px(design::XS));
        let resume = card.topics.ready() && card.edit.is_none() && card.clearing.is_none()
            && card.recovery_row.as_ref().is_some_and(|id| card.topics.index.group(id) == name);
        if (manage || resume) && let Some(name) = name {
            let topic = name.to_owned();
            let owner = card.id.clone();
            let project = card.project().cloned();
            let open = format!("assistant-notes-topic-open-{at}");
            let button = div().id(SharedString::from(open.clone())).min_w_0().flex_1().cursor_pointer()
                .child(self.notes_words(&label, format!("assistant-notes-topic-heading-{at}")))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if let Some(card) = this.assistants.notes.card.as_mut()
                        && card.id == owner && card.project() == project.as_ref() && card.topics.ready()
                        && card.view == View::Decisions && card.edit.is_none() && card.clearing.is_none()
                    {
                        card.topics.document = Some(topic.clone());
                        window.focus(&card.focus, cx);
                        this.reload_topic_rows(cx);
                        cx.notify();
                    }
                }));
            let stop = self.assistants.stop_of(&open, cx);
            line = line.child(probe::named(controls::key_stop(button, &stop, open.clone(), &self.theme), move || open));
            if !manage { return line.into_any_element(); }
            let old = name.to_string();
            let remove = old.clone();
            line = line.child(self.notes_button(format!("assistant-notes-topic-rename-{at}"), tr!("Rename"), widgets::Kind::Quiet, cx,
                move |this, window, cx| this.topic_editor(Some(old.clone()), window, cx)))
                .child(self.notes_button(format!("assistant-notes-topic-remove-{at}"), tr!("Remove topic"), widgets::Kind::Quiet, cx,
                    move |this, _, cx| {
                        if let Some(card) = this.assistants.notes.card.as_mut() {
                            card.topics.panel = Some(Panel::Remove(remove.clone()));
                            cx.notify();
                        }
                    }));
        } else {
            line = line.child(div().min_w_0().flex_1().child(self.notes_words(&label, format!("assistant-notes-topic-heading-{at}"))));
        }
        line.into_any_element()
    }

    pub(in super::super) fn topic_targets(&self, card: &Card, one: &Decision, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut acts = Vec::new();
        for (at, target) in std::iter::once(None).chain(card.topics.index.names.iter().map(Some)).enumerate() {
            if target.map(String::as_str) == card.topics.index.group(&one.id) {
                continue;
            }
            let change = Change::Move(one.id.clone(), target.cloned());
            let label = target.map_or(tr!("Ungrouped"), String::as_str).to_owned();
            acts.push(self.notes_button(format!("assistant-notes-topic-target-{at}"), label, widgets::Kind::Secondary, cx,
                move |this, window, cx| this.commit_topic(change.clone(), window, cx)));
        }
        // Keep the single Cancel in the footer even if the selected row is filtered out.
        acts
    }
}

impl Workspace {
    // Navigation must not quarantine a damaged book or reset an unrelated
    // pending topic undo. Preserve the card's Project, query and draft.
    pub(in super::super) fn reload_topic_rows(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        card.base = Rc::new(self.assistants.store.inspect());
        card.book = self.assistants.notes.memory.inspect();
        let mut next = Topics::open(&card.id);
        next.document = card.topics.document.take();
        if next.index == card.topics.index && !next.failed {
            next.undo = card.topics.undo.take();
        }
        card.topics = next;
        card.removing = None;
        card.choosing = None;
        self.open_markdown(false);
        self.watch_topic(cx);
    }

    pub(in super::super) fn leave_topic(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(card) = self.assistants.notes.card.as_mut() {
            if card.edit.is_some() { return; }
            card.topics.document = None;
        }
        self.reload_topic_rows(cx);
        let Some(card) = self.assistants.notes.card.as_mut() else { return };
        if anchor_of(&card.base, &card.id, card.project()).is_err() {
            self.leave_assistant_notes(window, cx);
            return;
        }
        window.focus(&card.focus, cx);
        cx.notify();
    }

    pub(in super::super) fn topic_back(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        self.notes_button("assistant-notes-topic-back".into(), tr!("Back"), widgets::Kind::Secondary, cx, |this, window, cx| {
            this.leave_topic(window, cx);
        })
    }

    pub(in super::super) fn topic_document(&self, card: &Card, name: &str, window: &Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut out = Vec::new();
        let Some(rows) = self.current_topic(card, name) else {
            if card.edit.is_some() {
                out.push(self.notes_button("assistant-notes-topic-cancel-edit".into(), tr!("Cancel"), widgets::Kind::Quiet, cx,
                    |this, window, cx| this.notes_end_edit(window, cx)));
            }
            out.push(Self::notes_line(tr!("Topic unavailable. Check Project access and reload.").into(), self.theme.warn));
            let generation = card.base.clone();
            out.push(self.notes_button("assistant-notes-topic-reload".into(), tr!("Retry"), widgets::Kind::Secondary, cx, move |this, window, cx| {
                let Some(card) = this.assistants.notes.card.as_ref() else { return };
                if !Rc::ptr_eq(&generation, &card.base) || card.topics.document.is_none() { return; }
                if card.edit.is_some() {
                    this.keep_topic_draft(window, cx);
                }
                this.reload_topic_rows(cx);
                cx.notify();
            }));
            return out;
        };
        let label = format!("{name} · {}", rows.len());
        let mut header = div().flex_none().flex().flex_wrap().items_center().gap(px(design::XS))
            .child(div().min_w_0().flex_1().child(self.notes_words(&label, "assistant-notes-topic-title".into())));
        let can_review = card.can_review_topic() && !rows.is_empty() && card.edit.is_none() && card.removing.is_none() && card.choosing.is_none();
        let markdown = can_review.then(|| topic_markdown(name, &rows)).flatten();
        let blocked = can_review && markdown.is_none();
        if let Some(project) = card.project().cloned()
            && card.recovery.is_none()
            && let Some(markdown) = markdown
        {
            let topic = name.to_owned();
            let owner = card.id.clone();
            let seen = card.book.revision();
            header = header.child(self.notes_button("assistant-notes-topic-copy".into(), tr!("Copy as Markdown"), widgets::Kind::Secondary, cx,
                move |this, _, cx| {
                    let Some(card) = this.assistants.notes.card.as_ref() else { return };
                    if card.view != View::Decisions || card.book.revision() != seen || card.id != owner || card.project() != Some(&project)
                        || card.topics.document.as_ref() != Some(&topic) || card.edit.is_some() || card.topics.panel.is_some()
                    {
                        return;
                    }
                    if this.current_topic(card, &topic).and_then(|rows| topic_markdown(&topic, &rows)).as_ref() == Some(&markdown) {
                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(markdown.clone()));
                    }
                    cx.notify();
                }));
        }
        out.push(header.into_any_element());
        if card.topics.conflict && card.edit.is_some() {
            let generation = card.base.clone();
            out.push(self.notes_button("assistant-notes-topic-reload".into(), tr!("Keep draft and reload"), widgets::Kind::Secondary, cx,
                move |this, window, cx| {
                    let Some(card) = this.assistants.notes.card.as_ref() else { return };
                    if !Rc::ptr_eq(&generation, &card.base) || card.topics.document.is_none() || card.edit.is_none() { return; }
                    this.keep_topic_draft(window, cx);
                    this.reload_topic_rows(cx);
                    cx.notify();
                }));
        }
        if card.topics.conflict {
            let warning = Self::notes_line(tr!("The file or Memory changed. No edits were applied.").into(), self.theme.warn);
            out.push(probe::named(div().child(warning), || "assistant-notes-topic-conflict".into()).into_any_element());
        }
        if let Some(preview) = &card.topics.preview {
            let cancel = preview.clone();
            let mut actions = div().flex().flex_wrap().gap(px(design::XS))
                .child(self.notes_button("assistant-notes-topic-cancel-review".into(), tr!("Cancel"), widgets::Kind::Secondary, cx,
                    move |this, window, cx| {
                        if let Some(card) = this.assistants.notes.card.as_mut()
                            && cancel.active(card.topics.preview.as_ref(), card.topics.disk.as_ref())
                        {
                            card.topics.preview = None;
                            window.focus(&card.focus, cx);
                            cx.notify();
                        }
                    }));
            let disk = &preview.source;
            if can_review && disk.active(card) && let Some(edits) = &disk.snapshot.edits
                && edits.iter().all(|(position, _)| *position < rows.len())
            {
                for (position, words) in edits {
                    let (at, one) = &rows[*position];
                    let rule = if one.required { tr!("Required") } else { tr!("Optional") };
                    let scope = match &one.reach {
                        Reach::Project => tr!("All agents in this Project").to_string(),
                        Reach::Agent { agent } => tr_f!("Only for {agent}", agent = agent_name(agent)),
                    };
                    out.push(Self::notes_line(format!("{rule} · {scope}"), self.theme.text_dim));
                    out.push(Self::notes_line(tr!("Current decision").into(), self.theme.text_dim));
                    out.push(self.notes_words(&one.text, format!("assistant-notes-topic-current-{at}")));
                    out.push(Self::notes_line(tr!("Proposed replacement").into(), self.theme.warn));
                    out.push(self.notes_words(words, format!("assistant-notes-topic-disk-{at}")));
                }
                let reviewed = preview.clone();
                actions = actions.child(self.notes_button("assistant-notes-topic-apply".into(), tr!("Confirm disk edits"), widgets::Kind::Primary, cx,
                    move |this, _, cx| this.confirm_disk_edits(&reviewed, cx)));
            }
            out.push(actions.into_any_element());
            return out;
        }
        if card.topics.file.is_some() && can_review && !blocked {
            let generation = card.base.clone();
            let mut tools = div().flex().flex_wrap().items_center().gap(px(design::XS))
                .child(self.notes_button("assistant-notes-topic-reload".into(), tr!("Reload"), widgets::Kind::Secondary, cx,
                    move |this, _, cx| {
                        let Some(card) = this.assistants.notes.card.as_ref() else { return };
                        if !Rc::ptr_eq(&generation, &card.base) || card.topics.document.is_none() || card.edit.is_some()
                            || card.topics.preview.is_some() || card.view != View::Decisions { return; }
                        this.reload_topic_rows(cx);
                        cx.notify();
                    }));
            let shown = card.topics.file.as_ref().and_then(|result| result.as_ref().ok())
                .or_else(|| card.topics.disk.as_ref().map(|disk| &disk.file));
            if let Some(shown) = shown.cloned() {
                tools = tools.child(self.notes_button("assistant-notes-topic-path".into(), tr!("Copy path"), widgets::Kind::Quiet, cx,
                    move |this, _, cx| {
                        let Some(card) = this.assistants.notes.card.as_ref() else { return };
                        if card.view == View::Decisions && card.topics.document.as_deref().and_then(|topic| this.current_topic(card, topic)).is_some()
                            && (matches!(&card.topics.file, Some(Ok(now)) if Rc::ptr_eq(now, &shown))
                                || card.topics.disk.as_ref().is_some_and(|disk| Rc::ptr_eq(&disk.file, &shown)))
                            && let Ok(location) = shown.location()
                            && let Some(path) = location.to_str()
                        {
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(path.to_owned()));
                        }
                    }));
            }
            if matches!(&card.topics.file, Some(Err(error)) if error.kind() == std::io::ErrorKind::NotFound) {
                out.push(Self::notes_line(tr!("File missing. Reload to recover the topic from Memory.").into(), self.theme.warn));
            } else if matches!(card.topics.file, Some(Ok(_))) {
                out.push(Self::notes_line(tr!("Private Markdown").into(), self.theme.text_dim));
            } else {
                out.push(Self::notes_line(tr!("Private Markdown unavailable or changed on disk.").into(), self.theme.warn));
            }
            if let Some(disk) = &card.topics.disk {
                let reset = disk.clone();
                tools = tools.child(self.notes_button("assistant-notes-topic-reset".into(), tr!("Rebuild from Memory"), widgets::Kind::Secondary, cx,
                    move |this, _, cx| {
                        if this.assistants.notes.card.as_ref().is_some_and(|card| reset.active(card) && card.topics.preview.is_none()) {
                            this.open_markdown(true);
                            this.watch_topic(cx);
                            cx.notify();
                        }
                    }));
                out.push(Self::notes_line(tr!("Rebuilding keeps the disk file in a private recovery folder beside the topic.").into(), self.theme.text_dim));
                if disk.snapshot.edits.is_some() {
                    let before = disk.clone();
                    tools = tools.child(self.notes_button("assistant-notes-topic-review".into(), tr!("Review changes"), widgets::Kind::Secondary, cx,
                        move |this, _, cx| this.review_disk_edits(&before, cx)));
                } else {
                    out.push(Self::notes_line(tr!("Keep the headings and edit only indented decision text. Check the length and sensitive content, then reload.").into(), self.theme.warn));
                }
            }
            out.push(tools.into_any_element());
        }
        if let Some(edit) = &card.edit
            && let Some(one) = card.book.get(&edit.id)
            && rows.iter().any(|(_, row)| row.id == edit.id && row.revision == edit.seen)
        {
            out.push(Self::notes_line(tr!("Current decision").into(), self.theme.text_dim));
            out.push(self.notes_words(&one.text, "assistant-notes-topic-before".into()));
            if let Some(review) = &card.topics.review {
                out.push(Self::notes_line(tr!("Proposed replacement").into(), self.theme.warn));
                out.push(self.notes_words(&review.words, "assistant-notes-topic-after".into()));
            }
        }
        if blocked {
            out.push(Self::notes_line(tr!("Copy requires approved decisions without sensitive text.").into(), self.theme.text_dim));
        }
        if rows.is_empty() {
            out.push(Self::notes_line(tr!("No decisions in this topic for this Project.").into(), self.theme.text_dim));
        }
        if let Some(words) = &card.recovery {
            out.push(Self::notes_line(tr!("Your unsaved edit").into(), self.theme.warn));
            out.push(self.notes_words(words, "assistant-notes-recovery-text".into()));
            if let Some(id) = &card.recovery_row
                && rows.iter().any(|(_, one)| one.id == *id && one.is_accepted())
                && matches!(card.topics.file, Some(Ok(_)))
            {
                let row = id.clone();
                out.push(self.notes_button("assistant-notes-topic-resume".into(), tr!("Resume edit"), widgets::Kind::Secondary, cx,
                    move |this, window, cx| this.resume_topic_edit(&row, window, cx)));
            }
        }
        out.extend(rows.into_iter().map(|(at, one)| {
            div().flex_none().w_full().child(self.notes_decision(card, at, one, window, cx)).into_any_element()
        }));
        out
    }
}
