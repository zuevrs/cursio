//! The fold `Editor for a kind of file` of the Projects page (`[editor_kinds]`): it stands after the rows of the page and not in the middle of them, is shut while the file names no
//! editor for a kind and open by itself once it does, has a choice for each kind (`Same as Editor` and each editor that is installed), writes what is picked, takes the key out again with
//! `Same as Editor`, and tells under a kind the editor that the file names and is not here. A search finds a kind by what it is. What a door does with the choice is in
//! `workspace::editor_kinds_tests`. Nothing here pins a size, a colour or a word.

use super::*;
use crate::editor::FileKind;

fn items_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<Item> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open")
}

/// The window shows `config` (what it does when the file was written and read back).
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

/// The fold of the kinds, where the page has it.
fn fold_of(items: &[Item]) -> Option<&Advanced> {
    items.iter().find_map(|item| match item {
        Item::Advanced(advanced) if advanced.id == "editor-kinds" => Some(advanced),
        _ => None,
    })
}

/// The rows inside a fold.
fn rows_of(fold: &Advanced) -> Vec<&Row> {
    fold.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect()
}

#[gpui_kit::test]
fn the_fold_stands_after_the_rows_of_the_page_shut_while_no_kind_is_named_and_has_a_row_for_each_kind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let items = items_of(cx, handle, &view);
    let flat = flat_items_with_folds(&items);
    let row_at = |title: &str| flat.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    let fold_at = flat.iter().position(|item| matches!(item, Item::Advanced(advanced) if advanced.id == "editor-kinds")).expect("the fold is a part of the page");
    assert!(row_at("Editor") < fold_at && row_at("Show ignored files") < fold_at, "it stands after the rows of the Files panel");
    assert!(row_at("Clean merged Tasks") < fold_at, "and after the rows of the Worktrees: a fold in the middle of the rows would leave the rows after it a card with no head");
    let fold = fold_of(&items).expect("the fold");
    assert!(!fold.open, "no kind is named: the fold is shut, and the page is what it was");
    let titles: Vec<&str> = rows_of(fold).iter().map(|row| row.title).collect();
    let kinds: Vec<&str> = FileKind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(titles, kinds, "a row for each kind, in the order of the kinds");
    assert!(rows_of(fold).iter().all(|row| row.detail.is_none()), "a kind that names no editor says nothing under its name");
}

#[gpui_kit::test]
fn the_fold_is_open_by_itself_once_the_file_names_a_kind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::parse("[editor_kinds]\nrust = \"zed\"\n").unwrap());
    let items = items_of(cx, handle, &view);
    assert!(fold_of(&items).expect("the fold").open, "what was chosen is not behind a line to find");
}

#[gpui_kit::test]
fn a_choice_picks_the_editor_for_the_kind_and_same_as_editor_takes_it_out(cx: &mut TestAppContext) {
    let config = Config::parse("[editor_kinds]\nrust = \"zed\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for kind in FileKind::ALL {
        let name = format!("select-editor-kind-{}", kind.word());
        assert!(boxes.has(&name), "{name} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(said(cx, &view).contains("  editor kinds: rust zed\n"), "{}", said(cx, &view));

    // The list of Markdown opens, and Cursor is taken.
    super::agent_list::scrolled_to(cx, handle, &view, "select-editor-kind-markdown");
    click(cx, handle, "select-editor-kind-markdown");
    drawn(cx, handle);
    click(cx, handle, "editor-kind-markdown-cursor");
    assert_eq!(*picked.borrow(), [Pick::EditorKind("markdown", "cursor".to_string())]);

    // Rust is on Zed; `Same as Editor` takes it out, and the pick says `auto`, which the file never holds.
    super::agent_list::scrolled_to(cx, handle, &view, "select-editor-kind-rust");
    click(cx, handle, "select-editor-kind-rust");
    drawn(cx, handle);
    click(cx, handle, "editor-kind-rust-same-as-editor");
    assert_eq!(picked.borrow().last(), Some(&Pick::EditorKind("rust", "auto".to_string())));
}

#[gpui_kit::test]
fn an_editor_that_the_file_names_for_a_kind_and_is_not_here_is_told_under_the_kind(cx: &mut TestAppContext) {
    // The stand-in Mac of these tests has Cursor, VS Code and Zed.
    let config = Config::parse("[editor_kinds]\nrust = \"xcode\"\nmarkdown = \"zed\"\nswift = \"CotEditor\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    let items = items_of(cx, handle, &view);
    let fold = fold_of(&items).expect("the fold");
    let detail_of = |kind: FileKind| rows_of(fold).into_iter().find(|row| row.title == kind.name()).and_then(|row| row.detail.as_ref().map(|(text, _)| text.to_string()));
    assert!(detail_of(FileKind::Rust).is_some_and(|line| line.contains("Xcode")), "a named editor that is not installed is told by its name");
    assert!(detail_of(FileKind::Swift).is_some_and(|line| line.contains("CotEditor")), "a word that is no editor's is told as it was written");
    assert_eq!(detail_of(FileKind::Markdown), None, "one that is here has nothing under its name: the choice says it");
    assert_eq!(detail_of(FileKind::Go), None, "a kind that names none has nothing under its name");
}

#[gpui_kit::test]
fn with_no_editor_installed_the_page_has_no_fold_and_the_search_has_no_kind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    super::editor_row::set_test_editors(Some(Vec::new()));
    let items = items_of(cx, handle, &view);
    assert!(fold_of(&items).is_none(), "a kind has nothing to choose between where no editor is installed");
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Projects));
    assert!(rows.iter().all(|(.., group)| *group != Some("editor-kinds")), "{rows:?}");
}

#[gpui_kit::test]
fn a_search_finds_a_kind_by_what_it_is(cx: &mut TestAppContext) {
    for (typed, kind) in [("kotlin", FileKind::Jvm), ("markdown", FileKind::Markdown), ("typescript", FileKind::Script)] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
        let found = super::agent_list::found(cx, handle, &view, typed);
        assert!(found.iter().any(|row| row.ends_with(&format!("/{}", kind.name()))), "{typed:?} finds the row of {}: {found:?}", kind.word());
    }
}

#[gpui_kit::test]
fn the_line_a_script_reads_says_which_kinds_have_an_editor(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    assert!(said(cx, &view).contains("  editor kinds: none\n"), "{}", said(cx, &view));
    show(cx, handle, &view, &Config::parse("[editor_kinds]\nrust = \"zed\"\nmarkdown = \"vscode\"\n").unwrap());
    assert!(said(cx, &view).contains("  editor kinds: rust zed, markdown vscode\n"), "{}", said(cx, &view));
}
