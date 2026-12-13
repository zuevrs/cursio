//! The card of a review, under the turn it is of. It stands under the strip of the turn's last answer, in the column of the answer, as
//! one card of the window's anatomy (`design::card`): its name (`Reviewed by Codex`), what the reviewer found (the first paragraph of its answer, or all of it once `Open` was
//! pressed), and its own actions at its bottom right with the main one last: `Dismiss`, `Open` and `Send to Claude Code`. A review that is still reading shows that it is at work: the
//! mark that tells work everywhere in the window (the sign of three dots, `work_motion`) and the seconds since the press, from the first frame, after its name (`Reviewing with Codex · 12s`);
//! under its name it says `Starting Codex…` until the reviewer's pane is up and what it reads after, and its foot has ONE button, `Stop`, which says what it does. One that could not be
//! done says why in the colour of a failure, and its foot has `Dismiss`.
//!
//! The card is no row of the Thread and no message of the person: what a reviewer found is the window's own and the agent's session never holds it (`verdicts`, `kept`). `Send to`
//! only QUOTES the findings into the field, as the bar over a selection quotes (`chat_msgs::quote`), and says nothing to anyone: the person reads, writes on and sends. The card reads no
//! clock either: the window tells it how long the review has gone on (`Going`), so that a test moves the clock and the card follows.
//!
//! A script knows the card as `chat-review-card-ID` and its parts as `chat-review-title-ID`, `chat-review-line-ID-WORDS` (the line under the name), `chat-review-words-ID`,
//! `chat-review-open-ID`, `chat-review-send-ID` and `chat-review-dismiss-ID`; and, while the review reads, `chat-review-secs-ID` (the box of the seconds, also named by them,
//! `chat-review-secs-ID-12s`), `work-turning-chat-review-mark-ID` (`work-still-` where motion is not wanted) and `chat-review-stop-ID`, the button that takes the place of `Dismiss` then.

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
    /// Puts the card away.
    Dismiss,
    /// The button of a review that is still reading: it is stopped, its pane is closed and its card put away.
    Stop,
}

/// How a review that reads goes on, as the window tells it to the card: how many seconds it is since the press, and whether the reviewer's pane is up (the card says `Starting` until it is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Going {
    pub secs: u64,
    pub up: bool,
}

/// What a row draws of the cards under it: the Thread's own agent, whom `Send to` names, and each card with whether it is open and, for a card that reads, how it goes on.
pub(super) struct Shown {
    pub main: String,
    /// Each card, whether it is open, how it goes on if it reads, and how many of its findings stand on lines of the review.
    pub cards: Vec<(Verdict, bool, Option<Going>, usize)>,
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
    tr_f!("{who} reviewed this turn and found:\n\n{}", crate::chat_msgs::quote(answer.trim()), who = who)
}

/// What a card calls itself: who reviewed, or is reviewing, or could not.
pub(super) fn title_of(card: &Verdict) -> String {
    match &card.state {
        State::Reading => eye_tip_of(&card.who),
        State::Said(_) => tr_f!("Reviewed by {}", card.who),
        State::Failed(_) => tr_f!("{} could not review", card.who),
    }
}

/// What a review that reads says of itself, on its card and on the eye under the turn it is of: `Reviewing with Codex`.
pub(super) fn eye_tip_of(who: &str) -> String {
    tr_f!("Reviewing with {}", who)
}

/// How long a review has gone on, in the words of the live line (`12s`, `1m 5s`), and `0s` at the press, where the live line has none to say yet.
fn seconds_words(secs: u64) -> String {
    if secs == 0 { "0s".to_string() } else { crate::elapsed::took_secs(secs) }
}

/// The cards under the row `ix`, as elements: none unless the row is the last answer of a turn that is over and a review was asked for it.
pub(in crate::chat_ui) fn under(ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Vec<AnyElement> {
    let Some(shown) = view.read_with(cx, |this, cx| this.review_cards_at(ix, cx)).ok().flatten() else {
        return Vec::new();
    };
    // A row that comes after the answer stands a step under its last card, as under any row: it needs no room from the card.
    let followed = view.read_with(cx, |this, _| this.slots.get(ix).is_some_and(|slot| slot.over)).unwrap_or(false);
    let last = shown.cards.len().saturating_sub(1);
    shown
        .cards
        .iter()
        .enumerate()
        .map(|(n, (card, open, going, stand))| {
            // The card stands out of the words' edge as every plate of the Thread does (`user_box::OUTDENT`), and a step under the answer, as every row does: the answer's column has `S2`
            // between its children, and the first card takes the rest of the step.
            let card = div().ml(px(-crate::chat_ui::user_box::OUTDENT)).child(one(card, *open, *going, *stand, &shown.main, theme, view));
            let card = if n == 0 { card.mt(px(crate::chat_ui::list_slots::STEP - S2)) } else { card };
            // The row's gap lies between its children and not under the last one, so a card that comes after the cards with no room of its own touched the last
            // card (2 points apart, where two cards are 8): the last card carries the gap under it where no row follows to give a step.
            if n == last && !followed { card.pb(px(S2)).into_any_element() } else { card.into_any_element() }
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

/// The seconds of a review that reads and the mark that tells work, after the name, in the head's own row: the seconds are plain words in digits of one width (`motion::tabular`), which a
/// second changes where they stand, and the mark is the sign of the window (`work_motion::mark`), in the box that it has wherever it stands. Both go in the frame that has the answer.
fn counting(id: u64, secs: u64, theme: Theme) -> Vec<AnyElement> {
    let words = seconds_words(secs);
    let says = crate::probe::slug(&words, || "seconds".to_string());
    let seconds = div()
        .flex_none()
        .text_size(px(anatomy::SUB))
        .line_height(px(anatomy::SUB_LINE))
        .text_color(theme.text_dim)
        .font_features(crate::chat_ui::motion::tabular())
        .child(SharedString::from(format!("\u{b7} {words}")));
    let seconds = named(named(seconds, move || format!("chat-review-secs-{id}")), move || format!("chat-review-secs-{id}-{says}"));
    let mark = crate::work_motion::mark(crate::work_motion::Place::Review, crate::work_motion::Size::Tile, true, theme.working(), crate::work_motion::Beat::own(("chat-review-mark", id)));
    vec![seconds.into_any_element(), mark]
}

/// The room between the row of the name of a card and the line under it: the one that `design::card::head` keeps between its parts, which that module does not say to others.
const HEAD_LINES_GAP: f32 = 2.0;

/// One card.
fn one(card: &Verdict, open: bool, going: Option<Going>, stand: usize, main: &str, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let id = card.id;
    let title = title_of(card);
    // Under its name, what it does while it reads: that the reviewer starts until its pane is up, and what it reads after.
    let line = match &card.state {
        State::Reading if going.is_some_and(|going| !going.up) => Some(tr_f!("Starting {who}\u{2026}", who = card.who.as_str())),
        State::Reading => Some(tr!("Reading what this turn changed").to_string()),
        State::Failed(why) => Some(why.clone()),
        // The findings that name a file and a line stand on that line in the review of the changes; the answer below is what the reviewer said, whole.
        State::Said(_) if stand > 0 => Some(tr_n!(stand, "{n} finding is marked on its line in Review", "{n} findings are marked on their lines in Review")),
        State::Said(_) => None,
    };
    let line = line.map(|words| {
        let says = crate::graphemes::head(&crate::probe::slug(&words, || "line".to_string()), 64).to_string();
        let ink = if matches!(card.state, State::Failed(_)) { theme.danger } else { theme.text_dim };
        named(anatomy::sub(ink).child(SharedString::from(words)), move || format!("chat-review-line-{id}-{says}"))
    });
    let after_name = match (&card.state, going) {
        (State::Reading, Some(going)) => counting(id, going.secs, theme),
        _ => Vec::new(),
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
    // The foot says what its button does: a review that reads has ONE, `Stop`; an answer has `Dismiss`, `Open` and `Send to`; a review that could not be done has `Dismiss`.
    let actions = if card.state == State::Reading {
        vec![button(format!("chat-review-stop-{id}"), tr!("Stop").to_string(), Act::Stop, id, theme, view)]
    } else {
        let mut actions = vec![button(format!("chat-review-dismiss-{id}"), tr!("Dismiss").to_string(), Act::Dismiss, id, theme, view)];
        if card.answer().is_some_and(has_more) {
            actions.push(button(format!("chat-review-open-{id}"), if open { tr!("Close") } else { tr!("Open") }.to_string(), Act::Open, id, theme, view));
        }
        if card.answer().is_some() && !main.is_empty() {
            actions.push(button(format!("chat-review-send-{id}"), tr_f!("Send to {main}", main = main), Act::Send, id, theme, view));
        }
        actions
    };
    // The name, then what counts after it (the seconds and the mark of a review that reads), in one row of the head's own height: where they go the name does not move.
    let named_row = div().flex().items_center().gap(px(S1)).child(div().min_w_0().child(anatomy::head(&theme, title, None::<gpui_kit::Div>))).children(after_name);
    let head = div().flex().flex_col().gap(px(HEAD_LINES_GAP)).child(named_row).children(line);
    named(
        anatomy::frame(&theme, Tone::Raised)
            // A card of the Thread's column has the Thread's one corner, as the card of what a turn changed has.
            .shaped(crate::design::Form::Card)
            .id(("chat-review-card", id as usize))
            .w_full()
            .p(px(anatomy::PAD))
            .gap(px(anatomy::GAP))
            .child(named(head, move || format!("chat-review-title-{id}")))
            .children(body)
            .child(anatomy::foot(actions)),
        move || format!("chat-review-card-{id}"),
    )
    .into_any_element()
}
