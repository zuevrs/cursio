//! The line of an agent in the list of the Agents page says in its one word that the agent runs a version above the newest that its card was tried on (`NEWER_THAN_TESTED`, from the card's
//! `tested_versions` and the version that the look at the computer read): only an agent that is ready says it; one inside its range, one whose version was not read and one that is not ready say how
//! they stand, as they did. Nothing is run: the page is told what the look would have found.

use super::agent_list::{entries_named, home_of, the_list};
use super::agents_update::the_page;
use super::agents_health::{fine, told};
use super::*;
use crate::agents_health::Found;
use crate::catalogue::State;
use crate::settings_ui::catalogue_page::agent_page::list::NEWER_THAN_TESTED;
use crate::vendors::VendorId;

fn words(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<(&'static str, String)> {
    cx.update(|cx| view.read(cx).agent_list_words())
}

fn of<'a>(said: &'a [(&'static str, String)], key: &str) -> &'a str {
    said.iter().find(|(card, _)| *card == key).map(|(_, word)| word.as_str()).unwrap_or_else(|| panic!("{key} has a line in the list: {said:?}"))
}

#[gpui_kit::test]
fn a_ready_agent_above_the_range_of_its_card_says_so_and_one_inside_it_or_with_no_version_read_does_not(cx: &mut TestAppContext) {
    // Cursio is set up in each of the three, so that no line has a step left and each stands ready.
    let (_guard, handle, view) = the_page(cx, "newer-than-tested", &["Claude Code", "Codex", "Gemini CLI"], Vec::new());
    let newest = VendorId::Codex.spec().tested_versions.expect("the card of Codex has a range").newest;
    told(
        cx,
        &view,
        vec![
            (VendorId::Claude, Found { version: Some("9.0.0".into()), ..fine("/claude") }),
            (VendorId::Codex, Found { version: Some(newest.into()), ..fine("/codex") }),
            (VendorId::Gemini, Found { version: None, ..fine("/gemini") }),
        ],
    );
    drawn(cx, handle);
    let said = words(cx, &view);
    assert_eq!(of(&said, "claude"), NEWER_THAN_TESTED, "a version above the newest that its card was tried on");
    assert_ne!(of(&said, "codex"), NEWER_THAN_TESTED, "the newest version of the range is inside it");
    assert_ne!(of(&said, "gemini"), NEWER_THAN_TESTED, "no version was read, so nothing is said");
}

#[gpui_kit::test]
fn an_agent_that_is_not_ready_says_how_it_stands_whatever_version_it_runs(cx: &mut TestAppContext) {
    let list = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::NeedsSignIn)).collect();
    let (_guard, handle, view) = the_list(cx, &Config::default(), list, &home_of("newer-than-tested-missing"));
    told(cx, &view, vec![(VendorId::Claude, Found { version: Some("9.0.0".into()), ..fine("/claude") })]);
    drawn(cx, handle);
    let said = words(cx, &view);
    assert_ne!(of(&said, "claude"), NEWER_THAN_TESTED, "an agent that waits for a sign-in says so, and not that it is newer: {said:?}");
}
