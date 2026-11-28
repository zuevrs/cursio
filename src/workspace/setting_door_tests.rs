//! The doors of the palette to the rows of the settings pages (b3180), through the real keys of the one search: the name of a row finds it, nothing typed lists none, `set ` lists them
//! with the switches, a row that a switch is the door to has no second line, and Return hands the window's own event on (`WorkspaceEvent::SettingRow`), with the page, the row and the
//! fold it sits behind. What the shell and the settings window do with the event is walked by `settings_ui/window_tests/setting_doors.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use crate::palette::{Choice, Entry};
use crate::settings_ui::{Page, rows};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Subscription, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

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
    // MENDED to the new fact: the row that this walks is `Terminal anchoring`, no switch's row. It was `Ligatures`, which is the row of the switch `font-ligatures` (`rows_of_switches.tsv`)
    // and so has its command for the one line, as `a_switch_has_one_line_and_the_other_rows_have_their_doors_in_the_list_of_set` says of a switch.
    assert!(!rest.contains("Terminal anchoring"), "nothing typed lists no row of the settings: {rest}");
    type_words(cx, &o, "terminal anchoring");
    let said = palette_says(cx, &o);
    assert!(said.contains("> Terminal anchoring"), "the row is the one the keys are on: {said}");
    assert!(said.contains("[Terminal"), "and says the page it is on: {said}");
    assert!(!said.contains("narrowed"), "no prefix narrowed it: {said}");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [(Page::Terminal, "Terminal anchoring", None)]);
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
    assert_eq!(*o.heard.borrow(), [(Page::Terminal, "History file", Some("terminal"))]);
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
    // MENDED to the new fact (his A1144d, rule 8): a window whose tabs are along the top, as the window of a test is, has no door to `Bar when the list is away` (the page draws no such row there), so the
    // count is of the doors for this window's config (`listed_for`) and not of every door of the table; the test after this one says which door goes, and when it comes back.
    let for_this_window = cx.update(|cx| rows::listed_for(&o.view.read(cx).config).len());
    assert_eq!(doors.len(), for_this_window, "a line for each row that no switch and no command is the door to, and that the page draws for this window");
    assert!(doors.len() > 150, "{} doors", doors.len());
    let mut keys: Vec<String> = doors.iter().filter_map(|entry| entry.choice.key()).collect();
    let all = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), all, "no two doors are the same row");
}

/// His A1144d (`pack_top_bar_like_rex_1127`): `Bar when the list is away` is a row only while the tabs are in a list at the side, so a window with the tabs along the top has no door to it (a row typed
/// by its name must never take Settings to a row that is not there), and the door is there again with the list at the side.
#[gpui_kit::test]
fn the_door_to_the_bar_when_the_list_is_away_is_there_only_while_the_tabs_are_in_a_list_at_the_side(cx: &mut TestAppContext) {
    let o = open(cx);
    let has_the_door = |cx: &mut TestAppContext, tabs: TabsLayout| {
        cx.update(|cx| {
            o.view.update(cx, |ws, _| {
                ws.config.tabs = tabs;
                ws.setting_doors().iter().any(|entry| matches!(entry.choice, Choice::SettingRow { page: Page::Appearance, title: "Bar when the list is away", .. }))
            })
        })
    };
    assert!(!has_the_door(cx, TabsLayout::Horizontal), "no door to a row that the page does not draw with the tabs along the top");
    assert!(has_the_door(cx, TabsLayout::Vertical), "and its door with the tabs in a list at the side");
}
