//! The page of an agent whose own screen refused the account (`sign_in_refused`, his A1273, 2026-12-06): Gemini CLI's `Log in with Google` ends, for a personal Google account, in Google's sentence on the agent's
//! own screen, and the page of the agent in Settings says it in the frame of Cursio's part, in Google's words with its address and what is left to do, until the agent is found ready. Nothing is run and nothing of
//! this computer's agents is read: the list and what the look at the computer found are the test's own.

use super::agent_list::{entries_named, first_agent, home_of, the_list};
use super::agents_health::{fine, told};
use super::*;
use crate::catalogue::State;
use crate::vendors::VendorId;

/// The page of `agent` in `state`, told that the look at the computer found it in place.
fn page_of(cx: &mut TestAppContext, name: &str, agent: &str, vendor: VendorId, state: State) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of(name);
    let (guard, handle, view) = the_list(cx, &Config::default(), vec![(entries_named(&[agent]).remove(0), state)], &home);
    first_agent(cx, handle, &view);
    told(cx, &view, vec![(vendor, fine("/agent"))]);
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_page_of_gemini_says_what_google_said_when_its_screen_refused_the_account(cx: &mut TestAppContext) {
    let (_guard, handle, view) = page_of(cx, "agents-refused-says", "Gemini CLI", VendorId::Gemini, State::NeedsSignIn);
    assert!(!said(cx, &view).contains("  refused "), "nothing was refused yet: {}", said(cx, &view));
    crate::sign_in_refused::remember(VendorId::Gemini);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    let line = seen.lines().find(|line| line.starts_with("  refused gemini-cli: ")).unwrap_or_else(|| panic!("the page has the line: {seen}"));
    // Google's sentence stands as Google's, with its address, and what is left to do is the line after it; the two lines are the card's own words (`firstrun::refused_words`).
    let words = crate::firstrun::refused_words(VendorId::Gemini.spec());
    assert_eq!(words.len(), 2);
    assert_eq!(line, format!("  refused gemini-cli: {} | {}", words[0], words[1]));
    assert!(words[0].contains(crate::vendors::gemini::INDIVIDUALS_REFUSED_SAYS) && words[0].contains("https://antigravity.google"), "{words:?}");
    assert!(boxes.has("agent-page-health"), "and the line is drawn in the frame of Cursio's part: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_line_is_not_there_for_an_agent_found_ready(cx: &mut TestAppContext) {
    // Gemini CLI that a check found ready is signed in whatever its screen said before.
    let (_guard, _handle, view) = page_of(cx, "agents-refused-ready", "Gemini CLI", VendorId::Gemini, State::Ready);
    crate::sign_in_refused::remember(VendorId::Gemini);
    assert!(!said(cx, &view).contains("  refused "), "{}", said(cx, &view));
}

// The two pages are two tests: a page's guard holds the window lock until the test ends, so a second page opened by the same test waits for the lock its own first page still holds, for ever, and with it every
// window test that comes after in the process.
#[gpui_kit::test]
fn the_line_is_not_there_for_another_agent_than_the_one_that_refused(cx: &mut TestAppContext) {
    crate::sign_in_refused::remember(VendorId::Gemini);
    // Another agent that needs signing in has no refusal of Google's on its page.
    let (_guard, _handle, view) = page_of(cx, "agents-refused-other", "Codex", VendorId::Codex, State::NeedsSignIn);
    assert!(!said(cx, &view).contains("  refused "), "{}", said(cx, &view));
}
