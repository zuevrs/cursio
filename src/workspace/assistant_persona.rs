//! A draft belongs to the assistant that opened it, even if another pane becomes current.
mod recovery;
use recovery::Original;
use super::*;
use gpui_kit::AnyElement;
use crate::assistants::{Fault, id::AssistantId};
use crate::controls::{self, FieldState};
use crate::design::{self, card};
use crate::field::Field;
use crate::keymap::modes;

type Owner = (AssistantId, u64, String, crate::assistants::record::Scope, Option<u64>);
pub(super) type Previous = recovery::Previous<Owner>;

pub(super) struct Persona {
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
        if let Some(field) = [&form.role, &form.rules].into_iter().find(|field| field.read(cx).focus.is_focused(window)) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
        }
    }

    pub(super) fn assistant_persona(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else { return };
        self.open_persona(tie.assistant, window, cx);
    }

    pub(super) fn open_persona(&mut self, id: AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.assistants.sheet.is_some() || self.assistants.persona.is_some() || self.assistants.notes.card.as_ref().is_some_and(|card| card.id != id) {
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
        self.assistants.persona = Some(Persona {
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
        if self.assistants.notes.card.as_ref().is_some_and(|card| card.id == form.id) {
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
        if form.original.needs_confirmation(role, rules, form.discard.as_ref()) {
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

    pub(super) fn render_persona(&self, size: (f32, f32), window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(form) = self.assistants.persona.as_ref() else {
            probe::forget_named("persona-");
            return None;
        };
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
        if let Some(error) = &form.error {
            let warning = card::sub(theme.warn).child(SharedString::from(error.clone()));
            body = body.child(probe::named(warning, || "persona-warning".into()));
        }
        let cancel = widgets::button("persona-cancel", tr!("Cancel"), widgets::Kind::Quiet, theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if this.assistants.persona.as_ref().is_some_and(|form| form.role.entity_id() == editor) {
                    this.close_persona(window, cx);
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
                            let next = if form.role.read(cx).focus.is_focused(window) { &form.rules } else { &form.role };
                            window.focus(&next.read(cx).focus.clone(), cx);
                        }
                    }
                    "enter" => {
                        if let Some(form) = this.assistants.persona.as_ref().filter(|form| form.preview.is_none()) {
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
