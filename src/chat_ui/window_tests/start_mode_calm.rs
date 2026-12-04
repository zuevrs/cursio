//! The mode that the agent begins in is told by the bar like any other: the access chip is always there for an agent with a mode. Since the adapter 0.101.0 a session of
//! Claude Code begins in `auto` (it began in `default` before, and still does where the model has no Auto or the person's settings turn it off), a value that the table of
//! levels has no level for, so the chip says the agent's own word `Auto`; `default` is the level Supervised. A mode picked is the chip's word, the one picked back is too,
//! and the chip is the one door to the mode for all of them (the menu of the model has no row for it, the owner's A933d). What is read is the frame of the adapter itself, `vendors/fixtures/claude.json` (read from
//! claude-agent-acp 0.102.0 on 2026-11-10), with the mode that is on said in turn. No agent runs: the Thread is told by hand.

use super::*;
use crate::testkit::chat_options::fixtures;

// (Mended with build305, the owner's A910, way C: the model's chip is in the card's row between the `+` and the voice, and the access chip is the foot line's.)
// (Mended to the new fact, the owner's A959, P2: with nothing written the voice is the round button in Send's place and there is no `chat-send`.)
const WITH_MODE: [&str; 4] = ["chat-attach", "chat-setting-model", "chat-voice", "chat-setting-mode"];

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// What the adapter says at `session/new`, as the Thread learns it, with `mode` the one that is on.
fn session_in(mode: &str) -> Event {
    let mut said: serde_json::Value = serde_json::from_str(include_str!("../../vendors/fixtures/claude.json")).expect("the fixture is JSON");
    let option = said["configOptions"].as_array_mut().and_then(|options| options.iter_mut().find(|option| option["id"] == "mode")).expect("the adapter offers a mode");
    option["currentValue"] = mode.into();
    Event::Settings { items: fixtures::learned(&said) }
}

/// The same for a model that has no Auto: the adapter does not offer the mode, and the session begins in `default`.
fn session_without_auto() -> Event {
    let mut said: serde_json::Value = serde_json::from_str(include_str!("../../vendors/fixtures/claude.json")).expect("the fixture is JSON");
    let option = said["configOptions"].as_array_mut().and_then(|options| options.iter_mut().find(|option| option["id"] == "mode")).expect("the adapter offers a mode");
    option["currentValue"] = "default".into();
    option["options"].as_array_mut().expect("the modes").retain(|mode| mode["value"] != "auto");
    Event::Settings { items: fixtures::learned(&said) }
}

/// One step of a hand, in an update of the window of its own.
fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

fn has_chip(boxes: &Boxes) -> bool {
    boxes.contains_key("chat-setting-mode") || boxes.contains_key("chat-opt-mode")
}

#[gpui_kit::test]
fn a_session_that_begins_in_auto_or_in_default_has_the_chip_of_its_mode_all_the_same_and_the_chip_is_the_way_to_it_and_the_menu_of_the_model_has_no_row(cx: &mut TestAppContext) {
    for (case, said) in [("auto, where the model has it", session_in("auto")), ("default, where it has not", session_without_auto())] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), said]);
        step(cx, handle, |window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert_eq!(assert_the_bar(&boxes, case), WITH_MODE, "{case}: the plus, the model, the access chip and the voice in Send's place");
            assert!(has_chip(&boxes), "{case}: the agent's own start is told like any other mode: {:?}", names_with(&boxes, "chat-"));
            // Mended for the owner's A933d: the chip is the one door to the mode, for the usual too, and the first menu has no row that says it again.
            click_on(window, cx, "chat-setting-model");
            let open = drawn_again(window, cx);
            assert!(!open.contains_key("chat-model-row-mode"), "{case}: the first menu has no second door to the mode: {:?}", names_with(&open, "chat-model-row-"));
            close_menu(window, cx);
            let modes = open_mode_menu(window, cx);
            assert!(!names_with(&modes, "chat-setting-mode-").is_empty(), "{case}: the chip opens the values of the mode: {:?}", names_with(&modes, "chat-"));
            close_menu(window, cx);
        });
    }
}

#[gpui_kit::test]
fn a_mode_that_a_person_picks_changes_the_chip_and_the_mode_that_the_session_began_in_picked_back_keeps_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), session_in("auto")]);
    step(cx, handle, |window, cx| {
        assert!(has_chip(&drawn_at(window, cx, 860.0)), "it begins in auto: the chip says Auto");
    });
    // Each of the other modes is a choice, and is seen as one, in the bar and in the row of the menu.
    // (The chip is there for all of them; what changes is its word and its picture.)
    for chosen in ["plan", "acceptEdits", "bypassPermissions"] {
        step(cx, handle, |window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[session_in(chosen)], cx));
            let boxes = drawn_at(window, cx, 860.0);
            assert_eq!(assert_the_bar(&boxes, chosen), WITH_MODE, "{chosen} was chosen, so it is told");
            assert_eq!(boxes["chat-opt-mode"], boxes["chat-setting-mode"], "{chosen}: and it keeps both its names");
        });
    }
    // Picked back to the one it began in: the chip stays (and the first menu has no row of the mode, the owner's A933d).
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[session_in("auto")], cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(assert_the_bar(&boxes, "auto again"), WITH_MODE, "{:?}", names_with(&boxes, "chat-"));
        assert!(has_chip(&boxes), "{:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-setting-model");
        assert!(!drawn_again(window, cx).contains_key("chat-model-row-mode"), "the mode is the chip's and no row's, for the usual too");
    });
    step(cx, handle, close_menu);
    // `default` is the agent's own word for nothing chosen, as it was before: the level Supervised, and the chip is there.
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[session_in("default")], cx));
        assert!(has_chip(&drawn_at(window, cx, 860.0)));
    });
}

#[gpui_kit::test]
fn a_session_that_a_profile_began_in_another_mode_keeps_its_chip_and_another_agents_auto_is_still_told(cx: &mut TestAppContext) {
    // A mode that was chosen at the start (`--mode acceptEdits` of a profile, a session that was left in a wide mode and is resumed) is seen from the first frame.
    // (One window at a time: the guard of the lock that a window holds is not let in twice by one test, so the first is let go before the second is made.)
    {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), session_in("bypassPermissions")]);
        step(cx, handle, |window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert!(boxes.contains_key("chat-setting-mode"), "a mode that was chosen is told, also when it is the first one the Thread hears: {:?}", names_with(&boxes, "chat-"));
        });
    }
    // `auto` is Claude Code's own start and no other agent's: Codex's older preset of that id, which a person picks, is told as it was.
    let preset = slash_setting("mode", "Approval Preset", "mode", "auto", &[("read-only", "Read Only"), ("auto", "Auto"), ("full-access", "Full Access")]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex"), Event::Settings { items: vec![preset] }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(boxes.contains_key("chat-setting-mode"), "Codex's `auto` is a choice: {:?}", names_with(&boxes, "chat-"));
    });
}
