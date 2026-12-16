//! `Fence OpenCode, omp and Pi` (the row of the tab Workers & access of the Agents page, `fence_agents`, b1702): whether the three agents that have no fence of their own start inside a Mac's profile. The row is
//! in view on its tab whatever the file says (it is off as it starts), a press on it picks the key, and the page's search finds it. Every window here has the list of agents that the test says
//! (`catalogue_stand_in`), whatever this Mac has: nothing is read, written or run.

use super::agent_list::{entries_named, found, home_of, scrolled_to, the_list};
use super::*;
use crate::catalogue::State;

/// The Agents page with Claude Code that is here, and `text` in the file.
fn the_page(cx: &mut TestAppContext, text: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let config = Config::parse(text).expect("the file is right");
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    the_list(cx, &config, agents, &home_of("fence-agents"))
}

#[gpui_kit::test]
fn the_row_is_on_the_tab_workers_and_access_in_view_whether_it_is_on_or_off_and_no_other_tab_has_it(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Workers & access, whatever the file says, behind no fold; the tab with the list does not draw it.
    for text in ["", "fence_agents = true\n"] {
        let (_guard, handle, view) = the_page(cx, text);
        assert!(!drawn(cx, handle).has("settings-fence-agents"), "{text:?}: the tab with the list has no such row");
        super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
        let boxes = scrolled_to(cx, handle, &view, "settings-fence-agents");
        assert!(boxes.has("settings-fence-agents"), "{text:?}: {:?}", boxes.0.keys().filter(|name| name.contains("fence")).collect::<Vec<_>>());
        assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)), "{text:?}: no fold is open for it");
    }
}

#[gpui_kit::test]
fn a_press_picks_the_key_the_other_way_from_what_the_file_says(cx: &mut TestAppContext) {
    for (text, press) in [("", true), ("fence_agents = true\n", false)] {
        let (_guard, handle, view) = the_page(cx, text);
        let (picked, _listening) = listen(cx, &view);
        super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
        scrolled_to(cx, handle, &view, "settings-fence-agents");
        click(cx, handle, "settings-fence-agents");
        assert_eq!(*picked.borrow(), [Pick::FenceAgents(press)], "{text:?}: off as it comes, so a press turns it on; on in the file, so a press turns it off");
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_it_is_about(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx, "");
    for words in ["fence", "sandbox", "seatbelt"] {
        let rows = found(cx, handle, &view, words);
        assert!(rows.iter().any(|row| row.ends_with(catalogue_page::more::FENCE_AGENTS)), "`{words}` finds the row: {rows:?}");
    }
}
