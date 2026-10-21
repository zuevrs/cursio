//! The card of the Usage foot is a card of the calm way (`design::card`), and what it draws is read here: its corner and its one ring are the
//! frame's own, its padding is a card's, the name of each section is the second size in the dim ink and medium, and its rows are the rows
//! they were (24 tall: the owner's picture kept them, and the tokens' 28 is for the lists that have no pointer on every row). The boxes
//! are read exact, in the dark scheme and in the light one, with the card 320 wide. What a press on it does and what it holds are
//! `usage_card_tests`; where it stands is `usage_place_tests`.

use super::panel_foot_tests::{Layout, Scaled, told};
use super::usage_card::{caption_words, card_frame};
use super::usage_card_tests::opened;
use super::*;
use crate::design::card as anatomy;
use crate::design::{edge, edge_ring, shadow};
use crate::theme::{Appearance, schemes};
use crate::workspace::popover_kit::spots;
use gpui_kit::{AbsoluteLength, DefiniteLength, FontWeight, Overflow, StyleRefinement, TestAppContext};

/// What a part was told, to read it back.
fn style_of(mut part: gpui_kit::Div) -> StyleRefinement {
    part.style().clone()
}

fn points(value: f32) -> Option<AbsoluteLength> {
    Some(px(value).into())
}

fn line(value: f32) -> Option<DefiniteLength> {
    Some(px(value).into())
}

/// The last drawn box `(x, y, width, height)` of a name, exact.
fn exact(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

#[test]
fn the_card_is_the_frame_of_a_floating_card_with_the_corner_of_a_card_and_the_one_ring_in_every_scheme_and_clips_what_scrolls_in_it() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let style = style_of(card_frame(&theme));
        let corner = &style.corner_radii;
        assert_eq!(
            [corner.top_left, corner.top_right, corner.bottom_right, corner.bottom_left],
            [points(anatomy::CORNER); 4],
            "{}: the corner of a card that stands alone, 14, in all four (it was the control's 10)",
            scheme.name
        );
        let mut wanted = shadow(&theme, Tone::Floating);
        wanted.push(edge_ring(edge(&theme, Tone::Floating)));
        assert_eq!(style.box_shadow, Some(wanted), "{}: what a floating tone casts and the one ring, in that order, and no shadow of its own", scheme.name);
        let border = &style.border_widths;
        assert!(
            border.top.is_none() && border.right.is_none() && border.bottom.is_none() && border.left.is_none(),
            "{}: no border, which would take a point of the padding",
            scheme.name
        );
        assert_eq!(style.overflow.y, Some(Overflow::Hidden), "{}: the body that scrolls is cut at the card's edge", scheme.name);
    }
}

#[test]
fn the_name_of_a_section_is_12_over_16_medium_in_the_dim_ink_in_every_scheme() {
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let words = style_of(caption_words(&theme, "Models"));
        assert_eq!(words.text.font_size, points(anatomy::SUB), "{}: the card's second size (it was 11)", scheme.name);
        assert_eq!(words.text.line_height, line(anatomy::SUB_LINE), "{}: on its line", scheme.name);
        assert_eq!(words.text.font_weight, Some(FontWeight::MEDIUM), "{}: medium, which is what sets a name apart from the rows under it", scheme.name);
        assert_eq!(words.text.color, Some(theme.text_dim), "{}: the dim ink, which is read (it was the faintest)", scheme.name);
    }
}

#[gpui_kit::test]
fn the_card_is_320_wide_with_the_padding_of_a_card_and_each_section_is_named_in_its_size_and_the_rows_keep_their_24(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let _told = usage_foot::told_in_test(vec![told("Claude", 46, 71), told("Codex", 19, 38)]);
    for appearance in [Appearance::Dark, Appearance::Light] {
        let _guard = crate::probe::lock_window();
        // A window tall enough that the card is whole and does not scroll.
        let (handle, _host) = opened(cx, &Layout::new((1280.0, 1500.0)), move |ws| ws.theme = Theme::new(appearance));
        let boxes = spots(cx, handle, "card-");
        let card = exact("card-usage-card");
        assert!(near(card.2, 320.0), "{appearance:?}: the card is 320 wide, it is {}", card.2);

        // The padding of a card at the sides and at the foot, and a gap at the top: the first caption is a line of 26 and its words 16.
        let pad = anatomy::PAD;
        let first = exact("card-usage-caption-plan-limits");
        assert!(near(first.0, card.0 + pad) && near(first.2, card.2 - 2.0 * pad), "{appearance:?}: a padding of {pad} at each side: {first:?} in {card:?}");
        assert!(near(first.1, card.1 + anatomy::GAP), "{appearance:?}: {} from the top, where the words are one padding and a little from it: {first:?} in {card:?}", anatomy::GAP);
        let last = exact("card-usage-folder-2");
        assert!(near(last.1 + last.3, card.1 + card.3 - pad), "{appearance:?}: the last row ends one padding over the foot of the card: {last:?} in {card:?}");
        assert!(near(last.0, card.0 + pad) && near(last.2, card.2 - 2.0 * pad), "{appearance:?}: and the row has the card's width less its padding: {last:?}");

        // A section's name: its line is 26 (32 when the switch of the days is at its right), and its words are 16, one line, at the padding.
        for (name, line) in [("plan-limits", 26.0), ("used", 32.0), ("models", 26.0), ("folders", 26.0)] {
            let (row, words) = (exact(&format!("card-usage-caption-{name}")), exact(&format!("card-usage-caption-{name}-words")));
            assert!(near(row.3, line), "{appearance:?}: the name of {name} stands on a line of {line}: {row:?}");
            assert!(near(row.0, card.0 + pad), "{appearance:?}: the name of {name} is at the padding: {row:?}");
            assert!(near(words.0, row.0), "{appearance:?}: its words begin at the left of their line: {words:?} in {row:?}");
            assert!(near(words.3, anatomy::SUB_LINE), "{appearance:?}: the words of {name} are the second size's line, 16 tall (the 11-point words were 17.8): {words:?}");
            assert!(near(words.1 + words.3 / 2.0, row.1 + row.3 / 2.0), "{appearance:?}: the words stand in the middle of their line: {words:?} in {row:?}");
        }
        let (used, week, month) = (exact("card-usage-caption-used"), exact("card-usage-7d"), exact("card-usage-30d"));
        assert!(near(week.1 + week.3 / 2.0, used.1 + used.3 / 2.0), "{appearance:?}: the switch of the days shares the middle of the line of the name that it is at the right of");
        // Its last choice is in its track, which is 3 in from the track's edge: the track ends at the padding.
        let inset = used.0 + used.2 - (month.0 + month.2);
        assert!((0.0..=4.0).contains(&inset), "{appearance:?}: and it ends at the padding, less the room of its own track: {month:?} in {used:?}");

        // The rows are 24 tall, as they were, and the chart is as it was: its 66 and the one point of the line that its columns stand on.
        for name in ["card-usage-7d", "card-usage-model-0", "card-usage-model-3", "card-usage-folder-0", "card-usage-folder-2"] {
            assert!(near(exact(name).3, controls::HIT), "{appearance:?}: {name} keeps its 24 points: {:?}", exact(name));
        }
        assert!(near(exact("card-usage-chart").3, 67.0), "{appearance:?}: the chart is as tall as it was: {:?}", exact("card-usage-chart"));
        assert!(boxes.keys().any(|name| name == "card-usage-models-more"), "{appearance:?}: the card was not opened whole");
    }
}
