//! Key modes through a real window (k2 of `build184`). The window and the pane are those of `prefix_tests`: the app's own keys bound as the app binds them
//! (`bind_keys_with`, which puts the one interceptor and the two actions of the modes on), a pane that is told every key that reaches the program in it,
//! and a workspace that is told every command that ran. A mode is turned on by its key, as a person does it.
//!
//! The claim is the user's: while a mode is on its keys run their commands and the program in the pane hears none of them; a key that is none of the
//! mode's goes on as if no mode were on; Escape, the entry `key-mode-leave` and the chip all end it and Escape is not typed; and the keys of a mode are
//! not heard where an agent is typed to, unless the mode says so, nor in a field or a sheet.

use super::prefix_tests::{keys_with, open};
use super::*;
use crate::keymap::listen;
use gpui_kit::TestAppContext;

const PANES: &str = "[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\nn = \"new-tab\"\nz = \"zoom-pane\"\n";
const LOUD: &str = "[[key_mode]]\nname = \"loud\"\ntakes_input = true\n[key_mode.keys]\nh = \"focus-pane-left\"\n";
const ONCE: &str = "[[key_mode]]\nname = \"once\"\nuntil = \"new-tab\"\n[key_mode.keys]\nh = \"focus-pane-left\"\nn = \"new-tab\"\n";

/// The keys of a file that defines the modes of `text` (the TOML of `[[key_mode]]`) and has the entries `rows` in `[keys]`.
fn modal(rows: &[(&str, &[&str])], text: &str) -> config::KeysConfig {
    let table: toml::Table = toml::from_str(text).expect("a file that is TOML");
    config::KeysConfig { modes: config::key_modes::KeyModes::read(table.get("key_mode")), ..keys_with(None, rows) }
}

/// `panes` on `ctrl-g`, and a key to leave on `ctrl-h`.
fn panes() -> config::KeysConfig {
    modal(&[("key-mode:panes", &["ctrl-g"]), ("key-mode-leave", &["ctrl-h"])], PANES)
}

fn on(handle: gpui_kit::AnyWindowHandle) -> Option<String> {
    listen::active_mode(handle)
}

#[gpui_kit::test]
fn a_mode_turned_on_by_its_key_hears_its_keys_and_the_program_hears_none_of_them(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &panes(), "Terminal");
    one.press(cx, "h");
    assert_eq!(one.program(), ["h"], "no mode is on: the key is the program's");
    assert_eq!(on(one.handle), None);
    one.press(cx, "ctrl-g");
    assert_eq!(on(one.handle).as_deref(), Some("panes"));
    assert_eq!(one.program(), ["h"], "the key that turns the mode on is not typed");
    one.press(cx, "h n z");
    assert_eq!(one.ran(), ["focus left", "new tab", "zoom pane"]);
    assert_eq!(one.program(), ["h"], "the keys of the mode are not typed");
    one.press(cx, "x");
    assert_eq!(one.program(), ["h", "x"], "a key that is none of the mode's goes on");
    assert_eq!(on(one.handle).as_deref(), Some("panes"), "and does not end the mode");
}

#[gpui_kit::test]
fn escape_leaves_the_mode_and_is_not_typed_and_the_next_escape_is_the_programs(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &panes(), "Terminal");
    one.press(cx, "ctrl-g escape");
    assert_eq!(on(one.handle), None);
    assert!(one.program().is_empty() && one.ran().is_empty(), "{:?} {:?}", one.program(), one.ran());
    one.press(cx, "escape h");
    assert_eq!(one.program(), ["escape", "h"], "no mode: what the base table and the program do is what they did");
    assert!(one.ran().is_empty());
}

#[gpui_kit::test]
fn the_entry_that_leaves_and_the_chip_leave_the_mode_too(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &panes(), "Terminal");
    one.press(cx, "ctrl-g");
    one.press(cx, "ctrl-h");
    assert_eq!(on(one.handle), None, "key-mode-leave");
    assert!(one.program().is_empty(), "{:?}", one.program());
    one.press(cx, "ctrl-g");
    assert_eq!(on(one.handle).as_deref(), Some("panes"));
    // What a press on the chip of the bar does.
    assert!(cx.update(listen::leave_mode));
    assert_eq!(on(one.handle), None);
    one.press(cx, "h");
    assert_eq!(one.program(), ["h"]);
    assert!(!cx.update(listen::leave_mode), "nothing was on");
}

#[gpui_kit::test]
fn a_mode_does_not_take_the_keys_of_an_agent_that_is_typed_to_unless_it_says_so(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let both = modal(&[("key-mode:panes", &["ctrl-g"]), ("key-mode:loud", &["ctrl-j"])], &format!("{PANES}{LOUD}"));
    for context in ["Terminal Raw", "Composer"] {
        let one = open(cx, &both, context);
        one.press(cx, "ctrl-g h");
        assert_eq!(on(one.handle).as_deref(), Some("panes"), "{context}: it can be turned on");
        assert!(one.ran().is_empty(), "{context}: an agent is typed to here: {:?}", one.ran());
        assert_eq!(one.program(), ["h"], "{context}: the key is the agent's");
        one.press(cx, "escape");
        assert_eq!(one.program(), ["h", "escape"], "{context}: and so is Escape: the chip is the way out here");
        assert_eq!(on(one.handle).as_deref(), Some("panes"));
        one.press(cx, "ctrl-j h");
        assert_eq!(on(one.handle).as_deref(), Some("loud"));
        assert_eq!(one.ran(), ["focus left"], "{context}: a mode that takes input hears it");
        assert_eq!(one.program(), ["h", "escape"], "{context}: and the agent does not get the key");
    }
    // A shell at its prompt is not an agent: the same keys are the mode's there.
    let one = open(cx, &both, "Terminal");
    one.press(cx, "ctrl-g h");
    assert_eq!(one.ran(), ["focus left"]);
    assert!(one.program().is_empty(), "{:?}", one.program());
}

#[gpui_kit::test]
fn a_mode_is_never_heard_in_a_field_or_a_sheet(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let loud = modal(&[("key-mode:loud", &["ctrl-j"])], LOUD);
    for context in ["Palette", "Input", "Ask", "Settings"] {
        let one = open(cx, &loud, context);
        one.press(cx, "ctrl-j h escape");
        assert!(one.ran().is_empty(), "{context}: {:?}", one.ran());
        assert_eq!(one.program(), ["h", "escape"], "{context}: what is typed there is typed, also by a mode that takes input");
    }
}

#[gpui_kit::test]
fn a_mode_that_ends_after_a_command_ends_when_a_key_of_it_has_run_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &modal(&[("key-mode:once", &["ctrl-j"])], ONCE), "Terminal");
    one.press(cx, "ctrl-j h");
    assert_eq!(on(one.handle).as_deref(), Some("once"));
    one.press(cx, "n");
    assert_eq!(one.ran(), ["focus left", "new tab"]);
    assert_eq!(on(one.handle), None, "the command ran and the mode is over");
    one.press(cx, "h");
    assert_eq!(one.program(), ["h"]);
}

#[gpui_kit::test]
fn a_file_that_no_longer_has_the_mode_ends_it_and_the_keys_are_the_base_tables_again(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &panes(), "Terminal");
    one.press(cx, "ctrl-g");
    assert_eq!(on(one.handle).as_deref(), Some("panes"));
    // The keys bound again as `rebind_keys` does it: what Cursio bound is taken out first, so the key of the mode has no command any more.
    cx.update(|cx| {
        cx.clear_key_bindings();
        bind_keys_with(cx, &keys_with(None, &[]));
    });
    assert_eq!(on(one.handle), None, "the mode is not in the file any more");
    one.press(cx, "h ctrl-g");
    assert_eq!(one.program(), ["h", "ctrl-g"]);
    assert!(one.ran().is_empty());
}

#[gpui_kit::test]
fn a_sequence_and_a_mode_stand_together_and_a_mode_hears_first(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let keys = modal(&[("key-mode:panes", &["ctrl-g"]), ("split-right", &["ctrl-a>r"])], PANES);
    let one = open(cx, &keys, "Terminal");
    one.press(cx, "ctrl-a r");
    assert_eq!(one.ran(), ["split right"], "the sequence works with no mode on");
    one.press(cx, "ctrl-g n");
    assert_eq!(one.ran(), ["split right", "new tab"]);
    one.press(cx, "ctrl-a r");
    assert_eq!(one.ran(), ["split right", "new tab", "split right"], "and while a mode is on: a key that is none of the mode's goes on to it");
    assert!(one.program().is_empty(), "{:?}", one.program());
    // The second chord of a sequence that has begun is the sequence's, also when it is a key of the mode.
    let keys = modal(&[("key-mode:panes", &["ctrl-g"]), ("split-right", &["ctrl-a>n"])], PANES);
    let two = open(cx, &keys, "Terminal");
    two.press(cx, "ctrl-g ctrl-a n");
    assert_eq!(two.ran(), ["split right"], "the wait had begun: `n` was the second chord");
    two.press(cx, "n");
    assert_eq!(two.ran(), ["split right", "new tab"], "and with no wait on it is the mode's again");
    assert!(two.program().is_empty(), "{:?}", two.program());
}

#[gpui_kit::test]
fn the_keys_bound_again_do_not_turn_a_mode_on_twice_or_run_its_keys_twice(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &panes(), "Terminal");
    cx.update(|cx| {
        bind_keys_with(cx, &panes());
        bind_keys_with(cx, &panes());
    });
    one.press(cx, "ctrl-g h");
    assert_eq!(one.ran(), ["focus left"], "one interceptor and one answer for each action, however often the keys were bound");
}

#[gpui_kit::test]
fn what_a_mode_that_is_on_would_do_with_a_key_is_asked_without_doing_it_and_only_where_the_mode_hears(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &panes(), "Terminal");
    let ask = |cx: &mut TestAppContext, keys: &str| {
        let press = crate::testkit::keys::parse(keys).expect("a key");
        cx.update_window(one.handle, |_, window, _| listen::mode_would(one.handle, &press, &window.context_stack())).expect("the window is open")
    };
    assert_eq!(ask(cx, "h"), None, "no mode is on: no key is a mode's");
    one.press(cx, "ctrl-g");
    let (name, does) = ask(cx, "h").expect("`h` is a key of the mode that is on");
    assert_eq!(name, "panes");
    assert!(!does.is_empty(), "the key's command is said in words");
    assert_eq!(ask(cx, "x"), None, "a key that is none of the mode's goes on as if no mode were on");
    assert!(one.ran().is_empty() && one.program().is_empty(), "nothing ran and nothing was typed for the asking: {:?} {:?}", one.ran(), one.program());
    assert_eq!(on(one.handle).as_deref(), Some("panes"), "and the mode is as it was");
    one.press(cx, "h");
    assert_eq!(one.ran(), ["focus left"], "the key that was asked about does what the answer said, when it is pressed");
}

#[gpui_kit::test]
fn a_mode_is_not_asked_for_where_it_does_not_hear_its_keys(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    // Where an agent is typed to a mode's keys are not heard unless it says so, and the question says the same.
    let typed_to = open(cx, &panes(), "Composer");
    typed_to.press(cx, "ctrl-g");
    assert_eq!(on(typed_to.handle).as_deref(), Some("panes"));
    let press = crate::testkit::keys::parse("h").expect("a key");
    let asked = cx.update_window(typed_to.handle, |_, window, _| listen::mode_would(typed_to.handle, &press, &window.context_stack())).expect("the window is open");
    assert_eq!(asked, None, "the field of a Thread is the agent's: the mode does not hear it");
    typed_to.press(cx, "h");
    assert!(typed_to.ran().is_empty(), "and the press is not the mode's: {:?}", typed_to.ran());
}
