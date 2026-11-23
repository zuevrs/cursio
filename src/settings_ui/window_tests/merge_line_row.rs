//! The switch `Remove agent Co-Authored-By line` of the Projects page (`merge_drop_agent_line`): a row with the rows of the Worktrees, after the clean-up of merged Tasks, and not at the head of the page; off
//! until the file says it is on, and a press picks the other end. The words under the title say what a merge does then, a search finds the row by the words a person looks for it by, and the line that a
//! script reads says the state. What the key does to a merge is in `gitops::gh::merge_line_tests`. Nothing here pins a size, a colour or a word.

use super::*;

fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open")
}

/// The window shows `config` (what it does when the file was written and read back).
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_row_stands_after_the_clean_up_of_merged_tasks_and_not_at_the_head_of_the_page(cx: &mut TestAppContext) {
    for days in [0, 7] {
        let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config { worktree_clean_days: days, ..Config::default() });
        let items = items_of(cx, handle, &view);
        let titles: Vec<&str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
        let at = |title: &str| titles.iter().position(|have| *have == title).unwrap_or_else(|| panic!("{title} is a row of the page: {titles:?}"));
        assert!(at("Remove agent Co-Authored-By line") > at("Clean up merged Tasks"), "with the rows of the Worktrees, after what is cleaned after a merge ({days} days): {titles:?}");
        assert!(at("Remove agent Co-Authored-By line") > at("Editor"), "{titles:?}");
        let described = items.iter().find_map(|item| match item {
            Item::Row(row) if row.title == "Remove agent Co-Authored-By line" => Some(row.detail.is_some()),
            _ => None,
        });
        assert_eq!(described, Some(true), "the row says under its title what a merge does then");
    }
}

#[gpui_kit::test]
fn the_switch_is_off_until_the_file_says_it_is_on_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-merge-drop-agent-line"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("settings-row-remove-agent-co-authored-by-line"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("  worktrees: merge keeps the agent line\n"), "{}", said(cx, &view));
    // The file says nothing: the switch is off, so a press turns it on.
    click(cx, handle, "settings-merge-drop-agent-line");
    assert_eq!(*picked.borrow(), [Pick::MergeDropAgentLine(true)]);
    // The file says it is on: a press turns it off.
    show(cx, handle, &view, &Config { merge_drop_agent_line: true, ..Config::default() });
    assert!(said(cx, &view).contains("  worktrees: merge removes the agent line\n"), "{}", said(cx, &view));
    click(cx, handle, "settings-merge-drop-agent-line");
    assert_eq!(*picked.borrow(), [Pick::MergeDropAgentLine(true), Pick::MergeDropAgentLine(false)]);
}

#[gpui_kit::test]
fn a_search_finds_the_row_by_the_words_a_person_looks_for_it_by(cx: &mut TestAppContext) {
    for typed in ["co-authored-by", "agent line", "squash commit", "coauthor"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let found = super::agent_list::found(cx, handle, &view, typed);
        assert!(found.iter().any(|row| row.ends_with("/Remove agent Co-Authored-By line")), "{typed:?} finds the row: {found:?}");
    }
}

#[test]
fn the_reference_names_the_row_of_the_key() {
    let reference = include_str!("../../../docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `merge_drop_agent_line` |")).expect("REFERENCE.md has a row for merge_drop_agent_line");
    assert!(row.contains("Remove agent Co-Authored-By line"), "the row of the key says where it is set in Settings: {row}");
}
