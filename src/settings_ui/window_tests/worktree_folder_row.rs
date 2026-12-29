//! The row `Worktree folder` of the Projects page (`worktree_dir`): where the Worktrees of the Tasks are made. It stands in the rows of Worktrees, after `New Task Worktree`
//! and not at the head of the page. Under its title it says where a new Task goes: the folder as it is shown, or that what the file names is no whole path. `Choose folder…` writes
//! what the picker answered, whole, and `Reset` (there only while a folder is set) takes the key out of the file. A search finds the row and what a script reads says the folder.
//! What the key does to a Task is `worktree` and `workspace::isolation`'s; nothing here pins a size, a colour or a word.

use super::*;

fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open")
}

/// The titles of the rows of the page, in the order they stand.
fn titles(items: &[Item]) -> Vec<&'static str> {
    flat_rows(items).into_iter().map(|row| row.title).collect()
}

/// What the row says under its title.
fn said_under(items: &[Item]) -> String {
    flat_rows(items)
        .into_iter()
        .find_map(|row| if row.title == "Worktree folder" { row.detail.as_ref().map(|(words, _)| words.to_string()) } else { None })
        .expect("the row has words under its title")
}

/// The window shows `config` (what it does when the file was written and read back).
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_row_stands_after_how_a_new_task_starts_in_the_rows_of_worktrees_and_not_at_the_head_of_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let items = items_of(cx, handle, &view);
    let titles = titles(&items);
    let at = |title: &str| titles.iter().position(|have| *have == title).unwrap_or_else(|| panic!("{title} is a row of the page: {titles:?}"));
    assert!(at("Worktree folder") > at("New Task Worktree"), "after how a new Task starts: {titles:?}");
    assert!(at("Worktree folder") > at("Editor") && at("Worktree folder") < at("Clean merged Tasks"), "{titles:?}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-row-worktree-folder"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_row_says_where_a_task_goes_and_the_search_and_the_dump_say_the_same(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join("cursio-worktree-folder-says");
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    // The home that the window has is read once the window is open and never before it (`probe::WindowGuard`): the window test pins one of its own.
    let shown = crate::worktree::shown(&folder, roots::home().as_deref());
    let next_to = said_under(&items_of(cx, handle, &view));
    assert!(said(cx, &view).contains("  worktrees: folder next to each project\n"), "the file names no folder: {}", said(cx, &view));

    show(cx, handle, &view, &Config { worktree_dir: Some(folder.to_string_lossy().to_string()), ..Config::default() });
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let in_folder = said_under(&items_of(cx, handle, &view));
    // A folder that is long is cut as every hint is (`calm::cut_hint`), and how long it is depends on where the temp folder of this computer is: the row keeps the start of it.
    let kept: String = if in_folder.ends_with('\u{2026}') { shown.chars().take(40).collect() } else { shown.clone() };
    assert!(in_folder.contains(&kept) && !next_to.contains(&kept) && in_folder != next_to, "the row says the folder, and only when the file names one: {next_to:?} / {in_folder:?}");
    assert!(said(cx, &view).contains(&format!("  worktrees: folder {}\n", folder.display())), "{}", said(cx, &view));

    // A folder that is no whole path (written by hand) is said so, with what it was written as, and is no place that a Task goes to.
    show(cx, handle, &view, &Config { worktree_dir: Some("tasks".to_string()), ..Config::default() });
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let by_hand = said_under(&items_of(cx, handle, &view));
    assert!(by_hand.contains("tasks") && by_hand != next_to && by_hand != in_folder, "{by_hand:?}");

    // The search's table has the row with the words that the row says.
    let table = cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.searchable_of(Page::Projects))).unwrap();
    assert!(table.iter().any(|(title, detail, ..)| *title == "Worktree folder" && *detail == by_hand), "{table:?}");
    let found = super::agent_list::found(cx, handle, &view, "worktree folder");
    assert!(found.iter().any(|row| row.ends_with("/Worktree folder")), "a search for the row's own words finds it: {found:?}");
}

#[gpui_kit::test]
fn choose_writes_the_folder_the_picker_answered_whole_and_reset_takes_the_key_out_and_is_there_only_while_a_folder_is_set(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join("cursio-worktree-folder-chosen");
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("worktree-folder-choose"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("worktree-folder-reset"), "there is nothing to take back while the file names no folder");

    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.worktree_folder_chosen(&folder, cx))).expect("the window is open");
    assert_eq!(*picked.borrow(), [Pick::WorktreeDir(folder.to_string_lossy().to_string())]);

    // The pick is written as the shell writes it, and the window shows the file that was read back: the key is the whole folder, and Reset is there.
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    let config = Config::parse(&written).unwrap();
    assert_eq!(config.worktree_dir.as_deref(), folder.to_str(), "{written}");
    show(cx, handle, &view, &config);
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    assert!(drawn(cx, handle).has("worktree-folder-reset"), "a folder is set, so it can be taken back");
    assert!(said(cx, &view).contains(&format!("  worktrees: folder {}\n", folder.display())), "{}", said(cx, &view));

    click(cx, handle, "worktree-folder-reset");
    assert_eq!(picked.borrow().last(), Some(&Pick::WorktreeDir(String::new())));
    let cleared = crate::config_edit::apply(&written, &Pick::WorktreeDir(String::new()).changes()).unwrap();
    assert_eq!(Config::parse(&cleared).unwrap().worktree_dir, None, "{cleared}");
    assert!(!cleared.lines().any(|line| line.trim_start().starts_with("worktree_dir")), "the key is out of the file, not written empty: {cleared}");
    // Spaces alone name no folder either.
    assert_eq!(Pick::WorktreeDir("   ".to_string()).changes(), Pick::WorktreeDir(String::new()).changes());
}

#[test]
fn the_reference_names_the_row_of_the_key() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `worktree_dir` |")).expect("REFERENCE.md has a row for worktree_dir");
    assert!(row.contains("Worktree folder"), "the row of the key says where it is set in Settings: {row}");
}
