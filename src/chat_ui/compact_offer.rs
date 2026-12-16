//! The offer to compact a quiet Thread (b2837, `research120`). A Thread whose agent finished a turn a while ago and whose context holds a large part of what the agent can read is offered the one
//! thing to do about it that the menu of the ring has had for long: `/compact` (`/compress` for an agent that has only that), said to the agent as any words of the person's are. ONE card over the field with `Compact` and `Not now`. Nothing is
//! sent until `Compact` is pressed, and the card holds nothing back: the person may type and send at any time, and a message that is sent takes the card away as it takes the cache's line.
//!
//! WHEN IT IS THERE is a rule of plain facts (`due`), so that every case is tested without a window: the window's switch is on (`offer_compact`; Settings, Agents, More, `Offer to compact a quiet
//! Thread`), the agent compacts when it is told `/compact` or `/compress` (`chat_offer::Talk::compacts`), it is up and nothing is at work in the Thread, no question of the agent's stands over the field, the Thread has
//! been quiet for as long as a cache is kept (`cache_hint::lifetime`: five minutes unless it was seen to be kept longer) since a turn that was lived here, and its context holds half of the window
//! or more (never under `FROM_TOKENS`; `LARGE_TOKENS` where the agent does not say how big its window is). A Thread that was gone back to and never answered here has no moment to count from and is
//! offered nothing. It is offered ONCE for each quiet: `Compact` and `Not now` both answer it, and the next turn that ends begins
//! another. While the card stands the plain line of the cache (`cache_hint.rs`) is not drawn: the card says the same and more.

use super::foot_card::{FootCard, Sign, Way};
use super::*;
use std::time::{Duration, SystemTime};

/// Where the window says whether it offers (`offer_compact`): none is no offer, as for a Thread that is not in a window.
pub type Source = std::rc::Rc<dyn Fn(&App) -> bool>;

/// The least that a context holds for the offer, whatever the window: under it a compaction saves too little to ask about.
pub(super) const FROM_TOKENS: u64 = 50_000;
/// The share of the window, in per cent, from which a context is large: half, so that the offer comes well before the ring turns to a warning (`calm::RING_FROM`) and the agent has to cut the Thread by itself.
pub(super) const FROM_PERCENT: u64 = 50;
/// What a context holds at least where the agent does not say how big its window is.
pub(super) const LARGE_TOKENS: u64 = 100_000;

/// What the card asks, and its two buttons.
pub(super) const TITLE: &str = tr_const!("Compact this Thread?");
pub(super) const COMPACT: &str = tr_const!("Compact now");
const LEAVE: &str = tr_const!("Not now");

/// What the Thread keeps of the offer: where the window says whether it offers, and the end of the turn after which it was answered (the quiet that `Compact` or `Not now` answered).
#[derive(Default)]
pub(super) struct Memory {
    source: Option<Source>,
    answered: Option<SystemTime>,
    /// What the tray's `Compact context` keeps: the press that went to the agent and has no answer yet, and what the tray's buttons are now (`compact_by_name.rs`).
    pub(super) kept: super::compact_by_name::Kept,
}

/// The facts that decide whether to offer, as the Thread has them at a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    /// The window's switch.
    pub wanted: bool,
    /// The agent compacts when it is told `/compact`, or `/compress` where that is all it has (`chat_offer::Talk::compacts`).
    pub compacts: bool,
    /// The agent is up, nothing is at work in the Thread and it is not over.
    pub at_rest: bool,
    /// A question of the agent's stands over the field and has the place.
    pub asking: bool,
    /// How long ago the agent finished a turn that was lived here; none where none was.
    pub idle: Option<Duration>,
    /// How long the Thread has to be quiet: as long as a cache is kept.
    pub quiet_for: Duration,
    /// How much the context holds, and how much the agent says its window holds; each none where the agent said nothing.
    pub context: Option<u64>,
    pub window: Option<u64>,
    /// The offer of this quiet was answered.
    pub answered: bool,
}

/// Whether a context is large enough to offer: half of the window or more and never under `FROM_TOKENS`, and `LARGE_TOKENS` where the window is not known.
pub(super) fn large(context: Option<u64>, window: Option<u64>) -> bool {
    let Some(used) = context.filter(|used| *used >= FROM_TOKENS) else { return false };
    match window.filter(|window| *window > 0) {
        Some(window) => used.saturating_mul(100) >= window.saturating_mul(FROM_PERCENT),
        None => used >= LARGE_TOKENS,
    }
}

/// The rule: whether the card is offered now.
pub(super) fn due(standing: &Standing) -> bool {
    standing.wanted
        && standing.compacts
        && standing.at_rest
        && !standing.asking
        && !standing.answered
        && standing.idle.is_some_and(|idle| idle >= standing.quiet_for)
        && large(standing.context, standing.window)
}

/// What the card says under its title: how long the Thread has been quiet and how much it holds.
pub(super) fn body_words(idle: Duration, context: u64) -> String {
    tr_f!(
        "About {count} tokens, quiet for {span}",
        count = cache_hint::about_words(context),
        span = crate::elapsed::span(idle.as_secs())
    )
}

impl ChatView {
    /// Where the window says whether it offers (`offer_compact`).
    pub fn set_compact_source(&mut self, source: Source) {
        self.compact.source = Some(source);
    }

    /// `Compact`: the agent is told `/compact` (`/compress` where that is the name it compacts by: Hermes Agent's) as the menu of the ring tells it, asked of the Thread as it is at the press, and this quiet is
    /// answered. Where it could not be sent (the link is down, or the agent has gone busy since the card was drawn: the Thread says so in a note) the card stays, for the person to press again.
    fn compact_now(&mut self, cx: &mut Context<Self>) {
        let last = self.memory.cache.last_response();
        let word = self.terminal.read(cx).chat().and_then(|log| crate::chat_offer::Talk::of(log, true).compact_word()).unwrap_or("compact");
        if self.press_compact(word, cx) {
            self.compact.answered = last;
        }
        cx.notify();
    }

    /// `Not now`: this quiet is answered, and the card does not come back until the next turn that ends.
    fn compact_not_now(&mut self, cx: &mut Context<Self>) {
        self.compact.answered = self.memory.cache.last_response();
        cx.notify();
    }

    /// The card over the field, or none where it is not due (see the top of this file). `asking` is a question of the agent's standing over the field, which has the place.
    pub(super) fn compact_offer_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-compact-offer");
        let wanted = self.compact.source.as_ref().is_some_and(|source| source(cx));
        if !wanted {
            return None;
        }
        let observation = self.cache_observation(cx);
        let last = self.memory.cache.last_response();
        let idle = cache_hint::idle(last, when::wall());
        let quiet_for = cache_hint::lifetime(observation.ttl);
        let answered = last.is_some() && self.compact.answered == last;
        // The cheap facts first: a Thread that was answered, is not quiet yet or holds little is nothing to look further into (the agent's commands are copied for the rest of the rule).
        if answered || idle.is_none_or(|idle| idle < quiet_for) || !large(observation.context_tokens, observation.window) {
            return None;
        }
        let (compacts, at_rest) = match self.terminal.read(cx).chat() {
            Some(log) => (crate::chat_offer::Talk::of(log, true).compacts(), log.ready && !log.over && log.working.is_none()),
            None => (false, false),
        };
        let standing = Standing {
            wanted,
            compacts,
            at_rest,
            asking,
            idle,
            quiet_for,
            context: observation.context_tokens,
            window: observation.window,
            answered,
        };
        if !due(&standing) {
            return None;
        }
        let (idle, context) = (idle?, observation.context_tokens?);
        let theme = self.theme;
        // The family's one card (`foot_card.rs`): the question in the head, what compacting does under it, and the two ways, the main one last.
        let card = FootCard::new(theme, "chat-compact-offer", Sign::Dot, tr!(TITLE))
            .said(body_words(idle, context))
            .ways([
                Way::new("chat-compact-offer-not-now", tr!(LEAVE), cx.listener(|this, _: &ClickEvent, _, cx| this.compact_not_now(cx))),
                Way::new("chat-compact-offer-compact", tr!(COMPACT), cx.listener(|this, _: &ClickEvent, _, cx| this.compact_now(cx))).main(),
            ])
            .width(self.foot_width());
        Some(card.element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: u64 = 200_000;

    /// A Thread that is quiet, large, at rest, and whose window says it offers.
    fn quiet() -> Standing {
        Standing {
            wanted: true,
            compacts: true,
            at_rest: true,
            asking: false,
            idle: Some(Duration::from_secs(10 * 60)),
            quiet_for: cache_hint::DEFAULT_TTL,
            context: Some(120_000),
            window: Some(WINDOW),
            answered: false,
        }
    }

    #[test]
    fn a_quiet_large_thread_of_an_agent_that_compacts_is_offered_once_it_is_at_rest() {
        assert!(due(&quiet()));
    }

    #[test]
    fn the_quiet_is_counted_from_the_turn_that_was_lived_and_as_long_as_a_cache_is_kept() {
        let after = |secs: u64| Standing { idle: Some(Duration::from_secs(secs)), ..quiet() };
        assert!(!due(&after(4 * 60 + 59)), "the cache is warm still: the next message is no dearer than another");
        assert!(due(&after(5 * 60)), "the very moment the cache is gone, as the line of the cache comes");
        assert!(!due(&Standing { idle: None, ..quiet() }), "no turn was lived here: there is no moment to count from");
        // A cache that was seen to be kept for an hour is waited for.
        let kept = |secs: u64| Standing { idle: Some(Duration::from_secs(secs)), quiet_for: cache_hint::lifetime(Some(Duration::from_secs(3600))), ..quiet() };
        assert!(!due(&kept(30 * 60)) && due(&kept(60 * 60)));
    }

    #[test]
    fn a_context_is_large_from_half_of_the_window_and_never_under_the_floor() {
        assert!(!large(Some(99_999), Some(WINDOW)) && large(Some(100_000), Some(WINDOW)), "half of 200k");
        assert!(!large(Some(49_999), Some(60_000)) && large(Some(50_000), Some(60_000)), "a small window: the floor decides");
        assert!(!large(Some(300_000), Some(1_000_000)) && large(Some(500_000), Some(1_000_000)), "a big window: half of it");
        assert!(!large(Some(99_999), None) && large(Some(100_000), None), "no window said: the large floor");
        assert!(large(Some(150_000), Some(0)), "a window that is told as nothing is taken as not told");
        assert!(!large(None, Some(WINDOW)) && !large(Some(0), Some(WINDOW)), "an empty or unknown context holds nothing to compact");
        assert!(large(Some(u64::MAX), Some(u64::MAX)), "the products do not overflow");
    }

    #[test]
    fn every_other_fact_that_is_wrong_withholds_the_offer() {
        for (standing, why) in [
            (Standing { wanted: false, ..quiet() }, "the person turned the offer off"),
            (Standing { compacts: false, ..quiet() }, "the agent has no `/compact` to be told"),
            (Standing { at_rest: false, ..quiet() }, "the agent works, is not up or is over"),
            (Standing { asking: true, ..quiet() }, "a question of the agent's has the place over the field"),
            (Standing { answered: true, ..quiet() }, "this quiet was answered by Compact or Not now"),
            (Standing { context: Some(20_000), ..quiet() }, "a small context: compacting saves too little to ask"),
        ] {
            assert!(!due(&standing), "{why}");
        }
    }

    #[test]
    fn the_body_says_how_long_the_thread_has_been_quiet_and_how_much_it_holds() {
        let words = body_words(Duration::from_secs(12 * 60), 84_300);
        assert!(words.contains("84k") && words.contains("12m"), "{words}");
        let words = body_words(Duration::from_secs(3 * 3600), 1_200_000);
        assert!(words.contains("1.2M") && words.contains("3h"), "{words}");
    }
}
