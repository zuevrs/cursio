//! The veil of a scene under the words and nowhere else (`scene_veil`, b4633): where its slabs lie for any width of a card, the columns of the canvas that the words stand over, and that the words read what the
//! look asks of them over the darkest scene, the lightest and a scene that is bright beside the column and dark in it, in every look, with the margins shown whole.

use super::*;
use crate::chat_ui::backdrops::calmed;
use crate::chat_ui::scene_paint::{BLOCKS, share_for, share_in};
use crate::chat_ui::{COLUMN, pane};
use crate::theme::{Appearance, FAINT_LEAST, Theme, contrast, over, schemes};
use gpui_kit::{Hsla, Rgba};

fn card(x: f32, w: f32) -> Rect {
    Rect::new(x, -36.0, w, 700.0)
}

/// A slab list is a tiling: from the card's left edge to its right with no gap and no overlap, each slab a width, and every share a share.
fn assert_tiles(card: Rect, slabs: &[Slab]) {
    assert!(!slabs.is_empty() && slabs.len() <= MOST_SLABS, "{} slabs", slabs.len());
    assert_eq!(slabs[0].x0, card.x, "begins at the card's edge");
    assert_eq!(slabs[slabs.len() - 1].x1, card.x + card.w, "ends at the card's edge");
    for pair in slabs.windows(2) {
        assert_eq!(pair[0].x1, pair[1].x0, "no gap and no overlap: {pair:?}");
    }
    for slab in slabs {
        assert!(slab.x1 > slab.x0, "a slab has a width: {slab:?}");
        for shown in [slab.shown0, slab.shown1] {
            assert!((0.0..=1.0).contains(&shown), "{slab:?}: a share of the scene is between none and all");
        }
    }
}

#[test]
fn the_veil_is_whole_in_the_column_and_none_from_a_feather_past_it_with_a_smooth_step_between() {
    let (left, right) = (200.0, 800.0);
    for x in [200.0, 201.0, 500.0, 799.0, 800.0] {
        assert_eq!(strength_at(x, left, right, FEATHER), 1.0, "in the column at {x}");
    }
    for x in [200.0 - FEATHER, 200.0 - FEATHER - 1.0, 800.0 + FEATHER, 5000.0, -5000.0] {
        assert_eq!(strength_at(x, left, right, FEATHER), 0.0, "past the feather at {x}");
    }
    assert!((strength_at(200.0 - FEATHER / 2.0, left, right, FEATHER) - 0.5).abs() < 1e-6, "half way is half");
    assert!((strength_at(800.0 + FEATHER / 2.0, left, right, FEATHER) - 0.5).abs() < 1e-6, "at the other side too");
    let mut before = 1.0f32;
    for step in 0..=200 {
        let at = strength_at(200.0 - step as f32 * FEATHER / 200.0, left, right, FEATHER);
        assert!(at <= before + 1e-6 && (0.0..=1.0).contains(&at), "it only falls on the way out: {before} then {at}");
        before = at;
    }
    // No slope at either end: a step of a hundredth of the feather from the column's edge is a hair of the veil, and the same from where it stops.
    assert!(1.0 - strength_at(200.0 - FEATHER * 0.01, left, right, FEATHER) < 0.001);
    assert!(strength_at(200.0 - FEATHER * 0.99, left, right, FEATHER) < 0.001);
}

#[test]
fn a_strength_that_is_asked_of_numbers_that_are_not_numbers_is_the_whole_veil_or_none_never_a_panic() {
    assert_eq!(strength_at(f32::NAN, 0.0, 1.0, FEATHER), 1.0, "a place that is not a number is under the veil");
    assert_eq!(strength_at(5.0, f32::NAN, 1.0, FEATHER), 1.0);
    assert_eq!(strength_at(5.0, 0.0, f32::NAN, FEATHER), 1.0);
    assert_eq!(strength_at(5.0, 0.0, 1.0, f32::NAN), 0.0, "a feather that is not a number is no feather");
    assert_eq!(strength_at(5.0, 0.0, 1.0, 0.0), 0.0, "no feather is a step");
    assert_eq!(strength_at(5.0, 0.0, 1.0, -3.0), 0.0);
    assert_eq!(strength_at(0.5, 0.0, 1.0, 0.0), 1.0, "and inside the column it is whole");
    assert_eq!(strength_at(f32::INFINITY, 0.0, 1.0, FEATHER), 0.0);
    assert_eq!(strength_at(f32::NEG_INFINITY, 0.0, 1.0, FEATHER), 0.0);
    assert_eq!(strength_at(5.0, f32::NEG_INFINITY, f32::INFINITY, FEATHER), 1.0);
    assert!(strength_at(5.0, 8.0, 2.0, FEATHER) > 0.99, "a column the wrong way round has all that is near it under the veil");
}

#[test]
fn a_wide_card_has_the_scene_whole_in_its_margins_the_words_share_under_the_column_and_a_feather_between() {
    let card = card(-12.0, 1584.0);
    let centre = 780.0;
    let slabs = slabs(card, centre, COLUMN, 1.0, 0.4);
    assert_tiles(card, &slabs);
    let (left, right) = (centre - COLUMN / 2.0, centre + COLUMN / 2.0);
    let (first, last) = (slabs[0], slabs[slabs.len() - 1]);
    assert_eq!((first.shown0, first.shown1, last.shown0, last.shown1), (1.0, 1.0, 1.0, 1.0), "the margins show the scene whole");
    assert!(first.x1 <= left - FEATHER + 0.01 && last.x0 >= right + FEATHER - 0.01, "and are wider than nothing: {first:?} {last:?}");
    let middle = slabs.iter().find(|slab| slab.x0 <= left + 0.01 && slab.x1 >= right - 0.01).expect("one slab is the column");
    assert_eq!((middle.shown0, middle.shown1), (0.4, 0.4), "the column shows what the words bear");
    for slab in &slabs {
        assert!(slab.shown0 >= 0.4 - 1e-6 && slab.shown1 >= 0.4 - 1e-6, "nothing shows less than the words bear: {slab:?}");
    }
    // The two sides are the same feather, turned.
    for (one, other) in slabs.iter().zip(slabs.iter().rev()) {
        let mirrored = |x: f32| 2.0 * centre - x;
        assert!((mirrored(one.x0) - other.x1).abs() < 0.02 && (mirrored(one.x1) - other.x0).abs() < 0.02, "{one:?} against {other:?}");
        assert!((one.shown0 - other.shown1).abs() < 1e-4 && (one.shown1 - other.shown0).abs() < 1e-4, "{one:?} against {other:?}");
    }
    // The slabs are straight runs of the smooth step, and between their ends they are never further from it than a hundredth of the swing.
    for x in (0..1584).step_by(7).map(|at| at as f32 - 12.0) {
        let slab = slabs.iter().find(|slab| x >= slab.x0 && x <= slab.x1).expect("a slab holds every point of the card");
        let along = (x - slab.x0) / (slab.x1 - slab.x0);
        let drawn = slab.shown0 + (slab.shown1 - slab.shown0) * along;
        let wanted = 0.4 + (1.0 - 0.4) * (1.0 - strength_at(x, left, right, FEATHER));
        assert!((drawn - wanted).abs() < 0.01 * 0.6 + 1e-4, "at {x}: {drawn} against {wanted}");
    }
}

#[test]
fn a_card_that_is_all_column_is_one_slab_with_what_the_words_bear_and_a_card_the_column_does_not_fill_is_cut_at_its_edges() {
    // A pane narrower than the reading column: the card is all words.
    for width in [200.0, 600.0, 780.0] {
        let narrow = card(-12.0, width);
        let slabs = slabs(narrow, width / 2.0 - 12.0, COLUMN, 1.0, 0.3);
        assert_eq!(slabs, vec![Slab { x0: -12.0, x1: width - 12.0, shown0: 0.3, shown1: 0.3 }], "{width} wide");
    }
    // A pane a little wider: the margins are less than a feather, and the feather is cut at the card's edge, where it has not gone to nothing.
    let semi = card(-12.0, 900.0);
    let slabs = slabs(semi, 438.0, COLUMN, 1.0, 0.3);
    assert_tiles(semi, &slabs);
    assert!(slabs[0].shown0 > 0.3 && slabs[0].shown0 < 1.0, "the edge of the card is part way out of the veil: {:?}", slabs[0]);
}

#[test]
fn slabs_are_asked_of_cards_and_numbers_that_are_not_what_they_should_be_and_each_answer_is_a_tiling_or_nothing() {
    let nothing = [
        Rect::new(0.0, 0.0, 0.0, 600.0),
        Rect::new(0.0, 0.0, -5.0, 600.0),
        Rect::new(f32::NAN, 0.0, 800.0, 600.0),
        Rect::new(0.0, 0.0, f32::NAN, 600.0),
        Rect::new(0.0, 0.0, f32::INFINITY, 600.0),
        Rect::new(f32::NEG_INFINITY, 0.0, 800.0, 600.0),
    ];
    for card in nothing {
        assert!(slabs(card, 400.0, COLUMN, 1.0, 0.5).is_empty(), "{card:?} has no width that can be told");
    }
    let wide = card(0.0, 1600.0);
    // A column that is no width: the whole card is under the words' share, which is the safe side.
    for column in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(slabs(wide, 800.0, column, 1.0, 0.5), vec![Slab { x0: 0.0, x1: 1600.0, shown0: 0.5, shown1: 0.5 }], "column {column}");
    }
    // A centre that is not a number is the card's own.
    assert_eq!(slabs(wide, f32::NAN, COLUMN, 1.0, 0.5), slabs(wide, 800.0, COLUMN, 1.0, 0.5));
    // A centre far off, or a column far wider than any card: still a tiling, and never more slabs than the most.
    for (centre, column) in [(-1.0e6, COLUMN), (1.0e6, COLUMN), (800.0, 1.0e30), (1.0e30, 1.0e30), (800.0, 1.0e-30), (0.0, COLUMN), (1600.0, COLUMN)] {
        assert_tiles(wide, &slabs(wide, centre, column, 1.0, 0.5));
    }
    // Shares that are not shares are clamped, and a share that is not a number is all veil.
    let clamped = slabs(wide, 800.0, COLUMN, 7.0, -3.0);
    assert_tiles(wide, &clamped);
    assert_eq!((clamped[0].shown0, clamped[clamped.len() / 2].shown0), (1.0, 0.0));
    let unknown = slabs(wide, 800.0, COLUMN, f32::NAN, f32::NAN);
    assert_tiles(wide, &unknown);
    assert!(unknown.iter().all(|slab| slab.shown0 == 0.0 && slab.shown1 == 0.0), "a share that is not a number is none of the scene");
    // A card of a million points and one of a hair.
    assert_tiles(card(0.0, 1.0e6), &slabs(card(0.0, 1.0e6), 5.0e5, COLUMN, 1.0, 0.5));
    assert_tiles(card(0.0, 0.5), &slabs(card(0.0, 0.5), 0.25, COLUMN, 1.0, 0.5));
    // The most slabs is what the table of them says, so the painter's quads are counted.
    let most = slabs(card(0.0, 4000.0), 2000.0, COLUMN, 1.0, 0.2);
    assert!(most.len() <= MOST_SLABS && most.len() >= 2 * STEPS, "{} slabs", most.len());
}

#[test]
fn the_columns_of_the_canvas_that_the_words_stand_over_are_the_middle_ones_with_a_neighbour_each_side() {
    let (cols, _) = BLOCKS;
    // A wide card, a 16:9 canvas as wide as the card: the column is 780 of 1600, a little under half of the canvas.
    let wide = Rect::new(0.0, 0.0, 1600.0, 900.0);
    let run = block_columns(wide, 16.0 / 9.0, 800.0, COLUMN, cols);
    assert_eq!(run, 3..13, "blocks 4 to 11 hold the column, with a neighbour at each side: {run:?}");
    // A card that is high for its width has a canvas wider than itself (the picture covers it), and the column is a smaller share of it.
    let high = Rect::new(0.0, 0.0, 1000.0, 1000.0);
    let tall = block_columns(high, 16.0 / 9.0, 500.0, COLUMN, cols);
    assert!(tall.start > 0 && tall.end < cols && tall.len() < 12, "{tall:?}");
    // A pane no wider than the column has all of what it shows of the canvas under the words (the canvas is wider than the card, and the blocks at its two ends are out of sight).
    assert_eq!(block_columns(Rect::new(0.0, 0.0, 700.0, 700.0), 16.0 / 9.0, 350.0, COLUMN, cols), 1..15);
    // Always a run that is inside the canvas and not empty, whatever the card.
    for width in [100.0, 400.0, 780.0, 900.0, 1280.0, 1920.0, 3840.0, 7680.0] {
        for height in [200.0, 600.0, 900.0, 2160.0] {
            for aspect in [0.5, 1.0, 16.0 / 9.0, 3.0] {
                let run = block_columns(Rect::new(-12.0, -36.0, width, height), aspect, width / 2.0 - 12.0, COLUMN, cols);
                assert!(run.start < run.end && run.end <= cols, "{width}x{height} at {aspect}: {run:?}");
            }
        }
    }
}

#[test]
fn the_columns_of_a_canvas_are_every_column_where_nothing_can_be_told() {
    let all = 0..16;
    let card = Rect::new(0.0, 0.0, 1600.0, 900.0);
    assert_eq!(block_columns(card, 16.0 / 9.0, 800.0, COLUMN, 0), 0..0, "no blocks, no columns");
    for aspect in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(block_columns(card, aspect, 800.0, COLUMN, 16), all, "aspect {aspect}");
    }
    for column in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(block_columns(card, 16.0 / 9.0, 800.0, column, 16), all, "column {column}");
    }
    assert_eq!(block_columns(card, 16.0 / 9.0, f32::NAN, COLUMN, 16), all);
    for bad in [Rect::new(0.0, 0.0, 0.0, 900.0), Rect::new(0.0, 0.0, 1600.0, 0.0), Rect::new(f32::NAN, 0.0, 1600.0, 900.0), Rect::new(0.0, 0.0, f32::NAN, 900.0), Rect::new(f32::INFINITY, 0.0, 1600.0, 900.0)] {
        assert_eq!(block_columns(bad, 16.0 / 9.0, 800.0, COLUMN, 16), all, "{bad:?}");
    }
    // A centre far outside the canvas still gives a run that is a run, inside the blocks.
    for centre in [-1.0e9, 1.0e9, 1.0e30] {
        let run = block_columns(card, 16.0 / 9.0, centre, COLUMN, 16);
        assert!(run.start < run.end && run.end <= 16, "{run:?}");
    }
}

/// A scene's blocks: every place of the canvas's sixteen columns by twelve rows, `inside` of them the colour of the columns the words stand over and `beside` the rest.
fn scene(columns: &Range<usize>, inside: Hsla, beside: Hsla) -> Vec<(usize, Hsla)> {
    let mut blocks = Vec::new();
    for _row in 0..BLOCKS.1 {
        for column in 0..BLOCKS.0 {
            blocks.push((column, if columns.contains(&column) { inside } else { beside }));
        }
    }
    blocks
}

fn grey(value: f32) -> Hsla {
    Hsla::from(Rgba { r: value, g: value, b: value, a: 1.0 })
}

/// Every look there is: the two of the house and each scheme.
fn looks() -> Vec<(String, Theme)> {
    [("Cursio Dark", Theme::new(Appearance::Dark)), ("Cursio Light", Theme::new(Appearance::Light))]
        .into_iter()
        .map(|(name, theme)| (name.to_string(), theme))
        .chain(schemes::all().iter().map(|scheme| (scheme.name.to_string(), Theme::from_scheme(scheme))))
        .collect()
}

#[test]
fn the_share_of_the_words_is_measured_on_the_columns_they_stand_over_and_on_no_others() {
    let dark = Theme::new(Appearance::Dark);
    let columns = 4..12;
    // White beside the column and the pane's own colour in it: the words bear all of it, though a white scene as a whole would take nearly none.
    let own = Hsla { a: 1.0, ..pane(dark) };
    let blocks = scene(&columns, own, grey(1.0));
    assert_eq!(share_in(&dark, &blocks, &columns), 1.0, "what is beside the column is no place the words stand");
    let all: Vec<Hsla> = blocks.iter().map(|(_, tone)| *tone).collect();
    assert!(share_for(&dark, &all) < 0.25, "and the share of the whole scene is a good deal less: {}", share_for(&dark, &all));
    // White in the column: the share is what it was for the whole scene.
    let bright = scene(&columns, grey(1.0), grey(0.0));
    let bright_tones: Vec<Hsla> = bright.iter().filter(|(column, _)| columns.contains(column)).map(|(_, tone)| *tone).collect();
    assert_eq!(share_in(&dark, &bright, &columns), share_for(&dark, &bright_tones));
    assert!(share_in(&dark, &bright, &columns) < 0.25, "white under the words on the dark look is borne quietly");
    // A run that holds no place of the scene has nothing to hold back.
    assert_eq!(share_in(&dark, &blocks, &(20..30)), 1.0);
}

#[test]
fn the_words_read_what_the_look_asks_over_the_darkest_scene_the_lightest_and_one_bright_beside_the_column_in_every_look_with_the_margins_whole() {
    let all = looks();
    assert!(all.len() >= 16, "{} looks", all.len());
    let card = card(-12.0, 1584.0);
    let centre = 780.0;
    let columns = block_columns(card, 16.0 / 9.0, centre, COLUMN, BLOCKS.0);
    assert!(columns.start > 0 && columns.end < BLOCKS.0, "the column leaves margins of the canvas: {columns:?}");
    let mut checked = 0;
    for (name, theme) in &all {
        let ground = pane(*theme);
        // The scenes: the darkest, the lightest, one with the strongest colour of every hue, and a scene that is the opposite of the look beside the column and the extreme of it in the column.
        let mut scenes = vec![("darkest", scene(&columns, grey(0.0), grey(0.0))), ("lightest", scene(&columns, grey(1.0), grey(1.0)))];
        for (hue, colour) in [("red", Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }), ("green", Rgba { r: 0.0, g: 1.0, b: 0.0, a: 1.0 }), ("blue", Rgba { r: 0.0, g: 0.0, b: 1.0, a: 1.0 })] {
            scenes.push((hue, scene(&columns, Hsla::from(colour), Hsla::from(colour))));
        }
        scenes.push(("light column, dark margins", scene(&columns, grey(1.0), grey(0.0))));
        scenes.push(("dark column, light margins", scene(&columns, grey(0.0), grey(1.0))));
        for (what, blocks) in &scenes {
            let under = share_in(theme, blocks, &columns);
            assert!((0.0..=1.0).contains(&under), "{name}: {what}: {under}");
            let slabs = slabs(card, centre, COLUMN, 1.0, under);
            assert_tiles(card, &slabs);
            for (state, calm) in [("the empty room", 0.0f32), ("behind a conversation", 1.0)] {
                // How much shows under the words in that state, after the calm (the session cannot lift it past `under`).
                let shown = under * calmed(calm);
                let slabs = super::slabs(card, centre, COLUMN, 1.0, shown);
                // The words stand in the column, wherever in it: across it, the slabs leave `shown` of the scene.
                for step in 0..=40 {
                    let x = centre - COLUMN / 2.0 + COLUMN * step as f32 / 40.0;
                    let slab = slabs.iter().find(|slab| x >= slab.x0 && x <= slab.x1).expect("a slab holds the point");
                    let along = (x - slab.x0) / (slab.x1 - slab.x0);
                    let left = slab.shown0 + (slab.shown1 - slab.shown0) * along;
                    assert!((left - shown).abs() < 1e-4, "{name}: {what}: {state}: at {x} of the column the veil leaves {left}, not {shown}");
                }
                // The colour under a word is the scene's strongest tone of the column at that share over the pane; the three words read over it as much as the look asks.
                for (column, tone) in blocks.iter().filter(|(column, _)| columns.contains(column)).take(BLOCKS.0) {
                    let seen = over(Hsla { a: tone.a * shown, ..*tone }, ground);
                    for (word_name, word) in [("text", theme.text), ("dim", theme.text_dim), ("faint", theme.text_faint)] {
                        let bare = contrast(over(word, ground), ground);
                        let asked = bare.min(FAINT_LEAST);
                        let held = contrast(over(word, seen), seen);
                        assert!(held + 0.02 >= asked, "{name}: {what}: {state}: the {word_name} words read {held:.2} over column {column}, and ask {asked:.2}");
                        if word_name == "text" {
                            assert!(held + 0.02 >= FAINT_LEAST, "{name}: {what}: {state}: the text itself reads {held:.2}, under the 4.5 of the web's AA");
                        }
                        checked += 1;
                    }
                }
            }
            // Beside the column the scene is shown whole: the margins' share is all of it, whatever the words bear.
            assert_eq!((slabs[0].shown0, slabs[0].shown1), (1.0, 1.0), "{name}: {what}: the left margin shows the scene whole");
            let last = slabs[slabs.len() - 1];
            assert_eq!((last.shown0, last.shown1), (1.0, 1.0), "{name}: {what}: and the right one");
        }
    }
    assert_eq!(checked, all.len() * 7 * 2 * BLOCKS.0 * 3, "every look, scene and state was looked at for the three words");
}
