//! The button of the card's foot that goes to the agent's own pane, in words: the arrow out of a box and where it goes, `Open Thread`, or plain `Open` where the card cannot say it is a
//! Thread's (a Terminal's pane says nothing of what it runs on, and nor does a Thread whose agent names no model: the word must be true of both). The card holds the answer and
//! the question; what it cannot hold (an answer that is long, a failure, a question that has no choice to click here) is read and answered in the pane, and this is the one way there, so
//! it says what it is and does not hide in a picture.

use super::*;

/// The quiet button of the feet, as `agent_row::action_button` draws a picture alone: `BUTTON` high, the picture and the words in the quiet ink at rest, and under the pointer the
/// wash of the window's hover (`Lit::Chip`, a small thing of a mark and words). Resting on it says where it goes (`rail::open_words`). The caller gives the click and the names.
/// On a card that failed it is the one thing the card has to offer (it never starts the work again by itself: that is for the person to say in the Thread), and so its ink is the
/// text's own and not the quiet one.
pub(super) fn open_button(agent: &Agent, theme: Theme) -> Stateful<gpui_kit::Div> {
    let ink = if agent.look == Look::Error { theme.text } else { theme.text_dim };
    agent_row::note_inks("rail-open", ink, None);
    let words = if agent.how.is_some() { tr!("Open Thread") } else { tr!("Open") };
    div()
        .id("rail-open")
        .h(px(agent_row::BUTTON))
        .px(px(8.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(5.0))
        .cursor_pointer()
        .lit(&theme, Lit::Chip)
        .tab_stop(false)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .tooltip(widgets::tip_for_icon(rail::open_words(agent), None, theme))
        .child(agent_row::open_mark(ink))
        .child(words)
}
