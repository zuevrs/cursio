//! The switches of the Terminal and Notifications pages as palette commands, through the real keys of the one search (`build106`, t3): `set` and
//! the words of a switch find `Enable X` or `Disable X` by the state it is in, Return sets it to what the row said (it sets and never flips, so a
//! row that another window made out of date writes the same word again), and a switch that hangs under another that is off says so and writes
//! nothing. What the window does with the pick, and the page that is open, are the shell's and the settings' own and are walked by
//! `scripts/notify_grid_gui.sh`; here the window is heard at the moment it hands the pick on (`WorkspaceEvent::Setting`).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::grid::{State as Told, Way};
use gpui_kit::{AnyWindowHandle, Subscription, TestAppContext};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use crate::testkit::steps::settle;

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
    /// The picks that the window handed on to the shell.
    heard: Rc<RefCell<Vec<Pick>>>,
    _listening: Subscription,
}

/// A window of one tab with the app's keys, over the settings that `config` says, which says what it is asked to set.
fn open(cx: &mut TestAppContext, config: &str) -> Opened {
    let config = Config::parse(config).expect("a config");
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config = config;
        tab_of(&mut ws, &[1], "tab", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let told = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                told.borrow_mut().push(pick.clone());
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

/// What the open palette says it lists, as a script reads it.
fn palette_says(cx: &mut TestAppContext, o: &Opened) -> String {
    cx.update(|cx| o.view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_else(|| "no palette".to_string())
}

fn list_is_open(cx: &mut TestAppContext, o: &Opened) -> bool {
    cx.update(|cx| o.view.read(cx).palette.is_some())
}

/// The line the window says for a moment, when it has one.
fn window_says(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    cx.update(|cx| o.view.read(cx).notices.shown().map(|notice| notice.text.clone()))
}

#[gpui_kit::test]
fn set_and_the_words_of_a_switch_light_its_row_and_return_sets_it_to_what_the_row_says(cx: &mut TestAppContext) {
    let o = open(cx, "");
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "set visual bell");
    let said = palette_says(cx, &o);
    assert!(said.contains("narrowed: Settings"), "{said}");
    // Mended to the new fact: the switch is named as its row is (`Bell flash`), and the old name still finds it.
    assert!(said.contains("> Disable bell flash"), "the bell flash is on, so the row that is lit takes it off: {said}");
    // Mended to the new fact: the visual bell stands beside the bell on the Notifications page, and the palette says the page that a row is on.
    assert!(said.contains("[Notifications]"), "and says the page it is on: {said}");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::VisualBell(false)], "the pick that the page's own switch makes");
    assert!(!list_is_open(cx, &o), "the list is gone");
}

#[gpui_kit::test]
fn a_switch_that_is_off_says_enable_and_a_cell_of_the_grid_is_found_by_its_state_and_its_way(cx: &mut TestAppContext) {
    let o = open(cx, "[terminal]\nvisual_bell = false\n");
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "set visual bell");
    assert!(palette_says(cx, &o).contains("> Enable bell flash"));
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::VisualBell(true)]);
    o.heard.borrow_mut().clear();
    // The sound of an agent that finished is off at first.
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "set done sound");
    // MENDED to the new fact (the pages have a line for each setting, and the line that picks the sound is named `Done sound`): the words are that line's own name, so its door stands first and the switch
    // of the grid's cell is the row under it.
    let said = palette_says(cx, &o);
    assert!(said.contains("> Done sound") && said.contains("  Enable done sound"), "{said}");
    assert!(said.contains("[Notifications]"), "{said}");
    press(cx, &o, "down");
    assert!(palette_says(cx, &o).contains("> Enable done sound"), "{}", palette_says(cx, &o));
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::NotifyCell(Told::Done, Way::Sound, true)]);
}

#[gpui_kit::test]
fn a_row_that_another_window_made_out_of_date_sets_what_it_said_and_never_flips_what_is_already_so(cx: &mut TestAppContext) {
    let o = open(cx, "");
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "set visual bell");
    assert!(palette_says(cx, &o).contains("> Disable bell flash"));
    // The other window takes the visual bell off while this list is open.
    let off = Config::parse("[terminal]\nvisual_bell = false\n").unwrap();
    cx.update(|cx| o.view.update(cx, |ws, cx| ws.apply_config(&off, cx)));
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::VisualBell(false)], "the row said Disable: it sets it off again, it does not turn it on");
}

#[gpui_kit::test]
fn a_switch_under_banners_says_so_and_writes_nothing_while_banners_are_off(cx: &mut TestAppContext) {
    let o = open(cx, "[notifications]\nenabled = false\n");
    press(cx, &o, "cmd-p");
    // Mended to the new fact: the switch is named as its row is (`Bell banner`).
    type_words(cx, &o, "set bell banner");
    let said = palette_says(cx, &o);
    assert!(said.contains("> Disable bell banner"), "{said}");
    assert!(said.contains("[Banners are off, so a press changes nothing]"), "{said}");
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "nothing was handed on to be written: {:?}", o.heard.borrow());
    assert_eq!(window_says(cx, &o).as_deref(), Some("Banners are off: nothing was changed"));
}

#[gpui_kit::test]
fn the_palette_lists_a_command_for_each_switch_once_with_a_title_of_its_own_and_none_that_says_toggle(cx: &mut TestAppContext) {
    let o = open(cx, "");
    let entries = cx.update(|cx| o.view.read(cx).palette_entries(cx));
    let rows: Vec<&Entry> = entries.iter().filter(|entry| matches!(entry.choice, Choice::Setting { .. })).collect();
    let facts = crate::settings_ui::switches::facts(&Config::default());
    assert_eq!(rows.len(), facts.len(), "a row for each switch the table makes a command of");
    // The titles that our own code gives: the commands and the switches. A project, a session or a computer is named by the person's own folders and
    // conversations (two folders may both be called `cursio`, as they are on a developer's Mac), which no code decides and which a test must not read.
    let ours: Vec<&Entry> = entries.iter().filter(|entry| matches!(entry.choice, Choice::Command(_) | Choice::Setting { .. })).collect();
    let titles: Vec<&str> = ours.iter().map(|entry| entry.title.as_str()).collect();
    let unique: HashSet<&&str> = titles.iter().collect();
    let mut seen = HashSet::new();
    let repeated: Vec<&str> = titles.iter().copied().filter(|title| !seen.insert(*title)).collect();
    assert_eq!(unique.len(), titles.len(), "no two commands of the palette have one title: a switch's words never repeat another command's; repeated: {repeated:?}");
    for row in rows {
        assert!(row.title.starts_with("Enable ") || row.title.starts_with("Disable "), "{}", row.title);
    }
}

#[gpui_kit::test]
fn nothing_typed_lists_none_of_the_switches_and_the_words_of_one_find_it_among_the_commands(cx: &mut TestAppContext) {
    let o = open(cx, "");
    press(cx, &o, "cmd-p");
    let rest = palette_says(cx, &o);
    assert!(!rest.contains("Enable ") && !rest.contains("Disable "), "at rest the commands are the ones a person knows: {rest}");
    type_words(cx, &o, "visual bell");
    let found = palette_says(cx, &o);
    assert!(found.contains("== Commands") && found.contains("Disable bell flash"), "any command is found by its words: {found}");
    assert!(!found.contains("narrowed"), "and no prefix narrowed it: {found}");
}
