//! The ring of the context in the card's row, its tip and its tray: what the agent itself said of its context, and nothing that Cursio made up.
//!
//! An agent says with each answer how many tokens its context holds (`used`) and how many its window can hold (`size`), and some say what the session cost (`chat::Usage`); Claude Code says
//! besides how its last turn used the prompt cache (`chat::CacheUsed`). None of them says how the context divides between a system prompt, tools and messages, so the tray has no such
//! pieces: its bar is what was said (the tokens used) and what is left of the window, and a bar of more pieces is more `Piece`s made from an agent that says them, never a share counted
//! from the text on screen. omp does say it, but when it is asked and as lines of words (`/context`), not as numbers that come with an answer: the tray has a row that asks (`Parts`), and the
//! reply is the card of the command in the Thread, in omp's own words. What is said is plain values (`TipWords`, `Tray`), tested with no window (`tray_tests.rs`); what is drawn of them is below.
//!
//! Every count of tokens is written by `chat::compact` (`64.5k`, `300k`, `1.2M`): the tip, the tray, the cache words and the compaction row all call it, so one number is never spelled two ways.

use super::*;
use crate::chat_ui::cache_hint::{self, Request, Tip as CacheTip};
use crate::chat_ui::calm::{RingTone, ring_tone};
use std::cell::Cell;
use std::rc::Rc;

/// How wide the tray is at least and at most.
const TRAY_MIN: f32 = 300.0;
const TRAY_MAX: f32 = 340.0;
/// How high the bar is, and how high the strip is that the pointer finds its pieces in (the bar is centred in it).
const BAR: f32 = 5.0;
const BAR_HIT: f32 = 14.0;
/// What stands between two pieces of the bar, and the least a piece with tokens in it is wide.
const BAR_GAP: f32 = 1.0;
const PIECE_LEAST: f32 = 4.0;
/// How high a row of the tray is, and how wide the dot at its start.
const ROW: f32 = 24.0;
const DOT: f32 = 8.0;
/// How far the box of a row reaches past the column that the title, the bar and the numbers stand in: what a menu item pads its content with (`gpui-component`'s `INNER_PADDING`), so that
/// the text of every row stands under the title and a lit row is as wide as the item under the tray is when the pointer is on it.
const BLEED: f32 = 8.0;
/// How much the pieces that are not under the pointer give up of their colour while one is.
const OTHERS: f32 = 0.45;

/// What the foot of the tray offers about compacting: the one action of the tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Compact {
    /// The agent has no command to be told to compact by: no row is drawn.
    No,
    /// The row stands. `ready` is whether pressing it is answered now: the agent is up and nothing is at work in the Thread. `word` is the name of the command that the agent compacts by, which the row
    /// says and presses: `compact`, or `compress` for an agent that has only that.
    Row { ready: bool, word: &'static str },
    /// The agent is compacting its context now: the row says so, and there is nothing to press.
    Busy,
}

/// What the foot of the tray is for an agent: `word` is the name that it compacts by when it is told `/NAME` (`chat_offer::Talk::compact_word`, none where it has no such command), `ready` whether the
/// Thread is up and at rest, `compacting` whether the agent says it is compacting (`is_compacting`).
pub(in crate::chat_ui) fn compact_of(word: Option<&'static str>, ready: bool, compacting: bool) -> Compact {
    match (compacting, word) {
        (true, _) => Compact::Busy,
        (false, Some(word)) => Compact::Row { ready, word },
        (false, None) => Compact::No,
    }
}

/// What the foot of the tray offers besides compacting: to have the agent say what its context is made of, in its own words (`/context`, said to it as any words of the person are, and
/// answered in the Thread as the card of the command). The tray itself has no pieces of its own for it (see the top of this file): the parts are what the agent says, and are not counted here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Parts {
    /// The agent has no such command: no row is drawn.
    No,
    /// The row stands. `ready` is whether pressing it is answered now, as for `Compact::Row`.
    Row { ready: bool },
}

/// What the foot of the tray has for the breakdown: `says` is whether the agent answers `/context` itself (`chat_offer::Talk::shows_context`), `ready` whether the Thread is up and at rest.
pub(in crate::chat_ui) fn parts_of(says: bool, ready: bool) -> Parts {
    if says { Parts::Row { ready } } else { Parts::No }
}

/// Whether the agent says that it is compacting its context now: the engine words a compaction that is at work as `Compacting context…`, or the same with the reason after it
/// (`Working.doing`, as the live line reads it).
pub(in crate::chat_ui) fn is_compacting(log: &chat::ChatLog) -> bool {
    log.working.as_ref().and_then(|working| working.doing.as_deref()).is_some_and(|doing| doing.starts_with("Compacting context"))
}

/// The small print under the cache rows of a Claude Thread's tip: the sentences of `cache_hint` but the one that gives the numbers of the last turn (`turn`), which the tray holds as its
/// `Last turn` rows: a number is said in one place, and the tip stays short.
pub(in crate::chat_ui) fn tip_print(cache: &CacheTip, turn: Option<&Request>) -> String {
    let counted = turn.and_then(cache_hint::request_words);
    cache.sentences.iter().filter(|sentence| Some(*sentence) != counted.as_ref()).cloned().collect::<Vec<_>>().join(" ")
}

/// What the tip of the ring says: a headline and, under it, small print of one line each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct TipWords {
    pub head: String,
    pub dim: Vec<String>,
}

/// The tip of the ring for what the agent said: `22% context used` over `64.5k / 300k tokens`, and what it cost where it said so. An agent that said what it cost and not how big its
/// window is has the cost for the headline and the tokens under it. None where it said neither a window nor a cost: the ring is not drawn then either.
pub(in crate::chat_ui) fn tip_of(usage: &chat::Usage) -> Option<TipWords> {
    let cost = usage.cost.as_ref().and_then(chat::Cost::words);
    let mut dim = Vec::new();
    // A window and no count has no share to say (`Usage::ring_percent`): `0%` would be a number made up (`chat::readout`), and the ring is not drawn for it; with a cost, the cost is the headline.
    let Some(percent) = usage.ring_percent() else {
        let cost = cost?;
        if usage.used > 0 {
            dim.push(tr_f!("{} tokens", chat::compact(usage.used)));
        }
        return Some(TipWords { head: tr_f!("{cost} so far", cost = cost), dim });
    };
    dim.push(tr_f!("{used} / {size} tokens", used = chat::compact(usage.used), size = chat::compact(usage.size)));
    dim.extend(cost.map(|cost| tr_f!("{cost} so far", cost = cost)));
    Some(TipWords { head: tr_f!("{percent}% context used", percent = percent), dim })
}

/// What a piece of the bar is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Shade {
    /// What the agent says its context holds: the colour of the ring, which says how full the window is.
    Used,
    /// What is left of the window.
    Free,
}

/// A piece of the bar: tokens that the agent's own numbers account for, and a name for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Piece {
    pub name: String,
    pub tokens: u64,
    pub shade: Shade,
}

/// A row of the tray: a name, its tokens or its cost, the name that a script finds it by and, when it is a piece of the bar, which one (the pointer over the row lights the piece and the
/// other way).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Row {
    pub name: String,
    pub value: String,
    pub probe: &'static str,
    pub piece: Option<usize>,
}

/// What the tray holds, as words and numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Tray {
    pub title: String,
    /// `22% full`, where the agent says how big its window is.
    pub full: Option<String>,
    /// `64.5k / 300k tokens`, or the tokens alone where the window is not said, or nothing where neither is.
    pub of: String,
    /// The bar: the pieces in the order of the agent's words, the free rest of the window last. None where the window is not said.
    pub pieces: Vec<Piece>,
    pub rows: Vec<Row>,
    /// What the agent said of its last turn's use of the prompt cache, each under its own name: a tally of the turn, not a part of the context, so it is no piece of the bar.
    pub last_turn: Vec<Row>,
}

/// The tray for what the agent said (`usage`) and, for a Claude Thread, what it said of its last turn (`turn`). The bar is `Used` and the free rest of the window; an agent that says
/// more is a piece more here, and an agent that says no window has no bar and no `Full`.
pub(in crate::chat_ui) fn tray_of(usage: &chat::Usage, turn: Option<&Request>) -> Tray {
    // A window with no count in it is a window that the agent has not filled in yet: the tray says so and has no numbers made up for it (`chat::readout`).
    let known = usage.size > 0 && usage.counted();
    let used_here = usage.used.min(usage.size);
    let mut pieces = Vec::new();
    if known {
        pieces.push(Piece { name: tr!("Used").to_string(), tokens: used_here, shade: Shade::Used });
        pieces.push(Piece { name: tr!("Left in the window").to_string(), tokens: usage.size - used_here, shade: Shade::Free });
    }
    // Where the window is not said the line under the title says the tokens, and a row of them would say the same number again.
    let mut rows = Vec::new();
    if known {
        rows.push(Row { name: tr!("Used").to_string(), value: chat::compact(usage.used), probe: "chat-usage-used", piece: Some(0) });
        rows.push(Row { name: tr!("Left in the window").to_string(), value: chat::compact(usage.size.saturating_sub(usage.used)), probe: "chat-usage-left", piece: Some(1) });
    }
    if let Some(cost) = usage.cost.as_ref().and_then(chat::Cost::words) {
        rows.push(Row { name: tr!("Cost so far").to_string(), value: cost, probe: "chat-usage-cost", piece: None });
    }
    let mut last_turn = Vec::new();
    if let Some(turn) = turn {
        let said = [
            (tr!("Read from the cache"), turn.read, "chat-usage-turn-read"),
            (tr!("Written to the cache"), turn.written, "chat-usage-turn-written"),
            (tr!("Not cached"), turn.input, "chat-usage-turn-fresh"),
        ];
        for (name, tokens, probe) in said {
            last_turn.extend(tokens.map(|tokens| Row { name: name.to_string(), value: chat::compact(tokens), probe, piece: None }));
        }
    }
    Tray {
        title: tr!("Context usage").to_string(),
        full: usage.percent().filter(|_| known).map(|percent| tr_f!("{percent}% full", percent = percent)),
        of: match (known, usage.used) {
            (true, _) => tr_f!("{used} / {size} tokens", used = chat::compact(usage.used), size = chat::compact(usage.size)),
            (false, 0) if usage.size > 0 => tr!("Not said by the agent yet").to_string(),
            (false, 0) => String::new(),
            (false, used) => tr_f!("{} tokens", chat::compact(used)),
        },
        pieces,
        rows,
        last_turn,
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

/// Which piece of the bar the pointer is on, or the row of it: the same number for both, so that each lights the other. It lives as long as the open tray does.
pub(in crate::chat_ui) type Lit = Rc<Cell<Option<usize>>>;

/// What a part of the tray does when the pointer comes onto it or goes off it: it lights piece `ix`, or stops lighting it.
fn light(lit: &Lit, ix: usize) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let lit = lit.clone();
    move |hovered, window, _| {
        let now = if *hovered { Some(ix) } else { lit.get().filter(|on| *on != ix) };
        if lit.get() != now {
            lit.set(now);
            window.refresh();
        }
    }
}

/// The colour of a piece in `theme`: the ring's own for what is used, the groove of a bar for what is left.
fn shade_ink(shade: Shade, ink: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    match shade {
        Shade::Used => ink,
        Shade::Free => theme.pill_hover,
    }
}

/// The bar: ONE strip, `BAR` high, with a piece as wide as its tokens, `BAR_GAP` between pieces, the ends of the strip round, and the last piece taking what the rest leave. A piece
/// with no tokens is not drawn; a piece with some is never narrower than `PIECE_LEAST`. None where there is nothing to divide.
fn bar(pieces: &[Piece], ink: gpui_kit::Hsla, theme: Theme, lit: &Lit, on: Option<usize>) -> Option<Div> {
    let total: u64 = pieces.iter().map(|piece| piece.tokens).sum();
    let drawn: Vec<(usize, &Piece)> = pieces.iter().enumerate().filter(|(_, piece)| piece.tokens > 0).collect();
    if total == 0 || drawn.is_empty() {
        return None;
    }
    let last = drawn.len() - 1;
    let mut strip = div().w_full().h(px(BAR_HIT)).flex().items_center();
    for (at, (ix, piece)) in drawn.iter().enumerate() {
        let ix = *ix;
        let fill = div().w_full().h(px(BAR)).bg(shade_ink(piece.shade, ink, theme)).opacity(if on.is_some_and(|on| on != ix) { OTHERS } else { 1.0 });
        // The ends of the whole strip are round and the places where two pieces meet are not.
        let fill = match (at == 0, at == last) {
            (true, true) => fill.shaped(Form::Round),
            (true, false) => fill.shaped_left(Form::Round),
            (false, true) => fill.shaped_right(Form::Round),
            (false, false) => fill,
        };
        let cell = div().id(("chat-usage-piece", ix)).h_full().flex().items_center().min_w(px(PIECE_LEAST + if at > 0 { BAR_GAP } else { 0.0 })).on_hover(light(lit, ix));
        let cell = if at == last { cell.flex_1() } else { cell.w(relative(piece.tokens as f32 / total as f32)) };
        let cell = if at > 0 { cell.pl(px(BAR_GAP)) } else { cell };
        strip = strip.child(named(cell.child(fill), move || format!("chat-usage-piece-{ix}")));
    }
    Some(strip)
}

/// The digits of the tray's numbers, each as wide as the next, so that a figure that changes does not move what stands beside it.
fn digits() -> gpui_kit::FontFeatures {
    crate::chat_ui::motion::tabular()
}

/// What starts a row of the tray.
#[derive(Clone, Copy)]
enum Dot {
    /// Nothing: no row of the tray has a dot, so the names stand where the title does.
    Gone,
    /// The room of a dot, empty: another row has one, and the names stand in one column.
    Room,
    /// The dot of the row's piece, in its colour.
    Of(gpui_kit::Hsla, Shade),
}

/// A row of the tray: its dot, the name, and the value at the right. The row's box reaches `BLEED` past the column of the text, so that the text stands where the title and the bar
/// do. A row that is a piece of the bar lights it when the pointer is on it, and is lit when the pointer is on the piece.
fn line(theme: Theme, id: (&'static str, usize), row: &Row, dot: Dot, lit: Option<(&Lit, usize)>, is_lit: bool) -> Div {
    let hot = lit.map(|(lit, ix)| light(lit, ix));
    let slot = div().flex_none().size(px(DOT));
    let mark = match dot {
        Dot::Gone => None,
        Dot::Room => Some(slot),
        Dot::Of(ink, shade) => {
            let dot = slot.shaped(Form::Round);
            Some(match shade {
                Shade::Used => dot.bg(ink),
                // What is left is drawn as the dot's outline: the groove of the bar is too faint a colour for a dot on either ground.
                Shade::Free => dot.border_1().border_color(dim(theme).opacity(0.7)),
            })
        }
    };
    let stand = div()
        .id(id)
        .w_full()
        .h(px(ROW))
        .px(px(BLEED))
        .flex()
        .items_center()
        .gap(px(8.0))
        .shaped(Form::Chip)
        .when(is_lit, |this| this.bg(theme.pill_hover))
        .when_some(hot, |this, hot| this.on_hover(hot))
        .children(mark)
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(row.name.clone())))
        .child(div().flex_none().font_features(digits()).text_size(px(12.5)).text_color(dim(theme)).child(SharedString::from(row.value.clone())));
    // The probe name rides on a wrapper: the row itself is the stateful box that the pointer is read from. The wrapper is the wider box, by the margin that the row's padding gives back.
    named(div().mx(px(-BLEED)).child(stand), || row.probe.to_string())
}

/// The body of the tray, drawn in the look as it is on each frame (`live`) and with the pointer as it is on each frame (`lit`): the title, how full the window is, the bar, the rows, and,
/// where an action stands under it (`rule`), the hairline between them (the menu's own separator is not to be seen on either look, and without a line the action reads as one more row).
pub(in crate::chat_ui) fn body(tray: Tray, tone: RingTone, live: LiveTheme, lit: Lit, rule: bool) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |_, _| {
        let theme = live.get();
        let on = lit.get();
        let ink = ring_ink(tone, theme);
        let title = named(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(dim(theme)).child(SharedString::from(tray.title.clone())), || "chat-usage-title".to_string());
        // `22% full` at the left and the tokens at the right; where the window is not said the tokens are the line, at the left, in the ink of what is said first.
        let said = div().w_full().flex().items_center().justify_between().gap(px(12.0));
        let said = match (&tray.full, tray.of.is_empty()) {
            (Some(full), _) => said
                .child(named(div().font_features(digits()).text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(full.clone())), || "chat-usage-full".to_string()))
                .child(named(div().font_features(digits()).text_size(px(13.0)).text_color(dim(theme)).child(SharedString::from(tray.of.clone())), || "chat-usage-of".to_string())),
            (None, false) => said.child(named(div().font_features(digits()).text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(tray.of.clone())), || "chat-usage-of".to_string())),
            (None, true) => said,
        };
        // Room for a dot is kept only where a row of the tray has one.
        let dots = tray.rows.iter().any(|row| row.piece.is_some());
        let room = if dots { Dot::Room } else { Dot::Gone };
        let mut rows = div().w_full().flex().flex_col().gap(px(1.0));
        for (at, row) in tray.rows.iter().enumerate() {
            let piece = row.piece.and_then(|ix| tray.pieces.get(ix).map(|piece| (ix, piece)));
            let dot = piece.map_or(room, |(_, piece)| Dot::Of(shade_ink(piece.shade, ink, theme), piece.shade));
            rows = rows.child(line(theme, ("chat-usage-row", at), row, dot, piece.map(|(ix, _)| (&lit, ix)), piece.is_some_and(|(ix, _)| on == Some(ix))));
        }
        let mut card = div().w_full().flex().flex_col().gap(px(10.0)).py(px(4.0)).text_color(theme.text).child(title).child(said);
        card = card.children(bar(&tray.pieces, ink, theme, &lit, on));
        card = card.child(rows);
        if !tray.last_turn.is_empty() {
            let mut turn = div().w_full().flex().flex_col().gap(px(1.0)).child(
                div().pb(px(2.0)).text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(dim(theme)).child(tr!("Last turn")),
            );
            for (at, row) in tray.last_turn.iter().enumerate() {
                turn = turn.child(line(theme, ("chat-usage-turn", at), row, room, None, false));
            }
            card = card.child(turn);
        }
        if rule {
            card = card.child(div().w_full().h(px(1.0)).bg(theme.card_border));
        }
        card
    }
}

/// A row of the foot of the tray, drawn in `live` on each frame, that a script finds by `probe`. Only the words: the menu centres them in its item, and the item is what the pointer lights.
/// Pointed at, a row that waits says why, and a row that can be pressed says the word that it says to the agent (`slash`, none for a row that only tells what goes on).
fn foot_action(words: &'static str, slash: &'static str, probe: &'static str, ready: bool, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |_, _| {
        let theme = live.get();
        let ink = if ready { theme.text } else { dim(theme) };
        let mut row = div().id(probe).w_full().child(words);
        let tip = if ready { slash } else { tr!("Waits until the agent is done") };
        if !tip.is_empty() {
            row = row.tooltip(widgets::tip(tip, None, None, theme));
        }
        named(div().w_full().text_size(px(12.5)).text_color(ink).child(row), move || probe.to_string())
    }
}

/// The action at the foot of the tray that sums the context up, drawn in `live` on each frame: `Compact context`, whose tip is `/compact` (`/compress` for an agent that has only that), or `Compacting…` while the agent does it.
pub(in crate::chat_ui) fn compact_row(words: &'static str, slash: &'static str, ready: bool, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    foot_action(words, slash, "chat-usage-compact", ready, live)
}

/// The action at the foot of the tray that has the agent say what its context is made of, drawn in `live` on each frame: `Context breakdown`, whose tip is `/context`.
pub(in crate::chat_ui) fn parts_row(words: &'static str, slash: &'static str, ready: bool, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    foot_action(words, slash, "chat-usage-parts", ready, live)
}

/// The menu of the ring: the tray of what the agent said, and, where the agent has them, what to do about a context that fills up: to have the agent say what it is made of
/// (`/context`) and to have it sum it up (`/compact`, or `/compress` where that is the name it has), each said to it as any words of the person are. It is also what the overflow lists for a ring that the bar has no room for.
pub(in crate::chat_ui) fn usage_menu(
    usage: chat::Usage,
    turn: Option<Request>,
    compact: Compact,
    parts: Parts,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |mut menu, _, _| {
        menu = menu.min_w(px(TRAY_MIN)).max_w(px(TRAY_MAX));
        let tone = usage.percent().map_or(RingTone::Calm, ring_tone);
        let lit: Lit = Rc::default();
        // One disabled item holds the whole tray: it is drawn at every frame that the menu is open, and its rows are the pointer's own.
        let rule = compact != Compact::No || parts != Parts::No;
        menu = menu.item(crate::controls::menu_item(body(tray_of(&usage, turn.as_ref()), tone, live.clone(), lit, rule)).disabled(true));
        // The breakdown comes first: it only looks, and the row that sums the context up, which changes it, is the last thing in the tray.
        if let Parts::Row { ready } = parts {
            let view = view.clone();
            menu = menu.item(
                crate::controls::menu_item(parts_row(tr!("Context breakdown"), "/context", ready, live.clone()))
                    .disabled(!ready)
                    .on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| this.ask_context_parts(cx)).ok();
                    }),
            );
        }
        match compact {
            Compact::No => menu,
            Compact::Row { ready, word } => {
                let view = view.clone();
                // The row says the name that the agent compacts by, and presses it: Hermes Agent has `/compress` and no `/compact`.
                let slash = if word == "compress" { "/compress" } else { "/compact" };
                menu.item(
                    crate::controls::menu_item(compact_row(tr!("Compact context"), slash, ready, live.clone()))
                        .disabled(!ready)
                        .on_click(move |_, _, cx| {
                            view.update(cx, |this, cx| this.say_again(format!("/{word}"), Vec::new(), cx)).ok();
                        }),
                )
            }
            Compact::Busy => menu.item(crate::controls::menu_item(compact_row(tr!("Compacting…"), "", false, live.clone())).disabled(true)),
        }
    }
}

/// What builds the view of the ring's tip: the headline and its small print, with what is known of the prompt cache under them (`cache_hint`).
type RingTip = Box<dyn Fn(&mut Window, &mut App) -> gpui_kit::AnyView>;

/// What the session has used of its context, as a ring in the bar of the card (`slots`) that is as full as the context is: its tip says how full and how much of how much
/// (`22% context used` over `64.5k / 300k tokens`) and what it cost; a click opens the tray. The ring is there where the agent has counted what its context holds against the window it named (one that named
/// its window and never counted it has none, `Usage::ring_words`), grey while there is
/// plenty and the colour of a warning as the context fills up (`ring_ink`); it draws no number. An agent that says what it cost and not how much it holds has the cost in words in place
/// of the ring. The button is a round one as high as the bar, with the ring in it. A Claude Thread whose prompt cache can be spoken of (`cache`) has its tip say so under the tokens
/// (`cache_hint`), and its tray the numbers of its last turn (`turn`).
#[allow(clippy::too_many_arguments)]
pub(in crate::chat_ui) fn usage_ring(
    usage: Option<&chat::Usage>,
    turn: Option<Request>,
    compact: Compact,
    parts: Parts,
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
        Some(percent) => named(div().flex().items_center().child(widgets::ring(percent.min(100) as u32, super::super::slots::RING, color)), || "chat-context-ring-mark".to_string()).into_any_element(),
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
    let menu = usage_menu(usage.clone(), turn, compact, parts, live, view.clone());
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
