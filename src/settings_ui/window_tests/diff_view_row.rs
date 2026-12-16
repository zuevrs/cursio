//! The row `Diff view` of the Agents page, on the tab Thread in view: how a change shows its two versions, `Unified` (the file says nothing) or `Split`, side by side. It stands right after the two rows about how
//! the lines of a Thread are set (`Wrap long lines` has diffs in its words too), says in one line what each word is, picks `Pick::DiffView` on a press, and has no fold to open when the file says `split`.
//! The key is the one the pane of the changes has its own switch for, so what a press writes is what that switch reads: the file text that the pick makes is read back here the way the app reads it.
//! That the search finds the row is the lock-step test of `searchable_of`. Nothing is started and nothing is written.

use super::*;
use crate::config::DiffView;

#[gpui_kit::test]
fn the_tab_thread_has_the_row_diff_view_after_the_rows_about_the_lines_of_a_thread_with_words_that_say_what_each_does(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread and no fold holds it.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            assert_eq!(titles.iter().filter(|seen| **seen == "Diff view").count(), 1, "one row, titled Diff view: {titles:?}");
            let wrap = titles.iter().position(|title| *title == "Wrap long lines").expect("the row of the wrap is there");
            // MENDED to the new fact (the row `Thread text size`, key `thread_text`): it stands between the wrap and the diff view, with the rows about how a Thread is set.
            assert_eq!(titles.get(wrap + 2), Some(&"Diff view"), "the diff view stands after the wrap and the size of the text: {titles:?}");
            let says = rows.iter().find(|row| row.title == "Diff view").and_then(|row| row.detail.as_ref()).map(|(words, _)| words.to_string()).unwrap_or_default();
            for word in ["Unified", "Split", "side by side"] {
                assert!(says.contains(word), "the words under the title say {word}: {says}");
            }
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_split_picks_it_and_what_it_writes_is_what_the_pane_of_the_changes_reads(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-diff-view-split");
    assert!(boxes.has("settings-row-diff-view"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    for word in ["settings-diff-view-unified", "settings-diff-view-split"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("diff")).collect::<Vec<_>>());
    }
    // The file says nothing, which is Unified: a press on Split picks it.
    click(cx, handle, "settings-diff-view-split");
    assert_eq!(*picked.borrow(), [Pick::DiffView(DiffView::Split)]);
    // What that pick writes is the key `diff_view`, and a config that reads it back has the pane draw the two versions side by side.
    let written = crate::config_edit::apply("", &Pick::DiffView(DiffView::Split).changes()).expect("the pick makes a file");
    assert!(written.contains("diff_view = \"split\""), "the key and its word: {written}");
    assert_eq!(Config::parse(&written).expect("the file reads").diff_view, DiffView::Split);
    // The file says split: a press on Unified picks that, and the file it makes reads Unified.
    let split = Config { diff_view: DiffView::Split, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&split, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-diff-view-unified");
    click(cx, handle, "settings-diff-view-unified");
    assert_eq!(picked.borrow().last(), Some(&Pick::DiffView(DiffView::Unified)));
    let back = crate::config_edit::apply(&written, &Pick::DiffView(DiffView::Unified).changes()).expect("the pick makes a file");
    assert_eq!(Config::parse(&back).expect("the file reads").diff_view, DiffView::Unified);
}

#[test]
fn no_fold_of_the_agents_page_opens_for_a_file_that_says_split_because_the_row_is_in_view_on_the_tab_thread() {
    // Mended to the NEW fact (the tabs): the row is in view, so split opens no fold.
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(!opens("diff_view = \"split\""), "split is in view on its tab");
    assert!(!opens("diff_view = \"unified\""), "a file that says what is so moves nothing");
    assert!(!opens(""), "an empty file moves nothing");
}
