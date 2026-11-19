//! The quiet chip after the chain (the owner's A959, P1; design66 `P1_A`): a laptop, `This Mac` (on another Computer: its own name, with a server) and a caret, 24 high, 4 from the chain
//! and in the chain's ink, drawn on a Thread on this Mac too; a press, or Return and Space on it, asks the window for the list of places under it (`ChatEvent::PlaceMenu`, the list that the
//! row over the field of an empty Thread has). It stands where the room that the chain leaves holds it whole and is not drawn where it does not, so it never costs another chip its place.

use super::composer_and_bar::drawn_with;
use super::composer_axis::{drawn_in, his_thread, with_chain};
use super::edit_and_revert::click_named;
use super::foot_chip_kind::fills_in;
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

type Box4 = (f32, f32, f32, f32);

fn box_of(boxes: &std::collections::BTreeMap<String, Box4>, name: &str) -> Box4 {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is in the line under the field: {:?}", names_with(boxes, "chat-")))
}

#[gpui_kit::test]
fn the_chip_after_the_chain_says_this_mac_and_is_24_high_4_from_the_chain_with_no_fill(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        let boxes = drawn_with(&view, "", window, cx);
        let (access, chain, place) = (box_of(&boxes, "chat-setting-mode"), box_of(&boxes, "chat-where"), box_of(&boxes, "chat-place"));
        assert!((place.3 - field::FOOT_CHIP).abs() <= 0.5, "the chip is {} high, not {}: {place:?}", place.3, field::FOOT_CHIP);
        // The space is read from the bounds as they were laid out: the boxes of `probe::all` are whole points and print a half point to the even number, so two boxes that stand exactly
        // `GAP` apart read 5 apart where the chain stands at 142.5 and the chip at 235.5 (a chip is as wide as its words, and the line has halves in it).
        let laid = |name: &str, at: Box4| crate::probe::drawn_of(name).map_or((at.0, at.2), |(x, _, w, ..)| (x, w));
        let (chain_at, place_at) = (laid("chat-where", chain), laid("chat-place", place));
        let space = place_at.0 - (chain_at.0 + chain_at.1);
        assert!((space - slots::GAP).abs() <= 0.5, "the chip stands {space} after the chain, not {}: {chain:?} {place:?} (their raw middles {:?} {:?})", slots::GAP, crate::probe::centre("chat-where"), crate::probe::centre("chat-place"));
        assert!(access.0 + access.2 <= chain.0 + 0.5, "the order of the line is the access, the chain, the place: {access:?} {chain:?} {place:?}");
        // The axes are read as they were laid out (`probe::all`, which the boxes are made from, prints whole points).
        let raw_middle = |name: &str, at: Box4| crate::probe::centre(name).map_or(at.1 + at.3 / 2.0, |(_, y)| y);
        assert!((raw_middle("chat-place", place) - raw_middle("chat-where", chain)).abs() <= 0.25, "on the axis of the line with the chain: {chain:?} {place:?}");
        assert!(fills_in(window, place).is_empty(), "no fill at rest: {:?}", fills_in(window, place));
        // The words are inside the chip, after the picture of the computer and before the caret: three things in a row, not one on another.
        let words = box_of(&boxes, "chat-place-words");
        assert!(words.0 >= place.0 + crate::controls::ICON_SMALL && words.0 + words.2 <= place.0 + place.2 - crate::controls::ICON_SMALL + 0.5, "the words stand between the picture and the caret: {place:?} {words:?}");
        let field = box_of(&boxes, "chat-field");
        assert!(place.0 + place.2 <= field.0 + field.2 - field::SIDE_CONTROLS + 0.5, "inside the card's inner edge: {place:?} {field:?}");
    })
    .unwrap();
    let said = view.update(cx, |view, _| view.place_words());
    assert_eq!(said, (assets::LAPTOP, crate::sidebar::this_mac().to_string()), "this Mac, by the word that the lists of tabs use for it");
    view.update(cx, |view, cx| view.set_this_mac("Studio", cx));
    assert_eq!(view.update(cx, |view, _| view.place_words()), (assets::LAPTOP, "Studio".to_string()), "and by the name the owner gave it, where he gave one");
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
fn the_chip_is_drawn_only_where_the_chain_beside_it_is_whole_and_the_chain_and_the_access_stand_with_or_without_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 1_100.0);
        let wide = drawn_with(&view, "", window, cx);
        assert!(wide.contains_key("chat-place"), "in a pane of 1100 there is room for it: {:?}", names_with(&wide, "chat-"));
        let natural_wide = box_of(&wide, "chat-where").2;
        // A pane under `narrow::WIDE_FROM` says the chain as the branch's name alone (`where_entry`), which is shorter: that is the chain whole there, read where the chip is not drawn.
        drawn_in(window, cx, 300.0);
        let narrow = drawn_with(&view, "", window, cx);
        assert!(!narrow.contains_key("chat-place"), "in a pane of 300 there is no room for the chip: {:?}", names_with(&narrow, "chat-"));
        let natural_narrow = box_of(&narrow, "chat-where").2;
        let mut gone_somewhere = false;
        for width in [900.0f32, 700.0, 560.0, 480.0, 420.0, 340.0, 300.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "", window, cx);
            assert!(boxes.contains_key("chat-where") && boxes.contains_key("chat-setting-mode"), "at {width}: the chain and the access stand with or without the chip: {:?}", names_with(&boxes, "chat-"));
            if boxes.contains_key("chat-place") {
                // The chain is what it is without the chip (whole, as wide as the pane's class says it), with its gap before the chip: the chip took no letter of it.
                let (chain, place) = (box_of(&boxes, "chat-where"), box_of(&boxes, "chat-place"));
                let natural = if width < crate::chat_ui::narrow::WIDE_FROM { natural_narrow } else { natural_wide };
                assert!((chain.2 - natural).abs() <= 0.5, "at {width}: the chain is whole beside the chip, {} wide and not {natural}", chain.2);
                assert!(place.0 >= chain.0 + chain.2 + slots::GAP - 0.5, "at {width}: after the chain with its gap: {chain:?} {place:?}");
            } else {
                gone_somewhere = true;
            }
        }
        assert!(gone_somewhere, "in a pane of 300 there is no room for it, and it is not drawn there");
    })
    .unwrap();
}
