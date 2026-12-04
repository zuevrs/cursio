//! Google's refusal of a personal account on Gemini CLI's own screen, kept for the cards that come after it (his A1273, 2026-12-06).
//!
//! `Log in with Google` ends, for a personal Google account, in the browser saying that the sign-in went well and in Gemini CLI's own screen printing in red, under its `Get started` menu, `Failed to sign in.
//! Message: This client is no longer supported for Gemini Code Assist for individuals. To continue using Gemini, please migrate to the Antigravity suite of products: https://antigravity.google` (his three pictures).
//! The person quits that screen and is back at the card of the Thread, which says `Gemini CLI is not signed in` as before and nothing of why: a dead end that looks like a fault of the window. The text of the
//! screen is read ONCE, where the person comes back from it (`look`, with what the card of the agent knows, `vendors::gemini::individuals_refused`), and what it found is kept for the Thread's card, the page of
//! the agent in Settings and the window's memory of the agents that asked to sign in (`workspace::sign_in_memory`). Only the text of the screen is read: nothing of a token or of a credential file (rule 21).
//!
//! The fact is the process's and not a pane's: a second Thread of the same agent is of the same account. It is taken back when a Thread of that agent comes up signed in (`forget`, at its `Hello`), and the page
//! that shows it asks `is_refused` only while the agent is not found ready. In the tests each test is a thread of its own and has a list of its own, so a refusal that one makes is not seen by a test that draws
//! the card of the same agent beside it.

use crate::vendors::VendorId;

#[cfg(not(test))]
static REFUSED: std::sync::Mutex<Vec<VendorId>> = std::sync::Mutex::new(Vec::new());

#[cfg(test)]
thread_local! {
    static REFUSED: std::cell::RefCell<Vec<VendorId>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The agents whose own screen was seen to refuse the account since one of them last came up signed in, as `ask` leaves them.
fn with<R>(ask: impl FnOnce(&mut Vec<VendorId>) -> R) -> R {
    #[cfg(not(test))]
    {
        ask(&mut REFUSED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
    #[cfg(test)]
    {
        REFUSED.with(|refused| ask(&mut refused.borrow_mut()))
    }
}

/// Whether `screen` (what `Terminal::screen_text` gives) carries the line that the agent prints when it refuses the account. Only Gemini CLI has one so far.
pub fn on_screen(vendor: VendorId, screen: &str) -> bool {
    vendor == VendorId::Gemini && crate::vendors::gemini::individuals_refused(screen)
}

/// Reads the screen of the agent that a person is back from, and keeps the refusal when it is on it. Whether it was there.
pub fn look(vendor: VendorId, screen: &str) -> bool {
    let refused = on_screen(vendor, screen);
    if refused {
        remember(vendor);
    }
    refused
}

/// Keeps that this agent refused the account.
pub fn remember(vendor: VendorId) {
    with(|refused| {
        if !refused.contains(&vendor) {
            refused.push(vendor);
        }
    });
}

/// Takes it back: a Thread of this agent came up signed in, so what its screen said is no longer so.
pub fn forget(vendor: VendorId) {
    with(|refused| refused.retain(|each| *each != vendor));
}

/// Whether this agent's own screen refused the account and nobody has come up signed in with it since.
pub fn is_refused(vendor: VendorId) -> bool {
    with(|refused| refused.contains(&vendor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::gemini_screen::{LINES, REFUSAL, SIGNED_IN_LINES};

    /// The text of the stand-in screen as `Terminal::screen_text` gives it: a line for a row.
    fn text_of(lines: &[&str]) -> String {
        lines.iter().map(|line| format!("{line}\n")).collect()
    }

    #[test]
    fn his_screen_carries_the_refusal_and_a_screen_without_it_does_not() {
        assert!(on_screen(VendorId::Gemini, &text_of(&LINES)));
        // Everything that stood above the failure, and the signed-in screen, hold none; nor does another failure.
        assert!(!on_screen(VendorId::Gemini, &text_of(&LINES[..15])), "the menu alone is not a refusal");
        assert!(!on_screen(VendorId::Gemini, &text_of(&SIGNED_IN_LINES)));
        assert!(!on_screen(VendorId::Gemini, "Failed to sign in. Message: the network is down\n"), "another failure is not this one");
        assert!(!on_screen(VendorId::Gemini, ""));
        assert!(!on_screen(VendorId::Claude, &text_of(&LINES)), "only Gemini CLI's screen is read for it");
    }

    #[test]
    fn a_narrow_pane_that_breaks_the_line_inside_the_words_still_has_it() {
        for columns in [133, 80, 52, 40, 12] {
            let line = format!("Failed to sign in. Message: {REFUSAL}");
            let mut screen = String::from("Get started\n");
            let mut row = String::new();
            for letter in line.chars() {
                row.push(letter);
                if row.chars().count() == columns {
                    screen.push_str(&row);
                    screen.push('\n');
                    row.clear();
                }
            }
            screen.push_str(&row);
            screen.push_str("\n(Use Enter to select)\n");
            assert!(on_screen(VendorId::Gemini, &screen), "{columns} columns: {screen:?}");
        }
    }

    #[test]
    fn looking_keeps_the_refusal_until_a_thread_of_the_agent_comes_up_signed_in() {
        let vendor = VendorId::Gemini;
        assert!(!is_refused(vendor));
        assert!(!look(vendor, "nothing to see here"));
        assert!(!is_refused(vendor));
        assert!(look(vendor, &text_of(&LINES)));
        assert!(is_refused(vendor));
        assert!(!is_refused(VendorId::Claude), "the fact is of one agent");
        assert!(look(vendor, &text_of(&LINES)), "a second look is the same fact, kept once");
        assert_eq!(with(|refused| refused.iter().filter(|each| **each == vendor).count()), 1);
        forget(vendor);
        assert!(!is_refused(vendor));
    }
}
