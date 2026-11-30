//! Where a menu of the footer opens while the field of an empty Thread stands in the middle of the pane (`newroom::menu_place`, `build115` t1),
//! and how tall each menu is by its plan (`newroom::menus`): the rule that keeps the field where it is when a menu opens, the one pane height
//! at which it has to come down after all, and the arithmetic of the plans.

use crate::chat_options::{self, OtherControl, OtherKind, ValueRow};
#[cfg(unix)]
use crate::chat_options::{ModeControl, ModeRow};
use crate::chat_ui::field::{self, Shape};
use crate::chat_ui::newroom::{covers_head, menu_list_for, menu_place, model_menu_gap, menus, MenuPlace, MENU_HIGH, MENU_OVER_CHIP, MENU_UNDER_CHIP};
use crate::chat_ui::slots;
use gpui_kit::Anchor;

/// How far under the top of the card the chips of the foot line stand in a shape of the card: the card and the gap under it that the line stands after (the model's chip is in the card:
/// `field::model_under`).
fn chip_under(shape: Shape) -> f32 {
    field::chip_under(shape)
}

/// How high the block of the room is in the middle of the pane when the card is `shape`: the card and the foot row under it, which holds its room whether anything stands in it
/// or not (`field::FOOT_ROOM`: its gap under the card and the line of 20). Nothing stands over the card: the foot line says where
/// the Thread works at every width, and the row over the field is the room's only for a Thread with no agent.
pub(super) fn block_of(shape: Shape) -> f32 {
    field::rest_height(shape) + field::FOOT_ROOM
}

/// How far under the top of a pane `height` points tall the card of the field stands, with the block of the room (the card and its foot row)
/// in the middle of it: the same arithmetic as `the_rule_that_brings_the_field_down_is_the_height_of_the_list_and_the_room_over_the_field`.
pub(super) fn card_under_top(height: f32, shape: Shape) -> f32 {
    (height - block_of(shape)) / 2.0
}

/// How far the foot of that pane is under the top of the card.
fn foot_under_card(height: f32, shape: Shape) -> f32 {
    height - card_under_top(height, shape)
}

fn place_in(height: f32, menu: f32, shape: Shape) -> MenuPlace {
    menu_place(card_under_top(height, shape), foot_under_card(height, shape), menu, chip_under(shape))
}

/// The pane height from which a menu `menu` tall has its place over its chip, for a shape of the card: the room over the chip is the card's
/// distance from the top of the pane (the block is in the middle) and the chip's own, less the four that a menu ends over it. The block counts once and the chip's place twice,
/// so a gap under the card that is in both lowers the height by what it is.
fn from_height(menu: f32, shape: Shape) -> f32 {
    2.0 * menu + block_of(shape) - 2.0 * (chip_under(shape) - MENU_OVER_CHIP)
}

/// A menu that fits between the chip and the head opens over the chip, one that does not but fits between the chip and the foot opens under it,
/// and one that fits in neither brings the field down. The edges are whole: a menu as tall as the room is in it.
#[test]
fn a_menu_opens_over_its_chip_where_it_clears_the_head_else_under_it_where_it_clears_the_foot_else_the_field_comes_down() {
    // The chip stands `chip` under the card's top (`field::chip_under`) and a menu ends 4 over it. A card 300 under the
    // top: `300 + chip` over the chip's top, less the 4.
    for shape in [Shape::Stacked, Shape::OneRow] {
        let chip = chip_under(shape);
        // The foot is 300 under the chip's own place, so the room under the chip is 300 less the chip's own height and the 4 it keeps: less than over it. (The chips of the foot line are
        // `field::FOOT_CHIP` high, 20: mended with build305, which had the 28 of the card's controls here, and again with the line of 20 that was 24.)
        let foot = chip + field::FOOT_CHIP + MENU_UNDER_CHIP + 300.0;
        assert_eq!(menu_place(300.0, foot, 200.0, chip), MenuPlace::Above, "{shape:?}");
        assert_eq!(menu_place(300.0, foot, chip + 300.0 - MENU_OVER_CHIP, chip), MenuPlace::Above, "{shape:?}: as tall as the room over the chip: it is in it");
        assert_eq!(menu_place(300.0, foot, chip + 300.0 - MENU_OVER_CHIP + 1.0, chip), MenuPlace::Glide, "{shape:?}: a point more, and the room under it is less");
        // The card is near the top (100): `100 + chip - 4` over the chip, and 500 from the card's top to the foot leaves 500 - chip - 20 - 4 under it.
        let under = 500.0 - chip - field::FOOT_CHIP - MENU_UNDER_CHIP;
        let over = 100.0 + chip - MENU_OVER_CHIP;
        let between = (over + 1.0).min(under);
        assert_eq!(menu_place(100.0, 500.0, between, chip), MenuPlace::Below, "{shape:?}");
        assert_eq!(menu_place(100.0, 500.0, under, chip), MenuPlace::Below, "{shape:?}");
        assert_eq!(menu_place(100.0, 500.0, under + 1.0, chip), MenuPlace::Glide, "{shape:?}: a point more and neither has room");
        assert_eq!(menu_place(100.0, 150.0, 200.0, chip), MenuPlace::Glide, "{shape:?}");
        assert_eq!(menu_place(0.0, 0.0, 0.0, chip), MenuPlace::Above, "{shape:?}: no menu is in no one's way");
    }
    // The model's chip is in the card: 40 and 8 under its top. A menu of 336 ends over a chip that stands 40 under the card's top exactly where the room over it ends (300 + 40 - 4).
    assert_eq!(field::model_under(Shape::Stacked), 40.0);
    assert_eq!(field::model_under(Shape::OneRow), 8.0);
    assert_eq!(menu_place(300.0, 400.0, 336.0, 40.0), MenuPlace::Above);
    assert_eq!(menu_place(100.0, 500.0, 200.0, 40.0), MenuPlace::Below);
}

/// A menu that clears the head is the same fact as a list of its reach that does not cover it (`covers_head`): the field is brought down for a
/// menu by the rule that brings it down for a list of offers, so the two cannot disagree.
#[test]
fn a_menu_clears_the_head_exactly_where_the_list_of_its_reach_does() {
    for shape in [Shape::Stacked, Shape::OneRow] {
        let chip = chip_under(shape);
        for anchor in (0..=700).step_by(7) {
            for menu in (0..=360).step_by(5) {
                let (anchor, menu) = (anchor as f32, menu as f32);
                let clears = menu_place(anchor, 10_000.0, menu, chip) == MenuPlace::Above;
                assert_eq!(clears, !covers_head(anchor, 0.0, menu_list_for(menu, chip)), "{shape:?}: card {anchor} under the top, menu {menu} tall");
            }
        }
    }
}

/// The chips of the footer stand under the middle of the pane (under the card, which is the row or the stacked one), so the room under a chip is
/// always less than the room over it, and a menu that has no room over its chip has none under it either: `Below` is a place for a field that is
/// not in the middle, and the empty Thread never needs it.
#[test]
fn the_room_under_a_chip_is_never_more_than_the_room_over_it() {
    for shape in [Shape::Stacked, Shape::OneRow] {
        let chip = chip_under(shape);
        for height in 300..=1200 {
            let height = height as f32;
            let over = card_under_top(height, shape) + chip - MENU_OVER_CHIP;
            let under = foot_under_card(height, shape) - chip - field::FOOT_CHIP - MENU_UNDER_CHIP;
            assert!(under < over, "{shape:?} at {height}: {under} under the chip, {over} over it");
            for menu in (0..=360).step_by(10) {
                assert_ne!(place_in(height, menu as f32, shape), MenuPlace::Below, "{shape:?} at {height} a menu of {menu}");
            }
        }
    }
}

/// The table: a menu of 100, 230 and 360 points (a short mode menu, the model's first menu with its block, the most any menu is) over the heights of
/// a pane from 300 to 1200. A menu has its place over its chip from the pane height that `from_height` says for the shape of the card (the block of the room in the middle, and the chips
/// under the card). It never goes back to bringing the field down as the pane grows, and a pane under that brings it down.
#[test]
fn a_menu_has_its_place_over_its_chip_from_the_pane_height_that_its_reach_needs_and_never_loses_it_again() {
    for shape in [Shape::Stacked, Shape::OneRow] {
        for menu in [100.0f32, 230.0, MENU_HIGH] {
            let from = from_height(menu, shape);
            let mut had = false;
            for height in (300..=1200).step_by(25) {
                let height = height as f32;
                let place = place_in(height, menu, shape);
                assert_eq!(place == MenuPlace::Above, height >= from, "{shape:?}: a menu of {menu} in a pane of {height} (from {from}): {place:?}");
                assert_eq!(place == MenuPlace::Glide, height < from, "{shape:?}: a menu of {menu} in a pane of {height} (from {from}): {place:?}");
                if place == MenuPlace::Above {
                    had = true;
                }
                assert!(!had || place == MenuPlace::Above, "{shape:?}: the place is kept as the pane grows: {height}");
            }
        }
    }
    // The old rule took every menu for 360, which brought the field down for every one of them in a low pane: a 230 one has room over its chip in a pane of 560, in both shapes, and the field
    // does not move for it; the longest menu has not, in the stacked card.
    assert_eq!(place_in(560.0, MENU_HIGH, Shape::Stacked), MenuPlace::Glide);
    assert_eq!(place_in(560.0, 230.0, Shape::Stacked), MenuPlace::Above, "the model's menu in a pane of 560 does not move the field any more");
    assert_eq!(place_in(560.0, 230.0, Shape::OneRow), MenuPlace::Above);
}

/// A menu opens over its chip (its foot held at the chip) or under it (its top held at the chip); the field coming down puts it over its chip at the
/// foot of the pane.
#[test]
fn the_corner_that_is_held_at_the_chip_is_the_foot_over_it_and_the_top_under_it() {
    assert_eq!(MenuPlace::Above.anchor(), Anchor::BottomLeft);
    assert_eq!(MenuPlace::Below.anchor(), Anchor::TopLeft);
    assert_eq!(MenuPlace::Glide.anchor(), Anchor::BottomLeft);
}

/// The model's chip stands inside the card of the field, and its menu is held from the CARD: over it the menu's foot is `MENU_OVER_CHIP` over the card's top and under it the menu's top is
/// `MENU_UNDER_CHIP` under the card's foot, in both shapes and at every height of the card, since the chip of a stacked card follows its text down. A menu held from the chip lay over the
/// card's rim by the room between the chip and the rim (`g_model_many`).
#[test]
fn the_models_menu_clears_the_card_its_chip_stands_in_whatever_the_card_is() {
    for shape in [Shape::Stacked, Shape::OneRow] {
        for grown in [0.0, 17.0, 80.0] {
            let card = field::rest_height(shape) + grown;
            let chip_top = field::model_under_in(shape, card);
            assert!(chip_top >= 0.0 && chip_top + slots::HEIGHT <= card, "{shape:?} at {card}: the chip is inside the card");
            // Over: the library holds the menu's foot `gap` over the chip's top, which is `chip_top` under the card's top.
            let over = chip_top - model_menu_gap(MenuPlace::Above, shape, card);
            assert!((over + MENU_OVER_CHIP).abs() < 1e-3, "{shape:?} at {card}: the menu's foot is {MENU_OVER_CHIP} over the card's top, not over the chip: {over}");
            assert_eq!(model_menu_gap(MenuPlace::Glide, shape, card), model_menu_gap(MenuPlace::Above, shape, card), "a menu that glides is held over its chip as one that opens over it");
            // Under: the menu's top is `gap` under the chip's foot.
            let under = chip_top + slots::HEIGHT + model_menu_gap(MenuPlace::Below, shape, card);
            assert!((under - (card + MENU_UNDER_CHIP)).abs() < 1e-3, "{shape:?} at {card}: the menu's top is {MENU_UNDER_CHIP} under the card's foot: {under}");
        }
    }
    // The taller stacked card holds its chip lower, and the menu that opens over it is held that much farther from the chip.
    assert!(model_menu_gap(MenuPlace::Above, Shape::Stacked, 120.0) > model_menu_gap(MenuPlace::Above, Shape::Stacked, 72.0));
}

#[cfg(unix)]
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

/// The arithmetic of the plan of the mode's menu: the library's air (10), a row of 30 where the value has no note and one of 30 and ONE line of its
/// note (14) where it has, two between rows. A row of the menu is a row of the kit of cards, which has 6 points above and under its words, so a note makes a row of 44. Mended for the
/// one column of the menu's rows: the note is one line however long it is (it is cut with an ellipsis), where it was counted in as many lines as its words came to.
#[cfg(unix)]
#[test]
fn the_mode_menu_is_the_air_of_the_library_and_a_row_for_each_value_and_a_note_adds_one_line() {
    assert_eq!(menus::mode(&mode_of(&[("Default", ""), ("Plan", ""), ("Auto", "")]), None), 10.0 + 3.0 * 30.0 + 2.0 * 2.0);
    // A note of one short line: 12 of padding, 18 for the name and 14.
    let one = menus::mode(&mode_of(&[("Plan", "Drafts a plan first")]), None);
    assert_eq!(one, 10.0 + 12.0 + 18.0 + 14.0);
    // A long note is still one line: it is cut, never a second line of the row.
    let long = "x".repeat(140);
    let many = menus::mode(&mode_of(&[("Plan", long.as_str())]), None);
    assert_eq!(many, one);
    // Nine rows with a note each (44 and the gap) are more than a menu is let be: the menu scrolls past 360 and is taken as 360.
    let noted = mode_of(&[("A", "y"); 9]);
    assert_eq!(menus::mode(&noted, None), MENU_HIGH);
}

/// b973: in a pane under 300 points the menu of a chip is as wide as the pane's room (`model_menu::room_of`), so the note of a MODE is cut sooner and its row is as tall as ever: the
/// plan of the mode's menu is one height at every room (a note is one line, `mode_rows::menu_row`), and the notes of the other menus, which wrap, are counted at what is left of the room
/// (the room less the padding), never at the width of a menu that is not drawn.
#[cfg(unix)]
#[test]
fn a_menu_that_is_as_wide_as_a_narrow_panes_room_counts_its_notes_in_more_lines() {
    let note = "z".repeat(60);
    let plan = mode_of(&[("Plan", note.as_str())]);
    assert_eq!(menus::mode(&plan, None), 10.0 + 12.0 + 18.0 + 14.0);
    for room in (120..1200).map(|room| room as f32) {
        assert_eq!(menus::mode(&plan, Some(room)), menus::mode(&plan, None), "a room of {room} points does not make the mode's note a second line: it is cut");
    }
    // An option's menu says the same: the note of a choice is 276 points wide (320 less the padding) and 174 in a room of 218, a switch's note 240 and 138.
    let long = "q".repeat(120);
    let choice = values_of(2, Some(long.as_str()));
    assert!(menus::other(&choice, Some(218.0)) > menus::other(&choice, None), "a note of a choice is in more lines in a narrow room");
    let switch = OtherControl { kind: OtherKind::Switch { on: false, on_value: "on".into(), off_value: "off".into() }, rows: Vec::new(), ..values_of(2, Some(long.as_str())) };
    assert!(menus::other(&switch, Some(218.0)) > menus::other(&switch, None), "and so is the note of a switch");
}

/// Hostile plans: no rows, a note of nothing, a note of lines, family emoji, a flag, accents and right-to-left words (counted as letters, which
/// is never fewer than the lines they take), a huge note. None is NaN, none is under the air of the library, none is over what a menu is let be.
#[cfg(unix)]
#[test]
fn a_plan_that_is_empty_or_odd_has_a_height_that_is_a_number_between_the_air_and_the_most_a_menu_is() {
    assert_eq!(menus::mode(&mode_of(&[]), None), 10.0, "no rows: the air alone");
    let huge = "w".repeat(100_000);
    let words = ["", " ", "\n", "a\nb\nc", "👨‍👩‍👧‍👦 family", "🇸🇪🇳🇴 flags", "é́é́é́ accents", "שלום עולם כולם", huge.as_str()];
    for note in words {
        let height = menus::mode(&mode_of(&[("Plan", note)]), None);
        assert!((10.0..=MENU_HIGH).contains(&height) && height.is_finite(), "{note:?}: {height}");
        let other = menus::other(&values_of(2, Some(note)), None);
        assert!((10.0..=MENU_HIGH).contains(&other) && other.is_finite(), "{note:?}: {other}");
    }
    assert_eq!(menus::mode(&mode_of(&[("Plan", "a\nb\nc")]), None), menus::mode(&mode_of(&[("Plan", "a")]), None), "a line break in a note of the mode is no second line: the note is one line, cut");
}

/// Chinese, Japanese, Korean and emoji are as wide as two letters of the small print: a note that wraps (an option's menu) takes more lines in them than as many letters of
/// Latin, and never fewer than it takes when it is drawn (one em a letter, about twice the width the count takes a Latin letter to be). The note of a mode is one line either way.
#[cfg(unix)]
#[test]
fn a_note_in_wide_letters_is_counted_in_more_lines_than_the_same_number_of_narrow_ones() {
    let latin = "a".repeat(40);
    let wide = "漢".repeat(40);
    let narrow = menus::mode(&mode_of(&[("Plan", latin.as_str())]), None);
    let broad = menus::mode(&mode_of(&[("Plan", wide.as_str())]), None);
    // The note of the mode is one line whatever its letters are (it is cut with an ellipsis), so wide letters change nothing in its row; the notes that wrap are counted by `other`.
    assert_eq!(broad, narrow, "forty wide letters ({broad}) and forty narrow ones ({narrow}) are one line each in the mode's row");
    assert!(broad <= MENU_HIGH && broad.is_finite());
    let kana = menus::other(&values_of(2, Some("これは、設定の説明です。長い文章でも、行の数は少なく数えません。")), None);
    assert!(kana > menus::other(&values_of(2, None), None), "{kana}");
}

/// The menu of an option that is chosen among values has the name at its head, what the option is for under it, and a row for each value; a
/// switch is one row with its note under its name.
#[test]
fn the_menu_of_an_option_is_its_name_its_note_and_a_row_for_each_value_and_a_switch_is_one_row() {
    assert_eq!(menus::other(&values_of(3, None), None), 10.0 + 4.0 * 30.0 + 3.0 * 2.0, "the name and three values");
    let noted = menus::other(&values_of(3, Some("How the agent is fenced")), None);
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
    assert_eq!(menus::other(&switch, None), 10.0 + 8.0 + 18.0 + 15.0);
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
        forced: None,
        ran: None,
        recommended: Vec::new(),
        efforts: Vec::new(),
    };
    // One model row and nothing else: the air and the row.
    assert_eq!(menus::first(&model(0, 3), 0, false), 10.0 + 30.0);
    // Two levels are no track: the row of Effort and the row of Model, and the hairline over the model.
    assert_eq!(menus::first(&model(2, 3), 0, false), 10.0 + 2.0 * 30.0 + 5.0 + 2.0 * 2.0);
    // Five levels are a block: no row of Effort, the model, a hairline, the block (the thin strip of 66 where the agent words none of its levels, and two lines of the small
    // print more where it words them; a window test holds it to the block drawn).
    assert!(crate::chat_ui::effort_card::takes_a_card(&model(5, 3)), "five levels in order are a block");
    let block = menus::first(&model(5, 3), 0, false);
    assert_eq!(block, 10.0 + 30.0 + 5.0 + crate::chat_ui::effort_card::STRIP_BLOCK + 2.0 * 2.0 + 0.0, "the model, a hairline and the block: three children, so two gaps");
    let mut worded = model(5, 3);
    worded.levels[2].tip = Some("what it does at this level".into());
    assert_eq!(menus::first(&worded, 0, false), block + 2.0 * 15.0, "one word of a level keeps two lines under the track for all of them");
    // The row of the agent at its head, and the rows below the second hairline, each add a row, and the hairline over the last.
    let more = menus::first(&model(0, 3), 2, true);
    assert_eq!(more, 10.0 + 4.0 * 30.0 + 2.0 * 5.0 + 5.0 * 2.0, "the agent, the model, two rows more: a hairline over the model and one over the two, six children");
}
