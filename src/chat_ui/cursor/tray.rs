//! The ring of the context in the card's row, its tip and its tray: what the agent itself said of its context, and nothing that Cursio made up.
//!
//! An agent says with each answer how many tokens its context holds (`used`) and how many its window can hold (`size`), and some say what the session cost (`chat::Usage`); Claude Code says
//! besides how its last turn used the prompt cache (`chat::CacheUsed`). None of them says how the context divides between a system prompt, tools and messages, so the tray has no such
//! pieces: its bar is what was said (the tokens used) against the window, and nothing is counted from the text on screen. omp does say it, but when it is asked and as lines of words
//! (`/context`), not as numbers that come with an answer: the tray has a button that asks (`Parts`), and the reply is the card of the command in the Thread, in omp's own words.
//! What is said is plain values (`readout`, `TipWords`, `Tray`), tested with no window (`tray/tests.rs`); what is drawn of them is below.
//!
//! Where an agent says that it compacts by itself (`chat::Limit`, which no agent but Claude Code answering `/context` says today) is a row with the room before it, and a hairline on the bar; the
//! room is distinct from what is left of the window, and nothing of it is drawn for an agent that said no point.
//!
//! The tray says the context ONCE: `37% · 74k of 200k` (`readout`), the same line that heads the tip over the ring. A part the agent did not say is a dash in its place, never a number
//! made up. Every count of tokens is written by `chat::compact` (`64.5k`, `300k`, `1.2M`): the tip, the tray, the cache line and the compaction button all call it, so one number is never
//! spelled two ways.

use super::*;
use crate::chat_ui::cache_hint::{self, Request, Tip as CacheTip};
use crate::chat_ui::calm::{RingTone, ring_tone};
use crate::chat_ui::Blocker;
use crate::reasons::Spot;
use gpui_kit::DismissEvent;
use std::{cell::Cell, rc::Rc};

/// How wide the tray is at least and at most.
const TRAY_MIN: f32 = 300.0;
const TRAY_MAX: f32 = 340.0;
/// How high the bar is: a groove as thin as a hairline of the card's own, with the used part of it filled and both ends round.
const BAR: f32 = 4.0;
/// How high a row of the tray is.
const ROW: f32 = 22.0;
/// How wide the hairline is that marks where the agent compacts by itself, and how far it stands out of the bar above and below.
const TICK: f32 = 1.5;
const TICK_OVER: f32 = 2.0;
/// What stands where the agent did not say a number.
pub(in crate::chat_ui) const DASH: &str = "\u{2014}";

/// What the foot of the tray offers about compacting: the one action of the tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Compact {
    /// The agent has no command to be told to compact by: no row is drawn.
    No,
    /// The row stands. `wait` is what stands in the way of a press now, and none where it is answered: the button is off, with the reason under it, while something does. `word` is the name of the
    /// command that the agent compacts by, which the row says and presses: `compact`, or `compress` for an agent that has only that.
    Row { wait: Option<Blocker>, word: &'static str },
    /// The agent is compacting its context now, as it says or as the press that this window sent a moment ago is waiting for: the row says so, and there is nothing to press.
    Busy,
}

/// What the foot of the tray is for an agent: `word` is the name that it compacts by when it is told `/NAME` (`chat_offer::Talk::compact_word`, none where it has no such command), `wait` what stands in
/// the way of a press (`ChatView::compact_blocker`, the one question that the palette's `Compact context` asks as well).
pub(in crate::chat_ui) fn compact_of(word: Option<&'static str>, wait: Option<Blocker>) -> Compact {
    match (wait, word) {
        (Some(Blocker::Compacting), _) => Compact::Busy,
        (wait, Some(word)) => Compact::Row { wait, word },
        (_, None) => Compact::No,
    }
}

/// What the foot of the tray offers besides compacting: to have the agent say what its context is made of, in its own words (`/context`, said to it as any words of the person are, and
/// answered in the Thread as the card of the command). The tray itself has no pieces of its own for it (see the top of this file): the parts are what the agent says, and are not counted here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Parts {
    /// The agent has no such command: no row is drawn.
    No,
    /// The row stands. `wait` is what stands in the way of a press now, as for `Compact::Row`: a look at the context is a command to the agent too, and waits for the same things.
    Row { wait: Option<Blocker> },
}

/// What the foot of the tray has for the breakdown: `says` is whether the agent answers `/context` itself (`chat_offer::Talk::shows_context`), `wait` what stands in the way of a press.
pub(in crate::chat_ui) fn parts_of(says: bool, wait: Option<Blocker>) -> Parts {
    if says { Parts::Row { wait } } else { Parts::No }
}

/// What the two buttons at the foot of the tray are, in one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Buttons {
    pub compact: Compact,
    pub parts: Parts,
}

impl Buttons {
    /// No agent, or none that has either command: no button.
    pub(in crate::chat_ui) const NONE: Buttons = Buttons { compact: Compact::No, parts: Parts::No };
}

impl Default for Buttons {
    fn default() -> Self {
        Buttons::NONE
    }
}

/// The buttons of the tray as the Thread has them now, shared with the tray that is open: the Thread writes it at every frame it draws (`ChatView::tray_buttons`) and the body of the tray reads it
/// at every frame it draws, so a tray that stays open follows the Thread: a turn that begins takes the button's answer away and says why, and the turn that ends gives it back.
pub(in crate::chat_ui) type Live = Rc<Cell<Buttons>>;

/// Whether the agent says that it is compacting its context now: the engine words a compaction that is at work as `Compacting context…`, or the same with the reason after it
/// (`Working.doing`, as the live line reads it).
pub(in crate::chat_ui) fn is_compacting(log: &chat::ChatLog) -> bool {
    log.working.as_ref().and_then(|working| working.doing.as_deref()).is_some_and(|doing| doing.starts_with("Compacting context"))
}

/// The small print under the cache rows of a Claude Thread's tip: the sentences of `cache_hint` but the one that gives the numbers of the last turn (`turn`), which the tray holds as its
/// one line of the cache: a number is said in one place, and the tip stays short.
pub(in crate::chat_ui) fn tip_print(cache: &CacheTip, turn: Option<&Request>) -> String {
    let counted = turn.and_then(cache_hint::request_words);
    cache.sentences.iter().filter(|sentence| Some(*sentence) != counted.as_ref()).cloned().collect::<Vec<_>>().join(" ")
}

/// How the share of the window that is used is written: whole percents, `<1%` for a count that is something and comes to less than one in a hundred (`figures::percent_words`). None where
/// there is no count or no window to put it against: a share is not made up, and not written as a dash either (the count and the window are, and say it).
fn percent_words(usage: &chat::Usage) -> Option<String> {
    usage.percent().filter(|_| usage.counted()).map(|percent| crate::figures::percent_words(percent, true))
}

/// What the agent said of its context, as ONE readout: `37% · 74k of 200k`. The count and the window are always said, each as a dash where the agent did not say it (`— of 1M`, `5k of —`),
/// and the share only where both were said: a number is never made up for what was not (`chat::readout`). None where the agent said neither a window nor a count: there is nothing to read.
pub(in crate::chat_ui) fn readout(usage: &chat::Usage) -> Option<String> {
    if usage.size == 0 && !usage.counted() {
        return None;
    }
    let used = if usage.counted() { chat::compact(usage.used) } else { DASH.to_string() };
    let size = if usage.size > 0 { chat::compact(usage.size) } else { DASH.to_string() };
    let said = tr_f!("{used} of {size}", used = used, size = size);
    Some(match percent_words(usage) {
        Some(percent) => format!("{percent} \u{b7} {said}"),
        None => said,
    })
}

/// What the tip of the ring says: a headline and, under it, small print of one line each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct TipWords {
    pub head: String,
    pub dim: Vec<String>,
}

/// The tip of the ring for what the agent said: the readout of the tray (`37% · 74k of 200k`) over what it cost where it said so. An agent that said what it cost and not how much its context
/// holds against a window has the cost for the headline, and the tokens it did count under it. None where there is no ring (`Usage::ring_words`).
pub(in crate::chat_ui) fn tip_of(usage: &chat::Usage) -> Option<TipWords> {
    let cost = usage.cost.as_ref().and_then(chat::Cost::words).map(|cost| tr_f!("{cost} so far", cost = cost));
    // A window and no count has no share to say (`Usage::ring_percent`): `0%` would be a number made up (`chat::readout`), and the ring is not drawn for it; with a cost, the cost is the headline.
    let Some(head) = usage.ring_percent().and_then(|_| readout(usage)) else {
        let mut dim = Vec::new();
        if usage.used > 0 {
            dim.push(tr_f!("{} tokens", chat::compact(usage.used)));
        }
        return Some(TipWords { head: cost?, dim });
    };
    Some(TipWords { head, dim: cost.into_iter().collect() })
}

/// A row of the tray: a name, its tokens or its cost, and the name that a script finds it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Row {
    pub name: String,
    pub value: String,
    pub probe: &'static str,
}

/// What the tray holds, as words and numbers.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::chat_ui) struct Tray {
    pub title: String,
    /// The readout (`37% · 74k of 200k`), or nothing where the agent said neither a window nor a count.
    pub readout: Option<String>,
    /// A window that the agent has not filled in yet: said under the readout in words, since the readout has only dashes for it.
    pub note: Option<String>,
    /// How much of the window is used, from nothing to the whole of it, for the bar. None where the window is not said: there is no bar to draw.
    pub filled: Option<f32>,
    /// What is left of the window and what it cost, each where the agent said what it takes to say it.
    pub rows: Vec<Row>,
    /// What the agent said of its last turn's use of the prompt cache, as ONE line: a tally of the turn, not a part of the context.
    pub cache: Option<String>,
    /// Where the agent compacts by itself, as a share of the window, for the hairline on the bar: none where the agent said no point inside the window.
    pub tick: Option<f32>,
}

/// The one line of the cache: `Last turn: 40.2k read, 1.5k written, 12 not cached`, each count only where the agent said it. None where it said none of them.
pub(in crate::chat_ui) fn cache_line(turn: &Request) -> Option<String> {
    let said = [
        turn.read.map(|tokens| tr_f!("{tokens} read", tokens = chat::compact(tokens))),
        turn.written.map(|tokens| tr_f!("{tokens} written", tokens = chat::compact(tokens))),
        turn.input.map(|tokens| tr_f!("{tokens} not cached", tokens = chat::compact(tokens))),
    ];
    let said: Vec<String> = said.into_iter().flatten().collect();
    (!said.is_empty()).then(|| tr_f!("Last turn: {said}", said = said.join(", ")))
}

/// The tray for what the agent said (`usage`) and, for a Claude Thread, what it said of its last turn (`turn`). An agent that says no window has no bar and no `Left in the window`. The
/// menu builds `tray_at`, which is this where the agent said no point; the tests of everything but the point ask for this one.
#[cfg(test)]
pub(in crate::chat_ui) fn tray_of(usage: &chat::Usage, turn: Option<&Request>) -> Tray {
    tray_at(usage, turn, None)
}

/// `tray_of` for an agent that said where it compacts by itself, `point` in tokens against this window (`ChatLog::compacts_at`): the point and the room before it are rows after what is left of
/// the window, which they are not, and the bar has a hairline where the point is. The room is about the point, which is the agent's own estimate, and is said where the agent has counted what its
/// context holds; a count that has reached the point has no room, and nothing is said of what the agent does about it. A point that is none, or none inside the window, is nothing at all.
pub(in crate::chat_ui) fn tray_at(usage: &chat::Usage, turn: Option<&Request>, point: Option<u64>) -> Tray {
    let mut rows = Vec::new();
    if usage.size > 0 && usage.counted() {
        rows.push(Row { name: tr!("Left in the window").to_string(), value: chat::compact(usage.size.saturating_sub(usage.used)), probe: "chat-usage-left" });
    }
    let point = point.filter(|at| *at > 0 && *at < usage.size);
    if let Some(at) = point {
        let about = |tokens: u64| tr_f!("about {count} tokens", count = cache_hint::about_words(tokens));
        rows.push(Row { name: tr!("Auto-compaction at").to_string(), value: about(at), probe: "chat-usage-compacts-at" });
        if let chat::auto_compact::Room::Left(left) = chat::auto_compact::room(usage, at) {
            rows.push(Row { name: tr!("Before auto-compaction").to_string(), value: about(left), probe: "chat-usage-room" });
        }
    }
    if let Some(cost) = usage.cost.as_ref().and_then(chat::Cost::words) {
        rows.push(Row { name: tr!("Cost so far").to_string(), value: cost, probe: "chat-usage-cost" });
    }
    Tray {
        title: tr!("Context usage").to_string(),
        readout: readout(usage),
        note: (usage.size > 0 && !usage.counted()).then(|| tr!("Not said by the agent yet").to_string()),
        filled: (usage.size > 0).then(|| if usage.counted() { (usage.used as f64 / usage.size as f64).clamp(0.0, 1.0) as f32 } else { 0.0 }),
        rows,
        cache: turn.and_then(cache_line),
        tick: point.map(|at| (at as f64 / usage.size as f64).clamp(0.0, 1.0) as f32),
    }
}

/// The colour of the ring for how full the context is: the grey of the bar's other controls, the warning colour from `calm::RING_FROM` and the red from
/// `calm::RING_DANGER`, each made legible on the pane's ground as the colour of a state's words is.
pub(in crate::chat_ui) fn ring_ink(tone: RingTone, theme: Theme) -> gpui_kit::Hsla {
    let color = match tone {
        RingTone::Calm => dim(theme),
        RingTone::Warn => theme.warn,
        RingTone::Danger => theme.danger,
    };
    legible_on(color, pane(theme), theme)
}

/// The digits of the tray's numbers, each as wide as the next, so that a figure that changes does not move what stands beside it.
fn digits() -> gpui_kit::FontFeatures {
    crate::chat_ui::motion::tabular()
}

/// The bar: a groove, `BAR` high, with the used part of the window filled in the ring's own colour. Both ends of the fill are round, so it ends calmly where the count ends; a count that is
/// something is never narrower than a dot, so that the bar does not read as nothing. Where the agent compacts by itself (`tick`, a share of the window) a hairline crosses the groove there: a
/// shape that no colour has to tell, so that it reads in either theme, and the row beside the bar says its number.
fn bar(filled: f32, tick: Option<f32>, ink: gpui_kit::Hsla, theme: Theme) -> Div {
    let track = div().relative().w_full().h(px(BAR)).flex().shaped(Form::Round).bg(theme.pill_hover);
    let fill = div().h_full().shaped(Form::Round).bg(ink).w(relative(filled)).when(filled > 0.0, |this| this.min_w(px(BAR)));
    let mut track = track.child(named(fill, || "chat-usage-used".to_string()));
    if let Some(tick) = tick {
        let mark = div().absolute().top(px(-TICK_OVER)).left(relative(tick.clamp(0.0, 1.0))).w(px(TICK)).h(px(BAR + 2.0 * TICK_OVER)).bg(theme.text.opacity(0.55));
        track = track.child(named(mark, || "chat-usage-tick".to_string()));
    }
    named(track, || "chat-usage-bar".to_string())
}

/// A row of the tray: the name at the left, in the quiet ink, and the value at the right.
fn line(theme: Theme, row: &Row) -> Div {
    let stand = div()
        .w_full()
        .h(px(ROW))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(row.name.clone())))
        .child(div().flex_none().font_features(digits()).text_size(px(12.5)).text_color(theme.text).child(SharedString::from(row.value.clone())));
    named(stand, || row.probe.to_string())
}

/// What the buttons at the foot of the tray can do, and who they tell: a press goes to the Thread (`view`) and lets the menu go (`menu`), as pressing a row of a menu does.
#[derive(Clone)]
pub(in crate::chat_ui) struct Doors {
    pub buttons: Live,
    pub view: WeakEntity<ChatView>,
    pub menu: WeakEntity<PopupMenu>,
}

/// A button of the foot of the tray, a quiet secondary one as every window of the product has it, that a script finds by `probe`. Pointed at, a button that can be pressed says the word that
/// it says to the agent (`slash`, none for a button that only tells what goes on). A button that waits is the library's own disabled one: the reason is the line under it (`body`).
fn action(probe: &'static str, words: &'static str, slash: &'static str, ready: bool, theme: Theme, press: impl Fn(&mut App) + 'static, menu: WeakEntity<PopupMenu>) -> Div {
    let button = widgets::button(probe, words, widgets::Kind::Secondary, theme)
        .disabled(!ready)
        .when(ready && !slash.is_empty(), |this| this.tooltip(slash))
        .on_click(move |_, _, cx| {
            menu.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
            press(cx);
        });
    named(div().flex_none().child(button), move || probe.to_string())
}

/// The body of the tray, drawn in the look as it is on each frame (`live`): the title, the readout, the bar, the rows, the one line of the cache and, where the agent has them, the buttons.
pub(in crate::chat_ui) fn body(tray: Tray, tone: RingTone, live: LiveTheme, doors: Doors) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |_, _| {
        let theme = live.get();
        let ink = ring_ink(tone, theme);
        let title = named(div().text_size(px(12.0)).font_weight(crate::theme::medium()).text_color(dim(theme)).child(SharedString::from(tray.title.clone())), || "chat-usage-title".to_string());
        let mut card = div().w_full().flex().flex_col().gap(px(10.0)).py(px(4.0)).text_color(theme.text).child(title);
        if let Some(readout) = &tray.readout {
            let readout = div().font_features(digits()).text_size(px(15.0)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(readout.clone()));
            card = card.child(named(readout, || "chat-usage-full".to_string()));
        }
        if let Some(filled) = tray.filled {
            card = card.child(bar(filled, tray.tick, ink, theme));
        }
        if let Some(note) = &tray.note {
            card = card.child(div().text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(note.clone())));
        }
        if !tray.rows.is_empty() {
            card = card.child(div().w_full().flex().flex_col().children(tray.rows.iter().map(|row| line(theme, row))));
        }
        if let Some(cache) = &tray.cache {
            card = card.child(named(div().w_full().font_features(digits()).text_size(px(11.5)).text_color(dim(theme)).child(SharedString::from(cache.clone())), || "chat-usage-turn".to_string()));
        }
        let mut foot = div().w_full().flex().flex_col().items_start().gap(px(6.0));
        let mut buttons = false;
        // What the buttons are NOW: the Thread writes it at every frame (`Live`), and the body is drawn at every frame that the tray is open.
        let Buttons { compact, parts } = doors.buttons.get();
        // The breakdown comes first: it only looks, and the button that sums the context up, which changes it, is the last thing in the tray.
        if let Parts::Row { wait } = parts {
            let view = doors.view.clone();
            foot = foot.child(action("chat-usage-parts", tr!("Context breakdown"), "/context", wait.is_none(), theme, move |cx| drop(view.update(cx, |this, cx| this.press_context_parts(cx))), doors.menu.clone()));
            buttons = true;
        }
        match compact {
            Compact::No => {}
            Compact::Row { wait, word } => {
                let view = doors.view.clone();
                // The button says the name that the agent compacts by, and presses it: Hermes Agent has `/compress` and no `/compact`.
                let slash = if word == "compress" { "/compress" } else { "/compact" };
                // The press that the palette's `Compact context` makes as well (`compact_by_name.rs`), asked again of the Thread as it is when it is made.
                let press = move |cx: &mut App| drop(view.update(cx, |this, cx| this.press_compact(word, cx)));
                foot = foot.child(action("chat-usage-compact", tr!("Compact context"), slash, wait.is_none(), theme, press, doors.menu.clone()));
                buttons = true;
            }
            Compact::Busy => {
                foot = foot.child(action("chat-usage-compact", tr!("Compacting\u{2026}"), "", false, theme, |_| {}, doors.menu.clone()));
                buttons = true;
            }
        }
        // A button that waits says what for, in words under it: a tip that needs the pointer to rest on a button that does not answer is a button that looks broken. It says what stands in the way
        // (`Blocker`), the same words as the palette's row, and not that something does.
        let waits = match (compact, parts) {
            (Compact::Row { wait: Some(blocker), .. }, _) | (_, Parts::Row { wait: Some(blocker) }) => Some(blocker),
            _ => None,
        };
        // `Compacting…` says itself in the row that is there, and is not said twice.
        if let Some(blocker) = waits.filter(|_| compact != Compact::Busy) {
            foot = foot.child(named(div().text_size(px(11.5)).text_color(dim(theme)).child(blocker.reason().at(Spot::Tray)), || "chat-usage-why".to_string()));
        }
        if buttons {
            card = card.child(foot);
        }
        card
    }
}

/// The menu of the ring: the tray of what the agent said, and, where the agent has them, what to do about a context that fills up, as buttons in it: to have the agent say what it is made of
/// (`/context`) and to have it sum it up (`/compact`, or `/compress` where that is the name it has), each said to it as any words of the person are. It is also what the overflow lists for a
/// ring that the bar has no room for.
pub(in crate::chat_ui) fn usage_menu(
    usage: chat::Usage,
    turn: Option<Request>,
    point: Option<u64>,
    buttons: Live,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, cx| {
        let tone = usage.percent().map_or(RingTone::Calm, ring_tone);
        let doors = Doors { buttons: buttons.clone(), view: view.clone(), menu: cx.entity().downgrade() };
        // One disabled item holds the whole tray: it is drawn at every frame that the menu is open, and its buttons answer the pointer themselves.
        menu.min_w(px(TRAY_MIN)).max_w(px(TRAY_MAX)).item(crate::controls::menu_item(body(tray_at(&usage, turn.as_ref(), point), tone, live.clone(), doors)).disabled(true))
    }
}

/// What builds the view of the ring's tip: the headline and its small print, with what is known of the prompt cache under them (`cache_hint`).
type RingTip = Box<dyn Fn(&mut Window, &mut App) -> gpui_kit::AnyView>;

/// What the session has used of its context, as a ring in the bar of the card (`slots`) that is as full as the context is: its tip says how full and how much of how much
/// (`37% · 74k of 200k`) and what it cost; a click opens the tray. The ring is there where the agent has counted what its context holds against the window it named (one that named
/// its window and never counted it has none, `Usage::ring_words`), grey while there is
/// plenty and the colour of a warning as the context fills up (`ring_ink`); it draws no number. An agent that says what it cost and not how much it holds has the cost in words in place
/// of the ring. The button is a round one as high as the bar, with the ring in it. A Claude Thread whose prompt cache can be spoken of (`cache`) has its tip say so under the readout
/// (`cache_hint`), and its tray the numbers of its last turn in one line (`turn`) and, where the agent said where it compacts by itself, that point and the room before it (`point`, in tokens).
#[allow(clippy::too_many_arguments)]
pub(in crate::chat_ui) fn usage_ring(
    usage: Option<&chat::Usage>,
    turn: Option<Request>,
    point: Option<u64>,
    buttons: Live,
    live: LiveTheme,
    view: &WeakEntity<ChatView>,
    cache: Option<&CacheTip>,
    gap: f32,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    let Some((usage, words)) = usage.and_then(|usage| usage.ring_words().map(|words| (usage, words))) else {
        forget_named("chat-usage");
        forget_named("chat-context-ring");
        return None;
    };
    let theme = live.get();
    let ground = pane(theme);
    let color = ring_ink(usage.ring_percent().map_or(RingTone::Calm, ring_tone), theme);
    let mark = match usage.ring_percent() {
        Some(percent) => named(div().flex().items_center().child(widgets::ring(usage.ring_share().unwrap_or(percent as f64), super::super::slots::RING, color)), || "chat-context-ring-mark".to_string()).into_any_element(),
        None => super::super::cards::chip_words(SharedString::from(words)).text_color(color).into_any_element(),
    };
    // The ring is a control of the card's row, whose chips have no fill at rest and the wash of the pointer's own under it (`Theme::pill_hover`, as the chip of the model has it); its colour says
    // how full the window is, and its box is as high as the controls beside it (`slots::HEIGHT`).
    let look = ButtonCustomVariant::new(cx).color(ground.opacity(0.0)).foreground(color).hover(theme.pill_hover).active(crate::design::press(&theme));
    // The ring by itself is a round button; the words of a cost are what make it wider.
    let bare = usage.ring_percent().is_some();
    let button = Button::new("chat-usage-menu")
        .custom(look)
        .compact()
        .with_size(Size::XSmall)
        .h(px(super::super::slots::HEIGHT))
        .min_w(px(super::super::slots::HEIGHT))
        .shaped(super::super::field::chip_form())
        .when(bare, |this| this.p_0())
        .when(!bare, |this| this.px(px(super::super::field::CARD_CHIP_SIDE)))
        .tab_stop(true)
        .key_context(crate::controls::stop_context("chat-usage"))
        .child(mark);
    let menu = usage_menu(usage.clone(), turn, point, buttons, live, view.clone());
    let said = tip_of(usage)?;
    let tip: RingTip = match cache {
        Some(cache) => Box::new(widgets::tip_stack_of(cache.all_rows(said.head), said.dim, Some(SharedString::from(tip_print(cache, turn.as_ref()))), theme)),
        None => Box::new(widgets::tip_stack_of(vec![(SharedString::from(said.head), None)], said.dim, None, theme)),
    };
    let chip = widgets::list_button("chat-usage", button, Anchor::BottomRight, menu, tip).gap(gap);
    Some(named(named(chip, || "chat-usage".to_string()), || "chat-context-ring".to_string()).into_any_element())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod holds_tests;
#[cfg(test)]
mod empty_ring_tests;
#[cfg(test)]
mod limit_tests;
