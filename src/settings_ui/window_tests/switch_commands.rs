//! The switches of the Terminal and Notifications pages and the palette's `set ` commands (`build106`, t3). The commands are made from a table
//! (`settings_ui::switches`), and the table is held to what the two pages build: a switch that a page draws and the table does not have turns
//! the first test red and says which, so that a pack that adds a switch to a page gets its command with one row and no way to forget it; a row
//! that no page draws turns it red the other way. The second test holds the table to what the pages SHOW: the table reads each switch as its
//! page does and sets it as its page does, in the settings as they come and in all of them turned the other way. The third follows a command
//! to the page that is open: the file now says it, and the page draws the new state.

use super::*;
use crate::config_edit;
use crate::settings_ui::switches;
use std::collections::{BTreeMap, BTreeSet};

/// The on and off controls that the Terminal and Notifications pages build for these settings: each by its name, with what its two states pick
/// and the state it was drawn in. The two rows of the extended palette stand under the strips of the Appearance page, which draws more switches than the table has
/// (Tab status, Pane glass ... have no command), so of that page only the names that the table has are kept.
fn built_switches(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> BTreeMap<String, (Pick, Pick, bool)> {
    let table: BTreeSet<String> = switches::ids().into_iter().collect();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            BUILT_SWITCHES.with(|built| built.borrow_mut().clear());
            for page in [Page::Terminal, Page::Notifications] {
                let _ = view.items(page, window, cx);
            }
            let mut drawn: BTreeMap<String, (Pick, Pick, bool)> =
                BUILT_SWITCHES.with(|built| built.borrow_mut().drain(..).map(|(name, on, off, drawn)| (name, (on, off, drawn))).collect());
            let _ = flat_items(view.items(Page::Appearance, window, cx));
            let beside: Vec<(String, (Pick, Pick, bool))> = BUILT_SWITCHES.with(|built| {
                built.borrow_mut().drain(..).filter(|(name, ..)| table.contains(name)).map(|(name, on, off, drawn)| (name, (on, off, drawn))).collect()
            });
            drawn.extend(beside);
            drawn
        })
    })
    .expect("the window is open")
}

/// The settings with every switch of the table turned the other way from what `config` has it.
fn turned_over(config: &Config) -> Config {
    let mut text = String::new();
    for id in switches::ids() {
        let now = switches::is_on(&id, config).expect("a switch of the table");
        let pick = switches::pick_for(&id, !now).expect("a pick for it");
        text = config_edit::apply(&text, &pick.changes()).unwrap_or_else(|why| panic!("{id}: {why}"));
    }
    Config::parse(&text).unwrap_or_else(|why| panic!("{why:?}\n{text}"))
}

#[gpui_kit::test]
fn every_switch_that_the_terminal_and_notifications_pages_draw_is_a_row_of_the_table_and_every_row_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let built = built_switches(cx, handle, &view);
    let drawn: BTreeSet<String> = built.keys().cloned().collect();
    let table: BTreeSet<String> = switches::ids().into_iter().collect();
    let strangers: Vec<&String> = drawn.difference(&table).collect();
    assert!(
        strangers.is_empty(),
        "a switch of the Terminal or the Notifications page that the palette has no command for: {strangers:?}. Give it a row in `settings_ui/switches.rs`: \
         the name the page gives it, how the settings read it, what sets it, and its words."
    );
    // Mended to the NEW fact (build209, n6): the dock badge is no Mac's alone (its number is on the button of the taskbar), so the Notifications page draws its
    // switch on Windows too and there is no row of the table that a page leaves out there.
    // And to the new fact again: the two rows of the extended palette moved under the strips of the Appearance page, which `built_switches` reads for the names of the table.
    let unseen: Vec<&String> = table.difference(&drawn).collect();
    assert!(unseen.is_empty(), "rows of `settings_ui/switches.rs` that no page draws (a row to take out, or a name that changed): {unseen:?}");
    assert!(drawn.len() > 40, "the two pages were built: {} switches", drawn.len());
    // Mended to the NEW fact (fix163, t1): Option as Meta is a choice of five since build116 (Alt, Special, Left, Right, Auto), so it is no On and Off choice and
    // no switch (its door is the command `Change option key behavior`), and no other choice of the two pages is On and Off: what is still held here is that
    // the cells of the grid are switches too.
    assert!(drawn.contains("notify-grid-done-sound"), "the cells of the grid are switches too");
}

#[gpui_kit::test]
fn the_table_reads_and_sets_each_switch_as_its_page_does_in_the_settings_as_they_come_and_turned_over(cx: &mut TestAppContext) {
    let come = Config::default();
    for config in [come.clone(), turned_over(&come)] {
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let built = built_switches(cx, handle, &view);
        assert!(built.len() > 30, "the pages were built: {}", built.len());
        for (name, (on, off, shown)) in built {
            assert_eq!(switches::is_on(&name, &config), Some(shown), "{name}: the page draws it {shown}, and the table reads it the other way");
            assert_eq!(switches::pick_for(&name, true), Some(on), "{name}: what the page picks for On");
            assert_eq!(switches::pick_for(&name, false), Some(off), "{name}: what the page picks for Off");
        }
    }
}

#[gpui_kit::test]
fn the_notifications_page_without_banners_draws_none_of_the_switches_that_hang_under_them_and_the_table_says_those_are_blocked(cx: &mut TestAppContext) {
    let config = Config::parse("[notifications]\nenabled = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Notifications, &config);
    let drawn: BTreeSet<String> = built_switches(cx, handle, &view).into_keys().collect();
    for fact in switches::facts(&config) {
        // Mended to the new fact (a row that waits on another setting is not drawn, `hung.rs`): a switch of another page can be blocked too, by a setting of its own page, and the page that is open here is the
        // Notifications page, so the others are left to the test of the table (`switches.rs`).
        if fact.page != "Notifications" {
            continue;
        }
        assert_eq!(
            fact.blocked.is_some(),
            !(drawn.contains(&fact.id) || fact.id.starts_with("notify-grid-")),
            "{}: the table says a switch is blocked exactly where its page leaves it out",
            fact.id
        );
    }
    assert!(!drawn.contains("told-bell") && drawn.contains("notifications"), "Banners itself is drawn, what hangs under it is not");
}

#[gpui_kit::test]
fn a_command_that_sets_a_switch_is_seen_by_the_page_that_is_open_as_soon_as_the_file_says_it(cx: &mut TestAppContext) {
    let come = Config::default();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &come);
    let before = built_switches(cx, handle, &view);
    let fact = switches::facts(&come).into_iter().find(|fact| fact.id == "visual-bell").expect("a command for the visual bell");
    // Mended to the new fact: the switch is named as its row is (`Bell flash`).
    assert_eq!((fact.title.as_str(), fact.to), ("Disable bell flash", false));
    assert!(before["visual-bell"].2, "the page draws it on");
    // What the window does with the pick: it writes it and reads the file again, and tells the page what the file now says.
    let pick = switches::pick_for(&fact.id, fact.to).unwrap();
    let written = config_edit::apply("", &pick.changes()).unwrap();
    let now = Config::parse(&written).unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&now, ThemeChoice::Auto, cx))).expect("the window is open");
    let after = built_switches(cx, handle, &view);
    assert!(!after["visual-bell"].2, "the page draws it off: {written:?}");
    let again = switches::facts(&now).into_iter().find(|fact| fact.id == "visual-bell").unwrap();
    assert_eq!((again.title.as_str(), again.to), ("Enable bell flash", true), "and the command now goes the other way");
}
