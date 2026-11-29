//! The row of the line that says the model or the effort changed by the agent's own hand (b2076, `model_change.rs` writes it): for an effort that it moved, the words in the
//! middle of the column between two hairlines, in the quiet ink; for a model that it changed, the same words in the warm ink with `Dismiss` at their end, which makes the line
//! quiet. The words are
//! a plain note of the window's own, so it is only this row that is new: a row that the Thread did not write is any other note, even when it says the same.

use super::*;
use crate::chat_ui::context_switch::warm;
use crate::design::{Form, Shaped};

/// What a row remembers of a dismissed line (`ChatView::toggle` keeps it and measures the row again).
fn dismissed_key(ix: usize) -> String {
    format!("model-line-{ix}")
}

impl ChatView {
    /// The press on `Dismiss` of a fallback line: the line is quiet from now on, as the rest are, and says the same words.
    fn dismiss_model_line(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.toggle(&dismissed_key(ix), ix, cx);
    }
}

/// The row of a note that is one of these lines, or none for any other note.
pub(super) fn row(ix: usize, text: &str, theme: Theme, view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> Option<AnyElement> {
    let (fallback, dismissed, seen) = view
        .read_with(cx, |this, _| this.model_watch.line_at(ix, text).map(|fallback| (fallback, this.is_open(&dismissed_key(ix), false), this.note_room.clone())))
        .ok()
        .flatten()?;
    Some(if fallback && !dismissed { fallback_row(ix, text, &seen, theme, view, cx) } else { quiet_row(ix, text, &seen, theme, view, window) })
}

/// The line between two turns: its words in the middle of the column between two hairlines.
fn quiet_row(ix: usize, text: &str, seen: &std::rc::Rc<std::cell::Cell<f32>>, theme: Theme, view: &WeakEntity<ChatView>, window: &Window) -> AnyElement {
    let ink = dim(theme);
    let rule = |side: &'static str| named(div().flex_1().min_w_0().h(px(1.0)).bg(design::line(&theme, Tone::Ground)), move || format!("chat-model-rule-{ix}-{side}"));
    let words = div()
        .flex_initial()
        .min_w_0()
        .w(px(measured(window, text) + 2.0 * SLACK))
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(text)), theme, Some(ink), view));
    let line = div().w_full().flex().items_center().gap(px(S2)).child(rule("left")).child(named(words, move || format!("chat-note-{ix}"))).child(rule("right"));
    div().w_full().relative().flex().flex_col().child(width_mark(seen, view)).child(line).into_any_element()
}

/// The line of a change that the agent made by itself: the warm words and `Dismiss` at their end, which hangs out of the line as `Details` does, so that the line is
/// as high with it as without.
fn fallback_row(ix: usize, text: &str, seen: &std::rc::Rc<std::cell::Cell<f32>>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let ink = warm(theme);
    let words = div()
        .flex_1()
        .min_w_0()
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(text)), theme, Some(ink), view));
    let name = format!("chat-model-dismiss-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let asked = view.clone();
    let button = div()
        .id(("chat-model-dismiss", ix))
        .flex_none()
        .h(px(PILL))
        .min_w(px(PILL))
        .mt(px(-LIFT))
        .px(px(S1))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .hover(move |style| style.text_color(theme.text))
        .child(tr!("Dismiss"))
        .on_click(move |_: &ClickEvent, _, cx| {
            asked.update(cx, |this, cx| this.dismiss_model_line(ix, cx)).ok();
        });
    let shown = name.clone();
    let button = named(crate::controls::key_stop(button, &handle, name, &theme), move || shown.clone()).into_any_element();
    let line = div().w_full().flex().items_center().gap(px(S2)).child(named(words, move || format!("chat-note-{ix}"))).child(out_of_the_line(button));
    div().w_full().relative().flex().flex_col().child(width_mark(seen, view)).child(line).into_any_element()
}
