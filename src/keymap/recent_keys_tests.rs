//! The keys of the recently used tabs (b3647, b3648) and of Go to recent tab (b3540). The two lists of the tabs by when they were in front are places for a key and have none: Control-Tab opens
//! the list of the agents (`recent-agents`), and two places that can both be pressed may not share a chord. A person who wants Cursor's way for the tabs gives `recent-tabs` the chord and takes it
//! from `recent-agents` (an empty list is a command with no key), and then the key is bound in the Workspace and stays heard with the palette open, so that pressed again it walks the list it opened.
//! (Mended to the new fact when the pack was stacked on the keys of the agents' list: the tests said that Control-Tab is Next tab.)

use super::bindings::bindings;
use super::edit::clashes;
use super::live::{remember, shown};
use super::table::{Group, row_of};
use crate::config::KeysConfig;

fn own(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// The bindings, as `chord TAB action TAB context` lines, of the actions called `name`. The kit's loader reads the app's key mapper and its host, so it needs an app.
fn lines_of(cx: &gpui_kit::TestAppContext, keys: &KeysConfig, name: &str) -> Vec<String> {
    cx.update(|cx| bindings(keys, cx))
        .iter()
        .filter(|binding| binding.action().name() == name)
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            format!("{chord}\t{}\t{}", binding.action().name(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
        })
        .collect()
}

/// The pairs of commands that share a chord, as `a and b on chord`, for the two ids.
fn pairs(keys: &KeysConfig, ids: &[&str]) -> Vec<String> {
    clashes(keys)
        .into_iter()
        .filter(|(first, second, _)| ids.contains(&first.id) || ids.contains(&second.id))
        .map(|(first, second, chord)| format!("{} and {} on {chord:?}", first.id, second.id))
        .collect()
}

#[test]
fn the_row_is_a_place_for_a_key_in_the_workspace_with_no_chord_and_a_person_can_give_it_one() {
    let row = row_of("recent-tabs").expect("the command has a row: a key is something a person gives it");
    assert_eq!(row.words, "Recently used tabs, newest first", "the palette's words for the command");
    assert!(row.group == Group::Tabs, "it is listed with the other tabs' keys");
    assert!(row.rebindable, "the Keyboard page lets a person give it a key");
    assert!(!row.quiet, "its key is heard with the palette open: pressed again it walks the list that it opened");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("Workspace", &[][..])], "a place in the Workspace and no chord: Control-Tab is Recent agents");
    assert!(row.default_chords().is_empty());
}

#[gpui_kit::test]
fn the_keymap_that_cursio_gives_binds_no_key_to_the_list_and_control_tab_opens_the_agents(cx: &mut gpui_kit::TestAppContext) {
    let keys = KeysConfig::default();
    assert_eq!(lines_of(cx, &keys, "cursio::RecentTabs"), Vec::<String>::new(), "no default key");
    let agents = lines_of(cx, &keys, "cursio::OpenRecentAgents");
    assert!(agents.contains(&"ctrl-tab\tcursio::OpenRecentAgents\tWorkspace".to_string()), "Control-Tab is Recent agents: {agents:?}");
    let next = lines_of(cx, &keys, "cursio::NextTab");
    assert!(!next.iter().any(|line| line.starts_with("ctrl-tab\t")), "Control-Tab is no longer a second key of Next tab: {next:?}");
    assert_eq!(pairs(&keys, &["recent-tabs"]), Vec::<String>::new(), "and the list has no chord to clash with it");
}

#[gpui_kit::test]
fn a_chord_that_a_person_gives_is_bound_for_the_workspace_and_stays_heard_with_the_palette_open(cx: &mut gpui_kit::TestAppContext) {
    // Cursor's way: Control-Tab for the list of the tabs, and the agents' list left without a key, so that the two do not share.
    let keys = own(&[("recent-tabs", &["ctrl-tab"]), ("recent-agents", &[])]);
    assert_eq!(lines_of(cx, &keys, "cursio::RecentTabs"), ["ctrl-tab\tcursio::RecentTabs\tWorkspace".to_string()]);
    let quiet = cx
        .update(|cx| bindings(&keys, cx))
        .iter()
        .filter(|binding| binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>() == ["ctrl-tab"])
        .any(|binding| binding.action().name() == "zed::NoAction");
    assert!(!quiet, "no quiet line for the palette: the key reaches the window and walks the list that is open");
    assert_eq!(pairs(&keys, &["recent-tabs"]), Vec::<String>::new(), "Recent agents was moved off Control-Tab: no clash");
}

#[test]
fn the_same_chord_for_both_is_a_clash_that_the_keyboard_page_says() {
    let keys = own(&[("recent-tabs", &["ctrl-tab"])]);
    let found = pairs(&keys, &["recent-tabs"]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("recent-agents") && found[0].contains("recent-tabs"), "{found:?}");
}

#[test]
fn the_hint_is_none_until_a_key_is_given_and_follows_the_file_after() {
    remember(&KeysConfig::default());
    assert_eq!(shown("recent-tabs"), "", "no key: the palette's row says none");
    remember(&own(&[("recent-tabs", &["ctrl-tab"]), ("recent-agents", &[])]));
    assert_eq!(shown("recent-tabs"), "\u{2303}\u{21e5}", "the key a person gave, as a Mac writes it");
    remember(&KeysConfig::default());
}

#[test]
fn the_oldest_first_row_is_a_place_for_a_key_with_no_chord_beside_the_other() {
    let row = row_of("recent-tabs-oldest").expect("the command has a row: a key is something a person gives it");
    assert_eq!(row.words, "Recently used tabs, oldest first");
    assert!(row.group == Group::Tabs && row.rebindable && !row.quiet, "listed with the tabs' keys, rebindable, and heard with the palette open as its pair is");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("Workspace", &[][..])], "Control-Shift-Tab is Recent agents from the other end");
    assert!(row.default_chords().is_empty());
}

#[gpui_kit::test]
fn cursors_way_for_both_binds_control_tab_and_control_shift_tab_and_leaves_no_clash(cx: &mut gpui_kit::TestAppContext) {
    let keys = own(&[
        ("recent-tabs", &["ctrl-tab"]),
        ("recent-tabs-oldest", &["ctrl-shift-tab"]),
        ("recent-agents", &[]),
        ("least-recent-agents", &[]),
        ("next-tab", &["cmd-shift-]"]),
        ("previous-tab", &["cmd-shift-["]),
    ]);
    assert_eq!(lines_of(cx, &keys, "cursio::RecentTabs"), ["ctrl-tab\tcursio::RecentTabs\tWorkspace".to_string()]);
    assert_eq!(lines_of(cx, &keys, "cursio::RecentTabsOldest"), ["ctrl-shift-tab\tcursio::RecentTabsOldest\tWorkspace".to_string()]);
    assert_eq!(lines_of(cx, &keys, "cursio::NextTab"), ["cmd-shift-]\tcursio::NextTab\tWorkspace".to_string()], "Next tab keeps its other chord");
    assert_eq!(pairs(&keys, &["recent-tabs", "recent-tabs-oldest"]), Vec::<String>::new());
    // Given alone, Control-Shift-Tab clashes with the agents' list from its other end, which has it by default.
    let found = pairs(&own(&[("recent-tabs-oldest", &["ctrl-shift-tab"])]), &["recent-tabs-oldest"]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("least-recent-agents"), "{found:?}");
}

#[test]
fn go_to_recent_tab_is_a_place_for_a_key_with_none_because_command_apostrophe_is_the_key_of_the_4_on_a_french_keyboard() {
    let row = row_of("go-to-recent-tab").expect("the command has a row: a key is something a person gives it");
    assert_eq!(row.words, "Go to recent tab");
    assert!(row.group == Group::Tabs && row.rebindable, "listed with the tabs' keys and rebindable");
    assert!(row.quiet, "it changes the tab in front, so the palette that is open does not hear it as the list openers do");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [("Workspace", &[][..])], "a place in the Workspace and no chord: Rex Beta's Command-apostrophe is where Go to tab 4 is heard on a French keyboard");
    assert_eq!(row.default_chords_as(false), Vec::<String>::new());
    assert_eq!(row.default_chords_as(true), Vec::<String>::new());
}

#[gpui_kit::test]
fn the_keymap_that_cursio_gives_binds_nothing_to_it_and_nothing_holds_command_apostrophe_so_tab_four_is_heard_on_a_french_keyboard(cx: &mut gpui_kit::TestAppContext) {
    let keys = KeysConfig::default();
    assert_eq!(lines_of(cx, &keys, "cursio::GoToRecentTab"), Vec::<String>::new(), "no default key");
    // The twin of `cmd-4` on a French keyboard is `cmd-'` (`audit_golden.txt`), and a twin is not given a chord that another binding of the context has.
    let held: Vec<String> = cx
        .update(|cx| bindings(&keys, cx))
        .iter()
        .filter(|binding| binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>() == ["cmd-'"])
        .map(|binding| binding.action().name().to_string())
        .collect();
    assert_eq!(held, Vec::<String>::new(), "no default binding has `cmd-'`");
    // A person on another keyboard who gives it the chord has it bound, and the page reports no clash.
    let own_key = own(&[("go-to-recent-tab", &["cmd-'"])]);
    assert_eq!(lines_of(cx, &own_key, "cursio::GoToRecentTab"), ["cmd-'\tcursio::GoToRecentTab\tWorkspace".to_string()]);
    assert_eq!(pairs(&own_key, &["go-to-recent-tab"]), Vec::<String>::new());
}

#[test]
fn the_hint_of_go_to_recent_tab_is_none_until_a_person_gives_it_a_key() {
    remember(&KeysConfig::default());
    assert_eq!(shown("go-to-recent-tab"), "", "no key: the palette's row says none");
    remember(&own(&[("go-to-recent-tab", &["alt-cmd-'"])]));
    assert_eq!(shown("go-to-recent-tab"), "\u{2325}\u{2318}'", "the key a person gave, as a Mac writes it");
    remember(&KeysConfig::default());
}
