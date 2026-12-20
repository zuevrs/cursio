//! The transcript of the strip of a spoken conversation: what the person said into it and what the agent answered, in rows under the head (`call_strip.rs`), opened and shut by the picture of lines.
//!
//! It is not a second copy of the conversation: the rows are read from the Thread's own (`ChatLog::spoken_exchanges_in`), the messages that the call handed over and the last thing the agent said to
//! each, so that what stands here is what stands in the Thread and goes when the Thread is cleared. The person's row holds the words as they were handed over, and the agent's a plain, short reading of
//! its reply (no code, table or marks of Markdown; the Thread has the whole), with a mark before it that is lit while the voice reads it. The engine knows when the voice was asked and when it ended or
//! failed, and nothing more of what is heard (`voice::turns::Last`), so the mark says no more than that. Only the newest few turns stand here, each cut to two lines; the rest are the Thread's, and
//! `Show in Thread` goes to where the conversation's words begin.
//!
//! What it is made of is a plain value (`transcript_of`) that a test reads; `element` draws it.

use super::*;

/// How wide a letter of a name is, on average, in points: a guess that errs on the wide side, as the card's own are (`foot_card`).
const LETTER: f32 = 6.4;
/// The most letters of the agent's name that its row has room for before the name is cut.
const NAME_ROOM: usize = 12;
/// The most turns the transcript shows: a card that grows with the conversation would push the Thread away.
pub(super) const MOST: usize = 4;

/// One row of the transcript: as far as the strip's plan reaches, which holds the rows.
#[derive(Debug, PartialEq)]
pub(in crate::chat_ui) struct Line {
    /// Who said it: the person (`You`), or the agent by its name.
    pub(super) label: String,
    pub(super) text: String,
    /// The mark that stands before the agent's words, lit while the voice reads them. None for the person's own row, which has no mark.
    pub(super) voice: Option<bool>,
}

/// What an agent's reply says in running words: the lines of code, the rows of a table and the rules are left to the Thread, and the marks of headings, lists, quotes, bold and code are taken off
/// what is left, so that a row holds a sentence and no markup. Lines are joined by a space; where nothing but code was said there is nothing here.
pub(super) fn plain(reply: &str) -> String {
    let mut fenced = false;
    let mut words: Vec<String> = Vec::new();
    for line in reply.lines() {
        let bare = line.trim();
        if bare.starts_with("```") || bare.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || bare.starts_with('|') {
            continue;
        }
        let bare = bare.trim_start_matches(['#', '>', '-', '*', '+', ' ']).replace("**", "").replace('`', "");
        let bare = bare.trim();
        if !bare.is_empty() {
            words.push(bare.to_string());
        }
    }
    words.join(" ")
}

/// The rows of the transcript for this conversation at this width: for each of the newest turns, what the person said and, where the agent has answered, a plain reading of the answer. `voicing`
/// is whether the voice reads a reply now, and it is the newest turn's that is read.
pub(super) fn transcript_of(agent: &str, exchanges: &[Exchange], voicing: bool, width: f32) -> Vec<Line> {
    let you = tr!("You").to_string();
    let agent = crate::graphemes::head(agent, NAME_ROOM).trim_end().to_string();
    // What a row holds is two lines of the card's width, less the rail of the mark, the name of who said it and the room round them.
    let named = you.chars().count().max(agent.chars().count()) as f32 * LETTER;
    let line = width - 2.0 * thread_card::SIDE - thread_card::SIGN - 2.0 * thread_card::GAP - named;
    let room = 2.0 * line.max(0.0);
    let newest = exchanges.len().saturating_sub(1);
    let mut lines = Vec::new();
    for (at, exchange) in exchanges.iter().enumerate().skip(exchanges.len().saturating_sub(MOST)) {
        lines.push(Line { label: you.clone(), text: cut(&exchange.said, room), voice: None });
        if let Some(reply) = exchange.reply.as_deref().map(plain).filter(|reply| !reply.is_empty()) {
            lines.push(Line { label: agent.clone(), text: cut(&reply, room), voice: Some(voicing && at == newest) });
        }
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

/// The transcript as a card draws it: a row for each line, under one another; where nothing has been said, one quiet line that says so, for an opened transcript that shows nothing looks broken.
pub(super) fn element(lines: &[Line], theme: Theme) -> AnyElement {
    if lines.is_empty() {
        let quiet = div()
            .w_full()
            .min_w_0()
            .pl(px(thread_card::SIGN + thread_card::GAP))
            .text_size(px(thread_card::FIGURE))
            .line_height(px(thread_card::LINE))
            .text_color(theme.text_faint)
            .child(tr!("Nothing said yet"));
        return crate::probe::named(quiet, || "chat-call-empty".to_string()).into_any_element();
    }
    let named = lines.iter().map(|line| line.label.chars().count()).max().unwrap_or(0) as f32 * LETTER;
    let rows: Vec<AnyElement> = lines.iter().map(|line| row(line, named, theme)).collect();
    crate::probe::named(div().w_full().min_w_0().flex().flex_col().gap(px(S1)).children(rows), || "chat-call-lines".to_string()).into_any_element()
}
