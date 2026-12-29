//! The strip has a separate draft. The selecting Thread owns delivery and
//! checks that this share and this agent still belong to that session.

use super::*;
use crate::field::Field;

pub(super) struct Draft {
    generation: u64,
    field: Entity<Field>,
    pub(super) refused: bool,
}

impl Strip {
    pub(super) fn input(&mut self, generation: u64, agent: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        if self.draft.as_ref().is_some_and(|draft| draft.generation != generation) {
            self.draft = None;
        }
        let draft = self.draft.get_or_insert_with(|| {
            let placeholder = tr_f!("Tell {agent} what to do…", agent = agent);
            let field = cx.new(|cx| Field::new(placeholder, theme, 12.5, window, cx));
            Draft { generation, field, refused: false }
        });
        let focus = draft.field.read(cx).focus.clone();
        let line = div().id("screen-strip-input").flex_1().min_w_0().h_full().flex().items_center()
            .px(px(6.0)).overflow_hidden().cursor_text()
            .on_click(move |_, window, cx| {
                // Only an explicit press in the field asks for the keyboard.
                #[cfg(target_os = "macos")]
                if let Some(panel) = crate::macos::native(window) {
                    panel.makeKeyWindow();
                }
                window.focus(&focus, cx);
            })
            .on_key_down(cx.listener(move |strip, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() { return }
                match event.keystroke.key.as_str() {
                    "enter" => {
                        cx.stop_propagation();
                        window.prevent_default();
                        if !event.is_held { strip.submit(generation, window, cx); }
                    }
                    "escape" => {
                        cx.stop_propagation();
                        window.blur(cx);
                    }
                    _ => {}
                }
            }))
            .child(draft.field.clone());
        named(line, || "screen-strip-input".into()).into_any_element()
    }

    fn submit(&mut self, generation: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft.as_mut().filter(|draft| draft.generation == generation) else { return };
        let text = draft.field.read(cx).text().to_owned();
        if text.trim().is_empty() { return }
        let sent = cx.try_global::<Panels>().and_then(|panels| panels.selecting.clone())
            .is_some_and(|(view, session)| {
                view.update(cx, |chat, cx| chat.strip_message(generation, session, &text, cx)).unwrap_or(false)
            });
        draft.refused = !sent;
        if sent {
            draft.field.update(cx, |field, cx| field.clear(window, cx));
        }
        cx.notify();
    }
}
