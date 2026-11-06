//! The switch `New message at the top` (`Config::new_page`) as the rule of the page asks it (`chat_ui/page.rs`, `gives_a_page`): off, no message
//! gets a page whatever else is true; on, the rule is what it is without the switch. No window here: what the switch does to a Thread that is open
//! is in `window_tests/page_switch.rs`, and the page itself is in `tests/new_page.rs`.

use super::page::{Sent, gives_a_page};

/// Every way that a message can be sent, as the rule sees it: from the end of the Thread or from scrolled up. (The rule knew the height of the pane
/// and whether the Thread fits the box too until `fix208_thread_send_to_top`: it does not any more, every pane and every Thread is the same to it.)
fn every_way() -> Vec<bool> {
    vec![true, false]
}

#[test]
fn with_the_switch_off_no_message_gets_a_page_whatever_else_is_true() {
    for from_bottom in every_way() {
        assert!(!gives_a_page(&Sent { allowed: false, from_bottom }), "from the end: {from_bottom}");
    }
    // The one way that gets a page with the switch on is the one that is refused with it off.
    assert!(gives_a_page(&Sent { allowed: true, from_bottom: true }));
    assert!(!gives_a_page(&Sent { allowed: false, from_bottom: true }));
}

// Mended to the new fact (fix208_thread_send_to_top, the owner's A579): this pin said that with the switch on the rule is the one it was before the
// switch, `from_bottom && pane >= rest::TALL && !thread_fits`. A pane of any height and a Thread of any length gets its page from the end now, so the
// rule is `from_bottom` and nothing else.
#[test]
fn with_the_switch_on_the_rule_is_the_one_it_is_without_a_switch() {
    for from_bottom in every_way() {
        assert_eq!(gives_a_page(&Sent { allowed: true, from_bottom }), from_bottom, "from the end: {from_bottom}");
    }
}
