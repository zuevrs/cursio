//! The switch `Show tips in a new Thread` on the Agents page, on the tab Thread in view (b3395): one row that sits after the switch of the visuals, with a line under its title that says what off does, and a
//! switch that is on until the file says it is off and writes its key (`Pick::ShowTips`). A file that says it is off opens no fold, as the row is in view, and a search finds the
//! row and goes to its tab. What the key does to a Thread is in `chat_ui/window_tests/tips_line.rs`.

use super::agents_told::{page_down_to, rows_of_the_thread_tab};
use super::*;
use catalogue_page::more::SHOW_TIPS;

fn is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS))
}

#[gpui_kit::test]
fn the_tab_thread_has_one_row_for_the_tips_with_a_line_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (titles, about) = rows_of_the_thread_tab(cx, handle, &view, tr!(SHOW_TIPS));
    let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == tr!(SHOW_TIPS)).map(|(at, _)| at).collect();
    assert_eq!(at.len(), 1, "one row, titled as the row is: {titles:?}");
    // DELETED (rule 8, a pin of look): where the row stood among its neighbours. More is cut into parts now (Undo, Thread, Messages, Sessions), and the row stands in its own part.
    assert!(about.is_some_and(|words| !words.trim().is_empty()), "the row says under its title what off does");
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_off_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-show-tips");
    let switch = boxes.at("settings-show-tips");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-show-tips"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the switch is on, so a press turns it off.
    click(cx, handle, "settings-show-tips");
    assert_eq!(*picked.borrow(), [Pick::ShowTips(false)]);
    // The file says it is off: a press turns it on.
    let off = Config { show_tips: false, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-show-tips");
    click(cx, handle, "settings-show-tips");
    assert_eq!(*picked.borrow(), [Pick::ShowTips(false), Pick::ShowTips(true)]);
}

#[gpui_kit::test]
fn the_switch_is_in_view_on_the_tab_thread_whatever_the_file_says_and_no_fold_opens_for_tips_that_are_off(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the switch is not behind a line that has to be found, so tips that are off are no reason to open More, and the tab with the list does not draw it.
    for file in ["show_tips = true", "show_tips = false"] {
        // (One window at a time: a window holds the lock of the tests until its guard goes, so the first is closed before the next is opened.)
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::parse(file).unwrap());
        assert!(!drawn(cx, handle).has("settings-show-tips"), "{file}: the tab with the list has no such switch");
        let boxes = super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
        assert!(boxes.has("settings-show-tips") && !is_open(cx, &view), "{file}: in view on the tab Thread, with no fold: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_search_finds_the_row_and_goes_to_the_tab_thread_with_no_fold_to_open(cx: &mut TestAppContext) {
    for typed in ["tips", "hint", "show tips", "empty thread"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        // Mended to the new fact (the harness opens `More` of Terminal and Appearance for a test that starts there): the search starts on General, where no fold is open. Mended to the NEW fact (the tabs): the hit
        // shows the tab Thread of the Agents page, and no fold opens for it.
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let rows = super::agent_list::found(cx, handle, &view, typed);
        let wanted = format!("agents/{}", tr!(SHOW_TIPS));
        let at = rows.iter().position(|row| *row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(!said(cx, &view).contains("  advanced open: agents\n") && said(cx, &view).contains("  agent tab: thread |"), "{typed:?}: {}", said(cx, &view));
        assert!(boxes.has("settings-show-tips"), "{typed:?}: the switch is drawn after the hit showed its tab");
    }
}
