//! The window's own keys on each of nine keyboard layouts, through the keymap itself (k1 of `build83_keys_layer`; the digits of b314 are the first of
//! the chords it covers). The layouts are the fixtures of `keymap/layout_fixtures_tests.rs`; what a press arrives as is the model's `delivered`
//! (GPUI's own rule for naming a key); and what the press does is what GPUI's keymap says for it in the context the binding is in.
//!
//! The claim is the user's: on that keyboard there is a key to press for every command of the window. So each test takes EVERY command binding that
//! `bind_keys` made (not the palette's quiet keys and not the unbinding of a library key, which are no commands), lets the layout's twins be bound,
//! tries every key of the main block with the chord's own modifiers and with Shift added, and asks that at least one press runs that very action in
//! that very context. A real window then gets the keystrokes that a US, a French, a German and a Turkish keyboard make, to see that they reach an
//! action that is listening (`real_window_*`).

use super::layout_keys::install;
use super::*;
use crate::keymap::chord::{Chord, Mods};
use crate::keymap::layout::{Layout, POSITIONS};
use crate::keymap::layout_fixtures_tests::nine;
use gpui_kit::{Action, KeyContext, Keystroke, Modifiers, TestAppContext};

/// The keymap of a fresh app with the component library's keys and then the window's own; how many are the library's.
pub(super) fn bound(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let library = cx.key_bindings().borrow().bindings().count();
        bind_keys(cx);
        library
    })
}

pub(super) fn held(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| cx.key_bindings().borrow().bindings().count())
}

pub(super) fn layout(who: &str) -> Layout {
    nine().into_iter().find(|(name, _)| *name == who).unwrap_or_else(|| panic!("no layout {who}")).1
}

/// The keystroke GPUI is given for a press of the key at `position` holding `mods`, on `layout`.
pub(super) fn keystroke_of(layout: &Layout, position: usize, mods: Mods) -> Keystroke {
    let arrived = layout.delivered(position, mods);
    Keystroke {
        modifiers: Modifiers { control: arrived.mods.ctrl, alt: arrived.mods.alt, shift: arrived.mods.shift, platform: arrived.mods.cmd, function: false },
        key: arrived.key,
        key_char: None,
    }
}

/// The contexts that a binding's own context stands in, from the root of the window to the focused element.
pub(super) fn stack_of(context: &str) -> Vec<KeyContext> {
    let names: Vec<&str> = match context {
        "" => vec!["Workspace"],
        "Workspace" => vec!["Workspace"],
        "Terminal" | "Chat" | "Palette" => vec!["Workspace", context],
        other if other == crate::chat_ui::BAR_CONTEXT => vec!["Workspace", "Chat", other],
        other => other.split(" > ").collect(),
    };
    names
        .into_iter()
        .map(|name| {
            let mut one = KeyContext::default();
            one.add(name.to_string());
            one
        })
        .collect()
}

/// What the keymap runs for this keystroke in this context: the action of the binding that wins.
pub(super) fn runs(cx: &mut TestAppContext, press: &Keystroke, context: &str) -> Option<Box<dyn Action>> {
    cx.update(|cx| {
        let keymap = cx.key_bindings();
        let (found, _) = keymap.borrow().bindings_for_input(std::slice::from_ref(press), &stack_of(context));
        found.first().map(|binding| binding.action().boxed_clone())
    })
}

/// Every command binding of the window as `(chord, action, context)`; the keys that are no command (the palette's quiet ones, the unbinding of a library key) are left out.
pub(super) fn commands(cx: &mut TestAppContext, library: usize) -> Vec<(Chord, Box<dyn Action>, String)> {
    cx.update(|cx| {
        let all: Vec<_> = cx.key_bindings().borrow().bindings().cloned().collect();
        all.iter()
            .skip(library)
            .filter(|binding| !binding.action().as_any().is::<gpui_kit::NoAction>() && !binding.action().as_any().is::<gpui_kit::Unbind>())
            .filter_map(|binding| {
                let [stroke] = binding.keystrokes() else { return None };
                let chord = Chord::parse(&stroke.inner().unparse(crate::testkit::keys::MAC))?;
                Some((chord, binding.action().boxed_clone(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default()))
            })
            .collect()
    })
}

/// Whether some press on this layout runs `action` in `context`: any key of the main block, with the chord's modifiers or with Shift added.
pub(super) fn some_press_runs(cx: &mut TestAppContext, layout: &Layout, chord: &Chord, action: &dyn Action, context: &str) -> bool {
    // A key with a name (an arrow, Tab, Return, F10) is the same key on every layout, and arrives as it is.
    if !chord.is_char_key() {
        let press = crate::testkit::keys::parse(&chord.unparse()).expect("a chord that GPUI reads");
        return runs(cx, &press, context).is_some_and(|found| found.partial_eq(action));
    }
    let mut tries = vec![chord.mods];
    if !chord.mods.shift {
        tries.push(chord.mods.with_shift(true));
    }
    for mods in tries {
        for position in 0..POSITIONS.len() {
            let press = keystroke_of(layout, position, mods);
            if runs(cx, &press, context).is_some_and(|found| found.partial_eq(action)) {
                return true;
            }
        }
    }
    false
}

/// The commands that have no key on a layout, as `every_command_has_a_key_on` words them: none, but two on a Turkish Q keyboard, one on a German one and one on a French AZERTY one
/// (the second of the Turkish Q and the German one are the note below). The key of the comma arrives on a Turkish Q keyboard as `cmd-;` under Command and Shift, which was the twin of `cmd-shift-\` (Show the Board); Ask on the side was given `cmd-;` as it is
/// written after the audit, and a twin never takes a chord that another binding of the context has (`keymap/layout_tests.rs`, `TAKEN`). Show the Board
/// is still in the menu and in the palette. The apostrophe is the key of the 4 on the French one, so the twin of `cmd-shift-'` (Show the pictures of this Thread) is `cmd-4`, which Go to tab 4 has,
/// and the pictures are still in the menu and in the palette. The list is exact: a row that is no longer true fails the test, as a new one does.
/// Mended to the new fact (b3537): Open diagnostics (`cmd-shift-,`) is the same case on a Turkish Q and on a German keyboard, where the comma with Shift arrives as `cmd-;`
/// as well; it keeps its key in the Settings' own context, where nothing else has `cmd-;`, and the palette's row runs it everywhere.
fn stranded_on(who: &str) -> Vec<&'static str> {
    match who {
        "French AZERTY" => vec![r#"cmd-shift-' -> cursio::OpenGallery in "Workspace""#],
        "Turkish Q" => vec![r#"cmd-shift-\ -> cursio::ShowAllTabs in "Workspace""#, r#"cmd-shift-, -> cursio::OpenDiagnostics in "Workspace""#],
        "German QWERTZ" => vec![r#"cmd-shift-, -> cursio::OpenDiagnostics in "Workspace""#],
        _ => Vec::new(),
    }
}

/// The check of one layout: with its twins bound, every command of the window has a press that runs it where it is bound.
fn every_command_has_a_key_on(who: &str, cx: &mut TestAppContext) {
    let library = bound(cx);
    let layout = layout(who);
    cx.update(|cx| install(cx, library, Some(&layout)));
    let mut stranded = Vec::new();
    for (chord, action, context) in commands(cx, library) {
        if !some_press_runs(cx, &layout, &chord, action.as_ref(), &context) {
            stranded.push(format!("{} -> {} in {context:?}", chord.unparse(), action.name()));
        }
    }
    assert_eq!(stranded, stranded_on(who), "{who}: no key runs these");
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_us_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("US", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_french_azerty_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("French AZERTY", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_turkish_q_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Turkish Q", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_russian_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Russian", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_german_qwertz_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("German QWERTZ", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_dvorak_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Dvorak", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_colemak_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Colemak", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_greek_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Greek", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_hebrew_keyboard(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Hebrew", cx);
}

#[gpui_kit::test]
fn without_the_twins_the_signs_with_shift_and_the_moved_brackets_have_no_key_on_some_layouts(cx: &mut TestAppContext) {
    // What was true before k1, kept as a pin that the check above can fail: with no twin bound the keymap has no key for `cmd-shift-]` on any layout (a
    // press with Shift arrives as the sign it types) and none for `cmd-[` on a French, a German or a Turkish keyboard (the key types another sign under
    // Command); the other layouts do have a key for `cmd-[`.
    let library = bound(cx);
    for who in ["US", "French AZERTY", "German QWERTZ", "Turkish Q", "Russian", "Dvorak", "Colemak", "Greek", "Hebrew"] {
        let layout = layout(who);
        let mut lacking: Vec<String> = Vec::new();
        for (chord, action, context) in commands(cx, library) {
            if chord.is_command_chord() && chord.is_char_key() && !some_press_runs(cx, &layout, &chord, action.as_ref(), &context) {
                lacking.push(chord.unparse());
            }
        }
        lacking.sort();
        lacking.dedup();
        assert!(lacking.contains(&"cmd-shift-]".to_string()), "{who}: {lacking:?}");
        let moved_brackets = lacking.contains(&"cmd-[".to_string());
        assert_eq!(moved_brackets, ["French AZERTY", "German QWERTZ", "Turkish Q"].contains(&who), "{who}: {lacking:?}");
    }
}

#[gpui_kit::test]
fn the_twins_are_marked_and_replaced_and_the_keymap_does_not_grow_with_each_change(cx: &mut TestAppContext) {
    let library = bound(cx);
    let base = held(cx);
    let (french, german) = (layout("French AZERTY"), layout("German QWERTZ"));
    cx.update(|cx| install(cx, library, Some(&french)));
    let with_french = held(cx);
    assert!(with_french > base, "the French keyboard has twins");
    // The person changes the keyboard: the old twins are gone and the new ones are in, and the keymap is not the two together.
    cx.update(|cx| install(cx, library, Some(&german)));
    let with_german = held(cx);
    assert_ne!(with_german, with_french);
    cx.update(|cx| install(cx, library, None));
    assert_eq!(held(cx), base, "a layout that cannot be read leaves the keymap as bind_keys made it");
    // And back, as often as it is asked.
    for _ in 0..3 {
        cx.update(|cx| install(cx, library, Some(&french)));
        assert_eq!(held(cx), with_french);
    }
}

#[gpui_kit::test]
fn the_palette_keeps_the_moved_keys_as_it_keeps_the_keys_themselves(cx: &mut TestAppContext) {
    let library = bound(cx);
    cx.update(|cx| install(cx, library, Some(&layout("French AZERTY"))));
    // `cmd-&` is `cmd-1` on the French keyboard: it selects the first tab in the window, and with the palette open it does nothing, as the digit does not.
    let press = Keystroke { modifiers: Modifiers::command(), key: "&".into(), key_char: None };
    let in_window = runs(cx, &press, "Workspace").expect("the moved key is bound");
    assert!(in_window.partial_eq(&SelectTab(0)));
    // The palette's quiet twin is bound too: a key that is bound to nothing wins, and the keymap then answers with no action at all.
    assert!(runs(cx, &press, "Palette").is_none(), "with the palette open the moved key does nothing, as the digit does not");
}

#[gpui_kit::test]
fn the_component_librarys_keys_get_no_twin_and_no_chord_is_taken_from_another_command(cx: &mut TestAppContext) {
    let library = bound(cx);
    let before: Vec<_> = cx.update(|cx| cx.key_bindings().borrow().bindings().take(library).map(|binding| format!("{binding:?}")).collect());
    for (who, layout) in nine() {
        cx.update(|cx| install(cx, library, Some(&layout)));
        let after: Vec<_> = cx.update(|cx| cx.key_bindings().borrow().bindings().take(library).map(|binding| format!("{binding:?}")).collect());
        assert_eq!(before, after, "{who}: the library's own keys are as they were");
    }
}

#[gpui_kit::test]
fn the_window_binds_nothing_more_where_the_platform_cannot_say_the_layout(cx: &mut TestAppContext) {
    // GPUI's test platform has no layout to read (`keymap::system::read` is none in a test, as a guess at this machine's keyboard would make the
    // tests depend on it): what `follow` binds is nothing, and the keymap is what `bind_keys` left. A layout change asks again through the same `install`.
    let library = bound(cx);
    let base = held(cx);
    cx.update(|cx| super::layout_keys::follow(cx, library));
    assert_eq!(held(cx), base);
}

/// What a window that hears the actions of some tab and pane commands is told, in words.
struct Probe {
    told: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    focus: gpui_kit::FocusHandle,
}

impl gpui_kit::Render for Probe {
    fn render(&mut self, _: &mut gpui_kit::Window, cx: &mut gpui_kit::Context<Self>) -> impl gpui_kit::IntoElement {
        use gpui_kit::{InteractiveElement as _, Styled as _, div};
        div()
            .key_context("Workspace")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this: &mut Probe, _: &NextTab, _, _| this.told.borrow_mut().push("next tab".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &PreviousTab, _, _| this.told.borrow_mut().push("previous tab".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &FocusNextPane, _, _| this.told.borrow_mut().push("next pane".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &FocusPreviousPane, _, _| this.told.borrow_mut().push("previous pane".into())))
            .on_action(cx.listener(|this: &mut Probe, select: &SelectTab, _, _| this.told.borrow_mut().push(format!("tab {}", select.0 + 1))))
            .on_action(cx.listener(|this: &mut Probe, _: &MoveTabLeft, _, _| this.told.borrow_mut().push("move tab left".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &ShowAllTabs, _, _| this.told.borrow_mut().push("show all tabs".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &AskOnTheSide, _, _| this.told.borrow_mut().push("ask on the side".into())))
    }
}

/// What the eight commands of `PRESSED` make a real window hear when a person presses, on this layout, the keys named by `(legend of the key on a US
/// keyboard, modifiers held)`, in the order of `PRESSED`. The window has the app's own keys and the twins of the layout bound; each press is the
/// keystroke that the layout makes of it (`Layout::delivered`) sent through GPUI's input path, and what the window's actions heard is read after each.
const PRESSED: [&str; 8] = ["next tab", "previous tab", "next pane", "previous pane", "tab 1", "tab 9", "move tab left", "show all tabs"];

fn real_window_hears(cx: &mut TestAppContext, who: &str, presses: [(&str, &str); 8]) -> Vec<String> {
    let _guard = crate::probe::lock_window();
    let library = bound(cx);
    let layout = layout(who);
    cx.update(|cx| install(cx, library, Some(&layout)));
    let told: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
    let log = told.clone();
    let (handle, _probe) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                Probe { told: log, focus }
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        let _ = window.draw(cx);
    })
    .expect("the window is open");
    let mut heard = Vec::new();
    for (legend, held_words) in presses {
        let at = POSITIONS.iter().position(|(_, one)| *one == legend).expect("a key of the main block");
        let mods = held_words.split('-').fold(Mods::NONE, |mods, word| match word {
            "cmd" => Mods { cmd: true, ..mods },
            "ctrl" => Mods { ctrl: true, ..mods },
            "alt" => Mods { alt: true, ..mods },
            "shift" => Mods { shift: true, ..mods },
            other => panic!("{other} is not a modifier"),
        });
        let arrived = keystroke_of(&layout, at, mods);
        cx.simulate_keystrokes(handle, &arrived.unparse(crate::testkit::keys::MAC));
        let mut now = told.borrow_mut();
        heard.push(now.pop().unwrap_or_else(|| format!("nothing for {}", arrived.unparse(crate::testkit::keys::MAC))));
        now.clear();
    }
    heard
}

#[gpui_kit::test]
fn real_window_a_us_keyboard_runs_the_tab_keys_with_shift_and_the_bracket_keys(cx: &mut TestAppContext) {
    let presses = [("]", "cmd-shift"), ("[", "cmd-shift"), ("]", "cmd"), ("[", "cmd"), ("1", "cmd"), ("9", "cmd"), (",", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "US", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_french_keyboard_runs_them_by_the_keys_that_stand_for_them(cx: &mut TestAppContext) {
    // The key of `$` (the place of `]`) with and without Shift, the key of `^` (the place of `[`), the keys of `&` and `ç` for the digits, and the key of
    // `?` for the comma. Before k1 only the digits had a key without Shift.
    let presses = [("]", "cmd-shift"), ("[", "cmd-shift"), ("]", "cmd"), ("[", "cmd"), ("1", "cmd"), ("9", "cmd"), ("m", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "French AZERTY", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_german_keyboard_runs_them_by_the_umlaut_keys(cx: &mut TestAppContext) {
    // `ä` and `ö` stand for `]` and `[`: Apple moves the two shortcuts there, as they cannot be typed under Command.
    let presses = [("'", "cmd-shift"), (";", "cmd-shift"), ("'", "cmd"), (";", "cmd"), ("1", "cmd"), ("9", "cmd"), (",", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "German QWERTZ", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_turkish_q_keyboard_runs_them_by_the_moved_keys(cx: &mut TestAppContext) {
    // `ü` and `ğ` are on the keys of `]` and `[`; the comma of this keyboard is on the key of the backslash.
    let presses = [("]", "cmd-shift"), ("[", "cmd-shift"), ("]", "cmd"), ("[", "cmd"), ("1", "cmd"), ("9", "cmd"), ("\\", "ctrl-shift"), ("\\", "cmd-shift")];
    // The last key arrives as `cmd-;`, which was the twin of Show the Board until Ask on the side was given that chord as it is written (`stranded_on`): the
    // window hears Ask on the side, and Show the Board has no key on this keyboard.
    let mut heard = PRESSED;
    heard[7] = "ask on the side";
    assert_eq!(real_window_hears(cx, "Turkish Q", presses), heard);
}

#[gpui_kit::test]
fn real_window_a_russian_keyboard_runs_them_by_the_keys_of_the_us_legend(cx: &mut TestAppContext) {
    // Under Command a Russian keyboard types Latin, the characters of the US legend, so the keys of the brackets and the comma are the US ones.
    let presses = [("]", "cmd-shift"), ("[", "cmd-shift"), ("]", "cmd"), ("[", "cmd"), ("1", "cmd"), ("9", "cmd"), (",", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "Russian", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_greek_keyboard_runs_them_by_the_keys_of_the_us_legend(cx: &mut TestAppContext) {
    let presses = [("]", "cmd-shift"), ("[", "cmd-shift"), ("]", "cmd"), ("[", "cmd"), ("1", "cmd"), ("9", "cmd"), (",", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "Greek", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_hebrew_keyboard_runs_them_by_the_keys_of_the_us_legend(cx: &mut TestAppContext) {
    let presses = [("]", "cmd-shift"), ("[", "cmd-shift"), ("]", "cmd"), ("[", "cmd"), ("1", "cmd"), ("9", "cmd"), (",", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "Hebrew", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_colemak_keyboard_keeps_the_signs_where_a_us_keyboard_has_them(cx: &mut TestAppContext) {
    let presses = [("]", "cmd-shift"), ("[", "cmd-shift"), ("]", "cmd"), ("[", "cmd"), ("1", "cmd"), ("9", "cmd"), (",", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "Colemak", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_dvorak_keyboard_runs_them_by_the_keys_that_type_the_signs(cx: &mut TestAppContext) {
    // On Dvorak the brackets are on the keys that a US keyboard labels `-` and `=`, and the comma is on the key labelled `w`.
    let presses = [("=", "cmd-shift"), ("-", "cmd-shift"), ("=", "cmd"), ("-", "cmd"), ("1", "cmd"), ("9", "cmd"), ("w", "ctrl-shift"), ("\\", "cmd-shift")];
    assert_eq!(real_window_hears(cx, "Dvorak", presses), PRESSED);
}
