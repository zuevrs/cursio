//! What the ring of the context is made of for each state of what an agent says of its context, as one table (`Usage::ring_words`, `Usage::ring_percent`, `tip_of`): a ring stands where it has something
//! to read, and a window that was named and never counted is an empty readout that is not drawn. Logic only; nothing here pins a size, a colour or a word of the look.

use super::*;

/// What the agent said: the tokens it counted, the size of the window it named (none where it named none) and the cost, if any.
fn said(used: u64, size: u64, cost: Option<f64>) -> chat::Usage {
    chat::Usage { used, size, cost: cost.map(|amount| chat::Cost { amount, currency: "USD".into() }) }
}

#[test]
fn a_ring_is_drawn_where_the_agent_counted_or_named_a_cost_and_never_for_a_window_that_was_not_counted() {
    // (what was said, whether there is a ring, whether it draws a share of the window)
    let table = [
        ("nothing", said(0, 0, None), false, false),
        ("a window and no count (Gemini CLI says `used: 0` all the while)", said(0, 1_000_000, None), false, false),
        ("a count and no window", said(5_000, 0, None), false, false),
        ("a count and a window", said(24_000, 200_000, None), true, true),
        ("a count past the window", said(210_000, 200_000, None), true, true),
        ("a cost and nothing else", said(0, 0, Some(0.31)), true, false),
        ("a cost and a window that was not counted", said(0, 1_000_000, Some(0.31)), true, false),
        ("a cost and a count", said(24_000, 200_000, Some(0.31)), true, true),
    ];
    for (what, usage, ring, share) in table {
        assert_eq!(usage.ring_words().is_some(), ring, "{what}: the ring");
        assert_eq!(usage.ring_percent().is_some(), share, "{what}: the share");
        // The tip is made exactly where the ring is, and the ring says in words what the tip says at its head.
        assert_eq!(tip_of(&usage).is_some(), ring, "{what}: the tip");
        if let (Some(words), Some(percent)) = (usage.ring_words(), usage.ring_percent()) {
            assert!(words.starts_with(&format!("{percent}%")), "{what}: {words}");
        }
    }
}

#[test]
fn the_card_still_says_what_the_agent_said_of_a_window_that_was_not_counted() {
    // The ring is not the only reader of the numbers: the share and the words that the card and the sheets of an agent use are as they were, so that nothing a person can open lost a word.
    let named = said(0, 200_000, None);
    assert_eq!(named.percent(), Some(0));
    assert_eq!(named.context_words().as_deref(), Some("0% of 200k"));
    assert!(!named.counted());
}

#[test]
fn a_window_that_was_not_counted_with_a_cost_has_the_cost_for_its_headline_and_no_tokens_line() {
    let tip = tip_of(&said(0, 1_000_000, Some(0.31))).expect("a cost is a tip");
    assert!(tip.head.contains("0.31"), "{tip:?}");
    assert!(tip.dim.is_empty(), "no tokens were counted, so no line of them: {tip:?}");
}
