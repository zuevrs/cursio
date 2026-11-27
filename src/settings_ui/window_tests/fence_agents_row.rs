//! `Fence OpenCode, omp and Pi` (the row under `More` of the Agents page, `fence_agents`, b1702): whether the three agents that have no fence of their own start inside a Mac's profile. The row is behind
//! the fold until the key is on (it is off as it starts), a press on it picks the key, and the page's search finds it. Every window here has the list of agents that the test says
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
fn the_row_is_behind_more_until_it_is_on_and_then_the_fold_opens_by_itself(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = the_page(cx, "");
        assert!(!drawn(cx, handle).has("settings-fence-agents"), "the fold is closed while every row in it is as it starts");
        super::agents_calm::open_more(cx, handle, &view);
        let boxes = scrolled_to(cx, handle, &view, "settings-fence-agents");
        assert!(boxes.has("settings-fence-agents"), "{:?}", boxes.0.keys().filter(|name| name.contains("fence")).collect::<Vec<_>>());
    }
    let (_guard, handle, _view) = the_page(cx, "fence_agents = true\n");
    assert!(drawn(cx, handle).has("settings-fence-agents"), "a row that is not as it starts is never behind a line to find");
}

#[gpui_kit::test]
fn a_press_picks_the_key_the_other_way_from_what_the_file_says(cx: &mut TestAppContext) {
    for (text, press) in [("", true), ("fence_agents = true\n", false)] {
        let (_guard, handle, view) = the_page(cx, text);
        let (picked, _listening) = listen(cx, &view);
        if text.is_empty() {
            super::agents_calm::open_more(cx, handle, &view);
        }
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
