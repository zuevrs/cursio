//! The numbers of a card, and what each part of its anatomy gives: the frame with its corner and its one ring, the head with its two sizes,
//! the fact with its label over its words, the foot at the right. A card that is made of them is read in its own window tests (the tab's,
//! `workspace::tab_facts::card_tests`), and the files that may not draw an edge by hand are `look_rules`' table of the cards.

use super::*;
use crate::design::{Form, edge, edge_ring, fill, shadow};
use crate::theme::{schemes, Appearance};
use gpui_kit::{AbsoluteLength, AlignItems, DefiniteLength, Fill, FlexDirection, JustifyContent, StyleRefinement};

fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

/// What a part was told, to read it back.
fn told(mut part: Div) -> StyleRefinement {
    part.style().clone()
}

/// The four corners a part was given.
fn corners(style: &StyleRefinement) -> [Option<AbsoluteLength>; 4] {
    let corner = &style.corner_radii;
    [corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left]
}

/// What a size is, as a part keeps it.
fn points(value: f32) -> Option<AbsoluteLength> {
    Some(px(value).into())
}

fn line(value: f32) -> Option<DefiniteLength> {
    Some(px(value).into())
}

#[test]
fn the_frame_is_the_corner_the_tones_fill_and_shadow_and_one_ring_and_no_border_no_padding_and_no_opacity_in_every_scheme() {
    for (name, theme) in themes() {
        for tone in Tone::ALL {
            let style = told(frame(&theme, tone));
            assert_eq!(corners(&style), [points(Form::Panel.corner().points()); 4], "{name}: {tone:?} has the corner of a card that stands alone, in all four");
            assert_eq!(style.background, Some(Fill::from(fill(&theme, tone))), "{name}: {tone:?} is filled with its tone");
            let mut wanted = shadow(&theme, tone);
            wanted.push(edge_ring(edge(&theme, tone)));
            assert_eq!(style.box_shadow, Some(wanted), "{name}: {tone:?} casts what its tone casts and has the one ring, in that order and nothing else");
            let border = &style.border_widths;
            assert!(
                border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(),
                "{name}: {tone:?} has no border, which would take a point of the padding from the card and be a second way to draw its edge"
            );
            assert!(style.opacity.is_none(), "{name}: {tone:?} is whole");
            let padding = &style.padding;
            assert!(padding.top.is_none() && padding.left.is_none(), "{name}: {tone:?} has no padding of its own, a part of a card may go to its edge");
            assert_eq!(style.flex_direction, Some(FlexDirection::Column), "{name}: {tone:?} is a column");
        }
    }
}

#[test]
fn the_ring_of_a_frame_is_solid_inside_the_box_and_takes_no_room_so_the_box_that_is_seen_is_the_box_that_is_laid_out() {
    for (name, theme) in themes() {
        let shadows = told(frame(&theme, Tone::Floating)).box_shadow.expect("a floating card casts and has its ring");
        let ring = shadows.last().expect("the ring is the last of them");
        assert!(ring.inset && ring.blur_radius == px(0.0) && ring.color.a == 1.0, "{name}: one sharp solid point that lies inside the box");
        assert_eq!(shadows.len(), shadow(&theme, Tone::Floating).len() + 1, "{name}: the tone's own shadows, and the ring");
    }
}

#[test]
fn a_fact_is_a_column_of_its_label_and_its_words_and_has_no_column_of_labels_beside_them() {
    let fact = told(fact(div(), div()));
    assert_eq!(fact.flex_direction, Some(FlexDirection::Column), "the label is over its words, from one left edge");
    assert_eq!(fact.gap.height, line(LABEL_GAP), "and close over them");
    assert!(fact.gap.width.is_none() || fact.gap.width == line(LABEL_GAP), "no room is made for a label to stand beside its words");
    assert!(fact.size.width.is_none(), "and the fact has no width of its own: the words have the whole of the card's");
}

#[test]
fn the_foot_is_a_row_at_the_bottom_right_in_the_order_the_actions_are_given() {
    let foot = told(foot([div().into_any_element(), div().into_any_element()]));
    assert!(foot.flex_direction.is_none(), "a row, which is what a flex box is when it is not told another way");
    assert_eq!(foot.justify_content, Some(JustifyContent::End), "at the right of the card, so the last is the one at its corner: the main action");
    assert_eq!(foot.align_items, Some(AlignItems::Center), "a word and a button in it share their middle");
    assert_eq!(foot.gap.width, line(GAP), "the actions are one gap apart, as the parts of a card are");
}

#[test]
fn the_foot_of_a_card_whose_actions_do_not_fit_a_row_is_a_column_at_the_right_in_the_same_order() {
    let foot = told(foot_column([div().into_any_element(), div().into_any_element()]));
    assert_eq!(foot.flex_direction, Some(FlexDirection::Column), "one over the other");
    // `items_end` of the kit says `FlexEnd` (where `justify_end`, which the row above uses, says `End`): in a column both put the actions at the right.
    assert_eq!(foot.align_items, Some(AlignItems::FlexEnd), "at the right of the card, so the last, the main action, is at its bottom right corner");
    assert_eq!(foot.gap.height, line(GAP), "the actions are one gap apart, as in the row");
}

#[test]
fn the_frame_of_a_light_and_of_a_dark_scheme_are_both_there() {
    // A guard of the tests above: they read every scheme, so one of each look has to be among them.
    let looks: Vec<Appearance> = themes().iter().map(|(_, theme)| theme.appearance).collect();
    assert!(looks.contains(&Appearance::Dark) && looks.contains(&Appearance::Light), "the schemes of both looks were read");
}
