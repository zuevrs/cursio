//! The card that stands by the lit tick: what it says, where it stands, and how it is drawn. It is Cursor's, measured on the owner's picture of it
//! (`06_message_rail_tip.png`): 300 points wide, its top edge 5 above the middle of the tick so that it hangs from the tick downward, what the
//! person wrote in the plain ink on up to two lines, then 4 points, then how the agent began its answer in the quiet ink on up to two lines. It has no
//! head, no icon and no keys, and it takes no press: it is the answer to "what did I say there, and what came of it", and a press on the tick goes there.

use super::*;

/// How wide the card is.
pub(in crate::chat_ui) const CARD_W: f32 = 300.0;
/// How far the card stands from the right edge of the strip's frame.
const CARD_GAP: f32 = 8.0;
/// Where the card's left edge is, from the left edge of the frame.
const CARD_LEFT: f32 = FRAME + CARD_GAP;
/// How far above the middle of the lit tick the card's top edge is.
const CARD_RISE: f32 = 5.0;
/// How many lines each of the two parts of the card keeps: the rest is cut and ends in an ellipsis.
pub(in crate::chat_ui) const CARD_LINES: usize = 2;
/// One line of the card: 12 on 16, as a row of a list is set (`ROW`).
const CARD_LINE: f32 = 16.0;
/// How tall the card is at the most: two lines of each part, the room between them, and the room above and below.
pub(in crate::chat_ui) const CARD_MAX: f32 = 2.0 * CARD_LINES as f32 * CARD_LINE + design::POP.gap + 2.0 * design::POP.pad.down;

/// The first answer of the agent that comes after the message `at` (an index into `marks`) and before the next message of the person, as an item
/// of the log; none where the agent has said nothing in between. The two lists are in the order of the items.
pub(in crate::chat_ui) fn answer_after(marks: &[usize], says: &[usize], at: usize) -> Option<usize> {
    let from = *marks.get(at)?;
    let before = marks.get(at + 1).copied().unwrap_or(usize::MAX);
    says.get(says.partition_point(|&said| said <= from)).copied().filter(|&said| said < before)
}

/// What the card says of the message `at`: the words of the message, and the start of the answer to it where there is one.
pub(in crate::chat_ui) fn card_says(items: &[Item], marks: &[usize], says: &[usize], at: usize) -> Option<(String, Option<String>)> {
    let you = match items.get(*marks.get(at)?)? {
        Item::User { text, files, .. } => your_words(text, files),
        _ => return None,
    };
    let agent = answer_after(marks, says, at).and_then(|ix| match items.get(ix) {
        Some(Item::Said(text)) => Some(answer_words(text)),
        _ => None,
    });
    Some((you, agent.filter(|words| !words.is_empty())))
}

/// How far under the top of the Thread's room the card's top edge is for the tick `tick` of `shown` ticks in a room `room` tall: 5 points above the middle of the
/// tick, but never nearer the top than `S2`, nor so low that the tallest card would run past the foot. The frame is centred in the room.
pub(in crate::chat_ui) fn card_top(room: f32, shown: usize, tick: usize) -> f32 {
    let frame_top = (room - frame_height(shown)) / 2.0;
    let middle = frame_top + PAD + (tick as f32 + 0.5) * PITCH;
    (middle - CARD_RISE).clamp(S2, (room - CARD_MAX - S2).max(S2))
}

impl HistoryRail {
    /// The card by the lit tick `lit`, which is the message `at` (an index into `marks`), for `shown` ticks in `room`. None where the message has gone from the
    /// log (a Thread that was cleared this frame).
    pub(super) fn card(&self, lit: Lighted, at: usize, room: (f32, f32), shown: usize, cx: &App) -> Option<AnyElement> {
        let theme = self.told.theme;
        let (you, agent) = card_says(&self.terminal.read(cx).chat()?.items, &self.marks, &self.says, at)?;
        let part = |words: String, ink: gpui_kit::Hsla| {
            div().w_full().min_w_0().text_size(px(ROW)).line_height(px(CARD_LINE)).text_color(ink).line_clamp(CARD_LINES).text_ellipsis().child(SharedString::from(words))
        };
        let card = div()
            .absolute()
            .top(px(card_top(room.1, shown, lit.tick)))
            .left(px(CARD_LEFT))
            .w(px(CARD_W))
            .flex()
            .flex_col()
            .gap(px(design::POP.gap))
            .elevated(&theme, design::POP)
            .child(part(you, theme.text))
            .children(agent.map(|words| part(words, words_on(theme))));
        Some(crate::controls::mount(named(card, || "history-card".to_string()), "history-card"))
    }
}
