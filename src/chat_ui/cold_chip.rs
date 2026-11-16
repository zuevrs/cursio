//! `Cache cold · 887k` over the field (b2069, N13): ONE amber chip at the end of the row over the field when the agent's hold on the history has run out, and the
//! card that its press opens, `Compact first` and `Keep full history`.
//!
//! Claude Code keeps what a Thread has said in a cache for an hour (`chat_states::cold`). After an hour with nothing said the next message reads the whole history
//! again, which is slower and costs more; the chip says so BEFORE the message is written, with the size that is read again. It tells and holds nothing back: a message
//! goes as it always did, nothing is asked first, nothing is compacted by itself. `Compact first` writes `/compact` as the person would have; `Keep full history` puts
//! the chip away until the Thread has been talked in again and the hour has passed once more.
//!
//! The window says only what it knows. An agent that is not Claude Code, a Thread that works or asks, one that has no `/compact` to offer, one that has told no size
//! of its context, and one whose last word the window cannot date have no chip. Where the chip would stand and the Thread is idle the window draws it again once, at
//! the moment the hour ends (`ChatView::cold_comes`, asked by the task that counts the seconds), so that it is there without a key or a pointer.
//!
//! Where an agent could tell it itself (the cache's own expiry, `contextCompaction` of a bridge) the facts come into `chat_states::cold::stale` and the chip and the card
//! do not change; today they are the hour that the card of the agent names and the size of the context that it told last.

use super::foot_row::{Chip, Slot};
use super::*;
use crate::acp::omp_rpc::compact_tokens;
use crate::chat::ChatLog;
use crate::chat_states::cold;
use crate::chat_ui::context_switch::warm;
use crate::sessions::Product;
use std::time::SystemTime;

const TITLE: &str = tr_const!("Prompt cache expired");
const COMPACT: &str = tr_const!("Compact first");
const COMPACT_ABOUT: &str = tr_const!("Summarize the history now");
const KEEP: &str = tr_const!("Keep full history");

/// What the Thread keeps of it between frames.
#[derive(Default)]
pub(super) struct Cold {
    /// The quiet that the person said `Keep full history` for, as the moment that the quiet began: another turn begins another quiet and the chip may come again.
    kept: Option<SystemTime>,
    /// The quiet that the Thread was last drawn again for when it turned cold, so that it is drawn again once for it and not every second.
    noted: Option<SystemTime>,
}

/// What the chip says: `Cache cold · 887k`.
pub(super) fn chip_words(tokens: u64) -> String {
    tr_f!("Cache cold \u{b7} {tokens}", tokens = compact_tokens(tokens))
}

/// What the card says under its title: how long it has been quiet and what the next message reads again.
pub(super) fn why_words(idle: &str, tokens: u64) -> String {
    tr_f!("Idle for {idle}. The next message re-reads about {tokens} tokens, which is slower and costs more.", idle = idle, tokens = compact_tokens(tokens))
}

/// What `Keep full history` says of itself: that the message goes with all of it.
pub(super) fn keep_words(tokens: u64) -> String {
    tr_f!("Send with all {tokens} tokens", tokens = compact_tokens(tokens))
}

/// Whether the agent has a `/compact` to be asked for: without one the card would have nothing to offer.
fn has_compact(log: &ChatLog) -> bool {
    log.commands.iter().any(|command| command.name.trim_start_matches('/') == "compact")
}

impl ChatView {
    /// When the agent last worked on this Thread, as far as the window knows: the latest row that has a time, which is a row that the window saw come, or one that
    /// the session's own file dated when it was told again.
    fn cold_since(&self, log: &ChatLog) -> Option<SystemTime> {
        (0..log.items.len()).rev().find_map(|ix| self.stamps.get(&ix).copied().or_else(|| log.told_time(ix)))
    }

    /// The moment the quiet began and what the cold cache is, when the Thread has one: none where the agent is not one that holds a cache for an hour, is at work or
    /// asks something, is not up, has no `/compact`, has told no size, or has not been quiet for the hour.
    fn cold_now(&self, cx: &App) -> Option<(SystemTime, cold::Stale)> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        if !log.ready || log.over || log.working.is_some() || log.asked().is_some() || !has_compact(log) {
            return None;
        }
        let product = Product::named(&log.who);
        if product != Some(Product::Claude) {
            return None;
        }
        let since = self.cold_since(log)?;
        let stale = cold::stale(when::wall(), Some(since), product, log.usage.as_ref().map(|usage| usage.used))?;
        Some((since, stale))
    }

    /// What the chip says now, none where there is no chip (see `cold_now`) or the person put it away for this quiet.
    pub(super) fn cold_words(&self, cx: &App) -> Option<String> {
        let (since, stale) = self.cold_now(cx)?;
        (self.cold.kept != Some(since)).then(|| chip_words(stale.tokens))
    }

    /// Whether the Thread has just turned cold and has not been drawn again for it: said once for each quiet, by the task that counts the seconds.
    pub(super) fn cold_comes(&mut self, cx: &App) -> bool {
        let Some((since, _)) = self.cold_now(cx) else { return false };
        if self.cold.noted == Some(since) {
            return false;
        }
        self.cold.noted = Some(since);
        true
    }

    /// `Keep full history`: the chip goes until the next turn, and the card with it. Nothing is sent.
    fn cold_keep(&mut self, cx: &mut Context<Self>) {
        if let Some((since, _)) = self.cold_now(cx) {
            self.cold.kept = Some(since);
        }
        self.foot_close(cx);
        cx.notify();
    }

    /// `Compact first`: the agent is asked for `/compact` as if the person had written it. The message that they write after it is theirs, and goes when they send it.
    fn cold_compact(&mut self, cx: &mut Context<Self>) {
        self.foot_close(cx);
        self.say_again("/compact".to_string(), Vec::new(), cx);
    }

    /// The chip: a rectangle of the ladder 24 high like the others of the row, in the warm ink on a faint tint of it. A press opens its card.
    pub(super) fn cold_chip(&self, chip: &Chip, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let kind = chip.kind;
        let fill = move |amount: f32| mix(pane(theme), theme.warn, amount);
        let chip = div()
            .id(("chat-foot-chip", kind as usize))
            .relative()
            .flex_none()
            .h(px(PILL))
            .px(px(S3))
            .flex()
            .items_center()
            .rounded(px(design::R_SMALL))
            .bg(fill(if open { 0.26 } else { 0.15 }))
            .hover(move |style| style.bg(fill(0.26)))
            .pressed_tone(&theme, Tone::Raised)
            .cursor_pointer()
            .text_size(px(META))
            .text_color(warm(theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.foot_toggle(Slot::Chip(kind), cx)))
            .child(SharedString::from(chip.text.clone()));
        named(chip, move || kind.probe().to_string()).into_any_element()
    }

    /// The card of the chip: what happened in a line, in the warm ink on its tint, and the two things to choose between. `Keep full history` is the one that is lit,
    /// because it is what happens if nothing is pressed.
    pub(super) fn cold_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some((_, stale)) = self.cold_now(cx) else { return div().into_any_element() };
        let why = why_words(&crate::elapsed::span(stale.age.as_secs()), stale.tokens);
        let title = named(div().text_size(px(META)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(tr!(TITLE).to_string())), || "chat-cold-title".to_string());
        let said = named(
            div()
                .w_full()
                .min_w_0()
                .px(px(S2))
                .py(px(S1))
                .rounded(px(design::R_SMALL))
                .bg(mix(field_ground(theme), theme.warn, 0.12))
                .text_size(px(META - 1.0))
                .text_color(warm(theme))
                .child(SharedString::from(why)),
            || "chat-cold-why".to_string(),
        );
        let compact = choice_row(theme, "chat-cold-compact", tr!(COMPACT).to_string().into(), tr!(COMPACT_ABOUT).to_string().into(), false, cx.listener(|this, _: &ClickEvent, _, cx| this.cold_compact(cx)));
        let keep = choice_row(theme, "chat-cold-keep", tr!(KEEP).to_string().into(), keep_words(stale.tokens).into(), true, cx.listener(|this, _: &ClickEvent, _, cx| this.cold_keep(cx)));
        let body = div().w_full().min_w_0().p(px(S2)).flex().flex_col().gap(px(S1)).child(title).child(said).child(compact).child(keep);
        self.chrome(body.into_any_element())
    }
}

/// One of the two choices of the card: its words over what it does, and a check at the end of the one that is lit.
fn choice_row(theme: Theme, id: &'static str, label: SharedString, about: SharedString, lit: bool, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    let words = div()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().text_size(px(META)).text_color(theme.text).child(label))
        .child(div().text_size(px(META - 1.0)).text_color(dim(theme)).child(about));
    let row = div()
        .id(id)
        .w_full()
        .min_w_0()
        .px(px(S2))
        .py(px(S1 + 2.0))
        .rounded(px(design::R_SMALL))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(S3))
        .cursor_pointer()
        .bg(if lit { design::selected(&theme, Tone::Raised) } else { design::hover(&theme, Tone::Raised).opacity(0.0) })
        .hover(move |style| style.bg(design::selected(&theme, Tone::Raised)))
        .on_click(on_click)
        .child(words)
        .children(lit.then(|| div().flex_none().child(glyph(crate::assets::CHECK, 12.0, theme.text))));
    named(row, move || id.to_string()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::foot_row::{self, Facts, Kind};

    #[test]
    fn the_words_are_the_chip_and_the_two_sentences_of_the_card() {
        assert_eq!(chip_words(887_000), "Cache cold \u{b7} 887k");
        assert_eq!(chip_words(41_200), "Cache cold \u{b7} 41.2k");
        assert_eq!(why_words("6h", 887_000), "Idle for 6h. The next message re-reads about 887k tokens, which is slower and costs more.");
        assert_eq!(keep_words(887_000), "Send with all 887k tokens");
    }

    #[test]
    fn a_cold_cache_is_the_last_chip_of_the_row_and_the_first_to_be_folded_and_calls_for_no_dot() {
        let facts = Facts { files: 2, changes: Some("Commit".into()), ports: Some("127.0.0.1:3000".into()), cold: Some(chip_words(887_000)), ..Facts::default() };
        let all = foot_row::chips(&facts);
        assert_eq!(all.last().map(|chip| (chip.kind, chip.text.as_str())), Some((Kind::Cold, "Cache cold \u{b7} 887k")), "after what stands in the row, the very last");
        assert!(all.iter().all(|chip| chip.dot.is_none() && !chip.lead || chip.kind == Kind::Ports), "no dot: it calls for nothing: {all:?}");
        // A room that holds the others and `+1` and no more: the cold cache is what goes behind the count.
        let others: f32 = all[..all.len() - 1].iter().map(Chip::width).sum::<f32>() + foot_row::GAP * (all.len() as f32 - 2.0);
        let room = others + foot_row::GAP + foot_row::More { count: 1, dot: None }.width() + 0.5;
        let row = foot_row::plan(&facts, room, None);
        assert_eq!(row.folded.iter().map(|chip| chip.kind).collect::<Vec<_>>(), [Kind::Cold], "{row:?}");
        assert!(foot_row::chips(&Facts { asking: true, ..facts }).is_empty(), "what the Thread asks in a card of its own is the one thing over the field");
    }
}
