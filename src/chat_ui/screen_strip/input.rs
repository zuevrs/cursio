//! The strip has a separate draft. The selecting Thread owns delivery and
//! checks that this share and this agent still belong to that session.

use super::*;
use crate::field::Field;

pub(super) struct Draft {
    generation: u64,
    field: Entity<Field>,
    pub(super) refused: bool,
    #[cfg(all(windows, not(test)))]
    give_back: Option<crate::screen::attended_win::platform::FocusReturn>,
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
            Draft {
                generation, field, refused: false,
                #[cfg(all(windows, not(test)))]
                give_back: None,
            }
        });
        let focus = draft.field.read(cx).focus.clone();
        let line = div().id("screen-strip-input").flex_1().min_w_0().h_full().flex().items_center()
            .px(px(6.0)).overflow_hidden().cursor_text();
        #[cfg(all(windows, not(test)))]
        let line = line.capture_any_mouse_down(cx.listener(move |strip, event: &gpui_kit::MouseDownEvent, window, cx| {
            if event.button != gpui_kit::MouseButton::Left || crate::flavour::scripted() { return }
            let Some(draft) = strip.draft.as_mut().filter(|draft| draft.generation == generation) else { return };
            let Some(native) = Native::of(window) else { return };
            if !share::with(|ui| ui.control_stamp().0 == generation) { return }
            if !native.accepts_strip_key() { draft.give_back = None; }
            let target = share::with(|ui| {
                let share::Scope::Window { id, .. } = ui.live()?.scope else { return None };
                crate::screen::attended_win::platform::FocusReturn::from_foreground(id)
            });
            if native.focus_strip() {
                if target.is_some() { draft.give_back = target; }
                let field = draft.field.read(cx).focus.clone();
                window.focus(&field, cx);
            } else {
                window.blur(cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        }));
        let line = line
            .on_click(move |_, window, cx| {
                // Only an explicit press in the field asks for the keyboard.
                #[cfg(target_os = "macos")]
                if let Some(panel) = crate::macos::native(window) {
                    panel.makeKeyWindow();
                }
                #[cfg(all(windows, not(test)))]
                if !crate::flavour::scripted() && !Native::of(window).is_some_and(|native| native.accepts_strip_key()) { return }
                window.focus(&focus, cx);
            })
            .on_key_down(cx.listener(move |strip, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() { return }
                #[cfg(all(windows, not(test)))]
                if !crate::flavour::scripted() && !Native::of(window).is_some_and(|native| native.accepts_strip_key()) { return }
                match event.keystroke.key.as_str() {
                    "enter" => {
                        cx.stop_propagation();
                        window.prevent_default();
                        if !event.is_held { strip.submit(generation, window, cx); }
                    }
                    "escape" => {
                        cx.stop_propagation();
                        window.blur(cx);
                        #[cfg(all(windows, not(test)))]
                        if let Some(draft) = strip.draft.as_mut() { draft.restore(window); }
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
            #[cfg(all(windows, not(test)))]
            {
                window.blur(cx);
                draft.restore(window);
            }
        }
        cx.notify();
    }
}

#[cfg(all(windows, not(test)))]
impl Draft {
    fn restore(&mut self, window: &Window) {
        if let Some(target) = self.give_back.take()
            && share::with(|ui| ui.control_stamp().0 == self.generation)
            && let Some(native) = Native::of(window) {
            native.return_keyboard(target);
        }
    }
}
