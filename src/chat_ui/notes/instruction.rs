//! The note that says an instruction file changed after the session began (`fix172` t5): the words of `chat::instruction_note`, whole, set as every note's
//! words are (so that a drag selects them and they are copied with the rest), and at their end one plain button, `New Thread`, which asks the window for a
//! new Thread in this one's place, in the same folder with the same agent, as `/new` does. A narrow pane wraps the words to a second line and the button
//! stays at the right. Nothing of it is behind `Details`, which words of this length would have as any other note's would.

use super::*;

/// The word of the button.
const NEW_THREAD: &str = "New Thread";

/// The row of the note number `ix`: its words and its button, on one line where the pane is wide and the words on two where it is not.
pub(super) fn row(ix: usize, text: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let ink = ink_of(false, theme);
    let words = div()
        .flex_1()
        .min_w_0()
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(text)), theme, Some(ink), view));
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .child(named(words, || "chat-note-instruction".to_string()))
        .child(new_thread_button(ix, theme, view, cx))
        .into_any_element()
}

/// The button at the end of the note (`chat-note-instruction-new`): as high as the other small buttons of a row, so that a thumb finds it, and quiet as
/// the `Details` of a note is.
fn new_thread_button(ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let stop = format!("chat-note-instruction-new-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&stop, cx)).unwrap_or_else(|_| cx.focus_handle());
    let press = view.clone();
    let button = div()
        .id(("chat-note-instruction-new", ix))
        .flex_none()
        .h(px(PILL))
        .px(px(S1))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded(px(crate::design::R_SMALL))
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .hover(move |style| style.text_color(theme.text))
        .child(NEW_THREAD)
        .on_click(move |_: &ClickEvent, _, cx| {
            press.update(cx, |this, cx| this.new_thread_from_note(cx)).ok();
        });
    named(crate::controls::key_stop(button, &handle, stop, &theme), || "chat-note-instruction-new".to_string()).into_any_element()
}

impl ChatView {
    /// The button of the note: a new Thread in this one's place. Not while the agent is at work or asks something: a new Thread lets go of the one that
    /// runs, and a press that ended a turn by accident would lose it (`/new` says the same words).
    pub(super) fn new_thread_from_note(&mut self, cx: &mut Context<Self>) {
        let busy = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if busy {
            self.quiet("The agent is at work. Stop it first, then start a new Thread.", cx);
            return;
        }
        cx.emit(ChatEvent::NewChat);
    }
}
