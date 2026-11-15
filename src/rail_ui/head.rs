//! The head of an agent's card in way A (`design58_rail_modern_look`): how the agent stands as ONE small pill, the state's dot and its word together on a
//! ground of the state's colour at a small share (the landing's `Needs you` is read the same way), and the quiet rule under the whole head.

use super::*;

/// How tall the pill is: the line of a chip, so that the pill and the chips under it are of one family.
pub(super) const PILL: f32 = 20.0;
/// How much of the state's colour is in the pill's ground: enough to be told from the card, little enough that the word on it keeps reading at 4.5 to 1
/// (a test holds it for every look in both of Cursio's own).
pub(super) const WASH: f32 = 0.14;

/// The ground of the pill of an agent that looks as `look` says: the colour of its dot mixed into the card's own tone, taken solid.
pub(super) fn pill_ground(look: Look, theme: &Theme) -> Hsla {
    crate::theme::mix(design::fill(theme, Tone::Floating), tone(look, theme), WASH)
}

/// How the agent stands, as a pill: a dot of the state's colour and ONE word in the ink that reads as text on the pill's ground. Where the card knows why the agent
/// needs the person the word has the reason as its tip (`worded_in_head`).
pub(super) fn state_pill(agent: &Agent, theme: Theme) -> gpui_kit::Div {
    div()
        .h(px(PILL))
        .px(px(design::SM))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .rounded_full()
        .bg(pill_ground(agent.look, &theme))
        .text_size(px(11.0))
        .line_height(px(PILL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(word_tone(agent.look, &theme))
        .child(div().size(px(6.0)).flex_none().rounded_full().bg(tone(agent.look, &theme)))
        .child(worded_in_head(agent, theme))
}

/// The quiet rule under the head: the divider of the design in the card's own tone, across the card's inside.
pub(super) fn rule(theme: &Theme) -> gpui_kit::Div {
    design::divider(theme, Tone::Floating)
}
