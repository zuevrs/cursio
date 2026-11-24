//! Which button of an ask says which key (`b2060`, N04), and that every cap reads on its button in every look. What the window draws and what the keys do
//! are in `window_tests/ask_key_hints.rs`.

use super::key_hints::{Key, Under, cap_colours, key_of, room_for};
use super::*;
use crate::chat::{Ask, AskKind};
use crate::theme::contrast;

/// A permission with the three buttons of an agent that offers `Always allow` and a refusal: Always, Reject and Allow, in that order.
fn permission() -> Spec {
    let ask = Ask {
        id: 1,
        what: AskKind::Permission,
        title: "cargo test".to_string(),
        details: Vec::new(),
        offers: vec!["Allow once".to_string(), "Allow always".to_string(), "Reject".to_string()],
        shape: chat::Shape::default(),
        answer: None,
    };
    spec_of(&ask, "", None, None)
}

#[test]
fn reject_and_skip_say_escape_and_the_button_that_sends_says_return() {
    let spec = permission();
    let draft = Draft::default();
    assert_eq!(key_of(Act::Reject, &spec, &draft, false), Some(Key::Esc), "Reject says Escape with no key used yet");
    assert_eq!(key_of(Act::Reject, &spec, &draft, true), Some(Key::Esc), "and while the ring is drawn");
    assert_eq!(key_of(Act::Skip, &spec, &draft, false), Some(Key::Esc), "Skip says Escape");
    assert_eq!(key_of(Act::Send, &spec, &draft, false), Some(Key::Return), "the button that sends says Return, able to send or not (it is dim then)");
    // What is not a button of the foot says nothing.
    for act in [Act::Row(0), Act::Shut(true), Act::Step(1), Act::WholeCode(true)] {
        assert_eq!(key_of(act, &spec, &draft, true), None, "{act:?}");
    }
}

#[test]
fn the_card_that_asks_to_sign_in_says_no_escape_where_it_has_no_button_for_it() {
    let signing_in = Ask {
        id: 7,
        what: AskKind::Question,
        title: "pi is not signed in".to_string(),
        details: Vec::new(),
        offers: vec!["Sign in in a terminal".to_string(), "API key".to_string()],
        shape: chat::Shape { sign_in: true, ..chat::Shape::default() },
        answer: None,
    };
    let spec = spec_of(&signing_in, "", None, None);
    assert_eq!(key_of(Act::Skip, &spec, &Draft::default(), true), None, "no Skip button, so no cap for it");
}

#[test]
fn return_is_said_by_the_button_the_keyboard_is_on_and_by_none_before_the_keyboard_was_used() {
    let spec = permission();
    assert_eq!(spec.permit_acts(), [Act::Always, Act::Reject, Act::Allow], "the order that the cursor walks");
    let mut draft = Draft::default();
    // The card came up under the keyboard and nothing was used in it: Return answers nothing, so no button says it, wherever the cursor is.
    for cursor in [None, Some(0), Some(1), Some(2)] {
        draft.cursor = cursor;
        for act in [Act::Always, Act::Allow] {
            assert_eq!(key_of(act, &spec, &draft, false), None, "{act:?} with the cursor at {cursor:?} and the keyboard not used");
        }
    }
    // Used: the button that the cursor is on says Return, and no other does. MENDED to the new fact (b3605): `Always allow` has a key of its own, Shift and Return, which it says
    // where the cursor is elsewhere; it was said by no key then.
    for (cursor, on) in [(0, Act::Always), (2, Act::Allow)] {
        draft.cursor = Some(cursor);
        assert_eq!(key_of(Act::Allow, &spec, &draft, true), (on == Act::Allow).then_some(Key::Return), "Allow with the cursor at {cursor}");
        let always = if on == Act::Always { Key::Return } else { Key::ShiftReturn };
        assert_eq!(key_of(Act::Always, &spec, &draft, true), Some(always), "Always with the cursor at {cursor}");
    }
    // On `Reject` Return says nothing new: Reject says Escape already. `Always allow` still says its own key.
    draft.cursor = Some(1);
    assert_eq!(key_of(Act::Allow, &spec, &draft, true), None);
    assert_eq!(key_of(Act::Always, &spec, &draft, true), Some(Key::ShiftReturn));
}

#[test]
fn every_cap_reads_on_its_button_in_every_look() {
    let mut misses = String::new();
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        for (under, name) in [(Under::Primary, "primary"), (Under::Quiet, "quiet"), (Under::Ghost, "ghost")] {
            let (ink, fill) = cap_colours(theme, under);
            let got = contrast(over(ink, fill), fill);
            if got < READABLE {
                misses.push_str(&format!("{:<18} {name}: {got:.2}:1 (least {READABLE})\n", scheme.name));
            }
        }
    }
    assert!(misses.is_empty(), "the cap of a key cannot be read on its button (look, button, contrast):\n{misses}");
}

#[test]
fn a_cap_stands_off_the_fill_of_its_button_and_of_its_pointed_and_pressed_states() {
    let mut flat = String::new();
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        // A step of a tone: 1.05 to 1 is the least that the eye tells (the design's own washes are about 1.1).
        let apart = |cap: gpui_kit::Hsla, other: gpui_kit::Hsla| contrast(cap, other) >= 1.05;
        let (_, on_primary) = cap_colours(theme, Under::Primary);
        let fills = design::primary(&theme);
        if !apart(on_primary, fills.fill) || !apart(on_primary, fills.hover) {
            flat.push_str(&format!("{:<18} primary: the cap is the colour of the button or of its pointed state\n", scheme.name));
        }
        let (_, on_quiet) = cap_colours(theme, Under::Quiet);
        let button = [lit(theme, SELECTED_STEP), lit(theme, PRESSED_STEP), lit(theme, 0.20)];
        if button.iter().any(|fill| !apart(on_quiet, *fill)) {
            flat.push_str(&format!("{:<18} quiet: the cap is the colour of the button or of its states\n", scheme.name));
        }
    }
    assert!(flat.is_empty(), "a cap that is the colour of its button is no cap:\n{flat}");
}

#[test]
fn a_cap_of_more_signs_asks_for_more_room_and_one_of_three_or_fewer_asks_the_same_as_any_other() {
    // One sign, two signs and the word of Escape fit the room that a cap was given; the words of a PC's chord (`Shift+Enter`) are longer and the line is told so.
    assert_eq!(room_for(Key::Return.cap()), room_for(Key::Esc.cap()));
    assert_eq!(room_for("ab"), room_for(Key::Esc.cap()));
    assert!(room_for("Shift+Enter") > room_for(Key::Esc.cap()), "a cap that writes a chord in words takes more room than one sign");
}
