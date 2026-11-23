//! `Offer to compact a quiet Thread` (the row under `More` of the Agents page, `offer_compact`, b2837): whether a Thread that has been quiet for a while and holds a lot offers to compact. The row is
//! behind the fold until it is not as it starts (turned off, the fold opens by itself, as for every row in it), stands after `Ask before an old Thread`, a press on it picks the key, and the page's
//! search finds it. Every window here has the list of agents that the test says (`catalogue_stand_in`), whatever this Mac has: nothing is read, written or run.

use super::agent_list::{entries_named, found, home_of, scrolled_to, the_list};
use super::*;
use crate::catalogue::State;

/// The Agents page with Claude Code that is here, and `text` in the file.
fn the_page(cx: &mut TestAppContext, text: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let config = Config::parse(text).expect("the file is right");
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    the_list(cx, &config, agents, &home_of("offer-compact"))
}

#[gpui_kit::test]
fn the_row_is_behind_more_until_it_is_off_and_then_the_fold_opens_by_itself(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = the_page(cx, "");
        assert!(!drawn(cx, handle).has("settings-offer-compact"), "the fold is closed while every row in it is as it starts");
        super::agents_calm::open_more(cx, handle, &view);
        let boxes = scrolled_to(cx, handle, &view, "settings-offer-compact");
        assert!(boxes.has("settings-offer-compact") && boxes.has("ask-cold-resume"), "{:?}", boxes.0.keys().filter(|name| name.contains("cold") || name.contains("compact")).collect::<Vec<_>>());
        assert!(boxes.at("ask-cold-resume").bottom() <= boxes.at("settings-offer-compact").y + 1.0, "after the row about the same quiet Thread");
    }
    let (_guard, handle, _view) = the_page(cx, "offer_compact = false\n");
    assert!(drawn(cx, handle).has("settings-offer-compact"), "a row that is not as it starts is never behind a line to find");
}

#[gpui_kit::test]
fn a_press_picks_the_key_the_other_way_from_what_the_file_says(cx: &mut TestAppContext) {
    for (text, press) in [("", false), ("offer_compact = false\n", true)] {
        let (_guard, handle, view) = the_page(cx, text);
        let (picked, _listening) = listen(cx, &view);
        if text.is_empty() {
            super::agents_calm::open_more(cx, handle, &view);
        }
        scrolled_to(cx, handle, &view, "settings-offer-compact");
        click(cx, handle, "settings-offer-compact");
        assert_eq!(*picked.borrow(), [Pick::OfferCompact(press)], "{text:?}: on as it comes, so a press turns it off; off in the file, so a press turns it on");
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_it_is_about(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    for words in ["compact", "context window", "summarize"] {
        let rows = found(cx, handle, &view, words);
        assert!(rows.iter().any(|row| row.ends_with(catalogue_page::more::OFFER_COMPACT)), "`{words}` finds the row: {rows:?}");
    }
}

#[test]
fn the_key_is_on_by_default_and_a_pick_writes_it_both_ways() {
    assert!(Config::default().offer_compact);
    assert!(Config::parse("").unwrap().offer_compact);
    assert!(!Config::parse("offer_compact = false\n").unwrap().offer_compact);
    for on in [true, false] {
        let text = crate::config_edit::apply("", &Pick::OfferCompact(on).changes()).expect("a flat key can be written");
        assert!(text.contains(&format!("offer_compact = {on}")), "{text}");
        assert_eq!(Config::parse(&text).unwrap().offer_compact, on);
    }
}
