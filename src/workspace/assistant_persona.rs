//! A draft belongs to the assistant that opened it, even if another pane becomes current.
mod recovery;
use recovery::Original;
use super::*;
use gpui_kit::{AnyElement, Focusable};
use gpui_kit::component::{Sizable as _, input::{InputEvent, Textarea, TextareaState}};
use crate::assistants::{Fault, id::AssistantId};
use crate::controls::{self, FieldState};
use crate::design::{self, card};
use crate::field::Field;
use crate::keymap::modes;

type Owner = (AssistantId, u64, String, crate::assistants::record::Scope, Option<u64>);
pub(super) type Previous = recovery::Previous<Owner>;

struct SoulEditor {
    doc: soul::Document,
    area: Entity<TextareaState>,
    generation: u64,
    _typing: gpui_kit::Subscription,
}

impl SoulEditor {
    fn dirty(&self, cx: &gpui_kit::App) -> bool {
        self.area.read(cx).value().as_ref() != self.doc.text.as_str()
    }
}

pub(super) struct Persona {
    soul: Option<SoulEditor>,
    discard_soul: Option<String>,
    opened: crate::assistants::record::Assistant,
    id: AssistantId,
    original: Original,
    role: Entity<Field>,
    rules: Entity<Field>,
    focus: FocusHandle,
    preview: Option<Original>,
    conflict: bool,
    undo: Option<Original>,
    discard: Option<Original>,
    _typing: [gpui_kit::Subscription; 2],
    error: Option<String>,
}

impl From<&crate::assistants::record::Assistant> for Original {
    fn from(one: &crate::assistants::record::Assistant) -> Self {
        Self { name: one.name.clone(), role: one.role.clone(), rules: one.conversation_rules.clone() }
    }
}

impl Persona {
    fn owner(&self) -> Owner {
        (self.id.clone(), self.opened.made, self.opened.host.clone(), self.opened.scope.clone(), self.opened.restored_revision)
    }

    fn can_restore(&self, previous: &Previous, cx: &gpui_kit::App) -> bool {
        self.preview.is_none() && self.undo.is_none() && previous.available(&self.owner(), self.opened.revision, &self.original)
            && self.role.read(cx).text() == self.original.role.as_str()
            && self.rules.read(cx).text() == self.original.rules.as_str()
    }
}

impl Workspace {
    pub(super) fn persona_type(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.assistants.persona.as_ref().filter(|form| form.preview.is_none()) else { return };
        if let Some(editor) = &form.soul && editor.area.focus_handle(cx).is_focused(window) {
            let value = format!("{}{text}", editor.area.read(cx).value());
            editor.area.update(cx, |input, cx| input.set_value(value, window, cx));
            return;
        }
        if let Some(field) = [&form.role, &form.rules].into_iter().find(|field| field.read(cx).focus.is_focused(window)) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
        }
    }

    pub(super) fn assistant_persona(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else { return };
        self.open_persona(tie.assistant, window, cx);
    }

    pub(super) fn open_persona(&mut self, id: AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.sheet.is_some() { return }
        self.begin_persona(id, window, cx);
    }

    pub(super) fn open_sheet_soul(&mut self, id: AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_persona(id, window, cx);
        if let Some(form) = &self.assistants.persona {
            let focus = form.soul.as_ref().map_or_else(|| form.focus.clone(), |editor| editor.area.focus_handle(cx));
            window.focus(&focus, cx);
        }
    }

    fn begin_persona(&mut self, id: AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.assistants.persona.is_some() || self.assistants.notes.card.as_ref().is_some_and(|card| card.id != id) {
            return;
        }
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(&id).filter(|one| one.is_active()) else {
            if self.assistants.notes.card.is_some() {
                self.notes_reload();
                cx.notify();
            }
            return;
        };
        let theme = self.theme;
        let make = |hint: &'static str, text: &str, window: &mut Window, cx: &mut Context<Self>| {
            let field = cx.new(|cx| Field::new(hint, theme, 13.0, window, cx));
            field.update(cx, |field, cx| field.preset(text, window, cx));
            field
        };
        let role = make(tr!("What should it do?"), &one.role, window, cx);
        let rules = make(tr!("Reply instructions (optional)"), &one.conversation_rules, window, cx);
        // The restore action and discard warning depend on both live fields.
        let typing = [&role, &rules].map(|field| {
            cx.subscribe(field, |this, source, _: &crate::field::FieldEvent, cx| {
                let Some(form) = this.assistants.persona.as_mut() else { return };
                if source.entity_id() != form.role.entity_id() && source.entity_id() != form.rules.entity_id() { return }
                if form.discard.take().is_some() {
                    form.error = None;
                }
                cx.notify();
            })
        });
        window.focus(&role.read(cx).focus.clone(), cx);
        probe::forget_named("assistant-notes");
        let soul = soul::Document::open(&self.assistants.store, one).ok().map(|doc| {
            let area = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(3, 10).submit_on_enter(false));
            area.update(cx, |input, cx| input.set_value(doc.text.clone(), window, cx));
            let typing = cx.subscribe(&area, |this, source, event: &InputEvent, cx| {
                if !matches!(event, InputEvent::Change) { return }
                if let Some(form) = this.assistants.persona.as_mut()
                    && form.soul.as_ref().is_some_and(|s| s.area.entity_id() == source.entity_id())
                {
                    form.discard_soul = None;
                    form.discard = None;
                    cx.notify();
                }
            });
            SoulEditor { doc, area, generation: 0, _typing: typing }
        });
        self.assistants.persona = Some(Persona {
            soul, discard_soul: None,
            opened: one.clone(),
            id, original: Original::from(one), role, rules, _typing: typing,
            focus: cx.focus_handle(), preview: None, conflict: false, undo: None, discard: None, error: None,
        });
        cx.notify();
    }

    fn close_persona(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.assistants.persona.take() else { return };
        probe::forget_named("persona-");
        probe::forget_named("assistant-notes-instructions");
        if let Some(sheet) = &self.assistants.sheet {
            window.focus(&sheet.focus, cx);
        } else if self.assistants.notes.card.as_ref().is_some_and(|card| card.id == form.id) {
            self.resume_persona_notes(window, cx);
        } else {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    fn escape_persona(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.assistants.persona.as_mut() else { return };
        if form.preview.is_some() {
            self.persona_review(false, window, cx);
            return;
        }
        let role = form.role.read(cx).text();
        let rules = form.rules.read(cx).text();
        let draft = form.soul.as_ref().filter(|s| s.dirty(cx)).map(|s| s.area.read(cx).value().to_string());
        if form.original.needs_confirmation(role, rules, form.discard.as_ref()) || draft != form.discard_soul {
            form.discard_soul = draft;
            form.discard = Some(Original {
                name: form.original.name.clone(),
                role: role.to_owned(),
                rules: rules.to_owned(),
            });
            form.error = Some(tr!("Press Escape again to discard your edits.").to_owned());
            cx.notify();
            return;
        }
        self.close_persona(window, cx);
    }

    fn persona_review(&mut self, review: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.assistants.persona.as_mut() else { return };
        probe::forget_named("persona-");
        probe::forget_named("assistant-notes-instructions");
        form.error = None;
        form.discard = None;
        form.preview = None;
        if review {
            if form.soul.as_ref().is_some_and(|s| s.dirty(cx)) {
                form.error = Some(tr!("Save SOUL.md before reviewing the profile.").into());
                cx.notify();
                return;
            }
            match crate::assistants::persona_save::preview(form.role.read(cx).text(), form.rules.read(cx).text()) {
                Ok((role, rules)) => {
                    form.preview = Some(Original { name: form.original.name.clone(), role, rules });
                }
                Err(fault) => {
                    form.error = Some(super::assistant_sheet::fault_words(&fault));
                    cx.notify();
                    return;
                }
            }
            window.focus(&form.focus, cx);
        } else {
            window.focus(&form.rules.read(cx).focus.clone(), cx);
        }
        cx.notify();
    }

    fn save_persona(&mut self, owner: &Owner, seen: u64, reviewed: &Original, window: &mut Window, cx: &mut Context<Self>) {
        // A delayed press must only commit the values that were on that button's frame.
        if self.machine.is_some() { return }
        let Some(form) = self.assistants.persona.as_mut().filter(|form| {
            reviewed.still_reviewed(owner, seen, &form.owner(), form.opened.revision, form.preview.as_ref())
        }) else { return };
        let Some(mut draft) = form.preview.take() else { return };
        let result = crate::assistants::persona_save::commit(&self.assistants.store, &form.opened, draft.role.clone(), &draft.rules);
        match result {
            Ok(revision) => {
                if revision != form.opened.revision {
                    self.assistants.previous_persona = crate::assistants::persona_save::reviewed_fields(&form.opened).map(|_| Previous {
                        id: form.owner(),
                        revision,
                        values: form.original.clone(),
                        committed: draft,
                    });
                }
                self.assistants.forget();
                self.mend_waiting_hand_offs();
                self.close_persona(window, cx);
                cx.refresh_windows();
            }
            Err(fault) => {
                let message = if matches!(fault, Fault::Stale { .. }) {
                    let current = self.assistants.store.read();
                    if let Some(one) = current.get(&form.id).filter(|one| one.is_active()) {
                        // A replacement may reuse an id. Never rebase a private
                        // draft onto another owner or a different Project scope.
                        if !crate::assistants::persona_save::same_owner(&form.opened, one) {
                            tr!("The assistant or its Project changed. Copy your edits and reopen the profile.").to_owned()
                        } else {
                            let latest = Original::from(one);
                            form.opened = one.clone();
                            form.conflict = form.original.reconcile(&mut draft, &latest);
                            form.original = latest;
                            form.undo = None;
                            form.role.update(cx, |field, cx| field.preset(&draft.role, window, cx));
                            form.rules.update(cx, |field, cx| field.preset(&draft.rules, window, cx));
                            if form.conflict {
                                tr!("Another edit overlaps yours. Compare the saved values before saving your draft.").to_owned()
                            } else {
                                tr!("Other settings changed. Review your edits and save again.").to_owned()
                            }
                        }
                    } else {
                        tr!("That assistant is not there any more").to_owned()
                    }
                } else {
                    super::assistant_sheet::fault_words(&fault)
                };
                self.persona_review(false, window, cx);
                if let Some(form) = self.assistants.persona.as_mut() {
                    form.error = Some(message);
                }
            }
        }
    }

    fn commit_soul(&mut self, editor: gpui_kit::EntityId, generation: u64, restore: Option<usize>,
        window: &mut Window, cx: &mut Context<Self>)
    {
        if self.machine.is_some() { return }
        let Some(form) = self.assistants.persona.as_mut().filter(|f| f.preview.is_none()) else { return };
        let Some(soul) = form.soul.as_mut().filter(|s| s.area.entity_id() == editor && s.generation == generation) else { return };
        let draft = soul.area.read(cx).value().to_string();
        let store = &self.assistants.store;
        let result = match restore {
            Some(_) if draft != soul.doc.text => return,
            Some(index) => soul.doc.restore(store, &form.opened, index),
            None => soul.doc.save(store, &form.opened, &draft),
        };
        form.error = match result {
            Ok(()) => {
                soul.generation += 1;
                if restore.is_some() {
                    soul.area.update(cx, |input, cx| input.set_value(soul.doc.text.clone(), window, cx));
                }
                form.discard_soul = None;
                None
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists =>
                Some(tr!("SOUL.md changed. Copy your draft and reopen the profile.").into()),
            Err(error) => Some(crate::io_words::why(&error)),
        };
        cx.notify();
    }

    pub(super) fn render_soul_section(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let form = self.assistants.persona.as_ref().filter(|f| f.preview.is_none())?;
        let theme = self.theme;
        let inline = self.assistants.sheet.is_some();
        let mut section = div().flex_none().flex().flex_col().gap(px(controls::MD))
            .when(!inline, |body| body.child(card::caption(&theme, tr!("Persona · SOUL.md"))));
        let Some(soul) = &form.soul else {
            return Some(section.child(card::sub(theme.text_dim).child(tr!("SOUL.md is unavailable in this assistant’s home."))).into_any_element());
        };
        let editor = soul.area.entity_id();
        let generation = soul.generation;
        let state = if soul.area.focus_handle(cx).is_focused(window) { FieldState::Focused } else { FieldState::Rest };
        let well = controls::field_well(&theme, state).h_auto().min_h(px(72.0)).py(px(design::XS))
            .child(div().min_w_0().flex_1().font_family(SharedString::from(self.config.font.code_mono().to_string()))
                .child(Textarea::new(&soul.area).xsmall().appearance(false).bordered(false).text_size(px(13.0)).line_height(px(18.0))));
        section = section.child(probe::named(well, || "persona-soul".into()));
        if soul.dirty(cx) {
            if inline { return Some(section.into_any_element()) }
            let save = widgets::button("persona-soul-save", tr!("Save persona"), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.commit_soul(editor, generation, None, window, cx)));
            section = section.child(probe::named(save, || "persona-soul-save".into()));
        } else if !soul.doc.revisions.is_empty() {
            let zone = crate::zone::Zone::local();
            let mut rows = Vec::new();
            for (index, revision) in soul.doc.revisions.iter().enumerate() {
                let stamp = super::assistant_notes_background::precise_time(&zone, revision.at as i64);
                let preview = revision.text.lines().find(|line| !line.trim().is_empty()).unwrap_or(tr!("Empty"));
                let preview = crate::graphemes::head(preview, 52);
                let button = controls::chip(("persona-soul-restore", index), tr!("Restore"), theme).on(design::Tone::Floating)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.commit_soul(editor, generation, Some(index), window, cx)));
                rows.push(card::row(&theme, stamp, Some(preview.to_owned()),
                    probe::named(button, move || format!("persona-soul-restore-{index}"))).into_any_element());
            }
            section = section.child(card::section(card::caption(&theme, tr!("History")), card::rows(&theme, rows)));
        }
        Some(section.into_any_element())
    }

    /// Keep the Access lease and its scroll position while the document owns the keyboard.
    pub(super) fn render_sheet_soul(&self, size: (f32, f32), window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let form = self.assistants.persona.as_ref()?;
        let theme = self.theme;
        let back = controls::small_button("persona-back", assets::ARROW_LEFT, theme).on(design::Tone::Floating)
            .tip(tr!("Back"), None).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.escape_persona(window, cx);
            }));
        let head = div().flex_none().flex().items_center().gap(px(design::SM))
            .child(probe::named(back, || "persona-back".into())).child(card::head(&theme, tr!("SOUL.md"), []));
        let body = div().id("persona-body").min_h_0().flex_1().overflow_y_scroll().child(self.render_soul_section(window, cx)?);
        let save = form.soul.as_ref().map(|soul| {
            let editor = soul.area.entity_id();
            let generation = soul.generation;
            let dirty = soul.dirty(cx);
            let button = widgets::button("persona-soul-save", tr!("Save"), widgets::Kind::Primary, theme)
                .when(!dirty, |b| b.opacity(controls::DISABLED).cursor_default())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if dirty { this.commit_soul(editor, generation, None, window, cx); }
                }));
            probe::named(button, || "persona-soul-save".into()).into_any_element()
        });
        let panel = self.bot_settings_frame(size).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(head).child(body)
            .children(form.error.as_ref().map(|error| probe::named(card::sub(theme.warn).child(error.clone()), || "persona-warning".into())))
            .child(card::foot(save));
        Some(div().id("persona-layer").absolute().top_0().left_0().size_full().occlude().bg(theme.scrim)
            .key_context(modes::ASSISTANT_SHEET).track_focus(&form.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    if !event.is_held { this.escape_persona(window, cx); }
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                window.prevent_default();
                this.escape_persona(window, cx);
            }))
            .child(probe::named(panel, || "assistant-sheet".into())).into_any_element())
    }

    pub(super) fn render_persona(&self, size: (f32, f32), window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(form) = self.assistants.persona.as_ref() else {
            probe::forget_named("persona-");
            return None;
        };
        if self.assistants.sheet.is_some() { return None }
        let theme = self.theme;
        let width = (size.0 - 24.0).clamp(0.0, 480.0);
        let top = self.bar_height() + design::LG;
        let mut body = div().id("persona-body").min_h_0().flex().flex_col().gap(px(controls::MD)).overflow_y_scroll()
            .child(card::head(&theme, form.original.name.clone(), [card::sub(theme.text_dim).child(if form.opened.scope.project().is_some() {
                tr!("Applies on the next message in each Thread of this Project only. Access stays the same.")
            } else {
                tr!("Applies on the next message in each Thread across all allowed Projects. This grants no access.")
            })]));
        // Names can repeat across Projects. Keep the owning folder visible during review too.
        if let Some(project) = form.opened.scope.project()
            && let Some(place) = form.opened.allowed.iter().find(|place| &place.project == project)
        {
            let folder = crate::graphemes::on_one_line(&place.root).into_owned();
            body = body.child(probe::named(card::sub(theme.text_dim).child(SharedString::from(folder)), || "persona-project".into()));
        }
        let invalid = crate::assistants::persona_save::reviewed_fields(&form.opened).is_none();
        if invalid {
            let warning = card::sub(theme.warn).child(tr!("The saved profile has invalid text. Review and save both fields to use it again."));
            body = body.child(probe::named(warning, || "persona-invalid".into()));
        }
        if form.preview.is_none() {
            body = body.child(card::sub(theme.text_dim).child(tr!("Use Decisions for Project instructions. Keep passwords and keys out.")));
        }
        let editor = form.role.entity_id();
        if self.assistants.previous_persona.as_ref().is_some_and(|previous| form.can_restore(previous, cx)) {
            let owner = form.owner();
            let seen = form.opened.revision;
            let previous = widgets::button("persona-previous", tr!("Review previous version"), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let Some(form) = this.assistants.persona.as_ref() else { return };
                    let Some(previous) = this.assistants.previous_persona.as_ref() else { return };
                    if form.role.entity_id() != editor || owner != form.owner() || seen != form.opened.revision || !form.can_restore(previous, cx) {
                        return;
                    }
                    form.role.update(cx, |field, cx| field.preset(&previous.values.role, window, cx));
                    form.rules.update(cx, |field, cx| field.preset(&previous.values.rules, window, cx));
                    this.persona_review(true, window, cx);
                }));
            body = body.child(probe::named(previous, || "persona-previous".into()));
        }
        for (label, field, id) in [(tr!("Role"), &form.role, "persona-role"), (tr!("Instructions for replies"), &form.rules, "persona-rules")] {
            body = body.child(card::label(&theme, label));
            let saved = if id == "persona-role" { &form.original.role } else { &form.original.rules };
            let shown = |text: &str| SharedString::from(if text.is_empty() { tr!("None") } else { text }.to_owned());
            if let Some(preview) = &form.preview {
                let value = if id == "persona-role" { &preview.role } else { &preview.rules };
                if !invalid && value != saved {
                    body = body.child(card::sub(theme.text_dim).child(tr!("Currently saved")).child(" · ").child(shown(saved)));
                }
                let line = card::sub(theme.text).child(shown(value));
                if id == "persona-rules" && self.assistants.notes.card.is_some() {
                    body = body.child(probe::named(line, || "assistant-notes-instructions".into()));
                } else {
                    body = body.child(line);
                }
            } else {
                if !invalid && form.conflict && field.read(cx).text() != saved.as_str() {
                    body = body.child(card::sub(theme.warn).child(tr!("Currently saved")).child(" · ").child(shown(saved)));
                }
                let focus = field.read(cx).focus.clone();
                let state = if focus.is_focused(window) { FieldState::Focused } else { FieldState::Rest };
                let well = controls::field_well(&theme, state).id(id).cursor_text()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |_, _: &MouseDownEvent, window, cx| window.focus(&focus, cx)))
                    .child(div().flex_1().min_w_0().child(field.clone()));
                body = body.child(probe::named(well, move || id.to_string()));
            }
        }
        if let Some(section) = self.render_soul_section(window, cx) { body = body.child(section); }
        if let Some(error) = &form.error {
            let warning = card::sub(theme.warn).child(SharedString::from(error.clone()));
            body = body.child(probe::named(warning, || "persona-warning".into()));
        }
        let cancel = widgets::button("persona-cancel", tr!("Cancel"), widgets::Kind::Quiet, theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if this.assistants.persona.as_ref().is_some_and(|form| form.role.entity_id() == editor) {
                    if this.assistants.persona.as_ref().and_then(|f| f.soul.as_ref()).is_some_and(|s| s.dirty(cx)) {
                        this.escape_persona(window, cx);
                    } else {
                        this.close_persona(window, cx);
                    }
                }
            }));
        let mut actions = vec![probe::named(cancel, || "persona-cancel".into()).into_any_element()];
        if form.preview.is_none() {
            let undo = form.undo.is_some() && form.role.read(cx).text() == form.original.role.as_str() && form.rules.read(cx).text() == form.original.rules.as_str();
            let label = if undo { tr!("Undo restore") } else { tr!("Restore saved") };
            let restore = widgets::button("persona-restore", label, widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let Some(form) = this.assistants.persona.as_mut().filter(|form| {
                        form.role.entity_id() == editor && form.preview.is_none()
                    }) else { return };
                    let saved = form.role.read(cx).text() == form.original.role && form.rules.read(cx).text() == form.original.rules;
                    if undo != (saved && form.undo.is_some()) {
                        cx.notify();
                        return;
                    }
                    if !saved {
                        form.undo = None;
                    }
                    let values = form.undo.take().unwrap_or_else(|| {
                        form.undo = Some(Original {
                            name: form.original.name.clone(),
                            role: form.role.read(cx).text().to_owned(),
                            rules: form.rules.read(cx).text().to_owned(),
                        });
                        form.original.clone()
                    });
                    form.role.update(cx, |field, cx| field.preset(&values.role, window, cx));
                    form.rules.update(cx, |field, cx| field.preset(&values.rules, window, cx));
                    form.discard = None;
                    form.error = None;
                    window.focus(&form.role.read(cx).focus.clone(), cx);
                    cx.notify();
                }));
            actions.push(probe::named(restore, || "persona-restore".into()).into_any_element());
        }
        if form.preview.is_some() {
            let back = widgets::button("persona-back", tr!("Back"), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if this.assistants.persona.as_ref().is_some_and(|form| form.role.entity_id() == editor && form.preview.is_some()) {
                        this.persona_review(false, window, cx);
                    }
                }));
            actions.push(probe::named(back, || "persona-back".into()).into_any_element());
        }
        let reviewed = form.preview.clone();
        let owner = form.owner();
        let seen = form.opened.revision;
        let review = reviewed.is_some();
        let (id, label) = if review { ("persona-save", tr!("Save")) } else { ("persona-review", tr!("Review changes")) };
        let next = widgets::button(id, label, widgets::Kind::Primary, theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // Closing and reopening can reuse both the revision and the reviewed text.
                if this.assistants.persona.as_ref().is_none_or(|current| current.role.entity_id() != editor) {
                    return;
                }
                if let Some(values) = &reviewed {
                    this.save_persona(&owner, seen, values, window, cx);
                } else {
                    this.persona_review(true, window, cx);
                }
            }));
        actions.push(probe::named(next, move || id.to_string()).into_any_element());
        let panel = card::sheet_frame(&theme).absolute().top(px(top)).left(px((size.0-width)/2.0))
            .w(px(width)).max_h(px((size.1-top-12.0).max(0.0))).p(px(card::SHEET_PAD)).gap(px(controls::MD))
            .child(body).child(card::foot(actions).flex_wrap().flex_none());
        Some(div().id("persona-layer").absolute().top_0().left_0().size_full().occlude()
            .key_context(modes::ASSISTANT_SHEET).track_focus(&form.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if event.is_held => {}
                    "escape" => this.escape_persona(window, cx),
                    "tab" => {
                        if let Some(form) = this.assistants.persona.as_ref().filter(|form| form.preview.is_none()) {
                            let mut fields = vec![form.role.read(cx).focus.clone(), form.rules.read(cx).focus.clone()];
                            if let Some(editor) = &form.soul { fields.push(editor.area.focus_handle(cx)); }
                            let at = fields.iter().position(|f| f.is_focused(window)).unwrap_or(fields.len() - 1);
                            let step = if event.keystroke.modifiers.shift { fields.len() - 1 } else { 1 };
                            window.focus(&fields[(at + step) % fields.len()], cx);
                        }
                    }
                    "enter" => {
                        if let Some(form) = this.assistants.persona.as_ref().filter(|form| form.preview.is_none()) {
                            if form.soul.as_ref().is_some_and(|s| s.area.focus_handle(cx).is_focused(window)) { return }
                            if form.role.read(cx).focus.is_focused(window) {
                                window.focus(&form.rules.read(cx).focus.clone(), cx);
                            } else {
                                this.persona_review(true, window, cx);
                            }
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(controls::mount(probe::named(panel, || "persona-sheet".into()), "persona-sheet")).into_any_element())
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use crate::testkit::assistants::personal;
    use crate::workspace::assistants_tests::{changed, scene, with};
    use crate::workspace::popover_kit::click;
    use crate::workspace::profile_tab::NoProgramsOnPath;
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn escape_and_restore_preserve_the_draft_until_explicit_discard(cx: &mut TestAppContext) {
        let _guard = NoProgramsOnPath::new();
        let ((_window, handle, ws, _clock), store) = scene(cx, "persona-discard", &[(8914, "one")]);
        let id = store.create(personal("Lapwing")).unwrap();
        changed(cx, &ws);
        let before = store.read();
        with(cx, handle, &ws, |ws, window, cx| ws.open_persona(id.clone(), window, cx));
        cx.run_until_parked();
        let escape = |cx: &mut TestAppContext| {
            with(cx, handle, &ws, |ws, window, cx| ws.escape_persona(window, cx));
            cx.run_until_parked();
        };
        let type_more = |cx: &mut TestAppContext, text: &str| {
            with(cx, handle, &ws, |ws, window, cx| ws.persona_type(text, window, cx));
            cx.run_until_parked();
        };
        click(cx, handle, "persona-", "persona-rules");
        type_more(cx, "Trace dependencies");
        escape(cx);
        type_more(cx, " recursively");
        escape(cx);
        let draft = with(cx, handle, &ws, |ws, _, cx| {
            let form = ws.assistants.persona.as_ref().unwrap();
            assert!(form.discard.is_some());
            form.rules.read(cx).text().to_owned()
        });
        for restored in [true, false] {
            click(cx, handle, "persona-", "persona-restore");
            cx.run_until_parked();
            with(cx, handle, &ws, |ws, _, cx| {
                let form = ws.assistants.persona.as_ref().unwrap();
                assert!(form.discard.is_none());
                let expected = if restored { &form.original.rules } else { &draft };
                assert_eq!(form.rules.read(cx).text(), expected.as_str());
            });
        }
        escape(cx);
        escape(cx);
        with(cx, handle, &ws, |ws, _, _| assert!(ws.assistants.persona.is_none()));
        assert_eq!(store.read().get(&id), before.get(&id));
    }

    #[gpui_kit::test]
    fn previous_version_requires_confirmation_and_cannot_overwrite_a_concurrent_edit(cx: &mut TestAppContext) {
        let _guard = NoProgramsOnPath::new();
        let ((_window, handle, ws, _clock), store) = scene(cx, "persona-previous", &[(8913, "one")]);
        let id = store.create(personal("Pipit")).unwrap();
        let other = store.create(personal("Swift")).unwrap();
        changed(cx, &ws);
        let before = store.read();
        let original = before.get(&id).unwrap();
        let press = |cx: &mut TestAppContext, probe: &str| {
            click(cx, handle, "persona-", probe);
            cx.run_until_parked();
        };
        let open = |cx: &mut TestAppContext, owner: &crate::assistants::id::AssistantId| {
            with(cx, handle, &ws, |ws, window, cx| ws.open_persona(owner.clone(), window, cx));
            cx.run_until_parked();
        };
        open(cx, &id);
        press(cx, "persona-rules");
        with(cx, handle, &ws, |ws, window, cx| ws.persona_type("Include distances", window, cx));
        cx.run_until_parked();
        press(cx, "persona-review");
        press(cx, "persona-save");
        let applied = store.read();
        let saved = applied.get(&id).unwrap();
        assert_eq!(saved.role, original.role);
        assert_ne!(saved.conversation_rules, original.conversation_rules);
        open(cx, &other);
        with(cx, handle, &ws, |ws, _, cx| {
            let form = ws.assistants.persona.as_ref().unwrap();
            assert!(!form.can_restore(ws.assistants.previous_persona.as_ref().unwrap(), cx));
        });
        press(cx, "persona-cancel");
        open(cx, &id);
        press(cx, "persona-previous");
        press(cx, "persona-cancel");
        assert_eq!(store.read().get(&id), Some(saved));
        open(cx, &id);
        press(cx, "persona-previous");
        press(cx, "persona-save");
        let restored = store.read();
        let one = restored.get(&id).unwrap();
        assert_eq!(one.role, original.role);
        assert_eq!(one.conversation_rules, original.conversation_rules);
        open(cx, &id);
        press(cx, "persona-previous");
        crate::assistants::persona_save::commit(&store, &one, "Surveyor".into(), "Report altitude").unwrap();
        let concurrent = store.read();
        press(cx, "persona-save");
        assert_eq!(store.read().get(&id), concurrent.get(&id));
        press(cx, "persona-review");
        press(cx, "persona-save");
        let retried = store.read();
        let latest = retried.get(&id).unwrap();
        assert_eq!(latest.role, concurrent.get(&id).unwrap().role);
        assert_eq!(latest.conversation_rules, saved.conversation_rules);
        assert_eq!(retried.get(&other), before.get(&other));
    }
}

/// A private home is a recorded allowance, including its identity at grant
/// time. Never use a Project, the current pane, or a guessed renamed leaf.
mod soul {
    use crate::{atomic_file, assistants::{record::Assistant, store::{Store, owner_of_home}}};
    use serde::{Deserialize, Serialize};
    use std::{fs, io::{self, Read}, path::{Path, PathBuf}, time::SystemTime};

    const LIMIT: usize = 64 * 1024;
    const HISTORY: &str = ".cursio-soul-history.json";
    const FILE: &str = "SOUL.md";
    const KEEP: usize = 20;

    #[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub(super) struct Revision {
        pub at: u64,
        pub text: String,
    }

    #[derive(PartialEq, Eq)]
    struct Version {
        modified: SystemTime,
        digest: String,
    }

    pub(super) struct Document {
        root: PathBuf,
        version: Option<Version>,
        history: Option<Version>,
        pub text: String,
        pub revisions: Vec<Revision>,
    }

    fn home(store: &Store, one: &Assistant) -> io::Result<PathBuf> {
        let deny = io::ErrorKind::PermissionDenied;
        if !one.host.is_empty() || !one.is_active() { return Err(deny.into()) }
        let base = store.home_of(&one.id, &one.name);
        let mut places = one.allowed.iter().filter(|a| owner_of_home(&a.root).as_ref() == Some(&one.id));
        let place = places.next().ok_or(deny)?;
        let root = Path::new(&place.root);
        let owner = base.parent().ok_or(deny)?;
        let plain_dir = |p: &Path| fs::symlink_metadata(p).is_ok_and(|meta| {
            #[cfg(windows)] {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 { return false }
            }
            meta.is_dir()
        });
        if places.next().is_some() || !root.is_absolute() || !owner.is_absolute()
            || !plain_dir(owner.parent().ok_or(deny)?) || !plain_dir(owner)
            || root.parent() != Some(crate::os_fs::canonical(owner)?.as_path()) || !plain_dir(root)
        { return Err(deny.into()) }
        let checked = one.check_use("", root).map_err(|_| deny)?;
        if checked.project != place.project || checked.root != root || checked.folder != root { return Err(deny.into()) }
        Ok(checked.root)
    }

    fn read(path: &Path, limit: usize) -> io::Result<(Vec<u8>, Option<Version>)> {
        let invalid = io::ErrorKind::InvalidData;
        let before = match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), None)),
            other => other?,
        };
        if !before.is_file() || before.len() > limit as u64 { return Err(invalid.into()) }
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)] {
            use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
            if before.nlink() != 1 { return Err(invalid.into()) }
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        #[cfg(windows)] {
            use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
            if before.file_attributes() & 0x400 != 0 { return Err(invalid.into()) }
            options.custom_flags(0x00200000);
        }
        #[cfg(windows)]
        let expected = crate::os_query::file_identity(path).ok_or(invalid)?;
        let file = options.open(path)?;
        #[cfg(windows)]
        if crate::os_query::held_identity(&file) != Some(expected) { return Err(invalid.into()) }
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() != before.len() || meta.modified()? != before.modified()? { return Err(invalid.into()) }
        #[cfg(unix)]
        if crate::os_fs::file_identity(&before) != crate::os_fs::file_identity(&meta) { return Err(invalid.into()) }
        let mut bytes = Vec::new();
        (&file).take(limit as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != meta.len() || file.metadata()?.modified()? != meta.modified()? { return Err(invalid.into()) }
        let version = Version { modified: meta.modified()?, digest: crate::sha256::hex(&bytes) };
        Ok((bytes, Some(version)))
    }

    impl Document {
        pub fn open(store: &Store, one: &Assistant) -> io::Result<Self> {
            let root = home(store, one)?;
            let (body, version) = read(&root.join(FILE), LIMIT)?;
            let text = String::from_utf8(body).map_err(|_| io::ErrorKind::InvalidData)?;
            let (bytes, history) = read(&root.join(HISTORY), KEEP * (6 * LIMIT + 128))?;
            let revisions: Vec<Revision> = if history.is_none() { Vec::new() } else {
                serde_json::from_slice(&bytes).map_err(|_| io::ErrorKind::InvalidData)?
            };
            if revisions.len() > KEEP || revisions.iter().any(|r| r.text.len() > LIMIT) { return Err(io::ErrorKind::InvalidData.into()) }
            Ok(Self { root, version, history, text, revisions })
        }

        pub fn save(&mut self, store: &Store, one: &Assistant, draft: &str) -> io::Result<()> {
            let conflict = io::ErrorKind::AlreadyExists;
            if draft.len() > LIMIT { return Err(io::ErrorKind::InvalidInput.into()) }
            if home(store, one)? != self.root { return Err(conflict.into()) }
            let file = self.root.join(FILE);
            let history = self.root.join(HISTORY);
            let turn = crate::install::hold_for(&file, std::time::Duration::from_millis(100), |_| {});
            if turn.gave_up() { return Err(io::ErrorKind::WouldBlock.into()) }
            let check = |target: &Path, expected: &Path| -> io::Result<()> {
                let latest = store.inspect();
                let current = latest.get(&one.id).ok_or(conflict)?;
                if !crate::assistants::persona_save::same_owner(one, current) || home(store, current)? != self.root
                    || crate::os_fs::plain(target) != expected || read(&file, LIMIT)?.1 != self.version { return Err(conflict.into()) }
                Ok(())
            };
            check(&file, &file)?;
            if self.text == draft { return Ok(()) }
            let mut revisions = self.revisions.clone();
            revisions.insert(0, Revision { at: crate::manager_notes::now(), text: self.text.clone() });
            revisions.truncate(KEEP);
            let bytes = serde_json::to_vec(&revisions).map_err(io::Error::other)?;
            // Publish the backup first. A failed replacement always leaves
            // the prior document recoverable, even across a process crash.
            atomic_file::write_checked(&history, &bytes, atomic_file::PRIVATE, |target| {
                check(target, &history)?;
                if read(&history, KEEP * (6 * LIMIT + 128))?.1 != self.history { return Err(conflict.into()) }
                Ok(())
            })?;
            let (saved, stamp) = read(&history, KEEP * (6 * LIMIT + 128))?;
            if saved != bytes { return Err(conflict.into()) }
            atomic_file::write_checked(&file, draft.as_bytes(), atomic_file::PRIVATE, |target| {
                check(target, &file)?;
                if read(&history, KEEP * (6 * LIMIT + 128))?.1 != stamp { return Err(conflict.into()) }
                Ok(())
            })?;
            let next = Self::open(store, one)?;
            if next.text != draft { return Err(conflict.into()) }
            *self = next;
            Ok(())
        }

        pub fn restore(&mut self, store: &Store, one: &Assistant, index: usize) -> io::Result<()> {
            let value = self.revisions.get(index).ok_or(io::ErrorKind::NotFound)?.text.clone();
            self.save(store, one, &value)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::testkit::assistants::{personal, place, store_at};

        fn setup() -> (Store, Assistant, PathBuf) {
            let store = store_at(&place("assistant-soul"));
            let id = store.create(personal("Thrush")).unwrap();
            let root = store.home_of(&id, "Thrush");
            fs::create_dir_all(&root).unwrap();
            store.allow_folder(&id, 1, &root).unwrap();
            let one = store.inspect().get(&id).unwrap().clone();
            (store, one, root)
        }

        #[test]
        fn multiline_history_survives_reopen_and_restore_is_reversible() {
            let (store, one, root) = setup();
            let mut doc = Document::open(&store, &one).unwrap();
            for index in 0..24 {
                doc.save(&store, &one, &format!("line {index}\n\nЗдравствуй\n")).unwrap();
            }
            let mut doc = Document::open(&store, &one).unwrap();
            assert_eq!(doc.revisions.len(), KEEP);
            assert_eq!(doc.revisions.last().unwrap().text, "line 3\n\nЗдравствуй\n");
            let last = doc.text.clone();
            doc.restore(&store, &one, 2).unwrap();
            assert_eq!(fs::read_to_string(root.join(FILE)).unwrap(), "line 20\n\nЗдравствуй\n");
            doc.restore(&store, &one, 0).unwrap();
            assert_eq!(doc.text, last);
            assert_eq!(store.inspect().get(&one.id), Some(&one));
            let files = fs::read_dir(root).unwrap().filter_map(Result::ok)
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "md")).collect::<Vec<_>>();
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].file_name(), FILE);
        }

        #[test]
        fn concurrent_edits_block_both_save_and_restore() {
            let (store, one, root) = setup();
            let mut doc = Document::open(&store, &one).unwrap();
            doc.save(&store, &one, "same length").unwrap();
            atomic_file::write(&root.join(FILE), b"other words", atomic_file::PRIVATE).unwrap();
            assert!(doc.save(&store, &one, "overwritten").is_err());
            assert!(doc.restore(&store, &one, 0).is_err());
            assert_eq!(fs::read_to_string(root.join(FILE)).unwrap(), "other words");
            fs::remove_file(root.join(FILE)).unwrap();
            assert!(doc.save(&store, &one, "missing").is_err());
        }

        #[test]
        fn a_second_editor_cannot_replace_the_first_backup_or_follow_a_revoked_grant() {
            let (store, one, root) = setup();
            let mut first = Document::open(&store, &one).unwrap();
            let mut second = Document::open(&store, &one).unwrap();
            first.save(&store, &one, "first").unwrap();
            let history = fs::read(root.join(HISTORY)).unwrap();
            assert!(second.save(&store, &one, "second").is_err());
            assert_eq!(fs::read(root.join(HISTORY)).unwrap(), history);
            store.revoke_project(&one.id, one.revision, &one.allowed[0].project).unwrap();
            assert!(first.save(&store, &one, "revoked").is_err());
            assert_eq!(fs::read_to_string(root.join(FILE)).unwrap(), "first");
        }

        #[test]
        fn refuses_unavailable_foreign_and_redirected_homes() {
            let (store, mut one, root) = setup();
            let mut doc = Document::open(&store, &one).unwrap();
            #[cfg(unix)] {
                let outside = root.parent().unwrap().join("outside");
                for name in [FILE, HISTORY] {
                    std::os::unix::fs::symlink(&outside, root.join(name)).unwrap();
                    assert!(Document::open(&store, &one).is_err());
                    assert!(doc.save(&store, &one, "redirect").is_err());
                    assert!(!outside.exists());
                    fs::remove_file(root.join(name)).unwrap();
                }
            }
            fs::remove_dir_all(&root).unwrap();
            assert!(doc.save(&store, &one, "missing").is_err());
            assert!(!root.exists());
            one.allowed.clear();
            assert!(Document::open(&store, &one).is_err());
        }
    }
}
