//! The card of a review, under the turn it is of (item 4 of `build235_review_with_another_agent`). It stands under the strip of the turn's last answer, in the column of the answer, as
//! one card of the window's anatomy (`design::card`): its name (`Reviewed by Codex`), what the reviewer found (the first paragraph of its answer, or all of it once `Open` was
//! pressed), and its own actions at its bottom right with the main one last: `Dismiss`, `Open` and `Send to Claude Code`. A review that is still reading says so under its name, and one
//! that could not be done says why in the colour of a failure.
//!
//! The card is no row of the Thread and no message of the person: what a reviewer found is the window's own and the agent's session never holds it (`verdicts`, `kept`). `Send to`
//! only QUOTES the findings into the field, as the bar over a selection quotes (`chat_msgs::quote`), and says nothing to anyone: the person reads, writes on and sends.
//!
//! A script knows the card as `chat-review-card-ID` and its parts as `chat-review-title-ID`, `chat-review-words-ID`, `chat-review-open-ID`, `chat-review-send-ID` and
//! `chat-review-dismiss-ID`.

use super::verdicts::{State, Verdict, first_paragraph};
use super::*;
use crate::controls::chip;
use crate::design::{Tone, card as anatomy};

/// How many characters of the first paragraph the card shows before it says there is more: a first paragraph that is a page is not a summary.
pub(super) const FIRST_AT_MOST: usize = 600;

/// What the card of a review does when a button of it is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Act {
    /// Shows all of the answer, or only its first paragraph again.
    Open,
    /// Quotes the findings in the field.
    Send,
    /// Puts the card away; a review that is still reading is stopped.
    Dismiss,
}

/// What a row draws of the cards under it: the Thread's own agent, whom `Send to` names, and each card with whether it is open.
pub(super) struct Shown {
    pub main: String,
    pub cards: Vec<(Verdict, bool)>,
}

/// What the card shows of an answer: the first paragraph, cut where it is longer than `FIRST_AT_MOST` (with an ellipsis, at a whole letter), or all of the answer once it is open.
pub(super) fn words_of(answer: &str, open: bool) -> String {
    if open {
        return answer.trim().to_string();
    }
    let first = first_paragraph(answer);
    let kept = crate::graphemes::head(first, FIRST_AT_MOST);
    if kept.len() < first.len() { format!("{}\u{2026}", kept.trim_end()) } else { first.to_string() }
}

/// Whether there is more in an answer than the card shows closed, which is what `Open` is for.
pub(super) fn has_more(answer: &str) -> bool {
    words_of(answer, false) != answer.trim()
}

/// The words that go into the field when the findings are sent to the Thread's own agent: who reviewed, and the findings quoted, every line behind `> `.
pub(super) fn quote_of(who: &str, answer: &str) -> String {
    format!("{who} reviewed this turn and found:\n\n{}", crate::chat_msgs::quote(answer.trim()))
}

/// What a card calls itself: who reviewed, or is reviewing, or could not.
pub(super) fn title_of(card: &Verdict) -> String {
    match &card.state {
        State::Reading => format!("Reviewing with {}", card.who),
        State::Said(_) => format!("Reviewed by {}", card.who),
        State::Failed(_) => format!("{} could not review", card.who),
    }
}

/// The cards under the row `ix`, as elements: none unless the row is the last answer of a turn that is over and a review was asked for it.
pub(in crate::chat_ui) fn under(ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Vec<AnyElement> {
    let Some(shown) = view.read_with(cx, |this, cx| this.review_cards_at(ix, cx)).ok().flatten() else {
        return Vec::new();
    };
    let last = shown.cards.len().saturating_sub(1);
    shown
        .cards
        .iter()
        .enumerate()
        .map(|(n, (card, open))| {
            let card = one(card, *open, &shown.main, theme, view);
            // The row's gap lies between its children and not under the last one, so the card that comes after the cards (the changes card at the end of the turn) touched the last
            // card (2 points apart, where two cards are 8): the last card carries the gap under it.
            if n == last { div().w_full().pb(px(S2)).child(card).into_any_element() } else { card }
        })
        .collect()
}

/// One button of a card: a chip on the card's own tone, known to a script by `name`.
fn button(name: String, label: String, act: Act, id: u64, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let view = view.clone();
    let probe = name.clone();
    crate::probe::named(
        chip(SharedString::from(name), SharedString::from(label), theme).on(Tone::Raised).bright(act == Act::Send).on_click(move |_: &ClickEvent, window, cx| {
            view.update(cx, |this, cx| this.review_card_act(id, act, window, cx)).ok();
        }),
        move || probe,
    )
    .into_any_element()
}

/// One card.
fn one(card: &Verdict, open: bool, main: &str, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let id = card.id;
    let title = title_of(card);
    let line = match &card.state {
        State::Reading => Some(anatomy::sub(theme.text_dim).child("Reading what this turn changed")),
        State::Failed(why) => Some(anatomy::sub(theme.danger).child(SharedString::from(why.clone()))),
        State::Said(_) => None,
    };
    let body = card.answer().map(|answer| {
        let words = words_of(answer, open);
        // A view of its own for each of the two ways the card stands (the library sets the words that were added to a view a moment after the others).
        let part = id as usize * 2 + usize::from(open);
        named(
            div()
                .w_full()
                .text_size(px(THREAD_ROW))
                .line_height(relative(1.5))
                .text_color(theme.text)
                .child(prose_view_inked(("chat-review-words", part), SharedString::from(words), theme, None, view)),
            move || format!("chat-review-words-{id}"),
        )
    });
    let more = card.answer().is_some_and(has_more);
    let mut actions = vec![button(format!("chat-review-dismiss-{id}"), "Dismiss".to_string(), Act::Dismiss, id, theme, view)];
    if more {
        actions.push(button(format!("chat-review-open-{id}"), if open { "Close" } else { "Open" }.to_string(), Act::Open, id, theme, view));
    }
    if card.answer().is_some() && !main.is_empty() {
        actions.push(button(format!("chat-review-send-{id}"), format!("Send to {main}"), Act::Send, id, theme, view));
    }
    named(
        anatomy::frame(&theme, Tone::Raised)
            .id(("chat-review-card", id as usize))
            .w_full()
            .p(px(anatomy::PAD))
            .gap(px(anatomy::GAP))
            .child(named(anatomy::head(&theme, title, line), move || format!("chat-review-title-{id}")))
            .children(body)
            .child(anatomy::foot(actions)),
        move || format!("chat-review-card-{id}"),
    )
    .into_any_element()
}
