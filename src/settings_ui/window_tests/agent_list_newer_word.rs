//! The version that an agent runs is no word of the list of the Agents page (the owner's A1395: `Newer than we tested` was technical information that nobody needed there). MENDED to the new
//! fact: this file pinned that the LIST said it, in the one word of a ready agent that runs a version above the newest that its card was tried on (`tested_versions`). The list now says how a
//! ready agent stands whatever version it runs, and the fact is ONE quiet line on the page of the agent (`agent-page-says-untried`, `NEWER_THAN_TESTED`), for every agent whose card has a
//! range: only an agent that is here and in order has it; one inside its range, one whose version was not read and one that is not ready have none, as they had no word. Nothing is run: the
//! page is told what the look at the computer would have found.

use super::agent_list::{entries_named, first_agent, home_of, the_list};
use super::agents_health::{fine, told};
use super::agents_update::the_page;
use super::*;
use crate::agents_health::Found;
use crate::catalogue::State;
use crate::settings_ui::catalogue_page::rows;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;

fn words(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<(&'static str, String)> {
    cx.update(|cx| view.read(cx).agent_list_words())
}

fn of<'a>(said: &'a [(&'static str, String)], key: &str) -> &'a str {
    said.iter().find(|(card, _)| *card == key).map(|(_, word)| word.as_str()).unwrap_or_else(|| panic!("{key} has a line in the list: {said:?}"))
}

/// The page of the one agent that is in the list, ready and with Cursio set up in it, told that its program runs this version (None: the look read none).
fn page_at(cx: &mut TestAppContext, name: &str, vendor: VendorId, version: Option<&str>) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let key = vendor.spec().key;
    let (guard, handle, view) = the_page(cx, &format!("newer-than-tested-{key}"), &[name], Vec::new());
    told(cx, &view, vec![(vendor, Found { version: version.map(Into::into), ..fine(&format!("/{key}")) })]);
    (guard, handle, view)
}

/// What the page of the one agent says, and what its line of the list says: whether the quiet line is there, and whether the list's word is the one of a ready agent.
fn says(cx: &mut TestAppContext, name: &str, vendor: VendorId, version: Option<&str>) -> (bool, bool) {
    let (_guard, handle, view) = page_at(cx, name, vendor, version);
    let boxes = drawn(cx, handle);
    let said = words(cx, &view);
    (boxes.has("agent-page-says-untried"), of(&said, vendor.spec().key) == rows::word_of(Stand::Ready, None))
}

#[gpui_kit::test]
fn a_ready_agent_above_the_range_of_its_card_has_one_quiet_line_on_its_page_and_its_line_of_the_list_says_how_it_stands(cx: &mut TestAppContext) {
    assert_eq!(says(cx, "Claude Code", VendorId::Claude, Some("9.0.0")), (true, true), "a version above the newest that its card was tried on");
}

#[gpui_kit::test]
fn an_agent_inside_the_range_of_its_card_has_no_such_line_and_the_same_word_in_the_list(cx: &mut TestAppContext) {
    let newest = VendorId::Codex.spec().tested_versions.expect("the card of Codex has a range").newest;
    assert_eq!(says(cx, "Codex", VendorId::Codex, Some(newest)), (false, true), "the newest version of the range is inside it");
}

#[gpui_kit::test]
fn an_agent_whose_version_was_not_read_has_no_such_line_and_the_same_word_in_the_list(cx: &mut TestAppContext) {
    assert_eq!(says(cx, "Gemini CLI", VendorId::Gemini, None), (false, true), "no version was read, so nothing is said");
}

#[gpui_kit::test]
fn an_agent_that_is_not_ready_says_how_it_stands_in_the_list_and_has_no_such_line_whatever_version_it_runs(cx: &mut TestAppContext) {
    let list = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::NeedsSignIn)).collect();
    let (_guard, handle, view) = the_list(cx, &Config::default(), list, &home_of("newer-than-tested-sign-in"));
    first_agent(cx, handle, &view);
    told(cx, &view, vec![(VendorId::Claude, Found { version: Some("9.0.0".into()), ..fine("/claude") })]);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agent-page-says-untried"), "an agent that waits for a sign-in says so: {:?}", boxes.0.keys().filter(|name| name.starts_with("agent-page")).collect::<Vec<_>>());
    let said = words(cx, &view);
    // MENDED to the new fact: a line that waits for a sign-in says so by its button, `Sign in`, once (`list_says_word`), and has no word beside it that says the same.
    assert_eq!(of(&said, "claude"), "", "{said:?}");
}
