//! The rows that Windows does not have at all (`build208_win_words_and_dead_rows`, w1 and w2): Secure Keyboard Entry of the
//! Terminal page, and the click on the menu bar icon, of the Keyboard page. They are a Mac's: a lock that the Mac's own keyboard layer keeps, what a click on the icon of its menu
//! bar does. Where the pages are drawn as Windows draws them they are not drawn and the search is not given them, so that no control stands there that does nothing and no search finds
//! a row that is not there; where they are drawn as a Mac draws them, every one is there. (The Menu bar icon of the General page and Open Cursio at login were two more until
//! `build300_win_long_tail_window_place`: the icon is the tray's on a PC and the login item is a value of the person's `Run` key, so both rows are drawn there.)

use super::mac_only_rows::PretendWindows;
use super::*;
use crate::palette::Command;
use crate::settings_search::{Entry, rank};
use crate::settings_ui::mac_only;

/// Each of them: the page that has it on a Mac, and its title.
// Mended to the NEW fact (fewer rows): `Protect password prompts` is a choice of the row `Secure Keyboard Entry` (Passwords), so it is no row of its own and is not on this list.
const THEM: [(Page, &str); 2] = [
    (Page::Terminal, "Secure Keyboard Entry"),
    // Mended to the NEW fact (build300, items 1 and 3): the menu bar icon and the login item are drawn on Windows now (the tray icon, the `Run` value), so they are not here.
    (Page::Shortcuts, "Menu bar click"),
];

/// The titles of a page as it is drawn (`items`, flattened as the search reads a page) and as the search is given them (`searchable_of`).
fn titles_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, page: Page) -> (Vec<&'static str>, Vec<&'static str>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let mut drawn = Vec::new();
            searchable(&view.items(page, window, cx), None, &mut drawn);
            let planned = view.searchable_of(page);
            (drawn.into_iter().map(|row| row.0).collect(), planned.into_iter().map(|row| row.0).collect())
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn on_windows_the_pages_have_no_row_for_what_only_a_mac_does_and_a_mac_has_every_one(cx: &mut TestAppContext) {
    for (page, title) in THEM {
        let (_guard, handle, view) = settings_window(cx, page, &Config::default());
        let (drawn, planned) = titles_of(cx, handle, &view, page);
        assert!(drawn.contains(&title), "{title}: a Mac's page draws the row: {drawn:?}");
        assert!(planned.contains(&title), "{title}: and the search is given it: {planned:?}");
        let _windows = PretendWindows::on();
        let (drawn, planned) = titles_of(cx, handle, &view, page);
        assert!(!drawn.contains(&title), "{title}: a Windows page draws no row for it: {drawn:?}");
        assert!(!planned.contains(&title), "{title}: and the search is not given it: {planned:?}");
    }
}

/// What the search is given of every page, as the system of the window has it: the page, then the title, what the row says, the words it is found by
/// and the group of advanced settings that holds it.
type Plan = Vec<(Page, (&'static str, String, &'static str, Option<&'static str>))>;

fn plan_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Plan {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, _| Page::ALL.into_iter().flat_map(|page| view.searchable_of(page).into_iter().map(move |row| (page, row))).collect())
    })
    .expect("the window is open")
}

/// The rows that a search for `query` goes with, as `page: title` lines, in the order the search ranks them.
fn found_by(plan: &Plan, query: &str) -> Vec<String> {
    let entries: Vec<Entry> = plan.iter().map(|(page, row)| Entry { page: page.title(), label: row.0, detail: &row.1, keywords: row.2 }).collect();
    rank(query, &entries).into_iter().map(|hit| format!("{}: {}", plan[hit.index].0.title(), plan[hit.index].1.0)).collect()
}

#[gpui_kit::test]
fn a_search_for_the_menu_bar_or_the_lock_of_the_keyboard_finds_their_rows_on_a_mac_and_nothing_on_windows(cx: &mut TestAppContext) {
    // The window is held from the first line to the last: the flag that makes the pages Windows' is the one of every window test of the run.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let plan = plan_of(cx, handle, &view);
    let mac = found_by(&plan, "menu bar");
    // Mended to the NEW fact (b3176): the Mac's row of the icon is `Show app icon`, found by the menu bar as the switch was.
    assert!(mac.contains(&"General: Show app icon".to_string()), "a Mac finds the row by its name: {mac:?}");
    assert!(mac.contains(&"Keyboard: Menu bar click".to_string()), "and the row of its click, on the page that is called Keyboard: {mac:?}");
    assert!(found_by(&plan, "secure keyboard").contains(&"Terminal: Secure Keyboard Entry".to_string()));
    assert!(found_by(&plan, "password").contains(&"Terminal: Secure Keyboard Entry".to_string()), "the words of the old row of the password prompts find the one row that has them now");
    // Mended to the NEW fact (the calm General page): the login item's row is `Open at login`.
    assert!(found_by(&plan, "login item").contains(&"General: Open at login".to_string()));
    // The row that the View menu's line brings back is found by that menu on a Mac (a PC has none, so its words leave `menu` out, `terminal_page::TAB_LIST_WORDS_PC`).
    assert!(found_by(&plan, "view menu").contains(&"Appearance: Tab list".to_string()), "a Mac finds the row that its View menu brings back by the name of that menu");
    let _windows = PretendWindows::on();
    // Mended to the NEW fact (build300, items 1 and 3): the row of the icon is drawn on Windows, as the `Tray icon` (so the plan is read as a PC's, where the words are), and the login item
    // is found there too; what a person looks for by the Mac's words (`menu bar`, `system settings`, `macos`) is still found in no row.
    let plan = crate::keymap::windows::as_a_pc(|| plan_of(cx, handle, &view));
    assert_eq!(found_by(&plan, "menu bar"), Vec::<String>::new(), "a search for `menu bar` finds nothing on Windows");
    for query in ["menu bar icon", "tray", "secure keyboard", "password prompts", "login item", "open at login", "system settings", "macos"] {
        let found = found_by(&plan, query);
        for (_, title) in THEM {
            assert!(!found.iter().any(|line| line.ends_with(&format!(": {title}"))), "`{query}` finds `{title}` on Windows: {found:?}");
        }
    }
    assert!(found_by(&plan, "tray").contains(&"General: Tray icon".to_string()), "a PC finds the icon of the program by `tray`");
    assert!(found_by(&plan, "notification area").contains(&"General: Tray icon".to_string()), "and by the name that a PC gives the place");
    assert!(found_by(&plan, "login item").contains(&"General: Open at login".to_string()), "a PC finds the login item by its name too");
}

#[test]
fn the_page_and_the_palette_say_one_thing_about_the_lock_of_the_keyboard() {
    // The command table is where the flag is (`Command::only_on_a_mac`); the rows of the page that are hidden on Windows are held to it.
    assert_eq!(
        mac_only::absent_on(true, Page::Terminal, "Secure Keyboard Entry"),
        Command::ToggleSecureKeyboardEntry.only_on_a_mac(),
        "the row of the page and the command of the palette are both a Mac's, or neither"
    );
    // Mended to the NEW fact: the switch of the password prompts is a choice of the row above, and it is still a Mac's alone where the palette would make a command of it.
    assert!(mac_only::switch_is_a_macs("auto-secure-input"), "the switch that the palette would make a command of is a Mac's");
    for (page, title) in THEM {
        assert!(mac_only::absent_on(true, page, title), "{title} is hidden on Windows");
        assert!(!mac_only::absent_on(false, page, title), "{title}: a Mac and Linux draw every row");
    }
    assert!(!mac_only::absent_on(true, Page::Terminal, "Visual bell"), "a row that is not in the list is drawn everywhere");
    assert!(!mac_only::absent_on(true, Page::Appearance, "Menu bar click"), "the title is held to the page that has it");
}
