//! Cursor Agent's model that it lists twice (`claude-4.5-sonnet` and `claude-4.5-sonnet-thinking`), as the menu of the model's chip draws it:
//! ONE row for the model in the list of models and, in the list of `Effort`, an Off and an On whose press asks the agent for the one id or
//! the other. `chat_options::footer` makes the pair of the two ids (its own tests are `chat_options/cursor_pairs_tests.rs`), the engine
//! carries them as two values of one option (`acp/tests/cursor_pairs.rs`), and this is what the window does with them. No agent runs: what
//! the window says goes to `said_so`, and the answers that the engine would give are told to the pane by hand, in the order the engine
//! tells them.

use super::*;

const WHO: &str = "Cursor Agent";
const BASE: &str = "claude-4.5-sonnet";
const TWIN: &str = "claude-4.5-sonnet-thinking";

/// The models that Cursor Agent lists, `current` in use: one that is listed twice and one that is not.
fn cursor_models(current: &str) -> chat::Setting {
    models_of(&[("", BASE, "Claude 4.5 Sonnet", ""), ("", TWIN, "Claude 4.5 Sonnet Thinking", ""), ("", "gpt-5.2", "GPT-5.2", "")], current)
}

/// The name that a script knows the row of a model by.
fn row_of(value: &str) -> String {
    format!("chat-setting-model-{}", crate::probe::slug(value, || "value".to_string()))
}

/// The name of the brain that stands after the name of a model that thinks.
fn brain_of(value: &str) -> String {
    format!("chat-menu-model-{}-brain", crate::probe::slug(value, || "value".to_string()))
}

fn set(value: &str) -> chat::Input {
    chat::Input::Set { id: "model".into(), value: value.into() }
}

/// The pair as the list of `Effort` has it, Off first and On second: whether On is the one that is lit, and the value that a press on the
/// other of the two asks for.
fn pair_of(model: &crate::chat_options::ModelControl) -> (bool, String) {
    let on = model.levels[1].current;
    (on, model.levels[usize::from(!on)].value.clone())
}

/// What the window reads of the settings that the pane holds now, as the chip and the menu are drawn from them.
fn model_now(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> crate::chat_options::ModelControl {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        crate::chat_options::footer(&log.who, &log.settings).model.expect("a model chip")
    })
}

#[gpui_kit::test]
fn the_list_of_models_has_one_row_for_a_model_that_is_listed_twice_and_the_list_of_effort_has_an_off_and_an_on(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let items = vec![cursor_models(BASE)];
    let boxes = menu_boxes(cx, handle, &terminal, &view, WHO, &items, 0);
    // The models in the order of the list, the twin among them with no row of its own, and nothing under them: the pair is not a row of
    // this list any more, the list of Effort has it.
    assert_eq!(names_with(&boxes, "chat-setting-model-"), [row_of(BASE), row_of("gpt-5.2")], "{boxes:?}");
    assert!(!boxes.contains_key(&row_of(TWIN)), "the twin has no row: {boxes:?}");
    for gone in ["chat-setting-model-switch", "chat-menu-model-switch-title", "chat-level-slider", "chat-level-track", "chat-model-thinking"] {
        assert!(!boxes.contains_key(gone), "{gone} is drawn: {boxes:?}");
    }
    // The model that has a thinking id has the brain after its name, and one that has none does not.
    assert!(boxes.contains_key(&brain_of(BASE)), "{boxes:?}");
    assert!(!boxes.contains_key(&brain_of("gpt-5.2")), "{boxes:?}");
    // The first menu says Effort is Off, and the chip says the model, and how much it thinks.
    assert!(boxes.contains_key("chat-model-row-effort") && boxes.contains_key("chat-model-row-model"), "{boxes:?}");
    let model = model_now(&terminal, cx);
    assert_eq!((model.chip.as_str(), model.level.as_deref()), ("Claude 4.5 Sonnet", Some("Thinking off")));
    // The list of Effort: an Off and an On, one line each, a finger high, and the one in use is the one that is checked.
    let effort = cx.update_window(handle, |_, window, cx| open_part(window, cx, "effort")).unwrap();
    assert_eq!(names_with(&effort, "chat-setting-model-"), [row_of(BASE), row_of(TWIN)], "Off is the model's own id, On the one with thinking: {effort:?}");
    for row in [row_of(BASE), row_of(TWIN)] {
        let there = effort[&row];
        assert!(there.3 >= crate::controls::HIT && (there.3 - crate::controls::MENU_ROW).abs() <= 0.5, "{row} is {} high, a finger needs {}", there.3, crate::controls::HIT);
    }
    assert!(!effort.contains_key("chat-menu-model-switch-title") && !effort.contains_key("chat-model-levels-note"), "no switch, and no note: the agent says none: {effort:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_model_that_has_no_twin_gets_no_switch_and_no_label_of_thinking(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // (the list, how many rows it has): the one in use is a model that is not listed twice, though another is, or no model in the list
    // has a twin, or the only thinking id is one whose model is not in the list and stands as the row it is.
    let lists = [
        (cursor_models("gpt-5.2"), 2),
        (models_of(&[("", "alpha", "Alpha", ""), ("", "beta", "Beta", "")], "alpha"), 2),
        (models_of(&[("", "alpha", "Alpha", ""), ("", "beta-thinking", "Beta Thinking", "")], "beta-thinking"), 2),
    ];
    for (setting, rows) in lists {
        let current = setting.current.clone();
        let boxes = menu_boxes(cx, handle, &terminal, &view, WHO, &[setting], 0);
        for gone in ["chat-setting-model-switch", "chat-menu-model-switch-title", "chat-model-thinking", "chat-level-slider", "chat-level-track"] {
            assert!(!boxes.contains_key(gone), "{gone} is drawn with {current} in use: {boxes:?}");
        }
        assert_eq!(names_with(&boxes, "chat-setting-model-").len(), rows, "{current}: {boxes:?}");
        assert!(model_now(&terminal, cx).levels.is_empty(), "{current}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    }
}

#[gpui_kit::test]
fn the_other_level_asks_for_the_other_id_and_for_nothing_else_both_ways_and_shuts_the_menu(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // Off asks for the id of the model with thinking on, and on asks for the model's own id.
    for (lit, other) in [(BASE, TWIN), (TWIN, BASE)] {
        let items = vec![cursor_models(lit)];
        menu_boxes(cx, handle, &terminal, &view, WHO, &items, 0);
        let model = model_now(&terminal, cx);
        assert_eq!(model.level.as_deref(), Some(if lit == TWIN { "Thinking on" } else { "Thinking off" }), "{lit}");
        let (on, next) = pair_of(&model);
        assert_eq!((on, next.as_str()), (lit == TWIN, other), "{lit}: what the list says and what the press on the other level asks for");
        let effort = cx.update_window(handle, |_, window, cx| open_part(window, cx, "effort")).unwrap();
        assert!(effort.contains_key(&row_of(other)), "{lit}: the other level is a row of the list: {effort:?}");
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            click_on(window, cx, &row_of(other));
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            assert_eq!(said_so(), [set(other)], "{lit}: a press is the other id, and no other thing is said");
            let shut = drawn_again(window, cx);
            assert!(!shut.contains_key("chat-model-menu") && !shut.contains_key(&row_of(other)), "{lit}: and the menu is shut, both of it: {shut:?}");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_press_on_the_row_in_use_asks_for_the_id_in_use_and_a_press_on_another_asks_for_that_model_with_thinking_off(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // (the id in use, the row that is pressed, what it asks for)
    let cases = [
        // Thinking is on: the row of the model is named for the id in use, and pressing it does not turn thinking off behind a back.
        (TWIN, row_of(TWIN), TWIN),
        (TWIN, row_of("gpt-5.2"), "gpt-5.2"),
        (BASE, row_of(BASE), BASE),
        // Another model is in use: the pair's row asks for the model with thinking off, as a press on any model asks for the model.
        ("gpt-5.2", row_of(BASE), BASE),
    ];
    for (lit, pressed, asks) in cases {
        let items = vec![cursor_models(lit)];
        let boxes = menu_boxes(cx, handle, &terminal, &view, WHO, &items, 0);
        assert!(boxes.contains_key(&pressed), "{lit}: {pressed} is a row of the menu: {boxes:?}");
        cx.update_window(handle, |_, window, cx| {
            forget_told();
            click_on(window, cx, &pressed);
        })
        .unwrap();
        assert_eq!(said_so(), [set(asks)], "{lit}: a press on {pressed}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    }
}

#[gpui_kit::test]
fn a_thinking_that_the_agent_refuses_takes_the_level_back_and_the_agents_words_stand_in_the_note_of_the_thread(cx: &mut TestAppContext) {
    // The engine takes an id at once and, when the agent says no, puts the old one back and adds a red note to the end of the Thread
    // (`changed` in `acp/engine/session.rs`: `{id} did not change to {value}: {the agent's words}`). A list of levels has no words of its
    // own to say them under: the note is where they are, and the model that the Thread had is the one it keeps.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let tell = |cx: &mut TestAppContext, events: Vec<Event>| cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
    menu_boxes(cx, handle, &terminal, &view, WHO, &[cursor_models(BASE)], 0);
    cx.update_window(handle, |_, window, cx| open_part(window, cx, "effort")).unwrap();
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        click_on(window, cx, &row_of(TWIN));
    })
    .unwrap();
    assert_eq!(said_so(), [set(TWIN)], "the press asks for the model with thinking on");
    // The engine takes it at once: the chip says so, and nothing is said of a refusal.
    tell(cx, vec![Event::Settings { items: vec![cursor_models(TWIN)] }]);
    assert_eq!(model_now(&terminal, cx).level.as_deref(), Some("Thinking on"));
    assert!(cx.update(|cx| notes(&terminal, cx)).is_empty());
    // The agent says no: the settings go back, and the note of the engine comes after them.
    let words = format!("model did not change to {TWIN}: not on your plan");
    tell(cx, vec![Event::Settings { items: vec![cursor_models(BASE)] }, Event::Note { text: words.clone(), bad: true }]);
    let model = model_now(&terminal, cx);
    assert_eq!((model.chip.as_str(), model.level.as_deref()), ("Claude 4.5 Sonnet", Some("Thinking off")), "the Thread keeps the model it had");
    let (on, next) = pair_of(&model);
    assert_eq!((on, next.as_str()), (false, TWIN), "Off is lit again, and another press on On asks again");
    assert_eq!(cx.update(|cx| notes(&terminal, cx)), [words], "the agent's words are in the Thread, once");
    // The window draws the chip and the menu of that: no words of a track, and the models are the rows they were.
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-level-refusal") && !boxes.contains_key("chat-level-track"), "{boxes:?}");
        assert!(!boxes.contains_key("chat-model-menu"), "the menu was shut by the press: {boxes:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_commands_of_the_thread_take_the_pair_as_the_menu_does(cx: &mut TestAppContext) {
    let hello = Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    let (_guard, handle, terminal, view) = slash_window(cx, vec![hello, Event::Settings { items: vec![cursor_models(BASE)] }]);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/model", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).draft(cx), "/model ", "the command asks which, and is not run");
        // The models, one for the pair, and then how much they think, which is Off and On.
        assert_eq!(view.read(cx).offers().unwrap().0, ["Claude 4.5 Sonnet", "GPT-5.2", "Off", "On"]);
        assert!(said_so().is_empty());
        // On is the model with thinking on, and the Thread says what was set in the words of the level.
        view.update(cx, |view, cx| view.offer_accept(Some(3), window, cx));
        assert_eq!(said_so(), [set(TWIN)]);
    })
    .unwrap();
    assert_eq!(cx.update(|cx| quiet_notes(&terminal, cx)), ["Thinking set to On."]);
    // The command of thinking alone lists the two levels, and the one in use is lit.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: vec![cursor_models(TWIN)] }], cx)));
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/thinking", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).offers().unwrap().0, ["Off", "On"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(said_so(), [set(BASE)], "Off is the model's own id");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_is_gone_back_to_shows_the_pair_with_the_level_it_was_on(cx: &mut TestAppContext) {
    // `session/load` says the options of the session, and its model is the id that the session was left on: the level is read from it.
    let said = vec![
        Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: true, session: Some("sess-9".into()) },
        Event::Resumed { loaded: true, told: 5 },
        Event::Settings { items: vec![cursor_models(TWIN)] },
    ];
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    let model = model_now(&terminal, cx);
    assert_eq!((model.chip.as_str(), model.level.as_deref()), ("Claude 4.5 Sonnet", Some("Thinking on")));
    assert_eq!(model.rows.len(), 2, "the model and the one that is not listed twice");
    let (on, next) = pair_of(&model);
    assert_eq!((on, next.as_str()), (true, BASE));
    // The menu, opened from the chip, has the same: one row for the model, lit, in the list of models, and in the list of Effort the Off
    // that asks for the model's own id.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.click(("setting", 0usize), cx);
        window.render_frame(cx);
        let models = open_part(window, cx, "model");
        assert_eq!(names_with(&models, "chat-setting-model-"), [row_of(TWIN), row_of("gpt-5.2")], "{models:?}");
        let effort = open_part(window, cx, "effort");
        assert_eq!(names_with(&effort, "chat-setting-model-"), [row_of(BASE), row_of(TWIN)], "{effort:?}");
        forget_told();
        click_on(window, cx, &row_of(BASE));
        assert_eq!(said_so(), [set(BASE)]);
    })
    .unwrap();
}
