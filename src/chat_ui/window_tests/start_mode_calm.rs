//! The mode that the agent begins in leaves nothing on the chip of the model, and any other mode leaves a quiet mark on it until it is set back (the owner's A1399: the mode is no
//! chip of the bar, its list is a row of the first menu of the model). Since the adapter 0.101.0 a session of Claude Code begins in `auto` (it began in `default` before, and
//! still does where the model has no Auto or the person's settings turn it off): both are the agent's own start. What is read is the frame of the adapter itself,
//! `vendors/fixtures/claude.json` (read from claude-agent-acp 0.102.0 on 2026-11-10), with the mode that is on said in turn. No agent runs: the Thread is told by hand.

use super::*;
use crate::testkit::chat_options::fixtures;

// (Mended to the new fact, the owner's A959, P2: with nothing written the voice is the round button in Send's place and there is no `chat-send`; and to the owner's A1399: the mode is no chip.)
const THE_BAR: [&str; 3] = ["chat-attach", "chat-setting-model", "chat-voice"];

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// What the adapter says at `session/new`, as the Thread learns it, with `mode` the one that is on.
fn session_in(mode: &str) -> Event {
    let mut said: serde_json::Value = serde_json::from_str(include_str!("../../../core/src/vendors/fixtures/claude.json")).expect("the fixture is JSON");
    let option = said["configOptions"].as_array_mut().and_then(|options| options.iter_mut().find(|option| option["id"] == "mode")).expect("the adapter offers a mode");
    option["currentValue"] = mode.into();
    Event::Settings { items: fixtures::learned(&said) }
}

/// The same for a model that has no Auto: the adapter does not offer the mode, and the session begins in `default`.
fn session_without_auto() -> Event {
    let mut said: serde_json::Value = serde_json::from_str(include_str!("../../../core/src/vendors/fixtures/claude.json")).expect("the fixture is JSON");
    let option = said["configOptions"].as_array_mut().and_then(|options| options.iter_mut().find(|option| option["id"] == "mode")).expect("the adapter offers a mode");
    option["currentValue"] = "default".into();
    option["options"].as_array_mut().expect("the modes").retain(|mode| mode["value"] != "auto");
    Event::Settings { items: fixtures::learned(&said) }
}

/// One step of a hand, in an update of the window of its own.
fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

/// Whether the chip of the model carries the quiet mark of a mode that is not the agent's own start; no chip of the mode stands in the bar whatever the mode is.
fn has_mark(boxes: &Boxes) -> bool {
    assert!(!boxes.contains_key("chat-setting-mode"), "the mode is no chip of the bar: {:?}", names_with(boxes, "chat-"));
    boxes.contains_key("chat-opt-mode-mark")
}

#[gpui_kit::test]
fn a_session_that_begins_in_auto_or_in_default_leaves_no_mark_and_the_row_of_the_mode_in_the_menu_of_the_model_is_the_way_to_its_list(cx: &mut TestAppContext) {
    for (case, said) in [("auto, where the model has it", session_in("auto")), ("default, where it has not", session_without_auto())] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), said]);
        step(cx, handle, |window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert_eq!(assert_the_bar(&boxes, case), THE_BAR, "{case}: the plus, the model and the voice in Send's place");
            assert!(!has_mark(&boxes), "{case}: the agent's own start leaves nothing: {:?}", names_with(&boxes, "chat-"));
            // Mended for the owner's A1399: the first menu has the row of the mode, for the usual too, and it is the way to the list.
            click_on(window, cx, "chat-setting-model");
            let open = drawn_again(window, cx);
            assert!(open.contains_key("chat-model-row-mode"), "{case}: the first menu has the row of the mode: {:?}", names_with(&open, "chat-model-row-"));
            click_on(window, cx, "chat-opt-mode");
            let modes = drawn_again(window, cx);
            assert!(!names_with(&modes, "chat-setting-mode-").is_empty(), "{case}: the row opens the values of the mode: {:?}", names_with(&modes, "chat-"));
            close_menu(window, cx);
        });
    }
}

#[gpui_kit::test]
fn a_mode_that_a_person_picks_leaves_a_mark_on_the_chip_of_the_model_and_the_mode_that_the_session_began_in_picked_back_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), session_in("auto")]);
    step(cx, handle, |window, cx| {
        assert!(!has_mark(&drawn_at(window, cx, 860.0)), "it begins in auto: nothing is marked");
    });
    // Each of the other modes is a choice, and is seen as one: the bar is the same and the chip of the model carries the mark.
    for chosen in ["plan", "acceptEdits", "bypassPermissions"] {
        step(cx, handle, |window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[session_in(chosen)], cx));
            let boxes = drawn_at(window, cx, 860.0);
            assert_eq!(assert_the_bar(&boxes, chosen), THE_BAR, "{chosen} was chosen, so it is told");
            assert!(has_mark(&boxes), "{chosen}: the chip of the model carries the mark: {:?}", names_with(&boxes, "chat-"));
        });
    }
    // Picked back to the one it began in: the mark goes, and the row of the mode in the first menu stays.
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[session_in("auto")], cx));
        let boxes = drawn_at(window, cx, 860.0);
        assert_eq!(assert_the_bar(&boxes, "auto again"), THE_BAR, "{:?}", names_with(&boxes, "chat-"));
        assert!(!has_mark(&boxes), "{:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-setting-model");
        assert!(drawn_again(window, cx).contains_key("chat-model-row-mode"), "the mode is a row of the first menu, for the usual too");
    });
    step(cx, handle, close_menu);
    // `default` is the agent's own word for nothing chosen, as it was before: it leaves nothing.
    step(cx, handle, |window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[session_in("default")], cx));
        assert!(!has_mark(&drawn_at(window, cx, 860.0)));
    });
}

#[gpui_kit::test]
fn a_session_that_a_profile_began_in_another_mode_has_its_mark_and_another_agents_auto_is_still_told(cx: &mut TestAppContext) {
    // A mode that was chosen at the start (`--mode acceptEdits` of a profile, a session that was left in a wide mode and is resumed) is seen from the first frame.
    // (One window at a time: the guard of the lock that a window holds is not let in twice by one test, so the first is let go before the second is made.)
    {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Claude Code"), session_in("bypassPermissions")]);
        step(cx, handle, |window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert!(has_mark(&boxes), "a mode that was chosen is told, also when it is the first one the Thread hears: {:?}", names_with(&boxes, "chat-"));
        });
    }
    // `auto` is Claude Code's own start and no other agent's: Codex's older preset of that id, which a person picks, is told as it was.
    let preset = slash_setting("mode", "Approval Preset", "mode", "auto", &[("read-only", "Read Only"), ("auto", "Auto"), ("full-access", "Full Access")]);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, vec![hello("Codex"), Event::Settings { items: vec![preset] }]);
    step(cx, handle, |window, cx| {
        let boxes = drawn_at(window, cx, 860.0);
        assert!(has_mark(&boxes), "Codex's `auto` is a choice: {:?}", names_with(&boxes, "chat-"));
    });
}
