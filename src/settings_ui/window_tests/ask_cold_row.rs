//! `Ask before an old conversation` (the row under `More` of the Agents page, `ask_before_cold_resume`, b2780): whether a Claude Code Thread that is gone back to after an hour or more asks first.
//! The row is behind the fold until it is not as it starts (turned off, the fold opens by itself, as for every row in it), stands after the row of carrying on agents, a press on it picks the key,
//! and the page's search finds it. Every window here has the list of agents that the test says (`catalogue_stand_in`), whatever this Mac has: nothing is read, written or run.

use super::agent_list::{entries_named, found, home_of, scrolled_to, the_list};
use super::*;
use crate::catalogue::State;

/// The Agents page with Claude Code that is here, and `text` in the file.
fn the_page(cx: &mut TestAppContext, text: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let config = Config::parse(text).expect("the file is right");
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    the_list(cx, &config, agents, &home_of("ask-cold-resume"))
}

#[gpui_kit::test]
fn the_row_is_behind_more_until_it_is_off_and_then_the_fold_opens_by_itself(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = the_page(cx, "");
        assert!(!drawn(cx, handle).has("ask-cold-resume"), "the fold is closed while every row in it is as it starts");
        click(cx, handle, "settings-advanced-agents");
        let boxes = scrolled_to(cx, handle, &view, "ask-cold-resume");
        assert!(boxes.has("ask-cold-resume") && boxes.has("resume-agents"), "{:?}", boxes.0.keys().filter(|name| name.contains("resume")).collect::<Vec<_>>());
        assert!(boxes.at("resume-agents").bottom() <= boxes.at("ask-cold-resume").y + 1.0, "after the row of carrying on agents, with the rows of what a resume does");
    }
    let (_guard, handle, _view) = the_page(cx, "ask_before_cold_resume = false\n");
    assert!(drawn(cx, handle).has("ask-cold-resume"), "a row that is not as it starts is never behind a line to find");
}

#[gpui_kit::test]
fn a_press_picks_the_key_the_other_way_from_what_the_file_says(cx: &mut TestAppContext) {
    for (text, press) in [("", false), ("ask_before_cold_resume = false\n", true)] {
        let (_guard, handle, view) = the_page(cx, text);
        let (picked, _listening) = listen(cx, &view);
        if text.is_empty() {
            click(cx, handle, "settings-advanced-agents");
        }
        scrolled_to(cx, handle, &view, "ask-cold-resume");
        click(cx, handle, "ask-cold-resume");
        assert_eq!(*picked.borrow(), [Pick::AskBeforeColdResume(press)], "{text:?}: on as it comes, so a press turns it off; off in the file, so a press turns it on");
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_it_is_about(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    for words in ["old conversation", "cold resume", "quiet hour"] {
        let rows = found(cx, handle, &view, words);
        assert!(rows.iter().any(|row| row == "agents/Ask before an old conversation"), "`{words}` finds the row: {rows:?}");
    }
}

#[test]
fn the_key_is_on_by_default_and_a_pick_writes_it_both_ways() {
    assert!(Config::default().ask_before_cold_resume);
    assert!(Config::parse("").unwrap().ask_before_cold_resume);
    assert!(!Config::parse("ask_before_cold_resume = false\n").unwrap().ask_before_cold_resume);
    for on in [true, false] {
        let text = crate::config_edit::apply("", &Pick::AskBeforeColdResume(on).changes()).expect("a flat key can be written");
        assert!(text.contains(&format!("ask_before_cold_resume = {on}")), "{text}");
        assert_eq!(Config::parse(&text).unwrap().ask_before_cold_resume, on);
    }
}
