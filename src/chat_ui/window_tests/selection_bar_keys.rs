//! The keys of the bar over a selection of the Thread (build16_selection_bar, the owner's lift of 2026-10-23): each action of the bar draws its key
//! as small key caps, and the keys are real. Copy is the system's Command-C, which the bar answers while it is up, unless a field has the keyboard
//! and something of its own to copy (and any field but the two that write in the Thread keeps Copy whole). Quote is Command-L, bound ONLY in the key
//! context that the Thread has while a bar is up, so that with no bar the key goes where it always went and takes nothing from the field or from a
//! terminal.

use super::*;
use crate::chat_ui::{BAR_CONTEXT, QuoteSelection};
use crate::testkit::chords;
use gpui_kit::KeyContext;
use gpui_kit::component::input::Copy as CopyKey;

fn an_answer() -> Vec<Event> {
    vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of the app's own keys, and a drag along the first words of the answer. The release is judged in the next turn of the window.
fn dragged_over_the_answer(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    dragged_over_the_answer_with_the_find(cx, false)
}

/// The same, with the bar of the find open first (opening it moves the rows, which takes a bar away: so it is open before the words are selected).
fn dragged_over_the_answer_with_the_find(cx: &mut TestAppContext, find: bool) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, an_answer());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        if find {
            view.update(cx, |view, cx| view.open_find(window, cx));
        }
        let _ = frames_of(window, cx);
        let (_, line) = crate::probe::centre("chat-said-1").expect("the answer is drawn");
        // Mended to the new fact: the words of an answer begin `TEXT_IN` further in, at the text edge, so the drag begins as far
        // into them as it did (6 points) and ends as far along (the same twelve letters).
        let edge = user_box::TEXT_IN;
        window.drag(gpui_kit::point(px(46.0 + edge), px(line)), gpui_kit::point(px(160.0 + edge), px(line)), cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// The bar is up over the words that were selected: its words, read from it.
fn the_bar_is_up(view: &Entity<ChatView>, handle: AnyWindowHandle, cx: &mut TestAppContext) -> String {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-selection-menu"), "the drag brings the bar: {:?}", boxes.keys().collect::<Vec<_>>());
        view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).expect("the bar holds the words that were selected")
    })
    .unwrap()
}

/// The keyboard is in the field, as it is when the pane opens and after a Quote.
fn keyboard_in_the_field(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) {
    let field = view.read(cx).focus.clone();
    window.focus(&field, cx);
    let _ = frames_of(window, cx);
}

/// The names of what the keyboard's path holds, as the keymap sees them.
fn path_of(window: &Window) -> String {
    window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" ")
}

/// A key context made of these identifiers, as the keymap matches a binding against.
fn context_of(names: &[&str]) -> KeyContext {
    let mut context = KeyContext::default();
    for name in names {
        context.add(name.to_string());
    }
    context
}

#[gpui_kit::test]
fn the_quote_key_puts_the_selected_words_of_an_answer_in_the_field_and_lets_go_of_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    let words = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        keyboard_in_the_field(&view, window, cx);
        window.press("cmd-l", cx);
        let draft = view.read(cx).draft(cx);
        assert!(draft.starts_with(&format!("> {words}")), "the quote of the selected words is in the field: {draft:?} for {words:?}");
        assert!(view.read(cx).picked.is_none(), "the bar is let go of, as the button does");
        assert!(!frames_of(window, cx).contains_key("chat-selection-menu"), "and it is gone");
        assert!(!gpui_kit::base::TextSelection::has_selection(window, cx), "and so is the selection");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_quote_key_works_with_the_keyboard_where_the_drag_left_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    let words = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-l", cx);
        assert!(view.read(cx).draft(cx).starts_with(&format!("> {words}")), "{:?} for {words:?}", view.read(cx).draft(cx));
        assert!(view.read(cx).picked.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_quote_key_quotes_his_words_when_they_are_what_is_selected(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let card = frames_of(window, cx)["msg-box-3"];
        let y = card.1 + card.3 / 2.0;
        window.drag(gpui_kit::point(px(card.0 + 18.0), px(y)), gpui_kit::point(px(card.0 + 200.0), px(y)), cx);
    })
    .unwrap();
    let words = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).his_selects(), "it is his words that are selected");
        keyboard_in_the_field(&view, window, cx);
        window.press("cmd-l", cx);
        let draft = view.read(cx).draft(cx);
        assert!(draft.starts_with(&format!("> {words}")), "his words are quoted: {draft:?} for {words:?}");
        assert!(view.read(cx).picked.is_none() && !view.read(cx).his_selects(), "the bar and his selection are gone");
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_no_bar_the_quote_key_does_nothing_and_the_field_keeps_what_was_written_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, an_answer());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("kept words", window, cx)));
        keyboard_in_the_field(&view, window, cx);
        assert!(!path_of(window).contains(BAR_CONTEXT), "no bar, so the keyboard's path has none of its context: {}", path_of(window));
        window.press("cmd-l", cx);
        assert_eq!(view.read(cx).draft(cx), "kept words", "nothing was quoted, and nothing was typed");
        assert!(view.read(cx).picked.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_bars_key_context_is_in_the_keyboards_path_while_the_bar_is_up_and_not_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    let _ = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        keyboard_in_the_field(&view, window, cx);
        assert!(path_of(window).contains(BAR_CONTEXT), "while the bar is up: {}", path_of(window));
        window.press("escape", cx);
        let _ = frames_of(window, cx);
        assert!(view.read(cx).picked.is_none(), "Escape took the bar away");
        assert!(!path_of(window).contains(BAR_CONTEXT), "and its context with it: {}", path_of(window));
    })
    .unwrap();
}

#[gpui_kit::test]
fn quotes_key_is_bound_for_the_bar_and_for_nothing_else_so_a_terminal_and_the_field_keep_theirs(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, an_answer());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, _| {
        let bound = |names: &[&str]| window.bindings_for_action_in_context(&QuoteSelection, context_of(names));
        for names in [&["Workspace"][..], &["Workspace", "Terminal"], &["Workspace", "Chat"], &["Chat", "Permit"], &["Composer", "Input"], &["Palette"], &[]] {
            assert!(bound(names).is_empty(), "no key quotes in {names:?}");
        }
        for names in [&["Workspace", "Chat", BAR_CONTEXT][..], &["Chat", "Permit", BAR_CONTEXT], &[BAR_CONTEXT]] {
            let found = bound(names);
            assert_eq!(found.len(), 1, "one key quotes in {names:?}");
            let stroke = &found[0].keystrokes()[0];
            assert!(stroke.modifiers().platform && !stroke.modifiers().shift && stroke.key() == "l", "it is Command-L: {stroke:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn copys_key_is_the_systems_own_and_is_what_the_bar_draws(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, an_answer());
    cx.update(crate::app::bind_keys);
    // The system's own copy: Command and C on a Mac, Control and C where Control is the main modifier.
    let copy = crate::testkit::keys::parse(&chords::secondary("c")).expect("the system's copy is a chord");
    cx.update_window(handle, |_, window, _| {
        for name in ["Input", "Root"] {
            let found = window.bindings_for_action_in_context(&CopyKey, context_of(&[name]));
            assert!(
                found.iter().any(|binding| {
                    let stroke = &binding.keystrokes()[0];
                    stroke.modifiers() == &copy.modifiers && stroke.key() == copy.key
                }),
                "the system's own copy ({copy:?}) is Copy in {name}"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_puts_the_selected_words_on_the_clipboard_wherever_the_keyboard_is_and_the_bar_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    let words = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        for in_the_field in [false, true] {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
            if in_the_field {
                keyboard_in_the_field(&view, window, cx);
            }
            window.press(&chords::secondary("c"), cx);
            assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some(words.as_str()), "the words are on the clipboard (the keyboard in the field: {in_the_field})");
            assert!(view.read(cx).picked.is_some(), "the bar stays, as the selection does: the button is what lets go of both");
            assert!(view.read(cx).draft(cx).is_empty(), "and the field is left alone");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_puts_his_words_on_the_clipboard_which_the_windows_own_copy_never_did(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let card = frames_of(window, cx)["msg-box-3"];
        let y = card.1 + card.3 / 2.0;
        window.drag(gpui_kit::point(px(card.0 + 18.0), px(y)), gpui_kit::point(px(card.0 + 200.0), px(y)), cx);
    })
    .unwrap();
    let words = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        keyboard_in_the_field(&view, window, cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        window.press(&chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some(words.as_str()), "his words are on the clipboard");
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_is_the_fields_own_when_the_field_has_the_keyboard_and_a_selection_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer(cx);
    let _ = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("my own words", window, cx)));
        keyboard_in_the_field(&view, window, cx);
        let field = view.read(cx).composer.clone();
        field.update(cx, |input, cx| input.select_all(window, cx));
        assert!(gpui_kit::Focusable::focus_handle(&field, cx).is_focused(window), "the keyboard is in the field");
        assert!(field.read(cx).is_copyable(), "and the field has a selection of its own");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        window.press(&chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("my own words"), "the field copies what is selected in it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn copy_is_left_whole_to_any_other_field_that_has_the_keyboard_the_box_of_the_find_among_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = dragged_over_the_answer_with_the_find(cx, true);
    let _ = the_bar_is_up(&view, handle, cx);
    cx.update_window(handle, |_, window, cx| {
        // The keyboard goes to the box of the find after the words were selected, as a click in it takes it; the bar is up over them still.
        let focus = view.read(cx).find_field.read(cx).focus.clone();
        window.focus(&focus, cx);
        let _ = frames_of(window, cx);
        assert!(focus.is_focused(window), "the keyboard is in the box of the find");
        assert!(path_of(window).contains("Input"), "a field's path says so: {}", path_of(window));
        assert!(view.read(cx).picked.is_some(), "and the bar is up over the words still");
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        window.press(&chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("before"), "the box has the key and nothing selected: the bar's words are not copied over it");
        // With something selected in the box it is the box's own copy, as it was before the bar had a key.
        view.update(cx, |view, cx| view.find_field.update(cx, |field, cx| field.type_text("forty", window, cx)));
        view.update(cx, |view, cx| view.find_field.update(cx, |field, cx| field.select_all(window, cx)));
        let _ = frames_of(window, cx);
        assert!(view.read(cx).picked.is_some(), "the bar is up still");
        window.press(&chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("forty"), "the box copies what is selected in it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_no_bar_copy_is_not_the_bars_and_leaves_the_clipboard_to_whoever_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, an_answer());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        keyboard_in_the_field(&view, window, cx);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
        window.press(&chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()).as_deref(), Some("before"), "no bar and nothing selected: nothing was copied");
    })
    .unwrap();
}
