//! The quiet chip after the chain (the owner's A959, P1; design66 `P1_A`): a laptop, `This Mac` (on another Computer: its own name, with a server) and a caret, 24 high, 4 from the chain
//! and in the chain's ink, drawn on a Thread on this Mac too; a press, or Return and Space on it, asks the window for the list of places under it (`ChatEvent::PlaceMenu`, the list that the
//! row over the field of an empty Thread has). It stands where the room that the chain leaves holds it whole and as its picture and caret alone where that room is less (`Entry::compact`), so it never
//! costs another chip its place.

use super::composer_and_bar::drawn_with;
use super::composer_axis::{drawn_in, his_thread, with_chain};
use super::edit_and_revert::click_named;
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

type Box4 = (f32, f32, f32, f32);

fn box_of(boxes: &std::collections::BTreeMap<String, Box4>, name: &str) -> Box4 {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is in the line under the field: {:?}", names_with(boxes, "chat-")))
}

#[gpui_kit::test]
fn on_another_computer_the_chip_says_that_computer_with_a_server_and_the_chain_keeps_its_own_word(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    view.update(cx, |view, cx| view.set_machine(Some("build-box".into()), cx));
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        let boxes = drawn_with(&view, "", window, cx);
        let (chain, place) = (box_of(&boxes, "chat-where"), box_of(&boxes, "chat-place"));
        assert!((place.3 - field::FOOT_CHIP).abs() <= 0.5 && place.0 >= chain.0 + chain.2, "after the chain, 24 high: {chain:?} {place:?}");
    })
    .unwrap();
    assert_eq!(view.update(cx, |view, _| view.place_words()), (assets::SERVER, "build-box".to_string()), "the Computer's own name and the picture of a machine");
    view.update(cx, |view, cx| view.set_machine(None, cx));
    assert_eq!(view.update(cx, |view, _| view.place_words()).0, assets::LAPTOP, "back on this Mac it is the icon of this Mac again");
}

#[gpui_kit::test]
fn a_press_on_the_chip_hands_the_window_the_foot_of_it_and_asks_for_the_list_of_places(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    let seen: Rc<RefCell<Vec<(i32, i32)>>> = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PlaceMenu(at) = event {
                kept.borrow_mut().push((f32::from(at.x).round() as i32, f32::from(at.y).round() as i32));
            }
        })
    });
    let chip = cx
        .update_window(handle, |_, window, cx| {
            drawn_in(window, cx, 900.0);
            let boxes = drawn_with(&view, "", window, cx);
            click_named(window, cx, "chat-place");
            box_of(&boxes, "chat-place")
        })
        .unwrap();
    cx.run_until_parked();
    let told = seen.borrow().clone();
    assert_eq!(told.len(), 1, "one press, one ask of the window for the list of places: {told:?}");
    let (x, y) = told[0];
    assert!((x as f32 - chip.0).abs() <= 1.5, "the list hangs from the left edge of the chip: {x} for {chip:?}");
    assert!(y as f32 >= chip.1 + chip.3 - 0.5 && y as f32 <= chip.1 + chip.3 + 6.0, "and a little under its foot: {y} for {chip:?}");
}

#[gpui_kit::test]
fn the_chip_stands_after_the_chain_with_its_gap_and_the_chain_and_the_access_stand_with_or_without_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 1_100.0);
        let wide = drawn_with(&view, "", window, cx);
        assert!(wide.contains_key("chat-place"), "in a pane of 1100 there is room for it: {:?}", names_with(&wide, "chat-"));
        for width in [900.0f32, 700.0, 560.0, 480.0, 420.0, 340.0, 300.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "", window, cx);
            assert!(boxes.contains_key("chat-where") && boxes.contains_key("chat-setting-mode"), "at {width}: the chain and the access stand with or without the chip: {:?}", names_with(&boxes, "chat-"));
            if boxes.contains_key("chat-place") {
                // The chip stands after the chain with its gap, and never over it. How wide the chain is, is what the pane leaves it (92 points at 419 and 64 at 340 for the branch's name alone), a size that is
                // not pinned here: the pin of the chain "whole beside the chip" was read of a pane at 300 where there was no chip, and the chip is drawn there now.
                let (chain, place) = (box_of(&boxes, "chat-where"), box_of(&boxes, "chat-place"));
                assert!(place.0 >= chain.0 + chain.2 + slots::GAP - 0.5, "at {width}: after the chain with its gap: {chain:?} {place:?}");
            }
        }
    })
    .unwrap();
}
