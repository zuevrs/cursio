//! The choice `New tab opens` on the General page, first under `Startup` (`build115_new_tab_starts_calm`, t4; it stood beside the choices of the tabs on
//! Appearance until build242): one row, two words in a pill
//! (`Thread`, `Terminal`), a press that picks the other word (`Pick::NewTab`, which writes `new_tab`), and under the title the key of the kind that the
//! plus does not open (`⌥⌘T opens a Terminal`, `⌥⌘N opens a Thread`). That the search finds it is the lock-step test of `searchable_of`; that the plus
//! and the New Tab key do what it says is `workspace/new_tab_tests.rs`. Nothing is started and nothing is written.

use super::*;
use crate::config::NewTabOpens;

fn rows_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(&'static str, Option<String>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(Page::General, window, cx)
                .iter()
                .filter_map(|item| if let Item::Row(row) = item { Some((row.title, row.detail.as_ref().map(|(words, _)| words.to_string()))) } else { None })
                .collect()
        })
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_row_is_the_first_of_general_with_the_key_of_the_other_kind_under_its_title(cx: &mut TestAppContext) {
    // In a test, and in a window that a script drives, a new tab is a Terminal where the file says nothing, so the line names the Thread's key.
    for (what, config, line) in [
        ("nothing, in a test", Config::default(), "\u{2325}\u{2318}N opens a Thread"),
        ("terminal", Config { new_tab: Some(NewTabOpens::Terminal), ..Config::default() }, "\u{2325}\u{2318}N opens a Thread"),
        ("thread", Config { new_tab: Some(NewTabOpens::Thread), ..Config::default() }, "\u{2325}\u{2318}T opens a Terminal"),
    ] {
        let (_guard, handle, view) = settings_window(cx, Page::General, &config);
        let rows = rows_of(cx, handle, &view);
        let titles: Vec<&str> = rows.iter().map(|(title, _)| *title).collect();
        let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "New tab opens").map(|(at, _)| at).collect();
        assert_eq!(at.len(), 1, "{what}: one row, titled as the owner said: {titles:?}");
        // Mended to the new fact (build242, item 3): it was the last of the rows of the tabs on Appearance, and is the first row of General now.
        // Mended to the NEW fact: the updates have a page of their own and General opens with one line that points to it, which is no row of the list, so the row is the first again.
        // MENDED to the new fact (his b6167): the rows of the look are the one row `Update automatically`, and it is the one named here.
        assert!(!titles.contains(&"Update channel") && !titles.contains(&"Update automatically"), "{what}: no row of the updates is left on this page: {titles:?}");
        assert_eq!(at[0], 0, "{what}: it is the first row of General: {titles:?}");
        // MENDED to the new fact (his A1163d): the row that said where the tabs stand is `Tab position` now (the row `Tabs` is gone from every page).
        assert!(!titles.contains(&"Tab position") && !titles.contains(&"Tab details"), "{what}: and the rows of the tabs are not on this page: {titles:?}");
        assert_eq!(rows[at[0]].1.as_deref(), Some(line), "{what}: the line under the title names the key of the other kind");
    }
}

#[gpui_kit::test]
fn the_pill_has_the_two_words_and_a_press_on_one_that_is_not_chosen_picks_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("settings-row-new-tab-opens"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("settings-new-tab"), "the pill is named for the scripts");
    for word in ["settings-new-tab-thread", "settings-new-tab-terminal"] {
        assert!(boxes.has(word), "{word} is drawn: {:?}", boxes.0.keys().filter(|name| name.contains("new-tab")).collect::<Vec<_>>());
    }
    // The file says nothing, which in a test is a Terminal: a press on Thread picks it. (The row is the first of General and in view; the page is
    // taken to it as a hand would if it were not.)
    super::cursor_rows::into_view(cx, handle, &view, "settings-new-tab-thread");
    click(cx, handle, "settings-new-tab-thread");
    assert_eq!(*picked.borrow(), [Pick::NewTab(NewTabOpens::Thread)]);
    // The file says Thread: a press on Terminal picks that.
    let thread = Config { new_tab: Some(NewTabOpens::Thread), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&thread, ThemeChoice::Auto, cx))).unwrap();
    super::cursor_rows::into_view(cx, handle, &view, "settings-new-tab-terminal");
    click(cx, handle, "settings-new-tab-terminal");
    assert_eq!(picked.borrow().last(), Some(&Pick::NewTab(NewTabOpens::Terminal)));
}

#[gpui_kit::test]
fn a_file_that_says_terminal_has_terminal_chosen_so_the_arrows_go_from_it_and_round(cx: &mut TestAppContext) {
    // Which word is the chosen one is what the arrows go from, and they go round (`controls::walk`, the one rule of the arrows): End from Terminal, the
    // last word, is Terminal again, which is taken and picks nothing; Right comes round to Thread, as Left goes to it; Home is Thread. The window
    // is not told of the picks here, so Terminal stays the chosen word through the walk.
    let config = Config { new_tab: Some(NewTabOpens::Terminal), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::General, &config);
    let (picked, _listening) = listen(cx, &view);
    assert!(super::rows_keyboard::tab_to(cx, handle, &view, "settings-new-tab", 80), "Tab comes to the pill");
    super::rows_keyboard::tap(cx, handle, "end");
    assert!(picked.borrow().is_empty(), "Terminal is the chosen one and the last: End goes nowhere and picks nothing: {:?}", picked.borrow());
    for (key, picks) in [("right", 1), ("left", 2), ("home", 3)] {
        super::rows_keyboard::tap(cx, handle, key);
        assert_eq!(*picked.borrow(), vec![Pick::NewTab(NewTabOpens::Thread); picks], "{key} from Terminal is Thread");
    }
}

#[gpui_kit::test]
fn the_row_fits_a_narrow_page_and_its_words_stay_inside_it(cx: &mut TestAppContext) {
    for width in [700.0_f32, 350.0] {
        let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
        let boxes = super::welcome_settings::narrow(cx, handle, width, 700.0);
        let (body, pill) = (boxes.at("settings-body"), boxes.at("settings-new-tab"));
        assert!(pill.x >= body.x - 0.5 && pill.x + pill.w <= body.x + body.w + 0.5, "{width}: the pill is inside the page: {body:?} {pill:?}");
        let (thread, terminal) = (boxes.at("settings-new-tab-thread"), boxes.at("settings-new-tab-terminal"));
        assert!(thread.x + thread.w <= terminal.x + 0.5, "{width}: the two words stand side by side: {thread:?} {terminal:?}");
        assert!(terminal.x + terminal.w <= pill.x + pill.w + 0.5 && thread.x >= pill.x - 0.5, "{width}: and both are in the pill: {pill:?} {thread:?} {terminal:?}");
        assert!(terminal.h >= 16.0 && thread.h >= 16.0, "{width}: a word has the height of a word of the other pills: {thread:?} {terminal:?}");
    }
}

#[gpui_kit::test]
fn a_press_just_over_or_under_a_word_of_the_pill_picks_it_as_the_words_are_18_high_in_a_root_of_24(cx: &mut TestAppContext) {
    // MENDED to the new fact (rule 8): the named box is the whole choice, as high as the track (24), and the pill that carries the word is 18 high in the middle of it, three points in from each
    // edge; a point and a half in from the box's edge is over the pill's rim, on the choice (the exception of `settings-new-tab-*` in `agents.rs` is not needed for a box of 24 any more).
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let word = super::cursor_rows::into_view(cx, handle, &view, "settings-new-tab-thread").at("settings-new-tab-thread");
    press(cx, handle, word.x + word.w / 2.0, word.y + 1.5);
    assert_eq!(*picked.borrow(), [Pick::NewTab(NewTabOpens::Thread)], "a press over the word is a press on the choice");
    press(cx, handle, word.x + word.w / 2.0, word.bottom() - 1.5);
    assert_eq!(picked.borrow().len(), 2, "and so is one under it: {:?}", picked.borrow());
}

#[test]
fn a_pick_of_the_row_writes_the_word_of_new_tab_and_the_file_reads_it_back() {
    for opens in [NewTabOpens::Thread, NewTabOpens::Terminal] {
        let changes = Pick::NewTab(opens).changes();
        let text = crate::config_edit::apply("", &changes).expect("a file that is empty takes the key");
        assert!(text.contains(&format!("new_tab = \"{}\"", opens.word())), "{text}");
        let config = Config::parse(&text).expect("the file reads");
        assert_eq!(config.new_tab, Some(opens));
        assert_eq!(config.new_tab(), opens);
    }
    // A key that is there is changed where it stands, and the rest of the file is left as it was.
    let before = "# my notes\ntheme = \"dark\"\nnew_tab = \"thread\"\ntabs = \"vertical\"\n";
    let text = crate::config_edit::apply(before, &Pick::NewTab(NewTabOpens::Terminal).changes()).expect("the key is changed");
    assert!(text.contains("new_tab = \"terminal\"") && !text.contains("new_tab = \"thread\""), "{text}");
    assert!(text.contains("# my notes") && text.contains("theme = \"dark\"") && text.contains("tabs = \"vertical\""), "the rest of the file is as it was: {text}");
    assert_eq!(text.matches("new_tab").count(), 1, "one key, not two: {text}");
}

#[test]
fn the_other_keys_line_and_the_search_words_are_what_the_owner_asked_for() {
    use super::super::new_tab_row::{NEW_TAB_WORDS, other_key};
    assert_eq!(other_key(NewTabOpens::Thread), "\u{2325}\u{2318}T opens a Terminal");
    assert_eq!(other_key(NewTabOpens::Terminal), "\u{2325}\u{2318}N opens a Thread");
    for word in ["terminal", "shell", "new", "tab", "thread"] {
        assert!(NEW_TAB_WORDS.split_whitespace().any(|found| found == word), "a search for `{word}` finds the row");
    }
}
