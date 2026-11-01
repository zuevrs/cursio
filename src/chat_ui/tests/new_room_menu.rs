//! Where a menu of the footer opens while the field of an empty Thread stands in the middle of the pane (`newroom::menu_place`, `build115` t1),
//! and how tall each menu is by its plan (`newroom::menus`): the rule that keeps the field where it is when a menu opens, the one pane height
//! at which it has to come down after all, and the arithmetic of the plans.

use super::*;
use crate::chat_options::{self, ModeControl, ModeRow, OtherControl, OtherKind, ValueRow};
use crate::chat_ui::newroom::{covers_head, menu_list_for, menu_place, menus, MenuPlace, CHIP_UNDER_CARD, MENU_HIGH, MENU_OVER_CHIP, MENU_UNDER_CHIP};
use gpui_kit::Anchor;

/// How far under the top of a pane `height` points tall the card of the field stands, with the block of the room (the row of 32 and the card
/// of 83) in the middle of it: the same arithmetic as `the_rule_that_brings_the_field_down_is_the_height_of_the_list_and_the_room_over_the_field`.
pub(super) fn card_under_top(height: f32) -> f32 {
    (height - 115.0) / 2.0 + 32.0
}

/// How far the foot of that pane is under the top of the card.
fn foot_under_card(height: f32) -> f32 {
    height - card_under_top(height)
}

fn place_in(height: f32, menu: f32) -> MenuPlace {
    menu_place(card_under_top(height), foot_under_card(height), menu)
}

/// A menu that fits between the chip and the head opens over the chip, one that does not but fits between the chip and the foot opens under it,
/// and one that fits in neither brings the field down. The edges are whole: a menu as tall as the room is in it.
#[test]
fn a_menu_opens_over_its_chip_where_it_clears_the_head_else_under_it_where_it_clears_the_foot_else_the_field_comes_down() {
    // The chip stands 44 under the card's top and a menu ends 4 over it. A card 300 under the top: 340 over the chip's top, less the 4, is 340.
    assert_eq!(menu_place(300.0, 400.0, 200.0), MenuPlace::Above);
    assert_eq!(menu_place(300.0, 400.0, CHIP_UNDER_CARD + 300.0 - MENU_OVER_CHIP), MenuPlace::Above, "as tall as the room over the chip: it is in it");
    assert_eq!(menu_place(300.0, 400.0, CHIP_UNDER_CARD + 300.0 - MENU_OVER_CHIP + 1.0), MenuPlace::Glide, "a point more, and the room under it is less");
    // The card is near the top (100): 140 over the chip, and 500 from the card's top to the foot leaves 500 - 44 - 28 - 4 under it.
    let under = 500.0 - CHIP_UNDER_CARD - slots::HEIGHT - MENU_UNDER_CHIP;
    assert_eq!(menu_place(100.0, 500.0, 200.0), MenuPlace::Below);
    assert_eq!(menu_place(100.0, 500.0, under), MenuPlace::Below);
    assert_eq!(menu_place(100.0, 500.0, under + 1.0), MenuPlace::Glide, "a point more and neither has room");
    assert_eq!(menu_place(100.0, 150.0, 200.0), MenuPlace::Glide);
    assert_eq!(menu_place(0.0, 0.0, 0.0), MenuPlace::Above, "no menu is in no one's way");
}

/// A menu that clears the head is the same fact as a list of its reach that does not cover it (`covers_head`): the field is brought down for a
/// menu by the rule that brings it down for a list of offers, so the two cannot disagree.
#[test]
fn a_menu_clears_the_head_exactly_where_the_list_of_its_reach_does() {
    for anchor in (0..=700).step_by(7) {
        for menu in (0..=360).step_by(5) {
            let (anchor, menu) = (anchor as f32, menu as f32);
            let clears = menu_place(anchor, 10_000.0, menu) == MenuPlace::Above;
            assert_eq!(clears, !covers_head(anchor, 0.0, menu_list_for(menu)), "card {anchor} under the top, menu {menu} tall");
        }
    }
}

/// The chips of the footer stand under the middle of the pane (the card is 83 tall and its chips are near its foot), so the room under a chip is
/// always less than the room over it, and a menu that has no room over its chip has none under it either: `Below` is a place for a field that is
/// not in the middle, and the empty Thread never needs it.
#[test]
fn the_room_under_a_chip_is_never_more_than_the_room_over_it() {
    for height in 300..=1200 {
        let height = height as f32;
        let over = card_under_top(height) + CHIP_UNDER_CARD - MENU_OVER_CHIP;
        let under = foot_under_card(height) - CHIP_UNDER_CARD - slots::HEIGHT - MENU_UNDER_CHIP;
        assert!(under < over, "at {height}: {under} under the chip, {over} over it");
        for menu in (0..=360).step_by(10) {
            assert_ne!(place_in(height, menu as f32), MenuPlace::Below, "at {height} a menu of {menu}");
        }
    }
}

/// The table: a menu of 100, 230 and 360 points (a short mode menu, the model's first menu with its block, the most any menu is) over the heights of
/// a pane from 300 to 1200. A menu has its place over its chip from `2 * menu - 29` points of pane, never goes back to bringing the field down as
/// the pane grows, and a pane under that brings it down.
#[test]
fn a_menu_has_its_place_over_its_chip_from_the_pane_height_that_its_reach_needs_and_never_loses_it_again() {
    for menu in [100.0f32, 230.0, MENU_HIGH] {
        let from = 2.0 * menu - 29.0;
        let mut had = false;
        for height in (300..=1200).step_by(25) {
            let height = height as f32;
            let place = place_in(height, menu);
            assert_eq!(place == MenuPlace::Above, height >= from, "a menu of {menu} in a pane of {height} (from {from}): {place:?}");
            assert_eq!(place == MenuPlace::Glide, height < from, "a menu of {menu} in a pane of {height} (from {from}): {place:?}");
            if place == MenuPlace::Above {
                had = true;
            }
            assert!(!had || place == MenuPlace::Above, "the place is kept as the pane grows: {height}");
        }
    }
    // The old rule took every menu for 360: a pane under 691 brought the field down for every one of them, and a 230 one has room from 431.
    assert_eq!(place_in(560.0, MENU_HIGH), MenuPlace::Glide);
    assert_eq!(place_in(560.0, 230.0), MenuPlace::Above, "the model's menu in a pane of 560 does not move the field any more");
    assert_eq!(place_in(430.0, 230.0), MenuPlace::Glide);
    assert_eq!(place_in(432.0, 230.0), MenuPlace::Above);
}

/// A menu opens over its chip (its foot held at the chip) or under it (its top held at the chip); the field coming down puts it over its chip at the
/// foot of the pane.
#[test]
fn the_corner_that_is_held_at_the_chip_is_the_foot_over_it_and_the_top_under_it() {
    assert_eq!(MenuPlace::Above.anchor(), Anchor::BottomLeft);
    assert_eq!(MenuPlace::Below.anchor(), Anchor::TopLeft);
    assert_eq!(MenuPlace::Glide.anchor(), Anchor::BottomLeft);
}

fn mode_of(rows: &[(&str, &str)]) -> ModeControl {
    ModeControl {
        id: "mode".into(),
        chip: "Plan".into(),
        bar: "Plan".into(),
        rows: rows.iter().map(|(title, note)| ModeRow { value: title.to_lowercase(), title: title.to_string(), note: note.to_string(), current: false }).collect(),
        name: "Mode".into(),
        usual: false,
    }
}

fn values_of(rows: usize, note: Option<&str>) -> OtherControl {
    OtherControl {
        id: "sandbox".into(),
        name: "Sandbox".into(),
        kind: OtherKind::Values,
        note: note.map(str::to_string),
        rows: (0..rows).map(|n| ValueRow { value: format!("v{n}"), title: format!("Value {n}"), note: None, current: n == 0 }).collect(),
        chip: Some("workspace-write".into()),
        marked: false,
    }
}

/// The arithmetic of the plan of the mode's menu: the library's air (10), a row of 30 where the value has no note and one of 26 and the lines of its
/// note (15 each) where it has, two between rows.
#[test]
fn the_mode_menu_is_the_air_of_the_library_and_a_row_for_each_value_and_a_note_adds_its_lines() {
    assert_eq!(menus::mode(&mode_of(&[("Default", ""), ("Plan", ""), ("Auto", "")])), 10.0 + 3.0 * 30.0 + 2.0 * 2.0);
    // A note of one short line: 8 of padding, 18 for the name and 15.
    let one = menus::mode(&mode_of(&[("Plan", "Drafts a plan first")]));
    assert_eq!(one, 10.0 + 8.0 + 18.0 + 15.0);
    // A long note is counted in more lines, never fewer: 140 letters in 44 a line.
    let long = "x".repeat(140);
    let many = menus::mode(&mode_of(&[("Plan", long.as_str())]));
    assert_eq!(many, 10.0 + 8.0 + 18.0 + 4.0 * 15.0);
    assert!(many > one);
    // Eight rows with two lines each are more than a menu is let be: the menu scrolls past 360 and is taken as 360.
    let two_lines = "y".repeat(60);
    let tall = mode_of(&[("A", two_lines.as_str()); 8]);
    assert_eq!(menus::mode(&tall), MENU_HIGH);
}

/// Hostile plans: no rows, a note of nothing, a note of lines, family emoji, a flag, accents and right-to-left words (counted as letters, which
/// is never fewer than the lines they take), a huge note. None is NaN, none is under the air of the library, none is over what a menu is let be.
#[test]
fn a_plan_that_is_empty_or_odd_has_a_height_that_is_a_number_between_the_air_and_the_most_a_menu_is() {
    assert_eq!(menus::mode(&mode_of(&[])), 10.0, "no rows: the air alone");
    let huge = "w".repeat(100_000);
    let words = ["", " ", "\n", "a\nb\nc", "👨‍👩‍👧‍👦 family", "🇸🇪🇳🇴 flags", "é́é́é́ accents", "שלום עולם כולם", huge.as_str()];
    for note in words {
        let height = menus::mode(&mode_of(&[("Plan", note)]));
        assert!((10.0..=MENU_HIGH).contains(&height) && height.is_finite(), "{note:?}: {height}");
        let other = menus::other(&values_of(2, Some(note)));
        assert!((10.0..=MENU_HIGH).contains(&other) && other.is_finite(), "{note:?}: {other}");
    }
    assert!(menus::mode(&mode_of(&[("Plan", "a\nb\nc")])) > menus::mode(&mode_of(&[("Plan", "a")])), "a line break is a line");
}

/// Chinese, Japanese, Korean and emoji are as wide as two letters of the small print: a note in them takes more lines than as many letters of
/// Latin, and never fewer than it takes when it is drawn (one em a letter, about twice the width the count takes a Latin letter to be).
#[test]
fn a_note_in_wide_letters_is_counted_in_more_lines_than_the_same_number_of_narrow_ones() {
    let latin = "a".repeat(40);
    let wide = "漢".repeat(40);
    let narrow = menus::mode(&mode_of(&[("Plan", latin.as_str())]));
    let broad = menus::mode(&mode_of(&[("Plan", wide.as_str())]));
    assert!(broad > narrow, "forty wide letters ({broad}) take more lines than forty narrow ones ({narrow})");
    assert!(broad <= MENU_HIGH && broad.is_finite());
    let kana = menus::other(&values_of(2, Some("これは、設定の説明です。長い文章でも、行の数は少なく数えません。")));
    assert!(kana > menus::other(&values_of(2, None)), "{kana}");
}

/// The menu of an option that is chosen among values has the name at its head, what the option is for under it, and a row for each value; a
/// switch is one row with its note under its name.
#[test]
fn the_menu_of_an_option_is_its_name_its_note_and_a_row_for_each_value_and_a_switch_is_one_row() {
    assert_eq!(menus::other(&values_of(3, None)), 10.0 + 4.0 * 30.0 + 3.0 * 2.0, "the name and three values");
    let noted = menus::other(&values_of(3, Some("How the agent is fenced")));
    assert_eq!(noted, 10.0 + 4.0 * 30.0 + 30.0 + 4.0 * 2.0, "and the note, a row as high as the others where it is one line");
    let switch = OtherControl {
        id: "fast".into(),
        name: "Fast mode".into(),
        kind: OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() },
        note: Some("Faster, at twice the price".into()),
        rows: Vec::new(),
        chip: None,
        marked: false,
    };
    assert_eq!(menus::other(&switch), 10.0 + 8.0 + 18.0 + 15.0);
}

/// The first menu: a row of 30 for each part and each row below the second hairline, a hairline of 5 where `render` puts one (over the model
/// where it is not the first row, over the rows below it, over the block), two between children, the block of the levels where the agent has an
/// order for them (and then no row of `Effort`), and the row of the agent at its head where the window can switch it.
#[test]
fn the_first_menu_counts_its_rows_its_hairlines_and_the_block_of_the_levels() {
    let words = ["low", "medium", "high", "xhigh", "max"];
    let model = |levels: usize, models: usize| chat_options::ModelControl {
        id: "model".into(),
        chip: "Alpha".into(),
        level: None,
        mark: "Claude".into(),
        searchable: false,
        rows: (0..models)
            .map(|n| chat_options::ModelRow { value: format!("m{n}"), title: format!("M{n}"), tip: None, thinks: false, group: String::new(), current: n == 0 })
            .collect(),
        levels_id: (levels > 0).then(|| "effort".to_string()),
        levels_title: "Effort".into(),
        levels: (0..levels)
            .map(|n| chat_options::LevelRow { value: words[n].into(), label: words[n].into(), tip: None, current: n == 0 })
            .collect(),
        levels_note: None,
        fast: None,
        context: None,
    };
    // One model row and nothing else: the air and the row.
    assert_eq!(menus::first(&model(0, 3), 0, false), 10.0 + 30.0);
    // Two levels are no track: the row of Effort and the row of Model, and the hairline over the model.
    assert_eq!(menus::first(&model(2, 3), 0, false), 10.0 + 2.0 * 30.0 + 5.0 + 2.0 * 2.0);
    // Five levels are a block: no row of Effort, the model, a hairline, the block (120 where the agent words none of its levels, and two lines of the small
    // print more where it words them; a window test holds it to the block drawn).
    assert!(crate::chat_ui::effort_card::takes_a_card(&model(5, 3)), "five levels in order are a block");
    let block = menus::first(&model(5, 3), 0, false);
    assert_eq!(block, 10.0 + 30.0 + 5.0 + 120.0 + 2.0 * 2.0 + 0.0, "the model, a hairline and the block: three children, so two gaps");
    let mut worded = model(5, 3);
    worded.levels[2].tip = Some("what it does at this level".into());
    assert_eq!(menus::first(&worded, 0, false), block + 2.0 * 15.0, "one word of a level keeps two lines under the track for all of them");
    // The row of the agent at its head, and the rows below the second hairline, each add a row, and the hairline over the last.
    let more = menus::first(&model(0, 3), 2, true);
    assert_eq!(more, 10.0 + 4.0 * 30.0 + 2.0 * 5.0 + 5.0 * 2.0, "the agent, the model, two rows more: a hairline over the model and one over the two, six children");
}
