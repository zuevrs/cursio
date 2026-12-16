//! `Offer to compact a quiet Thread` (the row of the tab Thread of the Agents page, `offer_compact`, b2837): whether a Thread that has been quiet for a while and holds a lot offers to compact. The row is
//! in view on its tab whatever the file says (turned off, no fold opens for it), a press on it picks the key, and the page's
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
fn the_row_is_on_the_tab_thread_in_view_whether_it_is_on_or_off_and_no_fold_opens_for_it(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread, whatever the file says; the tab with the list does not draw it, and turning it off opens no fold.
    for text in ["", "offer_compact = false\n"] {
        let (_guard, handle, view) = the_page(cx, text);
        assert!(!drawn(cx, handle).has("settings-offer-compact"), "{text:?}: the tab with the list has no such row");
        super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
        let boxes = scrolled_to(cx, handle, &view, "settings-offer-compact");
        // Mended to the new fact: the row it stood after, `Ask before an old Thread`, is out with the card of the cold resume. The pin of the order of the two rows is deleted with it (a pin of place).
        assert!(boxes.has("settings-offer-compact"), "{text:?}: {:?}", boxes.0.keys().filter(|name| name.contains("compact")).collect::<Vec<_>>());
        assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)), "{text:?}: no fold is open for it");
    }
}

#[gpui_kit::test]
fn a_press_picks_the_key_the_other_way_from_what_the_file_says(cx: &mut TestAppContext) {
    for (text, press) in [("", false), ("offer_compact = false\n", true)] {
        let (_guard, handle, view) = the_page(cx, text);
        let (picked, _listening) = listen(cx, &view);
        super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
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
