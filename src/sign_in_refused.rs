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

/// What the screen of an agent was seen to say of a sign-in that did not take: none for Google's refusal of a personal account, whose sentence is the card's own (`firstrun::refused_words`), and the agent's own
/// words for any other failure that its screen printed (`vendors::gemini::sign_in_failure_on_screen`).
type Seen = Option<String>;

#[cfg(not(test))]
static REFUSED: std::sync::Mutex<Vec<(VendorId, Seen)>> = std::sync::Mutex::new(Vec::new());

#[cfg(test)]
thread_local! {
    static REFUSED: std::cell::RefCell<Vec<(VendorId, Seen)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The agents whose own screen was seen to refuse the account or to fail the sign-in since one of them last came up signed in, as `ask` leaves them.
fn with<R>(ask: impl FnOnce(&mut Vec<(VendorId, Seen)>) -> R) -> R {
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

/// What the screen says when a sign-in on it failed for another reason than that refusal, in the agent's own words. Only Gemini CLI's screen is read so far.
pub fn failure_on_screen(vendor: VendorId, screen: &str) -> Option<String> {
    if vendor == VendorId::Gemini { crate::vendors::gemini::sign_in_failure_on_screen(screen) } else { None }
}

/// Reads the screen of the agent that a person is back from, and keeps what it says of a sign-in that did not take: the refusal of the account, or the agent's own words of another failure. Whether there was one.
pub fn look(vendor: VendorId, screen: &str) -> bool {
    if on_screen(vendor, screen) {
        remember(vendor);
        return true;
    }
    match failure_on_screen(vendor, screen) {
        Some(said) => {
            remember_said(vendor, said);
            true
        }
        None => false,
    }
}

/// Keeps what this agent was seen to say, in place of what was kept before: the screen that was looked at last is the attempt that the person made last.
fn keep(vendor: VendorId, seen: Seen) {
    with(|all| match all.iter_mut().find(|(each, _)| *each == vendor) {
        Some(entry) => entry.1 = seen,
        None => all.push((vendor, seen)),
    });
}

/// Keeps that this agent refused the account.
pub fn remember(vendor: VendorId) {
    keep(vendor, None);
}

/// Keeps what this agent's screen said when the sign-in failed, for a reason that is not the refusal of the account.
pub fn remember_said(vendor: VendorId, said: String) {
    keep(vendor, Some(said));
}

/// Takes it back: a Thread of this agent came up signed in, so what its screen said is no longer so.
pub fn forget(vendor: VendorId) {
    with(|all| all.retain(|(each, _)| *each != vendor));
}

/// Whether this agent's own screen refused the account or failed the sign-in, and nobody has come up signed in with it since.
pub fn is_refused(vendor: VendorId) -> bool {
    with(|all| all.iter().any(|(each, _)| *each == vendor))
}

/// What this agent's screen said of a sign-in that failed for another reason than the refusal of the account: its own words. None where it refused the account, and where nothing was seen.
pub fn said(vendor: VendorId) -> Option<String> {
    with(|all| all.iter().find(|(each, _)| *each == vendor).and_then(|(_, said)| said.clone()))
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
        assert_eq!(with(|all| all.iter().filter(|(each, _)| *each == vendor).count()), 1);
        forget(vendor);
        assert!(!is_refused(vendor));
    }

    /// What Gemini CLI's screen shows when a sign-in fails for a reason of its own: the same menu, with its own line under it.
    fn failed_with(said: &str) -> String {
        let mut lines: Vec<String> = LINES[..15].iter().map(|line| line.to_string()).collect();
        lines.push(format!("  Failed to sign in. Message: {said}"));
        lines.push("  (Use Enter to select)".to_string());
        text_of(&lines.iter().map(String::as_str).collect::<Vec<_>>())
    }

    #[test]
    fn another_failure_of_the_sign_in_is_kept_in_the_agents_own_words_and_the_refusal_stays_googles() {
        let vendor = VendorId::Gemini;
        assert!(look(vendor, &failed_with("the network is down")));
        assert!(is_refused(vendor), "it is an agent that asked to sign in and did not get it");
        assert_eq!(said(vendor).as_deref(), Some("the network is down"));
        // The attempt after it was the refusal of the account: that is Google's sentence, which the card has, and what was said before is not kept beside it.
        assert!(look(vendor, &text_of(&LINES)));
        assert_eq!(said(vendor), None);
        assert!(is_refused(vendor));
        // A screen that says nothing of a failure leaves what was kept as it was; a Thread that came up signed in takes it all back.
        assert!(!look(vendor, &text_of(&SIGNED_IN_LINES)));
        assert!(is_refused(vendor));
        forget(vendor);
        assert!(!is_refused(vendor) && said(vendor).is_none());
        assert!(!look(VendorId::Claude, &failed_with("the network is down")), "only Gemini CLI's screen is read for it");
    }

    #[test]
    fn the_failure_line_is_read_whole_over_the_rows_that_wrap_it_and_only_under_the_menu_of_ways() {
        use crate::vendors::gemini::sign_in_failure_on_screen as read;
        let under_the_menu = |rows: &[&str]| {
            let mut all: Vec<&str> = LINES[10..15].to_vec();
            all.extend(rows.iter().copied());
            text_of(&all)
        };
        // A narrow pane wraps the line over three rows; the hint that the screen draws under its menu is no part of it.
        let wrapped = under_the_menu(&["  Failed to sign in. Message: an account of a company", "  needs a project (set GOOGLE_CLOUD_PROJECT) before it", "  can be used", "  (Use Enter to select)"]);
        assert_eq!(read(&wrapped).as_deref(), Some("an account of a company needs a project (set GOOGLE_CLOUD_PROJECT) before it can be used"));
        // The wording of older versions, and the last of two attempts.
        assert_eq!(read(&under_the_menu(&["  Failed to login. Message: the project is not set"])).as_deref(), Some("the project is not set"));
        let twice = under_the_menu(&["  Failed to sign in. Message: the first", "", "  Failed to sign in. Message: the second", "  (Use Enter to select)"]);
        assert_eq!(read(&twice).as_deref(), Some("the second"));
        // No menu of ways above the line: a conversation that prints such a line is not a sign-in that failed. A line that says nothing after its start says nothing.
        assert_eq!(read("Failed to sign in. Message: the network is down\n"), None);
        assert_eq!(read(&under_the_menu(&["  Failed to sign in."])), None);
        assert_eq!(read(&text_of(&SIGNED_IN_LINES)), None);
        assert_eq!(read(""), None);
    }
}
