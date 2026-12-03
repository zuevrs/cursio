//! A plugin that says more messages than the window lets in (three in ten seconds) is written one line in its log for a burst, and not one for each message (b4915). A plugin that says a message in every
//! frame wrote a line to the log, and with it the whole log again, on the window's own thread for each of them.

use super::*;

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A plugin that has said its three messages, so that every message after is let go of.
fn full(toasts: &mut Toasts, plugin: &str, at: Instant) {
    for ix in 0..TOASTS_PER_PLUGIN {
        assert!(toasts.offer(plugin, "Plug", Level::Info, &format!("m{ix}"), None, None, at).is_some());
    }
}

#[test]
fn a_burst_of_messages_over_the_rate_is_written_one_line_and_the_next_line_counts_those_between() {
    let mut toasts = Toasts::default();
    let t0 = Instant::now();
    full(&mut toasts, "a", t0);
    let lines: Vec<Option<u32>> = (0..100)
        .map(|ix| {
            let at = t0 + ms(ix);
            assert_eq!(toasts.offer("a", "Plug", Level::Info, "more", None, None, at), None, "the fourth message in ten seconds is let go of");
            toasts.dropped("a", at)
        })
        .collect();
    assert_eq!(lines[0], Some(0), "the first message that is let go of is written, with none before it");
    assert!(lines[1..].iter().all(Option::is_none), "the rest of the burst is written no line: {lines:?}");

    // A message that is let go of once the ten seconds are over since the line is written, with the count of the ninety-nine that were not.
    assert_eq!(toasts.dropped("a", t0 + RATE_SPAN + ms(1)), Some(99));
    // And what comes after it is counted from nothing.
    assert_eq!(toasts.dropped("a", t0 + RATE_SPAN + ms(2)), None);
    assert_eq!(toasts.dropped("a", t0 + RATE_SPAN * 3), Some(1));
}

#[test]
fn each_plugin_is_written_its_own_line() {
    let mut toasts = Toasts::default();
    let t0 = Instant::now();
    assert_eq!(toasts.dropped("a", t0), Some(0));
    assert_eq!(toasts.dropped("a", t0 + ms(5)), None);
    assert_eq!(toasts.dropped("b", t0 + ms(5)), Some(0), "another plugin's burst has its own line");
}

#[test]
fn the_line_says_how_many_were_let_go_of_between_and_of_which_message_it_is() {
    let alone = dropped_line("Saved", 0);
    assert!(alone.starts_with("[window] dropped a message"), "{alone}");
    assert!(alone.ends_with(": Saved"), "the line is of the message that was let go of: {alone}");
    assert!(alone.contains(", 0 more since the last line"), "{alone}");
    let many = dropped_line("Saved", 99);
    assert!(many.contains(", 99 more since the last line") && many.ends_with(": Saved"), "{many}");
}
