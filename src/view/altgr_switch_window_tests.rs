#![cfg(windows)]
//! AltGr let go of after the keyboard moved on. A person holds AltGr and a key (the `@` and `€` of a German keyboard), and the keyboard goes to another pane before the keys are let go of (a click, the keys that
//! move between the panes, a window that comes to the front), while an input method composes or the layout is switched; the release comes to the pane that has the keyboard by then. What AltGr types goes to the
//! text of the pane that heard the press, and no program is told of a key, so none is told of a release: not the program of the pane that has the keyboard now, which never saw the press. Two panes, each in a window
//! of GPUI's test platform with a program that asked for every key as a code and for the release of each (flags 1, 2 and 8); the keys come as the system gives them to the window (`windows_release_tests`: the layout
//! names a key by its virtual key, and AltGr let go of first leaves the key's own letter). The characters that AltGr types are typed once, in the pane that has the keyboard; the next shortcut of the window and the
//! next text are told once each; and nothing is left behind by the keys that were held.
use super::ground_window_tests::Pane;
use super::*;
use crate::keymap::windows::as_a_pc;
use alacritty_terminal::index::{Column, Line, Point as At};
use gpui_kit::{EntityInputHandler as _, Keystroke, Modifiers, PlatformInput, TestAppContext};

/// What the program asked for: the codes that are told apart (1), the types of event (2) and every key as a code (8).
const EVERY_KEY: &str = "\x1b[=11;1u";

/// A press as Windows gives it: `key` is the key by its virtual key, `typed` what the layout types with it.
fn typing(key: &str, typed: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers::none(), key: key.to_string(), key_char: Some(typed.to_string()) }
}

/// AltGr with a key, as Windows says it: Control and Alt held with the key and the character that the layout makes of it.
fn altgr(key: &str, typed: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers { control: true, alt: true, ..Modifiers::none() }, key: key.to_string(), key_char: Some(typed.to_string()) }
}

/// A press goes to the pane as the window gets it from the system (`is_held` for a repeat of a key that is held, `dead` for the word of the system that the press is for the text).
/// Whether the pane took it: a press that nobody took goes on to the text.
fn press(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke, is_held: bool, dead: bool) -> bool {
    as_a_pc(|| {
        cx.update_window(pane.handle, |_, window, cx| {
            let focus = pane.view.read(cx).focus.clone();
            window.focus(&focus, cx);
            let event = KeyDownEvent { keystroke: keystroke.clone(), is_held, prefer_character_input: dead };
            !window.dispatch_event(PlatformInput::KeyDown(event), cx).propagate
        })
        .expect("the window is open")
    })
}

/// A key is let go, as the window gets it from the system, by the pane that has the keyboard. Whether the pane took it.
fn release(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke) -> bool {
    as_a_pc(|| {
        cx.update_window(pane.handle, |_, window, cx| {
            let focus = pane.view.read(cx).focus.clone();
            window.focus(&focus, cx);
            !window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: keystroke.clone() }), cx).propagate
        })
        .expect("the window is open")
    })
}

/// A press of AltGr and a key, or a repeat of it, as the window hands it on: the pane leaves it to the text (it does not take it), and the character goes to the text handler of the pane, as the system's own text
/// does (`Window::dispatch_keystroke` does the same for a press and knows no repeat).
fn altgr_types(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke, is_held: bool) {
    assert!(!press(pane, cx, keystroke, is_held, true), "{keystroke:?}: AltGr and a key go on to the text");
    let text = keystroke.key_char.as_deref().expect("AltGr types a character");
    cx.update_window(pane.handle, |_, window, cx| pane.view.update(cx, |view, cx| view.replace_text_in_range(None, text, window, cx))).expect("the window is open");
}

/// A key of English that the pane takes for its program: told with its press and with its release.
fn tapped(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke) {
    assert!(press(pane, cx, keystroke, false, false), "{keystroke:?}: the pane takes the press");
    assert!(release(pane, cx, keystroke), "{keystroke:?}: and its release");
}

/// What the pane was asked to send since it was opened, one entry for each time.
fn sent(pane: &Pane, cx: &mut TestAppContext) -> Vec<Vec<u8>> {
    cx.update(|cx| pane.terminal.read(cx).written_bytes())
}

/// What a program that asked for every key is told of a `q` that is pressed and let go of.
fn q_told() -> Vec<Vec<u8>> {
    vec![b"\x1b[113u".to_vec(), b"\x1b[113;1:3u".to_vec()]
}

/// What an input method composes (`marked_text`), or nothing when it is done: while it has text, the keys are its own.
fn compose(pane: &Pane, cx: &mut TestAppContext, text: Option<&str>) {
    cx.update(|cx| pane.view.update(cx, |view, _| view.marked_text = text.map(str::to_string)));
}

fn composed(pane: &Pane, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| pane.view.read(cx).marked_text.clone())
}

/// Two panes in two windows, each with a program that asked for every key.
fn two_programs(cx: &mut TestAppContext, first: u32, second: u32) -> (Pane, Pane) {
    let panes = (Pane::open(cx, first, false), Pane::open(cx, second, false));
    panes.0.print(cx, EVERY_KEY);
    panes.1.print(cx, EVERY_KEY);
    panes
}

#[gpui_kit::test]
fn altgr_typed_in_one_pane_and_let_go_of_in_another_tells_the_program_of_the_other_no_key(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7431, 7432);
    let mut typed = Vec::new();
    // The German `@`, `€` and brace, pressed in the first pane. The keyboard goes to the second before the keys are let go of, and there AltGr is let go of first (the key says its own letter, with nothing held) or last
    // (as it was pressed: Control, Alt and the character).
    for altgr_first in [true, false] {
        for (key, character, plain) in [("q", "@", "q"), ("e", "\u{20ac}", "e"), ("7", "{", "7")] {
            let held = altgr(key, character);
            altgr_types(&first, cx, &held, false);
            typed.push(character.as_bytes().to_vec());
            let let_go = if altgr_first { typing(key, plain) } else { held };
            assert!(!release(&second, cx, &let_go), "AltGr and {key} came to one pane and were let go of in the other ({let_go:?}): the program of the other is told of no key");
        }
    }
    assert_eq!(sent(&first, cx), typed, "each character was typed once, in the pane that heard the press, and no code of a key was sent");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the program of the other pane never saw the keys go down, and was sent these: {nothing:?}");
    // The next key of English in either pane is a key like any other: told with its press and with its release, once, whatever was held before it.
    tapped(&second, cx, &typing("q", "q"));
    tapped(&first, cx, &typing("q", "q"));
    assert_eq!(sent(&second, cx), q_told());
    let mut told = typed;
    told.extend(q_told());
    assert_eq!(sent(&first, cx), told);
}

#[gpui_kit::test]
fn a_hold_that_repeats_while_the_keyboard_moves_types_each_repeat_once_in_the_pane_that_has_it(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7433, 7434);
    let held = altgr("q", "@");
    // AltGr and Q are held: the press and a repeat are the first pane's text. The keyboard goes to the second pane and the repeats go on there, as text; then AltGr is let go of, and the key.
    altgr_types(&first, cx, &held, false);
    altgr_types(&first, cx, &held, true);
    altgr_types(&second, cx, &held, true);
    altgr_types(&second, cx, &held, true);
    assert!(!release(&second, cx, &typing("q", "q")), "the release of what AltGr typed is no key's that the program was told of");
    assert_eq!(sent(&first, cx), vec![b"@".to_vec(); 2], "the press and the repeat that the first pane had are typed once each");
    assert_eq!(sent(&second, cx), vec![b"@".to_vec(); 2], "and the repeats that the second pane had, once each, with no code of a key");
    tapped(&second, cx, &typing("q", "q"));
    tapped(&first, cx, &typing("q", "q"));
    assert_eq!(sent(&second, cx), [vec![b"@".to_vec(); 2], q_told()].concat());
    assert_eq!(sent(&first, cx), [vec![b"@".to_vec(); 2], q_told()].concat());
}

#[gpui_kit::test]
fn altgr_pressed_while_an_input_method_composes_types_once_and_nothing_of_it_is_left_for_the_next_key(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7435, 7436);
    // The input method of the first pane is composing when AltGr and a key come: the character is the press's, typed once, and what was composed is over (`replace_text_in_range`).
    compose(&first, cx, Some("ni"));
    altgr_types(&first, cx, &altgr("q", "@"), false);
    assert_eq!(composed(&first, cx), None, "what was composed is over with the text that came");
    assert_eq!(sent(&first, cx), vec![b"@".to_vec()], "AltGr's character is typed once, and the composition did not swallow it");
    // The keyboard goes to the second pane, which is composing too, and AltGr is let go of there first. The release is no key's, and it does not end the composition that the pane has.
    compose(&second, cx, Some("wo"));
    assert!(!release(&second, cx, &typing("q", "q")), "the release of what AltGr typed is told to nobody");
    assert_eq!(composed(&second, cx).as_deref(), Some("wo"), "and the composition of the pane that has the keyboard goes on as its own");
    compose(&second, cx, None);
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "nothing was sent to the program of the second pane, and these were: {nothing:?}");
    // The next keys of English are told in both, once each: nothing of the composition is left to swallow them.
    tapped(&second, cx, &typing("a", "a"));
    tapped(&first, cx, &typing("a", "a"));
    let told = vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec()];
    assert_eq!(sent(&second, cx), told);
    assert_eq!(sent(&first, cx), [vec![b"@".to_vec()], told].concat());
}

#[gpui_kit::test]
fn a_layout_that_is_switched_while_altgr_is_held_leaves_a_release_that_names_another_key_told_to_nobody(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7437, 7438);
    // The plus key of a German keyboard with AltGr types `~`. The layout is switched to the US one while the keys are held, and the keyboard goes to the second pane: the key is the same one, and the layout in force
    // names it by what it types with nothing held, which is `=` now. Its release says a key that no press said.
    altgr_types(&first, cx, &altgr("+", "~"), false);
    assert!(!release(&second, cx, &typing("=", "=")), "the release names a key that the app never saw go down");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the program of the second pane is told of no key, and these were sent: {nothing:?}");
    // Each layout's own keys are told as keys: the `=` of the US layout in the second pane, and the plus in the first once the German layout is back, whose press the table of that pane still had written down.
    tapped(&second, cx, &typing("=", "="));
    tapped(&first, cx, &typing("+", "+"));
    assert_eq!(sent(&second, cx), vec![b"\x1b[61u".to_vec(), b"\x1b[61;1:3u".to_vec()]);
    assert_eq!(sent(&first, cx), vec![b"~".to_vec(), b"\x1b[43u".to_vec(), b"\x1b[43;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn the_next_shortcut_of_the_window_and_the_next_text_after_a_release_in_another_pane_are_told_once_each(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7439, 7440);
    altgr_types(&first, cx, &altgr("q", "@"), false);
    assert!(!release(&second, cx, &typing("q", "q")), "AltGr let go of in the other pane is told to nobody");
    // A shortcut of the window with the same key, which the window takes before a pane hears it (a binding that runs a command, the wait of `Explain a shortcut`: an interceptor of the app), pressed and let go of
    // in each pane in turn.
    let shortcut = Keystroke { modifiers: Modifiers { control: true, shift: true, ..Modifiers::none() }, key: "q".to_string(), key_char: None };
    let window = cx.update(|cx| {
        cx.intercept_keystrokes(|event, _, cx| {
            if event.keystroke.key == "q" {
                cx.stop_propagation();
            }
        })
    });
    for pane in [&second, &first] {
        assert!(press(pane, cx, &shortcut, false, false), "the window takes the press");
        assert!(!release(pane, cx, &shortcut), "and its release is told to nobody");
    }
    drop(window);
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "nothing was sent for a key that the program never saw go down, and these were: {nothing:?}");
    // The text after the shortcut: a `q`, told once with its release in each pane.
    tapped(&second, cx, &typing("q", "q"));
    tapped(&first, cx, &typing("q", "q"));
    assert_eq!(sent(&second, cx), q_told());
    assert_eq!(sent(&first, cx), [vec![b"@".to_vec()], q_told()].concat());
}

#[gpui_kit::test]
fn the_underline_of_a_link_that_control_offered_goes_with_the_keyboard_that_leaves_the_pane(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7441, false);
    // The window is the one in front, as the person's is: GPUI tells a view that the keyboard left it only there, and the test platform has none until one is asked for.
    cx.update_window(pane.handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
    pane.draw(cx);
    cx.update_window(pane.handle, |_, window, cx| {
        let focus = pane.view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    pane.draw(cx);
    // A link is offered while Control is held (AltGr is Control and Alt), and the let-go of the key is heard by the pane that has the keyboard: a pane that lost it first would keep its underline.
    let cell = |column: usize| At::new(Line(0), Column(column));
    let link = crate::links::Link { uri: "https://example.com".to_string(), span: crate::search::Match { start: cell(0), end: cell(18) }, file: None };
    cx.update(|cx| pane.view.update(cx, |view, _| view.hover_link = Some(link.clone())));
    let held = cx.update(|cx| pane.view.read(cx).hover_link.clone());
    assert_eq!(held, Some(link), "the link is offered");
    cx.update_window(pane.handle, |_, window, cx| window.blur(cx)).expect("the window is open");
    pane.draw(cx);
    let after = cx.update(|cx| pane.view.read(cx).hover_link.clone());
    assert_eq!(after, None, "the keyboard left the pane, and the underline went with it");
}
