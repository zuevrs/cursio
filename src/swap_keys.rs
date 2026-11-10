//! `[terminal] swap_ctrl_cmd`: for a PC keyboard on a Mac whose Ctrl and Command the system has swapped (Karabiner, or
//! Modifier Keys in System Settings) so that the key under the left little finger is the one the shortcuts use. With it on,
//! the swap is taken back inside Cursio: the key labelled Ctrl is Control to a program in a pane (Ctrl-C interrupts), and the
//! key labelled with the Windows flag is Command to the window's shortcuts, as on a PC keyboard on any other system.
//!
//! Tern has the same switch. It is read once, when Cursio starts (`set`, called with the file's word before the shortcuts
//! are put in the keymap), and not while it runs: the shortcuts of the window are rebuilt only then, and a pane that took the
//! change alone would read its keys one way while the window's shortcuts read them the other.
//!
//! Two places use it. What a pane is sent goes through `keystroke` (`TerminalView::key_down` and `key_up`). The shortcuts
//! of the window are the bindings that Cursio itself puts in the keymap, rebuilt once by `swap_bindings` with Control and
//! Command exchanged in each of them; the component library's own keys, which are the ones of a text field (⌘C and ⌘V
//! there), are left as the system delivers them, so that the key labelled Ctrl copies in a field as it does in every other
//! program of a PC keyboard.

use gpui_kit::{App, KeyBinding, Keystroke, Modifiers};
use std::sync::atomic::{AtomicBool, Ordering};

/// What the file said when Cursio started.
static ON: AtomicBool = AtomicBool::new(false);

/// Takes the file's word. Called once, before the shortcuts are bound.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Whether the keys are read as swapped back.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The modifiers as they are read with the swap taken back: Control for Command and Command for Control, and every other
/// one as it was. A chord that holds both is the same chord.
pub fn modifiers(held: Modifiers) -> Modifiers {
    Modifiers { control: held.platform, platform: held.control, ..held }
}

/// The keystroke as it is read with the swap taken back (`modifiers`): the key and the character it types stay.
pub fn keystroke(stroke: &Keystroke) -> Keystroke {
    Keystroke { modifiers: modifiers(stroke.modifiers), ..stroke.clone() }
}

/// One binding with Control and Command exchanged in each of its keystrokes, its action, its context and its input as they
/// were. Nothing when the keystroke cannot be read back, which keeps the binding as it was.
fn swapped(binding: &KeyBinding, cx: &App) -> Option<KeyBinding> {
    let os = cx.platform_info().os;
    let strokes: Vec<String> = binding
        .keystrokes()
        .iter()
        .map(|stroke| {
            let mut stroke = stroke.clone();
            stroke.set_modifiers(modifiers(*stroke.modifiers()));
            stroke.unparse(os)
        })
        .collect();
    KeyBinding::load(&strokes.join(" "), binding.action().boxed_clone(), binding.predicate(), false, binding.action_input(), cx).ok()
}

/// Exchanges Control and Command in the bindings of the keymap that came after the first `kept` of them (the library's, which
/// were there before Cursio's), in the same order, so that a later binding still wins over an earlier one. It is for the start
/// of the app, before the menus are built from the keymap.
pub fn swap_bindings(cx: &mut App, kept: usize) {
    let all: Vec<KeyBinding> = cx.key_bindings().borrow().bindings().cloned().collect();
    let rebuilt: Vec<KeyBinding> =
        all.iter().enumerate().map(|(at, binding)| if at < kept { None } else { swapped(binding, cx) }.unwrap_or_else(|| binding.clone())).collect();
    cx.clear_key_bindings();
    cx.bind_keys(rebuilt);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{self, Event};
    use alacritty_terminal::term::TermMode;

    fn parse(source: &str) -> Keystroke {
        crate::testkit::keys::parse(source).unwrap()
    }

    /// What a pane is sent for the keystroke, with the swap taken back or not.
    fn sent(source: &str, swapped_back: bool) -> Option<Vec<u8>> {
        let stroke = parse(source);
        let stroke = if swapped_back { keystroke(&stroke) } else { stroke };
        keys::encode_event(&stroke, TermMode::NONE, true, Event::Press)
    }

    #[test]
    fn control_and_command_change_places_and_nothing_else_does() {
        let (control, command) = (Modifiers::control(), Modifiers::command());
        assert_eq!(modifiers(control), command);
        assert_eq!(modifiers(command), control);
        assert_eq!(modifiers(Modifiers::none()), Modifiers::none());
        // The chord of both is itself.
        let both = Modifiers { control: true, platform: true, ..Modifiers::none() };
        assert_eq!(modifiers(both), both);
        // Shift, Option and Fn stay where they are.
        let busy = Modifiers { control: true, alt: true, shift: true, function: true, ..Modifiers::none() };
        assert_eq!(modifiers(busy), Modifiers { platform: true, alt: true, shift: true, function: true, ..Modifiers::none() });
        // Swapping twice is no swap.
        for held in [control, command, both, busy, Modifiers::none(), Modifiers::shift(), Modifiers::alt()] {
            assert_eq!(modifiers(modifiers(held)), held);
        }
    }

    #[test]
    fn a_keystroke_keeps_its_key_and_its_character_and_swaps_only_the_modifiers() {
        let stroke = Keystroke { modifiers: Modifiers { platform: true, shift: true, ..Modifiers::none() }, key: "t".into(), key_char: Some("T".into()) };
        let back = keystroke(&stroke);
        assert_eq!(back.modifiers, Modifiers { control: true, shift: true, ..Modifiers::none() });
        assert_eq!((back.key.as_str(), back.key_char.as_deref()), ("t", Some("T")));
        assert_eq!(keystroke(&back), stroke);
    }

    #[test]
    fn with_the_swap_the_key_the_system_calls_command_is_control_to_a_program() {
        // The key labelled Ctrl arrives as Command: with the swap taken back, Ctrl-C is the interrupt and Ctrl-D the end of input.
        assert_eq!(sent("cmd-c", true), Some(vec![0x03]));
        assert_eq!(sent("cmd-d", true), Some(vec![0x04]));
        assert_eq!(sent("cmd-a", true), Some(vec![0x01]));
        // Without it, Command with a letter is the window's, not the program's: a pane is sent nothing.
        assert_eq!(sent("cmd-c", false), None);
        // And the other key, which arrives as Control, is Command to the window now: the program is sent nothing.
        assert_eq!(sent("ctrl-c", false), Some(vec![0x03]), "as it always was");
        assert_eq!(sent("ctrl-c", true), None);
    }

    #[test]
    fn nothing_is_swapped_until_the_file_says_so_and_a_change_while_cursio_runs_waits_for_the_next_start() {
        assert!(!on(), "nothing is swapped until the file says so");
        let old = crate::config::Config::default();
        let mut new = crate::config::Config::default();
        assert!(crate::shell::for_next_time(&old, &new).is_empty());
        new.terminal.swap_ctrl_cmd = true;
        assert_eq!(crate::shell::for_next_time(&old, &new), ["the swap of Control and Command"]);
        assert_eq!(crate::shell::for_next_time(&new, &old), ["the swap of Control and Command"]);
    }

    #[cfg(feature = "offscreen")]
    mod keymap {
        use super::*;
        use gpui_kit::actions;

        actions!(swap_keys_tests, [NewTab, Duplicate, NextTab, Plain]);

        /// The name of the action and the keystrokes of each binding of the keymap, in the order it holds them.
        fn held(cx: &gpui_kit::App) -> Vec<(String, Vec<Keystroke>)> {
            cx.key_bindings()
                .borrow()
                .bindings()
                .map(|binding| (binding.action().name().to_string(), binding.keystrokes().iter().map(|stroke| stroke.inner().clone()).collect()))
                .collect()
        }

        #[gpui_kit::test]
        fn the_shortcuts_of_the_window_follow_and_what_the_library_bound_before_them_does_not(cx: &mut gpui_kit::TestAppContext) {
            cx.update(|cx| {
                cx.bind_keys([KeyBinding::new("cmd-v", Plain, Some("Input"))]);
                let before = cx.key_bindings().borrow().bindings().len();
                cx.bind_keys([
                    KeyBinding::new("cmd-shift-t", NewTab, None),
                    KeyBinding::new("cmd-c", Duplicate, Some("Terminal")),
                    KeyBinding::new("ctrl-tab", NextTab, None),
                    KeyBinding::new("cmd-k cmd-s", Plain, None),
                ]);
                swap_bindings(cx, before);
                assert_eq!(
                    held(cx),
                    vec![
                        ("swap_keys_tests::Plain".to_string(), vec![parse("cmd-v")]),
                        ("swap_keys_tests::NewTab".to_string(), vec![parse("ctrl-shift-t")]),
                        ("swap_keys_tests::Duplicate".to_string(), vec![parse("ctrl-c")]),
                        ("swap_keys_tests::NextTab".to_string(), vec![parse("cmd-tab")]),
                        ("swap_keys_tests::Plain".to_string(), vec![parse("ctrl-k"), parse("ctrl-s")]),
                    ],
                    "the order is kept, the first (the library's) is left, and each keystroke of a chord is swapped"
                );
                let keymap = cx.key_bindings();
                let keymap = keymap.borrow();
                // The context of a binding is kept.
                assert!(keymap.bindings().nth(2).unwrap().predicate().is_some());
                assert!(keymap.bindings().nth(1).unwrap().predicate().is_none());
                // What the system delivers as Control now reaches the binding that was Command's, and what it delivers as Command does not.
                let new_tab = keymap.bindings().nth(1).unwrap();
                assert_eq!(new_tab.match_keystrokes(&[parse("ctrl-shift-t")]), Some(false));
                assert_eq!(new_tab.match_keystrokes(&[parse("cmd-shift-t")]), None);
            });
        }
    }
}
