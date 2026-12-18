//! A note whose words stand whole, with ONE plain button at their end: the note that says an instruction file changed (`instruction.rs`, `New Thread`), the
//! note that says a session cannot be opened here but a new tab opens it (`new_tab.rs`, `New tab`) and the note that says macOS keeps the folder from the app
//! (`closed_folder.rs`, `Open System Settings`). The words are set as every note's words are (so that a drag
//! selects them and they are copied with the rest); nothing of them is behind `Details`, which words of this length would have as any other note's would; a
//! narrow pane wraps the words to a second line and the button stays at the right.

use super::*;
use crate::design::{Form, Lit, Shaped};

/// What the button of a note is called, what it does, and what the words are called to a script.
#[derive(Clone, Copy)]
pub(super) struct Offer {
    /// The word on the button.
    pub label: &'static str,
    /// The probe name of the words.
    pub words: &'static str,
    /// The probe name of the button; the key stop of it is this and the note's number.
    pub button: &'static str,
    /// Whether the note is a failure's, which has a failure's ink.
    pub bad: bool,
    /// What a press asks of the window, with the number of the note that was pressed.
    pub press: fn(&mut ChatView, usize, &mut Context<ChatView>),
}

/// The row of the note number `ix`: its words and its button, on one line where the pane is wide and the words on two where it is not.
pub(super) fn row(ix: usize, text: &str, offer: Offer, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .child(named(words_of(ix, text, offer.bad, theme, view), || offer.words.to_string()))
        .child(press_button(ix, offer, theme, view, cx))
        .into_any_element()
}

/// The same words with no button at their end, for the note that has nothing to go to (the line of a call that said nothing).
pub(super) fn plain_row(ix: usize, text: &str, words: &'static str, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    div().w_full().flex().items_center().child(named(words_of(ix, text, false, theme, view), || words.to_string())).into_any_element()
}

/// The words of a note that stands whole, in the ink of its kind.
fn words_of(ix: usize, text: &str, bad: bool, theme: Theme, view: &WeakEntity<ChatView>) -> Div {
    let ink = ink_of(bad, theme);
    div()
        .flex_1()
        .min_w_0()
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(text)), theme, Some(ink), view))
}

/// The button at the end of the note: as high as the other small buttons of a row, so that a thumb finds it, and quiet as the `Details` of a note is.
fn press_button(ix: usize, offer: Offer, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let stop = format!("{}-{ix}", offer.button);
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&stop, cx)).unwrap_or_else(|_| cx.focus_handle());
    let asked = view.clone();
    let press = offer.press;
    let button = div()
        .id((offer.button, ix))
        .flex_none()
        .h(px(PILL))
        .px(px(S1))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .lit_shaped(&theme, Lit::Link)
        .child(offer.label)
        .on_click(move |_: &ClickEvent, _, cx| {
            asked.update(cx, |this, cx| press(this, ix, cx)).ok();
        });
    named(crate::controls::key_stop(button, &handle, stop, &theme), || offer.button.to_string()).into_any_element()
}
