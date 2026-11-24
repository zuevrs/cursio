//! A diagram of a Thread as a picture of its own (b3398): `Expand` in the head of its card hands the whole diagram to the viewer of pictures as a PNG that the viewer can zoom and
//! pan, and the right-click menu of the diagram has a line that puts it on the clipboard as an image. The picture is made off the thread that draws, so a test lets the executor run
//! before it reads what arrived. No agent runs: the Thread is told by hand.

use super::*;
use crate::chat_ui::picture_menu::{Of, ThreadPicture};
use std::cell::RefCell;
use std::rc::Rc;

/// The first eight bytes of every PNG.
const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// How wide and how high a PNG says it is: the header chunk stands after the eight bytes, its length and its name.
fn size_of_png(bytes: &[u8]) -> (u32, u32) {
    let side = |from: usize| u32::from_be_bytes(bytes[from..from + 4].try_into().expect("four bytes"));
    (side(16), side(20))
}

/// Whether these bytes are a PNG of a size that a viewer can show and that is more than a speck.
fn is_a_drawn_png(bytes: &[u8]) -> bool {
    if bytes.len() < 33 || bytes[..8] != PNG {
        return false;
    }
    let (width, height) = size_of_png(bytes);
    (64..=8192).contains(&width) && (64..=8192).contains(&height)
}

#[gpui_kit::test]
fn expand_in_the_head_of_a_diagram_hands_the_viewer_a_png_of_the_whole_diagram(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread());
    let shown: Rc<RefCell<Vec<ThreadPicture>>> = Rc::new(RefCell::new(Vec::new()));
    let heard = shown.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ViewPicture(picture) = event {
                heard.borrow_mut().push(picture.clone());
            }
        })
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let name = format!("chat-visual-expand-{}", card_of(&boxes));
        assert!(boxes.contains_key(&name), "the head of the card has `Expand`: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
        assert!(shown.borrow().is_empty(), "nothing is handed to the viewer before the press");
        press(window, cx, MouseButton::Left, at(&boxes, &name));
    })
    .unwrap();
    cx.run_until_parked();
    let shown = shown.borrow();
    assert_eq!(shown.len(), 1, "the press hands the viewer one picture");
    let Of::Bytes(image) = &shown[0].of else { panic!("the diagram is bytes that were made for it, not a file: {:?}", shown[0].of) };
    assert!(is_a_drawn_png(&image.bytes), "a PNG of a size that can be seen: {} bytes", image.bytes.len());
    assert!(!shown[0].alt.trim().is_empty(), "the picture has words for the ones who cannot see it");
}

#[gpui_kit::test]
fn the_menu_of_a_diagram_has_the_line_that_copies_it_as_an_image_and_it_puts_a_png_on_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread());
    let line = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let id = card_of(&boxes);
            press(window, cx, MouseButton::Right, at(&boxes, &format!("chat-visual-picture-{id}")));
            let boxes = frames_of(window, cx);
            assert!(view.read(cx).msg_menu.is_some(), "the press opens the message's menu");
            assert!(boxes.keys().any(|name| name.starts_with("msg-menu-diagram-source-")), "the line for the source is still there: {:?}", menu_lines(&boxes));
            let line = boxes.keys().find(|name| name.starts_with("msg-menu-diagram-image-")).cloned().unwrap_or_else(|| panic!("the menu has the line for the image: {:?}", menu_lines(&boxes)));
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("before".to_string()));
            press(window, cx, MouseButton::Left, at(&boxes, &line));
            assert!(view.read(cx).msg_menu.is_none(), "the line shut the menu");
            line
        })
        .unwrap();
    cx.run_until_parked();
    let item = cx.read_from_clipboard().unwrap_or_else(|| panic!("something is on the clipboard after {line}"));
    let image = item.entries().iter().find_map(|entry| match entry {
        gpui_kit::ClipboardEntry::Image(image) => Some(image.clone()),
        _ => None,
    });
    let image = image.unwrap_or_else(|| panic!("the clipboard has an image and not the words that were there: {:?}", item.text()));
    assert!(is_a_drawn_png(&image.bytes), "a PNG of a size that can be seen: {} bytes", image.bytes.len());
}

#[gpui_kit::test]
fn a_press_elsewhere_has_no_line_for_an_image_and_a_card_that_shows_its_source_has_no_expand(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let id = card_of(&boxes);
        // On the words of the second answer, which holds no diagram: the menu is the message's own.
        let answers: Vec<usize> = boxes.keys().filter_map(|name| name.strip_prefix("chat-said-")?.parse().ok()).collect();
        let plain_at = *answers.iter().max().expect("an answer");
        press(window, cx, MouseButton::Right, at(&boxes, &format!("chat-said-{plain_at}")));
        let after = frames_of(window, cx);
        assert!(view.read(cx).msg_menu.is_some(), "a message that has actions has its menu");
        assert!(!after.keys().any(|name| name.starts_with("msg-menu-diagram-image-")), "no diagram, no line: {:?}", menu_lines(&after));
        view.update(cx, |view, cx| view.close_msg_menu(window, cx));
        // The card that is turned to its source draws no picture, so there is nothing to expand.
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key(&format!("chat-visual-expand-{id}")), "the picture has `Expand`: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
        press(window, cx, MouseButton::Left, at(&boxes, &format!("chat-visual-source-{id}")));
        let source = frames_of(window, cx);
        assert!(!source.contains_key(&format!("chat-visual-expand-{id}")), "the source is words, not a picture: {:?}", source.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
    })
    .unwrap();
}
