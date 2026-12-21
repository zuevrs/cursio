#![cfg(windows)]
//! A key that a program saw go down, let go of after the keyboard moved to another pane. A program that asked for the release of each key (flags 1, 2 and 8 of the kitty keyboard protocol) is told that a key is
//! down; the keyboard goes to another pane while the key is held (a click, the keys that move between the panes, a pane that closes under it, a window that comes to the front) and the key is let go of there, or
//! where no pane has the keyboard. The release is the pane's that heard the press, told once; the pane that has the keyboard now, whose program never saw the key go down, tells its program of none, and so does
//! no pane that is gone, none that took the press's place and none of another session. What went to the text, what the window took and what the system kept are no key's to tell wherever their release comes.
//! Two panes, each in a window of GPUI's test platform with a program that asked for every key as a code and for the release of each; the keys come as the system gives them to the window
//! (`windows_release_tests`: the layout names a key by its virtual key, and AltGr let go of first leaves the key's own letter), and the root of a window hands a release on as the workspace's does
//! (`taken_presses::hand_over`). The settings are a window of their own with no pane in it, whose root hands a release on in the same way: what the keyboard types there was never heard by a pane, and
//! is told to no program. A key let go of where the app has no keyboard leaves no release, and the same key pressed again in the settings is a new press that no pane heard (`taken_presses::arrived`). A layout that
//! changes while a key is held lets the key go to the pane that heard it, under the name that its press had, and guesses no other recipient (`taken_presses::layout_changed`; the test platform never says that the
//! layout changed, so the handler is called as the app's subscription calls it).
use super::ground_window_tests::Pane;
use super::*;
use crate::config::{Config, ThemeChoice};
use crate::keymap::windows::as_a_pc;
use crate::settings_ui::SettingsView;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, EntityInputHandler as _, Keystroke, Modifiers, PlatformInput, TestAppContext, WindowOptions};

/// What the program asked for: the codes that are told apart (1), the types of event (2) and every key as a code (8).
const EVERY_KEY: &str = "\x1b[=11;1u";

/// A key as Windows gives it with nothing held: `key` is the key by its virtual key, `typed` what the layout types with it.
fn typing(key: &str, typed: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers::none(), key: key.to_string(), key_char: Some(typed.to_string()) }
}

/// AltGr with a key, as Windows says it: Control and Alt held with the key and the character that the layout makes of it.
fn altgr(key: &str, typed: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers { control: true, alt: true, ..Modifiers::none() }, key: key.to_string(), key_char: Some(typed.to_string()) }
}

/// A shortcut of the window: Control and Shift with a key, which has no character.
fn chord(key: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers { control: true, shift: true, ..Modifiers::none() }, key: key.to_string(), key_char: None }
}

/// A press goes to the pane as the window gets it from the system (`is_held` for a repeat of a key that is held, `dead` for the word of the system that the press is for the text). Whether the pane took it.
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

/// A key is let go of in the window of `pane`, as the root of the window hears it before the line of the keyboard does: the keyboard is in the pane when `in_the_pane`, and in nothing of the window when not (where a
/// text field of it would have it).
fn handed_over(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke, in_the_pane: bool) {
    as_a_pc(|| {
        cx.update_window(pane.handle, |_, window, cx| {
            if in_the_pane {
                let focus = pane.view.read(cx).focus.clone();
                window.focus(&focus, cx);
            } else {
                window.blur(cx);
            }
            hand_over_release(keystroke, window, cx);
        })
        .expect("the window is open")
    })
}

/// The settings in a window of their own, as the shell opens them (`settings_ui`), with the keyboard on the page as a hand that has clicked on it puts it there. The root of that window hears every key that
/// is let go of before the line of the keyboard does, as the workspace's does, and no pane is in it.
fn settings(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<SettingsView>) {
    // The page that opens is the first, whichever page an earlier window of the process was left on.
    crate::settings_ui::set_last_page_idx(0);
    let config = Config::default();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| SettingsView::new(&config, theme, ThemeChoice::Auto, window, cx))).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let focus = gpui_kit::Focusable::focus_handle(view.read(cx), cx);
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    (handle, view)
}

/// A key goes down in the window of the settings, as the keyboard types there (`is_held` for a repeat of a key that is held): no pane hears it.
fn typed_in_the_settings(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &Keystroke, is_held: bool) {
    as_a_pc(|| {
        cx.update_window(handle, |_, window, cx| {
            let event = KeyDownEvent { keystroke: keystroke.clone(), is_held, prefer_character_input: false };
            window.dispatch_event(PlatformInput::KeyDown(event), cx);
        })
        .expect("the window is open");
    });
}

/// A key is let go in the window of the settings, which has the keyboard: the same as `release`, for a window that has no pane to tell.
fn let_go_in_the_settings(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &Keystroke) {
    as_a_pc(|| {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: keystroke.clone() }), cx);
        })
        .expect("the window is open");
    });
}

/// A press of AltGr and a key as the window hands it on: the pane leaves it to the text (it does not take it), and the character goes to the text handler of the pane, as the system's own text does.
fn altgr_types(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke) {
    assert!(!press(pane, cx, keystroke, false, true), "{keystroke:?}: AltGr and a key go on to the text");
    let text = keystroke.key_char.as_deref().expect("AltGr types a character");
    cx.update_window(pane.handle, |_, window, cx| pane.view.update(cx, |view, cx| view.replace_text_in_range(None, text, window, cx))).expect("the window is open");
}

/// A key that the pane takes for its program: told with its press and with its release.
fn tapped(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke) {
    assert!(press(pane, cx, keystroke, false, false), "{keystroke:?}: the pane takes the press");
    assert!(release(pane, cx, keystroke), "{keystroke:?}: and its release");
}

/// What the pane was asked to send since it was opened, one entry for each time.
fn sent(pane: &Pane, cx: &mut TestAppContext) -> Vec<Vec<u8>> {
    cx.update(|cx| pane.terminal.read(cx).written_bytes())
}

/// What a program that asked for every key is told of an `a`: its press, a repeat of it and its release.
fn a_down() -> Vec<u8> {
    b"\x1b[97u".to_vec()
}

fn a_repeat() -> Vec<u8> {
    b"\x1b[97;1:2u".to_vec()
}

fn a_up() -> Vec<u8> {
    b"\x1b[97;1:3u".to_vec()
}

/// The press and the release of an `a`, `times` over.
fn taps(times: usize) -> Vec<Vec<u8>> {
    (0..times).flat_map(|_| [a_down(), a_up()]).collect()
}

/// What a program that asked for every key is told of the key whose code is `code` (`z` is 122, `y` 121, `b` 98): its press and its release.
fn down(code: u32) -> Vec<u8> {
    format!("\x1b[{code}u").into_bytes()
}

fn up(code: u32) -> Vec<u8> {
    format!("\x1b[{code};1:3u").into_bytes()
}

/// The system says that the keyboard layout changed. GPUI's test platform never says it, so what the app does when it hears it (`taken_presses::install`) is called as the app's own subscription calls it.
fn layout_changed(cx: &mut TestAppContext) {
    as_a_pc(|| {
        cx.update(|cx| {
            super::taken_presses::layout_changed(cx);
        });
    });
}

/// A pane in a window of its own, with a program that asked for every key.
fn program(cx: &mut TestAppContext, id: u32) -> Pane {
    let pane = Pane::open(cx, id, false);
    pane.print(cx, EVERY_KEY);
    pane
}

/// Two panes in two windows, each with a program that asked for every key, and no key down.
fn two_programs(cx: &mut TestAppContext, first: u32, second: u32) -> (Pane, Pane) {
    super::taken_presses::forget_all();
    (program(cx, first), program(cx, second))
}

#[gpui_kit::test]
fn a_key_that_one_program_saw_go_down_is_told_to_it_when_it_is_let_go_of_in_another_pane_once_and_to_no_other(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7451, 7452);
    let a = typing("a", "a");
    assert!(press(&first, cx, &a, false, false), "the first pane takes the press for its program");
    // The keyboard goes to the second pane and the key is let go of there.
    assert!(!release(&second, cx, &a), "the second pane tells its program of no key that it never saw go down");
    assert_eq!(sent(&first, cx), vec![a_down(), a_up()], "the program that saw the key go down is told that it went up");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the program of the pane that has the keyboard now is told of none, and was sent these: {nothing:?}");
    // Once: the same release again, whichever pane has it, is no one's.
    assert!(!release(&second, cx, &a) && !release(&first, cx, &a), "a key that is let go of twice is not told twice");
    assert_eq!(sent(&first, cx), vec![a_down(), a_up()]);
    assert!(sent(&second, cx).is_empty());
    // The key is a key like any other afterwards, in either pane.
    tapped(&second, cx, &a);
    tapped(&first, cx, &a);
    assert_eq!(sent(&second, cx), taps(1));
    assert_eq!(sent(&first, cx), taps(2));
}

#[gpui_kit::test]
fn a_key_that_repeats_while_the_keyboard_moves_is_told_to_the_pane_that_heard_it_and_to_no_other(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7453, 7454);
    let a = typing("a", "a");
    // The key is held in the first pane: the press and a repeat are told. The keyboard goes to the second pane and the key goes on repeating there: it is the old press going on, and the program of the second
    // pane, which never saw it go down, is told of no repeat (the pane takes them, so that they are not typed either). Then the key is let go of.
    assert!(press(&first, cx, &a, false, false), "the press is the first pane's");
    assert!(press(&first, cx, &a, true, false), "and so is its repeat");
    assert!(press(&second, cx, &a, true, false), "the second pane takes the repeat of a key that it never saw go down");
    assert!(press(&second, cx, &a, true, false), "and the next one");
    assert!(!release(&second, cx, &a), "and tells of no release");
    assert_eq!(sent(&first, cx), vec![a_down(), a_repeat(), a_up()], "the program that heard the press is told of the repeats that it had, and of the release, once");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the program of the second pane is told of no repeat and no release, and was sent these: {nothing:?}");
    // Nothing of the hold is left: the next key is told in either pane, once.
    tapped(&second, cx, &a);
    tapped(&first, cx, &a);
    assert_eq!(sent(&second, cx), taps(1));
    assert_eq!(sent(&first, cx), [vec![a_down(), a_repeat(), a_up()], taps(1)].concat());
}

#[gpui_kit::test]
fn a_pane_that_is_gone_or_was_put_in_another_place_is_told_nothing_and_neither_is_the_pane_that_has_the_keyboard(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7455, 7456);
    let (a, b) = (typing("a", "a"), typing("b", "b"));
    assert!(press(&first, cx, &a, false, false), "the first pane takes the press of a key for its program");
    assert!(press(&first, cx, &b, false, false), "and of another");
    let told = sent(&first, cx);
    assert_eq!(told, vec![a_down(), b"\x1b[98u".to_vec()]);
    // The first pane is closed while the keys are held, and a pane opens in its place: another pane, with a program and a session of its own.
    let (closed, gone) = (first.terminal.clone(), first.view.downgrade());
    cx.update_window(first.handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    drop(first);
    cx.run_until_parked();
    assert!(gone.upgrade().is_none(), "the pane of a window that is closed is let go of (`close_leaks_tests`), and nothing holds it to be told");
    let replacement = program(cx, 7457);
    // The keys are let go of where the keyboard is: one at the root of the window of the new pane, the other in the second pane. A pane that is gone has nothing to be told of, and the panes that are there never
    // saw the keys go down: the new pane is not the one that heard the presses.
    handed_over(&replacement, cx, &a, true);
    assert!(!release(&second, cx, &b), "the release of a key whose pane is gone is told to nobody");
    assert!(!release(&replacement, cx, &a) && !release(&replacement, cx, &b), "and neither is the pane that took the other's place told of them");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the second pane's program was sent these: {nothing:?}");
    let nothing = sent(&replacement, cx);
    assert!(nothing.is_empty(), "the program of the pane that took the place was sent these: {nothing:?}");
    assert_eq!(cx.update(|cx| closed.read(cx).written_bytes()), told, "nothing was sent to the session of the pane that is gone");
    // The new pane works as any: its keys are told with their releases.
    tapped(&replacement, cx, &a);
    assert_eq!(sent(&replacement, cx), taps(1));
}

#[gpui_kit::test]
fn a_release_that_comes_where_no_pane_has_the_keyboard_goes_to_the_pane_that_heard_the_press_once(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7458, 7459);
    let a = typing("a", "a");
    // The keyboard is in a text field of the window, or in nothing: no pane hears the release, and the root of the window carries it to the pane that heard the press.
    assert!(press(&first, cx, &a, false, false));
    handed_over(&first, cx, &a, false);
    assert_eq!(sent(&first, cx), taps(1), "the pane that heard the press is told that the key is up");
    handed_over(&first, cx, &a, false);
    assert_eq!(sent(&first, cx), taps(1), "once");
    // The pane still has the keyboard: it hears the release itself, and the root leaves it to the pane, so that it is told once.
    assert!(press(&first, cx, &a, false, false));
    handed_over(&first, cx, &a, true);
    assert_eq!(sent(&first, cx), [taps(1), vec![a_down()]].concat(), "the root hands nothing to a pane that has the keyboard");
    assert!(release(&first, cx, &a), "the pane tells its program of the release itself");
    assert_eq!(sent(&first, cx), taps(2));
    // Another pane has the keyboard, in the window that heard the release: the same as a text field.
    assert!(press(&first, cx, &a, false, false));
    handed_over(&second, cx, &a, true);
    assert_eq!(sent(&first, cx), [taps(2), vec![a_down(), a_up()]].concat(), "the pane that heard the press is told, wherever the keyboard is");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "no release was told to the pane that has the keyboard, and these were sent: {nothing:?}");
    // A release that no press came before (the system kept it) is no pane's, wherever it comes.
    handed_over(&first, cx, &a, false);
    handed_over(&second, cx, &a, true);
    assert_eq!(sent(&first, cx), taps(3));
    assert!(sent(&second, cx).is_empty());
}

#[gpui_kit::test]
fn what_went_to_the_text_the_window_or_the_system_is_let_go_of_to_nobody_wherever_the_release_comes(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7460, 7461);
    // AltGr and a key type a character: the press is the first pane's text and no program is told of a key. AltGr is let go of first, so the release says the key alone: in the second pane, and at the root of the
    // window with no pane that has the keyboard.
    altgr_types(&first, cx, &altgr("q", "@"));
    assert!(!release(&second, cx, &typing("q", "q")), "the release of what AltGr typed is told to nobody");
    altgr_types(&first, cx, &altgr("e", "\u{20ac}"));
    handed_over(&first, cx, &typing("e", "e"), false);
    // A shortcut that the window takes before a pane hears it (a binding that runs a command, the wait of `Explain a shortcut`: an interceptor of the app): the pane never hears the press, and the release comes
    // to the second pane and to the root of the window of the first.
    let shortcut = chord("w");
    let window = cx.update(|cx| {
        cx.intercept_keystrokes(|event, _, cx| {
            if event.keystroke.key == "w" {
                cx.stop_propagation();
            }
        })
    });
    assert!(press(&first, cx, &shortcut, false, false), "the window takes the press");
    handed_over(&first, cx, &shortcut, false);
    assert!(!release(&second, cx, &shortcut), "and its release is told to nobody");
    drop(window);
    // Alt-F4 is the system's: the pane hears the press and leaves it alone.
    let close = Keystroke { modifiers: Modifiers { alt: true, ..Modifiers::none() }, key: "f4".to_string(), key_char: None };
    assert!(!press(&first, cx, &close, false, false), "the pane leaves Alt-F4 to the system");
    assert!(!release(&second, cx, &close), "and its release is told to nobody");
    assert!(!press(&first, cx, &close, false, false));
    handed_over(&second, cx, &close, true);
    assert_eq!(sent(&first, cx), vec![b"@".to_vec(), "\u{20ac}".as_bytes().to_vec()], "only the characters that AltGr typed were sent to the first pane, and no code of a key");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "nothing was sent to the second pane, and these were: {nothing:?}");
}

#[gpui_kit::test]
fn a_layout_that_is_switched_while_a_key_is_held_tells_the_other_pane_of_no_key_and_each_keys_own_press_once(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7462, 7463);
    // The key of `z` on a German keyboard is the key of `y` on a US one. The layout is switched while it is held and the keyboard goes to the second pane: the release names `y`, a key that no press named, and a
    // key can not be taken for another by its name. It is told to nobody, and in particular not to the program of the second pane.
    assert!(press(&first, cx, &typing("z", "z"), false, false), "the first pane takes the press of `z`");
    assert!(!release(&second, cx, &typing("y", "y")), "the release names a key that the app never saw go down");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the program of the second pane is told of no key, and these were sent: {nothing:?}");
    // The keys of the layout in force are told as keys, once each, with their releases, in either pane.
    tapped(&second, cx, &typing("y", "y"));
    tapped(&first, cx, &typing("y", "y"));
    assert_eq!(sent(&second, cx), vec![b"\x1b[121u".to_vec(), b"\x1b[121;1:3u".to_vec()]);
    assert_eq!(sent(&first, cx), vec![b"\x1b[122u".to_vec(), b"\x1b[121u".to_vec(), b"\x1b[121;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn the_next_shortcut_and_the_next_text_after_a_release_that_was_handed_over_are_told_once_each(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7464, 7465);
    let a = typing("a", "a");
    assert!(press(&first, cx, &a, false, false));
    assert!(!release(&second, cx, &a), "the release is the first pane's to tell");
    assert_eq!(sent(&first, cx), taps(1));
    // A shortcut of the window with the same key, which the window takes before a pane hears it, pressed and let go of in each pane in turn.
    let shortcut = chord("a");
    let window = cx.update(|cx| {
        cx.intercept_keystrokes(|event, _, cx| {
            if event.keystroke.key == "a" {
                cx.stop_propagation();
            }
        })
    });
    for pane in [&second, &first] {
        assert!(press(pane, cx, &shortcut, false, false), "the window takes the press");
        handed_over(pane, cx, &shortcut, false);
        assert!(!release(pane, cx, &shortcut), "and its release is told to nobody");
    }
    drop(window);
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "nothing was sent for a key that the program never saw go down, and these were: {nothing:?}");
    assert_eq!(sent(&first, cx), taps(1), "and nothing more to the first");
    // The text after it: the key told once with its release in each pane.
    tapped(&second, cx, &a);
    tapped(&first, cx, &a);
    assert_eq!(sent(&second, cx), taps(1));
    assert_eq!(sent(&first, cx), taps(2));
    // And the hold goes round again: the press in the second pane, the release in the first.
    assert!(press(&second, cx, &a, false, false));
    assert!(!release(&first, cx, &a), "the release is the second pane's to tell");
    assert_eq!(sent(&second, cx), taps(2));
    assert_eq!(sent(&first, cx), taps(2));
}

#[gpui_kit::test]
fn a_key_that_one_program_saw_go_down_is_told_to_it_when_it_is_let_go_of_in_the_settings_once_and_what_is_typed_there_is_told_to_none(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (first, second) = two_programs(cx, 7466, 7467);
    let (page, _view) = settings(cx);
    let (a, b) = (typing("a", "a"), typing("b", "b"));
    // The first pane's program saw `a` go down. The keyboard is in the settings by now, a window with no pane in it, and the key is let go of there.
    assert!(press(&first, cx, &a, false, false), "the first pane takes the press for its program");
    let_go_in_the_settings(cx, page, &a);
    assert_eq!(sent(&first, cx), vec![a_down(), a_up()], "the program that saw the key go down is told that it went up");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the program of the other pane is told of no key, and was sent these: {nothing:?}");
    // Once: the same release again is no one's.
    let_go_in_the_settings(cx, page, &a);
    assert_eq!(sent(&first, cx), vec![a_down(), a_up()], "a key that is let go of twice is not told twice");
    // What the keyboard types in the settings was never heard by a pane: it is told to no program where it is let go of, held, or let go of by a pane that has the keyboard by then.
    typed_in_the_settings(cx, page, &b, false);
    typed_in_the_settings(cx, page, &b, true);
    let_go_in_the_settings(cx, page, &b);
    typed_in_the_settings(cx, page, &a, false);
    assert!(!release(&second, cx, &a), "a key that was typed in the settings and is let go of in a pane tells its program of nothing");
    assert_eq!(sent(&first, cx), vec![a_down(), a_up()], "nothing that was typed in the settings went to the first pane");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "nothing that was typed in the settings went to the second, and these were sent: {nothing:?}");
    // The keys are the panes' again: told once each, with their releases.
    tapped(&second, cx, &a);
    tapped(&first, cx, &a);
    assert_eq!(sent(&second, cx), taps(1));
    assert_eq!(sent(&first, cx), taps(2));
}

#[gpui_kit::test]
fn a_pane_that_is_gone_when_a_key_is_let_go_of_in_the_settings_is_told_nothing_and_neither_is_the_pane_that_took_its_place(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (first, second) = two_programs(cx, 7468, 7469);
    let (page, _view) = settings(cx);
    let a = typing("a", "a");
    assert!(press(&first, cx, &a, false, false), "the first pane takes the press of a key for its program");
    let told = sent(&first, cx);
    assert_eq!(told, vec![a_down()]);
    // The first pane is closed while the key is held and the keyboard is in the settings; a pane opens in its place: another pane, with a program and a session of its own.
    let (closed, gone) = (first.terminal.clone(), first.view.downgrade());
    cx.update_window(first.handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    drop(first);
    cx.run_until_parked();
    assert!(gone.upgrade().is_none(), "the pane of a window that is closed is let go of (`close_leaks_tests`), and nothing holds it to be told");
    let replacement = program(cx, 7470);
    let_go_in_the_settings(cx, page, &a);
    assert_eq!(cx.update(|cx| closed.read(cx).written_bytes()), told, "nothing was sent to the session of the pane that is gone");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the second pane's program was sent these: {nothing:?}");
    let nothing = sent(&replacement, cx);
    assert!(nothing.is_empty(), "the program of the pane that took the place was sent these: {nothing:?}");
    // The key is let go of and is told to nobody wherever it comes again; the panes that are there work as any.
    assert!(!release(&replacement, cx, &a), "a key whose pane is gone is no other pane's to tell");
    tapped(&replacement, cx, &a);
    assert_eq!(sent(&replacement, cx), taps(1));
    assert!(sent(&second, cx).is_empty());
}

#[gpui_kit::test]
fn a_key_whose_release_was_missed_is_told_to_no_pane_when_it_is_pressed_again_in_the_settings_or_another_pane_hears_it_afresh(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (first, second) = two_programs(cx, 7471, 7472);
    let (page, _view) = settings(cx);
    let a = typing("a", "a");
    // The first pane's program saw `a` go down. The key is let go of where the app is not given the keyboard (another program has it), so no release comes to the app. Then it is pressed again in the settings: the
    // system says that it is a new press, not a held one; the page types it, it repeats, and it is let go of there. No pane heard that press, so no program is told of its release, the first pane's included.
    assert!(press(&first, cx, &a, false, false), "the first pane takes the press for its program");
    typed_in_the_settings(cx, page, &a, false);
    typed_in_the_settings(cx, page, &a, true);
    let_go_in_the_settings(cx, page, &a);
    assert_eq!(sent(&first, cx), vec![a_down()], "the program that saw the first press is told of nothing that came of the press in the settings");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the second pane's program is told of nothing, and was sent these: {nothing:?}");
    // The same when the keyboard is in a pane that never saw the key go down by the time that it is let go of.
    typed_in_the_settings(cx, page, &a, false);
    assert!(!release(&second, cx, &a), "the second pane tells its program of no key that it never saw go down");
    assert_eq!(sent(&first, cx), vec![a_down()], "and the first pane is still told of nothing");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the second pane's program is told of nothing, and was sent these: {nothing:?}");
    // A pane that hears a press has it, whatever was written down of the key before: the first pane hears it again and its release is missed again, and the second pane hears the key go down afresh. The release
    // is the second pane's, told once, and the first pane tells its program of none.
    assert!(press(&first, cx, &a, false, false), "the first pane takes the key again");
    assert!(press(&second, cx, &a, false, false), "and the second pane takes the new press for its program");
    assert!(release(&second, cx, &a), "the pane that heard the last press tells its program of the release");
    assert!(!release(&first, cx, &a), "and the first pane, which has the keyboard now, tells nothing");
    assert_eq!(sent(&first, cx), vec![a_down(), a_down()], "the first pane's program is told of the two presses it saw, and of no release");
    assert_eq!(sent(&second, cx), taps(1), "the second pane's program is told of its press and its release, once");
}

#[gpui_kit::test]
fn a_key_that_repeats_in_the_settings_after_a_pane_heard_it_is_still_told_to_that_pane_once_when_it_is_let_go_of_there(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (first, second) = two_programs(cx, 7473, 7474);
    let (page, _view) = settings(cx);
    let a = typing("a", "a");
    // The key is held in the first pane and the keyboard goes to the settings: the system gives the window the key that is held as repeats, not as a new press. It is the old press going on, and its release is the
    // first pane's, told once.
    assert!(press(&first, cx, &a, false, false), "the first pane takes the press for its program");
    assert!(press(&first, cx, &a, true, false), "and its repeat");
    typed_in_the_settings(cx, page, &a, true);
    typed_in_the_settings(cx, page, &a, true);
    let_go_in_the_settings(cx, page, &a);
    assert_eq!(sent(&first, cx), vec![a_down(), a_repeat(), a_up()], "the program that saw the key go down is told that it went up, once");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the second pane's program is told of nothing, and was sent these: {nothing:?}");
    let_go_in_the_settings(cx, page, &a);
    assert_eq!(sent(&first, cx), vec![a_down(), a_repeat(), a_up()], "a key that is let go of twice is not told twice");
    // The key that the settings take as a new press afterwards is the page's and no pane's.
    typed_in_the_settings(cx, page, &a, false);
    let_go_in_the_settings(cx, page, &a);
    assert_eq!(sent(&first, cx), vec![a_down(), a_repeat(), a_up()], "nothing that was typed in the settings after it went to the first pane");
    assert!(sent(&second, cx).is_empty(), "nor to the second");
}

#[gpui_kit::test]
fn a_layout_that_changes_while_a_key_is_held_lets_go_of_it_to_the_pane_that_heard_it_once_and_guesses_no_other_recipient(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7475, 7476);
    let (z, y) = (typing("z", "z"), typing("y", "y"));
    // The key of `z` on a German keyboard is the key of `y` on a US one. It is held in the first pane, the layout changes and the keyboard goes to the second pane: the release will name `y`, which no press named,
    // and a key can not be taken for another by its name. The first pane's program is told that `z` went up when the layout changes, under the name that its press had.
    assert!(press(&first, cx, &z, false, false), "the first pane takes the press of `z`");
    layout_changed(cx);
    assert_eq!(sent(&first, cx), vec![down(122), up(122)], "the program that saw `z` go down is told that it went up, once, when the layout changed");
    // What is said of the key after it, under either name, in whichever pane or at the root of whichever window, is told to nobody.
    assert!(!release(&second, cx, &y), "the release that names `y` is told to nobody");
    assert!(!release(&second, cx, &z), "and so is one that names `z`");
    handed_over(&second, cx, &y, true);
    handed_over(&first, cx, &z, false);
    assert_eq!(sent(&first, cx), vec![down(122), up(122)], "the first pane's program is told of nothing more");
    let nothing = sent(&second, cx);
    assert!(nothing.is_empty(), "the second pane's program never saw a key go down, and was sent these: {nothing:?}");
    // A change with no key held tells nothing to anyone.
    layout_changed(cx);
    assert_eq!(sent(&first, cx), vec![down(122), up(122)]);
    assert!(sent(&second, cx).is_empty());
    // The keys of the layout in force are told as keys, once each, with their releases, in either pane.
    tapped(&second, cx, &y);
    tapped(&first, cx, &y);
    assert_eq!(sent(&second, cx), vec![down(121), up(121)]);
    assert_eq!(sent(&first, cx), vec![down(122), up(122), down(121), up(121)]);
}

#[gpui_kit::test]
fn two_keys_that_are_held_in_two_panes_when_the_layout_changes_are_let_go_of_each_to_its_own_pane_once(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7477, 7478);
    let (a, b) = (typing("a", "a"), typing("b", "b"));
    assert!(press(&first, cx, &a, false, false), "the first pane takes the press of `a`");
    assert!(press(&second, cx, &b, false, false), "and the second pane the press of `b`");
    layout_changed(cx);
    assert_eq!(sent(&first, cx), vec![a_down(), a_up()], "the first pane's program is told that `a` went up");
    assert_eq!(sent(&second, cx), vec![down(98), up(98)], "the second pane's program is told that `b` went up");
    // Once: another change, and the releases that come afterwards in either pane, tell nothing more.
    layout_changed(cx);
    assert!(!release(&first, cx, &b), "a key that the first pane never saw go down");
    assert!(!release(&second, cx, &a), "and one that the second never saw go down");
    assert!(!release(&first, cx, &a) && !release(&second, cx, &b), "a key that was let go of at the change is not let go of again");
    assert_eq!(sent(&first, cx), vec![a_down(), a_up()]);
    assert_eq!(sent(&second, cx), vec![down(98), up(98)]);
}

#[gpui_kit::test]
fn a_layout_that_changes_tells_no_program_of_what_altgr_typed_what_a_window_took_or_a_pane_that_is_gone(cx: &mut TestAppContext) {
    let (first, second) = two_programs(cx, 7479, 7480);
    // AltGr and a key typed a character in the first pane, and a shortcut was taken by the window before a pane heard it: no program saw either go down.
    altgr_types(&first, cx, &altgr("q", "@"));
    let shortcut = chord("w");
    let window = cx.update(|cx| {
        cx.intercept_keystrokes(|event, _, cx| {
            if event.keystroke.key == "w" {
                cx.stop_propagation();
            }
        })
    });
    assert!(press(&first, cx, &shortcut, false, false), "the window takes the press");
    // A key that the second pane's program saw go down is held while that pane is closed, and a pane opens in its place.
    assert!(press(&second, cx, &typing("b", "b"), false, false), "the second pane takes the press of `b` for its program");
    let told = sent(&second, cx);
    assert_eq!(told, vec![down(98)]);
    let (closed, gone) = (second.terminal.clone(), second.view.downgrade());
    cx.update_window(second.handle, |_, window, _| window.remove_window()).expect("the window is open");
    cx.run_until_parked();
    drop(second);
    cx.run_until_parked();
    assert!(gone.upgrade().is_none(), "the pane of a window that is closed is let go of (`close_leaks_tests`), and nothing holds it to be told");
    let replacement = program(cx, 7481);
    layout_changed(cx);
    drop(window);
    assert_eq!(sent(&first, cx), vec![b"@".to_vec()], "only the character that AltGr typed was sent to the first pane, and no code of a key");
    let nothing = sent(&replacement, cx);
    assert!(nothing.is_empty(), "the program of the pane that took the place was sent these: {nothing:?}");
    assert_eq!(cx.update(|cx| closed.read(cx).written_bytes()), told, "nothing was sent to the session of the pane that is gone");
}
