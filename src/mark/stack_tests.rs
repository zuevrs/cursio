//! The geometry of a stack of cards (`build147`, t2 and t3): how many cards a tab of N panes draws, where each stands in the stack's box, the strip of each card
//! that is pressed, and that the one shape of the list holds a pile in the room of the mark without moving the title.

use super::stack::{LIST, MOST, SHRINK, STRIP, Shape, behind, blank, front, more, more_words, shown, slots, width};

fn right_edge(slot: &super::stack::Slot) -> f32 {
    slot.x + slot.place.w
}

#[test]
fn a_tab_draws_one_card_for_each_pane_up_to_three_and_counts_the_rest() {
    // MENDED to the new fact (b3483): how many cards a place holds is the room of its shape (`Shape::room`) and the count that `tab_icon_count` says, so the functions are asked of a shape; the count is three, as
    // it was, until it is told otherwise, and both shapes draw what they drew.
    for shape in [STRIP, LIST] {
        let drawn: Vec<(usize, usize, usize)> = (0..9).map(|panes| (shown(shape, panes), behind(shape, panes), more(shape, panes))).collect();
        assert_eq!(drawn, [(0, 0, 0), (1, 0, 0), (2, 1, 0), (3, 2, 0), (3, 2, 1), (3, 2, 2), (3, 2, 3), (3, 2, 4), (3, 2, 5)], "{shape:?}");
        // `+N` is the panes more than THREE (the strip used to say the panes more than one, for the one tile it drew).
        let words: Vec<Option<String>> = [0, 1, 2, 3, 4, 6, 12].into_iter().map(|panes| more_words(shape, panes)).collect();
        assert_eq!(words, [None, None, None, None, Some("+1".to_string()), Some("+3".to_string()), Some("+9".to_string())], "{shape:?}");
    }
    assert_eq!(MOST, 3, "Rex and MonoCode both draw three");
}

#[test]
fn the_box_of_a_stack_is_the_front_card_and_the_peek_of_each_card_behind() {
    for shape in [STRIP, LIST] {
        assert_eq!(width(shape, 0), 0.0, "no panes, no box");
        for panes in 1..=8 {
            let expected = shape.w + shape.peek * (shown(shape, panes) - 1) as f32;
            assert_eq!(width(shape, panes), expected, "{shape:?} with {panes} panes");
        }
    }
    assert_eq!((width(STRIP, 1), width(STRIP, 2), width(STRIP, 3), width(STRIP, 6)), (24.0, 29.0, 34.0, 34.0), "the strip: three cards are 34 wide, as Rex's are");
}

#[test]
fn the_cards_are_painted_from_the_farthest_to_the_front_and_each_peeks_out_to_the_right() {
    for shape in [STRIP, LIST] {
        for panes in 1..=6 {
            let all = slots(shape, panes);
            assert_eq!(all.len(), shown(shape, panes));
            let depths: Vec<usize> = all.iter().map(|slot| slot.depth).collect();
            let expected: Vec<usize> = (0..shown(shape, panes)).rev().collect();
            assert_eq!(depths, expected, "the farthest first, the front last, so that the front lies over the rest");
            let box_w = width(shape, panes);
            for slot in &all {
                let k = slot.depth as f32;
                assert_eq!((slot.place.w, slot.place.h), (shape.w - SHRINK * k, shape.h - SHRINK * k), "{shape:?} depth {}: smaller by {SHRINK} on each axis", slot.depth);
                assert_eq!(right_edge(slot), shape.w + shape.peek * k, "{shape:?} depth {}: its right edge is `peek` past the card in front", slot.depth);
                assert!(slot.x >= 0.0 && right_edge(slot) <= box_w + 1e-4, "{shape:?} depth {}: inside the box of {box_w}", slot.depth);
                assert!(slot.y >= 0.0 && slot.y + slot.place.h <= shape.h + 1e-4, "{shape:?} depth {}: inside the box's height", slot.depth);
                let (mid, front_mid) = (slot.y + slot.place.h / 2.0, shape.h / 2.0);
                assert!((mid - front_mid).abs() < 1e-4, "{shape:?} depth {}: the card shrinks about its middle: {mid} against {front_mid}", slot.depth);
                assert_eq!(slot.place.depth, slot.depth);
                assert_eq!(slot.place.lifted, slot.depth == 0, "only the card in front casts the lift");
                assert!(slot.place.radius > 0.0 && slot.place.radius <= slot.place.h / 2.0, "a corner a card can have: {}", slot.place.radius);
            }
            let in_front = all.last().expect("a card");
            assert_eq!((in_front.x, in_front.y, in_front.place.w, in_front.place.h), (0.0, 0.0, shape.w, shape.h), "the card in front fills the box's left end whole");
        }
    }
}

#[test]
fn a_card_behind_is_pressed_by_the_strip_of_it_that_is_seen_and_the_strips_do_not_lie_over_one_another() {
    let all = slots(STRIP, 3);
    let seen: Vec<(usize, (f32, f32, f32, f32))> = all.iter().filter_map(|slot| slot.sliver(STRIP).map(|sliver| (slot.depth, sliver))).collect();
    assert_eq!(seen.len(), 2, "the card in front is whole, so it has no strip and the two behind have one each");
    let (x1, y1, w1, h1) = seen.iter().find(|(depth, _)| *depth == 1).expect("the first card behind").1;
    let (x2, y2, w2, h2) = seen.iter().find(|(depth, _)| *depth == 2).expect("the second card behind").1;
    assert_eq!((x1, w1), (24.0, 5.0), "the first strip is what peeks out of the front card");
    assert_eq!((x2, w2), (29.0, 5.0), "the second is what peeks out of the first");
    assert!(x1 + w1 <= x2, "the strips lie side by side");
    // A strip is the height of its card and lies inside the card's own box.
    for (depth, (x, y, w, h)) in [(1usize, (x1, y1, w1, h1)), (2, (x2, y2, w2, h2))] {
        let slot = all.iter().find(|slot| slot.depth == depth).expect("a card");
        assert!(x >= slot.x && x + w <= right_edge(slot) + 1e-4 && y >= slot.y && y + h <= slot.y + slot.place.h + 1e-4, "depth {depth}: the strip is a part of its card");
        assert!(x >= STRIP.w, "depth {depth}: and no part of it is under the card in front");
    }
    assert_eq!(slots(STRIP, 1)[0].sliver(STRIP), None, "a lone card has nothing behind it");
}

#[test]
fn the_list_holds_a_pile_in_the_room_of_its_mark_and_the_front_card_is_the_square_it_was() {
    // The row's mark has a column of 20 (`tabs::DISC`) and the title stands 10 after it; the pile of three cards must not reach the title.
    let room = crate::tabs::DISC + 10.0;
    assert_eq!((LIST.w, LIST.h), (crate::tabs::DISC, crate::tabs::DISC), "the card in front of the list is the square that was there, so the row's text stays where it was");
    for panes in 1..=6 {
        // MENDED (b991): the pile stands THREE points short of the title at least, where it stood two and its last card touched the title's first letter.
        assert!(width(LIST, panes) <= room - 3.0, "{panes} panes: {} is within the mark's column and 7 points of the gap, three points short of the title", width(LIST, panes));
    }
    assert!(width(STRIP, MOST) > room, "the strip's stack is wider than the list's room, which is why the list has a shape of its own");
}

#[test]
fn the_front_place_is_the_place_of_the_card_in_front_of_any_stack() {
    for shape in [STRIP, LIST] {
        assert_eq!(front(shape), slots(shape, 1)[0].place);
        assert_eq!(front(shape), slots(shape, 5).last().expect("a card").place, "the front card does not depend on how many are behind it");
    }
    // MENDED to the new fact (b3483): a shape says the most cards its place has room for.
    let odd = Shape { w: 30.0, h: 12.0, peek: 3.0, room: 3 };
    assert!(front(odd).radius <= 6.0 + 1e-4);
}

#[test]
fn a_card_behind_that_knows_nothing_of_its_pane_is_a_flat_card_that_deepens_with_its_place() {
    use crate::theme::{Appearance, Theme, schemes};
    for theme in [Theme::from_scheme(schemes::default_for(Appearance::Dark)), Theme::from_scheme(schemes::default_for(Appearance::Light))] {
        let place = |depth| slots(LIST, 3).into_iter().find(|slot| slot.depth == depth).expect("a card").place;
        let (one, two) = (super::stack::blank_paint(1, theme), super::stack::blank_paint(2, theme));
        assert!(one.card.is_some() && two.card.is_some(), "a card of a stack has its rim");
        assert!(two.plate.l < one.plate.l, "the farther card is the deeper");
        // It draws (nothing here asks a window for a frame; the box is the card's).
        let _ = blank(place(1), theme);
        let _ = blank(place(2), theme);
    }
}

/// The one card of a stack (m1, A681: «стопки везде должны быть … одинаковые»): in the look that stands when the file says nothing, a stack of three panes is three flat cards of
/// the look's quiet plate, each with a hairline rim, and each card behind a shade deeper than the one before it. No sheen, no gradient and no lift: those were the raised tile's.
#[test]
fn a_stack_of_three_in_plain_is_three_flat_cards_of_the_quiet_plate_each_with_a_rim_and_a_shade_deeper() {
    use crate::theme::{Appearance, Theme, mix, schemes};
    use crate::widgets::{Face, Tint, quiet_tile, stack_card::DEEPER};
    let claude = crate::vendors::all().iter().map(|id| id.spec()).find(|spec| spec.key == "claude").expect("Claude has a card");
    let (tint, face) = (Tint::from(crate::mark::auto_rgb("claude")), Face::Logo(claude.logo));
    assert_eq!(crate::widgets::agent_icons(), crate::config::AgentIcons::Plain, "a test starts in the plain look");
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::from_scheme(schemes::default_for(appearance));
        let quiet = quiet_tile(theme);
        let towards = if appearance == Appearance::Dark { 0.28 } else { 0.30 };
        let text = gpui_kit::Hsla { a: 1.0, ..theme.text };
        for slot in slots(STRIP, 3) {
            let depth = slot.depth;
            let paint = crate::widgets::card_painted(slot.place, tint, &face, true, theme);
            let who = format!("{appearance:?} depth {depth}");
            let card = paint.card.unwrap_or_else(|| panic!("{who}: a card of a stack has a rim of its own"));
            assert!((paint.plate.l - (quiet.l - DEEPER * depth as f32)).abs() < 1e-4, "{who}: the quiet plate, {DEEPER} deeper for each card in front: {} against {}", paint.plate.l, quiet.l);
            assert_eq!((paint.plate.h, paint.plate.s, paint.plate.a), (quiet.h, quiet.s, 1.0), "{who}: the plate is the quiet one's colour and never see-through");
            assert!(!paint.shaded && paint.bands.is_none() && paint.on == theme.text, "{who}: the picture of Plain is the text's colour on a flat plate");
            assert_eq!(card.lift.a, 0.0, "{who}: the card casts no lift");
            // A card behind that nothing is known of is the same card with no picture.
            let blank = super::stack::blank_paint(depth, theme);
            assert_eq!((blank.plate, blank.card), (paint.plate, paint.card), "{who}: the blank card of the list is the stack's card with no picture on it");
            let rim = mix(paint.plate, text, towards);
            assert!((card.rim.to_rgb().r - rim.to_rgb().r).abs() < 1e-3 && (card.rim.to_rgb().b - rim.to_rgb().b).abs() < 1e-3, "{who}: the rim is the plate {towards} of the way to the text");
            assert!(crate::theme::contrast(card.rim, paint.plate) >= 1.2, "{who}: a hairline that is told from its card");
        }
    }
}

/// The hairline of a flat card is told from the plate it is on, in every scheme the window can have and with its glass, and from the chip the tab's marks lie on
/// (the selected one for the tab in front, the bare strip for the rest) at 1.2 : 1, under which a line is lost on a screen of a person who has the brightness down.
#[test]
fn the_rim_of_a_flat_card_is_told_from_its_plate_and_from_its_chip_in_every_scheme() {
    use crate::design::{Tone, fill, selected};
    use crate::theme::{Theme, contrast, schemes};
    use crate::widgets::Painted;
    let mut worst = (f32::MAX, String::new());
    let mut note = |ratio: f32, what: String| if ratio < worst.0 { worst = (ratio, what) };
    for scheme in schemes::all() {
        for (glass, theme) in [("", Theme::from_scheme(scheme)), (" (glass)", Theme::from_scheme(scheme).glassy())] {
            for depth in 0..shown(STRIP, 3) {
                let paint = crate::widgets::stack_card::flat_card(Painted::muted(theme), depth, theme);
                let card = paint.card.expect("a card");
                let ratio = contrast(card.rim, paint.plate);
                note(ratio, format!("{}{glass} depth {depth}, against its plate", scheme.name));
                assert!(ratio >= 1.2, "{}{glass} depth {depth}: the rim is {ratio:.2} : 1 against its plate, and a line under 1.2 is not seen", scheme.name);
                for (chip, ground) in [("selected", selected(&theme, Tone::Ground)), ("bare", fill(&theme, Tone::Ground))] {
                    let ratio = contrast(card.rim, gpui_kit::Hsla { a: 1.0, ..ground });
                    note(ratio, format!("{}{glass} depth {depth}, against the {chip} chip", scheme.name));
                    assert!(ratio >= 1.2, "{}{glass} depth {depth}: the rim is {ratio:.2} : 1 against the {chip} chip", scheme.name);
                }
            }
        }
    }
    println!("the rim of a flat card, the least ratio over every scheme: {:.2} : 1 ({})", worst.0, worst.1);
}

/// What a place draws for a tab: a stack of cards (one for each pane, or for each program the list counts) or the one card in front.
#[derive(Debug, PartialEq)]
enum Kind {
    Stack,
    Front,
}

#[test]
fn every_place_that_draws_a_tabs_marks_is_named_with_its_kind_and_the_stack_is_one_component() {
    // (the place, the source that draws it, the line of it that asks `mark::stack`, its kind)
    let places: [(&str, &str, &str, Kind); 5] = [
        ("the strip", include_str!("../workspace/tab_stack.rs"), "stack::stack(shape, panes,", Kind::Stack),
        ("the compact chip of a pinned tab", include_str!("../workspace/tab_stack.rs"), "stack::width(stack::STRIP,", Kind::Stack),
        ("the list at the side", include_str!("../workspace/sidebar.rs"), "mark::stack::stack(mark::stack::LIST,", Kind::Stack),
        ("the corner of an overview card", include_str!("../workspace/overview.rs"), "mark::stack::stack(mark::stack::STRIP,", Kind::Stack),
        ("the picture of a tab that is going", include_str!("../workspace/sidebar.rs"), "mark::stack::front(mark::stack::STRIP)", Kind::Front),
    ];
    for (place, source, asks, kind) in places {
        assert!(source.contains(asks), "{place} ({kind:?}) draws with `{asks}`");
    }
    // The geometry of each: a stack of three panes has three cards, in the strip's shape or the list's; the front card alone is the strip's own.
    assert_eq!(slots(STRIP, 3).len(), 3);
    assert_eq!(slots(LIST, 3).len(), 3);
    assert_eq!(slots(STRIP, 1).len(), 1, "a tab of one pane is the front card alone");
    let card = front(STRIP);
    assert_eq!((card.w, card.h), (STRIP.w, STRIP.h));
    // No place keeps a pile of its own, and none asks the look (mended to the NEW fact, m2 of A681: the stack is every look's, so the sidebar's old bands and the
    // question `mark::stacked()` that chose between them are gone).
    for (place, source) in [("the list at the side", include_str!("../workspace/sidebar.rs")), ("the strip", include_str!("../workspace/bar.rs")), ("the overview", include_str!("../workspace/overview.rs"))] {
        for gone in ["STACK_RISE", "STACK_INSET", "stack_ink", "stacked()"] {
            assert!(!source.contains(gone), "{place} no longer draws a pile of its own or asks the look: `{gone}`");
        }
    }
}
