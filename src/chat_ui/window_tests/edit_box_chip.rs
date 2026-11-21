//! The chip of the model in the box that edits his message WORKS (his A1037f, 2026-11-20): it is the field's own chip, made by the same function, so a press on it opens the field's own
//! menu, a choice there sets the model of the Thread exactly as the field's chip does (the Thread's model, the field's chip and the agent's own record say it), and the answer to the
//! words that are said again is asked of it. No agent runs: the stand-in's record is what the window told it (`said_so`).

use super::edit_and_revert::{click_named, the_edit_of};
use super::edit_box_twin::{chip_words, one_model, threads_model, two_models, window_with};
use super::keyed_edge::settled;
use super::menus_and_slash::{drawn_again, names_with};
use super::*;

#[gpui_kit::test]
fn the_chip_in_the_box_is_the_fields_own_and_a_choice_in_it_sets_the_threads_model_and_the_answer_is_asked_of_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _calm) = window_with(cx, two_models("sonnet"));
    // A Thread that runs on a far computer says its edit to the agent in the same breath (a cut, then the words), so that the stand-in's record shows what the answer is asked of.
    view.update(cx, |view, _| view.local = false);
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-box-3");
        let open = settled(window, cx);
        assert!(open.contains_key("msg-edit-model-3"), "the box has the chip: {:?}", open.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
        // Both chips are drawn, at two places (the field's and the box's): the box's is the field's chip made again, not a picture of it.
        crate::probe::start_counting_places();
        let _ = drawn_again(window, cx);
        let two: Vec<String> = crate::probe::names_at_two_places().into_iter().filter(|line| line.starts_with("chat-model-picker")).collect();
        assert_eq!(two.len(), 1, "the chip of the field and the chip of the box are two controls of one name: {two:?}");
        assert_eq!(threads_model(&view, cx), Some("sonnet".to_string()));
        forget_told();
        // A press on it opens the field's own menu (the list of this agent's models), and a choice in it is the field's own choice.
        click_named(window, cx, "msg-edit-model-3");
        let listed = drawn_again(window, cx);
        assert_eq!(names_with(&listed, "chat-setting-model-"), ["chat-setting-model-sonnet", "chat-setting-model-opus"], "the two models of the agent: {:?}", listed.keys().collect::<Vec<_>>());
        click_named(window, cx, "chat-setting-model-opus");
        let set = chat::Input::Set { id: "model".into(), value: "opus".into() };
        let chose = said_so();
        assert_eq!(chose.iter().filter(|input| **input == set).count(), 1, "the agent is asked to use the model once, as the field's chip asks it: {chose:?}");
        assert!(chose.iter().all(|input| matches!(input, chat::Input::Set { .. } | chat::Input::Note { .. })), "and nothing is said to the Thread by choosing: {chose:?}");
        assert!(the_edit_of(&view, cx).is_some(), "and the box is where it was, with its words");
        // The agent says it has it: the Thread's model is the one chosen, and the chip of the field says the same name that the chip of the box does.
        terminal.update(cx, |terminal, cx| terminal.hears(&[two_models("opus")], cx));
        let _ = settled(window, cx);
        assert_eq!(threads_model(&view, cx), Some("opus".to_string()), "the Thread's model is the one that was chosen in the box");
        let after = chip_words(&view, cx).expect("the chip of the field is drawn");
        assert!(after.contains("Opus") && !after.contains("Sonnet"), "the chip of the field says it too: {after:?}");
        // Sent, the cut and the words come to the agent AFTER the choice, and nothing sets the model back between: the answer is asked of the model that was chosen.
        click_named(window, cx, "msg-edit-send-3");
        let told = said_so();
        let chosen = told.iter().position(|input| *input == set);
        let cut = told.iter().position(|input| matches!(input, chat::Input::Truncate { keep: 3 }));
        let words = told.iter().position(|input| matches!(input, chat::Input::Say { text, .. } if text == "second"));
        let (Some(chosen), Some(cut), Some(words)) = (chosen, cut, words) else { panic!("the model, the cut and the words were all said: {told:?}") };
        assert!(chosen < cut && cut < words, "the model, then the cut, then the words: {told:?}");
        assert!(told.iter().all(|input| !matches!(input, chat::Input::Set { value, .. } if value != "opus")), "no other model was asked for: {told:?}");
        assert_eq!(threads_model(&view, cx), Some("opus".to_string()), "and the Thread is still at the model that was chosen");
        assert_eq!(the_edit_of(&view, cx), None, "the box is gone");
    })
    .unwrap();
}

/// What a press on a model chip brings onto the screen: the first menu, its side list and the rows of the list of models, by the names they are drawn under.
fn opened(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<String> {
    ["chat-model-menu", "chat-model-side", "chat-menu-model-", "chat-setting-model-"].into_iter().flat_map(|prefix| names_with(boxes, prefix)).collect()
}

/// In a window of an agent that says `settings`: what a press on the chip of the field opens (the box shut), put away as a hand does, with Escape, and then what a press on the chip of the
/// box opens. With what the two presses told the agent and whether the box was still open after the second.
fn what_the_two_chips_open(cx: &mut TestAppContext, settings: Event) -> (Vec<String>, Vec<String>, Vec<chat::Input>, bool) {
    let (_guard, handle, _terminal, view, _calm) = window_with(cx, settings);
    forget_told();
    let from_field = cx
        .update_window(handle, |_, window, cx| {
            click_named(window, cx, "chat-model-picker");
            opened(&drawn_again(window, cx))
        })
        .unwrap();
    // What a press sets going (a menu's `DismissEvent`) runs before the next look, as in every test of a menu that is shut.
    for _ in 0..4 {
        if cx.update_window(handle, |_, window, cx| opened(&drawn_again(window, cx))).unwrap().is_empty() {
            break;
        }
        cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| {
        assert!(opened(&drawn_again(window, cx)).is_empty(), "the field's menu is put away before the box is opened");
        click_named(window, cx, "msg-box-3");
        let open = settled(window, cx);
        assert!(open.contains_key("msg-edit-model-3"), "the chip is there, as the field's is: {:?}", open.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
        click_named(window, cx, "msg-edit-model-3");
        let from_box = opened(&drawn_again(window, cx));
        (from_field, from_box, said_so(), the_edit_of(&view, cx).is_some())
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_chip_of_the_box_opens_what_the_chip_of_the_field_opens_for_an_agent_with_a_choice_of_models(cx: &mut TestAppContext) {
    let (field, boxed, told, open) = what_the_two_chips_open(cx, two_models("sonnet"));
    assert!(field.iter().any(|name| name == "chat-setting-model-opus"), "the field's chip opens the list of the two models: {field:?}");
    assert_eq!(boxed, field, "the chip of the box opens the same");
    assert!(told.is_empty(), "opening it asks nothing of the agent: {told:?}");
    assert!(open, "and the box is where it was, with its words");
}

#[gpui_kit::test]
fn the_chip_of_the_box_opens_what_the_chip_of_the_field_opens_for_an_agent_with_one_model(cx: &mut TestAppContext) {
    // One model: the chip of the field opens the list of what the agent has, which is one row (`model_menu::opens`), so the chip of the box does.
    let (field, boxed, told, open) = what_the_two_chips_open(cx, one_model());
    assert!(field.iter().any(|name| name == "chat-setting-model-sonnet"), "the field's chip opens the list of the one model: {field:?}");
    assert_eq!(boxed, field, "the chip of the box opens the same");
    assert!(told.is_empty(), "opening it asks nothing of the agent: {told:?}");
    assert!(open, "and the box is where it was, with its words");
}

#[gpui_kit::test]
fn the_chip_of_the_box_opens_what_the_chip_of_the_field_opens_for_an_agent_that_lists_no_model(cx: &mut TestAppContext) {
    // Whatever the field's chip is for an agent that lists nothing (a label with no caret and no menu, unless something else of the agent's is set), the chip of the box is that.
    let (field, boxed, told, open) = what_the_two_chips_open(cx, Event::Settings { items: Vec::new() });
    assert_eq!(boxed, field, "the chip of the box opens the same as the field's, which is {field:?}");
    assert!(told.is_empty(), "and asks nothing of the agent: {told:?}");
    assert!(open, "and the box is where it was, with its words");
}
