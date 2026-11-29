//! The head of an agent's card: how the agent stands as a DOT and ONE WORD in the word's own ink, with nothing round them (`build_rail_card_inside_one_look`, his A992a), and the
//! quiet rule under the whole head. It was a pill (`design58_rail_modern_look`, way A): a ground of the state's colour with a dot and a word on it, which is three signs for
//! one fact and the one filled shape of the card that is not pressed. `agent_row::draw` says the state of the same agent in every other panel as a dot and a word and nothing
//! else, and the head says it so now.

use super::*;
use crate::design::{Form, Shaped};

/// How the agent stands: a dot of the state's colour (`tone`, `agent_row::STATE_DOT` across) and ONE word in the ink that reads as text on the card (`word_tone`, which is
/// `Status::word_colour`: `warn` for what waits, `ok` for what is done, `danger` for what failed). The word of a loud state (what waits, what failed) is medium and the others
/// are regular, in `agent_row::END_SIZE`, as `agent_row::draw` sets them. Where the card knows why the agent needs the person the word has the reason as its tip
/// (`worded_in_head`).
pub(super) fn state(agent: &Agent, theme: Theme) -> gpui_kit::Div {
    let loud = matches!(agent.look, Look::Waiting | Look::Error);
    div()
        .flex_none()
        .flex()
        .items_center()
        // The room between the dot and the word is what `agent_row::DOT_ROOM` keeps for it.
        .gap(px(agent_row::DOT_ROOM - agent_row::STATE_DOT))
        .text_size(px(agent_row::END_SIZE))
        .line_height(px(design::card::SUB_LINE))
        .when(loud, |this| this.font_weight(FontWeight::MEDIUM))
        .text_color(word_tone(agent.look, &theme))
        .child(div().size(px(agent_row::STATE_DOT)).flex_none().shaped(Form::Round).bg(tone(agent.look, &theme)))
        .child(worded_in_head(agent, theme))
}

/// The quiet rule under the head: the divider of the design in the card's own tone, across the card's inside.
pub(super) fn rule(theme: &Theme) -> gpui_kit::Div {
    design::divider(theme, Tone::Floating)
}
