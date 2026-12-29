//! The row `Branch prefix` of the Projects page (`worktree_branch_prefix`): it stands in sight right after the row of how a new Task starts, which is what its branch is made for; its field shows the prefix that is in use
//! (`cursio/` while the file says none) so that it is changed by editing it; `Use` (and Return in the field) picks what was typed, and nothing when that is what is in use already; an empty
//! field is the choice of no prefix; `Reset` takes the key out; a prefix that git would refuse is told and nothing is picked; and a search finds the block. What a prefix does to a branch
//! is `worktree`'s. Nothing here pins a size, a colour or a word.

use super::*;

fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open")
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_branch_prefix(text, window, cx))).expect("the window is open");
}

/// A press of the control `name`, the page taken down to it first as a script scrolls: the block is the last part of the page and lies under the fold of the window.
fn scrolled_press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    super::agent_list::scrolled_to(cx, handle, view, name);
    click(cx, handle, name);
}

/// What the field holds.
fn held(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).fields.branch_prefix.read(cx).text().to_string())
}

/// The window shows `config` (what it does when the file was written and read back).
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_row_stands_in_sight_after_the_new_task_row_and_a_search_finds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let items = items_of(cx, handle, &view);
    // MENDED to the new fact: the block with a grey title over its field is a row with the field at its right, and it stands with the row of how a new Task starts, not behind the fold of the Worktrees.
    let at_block = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == "Branch prefix")).expect("the page has the row in sight");
    let at_row = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("the page has the row {title}"));
    assert_eq!(at_block, at_row("New Task Worktree") + 1, "right after the row of how a new Task starts");
    let boxes = drawn(cx, handle);
    for name in ["branch-prefix-field", "branch-prefix-use", "branch-prefix-reset"] {
        assert!(boxes.has(name), "{name} is on the page: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    for typed in ["branch prefix", "prefix", "branch name", "feature"] {
        let found = super::agent_list::found(cx, handle, &view, typed);
        assert!(found.iter().any(|row| row.ends_with("/Branch prefix")), "{typed:?} finds the block: {found:?}");
    }
}

#[gpui_kit::test]
fn the_field_shows_the_prefix_in_use_and_use_picks_what_was_typed_and_reset_takes_the_key_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let (picked, _listening) = listen(cx, &view);
    assert_eq!(held(cx, &view), "cursio/", "the prefix in use, while the file says none");
    assert!(said(cx, &view).contains("  worktrees: branch prefix cursio/\n"), "{}", said(cx, &view));

    // A press that changes nothing writes nothing: the key would say the default.
    scrolled_press(cx, handle, &view, "branch-prefix-use");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());

    typed(cx, handle, &view, "rz/");
    scrolled_press(cx, handle, &view, "branch-prefix-use");
    assert_eq!(*picked.borrow(), [Pick::WorktreeBranchPrefix(Some("rz/".to_string()))]);
    // The pick is written and read back, and the window shows it.
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    show(cx, handle, &view, &Config::parse(&written).unwrap());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    assert!(said(cx, &view).contains("  worktrees: branch prefix rz/\n"), "{}", said(cx, &view));
    scrolled_press(cx, handle, &view, "branch-prefix-use");
    assert_eq!(picked.borrow().len(), 1, "the same again picks nothing");

    // An empty field is the choice of no prefix, which is a key and not the key's absence.
    typed(cx, handle, &view, "");
    scrolled_press(cx, handle, &view, "branch-prefix-use");
    assert_eq!(picked.borrow().last(), Some(&Pick::WorktreeBranchPrefix(Some(String::new()))));
    show(cx, handle, &view, &Config { worktree_branch_prefix: Some(String::new()), ..Config::default() });
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    assert!(said(cx, &view).contains("  worktrees: branch prefix none\n"), "{}", said(cx, &view));

    // Reset: the key goes, and the field shows what is in use again.
    scrolled_press(cx, handle, &view, "branch-prefix-reset");
    assert_eq!(picked.borrow().last(), Some(&Pick::WorktreeBranchPrefix(None)));
    assert_eq!(held(cx, &view), "cursio/");
}

#[gpui_kit::test]
fn return_in_the_field_does_what_use_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let (picked, _listening) = listen(cx, &view);
    typed(cx, handle, &view, "feature/");
    super::keyboard_page::touch(cx, handle, &view, "branch-prefix-field");
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(*picked.borrow(), [Pick::WorktreeBranchPrefix(Some("feature/".to_string()))]);
}

#[gpui_kit::test]
fn a_prefix_that_git_would_refuse_is_told_and_nothing_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let (picked, _listening) = listen(cx, &view);
    for bad in ["a b/", "-x/", "/x", "a..b/", "a.lock/"] {
        typed(cx, handle, &view, bad);
        scrolled_press(cx, handle, &view, "branch-prefix-use");
        assert!(picked.borrow().is_empty(), "{bad:?} is refused: {:?}", picked.borrow());
        assert!(said(cx, &view).contains(&format!("  worktrees: branch prefix typed {bad:?} (refused)\n")), "{bad:?}: {}", said(cx, &view));
    }
    // What was typed is a prefix again: it is not refused, and a press picks it.
    typed(cx, handle, &view, "ok/");
    assert!(!said(cx, &view).contains("(refused)"), "{}", said(cx, &view));
    scrolled_press(cx, handle, &view, "branch-prefix-use");
    assert_eq!(*picked.borrow(), [Pick::WorktreeBranchPrefix(Some("ok/".to_string()))]);
}

#[test]
fn the_reference_names_the_block_of_the_key() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `worktree_branch_prefix` |")).expect("REFERENCE.md has a row for worktree_branch_prefix");
    assert!(row.contains("Branch prefix"), "the row of the key says where it is set in Settings: {row}");
}
