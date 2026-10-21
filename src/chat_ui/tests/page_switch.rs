//! The switch `New message at the top` (`Config::new_page`) as the rule of the page asks it (`chat_ui/page.rs`, `gives_a_page`): off, no message
//! gets a page whatever else is true; on, the rule is what it was before the switch. No window here: what the switch does to a Thread that is open
//! is in `window_tests/page_switch.rs`, and the page itself is in `tests/new_page.rs`.

use super::page::{Sent, gives_a_page};
use super::*;

/// Every way that a message can be sent, as the rule sees it: from the end of the Thread or from scrolled up, into a Thread that fills the box or
/// one that fits in it, and in a pane that is low, one at the edge of being tall and one that is.
fn every_way() -> Vec<(bool, f32, bool)> {
    let mut ways = Vec::new();
    for from_bottom in [true, false] {
        for pane in [300.0, 699.0, rest::TALL, 860.0, 1200.0] {
            for thread_fits in [true, false] {
                ways.push((from_bottom, pane, thread_fits));
            }
        }
    }
    ways
}

#[test]
fn with_the_switch_off_no_message_gets_a_page_whatever_else_is_true() {
    for (from_bottom, pane, thread_fits) in every_way() {
        assert!(
            !gives_a_page(&Sent { allowed: false, from_bottom, pane, thread_fits }),
            "from the end: {from_bottom}, a pane of {pane}, the Thread fits: {thread_fits}"
        );
    }
    // The one way that gets a page with the switch on is the one that is refused with it off.
    assert!(gives_a_page(&Sent { allowed: true, from_bottom: true, pane: 860.0, thread_fits: false }));
    assert!(!gives_a_page(&Sent { allowed: false, from_bottom: true, pane: 860.0, thread_fits: false }));
}

#[test]
fn with_the_switch_on_the_rule_is_the_one_it_was_before_the_switch() {
    for (from_bottom, pane, thread_fits) in every_way() {
        let before_the_switch = from_bottom && pane >= rest::TALL && !thread_fits;
        assert_eq!(
            gives_a_page(&Sent { allowed: true, from_bottom, pane, thread_fits }),
            before_the_switch,
            "from the end: {from_bottom}, a pane of {pane}, the Thread fits: {thread_fits}"
        );
    }
}
