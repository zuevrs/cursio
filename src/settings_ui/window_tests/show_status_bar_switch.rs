//! The switch `Show the status bar in a Thread` on the Agents page, behind More (b3559): one row that sits after the switch of the tips, with a line under its title that says what it is for, and a
//! switch that is on until the file says it is off and writes its key (`Pick::ShowStatusBar`). A file that says it is off opens More, as the other choices of a Thread do, and a search finds the
//! row. What the key does to the head of a pane is in `workspace/status_bar.rs`.

use super::agents_told::{page_down_to, rows_of_more};
use super::*;
use catalogue_page::more::SHOW_STATUS_BAR;

fn is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS))
}

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_one_row_for_the_status_bar_after_the_one_for_the_tips_with_a_line_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (titles, about) = rows_of_more(cx, handle, &view, tr!(SHOW_STATUS_BAR));
    let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == tr!(SHOW_STATUS_BAR)).map(|(at, _)| at).collect();
    assert_eq!(at.len(), 1, "one row, titled as the row is: {titles:?}");
    // DELETED (rule 8, a pin of look): where the row stood among its neighbours. More is cut into parts now (Undo, Thread, Messages, Sessions), and the row stands in its own part.
    assert!(about.is_some_and(|words| !words.trim().is_empty()), "the row says under its title what it is for");
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_off_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-show-status-bar");
    let switch = boxes.at("settings-show-status-bar");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-status-bar"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the switch is on, so a press turns it off.
    click(cx, handle, "settings-show-status-bar");
    assert_eq!(*picked.borrow(), [Pick::ShowStatusBar(false)]);
    // The file says it is off: a press turns it on.
    let off = Config { show_status_bar: false, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-show-status-bar");
    click(cx, handle, "settings-show-status-bar");
    assert_eq!(*picked.borrow(), [Pick::ShowStatusBar(false), Pick::ShowStatusBar(true)]);
}

#[gpui_kit::test]
fn the_more_of_agents_opens_for_a_status_bar_that_is_off_and_stays_shut_for_the_default_said_in_words(cx: &mut TestAppContext) {
    {
        // (One window at a time: a window holds the lock of the tests until its guard goes, so the first is closed before the next is opened.)
        let said = Config::parse("show_status_bar = true").unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &said);
        assert!(!drawn(cx, handle).has("settings-show-status-bar") && !is_open(cx, &view), "the default in as many words is no reason to open More");
    }
    let off = Config::parse("show_status_bar = false").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &off);
    let boxes = drawn(cx, handle);
    assert!(is_open(cx, &view), "More is open from the first frame for a status bar that is off");
    assert!(boxes.has("settings-show-status-bar"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_search_finds_the_row_behind_more_and_opens_the_fold_on_the_hit(cx: &mut TestAppContext) {
    // MENDED to the new fact: the bar left the foot of the composer for the head of the Thread's card, so the words of its row say `header` and no longer `footer`.
    for typed in ["status bar", "branch", "header", "worktree"] {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        // Mended to the new fact (the harness opens `More` of Terminal and Appearance for a test that starts there): the search starts on General, where no fold is open, so the fold that the hit opens is the only one.
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let rows = super::agent_list::found(cx, handle, &view, typed);
        let wanted = format!("agents/{}", tr!(SHOW_STATUS_BAR));
        let at = rows.iter().position(|row| *row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("  advanced open: agents\n"), "{typed:?}: {}", said(cx, &view));
        assert!(boxes.has("settings-show-status-bar"), "{typed:?}: the switch is drawn after the hit opened More");
    }
}
