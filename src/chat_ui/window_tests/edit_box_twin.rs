//! The box that edits his message as the TWIN of the field under the conversation (his A1037b and A1037f, 2026-11-20): the field's own fill, corner and edge (the edge is read in
//! `keyed_edge.rs`), the words where they stood in his message, and under the words ONE row of the field's own controls as in his picture of Cursor's box: the round `+`, the model's
//! chip, the voice where the field has it and the round arrow that says the words again. There is no Cancel: Escape closes the box, and a press away from it does where the words are as
//! the message was said. The chip WORKS: what it opens is the field's own menu, and a choice there is the field's own choice. No agent runs: the stand-in's record is what the window
//! told it (`said_so`).

use super::edit_and_revert::{click_named, the_edit_of, three_turns};
use super::keyed_edge::{card_at, settled};
use super::menus_and_slash::{drawn_again, names_with, slash_setting};
use super::model_agent_tabs::window_of;
use super::*;

/// An agent that lists two models and nothing else (the one list that its chip opens), the first of them in use.
pub(super) fn two_models(current: &str) -> Event {
    Event::Settings { items: vec![slash_setting("model", "Model", "model", current, &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1")])] }
}

/// An agent that lists the one model that it has.
pub(super) fn one_model() -> Event {
    Event::Settings { items: vec![slash_setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5")])] }
}

/// A press and a let-go of the left button at a place, and the frame after it: a press that is on no control, as a hand's is.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
    window.render_frame(cx);
}

/// A place that is away from the box and from every control: the corner of the window.
const AWAY: (f32, f32) = (3.0, 3.0);

/// What the Thread says its model is, as the agent last told it.
pub(super) fn threads_model(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).terminal.read(cx).chat().and_then(|log| log.setting_value("model").map(str::to_string))
}

/// What the chip of the field says, which is what the chip of the box says too: both are made from the same control (`ChatView::edit_model_chip`).
pub(super) fn chip_words(view: &Entity<ChatView>, cx: &mut App) -> Option<String> {
    view.update(cx, |view, cx| view.footer_frame(cx).setup.footer.model.map(|control| control.chip.to_string()))
}

/// A window of an agent that says `settings`, three turns old, with its first frames drawn at a width where the box has all its room.
pub(super) fn window_with(cx: &mut TestAppContext, settings: Event) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, impl Sized + use<>) {
    let (guard, handle, terminal, view, calm) = window_of(cx);
    terminal.update(cx, |terminal, cx| {
        terminal.hears(&three_turns(false), cx);
        terminal.hears(&[settings], cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.sync(cx));
        let _ = frames_of(window, cx);
    })
    .unwrap();
    (guard, handle, terminal, view, calm)
}

#[gpui_kit::test]
fn the_box_ends_in_one_row_of_the_fields_own_controls_and_has_no_cancel(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _calm) = window_with(cx, two_models("sonnet"));
    cx.update_window(handle, |_, window, cx| {
        let rest = frames_of(window, cx);
        let message = rest["msg-box-3"];
        click_named(window, cx, "msg-box-3");
        let open = settled(window, cx);
        let (card, words) = (open["msg-edit-box-3"], open["msg-edit-words-3"]);
        for name in ["msg-edit-attach-3", "msg-edit-model-3", "msg-edit-voice-3", "msg-edit-send-3"] {
            assert!(open.contains_key(name), "missing {name} in {:?}", open.keys().collect::<Vec<_>>());
        }
        assert!(!open.keys().any(|name| name.starts_with("msg-edit-cancel")), "there is no Cancel any more: {:?}", open.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
        let (attach, model, voice, send) = (open["msg-edit-attach-3"], open["msg-edit-model-3"], open["msg-edit-voice-3"], open["msg-edit-send-3"]);
        // ONE row, in the order of the field's bar, on one middle line: the `+`, the chip, and at the right the voice and the arrow.
        let middle = |at: (f32, f32, f32, f32)| at.1 + at.3 / 2.0;
        for (name, at) in [("model", model), ("voice", voice), ("send", send)] {
            assert!((middle(at) - middle(attach)).abs() <= 1.0, "the {name} is on the row of the `+`: {at:?} and {attach:?}");
        }
        assert!(attach.0 + attach.2 <= model.0 + 0.5 && model.0 + model.2 <= voice.0 + 0.5 && voice.0 + voice.2 <= send.0 + 0.5, "the `+`, the chip, the voice, the arrow: {attach:?} {model:?} {voice:?} {send:?}");
        // The controls stand where the field's stand: `field::SIDE_CONTROLS` from the card's edge on both sides, and a box of `slots::HEIGHT` for the `+` and of `SEND` for the arrow.
        assert!((attach.0 - (card.0 + field::SIDE_CONTROLS)).abs() <= 1.0, "the `+` is {} from the left edge of the box: {attach:?} in {card:?}", field::SIDE_CONTROLS);
        assert!(((card.0 + card.2) - (send.0 + send.2) - field::SIDE_CONTROLS).abs() <= 1.0, "the arrow is {} from the right edge of the box: {send:?} in {card:?}", field::SIDE_CONTROLS);
        assert!((attach.2 - slots::HEIGHT).abs() <= 0.5 && (send.2 - SEND).abs() <= 0.5, "the sizes of the field's own: {attach:?} {send:?}");
        // Under the words, `S2` from them, and `S2` over the bottom edge of the box.
        assert!(attach.1 >= words.1 + words.3 - EDIT_PAD_Y + S2 - 1.0, "the row is under the words: {attach:?} under {words:?}");
        assert!((card.1 + card.3 - (attach.1 + attach.3) - S2).abs() <= 1.5, "and {S2} over the bottom edge of the box: {attach:?} in {card:?}");
        // The box is the message and the row of controls under its words: its words did not move for it.
        assert!(((card.3 - message.3) - (S2 + slots::HEIGHT)).abs() <= 3.0, "the box is the card and the row of the field's controls: {card:?} for {message:?}");
        assert!((card.0 - message.0).abs() <= 1.5 && (card.2 - message.2).abs() <= 1.5, "the box stands where the message stood: {card:?} for {message:?}");
        // The words stand where they stood in his message: `user_box::TEXT_IN` from its edge across and `S2` down, which the text area's own padding (`EDIT_PAD_X`, `EDIT_PAD_Y`) is let out over.
        assert_eq!((EDIT_PAD_X, EDIT_PAD_Y), (10.0, 8.0), "what the kit's text area pads its words by (`Size::Medium`)");
        assert!((words.0 + EDIT_PAD_X - (message.0 + user_box::TEXT_IN)).abs() <= 1.5, "the words begin where the message's did: {words:?} for {message:?}");
        assert!((words.1 + EDIT_PAD_Y - (card.1 + S2)).abs() <= 0.5, "and as far down as the box's padding puts them: {words:?} in {card:?}");
        assert!((words.0 + words.2 - (card.0 + card.2 - user_box::TEXT_IN + EDIT_PAD_X)).abs() <= 0.5, "and as far across: {words:?} in {card:?}");
        assert_eq!(view.read(cx).draft(cx), "", "nothing was written under the conversation for it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_round_arrow_is_muted_with_nothing_to_say_and_lit_with_words_and_the_voice_and_the_plus_go_where_the_field_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _calm) = window_with(cx, two_models("sonnet"));
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-box-3");
        let theme = view.read(cx).theme;
        let disc = |open: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>, window: &Window| {
            let send = open["msg-edit-send-3"];
            let side = field::SEND_CIRCLE;
            card_at(window, (send.0 + (send.2 - side) / 2.0, send.1 + (send.3 - side) / 2.0, side, side)).map(|(fill, _)| fill)
        };
        let with_words = settled(window, cx);
        assert_eq!(disc(&with_words, window), Some(send_colours(theme, true, false).fill), "with words the arrow is lit, as the field's is");
        // Emptied, there is nothing to say: the arrow is the muted one and a press on it does nothing (it did not close the box, and it said nothing).
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("", window, cx));
        });
        let empty = settled(window, cx);
        assert_eq!(disc(&empty, window), Some(send_colours(theme, false, false).fill), "with nothing to say the arrow is the muted one");
        assert_ne!(send_colours(theme, true, false).fill, send_colours(theme, false, false).fill, "and the two differ");
        forget_told();
        click_named(window, cx, "msg-edit-send-3");
        assert!(the_edit_of(&view, cx).is_some(), "a press on the muted arrow leaves the box where it is");
        assert!(said_so().is_empty(), "and says nothing: {:?}", said_so());
        // The voice is the field's where dictation is on, and is not where it is off.
        assert!(empty.contains_key("msg-edit-voice-3"), "dictation is on: {:?}", empty.keys().collect::<Vec<_>>());
        crate::chat_ui::render::dictation_off_in_test(true);
        let off = settled(window, cx);
        assert!(!off.contains_key("msg-edit-voice-3"), "dictation is off: there is no voice: {:?}", off.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
        crate::chat_ui::render::dictation_off_in_test(false);
        // The `+` is for a Thread on this computer, as the field's is.
        assert!(empty.contains_key("msg-edit-attach-3"), "a Thread on this computer has the `+`");
        view.update(cx, |view, _| view.local = false);
        let far = settled(window, cx);
        assert!(!far.contains_key("msg-edit-attach-3"), "a Thread that runs on a far computer has no `+`, as its field has none: {:?}", far.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_plus_puts_files_on_the_box_and_on_no_other_field_and_each_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _calm) = window_with(cx, two_models("sonnet"));
    let (one, folder) = (a_file("kept.txt"), a_file("kept.txt").parent().unwrap().to_path_buf());
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-box-3");
        let files_of = |view: &Entity<ChatView>, cx: &App| view.read(cx).editing.as_ref().map(|edit| edit.files.clone());
        let nothing = (view.read(cx).editing.as_ref().map(|edit| edit.files.len()), view.read(cx).files.len());
        assert_eq!(nothing, (Some(0), 0), "the box opened with no files and so did the field");
        // What the dialog gave: a file once, the same file again, and a folder, which is no file.
        view.update(cx, |view, cx| view.edit_attach(3, &[one.clone(), one.clone(), folder], cx));
        assert_eq!(files_of(&view, cx), Some(vec![one.to_string_lossy().into_owned()]), "the file is on the box, once, and the folder is not");
        assert!(view.read(cx).files.is_empty(), "the field under the conversation has none of it");
        assert!(view.read(cx).draft(cx).is_empty(), "and no word of it");
        let drawn = settled(window, cx);
        assert!(drawn.contains_key("msg-edit-file-3-0"), "the box shows it as a card with the x that takes it off: {:?}", drawn.keys().filter(|name| name.starts_with("msg-edit")).collect::<Vec<_>>());
        // A box that is not the one that asked takes none (the dialog was asked from another, which has closed since).
        view.update(cx, |view, cx| view.edit_attach(6, &[a_file("other.txt")], cx));
        assert_eq!(files_of(&view, cx).map(|files| files.len()), Some(1), "another message's box was not the one that asked");
        // Taken off (the x of its card), it is gone, and the `+` is for the next.
        view.update(cx, |view, cx| view.edit_drop(0, cx));
        assert_eq!(files_of(&view, cx), Some(Vec::new()), "the x takes it off");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_away_leaves_a_box_that_was_not_changed_and_keeps_one_that_was_and_a_press_in_it_or_a_drag_out_of_it_leaves_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _calm) = window_with(cx, two_models("sonnet"));
    cx.update_window(handle, |_, window, cx| {
        // A press inside the box leaves nothing, nor does a drag that begins in its words and ends outside it (a selection of words).
        click_named(window, cx, "msg-box-3");
        let open = settled(window, cx);
        let card = open["msg-edit-box-3"];
        press_at(window, cx, card.0 + card.2 / 2.0, card.1 + 12.0);
        assert!(the_edit_of(&view, cx).is_some(), "a press in the box is no press away");
        let words = open["msg-edit-words-3"];
        window.drag(gpui_kit::point(px(words.0 + 14.0), px(words.1 + 20.0)), gpui_kit::point(px(AWAY.0), px(AWAY.1)), cx);
        assert!(the_edit_of(&view, cx).is_some(), "a drag that began in the words and ended away is a selection of them, and leaves nothing");
        // Not changed: a press away leaves the box, and the keyboard goes back to the field under the conversation, as Escape does.
        press_at(window, cx, AWAY.0, AWAY.1);
        assert_eq!(the_edit_of(&view, cx), None, "a press away from a box that was not changed leaves it");
        assert!(view.read(cx).focus.is_focused(window), "and the keyboard is back in the field under the conversation");
        // Changed: the press does nothing, so that a stray one does not take away what was written. Escape does, and what was written stays as the draft of that message.
        click_named(window, cx, "msg-box-3");
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second, better", window, cx));
        });
        let _ = settled(window, cx);
        press_at(window, cx, AWAY.0, AWAY.1);
        assert_eq!(the_edit_of(&view, cx).map(|edit| edit.1), Some("second, better".to_string()), "a press away from a box that was changed leaves it open, with its words");
        // Changed back to what he said, it is not changed: the next press away leaves it.
        view.update(cx, |view, cx| {
            let field = view.editing.as_ref().expect("open").field.clone();
            field.update(cx, |input, cx| input.set_value("second", window, cx));
        });
        let _ = settled(window, cx);
        press_at(window, cx, AWAY.0, AWAY.1);
        assert_eq!(the_edit_of(&view, cx), None, "the words are as he said them again, and a press away leaves the box");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_away_that_shuts_the_menu_of_the_boxs_chip_shuts_the_menu_and_leaves_the_box_for_the_next_press(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _calm) = window_with(cx, two_models("sonnet"));
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-box-3");
        let _ = settled(window, cx);
        click_named(window, cx, "msg-edit-model-3");
        let listed = drawn_again(window, cx);
        assert!(!names_with(&listed, "chat-setting-model-").is_empty(), "the chip of the box opened its list: {:?}", listed.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert!(the_edit_of(&view, cx).is_some(), "the box is open under its menu");
        press_at(window, cx, AWAY.0, AWAY.1);
    })
    .unwrap();
    // What the press sets going (the menu's `DismissEvent`, which the Thread hears when the update that sent it has ended) runs before the next look, as in every test of a press that shuts a menu.
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_again(window, cx);
        assert!(names_with(&shut, "chat-setting-model-").is_empty(), "the press shut the menu: {:?}", shut.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert!(the_edit_of(&view, cx).is_some(), "and it was the menu's press, not the box's: the box is where it was");
        press_at(window, cx, AWAY.0, AWAY.1);
        assert_eq!(the_edit_of(&view, cx), None, "the next press away leaves the box");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_plus_of_the_box_waits_for_no_folder_that_does_not_answer_and_the_files_that_answer_go_on_it(cx: &mut TestAppContext) {
    use crate::testkit::stuck_disk::{WAITED_HERE, hold_out, until_back};
    let (_guard, handle, terminal, view, _calm) = window_with(cx, two_models("sonnet"));
    // Two folders of this test's own: the stand-in for a folder that stops answering is a question that is out for its place and does not come back, so that no other test asks under it.
    let outer = crate::testkit::scratch::fresh("stall-edit");
    let (away, here) = (outer.join("away"), outer.join("here"));
    std::fs::create_dir_all(&away).unwrap();
    std::fs::create_dir_all(&here).unwrap();
    let (silent, fine) = (away.join("spec.md"), here.join("notes.md"));
    std::fs::write(&silent, "the words of spec.md").unwrap();
    std::fs::write(&fine, "the words of notes.md").unwrap();
    let place = crate::stuck_disk::place_of("attach", &away);
    let release = hold_out(&place);
    let before = WAITED_HERE.with(std::cell::Cell::get);
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "msg-box-3");
        // The dialog gave a file in the folder that does not answer (a real one, so a read that goes to the disk all the same would put it on the box) and one in a folder that does.
        view.update(cx, |view, cx| view.edit_attach(3, &[silent.clone(), fine.clone()], cx));
        let files = view.read(cx).editing.as_ref().map(|edit| edit.files.clone());
        assert_eq!(files, Some(vec![fine.to_string_lossy().into_owned()]), "the file that answers is on the box and the one in the folder that does not is not");
        let said = super::send_recovery::all_notes(&terminal, cx);
        assert!(said.iter().any(|text| text.contains("spec.md") && text.contains("took too long")), "the Thread says which file did not go: {said:?}");
        assert!(view.read(cx).files.is_empty(), "the field under the conversation has none of it");
    })
    .unwrap();
    let waited = WAITED_HERE.with(std::cell::Cell::get) - before;
    assert!(waited < crate::testkit::slack_below(std::time::Duration::from_secs(1), crate::stuck_disk::PATIENCE), "and nothing waited for the folder that does not answer: {waited:?}");
    release.send(()).unwrap();
    until_back(&place);
    // The folder answers: the same file, picked again, goes on the box, after the one that is there.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.edit_attach(3, std::slice::from_ref(&silent), cx));
        let files = view.read(cx).editing.as_ref().map(|edit| edit.files.clone());
        assert_eq!(files, Some(vec![fine.to_string_lossy().into_owned(), silent.to_string_lossy().into_owned()]), "the file goes on the box once the folder has answered");
    })
    .unwrap();
}
