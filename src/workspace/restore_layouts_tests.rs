//! The window side of a restore from the layouts that builds of the last weeks wrote (`night_restore_old_state`, fourth pass): each of the fixtures of
//! `config::restore_state3_tests` and `config::restore_state4_tests` is given to a window whose server is gone (every pane is made again), and the window comes back with its tabs,
//! the sections of its list of tabs with the tabs that were in them, and the names that the person gave panes; what it writes then is a layout that is read again as it is. The
//! windows are GPUI's test platform and the session is closed: nothing is spawned, so this runs where the pty tests do not. What `Workspace::build` reads (the closed tabs, the
//! groups of the list of sessions, the font) is not given here: it seeds the process-wide memory of the viewed files and of the links, which a test must not touch.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

/// The names that a layout gives panes, in order of the words.
fn names_of(state: &State) -> Vec<String> {
    let mut names: Vec<String> = state.pane_names.values().cloned().collect();
    names.sort();
    names
}

/// The tabs of a layout's list that stand in a section, each by its section and the time it was opened.
fn in_a_section(state: &State) -> Vec<(Option<String>, Option<u64>)> {
    state.list_tabs.iter().filter(|tab| tab.section.is_some()).map(|tab| (tab.section.clone(), tab.opened)).collect()
}

/// Gives the window the layout of `commit`, and looks at what it says of itself when it is asked to save.
fn comes_back_as_read(cx: &mut TestAppContext, commit: &str, text: &str) {
    let mut read: State = serde_json::from_str(text).unwrap_or_else(|error| panic!("{commit}: {error}"));
    // The Browser is a native view, which a test window has none of: its pane is a shell here.
    read.browsers.clear();
    let given = read.clone();
    let (_guard, _handle, ws) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        ws.persist = true;
        ws.restore(&given, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    cx.update(|cx| {
        let ws = ws.read(cx);
        // The Browser is a tab of its own from the commit that added it.
        let tabs = if matches!(commit, "ed614095" | "0ef3638d") { 2 } else { 3 };
        assert_eq!(ws.tabs.len(), tabs, "{commit}: the tabs did not come back");
        assert_eq!(ws.active, read.active, "{commit}: the tab in front");
        assert_eq!(ws.tabs[0].name.as_deref(), Some("thread"), "{commit}");
        assert!(ws.tabs.iter().all(|tab| !tab.root.leaves().is_empty()), "{commit}: a tab with no pane");
        let saved = ws.state(cx);
        assert_eq!(saved.tabs.len(), tabs, "{commit}: the tabs that the window saves");
        // What a window keeps of its list is saved as it was read.
        assert_eq!(saved.list_sections, read.list_sections, "{commit}: the sections of the list of tabs");
        assert_eq!(in_a_section(&saved), in_a_section(&read), "{commit}: the tab that was in a section");
        assert_eq!(names_of(&saved), names_of(&read), "{commit}: the names of the panes");
        // The names are on the panes that they were given to: the first leaf of the first tab, and the second of the second.
        if !read.pane_names.is_empty() {
            let (first, second) = (ws.tabs[0].root.leaves()[0], ws.tabs[1].root.leaves()[1]);
            assert_eq!(ws.panes[&first].given_name.as_deref(), Some("main"), "{commit}");
            assert_eq!(ws.panes[&second].given_name.as_deref(), Some("notes"), "{commit}");
        }
        // What the window saves is a layout that is read again as it is.
        let text = serde_json::to_string(&saved).unwrap();
        let again: State = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{commit}: the layout that the window saves is not read: {error}"));
        assert_eq!(again, saved, "{commit}: the layout that the window saves is read another way");
    });
}

macro_rules! layouts_that_come_back {
    ($($name:ident: $commit:literal,)*) => {
        $(
            #[gpui_kit::test]
            fn $name(cx: &mut TestAppContext) {
                comes_back_as_read(cx, $commit, include_str!(concat!("../../core/src/config/fixtures/state_", $commit, ".json")));
            }
        )*
    };
}

layouts_that_come_back! {
    the_layout_of_ed614095_comes_back_in_a_window_and_is_saved_as_it_was_read: "ed614095",
    the_layout_of_0ef3638d_comes_back_in_a_window_and_is_saved_as_it_was_read: "0ef3638d",
    the_layout_of_b95a3b04_comes_back_in_a_window_and_is_saved_as_it_was_read: "b95a3b04",
    the_layout_of_aba2e5cd_comes_back_in_a_window_and_is_saved_as_it_was_read: "aba2e5cd",
    the_layout_of_2f05185f_comes_back_in_a_window_and_is_saved_as_it_was_read: "2f05185f",
    the_layout_of_02fc9892_comes_back_in_a_window_and_is_saved_as_it_was_read: "02fc9892",
    the_layout_of_f3cca5b6_comes_back_in_a_window_and_is_saved_as_it_was_read: "f3cca5b6",
    the_layout_of_9b0458ab_comes_back_in_a_window_and_is_saved_as_it_was_read: "9b0458ab",
    the_layout_of_2e581bd1_comes_back_in_a_window_and_is_saved_as_it_was_read: "2e581bd1",
    the_layout_of_f20abfbb_comes_back_in_a_window_and_is_saved_as_it_was_read: "f20abfbb",
}
