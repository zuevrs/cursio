//! A choice in the first menu while the Thread has a draft in its field: Return and a press end the menu and leave the draft, the caret and the keyboard where they were, with nothing sent; with
//! Shift held the model is chosen once and the menu stays for the levels and the mode that are chosen next, and Escape ends it. Shift and Return in the Thread's own field is the field's, with
//! the menu open or not (`ModelMenu::keep_the_next`, `AgentTabs::press`). No agent runs: what the Thread says to its agent is recorded by the window's tests.

use super::menus_and_slash::{close_menu, names_with};
use super::model_agent_tabs::{click, opened, press, seen, settled, tell, three_ready, window_of};
use super::*;

const DRAFT: &str = "a draft that stays where it is";
const BEFORE_CARET: &str = "a draft that";

/// The Thread's field holds the draft with the caret inside it and has the keyboard, and nothing has been said to the agent yet.
fn with_a_draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, caret: Position) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(DRAFT.to_string(), window, cx);
                input.set_cursor_position(caret, window, cx);
                input.focus(window, cx);
            });
            view.empty = false;
        });
    })
    .unwrap();
    forget_told();
}

/// A file goes along with the draft, as a person attaches one: its path.
fn with_a_file(cx: &mut TestAppContext, view: &Entity<ChatView>, name: &str) -> PathBuf {
    let path = a_file(name);
    view.update(cx, |view, cx| view.attach(std::slice::from_ref(&path), cx));
    path
}

/// The files that go along with the next message.
fn attached(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    view.update(cx, |view, _| view.attached())
}

/// What the field holds, where its caret is, and whether it has the keyboard.
fn field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (String, Position, bool) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        let keyboard = gpui_kit::Focusable::focus_handle(&composer, cx).is_focused(window);
        let state = composer.read(cx);
        (state.value().to_string(), state.cursor_position(), keyboard)
    })
    .unwrap()
}

/// Where the keyboard is: in the Thread's field, in the field that heads the menu (`ChatView::model_search`), or in neither (the card's own handle).
fn keys_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (bool, bool) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        let in_field = gpui_kit::Focusable::focus_handle(&composer, cx).is_focused(window);
        let in_search = view.read(cx).model_search.as_ref().and_then(gpui_kit::WeakEntity::upgrade).is_some_and(|field| field.read(cx).focus.is_focused(window));
        (in_field, in_search)
    })
    .unwrap()
}

/// A click with Shift held, as a hand makes it to choose and stay.
fn click_with_shift(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let position = gpui_kit::point(px(x), px(y));
        let shift = gpui_kit::Modifiers { shift: true, ..gpui_kit::Modifiers::none() };
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: shift, click_count: 1, first_mouse: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: shift, click_count: 1 }), cx);
        // The hand lets the Shift key go: the window keeps the modifiers of the last event it had, and a key pressed later is not a Shift key.
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
}

/// Words typed while the menu is open go into its search, and the row they light is lit by a step that is deferred: it is done before the next key.
fn typed_in_the_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(words, window, cx))).unwrap();
    cx.run_until_parked();
}

fn set(value: &str) -> chat::Input {
    chat::Input::Set { id: "model".into(), value: value.into() }
}

#[gpui_kit::test]
fn a_press_or_return_on_a_model_ends_the_menu_and_leaves_the_draft_the_caret_and_the_keyboard_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let file = with_a_file(cx, &view, "notes.txt");
    let files = attached(cx, &view);
    assert_eq!(files.len(), 1, "the file is attached: {files:?}");
    for way in ["a press", "Return"] {
        with_a_draft(cx, handle, &view, end_of(BEFORE_CARET));
        let before = field(cx, handle, &view);
        assert_eq!(before, (DRAFT.to_string(), end_of(BEFORE_CARET), true), "{way}: the field is set up as a person leaves it");
        settled(cx, handle);
        opened(cx, handle, &terminal, &view);
        forget_told();
        if way == "a press" {
            click(cx, handle, "chat-setting-model-sonnet");
        } else {
            typed_in_the_menu(cx, handle, &view, "son");
            press(cx, handle, "enter");
        }
        let after = seen(cx, handle);
        assert!(!after.contains_key("chat-model-menu"), "{way}: the menu is done: {:?}", names_with(&after, "chat-model"));
        assert_eq!(said_so(), [set("sonnet")], "{way}: the agent is told once what was chosen, and nothing is sent");
        assert_eq!(field(cx, handle, &view), before, "{way}: the draft and the caret are as they were, and the keyboard is in the field again");
        assert_eq!(attached(cx, &view), files, "{way}: the file still goes along");
    }
    std::fs::remove_file(&file).ok();
}

#[gpui_kit::test]
fn shift_with_a_press_or_with_return_chooses_once_and_the_menu_stays_until_escape(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let file = with_a_file(cx, &view, "plan.txt");
    let files = attached(cx, &view);
    with_a_draft(cx, handle, &view, end_of(BEFORE_CARET));
    let before = field(cx, handle, &view);
    settled(cx, handle);
    opened(cx, handle, &terminal, &view);
    forget_told();
    click_with_shift(cx, handle, "chat-setting-model-sonnet");
    let after = seen(cx, handle);
    assert!(after.contains_key("chat-model-menu"), "Shift and a press: the menu stays: {:?}", names_with(&after, "chat-model"));
    assert_eq!(said_so(), [set("sonnet")], "and the agent is told once");
    // The press took the keyboard to the card's own handle, as every press in the card does, and it is given back to the field of the menu, where it was: what is typed next is searched.
    assert_eq!(keys_at(cx, handle, &view), (false, true), "after Shift and a press the keyboard is in the field of the menu, not the Thread's (in the Thread's field, in the menu's)");
    // Shift and Return on the row that the words light.
    typed_in_the_menu(cx, handle, &view, "haiku");
    let kept = press(cx, handle, "shift-enter");
    assert!(kept.contains_key("chat-model-menu"), "Shift and Return: the menu stays: {:?}", names_with(&kept, "chat-model"));
    assert_eq!(said_so(), [set("sonnet"), set("haiku")], "one choice for each, none twice, and nothing is sent");
    // Escape ends it and chooses nothing more; the draft, the caret and the keyboard are where they were.
    // The frame that a press hands back is drawn inside the update that makes the press, before the menu is told to shut: the window is read again after the update, as the test above reads it.
    press(cx, handle, "escape");
    let gone = seen(cx, handle);
    assert!(!gone.contains_key("chat-model-menu"), "Escape ends the menu: {:?}", names_with(&gone, "chat-model"));
    assert_eq!(said_so(), [set("sonnet"), set("haiku")], "and chooses nothing");
    assert_eq!(field(cx, handle, &view), before, "the draft and the caret are as they were, and the keyboard is in the field again");
    assert_eq!(attached(cx, &view), files, "the file still goes along");
    std::fs::remove_file(&file).ok();
}

#[gpui_kit::test]
fn shift_and_return_in_the_threads_own_field_writes_a_line_before_a_menu_and_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    with_a_draft(cx, handle, &view, end_of(DRAFT));
    press(cx, handle, "shift-enter");
    cx.run_until_parked();
    assert!(said_so().is_empty(), "no menu is open: the key is the field's and sends nothing: {:?}", said_so());
    assert_eq!(field(cx, handle, &view).0, format!("{DRAFT}\n"), "it wrote a line");
    // A menu that was open and is shut leaves the keys to the field as they were.
    with_a_draft(cx, handle, &view, end_of(DRAFT));
    opened(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    forget_told();
    press(cx, handle, "shift-enter");
    cx.run_until_parked();
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(field(cx, handle, &view).0, format!("{DRAFT}\n"), "the field wrote its line again: the menu took nothing of the key");
}

#[gpui_kit::test]
fn a_model_of_a_list_that_was_made_for_another_agent_is_written_to_no_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    with_a_draft(cx, handle, &view, end_of(BEFORE_CARET));
    opened(cx, handle, &terminal, &view);
    // The Thread goes on with another agent under the open menu, and the list that is drawn is still Claude Code's.
    cx.update_window(handle, |_, window, cx| {
        let hello = Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello], cx));
        window.render_frame(cx);
    })
    .unwrap();
    forget_told();
    let boxes = seen(cx, handle);
    if boxes.contains_key("chat-setting-model-sonnet") {
        click(cx, handle, "chat-setting-model-sonnet");
    }
    cx.run_until_parked();
    assert!(said_so().is_empty(), "nothing of the old agent's list is asked of the new agent: {:?}", said_so());
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
