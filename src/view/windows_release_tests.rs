#![cfg(windows)]
//! What the pane of a PC tells a program that asked for every key as a code and for the release of each (flags 1, 2 and 8) of the presses that it left to the text: the accent that waits for its
//! letter, the letter that the accent made, the space that ended one, what AltGr types and the letters of another alphabet. A key is told by its press, its repeats and its release, and text
//! by the text; a press that went to the text is no key that the program was told of, so its release must not tell of one either. The release of such a key says what the key says once the
//! layout is done with it (`a` for the `â` that was typed, a Space for the `^` that ended an accent, the `q` of an AltGr that was let go first), and it is told of no press.
use super::ground_window_tests::Pane;
use super::*;
use crate::keymap::windows::as_a_pc;
use gpui_kit::{Keystroke, Modifiers, PlatformInput, TestAppContext};

/// What the program asked for: the codes that are told apart (1), the types of event (2) and every key as a code (8).
const EVERY_KEY: &str = "\x1b[=11;1u";

/// A press as Windows gives it: `key` is the key by its virtual key (a Latin letter whatever the layout types), `typed` what the layout types with it.
fn typing(key: &str, typed: &str) -> Keystroke {
    Keystroke { modifiers: Modifiers::none(), key: key.to_string(), key_char: Some(typed.to_string()) }
}

/// A press that is a chord: Control and Alt held with a key that types nothing (`typed` none), or the character that AltGr makes of it.
fn chord(key: &str, typed: Option<&str>, control: bool, alt: bool) -> Keystroke {
    Keystroke { modifiers: Modifiers { control, alt, ..Modifiers::none() }, key: key.to_string(), key_char: typed.map(str::to_string) }
}

/// A press goes to the pane as the window gets it from the system (`is_held` for a repeat of a key that is held, `dead` for the word of the system that the press is a dead key's).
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

/// A key is let go, as the window gets it from the system. Whether the pane took it.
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

/// What the pane was asked to send since it was opened, one entry for each time.
fn sent(pane: &Pane, cx: &mut TestAppContext) -> Vec<Vec<u8>> {
    cx.update(|cx| pane.terminal.read(cx).written_bytes())
}

#[gpui_kit::test]
fn the_release_of_what_an_accent_made_is_left_alone_as_its_press_was(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7401, false);
    pane.print(cx, EVERY_KEY);
    // The `^` of a German keyboard, a dead key: the system says so with the press, and the accent waits in the layout for the letter that comes. Its own release says the accent twice (the one that
    // waits, and the key again) or, when the next key has spent the accent, once: no key that the program was told of either way.
    for typed in ["^^", "^"] {
        assert!(!press(&pane, cx, &typing("^", "^"), false, true), "the dead key goes on to the text");
        assert!(!release(&pane, cx, &typing("^", typed)), "the release of the dead key ({typed:?}) is no key's that the program was told of");
    }
    // The letter that comes of it goes to the text, and its release is of the key as it is once the accent is spent: an `a` that the program was never told was pressed.
    assert!(!press(&pane, cx, &typing("a", "\u{e2}"), false, false), "the letter that the accent makes goes to the text");
    assert!(!release(&pane, cx, &typing("a", "a")), "the release of the key that made it is no key's that the program was told of");
    let nothing = sent(&pane, cx);
    assert!(nothing.is_empty(), "nothing was sent for the accent, the letter or their releases, and these were: {nothing:?}");
    // An `a` of English after it is a key like any other: told as a code, and its release.
    assert!(press(&pane, cx, &typing("a", "a"), false, false), "the pane takes the press of an `a`");
    assert!(release(&pane, cx, &typing("a", "a")), "and its release");
    assert_eq!(sent(&pane, cx), vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn the_release_of_a_space_that_ended_an_accent_is_left_alone_as_its_press_was(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7402, false);
    pane.print(cx, EVERY_KEY);
    // A dead `^` and then Space: the press says `space` and types the accent, and the layout is done with the accent when the press has been made text of.
    assert!(!press(&pane, cx, &typing("^", "^"), false, true), "the dead key goes on to the text");
    assert!(!press(&pane, cx, &typing("space", "^"), false, false), "the space that ends an accent goes to the text");
    assert!(!release(&pane, cx, &typing("space", " ")), "the release of that space is no key's that the program was told of");
    let nothing = sent(&pane, cx);
    assert!(nothing.is_empty(), "nothing was sent for the accent or the space, and these were: {nothing:?}");
    // A Space of its own is a key like any other.
    assert!(press(&pane, cx, &typing("space", " "), false, false), "the pane takes a Space");
    assert!(release(&pane, cx, &typing("space", " ")), "and its release");
    assert_eq!(sent(&pane, cx), vec![b"\x1b[32u".to_vec(), b"\x1b[32;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn the_release_of_what_altgr_typed_is_left_alone_when_altgr_was_let_go_first(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7403, false);
    pane.print(cx, EVERY_KEY);
    // The German `@` and `€` (on Q and E) and the brace on the 7: pressed with AltGr, which Windows says as Control and Alt held with the word that the character is what is wanted. The person
    // lets go of AltGr and then of the key, so that the key is let go of with nothing held, and says its own letter or digit.
    for (key, typed, plain) in [("q", "@", "q"), ("e", "\u{20ac}", "e"), ("7", "{", "7")] {
        assert!(!press(&pane, cx, &chord(key, Some(typed), true, true), false, true), "AltGr and {key} types {typed:?}: the press goes on to the text");
        assert!(!release(&pane, cx, &typing(key, plain)), "AltGr was let go of first: the release of {key} is no key's that the program was told of");
    }
    let nothing = sent(&pane, cx);
    assert!(nothing.is_empty(), "nothing was sent for what AltGr types or its releases, and these were: {nothing:?}");
    // The `q` of English after them: told as a code, and its release.
    assert!(press(&pane, cx, &typing("q", "q"), false, false), "the pane takes the press of a `q`");
    assert!(release(&pane, cx, &typing("q", "q")), "and its release");
    assert_eq!(sent(&pane, cx), vec![b"\x1b[113u".to_vec(), b"\x1b[113;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn a_key_that_is_held_is_told_with_each_repeat_and_what_is_text_is_told_not_at_all(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7404, false);
    pane.print(cx, EVERY_KEY);
    // A key of English held down: its press, the repeats of the system, its release. Each is a code of the key, and none is the text `a`.
    let english = typing("a", "a");
    assert!(press(&pane, cx, &english, false, false), "the pane takes the press");
    for _ in 0..2 {
        assert!(press(&pane, cx, &english, true, false), "and each repeat");
    }
    assert!(release(&pane, cx, &english), "and the release");
    let told = vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:2u".to_vec(), b"\x1b[97;1:2u".to_vec(), b"\x1b[97;1:3u".to_vec()];
    assert_eq!(sent(&pane, cx), told);
    // What is text, held down: the key of `ф`, the letter that an accent made, AltGr with a key, a dead key. Each repeat goes on to the text as the press did, which types the letter again, and the
    // program is told of no key of it.
    let texts = [(typing("a", "\u{444}"), false), (typing("a", "\u{e2}"), false), (chord("q", Some("@"), true, true), true), (typing("^", "^"), true)];
    for (keystroke, dead) in &texts {
        assert!(!press(&pane, cx, keystroke, false, *dead), "{keystroke:?}: the press goes on to the text");
        for _ in 0..3 {
            assert!(!press(&pane, cx, keystroke, true, *dead), "{keystroke:?}: and every repeat");
        }
        // The release with nothing held: what the key says once the layout is done with it.
        assert!(!release(&pane, cx, &typing(&keystroke.key, &keystroke.key)), "{keystroke:?}: the release is no key's that the program was told of");
    }
    assert_eq!(sent(&pane, cx), told, "nothing more was sent for the repeats and the releases of what is text");
}

#[gpui_kit::test]
fn a_key_that_is_told_after_one_left_to_the_text_is_told_with_its_release(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7405, false);
    pane.print(cx, EVERY_KEY);
    let composed = typing("a", "\u{e2}");
    let plain = typing("a", "a");
    assert!(!press(&pane, cx, &composed, false, false), "the letter with the accent goes to the text");
    assert!(!release(&pane, cx, &plain), "and its release is left alone");
    // What was left alone is done with: the next `a` is a key, and so is its release.
    assert!(press(&pane, cx, &plain, false, false), "the pane takes the press of an `a`");
    assert!(release(&pane, cx, &plain), "and its release");
    // A release that never came (the window lost the keyboard while the key was down): the next press of the key says again what it is.
    assert!(!press(&pane, cx, &composed, false, false), "the letter with the accent goes to the text");
    assert!(press(&pane, cx, &plain, false, false), "the pane takes the press of an `a`");
    assert!(release(&pane, cx, &plain), "and its release, which is told: the press was");
    assert_eq!(sent(&pane, cx), vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec(), b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn a_program_that_asked_for_nothing_is_told_nothing_of_text_or_of_releases(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7406, false);
    for keystroke in [typing("a", "\u{e2}"), typing("a", "a"), typing("a", "\u{444}"), typing("space", "^")] {
        assert!(!press(&pane, cx, &keystroke, false, false), "{keystroke:?}: the press goes on to the text");
        assert!(!release(&pane, cx, &keystroke), "{keystroke:?}: and nothing is told of the release");
    }
    let nothing = sent(&pane, cx);
    assert!(nothing.is_empty(), "nothing was sent, and these were: {nothing:?}");
}

#[gpui_kit::test]
fn control_and_alt_with_a_key_are_the_same_chord_on_each_layout_and_after_a_switch(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7407, false);
    // A program that asked for nothing, as a shell is. The same keys on the Russian layout and on English, one after the other as a person who switches layouts types them: Windows names each key by
    // its virtual key, so the chord is the same, and the one before it does not matter. Control makes a control character, which GPUI leaves out of the press; Alt types what the key does.
    let steps = [
        (chord("a", None, true, false), "\x01"),
        (chord("a", Some("\u{444}"), false, true), "\x1ba"),
        (chord("a", None, true, false), "\x01"),
        (chord("a", Some("a"), false, true), "\x1ba"),
        (chord("w", None, true, false), "\x17"),
        (chord("w", Some("\u{446}"), false, true), "\x1bw"),
        (chord("a", None, true, true), "\x1b\x01"),
        // The key of `х` has `[` on it on a keyboard of English: the Control and the Alt of it are Escape and the Escape that goes before a bracket.
        (chord("\u{445}", None, true, false), "\x1b"),
        (chord("[", None, true, false), "\x1b"),
        (chord("\u{445}", Some("\u{445}"), false, true), "\x1b["),
        (chord("[", Some("["), false, true), "\x1b["),
    ];
    for (keystroke, _) in &steps {
        assert!(press(&pane, cx, keystroke, false, false), "{keystroke:?}: the pane takes the chord");
        assert!(!release(&pane, cx, keystroke), "{keystroke:?}: and a program that did not ask is told nothing of its release");
    }
    let told: Vec<Vec<u8>> = steps.iter().map(|(_, bytes)| bytes.as_bytes().to_vec()).collect();
    assert_eq!(sent(&pane, cx), told);
}

#[gpui_kit::test]
fn an_accent_that_is_cancelled_by_a_key_of_its_own_leaves_that_key_told_and_the_accent_to_the_text(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7408, false);
    pane.print(cx, EVERY_KEY);
    // A dead `^` and then Escape, Backspace, Enter or Tab where a letter was to come: each of the four is a key of the program's as it ever was, told with its press and with its release, and the accent that
    // went to the text has none. What the layout keeps of the accent until a key makes a character of it is the layout's and not the pane's to say.
    let mut told = Vec::new();
    for (key, pressed, released) in [("escape", "\x1b[27u", "\x1b[27;1:3u"), ("backspace", "\x1b[127u", "\x1b[127;1:3u"), ("enter", "\x1b[13u", "\x1b[13;1:3u"), ("tab", "\x1b[9u", "\x1b[9;1:3u")] {
        assert!(!press(&pane, cx, &typing("^", "^"), false, true), "{key}: the dead key goes on to the text");
        assert!(!release(&pane, cx, &typing("^", "^")), "{key}: and its release is no key's that the program was told of");
        let cancel = Keystroke { modifiers: Modifiers::none(), key: key.to_string(), key_char: None };
        assert!(press(&pane, cx, &cancel, false, false), "{key}: the pane takes the press");
        assert!(release(&pane, cx, &cancel), "{key}: and its release");
        told.push(pressed.as_bytes().to_vec());
        told.push(released.as_bytes().to_vec());
    }
    assert_eq!(sent(&pane, cx), told);
}

#[gpui_kit::test]
fn alt_with_the_key_that_types_a_sign_is_the_escape_and_the_key_in_a_pane_of_a_pc(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7409, false);
    // A program that asked for nothing, as a shell is, and the default setting of the Alt key (`Auto`: Alt, except where Option types a plain sign). The key of `q` of a Greek keyboard types `;`, and the keys of
    // `q` and `w` of a Hebrew one a slash and a quote: Alt with each is Escape and the key of English that it stands on, and the grave of the US layout is Alt and the grave.
    let steps = [(chord("q", Some(";"), false, true), "\x1bq"), (chord("q", Some("/"), false, true), "\x1bq"), (chord("w", Some("'"), false, true), "\x1bw"), (chord("`", Some("`"), false, true), "\x1b`")];
    for (keystroke, _) in &steps {
        assert!(press(&pane, cx, keystroke, false, false), "{keystroke:?}: the pane takes the chord");
    }
    let told: Vec<Vec<u8>> = steps.iter().map(|(_, bytes)| bytes.as_bytes().to_vec()).collect();
    assert_eq!(sent(&pane, cx), told);
}

/// A press with no character, by the name of its key.
fn key(name: &str, modifiers: Modifiers) -> Keystroke {
    Keystroke { modifiers, key: name.to_string(), key_char: None }
}

/// What an input method composes (`marked_text`), or nothing when it is done: while it has text, the keys are its own.
fn compose(pane: &Pane, cx: &mut TestAppContext, text: Option<&str>) {
    cx.update(|cx| pane.view.update(cx, |view, _| view.marked_text = text.map(str::to_string)));
}

#[gpui_kit::test]
fn the_release_of_a_press_that_the_pane_took_for_itself_is_told_to_nobody(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7410, false);
    pane.print(cx, EVERY_KEY);
    let shift = || Modifiers { shift: true, ..Modifiers::none() };
    let alt = || Modifiers { alt: true, ..Modifiers::none() };
    // What the pane takes for itself is no key that the program was told of: the paging keys with Shift scroll the history, the keys of an input method that composes are its own, and Alt-F4 is the system's
    // (the pane leaves it alone). The release of each is no key's that the program was told of either, however the pane is when the key is let go.
    let rows = [
        ("Shift-PageUp scrolls the history", key("pageup", shift()), true, None),
        ("Shift-End goes to the newest row", key("end", shift()), true, None),
        ("Escape ends what an input method composes", key("escape", Modifiers::none()), true, Some("ni")),
        ("an input method declined a letter", typing("a", "a"), true, Some("ni")),
        ("Alt-F4 is the system's", key("f4", alt()), false, None),
    ];
    for (what, keystroke, by_the_pane, composing) in &rows {
        compose(&pane, cx, *composing);
        assert_eq!(press(&pane, cx, keystroke, false, false), *by_the_pane, "{what}: whether the pane takes the press");
        compose(&pane, cx, None);
        let before = sent(&pane, cx);
        assert!(!release(&pane, cx, keystroke), "{what}: the release is told to nobody");
        assert_eq!(sent(&pane, cx), before, "{what}: nothing was sent for the release");
    }
}

#[gpui_kit::test]
fn the_keys_that_the_pane_would_take_are_told_with_their_releases_when_the_program_has_the_screen(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7411, false);
    // The program is on the screen of its own, where it asks for its keyboard flags again (they are those of the screen): the paging keys are its own, with the release of each.
    pane.print(cx, "\x1b[?1049h");
    pane.print(cx, EVERY_KEY);
    let paging = key("pageup", Modifiers { shift: true, ..Modifiers::none() });
    assert!(press(&pane, cx, &paging, false, false), "the pane takes the press of a key that is the program's");
    assert!(release(&pane, cx, &paging), "and its release");
    let told = sent(&pane, cx);
    assert_eq!(told.len(), 2, "a press and a release, and these were: {told:?}");
    let (pressed, released) = (String::from_utf8_lossy(&told[0]).to_string(), String::from_utf8_lossy(&told[1]).to_string());
    assert!(!pressed.contains(":3"), "the first is the press: {pressed:?}");
    assert!(released.contains(":3"), "the second is the release: {released:?}");
}

#[gpui_kit::test]
fn a_dead_key_and_a_layout_switch_around_a_key_that_the_pane_takes_tell_the_program_of_the_keys_that_are_its_own_and_of_no_other(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7412, false);
    pane.print(cx, EVERY_KEY);
    let paging = key("pageup", Modifiers { shift: true, ..Modifiers::none() });
    assert!(!press(&pane, cx, &typing("^", "^"), false, true), "the dead key goes on to the text");
    assert!(!release(&pane, cx, &typing("^", "^")), "and its release is no key's");
    assert!(press(&pane, cx, &paging, false, false), "the pane scrolls");
    assert!(!release(&pane, cx, &paging), "and tells of no release");
    // The layout is switched: the key of `a` types `ф` (text), and then an `a` of English is told, with its release.
    assert!(!press(&pane, cx, &typing("a", "\u{444}"), false, false), "ф goes to the text");
    assert!(!release(&pane, cx, &typing("a", "a")), "and its release is no key's");
    assert!(press(&pane, cx, &typing("a", "a"), false, false), "an `a` of English is told");
    assert!(release(&pane, cx, &typing("a", "a")), "with its release");
    assert_eq!(sent(&pane, cx), vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn a_repeat_of_a_key_says_nothing_new_of_the_press_that_it_repeats(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7413, false);
    pane.print(cx, EVERY_KEY);
    let a = typing("a", "a");
    // A key that was told, and an input method that starts to compose while it is held: the repeat is the input method's, and the program was told of the press, so it is told of the release.
    assert!(press(&pane, cx, &a, false, false), "the press is told");
    compose(&pane, cx, Some("ni"));
    assert!(press(&pane, cx, &a, true, false), "the repeat is the input method's");
    compose(&pane, cx, None);
    assert!(release(&pane, cx, &a), "the release of a key that the program was told of");
    assert_eq!(sent(&pane, cx), vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec()]);
    // A key that the input method took, held down and let go: told to nobody, from its press to its release.
    compose(&pane, cx, Some("ni"));
    assert!(press(&pane, cx, &a, false, false), "the input method has the press");
    assert!(press(&pane, cx, &a, true, false), "and the repeat");
    compose(&pane, cx, None);
    assert!(!release(&pane, cx, &a), "and its release is told to nobody");
    assert_eq!(sent(&pane, cx).len(), 2, "nothing more was sent");
}
#[gpui_kit::test]
fn the_release_of_a_press_that_the_window_took_is_told_to_nobody(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7414, false);
    pane.print(cx, EVERY_KEY);
    let chord = key("j", Modifiers { control: true, shift: true, ..Modifiers::none() });
    // The window takes the press before the pane hears it, as a binding that runs a command does and as the wait of `Explain a shortcut` does (an interceptor of the app): no listener of the window is
    // given it, and its release comes to the pane that has the keyboard by then, with no press of its own.
    let wait = cx.update(|cx| {
        cx.intercept_keystrokes(|event, _, cx| {
            if event.keystroke.key == "j" {
                cx.stop_propagation();
            }
        })
    });
    assert!(press(&pane, cx, &chord, false, false), "the window takes the press");
    assert!(!release(&pane, cx, &chord), "and its release is told to nobody");
    let nothing = sent(&pane, cx);
    assert!(nothing.is_empty(), "nothing was sent for a key that the program never saw go down, and these were: {nothing:?}");
    // The same chord with nothing in the way is the pane's own: told, with its release.
    drop(wait);
    assert!(press(&pane, cx, &chord, false, false), "the pane takes the press");
    assert!(release(&pane, cx, &chord), "and its release");
    let told = sent(&pane, cx);
    assert_eq!(told.len(), 2, "a press and a release, and these were: {told:?}");
    assert!(!String::from_utf8_lossy(&told[0]).contains(":3") && String::from_utf8_lossy(&told[1]).contains(":3"), "the press, then the release: {told:?}");
}

#[gpui_kit::test]
fn a_press_that_the_pane_heard_keeps_its_release_when_the_window_takes_its_repeats(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7415, false);
    pane.print(cx, EVERY_KEY);
    let a = typing("a", "a");
    // A key that is held: the first press is the pane's, and an interceptor of the app takes the repeats (`key_repeat` does for Escape). The program was told of the press, so it is told of the release.
    let heard = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = heard.clone();
    let _repeats = cx.update(move |cx| {
        cx.intercept_keystrokes(move |event, _, cx| {
            if event.keystroke.key == "a" {
                seen.set(seen.get() + 1);
                if seen.get() > 1 {
                    cx.stop_propagation();
                }
            }
        })
    });
    assert!(press(&pane, cx, &a, false, false), "the press is the pane's");
    assert!(press(&pane, cx, &a, true, false), "and the window takes the repeat");
    assert!(release(&pane, cx, &a), "the release of a key that the program was told of");
    assert_eq!(sent(&pane, cx), vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn the_release_of_a_press_that_the_system_kept_is_told_to_nobody(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 7416, false);
    pane.print(cx, EVERY_KEY);
    // The system keeps a press for itself: the key that shows the Quick Terminal is registered with it (`RegisterHotKey`), and the Tab of Alt-Tab is the switcher's. The window is given the keyboard, and the release
    // comes to the pane with no press of its own: the app never heard the key go down, so a program that hears of releases is told of none, whatever the layout calls the key when it is let go of.
    for keystroke in [chord("t", None, true, true), key("tab", Modifiers { alt: true, ..Modifiers::none() }), typing("\u{445}", "\u{445}")] {
        assert!(!release(&pane, cx, &keystroke), "{keystroke:?}: the release of a press that the app never saw is told to nobody");
    }
    let nothing = sent(&pane, cx);
    assert!(nothing.is_empty(), "nothing was sent for keys that the program never saw go down, and these were: {nothing:?}");
    // The keys that are pressed in the pane are its own, told with their releases, two that overlap among them.
    let (chord_pressed, key_pressed) = (chord("q", None, true, true), typing("a", "a"));
    assert!(press(&pane, cx, &chord_pressed, false, false), "the pane takes the chord");
    assert!(press(&pane, cx, &key_pressed, false, false), "and a key that goes down while the chord is held");
    assert!(release(&pane, cx, &chord_pressed), "the release of the chord");
    assert!(release(&pane, cx, &key_pressed), "and of the key");
    let told = sent(&pane, cx);
    assert_eq!(told.len(), 4, "two presses and two releases, and these were: {told:?}");
    let words: Vec<String> = told.iter().map(|bytes| String::from_utf8_lossy(bytes).to_string()).collect();
    assert!(!words[0].contains(":3") && !words[1].contains(":3") && words[2].contains(":3") && words[3].contains(":3"), "the presses, then their releases: {words:?}");
}
