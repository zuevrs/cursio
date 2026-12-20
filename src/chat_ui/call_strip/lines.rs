//! The exchange of the strip of a spoken conversation: what the person said and what the agent answered, in two rows under the head (`call_strip.rs`).
//!
//! The person's row holds the words as they were handed to the Thread, and the agent's what the voice was asked to read of the reply, with a mark before it that is lit while it is read. The engine knows
//! when the voice was asked and when it ended or failed, and nothing more of what is heard (`voice::turns::Last`), so the mark says no more than that. The exchange is the latest turn that the Thread
//! took: it stands aside while words of a newer turn are in the line under the head (what is heard, what is about to go, what did not go), so that the same words are never said twice and an old
//! answer never stands beside new words, and it comes back when those words are gone or taken.
//!
//! What it is made of is a plain value (`exchange_of`) that a test reads; `element` draws it.

use super::*;

/// How wide a letter of a name is, on average, in points: a guess that errs on the wide side, as the card's own are (`foot_card`).
const LETTER: f32 = 6.4;
/// The most letters of the agent's name that its row has room for before the name is cut.
const NAME_ROOM: usize = 12;

/// One row of the exchange: as far as the strip's plan reaches, which holds the rows.
#[derive(Debug, PartialEq)]
pub(in crate::chat_ui) struct Line {
    /// Who said it: the person (`You`), or the agent by its name.
    pub(super) label: String,
    pub(super) text: String,
    /// The mark that stands before the agent's words, lit while the voice reads them. None for the person's own row, which has no mark.
    pub(super) voice: Option<bool>,
}

/// Whether the line under the head says words of the person's own turn now: what is heard, what is about to go and what is on its way, and what did not go and waits to be sent again or written over.
fn words_stand_under_the_head(snapshot: &Snapshot) -> bool {
    snapshot.kept.is_some() || (matches!(snapshot.phase, Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Sending) && !snapshot.words.trim().is_empty())
}

/// Whether the exchange stands under the head now: there is a turn that the Thread took, the message is not being put together (its field is the place of words then), and no newer words stand in the
/// line under the head. `said_of` asks too, so that the reply that is read is in one place and never in both.
pub(super) fn shown(snapshot: &Snapshot) -> bool {
    snapshot.last.is_some() && !matches!(snapshot.phase, Phase::Ended(_) | Phase::Editing) && !words_stand_under_the_head(snapshot)
}

/// The rows of the exchange for this conversation at this width: what the person said, and what the agent answered where it has. None where it stands aside.
pub(super) fn exchange_of(model: &Model, snapshot: &Snapshot, width: f32) -> Vec<Line> {
    let Some(last) = snapshot.last.as_ref().filter(|_| shown(snapshot)) else { return Vec::new() };
    let you = tr!("You").to_string();
    let agent = crate::graphemes::head(&model.agent, NAME_ROOM).trim_end().to_string();
    // What a row holds is two lines of the card's width, less the rail of the mark, the name of who said it and the room round them.
    let named = you.chars().count().max(agent.chars().count()) as f32 * LETTER;
    let line = width - 2.0 * thread_card::SIDE - thread_card::SIGN - 2.0 * thread_card::GAP - named;
    let room = 2.0 * line.max(0.0);
    let mut lines = vec![Line { label: you, text: cut(&last.said, room), voice: None }];
    if let Some(reply) = last.reply.as_deref().filter(|reply| !reply.trim().is_empty()) {
        lines.push(Line { label: agent, text: cut(reply, room), voice: Some(last.voicing) });
    }
    lines
}

/// One row, drawn: the rail of the mark, the name of who said it, the words. The agent's mark is the wave of the head's own, quiet until the voice reads its words and in the ink of what is at work
/// while it does; the person's row has none.
fn row(line: &Line, named: f32, theme: Theme) -> AnyElement {
    let mark = match line.voice {
        Some(true) => crate::probe::named(div().flex_none().child(glyph(assets::AUDIO_LINES, crate::controls::ICON_SMALL, theme.working())), || "chat-call-voicing".to_string()).into_any_element(),
        Some(false) => glyph(assets::AUDIO_LINES, crate::controls::ICON_SMALL, theme.text_faint).into_any_element(),
        None => div().into_any_element(),
    };
    let name = if line.voice.is_some() { "chat-call-reply" } else { "chat-call-you" };
    let row = div()
        .w_full()
        .min_w_0()
        .flex()
        .items_start()
        .gap(px(thread_card::GAP))
        .text_size(px(thread_card::FIGURE))
        .line_height(px(thread_card::LINE))
        .child(div().flex_none().w(px(thread_card::SIGN)).h(px(thread_card::LINE)).flex().items_center().justify_center().child(mark))
        .child(div().flex_none().w(px(named)).overflow_hidden().whitespace_nowrap().text_color(theme.text_faint).child(SharedString::from(line.label.clone())))
        .child(div().flex_1().min_w_0().text_color(theme.text).child(SharedString::from(line.text.clone())));
    crate::probe::named(row, move || name.to_string()).into_any_element()
}

/// The exchange as a card draws it: a row for each line, under one another.
pub(super) fn element(lines: &[Line], theme: Theme) -> AnyElement {
    let named = lines.iter().map(|line| line.label.chars().count()).max().unwrap_or(0) as f32 * LETTER;
    let rows: Vec<AnyElement> = lines.iter().map(|line| row(line, named, theme)).collect();
    crate::probe::named(div().w_full().min_w_0().flex().flex_col().gap(px(S1)).children(rows), || "chat-call-lines".to_string()).into_any_element()
}
