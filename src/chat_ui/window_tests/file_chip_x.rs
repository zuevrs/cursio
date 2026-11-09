//! The x on the corner of a card in the field of a Thread takes off the file that the card stands for and no other (fix38_file_chip_x). The x
//! lies OVER the card, so its press reaches the press of the card too unless the x's handler says that the press was its own: a plain file's
//! card and the pill of a mention that was read did not say it, and one press of the x took off the card and then whatever had come into
//! its place. The paste chip's card is `paste_chip.rs` (its x says it) and the thumbnails' x is `media_row.rs` (a stop handle of its own).
//! A double click is the same kind of fault from the other side: its second press lands on the card that came into the place of the first,
//! so the second press of a gesture (`click_count` over 1) takes nothing off, on the card and on its x.
//!
//! What a card is called is read by the names of its parts as `chip_kind_once.rs` says: `chat-file-N` is a plain file's chip and
//! `chat-context-N` the pill of a mention, N being the place among all the files that go along.
use super::*;

type Drawn = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The middle of the x that the kit puts on the corner of a card: a disc of 20 points on the top right, over the 6 that the card is let out by.
fn x_of(drawn: &Drawn, name: &str) -> (f32, f32) {
    let chip = drawn[name];
    (chip.0 + chip.2 - 10.0, chip.1 + 10.0)
}

/// The middle of the box that the card `name` was drawn in.
fn middle_of(drawn: &Drawn, name: &str) -> (f32, f32) {
    let card = drawn[name];
    (card.0 + card.2 / 2.0, card.1 + card.3 / 2.0)
}

/// The pointer moves to `at`, as a hand does before it presses what is shown only then (the x of a card).
fn move_to(window: &mut Window, cx: &mut App, at: (f32, f32)) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(at.0), px(at.1)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
}

/// A press and a let-go at `at` that the hand counts as the `count`th of one gesture (1 is a click, 2 is the second press of a double
/// click), and the frame that the press asks for.
fn press_counted(window: &mut Window, cx: &mut App, at: (f32, f32), count: usize) {
    let position = gpui_kit::point(px(at.0), px(at.1));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: count, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: count }),
        cx,
    );
    window.render_frame(cx);
}

/// The pointer rests on the card `name` and goes to its x, which is not shown until the card is rested on, as a hand does. Where the middle
/// of the x is, and so where the pointer is now.
fn rest_on_the_x_of(window: &mut Window, cx: &mut App, name: &str) -> (f32, f32) {
    // What eases has come to rest before a place is read (b1110): the card of the field takes the height of what it holds over `field_row::GLIDE`, 150 ms of the
    // motion clock, which in a window test is the wall's, and the cards stand at other places in the frames of the move than they do after. A place read while it
    // moves is empty by the time the pointer presses it when the frames are far enough apart (under load the first press took off nothing, or the press after it
    // missed the card that had come into its place).
    super::field_glide::settle(window, cx);
    let drawn = frames_of(window, cx);
    let at = x_of(&drawn, name);
    move_to(window, cx, (drawn[name].0 + 20.0, at.1 + 6.0));
    let _ = frames_of(window, cx);
    move_to(window, cx, at);
    let _ = frames_of(window, cx);
    at
}

/// The x of the card `name` is pressed, as a hand does.
fn press_the_x_of(window: &mut Window, cx: &mut App, name: &str) {
    let at = rest_on_the_x_of(window, cx, name);
    press_counted(window, cx, at, 1);
}

/// A plain file, a mention that was read and another plain file go along with the message, in that order: the cards `chat-file-0`,
/// `chat-context-1` and `chat-file-2`. What each stands for is told back (the mention's is the one in the middle), for a test to compare
/// with. `tag` makes the two files this test's own.
fn three_cards(view: &Entity<ChatView>, tag: &str, cx: &mut App) -> Vec<String> {
    let (first, second) = (a_file(&format!("chip-x-{tag}-first.txt")), a_file(&format!("chip-x-{tag}-second.txt")));
    view.update(cx, |view, cx| {
        view.attach(std::slice::from_ref(&first), cx);
        let snapshot = context::Snapshot { kind: context::Kind::Terminal, label: "zsh".into(), text: "$ ls\n".into() };
        assert!(view.keep_context(snapshot, cx), "the mention is among the files");
        view.attach(std::slice::from_ref(&second), cx);
    });
    let before = view.read(cx).attached();
    assert_eq!(before.len(), 3, "{before:?}");
    assert_eq!((before[0].clone(), before[2].clone()), (first.to_string_lossy().into_owned(), second.to_string_lossy().into_owned()), "{before:?}");
    assert!(before[1].starts_with(&*context_dir().to_string_lossy()), "the one in the middle is the mention's file: {before:?}");
    before
}

#[gpui_kit::test]
fn the_x_of_a_plain_files_card_takes_off_that_file_and_none_other_and_the_rest_keep_their_order(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let before = three_cards(&view, "plain", cx);
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-file-0") && drawn.contains_key("chat-context-1") && drawn.contains_key("chat-file-2"), "{:?}", drawn.keys().collect::<Vec<_>>());
        // The pointer rests on the first card and its x is pressed: that file is gone, and the pill and the other file are as they were.
        press_the_x_of(window, cx, "chat-file-0");
        assert_eq!(view.read(cx).attached(), [before[1].clone(), before[2].clone()], "the one under the x, and no other");
        assert_eq!(view.read(cx).draft(cx), "", "the press was the x's alone");
        // The cards that are left stand where the list says: the pill is the first now and the other file the second.
        let again = frames_of(window, cx);
        assert!(again.contains_key("chat-context-0") && again.contains_key("chat-file-1") && !again.contains_key("chat-file-2"), "{:?}", again.keys().collect::<Vec<_>>());
        // And the x of that other file, the last, takes off that file and leaves the pill.
        press_the_x_of(window, cx, "chat-file-1");
        assert_eq!(view.read(cx).attached(), [before[1].clone()]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_x_of_a_read_mentions_pill_takes_off_that_pill_and_none_other_and_the_rest_keep_their_order(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let before = three_cards(&view, "pill", cx);
        // The x of the pill, which has a file before it and one after it: the file that is taken off is the pill's and the two are left.
        press_the_x_of(window, cx, "chat-context-1");
        assert_eq!(view.read(cx).attached(), [before[0].clone(), before[2].clone()], "the one under the x, and no other");
        assert_eq!(view.read(cx).draft(cx), "", "the press was the x's alone");
        let again = frames_of(window, cx);
        assert!(again.contains_key("chat-file-0") && again.contains_key("chat-file-1") && !again.contains_key("chat-context-1") && !again.contains_key("chat-file-2"), "{:?}", again.keys().collect::<Vec<_>>());
        // The pill that was read is a file like the others': taking its card off keeps the file where it was made.
        assert!(std::fs::metadata(&before[1]).is_ok(), "nothing deletes what a message may still be sent with");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_card_itself_takes_off_one_file_the_one_it_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let before = three_cards(&view, "card", cx);
        // The card of a plain file takes it back, as it always did; the one next to it stays.
        click_named(window, cx, "chat-file-0");
        assert_eq!(view.read(cx).attached(), [before[1].clone(), before[2].clone()]);
        // The pill is the first now, and its card takes it back the same way.
        click_named(window, cx, "chat-context-0");
        assert_eq!(view.read(cx).attached(), [before[2].clone()]);
        click_named(window, cx, "chat-file-0");
        assert!(view.read(cx).attached().is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_double_click_on_a_card_takes_off_one_file_and_not_the_one_that_comes_into_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let before = three_cards(&view, "double", cx);
        let drawn = frames_of(window, cx);
        let middle = middle_of(&drawn, "chat-file-0");
        // The first press takes the file off and the card after it comes into its place; the second press of the same double click lands on that
        // card, and it is not a press that anybody meant for it.
        press_counted(window, cx, middle, 1);
        assert_eq!(view.read(cx).attached(), [before[1].clone(), before[2].clone()], "the first press took off the file under it");
        // MENDED (r205, the gate's one red): the card that came into the place is pressed where the frame that drew it says it stands, and not at
        // the middle that the first card had in the first frames. In a new Thread the field is in the middle of its pane and its card takes the
        // height of what it holds over a moment (`field_row::GLIDE`), so the cards stand lower in the first frames than they do after: the old
        // middle (y 395) was 5 points under the foot of the pill (y 344 to 390), the third press found no card and took nothing off, and the
        // second one pressed no card at all, so it could not tell whether the guard of the double click was there.
        let place = middle_of(&frames_of(window, cx), "chat-context-0");
        press_counted(window, cx, place, 2);
        assert_eq!(view.read(cx).attached(), [before[1].clone(), before[2].clone()], "the second press of a double click took off nothing");
        // A press after the gesture is over is a press again.
        let place = middle_of(&frames_of(window, cx), "chat-context-0");
        press_counted(window, cx, place, 1);
        assert_eq!(view.read(cx).attached(), [before[2].clone()]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_double_click_on_an_x_takes_off_one_file_too_and_not_the_one_that_comes_into_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let before = three_cards(&view, "doublex", cx);
        let at = rest_on_the_x_of(window, cx, "chat-file-0");
        press_counted(window, cx, at, 1);
        assert_eq!(view.read(cx).attached(), [before[1].clone(), before[2].clone()], "the first press took off the file under the x");
        // The pill is under the pointer now, with its own x where that one was; the second press of the double click is on it.
        let _ = frames_of(window, cx);
        press_counted(window, cx, at, 2);
        assert_eq!(view.read(cx).attached(), [before[1].clone(), before[2].clone()], "the second press of a double click took off nothing");
        // A press after the gesture is over is a press again: the pill goes.
        let _ = frames_of(window, cx);
        press_counted(window, cx, at, 1);
        assert_eq!(view.read(cx).attached(), [before[2].clone()]);
    })
    .unwrap();
}
