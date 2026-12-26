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

pub(super) struct Persona {
    id: AssistantId,
    original: Original,
    seen: u64,
    role: Entity<Field>,
    rules: Entity<Field>,
    focus: FocusHandle,
    review: bool,
    error: Option<String>,
}

impl From<&crate::assistants::record::Assistant> for Original {
    fn from(one: &crate::assistants::record::Assistant) -> Self {
        Self { name: one.name.clone(), role: one.role.clone(), rules: one.conversation_rules.clone() }
    }
}

impl Workspace {
    pub(super) fn persona_type(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.assistants.persona.as_ref().filter(|form| !form.review) else { return };
        if let Some(field) = [&form.role, &form.rules].into_iter().find(|field| field.read(cx).focus.is_focused(window)) {
            field.update(cx, |field, cx| field.type_text(text, window, cx));
        }
    }

    pub(super) fn assistant_persona(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.persona.is_some() {
            return;
        }
        let Some(tie) = self.space_tie(pane, cx) else { return };
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(&tie.assistant).filter(|one| one.is_active()) else { return };
        let theme = self.theme;
        let make = |hint: &'static str, text: &str, window: &mut Window, cx: &mut Context<Self>| {
            let field = cx.new(|cx| Field::new(hint, theme, 13.0, window, cx));
            field.update(cx, |field, cx| field.preset(text, window, cx));
            field
        };
        let role = make(tr!("What should it do?"), &one.role, window, cx);
        let rules = make(tr!("Rules for new Threads (optional)"), &one.conversation_rules, window, cx);
        window.focus(&role.read(cx).focus.clone(), cx);
        self.assistants.persona = Some(Persona {
            id: tie.assistant, original: Original::from(one), seen: one.revision, role, rules,
            focus: cx.focus_handle(), review: false, error: None,
        });
        cx.notify();
    }

    fn close_persona(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.assistants.persona = None;
        self.focus_current(window, cx);
        cx.notify();
    }

    fn persona_review(&mut self, review: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.assistants.persona.as_mut() else { return };
        probe::forget_named("persona-");
        form.review = review;
        form.error = None;
        if review {
            window.focus(&form.focus, cx);
        } else {
            window.focus(&form.rules.read(cx).focus.clone(), cx);
        }
        cx.notify();
    }

    fn save_persona(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.assistants.forget();
        let Some(form) = self.assistants.persona.as_mut().filter(|form| form.review) else { return };
        let role = form.role.read(cx).text().to_owned();
        let rules = form.rules.read(cx).text().to_owned();
        let result = crate::assistants::persona_save::save(&self.assistants.store, &form.id, form.seen, role, &rules);
        match result {
            Ok(()) => self.close_persona(window, cx),
            Err(fault) => {
                let message = if matches!(fault, Fault::Stale { .. }) {
                    let current = self.assistants.store.read();
                    let retry = current.get(&form.id).filter(|one| one.is_active())
                        .and_then(|one| form.original.retry_at(&Original::from(one), one.revision));
                    if let Some(revision) = retry {
                        form.seen = revision;
                        tr!("Other settings changed. Review your edits and save again.").to_owned()
                    } else {
                        tr!("This bot changed. Copy your edits and reopen its personality to review the latest version.").to_owned()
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
            .child(card::head(&theme, form.original.name.clone(), [card::sub(theme.text_dim).child(if form.review {
                tr!("Review this bot’s role and rules before saving.")
            } else {
                tr!("These instructions go to the agent in new Threads. Keep passwords and keys out.")
            })]));
        for (label, field, id) in [(tr!("Role"), &form.role, "persona-role"), (tr!("Instructions for replies"), &form.rules, "persona-rules")] {
            body = body.child(card::label(&theme, label));
            if form.review {
                let value = field.read(cx).text().trim();
                body = body.child(card::sub(theme.text).child(SharedString::from(if value.is_empty() { tr!("None") } else { value }.to_owned())));
            } else {
                let focus = field.read(cx).focus.clone();
                let state = if focus.is_focused(window) { FieldState::Focused } else { FieldState::Rest };
                let well = controls::field_well(&theme, state).id(id).cursor_text()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |_, _: &MouseDownEvent, window, cx| window.focus(&focus, cx)))
                    .child(div().flex_1().min_w_0().child(field.clone()));
                body = body.child(probe::named(well, move || id.to_string()));
            }
        }
        if let Some(error) = &form.error {
            body = body.child(card::sub(theme.warn).child(SharedString::from(error.clone())));
        }
        let cancel = widgets::button("persona-cancel", tr!("Cancel"), widgets::Kind::Quiet, theme)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_persona(window, cx)));
        let mut actions = vec![probe::named(cancel, || "persona-cancel".into()).into_any_element()];
        if form.review {
            let back = widgets::button("persona-back", tr!("Back"), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.persona_review(false, window, cx)));
            actions.push(probe::named(back, || "persona-back".into()).into_any_element());
        }
        let review = form.review;
        let (id, label) = if review { ("persona-save", tr!("Save")) } else { ("persona-review", tr!("Review changes")) };
        let next = widgets::button(id, label, widgets::Kind::Primary, theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if review {
                    this.save_persona(window, cx);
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
                    "escape" if this.assistants.persona.as_ref().is_some_and(|form| form.review) => this.persona_review(false, window, cx),
                    "escape" => this.close_persona(window, cx),
                    "tab" => {
                        if let Some(form) = this.assistants.persona.as_ref().filter(|form| !form.review) {
                            let next = if form.role.read(cx).focus.is_focused(window) { &form.rules } else { &form.role };
                            window.focus(&next.read(cx).focus.clone(), cx);
                        }
                    }
                    "enter" => {
                        if let Some(form) = this.assistants.persona.as_ref().filter(|form| !form.review) {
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
