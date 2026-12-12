//! The doors of the palette to the rows of the settings pages (b3180), through the real keys of the one search: the name of a row finds it, nothing typed lists none, `set ` lists them
//! with the switches, a row that a switch is the door to has no second line, and Return hands the window's own event on (`WorkspaceEvent::SettingRow`), with the page, the row and the
//! fold it sits behind. What the shell and the settings window do with the event is walked by `settings_ui/window_tests/setting_doors.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use crate::palette::{Choice, Entry};
use crate::settings_ui::{Page, rows};
use gpui_kit::{AnyWindowHandle, Subscription, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use crate::testkit::steps::settle;

type Gone = (Page, &'static str, Option<&'static str>);

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
    /// The doors that the window handed on to the shell.
    heard: Rc<RefCell<Vec<Gone>>>,
    _listening: Subscription,
}

fn open(cx: &mut TestAppContext) -> Opened {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "tab", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    let heard = Rc::new(RefCell::new(Vec::<Gone>::new()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::SettingRow { page, title, group } = event {
                told.borrow_mut().push((*page, *title, *group));
            }
        })
    });
    settle(cx, handle);
    Opened { _guard: guard, handle, view, heard, _listening: listening }
}

fn press(cx: &mut TestAppContext, o: &Opened, keys: &str) {
    cx.simulate_keystrokes(o.handle, keys);
    settle(cx, o.handle);
}

/// The words are typed a letter at a time, as a hand does.
fn type_words(cx: &mut TestAppContext, o: &Opened, words: &str) {
    let keys: Vec<String> = words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, o, &keys.join(" "));
}

fn palette_says(cx: &mut TestAppContext, o: &Opened) -> String {
    cx.update(|cx| o.view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_else(|| "no palette".to_string())
}

#[gpui_kit::test]
fn the_name_of_a_row_finds_it_and_return_hands_the_page_and_the_row_on(cx: &mut TestAppContext) {
    let o = open(cx);
    press(cx, &o, "cmd-p");
    let rest = palette_says(cx, &o);
    // MENDED to the new fact: the row that this walks is `Scrollback lines`, no switch's row (the row it walked, `Terminal anchoring`, is no longer drawn). It was `Ligatures`, which is the row of the switch
    // `font-ligatures` (`rows_of_switches.tsv`) and so has its command for the one line, as `a_switch_has_one_line_and_the_other_rows_have_their_doors_in_the_list_of_set` says of a switch.
    assert!(!rest.contains("Scrollback lines"), "nothing typed lists no row of the settings: {rest}");
    type_words(cx, &o, "scrollback lines");
    let said = palette_says(cx, &o);
    assert!(said.contains("> Scrollback lines"), "the row is the one the keys are on: {said}");
    assert!(said.contains("[Terminal"), "and says the page it is on: {said}");
    assert!(!said.contains("narrowed"), "no prefix narrowed it: {said}");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [(Page::Terminal, "Scrollback lines", None)]);
    assert!(cx.update(|cx| o.view.read(cx).palette.is_none()), "the list is gone");
}

#[gpui_kit::test]
fn a_row_behind_a_fold_hands_the_fold_on_with_it(cx: &mut TestAppContext) {
    let o = open(cx);
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "set history file");
    let said = palette_says(cx, &o);
    assert!(said.contains("narrowed: Settings") && said.contains("> History file"), "{said}");
    press(cx, &o, "enter");
    // MENDED to the fact the split of the Terminal folds made: the fold of this row is named `terminal-history`, not `terminal`.
    assert_eq!(*o.heard.borrow(), [(Page::Terminal, "History file", Some("terminal-history"))]);
}

#[gpui_kit::test]
fn a_switch_has_one_line_and_the_other_rows_have_their_doors_in_the_list_of_set(cx: &mut TestAppContext) {
    let o = open(cx);
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "set visual bell");
    let said = palette_says(cx, &o);
    let mentions: Vec<&str> = said.lines().skip(1).filter(|line| line.to_lowercase().contains("visual bell")).collect();
    assert!(mentions.len() == 1 && mentions[0].trim_start().starts_with('>'), "the switch is the one line for the row, and the keys are on it (a second line that only opened the page would be two lines for one thing): {said}");
    press(cx, &o, "escape");
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "set line height");
    assert!(palette_says(cx, &o).contains("> Line height"));
}

#[gpui_kit::test]
fn the_palette_lists_a_door_for_each_row_of_the_table_that_has_no_command_once(cx: &mut TestAppContext) {
    let o = open(cx);
    let entries = cx.update(|cx| o.view.read(cx).palette_entries(cx));
    let doors: Vec<&Entry> = entries.iter().filter(|entry| matches!(entry.choice, Choice::SettingRow { .. })).collect();
    // The count is of the doors for this window's config (`listed_for`) and not of every door of the table: a row that the page leaves out for this window's settings has no door.
    let for_this_window = cx.update(|cx| rows::listed_for(&o.view.read(cx).config).len());
    assert_eq!(doors.len(), for_this_window, "a line for each row that no switch and no command is the door to, and that the page draws for this window");
    assert!(doors.len() > 150, "{} doors", doors.len());
    let mut keys: Vec<String> = doors.iter().filter_map(|entry| entry.choice.key()).collect();
    let all = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), all, "no two doors are the same row");
}

/// His A1163d (`settings_dups`, rule 8: the test of his A1144d, which said the door to `Bar when the list is away` came with the tabs in a list at the side, is mended to the new fact): the row is gone, so a window of
/// either layout has no door to it; the key is now the row `Toolbar` (`chrome`), and the palette's three lines for it (`Command::ToolbarOnHover` and its two neighbours, `toolbar_commands_tests`) are the other door.
#[gpui_kit::test]
fn there_is_no_door_to_the_bar_when_the_list_is_away_with_the_tabs_at_the_side_or_along_the_top(cx: &mut TestAppContext) {
    let o = open(cx);
    let has_the_door = |cx: &mut TestAppContext, tabs: TabsLayout| {
        cx.update(|cx| {
            o.view.update(cx, |ws, _| {
                ws.config.tabs = tabs;
                ws.setting_doors().iter().any(|entry| matches!(entry.choice, Choice::SettingRow { page: Page::Appearance, title: "Bar when the list is away", .. }))
            })
        })
    };
    assert!(!has_the_door(cx, TabsLayout::Horizontal), "no door to a row that the page does not draw");
    assert!(!has_the_door(cx, TabsLayout::Vertical), "and none with the tabs in a list at the side: the row is gone, the list put away is the one row `Tab list`");
}
