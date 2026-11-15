//! The chips of the elements that were picked on a page with the Annotate button of the browser (`design55`, `annotation_chip`): each is a card in
//! the field called `Annotation N` with N one past the greatest number there, the x takes it off and calls `cx.stop_propagation()` as every card's does
//! (`file_chip_x.rs`), the elements are not among the eight files that a message holds and have a most of their own, and a message that is sent
//! takes its chips with it. What the agent is told of them is `acp/tests/annotations.rs`; the rules under the chips are `annotation_chip/tests.rs`.
use super::*;
use crate::browser::annotate::{self, Annotation, Rect};

type Drawn = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// An element of a pricing page, as the browser reads it, which is a different one for each `n`.
fn button(n: usize) -> Annotation {
    Annotation {
        element: format!("button#buy-{n}.cta"),
        selector: format!("main > button#buy-{n}"),
        html: format!("<button id=\"buy-{n}\" class=\"cta\">Buy {n}</button>"),
        text: format!("Buy {n}"),
        rect: Rect { x: 10.0, y: 20.0, width: 90.0, height: 32.0 },
        viewport: (900, 640),
        url: "https://shop.example/pricing".to_string(),
        ..Annotation::default()
    }
}

/// What the field has among its files, by the names of the files.
fn kept_names(view: &Entity<ChatView>, cx: &App) -> Vec<String> {
    view.read(cx).files.iter().map(|file| Path::new(&file.path).file_name().unwrap().to_string_lossy().into_owned()).collect()
}

/// The middle of the x that the kit puts on the corner of a card: a disc of 20 points on the top right, over the 6 that the card is let out by.
fn x_of(drawn: &Drawn, name: &str) -> (f32, f32) {
    let chip = drawn[name];
    (chip.0 + chip.2 - 10.0, chip.1 + 10.0)
}

fn move_to(window: &mut Window, cx: &mut App, at: (f32, f32)) {
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(at.0), px(at.1)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
        cx,
    );
}

/// The pointer rests on the card `name`, goes to its x (which is not shown until the card is rested on) and presses it, as a hand does.
fn press_the_x_of(window: &mut Window, cx: &mut App, name: &str) {
    super::field_glide::settle(window, cx);
    let drawn = frames_of(window, cx);
    let at = x_of(&drawn, name);
    move_to(window, cx, (drawn[name].0 + 20.0, at.1 + 6.0));
    let _ = frames_of(window, cx);
    move_to(window, cx, at);
    let _ = frames_of(window, cx);
    let position = gpui_kit::point(px(at.0), px(at.1));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn a_picked_element_is_a_chip_called_by_its_number_beside_the_draft_and_nothing_is_said(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("what is this button", window, cx)));
        assert_eq!(view.update(cx, |view, cx| view.add_annotation(&button(1), cx)), Ok(1));
        assert_eq!(view.update(cx, |view, cx| view.add_annotation(&button(2), cx)), Ok(2));
        let field = view.read(cx);
        assert_eq!(field.draft(cx), "what is this button", "the words of the field are as they were");
        assert_eq!(field.annotation_numbers(), [1, 2]);
        assert_eq!(field.files.len(), 2);
        let labels: Vec<String> = field.files.iter().filter_map(|file| file.pill.as_ref().map(|pill| pill.label.clone())).collect();
        assert_eq!(labels, ["Annotation 1", "Annotation 2"]);
        let tip = field.files[1].pill.as_ref().and_then(|pill| pill.tip.clone()).expect("a tip");
        assert!(tip.starts_with("button#buy-2.cta \u{b7} 90\u{d7}32") && tip.contains("<button id=\"buy-2\""), "{tip}");
        for name in kept_names(&view, cx) {
            assert!(name.starts_with("annotation-") && name.ends_with(".json"), "{name}");
        }
        assert!(said_so().is_empty(), "nothing is said to the agent until Send is pressed: {:?}", said_so());
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-context-0") && drawn.contains_key("chat-context-1"), "{:?}", drawn.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_x_of_a_chip_takes_off_that_chip_and_the_next_one_is_numbered_past_the_greatest_that_is_left(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        for n in 1..=2 {
            assert_eq!(view.update(cx, |view, cx| view.add_annotation(&button(n), cx)), Ok(n as u32));
        }
        press_the_x_of(window, cx, "chat-context-0");
        assert_eq!(view.read(cx).annotation_numbers(), [2], "Annotation 1 is off and Annotation 2 is as it was");
        assert_eq!(view.read(cx).draft(cx), "", "the press was the x's alone");
        // The agent may have read `Annotation 1` already in what the person said: the number 1 is not given to another element.
        assert_eq!(view.update(cx, |view, cx| view.add_annotation(&button(3), cx)), Ok(3));
        assert_eq!(view.read(cx).annotation_numbers(), [2, 3]);
        // Every chip is taken off: the numbers begin again.
        view.update(cx, |view, cx| {
            view.detach(1, cx);
            view.detach(0, cx);
        });
        assert!(view.read(cx).annotation_numbers().is_empty());
        assert_eq!(view.update(cx, |view, cx| view.add_annotation(&button(4), cx)), Ok(1));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_elements_are_not_among_the_eight_files_and_have_a_most_of_their_own_of_twenty_four(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| {
        let files: Vec<PathBuf> = (0..9).map(|n| a_file(&format!("annotation-room-{n}.txt"))).collect();
        view.update(cx, |view, cx| view.attach(&files, cx));
        assert_eq!(view.read(cx).files.len(), 8, "a ninth file of the project is not taken");
        for n in 1..=24 {
            let added = view.update(cx, |view, cx| view.add_annotation(&button(n), cx));
            assert_eq!(added, Ok(n as u32), "the {n}th element is taken though eight files are there");
        }
        let field = view.read(cx);
        assert_eq!((field.plain_files(), field.files.len(), field.annotation_numbers().len()), (8, 32, 24));
        let refused = view.update(cx, |view, cx| view.add_annotation(&button(25), cx));
        assert_eq!(refused, Err(annotate::full_words()), "the 25th is refused in the words that the browser says");
        assert_eq!(view.read(cx).files.len(), 32);
        // The files of the project are still held at eight: the elements did not make room for a ninth.
        let more = a_file("annotation-room-more.txt");
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&more), cx));
        assert_eq!(view.read(cx).plain_files(), 8);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_cannot_take_a_chip_says_why_and_keeps_no_file(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).takes_annotation(), Ok(()));
        // A Thread on another computer cannot read a file of this one.
        view.update(cx, |view, _| view.local = false);
        let why = view.read(cx).takes_annotation().expect_err("refused");
        assert!(why.contains("another computer"), "{why}");
        let added = view.update(cx, |view, cx| view.add_annotation(&button(1), cx));
        assert_eq!(added, Err(why));
        assert!(view.read(cx).files.is_empty(), "no file was kept");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chip_that_was_kept_with_a_draft_is_still_known_by_its_number(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, _, cx| {
        for n in 1..=2 {
            let _ = view.update(cx, |view, cx| view.add_annotation(&button(n), cx));
        }
        // A draft that is restored has paths and no pills: the numbers are read from the files.
        view.update(cx, |view, _| view.files.iter_mut().for_each(|file| file.pill = None));
        assert_eq!(view.read(cx).annotation_numbers(), [1, 2]);
        assert_eq!(view.update(cx, |view, cx| view.add_annotation(&button(3), cx)), Ok(3));
    })
    .unwrap();
}

#[gpui_kit::test]
fn send_takes_the_chips_along_once_and_the_field_has_none_after(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        for n in 1..=2 {
            let _ = view.update(cx, |view, cx| view.add_annotation(&button(n), cx));
        }
        let before = view.read(cx).attached();
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("which one is cheaper", window, cx)));
        view.update(cx, |view, cx| view.send(window, cx));
        match said_so().as_slice() {
            [chat::Input::Say { text, files }] => {
                assert_eq!(text, "which one is cheaper");
                assert_eq!(files, &before, "both chips go with the message, once");
            }
            other => panic!("one message was said: {other:?}"),
        }
        assert!(view.read(cx).files.is_empty() && view.read(cx).annotation_numbers().is_empty(), "the chips are gone from the field");
        // The numbers begin again for the next message.
        assert_eq!(view.update(cx, |view, cx| view.add_annotation(&button(3), cx)), Ok(1));
    })
    .unwrap();
}
