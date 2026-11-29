//! Control and C in the card of a side question, as a PC reads it (b4310): the copy where words are selected, the stop of the answer where nothing is. The window of these tests is a
//! Mac's and binds the copy to Command, so what a PC's key does is asked of the copy itself (the action that Control and C is bound to on a PC), with `as_a_pc` saying that the
//! window is one. What a Mac's Control and C does is the older test's: `control_c_in_the_card_stops_the_side_and_not_the_thread`.

use super::*;
use crate::keymap::windows::as_a_pc;
use gpui_kit::component::input::Copy;

/// A card with an answer on its way and the keyboard in its field.
fn working(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }]);
    side_hears(cx, &standing, vec![message("q"), Event::Started, Event::Working { doing: None, secs: 0 }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).side_field(cx).expect("the card has a field");
        window.focus(&gpui_kit::Focusable::focus_handle(&field, cx), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    forget_told();
    (guard, handle, terminal, view)
}

/// The copy, as the key that is bound to it on a PC (`pc`) or as the one of a Mac delivers it.
fn copy_key(cx: &mut TestAppContext, handle: AnyWindowHandle, pc: bool) {
    let dispatch = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(Copy), cx)).expect("the window is open");
    if pc { as_a_pc(|| dispatch(cx)) } else { dispatch(cx) }
}

#[gpui_kit::test]
fn on_a_pc_the_copy_key_with_nothing_selected_stops_the_answer_of_the_side(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = working(cx);
    copy_key(cx, handle, true);
    assert_eq!(said_so(), [Input::Cancel], "nothing to copy: Control and C is the stop, as the square is, and it is the side's and not the Thread's");
}

#[gpui_kit::test]
fn on_a_pc_the_copy_key_with_words_selected_in_the_field_copies_them_and_the_answer_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = working(cx);
    type_in_the_side(cx, handle, &view, "words to take");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).side_field(cx).expect("the card has a field");
        field.update(cx, |field, cx| field.select_all(window, cx));
    })
    .expect("the window is open");
    forget_told();
    copy_key(cx, handle, true);
    assert!(said_so().is_empty(), "words are selected: the key is the copy and ends nothing: {:?}", said_so());
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("words to take"), "the selected words are what was copied");
}

#[gpui_kit::test]
fn on_a_mac_the_copy_never_stops_the_answer(cx: &mut TestAppContext) {
    // The copy of a Mac is Command and C: it copies what is selected and does nothing where nothing is. Control and C is the stop alone, which the keys of the card read themselves.
    let (_guard, handle, _terminal, _view) = working(cx);
    copy_key(cx, handle, false);
    assert!(said_so().is_empty(), "the copy ends nothing on a Mac: {:?}", said_so());
}
