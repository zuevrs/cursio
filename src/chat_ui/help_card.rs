//! The card that `/help` puts in the Thread (b2401): the commands of this Thread in two parts, the window's own and the agent's, in the one card of the Thread (`thread_card`). The window's
//! part is short and whole; the agent's is cut where it is long (`SHOWN` rows, then `Show 52 more`, which opens the rest in place). What a row says is what the `/` menu says of the same
//! command, cut at the card's edge. A script knows the card as `chat-help-N`, a command as `chat-help-N-NAME` (the name without its slash) and the row that opens the rest as `chat-help-more-N`.

use super::thread_card::{self, Foot, Head, Row, Seat, ThreadCard};
use super::*;
use crate::chat::{HelpCard, HelpRow};

/// How many commands of the agent's part show before the row that opens the rest, as many as the `/` menu shows at once.
pub(super) const SHOWN: usize = OFFERS_SHOWN;

/// The name of the part that is the agent's: what the Thread calls it, or the word the `/` menu has for it where it has no name.
fn agent_words(card: &HelpCard) -> String {
    if card.who.trim().is_empty() { chat_offer::Section::Agent.words().to_string() } else { card.who.clone() }
}

/// A quiet line over a part of the card, in the small words of the card's figures.
fn part_head(words: impl Into<SharedString>, theme: Theme) -> AnyElement {
    div()
        .w_full()
        .h(px(thread_card::ROW))
        .px(px(thread_card::SIDE))
        .flex()
        .items_center()
        .text_size(px(thread_card::FIGURE))
        .text_color(dim(theme))
        .child(words.into())
        .into_any_element()
}

/// A command of the card: its name in the mono font, which is how the `/` menu sets it, and what it says of itself after it in the quiet ink, cut where the card is narrow.
fn command(ix: usize, row: &HelpRow, theme: Theme, mono: &SharedString) -> AnyElement {
    let slug = crate::probe::slug(row.name.trim_start_matches('/'), || "command".to_string());
    named(
        div()
            .w_full()
            .min_w_0()
            .h(px(thread_card::ROW))
            .px(px(thread_card::SIDE))
            .flex()
            .items_center()
            .gap(px(thread_card::GAP))
            .text_size(px(thread_card::NAME))
            .line_height(px(thread_card::LINE))
            .child(div().flex_none().font_family(mono.clone()).text_color(theme.text).child(SharedString::from(row.name.clone())))
            .child(div().flex_1().min_w_0().truncate().text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(SharedString::from(row.note.clone()))),
        move || format!("chat-help-{ix}-{slug}"),
    )
    .into_any_element()
}

/// What the card says in words, for Find: its head, the name of each part, and every command with what it says of itself (the commands behind `Show more` too: they are one press away).
pub(super) fn find_words(card: &HelpCard) -> String {
    let mut lines = vec![tr!("Commands in this Thread").to_string()];
    let say = |row: &HelpRow| format!("{} {}", row.name, row.note);
    if !card.window.is_empty() {
        lines.push(chat_offer::Section::Thread.words().to_string());
        lines.extend(card.window.iter().map(say));
    }
    if !card.agent.is_empty() {
        lines.push(agent_words(card));
        lines.extend(card.agent.iter().map(say));
    }
    lines.join("\n")
}

/// The card, in the place of the row at `ix`.
pub(super) fn draw(ix: usize, card: &HelpCard, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let key = format!("help-more-{ix}");
    let open = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
    let cut = card.agent.len() > SHOWN;
    let agent = if cut && !open { &card.agent[..SHOWN] } else { &card.agent[..] };
    let mut parts: Vec<AnyElement> = Vec::new();
    if !card.window.is_empty() {
        parts.push(part_head(chat_offer::Section::Thread.words(), theme));
        parts.extend(card.window.iter().map(|row| command(ix, row, theme, mono)));
    }
    if !agent.is_empty() {
        parts.push(part_head(agent_words(card), theme));
        parts.extend(agent.iter().map(|row| command(ix, row, theme, mono)));
    }
    let head = Head::new(("help", ix), tr!("Commands in this Thread")).mark(format!("chat-help-head-{ix}"));
    let mut frame = ThreadCard::new(Seat::Thread, theme).named(format!("chat-help-{ix}")).head(head).parts(parts);
    if cut {
        let name = format!("chat-help-more-{ix}");
        let stop = view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
        let toggle = view.clone();
        let words = if open { tr!("Show fewer").to_string() } else { tr_f!("Show {n} more", n = card.agent.len() - SHOWN) };
        frame = frame.foot(Foot::new().more(
            Row::new(("help-more", ix))
                .sign(glyph(assets::MORE, crate::controls::ICON_SMALL, theme.text_faint))
                .name(words)
                .press(move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                })
                .stop(stop, name.clone())
                .mark(name),
        ));
    }
    frame.element()
}
