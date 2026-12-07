//! The head of an agent's card: how the agent stands as a DOT and ONE WORD in the word's own ink, with nothing round them (`build_rail_card_inside_one_look`, his A992a), and the
//! quiet rule under the whole head. It was a pill (`design58_rail_modern_look`, way A): a ground of the state's colour with a dot and a word on it, which is three signs for
//! one fact and the one filled shape of the card that is not pressed. `agent_row::draw` says the state of the same agent in every other panel as a dot and a word and nothing
//! else, and the head says it so now. The dot of an agent at work is the ring that the tile beside the card wears at its corner (`mark::work_ring`), so that the tile and the card say work alike.

use super::*;
use crate::design::{Form, Shaped};

/// How wide the ring of work is in the head, in points: wider than the dot of the other states (`agent_row::STATE_DOT`), since a ring of the dot's size has a hole of three points and reads as a dot at a glance, and as
/// wide as the ring that a card of the Board has before its words, so that the word of work is read after the same sign in both.
const HEAD_RING: f32 = 10.0;

/// How the agent stands: a dot of the state's colour (`tone`, `agent_row::STATE_DOT` across; for an agent at work the ring of work, `mark::work_ring`) and ONE word in the ink that reads as text on the card (`word_tone`, which is
/// `Status::word_colour`: `warn` for what waits, `ok` for what is done, `danger` for what failed). The word of a loud state (what waits, what failed) is medium and the others
/// are regular, in `agent_row::END_SIZE`, as `agent_row::draw` sets them. Where the card knows why the agent needs the person the word has the reason as its tip
/// (`worded_in_head`).
pub(super) fn state(agent: &Agent, theme: Theme) -> gpui_kit::Div {
    let loud = matches!(agent.look, Look::Waiting | Look::Error);
    // An agent at work is told by the ring that its tile wears at the corner (`mark::rings`, the one function that says it) and every other state by a dot; the word follows either at the same distance.
    // An agent that sleeps is told by the crescent that its tile wears at the corner, and by no dot: a dot is the colour of how a thing stands, and it stands at nothing (`Agent::sleeping`).
    let sleep = agent.sleeping();
    let sign = if let Some(sleep) = sleep {
        glyph(assets::MOON, crate::controls::ICON_SMALL, sleep.ink(theme)).into_any_element()
    } else if crate::mark::rings(agent.look) {
        crate::mark::work_ring(HEAD_RING, tone(agent.look, &theme)).into_any_element()
    } else {
        div().size(px(agent_row::STATE_DOT)).flex_none().shaped(Form::Round).bg(tone(agent.look, &theme)).into_any_element()
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        // The air between the sign and the word is the one that `agent_row::DOT_ROOM` keeps after a dot; a ring is wider than a dot and has the same air, so it does not touch the word.
        .gap(px(agent_row::DOT_ROOM - agent_row::STATE_DOT))
        .text_size(px(agent_row::END_SIZE))
        .line_height(px(design::card::SUB_LINE))
        .when(loud, |this| this.font_weight(FontWeight::MEDIUM))
        .text_color(if sleep.is_some() { theme.text_dim } else { word_tone(agent.look, &theme) })
        .child(sign)
        .child(worded_in_head(agent, theme))
}

/// The quiet rule under the head: the divider of the design in the card's own tone, across the card's inside.
pub(super) fn rule(theme: &Theme) -> gpui_kit::Div {
    design::divider(theme, Tone::Floating)
}
